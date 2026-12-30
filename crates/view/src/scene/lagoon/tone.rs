// SPDX-License-Identifier: MIT
//! How the song sounds: sliders of gel in the lid of the case, and above a row of fountains in the lagoon.
use super::{ink, page::put, Pool};
use crate::{
    art::lagoon as a,
    skin::{Feel, Pen},
};
use ft_draw::{Align, Blend, Font, Rect, Rgba, Tex};

/// Ten grooves in the lid. Coloured water stands in each of them between the middle and its slider.
pub fn equalizer(p: &mut Pen, at: &[Rect; 10], gains: &[i8; 10], names: &[&str; 10], feel: &[Feel; 10], on: bool) {
    let print = ink::FAINT.fade(if on { 0.75 } else { 0.45 });
    let zero = |r: &Rect| r.y + 58.0;
    for r in at {
        for j in -4..=4 {
            let long = if j == 0 { 7.0 } else { 3.0 };
            let y = zero(r) + 12.0 * j as f32;
            p.list.rect(Rect::new(r.x + 10.0 - long, y, long, 1.0), print, 0.0);
            p.list.rect(Rect::new(r.x + 21.0, y, long, 1.0), print, 0.0);
        }
    }
    for (i, r) in at.iter().enumerate() {
        p.list.nine(&a::SLOT, Rect::new(r.x + 10.0, r.y + 3.0, 11.0, 111.0), Rgba::WHITE, 0.0);
        let (middle, y) = (zero(r), zero(r) - 2.0 * gains[i] as f32);
        let held = feel[i].chosen || feel[i].down;
        let (juice, fader) = match (held, on) {
            (true, _) => (&a::JUICE, &a::FADER_ON),
            (_, true) => (&a::JUICE, &a::FADER),
            _ => (&a::JUICE_OFF, &a::FADER_OFF),
        };
        if gains[i] != 0 {
            let r = Rect::new(r.x + 13.0, y.min(middle), 5.0, (y - middle).abs() + 1.0);
            p.list.nine(juice, r, Rgba::WHITE, 0.0);
        }
        // the line on the slider lies on that of its value
        p.list.sprite(fader, r.x + 2.0, y - 9.0, Rgba::WHITE, 0.0);
    }
    for (i, r) in at.iter().enumerate() {
        let c = match (feel[i].chosen || feel[i].down, on) {
            (true, _) => ink::INK,
            (_, true) => ink::SOFT,
            _ => ink::FAINT,
        };
        let r = Rect::new(r.x, r.y + 116.0, r.w + 1.0, 16.0);
        p.letters.label(p.list, Font::Small, r, Align::Middle, c, names[i]);
    }
}

/// Points across the screen from one band to the next: the first and the last stand one step from its edges.
const STEP: f32 = 16.0;
/// The parts of a swell between two bands
const PARTS: usize = 4;

/// The song lifts the water: a swell as high as its bands, behind it a paler one that falls back slowly, with drops over its
/// tops. In front the two sides run over the water as waves, each from a bubble that is as large as its side is loud.
pub fn spectrum(
    p: &mut Pen,
    pool: &Pool,
    at: Rect,
    waves: [&[u8]; 2],
    bands: &[u8; 24],
    peaks: &[u8; 24],
    levels: [u8; 2],
) {
    pool.floor(p.list);
    // Refracted light remains visible behind the peaks. The deeper water carries a depth scale
    // and two readable channels even in the quiet part between songs.
    let deep = Rgba::hex(0x003E62);
    let shallow = Rgba::hex(0x02566E).fade(0.26);
    p.list.quad(
        Tex::NONE,
        Blend::Alpha,
        [(0., 0.), (400., 0.), (0., 240.), (400., 240.)],
        [(0., 0.); 4],
        [shallow, shallow, deep.fade(0.87), deep.fade(0.87)],
        [8.; 4],
    );
    let foot = at.y + 136.0;
    let rule = Rgba::hex(0xB2F7FF);
    for j in 0..=4 {
        let y = foot - 28. * j as f32;
        for k in 1..=24 {
            let len = if k % 6 == 1 { 6. } else { 2. };
            p.list.rect(Rect::new(STEP * k as f32 - len / 2., y, len, 1.), rule.fade(0.48), 7.);
        }
    }
    let channels = [at.y + 162., at.y + 185.];
    for y in channels {
        p.list.rect(Rect::new(at.x + 24., y, at.w - 48., 1.), rule.fade(0.29), 1.);
    }
    swell(p, foot, peaks, 0.56, 6.0);
    swell(p, foot, bands, 1.0, 3.0);
    for i in 0..24 {
        let near = |k: usize| peaks.get(k).copied().unwrap_or(0);
        if peaks[i] > 24 && peaks[i] >= near(i + 1) && peaks[i] > near(i.wrapping_sub(1)) {
            let (x, y) = (STEP * (i + 1) as f32, foot - height(peaks, i));
            put(p.list, &a::DROP0, x, y - 9.0, Rgba::WHITE);
            put(p.list, &a::DROP1, x + 5.0, y - 16.0, Rgba::WHITE);
        }
    }
    for (side, wave) in waves.into_iter().enumerate() {
        let y = channels[side];
        let mid = Rect::new(at.x + 24.0, y, at.w - 48.0, 1.0);
        crest(p, mid, wave, (levels[side] as f32 / 48.0).min(1.0));
        let d = 9.0 + 21.0 * levels[side] as f32 / 255.0;
        let s = [&a::BUBBLE0, &a::BUBBLE1, &a::BUBBLE2, &a::BUBBLE3].into_iter().rfind(|s| s.w as f32 - 2.0 >= d);
        let s = s.unwrap_or(&a::BUBBLE0);
        let x = if side == 0 { at.x + 13.0 } else { at.x + at.w - 13.0 };
        p.list.turned(s, x, y, 0.0, d / (s.w as f32 - 2.0), Rgba::WHITE, 0.0);
    }
    for (side, y) in channels.into_iter().enumerate() {
        let label = Rect::new(if side == 0 { 363. } else { 19. }, y - 7., 18., 14.);
        p.letters.label(p.list, Font::Small, label, Align::Middle, Rgba::WHITE, ["L", "R"][side]);
    }
}
/// Height of the water at a band. Its neighbours lift it, too: water has no edges.
fn height(v: &[u8; 24], i: usize) -> f32 {
    let at = |k: usize| v.get(k).map_or(0.0, |v| *v as f32);
    (at(i.wrapping_sub(1)) + 2.0 * at(i) + at(i + 1)) * (112.0 / 255.0 / 4.0)
}
fn swell(p: &mut Pen, foot: f32, v: &[u8; 24], strong: f32, z: f32) {
    // the bands, with calm water before the first and behind the last
    let h = |i: usize| if (2..26).contains(&i) { height(v, i - 2) } else { 0.0 };
    let mut line = [(0.0, 0.0); 25 * PARTS + 1];
    for (k, point) in line.iter_mut().enumerate() {
        let (i, t) = (k / PARTS, (k % PARTS) as f32 / PARTS as f32);
        // a curve through all of them (Catmull and Rom)
        let (a, b, c, d) = (h(i), h(i + 1), h(i + 2), h(i + 3));
        let y = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
        *point = (STEP * (i as f32 + t), y.max(0.0));
    }
    // the floor seen through more water: nearer, brighter where the light falls in, and lost in the lagoon below
    let light = |h: f32| Rgba::hex(0xEEFFFF).fade(strong * (0.5 + h / 60.0).min(0.95) * (h / 8.0).min(1.0));
    for w in line.windows(2) {
        let [(x0, h0), (x1, h1)] = [w[0], w[1]];
        let uv = |x: f32, y: f32, h: f32| (x * 1.05 + 40.0, (foot - y) * 1.2 + 30.0 + 0.35 * h);
        p.list.quad(
            a::WATER,
            Blend::Alpha,
            [(x0, foot - h0), (x1, foot - h1), (x0, foot), (x1, foot)],
            [uv(x0, foot - h0, h0), uv(x1, foot - h1, h1), uv(x0, foot, 0.0), uv(x1, foot, 0.0)],
            [light(h0), light(h1), Rgba::hex(0x9FE6F6).fade(0.0), Rgba::hex(0x9FE6F6).fade(0.0)],
            [z; 4],
        );
    }
    let foam = |h: f32| Rgba::WHITE.fade(strong * (h / 7.0).min(1.0));
    for w in line.windows(2) {
        let [(x0, h0), (x1, h1)] = [w[0], w[1]];
        run(p, (x0, foot - h0, foam(h0)), (x1, foot - h1, foam(h1)), z);
    }
}
/// A piece of the white back of a wave
fn run(p: &mut Pen, (x0, y0, c0): (f32, f32, Rgba), (x1, y1, c1): (f32, f32, Rgba), z: f32) {
    let s = &a::CREST;
    let (u, v, h) = (s.x as f32 + s.w as f32 / 2.0, s.y as f32, s.h as f32);
    // the white lies 4.7 points below its upper edge
    let (y0, y1) = (y0 - 4.7, y1 - 4.7);
    p.list.quad(
        s.tex,
        Blend::Alpha,
        [(x0, y0), (x1, y1), (x0, y0 + h), (x1, y1 + h)],
        [(u, v), (u, v), (u, v + h), (u, v + h)],
        [c0, c1, c0, c1],
        [z; 4],
    );
}
/// A wave that runs over the water from one end of `at` to the other and is calm at both
fn crest(p: &mut Pen, at: Rect, wave: &[u8], strong: f32) {
    let step = at.w / wave.len().saturating_sub(1).max(1) as f32;
    let point = |i: usize| {
        let calm = (i.min(wave.len() - 1 - i) as f32 / 8.0).min(1.0);
        let y = at.y + ((128.0 - wave[i] as f32) * 0.1).clamp(-10.0, 10.0) * calm;
        (at.x + step * i as f32, y, Rgba::WHITE.fade(calm * strong))
    };
    for i in 1..wave.len() {
        run(p, point(i - 1), point(i), 0.0);
    }
}
