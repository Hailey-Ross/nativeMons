//! GameOptions: the launcher's per-game and global options (game-options*.txt). So far what engines' settings read.

use crate::config;
use crate::game_entry::GameEntry;
use std::collections::HashMap;

pub const OWN: &str = "own";
pub const FOLLOW: &str = "follow";

/// (key, engine, game only, first generation), in the C# order.
const ALL: [(&str, bool, bool, i32); 12] = [
    ("text", false, false, 0), ("scene", false, false, 0), ("style", false, false, 0), ("sound", false, false, 2), ("button", false, true, 3), ("frame", false, true, 3),
    ("vol", true, false, 0), ("music", true, false, 0), ("sfx", true, false, 0), ("full", true, false, 0), ("wide", true, false, 0), ("smooth", true, false, 0),
];
pub fn generation(g: &GameEntry) -> i32 {
    match g.console.as_deref() {
        Some("Game Boy") => 1,
        Some("Game Boy Color") => 2,
        Some("Game Boy Advance") => 3,
        _ => if g.dex > 493 { 5 } else { 4 },
    }
}
/// Options kept in the save: Gens 1-4, and Gen 5 on the DS (3DS games also count as 5 here and have none).
pub fn available(g: &GameEntry) -> bool { generation(g) <= 4 || (generation(g) == 5 && g.console.as_deref() == Some("Nintendo DS")) }
fn has(g: &GameEntry, engine: bool, first_gen: i32) -> bool { engine || (available(g) && generation(g) >= first_gen) }
/// Whether a game has this option: its generation's, plus Gen 2's text frame (eight of them, set in Gen1Recomp).
pub fn offers(g: &GameEntry, key: &str, engine: bool, first_gen: i32) -> bool {
    // Gen 5 has no button mode or text frame.
    if !engine && generation(g) == 5 && matches!(key, "button" | "frame") { return false; }
    has(g, engine, first_gen) || (available(g) && key == "frame" && generation(g) == 2)
}
/// How many text frames a game has.
pub fn frames(g: &GameEntry) -> usize { if generation(g) == 2 { 8 } else { 20 } }
fn file_of(g: Option<&GameEntry>) -> std::path::PathBuf { config::state().join(match g { None => "game-options.txt".to_string(), Some(g) => format!("game-options-{}.txt", g.id) }) }
fn read(g: Option<&GameEntry>) -> HashMap<String, String> {
    let mut d = HashMap::new();
    if let Ok(t) = std::fs::read_to_string(file_of(g)) {
        for l in config::lines(&t) { if let Some(e) = l.find('=') { if e > 0 { d.insert(l[..e].to_string(), l[e + 1..].to_string()); } } }
    }
    // The first version of this setting had a file of its own.
    if g.is_none() && !d.contains_key("text") {
        let old = config::read("text-speed.txt", OWN);
        if old != OWN { d.insert("text".into(), old); }
    }
    d
}
fn stored(g: Option<&GameEntry>, key: &str, game_only: bool) -> String {
    match read(g).get(key) { Some(v) => v.clone(), None => if g.is_none() || game_only { OWN.into() } else { FOLLOW.into() } }
}
pub fn for_game(g: &GameEntry) -> HashMap<String, String> { for_game_ordered(g).into_iter().collect() }
/// ForGame in its Dictionary's order (the order of All), as the C# joins it.
pub fn for_game_ordered(g: &GameEntry) -> Vec<(String, String)> {
    let mut r = Vec::new();
    for (key, engine, game_only, first) in ALL.iter() {
        if !offers(g, key, *engine, *first) { continue; }
        let mut v = stored(Some(g), key, *game_only);
        if v == FOLLOW { v = stored(None, key, *game_only); }
        if v != OWN { r.push((key.to_string(), v)); }
    }
    r
}
pub fn is_engine(key: &str) -> bool { ALL.iter().find(|o| o.0 == key).is_some_and(|o| o.1) }
/// Nearest: a percent to the nearest step (int.TryParse, 0 when it isn't a number), within 0-100.
pub fn nearest(percent: &str, step: i32) -> i32 { let v: i32 = percent.trim().parse().unwrap_or(0); ((v + step / 2) / step * step).clamp(0, 100) }
/// One key's value in one section of ini text (None: not there).
pub fn get_ini(text: &str, section: &str, key: &str) -> Option<String> {
    let head = format!("[{}]", section);
    let mut inside = false;
    for l in config::lines(text) {
        let s = l.trim();
        if s.starts_with('[') { inside = s.eq_ignore_ascii_case(&head); continue; }
        if inside { if let Some((k, v)) = s.split_once('=') { if k.trim().eq_ignore_ascii_case(key) { return Some(v.trim().to_string()); } } }
    }
    None
}
/// SetIni: one key in one section, every other line kept; a new key goes at the end of its section.
pub fn set_ini(file: &std::path::Path, section: &str, key: &str, value: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let mut lines: Vec<String> = config::lines(&text).iter().map(|l| l.to_string()).collect();
    let head = format!("[{}]", section);
    let Some(start) = lines.iter().position(|l| l.trim().eq_ignore_ascii_case(&head)) else {
        lines.push(head);
        lines.push(format!("{} = {}", key, value));
        return config::write_all_lines(file, &lines);
    };
    let mut end = start + 1;
    while end < lines.len() && !lines[end].trim_start().starts_with('[') { end += 1; }
    for i in start + 1..end {
        if let Some(eq) = lines[i].find('=') {
            if eq > 0 && lines[i][..eq].trim().eq_ignore_ascii_case(key) {
                let sp = if lines[i].as_bytes()[eq - 1] == b' ' { " " } else { "" };
                lines[i] = format!("{}{}{}", &lines[i][..eq + 1], sp, value);
                return config::write_all_lines(file, &lines);
            }
        }
    }
    lines.insert(end, format!("{} = {}", key, value));
    config::write_all_lines(file, &lines)
}
/// One key out of one section, every other line kept; no file or no key changes nothing.
pub fn remove_ini(file: &std::path::Path, section: &str, key: &str) -> std::io::Result<()> {
    let Ok(text) = std::fs::read_to_string(file) else { return Ok(()) };
    let mut lines: Vec<String> = config::lines(&text).iter().map(|l| l.to_string()).collect();
    let head = format!("[{}]", section);
    let mut inside = false;
    let at = lines.iter().position(|l| {
        let s = l.trim();
        if s.starts_with('[') { inside = s.eq_ignore_ascii_case(&head); return false; }
        inside && s.split_once('=').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    });
    match at { Some(i) => { lines.remove(i); config::write_all_lines(file, &lines) } None => Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn game(console: &str, dex: i32) -> GameEntry { GameEntry { console: Some(console.into()), dex, ..Default::default() } }
    #[test]
    fn gen5_ds_games_have_their_four_save_options() {
        let black = game("Nintendo DS", 649);
        assert!(available(&black));
        for key in ["text", "scene", "style", "sound"] { assert!(offers(&black, key, false, if key == "sound" { 2 } else { 0 }), "{}", key); }
        assert!(!offers(&black, "button", false, 3) && !offers(&black, "frame", false, 3));
        assert!(!available(&game("Nintendo 3DS", 721)));
        assert!(offers(&game("Nintendo DS", 493), "button", false, 3));
    }
    #[test]
    fn remove_ini_takes_one_key_from_its_section() {
        let f = std::env::temp_dir().join(format!("nm-remove-ini-{}.ini", std::process::id()));
        std::fs::write(&f, "[keys]\r\na = X\r\n\r\n[pad]\r\ncustom = 1\r\na = b\r\n").unwrap();
        remove_ini(&f, "pad", "a").unwrap();
        remove_ini(&f, "pad", "missing").unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        assert_eq!(get_ini(&t, "keys", "a").as_deref(), Some("X"));
        assert_eq!(get_ini(&t, "pad", "a"), None);
        assert_eq!(get_ini(&t, "pad", "custom").as_deref(), Some("1"));
        let _ = std::fs::remove_file(&f);
        remove_ini(&f, "pad", "a").unwrap();
    }
}
