//! Crash logs and usage counts for submit.hails.app (protocol v2). Crash logs go only with the player's yes (or
//! "always"), usage counts only while switched on, and nothing ever leaves a dev, CI or test build.

use crate::config;
use crate::submit::{self, Transport};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const APP: &str = "nativemons";
const PACKAGE_TYPE: &str = "application/vnd.hails.package+json";
const LOG_MAX: usize = 256 * 1024;
const CUT_MARK: &str = "(earlier lines cut)\n";
const DAY: i64 = 86_400;

/// The counters the server accepts for nativemons (protocol v2, section 11), in rising order.
pub const USAGE_NAMES: [&str; 26] = [
    "controls.changed", "dex.hints.on", "dex.open", "dex.overlay.open", "game.crash", "game.launch", "game.launch.azahar",
    "game.launch.fulldex", "game.launch.gbawide", "game.launch.gen1", "game.launch.nativeplat", "game.launch.port",
    "game.launch.zakuro", "game.minutes", "hints.share", "launcher.start", "launcher.update", "linux.start", "move.done",
    "move.refused", "save.backup.restore", "save.rescue", "saves.import", "setup.run", "steamdeck.start", "stream.overlay.on",
];

// ---------- settings and who may send ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CrashChoice { Ask, Always, Never }
pub fn crash_choice() -> CrashChoice {
    match config::read("send-crash-logs.txt", "ask").as_str() { "always" => CrashChoice::Always, "never" => CrashChoice::Never, _ => CrashChoice::Ask }
}
pub fn set_crash_choice(c: CrashChoice) { config::write("send-crash-logs.txt", match c { CrashChoice::Ask => "ask", CrashChoice::Always => "always", CrashChoice::Never => "never" }); }
pub fn usage_on() -> bool { config::read("send-usage.txt", "off") == "on" }
/// Off drops every count kept so far; on starts a fresh period.
pub fn set_usage_on(on: bool) {
    let _turn = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    config::write("send-usage.txt", if on { "on" } else { "off" });
    let _ = std::fs::remove_file(usage_file());
    let _ = std::fs::remove_file(config::state().join("usage-sent.txt"));
}

/// A published build: a release's version.txt (stable or dev channel, a build number), not one built here.
pub fn release_build() -> bool {
    use crate::updater;
    updater::build() > 0 && updater::local().is_none() && updater::installed().is_some_and(|c| c == updater::STABLE_TAG || c == updater::DEV_TAG)
}
/// Never from a test run, a replay, a window test, CI or a copy built here.
pub fn may_send() -> bool {
    if cfg!(test) || crate::test_hooks::replay() || crate::test_hooks::live_stubs() { return false; }
    if ["NATIVEMONS_TEST_LOG", "NATIVEMONS_TEST_OPEN", "NATIVEMONS_NO_REPORTS", "CI"].iter().any(|v| std::env::var_os(v).is_some()) { return false; }
    release_build()
}

/// "0.0.9l (d1d1a02)": the version and the short commit (or build number), in the server's charset.
pub fn version_label() -> String {
    use crate::updater;
    let rev = updater::revision();
    let tag = if rev.len() >= 7 && rev.chars().all(|c| c.is_ascii_hexdigit()) { rev[..7].to_string() } else if updater::build() > 0 { format!("build {}", updater::build()) } else { "dev".into() };
    version_text(&format!("{} ({})", updater::version_name().unwrap_or_else(|| "dev".into()), tag))
}
/// 1 to 80 of A-Z a-z 0-9 space . , ( ) + -; anything else is dropped.
pub fn version_text(s: &str) -> String {
    let t: String = s.chars().filter(|c| c.is_ascii_alphanumeric() || " .,()+-".contains(*c)).collect();
    let t: String = t.trim().chars().take(80).collect();
    if t.trim().is_empty() { "unknown".into() } else { t.trim().to_string() }
}

// ---------- the OS ----------

pub fn os_name() -> String {
    #[cfg(windows)]
    { if windows_build() >= 22000 { "windows-11".into() } else { "windows-10".into() } }
    #[cfg(target_os = "macos")]
    { "macos".into() }
    #[cfg(all(unix, not(target_os = "macos")))]
    { if std::fs::read_to_string("/etc/os-release").is_ok_and(|t| is_steamos(&t)) { "steamos".into() } else { "linux".into() } }
}
/// os-release's ID is steamos (SteamOS 3 on the Deck and elsewhere).
pub fn is_steamos(os_release: &str) -> bool {
    os_release.lines().any(|l| l.trim().strip_prefix("ID=").is_some_and(|v| v.trim().trim_matches(['"', '\'']) == "steamos"))
}
/// RtlGetVersion's build number: unlike GetVersionEx it isn't capped by the program's manifest.
#[cfg(windows)]
fn windows_build() -> u32 {
    #[repr(C)]
    struct Info { size: u32, major: u32, minor: u32, build: u32, platform: u32, csd: [u16; 128] }
    #[link(name = "ntdll")]
    extern "system" { fn RtlGetVersion(info: *mut Info) -> i32; }
    let mut i = Info { size: std::mem::size_of::<Info>() as u32, major: 0, minor: 0, build: 0, platform: 0, csd: [0; 128] };
    if unsafe { RtlGetVersion(&mut i) } == 0 { i.build } else { 0 }
}

// ---------- crash files ----------

pub struct Crash { pub version: String, pub summary: String, pub log: String }

fn crash_file() -> PathBuf { config::state().join("crash-pending.txt") }
static RECORDED: AtomicBool = AtomicBool::new(false);
static RECENT: Mutex<std::collections::VecDeque<String>> = Mutex::new(std::collections::VecDeque::new());
static STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();

/// The launcher's last 200 output lines (the job's), for a crash log.
pub fn remember(line: &str) {
    let Ok(mut r) = RECENT.lock() else { return };
    if r.len() >= 200 { r.pop_front(); }
    r.push_back(line.to_string());
}
fn recent() -> Vec<String> { RECENT.try_lock().map(|r| r.iter().cloned().collect()).unwrap_or_default() }

/// The crash file for the next start: the first crash of this run only. Never sent from here.
pub fn record_crash(summary: &str, log: &str) {
    if RECORDED.swap(true, Ordering::SeqCst) { return; }
    let _ = std::fs::create_dir_all(config::state());
    let _ = write_atomic(&crash_file(), &format!("version: {}\nsummary: {}\n\n{}", version_label(), summary.replace(['\r', '\n'], " "), log));
}
pub fn pending_crash() -> Option<Crash> {
    let t = std::fs::read_to_string(crash_file()).ok()?;
    let (head, log) = t.split_once("\n\n")?;
    let mut lines = head.lines();
    let version = lines.next()?.strip_prefix("version: ")?.to_string();
    let summary = lines.next()?.strip_prefix("summary: ")?.to_string();
    Some(Crash { version, summary, log: log.to_string() })
}
pub fn drop_crash() { let _ = std::fs::remove_file(crash_file()); }

/// A panic hook: writes the crash file, then the panic goes on as before (the earlier hook, then unwinding).
pub fn install_panic_hook() {
    let _ = STARTED.set(std::time::Instant::now());
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "Box<dyn Any>".into());
        let at = info.location().map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())).unwrap_or_else(|| "unknown".into());
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        record_crash(&format!("panicked at {}: {}", at, msg), &panic_log(&thread, &at, &msg, &bt, &recent()));
        before(info);
    }));
}
fn panic_log(thread: &str, at: &str, msg: &str, backtrace: &str, recent: &[String]) -> String {
    let up = STARTED.get().map_or(0, |s| s.elapsed().as_secs());
    let mut o = format!("nativeMons {} on {}\nthread '{}' panicked at {}:\n{}\nrunning for {} s\n\nstack backtrace:\n{}\n", version_label(), os_name(), thread, at, msg, up, backtrace.trim_end());
    if !recent.is_empty() { o += &format!("\nlast output ({} lines):\n{}\n", recent.len(), recent.join("\n")); }
    o
}

/// A game's exit code that only a crash gives (Windows exception codes, 128 + the signal elsewhere); None for anything else.
pub fn crash_code(code: i32) -> Option<&'static str> {
    if !cfg!(windows) {
        return Some(match code {
            132 => "illegal instruction",
            134 => "aborted",
            136 => "arithmetic error",
            135 if cfg!(target_os = "linux") => "bus error",
            138 if cfg!(target_os = "macos") => "bus error",
            139 => "segmentation fault",
            _ => return None,
        });
    }
    Some(match code as u32 {
        0xC000_0005 => "access violation",
        0xC000_0006 => "in-page error",
        0xC000_001D => "illegal instruction",
        0xC000_008E => "float divide by zero",
        0xC000_0094 => "integer divide by zero",
        0xC000_0096 => "privileged instruction",
        0xC000_00FD => "stack overflow",
        0xC000_0374 => "heap corruption",
        0xC000_0409 => "stack buffer overrun",
        0x8000_0003 => "breakpoint",
        _ => return None,
    })
}
/// A game that crashed: counted, and kept as a crash file with its last output.
pub fn record_game_crash(engine: &str, title: &str, code: i32, secs: i64, output: &[String]) -> bool {
    let Some(what) = crash_code(code) else { return false };
    count("game.crash");
    let summary = format!("game crashed: {} exited with 0x{:08X} ({})", engine, code as u32, what);
    let log = format!("nativeMons {} on {}\n{} on {} exited with 0x{:08X} ({}) after {} s\n\nlast output ({} lines):\n{}\n", version_label(), os_name(), title, engine, code as u32, what, secs, output.len(), output.join("\n"));
    record_crash(&summary, &log);
    true
}

// ---------- scrubbing (section 7): secrets by value, the home folder as ~ ----------

fn home() -> Option<String> {
    let v = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).ok()?;
    let v = v.trim_end_matches(['/', '\\']).to_string();
    if v.len() >= 3 { Some(v) } else { None }
}
pub fn scrub(text: &str) -> String { scrub_with_home(text, home().as_deref()) }
pub fn scrub_with_home(text: &str, home: Option<&str>) -> String {
    use regex::Regex;
    let gone = "[removed]";
    let mut t = Regex::new(r"(?s)-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----.*?(?:-----END [A-Z0-9 ]*PRIVATE KEY-----|\z)").unwrap().replace_all(text, "[private key removed]").into_owned();
    t = Regex::new(r"(?i)\b(authorization)(\s*[:=]\s*)[^\r\n]*").unwrap().replace_all(&t, format!("${{1}}${{2}}{}", gone)).into_owned();
    t = Regex::new(r"(?i)\b(bearer)\s+[A-Za-z0-9._~+/-]+=*").unwrap().replace_all(&t, format!("${{1}} {}", gone)).into_owned();
    t = Regex::new(r"\b(?:gh[pousr]_[A-Za-z0-9_]+|github_pat_[A-Za-z0-9_]+|pt_[A-Za-z0-9_-]{4,}|sk-[A-Za-z0-9_-]{16,}|sk_(?:live|test)_[A-Za-z0-9]{10,}|AKIA[0-9A-Z]{16}|AIza[0-9A-Za-z_-]{35}|xox[abprs]-[A-Za-z0-9-]{10,}|glpat-[A-Za-z0-9_-]{16,})").unwrap().replace_all(&t, gone).into_owned();
    t = Regex::new(r#"(?i)\b([a-z0-9_.-]*(?:api[_-]?key|apikey|secret|token|password|passwd|access[_-]?key|private[_-]?key)[a-z0-9_.-]*)(["']?\s*[:=]\s*["']?)([^\s"',;&}]{4,})"#).unwrap().replace_all(&t, format!("${{1}}${{2}}{}", gone)).into_owned();
    t = Regex::new(r"(?i)\b(pin|pin[ _-]?code|pairing[ _-]?code|pair[ _-]?code|passcode)(\s*[:=#]?\s*)(\d{4,8})\b").unwrap().replace_all(&t, format!("${{1}}${{2}}{}", gone)).into_owned();
    // Anything shaped like a generated key: long, with several capitals, small letters and digits.
    t = Regex::new(r"[A-Za-z0-9_+-]{32,}={0,2}").unwrap().replace_all(&t, |m: &regex::Captures| {
        let s = &m[0];
        let n = |f: fn(&char) -> bool| s.chars().filter(f).count();
        let looks = n(char::is_ascii_uppercase) >= 3 && n(char::is_ascii_lowercase) >= 3 && n(char::is_ascii_digit) >= 3 && !s.starts_with("_ZN") && !s.starts_with("_R");
        if looks { gone.to_string() } else { s.to_string() }
    }).into_owned();
    if let Some(h) = home {
        let mut pat = String::from(if cfg!(windows) { "(?i)" } else { "" });
        for c in h.chars() { if c == '/' || c == '\\' { pat.push_str(r"[\\/]"); } else { pat.push_str(&regex::escape(&c.to_string())); } }
        if h.chars().next_back().is_some_and(|c| c.is_alphanumeric()) { pat.push_str(r"\b"); }
        if let Ok(re) = Regex::new(&pat) { t = re.replace_all(&t, "~").into_owned(); }
    }
    t
}

/// The crash's one line: scrubbed, printable ASCII without " and \ (mapped to ' and /), 1 to 200 characters.
pub fn summary_line(s: &str) -> String {
    let t: String = scrub(s).chars().map(|c| match c { '\\' => '/', '"' => '\'', '\r' | '\n' | '\t' => ' ', c => c }).filter(|c| (' '..='~').contains(c)).collect();
    let t: String = t.trim().chars().take(200).collect();
    if t.trim().is_empty() { "unknown crash".into() } else { t.trim_end().to_string() }
}
/// The crash's log: scrubbed, \n line ends, printable characters only, its last 256 KB.
pub fn log_text(s: &str) -> String {
    let t = scrub(s).replace("\r\n", "\n").replace('\r', "\n");
    let t: String = t.chars().map(|c| if c == '\t' { ' ' } else { c }).filter(|c| *c == '\n' || !c.is_control()).collect();
    if t.len() <= LOG_MAX { return t; }
    let mut cut = t.len() - (LOG_MAX - CUT_MARK.len());
    while !t.is_char_boundary(cut) { cut += 1; }
    if let Some(nl) = t[cut..].find('\n') { cut += nl + 1; }
    format!("{}{}", CUT_MARK, &t[cut..])
}
/// What the crash page shows: exactly what would be sent.
pub fn preview(c: &Crash) -> (String, String) { (summary_line(&c.summary), log_text(&c.log)) }

// ---------- packages ----------

/// The one layout the server accepts: these fields, this order, no spaces or escapes.
pub fn package(kind: &str, version: &str, key: &str, nonce: &str, created: i64, body: &str) -> String {
    format!("{{\"v\":2,\"kind\":\"{}\",\"app\":\"{}\",\"version\":\"{}\",\"key\":\"{}\",\"nonce\":\"{}\",\"created\":{},\"body\":{}}}", kind, APP, version, key, nonce, created, body)
}
pub fn crash_body(os: &str, summary: &str, log: &str) -> String { format!("{{\"os\":\"{}\",\"summary\":\"{}\",\"log\":\"{}\"}}", os, summary, submit::base64(log.as_bytes())) }
pub fn usage_body(os: &str, from: i64, to: i64, counts: &[(String, u64)]) -> String {
    format!("{{\"os\":\"{}\",\"from\":{},\"to\":{},\"counts\":[{}]}}", os, from, to, counts.iter().map(|(n, c)| format!("[\"{}\",{}]", n, c)).collect::<Vec<_>>().join(","))
}
/// A crash package of at least the server's 512 bytes: a short log gets a filler line.
pub fn crash_package(version: &str, key: &str, nonce: &str, created: i64, os: &str, summary: &str, log: &str) -> String {
    let mut log = log.to_string();
    loop {
        let p = package("crash", version, key, nonce, created, &crash_body(os, summary, &log));
        if p.len() >= 512 { return p; }
        log += &format!("\n{}", "-".repeat(512 - p.len()));
    }
}

/// Challenge, package, signature, send. Only a 500 is tried again, once, on a fresh challenge.
fn submit_v2(t: &dyn Transport, kind: &str, make: &dyn Fn(&str, &str, i64) -> String) -> Result<String, String> {
    let key = submit::load_key()?;
    let public = submit::base64(&submit::public_point(&key));
    let mut tries = 0;
    loop {
        tries += 1;
        let (nonce, created) = submit::challenge(t, &public)?;
        let pkg = make(&public, &nonce, created);
        match t.post_status(&format!("/v2/submit/{}", kind), PACKAGE_TYPE, pkg.as_bytes(), Some(&submit::sign(&key, &pkg))) {
            Ok(reply) => return submit::receipt(&reply),
            Err((500, _)) if tries < 2 => continue,
            Err((_, why)) => return Err(why),
        }
    }
}

/// Sends the crash file's crash; the receipt, or why not.
pub fn send_crash_via(t: &dyn Transport, c: &Crash) -> Result<String, String> {
    let (summary, log) = preview(c);
    let (version, os) = (version_text(&c.version), os_name());
    submit_v2(t, "crash", &|key, nonce, created| crash_package(&version, key, nonce, created, &os, &summary, &log))
}
/// The pending crash, sent once over HTTPS and then dropped, whatever the answer.
pub fn send_pending_crash() -> Result<String, String> {
    if !may_send() { return Err("this copy of nativeMons doesn't send reports".into()); }
    let Some(c) = pending_crash() else { return Err("there's no crash log to send".into()) };
    let r = send_crash_via(&submit::Https::from_env(), &c);
    drop_crash();
    r
}

// ---------- usage counts ----------

static USAGE_LOCK: Mutex<()> = Mutex::new(());
fn usage_file() -> PathBuf { config::state().join("usage.txt") }
fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

#[derive(Default, Debug, PartialEq)]
struct Usage { since: i64, counts: BTreeMap<String, u64> }
fn read_usage() -> Usage {
    let mut u = Usage::default();
    let Ok(t) = std::fs::read_to_string(usage_file()) else { return u };
    for l in t.lines() {
        let Some((k, v)) = l.split_once('=') else { continue };
        let Ok(n) = v.trim().parse::<i64>() else { continue };
        if k == "since" { u.since = n; } else if USAGE_NAMES.contains(&k) && n > 0 { u.counts.insert(k.to_string(), n as u64); }
    }
    u
}
fn write_usage(u: &Usage) {
    let mut t = format!("since={}\n", u.since);
    for (k, v) in &u.counts { if *v > 0 { t += &format!("{}={}\n", k, v); } }
    let _ = std::fs::create_dir_all(config::state());
    let _ = write_atomic(&usage_file(), &t);
}
fn write_atomic(p: &Path, text: &str) -> std::io::Result<()> {
    let tmp = p.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, p)
}

/// One more of a named counter, only while usage counts are on.
pub fn count(name: &str) { count_by(name, 1); }
pub fn count_by(name: &str, n: u64) {
    if n == 0 || !USAGE_NAMES.contains(&name) || !usage_on() { return; }
    let _turn = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut u = read_usage();
    if u.since <= 0 { u.since = now(); }
    let c = u.counts.entry(name.to_string()).or_insert(0);
    *c = (*c + n).min(10_000_000);
    write_usage(&u);
}
/// At most one try a day.
pub fn usage_due(now: i64) -> bool {
    let last = config::read("usage-sent.txt", "").parse::<i64>().unwrap_or(0);
    usage_on() && (now - last >= DAY || last > now)
}
/// from: when counting began, before `to` and at most 31 days earlier.
fn period_from(since: i64, to: i64) -> i64 { (if since <= 0 || since >= to { to - 1 } else { since }).max(to - 31 * DAY) }

/// The counts so far, sent; on a receipt they start again from zero. Ok(None): nothing to send.
pub fn send_usage_via(t: &dyn Transport, now: i64) -> Result<Option<String>, String> {
    if !usage_on() { return Ok(None); }
    let snap = { let _turn = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner()); read_usage() };
    let counts: Vec<(String, u64)> = snap.counts.iter().filter(|x| *x.1 > 0).take(200).map(|(k, v)| (k.clone(), *v)).collect();
    if counts.is_empty() { return Ok(None); }
    config::write("usage-sent.txt", &now.to_string());
    let (version, os) = (version_label(), os_name());
    let r = submit_v2(t, "usage", &|key, nonce, created| package("usage", &version, key, nonce, created, &usage_body(&os, period_from(snap.since, created), created, &counts)))?;
    let _turn = USAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut u = read_usage();
    for (k, v) in &counts { if let Some(c) = u.counts.get_mut(k) { *c = c.saturating_sub(*v); } }
    u.counts.retain(|_, v| *v > 0);
    u.since = now;
    write_usage(&u);
    Ok(Some(r))
}
/// The daily send over HTTPS, from a published build with usage counts on.
pub fn send_usage_if_due() {
    if may_send() && usage_due(now()) { let _ = send_usage_via(&submit::Https::from_env(), now()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    const KEY: &str = "BAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    const NONCE: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
    const CHALLENGE: &str = "{\"expires\":1790000300,\"nonce\":\"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\",\"now\":1790000000}";
    const RECEIPT: &str = "{\"receipt\":\"20261224-0123456789abcdef\"}";

    /// Answers in turn from its list; keeps every request. Nothing touches the network.
    struct Fake { replies: RefCell<VecDeque<Result<String, (u16, String)>>>, sent: RefCell<Vec<(String, String, Vec<u8>, Option<String>)>> }
    impl Fake {
        fn new(r: Vec<Result<&str, u16>>) -> Fake {
            Fake { replies: RefCell::new(r.into_iter().map(|x| x.map(String::from).map_err(|c| (c, format!("status {}", c)))).collect()), sent: RefCell::new(Vec::new()) }
        }
        fn paths(&self) -> Vec<String> { self.sent.borrow().iter().map(|s| s.0.clone()).collect() }
    }
    impl Transport for Fake {
        fn post(&self, path: &str, ct: &str, body: &[u8], sig: Option<&str>) -> Result<String, String> { self.post_status(path, ct, body, sig).map_err(|e| e.1) }
        fn post_status(&self, path: &str, ct: &str, body: &[u8], sig: Option<&str>) -> Result<String, (u16, String)> {
            self.sent.borrow_mut().push((path.into(), ct.into(), body.to_vec(), sig.map(String::from)));
            self.replies.borrow_mut().pop_front().unwrap_or(Err((0, "no reply".into())))
        }
    }
    /// A throwaway state folder for one test (they take turns).
    fn state(name: &str) -> (std::sync::MutexGuard<'static, ()>, PathBuf) {
        let turn = config::state_test_lock();
        let dir = std::env::temp_dir().join(format!("nm-report-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("NATIVEMONS_STATE", &dir);
        (turn, dir)
    }

    #[test]
    fn usage_names_are_the_approved_set_in_rising_order() {
        assert_eq!(USAGE_NAMES.len(), 26);
        assert!(USAGE_NAMES.windows(2).all(|w| w[0] < w[1]));
        assert!(USAGE_NAMES.iter().all(|n| (1..=48).contains(&n.len()) && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))));
    }

    #[test]
    fn package_bytes_are_exact() {
        let body = crash_body("windows-11", "panicked at src/a.rs:1:2: oops", "line 1\nline 2\n");
        assert_eq!(body, "{\"os\":\"windows-11\",\"summary\":\"panicked at src/a.rs:1:2: oops\",\"log\":\"bGluZSAxCmxpbmUgMgo=\"}");
        assert_eq!(package("crash", "0.0.9l (d1d1a02)", KEY, NONCE, 1790000003, &body),
            format!("{{\"v\":2,\"kind\":\"crash\",\"app\":\"nativemons\",\"version\":\"0.0.9l (d1d1a02)\",\"key\":\"{}\",\"nonce\":\"{}\",\"created\":1790000003,\"body\":{}}}", KEY, NONCE, body));
        assert_eq!(usage_body("steamos", 1789000000, 1790000000, &[("dex.open".into(), 2), ("game.launch".into(), 5)]),
            "{\"os\":\"steamos\",\"from\":1789000000,\"to\":1790000000,\"counts\":[[\"dex.open\",2],[\"game.launch\",5]]}");
        // A short crash is filled to the server's 512-byte minimum; a long one is left alone.
        let p = crash_package("0.0.9l (d1d1a02)", KEY, NONCE, 1790000003, "linux", "x", "short");
        assert!(p.len() >= 512 && p.len() < 640, "{}", p.len());
        let long = "y".repeat(600);
        assert_eq!(crash_package("v", KEY, NONCE, 1, "linux", "x", &long), package("crash", "v", KEY, NONCE, 1, &crash_body("linux", "x", &long)));
        // The whole package stays under the server's 360 KB cap at the longest log and summary.
        let big = log_text(&"z".repeat(400 * 1024));
        let p = crash_package("0.0.9l (d1d1a02)", KEY, NONCE, 1790000003, "windows-11", &summary_line(&"s".repeat(500)), &big);
        assert!(p.len() < 360_000, "{}", p.len());
    }

    #[test]
    fn crash_send_is_signed_by_the_install_key() {
        let (_turn, dir) = state("sign");
        let fake = Fake::new(vec![Ok(CHALLENGE), Ok(RECEIPT)]);
        let c = Crash { version: "0.0.9l (d1d1a02)".into(), summary: "panicked at src\\x.rs:3:9: \"bad\" thing".into(), log: format!("a\r\nb\r\n{}", "x".repeat(400)) };
        assert_eq!(send_crash_via(&fake, &c).as_deref(), Ok("20261224-0123456789abcdef"));
        let sent = fake.sent.borrow();
        assert_eq!(sent[0].0, "/v1/challenge");
        let (path, ct, body, sig) = &sent[1];
        assert_eq!((path.as_str(), ct.as_str()), ("/v2/submit/crash", "application/vnd.hails.package+json"));
        let key = submit::load_key().unwrap();
        let public = submit::base64(&submit::public_point(&key));
        use p256::ecdsa::signature::Verifier;
        let s = p256::ecdsa::Signature::from_slice(&submit::tests::decode64(sig.as_deref().unwrap())).unwrap();
        assert!(key.verifying_key().verify(body, &s).is_ok());
        let text = String::from_utf8(body.clone()).unwrap();
        let want_start = format!("{{\"v\":2,\"kind\":\"crash\",\"app\":\"nativemons\",\"version\":\"0.0.9l (d1d1a02)\",\"key\":\"{}\",\"nonce\":\"{}\",\"created\":17900000", public, NONCE);
        assert!(text.starts_with(&want_start), "{}", text);
        assert!(text.contains(&format!(",\"summary\":\"panicked at src/x.rs:3:9: 'bad' thing\",\"log\":\"{}", submit::base64(format!("a\nb\n{}", "x".repeat(400)).as_bytes()))), "{}", text);
        assert!(!text.contains('\\') && !text.contains('\n'));
        drop(sent);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_one_retry_and_only_after_a_500() {
        let (_turn, dir) = state("retry");
        let c = Crash { version: "v".into(), summary: "s".into(), log: "l".into() };
        // A refusal: one try, no second challenge.
        let f = Fake::new(vec![Ok(CHALLENGE), Err(400)]);
        assert_eq!(send_crash_via(&f, &c), Err("status 400".into()));
        assert_eq!(f.paths(), vec!["/v1/challenge", "/v2/submit/crash"]);
        // A 500, then a fresh challenge and one more try.
        let f = Fake::new(vec![Ok(CHALLENGE), Err(500), Ok(CHALLENGE), Ok(RECEIPT)]);
        assert!(send_crash_via(&f, &c).is_ok());
        assert_eq!(f.paths(), vec!["/v1/challenge", "/v2/submit/crash", "/v1/challenge", "/v2/submit/crash"]);
        // Two 500s: it stops there.
        let f = Fake::new(vec![Ok(CHALLENGE), Err(500), Ok(CHALLENGE), Err(500), Ok(CHALLENGE), Ok(RECEIPT)]);
        assert_eq!(send_crash_via(&f, &c), Err("status 500".into()));
        assert_eq!(f.paths().len(), 4);
        // No connection, a 503, a banned key's 403 on the challenge: no retry.
        for code in [0u16, 503] {
            let f = Fake::new(vec![Ok(CHALLENGE), Err(code), Ok(CHALLENGE), Ok(RECEIPT)]);
            assert!(send_crash_via(&f, &c).is_err());
            assert_eq!(f.paths().len(), 2);
        }
        let f = Fake::new(vec![Err(403), Ok(CHALLENGE), Ok(RECEIPT)]);
        assert!(send_crash_via(&f, &c).is_err());
        assert_eq!(f.paths().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn scrub_removes_secrets_and_keeps_the_rest() {
        let s = |t: &str| scrub_with_home(t, None);
        assert_eq!(s("token ghp_abcDEF1234567890abcdef1234567890abcd used"), "token [removed] used");
        assert_eq!(s("gho_x1 and github_pat_11ABC_def"), "[removed] and [removed]");
        assert_eq!(s("Authorization: Bearer abc.def-ghi"), "Authorization: [removed]");
        assert_eq!(s("sent with bearer abcdef123456=="), "sent with bearer [removed]");
        assert_eq!(s("key pt_live_9f8e7d6c5b"), "key [removed]");
        assert_eq!(s("a\n-----BEGIN EC PRIVATE KEY-----\nMHcCAQEE\n-----END EC PRIVATE KEY-----\nb"), "a\n[private key removed]\nb");
        assert_eq!(s("api_key=abcd1234efgh"), "api_key=[removed]");
        assert_eq!(s("\"client_secret\": \"s3cr3tv4lue\""), "\"client_secret\": \"[removed]\"");
        assert_eq!(s("PASSWORD = hunter22"), "PASSWORD = [removed]");
        assert_eq!(s("pairing code: 482913, PIN 1234"), "pairing code: [removed], PIN [removed]");
        assert_eq!(s("blob Zx9Kq2Lm8Np4Rt6Vw1Yb3Cd5Ef7Gh0JkAB here"), "blob [removed] here");
        // Debugging detail stays: paths, hashes, stack frames, game names, numbers.
        let keep = "F:\\Games\\Pokemon - Platinum (USA).nds sha1 4c5fd8a4b39c9d3f4f2d1a0c8b7e6f5a4b3c2d1e\n   3: nm_ui::play::Launcher::finished\n             at ./crates/nm-ui/src/play.rs:585:9\nport 8080 build 271 attempt_count=3";
        assert_eq!(s(keep), keep);
        // The home folder becomes ~, either slash, any case on Windows; a longer name that starts the same stays.
        let home = if cfg!(windows) { "C:\\Users\\Ash" } else { "/home/ash" };
        let t = if cfg!(windows) { "C:\\Users\\Ash\\nativeMons and c:/users/ash/x and C:\\Users\\Ashley" } else { "/home/ash/nativeMons and /home/ashley" };
        let want = if cfg!(windows) { "~\\nativeMons and ~/x and C:\\Users\\Ashley" } else { "~/nativeMons and /home/ashley" };
        assert_eq!(scrub_with_home(t, Some(home)), want);
    }

    #[test]
    fn summary_and_log_follow_the_charset() {
        assert_eq!(summary_line("panicked at C:\\x\\y.rs:1:2: \"quoted\"\nnext\tline"), "panicked at C:/x/y.rs:1:2: 'quoted' next line");
        assert_eq!(summary_line("Nidoran\u{2640} caf\u{e9} `ok` <T>::{x} = !#_"), "Nidoran caf `ok` <T>::{x} = !#_");
        assert_eq!(summary_line("\u{1}\u{2640}  "), "unknown crash");
        assert_eq!(summary_line(&"a".repeat(300)).len(), 200);
        assert!(summary_line(&"ab ".repeat(100)).len() <= 200);
        assert_eq!(log_text("a\r\nb\rc\td\u{7}e\nNidoran\u{2640}\n"), "a\nb\nc de\nNidoran\u{2640}\n");
        // Long logs keep their tail, from a whole line, within 256 KB.
        let long: String = (0..40000).map(|i| format!("line {}\n", i)).collect();
        let t = log_text(&long);
        assert!(t.len() <= 256 * 1024 && t.starts_with("(earlier lines cut)\nline ") && t.ends_with("line 39999\n"));
        assert!(submit::tests::decode64(&submit::base64(t.as_bytes())).len() <= 256 * 1024);
    }

    #[test]
    fn version_and_os() {
        assert_eq!(version_text("0.0.9l (d1d1a02)"), "0.0.9l (d1d1a02)");
        assert_eq!(version_text("1.0_rc=2: \"x\"\\"), "1.0rc2 x");
        assert_eq!(version_text("==="), "unknown");
        assert_eq!(version_text(&"9".repeat(100)).len(), 80);
        assert!(is_steamos("NAME=\"SteamOS\"\nID=steamos\nID_LIKE=arch\n"));
        assert!(is_steamos("ID=\"steamos\""));
        assert!(!is_steamos("ID=arch\nID_LIKE=steamos\n"));
        let os = os_name();
        assert!(["windows-10", "windows-11", "linux", "steamos", "macos"].contains(&os.as_str()), "{}", os);
        if cfg!(windows) { assert_eq!(crash_code(0xC000_0005u32 as i32), Some("access violation")); }
        if !cfg!(windows) { assert_eq!((crash_code(139), crash_code(143)), (Some("segmentation fault"), None)); }
        assert_eq!(crash_code(1), None);
        assert_eq!(crash_code(-1), None);
    }

    #[test]
    fn crash_file_round_trip() {
        let (_turn, dir) = state("file");
        assert!(pending_crash().is_none());
        RECORDED.store(false, Ordering::SeqCst);
        record_crash("panicked at a.rs:1:1: first\nmore", "log body\nline 2\n");
        record_crash("second", "ignored");
        let c = pending_crash().unwrap();
        assert_eq!((c.summary.as_str(), c.log.as_str()), ("panicked at a.rs:1:1: first more", "log body\nline 2\n"));
        assert_eq!(c.version, version_label());
        drop_crash();
        assert!(pending_crash().is_none());
        let log = panic_log("main", "src/main.rs:1:1", "boom", "   0: frame", &["out 1".into()]);
        assert!(log.contains("thread 'main' panicked at src/main.rs:1:1:\nboom\n") && log.contains("stack backtrace:\n   0: frame") && log.ends_with("last output (1 lines):\nout 1\n"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn usage_counts_in_rising_order_and_only_while_on() {
        let (_turn, dir) = state("usage");
        // Off: nothing is counted, nothing is sent, nothing touches the transport.
        count("game.launch");
        assert!(!usage_file().exists());
        let f = Fake::new(vec![Ok(CHALLENGE), Ok(RECEIPT)]);
        assert_eq!(send_usage_via(&f, 1790000000), Ok(None));
        assert!(f.paths().is_empty());
        assert!(!usage_due(1790000000));
        set_usage_on(true);
        for n in ["game.launch.gen1", "dex.open", "game.launch", "game.launch", "not.a.counter", "launcher.start"] { count(n); }
        count_by("game.minutes", 0);
        assert!(usage_due(1790000000));
        // The period began 10 days before the server's clock.
        let mut u = read_usage();
        u.since = 1790000000 - 10 * DAY;
        write_usage(&u);
        let f = Fake::new(vec![Ok(CHALLENGE), Ok(RECEIPT)]);
        assert_eq!(send_usage_via(&f, 1790000000), Ok(Some("20261224-0123456789abcdef".into())));
        let sent = f.sent.borrow();
        assert_eq!(sent[1].0, "/v2/submit/usage");
        let text = String::from_utf8(sent[1].2.clone()).unwrap();
        let created: i64 = regex::Regex::new("\"created\":([0-9]+)").unwrap().captures(&text).unwrap()[1].parse().unwrap();
        assert!(text.ends_with(&format!(",\"body\":{{\"os\":\"{}\",\"from\":{},\"to\":{},\"counts\":[[\"dex.open\",1],[\"game.launch\",2],[\"game.launch.gen1\",1],[\"launcher.start\",1]]}}}}", os_name(), 1790000000 - 10 * DAY, created)), "{}", text);
        drop(sent);
        // Sent counts start again; the next try waits a day.
        assert!(read_usage().counts.is_empty());
        assert!(!usage_due(1790000000 + 100) && usage_due(1790000000 + DAY));
        // A refusal keeps the counts for the next day's try.
        count("move.done");
        let f = Fake::new(vec![Ok(CHALLENGE), Err(429)]);
        assert!(send_usage_via(&f, 1790000000 + DAY).is_err());
        assert_eq!(read_usage().counts.get("move.done"), Some(&1));
        // Off again drops what was kept.
        set_usage_on(false);
        assert!(!usage_file().exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn period_is_before_to_and_at_most_31_days() {
        assert_eq!(period_from(100, 200), 100);
        assert_eq!(period_from(300, 200), 199);
        assert_eq!(period_from(0, 200), 199);
        assert_eq!(period_from(1, 40 * DAY), 9 * DAY);
    }

    #[test]
    fn tests_never_send() {
        assert!(!may_send());
        assert!(send_pending_crash().is_err());
    }
}
