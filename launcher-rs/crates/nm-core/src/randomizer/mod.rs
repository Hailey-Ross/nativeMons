//! The randomizer: seeded, reproducible changes to a game's data only, never its code. The 3DS games' RomFS archives
//! (GARC) are here; the DS games' (NARC) in ds.rs, FireRed, LeafGreen and Emerald in gba.rs, and the games
//! Gen1Recomp plays (as a mod) in gb.rs. variants.rs keeps a 3DS, DS or GBA run.

pub mod clean;
pub mod data;
pub mod ds;
pub mod garc;
pub mod gb;
pub mod gba;
pub mod lz11;
pub mod narc;
pub mod nds;
pub mod romfs;

use std::io::{Read, Seek};

/// Bump when the same seed and options would give different files, so an old variant's record says how it was made.
pub const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { XY, ORAS, SM, USUM }

/// Where one game keeps the data the randomizer changes (RomFS paths), from the GARC numbers pk3DS lists.
#[derive(Debug)]
pub struct Game {
    pub tid: &'static str,
    pub kind: Kind,
    pub personal: &'static str,
    pub levelup: &'static str,
    pub evolution: &'static str,
    pub trdata: &'static str,
    pub trpoke: &'static str,
    pub encdata: &'static str,
    pub statics: Option<&'static str>,
    pub max_species: u16,
}

impl Game {
    pub fn gen7(&self) -> bool { matches!(self.kind, Kind::SM | Kind::USUM) }
    pub fn personal_size(&self) -> usize { match self.kind { Kind::XY => 0x40, Kind::ORAS => 0x50, _ => 0x54 } }
    pub fn evo_size(&self) -> usize { if self.gen7() { 8 } else { 6 } }
}

const fn xy(tid: &'static str) -> Game { Game { tid, kind: Kind::XY, personal: "a/2/1/8", levelup: "a/2/1/4", evolution: "a/2/1/5", trdata: "a/0/3/8", trpoke: "a/0/4/0", encdata: "a/0/1/2", statics: None, max_species: 721 } }
const fn oras(tid: &'static str) -> Game { Game { tid, kind: Kind::ORAS, personal: "a/1/9/5", levelup: "a/1/9/1", evolution: "a/1/9/2", trdata: "a/0/3/6", trpoke: "a/0/3/8", encdata: "a/0/1/3", statics: None, max_species: 721 } }
const fn sm(tid: &'static str, enc: &'static str) -> Game { Game { tid, kind: Kind::SM, personal: "a/0/1/7", levelup: "a/0/1/3", evolution: "a/0/1/4", trdata: "a/1/0/5", trpoke: "a/1/0/6", encdata: enc, statics: Some("a/1/5/5"), max_species: 802 } }
const fn usum(tid: &'static str, enc: &'static str) -> Game { Game { tid, kind: Kind::USUM, personal: "a/0/1/7", levelup: "a/0/1/3", evolution: "a/0/1/4", trdata: "a/1/0/6", trpoke: "a/1/0/7", encdata: enc, statics: Some("a/1/5/9"), max_species: 807 } }

pub static GAMES: [Game; 8] = [
    xy("0004000000055D00"), xy("0004000000055E00"),
    oras("000400000011C400"), oras("000400000011C500"),
    sm("0004000000164800", "a/0/8/2"), sm("0004000000175E00", "a/0/8/3"),
    usum("00040000001B5000", "a/0/8/2"), usum("00040000001B5100", "a/0/8/3"),
];

pub fn game_for(tid: &str) -> Option<&'static Game> { GAMES.iter().find(|g| g.tid.eq_ignore_ascii_case(tid)) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wild { Off, PerArea, Global }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub wild: Wild,
    pub trainers: bool,
    pub starters: bool,
    pub statics: bool,
    pub types: bool,
    pub abilities: bool,
    pub evolutions: bool,
    /// Picks keep a similar base stat total to what they replace.
    pub similar: bool,
    /// Legendary, Mythical and Ultra Beast Pokemon can show up in the wild and in trainers' teams.
    pub legends: bool,
}

impl Default for Options {
    fn default() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: false, types: false, abilities: false, evolutions: false, similar: true, legends: false } }
}

impl Options {
    pub fn to_text(&self) -> String {
        let on = |b: bool| if b { "on" } else { "off" };
        let wild = match self.wild { Wild::Off => "off", Wild::PerArea => "area", Wild::Global => "global" };
        format!("wild={};trainers={};starters={};statics={};types={};abilities={};evolutions={};similar={};legends={}", wild, on(self.trainers), on(self.starters), on(self.statics), on(self.types), on(self.abilities), on(self.evolutions), on(self.similar), on(self.legends))
    }
    pub fn from_text(t: &str) -> Options {
        let mut o = Options::default();
        for pair in t.split(';') {
            let Some((k, v)) = pair.split_once('=') else { continue };
            let b = v.trim() == "on";
            match k.trim() {
                "wild" => o.wild = match v.trim() { "off" => Wild::Off, "global" => Wild::Global, _ => Wild::PerArea },
                "trainers" => o.trainers = b,
                "starters" => o.starters = b,
                "statics" => o.statics = b,
                "types" => o.types = b,
                "abilities" => o.abilities = b,
                "evolutions" => o.evolutions = b,
                "similar" => o.similar = b,
                "legends" => o.legends = b,
                _ => {}
            }
        }
        o
    }
    pub fn any(&self) -> bool { self.wild != Wild::Off || self.trainers || self.starters || self.statics || self.types || self.abilities || self.evolutions }
}

/// SplitMix64: small, fast and the same on every system, so a seed always gives the same run.
#[derive(Clone, Debug)]
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed) }
    /// Each category draws from its own stream, so turning one on or off leaves the others' picks alone.
    pub fn for_part(seed: u64, part: &str) -> Rng { Rng(seed ^ fnv(part.as_bytes())) }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize { if n == 0 { 0 } else { (self.next_u64() % n as u64) as usize } }
}
pub fn fnv(b: &[u8]) -> u64 { b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &c| (h ^ c as u64).wrapping_mul(0x0100_0000_01b3)) }

/// A seed as the player sees it: ten hex digits.
pub fn seed_text(seed: u64) -> String { format!("{:010X}", seed & 0xFF_FFFF_FFFF) }
/// What the player typed: hex digits as they are, any other text by its hash. None when empty.
pub fn parse_seed(t: &str) -> Option<u64> {
    let t = t.trim();
    if t.is_empty() { return None; }
    let hex: String = t.chars().filter(|c| *c != '-' && *c != ' ').collect();
    if hex.len() <= 10 && !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) { return u64::from_str_radix(&hex, 16).ok(); }
    Some(fnv(t.as_bytes()) & 0xFF_FFFF_FFFF)
}
pub fn new_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    Rng::new(t ^ std::process::id() as u64).next_u64() & 0xFF_FFFF_FFFF
}

/// One changed archive: its RomFS path and new bytes.
pub struct Output {
    pub path: String,
    pub data: Vec<u8>,
}

pub struct Made {
    pub files: Vec<Output>,
    /// One line per category: what changed, in numbers.
    pub summary: Vec<String>,
}

/// Reads what it needs from the dump and returns the changed archives. Nothing is written.
pub fn randomize<R: Read + Seek>(dump: R, game: &'static Game, opts: &Options, seed: u64) -> Result<Made, String> {
    let mut fs = romfs::RomFs::open(dump)?;
    let mut load = |p: &str| -> Result<garc::Garc, String> { garc::Garc::parse(fs.read(p)?).map_err(|e| format!("{} ({})", e, p)) };
    let mut set = data::Set {
        game,
        personal: load(game.personal)?,
        levelup: load(game.levelup)?,
        evolution: load(game.evolution)?,
        trdata: if opts.trainers { Some(load(game.trdata)?) } else { None },
        trpoke: if opts.trainers { Some(load(game.trpoke)?) } else { None },
        encdata: if opts.wild != Wild::Off { Some(load(game.encdata)?) } else { None },
        statics: match game.statics { Some(p) if opts.starters || opts.statics => Some(load(p)?), _ => None },
        wild: None,
    };
    // The wild archive can be hundreds of MB: the copy kept for checks holds only its fingerprint.
    let enc = set.encdata.take();
    let mut before = set.clone();
    before.wild = enc.as_ref().map(|e| data::wild_print(game, e));
    set.encdata = enc;
    let summary = data::run(&mut set, opts, seed)?;
    let mut changed: Vec<&'static str> = set.archives(&before).into_iter().filter(|(_, now, was)| now.data != was.data).map(|x| x.0).collect();
    if let (Some(e), Some(p)) = (&set.encdata, &before.wild) { if data::wild_changes(p, e) > 0 { changed.push(game.encdata); } }
    let mut files = Vec::new();
    for path in changed {
        let data = std::mem::take(&mut set.archive_mut(path).ok_or("An archive went missing.")?.data);
        data::check(game, path, &before, &data)?;
        files.push(Output { path: path.to_string(), data });
    }
    Ok(Made { files, summary })
}

/// Reads changed archives (as written to disk) against the dump they came from: each must read, keep its layout and
/// hold only real Pokemon where the original held them. One line per archive: its size and how many bytes differ.
pub fn verify<R: Read + Seek>(dump: R, game: &'static Game, files: &[(String, Vec<u8>)]) -> Result<Vec<String>, String> {
    let mut fs = romfs::RomFs::open(dump)?;
    let mut load = |p: &str| -> Result<garc::Garc, String> { garc::Garc::parse(fs.read(p)?).map_err(|e| format!("{} ({})", e, p)) };
    let mut before = data::Set {
        game,
        personal: load(game.personal)?,
        levelup: load(game.levelup)?,
        evolution: load(game.evolution)?,
        trdata: Some(load(game.trdata)?),
        trpoke: Some(load(game.trpoke)?),
        encdata: None,
        statics: match game.statics { Some(p) => Some(load(p)?), None => None },
        wild: None,
    };
    if files.iter().any(|f| f.0 == game.encdata) { before.wild = Some(data::wild_print(game, &load(game.encdata)?)); }
    let mut lines = Vec::new();
    for (path, bytes) in files {
        data::check(game, path, &before, bytes)?;
        if let (true, Some(p)) = (path == game.encdata, &before.wild) {
            let now = garc::Garc::parse(bytes.clone())?;
            lines.push(format!("{}: {} bytes (was {}), {} of {} entries changed", path, bytes.len(), p.size, data::wild_changes(p, &now), now.len()));
            continue;
        }
        let was = &before.archives(&before).into_iter().find(|x| x.0 == path.as_str()).ok_or_else(|| format!("{} isn't one the randomizer changes.", path))?.1.data;
        let size = if was.len() == bytes.len() { format!("{} bytes", bytes.len()) } else { format!("{} bytes (was {})", bytes.len(), was.len()) };
        lines.push(format!("{}: {}, {} changed", path, size, was.iter().zip(bytes).filter(|(a, b)| a != b).count()));
    }
    Ok(lines)
}

/// A dump's identity: "part=checksum" for each part randomizers change (data::identity). It reads the game data
/// archives (Sun and Moon's wild data is about 350 MB), so the library keeps the result per file.
pub fn identity<R: Read + Seek>(dump: R, game: &'static Game) -> Result<String, String> {
    let mut fs = romfs::RomFs::open(dump)?;
    let mut load = |p: &str| -> Result<garc::Garc, String> { garc::Garc::parse(fs.read(p)?).map_err(|e| format!("{} ({})", e, p)) };
    let set = data::Set {
        game,
        personal: load(game.personal)?,
        levelup: load(game.levelup)?,
        evolution: load(game.evolution)?,
        trdata: Some(load(game.trdata)?),
        trpoke: Some(load(game.trpoke)?),
        encdata: Some(load(game.encdata)?),
        statics: match game.statics { Some(p) => Some(load(p)?), None => None },
        wild: None,
    };
    Ok(data::identity(&set).iter().map(|(k, v)| format!("{}={:016x}", k, v)).collect::<Vec<_>>().join(";"))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DumpKind {
    /// Its data matches a clean dump of its game.
    Clean,
    /// It differs from every clean dump known for its game; the parts that differ from the closest one.
    Randomized(Vec<String>),
    /// No clean dump of its game is known, or its data couldn't be read: it stays with its game, as before.
    Unknown,
}

/// What a 3DS dump is, by its identity against the clean dumps known for its title and revision. A revision with
/// no known clean identity is Unknown, so it stays with its game.
pub fn classify(tid: &str, version: u16, identity: &str) -> DumpKind {
    let known: Vec<&str> = clean::CLEAN.iter().filter(|c| c.0.eq_ignore_ascii_case(tid) && c.1 == version).map(|c| c.2).collect();
    if known.is_empty() || identity.is_empty() { return DumpKind::Unknown; }
    if known.contains(&identity) { return DumpKind::Clean; }
    let parts = |t: &str| t.split(';').filter_map(|p| p.split_once('=')).map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    let mine = parts(identity);
    if mine.is_empty() { return DumpKind::Unknown; }
    let differ = |k: &str| { let kp = parts(k); mine.iter().filter(|(n, v)| !kp.iter().any(|x| &x.0 == n && &x.1 == v)).map(|x| x.0.clone()).collect::<Vec<_>>() };
    DumpKind::Randomized(known.iter().map(|k| differ(k)).min_by_key(|d| d.len()).unwrap_or_default())
}

/// A part's name as the player reads it.
pub fn part_name(part: &str) -> &str {
    match part { "wild" => "wild Pokemon", "trainers" => "trainers' Pokemon", "gifts" => "gift Pokemon", "types" => "types", "abilities" => "abilities", "evolutions" => "evolutions", x => x }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dumps_are_told_apart_by_their_parts() {
        let (tid, ver, clean) = clean::CLEAN[0];
        assert_eq!(classify(tid, ver, clean), DumpKind::Clean);
        assert_eq!(classify(&tid.to_lowercase(), ver, clean), DumpKind::Clean);
        let wild_at = clean.find("wild=").unwrap() + 5;
        let mut changed = clean.to_string();
        changed.replace_range(wild_at..wild_at + 16, "0123456789abcdef");
        assert_eq!(classify(tid, ver, &changed), DumpKind::Randomized(vec!["wild".into()]));
        assert_eq!(classify("0004000000030000", ver, clean), DumpKind::Unknown);
        assert_eq!(classify(tid, ver, ""), DumpKind::Unknown);
        assert_eq!(classify(tid, ver + 1, clean), DumpKind::Unknown, "an unlisted revision stays with its game");
        assert_eq!(classify(tid, ver, "nonsense"), DumpKind::Unknown);
        assert!(GAMES.iter().all(|g| clean::CLEAN.iter().any(|c| c.0 == g.tid)), "a clean identity for every title");
    }
    #[test]
    fn options_round_trip() {
        let o = Options { wild: Wild::Global, trainers: false, starters: true, statics: true, types: true, abilities: false, evolutions: true, similar: false, legends: true };
        assert_eq!(Options::from_text(&o.to_text()), o);
        assert_eq!(Options::from_text(""), Options::default());
    }
    #[test]
    fn seeds() {
        assert_eq!(parse_seed("4F2A91C3D0"), Some(0x4F2A91C3D0));
        assert_eq!(parse_seed("4f2a-91c3"), Some(0x4F2A91C3));
        assert_eq!(parse_seed("  "), None);
        assert_eq!(parse_seed("my run"), parse_seed("my run"));
        assert!(parse_seed("my run").unwrap() <= 0xFF_FFFF_FFFF);
        assert_eq!(seed_text(0xAB), "00000000AB");
        let (mut a, mut b) = (Rng::new(7), Rng::new(7));
        assert_eq!((0..5).map(|_| a.next_u64()).collect::<Vec<_>>(), (0..5).map(|_| b.next_u64()).collect::<Vec<_>>());
        assert_ne!(Rng::for_part(7, "wild").next_u64(), Rng::for_part(7, "trainers").next_u64());
    }
    #[test]
    fn every_supported_title_has_a_table() {
        for t in ["0004000000055D00", "0004000000055E00", "000400000011C400", "000400000011C500", "0004000000164800", "0004000000175E00", "00040000001B5000", "00040000001B5100"] {
            assert!(game_for(t).is_some(), "{}", t);
        }
        assert!(game_for("0004000000030000").is_none());
    }
}
