//! The Nuzlocke pages: a game's run (start, confirm what the save showed, rule breaks, encounters, graveyard, rules,
//! finish). The record and its rules are nm_core::runs.

use crate::launcher::Launcher;
use crate::model::{Item, Page};
use crate::pages::{engine_short, theme_of, Ctx};
use nm_core::game_entry::GameEntry;
use nm_core::runs::{self, Run};

fn themed(title: &str, g: &GameEntry) -> Page { let mut p = Page::new(title); p.theme = Some(theme_of(g)); p }
fn when(t: i64) -> String { chrono::DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&chrono::Local).format("%b %-d, %Y").to_string()).unwrap_or_default() }
fn on_off(b: bool) -> &'static str { if b { "On" } else { "Off" } }

/// The game page's row: what the run is doing, or an offer to start one.
pub fn game_row(g: &GameEntry) -> Item {
    let r = runs::load(&g.id).filter(|r| r.active());
    let hint = match &r {
        Some(r) => { let n = r.pending.len() + r.open_breaks().len(); if n > 0 { format!("{} to look at. {}.", n, r.summary()) } else { format!("Run in progress: {}.", r.summary()) } }
        None => "Track a Nuzlocke run on this game.".into(),
    };
    let id = g.id.clone();
    Item::new("Nuzlocke", &hint, true).icon('\u{E8FB}').run(move |l| l.push_game(&id, nuzlocke_page))
}

/// Applies a change to the game's run, saves it and builds the page again.
fn edit(l: &mut Launcher, id: &str, pop: bool, f: impl FnOnce(&mut Run)) {
    if let Some(mut r) = runs::load(id) { f(&mut r); let _ = runs::save(&r); }
    if pop { l.pages.pop(); }
    l.rebuild_game(id, true, nuzlocke_page);
}

pub fn nuzlocke_page(_c: &Ctx, g: &GameEntry) -> Page {
    let mut p = themed(&format!("Nuzlocke: {}", g.title.replace("Pokemon ", "")), g);
    p.fit_body = true;
    let run = runs::load(&g.id);
    let Some(r) = run.filter(|r| r.active()) else {
        let past = runs::past_runs(&g.id);
        let last = runs::load(&g.id).filter(|r| !r.active());
        p.body = Some(format!("A run with rules you keep: catch only the first Pokemon in each area, and a Pokemon that faints is gone.\n\nAfter each session the launcher reads a copy of your save, never the save itself, and asks you about new catches and fainted Pokemon. Move Pokemon and sharing your save between engines are off for {} until you finish the run.{}",
            g.title, last.map(|r| format!("\n\nLast run: {} on {}, {}.", if r.outcome == "won" { "won" } else { "lost" }, when(r.finished.unwrap_or(r.started)), r.summary())).unwrap_or_default()));
        for (preset, name, what) in [("classic", "Start a Classic run", "First encounter only, fainted means dead, nicknames, dupes and shiny clauses."), ("hardcore", "Start a Hardcore run", "Classic, plus level caps, no items in battle and Set battle style.")] {
            let id = g.id.clone();
            p.items.push(Item::new(name, what, true).icon('\u{E768}').run(move |l| l.start_run(&id, preset)));
        }
        if past > 0 { p.items.push(Item::new(&format!("Runs before: {}", past), "Kept in the runs folder.", false).icon('\u{E81C}')); }
        return with_back(p, g);
    };
    let counts = r.summary().trim_start_matches(&format!("{}, ", r.preset_name())).to_string();
    let mut body = format!("{} run, started {}.\n{}{}.", r.preset_name(), when(r.started), counts[..1].to_uppercase(), &counts[1..]);
    body += &format!("\n\n{}", if r.block { "Blocking is on: Play stays off while a rule break the launcher saw is open." } else { "Advice only: rule breaks are shown, nothing is stopped." });
    body += "\nUntil the run is finished, Move Pokemon is off for this game and save sharing is off for the run's save.";
    if g.has_both() && !r.engine.is_empty() { body += &format!(" Keep playing with {}: only its save is read.", engine_short(&r.engine, Some(g))); }
    if r.save_set != nm_core::save_sets::active(g) { body += &format!("\n\nThe run is on the save \"{}\", not the one in use. Switch back to it on the Saves page to keep tracking.", nm_core::save_sets::name(g, &r.save_set)); }
    p.body = Some(body);
    for (i, pr) in r.pending.iter().enumerate() {
        let id = g.id.clone();
        let it = if pr.kind == "catch" {
            Item::new(&format!("New: {} Lv. {}", pr.mon.shown(), pr.mon.level), "Where was it caught?", true).icon('\u{E710}').run(move |l| l.push_game(&id, move |_, g| catch_page(g, i)))
        } else {
            Item::new(&format!("Fainted: {}", pr.mon.shown()), "It was at 0 HP when you saved. Is it dead?", true).icon('\u{E7BA}').run(move |l| l.push_game(&id, move |_, g| fainted_page(g, i)))
        };
        p.items.push(it);
    }
    for (i, b) in r.breaks.iter().enumerate().filter(|(_, b)| !b.settled) {
        let id = g.id.clone();
        p.items.push(Item::new(&format!("Rule break: {}", runs::rule_name(&b.rule)), &b.text, true).icon('\u{E7BA}').run(move |l| l.push_game(&id, move |_, g| break_page(g, i))));
    }
    let id = || g.id.clone();
    p.items.push(Item::new("Add an encounter", "One that got away, or a dupe you skipped.", true).icon('\u{E710}').run({ let id = id(); move |l| l.add_missed(&id) }));
    p.items.push(Item::new(&format!("Encounters: {}", r.encounters.len()), &if r.encounters.is_empty() { "None yet.".to_string() } else { format!("{} areas used.", r.used_areas().len()) }, true).icon('\u{E8FD}').run({ let id = id(); move |l| l.push_game(&id, |_, g| list_page(g, false)) }));
    p.items.push(Item::new(&format!("Graveyard: {}", r.dead().len()), if r.dead().is_empty() { "Nobody yet." } else { "The ones you lost." }, true).icon('\u{E81C}').run({ let id = id(); move |l| l.push_game(&id, |_, g| list_page(g, true)) }));
    p.items.push(Item::new(&format!("Rules: {}", r.preset_name()), &format!("{} rules on. Blocking: {}.", r.rules.len(), on_off(r.block)), true).icon('\u{E713}').run({ let id = id(); move |l| l.push_game(&id, |_, g| rules_page(g)) }));
    p.items.push(Item::new("Finish the run", "Won or lost: Move Pokemon and save sharing come back.", true).icon('\u{E8FB}').run({ let id = id(); move |l| l.push_game(&id, |_, g| finish_page(g)) }));
    with_back(p, g)
}

/// Back to the game's page shows its Nuzlocke row as it is now.
fn with_back(p: Page, g: &GameEntry) -> Page {
    let (id, title) = (g.id.clone(), g.title.clone());
    p.on_back(move |l| {
        l.pages.pop();
        let n = l.pages.len();
        if n > 0 && l.pages[n - 1].game_id.as_deref() == Some(id.as_str()) && l.pages[n - 1].title == title { l.rebuild_game(&id, true, crate::pages::game_page); }
    })
}

/// Where a new catch was caught: an area typed in, or one the run already has.
pub fn catch_page(g: &GameEntry, at: usize) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let Some(pr) = r.pending.get(at).cloned() else { return themed("Nothing to confirm", g) };
    let mut p = themed(&format!("Where was {} caught?", pr.mon.shown()), g);
    p.fit_body = true;
    let dupe = r.has("dupes") && r.family_caught(pr.mon.species, &runs::family_of);
    p.body = Some(format!("{} Lv. {}{} is in your save and not in the run yet.{}", pr.mon.name, pr.mon.level, if pr.mon.shiny { ", shiny," } else { "" }, if dupe { " Its family is already in your run: with the dupes clause it shouldn't use an area's encounter." } else { "" }));
    let id = g.id.clone();
    p.items.push(Item::new("A new area", "Type the route or place.", true).icon('\u{E710}').run(move |l| {
        let id = id.clone();
        l.ask_text("Where was it caught?", "Area (for example Route 1):", "", Box::new(move |l, a| { if let Some(a) = a.filter(|a| !a.trim().is_empty()) { l.file_catch(&id, at, &a); } }));
    }));
    for area in r.used_areas().into_iter().rev().take(6) {
        let id = g.id.clone();
        let info = if r.has("first") && !(pr.mon.shiny && r.has("shiny")) { "This area's encounter is used: another catch here breaks First encounter only." } else { "" };
        p.items.push(Item::new(&area, "", true).icon('\u{E8FD}').info(info).run(move |l| l.file_catch(&id, at, &area)));
    }
    let id = g.id.clone();
    p.items.push(Item::new("Not a catch", "A gift, a trade, an egg or one from before the run.", true).icon('\u{E711}').run(move |l| edit(l, &id, true, |r| r.dismiss(at))));
    p
}

pub fn fainted_page(g: &GameEntry, at: usize) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let Some(pr) = r.pending.get(at).cloned() else { return themed("Nothing to confirm", g) };
    let mut p = themed(&format!("Is {} dead?", pr.mon.shown()), g);
    p.body = Some(format!("{} was in your party at 0 HP when you saved.", pr.mon.shown()));
    let id = g.id.clone();
    p.items.push(Item::new("Yes, it's dead", "It goes to the graveyard. Box it for good.", true).icon('\u{E73E}').run(move |l| edit(l, &id, true, |r| r.confirm_dead(at, &runs::family_of))));
    let id = g.id.clone();
    p.items.push(Item::new("No", "It was revived in time, or this is wrong.", true).icon('\u{E711}').run(move |l| edit(l, &id, true, |r| r.dismiss(at))));
    p
}

pub fn break_page(g: &GameEntry, at: usize) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let Some(b) = r.breaks.get(at).cloned() else { return themed("Nothing to settle", g) };
    let mut p = themed(&format!("Rule break: {}", runs::rule_name(&b.rule)), g);
    p.fit_body = true;
    p.body = Some(format!("{}\n\n{}{}", b.text, if b.rule == "first" { "Release the extra catch, or keep it if you allow it this time." } else { "Fix it in the game; the next read clears it by itself." },
        if r.block && runs::checked(&b.rule) { "\n\nWhile it's open, Play is off for this game." } else { "" }));
    let id = g.id.clone();
    p.items.push(Item::new("Settle it", "Marked as dealt with. Play is allowed again.", true).icon('\u{E73E}').run(move |l| edit(l, &id, true, |r| r.settle(at))));
    p.items.push(Item::new("Leave it open", "", true).icon('\u{E711}').run(|l| { l.pages.pop(); }));
    p
}

/// The encounters, newest first; or only the dead ones.
pub fn list_page(g: &GameEntry, graveyard: bool) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let mut p = themed(if graveyard { "Graveyard" } else { "Encounters" }, g);
    for (i, e) in r.encounters.iter().enumerate().rev().filter(|(_, e)| !graveyard || e.fate == "dead") {
        let fate = match e.fate.as_str() { "dead" => "Dead", "missed" => if e.dupe { "Skipped: a dupe" } else { "Missed" }, _ => "Alive" };
        let id = g.id.clone();
        let mut it = Item::new(&format!("{}: {}", e.area, if e.name.is_empty() { "Unknown".into() } else { e.shown() }), fate, true).icon(if e.fate == "dead" { '\u{E81C}' } else { '\u{E8FD}' }).run(move |l| l.push_game(&id, move |_, g| encounter_page(g, i)));
        it.records = if e.level > 0 { vec![format!("Level {}{}", e.level, if e.shiny { ", shiny" } else { "" })] } else { Vec::new() };
        it.records.push(format!("Filed {}", when(e.at)));
        p.items.push(it);
    }
    if p.items.is_empty() { p.items.push(Item::new(if graveyard { "Nobody yet" } else { "No encounters yet" }, "", false).icon('\u{E8FD}')); }
    p
}

pub fn encounter_page(g: &GameEntry, at: usize) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let Some(e) = r.encounters.get(at).cloned() else { return themed("Not found", g) };
    let mut p = themed(&format!("{}: {}", e.area, if e.name.is_empty() { "Unknown".into() } else { e.shown() }), g);
    for (fate, label, hint) in [("dead", "Mark as dead", "It goes to the graveyard."), ("alive", "Mark as alive", "Back on the team."), ("missed", "Mark as missed", "Met, not caught.")] {
        if e.fate == fate { continue; }
        let id = g.id.clone();
        p.items.push(Item::new(label, hint, true).icon('\u{E70F}').run(move |l| { l.pages.pop(); edit(l, &id, true, |r| r.set_fate(at, fate)); }));
    }
    let id = g.id.clone();
    p.items.push(Item::new("Remove from the run", "Filed by mistake.", true).icon('\u{E74D}').run(move |l| { l.pages.pop(); edit(l, &id, true, |r| { if at < r.encounters.len() { r.encounters.remove(at); } }); }));
    p
}

pub fn rules_page(g: &GameEntry) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let mut p = themed(&format!("Rules: {}", r.preset_name()), g);
    for (key, name, what) in runs::RULES {
        let on = r.has(key);
        let id = g.id.clone();
        let mut it = Item::new(&format!("{}: {}", name, on_off(on)), "", true).icon(if on { '\u{E73E}' } else { '\u{E711}' })
            .info(&format!("{} {}", what, if runs::checked(key) { "The launcher checks this from your save." } else { "Yours to keep: a save doesn't show it." }))
            .run(move |l| { let k = key; let id2 = id.clone(); if let Some(mut r) = runs::load(&id2) { r.toggle(k); let _ = runs::save(&r); } l.rebuild_game(&id2, true, |_, g| rules_page(g)); });
        if key == "caps" && on {
            it.text = format!("{}: {}", name, if r.cap > 0 { format!("level {}", r.cap) } else { "On, no cap set".into() });
        }
        p.items.push(it);
    }
    if r.has("caps") {
        let id = g.id.clone();
        let ids = g.id.clone();
        p.items.push(Item::new(&format!("Level cap: {}", if r.cap > 0 { r.cap.to_string() } else { "Not set".into() }), "", true).icon('\u{E70F}')
            .info("No party Pokemon above this level: usually the next gym leader's highest. Select to type it; left and right change it by 5.")
            .run(move |l| {
                let id = id.clone();
                let now = runs::load(&id).map_or(0, |r| r.cap);
                l.ask_text("Level cap", "Highest level allowed (0 for none):", &now.to_string(), Box::new(move |l, v| {
                    let Some(n) = v.and_then(|v| v.trim().parse::<i32>().ok()) else { return };
                    if let Some(mut r) = runs::load(&id) { r.cap = n.clamp(0, 100); let _ = runs::save(&r); }
                    l.rebuild_game(&id, true, |_, g| rules_page(g));
                }));
            })
            .slide(move |l, step| { if let Some(mut r) = runs::load(&ids) { r.cap = (r.cap + step).clamp(0, 100); let _ = runs::save(&r); } l.rebuild_game(&ids, true, |_, g| rules_page(g)); }));
    }
    let id = g.id.clone();
    p.items.push(Item::new(&format!("Block Play on a rule break: {}", on_off(r.block)), "", true).icon(if r.block { '\u{E73E}' } else { '\u{E711}' })
        .info("When on, Play for this game is refused from the launcher while a break it saw in your save is open: a dead Pokemon in the party, a catch without a nickname, a Pokemon over the cap, a second catch in an area. Settle a break to play again. It can't stop the game started some other way, and it never touches your save.")
        .run(move |l| { let id2 = id.clone(); if let Some(mut r) = runs::load(&id2) { r.block = !r.block; let _ = runs::save(&r); } l.rebuild_game(&id2, true, |_, g| rules_page(g)); }));
    // Back shows the run page with the rules as they are now.
    let id = g.id.clone();
    p.on_back(move |l| { l.pages.pop(); l.rebuild_game(&id, true, nuzlocke_page); })
}

pub fn finish_page(g: &GameEntry) -> Page {
    let mut p = themed("Finish the run?", g);
    let open = runs::load(&g.id).map_or(0, |r| r.pending.len());
    let left = if open == 0 { String::new() } else { format!("{} from your last session still {} an answer, and won't be in the run's record. Keep going to answer first.\n\n", if open == 1 { "1 catch or death".to_string() } else { format!("{} catches or deaths", open) }, if open == 1 { "needs" } else { "need" }) };
    p.body = Some(format!("{}The run is kept in the runs folder. Move Pokemon and save sharing come back for {}.", left, g.title));
    for (outcome, label, hint) in [("won", "We won", "Beat the game with the rules kept."), ("lost", "We lost", "A wipe, or you called it.")] {
        let id = g.id.clone();
        p.items.push(Item::new(label, hint, true).icon('\u{E73E}').run(move |l| {
            if let Some(mut r) = runs::load(&id) { r.finish(outcome); let _ = runs::save(&r); }
            l.pages.pop();
            l.rebuild_game(&id, false, nuzlocke_page);
            l.replace_main();
        }));
    }
    p.items.push(Item::new("Keep going", "", true).icon('\u{E711}').run(|l| { l.pages.pop(); }));
    p
}

/// Play refused while blocking is on and a break is open.
pub fn blocked_page(g: &GameEntry, why: &str) -> Page {
    let mut p = themed("Settle your run first", g);
    p.fit_body = true;
    p.body = Some(format!("Blocking is on for your Nuzlocke run, and it has a rule break open:\n\n{}\n\nSettle it on the Nuzlocke page, or turn blocking off in its rules.", why));
    let id = g.id.clone();
    p.items.push(Item::new("Open the Nuzlocke page", "", true).icon('\u{E8FB}').run(move |l| { l.pages.pop(); l.push_game(&id, nuzlocke_page); }));
    p.items.push(Item::new("Not now", "", true).icon('\u{E711}').run(|l| { l.pages.pop(); }));
    p
}

impl Launcher {
    /// A new run on the save in use, after a first read of it: what's in the save already isn't a catch.
    pub fn start_run(&mut self, id: &str, preset: &str) {
        let Some(g) = self.game(id) else { return };
        let r = Run::new(&g.id, preset, &nm_core::save_sets::active(&g), &g.engine());
        let id = g.id.clone();
        self.busy("Starting your run", move || {
            let mut r = r;
            runs::baseline(&mut r, &g);
            runs::start(&r).map_err(|e| e.to_string())
        }, move |l, res| {
            if let Err(e) = res { l.show_text("Couldn't start the run", &e); return; }
            l.rebuild_game(&id, false, nuzlocke_page);
            l.replace_main();
        });
    }
    fn file_catch(&mut self, id: &str, at: usize, area: &str) {
        let area = area.to_string();
        edit(self, id, true, move |r| { r.assign_catch(at, &area); });
    }
    /// An encounter the save can't show: where, which Pokemon (may be left empty), and whether it was a dupe skipped.
    fn add_missed(&mut self, id: &str) {
        let id = id.to_string();
        self.ask_text("Add an encounter", "Area (for example Route 1):", "", Box::new(move |l, a| {
            let Some(area) = a.filter(|a| !a.trim().is_empty()) else { return };
            let id = id.clone();
            l.ask_text("Add an encounter", "Which Pokemon? (may be left empty)", "", Box::new(move |l, name| {
                let Some(name) = name else { return };
                let species = nm_core::overlay::species_names().into_iter().find(|(_, n)| nm_core::overlay::name_key(n) == nm_core::overlay::name_key(&name)).map_or(0, |(i, _)| i);
                let Some(g) = l.game(&id) else { return };
                l.push(missed_page(&g, &area, &name, species));
            }));
        }));
    }
}

/// Missed, or skipped as a dupe (dupes clause on and its family already caught).
pub fn missed_page(g: &GameEntry, area: &str, name: &str, species: i32) -> Page {
    let r = runs::load(&g.id).unwrap_or_default();
    let mut p = themed(&format!("{}: {}", area, if name.trim().is_empty() { "Unknown" } else { name.trim() }), g);
    let save = |dupe: bool| { let (id, area, name) = (g.id.clone(), area.to_string(), name.to_string()); move |l: &mut Launcher| edit(l, &id, true, |r| r.add_missed(&area, &name, species, dupe)) };
    p.items.push(Item::new("Got away", "Fled, fainted or wasn't caught. The area's encounter is used.", true).icon('\u{E711}').run(save(false)));
    if r.has("dupes") {
        let fam = species > 0 && r.family_caught(species, &runs::family_of);
        p.items.push(Item::new("Skipped: a dupe", if fam { "Its family is already in your run. The area stays open." } else { "The area stays open." }, true).icon('\u{E72C}').run(save(true)));
    }
    p
}
