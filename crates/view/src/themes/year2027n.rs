// SPDX-License-Identifier: MIT
//! Snowfall. A walnut snow globe with a clock tower and a toy railway.
use crate::art::{year2027n as a, year2027n_snd as snd};

const NAMES: [&str; 2] = ["눈밤 2027", "Snowfall 2027"];
const GROUP: u16 = art::YEAR2027N;
const INK: Rgba = Rgba::hex(0xfff8e9);
const NOTE: Rgba = Rgba::hex(0xd5e1f9);
const FAINT: Rgba = Rgba::hex(0x99acc9);
const RULE: Rgba = Rgba::hex(0x46587c);
const LIVE: Rgba = Rgba::hex(0xffce83);
const FOCUS: Rgba = Rgba::hex(0x374f76);
const SELECTED: Rgba = Rgba::hex(0x28172a);
const PHOTO: Rect = Rect::new(265.0, 40.0, 75.0, 75.0);
const IDLE: Rect = Rect::new(221.0, 123.0, 163.0, 47.0);

const SYMBOL: Rgba = PALE;
const STATUS: Rgba = PALE;
include!("edition.rs");

fn landscape(l: &mut List, t: f32) {
    // The train passes under the trees at both ends of the bridge. Crop
    // the source region to the viaduct, including in stereo and wide mode.
    let u = (t + 6.0) % 12.0;
    let back = libm::roundf(-35.0 + u * 18.0) as i32;
    let mut engine = a::TRAIN;
    let left = back.max(38);
    let right = (back + engine.w as i32).min(180);
    if right > left {
        engine.x += (left - back) as u16;
        engine.w = (right - left) as u16;
        l.sprite(&engine, left as f32, 136.0, Rgba::WHITE, 1.0);
    }
    l.sprite(&a::GROVE, 24.0, 137.0, Rgba::WHITE, 1.0);

    // Each flake follows a vertical chord of the globe. Its maximum
    // displacement remains inside the rim, even for the front flakes.
    let wind = libm::sinf(t * core::f32::consts::TAU / 8.0);
    for i in 0..36 {
        let x = ((i * 47 + 12) % 151) as f32 - 75.0;
        let reach = libm::sqrtf(78.0 * 78.0 - x * x);
        let time = match i % 3 {
            0 => 8.0,
            1 => 12.0,
            _ => 16.0,
        };
        let phase = (t / time + ((i * 67 + 7) % 97) as f32 / 97.0) % 1.0;
        let dx = wind * (1 + i % 4) as f32;
        let size = if i % 4 == 0 { 2.4 } else { 1.55 };
        let y = 112.0 - reach + (reach + reach.min(55.0)) * phase;
        let r = Rect::new(109.0 + x + dx - size * 0.5, y - size * 0.5, size, size);
        let opacity = (phase.min(1.0 - phase) * 9.0).min(0.85);
        l.stretch(&a::FLAKE, r, Rgba::WHITE.fade(opacity), 1.0);
    }
    for (x, y, offset) in [(67.0, 50.0, 0.0), (157.0, 70.0, 1.8), (79.0, 93.0, 3.3)] {
        let amount = libm::cosf(t * core::f32::consts::TAU / 6.0 + offset).max(0.0);
        shimmer(l, x, y, 3.0 + 5.0 * amount, amount);
    }
}

fn show_record(l: &mut List, t: &mut Type, s: &mut Stage, now: &Now) {
    let r = Rect::new(222.0, 120.0, 161.0, 19.0);
    let (lines, wait) = if t.large {
        let rect = Rect { h: 24.0, ..r };
        (1, kit::text(l, t, t.up(Font::Title), rect, Align::Middle, INK, now.title, s.title.since.max(0.001)))
    } else {
        build::set_title(l, t, Font::Title, r, 17.0, Align::Middle, INK, now.title, s.title.since)
    };
    s.title.drawn(wait);
    let y = if t.large { 147.0 } else if lines == 1 { 143.0 } else { 156.0 };
    t.label(l, Font::Body, Rect { y, ..r }, Align::Middle, LIVE, now.artist);
    let note = if now.album_name.is_empty() { now.format } else { now.album_name };
    t.label(l, Font::Small, Rect { y: 185.0, h: 15.0, ..r }, Align::Middle, NOTE, note);
    counter(l, t, now, Rect::new(228.0, 202.0, 149.0, 14.0));
}
