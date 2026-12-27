// SPDX-License-Identifier: GPL-3.0-only
//! Pages with everything a list can hold: each kind of picture, blending, clip, nines, letters, copies of every size, light.
use crate::common::{ball, slab, Maker, Shape};
use ft_draw::{asset, asset::Kind, list, Blend, Camera, Fill, List, Look, Mat, Nine, Rect, Rgba, Sprite, Tex, Upload};
use ft_image::tile::morton;
use ft_pages::Step;
use std::sync::Arc;

const WHITE: Rgba = Rgba::WHITE;
const KINDS: [Kind; 13] = [
    Kind::Rgba8,
    Kind::Rgb8,
    Kind::Rgba5551,
    Kind::Rgb565,
    Kind::Rgba4,
    Kind::La8,
    Kind::L8,
    Kind::A8,
    Kind::La4,
    Kind::L4,
    Kind::A4,
    Kind::Etc1,
    Kind::Etc1A4,
];
// entries of the group that follow the kinds
const WRAP: Tex = Tex::asset(0, 13);
const STRIPES: Tex = Tex::asset(0, 14);
const HARD: Tex = Tex::asset(0, 15);
const ROOM: Tex = Tex::asset(0, 16);
const PLATE: Tex = Tex::asset(0, 17);
const DOME: Tex = Tex::asset(0, 18);
const DOTS: Tex = Tex::asset(0, 19);
/// Another group, to be replaced and dropped
const OTHER: Tex = Tex::asset(3, 0);

/// A letter F on a slope of colours, so that turned or mirrored pictures give themselves away
fn sign(x: usize, y: usize) -> [u8; 4] {
    let ink = (6..10).contains(&x) && (5..27).contains(&y)
        || (6..24).contains(&x) && (5..9).contains(&y)
        || (6..18).contains(&x) && (14..18).contains(&y);
    let rim = x % 31 == 0 || y % 31 == 0;
    match (ink, rim) {
        (true, _) => [255, 250, 235, 255],
        (_, true) => [20, 30, 200, 255],
        _ => [x as u8 * 8, 200 - y as u8 * 6, 90, 60 + 4 * (x + y / 2) as u8],
    }
}
fn chance(n: &mut u32) -> u32 {
    *n = n.wrapping_mul(1664525).wrapping_add(1013904223);
    *n >> 8
}
fn encode(kind: Kind, w: usize, h: usize, f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    let mut seed = 7;
    if let Kind::Etc1 | Kind::Etc1A4 = kind {
        // blocks of chance with two colours each; bit 33 off, so that no sum can run over
        let size = if kind == Kind::Etc1 { 8 } else { 16 };
        let mut d: Vec<u8> = (0..w * h / 16 * size).map(|_| chance(&mut seed) as u8).collect();
        d.chunks_exact_mut(size).for_each(|b| b[size - 4] &= !2);
        return d;
    }
    let mut bits = 0;
    for y in 0..h {
        for x in 0..w {
            let (i, c) = (morton(x, y, w), f(x, y));
            let [r, g, b, a] = c.map(|v| v as u16);
            let l = (r * 3 + g * 5 + b * 2) / 10;
            let (n, v): (usize, u32) = match kind {
                Kind::Rgba8 => (4, u32::from_be_bytes(c)),
                Kind::Rgb8 => (3, u32::from_be_bytes([0, c[0], c[1], c[2]])),
                Kind::Rgba5551 => (2, (r >> 3 << 11 | g >> 3 << 6 | b >> 3 << 1 | a >> 7) as u32),
                Kind::Rgb565 => (2, (r >> 3 << 11 | g >> 2 << 5 | b >> 3) as u32),
                Kind::Rgba4 => (2, (r >> 4 << 12 | g >> 4 << 8 | b >> 4 << 4 | a >> 4) as u32),
                Kind::La8 => (2, (l << 8 | a) as u32),
                Kind::L8 => (1, l as u32),
                Kind::A8 => (1, a as u32),
                Kind::La4 => (1, (l >> 4 << 4 | a >> 4) as u32),
                _ => {
                    let v = if kind == Kind::L4 { l } else { a } >> 4;
                    out[i / 2] |= (v as u8) << (4 * (i & 1));
                    bits = 4;
                    continue;
                }
            };
            bits = 8 * n;
            out[n * i..][..n].copy_from_slice(&v.to_le_bytes()[..n]);
        }
    }
    out.truncate(w * h * bits / 8);
    out
}
fn stripes(x: usize, y: usize) -> [u8; 4] {
    let (dx, dy) = (x as i32 - 64, y as i32 - 64);
    let ring = (dx * dx + dy * dy).isqrt() / 6 % 2 == 0;
    [if ring { 230 } else { 40 }, (x * 2) as u8, if y / 2 % 2 == 0 { 220 } else { 60 }, 255]
}
/// A mirror ball in a room with a window at the upper left
fn room(x: usize, y: usize) -> [u8; 4] {
    if (10..26).contains(&x) && (8..24).contains(&y) && x != 18 {
        [255, 250, 240, 255]
    } else {
        [50 + x as u8, 50 + y as u8 / 2, 110 - y as u8, 255]
    }
}
fn group() -> Vec<u8> {
    let mut m = Maker::new();
    for k in KINDS {
        m.raw(k, asset::SMOOTH, 32, 32, encode(k, 32, 32, sign));
    }
    let wrapping = encode(Kind::Rgba8, 32, 32, sign);
    m.raw(Kind::Rgba8, asset::SMOOTH | asset::WRAP_X | asset::WRAP_Y, 32, 32, wrapping);
    m.picture(128, 128, asset::SMOOTH | asset::SMALLER, stripes);
    m.raw(Kind::Rgba4, 0, 16, 64, encode(Kind::Rgba4, 16, 64, |x, y| sign(x * 2, y / 2)));
    m.raw(Kind::Rgb8, asset::SMOOTH, 64, 64, encode(Kind::Rgb8, 64, 64, room));
    let mut plate = Shape::default();
    plate.net(24, 24, |u, v| slab(u, v, [10.0, 6.4, 0.8], 0.4, [255, 255, 255, 120]));
    m.mesh(&plate.corners, &plate.numbers, &[]);
    let mut dome = Shape::default();
    dome.net(32, 20, |u, v| ball(u, v, 2.0, [206, 92, 66, 255]));
    let solid = dome.numbers.split_off(0);
    dome.net(32, 20, |u, v| ball(u, v, 2.4, [200, 226, 232, 24]));
    m.mesh(&dome.corners, &solid, &dome.numbers);
    // round cells for nines, 1 point of frame
    m.picture(32, 32, asset::SMOOTH, |x, y| {
        let far = |v: usize| (v as f32 - 11.5).abs() - 6.0;
        let d = far(x).max(0.0).hypot(far(y).max(0.0)) - 5.0;
        let c = if x % 4 == 0 || y % 4 == 0 { [120, 60, 40] } else { [250, 220, 160] };
        [c[0], c[1], c[2], ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u8]
    });
    m.file()
}
fn other(c: [u8; 4]) -> Vec<u8> {
    Maker::new().picture(16, 16, 0, |x, y| if (x + y) % 5 == 0 { WHITE.0 } else { c }).file()
}
fn sprite(tex: Tex, w: u16, h: u16) -> Sprite {
    Sprite { tex, x: 0, y: 0, w, h, scale: 1 }
}

/// Every kind of picture: point by point, twice as large, turned
fn kinds(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x30506A));
    l.shade(Rect::new(0., 0., wide, 240.), Rgba::hex(0x4C7090), Rgba::hex(0x182C3C), 4.0);
    for i in 0..KINDS.len() {
        let s = sprite(Tex::asset(0, i as u16), 32, 32);
        let (x, y) = ((i % 6) as f32 * wide / 6.0 + 2., (i / 6) as f32 * 80.0 + 2.);
        let c = if i % 2 == 0 { WHITE } else { Rgba([255, 200, 120, 230]) };
        l.sprite(&s, x, y, c, 0.0);
        l.stretch(&s, Rect::new(x + 4., y + 34., 42.5, 42.5), c, 2.0);
        l.turned(&s, x + 40., y + 18., 0.5 + i as f32, 0.6, c, -2.0);
    }
    l.stretch(&sprite(HARD, 16, 64), Rect::new(wide * 0.4, 170., 50., 66.), WHITE, 0.0);
    // wraps in both directions
    let to = [(wide * 0.6, 168.), (wide - 6., 172.), (wide * 0.6 + 8., 232.), (wide - 2., 238.)];
    l.quad(WRAP, Blend::Alpha, to, [(-20., -10.), (100., -10.), (-20., 60.), (100., 60.)], [WHITE; 4], [0.0; 4]);
}
/// Four ways to mix, with and without a picture, and one that holds only opacity
fn blendings(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x808080));
    for i in 0..8 {
        let v = i as u8 * 36;
        l.shade(
            Rect::new(i as f32 * wide / 8., 0., wide / 8., 240.),
            Rgba([v, 255 - v, 90, 255]),
            Rgba([255, v / 2, v, 255]),
            0.0,
        );
    }
    for (i, b) in [Blend::Solid, Blend::Alpha, Blend::Add, Blend::Multiply].into_iter().enumerate() {
        l.blend(b);
        let y = 4. + i as f32 * 60.;
        for j in 0..4 {
            let c = Rgba([230, 160, 60, 255]).fade(1.0 - j as f32 * 0.3);
            let x = |k: usize| wide * (k * 4 + j) as f32 / 12.0 + 1.0;
            l.shade(Rect::new(x(0), y, 24., 40.), c, Rgba([40, 90, 250, c.0[3]]), 0.0);
            l.sprite(&sprite(Tex::asset(0, 0), 24, 32), x(1), y, c, 0.0);
            l.sprite(&sprite(Tex::asset(0, 7 + 3 * (j as u16 % 2)), 24, 32), x(2), y, c, 0.0);
            // corners of four colours
            let to = [(x(j), y + 43.), (x(j) + 24., y + 41.), (x(j) + 3., y + 55.), (x(j) + 20., y + 57.)];
            let four = [Rgba([255, 0, 0, 255]), Rgba([0, 255, 0, 200]), Rgba([0, 0, 255, 60]), WHITE];
            l.quad(Tex::NONE, b, to, [(0., 0.); 4], four, [0.0; 4]);
        }
    }
}
/// Nines, clips, letters, clean edges, depth
fn flat(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x2E7662));
    l.shade(Rect::new(-8., 0., wide + 16., 240.), Rgba::hex(0x3B8A74), Rgba::hex(0x235C4D), 8.0);
    let cell = Sprite { tex: DOTS, x: 1, y: 1, w: 22, h: 22, scale: 1 };
    let nine = |edge, repeat| Nine { sprite: cell, edge: [edge; 4], repeat };
    l.nine(&nine(7, true), Rect::new(6., 6., 99., 61.), WHITE, 0.0);
    l.nine(&nine(7, false), Rect::new(110., 6.5, 60.25, 40.), WHITE, 2.0);
    l.nine(&nine(7, false), Rect::new(110., 54., 9., 14.), WHITE, 0.0);
    for i in 0..5 {
        l.turned(&cell, 190. + 26. * i as f32, 30., i as f32 * 0.35, 1.0 + 0.1 * i as f32, WHITE, i as f32 * 2.0 - 4.0);
    }
    // clips: in the middle, over the right and the lower edge, one on top of the other
    for (i, r) in [[20., 80., 70., 40.], [wide - 40., 60., 90., 60.], [130., 200., 60., 90.], [0., 100., 13., 9.]]
        .into_iter()
        .enumerate()
    {
        l.clip(Some(Rect::new(r[0], r[1], r[2], r[3])));
        l.rect(Rect::new(0., 0., 400., 240.), Rgba::hex(0xD8C49A), 0.0);
        l.sprite(&sprite(STRIPES, 128, 128), r[0] - 20., r[1] - 10., WHITE.fade(0.8), i as f32);
    }
    l.clip(None);
    // the page of letters as it is and smaller
    let page = Sprite { tex: Tex::letters(2), x: 0, y: 0, w: 100, h: 60, scale: 1 };
    l.sprite(&page, 100., 80., Rgba::hex(0x10201C), 0.0);
    l.sprite(&page, 102., 142., Rgba::hex(0xFFE0A0), 3.0);
    l.stretch(&page, Rect::new(8., 150., 84., 50.), WHITE, 0.0);
    let s = Sprite { tex: STRIPES, x: 0, y: 0, w: 128, h: 128, scale: 2 };
    l.card(STRIPES, list::corners(&s, 250., 190., 0.2, 1.0), list::texels(&s), WHITE, [0.0, 4.0, 0.0, 4.0]);
    l.stretch(&sprite(OTHER, 16, 16), Rect::new(wide - 34., 204., 32., 32.), WHITE, 0.0);
}
/// One picture in many sizes, with its smaller copies; covers and sleeves
fn sizes(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x202024));
    let mut x = 3.0;
    for (i, k) in [0.9, 0.61, 0.5, 0.31, 0.25, 0.13, 0.0625, 0.03].into_iter().enumerate() {
        let r = |y: f32, s: f32| Rect::new(x, y, s, s);
        l.stretch(&sprite(STRIPES, 128, 128), r(3., 128. * k), WHITE, 0.0);
        l.stretch(&sprite(Tex::COVER, 256, 256), r(130., 190. * k * 0.55), WHITE, 0.0);
        l.stretch(&sprite(Tex::sleeve(i as u16 % 2), 128, 128), r(238. - 60. * k, 56. * k), WHITE, 0.0);
        x += (128. * k + 3.).min(wide * 0.3);
    }
    l.stretch(&sprite(Tex::COVER_OLD, 256, 256), Rect::new(wide - 60., 180., 50., 50.), WHITE, 0.0);
}
fn camera(view: Mat) -> Camera {
    Camera { view, fov: 0.42, near: 4., far: 80., glass: 24., eyes: 1.6 }
}
fn tilted(x: f32, y: f32, z: f32) -> Mat {
    Mat::moved(x, y, z) * Mat::turn_x(-0.5) * Mat::turn_y(-0.6) * Mat::turn_z(0.2)
}
/// Solid things under the painted light: near and far, through each other, clipped, three cameras in one frame
fn solids(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x6A5040));
    l.shade(Rect::new(0., 0., wide, 240.), Rgba::hex(0x9A7860), Rgba::hex(0x503828), 0.0);
    l.camera(camera(Mat::moved(0., 0., -26.)));
    l.look(&Look::PAINTED);
    l.mesh(PLATE, 0, STRIPES, &tilted(-3., 1.5, 0.), WHITE);
    l.mesh(PLATE, 0, Tex::NONE, &(tilted(-2., 0.5, -1.) * Mat::turn_y(1.4)), Rgba::hex(0x4A80C0));
    l.mesh(DOME, 0, Tex::NONE, &Mat::moved(3.8, 2.2, 0.), WHITE);
    l.mesh(DOME, 0, Tex::NONE, &(Mat::moved(5.2, 2.2, -2.) * Mat::scale(1.0, 0.6, 1.4)), Rgba::hex(0xE0E0E0));
    l.mesh(DOME, 1, Tex::NONE, &Mat::moved(3.8, 2.2, 0.), WHITE);
    l.rect(Rect::new(10., 150., wide - 20., 4.), Rgba::hex(0x20E0A0), 0.0);
    // the same places again, in front of all that
    l.camera(camera(Mat::moved(0., 1., -34.) * Mat::turn_y(0.3)));
    l.mesh(DOME, 0, Tex::asset(0, 3), &Mat::moved(-4., -4.5, 0.), WHITE);
    l.mesh(PLATE, 0, Tex::asset(0, 7), &(tilted(3., -4., 0.) * Mat::scale(0.6, 0.6, 0.6)), Rgba::hex(0xF0C050));
    l.clip(Some(Rect::new(wide - 70., 130., 200., 60.)));
    l.camera(camera(Mat::moved(0., 0., -14.)));
    l.mesh(PLATE, 0, ROOM, &Mat::moved(2.5, -2., 0.), WHITE.fade(0.5));
    l.mesh(DOME, 1, Tex::NONE, &Mat::moved(4., -2., 1.), WHITE.fade(0.7));
    l.clip(None);
}
/// Glossy things in a room, metal and lacquer, glass before glass
fn shiny(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x18181C));
    l.shade(Rect::new(0., 0., wide, 240.), Rgba::hex(0x3A3A44), Rgba::hex(0x101014), 6.0);
    l.camera(camera(Mat::moved(0., 0., -26.)));
    let metal = Look { room: ROOM, mirror: 0.8, facing: 1.0, shine: 0.9, power: 12.0, ..Look::PAINTED };
    let lacquer = Look { room: ROOM, shine: 0.6, power: 60.0, key: [0.5, 0.5, 0.7], ..Look::PAINTED };
    let glass = Look { room: ROOM, mirror: 0.9, facing: 0.05, shine: 1.0, power: 90.0, ..Look::PAINTED };
    l.look(&metal);
    l.mesh(DOME, 0, Tex::NONE, &Mat::moved(-5., 2.2, 0.), WHITE);
    l.mesh(PLATE, 0, Tex::NONE, &(tilted(-3.5, -2.8, 0.) * Mat::scale(0.7, 0.7, 0.7)), Rgba::hex(0xD0D4DC));
    l.look(&lacquer);
    l.mesh(DOME, 0, Tex::NONE, &(Mat::moved(0.5, 2.2, 0.) * Mat::scale(1.3, 1.0, 1.0)), WHITE);
    l.mesh(PLATE, 0, STRIPES, &(tilted(3.8, -2.6, 0.) * Mat::scale(0.7, 0.7, 0.7)), WHITE);
    l.look(&glass);
    l.mesh(DOME, 1, Tex::NONE, &Mat::moved(5.0, 1.8, 0.), WHITE);
    l.mesh(
        DOME,
        1,
        Tex::NONE,
        &(Mat::moved(5.8, 0.6, 1.) * Mat::turn_x(0.4) * Mat::scale(0.5, 0.5, 0.5)),
        Rgba([255, 180, 180, 200]),
    );
    // the lacquer once more after the glass, and glass that wears a picture
    l.mesh(DOME, 1, Tex::asset(0, 0), &(Mat::moved(-0.4, -1.8, 1.) * Mat::scale(0.6, 0.6, 0.6)), WHITE);
    l.look(&lacquer);
    l.mesh(DOME, 0, Tex::NONE, &(Mat::moved(-1.2, 0.2, 1.) * Mat::scale(0.3, 0.3, 0.3)), Rgba::hex(0x60C080));
}
/// What a page of the drawer paints itself: large and small, clear points, a picture as large as the screen
fn painted(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x705038));
    l.sprite(&sprite(Tex::EYE, 400, 240), 0., 0., WHITE, 0.0);
    let at = |x: f32| x * wide / 400.;
    l.sprite(&sprite(Tex::page(0), 128, 64), 10., 10., WHITE, 0.0);
    l.stretch(&sprite(Tex::page(0), 128, 64), Rect::new(at(150.), 6., at(230.), 90.), WHITE, 2.0);
    l.stretch(&sprite(Tex::page(1), 32, 32), Rect::new(10., 90., 96., 96.), WHITE, 0.0);
    l.turned(&sprite(Tex::page(1), 32, 32), at(200.), 150., 0.4, 2.0, WHITE.fade(0.8), -3.0);
    l.stretch(&sprite(Tex::page(2), 16, 16), Rect::new(at(300.), 110., 60., 60.), WHITE, 0.0);
    l.stretch(&sprite(Tex::page(27), 8, 8), Rect::new(at(300.), 180., 60., 50.), WHITE, 0.0);
}
/// More orders than any screen of the player has: none in a row share their picture.
fn many(l: &mut List, wide: f32) {
    l.clear(Rgba::hex(0x404048));
    for i in 0..400 {
        let s = sprite(Tex::asset(0, i % 13), 8 + i % 25, 16);
        l.sprite(&s, (i % 30) as f32 * wide / 30., (i / 30) as f32 * 12., WHITE, (i % 7) as f32);
    }
}

fn letters(x: u16, y: u16, w: u16, h: u16, f: impl Fn(u16, u16) -> u8) -> Upload {
    let rows = (0..h).flat_map(|j| (0..w).map(move |i| (i, j))).map(|(i, j)| f(x + i, y + j)).collect();
    Upload { tex: Tex::letters(2), what: Fill::Letters { x, y, w, h, rows } }
}
fn make(tex: Tex, w: u16, h: u16, clear: bool, smooth: bool) -> Upload {
    Upload { tex, what: Fill::Make { w, h, clear, smooth } }
}
fn part(tex: Tex, clear: bool, [x, y, w, h]: [u16; 4], f: impl Fn(usize, usize) -> [u8; 4]) -> Upload {
    let kind = if clear { Kind::Rgba5551 } else { Kind::Rgb565 };
    let tiles = encode(kind, w as usize, h as usize, |i, j| f(x as usize + i, y as usize + j));
    Upload { tex, what: Fill::Part { x, y, w, h, tiles } }
}
fn cover(tex: Tex, side: usize, tint: u8) -> Upload {
    let paint = |x: usize, y: usize| {
        let [r, g, b, a] = stripes(x * 128 / side, y * 128 / side);
        [r ^ tint, g, b, a]
    };
    Upload { tex, what: Fill::Tiles(Arc::new(encode(Kind::Rgb565, side, side, paint))) }
}
/// What the renderer gets, one step after the other. Groups and pictures stay for the steps that follow.
pub fn all() -> Vec<Step> {
    let step = |f: fn(&mut List, f32), g: fn(&mut List, f32), depth: f32| {
        let mut s = Step { depth, ..Step::default() };
        f(&mut s.top, 400.);
        g(&mut s.low, 320.);
        s
    };
    let mut first = step(kinds, kinds, 0.0);
    first.groups = vec![(0, group()), (3, other([200, 60, 60, 255]))];
    let mut third = step(flat, flat, 0.0);
    let slope = |x: u16, y: u16| if (x + 2 * y) % 16 < 5 { 255 } else { (x * 2) as u8 };
    third.uploads =
        vec![letters(0, 0, 100, 60, slope), letters(13, 11, 30, 21, |x, y| if (x ^ y) & 1 == 0 { 0 } else { 255 })];
    let mut again = step(flat, blendings, 1.0);
    again.groups = vec![(3, other([60, 200, 90, 255]))];
    let mut covers = step(sizes, sizes, 0.0);
    // more than one frame may take
    covers.uploads =
        vec![cover(Tex::COVER, 256, 0), cover(Tex::sleeve(0), 128, 0x60), cover(Tex::sleeve(1), 128, 0xA0)];
    covers.gone = vec![3];
    let mut own = step(painted, painted, 0.0);
    let [large, small, black, gone] = [0, 1, 2, 27].map(Tex::page);
    let points =
        |x: usize, y: usize| [sign(x, y)[0], sign(x, y)[1], sign(x, y)[2], if (x + y) % 9 < 6 { 255 } else { 0 }];
    own.uploads = vec![
        make(Tex::EYE, 512, 256, false, false),
        part(Tex::EYE, false, [0, 0, 400, 240], |x, y| {
            [x as u8, y as u8, if (x ^ y) & 8 == 0 { 200 } else { 60 }, 255]
        }),
        make(large, 128, 64, false, true),
        part(large, false, [0, 0, 128, 64], stripes),
        make(small, 64, 32, true, false),
        part(small, true, [0, 0, 24, 32], points),
        part(small, true, [24, 8, 8, 16], points),
        make(black, 16, 16, false, false),
        make(gone, 8, 8, false, false),
    ];
    // the next frame writes into what the last one has just shown, takes away, and puts other shapes in the same places
    let mut other = step(painted, painted, 0.7);
    other.uploads = vec![
        part(large, false, [40, 16, 48, 32], |x, y| sign((x - 40) % 32, y - 16)),
        part(Tex::EYE, false, [392, 232, 8, 8], |_, _| WHITE.0),
        make(small, 32, 1024, true, true),
        part(small, true, [0, 0, 32, 32], points),
        Upload { tex: gone, what: Fill::Drop },
        make(black, 16, 8, true, false),
        cover(black, 128, 0x40),
    ];
    let mut last = step(sizes, flat, 0.3);
    // the next song: the cover that was there moves to the other place
    last.uploads = vec![cover(Tex::COVER_OLD, 256, 0), cover(Tex::COVER, 256, 0xFF)];
    // as the player begins: a colour, and nothing on it
    let mut nothing = step(|_, _| {}, |_, _| {}, 0.0);
    nothing.top.clear(Rgba([40, 60, 90, 255]));
    vec![
        first,
        step(blendings, blendings, 0.0),
        third,
        again,
        covers,
        step(solids, solids, 0.0),
        step(solids, shiny, 1.0),
        step(shiny, solids, 0.0),
        step(shiny, kinds, 0.6),
        step(many, many, 1.0),
        own,
        other,
        last,
        nothing,
    ]
}
