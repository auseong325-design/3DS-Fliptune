// SPDX-License-Identifier: GPL-3.0-only
//! The flipbook: leaves under the thumb and in the air, drawing, a film, in all looks.
mod common;
use common::{Desk, Look};
use ft_base::{Files, Mem};
use ft_drawer::flip::{Book, Frame};
use ft_view::{
    model::{Seeing, Shot},
    toy::Given,
    Keys,
};

const FILE: &str = "/3ds/Fliptune/book.gif";

/// A ball that jumps, and somebody who looks after it: everything that a pen of two widths can do
fn leaf(i: usize, n: usize, dark: bool) -> Frame {
    let mut f = Frame { look: 2 << 2 | (dark as u8) << 4, bits: vec![0; 2 * 6144] };
    let mut dot = |plane: usize, x: f32, y: f32, r: f32| {
        for v in (y - r) as i32..=(y + r) as i32 {
            for u in (x - r) as i32..=(x + r) as i32 {
                let far = (u as f32 - x).hypot(v as f32 - y);
                if far <= r && (0..256).contains(&u) && (0..192).contains(&v) {
                    f.bits[plane * 6144 + v as usize * 32 + u as usize / 8] |= 1 << (u % 8);
                }
            }
        }
    };
    let t = i as f32 / n as f32;
    let jump = (t * 3.0 * std::f32::consts::PI).sin().abs();
    let (x, y) = (36.0 + 190.0 * t, 146.0 - 96.0 * jump);
    let flat = if jump < 0.2 { 0.75 } else { 1.0 };
    for k in 0..90 {
        let a = k as f32 * std::f32::consts::TAU / 90.0;
        dot(1, x + 15.0 * a.cos() / flat, y + 15.0 * a.sin() * flat, 1.6);
        if k % 3 == 0 {
            let r = (k as f32 * 0.61).fract() * 12.0;
            dot(1, x - 3.0 + r * a.cos() * 0.6, y + r * a.sin() * 0.6, 0.6);
        }
    }
    (0..250).for_each(|k| dot(0, 3.0 + k as f32, 166.0 + (k as f32 * 0.13).sin(), 1.2));
    let (hx, hy) = (128.0, 96.0);
    let look = ((x - hx) / 26.0, (y - hy) / 26.0);
    for k in 0..80 {
        let a = k as f32 * std::f32::consts::TAU / 80.0;
        dot(0, hx + 13.0 * a.cos(), hy + 14.0 * a.sin(), 1.1);
    }
    let l = look.0.hypot(look.1).max(1.0);
    [-5.0, 5.0].iter().for_each(|e| dot(0, hx + e + 3.0 * look.0 / l, hy - 2.0 + 3.0 * look.1 / l, 1.8));
    let mut line = |a: (f32, f32), b: (f32, f32)| {
        (0..50).for_each(|k| {
            let k = k as f32 / 50.0;
            dot(0, a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, 1.1)
        })
    };
    let sway = (t * 12.0).sin() * 3.0;
    line((hx, 110.0), (hx + sway, 140.0));
    line((hx + sway, 140.0), (hx - 9.0, 166.0));
    line((hx + sway, 140.0), (hx + 10.0, 166.0));
    line((hx, 118.0), (hx + 16.0 * look.0 / l - 4.0, 126.0 + 14.0 * look.1 / l));
    line((hx, 118.0), (hx + 16.0 * look.0 / l + 6.0, 128.0 + 12.0 * look.1 / l));
    f
}
fn film(n: usize, dark: bool) -> Vec<u8> {
    let mut out = vec![];
    let b = Book { looping: true, speed: 120, frames: (0..n).map(|i| leaf(i, n, dark)).collect() };
    b.write(|p| Ok(out.extend_from_slice(p))).unwrap();
    out
}
fn card(n: usize, dark: bool) -> Mem {
    let c = Mem::new();
    ["/3ds", "/3ds/Fliptune"].iter().for_each(|d| _ = c.make_dir(d));
    c.write(FILE, &film(n, dark)).unwrap();
    c
}
fn open(id: &str, l: &Look, n: usize, dark: bool) -> Desk {
    let mut page = ft_table::flip::new();
    page.given(Given::File(FILE.into()));
    let mut d = Desk::with(id, *l, page, "", card(n, dark));
    d.wait(500);
    d
}
/// A picture as the camera sees it: a lamp, a cup and a hill
fn room() -> Vec<u8> {
    let at = |x: f32, y: f32| {
        let cup = (150.0..230.0).contains(&x) && (110.0..200.0).contains(&y);
        let ear = ((x - 240.0).hypot(y - 150.0) - 26.0).abs() < 7.0;
        let lamp = (x - 300.0).hypot(y - 60.0);
        match () {
            _ if lamp < 26.0 => 250.0,
            _ if cup || ear => 40.0 + (x - 150.0) * 1.1,
            _ if y > 196.0 => 92.0 + (x * 0.3).sin() * 8.0,
            _ => 230.0 - lamp * 0.42,
        }
    };
    (0..96000).map(|i| at((i % 400) as f32, (i / 400) as f32).clamp(0.0, 255.0) as u8).collect()
}
/// A note of old, 40 leaves: only the head and blank leaves, which is enough to see the page that only shows
fn old() -> Vec<u8> {
    let mut b = vec![0u8; 0x6a8 + 4 + 97 + 36];
    b[..4].copy_from_slice(b"PARA");
    (b[4], b[0x6a0], b[0x6ac]) = (109, 4, 0x81);
    b
}
/// Draws a film with the pen: a ball jumps over a meadow, and a face turns after it.
fn draws(d: &mut Desk, leaves: usize, off: f32) {
    let ring = |x: f32, y: f32, (rx, ry): (f32, f32)| -> Vec<(f32, f32)> {
        let at = |k: usize| (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
        (0..=16).map(|k| (x + rx * at(k).1, y + ry * at(k).0)).collect()
    };
    for i in 0..leaves {
        let t = i as f32 / leaves as f32;
        let jump = (t * 2.0 * std::f32::consts::PI).sin().abs();
        let (x, y) = (40.0 + off + 190.0 * t, 138.0 - 92.0 * jump);
        let flat = if jump < 0.2 { 4.0 } else { 0.0 };
        // black: the ground, the head, and what is on it moves round it as the head turns
        d.tap(56.0, 220.0);
        d.stroke(&[(14.0 + off, 158.0), (90.0 + off, 153.0), (180.0 + off, 160.0), (264.0 + off, 156.0)], 100);
        d.stroke(&ring(140.0 + off, 120.0, (24.0, 26.0)), 100);
        let turn = (x - 140.0 - off) / 100.0;
        for eye in [-9.0f32, 9.0] {
            let at = 140.0 + off + eye * (1.0 - turn.abs() * 0.4) + turn * 13.0;
            d.stroke(&[(at, 112.0), (at, 117.0)], 40);
        }
        let nose = 140.0 + off + turn * 19.0;
        d.stroke(&[(nose, 119.0), (nose + 4.0 * turn, 125.0), (nose - 2.0, 126.0)], 50);
        d.stroke(
            &[
                (132.0 + off + turn * 10.0, 134.0),
                (140.0 + off + turn * 14.0, 137.0),
                (148.0 + off + turn * 10.0, 133.0),
            ],
            50,
        );
        // red: the ball, poured full
        d.tap(72.0, 220.0);
        d.stroke(&ring(x, y, (14.0 + flat, 14.0 - flat)), 100);
        d.tap(128.0, 220.0);
        d.tap(x, y);
        if i + 1 < leaves {
            d.press(Keys::RIGHT);
            d.wait(420);
        }
    }
}
const NOTES: (f32, f32) = (218.0, 220.0);
fn main() {
    common::looks("flip", |l, on| {
        let hand = |x: f32| if l.left { 320.0 - x } else { x };
        let off = if l.left { 42.0 } else { 0.0 };
        let mut d = on(ft_table::flip::new());
        d.wait(160);
        d.shot("empty");
        d.stroke(&[(50.0, 60.0), (90.0, 40.0), (130.0, 80.0), (170.0, 50.0), (220.0, 120.0)], 130);
        d.tap(44.0, 200.0);
        d.wait(200);
        d.shot("widths");
        d.tap(143.0, 176.0);
        d.wait(500);
        d.shot("wider");
        d.tap(72.0, 220.0);
        d.tap(72.0, 200.0);
        d.tap(214.0, 176.0);
        d.stroke(&[(60.0, 120.0), (120.0, 150.0), (200.0, 140.0)], 200);
        d.tap(128.0, 220.0);
        d.tap(150.0 + off, 20.0);
        d.shot("poured");
        d.tap(184.0, 220.0);
        d.stroke(&[(70.0, 30.0), (150.0, 24.0), (150.0, 90.0), (70.0, 90.0), (70.0, 40.0)], 90);
        d.stroke(&[(110.0, 60.0), (160.0, 90.0)], 120);
        d.shot("cut");
        d.tap(NOTES.0, NOTES.1);
        d.wait(300);
        d.shot("notes");
        drop(d);

        let mut d = Desk::with("flip-own", *l, ft_table::flip::new(), "", Mem::new());
        d.wait(160);
        draws(&mut d, 14, off);
        d.wait(300);
        d.shot("last-leaf");
        d.press(Keys::A);
        d.strip("plays", 8, 125);
        d.wait(900);
        d.strip("again", 4, 125);
        d.press(Keys::A);
        d.wait(500);
        d.shot("stopped");
        (0..3).for_each(|_| {
            d.press(Keys::LEFT);
            d.wait(400);
        });
        d.shot("three-back");
        drop(d);

        let mut d = open("flip-turn", l, 48, false);
        d.wait(300);
        d.shot("opened");
        // the thumb rests on the edge, then runs down over it
        (0..14).for_each(|i| d.hold(hand(300.0), 40.0 + i as f32, 16));
        d.shot("thumb");
        (0..14).for_each(|i| d.hold(hand(300.0), 54.0 + i as f32 * 4.0, 16));
        d.shot("riffle");
        d.eyes("riffle");
        (0..10).for_each(|i| d.hold(hand(300.0), 110.0 + i as f32 * 7.0, 16));
        d.shot("flick");
        d.wait(1200);
        d.shot("landed");
        d.press(Keys::RIGHT);
        d.strip("one", 7, 32);
        d.wait(600);
        (0..10).for_each(|i| d.hold(hand(300.0), 170.0 - i as f32 * 5.0, 16));
        d.strip("back", 5, 32);
        d.wait(900);
        d.press(Keys::A);
        d.wait(400);
        d.strip("film", 5, 48);
        d.shot("film");
        d.press(Keys::A);
        d.press(Keys::Y);
        d.wait(400);
        (0..3).for_each(|_| d.press(Keys::DOWN));
        d.shot("buttons");
        d.press(Keys::A);
        d.wait(700);
        d.shot("speed");
        drop(d);

        let mut d = open("flip-more", l, 300, true);
        d.wait(2000);
        d.shot("three-hundred");
        d.press(Keys::A);
        d.wait(1500);
        d.shot("night-film");
        d.press(Keys::A);
        d.press(Keys::Y);
        d.wait(400);
        d.shot("full-notes");
        drop(d);

        let mut d = open("flip-eye", l, 3, false);
        d.camera(&room());
        d.press(Keys::Y);
        d.wait(400);
        (0..5).for_each(|_| d.press(Keys::DOWN));
        d.press(Keys::A);
        d.wait(700);
        d.shot("eye-opens");
        d.demo.seeing = Seeing::Yes(1);
        d.wait(60);
        d.shot("eye");
        d.tap(118.0, 218.0);
        d.shot("eye-inner");
        *d.demo.shot.borrow_mut() = Some(Shot::Grey(room()));
        d.press(Keys::A);
        d.wait(1000);
        d.shot("eye-took");
        d.demo.seeing = Seeing::Failed(-1);
        d.wait(60);
        d.shot("eye-fails");
        d.press(Keys::B);
        d.wait(100);
        d.shot("dots");
        d.refuses = |_| true;
        d.stroke(&[(60.0, 120.0), (120.0, 150.0), (200.0, 140.0)], 200);
        d.wait(4000);
        d.shot("refused");
        drop(d);

        let c = Mem::new();
        c.write("/old.ppm", &old()).unwrap();
        c.write("/bad.gif", b"GIF89a").unwrap();
        let mut page = ft_table::flip::new();
        page.given(Given::File("/old.ppm".into()));
        let mut d = Desk::with("flip-old", *l, page, "", c);
        d.wait(500);
        d.shot("only-seen");
        d.page.given(Given::File("/bad.gif".into()));
        d.wait(500);
        d.shot("bad");
    });
}
