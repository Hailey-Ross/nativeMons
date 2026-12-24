//! The Pokedex over a running game (Settings: "Pokedex while you play"): the running game's own list, and for one
//! Pokemon that game's weaknesses, evolutions and where to catch it. It lives in the guide overlay's window.

use crate::art::*;
use crate::dex::GameAnswer;
use crate::hooks::{TestHooks, UiFont};
use crate::input::{A, B, DOWN, LB, LEFT, RB, RIGHT, UP};
use nm_draw::text::{Font, StringAlignment::{Center, Near}, StringFormat};
use nm_draw::*;
use std::rc::Rc;

#[derive(Debug, PartialEq, Eq)]
pub enum DexOut { Stay, Redraw, Back }

pub struct DexRow { pub id: i32, pub name: String, pub seen: bool, pub caught: bool, pub types: Vec<String>, pub answer: Option<Rc<GameAnswer>> }

pub struct DexOverlay {
    /// "Pokemon Red" and "Red".
    pub title: String,
    pub short: String,
    pub accent: Color,
    pub rows: Vec<DexRow>,
    /// No save read for this game yet: every entry shows and opens.
    pub all: bool,
    /// Settings' "Pokedex hints": Pokemon not met yet show their names and where to catch them too.
    pub hints: bool,
    pub sel: usize,
    top: usize,
    pub entry: bool,
    pub scroll: f32,
    max_scroll: f32,
    hits: Vec<(RectangleF, usize)>,
    pub spinning: bool,
}

impl DexOverlay {
    pub fn new(title: &str, short: &str, accent: Color, rows: Vec<DexRow>, all: bool) -> DexOverlay {
        let sel = rows.iter().position(|r| r.seen || all).unwrap_or(0);
        DexOverlay { title: title.into(), short: short.into(), accent, rows, all, sel, top: 0, entry: false, scroll: 0.0, max_scroll: 0.0, hits: Vec::new(), spinning: false, hints: false }
    }
    /// After a draw has measured the entry: scroll to <s> pixels, within its length.
    pub fn set_scroll(&mut self, s: f32) { self.scroll = s.clamp(0.0, self.max_scroll); }
    fn opens(&self, i: usize) -> bool { self.rows.get(i).is_some_and(|r| self.shown(r)) }
    fn shown(&self, r: &DexRow) -> bool { r.seen || self.all || self.hints }

    /// The controller's newly pressed buttons.
    pub fn pressed(&mut self, b: u16) -> DexOut {
        if b & UP != 0 { self.step(-1) } else if b & DOWN != 0 { self.step(1) }
        else if b & (LB | LEFT) != 0 { self.step(-10) } else if b & (RB | RIGHT) != 0 { self.step(10) }
        else if b & A != 0 { self.ok() } else if b & B != 0 { self.back() } else { DexOut::Stay }
    }
    /// A key (Windows virtual key): arrows, Page Up/Down, Enter, Escape/Backspace, and letters jump to a name.
    pub fn key_vk(&mut self, vk: u32) -> DexOut {
        match vk {
            0x26 => self.step(-1), 0x28 => self.step(1), 0x25 | 0x21 => self.step(-10), 0x27 | 0x22 => self.step(10),
            0x0D | 0x20 => self.ok(), 0x1B | 0x08 => self.back(),
            0x41..=0x5A if !self.entry => self.jump_to_letter(char::from_u32(vk).unwrap_or('A')),
            _ => DexOut::Stay,
        }
    }
    pub fn wheel(&mut self, delta: i32) -> DexOut { self.step(if delta > 0 { -3 } else { 3 }) }
    pub fn mouse_move(&mut self, x: f32, y: f32) -> DexOut {
        if self.entry { return DexOut::Stay; }
        match self.hits.iter().find(|(r, _)| r.contains(PointF::new(x, y))) { Some(&(_, i)) if i != self.sel => { self.sel = i; DexOut::Redraw } _ => DexOut::Stay }
    }
    pub fn click(&mut self, x: f32, y: f32, right: bool) -> DexOut {
        if right { return self.back(); }
        if self.entry { return DexOut::Stay; }
        match self.hits.iter().find(|(r, _)| r.contains(PointF::new(x, y))) { Some(&(_, i)) => { self.sel = i; self.ok() } None => DexOut::Stay }
    }
    fn step(&mut self, n: i32) -> DexOut {
        if self.entry {
            let s = (self.scroll + n.signum() as f32 * 120.0 * (n.abs() as f32).sqrt()).clamp(0.0, self.max_scroll);
            if s == self.scroll { return DexOut::Stay; }
            self.scroll = s;
            return DexOut::Redraw;
        }
        if self.rows.is_empty() { return DexOut::Stay; }
        let to = (self.sel as i32 + n).clamp(0, self.rows.len() as i32 - 1) as usize;
        if to == self.sel { return DexOut::Stay; }
        self.sel = to;
        DexOut::Redraw
    }
    fn ok(&mut self) -> DexOut {
        if self.entry || !self.opens(self.sel) { return DexOut::Stay; }
        self.entry = true;
        self.scroll = 0.0;
        DexOut::Redraw
    }
    fn back(&mut self) -> DexOut {
        if self.entry { self.entry = false; return DexOut::Redraw; }
        DexOut::Back
    }
    fn jump_to_letter(&mut self, c: char) -> DexOut {
        let n = self.rows.len();
        let hit = (1..=n).map(|k| (self.sel + k) % n).find(|&i| self.shown(&self.rows[i]) && self.rows[i].name.chars().next().is_some_and(|f| f.eq_ignore_ascii_case(&c)));
        match hit { Some(i) if i != self.sel => { self.sel = i; DexOut::Redraw } _ => DexOut::Stay }
    }

    pub fn draw(&mut self, hooks: &mut TestHooks, g: &mut Graphics, size: (i32, i32), t: f32) {
        self.spinning = false;
        let (sw, sh) = (size.0 as f32, size.1 as f32);
        g.fill_rectangle(&solid(Color::rgb(10, 12, 18)), RectangleF::new(0.0, 0.0, sw, sh));
        let u = (sw / 1920.0).min(sh / 1080.0).max(0.4);
        let m = 40.0 * u;
        let f = Fonts::new(u);
        let hint_h = f.small.height() as f32 * 2.4;
        let card = RectangleF::new(m * 2.0, m, sw - m * 4.0, sh - m - hint_h);
        let cr = round(card, 36.0 * u);
        g.fill_path(&solid(PHONE_BG), &cr);
        g.draw_path(&Pen::new(Color::with_alpha(160, self.accent), 2.0), &cr);
        let pad = 34.0 * u;
        let (x, w) = (card.x + pad, card.width - 2.0 * pad);
        let mut y = card.y + pad * 0.9;
        put(hooks, g, "POKEDEX", &f.label, PHONE_SUB, RectangleF::new(x, y, w, f.label.height() as f32 * 1.3), Near, Near);
        y += f.label.height() as f32 * 1.3;
        let row = if self.entry { self.rows.get(self.sel) } else { None };
        let head = match row { Some(r) => format!("#{:03} {}", r.id, if self.shown(r) { r.name.as_str() } else { "----------" }), None => self.title.clone() };
        let th = f.title.height() as f32 * 1.25;
        put(hooks, g, &head, &f.title, PHONE_TEXT, RectangleF::new(x, y, w * 0.7, th), Near, Near);
        let pill = if self.entry { format!("In {}", self.title) } else {
            let (s, c) = (self.rows.iter().filter(|r| r.seen).count(), self.rows.iter().filter(|r| r.caught).count());
            if self.all { "No save read yet".into() } else { format!("Seen {}  \u{b7}  Caught {}", s, c) }
        };
        let pw = g.measure_string(&pill, &f.bold).width + 40.0 * u;
        let ph = f.bold.height() as f32 * 1.6;
        let pr = RectangleF::new(card.right() - pad - pw, card.y + pad * 0.9, pw, ph);
        g.fill_path(&solid(self.accent), &round(pr, ph / 2.0));
        put(hooks, g, &pill, &f.bold, Color::WHITE, pr, Center, Center);
        y += th + pad * 0.5;
        let body = RectangleF::new(x, y, w, card.bottom() - pad - y);
        if self.entry { self.draw_entry(hooks, g, body, &f, u, t); } else { self.draw_list(hooks, g, body, &f, u, t); }
        let hint = if self.entry { "B  back to the list      Up / Down  scroll      F3 or L3 + R3  back to the game" }
            else { "A  open      B  back      LB / RB  jump 10      Letters  jump to a name      F3 or L3 + R3  back to the game" };
        put(hooks, g, hint, &f.small, Color::from_argb(150, 255, 255, 255), RectangleF::new(0.0, card.bottom(), sw, hint_h), Center, Center);
    }

    fn draw_list(&mut self, hooks: &mut TestHooks, g: &mut Graphics, body: RectangleF, f: &Fonts, u: f32, t: f32) {
        self.hits.clear();
        let gap = 12.0 * u;
        let lw = body.width * 0.54;
        let row_h = 62.0 * u;
        let fit = (((body.height + gap) / (row_h + gap)).floor() as usize).max(1);
        if self.sel < self.top { self.top = self.sel; }
        if self.sel >= self.top + fit { self.top = self.sel + 1 - fit; }
        self.top = self.top.min(self.rows.len().saturating_sub(fit));
        let mut y = body.y;
        for i in self.top..(self.top + fit).min(self.rows.len()) {
            let r = &self.rows[i];
            let rr = RectangleF::new(body.x, y, lw, row_h);
            let on = i == self.sel;
            g.fill_path(&solid(if on { blend(self.accent, PHONE_ROW, 0.18) } else { PHONE_ROW }), &round(rr, row_h / 2.0));
            let shown = self.shown(r);
            ball(g, rr.x + row_h * 0.5, rr.y + row_h / 2.0, row_h * 0.38, r.caught, shown);
            let col = if shown { PHONE_TEXT } else { Color::rgb(160, 160, 166) };
            let tx = rr.x + row_h * 0.95;
            let nw = g.measure_string("No.000", &f.row_bold).width + 18.0 * u;
            put(hooks, g, &format!("No.{:03}", r.id), &f.row_bold, col, RectangleF::new(tx, rr.y, nw, row_h), Near, Center);
            put(hooks, g, if shown { &r.name } else { "----------" }, &f.row, col, RectangleF::new(tx + nw, rr.y, lw - nw - row_h * 2.2, row_h), Near, Center);
            if shown { self.spinning |= sprite(g, &r.id.to_string(), RectangleF::new(rr.right() - row_h * 1.3, rr.y, row_h, row_h), t); }
            self.hits.push((rr, i));
            y += row_h + gap;
        }
        // The list's place in the game's whole dex.
        let track = RectangleF::new(body.x + lw + 10.0 * u, body.y, 6.0 * u, body.height);
        if self.rows.len() > fit {
            let hh = (track.height * fit as f32 / self.rows.len() as f32).max(30.0 * u);
            let ty = track.y + (track.height - hh) * self.top as f32 / (self.rows.len() - fit) as f32;
            g.fill_path(&solid(Color::rgb(190, 190, 198)), &round(RectangleF::new(track.x, ty, track.width, hh), track.width / 2.0));
        }
        // The chosen one, larger.
        let Some(r) = self.rows.get(self.sel) else { return };
        let px = track.right() + 26.0 * u;
        let pr = RectangleF::new(px, body.y, body.right() - px, body.height);
        g.fill_path(&solid(PHONE_ROW), &round(pr, 30.0 * u));
        let shown = self.shown(r);
        let ban = RectangleF::new(pr.x, pr.y, pr.width, pr.height * 0.44);
        let st = g.save();
        g.set_clip_path(&round(pr, 30.0 * u));
        g.fill_rectangle(&solid(self.accent), ban);
        g.draw_ellipse(&Pen::new(Color::from_argb(60, 255, 255, 255), 3.0 * u), RectangleF::new(ban.right() - ban.height * 0.9, ban.y - ban.height * 0.15, ban.height, ban.height));
        g.restore(st);
        if shown { let s = ban.height * 0.8; self.spinning |= sprite(g, &r.id.to_string(), RectangleF::new(ban.x + (ban.width - s) / 2.0, ban.y + ban.height * 0.1, s, s), t); }
        let ix = pr.x + 40.0 * u;
        let iw = pr.width - 80.0 * u;
        let mut y = ban.bottom() + 30.0 * u;
        put(hooks, g, &format!("No.{:03} {}", r.id, if shown { r.name.as_str() } else { "----------" }), &f.big, PHONE_TEXT, RectangleF::new(ix, y, iw, f.big.height() as f32 * 1.3), Near, Near);
        y += f.big.height() as f32 * 1.5;
        if shown { y = chips(hooks, g, &r.types, f, ix, y, u) + 24.0 * u; }
        let what = if self.all { format!("No save read for {} yet, so every Pokemon shows. Press A for its weaknesses, evolution and where to catch it in {}.", self.short, self.short) }
            else if r.caught { format!("Caught in {}. Press A for its weaknesses, evolution and where to catch it in {}.", self.short, self.short) }
            else if r.seen { format!("Seen in {}, not caught yet. Press A for its weaknesses, evolution and where to catch it.", self.short) }
            else if self.hints { format!("Not met yet in {}. Press A for where to catch it.", self.short) }
            else { format!("Not met yet in {}. Its name shows once you've seen it.", self.short) };
        put_wrap(hooks, g, &what, &f.body, PHONE_SUB, RectangleF::new(ix, y, iw, pr.bottom() - y - 20.0 * u));
    }

    fn draw_entry(&mut self, hooks: &mut TestHooks, g: &mut Graphics, body: RectangleF, f: &Fonts, u: f32, t: f32) {
        let Some(r) = self.rows.get(self.sel) else { return };
        let gap = 20.0 * u;
        // Left: the picture, its types and whether it's caught.
        let lw = body.width * 0.36;
        let lr = RectangleF::new(body.x, body.y, lw, body.height.min(lw * 1.25));
        g.fill_path(&solid(PHONE_ROW), &round(lr, 30.0 * u));
        let s = lw * 0.62;
        self.spinning |= sprite(g, &r.id.to_string(), RectangleF::new(lr.x + (lw - s) / 2.0, lr.y + 20.0 * u, s, s), t);
        let mut y = lr.y + s + 40.0 * u;
        let ix = lr.x + 30.0 * u;
        y = chips(hooks, g, &r.types, f, ix, y, u) + 20.0 * u;
        let status = if r.caught { format!("Caught in {}.", self.short) } else if r.seen { format!("Seen in {}, not caught yet.", self.short) } else { format!("Not in your {} Pokedex yet.", self.short) };
        put_wrap(hooks, g, &status, &f.body, PHONE_SUB, RectangleF::new(ix, y, lw - 60.0 * u, lr.bottom() - y));
        // Right: the cards, scrolled as one column.
        let rx = lr.right() + gap;
        let col = RectangleF::new(rx, body.y, body.right() - rx, body.height);
        let cards = cards_of(r.answer.as_deref(), &self.short);
        let st = g.save();
        g.set_clip_rect(col);
        let mut y = col.y - self.scroll;
        let label_w = col.width * 0.34;
        for (head, lines) in &cards {
            let inner = col.width - 60.0 * u;
            let mut h = 24.0 * u + f.small.height() as f32 * 1.6;
            for (a, b) in lines { h += row_height(g, f, a, b, label_w, inner) + 8.0 * u; }
            h += 18.0 * u;
            let cr = RectangleF::new(col.x, y, col.width, h);
            g.fill_path(&solid(PHONE_ROW), &round(cr, 26.0 * u));
            let mut cy = y + 24.0 * u;
            put(hooks, g, head, &f.small, PHONE_SUB, RectangleF::new(col.x + 30.0 * u, cy, inner, f.small.height() as f32 * 1.4), Near, Near);
            cy += f.small.height() as f32 * 1.6;
            for (a, b) in lines {
                let rh = row_height(g, f, a, b, label_w, inner);
                if b.is_empty() { put_wrap(hooks, g, a, &f.body, PHONE_TEXT, RectangleF::new(col.x + 30.0 * u, cy, inner, rh)); }
                else {
                    put_wrap(hooks, g, a, &f.bold, PHONE_TEXT, RectangleF::new(col.x + 30.0 * u, cy, label_w - 20.0 * u, rh));
                    put_wrap(hooks, g, b, &f.body, PHONE_TEXT, RectangleF::new(col.x + 30.0 * u + label_w, cy, inner - label_w, rh));
                }
                cy += rh + 8.0 * u;
            }
            y += h + gap;
        }
        g.restore(st);
        self.max_scroll = (y + self.scroll - gap - col.bottom()).max(0.0);
        if self.scroll > self.max_scroll { self.scroll = self.max_scroll; }
    }

}

/// A Pokemon's sprite from the launcher's cache, or a turning ball while it's on its way (then true).
fn sprite(g: &mut Graphics, key: &str, r: RectangleF, t: f32) -> bool {
    if let Some(sp) = crate::sprites::get(key) { draw_sprite(g, &sp, r); return false; }
    if crate::sprites::loading(Some(key)) { spinning_ball(g, r.x + r.width / 2.0, r.y + r.height / 2.0, r.height * 0.4, t, false); return true; }
    false
}

/// The three cards' headings and rows (label, text; an empty text is a plain line).
pub fn cards_of(a: Option<&GameAnswer>, short: &str) -> Vec<(String, Vec<(String, String)>)> {
    let Some(a) = a else { return vec![(format!("In {}", short), vec![(format!("This Pokemon isn't in {}.", short), String::new())])] };
    let mut out = Vec::new();
    let weak: Vec<(String, String)> = a.weak.iter().map(|(m, ts)| (match m { 400 => "4x damage", 200 => "2x damage", 50 => "1/2 damage", 25 => "1/4 damage", 0 => "No damage", _ => "Damage" }.to_string(), ts.join(", "))).collect();
    out.push((format!("Weaknesses and resistances in {}", a.title), if weak.is_empty() { vec![("Every type does normal damage.".into(), String::new())] } else { weak }));
    let line: Vec<(String, String)> = if a.line.len() <= 1 { vec![("It doesn't evolve in this game.".into(), String::new())] } else {
        a.line.iter().map(|(n, how, me)| (if *me { format!("{} (this one)", n) } else { n.clone() }, match how { Some(h) if h.is_empty() => "First form".into(), Some(h) => h.clone(), None => "Can't evolve in this game".into() })).collect()
    };
    out.push((format!("Evolution in {}", a.title), line));
    let wild: Vec<(String, String)> = if a.wild.is_empty() {
        vec![(match &a.evolve_from { Some(p) => format!("Not found in the wild in {}. Evolve it from {}.", a.title, p), None => format!("Not found in the wild in {}.", a.title) }, String::new())]
    } else { a.wild.iter().map(|e| (e.place.clone(), crate::dex::encounter_text(e))).collect() };
    out.push((format!("Where to catch it in {}", a.title), wild));
    out
}

struct Fonts { label: Font, title: Font, bold: Font, small: Font, row: Font, row_bold: Font, big: Font, body: Font, chip: Font }
impl Fonts {
    fn new(u: f32) -> Fonts {
        Fonts {
            label: UiFont::get("Segoe UI Semibold", 20.0 * u), title: UiFont::get("Segoe UI Semibold", 44.0 * u), bold: UiFont::get("Segoe UI Semibold", 22.0 * u),
            small: UiFont::get("Segoe UI", 21.0 * u), row: UiFont::get("Segoe UI", 30.0 * u), row_bold: UiFont::get("Segoe UI Semibold", 30.0 * u),
            big: UiFont::get("Segoe UI Semibold", 38.0 * u), body: UiFont::get("Segoe UI", 25.0 * u), chip: UiFont::get("Segoe UI Semibold", 21.0 * u),
        }
    }
}

fn put(hooks: &mut TestHooks, g: &mut Graphics, s: &str, f: &Font, c: Color, r: RectangleF, h: nm_draw::text::StringAlignment, v: nm_draw::text::StringAlignment) {
    let sf = StringFormat { alignment: h, line_alignment: v, no_wrap: true, line_limit: false, ellipsis: true };
    hooks.text(g, s, f, r, &sf);
    g.draw_string(s, f, c, r, &sf);
}
fn put_wrap(hooks: &mut TestHooks, g: &mut Graphics, s: &str, f: &Font, c: Color, r: RectangleF) {
    let sf = StringFormat { alignment: Near, line_alignment: Near, no_wrap: false, line_limit: false, ellipsis: false };
    hooks.text(g, s, f, r, &sf);
    g.draw_string(s, f, c, r, &sf);
}
fn row_height(g: &Graphics, f: &Fonts, a: &str, b: &str, label_w: f32, inner: f32) -> f32 {
    if b.is_empty() { return g.measure_string_w(a, &f.body, inner as i32).height; }
    g.measure_string_w(a, &f.bold, (label_w - 20.0) as i32).height.max(g.measure_string_w(b, &f.body, (inner - label_w) as i32).height)
}
/// Type chips in a row; returns the bottom.
fn chips(hooks: &mut TestHooks, g: &mut Graphics, types: &[String], f: &Fonts, x: f32, y: f32, u: f32) -> f32 {
    let h = f.chip.height() as f32 * 1.5;
    let mut cx = x;
    for ty in types {
        let w = g.measure_string(ty, &f.chip).width + 28.0 * u;
        let r = RectangleF::new(cx, y, w, h);
        g.fill_path(&solid(crate::dex::type_color(&ty.to_lowercase()).unwrap_or(PHONE_SUB)), &round(r, h / 2.0));
        put(hooks, g, ty, &f.chip, Color::WHITE, r, Center, Center);
        cx += w + 10.0 * u;
    }
    if types.is_empty() { y } else { y + h }
}
/// Caught: a ball; seen: an outline; not met: a faint outline.
fn ball(g: &mut Graphics, cx: f32, cy: f32, d: f32, caught: bool, seen: bool) {
    let r = RectangleF::new(cx - d / 2.0, cy - d / 2.0, d, d);
    if caught {
        g.fill_ellipse(&solid(Color::WHITE), r);
        g.fill_pie(&solid(Color::rgb(222, 56, 48)), r.x, r.y, r.width, r.height, 180.0, 180.0);
        g.draw_ellipse(&Pen::new(Color::rgb(40, 40, 46), d * 0.08), r);
        g.draw_line_f(&Pen::new(Color::rgb(40, 40, 46), d * 0.08), r.x, cy, r.right(), cy);
        g.fill_ellipse(&solid(Color::WHITE), RectangleF::new(cx - d * 0.16, cy - d * 0.16, d * 0.32, d * 0.32));
        g.draw_ellipse(&Pen::new(Color::rgb(40, 40, 46), d * 0.07), RectangleF::new(cx - d * 0.16, cy - d * 0.16, d * 0.32, d * 0.32));
    } else {
        g.draw_ellipse(&Pen::new(if seen { Color::rgb(150, 150, 158) } else { Color::rgb(208, 208, 214) }, d * 0.08), r);
    }
}
fn blend(a: Color, b: Color, k: f32) -> Color {
    let m = |x: u8, y: u8| (x as f32 * k + y as f32 * (1.0 - k)).round() as i32;
    Color::rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows(n: i32, seen: &[i32]) -> Vec<DexRow> {
        (1..=n).map(|id| DexRow { id, name: format!("{}mon{}", if id % 2 == 0 { "B" } else { "C" }, id), seen: seen.contains(&id), caught: false, types: Vec::new(), answer: None }).collect()
    }
    #[test]
    fn list_moves_opens_only_seen_and_backs_out() {
        let mut d = DexOverlay::new("Pokemon Red", "Red", Color::WHITE, rows(30, &[3, 14, 20]), false);
        assert_eq!(d.sel, 2, "starts on the first seen one");
        assert_eq!(d.pressed(RB), DexOut::Redraw);
        assert_eq!(d.sel, 12);
        assert_eq!(d.pressed(A), DexOut::Stay, "not met: doesn't open");
        assert_eq!(d.key_vk(0x28), DexOut::Redraw);
        assert_eq!(d.sel, 13);
        assert_eq!(d.key_vk(0x0D), DexOut::Redraw);
        assert!(d.entry);
        assert_eq!(d.pressed(B), DexOut::Redraw);
        assert!(!d.entry);
        assert_eq!(d.pressed(B), DexOut::Back);
        // Letters jump to the next shown name with that letter (unseen names stay hidden).
        assert_eq!(d.key_vk(b'B' as u32), DexOut::Redraw);
        assert_eq!(d.rows[d.sel].id, 20);
        assert_eq!(d.key_vk(b'C' as u32), DexOut::Redraw);
        assert_eq!(d.rows[d.sel].id, 3);
        // Ends clamp.
        assert_eq!(d.pressed(LB), DexOut::Redraw);
        assert_eq!(d.sel, 0);
        assert_eq!(d.pressed(UP), DexOut::Stay);
    }
    #[test]
    fn no_save_shows_everything() {
        let mut d = DexOverlay::new("Pokemon Gold", "Gold", Color::WHITE, rows(5, &[]), true);
        assert_eq!(d.sel, 0);
        assert_eq!(d.pressed(A), DexOut::Redraw);
        assert!(d.entry);
    }
    #[test]
    fn hints_open_pokemon_not_met_yet() {
        let mut d = DexOverlay::new("Pokemon Gold", "Gold", Color::WHITE, rows(5, &[3]), false);
        assert_eq!(d.sel, 2);
        d.sel = 0;
        let _ = d.pressed(A);
        assert!(!d.entry, "closed without hints");
        d.hints = true;
        let _ = d.pressed(A);
        assert!(d.entry, "opens with hints");
    }
    #[test]
    fn cards_read_the_answer() {
        use nm_core::dex_data::Encounter;
        let a = GameAnswer { title: "Red".into(), weak: vec![(200, vec!["Ground".into(), "Psychic".into()]), (0, vec!["Normal".into()])],
            line: vec![("Gastly".into(), Some(String::new()), false), ("Haunter".into(), Some("Level 25".into()), false), ("Gengar".into(), Some("Trade".into()), true)],
            wild: Vec::<Encounter>::new(), evolve_from: Some("Haunter".into()) };
        let c = cards_of(Some(&a), "Red");
        assert_eq!(c[0].1, vec![("2x damage".to_string(), "Ground, Psychic".to_string()), ("No damage".to_string(), "Normal".to_string())]);
        assert_eq!(c[1].1[0], ("Gastly".to_string(), "First form".to_string()));
        assert_eq!(c[1].1[2], ("Gengar (this one)".to_string(), "Trade".to_string()));
        assert_eq!(c[2].1[0].0, "Not found in the wild in Red. Evolve it from Haunter.");
        assert_eq!(cards_of(None, "Red")[0].1[0].0, "This Pokemon isn't in Red.");
    }
}
