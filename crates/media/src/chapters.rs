// SPDX-License-Identifier: MIT
//! A whole record in one file that says itself where its songs begin, or a book with its chapters.
use crate::cue::{self, Sheet, Track};
use alloc::{
    boxed::Box,
    string::{String, ToString},
    vec::Vec,
};

/// Bytes of a cue sheet inside of a file
pub(crate) const LONGEST: usize = 64 << 10;
const MOST: usize = 512;

/// The beginnings and names that a file has, in any order
#[derive(Default)]
pub(crate) struct Chapters {
    all: Vec<(u64, String)>,
    /// For those whose times and names come one by one: `CHAPTER001=00:01:02.345`, `CHAPTER001NAME=Two`
    numbers: Vec<u16>,
}
impl Chapters {
    /// `scale` units of `at` are a second. False if there are too many.
    pub fn add(&mut self, at: u64, scale: u64, title: &str) -> bool {
        let room = self.all.len() < MOST;
        if room {
            let at = (at as u128 * 75 + scale as u128 / 2) / scale.max(1) as u128;
            self.all.push((at.min(u32::MAX as u128) as u64, title.trim().to_string()));
        }
        room
    }
    pub fn any(&self) -> bool {
        !self.all.is_empty()
    }
    /// False if this is no field of that kind.
    pub fn field(&mut self, key: &str, value: &str) -> bool {
        let Some(rest) = key.strip_prefix("CHAPTER") else { return false };
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (number, kind) = rest.split_at(digits);
        let Ok(number) = number.parse::<u16>() else { return false };
        let known = self.numbers.iter().position(|&n| n == number);
        match (kind, known) {
            ("NAME", Some(i)) => self.all[i].1 = value.trim().to_string(),
            ("", None) if self.all.len() < MOST => {
                let ms = value.trim().split(':').try_fold(0u64, |sum, part| {
                    let (whole, rest) = part.split_once('.').unwrap_or((part, ""));
                    let rest = rest.get(..rest.len().min(3)).unwrap_or("");
                    let scale = [1000, 100, 10, 1][rest.len()];
                    let rest = if rest.is_empty() { 0 } else { rest.parse::<u64>().ok()? };
                    (sum.min(1 << 40) * 60).checked_add(whole.parse::<u32>().ok()? as u64 * 1000 + rest * scale)
                });
                if let Some(ms) = ms {
                    self.add(ms, 1000, "");
                    self.numbers.push(number);
                }
            }
            _ => {}
        }
        true
    }
    pub fn sheet(mut self) -> Option<Box<Sheet>> {
        self.all.sort_by_key(|c| c.0);
        self.all.dedup_by_key(|c| c.0);
        let ends: Vec<_> = self.all.iter().skip(1).map(|c| Some(c.0 as u32)).chain([None]).collect();
        let track = |(i, ((at, title), end)): (usize, ((u64, String), Option<u32>))| Track {
            file: String::new(),
            number: i as u16 + 1,
            title,
            performer: String::new(),
            start: at as u32,
            end,
        };
        let tracks = self.all.into_iter().zip(ends).enumerate().map(track).collect();
        several(Sheet { tracks, ..Sheet::default() })
    }
}
/// One song is no more than the file.
fn several(s: Sheet) -> Option<Box<Sheet>> {
    let of_one = s.tracks.windows(2).all(|t| t[0].file == t[1].file && t[0].number < t[1].number);
    (s.tracks.len() > 1 && of_one).then(|| Box::new(s))
}
/// A sheet as text
pub(crate) fn text(b: &[u8]) -> Option<Box<Sheet>> {
    let end = b.iter().rposition(|&c| c != 0).map_or(0, |n| n + 1);
    several(cue::parse(&b[..end]).ok()?)
}
/// The block that FLAC has for it: without names, its places count frames
pub(crate) fn flac(b: &[u8], rate: u32) -> Option<Box<Sheet>> {
    let number = |b: &[u8]| b.iter().fold(0, |n, &b| n << 8 | b as u64);
    let (mut all, mut at) = (Chapters::default(), 396);
    for _ in 0..*b.get(395)? {
        let t = b.get(at..at + 36)?;
        at += 36 + 12 * t[35] as usize;
        let points = b.get(at - 12 * t[35] as usize..at)?;
        // the end of the disc, and data
        if t[8] >= 100 || t[21] & 0x80 != 0 {
            continue;
        }
        if let Some(p) = points.as_chunks::<12>().0.iter().find(|p| p[8] == 1) {
            all.add(number(&t[..8]).saturating_add(number(&p[..8])), rate as u64, "");
        }
    }
    all.sheet()
}

#[test]
fn fields() {
    let mut c = Chapters::default();
    for (k, v) in [
        ("CHAPTER002", "00:01:02.5"),
        ("CHAPTER001", "00:00:00.000"),
        ("CHAPTER002NAME", " Two "),
        ("CHAPTER003", "x:1"),
        ("CHAPTER004", "9999999999:1"),
        ("CHAPTER009NAME", "lost"),
    ] {
        assert!(c.field(k, v));
    }
    assert!(!c.field("CHAPTERS", "1") && !c.field("TITLE", "1"));
    let s = c.sheet().unwrap();
    let all: Vec<_> = s.tracks.iter().map(|t| (t.number, t.start, t.end, &t.title[..])).collect();
    assert_eq!(all, [(1, 0, Some(4688), ""), (2, 4688, None, "Two")]);
    let mut one = Chapters::default();
    one.add(5, 1, "One");
    assert!(one.sheet().is_none());
}
/// `python3 tools/chapters.py` has made them.
#[test]
fn in_every_container() {
    let file = |e: &str| {
        std::fs::read(alloc::format!("{}/tests/chapters/a.{e}", env!("CARGO_MANIFEST_DIR")))
            .expect("the files of the test")
    };
    let look = |b: &[u8], name: &str| crate::probe(&mut &b[..], name).unwrap().sheet;
    let want = [(1, 0, Some(75)), (2, 75, Some(187)), (3, 187, None)];
    let names = ["One", "둘", "Three"];
    let check = |b: &[u8], name: &str| {
        let s = look(b, name).unwrap_or_else(|| panic!("{name}"));
        // half a second is 37.5 of them
        let all: Vec<_> = s.tracks.iter().map(|t| (t.number, t.start & !1, t.end.map(|e| e & !1))).collect();
        let want = want.map(|w: (u16, u32, Option<u32>)| (w.0, w.1 & !1, w.2.map(|e| e & !1)));
        assert!(all == want || all[1..] == [(2, 74, Some(188)), (3, 188, None)], "{name} {all:?}");
        assert_eq!(s.tracks.iter().map(|t| &t.title[..]).collect::<Vec<_>>(), names, "{name}");
        s
    };
    for ext in ["m4b", "mka", "mp3", "ogg", "flac", "wv"] {
        let b = file(ext);
        let s = check(&b, &alloc::format!("a.{ext}"));
        if matches!(ext, "flac" | "wv") {
            assert_eq!((&s.title[..], &s.performer[..], &s.tracks[1].performer[..]), ("Record", "Band", "Guest"));
        }
        let mut r = ft_base::Rng::new(5);
        for _ in 0..1000 {
            let mut b = b.clone();
            for _ in 0..1 + r.below(6) {
                let front = if r.below(2) == 0 { 900 } else { b.len() as u32 };
                let at = r.below(front) as usize;
                b[at] = r.below(256) as u8;
            }
            if r.below(4) == 0 {
                b.truncate(r.below(b.len() as u32) as usize);
            }
            if let Ok(i) = crate::probe(&mut &b[..], ext) {
                assert!(i
                    .sheet
                    .is_none_or(|s| s.tracks.len() > 1 && s.tracks.is_sorted_by(|a, b| a.number < b.number)));
            }
        }
    }
    // the same as iTunes has it, only as a track of texts
    let mut b = file("m4b");
    let at = b.windows(4).position(|w| w == b"chpl").unwrap();
    b[at..at + 4].copy_from_slice(b"skip");
    check(&b, "a.m4b");
}
#[test]
fn the_block_of_flac() {
    let mut b = alloc::vec![0; 395];
    b.push(4);
    for (at, number, data) in [(0u64, 1, 0), (44_100, 2, 0), (88_200, 3, 0x80), (132_300, 170, 0)] {
        b.extend(at.to_be_bytes());
        b.push(number);
        b.extend([0; 12]);
        b.push(data);
        b.extend([0; 13]);
        b.push(if number == 170 { 0 } else { 2 });
        if number != 170 {
            b.extend([0; 12]);
            b.extend(588u64.to_be_bytes());
            b.extend([1, 0, 0, 0]);
        }
    }
    let s = flac(&b, 44_100).unwrap();
    assert_eq!(s.tracks.iter().map(|t| t.start).collect::<Vec<_>>(), [1, 76]);
    for n in 0..b.len() {
        flac(&b[..n], 44_100);
    }
}
