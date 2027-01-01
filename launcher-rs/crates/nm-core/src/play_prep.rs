//! The play flows' static parts from LauncherForm: engine options, nativeplat's and eidos's save hand-over, the removed Platinum
//! PC port's leftover save, Fulldex's title-screen snapshot checks, and each engine's start (ProcessStartInfo) as the C# builds it.

use crate::config;
use crate::engines::gen1_start;
use crate::game_entry::GameEntry;
use crate::game_options;
use crate::library;
use crate::proc::StartInfo;
use crate::save_guard;
use crate::saves;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn s(p: &Path) -> String { p.to_string_lossy().into_owned() }
fn parent(p: &Path) -> PathBuf { p.parent().map(Path::to_path_buf).unwrap_or_default() }
fn io<T>(r: std::io::Result<T>) -> Result<T, String> { r.map_err(|e| e.to_string()) }

// ---------- options ----------
pub fn gen1_options(g: &GameEntry) -> String { game_options::for_game_ordered(g).iter().map(|(k, v)| format!("{}={}", k, v)).collect::<Vec<_>>().join(",") }
pub fn fulldex_cfg() -> PathBuf { config::fulldex_dir().join("settings.cfg") }
pub fn read_fulldex() -> HashMap<String, String> {
    let mut d = HashMap::new();
    if let Ok(t) = std::fs::read_to_string(fulldex_cfg()) {
        for l in config::lines(&t) { if let Some(e) = l.find('=') { if e > 0 { d.insert(l[..e].to_string(), l[e + 1..].to_string()); } } }
    }
    d
}
/// Changes one line, keeping every other setting in the file.
pub fn write_fulldex(key: &str, value: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(fulldex_cfg()).unwrap_or_default();
    let mut lines: Vec<String> = config::lines(&text).iter().map(|l| l.to_string()).collect();
    let head = format!("{}=", key);
    match lines.iter().position(|l| l.starts_with(&head)) { Some(at) => lines[at] = format!("{}={}", key, value), None => lines.push(format!("{}={}", key, value)) }
    std::fs::create_dir_all(parent(&fulldex_cfg()))?;
    config::write_all_lines(&fulldex_cfg(), &lines)
}
/// Fulldex's first-start questions (1.8), answered as we play it, so its own list never asks: only keys it lacks.
pub const FULLDEX_SETUP: [(&str, &str); 4] = [("view", "merged"), ("aspect", "auto"), ("pad_touch", "0"), ("setup_done", "1")];
pub fn answer_fulldex_setup() -> std::io::Result<()> {
    let text = std::fs::read_to_string(fulldex_cfg()).unwrap_or_default();
    let mut lines: Vec<String> = config::lines(&text).iter().map(|l| l.to_string()).collect();
    let had = lines.len();
    for (k, v) in FULLDEX_SETUP { if !lines.iter().any(|l| l.starts_with(&format!("{}=", k))) { lines.push(format!("{}={}", k, v)); } }
    if lines.len() == had { return Ok(()); }
    std::fs::create_dir_all(parent(&fulldex_cfg()))?;
    config::write_all_lines(&fulldex_cfg(), &lines)
}
/// Each engine's own settings file. Gen1Recomp's come in with NATIVEMONS_OPTIONS.
pub fn apply_engine_options(g: &GameEntry, w: &HashMap<String, String>) -> std::io::Result<()> {
    let engine = g.engine();
    let on = |v: &String, a: &str, b: &str| if v == "on" { a.to_string() } else { b.to_string() };
    if engine == "fulldex" {
        // Fulldex and the GBA player take tens (Fulldex would cut 55 down to 50; the player has no 55 at all).
        if let Some(v) = w.get("vol") { write_fulldex("volume", &game_options::nearest(v, 10).to_string())?; }
        if let Some(v) = w.get("vol") {
            if !g.is_ds() && config::gba_player().is_file() {
                let ini = parent(&config::gba_player()).join("gba-settings.ini");
                let text = std::fs::read_to_string(&ini).unwrap_or_default();
                let mut lines: Vec<String> = config::lines(&text).iter().filter(|x| !x.starts_with("volume=")).map(|x| x.to_string()).collect();
                lines.push(format!("volume={}", game_options::nearest(v, 10)));
                config::write_all_lines(&ini, &lines)?;
            }
        }
        if let Some(v) = w.get("full") { write_fulldex("fullscreen", &on(v, "1", "0"))?; }
        if let Some(v) = w.get("wide") { write_fulldex("wide", &on(v, "1", "0"))?; }
        if let Some(v) = w.get("smooth") { write_fulldex("smooth", &on(v, "1", "0"))?; }
    } else if engine == "nativeplat" {
        let ini = nativeplat_dir().join("userdata").join("options.ini");
        std::fs::create_dir_all(parent(&ini))?;
        if let Some(v) = w.get("vol") { game_options::set_ini(&ini, "audio", "volume", v)?; }
        if let Some(v) = w.get("music") { game_options::set_ini(&ini, "game", "bgm_volume", v)?; }
        if let Some(v) = w.get("sfx") { game_options::set_ini(&ini, "game", "se_volume", v)?; }
        if let Some(v) = w.get("full") { game_options::set_ini(&ini, "video", "fullscreen", &on(v, "1", "0"))?; }
        if let Some(v) = w.get("wide") { game_options::set_ini(&ini, "game", "widescreen", &on(v, "1", "0"))?; }
        if let Some(v) = w.get("smooth") { game_options::set_ini(&ini, "video", "filter", &on(v, "linear", "nearest"))?; }
    }
    Ok(())
}
/// The game's controller map (bindings.rs) into Fulldex's, nativeplat's or eidos's settings; the 3DS engines' writers do theirs.
pub fn apply_bindings(g: &GameEntry) -> std::io::Result<()> {
    match crate::bindings::kind(g) {
        Some("fulldex") => {
            let text = std::fs::read_to_string(fulldex_cfg()).unwrap_or_default();
            let mut lines: Vec<String> = config::lines(&text).iter().map(|l| l.to_string()).collect();
            let before = lines.clone();
            let get = |k: &str| before.iter().find_map(|l| l.strip_prefix(&format!("{}=", k)).map(str::to_string));
            crate::bindings::apply(g, get, |k, v| {
                let head = format!("{}=", k);
                let at = lines.iter().position(|l| l.starts_with(&head));
                match (at, v) { (Some(i), Some(v)) => lines[i] = format!("{}{}", head, v), (None, Some(v)) => lines.push(format!("{}{}", head, v)), (Some(i), None) => { lines.remove(i); } (None, None) => {} }
            })?;
            if lines != before { std::fs::create_dir_all(parent(&fulldex_cfg()))?; config::write_all_lines(&fulldex_cfg(), &lines)?; }
        }
        Some("nativeplat") => {
            let ini = nativeplat_options_file();
            let text = std::fs::read_to_string(&ini).unwrap_or_default();
            let get = |k: &str| game_options::get_ini(&text, "gamepad", k);
            let mut out: Vec<(String, String)> = Vec::new();
            crate::bindings::apply(g, get, |k, v| if let Some(v) = v { out.push((k.to_string(), v.to_string())); })?;
            if !out.is_empty() { std::fs::create_dir_all(parent(&ini))?; }
            for (k, v) in out { game_options::set_ini(&ini, "gamepad", &k, &v)?; }
        }
        Some("eidos") => {
            let ini = eidos_settings(g);
            let text = std::fs::read_to_string(&ini).unwrap_or_default();
            let get = |k: &str| game_options::get_ini(&text, "pad", k);
            let mut out: Vec<(String, Option<String>)> = Vec::new();
            crate::bindings::apply(g, get, |k, v| out.push((k.to_string(), v.map(str::to_string))))?;
            if !out.is_empty() { std::fs::create_dir_all(parent(&ini))?; }
            for (k, v) in out {
                match v { Some(v) => game_options::set_ini(&ini, "pad", &k, &v)?, None => game_options::remove_ini(&ini, "pad", &k)? }
            }
        }
        _ => {}
    }
    Ok(())
}
/// ApplyOptions: the engine's settings, then the in-save ones through mon-bridge (the sync record follows the save).
pub fn apply_options(g: &GameEntry) {
    let _ = apply_bindings(g);
    let ordered = game_options::for_game_ordered(g);
    let wanted: HashMap<String, String> = ordered.iter().cloned().collect();
    let _ = apply_engine_options(g, &wanted);
    let in_save: Vec<String> = ordered.iter().filter(|(k, _)| !game_options::is_engine(k)).map(|(k, v)| format!("{}={}", k, v)).collect();
    let master = saves::master_of(g);
    if in_save.is_empty() || g.engine() == "gen1" || !saves::has_master(g) || !master.is_file() || save_guard::is_blank(&master) || !config::mon_bridge().is_file() { return; }
    let before = save_guard::hash_of(&master);
    let (_, code) = save_guard::bridge(&format!("options \"{}\" {}", master.display(), in_save.join(" ")));
    let after = save_guard::hash_of(&master);
    if code != 0 || before == after { return; }
    let st = saves::read_sync(g);
    if st.get("master").map(String::as_str) == Some(before.as_str()) {
        let _ = saves::write_sync(g, &after, st.get("gen1").map_or("", |x| x), st.get("slot").map_or("", |x| x));
    }
}

// ---------- the removed Platinum PC port ----------
/// Its save.bin may hold progress that never came back; it's brought home once and the file itself stays.
pub fn old_port_save() -> PathBuf { parent(&config::old_platinum_port()).join("save.bin") }
fn port_record(g: &GameEntry) -> PathBuf { config::state().join("save-sync").join(format!("{}-port.txt", g.id)) }
fn port_note() -> PathBuf { config::state().join("save-sync").join("platinum-port-note.txt") }
fn read_record(f: &Path) -> Option<String> { if f.is_file() { std::fs::read_to_string(f).ok().map(|t| t.trim().to_string()) } else { None } }
fn write_record(f: &Path, hash: &str) -> std::io::Result<()> { std::fs::create_dir_all(parent(f))?; std::fs::write(f, hash) }
fn newer_or_same(a: &Path, b: &Path) -> bool {
    let t = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    matches!((t(a), t(b)), (Some(x), Some(y)) if x >= y)
}
/// The game the port played: Platinum itself, not a hack or a randomized run of it.
pub fn had_port(g: &GameEntry) -> bool { g.id == "platinum" && !g.is_hack() && g.ctr.is_none() }
/// None when all is well or nothing was left, or what the player should know (also kept for take_port_note).
pub fn bring_home_port_save(g: &GameEntry) -> Option<String> {
    let run = || -> Result<Option<String>, String> {
        let (save, master) = (old_port_save(), saves::master_of(g));
        if !had_port(g) || !save.is_file() || save_guard::is_blank(&save) || Some(save_guard::hash_of(&save)) == read_record(&port_record(g)) { return Ok(None); }
        // A shared save written since (another engine played on) is newer progress: never replaced by an older port file.
        if newer_or_same(&master, &save) { return Ok(None); }
        // Without the save tools it can't be checked: it waits for a launch that has them.
        if !config::mon_bridge().is_file() { return Ok(None); }
        let incoming = config::state().join("save-sync").join(format!("{}-port-incoming.sav", g.id));
        io(std::fs::create_dir_all(parent(&incoming)))?;
        let raw = io(std::fs::read(&save))?;
        // A file the converter can't read is still kept, whole, as it may be the only copy of what was played.
        let (data, mut problem) = if crate::platinum_save::is_old_port(&raw) {
            match crate::platinum_save::to_ds(&raw) { Ok(d) => (d, None), Err(x) => (raw.clone(), Some(x)) }
        } else { (raw, None) };
        io(std::fs::write(&incoming, &data))?;
        if problem.is_none() { problem = save_guard::problem(&incoming); }
        if let Some(problem) = problem {
            io(save_guard::backup(g, Some(&incoming), "platinum-port"))?;
            let _ = std::fs::remove_file(&incoming);
            io(write_record(&port_record(g), &save_guard::hash_of(&save)))?;
            return Ok(Some(format!("The save left by the Platinum PC port, which nativeMons no longer includes, didn't pass its check, so your shared save wasn't changed. A copy is in your backups, and the file stays in engines\\pokeplatinum.\n\nWhy: {}", problem)));
        }
        let before = io(save_guard::backup(g, Some(&master), "before-port"))?;
        io(save_guard::backup(g, Some(&incoming), "platinum-port"))?;
        io(save_guard::write_in_place(&incoming, &master))?;
        let (o, code) = save_guard::bridge(&format!("compare \"{}\" \"{}\"", incoming.display(), master.display()));
        let _ = std::fs::remove_file(&incoming);
        if code != 0 {
            // Rolled back: the shared save is as it was, and this is tried again next time.
            match before { Some(b) => io(save_guard::write_in_place(&b, &master))?, None => io(std::fs::remove_file(&master))? }
            return Ok(Some(format!("The save left by the Platinum PC port didn't copy correctly, so your shared save was put back as it was: {} Both are in your backups.", o.trim())));
        }
        io(write_record(&port_record(g), &save_guard::hash_of(&save)))?;
        Ok(Some("Your progress from the Platinum PC port, which nativeMons no longer includes, is now your Platinum save. Play on with nativeplat or Fulldex. The save from before is in your backups.".into()))
    };
    let note = run().unwrap_or_else(|x| Some(format!("The save left by the Platinum PC port wasn't brought back, and it'll try again next time. {}", x)));
    if let Some(n) = &note { let _ = write_record(&port_note(), n); }
    note
}
/// The last bring-home's note, once.
pub fn take_port_note() -> Option<String> {
    let n = read_record(&port_note()).filter(|t| !t.is_empty());
    let _ = std::fs::remove_file(port_note());
    n
}

// ---------- a save an engine kept from a session the launcher never saw end ----------
/// Whether the shared save moved on since it was handed over (`now` is its hash in the engine's form, `record` the
/// hash handed over). Hashes, not times: a restore or a changed clock would mislead those.
pub(crate) fn moved_on(master: &Path, now: &str, record: Option<&str>) -> bool { master.is_file() && !save_guard::is_blank(master) && record != Some(now) }
pub(crate) fn kept_newer(engine: &str, title: &str) -> String {
    format!("{} still had a save of {} from an earlier session, and your save has changed since then, so your save stays in use. The one {} had is in this game's backups.", engine, title, engine)
}
fn left_note() -> PathBuf { config::state().join("save-sync").join("leftover-note.txt") }
/// Found while a game was being started: told once it ends.
pub(crate) fn add_left_note(n: &str) {
    let t = match read_record(&left_note()).filter(|t| !t.is_empty()) { Some(o) if o.contains(n) => o, Some(o) => format!("{}\n\n{}", o, n), None => n.to_string() };
    let _ = write_record(&left_note(), &t);
}
/// What add_left_note kept, once.
pub fn take_left_note() -> Option<String> {
    let n = read_record(&left_note()).filter(|t| !t.is_empty());
    let _ = std::fs::remove_file(left_note());
    n
}

/// What nativeplat or eidos still has of a cut-off session, into the save in use. Err: it couldn't be brought in.
pub(crate) fn collect_left(g: &GameEntry) -> Result<(), String> {
    let mut notes = Vec::new();
    if g.nativeplat.is_some() { notes.push(nativeplat_take(g, &nativeplat_slot(g), &saves::master_of(g), &nativeplat_record(g))?); }
    if g.eidos.is_some() { notes.push(eidos_take_back(g, &eidos_slot(g), &saves::master_of(g), &eidos_record(g))?); }
    for n in notes.into_iter().flatten() { add_left_note(&n); }
    Ok(())
}
/// Before any engine opens this game's save: progress a cut-off session left in another one comes in first.
pub fn collect_before_play(games: &[GameEntry], g: &GameEntry) {
    if !saves::running_games(games).is_empty() { return; }
    if let Err(x) = collect_left(g).and_then(|()| crate::ctr3ds_saves::collect_left(g)) {
        add_left_note(&format!("An earlier session's save of {} couldn't be brought in, so you played the save that was in use. {}", g.title, x));
    }
}

// ---------- nativeplat ----------
pub const NATIVEPLAT_SLOT_NAME: &str = "nativemons";
const DS_SAVE_BYTES: u64 = 0x80000;
const GBA_SAVE_BYTES: u64 = 0x20000;
/// mGBA's real-time clock after a GBA save's 128 KB; nativeplat's slot holds the 128 KB only.
const GBA_CLOCK_BYTES: u64 = 16;
/// The 128 KB nativeplat's GBA slot takes, from a save with or without the clock after it.
fn gba_slot_part(master: &[u8]) -> Result<&[u8], String> {
    let n = master.len() as u64;
    if n != GBA_SAVE_BYTES && n != GBA_SAVE_BYTES + GBA_CLOCK_BYTES { return Err(format!("nativeplat needs a save of 128 KB (with or without an emulator's 16-byte clock after it), and this one is {} bytes.", n)); }
    Ok(&master[..GBA_SAVE_BYTES as usize])
}
/// nativeplat's GBA save with the clock the shared save had after it kept.
fn gba_with_clock(mut slot: Vec<u8>, master: &[u8]) -> Vec<u8> {
    if slot.len() as u64 == GBA_SAVE_BYTES { slot.extend_from_slice(master.get(GBA_SAVE_BYTES as usize..).unwrap_or(&[])); }
    slot
}
pub fn nativeplat_dir() -> PathBuf { parent(&config::nativeplat()) }
pub fn nativeplat_slot(g: &GameEntry) -> PathBuf { nativeplat_dir().join("userdata").join("saves").join(g.nativeplat.as_deref().unwrap_or("")).join(format!("{}.sav", NATIVEPLAT_SLOT_NAME)) }
fn nativeplat_record(g: &GameEntry) -> PathBuf { config::state().join("save-sync").join(format!("{}-nativeplat.txt", g.id)) }
pub fn nativeplat_options_file() -> PathBuf { nativeplat_dir().join("userdata").join("options.ini") }
/// None when all is well, or what the player should know. The shared save only changes once nativeplat's has passed.
pub fn save_from_nativeplat(g: &GameEntry) -> Option<String> { nativeplat_take_back(g, &nativeplat_slot(g), &saves::master_of(g), &nativeplat_record(g)) }
fn nativeplat_take_back(g: &GameEntry, save: &Path, master: &Path, record: &Path) -> Option<String> {
    nativeplat_take(g, save, master, record).unwrap_or_else(|x| Some(format!("nativeplat's save wasn't brought back, and it'll try again next time. {}", x)))
}
fn nativeplat_take(g: &GameEntry, save: &Path, master: &Path, record: &Path) -> Result<Option<String>, String> {
    let len = std::fs::metadata(save).map(|m| m.len()).unwrap_or(0);
    let (left, handed) = (save_guard::hash_of(save), read_record(record));
    if !save.is_file() || len == 0 || save_guard::is_blank(save) || Some(&left) == handed.as_ref() { return Ok(None); }
    if let Some(problem) = save_guard::problem(save) {
        io(save_guard::backup(g, Some(save), "nativeplat"))?;
        return Ok(Some(format!("nativeplat's save didn't pass its check, so your shared save wasn't changed. A copy is in your backups.\n\nWhy: {}", problem)));
    }
    let shared = std::fs::read(master).unwrap_or_default();
    // Its own form: no clock after the 128 KB.
    let now = save_guard::hash_of_bytes(if g.is_ds() { &shared } else { gba_slot_part(&shared).unwrap_or(&shared) });
    if now == left { io(write_record(record, &left))?; return Ok(None); }
    if moved_on(master, &now, handed.as_deref()) {
        io(save_guard::backup(g, Some(save), "nativeplat"))?;
        io(write_record(record, &left))?;
        return Ok(Some(kept_newer("nativeplat", &g.title)));
    }
    io(std::fs::create_dir_all(parent(master)))?;
    let old = if g.is_ds() { Vec::new() } else { shared };
    io(save_guard::backup(g, Some(master), "before-nativeplat"))?;
    io(save_guard::backup(g, Some(save), "nativeplat"))?;
    let data = gba_with_clock(io(std::fs::read(save))?, &old);
    io(save_guard::write_bytes_in_place(&data, master))?;
    if save_guard::hash_of_bytes(&data) != save_guard::hash_of(master) { return Ok(Some("nativeplat's save didn't copy correctly. Both are in your backups.".into())); }
    io(write_record(record, &left))?;
    Ok(None)
}
/// Its copy follows the dump in use, or a change of version would have no effect.
pub fn nativeplat_rom_copy(g: &GameEntry) -> Result<PathBuf, String> {
    let ext = if g.is_ds() { "nds" } else { "gba" };
    let rom = nativeplat_dir().join("userdata").join("roms").join(format!("{}.{}", g.nativeplat.as_deref().unwrap_or(""), ext));
    io(std::fs::create_dir_all(parent(&rom)))?;
    let src = g.nativeplat_rom.clone().unwrap_or_default();
    let len = |p: &Path| std::fs::metadata(p).map(|m| m.len()).map_err(|e| e.to_string());
    if !rom.is_file() || len(&rom)? != len(Path::new(&src))? || io(library::sha1_of(&s(&rom)))? != io(library::sha1_of(&src))? {
        let part = PathBuf::from(format!("{}.part", rom.display()));
        io(std::fs::copy(&src, &part))?;
        if rom.is_file() { io(std::fs::remove_file(&rom))?; }
        io(std::fs::rename(&part, &rom))?;
    }
    Ok(rom)
}
/// Everything nativeplat needs before it starts. An error if it can't be got ready, so a save is never put at risk.
pub fn prepare_nativeplat(g: &GameEntry) -> Result<(), String> {
    let marker = nativeplat_dir().join("portable.txt");
    if !marker.is_file() { io(std::fs::write(&marker, ""))?; }
    nativeplat_rom_copy(g)?;
    nativeplat_give(g)
}
/// The shared save into nativeplat's slot, after what the last session left there.
pub fn nativeplat_give(g: &GameEntry) -> Result<(), String> {
    let (note, save, master) = (save_from_nativeplat(g), nativeplat_slot(g), saves::master_of(g));
    if note.is_some() && save.is_file() { io(save_guard::backup(g, Some(&save), "nativeplat-leftover"))?; }
    if let Some(n) = &note { add_left_note(n); }
    io(std::fs::create_dir_all(parent(&save)))?;
    if master.is_file() && !save_guard::is_blank(&master) {
        let size = std::fs::metadata(&master).map(|m| m.len()).unwrap_or(0);
        if g.is_ds() {
            if size != DS_SAVE_BYTES { return Err(format!("nativeplat needs a save of exactly 512 KB, and this one is {} bytes.", size)); }
            io(save_guard::write_in_place(&master, &save))?;
        } else {
            let data = io(std::fs::read(&master))?;
            io(save_guard::write_bytes_in_place(gba_slot_part(&data)?, &save))?;
        }
    } else { io(std::fs::write(&save, []))?; }
    let _ = std::fs::remove_file(format!("{}.bak", save.display()));
    io(write_record(&nativeplat_record(g), &save_guard::hash_of(&save)))
}
/// The play start (PlayNativeplat) or the waiting one (StartReady, quick = "wait").
pub fn nativeplat_start(g: &GameEntry, quick: Option<&str>) -> StartInfo {
    let mut psi = StartInfo::new(config::nativeplat(), &format!("--game {} --slot {}", g.nativeplat.as_deref().unwrap_or(""), NATIVEPLAT_SLOT_NAME));
    psi.cwd = Some(nativeplat_dir());
    if let Some(q) = quick { psi.set_env("NP_QUICK_START", q); }
    psi
}

// ---------- eidos ----------
/// eidos's slot 1 for Black and White alike: a raw 512 KB DS save.
const EIDOS_SLOT: &str = "pokeblack.sav";
const EIDOS_MANIFEST: &str = "eidos_manifest.json";
pub fn eidos_dir() -> PathBuf { parent(&config::eidos()) }
fn eidos_userdata() -> PathBuf { eidos_dir().join("userdata") }
/// The game data eidos makes from the player's dump, one folder per cartridge.
pub fn eidos_home(g: &GameEntry) -> PathBuf { eidos_userdata().join("home").join(g.fulldex_code.as_deref().unwrap_or("")) }
pub fn eidos_profile(g: &GameEntry) -> PathBuf { eidos_userdata().join("profiles").join(g.eidos.as_deref().unwrap_or("")) }
pub fn eidos_slot(g: &GameEntry) -> PathBuf { eidos_profile(g).join("saves").join(EIDOS_SLOT) }
fn eidos_record(g: &GameEntry) -> PathBuf { config::state().join("save-sync").join(format!("{}-eidos.txt", g.id)) }
fn eidos_stamp(g: &GameEntry) -> PathBuf { eidos_home(g).join("nativemons-made-by.txt") }
/// The program that made the data: new data comes with a new eidos.
fn eidos_made_by() -> String { std::fs::metadata(config::eidos()).map(|m| format!("{}|{}", m.len(), library::last_write_ticks(&config::eidos()))).unwrap_or_default() }
/// The extracted data: the folder in its home holding eidos's manifest.
pub fn eidos_data(g: &GameEntry) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(eidos_home(g)).ok()?.flatten().map(|e| e.path()).filter(|d| d.join(EIDOS_MANIFEST).is_file()).collect();
    dirs.sort();
    dirs.into_iter().next()
}
fn eidos_env(psi: &mut StartInfo) {
    psi.set_env("EIDOS_USER_DIR", &s(&eidos_userdata().join("user")));
    psi.cwd = Some(eidos_dir());
}
/// The headless run that makes the game data, once per cartridge, from a dump checked against the clean list.
fn eidos_extract(g: &GameEntry) -> Result<PathBuf, String> {
    let rom = g.eidos_rom.clone().ok_or("eidos needs a clean dump of the game.")?;
    let sha = io(library::sha1_of(&rom))?;
    if !g.clean.iter().any(|c| c.eq_ignore_ascii_case(&sha)) { return Err("eidos only takes a clean dump, and this one has changed since it was checked.".into()); }
    let home = eidos_home(g);
    if home.is_dir() {
        for d in io(std::fs::read_dir(&home))?.flatten().map(|e| e.path()).filter(|d| d.join(EIDOS_MANIFEST).is_file()) { io(std::fs::remove_dir_all(d))?; }
    }
    io(std::fs::create_dir_all(&home))?;
    let plain = io(crate::engines::PlainPath::new(&rom))?;
    let mut psi = StartInfo::new(config::eidos(), &format!("--no-window --rom=\"{}\"", plain.path));
    eidos_env(&mut psi);
    psi.set_env("EIDOS_HOME", &s(&home));
    psi.set_env("SDL_AUDIODRIVER", "dummy");
    let f = io(crate::proc::run(&psi, 300))?;
    drop(plain);
    let data = eidos_data(g);
    match (f.code, data) {
        (Some(0), Some(d)) => { io(std::fs::write(eidos_stamp(g), eidos_made_by()))?; Ok(d) }
        (None, _) => Err("eidos took too long making the game data from your ROM, and was stopped.".into()),
        (c, _) => Err(format!("eidos couldn't make the game data from your ROM (exit {}). {}", c.unwrap_or(-1), f.err.lines().chain(f.out.lines()).rfind(|l| !l.trim().is_empty()).unwrap_or(""))),
    }
}
/// The shared save into eidos's slot, checked; no shared save leaves no slot file (eidos sets an empty one aside).
fn eidos_hand_over(g: &GameEntry, master: &Path, slot: &Path) -> Result<(), String> {
    let dir = parent(slot);
    io(std::fs::create_dir_all(&dir))?;
    // Slot 1 is the one played: no other slot picked.
    for pick in [dir.join("slot.txt"), parent(&dir).join("slot.txt")] { if pick.is_file() { io(std::fs::remove_file(pick))?; } }
    if master.is_file() && !save_guard::is_blank(master) {
        let size = std::fs::metadata(master).map(|m| m.len()).unwrap_or(0);
        if size != DS_SAVE_BYTES { return Err(format!("eidos needs a save of exactly 512 KB, and this one is {} bytes.", size)); }
        io(save_guard::write_in_place(master, slot))?;
        if save_guard::hash_of(slot) != save_guard::hash_of(master) { return Err("The save didn't copy correctly, so eidos wasn't started.".into()); }
    } else if slot.is_file() {
        io(save_guard::backup(g, Some(slot), "eidos-unused"))?;
        io(std::fs::remove_file(slot))?;
    }
    Ok(())
}
/// eidos moves a save it can't load to unreadable/ and starts a new game: whether it did that to the one handed over.
fn eidos_set_aside(slot: &Path, handed: Option<&str>) -> bool {
    let Some(handed) = handed else { return false };
    std::fs::read_dir(parent(slot).join("unreadable")).is_ok_and(|d| d.flatten().any(|f| f.path().is_file() && save_guard::hash_of(&f.path()) == handed))
}
/// eidos's slot back into the shared save, once it has passed; on a bad copy the shared save is put back as it was.
fn eidos_take_back(g: &GameEntry, slot: &Path, master: &Path, record: &Path) -> Result<Option<String>, String> {
    let len = std::fs::metadata(slot).map(|m| m.len()).unwrap_or(0);
    let (left, handed) = (save_guard::hash_of(slot), read_record(record));
    let nothing = !slot.is_file() || len == 0 || save_guard::is_blank(slot);
    if !nothing && Some(&left) == handed.as_ref() { return Ok(None); }
    // What it has now is a new game, not this save played on.
    if eidos_set_aside(slot, handed.as_deref()) {
        if nothing { io(std::fs::remove_file(record))?; } else { io(save_guard::backup(g, Some(slot), "eidos"))?; io(write_record(record, &left))?; }
        return Ok(Some(format!("eidos couldn't read your save of {}, so it started a new game. Your save stays in use as it was{}. Play it on Fulldex.", g.title, if nothing { "" } else { ", and the new game is in this game's backups" })));
    }
    if nothing { return Ok(None); }
    let problem = if len != DS_SAVE_BYTES { Some(format!("It's {} bytes, not 512 KB.", len)) } else { save_guard::problem(slot) };
    if let Some(problem) = problem {
        io(save_guard::backup(g, Some(slot), "eidos"))?;
        return Ok(Some(format!("eidos's save didn't pass its check, so your shared save wasn't changed. A copy is in your backups.\n\nWhy: {}", problem)));
    }
    let now = save_guard::hash_of(master);
    if now == left { io(write_record(record, &left))?; return Ok(None); }
    if moved_on(master, &now, handed.as_deref()) {
        io(save_guard::backup(g, Some(slot), "eidos"))?;
        io(write_record(record, &left))?;
        return Ok(Some(kept_newer("eidos", &g.title)));
    }
    io(std::fs::create_dir_all(parent(master)))?;
    let before = io(save_guard::backup(g, Some(master), "before-eidos"))?;
    io(save_guard::backup(g, Some(slot), "eidos"))?;
    io(save_guard::write_in_place(slot, master))?;
    if save_guard::hash_of(master) != save_guard::hash_of(slot) {
        match before { Some(b) => io(save_guard::write_in_place(&b, master))?, None => io(std::fs::remove_file(master))? }
        return Ok(Some("eidos's save didn't copy correctly, so your shared save was put back as it was. Both are in your backups.".into()));
    }
    io(write_record(record, &left))?;
    Ok(None)
}
/// None when all is well, or what the player should know.
pub fn save_from_eidos(g: &GameEntry) -> Option<String> {
    eidos_take_back(g, &eidos_slot(g), &saves::master_of(g), &eidos_record(g)).unwrap_or_else(|x| Some(format!("eidos's save wasn't brought back, and it'll try again next time. {}", x)))
}
/// Everything eidos needs before it starts: its game data and the shared save. The data folder, or why it can't start.
pub fn prepare_eidos(g: &GameEntry) -> Result<PathBuf, String> {
    if !config::eidos().is_file() { return Err("eidos isn't installed.".into()); }
    let marker = eidos_dir().join("portable.txt");
    if !marker.is_file() { io(std::fs::write(&marker, ""))?; }
    let made = std::fs::read_to_string(eidos_stamp(g)).ok();
    let data = match eidos_data(g) { Some(d) if made.as_deref() == Some(eidos_made_by().as_str()) => d, _ => eidos_extract(g)? };
    eidos_give(g)?;
    Ok(data)
}
/// The shared save into eidos's slot, after what the last session left there.
pub fn eidos_give(g: &GameEntry) -> Result<(), String> {
    let (note, slot, master) = (save_from_eidos(g), eidos_slot(g), saves::master_of(g));
    if note.is_some() && slot.is_file() { io(save_guard::backup(g, Some(&slot), "eidos-leftover"))?; }
    if let Some(n) = &note { add_left_note(n); }
    eidos_hand_over(g, &master, &slot)?;
    if slot.is_file() { io(write_record(&eidos_record(g), &save_guard::hash_of(&slot)))?; } else { let _ = std::fs::remove_file(eidos_record(g)); }
    Ok(())
}
/// Game options as eidos's own flags, for this run only (eidos never writes them back): an option left to the
/// engine passes nothing. Widescreen is its one-screen layout.
fn eidos_option_args(w: &HashMap<String, String>) -> String {
    let mut a = String::new();
    match w.get("full").map(String::as_str) { Some("on") => a += " --fullscreen", Some("off") => a += " --windowed", _ => {} }
    if let Some(v) = w.get("vol").and_then(|v| v.trim().parse::<i32>().ok()) { a += &format!(" --volume {}", v.clamp(0, 100)); }
    match w.get("wide").map(String::as_str) { Some("on") => a += " --layout one", Some("off") => a += " --two-screens", _ => {} }
    a
}
fn eidos_args(game: &str, profile: &Path, data: &Path, w: &HashMap<String, String>) -> String {
    format!("--profile-dir \"{}\" --data-root \"{}\" --game {}{}", profile.display(), data.display(), game, eidos_option_args(w))
}
pub fn eidos_settings(g: &GameEntry) -> PathBuf { eidos_profile(g).join("settings.ini") }
/// PlayEidos: the player's profile, the data from prepare_eidos, and their game options.
pub fn eidos_start(g: &GameEntry, data: &Path) -> StartInfo {
    let mut psi = StartInfo::new(config::eidos(), &eidos_args(g.eidos.as_deref().unwrap_or(""), &eidos_profile(g), data, &game_options::for_game(g)));
    eidos_env(&mut psi);
    psi.set_env("EIDOS_HOME", &s(&eidos_home(g)));
    psi
}

// ---------- Gen1Recomp ----------
/// PlayGen1's start (and StartReady's, with NATIVEMONS_QUICK_START instead of NATIVEMONS_TO_TITLE).
pub fn gen1_play_start(g: &GameEntry, to_title: bool, waiting: bool) -> StartInfo {
    let mut psi = gen1_start(&format!(" --game={}", g.gen1.as_deref().unwrap_or("")));
    let options = gen1_options(g);
    if !options.is_empty() { psi.set_env("NATIVEMONS_OPTIONS", &options); }
    if waiting { psi.set_env("NATIVEMONS_QUICK_START", "1"); } else if to_title { psi.set_env("NATIVEMONS_TO_TITLE", "1"); }
    psi
}
/// Import's start: the ROM goes in by a plain path (the caller keeps the PlainPath alive while it runs).
pub fn gen1_import_start(rom_plain: &str) -> StartInfo {
    let mut psi = gen1_start("");
    psi.set_env("POKEPORT_IMPORT_ONLY", "1");
    psi.set_env("POKEPORT_FORCE_IMPORT", "1");
    psi.set_env("POKEPORT_IMPORT_ROM", rom_plain);
    psi
}

// ---------- Fulldex ----------
pub fn snap_dir() -> PathBuf { config::state().join("quick-start") }
pub fn snap_file(g: &GameEntry) -> PathBuf { snap_dir().join(format!("{}.snap", g.id)) }
pub fn snap_info(g: &GameEntry) -> PathBuf { snap_dir().join(format!("{}.txt", g.id)) }
pub fn fulldex_save(g: &GameEntry) -> PathBuf { config::fulldex_dir().join("saves").join(g.save.as_deref().unwrap_or("")) }
pub fn fulldex_funcs(g: &GameEntry) -> Option<PathBuf> {
    match g.fulldex_code.as_deref() { Some("IPGE") | Some("IPKE") => None, c => Some(config::fulldex_dir().join("data").join("funcs").join(format!("{}.txt", c.unwrap_or("")))) }
}
/// ZakuroSnap: 3DSrecomp+Zakuro's title-screen snapshot, for a built game while no quiet build runs.
pub fn zakuro_snap(g: &GameEntry) -> bool {
    // A randomized run's title screen would come from the original's data: it starts the long way.
    !g.is_variant() && g.playable() && g.engine() == "recomp" && g.ctr_plain_rom.is_some() && crate::recomp::built(g) && !crate::recomp::busy() && config::zakuro().is_file()
}
/// Frames from boot to the title screen, which waits there.
pub const ZAKURO_TITLE_FRAMES: i32 = 1800;
pub fn snap_save(g: &GameEntry) -> PathBuf { if g.engine() == "recomp" { crate::ctr3ds_saves::main(g) } else { fulldex_save(g) } }
pub fn can_snapshot(g: &GameEntry) -> bool {
    if zakuro_snap(g) { return true; }
    g.playable() && g.engine() == "fulldex" && g.is_ds() && g.art_frame > 0 && g.fulldex_rom.is_some() && g.fulldex_code.is_some()
        && config::fulldex().is_file() && !library::needs_patch(g.fulldex_rom.as_deref())
}
pub fn file_key(path: &Path) -> String {
    if path.as_os_str().is_empty() { return "|?".into(); }
    match std::fs::metadata(path) {
        Ok(m) if m.is_file() => format!("{}|{}|{}", path.display(), m.len(), library::last_write_ticks(path)),
        _ => format!("{}|none", path.display()),
    }
}
pub fn snap_key(g: &GameEntry) -> String {
    if g.engine() == "recomp" {
        return [file_key(Path::new(g.ctr_plain_rom.as_deref().unwrap_or(""))), file_key(&config::zakuro()), file_key(&crate::recomp::library_of(g)),
            save_hash(&crate::ctr3ds_saves::master(g).join("metadata")), ZAKURO_TITLE_FRAMES.to_string()].join("\n");
    }
    [file_key(Path::new(g.fulldex_rom.as_deref().unwrap_or(""))), file_key(&config::fulldex()), save_guard::hash_of(&fulldex_cfg()),
        fulldex_funcs(g).map(|f| s(&f)).unwrap_or_default(), g.art_frame.to_string()].join("\n")
}
static HASHES: Mutex<Option<HashMap<PathBuf, (String, String)>>> = Mutex::new(None);
/// The save's hash, worked out again only when the file changes: this is asked several times a second.
pub fn save_hash(path: &Path) -> String {
    let at = file_key(path);
    if let Some((k, h)) = HASHES.lock().unwrap().get_or_insert_with(HashMap::new).get(path) { if *k == at { return h.clone(); } }
    let h = save_guard::hash_of(path);
    HASHES.lock().unwrap().get_or_insert_with(HashMap::new).insert(path.to_path_buf(), (at, h.clone()));
    h
}
pub fn snapshot_good(g: &GameEntry) -> bool {
    if !can_snapshot(g) || !snap_file(g).is_file() || !snap_info(g).is_file() { return false; }
    let Ok(t) = std::fs::read_to_string(snap_info(g)) else { return false };
    let info: Vec<&str> = t.split("\n--\n").collect();
    info.len() == 2 && info[0] == snap_key(g) && info[1] == save_hash(&snap_save(g))
}
/// SnapshotTick's making: the save copied into a work folder (Zakuro: its data folder), then the headless start that
/// saves the title-screen state. None when the copy isn't the hashed save (try later) or the folder can't be made.
pub struct SnapshotMaking { pub psi: StartInfo, pub work: PathBuf, pub made: PathBuf }
pub fn snapshot_making(g: &GameEntry, save_hash_was: &str) -> Option<SnapshotMaking> {
    use crate::ctr3ds_saves as c3;
    let work = snap_dir().join(format!("{}-making", g.id));
    let made = work.join("title.snap");
    let mut copy = work.join("source.sav");
    let save = snap_save(g);
    let mut prep = || -> std::io::Result<bool> {
        if work.is_dir() { std::fs::remove_dir_all(&work)?; }
        std::fs::create_dir_all(&work)?;
        if g.engine() == "recomp" {
            // Zakuro plays a copy of the save folder, as Play hands it over, in a data folder of the snapshot's own.
            let to = work.join("data").join("user").join("savedata").join(g.ctr.as_deref().unwrap_or("").to_uppercase());
            let from = c3::master(g).join("data");
            if from.is_dir() {
                c3::mirror(Some(&from), &to)?;
                let meta = c3::master(g).join("metadata");
                let format = PathBuf::from(format!("{}.format", to.display()));
                if meta.is_file() { std::fs::copy(&meta, &format)?; }
                else if to.join("main").is_file() { std::fs::write(&format, [0u8, 0, 4, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0])?; }
            }
            copy = to.join("main");
        } else if save.is_file() {
            std::fs::copy(&save, &copy)?;
            let mut perm = std::fs::metadata(&copy)?.permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            std::fs::set_permissions(&copy, perm)?;
        }
        // The copy must be the save that was hashed; if the player's save moved on meanwhile, try again later.
        if save_guard::hash_of(&copy) != save_hash_was { std::fs::remove_dir_all(&work)?; return Ok(false); }
        Ok(true)
    };
    if !matches!(prep(), Ok(true)) { return None; }
    let mut psi;
    if g.engine() == "recomp" {
        let e = crate::emu3ds::ZAKURO;
        // Its data folder is only made at the first play: a start in a missing folder fails.
        let _ = std::fs::create_dir_all(c3::emu_data(&e));
        psi = StartInfo::new(config::zakuro(), &format!("\"{}\" --recompiled \"{}\" --data \"{}\" --mute --headless {} --state-save \"{}\"",
            g.ctr_plain_rom.as_deref().unwrap_or(""), s(&crate::recomp::library_of(g)), s(&work.join("data")), ZAKURO_TITLE_FRAMES, s(&made)));
        psi.cwd = Some(c3::emu_data(&e));
        psi.set_env("APPDATA", &s(&c3::emu_data(&e).join("appdata")));
    } else {
        let dir = config::fulldex_dir();
        let mut args = format!("\"{}\" --save \"{}\" --no-save --config \"{}\" --keep-settings --jit", g.fulldex_rom.as_deref().unwrap_or(""), s(&copy), s(&dir.join("settings.cfg")));
        if let Some(f) = fulldex_funcs(g) { args += &format!(" --funcs \"{}\"", s(&f)); }
        args += &format!(" --headless --frames {} --state-save \"{}\" --state-at {}", g.art_frame + 5, s(&made), g.art_frame);
        psi = StartInfo::new(config::fulldex(), &args);
        psi.cwd = Some(dir);
    }
    psi.below_normal = true;
    Some(SnapshotMaking { psi, work, made })
}
/// The snapshot's end: kept (with its key and save hash) only when made cleanly and nothing it depends on changed.
pub fn snapshot_keep(g: &GameEntry, m: &SnapshotMaking, ok_exit: bool, key: &str, save_hash_was: &str) -> bool {
    let mut ok = false;
    if ok_exit && m.made.is_file() && snap_key(g) == key {
        let _ = std::fs::remove_file(snap_file(g));
        ok = std::fs::rename(&m.made, snap_file(g)).is_ok() && std::fs::write(snap_info(g), format!("{}
--
{}", key, save_hash_was)).is_ok();
    }
    let _ = std::fs::remove_dir_all(&m.work);
    ok
}
/// QuickOptions: what the waiting game read when it started (nativeplat's options file, else Gen1Recomp's options).
pub fn quick_options(g: &GameEntry) -> String { if g.engine() == "nativeplat" { save_hash(&nativeplat_options_file()) } else { gen1_options(g) } }
/// CanQuickStart: Gen1Recomp games, and nativeplat's.
pub fn can_quick_start(g: &GameEntry) -> bool {
    if !g.playable() { return false; }
    // A randomized run's mod goes in just before it starts, so it never waits ready.
    if g.engine() == "gen1" { return g.imported && g.gen1.is_some() && !crate::gb_runs::on_run(g); }
    g.engine() == "nativeplat" && nativeplat_quick(g) && config::nativeplat().is_file()
}
/// nativeplat's quick start presses Start at the Sinnoh games' title timing; the other games' openings differ.
pub fn nativeplat_quick(g: &GameEntry) -> bool { matches!(g.nativeplat.as_deref(), Some("diamond" | "pearl" | "platinum")) }
/// PlayFulldex for a DS game: (start, quick-start note).
pub fn fulldex_ds_start(g: &GameEntry, quick_start: bool) -> (StartInfo, Option<String>) {
    let dir = config::fulldex_dir();
    let saves = dir.join("saves");
    let rom = g.fulldex_rom.as_deref().unwrap_or("");
    let mut args = format!("\"{}\" --save \"{}\" --config \"{}\" --jit", rom, saves.join(g.save.as_deref().unwrap_or("")).display(), dir.join("settings.cfg").display());
    // SoulSilver and HeartGold use the program's own tables and must not be given a function table.
    let code = g.fulldex_code.as_deref().unwrap_or("");
    if code != "IPGE" && code != "IPKE" { args += &format!(" --funcs \"{}\"", dir.join("data").join("funcs").join(format!("{}.txt", code)).display()); }
    let mut note = None;
    // Quick start: from the title-screen snapshot, only while the save is exactly the one it was made from.
    if quick_start && snapshot_good(g) { args += &format!(" --state-load \"{}\"", snap_file(g).display()); note = Some(format!("snapshot used {}", g.id)); }
    else if quick_start && can_snapshot(g) { note = Some(format!("snapshot not used {}", g.id)); }
    let mut psi = StartInfo::new(config::fulldex(), &args);
    psi.cwd = Some(dir);
    (psi, note)
}
/// PlayGba: our GBA player with the ROM where it is (plain paths) and the shared save in Fulldex's saves folder.
pub fn gba_player_start(g: &GameEntry, games: &[GameEntry], saves: &Path, rom: &str, base: &mut dyn FnMut(&str) -> Option<String>) -> StartInfo {
    let dir = parent(&config::gba_player());
    let mut args = format!("--rom \"{}\" --saves \"{}\" --data \"{}\"", rom, saves.display(), dir.display());
    if let Some(sv) = g.save.as_deref().filter(|x| !x.is_empty()) { args += &format!(" --save \"{}\"", saves.join(sv).display()); }
    // RetroAchievements: the account Fulldex keeps.
    args += &format!(" --config \"{}\"", config::fulldex_dir().join("settings.cfg").display());
    if library::is_ultra_violet_patch(g.fulldex_rom.as_deref().unwrap_or("")) {
        let b = games.iter().find(|x| Some(&x.id) == g.base_id.as_ref());
        let fr = b.and_then(|b| b.roms.iter().find(|r| r.revision == 0 && library::ext_lower(&r.file) == ".gba"));
        if let Some(fr) = fr { if let Some(p) = base(&fr.file) { args += &format!(" --base \"{}\"", p); } }
    }
    if read_fulldex().get("fullscreen").is_none_or(|v| v == "1") { args += " --fullscreen"; }
    let mut psi = StartInfo::new(config::gba_player(), &args);
    psi.cwd = Some(dir);
    psi
}

// ---------- PC games ----------
const PRELOAD_NAME: &str = "nativemons-saves.rb";
const PRELOAD: &str = "# nativeMons: when the launcher starts this copy, its saves go in the launcher's folder.\n\
if ENV['NATIVEMONS_SAVE_DIR'] && !ENV['NATIVEMONS_SAVE_DIR'].empty?\n  module System\n    def self.data_directory\n      d = ENV['NATIVEMONS_SAVE_DIR'].tr('\\\\', '/')\n      d.end_with?('/') ? d : d + '/'\n    end\n  end\nend\n";
/// PcGames.PrepareSaves: an imported copy keeps its saves beside the launcher (its preload script, mkxp.json, the env).
pub fn pc_prepare_saves(g: &GameEntry, psi: &mut StartInfo) -> std::io::Result<()> {
    if crate::pc_games::is_existing(g) || crate::pc_games::is_custom(g) { return Ok(()); }
    let (Some(dir), saves) = (crate::pc_games::own_dir(g), crate::pc_games::save_dir(g)) else { return Ok(()) };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&saves)?;
    std::fs::write(dir.join(PRELOAD_NAME), PRELOAD)?;
    // The game's own mkxp.json settings (vsync, frame skip...) stay: the preload line goes in after its opening brace.
    let json = dir.join("mkxp.json");
    let line = format!("  \"preloadScript\": [\"{}\"],\n", PRELOAD_NAME);
    let had = if json.is_file() { Some(std::fs::read_to_string(&json)?) } else { None };
    match had.as_ref().and_then(|h| h.find('{').map(|b| (h, b))) {
        None => std::fs::write(&json, format!("{{\n{}}}\n", line))?,
        Some((h, b)) => if !h.contains(PRELOAD_NAME) { std::fs::write(&json, format!("{}\n{}{}", &h[..b + 1], line, &h[b + 1..]))?; },
    }
    psi.set_env("NATIVEMONS_SAVE_DIR", &s(&saves));
    Ok(())
}
/// PcGames.Backup: before each session the save files go to state\save-backups\<id>\<time>, newest 30 kept.
pub fn pc_backup(g: &GameEntry) -> std::io::Result<()> {
    if crate::pc_games::is_custom(g) { return Ok(()); }
    let from = crate::pc_games::save_dir(g);
    if !from.is_dir() { return Ok(()); }
    let files: Vec<PathBuf> = std::fs::read_dir(&from)?.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("rxdata"))).collect();
    if files.is_empty() { return Ok(()); }
    let root = config::state().join("save-backups").join(&g.id);
    let to = root.join(chrono::Local::now().format("%Y%m%d-%H%M%S").to_string());
    std::fs::create_dir_all(&to)?;
    for f in &files { std::fs::copy(f, to.join(f.file_name().unwrap_or_default()))?; }
    let mut dirs: Vec<String> = std::fs::read_dir(&root)?.filter_map(|e| e.ok()).filter(|e| e.path().is_dir()).map(|e| s(&e.path())).collect();
    dirs.sort_by(|a, b| save_guard::ordinal(b, a));
    for old in dirs.into_iter().skip(30) { let _ = std::fs::remove_dir_all(old); }
    Ok(())
}
/// Play3dsNow for an emulator the player chose (not Zakuro): the ROM where it is, from the emulator's own folder.
pub fn emu3ds_start(g: &GameEntry, e: &crate::emu3ds::Emu3ds) -> StartInfo {
    let mut psi = StartInfo::new(e.exe_path(), &format!("\"{}\"", g.ctr_rom.as_deref().unwrap_or("")));
    psi.cwd = Some(if e.native { crate::ctr3ds_saves::emu_data(e) } else { e.dir() });
    psi
}
/// Play3dsNow on Zakuro: the recompiled library, a window placed in `area` (x, y, w, h) at a scale that fits, and the
/// title-screen snapshot when it's good. (start, quick-start note).
pub fn zakuro_start(g: &GameEntry, e: &crate::emu3ds::Emu3ds, area: (i32, i32, i32, i32), quick_start: bool) -> (StartInfo, Option<String>) {
    use crate::ctr3ds_saves as c3;
    let full = game_options::for_game(g).get("full").is_some_and(|v| v == "on");
    let place = format!(" --at {},{} --scale {} --focus-pad --fast-forward 4", area.0 + 40, area.1 + 30, c3::zakuro_scale(area.2, area.3));
    let mut args = format!("\"{}\" --recompiled \"{}\" --data \"{}\"{}{}", g.ctr_plain_rom.as_deref().unwrap_or(""), s(&crate::recomp::library_of(g)), s(&c3::emu_data(e)), place, if full { " --fullscreen" } else { "" });
    let mut note = None;
    if quick_start && snapshot_good(g) { args += &format!(" --state-load \"{}\"", s(&snap_file(g))); note = Some(format!("snapshot used {}", g.id)); }
    else if quick_start && can_snapshot(g) { note = Some(format!("snapshot not used {}", g.id)); }
    let mut psi = StartInfo::new(e.exe_path(), &args);
    psi.cwd = Some(c3::emu_data(e));
    psi.set_env("APPDATA", &s(&c3::emu_data(e).join("appdata")));
    (psi, note)
}
pub fn pc_start(g: &GameEntry) -> StartInfo {
    let exe = crate::pc_games::exe(g).unwrap_or_default();
    // A Windows program off Windows: through Wine, when there is one.
    let wine = if exe.to_lowercase().ends_with(".exe") { crate::pc_games::wine() } else { None };
    let mut psi = match wine { Some(w) => StartInfo::new(w, &format!("\"{}\"", exe)), None => StartInfo::new(&exe, "") };
    psi.cwd = crate::pc_games::dir(g).map(PathBuf::from);
    psi
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gba_clock_stays_with_the_shared_save() {
        let mut master = vec![1u8; 0x20000];
        master.extend_from_slice(&[9u8; 16]);
        assert_eq!(gba_slot_part(&master).unwrap().len(), 0x20000);
        assert_eq!(gba_slot_part(&master[..0x20000]).unwrap().len(), 0x20000);
        assert!(gba_slot_part(&master[..0x10000]).is_err());
        // Back from nativeplat: its 128 KB, then the clock the shared save had (none if it had none).
        let back = gba_with_clock(vec![2u8; 0x20000], &master);
        assert_eq!((back.len(), back[0], back[0x20000]), (0x20010, 2, 9));
        assert_eq!(gba_with_clock(vec![2u8; 0x20000], &master[..0x20000]).len(), 0x20000);
    }
    #[test]
    fn port_save_waits_for_the_save_tools_and_stays() {
        let _turn = config::state_test_lock();
        let st = std::env::temp_dir().join(format!("nm-port-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&st);
        std::fs::create_dir_all(&st).unwrap();
        std::env::set_var("NATIVEMONS_STATE", &st);
        let g = GameEntry { id: "platinum".into(), save: Some("nm-port-test.sav".into()), console: Some("Nintendo DS".into()), ..Default::default() };
        assert!(had_port(&g));
        assert!(!had_port(&GameEntry { base_id: Some("platinum".into()), ..g.clone() }));
        // No save.bin: nothing to do and no note.
        assert_eq!(bring_home_port_save(&g), None);
        assert_eq!(take_port_note(), None);
        // A save.bin but no mon-bridge here: it waits, and neither file changes.
        let save = old_port_save();
        if save.exists() { let _ = std::fs::remove_dir_all(&st); return; }
        let made_dir = !parent(&save).is_dir();
        std::fs::create_dir_all(parent(&save)).unwrap();
        std::fs::write(&save, [1u8, 2, 3]).unwrap();
        if !config::mon_bridge().is_file() {
            assert_eq!(bring_home_port_save(&g), None);
            assert_eq!(std::fs::read(&save).unwrap(), vec![1u8, 2, 3]);
            assert!(!saves::master_of(&g).exists());
            assert!(!port_record(&g).exists());
        }
        let _ = std::fs::remove_file(&save);
        if made_dir { let _ = std::fs::remove_dir_all(parent(&save)); }
        let _ = std::fs::remove_dir_all(&st);
    }
    #[test]
    fn eidos_args_carry_the_game_options() {
        let (p, d) = (Path::new("E/profiles/black"), Path::new("E/home/IRBO/extract"));
        let w = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
        assert_eq!(eidos_args("black", p, d, &w(&[("full", "off")])), "--profile-dir \"E/profiles/black\" --data-root \"E/home/IRBO/extract\" --game black --windowed");
        assert!(eidos_args("white", p, d, &w(&[("full", "on")])).ends_with("--game white --fullscreen"));
        // Left to the engine: nothing passed, so eidos's own settings stand.
        assert!(eidos_args("white", p, d, &w(&[])).ends_with("--game white"));
        assert_eq!(eidos_option_args(&w(&[("vol", "0")])), " --volume 0");
        assert_eq!(eidos_option_args(&w(&[("vol", "85"), ("full", "off"), ("wide", "on")])), " --windowed --volume 85 --layout one");
        assert_eq!(eidos_option_args(&w(&[("vol", "x"), ("wide", "off"), ("smooth", "on"), ("music", "50")])), " --two-screens");
    }
    #[test]
    fn eidos_hand_over_writes_no_file_without_a_shared_save() {
        let _turn = config::state_test_lock();
        let st = std::env::temp_dir().join(format!("nm-eidos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&st);
        std::fs::create_dir_all(&st).unwrap();
        std::env::set_var("NATIVEMONS_STATE", &st);
        let g = GameEntry { id: "black".into(), save: Some("black.sav".into()), console: Some("Nintendo DS".into()), ..Default::default() };
        let (master, slot, record) = (st.join("fulldex").join("black.sav"), st.join("profile").join("saves").join(EIDOS_SLOT), st.join("record.txt"));
        // No shared save: no slot file, and none made.
        eidos_hand_over(&g, &master, &slot).unwrap();
        assert!(!slot.exists());
        // An old slot with no shared save goes to the backups, not into the game.
        std::fs::write(&slot, vec![7u8; 0x80000]).unwrap();
        std::fs::write(parent(&slot).join("slot.txt"), "3").unwrap();
        eidos_hand_over(&g, &master, &slot).unwrap();
        assert!(!slot.exists() && !parent(&slot).join("slot.txt").exists());
        assert_eq!(save_guard::backups(&g).len(), 1);
        // A blank shared save counts as none; a wrong size stops the start and changes nothing.
        std::fs::create_dir_all(parent(&master)).unwrap();
        std::fs::write(&master, vec![0xFFu8; 0x80000]).unwrap();
        eidos_hand_over(&g, &master, &slot).unwrap();
        assert!(!slot.exists());
        std::fs::write(&master, vec![1u8, 2, 3]).unwrap();
        assert!(eidos_hand_over(&g, &master, &slot).is_err());
        assert!(!slot.exists());
        // A real one goes in whole.
        let mut save = vec![0u8; 0x80000];
        save[5] = 9;
        std::fs::write(&master, &save).unwrap();
        eidos_hand_over(&g, &master, &slot).unwrap();
        assert_eq!(std::fs::read(&slot).unwrap(), save);
        write_record(&record, &save_guard::hash_of(&slot)).unwrap();
        // Unchanged: nothing comes back. Changed: the shared save takes it. A wrong size never does.
        assert_eq!(eidos_take_back(&g, &slot, &master, &record).unwrap(), None);
        save[6] = 4;
        std::fs::write(&slot, &save).unwrap();
        assert_eq!(eidos_take_back(&g, &slot, &master, &record).unwrap(), None);
        assert_eq!(std::fs::read(&master).unwrap(), save);
        std::fs::write(&slot, vec![5u8, 6]).unwrap();
        assert!(eidos_take_back(&g, &slot, &master, &record).unwrap().is_some());
        assert_eq!(std::fs::read(&master).unwrap(), save);
        // The shared save moved on since: it stays, eidos's goes to the backups, and that's told once.
        let (mut left, mut newer) = (save.clone(), save.clone());
        (left[7], newer[7]) = (1, 2);
        std::fs::write(&slot, &left).unwrap();
        std::fs::write(&master, &newer).unwrap();
        assert!(eidos_take_back(&g, &slot, &master, &record).unwrap().is_some_and(|n| n.contains("stays in use")));
        assert_eq!(std::fs::read(&master).unwrap(), newer);
        assert!(save_guard::backups(&g).iter().any(|b| std::fs::read(b).unwrap() == left));
        assert_eq!(eidos_take_back(&g, &slot, &master, &record).unwrap(), None);
        // eidos couldn't read the save and started a new game: that never replaces it, and it's told once.
        let aside = slot.parent().unwrap().join("unreadable");
        std::fs::create_dir_all(&aside).unwrap();
        std::fs::write(aside.join("slot1.sav"), &newer).unwrap();
        for new_game in [false, true] {
            write_record(&record, &save_guard::hash_of(&master)).unwrap();
            if new_game { left[9] = 3; std::fs::write(&slot, &left).unwrap(); } else { std::fs::remove_file(&slot).unwrap(); }
            assert!(eidos_take_back(&g, &slot, &master, &record).unwrap().is_some_and(|n| n.contains("couldn't read")));
            assert_eq!(std::fs::read(&master).unwrap(), newer);
            assert_eq!(eidos_take_back(&g, &slot, &master, &record).unwrap(), None);
        }
        assert!(save_guard::backups(&g).iter().any(|b| std::fs::read(b).unwrap() == left));
        std::fs::remove_dir_all(&aside).unwrap();
        // Copied back but cut off before the record: nothing moved on.
        std::fs::write(&master, &left).unwrap();
        write_record(&record, "x").unwrap();
        assert_eq!(eidos_take_back(&g, &slot, &master, &record).unwrap(), None);
        let _ = std::fs::remove_dir_all(&st);
    }
    #[test]
    fn nativeplat_leftover_never_replaces_a_newer_save() {
        let _turn = config::state_test_lock();
        let st = std::env::temp_dir().join(format!("nm-np-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&st);
        std::fs::create_dir_all(&st).unwrap();
        std::env::set_var("NATIVEMONS_STATE", &st);
        let g = GameEntry { id: "emerald".into(), title: "Emerald".into(), save: Some("emerald.sav".into()), console: Some("Game Boy Advance".into()), ..Default::default() };
        let (master, slot, record) = (st.join("emerald.sav"), st.join("slot.sav"), st.join("record.txt"));
        let back = || nativeplat_take_back(&g, &slot, &master, &record);
        let mut shared = vec![0u8; 0x20010];
        shared[5] = 1;
        std::fs::write(&master, &shared).unwrap();
        write_record(&record, &save_guard::hash_of_bytes(&shared[..0x20000])).unwrap();
        // Only nativeplat's moved on: taken, the clock kept.
        let mut left = shared[..0x20000].to_vec();
        left[6] = 2;
        std::fs::write(&slot, &left).unwrap();
        assert_eq!(back(), None);
        shared[6] = 2;
        assert_eq!(std::fs::read(&master).unwrap(), shared);
        // A new clock alone isn't progress.
        shared[0x20000] = 9;
        std::fs::write(&master, &shared).unwrap();
        left[7] = 3;
        std::fs::write(&slot, &left).unwrap();
        assert_eq!(back(), None);
        shared[7] = 3;
        assert_eq!(std::fs::read(&master).unwrap(), shared);
        // Both moved on: the shared save stays and the other is in the backups.
        shared[8] = 4;
        std::fs::write(&master, &shared).unwrap();
        left[8] = 5;
        std::fs::write(&slot, &left).unwrap();
        assert!(back().is_some_and(|n| n.contains("stays in use")));
        assert_eq!(std::fs::read(&master).unwrap(), shared);
        assert!(save_guard::backups(&g).iter().any(|b| std::fs::read(b).unwrap() == left));
        assert_eq!(back(), None);
        // Told once, however often it was found.
        add_left_note("a");
        add_left_note("a");
        assert_eq!(take_left_note().as_deref(), Some("a"));
        assert_eq!(take_left_note(), None);
        let _ = std::fs::remove_dir_all(&st);
    }
    #[test]
    fn nearest_and_ini() {
        assert_eq!(game_options::nearest("55", 10), 60);
        assert_eq!(game_options::nearest("x", 10), 0);
        assert_eq!(game_options::nearest("104", 10), 100);
        let d = std::env::temp_dir().join(format!("nm-ini-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let f = d.join("a.ini");
        std::fs::write(&f, "[General]\r\nFullScreen=false\r\n[Other]\r\nx = 1\r\n").unwrap();
        game_options::set_ini(&f, "general", "fullscreen", "true").unwrap();
        game_options::set_ini(&f, "General", "MasterVolume", "64").unwrap();
        game_options::set_ini(&f, "New", "k", "v").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[General]\r\nFullScreen=true\r\nMasterVolume = 64\r\n[Other]\r\nx = 1\r\n[New]\r\nk = v\r\n");
        let _ = std::fs::remove_dir_all(&d);
    }
}
