// SPDX-License-Identifier: GPL-3.0-only
//! The glass is a close view. The sheet and its negative have separate histories, interleaved here.
use super::*;
use crate::paint::{letters, stamps::Stamp, tools};
use inks::PENS;
pub const SAMPLES: Tex = Tex::page(3);
const WORD: Tex = Tex::page(5);
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    #[default]
    Sticker,
    Pen,
    Glitter,
    Text,
    Frame,
    Film,
}
use Tool::*;
const TOOLS: [Tool; 6] = [Sticker, Pen, Glitter, Text, Frame, Film];
#[derive(Clone, Copy)]
enum Change {
    Ink(Option<usize>),
    Style(usize, usize),
}
#[derive(Default)]
pub struct Edit {
    pub tool: Tool,
    pub tray: kit::Tray,
    pub stamps: Vec<Stamp>,
    /// One's own stickers come behind the printed ones.
    own: Option<work::Asked<Res<Vec<Stamp>>>>,
    fetched: bool,
    pub page: usize,
    pub size: usize,
    letters: usize,
    pub pen: usize,
    pub sparks: usize,
    sticker: Option<usize>,
    pub used: u64,
    last: Option<(i32, i32)>,
    /// Where the next grain of glitter falls
    dust: u32,
    pub loose: Option<(f32, f32)>,
    pub left: bool,
    pub cap: Option<Rect>,
    pub point: Option<(f32, f32)>,
    cross: kit::Hand,
    history: Vec<Change>,
    undone: Vec<Change>,
    rows: usize,
    loaded: Option<(Tool, usize)>,
    pub draft: Option<Draft>,
    /// What was written in it last: the next time it goes on from there
    written: Option<kit::Editor>,
    /// The language is read from the right.
    right: bool,
    /// Words that can be set down, as often as one likes
    pub word: Word,
}
/// Words in points, as stencils of letter, rim and shade: size and colour are chosen afterwards.
#[derive(Default)]
pub struct Word {
    text: Option<Written>,
    /// What is on the chip: the pen, and whether in large letters
    sent: Option<(usize, bool)>,
    made: bool,
}
struct Written {
    small: Stencil,
    /// Twice as large, when the sheet is wide enough
    large: Option<Stencil>,
}
type Stencil = (usize, usize, Vec<u8>);
const LETTER: u8 = 1;
const RIM: u8 = 2;
const DIM: u8 = 3;
/// Points around the letters for rim and shade
const PAD: usize = 4;
/// Letters with a rim of two points like that of a sticker, and its shade
fn stencil(w: usize, h: usize, ink: impl Fn(usize, usize) -> bool) -> Option<Stencil> {
    let (wide, high) = (w + 2 * PAD, h + 2 * PAD);
    if w == 0 || wide > W || high > 120 {
        return None;
    }
    let mut px = vec![0u8; wide * high];
    for y in 0..h {
        for x in (0..w).filter(|&x| ink(x, y)) {
            let mut lay = |u: usize, v: usize, what: u8| {
                let p = &mut px[(y + v) * wide + x + u];
                *p = if *p == 0 { what } else { what.min(*p) }
            };
            lay(PAD, PAD, LETTER);
            for i in (0..25).filter(|i| ![0, 4, 20, 24].contains(i)) {
                lay(PAD - 2 + i % 5, PAD - 2 + i / 5, RIM);
                lay(PAD - 1 + i % 5, PAD - 1 + i / 5, DIM);
            }
        }
    }
    Some((wide, high, px))
}
impl Written {
    fn new((w, h, soft): (usize, usize, Vec<u8>)) -> Option<Self> {
        let ink = |x: usize, y: usize| x < w && y < h && soft[y * w + x] > 96;
        // corners are rounded instead of becoming squares
        let twice = |x: usize, y: usize| {
            let (i, j) = (x / 2, y / 2);
            let side = if x % 2 == 0 { [i.wrapping_sub(1), i + 1] } else { [i + 1, i.wrapping_sub(1)] };
            let above = if y % 2 == 0 { [j.wrapping_sub(1), j + 1] } else { [j + 1, j.wrapping_sub(1)] };
            let (a, b) = (ink(side[0], j), ink(i, above[0]));
            if a == b && a != ink(side[1], j) && b != ink(i, above[1]) {
                a
            } else {
                ink(i, j)
            }
        };
        Some(Written { small: stencil(w, h, ink)?, large: stencil(w * 2, h * 2, twice) })
    }
}
impl Word {
    fn dye(v: u8, pen: usize) -> u16 {
        match v {
            LETTER => PENS[pen],
            // white letters stand on a dark rim
            RIM => PENS[if pen == 0 { 2 } else { 0 }],
            DIM => canvas::rgb(88, 54, 84),
            _ => 0,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_none()
    }
    fn set(&mut self, text: Option<Written>) {
        (self.text, self.sent) = (text, None)
    }
    /// The stencil for this size, and how many times larger it is set down
    fn look(&self, size: usize) -> Option<(&Stencil, usize)> {
        let t = self.text.as_ref()?;
        let s = t.large.as_ref().filter(|_| size > 0).unwrap_or(&t.small);
        Some((s, if size == 2 && s.0 * 2 <= W && s.1 * 2 <= H { 2 } else { 1 }))
    }
    fn stamp(&self, size: usize, pen: usize) -> Option<Stamp> {
        let (w, h, v) = self.look(size)?.0;
        Some((*w, *h, v.iter().map(|&v| Self::dye(v, pen)).collect()))
    }
    pub fn gone(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.made) {
            out.push(Upload { tex: WORD, what: Fill::Drop })
        }
        self.sent = None
    }
    /// True: something new has been sent
    fn send(&mut self, size: usize, pen: usize, out: &mut Vec<Upload>) -> bool {
        let Some((&(w, h, ref v), _)) = self.look(size) else { return false };
        let now = Some((pen, size > 0));
        if self.sent == now {
            return false;
        }
        // made anew every time: nothing of a longer text stays at its sides
        out.push(Upload { tex: WORD, what: Fill::Make { w: 256, h: 128, clear: true, smooth: true } });
        let (wide, high) = (w.next_multiple_of(8), h.next_multiple_of(8));
        let tiles = ft_draw::tiled(wide, high, |x, y| {
            easel::chip(if x < w && y < h { Self::dye(v[y * w + x], pen) } else { 0 })
        });
        out.push(Upload { tex: WORD, what: Fill::Part { x: 0, y: 0, w: wide as u16, h: high as u16, tiles } });
        (self.made, self.sent) = (true, now);
        true
    }
}
pub fn glass(left: bool) -> Rect {
    Rect::new(if left { 113. } else { 7. }, 9., 200., 150.)
}
fn cell(left: bool, n: usize) -> Rect {
    Rect::new(if left { 7. } else { 217. } + (n % 3) as f32 * 32., 9. + (n / 3) as f32 * 32., 32., 32.)
}
fn slot(i: usize) -> Rect {
    Rect::new(30. + i as f32 * 36., 201., 36., 39.)
}
fn controls(left: bool, right: bool, fixed: bool) -> impl Iterator<Item = (Key, Rect)> {
    let shift = if left { 106. } else { 0. };
    let under = |x: f32, w: f32| {
        let r = Rect::new(x + shift, 166., w, 28.);
        if right {
            r.turned(211. + 2. * shift)
        } else {
            r
        }
    };
    [
        (Key::Undo, under(4., 88.)),
        (Key::Redo, under(93., 64.)),
        (Key::Size, under(159., 48.)),
        (Key::Next, Rect::new(if left { 11. } else { 221. }, 156., 88., 28.)),
        (Key::More, draw::MORE),
    ]
    .into_iter()
    .chain(
        TOOLS
            .into_iter()
            .enumerate()
            .filter(move |(_, t)| !fixed || !matches!(t, Frame | Film))
            .map(|(j, t)| (Key::Tool(t), slot(j))),
    )
    .chain((0..12).map(move |n| (Key::Sample(n), cell(left, n))))
}
fn nearest(places: impl Iterator<Item = Rect>, from: Rect, k: Keys) -> Rect {
    let (x, y) = from.middle();
    let across = k.has(Keys::LEFT | Keys::RIGHT);
    let sign = if k.has(Keys::LEFT | Keys::UP) { -1. } else { 1. };
    places
        .min_by_key(|r| {
            let (a, b) = r.middle();
            let (along, side) = if across { ((a - x) * sign, b - y) } else { ((b - y) * sign, a - x) };
            ((if along < 10. { along + 400. } else { along }) + side.abs() * 2.2) as i32
        })
        .unwrap_or(from)
}
const DIR: Keys = Keys(Keys::LEFT.0 | Keys::RIGHT.0 | Keys::UP.0 | Keys::DOWN.0);
impl Edit {
    fn record(&mut self, v: Change) {
        if self.history.len() >= 1024 {
            self.history.drain(..512);
        }
        self.history.push(v);
        self.undone.clear()
    }
    pub fn pick(&self, p: &Print) -> Option<usize> {
        match self.tool {
            Sticker => self.sticker.and_then(|n| n.checked_sub(self.page * 12)).filter(|n| *n < 12),
            Pen | Text => Some(self.pen),
            Glitter => Some(self.sparks),
            Frame => Some(p.frame),
            Film => Some(p.film),
        }
    }
    /// Twelve on a sheet
    fn sheets(&self) -> usize {
        self.stamps.len().div_ceil(12).max(1)
    }
    /// How large a sticker is in the hand, compared with its place on the sheet
    fn reach(&self, id: usize) -> f32 {
        self.stamps.get(id).map_or(1., |s| if s.0.max(s.1) > 32 { s.0.max(s.1) as f32 / 30. } else { 1. })
    }
    /// A new print: every sticker is there again. The tools stay as they were, and so do the words.
    pub fn restart(&mut self) {
        self.history.clear();
        self.undone.clear();
        (self.used, self.page, self.tool) = (0, 0, Sticker);
        self.sticker = Some(0);
        (self.point, self.cap, self.loose) = (None, None, None);
    }
    /// The sheet for words, with what was written on it before
    fn write(&mut self, m: &Moment) {
        self.draft = Some(Draft::new(m, self.written.take()));
        self.cap = None;
    }
    fn fetch(&mut self, out: &mut Vec<Intent>) {
        self.start();
        if !core::mem::replace(&mut self.fetched, true) {
            self.own = Some(crate::paint::stamps::own(out, 36));
        }
        if let Some(Ok(some)) = answer(&mut self.own) {
            self.stamps.extend(some)
        }
    }
    fn start(&mut self) {
        if self.stamps.is_empty() {
            self.stamps = inks::book();
            self.sticker = Some(0);
            self.pen = 1;
            self.size = 0;
            self.letters = 1;
        }
    }
    pub fn send(&mut self, out: &mut Vec<Upload>, gone: bool) {
        if gone {
            if self.loaded.take().is_some() {
                out.push(Upload { tex: SAMPLES, what: Fill::Drop })
            }
            return;
        }
        self.start();
        if self.loaded != Some((self.tool, self.page)) {
            self.rows = 0;
        } else if self.rows == 128 {
            return;
        }
        if self.loaded.is_none() {
            out.push(Upload { tex: SAMPLES, what: Fill::Make { w: 128, h: 128, clear: true, smooth: true } })
        }
        self.loaded = Some((self.tool, self.page));
        let begin = if self.tool == Sticker { 12 * self.page } else { 0 };
        let tiles = ft_draw::tiled(96, 32, |x, y| {
            let y = y + self.rows;
            easel::chip(inks::sample(self.tool, begin + x / 32 + y / 32 * 3, x % 32, y % 32, &self.stamps))
        });
        out.push(Upload { tex: SAMPLES, what: Fill::Part { x: 0, y: self.rows as u16, w: 96, h: 32, tiles } });
        self.rows += 32;
    }
    pub fn send_word(&mut self, out: &mut Vec<Upload>) -> bool {
        self.word.send(self.letters, self.pen, out)
    }
    pub fn pending(&self) -> bool {
        self.rows < 128
    }
    fn on(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let r = glass(self.left);
        (((x - r.x) * 1.28).clamp(0., 255.), ((y - r.y) * 1.28).clamp(0., 191.))
    }
    fn drawn(&mut self, c: &mut Canvas, at: (f32, f32), first: bool) {
        let (x, y) = (at.0 as i32, at.1 as i32);
        if self.tool == Glitter {
            if first {
                c.begin();
                self.last = None;
            }
            let s = 1 + (self.size == 2) as i32;
            if self.last.is_none_or(|(a, b)| (x - a).abs() + (y - b).abs() >= 7 * s) {
                self.last = Some((x, y));
                self.dust = self.dust.wrapping_mul(1664525).wrapping_add(1013904223 ^ (x * 211 + y) as u32);
                let (dust, far) = (self.dust, 4 + 4 * self.size as i32);
                let by = |n: u32| (dust >> n) as i32 % (2 * far + 1) - far;
                // dust all along, a flake now and then
                let shades = [[5, 0], [1, 3], [8, 0]][self.sparks / 4];
                for (n, dye) in [(6, PENS[0]), (11, PENS[shades[0]]), (16, PENS[shades[1]])] {
                    let grain = s as usize + (dust >> n & 1) as usize;
                    c.paste(&[dye; 9][..grain * grain], grain, x + by(n) * 3 / 2, y + by(n + 3) * 3 / 2, 1);
                }
                if dust >> 28 < 7 || first {
                    let mut dots = [0; 81];
                    for (i, v) in dots.iter_mut().enumerate() {
                        *v = inks::glitter(self.sparks, i % 9, i / 9)
                    }
                    let t = s + (self.size > 0 && dust >> 5 & 1 == 0) as i32;
                    c.paste(&dots, 9, x + by(4) - 4 * t, y + by(9) - 4 * t, t as u8);
                }
            }
        } else {
            let (x, y) = ((at.0 * 16.) as i32, (at.1 * 16.) as i32);
            if first {
                let pen = canvas::Pen {
                    ink: if self.pen == 11 { canvas::ink::ERASER } else { canvas::ink::PEN },
                    size: [2, 4, 8][self.size],
                    mirror: false,
                    color: PENS[self.pen],
                    seed: 31,
                };
                c.stroke(&pen, x, y);
            } else {
                c.stroke_to(x, y)
            }
        }
    }
    /// Words have a size of their own: what suits a sticker is too small to be read.
    fn size(&self) -> usize {
        if self.tool == Text {
            self.letters
        } else {
            self.size
        }
    }
    fn place(&mut self, c: &mut Canvas, at: (f32, f32)) -> bool {
        let label = self.tool == Text;
        let sticker = if label { None } else { self.sticker };
        let word = if label { self.word.stamp(self.letters, self.pen) } else { None };
        let Some((w, h, dots)) = (if label { word.as_ref() } else { sticker.and_then(|n| self.stamps.get(n)) }) else {
            return false;
        };
        let scale = if label { self.word.look(self.letters).map_or(1, |l| l.1) } else { self.size + 1 };
        let x = (at.0 as i32 - (*w * scale / 2) as i32).clamp(0, W.saturating_sub(*w * scale) as i32);
        let y = (at.1 as i32 - (*h * scale / 2) as i32).clamp(0, H.saturating_sub(*h * scale) as i32);
        if !c.begin() {
            return false;
        }
        c.paste(dots, *w, x, y, scale as u8);
        c.end();
        self.record(Change::Ink(sticker));
        if let Some(n) = sticker {
            self.used |= 1 << n;
            self.sticker = None;
        }
        true
    }
    pub fn lettering(&mut self, p: &kit::Pen) {
        let Some(d) = &mut self.draft else { return };
        if d.rendered == Some(d.editor.changes()) {
            return;
        }
        if d.editor.text().bytes().filter(|&b| b == b'\n').count() > 4 {
            d.rendered = Some(d.editor.changes());
            d.stamp = None;
            return;
        }
        let points = letters::points(p.t, Font::Bold, d.editor.text(), 240.);
        d.rendered = (!p.t.waits()).then_some(d.editor.changes());
        d.stamp = Written::new(points);
    }
    fn turn(&mut self, redo: bool, c: &mut Canvas, p: &mut Print) -> bool {
        if c.is_busy() {
            return false;
        }
        let Some(v) = (if redo { self.undone.pop() } else { self.history.pop() }) else { return false };
        let back = match v {
            Change::Style(a, b) => {
                let old = Change::Style(p.frame, p.film);
                (p.frame, p.film) = (a, b);
                old
            }
            Change::Ink(s) => {
                if !(if redo { c.redo() } else { c.undo() }) {
                    return false;
                }
                if let Some(n) = s {
                    if redo {
                        self.used |= 1 << n;
                        if self.sticker == Some(n) {
                            self.sticker = None
                        }
                    } else {
                        self.used &= !(1 << n)
                    }
                }
                v
            }
        };
        if redo {
            self.history.push(back)
        } else {
            self.undone.push(back)
        }
        true
    }
    pub fn keys(&mut self, hand: &kit::Hand, i: &Input, fixed: bool) -> kit::Hand {
        self.start();
        let k = hand.keys.again;
        if i.touch.is_some() {
            self.cap = None;
            self.point = None;
        }
        if let Some((x, y)) = self.point {
            let dx = (k.has(Keys::RIGHT) as i32 - k.has(Keys::LEFT) as i32) as f32 * 4.;
            let dy = (k.has(Keys::DOWN) as i32 - k.has(Keys::UP) as i32) as f32 * 4.;
            let r = glass(self.left);
            self.point = Some(((x + dx).clamp(r.x, r.x + r.w - 1.), (y + dy).clamp(r.y, r.y + r.h - 1.)));
        } else if k.has(DIR) && !i.keys.has(Keys::A) {
            let places =
                controls(self.left, self.right, fixed).map(|(_, r)| r).chain(core::iter::once(glass(self.left)));
            self.cap = Some(nearest(places, self.cap.unwrap_or(slot(0)), k));
        }
        if hand.keys.down.has(Keys::A) && self.point.is_none() && self.cap.is_none_or(|v| v == glass(self.left)) {
            self.point = Some(glass(self.left).middle());
            self.cap = None;
        }
        self.cross.step(&Input {
            touch: if i.keys.has(Keys::A) { self.point.or_else(|| self.cap.map(|r| r.middle())) } else { None },
            ..*i
        });
        if self.point.is_some() || self.cap.is_some() {
            self.cross
        } else {
            *hand
        }
    }
}
impl Booth {
    pub fn change(&mut self, key: Key, m: &Moment) {
        let ed = &mut self.edit;
        let Some(e) = &mut self.easel else { return };
        let old = (self.print.frame, self.print.film);
        match key {
            Key::Undo | Key::Redo => {
                if ed.turn(key == Key::Redo, &mut e.canvas, &mut self.print) {
                    self.keeper.touched();
                    self.prints.stale()
                }
            }
            Key::Tool(tool) => {
                ed.tool = tool;
                if tool == Text {
                    ed.write(m)
                }
            }
            Key::Size if ed.tool == Text => ed.letters = (ed.letters + 1) % 3,
            Key::Size => ed.size = (ed.size + 1) % 3,
            Key::Next => {
                if ed.tool == Sticker {
                    ed.page = (ed.page + 1) % ed.sheets()
                } else if ed.tool == Text {
                    ed.write(m)
                } else {
                    ed.tool = Sticker
                }
            }
            Key::Sample(n) => match ed.tool {
                Sticker => {
                    let id = n + ed.page * 12;
                    if ed.used >> id & 1 == 0 && id < ed.stamps.len() {
                        ed.sticker = Some(id)
                    }
                }
                Text | Pen => {
                    ed.pen = n;
                }
                Glitter => ed.sparks = n,
                Frame => self.print.frame = n,
                Film => self.print.film = n,
            },
            _ => {}
        }
        if old != (self.print.frame, self.print.film) {
            if !matches!(key, Key::Undo | Key::Redo) {
                ed.record(Change::Style(old.0, old.1))
            }
            self.row = 0;
            self.keeper.touched();
            self.prints.stale()
        }
    }
    pub fn decorate(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let left = m.model.setting(ft_view::Setting::LeftHand) == 1;
        (self.edit.left, self.edit.right) = (left, m.model.words().tongue.from_right());
        self.edit.fetch(out);
        if let Some(d) = &mut self.edit.draft {
            let (done, mut draw) = d.step(m, i, &self.hand, &mut self.noise, out);
            draw |= self.bar.step(m, &self.hand, out);
            let done = if core::mem::take(&mut self.bar.back) { Some(false) } else { done };
            if let Some(done) = done {
                if done {
                    self.edit.word.set(d.stamp.take())
                } else if self.edit.word.is_empty() {
                    self.edit.tool = Sticker
                }
                self.edit.written = self.edit.draft.take().map(|d| d.editor);
                self.edit.cap = None;
                return true;
            }
            return draw;
        }
        let mut draw = self.edit.tray.step(m, &self.hand);
        let keys = self.hand.keys.down;
        if core::mem::take(&mut self.edit.tray.back) || keys.has(Keys::B) {
            if self.nib.is_some() {
                self.hand_in(out);
            }
            self.edit.loose = None;
            if self.edit.point.take().is_none() {
                self.keeper.leave();
            }
            return true;
        }
        let hand = self.edit.keys(&self.hand, i, self.print.fixed);
        let f = hand.finger;
        let area = glass(left);
        let ed = &mut self.edit;
        let Some(e) = &mut self.easel else { return false };
        let c = &mut e.canvas;
        draw |= self.hand.keys.again.has(DIR | Keys::A);
        if f.phase == Phase::Down && area.has(f.at.0, f.at.1) && !c.is_busy() {
            match ed.tool {
                Pen | Glitter => {
                    let mut n = Nib::default();
                    n.begin(ed.on(f.at));
                    self.nib = Some(n);
                    self.noise.make(m, i, out, kit::Sound::Pencil);
                }
                Sticker | Text => ed.loose = Some(f.at),
                _ => {}
            }
        }
        if let Some(n) = &mut self.nib {
            let at = ed.on(f.at);
            let mut draw_one = |xy, first| {
                ed.drawn(c, xy, first);
                draw = true
            };
            match f.phase {
                Phase::Held => {
                    n.go(at, &mut draw_one);
                    if f.ms >= 48 {
                        n.rests(&mut draw_one)
                    }
                }
                Phase::Up | Phase::None => {
                    n.end(&mut draw_one);
                    if ed.tool == Glitter {
                        c.end()
                    } else {
                        c.stroke_ends()
                    }
                    self.nib = None;
                    ed.record(Change::Ink(None));
                    self.keeper.touched();
                    self.prints.stale();
                }
                _ => {}
            }
            return draw;
        }
        let hit = |(x, y)| controls(left, ed.right, self.print.fixed).find(|(_, r)| r.has(x, y)).map(|v| v.0);
        let did = self.press.step(&f, hit);
        if let Did::Down(Key::Sample(n)) = did {
            if ed.tool == Sticker {
                let id = n + ed.page * 12;
                if id < ed.stamps.len() && ed.used >> id & 1 == 0 {
                    ed.sticker = Some(id);
                    ed.loose = Some(f.at);
                    self.press.forget();
                    self.noise.make(m, i, out, kit::Sound::Tape)
                }
            }
        }
        if ed.loose.is_some() {
            let at = if f.far > 4. { f.at } else { f.from };
            draw |= ed.loose != Some(at) || matches!(f.phase, Phase::Down | Phase::Up);
            ed.loose = Some(at);
            if !f.is_down() {
                ed.loose = None;
                if area.has(at.0, at.1) && ed.place(c, ed.on(at)) {
                    self.keeper.touched();
                    self.prints.stale();
                    self.noise.make(m, i, out, kit::Sound::Stamp);
                }
            }
            return draw;
        }
        match did {
            Did::Down(_) => self.noise.make(m, i, out, kit::Sound::Rubber),
            Did::Tap(key) => self.act(key, m),
            _ if keys.has(Keys::X) => self.act(Key::Undo, m),
            _ if keys.has(Keys::Y) => self.act(Key::More, m),
            _ => {}
        }
        draw | self.press.moves(m.dt) | (did != Did::Nothing)
    }
}
/// Place, date, song, undo: where they lie unless a language has longer words
const ROW: [Rect; 4] = [
    Rect::new(17., 12., 64., 28.),
    Rect::new(87., 12., 64., 28.),
    Rect::new(157., 12., 64., 28.),
    Rect::new(227., 12., 88., 28.),
];
pub struct Draft {
    board: kit::Board,
    pub editor: kit::Editor,
    press: kit::Press<usize>,
    row: [Rect; 4],
    cap: Option<Rect>,
    cross: kit::Hand,
    rendered: Option<u32>,
    stamp: Option<Written>,
    writing: kit::Writing,
}
impl Draft {
    fn new(m: &Moment, written: Option<kit::Editor>) -> Self {
        Self {
            board: kit::Board::new(kit::tongue(m)),
            editor: written.unwrap_or_else(|| kit::Editor::new(60)),
            press: Default::default(),
            row: ROW,
            cap: None,
            cross: Default::default(),
            rendered: None,
            stamp: None,
            writing: kit::Writing::lines(Rect::new(62., 74., 276., 92.), Font::Bold, 19.),
        }
    }
    fn step(
        &mut self,
        m: &Moment,
        i: &Input,
        hand: &kit::Hand,
        sound: &mut kit::Noise,
        out: &mut Vec<Intent>,
    ) -> (Option<bool>, bool) {
        let k = hand.keys.again;
        let mut draw = false;
        if i.touch.is_some() {
            self.cap = None
        }
        if k.has(DIR) && !i.keys.has(Keys::A) {
            self.cap =
                Some(nearest(self.board.places().into_iter().chain(self.row), self.cap.unwrap_or(self.row[0]), k));
            draw = true;
        }
        self.cross.step(&Input { touch: self.cap.filter(|_| i.keys.has(Keys::A)).map(|r| r.middle()), ..*i });
        let h = if self.cap.is_some() { &self.cross } else { hand };
        draw |= self.board.step(m, i, h, sound, out, &mut self.editor);
        let did = self.press.step(&h.finger, |(x, y)| self.row.iter().position(|r| r.has(x, y)));
        let mut ends = None;
        if hand.keys.down.has(Keys::B) {
            ends = Some(false)
        }
        if (hand.keys.down.has(Keys::X) || did == Did::Tap(0)) && self.stamp.is_some() {
            ends = Some(true)
        }
        if did == Did::Tap(1) {
            let d = m.model.status().date;
            self.editor.insert(&format!("{:04}.{:02}.{:02}", d.year, d.month, d.day));
        }
        if did == Did::Tap(2) {
            let title = m.model.now().title;
            for ch in title.chars().take(60) {
                if !self.editor.insert(ch.encode_utf8(&mut [0; 4])) {
                    break;
                }
            }
        }
        if did == Did::Tap(3) {
            self.editor.undo();
        }
        (ends, draw | self.press.moves(m.dt) | (did != Did::Nothing))
    }
    pub fn draw(&mut self, p: &mut kit::Pen) {
        self.board.draw(p);
        let mut names = [p.tr("놓기", "Place"), p.tr("날짜", "Date"), p.tr("곡", "Song"), p.tr("되돌리기", "Undo")];
        loop {
            let wishes = [0, 1, 2, 3].map(|i| (names[i], if names[i].is_empty() { 48. } else { ROW[i].w }));
            self.row.copy_from_slice(&kit::beside(p.t, Rect::new(6., 12., 308., 28.), &wishes));
            let cut = |i: usize| p.t.width(Font::Small, names[i]) as f32 + 18. > self.row[i].w;
            if names[3].is_empty() || !(0..4).any(cut) {
                break;
            }
            // no room for four long words: the arrow of the tray stands for the last one
            names[3] = "";
        }
        if p.from_right() {
            self.row = self.row.map(|r| r.turned(320.))
        }
        for (i, name) in names.into_iter().enumerate() {
            let (r, feel) = (self.row[i], self.press.feel(i));
            if name.is_empty() {
                let at = (r.middle().0 - 16., r.y + feel.down as u8 as f32);
                p.l.sprite(&crate::art::paint::UNDO, at.0, at.1, Rgba::WHITE, 0.);
            } else {
                kit::button(p, r, name, feel)
            }
        }
        if let Some(r) = self.cap {
            kit::circle(p, r.inset(4.), 0, 1.)
        }
    }
    pub fn above(&mut self, p: &mut kit::Pen) {
        let paper = Rect::new(43., 51., 314., 138.);
        kit::paper(p, paper, kit::Stock::Cream, kit::Ruling::Lines(19.), 22.);
        kit::tape(p, (202., 54.), -0.08, 3);
        self.writing.fit(p, &mut self.editor);
        self.writing.draw(p, &self.editor, kit::INK, true);
        if self.stamp.is_none() && !self.editor.is_empty() {
            // tr: the text does not fit onto the print
            p.hand((67., 166.), 0., 240., kit::RED, p.tr("너무 김", "Too long"))
        }
    }
}

fn sample(p: &mut kit::Pen, n: usize, r: Rect, tint: Rgba) {
    let uv = Rect::new((n % 3 * 32) as f32, (n / 3 * 32) as f32, 32., 32.);
    p.l.quad(SAMPLES, Blend::Alpha, draw::corners(r), draw::corners(uv), [tint; 4], [0.; 4]);
}
impl Booth {
    pub fn desk(&mut self, p: &mut kit::Pen) {
        if let Some(d) = &mut self.edit.draft {
            d.draw(p);
            self.bar.draw(p);
            return;
        }
        let ed = &self.edit;
        let left = ed.left;
        let r = glass(left);
        kit::paper(p, r.inset(-4.), kit::Stock::White, kit::Ruling::Plain, 0.);
        draw::photo(p.l, r);
        let sheet = Rect::new(cell(left, 0).x - 3., 5., 102., 190.);
        kit::paper(p, sheet, kit::Stock::Cream, kit::Ruling::Plain, 0.);
        kit::tape(p, (sheet.x + 45., 7.), -0.02, 5);
        for n in 0..ed.rows / 32 * 3 {
            let at = cell(left, n);
            let empty = ed.tool == Sticker && ed.used >> (n + ed.page * 12) & 1 != 0;
            if empty {
                sample(p, n, at, Rgba::hex(0xcaa875).fade(0.25))
            } else {
                sample(p, n, at.moved(1., 1.), Rgba::BLACK.fade(0.19));
                sample(p, n, at, Rgba::WHITE)
            }
        }
        if let Some(n) = ed.pick(&self.print) {
            kit::circle(p, cell(left, n).inset(0.5), n as u32, 1.)
        }
        let name = match ed.tool {
            Sticker => p.tr("스티커", "Stickers"),
            // tr: draws on the photo
            Pen => p.tr("펜", "Pen"),
            // tr: a pen with glitter
            Glitter => p.tr("반짝이", "Glitter"),
            // tr: letters written onto the photo
            Text => p.tr("글씨", "Text"),
            // tr: borders round the photo
            Frame => p.tr("프레임", "Frames"),
            // tr: the colours of kinds of film
            Film => p.tr("필름", "Film"),
        };
        p.t.label(p.l, Font::Small, Rect::new(sheet.x + 4., 136., 94., 19.), ft_draw::Align::Middle, kit::INK, name);
        for (key, r) in controls(left, ed.right, self.print.fixed).take(4) {
            let text = match key {
                Key::Undo => p.tr("되돌리기", "Undo"),
                // tr: the opposite of Undo, narrow
                Key::Redo => p.tr("다시", "Redo"),
                Key::Size => "",
                _ => match ed.tool {
                    Sticker => p.tr("다음", "Next"),
                    Text => p.tr("글쓰기", "Write"),
                    _ => p.tr("스티커", "Stickers"),
                },
            };
            let feel = self.press.feel(key);
            kit::button(p, r, text, feel);
            if key == Key::Size {
                for (i, (x, k)) in [(6.5, 0.26), (16., 0.36), (28., 0.48)].into_iter().enumerate() {
                    let c = if i == ed.size() { Rgba::WHITE } else { Rgba::hex(0xb48a90).fade(0.5) };
                    p.l.turned(&art::booth::HEART, r.x + 3. + x, r.y + 14.5 + feel.down as u8 as f32, 0., k, c, 0.);
                }
            }
        }
        ed.tray.draw(p);
        for (n, tool) in TOOLS.into_iter().enumerate() {
            if self.print.fixed && matches!(tool, Frame | Film) {
                continue;
            }
            let (x, y) = slot(n).middle();
            let rise = if ed.tool == tool { 8. } else { 0. };
            let y = y - rise + 3. * self.press.feel(Key::Tool(tool)).t;
            let shape = match tool {
                Pen => tools::Tool::Pen,
                Text => tools::Tool::Words,
                Sticker => tools::Tool::Stamp,
                Glitter => tools::Tool::Spray,
                Frame | Film => {
                    let r = Rect::new(x - 17., y - 12., 34., 25.);
                    let ink = if tool == Frame { Rgba::hex(0xf7749c) } else { kit::INK };
                    p.l.rect(r.moved(1., 2.), Rgba::BLACK.fade(0.2), 0.);
                    p.l.rect(r, ink, 0.);
                    p.l.rect(r.inset(4.), Rgba::hex(0xffecbd), 0.);
                    if tool == Frame {
                        p.l.turned(&art::booth::HEART, x, y, -0.14, 0.62, Rgba::WHITE, 0.)
                    } else {
                        for i in 0..7 {
                            for v in [-11., 9.] {
                                p.l.rect(Rect::new(x - 15. + i as f32 * 4.5, y + v, 2., 2.), Rgba::WHITE, 0.)
                            }
                        }
                        for i in 0..3 {
                            p.l.rect(Rect::new(x - 12. + i as f32 * 8., y - 7., 7., 14.), tools::shown(PENS[6 + i]), 0.)
                        }
                    }
                    continue;
                }
            };
            let look = match shape {
                tools::Tool::Pen => &art::paint::PEN,
                tools::Tool::Spray => &art::paint::SPRAY,
                tools::Tool::Stamp => &art::paint::STAMP,
                _ => tools::block(p),
            };
            p.l.turned(look, x + 1., y + 3., -0.09, 0.73, Rgba::BLACK.fade(0.3), 0.);
            p.l.turned(look, x, y + 1., -0.09, 0.73, Rgba::WHITE, 0.);
            if tool == Pen || tool == Glitter {
                p.l.turned(
                    if tool == Pen { &art::paint::PEN_DYE } else { &art::paint::SPRAY_DYE },
                    x,
                    y + 1.,
                    -0.09,
                    0.73,
                    tools::shown(PENS[ed.pen]),
                    0.,
                );
            }
            if tool == Glitter {
                p.l.turned(&art::booth::STARS, x + 1., y + 2., -0.45, 0.45, Rgba::WHITE, 0.)
            }
        }
        kit::button(p, draw::MORE, p.tr("더", "More"), self.press.feel(Key::More));
        if let Some(r) = ed.cap {
            kit::circle_with(p, r.inset(3.), 1, 1., kit::RED)
        }
        if let Some((x, y)) = ed.point {
            for (u, v, w, h) in [(-9., 0., 19., 1.), (0., -9., 1., 19.)] {
                let r = Rect::new(x + u, y + v, w, h);
                p.l.rect(r.inset(-1.), kit::INK, 0.);
                p.l.rect(r, Rgba::WHITE, 0.);
            }
        }
        if let (Some(at), Some(n)) = (ed.loose, ed.pick(&self.print)) {
            if ed.tool == Sticker {
                let s = (ed.size + 1) as f32 * 25. * ed.reach(n + ed.page * 12);
                let r = Rect::new(at.0 - s / 2., at.1 - s / 2., s, s);
                sample(p, n, r.moved(3., 4.), Rgba::BLACK.fade(0.35));
                sample(p, n, r, Rgba::WHITE)
            } else if let Some(((w, h, _), k)) = ed.word.look(ed.letters) {
                let k = k as f32 / 1.28;
                let r = Rect::new(at.0 - *w as f32 * k / 2., at.1 - *h as f32 * k / 2., *w as f32 * k, *h as f32 * k);
                let uv = draw::corners(Rect::new(0., 0., *w as f32, *h as f32));
                p.l.quad(WORD, Blend::Alpha, draw::corners(r.moved(3., 4.)), uv, [Rgba::BLACK.fade(0.35); 4], [0.; 4]);
                p.l.quad(WORD, Blend::Alpha, draw::corners(r), uv, [Rgba::WHITE; 4], [0.; 4]);
            }
        }
    }
}
