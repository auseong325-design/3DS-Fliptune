// SPDX-License-Identifier: GPL-3.0-only
//! A choice of things: a note in a clip that comes out of what was touched. Everything a page can do beside its main work is
//! gathered on one of these (Y).
use super::{
    circle, ease, fitting, shadow, sheet_of, stroke, toward, Did, Hand, Keys, Pen, Press, Ruling, Stock, INK, PENCIL,
    ROUND,
};
use crate::art::table as art;
use alloc::{string::String, vec::Vec};
use ft_draw::{Align, Font, Rect, Rgba, Type};

/// Lines are as high as a finger likes them, and lower when there are many
const LINE: f32 = 26.0;
const HEAD: f32 = 17.0;
const FOOT: f32 = 3.0;
/// The clip stands out over the paper by so much
const CLIP: f32 = 14.0;
/// The sheet stays over the bar.
const LOW: f32 = 206.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub name: String,
    /// At the right end: the present value, a number
    pub value: String,
    /// The present one gets a pencil circle.
    pub on: bool,
    pub off: bool,
}
impl Choice {
    pub fn new(name: &str) -> Choice {
        Choice { name: name.into(), ..Choice::default() }
    }
    pub fn on(self, on: bool) -> Choice {
        Choice { on, ..self }
    }
    pub fn off(self, off: bool) -> Choice {
        Choice { off, ..self }
    }
    pub fn value(self, value: &str) -> Choice {
        Choice { value: value.into(), ..self }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Nothing,
    /// This one was chosen. The sheet goes back by itself unless `stay` is called.
    One(usize),
    /// It has gone back: drop it.
    Gone,
}
pub struct Sheet {
    pub choices: Vec<Choice>,
    /// Where it lies, known since it was drawn for the first time
    at: Option<Rect>,
    from: Rect,
    t: f32,
    closing: bool,
    chosen: usize,
    buttons: bool,
    /// The one that was picked and how much of its circle is drawn
    picked: Option<(usize, f32)>,
    press: Press<Option<usize>>,
    moved: bool,
}
impl Sheet {
    /// `from`: what was touched; it comes out of that. At most ten choices: a hand that has to look for one has too many.
    pub fn new(from: Rect, choices: Vec<Choice>) -> Sheet {
        let first = |f: fn(&Choice) -> bool| choices.iter().position(f);
        let chosen = first(|c| c.on).or(first(|c| !c.off)).unwrap_or(0);
        Sheet {
            choices,
            at: None,
            from,
            t: 0.0,
            closing: false,
            chosen,
            buttons: false,
            picked: None,
            press: Press::default(),
            moved: true,
        }
    }
    /// The buttons begin at this line, or at the next one that can be had, not at the first one that is ticked: for a sheet
    /// whose ticks are switches, or whose first line is not the one wanted most.
    pub fn begin(mut self, line: usize) -> Sheet {
        self.chosen = (line..self.choices.len()).find(|&i| !self.choices[i].off).unwrap_or(self.chosen);
        self
    }
    /// The one before it was used with the buttons: they need not ask for the line under a choice again.
    pub fn by_buttons(mut self) -> Sheet {
        self.buttons = true;
        self
    }
    pub fn is_by_buttons(&self) -> bool {
        self.buttons
    }
    /// As large as its longest line needs, beside what was touched. Letters can be measured only while drawing.
    fn place(&self, t: &Type) -> Rect {
        let wide = |c: &Choice| t.width(Font::Body, &c.name) + t.width(Font::Body, &c.value);
        let wide = self.choices.iter().map(wide).max().unwrap_or(0) as f32;
        // a value that is stepped through does not make the paper larger and smaller
        let w = match self.at {
            Some(at) if wide + 38.0 <= at.w => at.w,
            _ => (wide + 56.0).clamp(120.0, 300.0),
        };
        let h = HEAD + self.choices.len() as f32 * self.high() + FOOT;
        let (mx, my) = self.from.middle();
        let x = libm::floorf(mx - w / 2.0).clamp(6.0, 314.0 - w);
        let y = if my > 120.0 { self.from.y - h - 2.0 } else { self.from.y + self.from.h + 2.0 };
        Rect::new(x, y.clamp(CLIP + 1.0, (LOW - h).max(CLIP + 1.0)), w, h)
    }
    fn high(&self) -> f32 {
        libm::floorf(((LOW - CLIP - HEAD - FOOT) / self.choices.len().max(1) as f32).min(LINE))
    }
    fn line(at: Rect, high: f32, i: usize) -> Rect {
        Rect::new(at.x + 6.0, at.y + HEAD + i as f32 * high, at.w - 12.0, high)
    }
    /// The part of it that can be seen, and how far it still has to go. It lies above what was touched: the clip draws it out
    /// from there. Below: it comes down from under the clip.
    fn out(&self, at: Rect) -> (Rect, f32) {
        let h = libm::roundf(at.h * ease(self.t));
        if self.from.middle().1 > at.middle().1 {
            (Rect { y: at.y + at.h - h, h, ..at }, at.h - h)
        } else {
            (Rect { h, ..at }, 0.0)
        }
    }
    pub fn close(&mut self) {
        self.closing = true;
    }
    /// It stays open after a choice (a value that is stepped through).
    pub fn stay(&mut self) {
        (self.closing, self.picked, self.moved) = (false, None, true);
    }
    /// It takes the pen and A, B, X, Y and the cross. `moves` afterwards tells whether to draw.
    pub fn step(&mut self, dt: f32, hand: &Hand) -> Picked {
        if let Some((_, t)) = &mut self.picked {
            // the pencil goes round it, then the note goes back
            if toward(t, 1.0, dt, ROUND) {
                self.moved = true;
                return Picked::Nothing;
            }
        }
        self.moved = toward(&mut self.t, !self.closing as u8 as f32, dt, 0.15);
        if self.closing {
            return if self.t == 0.0 { Picked::Gone } else { Picked::Nothing };
        }
        let n = self.choices.len();
        let k = &hand.keys;
        let way = k.again.has(Keys::DOWN) as usize + k.again.has(Keys::UP) as usize * (n.max(1) - 1);
        // the line under a choice comes up when a button has opened the sheet, or with the first use of the cross or A: nobody
        // picks what cannot be seen
        let shown = self.buttons;
        if !shown && (way > 0 || k.held.has(Keys::A | Keys::X | Keys::Y)) {
            (self.buttons, self.moved) = (true, true);
        }
        if shown && way > 0 {
            let others = (1..n).map(|i| (self.chosen + i * way) % n);
            if let Some(next) = others.into_iter().find(|&i| !self.choices[i].off) {
                (self.chosen, self.moved) = (next, true);
            }
        }
        if k.down.has(Keys::B | Keys::Y | Keys::X) {
            self.close();
        }
        if shown && k.down.has(Keys::A) {
            return self.pick(self.chosen);
        }
        let Some(at) = self.at else { return Picked::Nothing };
        let high = self.high();
        let did = self.press.step(&hand.finger, |(x, y)| match (0..n).find(|&i| Sheet::line(at, high, i).has(x, y)) {
            Some(i) => Some(Some(i)),
            // the paper itself does nothing, beside it lies the way out
            None if at.has(x, y) => None,
            None => Some(None),
        });
        self.moved |= self.press.moves(dt) || did != Did::Nothing;
        match did {
            // the pencil stands under it while the pen is down
            Did::Down(Some(i)) if !self.choices[i].off => {
                self.chosen = i;
                Picked::Nothing
            }
            Did::Tap(Some(i)) => self.pick(i),
            Did::Tap(None) => {
                self.close();
                Picked::Nothing
            }
            _ => Picked::Nothing,
        }
    }
    fn pick(&mut self, i: usize) -> Picked {
        if self.choices.get(i).is_none_or(|c| c.off) {
            return Picked::Nothing;
        }
        (self.chosen, self.closing, self.moved) = (i, true, true);
        self.picked = Some((i, if self.choices[i].on { 1.0 } else { 0.0 }));
        Picked::One(i)
    }
    pub fn moves(&self) -> bool {
        self.moved
    }
    pub fn draw(&mut self, p: &mut Pen) {
        let at = self.place(p.t);
        self.at = Some(at);
        let (open, down) = self.out(at);
        let (at, high) = (at.moved(0.0, down), self.high());
        shadow(p, open, 1.0);
        p.l.clip(Some(open));
        sheet_of(p, at, Stock::Cream, Ruling::Lines(high), HEAD);
        p.turned(2.0 * at.x + at.w, |p| self.lines(p, at, high));
        p.l.clip(None);
        let (cw, _) = art::CLIP.size();
        let (x, y) = (libm::roundf(open.x + (open.w - cw) / 2.0), libm::roundf(open.y - CLIP));
        p.l.sprite(&art::CLIP, x, y, Rgba::WHITE, 0.0);
    }
    fn lines(&self, p: &mut Pen, at: Rect, high: f32) {
        for (i, c) in self.choices.iter().enumerate() {
            let r = Sheet::line(at, high, i);
            let ink = if c.off { INK.fade(0.35) } else { INK };
            let text = Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h);
            let gap = if c.value.is_empty() { 0.0 } else { 10.0 };
            let wide = (p.t.width(Font::Body, &c.name) + p.t.width(Font::Body, &c.value)) as f32 + gap;
            let f = if wide <= text.w { Font::Body } else { Font::Small };
            let name = fitting(p.t, f, &c.name, text.w - p.t.width(f, &c.value) as f32 - gap);
            p.t.label(p.l, f, text, Align::Left, ink, &name);
            p.t.label(p.l, f, text, Align::Right, ink.fade(0.7), &c.value);
            let w = p.t.width(f, &name) as f32;
            let round = self.picked.map_or(c.on as u8 as f32, |p| if p.0 == i { p.1 } else { 0.0 });
            // where the lines are close it reaches into the next one, but never through the letters
            let h = (r.h - 6.0).max(15.0);
            let around = Rect::new(r.x + 2.0, r.y + (r.h - h) / 2.0, w + 12.0, h);
            circle(p, around, i as u32, round);
            let pressed = self.press.feel(Some(i)).t;
            let mark = if self.buttons && i == self.chosen { 1.0 } else { pressed };
            if self.picked.is_none() && mark > 0.0 && !c.off {
                // where the cross or the pen stands: a line under it
                let y = r.y + r.h / 2.0 + 8.0;
                stroke(p, (text.x - 1.0, y), (text.x + w + 2.0, y), i as u32, mark, PENCIL);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    fn letters() -> Type {
        let mut t = Type::new();
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/body.ftf");
        t.add(Font::Body, std::fs::read(file).unwrap()).unwrap();
        t
    }
    #[test]
    fn a_value_that_is_stepped_through_does_not_move_the_paper() {
        let t = letters();
        let mut s = Sheet::new(
            Rect::new(236.0, 168.0, 64.0, 28.0),
            [Choice::new("Brightness of the lamp").value("100")].to_vec(),
        );
        s.at = Some(s.place(&t));
        for value in ["95", "5", "off", "100"] {
            s.choices[0].value = value.into();
            assert_eq!(s.at, Some(s.place(&t)), "{value}");
        }
        s.choices[0].value = "as bright as the sun".into();
        assert!(s.place(&t).w > s.at.unwrap().w, "what is longer than ever needs more room");
    }
    /// The letters lie still on the paper while it comes and goes, and the paper never leaves the thing it comes out of.
    #[test]
    fn it_moves_in_one_piece() {
        let t = letters();
        for (from, above) in [(Rect::new(236.0, 168.0, 64.0, 28.0), true), (Rect::new(20.0, 8.0, 64.0, 28.0), false)] {
            let mut s = Sheet::new(from, [Choice::new("Undo"), Choice::new("Find")].to_vec());
            let at = s.place(&t);
            for i in 0..=20 {
                s.t = i as f32 / 20.0;
                let (open, down) = s.out(at);
                assert_eq!(open.y, at.y + down, "the letters slide on the paper");
                assert!(open.h <= at.h && (open.y.fract(), open.h.fract()) == (0.0, 0.0));
                assert!(if above { open.y + open.h == at.y + at.h } else { down == 0.0 });
            }
            assert_eq!(s.out(at), (at, 0.0));
        }
    }
}
