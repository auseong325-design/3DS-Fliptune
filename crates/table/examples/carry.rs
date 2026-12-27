// SPDX-License-Identifier: GPL-3.0-only
//! Films of every toy that the hand carries, out of the drawer and back, in shots/carry/<name>-{out,back}.png: twelve pictures, both
//! eyes and the lower screen, at half size. And what the dearest picture of the way costs.
//!     cargo run --release -p ft-table --example carry [name]
mod common;
use common::{player::Player, root};
use ft_soft::Image;
use ft_view::Keys;

fn half(i: &Image) -> Image {
    let (w, h) = (i.w / 2, i.h / 2);
    let mean = |k: usize, c: usize| {
        let at = |x: usize, y: usize| i.at(k % w * 2 + x, k / w * 2 + y)[c] as u32;
        ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1)) / 4) as u8
    };
    Image { w, h, rgb: (0..w * h).flat_map(|k| [0, 1, 2].map(|c| mean(k, c))).collect() }
}
fn film(p: &mut Player, frames: usize, from: usize) -> (Image, [[u32; 3]; 2]) {
    let (mut all, mut most) = (vec![], [[0; 3]; 2]);
    for n in 0..frames {
        for (m, l) in most.iter_mut().zip(p.load()) {
            *m = [m[0].max(l.triangles), m[1].max(l.orders), m[2].max(l.points)];
        }
        if n >= from && (n - from) % 2 == 0 && all.len() < 12 {
            all.push(half(&p.image()));
        }
        p.frame(None, Keys(0));
    }
    let columns: Vec<Image> = all.chunks(6).map(|c| Image::below(c, 3)).collect();
    (Image::beside(&columns, 8), most)
}
fn main() {
    let which = std::env::args().nth(1).unwrap_or_default();
    let dir = root().join("shots/carry");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, drawer, name) in common::player::toys() {
        if !which.is_empty() && which != name {
            continue;
        }
        let mut p = Player::new(n, drawer);
        p.take();
        let (out, up) = film(&mut p, 34, 4);
        assert_eq!(p.view.toy(), Some(n));
        p.wait(1500);
        p.press(Keys::B);
        while p.view.toy().is_some() {
            p.frame(None, Keys(0));
        }
        let (back, down) = film(&mut p, 34, 0);
        out.save_png(&dir.join(format!("{name}-out.png"))).unwrap();
        back.save_png(&dir.join(format!("{name}-back.png"))).unwrap();
        for (way, most) in [("out", up), ("back", down)] {
            for (screen, [t, o, points]) in ["upper", "lower"].iter().zip(most) {
                println!("{name} {way}, {screen}: {t} triangles, {o} orders, {:.1} screens", points as f32 / 96_000.0);
            }
        }
    }
}
