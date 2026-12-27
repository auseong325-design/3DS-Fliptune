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
                    assert!(matches!(l, Layer::Thumbnail | Layer::Preview) && by.is_none());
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

#[test]
fn wide_detail_stays_in_the_same_ten_textures() {
    let mut v = viewer();
    header(&mut v);
    v.wide(true);
    for (turn, scale) in [(0, 0.16), (0, 0.31), (1, 0.47), (1, 0.5), (0, 0.6), (1, 0.79), (0, 0.8), (0, 0.95), (1, 1.)]
    {
        v.rotate(turn);
        v.zoom(scale, [200., 120.]);
        for _ in 0..16 {
            let Some(r) = v.request(false) else { break };
            if r.key.index != v.index() {
                v.accept(r, Err(ft_base::Error::Stopped));
                break;
            }
            let (w, h) = match r.key.layer {
                Layer::Detail([_, _, w, h], side, turned) => {
                    assert_eq!(turned, v.rotation() % 2 == 1);
                    assert!(scale < 0.8);
                    let n = |n| (u32::from(n) * 256).div_ceil(u32::from(side.max(256))) as u16;
                    if turned {
                        (n(w).min(256), n(h))
                    } else {
                        (n(w), n(h).min(256))
                    }
                }
                Layer::Tile([_, _, w, h], 1) if scale >= 0.8 => (w, h),
                Layer::Thumbnail | Layer::Preview => (640, 480),
                l => panic!("{l:?}"),
            };
            if v.current_tile(r.key.layer) {
                assert!(w.max(h) <= 256);
            }
            let bytes = w.next_multiple_of(8) as usize * h.next_multiple_of(8) as usize * 2;
            v.accept(r, Ok(Answer::Tiles(ft_image::Picture { w, h, rgb: vec![0; bytes] })));
            assert!(v.used() <= 3 << 20);
        }
        let (mut area, mut count) = (0., 0);
        v.pieces(false, false, |p| {
            if v.current_tile(p.key.layer) {
                let [a, _, b, _] = p.corners;
                area += (a[0].max(b[0]).min(400.) - a[0].min(b[0]).max(0.))
                    * (a[1].max(b[1]).min(240.) - a[1].min(b[1]).max(0.));
                count += 1;
            }
        });
        assert!(count <= 10 && (area - 96000.).abs() < 1., "{scale} {count} {area}");
    }
}
#[test]
fn only_the_selected_large_jpeg_gets_a_first_pass() {
    let mut i = inspect(&mut include_bytes!("data/j").as_slice(), false).unwrap();
    i.w = 2000;
    for (height, first) in [(1499, Layer::Preview), (1500, Layer::Thumbnail)] {
        let mut v = viewer();
        i.h = height;
        v.know(0, i);
        let req = v.request(false).unwrap();
        assert_eq!(req.key.layer, first);
        if first == Layer::Thumbnail {
            v.accept(req, Err(ft_base::Error::Bad("thumbnail")));
            assert!(v.error().is_none());
            assert_eq!(v.request(false).unwrap().key.layer, Layer::Preview);
        }
    }
    let mut v = viewer();
    v.know(1, i);
    v.know(0, i);
    for layer in [Layer::Thumbnail, Layer::Preview] {
        let req = v.request(false).unwrap();
        assert_eq!(req.key.layer, layer);
        v.accept(req, Ok(Answer::Pixels(ft_image::Picture { w: 1, h: 1, rgb: vec![1; 3] })));
        assert_eq!(v.beside(0).unwrap().0, layer);
    }
    assert_eq!(v.next(), Some(Key { index: 1, layer: Layer::Preview, right: false }));
}

#[test]
#[ignore]
fn long_large_jpeg() {
    let data = std::fs::read(std::env::var("FT_LARGE_JPEG").unwrap()).unwrap();
    let data: &'static [u8] = data.leak();
    let mut v = viewer();
    for layer in [Layer::Header, Layer::Thumbnail, Layer::Preview] {
        let req = v.request(false).unwrap();
        assert_eq!(req.key.layer, layer);
        let start = std::time::Instant::now();
        let mut job = req.open(Box::new(data)).unwrap();
        while !job.step().unwrap() {}
        v.accept(req, job.finish());
        println!("{layer:?} PC {:?}", start.elapsed());
        if layer != Layer::Header {
            let (got, p, _) = v.beside(0).unwrap();
            assert_eq!(got, layer);
            assert_eq!((p.w, p.h), if layer == Layer::Thumbnail { (407, 305) } else { (640, 480) });
        }
    }
    v.wide(true);
    for turn in 0..2 {
        v.rotate(turn);
        v.zoom(0.25, [200., 120.]);
        let r = v.request(false).unwrap();
        assert!(matches!(r.key.layer, Layer::Detail(_, 512, _)));
        let mut job = r.open(Box::new(data)).unwrap();
        while !job.step().unwrap() {}
        let Answer::Pixels(p) = job.finish().unwrap() else { panic!() };
        assert_eq!((p.w, p.h), if turn == 0 { (256, 512) } else { (512, 256) });
        v.accept(r, Ok(Answer::Pixels(p)));
    }
}
