//! DexData: game-aware Pokédex data. Which PokeAPI version each of our games is.

use crate::game_entry::GameEntry;

/// A game as PokeAPI names it: version, version group (with its order) and generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameVersion {
    pub version: &'static str,
    pub group: &'static str,
    pub group_order: u8,
    pub gen: u8,
}

const fn v(version: &'static str, group: &'static str, group_order: u8, gen: u8) -> GameVersion { GameVersion { version, group, group_order, gen } }

/// Our games.json ids to PokeAPI (names checked against PokeAPI's version and version-group lists, 2026-12-23).
const TABLE: &[(&str, GameVersion)] = &[
    ("red", v("red", "red-blue", 3, 1)), ("blue", v("blue", "red-blue", 3, 1)), ("yellow", v("yellow", "yellow", 4, 1)),
    ("gold", v("gold", "gold-silver", 5, 2)), ("silver", v("silver", "gold-silver", 5, 2)), ("crystal", v("crystal", "crystal", 6, 2)),
    ("ruby", v("ruby", "ruby-sapphire", 7, 3)), ("sapphire", v("sapphire", "ruby-sapphire", 7, 3)), ("emerald", v("emerald", "emerald", 8, 3)),
    ("firered", v("firered", "firered-leafgreen", 11, 3)), ("leafgreen", v("leafgreen", "firered-leafgreen", 11, 3)),
    ("diamond", v("diamond", "diamond-pearl", 12, 4)), ("pearl", v("pearl", "diamond-pearl", 12, 4)), ("platinum", v("platinum", "platinum", 13, 4)),
    ("heartgold", v("heartgold", "heartgold-soulsilver", 14, 4)), ("soulsilver", v("soulsilver", "heartgold-soulsilver", 14, 4)),
    ("black", v("black", "black-white", 15, 5)), ("white", v("white", "black-white", 15, 5)),
    ("black2", v("black-2", "black-2-white-2", 16, 5)), ("white2", v("white-2", "black-2-white-2", 16, 5)),
    ("x", v("x", "x-y", 17, 6)), ("y", v("y", "x-y", 17, 6)),
    ("omegaruby", v("omega-ruby", "omega-ruby-alpha-sapphire", 18, 6)), ("alphasapphire", v("alpha-sapphire", "omega-ruby-alpha-sapphire", 18, 6)),
    ("sun", v("sun", "sun-moon", 19, 7)), ("moon", v("moon", "sun-moon", 19, 7)),
    ("ultrasun", v("ultra-sun", "ultra-sun-ultra-moon", 20, 7)), ("ultramoon", v("ultra-moon", "ultra-sun-ultra-moon", 20, 7)),
];

/// PokeAPI's version for one of our game ids; None for games PokeAPI doesn't have.
pub fn pokeapi_version(id: &str) -> Option<GameVersion> { TABLE.iter().find(|(k, _)| *k == id).map(|(_, g)| *g) }

/// The game a game-aware answer is for: None for romhacks, a modified dump, Infinite Fusion and PC games.
pub fn for_game(g: &GameEntry) -> Option<GameVersion> {
    if g.is_hack() || g.pc.is_some() || g.chosen_rom().is_some_and(|r| g.is_modified(r)) { return None; }
    pokeapi_version(&g.id)
}

/// The PokeAPI version whose Pokédex text a game shows; a romhack shows its base game's.
pub fn flavor_key(g: &GameEntry) -> String {
    let id = g.base_id.clone().unwrap_or_else(|| g.id.clone());
    pokeapi_version(&id).map_or(id, |v| v.version.to_string())
}

// The embedded tables, built by tools/pokedex-data/build.ps1 from PokeAPI's CSVs (license in data/pokedex).
const TYPES_TSV: &str = include_str!("../data/pokedex/types.tsv");
const EFF_TSV: &str = include_str!("../data/pokedex/efficacy.tsv");
const EFF_PAST_TSV: &str = include_str!("../data/pokedex/efficacy-past.tsv");
const TYPING_TSV: &str = include_str!("../data/pokedex/typing.tsv");
const TYPING_PAST_TSV: &str = include_str!("../data/pokedex/typing-past.tsv");

fn rows(tsv: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    tsv.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('\t').collect())
}
fn num<T: std::str::FromStr + Default>(s: &str) -> T { s.trim().parse().unwrap_or_default() }
fn type_list(s: &str) -> Vec<usize> { s.split(',').filter_map(|x| x.trim().parse::<usize>().ok()).filter(|&x| (1..=18).contains(&x)).map(|x| x - 1).collect() }

/// The battle types: name and the generation it arrived in, index = PokeAPI id - 1.
pub fn types() -> &'static [(&'static str, u8)] {
    static T: std::sync::OnceLock<Vec<(&'static str, u8)>> = std::sync::OnceLock::new();
    T.get_or_init(|| rows(TYPES_TSV).map(|r| (r[1], num(r[2]))).collect())
}
pub fn type_index(name: &str) -> Option<usize> { types().iter().position(|(n, _)| n.eq_ignore_ascii_case(name.trim())) }

struct Charts { now: [[u16; 18]; 18], past: Vec<(usize, usize, u16, u8)>, typing: std::collections::HashMap<u16, Vec<usize>>, typing_past: Vec<(u16, u8, Vec<usize>)> }
fn charts() -> &'static Charts {
    static C: std::sync::OnceLock<Charts> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let mut now = [[100u16; 18]; 18];
        for r in rows(EFF_TSV) { let (a, d): (usize, usize) = (num(r[0]), num(r[1])); if (1..=18).contains(&a) && (1..=18).contains(&d) { now[a - 1][d - 1] = num(r[2]); } }
        let past = rows(EFF_PAST_TSV).map(|r| (num::<usize>(r[0]) - 1, num::<usize>(r[1]) - 1, num(r[2]), num(r[3]))).collect();
        let typing = rows(TYPING_TSV).map(|r| (num(r[0]), type_list(r[1]))).collect();
        let typing_past = rows(TYPING_PAST_TSV).map(|r| (num(r[0]), num(r[1]), type_list(r[2]))).collect();
        Charts { now, past, typing, typing_past }
    })
}

/// Damage percent of `att` on `def` in a generation. A past entry holds up to and including its generation, so the
/// earliest one still covering `gen` wins; none means today's chart.
pub fn efficacy(att: usize, def: usize, gen: u8) -> u16 {
    let c = charts();
    c.past.iter().filter(|p| p.0 == att && p.1 == def && p.3 >= gen).min_by_key(|p| p.3).map_or(c.now[att][def], |p| p.2)
}

/// A species' types in a generation (same "earliest covering entry" rule), as type indexes.
pub fn typing(species: u16, gen: u8) -> Vec<usize> {
    let c = charts();
    c.typing_past.iter().filter(|p| p.0 == species && p.1 >= gen).min_by_key(|p| p.1).map(|p| p.2.clone())
        .unwrap_or_else(|| c.typing.get(&species).cloned().unwrap_or_default())
}

/// What each attacking type does to these types in a generation, grouped by multiplier (x100: 400, 200, 50, 25, 0),
/// biggest first; neutral left out. Types that didn't exist yet never attack.
pub fn defense(defending: &[usize], gen: u8) -> Vec<(u32, Vec<usize>)> {
    let mut by: std::collections::BTreeMap<u32, Vec<usize>> = std::collections::BTreeMap::new();
    for (att, (_, since)) in types().iter().enumerate() {
        if *since > gen { continue; }
        let m = defending.iter().fold(100u32, |m, &d| m * efficacy(att, d, gen) as u32 / 100);
        if m != 100 { by.entry(m).or_default().push(att); }
    }
    by.into_iter().rev().collect()
}

const SPECIES_TSV: &str = include_str!("../data/pokedex/species.tsv");
const EVOLUTIONS_TSV: &str = include_str!("../data/pokedex/evolutions.tsv");
const GROUP_REGIONS_TSV: &str = include_str!("../data/pokedex/group-regions.tsv");

/// One evolution rule (pokemon_evolution), names already resolved by the builder.
struct Rule { from: u16, to: u16, f: Vec<&'static str> }
impl Rule {
    fn get(&self, i: usize) -> &'static str { self.f.get(i).copied().unwrap_or("").trim() }
    fn group(&self) -> u8 { num(self.get(3)) }
}
struct Evo { species: std::collections::HashMap<u16, (u8, u16)>, rules: Vec<Rule>, regions: Vec<(u8, u8)> }
fn evo() -> &'static Evo {
    static E: std::sync::OnceLock<Evo> = std::sync::OnceLock::new();
    E.get_or_init(|| Evo {
        species: rows(SPECIES_TSV).map(|r| (num(r[0]), (num(r[1]), num(r.get(2).copied().unwrap_or(""))))).collect(),
        rules: rows(EVOLUTIONS_TSV).map(|r| Rule { from: num(r[0]), to: num(r[1]), f: r }).collect(),
        regions: rows(GROUP_REGIONS_TSV).map(|r| (num(r[0]), num(r[1]))).collect(),
    })
}
pub fn species_generation(species: u16) -> u8 { evo().species.get(&species).map_or(0, |s| s.0) }
/// What it evolves from, 0 for none.
pub fn evolves_from(species: u16) -> u16 { evo().species.get(&species).map_or(0, |s| s.1) }
/// What it evolves into, lowest number first.
pub fn evolves_into(species: u16) -> Vec<u16> {
    let mut v: Vec<u16> = evo().species.iter().filter(|(_, s)| s.1 == species).map(|(k, _)| *k).collect();
    v.sort_unstable();
    v
}
/// Capture rate (0 when unknown) and whether it's legendary or mythical.
pub fn rarity(species: u16) -> (u8, bool) {
    static R: std::sync::OnceLock<std::collections::HashMap<u16, (u8, bool)>> = std::sync::OnceLock::new();
    let one = |r: &Vec<&str>, i: usize| r.get(i).is_some_and(|x| x.trim() == "1");
    *R.get_or_init(|| rows(SPECIES_TSV).map(|r| (num(r[0]), (num(r.get(4).copied().unwrap_or("")), one(&r, 5) || one(&r, 6)))).collect()).get(&species).unwrap_or(&(0, false))
}
/// The first species of every evolution line up to a generation, legendaries and mythicals left out.
pub fn line_starts(max_gen: u8) -> Vec<u16> {
    let mut v: Vec<u16> = evo().species.iter().filter(|(k, s)| s.1 == 0 && (1..=max_gen).contains(&s.0) && !rarity(**k).1).map(|(k, _)| *k).collect();
    v.sort_unstable();
    v
}

/// "water-stone" -> "Water Stone".
pub fn title(slug: &str) -> String {
    slug.split('-').filter(|w| !w.is_empty()).map(|w| { let mut c = w.chars(); c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect()) }).collect::<Vec<_>>().join(" ")
}

/// One step of a line: the species, what it evolves from (0 for the first, whose `how` is empty), and how, or `None`
/// when the only way is somewhere this game doesn't have.
#[derive(Clone, Debug, PartialEq)]
pub struct EvoStep { pub species: u16, pub from: u16, pub how: Option<String> }

fn wording(r: &Rule, name: &dyn Fn(u16) -> String) -> String {
    let mut s = match r.get(2) {
        "level-up" => if r.get(4).is_empty() { "Level up".to_string() } else { format!("Level {}", r.get(4)) },
        "use-item" => format!("Use a {}", title(r.get(5))),
        "trade" => { let w: u16 = num(r.get(18)); if w > 0 { format!("Trade for {}", name(w)) } else { "Trade".into() } }
        "shed" => "Level 20 with a free party slot and a spare Poke Ball".into(),
        other => title(other),
    };
    let mut add = |x: String| { s.push(' '); s.push_str(&x); };
    if !r.get(6).is_empty() { add(format!("holding a {}", title(r.get(6)))); }
    if !r.get(12).is_empty() { add("with high friendship".into()); }
    if !r.get(14).is_empty() { add(format!("with {} hearts of affection", r.get(14))); }
    if !r.get(13).is_empty() { add("with high Beauty".into()); }
    match r.get(9) { "day" => add("during the day".into()), "night" => add("at night".into()), "dusk" => add("at dusk".into()), _ => {} }
    if !r.get(10).is_empty() { add(format!("knowing {}", title(r.get(10)))); }
    if !r.get(11).is_empty() { add(format!("knowing a {}-type move", title(r.get(11)))); }
    if !r.get(7).is_empty() { add(format!("at {}", title(r.get(7)))); }
    if r.get(19) == "1" || r.get(19).eq_ignore_ascii_case("true") { add("while it rains".into()); }
    let party: u16 = num(r.get(16));
    if party > 0 { add(format!("with {} in the party", name(party))); }
    if !r.get(17).is_empty() { add(format!("with a {}-type in the party", title(r.get(17)))); }
    match r.get(15) { "1" => add("with Attack above Defense".into()), "0" => add("with Attack equal to Defense".into()), "-1" => add("with Attack below Defense".into()), _ => {} }
    match r.get(21) { "1" => add("(female only)".into()), "2" => add("(male only)".into()), _ => {} }
    if r.get(20) == "1" || r.get(20).eq_ignore_ascii_case("true") { add("holding the system upside down".into()); }
    s
}

/// The evolution line around `species` as it was in `game`: species that didn't exist yet left out, each step with
/// the newest rule this game had (all of that one game group's rules, joined with "or"). A step whose rules all need
/// a place outside this game's regions says so (`how` = None). Root first.
pub fn evolution_line(species: u16, game: GameVersion, name: &dyn Fn(u16) -> String) -> Vec<EvoStep> {
    let e = evo();
    let exists = |s: u16| { let g = species_generation(s); g > 0 && g <= game.gen };
    let mut root = species;
    while evolves_from(root) > 0 { root = evolves_from(root); }
    let regions: Vec<u8> = e.regions.iter().filter(|r| r.0 == game.group_order).map(|r| r.1).collect();
    let mut out = Vec::new();
    let mut walk = vec![(root, 0u16)];
    while let Some((s, parent)) = walk.pop() {
        let mut next_parent = parent;
        if exists(s) {
            let how = if parent == 0 { Some(String::new()) } else {
                let usable: Vec<&Rule> = e.rules.iter().filter(|r| r.from == evolves_from(s) && r.to == s && r.group() <= game.group_order).collect();
                let Some(newest) = usable.iter().map(|r| r.group()).max() else { continue };
                let rules: Vec<&&Rule> = usable.iter().filter(|r| r.group() == newest).collect();
                let here = |r: &Rule| r.get(8).is_empty() || regions.contains(&num(r.get(8)));
                if rules.iter().all(|r| !here(r)) { None } else { Some(rules.iter().filter(|r| here(r)).map(|r| wording(r, name)).collect::<Vec<_>>().join(", or ")) }
            };
            out.push(EvoStep { species: s, from: parent, how });
            next_parent = s;
        }
        let mut kids: Vec<u16> = e.species.iter().filter(|(_, v)| v.1 == s).map(|(k, _)| *k).collect();
        kids.sort_unstable_by(|a, b| b.cmp(a));
        for k in kids { walk.push((k, next_parent)); }
    }
    out
}

const ENCOUNTERS_TSV: &str = include_str!("../data/pokedex/encounters.tsv");

/// One place a species is met in the wild (or given) in a version: levels and chance summed per method.
#[derive(Clone, Debug, PartialEq)]
pub struct Encounter { pub place: String, pub method: String, pub conditions: Vec<String>, pub min: u8, pub max: u8, pub chance: u8 }

fn encounter_rows() -> &'static std::collections::HashMap<u16, Vec<Vec<&'static str>>> {
    static E: std::sync::OnceLock<std::collections::HashMap<u16, Vec<Vec<&'static str>>>> = std::sync::OnceLock::new();
    E.get_or_init(|| { let mut m: std::collections::HashMap<u16, Vec<_>> = std::collections::HashMap::new(); for r in rows(ENCOUNTERS_TSV) { m.entry(num(r[0])).or_default().push(r); } m })
}

/// A slug ("mt-moon/1f" -> "Mt Moon (1f)"); the builder's English names pass through.
/// Text order with numbers by value: "Room 2" before "Room 10".
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(s: &str) -> Vec<(bool, String)> {
        let mut v: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let d = c.is_ascii_digit();
            match v.last_mut() { Some((k, p)) if *k == d => p.push(c), _ => v.push((d, c.to_string())) }
        }
        v
    }
    for (x, y) in parts(a).iter().zip(parts(b).iter()) {
        let o = match (x.0 && y.0, x.1.trim_start_matches('0').len().cmp(&y.1.trim_start_matches('0').len())) {
            (true, std::cmp::Ordering::Equal) | (false, _) => x.1.cmp(&y.1),
            (true, o) => o,
        };
        if o != std::cmp::Ordering::Equal { return o; }
    }
    a.len().cmp(&b.len())
}

fn place_title(slug: &str) -> String {
    // The builder writes PokeAPI's English name when it has one; only bare slugs need titling.
    if slug.chars().any(|c| c.is_uppercase()) { return slug.to_string(); }
    match slug.split_once('/') {
        Some((loc, area)) if !area.is_empty() && area != "area" => format!("{} ({})", title(loc), title(area)),
        Some((loc, _)) => title(loc),
        None => title(slug),
    }
}

/// Where `species` is found in `game`, best chance first. Empty when it isn't wild there.
pub fn encounters(species: u16, game: GameVersion) -> Vec<Encounter> {
    let mut out: Vec<Encounter> = encounter_rows().get(&species).map(|v| v.iter().filter(|r| r.get(1) == Some(&game.version)).map(|r| Encounter {
        place: place_title(r[2]), method: title(r[3]), conditions: r[4].split(',').filter(|c| !c.is_empty()).map(title).collect(),
        min: num(r[5]), max: num(r[6]), chance: num(r[7]),
    }).collect()).unwrap_or_default();
    out.sort_by(|a, b| b.chance.cmp(&a.chance).then_with(|| natural(&a.place, &b.place)));
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn rooms_sort_by_number() {
        let mut v = vec!["Lost Cave (Room 10)", "Lost Cave (Room 2)", "Lost Cave (Room 1)", "Lost Cave (Item Rooms)"];
        v.sort_by(|a, b| super::natural(a, b));
        assert_eq!(v, ["Lost Cave (Item Rooms)", "Lost Cave (Room 1)", "Lost Cave (Room 2)", "Lost Cave (Room 10)"]);
    }
    use super::*;
    use crate::game_entry::RomFile;

    #[test]
    fn every_base_game_maps_and_others_do_not() {
        for id in ["red", "blue", "yellow", "gold", "silver", "crystal", "ruby", "sapphire", "emerald", "firered", "leafgreen", "diamond", "pearl",
            "platinum", "heartgold", "soulsilver", "black", "white", "black2", "white2", "x", "y", "omegaruby", "alphasapphire", "sun", "moon", "ultrasun", "ultramoon"] {
            assert!(pokeapi_version(id).is_some(), "{} has no PokeAPI version", id);
        }
        assert_eq!(pokeapi_version("ultramoon").unwrap(), v("ultra-moon", "ultra-sun-ultra-moon", 20, 7));
        assert_eq!(pokeapi_version("black2").unwrap().version, "black-2");
        for id in ["infinitefusion", "infinitefusion2", "firered-unbound", "nope"] { assert!(pokeapi_version(id).is_none()); }
    }

    #[test]
    fn hacks_modified_dumps_and_pc_games_get_the_general_entry() {
        let base = GameEntry { id: "firered".into(), ..Default::default() };
        assert_eq!(for_game(&base).unwrap().version, "firered");
        let hack = GameEntry { id: "firered-unbound".into(), base_id: Some("firered".into()), ..Default::default() };
        assert!(for_game(&hack).is_none());
        let pc = GameEntry { id: "x".into(), pc: Some("custom".into()), ..Default::default() };
        assert!(for_game(&pc).is_none());
        let clean = RomFile { revision: 0, sha1: "a".into(), gen1_ok: true, ..Default::default() };
        let patched = RomFile { revision: 0, sha1: "b".into(), ..Default::default() };
        let modified = GameEntry { id: "firered".into(), roms: vec![clean, patched], chosen: Some(1), ..Default::default() };
        assert!(for_game(&modified).is_none());
        let unmodified = GameEntry { chosen: Some(0), ..modified };
        assert_eq!(for_game(&unmodified).unwrap().version, "firered");
    }

    #[test]
    fn flavor_keys_use_pokeapi_names() {
        assert_eq!(flavor_key(&GameEntry { id: "omegaruby".into(), ..Default::default() }), "omega-ruby");
        assert_eq!(flavor_key(&GameEntry { id: "ultrasun".into(), ..Default::default() }), "ultra-sun");
        assert_eq!(flavor_key(&GameEntry { id: "white2".into(), ..Default::default() }), "white-2");
        assert_eq!(flavor_key(&GameEntry { id: "emerald-imperium-1-3-1".into(), base_id: Some("emerald".into()), ..Default::default() }), "emerald");
        assert_eq!(flavor_key(&GameEntry { id: "infinitefusion".into(), ..Default::default() }), "infinitefusion");
    }

    fn names(v: &[usize]) -> Vec<&'static str> { let mut n: Vec<_> = v.iter().map(|&i| types()[i].0).collect(); n.sort(); n }
    fn chart(species: u16, gen: u8) -> Vec<(u32, Vec<&'static str>)> { defense(&typing(species, gen), gen).into_iter().map(|(m, v)| (m, names(&v))).collect() }

    #[test]
    fn gengar_in_red_gold_and_x() {
        assert_eq!(chart(94, 1), vec![(200, vec!["ghost", "ground", "psychic"]), (50, vec!["grass"]), (25, vec!["poison"]), (0, vec!["fighting", "normal"])]);
        assert_eq!(chart(94, 2), vec![(200, vec!["dark", "ghost", "ground", "psychic"]), (50, vec!["grass"]), (25, vec!["bug", "poison"]), (0, vec!["fighting", "normal"])]);
        assert_eq!(chart(94, 6), vec![(200, vec!["dark", "ghost", "ground", "psychic"]), (50, vec!["fairy", "grass"]), (25, vec!["bug", "poison"]), (0, vec!["fighting", "normal"])]);
    }

    #[test]
    fn past_typings() {
        assert_eq!(names(&typing(35, 1)), vec!["normal"]);
        assert_eq!(names(&typing(35, 6)), vec!["fairy"]);
        assert_eq!(names(&typing(81, 1)), vec!["electric"]);
        assert_eq!(names(&typing(81, 2)), vec!["electric", "steel"]);
        assert_eq!(chart(35, 1), vec![(200, vec!["fighting"]), (0, vec!["ghost"])]);
        assert_eq!(chart(35, 6), vec![(200, vec!["poison", "steel"]), (50, vec!["bug", "dark", "fighting"]), (0, vec!["dragon"])]);
        assert_eq!(chart(81, 1), vec![(200, vec!["ground"]), (50, vec!["electric", "flying"])]);
    }

    #[test]
    fn ghost_on_psychic_changed_after_gen_1() {
        let (g, p) = (type_index("ghost").unwrap(), type_index("psychic").unwrap());
        assert_eq!(efficacy(g, p, 1), 0);
        assert_eq!(efficacy(g, p, 2), 200);
        assert_eq!(types().len(), 18);
    }

    fn line(species: u16, game: &str) -> Vec<(u16, u16, Option<String>)> {
        evolution_line(species, pokeapi_version(game).unwrap(), &|s| format!("#{}", s)).into_iter().map(|s| (s.species, s.from, s.how)).collect()
    }
    fn some(s: &str) -> Option<String> { Some(s.to_string()) }

    #[test]
    fn eevee_by_game() {
        assert_eq!(line(133, "red"), vec![(133, 0, some("")), (134, 133, some("Use a Water Stone")), (135, 133, some("Use a Thunder Stone")), (136, 133, some("Use a Fire Stone"))]);
        let gold = line(133, "gold");
        assert_eq!(gold.len(), 6);
        assert!(gold.contains(&(196, 133, some("Level up with high friendship during the day"))));
        assert!(gold.contains(&(197, 133, some("Level up with high friendship at night"))));
        let sun = line(133, "sun");
        assert!(sun.contains(&(470, 133, some("Level up at Lush Jungle"))));
        assert!(sun.contains(&(471, 133, some("Level up at Mount Lanakila"))));
        assert!(sun.contains(&(700, 133, some("Level up with 2 hearts of affection knowing a Fairy-type move"))));
        let hg = line(133, "heartgold");
        assert!(hg.contains(&(470, 133, None)) && hg.contains(&(471, 133, None)));
        assert!(!hg.iter().any(|s| s.0 == 700));
    }

    #[test]
    fn pikachu_by_game() {
        assert_eq!(line(25, "red"), vec![(25, 0, some("")), (26, 25, some("Use a Thunder Stone"))]);
        assert_eq!(line(25, "crystal"), vec![(172, 0, some("")), (25, 172, some("Level up with high friendship")), (26, 25, some("Use a Thunder Stone"))]);
        assert_eq!(line(26, "sun").last().unwrap().2, some("Use a Thunder Stone"));
    }

    #[test]
    fn titles() { assert_eq!(title("sinnoh-route-217"), "Sinnoh Route 217"); assert_eq!(title("water-stone"), "Water Stone"); }

    #[test]
    fn where_to_catch() {
        let red = encounters(16, pokeapi_version("red").unwrap());
        assert_eq!(red.iter().map(|e| e.place.clone()).collect::<std::collections::BTreeSet<_>>().len(), 14);
        assert!(encounters(16, pokeapi_version("emerald").unwrap()).is_empty());
        let zig = encounters(263, pokeapi_version("emerald").unwrap());
        assert!(zig.iter().any(|e| e.place == "Route 101" && e.method == "Walk" && e.min == 2 && e.max == 3));
        let eevee = encounters(133, pokeapi_version("gold").unwrap());
        assert!(eevee.iter().any(|e| e.place == "Goldenrod City (Bill's House)" && e.method == "Gift"));
        assert!(encounters(93, pokeapi_version("red").unwrap()).iter().any(|e| e.place == "Pokémon Tower (3F)"));
        assert!(zig.windows(2).all(|w| w[0].chance >= w[1].chance));
        assert!(!encounters(731, pokeapi_version("ultramoon").unwrap()).is_empty());
        assert!(!encounters(504, pokeapi_version("black2").unwrap()).is_empty());
    }
}
