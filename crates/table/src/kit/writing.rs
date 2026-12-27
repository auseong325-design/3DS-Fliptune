// SPDX-License-Identifier: GPL-3.0-only
//! The text of an `Editor` on paper: letters on the lines or in the squares, boxes, what is marked, the cursor, and the pen on it
use super::{stroke, toward, Cells, Editor, Finger, Layout, Pen, Ruling, BLUE, FAINT, INK, PENCIL, ROUND};
use crate::art::table as art;
use ft_draw::{Align, Font, Rect, Rgba};
use ft_text::fold::is_mark;
use ft_view::input::Phase;

/// A marker went over it.
const MARKED: Rgba = Rgba([255, 214, 64, 120]);
/// Two touches within so many milliseconds and points take a whole word.
const TWICE: (u64, f32) = (350, 10.0);
/// A pen that marks beyond the edge of the paper moves the text by one line every so many milliseconds.
const ROLL: u64 = 80;
/// The same for a whole page
const TURN: u64 = 600;

/// Where a text stands on the paper
pub struct Writing {
    /// Room for the letters, without the margins of the paper
    pub at: Rect,
    pub font: Font,
    /// From one line to the next, or the side of a square
    pub step: f32,
    /// Squares side by side; 0: lines
    pub squares: u16,
    /// How large a hand writes (`Font::Pen`): the same text on a smaller picture of the same paper has the same lines.
    pub size: f32,
    /// The first row that is seen. It follows the cursor.
    pub top: usize,
    /// The paper is turned page by page instead of moving line by line.
    pub pages: bool,
    seen: (usize, u32),
    touched: u64,
    was: (f32, f32),
    /// This touch began on a box: it ticks when it is lifted, and marks from there when it is drawn along.
    boxed: bool,
    rolled: u64,
    /// The line that was ticked last, by its beginning, and how far the pencil has gone through it
    done: (usize, f32),
}
impl Writing {
    pub fn lines(at: Rect, font: Font, step: f32) -> Writing {
        Writing {
            at,
            font,
            step,
            squares: 0,
            size: 1.0,
            top: 0,
            pages: false,
            seen: (usize::MAX, 0),
            touched: 0,
            was: (0.0, 0.0),
            boxed: false,
            rolled: 0,
            done: (0, 1.0),
        }
    }
    /// Squares of `side` points, as many as fit
    pub fn squares(at: Rect, font: Font, side: f32) -> Writing {
        let n = libm::floorf(at.w / side).max(2.0) as u16;
        Writing { squares: n, ..Writing::lines(at, font, side) }
    }
    /// What belongs on the paper under it: the lines, and where the first one stands (`from` of `kit::paper`). `paper`: its place
    pub fn ruling(&self, paper: Rect) -> (Ruling, f32) {
        match self.squares {
            0 => (Ruling::Lines(self.step), self.at.y - paper.y + self.step),
            _ => (Ruling::Squares(self.step), self.at.y - paper.y),
        }
    }
    fn pitch(&self) -> f32 {
        if self.squares > 0 {
            self.step * 1.25
        } else {
            self.step
        }
    }
    /// Rows that are seen at once
    pub fn high(&self) -> usize {
        ((self.at.h + self.pitch() - self.step) / self.pitch()).max(1.0) as usize
    }
    /// The page that is seen, and how many there are, for `pages`
    pub fn page(&self, e: &Editor) -> (usize, usize) {
        (self.top / self.high(), (e.rows() - 1) / self.high() + 1)
    }
    /// Lays the text out and goes where the cursor is. First of all while drawing.
    pub fn fit(&mut self, p: &Pen, e: &mut Editor) {
        let layout = if self.squares > 0 {
            Layout::Squares(self.squares)
        } else {
            Layout::Lines(self.font, (self.at.w / self.size + 0.5) as i32)
        };
        e.right = p.words.tongue.from_right();
        e.fit(p.t, layout);
        let now = (e.at(), e.changes());
        if core::mem::replace(&mut self.seen, now) != now {
            let (row, high) = (e.row_of(e.at()), self.high());
            self.top = if self.pages { row / high * high } else { self.top.clamp((row + 1).saturating_sub(high), row) };
        }
        self.top = self.top.min(e.rows() - 1);
    }
    /// True while the pencil goes through a line that was ticked
    pub fn moves(&mut self, dt: f32) -> bool {
        toward(&mut self.done.1, 1.0, dt, ROUND)
    }
    /// Points on the screen for one of the editor's: it counts squares, or points of the letters.
    fn unit(&self) -> f32 {
        if self.squares > 0 {
            self.step
        } else {
            self.size
        }
    }
    /// Where a row begins on the screen, its foot
    fn foot(&self, row: usize) -> f32 {
        self.at.y + (row as f32 - self.top as f32) * self.pitch() + self.step
    }
    /// The letters. `cursor`: somebody is writing here. Call `fit` before.
    pub fn draw(&self, p: &mut Pen, e: &Editor, ink: Rgba, cursor: bool) {
        let (mut head, mut done) = e.head(self.top);
        for row in (self.top..e.rows()).take(self.high()) {
            let r = e.row(row);
            let foot = self.foot(row);
            let x = |p: &Pen, at: usize| self.at.x + e.x_in(p.t, row, at) * self.unit();
            if let Some(m) = e.marked().filter(|m| cursor && m.start <= r.end && m.end > r.start) {
                let one = self.unit();
                let mut parts = e.spans(p.t, row, m.start.max(r.start)..m.end.min(r.end));
                // a line end that is marked as well shows a little beyond the letters
                if m.end > r.end {
                    let end = e.x_in(p.t, row, r.end);
                    if e.leftward(p.t, r.end) {
                        parts.push((end - 4.0 / one, end));
                    } else if let Some(l) = parts.last_mut().filter(|l| l.1 == end) {
                        l.1 = end + 4.0 / one;
                    } else {
                        parts.push((end, end + 4.0 / one));
                    }
                }
                for (from, to) in parts {
                    let (from, to) = (self.at.x + from * one, (self.at.x + to * one).min(self.at.x + self.at.w));
                    p.l.rect(Rect::new(from, foot - self.step + 2.0, to - from, self.step - 3.0), MARKED, 0.0);
                }
            }
            let ticked = e.ticked(row);
            if ticked.is_some() || e.text()[..r.start].ends_with('\n') {
                (head, done) = (r.start, ticked == Some(true));
            }
            let ink = if done { ink.mix(FAINT, 0.7) } else { ink };
            let right = e.from_right(row);
            if self.squares > 0 {
                self.fill(p, e, row, foot, right, ink);
            } else {
                let y = foot - 3.0 - p.t.line(self.font).1 as f32;
                let from = match ticked {
                    _ if right => self.at.x + libm::roundf(e.indent(p.t, row) * self.size),
                    Some(_) => self.at.x + super::BOX as f32,
                    None => self.at.x,
                };
                if self.font == Font::Pen {
                    let y = foot - (3.0 + p.t.line(self.font).1 as f32) * self.size;
                    p.write_large(self.font, (from, y), 0.0, self.size, ink, &e.printed(&r));
                } else {
                    p.t.draw(p.l, self.font, from, y, ink, &e.printed(&r));
                }
            }
            if done && !r.is_empty() {
                let t = if self.done.0 == head { self.done.1 } else { 1.0 };
                let skip = if ticked.is_some() { r.start + 4 } else { r.start };
                let mut parts = e.spans(p.t, row, skip..r.end).into_iter();
                let all = parts.next().map(|a| (a.0, parts.last().unwrap_or(a).1)).unwrap_or_default();
                let one = self.unit();
                let (from, to) = (self.at.x + all.0 * one, self.at.x + all.1 * one);
                let y = foot - self.step * 0.5;
                stroke(p, (from - 1.0, y), (to + 2.0, y), row as u32 + 3, t, PENCIL.fade(0.8));
            }
            if let Some(done) = ticked {
                let x = match (self.squares > 0, right) {
                    (true, true) => self.at.x + (self.squares as f32 - 0.5) * self.step - 4.5,
                    (true, false) => self.at.x + self.step / 2.0 - 4.5,
                    (false, true) => self.at.x + self.at.w - 10.0,
                    (false, false) => self.at.x,
                };
                tick_box(p, (x, foot - self.step / 2.0 - 5.0), done);
            }
            if let Some(o) = e.open().filter(|o| cursor && o.start >= r.start && o.end <= r.end) {
                let (from, to) = (x(p, o.start), x(p, o.end));
                let (from, to) = if to < from { (to, from) } else { (from, to) };
                p.l.rect(Rect::new(from, foot - 2.0, to - from, 1.0), BLUE, 0.0);
            }
        }
        let row = e.row_of(e.at());
        if cursor && (self.top..self.top + self.high()).contains(&row) {
            let x = e.x(p.t, e.at()) * self.unit();
            // where there is a blank beside it, it keeps clear of the letter on the other side
            let blank = |c: Option<char>| c.is_none_or(char::is_whitespace);
            let (before, after) = e.text().split_at(e.at());
            let aside = blank(before.chars().next_back()) as i32 - blank(after.chars().next()) as i32;
            let aside = match e.leftward(p.t, e.at()) {
                _ if self.squares > 0 => 0.0,
                // clear of the letter on its right
                true => -1.0,
                false => -aside as f32,
            };
            let x = self.at.x + x.clamp(-2.0, self.at.w + 2.0) + aside;
            let y = self.foot(row) - self.step + 2.0;
            p.l.rect(Rect::new(x - 1.0, y, 1.0, self.step - 4.0), BLUE, 0.0);
            p.l.rect(Rect::new(x - 2.0, y - 1.0, 3.0, 1.0), BLUE, 0.0);
            p.l.rect(Rect::new(x - 2.0, y + self.step - 4.0, 3.0, 1.0), BLUE, 0.0);
        }
    }
    /// Letters in squares: each in the middle of its own, clear of the lines. `right`: the first one stands at the right end.
    fn fill(&self, p: &mut Pen, e: &Editor, row: usize, foot: f32, right: bool, ink: Rgba) {
        let text = &e.text()[e.row(row)];
        let mut last = u16::MAX;
        let boxed = e.ticked(row).is_some();
        // two in one square are written smaller where figures would touch the lines
        let pair = if p.t.width(self.font, "00") as f32 > self.step - 2.0 { Font::Small } else { self.font };
        for (c, n) in Cells::new(text, self.squares, boxed).skip(boxed as usize) {
            let s = &text[c];
            let x = self.at.x + if right { self.squares.saturating_sub(n + 1) } else { n } as f32 * self.step;
            let at = Rect::new(x, foot - self.step, self.step + 1.0, self.step + 1.0);
            // a mark behind a full row stands small in the corner of the last square
            let aside = if right { -0.4 } else { 0.4 };
            let at = if n == last { at.moved(self.step * aside, self.step * 0.2) } else { at };
            if self.font == Font::Pen {
                self.by_hand(p, s, (row, n), last == n, (x, foot, right), ink);
                last = n;
                continue;
            }
            last = n;
            // the blank after the second letter does not count
            let two = s.chars().nth(1).is_some_and(|c| !is_mark(c));
            let (f, at) = if two { (pair, Rect { w: at.w + 1.0, ..at }) } else { (self.font, at) };
            if !s.trim().is_empty() {
                p.t.label(p.l, f, at, Align::Middle, ink, s);
            }
        }
    }
    /// A letter as a child puts it into its square: in the middle, but never twice quite the same, and clear of the lines. A full
    /// stop stands on the left, and behind a full row (`after`) in the last corner.
    fn by_hand(
        &self,
        p: &mut Pen,
        s: &str,
        (row, n): (usize, u16),
        after: bool,
        (left, foot, right): (f32, f32, bool),
        ink: Rgba,
    ) {
        let s = s.trim_end();
        let Some(first) = s.chars().next() else { return };
        let (w, room) = (p.t.width(Font::Pen, s).max(1) as f32, self.step - 3.0);
        // a broad letter may come near the lines, but is not written much smaller than its neighbours
        let size = (self.size * 1.06).min((room / w).max(self.size * 0.8)).min((self.step - 0.5) / w);
        let way = (first as u32 ^ (row as u32 * 64 + n as u32) << 5).wrapping_mul(0x9E37_79B1) >> 16;
        let part = |n: u32| (way >> n & 7) as f32 / 7.0 - 0.5;
        let stop = matches!(first, '.' | ',' | '、' | '。');
        let free = self.step + 1.0 - w * size;
        let x = match (after, stop) {
            // these have their ink in the left corner of a square of their own
            (true, true) if first > '⺀' => self.step * 0.62,
            (true, _) => free - 1.0,
            (_, true) => (free * 0.5).min(self.step * 0.2),
            _ => free * 0.5 + part(3) * (free * 0.2).min(1.4),
        };
        let high = p.t.line(Font::Pen).1 as f32 * size;
        let y = foot - self.step * 0.17 - high + part(6) * self.step * 0.07;
        let x = left + if right { free - x } else { x };
        p.write_large(Font::Pen, (x, y), if stop { 0.0 } else { part(0) * 0.1 }, size, ink, s);
    }
    /// The row at a place on the screen, and how far along it
    fn spot(&self, (x, y): (f32, f32)) -> (usize, f32) {
        let row = libm::floorf((y - self.at.y) / self.pitch()).max(0.0) as usize + self.top;
        (row, (x - self.at.x) / self.unit())
    }
    /// The pen on the text: it places the cursor, marks while it is drawn along, takes a word when it touches twice, ticks
    /// boxes. True when something has changed. The pen has to have come down on `at`, a little around it counts.
    pub fn touch(&mut self, e: &mut Editor, f: &Finger, now: u64) -> bool {
        if f.phase == Phase::None || !self.at.inset(-8.0).has(f.from.0, f.from.1) {
            return false;
        }
        let (row, x) = self.spot(f.at);
        let on_box = e.on_box(row, x);
        match f.phase {
            Phase::Down => {
                let near = (f.at.0 - self.was.0).abs().max((f.at.1 - self.was.1).abs()) < TWICE.1;
                let twice = near && now.saturating_sub(self.touched) < TWICE.0;
                (self.touched, self.was) = (if twice { 0 } else { now }, f.at);
                self.boxed = on_box;
                if on_box {
                    return false;
                }
                if twice {
                    e.mark_word();
                } else {
                    e.point(row, x, false);
                }
                true
            }
            Phase::Held if f.far >= 6.0 => {
                let was = e.at();
                if core::mem::take(&mut self.boxed) {
                    let (row, x) = self.spot(f.from);
                    e.point(row, x, false);
                }
                let end = self.top + self.high();
                let (above, below) = (f.at.1 < self.at.y - 4.0, row >= end);
                if above || below {
                    if now.saturating_sub(self.rolled) < if self.pages { TURN } else { ROLL } {
                        return false;
                    }
                    self.rolled = now;
                } else if self.pages {
                    // a page turns when the pen has waited beyond the edge
                    self.rolled = now;
                }
                e.point(if above { self.top.saturating_sub(1) } else { row.min(end) }, x, true);
                e.at() != was
            }
            Phase::Up if f.far < 6.0 && on_box && self.boxed => {
                self.done = (e.head(row).0, 0.0);
                e.tick(row)
            }
            _ => false,
        }
    }
}
/// The box of a list, printed, and a pencil's tick through it. `(x, y)`: its upper left corner
pub fn tick_box(p: &mut Pen, (x, y): (f32, f32), done: bool) {
    let (x, y) = (libm::roundf(x), libm::roundf(y));
    let c = INK.fade(0.75);
    p.l.rect(Rect::new(x, y, 10.0, 1.0), c, 0.0);
    p.l.rect(Rect::new(x, y + 9.0, 10.0, 1.0), c, 0.0);
    p.l.rect(Rect::new(x, y + 1.0, 1.0, 8.0), c, 0.0);
    p.l.rect(Rect::new(x + 9.0, y + 1.0, 1.0, 8.0), c, 0.0);
    if done {
        p.l.sprite(&art::TICK, x - 1.0, y - 4.0, PENCIL, 0.0);
    }
}
