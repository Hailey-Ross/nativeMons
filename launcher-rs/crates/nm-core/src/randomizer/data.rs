//! What each category changes, by the data layouts pk3DS documents. Wild data is unpacked, changed and packed again;
//! everything else changes in place.

use super::garc::{mini, Garc};
use super::lz11;
use super::romfs::{u16_at, u32_at};
use super::{Game, Kind, Options, Rng, Wild};
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub struct Set {
    pub game: &'static Game,
    pub personal: Garc,
    pub levelup: Garc,
    pub evolution: Garc,
    pub trdata: Option<Garc>,
    pub trpoke: Option<Garc>,
    pub encdata: Option<Garc>,
    pub statics: Option<Garc>,
    /// The original wild archive's fingerprint, which its check reads instead of a second copy of it.
    pub wild: Option<WildPrint>,
}

impl Set {
    /// The archives this set can change: (path, now, before).
    pub fn archives<'a>(&'a self, before: &'a Set) -> Vec<(&'static str, &'a Garc, &'a Garc)> {
        let g = self.game;
        let mut v = vec![(g.personal, &self.personal, &before.personal), (g.evolution, &self.evolution, &before.evolution)];
        if let (Some(a), Some(b)) = (&self.trpoke, &before.trpoke) { v.push((g.trpoke, a, b)); }
        if let (Some(a), Some(b), Some(p)) = (&self.statics, &before.statics, g.statics) { v.push((p, a, b)); }
        v
    }
    pub fn archive_mut(&mut self, path: &str) -> Option<&mut Garc> {
        let g = self.game;
        if path == g.personal { return Some(&mut self.personal); }
        if path == g.evolution { return Some(&mut self.evolution); }
        if path == g.trpoke { return self.trpoke.as_mut(); }
        if path == g.encdata { return self.encdata.as_mut(); }
        if Some(path) == g.statics { return self.statics.as_mut(); }
        None
    }
    fn archive(&self, path: &str) -> Option<&Garc> {
        let g = self.game;
        if path == g.personal { return Some(&self.personal); }
        if path == g.evolution { return Some(&self.evolution); }
        if path == g.trpoke { return self.trpoke.as_ref(); }
        if Some(path) == g.statics { return self.statics.as_ref(); }
        None
    }
}

/// What the wild check needs of the original archive: each entry's checksum and its unpacked zone or area files.
#[derive(Clone)]
pub struct WildPrint {
    pub size: usize,
    sums: Vec<u64>,
    zones: Zones,
}
fn checksum(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for p in parts { for &b in (p.len() as u32).to_le_bytes().iter().chain(p.iter()) { h = (h ^ b as u64).wrapping_mul(0x100000001b3); } }
    h
}
pub fn wild_print(game: &Game, enc: &Garc) -> WildPrint {
    WildPrint { size: enc.data.len(), sums: (0..enc.len()).map(|i| checksum(&enc.all(i))).collect(), zones: zones(game, enc) }
}
/// How many of the archive's entries differ from the original's.
pub fn wild_changes(print: &WildPrint, now: &Garc) -> usize {
    (0..now.len().max(print.sums.len())).filter(|&i| print.sums.get(i) != Some(&checksum(&now.all(i)))).count()
}

/// Legendary, Mythical and Ultra Beast Pokemon (national numbers).
pub(super) const LEGENDS: &[u16] = &[144, 145, 146, 150, 151, 243, 244, 245, 249, 250, 251, 377, 378, 379, 380, 381, 382, 383, 384, 385, 386,
    480, 481, 482, 483, 484, 485, 486, 487, 488, 489, 490, 491, 492, 493, 494, 638, 639, 640, 641, 642, 643, 644, 645, 646, 647, 648, 649,
    716, 717, 718, 719, 720, 721, 772, 773, 785, 786, 787, 788, 789, 790, 791, 792, 793, 794, 795, 796, 797, 798, 799, 800, 801, 802, 803, 804, 805, 806, 807];
/// Sun and Moon's story Pokemon, kept as they are so the story's scenes still match.
const STORY: &[u16] = &[789, 790, 791, 792, 800];
/// Abilities a Pokemon's form changes hang on (Forecast, Multitype, Zen Mode, Stance Change, Shields Down, Schooling,
/// Disguise, Battle Bond, Power Construct, Comatose, RKS System): those Pokemon keep theirs, and nobody else gets them.
pub const FORM_ABILITIES: &[u8] = &[59, 121, 161, 176, 197, 208, 209, 210, 211, 213, 225];
/// Never handed out: Shadow Tag, Wonder Guard, Arena Trap, and the form abilities.
pub(super) const NOT_GIVEN: &[u8] = &[23, 25, 71];
const TYPES: u8 = 18;

fn put16(d: &mut [u8], at: usize, v: u16) { d[at..at + 2].copy_from_slice(&v.to_le_bytes()); }
fn get16(d: &[u8], at: usize) -> u16 { u16_at(d, at).unwrap_or(0) }

struct Info {
    max: u16,
    /// Personal entries, not counting the whole table at the end.
    count: usize,
    bst: Vec<u16>,
    family: Vec<u16>,
    has_pre: Vec<bool>,
    evolves: Vec<Vec<u16>>,
    /// The species each personal entry (forms included) belongs to.
    owner: Vec<u16>,
}

fn read_info(set: &Set) -> Result<Info, String> {
    let g = set.game;
    let size = g.personal_size();
    let n = set.personal.len().checked_sub(1).ok_or("The Pokemon data is empty.")?;
    let max = g.max_species;
    if n <= max as usize { return Err(format!("The Pokemon data has {} entries, fewer than this game's {} Pokemon.", n, max)); }
    let whole = set.personal.file(n).ok_or("The Pokemon table is missing.")?;
    if whole.len() != n * size { return Err("The Pokemon table isn't the size this game's should be.".into()); }
    for i in 0..n {
        let e = set.personal.file(i).ok_or("A Pokemon entry is missing.")?;
        if e.len() != size || e != &whole[i * size..(i + 1) * size] { return Err(format!("Pokemon entry {} doesn't match the table.", i)); }
    }
    let m = max as usize;
    let bst = (0..=m).map(|s| set.personal.file(s).map_or(0, |e| e[..6].iter().map(|&b| b as u16).sum())).collect();
    let mut family: Vec<u16> = (0..=max).collect();
    fn root(f: &mut [u16], s: u16) -> u16 { let mut r = s; while f[r as usize] != r { r = f[r as usize]; } f[s as usize] = r; r }
    let mut has_pre = vec![false; m + 1];
    let mut evolves = vec![Vec::new(); m + 1];
    let es = g.evo_size();
    for s in 1..=m {
        let Some(e) = set.evolution.file(s) else { continue };
        if e.len() != 8 * es { continue; }
        for k in 0..8 {
            let (method, to) = (get16(e, k * es), get16(e, k * es + 4));
            if method == 0 || to == 0 || to > max { continue; }
            has_pre[to as usize] = true;
            evolves[s].push(to);
            let (a, b) = (root(&mut family, s as u16), root(&mut family, to));
            if a != b { family[a.max(b) as usize] = a.min(b); }
        }
    }
    for s in 0..=max { let r = root(&mut family, s); family[s as usize] = r; }
    let mut owner: Vec<u16> = (0..n).map(|i| if i <= m { i as u16 } else { 0 }).collect();
    for s in 1..=m {
        let e = set.personal.file(s).unwrap();
        let (forms, first) = (e[0x20] as usize, get16(e, 0x1C) as usize);
        if forms > 1 && first > m {
            for j in 0..forms - 1 { if let Some(o) = owner.get_mut(first + j) { *o = s as u16; } }
        }
    }
    Ok(Info { max, count: n, bst, family, has_pre, evolves, owner })
}

/// Picks replacements from a pool, by similar strength when asked.
pub(super) struct Picker<'a> {
    pub(super) pool: Vec<u16>,
    pub(super) bst: &'a [u16],
    pub(super) similar: bool,
}
fn picker<'a>(info: &'a Info, opts: &Options) -> Picker<'a> {
    let pool = (1..=info.max).filter(|s| opts.legends || !LEGENDS.contains(s)).collect();
    Picker { pool, bst: &info.bst, similar: opts.similar }
}
impl Picker<'_> {
    pub(super) fn pick(&self, rng: &mut Rng, old: u16, avoid: &HashSet<u16>) -> u16 {
        let b = self.bst.get(old as usize).copied().unwrap_or(0) as i32;
        let mut cands: Vec<u16> = self.pool.clone();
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

// ---------- where species sit ----------

/// The wild data's zone or area files, unpacked: (entry, bytes, was packed), and its slots by area, each slot as
/// every (file, offset) copy of it (Omega Ruby and Alpha Sapphire keep a second copy of each table).
#[derive(Clone)]
pub(crate) struct Zones {
    pub files: Vec<(usize, Vec<u8>, bool)>,
    pub areas: Vec<Vec<Vec<(usize, usize)>>>,
    /// Areas left alone because their data didn't read as expected.
    pub skipped: usize,
}

fn open(enc: &Garc, i: usize) -> Option<(Vec<u8>, bool)> {
    let f = enc.file(i).filter(|_| enc.single(i))?;
    if lz11::is_packed(f) { lz11::unpack(f).ok().map(|d| (d, true)) } else { Some((f.to_vec(), false)) }
}

fn zones(game: &Game, enc: &Garc) -> Zones {
    let mut z = Zones { files: Vec::new(), areas: Vec::new(), skipped: 0 };
    match game.kind {
        Kind::XY => {
            // Zone files, then the zone table: 94 slots from u32@0x10 + 0x10, when the file reaches that far.
            for i in 0..enc.len() {
                let Some((d, packed)) = open(enc, i).filter(|x| x.0.starts_with(b"ZO")) else { continue };
                let Some(off) = u32_at(&d, 0x10).map(|o| o as usize + 0x10) else { z.skipped += 1; continue };
                if d.len() < off + 0x178 { continue; }
                let f = z.files.len();
                z.areas.push((0..0x178 / 4).map(|k| vec![(f, off + k * 4)]).collect());
                z.files.push((i, d, packed));
            }
        }
        Kind::ORAS => {
            // Zone files 0..n-2, the zone table, then a plain copy of every zone's table, found by u32@(zone + 1) * 4.
            let last = enc.len().saturating_sub(1);
            let Some((copies, false)) = open(enc, last) else { return z };
            let c = z.files.len();
            z.files.push((last, copies, false));
            for i in 0..last.saturating_sub(1) {
                let Some((d, packed)) = open(enc, i).filter(|x| x.0.starts_with(b"ZO")) else { continue };
                let (Some(o1), Some(o2)) = (u32_at(&d, 0x10), u32_at(&d, 0x14)) else { z.skipped += 1; continue };
                let off = o1 as usize + 0x0E;
                if (o2 as usize) < off + 0xF6 || d.len() < off + 0xF4 { continue; }
                let cp = &z.files[c].1;
                let at = u32_at(cp, (i + 1) * 4).map(|o| o as usize + 0x0E);
                let Some(at) = at.filter(|&a| a + 0xF4 <= cp.len() && cp[a..a + 0xF4] == d[off..off + 0xF4]) else { z.skipped += 1; continue };
                let f = z.files.len();
                z.areas.push((0..0xF4 / 4).map(|k| vec![(f, off + k * 4), (c, at + k * 4)]).collect());
                z.files.push((i, d, packed));
            }
        }
        Kind::SM | Kind::USUM => {
            // Every 11th entry from 9 is an area's "EA" pack of tables: 4 bytes, then a day and a night table of
            // 0x164 bytes, slots as u32 from 0x0C.
            for i in 0..enc.len() / 11 {
                let fi = 9 + 11 * i;
                let Some((d, packed)) = open(enc, fi) else { continue };
                if d.is_empty() { continue; }
                let Some(tables) = mini(&d, b"EA") else { z.skipped += 1; continue };
                let f = z.files.len();
                let mut area = Vec::new();
                for (ta, tn) in tables {
                    if tn < 4 + 0x164 * 2 { continue; }
                    for half in [4, 4 + 0x164] {
                        for o in (0x0C..0x164).step_by(4) { area.push(vec![(f, ta + half + o)]); }
                    }
                }
                if area.is_empty() { continue; }
                z.areas.push(area);
                z.files.push((fi, d, packed));
            }
        }
    }
    z
}

struct Mon { species: usize, form: usize, wide: bool, level: usize, moves: Option<usize> }

/// Trainers' Pokemon by trainer. (teams, trainers skipped because their data didn't read as expected)
fn trainer_mons(game: &Game, trdata: &Garc, trpoke: &Garc) -> (Vec<Vec<Mon>>, usize) {
    let (mut teams, mut skipped) = (Vec::new(), 0);
    for i in 1..trdata.len().min(trpoke.len()) {
        let (Some(tr), Some((a, n))) = (trdata.file(i), trpoke.span(i)) else { continue };
        if !trpoke.single(i) { skipped += 1; continue; }
        let mut team = Vec::new();
        if game.gen7() {
            let Some(&num) = tr.get(3) else { skipped += 1; continue };
            if n != num as usize * 0x20 { skipped += 1; continue; }
            for k in 0..num as usize { let b = a + k * 0x20; team.push(Mon { species: b + 0x10, form: b + 0x12, wide: false, level: b + 0x0E, moves: Some(b + 0x18) }); }
        } else {
            let num_at = if game.kind == Kind::ORAS { 7 } else { 3 };
            let (Some(&fmt), Some(&num)) = (tr.first(), tr.get(num_at)) else { skipped += 1; continue };
            let (item, moves) = (fmt & 2 != 0, fmt & 1 != 0);
            let size = 8 + if item { 2 } else { 0 } + if moves { 8 } else { 0 };
            if n != num as usize * size { skipped += 1; continue; }
            for k in 0..num as usize {
                let b = a + k * size;
                team.push(Mon { species: b + 4, form: b + 6, wide: true, level: b + 2, moves: moves.then_some(b + 8 + if item { 2 } else { 0 }) });
            }
        }
        if !team.is_empty() { teams.push(team); }
    }
    (teams, skipped)
}

/// Sun/Moon gifts (starters first) and static encounters: (species at, form at, is a starter).
fn static_spots(st: &Garc) -> Vec<(usize, usize, bool)> {
    let mut v = Vec::new();
    for (file, size) in [(0usize, 0x14usize), (1, 0x38)] {
        let Some((a, n)) = st.span(file).filter(|_| st.single(file)) else { continue };
        if !n.is_multiple_of(size) { continue; }
        for k in 0..n / size { v.push((a + k * size, a + k * size + 2, file == 0 && k < 3)); }
    }
    v
}

fn evo_targets(game: &Game, evo: &Garc) -> Vec<(usize, usize)> {
    let es = game.evo_size();
    let mut v = Vec::new();
    for i in 1..evo.len() {
        let Some((a, n)) = evo.span(i).filter(|_| evo.single(i)) else { continue };
        if n != 8 * es { continue; }
        for k in 0..8 {
            let b = a + k * es;
            if get16(&evo.data, b) != 0 && get16(&evo.data, b + 4) != 0 { v.push((i, b)); }
        }
    }
    v
}

/// The four moves a Pokemon knows at a level, by its level-up list.
fn moves_at(levelup: &Garc, species: u16, level: u16) -> [u16; 4] {
    let mut m = [0u16; 4];
    let Some(f) = levelup.file(species as usize) else { return m };
    let mut at = 0;
    for c in f.as_chunks::<4>().0 {
        let (mv, lv) = (get16(c, 0), get16(c, 2));
        if mv == 0xFFFF || lv > level { break; }
        if mv == 0 || m.contains(&mv) { continue; }
        m[at] = mv;
        at = (at + 1) % 4;
    }
    m
}

// ---------- the categories ----------

pub fn run(set: &mut Set, opts: &Options, seed: u64) -> Result<Vec<String>, String> {
    let info = read_info(set)?;
    let picker = picker(&info, opts);
    let game = set.game;
    let mut lines = Vec::new();
    if opts.types { lines.push(types(set, &info, Rng::for_part(seed, "types"))); }
    if opts.abilities { lines.push(abilities(set, &info, Rng::for_part(seed, "abilities"))?); }
    if opts.evolutions {
        let mut rng = Rng::for_part(seed, "evolutions");
        let spots = evo_targets(game, &set.evolution);
        let mut n = 0;
        for (i, b) in spots {
            let d = &mut set.evolution.data;
            let old = get16(d, b + 4);
            if old > info.max { continue; }
            let avoid: HashSet<u16> = [i as u16].into();
            put16(d, b + 4, picker.pick(&mut rng, old, &avoid));
            if game.gen7() { d[b + 6] = 0; }
            n += 1;
        }
        lines.push(format!("Evolutions: {} changed.", n));
    }
    if opts.wild != Wild::Off {
        let mut rng = Rng::for_part(seed, "wild");
        let enc = set.encdata.as_mut().ok_or("The wild Pokemon data wasn't read.")?;
        let mut z = zones(game, enc);
        let (mut global, mut global_used) = (HashMap::new(), HashSet::new());
        let mut n = 0;
        for area in &z.areas {
            let (mut local, mut local_used) = (HashMap::new(), HashSet::new());
            for slot in area {
                let (f, at) = slot[0];
                let old = get16(&z.files[f].1, at) & 0x7FF;
                if old == 0 || old > info.max { continue; }
                let (map, used) = if opts.wild == Wild::Global { (&mut global, &mut global_used) } else { (&mut local, &mut local_used) };
                let new = match map.get(&old) { Some(&x) => x, None => { let x = picker.pick(&mut rng, old, used); used.insert(x); map.insert(old, x); x } };
                // The species' low 11 bits; the form above them goes to 0.
                for &(f, at) in slot { put16(&mut z.files[f].1, at, new); }
                n += 1;
            }
        }
        let changed: HashMap<usize, Vec<u8>> = z.files.iter().filter(|(i, d, p)| open(enc, *i).is_none_or(|o| o.0 != *d || o.1 != *p))
            .map(|(i, d, p)| (*i, if *p { lz11::pack(d) } else { d.clone() })).collect();
        enc.replace(changed)?;
        lines.push(format!("Wild Pokemon: {} slots in {} areas changed{}.", n, z.areas.len(), if z.skipped > 0 { format!(", {} areas left as they were (their data didn't read as expected)", z.skipped) } else { String::new() }));
    }
    if opts.trainers {
        let mut rng = Rng::for_part(seed, "trainers");
        let (Some(trd), Some(trp)) = (set.trdata.as_ref(), set.trpoke.as_mut()) else { return Err("The trainers' data wasn't read.".into()) };
        let (teams, skipped) = trainer_mons(game, trd, trp);
        let mut n = 0;
        for team in &teams {
            let mut used = HashSet::new();
            for m in team {
                let d = &mut trp.data;
                let old = get16(d, m.species);
                if old == 0 || old > info.max { continue; }
                let new = picker.pick(&mut rng, old, &used);
                used.insert(new);
                put16(d, m.species, new);
                if m.wide { put16(d, m.form, 0); } else { d[m.form] = 0; }
                if let Some(at) = m.moves {
                    let level = if m.wide { get16(d, m.level) } else { d[m.level] as u16 };
                    let mv = moves_at(&set.levelup, new, level);
                    if mv[0] != 0 { for (k, v) in mv.iter().enumerate() { put16(d, at + k * 2, *v); } }
                }
                n += 1;
            }
        }
        lines.push(format!("Trainers: {} Pokemon on {} teams changed{}.", n, teams.len(), if skipped > 0 { format!(", {} trainers left as they were (their data didn't read as expected)", skipped) } else { String::new() }));
    }
    if (opts.starters || opts.statics) && game.gen7() {
        let mut rng = Rng::for_part(seed, "statics");
        let st = set.statics.as_mut().ok_or("The gift Pokemon data wasn't read.")?;
        // Starters: a first stage that evolves twice, three different ones.
        let three: Vec<u16> = (1..=info.max).filter(|&s| !info.has_pre[s as usize] && !LEGENDS.contains(&s) && info.evolves[s as usize].iter().any(|&t| !info.evolves[t as usize].is_empty())).collect();
        let starters = Picker { pool: three, bst: &info.bst, similar: false };
        let (mut taken, mut ns, mut nx) = (HashSet::new(), 0, 0);
        for (sp, form, starter) in static_spots(st) {
            let d = &mut st.data;
            let old = get16(d, sp);
            if old == 0 || old > info.max || STORY.contains(&old) || d[form] != 0 { continue; }
            if starter && opts.starters {
                let new = starters.pick(&mut rng, old, &taken);
                taken.insert(new);
                put16(d, sp, new);
                ns += 1;
            } else if !starter && opts.statics {
                put16(d, sp, picker.pick(&mut rng, old, &HashSet::new()));
                nx += 1;
            }
        }
        if opts.starters { lines.push(format!("Starters: {} changed.", ns)); }
        if opts.statics { lines.push(format!("Gift and static Pokemon: {} changed (the story's legendaries stay).", nx)); }
    } else if opts.starters || opts.statics {
        lines.push("Starters and gift Pokemon: not changed. In this game they live in its code, which a randomized run doesn't touch.".into());
    }
    Ok(lines)
}

/// Writes one byte of a Pokemon's entry and the same byte of the whole table, which the game also reads.
fn put_personal(p: &mut Garc, count: usize, size: usize, i: usize, off: usize, v: u8) {
    if let Some(e) = p.file_mut(i) { e[off] = v; }
    if let Some(t) = p.file_mut(count) { t[i * size + off] = v; }
}

/// One pair of types per evolution family; a member with one type keeps one.
fn types(set: &mut Set, info: &Info, mut rng: Rng) -> String {
    let size = set.game.personal_size();
    let mut chosen: HashMap<u16, (u8, u8)> = HashMap::new();
    let mut n = 0;
    for i in 1..info.count {
        let s = info.owner[i];
        if s == 0 { continue; }
        let fam = info.family[s as usize];
        let (t1, t2) = *chosen.entry(fam).or_insert_with(|| {
            let a = rng.below(TYPES as usize) as u8;
            let b = (a + 1 + rng.below(TYPES as usize - 1) as u8) % TYPES;
            (a, b)
        });
        let e = set.personal.file(i).unwrap();
        let mono = e[6] == e[7];
        put_personal(&mut set.personal, info.count, size, i, 6, t1);
        put_personal(&mut set.personal, info.count, size, i, 7, if mono { t1 } else { t2 });
        n += 1;
    }
    format!("Types: {} Pokemon and forms changed, kept the same through each evolution family.", n)
}

fn abilities(set: &mut Set, info: &Info, mut rng: Rng) -> Result<String, String> {
    let size = set.game.personal_size();
    let mut pool: Vec<u8> = Vec::new();
    for i in 1..info.count {
        for &a in &set.personal.file(i).unwrap()[0x18..0x1B] {
            if a != 0 && !pool.contains(&a) && !FORM_ABILITIES.contains(&a) && !NOT_GIVEN.contains(&a) { pool.push(a); }
        }
    }
    pool.sort_unstable();
    if pool.len() < 3 { return Err("The game's abilities couldn't be read.".into()); }
    let mut chosen: HashMap<u16, [u8; 3]> = HashMap::new();
    let mut n = 0;
    for i in 1..info.count {
        let s = info.owner[i];
        let e: [u8; 3] = set.personal.file(i).unwrap()[0x18..0x1B].try_into().unwrap();
        if s == 0 || e[0] == 0 || e.iter().any(|a| FORM_ABILITIES.contains(a)) { continue; }
        let fam = info.family[s as usize];
        let new = *chosen.entry(fam).or_insert_with(|| {
            let mut v = [0u8; 3];
            for k in 0..3 { loop { let a = pool[rng.below(pool.len())]; if !v[..k].contains(&a) { v[k] = a; break; } } }
            v
        });
        let second = if e[1] == e[0] { new[0] } else { new[1] };
        let hidden = if e[2] == e[0] { new[0] } else if e[2] == e[1] { second } else { new[2] };
        for (off, v) in [(0x18, new[0]), (0x19, second), (0x1A, hidden)] { put_personal(&mut set.personal, info.count, size, i, off, v); }
        n += 1;
    }
    Ok(format!("Abilities: {} Pokemon and forms changed, kept the same through each evolution family.", n))
}

/// The changed archive must read and hold only real Pokemon where it held them before; outside the wild data every
/// file keeps its length.
pub fn check(game: &'static Game, path: &str, before: &Set, new: &[u8]) -> Result<(), String> {
    let bad = |why: String| Err(format!("The randomized {} failed its check: {}", path, why));
    let now = match Garc::parse(new.to_vec()) { Ok(g) => g, Err(e) => return bad(e) };
    let max = game.max_species;
    if path == game.encdata {
        let print = before.wild.as_ref().ok_or("The original wild data wasn't read.")?;
        return check_wild(game, print, &now).or_else(bad);
    }
    let old = before.archive(path).ok_or_else(|| format!("{} isn't one the randomizer changes.", path))?;
    if now.lengths() != old.lengths() { return bad("its files' sizes changed".into()); }
    let mut spots: Vec<usize> = Vec::new();
    if path == game.trpoke { if let Some(trd) = &before.trdata { spots = trainer_mons(game, trd, old).0.into_iter().flatten().map(|m| m.species).collect(); } }
    if Some(path) == game.statics { spots = static_spots(old).into_iter().map(|x| x.0).collect(); }
    if path == game.evolution { spots = evo_targets(game, old).into_iter().map(|x| x.1 + 4).collect(); }
    for at in spots {
        let (was, is) = (get16(&old.data, at) & 0x7FF, get16(&now.data, at) & 0x7FF);
        if (was == 0) != (is == 0) || (is > max && is != was) { return bad(format!("species {} at {:#x}", is, at)); }
    }
    if path == game.personal {
        let size = game.personal_size();
        let n = now.len() - 1;
        let whole = now.file(n).unwrap_or(&[]);
        for i in 0..n {
            let (e, o) = (now.file(i).unwrap_or(&[]), old.file(i).unwrap_or(&[]));
            if e.len() != size || e != &whole[i * size..(i + 1) * size] { return bad(format!("entry {} doesn't match the table", i)); }
            if e[6] >= TYPES || e[7] >= TYPES { return bad(format!("entry {} has type {}/{}", i, e[6], e[7])); }
            if (o[0x18] != 0) != (e[0x18] != 0) { return bad(format!("entry {} lost its ability", i)); }
        }
    }
    Ok(())
}

/// One checksum per part a randomizer changes, from the values alone (species, types, abilities), so a dump whose
/// parts differ from a clean dump's was changed there. Every archive of the set must be read.
pub fn identity(set: &Set) -> Vec<(&'static str, u64)> {
    let g = set.game;
    let sum = |v: Vec<u16>| super::fnv(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>());
    let personal: Vec<&[u8]> = (0..set.personal.len().saturating_sub(1)).filter_map(|i| set.personal.file(i)).filter(|e| e.len() > 0x1A).collect();
    let mut out = vec![
        ("types", sum(personal.iter().flat_map(|e| [e[6] as u16, e[7] as u16]).collect())),
        ("abilities", sum(personal.iter().flat_map(|e| e[0x18..0x1B].iter().map(|&a| a as u16)).collect())),
        ("evolutions", sum(evo_targets(g, &set.evolution).iter().map(|&(_, b)| get16(&set.evolution.data, b + 4)).collect())),
    ];
    if let (Some(td), Some(tp)) = (&set.trdata, &set.trpoke) {
        out.push(("trainers", sum(trainer_mons(g, td, tp).0.iter().flatten().map(|m| get16(&tp.data, m.species) & 0x7FF).collect())));
    }
    if let Some(e) = &set.encdata {
        let z = zones(g, e);
        out.push(("wild", sum(z.areas.iter().flatten().map(|s| get16(&z.files[s[0].0].1, s[0].1) & 0x7FF).collect())));
    }
    if let Some(st) = &set.statics { out.push(("gifts", sum(static_spots(st).iter().map(|x| get16(&st.data, x.0)).collect()))); }
    out
}

/// Wild data: the same entries; every file outside the zone or area files byte for byte the same; those files the
/// same once unpacked, but for their slots' species, which stay empty where they were empty and real elsewhere.
fn check_wild(game: &Game, print: &WildPrint, now: &Garc) -> Result<(), String> {
    if now.len() != print.sums.len() { return Err("its entry count changed".into()); }
    let (a, b) = (&print.zones, &zones(game, now));
    let shape = |z: &Zones| (z.files.iter().map(|f| (f.0, f.1.len(), f.2)).collect::<Vec<_>>(), z.areas.clone());
    if shape(a) != shape(b) { return Err("its zones don't read the same".into()); }
    let inside: HashSet<usize> = a.files.iter().map(|f| f.0).collect();
    if let Some(i) = (0..now.len()).find(|&i| !inside.contains(&i) && checksum(&now.all(i)) != print.sums[i]) { return Err(format!("entry {} changed", i)); }
    // A slot's species is its first two bytes; nothing else may change.
    let mut open_bytes: Vec<HashSet<usize>> = vec![HashSet::new(); a.files.len()];
    for &(f, at) in a.areas.iter().flatten().flatten() {
        open_bytes[f].extend([at, at + 1]);
        let (was, is) = (get16(&a.files[f].1, at) & 0x7FF, get16(&b.files[f].1, at) & 0x7FF);
        if (was == 0) != (is == 0) || (is > game.max_species && is != was) { return Err(format!("species {} in entry {}", is, a.files[f].0)); }
    }
    for (f, (x, y)) in a.files.iter().zip(&b.files).enumerate() {
        if x.1.iter().zip(&y.1).enumerate().any(|(k, (p, q))| p != q && !open_bytes[f].contains(&k)) { return Err(format!("entry {} changed outside its slots", x.0)); }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::garc::{build, build_mini};
    use super::super::*;
    use super::*;

    // A made-up Sun-like game with 30 species: 1->2->3 and 4->5 evolve, 6 is a legend stand-in.
    fn personal(n: usize, size: usize) -> Vec<u8> {
        let mut all = Vec::new();
        let mut files = Vec::new();
        for i in 0..n {
            let mut e = vec![0u8; size];
            if i > 0 {
                e[..6].copy_from_slice(&[(20 + i) as u8; 6]);
                e[6] = (i % 18) as u8;
                e[7] = if i % 2 == 0 { e[6] } else { ((i + 3) % 18) as u8 };
                e[0x18] = (i % 50 + 1) as u8;
                e[0x19] = (i % 40 + 2) as u8;
                e[0x1A] = (i % 30 + 3) as u8;
                e[0x20] = 1;
            }
            all.extend_from_slice(&e);
            files.push(e);
        }
        files.push(all);
        build(&files)
    }
    fn evolution(n: usize, es: usize) -> Vec<u8> {
        let files: Vec<Vec<u8>> = (0..n).map(|i| {
            let mut e = vec![0u8; 8 * es];
            let to = match i { 1 => 2, 2 => 3, 4 => 5, _ => 0 };
            if to > 0 { put16(&mut e, 0, 4); put16(&mut e, 2, 16); put16(&mut e, 4, to); }
            e
        }).collect();
        build(&files)
    }
    fn levelup(n: usize) -> Vec<u8> {
        build(&(0..n).map(|i| { let mut e = Vec::new(); for (m, l) in [(i as u16 + 10, 1u16), (i as u16 + 11, 5), (i as u16 + 12, 20)] { e.extend_from_slice(&m.to_le_bytes()); e.extend_from_slice(&l.to_le_bytes()); } e.extend_from_slice(&[0xFF; 4]); e }).collect::<Vec<_>>())
    }
    fn table(species: &[u16]) -> Vec<u8> {
        let mut t = vec![0u8; 4 + 0x164 * 2];
        for half in [4usize, 4 + 0x164] { for (k, &s) in species.iter().enumerate() { put16(&mut t, half + 0x0C + k * 4, s); } t[half] = 3; t[half + 1] = 5; }
        t
    }
    static TEST_GAME: Game = Game { tid: "0", kind: Kind::SM, personal: "p", levelup: "l", evolution: "e", trdata: "td", trpoke: "tp", encdata: "w", statics: Some("s"), max_species: 30 };
    fn set() -> Set {
        let mut enc_files = vec![Vec::new(); 22];
        enc_files[9] = build_mini(b"EA", &[table(&[1, 1, 4, 7]), table(&[2])]);
        enc_files[20] = build_mini(b"EA", &[table(&[1, 9])]);
        let tr = { let mut t = vec![0u8; 0x14]; t[3] = 2; t };
        let tp = { let mut t = vec![0u8; 0x40]; put16(&mut t, 0x10, 3); t[0x0E] = 30; t[0x12] = 1; put16(&mut t, 0x30, 5); t[0x2E] = 2; t };
        let gifts = { let mut g = vec![0u8; 0x14 * 4]; for (k, s) in [1u16, 4, 7, 6].iter().enumerate() { put16(&mut g, k * 0x14, *s); } g };
        let statics = { let mut s = vec![0u8; 0x38 * 2]; put16(&mut s, 0, 791); put16(&mut s, 0x38, 12); s };
        Set {
            game: &TEST_GAME,
            personal: Garc::parse(personal(31, 0x54)).unwrap(),
            levelup: Garc::parse(levelup(31)).unwrap(),
            evolution: Garc::parse(evolution(31, 8)).unwrap(),
            trdata: Some(Garc::parse(build(&[vec![0; 0x14], tr])).unwrap()),
            trpoke: Some(Garc::parse(build(&[vec![], tp])).unwrap()),
            encdata: Some(Garc::parse(build(&enc_files)).unwrap()),
            statics: Some(Garc::parse(build(&[gifts, statics, vec![], vec![], vec![]])).unwrap()),
            wild: Some(wild_print(&TEST_GAME, &Garc::parse(build(&enc_files)).unwrap())),
        }
    }
    fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: true, types: true, abilities: true, evolutions: true, similar: true, legends: false } }

    #[test]
    fn same_seed_same_result_and_checks_pass() {
        let (mut a, mut b) = (set(), set());
        let before = set();
        let la = run(&mut a, &all_on(), 42).unwrap();
        let lb = run(&mut b, &all_on(), 42).unwrap();
        assert_eq!(la, lb);
        for ((p, x, w), (_, y, _)) in a.archives(&before).into_iter().zip(b.archives(&before)) {
            assert_eq!(x.data, y.data, "{}", p);
            assert_eq!(x.data.len(), w.data.len(), "{}", p);
            check(&TEST_GAME, p, &before, &x.data).unwrap();
        }
        let mut c = set();
        run(&mut c, &all_on(), 43).unwrap();
        assert_ne!(c.encdata.unwrap().data, a.encdata.unwrap().data);
    }
    #[test]
    fn wild_keeps_empty_slots_and_maps_per_area() {
        let mut s = set();
        let opts = Options { wild: Wild::PerArea, trainers: false, starters: false, statics: false, similar: false, ..all_on() };
        let opts = Options { types: false, abilities: false, evolutions: false, ..opts };
        run(&mut s, &opts, 1).unwrap();
        let z = zones(&TEST_GAME, s.encdata.as_ref().unwrap());
        let areas = &z.areas;
        assert_eq!(areas.len(), 2);
        let sp = |(f, at): (usize, usize)| get16(&z.files[f].1, at) & 0x7FF;
        // Area 1: slots 0 and 1 were both species 1, so they stay alike; day and night alike too; empty stays empty.
        assert_eq!(sp(areas[0][0][0]), sp(areas[0][1][0]));
        assert_eq!(sp(areas[0][0][0]), sp(areas[0][86][0]));
        assert_eq!(sp(areas[0][4][0]), 0);
        for slot in areas.iter().flatten() { let v = sp(slot[0]); assert!(v <= 30 && !LEGENDS.contains(&v)); }
        // Levels untouched.
        let d = &z.files[0].1;
        assert_eq!(d[mini(d, b"EA").unwrap()[0].0 + 4], 3);
    }
    #[test]
    fn global_wild_is_one_to_one_when_it_can_be() {
        let mut s = set();
        let opts = Options { wild: Wild::Global, trainers: false, starters: false, statics: false, types: false, abilities: false, evolutions: false, similar: false, legends: false };
        run(&mut s, &opts, 5).unwrap();
        let z = zones(&TEST_GAME, s.encdata.as_ref().unwrap());
        let areas = &z.areas;
        let sp = |(f, at): (usize, usize)| get16(&z.files[f].1, at) & 0x7FF;
        // Species 1 is in both areas: the same replacement in each.
        assert_eq!(sp(areas[0][0][0]), sp(areas[1][0][0]));
        assert_ne!(sp(areas[0][0][0]), sp(areas[0][2][0]));
    }
    #[test]
    fn trainers_get_real_moves_and_form_zero() {
        let mut s = set();
        let opts = Options { wild: Wild::Off, starters: false, statics: false, types: false, abilities: false, evolutions: false, ..all_on() };
        run(&mut s, &opts, 9).unwrap();
        let tp = s.trpoke.as_ref().unwrap();
        let (a, _) = tp.span(1).unwrap();
        let d = &tp.data[a..];
        let new = get16(d, 0x10);
        assert!((1..=30).contains(&new));
        assert_eq!(d[0x12], 0);
        assert_eq!(d[0x0E], 30);
        // Level 30 knows all three of its level-up moves.
        assert_eq!((get16(d, 0x18), get16(d, 0x1A), get16(d, 0x1C)), (new + 10, new + 11, new + 12));
        assert_ne!(get16(d, 0x30), get16(d, 0x10), "two different Pokemon in one team");
    }
    #[test]
    fn starters_evolve_twice_and_story_stays() {
        let mut s = set();
        let opts = Options { wild: Wild::Off, trainers: false, types: false, abilities: false, evolutions: false, ..all_on() };
        run(&mut s, &opts, 3).unwrap();
        let st = s.statics.as_ref().unwrap();
        let (a, _) = st.span(0).unwrap();
        // Only species 1 starts a three-stage line here, so every starter slot gets it (nothing else fits).
        for k in 0..3 { assert_eq!(get16(&st.data, a + k * 0x14), 1); }
        let (b, _) = st.span(1).unwrap();
        assert_eq!(get16(&st.data, b), 791);
        assert_ne!(get16(&st.data, b + 0x38), 0);
    }
    #[test]
    fn types_and_abilities_follow_families() {
        let mut s = set();
        let opts = Options { wild: Wild::Off, trainers: false, starters: false, statics: false, evolutions: false, ..all_on() };
        let before = set();
        run(&mut s, &opts, 11).unwrap();
        let e = |i: usize| s.personal.file(i).unwrap().to_vec();
        // 1, 2 and 3 are one family: one first type; 2 is mono (even), 1 and 3 dual.
        assert_eq!(e(1)[6], e(2)[6]);
        assert_eq!(e(2)[6], e(2)[7]);
        assert_eq!((e(1)[6], e(1)[7]), (e(3)[6], e(3)[7]));
        assert_eq!(e(1)[0x18], e(3)[0x18]);
        for i in 1..31 { for a in &e(i)[0x18..0x1B] { assert!(!FORM_ABILITIES.contains(a) && !NOT_GIVEN.contains(a)); } }
        check(&TEST_GAME, "p", &before, &s.personal.data).unwrap();
    }
    #[test]
    fn check_refuses_bad_changes() {
        let before = set();
        let enc = before.encdata.clone().unwrap();
        let z = zones(&TEST_GAME, &enc);
        let (f, at) = z.areas[0][0][0];
        let with = |v: Option<u16>, level: Option<u8>| {
            let mut d = z.files[f].1.clone();
            if let Some(v) = v { put16(&mut d, at, v); }
            if let Some(l) = level { d[at + 2] = l; }
            enc.rebuild(&[(z.files[f].0, d)].into()).unwrap().data
        };
        assert!(check(&TEST_GAME, "w", &before, &with(Some(12), None)).is_ok());
        assert!(check(&TEST_GAME, "w", &before, &with(Some(900), None)).is_err());
        assert!(check(&TEST_GAME, "w", &before, &with(Some(0), None)).is_err());
        assert!(check(&TEST_GAME, "w", &before, &with(None, Some(99))).is_err());
        let mut p = before.personal.data.clone();
        let (a, _) = before.personal.span(3).unwrap();
        p[a + 6] = 40;
        assert!(check(&TEST_GAME, "p", &before, &p).is_err());
    }
    #[test]
    fn from_a_dump_and_back() {
        let s = set();
        let files: Vec<(&str, Vec<u8>)> = vec![("p", s.personal.data.clone()), ("l", s.levelup.data.clone()), ("e", s.evolution.data.clone()), ("td", s.trdata.clone().unwrap().data),
            ("tp", s.trpoke.clone().unwrap().data), ("w", s.encdata.clone().unwrap().data), ("s", s.statics.clone().unwrap().data)];
        let img = super::super::romfs::test_image(&files);
        let made = randomize(std::io::Cursor::new(img.clone()), &TEST_GAME, &all_on(), 77).unwrap();
        let again = randomize(std::io::Cursor::new(img.clone()), &TEST_GAME, &all_on(), 77).unwrap();
        assert_eq!(made.files.iter().map(|f| (&f.path, &f.data)).collect::<Vec<_>>(), again.files.iter().map(|f| (&f.path, &f.data)).collect::<Vec<_>>());
        let paths: Vec<&str> = made.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["p", "e", "tp", "s", "w"]);
        let out: Vec<(String, Vec<u8>)> = made.files.iter().map(|f| (f.path.clone(), f.data.clone())).collect();
        let lines = verify(std::io::Cursor::new(img.clone()), &TEST_GAME, &out).unwrap();
        assert_eq!(lines.len(), 5);
        // A broken file is caught.
        let mut bad = out.clone();
        bad[3].1.truncate(40);
        assert!(verify(std::io::Cursor::new(img), &TEST_GAME, &bad).is_err());
    }
    /// A Gen 6 zone file, packed: "ZO", the table's offset at 0x10 (and the next part's at 0x14), then the table.
    fn zone(kind: Kind, species: Option<&[u16]>) -> Vec<u8> {
        let (base, size) = if kind == Kind::XY { (0x10, 0x178) } else { (0x0E, 0xF4) };
        let mut d = vec![0u8; 0x20];
        d[..2].copy_from_slice(b"ZO");
        d[0x10..0x14].copy_from_slice(&(0x20u32 - base).to_le_bytes());
        if let Some(sp) = species {
            let mut t = vec![0u8; size + 2];
            for (k, &s) in sp.iter().enumerate().filter(|x| *x.1 != 0) { put16(&mut t, k * 4, s); t[k * 4 + 2] = 5; t[k * 4 + 3] = 7; }
            d.extend(t);
        }
        let n = d.len() as u32;
        d[0x14..0x18].copy_from_slice(&n.to_le_bytes());
        d.extend_from_slice(b"rest");
        lz11::pack(&d)
    }
    #[test]
    fn packed_gen6_zones_and_the_second_copy() {
        static ORAS: Game = Game { tid: "0", kind: Kind::ORAS, personal: "p", levelup: "l", evolution: "e", trdata: "td", trpoke: "tp", encdata: "w", statics: None, max_species: 30 };
        static XY: Game = Game { tid: "0", kind: Kind::XY, personal: "p", levelup: "l", evolution: "e", trdata: "td", trpoke: "tp", encdata: "w", statics: None, max_species: 30 };
        let opts = Options { wild: Wild::PerArea, trainers: false, starters: false, statics: false, types: false, abilities: false, evolutions: false, similar: false, legends: false };
        for game in [&ORAS, &XY] {
            let kind = game.kind;
            let mut files = vec![zone(kind, Some(&[1, 1, 4, 0, 9])), zone(kind, None), zone(kind, Some(&[2, 3]))];
            files.push(b"zone table".to_vec());
            if kind == Kind::ORAS {
                // The plain copies: a count, each zone's offset (less 0xE), then the tables.
                let mut c = vec![0u8; 0x20];
                for (i, f) in files[..3].iter().enumerate() {
                    let d = lz11::unpack(f).unwrap();
                    let at = (c.len() - 0x0E) as u32;
                    c[(i + 1) * 4..(i + 2) * 4].copy_from_slice(&at.to_le_bytes());
                    let off = u32_at(&d, 0x10).unwrap() as usize + 0x0E;
                    c.extend_from_slice(d.get(off..off + 0xF4).unwrap_or(&[0xEE; 0xF4]));
                }
                files.push(c);
            }
            let size = game.personal_size();
            let mut s = Set {
                game,
                personal: Garc::parse(personal(31, size)).unwrap(),
                levelup: Garc::parse(levelup(31)).unwrap(),
                evolution: Garc::parse(evolution(31, 6)).unwrap(),
                trdata: None, trpoke: None, statics: None,
                encdata: Some(Garc::parse(build(&files)).unwrap()),
                wild: None,
            };
            let mut before = s.clone();
            before.wild = Some(wild_print(game, s.encdata.as_ref().unwrap()));
            let lines = run(&mut s, &opts, 21).unwrap();
            assert_eq!(lines, ["Wild Pokemon: 6 slots in 2 areas changed."], "{:?}", kind);
            let enc = s.encdata.as_ref().unwrap();
            check(game, "w", &before, &enc.data).unwrap();
            assert!(lz11::is_packed(enc.file(0).unwrap()));
            assert_eq!(enc.file(3), Some(&b"zone table"[..]));
            let z = zones(game, enc);
            for slot in z.areas.iter().flatten() {
                let v: Vec<u16> = slot.iter().map(|&(f, at)| get16(&z.files[f].1, at)).collect();
                assert!(v.iter().all(|&x| x == v[0]), "both copies alike");
                assert!(v[0] <= 30);
                assert_eq!(z.files[slot[0].0].1[slot[0].1 + 2], if v[0] == 0 { 0 } else { 5 });
            }
            let first = &z.areas[0];
            assert_eq!(get16(&z.files[first[0][0].0].1, first[0][0].1), get16(&z.files[first[1][0].0].1, first[1][0].1));
            assert_eq!(get16(&z.files[first[3][0].0].1, first[3][0].1), 0);
        }
    }
    #[test]
    fn identity_names_each_randomized_part() {
        let clean = super::identity(&set());
        assert_eq!(clean.iter().map(|x| x.0).collect::<Vec<_>>(), ["types", "abilities", "evolutions", "trainers", "wild", "gifts"]);
        assert_eq!(super::identity(&set()), clean);
        let off = Options { wild: Wild::Off, trainers: false, starters: false, statics: false, types: false, abilities: false, evolutions: false, similar: false, legends: false };
        for (opts, want) in [
            (Options { wild: Wild::PerArea, ..off.clone() }, vec!["wild"]),
            (Options { trainers: true, ..off.clone() }, vec!["trainers"]),
            (Options { types: true, abilities: true, ..off.clone() }, vec!["types", "abilities"]),
            (Options { evolutions: true, starters: true, ..off.clone() }, vec!["evolutions", "gifts"]),
        ] {
            let mut s = set();
            run(&mut s, &opts, 8).unwrap();
            let now = super::identity(&s);
            let changed: Vec<&str> = now.iter().zip(&clean).filter(|(a, b)| a.1 != b.1).map(|x| x.0 .0).collect();
            assert_eq!(changed, want, "{:?}", opts);
        }
    }
    #[test]
    fn moves_by_level() {
        let l = Garc::parse(levelup(31)).unwrap();
        assert_eq!(moves_at(&l, 4, 1), [14, 0, 0, 0]);
        assert_eq!(moves_at(&l, 4, 19), [14, 15, 0, 0]);
    }
}
