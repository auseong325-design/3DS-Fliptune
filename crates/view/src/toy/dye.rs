// SPDX-License-Identifier: MIT
//! What the rainbow spring is dyed with: the colours of a song, led once round in a ring. They come out of its cover, or where it
//! has none out of its number. The dye runs down from the upper end, turn by turn.
use crate::model::Now;
use alloc::{vec, vec::Vec};
use ft_draw::{Fill, Tex, Upload};

const SIDE: usize = 64;
const STOPS: usize = 16;
/// Seconds: so long the cover of a new song may be on its way
const LATE: f32 = 1.0;
/// Two pictures: one that is worn while the other one runs down over it
const PAGES: [Tex; 2] = [Tex::page(0), Tex::page(1)];

type Colour = [f32; 3];
fn span(c: &Colour) -> (f32, f32) {
    (c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2]))
}
/// 0 to 6, red at both ends
fn hue(c: &Colour) -> f32 {
    let ((lo, hi), [r, g, b]) = (span(c), *c);
    let d = hi - lo;
    let h = if d < 0.05 {
        0.0
    } else if hi == r {
        (g - b) / d
    } else if hi == g {
        2.0 + (b - r) / d
    } else {
        4.0 + (r - g) / d
    };
    if h < 0.0 {
        h + 6.0
    } else {
        h
    }
}
/// Sixteen fields of a picture of 256 x 256 points, RGB565 in tiles, in the order of the rainbow
fn fields(picture: &[u8]) -> [Colour; STOPS] {
    let mut all: [Colour; STOPS] = core::array::from_fn(|i| {
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for k in 0..64 {
            // two points of each tile are enough
            let tile = (i / 4 * 8 + k / 8) * 32 + i % 4 * 8 + k % 8;
            for at in [tile * 128, tile * 128 + 96] {
                let p = picture.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
                let c = [(p >> 11) as f32 / 31.0, (p >> 5 & 63) as f32 / 63.0, (p & 31) as f32 / 31.0];
                let (lo, hi) = span(&c);
                // what is colourful counts more than what is grey
                let w = 0.002 + (hi - lo) * (hi - lo);
                (0..3).for_each(|k| sum[k] += c[k] * w);
                n += w;
            }
        }
        // plastic is brighter than a photograph, and has more colour
        let c = sum.map(|v| v / n);
        let up = (0.90 / span(&c).1.max(0.19)).max(1.0);
        let grey = (c[0] + c[1] + c[2]) / 3.0;
        c.map(|v| ((grey + (v - grey) * 1.7) * up).clamp(0.05, 0.96))
    });
    all.sort_unstable_by(|a, b| hue(a).total_cmp(&hue(b)));
    all
}
/// A song without a cover: neighbours among the colours that the spring itself has, and each song others
fn numbered(id: u32) -> [Colour; STOPS] {
    const OWN: [[u8; 3]; 10] = [
        [92, 96, 186],
        [58, 116, 196],
        [60, 166, 200],
        [58, 164, 128],
        [142, 190, 80],
        [244, 206, 74],
        [238, 146, 54],
        [222, 78, 58],
        [220, 88, 130],
        [164, 102, 190],
    ];
    let first = (id.wrapping_mul(0x9E37_79B9) >> 16) as usize % 40;
    core::array::from_fn(|i| {
        let (k, w) = ((first + i) / 4 % 10, (first + i) as f32 % 4.0 / 4.0);
        [0, 1, 2].map(|n| (OWN[k][n] as f32 * (1.0 - w) + OWN[(k + 1) % 10][n] as f32 * w) / 255.0)
    })
}
/// 0 to 1 once round from the right over the top, to a thousandth. There are thousands of them, and `atan2f` is slow
fn way_round(x: f32, y: f32) -> f32 {
    let (a, b) = (libm::fabsf(x), libm::fabsf(y));
    let q = a.min(b) / a.max(b).max(1e-6);
    let eighth = q * (0.1685 - 0.0435 * q);
    let quarter = if b > a { 0.25 - eighth } else { eighth };
    let half = if x < 0.0 { 0.5 - quarter } else { quarter };
    if y < 0.0 {
        1.0 - half
    } else {
        half
    }
}
/// The ring as if pressed flat, as in art/spring/make.py: RGB565 in tiles
fn ring(c: [Colour; STOPS]) -> Vec<u8> {
    // there and back, so that it closes without a seam
    let c: [Colour; STOPS] = core::array::from_fn(|i| c[if i < STOPS / 2 { i * 2 } else { 2 * STOPS - 1 - i * 2 }]);
    let mut out = vec![0; SIDE * SIDE * 2];
    for (i, p) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let (tile, z) = (i / 64, i % 64);
        let part = |from: usize| (z >> from & 1) | (z >> (from + 2) & 1) << 1 | (z >> (from + 4) & 1) << 2;
        let at = |tile: usize, part: usize| ((tile * 8 + part) as f32 + 0.5) * 2.0 / SIDE as f32 - 1.0;
        let (x, y) = (at(tile % (SIDE / 8), part(0)), -at(tile / (SIDE / 8), part(1)));
        // of the hole and the corners only the brim is ever seen
        let r = x * x + y * y;
        if !(0.2..1.15).contains(&r) {
            continue;
        }
        let round = way_round(x, y) * STOPS as f32;
        let (k, w) = (round as usize % STOPS, round % 1.0);
        // its two edges are rubbed pale
        let near = |q: f32| (1.0 - libm::fabsf(r - q * q) / (0.06 * q)).max(0.0);
        let pale = 0.13 * near(0.55).max(near(0.75));
        let v = [0, 1, 2].map(|n| {
            let v = c[k][n] * (1.0 - w) + c[(k + 1) % STOPS][n] * w;
            v + ([0.98, 0.94, 0.89][n] - v) * pale
        });
        let v = ((v[0] * 31.0 + 0.5) as u16 & 31) << 11
            | ((v[1] * 63.0 + 0.5) as u16 & 63) << 5
            | (v[2] * 31.0 + 0.5) as u16 & 31;
        *p = v.to_le_bytes();
    }
    out
}

/// Which picture each turn wears
pub struct Dye {
    /// 0: the rainbow it came with, 1 and 2: `PAGES`
    worn: usize,
    next: usize,
    /// So many turns wear the next one
    ran: usize,
    /// Whose colours the next one has, and whether they are those of its cover
    of: Option<(u32, bool)>,
    song: u32,
    /// Seconds that this song has been without a cover
    late: f32,
    begun: bool,
    made: bool,
    fresh: Option<Vec<u8>>,
}
impl Default for Dye {
    fn default() -> Dye {
        Dye { worn: 0, next: 0, ran: DONE, of: None, song: 0, late: 0.0, begun: false, made: false, fresh: None }
    }
}
const DONE: usize = super::spring::COILS;
impl Dye {
    pub fn feed(&mut self, dyed: bool, now: &Now, picture: Option<&[u8]>, dt: f32) {
        let picture = picture.filter(|_| now.cover);
        self.late = if picture.is_some() || now.id != self.song { 0.0 } else { self.late + dt };
        self.song = now.id;
        let begun = core::mem::replace(&mut self.begun, true);
        let want = dyed.then_some((now.id, picture.is_some()));
        // one colour after the other; and a cover that went away again was there
        if self.runs() || want == self.of || self.of == Some((now.id, true)) && dyed {
            return;
        }
        if want.is_some() {
            if picture.is_none() && self.late < LATE {
                return;
            }
            self.next = if self.worn == 1 { 2 } else { 1 };
            self.fresh = Some(ring(picture.map_or_else(|| numbered(now.id), fields)));
        } else {
            self.next = 0;
        }
        self.of = want;
        // what was dyed before it was put away comes out of the drawer like that
        self.ran = if begun { 0 } else { DONE };
        self.worn = if begun { self.worn } else { self.next };
    }
    pub fn runs(&self) -> bool {
        self.ran < DONE
    }
    /// By one step of 1/60 s. True while it runs
    pub fn step(&mut self) -> bool {
        let runs = self.runs();
        if runs {
            self.ran += 1;
            if self.ran == DONE {
                self.worn = self.next;
            }
        }
        runs
    }
    /// What the turn wears that is the `i`th from above
    pub fn skin(&self, i: usize, own: Tex) -> Tex {
        match if i < self.ran { self.next } else { self.worn } {
            0 => own,
            k => PAGES[k - 1],
        }
    }
    pub fn uploads(&mut self, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            if self.made {
                out.extend(PAGES.map(|tex| Upload { tex, what: Fill::Drop }));
            }
            *self = Dye::default();
            return;
        }
        let Some(tiles) = self.fresh.take() else { return };
        let side = SIDE as u16;
        if !core::mem::replace(&mut self.made, true) {
            let what = || Fill::Make { w: side, h: side, clear: false, smooth: true };
            out.extend(PAGES.map(|tex| Upload { tex, what: what() }));
        }
        let what = Fill::Part { x: 0, y: 0, w: side, h: side, tiles };
        out.push(Upload { tex: PAGES[self.next.max(1) - 1], what });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWN: Tex = Tex(999);
    fn now(id: u32, cover: bool) -> Now<'static> {
        Now { id, cover, ..Now::default() }
    }
    /// Runs until it stands still: how many turns wear something new in each step, and what was sent to the chip
    fn run(d: &mut Dye, dyed: bool, now: &Now, picture: Option<&[u8]>) -> (Vec<usize>, Vec<Upload>) {
        let (mut all, mut out) = (Vec::new(), Vec::new());
        for _ in 0..200 {
            let was: [Tex; DONE] = core::array::from_fn(|i| d.skin(i, OWN));
            d.feed(dyed, now, picture, 1.0 / 60.0);
            d.uploads(false, &mut out);
            d.step();
            all.push((0..DONE).filter(|&i| d.skin(i, OWN) != was[i]).count());
        }
        assert!(!d.runs());
        (all, out)
    }
    #[test]
    fn it_runs_down_turn_by_turn_and_only_when_something_changes() {
        let (red, mut d) = (vec![0u8; 131_072], Dye::default());
        assert_eq!(run(&mut d, false, &now(1, true), Some(&red)).1.len(), 0);
        for (dyed, song, cover, pictures) in
            [(true, 1, true, 3), (true, 1, true, 0), (true, 2, true, 1), (true, 3, false, 1), (false, 3, false, 0)]
        {
            let (all, out) = run(&mut d, dyed, &now(song, cover), cover.then_some(&red[..]));
            let runs = song != 1 || pictures > 0;
            assert_eq!(out.len(), pictures, "song {song}");
            assert_eq!(all.iter().sum::<usize>(), if runs { DONE } else { 0 }, "song {song}");
            assert!(all.iter().all(|&n| n < 2));
        }
        assert_eq!(d.skin(0, OWN), OWN);
    }
    #[test]
    fn a_cover_that_comes_late_or_goes_away_does_not_dye_twice() {
        let (cover, mut d) = (vec![90u8; 131_072], Dye::default());
        run(&mut d, true, &now(1, true), Some(&cover));
        assert_eq!(run(&mut d, true, &now(1, false), None).1.len(), 0);
        for _ in 0..30 {
            d.feed(true, &now(2, false), None, 1.0 / 60.0);
            assert!(!d.step());
        }
        assert_eq!(run(&mut d, true, &now(2, true), Some(&cover)).1.len(), 1);
    }
    #[test]
    fn the_way_round_is_nearly_the_angle() {
        for i in 0..1000 {
            let a = i as f32 / 1000.0;
            let (y, x) = libm::sincosf(a * core::f32::consts::TAU);
            let off = libm::fabsf(way_round(x * 0.7, y * 0.7) - a);
            assert!(off.min(1.0 - off) < 0.001, "{a}: {off}");
        }
    }
    #[test]
    fn it_leaves_nothing_behind() {
        let (mut d, mut out) = (Dye::default(), Vec::new());
        d.uploads(true, &mut out);
        assert!(out.is_empty());
        run(&mut d, true, &now(7, false), None);
        d.uploads(true, &mut out);
        assert_eq!(out.len(), 2);
    }
    #[test]
    fn a_picture_that_is_cut_off_and_every_number_give_colours() {
        assert_eq!(ring(fields(&[7; 5])).len(), SIDE * SIDE * 2);
        for id in [0, 1, u32::MAX] {
            assert!(numbered(id).iter().flatten().all(|v| (0.0..=1.0).contains(v)));
        }
        assert_ne!(ring(numbered(1)), ring(numbered(2)));
    }
}
