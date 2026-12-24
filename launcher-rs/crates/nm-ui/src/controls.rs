//! A game's controller buttons page and the "press a button" step that changes one.
use crate::launcher::Launcher;
use crate::model::{Item, Page};
use nm_core::bindings::{self, Family};
use nm_core::game_entry::GameEntry;

pub fn family(code: u8) -> Family { match code { 1 => Family::PlayStation, 2 => Family::Nintendo, _ => Family::Xbox } }

pub fn controls_page(g: &GameEntry, fam: Family) -> Page {
    let mut p = Page::new(&format!("{} controller", g.title));
    p.theme = Some(crate::pages::theme_of(g));
    p.game_id = Some(g.id.clone());
    if let Some(why) = bindings::unsupported(g) {
        p.body = Some(why.to_string());
        return p;
    }
    let custom = bindings::load(g).is_some();
    let note = if custom { "Select to change it." } else { "Not changed yet: the game uses its engine's own buttons. Changing one sets the rest by the letters on your controller." };
    for (a, i) in bindings::starting_map(g) {
        let (id, label) = (g.id.clone(), bindings::action_label(&a));
        let info = format!("{} on the console: {} on your controller. {}", label, bindings::input_label(&i, fam), note);
        let mut it = Item::new(&label, "", true).icon('\u{E7FC}').info(&info);
        it.tile_hint = format!("Your controller's {}", bindings::input_label(&i, fam));
        p.items.push(it.run(move |l| l.push(capture_page(&id, &a))));
    }
    if custom {
        let id = g.id.clone();
        p.items.push(Item::new("Use the engine's own buttons", "", true).icon('\u{E777}').info("Forgets this game's buttons; the engine's own come back at the next start.").run(move |l| {
            if let Some(g) = l.game(&id) { bindings::reset(&g); nm_core::report::count("controls.changed"); }
            let fam = family(l.pad_family);
            l.rebuild_game(&id, false, |_, g| controls_page(g, fam));
        }));
    }
    p
}

fn capture_page(id: &str, action: &str) -> Page {
    let mut p = Page::new("Press a button");
    p.game_id = Some(id.to_string());
    p.body = Some(format!("Press the controller button for {}.\n\nEsc or Back cancels.", bindings::action_label(action)));
    p.capture = Some(action.to_string());
    p
}

impl Launcher {
    /// While "Press a button" is on top: takes the first press after every button was let go, so the press that
    /// opened it doesn't count. Returns (capturing, page changed).
    pub fn capture_tick(&mut self, pressed: Option<&str>) -> (bool, bool) {
        if self.pad_hold {
            if pressed.is_none() { self.pad_hold = false; }
            return (self.pad_hold, false);
        }
        let Some(top) = self.pages.last_mut() else { return (false, false) };
        let Some(action) = top.capture.clone() else { return (false, false) };
        let Some(input) = pressed else { top.capture_armed = true; return (true, false) };
        if !top.capture_armed { return (true, false); }
        let Some(id) = top.game_id.clone() else { return (true, false) };
        self.pages.pop();
        self.pad_hold = true;
        if let Some(g) = self.game(&id) {
            let mut map = bindings::starting_map(&g);
            bindings::assign(&mut map, &action, input);
            if bindings::save(&g, &map).is_ok() { nm_core::report::count("controls.changed"); }
        }
        let fam = family(self.pad_family);
        self.rebuild_game(&id, true, |_, g| controls_page(g, fam));
        (true, true)
    }
}
