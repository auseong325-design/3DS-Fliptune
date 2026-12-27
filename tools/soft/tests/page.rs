// SPDX-License-Identifier: MIT
//! One page with everything a list can hold. `shots/soft-*.png` are for looking at.
mod common;
use common::*;
use ft_draw::{
    asset, list, Align, Blend, Camera, Fill, Font, Group, List, Look, Mat, Nine, Rect, Rgba, Sprite, Tex, Type, Upload,
};
use ft_soft::{Chip, Image};
use std::path::PathBuf;

fn shots() -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shots");
    std::fs::create_dir_all(&p).unwrap();
    p
}
const PAGE: Tex = Tex::asset(0, 0);
const ROOM: Tex = Tex::asset(0, 1);
const CHECKS: Tex = Tex::asset(0, 2);
const SLAB: Tex = Tex::asset(0, 3);
const BALL: Tex = Tex::asset(0, 4);
const CARD: Sprite = Sprite { tex: PAGE, x: 2, y: 2, w: 24, h: 24, scale: 1 };
const CELLS: Sprite = Sprite { tex: PAGE, x: 34, y: 2, w: 17, h: 17, scale: 1 };
const DISC: Sprite = Sprite { tex: PAGE, x: 2, y: 34, w: 28, h: 28, scale: 1 };
const GLOW: Sprite = Sprite { tex: PAGE, x: 34, y: 34, w: 28, h: 28, scale: 1 };

#[test]
fn wide_keeps_every_dot_and_both_clip_edges() {
    let mut chip = Chip::new();
    let mut l = List::default();
    l.clear(Rgba::BLACK);
    let mut t = Type::new();
    t.add(Font::Body, std::fs::read(shots().join("../assets/fonts/body.ftf")).unwrap()).unwrap();
    l.clip(Some(Rect::new(6., 4., 381., 51.)));
    l.rect(Rect::new(0., 4., 400., 1.), Rgba::WHITE, 0.);
    t.draw(&mut l, Font::Body, 1., 9., Rgba::WHITE, "가나다 ABC 123 한자, dots!");
    for u in t.uploads() {
        chip.upload(&u);
    }
    let a = chip.draw(&l, 400, 240, 0.);
    let b = chip.wide(&l);
    assert_eq!(a.at(6, 4), [255; 3]);
    assert_eq!(a.at(387, 4), [0; 3]);
    for y in 0..240 {
        for x in 0..800 {
            assert_eq!(a.at(x / 2, y), b.at(x, y), "{x},{y}");
        }
    }
}

/// How much of a point lies inside, for a distance to the edge
fn inside(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)) as u8)
}
fn page(x: usize, y: usize) -> [u8; 4] {
    let at = |s: &Sprite| (x as f32 + 0.5 - s.x as f32, y as f32 + 0.5 - s.y as f32);
    if y < 32 && x < 32 {
        // paper with a dark line and round corners
        let (px, py) = at(&CARD);
        let q = |v: f32| (v - 12.0).abs() - 5.0;
        let d = (q(px).max(0.0).powi(2) + q(py).max(0.0).powi(2)).sqrt() - 6.0;
        let [r, g, b] = mix([250, 244, 226], [168, 84, 60], inside(-d - 1.4 + 1.0));
        [r, g, b, (inside(d) * 255.0) as u8]
    } else if y < 32 {
        // cells of 5 with a frame of one point round them
        let (px, py) = ((x as i32 - 34).clamp(0, 16), (y as i32 - 2).clamp(0, 16));
        let rim = px == 0 || py == 0 || px == 16 || py == 16;
        let lit = (px - 1) % 5 < 4 && (py - 1) % 5 < 4;
        if rim {
            [60, 40, 34, 255]
        } else if lit {
            [232, 150, 58, 255]
        } else {
            [92, 58, 44, 255]
        }
    } else if x < 32 {
        let (px, py) = at(&DISC);
        let d = ((px - 14.0).powi(2) + (py - 14.0).powi(2)).sqrt();
        let c = if d < 4.0 {
            [214, 72, 54]
        } else if d as i32 % 3 == 0 {
            [52, 52, 60]
        } else {
            [34, 34, 40]
        };
        let c = if px > 13.0 && py < 9.0 && d > 4.0 { [120, 122, 132] } else { c };
        [c[0], c[1], c[2], (inside(d - 12.0) * 255.0) as u8]
    } else {
        let (px, py) = at(&GLOW);
        let d = ((px - 14.0).powi(2) + (py - 14.0).powi(2)).sqrt() / 14.0;
        [255, 255, 255, ((1.0 - d).clamp(0.0, 1.0).powi(2) * 255.0) as u8]
    }
}
/// A mirror ball in a room with a window: x to the right, y down, seen from the eye
fn room(x: usize, y: usize) -> [u8; 4] {
    let (a, b) = ((x as f32 + 0.5) / 32.0 - 1.0, 1.0 - (y as f32 + 0.5) / 32.0);
    let pane = |v: f32, from: f32, to: f32| ((v - from) * 10.0).clamp(0.0, 1.0) * ((to - v) * 10.0).clamp(0.0, 1.0);
    let window = pane(a, -0.75, -0.2) * pane(b, 0.2, 0.75) * if (a + 0.47).abs() < 0.03 { 0.3 } else { 1.0 };
    let [r, g, b] = mix(mix([52, 44, 38], [90, 98, 112], b * 0.5 + 0.5), [255, 250, 240], window);
    [r, g, b, 255]
}
fn chip() -> Chip {
    let mut plate = Shape::default();
    plate.net(24, 24, |u, v| slab(u, v, [10.0, 6.4, 0.8], 0.4, [255, 255, 255, 120]));
    let mut dome = Shape::default();
    dome.net(32, 20, |u, v| ball(u, v, 2.0, [206, 92, 66, 255]));
    let solid = dome.numbers.clone();
    let first = solid.len();
    dome.net(32, 20, |u, v| ball(u, v, 2.4, [200, 226, 232, 24]));
    let glass = dome.numbers.split_off(first);
    let checks = |x: usize, y: usize| {
        let c = if (x / 8 + y / 8) % 2 == 0 { [238, 228, 204] } else { [62, 84, 116] };
        [c[0], c[1], c[2], 255]
    };
    let mut chip = Chip::new();
    let mut m = Maker::new();
    m.picture(64, 64, asset::SMOOTH, page);
    m.picture(64, 64, asset::SMOOTH, room);
    m.picture(64, 64, asset::SMOOTH | asset::SMALLER, checks);
    m.mesh(&plate.corners, &plate.numbers, &[]);
    m.mesh(&dome.corners, &solid, &glass);
    chip.load(0, &m.group());
    chip
}
fn everything() -> List {
    let mut l = List::default();
    let white = Rgba::WHITE;
    l.clear(Rgba::hex(0x2E7662));
    l.shade(Rect::new(0., 0., 400., 240.), Rgba::hex(0x3B8A74), Rgba::hex(0x235C4D), 3.0);
    // a card as it is, one that is stretched, one smaller than its corners
    let card = Nine { sprite: CARD, edge: [8, 8, 8, 8], repeat: false };
    l.blend(Blend::Multiply);
    l.stretch(&GLOW, Rect::new(4., 12., 150., 90.), Rgba::BLACK.fade(0.5), 0.0);
    l.blend(Blend::Alpha);
    l.nine(&card, Rect::new(10., 10., 130., 70.), white, 0.0);
    l.nine(&card, Rect::new(146., 10., 10., 10.), white, 0.0);
    l.nine(&card, Rect::new(146., 26., 8., 54.), white, 0.0);
    // cells that keep their pitch, the last one cut
    let cells = Nine { sprite: CELLS, edge: [1, 1, 1, 1], repeat: true };
    l.nine(&cells, Rect::new(18., 18., 77., 22.), white, 0.0);
    l.nine(&cells, Rect::new(18., 46., 64., 7.), white, 0.0);
    for i in 0..4 {
        l.sprite(&DISC, 164. + 30. * i as f32, 8., white.fade(1.0 - i as f32 * 0.25), 0.0);
        l.turned(&DISC, 178. + 30. * i as f32, 52., i as f32 * 0.4, 1.0 + i as f32 * 0.1, white, 0.0);
    }
    for (i, b) in [Blend::Solid, Blend::Alpha, Blend::Add, Blend::Multiply].into_iter().enumerate() {
        l.blend(b);
        l.sprite(&GLOW, 290. + 26. * i as f32, 8., Rgba::hex(0xF0A030), 0.0);
    }
    l.blend(Blend::Alpha);
    // the same card without and with a clean edge
    let s = Sprite { tex: CHECKS, x: 0, y: 0, w: 64, h: 64, scale: 2 };
    l.turned(&s, 306., 66., 0.2, 1.0, white, 0.0);
    l.card(CHECKS, list::corners(&s, 356., 66., 0.2, 1.0), list::texels(&s), white, [0.0; 4]);
    l.clip(Some(Rect::new(14., 58., 60., 18.)));
    l.rect(Rect::new(0., 0., 400., 240.), Rgba::hex(0xD8C49A), 0.0);
    l.turned(&DISC, 74., 64., 0.0, 1.5, white, 0.0);
    l.clip(None);

    l.camera(Camera { view: Mat::moved(0., 0., -26.), fov: 0.42, near: 4., far: 80., glass: 24., eyes: 1.6 });
    l.look(&Look { room: ROOM, ..Look::PAINTED });
    let at = Mat::moved(-3.4, -2.0, 0.)
        * Mat::turn_x(-0.5)
        * Mat::turn_y(-0.3)
        * Mat::turn_z(0.1)
        * Mat::scale(0.8, 0.8, 0.8);
    l.mesh(SLAB, 0, CHECKS, &at, white);
    let ball = Mat::moved(4.6, -2.3, 0.);
    l.mesh(BALL, 0, Tex::NONE, &ball, white);
    l.mesh(BALL, 1, Tex::NONE, &ball, white);
    l
}

fn letters(l: &mut List, chip: &mut Chip) {
    let mut t = Type::new();
    for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
        .into_iter()
        .zip(["small", "body", "bold", "title", "pen"])
    {
        let path = format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
        t.add(f, std::fs::read(path).unwrap()).unwrap();
    }
    t.begin();
    let (white, ink) = (Rgba::WHITE, Rgba::hex(0x342A28));
    t.draw(l, Font::Title, 10., 84., white, "파도 소리 셋째 날");
    t.draw(l, Font::Bold, 10., 101., white, "Sigur Rós · Á");
    t.draw(l, Font::Body, 10., 224., white, "퇴근길 모음 12곡 · 48분 Déjà vu, Ελλάδα, Привет, 漢字のうた");
    t.draw(l, Font::Small, 96., 60., ink, "3:20");
    t.draw_in(l, Font::Small, Rect::new(98., 20., 38., 10.), Align::Middle, ink, "아주 긴 제목");
    let (x, y, (sin, cos)) = (222., 94., (-0.08f32).sin_cos());
    let askew = |u: f32, v: f32| (x + u * cos - v * sin, y + u * sin + v * cos, 0.0);
    t.draw_on(l, Font::Pen, white, "바다 보러 가자… mix ’24", &askew);
    t.uploads().iter().for_each(|u| chip.upload(u));
}

#[test]
fn everything_on_one_page() {
    let (mut chip, mut l) = (chip(), everything());
    letters(&mut l, &mut chip);
    let t = std::time::Instant::now();
    let flat = chip.draw(&l, 400, 240, 0.0);
    println!("{:?} {:?}", t.elapsed(), chip.count(&l));
    assert!(chip.missing(&l).is_empty());
    flat.zoom(3).save_png(&shots().join("soft-page.png")).unwrap();
    chip.pair(&l, 400, 240, 1.0).save_png(&shots().join("soft-pair.png")).unwrap();
    ft_soft::save_moving(&shots().join("soft-eyes.png"), &chip.eyes(&l, 400, 240, 1.0), 250).unwrap();
}
/// A picture on whole points comes out as it is in the file, whatever the filter; so do the corners of a nine.
#[test]
fn whole_points_are_exact() {
    let white = Rgba::WHITE;
    for smooth in [0, asset::SMOOTH] {
        let noise = |x: usize, y: usize| {
            let n = (x * 7919 + y * 104729 + x * y * 31) as u32;
            [n as u8, (n >> 3) as u8, (n >> 6) as u8, 255]
        };
        let mut chip = Chip::new();
        chip.load(3, &Maker::new().picture(64, 32, smooth, noise).group());
        let s = Sprite { tex: Tex::asset(3, 0), x: 5, y: 3, w: 41, h: 23, scale: 1 };
        let mut l = List::default();
        let same = |i: &Image, x: usize, y: usize, (u, v): (usize, usize)| {
            assert_eq!(i.at(x, y), noise(u, v)[..3], "{x} {y}");
        };
        for (x, y) in [(0., 0.), (17., 100.), (-6., -4.), (380., 230.)] {
            l.clear(Rgba::BLACK);
            l.sprite(&s, x, y, white, 0.0);
            let i = chip.draw(&l, 400, 240, 0.0);
            for py in 0..23i32 {
                for px in 0..41i32 {
                    let (sx, sy) = (x as i32 + px, y as i32 + py);
                    if (0..400).contains(&sx) && (0..240).contains(&sy) {
                        same(&i, sx as usize, sy as usize, (5 + px as usize, 3 + py as usize));
                    }
                }
            }
        }
        l.clear(Rgba::BLACK);
        l.nine(&Nine { sprite: s, edge: [4, 5, 6, 7], repeat: true }, Rect::new(10., 20., 200., 100.), white, 0.0);
        let i = chip.draw(&l, 400, 240, 0.0);
        for y in 0..100 {
            for x in 0..200 {
                let u = if x < 4 {
                    x
                } else if x >= 194 {
                    x - 159
                } else {
                    4 + (x - 4) % 31
                };
                let v = if y < 5 {
                    y
                } else if y >= 93 {
                    y - 77
                } else {
                    5 + (y - 5) % 11
                };
                same(&i, 10 + x, 20 + y, (5 + u, 3 + v));
            }
        }
    }
}
/// A colour laid over the page in pieces that touch covers every point once.
#[test]
fn neighbours_neither_overlap_nor_leave_gaps() {
    let mut l = List::default();
    l.clear(Rgba::BLACK);
    let c = Rgba([255, 255, 255, 128]);
    let at = |i: usize, j: usize| {
        let bent = if (1..6).contains(&i) && (1..6).contains(&j) { ((i * 37 + j * 91) % 17) as f32 - 8.0 } else { 0.0 };
        (20.0 + i as f32 * 31.3 + bent, 10.0 + j as f32 * 27.1 - bent * 0.7)
    };
    for j in 0..6 {
        for i in 0..6 {
            let p = [at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1)];
            l.quad(Tex::NONE, Blend::Alpha, p, [(0., 0.); 4], [c; 4], [0.0; 4]);
        }
    }
    assert_eq!(l.cmds.len(), 1);
    let i = Chip::new().draw(&l, 400, 240, 0.0);
    for y in 12..170 {
        for x in 22..206 {
            assert_eq!(i.at(x, y), [128; 3], "{x} {y}");
        }
    }
}
/// One point of colour, over a grey ground
fn one(ground: u8, blend: Blend, c: [u8; 4], tex: Option<[u8; 4]>) -> [u8; 3] {
    let mut chip = Chip::new();
    let mut l = List::default();
    l.clear(Rgba([ground, ground, ground, 255]));
    l.blend(blend);
    if let Some(t) = tex {
        chip.load(0, &Maker::new().picture(8, 8, 0, |_, _| t).group());
        let s = Sprite { tex: Tex::asset(0, 0), x: 0, y: 0, w: 8, h: 8, scale: 1 };
        l.sprite(&s, 0., 0., Rgba(c), 0.0);
    } else {
        l.rect(Rect::new(0., 0., 8., 8.), Rgba(c), 0.0);
    }
    chip.draw(&l, 8, 8, 0.0).at(3, 3)
}
#[test]
fn mixing() {
    let c = [200, 100, 0, 128];
    assert_eq!(one(100, Blend::Solid, c, None), [200, 100, 0]);
    assert_eq!(one(100, Blend::Alpha, c, None), [150, 100, 49]);
    assert_eq!(one(100, Blend::Add, c, None), [200, 150, 100]);
    assert_eq!(one(200, Blend::Add, [255; 4], None), [255; 3]);
    // half of the way from "as it is" to "times the colour"
    assert_eq!(one(100, Blend::Multiply, c, None), [89, 69, 49]);
    assert_eq!(one(100, Blend::Multiply, [0, 0, 0, 0], Some([0; 4])), [100; 3]);
    for b in [Blend::Alpha, Blend::Add, Blend::Multiply] {
        assert_eq!(one(77, b, [255, 255, 255, 255], Some([90, 80, 70, 0])), [77; 3]);
    }
    assert_eq!(one(0, Blend::Alpha, [255, 128, 0, 255], Some([255, 255, 90, 255])), [255, 128, 0]);
}
/// Left, top, right, bottom of what differs from the ground
fn bounds(i: &Image) -> [usize; 4] {
    let mut b = [usize::MAX, usize::MAX, 0, 0];
    for y in 0..i.h {
        for x in 0..i.w {
            if i.at(x, y) != [0; 3] {
                b = [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)];
            }
        }
    }
    b
}
#[test]
fn two_eyes() {
    let chip = Chip::new();
    let mut l = List::default();
    l.clear(Rgba::BLACK);
    l.rect(Rect::new(100., 50., 20., 20.), Rgba::WHITE, 6.0);
    let [a, b] = chip.eyes(&l, 400, 240, 1.0).map(|i| bounds(&i));
    // six points between the pictures; behind the glass the right eye sees it further right
    assert_eq!((a, b), ([97, 50, 117, 70], [103, 50, 123, 70]));
    assert_eq!(bounds(&chip.draw(&l, 400, 240, 0.0)), [100, 50, 120, 70]);
}
/// A square of 2 x 2 units that looks at the eye
fn square(rgba: [u8; 4]) -> Shape {
    let mut s = Shape::default();
    s.net(1, 1, |u, v| ([2.0 * u - 1.0, 1.0 - 2.0 * v, 0.0], [0.0, 0.0, 1.0], rgba));
    s
}
/// Light that leaves the colour as it is
const PLAIN: Look = Look { around: [1.0; 3], shine: 0.0, mirror: 0.0, ..Look::PAINTED };
fn camera() -> Camera {
    Camera { view: Mat::ONE, fov: core::f32::consts::FRAC_PI_2, near: 1.0, far: 100.0, glass: 10.0, eyes: 1.0 }
}
#[test]
fn solid_things_in_space() {
    let s = square([255, 255, 255, 0]);
    let mut chip = Chip::new();
    let checks = |x: usize, y: usize| [if x < 4 { 200 } else { 50 }, if y < 4 { 200 } else { 50 }, 9, 255];
    chip.load(0, &Maker::new().mesh(&s.corners, &s.numbers, &[]).picture(8, 8, 0, checks).group());
    let (mesh, tex) = (Tex::asset(0, 0), Tex::asset(0, 1));
    let mut l = List::default();
    let start = |l: &mut List| {
        l.clear(Rgba::BLACK);
        l.camera(camera());
        l.look(&PLAIN);
    };
    // ten units away a unit is 120 / 10 points long, and both eyes see it in the same place
    start(&mut l);
    l.mesh(mesh, 0, tex, &Mat::moved(0., 5., -10.), Rgba::WHITE);
    let [a, b] = chip.eyes(&l, 400, 240, 1.0);
    assert_eq!((bounds(&a), bounds(&b)), ([188, 48, 212, 72], [188, 48, 212, 72]));
    // first row of the texture at the top, first column on the left
    assert_eq!([a.at(190, 50), a.at(210, 50), a.at(190, 70)], [[200, 200, 9], [50, 200, 9], [200, 50, 9]]);
    // twice as far away: half as large, and the right eye sees it further right by 1 / 20 of 240 points, less 1 / 10 of 120
    start(&mut l);
    l.mesh(mesh, 0, tex, &Mat::moved(0., 0., -20.), Rgba::WHITE);
    let [a, b] = chip.eyes(&l, 400, 240, 1.0).map(|i| bounds(&i));
    assert_eq!((a, b), ([191, 114, 203, 126], [197, 114, 209, 126]));
    // the near one hides the far one, whatever comes first; behind the eye and from behind there is nothing
    let (near, far) = (Mat::moved(0., 0., -5.), Mat::moved(0., 0., -20.) * Mat::scale(9., 9., 1.));
    for order in [[near, far], [far, near]] {
        start(&mut l);
        for at in &order {
            l.mesh(mesh, 0, Tex::NONE, at, if *at == near { Rgba::hex(0x102030) } else { Rgba::hex(0x405060) });
        }
        l.mesh(mesh, 0, Tex::NONE, &Mat::moved(0., 0., 5.), Rgba::WHITE);
        l.mesh(mesh, 0, Tex::NONE, &(Mat::moved(0., 0., -2.) * Mat::turn_y(3.1)), Rgba::WHITE);
        let i = chip.draw(&l, 400, 240, 0.0);
        assert_eq!((i.at(200, 120), i.at(160, 120)), ([0x10, 0x20, 0x30], [0x40, 0x50, 0x60]));
        // a new camera begins in front of everything
        l.camera(camera());
        l.mesh(mesh, 0, Tex::NONE, &far, Rgba::WHITE);
        assert_eq!(chip.draw(&l, 400, 240, 0.0).at(200, 120), [255; 3]);
    }
    // half in front of the near plane: cut there, not turned inside out
    start(&mut l);
    let floor = Mat::moved(0., -1., -2.) * Mat::turn_x(-core::f32::consts::FRAC_PI_2) * Mat::scale(1., 9., 1.);
    l.mesh(mesh, 0, Tex::NONE, &floor, Rgba::WHITE);
    let b = bounds(&chip.draw(&l, 400, 240, 0.0));
    assert!(b[1] > 120 && b[3] == 240, "{b:?}");
}
/// The bright spot, the mirror at the rim, and glass over something
#[test]
fn light() {
    let chip = chip();
    let mut l = List::default();
    let mut ball = |look: Look, part: u8| {
        l.clear(Rgba([40, 40, 40, 255]));
        l.camera(Camera { fov: 0.3, ..camera() });
        l.look(&look);
        l.mesh(BALL, part, Tex::NONE, &Mat::moved(0., 0., -20.), Rgba::WHITE);
        chip.draw(&l, 400, 240, 0.0)
    };
    let none = Look { around: [0.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], mirror: 0.0, ..Look::PAINTED };
    assert_eq!(ball(none, 0).at(200, 120), [0; 3]);
    // light from the eye alone: full in the middle, less towards the edge
    let front = ball(Look { key: [0., 0., 1.], key_rgb: [1.0; 3], shine: 0.0, ..none }, 0);
    let (a, b, c) = (front.at(200, 120)[0], front.at(240, 120)[0], front.at(268, 120)[0]);
    assert!(a >= 205 && a > b && b > c && c < 120, "{a} {b} {c}");
    // a mirror without light: the room comes only at the rim
    let rim = ball(Look { room: ROOM, mirror: 1.0, facing: 0.0, ..none }, 0);
    assert!(rim.at(200, 120)[0] < 3 && rim.at(277, 120)[0] > 15, "{:?} {:?}", rim.at(200, 120), rim.at(277, 120));
    // thin glass lets the ground through and still has a bright spot
    let glass = ball(Look { key: [0., 0., 1.], key_rgb: [1.0; 3], shine: 1.0, ..none }, 1);
    assert!(glass.at(200, 120)[0] > 250 && (60..130).contains(&glass.at(240, 120)[0]), "{:?}", glass.at(240, 120));
}
/// What is not in memory is left out, as on the console, and can be asked for.
#[test]
fn missing() {
    let mut l = List::default();
    l.clear(Rgba::BLACK);
    l.sprite(&CARD, 0., 0., Rgba::WHITE, 0.0);
    l.camera(camera());
    l.look(&Look { room: ROOM, ..PLAIN });
    l.mesh(SLAB, 0, CHECKS, &Mat::ONE, Rgba::WHITE);
    let mut c = chip();
    assert!(c.missing(&l).is_empty());
    c.unload(0);
    assert_eq!(c.missing(&l), [PAGE, ROOM, CHECKS, SLAB]);
    assert_eq!(bounds(&c.draw(&l, 400, 240, 0.0)), [usize::MAX, usize::MAX, 0, 0]);
}
/// Groups with damage: an error, or a group that can be drawn. Nothing may reach beyond the file.
#[test]
fn damaged_groups() {
    let mut s = Shape::default();
    s.net(2, 2, |u, v| ball(u, v, 1.0, [255; 4]));
    let good = Maker::new()
        .picture(16, 32, asset::SMOOTH | asset::SMALLER, page)
        .mesh(&s.corners, &s.numbers[..12], &s.numbers[12..])
        .file();
    assert!(Group::parse(good.clone()).is_ok());
    for n in 0..good.len() {
        assert!(Group::parse(good[..n].to_vec()).is_err(), "cut at {n}");
    }
    let mut l = List::default();
    l.clear(Rgba::BLACK);
    l.stretch(
        &Sprite { tex: Tex::asset(0, 0), x: 0, y: 0, w: 16, h: 32, scale: 1 },
        Rect::new(0., 0., 9., 9.),
        Rgba::WHITE,
        0.0,
    );
    l.camera(camera());
    for part in [0, 1] {
        l.mesh(Tex::asset(0, 1), part, Tex::asset(0, 0), &Mat::moved(0., 0., -9.), Rgba::WHITE);
    }
    // where a file says how large things are
    let mesh = u32::from_le_bytes(good[40..44].try_into().unwrap()) as usize;
    let places = (4..8).chain(16..48).chain(mesh..mesh + 8).chain(good.len() - 48..good.len());
    let mut parsed = 0;
    for at in places {
        for v in [0, 1, 2, 7, 9, 0x40, 0x7F, 0x80, 0xFF] {
            let mut d = good.clone();
            d[at] = v;
            if let Ok(g) = Group::parse(d) {
                let mut chip = Chip::new();
                chip.load(0, &g);
                chip.draw(&l, 40, 30, 1.0);
                parsed += 1;
            }
        }
    }
    println!("{parsed} still readable");
}
/// The files of the app are as they were packed: on the console nobody adds them up again.
#[test]
fn whole_groups() {
    let all =
        std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets")).unwrap().map(|f| f.unwrap().path());
    for f in all.filter(|f| f.extension().is_some_and(|e| e == "ftg")) {
        let d = std::fs::read(&f).unwrap();
        assert_eq!(d[12..16], ft_base::crc32(0, &d[16..]).to_le_bytes(), "{f:?}");
        assert!(Group::parse(d).is_ok(), "{f:?}");
    }
}
/// Covers and letters arrive while the app runs.
#[test]
fn uploads() {
    let mut chip = Chip::new();
    let mut l = List::default();
    // columns of red and black, one point wide: at half size their mean, at full size as they are
    let tiles = (0..16 * 16).flat_map(|i| if i & 1 == 0 { [0, 0xF8] } else { [0, 0] }).collect();
    chip.upload(&Upload { tex: Tex::COVER, what: Fill::Tiles(std::sync::Arc::new(tiles)) });
    let s = Sprite { tex: Tex::COVER, x: 0, y: 0, w: 16, h: 16, scale: 1 };
    l.clear(Rgba::BLACK);
    l.sprite(&s, 0., 0., Rgba::WHITE, 0.0);
    l.sprite(&Sprite { scale: 2, ..s }, 20., 0., Rgba::WHITE, 0.0);
    // letters: a row of three points at (5, 9) of the page
    let rows = vec![255, 119, 0];
    chip.upload(&Upload { tex: Tex::letters(0), what: Fill::Letters { x: 5, y: 9, w: 3, h: 1, rows } });
    l.sprite(
        &Sprite { tex: Tex::letters(0), x: 5, y: 9, w: 3, h: 1, scale: 1 },
        40.,
        0.,
        Rgba([200, 100, 0, 255]),
        0.0,
    );
    let i = chip.draw(&l, 60, 20, 0.0);
    assert_eq!([i.at(0, 5), i.at(1, 5), i.at(23, 5)], [[255, 0, 0], [0; 3], [132, 0, 0]]);
    assert_eq!([i.at(40, 0), i.at(41, 0), i.at(42, 0)], [[200, 100, 0], [93, 46, 0], [0; 3]]);
}
/// Read back by the player's own reader, which has been checked against other programs
#[test]
fn png_files() {
    use ft_image::{Fit, Loader};
    let (w, h) = (123, 251);
    // ramps, flat parts and noise
    let rgb: Vec<u8> = (0..(w * h * 3) as u32).map(|v| (v.wrapping_mul(v) >> (v / 9000 * 3)) as u8).collect();
    let path = shots().join("soft-test.png");
    Image { w, h, rgb: rgb.clone() }.save_png(&path).unwrap();
    let data = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let fit = Fit { w: w as u16, h: h as u16, fill: false };
    let mut l = Loader::open(Box::new(std::sync::Arc::new(data)), fit, 3_000_000).unwrap();
    while !l.step().unwrap() {}
    let p = l.take().unwrap();
    assert_eq!((p.w as usize, p.h as usize), (w, h));
    assert!(p.rgb == rgb);
}
