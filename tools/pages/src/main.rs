// SPDX-License-Identifier: GPL-3.0-only
//! ft-pages make <folder>      writes the steps
//! ft-pages compare <folder>   draws them with ft-soft and compares that with what the console has saved
use ft_draw::Group;
use ft_pages::Step;
use ft_soft::{Chip, Image};
use std::{env, fs, path::Path};
#[path = "../../soft/tests/common/mod.rs"]
mod common;
mod pages;

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let [what, dir] = &a[..] else { panic!("ft-pages make|compare <folder>") };
    let dir = Path::new(dir);
    if what == "make" {
        for (n, s) in pages::all().iter().enumerate() {
            fs::write(dir.join(format!("{n:02}.step")), s.write()).unwrap();
        }
    } else if !compare(dir) {
        std::process::exit(1);
    }
}
fn compare(dir: &Path) -> bool {
    let (mut chip, mut good) = (Chip::new(), true);
    for n in 0.. {
        let Ok(d) = fs::read(dir.join(format!("{n:02}.step"))) else { break };
        let s = Step::read(&d).unwrap();
        s.gone.iter().for_each(|g| chip.unload(*g));
        for (i, d) in s.groups {
            chip.load(i, &Group::parse(d).unwrap());
        }
        s.uploads.iter().for_each(|u| chip.upload(u));
        let two = s.depth > 0.0;
        let views = [("left", &s.top, 400, -s.depth), ("right", &s.top, 400, s.depth), ("low", &s.low, 320, 0.0)];
        for (name, list, w, eye) in views {
            if name == "right" && !two {
                continue;
            }
            let Ok(raw) = fs::read(dir.join(format!("{n:02}.{name}"))) else {
                println!("{n:02} {name}: missing");
                good = false;
                continue;
            };
            let (is, want) = (upright(&raw, w), chip.draw(list, w, 240, eye));
            let (far, edges, most, diff) = difference(&is, &want);
            // the rims of solid things: ft-soft puts their corners on 1/16 of a point
            good &= far <= 24;
            println!("{n:02} {name:5}  wrong {far:5}   at edges {edges:5}   largest in flat parts {most:3}");
            Image::below(&[is, want, diff], 4).save_png(&dir.join(format!("{n:02}-{name}.png"))).unwrap();
        }
    }
    good
}
/// The memory of a screen: columns from left to right, each from the bottom up, blue first
fn upright(raw: &[u8], w: usize) -> Image {
    let point = |i: usize| {
        let at = 3 * ((i % w) * 240 + 239 - i / w);
        [raw[at + 2], raw[at + 1], raw[at]]
    };
    Image { w, h: 240, rgb: (0..w * 240).flat_map(point).collect() }
}
/// Points whose colour is off by more than 1/16: `wrong`, or at an edge, where the right colour lies less than one point away.
/// Then the largest difference of the others, and a picture of all of them, eight times as strong.
fn difference(is: &Image, want: &Image) -> (usize, usize, u8, Image) {
    let (mut wrong, mut edges, mut most) = (0, 0, 0);
    let mut rgb = Vec::new();
    for y in 0..is.h {
        for x in 0..is.w {
            let (a, b) = (is.at(x, y), want.at(x, y));
            let d: [u8; 3] = std::array::from_fn(|i| a[i].abs_diff(b[i]));
            let d1 = d.into_iter().max().unwrap();
            if d1 > 16 {
                let near =
                    (0..9).map(|i| (x + i % 3, y + i / 3)).filter(|&(x, y)| x > 0 && y > 0 && x <= is.w && y <= is.h);
                let near: Vec<_> = near.map(|(x, y)| want.at(x - 1, y - 1)).collect();
                let within = |i: usize| {
                    let (lo, hi) = (near.iter().map(|c| c[i]).min().unwrap(), near.iter().map(|c| c[i]).max().unwrap());
                    (lo.saturating_sub(16)..=hi.saturating_add(16)).contains(&a[i])
                };
                if (0..3).all(within) {
                    edges += 1;
                } else {
                    wrong += 1;
                }
            } else {
                most = most.max(d1);
            }
            rgb.extend(d.map(|v| v.saturating_mul(8)));
        }
    }
    (wrong, edges, most, Image { w: is.w, h: is.h, rgb })
}

#[test]
fn steps_come_back_as_they_were() {
    for s in pages::all() {
        let d = s.write();
        assert!(Step::read(&d).unwrap().write() == d);
        assert!(Step::read(&d[..d.len() - 1]).is_err());
    }
}
