// SPDX-License-Identifier: GPL-3.0-only
//! The stationery in all its states, in shots/table/:
//!     cargo run --release -p ft-table --example kit [ko|en|ko-large-left|en-large] [name]
mod common;
use common::samples::Samples;
use ft_view::Keys;

fn main() {
    common::looks("table", |look, open| {
        let mut d = open(Box::new(Samples::new(look.korean)));
        d.shot("buttons");
        d.hold(180.0, 186.0, 80);
        d.shot("pressed");
        d.wait(16);
        d.strip("circle", 4, 48);
        d.hold(260.0, 186.0, 50);
        d.wait(16);
        d.strip("sheet", 4, 48);
        d.press(Keys::DOWN);
        d.press(Keys::DOWN);
        d.press(Keys::DOWN);
        d.shot("cross");
        // the third line of the sheet
        d.hold(240.0, 108.0, 50);
        d.wait(16);
        d.strip("pick", 6, 64);
        d.wait(300);
        d.hold(30.0, 186.0, 50);
        d.wait(16);
        d.strip("full", 4, 48);
        d.hold(80.0, 120.0, 100);
        d.shot("full-down");
        // off it, over the empty paper at its head
        d.stroke(&[(80.0, 120.0), (80.0, 24.0)], 100);
        d.shot("full");
        d.press(Keys::B);
        d.wait(300);
        d.press(Keys::R);
        d.shot("letters");
        for (x, y) in [(100.0, 112.0), (226.0, 112.0), (40.0, 112.0)] {
            d.tap(x, y);
        }
        d.shot("typed");
        for k in [Keys::LEFT, Keys::UP, Keys::UP] {
            d.press(k);
        }
        d.hold(160.0, 112.0, 60);
        d.shot("letter-down");
        d.wait(100);
        d.press(Keys::X);
        d.tap(40.0, 145.0);
        d.shot("shift");
        d.tap(40.0, 145.0);
        d.tap(80.0, 180.0);
        d.shot("signs");
        d.tap(80.0, 180.0);
        d.press(Keys::R);
        (0..8).for_each(|_| d.press(Keys::RIGHT | Keys::Y));
        d.press(Keys::DOWN | Keys::Y);
        d.shot("phone");
        d.tap(280.0, 100.0);
        d.shot("phone-figures");
        d.tap(280.0, 140.0);
        d.tap(280.0, 140.0);
        d.shot("phone-other");
        d.press(Keys::R);
        d.tap(200.0, 130.0);
        d.shot("paper");
        d.hold(24.0, 69.0, 50);
        d.wait(16);
        d.strip("tick", 4, 48);
        d.press(Keys::R);
        d.shot("things");
        d.hold(16.0, 220.0, 60);
        d.shot("back");
        d.stroke(&[(16.0, 220.0), (160.0, 100.0)], 100);
        d.press(Keys::R);
        d.tap(145.0, 135.0);
        d.shot("squares");
        d.stroke(&[(60.0, 95.0), (150.0, 135.0)], 200);
        d.shot("squares-marked");
        d.hold(40.0, 224.0, 60);
        d.shot("bar-back");
    });
}
