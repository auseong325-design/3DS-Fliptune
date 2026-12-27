// SPDX-License-Identifier: GPL-3.0-only
//! A checkpoint is already a photograph. The low bits of dsPG say how many rectangles have been exposed.
use super::*;
use crate::paint::canvas::{paper, rgb, PAINT};
use ft_base::{room, Source};
use ft_drawer::{
    page::{self, Page},
    store::{self, Note, Place},
};

pub const W: usize = 256;
pub const H: usize = 192;
const N: usize = W * H;
const PART: u8 = 0xb0;

#[derive(Clone, Default)]
pub struct Print {
    pub raw: Arc<Vec<u16>>,
    pub count: usize,
    pub four: bool,
    pub fixed: bool,
    pub frame: usize,
    pub film: usize,
}

pub struct SourcePic {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u16>,
    pub camera: bool,
    pub right: Option<Vec<u16>>,
}
pub struct Exposure {
    pub from: SourcePic,
    next: Vec<u16>,
    row: usize,
}
impl Print {
    pub fn full(&self) -> bool {
        self.count >= if self.four { 4 } else { 1 }
    }
    /// A short strip repeats the pictures already taken, like the DSi machine.
    pub fn finish(&mut self) -> Res<()> {
        if self.count == 0 || self.full() {
            return Err(Error::Short);
        }
        let mut pixels = room::copy(&self.raw)?;
        for i in self.count..4 {
            let (x, y, w, h) = window(true, i);
            let (a, b, ..) = window(true, i % self.count);
            for k in 0..h {
                let from = (b + k) * W + a;
                pixels.copy_within(from..from + w, (y + k) * W + x);
            }
        }
        self.count = 4;
        self.raw = Arc::new(pixels);
        Ok(())
    }
    pub fn begin(&self, from: SourcePic) -> Res<Exposure> {
        let (w, h) = (from.w, from.h);
        if self.full()
            || w == 0
            || h == 0
            || w > 4096
            || h > 4096
            || w * h != from.pixels.len()
            || from.right.as_ref().is_some_and(|r| r.len() != w * h)
        {
            return Err(Error::Short);
        }
        let next = if self.count == 0 { room::zeros(N)? } else { room::copy(&self.raw)? };
        Ok(Exposure { from, next, row: 0 })
    }
    /// Centre crop. At most 2048 output points in a step, even from a VGA original.
    pub fn expose(&mut self, e: &mut Exposure) -> bool {
        let (x, y, w, h) = window(self.four, self.count);
        let src = &e.from;
        let scale = ((src.w << 16) / w).min((src.h << 16) / h);
        let ox = ((src.w << 16) - scale * w + scale) / 2;
        let oy = ((src.h << 16) - scale * h + scale) / 2;
        let end = (e.row + 8).min(h);
        for j in e.row..end {
            let row = ((oy + j * scale) >> 16) * src.w;
            let to = (j + y) * W + x;
            for k in 0..w {
                let c = src.pixels[row + ((ox + k * scale) >> 16)];
                e.next[to + k] =
                    if src.camera { PAINT | (c >> 11) | ((c >> 1) & 0x3e0) | (c & 31) << 10 } else { c | PAINT };
            }
        }
        e.row = end;
        if end < h {
            return false;
        }
        self.raw = Arc::new(core::mem::take(&mut e.next));
        self.count += 1;
        true
    }
    pub fn pixel(&self, x: usize, y: usize) -> u16 {
        let c = self.raw[y * W + x];
        if self.fixed {
            return c | PAINT;
        }
        let index = if self.four { x / 128 + 2 * (y / 96) } else { 0 };
        let (a, b, w, h) = window(self.four, index);
        if x >= a && y >= b && x < a + w && y < b + h {
            if index >= self.count || c & PAINT == 0 {
                return rgb(251, 244, 221) | PAINT;
            }
            return inks::film(self.film, c);
        }
        let (u, v) = if x < a || x >= a + w {
            (y, if x < a { a - x - 1 } else { x - a - w })
        } else {
            (x, if y < b { b - y - 1 } else { y - b - h })
        };
        inks::border(self.frame, u, v)
    }
}
pub fn window(four: bool, i: usize) -> (usize, usize, usize, usize) {
    if four {
        (8 + 124 * (i % 2), 6 + 94 * (i / 2), 116, 86)
    } else {
        (8, 6, 240, 180)
    }
}
pub struct Snapshot(pub Print, pub Vec<u16>);
impl work::Body for Snapshot {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        let mut layers = room::zeros(N * 2)?;
        let mut flat = room::zeros(N)?;
        for (i, p) in flat.iter_mut().enumerate() {
            let base = self.0.pixel(i % W, i / W);
            layers[i] = base;
            let top = *self.1.get(i).ok_or(Error::Short)?;
            layers[i + N] = top;
            *p = if top & PAINT != 0 { top } else { base };
        }
        let mark = if self.0.four { PART + self.0.count as u8 } else { 0 };
        Page { w: W, h: H, flat, layers, paper: paper::CLEAR, active: 1, mark, ..Default::default() }.write(put)
    }
}

pub struct Opened(pub Print, pub Canvas, pub Note);
pub fn open(path: String, out: &mut Vec<Intent>) -> work::Asked<Res<Opened>> {
    let mut file: Option<Box<dyn Source>> = None;
    let mut data = Vec::new();
    let mut at = 0;
    work::steps(out, move |card| {
        let Some(f) = &mut file else {
            let f = card.open(&path)?;
            if !(33..=512 * 1024).contains(&f.len()) {
                return Err(Error::TooBig);
            }
            data = room::zeros(f.len() as usize)?;
            file = Some(f);
            return Ok(None);
        };
        let end = (at + 32768).min(data.len());
        f.read_full(at as u64, &mut data[at..end])?;
        at = end;
        if at < data.len() {
            return Ok(None);
        }
        if data[16..24] != [0, 0, 1, 0, 0, 0, 0, 192] {
            return Err(Error::Bad("booth"));
        }
        let mut p = page::read(&data)?;
        if p.w != W || p.h != H || p.layers.len() != N * 2 {
            return Err(Error::Short);
        }
        let part = (PART + 1..=PART + 3).contains(&p.mark);
        let four = part || p.mark == PART + 4;
        let count = if four { (p.mark - PART) as usize } else { 1 };
        let raw = Arc::new(room::copy(&p.layers[..N])?);
        p.layers[..N].fill(0);
        let canvas = Canvas::of(W, H, &p.layers, paper::CLEAR, 1, Vec::new())?;
        let place = [Place::Ctr, Place::Dsi].into_iter().find(|p| path.starts_with(p.root())).ok_or(Error::Missing)?;
        let month = path[place.root().len()..].trim_start_matches('/').split('/').next().ok_or(Error::Missing)?;
        let note = store::list(card, month)?
            .into_iter()
            .find(|n| n.is_at(&path) && n.kind == Kind::Photo && !n.trash())
            .ok_or(Error::Missing)?;
        Ok(Some(Opened(Print { raw, count, four, fixed: !part, ..Default::default() }, canvas, note)))
    })
}
