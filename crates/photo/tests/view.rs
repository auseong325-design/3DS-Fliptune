// SPDX-License-Identifier: MIT
use ft_photo::*;
fn viewer() -> Viewer {
    let photos = (0..2000).rev().map(|n| Photo { path: format!("/사진/img{n}.jpg"), bytes: 678, date: None }).collect();
    Viewer::new(photos, 1999, 3 << 20).unwrap()
}
fn header(v: &mut Viewer) {
    let r = v.request(false).unwrap();
    let mut info = inspect(&mut include_bytes!("data/j").as_slice(), false).unwrap();
    info.w = 4000;
    info.h = 3000;
    v.accept(r, Ok(Answer::Header(info)));
}
#[test]
fn hour() {
    let mut v = viewer();
    assert_eq!(v.index(), 0);
    assert_eq!(v.photos()[91].name(), "img91.jpg");
    header(&mut v);
    v.zoom(1., [200., 120.]);
    v.changed();
    for i in 0..640 {
        v.touch(i * 17, Some([160, 120]));
        assert!(!v.changed())
    }
    let mut rng = 137u32;
    let mut prev = v.frame().unwrap();
    for i in 0..216000u64 {
        rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
        let now = 11000 + i * 1000 / 60;
        v.touch(
            now,
            match rng % 23 {
                0 => None,
                1 => Some([i16::MAX, i16::MIN]),
                _ => Some([128 + (rng >> 26) as i16, 90 + ((rng >> 13) & 63) as i16]),
            },
        );
        let r = v.frame().unwrap();
        assert!((r.x - prev.x).abs() < 4. && (r.y - prev.y).abs() < 4.);
        prev = r;
        assert!(v.used() <= 3 << 20);
    }
    v.touch(4000000, None);
    v.tick(4000021, 0);
    for _ in 0..60 {
        v.reset();
        for _ in 0..4 {
            v.rotate(1)
        }
        assert_eq!(v.rotation(), 0);
        assert!(v.frame().is_none())
    }
}
#[test]
fn queue() {
    let mut v = viewer();
    assert!(v.request(true).is_none());
    let r = v.request(false).unwrap();
    v.advance(-1);
    assert!(!v.still_wanted(r));
    v.accept(r, Err(ft_base::Error::Stopped));
    assert_eq!(v.index(), 1999);
    for _ in 0..6 {
        let req = v.request(false).unwrap();
        let mut job = req.open(Box::new(include_bytes!("data/j").as_slice())).unwrap();
        while !job.step().unwrap() {}
        v.accept(req, job.finish());
        assert!(v.used() <= 3 << 20);
    }
    assert!(v.request(false).is_none());
    v.slide(2000);
    v.tick(0, 1999);
    assert_eq!(v.index(), 1999);
    v.tick(1, 1);
    assert_eq!(v.index(), 0);
    let mut n = 0;
    v.pieces(false, false, |_| n += 1);
    assert_eq!(n, 1);
}
#[test]
fn double_touch() {
    let mut v = viewer();
    header(&mut v);
    for i in 0..11 {
        let t = i * 125;
        v.touch(t, Some([160, 120]));
        v.touch(t + 5, None);
        v.touch(t + 15, Some([161, 119]));
        v.touch(t + 32, None);
        v.tick(t + 70, 0);
        assert_eq!(v.index(), 0);
        assert_eq!(v.frame().is_some(), i % 4 == 1 || i % 4 == 2)
    }
}

#[test]
fn stereo_and_turns() {
    let mut src = include_bytes!("data/pair").as_slice();
    let mut i = inspect(&mut src, false).unwrap();
    for turn in 1..=8 {
        i.orientation = turn;
        for p in [[0., 0.], [1., 1.], [0., 1.], [1., 0.], [0.75, 0.5]] {
            assert_eq!(i.encoded(i.upright(p)), p)
        }
    }
    let mut v =
        Viewer::new(vec![Photo { path: "X.MPO".into(), bytes: src.len() as u64, date: None }], 0, 3000000).unwrap();
    v.stereo(true, 4.);
    for _ in 0..4 {
        let request = v.request(false).unwrap();
        let mut job = request.open(Box::new(src)).unwrap();
        while !job.step().unwrap() {}
        v.accept(request, job.finish())
    }
    assert!(v.request(false).is_none());
    let mut corners = [[0.; 2]; 2];
    for eye in [false, true] {
        v.pieces(false, eye, |p| {
            assert_eq!(p.key.right, eye);
            assert_eq!(p.key.layer, Layer::Preview);
            corners[eye as usize] = p.corners[0]
        })
    }
    assert_eq!(corners[0][0] - corners[1][0], 8.);
    assert_eq!(corners[0][1], corners[1][1]);
}
/// A closer look at a large photo: at every scale the whole screen is covered by parts as fine as it, also right after another
/// scale that has filled the memory with its own.
#[test]
fn closer() {
    let mut v = viewer();
    header(&mut v);
    let there = |v: &mut Viewer, by: Option<u8>| {
        let here = v.index();
        for _ in 0..40 {
            let Some(r) = v.request(false) else { break };
            if r.key.index != here {
                v.accept(r, Err(ft_base::Error::Stopped));
                break;
            }
            let (w, h) = match r.key.layer {
                Layer::Tile([_, _, w, h], b) => {
                    assert_eq!(Some(b), by);
                    (w.div_ceil(b as u16), h.div_ceil(b as u16))
                }
                l => {
                    assert_eq!((l, by), (Layer::Preview, None));
                    (640, 480)
                }
            };
            let size = w.next_multiple_of(8) as usize * h.next_multiple_of(8) as usize * 2;
            v.accept(r, Ok(Answer::Tiles(ft_image::Picture { w, h, rgb: vec![0; size] })));
            assert!(v.used() <= 3 << 20);
        }
        let mut covered = 0.0;
        v.pieces(false, false, |p| {
            if matches!((p.key.layer, by), (Layer::Preview, None))
                || matches!(p.key.layer, Layer::Tile(_, b) if Some(b) == by)
            {
                let [a, _, c, _] = p.corners;
                covered += (c[0].min(400.0) - a[0].max(0.0)) * (c[1].min(240.0) - a[1].max(0.0));
            }
        });
        covered
    };
    let full = 400.0 * 240.0;
    let whole = v.whole();
    assert!((there(&mut v, None) - 320.0 * 240.0).abs() < 1.0);
    // twice as large it is still as fine as the screen
    v.zoom(whole * 2.0, [200.0, 120.0]);
    assert!((there(&mut v, None) - full).abs() < 1.0);
    for (by, scale) in [(2, 4.0), (1, 8.0), (2, 4.0), (1, 12.5), (1, 8.0)] {
        v.zoom(whole * scale, [200.0, 120.0]);
        assert!((there(&mut v, Some(by)) - full).abs() < 1.0, "{scale}");
    }
}
