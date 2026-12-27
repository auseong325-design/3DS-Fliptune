// SPDX-License-Identifier: GPL-3.0-only
//! The box with everything that was made, in shots/heap/:
//!     cargo run --release -p ft-table --example heap [ko|en|ko-large-left|en-large] [name]
mod common;
use ft_view::Keys;

fn main() {
    common::looks_with("heap", common::two_years, |_, open| {
        let mut d = open(ft_table::page(ft_table::page::HEAP).unwrap());
        d.shot("opens");
        d.strip("comes", 8, 80);
        d.wait(1500);
        d.shot("still");
        d.eyes("eyes");
        d.tap(210.0, 60.0);
        d.wait(400);
        d.shot("chosen");
        d.press(Keys::Y);
        d.wait(300);
        d.shot("slip");
        d.press(Keys::B);
        d.wait(200);
        d.stroke(&[(160.0, 180.0), (160.0, 40.0)], 120);
        d.strip("roll", 8, 60);
        d.wait(800);
        d.shot("rolled");
        for _ in 0..7 {
            d.press(Keys::DOWN);
        }
        d.wait(500);
        d.shot("further");
        d.press(Keys::X);
        d.wait(200);
        d.shot("years");
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(600);
        d.shot("gone-to");
    });
    common::looks_with("heap-odd", common::odd_things, |_, open| {
        let mut d = open(ft_table::page(ft_table::page::HEAP).unwrap());
        d.wait(1500);
        for name in ["upright", "voice-song", "voice", "file", "broken", "sticky", "long-text", "color"] {
            d.shot(name);
            if name == "long-text" {
                d.frame(None, Keys::RIGHT);
                d.strip("next", 8, 32);
            } else {
                d.press(Keys::RIGHT);
            }
            d.wait(1000);
        }
    });
}
