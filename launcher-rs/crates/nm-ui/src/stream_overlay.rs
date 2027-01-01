//! Streamer overlay: drawing a layout, keeping state\overlay current while a game runs, and the layout
//! pages (Settings, "Streamer overlay"). Files only, for OBS; off to start.

use crate::art::*;
use crate::hooks::UiFont;
use crate::launcher::Launcher;
use crate::model::{Item, Page, Theme};
use crate::pages::Ctx;
use nm_core::overlay::{self as ov, Data, Layout, Layouts, Mon};
use nm_draw::text::{StringAlignment::{self, Center, Far, Near}, StringFormat};
use nm_draw::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Instant, SystemTime};

pub fn enabled() -> bool { nm_core::config::read("streamer-overlay.txt", "off").trim() == "on" }

fn color(hex: &str, fallback: Color) -> Color { ov::parse_hex(hex).map_or(fallback, |(r, g, b)| Color::rgb(r as i32, g as i32, b as i32)) }
fn sf(h: StringAlignment, v: StringAlignment) -> StringFormat { StringFormat { alignment: h, line_alignment: v, no_wrap: true, line_limit: false, ellipsis: true } }
fn rect_of(pn: &ov::Panel, w: f32, h: f32) -> RectangleF { RectangleF::new(pn.x * w / 100.0, pn.y * h / 100.0, pn.w * w / 100.0, pn.h * h / 100.0) }
fn lum(c: Color) -> f32 { 0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32 }
fn rr(x: f32, y: f32, w: f32, h: f32) -> RectangleF { RectangleF::new(x, y, w.max(0.0), h.max(0.0)) }
fn inset(r: RectangleF, by: f32) -> RectangleF { rr(r.x + by, r.y + by, r.width - by * 2.0, r.height - by * 2.0) }
const BOLD: &str = "Segoe UI Black";
const SEMI: &str = "Segoe UI Semibold";
const REG: &str = "Segoe UI";
/// Names and numbers are drawn narrowed to this width, a condensed look from the bundled faces.
const NARROW: f32 = 0.86;

/// One line of text, narrowed by `squeeze` and shrunk (down to 60%) to fit the width.
#[allow(clippy::too_many_arguments)]
fn tx(g: &mut Graphics, s: &str, face: &str, size: f32, c: Color, r: RectangleF, h: StringAlignment, v: StringAlignment, squeeze: f32) {
    if s.is_empty() || r.width < 2.0 || r.height < 2.0 { return; }
    let mut f = UiFont::get(face, size.max(1.0));
    let need = g.measure_string(s, &f).width * squeeze;
    if need > r.width { f = UiFont::get(face, (size * (r.width / need * 0.97).max(0.6)).max(1.0)); }
    let st = g.save();
    g.translate_transform(r.x, 0.0);
    g.scale_transform(squeeze, 1.0);
    g.draw_string(s, &f, c, RectangleF::new(0.0, r.y, r.width / squeeze, r.height), &sf(h, v));
    g.restore(st);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Style { Pixel, Stripes, Grid, Dots, Plain }

/// The colors and shapes one layout is drawn in.
struct Pal { style: Style, top: Color, bottom: Color, pattern: Color, card: Color, card_hi: Color, edge: Color, ink: Color, faint: Color, accent: Color, frame: Color, alpha: f32, k: f32, u: f32 }
impl Pal {
    fn new(l: &Layout, th: &Theme, console: &str, width: f32) -> Pal {
        let k = width / 1920.0;
        let alpha = l.opacity.clamp(0, 100) as f32 / 100.0;
        let a = |c: Color, x: f32| Color::with_alpha((c.a as f32 * x).round() as i32, c);
        let game_accent = crate::launcher::accent(th);
        if l.theme == "dark" {
            let panel = color(&l.panel, Color::rgb(28, 28, 30));
            let ink = color(&l.text, Color::WHITE);
            let accent = if l.accent.is_empty() { game_accent } else { color(&l.accent, game_accent) };
            let light = lum(panel) > 150.0;
            return Pal { style: Style::Plain, top: a(Color::rgb(24, 24, 30), alpha), bottom: a(Color::rgb(14, 14, 18), alpha), pattern: Color::EMPTY, card: a(panel, alpha), card_hi: a(mix(panel, if light { Color::BLACK } else { Color::WHITE }, 0.06), alpha),
                edge: Color::with_alpha(if light { 40 } else { 34 }, if light { Color::BLACK } else { Color::WHITE }), ink, faint: Color::with_alpha(165, ink), accent, frame: accent, alpha, k, u: k * l.font as f32 / 100.0 };
        }
        let style = match console { "Game Boy" | "Game Boy Color" => Style::Pixel, "Game Boy Advance" => Style::Stripes, "Nintendo DS" => Style::Grid, "Nintendo 3DS" => Style::Dots, _ => Style::Plain };
        let light = if lum(th.light) < 120.0 { mix(th.light, Color::WHITE, 0.5) } else { th.light };
        let accent = if l.accent.is_empty() { if lum(th.main) < 90.0 { light } else { mix(th.main, Color::WHITE, 0.15) } } else { color(&l.accent, light) };
        let deep = th.deep;
        Pal { style, top: a(mix(deep, Color::BLACK, 0.22), alpha), bottom: a(mix(deep, Color::BLACK, 0.55), alpha), pattern: Color::with_alpha(30, light),
            card: a(Color::with_alpha(235, mix(deep, Color::BLACK, 0.66)), alpha), card_hi: a(Color::with_alpha(235, mix(deep, Color::BLACK, 0.5)), alpha),
            edge: Color::with_alpha(90, light), ink: Color::WHITE, faint: Color::with_alpha(175, Color::WHITE), accent, frame: light, alpha, k, u: k * l.font as f32 / 100.0 }
    }
    fn radius(&self) -> f32 { self.k * match self.style { Style::Pixel => 3.0, Style::Stripes => 10.0, Style::Grid => 8.0, Style::Dots => 16.0, Style::Plain => 12.0 } }
    /// A card: the shape every panel sits on.
    fn card(&self, g: &mut Graphics, r: RectangleF) {
        let path = round(r, self.radius());
        g.fill_path(&lin(r, self.card_hi, self.card, 90.0), &path);
        if self.style == Style::Pixel {
            g.draw_path(&Pen::new(self.edge, 3.0 * self.k), &path);
            g.draw_path(&Pen::new(Color::with_alpha(60, self.edge), 1.5 * self.k), &round(inset(r, 5.0 * self.k), self.radius()));
        } else {
            g.draw_path(&Pen::new(self.edge, 1.5 * self.k), &path);
        }
    }
}

/// The game screen inside a cut-out's box: its shape, as big as fits, in the middle.
fn fitted(r: RectangleF, aspect: f32) -> RectangleF {
    let (w, h) = if r.width / r.height.max(1.0) > aspect { (r.height * aspect, r.height) } else { (r.width, r.width / aspect) };
    rr(r.x + (r.width - w) / 2.0, r.y + (r.height - h) / 2.0, w, h)
}
/// Where each shown cut-out's see-through part is.
fn holes(l: &Layout, d: &Data, w: f32, h: f32) -> Vec<(String, RectangleF)> {
    l.panels.iter().filter(|p| p.show && ov::is_cutout(&p.kind)).map(|p| {
        let r = rect_of(p, w, h);
        (p.kind.clone(), match p.kind.as_str() { "capture" => fitted(r, ov::aspect(&l.shape, &d.console)), "capture2" => fitted(r, 4.0 / 3.0), _ => r })
    }).collect()
}

/// The theme's background over the whole canvas, see-through in the holes: each pixel worked out directly.
fn backdrop(b: &mut Bitmap, p: &Pal, holes: &[RectangleF], rad: f32) {
    let (w, h) = (b.width, b.height);
    let k = p.k.max(0.25);
    for y in 0..h {
        let t = y as f32 / h.max(1) as f32;
        let base = Color::from_argb((p.top.a as f32 + (p.bottom.a as f32 - p.top.a as f32) * t) as i32, (p.top.r as f32 + (p.bottom.r as f32 - p.top.r as f32) * t) as i32,
            (p.top.g as f32 + (p.bottom.g as f32 - p.top.g as f32) * t) as i32, (p.top.b as f32 + (p.bottom.b as f32 - p.top.b as f32) * t) as i32);
        let row: Vec<&RectangleF> = holes.iter().filter(|r| (y as f32) + 1.0 >= r.y && (y as f32) <= r.bottom()).collect();
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut keep = 1.0f32;
            for r in &row {
                let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
                let qx = (fx - cx).abs() - (r.width / 2.0 - rad);
                let qy = (fy - cy).abs() - (r.height / 2.0 - rad);
                let dist = (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)) - rad;
                keep = keep.min((dist + 0.5).clamp(0.0, 1.0));
            }
            if keep <= 0.0 { continue; }
            let cov = match p.style {
                Style::Pixel => { let (a, c) = ((fx / k) % 8.0, (fy / k) % 8.0); if a < 2.0 && c < 2.0 { 1.0 } else { 0.0 } }
                Style::Stripes => { let v = ((fx + fy) / k) % 28.0; ((7.0 - (v - 7.0).abs()) * k / 1.414 + 0.5).clamp(0.0, 1.0) }
                Style::Grid => {
                    let line = |v: f32| { let m = (v / k) % 32.0; (1.0 - m.min(32.0 - m) * k / 1.2).clamp(0.0, 1.0) };
                    line(fx).max(line(fy))
                }
                Style::Dots => {
                    let sp = 22.0 * k;
                    let row_i = (fy / (sp * 0.866)).round();
                    let off = if (row_i as i64).rem_euclid(2) == 1 { sp / 2.0 } else { 0.0 };
                    let col = ((fx - off) / sp).round();
                    let d = (fx - (col * sp + off)).hypot(fy - row_i * sp * 0.866);
                    (3.2 * k - d + 0.5).clamp(0.0, 1.0)
                }
                Style::Plain => 0.0,
            };
            let mut px = (base.a as u32) << 24 | (base.r as u32) << 16 | (base.g as u32) << 8 | base.b as u32;
            if cov > 0.0 && p.pattern.a > 0 { px = nm_draw::graphics::blend(px, p.pattern, (cov * 255.0) as u32); }
            if keep < 1.0 { let a = ((px >> 24) as f32 * keep).round() as u32; px = (px & 0x00FF_FFFF) | a << 24; }
            b.data[(y * w + x) as usize] = px;
        }
    }
}

/// The layout drawn at `out` pixels (its canvas scaled), transparent where nothing is. `mark`: a panel outlined (the
/// editor's choice), shown even while hidden. `hint`: the cut-outs say what goes in them (the editor's preview).
/// The bool: a sprite is still on its way.
pub fn render(l: &Layout, d: &Data, th: &Theme, out: (i32, i32), mark: Option<&str>, hint: bool) -> (Bitmap, bool) {
    let (w, h) = (out.0 as f32, out.1 as f32);
    let p = Pal::new(l, th, &d.console, w);
    let cut = holes(l, d, w, h);
    let mut bmp = Bitmap::new(out.0, out.1);
    if l.backdrop && cut.iter().any(|c| c.0 != "cam") && p.alpha > 0.0 {
        backdrop(&mut bmp, &p, &cut.iter().map(|c| c.1).collect::<Vec<_>>(), p.radius() * 0.5);
    }
    let mut g = Graphics::new(bmp);
    g.smoothing_mode = SmoothingMode::AntiAlias;
    let mut waiting = false;
    for pn in &l.panels {
        let r = rect_of(pn, w, h);
        if pn.show { waiting |= draw_one(&mut g, &p, &pn.kind, d, r, cut.iter().find(|c| c.0 == pn.kind).map(|c| c.1), hint); }
        if mark == Some(pn.kind.as_str()) {
            let mut pen = Pen::new(p.accent, (4.0 * p.k).max(2.0));
            if !pn.show { pen.dash_style = DashStyle::Dot; }
            g.draw_path(&pen, &round(inset(r, -6.0 * p.k), p.radius() + 6.0 * p.k));
        }
    }
    (g.bmp, waiting)
}
/// One panel at `r`: a cut-out's frame around its hole, else the panel itself.
fn draw_one(g: &mut Graphics, p: &Pal, kind: &str, d: &Data, r: RectangleF, hole: Option<RectangleF>, hint: bool) -> bool {
    match hole { Some(h) => { frame(g, p, kind, h, hint); false } None => draw_panel(g, kind, d, r, p) }
}

/// A panel's own picture on the canvas in whole pixels (x, y, width, height): its box, with room around it for what's
/// drawn past its edges (a cut-out's frame, party sprites over the cards' tops).
pub fn panel_box(l: &Layout, pn: &ov::Panel) -> (i32, i32, i32, i32) {
    let r = rect_of(pn, l.width as f32, l.height as f32);
    let k = l.width as f32 / 1920.0;
    let reach = if pn.kind == "party" { party_grid(r, k).3 * 0.15 } else { 0.0 };
    let m = (12.0 * k).max(reach).ceil();
    let (x0, y0) = ((r.x - m).floor(), (r.y - m).floor());
    (x0 as i32, y0 as i32, ((r.right() + m).ceil() - x0) as i32, ((r.bottom() + m).ceil() - y0) as i32)
}
/// One panel drawn as in the whole layout at its canvas size, on its own and see-through around it (a cut-out: its
/// frame only). The bool: a sprite is still on its way.
pub fn render_panel(l: &Layout, d: &Data, th: &Theme, kind: &str) -> Option<(Bitmap, bool)> {
    let pn = l.panel(kind)?;
    let (w, h) = (l.width as f32, l.height as f32);
    let p = Pal::new(l, th, &d.console, w);
    let (x0, y0, bw, bh) = panel_box(l, pn);
    let at = |r: RectangleF| rr(r.x - x0 as f32, r.y - y0 as f32, r.width, r.height);
    let hole = holes(l, d, w, h).into_iter().find(|c| c.0 == kind).map(|c| at(c.1));
    let mut g = Graphics::new(Bitmap::new(bw, bh));
    g.smoothing_mode = SmoothingMode::AntiAlias;
    let waiting = draw_one(&mut g, &p, kind, d, at(rect_of(pn, w, h)), hole, false);
    Some((g.bmp, waiting))
}

/// A cut-out's border, just outside the see-through part, with corner marks.
fn frame(g: &mut Graphics, p: &Pal, kind: &str, r: RectangleF, hint: bool) {
    let k = p.k;
    let rad = p.radius() * 0.5;
    if p.style == Style::Pixel {
        g.draw_path(&Pen::new(p.frame, 4.0 * k), &round(inset(r, -2.0 * k), rad));
        g.draw_path(&Pen::new(Color::with_alpha(150, p.frame), 2.0 * k), &round(inset(r, -9.0 * k), rad));
    } else {
        g.draw_path(&Pen::new(Color::with_alpha(220, p.frame), 3.0 * k), &round(inset(r, -1.5 * k), rad));
        let (len, t) = (30.0 * k, 6.0 * k);
        let o = inset(r, -(3.0 * k + t / 2.0));
        let pen = Pen::new(p.accent, t);
        for (cx, cy, sx, sy) in [(o.x, o.y, 1.0, 1.0), (o.right(), o.y, -1.0, 1.0), (o.x, o.bottom(), 1.0, -1.0), (o.right(), o.bottom(), -1.0, -1.0)] {
            g.draw_lines(&pen, &[PointF::new(cx, cy + sy * len), PointF::new(cx, cy), PointF::new(cx + sx * len, cy)]);
        }
    }
    if hint {
        let s = match kind { "capture" => "GAME SCREEN", "capture2" => "SECOND SCREEN", _ => "WEBCAM" };
        g.fill_path(&solid(Color::with_alpha(60, Color::BLACK)), &round(r, rad));
        tx(g, s, BOLD, 30.0 * p.u, Color::with_alpha(150, Color::WHITE), r, Center, Center, NARROW);
    }
}

fn label(g: &mut Graphics, s: &str, r: RectangleF, p: &Pal) -> RectangleF {
    let lh = (24.0 * p.u).min(r.height * 0.4);
    tx(g, s, BOLD, 15.0 * p.u, p.accent, rr(r.x, r.y, r.width, lh), Near, Center, 1.0);
    rr(r.x, r.y + lh, r.width, r.height - lh)
}
/// A sprite cut to what's drawn in it, so pictures with wide empty borders fill the card like the rest.
fn trimmed(b: &Bitmap) -> Bitmap {
    let (mut x0, mut y0, mut x1, mut y1) = (b.width, b.height, -1, -1);
    for y in 0..b.height { for x in 0..b.width { if b.data[(y * b.width + x) as usize] >> 24 > 16 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
    if x1 < x0 { return b.clone(); }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let mut out = Bitmap::new(w, h);
    for y in 0..h { for x in 0..w { out.data[(y * w + x) as usize] = b.data[((y + y0) * b.width + x + x0) as usize]; } }
    out
}
fn sprite(g: &mut Graphics, m: &Mon, r: RectangleF, alpha: f32) -> bool {
    if m.id <= 0 { return false; }
    let key = m.sprite_key();
    if let Some(b) = crate::sprites::get(&key) {
        let t = trimmed(&b);
        let s = (r.width / t.width.max(1) as f32).min(r.height / t.height.max(1) as f32);
        let (w, h) = (t.width as f32 * s, t.height as f32 * s);
        let at = rr(r.x + (r.width - w) / 2.0, r.y + (r.height - h) / 2.0, w, h);
        if alpha < 1.0 { g.draw_image_alpha(&t, at, alpha); } else { draw_sprite(g, &t, at); }
        return false;
    }
    crate::sprites::loading(Some(&key))
}

fn draw_panel(g: &mut Graphics, kind: &str, d: &Data, r: RectangleF, p: &Pal) -> bool {
    let none = "-";
    match kind {
        "party" => return draw_party(g, d, r, p),
        "badges" => draw_badges(g, d, r, p),
        "stats" => draw_stats(g, d, r, p),
        "events" => draw_events(g, d, r, p),
        "game" | "trainer" | "time" | "dex" => {
            p.card(g, r);
            let pad = (14.0 * p.k).min(r.height * 0.15);
            let b = label(g, match kind { "game" => "NOW PLAYING", "trainer" => "TRAINER", "time" => "PLAY TIME", _ => "POKEDEX" }, inset(r, pad), p);
            let (value, sub) = match kind {
                "game" => (if d.game.is_empty() { "Not playing".to_string() } else { d.game.clone() }, String::new()),
                "trainer" => (if d.trainer.is_empty() { none.into() } else { d.trainer.clone() }, String::new()),
                "time" => (if d.read { d.played() } else { none.into() }, format!("This session {}", d.session_text())),
                _ => (if d.caught >= 0 { format!("{} caught", d.caught) } else { none.into() }, if d.seen >= 0 { format!("{} seen", d.seen) } else { String::new() }),
            };
            let sub_h = if sub.is_empty() { 0.0 } else { (22.0 * p.u).min(b.height * 0.32) };
            let top = rr(b.x, b.y, b.width, b.height - sub_h);
            tx(g, &value, BOLD, (40.0 * p.u).min(top.height * 0.8), p.ink, top, Near, Center, NARROW);
            if sub_h > 0.0 { tx(g, &sub, SEMI, (17.0 * p.u).min(sub_h * 0.85), p.faint, rr(b.x, b.bottom() - sub_h, b.width, sub_h), Near, Center, 1.0); }
        }
        _ => {}
    }
    false
}

// ---------- party ----------
fn status_color(s: &str) -> Color {
    match s { "PSN" => Color::rgb(160, 70, 200), "BRN" => Color::rgb(236, 110, 40), "PAR" => Color::rgb(214, 180, 20), "SLP" => Color::rgb(130, 130, 150), "FRZ" => Color::rgb(70, 180, 230), _ => Color::rgb(210, 50, 50) }
}
fn chip(g: &mut Graphics, s: &str, x: f32, y: f32, h: f32, fill: Color) -> f32 {
    let f = UiFont::get(BOLD, h * 0.62);
    let w = g.measure_string(s, &f).width * NARROW + h * 0.7;
    let r = rr(x, y, w, h);
    g.fill_path(&solid(fill), &round(r, h * 0.3));
    tx(g, s, BOLD, h * 0.62, if lum(fill) > 165.0 { Color::rgb(20, 20, 24) } else { Color::WHITE }, r, Center, Center, NARROW);
    w
}
fn empty_ball(g: &mut Graphics, c: PointF, rad: f32, ink: Color) {
    let pen = Pen::new(ink, (rad * 0.1).max(1.0));
    g.draw_ellipse(&pen, RectangleF::new(c.x - rad, c.y - rad, rad * 2.0, rad * 2.0));
    g.draw_line_f(&pen, c.x - rad, c.y, c.x - rad * 0.32, c.y);
    g.draw_line_f(&pen, c.x + rad * 0.32, c.y, c.x + rad, c.y);
    g.draw_ellipse(&pen, RectangleF::new(c.x - rad * 0.32, c.y - rad * 0.32, rad * 0.64, rad * 0.64));
}
fn egg(g: &mut Graphics, r: RectangleF) {
    let e = rr(r.x + r.width * 0.26, r.y + r.height * 0.18, r.width * 0.48, r.height * 0.62);
    g.fill_ellipse(&lin(e, Color::rgb(250, 246, 226), Color::rgb(222, 212, 176), 90.0), e);
    for (dx, dy, s) in [(0.3, 0.3, 0.16), (0.62, 0.48, 0.2), (0.36, 0.7, 0.12)] {
        g.fill_ellipse(&solid(Color::rgb(120, 190, 110)), rr(e.x + e.width * dx - e.width * s / 2.0, e.y + e.height * dy - e.width * s / 2.0, e.width * s, e.width * s));
    }
}

/// Six cards: a row when wide, a column when tall, else two by three. (columns, gap, card width, card height)
fn party_grid(b: RectangleF, k: f32) -> (usize, f32, f32, f32) {
    let aspect = b.width / b.height.max(1.0);
    let (cols, rows) = if aspect > 4.0 { (6, 1) } else if aspect < 0.45 { (1, 6) } else if aspect > 1.8 { (3, 2) } else { (2, 3) };
    let gap = (if rows == 1 { 14.0 } else { 12.0 }) * k;
    (cols, gap, (b.width - gap * (cols - 1) as f32) / cols as f32, (b.height - gap * (rows - 1) as f32) / rows as f32)
}
fn draw_party(g: &mut Graphics, d: &Data, b: RectangleF, p: &Pal) -> bool {
    let (cols, gap, cw, ch) = party_grid(b, p.k);
    let mut waiting = false;
    for i in 0..6 {
        let c = rr(b.x + (i % cols) as f32 * (cw + gap), b.y + (i / cols) as f32 * (ch + gap), cw, ch);
        waiting |= party_card(g, d.party.get(i), c, p);
    }
    waiting
}

fn party_card(g: &mut Graphics, m: Option<&Mon>, c: RectangleF, p: &Pal) -> bool {
    let e = c.height / 116.0;
    let Some(m) = m else {
        let path = round(c, p.radius());
        g.fill_path(&solid(Color::with_alpha((p.card.a as f32 * 0.45) as i32, p.card)), &path);
        let mut pen = Pen::new(Color::with_alpha(70, p.edge), 1.5 * p.k);
        pen.dash_style = DashStyle::Dash;
        g.draw_path(&pen, &path);
        empty_ball(g, PointF::new(c.x + c.width / 2.0, c.y + c.height / 2.0), c.height.min(c.width) * 0.22, Color::with_alpha(70, p.ink));
        return false;
    };
    p.card(g, c);
    let fainted = m.max_hp > 0 && m.hp <= 0;
    // The sprite on the right, over the card's top edge.
    let sp = (c.height * 1.08).min(c.width * 0.5);
    let sr = rr(c.right() - sp * 0.98, c.y - c.height * 0.14, sp, sp);
    let waiting = if m.name == "Egg" && m.id <= 0 { egg(g, sr); false } else { sprite(g, m, sr, if fainted { 0.4 } else { 1.0 }) };
    if m.shiny { sparkle(g, PointF::new(sr.x + sp * 0.12, sr.y + sp * 0.3), 9.0 * e); sparkle(g, PointF::new(sr.x + sp * 0.24, sr.y + sp * 0.14), 5.5 * e); }
    let pad = 11.0 * e;
    let text_w = (c.width - pad * 2.0 - sp * 0.62).max(c.width * 0.42);
    let x = c.x + pad;
    // Level tag and status.
    let th = 21.0 * e;
    let mut cx = x;
    if m.level > 0 { cx += chip(g, &format!("Lv. {}", m.level), cx, c.y + pad * 0.8, th, p.accent) + 5.0 * e; }
    let st = if fainted { "FNT" } else { m.status.as_str() };
    if !st.is_empty() { chip(g, st, cx, c.y + pad * 0.8, th, status_color(st)); }
    let name_y = c.y + pad * 0.8 + th + 2.0 * e;
    tx(g, m.shown_name(), BOLD, 30.0 * e * p.u / p.k.max(0.01), if fainted { p.faint } else { p.ink }, rr(x, name_y, text_w, 34.0 * e), Near, Center, NARROW);
    let sub = match (m.nick.is_empty(), m.item.is_empty()) { (true, true) => String::new(), (true, false) => m.item.clone(), (false, true) => m.name.clone(), (false, false) => format!("{} \u{00B7} {}", m.name, m.item) };
    tx(g, &sub, SEMI, 15.0 * e * p.u / p.k.max(0.01), p.faint, rr(x, name_y + 30.0 * e, text_w, 17.0 * e), Near, Center, 1.0);
    if m.max_hp > 0 {
        let text_w = (sr.x - x - 4.0 * e).clamp(c.width * 0.4, text_w);
        let bar = rr(x, c.bottom() - pad - 8.0 * e, text_w, 8.0 * e);
        let frac = (m.hp as f32 / m.max_hp as f32).clamp(0.0, 1.0);
        let col = if frac > 0.5 { Color::rgb(72, 208, 96) } else if frac > 0.2 { Color::rgb(240, 196, 40) } else { Color::rgb(232, 64, 56) };
        g.fill_path(&solid(Color::with_alpha(110, Color::BLACK)), &round(bar, bar.height / 2.0));
        if frac > 0.0 { let f = rr(bar.x, bar.y, (bar.width * frac).max(bar.height), bar.height); g.fill_path(&solid(col), &round(f, bar.height / 2.0)); }
        let num = rr(x, bar.y - 17.0 * e, text_w, 15.0 * e);
        tx(g, "HP", BOLD, 12.0 * e, p.accent, num, Near, Center, 1.0);
        tx(g, &format!("{} / {}", m.hp.max(0), m.max_hp), BOLD, 14.0 * e, p.ink, num, Far, Center, NARROW);
    }
    waiting
}

// ---------- badges ----------
const BADGE_COLORS: [(i32, i32, i32); 8] = [(150, 160, 176), (64, 156, 236), (250, 196, 40), (110, 200, 90), (236, 96, 150), (186, 120, 236), (240, 110, 50), (90, 216, 200)];

/// Badge `i`'s shape: eight simple shapes of our own, one per place in the case.
fn badge_path(i: usize, r: RectangleF) -> GraphicsPath {
    let (cx, cy, s) = (r.x + r.width / 2.0, r.y + r.height / 2.0, r.width / 2.0);
    let pt = |x: f32, y: f32| PointF::new(cx + x * s, cy + y * s);
    let poly = |n: usize, rot: f32, inner: Option<f32>| {
        let steps = inner.map_or(n, |_| n * 2);
        (0..steps).map(|j| {
            let a = (j as f32 / steps as f32) * std::f32::consts::TAU + rot;
            let rad = match inner { Some(v) if j % 2 == 1 => v, _ => 1.0 };
            pt(a.cos() * rad, a.sin() * rad)
        }).collect::<Vec<_>>()
    };
    let mut path = GraphicsPath::new();
    path.fill_mode = FillMode::Winding;
    match i % 8 {
        0 => path.add_polygon(&poly(8, std::f32::consts::PI / 8.0, None)),
        1 => { path.add_bezier(pt(0.0, -1.0), pt(0.35, -0.45), pt(0.78, -0.05), pt(0.78, 0.3)); path.add_bezier(pt(0.78, 0.3), pt(0.78, 0.78), pt(0.38, 1.0), pt(0.0, 1.0)); path.add_bezier(pt(0.0, 1.0), pt(-0.38, 1.0), pt(-0.78, 0.78), pt(-0.78, 0.3)); path.add_bezier(pt(-0.78, 0.3), pt(-0.78, -0.05), pt(-0.35, -0.45), pt(0.0, -1.0)); path.close_figure(); }
        2 => path.add_polygon(&[pt(0.2, -1.0), pt(-0.62, 0.12), pt(-0.06, 0.12), pt(-0.26, 1.0), pt(0.64, -0.2), pt(0.06, -0.2), pt(0.38, -1.0)]),
        3 => { for (x, y) in [(0.0, -0.48), (0.48, 0.0), (0.0, 0.48), (-0.48, 0.0)] { path.add_ellipse(RectangleF::new(cx + (x - 0.5) * s, cy + (y - 0.5) * s, s, s)); } }
        4 => { path.add_bezier(pt(0.0, -0.45), pt(0.3, -1.05), pt(1.1, -0.75), pt(0.95, -0.1)); path.add_bezier(pt(0.95, -0.1), pt(0.82, 0.38), pt(0.3, 0.68), pt(0.0, 0.95)); path.add_bezier(pt(0.0, 0.95), pt(-0.3, 0.68), pt(-0.82, 0.38), pt(-0.95, -0.1)); path.add_bezier(pt(-0.95, -0.1), pt(-1.1, -0.75), pt(-0.3, -1.05), pt(0.0, -0.45)); path.close_figure(); }
        5 => path.add_polygon(&[pt(0.0, -1.0), pt(0.72, 0.0), pt(0.0, 1.0), pt(-0.72, 0.0)]),
        6 => { path.add_bezier(pt(0.0, -1.0), pt(0.2, -0.5), pt(0.8, -0.2), pt(0.75, 0.35)); path.add_bezier(pt(0.75, 0.35), pt(0.7, 0.8), pt(0.35, 1.0), pt(0.0, 1.0)); path.add_bezier(pt(0.0, 1.0), pt(-0.35, 1.0), pt(-0.7, 0.8), pt(-0.75, 0.35)); path.add_bezier(pt(-0.75, 0.35), pt(-0.8, -0.1), pt(-0.35, -0.2), pt(0.0, -1.0)); path.close_figure(); }
        _ => path.add_polygon(&poly(5, -std::f32::consts::FRAC_PI_2, Some(0.45))),
    }
    path
}

fn draw_badges(g: &mut Graphics, d: &Data, r: RectangleF, p: &Pal) {
    p.card(g, r);
    let (slots, mask) = d.badge_case();
    let earned = (0..slots).filter(|i| mask >> i & 1 == 1).count();
    let pad = (14.0 * p.k).min(r.height * 0.14);
    let inner = inset(r, pad);
    let count = if slots <= 0 { String::new() } else if d.read || d.badge_slots >= 0 { format!("{} / {}", earned, slots) } else { "-".into() };
    let tall = inner.height >= 90.0 * p.k;
    let area = if tall {
        let lh = 24.0 * p.u;
        tx(g, "BADGES", BOLD, 15.0 * p.u, p.accent, rr(inner.x, inner.y, inner.width, lh), Near, Center, 1.0);
        tx(g, &count, BOLD, 20.0 * p.u, p.ink, rr(inner.x, inner.y, inner.width, lh), Far, Center, NARROW);
        rr(inner.x, inner.y + lh + 4.0 * p.k, inner.width, inner.height - lh - 4.0 * p.k)
    } else {
        let lw = 92.0 * p.u;
        tx(g, "BADGES", BOLD, 13.0 * p.u, p.accent, rr(inner.x, inner.y, lw, inner.height * 0.45), Near, Far, 1.0);
        tx(g, &count, BOLD, 22.0 * p.u, p.ink, rr(inner.x, inner.y + inner.height * 0.45, lw, inner.height * 0.55), Near, Near, NARROW);
        rr(inner.x + lw, inner.y, inner.width - lw, inner.height)
    };
    if slots <= 0 {
        tx(g, "No gym badges in this game", SEMI, 18.0 * p.u, p.faint, area, Center, Center, 1.0);
        return;
    }
    let rows = if slots > 8 { 2 } else { 1 };
    let per = (slots as usize).div_ceil(rows);
    let (cw, rh) = (area.width / per as f32, area.height / rows as f32);
    let dia = (cw * 0.78).min(rh * 0.84);
    for i in 0..slots as usize {
        let (row, col) = (i / per, i % per);
        let (cx, cy) = (area.x + cw * (col as f32 + 0.5), area.y + rh * (row as f32 + 0.5));
        let br = RectangleF::new(cx - dia / 2.0, cy - dia / 2.0, dia, dia);
        let path = badge_path(i % 8, br);
        if mask >> i & 1 == 1 {
            let (cr, cg, cb) = BADGE_COLORS[(i + row * 3) % 8];
            let base = Color::rgb(cr, cg, cb);
            g.fill_path(&lin(br, mix(base, Color::WHITE, 0.35), mix(base, Color::BLACK, 0.2), 90.0), &path);
            g.draw_path(&Pen::new(Color::with_alpha(230, Color::WHITE), (dia * 0.06).max(1.0)), &path);
            g.fill_ellipse(&solid(Color::with_alpha(120, Color::WHITE)), rr(cx - dia * 0.28, cy - dia * 0.34, dia * 0.22, dia * 0.14));
        } else {
            g.fill_path(&solid(Color::with_alpha(105, Color::BLACK)), &path);
            g.draw_path(&Pen::new(Color::with_alpha(45, p.ink), (dia * 0.04).max(1.0)), &path);
        }
    }
}

// ---------- stats ----------
fn icon(g: &mut Graphics, which: usize, c: PointF, rad: f32, fill: Color) {
    g.fill_ellipse(&solid(fill), RectangleF::new(c.x - rad, c.y - rad, rad * 2.0, rad * 2.0));
    let ink = if lum(fill) > 165.0 { Color::rgb(24, 24, 30) } else { Color::WHITE };
    let pen = Pen::new(ink, (rad * 0.13).max(1.0)).round();
    let s = rad * 0.55;
    match which {
        0 => {
            // A Pokedex: a closed book with its lens.
            let body = rr(c.x - s * 0.8, c.y - s, s * 1.6, s * 2.0);
            g.draw_path(&pen, &round(body, s * 0.25));
            g.draw_line_f(&pen, body.x, c.y - s * 0.15, body.right(), c.y - s * 0.15);
            g.fill_ellipse(&solid(ink), rr(c.x - s * 0.32, c.y - s * 0.72, s * 0.64, s * 0.44));
        }
        1 => {
            g.draw_ellipse(&pen, RectangleF::new(c.x - s, c.y - s, s * 2.0, s * 2.0));
            g.draw_lines(&pen, &[PointF::new(c.x, c.y - s * 0.62), PointF::new(c.x, c.y), PointF::new(c.x + s * 0.48, c.y + s * 0.3)]);
        }
        _ => g.fill_polygon(&solid(ink), &[PointF::new(c.x - s * 0.55, c.y - s * 0.85), PointF::new(c.x + s * 0.9, c.y), PointF::new(c.x - s * 0.55, c.y + s * 0.85)]),
    }
}

fn draw_stats(g: &mut Graphics, d: &Data, r: RectangleF, p: &Pal) {
    let dex = match (d.caught >= 0, d.seen >= 0) { (true, true) => format!("{} / {}", d.caught, d.seen), (true, false) => d.caught.to_string(), _ => "-".into() };
    let pills = [("POKEDEX", dex), ("PLAY TIME", if d.read { d.played() } else { "-".into() }), ("SESSION", d.session_text())];
    let gap = 10.0 * p.k;
    let pw = (r.width - gap * 2.0) / 3.0;
    for (i, (cap, val)) in pills.iter().enumerate() {
        let c = rr(r.x + i as f32 * (pw + gap), r.y, pw, r.height);
        let rad = (c.height / 2.0).min(p.radius() * 2.0);
        let path = round(c, if p.style == Style::Pixel { p.radius() } else { rad });
        g.fill_path(&lin(c, p.card_hi, p.card, 90.0), &path);
        g.draw_path(&Pen::new(p.edge, 1.5 * p.k), &path);
        let ir = (c.height * 0.34).min(26.0 * p.k);
        let ic = PointF::new(c.x + c.height * 0.12 + ir + 4.0 * p.k, c.y + c.height / 2.0);
        icon(g, i, ic, ir, p.accent);
        let tx0 = ic.x + ir + 10.0 * p.k;
        let t = rr(tx0, c.y + c.height * 0.1, c.right() - tx0 - c.height * 0.2, c.height * 0.8);
        if c.height >= 72.0 * p.k {
            let ch = (18.0 * p.u).min(t.height * 0.3);
            tx(g, cap, BOLD, 12.5 * p.u, p.accent, rr(t.x, t.y, t.width, ch), Near, Center, 1.0);
            tx(g, val, BOLD, (30.0 * p.u).min((t.height - ch) * 0.85), p.ink, rr(t.x, t.y + ch, t.width, t.height - ch), Near, Center, NARROW);
        } else {
            tx(g, val, BOLD, (26.0 * p.u).min(t.height * 0.8), p.ink, t, Near, Center, NARROW);
        }
    }
}

// ---------- now playing and events ----------
fn draw_events(g: &mut Graphics, d: &Data, r: RectangleF, p: &Pal) {
    p.card(g, r);
    let pad = (14.0 * p.k).min(r.height * 0.2);
    let inner = rr(r.x + pad * 1.2, r.y + pad, r.width - pad * 2.4, r.height - pad * 2.0);
    let game = if d.game.is_empty() { "Not playing".to_string() } else { d.game.clone() };
    let trainer = if d.trainer.is_empty() { String::new() } else { format!("TRAINER {}", d.trainer.to_uppercase()) };
    let toast = |g: &mut Graphics, s: &str, r: RectangleF, size: f32, newest: bool| {
        if newest {
            g.fill_path(&solid(Color::with_alpha(60, p.accent)), &round(r, r.height * 0.25));
            g.fill_rectangle(&solid(p.accent), rr(r.x, r.y + r.height * 0.15, 4.0 * p.k, r.height * 0.7));
        }
        tx(g, s, if newest { SEMI } else { REG }, size, if newest { p.ink } else { p.faint }, rr(r.x + 14.0 * p.k, r.y, r.width - 20.0 * p.k, r.height), Near, Center, 1.0);
    };
    if inner.height < 70.0 * p.k {
        // One row: the game, then the newest event.
        let gw = inner.width * 0.42;
        tx(g, &game, BOLD, (30.0 * p.u).min(inner.height * 0.7), p.ink, rr(inner.x, inner.y, gw, inner.height), Near, Center, NARROW);
        let ev = d.events.first().cloned().unwrap_or(trainer);
        if !ev.is_empty() { toast(g, &ev, rr(inner.x + gw + 12.0 * p.k, inner.y, inner.width - gw - 12.0 * p.k, inner.height), (20.0 * p.u).min(inner.height * 0.5), !d.events.is_empty()); }
        return;
    }
    let head = (40.0 * p.u).min(inner.height * 0.4);
    tx(g, &trainer, BOLD, 14.0 * p.u, p.accent, rr(inner.x, inner.y, inner.width, head * 0.42), Near, Center, 1.0);
    tx(g, &game, BOLD, (32.0 * p.u).min(head * 0.9), p.ink, rr(inner.x, inner.y + head * 0.36, inner.width, head * 0.8), Near, Center, NARROW);
    let mut y = inner.y + head * 1.22 + 6.0 * p.k;
    if d.events.is_empty() {
        tx(g, "Catches, badges and level ups show here.", REG, 17.0 * p.u, p.faint, rr(inner.x, y, inner.width, 30.0 * p.u), Near, Center, 1.0);
        return;
    }
    for (i, e) in d.events.iter().enumerate() {
        let lh = if i == 0 { 40.0 * p.u } else { 28.0 * p.u };
        if y + lh > inner.bottom() + 1.0 { break; }
        toast(g, e, rr(inner.x, y, inner.width, lh), if i == 0 { 20.0 * p.u } else { 16.0 * p.u }, i == 0);
        y += lh + 4.0 * p.k;
    }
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

enum Msg { Save(Option<PathBuf>), Read(Option<(ov::SaveRead, Option<nm_core::saves::DexGame>)>) }

/// The overlay of one game session.
pub struct Run {
    game_id: String,
    game: nm_core::game_entry::GameEntry,
    theme: Theme,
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
            std::thread::spawn(move || { let _ = names(); let _ = tx.send(Msg::Save(ov::live_save_file(&gg))); });
            let data = Data { game: g.title.clone(), game_id: g.id.clone(), console: g.console.clone().unwrap_or_default(), playing: true, ..Data::default() };
            self.jobs.overlay.run = Some(Run { game_id: g.id.clone(), game: g.clone(), theme: crate::pages::theme_of(&g), started: Instant::now(), data, save: None, seen: None, rx: Some(rx), checked: None, written: String::new(), arrived: 0, waiting: false });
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
                    let g = r.game.clone();
                    std::thread::spawn(move || { let _ = names(); let _ = tx.send(Msg::Read(ov::read_live(&g, &f, &ov::work_folder()))); });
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
    let layout = Layouts::load().for_console(&r.data.console).clone();
    let arrived = crate::sprites::ARRIVED.load(std::sync::atomic::Ordering::SeqCst);
    let key = format!("{}{}", ov::to_json(&r.data, &layout.name), layout.to_json());
    if key == r.written && !(r.waiting && arrived != r.arrived) { return; }
    r.arrived = arrived;
    let dir = ov::folder();
    let _ = ov::write_files(&dir, &r.data, &layout, &|m| crate::sprites::cached(&m.sprite_key()));
    // A Nuzlocke run's counts, graveyard and encounters, for OBS text sources (empty without a run).
    for (name, text) in nm_core::runs::overlay_files(&r.game_id) { let _ = ov::write_if_changed(&dir.join(name), text.as_bytes()); }
    let (bmp, mut waiting) = render(&layout, &r.data, &r.theme, (layout.width, layout.height), None, false);
    let tmp = dir.join("overlay.png.part");
    if bmp.save_png(&tmp).is_ok() && std::fs::rename(&tmp, dir.join("overlay.png")).is_err() {
        let _ = std::fs::copy(&tmp, dir.join("overlay.png"));
        let _ = std::fs::remove_file(&tmp);
    }
    let _ = ov::write_panels(&dir, &layout, &mut |pn| {
        let (b, w) = render_panel(&layout, &r.data, &r.theme, &pn.kind)?;
        waiting |= w;
        Some((b.encode_png().ok()?, b.width, b.height))
    });
    r.waiting = waiting;
    r.written = key;
}

// ---------- the pages ----------
fn preview_of(l: &Layout, mark: Option<&str>) -> Arc<Bitmap> {
    let d = preview_data();
    let th = crate::pages::launch_theme().unwrap_or_else(|| Theme::make("#D6302B", "#8E1712", "#F2665C", Some("plain")));
    let w = 960;
    Arc::new(render(l, &d, &th, (w, w * l.height / l.width.max(1)), mark, true).0)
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
        if !on { nm_core::report::count("stream.overlay.on"); }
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
    p.items.push(Item::new(&format!("Layout: {}", l.name), "", true).icon('\u{E8A9}').info(&format!("{} saved layout{}. Select to use and change the next one; the overlay switches at once.", n, if n == 1 { "" } else { "s" }))
        .run(|l| edit(l, |ls| ls.current = (ls.current + 1) % ls.all.len(), overlay_page)));
    let shown = l.panels.iter().filter(|x| x.show).count();
    p.items.push(Item::new(&format!("Panels: {} of {}", shown, l.panels.len()), "", true).icon('\u{E8A1}').info("Show or hide each part, and set where it goes, its size and what's drawn on top.").run(|l| l.push_with(panels_page)));
    let (theme, shape) = (l.theme.clone(), l.shape.clone());
    p.items.push(Item::new(&format!("Theme: {}", name_in(&ov::THEMES, &theme.as_str())), "", true).icon('\u{E790}').info("Game's look: the running game's colors, with a pattern in the spirit of its menus. Plain dark: your panel and text colors. Select for the next one.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::THEMES, &theme.as_str()); ls.cur_mut().theme = ov::THEMES[i].1.into(); }, overlay_page)));
    p.items.push(Item::new(&format!("Background: {}", if l.backdrop { "On" } else { "Off" }), "", true).icon('\u{E7F4}').info("On: the theme fills the screen around the game screen and webcam, which stay see-through. Off: only the panels are drawn.")
        .run(|l| edit(l, |ls| { let c = ls.cur_mut(); c.backdrop = !c.backdrop; }, overlay_page)));
    p.items.push(Item::new(&format!("Game screen: {}", name_in(&ov::SHAPES, &shape.as_str())), "", true).icon('\u{E740}').info("The game screen's shape, fitted into its box. Auto follows the console of the game you play. Select for the next one.")
        .run(move |l| edit(l, |ls| { let i = cycle(&ov::SHAPES, &shape.as_str()); ls.cur_mut().shape = ov::SHAPES[i].1.into(); }, overlay_page)));
    p.items.push(Item::new(&format!("DS and 3DS: {}", if ls.dual.is_empty() { "Same layout" } else { ls.dual.as_str() }), "", true).icon('\u{E8A9}').info("The layout used while a DS or 3DS game runs, with room for both screens. Select for the next one.")
        .run(|l| edit(l, Layouts::next_dual, overlay_page)));
    p.items.push(Item::new(&format!("Colors: {}", name_in(&ov::PANEL_COLORS, &l.panel.as_str())), "", true).icon('\u{E790}').info("Panel and text colors for the Plain dark theme, the accent color, how see-through the overlay is, and the text size.").run(|l| l.push_with(style_page)));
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
    p.items.push(Item::new("Open the overlay folder", "", true).icon('\u{E8B7}').info(&format!("{}\n\noverlay.png is the whole layout, see-through where nothing is drawn. overlay.html shows it and picks up each change.\n\nThe panels folder has each shown panel on its own, to place and size as its own OBS source: party.png and party.html, badges.png and badges.html, and so on. Each panel's page in Panels gives its size.\n\nThere's a text file for each value, and party-1.png to party-6.png.", dir.display())).run(move |l| {
        let _ = std::fs::create_dir_all(&dir);
        l.effects.push(crate::input::Effect::OpenFolder(dir.to_string_lossy().into_owned()));
    }));
    p.items.push(Item::new("How to show it in OBS", "", true).icon('\u{E946}').info("Steps for adding the overlay to OBS.").run(|l| l.show_text("Show it in OBS", OBS_STEPS)));
    p
}
pub const OBS_STEPS: &str = "1. Turn on Streamer overlay in Settings, then play a game. The files appear in the overlay folder (Open the overlay folder).\n\n2. The whole layout as one source: in OBS, add a Browser source, check Local file, and choose overlay.html. Set its width and height to the size on the Streamer overlay page.\n\nOr add an Image source and choose overlay.png.\n\nPut it above your game capture and webcam, and place those in the see-through boxes: the game screen box takes the shape set on the Streamer overlay page.\n\n3. Or each panel as its own source, placed and sized as you like: in the panels folder inside the overlay folder, add a Browser source for each panel you want (party.html, badges.html, ...), check Local file, and set its width and height to the size on that panel's page in Panels. An Image source with the panel's .png works too.\n\nThe Game screen, Second screen and Webcam panels are frames, see-through inside: put them above your game capture or webcam.\n\n4. To build your own design instead, use Text sources that read game.txt, party.txt, badges.txt and the others, and Image sources for party-1.png to party-6.png.\n\nThe party, badges and Pokedex change after each save in the game. Play time counts this session as you play. Nothing is sent anywhere: the overlay is only files on this PC.";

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

fn slider(name: &str, v: f32, kind: &str, what: char) -> Item {
    let k = kind.to_string();
    let k2 = kind.to_string();
    let mut it = Item::new(name, "", true).icon('\u{E740}')
        .info("Left and right change it by 5. Select to add 5.")
        .run(move |l| { let (k, ka) = (k.clone(), k.clone()); edit(l, move |ls| if let Some(pn) = ls.cur_mut().panel_mut(&k) { let before = pn.clone(); ov::nudge(pn, what, 5); if *pn == before { ov::nudge(pn, what, -100); } }, move |c| panel_page(c, &ka)); })
        .slide(move |l, step| { let (k, ka) = (k2.clone(), k2.clone()); edit(l, move |ls| if let Some(pn) = ls.cur_mut().panel_mut(&k) { ov::nudge(pn, what, step) }, move |c| panel_page(c, &ka)); });
    it.is_slider = true;
    it.slider = v.round() as i32;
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
    let (_, _, pw, ph) = panel_box(&l, &pn);
    p.items.push(Item::new(&format!("Show: {}", if pn.show { "On" } else { "Off" }), "", true).icon('\u{E7B3}')
        .info(&format!("Whether this part is on the overlay.\n\nOn its own it's {k}.png and {k}.html in the panels folder, {} x {} pixels: give its OBS source that size.", pw, ph, k = kind))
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
    fn red() -> Theme { Theme::make("#D6302B", "#8E1712", "#F2665C", Some("plain")) }
    /// End to end on save copies. NATIVEMONS_TEST_OVERLAY_SAVES: "game id|console|title|save file" entries split by ";"
    /// (mon-bridge set in NATIVEMONS_STATE's nativemons.cfg). Each is read as the overlay reads it, then drawn in
    /// every layout and theme into NATIVEMONS_TEST_OVERLAY_OUT.
    #[test]
    fn reads_saves_into_pictures() {
        let (Ok(saves), Ok(out)) = (std::env::var("NATIVEMONS_TEST_OVERLAY_SAVES"), std::env::var("NATIVEMONS_TEST_OVERLAY_OUT")) else { eprintln!("skipped: no saves given"); return };
        nm_core::config::load();
        let out = PathBuf::from(out);
        let n = names();
        let games: Vec<GameEntryLite> = saves.split(';').filter(|x| !x.trim().is_empty()).map(|x| { let f: Vec<&str> = x.split('|').collect(); GameEntryLite { id: f[0].into(), console: f[1].into(), title: f[2].into(), file: f[3].into() } }).collect();
        let lib: serde_json::Value = serde_json::from_str(std::fs::read_to_string(nm_core::config::games_file()).unwrap_or_default().trim_start_matches('\u{feff}')).unwrap_or_default();
        let theme_of = |id: &str| lib.as_array().and_then(|a| a.iter().find(|g| g["id"] == id)).and_then(|g| {
            let c: Vec<&str> = g["colors"].as_array()?.iter().filter_map(|x| x.as_str()).collect();
            Some(Theme::make(c.first()?, c.get(1)?, c.get(2)?, g["finish"].as_str()))
        }).unwrap_or_else(red);
        for gm in &games {
            let (read, dex) = ov::read_save(std::path::Path::new(&gm.file), &out.join("work")).expect("the save reads");
            assert!(!out.join("work").read_dir().unwrap().any(|_| true), "the copy is deleted");
            let mut d = Data { game: gm.title.clone(), game_id: gm.id.clone(), console: gm.console.clone(), playing: true, session: 83, ..Data::default() };
            d.apply(&read, dex.as_ref(), &|s| n.ids.get(&ov::name_key(s)).copied().unwrap_or(0), &|i| n.names.get(&i).cloned().unwrap_or_default());
            d.events = vec![format!("{} reached level {}", d.party.first().map_or("", |m| m.shown_name()), d.party.first().map_or(0, |m| m.level)), "Badge earned".into(), "Caught a new Pokemon".into()];
            eprintln!("{}: {:?}", gm.id, read);
            let th = theme_of(&gm.id);
            for (name, l) in [("A-bottom-bar", Layout::bottom_bar()), ("B-side-column", Layout::side_column()), ("C-dual-screen", Layout::dual_screen())] {
                for theme in ["game", "dark"] {
                    let l = Layout { theme: theme.into(), ..l.clone() };
                    let (b, _) = render(&l, &d, &th, (l.width, l.height), None, false);
                    b.save_png(&out.join(format!("{}-{}-{}.png", gm.id, name, theme))).unwrap();
                }
            }
            ov::write_files(&out.join(format!("files-{}", gm.id)), &d, &Layout::bottom_bar(), &|m| crate::sprites::cached(&m.sprite_key())).unwrap();
        }
    }
    struct GameEntryLite { id: String, console: String, title: String, file: String }
    #[test]
    fn render_keeps_the_game_see_through() {
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped: NATIVEMONS_FONTS_DIR not set"); return; }
        // No sprites asked for (dex numbers 0), so nothing is fetched.
        let mut d = Data::sample();
        for m in d.party.iter_mut() { m.id = 0; }
        let l = Layout::bottom_bar();
        let (b, waiting) = render(&l, &d, &red(), (480, 270), Some("trainer"), false);
        assert!(!waiting);
        assert_eq!((b.width, b.height), (480, 270));
        let game = holes(&l, &d, 480.0, 270.0)[0].1;
        let a = |x: f32, y: f32| b.data[(y as i32 * 480 + x as i32) as usize] >> 24;
        assert_eq!(a(game.x + game.width / 2.0, game.y + game.height / 2.0), 0, "the game shows through");
        assert_eq!(a(2.0, 268.0), 255, "the background around it");
        // A layout without the background: nothing but the panels.
        let plain = Layout { backdrop: false, ..l.clone() };
        let (b, _) = render(&plain, &d, &red(), (480, 270), None, false);
        assert_eq!(b.data[(268 * 480 + 2) as usize] >> 24, 0);
        // The game screen keeps its shape: a Game Boy screen is 10:9 inside its box.
        let gb = Data { console: "Game Boy".into(), ..d.clone() };
        let r = holes(&l, &gb, 1920.0, 1080.0)[0].1;
        assert!((r.width / r.height - 10.0 / 9.0).abs() < 0.01 && (r.height - 900.0).abs() < 0.5, "{:?}", r);
    }
    #[test]
    fn panels_draw_on_their_own() {
        let l = Layout { width: 960, height: 540, backdrop: false, ..Layout::bottom_bar() };
        // The box: the panel's pixels with room around it, more for the party's sprites.
        let bx = |kind: &str| panel_box(&l, l.panel(kind).unwrap());
        let (bx0, by0, bw, bh) = bx("badges");
        assert!((617..=618).contains(&bx0) && (195..=196).contains(&by0) && bx0 + bw >= 954 && by0 + bh >= 284 && bw <= 338 && bh <= 90, "624,202.5 324x75 plus 6: {:?}", bx("badges"));
        let (_, py, _, ph) = bx("party");
        assert!(py <= 470 - 9 && ph >= 58 + 18, "{} {}", py, ph);
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped drawing: NATIVEMONS_FONTS_DIR not set"); return; }
        let mut d = Data::sample();
        for m in d.party.iter_mut() { m.id = 0; }
        let (whole, _) = render(&l, &d, &red(), (960, 540), None, false);
        let (x0, y0, w, h) = bx("badges");
        let (b, waiting) = render_panel(&l, &d, &red(), "badges").unwrap();
        assert!(!waiting);
        assert_eq!((b.width, b.height), (w, h));
        // As in the whole layout inside its own box (the margin can hold a neighbor), up to gradient rounding of 1.
        let mut worst = 0;
        for y in (203 - y0)..(277 - y0) { for x in (624 - x0)..(948 - x0) {
            let (a, c) = (b.data[(y * w + x) as usize], whole.data[((y + y0) * 960 + x + x0) as usize]);
            worst = (0..4).map(|i| ((a >> (i * 8)) as u8 as i32 - (c >> (i * 8)) as u8 as i32).abs()).fold(worst, i32::max);
        } }
        assert!(worst <= 1, "{}", worst);
        assert_eq!(b.data[0] >> 24, 0);
        // A cut-out: its frame, see-through inside.
        let (_, _, w, h) = bx("cam");
        let (b, _) = render_panel(&l, &d, &red(), "cam").unwrap();
        assert_eq!((b.width, b.height), (w, h));
        assert_eq!(b.data[((h / 2) * w + w / 2) as usize] >> 24, 0);
        assert!((0..h).any(|y| b.data[(y * w + 5) as usize] >> 24 > 0), "the frame, just outside the hole's left edge");
        assert_eq!((0..h).filter(|y| b.data[(y * w) as usize] >> 24 > 0).count(), 0, "nothing cut off at the picture's edge");
        assert!(render_panel(&l, &d, &red(), "radio").is_none());
    }
}
