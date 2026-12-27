// SPDX-License-Identifier: MIT
use ft_image::{Fit, Loader, Picture};
use ft_photo::*;
use std::sync::Arc;
fn fit(w: u16, h: u16) -> Fit {
    Fit { w, h, fill: false }
}
fn finish(mut l: Loader) -> Picture {
    for _ in 0..500000 {
        if l.step().unwrap() {
            return l.take().unwrap();
        }
    }
    panic!("no progress")
}
#[test]
fn crops() {
    for name in ["p", "inter", "b", "j", "progress", "g"] {
        let data = Arc::new(std::fs::read(format!("tests/data/{name}")).unwrap());
        let gold = std::fs::read(format!("tests/data/{name}.rgb")).unwrap();
        let p = finish(Loader::region(Box::new(data), [7, 13, 24, 20], fit(24, 20), 300000).unwrap());
        assert_eq!(p.rgb.len(), gold.len());
        let worst = gold.iter().zip(p.rgb).map(|(a, b)| a.abs_diff(b)).max().unwrap();
        assert!(worst <= if matches!(name, "progress" | "j") { 8 } else { 0 }, "{name} {worst}");
    }
}
#[test]
fn cameras() {
    let mut src = include_bytes!("data/pair").as_slice();
    let info = inspect(&mut src, false).unwrap();
    assert_eq!(info.size(), [48, 64]);
    assert_eq!(info.date.unwrap().sec, 45);
    let mut thumb = info.thumbnail.unwrap().source(Box::new(src)).unwrap();
    assert_eq!(ft_image::look(&mut thumb).unwrap().1, 16);
    let right = finish(info.open(Box::new(src), true, [0, 0, 64, 48], fit(48, 64), 300000).unwrap());
    assert!(right.rgb[0] > 245 && right.rgb[1] < 10);
    let mut side = include_bytes!("data/side").as_slice();
    let info = inspect(&mut side, true).unwrap();
    assert_eq!(info.w, 32);
    for right in [true, false] {
        let p = finish(info.open(Box::new(side), right, [0, 0, 32, 48], fit(32, 48), 300000).unwrap());
        assert_eq!(p.rgb[0] < 50, right)
    }
}
#[test]
#[ignore]
fn long_large() {
    for i in 0..=1 {
        let mut data = Arc::new(std::fs::read(format!("../../shots/photo/{i}.jpg")).unwrap());
        let info = inspect(&mut data, false).unwrap();
        assert_eq!(info.progressive, i == 1);
        for (r, f) in [([0, 0, 4000, 3000], fit(800, 480)), ([1703, 1027, 256, 256], fit(256, 256))] {
            let p = finish(info.open(Box::new(data.clone()), false, r, f, 3_000_000).unwrap());
            assert!(p.rgb[0] < 105);
            assert!(p.rgb[p.rgb.len() - 2] > 96);
        }
    }
}
