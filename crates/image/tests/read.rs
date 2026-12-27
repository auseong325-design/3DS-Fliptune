// SPDX-License-Identifier: MIT
use ft_image::{look, Fit, Loader, Marks, Picture};
use std::{
    fs,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
};
fn decode(data: Vec<u8>, fit: Fit, limit: usize) -> Picture {
    let mut loader = Loader::open(Box::new(Arc::new(data)), fit, limit).unwrap();
    for _ in 0..100000 {
        if loader.step().unwrap() {
            return loader.take().unwrap();
        }
    }
    panic!("step bound")
}
#[test]
fn covers() {
    let mut failed = false;
    for line in include_str!("data/cases.txt").lines().chain(include_str!("data/older.txt").lines()) {
        let mut fields = line.split_whitespace();
        let name = fields.next().unwrap();
        let mut number = || fields.next().unwrap().parse::<u32>().unwrap();
        let (w, h, x, y) = (number(), number(), number() as u16, number() as u16);
        let file = format!("tests/data/{name}");
        let data = fs::read(&file).unwrap();
        let (_, a, b) = look(&mut data.as_slice()).unwrap();
        assert_eq!((a, b), (w, h));
        let pic = decode(data, Fit { w: x.max(y), h: x.max(y), fill: false }, 3_000_000);
        assert_eq!((pic.w, pic.h), (x, y));
        let expected = fs::read(format!("{file}.ref")).unwrap();
        assert_eq!(pic.rgb.len(), expected.len());
        let mean = pic.rgb.iter().zip(expected).map(|(a, b)| a.abs_diff(b) as usize).sum::<usize>() as f64
            / pic.rgb.len() as f64;
        eprintln!("{name} {mean:.3}");
        if std::env::var_os("FT_SHEET").is_some() {
            fs::create_dir_all("../../shots").unwrap();
            fs::write(format!("../../shots/{name}.rgb"), &pic.rgb).unwrap()
        }
        failed |= mean >= 2.;
    }
    assert!(!failed)
}

#[test]
fn webp_header_only() {
    let data = b"RIFF\x16\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0\x2b\x01\0\x63\0\0";
    assert_eq!(look(&mut data.as_slice()).unwrap(), (ft_image::Kind::Webp, 300, 100));
    assert!(matches!(
        Loader::open(Box::new(data.as_slice()), Fit { w: 16, h: 16, fill: true }, 200000),
        Err(ft_base::Error::Unsupported(_))
    ));
}
#[test]
fn truncated_rows() {
    for name in ["raw.png", "photo0.jpg", "plain.gif", "bgr.bmp", "prog.jpg"] {
        let mut data = fs::read(format!("tests/data/{name}")).unwrap();
        data.truncate(data.len() * 2 / 3);
        let p = decode(data, Fit { w: 24, h: 24, fill: false }, 400000);
        assert!(p.rgb.iter().any(|&v| v != 128));
        if name != "prog.jpg" {
            assert!(p.rgb.as_chunks::<3>().0.contains(&[128; 3]))
        }
    }
}
#[test]
fn expand_and_pad() {
    let p = decode(include_bytes!("data/tiny.png").to_vec(), Fit { w: 512, h: 512, fill: true }, 1000000);
    assert!(p.rgb.as_chunks::<3>().0.iter().all(|c| *c == p.rgb[..3]));
    let p = decode(include_bytes!("data/tile.png").to_vec(), Fit { w: 6, h: 8, fill: true }, 200000);
    assert_eq!((p.w, p.h), (6, 8));
    let out = ft_image::tile::rgb565(&p, 8).unwrap();
    for y in 0..8 {
        let at = |x| out.as_chunks::<2>().0[ft_image::tile::morton(x, y, 8)];
        assert_eq!(at(5), at(7))
    }
}
#[test]
fn readable() {
    let luma = |rgb: [u8; 3]| {
        let [r, g, b] = rgb.map(|v| {
            let x = v as f64 / 255.;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        });
        0.05 + 0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    for v in 0u8..=255 {
        let mut rgb = vec![v; 3000];
        rgb.extend([v.wrapping_add(71), v.wrapping_add(3), v.wrapping_mul(17)].repeat(850));
        let p = Picture { w: 50, h: 37, rgb };
        let [a, b] = ft_image::colours(&p).map(luma);
        assert!(a.max(b) >= 3. * a.min(b))
    }
}

/// A picture of a camera that was held in any way comes out the right way up.
#[test]
fn turned() {
    let plain = fs::read("tests/data/photo0.jpg").unwrap();
    let fit = || Fit { w: 40, h: 40, fill: false };
    let as_it_is = decode(plain.clone(), fit(), 3_000_000);
    let (w, h) = (as_it_is.w as usize, as_it_is.h as usize);
    let point = |p: &Picture, x: usize, y: usize| {
        let at = 3 * (y * p.w as usize + x);
        [p.rgb[at], p.rgb[at + 1], p.rgb[at + 2]]
    };
    for turn in 0..=9u8 {
        for little in [true, false] {
            let n = |v: u16| if little { v.to_le_bytes() } else { v.to_be_bytes() };
            let mut words =
                if little { b"Exif\0\0II*\0\x08\0\0\0".to_vec() } else { b"Exif\0\0MM\0*\0\0\0\x08".to_vec() };
            words.extend(n(3));
            for (tag, value) in [(0x10F, 9), (0x112, turn as u16), (0x128, 2)] {
                words.extend([n(tag), n(3), n(1 - !little as u16), n(!little as u16), n(value), n(0)].concat());
            }
            words.resize(300, 0);
            let mut file = plain[..2].to_vec();
            file.extend([0xff, 0xe1]);
            file.extend((words.len() as u16 + 2).to_be_bytes());
            file.extend(&words);
            file.extend(&plain[2..]);
            let mut l = Loader::open(Box::new(Arc::new(file)), fit(), 3_000_000).unwrap();
            while !l.step().unwrap() {}
            let said = l.turn();
            assert_eq!(said, if (1..=8).contains(&turn) { turn } else { 0 });
            let p = l.take().unwrap().turned(said).unwrap();
            assert_eq!((p.w, p.h), if said > 4 { (h as u16, w as u16) } else { (w as u16, h as u16) });
            // where the first point of the file is now, and the last one of its first row
            let (right, below) = (p.w as usize - 1, p.h as usize - 1);
            let (first, end) = match said {
                2 => ((right, 0), (0, 0)),
                3 => ((right, below), (0, below)),
                4 => ((0, below), (right, below)),
                5 => ((0, 0), (0, below)),
                6 => ((right, 0), (right, below)),
                7 => ((right, below), (right, 0)),
                8 => ((0, below), (0, 0)),
                _ => ((0, 0), (right, 0)),
            };
            assert_eq!(point(&p, first.0, first.1), point(&as_it_is, 0, 0), "{turn}");
            assert_eq!(point(&p, end.0, end.1), point(&as_it_is, w - 1, 0), "{turn}");
        }
    }
}

/// A part of a picture is the same as that part of the whole of it, also where one gets in without the rows before it.
#[test]
fn parts() {
    for line in include_str!("data/older.txt").lines().chain(["bgr.bmp", "indexed.bmp", "binary.bmp"]) {
        let name = line.split_whitespace().next().unwrap();
        let data = fs::read(format!("tests/data/{name}")).unwrap();
        let (_, w, h) = look(&mut data.as_slice()).unwrap();
        let (w, h) = (w as usize, h as usize);
        let whole = decode(data.clone(), Fit { w: w as u16, h: h as u16, fill: false }, 1_000_000);
        for [x, y, a, b] in [[0, 0, 5, 4], [w - 7, h - 3, 7, 3], [9, 10, 13, 9], [3, h - 1, 1, 1]] {
            let part = [x, y, a, b].map(|v| v as u16);
            let fit = Fit { w: a as u16, h: b as u16, fill: false };
            let mut l = Loader::region(Box::new(Arc::new(data.clone())), part, fit, 1_000_000).unwrap();
            while !l.step().unwrap() {}
            let p = l.take().unwrap();
            for v in 0..b {
                let row = 3 * ((y + v) * w + x);
                assert_eq!(p.rgb[3 * a * v..][..3 * a], whole.rgb[row..][..3 * a], "{name} {part:?} {v}");
            }
        }
    }
}
/// A part of a JPEG that begins at the place of its first row is the same as one that was read from the top of the file, and less
/// is read for it. Places out of another file do no harm.
#[test]
fn marks() {
    struct Counted(Vec<u8>, Arc<AtomicU64>);
    impl ft_base::Source for Counted {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, at: u64, out: &mut [u8]) -> ft_base::Res<usize> {
            // in pieces as small as this the way through the file can be seen
            let out = &mut out[..512.min(self.0.len() - at as usize)];
            out.copy_from_slice(&self.0[at as usize..][..out.len()]);
            self.1.fetch_add(out.len() as u64, Relaxed);
            Ok(out.len())
        }
    }
    let run = |mut l: Loader| {
        while !l.step().unwrap() {}
        l
    };
    let mut all: Vec<Marks> = vec![];
    let mut saved = 0;
    for e in fs::read_dir("tests/data").unwrap().map(|e| e.unwrap().path()) {
        if e.extension().is_none_or(|e| e != "jpg") {
            continue;
        }
        let (data, read) = (fs::read(&e).unwrap(), Arc::new(AtomicU64::new(0)));
        let (_, w, h) = look(&mut data.as_slice()).unwrap();
        let src = || Box::new(Counted(data.clone(), read.clone()));
        let mut l = Loader::open(src(), Fit { w: 40, h: 40, fill: false }, 3_000_000).unwrap();
        l.mark();
        let found = run(l).marks();
        let (w, h) = (w as u16, h as u16);
        for y in [0, h / 3, h * 3 / 4, h - 1] {
            let (rect, fit) = ([w / 5, y, w - w / 5, (h - y).min(20)], Fit { w: w.min(256), h: 20, fill: false });
            let part = |marks: Option<&Marks>| {
                read.store(0, Relaxed);
                let mut l = Loader::region(src(), rect, fit, 3_000_000).unwrap();
                marks.into_iter().for_each(|m| l.jump(m));
                (run(l).take().unwrap().rgb, read.load(Relaxed))
            };
            let (plain, long) = part(None);
            let Some(m) = &found else { continue };
            let (other, short) = part(Some(m));
            assert!(plain == other, "{e:?} {y}");
            assert!(short <= long, "{e:?} {y}: {short} {long}");
            saved += long - short;
        }
        for m in &all {
            let mut l = Loader::region(src(), [0, h - 1, w, 1], Fit { w: 9, h: 9, fill: false }, 3_000_000).unwrap();
            l.jump(m);
            while matches!(l.step(), Ok(false)) {}
        }
        all.extend(found);
    }
    assert!(all.len() > 8 && saved > 20_000, "{} {saved}", all.len());
}

#[test]
fn bmp_bad_bitfields() {
    let mut b = vec![0; 70];
    b[..2].copy_from_slice(b"BM");
    for (at, v) in [
        (10, 66u32),
        (14, 40),
        (18, 1),
        (22, 1),
        (26, 32 << 16 | 1),
        (30, 3),
        (54, u32::MAX),
        (58, 255),
        (62, 255),
        (66, u32::MAX),
    ] {
        b[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    assert!(Loader::open(Box::new(Arc::new(b)), Fit { w: 1, h: 1, fill: false }, 100_000).is_err());
}

#[test]
fn tiled_tiff_with_padding_and_a_crop() {
    // Four 16x16 tiles covering 19 by 21, the right and bottom edges padded.
    let mut b = b"II*\0\x08\0\0\0\x0a\0".to_vec();
    for (tag, n, value) in [
        (256u16, 1u32, 19u32),
        (257, 1, 21),
        (258, 1, 8),
        (259, 1, 1),
        (262, 1, 1),
        (277, 1, 1),
        (322, 1, 16),
        (323, 1, 16),
        (324, 4, 134),
        (325, 4, 150),
    ] {
        b.extend(tag.to_le_bytes());
        b.extend(4u16.to_le_bytes());
        b.extend(n.to_le_bytes());
        b.extend(value.to_le_bytes());
    }
    b.extend([0; 4]);
    for n in [166u32, 422, 678, 934, 256, 256, 256, 256] {
        b.extend(n.to_le_bytes())
    }
    for n in 0..4 {
        b.extend([n * 60; 256])
    }
    let mut l =
        Loader::region(Box::new(Arc::new(b)), [15, 15, 4, 6], Fit { w: 4, h: 6, fill: false }, 1 << 20).unwrap();
    for _ in 0..200 {
        if l.step().unwrap() {
            let p = l.take().unwrap();
            for (k, rgb) in p.rgb.chunks_exact(3).enumerate() {
                assert_eq!(rgb, [60 * u8::from(k % 4 > 0) + 120 * u8::from(k >= 4); 3]);
            }
            return;
        }
    }
    panic!("tiled TIFF did not finish")
}
