//! Variants: a randomized run of a 3DS game, listed as a game of its own with its own saves. Its changed RomFS files
//! live in state\randomized\<id>; only while it plays are they laid into Zakuro's mods folder for its title.

use crate::config;
use crate::game_entry::GameEntry;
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
}

impl Variant {
    fn to_json(&self) -> String {
        let v = serde_json::json!({
            "id": self.id, "base": self.base, "ctr": self.ctr, "seed": self.seed, "options": self.options,
            "made": self.made, "dump": self.dump, "randomizer": self.version, "summary": self.summary, "files": self.files,
        });
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }
    fn from_json(t: &str) -> Option<Variant> {
        let v: serde_json::Value = serde_json::from_str(t).ok()?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let list = |k: &str| v.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let r = Variant { id: s("id"), base: s("base"), ctr: s("ctr"), seed: s("seed"), options: s("options"), made: s("made"), dump: s("dump"),
            version: v.get("randomizer").and_then(|x| x.as_u64()).unwrap_or(0) as u32, summary: list("summary"), files: list("files") };
        (!r.id.is_empty() && !r.base.is_empty() && !r.ctr.is_empty()).then_some(r)
    }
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
        let Some(b) = list.iter().find(|x| x.id == v.base && !x.is_hack() && x.ctr.as_deref().is_some_and(|c| c.eq_ignore_ascii_case(&v.ctr))) else { continue };
        if list.iter().chain(out.iter()).any(|x| x.id == v.id) { continue; }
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
    let ctr = base.ctr.clone().ok_or("Only 3DS games can be randomized.")?;
    let game = randomizer::game_for(&ctr).ok_or("This game can't be randomized.")?;
    if base.is_hack() { return Err("A randomized run can't be randomized again: start from the original game.".into()); }
    let dump = base.ctr_plain_rom.clone().ok_or("A decrypted dump of this game is needed.")?;
    if !opts.any() { return Err("Turn on at least one thing to randomize.".into()); }
    let file = std::fs::File::open(&dump).map_err(|e| format!("The dump couldn't be opened: {}", e))?;
    let mut made = randomizer::randomize(std::io::BufReader::new(file), game, opts, seed)?;
    if made.files.is_empty() { return Err("Nothing changed with these settings.".into()); }
    let seed_text = randomizer::seed_text(seed);
    let stem = format!("{}-random-{}", base.id, seed_text[seed_text.len() - 6..].to_lowercase());
    let mut id = stem.clone();
    let mut n = 2;
    while dir(&id).exists() { id = format!("{}-{}", stem, n); n += 1; }
    let v = Variant {
        id: id.clone(), base: base.id.clone(), ctr: ctr.to_uppercase(), seed: seed_text, options: opts.to_text(),
        made: crate::save_guard::now("yyyy-MM-dd HH:mm"), dump: base.roms.iter().find(|r| r.file == dump).map(|r| r.sha1.clone()).unwrap_or_default(),
        version: randomizer::VERSION, summary: made.summary.clone(), files: made.files.iter().map(|f| f.path.clone()).collect(),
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

/// A RomFS path such as "a/0/1/2" under a folder's romfs, refusing anything that could leave it.
fn romfs_file(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.iter().any(|p| p.is_empty() || *p == "." || *p == ".." || p.contains(['\\', ':'])) { return Err(format!("{} isn't a RomFS path.", path)); }
    Ok(parts.iter().fold(folder.join("romfs"), |p, x| p.join(x)))
}

/// Deletes a variant: its saves go to its backups first, then its saves folder and files.
pub fn delete(g: &GameEntry) -> Result<(), String> {
    if g.variant_seed.is_none() { return Err("That isn't a randomized run.".into()); }
    if crate::ctr3ds_saves::in_session(g) { return Err("It's still being played: close it first.".into()); }
    let io = |e: std::io::Error| e.to_string();
    let saves = crate::ctr3ds_saves::master(g);
    if saves.is_dir() {
        let to = crate::save_guard::backup_folder(g).join(format!("deleted-run-{}", crate::save_guard::now("yyyyMMdd-HHmmss")));
        crate::ctr3ds_saves::copy_dir(&saves, &to).map_err(io)?;
        std::fs::remove_dir_all(&saves).map_err(io)?;
    }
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
        let v = Variant { id: "x-random-abc123".into(), base: "x".into(), ctr: "0004000000055D00".into(), seed: "00ABC123".into(), options: Options::default().to_text(), made: "2026-12-24 10:00".into(), dump: "ctr-1".into(), version: 1, summary: vec!["Wild".into()], files: vec!["a/0/1/2".into()] };
        assert_eq!(Variant::from_json(&v.to_json()), Some(v));
        assert_eq!(Variant::from_json("{}"), None);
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
