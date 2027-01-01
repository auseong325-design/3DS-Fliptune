// SPDX-License-Identifier: MIT
//! First sunrise, printed on a perforated airmail postcard.
use crate::art::{year2027 as a, year2027_snd as snd};

const NAMES: [&str; 2] = ["첫빛 2027", "Dawn 2027"];
const GROUP: u16 = art::YEAR2027;
const INK: Rgba = Rgba::hex(0x123547);
const NOTE: Rgba = Rgba::hex(0x2b575d);
const FAINT: Rgba = Rgba::hex(0x527077);
const RULE: Rgba = Rgba::hex(0xa9c9c5);
const LIVE: Rgba = Rgba::hex(0xb32e37);
const FOCUS: Rgba = Rgba::hex(0xb0ddd8);
const SELECTED: Rgba = PALE;
const PHOTO: Rect = Rect::new(15.0, 171.0, 62.0, 62.0);
const IDLE: Rect = Rect::new(88.0, 195.0, 299.0, 13.0);

const SYMBOL: Rgba = PALE;
const STATUS: Rgba = PALE;
include!("edition.rs");

fn landscape(l: &mut List, t: f32) {
    // The hull goes east. The edge trees briefly occlude it at either end.
    let x = 38.0 + ((t + 15.0) % 30.0) * 10.8;
    let y = 136.0 + 1.25 * libm::sinf(t * core::f32::consts::PI);
    let visibility = ((x - 38.0).min(362.0 - x) / 25.0).clamp(0.0, 1.0);
    let mut sail = Rgba::WHITE.fade(visibility);
    l.sprite(&a::YACHT, x - 17.5, y - 25.0, sail, 1.0);
    for (i, w) in [12.0, 7.0, 3.0].into_iter().enumerate() {
        let phase = core::f32::consts::PI * t + i as f32;
        sail = Rgba::hex(0xffca79).fade(visibility * (0.6 + 0.3 * libm::sinf(phase)));
        l.stretch(
            &a::BLANK,
            Rect::new(x - w * 0.6 + 2.0 * libm::cosf(phase), y + 4.5 + i as f32 * 2.0, w, 0.9),
            sail,
            1.0,
        );
    }
    if x < 149.0 {
        l.sprite(&a::WEST, 13.0, 100.0, Rgba::WHITE, 1.0);
    } else if x > 241.0 {
        l.sprite(&a::EAST, 259.0, 100.0, Rgba::WHITE, 1.0);
    }
    let u = (t + 18.0) % 40.0;
    let opacity = (u.min(40.0 - u) * 0.36).min(1.0);
    l.sprite(
        &a::GULLS,
        229.0 - 2.6 * u,
        63.0 + 4.0 * libm::sinf(t * core::f32::consts::TAU / 8.0),
        Rgba::WHITE.fade(opacity),
        1.0,
    );
    let ray = 0.5 + 0.5 * libm::cosf(t * core::f32::consts::TAU / 5.0);
    let pulse = ray * ray * ray * ray;
    shimmer(l, 301.0, 60.0, 7.0 + 9.0 * pulse, pulse);
    for (i, x, y) in [(1.3, 160.0, 128.0), (2.7, 191.0, 117.0), (4.8, 214.0, 122.0)] {
        let glow = libm::sinf(t * core::f32::consts::PI + i).max(0.0);
        shimmer(l, x, y, 3.5 + 3.0 * glow, 0.85 * glow);
    }
}

fn show_record(l: &mut List, t: &mut Type, s: &mut Stage, now: &Now) {
    let title = Rect::new(89.0, 168.0, 297.0, 21.0);
    let wait = kit::text(l, t, t.up(Font::Title), title, Align::Left, INK, now.title, s.title.since.max(0.001));
    s.title.drawn(wait);
    let line = Rect::new(89.0, 193.0, 297.0, 15.0);
    let artist = t.width(Font::Body, now.artist).min(144) as f32;
    if now.album_name.is_empty() || now.artist.is_empty() {
        let text = if now.artist.is_empty() { now.album_name } else { now.artist };
        t.label(l, Font::Body, line, Align::Left, NOTE, text);
    } else {
        let width = (line.w - artist - 16.0).min(t.width(Font::Body, now.album_name) as f32);
        let w = line.w - width - 16.0;
        t.label(l, Font::Body, Rect { w, ..line }, Align::Left, INK, now.artist);
        bar(l, Rect::new(line.x + w + 7.0, 196.0, 1.0, 10.0), RULE);
        t.label(l, Font::Body, Rect { x: line.x + w + 16.0, w: width, ..line }, Align::Right, NOTE, now.album_name);
    }
    t.label(l, Font::Small, Rect::new(89.0, 216.0, 96.0, 14.0), Align::Left, NOTE, now.format);
    counter(l, t, now, Rect::new(185.0, 217.0, 201.0, 14.0));
}
