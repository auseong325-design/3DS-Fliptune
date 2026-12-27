// SPDX-License-Identifier: MIT
use ft_image::Fit;
use ft_photo::*;
use std::sync::Arc;

#[test]
#[ignore]
fn long_damage() {
    let mut rng = 0x4235_b72au32;
    let mut rand = || {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        rng as usize
    };
    let mut opened = 0;
    let mut decoded = 0;
    let mut capped = 0;
    for name in ["pair", "progress", "side", "inter", "b", "agif", "apng", "aweb", "lossy", "tiny"] {
        let src = std::fs::read(format!("tests/data/{name}")).unwrap();
        let mut data = Arc::new(Vec::new());
        for i in 0..30000 {
            let b = Arc::make_mut(&mut data);
            b.clear();
            b.extend_from_slice(&src);
            if i % 4 == 0 {
                b.truncate(rand() % src.len())
            } else {
                let start = rand() % src.len();
                b[start] ^= 1 << (rand() % 8);
                for _ in 0..i % 5 {
                    b[rand() % src.len()] = rand() as u8
                }
                if *b == src {
                    b[start] ^= 1
                }
            }
            let mut input = data.clone();
            let Ok(info) = inspect(&mut input, name == "side") else { continue };
            opened += 1;
            if info.w.max(info.h) > 1024 {
                continue;
            }
            let mut done = false;
            if matches!(info.kind, Format::Webp) || matches!(info.kind, Format::Gif | Format::Png) && i % 2 == 0 {
                if let Ok(mut a) = Animation::open(Box::new(input), 1 << 20) {
                    decoded += 1;
                    for _ in 0..4096 {
                        if matches!(a.step(), Err(_) | Ok(Progress::End)) {
                            done = true;
                            break;
                        }
                    }
                } else {
                    continue;
                }
            } else {
                let Ok(mut l) = info.open(
                    Box::new(input),
                    info.right.is_some() && i % 3 == 1,
                    [0, 0, info.w, info.h],
                    Fit { w: 32, h: 24, fill: false },
                    1 << 20,
                ) else {
                    continue;
                };
                decoded += 1;
                for _ in 0..4096 {
                    if !matches!(l.step(), Ok(false)) {
                        done = true;
                        break;
                    }
                }
            }
            if !done {
                capped += 1
            }
        }
    }
    println!("300000 mutations: {opened} headers, {decoded} decoders, {capped} stopped by test fuel");
    assert!(decoded > 100000);
    assert_eq!(capped, 0);
}
