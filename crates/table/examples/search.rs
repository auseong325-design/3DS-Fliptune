// SPDX-License-Identifier: GPL-3.0-only
//! The magnifying glass, in shots/search/:
//!     cargo run --release -p ft-table --example search [ko|en|ko-large-left|en-large] [name]
mod common;
use common::Desk;
use ft_view::{
    keys::{self, Key},
    Keys,
};

/// Types with the keys of the Korean board, which are named by the Latin letters on the same keys.
fn types(d: &mut Desk, s: &str) {
    const ROWS: &str = "qwertyuiopasdfghjklzxcvbnm";
    for c in s.chars() {
        let key = match c {
            ' ' => Key::Space,
            '<' => Key::Back,
            '\n' => Key::Go,
            c => Key::Letter(ROWS.find(c).unwrap() as u8),
        };
        let at = keys::Face::LATIN.places().find(|k| k.0 == key).unwrap().1.middle();
        d.hold(at.0, at.1, 50);
        d.wait(80);
    }
}
fn main() {
    common::looks_with("search", common::two_years, |look, open| {
        let mut d = open(ft_table::page(ft_table::page::SEARCH).unwrap());
        d.shot("opens");
        d.wait(3000);
        d.shot("everything");
        d.tap(155.0, 44.0);
        d.wait(300);
        d.shot("kind");
        d.tap(155.0, 44.0);
        types(&mut d, if look.korean { "qkek" } else { "umbrella" });
        d.wait(500);
        d.shot("words");
        d.press(Keys::X);
        d.wait(900);
        d.shot("laid");
        d.press(Keys::B);
        types(&mut d, if look.korean { "<<<<<<<<df" } else { "<<<<<<<<december" });
        d.wait(500);
        d.shot("first-letters");
        types(&mut d, "qqq");
        d.wait(500);
        d.shot("nothing");
    });
}
