// SPDX-License-Identifier: GPL-3.0-only
//! What is printed in the book: paper, staples, headings, the signs for the weather, and the flat picture of a page.
use super::*;
use ft_draw::Align;

pub(super) const EDGE: Rgba = Rgba::hex(0x235465);
pub(super) const PRINT: Rgba = Rgba::hex(0x397e78);
const CARD: Rgba = Rgba::hex(0xe9bd4a);
const CLOTH: Rgba = Rgba::hex(0x306c9a);
fn rect(p: &mut Pen, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
    p.l.rect(Rect::new(x, y, w, h), c, 0.);
}
/// The open book lies on its yellow cover, on the leaves that are still to come, and is held by two staples.
pub(super) fn stock(p: &mut Pen, r: Rect, gutter: f32) {
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    let cover = r.inset(-5.);
    kit::shadow(p, cover, 5.);
    p.l.rect(cover.moved(1., 2.), Rgba::hex(0x7d5a1c), 0.);
    p.l.rect(cover, CARD, 0.);
    if gutter - 7. > cover.x {
        rect(p, gutter - 7., cover.y, 14., cover.h, CLOTH);
        rect(p, gutter - 7., cover.y + cover.h, 14., 2., Rgba::hex(0x1b415f));
    }
    rect(p, cover.x, cover.y, cover.w, 1., Rgba([255, 246, 208, 130]));
    rect(p, x - 2., y - 1., w + 5., h + 5., Rgba([92, 62, 14, 96]));
    for (i, colour) in [0x846e4e, 0xd8c69c, 0x96876b, 0xeee3c3].into_iter().enumerate() {
        let dy = 4. - i as f32;
        p.l.rect(Rect::new(x - dy * 0.5, y + dy, w + dy, h), Rgba::hex(colour), 0.);
    }
    kit::sheet_of(p, r, kit::Stock::Cream, kit::Ruling::Plain, 0.);
    for i in 0..10 {
        let d = i as f32;
        let shade = Rgba([79, 55, 27, [108, 83, 64, 48, 35, 25, 17, 11, 6, 3][i]]);
        rect(p, gutter + d, y, 1., h, shade);
        if gutter - d - 1. >= x {
            rect(p, gutter - d - 1., y, 1., h, shade.fade(0.57));
        }
    }
    rect(p, gutter - 2., y, 1., h, Rgba([255, 251, 224, 108]));
    rect(p, gutter, y, 1., h, Rgba([61, 45, 20, 112]));
    for offset in [0.23, 0.74] {
        let y = libm::roundf(y + h * offset);
        for end in [y - 8., y + 7.] {
            rect(p, gutter - 2., end, 5., 3., Rgba([83, 52, 22, 132]));
        }
        rect(p, gutter - 1., y - 7., 3., 16., Rgba::hex(0x665749));
        rect(p, gutter, y - 7., 1., 15., Rgba::hex(0xc2b8a2));
        rect(p, gutter - 1., y - 6., 1., 10., Rgba::hex(0xfffcef));
    }
}
pub(super) fn rule(p: &mut Pen, x: f32, y: f32, w: f32, k: f32) {
    rect(p, x, y, w, 1., PRINT.fade(0.64 * k));
    rect(p, x, y + 2., w, 1., PRINT.fade(0.32 * k));
}
pub(super) fn label(p: &mut Pen, r: Rect, s: &str, c: Rgba) {
    let font = p.t.fitting(Font::Body, r.w, s);
    let text = kit::fitting(p.t, font, s, r.w);
    p.t.label(p.l, font, r, Align::Middle, c, &text);
}
// Five little cuts of the same printing plate. A run is one stroke in the display list.
const SIGNS: [[u16; 13]; 5] = [
    [0x40, 0x442, 0x204, 0xe0, 0x1f0, 0x3f8, 0x1bfb, 0x3f8, 0x1f0, 0xe0, 0x204, 0x442, 0x40],
    [0, 0, 0x1c0, 0x3e0, 0x7f8, 0xffc, 0x1ffe, 0x1fff, 0xffe, 0x7fc, 0, 0, 0],
    [0x40, 0x1f0, 0x7fc, 0xffe, 0xffe, 0x1fff, 0x1ddd, 0x1041, 0x40, 0x40, 0x44, 0x44, 0x38],
    [0x40, 0x248, 0x150, 0x40, 0x94a, 0x55c, 0x1fff, 0x55c, 0x94a, 0x40, 0x150, 0x248, 0x40],
    [0, 0x380, 0x440, 0x400, 0x7ff, 0, 0x1ffe, 0, 0x3ff, 0x400, 0x440, 0x380, 0],
];
fn runs(n: usize, mut draw: impl FnMut(i32, i32, i32)) {
    for (y, &bits) in SIGNS[n].iter().enumerate() {
        let mut bits = bits;
        while bits != 0 {
            let x = bits.trailing_zeros();
            let len = (bits >> x).trailing_ones();
            draw(x as i32 - 6, y as i32 - 6, len as i32);
            bits &= !(((1 << len) - 1) << x);
        }
    }
}
pub(super) fn sky(p: &mut Pen, x: f32, y: f32, pitch: f32, weather: u8, ring: f32) {
    for i in 0..5 {
        let x = x + i as f32 * pitch;
        let c = Rgba::hex([0xde7535, 0x7495a3, 0x3875a2, 0x5b9dbe, 0x40877e][i]);
        runs(i, |dx, dy, n| rect(p, x + dx as f32, y + dy as f32, n as f32, 1., c));
        if weather == i as u8 + 1 {
            kit::circle_with(p, Rect::new(x - 9., y - 9., 19., 19.), i as u32, ring, kit::RED);
        }
    }
}
/// The line for the song that was heard: a pair of quavers is printed before it.
pub(super) fn song(p: &mut Pen, (x, y): (f32, f32), room: f32, title: &str) {
    if title.is_empty() {
        return;
    }
    for (dx, dy) in [(0., 0.), (8., -2.)] {
        rect(p, x + dx, y + dy, 5., 4., PRINT);
        rect(p, x + dx + 4., y + dy - 10., 1., 11., PRINT);
    }
    rect(p, x + 4., y - 11., 9., 2., PRINT);
    p.hand((x + 19., y - 12.), -0.015, room - 24., kit::PENCIL, title);
    rect(p, x - 3., y + 8., room, 1., PRINT.fade(0.5));
}
const PARTS: u8 = 7;
impl Print {
    fn dot(&mut self, x: i32, y: i32, ink: u8) {
        if (0..256).contains(&x) && (0..384).contains(&y) {
            let at = (256 * y + x) as usize;
            let shift = (at % 4) * 2;
            let b = &mut self.next[at / 4];
            *b = (*b & !(3 << shift)) | (ink << shift);
        }
    }
    fn word(&mut self, t: &Type, (x, y): (i32, i32), s: &str, f: Font, width: i32, center: bool) {
        let mut x = x + if center { (width - t.width(f, s)) / 2 } else { 0 };
        for c in ft_text::turn::seen(s).chars() {
            if x >= 253 {
                break;
            }
            x += t.soft(f, c, |dx, dy, v| {
                let (a, b) = (x + dx, y + dy);
                if v >= 80 {
                    self.dot(a, b, 1)
                }
            });
        }
    }
    // Only the flat PNG needs typeset letters. Neither editable layer ever includes them.
    pub fn compose(&mut self, t: &Type, e: &kit::Editor, date: &str, weather: u8) {
        if self.version != Some((e.changes(), weather)) {
            self.version = Some((e.changes(), weather));
            (self.set, self.late) = (0, 0);
            self.next.resize(256 * 384 / 4, 0);
            self.next.fill(0);
        }
        if self.whole() {
            return;
        }
        match self.set as usize {
            0 => self.head(t, date, weather),
            n if n <= e.rows() => self.row(t, e, n - 1),
            _ => {}
        }
        // letters that are still on the card are set again when they have come
        if t.waits() && self.late < 90 {
            self.late += 1;
            return;
        }
        self.set += 1;
        if self.whole() {
            core::mem::swap(&mut self.letters, &mut self.next);
        }
    }
    pub fn whole(&self) -> bool {
        self.version.is_none() || self.set == PARTS
    }
    fn head(&mut self, t: &Type, date: &str, weather: u8) {
        self.word(t, (9, 18), date, Font::Small, 129, false);
        for i in 0..5 {
            let cx = 151 + i * 22;
            runs(i as usize, |x, y, n| {
                for j in 0..n {
                    self.dot(cx + x + j, 24 + y, 2);
                }
            });
            if i as u8 + 1 == weather {
                for y in -10..=10 {
                    for x in -10..=10 {
                        if (81..=107).contains(&(x * x + y * y)) {
                            self.dot(cx + x, 24 + y, 3);
                        }
                    }
                }
            }
        }
    }
    fn row(&mut self, t: &Type, e: &kit::Editor, row: usize) {
        let text = &e.text()[e.row(row)];
        let y = 192 + 27 + row as i32 * 24;
        if self.squares {
            let mut last = None;
            for (r, n) in kit::Cells::new(text, 12, false) {
                let s = &text[r];
                let extra = last == Some(n);
                let font = if t.width(Font::Pen, s) > 19 { Font::Small } else { Font::Pen };
                if !s.trim().is_empty() {
                    self.word(
                        t,
                        (8 + n as i32 * 20 + if extra { 7 } else { 0 }, if font == Font::Pen { y - 4 } else { y }),
                        s,
                        font,
                        20,
                        true,
                    )
                }
                last = Some(n);
            }
        } else {
            self.word(t, (9, y - 5), text.trim_end(), Font::Pen, 238, false);
        }
    }
}
