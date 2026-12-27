// SPDX-License-Identifier: GPL-3.0-only
//! Paper in the kinds that are used, and the shadow of things that lie on the desk
use super::{corners_of, Askew, Pen};
use crate::art::table as art;
use ft_draw::{Blend, Rect, Rgba, Tex};

/// What it is made of
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stock {
    White,
    /// Slightly yellow, of a cheap notebook
    Cream,
    Kraft,
    Black,
}
impl Stock {
    /// What one writes on it with: `INK`, or a white pencil on black
    pub fn ink(self) -> Rgba {
        if self == Stock::Black {
            Rgba::hex(0xE8E4D8)
        } else {
            super::INK
        }
    }
    /// 128 x 128 points that repeat, for pages that shape their paper themselves
    pub fn tex(self) -> Tex {
        match self {
            Stock::White => art::PAPER_WHITE,
            Stock::Cream => art::PAPER_CREAM,
            Stock::Kraft => art::PAPER_KRAFT,
            Stock::Black => art::PAPER_BLACK,
        }
    }
    /// The colour of the lines printed on it
    fn line(self) -> Rgba {
        match self {
            Stock::White | Stock::Cream => Rgba([88, 132, 160, 96]),
            Stock::Kraft => Rgba([110, 76, 40, 90]),
            Stock::Black => Rgba([200, 200, 210, 60]),
        }
    }
}
/// What is printed on it. Lines are `step` points apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ruling {
    Plain,
    Lines(f32),
    Grid(f32),
    /// Squares for one letter each, reddish, with a gap of a quarter after every row
    Squares(f32),
}
/// The colour of shadows on the mat
pub const SHADE: Rgba = Rgba([4, 24, 20, 150]);
/// Shadow under something that lies `high` points above the desk (1 paper, 3 a thing, 8 lifted): away from the lamp, wider and
/// paler the higher it is
pub fn shadow(p: &mut Pen, at: Rect, high: f32) {
    let wide = 3.0 + high * 0.9;
    let r = at.inset(-wide).moved(high * 0.55, high * 0.8);
    p.l.nine(&art::SHADOW, r, SHADE.fade(1.0 - high * 0.05), 0.0);
}
/// A sheet of paper with its shadow. `from`: where the first line stands, from the top of the sheet
pub fn paper(p: &mut Pen, at: Rect, stock: Stock, ruling: Ruling, from: f32) {
    shadow(p, at, 1.0);
    sheet_of(p, at, stock, ruling, from);
}
/// The same without its shadow, for sheets that lie on each other
pub fn sheet_of(p: &mut Pen, at: Rect, stock: Stock, ruling: Ruling, from: f32) {
    p.l.quad(stock.tex(), Blend::Alpha, corners_of(at), corners_of(grain(at.w, at.h)), [Rgba::WHITE; 4], [0.0; 4]);
    // the cut edge catches the light above and at the left
    let (lit, dim) = (Rgba([255, 255, 255, 110]), Rgba([70, 52, 24, 46]));
    let (lit, dim) = if stock == Stock::Black { (lit.fade(0.35), dim) } else { (lit, dim) };
    p.l.rect(Rect::new(at.x, at.y, at.w, 1.0), lit, 0.0);
    p.l.rect(Rect::new(at.x, at.y + 1.0, 1.0, at.h - 1.0), lit, 0.0);
    p.l.rect(Rect::new(at.x + 1.0, at.y + at.h - 1.0, at.w - 1.0, 1.0), dim, 0.0);
    p.l.rect(Rect::new(at.x + at.w - 1.0, at.y + 1.0, 1.0, at.h - 2.0), dim, 0.0);
    rule(at, ruling, from, stock.line(), &mut |r, c| p.l.rect(r, c, 0.0));
}
/// The piece of the texture for a sheet of this size. It goes along with the sheet when that is moved, so the place does not count.
fn grain(w: f32, h: f32) -> Rect {
    Rect::new(libm::floorf(w * 1.7), libm::floorf(h * 2.3), w, h)
}
/// A sheet that lies turned round its middle. `w` x `h` points; what is written on it goes through the `Askew` that comes back.
pub fn askew(
    p: &mut Pen,
    middle: (f32, f32),
    (w, h): (f32, f32),
    angle: f32,
    stock: Stock,
    ruling: Ruling,
    from: f32,
) -> Askew {
    let on = Askew::new(middle, angle);
    let at = Rect::new(-w / 2.0, -h / 2.0, w, h);
    on.nine(p.l, &art::SHADOW, at.inset(-4.0).moved(0.6, 0.8), SHADE, 0.0);
    p.l.card(stock.tex(), on.corners(at), corners_of(grain(w, h)), Rgba::WHITE, [0.0; 4]);
    let l = &mut *p.l;
    rule(at, ruling, from, stock.line(), &mut |r, c| l.card(Tex::NONE, on.corners(r), [(0.0, 0.0); 4], c, [0.0; 4]));
    on
}
fn rule(at: Rect, ruling: Ruling, from: f32, line: Rgba, put: &mut dyn FnMut(Rect, Rgba)) {
    let end = at.y + at.h - 3.0;
    match ruling {
        Ruling::Plain => {}
        Ruling::Lines(s) => {
            let s = s.max(4.0);
            (0..)
                .map(|i| at.y + from + i as f32 * s)
                .take_while(|&y| y < end)
                .for_each(|y| put(Rect::new(at.x + 1.0, y, at.w - 2.0, 1.0), line));
        }
        Ruling::Grid(s) => {
            let s = s.max(4.0);
            let first = from % s;
            for y in (0..).map(|i| at.y + first + i as f32 * s).take_while(|&y| y < end + 2.0) {
                put(Rect::new(at.x + 1.0, y, at.w - 2.0, 1.0), line.fade(0.7));
            }
            for x in (1..).map(|i| at.x + i as f32 * s).take_while(|&x| x < at.x + at.w - 1.0) {
                put(Rect::new(x, at.y + 1.0, 1.0, at.h - 2.0), line.fade(0.7));
            }
        }
        Ruling::Squares(s) => {
            let s = s.max(8.0);
            let red = Rgba([196, 84, 60, 120]);
            let n = libm::floorf((at.w - 8.0) / s).max(1.0);
            let left = at.x + libm::roundf((at.w - n * s) / 2.0);
            for y in (0..).map(|i| at.y + from + i as f32 * s * 1.25).take_while(|&y| y + s < end) {
                put(Rect::new(left, y, n * s + 1.0, 1.0), red);
                put(Rect::new(left, y + s, n * s + 1.0, 1.0), red);
                (0..=n as i32).for_each(|i| put(Rect::new(left + i as f32 * s, y + 1.0, 1.0, s - 1.0), red.fade(0.8)));
            }
        }
    }
}
