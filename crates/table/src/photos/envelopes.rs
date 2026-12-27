// SPDX-License-Identifier: GPL-3.0-only
//! The envelopes of the photo shop on the mat, one for every place with pictures: two prints look out of each, its name is
//! written on it, and above lies the chosen one with what the shop's form asks for.
use super::{
    chance,
    find::{Envelope, Finder, What},
    prints::Prints,
    Open, Thing, HIGH,
};
use crate::{
    art::photos as art,
    kit::{self, Hand, Pen, Press},
    spread::Roll,
};
use alloc::{format, string::String, vec::Vec};
use ft_base::Error;
use ft_draw::{texels, Font, Rect, Rgba};
use ft_view::{input::Phase, words::Words, Intent};

/// Brown ink on yellow paper
pub const PRINT: Rgba = Rgba::hex(0x5A3A12);
const ACROSS: usize = 3;
const STEP: (f32, f32) = (102.0, 98.0);
const FIRST: (f32, f32) = (58.0, 64.0);

/// What is written on it
pub fn name<'e>(e: &'e Envelope, w: &Words) -> &'e str {
    match e.what {
        What::Camera => w.tr("카메라", "Camera"), // tr: photos of the console's camera
        What::Drawer => w.drawer,
        // what lies loose on the card
        _ if e.name().is_empty() => "SD",
        _ => e.name(),
    }
}
#[derive(Default)]
pub struct Shop {
    all: Vec<Envelope>,
    finder: Option<Finder>,
    pub chosen: usize,
    /// The folder that was looked at last time: its envelope is the chosen one as soon as it is found.
    pub last: String,
    /// The folders that had pictures last time
    pub known: Vec<String>,
    /// Somebody has chosen one.
    touched: bool,
    roll: Roll,
    /// How much of the envelopes is gone while the prints of one of them lie there
    away: f32,
    closing: bool,
}
impl Shop {
    pub fn begin(&mut self, out: &mut Vec<Intent>) {
        if self.finder.is_none() {
            self.all.clear();
            (self.chosen, self.touched) = (0, false);
            self.finder = Some(Finder::new(&self.known, out));
        }
    }
    /// All of them are found, and they are others than last time: true once.
    pub fn learned(&mut self) -> bool {
        if self.finder.as_ref().is_none_or(|f| !f.over || f.failed.is_some()) {
            return false;
        }
        let now = || self.all.iter().filter(|e| e.what == What::Folder).filter_map(|e| e.dirs.first());
        let other = !self.known.iter().eq(now());
        if other {
            self.known = now().cloned().collect();
        }
        other
    }
    pub fn chosen(&self) -> Option<&Envelope> {
        self.all.get(self.chosen)
    }
    pub fn opened(&mut self) {
        if let Some(d) = self.chosen().and_then(|e| e.dirs.first()) {
            self.last = d.clone();
        }
    }
    /// The prints go back into their envelope.
    pub fn leaves(&mut self, o: &Open) {
        self.closing = true;
        // it may have been opened by somebody else
        let path = &o.look.viewer.current().path;
        self.chosen = self.all.iter().position(|e| e.holds(path)).unwrap_or(self.chosen);
    }
    pub fn is_closing(&self) -> bool {
        self.closing
    }
    pub fn lies_again(&mut self) -> bool {
        self.closing && self.away == 0.0 && {
            self.closing = false;
            true
        }
    }
    /// How much of the envelopes is to be seen
    pub fn goes(&self) -> f32 {
        1.0 - self.away
    }
    /// `open`: the prints of one of them lie there.
    pub fn step(&mut self, dt: f32, open: bool) -> bool {
        let mut news = false;
        if let Some(f) = self.finder.as_mut().filter(|f| !f.over) {
            let was = self.all.len();
            news = f.step(&mut self.all);
            if self.all.len() > was {
                if let Some(i) = self.all[was..].iter().position(|e| e.dirs.first() == Some(&self.last)) {
                    if !self.touched && !open {
                        self.chosen = was + i;
                        self.see();
                    }
                }
            }
        }
        news | kit::toward(&mut self.away, (open && !self.closing) as u8 as f32, dt, 0.24)
    }
    pub fn leave(&mut self) {
        if let Some(f) = self.finder.take() {
            f.stop();
        }
    }
    fn end(&self) -> f32 {
        (self.all.len().div_ceil(ACROSS) as f32 * STEP.1 + 14.0 - HIGH).max(0.0)
    }
    fn see(&mut self) {
        let y = (self.chosen / ACROSS) as f32 * STEP.1;
        self.roll.see(y, y + STEP.1 + 14.0, HIGH, self.end());
    }
    /// The middle of the upper edge of its pocket
    fn spot(&self, i: usize) -> (f32, f32) {
        let (c, r) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        let x = FIRST.0 + c * STEP.0 + 3.0 * chance(i, 5);
        (libm::roundf(x), libm::roundf(FIRST.1 + r * STEP.1 + 4.0 * chance(i, 6) - self.roll.at))
    }
    fn about(&self) -> core::ops::Range<usize> {
        let row = |y: f32| (libm::floorf((self.roll.at + y) / STEP.1)).max(0.0) as usize * ACROSS;
        let all = self.all.len();
        row(-10.0).min(all)..(row(HIGH) + ACROSS).min(all)
    }
    /// The small prints that look out of them
    pub fn seen(&self) -> impl Iterator<Item = &str> {
        let chosen = self.chosen().into_iter();
        chosen.chain(&self.all[self.about()]).flat_map(|e| e.first.iter().map(|f| f.as_str()))
    }
    pub fn hit(&self, (x, y): (f32, f32)) -> Option<usize> {
        self.about().find(|&i| {
            let (u, v) = self.spot(i);
            (x - u).abs() < 48.0 && (-36.0..58.0).contains(&(y - v))
        })
    }
    /// The pen pushes them, the cross goes from one to the next.
    pub fn hand(&mut self, hand: &Hand, press: &mut Press<Thing>, x: i32, y: i32, dt: f32) -> bool {
        let (f, end) = (hand.finger, self.end());
        self.touched |= f.is_down() || (x, y) != (0, 0);
        match f.phase {
            Phase::Down if f.at.1 < HIGH => self.roll.down(f.at.1),
            Phase::Held if f.far > 8.0 => {
                press.forget();
                self.roll.hold(f.at.1, end);
            }
            Phase::Up => _ = self.roll.let_go(if f.far > 8.0 { f.speed().1 } else { 0.0 }),
            Phase::None => _ = self.roll.let_go(0.0),
            _ => {}
        }
        let to = self.chosen as i32 + x + y * ACROSS as i32;
        let moved = to != self.chosen as i32 && (0..self.all.len() as i32).contains(&to);
        if moved {
            self.chosen = to as usize;
            self.see();
        }
        self.roll.step(dt, end) && (f.far > 8.0 || !f.is_down()) || moved
    }

    pub fn bottom(&self, p: &mut Pen, prints: Option<&Prints>, press: &Press<Thing>) {
        let much = self.goes();
        let white = Rgba::WHITE.fade(much);
        if self.all.is_empty() {
            // an empty envelope
            let (x, y) = (160.0, 92.0);
            kit::shadow(p, Rect::new(x - 46.0, y - 20.0, 92.0, 76.0), 1.5);
            p.l.sprite(&art::INSIDE, x - 46.0, y - 21.0, white, 0.0);
            p.l.sprite(&art::POCKET, x - 46.0, y, white, 0.0);
            return;
        }
        // each kind of thing for all of them, so that the picture chip changes its texture only a few times
        let up = |i: usize| {
            let feel = press.feel(Thing::Print(i));
            (if i == self.chosen { 3.0 } else { 0.0 }) - 2.0 * feel.t
        };
        let spots = || self.about().map(|i| (i, self.spot(i), up(i)));
        for (_, (x, y), up) in spots() {
            let at = Rect::new(x - 46.0, y - 20.0, 92.0, 76.0);
            let r = at.inset(-4.0 - up.max(0.0)).moved(0.8 + up * 0.5, 1.2 + up * 0.8);
            p.l.nine(&crate::art::table::SHADOW, r, kit::SHADE.fade(much), 0.0);
        }
        for (_, (x, y), up) in spots() {
            p.l.sprite(&art::INSIDE, x - 46.0, y - 21.0 - up, white, 0.0);
        }
        if let Some(prints) = prints {
            for (i, (x, y), up) in spots() {
                // the first one lies before the second
                for (k, f) in self.all[i].first.iter().enumerate().rev() {
                    let s = prints.get(f);
                    let (dx, dy) = if k == 0 { (-10.0, -3.0) } else { (13.0, -6.0) };
                    let turn = (if k == 0 { -0.05 } else { 0.10 }) + 0.05 * chance(i, 7 + k as u32);
                    let mid = (x + dx, y - up + dy);
                    let at = ft_draw::corners(&s, mid.0, mid.1, turn, 0.9);
                    p.l.card(s.tex, at, texels(&s), white, [0.0; 4]);
                }
            }
        }
        for (_, (x, y), up) in spots() {
            p.l.sprite(&art::POCKET, x - 46.0, y - up, white, 0.0);
        }
        if much > 0.5 {
            for (i, (x, y), up) in spots() {
                let e = &self.all[i];
                let n = name(e, p.words);
                p.hand_on((x - 39.0, y + 9.0 - up), 0.0, 62.0, PRINT, n);
                let n = format!("{}", e.count);
                p.write_large(Font::Pen, (x - 39.0, y + 26.0 - up), 0.0, 0.8, PRINT.fade(0.75), &n);
            }
        }
    }
    /// The chosen one as it was handed over the counter
    pub fn top(&self, p: &mut Pen, prints: Option<&Prints>, failed: Option<Error>) {
        let (x, y) = (74.0, 80.0);
        kit::shadow(p, Rect::new(x, y - 48.0, 252.0, 194.0), 2.0);
        p.l.sprite(&art::INSIDE_LARGE, x, y - 48.0, Rgba::WHITE, 0.0);
        let e = self.chosen();
        if let (Some(e), Some(prints)) = (e, prints) {
            for (k, f) in e.first.iter().enumerate().rev() {
                let s = prints.get(f);
                let (dx, dy, turn) = if k == 0 { (88.0, 8.0, -0.045) } else { (158.0, 2.0, 0.07) };
                let at = ft_draw::corners(&s, x + dx, y + dy, turn, 2.1);
                p.l.card(s.tex, at, texels(&s), Rgba::WHITE, [0.0; 4]);
            }
        }
        p.l.sprite(&art::POCKET_LARGE, x, y, Rgba::WHITE, 0.0);
        // from the right it begins beside the button, not under it
        p.turn(2.0 * x + 212.0);
        let head = p.tr("사진", "Photos");
        p.t.draw(p.l, Font::Title, x + 18.0, y + 12.0, PRINT, head);
        // tr(*): on an envelope with photos: its name, how many there are, the folder they come from
        let what = [p.tr("이름", "Name"), p.tr("매수", "Prints"), p.tr("곳", "From")];
        let said = e.map(|e| [name(e, p.words).into(), format!("{}", e.count), String::from(e.place())]);
        // the counter wrote a nought when there was nothing to put in
        let over = self.finder.as_ref().is_none_or(|f| f.over);
        let said = said.or_else(|| over.then(|| [String::new(), "0".into(), String::new()]));
        for (i, w) in what.into_iter().enumerate() {
            let y = y + 40.0 + 22.0 * i as f32;
            p.t.draw(p.l, Font::Small, x + 18.0, y + 3.0, PRINT, w);
            p.l.rect(Rect::new(x + 56.0, y + 16.0, 150.0, 1.0), PRINT.fade(0.45), 0.0);
            if let Some(s) = said.as_ref().map(|s| &s[i]).filter(|s| !s.is_empty()) {
                p.hand((x + 60.0, y - 3.0), 0.0, 142.0, kit::BLUE, s);
            }
        }
        p.turn_back();
        let unread = self.finder.as_ref().and_then(|f| f.failed).filter(|_| self.all.is_empty());
        if let Some(e) = failed.or(unread) {
            let s = super::why(p, e);
            kit::label(p, (200.0, 60.0), 300.0, s, -0.015);
        }
    }
}
