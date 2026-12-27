// SPDX-License-Identifier: GPL-3.0-only
//! The sticky notes, in shots/sticky/:
//!     cargo run --release -p ft-table --example sticky [ko|en|ko-large-left|en-large] [name]
mod common;
use common::Desk;
use ft_base::Files;
use ft_view::{
    keys::{self, Key},
    toy::{Given, Toy},
    Keys,
};

/// Types with the keys of the Korean board, which are named by the Latin letters on the same keys.
fn types(d: &mut Desk, s: &str) {
    const ROWS: &str = "qwertyuiopasdfghjklzxcvbnm";
    for c in s.chars() {
        let key = match c {
            ' ' => Key::Space,
            '\n' => Key::Go,
            c => Key::Letter(ROWS.find(c).unwrap() as u8),
        };
        let at = keys::Face::LATIN.places().find(|k| k.0 == key).unwrap().1.middle();
        d.hold(at.0, at.1, 50);
        d.wait(80);
    }
}
/// An umbrella, as somebody draws it in five seconds
fn umbrella(d: &mut Desk, x: f32) {
    let arc = |r: f32, n: usize| -> Vec<(f32, f32)> {
        (0..=n)
            .map(|i| i as f32 / n as f32 * std::f32::consts::PI)
            .map(|a| (x - r * a.cos(), 84.0 - r * a.sin()))
            .collect()
    };
    d.stroke(&arc(44.0, 14), 30);
    for k in 0..4 {
        let at: Vec<_> = arc(11.0, 6).iter().map(|p| (p.0 - 33.0 + 22.0 * k as f32, p.1)).collect();
        d.stroke(&at, 20);
    }
    d.stroke(&[(x, 40.0), (x, 80.0), (x, 126.0), (x + 6.0, 133.0), (x + 13.0, 129.0), (x + 14.0, 122.0)], 60);
}
/// As many notes on the lid as there is room for, the last one with more words than it holds
fn full_lid() -> ft_base::Mem {
    let card = common::odd_things();
    let dir = "/3ds/Fliptune/Drawer/2026-11";
    let mut ini = String::from_utf8(card.read(&format!("{dir}/month.ini"), 1 << 20).unwrap_or_default()).unwrap();
    let words =
        ["우유", "take the umbrella", "세탁소 다섯 시", "비 오는 날\n창밖 보기", "잘 자", "call mum", "연필 깎기"];
    for i in 0..8 {
        let long = "세상에서제일긴낱말은띄어쓰기를하지않고 이어서 쓴다 supercalifragilistic ".repeat(3);
        let end = (0..=200).rev().find(|&k| long.is_char_boundary(k)).unwrap();
        ini += &format!("\n[1101-09{i:02}.txt]\nkind=sticky\npin=home\ncolor={}\n", i % 5);
        card.put(
            &format!("{dir}/1101-09{i:02}.txt"),
            words.get(i).copied().unwrap_or(&long[..end]).as_bytes().to_vec(),
        );
    }
    card.put(&format!("{dir}/month.ini"), ini.into_bytes());
    card
}
fn page() -> Box<dyn Toy> {
    ft_table::page(ft_table::page::STICKY).unwrap()
}
fn main() {
    common::looks_with("sticky", full_lid, |look, open| {
        let side = |x: f32| if look.left { 320.0 - x } else { x };
        let mut d = open(page());
        d.wait(1500);
        d.shot("empty");
        umbrella(&mut d, 110.0);
        d.shot("drawn");
        d.tap(side(290.0), 70.0);
        d.strip("pull", 4, 50);
        d.wait(400);
        d.press(Keys::X);
        types(&mut d, if look.korean { "dntks codrlwk" } else { "take the umbrella" });
        d.shot("typing");
        d.press(Keys::B);
        d.wait(200);
        d.shot("both");
        d.press(Keys::Y);
        d.wait(500);
        d.shot("where");
        d.press(Keys::DOWN);
        d.press(Keys::A);
        d.wait(600);
        d.shot("moment");
        d.press(Keys::A);
        d.strip("flies", 6, 66);
        d.wait(2500);
        d.shot("stuck");
        d.press(Keys::X);
        types(&mut d, if look.korean { "dlqjs wnakfdp emfmf rjt" } else { "for the weekend" });
        d.press(Keys::B);
        d.press(Keys::A);
        d.wait(2500);
        d.shot("two");
        d.press(Keys::LEFT);
        d.strip("down", 6, 66);
        d.wait(900);
        d.shot("again");
        d.tap(d_more(look), 178.0);
        d.wait(500);
        d.shot("more");
        d.press(Keys::B);
        d.wait(400);
    });
    common::looks_with("sticky-photo", full_lid, |_, open| {
        // on a photograph
        let mut p = page();
        p.given(Given::File("/3ds/Fliptune/Drawer/2026-12/1225-1010.png".into()));
        let mut d = open(p);
        d.wait(2500);
        umbrella(&mut d, 150.0);
        d.press(Keys::A);
        d.wait(2500);
        d.shot("photo");
    });
    common::looks_with("sticky-lid", full_lid, |_, open| {
        // on the lid
        let mut d = open(page());
        d.wait(1500);
        d.press(Keys::Y);
        (0..3).for_each(|_| d.press(Keys::DOWN));
        d.press(Keys::A);
        d.wait(600);
        umbrella(&mut d, 130.0);
        d.shot("lid");
        d.press(Keys::A);
        d.press(Keys::LEFT);
        d.wait(900);
        d.shot("long");
    });
}
fn d_more(look: &common::Look) -> f32 {
    if look.left {
        158.0
    } else {
        150.0
    }
}
