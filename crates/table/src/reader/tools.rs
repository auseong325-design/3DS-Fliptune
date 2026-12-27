// SPDX-License-Identifier: GPL-3.0-only
//! What lies on the lower screen while a book is open: its contents with a ruler, and the keys to look for a word
use super::held::Held;
use crate::{
    art::reader as art,
    kit::{self, Board, Did, Editor, Hand, Keys, Pen, Press, Ruling, Stock},
};
use alloc::{format, string::String, vec::Vec};
use ft_books::Place;
use ft_draw::{Align, Font, Rect, Rgba};
use ft_view::{input::Phase, scene::Moment, words::Words, Input, Intent};

const LIST: Rect = Rect::new(8.0, 4.0, 304.0, 164.0);
const ROW: f32 = 22.0;
/// The ruler: a tenth of the book is 28 points long.
const RULER: Rect = Rect::new(8.0, 172.0, 304.0, 26.0);
const ZERO: f32 = 20.0;
const LONG: f32 = 280.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Go {
    Entry(usize),
    At(Place),
    /// Somewhere there: the ruler has no finer lines.
    Near(Place),
}
struct Line {
    name: String,
    share: f32,
    go: Go,
    /// A folded corner
    mark: Option<Place>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Line(usize),
    Ear(usize),
    Ruler,
}
pub struct Contents {
    lines: Vec<Line>,
    press: Press<On>,
    /// The line the cross stands on
    chosen: usize,
    y: f32,
    drag: Option<f32>,
    /// Where the finger holds the mark of the ruler
    pulled: Option<f32>,
    /// The lines begin on the right, and the folded corners lie on the left.
    right: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Nothing,
    Draw,
    Go(Go),
    /// This corner is smoothed.
    Unfold(Place),
}
fn row(y: f32, i: usize) -> Rect {
    Rect::new(LIST.x, LIST.y + 6.0 + i as f32 * ROW - libm::roundf(y), LIST.w, ROW)
}
impl Contents {
    pub fn new(h: &Held, w: &Words) -> Contents {
        let mut c = Contents {
            lines: Vec::new(),
            press: Press::default(),
            chosen: 0,
            y: 0.0,
            drag: None,
            pulled: None,
            right: w.tongue.from_right(),
        };
        c.fill(h, w);
        c.chosen = c.now(h).unwrap_or(0);
        c.y = (c.chosen as f32 * ROW - 60.0).clamp(0.0, c.most());
        c
    }
    pub fn fill(&mut self, h: &Held, w: &Words) {
        self.lines.clear();
        let Some(info) = &h.info else { return };
        for (i, e) in info.toc.iter().enumerate() {
            // where an entry lies in its chapter is known when one has been there; until then not before the others
            let share = self.lines.last().map_or(0.0, |l| l.share).max(h.share(e.place));
            self.lines.push(Line { name: e.name.clone(), share, go: Go::Entry(i), mark: None });
        }
        if info.toc.is_empty() {
            let n = info.lengths.len() as u32;
            for i in 0..10 {
                // pages have numbers, texts have only parts
                let at = if h.is_comic() || n >= 40 {
                    Place { chapter: n * i / 10, offset: 0 }
                } else {
                    h.at_share(i as f32 / 10.0)
                };
                let name = match (h.is_comic(), i) {
                    (_, 0) => w.tr("처음", "Start").into(),                        // tr: of a book
                    (true, _) => w.trf("{0}쪽", "Page {0}", &[&(at.chapter + 1)]), // tr: {0}: number of the page
                    _ => format!("{}/10", i),
                };
                if self.lines.last().is_none_or(|l| l.go != Go::At(at)) {
                    self.lines.push(Line { name, share: i as f32 / 10.0, go: Go::At(at), mark: None });
                }
            }
        }
        for &m in &h.state.marks {
            let share = h.share(m);
            let at = self.lines.partition_point(|l| l.share <= share);
            let name = w.tr("갈피", "Folded corner");
            self.lines.insert(at, Line { name: name.into(), share, go: Go::At(m), mark: Some(m) });
        }
        self.chosen = self.chosen.min(self.lines.len().saturating_sub(1));
    }
    /// The present entry of the contents, not a corner
    fn now(&self, h: &Held) -> Option<usize> {
        if h.info.as_ref().is_some_and(|i| !i.toc.is_empty()) {
            let e = h.entry()?;
            return self.lines.iter().position(|l| l.go == Go::Entry(e));
        }
        let share = h.share(h.anchor) + 0.0001;
        self.lines.iter().rposition(|l| l.mark.is_none() && l.share <= share)
    }
    /// Shows a folded corner, where it can be smoothed.
    pub fn show_corner(&mut self) {
        let Some(i) = self.lines.iter().position(|l| l.mark.is_some()) else { return };
        self.chosen = i;
        self.y = (i as f32 * ROW - 60.0).clamp(0.0, self.most());
    }
    fn most(&self) -> f32 {
        (self.lines.len() as f32 * ROW + 12.0 - LIST.h).max(0.0)
    }
    fn row(&self, i: usize) -> Rect {
        row(self.y, i)
    }
    pub fn step(&mut self, dt: f32, hand: &Hand, h: &Held) -> Wish {
        let f = &hand.finger;
        let k = &hand.keys;
        let n = self.lines.len();
        let way = k.again.has(Keys::DOWN) as isize - k.again.has(Keys::UP) as isize;
        if way != 0 && n > 0 {
            self.chosen = self.chosen.saturating_add_signed(way).min(n - 1);
            let y = self.chosen as f32 * ROW;
            self.y = self.y.clamp(y + ROW + 34.0 - LIST.h, y - 22.0).clamp(0.0, self.most());
            return Wish::Draw;
        }
        let step = k.again.has(Keys::RIGHT) as i32 - k.again.has(Keys::LEFT) as i32;
        if step != 0 {
            // a line of the ruler that one stands on, or nearly, does not count
            let now = h.share(h.anchor) * 20.0 + step as f32 * 0.1;
            let to = if step > 0 { libm::floorf(now) } else { libm::ceilf(now) } + step as f32;
            return Wish::Go(Go::Near(h.at_share(to.clamp(0.0, 20.0) / 20.0)));
        }
        if let Some(l) = self.lines.get(self.chosen) {
            if k.down.has(Keys::A) {
                return Wish::Go(l.go);
            }
            if let (true, Some(m)) = (k.down.has(Keys::X), l.mark) {
                return Wish::Unfold(m);
            }
        }
        let share = |x: f32| ((x - ZERO) / LONG).clamp(0.0, 1.0);
        let (y, lines) = (self.y, &self.lines);
        let far = |x: f32| if self.right { 2.0 * LIST.x + LIST.w - x } else { x };
        let hit = |at: (f32, f32)| {
            if RULER.has(at.0, at.1) {
                return Some(On::Ruler);
            }
            if !LIST.has(at.0, at.1) {
                return None;
            }
            let i = (0..n).find(|&i| row(y, i).has(at.0, at.1))?;
            Some(if lines[i].mark.is_some() && far(at.0) > 276.0 { On::Ear(i) } else { On::Line(i) })
        };
        let did = self.press.step(f, hit);
        if f.phase == Phase::Down && LIST.has(f.at.0, f.at.1) {
            self.drag = Some(self.y);
        }
        if let (Phase::Held, Some(y), true) = (f.phase, self.drag, f.far > 7.0) {
            self.press.forget();
            self.y = (y + f.from.1 - f.at.1).clamp(0.0, self.most());
            self.press.moves(dt);
            return Wish::Draw;
        }
        if RULER.has(f.from.0, f.from.1) && f.is_down() {
            self.pulled = Some(share(f.at.0));
            return Wish::Draw;
        }
        if f.phase == Phase::Up {
            self.drag = None;
            if let Some(s) = self.pulled.take() {
                return Wish::Go(Go::Near(h.at_share(s)));
            }
        }
        let moves = self.press.moves(dt);
        match did {
            Did::Down(On::Line(i)) => {
                self.chosen = i;
                Wish::Draw
            }
            Did::Tap(On::Line(i)) => Wish::Go(self.lines[i].go),
            Did::Tap(On::Ear(i)) => self.lines[i].mark.map_or(Wish::Nothing, Wish::Unfold),
            Did::Nothing if !moves => Wish::Nothing,
            _ => Wish::Draw,
        }
    }
    pub fn draw(&mut self, p: &mut Pen, h: &Held, stock: Stock) {
        let faint = if stock == Stock::Black { Rgba::hex(0x908C80) } else { kit::FAINT };
        let ink = stock.ink();
        kit::paper(p, LIST, stock, Ruling::Plain, 0.0);
        p.l.clip(Some(LIST.inset(1.0)));
        let now = self.now(h);
        p.turn(2.0 * LIST.x + LIST.w);
        for (i, l) in self.lines.iter().enumerate() {
            let at = self.row(i);
            if at.y > LIST.y + LIST.h || at.y + ROW < LIST.y {
                continue;
            }
            let much = format!("{}%", (l.share * 100.0) as u32);
            let w = p.t.width(Font::Body, &much) as f32;
            let right = 296.0;
            let (x, room) = (LIST.x + 14.0, right - LIST.x - 60.0);
            let c = if l.mark.is_some() { faint } else { ink };
            let name = kit::fitting(p.t, Font::Body, &l.name, room);
            p.t.draw(p.l, Font::Body, x, at.y + 3.0, c, &name);
            if l.mark.is_some() {
                p.l.sign(&art::EAR, LIST.x + LIST.w - 27.0, at.y - 3.0, Rgba::hex(0xEFE4C6), 0.0);
                p.t.draw(p.l, Font::Body, right - w - 24.0, at.y + 3.0, faint, &much);
            } else {
                p.t.draw(p.l, Font::Body, right - w, at.y + 3.0, faint, &much);
            }
            if now == Some(i) {
                let around = Rect::new(right - w - 5.0, at.y + 2.0, w + 10.0, ROW - 5.0);
                kit::circle(p, around, i as u32, 1.0);
            }
            if self.chosen == i {
                let w = p.t.width(Font::Body, &name) as f32;
                kit::stroke(
                    p,
                    (x - 1.0, at.y + ROW - 3.0),
                    (x + w + 2.0, at.y + ROW - 3.0),
                    i as u32,
                    1.0,
                    kit::PENCIL,
                );
            }
        }
        p.turn_back();
        p.l.clip(None);
        self.ruler(p, h);
    }
    fn ruler(&self, p: &mut Pen, h: &Held) {
        kit::paper(p, RULER, Stock::Kraft, Ruling::Plain, 0.0);
        for i in 0..=50 {
            let x = libm::roundf(ZERO + LONG * i as f32 / 50.0);
            let high = if i % 5 == 0 { 8.0 } else { 4.0 };
            p.l.rect(Rect::new(x, RULER.y + 1.0, 1.0, high), kit::INK.fade(0.75), 0.0);
        }
        let share = self.pulled.unwrap_or(h.share(h.anchor));
        let x = libm::roundf(ZERO + LONG * share);
        p.l.rect(Rect::new(x - 1.0, RULER.y - 3.0, 2.0, RULER.h - 1.0), kit::RED, 0.0);
        let s = format!("{}%", (share * 100.0) as u32);
        let at = if x > 160.0 {
            Rect::new(x - 48.0, RULER.y + 9.0, 42.0, 16.0)
        } else {
            Rect::new(x + 6.0, RULER.y + 9.0, 42.0, 16.0)
        };
        p.t.label(p.l, Font::Body, at, if x > 160.0 { Align::Right } else { Align::Left }, kit::INK, &s);
    }
}

/// Looks for a word: the keys, the word, back and on.
pub struct Find {
    board: Board,
    pub editor: Editor,
    press: Press<bool>,
    blink: u32,
}
const WORD: Rect = Rect::new(4.0, 6.0, 208.0, 40.0);
const BUTTONS: [Rect; 2] = [Rect::new(216.0, 12.0, 48.0, 28.0), Rect::new(268.0, 12.0, 48.0, 28.0)];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seek {
    Nothing,
    Draw,
    On,
    Back,
}
impl Find {
    pub fn new(tongue: usize) -> Find {
        Find { board: Board::new(tongue), editor: Editor::new(120), press: Press::default(), blink: 0 }
    }
    pub fn step(&mut self, m: &Moment, i: &Input, hand: &Hand, noise: &mut kit::Noise, out: &mut Vec<Intent>) -> Seek {
        let mut draw = self.board.step(m, i, hand, noise, out, &mut self.editor);
        let k = hand.keys.down;
        let mut seek = None;
        if self.editor.text().contains('\n') {
            let line = self.editor.text().replace('\n', "");
            self.editor.set(&line);
            seek = Some(false);
        }
        let did =
            self.press.step(&hand.finger, |(x, y)| (0..2).find(|&i| BUTTONS[i].inset(-4.0).has(x, y)).map(|i| i == 0));
        match did {
            Did::Down(_) => noise.make(m, i, out, kit::Sound::Rubber),
            Did::Tap(back) => seek = Some(back),
            _ => {}
        }
        if k.has(Keys::A) || k.has(Keys::RIGHT) || k.has(Keys::DOWN) {
            seek = Some(false);
        } else if k.has(Keys::LEFT) || k.has(Keys::UP) {
            seek = Some(true);
        }
        draw |= self.press.moves(m.dt) || did != Did::Nothing;
        let blink = (i.now / 500) as u32;
        draw |= core::mem::replace(&mut self.blink, blink) != blink;
        match seek {
            Some(back) if !self.editor.text().trim().is_empty() => {
                self.press.push(back);
                if back {
                    Seek::Back
                } else {
                    Seek::On
                }
            }
            _ if draw => Seek::Draw,
            _ => Seek::Nothing,
        }
    }
    pub fn draw(&mut self, p: &mut Pen, seeking: bool) {
        kit::paper(p, WORD, Stock::White, Ruling::Lines(29.0), 29.0);
        let f = Font::Title;
        let at = Rect { x: WORD.x + 9.0, w: WORD.w - 24.0, ..WORD };
        p.turn(2.0 * WORD.x + WORD.w);
        let typed = ft_view::build::typed(p.t, f, at, self.editor.text(), false);
        p.t.draw(p.l, f, at.x, WORD.y + 8.0, kit::INK, typed.text);
        if seeking {
            let s = p.tr("찾는 중", "Searching");
            let at = Rect::new(WORD.x + 100.0, WORD.y + 9.0, WORD.w - 108.0, 18.0);
            p.t.label(p.l, Font::Body, at, Align::Right, kit::FAINT, s);
        } else if self.blink % 2 == 0 {
            p.l.rect(Rect::new(typed.caret(2.0, 1.0), WORD.y + 9.0, 1.0, 18.0), kit::INK, 0.0);
        }
        p.turn_back();
        let mut names = [p.tr("이전", "Prev"), p.tr("다음", "Next")];
        // the sleeves are too narrow for the words of many languages
        if names.iter().any(|n| p.t.width(Font::Body, n) as f32 > BUTTONS[0].w - 18.0) {
            names = ["←", "→"];
        }
        for i in 0..2 {
            kit::button(p, BUTTONS[i], names[i], self.press.feel(i == 0));
        }
        self.board.draw(p);
    }
}
