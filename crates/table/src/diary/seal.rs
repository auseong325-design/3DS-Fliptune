// SPDX-License-Identifier: GPL-3.0-only
//! The rubber stamps of a teacher: a rim, thick letters, and ink that never takes twice in the same way.
use super::*;
use ft_draw::mat::sin_cos;
use paint::canvas::rgb;

/// Points along a side. Seen at seven tenths on the upper screen, where its letters still have to be read.
pub(super) const SIDE: usize = 78;
const HALF: f32 = SIDE as f32 / 2.;
const TAU: f32 = core::f32::consts::TAU;

/// The rubber itself: how much of each point it covers
pub(super) fn rubber(t: &Type, words: &str, kind: usize) -> Vec<u8> {
    let mut v = vec![0; SIDE * SIDE];
    rim(&mut v, kind);
    let cut = if book::squared(words) {
        // letters of the same size in both rows, wherever a word ends
        let n = words.chars().filter(|c| *c != ' ').count();
        let mut letters = words.char_indices().filter(|c| c.1 != ' ');
        if n > 3 {
            letters.nth(n / 2).map(|c| c.0)
        } else {
            None
        }
    } else {
        let blanks = words.char_indices().filter(|c| c.1 == ' ').map(|c| c.0);
        blanks.min_by_key(|&i| i.abs_diff(words.len() / 2))
    };
    let up = if kind == 3 { -4. } else { 0. };
    let room = if kind == 3 { 50. } else { 56. };
    match cut {
        Some(i) => {
            let part = |s: &str| if book::squared(s) { s.replace(' ', "") } else { String::from(s.trim()) };
            line(&mut v, t, &part(&words[..i]), HALF - 11.5 + up, (room, 23.));
            line(&mut v, t, &part(&words[i..]), HALF + 11.5 + up, (room - 2., 23.));
        }
        None => line(&mut v, t, words, HALF + up, (room, 28.)),
    }
    v
}
fn dot(v: &mut [u8], (x, y): (f32, f32), r: f32) {
    let (l, t) = (libm::floorf(x - r) as i32, libm::floorf(y - r) as i32);
    let far = libm::ceilf(r * 2.) as i32 + 1;
    for j in t.max(0)..(t + far + 1).min(SIDE as i32) {
        for i in l.max(0)..(l + far + 1).min(SIDE as i32) {
            let (dx, dy) = (i as f32 + 0.5 - x, j as f32 + 0.5 - y);
            let a = ((r + 0.5 - libm::sqrtf(dx * dx + dy * dy)).clamp(0., 1.) * 255.) as u8;
            let p = &mut v[j as usize * SIDE + i as usize];
            *p = (*p).max(a);
        }
    }
}
fn rim(v: &mut [u8], kind: usize) {
    const STEPS: usize = 300;
    let most = HALF - 2.;
    for i in 0..STEPS {
        let a = i as f32 * TAU / STEPS as f32;
        let (s, c) = sin_cos(a);
        if kind == 3 {
            // a heart
            let (c2, c3, c4) = (sin_cos(2. * a).1, sin_cos(3. * a).1, sin_cos(4. * a).1);
            let (x, y) = (16. * s * s * s, 13. * c - 5. * c2 - 2. * c3 - c4);
            for (k, r) in [(2.28, 1.3), (1.98, 0.5)] {
                dot(v, (HALF + x * k, HALF - 5. - (y - 1.) * k), r);
            }
            continue;
        }
        let out = most
            * match kind {
                // eight petals
                0 => 0.86 + 0.13 * libm::sqrtf(sin_cos(4. * a).0.abs()),
                // the sun
                1 => 0.93 + 0.055 * sin_cos(18. * a).1,
                2 => 0.98,
                _ => 0.93 + 0.05 * sin_cos(6. * a).1,
            };
        dot(v, (HALF + out * s, HALF - out * c), 1.4);
        let inner = most * [0.80, 0.82, 0.80, 0.83][kind.min(3)];
        if kind != 2 {
            dot(v, (HALF + inner * s, HALF - inner * c), 0.6);
        } else if i % 10 == 0 {
            // beads between two rings
            dot(v, (HALF + (inner + 3.4) * s, HALF - (inner + 3.4) * c), 1.6);
        } else {
            dot(v, (HALF + (inner - 0.6) * s, HALF - (inner - 0.6) * c), 0.6);
        }
    }
}
/// One line of letters in the middle, as large as there is room, cut twice as thick as they are printed
fn line(v: &mut [u8], t: &Type, s: &str, middle: f32, (room, high): (f32, f32)) {
    const TALL: usize = 32;
    let wide = t.width(Font::Title, s).max(1) as usize;
    let mut a = vec![0u8; wide * TALL];
    let mut x = 0;
    for c in ft_text::turn::seen(s).chars() {
        x += t.soft(Font::Title, c, |dx, dy, k| {
            let (i, j) = (x + dx, dy + 6);
            if (0..wide as i32).contains(&i) && (0..TALL as i32).contains(&j) {
                let p = &mut a[j as usize * wide + i as usize];
                *p = (*p).max(k);
            }
        });
    }
    let rows = |j: &usize| a[j * wide..][..wide].iter().any(|&k| k > 0);
    let (Some(top), Some(foot)) = ((0..TALL).find(rows), (0..TALL).rev().find(rows)) else { return };
    let tall = (foot + 1 - top) as f32;
    let k = (room / wide as f32).min((high - 3.) / tall).min(1.75);
    let at = |x: f32, y: f32| {
        let (i, j) = (libm::floorf(x), libm::floorf(y));
        let (fx, fy) = (x - i, y - j);
        let one = |i: i32, j: i32| {
            let on = (0..wide as i32).contains(&i) && (0..TALL as i32).contains(&j);
            if on {
                a[j as usize * wide + i as usize] as f32
            } else {
                0.
            }
        };
        let (i, j) = (i as i32, j as i32);
        (one(i, j) * (1. - fx) + one(i + 1, j) * fx) * (1. - fy)
            + (one(i, j + 1) * (1. - fx) + one(i + 1, j + 1) * fx) * fy
    };
    let (w, h) = (wide as f32 * k, tall * k);
    let (left, up) = (HALF - w / 2., middle - h / 2.);
    let thick = 0.42 / k;
    for y in (up as i32 - 1).max(0)..(up + h + 2.).min(SIDE as f32) as i32 {
        for x in (left as i32 - 1).max(0)..(left + w + 2.).min(SIDE as f32) as i32 {
            let (sx, sy) = ((x as f32 + 0.5 - left) / k - 0.5, (y as f32 + 0.5 - up) / k - 0.5 + top as f32);
            let across = at(sx - thick, sy).max(at(sx + thick, sy));
            let c = across.max(at(sx, sy - thick)).max(at(sx, sy + thick)) * 1.5;
            let p = &mut v[y as usize * SIDE + x as usize];
            *p = (*p).max(c.min(255.) as u8);
        }
    }
}
/// What it leaves on the paper: pressed harder on one side, thin in patches, with a few points where nothing took
pub(super) fn print(rubber: &[u8], seed: &mut u32) -> Vec<u16> {
    let mut next = || {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 24) as f32 / 255.
    };
    let (full, thin) = (rgb(206, 42, 44), rgb(232, 134, 118));
    const PATCH: usize = 9;
    const N: usize = SIDE / PATCH + 2;
    let patches: [f32; N * N] = core::array::from_fn(|_| next());
    let (lean, down) = (next() - 0.5, next() - 0.5);
    let mut ink = vec![0; SIDE * SIDE];
    for (i, (&c, out)) in rubber.iter().zip(&mut ink).enumerate() {
        if c < 60 {
            continue;
        }
        let (x, y) = (i % SIDE, i / SIDE);
        let (px, py) = (x / PATCH, y / PATCH);
        let (fx, fy) = ((x % PATCH) as f32 / PATCH as f32, (y % PATCH) as f32 / PATCH as f32);
        let g = |a: usize, b: usize| patches[b * N + a];
        let patch = (g(px, py) * (1. - fx) + g(px + 1, py) * fx) * (1. - fy)
            + (g(px, py + 1) * (1. - fx) + g(px + 1, py + 1) * fx) * fy;
        let press = 1.02 + (x as f32 / SIDE as f32 - 0.5) * lean * 0.5 + (y as f32 / SIDE as f32 - 0.5) * down * 0.5;
        let grain = next();
        let k = c as f32 / 255. * press - (0.55 - patch).max(0.) * 0.9 - (grain > 0.95) as u8 as f32 * 0.5;
        *out = match k {
            _ if k > 0.62 => full,
            _ if k > 0.32 => thin,
            _ => 0,
        };
    }
    ink
}
