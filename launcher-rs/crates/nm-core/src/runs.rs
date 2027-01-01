//! Nuzlocke runs: one record per game (state\runs\<game id>\run.json) with its rules, encounters and graveyard.
//! Saves are only read, from copies, through mon-bridge's `overlay` and `list`; what they show becomes proposals the
//! player confirms. Rules are advice unless the player turns blocking on, and then only Play is refused, and only
//! for breaks the launcher saw itself.

use crate::config;
use crate::game_entry::GameEntry;
use crate::overlay::name_key;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Each rule's key, name and what it asks.
pub const RULES: [(&str, &str, &str); 8] = [
    ("first", "First encounter only", "Only the first Pokemon met in each area may be caught."),
    ("dead", "Fainted means dead", "A Pokemon that faints is dead and leaves the party for good."),
    ("nicknames", "Nicknames", "Every catch gets a nickname."),
    ("dupes", "Dupes clause", "A first encounter from a family you already caught may be skipped: the area stays open."),
    ("shiny", "Shiny clause", "A shiny may always be caught, whatever the area's encounter."),
    ("caps", "Level caps", "No party Pokemon above the level cap you set."),
    ("items", "No items in battle", "No healing or other items during battles."),
    ("set", "Set battle style", "Battle style on Set: no free switch after a faint."),
];
pub const CLASSIC: [&str; 5] = ["first", "dead", "nicknames", "dupes", "shiny"];
pub const HARDCORE: [&str; 8] = ["first", "dead", "nicknames", "dupes", "shiny", "caps", "items", "set"];
pub fn rule_name(key: &str) -> &'static str { RULES.iter().find(|r| r.0 == key).map_or("Rule", |r| r.1) }
/// Whether the launcher can see this rule broken in a save; the others are the player's own to keep.
pub fn checked(key: &str) -> bool { matches!(key, "first" | "dead" | "nicknames" | "caps") }

/// One Pokemon as a save read shows it. `max_hp` 0: the save keeps no HP for it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mon { pub species: i32, pub name: String, pub nick: String, pub level: i32, pub shiny: bool, pub hp: i32, pub max_hp: i32, pub party: bool }
impl Mon {
    pub fn shown(&self) -> &str { if self.nick.is_empty() { &self.name } else { &self.nick } }
}
/// A Pokemon's mark between reads: its family and nickname, which evolving keeps.
pub fn sig(m: &Mon, family: &dyn Fn(i32) -> i32) -> String { format!("{}:{}", family(m.species), name_key(&m.nick)) }

/// fate: "alive", "dead" or "missed" (met, not caught). A dupe skipped under the dupes clause leaves its area open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Encounter { pub area: String, pub species: i32, pub name: String, pub nick: String, pub level: i32, pub shiny: bool, pub fate: String, pub dupe: bool, pub at: i64 }
impl Encounter {
    pub fn shown(&self) -> String { if self.nick.is_empty() { self.name.clone() } else { format!("{} ({})", self.nick, self.name) } }
    fn sig(&self, family: &dyn Fn(i32) -> i32) -> String { format!("{}:{}", family(self.species), name_key(&self.nick)) }
    fn caught(&self) -> bool { self.fate != "missed" }
}
/// kind: "catch" (a Pokemon the save shows that the run doesn't know) or "fainted" (in the party at 0 HP).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proposal { pub kind: String, pub mon: Mon }
/// A rule break: `key` names what it is about, so a read that still sees it doesn't add it twice.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Break { pub key: String, pub rule: String, pub text: String, pub settled: bool }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub game_id: String,
    /// "solo". A linked run (Soul Link) would pair encounters by area across records.
    pub mode: String,
    pub preset: String,
    pub rules: BTreeSet<String>,
    pub block: bool,
    /// The level cap; 0 when none is set.
    pub cap: i32,
    pub started: i64,
    pub finished: Option<i64>,
    /// "won" or "lost" once finished.
    pub outcome: String,
    /// The save the run is on (save_sets), and the engine it plays with: other ones aren't read.
    pub save_set: String,
    pub engine: String,
    pub encounters: Vec<Encounter>,
    pub pending: Vec<Proposal>,
    pub breaks: Vec<Break>,
    /// Marks of every Pokemon in the save at the last read; None before the first one.
    pub seen: Option<Vec<String>>,
    pub seen_boxes: bool,
}

fn now() -> i64 { chrono::Utc::now().timestamp() }

impl Run {
    pub fn new(game_id: &str, preset: &str, save_set: &str, engine: &str) -> Run {
        let rules = if preset == "hardcore" { &HARDCORE[..] } else { &CLASSIC[..] };
        Run { game_id: game_id.into(), mode: "solo".into(), preset: preset.into(), rules: rules.iter().map(|s| s.to_string()).collect(), save_set: save_set.into(), engine: engine.into(), started: now(), ..Run::default() }
    }
    pub fn active(&self) -> bool { self.finished.is_none() }
    pub fn has(&self, rule: &str) -> bool { self.rules.contains(rule) }
    pub fn preset_name(&self) -> &'static str {
        let is = |l: &[&str]| self.rules.len() == l.len() && l.iter().all(|r| self.rules.contains(*r));
        if is(&CLASSIC) { "Classic" } else if is(&HARDCORE) { "Hardcore" } else { "Custom" }
    }
    pub fn toggle(&mut self, rule: &str) { if !self.rules.remove(rule) { self.rules.insert(rule.to_string()); } }
    pub fn alive(&self) -> Vec<&Encounter> { self.encounters.iter().filter(|e| e.fate == "alive").collect() }
    pub fn dead(&self) -> Vec<&Encounter> { self.encounters.iter().filter(|e| e.fate == "dead").collect() }
    pub fn open_breaks(&self) -> Vec<&Break> { self.breaks.iter().filter(|b| !b.settled).collect() }
    /// "Classic, 8 encounters: 5 alive, 2 dead, 1 missed".
    pub fn summary(&self) -> String {
        let n = self.encounters.len();
        let missed = self.encounters.iter().filter(|e| e.fate == "missed").count();
        let mut s = format!("{}, {} encounter{}", self.preset_name(), n, if n == 1 { "" } else { "s" });
        if n > 0 { s += &format!(": {} alive, {} dead", self.alive().len(), self.dead().len()); if missed > 0 { s += &format!(", {} missed", missed); } }
        s
    }
    /// Areas that have used their encounter. A dupe skipped leaves its area open.
    pub fn used_areas(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for e in self.encounters.iter().filter(|e| !e.dupe) { if !out.iter().any(|a| a.eq_ignore_ascii_case(&e.area)) { out.push(e.area.clone()); } }
        out
    }
    fn area_used(&self, area: &str) -> bool { self.encounters.iter().any(|e| !e.dupe && e.area.trim().eq_ignore_ascii_case(area.trim())) }
    /// Whether a species' family was already caught in this run (for the dupes clause).
    pub fn family_caught(&self, species: i32, family: &dyn Fn(i32) -> i32) -> bool { self.encounters.iter().any(|e| e.caught() && family(e.species) == family(species)) }

    /// A Pokemon the player met and didn't catch, or skipped as a dupe.
    pub fn add_missed(&mut self, area: &str, name: &str, species: i32, dupe: bool) {
        self.encounters.push(Encounter { area: area.trim().into(), species, name: name.trim().into(), fate: "missed".into(), dupe: dupe && self.has("dupes"), at: now(), ..Encounter::default() });
    }
    /// A proposed catch filed under an area. A second catch in an area breaks the first-encounter rule, unless the
    /// shiny clause covers it.
    pub fn assign_catch(&mut self, at: usize, area: &str) -> Option<Break> {
        if at >= self.pending.len() || self.pending[at].kind != "catch" { return None; }
        let m = self.pending.remove(at).mon;
        let area = area.trim().to_string();
        let exempt = m.shiny && self.has("shiny");
        let br = if self.has("first") && !exempt && self.area_used(&area) {
            Some(Break { key: format!("area:{}:{}", area.to_lowercase(), self.encounters.len()), rule: "first".into(), text: format!("A second catch on {}: {}.", area, m.shown()), settled: false })
        } else { None };
        self.encounters.push(Encounter { area, species: m.species, name: m.name, nick: m.nick, level: m.level, shiny: m.shiny, fate: "alive".into(), dupe: false, at: now() });
        if let Some(b) = &br { self.breaks.push(b.clone()); }
        br
    }
    /// Not a catch (a gift, a trade, a Pokemon from before the run): forgotten.
    pub fn dismiss(&mut self, at: usize) { if at < self.pending.len() { self.pending.remove(at); } }
    /// A fainted Pokemon confirmed dead: its encounter goes to the graveyard, or a new entry when the run hadn't
    /// filed it.
    pub fn confirm_dead(&mut self, at: usize, family: &dyn Fn(i32) -> i32) {
        if at >= self.pending.len() || self.pending[at].kind != "fainted" { return; }
        let m = self.pending.remove(at).mon;
        let s = sig(&m, family);
        match self.encounters.iter_mut().find(|e| e.fate == "alive" && e.sig(family) == s) {
            Some(e) => e.fate = "dead".into(),
            None => self.encounters.push(Encounter { area: "Before the run".into(), species: m.species, name: m.name, nick: m.nick, level: m.level, shiny: m.shiny, fate: "dead".into(), dupe: true, at: now() }),
        }
    }
    pub fn set_fate(&mut self, at: usize, fate: &str) { if let Some(e) = self.encounters.get_mut(at) { e.fate = fate.into(); } }
    pub fn settle(&mut self, at: usize) { if let Some(b) = self.breaks.get_mut(at) { b.settled = true; } }
    pub fn finish(&mut self, outcome: &str) { self.finished = Some(now()); self.outcome = outcome.into(); self.pending.clear(); }

    /// What a save read shows, against the last one: new Pokemon proposed as catches, party Pokemon at 0 HP proposed as
    /// dead, and the rule breaks the save shows now. The first read only notes what was there before the run.
    /// Returns how many new things there are for the player.
    pub fn reconcile(&mut self, mons: &[Mon], boxes: bool, family: &dyn Fn(i32) -> i32) -> usize {
        let mons: Vec<&Mon> = mons.iter().filter(|m| m.species > 0 || !m.name.eq_ignore_ascii_case("egg")).collect();
        let now_sigs: Vec<String> = mons.iter().map(|m| sig(m, family)).collect();
        let mut news = 0;
        // A read without the boxes can't be compared with one that had them: catches wait for a like read.
        if let Some(prev) = self.seen.clone().filter(|s| s.is_empty() || self.seen_boxes == boxes) {
            let mut left = prev.clone();
            let mut added: Vec<&Mon> = Vec::new();
            for (m, s) in mons.iter().zip(&now_sigs) {
                match left.iter().position(|x| x == s) { Some(i) => { left.remove(i); } None => added.push(m) }
            }
            for m in added {
                // A nickname given, or changed: the same family gone from the last read is this one.
                let fam = family(m.species);
                if let Some(i) = left.iter().position(|x| x.split(':').next() == Some(fam.to_string().as_str())) {
                    let old = left.remove(i);
                    if let Some(e) = self.encounters.iter_mut().find(|e| e.caught() && e.sig(family) == old) { e.nick = m.nick.clone(); e.species = m.species; e.name = m.name.clone(); }
                    continue;
                }
                if self.pending.iter().any(|p| p.kind == "catch" && sig(&p.mon, family) == sig(m, family)) { continue; }
                self.pending.push(Proposal { kind: "catch".into(), mon: (*m).clone() });
                news += 1;
            }
        }
        if self.seen.as_ref().is_none_or(|s| s.is_empty()) || self.seen_boxes == boxes {
            self.seen = Some(now_sigs);
            self.seen_boxes = boxes;
        }
        if self.has("dead") {
            for m in mons.iter().filter(|m| m.party && m.max_hp > 0 && m.hp == 0) {
                let s = sig(m, family);
                if self.pending.iter().any(|p| p.kind == "fainted" && sig(&p.mon, family) == s) { continue; }
                if self.encounters.iter().any(|e| e.fate == "dead" && e.sig(family) == s) { continue; }
                self.pending.push(Proposal { kind: "fainted".into(), mon: (*m).clone() });
                news += 1;
            }
        }
        news + self.check(&mons, family)
    }

    /// The breaks a save shows: a dead Pokemon in the party, a catch without a nickname, a party Pokemon over the cap.
    /// They replace the last read's; one the player settled stays settled while it still shows. Returns the new ones.
    fn check(&mut self, mons: &[&Mon], family: &dyn Fn(i32) -> i32) -> usize {
        let mut found: Vec<Break> = Vec::new();
        for m in mons {
            let s = sig(m, family);
            let enc = self.encounters.iter().find(|e| e.caught() && e.sig(family) == s);
            if self.has("dead") && m.party && enc.is_some_and(|e| e.fate == "dead") {
                found.push(Break { key: format!("dead:{}", s), rule: "dead".into(), text: format!("{} is dead but still in your party.", m.shown()), settled: false });
            }
            if self.has("nicknames") && m.nick.is_empty() && enc.is_some_and(|e| e.fate == "alive" && e.area != "Before the run") {
                found.push(Break { key: format!("nick:{}", s), rule: "nicknames".into(), text: format!("{} has no nickname.", m.name), settled: false });
            }
            if self.has("caps") && self.cap > 0 && m.party && m.level > self.cap {
                found.push(Break { key: format!("cap:{}", s), rule: "caps".into(), text: format!("{} is level {}, over the cap of {}.", m.shown(), m.level, self.cap), settled: false });
            }
        }
        let live = |k: &str| k.starts_with("dead:") || k.starts_with("nick:") || k.starts_with("cap:");
        let before: HashMap<String, bool> = self.breaks.iter().filter(|b| live(&b.key)).map(|b| (b.key.clone(), b.settled)).collect();
        self.breaks.retain(|b| !live(&b.key));
        let mut news = 0;
        for mut b in found {
            if self.breaks.iter().any(|x| x.key == b.key) { continue; }
            match before.get(&b.key) { Some(&settled) => b.settled = settled, None => news += 1 }
            self.breaks.push(b);
        }
        news
    }

    // ---------- the file ----------
    pub fn to_json(&self) -> Value {
        let mon = |m: &Mon| json!({ "species": m.species, "name": m.name, "nickname": m.nick, "level": m.level, "shiny": m.shiny, "hp": m.hp, "maxHp": m.max_hp, "party": m.party });
        json!({
            "game": self.game_id, "mode": self.mode, "preset": self.preset, "rules": self.rules.iter().collect::<Vec<_>>(), "block": self.block, "levelCap": self.cap,
            "started": self.started, "finished": self.finished, "outcome": self.outcome, "saveSet": self.save_set, "engine": self.engine,
            "encounters": self.encounters.iter().map(|e| json!({ "area": e.area, "species": e.species, "name": e.name, "nickname": e.nick, "level": e.level, "shiny": e.shiny, "fate": e.fate, "dupe": e.dupe, "at": e.at })).collect::<Vec<_>>(),
            "pending": self.pending.iter().map(|p| json!({ "kind": p.kind, "pokemon": mon(&p.mon) })).collect::<Vec<_>>(),
            "breaks": self.breaks.iter().map(|b| json!({ "key": b.key, "rule": b.rule, "text": b.text, "settled": b.settled })).collect::<Vec<_>>(),
            "seen": self.seen, "seenBoxes": self.seen_boxes,
        })
    }
    pub fn from_json(v: &Value) -> Option<Run> {
        let s = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let n = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_i64()).unwrap_or(0);
        let b = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
        let arr = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let game_id = s(v, "game");
        if game_id.is_empty() { return None; }
        let mon = |m: &Value| Mon { species: n(m, "species") as i32, name: s(m, "name"), nick: s(m, "nickname"), level: n(m, "level") as i32, shiny: b(m, "shiny"), hp: n(m, "hp") as i32, max_hp: n(m, "maxHp") as i32, party: b(m, "party") };
        let fates = ["alive", "dead", "missed"];
        Some(Run {
            game_id, mode: if s(v, "mode").is_empty() { "solo".into() } else { s(v, "mode") }, preset: s(v, "preset"),
            rules: arr(v, "rules").iter().filter_map(|x| x.as_str()).filter(|r| RULES.iter().any(|k| k.0 == *r)).map(String::from).collect(),
            block: b(v, "block"), cap: (n(v, "levelCap") as i32).clamp(0, 100), started: n(v, "started"), finished: v.get("finished").and_then(|x| x.as_i64()), outcome: s(v, "outcome"),
            save_set: s(v, "saveSet"), engine: s(v, "engine"),
            encounters: arr(v, "encounters").iter().map(|e| Encounter { area: s(e, "area"), species: n(e, "species") as i32, name: s(e, "name"), nick: s(e, "nickname"), level: n(e, "level") as i32, shiny: b(e, "shiny"),
                fate: if fates.contains(&s(e, "fate").as_str()) { s(e, "fate") } else { "alive".into() }, dupe: b(e, "dupe"), at: n(e, "at") }).collect(),
            pending: arr(v, "pending").iter().filter(|p| matches!(s(p, "kind").as_str(), "catch" | "fainted")).map(|p| Proposal { kind: s(p, "kind"), mon: mon(p.get("pokemon").unwrap_or(&Value::Null)) }).collect(),
            breaks: arr(v, "breaks").iter().map(|x| Break { key: s(x, "key"), rule: s(x, "rule"), text: s(x, "text"), settled: b(x, "settled") }).collect(),
            seen: v.get("seen").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()), seen_boxes: b(v, "seenBoxes"),
        })
    }
}

pub fn dir(game_id: &str) -> PathBuf { config::state().join("runs").join(game_id) }
fn file(game_id: &str) -> PathBuf { dir(game_id).join("run.json") }
/// The game's latest run, finished or not.
pub fn load(game_id: &str) -> Option<Run> {
    let t = std::fs::read_to_string(file(game_id)).ok()?;
    serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok().and_then(|v| Run::from_json(&v)).filter(|r| r.game_id == game_id)
}
/// Written to a temporary name, then moved over the old one.
pub fn save(r: &Run) -> std::io::Result<()> { crate::overlay::write_if_changed(&file(&r.game_id), serde_json::to_string_pretty(&r.to_json()).unwrap_or_default().as_bytes()) }
/// A run in progress keeps Move Pokemon off for its game, and save sharing off for its save (on_save).
pub fn active(game_id: &str) -> bool { file(game_id).is_file() && load(game_id).is_some_and(|r| r.active()) }
/// The save in use is the one the run in progress is on.
pub fn on_save(g: &GameEntry) -> bool { file(&g.id).is_file() && load(&g.id).is_some_and(|r| r.active() && (r.save_set.is_empty() || r.save_set == crate::save_sets::active(g))) }
/// Starts a new run; a finished one before it is kept beside it as run-<started>.json.
pub fn start(r: &Run) -> std::io::Result<()> {
    if let Some(old) = load(&r.game_id) {
        if old.active() { return Err(std::io::Error::other("A run is already in progress.")); }
        std::fs::rename(file(&r.game_id), dir(&r.game_id).join(format!("run-{}.json", old.started)))?;
    }
    save(r)
}
/// Finished runs kept for this game.
pub fn past_runs(game_id: &str) -> usize {
    std::fs::read_dir(dir(game_id)).map(|d| d.flatten().filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with("run-") && n.ends_with(".json") }).count()).unwrap_or(0)
        + usize::from(load(game_id).is_some_and(|r| !r.active()))
}

/// With blocking on: why Play is refused (each open break the launcher saw itself), else None.
pub fn blocked(game_id: &str) -> Option<String> {
    let r = load(game_id).filter(|r| r.active() && r.block)?;
    let open: Vec<String> = r.open_breaks().iter().filter(|b| checked(&b.rule)).map(|b| format!("- {}", b.text)).collect();
    if open.is_empty() { None } else { Some(open.join("\n")) }
}

// ---------- reading a save ----------
/// The family of each species (its lowest dex number), from mon-bridge's `families`; a species alone without it.
pub fn family_of(species: i32) -> i32 {
    static FAM: OnceLock<HashMap<i32, i32>> = OnceLock::new();
    let m = FAM.get_or_init(|| {
        let mut m = HashMap::new();
        if !config::mon_bridge().is_file() { return m; }
        let (o, code) = crate::save_guard::bridge("families");
        if code == 0 { parse_families(&o, &mut m); }
        m
    });
    m.get(&species).copied().unwrap_or(species)
}
fn parse_families(out: &str, m: &mut HashMap<i32, i32>) {
    for line in out.lines() {
        let ids: Vec<i32> = line.trim().split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let Some(&root) = ids.iter().min() { for id in ids { m.insert(id, root); } }
    }
}

/// mon-bridge `list` rows (box, slot, species name, nickname, level, trainer, dex, shiny) as Pokemon. A nickname
/// that is only the species' name counts as none.
pub fn parse_list(out: &str) -> Vec<Mon> {
    out.lines().filter_map(|l| {
        let f: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        if f.len() < 8 { return None; }
        let species: i32 = f[6].trim().parse().ok()?;
        let nick = if name_key(f[3]) == name_key(f[2]) { String::new() } else { f[3].to_string() };
        Some(Mon { species, name: f[2].into(), nick, level: f[4].trim().parse().unwrap_or(0), shiny: f[7].trim() == "shiny", party: false, ..Mon::default() })
    }).collect()
}

/// The party and boxes of a save, read from a copy in `work` that is deleted after. The bool: the boxes were read.
pub fn read_save(file: &Path, work: &Path) -> Option<(Vec<Mon>, bool)> {
    std::fs::create_dir_all(work).ok()?;
    let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "sav".into());
    let copy = work.join(format!("{}.{}", crate::proc::new_guid(), ext));
    std::fs::copy(file, &copy).ok()?;
    let lua = ext.eq_ignore_ascii_case("lua");
    let party = if lua { None } else { crate::overlay::bridge_read(&copy) }.or_else(|| crate::save_info::read_save_info(&copy).map(|i| crate::overlay::SaveRead::from_info(&i)));
    let boxes = if lua || party.is_none() { None } else {
        let (o, code) = crate::save_guard::bridge(&format!("list \"{}\"", copy.display()));
        if code == 0 { Some(parse_list(&o)) } else { None }
    };
    let _ = std::fs::remove_file(&copy);
    let party = party?;
    let ids: HashMap<String, i32> = if party.party.iter().any(|m| m.id <= 0 && m.name != "Egg") { crate::overlay::species_names().into_iter().map(|(i, n)| (name_key(&n), i)).collect() } else { HashMap::new() };
    let mut mons: Vec<Mon> = party.party.iter().filter(|m| m.name != "Egg").map(|m| Mon { species: if m.id > 0 { m.id } else { ids.get(&name_key(&m.name)).copied().unwrap_or(0) }, name: m.name.clone(), nick: m.nick.clone(), level: m.level, shiny: m.shiny, hp: m.hp, max_hp: m.max_hp, party: true }).collect();
    let had_boxes = boxes.is_some();
    mons.extend(boxes.unwrap_or_default());
    Some((mons, had_boxes))
}

/// The save the run is played on, and whether that's known for sure (None and true: a new game, nothing saved yet).
/// A GBA game on Gen1Recomp is read from its slot there, not the save Fulldex plays: sharing is off during a run. Asks Gen1Recomp: off the UI thread.
fn run_save(g: &GameEntry) -> (Option<PathBuf>, bool) {
    let some = |f: PathBuf| Some(f).filter(|f| f.is_file() && !crate::save_guard::is_blank(f));
    if crate::saves::exports_slot(g) {
        let (f, why) = crate::saves::gen1_export(g);
        return (f.map(PathBuf::from).and_then(some), why.is_none());
    }
    match crate::overlay::save_file(g) {
        Some(f) => (some(f), true),
        None => (None, g.gen1.is_some() && crate::saves::gen1_slot(g, &format!("active {}", g.gen1.clone().unwrap_or_default())).is_some_and(|s| s.is_empty() || s == "nil")),
    }
}
/// The first look at a run's save: what's in it isn't a catch. In a new game, everything from now on is.
pub fn baseline(r: &mut Run, g: &GameEntry) {
    match run_save(g) {
        (Some(f), _) => { if let Some((mons, boxes)) = read_save(&f, &config::state().join("runs-work")) { r.reconcile(&mons, boxes, &family_of); } }
        (None, true) => r.seen = Some(Vec::new()),
        _ => {}
    }
}
/// The run on a save that's being deleted ends with it.
pub fn end_with_save(game_id: &str, set: &str) -> std::io::Result<()> {
    match load(game_id).filter(|r| r.active() && r.save_set == set) { Some(mut r) => { r.finish("lost"); save(&r) } None => Ok(()) }
}

/// After a session: the run's save read and reconciled. Some(note) when there's something for the player.
pub fn after_play(g: &GameEntry) -> Option<String> {
    let mut r = load(&g.id).filter(|r| r.active())?;
    // Where two engines share a save, sharing is off during the run: only the run's engine's save is its own.
    if r.save_set != crate::save_sets::active(g) || (g.has_both() && !r.engine.is_empty() && r.engine != g.engine()) { return None; }
    let f = run_save(g).0?;
    let (mons, boxes) = read_save(&f, &config::state().join("runs-work"))?;
    let news = r.reconcile(&mons, boxes, &family_of);
    save(&r).ok()?;
    if news == 0 { return None; }
    let open = r.pending.len() + r.open_breaks().len();
    Some(format!("Your Nuzlocke run has {} thing{} to look at. Open {}'s Nuzlocke page to confirm catches and deaths.", open, if open == 1 { "" } else { "s" }, g.title))
}

/// The streamer overlay's run files: a line of counts, the graveyard and the encounters. Empty without a run.
pub fn overlay_files(game_id: &str) -> Vec<(&'static str, String)> {
    let r = load(game_id).filter(|r| r.active());
    let Some(r) = r else { return vec![("nuzlocke.txt", String::new()), ("nuzlocke-deaths.txt", String::new()), ("nuzlocke-encounters.txt", String::new())] };
    let enc: Vec<String> = r.encounters.iter().filter(|e| e.area != "Before the run").map(|e| format!("{}: {}{}", e.area, e.shown(), match e.fate.as_str() { "dead" => " (dead)", "missed" => " (missed)", _ => "" })).collect();
    vec![("nuzlocke.txt", format!("Encounters {}  Alive {}  Dead {}", enc.len(), r.alive().len(), r.dead().len())),
        ("nuzlocke-deaths.txt", r.dead().iter().map(|e| e.shown()).collect::<Vec<_>>().join("\n")),
        ("nuzlocke-encounters.txt", enc.join("\n"))]
}

#[cfg(test)]
mod tests {
    use super::*;

    // Pidgey 16-18, Rattata 19-20, Pikachu 25-26 (Pichu 172).
    fn fam(s: i32) -> i32 { match s { 17 | 18 => 16, 20 => 19, 26 | 172 => 172, 25 => 172, x => x } }
    fn mon(species: i32, name: &str, nick: &str, level: i32, hp: i32, party: bool) -> Mon { Mon { species, name: name.into(), nick: nick.into(), level, hp, max_hp: if hp >= 0 { 40 } else { 0 }, party, ..Mon::default() } }

    #[test]
    fn presets_and_rules() {
        let r = Run::new("black", "classic", "1", "fulldex");
        assert_eq!(r.preset_name(), "Classic");
        assert!(r.has("first") && r.has("shiny") && !r.has("caps"));
        let mut h = Run::new("black", "hardcore", "1", "fulldex");
        assert_eq!(h.preset_name(), "Hardcore");
        h.toggle("set");
        assert_eq!(h.preset_name(), "Custom");
        h.toggle("set");
        assert_eq!(h.preset_name(), "Hardcore");
        assert!(checked("dead") && !checked("items") && !checked("set"));
    }

    #[test]
    fn first_read_is_the_baseline_then_catches_are_proposed() {
        let mut r = Run::new("black", "classic", "1", "fulldex");
        let start = vec![mon(25, "Pikachu", "SPARKY", 5, 20, true)];
        assert_eq!(r.reconcile(&start, true, &fam), 0, "what was there before the run is not news");
        assert!(r.pending.is_empty());
        let later = vec![mon(25, "Pikachu", "SPARKY", 7, 20, true), mon(16, "Pidgey", "", 3, 15, true), mon(19, "Rattata", "", 2, -1, false)];
        assert_eq!(r.reconcile(&later, true, &fam), 2);
        assert_eq!(r.pending.iter().map(|p| p.mon.name.as_str()).collect::<Vec<_>>(), vec!["Pidgey", "Rattata"]);
        // The same read again proposes nothing more.
        assert_eq!(r.reconcile(&later, true, &fam), 0);
        assert_eq!(r.pending.len(), 2);
    }

    #[test]
    fn second_catch_in_an_area_breaks_first_encounter_unless_shiny_or_after_a_dupe() {
        let mut r = Run::new("black", "classic", "1", "fulldex");
        r.reconcile(&[], true, &fam);
        r.reconcile(&[mon(16, "Pidgey", "", 3, 15, true), mon(19, "Rattata", "", 2, 15, true)], true, &fam);
        assert!(r.assign_catch(0, "Route 1").is_none());
        let br = r.assign_catch(0, " route 1 ").expect("a second catch on Route 1");
        assert_eq!(br.rule, "first");
        assert_eq!(r.open_breaks().len(), 1);
        // Shiny clause: allowed.
        let mut s = mon(26, "Raichu", "", 30, 15, false);
        s.shiny = true;
        r.pending.push(Proposal { kind: "catch".into(), mon: s });
        assert!(r.assign_catch(0, "Route 1").is_none());
        // A dupe skipped leaves its area open.
        r.add_missed("Route 2", "Pidgey", 16, true);
        assert!(r.family_caught(18, &fam));
        r.pending.push(Proposal { kind: "catch".into(), mon: mon(19, "Rattata", "", 4, 15, false) });
        assert!(r.assign_catch(0, "Route 2").is_none());
        // A missed one uses it.
        r.add_missed("Route 3", "Pidgey", 16, false);
        r.pending.push(Proposal { kind: "catch".into(), mon: mon(19, "Rattata", "", 4, 15, false) });
        assert!(r.assign_catch(0, "Route 3").is_some());
        assert_eq!(r.used_areas(), vec!["Route 1", "Route 2", "Route 3"]);
    }

    #[test]
    fn fainted_dead_nickname_and_cap_breaks() {
        let mut r = Run::new("black", "hardcore", "1", "fulldex");
        r.cap = 12;
        r.reconcile(&[], true, &fam);
        r.reconcile(&[mon(16, "Pidgey", "", 3, 15, true)], true, &fam);
        r.assign_catch(0, "Route 1");
        // Not nicknamed yet: a break. Nicknamed: the same Pokemon (same family), the break goes.
        assert_eq!(r.reconcile(&[mon(16, "Pidgey", "", 5, 15, true)], true, &fam), 1);
        assert_eq!(r.open_breaks()[0].rule, "nicknames");
        assert_eq!(r.reconcile(&[mon(17, "Pidgeotto", "SKY", 18, 0, true)], true, &fam), 2, "fainted, and over the cap");
        assert!(r.pending.is_empty() || r.pending.iter().all(|p| p.kind == "fainted"));
        assert_eq!(r.encounters[0].nick, "SKY", "the rename followed the Pokemon");
        assert!(r.breaks.iter().all(|b| b.rule != "nicknames"));
        assert!(r.breaks.iter().any(|b| b.rule == "caps" && !b.settled));
        r.confirm_dead(0, &fam);
        assert_eq!(r.dead().len(), 1);
        // Still in the party next read: a break that blocking can act on.
        r.reconcile(&[mon(17, "Pidgeotto", "SKY", 18, 0, true)], true, &fam);
        assert!(r.breaks.iter().any(|b| b.rule == "dead" && !b.settled));
        assert!(r.pending.is_empty(), "a dead one isn't proposed again");
        // Settled stays settled while it still shows; gone once boxed and under the cap.
        let i = r.breaks.iter().position(|b| b.rule == "dead").unwrap();
        r.settle(i);
        r.reconcile(&[mon(17, "Pidgeotto", "SKY", 18, 0, true)], true, &fam);
        assert!(r.breaks.iter().any(|b| b.rule == "dead" && b.settled));
        r.reconcile(&[mon(17, "Pidgeotto", "SKY", 18, 0, false)], true, &fam);
        assert!(r.breaks.is_empty());
    }

    #[test]
    fn a_new_games_first_pokemon_are_proposed() {
        for boxes in [true, false] {
            let mut r = Run::new("black", "classic", "1", "fulldex");
            r.seen = Some(Vec::new());
            let mut r = Run::from_json(&r.to_json()).unwrap();
            assert_eq!(r.reconcile(&[mon(25, "Pikachu", "", 5, 20, true), mon(16, "Pidgey", "", 3, 15, true)], boxes, &fam), 2);
            assert_eq!(r.reconcile(&[mon(25, "Pikachu", "", 6, 20, true), mon(16, "Pidgey", "", 3, 15, true)], boxes, &fam), 0);
            assert_eq!(r.pending.len(), 2);
        }
    }

    #[test]
    fn party_only_reads_dont_make_catches_from_the_boxes() {
        let mut r = Run::new("red", "classic", "1", "gen1");
        r.reconcile(&[mon(25, "Pikachu", "", 5, -1, true), mon(16, "Pidgey", "", 3, -1, false)], true, &fam);
        assert_eq!(r.reconcile(&[mon(25, "Pikachu", "", 5, -1, true)], false, &fam), 0);
        assert_eq!(r.reconcile(&[mon(25, "Pikachu", "", 5, -1, true), mon(16, "Pidgey", "", 3, -1, false)], true, &fam), 0);
    }

    #[test]
    fn record_round_trips_and_blocks_only_on_checked_breaks() {
        let _turn = config::state_test_lock();
        let dir_ = std::env::temp_dir().join(format!("nm-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir_);
        std::env::set_var("NATIVEMONS_STATE", &dir_);
        let mut r = Run::new("white", "classic", "1", "fulldex");
        r.reconcile(&[], true, &fam);
        r.reconcile(&[mon(16, "Pidgey", "BIRD", 3, 15, true)], true, &fam);
        r.add_missed("Route 2", "Patrat", 504, false);
        start(&r).unwrap();
        assert!(active("white") && !active("black"));
        let back = load("white").unwrap();
        assert_eq!(back, r);
        assert_eq!(Run::from_json(&back.to_json()).unwrap(), r);
        assert!(blocked("white").is_none(), "advice only");
        r.block = true;
        r.breaks.push(Break { key: "x".into(), rule: "items".into(), text: "Used a Potion.".into(), settled: false });
        save(&r).unwrap();
        assert!(blocked("white").is_none(), "a rule the launcher can't see never blocks");
        r.breaks.push(Break { key: "dead:16:".into(), rule: "dead".into(), text: "Pidgey is dead but still in your party.".into(), settled: false });
        save(&r).unwrap();
        assert_eq!(blocked("white").as_deref(), Some("- Pidgey is dead but still in your party."));
        assert!(start(&Run::new("white", "hardcore", "1", "fulldex")).is_err(), "one run at a time");
        r.finish("won");
        save(&r).unwrap();
        assert!(!active("white") && blocked("white").is_none());
        assert_eq!(overlay_files("white")[0].1, "", "no overlay text after the run");
        start(&Run::new("white", "hardcore", "1", "fulldex")).unwrap();
        assert_eq!(past_runs("white"), 1);
        assert_eq!(load("white").unwrap().preset, "hardcore");
        std::env::remove_var("NATIVEMONS_STATE");
        let _ = std::fs::remove_dir_all(&dir_);
    }

    #[test]
    fn sharing_pauses_only_for_the_runs_own_save() {
        let _turn = config::state_test_lock();
        let st = std::env::temp_dir().join(format!("nm-run-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&st);
        std::env::set_var("NATIVEMONS_STATE", &st);
        let g = GameEntry { id: "emerald".into(), ..Default::default() };
        assert!(!on_save(&g));
        let mut r = Run::new("emerald", "classic", "1", "fulldex");
        save(&r).unwrap();
        assert!(on_save(&g) && active("emerald"));
        crate::save_sets::set_active(&g, "2").unwrap();
        assert!(!on_save(&g) && active("emerald"));
        // A run that never recorded its save pauses them all.
        r.save_set.clear();
        save(&r).unwrap();
        assert!(on_save(&g));
        let _ = std::fs::remove_dir_all(&st);
    }
    #[test]
    fn bridge_rows_read() {
        let rows = "0\t0\tPidgey\tPIDGEY\t3\tRED\t16\tnormal\r\n0\t1\tRattata\tRATTY\t4\tRED\t19\tshiny\nbad line\n";
        let l = parse_list(rows);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].nick.as_str(), l[0].species, l[0].party), ("", 16, false), "a nickname that is the species' name is none");
        assert_eq!((l[1].nick.as_str(), l[1].shiny), ("RATTY", true));
        let mut m = HashMap::new();
        parse_families("1,2,3\n172,25,26\n", &mut m);
        assert_eq!((m[&26], m[&2], m.get(&4)), (25, 1, None), "the lowest dex number, even when a baby came later");
    }
}
