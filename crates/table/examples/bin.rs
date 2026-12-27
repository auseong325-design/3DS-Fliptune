// SPDX-License-Identifier: GPL-3.0-only
//! The tin, in shots/bin/:
//!     cargo run --release -p ft-table --example bin [ko|en|ko-large-left|en-large] [name]
mod common;
use ft_view::Keys;

fn main() {
    common::looks_with("bin", common::two_years, |_, open| {
        let mut d = open(ft_table::page(ft_table::page::BIN).unwrap());
        d.shot("opens");
        d.wait(1200);
        d.shot("still");
        d.press(Keys::RIGHT);
        d.wait(600);
        d.shot("chosen");
        d.hold(110.0, 186.0, 90);
        d.shot("pressed");
        d.wait(32);
        d.strip("back", 8, 48);
        d.wait(600);
        d.shot("taken-back");
        d.press(Keys::Y);
        d.wait(300);
        d.shot("sure");
        d.press(Keys::A);
        d.strip("away", 8, 48);
        d.wait(600);
        d.shot("away");
        for _ in 0..2 {
            d.press(Keys::A);
            d.wait(600);
        }
        d.shot("empty");
    });
}
