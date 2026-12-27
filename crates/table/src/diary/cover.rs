// SPDX-License-Identifier: GPL-3.0-only
//! The front of the exercise book: the same one that lies in the drawer, with the name of whoever writes in it.
use super::*;
use ft_draw::{Rgba, Type};

const PIC: &ft_draw::Sprite = &art::diary::COVER;
/// Where the name begins on the picture, the line under it, and the room it has
const NAME: (f32, f32, f32) = (70., 195.5, 98.);
/// The lower screen looks at it so much nearer.
const NEAR: f32 = 320. / 188.;
/// The panel for the name on the lower screen
pub(super) const PANEL: Rect = Rect::new(46., 126., 252., 53.);
const RED: Rgba = Rgba::hex(0xb03a22);

/// Handwriting that lies on something: `on` says where a point of it is seen.
fn written(p: &mut Pen, s: &str, (x, y): (f32, f32), size: f32, c: Rgba, on: &impl Fn(f32, f32) -> (f32, f32)) {
    p.t.draw_on(p.l, Font::Pen, c, s, &|a, b| {
        let (x, y) = on(x + a * size, y + b * size);
        (x, y, 0.)
    });
}
fn fits(t: &Type, s: &str, room: f32, most: f32) -> f32 {
    (room / t.width(Font::Pen, s).max(1) as f32).min(most)
}
/// The cover above, on its hinge at `g`: shut when `c` is 1, upright when it is 0
pub(super) fn swing(p: &mut Pen, g: f32, c: f32, s: f32, owner: &Writer) {
    let (w, h) = (PIC.w as f32, PIC.h as f32);
    let on = |u: f32, v: f32| {
        let near = 1. + 0.16 * s * u / w;
        (g + u * c * near, 117. + (v - h / 2.) * near)
    };
    let at = [on(0., 0.), on(w, 0.), on(0., h), on(w, h)];
    if s > 0.01 {
        // what it keeps the lamp from
        let r = Rect::new(g + 3., 14., (w * c * 1.15).min(182.), 206.);
        p.l.rect(r, Rgba([48, 34, 12, (60. * c) as u8]), 0.);
    }
    let tint = Rgba::WHITE.mix(Rgba::hex(0x9c8a60), s * 0.4);
    if s > 0.01 {
        p.l.card(PIC.tex, at, ft_draw::texels(PIC), tint, [0.; 4]);
    } else {
        p.l.sprite(PIC, g, 8., Rgba::WHITE, 0.);
    }
    let foot = p.t.line(Font::Pen).1 as f32;
    let title = p.tr("그림일기", "Picture diary");
    let size = fits(p.t, title, 126., 1.6);
    let x = 99.5 - p.t.width(Font::Pen, title) as f32 * size / 2.;
    // twice, a little aside: the thick brush of whoever painted the plate
    for d in [0., 0.9] {
        written(p, title, (x + d, 38.5 - foot * size), size, RED, &on);
    }
    let (x, y, room) = NAME;
    let small = p.tr("이름", "Name");
    let k = (34. / p.t.width(Font::Small, small).max(1) as f32).min(1.);
    p.t.draw_on(p.l, Font::Small, RED, small, &|a, b| {
        let (x, y) = on(32. + a * k, 184. + b * k);
        (x, y, 0.)
    });
    let name = owner.editor.text();
    if !name.is_empty() {
        let size = fits(p.t, name, room, 1.15);
        written(p, name, (begins(p, name, size, x, room), y - foot * size), size, kit::INK, &on);
    }
}
/// A name that is read from the right ends at the left: it stands at the other end of its line.
fn begins(p: &Pen, name: &str, size: f32, x: f32, room: f32) -> f32 {
    if ft_text::turn::from_right(name) || name.is_empty() && p.from_right() {
        x + room - 2. - p.t.width(Font::Pen, name) as f32 * size
    } else {
        x + 2.
    }
}
/// The lower half of the same cover under the hand. `up`: the panel with the name has come up to make room for the keys.
pub(super) fn near(p: &mut Pen, c: f32, up: f32, owner: &Writer, writes: bool) {
    let from = 99.6 + 72. * up;
    let (w, h) = (PIC.w as f32, PIC.h as f32);
    let s = libm::sqrtf(1. - c * c);
    let on = |u: f32, v: f32| {
        let near = 1. + 0.14 * s * u / w;
        (u * NEAR * c * near, 100. + ((v - from) * NEAR - 100.) * near)
    };
    let at = [on(0., from), on(w, from), on(0., h), on(w, h)];
    let (u, v) = (PIC.x as f32, PIC.y as f32);
    let uv = [(u, v + from), (u + w, v + from), (u, v + h), (u + w, v + h)];
    let tint = Rgba::WHITE.mix(Rgba::hex(0x9c8a60), s * 0.4);
    let foot_of = at[2].1;
    if s < 0.01 {
        p.l.rect(Rect::new(0., foot_of, 320., 3.), Rgba([4, 24, 20, 110]), 0.);
    }
    p.l.quad(PIC.tex, Blend::Solid, at, uv, [tint; 4], [0.; 4]);
    let (x, y, room) = NAME;
    let small = p.tr("이름", "Name");
    let k = (56. / p.t.width(Font::Title, small).max(1) as f32).min(1.) / NEAR;
    p.t.draw_on(p.l, Font::Title, RED, small, &|a, b| {
        let (x, y) = on(32.5 + a * k, 183.5 + b * k);
        (x, y, 0.)
    });
    let name = owner.editor.text();
    let foot = p.t.line(Font::Pen).1 as f32;
    let size = fits(p.t, name, room - 6., 1.05);
    let from = begins(p, name, size, x, room);
    written(p, name, (from, y - foot * size), size, kit::INK, &on);
    if writes {
        let wide = p.t.width(Font::Pen, name) as f32 * size;
        let x = if from > x + 2. { from - 2. } else { x + 3. + wide };
        let ((x, a), (_, b)) = (on(x, y - 16.), on(x, y + 1.));
        p.l.rect(Rect::new(libm::roundf(x), a, 1., b - a), kit::BLUE, 0.);
    }
}
