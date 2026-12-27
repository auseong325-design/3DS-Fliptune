// SPDX-License-Identifier: GPL-3.0-only
//! Synthetic photographs of a little white cat at a window.
mod common;
use ft_table::booth;
use ft_view::{
    model::{Seeing, Shot},
    toy::Given,
    Intent, Keys,
};
/// Four looks: how the head lies, the wall behind, the eyes open or shut
fn colour(x: i32, y: i32, n: i32) -> [u8; 3] {
    let mut sum = [0.0f32; 3];
    for k in 0..4 {
        let at = (x as f32 + (k % 2) as f32 * 0.5, y as f32 + (k / 2) as f32 * 0.5);
        sum = core::array::from_fn(|i| sum[i] + scene(at, n)[i] / 4.0);
    }
    sum.map(|v| v.clamp(0.0, 255.0) as u8)
}
fn scene((x, y): (f32, f32), n: i32) -> [f32; 3] {
    let lit = |c: [f32; 3], k: f32| c.map(|v| v * k);
    let lean = [0.0f32, 0.16, -0.13, 0.05][n as usize];
    let (dx, dy) = (x - [196.0, 214.0, 186.0, 204.0][n as usize], y - [142.0, 134.0, 150.0, 128.0][n as usize]);
    let (u, v) = (dx * lean.cos() + dy * lean.sin(), dy * lean.cos() - dx * lean.sin());
    let round = |cx: f32, cy: f32, a: f32, b: f32| ((u - cx) / a).powi(2) + ((v - cy) / b).powi(2);
    let side = u.abs();
    let head = round(0.0, 0.0, 76.0, 62.0);
    let ear = v < -20.0 && v > -92.0 + (side - 47.0).abs() * 1.9;
    let body = dy > 40.0 && round(0.0, 128.0, 88.0, 86.0) < 1.0;
    let shade = 1.02 - ((u + 40.0).hypot(v + 46.0) / 520.0);
    if head < 1.0 || ear {
        let open = n != 2;
        let eye = (side - 30.0, v - 2.0);
        if open && (eye.0 / 7.5).powi(2) + (eye.1 / 9.5).powi(2) < 1.0 {
            let glint = (u - 30.0 * u.signum() + 2.5).hypot(v + 2.5) < 2.6;
            return if glint { [255.0; 3] } else { [52.0, 38.0, 44.0] };
        }
        if !open && (eye.1 - 3.0 + eye.0 * eye.0 / 12.0).abs() < 1.8 && eye.0.abs() < 9.0 {
            return [70.0, 48.0, 50.0];
        }
        if side + (v - 16.0).abs() * 1.6 < 7.0 {
            return [226.0, 116.0, 116.0];
        }
        if (v - 25.0 + (side - 7.0).powi(2) / 9.0).abs() < 1.3 && side < 14.0 {
            return [120.0, 76.0, 74.0];
        }
        if (side - 56.0).abs() < 13.0 && ((v - 20.0) - (side - 56.0) * 0.18).abs() < 0.9 {
            return [190.0, 170.0, 158.0];
        }
        if ear && head > 0.86 && v > -80.0 + (side - 47.0).abs() * 3.0 {
            return lit([244.0, 178.0, 172.0], shade);
        }
        if round(-40.0, -44.0, 34.0, 26.0) < 1.0 && head < 1.0 {
            return lit([230.0, 164.0, 96.0], shade);
        }
        let blush = (1.0 - ((side - 48.0) / 13.0).powi(2) - ((v - 19.0) / 8.0).powi(2)).max(0.0) * 0.6;
        return lit([255.0, 246.0 - 74.0 * blush, 228.0 - 80.0 * blush], shade);
    }
    if body {
        if dy < 66.0 {
            return if (dx.powi(2) + (dy - 68.0).powi(2)).sqrt() < 9.0 {
                [250.0, 206.0, 84.0]
            } else {
                [206.0, 62.0, 72.0]
            };
        }
        return lit([248.0, 236.0, 216.0], shade);
    }
    let wall = [[134.0, 190.0, 206.0], [214.0, 170.0, 190.0], [156.0, 196.0, 160.0], [238.0, 186.0, 132.0]][n as usize];
    // a window with evening light, and the back of a sofa
    if y > 176.0 + (x * 0.012).sin() * 5.0 {
        return lit([150.0, 92.0, 82.0], 1.05 - (x % 57.0 - 28.0).abs() / 190.0);
    }
    let (wx, wy) = (x - 286.0, y - 24.0);
    if (0.0..84.0).contains(&wx) && (0.0..104.0).contains(&wy) {
        let bar = wx < 5.0 || wx > 79.0 || wy < 5.0 || wy > 99.0 || (wx - 42.0).abs() < 2.0 || (wy - 50.0).abs() < 2.0;
        return if bar { [250.0, 240.0, 222.0] } else { [255.0, 226.0 - wy * 0.5, 170.0 - wy * 0.4] };
    }
    lit(wall, 1.05 - (x - 260.0).hypot(y - 60.0) / 900.0)
}
fn main() {
    // a sticker somebody has cut out of a photograph
    let own = || {
        let card = ft_base::Mem::new();
        let flat = (0..56 * 56)
            .map(|i| {
                let (x, y) = (i % 56 * 3 + 112, i / 56 * 3 + 50);
                let [r, g, b] = colour(x, y, 0).map(|v| v as u16 >> 3);
                let (u, v) = (i % 56 - 28, i / 56 - 31);
                if u * u + v * v * 5 / 4 < 24 * 24 {
                    0x8000 | r | g << 5 | b << 10
                } else {
                    0
                }
            })
            .collect();
        let p = ft_drawer::page::Page { w: 56, h: 56, flat, ..Default::default() };
        ft_drawer::stamps::save(&card, None, &p).unwrap();
        card
    };
    common::looks_with("booth", own, |look, desk| {
        let mut d = desk(booth::new());
        d.shot("opening");
        d.demo.seeing = Seeing::Failed(-7);
        d.wait(60);
        d.shot("refused");
        let pixels = |n| (0..96000).map(move |i| colour(i % 400, i / 400, n));
        d.colours(&pixels(0).collect::<Vec<_>>());
        d.demo.seeing = Seeing::Yes(5);
        d.strip("curtains", 5, 130);
        d.wait(350);
        d.shot("ready");
        d.press(Keys::LEFT);
        d.press(Keys::UP);
        d.wait(200);
        d.shot("single");
        d.press(Keys::RIGHT);
        d.press(Keys::UP);
        d.press(Keys::Y);
        d.wait(160);
        d.eyes("outer");
        d.press(Keys::Y);
        d.press(Keys::DOWN);
        d.wait(200);
        d.shot("curtain");
        d.press(Keys::A);
        d.wait(150);
        d.shot("three");
        d.wait(1000);
        d.shot("two");
        d.wait(1000);
        d.shot("one");
        for j in 0..4 {
            for _ in 0..260 {
                if d.out.iter().filter(|i| matches!(i, Intent::Shoot(_))).count() > j {
                    break;
                }
                d.wait(16);
            }
            let left = pixels(j as i32)
                .map(|[r, g, b]| (r as u16 >> 3) << 11 | (g as u16 >> 2) << 5 | (b as u16 >> 3))
                .collect();
            *d.demo.shot.borrow_mut() = Some(Shot::Picture { w: 400, h: 240, left, right: None });
            if j == 3 {
                d.strip("feed", 6, 128);
                d.strip("paper", 6, 400);
            } else {
                d.wait(620);
                d.shot(["first", "half", "third"][j]);
            }
        }
        d.shot("print");
        d.eyes("print-eyes");
        let glass = |x: f32| if look.left { x + 106. } else { x };
        let book = |x: f32| if look.left { x - 210. } else { x };
        d.stroke(&[(book(233.), 25.), (glass(180.), 36.), (glass(110.), 84.)], 140);
        d.wait(160);
        d.shot("peel");
        d.tap(book(265.), 25.);
        d.tap(glass(185.), 22.);
        d.tap(book(254.), 172.);
        d.shot("second-sheet");
        d.tap(book(254.), 172.);
        d.shot("own-sheet");
        d.tap(84., 220.);
        d.stroke(
            &[(glass(25.), 142.), (glass(33.), 132.), (glass(44.), 135.), (glass(49.), 144.), (glass(60.), 137.)],
            60,
        );
        d.shot("ink");
        d.tap(120., 220.);
        d.stroke(&[(glass(186.), 104.), (glass(160.), 131.), (glass(120.), 142.)], 160);
        d.shot("glitter");
        d.tap(156., 220.);
        d.tap(if common::from_right() { 201. } else { 119. }, 27.);
        d.tap(119., 104.);
        d.tap(186., 104.);
        d.shot("letters");
        d.tap(if common::from_right() { 271. } else { 49. }, 25.);
        d.tap(glass(102.), 32.);
        d.shot("lettered");
        d.tap(192., 218.);
        d.tap(book(297.), 26.);
        d.wait(280);
        d.shot("frames");
        d.tap(228., 219.);
        d.tap(book(298.), 24.);
        d.wait(300);
        d.shot("sepia");
        d.tap(glass(37.), 180.);
        d.wait(250);
        d.shot("undo");
        d.press(Keys::Y);
        d.wait(250);
        d.shot("bin");
        d.press(Keys::B);
        d.wait(3200);
        let path = d.card.paths().into_iter().find(|p| p.ends_with(".png")).unwrap();
        let mut out = vec![];
        d.page.leave(&mut out);
        d.page.uploads(&mut vec![]);
        d.page = booth::new();
        d.page.given(Given::File(path.clone()));
        d.wait(16);
        d.shot("reading");
        d.wait(800);
        d.shot("reopen");
        d.press(Keys::RIGHT);
        d.shot("buttons");
        d.page.leave(&mut out);
        d.page.uploads(&mut vec![]);
        d.page = booth::new();
        d.demo.seeing = Seeing::Failed(-7);
        d.wait(500);
        d.press(Keys::LEFT);
        d.press(Keys::X);
        d.page.given(Given::File("/DCIM/missing.png".into()));
        d.wait(500);
        d.shot("missing");
        d.press(Keys::X);
        d.page.given(Given::File(path));
        d.wait(4200);
        d.shot("card-single");
        d.pulled = true;
        d.tap(glass(120.), 72.);
        d.wait(3600);
        d.shot("card-out");
        d.pulled = false;
        d.wait(5800);
        d.shot("retry");
        d.tap(84., 220.);
        d.tap(book(299.), 118.);
        d.shot("eraser");
        d.tap(156., 220.);
        d.shot("written");
        d.press(Keys::B);
        d.demo.seeing = Seeing::Yes(5);
        d.press(Keys::Y);
        d.wait(250);
        d.shot("more");
        d.press(Keys::A);
        d.strip("again", 6, 130);
        d.wait(900);
        d.shot("empty");
    });
}
