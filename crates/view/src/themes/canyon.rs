// SPDX-License-Identifier: MIT
//! Canyon Trail. Live metadata, scalable jacket and independent stereo layers.
use crate::art::{canyon as a, canyon_snd as snd};

const NAMES: [&str; 2] = ["캐니언 트레일", "Canyon Trail"];
const GROUP: u16 = art::CANYON;
const INK: Rgba = Rgba::hex(0xfff1c8);
const NOTE: Rgba = Rgba::hex(0xd6e6c4);
const FAINT: Rgba = Rgba::hex(0xa9bb9f);
const RULE: Rgba = Rgba::hex(0x70907a);
const LIVE: Rgba = Rgba::hex(0xffce6a);
const FOCUS: Rgba = Rgba::hex(0xf4c769);
const SELECTED: Rgba = Rgba::hex(0x173937);
const SYMBOL: Rgba = Rgba::hex(0xfff7d8);
const STATUS: Rgba = Rgba::hex(0xfff5d2);
const PHOTO: Rect = Rect::new(39.0, 120.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(151.0, 119.0, 205.0, 20.0);
const TIMER: Rect = Rect::new(151.0, 201.0, 205.0, 14.0);
const IDLE: Rect = Rect::new(151.0, 126.0, 205.0, 48.0);

include!("desktop.rs");

fn landscape(l: &mut List, t: f32) {
    macro_rules! draw {
        (GLEAM, $x:expr, $y:expr, $w:expr, $h:expr, $z:expr, $alpha:expr) => {
            shimmer(l, ($x) + ($w) * 0.5, ($y) + ($h) * 0.5, $w, $alpha)
        };
        ($part:ident, $x:expr, $y:expr, $w:expr, $h:expr, $z:expr, $alpha:expr) => {
            l.stretch(&a::$part, Rect::new($x, $y, $w, $h), Rgba::WHITE.fade($alpha), $z)
        };
    }
    scenery!(canyon, t, draw, libm::sinf);
}
