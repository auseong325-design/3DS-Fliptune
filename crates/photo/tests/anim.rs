// SPDX-License-Identifier: MIT
use ft_photo::*;
use std::sync::Arc;
#[test]
fn pillow_frames() {
    for name in ["agif", "apng", "lossy", "lossless", "aweb", "awebq"] {
        let data = Arc::new(std::fs::read(format!("tests/data/{name}")).unwrap());
        let frames = std::fs::read(format!("tests/data/{name}.rgba")).unwrap();
        let mut a = Animation::open(Box::new(data), 3 << 20).unwrap();
        let mut n = 0;
        for _ in 0..2000 {
            match a.step().unwrap_or_else(|e| panic!("{name} frame {n} {e:?}")) {
                Progress::More => continue,
                Progress::End => break,
                Progress::Frame { delay_ms } => {
                    if frames.len() > 32 * 24 * 4 {
                        assert_eq!(delay_ms, 70 + n as u32 * 10, "{name}")
                    }
                    let pixels = a.frame().unwrap();
                    let gold = &frames[n * pixels.len()..][..pixels.len()];
                    let worst = gold
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .zip(pixels.as_chunks::<4>().0.iter())
                        .map(|(a, b)| {
                            if a[3] == 0 && b[3] == 0 {
                                return 0;
                            }
                            (0..4).map(|c| a[c].abs_diff(b[if c == 3 { 3 } else { 2 - c }])).max().unwrap()
                        })
                        .max()
                        .unwrap();
                    assert!(
                        worst <= if name == "lossy" || name == "awebq" { 8 } else { 1 },
                        "{name} frame {n} difference {worst}"
                    );
                    n += 1;
                }
            }
        }
        assert_eq!(n * 32 * 24 * 4, frames.len(), "{name}");
        assert_eq!(a.step().unwrap(), Progress::End)
    }
}

#[test]
fn viewer_first() {
    for name in ["lossless", "aweb", "tiny"] {
        let path = format!("tests/data/{name}");
        let data = Arc::new(std::fs::read(&path).unwrap());
        let mut v = Viewer::new(vec![Photo { path, bytes: data.len() as u64, date: None }], 0, 3 << 20).unwrap();
        for _ in 0..2 {
            let req = v.request(false).unwrap();
            let mut job = req.open(Box::new(data.clone())).unwrap();
            for _ in 0..500 {
                if job.step().unwrap() {
                    break;
                }
            }
            v.accept(req, job.finish());
        }
        let mut seen = false;
        v.pieces(false, false, |p| {
            seen = true;
            if name == "tiny" {
                assert_eq!(&p.pixels.rgb[..], include_bytes!("data/tiny.rgb"))
            }
        });
        assert!(seen);
        assert!(v.request(false).is_none());
    }
}
