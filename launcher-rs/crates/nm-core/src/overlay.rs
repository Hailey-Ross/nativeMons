//! Streamer overlay: the player's layouts, and the files OBS reads while a game runs (state\overlay).
//! Files only: nothing listens on the network. Save data comes from mon-bridge's `overlay` (else `summary`) and `dex`,
//! read from a copy of the save, never the save itself.

use crate::game_entry::GameEntry;
use crate::save_info::SaveInfo;
use crate::saves::DexGame;
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Each panel's key and its name in the launcher. The first three are cut-outs: a frame, see-through inside.
pub const KINDS: [(&str, &str); 11] = [("capture", "Game screen"), ("capture2", "Second screen"), ("cam", "Webcam"), ("party", "Party"), ("badges", "Badges"), ("stats", "Stats"), ("events", "Now playing and events"),
    ("game", "Now playing"), ("time", "Play time"), ("dex", "Pokedex"), ("trainer", "Trainer")];
pub fn kind_name(kind: &str) -> &'static str { KINDS.iter().find(|k| k.0 == kind).map_or("Panel", |k| k.1) }
pub fn is_cutout(kind: &str) -> bool { matches!(kind, "capture" | "capture2" | "cam") }

pub const PANEL_COLORS: [(&str, &str); 5] = [("Dark", "#1C1C1E"), ("Light", "#FFFFFF"), ("Navy", "#1B2A4A"), ("Plum", "#3A1F4D"), ("Forest", "#163A2B")];
pub const TEXT_COLORS: [(&str, &str); 3] = [("White", "#FFFFFF"), ("Dark", "#1C1C1E"), ("Cream", "#FAF6E6")];
/// "" is the running game's own color.
pub const ACCENT_COLORS: [(&str, &str); 8] = [("Game's color", ""), ("Red", "#E83E3A"), ("Orange", "#F08E1E"), ("Green", "#2EA44F"), ("Blue", "#287CE8"), ("Purple", "#7C54D6"), ("Teal", "#18A496"), ("Pink", "#E2488C")];
pub const TEXT_SIZES: [(&str, i32); 4] = [("Small", 80), ("Medium", 100), ("Large", 125), ("Huge", 150)];
pub const CANVASES: [(i32, i32); 3] = [(1920, 1080), (1280, 720), (2560, 1440)];
/// "game": the running game's colors and a pattern in the spirit of its menus. "dark": plain, in the panel colors.
pub const THEMES: [(&str, &str); 2] = [("Game's look", "game"), ("Plain dark", "dark")];
/// The game screen's shape; "auto" follows the running game's console.
pub const SHAPES: [(&str, &str); 6] = [("Auto", "auto"), ("Game Boy 10:9", "gb"), ("GBA 3:2", "gba"), ("DS 4:3", "ds"), ("3DS 5:3", "3ds"), ("Wide 16:9", "wide")];

/// Width over height of the game screen (the top one on a DS or 3DS).
pub fn aspect(shape: &str, console: &str) -> f32 {
    let s = if shape == "auto" { match console { "Game Boy" | "Game Boy Color" => "gb", "Game Boy Advance" => "gba", "Nintendo DS" => "ds", "Nintendo 3DS" => "3ds", _ => "wide" } } else { shape };
    match s { "gb" => 10.0 / 9.0, "gba" => 1.5, "ds" => 4.0 / 3.0, "3ds" => 5.0 / 3.0, _ => 16.0 / 9.0 }
}
pub fn two_screens(console: &str) -> bool { matches!(console, "Nintendo DS" | "Nintendo 3DS") }

/// A panel's place and size, in percent of the canvas.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel { pub kind: String, pub show: bool, pub x: f32, pub y: f32, pub w: f32, pub h: f32 }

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
    pub theme: String,
    /// The theme's background fills the canvas around the cut-outs (only while a game screen is shown).
    pub backdrop: bool,
    pub shape: String,
    /// Drawn in this order, the last on top.
    pub panels: Vec<Panel>,
}

/// A panel placed in pixels of a 1920 x 1080 canvas.
fn px(kind: &str, show: bool, x: f32, y: f32, w: f32, h: f32) -> Panel { Panel { kind: kind.into(), show, x: x / 19.2, y: y / 10.8, w: w / 19.2, h: h / 10.8 } }
fn r3(v: f32) -> f64 { (v as f64 * 1000.0).round() / 1000.0 }

impl Layout {
    fn base(name: &str, panels: Vec<Panel>) -> Layout {
        Layout { name: name.into(), width: 1920, height: 1080, panel: "#1C1C1E".into(), text: "#FFFFFF".into(), accent: String::new(), opacity: 100, font: 100, theme: "game".into(), backdrop: true, shape: "auto".into(), panels }
    }
    /// Game screen top left, webcam, badges, stats and events in a column on the right, the party along the bottom.
    pub fn bottom_bar() -> Layout {
        Layout::base("Bottom bar", vec![px("capture", true, 24.0, 24.0, 1200.0, 900.0), px("capture2", false, 1248.0, 24.0, 648.0, 365.0), px("cam", true, 1248.0, 24.0, 648.0, 365.0),
            px("badges", true, 1248.0, 405.0, 648.0, 150.0), px("stats", true, 1248.0, 571.0, 648.0, 90.0), px("events", true, 1248.0, 677.0, 648.0, 247.0), px("party", true, 24.0, 940.0, 1872.0, 116.0),
            px("game", false, 1248.0, 677.0, 648.0, 100.0), px("time", false, 1248.0, 571.0, 316.0, 110.0), px("dex", false, 1580.0, 571.0, 316.0, 110.0), px("trainer", false, 1248.0, 800.0, 648.0, 100.0)])
    }
    /// Game screen on the left, everything else in one column on the right, the party as two by three cards.
    pub fn side_column() -> Layout {
        Layout::base("Side column", vec![px("capture", true, 24.0, 24.0, 1320.0, 1032.0), px("capture2", false, 1360.0, 24.0, 536.0, 302.0), px("cam", true, 1360.0, 24.0, 536.0, 302.0),
            px("party", true, 1360.0, 342.0, 536.0, 380.0), px("badges", true, 1360.0, 738.0, 536.0, 70.0), px("stats", true, 1360.0, 824.0, 536.0, 80.0), px("events", true, 1360.0, 920.0, 536.0, 136.0),
            px("game", false, 1360.0, 920.0, 536.0, 100.0), px("time", false, 1360.0, 824.0, 260.0, 110.0), px("dex", false, 1636.0, 824.0, 260.0, 110.0), px("trainer", false, 1360.0, 700.0, 536.0, 100.0)])
    }
    /// DS and 3DS: the bottom screen top left with badges, stats and webcam under it, the top screen big on the right.
    pub fn dual_screen() -> Layout {
        Layout::base("Dual screen", vec![px("capture", true, 696.0, 24.0, 1200.0, 810.0), px("capture2", true, 24.0, 24.0, 640.0, 480.0), px("cam", true, 104.0, 770.0, 480.0, 270.0),
            px("badges", true, 24.0, 520.0, 640.0, 170.0), px("stats", true, 24.0, 700.0, 640.0, 60.0), px("events", true, 696.0, 848.0, 1200.0, 76.0), px("party", true, 696.0, 940.0, 1200.0, 116.0),
            px("game", false, 24.0, 520.0, 640.0, 100.0), px("time", false, 24.0, 640.0, 310.0, 110.0), px("dex", false, 354.0, 640.0, 310.0, 110.0), px("trainer", false, 24.0, 760.0, 640.0, 100.0)])
    }
    pub fn panel_mut(&mut self, kind: &str) -> Option<&mut Panel> { self.panels.iter_mut().find(|p| p.kind == kind) }
    pub fn panel(&self, kind: &str) -> Option<&Panel> { self.panels.iter().find(|p| p.kind == kind) }

    pub fn to_json(&self) -> Value {
        json!({ "name": self.name, "width": self.width, "height": self.height, "panel": self.panel, "text": self.text, "accent": self.accent, "opacity": self.opacity, "font": self.font,
            "theme": self.theme, "backdrop": self.backdrop, "shape": self.shape,
            "panels": self.panels.iter().map(|p| json!({ "kind": p.kind, "show": p.show, "x": r3(p.x), "y": r3(p.y), "w": r3(p.w), "h": r3(p.h) })).collect::<Vec<_>>() })
    }
    /// Anything missing or out of range takes the default layout's value, and every panel is there once. A layout
    /// from before the backdrop existed keeps none, so it never covers a game.
    pub fn from_json(v: &Value) -> Option<Layout> {
        let d = Layout::bottom_bar();
        let s = |k: &str, def: &str| v.get(k).and_then(|x| x.as_str()).map_or(def.to_string(), String::from);
        let n = |o: &Value, k: &str, def: i32, lo: i32, hi: i32| o.get(k).and_then(|x| x.as_i64()).map_or(def, |x| (x as i32).clamp(lo, hi));
        let f = |o: &Value, k: &str, def: f32, lo: f32, hi: f32| o.get(k).and_then(|x| x.as_f64()).map_or(def, |x| (x as f32).clamp(lo, hi));
        let name = s("name", "").trim().to_string();
        if name.is_empty() { return None; }
        let hex = |x: String, def: &str| if x.is_empty() || parse_hex(&x).is_some() { x } else { def.to_string() };
        let one_of = |x: String, list: &[(&str, &str)], def: &str| if list.iter().any(|t| t.1 == x) { x } else { def.to_string() };
        let mut panels: Vec<Panel> = Vec::new();
        for o in v.get("panels").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]) {
            let kind = o.get("kind").and_then(|x| x.as_str()).unwrap_or("");
            let Some(def) = d.panel(kind) else { continue };
            if panels.iter().any(|q| q.kind == kind) { continue; }
            let w = f(o, "w", def.w, 5.0, 100.0);
            let h = f(o, "h", def.h, 5.0, 100.0);
            panels.push(Panel { kind: kind.into(), show: o.get("show").and_then(|x| x.as_bool()).unwrap_or(def.show), x: f(o, "x", def.x, 0.0, 100.0 - w), y: f(o, "y", def.y, 0.0, 100.0 - h), w, h });
        }
        for def in &d.panels { if !panels.iter().any(|q| q.kind == def.kind) { panels.push(Panel { show: false, ..def.clone() }); } }
        Some(Layout { name, width: n(v, "width", 1920, 320, 7680), height: n(v, "height", 1080, 180, 4320), panel: hex(s("panel", &d.panel), &d.panel), text: hex(s("text", &d.text), &d.text), accent: hex(s("accent", ""), ""),
            opacity: n(v, "opacity", d.opacity, 0, 100), font: n(v, "font", d.font, 50, 200), theme: one_of(s("theme", "dark"), &THEMES, "dark"),
            backdrop: v.get("backdrop").and_then(|x| x.as_bool()).unwrap_or(false), shape: one_of(s("shape", "auto"), &SHAPES, "auto"), panels })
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

/// The saved layouts, the one in use, and the one DS and 3DS games use instead ("" for the same one)
/// (state\overlay-layouts.json).
#[derive(Clone, Debug, PartialEq)]
pub struct Layouts { pub current: usize, pub dual: String, pub all: Vec<Layout> }

impl Layouts {
    pub fn defaults() -> Layouts { Layouts { current: 0, dual: "Dual screen".into(), all: vec![Layout::bottom_bar(), Layout::side_column(), Layout::dual_screen()] } }
    pub fn file() -> PathBuf { crate::config::state().join("overlay-layouts.json") }
    pub fn parse(text: &str) -> Layouts {
        let Ok(v) = serde_json::from_str::<Value>(text) else { return Layouts::defaults() };
        let mut all: Vec<Layout> = Vec::new();
        for l in v.get("layouts").and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[]).iter().filter_map(Layout::from_json) {
            if !all.iter().any(|x| x.name.eq_ignore_ascii_case(&l.name)) { all.push(l); }
        }
        if all.is_empty() { return Layouts::defaults(); }
        let cur = v.get("current").and_then(|x| x.as_str()).unwrap_or("");
        let dual = v.get("dual").and_then(|x| x.as_str()).unwrap_or("");
        let dual = all.iter().find(|l| l.name == dual).map_or(String::new(), |l| l.name.clone());
        Layouts { current: all.iter().position(|l| l.name == cur).unwrap_or(0), dual, all }
    }
    pub fn load() -> Layouts { std::fs::read_to_string(Layouts::file()).map_or_else(|_| Layouts::defaults(), |t| Layouts::parse(&t)) }
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&json!({ "current": self.cur().name, "dual": self.dual, "layouts": self.all.iter().map(|l| l.to_json()).collect::<Vec<_>>() })).unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> { write_if_changed(&Layouts::file(), self.to_text().as_bytes()) }
    pub fn cur(&self) -> &Layout { &self.all[self.current.min(self.all.len() - 1)] }
    pub fn cur_mut(&mut self) -> &mut Layout { let i = self.current.min(self.all.len() - 1); &mut self.all[i] }
    /// The layout a game on this console uses.
    pub fn for_console(&self, console: &str) -> &Layout {
        if two_screens(console) { if let Some(l) = self.all.iter().find(|l| !self.dual.is_empty() && l.name == self.dual) { return l; } }
        self.cur()
    }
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
    /// False when the name is empty or taken.
    pub fn rename(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || self.all.iter().enumerate().any(|(i, l)| i != self.current && l.name.eq_ignore_ascii_case(name)) { return false; }
        if self.dual == self.cur().name { self.dual = name.to_string(); }
        self.cur_mut().name = name.to_string();
        true
    }
    pub fn delete_current(&mut self) -> bool {
        if self.all.len() < 2 { return false; }
        let gone = self.all.remove(self.current.min(self.all.len() - 1));
        if gone.name == self.dual { self.dual.clear(); }
        self.current = self.current.min(self.all.len() - 1);
        true
    }
    /// The next choice for DS and 3DS games: each layout, then the same one as the others.
    pub fn next_dual(&mut self) {
        let at = self.all.iter().position(|l| l.name == self.dual);
        self.dual = match at { None => self.all[0].name.clone(), Some(i) if i + 1 < self.all.len() => self.all[i + 1].name.clone(), Some(_) => String::new() };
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
    pn.x = if corner.is_multiple_of(2) { 2.0 } else { 98.0 - pn.w };
    pn.y = if corner < 2 { 2.0 } else { 98.0 - pn.h };
    pn.x = pn.x.clamp(0.0, 100.0 - pn.w);
    pn.y = pn.y.clamp(0.0, 100.0 - pn.h);
}
/// Which corner a panel sits in, if any.
pub fn corner_of(pn: &Panel) -> Option<usize> {
    (0..4).find(|&c| { let mut q = pn.clone(); to_corner(&mut q, c); (q.x - pn.x).abs() < 0.01 && (q.y - pn.y).abs() < 0.01 })
}
/// A slider's step on one of x, y, w, h: within the canvas, a size at least 5%, a place at least 1% (a slider at 0 reads Off).
pub fn nudge(pn: &mut Panel, what: char, by: i32) {
    let by = by as f32;
    match what {
        'x' => pn.x = (pn.x + by).clamp((100.0 - pn.w).min(1.0), 100.0 - pn.w),
        'y' => pn.y = (pn.y + by).clamp((100.0 - pn.h).min(1.0), 100.0 - pn.h),
        'w' => { pn.w = (pn.w + by).clamp(5.0, 100.0); pn.x = pn.x.min(100.0 - pn.w); }
        _ => { pn.h = (pn.h + by).clamp(5.0, 100.0); pn.y = pn.y.min(100.0 - pn.h); }
    }
}

// ---------- what the overlay shows ----------
/// A party Pokemon. `max_hp` 0: the save keeps no party stats (HP and status unknown).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mon { pub name: String, pub nick: String, pub level: i32, pub id: i32, pub shiny: bool, pub item: String, pub hp: i32, pub max_hp: i32, pub status: String }
impl Mon {
    pub fn shown_name(&self) -> &str { if self.nick.is_empty() { &self.name } else { &self.nick } }
    /// Its key in the sprite cache.
    pub fn sprite_key(&self) -> String { if self.shiny { format!("shiny/{}", self.id) } else { self.id.to_string() } }
}

/// One read of a save: mon-bridge's `overlay`, or `summary` (badge count only, party by name) where that isn't there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SaveRead {
    pub trainer: String,
    pub hours: i32,
    pub minutes: i32,
    pub badges: i32,
    /// -1 when only the count is known.
    pub badge_mask: i64,
    /// Badges the game has (0: none); -1 unknown.
    pub badge_slots: i32,
    pub caught: i32,
    pub party: Vec<Mon>,
}
impl SaveRead {
    pub fn from_info(i: &SaveInfo) -> SaveRead {
        SaveRead { trainer: i.trainer.clone(), hours: i.hours, minutes: i.minutes, badges: i.badges, badge_mask: -1, badge_slots: -1, caught: i.caught, party: parse_party(&i.party, &|_| 0) }
    }
    /// mon-bridge `overlay`'s output.
    pub fn from_bridge(out: &str) -> Option<SaveRead> {
        let mut lines = out.lines().map(|l| l.trim_end_matches('\r'));
        let f: Vec<&str> = lines.next()?.split('\t').collect();
        if f.len() < 6 { return None; }
        let mask: i64 = f[3].parse().ok()?;
        let mut r = SaveRead { trainer: f[0].into(), hours: f[1].parse().ok()?, minutes: f[2].parse().ok()?, badges: if mask >= 0 { mask.count_ones() as i32 } else { -1 }, badge_mask: mask, badge_slots: f[4].parse().ok()?, caught: f[5].parse().ok()?, party: Vec::new() };
        for l in lines {
            let m: Vec<&str> = l.split('\t').collect();
            if m.len() < 9 || r.party.len() >= 6 { continue; }
            let num = |s: &str| s.trim().parse::<i32>().unwrap_or(0);
            r.party.push(Mon { id: num(m[0]), name: m[1].into(), nick: m[2].into(), level: num(m[3]), shiny: m[4] == "1", item: m[5].into(), hp: num(m[6]), max_hp: num(m[7]), status: m[8].into() });
        }
        Some(r)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Data {
    pub game: String,
    pub game_id: String,
    pub console: String,
    pub playing: bool,
    /// A save has been read (else only the game and session show).
    pub read: bool,
    pub trainer: String,
    pub hours: i32,
    pub minutes: i32,
    /// Minutes in this session, from the launcher's clock.
    pub session: i64,
    pub badges: i32,
    pub badge_mask: i64,
    pub badge_slots: i32,
    pub caught: i32,
    pub seen: i32,
    pub party: Vec<Mon>,
    pub caught_ids: BTreeSet<i32>,
    pub shiny_ids: BTreeSet<i32>,
    /// Newest first.
    pub events: Vec<String>,
}
impl Default for Data {
    fn default() -> Data {
        Data { game: String::new(), game_id: String::new(), console: String::new(), playing: false, read: false, trainer: String::new(), hours: 0, minutes: 0, session: 0, badges: -1, badge_mask: -1, badge_slots: -1,
            caught: -1, seen: -1, party: Vec::new(), caught_ids: BTreeSet::new(), shiny_ids: BTreeSet::new(), events: Vec::new() }
    }
}
pub const MAX_EVENTS: usize = 6;

impl Data {
    /// What the layout editor shows before any game has been played with the overlay on.
    pub fn sample() -> Data {
        let m = |name: &str, nick: &str, level: i32, id: i32, hp: i32, max_hp: i32, status: &str, shiny: bool, item: &str| Mon { name: name.into(), nick: nick.into(), level, id, shiny, item: item.into(), hp, max_hp, status: status.into() };
        Data { game: "Pokemon Red".into(), game_id: "red".into(), console: "Game Boy".into(), playing: true, read: true, trainer: "RED".into(), hours: 12, minutes: 34, session: 47, badges: 3, badge_mask: 0b111, badge_slots: 8, caught: 42, seen: 67,
            party: vec![m("Pikachu", "SPARKY", 25, 25, 52, 58, "", false, ""), m("Charmeleon", "", 24, 5, 31, 71, "PSN", false, ""), m("Pidgeotto", "", 22, 17, 60, 64, "", true, ""), m("Geodude", "ROCKY", 18, 74, 0, 45, "", false, ""), m("Butterfree", "", 16, 12, 40, 49, "", false, "")],
            events: vec!["Caught Geodude".into(), "Badge 3 earned".into(), "Pikachu reached level 25".into()], ..Data::default() }
    }
    pub fn played(&self) -> String { format!("{}h {:02}m", self.hours, self.minutes) }
    pub fn session_text(&self) -> String { format!("{}h {:02}m", self.session / 60, self.session % 60) }
    pub fn badges_text(&self) -> String { if self.badges < 0 { "-".into() } else if self.badges == 1 { "1 badge".into() } else { format!("{} badges", self.badges) } }
    pub fn dex_text(&self) -> String {
        match (self.caught >= 0, self.seen >= 0) { (true, true) => format!("Caught {}, seen {}", self.caught, self.seen), (true, false) => format!("Caught {}", self.caught), _ => "-".into() }
    }
    /// The badge case: how many badges the game has (8, 16 with Kanto's, 0 where there are none), and which are earned.
    pub fn badge_case(&self) -> (i32, i64) {
        let slots = if self.badge_slots >= 0 { self.badge_slots } else {
            match (self.console.as_str(), self.game_id.as_str()) {
                ("Game Boy Color", _) | (_, "heartgold" | "soulsilver") => 16,
                (_, "sun" | "moon" | "ultrasun" | "ultramoon") => 0,
                _ => 8,
            }
        };
        let mask = if self.badge_mask >= 0 { self.badge_mask } else if self.badges > 0 { (1i64 << self.badges.min(16)) - 1 } else { 0 };
        (slots, mask)
    }
    /// A save read: its numbers, party and Pokedex, and what changed since the last read as events.
    pub fn apply(&mut self, r: &SaveRead, dex: Option<&DexGame>, id_of: &dyn Fn(&str) -> i32, name_of: &dyn Fn(i32) -> String) {
        let mut new = self.clone();
        new.read = true;
        new.trainer = r.trainer.clone();
        new.hours = r.hours;
        new.minutes = r.minutes;
        new.badges = r.badges;
        new.badge_mask = r.badge_mask;
        new.badge_slots = r.badge_slots;
        new.party = r.party.iter().take(6).map(|m| { let mut m = m.clone(); if m.id <= 0 && m.name != "Egg" { m.id = id_of(&m.name); } m }).collect();
        match dex {
            Some(d) => { new.caught = d.caught.len() as i32; new.seen = d.seen.len() as i32; new.caught_ids = d.caught.clone(); new.shiny_ids = d.shiny.clone(); }
            None => { new.caught = r.caught; new.seen = -1; }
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
            Some((n, l)) => Mon { name: n.to_string(), level: l, id: id_of(n), ..Mon::default() },
            None => Mon { name: one.to_string(), id: id_of(one), ..Mon::default() },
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
        if let Some(i) = left.iter().position(|o| o.name == m.name && o.nick == m.nick) {
            if m.level > left[i].level { lvl.push(format!("{} reached level {}", m.shown_name(), m.level)); }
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

/// The save the running game writes as it plays: eidos plays a copy in its profile until it closes, and Gen1Recomp
/// its own slot even where the save is shared. Asks Gen1Recomp: off the UI thread.
pub fn live_save_file(g: &GameEntry) -> Option<PathBuf> {
    if g.engine() == "eidos" { return Some(crate::play_prep::eidos_slot(g)); }
    if g.engine() == "nativeplat" {
        // Named before the first save too: the overlay asks once per session.
        return Some(crate::play_prep::nativeplat_slot(g));
    }
    if crate::saves::exports_slot(g) {
        let slot = crate::saves::gen1_slot(g, &format!("active {}", g.gen1.clone().unwrap_or_default()));
        if let Some(f) = crate::saves::gen1_slot_file(g, slot.as_deref()) { return Some(f); }
    }
    save_file(g)
}

/// mon-bridge `overlay` on a save; None when it can't (an older mon-bridge, a save it can't read, nothing saved yet).
pub fn bridge_read(file: &Path) -> Option<SaveRead> {
    if !crate::config::mon_bridge().is_file() || crate::save_guard::is_blank(file) { return None; }
    let (o, code) = crate::save_guard::bridge(&format!("overlay \"{}\"", file.display()));
    if code != 0 { return None; }
    SaveRead::from_bridge(&o)
}

/// The playing game's save read; a GBA game's Gen1Recomp slot through an export of it.
pub fn read_live(g: &GameEntry, file: &Path, work: &Path) -> Option<(SaveRead, Option<DexGame>)> {
    if file.extension().is_some_and(|e| e.eq_ignore_ascii_case("lua")) && crate::saves::exports_slot(g) {
        return read_save(Path::new(&crate::saves::gen1_export(g).0?), work);
    }
    read_save(file, work)
}
/// Reads a save for the overlay from a copy in `work`, deleted after. None when it doesn't read (half written, empty).
pub fn read_save(file: &Path, work: &Path) -> Option<(SaveRead, Option<DexGame>)> {
    std::fs::create_dir_all(work).ok()?;
    let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "sav".into());
    let lua = ext.eq_ignore_ascii_case("lua");
    let copy = work.join(format!("{}.{}", crate::proc::new_guid(), ext));
    std::fs::copy(file, &copy).ok()?;
    let read = if lua { None } else { bridge_read(&copy) }.or_else(|| crate::save_info::read_save_info(&copy).map(|i| SaveRead::from_info(&i)));
    let dex = if read.is_some() && !lua { crate::saves::dex_of(&copy) } else { None };
    let _ = std::fs::remove_file(&copy);
    read.map(|r| (r, dex))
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
    let (slots, mask) = d.badge_case();
    json!({
        "game": d.game, "gameId": d.game_id, "console": d.console, "playing": d.playing, "saveRead": d.read, "trainer": d.trainer,
        "playTime": { "hours": d.hours, "minutes": d.minutes }, "sessionMinutes": d.session,
        "badges": d.badges, "badgeSlots": slots, "badgesEarned": (0..slots).map(|i| mask >> i & 1 == 1).collect::<Vec<_>>(), "badgeMask": d.badge_mask, "caught": d.caught, "seen": d.seen,
        "party": d.party.iter().enumerate().map(|(i, m)| json!({ "name": m.name, "nickname": m.nick, "level": m.level, "dex": m.id, "shiny": m.shiny, "item": m.item,
            "hp": if m.max_hp > 0 { json!(m.hp) } else { Value::Null }, "maxHp": if m.max_hp > 0 { json!(m.max_hp) } else { Value::Null }, "status": m.status, "sprite": format!("party-{}.png", i + 1) })).collect::<Vec<_>>(),
        "events": d.events, "layout": layout,
    })
}
/// Reads the last overlay.json back (the editor's preview when no game runs).
pub fn from_json(v: &Value) -> Option<Data> {
    let s = |o: &Value, k: &str| o.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let n = |o: &Value, k: &str, def: i64| o.get(k).and_then(|x| x.as_i64()).unwrap_or(def);
    let game = s(v, "game");
    if game.is_empty() { return None; }
    let party = v.get("party").and_then(|x| x.as_array()).map(|a| a.iter().map(|m| Mon { name: s(m, "name"), nick: s(m, "nickname"), level: n(m, "level", 0) as i32, id: n(m, "dex", 0) as i32,
        shiny: m.get("shiny").and_then(|x| x.as_bool()).unwrap_or(false), item: s(m, "item"), hp: n(m, "hp", 0) as i32, max_hp: n(m, "maxHp", 0) as i32, status: s(m, "status") }).collect()).unwrap_or_default();
    let pt = v.get("playTime").cloned().unwrap_or(Value::Null);
    Some(Data { game, game_id: s(v, "gameId"), console: s(v, "console"), playing: v.get("playing").and_then(|x| x.as_bool()).unwrap_or(false), read: v.get("saveRead").and_then(|x| x.as_bool()).unwrap_or(false), trainer: s(v, "trainer"),
        hours: n(&pt, "hours", 0) as i32, minutes: n(&pt, "minutes", 0) as i32, session: n(v, "sessionMinutes", 0), badges: n(v, "badges", -1) as i32, badge_mask: n(v, "badgeMask", -1), badge_slots: n(v, "badgeSlots", -1) as i32,
        caught: n(v, "caught", -1) as i32, seen: n(v, "seen", -1) as i32,
        party, events: v.get("events").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|e| e.as_str().map(String::from)).collect()).unwrap_or_default(), ..Data::default() })
}
pub fn last_written() -> Option<Data> { std::fs::read_to_string(folder().join("overlay.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| from_json(&v)) }

/// The text files, one value each, for OBS text sources.
pub fn text_files(d: &Data) -> Vec<(&'static str, String)> {
    let party = d.party.iter().map(|m| if m.level > 0 { format!("{} Lv. {}", m.shown_name(), m.level) } else { m.shown_name().to_string() }).collect::<Vec<_>>().join("\n");
    vec![("game.txt", d.game.clone()), ("trainer.txt", d.trainer.clone()), ("play-time.txt", if d.read { d.played() } else { String::new() }), ("session.txt", d.session_text()),
        ("badges.txt", if d.read { d.badges_text() } else { String::new() }), ("pokedex.txt", if d.read { d.dex_text() } else { String::new() }), ("party.txt", party), ("events.txt", d.events.join("\n"))]
}

/// A page showing the picture `src` beside it, picked up again each 2 seconds, for an OBS browser source on a local
/// file: overlay.html for the whole layout, panels\<kind>.html for one panel.
pub fn html(src: &str, width: i32, height: i32) -> String {
    format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>nativeMons overlay</title>\n<style>html,body{{margin:0;background:transparent;overflow:hidden}}img{{display:block;width:{w}px;height:{h}px}}</style></head>\n<body><img id=\"o\" src=\"{src}\" alt=\"\">\n<script>\nconst o=document.getElementById('o');\nsetInterval(()=>{{const n=new Image();n.onload=()=>{{o.src=n.src;}};n.src='{src}?'+Date.now();}},2000);\n</script></body></html>\n", w = width, h = height, src = src)
}

pub fn panels_folder(dir: &Path) -> PathBuf { dir.join("panels") }
/// panels\<kind>.png and <kind>.html for each shown panel, each its own OBS source; `png` gives the picture and its
/// size. A hidden panel's files are removed.
pub fn write_panels(dir: &Path, layout: &Layout, png: &mut dyn FnMut(&Panel) -> Option<(Vec<u8>, i32, i32)>) -> std::io::Result<()> {
    let pd = panels_folder(dir);
    for pn in &layout.panels {
        let (pic, page) = (pd.join(format!("{}.png", pn.kind)), pd.join(format!("{}.html", pn.kind)));
        match if pn.show { png(pn) } else { None } {
            Some((bytes, w, h)) => {
                write_if_changed(&pic, &bytes)?;
                write_if_changed(&page, html(&format!("{}.png", pn.kind), w, h).as_bytes())?;
            }
            None => { for f in [&pic, &page] { if f.exists() { std::fs::remove_file(f)?; } } }
        }
    }
    Ok(())
}

/// Every file but overlay.png and the panels: the JSON, the text files, party-1.png to party-6.png (copies from the sprite cache, an
/// empty picture where nobody is), and overlay.html.
pub fn write_files(dir: &Path, d: &Data, layout: &Layout, sprite: &dyn Fn(&Mon) -> Option<PathBuf>) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    write_if_changed(&dir.join("overlay.json"), serde_json::to_string_pretty(&to_json(d, &layout.name)).unwrap_or_default().as_bytes())?;
    for (name, text) in text_files(d) { write_if_changed(&dir.join(name), text.as_bytes())?; }
    for i in 0..6 {
        let pic = d.party.get(i).filter(|m| m.id > 0).and_then(sprite).and_then(|f| std::fs::read(f).ok());
        write_if_changed(&dir.join(format!("party-{}.png", i + 1)), pic.as_deref().unwrap_or(&EMPTY_PNG))?;
    }
    write_if_changed(&dir.join("overlay.html"), html("overlay.png", layout.width, layout.height).as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch(tag: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("nm-overlay-{}-{}", tag, std::process::id())); let _ = std::fs::remove_dir_all(&d); d }

    #[test]
    fn layouts_round_trip_and_fill_in() {
        let mut ls = Layouts::defaults();
        assert_eq!(ls.all.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), vec!["Bottom bar", "Side column", "Dual screen"]);
        ls.add_copy();
        assert_eq!(ls.cur().name, "Bottom bar copy");
        assert!(ls.rename("Nuzlocke run"));
        assert!(!ls.rename("bottom bar"), "a name another layout has");
        nudge(ls.cur_mut().panel_mut("party").unwrap(), 'w', 50);
        assert_eq!(ls.cur().panel("party").unwrap().w, 100.0);
        assert_eq!(ls.cur().panel("party").unwrap().x, 0.0, "kept on the canvas");
        let back = Layouts::parse(&ls.to_text());
        assert_eq!(back.to_text(), ls.to_text());
        assert_eq!((back.current, back.dual.as_str()), (3, "Dual screen"));
        // Bad values clamp, unknown panels drop, missing ones come back hidden, a bad color falls back, and an old
        // layout gets no backdrop.
        let odd = Layouts::parse(r#"{"current":"x","layouts":[{"name":"x","opacity":400,"panel":"red","theme":"neon","panels":[{"kind":"party","x":90,"w":30},{"kind":"radio"}]}]}"#);
        let l = odd.cur();
        assert_eq!((l.opacity, l.panel.as_str(), l.panels.len(), l.theme.as_str(), l.backdrop, odd.dual.as_str()), (100, "#1C1C1E", KINDS.len(), "dark", false, ""));
        assert_eq!((l.panels[0].kind.as_str(), l.panels[0].x, l.panels[0].w), ("party", 70.0, 30.0));
        assert!(!l.panel("capture").unwrap().show);
        assert_eq!(Layouts::parse("not json"), Layouts::defaults());
        assert!(ls.delete_current() && ls.delete_current() && ls.delete_current());
        assert!(!ls.delete_current(), "the last one stays");
    }

    #[test]
    fn ds_games_use_their_own_layout() {
        let mut ls = Layouts::defaults();
        assert_eq!(ls.for_console("Game Boy Advance").name, "Bottom bar");
        assert_eq!(ls.for_console("Nintendo 3DS").name, "Dual screen");
        ls.current = 2;
        assert!(ls.rename("Two screens"));
        assert_eq!(ls.dual, "Two screens", "follows a rename");
        ls.next_dual();
        assert_eq!(ls.dual, "");
        assert_eq!(ls.for_console("Nintendo DS").name, "Two screens", "the one in use");
        ls.next_dual();
        assert_eq!(ls.dual, "Bottom bar");
        ls.current = 0;
        ls.delete_current();
        assert_eq!(ls.dual, "", "deleted with its layout");
        assert!((aspect("auto", "Game Boy") - 10.0 / 9.0).abs() < 1e-6 && aspect("auto", "Nintendo 3DS") == 5.0 / 3.0 && aspect("gba", "Nintendo 3DS") == 1.5);
    }

    #[test]
    fn panels_move_corner_and_order() {
        let mut l = Layout::bottom_bar();
        let pn = l.panel_mut("dex").unwrap();
        to_corner(pn, 0);
        assert_eq!((pn.x, pn.y, corner_of(pn)), (2.0, 2.0, Some(0)));
        to_corner(pn, 3);
        assert_eq!(corner_of(pn), Some(3));
        nudge(pn, 'x', -5);
        assert_eq!(corner_of(pn), None);
        assert!(reorder(&mut l, "capture", 1));
        assert_eq!(l.panels[1].kind, "capture");
        assert!(!reorder(&mut l, "capture2", -1), "already first");
        assert_eq!(parse_hex("#a0B1c2"), Some((160, 177, 194)));
        assert_eq!(parse_hex("12345"), None);
    }

    #[test]
    fn bridge_output_reads() {
        let out = "MAY\t12\t5\t5\t8\t40\r\n25\tPikachu\tSPARKY\t25\t1\tLight Ball\t52\t58\tPAR\n0\tEgg\t\t0\t0\t\t\t\t\n6\tCharizard\t\t50\t0\t\t\t\t\n";
        let r = SaveRead::from_bridge(out).unwrap();
        assert_eq!((r.trainer.as_str(), r.hours, r.minutes, r.badges, r.badge_mask, r.badge_slots, r.caught), ("MAY", 12, 5, 2, 5, 8, 40));
        assert_eq!(r.party[0], Mon { name: "Pikachu".into(), nick: "SPARKY".into(), level: 25, id: 25, shiny: true, item: "Light Ball".into(), hp: 52, max_hp: 58, status: "PAR".into() });
        assert_eq!((r.party[1].name.as_str(), r.party[1].id), ("Egg", 0));
        assert_eq!((r.party[2].max_hp, r.party[2].status.as_str()), (0, ""), "no party stats");
        assert!(SaveRead::from_bridge("usage: mon-bridge list").is_none());
        let mut d = Data { game_id: "crystal".into(), console: "Game Boy Color".into(), ..Data::default() };
        assert_eq!(d.badge_case(), (16, 0));
        d.apply(&r, None, &|_| 0, &|i| i.to_string());
        assert_eq!(d.badge_case(), (8, 5), "the save's own count wins");
        d.badge_slots = -1;
        d.badge_mask = -1;
        d.badges = 3;
        assert_eq!(d.badge_case(), (16, 7), "only a count: the first ones");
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
        let info = |badges: i32, party: &str| SaveRead::from_info(&SaveInfo { trainer: "RED".into(), party: party.into(), hours: 1, minutes: 5, badges, caught: 9 });
        let dex = |c: &[i32], s: &[i32]| DexGame { caught: c.iter().copied().collect(), seen: c.iter().copied().collect(), shiny: s.iter().copied().collect(), ..DexGame::default() };
        d.apply(&info(0, "Pikachu 12"), Some(&dex(&[1, 4, 7, 10, 13, 16, 19, 21, 23], &[])), &id_of, &name_of);
        assert!(d.events.is_empty(), "the first read is the start, not news");
        assert_eq!((d.caught, d.seen, d.party.len(), d.party[0].id), (9, 9, 1, 25));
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
        write_files(&dir, &d, &Layout::bottom_bar(), &move |m| if m.sprite_key() == "25" { Some(s.clone()) } else { None }).unwrap();
        assert_eq!(std::fs::read(dir.join("party-1.png")).unwrap(), b"pic");
        assert_eq!(std::fs::read(dir.join("party-6.png")).unwrap(), EMPTY_PNG);
        assert_eq!(std::fs::read_to_string(dir.join("party.txt")).unwrap().lines().next(), Some("SPARKY Lv. 25"));
        assert_eq!(std::fs::read_to_string(dir.join("badges.txt")).unwrap(), "3 badges");
        assert!(std::fs::read_to_string(dir.join("overlay.html")).unwrap().contains("width:1920px"));
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("overlay.json")).unwrap()).unwrap();
        assert_eq!(v["badgesEarned"].as_array().unwrap().len(), 8);
        let back = from_json(&v).unwrap();
        assert_eq!((back.party, back.events, back.caught, back.session, back.badge_mask), (d.party.clone(), d.events.clone(), 42, 47, 0b111));
        // Unchanged: not rewritten.
        let t = std::fs::metadata(dir.join("game.txt")).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        write_files(&dir, &d, &Layout::bottom_bar(), &|_| None).unwrap();
        assert_eq!(std::fs::metadata(dir.join("game.txt")).unwrap().modified().unwrap(), t);
        assert!(!std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn panels_get_their_own_files() {
        let dir = scratch("panels");
        let mut l = Layout::bottom_bar();
        let mut asked = Vec::new();
        let mut png = |p: &Panel| { asked.push(p.kind.clone()); Some((p.kind.as_bytes().to_vec(), (p.w * 19.2).round() as i32, (p.h * 10.8).round() as i32)) };
        write_panels(&dir, &l, &mut png).unwrap();
        let shown: Vec<String> = l.panels.iter().filter(|p| p.show).map(|p| p.kind.clone()).collect();
        assert_eq!(asked, shown, "only shown panels are drawn");
        let pd = panels_folder(&dir);
        assert_eq!(std::fs::read(pd.join("party.png")).unwrap(), b"party");
        let page = std::fs::read_to_string(pd.join("party.html")).unwrap();
        assert!(page.contains("src=\"party.png\"") && page.contains("'party.png?'") && page.contains("width:1872px;height:116px"), "{}", page);
        assert!(!pd.join("trainer.png").exists() && !pd.join("trainer.html").exists(), "hidden");
        // Hidden later: its old files go, the rest stay.
        l.panel_mut("party").unwrap().show = false;
        write_panels(&dir, &l, &mut |p: &Panel| Some((p.kind.as_bytes().to_vec(), 10, 10))).unwrap();
        assert!(!pd.join("party.png").exists() && !pd.join("party.html").exists());
        assert!(pd.join("badges.png").exists() && pd.join("badges.html").exists());
        assert!(!std::fs::read_dir(&pd).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".part")));
        assert!(html("overlay.png", 1920, 1080).contains("src=\"overlay.png\""));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
