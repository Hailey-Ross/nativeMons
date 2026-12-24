//! Randomized runs: the Randomize page (seed, what to change, create) and a run's own rows. A 3DS, DS or GBA run is a
//! game of its own (variants.rs); a run of a game Gen1Recomp plays is a save of its own (gb_runs.rs). FireRed,
//! LeafGreen and Emerald can have either, so their page first asks which engine the run plays on.

use crate::launcher::Launcher;
use crate::model::{Item, Page};
use crate::pages::{theme_of, Ctx};
use nm_core::config;
use nm_core::game_entry::GameEntry;
use nm_core::gb_runs;
use nm_core::randomizer::{self, gb, Options, Wild};

const OPTIONS_FILE: &str = "randomize-options.txt";
fn options() -> Options { Options::from_text(&config::read(OPTIONS_FILE, "")) }
fn set_options(o: &Options) { config::write(OPTIONS_FILE, &o.to_text()); }
fn seed_file(id: &str) -> String { format!("randomize-seed-{}.txt", id) }
/// The seed on the page, kept until a run is made with it.
fn seed(id: &str) -> u64 {
    if let Some(s) = randomizer::parse_seed(&config::read(&seed_file(id), "")) { return s; }
    let s = randomizer::new_seed();
    config::write(&seed_file(id), &randomizer::seed_text(s));
    s
}

/// A run that is a game of its own: a 3DS game the randomizer knows on 3DSrecomp+Zakuro (the engine its files are
/// laid into), or a DS game, or FireRed, LeafGreen or Emerald from a dump it knows, on Fulldex (it takes changed
/// cartridges). Diamond and Pearl play only on nativeplat, which takes clean dumps only.
pub fn can_randomize(g: &GameEntry) -> bool {
    if g.is_hack() { return false; }
    if g.is_ds() { return g.on_fulldex() && g.fulldex_code.as_deref().and_then(randomizer::ds::game_for).is_some(); }
    if g.ctr.is_some() { return g.on_recomp() && g.ctr.as_deref().and_then(randomizer::game_for).is_some(); }
    gba(g) && g.on_fulldex() && nm_core::variants::gba_dump(g).is_some()
}
/// The game page's one Randomize row: either kind of run.
pub fn can_randomize_any(g: &GameEntry) -> bool { can_randomize(g) || can_randomize_gb(g) }

fn gen7(g: &GameEntry) -> bool { g.ctr.as_deref().and_then(randomizer::game_for).is_some_and(|x| x.gen7()) }
fn gba(g: &GameEntry) -> bool { g.console.as_deref() == Some("Game Boy Advance") }
fn kanto(g: &GameEntry) -> bool { gba(g) && matches!(g.fulldex_code.as_deref(), Some("BPRE" | "BPGE")) }
fn short(g: &GameEntry) -> String { g.title.replace("Pokemon ", "") }

/// The Randomize row's page: the engine choice where both kinds of run can be made, else that kind's options.
pub fn randomize_page(c: &Ctx, g: &GameEntry) -> Page {
    let (rom, gb) = (can_randomize(g), can_randomize_gb(g));
    if rom && gb { return engine_page(g); }
    if gb || (!rom && g.ctr.is_none() && !g.is_ds() && gb_runs::supported(g)) { return gb_page(c, g); }
    options_page(c, g)
}

/// FireRed, LeafGreen and Emerald: which engine the run plays on, each with its own options page.
fn engine_page(g: &GameEntry) -> Page {
    let mut p = Page::new(&format!("Randomize {}", short(g)));
    p.theme = Some(theme_of(g));
    p.game_id = Some(g.id.clone());
    p.fit_body = true;
    p.body = Some(format!("Choose the engine this run plays on. Each has its own options, and your dump and your saves of {} aren't changed either way.", g.title));
    let id = g.id.clone();
    p.items.push(Item::new("Play on Fulldex (a changed copy of the ROM)", "", true).icon('\u{E7FC}')
        .info(&format!("Makes {} Randomized, a game of its own beside {} with its own save: wild Pokemon, trainers, types, abilities, evolutions, starters and gift Pokemon can all change. It takes 16 MB of disk.", g.title, g.title))
        .run({ let id = id.clone(); move |l| l.push_game(&id, options_page) }));
    p.items.push(Item::new("Play on Gen1Recomp (a mod, as a save of its own)", "", true).icon('\u{E7FC}')
        .info(&format!("Makes a new save of {} that plays randomized on Gen1Recomp through a mod, in a save slot of its own: wild Pokemon, trainers, starters and gifts, types and evolutions. Switch between it and your other saves on the Saves page.", g.title))
        .run(move |l| l.push_game(&id, gb_page)));
    p
}

/// Pops the Randomize pages (options, and the engine choice under them) back to the game's own page.
fn close_randomize(l: &mut Launcher, id: &str) {
    while l.pages.len() > 1 && l.pages.last().is_some_and(|p| p.game_id.as_deref() == Some(id) && p.title.starts_with("Randomize ")) { l.pages.pop(); }
}

/// A 3DS, DS or GBA run's options: a game of its own.
fn options_page(_c: &Ctx, g: &GameEntry) -> Page {
    let mut p = Page::new(&format!("Randomize {}", short(g)));
    p.theme = Some(theme_of(g));
    p.game_id = Some(g.id.clone());
    let o = options();
    let s = randomizer::seed_text(seed(&g.id));
    let id = g.id.clone();
    // A DS or GBA run is a whole changed copy of the game: its size, from the dump it starts from.
    let src = if g.is_ds() { nm_core::variants::ds_source(g).ok().map(|x| x.0.file.clone()) } else if gba(g) { nm_core::variants::gba_dump(g).map(|r| r.file.clone()) } else { None };
    let copy = src.and_then(|f| std::fs::metadata(f).ok()).map(|m| format!(" It plays on Fulldex from a changed copy of the game: {} MB of disk.", m.len() / (1024 * 1024))).unwrap_or_default();
    p.items.push(Item::new("Start a randomized run", "", o.any()).icon('\u{E768}')
        .info(&format!("Makes {} Randomized, a game of its own beside {} with its own saves. Your dump and your saves of {} aren't changed. Seed {}.{}", g.title, g.title, g.title, s, copy))
        .run({ let id = id.clone(); move |l| create(l, &id) }));
    p.items.push(Item::new(&format!("Seed: {}", s), "", true).icon('\u{E70F}')
        .info("The same seed and choices make the same run, so a friend can play yours. Select to type one: any word works.")
        .run({ let id = id.clone(); move |l| {
            let id2 = id.clone();
            l.ask_text("Seed", "Type a seed (any word or number):", &randomizer::seed_text(seed(&id)), Box::new(move |l, t| {
                if let Some(v) = t.as_deref().and_then(randomizer::parse_seed) { config::write(&seed_file(&id2), &randomizer::seed_text(v)); }
                l.rebuild_game(&id2, true, options_page);
            }));
        } }));
    p.items.push(Item::new("New seed", "", true).icon('\u{E72C}').info("Rolls a new random seed.")
        .run({ let id = id.clone(); move |l| { config::write(&seed_file(&id), &randomizer::seed_text(randomizer::new_seed())); l.rebuild_game(&id, true, options_page); } }));
    let wild = match o.wild { Wild::Off => "Off", Wild::PerArea => "Each area its own", Wild::Global => "Same swap everywhere" };
    let size = if gen7(g) { " This game keeps all its wild Pokemon in one big file, so a run that changes them takes about 350 MB of disk (480 MB in Ultra Sun and Ultra Moon)." }
        else if kanto(g) { " Pokemon from outside Kanto evolve only once you have the National Pokedex, as in the original game." } else { "" };
    p.items.push(Item::new(&format!("Wild Pokemon: {}", wild), "", true).icon('\u{E8AB}')
        .info(&format!("Each area its own: every place gets its own new Pokemon. Same swap everywhere: one Pokemon always becomes the same other one, all over the game. Levels stay.{}", size))
        .run({ let id = id.clone(); move |l| { let mut o = options(); o.wild = match o.wild { Wild::Off => Wild::PerArea, Wild::PerArea => Wild::Global, Wild::Global => Wild::Off }; set_options(&o); l.rebuild_game(&id, true, options_page); } }));
    let mut toggle = |label: &str, on: bool, info: &str, flip: fn(&mut Options)| {
        let id = id.clone();
        p.items.push(Item::new(&format!("{}: {}", label, if on { "On" } else { "Off" }), "", true).icon(if on { '\u{E73E}' } else { '\u{E711}' }).info(info)
            .run(move |l| { let mut o = options(); flip(&mut o); set_options(&o); l.rebuild_game(&id, true, options_page); }));
    };
    toggle("Trainers' Pokemon", o.trainers, "Every trainer's team, gym leaders and the Elite Four included. Levels stay; their moves become what each new Pokemon knows at that level.", |o| o.trainers = !o.trainers);
    if gen7(g) {
        toggle("Starters", o.starters, "Three different first-stage Pokemon that evolve twice. The scene where you choose still shows the usual three.", |o| o.starters = !o.starters);
        toggle("Gift and static Pokemon", o.statics, "Pokemon you're given or meet once, such as Type: Null. The story's own legendaries stay, so its scenes still match.", |o| o.statics = !o.statics);
    } else if kanto(g) {
        toggle("Starters", o.starters, "Three different first-stage Kanto Pokemon that evolve twice, so they can evolve before the National Pokedex. Professor Oak still names the usual three.", |o| o.starters = !o.starters);
        toggle("Gift and static Pokemon", o.statics, "Pokemon you're given or meet once: the legendary birds, Mewtwo, Snorlax, the fossils, Lapras, Eevee and the Game Corner prizes. Mew and Deoxys are never handed out, as they wouldn't obey.", |o| o.statics = !o.statics);
    } else if gba(g) {
        toggle("Starters", o.starters, "Three different first-stage Pokemon that evolve twice, in Professor Birch's bag.", |o| o.starters = !o.starters);
        toggle("Gift and static Pokemon", o.statics, "Pokemon you're given or meet once: the legendaries, the fossils, Beldum, Castform, the Wynaut egg (a first stage) and more. Mew and Deoxys are never handed out, as they wouldn't obey.", |o| o.statics = !o.statics);
    }
    toggle("Types", o.types, "New types for every Pokemon, the same through each evolution family. One type stays one type.", |o| o.types = !o.types);
    toggle("Abilities", o.abilities, "New abilities, the same through each evolution family. Pokemon whose forms hang on their ability keep it, and none get Wonder Guard or a trapping ability.", |o| o.abilities = !o.abilities);
    toggle("Evolutions", o.evolutions, if kanto(g) { "Each Pokemon evolves into a random Kanto Pokemon, the same way and at the same level as before (this game holds evolutions outside Kanto until the National Pokedex)." } else { "Each Pokemon evolves into a random other one, the same way and at the same level as before." }, |o| o.evolutions = !o.evolutions);
    toggle("Similar strength", o.similar, "New Pokemon are about as strong as the ones they replace (by base stat total), so the game's difficulty stays close.", |o| o.similar = !o.similar);
    toggle("Legendaries in the mix", o.legends, if gba(g) { "Legendary and Mythical Pokemon can turn up in the wild and in trainers' teams. Mew and Deoxys only in trainers' teams, as they wouldn't obey you." } else { "Legendary, Mythical and Ultra Beast Pokemon can turn up in the wild and in trainers' teams." }, |o| o.legends = !o.legends);
    if g.is_ds() {
        p.items.push(Item::new("Starters and gifts: unchanged", "", false).icon('\u{E946}')
            .info("In the DS games the starters and gift Pokemon are set in the game's code and event scripts, which a randomized run doesn't change."));
    } else if g.ctr.is_some() && !gen7(g) {
        p.items.push(Item::new("Starters and gifts: unchanged", "", false).icon('\u{E946}')
            .info("In X, Y, Omega Ruby and Alpha Sapphire the starters and gift Pokemon live in the game's code, which a randomized run doesn't change."));
    }
    p
}

fn create(l: &mut Launcher, id: &str) {
    let Some(g) = l.game(id) else { return };
    let (o, s) = (options(), seed(id));
    let id = id.to_string();
    l.busy(&format!("Randomizing {}", g.title), move || nm_core::variants::create(&g, &o, s), move |l, r| match r {
        Err(e) => l.show_text("Not randomized", &format!("Nothing was changed.\n\n{}", e)),
        Ok(v) => {
            config::write(&seed_file(&id), &randomizer::seed_text(randomizer::new_seed()));
            crate::more_pages::rescan(l, move |l| {
                close_randomize(l, &id);
                if let Some(g) = l.game(&v.id) { l.push(crate::pages::game_page(l.ctx(), &g)); }
            });
        }
    });
}

/// A randomized run's rows on its game page: what it is, marking it finished, and deleting a run the launcher made.
pub fn run_items(g: &GameEntry) -> Vec<Item> {
    let mut out = if g.is_variant() { variant_items(g) } else { dump_items(g) };
    out.insert(out.len().min(1), finish_item(g));
    out
}

/// Move Pokemon and shared saves are off while a run is going; marking it finished turns them back on, and back off.
fn finish_item(g: &GameEntry) -> Item {
    let id = g.id.clone();
    let toggle = move |on: bool| { let id = id.clone(); move |l: &mut Launcher| {
        let Some(g) = l.game(&id) else { return };
        match nm_core::variants::set_finished(&g, on) {
            Err(e) => l.show_text("Not marked", &e),
            Ok(()) => l.rebuild_game(&id, true, crate::pages::game_page),
        }
    } };
    match nm_core::variants::finished(&g.id) {
        None => Item::new("Mark this run finished", "", true).icon('\u{E73E}')
            .info("Move Pokemon and shared saves are off while a randomized run is going, so its Pokemon stay in it. Marking it finished turns them back on for this game.")
            .run(toggle(true)),
        Some(when) => Item::new("Run finished: mark it as still going", "", true).icon('\u{E73E}')
            .info(&format!("Marked finished {}: Move Pokemon and shared saves are on for this game. Select to turn them off again.", when))
            .run(toggle(false)),
    }
}

/// A randomized dump found in a ROM folder: what differs from the clean game.
fn dump_items(g: &GameEntry) -> Vec<Item> {
    let parts: Vec<&str> = g.randomized_dump.iter().flatten().map(|p| randomizer::part_name(p)).collect();
    let list = match parts.len() { 0 => "its game data".to_string(), 1 => parts[0].to_string(), n => format!("{} and {}", parts[..n - 1].join(", "), parts[n - 1]) };
    let base = g.title.trim_end_matches(" (randomized dump)").to_string();
    let file = g.roms.first().map(|r| r.file.clone()).unwrap_or_default();
    let body = format!("{} differs from a clean {} in its {}, so it's a randomized run of its own: its own saves, and its own 3DSrecomp+Zakuro build. What Zakuro finds while it plays is never shared.\n\nYour file isn't changed.",
        nm_core::library::file_name(&file), base, list);
    let mut info = Item::new("Randomized dump", "", true).icon('\u{E946}').info(&format!("Changed: {}.", list));
    info.records = vec![nm_core::library::file_name(&file)];
    let title = g.title.clone();
    vec![info.run(move |l| l.show_text(&title, &body))]
}

/// A variant's rows: what it is, and deleting it.
fn variant_items(g: &GameEntry) -> Vec<Item> {
    let Some(v) = nm_core::variants::read(&g.id) else { return Vec::new() };
    let o = Options::from_text(&v.options);
    let plays = if v.is_rom() { "It plays on Fulldex from its own changed copy of the game" } else { "It plays on 3DSrecomp+Zakuro with its base game's build" };
    let mut body = format!("{} with seed {}, made {}.\n\n", g.title, v.seed, v.made);
    for line in &v.summary { body.push_str(&format!("{}\n", line)); }
    body.push_str(&format!("\nWild Pokemon {}, trainers {}, types {}, abilities {}, evolutions {}{}.\n\n{}, and has saves of its own. The same seed and choices on the same game make the same run.",
        match o.wild { Wild::Off => "unchanged", Wild::PerArea => "per area", Wild::Global => "swapped everywhere alike" },
        if o.trainers { "changed" } else { "unchanged" }, if o.types { "changed" } else { "unchanged" }, if o.abilities { "changed" } else { "unchanged" }, if o.evolutions { "changed" } else { "unchanged" },
        if o.similar { ", picks of similar strength" } else { "" }, plays));
    let mut info = Item::new(&format!("Randomized run: seed {}", v.seed), "", true).icon('\u{E946}').info("What this run changed, and its seed to share.");
    info.records = v.summary.clone();
    let title = g.title.clone();
    let mut out = vec![info.run(move |l| l.show_text(&title, &body))];
    let id = g.id.clone();
    out.push(Item::new("Delete this randomized run", "", true).icon('\u{E74D}').info("Its saves go to its backups first.").run(move |l| { let id = id.clone(); l.push_game(&id, |_, g| delete_page(g)); }));
    out
}

fn delete_page(g: &GameEntry) -> Page {
    let mut p = Page::new(&format!("Delete {}?", g.title));
    p.theme = Some(theme_of(g));
    p.fit_body = true;
    p.body = Some(format!("{} and its saves leave the launcher. A copy of its saves stays in the launcher's save backups. {} itself isn't touched.", g.title, g.title.trim_end_matches(" Randomized")));
    let id = g.id.clone();
    p.items.push(Item::new("Delete", "", true).icon('\u{E74D}').run(move |l| {
        let Some(g) = l.game(&id) else { return };
        l.busy("Deleting the run", move || nm_core::variants::delete(&g), |l, r| match r {
            Err(e) => l.show_text("Not deleted", &e),
            Ok(()) => crate::more_pages::rescan(l, |l| { l.pages.pop(); l.pages.pop(); }),
        });
    }));
    p.items.push(Item::new("Keep it", "", true).icon('\u{E711}').run(|l| { l.pages.pop(); }));
    p
}

// ---------- the games Gen1Recomp plays: a run is a save of its own ----------
const GB_OPTIONS_FILE: &str = "randomize-gb-options.txt";
fn gb_options() -> Options {
    let t = config::read(GB_OPTIONS_FILE, "");
    if t.trim().is_empty() { return Options { wild: Wild::PerArea, trainers: true, starters: true, statics: false, types: false, abilities: false, evolutions: false, similar: false, legends: false }; }
    Options::from_text(&t)
}
fn set_gb_options(o: &Options) { config::write(GB_OPTIONS_FILE, &o.to_text()); }

/// Red to Crystal, Ruby to Emerald: a game Gen1Recomp plays, prepared there.
pub fn can_randomize_gb(g: &GameEntry) -> bool { g.ctr.is_none() && gb_runs::supported(g) && g.on_gen1() }

fn gb_page(_c: &Ctx, g: &GameEntry) -> Page {
    let mut p = Page::new(&format!("Randomize {}", g.title.replace("Pokemon ", "")));
    p.theme = Some(theme_of(g));
    p.game_id = Some(g.id.clone());
    let o = gb_options();
    let s = randomizer::seed_text(seed(&g.id));
    let id = g.id.clone();
    p.items.push(Item::new("Start a randomized run", "", gb::any(&o)).icon('\u{E768}')
        .info(&format!("Makes a new save of {} that plays randomized on Gen1Recomp, with a save slot of its own, and puts it in use. Your other saves and your ROM aren't changed: switch back to them on the Saves page. Seed {}.", g.title, s))
        .run({ let id = id.clone(); move |l| create_gb(l, &id) }));
    p.items.push(Item::new(&format!("Seed: {}", s), "", true).icon('\u{E70F}')
        .info("The same seed and choices make the same run, so a friend can play yours. Select to type one: any word works.")
        .run({ let id = id.clone(); move |l| {
            let id2 = id.clone();
            l.ask_text("Seed", "Type a seed (any word or number):", &randomizer::seed_text(seed(&id)), Box::new(move |l, t| {
                if let Some(v) = t.as_deref().and_then(randomizer::parse_seed) { config::write(&seed_file(&id2), &randomizer::seed_text(v)); }
                l.rebuild_game(&id2, true, gb_page);
            }));
        } }));
    p.items.push(Item::new("New seed", "", true).icon('\u{E72C}').info("Rolls a new random seed.")
        .run({ let id = id.clone(); move |l| { config::write(&seed_file(&id), &randomizer::seed_text(randomizer::new_seed())); l.rebuild_game(&id, true, gb_page); } }));
    let wild = match o.wild { Wild::Off => "Off", Wild::PerArea => "Each area its own", Wild::Global => "Same swap everywhere" };
    p.items.push(Item::new(&format!("Wild Pokemon: {}", wild), "", true).icon('\u{E8AB}')
        .info("Each area its own: places get their own new Pokemon. Same swap everywhere: one Pokemon always becomes the same other one, all over the game. Fishing too; levels stay.")
        .run({ let id = id.clone(); move |l| { let mut o = gb_options(); o.wild = match o.wild { Wild::Off => Wild::PerArea, Wild::PerArea => Wild::Global, Wild::Global => Wild::Off }; set_gb_options(&o); l.rebuild_game(&id, true, gb_page); } }));
    let mut toggle = |label: &str, on: bool, info: &str, flip: fn(&mut Options)| {
        let id = id.clone();
        p.items.push(Item::new(&format!("{}: {}", label, if on { "On" } else { "Off" }), "", true).icon(if on { '\u{E73E}' } else { '\u{E711}' }).info(info)
            .run(move |l| { let mut o = gb_options(); flip(&mut o); set_gb_options(&o); l.rebuild_game(&id, true, gb_page); }));
    };
    toggle("Trainers' Pokemon", o.trainers, "Every trainer's team, your rival, gym leaders and the Elite Four included. Levels stay.", |o| o.trainers = !o.trainers);
    toggle("Starters and gifts", o.starters, "The Pokemon you're given, starters included (not Ruby, Sapphire and Emerald's). Eggs, a trainer's own Pokemon (such as Kenya) and Yellow's partner Pikachu stay, as their stories check for them.", |o| o.starters = !o.starters);
    toggle("Types", o.types, "New types for every Pokemon, the same through each evolution family. One type stays one type.", |o| o.types = !o.types);
    toggle("Evolutions", o.evolutions, "Each Pokemon evolves into a random other one, the same way and at the same level as before.", |o| o.evolutions = !o.evolutions);
    toggle("Legendaries in the mix", o.legends, "Legendary and Mythical Pokemon can turn up in the wild, in trainers' teams and as gifts.", |o| o.legends = !o.legends);
    let more = match g.gen1.as_deref() {
        Some("gold" | "silver" | "crystal") => " So do the Pokemon in trees, under rocks and the roaming ones.",
        Some("ruby" | "sapphire" | "emerald") => " So does the starter from Professor Birch's bag.",
        _ => "",
    };
    p.items.push(Item::new("Not changed in this game", "", false).icon('\u{E946}')
        .info(&format!("Pokemon you meet once (legendaries, Snorlax), TMs and abilities stay as they are.{} Gen1Recomp's mods have no way to change these yet.", more)));
    p
}

fn create_gb(l: &mut Launcher, id: &str) {
    let Some(g) = l.game(id) else { return };
    let (o, s) = (gb_options(), seed(id));
    let games = l.games().to_vec();
    let id = id.to_string();
    l.busy(&format!("Randomizing {}", g.title), move || gb_runs::create(&games, &g, &o, s), move |l, r| match r {
        Err(e) => l.show_text("Not randomized", &format!("Nothing was changed.\n\n{}", e)),
        Ok(_) => {
            config::write(&seed_file(&id), &randomizer::seed_text(randomizer::new_seed()));
            close_randomize(l, &id);
            l.rebuild_game(&id, true, crate::pages::game_page);
            l.show_text("Randomized run ready", "It's the save in use now: Play starts it. Your other saves are on the Saves page, as they were.\n\nMove Pokemon and sharing this save with another engine are off until you mark the run finished.");
        }
    });
}

/// The run in use, on its game's page: what it is, and marking it finished.
pub fn gb_run_items(g: &GameEntry) -> Vec<Item> {
    let Some(r) = gb_runs::current(g) else { return Vec::new() };
    let o = Options::from_text(&r.options);
    let mut body = format!("This save is a randomized run of {}, seed {}, made {}.\n\n", g.title, r.seed, r.made);
    for line in &r.summary { body.push_str(&format!("{}\n", line)); }
    body.push_str(&format!("\nWild Pokemon {}, trainers {}, starters and gifts {}, types {}, evolutions {}.\n\nIt plays randomized on Gen1Recomp only. The same seed and choices on the same game make the same run.",
        match o.wild { Wild::Off => "unchanged", Wild::PerArea => "per area", Wild::Global => "swapped everywhere alike" },
        if o.trainers { "changed" } else { "unchanged" }, if o.starters { "changed" } else { "unchanged" }, if o.types { "changed" } else { "unchanged" }, if o.evolutions { "changed" } else { "unchanged" }));
    let mut info = Item::new(&format!("Randomized run: seed {}", r.seed), "", true).icon('\u{E946}').info("What this run changes, and its seed to share.");
    info.records = r.summary.clone();
    let title = g.title.clone();
    let mut out = vec![info.run(move |l| l.show_text(&title, &body))];
    if r.active() {
        let id = g.id.clone();
        out.push(Item::new("Mark this run finished", "", true).icon('\u{E73E}').info("Move Pokemon and sharing this save with another engine come back for it. It still plays randomized.")
            .run(move |l| {
                let Some(g) = l.game(&id) else { return };
                match gb_runs::finish(&g) {
                    Err(e) => l.show_text("Not changed", &e),
                    Ok(()) => l.rebuild_game(&id, true, crate::pages::game_page),
                }
            }));
    }
    out
}