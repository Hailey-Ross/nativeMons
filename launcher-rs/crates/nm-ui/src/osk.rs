//! Text entry with a controller: a keyboard page the launcher draws itself, in place of the desktop's text box.

use crate::art::*;
use crate::dialogs::Then;
use crate::input::{A, B, DOWN, LB, LEFT, RB, RIGHT, UP, X};
use crate::launcher::{accent, Launcher};
use crate::model::{Act, Page, Theme};
use nm_draw::text::StringAlignment::{self, Center, Near};
use nm_draw::*;

pub const Y: u16 = 0x8000;
pub const START: u16 = 0x0010;
const COLS: i32 = 10;
/// Four rows of characters, then two rows of five wide keys.
const CHARS: i32 = 40;
pub const SHIFT: i32 = 40;
const SYMBOLS: i32 = 41;
const ACCENTS: i32 = 42;
const SPACE: i32 = 43;
const DELETE: i32 = 44;
const CARET_LEFT: i32 = 45;
const CARET_RIGHT: i32 = 46;
const CLEAR: i32 = 47;
const CANCEL: i32 = 48;
pub const OK: i32 = 49;
const LETTERS: &str = "1234567890qwertyuiopasdfghjkl-zxcvbnm,.'";
const SIGNS: &str = "1234567890!?@#$%&*()-_=+/\\:;\"'[]{}<>~^|`";
const ACCENTED: &str = "àáâäãåæçèéêëìíîïñòóôöõøœùúûüýÿß¿¡«»♀♂£€·";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layer { Letters, Signs, Accented }

#[derive(Clone)]
pub struct Keys {
    title: String,
    prompt: String,
    pub text: Vec<char>,
    caret: usize,
    /// The suggestion is still whole: the first character typed replaces it.
    fresh: bool,
    layer: Layer,
    /// 0 off, 1 for one letter, 2 locked.
    shift: u8,
    max: usize,
    /// The buttons pressed since it opened: one still held from before doesn't repeat.
    pressed: u16,
    then: std::rc::Rc<std::cell::RefCell<Option<Then>>>,
}
impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "Keys({:?})", self.text.iter().collect::<String>()) }
}

impl Keys {
    fn new(title: &str, prompt: &str, start: &str, then: Then) -> Keys {
        let text: Vec<char> = start.chars().filter(|c| !c.is_control()).collect();
        // The desktop box's 40 characters, except for links.
        let max = if prompt.contains("https://") { 500 } else { 40.max(text.len()) };
        Keys { title: title.into(), prompt: prompt.into(), caret: text.len(), fresh: !text.is_empty(), layer: Layer::Letters, shift: text.is_empty() as u8, max, pressed: 0, text, then: std::rc::Rc::new(std::cell::RefCell::new(Some(then))) }
    }
    fn key_char(&self, i: i32) -> Option<char> {
        let row = match self.layer { Layer::Letters => LETTERS, Layer::Signs => SIGNS, Layer::Accented => ACCENTED };
        let c = row.chars().nth(i as usize)?;
        if self.shift == 0 || self.layer == Layer::Signs { return Some(c); }
        // ß has no single capital: it stays.
        let mut up = c.to_uppercase();
        match (up.next(), up.next()) { (Some(u), None) => Some(u), _ => Some(c) }
    }
    fn label(&self, i: i32) -> String {
        match i {
            SHIFT => if self.shift == 2 { "SHIFT".into() } else { "Shift".into() },
            SYMBOLS => if self.layer == Layer::Signs { "abc".into() } else { "#+=".into() },
            ACCENTS => if self.layer == Layer::Accented { "abc".into() } else { "é ñ ü".into() },
            SPACE => "Space".into(),
            DELETE => "Delete".into(),
            CARET_LEFT => "<".into(),
            CARET_RIGHT => ">".into(),
            CLEAR => "Clear".into(),
            CANCEL => "Cancel".into(),
            OK => "OK".into(),
            _ => self.key_char(i).map(String::from).unwrap_or_default(),
        }
    }
    fn insert(&mut self, c: char) {
        if self.fresh { self.text.clear(); self.caret = 0; self.fresh = false; }
        if self.text.len() >= self.max { return; }
        self.text.insert(self.caret, c);
        self.caret += 1;
        if self.shift == 1 && c.is_alphabetic() { self.shift = 0; }
    }
    fn delete(&mut self) {
        if self.fresh { self.text.clear(); self.caret = 0; self.fresh = false; }
        else if self.caret > 0 { self.caret -= 1; self.text.remove(self.caret); }
    }
    fn move_caret(&mut self, by: i32) {
        self.fresh = false;
        self.caret = (self.caret as i32 + by).clamp(0, self.text.len() as i32) as usize;
    }
    /// A key that changes the text or the layout; false for the ones that leave the page.
    fn press(&mut self, i: i32) -> bool {
        match i {
            SHIFT => self.shift = (self.shift + 1) % 3,
            SYMBOLS => self.layer = if self.layer == Layer::Signs { Layer::Letters } else { Layer::Signs },
            ACCENTS => self.layer = if self.layer == Layer::Accented { Layer::Letters } else { Layer::Accented },
            SPACE => self.insert(' '),
            DELETE => self.delete(),
            CARET_LEFT => self.move_caret(-1),
            CARET_RIGHT => self.move_caret(1),
            CLEAR => { self.text.clear(); self.caret = 0; self.fresh = false; }
            CANCEL | OK => return false,
            _ => if let Some(c) = self.key_char(i) { self.insert(c); },
        }
        true
    }
}

/// The d-pad over the keys: rows wrap round, and a wide key stands under the two characters above it.
pub fn key_move(sel: i32, a: &str) -> i32 {
    let (row, col, wide) = if sel < CHARS { (sel / COLS, sel % COLS, false) } else { (4 + (sel - CHARS) / 5, (sel - CHARS) % 5, true) };
    let n = if wide { 5 } else { COLS };
    let at = |row: i32, x: i32| if row < 4 { row * COLS + x } else { CHARS + (row - 4) * 5 + x / 2 };
    match a {
        "left" => sel - col + (col + n - 1) % n,
        "right" => sel - col + (col + 1) % n,
        "up" | "down" => at((row + if a == "up" { 5 } else { 1 }) % 6, if wide { col * 2 } else { col }),
        _ => sel,
    }
}

/// On a Steam Deck a desktop text box may have no keyboard, whatever was used last.
fn on_deck() -> bool { std::env::var("SteamDeck").as_deref() == Ok("1") }

pub fn keys_page(title: &str, prompt: &str, start: &str, then: Then) -> Page {
    let mut p = Page::new(title);
    // The first letter row, or OK when a suggestion can be taken as it is.
    p.sel = if start.trim().is_empty() { COLS } else { OK };
    p.keys = Some(Keys::new(title, prompt, start, then));
    p.on_back = Some(Act::new(|l| l.close_keys(None)));
    p
}

impl Launcher {
    fn keys(&mut self) -> Option<&mut Keys> { self.pages.last_mut().and_then(|p| p.keys.as_mut()) }
    pub fn keys_open(&self) -> bool { !self.job && self.pages.last().is_some_and(|p| p.keys.is_some()) }
    /// Whether ask_text shows the keyboard page: the last thing used was a controller.
    pub(crate) fn wants_keys(&self) -> bool { self.input.last_from_pad || on_deck() }
    pub(crate) fn open_keys(&mut self, title: &str, prompt: &str, start: &str, then: Then) {
        self.push(keys_page(title, prompt, start, then));
    }
    /// The page goes first, so what the answer opens (another prompt too) lands on top of the page that asked.
    fn close_keys(&mut self, answer: Option<String>) {
        if !self.keys_open() { return; }
        let then = self.pages.pop().and_then(|p| p.keys).and_then(|k| k.then.borrow_mut().take());
        // A prompt asked next comes here too, even when this one was clicked.
        self.input.last_from_pad = true;
        if let Some(t) = then { t(self, answer); }
        self.dirty = true;
    }
    /// Act, on the keyboard page ("back" is the page's own on_back).
    pub(crate) fn keys_act(&mut self, a: &str) {
        let Some(sel) = self.pages.last().map(|p| p.sel.clamp(0, OK)) else { return };
        let i = match a {
            "ok" => sel,
            "accept" => OK,
            "delete" => DELETE,
            "space" => SPACE,
            "caretleft" => CARET_LEFT,
            "caretright" => CARET_RIGHT,
            _ => { if let Some(p) = self.pages.last_mut() { p.sel = key_move(sel, a); } return; }
        };
        let Some(k) = self.keys() else { return };
        if k.press(i) { return; }
        let text: String = k.text.iter().collect();
        match i {
            OK => self.close_keys(Some(text)),
            _ => self.close_keys(None),
        }
    }
    /// This tick's buttons on the keyboard page: held ones repeat, except those that choose or leave.
    pub(crate) fn keys_pad(&mut self, b: u16, prev: u16) {
        const ALL: [(u16, &str, bool); 11] = [(A, "ok", false), (B, "back", false), (START, "accept", false), (UP, "up", true), (DOWN, "down", true), (LEFT, "left", true), (RIGHT, "right", true),
            (X, "delete", true), (Y, "space", false), (LB, "caretleft", true), (RB, "caretright", true)];
        let pressed = b & !prev;
        if let Some(k) = self.keys() { k.pressed = (k.pressed | pressed) & b; }
        let mine = self.keys().map_or(0, |k| k.pressed);
        if let Some(k) = ALL.iter().find(|k| pressed & k.0 != 0) { self.act(k.1, true); }
        else if mine != 0 && b == prev {
            self.input.held += 1;
            if self.input.held > 20 && self.input.held % 5 == 0 {
                if let Some(k) = ALL.iter().find(|k| k.2 && mine & k.0 != 0) { self.act(k.1, true); }
            }
        }
        if b != prev { self.input.held = 0; }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render_keys(&mut self, g: &mut Graphics, p: &mut Page, w: i32, h: i32, m: f32, top: f32, bottom: f32, t: f32, th: &Theme) {
        let Some(k) = p.keys.clone() else { return };
        let (wf, hf) = (w as f32, h as f32);
        let accent_c = accent(th);
        let inner = wf - 2.0 * m;
        let (title_f, item, bold, small) = (self.fonts.title.clone(), self.fonts.item.clone(), self.fonts.item_bold.clone(), self.fonts.small.clone());
        let (th_, ih, sh) = (title_f.height() as f32 * 1.3, item.height() as f32, small.height() as f32);
        let mut y = self.back_button_pub(g, w, h, m, top, accent_c) + hf * 0.006;
        let tf = self.fit_font(g, &k.title, SizeF::new(inner, th_), &title_f, 0.6, false);
        self.w(g, &k.title, &tf, PHONE_TEXT, RectangleF::new(m, y, inner, th_), Near, Center, false);
        y += th_;
        self.w(g, &k.prompt, &small, PHONE_SUB, RectangleF::new(m, y, inner, sh * 2.6), Near, Near, true);
        y += sh * 2.8;
        // The text, kept in view around the caret.
        let field = RectangleF::new(m, y, inner, ih * 2.2);
        card(g, field, field.height * 0.28, PHONE_ROW, PHONE_ROW, accent_c, 1.5f32.max(hf * 0.002));
        let pad = ih * 0.6;
        let room = field.width - 2.0 * pad;
        // Spaces at the end measure as nothing, so a mark closes the text.
        let bar = g.measure_string("|", &item).width;
        let wide = |g: &mut Graphics, s: &[char]| if s.is_empty() { 0.0 } else { g.measure_string(&format!("{}|", s.iter().collect::<String>()), &item).width - bar };
        let mut from = 0;
        while from < k.caret && wide(g, &k.text[from..k.caret]) > room * 0.9 { from += 1; }
        let mut to = k.text.len();
        while to > k.caret && wide(g, &k.text[from..to]) > room { to -= 1; }
        let line = RectangleF::new(field.x + pad, field.y, room, field.height);
        if k.fresh {
            let mark = RectangleF::new(line.x - ih * 0.15, field.y + field.height / 2.0 - ih * 0.62, (wide(g, &k.text[from..to]) + ih * 0.3).min(room + ih * 0.3), ih * 1.24);
            g.fill_path(&solid(fade(accent_c, 60)), &round(mark, ih * 0.2));
        }
        let shown: String = k.text[from..to].iter().collect();
        self.w(g, &shown, &item, PHONE_TEXT, line, Near, Center, false);
        if !k.fresh && (self.snapshot_anim || (t * 1.6) as i32 % 2 == 0) {
            let x = line.x + wide(g, &k.text[from..k.caret]);
            g.fill_rectangle(&solid(accent_c), RectangleF::new(x, field.y + field.height / 2.0 - ih * 0.6, 2f32.max(wf * 0.004), ih * 1.2));
        }
        self.spinning = true;
        if k.text.len() >= k.max { self.w(g, &format!("{} characters at most", k.max), &small, accent_c, RectangleF::new(m, field.y - sh * 1.3, inner, sh * 1.3), StringAlignment::Far, Center, false); }
        // The keys fill the rest, above the line that says what the buttons do.
        let fam = crate::controls::family(self.pad_family);
        let hint = crate::controls::keys_hint(fam);
        let hint_h = sh * 2.6;
        let y0 = field.bottom() + hf * 0.018;
        let gap = wf * 0.01;
        let kh = ((bottom - hf * 0.015 - hint_h - y0) / 6.0 - gap).min(hf * 0.085);
        for i in 0..=OK {
            let (row, col, n) = if i < CHARS { (i / COLS, i % COLS, COLS) } else { (4 + (i - CHARS) / 5, (i - CHARS) % 5, 5) };
            let kw = (inner - gap * (n - 1) as f32) / n as f32;
            let r = RectangleF::new(m + col as f32 * (kw + gap), y0 + row as f32 * (kh + gap), kw, kh);
            let sel = i == p.sel;
            let on = (i == SHIFT && k.shift > 0) || (i == SYMBOLS && k.layer == Layer::Signs) || (i == ACCENTS && k.layer == Layer::Accented);
            let base = if on { mix(PHONE_ROW, accent_c, 0.28) } else if i >= CHARS { PHONE_LINE } else { PHONE_ROW };
            let c = if sel { mix(base, accent_c, self.sel_ease) } else { base };
            card(g, r, kw.min(kh) * 0.2, c, c, if sel { accent_c } else { PHONE_LINE }, 1f32.max(hf * 0.0015));
            let f = if sel { bold.clone() } else { item.clone() };
            let label = k.label(i);
            let f = if i < CHARS { f } else { self.fit_font(g, &label, SizeF::new(kw * 0.9, kh), &f, 0.5, false) };
            self.w(g, &label, &f, if sel { mix(PHONE_TEXT, Color::WHITE, self.sel_ease) } else { PHONE_TEXT }, r, Center, Center, false);
            self.hits.push((r, i));
        }
        let hy = y0 + 6.0 * (kh + gap) + sh * 0.2;
        self.w(g, &hint, &small, PHONE_SUB, RectangleF::new(m, hy, inner, hint_h), Center, Near, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Effect;
    #[test]
    fn moving_over_the_keys() {
        assert_eq!(key_move(0, "left"), 9);
        assert_eq!(key_move(9, "right"), 0);
        assert_eq!(key_move(33, "down"), 41);
        assert_eq!(key_move(41, "up"), 32);
        assert_eq!(key_move(44, "down"), OK);
        assert_eq!(key_move(OK, "down"), 8);
        assert_eq!(key_move(0, "up"), 45);
        assert_eq!(key_move(45, "left"), OK);
        for i in 0..=OK { for a in ["up", "down", "left", "right"] { assert!((0..=OK).contains(&key_move(i, a))); } }
    }
    #[test]
    fn a_controller_answers_one_prompt_after_another() {
        if std::env::var("NATIVEMONS_FONTS_DIR").is_err() { eprintln!("skipped: NATIVEMONS_FONTS_DIR not set"); return; }
        let mut l = Launcher::new(600, 1000, crate::launcher::Host::new((1920, 1040)));
        l.pages = vec![Page::new("Asks")];
        let got = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let (a, b) = (got.clone(), got.clone());
        l.input.last_from_pad = true;
        l.ask_text("One", "First:", "Old", Box::new(move |l, v| {
            a.borrow_mut().push(v);
            l.ask_text("Two", "Second:", "", Box::new(move |_, v| b.borrow_mut().push(v)));
        }));
        assert!(l.keys_open());
        let tap = |l: &mut Launcher, b: u16| { l.keys_pad(b, 0); l.keys_pad(0, b); };
        // X was already down when it opened: the suggestion stays.
        for _ in 0..60 { l.keys_pad(X, X); }
        assert_eq!(l.keys().unwrap().text.len(), 3);
        l.keys_pad(0, X);
        // OK is chosen: three rows up is "l" (column 8), which replaces the suggestion.
        for _ in 0..3 { tap(&mut l, UP); }
        tap(&mut l, A);
        tap(&mut l, Y);
        tap(&mut l, A);
        tap(&mut l, START);
        assert_eq!(*got.borrow(), vec![Some("l l".to_string())]);
        assert!(l.keys_open() && l.pages.len() == 2);
        tap(&mut l, B);
        assert_eq!(got.borrow().len(), 2);
        assert_eq!(got.borrow()[1], None);
        assert!(!l.keys_open() && l.pages.len() == 1);
        assert!(!l.effects.iter().any(|e| matches!(e, Effect::AskText { .. })));
        // A mouse or keyboard still gets the desktop's box.
        l.input.last_from_pad = false;
        l.ask_text("Three", "Third:", "", Box::new(|_, _| {}));
        assert!(on_deck() || (!l.keys_open() && l.effects.iter().any(|e| matches!(e, Effect::AskText { .. }))));
    }
    #[test]
    fn typing() {
        for l in [LETTERS, SIGNS, ACCENTED] { assert_eq!(l.chars().count(), CHARS as usize); }
        let mut k = Keys::new("t", "p", "Save 1", Box::new(|_, _| {}));
        let at = |s: &str, c: char| s.chars().position(|x| x == c).unwrap() as i32;
        // The suggestion is replaced by the first letter.
        k.press(SHIFT);
        for c in "caf".chars() { k.press(at(LETTERS, c)); }
        k.press(ACCENTS);
        k.press(at(ACCENTED, 'é'));
        k.press(SPACE);
        k.press(SYMBOLS);
        k.press(at(SIGNS, '#'));
        k.press(CARET_LEFT);
        k.press(DELETE);
        assert_eq!(k.text.iter().collect::<String>(), "Café#");
        for _ in 0..60 { k.press(0); }
        assert_eq!(k.text.len(), 40);
    }
}
