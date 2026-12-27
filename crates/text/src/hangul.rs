// SPDX-License-Identifier: MIT
//! Syllables taken apart and put together, and typing them on a two-set keyboard.
//! Single letters are the ones a keyboard types, `ㄱ` to `ㅣ` (U+3131 to U+3163), not the joining ones of U+1100.
use alloc::{string::String, vec::Vec};

pub const FIRST: [char; 19] =
    ['ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];
pub const MIDDLES: u8 = 21;
/// Place 0 stands for no last letter.
pub const LAST: [char; 28] = [
    '\0', 'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ', 'ㅂ', 'ㅄ',
    'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
/// Letters made with two strokes of the keyboard. `ㄲ` or `ㅒ` are one stroke, with shift.
const PAIRS: [(char, char, char); 18] = [
    ('ㄱ', 'ㅅ', 'ㄳ'),
    ('ㄴ', 'ㅈ', 'ㄵ'),
    ('ㄴ', 'ㅎ', 'ㄶ'),
    ('ㄹ', 'ㄱ', 'ㄺ'),
    ('ㄹ', 'ㅁ', 'ㄻ'),
    ('ㄹ', 'ㅂ', 'ㄼ'),
    ('ㄹ', 'ㅅ', 'ㄽ'),
    ('ㄹ', 'ㅌ', 'ㄾ'),
    ('ㄹ', 'ㅍ', 'ㄿ'),
    ('ㄹ', 'ㅎ', 'ㅀ'),
    ('ㅂ', 'ㅅ', 'ㅄ'),
    ('ㅗ', 'ㅏ', 'ㅘ'),
    ('ㅗ', 'ㅐ', 'ㅙ'),
    ('ㅗ', 'ㅣ', 'ㅚ'),
    ('ㅜ', 'ㅓ', 'ㅝ'),
    ('ㅜ', 'ㅔ', 'ㅞ'),
    ('ㅜ', 'ㅣ', 'ㅟ'),
    ('ㅡ', 'ㅣ', 'ㅢ'),
];
const GA: u32 = 0xAC00;

/// `각` → (0, 0, 1): places in the lists of first, middle and last letters; last 0 means none.
pub fn split(c: char) -> Option<(u8, u8, u8)> {
    let n = (c as u32).wrapping_sub(GA);
    (n < 19 * 21 * 28).then_some(((n / 588) as u8, (n / 28 % 21) as u8, (n % 28) as u8))
}
/// Places that do not exist give U+FFFD.
pub fn join(first: u8, middle: u8, last: u8) -> char {
    let ok = first < 19 && middle < MIDDLES && last < 28;
    char::from_u32(GA + (first as u32 * 21 + middle as u32) * 28 + last as u32).filter(|_| ok).unwrap_or('\u{fffd}')
}
/// The first letter of a syllable (`봄` → `ㅂ`), or the consonant itself. `ㄳ` begins with `ㄱ`; vowels have none.
pub fn first(c: char) -> Option<char> {
    match split(c) {
        Some((f, ..)) => Some(FIRST[f as usize]),
        None if is_consonant(c) => Some(halves(c).map_or(c, |(a, _)| a)),
        None => None,
    }
}
/// The keystrokes that type a text: `과` → `ㄱㅗㅏ`. What is not Korean is its own keystroke.
pub fn keys(text: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut stroke = |c| match halves(c) {
        Some((a, b)) => out.extend([a, b]),
        None => out.push(c),
    };
    for c in text.chars() {
        let Some((f, m, l)) = split(c) else {
            stroke(c);
            continue;
        };
        stroke(FIRST[f as usize]);
        stroke(middle(m));
        if l > 0 {
            stroke(LAST[l as usize]);
        }
    }
    out
}

pub(crate) fn is_consonant(c: char) -> bool {
    ('ㄱ'..='ㅎ').contains(&c)
}
pub(crate) fn is_vowel(c: char) -> bool {
    ('ㅏ'..='ㅣ').contains(&c)
}
/// The vowels lie in the same order in Unicode.
pub(crate) fn middle(place: u8) -> char {
    char::from_u32('ㅏ' as u32 + place as u32).unwrap_or('ㅣ')
}
pub(crate) fn halves(c: char) -> Option<(char, char)> {
    PAIRS.iter().find(|p| p.2 == c).map(|p| (p.0, p.1))
}
fn pair(a: char, b: char) -> Option<char> {
    PAIRS.iter().find(|p| p.0 == a && p.1 == b).map(|p| p.2)
}

/// Two-set typing. Holds what the last syllable is made of; the text itself belongs to the caller.
#[derive(Clone, Debug, Default)]
pub struct Composer {
    first: Option<char>,
    middle: Option<char>,
    /// Only with a first and a middle one
    last: Option<char>,
}
impl Composer {
    pub fn new() -> Self {
        Self::default()
    }
    /// A letter such as `ㄱ`, `ㅏ`, `ㄲ`, `ㅖ`. Moves a last consonant over to the next syllable when a vowel follows.
    pub fn key(&mut self, text: &mut String, letter: char) {
        self.check(text);
        if let Some((a, b)) = halves(letter) {
            self.key(text, a);
            self.key(text, b);
        } else if is_vowel(letter) {
            self.vowel(text, letter);
        } else if is_consonant(letter) {
            self.consonant(text, letter);
        } else {
            self.other(text, letter);
        }
    }
    /// Any other character: ends the syllable.
    pub fn other(&mut self, text: &mut String, c: char) {
        self.end();
        text.push(c);
    }
    /// Takes back one keystroke while a syllable is being made, one character otherwise. False when there was nothing.
    pub fn back(&mut self, text: &mut String) -> bool {
        self.check(text);
        let was = text.pop();
        let part = [&mut self.last, &mut self.middle, &mut self.first].into_iter().find(|p| p.is_some());
        if let Some(part) = part {
            *part = part.and_then(halves).map(|(a, _)| a);
            text.extend(self.shown());
        }
        was.is_some()
    }
    pub fn end(&mut self) {
        *self = Self::default();
    }
    /// The last syllable is still open (drawn with a line under it).
    pub fn open(&self) -> bool {
        self.shown().is_some()
    }

    fn vowel(&mut self, text: &mut String, v: char) {
        if let Some(l) = self.last {
            let (stays, goes) = halves(l).map_or((None, l), |(a, b)| (Some(a), b));
            self.last = stays;
            self.show(text);
            *self = Composer { first: Some(goes), middle: Some(v), last: None };
            text.extend(self.shown());
        } else if let Some(both) = self.middle.and_then(|m| pair(m, v)) {
            self.middle = Some(both);
            self.show(text);
        } else if self.first.is_some() && self.middle.is_none() {
            self.middle = Some(v);
            self.show(text);
        } else {
            *self = Composer { middle: Some(v), ..Self::default() };
            text.push(v);
        }
    }
    fn consonant(&mut self, text: &mut String, c: char) {
        let last = match self.last {
            Some(l) => pair(l, c),
            None => (self.first.is_some() && self.middle.is_some() && LAST.contains(&c)).then_some(c),
        };
        if last.is_some() {
            self.last = last;
            self.show(text);
        } else {
            *self = Composer { first: Some(c), ..Self::default() };
            text.push(c);
        }
    }
    fn shown(&self) -> Option<char> {
        let (Some(f), Some(m)) = (self.first, self.middle) else {
            return self.first.or(self.middle);
        };
        let place = |list: &[char], c: char| list.iter().position(|&x| x == c).unwrap_or(0) as u8;
        Some(join(place(&FIRST, f), (m as u32 - 'ㅏ' as u32) as u8, self.last.map_or(0, |l| place(&LAST, l))))
    }
    /// Puts the syllable as it is now in the place of the one shown so far.
    fn show(&self, text: &mut String) {
        text.pop();
        text.extend(self.shown());
    }
    /// A text that was changed by somebody else in the meantime has no open syllable.
    fn check(&mut self, text: &str) {
        if self.shown().is_some_and(|c| !text.ends_with(c)) {
            self.end();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    fn typed(keys: &[char]) -> String {
        let (mut text, mut c) = (String::new(), Composer::new());
        keys.iter().for_each(|&k| c.key(&mut text, k));
        text
    }
    fn syllables() -> impl Iterator<Item = char> {
        '가'..='힣'
    }

    #[test]
    fn apart_and_together() {
        assert_eq!(syllables().count(), 11_172);
        for c in syllables() {
            let (f, m, l) = split(c).unwrap();
            assert_eq!(join(f, m, l), c);
            assert_eq!(first(c), Some(FIRST[f as usize]));
        }
        assert_eq!(split('각'), Some((0, 0, 1)));
        assert_eq!((split('ㄱ'), split('a'), split('\u{abff}'), split('\u{d7a4}')), (None, None, None, None));
        assert_eq!((join(19, 0, 0), join(0, 21, 0), join(18, 20, 28)), ('\u{fffd}', '\u{fffd}', '\u{fffd}'));
        assert_eq!((first('ㅂ'), first('ㄳ'), first('ㅏ'), first('b')), (Some('ㅂ'), Some('ㄱ'), None, None));
    }
    #[test]
    fn typing() {
        for (keys, text) in [
            ("ㄱㅏㄱㅅ", "갃"),
            ("ㄱㅏㄱㅅㅏ", "각사"),
            ("ㄱㅗㅏ", "과"),
            ("ㄱㅗㅐㄴ", "괜"),
            ("ㅇㅡㅣ", "의"),
            ("ㅗㅏ", "ㅘ"),
            ("ㅏㅣ", "ㅏㅣ"),
            ("ㅗㅏㅣ", "ㅘㅣ"),
            ("ㅏㄱㅏ", "ㅏ가"),
            ("ㄱㅅ", "ㄱㅅ"),
            ("ㅇㄹ", "ㅇㄹ"),
            ("ㄱㅏㄸ", "가ㄸ"),
            ("ㄱㅏㅃㅏ", "가빠"),
            ("ㄱㅏㄲ", "갂"),
            ("ㄱㅏㄲㅏ", "가까"),
            ("ㅇㅣㅆㅇㅓ", "있어"),
            ("ㄱㅏㄱㄱ", "각ㄱ"),
            ("ㄱㅏㄱㅅㅅ", "갃ㅅ"),
            ("ㅂㅗㅁ 2ㅂㅏㅁ", "봄 2밤"),
            ("ㄱㅏㄳ", "갃"),
            ("ㄱㅘ", "과"),
        ] {
            assert_eq!(typed(&keys.chars().collect::<Vec<_>>()), text, "{keys}");
        }
    }
    #[test]
    fn typing_gives_the_text_again() {
        syllables().for_each(|c| assert_eq!(typed(&keys(&String::from(c))), String::from(c)));
        let mut r = Rng::new(3);
        for _ in 0..20_000 {
            let word: String = (0..r.below(7))
                .map(|_| match r.below(8) {
                    0 => ['a', ' ', '7', 'é', '夜'][r.below(5) as usize],
                    _ => char::from_u32(0xAC00 + r.below(11_172)).unwrap(),
                })
                .collect();
            let strokes = keys(&word);
            assert_eq!(typed(&strokes), word);
            // On the way there are only finished syllables, and one that is being made at the end
            for n in 0..strokes.len() {
                let part = typed(&strokes[..n]);
                let lone = part.chars().filter(|&c| is_consonant(c) || is_vowel(c)).count();
                assert!(lone == 0 || lone == 1 && !split(part.chars().next_back().unwrap()).is_some(), "{part}");
                assert!(!part.contains(|c: char| halves(c).is_some()));
            }
        }
    }
    #[test]
    fn taking_back() {
        let (mut t, mut c) = (String::new(), Composer::new());
        let check = |t: &mut String, c: &mut Composer, want: &[&str]| {
            for w in want {
                assert!(c.back(t));
                assert_eq!(t, w);
            }
        };
        "ㄱㅗㅏ".chars().for_each(|k| c.key(&mut t, k));
        check(&mut t, &mut c, &["고", "ㄱ", ""]);
        assert!(!c.back(&mut t) && !c.open());
        "ㅂㅗㅁㄱㅏㄱㅅ".chars().for_each(|k| c.key(&mut t, k));
        check(&mut t, &mut c, &["봄각", "봄가", "봄ㄱ", "봄", ""]);
        "ㄱㅏㄱㅅㅏ".chars().for_each(|k| c.key(&mut t, k));
        check(&mut t, &mut c, &["각ㅅ", "각", ""]);
        "ㄱㅏㄱ".chars().for_each(|k| c.key(&mut t, k));
        assert!(c.open());
        c.end();
        assert!(!c.open());
        c.key(&mut t, 'ㅏ');
        assert_eq!(t, "각ㅏ");
        check(&mut t, &mut c, &["각", ""]);
        // Typing goes on after taking back
        "ㄱㅗㅏ".chars().for_each(|k| c.key(&mut t, k));
        c.back(&mut t);
        c.key(&mut t, 'ㅣ');
        assert_eq!(t, "괴");
        // Somebody emptied the field
        t.clear();
        c.key(&mut t, 'ㄴ');
        assert_eq!(t, "ㄴ");
    }
    #[test]
    fn any_keys_in_any_order() {
        let mut r = Rng::new(4);
        let (mut t, mut c) = (String::new(), Composer::new());
        for _ in 0..300_000 {
            match r.below(12) {
                0 => c.end(),
                1 => c.other(&mut t, 'x'),
                2 | 3 => {
                    let n = t.chars().count();
                    let open = c.open();
                    assert_eq!(c.back(&mut t), n > 0);
                    assert!(t.chars().count() + 1 == n || t.chars().count() == n && (open || n == 0));
                }
                4 => t.truncate(t.char_indices().map(|(i, _)| i).nth(r.below(9) as usize).unwrap_or(t.len())),
                _ => c.key(&mut t, char::from_u32(0x3130 + r.below(0x40)).unwrap()),
            }
            assert!(!c.open() || t.ends_with(c.shown().unwrap()) || t.chars().count() < 9);
        }
        for c in (0..0x11_0000).filter_map(char::from_u32) {
            let strokes = keys(&String::from(c));
            assert!((1..=5).contains(&strokes.len()));
            assert!(first(c).is_none_or(|f| strokes[0] == f), "{c}");
        }
    }
}
