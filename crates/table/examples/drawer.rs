// SPDX-License-Identifier: GPL-3.0-only
//! The drawer in shots/drawer/:
//!     cargo run --release -p ft-table --example drawer [ko|en|ko-large-left|en-large] [name]
mod common;
use common::{Desk, Look, LOOKS};
use ft_base::{files::Mem, Date};
use ft_draw::{List, Type, Upload};
use ft_table::{art, drawer::Drawer, kit};
use ft_view::{
    scene::Moment,
    toy::{Chest, Given, Toy},
    Input, Intent, Keys,
};
use std::sync::{Arc, Mutex};

type Taken = Arc<Mutex<Option<(u8, Given)>>>;
/// The drawer as if it were a page, so that the desk of the pages can look at it
struct Open(Drawer, Taken);
impl Toy for Open {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        if let Some((_, Given::File(n))) = self.1.lock().unwrap().take_if(|t| t.0 == 255) {
            self.0.put(n.parse().unwrap());
        }
        if self.1.lock().unwrap().is_some() {
            return false;
        }
        let (moved, taken) = self.0.step(m, i, out);
        if taken.is_some() {
            *self.1.lock().unwrap() = taken;
        }
        moved
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.0.top(m, l, t);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.0.bottom(m, l, t);
        self.0.over(m, l, t);
    }
    fn back(&self) -> bool {
        false
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {}
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.0.uploads(out);
    }
}
fn desk(look: &Look, card: Mem) -> (Desk, Taken) {
    let taken = Taken::default();
    let only = std::env::args().nth(2).unwrap_or_default();
    let mut d = Desk::with("drawer", *look, Box::new(Open(Drawer::new(|_| true), taken.clone())), &only, card);
    d.demo.status.date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
    (d, taken)
}

/// The pen draws the drawer along and stays a moment before it leaves.
fn along(d: &mut Desk, by: f32) {
    for _ in 0..(by.abs() / 180.0).ceil() as u32 {
        let by = by / (by.abs() / 180.0).ceil();
        d.stroke(&[(160.0 + by / 2.0, 190.0), (160.0 - by / 2.0, 190.0), (160.0 - by / 2.0, 190.0)], 300);
        d.wait(400);
    }
}
/// Out of the hand, back into the drawer
fn back(d: &mut Desk, taken: &Taken) {
    let mut t = taken.lock().unwrap();
    let number = t.as_ref().map_or(0, |t| t.0);
    *t = Some((255, Given::File(number.to_string())));
    drop(t);
    d.wait(16);
}

fn main() {
    let which = std::env::args().nth(1).unwrap_or_default();
    for look in LOOKS.iter().filter(|l| l.wanted(&which)) {
        let (mut d, taken) = desk(look, common::two_years());
        d.shot("opens");
        d.strip("comes", 8, 80);
        d.wait(1000);
        // it opens where most things lie
        along(&mut d, -1000.0);
        d.wait(600);
        d.shot("paper");
        d.eyes("eyes");
        // pressed, up, back
        d.hold(80.0, 160.0, 90);
        d.shot("pressed");
        d.strip("up", 8, 32);
        assert!(taken.lock().unwrap().is_some());
        back(&mut d, &taken);
        d.strip("down", 8, 40);
        // half a second: lifted, carried, laid down
        d.hold(80.0, 160.0, 620);
        d.shot("lifted");
        for k in 0..20 {
            d.hold(80.0 + 4.5 * k as f32, 160.0 - 3.0 * k as f32, 16);
        }
        d.shot("carried");
        d.strip("lands", 8, 32);
        d.wait(500);
        d.shot("laid");
        d.press(Keys::RIGHT);
        d.wait(400);
        d.shot("chosen");
        along(&mut d, 190.0);
        d.shot("paper-end");
        d.stroke(&[(250.0, 190.0), (30.0, 190.0)], 240);
        d.strip("push", 8, 64);
        along(&mut d, 150.0);
        d.shot("heap");
        // the uppermost one into the tin
        d.hold(170.0, 100.0, 620);
        d.shot("heap-lifted");
        d.wait(400);
        d.press(Keys::LEFT);
        d.wait(300);
        d.shot("heap-chosen");
        along(&mut d, -190.0);
        d.shot("heap-left");
        along(&mut d, 330.0);
        d.shot("toys");
        along(&mut d, 400.0);
        d.shot("toys-end");
        d.stroke(&[(250.0, 190.0), (30.0, 190.0)], 160);
        d.strip("end", 8, 48);

        let (mut d, _) = desk(look, Mem::new());
        d.wait(1000);
        d.shot("new");
        along(&mut d, -300.0);
        d.shot("empty");
    }
}
