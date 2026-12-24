//! The guide overlay (GuideTick, OpenGuide, GuideOverlay), line by line from the C#: the guide button while a game
//! runs opens Resume, Settings, Controls and Close game over the game's screen, by controller, keys or mouse. The
//! window is the platform's; this is its state, input and drawing.

use crate::input::{Key, A, B, DOWN, UP};
use crate::launcher::Launcher;
use nm_draw::{Color, Graphics, RectangleF};

#[derive(Debug, PartialEq, Eq)]
pub enum GuideOut { Stay, Redraw, Resume, CloseGame, DexChanged }

/// What the live loop needs to open it: the game's window, and the overlay's contents.
pub struct GuideOpen { pub game_window: isize, pub guide: Guide }

pub struct Guide {
    pub title: String,
    pub controls: String,
    pub accent: Color,
    pub sel: i32,
    pub show_controls: bool,
    pub confirm_close: bool,
    ready: bool,
    prev: u16,
    guide_prev: bool,
    dex_prev: bool,
    pub rows: Vec<RectangleF>,
    /// Where the pointer rested when the overlay opened: only a real move picks the row under it.
    rest: Option<(f32, f32)>,
    /// The Pokedex for the running game (Settings: "Pokedex while you play"), its row, and whether it's showing.
    pub dex: Option<crate::dex_overlay::DexOverlay>,
    pub dex_shown: bool,
    /// Opened by F3 or L3 + R3 straight into the Pokedex: back from its list returns to the game.
    pub dex_direct: bool,
    /// The Settings card: the same files as the launcher's Settings page, written at once.
    pub settings_shown: bool,
    pub set_sel: i32,
}

impl Guide {
    pub fn new(title: &str, controls: &str, accent: Color) -> Guide {
        Guide { title: title.into(), controls: controls.into(), accent, sel: 0, show_controls: false, confirm_close: false, ready: false, prev: 0, guide_prev: true, dex_prev: true, rows: Vec::new(), rest: None, dex: None, dex_shown: false, dex_direct: false, settings_shown: false, set_sel: 0 }
    }
    fn n(&self) -> i32 { if self.dex.is_some() { 5 } else { 4 } }
    fn settings_at(&self) -> i32 { self.n() - 3 }
    fn close_at(&self) -> i32 { self.n() - 1 }
    fn controls_at(&self) -> i32 { self.n() - 2 }
    /// PollPad, every 16 ms: buttons still held from opening it don't count; the guide button, F3 or L3 + R3 again
    /// resumes.
    pub fn poll(&mut self, b: u16, gd: bool, dexd: bool) -> GuideOut {
        if !self.ready { self.prev = b; self.guide_prev = gd; self.dex_prev = dexd; self.ready = true; return GuideOut::Stay; }
        let pressed = b & !self.prev;
        self.prev = b;
        let guide = (gd && !self.guide_prev) || (dexd && !self.dex_prev);
        self.guide_prev = gd;
        self.dex_prev = dexd;
        if guide { return GuideOut::Resume; }
        if self.dex_shown { return self.dex_out(|d| d.pressed(pressed)); }
        if pressed & UP != 0 { self.act("up") } else if pressed & DOWN != 0 { self.act("down") }
        else if pressed & A != 0 { self.act("ok") } else if pressed & B != 0 { self.act("back") } else { GuideOut::Stay }
    }
    fn dex_out(&mut self, f: impl FnOnce(&mut crate::dex_overlay::DexOverlay) -> crate::dex_overlay::DexOut) -> GuideOut {
        use crate::dex_overlay::DexOut;
        let Some(d) = self.dex.as_mut() else { return GuideOut::Stay };
        match f(d) {
            DexOut::Stay => GuideOut::Stay,
            DexOut::Redraw => GuideOut::Redraw,
            DexOut::Back => { if self.dex_direct { return GuideOut::Resume; } self.dex_shown = false; GuideOut::Redraw }
        }
    }
    /// A key from the overlay's window (a Windows virtual key).
    pub fn key_vk(&mut self, vk: u32) -> GuideOut {
        if self.dex_shown { return self.dex_out(|d| d.key_vk(vk)); }
        self.key(Key::from_vk(vk))
    }
    pub fn wheel(&mut self, delta: i32) -> GuideOut { if self.dex_shown { self.dex_out(|d| d.wheel(delta)) } else { GuideOut::Stay } }
    /// ProcessCmdKey.
    pub fn key(&mut self, k: Key) -> GuideOut {
        match k { Key::Up => self.act("up"), Key::Down => self.act("down"), Key::Enter => self.act("ok"), Key::Escape | Key::Back => self.act("back"), _ => GuideOut::Stay }
    }
    pub fn mouse_move(&mut self, x: f32, y: f32) -> GuideOut {
        if self.dex_shown { return self.dex_out(|d| d.mouse_move(x, y)); }
        if self.rest.is_none_or(|r| r == (x, y)) { self.rest = Some((x, y)); return GuideOut::Stay; }
        for i in 0..self.rows.len() {
            if !self.rows[i].contains(nm_draw::PointF::new(x, y)) { continue; }
            if self.settings_shown { if self.set_sel != i as i32 { self.set_sel = i as i32; return GuideOut::Redraw; } return GuideOut::Stay; }
            if self.sel != i as i32 { self.sel = i as i32; if i as i32 != self.close_at() { self.confirm_close = false; } return GuideOut::Redraw; }
        }
        GuideOut::Stay
    }
    pub fn click(&mut self, x: f32, y: f32, right: bool) -> GuideOut {
        if self.dex_shown { return self.dex_out(|d| d.click(x, y, right)); }
        if right { return self.act("back"); }
        for i in 0..self.rows.len() {
            if self.rows[i].contains(nm_draw::PointF::new(x, y)) { if self.settings_shown { self.set_sel = i as i32; } else { self.sel = i as i32; } return self.act("ok"); }
        }
        GuideOut::Stay
    }
    /// Do: closing asks twice, as anything after the last save in the game is lost.
    fn act(&mut self, a: &str) -> GuideOut {
        if self.settings_shown { return self.settings_act(a); }
        match a {
            "up" => self.sel = (self.sel + self.n() - 1) % self.n(),
            "down" => self.sel = (self.sel + 1) % self.n(),
            "back" => { if self.show_controls { self.show_controls = false; } else { return GuideOut::Resume; } }
            "ok" => {
                if self.sel == 0 { return GuideOut::Resume; }
                if self.dex.is_some() && self.sel == 1 { self.dex_shown = true; self.dex_direct = false; nm_core::report::count("dex.overlay.open"); return GuideOut::Redraw; }
                if self.sel == self.settings_at() { self.settings_shown = true; self.set_sel = 0; self.show_controls = false; return GuideOut::Redraw; }
                if self.sel == self.controls_at() { self.show_controls = !self.show_controls; }
                if self.sel == self.close_at() { if !self.confirm_close { self.confirm_close = true; } else { return GuideOut::CloseGame; } }
            }
            _ => {}
        }
        if self.sel != self.close_at() { self.confirm_close = false; }
        GuideOut::Redraw
    }
    /// The Settings card: the button layout and Pokedex hints, then Back. Each change is written at once.
    fn settings_act(&mut self, a: &str) -> GuideOut {
        let n = SETTINGS_ROWS as i32;
        match a {
            "up" => self.set_sel = (self.set_sel + n - 1) % n,
            "down" => self.set_sel = (self.set_sel + 1) % n,
            "back" => self.settings_shown = false,
            "ok" => match self.set_sel {
                0 => nm_core::bindings::set_layout(nm_core::bindings::layout().next()),
                1 => { crate::dex::set_hints(!crate::dex::hints_enabled()); return GuideOut::DexChanged; }
                _ => self.settings_shown = false,
            },
            _ => {}
        }
        GuideOut::Redraw
    }
    /// OnPaint: GuideOverlay.Draw over the whole overlay; the rows are kept for the mouse.
    pub fn draw(&mut self, hooks: &mut crate::hooks::TestHooks, g: &mut Graphics, size: (i32, i32), t: f32) {
        if self.dex_shown { if let Some(d) = self.dex.as_mut() { d.draw(hooks, g, size, t); return; } }
        if self.settings_shown { self.rows = settings_draw(hooks, g, size, self.accent, self.set_sel); return; }
        self.rows = crate::launcher::guide_draw(hooks, g, size, &self.title, &self.controls, self.accent, self.sel, self.show_controls, self.confirm_close, self.dex.is_some());
    }
    /// A sprite still on its way: the next frames redraw until it shows.
    pub fn waiting(&self) -> bool { self.dex_shown && self.dex.as_ref().is_some_and(|d| d.spinning) }
}

const SETTINGS_ROWS: usize = 3;
/// The guide's Settings card, read from the files each time so it shows what the launcher's Settings page shows.
pub fn settings_draw(hooks: &mut crate::hooks::TestHooks, g: &mut Graphics, size: (i32, i32), accent: Color, sel: i32) -> Vec<RectangleF> {
    let (layout, hints) = (nm_core::bindings::layout(), crate::dex::hints_enabled());
    let rows = [crate::controls::layout_row(layout), crate::dex::hints_row(hints), "Back".to_string()];
    let info = match sel {
        0 => crate::controls::layout_info(layout),
        1 => crate::dex::hints_info(hints),
        _ => "Back to the menu. These are the same settings as in the launcher's Settings.".to_string(),
    };
    let names: Vec<&str> = rows.iter().map(String::as_str).collect();
    let card = crate::launcher::GuideCard { title: "Settings", rows: &names, sel, accent, danger: None, detail: Some((SETTINGS_ROWS - 1, &info)), note: None, hint: "A  change      B  back      Guide  resume" };
    crate::launcher::guide_card(hooks, g, size, &card)
}

impl Launcher {
    /// After a setting changed over a game: the Pokedex is read again, so hints show (or hide) at once.
    pub fn guide_refresh(&mut self, guide: &mut Guide) {
        if guide.dex.is_none() { return; }
        let cur = self.ctx.as_ref().and_then(|c| c.current.map(|i| c.lib.games[i].clone()));
        if let Some(d) = cur.and_then(|g| self.dex_overlay_for(&g)) { guide.dex = Some(d); }
    }
    /// GuideTick (never in a replay): the guide button (or, with the Pokedex on, F3 or L3 + R3) pressed while a game
    /// runs, and no guide open yet.
    pub fn guide_tick(&mut self, down: bool, dex: bool, open_now: bool) -> Option<GuideOpen> {
        let (was, dex_was) = (self.jobs.guide_was, self.jobs.dex_was);
        self.jobs.guide_was = down;
        self.jobs.dex_was = dex;
        let by_dex = dex && !dex_was && crate::dex::overlay_enabled();
        if self.hooks.replay || !((down && !was) || by_dex) { return None; }
        // Rust only: each press is noted with what happened (state\guide-note.txt), so a miss can be read afterward.
        let note = |why: &str| nm_core::config::write("guide-note.txt", &format!("{:?} {}", std::time::SystemTime::now(), why));
        if !self.job || !self.job_is_game || open_now { note(&format!("not opened: job {} game {} open {}", self.job, self.job_is_game, open_now)); return None; }
        let pid = self.jobs.proc.as_ref().map_or(0, |p| p.id());
        // Linux: a game drawing through Wayland has no X11 window to find; -pid stands for it (main screen, SIGTERM to close).
        let w = match self.jobs.proc.as_mut().and_then(|p| p.main_window()).map(|w| w.0).filter(|&w| w != 0) {
            Some(w) => w,
            None if cfg!(unix) && pid != 0 => -(pid as isize),
            None => { note(&format!("not opened: no window for pid {}", pid)); return None; }
        };
        let cur = self.ctx.as_ref().and_then(|c| c.current.map(|i| c.lib.games[i].clone()));
        // Fulldex (1.8.0 on) has its own guide menu in its DS games: two would open at once (its Pokedex key still works).
        if !by_dex && cur.as_ref().is_some_and(|g| g.is_ds() && g.engine() == "fulldex") { note("not opened: Fulldex has its own"); return None; }
        let dex_ov = if crate::dex::overlay_enabled() { cur.as_ref().and_then(|g| self.dex_overlay_for(g)) } else { None };
        if by_dex && dex_ov.is_none() { note("not opened: no Pokedex for this game"); return None; }
        note(&format!("opened over pid {} window {}{}", pid, w, if by_dex { " (Pokedex)" } else { "" }));
        let title = cur.as_ref().map(|g| g.title.clone()).unwrap_or_else(|| self.job_title.clone());
        let controls = crate::pages::controls_for(&cur.as_ref().map(|g| g.engine()).unwrap_or_default());
        let accent = crate::launcher::accent(&self.cur());
        let mut guide = Guide::new(&title, &controls, accent);
        guide.dex = dex_ov;
        if by_dex { guide.dex_shown = true; guide.dex_direct = true; nm_core::report::count("dex.overlay.open"); }
        Some(GuideOpen { game_window: w, guide })
    }
    /// The running game's own Pokedex, for the overlay: the Pokedex already read (or read now), and each Pokemon's
    /// answer for this game. None for games the tables don't cover (romhacks, fan games, modified dumps).
    pub fn dex_overlay_for(&mut self, g: &nm_core::game_entry::GameEntry) -> Option<crate::dex_overlay::DexOverlay> {
        use nm_core::dex_data as dd;
        let v = dd::for_game(g)?;
        if self.dex.is_none() { self.ensure_dex().ok()?; }
        let (c, d) = (self.ctx(), self.dex.as_ref()?);
        let only = Some(g.id.as_str());
        let all = !d.by.iter().any(|(o, _)| o == &g.id);
        let hints = crate::dex::hints_enabled();
        let last = g.dex.clamp(1, crate::sprites::MAX_DEX);
        let rows = (1..=last).map(|id| {
            let (seen, caught) = (d.seen(c, id, only), d.caught(c, id, only));
            let types = dd::typing(id as u16, v.gen).iter().map(|&i| crate::dex::titled(dd::types()[i].0)).collect();
            let answer = if seen || all || hints { crate::dex::game_answer(c, d, id, only).map(std::rc::Rc::new) } else { None };
            crate::dex_overlay::DexRow { id, name: d.name(id), seen, caught, types, answer }
        }).collect();
        let short = g.title.trim_start_matches("Pokemon ").trim_start_matches("Pok\u{e9}mon ").to_string();
        let mut ov = crate::dex_overlay::DexOverlay::new(&g.title, &short, crate::launcher::accent(&crate::pages::theme_of(g)), rows, all);
        ov.hints = hints;
        Some(ov)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_asks_twice_and_back_resumes() {
        let mut g = Guide::new("Pokemon Platinum", "keys", Color::WHITE);
        // The first poll only takes what's held.
        assert_eq!(g.poll(A, true, false), GuideOut::Stay);
        assert_eq!(g.poll(A, true, false), GuideOut::Stay);
        assert_eq!(g.poll(0, false, false), GuideOut::Stay);
        assert_eq!(g.poll(UP, false, false), GuideOut::Redraw);
        assert_eq!(g.sel, 3);
        assert_eq!(g.poll(A, false, false), GuideOut::Redraw);
        assert!(g.confirm_close);
        assert_eq!(g.key(Key::Enter), GuideOut::CloseGame);
        let mut g = Guide::new("x", "keys", Color::WHITE);
        g.key(Key::Down);
        g.key(Key::Down);
        assert_eq!(g.key(Key::Enter), GuideOut::Redraw);
        assert!(g.show_controls);
        assert_eq!(g.key(Key::Escape), GuideOut::Redraw);
        assert!(!g.show_controls);
        assert_eq!(g.key(Key::Escape), GuideOut::Resume);
        // Moving off Close game takes the second ask back.
        let mut g = Guide::new("x", "keys", Color::WHITE);
        g.rows = (0..4).map(|i| RectangleF::new(0.0, i as f32 * 10.0, 10.0, 10.0)).collect();
        assert_eq!(g.click(5.0, 35.0, false), GuideOut::Redraw);
        assert!(g.confirm_close);
        // The pointer's first report is where it rests (as the overlay opens under it): nothing changes.
        assert_eq!(g.mouse_move(5.0, 35.0), GuideOut::Stay);
        assert_eq!(g.mouse_move(5.0, 5.0), GuideOut::Redraw);
        assert!(!g.confirm_close && g.sel == 0);
        assert_eq!(g.click(5.0, 5.0, true), GuideOut::Resume);
        // The guide button pressed again resumes.
        let mut g = Guide::new("x", "keys", Color::WHITE);
        g.poll(0, false, false);
        assert_eq!(g.poll(0, true, false), GuideOut::Resume);
    }
    #[test]
    fn settings_card_opens_and_goes_back() {
        let mut g = Guide::new("x", "keys", Color::WHITE);
        g.key(Key::Down);
        assert_eq!(g.key(Key::Enter), GuideOut::Redraw);
        assert!(g.settings_shown && g.set_sel == 0);
        g.key(Key::Up);
        assert_eq!(g.set_sel, 2);
        assert_eq!(g.key(Key::Enter), GuideOut::Redraw);
        assert!(!g.settings_shown);
        // B in the card goes back to the menu; B again resumes.
        g.key(Key::Enter);
        assert!(g.settings_shown);
        assert_eq!(g.key(Key::Escape), GuideOut::Redraw);
        assert!(!g.settings_shown);
        assert_eq!(g.key(Key::Escape), GuideOut::Resume);
        // With the Pokedex: Settings sits beside it.
        let mut g = Guide::new("x", "keys", Color::WHITE);
        g.dex = Some(crate::dex_overlay::DexOverlay::new("Pokemon Red", "Red", Color::WHITE, Vec::new(), true));
        assert_eq!(g.settings_at(), 2);
        assert_eq!(g.close_at(), 4);
    }
}
