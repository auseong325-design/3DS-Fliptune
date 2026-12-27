// SPDX-License-Identifier: GPL-3.0-only
//! Stands for a page that is not made yet: its name on a sheet of paper.
use crate::{art, kit};
use alloc::vec::Vec;
use ft_draw::{List, Rect, Type};
use ft_view::{scene::Moment, toy::Toy, words::Pair, Input, Intent, Keys};

pub struct Stub {
    name: Pair,
    hand: kit::Hand,
    bar: kit::Bar,
    fresh: bool,
}
impl Stub {
    pub fn new(name: Pair) -> Stub {
        Stub { name, hand: Default::default(), bar: Default::default(), fresh: true }
    }
}
impl Toy for Stub {
    fn group(&self) -> u16 {
        art::TABLE
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        self.bar.back |= self.hand.keys.down.has(Keys::B);
        self.bar.step(m, &self.hand, out) || core::mem::take(&mut self.fresh)
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        kit::mat(&mut kit::Pen::new(m, l, t), kit::Side::Top);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        kit::paper(p, Rect::new(60.0, 24.0, 200.0, 150.0), kit::Stock::Cream, kit::Ruling::Lines(18.0), 40.0);
        let name = p.say(self.name);
        kit::label(p, (160.0, 44.0), 180.0, name, -0.02);
        self.bar.draw(p);
    }
    fn back(&self) -> bool {
        self.bar.back
    }
    fn leave(&mut self, _out: &mut Vec<Intent>) {}
}
