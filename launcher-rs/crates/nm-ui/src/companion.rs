//! Companion: the home screen card, its page and Settings rows, and the play-time tick (nm_core::companion).
//! Off to start; cosmetic only.

use crate::art::*;
use crate::launcher::Launcher;
use crate::model::{Item, Page, Theme};
use crate::pages::Ctx;
use nm_core::companion::{self as cp, Buddy, Event, State, Stopwatch};
use nm_draw::text::StringAlignment::{Center, Near};
use nm_draw::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

pub fn enabled() -> bool { nm_core::config::read("companion.txt", "off").trim() == "on" }

/// While a game runs, its play time is saved this often (and when it ends).
const SAVE_EVERY: f64 = 30.0;
/// A milestone shows on the card this long.
const NEWS_FOR: f64 = 12.0 * 3600.0;

#[derive(Default)]
pub struct Tracker {
    watch: Stopwatch,
    pub state: Option<State>,
    dirty: bool,
    saved_at: f64,
    /// The last milestone and when, on the steady clock.
    pub news: Option<(String, f64)>,
    /// A snapshot's sample, shown whether or not the companion is on.
    pub preview: bool,
}

/// What the snapshots show: a shiny Charmeleon with some play counted and three graduates, or an egg about to hatch.
pub fn sample_state(egg: bool) -> State {
    let buddy = if egg { Buddy { species: 4, shiny: false, grown: cp::HATCH - 240.0, steps: 0 } } else { Buddy { species: 5, shiny: true, grown: 4.0 * 3600.0, steps: 1 } };
    State {
        played: [("red".to_string(), 5.0 * 3600.0 + 840.0), ("crystal".to_string(), 2.0 * 3600.0 + 300.0)].into_iter().collect(),
        buddy: Some(buddy),
        graduates: vec![cp::Graduate { species: 26, shiny: false, date: "2026-12-20".into() }, cp::Graduate { species: 134, shiny: true, date: "2026-12-12".into() }, cp::Graduate { species: 128, shiny: false, date: "2026-12-03".into() }],
    }
}
pub fn sample(egg: bool) -> Tracker { Tracker { state: Some(sample_state(egg)), preview: true, ..Default::default() } }
pub fn shown(l: &Launcher) -> bool { l.jobs.companion.preview || enabled() }

fn steady() -> f64 {
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    T0.get_or_init(std::time::Instant::now).elapsed().as_secs_f64()
}
fn today() -> String { chrono::Local::now().format("%Y-%m-%d").to_string() }

/// Species names from mon-bridge, read once (off the UI thread in the live launcher); "No.025" until then.
pub fn name(id: u16) -> String {
    static NAMES: OnceLock<HashMap<i32, String>> = OnceLock::new();
    static ASKED: AtomicBool = AtomicBool::new(false);
    if NAMES.get().is_none() && !crate::sprites::is_live() { let _ = NAMES.set(nm_core::overlay::species_names()); }
    if let Some(n) = NAMES.get().and_then(|m| m.get(&(id as i32))) { return n.clone(); }
    if NAMES.get().is_none() && !ASKED.swap(true, Ordering::SeqCst) { std::thread::spawn(|| { let _ = NAMES.set(nm_core::overlay::species_names()); }); }
    format!("No.{:03}", id)
}

fn news_text(e: &Event) -> String {
    match e {
        Event::NewEgg => "A new egg arrived!".into(),
        Event::Hatched(s) => format!("Your egg hatched into {}!", name(*s)),
        Event::Evolved(a, b) => format!("{} evolved into {}!", name(*a), name(*b)),
        Event::Graduated(s) => format!("{} graduated. A new egg came!", name(*s)),
    }
}

/// The card's line under the name: what comes next, in play time.
pub fn status_text(b: &Buddy) -> String {
    let left = cp::duration_text(b.next_at() - b.grown);
    if b.is_egg() { format!("Hatches after {} more play", left) }
    else if b.next_at() < cp::GRADUATE { format!("Evolves after {} more play", left) }
    else { format!("Graduates after {} more play", left) }
}
pub fn sprite_key(b: &Buddy) -> String { format!("{}{}", if b.shiny { "shiny/" } else { "" }, b.species) }

/// The state on disk with a first egg in it, as turning the companion on leaves it.
fn first_egg() -> State {
    let mut s = State::load(&cp::file());
    if s.buddy.is_none() { s.grow(0.0, &today(), &mut cp::roll); let _ = s.save(&cp::file()); }
    s
}

impl Launcher {
    /// Every 250 ms: the running game's play time, once per moment, grows the companion while it's on.
    pub fn companion_tick(&mut self) {
        let now = steady();
        if self.jobs.companion.preview { return; }
        if !enabled() {
            if let (true, Some(s)) = (self.jobs.companion.dirty, self.jobs.companion.state.as_ref()) { let _ = s.save(&cp::file()); }
            self.jobs.companion = Tracker::default();
            return;
        }
        let playing = (self.job && self.job_is_game) || self.jobs.in_folder_wait;
        let game = if playing { self.ctx.as_ref().and_then(|c| c.current.map(|i| c.lib.games[i].id.clone())) } else { None };
        let t = &mut self.jobs.companion;
        let st = t.state.get_or_insert_with(|| State::load(&cp::file()));
        if let Some((g, secs)) = t.watch.tick(game.as_deref(), now) {
            let ev = st.add_play(&g, secs, &today(), &mut cp::roll);
            t.dirty = true;
            if let Some(e) = ev.last() { t.news = Some((news_text(e), now)); t.saved_at = f64::MIN; }
        }
        if t.dirty && (game.is_none() || now - t.saved_at >= SAVE_EVERY) {
            let _ = st.save(&cp::file());
            t.dirty = false;
            t.saved_at = now;
        }
    }
}

/// The Settings rows: the switch, and the companion's page while it's on. Rust only, so parity runs leave them out.
pub fn settings_rows(p: &mut Page, again: fn(&Ctx) -> Page) {
    if std::env::var("NATIVEMONS_TEST_CSHARP_ROWS").as_deref() == Ok("1") { return; }
    let on = enabled();
    p.items.push(Item::new(&format!("Companion: {}", if on { "On" } else { "Off" }), "", true).icon('\u{E8F1}').info(&format!("A Pokemon egg on the home screen that hatches and evolves as you play, counted by the launcher's own play clock. After its last form it graduates and a new egg comes. For fun only: it never touches your saves. Select to turn it {}.", if on { "off" } else { "on" })).run(move |l| {
        nm_core::config::write("companion.txt", if on { "off" } else { "on" });
        if !on { l.jobs.companion.state = Some(first_egg()); }
        l.rebuild_top(true, again);
    }));
    if on { p.items.push(Item::new("Companion", "", true).icon('\u{E8F1}').info("Your companion, the play time it counted for each game, and the Pokemon that graduated.").run(|l| l.push_with(companion_page))); }
}

pub fn companion_page(c: &Ctx) -> Page { companion_page_of(c, &State::load(&cp::file())) }
pub fn companion_page_of(c: &Ctx, s: &State) -> Page {
    let mut p = Page::new("Companion");
    if let Some(b) = &s.buddy {
        let title = if b.is_egg() { "Egg".to_string() } else { name(b.species) };
        let mut it = Item::new(&format!("Now: {}", title), "", true).icon('\u{E8F1}').info(&format!("{}. It grows with every minute you play a game started here.", status_text(b)));
        if !b.is_egg() { it.sprite = Some(sprite_key(b)); }
        it.records = vec![format!("Grown: {}", cp::duration_text(b.grown))];
        if b.shiny && !b.is_egg() { it.records.push("Shiny!".into()); }
        p.items.push(it);
    }
    let mut played: Vec<(&String, &f64)> = s.played.iter().collect();
    played.sort_by(|a, b| b.1.total_cmp(a.1));
    let mut total = Item::new(&format!("Play time: {}", cp::duration_text(s.total_played())), "", true).icon('\u{E81C}').info("Counted by the launcher while a game it started runs, one game at a time.");
    total.records = played.iter().map(|(id, secs)| format!("{}: {}", c.lib.games.iter().find(|g| &g.id == *id).map_or(id.as_str(), |g| g.title.as_str()), cp::duration_text(**secs))).collect();
    p.items.push(total);
    for gr in &s.graduates {
        let mut it = Item::new(&format!("No.{:03} {}: Graduated {}", gr.species, name(gr.species), gr.date), "", true).icon('\u{E9CE}').info(if gr.shiny { "A shiny one! Grew up with you and graduated." } else { "Grew up with you and graduated." });
        it.dex_no = gr.species as i32;
        it.dex_state = 1;
        it.dex_star = gr.shiny;
        it.sprite = Some(format!("{}{}", if gr.shiny { "shiny/" } else { "" }, gr.species));
        p.items.push(it);
    }
    p
}

/// An egg drawn in code: cream with green spots, standing on its base and tilted by `tilt` degrees.
pub(crate) fn egg(g: &mut Graphics, r: RectangleF, tilt: f32) {
    let (cx, h, rw) = (r.x + r.width / 2.0, r.height * 0.8, r.width * 0.3);
    let y0 = r.bottom() - h;
    let pt = PointF::new;
    let mut path = GraphicsPath::new();
    path.add_bezier(pt(cx, y0), pt(cx + rw * 0.56, y0), pt(cx + rw, y0 + h * 0.3), pt(cx + rw, y0 + h * 0.62));
    path.add_bezier(pt(cx + rw, y0 + h * 0.62), pt(cx + rw, y0 + h * 0.88), pt(cx + rw * 0.56, y0 + h), pt(cx, y0 + h));
    path.add_bezier(pt(cx, y0 + h), pt(cx - rw * 0.56, y0 + h), pt(cx - rw, y0 + h * 0.88), pt(cx - rw, y0 + h * 0.62));
    path.add_bezier(pt(cx - rw, y0 + h * 0.62), pt(cx - rw, y0 + h * 0.3), pt(cx - rw * 0.56, y0), pt(cx, y0));
    path.close_figure();
    let st = g.save();
    g.smoothing_mode = SmoothingMode::AntiAlias;
    g.translate_transform(cx, r.bottom());
    g.rotate_transform(tilt);
    g.translate_transform(-cx, -r.bottom());
    let body = RectangleF::new(cx - rw, y0, rw * 2.0, h);
    g.fill_path(&lin(body, Color::rgb(255, 252, 238), Color::rgb(226, 218, 190), 90.0), &path);
    let inner = g.save();
    g.set_clip_path(&path);
    let spot = solid(Color::rgb(108, 186, 96));
    for (x, y, s) in [(0.35f32, 0.32f32, 0.34f32), (-0.5, 0.55, 0.3), (0.55, 0.72, 0.26), (-0.1, 0.86, 0.22)] {
        let d = rw * 2.0 * s;
        g.fill_ellipse(&spot, RectangleF::new(cx + rw * x - d / 2.0, y0 + h * y - d / 2.0, d, d));
    }
    g.fill_ellipse(&solid(Color::from_argb(150, 255, 255, 255)), RectangleF::new(cx - rw * 0.62, y0 + h * 0.14, rw * 0.42, h * 0.2));
    g.restore(inner);
    g.draw_path(&Pen::new(Color::rgb(88, 80, 66), (rw * 0.07).max(1.5)), &path);
    g.restore(st);
}

/// How far up (0 to 1) and how tilted the picture is now: a slow, soft hop every so often, a wobble for an egg
/// (more often once it's close to hatching).
fn idle_move(t: f32, egg: bool, close: bool) -> (f32, f32) {
    let period = if egg && close { 7.0 } else { 14.0 };
    let k = (t + 3.0) % period / if egg { 2.4 } else { 1.6 };
    if k >= 1.0 { return (0.0, 0.0); }
    if egg { (0.0, (k * std::f32::consts::TAU * 1.5).sin() * 6.0 * (1.0 - k)) } else { (soft(k), 0.0) }
}

/// The card on the home screen: the companion's picture, its name and what comes next, with a bar toward it.
pub fn draw_card(l: &mut Launcher, g: &mut Graphics, r: RectangleF, t: f32, th: &Theme) {
    let state = l.jobs.companion.state.get_or_insert_with(|| State::load(&cp::file()));
    let Some(b) = state.buddy.clone() else { return };
    let news = l.jobs.companion.news.clone().filter(|n| steady() - n.1 < NEWS_FOR).map(|n| n.0);
    let rad = r.height * 0.24;
    g.fill_path(&solid(Color::from_argb(70, 0, 0, 0)), &round(RectangleF::new(r.x, r.y + r.height * 0.04, r.width, r.height), rad));
    g.fill_path(&solid(Color::from_argb(178, 18, 18, 26)), &round(r, rad));
    let pad = r.height * 0.12;
    let pic = r.height - pad * 1.2;
    let pr = RectangleF::new(r.x + pad, r.y + pad * 0.5, pic, pic);
    let progress = ((b.grown - b.last_at()) / (b.next_at() - b.last_at()).max(1.0)).clamp(0.0, 1.0) as f32;
    let (lift, tilt) = idle_move(t, b.is_egg(), progress > 0.85);
    g.fill_ellipse(&solid(Color::from_argb(90, 0, 0, 0)), RectangleF::new(pr.x + pic * (0.24 + lift * 0.06), pr.bottom() - pic * 0.1, pic * (0.52 - lift * 0.12), pic * 0.1));
    let up = RectangleF::new(pr.x, pr.y - lift * pic * 0.1, pic, pic);
    if b.is_egg() { egg(g, RectangleF::new(up.x, up.y, up.width, up.height * 0.96), tilt); }
    else {
        let key = sprite_key(&b);
        match crate::sprites::get(&key) {
            Some(sp) => {
                draw_sprite(g, &sp, up);
                if b.shiny { sparkle(g, PointF::new(up.right() - pic * 0.16, up.y + pic * 0.2), pic * 0.07); sparkle(g, PointF::new(up.x + pic * 0.2, up.y + pic * 0.34), pic * 0.045); }
            }
            None if crate::sprites::loading(Some(&key)) => { spinning_ball(g, up.x + pic / 2.0, up.y + pic / 2.0, pic * 0.4, t, true); l.spinning = true; }
            None => egg(g, up, 0.0),
        }
    }
    let x = pr.right() + pad;
    let tw = r.right() - pad * 1.4 - x;
    let (ib, small) = (l.fonts.item_bold.clone(), l.fonts.small.clone());
    let (ih, sh) = (ib.height() as f32 * 1.25, small.height() as f32 * 1.3);
    let bar_h = (r.height * 0.07).max(4.0);
    let block = ih + sh + bar_h + pad * 0.8;
    let mut y = r.y + (r.height - block) / 2.0;
    let title = if b.is_egg() { "Egg".to_string() } else { name(b.species) };
    let tf = l.fit_font(g, &title, SizeF::new(tw, ih), &ib, 0.6, false);
    crate::launcher::write(&mut l.hooks, g, &title, &tf, Color::WHITE, RectangleF::new(x, y, tw, ih), Near, Center, false);
    if b.shiny && !b.is_egg() { crate::launcher::write(&mut l.hooks, g, "\u{2605}", &ib, Color::rgb(255, 214, 64), RectangleF::new(x + g.measure_string(&title, &tf).width + ih * 0.15, y, ih, ih), Near, Center, false); }
    y += ih;
    let line = news.unwrap_or_else(|| status_text(&b));
    let lf = l.fit_font(g, &line, SizeF::new(tw, sh), &small, 0.7, false);
    crate::launcher::write(&mut l.hooks, g, &line, &lf, Color::from_argb(225, 255, 255, 255), RectangleF::new(x, y, tw, sh), Near, Center, false);
    y += sh + pad * 0.5;
    let bar = RectangleF::new(x, y, tw, bar_h);
    g.fill_path(&solid(Color::from_argb(60, 255, 255, 255)), &round(bar, bar_h / 2.0));
    if progress > 0.0 { g.fill_path(&solid(crate::launcher::accent(th)), &round(RectangleF::new(x, y, (tw * progress).max(bar_h), bar_h), bar_h / 2.0)); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_lines_follow_the_stage() {
        let egg = Buddy { species: 4, shiny: false, grown: cp::HATCH - 600.0, steps: 0 };
        assert_eq!(status_text(&egg), "Hatches after 10 min more play");
        let young = Buddy { species: 4, shiny: true, grown: cp::HATCH, steps: 0 };
        assert_eq!(status_text(&young), "Evolves after 2h 30m more play");
        assert_eq!(sprite_key(&young), "shiny/4");
        let last = Buddy { species: 6, shiny: false, grown: cp::EVOLVE[1], steps: 2 };
        assert_eq!(status_text(&last), "Graduates after 4h 00m more play");
        let single = Buddy { species: 128, shiny: false, grown: cp::HATCH, steps: 0 };
        assert!(status_text(&single).starts_with("Graduates"));
    }

    #[test]
    fn the_idle_move_rests_most_of_the_time() {
        let resting = (0..140).filter(|i| idle_move(*i as f32 * 0.1, false, false) == (0.0, 0.0)).count();
        assert!(resting > 100);
        assert!((0..60).any(|i| idle_move(i as f32 * 0.1, true, true).1 != 0.0));
    }
}
