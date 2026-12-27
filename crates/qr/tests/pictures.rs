// SPDX-License-Identifier: MIT
use ft_qr::Reader;
fn run(im: Vec<u8>, w: usize, h: usize) -> Option<String> {
    let mut read = Reader::new(im, w, h).unwrap();
    for _ in 0..4000 {
        if let Some(r) = read.step().ok()? {
            return Some(r.text.clone());
        }
    }
    panic!("work limit")
}
#[test]
fn at_native_resolution() {
    for version in 1..=40 {
        let b = ft_qr::layout(version, 0).unwrap();
        let text = "a".repeat(b.bytes - b.count * b.check - 3);
        let q = ft_drawer::qr::make_full(&text).unwrap();
        let d = 240 / (q.side + 8);
        let mut photo = vec![255; 400 * 240];
        for y in 0..q.side * d {
            for x in 0..q.side * d {
                photo[(y + 4 * d) * 400 + x + 4 * d + 80] = 255 - q.modules[(y / d) * q.side + x / d] * 255;
            }
        }
        assert_eq!(run(photo, 400, 240).as_ref(), Some(&text), "v{version}");
    }
}
#[test]
fn torn_and_random() {
    let q = ft_drawer::qr::make("가을 저녁").unwrap();
    let mut seed = 173u32;
    for k in 0..300 {
        let mut im = vec![0; 160 * 160];
        for (j, b) in im.iter_mut().enumerate() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let (x, y) = (j % 160 / 5, j / 160 / 5);
            *b = if k % 2 == 0 && x >= 4 && y >= 4 && x < q.side + 4 && y < q.side + 4 && seed & 1 == 0 {
                255 - 255 * q.modules[(y - 4) * q.side + x - 4]
            } else {
                (seed >> 24) as u8
            };
        }
        let _ = run(im, 160, 160);
    }
    assert!(Reader::new(vec![], usize::MAX, 8).is_err());
}
