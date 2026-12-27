// SPDX-License-Identifier: GPL-3.0-only
//! For tests: a page with a card, a worker, and hands that touch it
use crate::kit::Keys;
use alloc::{vec, vec::Vec};
use ft_base::{Date, Files};
use ft_draw::{Font, List, Type};
use ft_view::{
    demo::Demo,
    scene::Moment,
    toy::Toy,
    work::{Bench, Go, Work},
    Input, Intent,
};

pub const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };

// Each page gets fresh, writable font data without reopening the same five files for every fixture.
pub const FONTS: [Font; 5] = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
pub fn letters(fonts: &[Font]) -> Type {
    let mut t = Type::new();
    for &font in fonts {
        let bytes: &[u8] = match font {
            Font::Small => include_bytes!("../../../assets/fonts/small.ftf"),
            Font::Body => include_bytes!("../../../assets/fonts/body.ftf"),
            Font::Bold => include_bytes!("../../../assets/fonts/bold.ftf"),
            Font::Title => include_bytes!("../../../assets/fonts/title.ftf"),
            Font::Pen => include_bytes!("../../../assets/fonts/pen.ftf"),
            Font::SmallTwice | Font::BodyTwice => unreachable!(),
        };
        t.add(font, bytes.to_vec()).unwrap();
    }
    t
}

pub struct Hands<T> {
    pub page: T,
    pub demo: Demo,
    works: Vec<Work>,
    letters: Type,
    now: u64,
    /// What was wished besides work and sounds
    pub wishes: Vec<Intent>,
    /// Whether the card may be read and written at the moment, or belongs to the music
    pub may: (bool, bool),
    /// The circle pad, pushed so far
    pub pad: (f32, f32),
    /// How often both screens were drawn
    pub pictures: u32,
}
impl<T: Toy> Hands<T> {
    pub fn new(page: T) -> Hands<T> {
        let letters = letters(&FONTS);
        let (works, wishes, may) = (vec![], vec![], (true, true));
        Hands { page, demo: Demo::new(), works, letters, now: 0, wishes, may, pad: (0.0, 0.0), pictures: 0 }
    }
    pub fn frame(&mut self, card: &dyn Files, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, keys, touch, pad: self.pad, ..Input::default() };
        let m = Moment { model: &self.demo, dt: 0.016, time: self.now as f64 / 1000.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = vec![];
        if self.page.step(&m, &i, &mut out) {
            self.pictures += 1;
            let mut l = List::default();
            l.clear(ft_draw::Rgba::WHITE);
            self.page.top(&m, &mut l, &mut self.letters);
            l.clear(ft_draw::Rgba::WHITE);
            self.page.bottom(&m, &mut l, &mut self.letters);
        }
        for o in out {
            match o {
                Intent::Work(w) => self.works.push(w),
                Intent::Sound(..) => {}
                Intent::Keep(page, what) => self.demo.kept.push((page, what)),
                o => {
                    self.demo.obey(&o);
                    self.wishes.push(o);
                }
            }
        }
        self.demo.pass(16);
        let b = Bench::new(card, self.may, TODAY, self.now as u32, false);
        self.works.retain(|w| !matches!(w.step(&b), Go::Over));
    }
    /// The lid is shut, or HOME was pressed.
    pub fn hand_in(&mut self) {
        let mut out = vec![];
        self.page.hand_in(&mut out);
        self.works.extend(out.into_iter().filter_map(|o| if let Intent::Work(w) = o { Some(w) } else { None }));
    }
    pub fn wait(&mut self, card: &dyn Files, ms: u32) {
        (0..ms / 16).for_each(|_| self.frame(card, None, Keys(0)));
    }
    pub fn tap(&mut self, card: &dyn Files, p: (f32, f32)) {
        (0..4).for_each(|_| self.frame(card, Some(p), Keys(0)));
        self.wait(card, 240);
    }
    pub fn press(&mut self, card: &dyn Files, k: Keys) {
        (0..3).for_each(|_| self.frame(card, None, k));
        self.wait(card, 240);
    }
}
