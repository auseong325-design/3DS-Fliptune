// SPDX-License-Identifier: GPL-3.0-only
//! What the machine hands out: a printed sheet still in its mouth, a strip that has been cut off, and the scissors.
use super::*;
use art::booth as pic;
use kit::{Askew, Pen};

/// The finished picture at half its size, both layers in one
pub const SMALL: Tex = Tex::page(4);
/// Half the height of `H`, in bands of eight
const ROWS: usize = H / 2;
const WHOLE: Rect = Rect::new(0., 0., 128., 96.);
/// Paper comes out from under this line.
const MOUTH: f32 = 18.;
const SHEET: Rect = Rect::new(88., MOUTH, 144., 216.);
const STRIP: (f32, f32) = (68., 187.);
/// The strip when it lies on the desk: its middle and how it is turned
const LIES: (f32, f32, f32) = (301., 137., 0.075);

#[derive(Default)]
pub struct Prints {
    /// Next band to be sent; `ROWS`: all of them are there
    row: usize,
    made: bool,
}
impl Prints {
    pub fn stale(&mut self) {
        self.row = 0
    }
    pub fn pending(&self) -> bool {
        self.row < ROWS
    }
    pub fn gone(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.made) {
            out.push(Upload { tex: SMALL, what: Fill::Drop })
        }
        self.row = 0
    }
    pub fn send(&mut self, print: &Print, ink: &[u16], out: &mut Vec<Upload>) {
        if !self.pending() {
            return;
        }
        if !self.made {
            out.push(Upload { tex: SMALL, what: Fill::Make { w: 128, h: 128, clear: true, smooth: true } });
            self.made = true;
        }
        let tiles = ft_draw::tiled(W / 2, 8, |x, y| {
            let (x, y) = (x * 2, (y + self.row) * 2);
            let mut sum = [2u32; 3];
            for (i, j) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                let top = ink.get(j * W + i).copied().unwrap_or(0);
                let c = if top & canvas::PAINT != 0 { top } else { print.pixel(i, j) } as u32;
                sum = [sum[0] + (c & 31), sum[1] + (c >> 5 & 31), sum[2] + (c >> 10 & 31)];
            }
            easel::chip(canvas::PAINT | ((sum[0] / 4) | ((sum[1] / 4) << 5) | ((sum[2] / 4) << 10)) as u16)
        });
        out.push(Upload { tex: SMALL, what: Fill::Part { x: 0, y: self.row as u16, w: 128, h: 8, tiles } });
        self.row += 8;
    }
}
fn copy(l: &mut List, at: [(f32, f32); 4], of: Rect, z: f32) {
    l.quad(SMALL, Blend::Solid, at, draw::corners(of), [Rgba::WHITE; 4], [z; 4]);
}
/// A part of the way from 0 to 1 that goes from `a` to `b`
fn part(v: f32, a: f32, b: f32) -> f32 {
    ((v - a) / (b - a)).clamp(0., 1.)
}
impl Booth {
    /// `down`: how far the mouth of the machine is still below its place
    pub fn chute(&mut self, p: &mut Pen, down: f32) {
        p.l.nine(&pic::CASE, Rect::new(-16., down - 44., 432., 100.), Rgba::WHITE, 3.);
        p.l.sprite(&pic::STARS, 4., down + 5., Rgba::WHITE, 2.5);
        p.l.turned(&pic::HEART, 372., down + 17., 0.2, 0.9, Rgba::WHITE, 2.5);
        p.l.turned(&pic::HEART, 390., down + 23., -0.3, 0.55, Rgba::WHITE, 2.5);
        p.l.nine(&pic::SLOT, Rect::new(74., down + 2., 272., 32.), Rgba::WHITE, 2.5);
        p.l.turned(&pic::SCISSORS, 370., down + 157., 0.36, 1., Rgba::BLACK.fade(0.28), 3.5);
        p.l.turned(&pic::SCISSORS, 367., down + 152., 0.36, 1., Rgba::WHITE, 2.);
        if self.feed == 0. || !self.prints.made {
            return;
        }
        let mouth = MOUTH + down;
        let turned = kit::ease(part(self.feed, 0.82, 1.));
        // the sheet, held by the machine
        let y = mouth - (1. - part(self.feed, 0., 0.55)) * (SHEET.h + 8.);
        let r = Rect::new(SHEET.x, libm::roundf(y), SHEET.w, SHEET.h);
        p.l.clip(Some(Rect::new(0., mouth, 400., (240. - mouth).max(0.))));
        kit::shadow(p, r, 4.);
        kit::sheet_of(p, r, kit::Stock::White, kit::Ruling::Plain, 0.);
        copy(p.l, draw::corners(Rect::new(r.x + 8., r.y + 9., 128., 96.)), WHOLE, 0.);
        for n in 0..4 {
            let at = Rect::new(r.x + 8. + (n % 2) as f32 * 66., r.y + 109. + (n / 2) as f32 * 50., 62., 46.);
            copy(p.l, draw::corners(at), WHOLE, 0.);
        }
        // the light of the lamp along the bend of the glossy paper, the shade of the mouth, the free end bent up
        let (none, lit) = (Rgba::WHITE.fade(0.), Rgba::WHITE.fade(0.17));
        p.l.shade(Rect::new(r.x + 1., r.y + 44., r.w - 2., 16.), none, lit, 0.);
        p.l.shade(Rect::new(r.x + 1., r.y + 60., r.w - 2., 22.), lit, none, 0.);
        p.l.shade(Rect::new(r.x, r.y + r.h - 14., r.w, 14.), Rgba::BLACK.fade(0.), Rgba::BLACK.fade(0.13), 0.);
        p.l.shade(Rect::new(r.x, mouth, r.w, 13.), Rgba::BLACK.fade(0.42), Rgba::BLACK.fade(0.), 0.);
        // the strip comes out beside it, is cut off and falls on the desk
        let (w, h) = STRIP;
        let out = part(self.feed, 0.3, 0.8);
        let from = mouth - (1. - out) * (h + 8.) + h / 2.;
        let mix = |a: f32, b: f32| a + (b - a) * turned;
        let on = Askew::new((mix(LIES.0 - 6., LIES.0), mix(from, LIES.1 + down)), LIES.2 * turned);
        if turned > 0. {
            p.l.clip(None)
        }
        let at = Rect::new(-w / 2., -h / 2., w, h);
        on.nine(p.l, &art::table::SHADOW, at.inset(-5.).moved(1.4, 1.8), kit::SHADE, 1.);
        p.l.card(kit::Stock::White.tex(), on.corners(at), draw::corners(at.moved(120., 200.)), Rgba::WHITE, [1.; 4]);
        for n in 0..4 {
            let to = on.corners(Rect::new(at.x + 6., at.y + 6. + n as f32 * 44.5, 56., 42.));
            // each picture with its own part of what is stuck across two of them
            let of = if self.print.four {
                let (x, y, w, h) = print::window(true, n);
                Rect::new(x as f32 / 2., y as f32 / 2., w as f32 / 2., h as f32 / 2.)
            } else {
                WHOLE
            };
            copy(p.l, to, of, 1.);
        }
        let (x, y) = (at.x + 6., at.y + 6.);
        p.l.quad(
            Tex::NONE,
            Blend::Alpha,
            [on.at(x + 34., y), on.at(x + 50., y), on.at(x + 6., y + 175.), on.at(x + 22., y + 175.)],
            [(0., 0.); 4],
            [lit, none, lit, none],
            [1.; 4],
        );
        p.l.clip(None);
    }
}
