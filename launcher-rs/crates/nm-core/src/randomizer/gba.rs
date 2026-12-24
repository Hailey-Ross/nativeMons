//! The GBA randomizer: FireRed, LeafGreen (1.0 and 1.1) and Emerald, US/European English dumps. Every change is a
//! same-size edit of a table in place: nothing moves and no code changes. A dump is known by its code, revision and
//! CRC-32, so every offset below belongs to exactly that file.

use super::{Options, Rng, Wild};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { FRLG, E }

type Static = (&'static [usize], u16);

#[derive(Debug)]
pub struct Rom {
    pub code: &'static str,
    pub rev: u8,
    pub crc: u32,
    pub kind: Kind,
    pub stats: usize,
    pub wild: usize,
    pub movesets: usize,
    pub evolutions: usize,
    pub trainers: usize,
    pub trainer_count: usize,
    pub starters: usize,
    /// Species written in event scripts, each with every offset that names it and the species found there.
    pub statics: &'static [Static],
}

pub static ROMS: [Rom; 5] = [
    Rom { code: "BPRE", rev: 0, crc: 0xDD88_761C, kind: Kind::FRLG, stats: 0x254784, wild: 0x3C9CB8, movesets: 0x25D7B4, evolutions: 0x259754, trainers: 0x23EAC8, trainer_count: 0x2E7, starters: 0x169BB5, statics: &FR10 },
    Rom { code: "BPRE", rev: 1, crc: 0x84EE_4776, kind: Kind::FRLG, stats: 0x2547F4, wild: 0x3C9D28, movesets: 0x25D824, evolutions: 0x2597C4, trainers: 0x23EB38, trainer_count: 0x2E7, starters: 0x169C2D, statics: &FR11 },
    Rom { code: "BPGE", rev: 0, crc: 0xD69C_96CC, kind: Kind::FRLG, stats: 0x254760, wild: 0x3C9AF4, movesets: 0x25D794, evolutions: 0x259734, trainers: 0x23EAA4, trainer_count: 0x2E7, starters: 0x169B91, statics: &LG10 },
    Rom { code: "BPGE", rev: 1, crc: 0xDAFF_ECEC, kind: Kind::FRLG, stats: 0x2547D0, wild: 0x3C9B64, movesets: 0x25D804, evolutions: 0x2597A4, trainers: 0x23EB14, trainer_count: 0x2E7, starters: 0x169C09, statics: &LG11 },
    Rom { code: "BPEE", rev: 0, crc: 0x1F1C_08FB, kind: Kind::E, stats: 0x3203CC, wild: 0x552D48, movesets: 0x32937C, evolutions: 0x32531C, trainers: 0x310030, trainer_count: 0x357, starters: 0x5B1DF8, statics: &EM },
];

static FR10: [Static; 25] = [
    (&[0x16C472, 0x16C475, 0x16C4B5, 0x16C4E9], 133), (&[0x16EC0C, 0x16EC13], 106), (&[0x16EC52, 0x16EC59], 107),
    (&[0x163840, 0x163847], 101), (&[0x16389E, 0x1638A5], 101), (&[0x1637CC, 0x1637D3, 0x163827], 145),
    (&[0x1631C0, 0x1631C7, 0x16321B, 0x17009D, 0x1700A9], 144), (&[0x163B47, 0x163B4E, 0x163BA2], 146), (&[0x16250A, 0x16251E, 0x162564], 150),
    (&[0x168049, 0x168050, 0x160CA2, 0x160CA8], 143), (&[0x168156, 0x16815D], 143), (&[0x163CBC, 0x163CC2], 97),
    (&[0x1652E6, 0x1652F6, 0x165340, 0x16534B], 410), (&[0x16503C, 0x16506B, 0x1650BA, 0x1650C5], 250), (&[0x16518A, 0x165195, 0x1651DF, 0x1651EA], 249),
    (&[0x16E7E5, 0x16E7E9, 0x16E7F4, 0x16E6E6], 142), (&[0x16E75B, 0x16E75F, 0x16E76A, 0x16E66A], 138), (&[0x16E7A0, 0x16E7A4, 0x16E7AF, 0x16E6A8], 140),
    (&[0x161ADE, 0x161AE1, 0x161B20, 0x161B53], 131), (&[0x16F7C3, 0x16F7C6, 0x16F885], 129), (&[0x16CC18, 0x16CC94], 63),
    (&[0x16CC28, 0x16CC9F], 35), (&[0x16CC48, 0x16CCB5], 123), (&[0x16CC38, 0x16CCAA], 147), (&[0x16CC58, 0x16CCC0], 137),
];
static LG10: [Static; 25] = [
    (&[0x16C44E, 0x16C451, 0x16C491, 0x16C4C5], 133), (&[0x16EBE8, 0x16EBEF], 106), (&[0x16EC2E, 0x16EC35], 107),
    (&[0x16381C, 0x163823], 101), (&[0x16387A, 0x163881], 101), (&[0x1637A8, 0x1637AF, 0x163803], 145),
    (&[0x16319C, 0x1631A3, 0x1631F7, 0x170079, 0x170085], 144), (&[0x163B23, 0x163B2A, 0x163B7E], 146), (&[0x1624E6, 0x1624FA, 0x162540], 150),
    (&[0x168025, 0x16802C, 0x160C7E, 0x160C84], 143), (&[0x168132, 0x168139], 143), (&[0x163C98, 0x163C9E], 97),
    (&[0x1652C2, 0x1652D2, 0x16531C, 0x165327], 410), (&[0x165018, 0x165047, 0x165096, 0x1650A1], 250), (&[0x165166, 0x165171, 0x1651BB, 0x1651C6], 249),
    (&[0x16E7C1, 0x16E7C5, 0x16E7D0, 0x16E6C2], 142), (&[0x16E737, 0x16E73B, 0x16E746, 0x16E646], 138), (&[0x16E77C, 0x16E780, 0x16E78B, 0x16E684], 140),
    (&[0x161ABA, 0x161ABD, 0x161AFC, 0x161B2F], 131), (&[0x16F79F, 0x16F7A2, 0x16F861], 129), (&[0x16CBF4, 0x16CC70], 63),
    (&[0x16CC04, 0x16CC7B], 35), (&[0x16CC14, 0x16CCA7], 127), (&[0x16CC24, 0x16CC86], 147), (&[0x16CC34, 0x16CC9C], 137),
];
static FR11: [Static; 25] = [
    (&[0x16C4EA, 0x16C4ED, 0x16C52D, 0x16C561], 133), (&[0x16EC84, 0x16EC8B], 106), (&[0x16ECCA, 0x16ECD1], 107),
    (&[0x1638B8, 0x1638BF], 101), (&[0x163916, 0x16391D], 101), (&[0x163844, 0x16384B, 0x16389F], 145),
    (&[0x163238, 0x16323F, 0x163293, 0x170115, 0x170121], 144), (&[0x163BBF, 0x163BC6, 0x163C1A], 146), (&[0x162582, 0x162596, 0x1625DC], 150),
    (&[0x1680C1, 0x1680C8, 0x160D1A, 0x160D20], 143), (&[0x1681CE, 0x1681D5], 143), (&[0x163D34, 0x163D3A], 97),
    (&[0x16535E, 0x16536E, 0x1653B8, 0x1653C3], 410), (&[0x1650B4, 0x1650E3, 0x165132, 0x16513D], 250), (&[0x165202, 0x16520D, 0x165257, 0x165262], 249),
    (&[0x16E85D, 0x16E861, 0x16E86C, 0x16E75E], 142), (&[0x16E7D3, 0x16E7D7, 0x16E7E2, 0x16E6E2], 138), (&[0x16E818, 0x16E81C, 0x16E827, 0x16E720], 140),
    (&[0x161B56, 0x161B59, 0x161B98, 0x161BCB], 131), (&[0x16F83B, 0x16F83E, 0x16F8FD], 129), (&[0x16CC90, 0x16CD0C], 63),
    (&[0x16CCA0, 0x16CD17], 35), (&[0x16CCC0, 0x16CD2D], 123), (&[0x16CCB0, 0x16CD22], 147), (&[0x16CCD0, 0x16CD38], 137),
];
static LG11: [Static; 25] = [
    (&[0x16C4C6, 0x16C4C9, 0x16C509, 0x16C53D], 133), (&[0x16EC60, 0x16EC67], 106), (&[0x16ECA6, 0x16ECAD], 107),
    (&[0x163894, 0x16389B], 101), (&[0x1638F2, 0x1638F9], 101), (&[0x163820, 0x163827, 0x16387B], 145),
    (&[0x163214, 0x16321B, 0x16326F, 0x1700F1, 0x1700FD], 144), (&[0x163B9B, 0x163BA2, 0x163BF6], 146), (&[0x16255E, 0x162572, 0x1625B8], 150),
    (&[0x16809D, 0x1680A4, 0x160CF6, 0x160CFC], 143), (&[0x1681AA, 0x1681B1], 143), (&[0x163D10, 0x163D16], 97),
    (&[0x16533A, 0x16534A, 0x165394, 0x16539F], 410), (&[0x165090, 0x1650BF, 0x16510E, 0x165119], 250), (&[0x1651DE, 0x1651E9, 0x165233, 0x16523E], 249),
    (&[0x16E839, 0x16E83D, 0x16E848, 0x16E73A], 142), (&[0x16E7AF, 0x16E7B3, 0x16E7BE, 0x16E6BE], 138), (&[0x16E7F4, 0x16E7F8, 0x16E803, 0x16E6FC], 140),
    (&[0x161B32, 0x161B35, 0x161B74, 0x161BA7], 131), (&[0x16F817, 0x16F81A, 0x16F8D9], 129), (&[0x16CC6C, 0x16CCE8], 63),
    (&[0x16CC7C, 0x16CCF3], 35), (&[0x16CC8C, 0x16CD1F], 127), (&[0x16CC9C, 0x16CCFE], 147), (&[0x16CCAC, 0x16CD14], 137),
];
static EM: [Static; 25] = [
    (&[0x211A1C, 0x211A41, 0x211A44, 0x211AC6, 0x211AD4], 388), (&[0x211A2E, 0x211AE4, 0x211AE7, 0x211B69, 0x211B77], 390),
    (&[0x23B032, 0x23B040, 0x23B095, 0x1E5982, 0x1E5A02, 0x1E5ABE, 0x1E5B3E], 404), (&[0x23B103, 0x23B111, 0x23B166, 0x1E59C2, 0x1E5AFE], 405),
    (&[0x22DA06, 0x22DA0F, 0x22DA55], 401), (&[0x238F5C, 0x238F65, 0x238FAB], 402), (&[0x23905E, 0x239067, 0x2390AD], 403),
    (&[0x239725, 0x23972E, 0x239774, 0x2397C3, 0x2397E1, 0x1E5C60, 0x1E5C7E, 0x1E5D14, 0x1E5D32], 406),
    (&[0x272384, 0x27238D], 317), (&[0x1F56D6, 0x1F56DF], 317), (&[0x2377B2, 0x2377B9], 100), (&[0x2377FF, 0x237806], 100),
    (&[0x23784C, 0x237853], 100), (&[0x2339EE, 0x2339F5], 101), (&[0x233A3B, 0x233A42], 101), (&[0x242D1B, 0x242D29], 185),
    (&[0x242A92, 0x242BA7], 408), (&[0x242A9D, 0x242BBA], 407), (&[0x267FE7, 0x267FF7, 0x268041, 0x26804C], 410),
    (&[0x267E0D, 0x267E47, 0x267E9C, 0x267EA7], 151), (&[0x26919F, 0x2691CE, 0x26921D, 0x269228], 250), (&[0x2692E7, 0x2692F2, 0x26933C, 0x269347], 249),
    (&[0x1EA783], 360), (&[0x222868, 0x22286B, 0x2228ED, 0x2228FE], 398), (&[0x270058, 0x27005B, 0x2700E7], 385),
];
/// Emerald's Wynaut egg: it gets a first-stage Pokemon.
const EGG: u16 = 360;

/// Species by the games' own numbers: 1-251 as the National Dex, 252-276 empty, 277-411 Hoenn in the games' order.
pub const SPECIES: u16 = 411;
const STATS_SIZE: usize = 28;
const EVO_SIZE: usize = 40;
const TRAINER_SIZE: usize = 40;
const MOVES: u16 = 354;
const LEGENDS: &[u16] = &[144, 145, 146, 150, 151, 243, 244, 245, 249, 250, 251, 401, 402, 403, 404, 405, 406, 407, 408, 409, 410];
/// Mew and Deoxys don't obey unless met at an event, so the randomizer never hands them out.
const DISOBEY: &[u16] = &[151, 410];
const UNOWN: u16 = 201;
/// Shadow Tag, Wonder Guard and Arena Trap are never given out; Forecast (Castform's forms) stays with Castform.
const NOT_GIVEN: &[u8] = &[23, 25, 71];
const FORECAST: u8 = 59;
const TRAPS: &[u8] = &[23, 71];
const ABILITIES: u8 = 77;
/// Normal to Dark, without 9 (the "???" type).
const TYPES: [u8; 17] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17];

pub fn real(s: u16) -> bool { (1..=SPECIES).contains(&s) && !(252..=276).contains(&s) }
fn get16(d: &[u8], at: usize) -> u16 { d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]])) }
fn put16(d: &mut [u8], at: usize, v: u16) { d[at..at + 2].copy_from_slice(&v.to_le_bytes()); }
/// A pointer into the cartridge as an offset in the file, when it lands inside it.
fn ptr(d: &[u8], at: usize) -> Option<usize> {
    let v = u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?);
    let o = v.checked_sub(0x0800_0000)? as usize;
    (o < d.len()).then_some(o)
}

pub fn crc32(d: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
        *t = c;
    }
    !d.iter().fold(!0u32, |c, &b| table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8))
}
/// The header's complement byte (0xBD), which the GBA checks at boot.
pub fn complement(d: &[u8]) -> u8 { d[0xA0..0xBD].iter().fold(0u8, |c, &b| c.wrapping_sub(b)).wrapping_sub(0x19) }
pub fn code_of(d: &[u8]) -> Option<(String, u8)> {
    (d.len() >= 0xC0).then(|| (String::from_utf8_lossy(&d[0xAC..0xB0]).into_owned(), d[0xBC]))
}

/// The table for a GBA game code and revision, from the header alone (no CRC): for showing the Randomize row.
pub fn known(code: &str, rev: u8) -> bool { ROMS.iter().any(|r| r.code == code && r.rev == rev) }
/// The dump's table: its code and revision must be known, and its CRC-32 that of the clean dump.
pub fn identify(d: &[u8]) -> Result<&'static Rom, String> {
    let (code, rev) = code_of(d).ok_or("That isn't a GBA game.")?;
    let rom = ROMS.iter().find(|r| r.code == code && r.rev == rev).ok_or_else(|| format!("{} revision {} isn't one the randomizer knows.", code, rev))?;
    if crc32(d) != rom.crc { return Err("This dump isn't a clean copy of the game (its CRC-32 doesn't match), so its tables can't be trusted.".into()); }
    Ok(rom)
}

// ---------- where things sit ----------

pub struct TMon { pub species: usize, pub level: usize, pub moves: Option<usize> }

/// Every place the randomizer writes, read from a dump and checked as it is read.
pub struct Tables {
    /// Wild areas: each slot's species offset.
    pub wild: Vec<Vec<usize>>,
    /// Trainers' teams (shared teams once).
    pub teams: Vec<Vec<TMon>>,
    /// Evolutions: (from species, target offset).
    pub evos: Vec<(u16, usize)>,
    /// Starter offsets, in the game's pattern (see `starter_slots`).
    pub starters: Vec<usize>,
    pub statics: Vec<(Vec<usize>, u16)>,
}

/// Where each starter is written, and which of the three each spot holds. FireRed and LeafGreen name them in Oak's
/// script, each with the next choice after it.
fn starter_slots(rom: &Rom) -> Vec<(usize, usize)> {
    let s = rom.starters;
    match rom.kind {
        Kind::E => vec![(s, 0), (s + 2, 1), (s + 4, 2)],
        Kind::FRLG => vec![(s, 0), (s + 5, 1), (s + 515, 1), (s + 520, 2), (s + 461, 2), (s + 466, 0)],
    }
}
const ORIGINAL_STARTERS: [[u16; 3]; 2] = [[1, 4, 7], [277, 280, 283]];

/// `original`: statics and starters must hold the clean game's species; otherwise only real, consistent ones.
pub fn read_tables(d: &[u8], rom: &Rom, original: bool) -> Result<Tables, String> {
    let bad = |what: &str, at: usize| format!("The {} data at {:#x} doesn't read as expected.", what, at);
    // Pokemon: types and abilities in range.
    for s in (1..=SPECIES).filter(|&s| real(s)) {
        let b = rom.stats + s as usize * STATS_SIZE;
        let e = d.get(b..b + STATS_SIZE).ok_or_else(|| bad("Pokemon", b))?;
        if !TYPES.contains(&e[6]) || !TYPES.contains(&e[7]) || e[22] > ABILITIES || e[23] > ABILITIES { return Err(bad("Pokemon", b)); }
    }
    // Level-up moves: a pointer per species to (level << 9 | move) words, ended by 0xFFFF.
    for s in 0..=SPECIES as usize {
        let p = ptr(d, rom.movesets + s * 4).ok_or_else(|| bad("moves", rom.movesets + s * 4))?;
        if !(0..64).any(|k| get16(d, p + k * 2) == 0xFFFF) { return Err(bad("moves", p)); }
    }
    let mut t = Tables { wild: Vec::new(), teams: Vec::new(), evos: Vec::new(), starters: Vec::new(), statics: Vec::new() };
    for s in 1..=SPECIES {
        for k in 0..5 {
            let b = rom.evolutions + s as usize * EVO_SIZE + k * 8;
            let (method, to) = (get16(d, b), get16(d, b + 4));
            if b + 8 > d.len() || method > 15 { return Err(bad("evolution", b)); }
            if method == 0 { continue; }
            if !real(to) { return Err(bad("evolution", b)); }
            t.evos.push((s, b + 4));
        }
    }
    // Wild: 20-byte headers (map, then land, water, rock smash and fishing pointers) until map FF FF.
    let mut seen = HashSet::new();
    let mut at = rom.wild;
    loop {
        if at + 20 > d.len() || at > rom.wild + 1000 * 20 { return Err(bad("wild", at)); }
        if d[at] == 0xFF && d[at + 1] == 0xFF { break; }
        for (k, slots) in [12usize, 5, 5, 10].into_iter().enumerate() {
            if get16(d, at + 4 + k * 4) == 0 && get16(d, at + 6 + k * 4) == 0 { continue; }
            let info = ptr(d, at + 4 + k * 4).ok_or_else(|| bad("wild", at))?;
            if d.get(info).is_none_or(|&r| r == 0) { continue; }
            let p = ptr(d, info + 4).ok_or_else(|| bad("wild", info))?;
            if !seen.insert(p) { continue; }
            let mut area = Vec::new();
            for i in 0..slots {
                let b = p + i * 4;
                let (lo, hi, sp) = (*d.get(b).unwrap_or(&0), *d.get(b + 1).unwrap_or(&0), get16(d, b + 2));
                if lo == 0 || hi > 100 || lo > hi || !real(sp) { return Err(bad("wild", b)); }
                area.push(b + 2);
            }
            t.wild.push(area);
        }
        at += 20;
    }
    // Trainers: flags (1 custom moves, 2 held items), team size at 32 and its pointer at 36.
    let mut parties = HashSet::new();
    for i in 1..rom.trainer_count {
        let o = rom.trainers + i * TRAINER_SIZE;
        if o + TRAINER_SIZE > d.len() || d[o] > 3 { return Err(bad("trainer", o)); }
        let n = d[o + 32] as usize;
        if n == 0 { continue; }
        let p = ptr(d, o + 36).filter(|_| n <= 6).ok_or_else(|| bad("trainer", o))?;
        if !parties.insert(p) { continue; }
        let (wide, item) = (d[o] & 1 != 0, d[o] & 2 != 0);
        let size = if wide { 16 } else { 8 };
        let mut team = Vec::new();
        for k in 0..n {
            let b = p + k * size;
            if b + size > d.len() || !(1..=100).contains(&get16(d, b + 2)) || !real(get16(d, b + 4)) { return Err(bad("trainer", b)); }
            let moves = wide.then_some(b + if item { 8 } else { 6 });
            if let Some(m) = moves { if (0..4).any(|j| get16(d, m + j * 2) > MOVES) { return Err(bad("trainer", b)); } }
            team.push(TMon { species: b + 4, level: b + 2, moves });
        }
        t.teams.push(team);
    }
    let three = ORIGINAL_STARTERS[(rom.kind == Kind::E) as usize];
    let slots = starter_slots(rom);
    let now: Vec<u16> = slots.iter().map(|&(at, _)| get16(d, at)).collect();
    let fits = if original { slots.iter().zip(&now).all(|(&(_, which), &v)| v == three[which]) } else {
        let mut pick = [0u16; 3];
        slots.iter().zip(&now).all(|(&(_, which), &v)| { if pick[which] == 0 { pick[which] = v; } real(v) && pick[which] == v })
    };
    if !fits { return Err(bad("starter", rom.starters)); }
    t.starters = slots.iter().map(|x| x.0).collect();
    for (offs, species) in rom.statics {
        let v = get16(d, offs[0]);
        if offs.iter().any(|&o| get16(d, o) != v) || !real(v) || (original && v != *species) { return Err(bad("gift Pokemon", offs[0])); }
        t.statics.push((offs.to_vec(), *species));
    }
    Ok(t)
}

struct Info {
    bst: Vec<u16>,
    family: Vec<u16>,
    has_pre: Vec<bool>,
    evolves: Vec<Vec<u16>>,
}
fn info(d: &[u8], rom: &Rom, t: &Tables) -> Info {
    let n = SPECIES as usize + 1;
    let bst = (0..n).map(|s| if real(s as u16) { let b = rom.stats + s * STATS_SIZE; d[b..b + 6].iter().map(|&x| x as u16).sum() } else { 0 }).collect();
    let mut family: Vec<u16> = (0..n as u16).collect();
    fn root(f: &mut [u16], s: u16) -> u16 { let mut r = s; while f[r as usize] != r { r = f[r as usize]; } f[s as usize] = r; r }
    let (mut has_pre, mut evolves) = (vec![false; n], vec![Vec::new(); n]);
    for &(s, at) in &t.evos {
        let to = get16(d, at);
        has_pre[to as usize] = true;
        if !evolves[s as usize].contains(&to) { evolves[s as usize].push(to); }
        let (a, b) = (root(&mut family, s), root(&mut family, to));
        if a != b { family[a.max(b) as usize] = a.min(b); }
    }
    for s in 0..n as u16 { let r = root(&mut family, s); family[s as usize] = r; }
    Info { bst, family, has_pre, evolves }
}

struct Picker<'a> { pool: Vec<u16>, bst: &'a [u16], similar: bool }
impl Picker<'_> {
    fn pick(&self, rng: &mut Rng, old: u16, avoid: &HashSet<u16>) -> u16 {
        let b = self.bst.get(old as usize).copied().unwrap_or(0) as i32;
        let mut cands = self.pool.clone();
        if self.similar && b > 0 {
            let mut range = (b / 10).max(15);
            loop {
                let c: Vec<u16> = self.pool.iter().copied().filter(|&s| (self.bst[s as usize] as i32 - b).abs() <= range).collect();
                if c.len() >= 8 || range >= 800 { if !c.is_empty() { cands = c; } break; }
                range += 20;
            }
        }
        let fresh: Vec<u16> = cands.iter().copied().filter(|s| !avoid.contains(s)).collect();
        let from = if fresh.is_empty() { &cands } else { &fresh };
        from[rng.below(from.len())]
    }
}

/// The four moves a Pokemon knows at a level, by its level-up list.
fn moves_at(d: &[u8], rom: &Rom, species: u16, level: u16) -> [u16; 4] {
    let mut m = [0u16; 4];
    let Some(p) = ptr(d, rom.movesets + species as usize * 4) else { return m };
    let mut at = 0;
    for k in 0..64 {
        let v = get16(d, p + k * 2);
        if v == 0xFFFF || v >> 9 > level { break; }
        let mv = v & 0x1FF;
        if mv == 0 || m.contains(&mv) { continue; }
        m[at] = mv;
        at = (at + 1) % 4;
    }
    m
}

fn ability_of(d: &[u8], rom: &Rom, s: u16) -> [u8; 2] { let b = rom.stats + s as usize * STATS_SIZE; [d[b + 22], d[b + 23]] }

pub struct Made {
    pub rom: Vec<u8>,
    pub summary: Vec<String>,
}

/// Randomizes a copy of a clean dump. The original isn't changed; the copy is checked before it's returned.
pub fn randomize(original: &[u8], opts: &Options, seed: u64) -> Result<Made, String> {
    let rom = identify(original)?;
    randomize_with(original, rom, opts, seed)
}

pub fn randomize_with(original: &[u8], rom: &Rom, opts: &Options, seed: u64) -> Result<Made, String> {
    let mut d = original.to_vec();
    let t = read_tables(&d, rom, true)?;
    let info = info(&d, rom, &t);
    let frlg = rom.kind == Kind::FRLG;
    let pool = |extra: &dyn Fn(u16) -> bool| -> Vec<u16> { (1..=SPECIES).filter(|&s| real(s) && (opts.legends || !LEGENDS.contains(&s)) && extra(s)).collect() };
    let mut lines = Vec::new();
    if opts.types { lines.push(types(&mut d, rom, &info, Rng::for_part(seed, "types"))); }
    if opts.abilities { lines.push(abilities(&mut d, rom, &info, Rng::for_part(seed, "abilities"))?); }
    if opts.evolutions {
        // FireRed and LeafGreen stop evolutions past Mew until the National Pokedex, so there they stay in Kanto.
        let p = Picker { pool: pool(&|s| !DISOBEY.contains(&s) && !(frlg && (s > 151 || s == UNOWN))), bst: &info.bst, similar: opts.similar };
        let mut rng = Rng::for_part(seed, "evolutions");
        for &(s, at) in &t.evos { let old = get16(&d, at); put16(&mut d, at, p.pick(&mut rng, old, &[s].into())); }
        lines.push(format!("Evolutions: {} changed{}.", t.evos.len(), if frlg { ", each into a Kanto Pokemon (this game holds evolutions outside Kanto until the National Pokedex)" } else { "" }));
    }
    if opts.wild != Wild::Off {
        // FireRed and LeafGreen make a wild Unown's letter from its Tanoby Ruins chamber, so anywhere else stops the
        // game; trapping abilities are left out of their wild too.
        let traps = |s: u16| ability_of(&d, rom, s).iter().any(|a| TRAPS.contains(a));
        let p = Picker { pool: pool(&|s| !DISOBEY.contains(&s) && !(frlg && (s == UNOWN || traps(s)))), bst: &info.bst, similar: opts.similar };
        let mut rng = Rng::for_part(seed, "wild");
        let (mut global, mut global_used) = (HashMap::new(), HashSet::new());
        let mut n = 0;
        for area in &t.wild {
            let (mut local, mut local_used) = (HashMap::new(), HashSet::new());
            for &at in area {
                let old = get16(&d, at);
                let (map, used) = if opts.wild == Wild::Global { (&mut global, &mut global_used) } else { (&mut local, &mut local_used) };
                let new = match map.get(&old) { Some(&x) => x, None => { let x = p.pick(&mut rng, old, used); used.insert(x); map.insert(old, x); x } };
                put16(&mut d, at, new);
                n += 1;
            }
        }
        lines.push(format!("Wild Pokemon: {} slots in {} areas changed.", n, t.wild.len()));
    }
    if opts.trainers {
        let p = Picker { pool: pool(&|_| true), bst: &info.bst, similar: opts.similar };
        let mut rng = Rng::for_part(seed, "trainers");
        let (mut n, mut moved) = (0, 0);
        for team in &t.teams {
            let mut used = HashSet::new();
            for m in team {
                let new = p.pick(&mut rng, get16(&d, m.species), &used);
                used.insert(new);
                put16(&mut d, m.species, new);
                if let Some(at) = m.moves {
                    let mv = moves_at(&d, rom, new, get16(&d, m.level));
                    if mv[0] != 0 { for (k, v) in mv.iter().enumerate() { put16(&mut d, at + k * 2, *v); } moved += 1; }
                }
                n += 1;
            }
        }
        lines.push(format!("Trainers: {} Pokemon on {} teams changed, {} with their own moves given new ones for their level.", n, t.teams.len(), moved));
    }
    if opts.starters {
        // A first stage that evolves twice; in FireRed and LeafGreen a whole Kanto line, so it can evolve.
        let kanto = |s: u16| !frlg || s <= 151;
        let three: Vec<u16> = (1..=SPECIES).filter(|&s| real(s) && !info.has_pre[s as usize] && !LEGENDS.contains(&s) && !(frlg && s == UNOWN) && kanto(s)
            && info.evolves[s as usize].iter().any(|&m| kanto(m) && info.evolves[m as usize].iter().any(|&l| kanto(l)))).collect();
        let p = Picker { pool: three, bst: &info.bst, similar: false };
        let mut rng = Rng::for_part(seed, "starters");
        let mut chosen = [0u16; 3];
        let mut taken = HashSet::new();
        for (k, c) in chosen.iter_mut().enumerate() { *c = p.pick(&mut rng, ORIGINAL_STARTERS[(rom.kind == Kind::E) as usize][k], &taken); taken.insert(*c); }
        for (at, which) in starter_slots(rom) { put16(&mut d, at, chosen[which]); }
        lines.push(format!("Starters: 3 changed{}.", if frlg { " (Professor Oak still names the usual three)" } else { "" }));
    }
    if opts.statics {
        let p = Picker { pool: pool(&|s| !DISOBEY.contains(&s) && !(frlg && s == UNOWN)), bst: &info.bst, similar: opts.similar };
        let firsts = Picker { pool: pool(&|s| !DISOBEY.contains(&s) && !info.has_pre[s as usize] && !(frlg && s == UNOWN)), bst: &info.bst, similar: false };
        let mut rng = Rng::for_part(seed, "statics");
        for (offs, was) in &t.statics {
            let new = if *was == EGG { firsts.pick(&mut rng, *was, &HashSet::new()) } else { p.pick(&mut rng, *was, &HashSet::new()) };
            for &o in offs { put16(&mut d, o, new); }
        }
        lines.push(format!("Gift and static Pokemon: {} changed.", t.statics.len()));
    }
    d[0xBD] = complement(&d);
    let check = verify_with(original, &d, rom)?;
    lines.push(check);
    Ok(Made { rom: d, summary: lines })
}

/// One pair of types per evolution family; a Pokemon with one type keeps one.
fn types(d: &mut [u8], rom: &Rom, info: &Info, mut rng: Rng) -> String {
    let mut chosen: HashMap<u16, (u8, u8)> = HashMap::new();
    let mut n = 0;
    for s in (1..=SPECIES).filter(|&s| real(s)) {
        let (a, b) = *chosen.entry(info.family[s as usize]).or_insert_with(|| {
            let a = rng.below(TYPES.len());
            (TYPES[a], TYPES[(a + 1 + rng.below(TYPES.len() - 1)) % TYPES.len()])
        });
        let e = rom.stats + s as usize * STATS_SIZE;
        let mono = d[e + 6] == d[e + 7];
        d[e + 6] = a;
        d[e + 7] = if mono { a } else { b };
        n += 1;
    }
    format!("Types: {} Pokemon changed, kept the same through each evolution family.", n)
}

fn abilities(d: &mut [u8], rom: &Rom, info: &Info, mut rng: Rng) -> Result<String, String> {
    let mut pool: Vec<u8> = (1..=SPECIES).filter(|&s| real(s)).flat_map(|s| ability_of(d, rom, s)).filter(|a| *a != 0 && *a != FORECAST && !NOT_GIVEN.contains(a)).collect();
    pool.sort_unstable();
    pool.dedup();
    if pool.len() < 2 { return Err("The game's abilities couldn't be read.".into()); }
    let mut chosen: HashMap<u16, [u8; 2]> = HashMap::new();
    let mut n = 0;
    for s in (1..=SPECIES).filter(|&s| real(s)) {
        let e = ability_of(d, rom, s);
        if e[0] == 0 || e.contains(&FORECAST) { continue; }
        let new = *chosen.entry(info.family[s as usize]).or_insert_with(|| {
            let a = pool[rng.below(pool.len())];
            loop { let b = pool[rng.below(pool.len())]; if b != a { break [a, b]; } }
        });
        let at = rom.stats + s as usize * STATS_SIZE + 22;
        d[at] = new[0];
        d[at + 1] = if e[1] == 0 { 0 } else if e[1] == e[0] { new[0] } else { new[1] };
        n += 1;
    }
    Ok(format!("Abilities: {} Pokemon changed, kept the same through each evolution family.", n))
}

/// The randomized dump against its original: the same size and header, a valid complement, every table still
/// reading, and no byte changed outside the places the randomizer writes. One line with what changed.
pub fn verify(original: &[u8], new: &[u8]) -> Result<String, String> { verify_with(original, new, identify(original)?) }

pub fn verify_with(original: &[u8], new: &[u8], rom: &Rom) -> Result<String, String> {
    let bad = |why: String| Err(format!("The randomized game failed its check: {}", why));
    if original.len() != new.len() { return bad("its size changed".into()); }
    if code_of(new) != code_of(original) { return bad("its header changed".into()); }
    if new[0xBD] != complement(new) { return bad("its header check byte is wrong".into()); }
    let was = read_tables(original, rom, true)?;
    let now = match read_tables(new, rom, false) { Ok(t) => t, Err(e) => return bad(e) };
    if now.wild.len() != was.wild.len() || now.teams.len() != was.teams.len() || now.evos.len() != was.evos.len() { return bad("its tables don't read the same".into()); }
    let mut open: HashSet<usize> = HashSet::from([0xBD]);
    let two = |o: &mut HashSet<usize>, at: usize| { o.insert(at); o.insert(at + 1); };
    for s in 1..=SPECIES as usize { for k in [6, 7, 22, 23] { open.insert(rom.stats + s * STATS_SIZE + k); } }
    for &(_, at) in &was.evos { two(&mut open, at); }
    for &at in was.wild.iter().flatten() { two(&mut open, at); }
    for m in was.teams.iter().flatten() { two(&mut open, m.species); if let Some(at) = m.moves { for k in 0..8 { open.insert(at + k); } } }
    for &at in &was.starters { two(&mut open, at); }
    for &at in was.statics.iter().flat_map(|x| &x.0) { two(&mut open, at); }
    let changed: Vec<usize> = (0..new.len()).filter(|&i| original[i] != new[i]).collect();
    if let Some(&i) = changed.iter().find(|i| !open.contains(i)) { return bad(format!("byte {:#x} changed outside the randomized tables", i)); }
    // Pokemon the game can't take as they're met (Mew and Deoxys, and in Kanto Unown) only where they already were.
    let mut met = was.wild.iter().flatten().chain(was.starters.iter()).chain(was.statics.iter().map(|x| &x.0[0]));
    let no = |s: u16| DISOBEY.contains(&s) || (rom.kind == Kind::FRLG && s == UNOWN);
    if let Some(&at) = met.find(|&&at| no(get16(new, at)) && get16(new, at) != get16(original, at)) { return bad(format!("species {} at {:#x}, where it can't be met", get16(new, at), at)); }
    Ok(format!("Checked: {} bytes changed, all inside the randomized tables; header check byte valid.", changed.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::Options;

    // A made-up cartridge with every table at small offsets: 1 -> 2 -> 3 and 4 -> 5 evolve, 151 is Mew.
    const STATS: usize = 0x1000;
    const MOVESETS: usize = STATS + 412 * STATS_SIZE;
    const EVOS: usize = MOVESETS + 412 * 4;
    const LEARN: usize = EVOS + 412 * EVO_SIZE;
    const WILD: usize = LEARN + 412 * 8;
    const TRAINERS: usize = WILD + 0x400;
    const PARTIES: usize = TRAINERS + 4 * TRAINER_SIZE;
    const SCRIPT: usize = PARTIES + 0x100;
    static STATICS: [Static; 2] = [(&[SCRIPT + 0x600, SCRIPT + 0x605], 143), (&[SCRIPT + 0x610], 360)];
    static TEST: Rom = Rom { code: "BPRE", rev: 9, crc: 0, kind: Kind::FRLG, stats: STATS, wild: WILD, movesets: MOVESETS, evolutions: EVOS, trainers: TRAINERS, trainer_count: 4, starters: SCRIPT, statics: &STATICS };
    static TEST_E: Rom = Rom { code: "BPEE", rev: 9, crc: 0, kind: Kind::E, stats: STATS, wild: WILD, movesets: MOVESETS, evolutions: EVOS, trainers: TRAINERS, trainer_count: 4, starters: SCRIPT, statics: &STATICS };

    fn p32(d: &mut [u8], at: usize, to: usize) { d[at..at + 4].copy_from_slice(&(0x0800_0000u32 + to as u32).to_le_bytes()); }
    fn cart(kind: Kind) -> Vec<u8> {
        let mut d = vec![0u8; SCRIPT + 0x800];
        d[0xAC..0xB0].copy_from_slice(if kind == Kind::E { b"BPEE" } else { b"BPRE" });
        d[0xBC] = 9;
        for s in 1..=411usize {
            let b = STATS + s * STATS_SIZE;
            d[b..b + 6].copy_from_slice(&[(20 + s % 200) as u8; 6]);
            d[b + 6] = TYPES[s % 17];
            d[b + 7] = if s % 2 == 0 { d[b + 6] } else { TYPES[(s + 3) % 17] };
            let no_forecast = |a: usize| if a == FORECAST as usize { 60 } else { a as u8 };
            d[b + 22] = no_forecast(s % 70 + 1);
            d[b + 23] = if s % 3 == 0 { 0 } else { no_forecast(s % 60 + 2) };
        }
        d[STATS + 351 * STATS_SIZE + 22] = FORECAST;
        d[STATS + 351 * STATS_SIZE + 23] = 0;
        // Each species learns move s+10 at 1, s+11 at 5, s+12 at 20.
        for s in 0..=411usize {
            let l = LEARN + s * 8;
            p32(&mut d, MOVESETS + s * 4, l);
            for (k, (m, lv)) in [(s % 300 + 10, 1usize), (s % 300 + 11, 5), (s % 300 + 12, 20)].into_iter().enumerate() { put16(&mut d, l + k * 2, (lv << 9 | m) as u16); }
            put16(&mut d, l + 6, 0xFFFF);
        }
        for (from, to) in [(1usize, 2u16), (2, 3), (4, 5)] { let b = EVOS + from * EVO_SIZE; put16(&mut d, b, 4); put16(&mut d, b + 2, 16); put16(&mut d, b + 4, to); }
        // Two maps: one with land (shared by the second map) and fishing, then the end.
        let (land_info, fish_info, land, fish) = (WILD + 0x100, WILD + 0x110, WILD + 0x200, WILD + 0x300);
        p32(&mut d, WILD + 4, land_info);
        p32(&mut d, WILD + 16, fish_info);
        p32(&mut d, WILD + 20 + 4, land_info);
        d[WILD + 40] = 0xFF;
        d[WILD + 41] = 0xFF;
        d[land_info] = 20;
        p32(&mut d, land_info + 4, land);
        d[fish_info] = 10;
        p32(&mut d, fish_info + 4, fish);
        for (i, sp) in [16u16, 16, 19, 19, 10, 10, 13, 13, 16, 19, 10, 13].iter().enumerate() { d[land + i * 4] = 3; d[land + i * 4 + 1] = 5; put16(&mut d, land + i * 4 + 2, *sp); }
        for i in 0..10 { d[fish + i * 4] = 5; d[fish + i * 4 + 1] = 10; put16(&mut d, fish + i * 4 + 2, if i < 5 { 129 } else { 118 }); }
        // Trainer 1: plain team of two; trainer 2: custom moves and items; trainer 3: shares trainer 1's team.
        let t = |i: usize| TRAINERS + i * TRAINER_SIZE;
        d[t(1) + 32] = 2;
        p32(&mut d, t(1) + 36, PARTIES);
        for (k, sp) in [74u16, 95].iter().enumerate() { put16(&mut d, PARTIES + k * 8 + 2, 12); put16(&mut d, PARTIES + k * 8 + 4, *sp); }
        d[t(2)] = 3;
        d[t(2) + 32] = 1;
        p32(&mut d, t(2) + 36, PARTIES + 0x40);
        put16(&mut d, PARTIES + 0x40 + 2, 30);
        put16(&mut d, PARTIES + 0x40 + 4, 6);
        put16(&mut d, PARTIES + 0x40 + 6, 0x99);
        for k in 0..4 { put16(&mut d, PARTIES + 0x40 + 8 + k * 2, 33); }
        d[t(3) + 32] = 2;
        p32(&mut d, t(3) + 36, PARTIES);
        let rom = if kind == Kind::E { &TEST_E } else { &TEST };
        let three = ORIGINAL_STARTERS[(kind == Kind::E) as usize];
        for (at, which) in starter_slots(rom) { put16(&mut d, at, three[which]); }
        for (offs, s) in &STATICS { for &o in *offs { put16(&mut d, o, *s); } }
        d[0xBD] = complement(&d);
        d
    }
    fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: true, types: true, abilities: true, evolutions: true, similar: true, legends: false } }

    #[test]
    fn crc_and_complement() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        let d = cart(Kind::FRLG);
        assert_eq!(d[0xBD], complement(&d));
        assert!(identify(&d).is_err(), "revision 9 isn't known");
        assert!(known("BPRE", 1) && known("BPEE", 0) && !known("AXVE", 0));
        assert_eq!(code_of(&d[..0xC0]), Some(("BPRE".to_string(), 9)), "a header read alone is enough");
    }

    #[test]
    fn tables_read_and_refuse_bad_data() {
        let d = cart(Kind::FRLG);
        let t = read_tables(&d, &TEST, true).unwrap();
        assert_eq!(t.wild.len(), 2, "the shared land table counts once");
        assert_eq!(t.wild[0].len(), 12);
        assert_eq!(t.teams.len(), 2, "the shared team counts once");
        assert_eq!(t.teams[1][0].moves, Some(PARTIES + 0x40 + 8));
        assert_eq!(t.evos.len(), 3);
        assert_eq!(t.starters.len(), 6);
        let mut x = d.clone();
        put16(&mut x, WILD + 0x200 + 2, 260);
        assert!(read_tables(&x, &TEST, true).is_err(), "an empty species slot in the wild");
        let mut x = d.clone();
        put16(&mut x, SCRIPT + 5, 7);
        assert!(read_tables(&x, &TEST, true).is_err(), "a starter that isn't the clean game's");
        let mut x = d.clone();
        x[STATS + 5 * STATS_SIZE + 6] = 9;
        assert!(read_tables(&x, &TEST, true).is_err(), "the ??? type");
    }

    #[test]
    fn same_seed_same_rom_and_it_checks() {
        for (kind, rom) in [(Kind::FRLG, &TEST), (Kind::E, &TEST_E)] {
            let d = cart(kind);
            let a = randomize_with(&d, rom, &all_on(), 42).unwrap();
            let b = randomize_with(&d, rom, &all_on(), 42).unwrap();
            assert_eq!(a.rom, b.rom);
            assert_eq!(a.summary, b.summary);
            assert_ne!(a.rom, randomize_with(&d, rom, &all_on(), 43).unwrap().rom);
            assert_eq!(a.rom.len(), d.len());
            assert_eq!(a.rom[0xBD], complement(&a.rom));
            verify_with(&d, &a.rom, rom).unwrap();
        }
    }

    #[test]
    fn wild_keeps_levels_and_maps_per_area() {
        let d = cart(Kind::FRLG);
        let o = Options { wild: Wild::PerArea, trainers: false, starters: false, statics: false, types: false, abilities: false, evolutions: false, similar: false, legends: false };
        let m = randomize_with(&d, &TEST, &o, 7).unwrap().rom;
        let t = read_tables(&m, &TEST, false).unwrap();
        let sp = |at: usize| get16(&m, at);
        // Land: 16 sat in slots 0, 1 and 8, so all three get one replacement; 16 and 19 get different ones.
        assert_eq!(sp(t.wild[0][0]), sp(t.wild[0][1]));
        assert_eq!(sp(t.wild[0][0]), sp(t.wild[0][8]));
        assert_ne!(sp(t.wild[0][0]), sp(t.wild[0][2]));
        for &at in t.wild.iter().flatten() { let s = sp(at); assert!(real(s) && !LEGENDS.contains(&s) && s != UNOWN, "{}", s); }
        assert_eq!((m[WILD + 0x200], m[WILD + 0x201]), (3, 5), "levels stay");
        let global = randomize_with(&d, &TEST, &Options { wild: Wild::Global, ..o }, 7).unwrap().rom;
        let g = read_tables(&global, &TEST, false).unwrap();
        // 129 and 118 only fish; 10 and 13 only land: one swap each everywhere, never two species to one.
        let land: HashSet<u16> = g.wild[0].iter().map(|&a| get16(&global, a)).collect();
        assert_eq!(land.len(), 4);
    }

    #[test]
    fn trainers_get_moves_for_their_level() {
        let d = cart(Kind::E);
        let o = Options { wild: Wild::Off, starters: false, statics: false, types: false, abilities: false, evolutions: false, ..all_on() };
        let m = randomize_with(&d, &TEST_E, &o, 9).unwrap().rom;
        let b = PARTIES + 0x40;
        let new = get16(&m, b + 4);
        assert!(real(new));
        assert_eq!(get16(&m, b + 2), 30, "level stays");
        assert_eq!(get16(&m, b + 6), 0x99, "held item stays");
        let s = new as usize % 300;
        assert_eq!([get16(&m, b + 8), get16(&m, b + 10), get16(&m, b + 12), get16(&m, b + 14)], [(s + 10) as u16, (s + 11) as u16, (s + 12) as u16, 0]);
        assert_ne!(get16(&m, PARTIES + 4), get16(&m, PARTIES + 12), "two different Pokemon in one team");
    }

    #[test]
    fn starters_statics_and_evolutions() {
        let d = cart(Kind::FRLG);
        let o = Options { wild: Wild::Off, trainers: false, types: false, abilities: false, ..all_on() };
        let m = randomize_with(&d, &TEST, &o, 3).unwrap().rom;
        // Only 1 starts a three-stage line here: every starter becomes it, in all six places.
        for (at, _) in starter_slots(&TEST) { assert_eq!(get16(&m, at), 1); }
        let snorlax = get16(&m, SCRIPT + 0x600);
        assert_eq!(snorlax, get16(&m, SCRIPT + 0x605), "every offset of one gift alike");
        assert!(!DISOBEY.contains(&snorlax) && !LEGENDS.contains(&snorlax));
        let egg = get16(&m, SCRIPT + 0x610);
        assert!(egg != 2 && egg != 3 && egg != 5, "an egg is a first stage");
        // FireRed's evolutions stay in Kanto, and never into themselves.
        for from in [1usize, 2, 4] { let t = get16(&m, EVOS + from * EVO_SIZE + 4); assert!(t <= 151 && t as usize != from && !DISOBEY.contains(&t), "{} -> {}", from, t); }
    }

    #[test]
    fn types_and_abilities_follow_families() {
        let d = cart(Kind::E);
        let o = Options { wild: Wild::Off, trainers: false, starters: false, statics: false, evolutions: false, ..all_on() };
        let m = randomize_with(&d, &TEST_E, &o, 11).unwrap().rom;
        let e = |s: usize| m[STATS + s * STATS_SIZE..STATS + (s + 1) * STATS_SIZE].to_vec();
        assert_eq!(e(1)[6], e(2)[6]);
        assert_eq!(e(2)[6], e(2)[7], "2 had one type");
        assert_eq!((e(1)[6], e(1)[7]), (e(3)[6], e(3)[7]));
        assert_eq!(e(1)[22], e(3)[22]);
        assert_eq!(e(3)[23], 0, "no second ability stays none");
        assert_eq!(e(351)[22], FORECAST, "Castform keeps Forecast");
        for s in (1..=411).filter(|&s| real(s as u16) && s != 351) { let x = e(s); assert!(TYPES.contains(&x[6]) && TYPES.contains(&x[7])); for a in &x[22..24] { assert!(!NOT_GIVEN.contains(a) && *a != FORECAST); } }
    }

    #[test]
    fn check_refuses_changes_outside_tables() {
        let d = cart(Kind::FRLG);
        let m = randomize_with(&d, &TEST, &all_on(), 5).unwrap().rom;
        let mut x = m.clone();
        x[WILD + 0x200] = 4;
        assert!(verify_with(&d, &x, &TEST).is_err(), "a wild level");
        let mut x = m.clone();
        x[0xBD] ^= 1;
        assert!(verify_with(&d, &x, &TEST).is_err(), "the complement");
        let mut x = m.clone();
        put16(&mut x, WILD + 0x200 + 2, 151);
        assert!(verify_with(&d, &x, &TEST).is_err(), "Mew in the wild");
        let mut x = m.clone();
        put16(&mut x, SCRIPT + 0x605, 1);
        assert!(verify_with(&d, &x, &TEST).is_err(), "a gift's offsets disagree");
        x.truncate(100);
        assert!(verify_with(&d, &x, &TEST).is_err());
    }
}
