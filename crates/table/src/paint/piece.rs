// SPDX-License-Identifier: GPL-3.0-only
//! A cut-out piece that is still loose: a part of the drawing, a stamp, letters, a photograph. It lies over the sheet in a picture
//! of its own and becomes paint when it is put down.
use super::{
    canvas::{mix, Canvas, PAINT},
    easel::chip,
};
use crate::kit;
use alloc::vec::Vec;
use ft_draw::{Blend, Fill, Rect, Rgba, Tex, Upload};

const WHITE: u16 = 0xffff;
/// What it is made of
#[derive(Clone)]
enum Stuff {
    Dots(usize, usize, Vec<u16>),
    /// Letters: how much of each point is covered (0 to 255), and their colour
    Soft(usize, usize, Vec<u8>, u16),
}
/// As large as it was made is the third one.
const SIZES: [f32; 7] = [0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0];
const SAME: usize = 2;
/// Points on a side of the largest picture that is made for it
const WIDEST: f32 = 512.0;

pub struct Piece {
    stuff: Stuff,
    size: usize,
    /// It as it is shown, and how large each of these points is on the sheet
    w: usize,
    h: usize,
    px: Vec<u16>,
    scale: u8,
    /// Its upper left corner on the sheet
    pub at: (f32, f32),
    /// It was cut out here: the layer and its box
    hole: Option<(u8, [i32; 4])>,
    fresh: bool,
}
impl Piece {
    pub fn new(w: usize, h: usize, px: Vec<u16>, at: (f32, f32)) -> Piece {
        Piece::made(Stuff::Dots(w, h, px), at)
    }
    /// Letters. `soft`: 0 to 255 for each point
    pub fn soft(w: usize, h: usize, soft: Vec<u8>, color: u16, at: (f32, f32)) -> Piece {
        Piece::made(Stuff::Soft(w, h, soft, color), at)
    }
    fn made(stuff: Stuff, at: (f32, f32)) -> Piece {
        let mut p = Piece { stuff, size: SAME, w: 0, h: 0, px: Vec::new(), scale: 1, at, hole: None, fresh: true };
        p.make();
        p
    }
    /// The points as they are shown at this size
    fn make(&mut self) {
        self.fresh = true;
        let s = SIZES[self.size];
        match &self.stuff {
            Stuff::Dots(w, h, px) if s >= 1.0 => {
                (self.w, self.h, self.scale) = (*w, *h, s as u8);
                self.px.clone_from(px);
            }
            Stuff::Dots(w, h, px) => {
                let n = (1.0 / s) as usize;
                (self.w, self.h, self.scale) = ((w / n).max(1), (h / n).max(1), 1);
                let one = |x: usize, y: usize| {
                    let (mut sum, mut full) = ([0u32; 3], 0);
                    for j in (y * n..(y + 1) * n).take_while(|j| j < h) {
                        for v in px[j * w..][..*w].iter().skip(x * n).take(n).filter(|v| **v & PAINT != 0) {
                            full += 1;
                            [0, 5, 10].iter().zip(&mut sum).for_each(|(b, s)| *s += (v >> b & 31) as u32);
                        }
                    }
                    if full * 2 < (n * n) as u32 {
                        return 0;
                    }
                    let c = |i: usize| (((sum[i] + full / 2) / full) as u16) << (5 * i);
                    PAINT | c(0) | c(1) | c(2)
                };
                self.px = (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).map(|(x, y)| one(x, y)).collect();
            }
            Stuff::Soft(w, h, ..) => {
                (self.w, self.h, self.scale) = ((*w as f32 * s) as usize, (*h as f32 * s) as usize, 1);
                self.px = Vec::new();
                self.soften(|_, _| WHITE);
            }
        }
    }
    /// The points of letters over what lies under them
    fn soften(&mut self, under: impl Fn(i32, i32) -> u16) {
        let Stuff::Soft(w, h, soft, color) = &self.stuff else { return };
        let s = SIZES[self.size];
        let at = |x: i32, y: i32| {
            let inside = (0..*w as i32).contains(&x) && (0..*h as i32).contains(&y);
            if inside {
                soft[y as usize * w + x as usize] as f32
            } else {
                0.0
            }
        };
        self.px = (0..self.w * self.h)
            .map(|i| {
                let (x, y) = (i % self.w, i / self.w);
                let (u, v) = ((x as f32 + 0.5) / s - 0.5, (y as f32 + 0.5) / s - 0.5);
                let (i, j) = (libm::floorf(u), libm::floorf(v));
                let (fx, fy, i, j) = (u - i, v - j, i as i32, j as i32);
                let row = |j| at(i, j) * (1.0 - fx) + at(i + 1, j) * fx;
                let much = (row(j) * (1.0 - fy) + row(j + 1) * fy) / 255.0;
                // enlarged letters get a firm edge again
                let much = ((much - 0.5) * s.max(1.0) + 0.5).clamp(0.0, 1.0);
                match (much * 32.0) as u32 {
                    0..9 => 0,
                    k => PAINT | mix(under(x as i32, y as i32), *color, k),
                }
            })
            .collect();
    }
    /// What lies on the layer inside of a line that was drawn round it. `None`: there is nothing.
    pub fn cut(c: &Canvas, way: &[(f32, f32)]) -> Option<Piece> {
        let of = |f: fn(&(f32, f32)) -> f32, least: bool| {
            let v = way.iter().map(f);
            if least {
                v.fold(f32::MAX, f32::min)
            } else {
                v.fold(f32::MIN, f32::max)
            }
        };
        let x0 = (of(|p| p.0, true) as i32).max(0);
        let y0 = (of(|p| p.1, true) as i32).max(0);
        let w = (of(|p| p.0, false) as i32 + 1).min(c.w as i32) - x0;
        let h = (of(|p| p.1, false) as i32 + 1).min(c.h as i32) - y0;
        if w < 2 || h < 2 {
            return None;
        }
        let mut px = c.piece(x0, y0, w, h).ok()?;
        let mut any = false;
        for (j, row) in px.chunks_exact_mut(w as usize).enumerate() {
            let y = (y0 + j as i32) as f32 + 0.5;
            // where the line crosses this row
            let mut cross: Vec<f32> = Vec::new();
            for (i, a) in way.iter().enumerate() {
                let b = way[(i + 1) % way.len()];
                if (a.1 <= y) != (b.1 <= y) {
                    cross.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            for (i, v) in row.iter_mut().enumerate() {
                let x = (x0 + i as i32) as f32 + 0.5;
                if cross.iter().filter(|&&c| c < x).count() % 2 == 0 {
                    *v = 0;
                }
                any |= *v & PAINT != 0;
            }
        }
        any.then(|| Piece::trimmed(w as usize, h as usize, px, (x0, y0), c.active))
    }
    /// Without its clear edge
    fn trimmed(w: usize, h: usize, px: Vec<u16>, (x, y): (i32, i32), layer: u8) -> Piece {
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
        for (i, _) in px.iter().enumerate().filter(|p| p.1 & PAINT != 0) {
            let (x, y) = (i % w, i / w);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y + 1);
        }
        let less: Vec<u16> = px[y0 * w..y1 * w].chunks_exact(w).flat_map(|r| r[x0..x1].iter().copied()).collect();
        let (x, y, w, h) = (x + x0 as i32, y + y0 as i32, x1 - x0, y1 - y0);
        let mut p = Piece::new(w, h, less, (x as f32, y as f32));
        p.hole = Some((layer, [x, y, w as i32, h as i32]));
        p
    }
    /// Takes the place it was cut out of off the sheet, point by point.
    pub fn lift(&self, c: &mut Canvas) {
        let Some((layer, [x, y, w, h])) = self.hole else { return };
        let was = core::mem::replace(&mut c.active, layer);
        // what lies in the box but was not cut out goes back
        if let Ok(mut rest) = c.piece(x, y, w, h) {
            for (r, p) in rest.iter_mut().zip(&self.px) {
                if p & PAINT != 0 {
                    *r = 0;
                }
            }
            c.erase_box(x, y, w, h);
            c.paste(&rest, w as usize, x, y, 1);
        }
        c.active = was;
    }
    pub fn size(&self) -> (f32, f32) {
        (self.w as f32 * self.scale as f32, self.h as f32 * self.scale as f32)
    }
    pub fn corner(&self) -> (i32, i32) {
        (libm::roundf(self.at.0) as i32, libm::roundf(self.at.1) as i32)
    }
    /// Down onto the sheet, for good
    pub fn put(&mut self, c: &mut Canvas) {
        let (x, y) = self.corner();
        self.soften(|i, j| c.colour(x + i, y + j).unwrap_or(WHITE));
        c.paste(&self.px, self.w, x, y, self.scale);
        self.fresh = true;
    }
    /// Its middle stays where it is. False: it cannot.
    pub fn larger(&mut self, up: bool) -> bool {
        let to = if up { self.size + 1 } else { self.size.wrapping_sub(1) };
        // points of a drawing are not divided
        let odd = |i: usize| matches!(self.stuff, Stuff::Dots(..)) && SIZES[i] == 1.5;
        let to = if to < SIZES.len() && odd(to) {
            if up {
                to + 1
            } else {
                to - 1
            }
        } else {
            to
        };
        let (Stuff::Dots(w, h, _) | Stuff::Soft(w, h, ..)) = &self.stuff;
        let Some(&s) = SIZES.get(to) else { return false };
        let (w, h) = (*w as f32 * s, *h as f32 * s);
        if up && w.max(h) > WIDEST || !up && w.min(h) < 4.0 {
            return false;
        }
        let was = self.size();
        self.size = to;
        self.make();
        let now = self.size();
        self.at = (self.at.0 + (was.0 - now.0) / 2.0, self.at.1 + (was.1 - now.1) / 2.0);
        true
    }
    /// So large that it covers most of a sheet at most
    pub fn within(&mut self, w: f32, h: f32) {
        while (self.size().0 > w || self.size().1 > h) && self.larger(false) {}
    }
    /// A quarter turn to the right
    pub fn turn(&mut self) {
        fn turned<T: Copy>(w: &mut usize, h: &mut usize, px: &mut Vec<T>) {
            let (a, b) = (*w, *h);
            *px = (0..a).flat_map(|y| (0..b).map(move |x| (b - 1 - x) * a + y)).map(|i| px[i]).collect();
            (*w, *h) = (b, a);
        }
        match &mut self.stuff {
            Stuff::Dots(w, h, px) => turned(w, h, px),
            Stuff::Soft(w, h, px, _) => turned(w, h, px),
        }
        let was = self.size();
        self.make();
        self.at = (self.at.0 + (was.0 - was.1) / 2.0, self.at.1 + (was.1 - was.0) / 2.0);
    }
    pub fn mirror(&mut self) {
        match &mut self.stuff {
            Stuff::Dots(w, _, px) => px.chunks_exact_mut(*w).for_each(|r| r.reverse()),
            Stuff::Soft(w, _, px, _) => px.chunks_exact_mut(*w).for_each(|r| r.reverse()),
        }
        self.make();
    }
    /// The piece as a stamp, at most 64 points on a side
    pub fn as_stamp(&self) -> (usize, usize, Vec<u16>) {
        let mut p = Piece::made(self.stuff.clone(), self.at);
        p.within(64.0, 64.0);
        if p.w <= 64 && p.h <= 64 {
            return (p.w, p.h, p.px);
        }
        let n = p.w.max(p.h);
        let (w, h) = ((p.w * 64 / n).max(1), (p.h * 64 / n).max(1));
        let px =
            (0..w * h).map(|i| p.px[(i / w * n / 64).min(p.h - 1) * p.w + (i % w * n / 64).min(p.w - 1)]).collect();
        (w, h, px)
    }
    /// The same once more, loose
    pub fn another(&self) -> Piece {
        Piece { size: self.size, scale: self.scale, ..Piece::made(self.stuff.clone(), self.at) }.remade()
    }
    fn remade(mut self) -> Piece {
        self.make();
        self
    }
    pub fn uploads(&mut self, tex: Tex, out: &mut Vec<Upload>) {
        if !core::mem::take(&mut self.fresh) {
            return;
        }
        let side = |n: usize| n.next_power_of_two().max(8) as u16;
        out.push(Upload { tex, what: Fill::Make { w: side(self.w), h: side(self.h), clear: true, smooth: false } });
        let (w, h) = (self.w.next_multiple_of(8), self.h.next_multiple_of(8));
        let tiles =
            ft_draw::tiled(w, h, |x, y| if x < self.w && y < self.h { chip(self.px[y * self.w + x]) } else { 0 });
        out.push(Upload { tex, what: Fill::Part { x: 0, y: 0, w: w as u16, h: h as u16, tiles } });
    }
    /// `at`: where the sheet, `wide` points wide, lies on the screen. `lifted`: with a shadow
    pub fn draw(&self, p: &mut kit::Pen, tex: Tex, at: Rect, wide: usize, z: f32, lifted: bool) {
        let k = at.w / wide as f32;
        let ((x, y), (w, h)) = (self.corner(), self.size());
        let to = Rect::new(at.x + x as f32 * k, at.y + y as f32 * k, w * k, h * k);
        let corners = |r: Rect| [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let uv = corners(Rect::new(0.0, 0.0, self.w as f32, self.h as f32));
        if lifted {
            p.l.quad(tex, Blend::Alpha, corners(to.moved(2.0, 3.0)), uv, [Rgba([0, 0, 0, 80]); 4], [z; 4]);
        }
        p.l.quad(tex, Blend::Alpha, corners(to), uv, [Rgba::WHITE; 4], [z; 4]);
    }
}
