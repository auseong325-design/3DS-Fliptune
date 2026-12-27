// SPDX-License-Identifier: MIT
//! Words of the screens in the languages that are not in the program: one file for each, made by `tools/words.py pack`.
//! The source holds Korean and English beside each other; both together are the key.
use crate::tongue::Tongue;
use alloc::{boxed::Box, string::String, vec::Vec};
use core::fmt::{Display, Write};

/// One word or sentence of the screens, in the two languages of the source: Korean, English
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair(pub &'static str, pub &'static str);

const fn over(mut h: u32, s: &[u8]) -> u32 {
    let mut i = 0;
    while i < s.len() {
        h = (h ^ s[i] as u32).wrapping_mul(0x0100_0193);
        i += 1;
    }
    h
}
/// FNV-1a over both, with a sign between them that is in no word
pub const fn key(korean: &str, english: &str) -> u32 {
    over(over(over(0x811C_9DC5, korean.as_bytes()), &[0x1F]), english.as_bytes())
}
/// The same for a pair that means two things: `sense` tells them apart, and is empty for all others.
pub const fn key_in(korean: &str, english: &str, sense: &str) -> u32 {
    let h = key(korean, english);
    if sense.is_empty() {
        return h;
    }
    over(over(h, &[0x1F]), sense.as_bytes())
}

/// The words of one language. Made once for as long as the program runs, so that a word can be lent for ever.
pub struct Table {
    /// Sorted
    keys: &'static [u32],
    /// Where the word of the key begins and, one further, where it ends
    ends: &'static [u16],
    pool: &'static str,
}
/// `FTW1`, CRC-32 of all that follows, how many words (16 bits), keys, ends (one more than words), words
const MAGIC: &[u8; 4] = b"FTW1";
impl Table {
    /// Reads a file and keeps what is in it for ever. Nothing if a byte of it is wrong or there is no memory.
    pub fn new(file: &[u8]) -> Option<Table> {
        let rest = file.strip_prefix(MAGIC)?;
        let (crc, rest) = rest.split_first_chunk::<4>()?;
        if ft_base::crc32(0, rest) != u32::from_le_bytes(*crc) {
            return None;
        }
        let (n, rest) = rest.split_first_chunk::<2>()?;
        let n = u16::from_le_bytes(*n) as usize;
        let (keys, rest) = rest.split_at_checked(4 * n)?;
        let (ends, pool) = rest.split_at_checked(2 * (n + 1))?;
        let pool = core::str::from_utf8(pool).ok()?;
        let keys = own(keys.as_chunks().0.iter().map(|&b| u32::from_le_bytes(b)))?;
        let ends = own(ends.as_chunks().0.iter().map(|&b| u16::from_le_bytes(b)))?;
        let mut kept = String::new();
        kept.try_reserve_exact(pool.len()).ok()?;
        kept.push_str(pool);
        Some(Table { keys, ends, pool: String::leak(kept) })
    }
    pub fn get(&self, key: u32) -> Option<&'static str> {
        let i = self.keys.binary_search(&key).ok()?;
        self.pool.get(*self.ends.get(i)? as usize..*self.ends.get(i + 1)? as usize)
    }
    pub fn len(&self) -> usize {
        self.keys.len()
    }
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}
/// A file with these words, as `tools/words.py pack` writes it: for tests
pub fn file(words: &[(Pair, &str)]) -> Vec<u8> {
    let mut words: Vec<_> = words.iter().map(|(p, word)| (key(p.0, p.1), *word)).collect();
    words.sort();
    let mut b = (words.len() as u16).to_le_bytes().to_vec();
    words.iter().for_each(|w| b.extend(w.0.to_le_bytes()));
    let mut end = 0u16;
    b.extend(end.to_le_bytes());
    for w in &words {
        end += w.1.len() as u16;
        b.extend(end.to_le_bytes());
    }
    words.iter().for_each(|w| b.extend(w.1.as_bytes()));
    [&MAGIC[..], &ft_base::crc32(0, &b).to_le_bytes(), &b].concat()
}
fn own<T>(all: impl ExactSizeIterator<Item = T>) -> Option<&'static [T]> {
    let mut v = Vec::new();
    v.try_reserve_exact(all.len()).ok()?;
    v.extend(all);
    Some(Box::leak(v.into_boxed_slice()))
}

/// The form of a noun beside `n`: the forms stand one after the other with `|` between them, in the order of `Plural`. The last
/// one where there are too few.
pub fn form<'s>(forms: &'s str, tongue: &Tongue, n: u32) -> &'s str {
    let mut all = forms.split('|');
    let last = all.clone().next_back().unwrap_or("");
    all.nth(tongue.plural.form(n)).unwrap_or(last)
}
/// A sentence with values in its places `{0}` to `{9}`. A place without a value stays empty.
pub fn put(out: &mut impl Write, sentence: &str, values: &[&dyn Display]) -> core::fmt::Result {
    let mut rest = sentence;
    while let Some(at) = rest.find('{') {
        let (before, place) = rest.split_at(at);
        out.write_str(before)?;
        let &[b'{', digit @ b'0'..=b'9', b'}', ..] = place.as_bytes() else {
            out.write_str("{")?;
            rest = &place[1..];
            continue;
        };
        if let Some(v) = values.get((digit - b'0') as usize) {
            write!(out, "{v}")?;
        }
        rest = &place[3..];
    }
    out.write_str(rest)
}
/// The same as a text of its own
pub fn fill(sentence: &str, values: &[&dyn Display]) -> String {
    let mut s = String::new();
    let _ = put(&mut s, sentence, values);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tongue::{by_code, ALL, ENGLISH};
    use std::format;

    #[test]
    fn the_key_is_the_one_of_the_tool() {
        assert_eq!(key("곡", "Songs"), 0x40F520F0);
        assert_ne!(key("다음", "Next"), key("다음에", "Next"));
        assert_ne!(key("a", "b"), key("ab", ""));
        assert_eq!((key_in("5월", "May", ""), key_in("5월", "May", "short")), (0xCD07294D, 0xB87E6BE0));
    }
    #[test]
    fn words_are_found() {
        let own = [("곡", "Songs", "Lieder"), ("곡", "Song", "Lied"), ("가", "A", "Ä"), ("없음", "", "")];
        let t = Table::new(&file(&own.map(|w| (Pair(w.0, w.1), w.2)))).unwrap();
        assert_eq!(t.len(), 4);
        for (ko, en, word) in own {
            assert_eq!(t.get(key(ko, en)), Some(word));
        }
        assert_eq!(t.get(key("곡", "songs")), None);
    }
    #[test]
    fn a_damaged_file_is_no_language() {
        let f = file(&[(Pair("곡", "Song"), "Lied"), (Pair("곡", "Songs"), "Lieder")]);
        assert!((0..f.len()).all(|n| Table::new(&f[..n]).is_none()));
        for i in 0..f.len() {
            let mut g = f.clone();
            g[i] ^= 0x10;
            assert!(Table::new(&g).is_none(), "{i}");
        }
        assert!(Table::new(&file(&[])).unwrap().is_empty());
        // lengths that lie, with the right sum
        for n in [1u16, 200, u16::MAX] {
            let b = [&n.to_le_bytes()[..], &[9; 11]].concat();
            let t = Table::new(&[&MAGIC[..], &ft_base::crc32(0, &b).to_le_bytes(), &b].concat());
            assert!(t.is_none_or(|t| t.get(0x0909_0909).is_none()));
        }
    }
    #[test]
    fn values_stand_where_the_sentence_wants_them() {
        assert_eq!(fill("{1}, {0}", &[&"26 Dec", &"Sat"]), "Sat, 26 Dec");
        assert_eq!(fill("{0}{0} {2}{", &[&1, &2]), "11 {");
        assert_eq!(fill("{a} {10}", &[&1, &2]), "{a} {10}");
    }
    #[test]
    fn a_number_picks_its_form() {
        let russian = &ALL[by_code("ru").unwrap()];
        let said = |n: u32| format!("{n} {}", form("песня|песни|песен", russian, n));
        assert_eq!([1, 3, 11, 21, 112].map(said), ["1 песня", "3 песни", "11 песен", "21 песня", "112 песен"]);
        assert_eq!(["one|more", "same"].map(|f| form(f, &ALL[ENGLISH], 5)), ["more", "same"]);
        assert_eq!(form("one|two", russian, 5), "two");
    }
}
