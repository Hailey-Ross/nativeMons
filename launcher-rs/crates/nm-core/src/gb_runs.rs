//! Randomized runs of the games Gen1Recomp plays. A run is one of the game's saves (a save set) with its own new
//! Gen1Recomp slot; its record and generated mod live in that save's folder. Only while it plays is the mod laid
//! into Gen1Recomp's mods folder, and it goes again when the session ends or the launcher starts.

use crate::config;
use crate::engines::{gen1_cli, win_sep};
use crate::game_entry::GameEntry;
use crate::randomizer::{gb, seed_text, Options};
use crate::save_sets;
use std::path::{Path, PathBuf};

const RECORD: &str = "randomized.json";
const MOD: &str = "mod";
const MARK: &str = "nativemons-randomized.txt";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub seed: String,
    pub options: String,
    pub made: String,
    pub version: u32,
    pub fingerprint: String,
    pub summary: Vec<String>,
    pub finished: Option<String>,
}

impl Run {
    pub fn active(&self) -> bool { self.finished.is_none() }
    fn to_json(&self) -> String {
        let v = serde_json::json!({ "seed": self.seed, "options": self.options, "made": self.made, "randomizer": self.version,
            "fingerprint": self.fingerprint, "summary": self.summary, "finished": self.finished });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }
    fn from_json(t: &str) -> Option<Run> {
        let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).ok()?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let r = Run { seed: s("seed"), options: s("options"), made: s("made"), version: v.get("randomizer").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
            fingerprint: s("fingerprint"), summary: v.get("summary").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            finished: v.get("finished").and_then(|x| x.as_str()).map(String::from) };
        (!r.seed.is_empty()).then_some(r)
    }
}

/// A game whose saves Gen1Recomp keeps, in a version the randomizer knows.
pub fn supported(g: &GameEntry) -> bool { !g.is_hack() && g.gen1.as_deref().and_then(gb::generation_of).is_some() }

pub fn read(g: &GameEntry, set: &str) -> Option<Run> {
    if g.gen1.is_none() || set.is_empty() { return None; }
    Run::from_json(&std::fs::read_to_string(save_sets::dir(g, set).join(RECORD)).ok()?)
}
/// The save in use is a randomized run (finished or not).
pub fn on_run(g: &GameEntry) -> bool { g.gen1.is_some() && save_sets::dir(g, &save_sets::active(g)).join(RECORD).is_file() }
/// The save in use is a run still being played: Move Pokemon and shared saves wait until it's marked finished.
pub fn in_run(g: &GameEntry) -> bool { on_run(g) && read(g, &save_sets::active(g)).is_some_and(|r| r.active()) }
pub fn current(g: &GameEntry) -> Option<Run> { if on_run(g) { read(g, &save_sets::active(g)) } else { None } }

fn write_record(g: &GameEntry, set: &str, r: &Run) -> std::io::Result<()> {
    let f = save_sets::dir(g, set).join(RECORD);
    let part = f.with_extension("json.part");
    std::fs::write(&part, r.to_json())?;
    std::fs::rename(&part, &f)
}
pub fn finish(g: &GameEntry) -> Result<(), String> {
    let set = save_sets::active(g);
    let mut r = read(g, &set).ok_or("This save isn't a randomized run.")?;
    r.finished = Some(crate::save_guard::now("yyyy-MM-dd HH:mm"));
    write_record(g, &set, &r).map_err(|e| e.to_string())
}

/// Writes the mod and record into a save's folder: made aside, read back, then moved in.
fn write_run(folder: &Path, plan: &gb::Plan, r: &Run) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let work = folder.join(".making");
    if work.exists() { std::fs::remove_dir_all(&work).map_err(io)?; }
    let files = [("manifest.json", gb::manifest(plan)), ("main.lua", gb::main_lua(plan))];
    std::fs::create_dir_all(work.join(MOD)).map_err(io)?;
    for (name, text) in &files {
        let f = work.join(MOD).join(name);
        std::fs::write(&f, text).map_err(io)?;
        if std::fs::read_to_string(&f).map_err(io)? != *text { return Err(format!("{} didn't read back as written.", name)); }
    }
    std::fs::write(work.join(RECORD), r.to_json()).map_err(io)?;
    if Run::from_json(&std::fs::read_to_string(work.join(RECORD)).map_err(io)?).as_ref() != Some(r) { return Err("The run's record didn't read back.".into()); }
    if folder.join(MOD).exists() { std::fs::remove_dir_all(folder.join(MOD)).map_err(io)?; }
    std::fs::rename(work.join(MOD), folder.join(MOD)).map_err(io)?;
    std::fs::rename(work.join(RECORD), folder.join(RECORD)).map_err(io)?;
    std::fs::remove_dir_all(&work).map_err(io)
}

/// A new randomized run of `g`: a new save with a new Gen1Recomp slot, put in use. The other saves aren't touched.
pub fn create(games: &[GameEntry], g: &GameEntry, opts: &Options, seed: u64) -> Result<String, String> {
    if !supported(g) { return Err("This game can't be randomized.".into()); }
    if !g.on_gen1() { return Err(format!("{} needs Gen1Recomp for a randomized run.", g.title)); }
    if !g.imported { return Err(format!("Prepare {} first: play it once, and the launcher prepares it.", g.title)); }
    let plan = gb::plan(g.gen1.as_deref().unwrap_or(""), opts, seed)?;
    let r = Run { seed: seed_text(seed), options: opts.to_text(), made: crate::save_guard::now("yyyy-MM-dd HH:mm"), version: gb::VERSION,
        fingerprint: gb::fingerprint(&plan), summary: gb::summary(&plan), finished: None };
    let set = save_sets::next(g).map_err(|e| e.to_string())?;
    let r2 = (|| -> Result<(), String> {
        save_sets::set_name(g, &set, &format!("Randomized {}", r.seed)).map_err(|e| e.to_string())?;
        write_run(&save_sets::dir(g, &set), &plan, &r)?;
        match crate::saves::switch_save(games, g, &set) { Some(p) => Err(p), None => Ok(()) }
    })();
    if let Err(e) = r2 {
        // A save the switch got as far as putting in use stays, so nothing in it is lost.
        if save_sets::active(g) != set { let _ = std::fs::remove_dir_all(save_sets::dir(g, &set)); }
        return Err(e);
    }
    Ok(set)
}

/// A copy of a run's save is a run too, with the same seed.
pub fn copy_run(g: &GameEntry, from: &str, to: &str) -> std::io::Result<()> {
    let (a, b) = (save_sets::dir(g, from), save_sets::dir(g, to));
    if !a.join(RECORD).is_file() { return Ok(()); }
    std::fs::create_dir_all(b.join(MOD))?;
    for e in std::fs::read_dir(a.join(MOD))?.flatten() { if e.path().is_file() { std::fs::copy(e.path(), b.join(MOD).join(e.file_name()))?; } }
    std::fs::copy(a.join(RECORD), b.join(RECORD))?;
    Ok(())
}

// ---------- Gen1Recomp's mods folder, during a run's session only ----------
fn laid_file() -> PathBuf { config::state().join("randomized").join("gb-laid.txt") }

fn mods_folder() -> Option<PathBuf> {
    let paths = gen1_cli("paths")?;
    paths.split('\n').map(|l| l.trim_end_matches('\r')).find_map(|l| l.strip_prefix("mods\t")).map(|p| PathBuf::from(win_sep(p.trim())))
}

/// Takes a laid run's mod out of Gen1Recomp's mods folder. Safe to call any time; only a folder with our mark goes.
pub fn unlay() -> Result<(), String> {
    let f = laid_file();
    let Ok(t) = std::fs::read_to_string(&f) else { return Ok(()) };
    let dir = PathBuf::from(t.trim());
    if !t.trim().is_empty() && dir.join(MARK).is_file() { std::fs::remove_dir_all(&dir).map_err(|e| format!("A randomized run's mod is still in Gen1Recomp's mods folder: {}", e))?; }
    std::fs::remove_file(&f).map_err(|e| e.to_string())
}

/// Lays the run in use into Gen1Recomp's mods folder and switches it on for that game, for one session.
pub fn lay(g: &GameEntry) -> Result<(), String> {
    unlay()?;
    let set = save_sets::active(g);
    read(g, &set).ok_or("This save isn't a randomized run.")?;
    let from = save_sets::dir(g, &set).join(MOD);
    if !from.join("manifest.json").is_file() || !from.join("main.lua").is_file() { return Err("This randomized run's mod is missing.".into()); }
    let version = g.gen1.clone().unwrap_or_default();
    let id = gb::mod_id(&version);
    let mods = mods_folder().ok_or("Gen1Recomp didn't say where its mods are.")?;
    let to = mods.join(&id);
    if to.exists() && !to.join(MARK).is_file() { return Err(format!("Gen1Recomp's mods folder already has a mod named {}: move it out first.", id)); }
    let io = |e: std::io::Error| e.to_string();
    // The record goes first, so a copy cut short is still taken out.
    std::fs::create_dir_all(laid_file().parent().unwrap()).map_err(io)?;
    std::fs::write(laid_file(), to.to_string_lossy().as_bytes()).map_err(io)?;
    if to.exists() { std::fs::remove_dir_all(&to).map_err(io)?; }
    std::fs::create_dir_all(&to).map_err(io)?;
    std::fs::write(to.join(MARK), format!("{}\t{}", g.id, set)).map_err(io)?;
    for name in ["manifest.json", "main.lua"] { std::fs::copy(from.join(name), to.join(name)).map_err(io)?; }
    gen1_cli(&format!("set {} {} on", version, id)).ok_or("Gen1Recomp couldn't switch the run's mod on.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_round_trip() {
        let r = Run { seed: "00000ABCDE".into(), options: Options::default().to_text(), made: "2026-12-24 10:00".into(), version: 1, fingerprint: "ff".into(), summary: vec!["Types: new for 151 Pokemon".into()], finished: None };
        assert_eq!(Run::from_json(&r.to_json()), Some(r.clone()));
        let done = Run { finished: Some("2026-12-25 09:00".into()), ..r };
        assert!(!done.active());
        assert_eq!(Run::from_json(&done.to_json()), Some(done));
        assert_eq!(Run::from_json("{}"), None);
    }
    #[test]
    fn run_files_are_written_whole() {
        let d = std::env::temp_dir().join(format!("nm-gb-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let plan = gb::plan("red", &Options::default(), 77).unwrap();
        let r = Run { seed: seed_text(77), options: Options::default().to_text(), made: "now".into(), version: gb::VERSION, fingerprint: gb::fingerprint(&plan), summary: gb::summary(&plan), finished: None };
        write_run(&d, &plan, &r).unwrap();
        assert_eq!(std::fs::read_to_string(d.join(MOD).join("main.lua")).unwrap(), gb::main_lua(&plan));
        assert_eq!(std::fs::read_to_string(d.join(MOD).join("manifest.json")).unwrap(), gb::manifest(&plan));
        assert_eq!(Run::from_json(&std::fs::read_to_string(d.join(RECORD)).unwrap()), Some(r));
        assert!(!d.join(".making").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
