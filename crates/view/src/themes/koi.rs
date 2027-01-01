// SPDX-License-Identifier: MIT
//! Koi Pond. Live metadata, scalable jacket and independent stereo layers.
use crate::art::{koi as a, koi_snd as snd};

const NAMES: [&str; 2] = ["비단 연못", "Koi Pond"];
const GROUP: u16 = art::KOI;
const INK: Rgba = Rgba::hex(0x123e3b);
const NOTE: Rgba = Rgba::hex(0x355943);
const FAINT: Rgba = Rgba::hex(0x608063);
const RULE: Rgba = Rgba::hex(0x8ea882);
const LIVE: Rgba = Rgba::hex(0xac3926);
const FOCUS: Rgba = Rgba::hex(0x166852);
const SELECTED: Rgba = Rgba::hex(0xfffbea);
const SYMBOL: Rgba = Rgba::hex(0xfffdea);
const STATUS: Rgba = Rgba::hex(0xfffde9);
const PHOTO: Rect = Rect::new(261.0, 118.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(45.0, 116.0, 198.0, 20.0);
const TIMER: Rect = Rect::new(45.0, 198.0, 198.0, 14.0);
const IDLE: Rect = Rect::new(45.0, 123.0, 198.0, 48.0);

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
    scenery!(koi, t, draw, libm::sinf);
}
