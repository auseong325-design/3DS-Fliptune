// SPDX-License-Identifier: MIT
//! The order in which letters stand on the screen, for one line. Hebrew and Arabic run from right to left, with Latin words and
//! numbers in them from left to right; Arabic letters join their neighbours; some vowels of India, Myanmar and Cambodia are
//! written before the letters they follow in the text; letters and marks written apart (names from a Mac) become one letter;
//! `…` stands on the line, but half as high beside Korean, Chinese and Japanese.
//! The Unicode Bidirectional Algorithm (UAX 9) for one line, without the characters that embed one direction in another.
use crate::fold::{compose, is_mark};
use alloc::{borrow::Cow, string::String, vec::Vec};
use core::ops::Range;

/// Letters that join: the code, the code of the form that stands alone, and how many forms follow from there (alone, at the end,
/// at the beginning, in the middle)
#[rustfmt::skip]
const JOINED: [(u16, u16, u8); 77] = [
    (0x621, 0xFE80, 1), (0x622, 0xFE81, 2), (0x623, 0xFE83, 2), (0x624, 0xFE85, 2), (0x625, 0xFE87, 2),
    (0x626, 0xFE89, 4), (0x627, 0xFE8D, 2), (0x628, 0xFE8F, 4), (0x629, 0xFE93, 2), (0x62A, 0xFE95, 4),
    (0x62B, 0xFE99, 4), (0x62C, 0xFE9D, 4), (0x62D, 0xFEA1, 4), (0x62E, 0xFEA5, 4), (0x62F, 0xFEA9, 2),
    (0x630, 0xFEAB, 2), (0x631, 0xFEAD, 2), (0x632, 0xFEAF, 2), (0x633, 0xFEB1, 4), (0x634, 0xFEB5, 4),
    (0x635, 0xFEB9, 4), (0x636, 0xFEBD, 4), (0x637, 0xFEC1, 4), (0x638, 0xFEC5, 4), (0x639, 0xFEC9, 4),
    (0x63A, 0xFECD, 4), (0x641, 0xFED1, 4), (0x642, 0xFED5, 4), (0x643, 0xFED9, 4), (0x644, 0xFEDD, 4),
    (0x645, 0xFEE1, 4), (0x646, 0xFEE5, 4), (0x647, 0xFEE9, 4), (0x648, 0xFEED, 2), (0x649, 0xFEEF, 2),
    (0x64A, 0xFEF1, 4), (0x671, 0xFB50, 2), (0x677, 0xFBDD, 1), (0x679, 0xFB66, 4), (0x67A, 0xFB5E, 4),
    (0x67B, 0xFB52, 4), (0x67E, 0xFB56, 4), (0x67F, 0xFB62, 4), (0x680, 0xFB5A, 4), (0x683, 0xFB76, 4),
    (0x684, 0xFB72, 4), (0x686, 0xFB7A, 4), (0x687, 0xFB7E, 4), (0x688, 0xFB88, 2), (0x68C, 0xFB84, 2),
    (0x68D, 0xFB82, 2), (0x68E, 0xFB86, 2), (0x691, 0xFB8C, 2), (0x698, 0xFB8A, 2), (0x6A4, 0xFB6A, 4),
    (0x6A6, 0xFB6E, 4), (0x6A9, 0xFB8E, 4), (0x6AD, 0xFBD3, 4), (0x6AF, 0xFB92, 4), (0x6B1, 0xFB9A, 4),
    (0x6B3, 0xFB96, 4), (0x6BA, 0xFB9E, 2), (0x6BB, 0xFBA0, 4), (0x6BE, 0xFBAA, 4), (0x6C0, 0xFBA4, 2),
    (0x6C1, 0xFBA6, 4), (0x6C5, 0xFBE0, 2), (0x6C6, 0xFBD9, 2), (0x6C7, 0xFBD7, 2), (0x6C8, 0xFBDB, 2),
    (0x6C9, 0xFBE2, 2), (0x6CB, 0xFBDE, 2), (0x6CC, 0xFBFC, 4), (0x6D0, 0xFBE4, 4), (0x6D2, 0xFBAE, 2),
    (0x6D3, 0xFBB0, 2), (0x6D5, 0xFEE9, 2),
];
/// Signs that are turned round where the line runs from the right. The first ones are brackets, which go together.
const PAIRS: [(char, char); 16] = [
    ('(', ')'),
    ('[', ']'),
    ('{', '}'),
    ('（', '）'),
    ('［', '］'),
    ('「', '」'),
    ('『', '』'),
    ('【', '】'),
    ('〈', '〉'),
    ('《', '》'),
    ('〔', '〕'),
    ('<', '>'),
    ('«', '»'),
    ('‹', '›'),
    ('≤', '≥'),
    ('＜', '＞'),
];
const BRACKETS: usize = 11;

/// Is there anything in the line that is not seen as it stands in the text? Quick, because every line that is drawn is asked:
/// only a line with a byte from CC to E3 is looked at byte by byte, and four bytes are asked at once.
pub fn needed(s: &str) -> bool {
    // One ASCII character or one CJK syllable is common on a justified line.
    if s.len() <= 1 || matches!(s.as_bytes(), [0xe4..=0xef, _, _]) {
        return false;
    }
    let (words, rest) = s.as_bytes().as_chunks::<4>();
    let within = |w: u32| {
        let low = w & 0x7F7F_7F7F;
        w & (low + 0x3434_3434) & !(low + 0x1C1C_1C1C) & 0x8080_8080 != 0
    };
    (words.iter().any(|&w| within(u32::from_le_bytes(w))) || rest.iter().any(|&b| within(b as u32))) && turned(s)
}
/// Marks behind their letters (U+0300 to U+036F), U+0580 to U+08FF from the right, U+0900 to U+0E7F India and
/// Thailand (not Laos: it is written as it stands), U+1000 to U+10BF Myanmar, U+1100 to U+11FF parts of Korean syllables, U+1780 to U+17FF
/// Cambodia, the two marks for kana, U+200E and U+200F, which give a line its direction, and `…` where it stands half as high
fn turned(s: &str) -> bool {
    let b = s.as_bytes();
    let next = |i: usize| b.get(i).copied().unwrap_or(0);
    (0..b.len()).any(|i| match b[i] {
        ..0xCC | 0xE4.. => false,
        0xCC | 0xD6..=0xDF => true,
        0xCD => next(i + 1) < 0xB0,
        0xE0 => next(i + 1) < 0xBA,
        // the two signs for a direction, and `…`
        0xE2 if next(i + 1) == 0x80 => match next(i + 2) {
            0x8E | 0x8F => true,
            0xA6 => dots(&s[..i], &s[i..]) != '…',
            _ => false,
        },
        0xE2 => false,
        0xE1 => matches!(next(i + 1), 0x80..=0x82 | 0x84..=0x87 | 0x9E..=0x9F),
        0xE3 => next(i + 1) == 0x82 && matches!(next(i + 2), 0x99 | 0x9A),
        _ => false,
    })
}
/// `…` between two parts of a line, as the letters before it have it, or else those behind it: on the line, or `⋯`, half as high,
/// beside Korean, Chinese and Japanese. Both are equally wide.
pub fn dots(before: &str, behind: &str) -> char {
    let letter = |c: &char| c.is_alphabetic();
    match before.chars().rev().find(letter).or_else(|| behind.chars().find(letter)) {
        Some(
            '\u{1100}'..='\u{11FF}'
            | '\u{2E80}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7FF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF66}'..='\u{FFDC}'
            | '\u{20000}'..='\u{3FFFF}',
        ) => '⋯',
        _ => '…',
    }
}
/// The line as it stands on the screen, letters from left to right: nearly always the line itself
pub fn seen(s: &str) -> Cow<'_, str> {
    if needed(s) {
        Cow::Owned(arrange(s))
    } else {
        Cow::Borrowed(s)
    }
}
/// The line begins on the right.
pub fn from_right(s: &str) -> bool {
    s.chars().map(way).find(|w| w.is_strong()).is_some_and(|w| w != Way::Left)
}
/// One line of a longer text that was broken into lines: it runs the way its paragraph does, also when it begins with something
/// else, such as `(2024` in a Hebrew title. A sign in front of it says so, which is not seen.
pub fn line(text: &str, r: Range<usize>) -> Cow<'_, str> {
    let Some(s) = text.get(r.clone()) else { return "".into() };
    if r.start == 0 {
        return s.into();
    }
    let paragraph = &text[text[..r.start].rfind('\n').map_or(0, |i| i + 1)..];
    match (from_right(paragraph), from_right(s)) {
        (true, false) => ["\u{200F}", s].concat().into(),
        (false, true) => ["\u{200E}", s].concat().into(),
        _ => s.into(),
    }
}
/// The letters from left to right as they stand on the screen. What comes out must not be put in again.
pub fn arrange(s: &str) -> String {
    laid(s).into_iter().map(|l| l.0).collect()
}
/// The same, and which of the letters belong to `part` of the text
pub fn marked(s: &str, part: Range<usize>) -> Vec<(char, bool)> {
    if !needed(s) {
        return s.char_indices().map(|(i, c)| (c, part.contains(&i))).collect();
    }
    let at = |i: usize| s.get(..i).map_or(0, |s| compose(s).len() as u32);
    let part = at(part.start)..at(part.end);
    laid(s).into_iter().map(|(c, i)| (c, part.contains(&i))).collect()
}
/// How far from the left end of the line the cursor stands that is before the letter at `at`: at the side of the letter before
/// it where the next one goes, which is on its left for Hebrew and Arabic: then the second is true.
pub fn place(s: &str, at: usize, letter: &dyn Fn(char) -> i32) -> (i32, bool) {
    if !needed(s) {
        return (s.get(..at).unwrap_or(s).chars().map(letter).sum(), false);
    }
    let at = s.get(..at).map_or(u32::MAX, |s| compose(s).len() as u32);
    let (line, level) = leveled(s);
    let left = |i: usize| level.get(i).is_some_and(|l| l % 2 == 1);
    // at the beginning of the text: on the other side of the first letter
    let begins = !line.iter().any(|l| l.1 < at);
    let near = line.iter().map(|l| l.1).filter(|&i| begins || i < at);
    let Some(near) = (if begins { near.min() } else { near.max() }) else { return (0, false) };
    let (mut x, mut from, mut to) = (0, i32::MAX, 0);
    let mut turned = false;
    for (i, l) in line.iter().enumerate() {
        let next = x + letter(l.0);
        if l.1 == near {
            (from, to, turned) = (from.min(x), to.max(next), left(i));
        }
        x = next;
    }
    (if turned != begins { from } else { to }, turned)
}
/// A letter, and where it stands in the text after `compose`
type Letter = (char, u32);
fn laid(s: &str) -> Vec<Letter> {
    leveled(s).0
}
/// The same with the levels of UAX 9: the odd ones are written from the right. None when no letter is.
fn leveled(s: &str) -> (Vec<Letter>, Vec<u8>) {
    let mut line: Vec<Letter> = Vec::with_capacity(s.len() / 2);
    let whole = if s.chars().any(is_mark) { Cow::Owned(compose(s)) } else { Cow::Borrowed(s) };
    whole.char_indices().for_each(|(i, c)| {
        let c = if c == '…' { dots(&whole[..i], &whole[i..]) } else { c };
        let i = i as u32;
        if let Some((last, both)) = line.last_mut().and_then(|l| Some((hamza(l.0, c)?, &mut l.0))) {
            *both = last;
            return;
        } else if point(c) {
            return;
        }
        let (c, behind) = halves(c);
        let at = if early(c) { cluster(&line) } else { line.len() };
        line.insert(at, (c, i));
        line.extend(behind.map(|c| (c, i)));
    });
    thai(&mut line);
    if !line.iter().any(|l| matches!(way(l.0), Way::Right | Way::Arab | Way::ArabNumber)) {
        line.retain(|l| !is_direction(l.0));
        return (line, Vec::new());
    }
    join(&mut line);
    let mut level = levels(&line);
    for deep in [2, 1] {
        let mut i = 0;
        while i < line.len() {
            let n = level[i..].iter().take_while(|&&l| l >= deep).count();
            line[i..i + n].reverse();
            level[i..i + n].reverse();
            i += n.max(1);
        }
    }
    for ((c, _), _) in line.iter_mut().zip(&level).filter(|(_, l)| **l == 1) {
        if let Some(&(a, b)) = PAIRS.iter().find(|p| p.0 == *c || p.1 == *c) {
            *c = if a == *c { b } else { a };
        }
    }
    let mut both = line.iter().map(|l| !is_direction(l.0));
    level.retain(|_| both.next().unwrap_or(false));
    line.retain(|l| !is_direction(l.0));
    (line, level)
}
fn is_direction(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}')
}

/// What a character does to the order of a line. In brackets: its names in UAX 9
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// (L)
    Left,
    /// (R)
    Right,
    /// An Arabic letter: numbers behind it are Arabic ones (AL)
    Arab,
    /// (EN)
    Number,
    /// (AN)
    ArabNumber,
    /// Plus and minus: one of them between two numbers belongs to them (ES)
    Between,
    /// A point, a colon: the same, also between Arabic ones (CS)
    Divider,
    /// `%`, `#`, `$`: they go with the number beside them (ET)
    Beside,
    /// It goes with what is before it (NSM, BN)
    Same,
    /// Blanks, points, brackets: they go with what is around them (WS, ON)
    Any,
}
impl Way {
    fn is_strong(self) -> bool {
        matches!(self, Way::Left | Way::Right | Way::Arab)
    }
}
#[rustfmt::skip]
fn way(c: char) -> Way {
    match c {
        'a'..='z' | 'A'..='Z' | '\u{AC00}'..='\u{D7A3}' | '\u{4E00}'..='\u{9FFF}' => Way::Left,
        '0'..='9' | '\u{6F0}'..='\u{6F9}' | '²' | '³' | '¹' | '\u{2070}'..='\u{2079}' | '\u{2080}'..='\u{2089}'
            | '\u{FF10}'..='\u{FF19}' => Way::Number,
        '\u{660}'..='\u{669}' | '\u{66B}' | '\u{66C}' | '\u{600}'..='\u{605}' | '\u{6DD}' => Way::ArabNumber,
        '+' | '-' | '\u{207A}' | '\u{207B}' | '\u{208A}' | '\u{208B}' | '\u{2212}' | '\u{FF0B}' | '\u{FF0D}' => Way::Between,
        ',' | '.' | '/' | ':' | '\u{A0}' | '\u{60C}' | '\u{202F}' | '\u{2044}' | '\u{FF0C}' | '\u{FF0E}' | '\u{FF0F}'
            | '\u{FF1A}' => Way::Divider,
        '#' | '$' | '%' | '¢'..='¥' | '°' | '±' | '\u{609}' | '\u{60A}' | '\u{66A}' | '\u{2030}'..='\u{2034}'
            | '\u{20A0}'..='\u{20CF}' | '\u{2213}' | '\u{FF03}'..='\u{FF05}' => Way::Beside,
        '\u{200E}' => Way::Left,
        '\u{200F}' => Way::Right,
        '\u{61C}' => Way::Arab,
        '\u{200B}'..='\u{200D}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' => Way::Same,
        '\u{606}'..='\u{608}' | '\u{60E}' | '\u{60F}' | '\u{6DE}' | '\u{6E9}' | '\u{FD3E}' | '\u{FD3F}' => Way::Any,
        '\u{590}'..='\u{5FF}' | '\u{7C0}'..='\u{85F}' | '\u{FB1D}'..='\u{FB4F}' => Way::Right,
        '\u{600}'..='\u{7BF}' | '\u{860}'..='\u{8FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFE}' => Way::Arab,
        _ if is_mark(c) => Way::Same,
        _ if c.is_alphabetic() => Way::Left,
        _ => Way::Any,
    }
}
/// A small hamza or a stroke behind its letter: both as one
fn hamza(letter: char, sign: char) -> Option<char> {
    Some(match (letter, sign) {
        ('\u{627}', '\u{653}') => '\u{622}',
        ('\u{627}', '\u{654}') => '\u{623}',
        ('\u{627}', '\u{655}') => '\u{625}',
        ('\u{648}', '\u{654}') => '\u{624}',
        ('\u{64A}', '\u{654}') => '\u{626}',
        ('\u{6C1}', '\u{654}') => '\u{6C2}',
        ('\u{6D2}', '\u{654}') => '\u{6D3}',
        // as Persian writes it, with either letter
        ('\u{647}' | '\u{6D5}', '\u{654}') => '\u{6C0}',
        ('\u{6CC}', '\u{654}') => '\u{626}',
        _ => return None,
    })
}
/// The small points for vowels, which names are nearly always written without: they have no room beside the letters.
fn point(c: char) -> bool {
    matches!(c, '\u{591}'..='\u{5BD}' | '\u{5BF}' | '\u{5C1}' | '\u{5C2}' | '\u{5C4}' | '\u{5C5}' | '\u{5C7}'
        | '\u{610}'..='\u{61A}' | '\u{64B}'..='\u{65F}' | '\u{670}' | '\u{6D6}'..='\u{6DC}' | '\u{6DF}'..='\u{6E4}'
        | '\u{6E7}' | '\u{6E8}' | '\u{6EA}'..='\u{6ED}')
}
/// Vowels that stand before the letters they are spoken after
fn early(c: char) -> bool {
    matches!(c, '\u{93F}' | '\u{9BF}' | '\u{9C7}' | '\u{9C8}' | '\u{A3F}' | '\u{ABF}' | '\u{B47}' | '\u{BC6}'..='\u{BC8}'
        | '\u{D46}'..='\u{D48}' | '\u{DD9}' | '\u{DDB}' | '\u{1031}' | '\u{103C}' | '\u{17C1}'..='\u{17C3}')
}
/// Those that stand on both sides, as the two that they are made of
fn halves(c: char) -> (char, Option<char>) {
    let (a, b) = match c {
        '\u{9CB}' => ('\u{9C7}', '\u{9BE}'),
        '\u{9CC}' => ('\u{9C7}', '\u{9D7}'),
        '\u{BCA}' => ('\u{BC6}', '\u{BBE}'),
        '\u{BCB}' => ('\u{BC7}', '\u{BBE}'),
        '\u{BCC}' => ('\u{BC6}', '\u{BD7}'),
        '\u{D4A}' => ('\u{D46}', '\u{D3E}'),
        '\u{D4B}' => ('\u{D47}', '\u{D3E}'),
        '\u{D4C}' => ('\u{D46}', '\u{D57}'),
        '\u{DDC}' => ('\u{DD9}', '\u{DCF}'),
        '\u{DDE}' => ('\u{DD9}', '\u{DDF}'),
        '\u{17C4}' => ('\u{17C1}', '\u{17B6}'),
        _ => return (c, None),
    };
    (a, Some(b))
}
/// The marks of Thai have three places: over a letter, further left over one with a long neck, and those for the tone stand higher
/// where there is a vowel too. A vowel under a letter that goes below the line itself stands lower, or the letter loses its foot.
/// The others than the usual ones have the codes of the fonts of Windows, and U+F71B is `ำ` behind a long neck.
/// A mark at the beginning of a line, as on a key, stands on a ring of dots.
fn thai(line: &mut Vec<Letter>) {
    if line.first().is_some_and(|l| matches!(l.0, '\u{E31}' | '\u{E33}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}')) {
        line.insert(0, ('◌', line[0].1));
    }
    let (mut neck, mut vowel, mut deep) = (false, false, false);
    for i in 0..line.len() {
        let next = line.get(i + 1).map_or(' ', |l| l.0);
        let c = line[i].0;
        let at = c as u32;
        let form = match c {
            '\u{E48}'..='\u{E4C}' => match (vowel || next == '\u{E33}', neck) {
                (true, false) => at,
                (true, true) => at - 0xE48 + 0xF713,
                (false, false) => at - 0xE48 + 0xF70A,
                (false, true) => at - 0xE48 + 0xF705,
            },
            '\u{E34}'..='\u{E37}' if neck => at - 0xE34 + 0xF701,
            '\u{E31}' if neck => 0xF710,
            '\u{E47}' if neck => 0xF712,
            '\u{E4D}' if neck => 0xF711,
            '\u{E33}' if neck => 0xF71B,
            '\u{E38}'..='\u{E3A}' if deep => at - 0xE38 + 0xF718,
            'ฐ' if under(next) => 0xF700,
            'ญ' if under(next) => 0xF70F,
            _ => at,
        };
        match c {
            '\u{E31}' | '\u{E34}'..='\u{E37}' | '\u{E47}' | '\u{E4D}' => vowel = true,
            // a tone, or a vowel under the letter
            '\u{E48}'..='\u{E4C}' | '\u{E38}'..='\u{E3A}' => {}
            _ => (neck, vowel, deep) = (matches!(c, 'ป' | 'ฝ' | 'ฟ' | 'ฬ'), false, matches!(c, 'ฎ' | 'ฏ')),
        }
        line[i].0 = char::from_u32(form).unwrap_or(c);
    }
}
fn under(c: char) -> bool {
    matches!(c, '\u{E38}'..='\u{E3A}')
}
/// Where the last group of letters without a vowel between them begins
fn cluster(line: &[Letter]) -> usize {
    let is = |i: usize, all: &[char]| line.get(i).is_some_and(|l| all.contains(&l.0));
    let mut i = line.len();
    loop {
        // a dot under the letter, or one of the small letters of Myanmar round it (that for r already stands before it)
        let small = |c: char| ('\u{103B}'..='\u{103E}').contains(&c);
        while i > 0 && (is(i - 1, &['\u{93C}', '\u{9BC}', '\u{A3C}', '\u{ABC}', '\u{B3C}']) || small(line[i - 1].0)) {
            i -= 1;
        }
        i = i.saturating_sub(1);
        if i > 0 && is(i - 1, &['\u{103C}']) {
            i -= 1;
        }
        if i < 2 || !is(i - 1, &['\u{94D}', '\u{9CD}', '\u{A4D}', '\u{ACD}', '\u{B4D}', '\u{1039}', '\u{17D2}']) {
            return i;
        }
        i -= 1;
    }
}
/// Every Arabic letter in the form that fits its neighbours, lam and alef as the one sign they become
fn join(line: &mut Vec<Letter>) {
    const DRAWN_OUT: char = '\u{640}';
    let forms = |c: char| match c {
        DRAWN_OUT => Some((0x640, 0)),
        _ => {
            let i = JOINED.binary_search_by_key(&(c as u32), |j| j.0 as u32).ok()?;
            Some((JOINED[i].1 as u32, JOINED[i].2))
        }
    };
    // joins the one before it, joins the one after it
    let sides = |c: char| forms(c).map_or((false, false), |f| (f.1 != 1, f.1 == 4 || f.1 == 0));
    let mut before = false;
    let mut to = 0;
    let mut i = 0;
    while i < line.len() {
        let (mut c, at) = line[i];
        let next = line.get(i + 1).map_or(' ', |l| l.0);
        let tied = before && sides(c).0;
        i += 1;
        let alef = [0x622, 0x623, 0x625, 0x627].iter().position(|&a| a == next as u32);
        if let Some(a) = alef.filter(|_| c == '\u{644}') {
            c = char::from_u32(0xFEF5 + 2 * a as u32 + tied as u32).unwrap_or(c);
            before = false;
            i += 1;
        } else {
            let on = sides(c).1 && sides(next).0;
            if let Some((alone, 1..)) = forms(c) {
                c = char::from_u32(alone + tied as u32 + 2 * on as u32).unwrap_or(c);
            }
            before = on;
        }
        line[to] = (c, at);
        to += 1;
    }
    line.truncate(to);
}
/// 1: from right to left, 0 and 2: from left to right, 2 inside of a line or a run that goes the other way. The rules of UAX 9
/// in their order: W1 to W7, N0 to N2, I1 and I2
fn levels(line: &[Letter]) -> Vec<u8> {
    use Way::*;
    let mut ways: Vec<Way> = line.iter().map(|l| way(l.0)).collect();
    let base = if ways.iter().find(|w| w.is_strong()).is_some_and(|&w| w != Left) { Right } else { Left };
    let (mut before, mut last) = (base, base);
    for w in &mut ways {
        match *w {
            Same => *w = before,
            Number if last == Arab => *w = ArabNumber,
            _ => {}
        }
        if w.is_strong() {
            last = *w;
        }
        before = *w;
    }
    for i in 1..line.len().saturating_sub(1) {
        let (a, sign) = (ways[i - 1], ways[i]);
        let fits = a == Number && sign == Between || matches!(a, Number | ArabNumber) && sign == Divider;
        if fits && ways[i + 1] == a {
            ways[i] = a;
        }
    }
    let mut i = 0;
    while i < ways.len() {
        let n = ways[i..].iter().take_while(|&&w| w == Beside).count();
        let number = n > 0 && (i > 0 && ways[i - 1] == Number || ways.get(i + n) == Some(&Number));
        ways[i..i + n].fill(if number { Number } else { Any });
        i += n + 1;
    }
    last = base;
    for w in &mut ways {
        match *w {
            Left | Right => last = *w,
            Arab => (last, *w) = (Right, Right),
            Number if last == Left => *w = Left,
            Between | Divider => *w = Any,
            _ => {}
        }
    }
    let side = |w: Way| if matches!(w, Number | ArabNumber) { Right } else { w };
    // brackets go the way of the line if anything in them does, otherwise with what is inside if that is so before them too
    let (mut open, mut pairs): (Vec<usize>, Vec<(usize, usize)>) = Default::default();
    for (i, (c, _)) in line.iter().enumerate() {
        if PAIRS[..BRACKETS].iter().any(|p| p.0 == *c) {
            open.push(i);
        } else if let Some(p) = PAIRS[..BRACKETS].iter().find(|p| p.1 == *c) {
            let Some(at) = open.iter().rposition(|&o| line[o].0 == p.0) else { continue };
            pairs.push((open[at], i));
            open.truncate(at);
        }
    }
    pairs.sort_unstable();
    for (from, to) in pairs {
        let inside = |w: Way| ways[from + 1..to].iter().any(|&v| v != Any && side(v) == w);
        let other = if base == Left { Right } else { Left };
        let before = ways[..from].iter().rev().find(|&&v| v != Any).map_or(base, |&v| side(v));
        let way = if !inside(base) && inside(other) && before == other { other } else { base };
        if inside(base) || inside(other) {
            (ways[from], ways[to]) = (way, way);
        }
    }
    let mut i = 0;
    while i < ways.len() {
        let n = ways[i..].iter().take_while(|&&w| w == Any).count();
        if n > 0 {
            let before = if i > 0 { side(ways[i - 1]) } else { base };
            let after = ways.get(i + n).map_or(base, |&w| side(w));
            ways[i..i + n].fill(if before == after { before } else { base });
        }
        i += n + 1;
    }
    let level = |w: &Way| match (w, base) {
        (Right, _) => 1,
        (Left, Left) => 0,
        _ => 2,
    };
    ways.iter().map(level).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four bytes at once miss no letter, wherever it stands in the line.
    #[test]
    fn asked_quickly() {
        let turned = |s: &str| {
            s.chars().any(|c| {
                matches!(c, '\u{300}'..='\u{36F}' | '\u{580}'..='\u{E7F}' | '\u{1000}'..='\u{10BF}' | '\u{1100}'..='\u{11FF}'
                    | '\u{1780}'..='\u{17FF}' | '\u{200E}' | '\u{200F}' | '\u{3099}' | '\u{309A}')
            }) || s == "한…z"
        };
        for c in ('\0'..='\u{FFFF}').chain(['😀', '𝓐', '𠮷']) {
            for before in ["", "a", "한", "éb"] {
                let s = [before, c.encode_utf8(&mut [0; 4]), "z"].concat();
                assert_eq!(needed(&s), turned(&s), "U+{:04X} behind {before:?}", c as u32);
            }
        }
    }

    /// The second line of a title goes the way of the title, whatever it begins with.
    #[test]
    fn lines_of_one_paragraph() {
        for (one, two, seen) in [
            ("שיר חדש ", "(2024)", "(2024)"),
            ("שיר חדש ", "(2024", "2024)"),
            ("שיר חדש ", "Live, 2007!", "!Live, 2007"),
            ("שיר חדש ", "אחד", "דחא"),
            ("Live in ", "תל אביב, 2007!", "2007 ,ביבא לת!"),
            ("Live in ", "Seoul (2024", "Seoul (2024"),
            ("Live\n", "שיר (2024", "2024) ריש"),
            ("שיר\n", "Live (2024", "Live (2024"),
        ] {
            let all = [one, two].concat();
            assert_eq!(super::seen(&line(&all, one.len()..all.len())), seen, "{all}");
            assert_eq!(line(&all, 0..one.len()), one);
        }
    }
    /// Hebrew letters stand for themselves: what is written here is what is seen from left to right.
    #[test]
    fn hebrew() {
        for (text, seen) in [
            ("שלום", "םולש"),
            ("שיר אחד", "דחא ריש"),
            ("שיר (Live)", "(Live) ריש"),
            ("(Live) שיר", "(Live) ריש"),
            ("Song (שיר חדש)", "Song (שדח ריש)"),
            ("שיר 12 חדש", "שדח 12 ריש"),
            ("שיר 3:45", "3:45 ריש"),
            ("שיר (Remix 2007) – חדש!", "!שדח – (Remix 2007) ריש"),
            ("(חדש) שיר", "ריש (שדח)"),
            ("ABC שיר DEF", "ABC ריש DEF"),
            ("ABC שיר, חדש DEF", "ABC שדח ,ריש DEF"),
            ("1. שיר", "ריש .1"),
            // these as the ICU library orders them: years, percents, prices
            ("להיטים 1999-2004", "1999-2004 םיטיהל"),
            ("אהבה 100%", "100% הבהא"),
            ("אהבה #1", "#1 הבהא"),
            ("להיט ב־5$ (-3°)", "(3°-) 5$־ב טיהל"),
            ("שיר 12:30, 2.5", "2.5 ,12:30 ריש"),
            ("Best of 1999-2004 (להיטים)", "Best of 1999-2004 (םיטיהל)"),
            ("שיר «חדש» 5+5", "5+5 «שדח» ריש"),
            ("A (שיר 1) B", "A (1 ריש) B"),
            ("[שיר (Live)] 7", "7 [(Live) ריש]"),
            ("שָׁלוֹם", "םולש"),
            ("", ""),
        ] {
            assert_eq!(arrange(text), seen, "{text}");
        }
        assert!(from_right("1. שיר ABC") && !from_right("A שיר") && !from_right("12"));
    }
    #[test]
    fn arabic() {
        // from the right: each letter in its form, lam and alef in one
        let codes = |s: &str| arrange(s).chars().rev().map(|c| c as u32).collect::<Vec<_>>();
        assert_eq!(codes("مرحبا"), [0xFEE3, 0xFEAE, 0xFEA3, 0xFE92, 0xFE8E]);
        assert_eq!(codes("سلام"), [0xFEB3, 0xFEFC, 0xFEE1]);
        assert_eq!(codes("لا"), [0xFEFB]);
        assert_eq!(codes("پگ"), [0xFB58, 0xFB93]);
        assert_eq!(codes("شەو"), [0xFEB7, 0xFEEA, 0xFEED]);
        // a joiner that keeps them apart, a letter drawn out, points of vowels
        assert_eq!(codes("بـب"), [0xFE91, 0x640, 0xFE90]);
        assert_eq!(codes("ب\u{200C}ب"), [0xFE8F, 0x200C, 0xFE8F]);
        assert_eq!(codes("بَبْ"), [0xFE91, 0xFE90]);
        // a small hamza written apart, years behind Arabic letters
        assert_eq!(codes("ا\u{654}ب ا\u{653}"), [0xFE83, 0xFE8F, 0x20, 0xFE81]);
        assert_eq!(codes("لایه\u{654} د"), [0xFEFB, 0xFBFE, 0xFBA5, 0x20, 0xFEA9]);
        assert_eq!(arrange("أ 1999-2004"), "2004-1999 \u{FE83}");
        assert!(JOINED.windows(2).all(|j| j[0].0 < j[1].0));
    }
    #[test]
    fn india() {
        assert_eq!(arrange("दिल"), "\u{93F}दल");
        assert_eq!(arrange("मस्ती स्थिति"), "मस्ती \u{93F}स्थ\u{93F}त");
        assert_eq!(arrange("\u{93F}"), "\u{93F}");
        assert_eq!(arrange("\u{995}\u{9CB}"), "\u{9C7}\u{995}\u{9BE}");
    }
    #[test]
    fn myanmar_and_cambodia() {
        assert_eq!(arrange("နေကောင်း"), "\u{1031}န\u{1031}ကာင်း");
        assert_eq!(arrange("ကြွေ"), "\u{1031}\u{103C}က\u{103D}");
        assert_eq!(arrange("မြန်မာ"), "\u{103C}မန်မာ");
        assert_eq!(arrange("ស្នេហ៍"), "\u{17C1}ស្នហ៍");
        assert_eq!(arrange("កោ"), "\u{17C1}ក\u{17B6}");
    }
    /// Names from a Mac: every letter in its parts
    #[test]
    fn written_apart() {
        for (apart, whole) in [
            ("\u{1107}\u{1169}\u{11B7}\u{1102}\u{1161}\u{11AF} 01", "봄날 01"),
            ("Tie\u{302}\u{301}ng Vie\u{323}\u{302}t", "Tiếng Việt"),
            ("か\u{3099}ハ\u{309A}", "がパ"),
            ("Й и\u{306}", "Й й"),
        ] {
            assert!(needed(apart) && !needed(whole));
            assert_eq!(seen(apart), whole);
        }
    }
    /// `เ`, `ท` and the rest stand as they are written; the marks lie lower or further left where the letters ask for it.
    #[test]
    fn thailand() {
        for (s, on_screen) in [
            ("เพลงไทย", "เพลงไทย"),
            ("ที่", "ที่"),
            ("ค่า", "ค\u{F70A}า"),
            ("ปิ่น", "ป\u{F701}\u{F713}น"),
            ("ฟ้า", "ฟ\u{F706}า"),
            ("ปุ่ม", "ปุ\u{F705}ม"),
            ("น้ำ", "น้ำ"),
            ("็", "◌็"),
            ("้", "◌\u{F70B}"),
            // `ำ` moves with the marks, letters with a foot make room
            ("ป้ำ ปำ", "ป\u{F714}\u{F71B} ป\u{F71B}"),
            ("กตัญญู", "กตัญ\u{F70F}ู"),
            ("ฐุ ฐา", "\u{F700}ุ ฐา"),
            ("กุฏุ", "กุฏ\u{F718}"),
        ] {
            assert_eq!(seen(s), on_screen, "{s}");
        }
    }
    /// As it is printed in each of the scripts, whatever stands between it and the letters
    #[test]
    fn places_of_the_cursor() {
        // six points a letter, none for a mark
        let one = |c: char| {
            if is_mark(c) || matches!(c, '\u{E31}' | '\u{E34}'..='\u{E3A}' | '\u{E47}'..='\u{E4E}') {
                0
            } else {
                6
            }
        };
        let all = |s: &str| -> Vec<(i32, bool)> {
            s.char_indices().map(|(i, _)| i).chain([s.len()]).map(|i| place(s, i, &one)).collect()
        };
        let (right, left) = (|x| (x, false), |x| (x, true));
        assert_eq!(all("abc"), [0, 6, 12, 18].map(right));
        // the first letter stands on the right, the cursor behind the last one on the left
        assert_eq!(all("שלום"), [24, 18, 12, 6, 0].map(left));
        // `ab` stands on the left of the Hebrew letters and goes on to the right
        assert_eq!(all("של ab"), [left(30), left(24), left(18), left(12), right(6), right(12)]);
        // two letters that become one
        assert_eq!(all("لا"), [left(6), left(0), left(0)]);
        // marks take no room, one that was written apart goes into its letter
        assert_eq!(all("ที่"), [0, 6, 6, 6].map(right));
        assert_eq!(all("e\u{301}a"), [0, 6, 6, 12].map(right));
        assert_eq!((place("", 0, &one), place("\u{200F}", 3, &one)), (right(0), right(0)));
        // with the one at the end the room is that of the whole line, whatever stands in it
        for s in ["שלום", "سلام", "ที่นี่", "हिन्दी", "abc"] {
            let wide = arrange(s).chars().map(one).sum::<i32>();
            assert_eq!(all(s).iter().map(|p| p.0).max(), Some(wide), "{s}");
        }
    }
    #[test]
    fn dots_in_a_line() {
        for (s, high) in [
            ("Reading … 1,267", false),
            ("Читаю…", false),
            ("Ελλ…", false),
            ("Live in 서울…", true),
            ("서울 Live…", false),
            ("봄날 2007 (…", true),
            ("夏の…", true),
            ("アー…", true),
            ("ㄅㄆ…", true),
            ("…여름", true),
            ("… 12", false),
            ("한\u{301}…", true),
        ] {
            assert_eq!(seen(s).contains('⋯'), high, "{s}");
            assert_eq!(seen(s).contains('…'), !high, "{s}");
        }
        assert_eq!(seen("שיר…"), "…ריש");
        assert_eq!(seen("서울… שיר"), "서울⋯ ריש");
    }
    #[test]
    fn asked() {
        for s in ["Song 1", "여름 끝", "夏の歌", "Привет Ελλάδα", "\u{1F525}é", ""] {
            assert!(!needed(s) && arrange(s) == s, "{s}");
        }
        for s in ["여름 שיר", "a ب", "दिल", "\u{1F525}ש"] {
            assert!(needed(s), "{s}");
        }
        // whatever comes: no letter is lost that has room of its own
        let mut r = ft_base::Rng::new(4);
        let all: Vec<char> = "ab 12.:([)]>«שדחרבلاسم\u{640}ि्क가\u{200C}".chars().collect();
        for _ in 0..20_000 {
            let s: String = (0..r.below(14)).map(|_| all[r.below(all.len() as u32) as usize]).collect();
            let lam = arrange(&s).chars().filter(|c| ('\u{FEF5}'..='\u{FEFC}').contains(c)).count();
            assert_eq!(arrange(&s).chars().count() + lam, s.chars().count(), "{s}");
        }
    }
}
