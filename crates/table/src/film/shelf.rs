// SPDX-License-Identifier: GPL-3.0-only
//! The shelf: tapes on their sides, one on the other, their backs towards the hand. How long each of them is stands in the file, so
//! those that are seen are looked into, one after the other.
use super::memo::{mark, Memo};
use crate::{
    art::film as art,
    kit::{self, Finger, Pen},
    spread::Roll,
    work::{self, Asked},
};
use alloc::{string::String, vec::Vec};
use ft_base::{files, Error, Res};
use ft_draw::{Align, Font, Rect, Rgba};
use ft_video::can::Plan;
use ft_view::{input::Phase, Intent, Model};

/// Upper edge of the board on which they lie, and the room for each
pub const BOARD: f32 = 203.0;
const HIGH: f32 = 33.0;
const TOP: f32 = 5.0;
/// So many are remembered: enough for a shelf that is pushed up and down
const KNOWN: usize = 96;
/// Milliseconds until a card that did not answer is asked again
const LATER: u32 = 5_000;

/// What stands on a label
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Facts {
    pub ms: u32,
    pub size: (u16, u16),
    /// Only half of its points each way are shown: all of them would take too long.
    pub half: bool,
    /// It is more than this console can show; that much would do.
    pub best: Option<(u16, u16, &'static str)>,
    /// It was tried all the same, and there was no picture.
    pub vain: bool,
}
#[derive(Default)]
pub struct Shelf {
    pub chosen: Option<usize>,
    /// Its mark: the list may change under it.
    key: u32,
    pub roll: Roll,
    known: Vec<(u32, Res<Facts>)>,
    asks: Option<(u32, Asked<Res<Facts>>)>,
    /// The one that is drawn out a little, and the one before it
    out: [(Option<usize>, f32); 2],
    count: usize,
    /// Milliseconds since something was asked
    rests: u32,
}
/// The file itself is no good. Anything else may be over tomorrow.
pub fn broken(e: &Error) -> bool {
    matches!(e, Error::Bad(_) | Error::Short | Error::Unsupported(_) | Error::TooBig)
}
/// `The.Long.Day_1999` as people write it
pub fn title(path: &str) -> String {
    let s = files::stem(files::name(path));
    let words = s.contains(' ');
    s.chars().map(|c| if c == '_' || c == '.' && !words { ' ' } else { c }).collect()
}
/// `1:58:20`, `4:05`
pub fn clock(s: u32) -> String {
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        alloc::format!("{h}:{m:02}:{s:02}")
    } else {
        alloc::format!("{m}:{s:02}")
    }
}
impl Shelf {
    fn end(&self) -> f32 {
        (TOP + self.count as f32 * HIGH - BOARD).max(0.0)
    }
    /// Upper edge of a tape; few of them lie on the board.
    pub fn y(&self, i: usize) -> f32 {
        let first = (BOARD - self.count as f32 * HIGH).max(TOP) - self.roll.at;
        libm::roundf(first + i as f32 * HIGH)
    }
    fn key_of(m: &dyn Model, i: usize) -> Option<u32> {
        m.film_file(i).map(|(p, n)| mark(p, n))
    }
    pub fn find(&self, m: &dyn Model, key: u32) -> Option<usize> {
        (0..self.count).find(|&i| Shelf::key_of(m, i) == Some(key))
    }
    pub fn choose(&mut self, m: &dyn Model, i: usize) {
        if let Some(key) = Shelf::key_of(m, i).filter(|_| self.chosen != Some(i) && i < self.count) {
            (self.chosen, self.key) = (Some(i), key);
            self.out = [(Some(i), 0.0), self.out[0]];
            let y = i as f32 * HIGH;
            self.roll.see(y - 4.0, y + HIGH + 4.0, BOARD - TOP, self.end());
        }
    }
    pub fn go(&mut self, m: &dyn Model, by: isize) {
        let i = self.chosen.map_or(0, |i| i.saturating_add_signed(by).min(self.count.saturating_sub(1)));
        self.choose(m, i);
    }
    /// The mark of the chosen one
    pub fn mark(&self) -> Option<u32> {
        self.chosen.map(|_| self.key)
    }
    /// Where the chosen one can be touched
    pub fn place(&self) -> Rect {
        let y = self.chosen.map_or(0.0, |i| self.y(i)).clamp(0.0, BOARD - HIGH);
        Rect::new(46.0, y, 228.0, HIGH)
    }
    pub fn facts(&self, mark: u32) -> Option<&Res<Facts>> {
        self.known.iter().find(|k| k.0 == mark).map(|k| &k.1)
    }
    #[cfg(test)]
    pub fn known(&self) -> usize {
        self.known.len()
    }
    fn know(&mut self, mark: u32, f: Res<Facts>) {
        self.known.retain(|k| k.0 != mark);
        if self.known.len() >= KNOWN {
            _ = self.known.remove(0);
        }
        self.known.push((mark, f));
    }
    /// It could not be played, whatever its beginning promised.
    pub fn fails(&mut self, mark: u32, e: Error) {
        // Leave time to read the reason even if the attempt itself took longer than LATER.
        self.rests = 0;
        match self.facts(mark) {
            Some(Ok(f)) if f.best.is_some() && broken(&e) => self.learn(mark, Facts { vain: true, ..*f }),
            _ => self.know(mark, Err(e)),
        }
    }
    pub fn learn(&mut self, mark: u32, f: Facts) {
        self.know(mark, Ok(f));
    }
    /// What the library has, and what the card says. True when something has come.
    pub fn look(&mut self, m: &dyn Model, memo: &Memo, dt: u32, out: &mut Vec<Intent>) -> bool {
        let mut new = self.count(m, memo);
        self.rests = self.rests.saturating_add(dt);
        if let Some((mark, answer)) = self.asks.as_ref().and_then(|(k, a)| Some((*k, a.take()?))) {
            self.asks = None;
            self.know(mark, answer);
            new = true;
        }
        if self.asks.is_none() {
            let first = (self.roll.at / HIGH) as usize;
            let seen = self.chosen.into_iter().chain(first..(first + 7).min(self.count));
            let later = self.rests >= LATER;
            let open = |key| self.facts(key).is_none_or(|f| later && f.as_ref().is_err_and(|e| !broken(e)));
            let next = seen.filter_map(|i| m.film_file(i)).find(|(p, n)| open(mark(p, *n)));
            if let Some((path, size)) = next {
                self.rests = 0;
                let (path, new, key) = (String::from(path), m.status().new, mark(path, size));
                let ask = work::read(out, move |card, _| {
                    let film = ft_video::Film::open(card.open(&path)?, files::name(&path))?;
                    let info = film.info();
                    let plan = info.plan(new, new);
                    let near = info.plan(new, false);
                    let ok = plan.plan != Plan::Refuse || near.plan != Plan::Refuse;
                    if !ok && !info.video().is_some_and(ft_video::Video::software) {
                        return Err(Error::Unsupported("video"));
                    }
                    let ms = (info.duration / 1000).clamp(0, u32::MAX as i64) as u32;
                    Ok(Facts {
                        ms,
                        size: (info.width, info.height),
                        half: plan.half,
                        best: (!ok).then_some((plan.width, plan.height, plan.what)),
                        vain: plan.too_large,
                    })
                });
                self.asks = Some((key, ask));
            }
        }
        new
    }
    /// While the card is read the pile grows. The chosen tape stays the same one, and where it is; it may be under the pen.
    fn count(&mut self, m: &dyn Model, memo: &Memo) -> bool {
        let was = self.chosen.map(|i| (i, self.y(i)));
        let many = core::mem::replace(&mut self.count, m.films());
        if many == self.count && was.is_none_or(|w| Shelf::key_of(m, w.0) == Some(self.key)) {
            return false;
        }
        let Some((i, y)) = was else {
            // the one that was watched last lies there drawn out
            let last = memo.0.first().and_then(|p| self.find(m, p.mark));
            self.choose(m, last.unwrap_or(0));
            self.out[0].1 = 1.0;
            return true;
        };
        self.chosen = None;
        let Some(at) = self.find(m, self.key) else {
            self.choose(m, i.min(self.count.saturating_sub(1)));
            return true;
        };
        self.chosen = Some(at);
        self.out = [(Some(at), self.out[0].1), (None, 0.0)];
        self.roll.shift(self.y(at) - y);
        true
    }
    pub fn leave(&mut self) {
        self.asks.take().iter().for_each(|a| a.1.stop());
    }
    pub fn hit(&self, (_, y): (f32, f32)) -> Option<usize> {
        let i = libm::floorf((y - self.y(0)) / HIGH);
        (y < BOARD && i >= 0.0 && (i as usize) < self.count).then_some(i as usize)
    }
    /// The pen pushes the pile. True while something moves
    pub fn step(&mut self, dt: f32, f: &Finger) -> bool {
        match f.phase {
            Phase::Down if f.at.1 < BOARD => self.roll.down(f.at.1),
            Phase::Held if f.far > 5.0 => self.roll.hold(f.at.1, self.end()),
            Phase::Up => {
                self.roll.let_go(if f.far > 5.0 { f.speed().1 } else { 0.0 });
            }
            _ => {}
        }
        let end = self.end();
        let a = kit::toward(&mut self.out[0].1, 1.0, dt, 0.12);
        let b = kit::toward(&mut self.out[1].1, 0.0, dt, 0.12);
        self.roll.step(dt, end) | (a && self.out[0].0.is_some()) | (b && self.out[1].0.is_some())
    }
    /// `gone`: this one is in the recorder.
    pub fn draw(&self, p: &mut Pen, memo: &Memo, held: Option<u32>, gone: bool) {
        p.l.sprite(&art::SHELF, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, BOARD + 1.0)));
        let first = (self.roll.at / HIGH) as usize;
        for i in first..(first + 8).min(self.count) {
            let y = self.y(i);
            let Some((path, size)) = p.m.model.film_file(i).filter(|_| y < BOARD) else { break };
            if gone && self.chosen == Some(i) {
                continue;
            }
            let key = mark(path, size);
            let t = self.out.iter().find(|o| o.0 == Some(i)).map_or(0.0, |o| kit::ease(o.1));
            // nobody lays them down one exactly on the other
            let x = 12.0 + (key >> 9) as f32 % 5.0 - 2.0 + (held == Some(key)) as u8 as f32;
            back(p, (x, y), path, key, self.facts(key), memo, t);
        }
        p.l.clip(None);
    }
}
/// The colours of a label belong to the film.
pub fn kind(key: u32) -> usize {
    (key >> 5) as usize % 4
}
fn back(p: &mut Pen, (x, y): (f32, f32), path: &str, key: u32, facts: Option<&Res<Facts>>, memo: &Memo, out: f32) {
    let light = Rgba::hex(0xC9C2BA).mix(Rgba::WHITE, out);
    if out > 0.0 {
        p.l.rect(Rect::new(x + 2.0, y + 31.0, 292.0, 2.0), Rgba([0, 0, 0, (110.0 * out) as u8]), 0.0);
    }
    p.l.sprite([&art::SPINE0, &art::SPINE1, &art::SPINE2, &art::SPINE3][kind(key)], x, y, light, 0.0);
    let at = Rect::new(x + 34.0, y + 4.0, 241.0, 24.0);
    p.turn(2.0 * at.x + at.w);
    let place = memo.of(key);
    let long = match facts {
        Some(Ok(f)) => f.ms / 1000,
        _ => place.map_or(0, |p| p.long as u32),
    };
    let mut end = at.x + at.w;
    let mut print = |p: &mut Pen, s: &str, c: Rgba| {
        let w = p.t.width(Font::Body, s) as f32;
        p.t.label(p.l, Font::Body, Rect::new(end - w, at.y, w, at.h), Align::Left, c, s);
        end -= w + 8.0;
    };
    if long > 0 {
        let faint = facts.is_some_and(|f| f.as_ref().is_ok_and(|f| f.best.is_some()));
        print(p, &clock(long), if faint { kit::FAINT } else { kit::INK });
    }
    if let Some(p_) = place.filter(|p| p.begun()) {
        print(p, &clock(p_.at as u32), kit::RED);
    }
    let broken = matches!(facts, Some(Err(e)) if broken(e));
    let top = p.t.centre(Font::Pen, at).y;
    p.hand((at.x, top), 0.0, end - at.x, if broken { kit::FAINT } else { kit::BLUE }, &title(path));
    if broken {
        kit::stroke(p, (at.x, y + 17.0), (end, y + 15.0), key, 1.0, Rgba([0x5A, 0x56, 0x50, 170]));
    }
    p.turn_back();
}
