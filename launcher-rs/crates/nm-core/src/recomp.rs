//! Recomp: 3DSrecomp+Zakuro. Each game's code is recompiled on the player's PC from their own dump into
//! state\3ds\recomp\<title id>.dll, which never leaves it. Line by line from the C# Recomp class.

use crate::config;
use crate::game_entry::GameEntry;
use crate::proc::{self, StartInfo};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// What Zakuro's COMPATIBILITY.md lists as playable recompiled, plus Moon.
const TITLES: [&str; 8] = ["0004000000055D00", "0004000000055E00", "000400000011C400", "000400000011C500", "0004000000164800", "0004000000175E00", "00040000001B5000", "00040000001B5100"];
pub const ZIG_VERSION: &str = "0.17.0";
/// This system's Zig: its folder, archive, checksum and size in MB, as Zakuro's zig.rs pins them.
fn zig_archive() -> Option<(&'static str, &'static str, &'static str, u32)> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => ("zig-x86_64-windows-0.17.0", ".zip", "b5663f69581dcf391293fbf16c06cb80d81d806545ce618b4d0bab7f0eb8c428", 100),
        ("windows", "aarch64") => ("zig-aarch64-windows-0.17.0", ".zip", "0a59d91fa1cb40cf068e9b0954434ce973500c7a2ea749f1e01af62cdab52d26", 96),
        ("linux", "x86_64") => ("zig-x86_64-linux-0.17.0", ".tar.xz", "1cbe9df9f27e6b78d14ccbca43b6703a404ef79ef1c463de901d7f088d4e2026", 57),
        ("linux", "aarch64") => ("zig-aarch64-linux-0.17.0", ".tar.xz", "9e8d11661d4ae3bd57702a3832781e23ad151dde5798e16a5ccd503f65234ff8", 53),
        ("macos", "x86_64") => ("zig-x86_64-macos-0.17.0", ".tar.xz", "4f9a1c5269aa17ebda5e6d3c2b89d6cbf36f7d2b22a0306e9ab98f25f95529c6", 59),
        ("macos", "aarch64") => ("zig-aarch64-macos-0.17.0", ".tar.xz", "b607e9b9234790a008116ae5bdb71c6243b84b9fb42a53a9e70fde41c06c536a", 54),
        _ => return None,
    })
}
pub fn zig_download_mb() -> u32 { zig_archive().map_or(100, |a| a.3) }
fn zakuro_dir() -> PathBuf { config::zakuro().parent().map(|p| p.to_path_buf()).unwrap_or_default() }
pub fn tool() -> PathBuf { zakuro_dir().join(crate::config::paths().exe("nativemons-recomp")) }
pub fn installed() -> bool { config::zakuro().is_file() && tool().is_file() }
pub fn supports(g: &GameEntry) -> bool { g.ctr.as_deref().is_some_and(|c| TITLES.contains(&c.to_uppercase().as_str())) }
pub fn dir() -> PathBuf { crate::ctr3ds_saves::root().join("recomp") }
fn ctr(g: &GameEntry) -> String { g.ctr.as_deref().unwrap_or("").to_uppercase() }
fn plain(g: &GameEntry) -> String { g.ctr_plain_rom.clone().unwrap_or_default() }
fn s(p: &Path) -> String { p.display().to_string() }
fn plus(p: &Path, suffix: &str) -> PathBuf { PathBuf::from(format!("{}{}", p.display(), suffix)) }
/// A randomized dump gets a build of its own, so its findings (beside its build) never mix with its game's.
fn key(g: &GameEntry) -> String { if g.randomized_dump.is_some() { format!("{}-{}", ctr(g), g.id) } else { ctr(g) } }
pub fn library_of(g: &GameEntry) -> PathBuf { dir().join(format!("{}.{}", key(g), std::env::consts::DLL_EXTENSION)) }
fn stamp_of(g: &GameEntry) -> PathBuf { dir().join(format!("{}.txt", key(g))) }
pub fn built(g: &GameEntry) -> bool { g.ctr.is_some() && library_of(g).is_file() && stamp_of(g).is_file() }
fn work() -> PathBuf { dir().join("work") }
fn cache() -> PathBuf { dir().join("cache") }
fn zig_home() -> PathBuf { crate::ctr3ds_saves::root().join(format!("zig-{}", ZIG_VERSION)) }
/// There while Zig unpacks: an unpacking cut short isn't taken for an installed Zig.
fn zig_unpacking() -> PathBuf { plus(&zig_home(), ".unpacking") }
pub fn zig_ready() -> bool { zig_exe().is_file() && !zig_unpacking().is_file() }
pub fn zig_exe() -> PathBuf { zig_home().join(zig_archive().map_or("zig", |a| a.0)).join(crate::config::paths().exe("zig")) }
pub fn fast() -> bool { config::read("3ds-build-speed.txt", "fast") != "quiet" }
pub fn set_fast(on: bool) { config::write("3ds-build-speed.txt", if on { "fast" } else { "quiet" }); }
fn processors() -> i32 { std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(1) }
pub fn cores() -> i32 { (if fast() { processors() - 1 } else { processors() / 2 }).clamp(1, 64) }
fn mask_of(c: i32) -> u64 { if c >= 64 { u64::MAX } else { (1u64 << c) - 1 } }
pub fn mask() -> u64 { mask_of(cores()) }
/// Measured on Pokemon Y: 17.5 minutes on 4 threads, 8.9 on 8, 5.2 on 16.
pub fn minutes(cores: i32) -> i32 {
    let work = if cores <= 8 { cores as f64 } else { 8.0 + (cores - 8) as f64 * 0.5 };
    ((72.0 / work).ceil() as i32).max(3)
}
/// Zakuro writes down where it had to interpret (beside the library); a rebuild covers those.
pub const IMPROVE_AFTER: i32 = 25;
pub fn hints_file(g: &GameEntry) -> PathBuf { library_of(g).with_extension("hints") }
pub fn hint_count(g: &GameEntry) -> i32 {
    std::fs::read_to_string(hints_file(g)).map(|t| config::lines(&t).iter().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')).count() as i32).unwrap_or(0)
}
/// Another dump of the game needs a build of its own.
fn rom_key(g: &GameEntry) -> String { g.roms.iter().find(|x| Some(&x.file) == g.ctr_plain_rom.as_ref()).map(|r| r.sha1.clone()).unwrap_or_default() }
static STATES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);
fn read_lines(p: &Path) -> Option<Vec<String>> { std::fs::read_to_string(p).ok().map(|t| config::lines(&t).into_iter().map(String::from).collect()) }
/// "ready", "old" (runs, a rebuild makes it better), "outdated" (this Zakuro can't run it) or "missing".
pub fn state(g: &GameEntry) -> String {
    let lib = library_of(g);
    let stamp = if stamp_of(g).is_file() { match read_lines(&stamp_of(g)) { Some(x) => x, None => return "missing".into() } } else { Vec::new() };
    if !lib.is_file() || stamp.is_empty() || stamp[0].trim() != rom_key(g) { return "missing".into(); }
    let mut better = stamp.len() > 1 && stamp[1].trim().parse::<i32>().is_ok_and(|covered| hint_count(g) - covered >= IMPROVE_AFTER)
        && gains(stamp.get(3).and_then(|c| c.trim().parse::<usize>().ok()), useful_count(g));
    let sk = shared_key(g);
    if !sk.is_empty() && (stamp.len() < 3 || stamp[2].trim() != sk) { better = true; }
    let key = format!("{}|{}|{}", s(&lib), crate::library::last_write_ticks(&lib), crate::library::last_write_ticks(&tool()));
    let known = STATES.lock().unwrap().get_or_insert_with(HashMap::new).get(&key).cloned();
    let known = match known {
        Some(k) => k,
        None => {
            let psi = StartInfo::new(tool(), &format!("check \"{}\"", s(&lib)));
            let k = match proc::run(&psi, 20) {
                Err(_) => return "missing".into(),
                Ok(f) => match f.code { None => return "outdated".into(), Some(0) => "ready", Some(4) => "old", Some(_) => "outdated" },
            };
            STATES.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, k.to_string());
            k.to_string()
        }
    };
    if known == "ready" && better { "old".into() } else { known }
}
/// Whether a rebuild would take in anything: findings 3dsrecomp skips (inside code it has) change no build. Not
/// checked yet, it rebuilds as before; a build stamped before this counted all of them.
fn gains(covered: Option<usize>, useful: Option<usize>) -> bool {
    match (covered, useful) { (_, None) => true, (Some(c), Some(u)) => u > c, (None, Some(u)) => u > 0 }
}
/// After a session, off the UI thread: the findings pruned again once they grew enough to matter, so state() and the
/// game page see what a rebuild or a share would actually take in.
pub fn check_findings(g: &GameEntry) {
    let Some(stamp) = read_lines(&stamp_of(g)) else { return };
    if stamp.len() > 1 && stamp[1].trim().parse::<i32>().is_ok_and(|covered| hint_count(g) - covered >= IMPROVE_AFTER) { let _ = useful_hints(g); }
}
fn useful_mark(g: &GameEntry) -> String { useful_count(g).map(|n| n.to_string()).unwrap_or_default() }
/// After a session: ask to share once the findings grew by IMPROVE_AFTER since the last answer.
/// A randomized run's findings are never shared: its data, and maybe its code, aren't the game's.
pub fn may_share(g: &GameEntry) -> bool { !g.is_run() }
pub const RUN_NOT_SHARED: &str = "A randomized run's findings aren't shared: its game data isn't the original's.";
pub fn ask_to_share() -> bool { config::read("zakuro-share-ask.txt", "on") != "never" }
pub fn set_ask_to_share(on: bool) { config::write("zakuro-share-ask.txt", if on { "on" } else { "never" }); }
/// Runs the prune (slow): only off the UI thread.
pub fn should_ask_share(g: &GameEntry) -> bool {
    if !may_share(g) { return false; }
    let last = config::read(&format!("zakuro-share-answered-{}.txt", g.id), "0").parse::<i32>().unwrap_or(0);
    if !ask_to_share() || hint_count(g) - last < IMPROVE_AFTER { return false; }
    let new = share_hints(g).map_or(0, |v| v.len());
    new > config::read(&shared_count_file(g), "0").parse::<usize>().unwrap_or(0)
}
pub fn answered(g: &GameEntry) {
    config::write(&format!("zakuro-share-answered-{}.txt", g.id), &hint_count(g).to_string());
    if let Some(n) = share_count(g) { config::write(&shared_count_file(g), &n.to_string()); }
}
fn shared_count_file(g: &GameEntry) -> String { format!("zakuro-share-new-{}.txt", g.id) }
/// Findings that may not be this dump's: from another dump of the game, or from before Zakuro stopped writing them down
/// with an update or a mod. The player's own builds still use them; they're never shared.
fn older_file(g: &GameEntry) -> PathBuf { dir().join(format!("{}.older.txt", key(g))) }
fn older_mark(g: &GameEntry) -> String { format!("# 1 {}", rom_key(g)) }
/// None when they weren't set aside for this dump yet.
fn older(g: &GameEntry) -> Option<HashSet<String>> {
    let lines = read_lines(&older_file(g))?;
    (lines.first()?.trim() == older_mark(g).trim()).then(|| lines[1..].iter().map(|l| l.trim().to_uppercase()).collect())
}
/// Before Zakuro starts: what it wrote down until now is set aside, once per dump.
pub fn set_aside_older(g: &GameEntry) {
    if older(g).is_some() { return; }
    let mut lines = vec![older_mark(g)];
    lines.extend(read_lines(&hints_file(g)).unwrap_or_default().into_iter().filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#')));
    let _ = std::fs::create_dir_all(dir());
    if config::write_all_lines(&older_file(g), &lines).is_ok() { config::write(&shared_count_file(g), "0"); }
}
fn not_older(g: &GameEntry, found: Vec<String>) -> Vec<String> {
    let Some(old) = older(g) else { return Vec::new() };
    found.into_iter().filter(|a| !old.contains(&a.to_uppercase())).collect()
}
/// How many findings can be shared, when the prune ran on the current list.
pub fn share_count(g: &GameEntry) -> Option<usize> {
    if older(g).is_none_or(|o| o.len() as i32 >= hint_count(g)) { return Some(0); }
    read_useful(g).map(|v| not_older(g, v).len())
}
/// What the pages say was found: until the prune ran, all but the older ones.
pub fn share_shown(g: &GameEntry) -> usize {
    share_count(g).unwrap_or_else(|| (hint_count(g) as usize).saturating_sub(older(g).map_or(0, |o| o.len())))
}
/// The findings to share: worth it for a build, and surely this dump's. Slow the first time, as useful_hints.
pub fn share_hints(g: &GameEntry) -> Result<Vec<String>, String> {
    set_aside_older(g);
    if share_count(g) == Some(0) { return Ok(Vec::new()); }
    Ok(not_older(g, useful_hints(g)?))
}
/// Zakuro also writes down jumps into the middle of code the build has, which no build can use: 3dsrecomp skips hints
/// inside functions it already found. The findings worth sharing are what the same prune the shared lists get keeps.
fn useful_file(g: &GameEntry) -> PathBuf { dir().join(format!("{}.useful.hints", key(g))) }
fn useful_of(g: &GameEntry) -> PathBuf { dir().join(format!("{}.useful.of", key(g))) }
fn read_useful(g: &GameEntry) -> Option<Vec<String>> {
    if std::fs::read_to_string(useful_of(g)).ok()?.trim() != hint_count(g).to_string() { return None; }
    let re = regex::Regex::new("^[0-9A-Fa-f]{8}$").unwrap();
    Some(config::lines(&std::fs::read_to_string(useful_file(g)).ok()?).iter().map(|l| l.trim().to_string()).filter(|l| re.is_match(l)).collect())
}
/// How many findings are worth sharing, when the prune ran on the current list.
pub fn useful_count(g: &GameEntry) -> Option<usize> { read_useful(g).map(|v| v.len()) }
/// The findings worth sharing, pruned against the player's own dump (slow the first time: it reads the game's code).
pub fn useful_hints(g: &GameEntry) -> Result<Vec<String>, String> {
    if hint_count(g) == 0 { return Ok(Vec::new()); }
    if let Some(v) = read_useful(g) { return Ok(v); }
    let raw = hint_count(g);
    let _ = std::fs::remove_file(useful_of(g));
    let psi = StartInfo::new(tool(), &format!("prune \"{}\" \"{}\" \"{}\"", plain(g), s(&hints_file(g)), s(&useful_file(g))));
    let f = proc::run(&psi, 600).map_err(|e| e.to_string())?;
    if f.code != Some(0) {
        let why = format!("{}\n{}", f.out, f.err).lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
        return Err(if why.is_empty() { "the findings couldn't be checked".into() } else { why });
    }
    std::fs::write(useful_of(g), raw.to_string()).map_err(|e| e.to_string())?;
    read_useful(g).ok_or_else(|| "the checked findings couldn't be read".into())
}
/// "<title id>-<code hash>" of the dump, which names a shared list; None when it can't be read.
pub fn code_id(g: &GameEntry) -> Option<String> {
    let psi = StartInfo::new(tool(), &format!("id \"{}\"", plain(g)));
    let f = proc::run(&psi, 24 * 3600).ok()?;
    let m = regex::Regex::new(r"nativemons: id ([0-9A-F]{16}) ([0-9A-F]{16})").unwrap().captures(&f.out)?;
    Some(format!("{}-{}", &m[1], &m[2]))
}
/// Which launcher and Zakuro made a shared list, so a bad Zakuro build's lists can be found again.
pub fn share_versions() -> String {
    let zakuro = std::fs::read(zakuro_dir().join("NATIVEMONS-BUILD.txt")).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
        .and_then(|t| regex::Regex::new(r"/tree/([0-9a-f]{9})").unwrap().captures(&t).map(|m| m[1].to_string())).unwrap_or_default();
    format!("nativeMons {}, Zakuro {}", crate::updater::installed_label(), if zakuro.is_empty() { "unknown" } else { &zakuro })
}
/// The addresses alone, for sharing: one per line. .txt, since GitHub refuses a .hints attachment.
pub fn share_file(g: &GameEntry, code_id: &str) -> Result<PathBuf, String> {
    if !may_share(g) { return Err(RUN_NOT_SHARED.into()); }
    let keep = share_hints(g)?;
    if keep.is_empty() { return Err(NOTHING_TO_SHARE.into()); }
    let to = dir().join("share").join(format!("{}.hints.txt", code_id));
    std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
    config::write_all_lines(&to, &keep).map_err(|e| e.to_string())?;
    Ok(to)
}
pub const NOTHING_TO_SHARE: &str = "There's nothing new to share: every place Zakuro found is inside code 3dsrecomp already builds, or is from before the launcher could tell it belongs to this exact dump.";

// ---------- shared findings ----------
const HINTS_BRANCH: &str = "https://raw.githubusercontent.com/Hailey-Ross/zakuro/nativemons-hints/";
pub fn shared_dir() -> PathBuf { dir().join("shared-hints") }
fn packaged_hints() -> PathBuf { zakuro_dir().join("hints") }
fn code_id_file(g: &GameEntry) -> PathBuf { dir().join(format!("{}.codeid", key(g))) }
pub fn known_code_id(g: &GameEntry) -> Option<String> { std::fs::read_to_string(code_id_file(g)).ok().map(|t| t.trim().to_string()) }
/// Worked out once per built game, off the window's thread: it reads the dump.
pub fn learn_code_id(g: &GameEntry) {
    if known_code_id(g).is_some() || !library_of(g).is_file() { return; }
    if let Some(id) = code_id(g) { let _ = std::fs::write(code_id_file(g), id); }
}
fn hints_files(dir: &Path) -> Vec<PathBuf> {
    match std::fs::read_dir(dir) { Ok(rd) => rd.flatten().map(|e| e.path()).filter(|p| p.is_file() && p.to_string_lossy().to_lowercase().ends_with(".hints")).collect(), Err(_) => Vec::new() }
}
fn hints_dir() -> PathBuf { if shared_dir().is_dir() && !hints_files(&shared_dir()).is_empty() { shared_dir() } else { packaged_hints() } }
/// The shared list this game's build would take in, by its checksum; "" when there's none.
pub fn shared_key(g: &GameEntry) -> String {
    match known_code_id(g) { None => String::new(), Some(id) => crate::save_guard::hash_of(&hints_dir().join(format!("{}.hints", id))) }
}
fn hint_text(data: &[u8]) -> bool {
    let re = regex::Regex::new("^[0-9A-F]{8}$").unwrap();
    data.iter().map(|&b| if b < 128 { b as char } else { '?' }).collect::<String>().split('\n').all(|raw| { let l = raw.trim(); l.is_empty() || l.starts_with('#') || re.is_match(l) })
}
/// Downloads the shared lists that changed (read only). None when done, or why not.
pub fn check_shared_hints() -> Option<String> {
    let r = (|| -> Result<(), String> {
        std::fs::create_dir_all(shared_dir()).map_err(|e| e.to_string())?;
        let index = crate::net::download_string(&format!("{}index.txt", HINTS_BRANCH), None)?;
        let re = regex::Regex::new(r"^([0-9A-F]{16})-[0-9A-F]{16}\.hints ([0-9a-f]{64})$").unwrap();
        for line in index.split('\n') {
            let Some(m) = re.captures(line.trim()) else { continue };
            if !TITLES.contains(&&m[1]) { continue; }
            let name = line.trim().split(' ').next().unwrap_or("").to_string();
            let want = m[2].to_uppercase();
            let local = shared_dir().join(&name);
            if crate::save_guard::hash_of(&local) == want { continue; }
            let tmp = plus(&local, ".dl");
            crate::net::download_file(&format!("{}hints/{}", HINTS_BRANCH, name), &tmp, None, &mut |_| {})?;
            let data = std::fs::read(&tmp).map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(&tmp);
            if data.len() > (2 << 20) || crate::save_guard::hash_of_bytes(&data) != want || !hint_text(&data) { continue; }
            let new = plus(&local, ".new");
            std::fs::write(&new, &data).map_err(|e| e.to_string())?;
            if local.is_file() { std::fs::remove_file(&local).map_err(|e| e.to_string())?; }
            std::fs::rename(&new, &local).map_err(|e| e.to_string())?;
        }
        // The lists this Zakuro came with, until the branch has its own of them.
        for f in hints_files(&packaged_hints()) {
            let to = shared_dir().join(f.file_name().unwrap());
            if !to.is_file() { std::fs::copy(&f, &to).map_err(|e| e.to_string())?; }
        }
        Ok(())
    })();
    r.err()
}
pub fn shared_hint_files() -> Vec<PathBuf> { hints_files(&shared_dir()) }

/// Zig, the C compiler, downloaded once and checked against its pinned checksum (the one Zakuro pins).
pub fn ensure_zig() -> Option<String> {
    let Some((name, ext, sha, _)) = zig_archive() else { return Some("Zig has no build for this system, so 3DS games can't be built here.".into()) };
    let (zip, temp) = (plus(&zig_home(), &format!(".download{ext}")), plus(&zig_home(), ".new"));
    let r = (|| -> Result<Option<String>, String> {
        let io = |x: std::io::Error| x.to_string();
        if zig_ready() { return Ok(None); }
        std::fs::create_dir_all(crate::ctr3ds_saves::root()).map_err(io)?;
        crate::net::download_file(&format!("https://ziglang.org/download/{ZIG_VERSION}/{name}{ext}"), &zip, None, &mut |_| {})?;
        if crate::save_guard::hash_of(&zip).to_lowercase() != sha { return Ok(Some("The download wasn't the expected file, so it wasn't used.".into())); }
        // Unpacked in place: a virus scanner still reading the new files blocks moving their folder.
        std::fs::write(zig_unpacking(), "").map_err(io)?;
        if zig_home().is_dir() { std::fs::remove_dir_all(zig_home()).map_err(io)?; }
        if ext == ".zip" { crate::zips::extract_all(&s(&zip), &zig_home())?; } else {
            std::fs::create_dir_all(zig_home()).map_err(io)?;
            let ok = std::process::Command::new("tar").arg("-xJf").arg(&zip).arg("-C").arg(zig_home()).status().map_err(|x| format!("tar could not start, {x}"))?.success();
            if !ok { return Err("tar could not unpack Zig.".into()); }
        }
        if zig_exe().is_file() { std::fs::remove_file(zig_unpacking()).map_err(io)?; return Ok(None); }
        let _ = std::fs::remove_dir_all(zig_home());
        Ok(Some(format!("The download was missing {}.", crate::config::paths().exe("zig"))))
    })();
    let _ = std::fs::remove_file(&zip);
    if temp.is_dir() { let _ = std::fs::remove_dir_all(&temp); }
    match r { Ok(x) => x, Err(x) => Some(x) }
}

// ---------- builds ----------
pub fn build_start(g: &GameEntry) -> std::io::Result<StartInfo> {
    let _ = std::fs::remove_file(stamp_of(g));
    build_into(g, &library_of(g), &work())
}
fn build_into(g: &GameEntry, library: &Path, work: &Path) -> std::io::Result<StartInfo> {
    std::fs::create_dir_all(dir())?;
    if work.is_dir() { std::fs::remove_dir_all(work)?; }
    let shared = hints_dir();
    // A first build doesn't know the dump's code id yet, but the tool still takes in its shared list: "?" has the
    // key worked out once the build is done, or the next play would rebuild for a list it already covers.
    let key = shared_key(g);
    let key = if key.is_empty() && has_list_for(g, &shared) { "?".to_string() } else { key };
    let _ = std::fs::write(plus(library, ".shared"), key);
    let mut args = format!("build \"{}\" \"{}\" \"{}\" --cache \"{}\"", plain(g), s(work), s(library), s(&cache()));
    if shared.is_dir() { args += &format!(" --shared-hints \"{}\"", s(&shared)); }
    let mut psi = StartInfo::new(tool(), &args);
    psi.cwd = Some(dir());
    let sep = if cfg!(windows) { ";" } else { ":" };
    psi.set_env("PATH", &format!("{}{}{}", s(zig_exe().parent().unwrap()), sep, std::env::var("PATH").unwrap_or_default()));
    let appdata = dir().join("appdata");
    let hints_for = appdata.join("3dsrecomp").join(format!("{}.hints", ctr(g)));
    std::fs::create_dir_all(hints_for.parent().unwrap())?;
    if hints_file(g).is_file() { std::fs::copy(hints_file(g), &hints_for)?; } else if hints_for.is_file() { std::fs::remove_file(&hints_for)?; }
    // 3dsrecomp reads <title id>.hints from its data folder: %APPDATA% on Windows, XDG_DATA_HOME elsewhere.
    psi.set_env(if cfg!(windows) { "APPDATA" } else { "XDG_DATA_HOME" }, &s(&appdata));
    psi.set_env("CC", "zig cc");
    psi.set_env("NATIVEMONS_RECOMP_COMPILER", &format!("zig {}", ZIG_VERSION));
    psi.set_env("ZIG_GLOBAL_CACHE_DIR", &s(&dir().join("zig-cache")));
    psi.set_env("ZIG_LOCAL_CACHE_DIR", &s(&dir().join("zig-cache")));
    Ok(psi)
}
/// Directory.GetFiles(Dir, pattern) for "*.pdb", "*.lib", "*.part": deleted, each on its own.
fn delete_leftovers() {
    let Ok(rd) = std::fs::read_dir(dir()) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_lowercase();
        if e.path().is_file() && [".pdb", ".lib", ".part"].iter().any(|x| n.ends_with(x)) { let _ = std::fs::remove_file(e.path()); }
    }
}
/// The generated C and objects are deleted either way: only the library and the cache stay.
pub fn finish(g: &GameEntry, code: i32) -> bool {
    let ok = code == 0 && library_of(g).is_file();
    if work().is_dir() { let _ = std::fs::remove_dir_all(work()); }
    // Zig's own cache repeats ours and grew to 7 GB over six games: it goes after every build.
    if dir().join("zig-cache").is_dir() { let _ = std::fs::remove_dir_all(dir().join("zig-cache")); }
    // The linker's debug file (about 750 MB) and import library aren't needed to play.
    delete_leftovers();
    let used = used_shared(&library_of(g));
    let used = if ok { settle_key(g, used) } else { used };
    if ok { let _ = config::write_all_lines(&stamp_of(g), &[rom_key(g), hint_count(g).to_string(), used, useful_mark(g)]); }
    else if library_of(g).is_file() && code != 0 { let _ = std::fs::remove_file(library_of(g)); }
    prune_cache(3 << 30);
    ok
}
fn used_shared(library: &Path) -> String {
    let f = plus(library, ".shared");
    let k = if f.is_file() { match std::fs::read_to_string(&f) { Ok(t) => t.trim().to_string(), Err(_) => return String::new() } } else { String::new() };
    if std::fs::remove_file(&f).is_err() && f.exists() { return String::new(); }
    k
}
fn has_list_for(g: &GameEntry, dir: &Path) -> bool {
    let pre = format!("{}-", ctr(g));
    hints_files(dir).iter().any(|p| p.file_name().is_some_and(|n| n.to_string_lossy().to_uppercase().starts_with(&pre)))
}
/// A "?" left by a first build becomes the key of the list it took in (the code id is read now, once).
fn settle_key(g: &GameEntry, used: String) -> String {
    if used != "?" { return used; }
    learn_code_id(g);
    shared_key(g)
}

// ---------- quiet builds in the background ----------
struct Quiet { pid: u32, game: GameEntry, suspended: bool }
static QUIET: Mutex<Option<Quiet>> = Mutex::new(None);
static QUEUED: Mutex<VecDeque<GameEntry>> = Mutex::new(VecDeque::new());
static PROGRESS: AtomicU32 = AtomicU32::new(0);
pub static FAKE_RUNNING: AtomicBool = AtomicBool::new(false);
struct Banner { title: Option<String>, verb: String, done_at: Option<Instant> }
static BANNER: Mutex<Banner> = Mutex::new(Banner { title: None, verb: String::new(), done_at: None });
/// A dry-run replay's notes of what would start in the background (Some while it runs).
pub static DRY: Mutex<Option<Vec<String>>> = Mutex::new(None);

/// For the launcher's banner: title, verb ("Building" or "Improving"), progress, seconds since one finished.
pub struct BannerState { pub title: Option<String>, pub verb: String, pub progress: f32, pub done_ago: Option<f64>, pub running: bool, pub paused: bool }
pub fn banner() -> BannerState {
    let b = BANNER.lock().unwrap();
    BannerState { title: b.title.clone(), verb: if b.verb.is_empty() { "Improving".into() } else { b.verb.clone() }, progress: quiet_progress(), done_ago: b.done_at.map(|t| t.elapsed().as_secs_f64()), running: busy() || FAKE_RUNNING.load(Ordering::SeqCst), paused: paused() && busy() }
}

// ---------- Light mode: paused while a game plays (user, 2026-11-25; Rust only) ----------
static PAUSED: AtomicBool = AtomicBool::new(false);
pub fn paused() -> bool { PAUSED.load(Ordering::SeqCst) }
/// Pauses the background builds (the running one is suspended with everything it started, the queue waits) or lets
/// them go on. Nothing is cancelled.
pub fn set_paused(on: bool) {
    if PAUSED.swap(on, Ordering::SeqCst) == on { return; }
    // Under the lock, and only when it changes: a build starting meanwhile checks the same flag.
    if let Some(q) = QUIET.lock().unwrap().as_mut() { if q.suspended != on { suspend_tree(q.pid, on); q.suspended = on; } }
    if !on { next_queued(); }
}
/// The process and its descendants, found by parent ids; twice, for children started while the first pass ran.
fn suspend_tree(root: u32, on: bool) {
    let mut done: Vec<u32> = Vec::new();
    for _ in 0..2 {
        let all = proc::processes();
        let mut tree = vec![root];
        let mut i = 0;
        while i < tree.len() { let p = tree[i]; for x in all.iter().filter(|x| x.parent == p && x.id != p) { if !tree.contains(&x.id) { tree.push(x.id); } } i += 1; }
        for p in tree { if !done.contains(&p) { suspend_one(p, on); done.push(p); } }
    }
}
#[cfg(windows)]
fn suspend_one(pid: u32, on: bool) {
    #[link(name = "kernel32")]
    extern "system" { fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize; fn CloseHandle(h: isize) -> i32; }
    #[link(name = "ntdll")]
    extern "system" { fn NtSuspendProcess(h: isize) -> i32; fn NtResumeProcess(h: isize) -> i32; }
    unsafe {
        let h = OpenProcess(0x0800, 0, pid);
        if h == 0 { return; }
        if on { NtSuspendProcess(h); } else { NtResumeProcess(h); }
        CloseHandle(h);
    }
}
#[cfg(not(windows))]
fn suspend_one(pid: u32, on: bool) { let _ = proc::run(&StartInfo::new("kill", &format!("-{} {}", if on { "STOP" } else { "CONT" }, pid)), 5); }
pub fn quiet_progress() -> f32 { f32::from_bits(PROGRESS.load(Ordering::SeqCst)) }
fn set_progress(p: f32) { PROGRESS.store(p.to_bits(), Ordering::SeqCst); }
pub fn banner_showing() -> bool { let b = banner(); b.running || b.done_ago.is_some_and(|a| a < 5.0) }
pub fn busy() -> bool { QUIET.lock().unwrap().is_some() }
fn next(g: &GameEntry) -> PathBuf { plus(&library_of(g), ".next") }
fn quiet_work() -> PathBuf { dir().join("work-quiet") }
pub fn improving(g: &GameEntry) -> bool { QUIET.lock().unwrap().as_ref().is_some_and(|q| q.game.id == g.id) }
pub fn queued(g: &GameEntry) -> bool { QUEUED.lock().unwrap().iter().any(|x| x.id == g.id) }
/// New games found at start-up, built one by one in the background.
pub fn build_quietly(games: &[GameEntry]) {
    { let mut q = QUEUED.lock().unwrap(); for g in games { if !q.iter().any(|x| x.id == g.id) { q.push_back(g.clone()); } } }
    next_queued();
}
fn next_queued() {
    if busy() || paused() { return; }
    let mut pick: Option<(GameEntry, bool)> = None;
    {
        let mut q = QUEUED.lock().unwrap();
        while pick.is_none() {
            let Some(c) = q.pop_front() else { break };
            let st = state(&c);
            if st == "missing" || st == "outdated" { pick = Some((c, true)); } else if st == "old" { pick = Some((c, false)); }
        }
    }
    if let Some((g, first)) = pick { improve_quietly_as(&g, first); }
}
/// While paused it waits in the queue (as an "old" game, it's picked as an improvement then).
pub fn improve_quietly(g: &GameEntry) {
    if paused() { let mut q = QUEUED.lock().unwrap(); if !q.iter().any(|x| x.id == g.id) { q.push_back(g.clone()); } return; }
    improve_quietly_as(g, false);
}
fn improve_quietly_as(g: &GameEntry, first: bool) {
    if busy() || !zig_ready() { return; }
    let st = state(g);
    if st != if first { state(g) } else { "old".to_string() } { return; }
    if first && crate::ctr_header_fix::needs(&plain(g)) { return; }
    let covered = format!("{}\n{}", hint_count(g), useful_mark(g));
    let Ok(mut psi) = build_into(g, &next(g), &quiet_work()) else { return };
    psi.idle = Some(mask_of((processors() / 2).clamp(1, 64)));
    let verb = if first { "Building" } else { "Improving" };
    if let Some(d) = DRY.lock().unwrap().as_mut() { d.push(proc::dry_line(&format!("{} {}", verb, g.title), &psi, false)); return; }
    set_progress(0.0);
    { let mut b = BANNER.lock().unwrap(); b.title = Some(g.title.clone()); b.verb = verb.into(); }
    let mut q = QUIET.lock().unwrap();
    let Ok(mut child) = proc::command_for(&psi).spawn() else { return };
    proc::apply_priority(&child, &psi);
    if let Some(out) = child.stdout.take() {
        std::thread::spawn(move || {
            use std::io::BufRead;
            let re = regex::Regex::new(r"^nativemons: (\d+) ").unwrap();
            for l in std::io::BufReader::new(out).lines().map_while(Result::ok) { if let Some(m) = re.captures(&l) { if let Ok(p) = m[1].parse::<i32>() { set_progress(p as f32 / 100.0); } } }
        });
    }
    if let Some(mut err) = child.stderr.take() { std::thread::spawn(move || { let _ = std::io::copy(&mut err, &mut std::io::sink()); }); }
    let suspended = paused();
    if suspended { suspend_tree(child.id(), true); }
    *q = Some(Quiet { pid: child.id(), game: g.clone(), suspended });
    drop(q);
    let g = g.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        let ok = code == 0 && next(&g).is_file();
        if quiet_work().is_dir() { let _ = std::fs::remove_dir_all(quiet_work()); }
        delete_leftovers();
        if dir().join("zig-cache").is_dir() { let _ = std::fs::remove_dir_all(dir().join("zig-cache")); }
        if ok {
            let _ = std::fs::write(plus(&next(&g), ".covers"), covered);
            swap_in(&g);
            BANNER.lock().unwrap().done_at = Some(Instant::now());
        } else {
            let _ = std::fs::remove_file(next(&g));
            let _ = std::fs::remove_file(plus(&next(&g), ".shared"));
        }
        *QUIET.lock().unwrap() = None;
        next_queued();
    });
}
/// The improved library takes over unless Zakuro has the old one open; then at the next Play.
pub fn swap_in(g: &GameEntry) {
    let n = next(g);
    if !n.is_file() || crate::saves::emu_running(&proc::processes(), &crate::emu3ds::ZAKURO) { return; }
    let _ = (|| -> std::io::Result<()> {
        let covers_f = plus(&n, ".covers");
        // "<raw>\n<pruned>" since the pruned count; one line before.
        let covers = if covers_f.is_file() { std::fs::read_to_string(&covers_f)? } else { format!("{}\n{}", hint_count(g), useful_mark(g)) };
        let mut covers = covers.lines().map(|l| l.trim().to_string());
        let (raw, pruned) = (covers.next().unwrap_or_default(), covers.next().unwrap_or_default());
        let used = used_shared(&n);
        std::fs::create_dir_all(dir())?;
        // Moved over the old one in a single step: a full drive leaves the old one working.
        std::fs::rename(&n, library_of(g))?;
        let used = settle_key(g, used);
        if covers_f.exists() { std::fs::remove_file(&covers_f)?; }
        config::write_all_lines(&stamp_of(g), &[rom_key(g), raw, used, pruned])
    })();
}
/// A quiet rebuild cut off by the launcher closing leaves its work folder: cleared at start.
pub fn clear_leftovers() {
    if busy() { return; }
    if quiet_work().is_dir() { let _ = std::fs::remove_dir_all(quiet_work()); }
    if work().is_dir() { let _ = std::fs::remove_dir_all(work()); }
}
pub fn stop_quiet() {
    QUEUED.lock().unwrap().clear();
    let q = QUIET.lock().unwrap().as_ref().map(|q| (q.pid, q.game.clone()));
    let Some((pid, g)) = q else { return };
    stop(pid);
    if quiet_work().is_dir() { let _ = std::fs::remove_dir_all(quiet_work()); }
    let _ = std::fs::remove_file(next(&g));
}
/// The process and everything it started (taskkill /T /F).
pub fn stop(pid: u32) {
    let psi = if cfg!(windows) { StartInfo::new("taskkill", &format!("/T /F /PID {}", pid)) } else { StartInfo::new("kill", &format!("-9 {}", pid)) };
    let _ = proc::run(&psi, 15);
}
/// The newest pieces stay; past the cap the oldest go.
fn prune_cache(cap: u64) {
    let Ok(rd) = std::fs::read_dir(cache()) else { return };
    let mut files: Vec<(PathBuf, u64, i64)> = rd.flatten().filter(|e| e.path().is_file()).map(|e| { let p = e.path(); let len = e.metadata().map(|m| m.len()).unwrap_or(0); let t = crate::library::last_write_ticks(&p); (p, len, t) }).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.2));
    let mut total = 0u64;
    for (p, len, _) in files {
        total += len;
        if total > cap || p.to_string_lossy().ends_with(".part") { let _ = std::fs::remove_file(&p); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masks_minutes_and_the_dry_note() {
        assert_eq!(mask_of(1), 1);
        assert_eq!(mask_of(27), 0x7FF_FFFF);
        assert_eq!(mask_of(64), u64::MAX);
        assert_eq!(minutes(4), 18);
        assert_eq!(minutes(27), 5);
        assert_eq!(minutes(64), 3);
        let mut psi = StartInfo::new("tool.exe", "build \"a\"");
        psi.idle = Some(mask_of(14));
        assert_eq!(proc::dry_line("Building Pokemon X", &psi, false), "Building Pokemon X | tool.exe | build \"a\" |  |  | idle 3FFF");
    }
    /// A randomized dump has its own build, stamp and findings, so playing it never adds to its game's list; no run shares.
    #[test]
    fn a_randomized_dump_keeps_its_findings_apart() {
        let _turn = crate::config::state_test_lock();
        let x = GameEntry { id: "x".into(), ctr: Some("0004000000055D00".into()), ..Default::default() };
        let r = GameEntry { id: "x-randomized-abc123".into(), base_id: Some("x".into()), randomized_dump: Some(vec!["wild".into()]), ..x.clone() };
        for (a, b) in [(library_of(&x), library_of(&r)), (hints_file(&x), hints_file(&r)), (stamp_of(&x), stamp_of(&r)), (useful_file(&x), useful_file(&r)), (code_id_file(&x), code_id_file(&r))] {
            assert_ne!(a, b);
            assert_eq!(a.parent(), b.parent());
        }
        assert_eq!(hints_file(&r).file_name().unwrap().to_string_lossy(), "0004000000055D00-x-randomized-abc123.hints");
        let v = GameEntry { id: "x-random-abc123".into(), variant_seed: Some("00ABC123".into()), ..x.clone() };
        assert_eq!(library_of(&v), library_of(&x), "a variant plays its game's build");
        assert!(may_share(&x) && !may_share(&r) && !may_share(&v));
        assert!(!should_ask_share(&r) && !should_ask_share(&v));
        assert_eq!(share_file(&r, "0004000000055D00-1"), Err(RUN_NOT_SHARED.to_string()));
    }
    /// A first build (code id not known yet) that took in a shared list stamps that list's key, so it isn't "old".
    #[test]
    fn a_first_build_keeps_the_key_of_the_list_it_took_in() {
        let _turn = crate::config::state_test_lock();
        // The same state folder as submit's test: both set it, so it must be the same value.
        std::env::set_var("NATIVEMONS_STATE", std::env::temp_dir().join(format!("nm-submit-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
        let mut g = GameEntry { id: "y".into(), ctr: Some("0004000000055E00".into()), ..Default::default() };
        let list = shared_dir().join("0004000000055E00-44AAED65F8BC70C9.hints");
        std::fs::create_dir_all(shared_dir()).unwrap();
        std::fs::write(&list, "00100000\n").unwrap();
        let lib = dir().join("0004000000055E00.dll");
        build_into(&g, &lib, &dir().join("work-test")).unwrap();
        assert_eq!(std::fs::read_to_string(plus(&lib, ".shared")).unwrap(), "?");
        // Once built, the code id is read (here as learn_code_id writes it) and the key is the list's.
        std::fs::write(code_id_file(&g), "0004000000055E00-44AAED65F8BC70C9").unwrap();
        let key = settle_key(&g, used_shared(&lib));
        assert!(!key.is_empty());
        assert_eq!(key, crate::save_guard::hash_of(&list));
        // A game with no shared list keeps an empty key, as before.
        g.id = "x".into();
        g.ctr = Some("0004000000055D00".into());
        build_into(&g, &dir().join("0004000000055D00.dll"), &dir().join("work-test")).unwrap();
        assert_eq!(settle_key(&g, used_shared(&dir().join("0004000000055D00.dll"))), "");
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
    }    /// The pruned list is used only for the findings it was made from: once Zakuro writes down more, it's checked again.
    #[test]
    fn the_pruned_list_follows_the_findings() {
        let _turn = crate::config::state_test_lock();
        std::env::set_var("NATIVEMONS_STATE", std::env::temp_dir().join(format!("nm-submit-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
        let g = GameEntry { id: "x".into(), ctr: Some("0004000000055D00".into()), ..Default::default() };
        std::fs::create_dir_all(dir()).unwrap();
        assert_eq!(useful_hints(&g), Ok(Vec::new()));
        std::fs::write(hints_file(&g), "# where Zakuro interpreted\n00100001\n00100104\n00100200\n").unwrap();
        assert_eq!(useful_count(&g), None);
        std::fs::write(useful_file(&g), "00100104\nnot an address\n").unwrap();
        std::fs::write(useful_of(&g), "3").unwrap();
        assert_eq!(useful_count(&g), Some(1));
        assert_eq!(useful_hints(&g), Ok(vec!["00100104".to_string()]));
        // More findings: the old prune no longer counts.
        std::fs::write(hints_file(&g), "00100001\n00100104\n00100200\n00100300\n").unwrap();
        assert_eq!(useful_count(&g), None);
        // A shared list built from it is the pruned one; none worth sharing makes no file.
        std::fs::write(useful_of(&g), "4").unwrap();
        // Set aside for this dump while there were none.
        std::fs::write(older_file(&g), format!("{}\n", older_mark(&g))).unwrap();
        assert_eq!(std::fs::read_to_string(share_file(&g, "0004000000055D00-1").unwrap()).unwrap().trim(), "00100104");
        std::fs::write(useful_file(&g), "").unwrap();
        assert_eq!(share_file(&g, "0004000000055D00-1"), Err(NOTHING_TO_SHARE.to_string()));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
    }
    /// What was found before this dump's findings could be told apart is never shared; what Zakuro adds after is.
    #[test]
    fn older_findings_are_never_shared() {
        let _turn = crate::config::state_test_lock();
        std::env::set_var("NATIVEMONS_STATE", std::env::temp_dir().join(format!("nm-submit-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
        let rom = |sha: &str| crate::game_entry::RomFile { file: "x.3ds".into(), sha1: sha.into(), ..Default::default() };
        let mut g = GameEntry { id: "x".into(), ctr: Some("0004000000055D00".into()), ctr_plain_rom: Some("x.3ds".into()), roms: vec![rom("aa")], ..Default::default() };
        std::fs::create_dir_all(dir()).unwrap();
        std::fs::write(hints_file(&g), "# where Zakuro interpreted\n00100001\n00100104\n").unwrap();
        std::fs::write(useful_file(&g), "00100104\n").unwrap();
        std::fs::write(useful_of(&g), "2").unwrap();
        assert_eq!(share_count(&g), Some(0), "not set aside yet: nothing is offered");
        assert_eq!(share_hints(&g), Ok(Vec::new()));
        assert_eq!(useful_count(&g), Some(1), "the player's own build still counts it");
        // A session on this dump adds one.
        std::fs::write(hints_file(&g), "00100001\n00100104\n00100200\n").unwrap();
        std::fs::write(useful_file(&g), "00100104\n00100200\n").unwrap();
        std::fs::write(useful_of(&g), "3").unwrap();
        set_aside_older(&g);
        assert_eq!(share_count(&g), Some(1));
        std::fs::remove_file(useful_of(&g)).unwrap();
        assert_eq!((share_count(&g), share_shown(&g)), (None, 1), "not checked yet: the older two aren't counted");
        std::fs::write(useful_of(&g), "3").unwrap();
        assert_eq!(share_hints(&g), Ok(vec!["00100200".to_string()]));
        // Another dump of the game: all of it is older again.
        g.roms = vec![rom("bb")];
        assert_eq!(share_hints(&g), Ok(Vec::new()));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
    }
}

/// Downloads this system's Zig (about 60 to 100 MB): run by hand with --ignored.
#[cfg(test)]
mod zig_tests {
    #[test]
    #[ignore]
    fn zig_downloads_and_runs_on_this_system() {
        std::env::set_var("NATIVEMONS_STATE", std::env::temp_dir().join(format!("nm-zig-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
        assert_eq!(super::ensure_zig(), None);
        let out = std::process::Command::new(super::zig_exe()).arg("version").output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), super::ZIG_VERSION);
        let _ = std::fs::remove_dir_all(crate::ctr3ds_saves::root());
    }
    /// A rebuild only for findings a build takes in; unchecked ones rebuild as before.
    #[test]
    fn rebuilds_only_for_findings_a_build_takes_in() {
        assert!(super::gains(Some(3), None));
        assert!(!super::gains(Some(3), Some(3)));
        assert!(super::gains(Some(3), Some(4)));
        assert!(!super::gains(None, Some(0)));
        assert!(super::gains(None, Some(2)));
    }
}

#[cfg(all(test, windows))]
mod pause_tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Arc;
    /// Light mode's pause on a real process tree (cmd counting into a pipe): no output while paused, more after.
    #[test]
    fn pause_suspends_the_build_tree_and_resume_goes_on() {
        use std::io::BufRead;
        let mut child = std::process::Command::new("cmd").args(["/c", "for /l %i in (1,1,2000000) do @echo %i"]).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        std::thread::spawn(move || for _ in std::io::BufReader::new(out).lines().map_while(Result::ok) { n2.fetch_add(1, Ordering::SeqCst); });
        std::thread::sleep(std::time::Duration::from_millis(300));
        *QUIET.lock().unwrap() = Some(Quiet { pid: child.id(), game: GameEntry::default(), suspended: false });
        set_paused(true);
        assert!(paused() && QUIET.lock().unwrap().as_ref().unwrap().suspended);
        std::thread::sleep(std::time::Duration::from_millis(200));
        let a = n.load(Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert_eq!(n.load(Ordering::SeqCst), a, "output while paused");
        // While paused, an improvement waits in the queue instead of starting.
        let g = GameEntry { id: "pause-test".into(), ..Default::default() };
        improve_quietly(&g);
        assert!(queued(&g));
        QUEUED.lock().unwrap().clear();
        set_paused(false);
        std::thread::sleep(std::time::Duration::from_millis(400));
        assert!(n.load(Ordering::SeqCst) > a, "no output after resuming");
        assert!(!QUIET.lock().unwrap().as_ref().unwrap().suspended);
        *QUIET.lock().unwrap() = None;
        stop(child.id());
        let _ = child.wait();
    }
}
