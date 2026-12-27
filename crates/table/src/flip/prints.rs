// SPDX-License-Identifier: GPL-3.0-only
//! The drawings of the leaves that are seen, on the picture chip. Leaves that fly need theirs a moment before they are looked at, so
//! a dozen of them stay there, and at most one whole leaf goes over in one picture.
use super::{
    pad::{inks, is_dark, Pad, Piece, HIGH, PLANE, WIDE},
    turn::Print,
};
use alloc::{sync::Arc, vec::Vec};
use ft_draw::{Fill, Rgba, Tex, Upload};
use ft_drawer::flip::Packed;

const SLOTS: usize = 11;
pub const PIECE: Tex = Tex::page(SLOTS as u16);
/// The upper screen has softer ones of the leaves that lie there: the one on top, the one that was turned, and the next.
const SOFT: usize = 3;

#[derive(Default)]
struct Slot {
    /// What is in it. As long as it is held here no other leaf can have its place in memory.
    leaf: Option<Arc<Packed>>,
    made: bool,
    used: u32,
}
#[derive(Default)]
pub struct Prints {
    slots: [Slot; SLOTS],
    /// The one with the leaf that is drawn on
    open: Option<usize>,
    /// And which leaf of the pad that is
    at: usize,
    now: u32,
    /// The place behind the leaves is for what the scissors have cut out.
    piece: Slot,
    soft: [Slot; SOFT],
    /// The soft one with the leaf that is drawn on
    soft_open: Option<usize>,
}
/// Ink and paper: what is printed by `COLORS` of the file, black, red, blue and the ground
const COLORS: [[u32; 4]; 2] = [[0x1C1C22, 0xD62832, 0x285AD2, 0xFCFAF6], [0xF6F4EC, 0xF45858, 0x6CA4FA, 0x2C2A30]];
pub fn ink(i: u8, dark: bool) -> Rgba {
    Rgba::hex(COLORS[dark as usize][(i % 3) as usize])
}
/// A point for the chip: red, green, blue with 5 bits each, and whether it covers
fn point(c: u32, covers: bool) -> u16 {
    ((c >> 19 & 31) << 11 | (c >> 11 & 31) << 6 | (c >> 3 & 31) << 1) as u16 | covers as u16
}
/// Where the rows of a tile begin, and the pairs of points in a row, both in pairs
const ROWS: [usize; 8] = [0, 1, 4, 5, 16, 17, 20, 21];
const PAIRS: [usize; 4] = [0, 2, 8, 10];
// Only a new leaf merits scanning both planes. A pen stroke usually changes just a few tiles.
fn empty(bits: &[u8], part: [usize; 4]) -> bool {
    part == WHOLE && bits.as_chunks::<8>().0.iter().all(|b| *b == [0; 8])
}
/// Tiles of a part of a leaf, all sides multiples of 8. `row`: eight points from a place on, two and two, or `None` where all of
/// them are `blank`
#[inline(always)]
fn tiles(
    [x0, y0, x1, y1]: [usize; 4],
    blank: [u8; 4],
    empty: bool,
    row: impl Fn(usize, usize) -> Option<[[u8; 4]; 4]>,
) -> Vec<u8> {
    let bytes = (x1 - x0) * (y1 - y0) * 2;
    let mut out = Vec::new();
    if bytes == 0 || out.try_reserve_exact(bytes).is_err() {
        return out;
    }
    // Clear paper still carries its colour at filtered edges. Copy it in runs, then add only the ink.
    out.extend_from_slice(&blank);
    while out.len() < bytes {
        out.extend_from_within(..out.len().min(bytes - out.len()));
    }
    if empty {
        return out;
    }
    let places = (y0..y1).step_by(8).flat_map(|y| (x0 / 8..x1 / 8).map(move |x| (x, y)));
    for (tile, (x, y)) in out.as_chunks_mut::<128>().0.iter_mut().zip(places) {
        for (j, to) in ROWS.iter().enumerate() {
            let Some(eight) = row(x, y + j) else { continue };
            for (two, at) in eight.iter().zip(PAIRS) {
                tile[(to + at) * 4..][..4].copy_from_slice(two);
            }
        }
    }
    out
}
/// A leaf as it is drawn. The paper itself is clear, in its own colour, so that nothing dark comes into the edges of a line when it
/// is seen from the side. Two points at a time: while leaves fly this is done for every picture.
fn sharp(bits: &[u8], look: u8, part: [usize; 4]) -> Vec<u8> {
    let c = COLORS[is_dark(look) as usize];
    let [a, b] = inks(look).map(|i| point(c[(i % 3) as usize], true));
    let none = point(c[3], false);
    let one = |f: usize, r: usize| [none, b, a, a][(f & 1) << 1 | r & 1] as u32;
    let pairs: [[u8; 4]; 16] = core::array::from_fn(|i| (one(i, i >> 2) | one(i >> 1, i >> 3) << 16).to_le_bytes());
    let Some((front, back)) = bits.split_at_checked(PLANE) else { return Vec::new() };
    tiles(part, pairs[0], empty(bits, part), |x, y| {
        let i = y * 32 + x;
        let (f, r) = (front[i] as usize, back[i] as usize);
        (f | r != 0).then(|| core::array::from_fn(|k| pairs[f >> (2 * k) & 3 | (r >> (2 * k) & 3) << 2]))
    })
}
/// The same for eyes that see it smaller and askew: every point is the mean of itself and its neighbours to the right and below.
/// In a ground of dots they are all alike then, and there is nothing left that could swim against the points of the screen.
fn soft(bits: &[u8], look: u8, part: [usize; 4]) -> Vec<u8> {
    let c = COLORS[is_dark(look) as usize];
    let [a, b] = inks(look).map(|i| c[(i % 3) as usize]);
    // four points of the front layer, four of the other: two of this row, two of the next
    let mean: [u16; 256] = core::array::from_fn(|i| {
        let four = [0, 1, 2, 3].map(|k| match (i >> k & 1, i >> (k + 4) & 1) {
            (1, _) => a,
            (_, 1) => b,
            _ => c[3],
        });
        let part = |shift: u32| ((four.iter().map(|v| v >> shift & 255).sum::<u32>() + 2) / 4) << shift;
        point(part(16) | part(8) | part(0), i != 0)
    });
    let Some((front, back)) = bits.split_at_checked(PLANE) else { return Vec::new() };
    let blank = mean[0] as u32;
    tiles(part, (blank | blank << 16).to_le_bytes(), empty(bits, part), |x, y| {
        // nine points of a row; the last ones are their own neighbours
        let nine = |p: &[u8], y: usize| {
            let v = p[y * 32 + x] as usize;
            v | (if x < 31 { p[y * 32 + x + 1] as usize & 1 } else { v >> 7 }) << 8
        };
        let under = (y + 1).min(HIGH - 1);
        let [f, g, r, s] = [nine(front, y), nine(front, under), nine(back, y), nine(back, under)];
        let at = |k: usize| f >> k & 3 | (g >> k & 3) << 2 | (r >> k & 3) << 4 | (s >> k & 3) << 6;
        let two = |k: usize| (mean[at(k)] as u32 | (mean[at(k + 1)] as u32) << 16).to_le_bytes();
        (f | g | r | s != 0).then(|| core::array::from_fn(|k| two(2 * k)))
    })
}
fn page(i: usize) -> Tex {
    Tex::page(i as u16)
}
const WHOLE: [usize; 4] = [0, 0, WIDE, HIGH];
/// The slot a leaf is in
fn find(slots: &[Slot], l: &Arc<Packed>) -> Option<usize> {
    slots.iter().position(|s| s.leaf.as_ref().is_some_and(|k| Arc::ptr_eq(k, l)))
}
/// `part` of a leaf goes over to its page.
fn send(s: &mut Slot, tex: Tex, [x0, y0, x1, y1]: [usize; 4], tiles: Vec<u8>, out: &mut Vec<Upload>) {
    if !core::mem::replace(&mut s.made, true) {
        out.push(Upload { tex, what: Fill::Make { w: 256, h: 256, clear: true, smooth: true } });
    }
    if !tiles.is_empty() {
        let [x, y, w, h] = [x0, y0, x1 - x0, y1 - y0].map(|v| v as u16);
        out.push(Upload { tex, what: Fill::Part { x, y, w, h, tiles } });
    }
}
impl Prints {
    fn find(&self, l: &Arc<Packed>) -> Option<usize> {
        find(&self.slots, l)
    }
    /// The drawing for the upper screen: the soft one, or as long as it is not there the other
    pub fn get_soft(&self, p: &Pad, i: usize) -> Print {
        let there = || p.leaf(i).filter(|_| i != p.at() || !p.is_begun()).and_then(|l| find(&self.soft, l));
        match self.soft_open.filter(|_| i == p.at() && self.at == i).or_else(there) {
            // a point of it lies between four of the leaf
            Some(k) => Print { tex: Some(page(SLOTS + 1 + k)), off: 0.5, ..self.get(p, i) },
            None => self.get(p, i),
        }
    }
    /// The drawing of a leaf, if there is one and it is here
    pub fn get(&self, p: &Pad, i: usize) -> Print {
        let (slot, look) = if i == p.at() {
            // a leaf that has just come on top is still where it was when it flew
            let there = || p.leaf(i).filter(|_| !p.is_begun()).and_then(|l| self.find(l));
            (self.open.filter(|_| self.at == i).or_else(there), p.look())
        } else {
            p.leaf(i).map_or((None, p.look()), |l| (self.find(l), l.look))
        };
        Print { tex: slot.map(page), black: is_dark(look), off: 0.0 }
    }
    /// The one that was needed longest ago
    fn oldest(&self) -> usize {
        let all = self.slots.iter().enumerate().filter(|(i, _)| self.open != Some(*i));
        all.min_by_key(|(_, s)| s.used).map_or(0, |(i, _)| i)
    }
    fn fill(&mut self, i: usize, bits: &[u8], look: u8, part: [usize; 4], out: &mut Vec<Upload>) {
        send(&mut self.slots[i], page(i), part, sharp(bits, look, part), out);
    }
    /// `seen`: the leaves that are looked at, the most important one first. True while more of them wait for the next picture.
    /// `lying`: those of them that lie on the upper screen, and the one that will
    pub fn uploads(
        &mut self,
        p: &mut Pad,
        seen: impl Iterator<Item = usize>,
        lying: [Option<usize>; SOFT],
        out: &mut Vec<Upload>,
    ) -> bool {
        self.now += 1;
        let news = p.fresh();
        let (mut sent, open, was) = (false, self.open, self.at);
        if self.open.is_none() || self.at != p.at() || news.is_some() {
            let known = p.leaf(p.at()).filter(|_| !p.is_begun()).and_then(|l| self.find(l));
            let part = news.unwrap_or(WHOLE);
            let whole = part == WHOLE;
            match known {
                Some(i) => self.open = Some(i),
                None => {
                    if self.open.is_none() || self.at != p.at() || whole {
                        self.open = None;
                        self.open = Some(self.oldest());
                    }
                    let i = self.open.unwrap_or(0);
                    let part = if whole || self.at != p.at() {
                        WHOLE
                    } else {
                        [part[0] & !7, part[1] & !7, (part[2] + 7) & !7, (part[3] + 7) & !7]
                    };
                    sent = part == WHOLE;
                    self.slots[i].leaf = None;
                    self.fill(i, p.open(), p.look(), part, out);
                }
            }
            self.at = p.at();
        }
        if let Some(i) = self.open {
            self.slots[i].used = self.now;
            if !p.is_begun() {
                self.slots[i].leaf = p.leaf(p.at()).cloned();
            }
        }
        let mut more = self.open != open;
        for i in seen.filter(|&i| i != p.at()) {
            let Some(l) = p.leaf(i).filter(|l| !l.is_blank()) else { continue };
            if let Some(i) = self.find(l) {
                self.slots[i].used = self.now;
            } else if sent {
                more = true;
            } else if let Ok(f) = l.open() {
                let slot = self.oldest();
                self.slots[slot].leaf = Some(l.clone());
                self.slots[slot].used = self.now;
                self.fill(slot, &f.bits, f.look, WHOLE, out);
                sent = true;
            }
        }
        more | self.soften(p, news, was, lying, sent, out)
    }
    /// The soft ones, when no other leaf goes over. `was`: the leaf that was drawn on until now
    fn soften(
        &mut self,
        p: &Pad,
        news: Option<[usize; 4]>,
        was: usize,
        lying: [Option<usize>; SOFT],
        mut sent: bool,
        out: &mut Vec<Upload>,
    ) -> bool {
        if was != p.at() || news == Some(WHOLE) {
            self.soft_open = None;
        }
        if let Some(k) = self.soft_open {
            if let Some([x0, y0, x1, y1]) = news {
                // a point changes the one before it as well
                let up = |v: usize| (v + 7) & !7;
                let part = [x0.saturating_sub(1) & !7, y0.saturating_sub(1) & !7, up(x1), up(y1)];
                send(&mut self.soft[k], page(SLOTS + 1 + k), part, soft(p.open(), p.look(), part), out);
            }
            self.soft[k].leaf = p.leaf(p.at()).filter(|_| !p.is_begun()).cloned();
        }
        let mut more = false;
        for i in lying.into_iter().flatten() {
            let open = i == p.at();
            let leaf = p.leaf(i).filter(|_| !open || !p.is_begun());
            let there = self.soft_open.filter(|_| open).or_else(|| find(&self.soft, leaf?));
            if let Some(k) = there {
                self.soft[k].used = self.now;
            } else if sent {
                more = true;
                continue;
            } else if open || leaf.is_some_and(|l| !l.is_blank()) {
                let own = if open { None } else { leaf.and_then(|l| l.open().ok()) };
                let (bits, look) = own.as_ref().map_or((p.open(), p.look()), |f| (&f.bits, f.look));
                let k = (0..SOFT).min_by_key(|&k| self.soft[k].used).unwrap_or(0);
                if self.soft_open == Some(k) {
                    self.soft_open = None;
                }
                send(&mut self.soft[k], page(SLOTS + 1 + k), WHOLE, soft(bits, look, WHOLE), out);
                (self.soft[k].leaf, self.soft[k].used) = (leaf.cloned(), self.now);
                sent = true;
                if open {
                    self.soft_open = Some(k);
                }
                more = true;
                continue;
            }
            if open {
                self.soft_open = there;
            }
        }
        more
    }
    /// What was cut out of a leaf, on a sheet of its own
    pub fn cut_out(&mut self, p: &Piece, look: u8, out: &mut Vec<Upload>) {
        let tiles = sharp(&p.planes(), look, WHOLE);
        if tiles.is_empty() {
            return;
        }
        if !core::mem::replace(&mut self.piece.made, true) {
            out.push(Upload { tex: PIECE, what: Fill::Make { w: 256, h: 256, clear: true, smooth: false } });
        }
        let (w, h) = (WIDE as u16, HIGH as u16);
        out.push(Upload { tex: PIECE, what: Fill::Part { x: 0, y: 0, w, h, tiles } });
    }
    /// The page goes: gives the pictures back.
    pub fn leave(&mut self, out: &mut Vec<Upload>) {
        for (i, s) in self.slots.iter_mut().chain([&mut self.piece]).chain(&mut self.soft).enumerate() {
            s.leaf = None;
            if core::mem::take(&mut s.made) {
                out.push(Upload { tex: page(i), what: Fill::Drop });
            }
        }
        (self.open, self.soft_open) = (None, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blank_paper_skips_every_row_but_keeps_its_colour() {
        let bits = alloc::vec![0; 2 * PLANE];
        for look in [0, 16] {
            let colour = point(COLORS[is_dark(look) as usize][3], false).to_le_bytes();
            let pair = [colour[0], colour[1], colour[0], colour[1]];
            let paper = tiles(WHOLE, pair, empty(&bits, WHOLE), |_, _| panic!("examined a blank row"));
            assert_eq!(paper.len(), WIDE * HIGH * 2);
            assert!(paper.chunks_exact(2).all(|p| p == colour));
            assert!(sharp(&bits, look, WHOLE) == paper);
            assert!(soft(&bits, look, WHOLE) == paper);
        }
    }
    /// The quick way over whole bytes gives what the slow one for single points gives.
    #[test]
    fn tiles_as_everybody_makes_them() {
        let mut rng = 9u32;
        let bits: Vec<u8> = (0..2 * PLANE)
            .map(|_| {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                (rng >> 20) as u8 & (rng >> 11) as u8
            })
            .collect();
        for look in [super::super::pad::LOOK, 1 | 2 << 2 | 16] {
            let c = COLORS[is_dark(look) as usize];
            let want = ft_draw::tiled(64, 48, |x, y| {
                let (i, k) = ((y + 40) * 32 + (x + 16) / 8, x % 8);
                match (bits[i] >> k & 1, bits[i + PLANE] >> k & 1) {
                    (1, _) => point(c[(look & 3) as usize], true),
                    (_, 1) => point(c[(look >> 2 & 3) as usize], true),
                    _ => point(c[3], false),
                }
            });
            assert!(sharp(&bits, look, [16, 40, 80, 88]) == want);
        }
    }
    /// A ground of dots becomes one even colour, half way to the paper or a quarter of it.
    #[test]
    fn dots_do_not_swim() {
        for (rows, part) in [([0x55, 0xAA, 0x55, 0xAA], 2), ([0x55, 0, 0xAA, 0], 1)] {
            let mut bits = alloc::vec![0; 2 * PLANE];
            for (y, row) in bits[..PLANE].chunks_mut(32).enumerate() {
                row.fill(rows[y % 4]);
            }
            let all = soft(&bits, super::super::pad::LOOK, WHOLE);
            // not the last points: they have no neighbours
            let one = [all[0], all[1]];
            let tile = |x: usize, y: usize| &all[(y * WIDE / 8 + x) * 128..][..128];
            assert!((0..WIDE / 8 - 1).all(|x| tile(x, 3).as_chunks::<2>().0.iter().all(|p| *p == one)));
            let green = (u16::from_le_bytes(one) >> 6 & 31) as u32;
            let [ink, paper] = [COLORS[0][0], COLORS[0][3]].map(|c| c >> 11 & 31);
            assert!(green.abs_diff((paper * (4 - part) + ink * part) / 4) <= 1, "{green}");
        }
    }
}
