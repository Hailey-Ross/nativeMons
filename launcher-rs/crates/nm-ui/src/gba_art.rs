//! LibretroShots: runs a GBA ROM on mGBA's libretro core with no window or sound, pressing scripted buttons and
//! saving chosen frames as PNGs (--gba-art, a process of its own).

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_void, CString};
use std::path::Path;
use std::sync::Mutex;

#[repr(C)]
struct GameInfo { path: *const c_char, data: *const c_void, size: usize, meta: *const c_char }

struct State { format: i32, width: usize, height: usize, pitch: usize, frame: Vec<u8>, now: i32, held: Option<HashMap<i32, HashSet<u32>>>, dir: Option<CString> }
static STATE: Mutex<State> = Mutex::new(State { format: 0, width: 0, height: 0, pitch: 0, frame: Vec::new(), now: 0, held: None, dir: None });
fn st() -> std::sync::MutexGuard<'static, State> { STATE.lock().unwrap_or_else(|e| e.into_inner()) }

#[cfg(windows)]
fn open(core: &Path) -> *mut c_void {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" { fn LoadLibraryW(f: *const u16) -> *mut c_void; }
    let w: Vec<u16> = core.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe { LoadLibraryW(w.as_ptr()) }
}
#[cfg(windows)]
fn sym(lib: *mut c_void, name: &CString) -> *mut c_void {
    #[link(name = "kernel32")]
    extern "system" { fn GetProcAddress(l: *mut c_void, n: *const c_char) -> *mut c_void; }
    unsafe { GetProcAddress(lib, name.as_ptr()) }
}
#[cfg(not(windows))]
extern "C" { fn dlopen(f: *const c_char, flag: i32) -> *mut c_void; fn dlsym(l: *mut c_void, n: *const c_char) -> *mut c_void; }
#[cfg(not(windows))]
fn open(core: &Path) -> *mut c_void {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = CString::new(core.as_os_str().as_bytes()) else { return std::ptr::null_mut() };
    unsafe { dlopen(c.as_ptr(), 2) }
}
#[cfg(not(windows))]
fn sym(lib: *mut c_void, name: &CString) -> *mut c_void { unsafe { dlsym(lib, name.as_ptr()) } }

fn func(lib: *mut c_void, name: &str) -> Result<*mut c_void, String> {
    let p = sym(lib, &CString::new(name).unwrap_or_default());
    if p.is_null() { Err(format!("The core has no {}.", name)) } else { Ok(p) }
}

extern "C" fn env(cmd: u32, data: *mut c_void) -> bool {
    unsafe {
        match cmd {
            3 => { *(data as *mut bool) = true; true }                         // can dupe frames
            9 | 31 => { *(data as *mut *const c_char) = st().dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr()); true } // system and save folders
            10 => { let f = *(data as *const i32); st().format = f; (0..=2).contains(&f) }
            16 => true,                                                         // variables: defaults are fine
            17 => { *(data as *mut bool) = false; true }                       // no variable updates
            _ => false,
        }
    }
}
extern "C" fn video(data: *const c_void, w: u32, h: u32, pitch: usize) {
    if data.is_null() { return; }
    let mut s = st();
    s.width = w as usize; s.height = h as usize; s.pitch = pitch;
    let n = pitch * h as usize;
    s.frame.resize(n, 0);
    unsafe { std::ptr::copy_nonoverlapping(data as *const u8, s.frame.as_mut_ptr(), n) };
}
extern "C" fn sample(_l: i16, _r: i16) {}
extern "C" fn batch(_d: *const i16, n: usize) -> usize { n }
extern "C" fn poll() {}
extern "C" fn input(port: u32, device: u32, _index: u32, id: u32) -> i16 {
    let s = st();
    (port == 0 && device == 1 && s.held.as_ref().and_then(|m| m.get(&s.now)).is_some_and(|h| h.contains(&id))) as i16
}

fn save(file: &Path) -> std::io::Result<()> {
    let s = st();
    let mut b = nm_draw::bitmap::Bitmap::new(s.width as i32, s.height as i32);
    for y in 0..s.height {
        let o = y * s.pitch;
        for x in 0..s.width {
            let (r, g, bl) = if s.format == 1 {
                (s.frame[o + x * 4 + 2] as u32, s.frame[o + x * 4 + 1] as u32, s.frame[o + x * 4] as u32)
            } else {
                let v = s.frame[o + x * 2] as u32 | (s.frame[o + x * 2 + 1] as u32) << 8;
                if s.format == 2 { ((v >> 11 & 31) * 255 / 31, (v >> 5 & 63) * 255 / 63, (v & 31) * 255 / 31) } else { ((v >> 10 & 31) * 255 / 31, (v >> 5 & 31) * 255 / 31, (v & 31) * 255 / 31) }
            };
            b.data[y * s.width + x] = 0xFF00_0000 | r << 16 | g << 8 | bl;
        }
    }
    drop(s);
    b.save_png(file)
}

/// press: frame:button[:held frames], separated by ';'. shots: the frames to save. None when it worked.
pub fn run(core: &Path, rom: &Path, out: &Path, press: &str, shots: &HashSet<i32>, frames: i32) -> Option<String> {
    const BUTTONS: [(&str, u32); 8] = [("b", 0), ("select", 2), ("start", 3), ("up", 4), ("down", 5), ("left", 6), ("right", 7), ("a", 8)];
    {
        let mut s = st();
        for step in press.split(';').filter(|x| !x.is_empty() && *x != "-") {
            let f: Vec<&str> = step.split(':').collect();
            let (Some(at), Some(b)) = (f[0].parse::<i32>().ok(), f.get(1).and_then(|n| BUTTONS.iter().find(|x| x.0.eq_ignore_ascii_case(n)))) else { return Some(format!("Bad press step {}.", step)) };
            let hold = f.get(2).and_then(|h| h.parse().ok()).unwrap_or(6);
            for i in at..at + hold { s.held.get_or_insert_with(HashMap::new).entry(i).or_default().insert(b.1); }
        }
    }
    let lib = open(core);
    if lib.is_null() { return Some("The mGBA core couldn't be loaded.".into()); }
    if std::fs::create_dir_all(out).is_err() { return Some("The picture folder couldn't be made.".into()); }
    let work = out.join(".core");
    let _ = std::fs::create_dir_all(&work);
    st().dir = CString::new(work.to_string_lossy().as_bytes()).ok();
    let r = (|| -> Result<(), String> {
        type Set = extern "C" fn(*const c_void);
        type Void = extern "C" fn();
        let set = |name: &str, cb: *const c_void| -> Result<(), String> { let f: Set = unsafe { std::mem::transmute(func(lib, name)?) }; f(cb); Ok(()) };
        let void = |name: &str| -> Result<Void, String> { Ok(unsafe { std::mem::transmute::<*mut c_void, Void>(func(lib, name)?) }) };
        set("retro_set_environment", env as *const c_void)?;
        set("retro_set_video_refresh", video as *const c_void)?;
        set("retro_set_audio_sample", sample as *const c_void)?;
        set("retro_set_audio_sample_batch", batch as *const c_void)?;
        set("retro_set_input_poll", poll as *const c_void)?;
        set("retro_set_input_state", input as *const c_void)?;
        void("retro_init")?();
        let data = std::fs::read(rom).map_err(|e| e.to_string())?;
        let path = CString::new(rom.to_string_lossy().as_bytes()).unwrap_or_default();
        let info = GameInfo { path: path.as_ptr(), data: data.as_ptr() as *const c_void, size: data.len(), meta: std::ptr::null() };
        let load: extern "C" fn(*const GameInfo) -> bool = unsafe { std::mem::transmute(func(lib, "retro_load_game")?) };
        if !load(&info) { return Err("The core wouldn't load the ROM.".into()); }
        let run = void("retro_run")?;
        for now in 0..frames {
            st().now = now;
            run();
            if shots.contains(&now) && !st().frame.is_empty() { save(&out.join(format!("f-{:06}.png", now))).map_err(|e| e.to_string())?; }
        }
        void("retro_unload_game")?();
        void("retro_deinit")?();
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&work);
    r.err()
}

/// The --gba-art mode: <rom> <folder> <frames> <press> <shot,shot,...|every:<n>>; writes error.txt when it fails.
pub fn cli(argv: &[String]) -> i32 {
    let frames: i32 = argv[3].parse().unwrap_or(0);
    let shots: HashSet<i32> = match argv[5].strip_prefix("every:") {
        Some(n) => { let n = n.parse::<i32>().unwrap_or(1).max(1); (0..frames).filter(|i| i % n == 0).collect() }
        None => argv[5].split(',').filter_map(|x| x.parse().ok()).collect(),
    };
    let why = run(&nm_core::config::mgba_core(), Path::new(&argv[1]), Path::new(&argv[2]), &argv[4], &shots, frames);
    if let Some(w) = &why { let _ = std::fs::write(Path::new(&argv[2]).join("error.txt"), w); }
    if why.is_none() { 0 } else { 1 }
}
