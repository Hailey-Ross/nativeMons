//! Saves other emulators keep, found for Import saves (which folders to look in was learned from eff1gy).
//! Read only: nothing here writes.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MIN: u64 = 8 * 1024;
const MAX: u64 = 64 * 1024 * 1024;
const CAP: usize = 400;
const SAVE_EXT: [&str; 3] = ["sav", "dsv", "srm"];
const ROM_EXT: [&str; 4] = ["gb", "gbc", "gba", "nds"];
/// Config files of emulators kept beside their program (a portable DeSmuME), read when found in the save folders.
const PORTABLE_CONFIGS: [&str; 6] = ["desmume.ini", "melonds.ini", "melonds.toml", "retroarch.cfg", "vbam.ini", "vba-m.ini"];

#[derive(Clone, Debug, PartialEq)]
pub struct EmuSave {
    pub file: PathBuf,
    pub emulator: String,
    pub modified: SystemTime,
    pub size: u64,
    /// A 3DS save (the emulator's `main`): its title id's low half, as the folder names it.
    pub ctr_title: Option<String>,
}

/// Where each emulator keeps its configs, its save folders and its 3DS SD card.
#[derive(Default)]
pub struct Places { pub configs: Vec<(String, PathBuf)>, pub folders: Vec<(String, PathBuf)>, pub ctr: Vec<(String, PathBuf)> }

#[derive(Clone, Copy, PartialEq)]
pub enum Os { Windows, Linux, Mac }

pub fn places(os: Os, home: &Path, app_data: &Path) -> Places {
    let support = home.join("Library").join("Application Support");
    let config = match os { Os::Windows => app_data.to_path_buf(), Os::Mac => support.clone(), Os::Linux => home.join(".config") };
    let data = match os { Os::Windows => app_data.to_path_buf(), Os::Mac => support.clone(), Os::Linux => home.join(".local").join("share") };
    let flatpak = |id: &str, sub: &str| home.join(".var").join("app").join(id).join(sub);
    let lin = os == Os::Linux;
    let n = |s: &str| s.to_string();
    let mut p = Places::default();
    p.ctr.push((n("Azahar"), data.join(if lin { "azahar-emu" } else { "Azahar" })));
    p.ctr.push((n("Lime3DS"), data.join(if lin { "lime3ds-emu" } else { "Lime3DS" })));
    p.ctr.push((n("Citra"), data.join(if lin { "citra-emu" } else { "Citra" })));
    if lin {
        p.ctr.push((n("Azahar"), flatpak("org.azahar_emu.Azahar", "data/azahar-emu")));
        p.ctr.push((n("Citra"), flatpak("org.citra_emu.citra", "data/citra-emu")));
    }
    p.configs.push((n("mGBA"), config.join(if lin { "mgba" } else { "mGBA" })));
    p.configs.push((n("melonDS"), if os == Os::Mac { home.join("Library").join("Preferences").join("melonDS") } else { config.join("melonDS") }));
    let desmume = config.join(if lin { "desmume" } else { "DeSmuME" });
    p.configs.push((n("DeSmuME"), desmume.clone()));
    let retroarch = config.join(if lin { "retroarch" } else { "RetroArch" });
    p.configs.push((n("RetroArch"), retroarch.clone()));
    p.folders.push((n("DeSmuME"), desmume.join("Battery")));
    p.folders.push((n("RetroArch"), retroarch.join("saves")));
    if os == Os::Windows { p.folders.push((n("RetroArch"), PathBuf::from(r"C:\RetroArch-Win64\saves"))); }
    p
}

/// This machine's places.
pub fn here() -> Places {
    let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default());
    let os = if cfg!(windows) { Os::Windows } else if cfg!(target_os = "macos") { Os::Mac } else { Os::Linux };
    places(os, &home, &home.join("AppData").join("Roaming"))
}

fn ext_of(p: &Path) -> String { p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default()
}
fn dirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// The paths a config file names: each `key = value` whose value is a full path (quotes and doubled backslashes taken off).
pub fn paths_in(text: &str) -> Vec<PathBuf> {
    text.lines().filter_map(|l| {
        let v = l.split_once('=')?.1.trim().trim_matches('"').trim_matches('\'').replace("\\\\", "\\");
        let b = v.as_bytes();
        let full = (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || v.starts_with('/');
        full.then(|| PathBuf::from(v.trim_end_matches(['\\', '/'])))
    }).collect()
}

struct Found { list: Vec<EmuSave> }
impl Found {
    fn add(&mut self, emulator: &str, file: PathBuf, ctr_title: Option<String>) {
        if self.list.len() >= CAP || self.list.iter().any(|s| s.file == file) { return; }
        let Ok(m) = std::fs::metadata(&file) else { return };
        if !m.is_file() || m.len() < MIN || m.len() > MAX { return; }
        self.list.push(EmuSave { file, emulator: emulator.into(), modified: m.modified().unwrap_or(SystemTime::UNIX_EPOCH), size: m.len(), ctr_title });
    }
    fn saves_in(&mut self, emulator: &str, dir: &Path, depth: u32) {
        for f in files(dir) { if SAVE_EXT.contains(&ext_of(&f).as_str()) { self.add(emulator, f, None); } }
        if depth > 0 { for d in dirs(dir) { self.saves_in(emulator, &d, depth - 1); } }
    }
    /// A config's ROMs give the saves beside them (mGBA, melonDS and DeSmuME save there unless told otherwise); its
    /// folders are looked in.
    fn read_config(&mut self, emulator: &str, file: &Path) {
        let Ok(m) = std::fs::metadata(file) else { return };
        if m.len() > 2 << 20 { return; }
        let Ok(text) = std::fs::read_to_string(file) else { return };
        for p in paths_in(&text) {
            if ROM_EXT.contains(&ext_of(&p).as_str()) {
                for e in SAVE_EXT { self.add(emulator, p.with_extension(e), None); }
                let mut s = p.clone().into_os_string();
                s.push(".sav");
                self.add(emulator, PathBuf::from(s), None);
            } else if p.is_dir() {
                self.saves_in(emulator, &p, 0);
            }
        }
    }
    /// sdmc/Nintendo 3DS/<id0>/<id1>/title/00040000/<title>/data/00000001/main.
    fn ctr_saves(&mut self, emulator: &str, root: &Path) {
        for id0 in dirs(&root.join("sdmc").join("Nintendo 3DS")) {
            for id1 in dirs(&id0) {
                for t in dirs(&id1.join("title").join("00040000")) {
                    let title = t.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    self.add(emulator, t.join("data").join("00000001").join("main"), Some(title));
                }
            }
        }
    }
}

/// Every emulator save found, newest first. `extra`: the player's own folders, where a portable emulator's config is
/// read too.
pub fn find_in(p: &Places, extra: &[PathBuf]) -> Vec<EmuSave> {
    let mut f = Found { list: Vec::new() };
    for (name, dir) in &p.configs {
        for c in files(dir) { if matches!(ext_of(&c).as_str(), "ini" | "toml" | "cfg" | "conf") { f.read_config(name, &c); } }
    }
    for (name, dir) in &p.folders { f.saves_in(name, dir, 2); }
    for (name, root) in &p.ctr { f.ctr_saves(name, root); }
    for dir in extra {
        for c in crate::library::files_under(&dir.to_string_lossy()) {
            let c = PathBuf::from(c);
            let n = c.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if PORTABLE_CONFIGS.contains(&n.as_str()) {
                let emulator = n.split('.').next().unwrap_or_default().to_string();
                f.read_config(&emulator, &c);
                f.saves_in(&emulator, &c.with_file_name("Battery"), 0);
            }
        }
    }
    f.list.sort_by_key(|s| std::cmp::Reverse(s.modified));
    f.list
}

pub fn find(extra: &[PathBuf]) -> Vec<EmuSave> { find_in(&here(), extra) }

/// The bytes of a save without DeSmuME's footer (everything from its "|<--Snip" marker on).
pub fn without_footer(bytes: &[u8]) -> &[u8] {
    const MARK: &[u8] = b"|<--Snip";
    match bytes.windows(MARK.len()).position(|w| w == MARK) { Some(i) => &bytes[..i], None => bytes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> PathBuf {
        let d = std::env::temp_dir().join(format!("nm-emu-saves-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(p: &Path, n: usize) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, vec![0u8; n]).unwrap(); }

    #[test]
    fn config_paths_are_read() {
        let t = "Roms=W:\\Emu\\Games\nRecent Rom 0=W:\\\\Emu\\\\x.nds\nsavefile_directory = \"/home/deck/saves/\"\nscale=2\nname = Ash";
        assert_eq!(paths_in(t), vec![PathBuf::from("W:\\Emu\\Games"), PathBuf::from("W:\\Emu\\x.nds"), PathBuf::from("/home/deck/saves")]);
    }

    #[test]
    fn finds_each_emulators_saves() {
        let d = tree();
        let (home, app) = (d.join("home"), d.join("app"));
        let p = places(Os::Windows, &home, &app);
        let roms = d.join("roms");
        put(&roms.join("Pokemon Emerald.gba"), 16);
        put(&roms.join("Pokemon Emerald.sav"), 128 * 1024);
        put(&roms.join("Pokemon White.nds.sav"), 512 * 1024);
        std::fs::create_dir_all(app.join("mGBA")).unwrap();
        std::fs::write(app.join("mGBA").join("config.ini"), format!("recent0={}\nrecent1={}\n", roms.join("Pokemon Emerald.gba").display(), roms.join("Pokemon White.nds").display())).unwrap();
        put(&app.join("RetroArch").join("saves").join("Gambatte").join("Pokemon Crystal.srm"), 32 * 1024);
        put(&app.join("RetroArch").join("saves").join("tiny.srm"), 100);
        let ctr = app.join("Azahar").join("sdmc").join("Nintendo 3DS").join("0".repeat(32)).join("0".repeat(32)).join("title").join("00040000").join("00055D00").join("data").join("00000001").join("main");
        put(&ctr, 400 * 1024);
        let portable = d.join("emu").join("desmume");
        std::fs::create_dir_all(&portable).unwrap();
        std::fs::write(portable.join("desmume.ini"), "Roms=Z:\\nothing\n").unwrap();
        put(&portable.join("Battery").join("Pokemon Black.dsv"), 512 * 1024 + 122);

        let found = find_in(&p, &[d.join("emu")]);
        let names: Vec<String> = found.iter().map(|s| format!("{} {}", s.emulator, s.file.file_name().unwrap().to_string_lossy())).collect();
        for want in ["mGBA Pokemon Emerald.sav", "mGBA Pokemon White.nds.sav", "RetroArch Pokemon Crystal.srm", "Azahar main", "desmume Pokemon Black.dsv"] {
            assert!(names.iter().any(|n| n == want), "{} missing from {:?}", want, names);
        }
        assert!(!names.iter().any(|n| n.contains("tiny")), "a file under 8 KB is no save");
        assert_eq!(found.iter().find(|s| s.emulator == "Azahar").unwrap().ctr_title.as_deref(), Some("00055d00"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn linux_looks_in_flatpaks() {
        let p = places(Os::Linux, Path::new("/home/deck"), Path::new(""));
        assert!(p.ctr.iter().any(|(_, d)| d.ends_with(".var/app/org.azahar_emu.Azahar/data/azahar-emu")));
        assert!(p.configs.iter().any(|(n, d)| n == "mGBA" && d.ends_with(".config/mgba")));
    }

    #[test]
    fn footer_is_cut_off() {
        let mut b = vec![7u8; 16];
        b.extend_from_slice(b"|<--Snip above here to create a raw sav");
        assert_eq!(without_footer(&b), &[7u8; 16][..]);
        assert_eq!(without_footer(&[1, 2, 3]), &[1, 2, 3][..]);
    }
}
