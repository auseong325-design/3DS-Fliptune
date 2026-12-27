// SPDX-License-Identifier: GPL-3.0-only
//! What a hand leaves on paper and how things are held: pencil circles, the date stamp, tape, photo corners
use super::{Askew, Pen, PENCIL, RED};
use crate::art::table as art;
use core::f32::consts::TAU;
use ft_base::Date;
use ft_draw::{mat::sin_cos, Blend, Rect, Rgba, Sprite};

/// How the hand goes round, six times: where it begins (in turns, 0 at the right, clockwise), how far it goes, how far the end
/// lies outside of the beginning, and how the round bulges two and three times on its way
const ROUNDS: [[f32; 7]; 6] = [
    [0.62, 1.07, 0.07, 0.03, 0.10, 0.02, 0.55],
    [0.55, 1.12, -0.06, 0.04, 0.70, 0.015, 0.20],
    [0.70, 1.03, 0.09, 0.02, 0.35, 0.03, 0.80],
    [0.58, 1.16, 0.05, 0.05, 0.55, 0.02, 0.05],
    [0.66, 0.97, 0.03, 0.03, 0.85, 0.025, 0.40],
    [0.12, 1.09, -0.05, 0.035, 0.25, 0.02, 0.65],
];
/// Pieces of a round. Enough for the largest thing on a page, few enough for ten of them.
const STEPS: usize = 40;

/// A circle drawn with a pencil round something that is chosen: one stroke, closed not quite where it began. `seed` picks one
/// of six ways to draw it and stays the same for the same thing; `t`: how much of it is drawn, 0 to 1 (0.18 seconds).
pub fn circle(p: &mut Pen, around: Rect, seed: u32, t: f32) {
    circle_with(p, around, seed, t, PENCIL)
}
/// The same with another pencil
pub fn circle_with(p: &mut Pen, around: Rect, seed: u32, t: f32, c: Rgba) {
    let [begin, far, out, two, a, three, b] = ROUNDS[seed as usize % ROUNDS.len()];
    let (mx, my) = around.middle();
    let (rx, ry) = (around.w / 2.0 + 1.0, around.h / 2.0 + 1.0);
    let small = rx.min(ry);
    let flat = ((rx / ry).max(ry / rx) - 1.0).min(1.0);
    let at = |i: usize| {
        let k = i as f32 / STEPS as f32;
        let (s, co) = sin_cos((begin + far * k) * TAU);
        let (s2, _) = sin_cos((k * 2.0 + a) * TAU);
        let (s3, _) = sin_cos((k * 3.0 + b) * TAU);
        // flat things get a flat round with full ends, not an ellipse that cuts their corners
        let (s, co) = (s + (full(s) - s) * flat, co + (full(co) - co) * flat);
        let r = 1.0 + two * s2 + three * s3;
        let off = (r - 1.0 + out * (k - 0.3)) * small;
        (mx + co * (rx + off), my + s * (ry + off), k)
    };
    let end = (STEPS as f32 * t.clamp(0.0, 1.0)) as usize;
    lead(p, STEPS, end, &at, seed as f32 * 11.0, c);
}
/// One stroke of a pencil from a place to another, not quite straight: through what is done, under what is meant. `seed`, `t`: as
/// for `circle`
pub fn stroke(p: &mut Pen, from: (f32, f32), to: (f32, f32), seed: u32, t: f32, c: Rgba) {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = libm::sqrtf(dx * dx + dy * dy).max(1.0);
    let steps = (long / 7.0).clamp(4.0, 48.0) as usize;
    let way = seed.wrapping_mul(0x9E37_79B1) >> 8;
    // it leans, bends once and trembles a little
    let part = |n: u32| (way >> n & 15) as f32 / 15.0 - 0.5;
    let (lean, bend, a) = (part(0) * 1.6, part(4) * (long * 0.02).min(2.6), part(8));
    let at = |i: usize| {
        let k = i as f32 / steps as f32;
        let off = lean * (k - 0.5) + bend * (4.0 * k * (1.0 - k) - 0.5) + 0.3 * sin_cos((k * long / 60.0 + a) * TAU).0;
        (from.0 + dx * k - dy / long * off, from.1 + dy * k + dx / long * off, k)
    };
    lead(p, steps, (steps as f32 * t.clamp(0.0, 1.0)) as usize, &at, a * 64.0, c);
}
/// The mark of a lead along `at(0..=steps)`, drawn as far as `end`
fn lead(p: &mut Pen, steps: usize, end: usize, at: &dyn Fn(usize) -> (f32, f32, f32), mut long: f32, c: Rgba) {
    // pressed harder on the way down than on the way up, lighter where it begins and ends
    let width = |k: f32, dy: f32| 1.05 + 0.35 * dy - 0.5 * (1.0 - (k * 9.0).min((1.0 - k) * 7.0).min(1.0));
    let mut last: Option<[(f32, f32); 2]> = None;
    if end == 0 {
        return;
    }
    let mut next = at(0);
    let (mut dx, mut dy) = (0.0, 0.0);
    for i in 0..=end {
        let (x, y, k) = next;
        if i < steps {
            next = at(i + 1);
            (dx, dy) = (next.0 - x, next.1 - y);
        }
        let len = libm::sqrtf(dx * dx + dy * dy).max(0.01);
        let w = width(k, dy / len);
        let (ox, oy) = (-dy / len * w, dx / len * w);
        let side = [(x + ox, y + oy), (x - ox, y - oy)];
        if let Some(old) = last {
            let uv = [(long, 0.0), (long + len, 0.0), (long, 8.0), (long + len, 8.0)];
            p.l.quad(art::LEAD, Blend::Alpha, [old[0], side[0], old[1], side[1]], uv, [c; 4], [0.0; 4]);
            long += len;
        }
        last = Some(side);
    }
}
/// Of a circle's sine and cosine to those of a rounder rectangle
fn full(v: f32) -> f32 {
    let a = v.abs();
    v.signum() * (a * 1.28 - a * a * a * 0.28).min(1.0)
}
/// A strip of adhesive tape with its middle at `(x, y)`; `angle` in radians. `seed`: which of the strips
pub fn tape(p: &mut Pen, (x, y): (f32, f32), angle: f32, seed: u32) {
    p.l.turned([&art::TAPE0, &art::TAPE1, &art::TAPE2][seed as usize % 3], x, y, angle, 1.0, Rgba::WHITE, 0.0);
}
/// Four paper corners that hold a picture. `at`: the picture
pub fn corners(p: &mut Pen, at: Rect) {
    let s = &art::CORNER;
    let (w, h) = s.size();
    let half = core::f32::consts::FRAC_PI_2;
    let (l, t, r, b) =
        (at.x + w / 2.0 - 2.0, at.y + h / 2.0 - 2.0, at.x + at.w - w / 2.0 + 2.0, at.y + at.h - h / 2.0 + 2.0);
    for (i, (x, y)) in [(l, t), (r, t), (r, b), (l, b)].into_iter().enumerate() {
        p.l.turned(s, x, y, i as f32 * half, 1.0, Rgba::WHITE, 0.0);
    }
}
const FIGURES: [[&Sprite; 11]; 2] = [
    [
        &art::STAMP0_0,
        &art::STAMP0_1,
        &art::STAMP0_2,
        &art::STAMP0_3,
        &art::STAMP0_4,
        &art::STAMP0_5,
        &art::STAMP0_6,
        &art::STAMP0_7,
        &art::STAMP0_8,
        &art::STAMP0_9,
        &art::STAMP0_10,
    ],
    [
        &art::STAMP1_0,
        &art::STAMP1_1,
        &art::STAMP1_2,
        &art::STAMP1_3,
        &art::STAMP1_4,
        &art::STAMP1_5,
        &art::STAMP1_6,
        &art::STAMP1_7,
        &art::STAMP1_8,
        &art::STAMP1_9,
        &art::STAMP1_10,
    ],
];
/// How wide and high a date is that was stamped
pub const STAMPED: (f32, f32) = (76.0, 12.0);
/// What the date stamp leaves on paper: `2025.12.25`, its middle at `(x, y)`. `seed`: no two impressions are the same.
pub fn date_stamp(p: &mut Pen, middle: (f32, f32), d: &Date, angle: f32, seed: u32) {
    let on = Askew::new(middle, angle);
    let mut x = -STAMPED.0 / 2.0;
    let (y, m, day) = (d.year as usize % 10_000, d.month as usize, d.day as usize);
    let all = [y / 1000, y / 100 % 10, y / 10 % 10, y % 10, 10, m / 10 % 10, m % 10, 10, day / 10 % 10, day % 10];
    for (i, n) in all.into_iter().enumerate() {
        let rng = seed.wrapping_mul(0x9E37_79B1).rotate_left(i as u32 * 3);
        let s = FIGURES[(rng >> 7) as usize % 2][n];
        // the wheels of the stamp never stand quite in line
        let (w, off) = (s.w as f32, if (rng >> 11) % 4 == 0 && angle != 0.0 { 0.5 } else { 0.0 });
        let r = Rect::new(x, -(s.h as f32) / 2.0 + off, w, s.h as f32);
        let ink = RED.fade(0.80 + (rng >> 13 & 15) as f32 / 80.0);
        p.l.quad(s.tex, Blend::Alpha, on.corners(r), ft_draw::list::texels(s), [ink; 4], [0.0; 4]);
        x += w - 1.0;
    }
}
