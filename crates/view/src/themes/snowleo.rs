// SPDX-License-Identifier: MIT
//! Snow Leopard. Live metadata, scalable jacket and illuminated desktop.
use crate::art::{snowleo as a, snowleo_snd as snd};

const NAMES: [&str; 2] = ["스노 레퍼드", "Snow Leopard"];
const GROUP: u16 = art::SNOWLEO;
const INK: Rgba = Rgba::hex(0xfafaff);
const NOTE: Rgba = Rgba::hex(0xc7c9d5);
const FAINT: Rgba = Rgba::hex(0xa6aec1);
const RULE: Rgba = Rgba::hex(0x4f5566);
const LIVE: Rgba = Rgba::hex(0x97d3ff);
const FOCUS: Rgba = Rgba::hex(0x274d79);
const SELECTED: Rgba = Rgba::hex(0xffffff);
const SYMBOL: Rgba = Rgba::hex(0xffffff);
const STATUS: Rgba = Rgba::hex(0xffffff);
const PHOTO: Rect = Rect::new(50.0, 85.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(160.0, 83.0, 169.0, 20.0);
const TIMER: Rect = Rect::new(160.0, 162.0, 187.0, 14.0);
const IDLE: Rect = Rect::new(160.0, 90.0, 169.0, 48.0);

include!("desktop.rs");

fn landscape(l: &mut List, t: f32) {
    let v = 0.5 + 0.5 * libm::sinf(t * core::f32::consts::TAU / 4.0);
    shimmer(l, 200.0, 230.0, 10.0 + 7.0 * v, 0.6 + v * 0.4);
    shimmer(l, 64.0, 230.0, 11.0, 1.0 - v * 0.55);
    shimmer(l, 223.0, 64.0, 13.0, 0.72 * v);
}
