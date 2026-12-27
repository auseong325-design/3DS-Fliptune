// SPDX-License-Identifier: MIT
//! The papers of the music box, flat over the lower screen: the list of all tunes, the strip above the board with name, tempo and
//! length, the keys for the name, and the question before the oldest thing leaves the full tin. What a finger does on them is
//! decided here, `Works` does it.
use super::smooth;
use crate::{
    art::cassette as ui,
    build::even,
    keys::{Key, Keyboard},
    skin::KeyKind,
    toy::bar::CREAM,
    words::Words,
};
use alloc::{string::String, vec::Vec};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Tex, Type};
use ft_toys::{self as rules, musicbox::SHOWN, phys::musicbox::MbTune, Touch};

const INK: Rgba = Rgba::hex(0x463432);
const FAINT: Rgba = Rgba::hex(0x9A8672);
const RED: Rgba = Rgba::hex(0xC22E2A);
const GREEN: Rgba = Rgba::hex(0x2F6B5C);
const SHADOW: Rgba = Rgba([6, 26, 24, 130]);
/// The list and its rows; the lower edge is the upper one of the bar
const PAPER: Rect = Rect { x: 34.0, y: 6.0, w: 252.0, h: 192.0 };
const ROW: f32 = 27.0;
const HEAD: f32 = 3.0;
/// The sheet with the keys: `Face::places` begins below it
const LINE: Rect = Rect { x: 10.0, y: 12.0, w: 300.0, h: 38.0 };
const KEYS: Rect = Rect { x: 4.0, y: 6.0, w: 312.0, h: 194.0 };
/// The question and its two answers
const ASKS: Rect = Rect { x: 34.0, y: 46.0, w: 252.0, h: 116.0 };
const NO: Rect = Rect { x: 44.0, y: 120.0, w: 112.0, h: 32.0 };
const YES: Rect = Rect { x: 164.0, y: 120.0, w: 112.0, h: 32.0 };
/// The strip above the board, and the tools on it
const STRIP: Rect = Rect { x: 6.0, y: 5.0, w: 308.0, h: 36.0 };
const TOOLS: [(Tool, Rect); 7] = [
    (Tool::Name, Rect { x: 6.0, y: 5.0, w: 98.0, h: 36.0 }),
    (Tool::Slower, Rect { x: 104.0, y: 5.0, w: 28.0, h: 36.0 }),
    (Tool::Faster, Rect { x: 170.0, y: 5.0, w: 28.0, h: 36.0 }),
    (Tool::Shorter, Rect { x: 200.0, y: 5.0, w: 27.0, h: 36.0 }),
    (Tool::Longer, Rect { x: 253.0, y: 5.0, w: 27.0, h: 36.0 }),
    (Tool::Clear, Rect { x: 282.0, y: 5.0, w: 32.0, h: 36.0 }),
    (Tool::Back, Rect { x: 262.0, y: 162.0, w: 50.0, h: 34.0 }),
];
/// The whole tune, small, below the board, and where a finger takes it: from the board to the bar
const WHOLE: Rect = Rect { x: 8.0, y: 199.0, w: 236.0, h: 9.0 };
const TAKES: Rect = Rect { x: 6.0, y: 197.0, w: 240.0, h: 12.0 };
/// Steps: a paper comes or goes, a finger that rests begins to repeat, and does it again
const COMES: f32 = 13.0;
const WAITS: u16 = 26;
const AGAIN: u16 = 6;
/// A finger that went farther than that, in points, pulls the list and chooses nothing
const PULLS: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Name,
    Slower,
    Faster,
    Shorter,
    Longer,
    Clear,
    /// The board goes back.
    Back,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Page {
    #[default]
    None,
    List,
    Name,
    /// The bin is full.
    Full,
}
/// What a paper wants from the box
#[derive(Clone, Debug, PartialEq)]
pub enum Does {
    /// The tune in this row
    Take(usize),
    Name(String),
    Tool(Tool),
    /// This part of the tune, 0 to 1, is wanted on the board
    Look(f32),
    /// The answer to `Page::Full`
    Throw(bool),
    /// A key or a leaf was touched
    Tap,
    Shut,
}
#[derive(Clone, Copy, PartialEq)]
enum On {
    Nothing,
    Beside,
    Rows,
    Key(Key),
    Tool(Tool),
    Whole,
    Yes(bool),
}
#[derive(Default)]
pub struct Panel {
    pub page: Page,
    /// The one that is seen while it goes, and how much of it is there
    seen: Page,
    there: f32,
    /// The list: title and composer of each row, the one the buttons are at, how far it is pushed up, and how fast it goes on
    pub rows: Vec<(String, String)>,
    pub at: usize,
    up: f32,
    speed: f32,
    /// Where the finger came down and is, on what, and for how many steps
    from: (f32, f32),
    pen: (f32, f32),
    on: Option<On>,
    pulls: bool,
    rests: u16,
    keys: Option<Keyboard>,
    /// Buttons that were held when a paper came or went mean nothing until they are let go
    old: u16,
    held: u16,
    now: u64,
    /// Something is to be seen that was not there before
    fresh: bool,
}
fn has(r: Rect, (x, y): (f32, f32)) -> bool {
    r.has(x, y)
}
impl Panel {
    /// A paper has the finger and the buttons.
    pub fn open(&self) -> bool {
        self.page != Page::None
    }
    /// All of the paper lies there.
    pub fn lies(&self) -> bool {
        self.there >= 1.0 && matches!(self.page, Page::List | Page::Name)
    }
    /// The works of the box, which reach up to this line, lie below the paper: they need not be drawn.
    pub fn hides(&self) -> bool {
        const WORKS: f32 = 44.0;
        self.page == Page::List && PAPER.y + Self::low(self.there) < WORKS || self.covers()
    }
    /// While the keys come or go, their upper edge: nothing is seen of what is painted below that.
    pub fn edge_above(&self) -> Option<f32> {
        let part = self.seen == Page::Name && self.there > 0.0;
        part.then(|| KEYS.y + Self::low(self.there) + 4.0)
    }
    /// So far below its place a paper is, when this much of it is there: it comes from below the bar.
    fn low(there: f32) -> f32 {
        (1.0 - smooth(there)) * 206.0
    }
    /// and nothing of the box is seen beside it.
    pub fn covers(&self) -> bool {
        self.lies() && self.page == Page::Name
    }
    pub fn rest(&self) -> bool {
        !self.fresh && self.on.is_none() && self.speed == 0.0 && self.there == self.open() as u8 as f32
    }
    pub fn show(&mut self, page: Page) {
        (self.page, self.seen) = (page, if page == Page::None { self.seen } else { page });
        (self.on, self.pulls, self.speed, self.old, self.fresh) = (None, false, 0.0, self.held, true);
        if page == Page::List {
            // the one that is in the box stands in the middle
            self.up = self.edge(self.at as f32 * ROW - (PAPER.h - ROW) / 2.0);
        }
    }
    pub fn name(&mut self, tongue: usize, title: &str) {
        let mut keys = Keyboard::new(tongue);
        // three bytes a letter at most, but nothing of a longer name is lost
        keys.most = title.chars().count().max(23);
        keys.set(title);
        self.keys = Some(keys);
        self.show(Page::Name);
    }
    /// Gone at once: the box is put away.
    pub fn away(&mut self) {
        self.show(Page::None);
        self.there = 0.0;
    }
    fn edge(&self, up: f32) -> f32 {
        up.clamp(0.0, (self.rows.len() as f32 * ROW + 2.0 * HEAD - PAPER.h).max(0.0))
    }
    fn under(&self, p: (f32, f32)) -> On {
        match self.page {
            Page::None if has(TAKES, p) => On::Whole,
            Page::None => TOOLS.iter().find(|t| has(t.1, p)).map_or(On::Nothing, |t| On::Tool(t.0)),
            Page::List if has(PAPER, p) => On::Rows,
            Page::Full => match (has(YES, p), has(NO, p)) {
                (true, _) => On::Yes(true),
                (_, true) => On::Yes(false),
                _ => On::Nothing,
            },
            Page::Name if has(KEYS, p) => {
                let key = self.keys.as_ref().and_then(|k| k.face().places().find(|(_, r)| has(*r, p)));
                key.map_or(On::Nothing, |(k, _)| On::Key(k))
            }
            _ => On::Beside,
        }
    }
    /// Something beside the board under a finger that comes down while that is out
    pub fn tool(&self, p: (f32, f32)) -> bool {
        self.page == Page::None && matches!(self.under(p), On::Tool(_) | On::Whole)
    }
    /// The part of the tune under a finger
    fn part(x: f32) -> f32 {
        ((x - WHOLE.x) / WHOLE.w).clamp(0.0, 1.0)
    }
    /// What is left of the buttons for the box: one that has shut a paper means nothing to it until it is let go.
    pub fn left(&self, held: u16) -> u16 {
        if self.open() {
            0
        } else {
            held & !self.old
        }
    }
    /// The finger came down on a tool or on a paper and is still there.
    pub fn holds(&self) -> bool {
        self.on.is_some()
    }
    pub fn touch(&mut self, t: Touch) -> Option<Does> {
        self.fresh = true;
        match t {
            Touch::Down(x, y) => {
                (self.from, self.pen, self.pulls, self.rests) = ((x, y), (x, y), false, 0);
                self.on = Some(self.under((x, y)));
                self.speed = 0.0;
                (self.on == Some(On::Whole)).then(|| Does::Look(Self::part(x)))
            }
            Touch::Move(x, y) => {
                self.pulls |= libm::hypotf(x - self.from.0, y - self.from.1) > PULLS;
                if self.on == Some(On::Rows) && self.pulls {
                    self.speed = self.pen.1 - y;
                    self.up = self.edge(self.up + self.speed);
                }
                self.pen = (x, y);
                (self.on == Some(On::Whole)).then(|| Does::Look(Self::part(x)))
            }
            Touch::Cancel => {
                self.on = None;
                None
            }
            Touch::Up => {
                let on = self.on.take()?;
                let same = self.under(self.pen) == on;
                match on {
                    On::Rows if !self.pulls => {
                        let row = (self.pen.1 - PAPER.y - HEAD + self.up).max(0.0) / ROW;
                        ((row as usize) < self.rows.len()).then_some(Does::Take(row as usize))
                    }
                    On::Beside if same && !self.pulls => Some(Does::Shut),
                    On::Tool(t) if same && self.rests < WAITS => Some(Does::Tool(t)),
                    On::Yes(yes) if same => Some(Does::Throw(yes)),
                    On::Key(k) if same && self.rests < WAITS => self.key(k, false),
                    _ => None,
                }
            }
        }
    }
    fn key(&mut self, k: Key, held: bool) -> Option<Does> {
        let keys = self.keys.as_mut()?;
        self.fresh = true;
        if k == Key::Go {
            return Some(Does::Name(keys.text.trim().into()));
        }
        keys.press(k, held, self.now);
        Some(Does::Tap)
    }
    /// The buttons while a paper lies there
    pub fn buttons(&mut self, held: u16) -> Option<Does> {
        self.old &= held;
        let press = held & !self.held & !self.old;
        self.held = held;
        if !self.open() {
            return None;
        }
        let on = |k: u16| press & k != 0;
        if self.page == Page::List && press & (rules::UP | rules::DOWN) != 0 {
            let n = self.rows.len().max(1);
            self.at = if on(rules::UP) { (self.at + n - 1) % n } else { (self.at + 1) % n };
            // the row is seen, and one more on either side of it
            let y = self.at as f32 * ROW;
            self.up = self.edge(self.up.clamp(y + 2.0 * ROW + 2.0 * HEAD - PAPER.h, (y - ROW).max(0.0)));
            self.fresh = true;
            return Some(Does::Tap);
        }
        match self.page {
            _ if on(rules::B) => Some(if self.page == Page::Full { Does::Throw(false) } else { Does::Shut }),
            Page::List if on(rules::A) => Some(Does::Take(self.at)),
            Page::Full if on(rules::A) => Some(Does::Throw(true)),
            Page::Name if on(rules::A) => self.key(Key::Go, false),
            _ => None,
        }
    }
    pub fn step(&mut self) -> Option<Does> {
        self.fresh = false;
        self.now += 1000 / 60;
        let to = self.open() as u8 as f32;
        // the keys come over the board, where there is much to paint already: quickly
        let by = if self.seen == Page::Name { 2.0 / COMES } else { 1.0 / COMES };
        self.there += (to - self.there).clamp(-by, by);
        if self.on.is_none() && self.speed != 0.0 {
            let was = self.up;
            self.up = self.edge(self.up + self.speed);
            self.speed *= 0.94;
            if was == self.up || self.speed.abs() < 0.2 {
                self.speed = 0.0;
            }
        }
        let on = self.on.filter(|&on| self.under(self.pen) == on)?;
        self.rests = self.rests.saturating_add(1);
        let again = self.rests >= WAITS && (self.rests - WAITS).is_multiple_of(AGAIN);
        match on {
            On::Tool(t @ (Tool::Slower | Tool::Faster | Tool::Shorter | Tool::Longer)) if again => Some(Does::Tool(t)),
            On::Key(Key::Back) if again => self.key(Key::Back, false),
            // a long press writes what stands in the corner
            On::Key(k @ Key::Letter(_)) if self.rests == WAITS => self.key(k, true),
            _ => None,
        }
    }

    /// The strip above the board; `there`: how much of the board is out, `can`: a change can be kept, `back`: the pins that were
    /// taken out can come back
    pub fn strip(&self, l: &mut List, t: &mut Type, b: &Bar) {
        let k = smooth(b.there);
        let down = |r: Rect| r.moved(0.0, (k - 1.0) * 52.0);
        sheet(l, down(STRIP), 1.0);
        let on = |tool: Tool| self.on == Some(On::Tool(tool)) && self.under(self.pen) == On::Tool(tool);
        let ink = if b.can { INK } else { FAINT };
        for x in [104.0, 199.0, 281.0] {
            l.rect(down(Rect::new(x, STRIP.y + 6.0, 1.0, STRIP.h - 12.0)), FAINT.fade(0.5), 0.0);
        }
        for (tool, r) in TOOLS {
            let r = if tool == Tool::Back { r.moved(0.0, (1.0 - k) * 60.0) } else { down(r) };
            if tool == Tool::Back {
                sheet(l, r, 1.0);
            }
            if on(tool) {
                l.rect(r.inset(3.0), FAINT.fade(0.35), 0.0);
            }
            let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
            match tool {
                Tool::Name => {
                    let line = Rect::new(r.x + 8.0, r.y, r.w - 14.0, r.h);
                    t.label(l, Font::Body, line, Align::Left, ink, b.title);
                    l.rect(Rect::new(line.x, r.y + r.h - 9.0, line.w, 1.0), FAINT, 0.0);
                }
                Tool::Slower | Tool::Shorter => sign(l, (x, y), false, ink),
                Tool::Faster | Tool::Longer => sign(l, (x, y), true, ink),
                // the pins come back
                Tool::Clear if b.back => again(l, (x, y), ink),
                Tool::Clear => rubber(l, (x, y), if b.can { 1.0 } else { 0.4 }),
                Tool::Back => {
                    line(l, (x - 9.0, y + 0.5), (x - 3.0, y + 6.5), 3.0, GREEN);
                    line(l, (x - 3.0, y + 6.5), (x + 9.0, y - 6.5), 3.0, GREEN);
                }
            }
        }
        let y = STRIP.y + STRIP.h / 2.0 + (k - 1.0) * 52.0;
        // a quarter note and how many of them in a minute; the way from bar to bar and how many there are
        l.stretch(&ui::DISC, Rect::new(133.0, y + 2.0, 6.0, 5.0), ink, 0.0);
        l.rect(Rect::new(138.0, y - 7.0, 1.0, 12.0), ink, 0.0);
        let mut put = |n: i32, r: Rect| t.label(l, Font::Bold, r, Align::Middle, ink, &alloc::format!("{n}"));
        put(b.tempo, Rect::new(141.0, y - 10.0, 28.0, 20.0));
        put(b.bars, Rect::new(228.0, y - 12.0, 25.0, 18.0));
        l.rect(Rect::new(231.0, y + 9.0, 19.0, 1.0), ink, 0.0);
        for x in [231.0, 240.0, 249.0] {
            l.rect(Rect::new(x, y + 6.0, 1.0, 7.0), ink, 0.0);
        }
    }
    /// All pins of the tune in their places, and which of them are on the board; `at`: the step that is played
    pub fn whole(&self, l: &mut List, t: &MbTune, start: f32, at: f32, there: f32) {
        let (r, steps) = (WHOLE, t.steps.max(1) as f32);
        if steps <= SHOWN as f32 || there <= 0.0 {
            return;
        }
        let x = |step: f32| r.x + r.w * step / steps;
        let shade = CREAM.mix(FAINT, 0.55).fade(there);
        l.rect(Rect::new(r.x, r.y + 1.0, r.w, r.h), SHADOW.fade(there), 0.0);
        l.rect(r, shade, 0.0);
        let window = Rect::new(x(start), r.y, r.w * SHOWN as f32 / steps, r.h);
        l.rect(window, CREAM.fade(there), 0.0);
        let bar = (t.beat as usize * t.bar as usize).max(1);
        for i in (bar..t.steps as usize).step_by(bar) {
            l.rect(Rect::new(libm::floorf(x(i as f32)), r.y, 1.0, r.h), FAINT.fade(0.6 * there), 0.0);
        }
        // eight points high: some teeth share one
        for (i, &pins) in t.pin.iter().take(t.steps as usize).enumerate().filter(|p| *p.1 != 0) {
            let rows = (0..18).filter(|k| pins >> k & 1 != 0).fold(0u8, |a, k| a | 1 << (k * 7 / 17));
            for k in (0..8).filter(|k| rows >> k & 1 != 0) {
                let at = Rect::new(libm::floorf(x(i as f32 + 0.5)), r.y + r.h - 1.5 - k as f32, 1.0, 1.0);
                l.rect(at, INK.fade(there), 0.0);
            }
        }
        l.rect(Rect::new(libm::floorf(x(at)), r.y - 1.0, 1.0, r.h + 2.0), RED.fade(there), 0.0);
    }
    fn row(paper: Rect, i: usize, up: f32) -> Rect {
        Rect::new(paper.x, paper.y + HEAD + i as f32 * ROW - up, paper.w, ROW)
    }
    /// Where the title of a tune begins
    const TITLE: f32 = 23.0;
    /// How wide the name of the composer is: the title goes first, but leaves it this much
    pub fn by(t: &Type, (title, by): &(String, String)) -> f32 {
        let left = PAPER.w - 10.0 - Self::TITLE - 8.0 - t.width(Font::Body, title) as f32;
        (t.width(Font::Small, by) as f32).min(left.max(92.0))
    }
    /// The paper that lies there; `now`: the row of the one in the box
    pub fn draw(&self, l: &mut List, t: &mut Type, w: &'static Words, now: usize) {
        if self.there <= 0.0 {
            return;
        }
        let k = smooth(self.there);
        let low = Self::low(self.there);
        match self.seen {
            Page::List => {
                let at = PAPER.moved(0.0, low);
                sheet(l, at, k);
                l.clip(Some(Rect::new(at.x, at.y + 1.0, at.w, (PAPER.y + PAPER.h - at.y - 2.0).max(0.0))));
                let first = (self.up / ROW) as usize;
                // one kind after the other: each change of the picture is an order of its own
                let rows = || (first..self.rows.len().min(first + 9)).map(|i| (i, Self::row(at, i, self.up)));
                for (i, r) in rows() {
                    let finger = self.on == Some(On::Rows) && !self.pulls && has(r, self.pen);
                    if finger || i == self.at {
                        l.rect(r.inset(1.0), FAINT.fade(if finger { 0.40 } else { 0.22 }), 0.0);
                    }
                    if i > first {
                        l.rect(Rect::new(r.x + 10.0, r.y, r.w - 20.0, 1.0), FAINT.fade(0.35), 0.0);
                    }
                    if i + 1 == self.rows.len() {
                        sign(l, (r.x + 28.0, r.y + ROW / 2.0), true, GREEN);
                    }
                }
                if let Some((_, r)) = rows().find(|r| r.0 == now) {
                    l.stretch(&ui::DISC, Rect::new(r.x + 9.0, r.y + ROW / 2.0 - 3.0, 7.0, 7.0), RED, 0.0);
                }
                for (i, r) in rows() {
                    let last = i + 1 == self.rows.len();
                    let (title, by) = &self.rows[i];
                    let (title, from, ink) = if last {
                        (w.tr("새 곡 만들기", "Make a new tune"), 40.0, GREEN)
                    } else {
                        (title.as_str(), Self::TITLE, INK)
                    };
                    let room = r.w - 10.0 - from - if by.is_empty() { 0.0 } else { Self::by(t, &self.rows[i]) + 8.0 };
                    t.label(l, Font::Body, Rect::new(r.x + from, r.y, room, ROW), Align::Left, ink, title);
                }
                for (i, r) in rows() {
                    let by = &self.rows[i].1;
                    let wide = Self::by(t, &self.rows[i]);
                    let side = Rect::new(r.x + r.w - 10.0 - wide, r.y, wide, ROW);
                    t.label(l, Font::Small, side, Align::Right, FAINT, by);
                }
                l.clip(None);
                // how much more there is
                let all = self.rows.len() as f32 * ROW + 2.0 * HEAD;
                if all > PAPER.h {
                    let high = PAPER.h * PAPER.h / all;
                    let y = at.y + 3.0 + (PAPER.h - 6.0 - high) * self.up / (all - PAPER.h);
                    l.rect(Rect::new(at.x + at.w - 4.0, y, 2.0, high), FAINT.fade(0.7), 0.0);
                }
            }
            Page::Name => {
                let Some(keys) = &self.keys else { return };
                sheet(l, KEYS.moved(0.0, low), k);
                let at = LINE.moved(6.0, low);
                let room = at.w - 20.0;
                // the end of a long name is what is written
                let s = crate::build::typed(t, Font::Body, Rect { w: room, ..at }, &keys.text, false);
                t.label(l, Font::Body, Rect::new(at.x, at.y, room + 8.0, at.h), Align::Left, INK, s.text);
                l.rect(Rect::new(s.caret(1.0, 1.0), at.y + 10.0, 1.0, 18.0), RED, 0.0);
                l.rect(Rect::new(at.x, at.y + 31.0, at.w - 12.0, 1.0), FAINT, 0.0);
                let shift = keys.shift().0;
                let face = keys.face();
                let all =
                    || face.places().map(|(k, r)| (k, Rect::new(r.x + 1.5, r.y + 1.5 + low, r.w - 3.0, r.h - 3.0)));
                for (_, r) in all() {
                    l.rect(Rect::new(r.x + 1.0, r.y + r.h, r.w - 2.0, 1.0), FAINT, 0.0);
                }
                let ink = |k| if k == Key::Go { CREAM } else { INK };
                for (k, r) in all() {
                    let body = match Keyboard::kind(k) {
                        KeyKind::Go => GREEN,
                        KeyKind::Letter | KeyKind::Space => Rgba::hex(0xFFFBF0),
                        _ => Rgba::hex(0xD9CCB2),
                    };
                    let down = self.on == Some(On::Key(k)) && has(r.inset(-1.5), self.pen);
                    let dark = down || k == Key::Shift && shift || face.open(k);
                    let body = if dark { body.mix(FAINT, 0.55) } else { body };
                    l.nine(&ui::CARD, if down { r.moved(0.0, 1.0) } else { r }, body, 0.0);
                    if k == Key::Back {
                        arrow(l, (r.x + r.w / 2.0, r.y + r.h / 2.0), INK);
                    }
                }
                for (k, r) in all().filter(|(k, _)| *k != Key::Back) {
                    let name = if k == Key::Go { w.save } else { keys.name(k, w) };
                    t.label(l, Font::Body, r.inset(2.0), Align::Middle, ink(k), name);
                }
            }
            Page::Full => {
                sheet(l, ASKS.moved(0.0, low), k);
                let s = w.tr(
                    "휴지통이 가득 찼다. 이 곡을 버리면 가장 오래된 것이 영영 사라진다",
                    "The bin is full. If this tune goes in, the oldest thing in it is gone for good",
                );
                let lines: Vec<_> = even(t, Font::Body, s, ASKS.w - 28.0, 4);
                let from = ASKS.y + 40.0 - lines.len() as f32 * 8.0 + low;
                for (i, r) in lines.into_iter().enumerate() {
                    let at = Rect::new(ASKS.x + 12.0, from + 16.0 * i as f32, ASKS.w - 24.0, 16.0);
                    t.label(l, Font::Body, at, Align::Middle, INK, &ft_text::turn::line(s, r));
                }
                let both = [(NO, false, w.tr("두기", "Keep")), (YES, true, w.tr("휴지통으로", "Move to bin"))];
                for (r, yes, s) in both {
                    let r = r.moved(0.0, low);
                    let down = self.on == Some(On::Yes(yes)) && has(r, self.pen);
                    let body = if yes { RED } else { Rgba::hex(0xD9CCB2) };
                    l.nine(&ui::CARD, r, if down { body.mix(INK, 0.3) } else { body }, 0.0);
                    t.label(l, Font::Body, r.inset(4.0), Align::Middle, if yes { CREAM } else { INK }, s);
                }
            }
            Page::None => {}
        }
    }
}
/// What the strip above the board shows
pub struct Bar<'a> {
    pub there: f32,
    pub title: &'a str,
    /// Beats in a minute, and bars
    pub tempo: i32,
    pub bars: i32,
    /// A change can be kept, and the pins that were taken out can come back
    pub can: bool,
    pub back: bool,
}
fn arrow(l: &mut List, (x, y): (f32, f32), c: Rgba) {
    let (w, h) = (ui::ARROW.w as f32, ui::ARROW.h as f32);
    l.sprite(&ui::ARROW, x - w / 2.0, y - h / 2.0, c, 0.0);
}
/// Round and back: what was taken out comes again
fn again(l: &mut List, (x, y): (f32, f32), c: Rgba) {
    let on = |a: f32| {
        let (s, c) = ft_draw::mat::sin_cos(a);
        (x + 6.5 * c, y + 1.0 - 6.5 * s)
    };
    // from the lower left over the top to the head of the arrow on the right would be "once more": this one goes the other way
    for i in 0..8 {
        line(l, on(-0.9 + 0.45 * i as f32), on(-0.86 + 0.45 * (i + 1) as f32), 2.0, c);
    }
    let (a, b) = on(2.7);
    let at = [(a - 5.0, b - 2.0), (a + 4.5, b - 3.5), (a - 1.0, b + 5.5), (a - 1.0, b + 5.5)];
    l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [c; 4], [0.0; 4]);
}
/// A paper; its shadow only where one sees it, at its lower edge
fn sheet(l: &mut List, r: Rect, k: f32) {
    l.nine(&ui::SOFT, Rect::new(r.x - 5.0, r.y + r.h - 16.0, r.w + 10.0, 24.0), SHADOW.fade(k), 0.0);
    l.nine(&ui::CARD, r, CREAM, 0.0);
}
fn sign(l: &mut List, (x, y): (f32, f32), plus: bool, c: Rgba) {
    let (x, y) = (libm::floorf(x), libm::floorf(y));
    l.rect(Rect::new(x - 5.0, y - 1.0, 11.0, 2.0), c, 0.0);
    if plus {
        l.rect(Rect::new(x - 0.5, y - 5.5, 2.0, 11.0), c, 0.0);
    }
}
fn line(l: &mut List, a: (f32, f32), b: (f32, f32), wide: f32, c: Rgba) {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let k = wide / 2.0 / libm::hypotf(x, y).max(0.01);
    let (x, y) = (-y * k, x * k);
    let at = [(a.0 + x, a.1 + y), (b.0 + x, b.1 + y), (a.0 - x, a.1 - y), (b.0 - x, b.1 - y)];
    l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [c; 4], [0.0; 4]);
}
/// A rubber, red on one end and blue on the other
fn rubber(l: &mut List, (x, y): (f32, f32), k: f32) {
    let on = |a: f32| (x + 9.0 * a, y - 5.0 * a);
    line(l, on(-1.0), on(0.35), 9.0, Rgba::hex(0xD8705E).fade(k));
    line(l, on(0.35), on(1.0), 9.0, Rgba::hex(0x5E7F9E).fade(k));
    line(l, (x - 10.0, y + 11.0), (x + 4.0, y + 11.0), 1.0, FAINT.fade(k));
}
