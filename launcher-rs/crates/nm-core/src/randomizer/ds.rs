//! The DS randomizer (Platinum, HeartGold, SoulSilver, Black, White, Black 2, White 2): the 3DS one's choices, made
//! in the game's data archives only, never its code (Fulldex's function tables are per game). Layouts as UPR-ZX and
//! the pret projects document them.

use super::data::{Picker, FORM_ABILITIES, LEGENDS, NOT_GIVEN};
use super::narc::Narc;
use super::nds::{self, Rom};
use super::{Options, Rng, Wild};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Seek};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind { Pt, Hgss, Bw, B2w2 }

#[derive(Debug)]
pub struct Game {
    pub code: &'static str,
    pub kind: Kind,
    pub personal: &'static str,
    pub levelup: &'static str,
    pub evolution: &'static str,
    pub trdata: &'static str,
    pub trpoke: &'static str,
    pub wild: &'static str,
}

const fn hgss(code: &'static str, wild: &'static str) -> Game { Game { code, kind: Kind::Hgss, personal: "a/0/0/2", levelup: "a/0/3/3", evolution: "a/0/3/4", trdata: "a/0/5/5", trpoke: "a/0/5/6", wild } }
const fn bw(code: &'static str) -> Game { Game { code, kind: Kind::Bw, personal: "a/0/1/6", levelup: "a/0/1/8", evolution: "a/0/1/9", trdata: "a/0/9/2", trpoke: "a/0/9/3", wild: "a/1/2/6" } }
const fn b2w2(code: &'static str) -> Game { Game { code, kind: Kind::B2w2, personal: "a/0/1/6", levelup: "a/0/1/8", evolution: "a/0/1/9", trdata: "a/0/9/1", trpoke: "a/0/9/2", wild: "a/1/2/7" } }

/// The games Fulldex plays, by the code in their header (US and European dumps).
pub static GAMES: [Game; 7] = [
    Game { code: "CPUE", kind: Kind::Pt, personal: "poketool/personal/pl_personal.narc", levelup: "poketool/personal/wotbl.narc", evolution: "poketool/personal/evo.narc",
        trdata: "poketool/trainer/trdata.narc", trpoke: "poketool/trainer/trpoke.narc", wild: "fielddata/encountdata/pl_enc_data.narc" },
    hgss("IPKE", "a/0/3/7"), hgss("IPGE", "a/1/3/6"),
    bw("IRBO"), bw("IRAO"), b2w2("IREO"), b2w2("IRDO"),
];
pub fn game_for(code: &str) -> Option<&'static Game> { GAMES.iter().find(|g| g.code.eq_ignore_ascii_case(code)) }

/// Gen 4 keeps 9 for its "???" type.
const TYPES4: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17];
const TYPES5: &[u8] = &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
/// Platinum's and HeartGold's form entries 496-507: Deoxys x3, Wormadam x2, Giratina, Shaymin, Rotom x5.
const FORMS4: [u16; 12] = [386, 386, 386, 413, 413, 487, 492, 479, 479, 479, 479, 479];
/// Nincada's second evolution makes Shedinja in the game's code; its line stays as it is.
const NINCADA: u16 = 290;

impl Game {
    pub fn gen5(&self) -> bool { matches!(self.kind, Kind::Bw | Kind::B2w2) }
    pub fn max(&self) -> u16 { if self.gen5() { 649 } else { 493 } }
    fn max_move(&self) -> u16 { if self.gen5() { 559 } else { 467 } }
    fn personal_size(&self) -> usize { match self.kind { Kind::Pt | Kind::Hgss => 0x2C, Kind::Bw => 0x3C, Kind::B2w2 => 0x4C } }
    fn abilities(&self) -> &'static [usize] { if self.gen5() { &[0x18, 0x19, 0x1A] } else { &[0x16, 0x17] } }
    fn types(&self) -> &'static [u8] { if self.gen5() { TYPES5 } else { TYPES4 } }
    pub fn paths(&self) -> [&'static str; 6] { [self.personal, self.levelup, self.evolution, self.trdata, self.trpoke, self.wild] }
}

fn get16(d: &[u8], at: usize) -> u16 { d.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]])) }
fn get32(d: &[u8], at: usize) -> u32 { d.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) }
fn put16(d: &mut [u8], at: usize, v: u16) { d[at..at + 2].copy_from_slice(&v.to_le_bytes()); }

#[derive(Clone)]
pub struct Set {
    pub game: &'static Game,
    pub personal: Narc,
    pub levelup: Narc,
    pub evolution: Narc,
    pub trdata: Narc,
    pub trpoke: Narc,
    pub wild: Narc,
}

impl Set {
    pub fn load<R: Read + Seek>(rom: &Rom, r: &mut R, game: &'static Game) -> Result<Set, String> {
        let mut load = |p: &str| -> Result<Narc, String> { Narc::parse(rom.read(r, p)?).map_err(|e| format!("{} ({})", e, p)) };
        Ok(Set { game, personal: load(game.personal)?, levelup: load(game.levelup)?, evolution: load(game.evolution)?, trdata: load(game.trdata)?, trpoke: load(game.trpoke)?, wild: load(game.wild)? })
    }
    /// The archives the randomizer can change: (path, archive).
    fn changeable(&self) -> [(&'static str, &Narc); 4] {
        let g = self.game;
        [(g.personal, &self.personal), (g.evolution, &self.evolution), (g.trpoke, &self.trpoke), (g.wild, &self.wild)]
    }
}

// ---------- where things sit ----------

/// A changeable value: its place in the archive's bytes, its width, and what it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Field { Species { mask: u32 }, Form, Type, Ability, Move }

fn personal_fields(game: &Game, p: &Narc) -> Vec<(usize, usize, Field)> {
    let mut v = Vec::new();
    for i in 1..p.len() {
        let Some((a, _)) = p.span(i).filter(|s| s.1 - s.0 == game.personal_size()) else { continue };
        v.push((a + 6, 1, Field::Type));
        v.push((a + 7, 1, Field::Type));
        for &o in game.abilities() { v.push((a + o, 1, Field::Ability)); }
    }
    v
}

/// Evolution targets: 7 entries of (method, parameter, species) per Pokemon.
fn evo_fields(game: &Game, evo: &Narc) -> Vec<(usize, usize, Field)> {
    let mut v = Vec::new();
    for i in 1..=(game.max() as usize).min(evo.len().saturating_sub(1)) {
        if i as u16 == NINCADA { continue; }
        let Some((a, _)) = evo.span(i).filter(|s| s.1 - s.0 >= 42) else { continue };
        for k in 0..7 {
            let (method, to) = (get16(&evo.data, a + k * 6), get16(&evo.data, a + k * 6 + 4));
            if method != 0 && (1..=game.max()).contains(&to) { v.push((a + k * 6 + 4, 2, Field::Species { mask: 0xFFFF })); }
        }
    }
    v
}

struct Mon { species: usize, form: Option<usize>, level: usize, moves: Option<usize> }

/// Trainers' Pokemon by trainer: (teams, trainers whose data didn't read as expected).
fn trainer_mons(game: &Game, trd: &Narc, trp: &Narc) -> (Vec<Vec<Mon>>, usize) {
    let (mut teams, mut skipped) = (Vec::new(), 0);
    for i in 1..trd.len().min(trp.len()) {
        let (Some(tr), Some((a, b))) = (trd.file(i), trp.span(i)) else { continue };
        let (Some(&flags), Some(&num)) = (tr.first(), tr.get(3)) else { skipped += 1; continue };
        let (item, moves) = (flags & 2 != 0, flags & 1 != 0);
        let head = if game.gen5() { 8 } else { 6 };
        let size = head + if item { 2 } else { 0 } + if moves { 8 } else { 0 } + if game.gen5() { 0 } else { 2 };
        // A team's data is padded to 4 bytes.
        if (b - a).next_multiple_of(4) != (num as usize * size).next_multiple_of(4) || b - a < num as usize * size { skipped += 1; continue; }
        let team: Vec<Mon> = (0..num as usize).map(|k| {
            let m = a + k * size;
            Mon { species: m + 4, form: game.gen5().then_some(m + 6), level: m + 2, moves: moves.then_some(m + head + if item { 2 } else { 0 }) }
        }).collect();
        if !team.is_empty() { teams.push(team); }
    }
    (teams, skipped)
}
fn trainer_fields(game: &Game, trd: &Narc, trp: &Narc) -> Vec<(usize, usize, Field)> {
    let mask = if game.gen5() { 0xFFFF } else { 0x3FF };
    let mut v = Vec::new();
    for m in trainer_mons(game, trd, trp).0.into_iter().flatten() {
        v.push((m.species, 2, Field::Species { mask }));
        if let Some(f) = m.form { v.push((f, 2, Field::Form)); }
        if let Some(at) = m.moves { for k in 0..4 { v.push((at + k * 2, 2, Field::Move)); } }
    }
    v
}

/// One encounter file's species slots: (offset in the file, width), or None when it isn't the expected size.
fn wild_slots(game: &Game, len: usize) -> Option<Vec<(usize, usize)>> {
    let mut v = Vec::new();
    match game.kind {
        Kind::Pt => {
            if len != 424 { return None; }
            // Grass (level, species) x12; swarm, day, night, radar; the GBA slots; four water tables (the second is unused).
            v.extend((0..12).map(|k| (8 + 8 * k, 4)));
            v.extend((100..=136).step_by(4).map(|o| (o, 4)));
            v.extend((164..=200).step_by(4).map(|o| (o, 4)));
            for i in [0, 2, 3, 4] { v.extend((0..5).map(|k| (204 + 44 * i + 8 + 8 * k, 4))); }
        }
        Kind::Hgss => {
            if len != 196 { return None; }
            // Morning, day and night grass; the radio; surf, rock smash and the three rods (levels, species); swarms.
            v.extend((20..=90).step_by(2).map(|o| (o, 2)));
            v.extend((92..=98).step_by(2).map(|o| (o, 2)));
            for (at, n) in [(100, 5), (120, 2), (128, 5), (148, 5), (168, 5)] { v.extend((0..n).map(|k| (at + 4 * k + 2, 2))); }
            v.extend([188, 190, 192, 194].map(|o| (o, 2)));
        }
        Kind::Bw | Kind::B2w2 => {
            // One or four seasons of 232 bytes: seven rates, then 56 slots of (species and form, min, max).
            if len == 0 || !len.is_multiple_of(232) { return None; }
            for s in 0..len / 232 { v.extend((0..56).map(|j| (232 * s + 8 + 4 * j, 2))); }
        }
    }
    Some(v)
}
fn wild_mask(game: &Game) -> u32 { if game.gen5() { 0x7FF } else { 0xFFFF_FFFF } }
/// The slots of each area (one encounter file), as places in the archive's bytes, and areas skipped.
fn wild_areas(game: &Game, w: &Narc) -> (Vec<Vec<(usize, usize)>>, usize) {
    let (mut areas, mut skipped) = (Vec::new(), 0);
    for i in 0..w.len() {
        let (a, b) = w.span(i).unwrap();
        match wild_slots(game, b - a) { Some(s) => areas.push(s.into_iter().map(|(o, n)| (a + o, n)).collect()), None => skipped += 1 }
    }
    (areas, skipped)
}
fn read_val(d: &[u8], at: usize, n: usize) -> u32 { if n == 4 { get32(d, at) } else { get16(d, at) as u32 } }
fn write_val(d: &mut [u8], at: usize, n: usize, v: u32) { if n == 4 { d[at..at + 4].copy_from_slice(&v.to_le_bytes()); } else { put16(d, at, v as u16); } }

/// (move, level) in a Pokemon's level-up list.
fn learnset(game: &Game, f: &[u8]) -> Vec<(u16, u16)> {
    let mut v = Vec::new();
    if game.gen5() {
        for c in f.as_chunks::<4>().0 { let (m, l) = (get16(c, 0), get16(c, 2)); if m == 0xFFFF { break; } v.push((m, l)); }
    } else {
        for c in f.as_chunks::<2>().0 { let x = get16(c, 0); if x == 0xFFFF { break; } v.push((x & 0x1FF, x >> 9)); }
    }
    v
}
/// The four moves a Pokemon knows at a level: the last four it learned by then.
fn moves_at(game: &Game, levelup: &Narc, species: u16, level: u16) -> [u16; 4] {
    let mut m = [0u16; 4];
    let Some(f) = levelup.file(species as usize) else { return m };
    let mut at = 0;
    for (mv, lv) in learnset(game, f) {
        if lv > level { break; }
        if mv == 0 || m.contains(&mv) { continue; }
        m[at] = mv;
        at = (at + 1) % 4;
    }
    m
}

struct Info {
    bst: Vec<u16>,
    family: Vec<u16>,
    /// The species each personal entry (forms included) belongs to; 0 for none.
    owner: Vec<u16>,
}

fn read_info(set: &Set) -> Result<Info, String> {
    let g = set.game;
    let (max, size) = (g.max() as usize, g.personal_size());
    let p = &set.personal;
    if p.len() <= max || p.file(max).is_none_or(|e| e.len() != size) { return Err(format!("The Pokemon data has {} entries, not this game's {}.", p.len(), max + 1)); }
    let bst = (0..=max).map(|s| p.file(s).filter(|e| e.len() == size).map_or(0, |e| e[..6].iter().map(|&b| b as u16).sum())).collect();
    let mut family: Vec<u16> = (0..=max as u16).collect();
    fn root(f: &mut [u16], s: u16) -> u16 { let mut r = s; while f[r as usize] != r { r = f[r as usize]; } f[s as usize] = r; r }
    for s in 1..=max {
        let Some(e) = set.evolution.file(s).filter(|e| e.len() >= 42) else { continue };
        for k in 0..7 {
            let (method, to) = (get16(e, k * 6), get16(e, k * 6 + 4));
            if method == 0 || to == 0 || to as usize > max { continue; }
            let (a, b) = (root(&mut family, s as u16), root(&mut family, to));
            if a != b { family[a.max(b) as usize] = a.min(b); }
        }
    }
    for s in 0..=max as u16 { let r = root(&mut family, s); family[s as usize] = r; }
    let mut owner: Vec<u16> = (0..p.len()).map(|i| if i <= max { i as u16 } else { 0 }).collect();
    if g.gen5() {
        // A species' other forms: count at 0x20, the first one's entry at 0x1C.
        for s in 1..=max {
            let Some(e) = p.file(s).filter(|e| e.len() == size) else { continue };
            let (forms, first) = (e[0x20] as usize, get16(e, 0x1C) as usize);
            if forms > 1 && first > max { for j in 0..forms - 1 { if let Some(o) = owner.get_mut(first + j) { *o = s as u16; } } }
        }
    } else if p.len() == 508 {
        for (j, &s) in FORMS4.iter().enumerate() { owner[496 + j] = s; }
    }
    Ok(Info { bst, family, owner })
}

// ---------- the categories ----------

pub fn run(set: &mut Set, opts: &Options, seed: u64) -> Result<Vec<String>, String> {
    let info = read_info(set)?;
    let g = set.game;
    let picker = Picker { pool: (1..=g.max()).filter(|s| opts.legends || !LEGENDS.contains(s)).collect(), bst: &info.bst, similar: opts.similar };
    let mut lines = Vec::new();
    if opts.types { lines.push(types(set, &info, Rng::for_part(seed, "types"))); }
    if opts.abilities { lines.push(abilities(set, &info, Rng::for_part(seed, "abilities"))?); }
    if opts.evolutions {
        let mut rng = Rng::for_part(seed, "evolutions");
        let mut n = 0;
        for (at, _, _) in evo_fields(g, &set.evolution) {
            let old = get16(&set.evolution.data, at);
            let me = (0..set.evolution.len()).find(|&i| set.evolution.span(i).is_some_and(|s| s.0 <= at && at < s.1)).unwrap_or(0) as u16;
            put16(&mut set.evolution.data, at, picker.pick(&mut rng, old, &[me].into()));
            n += 1;
        }
        lines.push(format!("Evolutions: {} changed (Nincada's line stays, as the game's code makes Shedinja).", n));
    }
    if opts.wild != Wild::Off {
        let mut rng = Rng::for_part(seed, "wild");
        let (areas, skipped) = wild_areas(g, &set.wild);
        let mask = wild_mask(g);
        let (mut global, mut global_used) = (HashMap::new(), HashSet::new());
        let mut n = 0;
        for area in &areas {
            let (mut local, mut local_used) = (HashMap::new(), HashSet::new());
            for &(at, w) in area {
                let d = &mut set.wild.data;
                let old = read_val(d, at, w) & mask;
                if old == 0 || old > g.max() as u32 { continue; }
                let old = old as u16;
                let (map, used) = if opts.wild == Wild::Global { (&mut global, &mut global_used) } else { (&mut local, &mut local_used) };
                let new = match map.get(&old) { Some(&x) => x, None => { let x = picker.pick(&mut rng, old, used); used.insert(x); map.insert(old, x); x } };
                // Gen 5 keeps a form above the species' 11 bits: a new species starts at its first form.
                write_val(d, at, w, new as u32);
                n += 1;
            }
        }
        lines.push(format!("Wild Pokemon: {} slots in {} areas changed{}.", n, areas.len(), if skipped > 0 { format!(", {} areas left as they were (their data didn't read as expected)", skipped) } else { String::new() }));
    }
    if opts.trainers {
        let mut rng = Rng::for_part(seed, "trainers");
        let (teams, skipped) = trainer_mons(g, &set.trdata, &set.trpoke);
        let mask = if g.gen5() { 0xFFFF } else { 0x3FF };
        let mut n = 0;
        for team in &teams {
            let mut used = HashSet::new();
            for m in team {
                let d = &mut set.trpoke.data;
                let old = get16(d, m.species) & mask;
                if old == 0 || old > g.max() { continue; }
                let new = picker.pick(&mut rng, old, &used);
                used.insert(new);
                // Gen 4 keeps the form in the top 6 bits of the species: the new one's first form.
                put16(d, m.species, new);
                if let Some(f) = m.form { put16(d, f, 0); }
                if let Some(at) = m.moves {
                    let mv = moves_at(g, &set.levelup, new, d[m.level] as u16);
                    if mv[0] != 0 { for (k, v) in mv.iter().enumerate() { put16(d, at + k * 2, *v); } }
                }
                n += 1;
            }
        }
        lines.push(format!("Trainers: {} Pokemon on {} teams changed{}.", n, teams.len(), if skipped > 0 { format!(", {} trainers left as they were (their data didn't read as expected)", skipped) } else { String::new() }));
    }
    if opts.starters || opts.statics {
        lines.push("Starters and gift Pokemon: not changed. In these games they're set in the game's code and event scripts, which a randomized run doesn't change.".into());
    }
    Ok(lines)
}

/// One pair of types per evolution family; a member with one type keeps one.
fn types(set: &mut Set, info: &Info, mut rng: Rng) -> String {
    let list = set.game.types();
    let mut chosen: HashMap<u16, (u8, u8)> = HashMap::new();
    let mut n = 0;
    for i in 1..set.personal.len() {
        let s = info.owner.get(i).copied().unwrap_or(0);
        let Some(e) = set.personal.file_mut(i).filter(|e| e.len() == set.game.personal_size()) else { continue };
        if s == 0 { continue; }
        let (t1, t2) = *chosen.entry(info.family[s as usize]).or_insert_with(|| {
            let a = rng.below(list.len());
            (list[a], list[(a + 1 + rng.below(list.len() - 1)) % list.len()])
        });
        let mono = e[6] == e[7];
        e[6] = t1;
        e[7] = if mono { t1 } else { t2 };
        n += 1;
    }
    format!("Types: {} Pokemon and forms changed, kept the same through each evolution family.", n)
}

fn abilities(set: &mut Set, info: &Info, mut rng: Rng) -> Result<String, String> {
    let (offs, size) = (set.game.abilities(), set.game.personal_size());
    let mut pool: Vec<u8> = Vec::new();
    for i in 1..set.personal.len() {
        let Some(e) = set.personal.file(i).filter(|e| e.len() == size) else { continue };
        for &o in offs { let a = e[o]; if a != 0 && !pool.contains(&a) && !FORM_ABILITIES.contains(&a) && !NOT_GIVEN.contains(&a) { pool.push(a); } }
    }
    pool.sort_unstable();
    if pool.len() < offs.len() { return Err("The game's abilities couldn't be read.".into()); }
    let mut chosen: HashMap<u16, Vec<u8>> = HashMap::new();
    let mut n = 0;
    for i in 1..set.personal.len() {
        let s = info.owner.get(i).copied().unwrap_or(0);
        let Some(e) = set.personal.file_mut(i).filter(|e| e.len() == size) else { continue };
        let was: Vec<u8> = offs.iter().map(|&o| e[o]).collect();
        if s == 0 || was[0] == 0 || was.iter().any(|a| FORM_ABILITIES.contains(a)) { continue; }
        let new = chosen.entry(info.family[s as usize]).or_insert_with(|| {
            let mut v: Vec<u8> = Vec::new();
            while v.len() < offs.len() { let a = pool[rng.below(pool.len())]; if !v.contains(&a) { v.push(a); } }
            v
        }).clone();
        // An empty slot stays empty, and a slot that repeated an earlier one repeats its new one.
        for (k, &o) in offs.iter().enumerate() {
            e[o] = if was[k] == 0 { 0 } else { (0..k).find(|&j| was[j] == was[k]).map_or(new[k], |j| e[offs[j]]) };
        }
        n += 1;
    }
    Ok(format!("Abilities: {} Pokemon and forms changed, kept the same through each evolution family.", n))
}

// ---------- checks ----------

/// A changed archive must read, keep every file's size, and differ from the original only in the values the
/// randomizer changes, each of them a real one (a species where there was one, a type, an ability, a move).
pub fn check(before: &Set, path: &str, new: &[u8]) -> Result<(), String> {
    let g = before.game;
    let bad = |why: String| Err(format!("The randomized {} failed its check: {}", path, why));
    let now = match Narc::parse(new.to_vec()) { Ok(n) => n, Err(e) => return bad(e) };
    let (_, old) = before.changeable().into_iter().find(|x| x.0 == path).ok_or_else(|| format!("{} isn't one the randomizer changes.", path))?;
    if now.lengths() != old.lengths() || now.data.len() != old.data.len() { return bad("its files' sizes changed".into()); }
    let fields = if path == g.personal { personal_fields(g, old) } else if path == g.evolution { evo_fields(g, old) } else if path == g.trpoke { trainer_fields(g, &before.trdata, old) }
        else { wild_areas(g, old).0.into_iter().flatten().map(|(a, n)| (a, n, Field::Species { mask: wild_mask(g) })).collect() };
    let mut open = vec![false; new.len()];
    for &(at, n, f) in &fields {
        for o in &mut open[at..at + n] { *o = true; }
        let (was, is) = (read_val(&old.data, at, n), read_val(&now.data, at, n));
        if was == is { continue; }
        let ok = match f {
            Field::Species { mask } => {
                let (w, i) = (was & mask, is & mask);
                w != 0 && (1..=g.max() as u32).contains(&i) && (is & !mask == 0 || is & !mask == was & !mask) && w <= g.max() as u32
            }
            Field::Form => is == 0,
            Field::Type => g.types().contains(&(is as u8)),
            Field::Ability => was != 0 && is != 0,
            Field::Move => is <= g.max_move() as u32,
        };
        if !ok { return bad(format!("{:?} {} at {:#x} (was {})", f, is, at, was)); }
    }
    if let Some(k) = (0..new.len()).find(|&k| old.data[k] != now.data[k] && !open[k]) { return bad(format!("a byte changed at {:#x} outside the values it may change", k)); }
    Ok(())
}

pub struct Made {
    /// Changed archives: (path in the ROM, new bytes).
    pub files: Vec<(String, Vec<u8>)>,
    pub summary: Vec<String>,
}

/// Reads what it needs from the ROM and returns the changed archives. Nothing is written.
pub fn randomize<R: Read + Seek>(r: &mut R, game: &'static Game, opts: &Options, seed: u64) -> Result<Made, String> {
    let rom = Rom::open(r)?;
    if !rom.code().eq_ignore_ascii_case(game.code) { return Err(format!("This ROM is {}, not {}.", rom.code(), game.code)); }
    let before = Set::load(&rom, r, game)?;
    let mut set = before.clone();
    let summary = run(&mut set, opts, seed)?;
    let mut files = Vec::new();
    for ((path, now), (_, was)) in set.changeable().into_iter().zip(before.changeable()) {
        if now.data == was.data { continue; }
        check(&before, path, &now.data)?;
        files.push((path.to_string(), now.data.clone()));
    }
    Ok(Made { files, summary })
}

/// Writes a copy of `src` with the changed archives in it to `out`.
pub fn write(src: &Path, out: &Path, made: &Made) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let rom = Rom::open(&mut std::fs::File::open(src).map_err(io)?)?;
    let mut changes = BTreeMap::new();
    for (p, d) in &made.files { changes.insert(rom.id_of(p).ok_or_else(|| format!("The ROM has no {}.", p))?, d.clone()); }
    let (writes, len) = rom.plan(&changes)?;
    std::fs::copy(src, out).map_err(io)?;
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(out).map_err(io)?;
    nds::apply(&mut f, &writes).map_err(io)?;
    if f.metadata().map_err(io)?.len() < len { f.set_len(len).map_err(io)?; }
    f.sync_all().map_err(io)
}

/// Reads a written copy against the ROM it came from, with this file-system reader: the header passes its checksum,
/// the code, tables and banner are the same, every other file is byte for byte the same, and every changed archive
/// passes its check. One line per changed archive.
pub fn verify(src: &Path, out: &Path, game: &'static Game) -> Result<Vec<String>, String> {
    let io = |e: std::io::Error| e.to_string();
    let (mut fa, mut fb) = (std::fs::File::open(src).map_err(io)?, std::fs::File::open(out).map_err(io)?);
    let (a, b) = (Rom::open(&mut fa)?, Rom::open(&mut fb).map_err(|e| format!("The randomized copy doesn't read: {}", e))?);
    if a.code() != b.code() || a.file_count() != b.file_count() { return Err("The randomized copy isn't the same game.".into()); }
    let fat_at = u32::from_le_bytes(a.header[0x48..0x4C].try_into().unwrap()) as u64;
    for (s, e) in a.fixed_parts().into_iter().filter(|r| r.0 != fat_at) {
        let mut x = vec![0u8; (e - s) as usize];
        let mut y = x.clone();
        for (f, buf) in [(&mut fa, &mut x), (&mut fb, &mut y)] { f.seek(std::io::SeekFrom::Start(s)).map_err(io)?; f.read_exact(buf).map_err(io)?; }
        if x != y { return Err(format!("The randomized copy changed the game's code or tables at {:#x}.", s)); }
    }
    let before = Set::load(&a, &mut fa, game)?;
    let changed: HashMap<u16, &str> = game.paths().iter().filter_map(|p| a.id_of(p).map(|i| (i, *p))).collect();
    let mut lines = Vec::new();
    for id in 0..a.file_count() as u16 {
        let (x, y) = (a.read_id(&mut fa, id)?, b.read_id(&mut fb, id)?);
        if x == y { continue; }
        let Some(path) = changed.get(&id) else { return Err(format!("The randomized copy changed a file it shouldn't ({}).", a.path_of(id).unwrap_or("?"))) };
        check(&before, path, &y)?;
        lines.push(format!("{}: {} bytes, {} changed", path, y.len(), x.iter().zip(&y).filter(|(p, q)| p != q).count()));
    }
    Ok(lines)
}

/// Randomizes `src` into `out`, then reads `out` back against `src`. The summary, then the check's lines.
pub fn make(src: &Path, out: &Path, game: &'static Game, opts: &Options, seed: u64) -> Result<(Vec<String>, Vec<String>), String> {
    let made = randomize(&mut std::io::BufReader::new(std::fs::File::open(src).map_err(|e| format!("The ROM couldn't be opened: {}", e))?), game, opts, seed)?;
    if made.files.is_empty() { return Err("Nothing changed with these settings.".into()); }
    write(src, out, &made)?;
    let lines = verify(src, out, game)?;
    Ok((made.summary, lines))
}

#[cfg(test)]
mod tests {
    use super::super::narc::{build, NO_NAMES};
    use super::super::nds::tests::image;
    use super::*;

    // Made-up games: species 1->2->3 and 4->5 evolve, 290 is Nincada, 386 Deoxys-like (a legend).
    fn personal(g: &Game, n: usize) -> Vec<u8> {
        let size = g.personal_size();
        let files: Vec<Vec<u8>> = (0..n).map(|i| {
            let mut e = vec![0u8; size];
            if i > 0 {
                e[..6].copy_from_slice(&[(20 + i % 200) as u8; 6]);
                e[6] = g.types()[i % 17];
                e[7] = if i % 2 == 0 { e[6] } else { g.types()[(i + 3) % 17] };
                let ab = g.abilities();
                e[ab[0]] = (i % 50 + 1) as u8;
                e[ab[1]] = if i % 3 == 0 { 0 } else { (i % 40 + 60) as u8 };
                if g.gen5() { e[ab[2]] = e[ab[0]]; e[0x20] = 1; }
            }
            e
        }).collect();
        build(&files, &NO_NAMES)
    }
    fn evolution(n: usize) -> Vec<u8> {
        build(&(0..n).map(|i| {
            let mut e = vec![0u8; 44];
            let to = match i { 1 => 2, 2 => 3, 4 => 5, 290 => 291, _ => 0 };
            if to > 0 { put16(&mut e, 0, 4); put16(&mut e, 2, 16); put16(&mut e, 4, to); }
            e
        }).collect::<Vec<_>>(), &NO_NAMES)
    }
    fn levelup(g: &Game, n: usize) -> Vec<u8> {
        build(&(0..n).map(|i| {
            let mut e = Vec::new();
            for (m, l) in [(i as u16 % 400 + 10, 1u16), (i as u16 % 400 + 11, 5), (i as u16 % 400 + 12, 20)] {
                if g.gen5() { e.extend_from_slice(&m.to_le_bytes()); e.extend_from_slice(&l.to_le_bytes()); } else { e.extend_from_slice(&(m | l << 9).to_le_bytes()); }
            }
            e.extend_from_slice(&[0xFF; 4]);
            e
        }).collect::<Vec<_>>(), &NO_NAMES)
    }
    fn trainers(g: &Game) -> (Vec<u8>, Vec<u8>) {
        let head = if g.gen5() { 8 } else { 6 };
        let size = head + 2 + 8 + if g.gen5() { 0 } else { 2 };
        // Trainer 1: two Pokemon with items and moves; trainer 2: a broken entry.
        let mut tp = vec![0u8; 2 * size];
        for (k, s) in [(0usize, 25u16), (1, 26)] { put16(&mut tp, k * size + 4, s | if g.gen5() { 0 } else { 1 << 10 }); tp[k * size + 2] = 30; put16(&mut tp, k * size + head, 33); if g.gen5() { put16(&mut tp, k * size + 6, 1); } }
        let tr = |flags: u8, n: u8| { let mut t = vec![0u8; 20]; t[0] = flags; t[3] = n; t };
        (build(&[vec![0; 20], tr(3, 2), tr(0, 3)], &NO_NAMES), build(&[vec![], tp, vec![1, 2, 3]], &NO_NAMES))
    }
    fn wild(g: &Game) -> Vec<u8> {
        let mut files = Vec::new();
        for area in [[16u32, 16, 19, 0], [16, 21, 0, 0]] {
            let len = match g.kind { Kind::Pt => 424, Kind::Hgss => 196, _ => 232 };
            let mut f = vec![0u8; len];
            for (k, (o, w)) in wild_slots(g, len).unwrap().into_iter().take(4).enumerate() {
                let v = area[k] | if g.gen5() && area[k] != 0 { 2 << 11 } else { 0 };
                write_val(&mut f, o, w, v);
                if w == 4 { f[o - 4] = 7; } else if g.gen5() { f[o + 2] = 7; }
            }
            files.push(f);
        }
        files.push(vec![9; 50]);
        build(&files, &NO_NAMES)
    }
    fn rom(g: &'static Game) -> Vec<u8> {
        let mut r = image(&[("top.bin", vec![1; 10]), ("p", personal(g, 700)), ("l", levelup(g, 700)), ("e", evolution(700)), ("td", trainers(g).0), ("tp", trainers(g).1), ("w", wild(g))], false);
        r[0x0C..0x10].copy_from_slice(g.code.as_bytes());
        let crc = nds::crc16(&r[..0x15E]);
        r[0x15E..0x160].copy_from_slice(&crc.to_le_bytes());
        r
    }
    static TEST: [Game; 4] = [
        Game { code: "TPTE", kind: Kind::Pt, personal: "a/p", levelup: "a/l", evolution: "a/e", trdata: "a/td", trpoke: "a/tp", wild: "a/w" },
        Game { code: "THGE", kind: Kind::Hgss, personal: "a/p", levelup: "a/l", evolution: "a/e", trdata: "a/td", trpoke: "a/tp", wild: "a/w" },
        Game { code: "TBWO", kind: Kind::Bw, personal: "a/p", levelup: "a/l", evolution: "a/e", trdata: "a/td", trpoke: "a/tp", wild: "a/w" },
        Game { code: "TB2O", kind: Kind::B2w2, personal: "a/p", levelup: "a/l", evolution: "a/e", trdata: "a/td", trpoke: "a/tp", wild: "a/w" },
    ];
    fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: false, statics: false, types: true, abilities: true, evolutions: true, similar: true, legends: false } }
    fn load(g: &'static Game, rom: &[u8]) -> Set { let r = Rom::open(&mut std::io::Cursor::new(rom)).unwrap(); Set::load(&r, &mut std::io::Cursor::new(rom), g).unwrap() }

    #[test]
    fn same_seed_same_rom_and_checks_pass() {
        for g in &TEST {
            let img = rom(g);
            let a = randomize(&mut std::io::Cursor::new(&img), g, &all_on(), 42).unwrap();
            let b = randomize(&mut std::io::Cursor::new(&img), g, &all_on(), 42).unwrap();
            assert_eq!(a.files, b.files, "{:?}", g.kind);
            assert_eq!(a.files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["a/p", "a/e", "a/tp", "a/w"], "{:?}", g.kind);
            let c = randomize(&mut std::io::Cursor::new(&img), g, &all_on(), 43).unwrap();
            assert_ne!(a.files, c.files);
            // Written into the ROM and read back with the file-system reader.
            let changes: BTreeMap<u16, Vec<u8>> = { let r = Rom::open(&mut std::io::Cursor::new(&img)).unwrap(); a.files.iter().map(|(p, d)| (r.id_of(p).unwrap(), d.clone())).collect() };
            let out = super::super::nds::tests::patched(&img, &changes).unwrap();
            assert_eq!(out.len(), img.len(), "same sizes, same ROM size");
            let before = load(g, &img);
            let after = load(g, &out);
            for (p, d) in &a.files { check(&before, p, d).unwrap(); }
            assert_eq!(after.wild.data, a.files[3].1);
            assert!(nds::header_ok(&out));
        }
    }
    #[test]
    fn wild_per_area_keeps_empty_slots_and_levels() {
        for g in &TEST {
            let mut s = load(g, &rom(g));
            let before = s.clone();
            let opts = Options { wild: Wild::PerArea, trainers: false, types: false, abilities: false, evolutions: false, similar: false, ..all_on() };
            let lines = run(&mut s, &opts, 5).unwrap();
            assert_eq!(lines[0], "Wild Pokemon: 5 slots in 2 areas changed, 1 areas left as they were (their data didn't read as expected).", "{:?}", g.kind);
            let (areas, _) = wild_areas(g, &s.wild);
            let val = |a: usize, k: usize| { let (o, w) = areas[a][k]; read_val(&s.wild.data, o, w) };
            assert_eq!(val(0, 0), val(0, 1), "one species, one replacement in an area");
            assert_eq!(val(0, 3), 0, "empty stays empty");
            for a in 0..2 { for k in 0..3 { let v = val(a, k); if v != 0 { assert!((1..=g.max() as u32).contains(&v) && !LEGENDS.contains(&(v as u16)), "{} has no form bits", v); } } }
            // Levels sit beside the species and stay.
            let (o, w) = areas[0][0];
            if w == 4 { assert_eq!(s.wild.data[o - 4], 7); } else if g.gen5() { assert_eq!(s.wild.data[o + 2], 7); }
            check(&before, "a/w", &s.wild.data).unwrap();
        }
    }
    #[test]
    fn global_wild_is_the_same_swap_everywhere() {
        let g = &TEST[2];
        let mut s = load(g, &rom(g));
        run(&mut s, &Options { wild: Wild::Global, trainers: false, types: false, abilities: false, evolutions: false, similar: false, ..all_on() }, 8).unwrap();
        let (areas, _) = wild_areas(g, &s.wild);
        let val = |a: usize, k: usize| { let (o, w) = areas[a][k]; read_val(&s.wild.data, o, w) };
        assert_eq!(val(0, 0), val(1, 0));
        assert_ne!(val(0, 0), val(0, 2));
    }
    #[test]
    fn trainers_get_moves_for_their_level_and_first_form() {
        for g in &TEST {
            let mut s = load(g, &rom(g));
            let before = s.clone();
            let lines = run(&mut s, &Options { wild: Wild::Off, types: false, abilities: false, evolutions: false, ..all_on() }, 9).unwrap();
            assert_eq!(lines[0], "Trainers: 2 Pokemon on 1 teams changed, 1 trainers left as they were (their data didn't read as expected).");
            let (teams, _) = trainer_mons(g, &s.trdata, &s.trpoke);
            let d = &s.trpoke.data;
            let a = get16(d, teams[0][0].species);
            assert!((1..=g.max()).contains(&a), "{:?}: {} has no form bits", g.kind, a);
            assert_ne!(a, get16(d, teams[0][1].species), "two different Pokemon in a team");
            if let Some(f) = teams[0][0].form { assert_eq!(get16(d, f), 0); }
            assert_eq!(d[teams[0][0].level], 30);
            let at = teams[0][0].moves.unwrap();
            let base = a % 400 + 10;
            assert_eq!((get16(d, at), get16(d, at + 2), get16(d, at + 4), get16(d, at + 6)), (base, base + 1, base + 2, 0));
            // Held items stay.
            assert_eq!(get16(d, at - 2), 33);
            check(&before, "a/tp", &s.trpoke.data).unwrap();
        }
    }
    #[test]
    fn types_abilities_and_evolutions_follow_the_rules() {
        for g in &TEST {
            let mut s = load(g, &rom(g));
            let before = s.clone();
            run(&mut s, &Options { wild: Wild::Off, trainers: false, ..all_on() }, 11).unwrap();
            let e = |i: usize| s.personal.file(i).unwrap().to_vec();
            let ab = g.abilities();
            assert_eq!(e(1)[6], e(2)[6], "one family, one first type");
            assert_eq!(e(2)[6], e(2)[7], "a single type stays single");
            assert_eq!((e(1)[6], e(1)[7]), (e(3)[6], e(3)[7]));
            assert_eq!(e(1)[ab[0]], e(3)[ab[0]], "one family, one ability");
            assert_eq!(e(3)[ab[1]], 0, "an empty second ability stays empty");
            if g.gen5() { assert_eq!(e(1)[ab[2]], e(1)[ab[0]], "a repeated ability repeats its new one"); }
            for i in 1..=g.max() as usize { let x = e(i); assert!(g.types().contains(&x[6]) && g.types().contains(&x[7])); for &o in ab { assert!(!FORM_ABILITIES.contains(&x[o]) && !NOT_GIVEN.contains(&x[o])); } }
            check(&before, "a/p", &s.personal.data).unwrap();
            // Evolutions: 1, 2, 4 changed, never into themselves; Nincada's stays.
            let to = |i: usize| get16(s.evolution.file(i).unwrap(), 4);
            for i in [1, 2, 4] { assert!((1..=g.max()).contains(&to(i)) && to(i) != i as u16); }
            assert_eq!(to(290), 291);
            check(&before, "a/e", &s.evolution.data).unwrap();
        }
    }
    #[test]
    fn check_refuses_what_the_randomizer_never_does() {
        let g = &TEST[0];
        let before = load(g, &rom(g));
        let edit = |n: &Narc, f: &dyn Fn(&mut Vec<u8>)| { let mut d = n.data.clone(); f(&mut d); d };
        let (areas, _) = wild_areas(g, &before.wild);
        let (o, _) = areas[0][0];
        assert!(check(&before, "a/w", &edit(&before.wild, &|d| d[o] = 30)).is_ok());
        assert!(check(&before, "a/w", &edit(&before.wild, &|d| d[o + 1] = 0x7)).is_err(), "past the last species");
        assert!(check(&before, "a/w", &edit(&before.wild, &|d| d[o - 4] = 99)).is_err(), "a level");
        let (o3, _) = areas[0][3];
        assert!(check(&before, "a/w", &edit(&before.wild, &|d| d[o3] = 5)).is_err(), "an empty slot filled");
        let (a, _) = before.personal.span(3).unwrap();
        assert!(check(&before, "a/p", &edit(&before.personal, &|d| d[a + 6] = 9)).is_err(), "Gen 4 has no type 9");
        assert!(check(&before, "a/p", &edit(&before.personal, &|d| d[a] = 1)).is_err(), "a base stat");
        let mut short = before.personal.data.clone();
        short.truncate(short.len() - 4);
        assert!(check(&before, "a/p", &short).is_err());
    }
    #[test]
    fn padded_teams_read() {
        // Platinum's and HeartGold's teams with items and moves (18 bytes a Pokemon) are padded to 4 bytes.
        let g = &TEST[1];
        let tr = { let mut t = vec![0u8; 20]; t[0] = 3; t[3] = 3; t };
        let (trd, trp) = (Narc::parse(build(&[vec![0; 20], tr.clone(), tr], &NO_NAMES)).unwrap(), Narc::parse(build(&[vec![], vec![0; 56], vec![0; 60]], &NO_NAMES)).unwrap());
        let (teams, skipped) = trainer_mons(g, &trd, &trp);
        assert_eq!((teams.len(), teams[0].len(), skipped), (1, 3, 1));
    }
    #[test]
    fn learnsets_by_generation() {
        let g4 = &TEST[0];
        let f: Vec<u8> = [33u16 | 1 << 9, 45 | 1 << 9, 300 | 7 << 9, 0xFFFF].iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(learnset(g4, &f), [(33, 1), (45, 1), (300, 7)]);
        let g5 = &TEST[2];
        let f: Vec<u8> = [33u16, 1, 45, 1, 300, 7, 0xFFFF, 0xFFFF].iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(learnset(g5, &f), [(33, 1), (45, 1), (300, 7)]);
        let l = Narc::parse(build(&[vec![], f], &NO_NAMES)).unwrap();
        assert_eq!(moves_at(g5, &l, 1, 5), [33, 45, 0, 0]);
    }
    #[test]
    fn every_fulldex_game_has_a_table() {
        for c in ["CPUE", "IPKE", "IPGE", "IRBO", "IRAO", "IREO", "IRDO"] { assert!(game_for(c).is_some(), "{}", c); }
        for c in ["ADAE", "APAE"] { assert!(game_for(c).is_none(), "{} plays only on nativeplat", c); }
    }
}
