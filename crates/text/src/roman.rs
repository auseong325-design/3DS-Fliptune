// SPDX-License-Identifier: MIT
//! Japanese typed in Latin letters: `yonezu` finds `米津玄師`, `sakana` finds `サカナクション`. Both ways of writing it that
//! people use (`shi` and `si`), long vowels written out or not (`tokyo`, `toukyou`).
//!
//! A longer question fits no name that a shorter one of the same beginning does not fit, as in `search`.
use crate::{
    han::Kana,
    sound::{cut, is_han, is_kana, noun, softer, CUT},
};
use core::iter;

/// From ぁ on: how each is written. Behind `|` other ways; behind `/` what it is only outside of words
const SPELLED: [&str; 86] = [
    "a",
    "a",
    "i",
    "i",
    "u",
    "u",
    "e",
    "e",
    "o",
    "o",
    "ka",
    "ga",
    "ki",
    "gi",
    "ku",
    "gu",
    "ke",
    "ge",
    "ko",
    "go",
    "sa",
    "za",
    "shi|si",
    "ji|zi",
    "su",
    "zu",
    "se",
    "ze",
    "so",
    "zo",
    "ta",
    "da",
    "chi|ti",
    "ji|di",
    "",
    "tsu|tu",
    "zu|du|dzu",
    "te",
    "de",
    "to",
    "do",
    "na",
    "ni",
    "nu",
    "ne",
    "no",
    "ha/wa",
    "ba",
    "pa",
    "hi",
    "bi",
    "pi",
    "fu|hu",
    "bu",
    "pu",
    "he/e",
    "be",
    "pe",
    "ho",
    "bo",
    "po",
    "ma",
    "mi",
    "mu",
    "me",
    "mo",
    "ya",
    "ya",
    "yu",
    "yu",
    "yo",
    "yo",
    "ra",
    "ri",
    "ru",
    "re",
    "ro",
    "wa",
    "wa",
    "i",
    "e",
    "o|wo",
    "n|nn|m",
    "vu|bu",
    "ka",
    "ke",
];
/// The longest reading and some more
const MOST: usize = 16;

fn spelled(c: char) -> &'static str {
    SPELLED.get((c as usize).wrapping_sub(0x3041)).copied().unwrap_or("")
}
/// A small letter behind another one: what of the first one stays, and what follows. `しゃ` is `sha`, `ふぁ` is `fa`.
fn small(c: char, way: &'static str, next: char) -> Option<(&'static str, &'static str)> {
    let end = way.len().checked_sub(1)?;
    let (front, vowel) = way.split_at(end);
    let glide = match next {
        'ゃ' => "ya",
        'ゅ' => "yu",
        'ょ' => "yo",
        'ぁ' => "a",
        'ぃ' => "i",
        'ぅ' => "u",
        'ぇ' => "e",
        'ぉ' => "o",
        _ => return None,
    };
    Some(match (glide.len(), vowel, front) {
        (2, "i", "sh" | "ch" | "j") => (front, &glide[1..]),
        (2, "i", _) => (front, glide),
        (2, _, "t" | "d" | "f" | "v") => (front, glide),
        (1, _, _) if c == 'う' => ("w", glide),
        (1, _, "f" | "v" | "t" | "d" | "ts" | "sh" | "ch" | "j" | "k" | "g") => (front, glide),
        _ => return None,
    })
}
/// What is still to be read of a character before the name goes on
#[derive(Clone, Copy)]
struct Reading {
    kana: [u8; MOST],
    at: u8,
    len: u8,
}
impl Reading {
    const NONE: Reading = Reading { kana: [0; MOST], at: 0, len: 0 };
    fn new(r: &[u8]) -> Reading {
        let mut kana = [0; MOST];
        let len = r.len().min(MOST);
        kana[..len].copy_from_slice(&r[..len]);
        Reading { kana, at: 0, len: len as u8 }
    }
    fn with(mut self, at: usize, c: char) -> Reading {
        self.kana[at] = (c as u32 - 0x3040) as u8;
        self
    }
    fn next(&mut self) -> Option<char> {
        let c = (self.at < self.len).then(|| self.kana[self.at as usize])?;
        self.at += 1;
        char::from_u32(0x3040 + c as u32)
    }
}
/// The next letter of the reading or, behind it, of the name
fn following(r: &mut Reading, name: &mut &str) -> Option<char> {
    r.next().or_else(|| {
        let c = name.chars().next()?;
        *name = &name[c.len_utf8()..];
        Some(c)
    })
}
/// May a word that begins with this letter begin with this kana?
pub(crate) fn begins(typed: char, c: char) -> bool {
    spelled(c).split(['|', '/']).any(|way| way.starts_with(typed)) || c == 'う' && typed == 'w'
}
pub(crate) struct Roman<'a> {
    pub kana: Option<&'a Kana>,
    pub turns: u32,
}
impl Roman<'_> {
    /// How many bytes of the name are left behind these letters
    pub fn fit(&mut self, typed: &[char], name: &str) -> Option<usize> {
        self.go(typed, Reading::NONE, name, ' ', '\0')
    }
    /// `last`: the kana before this place. `before`: the character of the name that was before it
    fn go(&mut self, typed: &[char], mut r: Reading, name: &str, last: char, before: char) -> Option<usize> {
        let Some(&first) = typed.first() else { return Some(name.len()) };
        self.turns = self.turns.checked_sub(1)?;
        let inside = r.at < r.len;
        let mut rest = name;
        let c = following(&mut r, &mut rest)?;
        if c == ' ' {
            return self.go(typed, r, rest, ' ', before);
        }
        if c.is_ascii() {
            return if c == first { self.go(&typed[1..], r, rest, ' ', c) } else { None };
        }
        // long: not written at all, or as the vowel once more
        let o_or_u = |c: char| spelled(c).split(['|', '/']).next().is_some_and(|s| s.ends_with(['o', 'u']));
        let long = c == 'ー' || matches!((c, last), ('う', l) | ('お', l) if o_or_u(l));
        if long {
            if let Some(left) = self.go(typed, r, rest, last, before) {
                return Some(left);
            }
            if c == 'ー' {
                let same = spelled(last).ends_with(first);
                return if same { self.go(&typed[1..], r, rest, ' ', before) } else { None };
            }
        }
        if c == 'っ' {
            // the next consonant twice; one alone may still become two
            return match typed.get(1) {
                Some(&second) if first == second || (first, second) == ('t', 'c') => {
                    self.go(&typed[1..], r, rest, ' ', before)
                }
                None => self.go(typed, r, rest, ' ', before),
                _ => None,
            };
        }
        if is_kana(c) {
            let before = if inside { before } else { c };
            let (mut after, mut behind) = (r, rest);
            let next = following(&mut after, &mut behind).unwrap_or(' ');
            let all = spelled(c);
            let ways = if inside { all.split('/').next().unwrap_or("") } else { all };
            for way in ways.split(['|', '/']) {
                if let Some((front, end)) = small(c, way, next) {
                    // `kya`, but also `kiya`
                    let left = self.word(typed, [front, end], after, behind, next, before);
                    if left.is_some() {
                        return left;
                    }
                }
                let left = self.word(typed, [way, ""], r, rest, c, before);
                if left.is_some() {
                    return left;
                }
            }
            return None;
        }
        // `井上` is いのうえ, though nobody writes the の
        if first == 'n' && is_han(c) && is_han(before) {
            match typed.get(1) {
                None => return Some(rest.len()),
                Some('o') => {
                    if let Some(left) = self.go(&typed[2..], r, name, ' ', '\0') {
                        return Some(left);
                    }
                }
                _ => {}
            }
        }
        let c = if c == '々' { before } else { c };
        let kana = self.kana.filter(|_| is_han(c))?;
        let next = rest.chars().next().filter(|&c| is_kana(c));
        for reading in kana.readings(c) {
            let whole = Reading::new(reading);
            let letter = |i: usize| char::from_u32(0x3040 + reading[i] as u32).unwrap_or(' ');
            let end = whole.len as usize - 1;
            // が instead of か inside of a word
            let soft = |by| char::from_u32(letter(0) as u32 + by).filter(|&t| before != '\0' && softer(letter(0), t));
            let sharp = match letter(0) {
                'つ' if before != '\0' => Some('ず'),
                'ち' if before != '\0' => Some('じ'),
                _ => None,
            };
            for start in [Some(letter(0)), soft(1), soft(2), sharp].into_iter().flatten() {
                let r = whole.with(0, start);
                if !begins(first, start) {
                    continue;
                }
                let cut = (1..=end).rev().filter(|&n| cut(reading, n, next));
                let cut = cut.map(|n| Reading { len: n as u8, ..r });
                let twin = noun(letter(end)).filter(|_| end > 0).map(|t| r.with(end, t));
                let short = (end > 0 && CUT.contains(&letter(end))).then(|| r.with(end, 'っ'));
                for r in cut.chain(iter::once(r)).chain(twin).chain(short) {
                    if let Some(left) = self.go(typed, r, rest, ' ', c) {
                        return Some(left);
                    }
                }
            }
        }
        None
    }
    /// One kana as it is written; the last one need not be finished.
    fn word(
        &mut self,
        typed: &[char],
        way: [&'static str; 2],
        r: Reading,
        rest: &str,
        last: char,
        before: char,
    ) -> Option<usize> {
        let mut letters = way.iter().flat_map(|s| s.chars());
        let mut n = 0;
        for c in letters.by_ref() {
            match typed.get(n) {
                None => return Some(rest.len()),
                Some(&t) if t == c => n += 1,
                _ => return None,
            }
        }
        if n == 0 {
            return None;
        }
        self.go(&typed[n..], r, rest, last, before)
    }
}
