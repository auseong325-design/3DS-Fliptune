// SPDX-License-Identifier: MIT
//! The album shelf in the silver player's black glass. Only the seven sleeves
//! near the selection are drawn. Artwork stays in the player's cover cache.
use super::{a, bar, Align, Blend, Face, Font, List, Pen, Rect, Rgba, PALE};
use crate::model::Shelf;
use alloc::string::String;
use core::fmt::Write;

const BLACK: Rgba = Rgba::hex(0);
const SIDE: f32 = 144.;
const MID: f32 = 104.;

#[derive(Default)]
pub(super) struct Gallery {
    front: Option<u32>,
    // Keep the fractional displacement separate from the index even for large libraries.
    offset: f32,
    note: String,
    metadata: Option<(u16, u32, i32, bool)>,
}
impl Gallery {
    fn follow(&mut self, index: u32, dt: f32, still: bool) {
        let delta = index as i32 - self.front.replace(index).unwrap_or(index) as i32;
        let rest = self.offset - delta as f32;
        self.offset = if still || rest.abs() > 3.5 || dt <= 0. {
            0.
        } else {
            let step = rest * libm::expf(-19. * dt);
            if step.abs() < 0.003 {
                0.
            } else {
                step
            }
        };
    }

    pub(super) fn draw(&mut self, p: &mut Pen, index: u32) -> bool {
        let (m, t, l) = (p.m.model, &mut *p.letters, &mut *p.list);
        bar(l, Rect::new(-8., 24., 416., 216.), BLACK);
        let Some(selected) = m.album(index) else {
            self.front = None;
            self.offset = 0.;
            return false;
        };
        self.follow(index, p.m.dt, p.m.still());
        let near = libm::roundf(self.offset) as i32;
        let count = m.rows(Shelf::Albums);
        for d in [-3, 3, -2, 2, -1, 1, 0] {
            let k = d + near;
            let Some(id) = index.checked_add_signed(k).filter(|&i| i < count) else { continue };
            if let Some(album) = m.album(id) {
                sleeve(l, album.cover.into(), k as f32 - self.offset);
            }
        }
        // Lettering stays fixed above the reflections. Reuse the translated
        // song count until the language, year or number of songs changes.
        let key = (selected.year, selected.songs, m.language(), selected.artist.is_empty());
        if self.metadata != Some(key) {
            self.metadata = Some(key);
            self.note.clear();
            if !selected.artist.is_empty() {
                self.note.push_str(" · ");
            }
            if selected.year != 0 {
                let _ = write!(self.note, "{} · ", selected.year);
            }
            self.note.push_str(&p.words.songs(selected.songs));
        }
        let sub = Font::Body;
        let suffix = t.width(sub, &self.note).min(356) as f32;
        let artist = (t.width(sub, selected.artist) as f32).min(364. - suffix);
        let left = libm::roundf(200. - (artist + suffix) * 0.5);
        for (y, ink) in [(1., BLACK), (0., PALE)] {
            t.label(l, Font::Title, Rect::new(12., 178. + y, 376., 20.), Align::Middle, ink, selected.name);
            t.label(l, sub, Rect::new(left, 198. + y, artist, 18.), Align::Left, ink, selected.artist);
            t.label(l, sub, Rect::new(left + artist, 198. + y, suffix, 18.), Align::Left, ink, &self.note);
        }
        rail(l, index, self.offset, count);
        self.offset != 0.
    }
}

fn sleeve(l: &mut List, face: Face, distance: f32) {
    let d = distance.abs();
    let turn = d.min(1.);
    let sign = distance.signum();
    let cx = 200. + sign * (112. * turn + (d - 1.).max(0.) * 22.);
    let width = SIDE - 66. * turn;
    // The outside edge is closer to the eye. Project short vertical strips
    // to keep foreshortening on the small display without another mesh.
    let height = SIDE - 30. * turn;
    let slant = 0.185 * distance.clamp(-1., 1.);
    let scale = (1. - 0.165 * d.min(3.)) * (3.5 - d).clamp(0., 1.);
    let gray = (255. * scale) as u8;
    let color = Rgba([gray, gray, gray, 255]);
    let (tex, uv) = face.whole().unwrap_or((a::SLEEVE.tex, ft_draw::texels(&a::SLEEVE)));
    let edge = |x: f32| {
        let tilt = slant * (2. * x - 1.);
        let h = height * (1. + tilt) * 0.5;
        let z = 2.9 * turn - 9. * tilt + 0.6 * (d - 1.).max(0.);
        let u = x * (1. + slant) / (1. + tilt);
        (cx + width * (x - 0.5), h, z, uv[0].0 + u * (uv[1].0 - uv[0].0))
    };
    let strips = if d < 0.001 { 1 } else { 4 };
    let mut previous = edge(0.);
    for k in 1..=strips {
        let (x0, h0, z0, u0) = previous;
        let (x1, h1, z1, u1) = edge(k as f32 / strips as f32);
        let (y0, y1) = (MID + h0, MID + h1);
        let (v, w) = (uv[0].1, uv[2].1);
        let depth = [z0, z1, z0, z1];
        l.quad(
            tex,
            Blend::Alpha,
            [(x0, MID - h0), (x1, MID - h1), (x0, y0), (x1, y1)],
            [(u0, v), (u1, v), (u0, w), (u1, w)],
            [color; 4],
            depth,
        );
        let top = color.fade(0.38);
        let dark = color.fade(0.);
        let bottom = w + (v - w) * 0.31;
        l.quad(
            tex,
            Blend::Alpha,
            [(x0, y0), (x1, y1), (x0, y0 + h0 * 0.62), (x1, y1 + h1 * 0.62)],
            [(u0, w), (u1, w), (u0, bottom), (u1, bottom)],
            [top, top, dark, dark],
            depth,
        );
        previous = (x1, h1, z1, u1);
    }
}

fn rail(l: &mut List, index: u32, offset: f32, count: u32) {
    let segment = |l: &mut List, x: f32, width: f32, top: u32, base: u32| {
        for (inset, y, height) in [(0., 224., 5.), (1., 223., 7.), (2., 222., 9.)] {
            l.shade(Rect::new(x + inset, y, width - 2. * inset, height), Rgba::hex(top), Rgba::hex(base), 0.);
        }
    };
    segment(l, 39., 322., 0x727477, 0x4B4C50);
    segment(l, 40., 320., 0x0B0B0D, 0x292A2B);
    for (x, sign, on) in [(47., 1., index > 0), (352., -1., index + 1 < count)] {
        let ink = if on { PALE } else { Rgba::hex(0x696B6D) };
        for i in -2i32..=2 {
            bar(l, Rect::new(x + sign * (i.abs() as f32 - 1.), 226. + i as f32, 1., 1.), ink);
        }
    }
    let size = (296. / count.max(1) as f32).clamp(24., 84.);
    let ratio = if count <= 1 { 0.5 } else { ((index as f32 + offset) / (count - 1) as f32).clamp(0., 1.) };
    segment(l, 52. + libm::roundf((296. - size) * ratio), size, 0xE7E7E7, 0x646668);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_lands_on_both_ends_and_does_not_drift_at_large_indices() {
        let mut g = Gallery::default();
        for i in [0, 1_000_000, 100] {
            g.follow(i, 0.016, false);
            assert_eq!(g.offset, 0.);
            g.follow(i + 1, 0.016, false);
            assert!((-1.0..0.).contains(&g.offset));
            g.follow(i, 0.016, false);
            assert!(g.offset > 0.);
            for _ in 0..30 {
                g.follow(i, 0.016, false);
            }
            assert_eq!(g.offset, 0.);
            g.follow(i + 1, 0.016, true);
            assert_eq!(g.offset, 0.);
        }
    }
}
