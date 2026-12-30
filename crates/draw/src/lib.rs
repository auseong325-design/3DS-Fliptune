// SPDX-License-Identifier: MIT
//! Pictures as lists of triangles. The console's picture chip draws them (`app/csrc/gfx.c`), and `tools/soft` draws the very
//! same lists into files on a PC, so what a PC shows is what the console gets.
//!
//! Units: points of the screen, (0, 0) at the top left; 400x240 above, 320x240 below. `z` is how far a thing lies behind the
//! glass: the distance between its two pictures in points when the depth slider is at the top. 0 is the glass itself (all text),
//! more is further away, below 0 comes out of the screen (hardly ever). Each eye sees a thing moved by half of `z`, so a
//! background has to be wider than the screen by that much on both sides.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod asset;
pub mod light;
pub mod list;
pub mod mat;
mod near;
pub mod text;

pub use asset::{Group, Room, Texture};
pub use light::Look;
pub use list::{corners, texels, Blend, Camera, Cmd, List, Vtx};
pub use mat::Mat;
pub use text::{Align, Font, Need, Type};

/// Red, green, blue, opacity
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rgba(pub [u8; 4]);
impl Rgba {
    pub const WHITE: Rgba = Rgba([255; 4]);
    pub const BLACK: Rgba = Rgba([0, 0, 0, 255]);
    pub const CLEAR: Rgba = Rgba([0; 4]);
    /// `0xE04B3A`
    pub const fn hex(v: u32) -> Rgba {
        Rgba([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255])
    }
    /// The same colour, `a` from 0 to 1 as opaque as before
    pub fn fade(self, a: f32) -> Rgba {
        let [r, g, b, o] = self.0;
        Rgba([r, g, b, (o as f32 * a.clamp(0.0, 1.0) + 0.5) as u8])
    }
    pub fn mix(self, to: Rgba, t: f32) -> Rgba {
        let t = t.clamp(0.0, 1.0);
        let mut c = [0; 4];
        for (i, v) in c.iter_mut().enumerate() {
            *v = (self.0[i] as f32 + (to.0[i] as f32 - self.0[i] as f32) * t + 0.5) as u8;
        }
        Rgba(c)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    /// Smaller by `d` on every side (larger if negative)
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, self.w - 2.0 * d, self.h - 2.0 * d)
    }
    pub fn moved(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }
    /// On the other side of a field whose left and right edge add up to `sum`
    pub fn turned(&self, sum: f32) -> Rect {
        Rect { x: sum - self.x - self.w, ..*self }
    }
    pub fn middle(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
}

/// A picture in the memory of the picture chip, by number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Tex(pub u16);
impl Tex {
    /// No picture, only colours
    pub const NONE: Tex = Tex(0);
    /// Pages of letters, 0 to 7
    pub const fn letters(page: u16) -> Tex {
        Tex(1 + page)
    }
    /// The cover of the song that plays, 256x256, and the one before it while they change over
    pub const COVER: Tex = Tex(16);
    pub const COVER_OLD: Tex = Tex(17);
    /// The sticky note on the upper screen of the player, 128x128
    pub const STUCK: Tex = Tex(18);
    /// The one track currently pulled out on the song shelf. 19 and 20 are CD+G and band history.
    pub const TRACK: Tex = Tex(21);
    /// Small covers, 128x128
    pub const SLEEVES: u16 = 64;
    pub const fn sleeve(slot: u16) -> Tex {
        Tex(32 + slot)
    }
    /// Pictures that a page of the drawer paints itself (`Fill::Make`), 0 to 27. Every open page has all of them for itself:
    /// see `raised`.
    pub const PAGES: u16 = 28;
    pub const fn page(i: u16) -> Tex {
        assert!(i < Self::PAGES);
        Tex(96 + i)
    }
    /// Pictures of the drawer itself, 0 to 3. They stay while its pages are open.
    pub const fn drawer(i: u16) -> Tex {
        assert!(i < 32 - Self::PAGES);
        Tex(96 + Self::PAGES + i)
    }
    /// So many pages can be open, each opened from the one before it.
    pub const DEEP: u16 = 4;
    /// The same picture of the page that lies `level` pages above the first one. The screens do this for lists and uploads, so
    /// no page has to know how it was opened. What is not a picture of a page stays as it is.
    pub const fn raised(self, level: u16) -> Tex {
        if self.0 >= 96 && self.0 < 96 + Self::PAGES && level < Self::DEEP {
            Tex(self.0 + 32 * level)
        } else {
            self
        }
    }
    /// What the camera sees: left or only eye, right eye. 512x256, the picture is the upper left 400x240 of it. Who draws `EYE` shows
    /// each eye its own.
    pub const EYE: Tex = Tex(252);
    pub const EYE_RIGHT: Tex = Tex(253);
    /// The film (`ft_view::model::Screen` tells its size and how much of the picture it fills)
    pub const FILM: Tex = Tex(254);
    /// Picture `i` of a group of assets (see `asset`)
    pub const fn asset(group: u16, i: u16) -> Tex {
        Tex(0x100 * (group + 1) + i)
    }
    /// (group, i) of an asset
    pub const fn split(self) -> Option<(u16, u16)> {
        if self.0 < 0x100 {
            None
        } else {
            Some(((self.0 >> 8) - 1, self.0 & 0xFF))
        }
    }
}

/// A piece of a texture, in its own points. Made by `tools/pack.py`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sprite {
    pub tex: Tex,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    /// How many points of the picture lie on one point of the screen: 1, or 2 for pictures kept at double size
    pub scale: u8,
}
impl Sprite {
    /// Size on the screen
    pub const fn size(&self) -> (f32, f32) {
        (self.w as f32 / self.scale as f32, self.h as f32 / self.scale as f32)
    }
}
/// A sprite for things of any size: the corners keep theirs. `edge`: left, top, right, bottom in points of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nine {
    pub sprite: Sprite,
    pub edge: [u8; 4],
    /// The part between the corners is laid again and again at its own size (grain, ridges, stitches, cells of a bar).
    /// Otherwise it stretches, which is right only for plain and evenly shaded parts.
    pub repeat: bool,
}

/// New contents for a texture that changes while the app runs. Taken over right after a frame has begun, when the picture chip
/// is idle.
pub struct Upload {
    pub tex: Tex,
    pub what: Fill,
}
pub enum Fill {
    /// Rows of 8 bit opacity for a part of a page of letters
    Letters { x: u16, y: u16, w: u16, h: u16, rows: alloc::vec::Vec<u8> },
    /// The whole picture, RGB565 in tiles
    Tiles(alloc::sync::Arc<alloc::vec::Vec<u8>>),
    /// For an owned texture: a new empty picture, black or clear, in place of whatever was there. Sides are powers of two, 8 to 1024.
    /// `clear`: points are RGBA5551 instead of RGB565. `smooth`: right for what is not drawn at its own size.
    Make { w: u16, h: u16, clear: bool, smooth: bool },
    /// Tiles for a part of a picture that was made: `x`, `y`, `w`, `h` are multiples of 8
    Part { x: u16, y: u16, w: u16, h: u16, tiles: alloc::vec::Vec<u8> },
    /// A picture that was made is not needed any more; its memory is free at once.
    Drop,
}
/// The bytes of `Fill::Part` from points as the drawer keeps them (blue 5, green 5, red 5 from the top), `wide` in a row, black
/// where there are none. `clear`: the top bit covers, for a `clear` picture. `w` and `h` are multiples of 8. Two points at a time:
/// `tiled` with the same colours takes four times as long.
pub fn tiles(dots: &[u16], wide: usize, w: usize, h: usize, clear: bool) -> alloc::vec::Vec<u8> {
    // neighbours lie beside each other in a tile; where the pairs of a row are, and the rows
    const PAIR: [usize; 4] = [0, 2, 8, 10];
    const ROW: [usize; 8] = [0, 1, 4, 5, 16, 17, 20, 21];
    let mut out = alloc::vec![0; w * h * 2];
    let places = (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| (x, y)));
    for (tile, (x, y)) in out.as_chunks_mut::<128>().0.iter_mut().zip(places) {
        let n = wide.saturating_sub(x).min(8);
        let pairs = tile.as_chunks_mut::<4>().0;
        for (i, &at) in ROW.iter().enumerate() {
            let from = ((y + i) * wide + x).min(dots.len());
            let there = &dots[from..(from + n).min(dots.len())];
            let mut row = [0; 8];
            row[..there.len()].copy_from_slice(there);
            for (p, k) in row.as_chunks::<2>().0.iter().zip(PAIR) {
                let v = p[0] as u32 | (p[1] as u32) << 16;
                let red_green = (v & 0x001F_001F) << 11 | (v & 0x03E0_03E0) << 1;
                // the colour stays where nothing is to be seen: a smooth edge is mixed with it
                let blue = if clear { v >> 9 & 0x003E_003E | v >> 15 & 0x0001_0001 } else { v >> 10 & 0x001F_001F };
                pairs[at + k] = (red_green | blue).to_le_bytes();
            }
        }
    }
    out
}
/// The bytes of `Fill::Part` from the colour of each point. `w` and `h` are multiples of 8.
pub fn tiled(w: usize, h: usize, point: impl Fn(usize, usize) -> u16) -> alloc::vec::Vec<u8> {
    // where each point of a tile is, x and y: no division, that costs the console more than all the rest here
    const AT: [(u8, u8); 64] = {
        let (mut at, mut z) = ([(0, 0); 64], 0);
        while z < 64 {
            let v = z as u8;
            at[z] = (v & 1 | v >> 1 & 2 | v >> 2 & 4, v >> 1 & 1 | v >> 2 & 2 | v >> 3 & 4);
            z += 1;
        }
        at
    };
    let mut out = alloc::vec::Vec::with_capacity(w * h * 2);
    for y in (0..h).step_by(8) {
        for x in (0..w).step_by(8) {
            let mut tile = [0; 128];
            for (to, at) in tile.as_chunks_mut::<2>().0.iter_mut().zip(&AT) {
                *to = point(x + at.0 as usize, y + at.1 as usize).to_le_bytes();
            }
            out.extend_from_slice(&tile);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn tiles_two_points_at_a_time() {
        let mut n = 1u32;
        let dots: Vec<u16> = std::iter::repeat_with(|| {
            n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (n >> 16) as u16
        })
        .take(50 * 37 + 3)
        .collect();
        for (wide, w, h) in [(50, 48, 32), (50, 64, 48), (3, 16, 8), (50, 0, 8)] {
            for clear in [false, true] {
                let slow = super::tiled(w, h, |x, y| {
                    let p = if x < wide { dots.get(y * wide + x).copied().unwrap_or(0) } else { 0 };
                    let red_green = (p & 31) << 11 | (p >> 5 & 31) << 6;
                    red_green | if clear { (p >> 10 & 31) << 1 | p >> 15 } else { p >> 10 & 31 }
                });
                assert!(super::tiles(&dots, wide, w, h, clear) == slow, "{wide} {w} {h} {clear}");
            }
        }
    }
}
