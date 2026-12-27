// SPDX-License-Identifier: GPL-3.0-only
//! Photographs, in shots/photos/. First `python art/photos/samples.py` makes a card with pictures, then
//!     cargo run --release -p ft-table --example photos [ko|en|ko-large-left|en-large] [name]
mod common;
use common::{looks_with, root};
use ft_base::Mem;
use ft_table::page;
use ft_view::{
    toy::{Given, Want},
    Keys,
};
use std::path::Path;

fn card() -> Mem {
    fn put(card: &Mem, dir: &Path, name: &str) {
        for e in std::fs::read_dir(dir).expect("first python art/photos/samples.py").flatten() {
            let name = format!("{name}/{}", e.file_name().to_str().unwrap());
            match e.path().is_dir() {
                true => put(card, &e.path(), &name),
                false => card.put(&name, std::fs::read(e.path()).unwrap()),
            }
        }
    }
    let card = common::two_years();
    put(&card, &root().join("shots/photos/card"), "");
    card
}

fn main() {
    let new = || page(page::PHOTOS).unwrap();
    looks_with("photos", card, |look, open| {
        let mut d = open(new());
        d.depth = 0.0;
        d.shot("a-first");
        d.wait(1500);
        d.shot("a-shop");
        d.press(Keys::RIGHT);
        d.press(Keys::RIGHT);
        d.wait(600);
        d.shot("a-other");
        // the first envelope: the camera
        d.hold(58.0, 90.0, 60);
        d.strip("b-spill", 8, 70);
        d.wait(1500);
        d.shot("b-prints");
        d.tap(122.0, 96.0);
        d.strip("b-choose", 6, 48);
        d.wait(800);
        d.shot("b-chosen");
        d.press(Keys::X);
        d.strip("b-turn", 6, 64);
        d.wait(400);
        d.shot("b-back");
        d.press(Keys::X);
        d.wait(500);
        // the next one pushes it away
        d.press(Keys::RIGHT);
        d.strip("b-next", 6, 24);
        d.wait(400);
        d.press(Keys::LEFT);
        d.wait(400);
        d.press(Keys::Y);
        d.wait(300);
        d.shot("b-slip");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::RIGHT);
        d.press(Keys::RIGHT);
        d.wait(1500);
        d.press(Keys::A);
        d.strip("c-grow", 6, 48);
        d.wait(1500);
        d.shot("c-large");
        d.press(Keys::UP);
        d.wait(1500);
        d.shot("c-close");
        d.press(Keys::UP);
        d.stroke(&[(160.0, 100.0), (100.0, 140.0)], 300);
        d.wait(1500);
        d.shot("c-closer");
        d.press(Keys::X);
        d.wait(300);
        d.shot("c-turned");
        d.press(Keys::X);
        d.press(Keys::X);
        d.press(Keys::X);
        d.press(Keys::LEFT);
        d.strip("c-next", 6, 48);
        d.wait(1200);
        d.shot("c-other");
        // pushed aside with the pen
        d.hold(220.0, 100.0, 40);
        for x in [200.0, 170.0, 130.0, 100.0] {
            d.hold(x, 101.0, 34);
        }
        d.shot("c-pushed");
        d.tap(100.0, 101.0);
        d.wait(900);
        // the small print touched once more: closer
        d.press(Keys::UP);
        d.strip("c-near", 6, 48);
        d.press(Keys::B);
        d.wait(900);
        d.press(Keys::Y);
        d.wait(300);
        d.shot("c-slip");
        // by themselves, and stopped
        d.press(Keys::A);
        d.wait(300);
        d.press(Keys::B);
        d.wait(500);
        d.shot("c-slide");
        d.tap(if look.left { 280.0 } else { 40.0 }, 183.0);
        d.wait(300);
        d.press(Keys::Y);
        d.wait(300);
        // cut
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(1500);
        let round: Vec<_> =
            (0..=20).map(|k| k as f32 * 0.31).map(|a| (170.0 + 48.0 * a.cos(), 86.0 + 40.0 * a.sin())).collect();
        d.stroke(&round[..14], 20);
        d.stroke(&round, 24);
        d.strip("d-peel", 6, 60);
        d.wait(600);
        d.shot("d-cut");
        d.tap(198.0, 184.0);
        d.strip("d-put", 6, 80);
        d.wait(800);
        d.shot("d-done");
        d.press(Keys::B);
        d.wait(600);
        d.shot("e-back");
        d.press(Keys::B);
        d.strip("e-away", 6, 60);
        d.wait(800);
        d.shot("e-shop");
        assert!(look.left || d.card.paths().iter().any(|p| p.contains("stamp-")));
    });
    for (name, file) in [
        ("travel", "/Pictures/통영 여행/14.jpg"),
        ("sideways", "/Pictures/통영 여행/27.jpg"),
        ("moves", "/Pictures/그림/공.gif"),
        ("broken", "/Pictures/그림/깨진 파일.jpg"),
        ("gone", "/Pictures/그림/none.jpg"),
        ("pair", "/DCIM/100NIN03/HNI_0007.MPO"),
    ] {
        looks_with(&format!("photos-{name}"), card, |_, open| {
            let mut p = new();
            p.given(Given::File(file.into()));
            let mut d = open(p);
            d.depth = 0.0;
            d.wait(1500);
            d.shot(name);
            if name == "pair" {
                d.depth = 1.0;
                d.wait(1500);
                d.eyes("eyes");
                d.press(Keys::UP);
                d.wait(6000);
                d.eyes("eyes-close");
                d.depth = 0.0;
                d.press(Keys::B);
                d.wait(500);
            }
            d.press(Keys::Y);
            d.wait(300);
            d.shot("slip");
            d.press(Keys::UP);
            d.press(Keys::A);
            d.wait(900);
            d.shot("back");
        });
    }
    looks_with("photos-choose", card, |look, open| {
        // the longest name, and one picture for somebody else
        let mut p = new();
        p.given(Given::Choose);
        let mut c = open(p);
        c.depth = 0.0;
        c.wait(1500);
        (0..3).for_each(|_| c.press(Keys::DOWN));
        c.wait(500);
        c.shot("choose");
        c.press(Keys::A);
        c.wait(1500);
        c.shot("choose-prints");
        c.press(Keys::A);
        assert!(c.page.back() && matches!(c.page.answer(), Given::File(_)), "{}", look.name());
        assert!(c.want.is_none() || matches!(c.want, Some(Want::Page(..))));
    });
    looks_with("photos-none", Mem::new, |_, open| {
        let mut d = open(new());
        d.wait(1200);
        d.shot("empty");
    });
}
