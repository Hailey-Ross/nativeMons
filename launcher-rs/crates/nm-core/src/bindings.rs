//! Per-game controller buttons: which pad input presses each console button. Stored as state/controls/<game>.txt
//! (action=input, SDL gamepad names); no file means Settings' button layout (state/button-layout.txt), or the engine's own map. Each engine's settings writer asks `wanted`.
use crate::config;
use crate::game_entry::GameEntry;
use std::path::PathBuf;

/// SDL gamepad names, in SDL's button order, then the triggers.
pub const INPUTS: [&str; 17] = ["a", "b", "x", "y", "back", "guide", "start", "leftstick", "rightstick", "leftshoulder", "rightshoulder", "dpup", "dpdown", "dpleft", "dpright", "lefttrigger", "righttrigger"];
const DS: [&str; 12] = ["a", "b", "x", "y", "l", "r", "start", "select", "up", "down", "left", "right"];
const CTR: [&str; 14] = ["a", "b", "x", "y", "l", "r", "zl", "zr", "start", "select", "up", "down", "left", "right"];

/// The engines whose settings take a controller map, by the name they go by in the launcher.
pub fn kind(g: &GameEntry) -> Option<&'static str> {
    match g.engine().as_str() {
        "fulldex" if g.is_ds() => Some("fulldex"),
        "nativeplat" => Some("nativeplat"),
        "eidos" => Some("eidos"),
        "recomp" => Some("zakuro"),
        "3ds" => Some("azahar"),
        _ => None,
    }
}
/// Why a game's buttons can't be changed here (None: they can).
pub fn unsupported(g: &GameEntry) -> Option<&'static str> {
    if kind(g).is_some() { return None; }
    Some(match g.engine().as_str() {
        "gen1" => "Gen1Recomp adds buttons but can't take its own away, so change them in the game's Options, under Controls.",
        "fulldex" => "The GBA player's buttons are fixed.",
        _ => "This engine's buttons can't be changed here.",
    })
}
pub fn actions(g: &GameEntry) -> &'static [&'static str] { if matches!(kind(g), Some("zakuro" | "azahar")) { &CTR } else { &DS } }
pub fn action_label(a: &str) -> String {
    match a { "start" => "Start".into(), "select" => "Select".into(), "up" => "Up".into(), "down" => "Down".into(), "left" => "Left".into(), "right" => "Right".into(), x => x.to_uppercase() }
}
/// By the letters printed on the buttons: A on the pad's A, and so on.
pub fn default_input(a: &str) -> &'static str {
    match a {
        "a" => "a", "b" => "b", "x" => "x", "y" => "y", "l" => "leftshoulder", "r" => "rightshoulder", "zl" => "lefttrigger", "zr" => "righttrigger",
        "start" => "start", "select" => "back", "up" => "dpup", "down" => "dpdown", "left" => "dpleft", _ => "dpright",
    }
}

/// Settings' button layout for every game: where A, B, X and Y sit on the pad, and the names shown for its buttons.
/// A game's own map still wins. Engine: no map unless a game has its own (as before layouts).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Layout { #[default] Engine, Nintendo, Xbox, NintendoSwapped }
pub const LAYOUTS: [Layout; 4] = [Layout::Engine, Layout::Nintendo, Layout::Xbox, Layout::NintendoSwapped];
impl Layout {
    fn key(self) -> &'static str { match self { Layout::Engine => "engine", Layout::Nintendo => "nintendo", Layout::Xbox => "xbox", Layout::NintendoSwapped => "nintendo-ab" } }
    pub fn from_key(k: &str) -> Layout { LAYOUTS.into_iter().find(|l| l.key() == k.trim()).unwrap_or_default() }
    pub fn name(self) -> &'static str { match self { Layout::Engine => "Each engine's own", Layout::Nintendo => "Nintendo", Layout::Xbox => "Xbox", Layout::NintendoSwapped => "Nintendo, A and B swapped" } }
    pub fn next(self) -> Layout { LAYOUTS[(LAYOUTS.iter().position(|l| *l == self).unwrap_or(0) + 1) % LAYOUTS.len()] }
    /// The pad input a console button starts on. Nintendo: by position, as on the console (A on the right).
    pub fn input(self, action: &str) -> &'static str {
        match (self, action) {
            (Layout::Nintendo, "a") => "b", (Layout::Nintendo, "b") => "a",
            (Layout::Nintendo | Layout::NintendoSwapped, "x") => "y", (Layout::Nintendo | Layout::NintendoSwapped, "y") => "x",
            _ => default_input(action),
        }
    }
    /// The button names shown: the layout's, or the connected controller's for the engine's own.
    pub fn family(self, detected: Family) -> Family {
        match self { Layout::Engine => detected, Layout::Xbox => Family::Xbox, Layout::Nintendo | Layout::NintendoSwapped => Family::Nintendo }
    }
}
pub fn layout() -> Layout { Layout::from_key(&config::read("button-layout.txt", "engine")) }
pub fn set_layout(l: Layout) { config::write("button-layout.txt", l.key()); crate::report::count("controls.changed"); }
/// Every action on the layout's input.
pub fn layout_map(actions: &[&str], l: Layout) -> Vec<(String, String)> { actions.iter().map(|a| (a.to_string(), l.input(a).to_string())).collect() }

fn file(g: &GameEntry) -> PathBuf { config::state().join("controls").join(format!("{}.txt", g.id)) }
/// The game's own map, every action filled in (missing ones from the layout), or None for the layout's.
pub fn load(g: &GameEntry) -> Option<Vec<(String, String)>> {
    let t = std::fs::read_to_string(file(g)).ok()?;
    let set: Vec<(String, String)> = config::lines(&t).iter().filter_map(|l| l.split_once('=')).filter(|(_, v)| INPUTS.contains(v) || *v == "none").map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    if set.is_empty() { return None; }
    let l = layout();
    Some(actions(g).iter().map(|a| (a.to_string(), set.iter().find(|(k, _)| k == a).map_or(l.input(a).to_string(), |(_, v)| v.clone()))).collect())
}
/// The map the engine gets: the game's own, else the layout's (None: the engine's own).
pub fn in_use(g: &GameEntry) -> Option<Vec<(String, String)>> {
    load(g).or_else(|| match layout() { Layout::Engine => None, l => Some(layout_map(actions(g), l)) })
}
pub fn starting_map(g: &GameEntry) -> Vec<(String, String)> { in_use(g).unwrap_or_else(|| layout_map(actions(g), Layout::Engine)) }
pub fn save(g: &GameEntry, map: &[(String, String)]) -> std::io::Result<()> {
    std::fs::create_dir_all(file(g).parent().unwrap())?;
    config::write_all_lines(&file(g), &map.iter().map(|(a, i)| format!("{}={}", a, i)).collect::<Vec<_>>())
}
pub fn reset(g: &GameEntry) { let _ = std::fs::remove_file(file(g)); }
/// Gives `action` the input; an action that had it takes the old one, so no input presses two buttons.
pub fn assign(map: &mut [(String, String)], action: &str, input: &str) {
    let Some(old) = map.iter().find(|(a, _)| a == action).map(|(_, i)| i.clone()) else { return };
    for (a, i) in map.iter_mut() {
        if a == action { *i = input.to_string(); } else if i == input { *i = old.clone(); }
    }
}

/// Button names by the controller's maker: SDL calls its buttons by position (a is the bottom one).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Family { #[default] Xbox, PlayStation, Nintendo }
pub fn input_label(i: &str, f: Family) -> String {
    use Family::*;
    let s = match (i, f) {
        ("a", Xbox) => "A", ("b", Xbox) => "B", ("x", Xbox) => "X", ("y", Xbox) => "Y",
        ("a", PlayStation) => "Cross", ("b", PlayStation) => "Circle", ("x", PlayStation) => "Square", ("y", PlayStation) => "Triangle",
        ("a", Nintendo) => "B", ("b", Nintendo) => "A", ("x", Nintendo) => "Y", ("y", Nintendo) => "X",
        ("back", Xbox) => "View", ("back", PlayStation) => "Create", ("back", Nintendo) => "Minus",
        ("start", Xbox) => "Menu", ("start", PlayStation) => "Options", ("start", Nintendo) => "Plus",
        ("guide", Xbox) => "Xbox button", ("guide", PlayStation) => "PS button", ("guide", Nintendo) => "Home",
        ("leftshoulder", Xbox) => "LB", ("leftshoulder", PlayStation) => "L1", ("leftshoulder", Nintendo) => "L",
        ("rightshoulder", Xbox) => "RB", ("rightshoulder", PlayStation) => "R1", ("rightshoulder", Nintendo) => "R",
        ("lefttrigger", Xbox) => "LT", ("lefttrigger", PlayStation) => "L2", ("lefttrigger", Nintendo) => "ZL",
        ("righttrigger", Xbox) => "RT", ("righttrigger", PlayStation) => "R2", ("righttrigger", Nintendo) => "ZR",
        ("leftstick", PlayStation) => "L3", ("rightstick", PlayStation) => "R3",
        ("leftstick", _) => "Left stick press", ("rightstick", _) => "Right stick press",
        ("dpup", _) => "D-pad up", ("dpdown", _) => "D-pad down", ("dpleft", _) => "D-pad left", ("dpright", _) => "D-pad right",
        ("none", _) => "Nothing",
        (x, _) => x,
    };
    s.to_string()
}

/// The setting each engine keeps an action under, and how it names an input.
pub fn engine_key(kind: &str, action: &str) -> String {
    match kind {
        "fulldex" => format!("map_pad_{}", action),
        "azahar" => format!("profiles\\1\\button_{}", action),
        _ => action.to_string(),
    }
}
pub fn engine_value(kind: &str, input: &str) -> String {
    let idx = INPUTS.iter().position(|x| *x == input);
    match kind {
        "fulldex" => match input { "leftstick" => "ls", "rightstick" => "rs", "leftshoulder" => "lb", "rightshoulder" => "rb", "dpup" => "up", "dpdown" => "down", "dpleft" => "left", "dpright" => "right", "lefttrigger" => "lt", "righttrigger" => "rt", x => x }.to_string(),
        // SDL's own names; the triggers are axes, and nothing is an empty list.
        "eidos" => match input { "lefttrigger" | "righttrigger" => format!("{}+", input), "none" => String::new(), x => x.to_string() },
        "zakuro" => format!("\"{}\"", match input {
            "a" => "South", "b" => "East", "x" => "West", "y" => "North", "back" => "Select", "guide" => "Mode", "start" => "Start", "leftstick" => "LeftThumb", "rightstick" => "RightThumb",
            "leftshoulder" => "LeftTrigger", "rightshoulder" => "RightTrigger", "dpup" => "DPadUp", "dpdown" => "DPadDown", "dpleft" => "DPadLeft", "dpright" => "DPadRight",
            "lefttrigger" => "LeftTrigger2", "righttrigger" => "RightTrigger2", _ => "Unknown" }),
        "azahar" => {
            let part = match input { "lefttrigger" => "axis:4,direction:+,threshold:0.5".to_string(), "righttrigger" => "axis:5,direction:+,threshold:0.5".to_string(), _ => format!("button:{}", idx.unwrap_or(0)) };
            let joined = format!("api:controller,engine:sdl,guid:0,maptype:all,port:0,{}", part);
            let mut parts: Vec<&str> = joined.split(',').collect();
            parts.sort_by(|a, b| crate::save_guard::ordinal(a, b));
            format!("\"{}\"", parts.join(","))
        }
        _ => input.to_string(),
    }
}
/// eidos replaces a button's whole list: the directions keep its left stick beside the map's input.
fn eidos_stick(action: &str) -> Option<&'static str> { match action { "up" => Some("lefty-"), "down" => Some("lefty+"), "left" => Some("leftx-"), "right" => Some("leftx+"), _ => None } }
/// Settings an engine keeps beside the buttons: eidos's "custom" stops its own A/B swap undoing the map.
fn extra_keys(kind: &str) -> &'static [&'static str] { if kind == "eidos" { &["custom"] } else { &[] } }
/// The engine's settings for this game's map (key, value), or None to keep the engine's own.
pub fn wanted(g: &GameEntry) -> Option<Vec<(String, String)>> {
    let k = kind(g)?;
    Some(engine_pairs(k, in_use(g)?))
}
fn engine_pairs(k: &str, map: Vec<(String, String)>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = map.into_iter().filter(|(_, i)| i != "none" || matches!(k, "fulldex" | "eidos")).map(|(a, i)| {
        let mut v = engine_value(k, &i);
        if k == "eidos" && i != "none" { if let Some(s) = eidos_stick(&a) { v = format!("{} | {}", v, s); } }
        (engine_key(k, &a), v)
    }).collect();
    if k == "eidos" { out.push(("custom".into(), "1".into())); }
    out
}

/// The engine's settings as they were before a game's map went in (one file per engine), so they come back after.
fn own_file(kind: &str) -> PathBuf { config::state().join("controls").join(format!("{}-own.txt", kind)) }
/// Run before writing a map: keeps what `current` had for those keys, once (None: the key wasn't there).
pub fn keep_own(kind: &str, current: &[(String, Option<String>)]) -> std::io::Result<()> {
    let f = own_file(kind);
    if f.is_file() { return Ok(()); }
    std::fs::create_dir_all(f.parent().unwrap())?;
    config::write_all_lines(&f, &current.iter().map(|(k, v)| match v { Some(v) => format!("{}={}", k, v), None => k.clone() }).collect::<Vec<_>>())
}
/// For a game with no map: the engine's own settings to put back (and forgets them), if a map went in before.
pub fn take_own(kind: &str) -> Option<Vec<(String, Option<String>)>> {
    let f = own_file(kind);
    let t = std::fs::read_to_string(&f).ok()?;
    let out = config::lines(&t).iter().map(|l| match l.split_once('=') { Some((k, v)) => (k.to_string(), Some(v.to_string())), None => (l.to_string(), None) }).collect();
    let _ = std::fs::remove_file(&f);
    Some(out)
}

/// Writes the game's map into an engine's settings through `get`/`set` (set None: remove the key), or puts the
/// engine's own back for a game without one.
pub fn apply(g: &GameEntry, get: impl Fn(&str) -> Option<String>, mut set: impl FnMut(&str, Option<&str>)) -> std::io::Result<()> {
    let Some(k) = kind(g) else { return Ok(()) };
    // eidos keeps a settings file per game, so each keeps its own.
    let own = if k == "eidos" { format!("eidos-{}", g.eidos.as_deref().unwrap_or("")) } else { k.to_string() };
    match wanted(g) {
        Some(pairs) => {
            let all: Vec<String> = actions(g).iter().map(|a| engine_key(k, a)).chain(extra_keys(k).iter().map(|x| x.to_string())).collect();
            keep_own(&own, &all.iter().map(|key| (key.clone(), get(key))).collect::<Vec<_>>())?;
            for (key, value) in &pairs { set(key, Some(value)); }
        }
        None => if let Some(own) = take_own(&own) { for (key, value) in &own { set(key, value.as_deref()); } },
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(p: &[(&str, &str)]) -> Vec<(String, String)> { p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
    #[test]
    fn assign_swaps_a_taken_input() {
        let mut map = m(&[("a", "a"), ("b", "b"), ("x", "x")]);
        assign(&mut map, "a", "b");
        assert_eq!(map, m(&[("a", "b"), ("b", "a"), ("x", "x")]));
        assign(&mut map, "x", "lefttrigger");
        assert_eq!(map, m(&[("a", "b"), ("b", "a"), ("x", "lefttrigger")]));
    }
    #[test]
    fn labels_follow_the_maker() {
        assert_eq!(input_label("a", Family::Xbox), "A");
        assert_eq!(input_label("a", Family::PlayStation), "Cross");
        assert_eq!(input_label("a", Family::Nintendo), "B");
        assert_eq!(input_label("lefttrigger", Family::Nintendo), "ZL");
    }
    #[test]
    fn engine_names() {
        assert_eq!(engine_value("fulldex", "leftshoulder"), "lb");
        assert_eq!(engine_value("zakuro", "a"), "\"South\"");
        assert_eq!(engine_value("nativeplat", "dpup"), "dpup");
        assert_eq!(engine_value("azahar", "start"), "\"api:controller,button:6,engine:sdl,guid:0,maptype:all,port:0\"");
        assert_eq!(engine_key("azahar", "zl"), "profiles\\1\\button_zl");
        assert_eq!(engine_value("eidos", "dpup"), "dpup");
        assert_eq!(engine_value("eidos", "righttrigger"), "righttrigger+");
        assert_eq!(engine_value("eidos", "none"), "");
    }
    #[test]
    fn eidos_gets_whole_lists_and_no_swap() {
        let map = layout_map(&DS, Layout::Nintendo);
        let mut map: Vec<(String, String)> = map;
        assign(&mut map, "l", "lefttrigger");
        assign(&mut map, "select", "none");
        let pairs = engine_pairs("eidos", map);
        let get = |k: &str| pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
        assert_eq!(get("a"), Some("b"));
        assert_eq!(get("y"), Some("x"));
        assert_eq!(get("up"), Some("dpup | lefty-"));
        assert_eq!(get("right"), Some("dpright | leftx+"));
        assert_eq!(get("l"), Some("lefttrigger+"));
        assert_eq!(get("select"), Some(""));
        assert_eq!(get("custom"), Some("1"));
        assert_eq!(pairs.len(), 13);
        assert_eq!(extra_keys("eidos"), &["custom"]);
        assert!(extra_keys("fulldex").is_empty());
    }
    #[test]
    fn layouts_place_the_face_buttons() {
        let face = ["a", "b", "x", "y", "start"];
        assert_eq!(layout_map(&face, Layout::Xbox), m(&[("a", "a"), ("b", "b"), ("x", "x"), ("y", "y"), ("start", "start")]));
        assert_eq!(layout_map(&face, Layout::Nintendo), m(&[("a", "b"), ("b", "a"), ("x", "y"), ("y", "x"), ("start", "start")]));
        assert_eq!(layout_map(&face, Layout::NintendoSwapped), m(&[("a", "a"), ("b", "b"), ("x", "y"), ("y", "x"), ("start", "start")]));
        assert_eq!(layout_map(&face, Layout::Engine), layout_map(&face, Layout::Xbox));
        // Nintendo names on the Nintendo layout: A on the console is A on the pad.
        assert_eq!(input_label(Layout::Nintendo.input("a"), Layout::Nintendo.family(Family::Xbox)), "A");
        assert_eq!(Layout::Engine.family(Family::PlayStation), Family::PlayStation);
        assert_eq!(Layout::Xbox.family(Family::Nintendo), Family::Xbox);
        for l in LAYOUTS { assert_eq!(Layout::from_key(l.key()), l); }
        assert_eq!(Layout::from_key("nonsense"), Layout::Engine);
        assert_eq!(Layout::NintendoSwapped.next(), Layout::Engine);
    }
    #[test]
    fn layout_read_write_and_a_rebind_wins() {
        let _turn = crate::config::state_test_lock();
        std::env::set_var("NATIVEMONS_STATE", std::env::temp_dir().join(format!("nm-submit-{}", std::process::id())));
        let g = GameEntry { id: "layout-test".into(), ..Default::default() };
        let _ = std::fs::create_dir_all(config::state());
        reset(&g);
        set_layout(Layout::Engine);
        assert_eq!(layout(), Layout::Engine);
        assert_eq!(in_use(&g), None);
        set_layout(Layout::Nintendo);
        assert_eq!(layout(), Layout::Nintendo);
        assert_eq!(in_use(&g), Some(layout_map(actions(&g), Layout::Nintendo)));
        // A rebind starts from the layout and stays after the layout changes.
        let mut map = starting_map(&g);
        assign(&mut map, "start", "back");
        save(&g, &map).unwrap();
        set_layout(Layout::Xbox);
        let kept = in_use(&g).unwrap();
        assert_eq!(kept.iter().find(|(a, _)| a == "a").unwrap().1, "b");
        assert_eq!(kept.iter().find(|(a, _)| a == "start").unwrap().1, "back");
        reset(&g);
        assert_eq!(in_use(&g), Some(layout_map(actions(&g), Layout::Xbox)));
        set_layout(Layout::Engine);
        let _ = std::fs::remove_file(config::state().join("button-layout.txt"));
    }
}
