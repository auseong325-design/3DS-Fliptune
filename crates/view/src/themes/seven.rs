// SPDX-License-Identifier: MIT
//! Aero 7. Live metadata, scalable jacket and illuminated desktop.
use crate::art::{seven as a, seven_snd as snd};

const NAMES: [&str; 2] = ["에어로 7", "Aero 7"];
const GROUP: u16 = art::SEVEN;
const INK: Rgba = Rgba::hex(0x132946);
const NOTE: Rgba = Rgba::hex(0x294d6c);
const FAINT: Rgba = Rgba::hex(0x597690);
const RULE: Rgba = Rgba::hex(0x98bbd9);
const LIVE: Rgba = Rgba::hex(0x065ea2);
const FOCUS: Rgba = Rgba::hex(0xa8daf9);
const SELECTED: Rgba = Rgba::hex(0x082c58);
const SYMBOL: Rgba = Rgba::hex(0xffffff);
const STATUS: Rgba = Rgba::hex(0x132946);
const PHOTO: Rect = Rect::new(27.0, 75.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(136.0, 69.0, 148.0, 20.0);
const TIMER: Rect = Rect::new(136.0, 155.0, 148.0, 14.0);
const IDLE: Rect = Rect::new(136.0, 76.0, 148.0, 48.0);

include!("desktop.rs");

fn landscape(l: &mut List, t: f32) {
    // A soft orange glow on the grouped media button, followed by a glint.
    let v = 0.5 + 0.5 * libm::sinf(t * core::f32::consts::TAU / 4.0);
    let path = (t % 6.0) / 6.0;
    bar(l, Rect::new(126.0, 235.0, 26.0, 2.0), Rgba::hex(0xffe982).fade(v));
    shimmer(l, 125.0 + 28.0 * path, 234.0, 13.0, 0.72 * v);
    shimmer(l, 351.0, 68.0, 12.0, 0.9 - v * 0.8);
}
