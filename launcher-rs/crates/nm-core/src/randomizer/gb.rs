//! Randomized runs of the games Gen1Recomp plays: a seeded plan, keyed by national dex number, written as a small
//! Gen1Recomp mod (API 3). The mod swaps species through the engine's own hooks and patches types and evolutions
//! through its registries; it never touches the ROM or a save.

use super::{fnv, seed_text, Options, Rng, Wild};
use crate::dex_data;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Bump when the same seed and options would give a different mod.
pub const VERSION: u32 = 1;
/// Maps share swaps by a hash of their id: this many separate swaps in "each area its own".
pub const AREA_SETS: usize = 64;

/// Gen1Recomp's version id -> generation.
pub fn generation_of(version: &str) -> Option<u8> {
    match version {
        "red" | "blue" | "yellow" => Some(1),
        "gold" | "silver" | "crystal" => Some(2),
        "ruby" | "sapphire" | "firered" | "leafgreen" | "emerald" => Some(3),
        _ => None,
    }
}
pub fn max_dex(generation: u8) -> u16 { match generation { 1 => 151, 2 => 251, _ => 386 } }

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub version: String,
    pub generation: u8,
    pub max: u16,
    pub seed: u64,
    /// Index = dex number (0 unused); each value is the species it becomes.
    pub wild: Vec<Vec<u16>>,
    pub trainers: Option<Vec<u16>>,
    pub gifts: Option<Vec<u16>>,
    pub types: BTreeMap<u16, Vec<&'static str>>,
    pub evolutions: BTreeMap<u16, Vec<u16>>,
}

fn legendary(d: u16) -> bool { dex_data::rarity(d).1 }
/// Who can be picked: every species of the generation, legendaries only when let in.
fn pool(max: u16, legends: bool) -> Vec<u16> { (1..=max).filter(|d| legends || !legendary(*d)).collect() }

/// A one-to-one swap over the pool; species outside it stay themselves.
fn swap(max: u16, pool: &[u16], rng: &mut Rng) -> Vec<u16> {
    let mut to = pool.to_vec();
    for i in (1..to.len()).rev() { to.swap(i, rng.below(i + 1)); }
    let mut map: Vec<u16> = (0..=max).collect();
    for (from, t) in pool.iter().zip(to) { map[*from as usize] = t; }
    map
}

/// The first species of its line within this generation (Pikachu stays the root in Gen 1).
pub fn family_root(d: u16, max: u16) -> u16 {
    let mut r = d;
    for _ in 0..4 {
        let up = dex_data::evolves_from(r);
        if up == 0 || up > max { break; }
        r = up;
    }
    r
}

/// Battle types this generation has, as Gen1Recomp's canonical ids.
pub fn type_ids(generation: u8) -> Vec<&'static str> {
    dex_data::types().iter().take(18).filter(|(_, since)| *since >= 1 && *since <= generation).map(|(n, _)| type_id(n)).collect()
}
fn type_id(name: &str) -> &'static str {
    match name {
        "normal" => "NORMAL", "fighting" => "FIGHTING", "flying" => "FLYING", "poison" => "POISON", "ground" => "GROUND",
        "rock" => "ROCK", "bug" => "BUG", "ghost" => "GHOST", "steel" => "STEEL", "fire" => "FIRE", "water" => "WATER",
        "grass" => "GRASS", "electric" => "ELECTRIC", "psychic" => "PSYCHIC_TYPE", "ice" => "ICE", "dragon" => "DRAGON",
        "dark" => "DARK", _ => "FAIRY",
    }
}

pub fn plan(version: &str, opts: &Options, seed: u64) -> Result<Plan, String> {
    let generation = generation_of(version).ok_or_else(|| format!("{} can't be randomized.", version))?;
    if !any(opts) { return Err("Turn on at least one thing to randomize.".into()); }
    let max = max_dex(generation);
    let pool = pool(max, opts.legends);
    let wild = match opts.wild {
        Wild::Off => Vec::new(),
        Wild::Global => vec![swap(max, &pool, &mut Rng::for_part(seed, "gb-wild"))],
        Wild::PerArea => (0..AREA_SETS).map(|i| swap(max, &pool, &mut Rng::for_part(seed, &format!("gb-wild-{}", i)))).collect(),
    };
    let trainers = opts.trainers.then(|| swap(max, &pool, &mut Rng::for_part(seed, "gb-trainers")));
    let gifts = opts.starters.then(|| swap(max, &pool, &mut Rng::for_part(seed, "gb-gifts")));
    let mut types = BTreeMap::new();
    if opts.types {
        let ids = type_ids(generation);
        let mut rng = Rng::for_part(seed, "gb-types");
        let mut by_root: BTreeMap<u16, Vec<&'static str>> = BTreeMap::new();
        for d in 1..=max {
            let root = family_root(d, max);
            let new = by_root.entry(root).or_insert_with(|| {
                // One type stays one type, two stay two.
                let two = dex_data::typing(root, generation).len() > 1;
                let a = rng.below(ids.len());
                let mut list = vec![ids[a]];
                if two { list.push(ids[(a + 1 + rng.below(ids.len() - 1)) % ids.len()]); }
                list
            }).clone();
            types.insert(d, new);
        }
    }
    let mut evolutions = BTreeMap::new();
    if opts.evolutions {
        let mut rng = Rng::for_part(seed, "gb-evolutions");
        for d in 1..=max {
            let n = dex_data::evolves_into(d).into_iter().filter(|x| *x <= max).count();
            if n == 0 { continue; }
            let mut picks: Vec<u16> = Vec::new();
            while picks.len() < n {
                let p = pool[rng.below(pool.len())];
                if p != d && !picks.contains(&p) { picks.push(p); }
            }
            evolutions.insert(d, picks);
        }
    }
    Ok(Plan { version: version.to_string(), generation, max, seed, wild, trainers, gifts, types, evolutions })
}

/// What a Game Boy run can change: statics and abilities aren't, and picks are never matched by strength.
pub fn any(o: &Options) -> bool { o.wild != Wild::Off || o.trainers || o.starters || o.types || o.evolutions }

/// The mod's id: one per game, as only the save in use is ever laid in.
pub fn mod_id(version: &str) -> String { format!("nativemons-random-{}", version) }

pub fn manifest(p: &Plan) -> String {
    let v = serde_json::json!({
        "id": mod_id(&p.version),
        "name": "nativeMons randomized run",
        "version": "1.0.0",
        "api": 3,
        "entry": "main.lua",
        "profile": "content",
        "category": "GAMEPLAY",
        "games": [p.version],
        "priority": 1000,
        "description": format!("Seed {}. nativeMons lays this in only while its randomized run plays.", seed_text(p.seed)),
    });
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

fn list(map: &[u16]) -> String { map.iter().skip(1).map(|x| x.to_string()).collect::<Vec<_>>().join(",") }

/// main.lua: the plan as data, then the code that applies it.
pub fn main_lua(p: &Plan) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "-- nativeMons randomized run, seed {} (randomizer {}). Made by the launcher.", seed_text(p.seed), VERSION);
    let _ = writeln!(s, "local R = {{");
    let _ = writeln!(s, "  version = \"{}\", generation = {}, max = {}, seed = \"{}\",", p.version, p.generation, p.max, seed_text(p.seed));
    if p.wild.is_empty() { s.push_str("  wild = false,\n"); } else {
        s.push_str("  wild = {\n");
        for m in &p.wild { let _ = writeln!(s, "    \"{}\",", list(m)); }
        s.push_str("  },\n");
    }
    for (name, m) in [("trainers", &p.trainers), ("gifts", &p.gifts)] {
        match m { Some(m) => { let _ = writeln!(s, "  {} = \"{}\",", name, list(m)); } None => { let _ = writeln!(s, "  {} = false,", name); } }
    }
    if p.types.is_empty() { s.push_str("  types = false,\n"); } else {
        s.push_str("  types = {\n");
        for (d, t) in &p.types { let _ = writeln!(s, "    [{}] = {{ {} }},", d, t.iter().map(|x| format!("\"{}\"", x)).collect::<Vec<_>>().join(", ")); }
        s.push_str("  },\n");
    }
    if p.evolutions.is_empty() { s.push_str("  evolutions = false,\n"); } else {
        s.push_str("  evolutions = {\n");
        for (d, t) in &p.evolutions { let _ = writeln!(s, "    [{}] = {{ {} }},", d, t.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")); }
        s.push_str("  },\n");
    }
    s.push_str("}\n");
    s.push_str(APPLY_LUA);
    s
}

/// One line per thing changed, for the run's record.
pub fn summary(p: &Plan) -> Vec<String> {
    let moved = |m: &[u16]| m.iter().enumerate().skip(1).filter(|(i, x)| *i as u16 != **x).count();
    let mut out = Vec::new();
    match p.wild.len() {
        0 => {}
        1 => out.push(format!("Wild Pokemon: {} of {} swapped, the same everywhere", moved(&p.wild[0]), p.max)),
        n => out.push(format!("Wild Pokemon: {} sets of swaps, picked by area", n)),
    }
    if let Some(m) = &p.trainers { out.push(format!("Trainers' Pokemon: {} of {} swapped", moved(m), p.max)); }
    if let Some(m) = &p.gifts { out.push(format!("Starters and gifts: {} of {} swapped", moved(m), p.max)); }
    if !p.types.is_empty() { out.push(format!("Types: new for {} Pokemon", p.types.len())); }
    if !p.evolutions.is_empty() { out.push(format!("Evolutions: {} Pokemon evolve into others", p.evolutions.len())); }
    out
}

/// A fingerprint of the mod's text, so a run's record shows it was made the same way.
pub fn fingerprint(p: &Plan) -> String { format!("{:016x}", fnv(main_lua(p).as_bytes())) }

const APPLY_LUA: &str = r#"
local function decode(text)
  if not text then return false end
  local map, i = {}, 0
  for n in text:gmatch("%d+") do i = i + 1; map[i] = tonumber(n) end
  return map
end
local wild = {}
for i, text in ipairs(R.wild or {}) do wild[i] = decode(text) end
local trainers, gifts = decode(R.trainers), decode(R.gifts)

return function(mod)
  local pokemon = mod.content.pokemon
  local function warn(text)
    if mod.log and mod.log.warn then pcall(mod.log.warn, mod.log, "%s", tostring(text)) end
  end
  local byDex, dexOf, typesSeen = {}, {}, {}
  for id, rec in pokemon:each() do
    local d = tonumber(rec.dex)
    if d and d >= 1 and d <= R.max and d % 1 == 0 then
      if byDex[d] == nil then byDex[d] = id end
      dexOf[id] = d
    end
    for _, t in ipairs(rec.types or {}) do typesSeen[t] = true end
  end
  for alias, id in pairs({ FARFETCH_D = "FARFETCHD", MR__MIME = "MR_MIME" }) do
    if dexOf[id] and dexOf[alias] == nil then dexOf[alias] = dexOf[id] end
  end
  local function swap(map, species)
    if not map or species == nil then return species end
    local d = dexOf[species]
    local to = d and map[d]
    return (to and byDex[to]) or species
  end
  local function hash(text)
    local h = 7
    for i = 1, #text do h = (h * 31 + text:byte(i)) % 2147483647 end
    return h
  end
  local function wildMap(mapId)
    if #wild == 1 then return wild[1] end
    return wild[hash(tostring(mapId)) % #wild + 1]
  end
  local function hook(name, fn)
    if mod:supports("hooks", name) then mod.hooks:wrap(name, fn) end
  end

  if #wild > 0 then
    -- Every value the chain returns goes back up; only the encounter's species changes.
    local function remap(mapId, enc, ...)
      if type(enc) == "table" and enc.species ~= nil then enc.species = swap(wildMap(mapId), enc.species) end
      return enc, ...
    end
    hook("encounter.species", function(nxt, enc, ctx, ...)
      return remap(type(ctx) == "table" and ctx.mapId or nil, nxt(enc, ctx, ...))
    end)
    hook("encounter.fishing", function(nxt, rod, mapId, pool, ...)
      return remap(mapId, nxt(rod, mapId, pool, ...))
    end)
    local function reweigh(map, out, ...)
      if type(out) ~= "table" then return out, ... end
      local moved = {}
      for species, weight in pairs(out) do
        local to = swap(map, species)
        if type(weight) == "number" and type(moved[to]) == "number" then moved[to] = moved[to] + weight
        else moved[to] = weight end
      end
      return moved, ...
    end
    hook("encounter.table", function(nxt, dist, ctx, ...)
      return reweigh(wildMap(type(ctx) == "table" and ctx.mapId or nil), nxt(dist, ctx, ...))
    end)
  end

  if trainers then
    local function reteam(out, ...)
      if type(out) == "table" then
        for _, mon in ipairs(out) do
          if type(mon) == "table" and mon.species ~= nil then mon.species = swap(trainers, mon.species) end
        end
      end
      return out, ...
    end
    hook("trainer.party", function(nxt, class, index, party, ...)
      return reteam(nxt(class, index, party, ...))
    end)
  end

  if gifts then
    mod.events:on("pokemon.before_give", function(gift)
      if type(gift) ~= "table" or gift.isEgg then return end
      -- A trainer's gift (Kenya, Shuckie) and Yellow's partner Pikachu stay: their stories check for them.
      if type(gift.nickname) == "string" and gift.nickname ~= "" then return end
      if R.version == "yellow" and gift.species == "PIKACHU" then return end
      gift.species = swap(gifts, gift.species)
    end)
  end

  local refused = 0
  local function patch(id, value)
    local ok, res, why = pcall(pokemon.patch, pokemon, id, value)
    if not ok or res == nil then
      refused = refused + 1
      warn(ok and why or res)
    end
  end

  if R.types then
    for d, list in pairs(R.types) do
      local id = byDex[d]
      local rec = id and pokemon:get(id)
      local known = rec ~= nil
      for _, t in ipairs(list) do if not typesSeen[t] then known = false end end
      if known then
        local out = { list[1], list[2] or list[1] }
        if out[1] == out[2] and #(rec.types or {}) < 2 then out = { list[1] } end
        patch(id, { types = out })
      end
    end
  end

  if R.evolutions then
    local FIELDS = { "method", "species", "level", "item", "time", "comparison", "param" }
    for d, picks in pairs(R.evolutions) do
      local id = byDex[d]
      local rec = id and pokemon:get(id)
      if rec and type(rec.evolutions) == "table" and #rec.evolutions > 0 then
        local list = {}
        for i, row in ipairs(rec.evolutions) do
          local copy = {}
          for _, k in ipairs(FIELDS) do copy[k] = row[k] end
          local to = byDex[picks[(i - 1) % #picks + 1]]
          if to then copy.species = to end
          list[i] = copy
        end
        patch(id, { evolutions = list })
      end
    end
  end
  if refused > 0 then warn(refused .. " randomized changes were refused") end
end
"#;

#[cfg(test)]
mod tests {
    use super::*;
    fn all_on() -> Options { Options { wild: Wild::PerArea, trainers: true, starters: true, statics: false, types: true, abilities: false, evolutions: true, similar: false, legends: false } }
    fn is_swap(m: &[u16], max: u16) -> bool {
        let mut seen = vec![false; max as usize + 1];
        m.len() == max as usize + 1 && m[0] == 0 && m.iter().skip(1).all(|x| *x >= 1 && *x <= max && !std::mem::replace(&mut seen[*x as usize], true))
    }

    #[test]
    fn same_seed_same_mod() {
        let a = plan("red", &all_on(), 0xABCDE).unwrap();
        let b = plan("red", &all_on(), 0xABCDE).unwrap();
        assert_eq!(a, b);
        assert_eq!(main_lua(&a), main_lua(&b));
        assert_eq!(fingerprint(&a), fingerprint(&b));
        assert_ne!(main_lua(&a), main_lua(&plan("red", &all_on(), 0xABCDF).unwrap()));
    }
    #[test]
    fn categories_draw_apart() {
        // Turning types on leaves the wild picks as they were.
        let mut o = all_on();
        let a = plan("gold", &o, 7).unwrap();
        o.types = false;
        let b = plan("gold", &o, 7).unwrap();
        assert_eq!(a.wild, b.wild);
        assert_eq!(a.trainers, b.trainers);
        assert!(b.types.is_empty());
    }
    #[test]
    fn ids_stay_in_each_generation() {
        for (v, max) in [("red", 151), ("yellow", 151), ("crystal", 251), ("ruby", 386), ("firered", 386), ("emerald", 386)] {
            let p = plan(v, &all_on(), 42).unwrap();
            assert_eq!(p.max, max);
            assert_eq!(p.wild.len(), AREA_SETS);
            for m in p.wild.iter().chain(p.trainers.iter()).chain(p.gifts.iter()) { assert!(is_swap(m, max), "{}", v); }
            let types = type_ids(p.generation);
            for (d, t) in &p.types {
                assert!(*d >= 1 && *d <= max);
                assert!(!t.is_empty() && t.len() <= 2 && t.iter().all(|x| types.contains(x)), "{} {} {:?}", v, d, t);
                if t.len() == 2 { assert_ne!(t[0], t[1]); }
            }
            for (d, to) in &p.evolutions { assert!(to.iter().all(|x| *x != *d && *x >= 1 && *x <= max)); }
        }
    }
    #[test]
    fn types_per_generation() {
        assert_eq!(type_ids(1).len(), 15);
        assert!(!type_ids(1).contains(&"DARK") && !type_ids(1).contains(&"STEEL"));
        assert_eq!(type_ids(2).len(), 17);
        assert_eq!(type_ids(3), type_ids(2));
        assert!(type_ids(3).contains(&"PSYCHIC_TYPE") && !type_ids(3).contains(&"FAIRY"));
    }
    #[test]
    fn families_share_types_and_keep_their_count() {
        let p = plan("red", &all_on(), 99).unwrap();
        assert_eq!(p.types[&1], p.types[&2]);
        assert_eq!(p.types[&2], p.types[&3]);
        assert_eq!(p.types[&25], p.types[&26]);
        // Bulbasaur has two types, Charmander one.
        assert_eq!(p.types[&1].len(), 2);
        assert_eq!(p.types[&4].len(), 1);
        assert_eq!(family_root(26, 151), 25);
        assert_eq!(family_root(26, 251), 172);
    }
    #[test]
    fn legendaries_stay_out_unless_let_in() {
        let p = plan("red", &all_on(), 5).unwrap();
        for m in p.wild.iter().chain(p.trainers.iter()) {
            for d in [144u16, 145, 146, 150, 151] { assert_eq!(m[d as usize], d); }
            assert!(m.iter().enumerate().all(|(i, x)| i as u16 == *x || !legendary(*x)));
        }
        let mut o = all_on();
        o.legends = true;
        let q = plan("red", &o, 5).unwrap();
        assert!(q.wild.iter().any(|m| [144usize, 145, 146, 150, 151].iter().any(|d| m[*d] != *d as u16)));
    }
    #[test]
    fn evolutions_cover_each_branch() {
        let p = plan("ruby", &all_on(), 3).unwrap();
        assert_eq!(p.evolutions[&133].len(), 5);
        assert_eq!(p.evolutions[&265].len(), 2);
        assert!(!p.evolutions.contains_key(&3));
        assert_eq!(plan("red", &all_on(), 3).unwrap().evolutions[&133].len(), 3);
    }
    #[test]
    fn global_wild_is_one_swap() {
        let mut o = all_on();
        o.wild = Wild::Global;
        assert_eq!(plan("blue", &o, 1).unwrap().wild.len(), 1);
        o.wild = Wild::Off;
        assert!(plan("blue", &o, 1).unwrap().wild.is_empty());
    }
    #[test]
    fn nothing_on_is_refused() {
        let o = Options { wild: Wild::Off, trainers: false, starters: false, statics: true, types: false, abilities: true, evolutions: false, similar: true, legends: true };
        assert!(plan("red", &o, 1).is_err());
        assert!(plan("platinum", &all_on(), 1).is_err());
        assert_eq!(generation_of("crystal"), Some(2));
    }
    #[test]
    fn manifest_is_an_api3_mod_for_one_game() {
        let p = plan("leafgreen", &all_on(), 0x1234).unwrap();
        let v: serde_json::Value = serde_json::from_str(&manifest(&p)).unwrap();
        assert_eq!(v["id"], "nativemons-random-leafgreen");
        assert!(v["id"].as_str().unwrap().chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(v["api"], 3);
        assert_eq!(v["entry"], "main.lua");
        assert_eq!(v["profile"], "content");
        assert_eq!(v["games"], serde_json::json!(["leafgreen"]));
        for k in ["name", "version"] { assert!(!v[k].as_str().unwrap().is_empty()); }
    }
    /// NM_GB_MOD_OUT=<folder>: writes one mod per game there, for loading in Gen1Recomp's own mod test harness.
    #[test]
    fn writes_mods_for_checking() {
        let Ok(out) = std::env::var("NM_GB_MOD_OUT") else { return };
        let mut o = all_on();
        for v in ["red", "yellow", "gold", "crystal", "firered", "emerald"] {
            let p = plan(v, &o, 0x5EED).unwrap();
            let d = std::path::Path::new(&out).join(mod_id(v));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("manifest.json"), manifest(&p)).unwrap();
            std::fs::write(d.join("main.lua"), main_lua(&p)).unwrap();
            o.wild = if o.wild == Wild::PerArea { Wild::Global } else { Wild::PerArea };
        }
    }
    #[test]
    fn lua_holds_the_plan() {
        let mut o = all_on();
        o.types = false;
        let p = plan("red", &o, 0xBEEF).unwrap();
        let lua = main_lua(&p);
        assert!(lua.contains("version = \"red\", generation = 1, max = 151, seed = \"000000BEEF\""));
        assert!(lua.contains("types = false,"));
        assert!(lua.contains(&format!("trainers = \"{}\",", list(p.trainers.as_ref().unwrap()))));
        assert_eq!(lua.matches("\n    \"").count(), AREA_SETS);
        assert!(lua.contains("return function(mod)"));
        // Brackets and quotes balance outside the long string, so it reads as one chunk.
        assert_eq!(lua.matches('{').count(), lua.matches('}').count());
        assert_eq!(lua.matches('(').count(), lua.matches(')').count());
        assert_eq!(lua.matches('"').count() % 2, 0);
        assert!(summary(&p).iter().any(|l| l.starts_with("Wild Pokemon: 64 sets")));
    }
}
