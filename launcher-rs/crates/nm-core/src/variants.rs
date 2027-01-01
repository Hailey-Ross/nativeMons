//! Variants: a randomized run of a game, listed as a game of its own with its own saves, in state\randomized\<id>.
//! A 3DS run keeps its changed RomFS files there, laid into Zakuro's mods folder only while it plays. A ROM-file run
//! (DS, GBA) keeps a whole changed copy of the cartridge there, which Fulldex plays directly.

use crate::config;
use crate::game_entry::{GameEntry, RomFile};
use crate::randomizer::{self, Options};
use std::path::{Path, PathBuf};

pub fn root() -> PathBuf { config::state().join("randomized") }
pub fn dir(id: &str) -> PathBuf { root().join(id) }
const RECORD: &str = "variant.json";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Variant {
    pub id: String,
    pub base: String,
    pub ctr: String,
    pub seed: String,
    pub options: String,
    pub made: String,
    /// The dump it was made from, by the launcher's key for it (title, size, time).
    pub dump: String,
    pub version: u32,
    pub summary: Vec<String>,
    pub files: Vec<String>,
    /// A ROM-file run: its cartridge's file name in the run's folder, and that file's SHA-1. Empty for a 3DS run.
    pub rom: String,
    pub rom_sha1: String,
}

impl Variant {
    fn to_json(&self) -> String {
        let v = serde_json::json!({
            "id": self.id, "base": self.base, "ctr": self.ctr, "seed": self.seed, "options": self.options,
            "made": self.made, "dump": self.dump, "randomizer": self.version, "summary": self.summary, "files": self.files,
            "rom": self.rom, "romSha1": self.rom_sha1,
        });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }
    fn from_json(t: &str) -> Option<Variant> {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let list = |k: &str| v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let r = Variant { id: s("id"), base: s("base"), ctr: s("ctr"), seed: s("seed"), options: s("options"), made: s("made"), dump: s("dump"),
            version: v.get("randomizer").and_then(|x| x.as_u64()).unwrap_or(0) as u32, summary: list("summary"), files: list("files"),
            rom: s("rom"), rom_sha1: s("romSha1") };
        // A ROM's name stays a plain name inside the run's folder.
        let rom_ok = r.rom.is_empty() || (r.rom.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') && !r.rom.starts_with('.'));
        (!r.id.is_empty() && !r.base.is_empty() && (!r.ctr.is_empty() || !r.rom.is_empty()) && rom_ok).then_some(r)
    }
    pub fn is_rom(&self) -> bool { !self.rom.is_empty() }
}

pub fn read(id: &str) -> Option<Variant> {
    let v = Variant::from_json(&std::fs::read_to_string(dir(id).join(RECORD)).ok()?)?;
    (v.id == id).then_some(v)
}
pub fn all() -> Vec<Variant> {
    let Ok(rd) = std::fs::read_dir(root()) else { return Vec::new() };
    let mut names: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    names.sort();
    names.iter().filter_map(|n| read(n)).collect()
}

/// The library's entries for the variants whose base game is listed: the base's dump and build, a save of their own.
pub fn entries(list: &[GameEntry]) -> Vec<GameEntry> {
    let mut out: Vec<GameEntry> = Vec::new();
    for v in all() {
        if list.iter().chain(out.iter()).any(|x| x.id == v.id) { continue; }
        if v.is_rom() {
            if let Some(g) = list.iter().find(|x| x.id == v.base && !x.is_hack() && x.ctr.is_none()).and_then(|b| rom_entry(&v, b)) { out.push(g); }
            continue;
        }
        let Some(b) = list.iter().find(|x| x.id == v.base && !x.is_hack() && x.ctr.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&v.ctr))) else { continue };
        let mut g = b.clone();
        g.id = v.id.clone();
        g.title = format!("{} Randomized", b.title);
        g.base_id = Some(b.id.clone());
        g.variant_seed = Some(v.seed.clone());
        g.known_hacks.clear();
        g.theme.game_id = Some(v.id.clone());
        out.push(g);
    }
    out
}

/// A new variant of `base`: randomized from its decrypted dump, written to a work folder, read back, then moved in.
pub fn create(base: &GameEntry, opts: &Options, seed: u64) -> Result<Variant, String> {
    if base.is_ds() { return create_ds(base, opts, seed); }
    if is_gba(base) { return create_gba(base, opts, seed); }
    let ctr = base.ctr.clone().ok_or("Only 3DS, DS and GBA games can be randomized here.")?;
    let game = randomizer::game_for(&ctr).ok_or("This game can't be randomized.")?;
    if base.is_hack() { return Err("A randomized run can't be randomized again: start from the original game.".into()); }
    let dump = base.ctr_plain_rom.clone().ok_or("A decrypted dump of this game is needed.")?;
    if !opts.any() { return Err("Turn on at least one thing to randomize.".into()); }
    let file = std::fs::File::open(&dump).map_err(|e| format!("The dump couldn't be opened: {}", e))?;
    let mut made = randomizer::randomize(std::io::BufReader::new(file), game, opts, seed)?;
    if made.files.is_empty() { return Err("Nothing changed with these settings.".into()); }
    let (id, seed_text) = new_id(base, seed);
    let v = Variant {
        id: id.clone(), base: base.id.clone(), ctr: ctr.to_uppercase(), seed: seed_text, options: opts.to_text(),
        made: crate::save_guard::now("yyyy-MM-dd HH:mm"), dump: base.roms.iter().find(|r| r.file == dump).map(|r| r.sha1.clone()).unwrap_or_default(),
        version: randomizer::VERSION, summary: made.summary.clone(), files: made.files.iter().map(|f| f.path.clone()).collect(), ..Default::default()
    };
    let work = root().join(format!(".making-{}", id));
    let r = (|| -> Result<(), String> {
        let io = |e: std::io::Error| e.to_string();
        if work.exists() { std::fs::remove_dir_all(&work).map_err(io)?; }
        // Each file is written, read back and compared, then checked against the dump before the run counts.
        let mut back = Vec::new();
        for f in made.files.drain(..) {
            let to = romfs_file(&work, &f.path)?;
            std::fs::create_dir_all(to.parent().unwrap()).map_err(io)?;
            std::fs::write(&to, &f.data).map_err(io)?;
            let b = std::fs::read(&to).map_err(io)?;
            if b != f.data { return Err(format!("{} didn't read back as written.", f.path)); }
            back.push((f.path, b));
        }
        std::fs::write(work.join(RECORD), v.to_json()).map_err(io)?;
        let file = std::fs::File::open(&dump).map_err(io)?;
        randomizer::verify(std::io::BufReader::new(file), game, &back)?;
        if Variant::from_json(&std::fs::read_to_string(work.join(RECORD)).map_err(io)?).as_ref() != Some(&v) { return Err("The run's record didn't read back.".into()); }
        std::fs::rename(&work, dir(&id)).map_err(io)
    })();
    if let Err(e) = r {
        let _ = std::fs::remove_dir_all(&work);
        return Err(format!("The randomized run couldn't be saved: {}", e));
    }
    Ok(v)
}

/// A free id for a new run of `base` (its seed's last six digits), and the seed as shown.
fn new_id(base: &GameEntry, seed: u64) -> (String, String) {
    let seed_text = randomizer::seed_text(seed);
    let stem = format!("{}-random-{}", base.id, seed_text[seed_text.len() - 6..].to_lowercase());
    let mut id = stem.clone();
    let mut n = 2;
    while dir(&id).exists() || root().join(format!(".making-{}", id)).exists() { id = format!("{}-{}", stem, n); n += 1; }
    (id, seed_text)
}

// ---------- ROM-file variants (DS, GBA): one changed copy of the cartridge each, played on Fulldex ----------

/// Keeps a randomized cartridge as a run of `base`, made from its dump `src`. `make(src, out)` writes the changed copy
/// to `out` in a work folder, checks it read back against `src` and returns the summary. The copy's SHA-1 and the
/// run's record (read back too) go with it, then the folder is moved in; nothing is left on failure. The file is
/// named after the run, so Fulldex names its save after the run too.
pub fn create_rom_variant(base: &GameEntry, src: &RomFile, opts: &Options, seed: u64, make: &dyn Fn(&Path, &Path) -> Result<Vec<String>, String>) -> Result<Variant, String> {
    if base.is_hack() { return Err("A randomized run can't be randomized again: start from the original game.".into()); }
    let ext = Path::new(&src.file).extension().map(|e| e.to_string_lossy().to_lowercase()).filter(|e| matches!(e.as_str(), "nds" | "gba"))
        .ok_or("Only DS and GBA ROMs can be randomized this way.")?;
    let (id, seed_text) = new_id(base, seed);
    let name = format!("{}.{}", id, ext);
    let work = root().join(format!(".making-{}", id));
    let r = (|| -> Result<Variant, String> {
        let io = |e: std::io::Error| e.to_string();
        std::fs::create_dir_all(&work).map_err(io)?;
        let out = work.join(&name);
        let summary = make(Path::new(&src.file), &out)?;
        let v = Variant {
            id: id.clone(), base: base.id.clone(), seed: seed_text.clone(), options: opts.to_text(), made: crate::save_guard::now("yyyy-MM-dd HH:mm"),
            dump: src.sha1.clone(), version: randomizer::VERSION, summary, rom: name.clone(),
            rom_sha1: crate::library::sha1_of(&out.to_string_lossy()).map_err(io)?, ..Default::default()
        };
        std::fs::write(work.join(RECORD), v.to_json()).map_err(io)?;
        if Variant::from_json(&std::fs::read_to_string(work.join(RECORD)).map_err(io)?).as_ref() != Some(&v) { return Err("The run's record didn't read back.".into()); }
        std::fs::rename(&work, dir(&id)).map_err(io)?;
        Ok(v)
    })();
    if r.is_err() { let _ = std::fs::remove_dir_all(&work); }
    r.map_err(|e| format!("The randomized run couldn't be saved: {}", e))
}

pub fn rom_file(v: &Variant) -> PathBuf { dir(&v.id).join(&v.rom) }

/// A ROM-file run as a game: its base game playing the run's own cartridge on Fulldex, on a save named after the run,
/// and none of the engines that only take clean dumps.
fn rom_entry(v: &Variant, b: &GameEntry) -> Option<GameEntry> {
    let path = rom_file(v);
    if b.fulldex_code.is_none() || !path.is_file() { return None; }
    let file = path.to_string_lossy().into_owned();
    let mut g = b.clone();
    g.id = v.id.clone();
    g.title = format!("{} Randomized", b.title);
    g.base_id = Some(b.id.clone());
    g.variant_seed = Some(v.seed.clone());
    g.known_hacks.clear();
    g.clean.clear();
    (g.gen1, g.nativeplat, g.pc, g.gen1_rom, g.nativeplat_rom, g.found_unsupported, g.found_sha1) = (None, None, None, None, None, None, None);
    (g.eidos, g.eidos_rom) = (None, None);
    g.imported = false;
    g.save = Some(format!("{}.sav", crate::library::fulldex_key(&file)));
    g.roms = vec![RomFile { file: file.clone(), sha1: v.rom_sha1.clone(), revision: b.chosen_rom().map_or(0, |r| r.revision), added: crate::library::creation_ticks(&path), ..Default::default() }];
    g.chosen = Some(0);
    g.fulldex_rom = Some(file);
    g.theme.game_id = Some(v.id.clone());
    Some(g)
}

/// The SHA-1s of every ROM-file run's cartridge: a copy of one found elsewhere (an engine's folder) is never another
/// dump of its base game, which would hand it the base game's save.
pub fn rom_hashes() -> std::collections::HashSet<String> { all().into_iter().filter(|v| v.is_rom() && !v.rom_sha1.is_empty()).map(|v| v.rom_sha1).collect() }

/// Writes `data` to `out` and reads it back: what's on disk, when it matches.
fn write_checked(out: &Path, data: &[u8]) -> Result<Vec<u8>, String> {
    std::fs::write(out, data).map_err(|e| e.to_string())?;
    let back = std::fs::read(out).map_err(|e| e.to_string())?;
    if back != data { return Err("The randomized game didn't read back as written.".into()); }
    Ok(back)
}

/// The dump a DS run starts from (a clean, decrypted one, the chosen one first) and the randomizer's table for it.
pub fn ds_source(base: &GameEntry) -> Result<(&RomFile, &'static randomizer::ds::Game), String> {
    let ok = |r: &&RomFile| r.verified() && !r.encrypted && r.file.to_lowercase().ends_with(".nds");
    let r = base.chosen_rom().filter(ok).or_else(|| base.roms.iter().find(ok)).ok_or("A clean dump of this game is needed (a known one, with its secure area patched for Fulldex).")?;
    let code = randomizer::nds::Rom::open(&mut std::fs::File::open(&r.file).map_err(|e| format!("The dump couldn't be opened: {}", e))?)?.code();
    let game = randomizer::ds::game_for(&code).ok_or_else(|| format!("This version of the game ({}) can't be randomized: only the US and European ones can.", code))?;
    Ok((r, game))
}
fn create_ds(base: &GameEntry, opts: &Options, seed: u64) -> Result<Variant, String> {
    if !opts.any() { return Err("Turn on at least one thing to randomize.".into()); }
    let (src, game) = ds_source(base)?;
    create_rom_variant(base, src, opts, seed, &|src, out| randomizer::ds::make(src, out, game, opts, seed).map(|x| x.0))
}

fn is_gba(g: &GameEntry) -> bool { g.console.as_deref() == Some("Game Boy Advance") }
/// The dump a GBA run is made from: the chosen one if the randomizer knows its revision, else another that it knows.
pub fn gba_dump(base: &GameEntry) -> Option<&RomFile> {
    if !is_gba(base) || base.is_hack() || base.fulldex_code.is_none() { return None; }
    let known = |r: &&RomFile| {
        let mut h = [0u8; 0xC0];
        !r.encrypted && std::fs::File::open(&r.file).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut h)).is_ok()
            && randomizer::gba::code_of(&h).is_some_and(|(c, v)| randomizer::gba::known(&c, v))
    };
    base.chosen_rom().filter(known).or_else(|| base.roms.iter().find(known))
}
fn create_gba(base: &GameEntry, opts: &Options, seed: u64) -> Result<Variant, String> {
    if !opts.any() { return Err("Turn on at least one thing to randomize.".into()); }
    let src = gba_dump(base).ok_or("No dump of this game is one the randomizer knows (FireRed or LeafGreen 1.0 or 1.1, or Emerald, in English).")?;
    create_rom_variant(base, src, opts, seed, &|src, out| {
        let original = std::fs::read(src).map_err(|e| format!("The dump couldn't be read: {}", e))?;
        let made = randomizer::gba::randomize(&original, opts, seed)?;
        let back = write_checked(out, &made.rom)?;
        randomizer::gba::verify(&original, &back)?;
        Ok(made.summary)
    })
}

/// Deletes a ROM-file run: its save and parked saves go to its backups first, then its cartridge, any copy Fulldex
/// made of it, and its folder.
/// Its other saves go to its backups, and its Nuzlocke run ends: a new run of the same seed starts clean.
fn drop_saves_and_run(g: &GameEntry) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let sets = crate::save_sets::root(g);
    if sets.is_dir() {
        let to = crate::save_guard::backup_folder(g).join(format!("deleted-run-saves-{}", crate::save_guard::now("yyyyMMdd-HHmmss")));
        crate::ctr3ds_saves::copy_dir(&sets, &to).map_err(io)?;
        std::fs::remove_dir_all(&sets).map_err(io)?;
    }
    if let Some(mut r) = crate::runs::load(&g.id).filter(|r| r.active()) { r.finish("lost"); crate::runs::save(&r).map_err(io)?; }
    Ok(())
}
fn remove_rom_variant(g: &GameEntry, v: &Variant) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let master = crate::saves::master_of(g);
    if master.is_file() {
        crate::save_guard::backup(g, Some(&master), "deleted-run").map_err(io)?;
        std::fs::remove_file(&master).map_err(io)?;
    }
    drop_saves_and_run(g)?;
    let copy = config::fulldex_dir().join("roms").join(&v.rom);
    if copy.is_file() && crate::library::sha1_of(&copy.to_string_lossy()).ok().as_deref() == Some(v.rom_sha1.as_str()) { std::fs::remove_file(&copy).map_err(io)?; }
    let d = dir(&g.id);
    if d.is_dir() { std::fs::remove_dir_all(&d).map_err(io)?; }
    Ok(())
}

// ---------- finished runs ----------
const FINISHED: &str = "finished.txt";
/// When the player marked a run finished, kept in the run's folder (a randomized dump's holds only this).
pub fn finished(id: &str) -> Option<String> {
    std::fs::read_to_string(dir(id).join(FINISHED)).ok().map(|t| t.trim().to_string())
}
/// Marks any randomized run finished, or still going.
pub fn set_finished(g: &GameEntry, on: bool) -> Result<(), String> {
    if !g.is_run() { return Err("That isn't a randomized run.".into()); }
    let f = dir(&g.id).join(FINISHED);
    let r = if on {
        std::fs::create_dir_all(dir(&g.id)).and_then(|_| std::fs::write(&f, crate::save_guard::now("yyyy-MM-dd HH:mm")))
    } else if f.is_file() { std::fs::remove_file(&f) } else { Ok(()) };
    r.map_err(|e| format!("It couldn't be marked: {}", e))
}
/// A randomized run still being played: Move Pokemon and shared saves stay off for it until it's marked finished.
/// Every kind of run (3DS, DS, GBA, Game Boy) asks this one function.
pub fn run_active(g: &GameEntry) -> bool { g.is_run() && finished(&g.id).is_none() }

/// A RomFS path such as "a/0/1/2" under a folder's romfs, refusing anything that could leave it.
fn romfs_file(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains(['\\', ':'])) { return Err(format!("{} isn't a RomFS path.", path)); }
    Ok(parts.iter().fold(folder.join("romfs"), |p, x| p.join(x)))
}

/// Deletes a variant: its saves go to its backups first, then its saves folder and files.
pub fn delete(g: &GameEntry) -> Result<(), String> {
    if g.variant_seed.is_none() { return Err("That isn't a randomized run.".into()); }
    if let Some(v) = read(&g.id).filter(|v| v.is_rom()) {
        if !crate::saves::running_games(&[]).is_empty() { return Err("A game is still running: close it first.".into()); }
        return remove_rom_variant(g, &v);
    }
    if crate::ctr3ds_saves::in_session(g) { return Err("It's still being played: close it first.".into()); }
    let io = |e: std::io::Error| e.to_string();
    let saves = crate::ctr3ds_saves::master(g);
    if saves.is_dir() {
        let to = crate::save_guard::backup_folder(g).join(format!("deleted-run-{}", crate::save_guard::now("yyyyMMdd-HHmmss")));
        crate::ctr3ds_saves::copy_dir(&saves, &to).map_err(io)?;
        std::fs::remove_dir_all(&saves).map_err(io)?;
    }
    drop_saves_and_run(g)?;
    let d = dir(&g.id);
    if d.is_dir() { std::fs::remove_dir_all(&d).map_err(io)?; }
    Ok(())
}

// ---------- the mods folder, during a variant's session only ----------
const MARK: &str = "nativemons-randomized.txt";
fn mods(data: &Path, ctr: &str) -> PathBuf { data.join("mods").join(ctr.to_uppercase()) }
fn kept(data: &Path, ctr: &str) -> PathBuf { data.join("mods").join(format!("{}.nativemons-kept", ctr.to_uppercase())) }

/// Takes a variant's files out of the mods folder and puts the player's own mods back. Safe to call any time.
pub fn unlay(data: &Path, ctr: &str) -> std::io::Result<()> {
    if ctr.is_empty() { return Ok(()); }
    let (m, k) = (mods(data, ctr), kept(data, ctr));
    if m.join(MARK).is_file() { std::fs::remove_dir_all(&m)?; }
    if k.is_dir() && !m.exists() { std::fs::rename(&k, &m)?; }
    if m.join(MARK).is_file() { return Err(std::io::Error::other("A randomized run's files are still in Zakuro's mods folder.")); }
    Ok(())
}
/// Lays a variant's files into the mods folder for its session; the player's own mods for that title wait aside.
pub fn lay(data: &Path, g: &GameEntry) -> std::io::Result<()> {
    let ctr = g.ctr.clone().unwrap_or_default();
    unlay(data, &ctr)?;
    let from = dir(&g.id).join("romfs");
    if !from.is_dir() { return Err(std::io::Error::other("This randomized run's files are missing.")); }
    let (m, k) = (mods(data, &ctr), kept(data, &ctr));
    if m.exists() {
        if k.exists() { return Err(std::io::Error::other("Zakuro's mods folder holds two sets of mods for this game: sort it out first.")); }
        std::fs::rename(&m, &k)?;
    }
    std::fs::create_dir_all(&m)?;
    // The mark goes first, so a copy cut short is still cleared before the original game plays.
    std::fs::write(m.join(MARK), &g.id)?;
    link_dir(&from, &m.join("romfs"))
}
/// Hard links where the drive allows (Zakuro only reads them), copies elsewhere.
fn link_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() { link_dir(&e.path(), &t)?; } else if std::fs::hard_link(e.path(), &t).is_err() { std::fs::copy(e.path(), &t)?; }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nm-variants-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn record_round_trip() {
        let v = Variant { id: "x-random-abc123".into(), base: "x".into(), ctr: "0004000000055D00".into(), seed: "00ABC123".into(), options: Options::default().to_text(), made: "2026-12-24 10:00".into(), dump: "ctr-1".into(), version: 1, summary: vec!["Wild".into()], files: vec!["a/0/1/2".into()], ..Default::default() };
        assert_eq!(Variant::from_json(&v.to_json()), Some(v));
        assert_eq!(Variant::from_json("{}"), None);
        let r = Variant { id: "black-random-abc123".into(), base: "black".into(), seed: "00ABC123".into(), rom: "black-random-abc123.nds".into(), rom_sha1: "ab".into(), ..Default::default() };
        assert_eq!(Variant::from_json(&r.to_json()), Some(r.clone()));
        for bad in ["../black.nds", "..\\black.nds", "c:black.nds", "..", ".nds", "a/b.nds"] { assert_eq!(Variant::from_json(&Variant { rom: bad.into(), ..r.clone() }.to_json()), None, "{}", bad); }
    }
    #[test]
    fn rom_variant_life() {
        let _turn = config::state_test_lock();
        let st = temp("rom-state");
        std::env::set_var("NATIVEMONS_STATE", &st);
        let rom = st.join("Pokemon Black.nds");
        std::fs::write(&rom, b"a DS ROM").unwrap();
        let src = RomFile { file: rom.to_string_lossy().into(), sha1: "abc".into(), clean_ok: true, ..Default::default() };
        let base = GameEntry { id: "black".into(), title: "Pokemon Black".into(), console: Some("Nintendo DS".into()), fulldex_code: Some("IRBO".into()), save: Some("black.sav".into()),
            nativeplat: Some("x".into()), eidos: Some("black".into()), eidos_rom: Some(src.file.clone()), clean: vec!["abc".into()], roms: vec![src.clone()], chosen: Some(0), ..Default::default() };
        // A failed make leaves nothing behind; only DS and GBA ROMs go this way.
        assert!(create_rom_variant(&base, &src, &Options::default(), 0xAB_CDEF_0123, &|_, _| Err("no".into())).is_err());
        assert!(all().is_empty() && std::fs::read_dir(root()).unwrap().next().is_none());
        let sfc = RomFile { file: "x.sfc".into(), ..src.clone() };
        assert!(create_rom_variant(&base, &sfc, &Options::default(), 1, &|_, o| { std::fs::write(o, b"x").unwrap(); Ok(vec![]) }).is_err());
        let v = create_rom_variant(&base, &src, &Options::default(), 0xAB_CDEF_0123, &|src, out| { let d = std::fs::read(src).map_err(|e| e.to_string())?; write_checked(out, &d)?; Ok(vec!["Wild".into()]) }).unwrap();
        assert_eq!((v.id.as_str(), v.rom.as_str(), v.dump.as_str(), v.seed.as_str()), ("black-random-ef0123", "black-random-ef0123.nds", "abc", "ABCDEF0123"));
        assert_eq!(read(&v.id), Some(v.clone()));
        assert_eq!(std::fs::read(rom_file(&v)).unwrap(), b"a DS ROM");
        assert!(rom_hashes().contains(&v.rom_sha1) && v.rom_sha1.len() == 40);
        let list = vec![base.clone()];
        let e = entries(&list);
        assert_eq!(e.len(), 1);
        let g = &e[0];
        let file = rom_file(&v).to_string_lossy().into_owned();
        assert_eq!((g.title.as_str(), g.save.as_deref(), g.fulldex_rom.as_deref(), g.base_id.as_deref()), ("Pokemon Black Randomized", Some("black-random-ef0123.sav"), Some(file.as_str()), Some("black")));
        assert!(g.is_variant() && g.is_run() && g.is_hack() && g.nativeplat.is_none() && g.eidos.is_none() && g.eidos_rom.is_none() && g.gen1.is_none() && g.clean.is_empty());
        assert!(run_active(g));
        // Fulldex plays the run's own copy, on the run's own save.
        let args = crate::play_prep::fulldex_ds_start(g, false).0.args;
        assert!(args.contains(&file) && args.contains("black-random-ef0123.sav") && !args.contains("black.sav\""), "{}", args);
        // Deleting it keeps its parked saves in its backups.
        let sets = crate::save_sets::root(g).join("2");
        std::fs::create_dir_all(&sets).unwrap();
        std::fs::write(sets.join("fulldex.sav"), b"parked").unwrap();
        remove_rom_variant(g, &v).unwrap();
        assert!(!dir(&v.id).exists() && !crate::save_sets::root(g).exists() && entries(&list).is_empty());
        let kept = std::fs::read_dir(crate::save_guard::backup_folder(g)).unwrap().flatten().next().unwrap().path();
        assert_eq!(std::fs::read(kept.join("2").join("fulldex.sav")).unwrap(), b"parked");
        assert_eq!(std::fs::read(&rom).unwrap(), b"a DS ROM", "the dump is only read");
        std::env::remove_var("NATIVEMONS_STATE");
        let _ = std::fs::remove_dir_all(&st);
    }
    #[test]
    fn a_run_is_active_until_marked_finished() {
        let _turn = crate::config::state_test_lock();
        let state = temp("finished");
        std::env::set_var("NATIVEMONS_STATE", &state);
        let base = GameEntry { id: "x".into(), ctr: Some("0004000000055D00".into()), ..Default::default() };
        let variant = GameEntry { id: "x-random-abc123".into(), base_id: Some("x".into()), variant_seed: Some("00ABC123".into()), ..base.clone() };
        let dump = GameEntry { id: "x-randomized-0a1b2c".into(), base_id: Some("x".into()), randomized_dump: Some(vec!["wild".into()]), ..base.clone() };
        assert!(!run_active(&base));
        assert!(set_finished(&base, true).is_err());
        for g in [&variant, &dump] {
            assert!(run_active(g));
            set_finished(g, true).unwrap();
            assert!(!run_active(g));
            assert!(finished(&g.id).is_some_and(|d| d.len() == "yyyy-MM-dd HH:mm".len()));
            set_finished(g, false).unwrap();
            assert!(run_active(g) && finished(&g.id).is_none());
            set_finished(g, false).unwrap();
        }
        // A randomized dump's folder holds only its mark: it never reads as a variant.
        set_finished(&dump, true).unwrap();
        assert!(all().is_empty());
        let _ = std::fs::remove_dir_all(&state);
    }
    #[test]
    fn romfs_paths_stay_inside() {
        let f = Path::new("base");
        assert_eq!(romfs_file(f, "a/0/1/2").unwrap(), f.join("romfs").join("a").join("0").join("1").join("2"));
        for bad in ["../x", "a//b", "a/../../b", "c:/x", "a\\b"] { assert!(romfs_file(f, bad).is_err(), "{}", bad); }
    }
    #[test]
    fn players_mods_wait_aside_and_come_back() {
        let data = temp("mods");
        let ctr = "0004000000055D00";
        let own = mods(&data, ctr).join("romfs").join("own.bin");
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, b"mine").unwrap();
        // A variant's files in the folder (as lay leaves them), the player's set aside.
        std::fs::rename(mods(&data, ctr), kept(&data, ctr)).unwrap();
        std::fs::create_dir_all(mods(&data, ctr).join("romfs").join("a")).unwrap();
        std::fs::write(mods(&data, ctr).join(MARK), "x-random").unwrap();
        std::fs::write(mods(&data, ctr).join("romfs").join("a").join("2"), b"rando").unwrap();
        unlay(&data, ctr).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), b"mine");
        assert!(!kept(&data, ctr).exists());
        assert!(!mods(&data, ctr).join(MARK).exists());
        // Nothing of ours there: unlay leaves the player's mods alone.
        unlay(&data, ctr).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), b"mine");
        let _ = std::fs::remove_dir_all(&data);
    }
}
