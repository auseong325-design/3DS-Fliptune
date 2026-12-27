// SPDX-License-Identifier: MIT
//! Files of cameras that keep what the sensor saw, put together here as each maker does it.
use ft_base::Source;
use ft_image::Fit;
use ft_photo::{inspect, small, supported, Answer, Format, Info, Layer};
use std::{fs, sync::Arc};

fn jpeg(name: &str) -> Vec<u8> {
    fs::read(format!("../image/tests/data/{name}")).unwrap()
}
/// A file in the making: numbers in the order of its maker
struct File(Vec<u8>, bool);
impl File {
    fn put(&mut self, b: &[u8]) -> u32 {
        let at = self.0.len().next_multiple_of(2);
        self.0.resize(at, 0);
        self.0.extend(b);
        at as u32
    }
    fn number(&self, v: u32, n: usize) -> Vec<u8> {
        let b = if self.1 { v.to_le_bytes() } else { v.to_be_bytes() };
        if self.1 {
            b[..n].to_vec()
        } else {
            b[4 - n..].to_vec()
        }
    }
    /// Entries of tag, kind, count and value; where the list lies
    fn list(&mut self, entries: &[(u32, u32, u32, u32)], next: u32) -> u32 {
        let mut b = self.number(entries.len() as u32, 2);
        for &(tag, kind, n, v) in entries {
            b.extend([self.number(tag, 2), self.number(kind, 2), self.number(n, 4)].concat());
            b.extend(if kind == 3 && n == 1 { [self.number(v, 2), vec![0; 2]].concat() } else { self.number(v, 4) })
        }
        b.extend(self.number(next, 4));
        self.put(&b)
    }
    fn first(mut self, at: u32) -> Vec<u8> {
        let b = self.number(at, 4);
        self.0[4..8].copy_from_slice(&b);
        self.0
    }
}
fn begun(head: &[u8; 4]) -> File {
    File([&head[..], &[0; 12]].concat(), head[0] == b'I')
}
fn canon(large: &[u8], little: &[u8]) -> Vec<u8> {
    let mut f = begun(b"II*\0");
    let (a, b) = (f.put(large), f.put(little));
    let day = f.put(b"2026:12:25 11:23:45\0");
    let next = f.list(&[(513, 4, 1, b), (514, 4, 1, little.len() as u32)], 0);
    let entries = [
        (256, 3, 1, 6000),
        (259, 3, 1, 6),
        (273, 4, 1, a),
        (274, 3, 1, 6),
        (279, 4, 1, large.len() as u32),
        (306, 2, 20, day),
    ];
    let at = f.list(&entries, next);
    f.first(at)
}
fn nikon(large: &[u8]) -> Vec<u8> {
    let mut f = begun(b"MM\0*");
    let a = f.put(large);
    // the sensor itself is a JPEG too, of a kind that nobody can show
    let mut lossless = jpeg("photo2.jpg");
    let sof = lossless.windows(2).position(|w| w == [0xff, 0xc0]).unwrap();
    lossless[sof + 1] = 0xc3;
    let b = f.put(&lossless);
    let points = f.put(&[90; 8 * 8 * 3]);
    let depth = f.put(&[0, 8, 0, 8, 0, 8]);
    let one = f.list(&[(259, 3, 1, 7), (273, 4, 1, b), (279, 4, 1, lossless.len() as u32)], 0);
    let two = f.list(&[(513, 4, 1, a), (514, 4, 1, large.len() as u32)], 0);
    let both = [f.number(one, 4), f.number(two, 4)].concat();
    let subs = f.put(&both);
    let entries = [
        (256, 3, 1, 8),
        (257, 3, 1, 8),
        (258, 3, 3, depth),
        (259, 3, 1, 1),
        (262, 3, 1, 2),
        (273, 4, 1, points),
        (277, 3, 1, 3),
        (278, 3, 1, 8),
        (279, 4, 1, 192),
        (330, 4, 2, subs),
    ];
    let at = f.list(&entries, 0);
    f.first(at)
}
fn panasonic(large: &[u8]) -> Vec<u8> {
    let mut f = begun(b"IIU\0");
    let a = f.put(large);
    let at = f.list(&[(0x2E, 7, large.len() as u32, a), (274, 3, 1, 8)], 0);
    f.first(at)
}
fn olympus(large: &[u8]) -> Vec<u8> {
    let mut f = begun(b"IIRO");
    let notes = f.put(b"OLYMPUS\0II\x03\0");
    // the list of the notes comes right behind their name, so the one that it points to is counted from here on
    let settings = 12 + 2 + 12 + 4;
    f.list(&[(0x2020, 13, 1, settings)], 0);
    let picture = settings + 2 + 2 * 12 + 4;
    f.list(&[(0x101, 4, 1, picture), (0x102, 4, 1, large.len() as u32)], 0);
    assert_eq!(f.put(large), notes + picture);
    let exif = f.list(&[(0x927C, 7, 99, notes)], 0);
    let at = f.list(&[(34665, 4, 1, exif)], 0);
    f.first(at)
}
fn fuji(large: &[u8]) -> Vec<u8> {
    let mut f = b"FUJIFILMCCD-RAW 0201FF389501".to_vec();
    f.resize(84, 0);
    f.extend(148u32.to_be_bytes());
    f.extend((large.len() as u32).to_be_bytes());
    f.resize(148, 0);
    f.extend(large);
    f
}
fn points(mut l: ft_image::Loader) -> ft_image::Picture {
    while !l.step().unwrap() {}
    l.take().unwrap()
}
fn all(data: &[u8], i: &Info) -> ft_image::Picture {
    let fit = Fit { w: i.w, h: i.h, fill: false };
    points(i.open(Box::new(Arc::new(data.to_vec())), false, [0, 0, i.w, i.h], fit, 2 << 20).unwrap())
}

#[test]
fn finished_pictures() {
    let (large, little) = (jpeg("photo0.jpg"), jpeg("odd.jpg"));
    let plain = inspect(&mut large.as_slice(), false).unwrap();
    let truth = all(&large, &plain);
    for (name, data, held) in [
        ("canon", canon(&large, &little), 6),
        ("nikon", nikon(&large), 1),
        ("panasonic", panasonic(&large), 8),
        ("olympus", olympus(&large), 1),
        ("fuji", fuji(&large), 1),
    ] {
        let i = inspect(&mut data.as_slice(), false).unwrap_or_else(|e| panic!("{name} {e:?}"));
        assert!(matches!(i.kind, Format::Jpeg), "{name}");
        assert_eq!((i.w, i.h, i.orientation), (192, 192, held), "{name}");
        assert_eq!(i.part.map(|p| p.length), Some(large.len() as u64), "{name}");
        assert_eq!(all(&data, &i).rgb, truth.rgb, "{name}");
    }
    // the small print comes out of the small one that lies beside the large one
    let data = canon(&large, &little);
    let fit = Fit { w: 58, h: 58, fill: false };
    let (i, layer, mut job) = small(Box::new(Arc::new(data)), false, true, fit, 1 << 20).unwrap();
    assert_eq!((layer, i.date.map(|d| d.day)), (Layer::Thumbnail, Some(25)));
    while !job.step().unwrap() {}
    let Answer::Pixels(p) = job.finish().unwrap() else { panic!() };
    assert_eq!((p.w, p.h), (58, 41));
}
#[test]
fn a_tiff_shows_itself() {
    let data = fs::read("../image/tests/data/lzw.tif").unwrap();
    let i = inspect(&mut data.as_slice(), false).unwrap();
    assert!(matches!(i.kind, Format::Other) && i.part.is_none());
    assert_eq!((i.w, i.h, i.orientation, i.size()), (37, 29, 6, [29, 37]));
    // nothing but the picture of the sensor
    let mut f = begun(b"II*\0");
    let at = f.list(&[(256, 3, 1, 6000), (257, 3, 1, 4000), (259, 3, 1, 34713)], 0);
    let data = f.first(at);
    assert!(inspect(&mut data.as_slice(), false).is_err());
}
#[test]
fn damaged() {
    let (large, little) = (jpeg("photo0.jpg"), jpeg("odd.jpg"));
    let files = [canon(&large, &little), nikon(&large), panasonic(&large), olympus(&large), fuji(&large)];
    let mut state = 0x9E37u32;
    let mut rand = |n: usize| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as usize % n
    };
    for k in 0..6000 {
        let mut data = files[k % files.len()].clone();
        // what is worth hitting are the lists; they lie at the ends of the files
        for _ in 0..1 + rand(5) {
            let n = data.len();
            let at = if rand(3) == 0 { rand(n) } else { n - 1 - rand(200) };
            data[at] ^= 1 << rand(8)
        }
        if rand(5) == 0 {
            data.truncate(rand(data.len()))
        }
        struct Count(Vec<u8>, usize);
        impl Source for Count {
            fn len(&self) -> u64 {
                self.0.len() as u64
            }
            fn read_at(&mut self, at: u64, b: &mut [u8]) -> ft_base::Res<usize> {
                self.1 += 1;
                self.0.as_slice().read_at(at, b)
            }
        }
        let mut src = Count(data, 0);
        let _ = inspect(&mut src, false);
        assert!(src.1 < 80, "{} readings", src.1);
    }
}
#[test]
fn names() {
    for good in ["a.JPG", "b.orf", "c.Nef", "d.xpm", "e.tiff", "f.bw", "g.dib"] {
        assert!(supported(good), "{good}")
    }
    for bad in ["a", "b.", "c.heic", "d.jpg jpeg", "e.txt", ".raw", "f. "] {
        assert!(!supported(bad), "{bad}")
    }
}
