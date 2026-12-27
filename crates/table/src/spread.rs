// SPDX-License-Identifier: GPL-3.0-only
//! What was made, spread out on the desk: for every month a card with a tab, on it the things of that month. Small months lie
//! beside each other, four things fill a row. The pen pushes it up and down, a touch chooses a thing, a second one opens it; the
//! cross goes from thing to thing.
//! The heap, the search and the tin show their things with this.
use crate::{
    art::things as art,
    kit::{self, Hand, Keys, Pen},
    made::{self, Way},
    work::Small,
};
use alloc::{format, string::String, sync::Arc, vec::Vec};
use ft_draw::{Align, Font, Rect, Rgba, Tex, Upload};
use ft_drawer::store::Note;
use ft_view::{input::Phase, scene::Moment, Intent};

/// The things of a month, the newest first. `None`: not read yet
#[derive(Clone, Default)]
pub struct Month {
    /// `2026-12`; empty: a card without a tab
    pub name: String,
    pub notes: Option<Vec<Arc<Note>>>,
}
/// Which month, which of its things
pub type Spot = (usize, usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Nothing,
    /// Another one is chosen.
    Chose,
    /// The chosen one was touched again, or A
    Open,
}

/// Things side by side, the room for each, where the first one begins
const ACROSS: usize = 4;
const CELL: (f32, f32) = (76.0, 62.0);
const LEFT: f32 = 8.0;
/// What of a month is not things: its tab, the edges of the card, the gap to the next one
const TAB: f32 = 22.0;
/// The wall of the tin, in place of a tab
const RIM: f32 = 8.0;
const EDGE: f32 = 6.0;
const GAP: f32 = 4.0;
const TOP: f32 = 3.0;
const SLACK: f32 = 8.0;
/// The cards of a year, January first: paler than what lies on them
const TINTS: [u32; 12] = [
    0xC9D6DC, 0xE3C9C4, 0xCFDCBE, 0xF0D5D6, 0xC4DCC0, 0xD6D0E2, 0xBEDCDE, 0xEEDCA4, 0xE6CFB2, 0xE8C09C, 0xDCD2BC,
    0xD9BDB6,
];

/// A sheet that is longer than the screen: the pen pushes it up and down, and it rolls on by its weight.
#[derive(Default)]
pub struct Roll {
    /// What of it lies at the upper edge
    pub at: f32,
    speed: f32,
    to: Option<f32>,
    held: Option<f32>,
}
impl Roll {
    pub fn down(&mut self, y: f32) {
        (self.held, self.speed, self.to) = (Some(self.at + y), 0.0, None);
    }
    /// `end`: the furthest it can be pushed up. Beyond the ends it follows only half.
    pub fn hold(&mut self, y: f32, end: f32) {
        if let Some(h) = self.held {
            let to = h - y;
            self.at = to - (to - to.clamp(0.0, end)) * 0.5;
        }
    }
    /// Something was put in above what is seen, or taken out: that stays where it is, also under the pen.
    pub fn shift(&mut self, by: f32) {
        self.at += by;
        self.held.iter_mut().chain(&mut self.to).for_each(|y| *y += by);
    }
    /// Did the pen have it? Only then it gets the speed of the pen: pages also say this while no pen is there, and what rolls
    /// shall neither be pushed again nor stand still because of that.
    pub fn let_go(&mut self, speed: f32) -> bool {
        let had = self.held.take().is_some();
        if had {
            self.speed = -speed;
        }
        had
    }
    pub fn runs(&self) -> bool {
        self.speed.abs() > 40.0
    }
    /// Rolls until everything from `above` to `below` is seen, `high` is the height of the screen.
    pub fn see(&mut self, above: f32, below: f32, high: f32, end: f32) {
        let now = self.to.unwrap_or(self.at);
        self.to = Some(now.clamp((below - high).min(above), above).clamp(0.0, end));
    }
    pub fn go(&mut self, to: f32) {
        *self = Roll { at: to, ..Roll::default() };
    }
    /// True while it moves.
    pub fn step(&mut self, dt: f32, end: f32) -> bool {
        if self.held.is_some() {
            return true;
        }
        let was = self.at;
        if let Some(to) = self.to {
            self.at += (to - self.at) * (1.0 - libm::expf(-14.0 * dt));
            if (to - self.at).abs() < 0.5 {
                (self.at, self.to) = (to, None);
            }
            return true;
        }
        self.at += self.speed * dt;
        self.speed *= libm::expf(-2.6 * dt);
        let over = self.at - self.at.clamp(0.0, end);
        if over != 0.0 {
            self.speed *= libm::expf(-20.0 * dt);
            self.at -= if over.abs() < 0.5 { over } else { over * (1.0 - libm::expf(-16.0 * dt)) };
        }
        if self.speed.abs() < 12.0 {
            self.speed = 0.0;
            // letters are sharp only on whole points
            if over == 0.0 {
                self.at = libm::roundf(self.at);
            }
        }
        self.at != was
    }
}

/// The card of a month: its upper edge with the tab, its height, its first column, and how many it has
#[derive(Clone, Copy, Default)]
struct Card {
    top: f32,
    high: f32,
    from: usize,
    wide: usize,
}
/// One that is on its way out: up, or down into the tin
struct Gone {
    note: Arc<Note>,
    from: (f32, f32),
    down: bool,
    t: f32,
}
pub struct Spread {
    pub months: Vec<Month>,
    /// Where the card of every month lies
    cards: Vec<Card>,
    /// How much of the lower screen it has, from the top on
    high: f32,
    roll: Roll,
    pub chosen: Option<Spot>,
    touched: Option<Spot>,
    /// How far things are lifted, by their numbers
    rise: [(u32, f32); 2],
    /// Where things lay before one was taken out of their row, and how much of the way to their new place is done
    before: Vec<(u32, (f32, f32))>,
    slide: f32,
    gone: Option<Gone>,
    small: Small,
}
impl Spread {
    /// `high`: the part of the lower screen it lies on, `tex`: for the small pictures
    pub fn new(high: f32, tex: Tex) -> Spread {
        Spread {
            months: Vec::new(),
            cards: Vec::new(),
            high,
            roll: Roll::default(),
            chosen: None,
            touched: None,
            rise: [(0, 0.0); 2],
            before: Vec::new(),
            slide: 1.0,
            gone: None,
            small: Small::on(tex),
        }
    }
    /// Other things altogether. The one that was chosen stays so if it is among them, or else the first one is.
    pub fn set(&mut self, months: Vec<Month>) {
        let id = self.chosen().map(|n| made::id(n));
        self.months = months;
        self.lay();
        let all = self
            .months
            .iter()
            .enumerate()
            .flat_map(|(m, x)| x.notes.iter().flatten().enumerate().map(move |(i, n)| (m, i, n)));
        let same = all.into_iter().find(|t| id == Some(made::id(t.2))).map(|t| (t.0, t.1));
        if same.is_none() {
            self.roll.go(0.0);
        }
        self.roll.at = self.roll.at.min(self.end());
        self.chosen = same.or_else(|| self.first());
    }
    /// A month has been read. What is seen stays where it is, and the chosen thing stays chosen.
    pub fn put(&mut self, month: usize, notes: Vec<Arc<Note>>) {
        let top = self.month_at(self.roll.at);
        let below = self.roll.at - self.card(top).top;
        let id = self.chosen.filter(|c| c.0 == month).and_then(|c| self.note(c)).map(|n| made::id(n));
        let Some(m) = self.months.get_mut(month) else { return };
        let found = id.and_then(|id| notes.iter().position(|n| made::id(n) == id));
        let last = notes.len().checked_sub(1);
        m.notes = Some(notes);
        self.lay();
        self.roll.at = (self.card(top).top + below).clamp(0.0, self.end());
        if let Some(c) = self.chosen.filter(|c| c.0 == month) {
            self.chosen = found.or(last.map(|l| l.min(c.1))).map(|i| (month, i)).or_else(|| self.first());
        }
        if self.chosen.is_none() {
            self.chosen = self.first();
        }
    }
    /// Takes one away. `down`: into the tin
    pub fn remove(&mut self, at: Spot, down: bool) {
        let from = self.place(at);
        self.before = self.seen().filter_map(|s| Some((made::id(self.note(s)?), self.place(s)))).collect();
        self.slide = 0.0;
        let Some(notes) = self.months.get_mut(at.0).and_then(|m| m.notes.as_mut()) else { return };
        if at.1 < notes.len() {
            self.gone = Some(Gone { note: notes.remove(at.1), from, down, t: 0.0 });
        }
        let left = notes.len();
        self.lay();
        self.roll.at = self.roll.at.clamp(0.0, self.end());
        self.chosen =
            if left > 0 { Some((at.0, at.1.min(left - 1))) } else { self.next(at, 1).or_else(|| self.first()) };
    }
    pub fn note(&self, at: Spot) -> Option<&Arc<Note>> {
        self.months.get(at.0)?.notes.as_ref()?.get(at.1)
    }
    /// The middle of the chosen one on the lower screen
    pub fn chosen_at(&self) -> Option<(f32, f32)> {
        self.chosen.map(|c| self.place(c))
    }
    pub fn chosen(&self) -> Option<&Arc<Note>> {
        self.chosen.and_then(|c| self.note(c))
    }
    /// So many things are known of.
    pub fn count(&self) -> usize {
        self.months.iter().filter_map(|m| m.notes.as_ref()).map(Vec::len).sum()
    }
    fn all(&self) -> impl Iterator<Item = Spot> + '_ {
        let of = |m: usize| (0..self.months[m].notes.as_ref().map_or(0, Vec::len)).map(move |i| (m, i));
        (0..self.months.len()).flat_map(of)
    }
    /// The first month that is seen, read or not
    pub fn month(&self) -> usize {
        self.month_at(self.roll.at + TAB)
    }
    /// Goes to a month.
    pub fn go(&mut self, month: usize) {
        if month >= self.months.len() {
            return;
        }
        self.roll.go((self.card(month).top - TOP).clamp(0.0, self.end()));
        if self.months[month].notes.as_ref().is_some_and(|n| !n.is_empty()) {
            self.chosen = Some((month, 0));
        }
    }
    /// The picture of a thing may have changed.
    pub fn again(&mut self, path: &str) {
        self.small.again(path);
    }
    pub fn small(&self) -> &Small {
        &self.small
    }
    pub fn leave(&mut self) {
        self.small.leave();
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.small.uploads(out);
    }

    // Where things lie

    fn lay(&mut self) {
        let (mut top, mut high, mut from) = (TOP, 0.0f32, 0);
        self.cards.clear();
        for m in &self.months {
            // a month that is not read yet is taken for a small one
            let n = m.notes.as_ref().map_or(1, Vec::len);
            let wide = if m.name.is_empty() { ACROSS } else { n.min(ACROSS) };
            if from + wide > ACROSS {
                (top, high, from) = (top + high + GAP, 0.0, 0);
            }
            let tab = if m.name.is_empty() { RIM } else { TAB };
            let h = tab + 2.0 * EDGE + n.div_ceil(ACROSS) as f32 * CELL.1;
            // the tray without a tab is as large as the desk
            let h = if m.name.is_empty() { h.max(self.high - 2.0 * TOP) } else { h * (n > 0) as u8 as f32 };
            self.cards.push(Card { top, high: h, from, wide });
            (high, from) = (high.max(h), from + wide);
        }
    }
    fn card(&self, m: usize) -> Card {
        self.cards.get(m).copied().unwrap_or_default()
    }
    /// The furthest it can be pushed up
    fn end(&self) -> f32 {
        let below = self.cards.iter().rev().take(ACROSS).map(|c| c.top + c.high).fold(0.0, f32::max);
        (below + GAP - self.high).max(0.0)
    }
    /// The first month of the row that lies there
    fn month_at(&self, y: f32) -> usize {
        let top = self.card(self.cards.partition_point(|c| c.top <= y).saturating_sub(1)).top;
        self.cards.partition_point(|c| c.top < top).min(self.months.len().saturating_sub(1))
    }
    /// The months that are seen, and what of the next row
    fn months_seen(&self) -> impl Iterator<Item = usize> + '_ {
        let first = self.month_at(self.roll.at);
        (first..self.months.len()).take_while(|&m| self.card(m).top < self.roll.at + self.high + CELL.1)
    }
    fn first(&self) -> Option<Spot> {
        let some = |m: &Month| m.notes.as_ref().is_some_and(|n| !n.is_empty());
        self.months.iter().position(some).map(|m| (m, 0))
    }
    /// The month before or after this one that has things
    fn next(&self, at: Spot, way: i32) -> Option<Spot> {
        let mut m = at.0 as i32 + way;
        while let Some(month) = usize::try_from(m).ok().and_then(|m| self.months.get(m)) {
            if let Some(n) = month.notes.as_ref().map(Vec::len).filter(|&n| n > 0) {
                return Some((m as usize, if way > 0 { 0 } else { n - 1 }));
            }
            m += way;
        }
        None
    }
    /// In the row above (-1) or below (1), the one that lies next to it
    fn beside(&self, from: Spot, way: f32) -> Option<Spot> {
        let (x, y) = self.room(from);
        // months of more than two rows reach further than the ones around them
        let months = from.0.saturating_sub(2 * ACROSS)..(from.0 + 2 * ACROSS + 1).min(self.months.len());
        let rows = |m: usize| (0..self.months[m].notes.as_ref().map_or(0, Vec::len)).map(move |i| (m, i));
        let far = |s: Spot| {
            let r = self.room(s);
            let down = (r.1 - y) * way;
            (down > CELL.1 / 2.0).then_some((down, (r.0 - x).abs(), s))
        };
        let all = months.flat_map(rows).filter_map(far);
        all.min_by(|a, b| (a.0 + a.1 * 0.01).total_cmp(&(b.0 + b.1 * 0.01))).map(|f| f.2)
    }
    /// The middle of the room it has on its card
    fn room(&self, (m, i): Spot) -> (f32, f32) {
        let tab = if self.months.get(m).is_none_or(|m| m.name.is_empty()) { RIM } else { TAB };
        let c = self.card(m);
        let x = LEFT + ((c.from + i % ACROSS) as f32 + 0.5) * CELL.0;
        (x, c.top + tab + EDGE + ((i / ACROSS) as f32 + 0.5) * CELL.1 - self.roll.at)
    }
    /// Its middle on the lower screen: nothing was laid down with a ruler.
    fn place(&self, s: Spot) -> (f32, f32) {
        let id = self.note(s).map_or(0, |n| made::id(n));
        let part = |shift: u32| (id >> shift & 0xFF) as f32 / 255.0 - 0.5;
        let (x, y) = self.room(s);
        (x + part(0) * 8.0, y + part(8) * 5.0)
    }
    fn way(&self, at: Spot, n: &Note) -> Way {
        let id = made::id(n);
        let mut to = self.place(at);
        if let Some(from) = self.before.iter().find(|b| b.0 == id).filter(|_| self.slide < 1.0) {
            let k = kit::ease(self.slide);
            to = (from.1 .0 + (to.0 - from.1 .0) * k, from.1 .1 + (to.1 - from.1 .1) * k);
        }
        let rise = self.rise.iter().find(|r| r.0 == id).map_or(0.0, |r| r.1);
        let turn = ((id >> 16 & 0xFF) as f32 / 255.0 - 0.5) * 0.16;
        Way { at: to, turn: turn * (1.0 - 0.6 * rise), size: 1.0, rise }
    }
    /// The things of the rows that can be seen, and those of the next row
    fn seen(&self) -> impl Iterator<Item = Spot> + '_ {
        let rows = move |m: usize| {
            let n = self.months[m].notes.as_ref().map_or(0, Vec::len);
            let above = ((self.roll.at - self.card(m).top - TAB - EDGE) / CELL.1 - 1.0).max(0.0) as usize;
            let below = ((self.roll.at + self.high - self.card(m).top) / CELL.1 + 1.0).max(0.0) as usize;
            (above * ACROSS).min(n)..(below * ACROSS).min(n)
        };
        self.months_seen().flat_map(move |m| rows(m).map(move |i| (m, i)))
    }
    fn hit(&self, p: (f32, f32)) -> Option<Spot> {
        if p.1 >= self.high {
            return None;
        }
        self.seen().find(|&s| {
            let at = self.room(s);
            (p.0 - at.0).abs() <= CELL.0 / 2.0 && (p.1 - at.1).abs() <= CELL.1 / 2.0
        })
    }

    // The hand

    /// Pen, cross and A. The second value: something moves
    pub fn step(&mut self, m: &Moment, hand: &Hand, out: &mut Vec<Intent>) -> (Did, bool) {
        let mut did = self.pen(hand);
        if did == Did::Nothing {
            did = self.cross(hand);
        }
        let moves = self.alone(m, out);
        (did, moves || did != Did::Nothing)
    }
    /// What goes on while the hand has something else to do. True while something moves
    pub fn alone(&mut self, m: &Moment, out: &mut Vec<Intent>) -> bool {
        let roll = self.roll.step(m.dt, self.end());
        let seen: Vec<_> = self.seen().filter_map(|s| self.note(s)).cloned().collect();
        roll | self.moves(m, &seen, out)
    }
    /// The cross alone, while the pen does something else. True when another one is chosen
    pub fn step_above(&mut self, m: &Moment, hand: &Hand, out: &mut Vec<Intent>) -> (Did, bool) {
        let did = self.cross(hand);
        let seen: Vec<_> = self.all().take(ABOVE).filter_map(|s| self.note(s)).cloned().collect();
        let moves = self.moves(m, &seen, out);
        (did, moves || did != Did::Nothing)
    }
    /// What moves by itself. `seen`: the things that need their pictures
    fn moves(&mut self, m: &Moment, seen: &[Arc<Note>], out: &mut Vec<Intent>) -> bool {
        let mut moves = false;
        let id = self.chosen().map(|n| made::id(n));
        if let Some(id) = id.filter(|&id| self.rise[0].0 != id) {
            self.rise = [(id, 0.0), self.rise[0]];
        }
        moves |= kit::toward(&mut self.rise[0].1, id.is_some() as u8 as f32, m.dt, 0.12);
        moves |= kit::toward(&mut self.rise[1].1, 0.0, m.dt, 0.12);
        moves |= kit::toward(&mut self.slide, 1.0, m.dt, 0.18);
        if let Some(g) = &mut self.gone {
            g.t += m.dt / 0.24;
            if g.t >= 1.0 {
                self.gone = None;
            }
            moves = true;
        }
        self.small.want(seen.iter().map(|n| &**n), out);
        moves | self.small.step()
    }
    fn pen(&mut self, hand: &Hand) -> Did {
        let f = hand.finger;
        match f.phase {
            Phase::Down if f.at.1 < self.high => {
                self.touched = if self.roll.runs() { None } else { self.hit(f.at) };
                self.roll.down(f.at.1);
            }
            Phase::Held if f.far > SLACK => {
                self.touched = None;
                self.roll.hold(f.at.1, self.end());
            }
            Phase::Up if self.roll.let_go(if f.far > SLACK { f.speed().1 } else { 0.0 }) => {
                if let Some(t) = self.touched.take() {
                    if self.chosen == Some(t) {
                        return Did::Open;
                    }
                    self.chosen = Some(t);
                    return Did::Chose;
                }
            }
            Phase::None => _ = self.roll.let_go(0.0),
            _ => {}
        }
        Did::Nothing
    }
    fn cross(&mut self, hand: &Hand) -> Did {
        let k = hand.keys;
        if k.down.has(Keys::A) && self.chosen().is_some() {
            return Did::Open;
        }
        let Some((m, i)) = self.chosen else { return Did::Nothing };
        let n = self.months[m].notes.as_ref().map_or(0, Vec::len);
        let to = if k.again.has(Keys::RIGHT) {
            if i + 1 < n {
                Some((m, i + 1))
            } else {
                self.next((m, i), 1)
            }
        } else if k.again.has(Keys::LEFT) {
            if i > 0 {
                Some((m, i - 1))
            } else {
                self.next((m, i), -1)
            }
        } else if k.again.has(Keys::DOWN) {
            self.beside((m, i), 1.0)
        } else if k.again.has(Keys::UP) {
            self.beside((m, i), -1.0)
        } else {
            None
        };
        let Some(to) = to.filter(|&t| Some(t) != self.chosen) else { return Did::Nothing };
        self.chosen = Some(to);
        // the whole row is seen, of the first one its tab as well
        let y = self.room(to).1 + self.roll.at;
        let (above, below) = (y - CELL.1 / 2.0 - EDGE - TAB, y + CELL.1 / 2.0 + EDGE + 6.0);
        self.roll.see(above, below, self.high, self.end());
        Did::Chose
    }
    // Drawing

    pub fn draw(&self, p: &mut Pen) {
        let months = || self.months_seen().map(|m| (self.card(m), &self.months[m].name)).filter(|c| c.0.high > 0.0);
        for (c, name) in months() {
            let tab = if name.is_empty() { 0.0 } else { TAB };
            let (x, y) = (LEFT + c.from as f32 * CELL.0, libm::roundf(c.top - self.roll.at) + tab);
            let r = Rect::new(x - 3.0, y - 5.0, c.wide as f32 * CELL.0 + 6.0, c.high - tab + 10.0);
            if name.is_empty() {
                // what has no month lies in the tin
                p.l.nine(&art::INSIDE, r.inset(-1.0), Rgba::WHITE, 0.0);
            } else {
                p.l.nine(&art::CARD, r, tint(name), 0.0);
            }
        }
        let chosen = |s: &Spot| self.chosen == Some(*s);
        let lie = |s: Spot| self.note(s).map(|n| (&**n, self.way(s, n)));
        let rest: Vec<_> = self.seen().filter(|s| !chosen(s)).filter_map(lie).collect();
        made::lay_all(p, &rest, &self.small);
        let tabs = || {
            months().filter(|c| !c.1.is_empty()).map(|(c, name)| {
                // of a large month the tab stays in sight
                let y = libm::roundf(c.top - self.roll.at).max(-3.0).min(c.top + c.high - self.roll.at - 34.0);
                (name, LEFT + c.from as f32 * CELL.0, y)
            })
        };
        tabs().for_each(|(name, x, y)| p.l.sprite(&art::TAB, x, y, tint(name), 0.0));
        tabs().for_each(|(name, x, y)| print(p, name, x, y));
        if let Some((n, w)) = self.seen().find(chosen).and_then(lie) {
            made::lay(p, n, &self.small, w);
        }
        if let Some(Gone { note, from, down, t }) = &self.gone {
            let (y, size) = if *down { (from.1 + 40.0 * t, 1.0 - 0.8 * t) } else { (from.1 - 260.0 * t * t, 1.0) };
            made::lay(p, note, &self.small, Way { at: (from.0, y), turn: 0.5 * t, size, rise: 1.0 - t });
        }
    }
    /// The first things in rows of five on the upper screen, for answers while somebody types. When there are more, the last
    /// place says how many. `all`: nothing was asked for, so they begin at the upper left and more may come.
    pub fn draw_above(&self, p: &mut Pen, all: bool) {
        let count = self.count();
        let shown = if count > ABOVE { ABOVE - 1 } else { count };
        let (wide, rows) = if all { (5.0, 3.0) } else { (shown.min(5) as f32, shown.div_ceil(5) as f32) };
        let from = (200.0 - (wide - 1.0) * 38.0, 126.0 - (rows - 1.0) * 33.0);
        let place = |k: usize| (from.0 + (k % 5) as f32 * 76.0, from.1 + (k / 5) as f32 * 66.0);
        let first = self.all().take(shown).enumerate();
        let lie = |(k, s): (usize, Spot)| self.note(s).map(|n| (&**n, Way { at: place(k), ..self.way(s, n) }));
        made::lay_all(p, &first.filter_map(lie).collect::<Vec<_>>(), &self.small);
        if count > shown {
            kit::label(p, place(shown), 64.0, &format!("+{}", count - shown), 0.03);
        }
    }
}
/// So many places there are on the upper screen.
const ABOVE: usize = 15;

pub fn tint(month: &str) -> Rgba {
    let n = month.get(5..).and_then(|m| m.parse::<usize>().ok());
    Rgba::hex(n.and_then(|n| TINTS.get(n.wrapping_sub(1))).copied().unwrap_or(0xB4C2C8))
}
/// What stands on the tab of a month
fn print(p: &mut Pen, name: &str, x: f32, y: f32) {
    let print = match name.split_once('-') {
        // tr: {0}: the year, {1}: the number of the month, on a narrow tab: 2026. 12
        Some((year, month)) => p.words.trf("{0}. {1}", "{1}/{0}", &[&year, &month.trim_start_matches('0')]),
        None => p.tr("날짜 없음", "No date").into(),
    };
    p.t.label(p.l, Font::Body, Rect::new(x + 6.0, y + 4.0, 60.0, 21.0), Align::Middle, kit::INK, &print);
}
