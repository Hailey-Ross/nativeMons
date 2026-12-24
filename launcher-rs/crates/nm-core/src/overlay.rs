//! Streamer overlay: the player's layouts, and the files OBS reads while a game runs (state\overlay).
//! Files only: nothing listens on the network. Save data comes from mon-bridge's `summary` and `dex`, read from a
//! copy of the save, never the save itself.

use crate::game_entry::GameEntry;
use crate::save_info::SaveInfo;
use crate::saves::DexGame;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Each panel's key and its name in the launcher.
pub const KINDS: [(&str, &str); 7] = [("game", "Now playing"), ("time", "Play time"), ("party", "Party"), ("badges", "Badges"), ("dex", "Pokedex"), ("trainer", "Trainer"), ("events", "Recent events")];
pub fn kind_name(kind: &str) -> &'static str { KINDS.iter().find(|k| k.0 == kind).map_or("Panel", |k| k.1) }

pub const PANEL_COLORS: [(&str, &str); 5] = [("Dark", "#1C1C1E"), ("Light", "#FFFFFF"), ("Navy", "#1B2A4A"), ("Plum", "#3A1F4D"), ("Forest", "#163A2B")];
pub const TEXT_COLORS: [(&str, &str); 3] = [("White", "#FFFFFF"), ("Dark", "#1C1C1E"), ("Cream", "#FAF6E6")];
/// "" is the running game's own color.
pub const ACCENT_COLORS: [(&str, &str); 8] = [("Game's color", ""), ("Red", "#E83E3A"), ("Orange", "#F08E1E"), ("Green", "#2EA44F"), ("Blue", "#287CE8"), ("Purple", "#7C54D6"), ("Teal", "#18A496"), ("Pink", "#E2488C")];
pub const TEXT_SIZES: [(&str, i32); 4] = [("Small", 80), ("Medium", 100), ("Large", 125), ("Huge", 150)];
pub const CANVASES: [(i32, i32); 3] = [(1920, 1080), (1280, 720), (2560, 1440)];

/// A panel's place and size, in percent of the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel { pub kind: String, pub show: bool, pub x: i32, pub y: i32, pub w: i32, pub h: i32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub name: String,
    pub width: i32,
    pub height: i32,
    pub panel: String,
    pub text: String,
    pub accent: String,
    /// Panel opacity and text size, in percent.
    pub opacity: i32,
    pub font: i32,
    /// Drawn in this order, the last on top.
    pub panels: Vec<Panel>,
}

fn p(kind: &str, show: bool, x: i32, y: i32, w: i32, h: i32) -> Panel { Panel { kind: kind.into(), show, x, y, w, h } }

impl Layout {
    pub fn standard() -> Layout {
        Layout { name: "Standard".into(), width: 1920, height: 1080, panel: "#1C1C1E".into(), text: "#FFFFFF".into(), accent: String::new(), opacity: 80, font: 100,
            panels: vec![p("game", true, 2, 2, 28, 9), p("time", true, 2, 12, 28, 11), p("trainer", false, 2, 24, 28, 8), p("events", true, 70, 2, 28, 22), p("badges", true, 2, 83, 18, 15), p("party", true, 21, 83, 58, 15), p("dex", true, 80, 83, 18, 15)] }
    }
    pub fn sidebar() -> Layout {
        Layout { name: "Sidebar".into(), panels: vec![p("game", true, 79, 2, 19, 9), p("time", true, 79, 12, 19, 10), p("trainer", true, 79, 23, 19, 7), p("badges", true, 79, 31, 19, 8), p("dex", true, 79, 40, 19, 9), p("party", true, 79, 50, 19, 36), p("events", true, 79, 87, 19, 11)], ..Layout::standard() }
    }
    pub fn panel_mut(&mut self, kind: &str) -> Option<&mut Panel> { self.panels.iter_mut().find(|p| p.kind == kind) }
    pub fn panel(&self, kind: &str) -> Option<&Panel> { self.panels.iter().find(|p| p.kind == kind) }

    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "width": self.width, "height": self.height, "panel": self.panel, "text": self.text, "accent": self.accent, "opacity": self.opacity, "font": self.font,
            "panels": self.panels.iter().map(|p| json!({ "kind": p.kind, "show": p.show, "x": p.x, "y": p.y, "w": p.w, "h": p.h })).collect::<Vec<_>>() })
    }
    /// Anything missing or out of range takes the standard layout's value, and every panel is there once.
    pub fn from_json(v: &Value) -> Option<Layout> {
        let d = Layout::standard();
        let s = |k: &str, def: &str| v.get(k).and_then(|x| x.as_str()).map_or(def.to_string(), String::from);
        let n = |o: &Value, k: &str, def: i32, lo: i32, hi: i32| o.get(k).and_then(|x| x.as_i64()).map_or(def, |x| (x as i32).clamp(lo, hi));
        let name = s("name", "").trim().to_string();
        if name.is_empty() { return None; }
        let hex = |x: String, def: &str| if x.is_empty() || parse_hex(&x).is_some() { x } else { def.to_string() };
        let mut panels: Vec<Panel> = Vec::new();
        for o in v.get("panels").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
            let kind = o.get("kind").and_then(|x| x.as_str()).unwrap_or("");
            let Some(def) = d.panel(kind) else { continue };
            if panels.iter().any(|q| q.kind == kind) { continue; }
            let w = n(o, "w", def.w, 5, 100);
            let h = n(o, "h", def.h, 5, 100);
            panels.push(Panel { kind: kind.into(), show: o.get("show").and_then(|x| x.as_bool()).unwrap_or(def.show), x: n(o, "x", def.x, 0, 100 - w), y: n(o, "y", def.y, 0, 100 - h), w, h });
        }
        for def in &d.panels { if !panels.iter().any(|q| q.kind == def.kind) { panels.push(Panel { show: false, ..def.clone() }); } }
        Some(Layout { name, width: n(v, "width", 1920, 320, 7680), height: n(v, "height", 1080, 180, 4320), panel: hex(s("panel", &d.panel), &d.panel), text: hex(s("text", &d.text), &d.text), accent: hex(s("accent", ""), ""),
            opacity: n(v, "opacity", d.opacity, 0, 100), font: n(v, "font", d.font, 50, 200), panels })
    }
}

/// "#RRGGBB" (the # optional) as (r, g, b).
pub fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) { return None; }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((b(0)?, b(2)?, b(4)?))
}
pub fn hex_of(r: u8, g: u8, b: u8) -> String { format!("#{:02X}{:02X}{:02X}", r, g, b) }

/// The saved layouts and the one in use (state\overlay-layouts.json).
#[derive(Clone, Debug, PartialEq)]
pub struct Layouts { pub current: usize, pub all: Vec<Layout> }

impl Layouts {
    pub fn defaults() -> Layouts { Layouts { current: 0, all: vec![Layout::standard(), Layout::sidebar()] } }
    pub fn file() -> PathBuf { crate::config::state().join("overlay-layouts.json") }
    pub fn parse(text: &str) -> Layouts {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return Layouts::defaults() };
        let mut all: Vec<Layout> = Vec::new();
        for l in v.get("layouts").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]).iter().filter_map(Layout::from_json) {
            if !all.iter().any(|x| x.name.eq_ignore_ascii_case(&l.name)) { all.push(l); }
        }
        if all.is_empty() { return Layouts::defaults(); }
        let cur = v.get("current").and_then(|x| x.as_str()).unwrap_or("");
        Layouts { current: all.iter().position(|l| l.name == cur).unwrap_or(0), all }
    }
    pub fn load() -> Layouts { std::fs::read_to_string(Layouts::file()).map_or_else(|_| Layouts::defaults(), |t| Layouts::parse(&t)) }
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&json!({ "current": self.cur().name, "layouts": self.all.iter().map(|l| l.to_json()).collect::<Vec<_>>() })).unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> { write_if_changed(&Layouts::file(), self.to_text().as_bytes()) }
    pub fn cur(&self) -> &Layout { &self.all[self.current.min(self.all.len() - 1)] }
    pub fn cur_mut(&mut self) -> &mut Layout { let i = self.current.min(self.all.len() - 1); &mut self.all[i] }
    /// A name no other layout has: "<base>", "<base> 2", ...
    pub fn free_name(&self, base: &str) -> String {
        let taken = |n: &str| self.all.iter().any(|l| l.name.eq_ignore_ascii_case(n));
        if !taken(base) { return base.to_string(); }
        (2..).map(|i| format!("{} {}", base, i)).find(|n| !taken(n)).unwrap()
    }
    /// A copy of the one in use, then in use itself.
    pub fn add_copy(&mut self) {
        let mut l = self.cur().clone();
        l.name = self.free_name(&format!("{} copy", l.name));
        self.all.push(l);
        self.current = self.all.len() - 1;
    }
    /// False when it's the last one, or the name is empty or taken.
    pub fn rename(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.all.iter().enumerate().any(|(i, l)| i != self.current && l.name.eq_ignore_ascii_case(name)) { return false; }
        self.cur_mut().name = name.to_string();
        true
    }
    pub fn delete_current(&mut self) -> bool {
        if self.all.len() < 2 { return false; }
        self.all.remove(self.current.min(self.all.len() - 1));
        self.current = self.current.min(self.all.len() - 1);
        true
    }
}

/// Moves a panel in the drawing order by `by` places; false at an end.
pub fn reorder(l: &mut Layout, kind: &str, by: i32) -> bool {
    let Some(i) = l.panels.iter().position(|p| p.kind == kind) else { return false };
    let to = i as i32 + by;
    if to < 0 || to >= l.panels.len() as i32 { return false; }
    let one = l.panels.remove(i);
    l.panels.insert(to as usize, one);
    true
}
pub const CORNERS: [&str; 4] = ["Top left", "Top right", "Bottom left", "Bottom right"];
/// Puts a panel into a corner, 2% in from the edges.
pub fn to_corner(pn: &mut Panel, corner: usize) {
    pn.x = if corner.is_multiple_of(2) { 2 } else { 98 - pn.w };
    pn.y = if corner < 2 { 2 } else { 98 - pn.h };
    pn.x = pn.x.clamp(0, 100 - pn.w);
    pn.y = pn.y.clamp(0, 100 - pn.h);
}
/// Which corner a panel sits in, if any.
pub fn corner_of(pn: &Panel) -> Option<usize> {
    (0..4).find(|&c| { let mut q = pn.clone(); to_corner(&mut q, c); q.x == pn.x && q.y == pn.y })
}
/// A slider's step on one of x, y, w, h: within the canvas, a size at least 5%, a place at least 1% (a slider at 0 reads Off).
pub fn nudge(pn: &mut Panel, what: char, by: i32) {
    match what {
        'x' => pn.x = (pn.x + by).clamp((100 - pn.w).min(1), 100 - pn.w),
        'y' => pn.y = (pn.y + by).clamp((100 - pn.h).min(1), 100 - pn.h),
        'w' => { pn.w = (pn.w + by).clamp(5, 100); pn.x = pn.x.min(100 - pn.w); }
        _ => { pn.h = (pn.h + by).clamp(5, 100); pn.y = pn.y.min(100 - pn.h); }
    }
}

// ---------- what the overlay shows ----------
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mon { pub name: String, pub level: i32, pub id: i32 }

#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub game: String,
    pub game_id: String,
    pub playing: bool,
    /// A save has been read (else only the game and session show).
    pub read: bool,
    pub trainer: String,
    pub hours: i32,
    pub minutes: i32,
    /// Minutes in this session, from the launcher's clock.
    pub session: i64,
    pub badges: i32,
    pub caught: i32,
    pub seen: i32,
    pub party: Vec<Mon>,
    pub caught_ids: BTreeSet<i32>,
    pub shiny_ids: BTreeSet<i32>,
    /// Newest first.
    pub events: Vec<String>,
}
impl Default for Data {
    fn default() -> Data { Data { game: String::new(), game_id: String::new(), playing: false, read: false, trainer: String::new(), hours: 0, minutes: 0, session: 0, badges: -1, caught: -1, seen: -1, party: Vec::new(), caught_ids: BTreeSet::new(), shiny_ids: BTreeSet::new(), events: Vec::new() } }
}
pub const MAX_EVENTS: usize = 6;

impl Data {
    /// What the layout editor shows before any game has been played with the overlay on.
    pub fn sample() -> Data {
        Data { game: "Pokemon Red".into(), game_id: "red".into(), playing: true, read: true, trainer: "RED".into(), hours: 12, minutes: 34, session: 47, badges: 3, caught: 42, seen: 67,
            party: [("Pikachu", 25, 25), ("Charmeleon", 24, 5), ("Pidgeotto", 22, 17), ("Geodude", 18, 74), ("Butterfree", 16, 12)].iter().map(|&(n, l, i)| Mon { name: n.into(), level: l, id: i }).collect(),
            events: vec!["Caught Geodude".into(), "Badge 3 earned".into(), "Pikachu reached level 25".into()], ..Data::default() }
    }
    pub fn played(&self) -> String { format!("{}h {:02}m", self.hours, self.minutes) }
    pub fn session_text(&self) -> String { format!("{}h {:02}m", self.session / 60, self.session % 60) }
    pub fn badges_text(&self) -> String { if self.badges < 0 { "-".into() } else if self.badges == 1 { "1 badge".into() } else { format!("{} badges", self.badges) } }
    pub fn dex_text(&self) -> String {
        match (self.caught >= 0, self.seen >= 0) { (true, true) => format!("Caught {}, seen {}", self.caught, self.seen), (true, false) => format!("Caught {}", self.caught), _ => "-".into() }
    }
    /// A save read: its numbers, party and Pokedex, and what changed since the last read as events.
    pub fn apply(&mut self, info: &SaveInfo, dex: Option<&DexGame>, id_of: &dyn Fn(&str) -> i32, name_of: &dyn Fn(i32) -> String) {
        let mut new = self.clone();
        new.read = true;
        new.trainer = info.trainer.clone();
        new.hours = info.hours;
        new.minutes = info.minutes;
        new.badges = info.badges;
        new.party = parse_party(&info.party, id_of);
        match dex {
            Some(d) => { new.caught = d.caught.len() as i32; new.seen = d.seen.len() as i32; new.caught_ids = d.caught.clone(); new.shiny_ids = d.shiny.clone(); }
            None => { new.caught = info.caught; new.seen = -1; }
        }
        let mut ev = events_between(self, &new, name_of);
        ev.extend(self.events.iter().cloned());
        ev.truncate(MAX_EVENTS);
        new.events = ev;
        *self = new;
    }
}

/// "Pikachu 12, Mr. Mime 30" (mon-bridge's summary) as Pokemon with levels and dex numbers (0 when unknown).
pub fn parse_party(s: &str, id_of: &dyn Fn(&str) -> i32) -> Vec<Mon> {
    s.split(", ").filter(|x| !x.trim().is_empty()).map(|one| {
        let one = one.trim();
        match one.rsplit_once(' ').and_then(|(n, l)| l.parse::<i32>().ok().map(|l| (n, l))) {
            Some((n, l)) => Mon { name: n.to_string(), level: l, id: id_of(n) },
            None => Mon { name: one.to_string(), level: 0, id: id_of(one) },
        }
    }).take(6).collect()
}
/// A species name as the lookup keys it: letters and digits only, the gender signs as f and m.
pub fn name_key(s: &str) -> String {
    s.chars().filter_map(|c| match c { '\u{2640}' => Some('f'), '\u{2642}' => Some('m'), c if c.is_alphanumeric() => Some(c.to_ascii_lowercase()), _ => None }).collect()
}

const MILESTONES: [i32; 15] = [10, 25, 50, 100, 150, 200, 250, 300, 400, 500, 600, 700, 800, 900, 1000];
/// What happened between two reads, newest first: catches, shinies, milestones, badges, level ups.
pub fn events_between(old: &Data, new: &Data, name_of: &dyn Fn(i32) -> String) -> Vec<String> {
    if !old.read || old.game_id != new.game_id { return Vec::new(); }
    let mut out = Vec::new();
    let mut lvl = Vec::new();
    let mut left: Vec<&Mon> = old.party.iter().collect();
    for m in &new.party {
        if let Some(i) = left.iter().position(|o| o.name == m.name) {
            if m.level > left[i].level { lvl.push(format!("{} reached level {}", m.name, m.level)); }
            left.remove(i);
        }
    }
    out.extend(lvl.into_iter().take(3));
    if old.badges >= 0 { for b in (old.badges + 1)..=new.badges { out.push(format!("Badge {} earned", b)); } }
    for m in MILESTONES { if old.caught >= 0 && old.caught < m && new.caught >= m { out.push(format!("{} Pokemon caught", m)); } }
    let caught: Vec<i32> = new.caught_ids.difference(&old.caught_ids).copied().collect();
    if caught.len() > 3 { out.push(format!("Caught {} new Pokemon", caught.len())); } else { for id in &caught { out.push(format!("Caught {}", name_of(*id))); } }
    for id in new.shiny_ids.difference(&old.shiny_ids) { out.push(format!("Shiny {}!", name_of(*id))); }
    out.reverse();
    out
}

/// The save a running game writes, or None when the launcher has no way to read it (PC games). Gen1Recomp's slot
/// is asked of Gen1Recomp, so call this off the UI thread.
pub fn save_file(g: &GameEntry) -> Option<PathBuf> {
    if g.pc.is_some() { return None; }
    if g.ctr.is_some() { return Some(crate::ctr3ds_saves::live_main(g)); }
    if crate::saves::has_master(g) { return Some(crate::saves::master_of(g)); }
    if g.gen1.is_some() {
        let slot = crate::saves::gen1_slot(g, &format!("active {}", g.gen1.clone().unwrap_or_default()));
        return crate::saves::gen1_slot_file(g, slot.as_deref());
    }
    None
}

/// Reads a save for the overlay from a copy in `work`, deleted after. None when it doesn't read (half written, empty).
pub fn read_save(file: &Path, work: &Path) -> Option<(SaveInfo, Option<DexGame>)> {
    std::fs::create_dir_all(work).ok()?;
    let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "sav".into());
    let copy = work.join(format!("{}.{}", crate::proc::new_guid(), ext));
    std::fs::copy(file, &copy).ok()?;
    let info = crate::save_info::read_save_info(&copy);
    let dex = if info.is_some() && !ext.eq_ignore_ascii_case("lua") { crate::saves::dex_of(&copy) } else { None };
    let _ = std::fs::remove_file(&copy);
    info.map(|i| (i, dex))
}

/// Species names from mon-bridge (`names`), by dex number; empty without mon-bridge.
pub fn species_names() -> HashMap<i32, String> {
    let mut out = HashMap::new();
    if !crate::config::mon_bridge().is_file() { return out; }
    let (o, code) = crate::save_guard::bridge("names");
    if code != 0 { return out; }
    for line in o.lines() {
        if let Some((id, name)) = line.split_once('\t') { if let Ok(id) = id.trim().parse() { out.insert(id, name.trim().to_string()); } }
    }
    out
}

// ---------- the files ----------
pub fn folder() -> PathBuf { crate::config::state().join("overlay") }
pub fn work_folder() -> PathBuf { crate::config::state().join("overlay-work") }

/// Written beside a temporary name, then moved over the old file, so OBS never reads half of one. Unchanged files
/// aren't touched, so their sources don't reload.
pub fn write_if_changed(f: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if std::fs::read(f).is_ok_and(|old| old == bytes) { return Ok(()); }
    if let Some(d) = f.parent() { std::fs::create_dir_all(d)?; }
    let tmp = f.with_extension(format!("{}.part", f.extension().map_or(String::new(), |e| e.to_string_lossy().into_owned())));
    std::fs::write(&tmp, bytes)?;
    if std::fs::rename(&tmp, f).is_err() {
        // A reader holding the old one open: write over it instead.
        let r = std::fs::write(f, bytes);
        let _ = std::fs::remove_file(&tmp);
        r?;
    }
    Ok(())
}

/// A 1x1 transparent PNG, for party slots with nobody in them.
pub const EMPTY_PNG: [u8; 67] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82];

pub fn to_json(d: &Data, layout: &str) -> Value {
    json!({
        "game": d.game, "gameId": d.game_id, "playing": d.playing, "saveRead": d.read, "trainer": d.trainer,
        "playTime": { "hours": d.hours, "minutes": d.minutes }, "sessionMinutes": d.session,
        "badges": d.badges, "caught": d.caught, "seen": d.seen,
        "party": d.party.iter().enumerate().map(|(i, m)| json!({ "name": m.name, "level": m.level, "dex": m.id, "sprite": format!("party-{}.png", i + 1) })).collect::<Vec<_>>(),
        "events": d.events, "layout": layout,
    })
}
/// Reads the last overlay.json back (the editor's preview when no game runs).
pub fn from_json(v: &Value) -> Option<Data> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let n = |o: &Value, k: &str, def: i64| o.get(k).and_then(|x| x.as_i64()).unwrap_or(def);
    let game = s("game");
    if game.is_empty() { return None; }
    let party = v.get("party").and_then(|x| x.as_array()).map(|a| a.iter().map(|m| Mon { name: m.get("name").and_then(|x| x.as_str()).unwrap_or("").into(), level: n(m, "level", 0) as i32, id: n(m, "dex", 0) as i32 }).collect()).unwrap_or_default();
    let pt = v.get("playTime").cloned().unwrap_or(Value::Null);
    Some(Data { game, game_id: s("gameId"), playing: v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false), read: v.get("saveRead").and_then(|x| x.as_bool()).unwrap_or(false), trainer: s("trainer"),
        hours: n(&pt, "hours", 0) as i32, minutes: n(&pt, "minutes", 0) as i32, session: n(v, "sessionMinutes", 0), badges: n(v, "badges", -1) as i32, caught: n(v, "caught", -1) as i32, seen: n(v, "seen", -1) as i32,
        party, events: v.get("events").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|e| e.as_str().map(String::from)).collect()).unwrap_or_default(), ..Data::default() })
}
pub fn last_written() -> Option<Data> { std::fs::read_to_string(folder().join("overlay.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| from_json(&v)) }

/// The text files, one value each, for OBS text sources.
pub fn text_files(d: &Data) -> Vec<(&'static str, String)> {
    let party = d.party.iter().map(|m| if m.level > 0 { format!("{} Lv. {}", m.name, m.level) } else { m.name.clone() }).collect::<Vec<_>>().join("\n");
    vec![("game.txt", d.game.clone()), ("trainer.txt", d.trainer.clone()), ("play-time.txt", if d.read { d.played() } else { String::new() }), ("session.txt", d.session_text()),
        ("badges.txt", if d.read { d.badges_text() } else { String::new() }), ("pokedex.txt", if d.read { d.dex_text() } else { String::new() }), ("party.txt", party), ("events.txt", d.events.join("\n"))]
}

/// overlay.html: the drawn overlay.png, picked up again each 2 seconds, for an OBS browser source on a local file.
pub fn html(width: i32, height: i32) -> String {
    format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>nativeMons overlay</title>\n<style>html,body{{margin:0;background:transparent;overflow:hidden}}img{{display:block;width:{w}px;height:{h}px}}</style></head>\n<body><img id=\"o\" src=\"overlay.png\" alt=\"\">\n<script>\nconst o=document.getElementById('o');\nsetInterval(()=>{{const n=new Image();n.onload=()=>{{o.src=n.src;}};n.src='overlay.png?'+Date.now();}},2000);\n</script></body></html>\n", w = width, h = height)
}

/// Every file but overlay.png: the JSON, the text files, party-1.png to party-6.png (copies from the sprite cache, an
/// empty picture where nobody is), and overlay.html.
pub fn write_files(dir: &Path, d: &Data, layout: &Layout, sprite: &dyn Fn(i32) -> Option<PathBuf>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    write_if_changed(&dir.join("overlay.json"), serde_json::to_string_pretty(&to_json(d, &layout.name)).unwrap_or_default().as_bytes())?;
    for (name, text) in text_files(d) { write_if_changed(&dir.join(name), text.as_bytes())?; }
    for i in 0..6 {
        let pic = d.party.get(i).filter(|m| m.id > 0).and_then(|m| sprite(m.id)).and_then(|f| std::fs::read(f).ok());
        write_if_changed(&dir.join(format!("party-{}.png", i + 1)), pic.as_deref().unwrap_or(&EMPTY_PNG))?;
    }
    write_if_changed(&dir.join("overlay.html"), html(layout.width, layout.height).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(tag: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("nm-overlay-{}-{}", tag, std::process::id())); let _ = std::fs::remove_dir_all(&d); d }

    #[test]
    fn layouts_round_trip_and_fill_in() {
        let mut ls = Layouts::defaults();
        ls.add_copy();
        assert_eq!(ls.cur().name, "Standard copy");
        assert!(ls.rename("Nuzlocke run"));
        assert!(!ls.rename("standard"), "a name another layout has");
        nudge(ls.cur_mut().panel_mut("party").unwrap(), 'w', 50);
        assert_eq!(ls.cur().panel("party").unwrap().w, 100);
        assert_eq!(ls.cur().panel("party").unwrap().x, 0, "kept on the canvas");
        let back = Layouts::parse(&ls.to_text());
        assert_eq!(back, ls);
        // Bad values clamp, unknown panels drop, missing ones come back hidden, a bad color falls back.
        let odd = Layouts::parse(r#"{"current":"x","layouts":[{"name":"x","opacity":400,"panel":"red","panels":[{"kind":"party","x":90,"w":30},{"kind":"radio"}]}]}"#);
        let l = odd.cur();
        assert_eq!((l.opacity, l.panel.as_str(), l.panels.len()), (100, "#1C1C1E", 7));
        assert_eq!((l.panels[0].kind.as_str(), l.panels[0].x, l.panels[0].w), ("party", 70, 30));
        assert!(!l.panel("game").unwrap().show);
        assert_eq!(Layouts::parse("not json"), Layouts::defaults());
        assert!(ls.delete_current() && ls.delete_current());
        assert!(!ls.delete_current(), "the last one stays");
    }

    #[test]
    fn panels_move_corner_and_order() {
        let mut l = Layout::standard();
        let pn = l.panel_mut("dex").unwrap();
        to_corner(pn, 0);
        assert_eq!((pn.x, pn.y, corner_of(pn)), (2, 2, Some(0)));
        to_corner(pn, 3);
        assert_eq!((pn.x, pn.y), (80, 83));
        nudge(pn, 'x', -5);
        assert_eq!(corner_of(pn), None);
        assert!(reorder(&mut l, "game", 1));
        assert_eq!(l.panels[1].kind, "game");
        assert!(!reorder(&mut l, "time", -1), "already first");
        assert_eq!(parse_hex("#a0B1c2"), Some((160, 177, 194)));
        assert_eq!(parse_hex("12345"), None);
    }

    #[test]
    fn party_and_events_from_reads() {
        let ids: HashMap<String, i32> = [("Pikachu", 25), ("Mr. Mime", 122), ("Nidoran\u{2640}", 29), ("Pidgey", 16), ("Rattata", 19)].iter().map(|(n, i)| (name_key(n), *i)).collect();
        let id_of = |n: &str| ids.get(&name_key(n)).copied().unwrap_or(0);
        let party = parse_party("Pikachu 12, Mr. Mime 30, Nidoran F 5, Missingno", &id_of);
        assert_eq!(party.iter().map(|m| (m.id, m.level)).collect::<Vec<_>>(), vec![(25, 12), (122, 30), (29, 5), (0, 0)]);
        assert_eq!(party[1].name, "Mr. Mime");
        let names: HashMap<i32, &str> = [(16, "Pidgey"), (19, "Rattata"), (25, "Pikachu")].into_iter().collect();
        let name_of = |i: i32| names.get(&i).map_or(format!("#{}", i), |n| n.to_string());
        let mut d = Data { game_id: "red".into(), ..Data::default() };
        let info = |badges: i32, party: &str| SaveInfo { trainer: "RED".into(), party: party.into(), hours: 1, minutes: 5, badges, caught: 9 };
        let dex = |c: &[i32], s: &[i32]| DexGame { caught: c.iter().copied().collect(), seen: c.iter().copied().collect(), shiny: s.iter().copied().collect(), ..DexGame::default() };
        d.apply(&info(0, "Pikachu 12"), Some(&dex(&[1, 4, 7, 10, 13, 16, 19, 21, 23], &[])), &id_of, &name_of);
        assert!(d.events.is_empty(), "the first read is the start, not news");
        assert_eq!((d.caught, d.seen, d.party.len()), (9, 9, 1));
        d.apply(&info(2, "Pikachu 14, Pidgey 3"), Some(&dex(&[1, 4, 7, 10, 13, 16, 19, 21, 23, 25], &[25])), &id_of, &name_of);
        assert_eq!(d.events, vec!["Shiny Pikachu!", "Caught Pikachu", "10 Pokemon caught", "Badge 2 earned", "Badge 1 earned", "Pikachu reached level 14"]);
        d.apply(&info(2, "Pikachu 15"), None, &id_of, &name_of);
        assert_eq!(d.events.len(), MAX_EVENTS);
        assert_eq!(d.events[0], "Pikachu reached level 15");
        assert_eq!((d.caught, d.seen), (9, -1), "summary's count without a dex read");
        // Another game: no events across the switch.
        let other = Data { game_id: "blue".into(), read: true, ..Data::default() };
        assert!(events_between(&d, &other, &name_of).is_empty());
    }

    #[test]
    fn files_are_written_and_read_back() {
        let dir = scratch("files");
        let d = Data::sample();
        let sprite_src = dir.join("src.png");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&sprite_src, b"pic").unwrap();
        let s = sprite_src.clone();
        write_files(&dir, &d, &Layout::standard(), &move |id| if id == 25 { Some(s.clone()) } else { None }).unwrap();
        assert_eq!(std::fs::read(dir.join("party-1.png")).unwrap(), b"pic");
        assert_eq!(std::fs::read(dir.join("party-6.png")).unwrap(), EMPTY_PNG);
        assert_eq!(std::fs::read_to_string(dir.join("party.txt")).unwrap().lines().next(), Some("Pikachu Lv. 25"));
        assert_eq!(std::fs::read_to_string(dir.join("badges.txt")).unwrap(), "3 badges");
        assert!(std::fs::read_to_string(dir.join("overlay.html")).unwrap().contains("width:1920px"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("overlay.json")).unwrap()).unwrap();
        let back = from_json(&v).unwrap();
        assert_eq!((back.party, back.events, back.caught, back.session), (d.party.clone(), d.events.clone(), 42, 47));
        // Unchanged: not rewritten.
        let t = std::fs::metadata(dir.join("game.txt")).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        write_files(&dir, &d, &Layout::standard(), &|_| None).unwrap();
        assert_eq!(std::fs::metadata(dir.join("game.txt")).unwrap().modified().unwrap(), t);
        assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
