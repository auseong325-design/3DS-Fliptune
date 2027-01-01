// SPDX-License-Identifier: MIT
//! Aqua Leopard. Live metadata, scalable jacket and illuminated desktop.
use crate::art::{leopard as a, leopard_snd as snd};

const NAMES: [&str; 2] = ["아쿠아 레퍼드", "Aqua Leopard"];
const GROUP: u16 = art::LEOPARD;
const INK: Rgba = Rgba::hex(0x202734);
const NOTE: Rgba = Rgba::hex(0x394963);
const FAINT: Rgba = Rgba::hex(0x576880);
const RULE: Rgba = Rgba::hex(0x9facbd);
const LIVE: Rgba = Rgba::hex(0x145595);
const FOCUS: Rgba = Rgba::hex(0xc4dbf8);
const SELECTED: Rgba = Rgba::hex(0xffffff);
const SYMBOL: Rgba = Rgba::hex(0x292a30);
const STATUS: Rgba = Rgba::hex(0x222532);
const PHOTO: Rect = Rect::new(31.0, 70.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(151.0, 70.0, 181.0, 20.0);
const TIMER: Rect = Rect::new(151.0, 150.0, 181.0, 14.0);
const IDLE: Rect = Rect::new(151.0, 77.0, 181.0, 48.0);

include!("desktop.rs");

fn landscape(l: &mut List, t: f32) {
    // Low blue running lights under the icons and an occasional stellar glint.
    let v = 0.5 + 0.5 * libm::sinf(t * core::f32::consts::TAU / 3.0);
    shimmer(l, 199.0, 229.0, 10.0 + 7.0 * v, 0.5 + v * 0.5);
    shimmer(l, 55.0, 229.0, 10.0, 1.0 - v * 0.5);
    shimmer(l, 368.0, 189.0, 9.0, libm::sinf(t * core::f32::consts::TAU / 6.0).max(0.0));
}
