//! MorphTowards: the phone grows into the tablet while Move Pokemon's boxes are open, and folds back after.
//! The window changes once per fold (Effect::SetBounds); in between only the drawn device (draw_x, draw_w) moves.

use crate::input::Effect;
use crate::launcher::Launcher;
use crate::art::solid;
use nm_draw::{Bitmap, Color, Graphics, RectangleF};

/// The morph's own state, and the window as the platform last reported it.
#[derive(Clone, Debug, Default)]
pub struct Morph {
    pub tablet_w: i32,
    pub tablet_last: f32,
    pub morph_centre: i32,
    pub draw_x: i32,
    pub draw_w: i32,
    /// The window: left, top, client width, client height (the platform keeps it current).
    pub window: (i32, i32, i32, i32),
    /// The screen's working area: left, top, width, height.
    pub area: (i32, i32, i32, i32),
    /// Rust only: folding, the tablet's last frame, under the Move tile while it fades in.
    pub shots: Shots,
    /// This morph goes back to the phone.
    pub folding: bool,
    /// Rust only: the Move app's tile, covering the morph both ways.
    pub cover: Cover,
    /// Frames to wait (the slow first ones of a new size or screen) before `then` starts.
    pub cover_wait: u8,
}

#[derive(Clone, Default)]
pub struct Shots(pub Option<std::sync::Arc<Bitmap>>);
impl std::fmt::Debug for Shots { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Shots({})", self.0.is_some()) } }

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Cover {
    #[default]
    None,
    /// Full, while the boxes load and the phone widens.
    Hold,
    /// Fading in over the tablet (since), before it folds.
    In(f32),
    /// Fading away (since), or waiting its frames first (f32::MAX).
    Out(f32),
    /// Shrinking back into the Move icon (since), or waiting first (f32::MAX).
    Shrink(f32),
}
const COVER_IN: f32 = 0.12;
const COVER_OUT: f32 = 0.25;
pub fn move_app() -> usize { crate::art::APP_NAMES.iter().position(|n| *n == "Move").unwrap_or(0) }

fn corner_radius(w: i32) -> f32 { w as f32 * 0.075 }

impl Launcher {
    fn morph_bounds(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.morph.window = (x, y, w, h);
        self.effects.push(Effect::SetBounds { x, y, w, h });
    }
    fn morph_region(&mut self, x: i32, w: i32, h: i32) { self.effects.push(Effect::SetRegion { x, w, h, radius: corner_radius(self.phone_w) }); }

    /// ApplyLayout: the Settings switch; the window becomes the other shape where it is, right away.
    pub fn apply_layout(&mut self, wide: bool) {
        let (ax, ay, aw, ah) = self.morph.area;
        let (w, h) = if wide && std::env::var("SteamDeck").as_deref() == Ok("1") { (aw, ah) }
            else if wide { (aw * 94 / 100, ah * 94 / 100) } else { let h = ah * 94 / 100; (h * 60 / 100, h) };
        self.morph.draw_x = 0;
        self.morph.draw_w = 0;
        self.wide_window = wide;
        if let Some(c) = self.ctx.as_mut() { c.wide_window = wide; }
        if wide { self.phone_w = h * 60 / 100; self.tablet_k = 1.0; self.morph.tablet_w = w; } else { self.phone_w = 0; self.tablet_k = 0.0; }
        self.morph_bounds(ax + (aw - w) / 2, ay + (ah - h) / 2, w, h);
        self.effects.push(Effect::SetRegion { x: 0, w, h, radius: corner_radius(w.min(h * 60 / 100)) });
        self.fonts = crate::launcher::Fonts::make(if wide { crate::launcher::wide_text(w, self.phone_w) } else { w });
        self.dirty = true;
    }

    /// MorphTowards(on), once per tick.
    pub fn morph_towards(&mut self, on: bool) {
        let target = if on { 1.0 } else { 0.0 };
        let now = self.now();
        if self.tablet_k == target { self.morph.tablet_last = now; return; }
        let (left0, top, cw, h) = self.morph.window;
        let area = self.morph.area;
        if self.phone_w == 0 { self.phone_w = cw; }
        if self.tablet_k == 0.0 || self.tablet_k == 1.0 {
            // Starting out: where it opens from, and how wide it gets on this screen.
            self.morph.morph_centre = left0 + cw / 2;
            if self.tablet_k == 0.0 {
                self.morph.tablet_w = self.phone_w.max((area.2 * 94 / 100).min(h * 3 / 2));
                let left = area.0.max((area.0 + area.2 - self.morph.tablet_w).min(self.morph.morph_centre - self.morph.tablet_w / 2));
                self.morph.draw_w = self.phone_w;
                self.morph.draw_x = left0 - left;
                // One change of the window, before anything moves: its final place and size, showing only the phone.
                let tw = self.morph.tablet_w;
                self.morph_bounds(left, top, tw, h);
                let (dx, dw) = (self.morph.draw_x, self.morph.draw_w);
                self.morph_region(dx, dw, h);
            }
            // The first step counts one tick, so it gets going.
            self.morph.tablet_last = now - 0.016;
            self.morph.shots = Shots(None);
            self.morph.folding = !on;
            // The Move tile hides the screen while the device changes shape.
            if !on { self.morph.cover = Cover::In(now); } else if self.morph.cover == Cover::None { self.morph.cover = Cover::Hold; }
        }
        let step = (now - self.morph.tablet_last).max(0.0).min(0.05) / 0.35;
        self.morph.tablet_last = now;
        self.tablet_k = if on { (self.tablet_k + step).min(1.0) } else { (self.tablet_k - step).max(0.0) };
        let k = self.tablet_k;
        let ease = k * k * (3.0 - 2.0 * k);
        let w = (self.phone_w as f32 + (self.morph.tablet_w - self.phone_w) as f32 * ease).round() as i32;
        // It widens from (and narrows back to) the phone's center, kept inside the window.
        let (left, _, cw, _) = self.morph.window;
        self.morph.draw_w = w;
        self.morph.draw_x = 0.max((cw - w).min(self.morph.morph_centre - left - w / 2));
        if self.tablet_k == 0.0 {
            // Folded: the window becomes the phone again, where the phone now is.
            let l = left + self.morph.draw_x;
            self.morph.draw_x = 0;
            self.morph.draw_w = 0;
            self.morph.shots = Shots(None);
            let pw = self.phone_w;
            self.morph_bounds(l, top, pw, h);
            self.morph_region(0, pw, h);
            // Back into its icon on the home screen, else away; after the phone's first frames.
            let home = self.pages.last().map_or(false, |p| p.main) && !self.app_rects[move_app()].is_empty();
            self.morph.cover = if home { Cover::Shrink(f32::MAX) } else { Cover::Out(f32::MAX) };
            self.morph.cover_wait = 2;
            self.dirty = true;
            return;
        } else if self.tablet_k == 1.0 {
            self.morph.draw_x = 0;
            self.morph.draw_w = 0;
            self.morph.shots = Shots(None);
            self.morph_region(0, cw, h);
            if self.morph.cover != Cover::None { self.morph.cover = Cover::Out(f32::MAX); self.morph.cover_wait = 2; }
        } else {
            let dx = self.morph.draw_x;
            self.morph_region(dx, w, h);
        }
        self.dirty = true;
    }

    /// Once per tick: the tile opened over Move lets go once the boxes are up and the device has its shape.
    pub fn cover_tick(&mut self) {
        if self.morph.cover != Cover::Hold || self.job || (self.tablet_k > 0.0 && self.tablet_k < 1.0) { return; }
        let boxes = self.pages.last().map_or(false, |p| p.boxes.is_some());
        if self.wide_window || self.tablet_k == 1.0 || !boxes {
            self.morph.cover = Cover::Out(f32::MAX);
            self.morph.cover_wait = 2;
            self.dirty = true;
        }
    }
    pub fn cover_busy(&self) -> bool { self.morph.cover != Cover::None }

    /// The Move tile over `r` (the device), as it stands at `t`.
    pub fn render_cover(&mut self, g: &mut Graphics, r: RectangleF, t: f32) {
        use crate::art::{app_art, ease, gloss_tile, APP_COLORS};
        let app = move_app();
        let c = APP_COLORS[app];
        // Waiting: full, while the slow first frames of the new shape or screen go by.
        let waiting = matches!(self.morph.cover, Cover::Out(s) | Cover::Shrink(s) if s == f32::MAX);
        if waiting {
            if self.morph.cover_wait > 0 { self.morph.cover_wait -= 1; }
            if self.morph.cover_wait == 0 {
                self.morph.cover = match self.morph.cover { Cover::Shrink(_) => Cover::Shrink(t - 0.016), _ => Cover::Out(t - 0.016) };
            }
        }
        let full = |g: &mut Graphics, r: RectangleF, rad: f32, art: f32| {
            gloss_tile(g, r, rad, c);
            app_art(g, app, RectangleF::new(r.x + (r.width - art) / 2.0, r.y + (r.height - art) / 2.0, art, art), c, -1.0, -1.0, 0.0);
        };
        let art = r.width.min(r.height) * 0.32;
        match self.morph.cover {
            Cover::None => {}
            Cover::Hold => full(g, r, 0.0, art),
            Cover::In(s) => {
                let a = ((t - s) / COVER_IN).clamp(0.0, 1.0);
                if a >= 1.0 { full(g, r, 0.0, art); } else { g.fill_rectangle(&solid(Color::with_alpha((255.0 * a) as i32, c)), r); }
            }
            Cover::Out(s) => {
                let a = if s == f32::MAX { 1.0 } else { 1.0 - (t - s) / COVER_OUT };
                if a <= 0.0 { self.morph.cover = Cover::None; }
                else if a >= 1.0 { full(g, r, 0.0, art); }
                else { g.fill_rectangle(&solid(Color::with_alpha((255.0 * a) as i32, c)), r); }
            }
            Cover::Shrink(s) => {
                let k = if s == f32::MAX { 0.0 } else { (t - s) / crate::launcher::OPEN_TIME };
                if k >= 1.0 { self.morph.cover = Cover::None; return; }
                let of = self.app_rects[app];
                let e = 1.0 - ease(k.max(0.0));
                let rr = RectangleF::new(of.x + (r.x - of.x) * e, of.y + (r.y - of.y) * e, of.width + (r.width - of.width) * e, of.height + (r.height - of.height) * e);
                full(g, rr, of.width * 0.24 * (1.0 - e), of.width + (art - of.width) * e);
            }
        }
        if self.morph.cover != Cover::None { self.dirty = true; }
    }

    /// OnPaint: mid-morph only the drawn device's part of the window is the device.
    pub fn paint(&mut self, g: &mut Graphics, w: i32, h: i32) {
        self.spinning = false;
        self.panel_intro = false;
        if self.morph.draw_w > 0 {
            // Rust only: mid-morph the device is the Move tile; folding, over the tablet's last frame while it fades in.
            if self.morph.folding && self.morph.shots.0.is_none() && g.bmp.width == w && g.bmp.height == h { self.morph.shots = Shots(Some(std::sync::Arc::new(g.bmp.clone()))); }
            if let Some(b) = self.morph.shots.0.clone() { g.draw_image_unscaled_shared(&b, 0, 0); }
            let t = self.now();
            let r = RectangleF::new(self.morph.draw_x as f32, 0.0, self.morph.draw_w as f32, h as f32);
            self.render_cover(g, r, t);
        } else {
            self.render(g, w, h);
            self.outro(g, w, h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::{Host, Launcher};

    #[test]
    fn morph_opens_and_folds() {
        // Launcher::new needs the bundled fonts (NATIVEMONS_FONTS_DIR); without them there's nothing to test.
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped: NATIVEMONS_FONTS_DIR not set"); return; }
        let mut l = Launcher::new(600, 1000, Host::new((1920, 1040)));
        l.hooks.t = Some(10.0);
        l.morph.window = (660, 20, 600, 1000);
        l.morph.area = (0, 0, 1920, 1040);
        l.morph_towards(true);
        // The window takes its final place at once: 1500 wide (h * 3 / 2), centered on the phone.
        assert_eq!(l.effects[0], Effect::SetBounds { x: 210, y: 20, w: 1500, h: 1000 });
        assert!(l.tablet_k > 0.0 && l.tablet_k < 0.1);
        let mut t = 10.0;
        while l.tablet_k < 1.0 { t += 0.016; l.hooks.t = Some(t); l.morph_towards(true); }
        // 0.35 s at one step a tick (plus the first tick).
        assert!((t - 10.0 - 0.336).abs() < 0.02, "{}", t);
        assert_eq!(l.morph.draw_w, 0);
        l.effects.clear();
        while l.tablet_k > 0.0 { t += 0.016; l.hooks.t = Some(t); l.morph_towards(false); }
        assert!(l.effects.contains(&Effect::SetBounds { x: 660, y: 20, w: 600, h: 1000 }), "{:?}", l.effects.last());
    }
}
