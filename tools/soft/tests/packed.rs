// SPDX-License-Identifier: MIT
//! What `tools/pack.py` writes is what is seen. The file is made by `python tools/pack_test.py`.
use ft_draw::{Group, List, Rgba, Sprite};
use ft_soft::Chip;

#[path = "data/packed.rs"]
mod packed;
use packed::*;

/// Sprite, largest difference to be expected of one of its colours, grey, no opacity, opacity alone
const ALL: [(Sprite, i32, bool, bool, bool); 13] = [
    (RGBA8, 2, false, false, false),
    (RGB8, 1, false, true, false),
    (RGBA5551, 9, false, false, false),
    (RGB565, 9, false, true, false),
    (RGBA4, 32, false, false, false),
    (LA8, 2, true, false, false),
    (L8, 1, true, true, false),
    (A8, 2, false, false, true),
    (LA4, 32, true, false, false),
    (L4, 17, true, true, false),
    (A4, 17, false, false, true),
    (ETC1, 20, false, true, false),
    (ETC1A4, 30, false, false, false),
];

#[test]
fn every_format_shows_its_picture() {
    let mut chip = Chip::new();
    chip.load(0, &Group::parse(include_bytes!("data/packed.ftg").to_vec()).unwrap());
    for (i, (s, most, grey, solid, mask)) in ALL.into_iter().enumerate() {
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        l.sprite(&s, 5.0, 7.0, Rgba::WHITE, 0.0);
        let im = chip.draw(&l, 400, 240, 0.0);
        let mut worst = 0;
        for (x, y) in (0..s.h as i32).flat_map(|y| (0..s.w as i32).map(move |x| (x, y))) {
            let mut c = [x * 6, y * 11, 200 - x * 3];
            let mut a = (x * 20 + y * 10).min(255);
            if grey {
                c = [(c[0] * 299 + c[1] * 587 + c[2] * 114 + 500) / 1000; 3];
            }
            if solid {
                a = 255;
            } else if s == RGBA5551 {
                a = if a >= 128 { 255 } else { 0 };
            }
            if mask {
                c = [255; 3];
            }
            let got = im.at(x as usize + 5, y as usize + 7);
            for k in 0..3 {
                worst = worst.max((got[k] as i32 - c[k] * a / 255).abs());
            }
        }
        assert!(worst <= most, "picture {i}: {worst} away");
        assert_eq!((im.at(4, 7), im.at(5 + s.w as usize, 7)), ([0; 3], [0; 3]));
    }
}
