// SPDX-License-Identifier: MIT
//! How Chinese characters are read: in Mandarin for finding and sorting them, in Japanese for finding them. The tables are
//! files of the app (`tables/han.py` makes them out of the Unicode Han Database) and are read when somebody needs them.
use alloc::vec::Vec;

const FIRST: u32 = 0x4E00;
const COUNT: usize = 0x5200;
/// Each syllable: six letters of pinyin, three signs of zhuyin
const NAME: usize = 9;

fn word(b: &[u8], at: usize) -> usize {
    b.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize)
}
/// Of a character of the block that has nearly all of them
fn place(c: char) -> Option<usize> {
    (c as u32).checked_sub(FIRST).map(|i| i as usize).filter(|&i| i < COUNT)
}
/// The place of `wanted` among `n` sorted numbers that begin at `at`, each in the first two of `size` bytes
fn search(b: &[u8], at: usize, size: usize, n: usize, wanted: usize) -> usize {
    let (mut low, mut high) = (0, n);
    while low < high {
        let middle = (low + high) / 2;
        if word(b, at + middle * size) < wanted {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}

/// `assets/han.bin`: Mandarin
#[derive(Debug)]
pub struct Han {
    data: Vec<u8>,
    main: usize,
    more: usize,
    further: usize,
}
impl Han {
    pub const FILE: &str = "/assets/han.bin";
    pub fn new(data: Vec<u8>) -> Option<Han> {
        let (syllables, further) = (word(&data, 0), word(&data, 2));
        let main = 4 + NAME * syllables;
        let more = main + 2 * COUNT;
        (data.len() == more + 4 * further).then_some(Han { data, main, more, further })
    }
    /// Syllable (they are numbered in the order of the alphabet) and tone of the usual reading
    pub fn usual(&self, c: char) -> Option<(u16, u8)> {
        let w = word(&self.data, self.main + 2 * place(c)?);
        (w != 0xFFFF).then_some((w as u16 & 0x3FF, (w >> 10) as u8 & 7))
    }
    /// All of its syllables, the usual one first
    pub fn readings(&self, c: char) -> impl Iterator<Item = u16> + '_ {
        let w = place(c).map_or(0xFFFF, |i| word(&self.data, self.main + 2 * i));
        let first = (w != 0xFFFF).then_some(w as u16 & 0x3FF);
        let mut at = match first {
            Some(_) if w & 0x8000 != 0 => search(&self.data, self.more, 4, self.further, c as usize),
            _ => self.further,
        };
        first.into_iter().chain(core::iter::from_fn(move || {
            let entry = self.more + 4 * at;
            at += 1;
            (at <= self.further && word(&self.data, entry) == c as usize).then(|| word(&self.data, entry + 2) as u16)
        }))
    }
    /// Calls `each` for every character with a syllable that begins with this letter, in pinyin or in zhuyin
    pub(crate) fn beginning(&self, letter: char, mut each: impl FnMut(char)) {
        let begins = |s: u16| {
            let first = if letter.is_ascii() { self.pinyin(s) } else { self.zhuyin(s) }.first();
            first.is_some_and(|&b| b as u32 + if letter.is_ascii() { 0 } else { 0x3104 } == letter as u32)
        };
        let names: Vec<bool> = (0..((self.main - 4) / NAME) as u16).map(begins).collect();
        let mut look = |c: usize, s: usize| {
            if names.get(s) == Some(&true) {
                each(char::from_u32(c as u32).unwrap_or(' '));
            }
        };
        (0..COUNT).for_each(|i| look(FIRST as usize + i, word(&self.data, self.main + 2 * i) & 0x3FF));
        let more = (0..self.further).map(|i| self.more + 4 * i);
        more.for_each(|at| look(word(&self.data, at), word(&self.data, at + 2)));
    }
    fn name(&self, syllable: u16, from: usize, len: usize) -> &[u8] {
        let at = 4 + NAME * syllable as usize + from;
        let all = self.data.get(at..at + len).unwrap_or(&[]);
        &all[..all.iter().position(|&b| b == 0).unwrap_or(len)]
    }
    /// `zhou`, with `v` for ü
    pub fn pinyin(&self, syllable: u16) -> &[u8] {
        self.name(syllable, 0, 6)
    }
    /// `ㄓㄡ`: 1 is ㄅ
    pub fn zhuyin(&self, syllable: u16) -> &[u8] {
        self.name(syllable, 6, 3)
    }
}

/// `assets/kana.bin`: the characters of Japanese
#[derive(Debug)]
pub struct Kana {
    data: Vec<u8>,
    count: usize,
    /// So many places are below 65,536
    wrap: usize,
    /// Where the characters of each 256 begin among the sorted ones
    pages: Vec<u16>,
}
impl Kana {
    pub const FILE: &str = "/assets/kana.bin";
    pub fn new(data: Vec<u8>) -> Option<Kana> {
        let (count, wrap) = (word(&data, 0), word(&data, 2));
        let mut k = Kana { count, wrap, pages: Vec::new(), data };
        if k.data.len() < k.texts() {
            return None;
        }
        k.pages =
            (0..=COUNT >> 8).map(|p| search(&k.data, k.sorted(), 2, count, FIRST as usize + (p << 8)) as u16).collect();
        Some(k)
    }
    fn sorted(&self) -> usize {
        4 + 2 * self.count
    }
    fn texts(&self) -> usize {
        self.sorted() + 4 * self.count + 2
    }
    fn start(&self, i: usize) -> usize {
        self.texts() + word(&self.data, self.sorted() + 2 * (self.count + i)) + if i < self.wrap { 0 } else { 0x10000 }
    }
    /// All readings, each a row of numbers: 1 is ぁ (U+3041). Verbs and adjectives with their whole ending
    pub fn readings(&self, c: char) -> impl Iterator<Item = &[u8]> {
        let all = place(c).and_then(|i| {
            let (from, to) = (*self.pages.get(i >> 8)? as usize, *self.pages.get((i >> 8) + 1)? as usize);
            let i = from + search(&self.data, self.sorted() + 2 * from, 2, to - from, c as usize);
            let there = i < self.count && word(&self.data, self.sorted() + 2 * i) == c as usize;
            self.data.get(self.start(i)..self.start(i + 1)).filter(|_| there)
        });
        all.unwrap_or(&[]).split(|&b| b == 0).filter(|r| !r.is_empty())
    }
    /// Calls `each` for every character with a reading that begins with one of these letters
    pub(crate) fn beginning(&self, letter: impl Fn(char) -> bool, mut each: impl FnMut(char)) {
        let begins: Vec<bool> = (0x3040..0x30A0).map(|c| char::from_u32(c).is_some_and(&letter)).collect();
        let mut at = self.start(0);
        for i in 0..self.count {
            let end = self.start(i + 1);
            let (mut first, mut any) = (true, false);
            for &b in self.data.get(at..end).unwrap_or(&[]) {
                any |= first && begins.get(b as usize) == Some(&true);
                first = b == 0;
            }
            at = end;
            if any {
                each(char::from_u32(word(&self.data, self.sorted() + 2 * i) as u32).unwrap_or(' '));
            }
        }
    }
    /// The place of each character in the order of JIS X 0208, sorted by character
    pub fn order(&self) -> Vec<(u16, u16)> {
        let mut all: Vec<_> = (0..self.count).map(|i| (word(&self.data, 4 + 2 * i) as u16, i as u16)).collect();
        all.sort_unstable();
        all
    }
}

/// `assets/strokes.bin`
#[derive(Debug)]
pub struct Strokes(Vec<u8>);
impl Strokes {
    pub const FILE: &str = "/assets/strokes.bin";
    pub fn new(data: Vec<u8>) -> Option<Strokes> {
        (data.len() == COUNT).then_some(Strokes(data))
    }
    pub fn of(&self, c: char) -> Option<u8> {
        self.0.get(place(c)?).copied().filter(|&n| n > 0)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::{format, string::String, sync::Arc};

    fn file(path: &str) -> Vec<u8> {
        std::fs::read(format!("{}/../..{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }
    pub fn han() -> Arc<Han> {
        Arc::new(Han::new(file(Han::FILE)).unwrap())
    }
    pub fn kana() -> Arc<Kana> {
        Arc::new(Kana::new(file(Kana::FILE)).unwrap())
    }
    pub fn strokes() -> Arc<Strokes> {
        Arc::new(Strokes::new(file(Strokes::FILE)).unwrap())
    }
    #[test]
    fn mandarin() {
        let h = han();
        let all = |c: char| -> Vec<String> {
            let one = |s| {
                let z: String = h.zhuyin(s).iter().filter_map(|&b| char::from_u32(0x3104 + b as u32)).collect();
                format!("{} {z}", std::str::from_utf8(h.pinyin(s)).unwrap())
            };
            h.readings(c).map(one).collect()
        };
        assert_eq!(all('周'), ["zhou ㄓㄡ"]);
        assert_eq!(all('倫'), ["lun ㄌㄨㄣ"]);
        assert_eq!(all('乐'), ["le ㄌㄜ", "yue ㄩㄝ"]);
        assert_eq!(all('女')[0], "nv ㄋㄩ");
        assert_eq!(all('雄'), ["xiong ㄒㄩㄥ"]);
        assert_eq!(all('曾').len(), 2);
        assert_eq!(all('a'), Vec::<String>::new());
        assert_eq!((h.usual('一').map(|u| u.1), h.usual('\u{9fff}')), (Some(1), h.usual('\u{9fff}')));
        // the syllables stand in the order of the alphabet, where ü comes right behind u
        let place = |s| {
            let s = h.pinyin(s);
            (s.iter().map(|&b| if b == b'v' { b'u' } else { b }).collect::<Vec<u8>>(), s)
        };
        assert!((1..h.usual('座').unwrap().0).all(|s| place(s - 1) < place(s)));
        assert!(Han::new(vec![1, 2, 3]).is_none() && Kana::new(vec![9; 9]).is_none() && Strokes::new(vec![]).is_none());
    }
    #[test]
    fn japanese_and_strokes() {
        let k = kana();
        let all = |c: char| -> Vec<String> {
            k.readings(c).map(|r| r.iter().filter_map(|&b| char::from_u32(0x3040 + b as u32)).collect()).collect()
        };
        assert_eq!(all('夏'), ["か", "げ", "なつ"]);
        assert!(all('歌').contains(&"うた".into()) && all('食').contains(&"たべる".into()));
        // the last one, behind the 65,536th byte
        assert!(all('龠').contains(&"やく".into()), "{:?}", all('龠'));
        assert!(all('a').is_empty() && all('\u{4e02}').is_empty());
        let order = k.order();
        let at = |c: char| order[order.binary_search_by_key(&(c as u16), |o| o.0).unwrap()].1;
        assert!(at('亜') == 0 && at('愛') < at('夏') && at('夏') < at('弌'));
        let s = strokes();
        assert_eq!(['一', '周', '龜', 'あ'].map(|c| s.of(c)), [Some(1), Some(8), Some(17), None]);
    }
}
