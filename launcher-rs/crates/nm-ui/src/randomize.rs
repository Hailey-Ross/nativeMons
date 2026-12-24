//! Randomized runs of 3DS games: the Randomize page (seed, what to change, create) and a run's own rows.

use crate::launcher::Launcher;
use crate::model::{Item, Page};
use crate::pages::{theme_of, Ctx};
use nm_core::config;
use nm_core::game_entry::GameEntry;
use nm_core::randomizer::{self, Options, Wild};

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

/// A 3DS game the randomizer knows, played on 3DSrecomp+Zakuro (the engine a run's files are laid into).
pub fn can_randomize(g: &GameEntry) -> bool {
    !g.is_hack() && g.on_recomp() && g.ctr.as_deref().and_then(randomizer::game_for).is_some()
}

fn gen7(g: &GameEntry) -> bool { g.ctr.as_deref().and_then(randomizer::game_for).is_some_and(|x| x.gen7()) }

pub fn randomize_page(_c: &Ctx, g: &GameEntry) -> Page {
    let mut p = Page::new(&format!("Randomize {}", g.title.replace("Pokemon ", "")));
    p.theme = Some(theme_of(g));
    p.game_id = Some(g.id.clone());
    let o = options();
    let s = randomizer::seed_text(seed(&g.id));
    let id = g.id.clone();
    p.items.push(Item::new("Start a randomized run", "", o.any()).icon('\u{E768}')
        .info(&format!("Makes {} Randomized, a game of its own beside {} with its own saves. Your dump and your saves of {} aren't changed. Seed {}.", g.title, g.title, g.title, s))
        .run({ let id = id.clone(); move |l| create(l, &id) }));
    p.items.push(Item::new(&format!("Seed: {}", s), "", true).icon('\u{E70F}')
        .info("The same seed and choices make the same run, so a friend can play yours. Select to type one: any word works.")
        .run({ let id = id.clone(); move |l| {
            let id2 = id.clone();
            l.ask_text("Seed", "Type a seed (any word or number):", &randomizer::seed_text(seed(&id)), Box::new(move |l, t| {
                if let Some(v) = t.as_deref().and_then(randomizer::parse_seed) { config::write(&seed_file(&id2), &randomizer::seed_text(v)); }
                l.rebuild_game(&id2, true, randomize_page);
            }));
        } }));
    p.items.push(Item::new("New seed", "", true).icon('\u{E72C}').info("Rolls a new random seed.")
        .run({ let id = id.clone(); move |l| { config::write(&seed_file(&id), &randomizer::seed_text(randomizer::new_seed())); l.rebuild_game(&id, true, randomize_page); } }));
    let wild = match o.wild { Wild::Off => "Off", Wild::PerArea => "Each area its own", Wild::Global => "Same swap everywhere" };
    let size = if gen7(g) { " This game keeps all its wild Pokemon in one big file, so a run that changes them takes about 350 MB of disk (480 MB in Ultra Sun and Ultra Moon)." } else { "" };
    p.items.push(Item::new(&format!("Wild Pokemon: {}", wild), "", true).icon('\u{E8AB}')
        .info(&format!("Each area its own: every place gets its own new Pokemon. Same swap everywhere: one Pokemon always becomes the same other one, all over the game. Levels stay.{}", size))
        .run({ let id = id.clone(); move |l| { let mut o = options(); o.wild = match o.wild { Wild::Off => Wild::PerArea, Wild::PerArea => Wild::Global, Wild::Global => Wild::Off }; set_options(&o); l.rebuild_game(&id, true, randomize_page); } }));
    let mut toggle = |label: &str, on: bool, info: &str, flip: fn(&mut Options)| {
        let id = id.clone();
        p.items.push(Item::new(&format!("{}: {}", label, if on { "On" } else { "Off" }), "", true).icon(if on { '\u{E73E}' } else { '\u{E711}' }).info(info)
            .run(move |l| { let mut o = options(); flip(&mut o); set_options(&o); l.rebuild_game(&id, true, randomize_page); }));
    };
    toggle("Trainers' Pokemon", o.trainers, "Every trainer's team, gym leaders and the Elite Four included. Levels stay; their moves become what each new Pokemon knows at that level.", |o| o.trainers = !o.trainers);
    if gen7(g) {
        toggle("Starters", o.starters, "Three different first-stage Pokemon that evolve twice. The scene where you choose still shows the usual three.", |o| o.starters = !o.starters);
        toggle("Gift and static Pokemon", o.statics, "Pokemon you're given or meet once, such as Type: Null. The story's own legendaries stay, so its scenes still match.", |o| o.statics = !o.statics);
    }
    toggle("Types", o.types, "New types for every Pokemon, the same through each evolution family. One type stays one type.", |o| o.types = !o.types);
    toggle("Abilities", o.abilities, "New abilities, the same through each evolution family. Pokemon whose forms hang on their ability keep it, and none get Wonder Guard or a trapping ability.", |o| o.abilities = !o.abilities);
    toggle("Evolutions", o.evolutions, "Each Pokemon evolves into a random other one, the same way and at the same level as before.", |o| o.evolutions = !o.evolutions);
    toggle("Similar strength", o.similar, "New Pokemon are about as strong as the ones they replace (by base stat total), so the game's difficulty stays close.", |o| o.similar = !o.similar);
    toggle("Legendaries in the mix", o.legends, "Legendary, Mythical and Ultra Beast Pokemon can turn up in the wild and in trainers' teams.", |o| o.legends = !o.legends);
    if !gen7(g) {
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
                l.pages.pop();
                if let Some(g) = l.game(&v.id) { l.push(crate::pages::game_page(l.ctx(), &g)); }
            });
        }
    });
}

/// A run's rows on its game page: what it is, and deleting it.
pub fn variant_items(g: &GameEntry) -> Vec<Item> {
    let Some(v) = nm_core::variants::read(&g.id) else { return Vec::new() };
    let o = Options::from_text(&v.options);
    let mut body = format!("{} with seed {}, made {}.\n\n", g.title, v.seed, v.made);
    for line in &v.summary { body.push_str(&format!("{}\n", line)); }
    body.push_str(&format!("\nWild Pokemon {}, trainers {}, types {}, abilities {}, evolutions {}{}.\n\nIt plays on 3DSrecomp+Zakuro with its base game's build, and has saves of its own. The same seed and choices on the same game make the same run.",
        match o.wild { Wild::Off => "unchanged", Wild::PerArea => "per area", Wild::Global => "swapped everywhere alike" },
        if o.trainers { "changed" } else { "unchanged" }, if o.types { "changed" } else { "unchanged" }, if o.abilities { "changed" } else { "unchanged" }, if o.evolutions { "changed" } else { "unchanged" },
        if o.similar { ", picks of similar strength" } else { "" }));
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
