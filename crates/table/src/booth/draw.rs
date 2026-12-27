// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use art::booth as pic;
const FABRIC: [Rgba; 4] = [Rgba::WHITE, Rgba::hex(0x5ffaff), Rgba::hex(0xfffd48), Rgba::hex(0x37ffb8)];
use kit::{Pen, Side};
/// How far below its place the mouth of the machine begins: just out of sight
const DOWN: f32 = 284.;
/// The slip lies over it.
pub const MORE: Rect = Rect::new(254., 206., 64., 28.);
pub const PANEL: &[(Key, Rect)] = &[
    (Key::Shutter, Rect::new(117., 69., 86., 89.)),
    (Key::Number, Rect::new(19., 68., 88., 28.)),
    (Key::Original, Rect::new(19., 107., 88., 28.)),
    (Key::Curtain, Rect::new(19., 146., 88., 28.)),
    (Key::Flip, Rect::new(213., 68., 88., 28.)),
    (Key::Card, Rect::new(213., 107., 88., 28.)),
];
pub(super) fn corners(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
pub(super) fn photo(l: &mut List, r: Rect) {
    for i in [2, 1] {
        l.quad(
            Tex::page(i),
            Blend::Alpha,
            corners(r),
            corners(Rect::new(0., 0., 256., 192.)),
            [Rgba::WHITE; 4],
            [0.; 4],
        );
    }
}
impl Booth {
    pub fn send(&mut self, out: &mut Vec<Upload>) {
        out.append(&mut self.drops);
        if self.print.full() || self.gone {
            self.edit.send(out, self.gone);
            self.fresh |= self.edit.pending() | self.edit.send_word(out)
        }
        let tex = Tex::page(2);
        if self.gone {
            if let Some(e) = &mut self.easel {
                e.leave(out)
            }
            self.prints.gone(out);
            self.edit.word.gone(out);
            if self.made {
                out.push(Upload { tex, what: Fill::Drop });
                self.made = false
            }
            return;
        }
        let Some(e) = self.easel.as_mut().filter(|_| self.print.count > 0) else { return };
        if self.print.full() && !e.canvas.is_busy() {
            self.prints.send(&self.print, e.canvas.layer(1), out)
        }
        self.fresh |= self.print.full() && self.prints.pending();
        self.fresh |= e.uploads(out);
        if !self.made {
            out.push(Upload { tex, what: Fill::Make { w: 256, h: 256, clear: true, smooth: true } });
            self.made = true;
        }
        if self.row < H {
            let tiles = ft_draw::tiled(W, 8, |x, y| easel::chip(self.print.pixel(x, self.row + y)));
            out.push(Upload { tex, what: Fill::Part { x: 0, y: self.row as u16, w: 256, h: 8, tiles } });
            self.row += 8;
            self.fresh = true;
        }
    }
    pub fn top_screen(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Top);
        self.edit.lettering(p);
        if let Some(d) = &mut self.edit.draft {
            d.above(p);
            return;
        }
        let way = kit::ease(self.pan);
        if self.print.full() || way > 0. {
            self.chute(p, libm::roundf(DOWN * (1. - way)))
        }
        if way < 1. {
            self.finder(p, -libm::roundf(252. * way))
        }
        let failed = self.keeper.failed().or(self.last.as_ref().and_then(|k| k.failed()));
        let reason = failed.or(self.failure);
        if let Some(err) = reason {
            let text = match err {
                Error::Full => p.tr("카드 가득 참", "Card full"),
                Error::NoMemory => p.tr("메모리 부족", "Not enough memory"),
                _ if failed.is_some() => p.tr("저장하지 못함", "Not saved"),
                _ => p.tr("사진 없음", "Photo missing"),
            };
            // on the mouth of the machine, or below the glass
            let y = if self.print.full() { 18. } else { 205. };
            kit::label(p, (210., y), 260., text, 0.01);
        }
    }
    /// The machine from the front, with the curtains and what the camera sees behind them
    fn finder(&mut self, p: &mut Pen, up: f32) {
        let r = Rect::new(49., 21. + up, 302., 200.);
        p.l.nine(&pic::BEZEL, Rect::new(17., up, 366., 244.), Rgba::WHITE, 2.);
        if matches!(self.seeing, Seeing::Yes(_)) && self.eye != Eye::Off {
            let uv = corners(Rect::new(18.8, 0., 362.4, 240.));
            p.l.quad(Tex::EYE, Blend::Solid, corners(r), uv, [Rgba::WHITE; 4], [1.; 4]);
        }
        let tint = FABRIC[self.curtain];
        if self.flash > 0. {
            p.l.rect(r, Rgba::WHITE.fade(self.flash * 0.6), 0.)
        }
        // the cloth is pushed together behind the tied curtains
        let wide = 40. * (1. - self.open * self.open * (3. - 2. * self.open));
        if wide > 0.5 {
            let dim = tint.mix(Rgba::BLACK, 0.2);
            for j in 0..4 {
                let x = j as f32 * wide;
                p.l.stretch(&pic::CLOTH, Rect::new(r.x - 9. + x, r.y - 7., wide, 208.), dim, 0.8);
                p.l.stretch(&pic::CLOTH, Rect::new(r.x + r.w + 9. - x - wide, r.y - 7., wide, 208.), dim, 0.8);
            }
        }
        let pull = 6. * self.delay;
        for j in 0..8 {
            p.l.sprite(&pic::VALANCE, 32. + j as f32 * 42., 9. + up, tint, 0.6);
        }
        p.l.sprite(&pic::LEFT, 25. + pull, 6. + up, tint, 0.);
        p.l.sprite(&pic::RIGHT, 320. - pull, 6. + up, tint, 0.);
        let lamp = self.timer.lamp();
        if lamp > 0 {
            p.l.sprite(&pic::LIT, 181., 27. + up, Rgba::WHITE, 0.);
            let at = Rect::new(182., 31. + up, 36., 29.);
            p.t.label(p.l, Font::Title, at, ft_draw::Align::Middle, kit::INK, ["", "1", "2", "3"][lamp])
        }
        if self.print.count > 0 && !self.print.full() {
            let r = Rect::new(304., 158. + up, 76., 57.);
            kit::paper(p, r.inset(-3.), kit::Stock::White, kit::Ruling::Plain, 0.);
            photo(p.l, r);
        }
        if self.reading() {
            kit::label(p, (200., 120. + up), 306., p.tr("읽는 중", "Loading"), -0.02);
        } else if self.blind() && self.live() {
            // the sign of the operator, and what still works
            kit::label(p, (200., 104. + up), 240., p.tr("카메라를 켤 수 없음", "Camera unavailable"), -0.02);
            kit::label(p, (204., 134. + up), 240., p.tr("사진 열기", "Pick photo"), 0.015);
        }
    }
    pub fn panel(&mut self, p: &mut Pen) {
        kit::mat(p, Side::Bottom);
        if self.print.full() {
            self.desk(p);
            if let Some(s) = &mut self.confirm {
                s.draw(p)
            }
            return;
        }
        let keys = {
            p.l.nine(&pic::CASE, Rect::new(1., 0., 318., 211.), Rgba::WHITE, 0.);
            for x in [10., 290.] {
                for y in [9., 170.] {
                    p.l.sprite(&pic::SCREW, x, y, Rgba::WHITE, 0.)
                }
            }
            p.l.sprite(&pic::STARS, 32., 26., Rgba::WHITE, 0.);
            p.l.turned(&pic::HEART, 255., 37., 0.2, 1.15, Rgba::WHITE, 0.);
            p.l.turned(&pic::HEART, 231., 45., -0.3, 0.65, Rgba::WHITE, 0.);
            p.l.sprite(&pic::RACK, 103., 16., Rgba::WHITE, 0.);
            for j in 1..=3 {
                let x = 160. - (j as f32 - 2.) * 33.;
                let lit = self.timer.lamp() == j;
                p.l.sprite(if lit { &pic::LIT } else { &pic::DARK }, x - 19., 19., Rgba::WHITE, 0.);
                p.t.label(
                    p.l,
                    Font::Title,
                    Rect::new(x - 12., 24., 24., 28.),
                    ft_draw::Align::Middle,
                    if lit { kit::INK } else { Rgba::hex(0xffefd6) },
                    ["", "1", "2", "3"][j],
                );
            }
            let down = self.press.feel(Key::Shutter).t;
            p.l.sprite(&pic::COLLAR, 110., 68., Rgba::WHITE, 0.);
            p.l.sprite(&pic::CAP, 120., 71. + down * 5., Rgba::WHITE, 0.);
            p.l.sprite(&pic::METER, 234., 143., Rgba::WHITE, 0.);
            p.t.label(
                p.l,
                Font::Bold,
                Rect::new(237., 144., 40., 29.),
                ft_draw::Align::Middle,
                Rgba::hex(0xffcf68),
                &format!("{} / {}", self.print.count, if self.print.four { 4 } else { 1 }),
            );
            PANEL
        };
        for &(key, r) in keys {
            let text = match key {
                // tr: which camera takes the picture: the two on the outside of the console
                Key::Flip if self.outer => p.tr("바깥쪽", "Outer"),
                // tr: which camera takes the picture: the one above the screen, on the inside
                Key::Flip => p.tr("안쪽", "Inner"),
                // tr: the photo booth's curtain behind the person: the button changes its colour
                Key::Curtain => p.tr("커튼", "Curtain"),
                // tr: opens the prints for drawing on them and for stickers
                Key::Number if self.print.count > 0 => p.tr("꾸미기", "Decorate"),
                // tr: four pictures on the strip, the other choice is Single
                Key::Number if self.print.four => p.tr("네 컷", "Four"),
                // tr: one large picture, the other choice is Four
                Key::Number => p.tr("한 장", "Single"),
                // tr: no filter: the picture as the camera sees it
                Key::Original => p.tr("원본", "Original"),
                // tr: the shutter button: starts the countdown
                Key::Shutter => p.tr("찍기", "Shoot"),
                Key::Card => p.tr("사진 열기", "Pick photo"),
                _ => continue,
            };
            if key == Key::Shutter && matches!(self.timer, Timer::Shot(_)) {
                continue;
            }
            if key == Key::Shutter && self.blind() {
                let (x, y) = (142., 98. + self.press.feel(key).t * 5.);
                p.l.rect(Rect::new(x + 1., y + 2., 36., 27.), Rgba::BLACK.fade(0.3), 0.);
                p.l.rect(Rect::new(x, y, 36., 27.), Rgba::hex(0xfff8e6), 0.);
                p.l.shade(Rect::new(x + 3., y + 3., 30., 21.), Rgba::hex(0x6fc3e6), Rgba::hex(0xd9f0ee), 0.);
                p.l.rect(Rect::new(x + 23., y + 6., 5., 5.), Rgba::hex(0xffd23f), 0.);
                for (i, h) in [5., 8., 10., 9., 7., 5., 4., 5., 7., 6.].into_iter().enumerate() {
                    p.l.rect(Rect::new(x + 3. + i as f32 * 3., y + 24. - h, 3., h), Rgba::hex(0x3f9a78), 0.)
                }
                continue;
            }
            if key == Key::Shutter {
                let text =
                    // tr: stops the countdown
                    if matches!(self.timer, Timer::Count(_) | Timer::Dry) { p.tr("취소", "Cancel") } else { text };
                p.t.label(
                    p.l,
                    Font::Bold,
                    Rect::new(132., 96. + self.press.feel(key).t * 5., 56., 27.),
                    ft_draw::Align::Middle,
                    Rgba::WHITE,
                    text,
                );
                continue;
            }
            // the pencil goes round what is switched on
            let round = (key == Key::Original && self.original) as u8 as f32;
            kit::button_with(p, r, text, self.press.feel(key), round);
        }
        self.bar.draw(p);
        if let Some(s) = &mut self.confirm {
            s.draw(p)
        }
    }
}
