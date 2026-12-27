// SPDX-License-Identifier: GPL-3.0-only
//! The box with everything that was made: spread out month by month, X lays out the years to go to a month.
use crate::{
    art,
    browse::{self, Browse, News},
    kit::{self, Bar, Hand, Keys, Pen, Press, Ruling, Side, Sound, Stock},
    made::{Came, Everything},
    spread::{tint, Month, Roll},
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use ft_draw::{Align, Font, List, Rect, Type, Upload};
use ft_drawer::store::Note;
use ft_view::{
    input::Phase,
    model::Model,
    scene::Moment,
    toy::{Given, Toy, Want},
    Input, Intent,
};

pub fn new() -> Box<dyn Toy> {
    Box::new(Heap {
        hand: Hand::default(),
        bar: Bar::default(),
        all: Everything::default(),
        look: Browse::new(HIGH),
        years: None,
        fresh: true,
        back: false,
    })
}
/// The lower screen down to the bar
const HIGH: f32 = 204.0;

struct Heap {
    hand: Hand,
    bar: Bar,
    all: Everything,
    look: Browse,
    years: Option<Years>,
    fresh: bool,
    back: bool,
}
impl Toy for Heap {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.fresh);
        if draw {
            self.hand.ignore(i.now);
        }
        self.hand.step(i);
        match self.all.step(i.dt, self.look.spread.month(), out) {
            Some(Came::Names) => self.look.spread.set(self.all.months.clone()),
            Some(Came::Month(n)) => {
                self.look.spread.put(n, self.all.months[n].notes.clone().unwrap_or_default());
            }
            Some(Came::Not) => {}
            None => draw |= self.years.is_some() && self.hand.finger.is_down(),
        }
        let busy = self.look.busy();
        if let Some(y) = &mut self.years {
            let (go, moves) = y.step(m, &self.hand, &self.all.months);
            draw |= moves;
            if let Some(month) = go {
                self.look.spread.go(month);
                self.look.noise.make(m, i, out, Sound::Paper);
                self.years = None;
            } else if self.hand.keys.down.has(Keys::B | Keys::X) {
                self.years = None;
                draw = true;
            }
        } else {
            let (news, moves) = self.look.step(m, i, &self.hand, true, out);
            draw |= moves;
            match news {
                News::Thrown(n) => self.all.throw(n, out),
                News::Changed(n) => self.all.again(month_of(&n)),
                News::Nothing => {}
            }
            if !busy && self.hand.keys.down.has(Keys::X) && !self.all.months.is_empty() {
                self.years = Some(Years::new(&self.all.months, self.look.spread.month()));
                self.look.noise.make(m, i, out, Sound::Paper);
                draw = true;
            }
            self.back |= !busy && self.hand.keys.down.has(Keys::B);
        }
        if !busy {
            draw |= self.bar.step(m, &self.hand, out);
            self.back |= core::mem::take(&mut self.bar.back);
        } else {
            draw |= self.bar.waits(m);
        }
        draw
    }
    fn rest(&self) -> u32 {
        self.bar.rest()
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        self.look.top(p, self.all.done() && self.look.spread.count() == 0);
        if self.all.failed.is_some() && self.look.spread.chosen().is_none() {
            let s = p.tr("카드를 읽을 수 없음", "Can't read the card");
            kit::label(p, (200.0, 120.0), 300.0, s, 0.0);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        p.l.clip(Some(browse::SHEET));
        match &self.years {
            Some(y) => y.draw(p, &self.all.months),
            None => self.look.spread.draw(p),
        }
        p.l.clip(None);
        self.bar.draw(p);
        self.look.slip_over(p);
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.all.leave(out);
        self.look.leave();
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.look.uploads(out);
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        self.look.covers(m, out);
    }
    fn wants(&mut self) -> Option<Want> {
        self.look.wants()
    }
    fn given(&mut self, _: Given) {
        self.look.given();
        self.fresh = true;
    }
}
/// `2026-12` out of `2026-12/1225-2114.png`
pub fn month_of(n: &Note) -> &str {
    n.file.split('/').next().unwrap_or("")
}

/// A sheet for every year with its twelve months, and a pencil stroke for every thing that was made in them
struct Years {
    /// Year, and for its months the place in the list
    rows: Vec<(String, [Option<usize>; 12])>,
    roll: Roll,
    press: Press<usize>,
    chosen: usize,
}
const YEAR: f32 = 100.0;
const SQUARE: (f32, f32) = (41.0, 40.0);
impl Years {
    fn new(months: &[Month], now: usize) -> Years {
        let mut rows: Vec<(String, [Option<usize>; 12])> = Vec::new();
        for (i, m) in months.iter().enumerate() {
            // what has no date gets a sheet of its own
            let (year, month) = m.name.split_once('-').unwrap_or((&m.name, "01"));
            let month = month.parse::<usize>().unwrap_or(1).clamp(1, 12);
            if rows.last().is_none_or(|r| r.0 != year) {
                rows.push((year.into(), [None; 12]));
            }
            if let Some(r) = rows.last_mut() {
                r.1[month - 1] = Some(i);
            }
        }
        let mut y = Years { rows, roll: Roll::default(), press: Press::default(), chosen: now };
        let row = y.rows.iter().position(|r| r.1.contains(&Some(now))).unwrap_or(0);
        y.roll.go((row as f32 * YEAR).min(y.end()));
        y
    }
    fn end(&self) -> f32 {
        (self.rows.len() as f32 * YEAR + 6.0 - HIGH).max(0.0)
    }
    fn square(&self, row: usize, month: usize) -> Rect {
        let (x, y) = ((month % 6) as f32, (month / 6) as f32);
        let top = libm::roundf(row as f32 * YEAR - self.roll.at) + 6.0;
        Rect::new(64.0 + x * SQUARE.0, top + 6.0 + y * SQUARE.1, SQUARE.0, SQUARE.1)
    }
    fn squares(&self) -> impl Iterator<Item = (usize, usize, Option<usize>)> + '_ {
        self.rows.iter().enumerate().flat_map(|(r, y)| y.1.iter().enumerate().map(move |(m, i)| (r, m, *i)))
    }
    /// The month that was chosen, and whether something moves
    fn step(&mut self, m: &Moment, hand: &Hand, months: &[Month]) -> (Option<usize>, bool) {
        let f = hand.finger;
        let there = |i: &usize| months.get(*i).is_some_and(|m| m.notes.as_ref().is_none_or(|n| !n.is_empty()));
        let mut press = core::mem::take(&mut self.press);
        let hit = |(x, y): (f32, f32)| {
            let at = |s: &(usize, usize, Option<usize>)| y < HIGH && self.square(s.0, s.1).has(x, y);
            self.squares().find(at).and_then(|s| s.2).filter(there)
        };
        let did = press.step(&f, hit);
        self.press = press;
        let end = self.end();
        match f.phase {
            Phase::Down if f.at.1 < HIGH => self.roll.down(f.at.1),
            Phase::Held if f.far > 8.0 => {
                self.press.forget();
                self.roll.hold(f.at.1, end);
            }
            Phase::Up => _ = self.roll.let_go(if f.far > 8.0 { f.speed().1 } else { 0.0 }),
            Phase::None => _ = self.roll.let_go(0.0),
            _ => {}
        }
        if let kit::Did::Tap(i) = did {
            return (Some(i), true);
        }
        if hand.keys.down.has(Keys::A) {
            return (Some(self.chosen), true);
        }
        let k = |k| hand.keys.again.has(k) as i32;
        let (x, y) = (k(Keys::RIGHT) - k(Keys::LEFT), k(Keys::DOWN) - k(Keys::UP));
        let moved = (x, y) != (0, 0);
        if moved {
            self.cross(x, y, there);
        }
        let moves = self.roll.step(m.dt, end) | self.press.moves(m.dt);
        (None, moves || moved || did != kit::Did::Nothing)
    }
    /// To the next month that has something, in this direction
    fn cross(&mut self, x: i32, y: i32, there: impl Fn(&usize) -> bool) {
        let place = |s: (usize, usize, Option<usize>)| ((s.1 % 6) as i32, (s.0 * 2 + s.1 / 6) as i32);
        let Some(from) = self.squares().find(|s| s.2 == Some(self.chosen)).map(place) else { return };
        let way = |s: (usize, usize, Option<usize>)| {
            let (dx, dy) = (place(s).0 - from.0, place(s).1 - from.1);
            let along = dx * x + dy * y;
            // beside each other in one row, or else in the nearest one
            let aside = (dx * y - dy * x).abs();
            (along > 0 && (y != 0 || aside == 0)).then_some(along * 8 + aside)
        };
        let all = self.squares().filter(|s| s.2.as_ref().is_some_and(&there));
        let Some(to) = all.filter_map(|s| Some((way(s)?, s))).min_by_key(|t| t.0).map(|t| t.1) else { return };
        self.chosen = to.2.unwrap_or(self.chosen);
        let top = to.0 as f32 * YEAR;
        self.roll.see(top, top + YEAR + 6.0, HIGH, self.end());
    }
    fn draw(&self, p: &mut Pen, months: &[Month]) {
        let seen = || {
            let rows = self.rows.iter().enumerate().map(|(r, y)| (r, self.square(r, 0).y - 6.0, y));
            rows.filter(|r| (-YEAR..HIGH).contains(&r.1))
        };
        for (_, top, _) in seen() {
            kit::paper(p, Rect::new(8.0, top, 304.0, YEAR - 8.0), Stock::Cream, Ruling::Plain, 0.0);
        }
        let of = |i: Option<usize>| i.map(|i| months[i].notes.as_ref().map_or(0, Vec::len));
        for (r, _, (_, squares)) in seen() {
            for (k, i) in squares.iter().enumerate() {
                let at = self.square(r, k);
                if let Some(i) = i.filter(|&i| of(Some(i)) != Some(0)) {
                    // a card of the box, pressed down with its shadow under it
                    let down = self.press.feel(i).t;
                    p.l.nine(&art::things::CARD, at.inset(-3.5 + down).moved(0.0, down), tint(&months[i].name), 0.0);
                }
            }
        }
        // after all the cards: the chip changes its texture once instead of for every month
        for (r, _, (_, squares)) in seen() {
            for (k, i) in squares.iter().enumerate() {
                let at = self.square(r, k);
                strokes(p, (at.x + 6.0, at.y + 20.0), of(*i).unwrap_or(0));
            }
        }
        for (r, top, (year, squares)) in seen() {
            let dated = year.as_bytes().first().is_some_and(u8::is_ascii_digit);
            let name = if dated { year } else { p.tr("날짜 없음", "No date") };
            p.t.label(p.l, Font::Title, Rect::new(12.0, top + 6.0, 50.0, 24.0), Align::Middle, kit::RED, name);
            for (k, i) in squares.iter().enumerate().filter(|(k, _)| dated || *k == 0) {
                let at = self.square(r, k);
                let ink = if of(*i).is_some_and(|n| n > 0) { kit::INK } else { kit::FAINT.fade(0.7) };
                if dated {
                    p.t.draw(p.l, Font::Body, at.x + 5.0, at.y + 3.0, ink, &format!("{}", k + 1));
                }
                if *i == Some(self.chosen) {
                    kit::circle(p, at.inset(-1.0), k as u32, 1.0);
                }
            }
        }
    }
}
/// Things are counted with a pencil: four strokes and one across. More than fifteen have no room.
fn strokes(p: &mut Pen, (x, y): (f32, f32), n: usize) {
    for i in 0..n.min(15) {
        let (five, k) = ((i / 5) as f32 * 11.5, (i % 5) as f32);
        // no two strokes are the same
        let lean = [0.6, -0.4, 0.3, 0.8, 0.0][(i * 7 + n) % 5];
        let (a, b) = if i % 5 < 4 {
            ((x + five + k * 2.5 + lean, y), (x + five + k * 2.5 - lean, y + 13.0))
        } else {
            ((x + five - 1.5, y + 10.0), (x + five + 9.0, y + 3.5))
        };
        let wide = if i % 5 < 4 { (0.7, 0.0) } else { (0.2, 0.7) };
        let at = [
            (a.0 - wide.0, a.1 - wide.1),
            (a.0 + wide.0, a.1 + wide.1),
            (b.0 - wide.0, b.1 - wide.1),
            (b.0 + wide.0, b.1 + wide.1),
        ];
        p.l.card(ft_draw::Tex::NONE, at, [(0.0, 0.0); 4], kit::PENCIL, [0.0; 4]);
    }
}
