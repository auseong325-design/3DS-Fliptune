// SPDX-License-Identifier: MIT
//! The town moves on every picture. Its indexed dots are already in the atlas,
//! so only a new score, prompt or song has to go through the telephone's LCD.
use super::{art, Easel, Lie, Mat, Rgba, FACE, PLAY};
use ft_draw::{Blend, Sprite};
use ft_toys::handset::FlightPiece;

// In the order of the skin, from ART_CLOUD through ART_PLANE9.
const PICTURES: [Sprite; 20] = [
    art::CLOUD,
    art::FAR,
    art::ROOF0,
    art::ROOF1,
    art::ROOF2,
    art::ROOF3,
    art::WASH0,
    art::WASH1,
    art::WASH2,
    art::WASH3,
    art::PLANE0,
    art::PLANE1,
    art::PLANE2,
    art::PLANE3,
    art::PLANE4,
    art::PLANE5,
    art::PLANE6,
    art::PLANE7,
    art::PLANE8,
    art::PLANE9,
];

pub(super) fn moving(r: &Lie) -> bool {
    let v = r.view();
    let d = &v.display;
    d.screen == PLAY && d.plane < 3 && d.paused == 0 && v.lid.a == 155.0 && v.roll.a == 90.0
}

pub(super) fn draw(r: &Lie, e: &mut Easel, head: &Mat, light: Rgba) {
    let on = e.eye.before(head);
    // The same four corners as screen(True) in art/lying/make.py. Clip in LCD
    // coordinates before projecting, so both eyes see the strips untouched.
    let at = |x: f32, y: f32| e.eye.spot(&on, [1.99 - y * (3.98 / 146.0), 2.77 - x * (5.30 / 195.0), -0.185]);
    let mut put = |s: Sprite, x: f32, y: f32, w: f32, h: f32, colour: Rgba| {
        let (left, top) = (x.max(0.0), y.max(14.0));
        let (right, bottom) = ((x + w).min(195.0), (y + h).min(132.0));
        if left >= right || top >= bottom {
            return;
        }
        let uv = |x0: f32, y0: f32| {
            let offset = if s == art::WHITE { (1.0, 1.0) } else { (x0 - x, y0 - y) };
            (s.x as f32 + offset.0, s.y as f32 + offset.1)
        };
        // The quads are affine. Short spans keep the scenery on the glass even at a slant.
        let mut l = left;
        while l < right {
            let r = (l + 48.0).min(right);
            let mut t = top;
            while t < bottom {
                let b = (t + 48.0).min(bottom);
                let p = [at(l, t), at(r, t), at(l, b), at(r, b)];
                let uv = [uv(l, t), uv(r, t), uv(l, b), uv(r, b)];
                e.l.quad(s.tex, Blend::Alpha, p.map(|q| (q.0, q.1)), uv, [colour; 4], p.map(|q| q.2));
                t = b;
            }
            l = r;
        }
    };
    let mut parts = [FlightPiece::default(); 32];
    for a in r.flight(&mut parts) {
        let (x, y) = (a.x as f32 / 120.0, a.y as f32 / 120.0);
        if let Some(&s) = PICTURES.get(a.pic as usize) {
            put(s, x, y, s.w as f32, s.h as f32, light);
        } else if a.pic == 20 {
            put(art::WHITE, x, y, 1.0, a.h as f32, Rgba::hex(0x74686F));
        } else {
            put(art::WHITE, x, y, 2.0, 2.0, light);
        }
    }
    if r.view().display.plane == 0 {
        let ready = Sprite { tex: FACE, x: 45, y: 92, w: 104, h: 20, scale: 1 };
        put(ready, 45.0, 92.0, 104.0, 20.0, light);
    }
}
