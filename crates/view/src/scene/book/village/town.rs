// SPDX-License-Identifier: MIT
//! How the music looks, on another page of the same book: a town whose houses are as high as their bands are loud, with a red
//! stitch where each was highest a moment ago. The two channels are wires between two poles; on each pole a flag stands as high
//! as that side is loud.
use super::{Fold, Stage, Village, BEYOND, INK, PRINTS, SHADE};
use crate::art::book::*;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Tex, Type};

const TOWERS: [&Sprite; 5] = [&TOWER_0, &TOWER_1, &TOWER_2, &TOWER_3, &TOWER_4];
/// Where the houses come up behind the road
const STREET: f32 = 198.0;
/// A house without a sound still shows its roof
const LOW: f32 = 14.0;
/// Middles of the wires, and how far a wave goes to both sides
const WIRES: [f32; 2] = [48.0, 78.0];
const SWING: f32 = 13.0;

impl Village {
    #[allow(clippy::too_many_arguments)]
    pub fn town(
        &self,
        l: &mut List,
        t: &mut Type,
        at: Rect,
        waves: [&[u8]; 2],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        self.behind(l);
        let print = &PRINTS[self.page.weather];
        let mut s = Stage { l, tilt: self.lean() };
        let high = |v: u8| LOW + libm::roundf(v as f32 * (88.0 / 255.0));
        let left = |i: usize| at.x + 24.0 + 14.0 * i as f32;
        for (i, v) in bands.iter().enumerate() {
            let h = high(*v);
            // Twice as far each time: no two neighbours are alike
            let part = Sprite { h: h as u16, ..*TOWERS[i * 2 % 5] };
            s.stand(&part, left(i), STREET - h, STREET, Fold::STANDS, print.tint, 4.0);
        }
        for (i, v) in peaks.iter().enumerate().filter(|(_, v)| **v > 0) {
            s.stand(&STITCH_PAST, left(i) + 4.0, STREET - high(*v) - 5.0, STREET, Fold::STANDS, Rgba::WHITE, 4.0);
        }
        // Room for a flag at the right of each
        let poles = [at.x, at.x + at.w - 9.0];
        for (y, wave) in WIRES.iter().zip(waves) {
            // Its shadow on the sky, then the wire
            wire(s.l, poles, y + 3.0, wave, SHADE.fade(0.2), 9.0);
            wire(s.l, poles, *y, wave, INK, 5.0);
        }
        for (x, level) in poles.iter().zip(levels) {
            let mut y = 32.0;
            while y < STREET {
                let h = (STREET - y).min(POST.h as f32);
                s.stand(&Sprite { h: h as u16, ..POST }, x - 6.0, y, STREET, Fold::STANDS, print.tint, 3.0);
                y += h;
            }
            let y = STREET - 22.0 - libm::roundf(level as f32 * (76.0 / 255.0));
            s.l.nine(&FLAG, Rect::new(x + 3.0 + s.shift(2.0), y, 20.0, 17.0), Rgba::WHITE, 2.0);
        }
        s.stand(print.road, -BEYOND, 193.0, 222.0, Fold::STANDS, print.tint, 1.0);
        for x in [-BEYOND, super::SPINE] {
            s.stand(print.grass, x, 206.0, 224.0, Fold::STANDS, print.tint, -2.0);
        }
        l.sprite(&STRIP, -BEYOND, 216.0, Rgba::WHITE, 0.0);
        for (y, name) in WIRES.iter().zip(["L", "R"]) {
            let r = Rect::new(poles[0] - 7.0, y - 8.0, 14.0, 15.0);
            l.nine(&CARD, Rect::new(r.x - 2.0, r.y - 2.0, r.w + 6.0, r.h + 7.0), super::CREAM, 1.0);
            t.label(l, Font::Body, r, Align::Middle, INK, name);
        }
    }
}
/// A thread through the points of a wave, 128 being its rest
fn wire(l: &mut List, [from, to]: [f32; 2], y: f32, wave: &[u8], c: Rgba, z: f32) {
    let step = (to - from) / wave.len().saturating_sub(1).max(1) as f32;
    let point = |v: u8| y + (128.0 - v as f32) * (SWING / 128.0);
    for (i, pair) in wave.windows(2).enumerate() {
        let (a, b) = (point(pair[0]), point(pair[1]));
        let x = from + step * i as f32;
        // Steep pieces are cut across, so they need more height to look as thick
        let half = 0.75 + (b - a).abs() * 0.12;
        let at = [(x, a - half), (x + step, b - half), (x, a + half), (x + step, b + half)];
        l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], [c; 4], [z; 4]);
    }
}
