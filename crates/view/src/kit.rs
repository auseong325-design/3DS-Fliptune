// SPDX-License-Identifier: MIT
//! Pieces that behave the same in every theme: long text, places of values, lists that are pushed, strips of letters.
use crate::model::Head;
use alloc::string::String;
use core::ops::Range;
use ft_draw::{list::corner, Align, Blend, Font, List, Rect, Rgba, Tex, Type};

/// Points a second, and the waits before a long text moves and at its end
const RUN: f32 = 34.0;
const WAIT: f32 = 0.9;
const BACK: f32 = 0.45;
/// So far a text may stand out of its place: whatever comes next is further away
const SPILL: f32 = 2.0;

/// The picture does not change by itself any more
pub const STILL: f32 = f32::INFINITY;
/// How far a text that is `over` points too long is pushed to the left after `t` seconds, in whole points, and for how many
/// seconds it stays there: `STILL` when it is back.
pub fn run_at(over: f32, t: f32) -> (f32, f32) {
    let there = WAIT + over / RUN;
    let back = there + WAIT;
    let end = libm::roundf(over);
    let (x, until) = match t {
        t if t < WAIT => (0.0, WAIT),
        t if t < there => match libm::roundf((t - WAIT) * RUN) {
            x if x < end => (x, WAIT + (x + 0.5) / RUN),
            _ => (end, back),
        },
        t if t < back => (end, back),
        t if t < back + BACK => {
            let k = 1.0 - (t - back) / BACK;
            let x = libm::roundf(over * k * k);
            // the last half of a point takes a while
            let k = libm::sqrtf((x - 0.5).max(0.0) / over);
            (x, back + (1.0 - k) * BACK)
        }
        _ => return (0.0, STILL),
    };
    (x, (until - t).max(0.0))
}
/// The time of one long name that runs, for whoever draws it and wants to know when it has to be drawn again.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    /// Seconds since it appeared
    pub since: f32,
    next: f32,
    /// Nothing may move: it stands as at its beginning, and nothing has to be drawn because of it.
    still: bool,
}
impl Default for Run {
    fn default() -> Run {
        Run { since: 0.0, next: STILL, still: false }
    }
}
impl Run {
    /// Another name. Whoever sees that it is another one has it drawn.
    pub fn begin(&mut self) {
        *self = Run { still: self.still, ..Run::default() };
    }
    /// Whether the owner wants it to stand. True when that puts back one on its way
    pub fn stand(&mut self, still: bool) -> bool {
        self.still = still;
        still && core::mem::take(&mut self.since) >= WAIT
    }
    /// True when it does not look like its last picture any more
    pub fn step(&mut self, dt: f32) -> bool {
        self.since += dt;
        self.since >= self.next
    }
    /// It was drawn, and stays like that for so many seconds: what `text` says
    pub fn drawn(&mut self, wait: f32) {
        self.next = if self.still { STILL } else { self.since + wait };
    }
    /// It was not drawn: nothing has to be drawn because of it.
    pub fn hidden(&mut self) {
        self.next = STILL;
    }
    pub fn rest(&self) -> u32 {
        rest(self.next - self.since)
    }
}
/// Milliseconds until the picture that stays for `wait` seconds is another one. Frames that follow each other within a tenth of a
/// second count the time between them, later ones begin anew: whoever runs is asked in between.
pub fn rest(wait: f32) -> u32 {
    if wait == STILL {
        u32::MAX
    } else {
        libm::ceilf(wait * 1000.0).clamp(0.0, 100.0) as u32
    }
}
/// One line of text inside `r`. What does not fit is cut with `…`; with `seconds` above 0 (since it was chosen or appeared)
/// it moves to its end once, waits and comes back. Returns for how many seconds the picture stays as it is.
#[allow(clippy::too_many_arguments)]
pub fn text(l: &mut List, t: &mut Type, f: Font, r: Rect, a: Align, c: Rgba, s: &str, seconds: f32) -> f32 {
    let over = t.width(f, s) as f32 - r.w;
    // too long by a hair: neither the last letter nor a journey is worth that
    let (r, over) = if over > SPILL { (r, over) } else { (Rect { w: r.w + over.max(0.0), ..r }, 0.0) };
    let (x, wait) = if over > 0.0 && seconds > 0.0 { run_at(over, seconds) } else { (0.0, STILL) };
    if wait < STILL && seconds >= WAIT {
        t.pass(l, f, r, x, c, s);
    } else {
        t.draw_in(l, f, r, a, c, s);
    }
    wait
}
/// Names from files often begin alike: `summer-tour-2009-disc-1-…`, a dozen under each other, cut where they begin to differ. Then
/// the beginning is made shorter, and what tells this one from its neighbours is seen. `same`: so many bytes they have in common.
/// `None`: it fits, or the difference is seen as it is.
pub fn apart(t: &Type, f: Font, room: f32, s: &str, same: usize) -> Option<String> {
    let (all, dots) = (t.width(f, s) as f32, t.width(f, "…") as f32);
    if all <= room || same >= s.len() || t.width(f, s.get(..same)?) as f32 <= room * 0.7 {
        return None;
    }
    // from the beginning of the word in which they differ, unless that is far away
    let word = s[..same].rfind(|c: char| !c.is_alphanumeric()).map_or(same, |i| i + 1);
    let from = if s.is_char_boundary(word) && same - word < 12 { word } else { same };
    // a letter keeps its marks
    let from = ft_text::wrap::start(s, from);
    let head = (room - dots - t.width(f, &s[from..]) as f32).max(room * 0.3) as i32;
    let mut used = 0;
    let fits = |&(_, c): &(usize, char)| {
        used += t.letter(f, c);
        used <= head
    };
    let end = s.char_indices().take_while(fits).last().map_or(0, |(i, c)| i + c.len_utf8());
    let begin = s[..end].trim_end_matches(|c: char| !c.is_alphanumeric());
    (end < from).then(|| [begin, "…", &s[from..]].concat())
}
/// How many bytes two names have in common at their beginning; 0 when they are the same altogether
pub fn alike(a: &str, b: &str) -> usize {
    let n = a.chars().zip(b.chars()).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum();
    if n == a.len() && n == b.len() {
        0
    } else {
        n
    }
}
/// So wide is a name on the narrowest tabs of all themes: when one of the five is wider, all are in small letters.
pub const TAB: i32 = 56;
/// The name of a tab in the middle of `r`, in the first of `fonts` that has room for it, otherwise in small letters. The `▾` of
/// the list tab is not a letter: a small arrow of dots, which leaves only when the name would lose its end.
pub fn tab(l: &mut List, t: &mut Type, fonts: &[Font], r: Rect, c: Rgba, name: &str) {
    let (word, arrow) = match name.strip_suffix(" ▾") {
        Some(s) if t.width(Font::Small, s) as f32 > r.w + Type::RIM => (t.tabs_else, 0.0),
        Some(s) => (s, 10.0),
        None => (name, 0.0),
    };
    let fits = |f: &&Font| !t.tabs_small && t.width(**f, word) as f32 <= r.w - arrow;
    let f = fonts.iter().find(fits).map_or(Font::Small, |f| *f);
    // a small name that is still a little too long goes over the rim of `r`
    let wide = t.width(f, word) as f32;
    let arrow = if wide <= r.w - arrow + Type::RIM { arrow } else { 0.0 };
    let wide = wide.min(r.w - arrow + Type::RIM);
    let x = libm::floorf(r.x + (r.w - wide - arrow) / 2.0);
    let line = t.centre(f, Rect { x, w: wide, ..r });
    t.draw_in(l, f, line, Align::Left, c, word);
    if arrow > 0.0 {
        let (x, y) = (x + wide + 3.0, libm::floorf(r.y + r.h / 2.0) - 1.0);
        (0..4).for_each(|i| l.rect(Rect::new(x + i as f32, y + i as f32, 7.0 - 2.0 * i as f32, 1.0), c, 0.0));
    }
}
/// The part that lies in both
pub fn both(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (r, d) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect::new(x, y, (r - x).max(0.0), (d - y).max(0.0))
}

/// The most values one line of the settings shows
pub const CELLS: usize = 6;
/// Where the values of a line of the settings lie, from its right edge leftwards. A theme draws them exactly there, because
/// this is where they are touched. The name has the room left of the first one.
pub fn cells(t: &Type, large: bool, at: Rect, values: &[&str]) -> [Rect; CELLS] {
    let font = if large { Font::Title } else { Font::Body };
    // one long value leaves half of the line to the name
    let long = |v: &&str| t.width(font, v) as f32 > at.w / 2.0 - 18.0;
    let font = if values.len() == 1 && values.iter().any(long) { Font::Body } else { font };
    let mut r = [Rect::default(); CELLS];
    let mut x = at.x + at.w - 6.0;
    for (r, v) in r.iter_mut().zip(values).take(CELLS).rev() {
        let w = (t.width(font, v) as f32 + 12.0).max(28.0);
        x -= w;
        *r = Rect::new(x, at.y + 3.0, w, at.h - 6.0);
        x -= 2.0;
    }
    r
}

/// The band between two circles round `middle`: each a radius and its colours at the top and at the bottom.
pub fn ring(l: &mut List, middle: (f32, f32), outer: (f32, [Rgba; 2]), inner: (f32, [Rgba; 2])) {
    const N: usize = 48;
    /// Cosine and sine of one part of the circle
    const PART: (f32, f32) = (0.991_444_9, 0.130_526_2);
    let mut to = (0.0, -1.0);
    let mut v = [[corner(middle, (0.0, 0.0), Rgba::WHITE, 0.0); N + 1]; 2];
    for i in 0..=N {
        for (v, (r, c)) in v.iter_mut().zip([outer, inner]) {
            let at = (middle.0 + r * to.0, middle.1 + r * to.1);
            v[i] = corner(at, (0.0, 0.0), c[0].mix(c[1], (to.1 + 1.0) * 0.5), 0.0);
        }
        to = (to.0 * PART.0 - to.1 * PART.1, to.0 * PART.1 + to.1 * PART.0);
    }
    l.band(Tex::NONE, Blend::Alpha, &v[0], &v[1]);
}
/// 0 to 1, quick at first and slow at the end
pub fn ease(t: f32) -> f32 {
    let r = 1.0 - t.clamp(0.0, 1.0);
    1.0 - r * r * r
}
/// Moves `v` towards `to`, a whole way (1) in `seconds`. True while it was not there yet.
pub fn toward(v: &mut f32, to: f32, dt: f32, seconds: f32) -> bool {
    if *v == to {
        return false;
    }
    let step = dt / seconds;
    *v = if (to - *v).abs() <= step { to } else { *v + step * (to - *v).signum() };
    true
}

/// The part of a sheet that is open after `t` of its way: it unfolds away from the thing that was touched. The choices in it
/// are clipped to this.
pub fn unfold(at: Rect, from: Rect, t: f32) -> Rect {
    let h = libm::roundf(at.h * (0.12 + 0.88 * ease(t)));
    let below = from.y + from.h / 2.0 < at.y + at.h / 2.0;
    Rect { y: if below { at.y } else { at.y + at.h - h }, h, ..at }
}
/// Many small values as one number, to see whether anything has changed since the last picture
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Print(pub u32);
impl Default for Print {
    fn default() -> Print {
        Print(0x811C_9DC5)
    }
}
impl Print {
    pub fn n(&mut self, v: u32) -> &mut Print {
        self.0 = (self.0 ^ v).wrapping_mul(0x0100_0193);
        self.0 ^= self.0 >> 15;
        self
    }
    pub fn s(&mut self, s: &str) -> &mut Print {
        s.bytes().for_each(|b| self.0 = (self.0 ^ b as u32).wrapping_mul(0x0100_0193));
        self.n(s.len() as u32)
    }
}

/// A push: how much of the way is left after a second, as the exponent of e. The same on every frame rate.
const GLIDE: f32 = 3.4;
const SETTLE: f32 = 16.0;
/// Points a second: the end of a glide does not creep, and a flick does not run away
const LEAST: f32 = 36.0;
const MOST: f32 = 5200.0;
/// How far a list can be drawn over its end
const SOFT: f32 = 34.0;
/// Seconds for a chosen row to come out
const CHOOSE: f32 = 0.1;

/// A list under the hand. Knows only how many rows there are, so 20,000 cost no more than six.
#[derive(Clone, Copy, Debug, Default)]
pub struct Roll {
    /// Rows, height of one, height of what is seen (a whole number of rows)
    pub n: u32,
    pub row: f32,
    pub view: f32,
    /// Points of the list above the first visible one
    pos: f32,
    goal: f32,
    pull: f32,
    /// `pos` when the hand took hold of it
    held: Option<f32>,
    /// Stands between two rows because of `nudge`
    between: bool,
    pub chosen: u32,
    /// How far the chosen row has come out, and rows that go back in
    out: f32,
    back: [(u32, f32); 3],
    /// Seconds since it was chosen, for names that run
    pub since: f32,
}
impl Roll {
    /// Before anything else in a frame: the list may have become shorter, the letters larger.
    pub fn fit(&mut self, n: u32, row: f32, view: f32) {
        if self.row != row && self.row > 0.0 {
            let top = self.pos / self.row;
            (self.pos, self.goal, self.held) = (top * row, top * row, None);
        }
        (self.n, self.row, self.view) = (n, row, view);
        self.chosen = self.chosen.min(n.saturating_sub(1));
        if self.held.is_none() && self.goal > self.end() {
            self.goal = self.end();
            self.pull = SETTLE;
        }
    }
    fn end(&self) -> f32 {
        (self.n as f32 * self.row - self.view).max(0.0)
    }
    /// Points from the top of the list to the top of what is seen, whole ones
    pub fn top(&self) -> f32 {
        let over = |d: f32| SOFT * d / (d + 2.0 * SOFT);
        let p = match self.pos {
            p if p < 0.0 => -over(-p),
            p if p > self.end() => self.end() + over(p - self.end()),
            p => p,
        };
        libm::roundf(p)
    }
    /// Rows that can be seen
    pub fn seen(&self) -> Range<u32> {
        let first = (self.top().max(0.0) / self.row) as u32;
        let last = libm::ceilf((self.top() + self.view) / self.row).max(0.0) as u32;
        first..last.min(self.n)
    }
    /// The first row that is seen as a whole
    pub fn first(&self) -> u32 {
        (libm::ceilf(self.top() / self.row).max(0.0) as u32).min(self.n.saturating_sub(1))
    }
    pub fn row_at(&self, y: f32) -> Option<u32> {
        let i = libm::floorf((self.top() + y) / self.row);
        (i >= 0.0 && i < self.n as f32).then_some(i as u32)
    }
    pub fn y(&self, i: u32) -> f32 {
        i as f32 * self.row - self.top()
    }
    /// What is seen, as parts of the whole; `None` when everything is seen
    pub fn part(&self) -> Option<(f32, f32)> {
        let all = self.n as f32 * self.row;
        let top = self.top().clamp(0.0, self.end());
        (all > self.view + 0.5).then_some((top / all, (top + self.view) / all))
    }
    pub fn moving(&self) -> bool {
        self.held.is_none() && self.pos != self.goal
    }
    /// A finger stops it where it is.
    pub fn hold(&mut self) {
        self.goal = self.pos;
    }
    /// The hand has moved so far since it took hold, down is more.
    pub fn drag(&mut self, dy: f32) {
        let from = *self.held.get_or_insert(self.pos);
        self.pos = from - dy;
        self.goal = self.pos;
    }
    /// Lets go: glides on, ends with a whole row at the top.
    pub fn release(&mut self, speed: f32) {
        self.held = None;
        self.between = false;
        let v = (-speed).clamp(-MOST, MOST);
        let far = if v.abs() < 60.0 { self.pos } else { self.pos + v / GLIDE };
        self.goal = (libm::roundf(far / self.row) * self.row).clamp(0.0, self.end());
        let way = (self.goal - self.pos).abs().max(0.01);
        self.pull = if (self.goal - self.pos) * v > 0.0 { (v.abs() / way).clamp(GLIDE, SETTLE) } else { SETTLE };
    }
    /// Pushes it by so many points now (C-stick, a row that is carried to the edge). `settle` when that is over.
    pub fn nudge(&mut self, points: f32) {
        self.held = None;
        self.pos = (self.pos + points).clamp(0.0, self.end());
        self.goal = self.pos;
        self.between = true;
    }
    pub fn settle(&mut self) {
        if self.between && self.held.is_none() {
            self.release(0.0);
        }
    }
    /// Goes on by so many rows.
    pub fn turn(&mut self, rows: f32) {
        self.held = None;
        self.goal = (libm::roundf(self.goal / self.row + rows) * self.row).clamp(0.0, self.end());
        self.pull = SETTLE;
    }
    /// Brings a row to the middle, softly.
    pub fn centre(&mut self, row: u32) {
        let first = row as f32 - libm::floorf((self.view / self.row - 1.0) / 2.0);
        self.held = None;
        self.goal = (first * self.row).clamp(0.0, self.end());
        self.pull = SETTLE / 2.0;
    }
    /// Puts this row to the top at once (strip of letters, a remembered place).
    pub fn jump(&mut self, row: u32) {
        self.held = None;
        self.pos = (row as f32 * self.row).min(self.end());
        self.goal = self.pos;
    }
    /// Chooses a row; `show`: and brings it into view, with one more row beside it.
    pub fn choose(&mut self, i: u32, show: bool) {
        let i = i.min(self.n.saturating_sub(1));
        if i != self.chosen {
            // one that is still on its way back turns round where it is
            let out = self.back.iter_mut().find(|b| b.0 == i).map_or(0.0, |b| core::mem::take(&mut b.1));
            let old = (self.chosen, self.out);
            self.back.rotate_right(1);
            self.back[0] = old;
            (self.chosen, self.out, self.since) = (i, out, 0.0);
        }
        if show {
            self.show(i);
        }
    }
    fn show(&mut self, i: u32) {
        let (least, most) = ((i as f32 + 2.0) * self.row - self.view, (i as f32 - 1.0) * self.row);
        self.held = None;
        // from a glide the row it would end at, on whole rows
        let from = libm::roundf(self.goal / self.row) * self.row;
        self.goal = from.min(most).max(least).clamp(0.0, self.end());
        self.pull = SETTLE;
    }
    /// The chosen one is there from the beginning, a little above the middle, without any movement.
    pub fn open_at(&mut self, i: u32) {
        *self = Roll {
            n: self.n,
            row: self.row,
            view: self.view,
            chosen: i.min(self.n.saturating_sub(1)),
            out: 1.0,
            ..*self
        };
        self.back = Default::default();
        self.since = 0.0;
        let above = libm::floorf((self.view / self.row - 1.0) / 2.0).max(0.0) as u32;
        self.jump(self.chosen.saturating_sub(above));
    }
    /// Moves on. True while anything looks different from before.
    pub fn step(&mut self, dt: f32) -> bool {
        let before = self.top();
        if self.held.is_none() && self.pos != self.goal {
            let d = self.goal - self.pos;
            let step = (d.abs() * (1.0 - libm::expf(-self.pull * dt))).max(LEAST * dt);
            self.pos = if step >= d.abs() { self.goal } else { self.pos + step * d.signum() };
        }
        self.since += dt;
        let mut moved = self.top() != before || self.moving();
        moved |= toward(&mut self.out, 1.0, dt, CHOOSE);
        for b in &mut self.back {
            moved |= toward(&mut b.1, 0.0, dt, CHOOSE);
        }
        moved
    }
    /// How far row `i` is out: 1 for the one chosen a while ago
    pub fn out(&self, i: u32) -> f32 {
        if i == self.chosen {
            return ease(self.out);
        }
        self.back.iter().find(|b| b.0 == i).map_or(0.0, |b| ease(b.1))
    }
}

/// The most letters on a strip
pub const MARKS: usize = 24;
/// Which of the letters are written on a strip `h` points high, by their number: all, or as many as there is room for, evenly
/// spread. 10 points each: at 9 they touch, and the 14 of Hangul just fit.
pub fn marks(h: f32, heads: &[Head]) -> impl Iterator<Item = &'static str> + '_ {
    marked(h, heads.len()).map(|i| heads[i].letter)
}
/// The same as numbers
pub fn marked(h: f32, all: usize) -> impl Iterator<Item = usize> {
    let room = ((h / 10.0) as usize).clamp(1, MARKS).min(all);
    (0..room).map(move |i| i * all / room)
}
/// The place among all letters for a finger at `y` of a strip `h` high
pub fn letter_at(y: f32, h: f32, heads: &[Head]) -> Option<usize> {
    let i = (y / h * heads.len() as f32).max(0.0) as usize;
    (!heads.is_empty()).then(|| i.min(heads.len() - 1))
}
/// The letter the list stands at: the last one that begins at or before this row
pub fn letter_of(row: u32, heads: &[Head]) -> Option<usize> {
    heads.partition_point(|h| h.row <= row).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pens() -> Type {
        let mut t = Type::new();
        let font = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/body.ftf");
        t.add(Font::Body, std::fs::read(font).unwrap()).unwrap();
        t
    }

    /// The strip is 18 points wide in every theme, and the bubble beside it 34 or more.
    #[test]
    fn the_letters_of_every_alphabet_fit() {
        let mut t = Type::new();
        for (f, name) in [(Font::Small, "small"), (Font::Title, "title")] {
            let path = format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
            t.add(f, std::fs::read(path).unwrap()).unwrap();
        }
        let mut wide = vec![];
        for tongue in 0..ft_text::tongue::ALL.len() {
            for name in ft_text::order::names(ft_text::Order::of(tongue)) {
                let (small, title) = (t.width(Font::Small, name), t.width(Font::Title, name));
                if small > 18 || title > 32 {
                    wide.push((name, small, title));
                }
            }
        }
        assert!(wide.is_empty(), "{wide:?}");
    }
    /// Names of files that begin alike show where they differ, others are cut at their end as always.
    #[test]
    fn long_names_show_what_tells_them_apart() {
        let t = pens();
        let shown = |a: &str, b: &str, room: f32| {
            let s = apart(&t, Font::Body, room, a, alike(a, b));
            if let Some(s) = &s {
                assert!(s.contains('…') && s.len() < a.len() + 3);
            }
            s
        };
        let live = |s: &str| ["harbour-lights-summer-tour-2009-disc-1-", s].concat();
        let (a, b) = (live("rain-on-the-pier"), live("night-ferry-to-the-far-island-of-the-lighthouse"));
        let (a, b) = (shown(&a, &b, 170.0).unwrap(), shown(&b, &a, 170.0).unwrap());
        assert!(a.starts_with("harbour") && a.ends_with("…rain-on-the-pier"), "{a}");
        assert!(b.starts_with("harbour") && b.contains("…night-ferry"), "{b}");
        // the shorter one uses all the room there is
        assert!(t.width(Font::Body, &a) as f32 > 140.0);
        // a letter that differs only in its marks is seen with them
        let thai = |s: &str| ["กขคงจฉชซฌญฎฏฐฑฒณดตถท", s].concat();
        assert!(shown(&thai("ี่"), &thai("ี้"), 100.0).unwrap().ends_with("…ที่"));
        // whole words, unless they are long
        let long = |s: &str| ["하나둘셋넷다섯여섯일곱여덟아홉열하나둘셋넷", s].concat();
        assert!(shown(&long("가"), &long("나"), 100.0).unwrap().ends_with("…가"));
        // there is room for it; they differ at the beginning; it is the same name
        assert_eq!(shown(&live("a"), &live("b"), 400.0), None);
        assert_eq!(shown("rain on the pier, live from the harbour", "night", 100.0), None);
        assert_eq!(shown(&live("a"), &live("a"), 100.0), None);
        assert_eq!([alike("가나", "가다"), alike("", "a"), alike("ab", "abc")], [3, 0, 2]);
    }
    /// It lay there cut for a point, and was drawn anew for two seconds without a change
    #[test]
    fn a_text_that_is_too_long_by_a_hair_is_shown() {
        let mut t = pens();
        let (name, f) = ("Long Road Home", Font::Body);
        let all = t.width(f, name) as f32;
        let mut show = |w: f32, seconds: f32| {
            let mut l = List::default();
            let wait = text(&mut l, &mut t, f, Rect::new(0.0, 0.0, w, 16.0), Align::Left, Rgba::WHITE, name, seconds);
            (wait, l)
        };
        let (_, whole) = show(all, 0.0);
        for less in [0.4, 1.0, 2.0] {
            for seconds in [0.0, 0.1, 1.5] {
                let (wait, l) = show(all - less, seconds);
                assert!(wait == STILL && l.verts == whole.verts, "{less} {seconds}");
            }
        }
        assert!(show(all - 3.0, 0.1).0 < STILL && show(all - 3.0, 0.0).1.verts != whole.verts);
    }
    #[test]
    fn long_text_goes_once_and_rests() {
        let (mut last, mut far, mut until) = (0.0, 0.0f32, 0.0);
        for i in 0..2000 {
            let t = i as f32 / 60.0;
            let (x, wait) = run_at(80.0, t);
            assert!(x == last || t >= until - 0.0001, "{x} at {t}, promised until {until}");
            until = t + wait;
            assert!((0.0..=80.0).contains(&x));
            assert!((x - last).abs() < 8.0, "jump from {last} to {x}");
            assert!(wait < STILL || x == 0.0);
            (last, far) = (x, far.max(x));
        }
        assert_eq!((last, far), (0.0, 80.0));
    }
    fn roll(n: u32) -> Roll {
        let mut r = Roll::default();
        r.fit(n, 24.0, 144.0);
        r.open_at(0);
        r
    }
    fn settle(r: &mut Roll, hz: f32) -> f32 {
        let mut t = 0.0;
        while r.step(1.0 / hz) {
            t += 1.0 / hz;
            assert!(t < 5.0);
        }
        t
    }
    #[test]
    fn it_follows_the_hand_and_rests_on_whole_rows() {
        let mut r = roll(20_000);
        for i in 0..100 {
            r.drag(-(i as f32));
            assert_eq!(r.top(), i as f32);
        }
        r.release(-900.0);
        let t = settle(&mut r, 60.0);
        assert_eq!(r.top() % 24.0, 0.0);
        assert!(r.top() > 300.0 && t < 2.0, "{} {t}", r.top());
        assert_eq!(r.seen().len(), 6);
        assert_eq!(r.chosen, 0);
        // let go without speed: the nearest row
        r.drag(-13.0);
        let want = r.top() + 11.0;
        r.release(0.0);
        assert!(settle(&mut r, 60.0) < 0.35);
        assert_eq!(r.top(), want);
    }
    #[test]
    fn a_glide_is_the_same_on_every_frame_rate() {
        let ends = [15.0, 30.0, 60.0, 240.0].map(|hz| {
            let mut r = roll(20_000);
            r.drag(-50.0);
            r.release(-1500.0);
            for _ in 0..(hz * 0.4) as u32 {
                r.step(1.0 / hz);
            }
            let half = r.top();
            settle(&mut r, hz);
            (half, r.top())
        });
        for e in ends {
            assert!((e.0 - ends[2].0).abs() < 4.0 && e.1 == ends[2].1, "{ends:?}");
        }
    }
    #[test]
    fn soft_ends() {
        let mut r = roll(30);
        r.drag(500.0);
        assert!((-SOFT..-10.0).contains(&r.top()), "{}", r.top());
        r.release(2000.0);
        settle(&mut r, 60.0);
        assert_eq!(r.top(), 0.0);
        r.drag(-100.0);
        r.release(-9000.0);
        settle(&mut r, 60.0);
        assert_eq!((r.top(), r.seen()), (24.0 * 24.0, 24..30));
        let mut few = roll(3);
        few.drag(-40.0);
        few.release(-400.0);
        settle(&mut few, 60.0);
        assert_eq!((few.top(), few.part()), (0.0, None));
    }
    #[test]
    fn buttons_bring_the_chosen_row_back() {
        let mut r = roll(200);
        r.drag(-1200.0);
        r.release(0.0);
        settle(&mut r, 60.0);
        assert_eq!((r.chosen, r.top()), (0, 1200.0));
        r.choose(1, true);
        settle(&mut r, 60.0);
        assert_eq!((r.chosen, r.top()), (1, 0.0));
        for i in 2..200 {
            r.choose(i, true);
            settle(&mut r, 60.0);
            assert!(r.seen().contains(&i) && (r.seen().contains(&(i + 1)) || i == 199));
            assert_eq!(r.top() % 24.0, 0.0);
        }
        assert_eq!((r.out(199), r.out(198)), (1.0, 0.0));
        assert!(!r.step(1.0));
        r.fit(5, 24.0, 144.0);
        settle(&mut r, 60.0);
        assert_eq!((r.chosen, r.top()), (4, 0.0));
        r.fit(0, 24.0, 144.0);
        assert_eq!((r.chosen, r.seen(), r.row_at(3.0)), (0, 0..0, None));
    }
    #[test]
    fn pushed_by_a_stick_and_to_the_middle() {
        let mut r = roll(100);
        for _ in 0..50 {
            r.nudge(3.3);
            r.step(1.0 / 60.0);
        }
        assert_eq!(r.top(), 165.0);
        r.settle();
        settle(&mut r, 60.0);
        assert_eq!(r.top(), 168.0);
        r.settle();
        assert!(!r.step(1.0));
        r.centre(50);
        settle(&mut r, 60.0);
        assert_eq!(r.seen(), 48..54);
        r.turn(-6.0);
        settle(&mut r, 60.0);
        assert_eq!(r.seen(), 42..48);
        r.nudge(1e9);
        assert_eq!(r.seen(), 94..100);
    }
    #[test]
    fn letters() {
        let heads: Vec<Head> = (0..43).map(|i| Head { letter: "A", row: i * 10 }).collect();
        assert!(marks(144.0, &heads).count() <= 14);
        assert_eq!(marks(144.0, &heads[..14]).count(), 14);
        let some: Vec<_> = marked(144.0, 18).collect();
        assert_eq!((some.len(), some[0], some[13]), (14, 0, 16));
        assert_eq!((letter_at(0.0, 144.0, &heads), letter_at(143.9, 144.0, &heads)), (Some(0), Some(42)));
        assert_eq!((letter_at(200.0, 144.0, &heads), letter_at(-5.0, 144.0, &[])), (Some(42), None));
        assert_eq!((letter_of(0, &heads), letter_of(29, &heads), letter_of(9, &heads[1..])), (Some(0), Some(2), None));
    }
}
