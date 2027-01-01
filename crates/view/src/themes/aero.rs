// SPDX-License-Identifier: MIT
//! Aero Vista. Live metadata, scalable jacket and illuminated desktop.
use crate::art::{aero as a, aero_snd as snd};

const NAMES: [&str; 2] = ["에어로 비스타", "Aero Vista"];
const GROUP: u16 = art::AERO;
const INK: Rgba = Rgba::hex(0xf5fcff);
const NOTE: Rgba = Rgba::hex(0xbce6fa);
const FAINT: Rgba = Rgba::hex(0x8aaabe);
const RULE: Rgba = Rgba::hex(0x456c8b);
const LIVE: Rgba = Rgba::hex(0x6fe3ff);
const FOCUS: Rgba = Rgba::hex(0x1c537e);
const SELECTED: Rgba = Rgba::hex(0xffffff);
const SYMBOL: Rgba = Rgba::hex(0xffffff);
const STATUS: Rgba = Rgba::hex(0xffffff);
const PHOTO: Rect = Rect::new(33.0, 72.0, 96.0, 96.0);
const TYPE: Rect = Rect::new(139.0, 68.0, 163.0, 20.0);
const TIMER: Rect = Rect::new(140.0, 156.0, 162.0, 14.0);
const IDLE: Rect = Rect::new(139.0, 75.0, 163.0, 48.0);

include!("desktop.rs");

fn landscape(l: &mut List, t: f32) {
    // The lit edge of the active task button and short equalizer columns.
    let p = (t % 6.0) / 6.0;
    shimmer(l, 105.0 + 125.0 * p, 233.0, 18.0, libm::sinf(p * core::f32::consts::PI));
    for i in 0..11 {
        let x = 259.0 + i as f32 * 3.0;
        let h = 3.0 + libm::roundf((1.0 + libm::sinf(t * core::f32::consts::TAU / 2.0 + i as f32 * 0.92)) * 5.0);
        bar(l, Rect::new(x, 231.0 - h, 2.0, h), LIVE);
    }
}
