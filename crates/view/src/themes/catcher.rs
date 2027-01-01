// SPDX-License-Identifier: MIT
//! Star Catcher. Live metadata, scalable jacket and independent stereo layers.
use crate::art::{catcher as a, catcher_snd as snd};

const NAMES: [&str; 2] = ["스타 캐처", "Star Catcher"];
const GROUP: u16 = art::CATCHER;
const INK: Rgba = Rgba::hex(0x3b335f);
const NOTE: Rgba = Rgba::hex(0x5a4a7b);
const FAINT: Rgba = Rgba::hex(0x786d95);
const RULE: Rgba = Rgba::hex(0xaaa2de);
const LIVE: Rgba = Rgba::hex(0xb82863);
const FOCUS: Rgba = Rgba::hex(0x6446b2);
const SELECTED: Rgba = Rgba::hex(0xffffff);
const SYMBOL: Rgba = Rgba::hex(0xffffff);
const STATUS: Rgba = Rgba::hex(0x3b335f);
const PHOTO: Rect = Rect::new(23.0, 120.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(130.0, 119.0, 143.0, 20.0);
const TIMER: Rect = Rect::new(130.0, 201.0, 143.0, 14.0);
const IDLE: Rect = Rect::new(130.0, 126.0, 143.0, 48.0);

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
    scenery!(catcher, t, draw, libm::sinf);
}
