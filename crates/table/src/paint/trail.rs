// SPDX-License-Identifier: GPL-3.0-only
//! How a picture came to be: every step in order, a few bytes for a point. What was undone is not in it. The same bytes as in the
//! DSi edition, which keeps them in the file beside the layers (`ft_drawer::page::Page::trail`).
//!
//! Step: u32 bytes, u8 sheet (paper, layers shown << 4), events, u32 bytes. Both lengths count the whole step, for the way forth
//! and back. Event: 0x80 | layer << 6 | what, then its numbers, least significant byte first. A byte below 0x80 is a move of the
//! pen: dx + 64, dy, in sixteenths of a point.
use super::canvas::{ink, Pen, Shape, PAINT};
use alloc::vec::Vec;

const HEAD: usize = 5;
const TAIL: usize = 4;
/// Bytes that a file of the drawer holds, and that are kept in the memory: some hours of drawing
pub const FILE: usize = 256 << 10;
const MOST: usize = 1 << 20;
/// A trail from a file that is as long as this was cut off there: nothing is added to it.
const FULL: usize = FILE - (16 << 10);
mod what {
    pub const DOWN: u8 = 5;
    pub const MOVE: u8 = 6;
    pub const REST: u8 = 7;
    pub const UP: u8 = 8;
    pub const SHAPE: u8 = 9;
    pub const FILL: u8 = 10;
    pub const PASTE: u8 = 11;
    pub const CUT: u8 = 12;
    pub const FLIP: u8 = 13;
    pub const MERGE: u8 = 14;
    pub const ERASE: u8 = 15;
    /// Not in the DSi edition, which shows the finished picture from here on
    pub const SWAP: u8 = 16;
}

#[derive(Default)]
pub struct Writer {
    data: Vec<u8>,
    /// As far as it is on the sheet; behind it is what can be done again.
    at: usize,
    start: usize,
    open: bool,
    bad: bool,
    pen: (i32, i32),
    /// It does not begin with an empty sheet, or goes on after a part that was cut off: only so much of it is for the file.
    told: Option<usize>,
}
impl Writer {
    /// Goes on from the trail of a picture that is not empty.
    pub fn after(data: Vec<u8>) -> Option<Writer> {
        let whole = !data.is_empty() && Replay::look(&data).is_some();
        let data = if whole { data } else { Vec::new() };
        let told = (!whole || data.len() > FULL).then_some(data.len());
        Some(Writer { at: data.len(), data, told, ..Writer::default() })
    }
    pub fn at(&self) -> usize {
        self.at
    }
    pub fn data(&self) -> &[u8] {
        &self.data
    }
    pub fn undone(&self) -> bool {
        !self.open && self.at < self.data.len()
    }
    /// At most `most` bytes from the beginning on that are whole steps
    pub fn whole(&self, most: usize) -> &[u8] {
        let mut end = if self.open { self.start } else { self.at };
        while end > most.min(self.told.unwrap_or(most)) {
            end -= self.size(end - TAIL).clamp(1, end);
        }
        &self.data[..end]
    }
    fn size(&self, at: usize) -> usize {
        self.data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
    pub fn back(&mut self) {
        if self.at >= HEAD + TAIL {
            self.at -= self.size(self.at - TAIL).min(self.at);
        }
    }
    /// Where the last `n` steps begin
    pub fn before(&self, n: usize) -> usize {
        (0..n).fold(self.at, |at, _| at - self.size(at.saturating_sub(TAIL)).min(at))
    }
    pub fn forth(&mut self) {
        self.at = (self.at + self.size(self.at)).min(self.data.len());
    }
    pub fn begin(&mut self, sheet: u8) {
        self.data.truncate(self.at);
        (self.start, self.open, self.bad) = (self.at, true, false);
        self.put(&[0, 0, 0, 0, sheet]);
    }
    pub fn revert(&mut self) {
        if self.open {
            self.data.truncate(self.start + HEAD);
            self.bad = false;
        }
    }
    /// False when there was no room for the step.
    pub fn end(&mut self, changed: bool) -> bool {
        if !self.open {
            return true;
        }
        let n = self.data.len() + TAIL - self.start;
        if changed && !self.bad {
            self.put(&(n as u32).to_le_bytes());
        }
        self.open = false;
        if !changed || self.bad {
            self.data.truncate(self.start);
            return !changed;
        }
        self.data[self.start..self.start + 4].copy_from_slice(&(n as u32).to_le_bytes());
        self.at = self.data.len();
        true
    }
    fn put(&mut self, b: &[u8]) {
        if !self.open || self.bad {
            return;
        }
        if self.data.len() + b.len() > self.data.capacity() {
            // in pieces, so that it does not take twice what it needs
            self.bad = self.data.len() + b.len() > MOST || self.data.try_reserve_exact(32 << 10).is_err();
            if self.bad {
                return;
            }
        }
        self.data.extend_from_slice(b);
    }
    fn what(&mut self, layer: u8, what: u8) {
        self.put(&[0x80 | (layer & 1) << 6 | what]);
    }
    fn numbers<const N: usize>(&mut self, v: [i32; N]) {
        v.iter().for_each(|&v| self.put(&(v as u16).to_le_bytes()));
    }
    fn pen(&mut self, p: &Pen) {
        self.put(&[p.ink | (p.mirror as u8) << 7, p.size]);
        self.numbers([p.color as i32, p.seed as i32]);
    }
    pub fn down(&mut self, layer: u8, p: &Pen, x: i32, y: i32) {
        self.what(layer, what::DOWN);
        self.pen(p);
        self.numbers([x, y]);
        self.pen = (x, y);
    }
    pub fn go(&mut self, layer: u8, x: i32, y: i32) {
        let (dx, dy) = (x - self.pen.0, y - self.pen.1);
        if (-63..=63).contains(&dx) && (-128..=127).contains(&dy) {
            self.put(&[(dx + 64) as u8, dy as i8 as u8]);
        } else {
            self.what(layer, what::MOVE);
            self.numbers([x, y]);
        }
        self.pen = (x, y);
    }
    pub fn rest(&mut self, layer: u8) {
        self.what(layer, what::REST);
    }
    pub fn up(&mut self, layer: u8) {
        self.what(layer, what::UP);
    }
    pub fn shape(&mut self, layer: u8, p: &Pen, shape: Shape, a: (i32, i32), b: (i32, i32)) {
        self.what(layer, what::SHAPE);
        self.pen(p);
        self.put(&[shape as u8]);
        self.numbers([a.0, a.1, b.0, b.1]);
    }
    pub fn fill(&mut self, layer: u8, x: i32, y: i32, color: u16) {
        self.what(layer, what::FILL);
        self.numbers([x, y, color as i32]);
    }
    /// Runs in a row: n clear points, or n of one colour
    pub fn paste(&mut self, layer: u8, px: &[u16], w: usize, x: i32, y: i32, scale: u8) {
        self.what(layer, what::PASTE);
        self.numbers([w as i32, (px.len() / w) as i32, x, y]);
        self.put(&[scale]);
        for row in px.chunks_exact(w) {
            let mut i = 0;
            while i < w && !self.bad {
                let v = row[i];
                let same = |p: &&u16| **p == v || (**p | v) & PAINT == 0;
                let n = row[i..].iter().take(128).take_while(same).count();
                self.put(&[(v >> 8) as u8 & 0x80 | (n - 1) as u8]);
                if v & PAINT != 0 {
                    self.numbers([v as i32]);
                }
                i += n;
            }
        }
    }
    pub fn cut(&mut self, layer: u8, x: i32, y: i32, w: i32, h: i32) {
        self.what(layer, what::CUT);
        self.numbers([x, y, w, h]);
    }
    pub fn flip(&mut self, layer: u8, upside: bool) {
        self.what(layer, what::FLIP);
        self.put(&[upside as u8]);
    }
    pub fn merge(&mut self, layer: u8) {
        self.what(layer, what::MERGE);
    }
    pub fn erase(&mut self, layer: u8) {
        self.what(layer, what::ERASE);
    }
    pub fn swap(&mut self, layer: u8) {
        self.what(layer, what::SWAP);
    }
}

/// One thing a hand has done
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A step begins: paper, layers shown << 4
    Step(u8),
    Down(Pen, i32, i32),
    Move(i32, i32),
    Rest,
    Up,
    Shape(Pen, Shape, (i32, i32), (i32, i32)),
    Fill(i32, i32, u16),
    /// One row of a picture (`Replay::row`), its first point at `x`, `y`, and how large its points are
    Row(i32, i32, u8),
    Cut(i32, i32, i32, i32),
    Flip(bool),
    Merge,
    Erase,
    Swap,
}
/// Reads a trail. The bytes stay with their owner and are given in with every question.
#[derive(Clone, Default)]
pub struct Replay {
    at: usize,
    step_end: usize,
    /// So far, about one for each point
    pub cost: u32,
    /// Steps begun so far
    pub steps: u32,
    /// The pen that was used last, and where it is, in sixteenths of a point. `ink::FILL`: something was filled.
    pub pen: Pen,
    pub place: (i32, i32),
    pub down: bool,
    pub layer: u8,
    /// Rows of a picture that are left, how wide it is, where the next one goes, how large its points are
    rows: (u16, usize, i32, i32, u8),
    line: Vec<u16>,
    broken: bool,
}
/// All of it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub cost: u32,
    pub steps: u32,
}
impl Replay {
    pub fn from(at: usize) -> Replay {
        Replay { at, step_end: at, ..Replay::default() }
    }
    /// How long it is. `None`: there is nothing in it, or it is damaged.
    pub fn look(data: &[u8]) -> Option<Told> {
        let mut r = Replay::default();
        while r.next(data).is_some() {}
        (!r.broken && r.steps > 0).then_some(Told { cost: r.cost, steps: r.steps })
    }
    pub fn is_over(&self, data: &[u8]) -> bool {
        self.broken || self.at >= data.len()
    }
    /// The next thing. `None`: it is over.
    pub fn next(&mut self, data: &[u8]) -> Option<Event> {
        if self.is_over(data) {
            return None;
        }
        let mut r = Bytes { data, at: self.at, end: self.step_end.saturating_sub(TAIL), bad: false };
        let begins = self.at == self.step_end;
        let e = if begins { self.step(data) } else { self.event(&mut r) };
        if e.is_none() || r.bad {
            self.broken = true;
            return None;
        }
        if !begins {
            self.at = r.at;
        }
        if self.at + TAIL == self.step_end && self.rows.0 == 0 {
            if self.down {
                self.broken = true;
                return None;
            }
            self.at = self.step_end;
        }
        e
    }
    /// The points of `Event::Row`
    pub fn row(&self) -> &[u16] {
        &self.line
    }
    fn step(&mut self, data: &[u8]) -> Option<Event> {
        let size = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
        let n = size(self.at)?;
        let end = self.at.checked_add(n).filter(|&e| n >= HEAD + TAIL && e <= data.len())?;
        if size(end - TAIL)? != n {
            return None;
        }
        let sheet = data[self.at + 4];
        self.steps += 1;
        self.step_end = end;
        self.at += HEAD;
        Some(Event::Step(sheet))
    }
    fn event(&mut self, r: &mut Bytes) -> Option<Event> {
        if self.rows.0 > 0 {
            return self.read_row(r);
        }
        let b = r.byte();
        if b < 0x80 {
            self.cost += 1;
            self.place.0 += b as i32 - 64;
            self.place.1 += r.byte() as i8 as i32;
            let there = |v: i32| (-512 * 16..=1024 * 16).contains(&v);
            let fine = self.down && there(self.place.0) && there(self.place.1);
            return fine.then_some(Event::Move(self.place.0, self.place.1));
        }
        self.layer = b >> 6 & 1;
        let what = b & 0x3f;
        if self.down != matches!(what, what::MOVE | what::REST | what::UP) {
            return None;
        }
        self.cost += match what {
            what::DOWN | what::MOVE | what::REST => 1,
            what::UP => 6,
            _ => 24,
        };
        Some(match what {
            what::DOWN => {
                self.pen = r.pen();
                self.place = (r.place(16), r.place(16));
                self.down = true;
                Event::Down(self.pen, self.place.0, self.place.1)
            }
            what::MOVE => {
                self.place = (r.place(16), r.place(16));
                Event::Move(self.place.0, self.place.1)
            }
            what::REST => Event::Rest,
            what::UP => {
                self.down = false;
                Event::Up
            }
            what::SHAPE => {
                self.pen = r.pen();
                let shape = *Shape::ALL.get(r.byte() as usize)?;
                let (a, b) = ((r.place(1), r.place(1)), (r.place(1), r.place(1)));
                self.place = (b.0 * 16, b.1 * 16);
                Event::Shape(self.pen, shape, a, b)
            }
            what::FILL => {
                let (x, y, color) = (r.short() as i32, r.short() as i32, r.short() as u16);
                self.pen = Pen { ink: ink::FILL, color: color | PAINT, ..self.pen };
                self.place = (x * 16, y * 16);
                Event::Fill(x, y, color)
            }
            what::PASTE => {
                let (w, h, x, y, scale) = (r.short(), r.short(), r.place(1), r.place(1), r.byte());
                if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || !(1..=4).contains(&scale) || r.bad {
                    return None;
                }
                self.rows = (h as u16, w as usize, x, y, scale);
                return self.read_row(r);
            }
            what::CUT => Event::Cut(r.place(1), r.place(1), r.short() as i32, r.short() as i32),
            what::FLIP => Event::Flip(r.byte() != 0),
            what::MERGE => Event::Merge,
            what::ERASE => Event::Erase,
            what::SWAP => Event::Swap,
            _ => return None,
        })
    }
    fn read_row(&mut self, r: &mut Bytes) -> Option<Event> {
        let (left, w, x, y, scale) = self.rows;
        self.line.clear();
        while self.line.len() < w {
            let k = r.byte();
            let v = if k & 0x80 != 0 { r.short() as u16 | PAINT } else { 0 };
            let n = (k & 0x7f) as usize + 1;
            if r.bad || self.line.len() + n > w {
                return None;
            }
            self.line.extend(core::iter::repeat_n(v, n));
        }
        self.rows = (left - 1, w, x, y + scale as i32, scale);
        Some(Event::Row(x, y, scale))
    }
}
struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
    end: usize,
    bad: bool,
}
impl Bytes<'_> {
    fn byte(&mut self) -> u8 {
        if self.at >= self.end {
            self.bad = true;
            return 0;
        }
        self.at += 1;
        self.data[self.at - 1]
    }
    fn short(&mut self) -> i16 {
        i16::from_le_bytes([self.byte(), self.byte()])
    }
    /// Far from any sheet: only in a damaged file. Keeps a line from taking minutes.
    fn place(&mut self, one: i32) -> i32 {
        let v = self.short() as i32;
        self.bad |= v < -512 * one || v > 1024 * one;
        v
    }
    fn pen(&mut self) -> Pen {
        let (ink, size) = (self.byte(), self.byte());
        let (color, seed) = (self.short() as u16, self.short() as u16);
        Pen { ink: ink & 0x7f, size, mirror: ink >> 7 != 0, color, seed }
    }
}
