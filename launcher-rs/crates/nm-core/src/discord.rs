//! DiscordPresence, line by line from the C#: Rich Presence over Discord's local pipe (Windows) or socket (Linux),
//! no library. NATIVEMONS_TEST_DISCORD=<file>: the frames go to that file as "op <n> <json>" lines, never to Discord.

use crate::config;
use crate::game_entry::GameEntry;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// Registered at discord.com/developers. A file in state overrides it, for testing.
const APP_ID: &str = "1566980838325747914";
const IMAGE_KEY: &str = "nativemons";
const HOME: &str = "https://github.com/Hailey-Ross/nativeMons";

/// How long until Discord is looked for again while a game runs, and how long an answer from it may take.
const RETRY: Duration = Duration::from_secs(15);
const ANSWER: Duration = Duration::from_secs(5);

struct State { pipe: Option<Pipe>, generation: u64 }
static GATE: Mutex<State> = Mutex::new(State { pipe: None, generation: 0 });

pub fn enabled() -> bool { config::read("discord.txt", "on").trim() != "off" }
pub fn set_enabled(on: bool) { config::write("discord.txt", if on { "on" } else { "off" }); if !on { stop(); } }
fn id() -> String { let own = config::read("discord-app.txt", "").trim().to_string(); if own.is_empty() { APP_ID.into() } else { own } }
pub fn available() -> bool { !id().is_empty() }

/// JavaScriptSerializer's string form: quotes, backslash, < > ' & and control characters escaped, the rest as is.
pub fn js_string(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\u{8}' => o.push_str("\\b"),
            '\t' => o.push_str("\\t"),
            '\n' => o.push_str("\\n"),
            '\u{c}' => o.push_str("\\f"),
            '\r' => o.push_str("\\r"),
            '<' | '>' | '\'' | '&' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
/// The two frames' bodies: the handshake, and SET_ACTIVITY for the game (details, button to GitHub, start time).
pub fn handshake(id: &str) -> String { format!("{{\"v\":1,\"client_id\":{}}}", js_string(id)) }
pub fn activity(title: &str, started: i64, pid: u32, nonce: &str) -> String {
    let details = match title.strip_prefix("Pokemon ") { Some(r) => format!("Pokémon {}", r), None => title.to_string() };
    format!("{{\"cmd\":\"SET_ACTIVITY\",\"nonce\":{},\"args\":{{\"pid\":{},\"activity\":{{\"details\":{},\"details_url\":{},\"timestamps\":{{\"start\":{}}},\"assets\":{{\"large_image\":{},\"large_text\":\"nativeMons launcher\",\"large_url\":{}}},\"buttons\":[{{\"label\":\"nativeMons on GitHub\",\"url\":{}}}]}}}}}}",
        js_string(nonce), pid, js_string(&details), js_string(HOME), started, js_string(IMAGE_KEY), js_string(HOME), js_string(HOME))
}
fn guid() -> String {
    let h = crate::proc::new_guid();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

pub fn playing(g: Option<&GameEntry>) {
    let Some(g) = g else { return };
    if !enabled() || !available() { return; }
    let (title, id) = (g.title.clone(), id());
    let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mine = { let mut s = GATE.lock().unwrap(); s.generation += 1; s.generation };
    if let Ok(file) = std::env::var("NATIVEMONS_TEST_DISCORD") {
        let body = format!("op 0 {}\r\nop 1 {}\r\n", handshake(&id), activity(&title, started, std::process::id(), &guid()));
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(file) { let _ = o.write_all(body.as_bytes()); }
        return;
    }
    std::thread::spawn(move || keep_shown(mine, &id, &title, started, &places(), RETRY));
}
pub fn stop() { let mut s = GATE.lock().unwrap(); s.generation += 1; s.pipe = None; }
fn current(mine: u64) -> bool { GATE.lock().unwrap().generation == mine }

/// Shows the game until it closes, also when Discord starts or restarts meanwhile; the timer keeps the game's start.
fn keep_shown(mine: u64, id: &str, title: &str, started: i64, at: &[PathBuf], retry: Duration) {
    while current(mine) {
        if let Some(p) = show(id, title, started, at) {
            {
                let mut s = GATE.lock().unwrap();
                // The game may have closed while this was connecting.
                if mine != s.generation { return; }
                s.pipe = Some(p);
            }
            loop {
                std::thread::sleep(retry.min(Duration::from_secs(1)));
                let mut s = GATE.lock().unwrap();
                if mine != s.generation { return; }
                if !s.pipe.as_mut().is_some_and(Pipe::alive) { s.pipe = None; break; }
            }
        }
        let again = Instant::now() + retry;
        while Instant::now() < again {
            std::thread::sleep(retry.min(Duration::from_millis(500)));
            if !current(mine) { return; }
        }
    }
}
fn show(id: &str, title: &str, started: i64, at: &[PathBuf]) -> Option<Pipe> {
    let mut p = connect(id, at)?;
    p.send(1, activity(title, started, std::process::id(), &guid()).as_bytes()).ok()?;
    let reply = p.receive();
    if let Ok(log) = std::env::var("NATIVEMONS_TEST_LOG") {
        if let Ok(mut o) = std::fs::OpenOptions::new().create(true).append(true).open(log) { let _ = write!(o, "discord: {}\r\n", reply.as_deref().unwrap_or_default()); }
    }
    reply.map(|_| p)
}

#[cfg(windows)]
fn places() -> Vec<PathBuf> { (0..10).map(|i| PathBuf::from(format!(r"\\.\pipe\discord-ipc-{}", i))).collect() }
#[cfg(unix)]
fn places() -> Vec<PathBuf> {
    let dir = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(|v| std::env::var(v).ok()).unwrap_or_else(|| "/tmp".into());
    places_in(std::path::Path::new(&dir))
}
/// Discord's own packages first, then the folders its Flatpak and Snap versions use.
#[cfg(unix)]
fn places_in(dir: &std::path::Path) -> Vec<PathBuf> {
    ["", "app/com.discordapp.Discord", "app/com.discordapp.DiscordCanary", "snap.discord"].iter()
        .flat_map(|sub| (0..10).map(move |i| dir.join(sub).join(format!("discord-ipc-{}", i)))).collect()
}
fn connect(id: &str, at: &[PathBuf]) -> Option<Pipe> {
    for place in at {
        let Some(mut p) = Pipe::open(place) else { continue };
        // Discord answers the handshake with READY, or closes the pipe for an unknown application.
        if p.send(0, handshake(id).as_bytes()).is_ok() && p.receive().is_some() { return Some(p); }
    }
    None
}

#[cfg(windows)]
type Raw = std::fs::File;
#[cfg(unix)]
type Raw = std::os::unix::net::UnixStream;
/// The connection. Reads take only what's there, so a stuck Discord can't hold the launcher.
struct Pipe { raw: Raw, got: Vec<u8> }
impl Pipe {
    #[cfg(windows)]
    fn open(at: &std::path::Path) -> Option<Pipe> { Some(Pipe { raw: std::fs::OpenOptions::new().read(true).write(true).open(at).ok()?, got: Vec::new() }) }
    #[cfg(unix)]
    fn open(at: &std::path::Path) -> Option<Pipe> {
        let raw = Raw::connect(at).ok()?;
        raw.set_nonblocking(true).ok()?;
        Some(Pipe { raw, got: Vec::new() })
    }
    fn send(&mut self, op: i32, body: &[u8]) -> std::io::Result<()> {
        let mut frame = Vec::with_capacity(8 + body.len());
        frame.extend_from_slice(&op.to_le_bytes());
        frame.extend_from_slice(&(body.len() as i32).to_le_bytes());
        frame.extend_from_slice(body);
        self.raw.write_all(&frame)?;
        self.raw.flush()
    }
    /// Takes in what has arrived; false when Discord closed the connection.
    #[cfg(windows)]
    fn pump(&mut self) -> bool {
        use std::os::windows::io::AsRawHandle;
        extern "system" { fn PeekNamedPipe(h: *mut std::ffi::c_void, buf: *mut u8, size: u32, read: *mut u32, avail: *mut u32, left: *mut u32) -> i32; }
        let (mut avail, none) = (0u32, std::ptr::null_mut());
        if unsafe { PeekNamedPipe(self.raw.as_raw_handle().cast(), std::ptr::null_mut(), 0, none, &mut avail, none) } == 0 { return false; }
        if avail == 0 { return true; }
        let mut b = vec![0u8; avail as usize];
        match self.raw.read(&mut b) { Ok(n) if n > 0 => { self.got.extend_from_slice(&b[..n]); true } _ => false }
    }
    #[cfg(unix)]
    fn pump(&mut self) -> bool {
        let mut b = [0u8; 4096];
        match self.raw.read(&mut b) {
            Ok(0) => false,
            Ok(n) => { self.got.extend_from_slice(&b[..n]); true }
            Err(e) => matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted),
        }
    }
    /// The next whole frame that has arrived. Err for one no Discord sends.
    fn frame(&mut self) -> Result<Option<(i32, Vec<u8>)>, ()> {
        if self.got.len() < 8 { return Ok(None); }
        let num = |at: usize| i32::from_le_bytes([self.got[at], self.got[at + 1], self.got[at + 2], self.got[at + 3]]);
        let (op, len) = (num(0), num(4));
        if !(0..=1 << 20).contains(&len) { return Err(()); }
        let end = 8 + len as usize;
        if self.got.len() < end { return Ok(None); }
        let body = self.got[8..end].to_vec();
        self.got.drain(..end);
        Ok(Some((op, body)))
    }
    /// The answer to what was sent. Op 2 is Discord closing the connection, with its reason.
    fn receive(&mut self) -> Option<String> {
        let until = Instant::now() + ANSWER;
        loop {
            let open = self.pump();
            match self.frame().ok()? {
                Some((2, _)) => return None,
                Some((3, body)) => self.send(4, &body).ok()?,
                Some((_, body)) => return Some(String::from_utf8_lossy(&body).into_owned()),
                None if !open || Instant::now() >= until => return None,
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }
    /// Still connected; answers Discord's pings (op 3) on the way.
    fn alive(&mut self) -> bool {
        if !self.pump() { return false; }
        loop {
            match self.frame() {
                Err(()) | Ok(Some((2, _))) => return false,
                Ok(Some((3, body))) => if self.send(4, &body).is_err() { return false; },
                Ok(Some(_)) => {}
                Ok(None) => return true,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn payloads() {
        assert_eq!(js_string("a<b>'&\"\\\u{1}é"), "\"a\\u003cb\\u003e\\u0027\\u0026\\\"\\\\\\u0001é\"");
        let a = activity("Pokemon Red", 5, 9, "n");
        assert!(a.starts_with("{\"cmd\":\"SET_ACTIVITY\",\"nonce\":\"n\",\"args\":{\"pid\":9,\"activity\":{\"details\":\"Pokémon Red\""));
    }

    /// A pretend Discord: takes one connection, answers the handshake and the activity, then hands both over.
    #[cfg(windows)]
    struct Fake(std::fs::File);
    #[cfg(windows)]
    impl Fake {
        fn listen(at: &std::path::Path) -> Fake {
            use std::os::windows::io::FromRawHandle;
            extern "system" { fn CreateNamedPipeW(name: *const u16, open: u32, mode: u32, max: u32, out: u32, inp: u32, wait: u32, sec: *const std::ffi::c_void) -> *mut std::ffi::c_void; }
            let name: Vec<u16> = at.to_string_lossy().encode_utf16().chain([0]).collect();
            let h = unsafe { CreateNamedPipeW(name.as_ptr(), 3, 0, 1, 65536, 65536, 0, std::ptr::null()) };
            assert_ne!(h as isize, -1, "{}", std::io::Error::last_os_error());
            Fake(unsafe { std::fs::File::from_raw_handle(h.cast()) })
        }
        fn accept(self) -> std::fs::File {
            use std::os::windows::io::AsRawHandle;
            extern "system" { fn ConnectNamedPipe(h: *mut std::ffi::c_void, o: *mut std::ffi::c_void) -> i32; }
            unsafe { ConnectNamedPipe(self.0.as_raw_handle().cast(), std::ptr::null_mut()) };
            self.0
        }
    }
    #[cfg(unix)]
    struct Fake(std::os::unix::net::UnixListener);
    #[cfg(unix)]
    impl Fake {
        fn listen(at: &std::path::Path) -> Fake { let _ = std::fs::remove_file(at); Fake(std::os::unix::net::UnixListener::bind(at).unwrap()) }
        fn accept(self) -> Raw { self.0.accept().unwrap().0 }
    }
    fn read_frame(s: &mut Raw) -> String {
        let mut head = [0u8; 8];
        s.read_exact(&mut head).unwrap();
        let mut body = vec![0u8; u32::from_le_bytes(head[4..8].try_into().unwrap()) as usize];
        s.read_exact(&mut body).unwrap();
        String::from_utf8(body).unwrap()
    }
    fn answer(s: &mut Raw) -> String {
        let ok = [&1i32.to_le_bytes()[..], &2i32.to_le_bytes()[..], b"{}"].concat();
        assert!(read_frame(s).contains("client_id"));
        s.write_all(&ok).unwrap();
        let shown = read_frame(s);
        s.write_all(&ok).unwrap();
        shown
    }

    #[test]
    fn a_late_or_restarted_discord_still_shows_the_game() {
        #[cfg(windows)]
        let at = PathBuf::from(format!(r"\\.\pipe\nativemons-test-{}", guid()));
        #[cfg(unix)]
        let at = std::env::temp_dir().join(format!("nm-discord-{}", std::process::id()));
        let mine = { let mut s = GATE.lock().unwrap(); s.generation += 1; s.generation };
        let place = at.clone();
        let t = std::thread::spawn(move || keep_shown(mine, "1", "Pokemon Red", 5, &[place], Duration::from_millis(50)));
        // Not running yet when the game starts.
        std::thread::sleep(Duration::from_millis(200));
        let mut first = Fake::listen(&at).accept();
        assert!(answer(&mut first).contains("\"start\":5"));
        std::thread::sleep(Duration::from_millis(200));
        // Discord restarts: shown again, the timer going on from the game's start.
        drop(first);
        let mut second = Fake::listen(&at).accept();
        assert!(answer(&mut second).contains("\"start\":5"));
        std::thread::sleep(Duration::from_millis(200));
        // The game closes: Discord sees the connection end, and nothing connects again.
        stop();
        assert!(matches!(second.read(&mut [0u8; 8]), Ok(0) | Err(_)));
        t.join().unwrap();
        #[cfg(unix)]
        let _ = std::fs::remove_file(&at);
    }

    #[cfg(unix)]
    #[test]
    fn flatpak_and_snap_folders() {
        let all = places_in(std::path::Path::new("/run/user/1000"));
        for p in ["discord-ipc-0", "app/com.discordapp.Discord/discord-ipc-0", "snap.discord/discord-ipc-9"] {
            assert!(all.contains(&PathBuf::from("/run/user/1000").join(p)), "{}", p);
        }
    }
}
