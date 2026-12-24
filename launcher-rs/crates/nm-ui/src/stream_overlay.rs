//! Streamer overlay: drawing a layout, keeping state\overlay current while a game runs, and the layout
//! pages (Settings, "Streamer overlay"). Files only, for OBS; off to start.

use crate::art::*;
use crate::hooks::UiFont;
use crate::launcher::Launcher;
use crate::model::{Item, Page};
use crate::pages::Ctx;
use nm_core::overlay::{self as ov, Data, Layout, Layouts};
use nm_draw::text::{Font, StringAlignment::{self, Center, Near}, StringFormat};
use nm_draw::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime};

pub fn enabled() -> bool { nm_core::config::read("streamer-overlay.txt", "off").trim() == "on" }

fn color(hex: &str, fallback: Color) -> Color { ov::parse_hex(hex).map_or(fallback, |(r, g, b)| Color::rgb(r as i32, g as i32, b as i32)) }
fn sf(h: StringAlignment, v: StringAlignment, wrap: bool) -> StringFormat { StringFormat { alignment: h, line_alignment: v, no_wrap: !wrap, line_limit: wrap, ellipsis: true } }
fn text(g: &mut Graphics, s: &str, f: &Font, c: Color, r: RectangleF, h: StringAlignment, v: StringAlignment) { g.draw_string(s, f, c, r, &sf(h, v, false)); }
fn rect_of(pn: &ov::Panel, w: f32, h: f32) -> RectangleF { RectangleF::new(pn.x as f32 * w / 100.0, pn.y as f32 * h / 100.0, pn.w as f32 * w / 100.0, pn.h as f32 * h / 100.0) }

/// The layout drawn at `out` pixels (its canvas scaled), transparent where nothing is. `mark`: a panel outlined (the
/// editor's choice), shown even while hidden. The bool: a sprite is still on its way.
pub fn render(l: &Layout, d: &Data, game_accent: Color, out: (i32, i32), mark: Option<&str>) -> (Bitmap, bool) {
    let mut g = Graphics::new(Bitmap::new(out.0, out.1));
    g.smoothing_mode = SmoothingMode::AntiAlias;
    let (w, h) = (out.0 as f32, out.1 as f32);
    let s = w / l.width.max(1) as f32;
    let u = s * l.font as f32 / 100.0;
    let panel = Color::with_alpha((l.opacity * 255 / 100).clamp(0, 255), color(&l.panel, Color::rgb(28, 28, 30)));
    let ink = color(&l.text, Color::WHITE);
    let accent = if l.accent.is_empty() { game_accent } else { color(&l.accent, game_accent) };
    let mut waiting = false;
    for pn in &l.panels {
        let r = rect_of(pn, w, h);
        if pn.show {
            let rad = (r.width.min(r.height) * 0.2).min(28.0 * s);
            g.fill_path(&solid(panel), &round(r, rad));
            let pad = (16.0 * u).min(r.height * 0.18);
            let inner = RectangleF::new(r.x + pad * 1.3, r.y + pad, r.width - pad * 2.6, r.height - pad * 2.0);
            waiting |= draw_panel(&mut g, &pn.kind, d, inner, u, ink, accent);
        }
        if mark == Some(pn.kind.as_str()) {
            let mut pen = Pen::new(accent, (4.0 * s).max(2.0));
            if !pn.show { pen.dash_style = DashStyle::Dot; }
            g.draw_path(&pen, &round(r, (r.width.min(r.height) * 0.2).min(28.0 * s)));
        }
    }
    (g.bmp, waiting)
}

fn label(g: &mut Graphics, s: &str, r: RectangleF, u: f32, accent: Color) -> RectangleF {
    let f = UiFont::get("Segoe UI Semibold", 17.0 * u);
    let lh = (f.height() as f32 * 1.25).min(r.height * 0.4);
    text(g, s, &f, accent, RectangleF::new(r.x, r.y, r.width, lh), Near, Near);
    RectangleF::new(r.x, r.y + lh, r.width, r.height - lh)
}
/// One line of a size that fits the box's height.
fn fit(g: &mut Graphics, s: &str, size: f32, r: RectangleF, c: Color, bold: bool, h: StringAlignment) {
    let f = UiFont::get(if bold { "Segoe UI Semibold" } else { "Segoe UI" }, size.min(r.height * 0.78).max(1.0));
    text(g, s, &f, c, r, h, Center);
}
fn sprite(g: &mut Graphics, id: i32, r: RectangleF) -> bool {
    if id <= 0 { return false; }
    let key = id.to_string();
    if let Some(b) = crate::sprites::get(&key) { draw_sprite(g, &b, r); return false; }
    crate::sprites::loading(Some(&key))
}

fn draw_panel(g: &mut Graphics, kind: &str, d: &Data, r: RectangleF, u: f32, ink: Color, accent: Color) -> bool {
    let faint = Color::with_alpha(170, ink);
    let none = "-";
    match kind {
        "game" => {
            let b = label(g, "NOW PLAYING", r, u, accent);
            fit(g, if d.game.is_empty() { "Not playing" } else { d.game.as_str() }, 34.0 * u, b, ink, true, Near);
        }
        "trainer" => {
            let b = label(g, "TRAINER", r, u, accent);
            fit(g, if d.trainer.is_empty() { none } else { d.trainer.as_str() }, 34.0 * u, b, ink, true, Near);
        }
        "time" => {
            let b = label(g, "PLAY TIME", r, u, accent);
            let (top, low) = (RectangleF::new(b.x, b.y, b.width, b.height * 0.6), RectangleF::new(b.x, b.y + b.height * 0.6, b.width, b.height * 0.4));
            fit(g, &if d.read { d.played() } else { none.to_string() }, 32.0 * u, top, ink, true, Near);
            fit(g, &format!("This session {}", d.session_text()), 19.0 * u, low, faint, false, Near);
        }
        "badges" => {
            let b = label(g, "BADGES", r, u, accent);
            let n = d.badges.max(0);
            let slots = if n > 8 { 16 } else { 8 };
            let rows = if slots > 8 { 2 } else { 1 };
            let dia = (b.width / (slots / rows) as f32 * 0.72).min(b.height / rows as f32 * 0.72).min(26.0 * u);
            let step = b.width / (slots / rows) as f32;
            for i in 0..slots {
                let (row, col) = (i / (slots / rows), i % (slots / rows));
                let cx = b.x + step * (col as f32 + 0.5);
                let cy = b.y + b.height / rows as f32 * (row as f32 + 0.5);
                let c = RectangleF::new(cx - dia / 2.0, cy - dia / 2.0, dia, dia);
                if i < n { g.fill_ellipse(&solid(accent), c); g.draw_ellipse(&Pen::new(Color::with_alpha(200, Color::WHITE), dia * 0.1), c); }
                else { g.draw_ellipse(&Pen::new(Color::with_alpha(110, ink), dia * 0.1), c); }
            }
            if d.badges < 0 { fit(g, none, 30.0 * u, b, ink, true, Center); }
        }
        "dex" => {
            let b = label(g, "POKEDEX", r, u, accent);
            let (top, low) = (RectangleF::new(b.x, b.y, b.width, b.height * 0.6), RectangleF::new(b.x, b.y + b.height * 0.6, b.width, b.height * 0.4));
            fit(g, &if d.caught >= 0 { format!("{} caught", d.caught) } else { none.to_string() }, 32.0 * u, top, ink, true, Near);
            if d.seen >= 0 { fit(g, &format!("{} seen", d.seen), 19.0 * u, low, faint, false, Near); }
        }
        "events" => {
            let b = label(g, "RECENT", r, u, accent);
            let f = UiFont::get("Segoe UI", 21.0 * u);
            let lh = f.height() as f32 * 1.3;
            let lines: Vec<&str> = if d.events.is_empty() { vec!["Catches, badges and level ups show here."] } else { d.events.iter().map(|s| s.as_str()).collect() };
            for (i, e) in lines.iter().enumerate() {
                let y = b.y + i as f32 * lh;
                if y + lh > b.bottom() + 1.0 { break; }
                text(g, e, &f, if i == 0 && !d.events.is_empty() { ink } else { faint }, RectangleF::new(b.x, y, b.width, lh), Near, Center);
            }
        }
        "party" => { let b = label(g, "PARTY", r, u, accent); return draw_party(g, d, b, u, ink); }
        _ => {}
    }
    false
}

/// Six places: a row when wide, a column when tall, else three by two.
fn draw_party(g: &mut Graphics, d: &Data, b: RectangleF, u: f32, ink: Color) -> bool {
    let aspect = b.width / b.height.max(1.0);
    let (cols, rows) = if aspect > 3.0 { (6, 1) } else if aspect < 0.7 { (1, 6) } else { (3, 2) };
    let (cw, ch) = (b.width / cols as f32, b.height / rows as f32);
    let mut waiting = false;
    for i in 0..6 {
        let c = RectangleF::new(b.x + (i % cols) as f32 * cw, b.y + (i / cols) as f32 * ch, cw, ch);
        let Some(m) = d.party.get(i) else {
            let dia = cw.min(ch) * 0.3;
            let (cx, cy) = if cols == 1 { (c.x + ch * 0.5, c.y + ch / 2.0) } else { (c.x + cw / 2.0, c.y + ch * 0.42) };
            g.draw_ellipse(&Pen::new(Color::with_alpha(90, ink), (dia * 0.08).max(1.0)), RectangleF::new(cx - dia / 2.0, cy - dia / 2.0, dia, dia));
            continue;
        };
        let lv = if m.level > 0 { format!("Lv. {}", m.level) } else { String::new() };
        if cols == 1 {
            // Sprite on the left, name and level beside it.
            let s = ch.min(cw * 0.4);
            waiting |= sprite(g, m.id, RectangleF::new(c.x, c.y + (ch - s) / 2.0, s, s));
            let tx = c.x + s * 1.08;
            fit(g, &m.name, 22.0 * u, RectangleF::new(tx, c.y, c.right() - tx, ch * 0.55), ink, true, Near);
            fit(g, &lv, 18.0 * u, RectangleF::new(tx, c.y + ch * 0.5, c.right() - tx, ch * 0.45), Color::with_alpha(170, ink), false, Near);
        } else {
            let lh = (18.0 * u).min(ch * 0.22);
            let s = (ch - lh * 1.1).min(cw * 0.95).max(1.0);
            waiting |= sprite(g, m.id, RectangleF::new(c.x + (cw - s) / 2.0, c.y, s, s));
            fit(g, &lv, lh * 1.05, RectangleF::new(c.x, c.y + s, cw, lh * 1.2), ink, true, Center);
        }
    }
    waiting
}

// ---------- keeping the files current while a game runs ----------
struct Names { ids: HashMap<String, i32>, names: HashMap<i32, String> }
static NAMES: OnceLock<Names> = OnceLock::new();
fn names() -> &'static Names {
    NAMES.get_or_init(|| {
        let names = ov::species_names();
        Names { ids: names.iter().map(|(i, n)| (ov::name_key(n), *i)).collect(), names }
    })
}
/// What the editor's preview shows: the game running now, else the last one written, else a sample.
static LIVE: Mutex<Option<Data>> = Mutex::new(None);
pub fn preview_data() -> Data { LIVE.lock().unwrap().clone().or_else(ov::last_written).unwrap_or_else(Data::sample) }

enum Msg { Save(Option<PathBuf>), Read(Option<(nm_core::save_info::SaveInfo, Option<nm_core::saves::DexGame>)>) }

/// The overlay of one game session.
pub struct Run {
    game_id: String,
    accent: Color,
    started: Instant,
    pub data: Data,
    save: Option<PathBuf>,
    seen: Option<(SystemTime, u64)>,
    rx: Option<Receiver<Msg>>,
    checked: Option<Instant>,
    written: String,
    arrived: u32,
    waiting: bool,
}
#[derive(Default)]
pub struct Writer { pub run: Option<Run> }

/// The bytes on disk changed and have been still for two seconds (written in full).
pub fn settled(now: SystemTime, modified: SystemTime) -> bool { now.duration_since(modified).is_ok_and(|d| d.as_secs_f32() >= 2.0) }

impl Launcher {
    /// Every 250 ms (never in a replay): while the overlay is on and a game runs, its save read again after each
    /// in-game save, and the files rewritten whenever what they show changed.
    pub fn overlay_tick(&mut self) {
        let playing = self.job && self.job_is_game && enabled();
        let cur = if playing { self.ctx.as_ref().and_then(|c| c.current.map(|i| c.lib.games[i].clone())) } else { None };
        let same = matches!((&self.jobs.overlay.run, &cur), (Some(r), Some(g)) if r.game_id == g.id);
        if !same {
            if let Some(mut r) = self.jobs.overlay.run.take() { r.data.playing = false; write_run(&mut r); }
            *LIVE.lock().unwrap() = None;
            let Some(g) = cur else { return };
            let (tx, rx) = std::sync::mpsc::channel();
            let gg = g.clone();
            std::thread::spawn(move || { let _ = names(); let _ = tx.send(Msg::Save(ov::save_file(&gg))); });
            let data = Data { game: g.title.clone(), game_id: g.id.clone(), playing: true, ..Data::default() };
            self.jobs.overlay.run = Some(Run { game_id: g.id.clone(), accent: crate::launcher::accent(&crate::pages::theme_of(&g)), started: Instant::now(), data, save: None, seen: None, rx: Some(rx), checked: None, written: String::new(), arrived: 0, waiting: false });
        }
        let Some(r) = self.jobs.overlay.run.as_mut() else { return };
        if let Some(rx) = r.rx.as_ref() {
            match rx.try_recv() {
                Ok(Msg::Save(f)) => { r.save = f; r.rx = None; }
                Ok(Msg::Read(Some((info, dex)))) => {
                    let n = names();
                    r.data.apply(&info, dex.as_ref(), &|s| n.ids.get(&ov::name_key(s)).copied().unwrap_or(0), &|i| n.names.get(&i).cloned().unwrap_or_else(|| format!("#{}", i)));
                    r.rx = None;
                }
                Ok(Msg::Read(None)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => r.rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if r.rx.is_none() && r.checked.is_none_or(|c| c.elapsed().as_secs_f32() >= 2.0) {
            r.checked = Some(Instant::now());
            if let Some(f) = r.save.clone() {
                let now = std::fs::metadata(&f).ok().and_then(|m| Some((m.modified().ok()?, m.len())));
                if let Some(now) = now.filter(|n| Some(*n) != r.seen && settled(SystemTime::now(), n.0)) {
                    r.seen = Some(now);
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || { let _ = names(); let _ = tx.send(Msg::Read(ov::read_save(&f, &ov::work_folder()))); });
                    r.rx = Some(rx);
                }
            }
        }
        r.data.session = (r.started.elapsed().as_secs() / 60) as i64;
        *LIVE.lock().unwrap() = Some(r.data.clone());
        write_run(r);
    }
}

/// The files, when anything they show changed (or a sprite that was on its way came).
fn write_run(r: &mut Run) {
    let layout = Layouts::load().cur().clone();
    let arrived = crate::sprites::ARRIVED.load(std::sync::atomic::Ordering::SeqCst);
    let key = format!("{}{}", ov::to_json(&r.data, &layout.name), layout.to_json());
    if key == r.written && !(r.waiting && arrived != r.arrived) { return; }
    r.arrived = arrived;
    let dir = ov::folder();
    let _ = ov::write_files(&dir, &r.data, &layout, &|id| crate::sprites::cached(&id.to_string()));
    let (bmp, waiting) = render(&layout, &r.data, r.accent, (layout.width, layout.height), None);
    r.waiting = waiting;
    let tmp = dir.join("overlay.png.part");
    if bmp.save_png(&tmp).is_ok() && std::fs::rename(&tmp, dir.join("overlay.png")).is_err() {
        let _ = std::fs::copy(&tmp, dir.join("overlay.png"));
        let _ = std::fs::remove_file(&tmp);
    }
    r.written = key;
}

// ---------- the pages ----------
fn preview_of(l: &Layout, mark: Option<&str>) -> Arc<Bitmap> {
    let d = preview_data();
    let accent = crate::pages::launch_theme().map_or(Color::rgb(214, 48, 43), |t| crate::launcher::accent(&t));
    let w = 960;
    Arc::new(render(l, &d, accent, (w, w * l.height / l.width.max(1)), mark).0)
}
/// Loads the layouts, changes them, saves, and rebuilds the page.
fn edit(l: &mut Launcher, f: impl FnOnce(&mut Layouts), again: impl FnOnce(&Ctx) -> Page) {
    let mut ls = Layouts::load();
    f(&mut ls);
    let _ = ls.save();
    l.rebuild_top(true, again);
}
fn cycle<T: PartialEq>(list: &[(&str, T)], now: &T) -> usize { list.iter().position(|x| &x.1 == now).map_or(0, |i| (i + 1) % list.len()) }
fn name_in<'a, T: PartialEq>(list: &[(&'a str, T)], now: &T) -> &'a str { list.iter().find(|x| &x.1 == now).map_or("Your own", |x| x.0) }

/// The Settings rows: the switch, and the layouts page while it's on. Rust only, so parity runs leave them out.
pub fn settings_rows(p: &mut Page, again: fn(&Ctx) -> Page) {
    if std::env::var("NATIVEMONS_TEST_CSHARP_ROWS").as_deref() == Ok("1") { return; }
    let on = enabled();
    p.items.push(Item::new(&format!("Streamer overlay: {}", if on { "On" } else { "Off" }), "", true).icon('\u{E7F4}').info(&format!("While you play, writes your game, party, badges, Pokedex and play time to files that OBS can show, laid out the way you like. Files only: nothing is sent anywhere. Select to turn it {}.", if on { "off" } else { "on" })).run(move |l| {
        nm_core::config::write("streamer-overlay.txt", if on { "off" } else { "on" });
        l.rebuild_top(true, again);
    }));
    if on { p.items.push(Item::new("Streamer overlay layout", "", true).icon('\u{E790}').info("Which parts show, where, how big and in which colors, with a preview. Keep several layouts and switch between them.").run(|l| l.push_with(overlay_page))); }
}

pub fn overlay_page(_c: &Ctx) -> Page {
    let ls = Layouts::load();
    let l = ls.cur().clone();
    let mut p = Page::new("Streamer overlay");
    p.wall.overlay = Some(preview_of(&l, None));
    let n = ls.all.len();
    p.items.push(Item::new(&format!("Layout: {}", l.name), "", true).icon('\u{E8A9}').info(&format!("{} saved layout{}. Select to use the next one; the overlay switches at once.", n, if n == 1 { "" } else { "s" }))
        .run(|l| edit(l, |ls| ls.current = (ls.current + 1) % ls.all.len(), overlay_page)));
    let shown = l.panels.iter().filter(|x| x.show).count();
    p.items.push(Item::new(&format!("Panels: {} of {}", shown, l.panels.len()), "", true).icon('\u{E8A1}').info("Show or hide each part, and set where it goes, its size and what's drawn on top.").run(|l| l.push_with(panels_page)));
    p.items.push(Item::new(&format!("Colors: {}", name_in(&ov::PANEL_COLORS, &l.panel.as_str())), "", true).icon('\u{E790}').info("Panel, text and accent colors, how see-through the panels are, and the text size.").run(|l| l.push_with(style_page)));
    let (cw, ch) = (l.width, l.height);
    p.items.push(Item::new(&format!("Size: {} x {}", cw, ch), "", true).icon('\u{E740}').info("The overlay picture's size. Match your OBS canvas. Select for the next size.")
        .run(move |l| edit(l, |ls| { let c = ls.cur_mut(); let i = ov::CANVASES.iter().position(|x| *x == (cw, ch)).map_or(0, |i| (i + 1) % ov::CANVASES.len()); (c.width, c.height) = ov::CANVASES[i]; }, overlay_page)));
    p.items.push(Item::new("New layout", "", true).icon('\u{E710}').info("A copy of this layout to change, kept beside it.").run(|l| edit(l, Layouts::add_copy, overlay_page)));
    let cur_name = l.name.clone();
    p.items.push(Item::new("Rename layout", "", true).icon('\u{E8AC}').info(&format!("Give \"{}\" another name.", l.name)).run(move |l| {
        l.ask_text("Rename layout", "Name for this layout:", &cur_name, Box::new(|l, v| {
            let Some(v) = v else { return };
            let mut ls = Layouts::load();
            if ls.rename(&v) { let _ = ls.save(); l.rebuild_top(true, overlay_page); } else { l.show_text("Can't use that name", "Another layout has that name, or it's empty."); }
        }));
    }));
    p.items.push(Item::new("Delete layout", if n > 1 { "" } else { "Your only layout stays." }, n > 1).icon('\u{E74D}').info(&format!("Removes \"{}\". The others stay.", l.name)).run(|l| edit(l, |ls| { ls.delete_current(); }, overlay_page)));
    let dir = ov::folder();
    p.items.push(Item::new("Open the overlay folder", "", true).icon('\u{E8B7}').info(&format!("{}\n\noverlay.png is the whole layout, see-through where nothing is drawn. overlay.html shows it and picks up each change. There's a text file for each value, and party-1.png to party-6.png.", dir.display())).run(move |l| {
        let _ = std::fs::create_dir_all(&dir);
        l.effects.push(crate::input::Effect::OpenFolder(dir.to_string_lossy().into_owned()));
    }));
    p.items.push(Item::new("How to show it in OBS", "", true).icon('\u{E946}').info("Steps for adding the overlay to OBS.").run(|l| l.show_text("Show it in OBS", OBS_STEPS)));
    p
}
pub const OBS_STEPS: &str = "1. Turn on Streamer overlay in Settings, then play a game. The files appear in the overlay folder (Open the overlay folder).\n\n2. In OBS, add a Browser source, check Local file, and choose overlay.html. Set its width and height to the size on the Streamer overlay page.\n\nOr add an Image source and choose overlay.png.\n\n3. To build your own design instead, use Text sources that read game.txt, party.txt, badges.txt and the others, and Image sources for party-1.png to party-6.png.\n\nThe party, badges and Pokedex change after each save in the game. Play time counts this session as you play. Nothing is sent anywhere: the overlay is only files on this PC.";

pub fn panels_page(_c: &Ctx) -> Page {
    let l = Layouts::load().cur().clone();
    let mut p = Page::new("Panels");
    p.wall.overlay = Some(preview_of(&l, None));
    for (i, pn) in l.panels.iter().enumerate() {
        let kind = pn.kind.clone();
        let mut it = Item::new(&format!("{}: {}", ov::kind_name(&pn.kind), if pn.show { "Shown" } else { "Hidden" }), "", true).icon('\u{E8A1}')
            .info(&format!("Drawn {} of {}, {}. Select to place it, size it or hide it.", i + 1, l.panels.len(), if i + 1 == l.panels.len() { "on top" } else { "under the ones after it" }))
            .run(move |l| { let k = kind.clone(); l.push_with(move |c| panel_page(c, &k)); });
        if !pn.show { it.tint = Color::rgb(150, 150, 158); }
        p.items.push(it);
    }
    p
}

fn slider(name: &str, v: i32, kind: &str, what: char) -> Item {
    let k = kind.to_string();
    let k2 = kind.to_string();
    let mut it = Item::new(name, "", true).icon('\u{E740}')
        .info("Left and right change it by 5. Select to add 5.")
        .run(move |l| { let (k, ka) = (k.clone(), k.clone()); edit(l, move |ls| if let Some(pn) = ls.cur_mut().panel_mut(&k) { let before = pn.clone(); ov::nudge(pn, what, 5); if *pn == before { ov::nudge(pn, what, -100); } }, move |c| panel_page(c, &ka)); })
        .slide(move |l, step| { let (k, ka) = (k2.clone(), k2.clone()); edit(l, move |ls| if let Some(pn) = ls.cur_mut().panel_mut(&k) { ov::nudge(pn, what, step) }, move |c| panel_page(c, &ka)); });
    it.is_slider = true;
    it.slider = v;
    it
}

pub fn panel_page(_c: &Ctx, kind: &str) -> Page {
    let l = Layouts::load().cur().clone();
    let Some(pn) = l.panel(kind).cloned() else { return Page::new("Panels") };
    let mut p = Page::new(ov::kind_name(kind));
    p.wall.overlay = Some(preview_of(&l, Some(kind)));
    let k = kind.to_string();
    let again = move |k: String| move |c: &Ctx| panel_page(c, &k);
    let k1 = k.clone();
    p.items.push(Item::new(&format!("Show: {}", if pn.show { "On" } else { "Off" }), "", true).icon('\u{E7B3}').info("Whether this part is on the overlay.")
        .run(move |l| edit(l, |ls| if let Some(x) = ls.cur_mut().panel_mut(&k1) { x.show = !x.show; }, again(k1.clone()))));
    p.items.push(slider("Left", pn.x, kind, 'x'));
    p.items.push(slider("Top", pn.y, kind, 'y'));
    p.items.push(slider("Width", pn.w, kind, 'w'));
    p.items.push(slider("Height", pn.h, kind, 'h'));
    let k2 = k.clone();
    let corner = ov::corner_of(&pn);
    p.items.push(Item::new(&format!("Corner: {}", corner.map_or("None", |c| ov::CORNERS[c])), "", true).icon('\u{E7C4}').info("Select to move it into the next corner of the screen.")
        .run(move |l| edit(l, |ls| if let Some(x) = ls.cur_mut().panel_mut(&k2) { ov::to_corner(x, corner.map_or(0, |c| (c + 1) % 4)); }, again(k2.clone()))));
    let at = l.panels.iter().position(|x| x.kind == kind).unwrap_or(0);
    let (k3, k4) = (k.clone(), k.clone());
    p.items.push(Item::new(&format!("Order: {} of {}", at + 1, l.panels.len()), "", true).icon('\u{E8CB}').info("Later ones are drawn on top. Left and right move it; select to move it one later.")
        .run(move |l| edit(l, |ls| { if !ov::reorder(ls.cur_mut(), &k3, 1) { let n = ls.cur().panels.len() as i32; ov::reorder(ls.cur_mut(), &k3, -n + 1); } }, again(k3.clone())))
        .slide(move |l, step| edit(l, |ls| { ov::reorder(ls.cur_mut(), &k4, step.signum()); }, again(k4.clone()))));
    p
}

pub fn style_page(_c: &Ctx) -> Page {
    let l = Layouts::load().cur().clone();
    let mut p = Page::new("Colors");
    p.wall.overlay = Some(preview_of(&l, None));
    let (panel, txt, acc, font) = (l.panel.clone(), l.text.clone(), l.accent.clone(), l.font);
    p.items.push(Item::new(&format!("Panels: {}", name_in(&ov::PANEL_COLORS, &panel.as_str())), "", true).icon('\u{E790}').info("The panels' color. Select for the next one.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::PANEL_COLORS, &panel.as_str()); ls.cur_mut().panel = ov::PANEL_COLORS[i].1.into(); }, style_page)));
    let mut op = Item::new("Opacity", "", true).icon('\u{E740}').info("How solid the panels are. Off leaves only the text and pictures. Left and right change it by 5.")
        .run(|l| edit(l, |ls| { let c = ls.cur_mut(); c.opacity = if c.opacity >= 100 { 0 } else { (c.opacity + 5).min(100) }; }, style_page))
        .slide(|l, step| edit(l, |ls| { let c = ls.cur_mut(); c.opacity = (c.opacity + step).clamp(0, 100); }, style_page));
    op.is_slider = true;
    op.slider = l.opacity;
    p.items.push(op);
    p.items.push(Item::new(&format!("Text: {}", name_in(&ov::TEXT_COLORS, &txt.as_str())), "", true).icon('\u{E8D2}').info("The text color. Select for the next one.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::TEXT_COLORS, &txt.as_str()); ls.cur_mut().text = ov::TEXT_COLORS[i].1.into(); }, style_page)));
    p.items.push(Item::new(&format!("Accent: {}", name_in(&ov::ACCENT_COLORS, &acc.as_str())), "", true).icon('\u{E790}').info("The labels and badges. The game's color follows whichever game you play. Select for the next one.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::ACCENT_COLORS, &acc.as_str()); ls.cur_mut().accent = ov::ACCENT_COLORS[i].1.into(); }, style_page)));
    p.items.push(Item::new(&format!("Text size: {}", name_in(&ov::TEXT_SIZES, &font)), "", true).icon('\u{E8D2}').info("Select for the next size.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::TEXT_SIZES, &font); ls.cur_mut().font = ov::TEXT_SIZES[i].1; }, style_page)));
    for (name, which) in [("Your own panel color", 0), ("Your own text color", 1), ("Your own accent color", 2)] {
        let now = match which { 0 => l.panel.clone(), 1 => l.text.clone(), _ => l.accent.clone() };
        p.items.push(Item::new(name, "", true).icon('\u{E771}').info(&format!("Type a color as #RRGGBB, for example #FF8800.{}", if now.is_empty() { String::new() } else { format!(" Now {}.", now) })).run(move |l| {
            l.ask_text(name, "Color (#RRGGBB):", &now, Box::new(move |l, v| {
                let Some(v) = v else { return };
                let Some((r, g, b)) = ov::parse_hex(&v) else { l.show_text("Not a color", "Type six hex digits, for example #FF8800."); return };
                edit(l, |ls| { let c = ls.cur_mut(); let hex = ov::hex_of(r, g, b); match which { 0 => c.panel = hex, 1 => c.text = hex, _ => c.accent = hex } }, style_page);
            }));
        }));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settled_waits_two_seconds() {
        let now = SystemTime::now();
        assert!(!settled(now, now));
        assert!(settled(now, now - std::time::Duration::from_secs(3)));
        assert!(!settled(now, now + std::time::Duration::from_secs(5)), "a clock ahead of us never counts");
    }
    #[test]
    fn empty_png_loads() {
        let f = std::env::temp_dir().join(format!("nm-overlay-empty-{}.png", std::process::id()));
        std::fs::write(&f, ov::EMPTY_PNG).unwrap();
        let b = Bitmap::load_png(&f).unwrap();
        std::fs::remove_file(&f).unwrap();
        assert_eq!((b.width, b.height, b.data[0] >> 24), (1, 1, 0));
    }
    /// End to end on a save copy (NATIVEMONS_TEST_OVERLAY_SAVE, with mon-bridge set in NATIVEMONS_STATE's nativemons.cfg):
    /// read as the overlay reads it, then the files and overlay.png into NATIVEMONS_TEST_OVERLAY_OUT.
    #[test]
    fn reads_a_save_into_files() {
        let (Ok(save), Ok(out)) = (std::env::var("NATIVEMONS_TEST_OVERLAY_SAVE"), std::env::var("NATIVEMONS_TEST_OVERLAY_OUT")) else { eprintln!("skipped: no save given"); return };
        nm_core::config::load();
        let out = PathBuf::from(out);
        let (info, dex) = ov::read_save(std::path::Path::new(&save), &out.join("work")).expect("the save reads");
        assert!(!out.join("work").read_dir().unwrap().any(|_| true), "the copy is deleted");
        let n = names();
        let mut d = Data { game: "Pokemon Emerald".into(), game_id: "emerald".into(), playing: true, ..Data::default() };
        d.apply(&info, dex.as_ref(), &|s| n.ids.get(&ov::name_key(s)).copied().unwrap_or(0), &|i| n.names.get(&i).cloned().unwrap_or_default());
        assert!(d.read && !d.party.is_empty() && d.party.iter().all(|m| m.id > 0), "{:?}", d.party);
        let l = Layout::standard();
        ov::write_files(&out, &d, &l, &|id| crate::sprites::cached(&id.to_string())).unwrap();
        render(&l, &d, Color::rgb(30, 120, 200), (l.width, l.height), None).0.save_png(&out.join("overlay.png")).unwrap();
        eprintln!("{:?}", d);
    }
    #[test]
    fn render_keeps_the_canvas_see_through() {
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped: NATIVEMONS_FONTS_DIR not set"); return; }
        // No sprites asked for (dex numbers 0), so nothing is fetched.
        let mut d = Data::sample();
        for m in d.party.iter_mut() { m.id = 0; }
        let mut l = Layout::standard();
        l.opacity = 50;
        let (b, waiting) = render(&l, &d, Color::rgb(200, 30, 30), (480, 270), Some("trainer"));
        assert!(!waiting);
        assert_eq!((b.width, b.height), (480, 270));
        assert_eq!(b.data[(135 * 480 + 240) as usize] >> 24, 0, "the middle of the screen stays clear");
        let game = rect_of(l.panel("game").unwrap(), 480.0, 270.0);
        let a = b.data[((game.y + 2.0) as i32 * 480 + (game.x + game.width - 3.0) as i32) as usize] >> 24;
        assert!((100..=160).contains(&a), "a half see-through panel, alpha {}", a);
        // Opacity off: no panel at all where there's no text.
        l.opacity = 0;
        let (b, _) = render(&l, &d, Color::rgb(200, 30, 30), (480, 270), None);
        assert_eq!(b.data[((game.y + 2.0) as i32 * 480 + (game.x + game.width - 3.0) as i32) as usize] >> 24, 0);
    }
}
