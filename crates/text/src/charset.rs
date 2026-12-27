// SPDX-License-Identifier: MIT
//! Names written before everybody agreed on Unicode.
use crate::{fold, hangul};
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Charset {
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
    /// Korean Windows, with all of EUC-KR inside
    Cp949,
    /// Japanese Windows
    Cp932,
    /// Chinese Windows, simplified
    Gbk,
    /// Western Windows
    Cp1252,
    /// Traditional Chinese (Big5)
    Big5,
    // Keep the order of PAGES in make.py.
    Cp1251,
    Cp1253,
    Cp1255,
    Cp1256,
    Cp874,
    Cp1254,
    Cp1257,
    Cp1250,
}

use core::sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed};
static LANGUAGE: AtomicU8 = AtomicU8::new(255);
static KOREAN: AtomicBool = AtomicBool::new(false);

/// Set once, before the workers start. The numbers are CFG_Language.
pub fn console_language(language: u8) {
    LANGUAGE.store(language, Relaxed);
    KOREAN.store(language == 7, Relaxed);
}
/// The screen language affects Hanja only. Keep the console hint for all other letters.
pub fn reads_korean(yes: bool) {
    KOREAN.store(yes, Relaxed);
}

const SINGLE: &[[u8; 3]] = include_bytes!("../tables/single.bin").as_chunks().0;
static BIG5: &[[u8; 2]] = include_bytes!("../tables/big5.bin").as_chunks().0;

fn single(from: Charset, b: u8) -> [u8; 3] {
    SINGLE[(from as usize - Charset::Cp1251 as usize) * 128 + (b - 128) as usize]
}

fn pair(table: &[[u8; 2]], row: u8, trail: u8) -> u16 {
    if trail < 64 {
        return 0;
    }
    let p = row as usize * 192 + (trail - 64) as usize;
    let Some(&block) = table.get(p >> 4) else { return 0 };
    let block = u16::from_le_bytes(block) as usize;
    let at = block & 0x7fff;
    let i = p & 15;
    if block == 0 {
        return 0;
    }
    if block == at {
        return u16::from_le_bytes(table[at + i]);
    }
    let delta = table[at + 1 + i / 2][i & 1];
    if delta == 255 {
        0
    } else {
        u16::from_le_bytes(table[at]) + delta as u16
    }
}

/// All tables: see `tables/make.py`.
static CP949: &[[u8; 2]] = include_bytes!("../tables/cp949.bin").as_chunks().0;
static CP932: &[[u8; 2]] = include_bytes!("../tables/cp932.bin").as_chunks().0;
static GBK: &[[u8; 2]] = include_bytes!("../tables/gbk.bin").as_chunks().0;
static COMMON: &[[u8; 3]] = include_bytes!("../tables/common.bin").as_chunks().0;
/// 0x80 to 0x9F of Cp1252
static WEST: [char; 32] = [
    '€', BAD, '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', BAD, 'Ž', BAD, BAD, '‘', '’', '“', '”', '•', '–',
    '—', '˜', '™', 'š', '›', 'œ', BAD, 'ž', 'Ÿ',
];
const BAD: char = char::REPLACEMENT_CHARACTER;

/// Everything becomes text; what makes no sense becomes U+FFFD. Stops at the first zero character. A letter that was cut in
/// two before that or at the end is left out. A byte order mark is not part of the text; in UTF-16 it counts more than `from`.
pub fn decode(bytes: &[u8], from: Charset) -> String {
    match from {
        Charset::Utf16Le | Charset::Utf16Be => return utf16(bytes, from == Charset::Utf16Be),
        _ => {}
    }
    let bytes = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
    if from == Charset::Utf8 {
        return utf8(bytes);
    }
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        let (c, n) = letter(rest, from);
        let cut = rest.len() == 1
            && match from {
                Charset::Cp932 => matches!(rest[0], 0x81..=0x9f | 0xe0..=0xfc),
                Charset::Big5 => matches!(rest[0], 0xa1..=0xf9),
                Charset::Cp949 | Charset::Gbk => matches!(rest[0], 0x81..=0xfe),
                _ => false,
            };
        if !cut {
            out.push(c);
        }
        rest = &rest[n..];
    }
    out
}
fn utf8(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let mut out = String::with_capacity(bytes.len());
    let mut chunks = bytes.utf8_chunks().peekable();
    while let Some(part) = chunks.next() {
        out.push_str(part.valid());
        let bad = part.invalid();
        if !bad.is_empty()
            && (chunks.peek().is_some() || core::str::from_utf8(bad).is_err_and(|e| e.error_len().is_some()))
        {
            out.push(BAD);
        }
    }
    out
}
fn utf16(bytes: &[u8], big: bool) -> String {
    let (bytes, big) = match bytes {
        [0xFF, 0xFE, rest @ ..] => (rest, false),
        [0xFE, 0xFF, rest @ ..] => (rest, true),
        _ => (bytes, big),
    };
    let units = bytes.as_chunks().0.iter().map(|&b| if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) });
    let mut letters = char::decode_utf16(units.take_while(|&u| u != 0)).peekable();
    let mut out = String::with_capacity(bytes.len());
    while let Some(c) = letters.next() {
        if c.is_ok() || letters.peek().is_some() || c.as_ref().is_err_and(|e| e.unpaired_surrogate() >= 0xdc00) {
            out.push(c.unwrap_or(BAD));
        }
    }
    out
}
/// The way back: `text` in another set, without a byte order mark. `None`: a letter does not exist there. Where a set has a letter
/// twice, its first place counts. Walks once over the whole set, so it is for the worker.
pub fn encode(text: &str, to: Charset) -> Option<Vec<u8>> {
    match to {
        Charset::Utf8 => return Some(text.as_bytes().to_vec()),
        Charset::Utf16Le => return Some(text.encode_utf16().flat_map(u16::to_le_bytes).collect()),
        Charset::Utf16Be => return Some(text.encode_utf16().flat_map(u16::to_be_bytes).collect()),
        _ => {}
    }
    let mut seen: Vec<char> = text.chars().filter(|c| !c.is_ascii()).collect();
    seen.sort_unstable();
    seen.dedup();
    let mut code = alloc::vec![[0u8; 2]; seen.len()];
    let mut left = seen.len();
    let mut found = |c: char, b: [u8; 2]| {
        if let Some(place) = seen.binary_search(&c).ok().map(|i| &mut code[i]).filter(|p| p[0] == 0 && c != BAD) {
            *place = b;
            left -= 1;
        }
        left == 0
    };
    let whole = seen.is_empty()
        || (0x80..=0xFF).any(|b| found(letter(&[b], to).0, [b, 0]))
        || matches!(to, Charset::Cp949 | Charset::Cp932 | Charset::Gbk | Charset::Big5)
            && (0x81..=0xFE).any(|a| {
                (0x40..=0xFE).any(|b| match letter(&[a, b], to) {
                    (c, 2) => found(c, [a, b]),
                    _ => false,
                })
            });
    if !whole {
        return None;
    }
    let mut out = Vec::with_capacity(text.len());
    for c in text.chars() {
        match seen.binary_search(&c) {
            Err(_) => out.push(c as u8),
            Ok(i) => out.extend(code[i].iter().filter(|&&b| b != 0)),
        }
    }
    Some(out)
}
/// The first letter of `b`, which is not empty, and how many bytes it takes. Not for UTF-16.
fn letter(b: &[u8], from: Charset) -> (char, usize) {
    let lead = b[0];
    let (table, row) = match (from, lead) {
        (_, 0..0x80) => return (lead as char, 1),
        (Charset::Utf8, _) => {
            let n = lead.leading_ones().min(4) as usize;
            let c = b.get(..n).and_then(|b| core::str::from_utf8(b).ok()).and_then(|s| s.chars().next());
            return c.map_or((BAD, 1), |c| (c, n));
        }
        (Charset::Cp1252, 0x80..0xA0) => return (WEST[lead as usize - 0x80], 1),
        (Charset::Cp1252, _) => return (lead as char, 1),
        (Charset::Cp932, 0xA1..0xE0) => return (char::from_u32(0xFF61 + lead as u32 - 0xA1).unwrap_or(BAD), 1),
        (Charset::Big5, 0xa1..=0xf9) => (BIG5, lead - 0xa1),
        (Charset::Big5, _) => return (BAD, 1),
        (set, b) if set as u8 >= Charset::Cp1251 as u8 => {
            let [lo, hi, _] = single(set, b);
            return (char::from_u32(u16::from_le_bytes([lo, hi]) as u32).unwrap_or(BAD), 1);
        }
        (Charset::Gbk, 0x80) => return ('€', 1),
        (_, 0x80 | 0xFF) | (Charset::Cp932, 0xA0) => return (BAD, 1),
        (Charset::Cp932, 0xfd..) => return (BAD, 1),
        (Charset::Cp932, 0xE0..) => (CP932, lead - 0xE0 + 31),
        (Charset::Cp932, _) => (CP932, lead - 0x81),
        (Charset::Gbk, _) => (GBK, lead - 0x81),
        _ => (CP949, lead - 0x81),
    };
    let Some(&trail) = b.get(1) else { return (BAD, 1) };
    match pair(table, row, trail) {
        // An ordinary letter behind a stray byte is kept
        0 => (BAD, 1 + (trail >= 0x80) as usize),
        u => (char::from_u32(u as u32).unwrap_or(BAD), 2),
    }
}

/// Which old set are these bytes in? Give it all names of one file or album at once (joined with zeros or line ends): more
/// text, better guess. Pure ASCII and valid UTF-8 are answered as `Utf8`, except for a few short words that are likelier
/// in an old set (`키` is a valid `Ű`). Korean wins when two fit equally well.
pub fn guess(bytes: &[u8]) -> Charset {
    guess_in(bytes, None)
}

/// A hint from the same folder only settles close calls. Never carry it between folders.
pub fn guess_in(bytes: &[u8], nearby: Option<Charset>) -> Charset {
    use Charset::*;
    let console = match LANGUAGE.load(Relaxed) {
        0 => Some(Cp932),
        6 => Some(Gbk),
        7 => Some(Cp949),
        10 => Some(Cp1251),
        11 => Some(Big5),
        1..=5 | 8 | 9 => Some(Cp1252),
        _ => None,
    };
    choose(bytes, console, nearby, KOREAN.load(Relaxed))
}

fn choose(bytes: &[u8], console: Option<Charset>, nearby: Option<Charset>, korean: bool) -> Charset {
    use Charset::*;
    match bytes {
        [0xFF, 0xFE, ..] => return Charset::Utf16Le,
        [0xFE, 0xFF, ..] => return Charset::Utf16Be,
        _ => {}
    }
    let Some(first) = bytes.iter().position(|b| !b.is_ascii()) else { return Charset::Utf8 };
    // Letters of three bytes do not come out right by chance
    if bytes.iter().any(|&b| b >= 0xE0) && core::str::from_utf8(bytes).is_ok() {
        return Charset::Utf8;
    }
    // Of long texts a part is enough
    let part = &bytes[first.saturating_sub(1)..];
    let part = &part[..part.len().min(4096)];
    // The numbers: how seldom a set is met in the collections of the people this player is for
    let mut best = (i32::MAX, Utf8);
    for (prior, set) in [
        (0, Cp949),
        (2, Utf8),
        (2, Cp932),
        (2, Cp1252),
        (4, Gbk),
        (7, Big5),
        (9, Cp1251),
        (10, Cp1253),
        (9, Cp1255),
        (10, Cp1256),
        (10, Cp874),
        (8, Cp1254),
        (8, Cp1257),
        (8, Cp1250),
    ] {
        // Korean already wins ties. One stray accent in a Latin word is weak evidence for kana.
        let local = console == Some(set) && set != Cp949 && !(set == Cp932 && part.iter().any(u8::is_ascii_alphabetic));
        // Accents on a console from East Asia are Western ones, as they are where the console itself is Western.
        let east = matches!(console, Some(Cp949 | Cp932 | Gbk | Big5)) && matches!(set, Cp1250 | Cp1254 | Cp1257);
        let bias = prior + 2 * (i32::from(east) - i32::from(local)) - i32::from(nearby == Some(set));
        let score =
            bias + if set as u8 >= Cp1251 as u8 { single_cost(part, set) } else { cost(part, set, korean) as i32 };
        if score < best.0 {
            best = (score, set)
        }
    }
    best.1
}

/// Also with an acute, which stands at the same place in the Western and the Central European page
fn is_vowel(b: u8) -> bool {
    matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'y' | 0xe1 | 0xe9 | 0xed | 0xf3 | 0xfa | 0xfd)
}
// Non-Latin alphabets rarely alternate with ASCII inside a word.
// In Hebrew and Greek some letters occur only at a word end.
fn single_cost(bytes: &[u8], set: Charset) -> i32 {
    use Charset::*;
    let latin = matches!(set, Cp1250 | Cp1254 | Cp1257);
    let mut sum = if latin && !bytes.iter().any(u8::is_ascii_alphabetic) { 6 } else { 0 };
    let mut prev = b' ';
    let mut vowels = false;
    for (i, &b) in bytes.iter().enumerate() {
        let next = bytes.get(i + 1).copied().unwrap_or(0);
        if b.is_ascii() {
            sum += 4;
            vowels = false;
        } else {
            vowels |= matches!((set,b),
                (Cp1251,0xe0|0xe5|0xe8|0xee|0xf3|0xfb|0xfd..=0xff|0xb8) |
                (Cp1253,0xe1|0xe5|0xe7|0xe9|0xef|0xf5|0xf9|0xdc..=0xdf|0xfc..=0xfe));
            if next.is_ascii() {
                sum += match (set, b) {
                    (Cp1255, 0xea | 0xed | 0xef | 0xf3 | 0xf5) => -5,
                    (Cp1255, 0xeb | 0xee | 0xf0 | 0xf4 | 0xf6) => 9,
                    (Cp1253, 0xf2) => -4,
                    (Cp1253, 0xf3) => 7,
                    (Cp1251 | Cp1253, _) if !vowels => 6,
                    _ => 0,
                };
            }
            let [_, _, bits] = single(set, b);
            sum += bits as i32;
            if latin {
                // Evidence against Western: a fraction, symbol or eth in a word.
                sum += match (set, prev, b) {
                    // a heart and a sister (oe), or a Polish s
                    (Cp1250, _, 0x9c) if matches!(next, b'u' | b'i' | b'd' | b't') => 10,
                    // The letters that are e and o with a stroke in the West stand before a vowel only here.
                    (Cp1250, _, 0xe8 | 0xf8) if is_vowel(next) => -6,
                    (Cp1250, _, 0xb3 | 0xa3 | 0xb9 | 0xbf | 0x9c | 0x9f | 0x8c | 0x8f | 0xaf | 0xa5) => -6,
                    (Cp1250, _, 0xea) if matches!(next, b't' | b'v' | b'r' | b'm' | b'l') => 4,
                    (Cp1250, _, 0xea | 0xe6) => -2,
                    (Cp1254, _, 0xfd | 0xdd) => -6,
                    (Cp1254, _, 0xe7) if matches!(next, b'e' | b'i') => -4,
                    (Cp1254, _, 0xf0) if next == b's' => 5,
                    (Cp1254, b'a' | b'e' | b'i' | b'u' | b'o' | 0xfd | 0xfc | 0xf6, 0xf0) => -7,
                    (Cp1254, _, 0xfe | 0xde) => -6,
                    // An Italian word ends with it, and i with two dots stands beside x or a vowel.
                    (Cp1257, _, 0xec | 0xf2 | 0xef) if next.is_ascii() && !next.is_ascii_alphabetic() => 8,
                    (Cp1257, b'a' | b'e' | b'o' | b'u' | b'x', 0xef) if !is_vowel(next) => 4,
                    (Cp1257, _, 0xf0 | 0xfe) if next == b's' => -8,
                    (Cp1257, _, 0xf0 | 0xfe | 0xf2 | 0xef | 0xec | 0xfb) => -5,
                    (Cp1257, _, 0xe7) if matches!(next, b'a' | b'o' | b'u' | b'e' | b'i' | 0xe3 | 0xf5) => 6,
                    (Cp1257, _, 0xe7) => -5,
                    (Cp1257, _, 0xe2 | 0xee) => -2,
                    _ => 0,
                };
            } else if prev >= 128 {
                sum += match (set, prev, b) {
                    (Cp1255, 0xea | 0xed | 0xef | 0xf3 | 0xf5, _) | (Cp1253, 0xf2, _) => 12,
                    (Cp1251 | Cp1253, 0xe0.., 0xc0..=0xdf) => 7,
                    (Cp1255, 0xe9 | 0xe5, 0xed | 0xef | 0xfa)
                    | (Cp1255, 0xe4 | 0xe1 | 0xec | 0xee | 0xf9, 0xe9 | 0xe5) => -2,
                    (Cp874, 0xa1..=0xce, 0xd1 | 0xd4..=0xd9 | 0xe7..=0xec) => -3,
                    (Cp1256, 0xc7, 0xe1) => -4,
                    (Cp1251, 0xee, 0xe3 | 0xe2 | 0xf1 | 0xeb | 0xed | 0xec | 0xf0)
                    | (Cp1251, 0xe0 | 0xe5 | 0xe8, 0xed | 0xf2 | 0xf0) => -2,
                    (Cp1253, 0xef, 0xf5 | 0xf2) | (Cp1253, 0xe1 | 0xe5, 0xe9) => -3,
                    _ => 0,
                }
            }
        }
        if !latin && (prev.is_ascii_alphabetic() && b >= 128 || b.is_ascii_alphabetic() && prev >= 128) {
            sum += 9;
        }
        prev = b;
    }
    sum
}
/// The Korean set has a letter with several readings once for each of them. U+F900 to U+FA0B are the further ones, of these:
const AGAIN: &str = "豈更車賈滑串句龜龜契金喇奈懶癩羅蘿螺裸邏樂洛烙珞落酪駱亂卵欄爛蘭鸞嵐濫藍襤拉臘蠟廊朗浪狼郎來冷勞擄櫓爐盧老蘆虜路露魯\
     鷺碌祿綠菉錄鹿論壟弄籠聾牢磊賂雷壘屢樓淚漏累縷陋勒肋凜凌稜綾菱陵讀拏樂諾丹寧怒率異北磻便復不泌數索參塞省葉說殺辰沈拾\
     若掠略亮兩凉梁糧良諒量勵呂女廬旅濾礪閭驪麗黎力曆歷轢年憐戀撚漣煉璉秊練聯輦蓮連鍊列劣咽烈裂說廉念捻殮簾獵令囹寧嶺怜玲\
     瑩羚聆鈴零靈領例禮醴隸惡了僚寮尿料樂燎療蓼遼龍暈阮劉杻柳流溜琉留硫紐類六戮陸倫崙淪輪律慄栗率隆利吏履易李梨泥理痢罹裏\
     裡里離匿溺吝燐璘藺隣鱗麟林淋臨立笠粒狀炙識什茶刺切度拓糖宅洞暴輻行降見廓";
/// How unlikely these bytes are as names in this set, in bits: counted for the letters in `COMMON`, estimated for the rest.
fn cost(bytes: &[u8], from: Charset, korean: bool) -> u32 {
    let (mut rest, mut before, mut sum) = (bytes, ' ', 0);
    while !rest.is_empty() {
        let (c, n) = letter(rest, from);
        sum += cost_of(c, &rest[..n], from, korean) + cost_after(before, c);
        // Chinese characters in the middle of a Latin word: these are two accents, as in "créée"
        let han = |c| from == Charset::Cp949 && matches!(c, '一'..='\u{9fff}' | '\u{f900}'..='\u{faff}');
        if han(c) && before.is_ascii_alphabetic() || han(before) && c.is_ascii_alphabetic() {
            sum += 6;
        }
        (rest, before) = (&rest[n..], c);
    }
    sum
}
fn cost_of(c: char, bytes: &[u8], from: Charset, korean: bool) -> u32 {
    use Charset::*;
    if c.is_ascii() {
        return 4;
    }
    // Compare halfwidth kana with their fullwidth forms only for Japanese.
    // A UTF-8 sequence in a damaged file can also decode to halfwidth kana.
    let (known, less) = if from == Cp932 && ('ｦ'..='ﾝ').contains(&c) { (fold::katakana(c), 1u32) } else { (c, 0) };
    let again = ('\u{f900}'..='\u{fa0b}').contains(&known);
    let known = if again { AGAIN.chars().nth(known as usize - 0xF900).unwrap_or(known) } else { known };
    let known = COMMON.binary_search_by_key(&(known as u32), |r| u16::from_le_bytes([r[0], r[1]]) as u32);
    let known = known.map_or([0; 2], |i| [COMMON[i][2] >> 4, COMMON[i][2] & 15]).map(u32::from);
    // Names in Korean that are written in Chinese characters use the ones that are common elsewhere, too. Where nobody reads
    // Korean, a lone word in Greek, Arabic or Chinese is met as often.
    let (rare, more) = if korean { (16, 1) } else { (20, 2) };
    let hanja = known.into_iter().filter(|n| *n > 0).min().map_or(rare, |n| n + more);
    let known = if from == Cp932 { known[0].saturating_sub(less) } else { known[1] };
    // In the Korean and Chinese sets the usual letters have both bytes above 0xA0
    let row = if bytes.last() > Some(&0xA0) { bytes[0] } else { 0 };
    match (from, c) {
        (_, BAD) => 25,
        (Utf8, '\u{800}'..) => 8,
        (Utf8, '\u{a0}'..='\u{bf}') => 9,
        (Utf8 | Cp1252, 'é') => 6,
        (Utf8 | Cp1252, 'ß'..='ü' | '’') => 9,
        (Utf8 | Cp1252, 'À'..='Þ' | '‘' | '“' | '”' | '–' | '—' | '…') => 11,
        (Utf8, 'Ά'..='ώ' | 'Ѐ'..='џ') => 8,
        (Utf8, '\u{250}'..) => 15,
        (Utf8 | Cp1252, _) => 13,
        (Cp949, '가'..='힣') | (Cp932, 'ぁ'..='ヾ') | (Cp932 | Gbk | Big5, '一'..='\u{9fff}') if known > 0 => {
            known
        }
        (Cp949, '가'..='힣') => {
            if row >= 0xB0 {
                16
            } else {
                20
            }
        }
        (Cp949, '一'..='\u{9fff}' | '\u{f900}'..='\u{faff}') if row >= 0xCA => hanja,
        (Cp932, 'ﾞ' | 'ﾟ') => 3,
        (Cp932, 'ｦ'..='ﾝ') if known > 0 => known,
        (Cp932, '｡'..='ﾝ') => 10,
        (Cp932, '一'..='\u{9fff}') => {
            if bytes[0] < 0x98 {
                17
            } else {
                19
            }
        }
        (Big5, '一'..='\u{9fff}') if (0xa4..=0xc6).contains(&bytes[0]) => 13,
        (Gbk, '一'..='\u{9fff}') => match row {
            0xB0..=0xD7 => 15,
            0xD8..=0xF7 => 17,
            _ => 20,
        },
        (_, '一'..='\u{9fff}' | '\u{f900}'..='\u{faff}') => 20,
        _ => 14,
    }
}
/// What it costs that one letter follows another.
fn cost_after(before: char, c: char) -> u32 {
    let west = |c| ('\u{80}'..='\u{24f}').contains(&c);
    let han = |c| matches!(c, '一'..='\u{9fff}' | '\u{f900}'..='\u{faff}');
    let east = |c| han(c) || matches!(c, '가'..='힣' | 'ぁ'..='ヾ' | '｡'..='ﾟ');
    let korean = |c| hangul::split(c).is_some();
    let narrow = |c| ('｡'..='ﾟ').contains(&c);
    match (before, c) {
        // Narrow katakana come in runs, and some of them only behind others
        ('ｳ' | 'ｶ'..='ﾄ' | 'ﾊ'..='ﾎ', 'ﾞ') | ('ﾊ'..='ﾎ', 'ﾟ') => 0,
        (_, 'ﾞ' | 'ﾟ') => 20,
        (_, 'ｧ'..='ｰ') if !narrow(before) => 20,
        (_, '｡' | '｣' | '､') if !east(before) => 20,
        _ if narrow(c) && !narrow(before) => 8,
        _ if west(before) && west(c) => {
            if before == c {
                3
            } else {
                6
            }
        }
        _ if east(before) && c.is_ascii_alphabetic() || before.is_ascii_alphabetic() && east(c) => 4,
        _ if korean(before) && han(c) || han(before) && korean(c) => 5,
        ('a'..='z', 'À'..='Þ') => 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    fn encode(s: &str, set: Charset) -> Vec<u8> {
        super::encode(s, set).unwrap_or_else(|| panic!("not all of {s} is in {set:?}"))
    }
    #[test]
    fn there_and_back() {
        use Charset::*;
        for (set, s) in [
            (Cp949, "가 뷁 똠방각하 ♪ ㅋㅋ 漢"),
            (Cp932, "表ソ 予定 ｱｲｳ ①② ～"),
            (Gbk, "周杰伦 € 红豆"),
            (Big5, "愛 兀 許功蓋"),
            (Cp1252, "déjà vu – “œuvre” €"),
            (Cp1251, "Привет, ёж"),
            (Cp874, "สวัสดี"),
            (Utf16Le, "가 😀"),
            (Utf16Be, "가 😀"),
            (Utf8, "가 😀"),
        ] {
            assert_eq!(decode(&super::encode(s, set).unwrap(), set), s, "{set:?}");
        }
        for (set, s) in [(Cp949, "ก"), (Cp1252, "가"), (Gbk, "😀"), (Cp949, "\u{FFFD}"), (Cp1251, "é")] {
            assert_eq!(super::encode(s, set), None, "{set:?}");
        }
    }
    const NAMES: [(Charset, &str); 4] = [
        (
            Charset::Cp949,
            "비|봄|아이유|태연|거미|보아|비비|싸이|이적|윤하|장기하와 얼굴들|검정치마|혁오|잔나비|십센치|버스커 버스커|벚꽃 엔딩|밤편지|좋은 날|\
             너의 의미|김광석|서른 즈음에|이문세|옛사랑|신승훈|서태지와 아이들|난 알아요|듀스|룰라|쿨|핑클|에스이에스|젝스키스|신화|동방신기|소녀시대|\
             다시 만난 세계|샤이니|빅뱅|거짓말|투애니원|엑소|방탄소년단|봄날|피 땀 눈물|블랙핑크|뚜두뚜두|트와이스|여자친구|오마이걸|마마무|에일리|백예린|\
             새소년|선우정아|이소라|바람이 분다|넬|기억을 걷는 시간|크라잉넛|말 달리자|노브레인|자우림|체리필터|낭만고양이|패닉|달팽이|전람회|기억의 습작|\
             토이|김동률|박효신|야생화|성시경|거리에서|휘성|빅마마|브라운 아이즈|벌써 일년|에픽하이|다이나믹 듀오|리쌍|배치기|키|천체|칸|볼빨간사춘기|\
             우주를 줄게|폴킴|멜로망스|선물|임영웅|나훈아|테스형|조용필|단발머리|들국화|행진|산울림|창문 너머 어렴풋이 옛 생각이 나겠지요|송골매|시인과 촌장|\
             가시나무|어떤날|유재하|사랑하기 때문에|쏜애플|뜨거운 감자|넥스트|델리스파이스|챠우챠우|(여자)아이들|뉴진스|르세라핌|에스파|아이브|세븐틴|\
             IU (아이유) - 라일락|01 - 사건의 지평선|쾌지나 칭칭 나네|햇살 좋은 날|곰 세 마리",
        ),
        (
            Charset::Cp932,
            "宇多田ヒカル|浜崎あゆみ|椎名林檎|東京事変|サカナクション|スピッツ|ロビンソン|米津玄師|星野源|恋|嵐|坂本龍一|久石譲|安室奈美恵|中島みゆき|\
             糸|松任谷由実|ひこうき雲|山下達郎|クリスマス・イブ|竹内まりや|プラスティック・ラブ|大滝詠一|君は天然色|きゃりーぱみゅぱみゅ|つけまつける|\
             初音ミク|千本桜|モーニング娘。|おジャ魔女どれみ|残酷な天使のテーゼ|涙そうそう|夏川りみ|島唄|雪の華|中島美嘉|平井堅|瞳をとじて|サザンオールスターズ|\
             いとしのエリー|桑田佳祐|くるり|ばらの花|フジファブリック|若者のすべて|相対性理論|きのこ帝国|宮本浩次|小田和正|徳永英明|森山直太朗|さくら(独唱)|\
             秦 基博|ひまわりの約束|斉藤和義|菅野よう子|美空ひばり|川の流れのように|少年時代|乃木坂46|ずっと真夜中でいいのに。|夜に駆ける",
        ),
        (
            Charset::Gbk,
            "周杰伦|青花瓷|七里香|王菲|红豆|陈奕迅|十年|林俊杰|江南|邓丽君|月亮代表我的心|甜蜜蜜|张学友|吻别|刘德华|忘情水|张国荣|倩女幽魂|孙燕姿|\
             遇见|蔡依林|李宗盛|山丘|罗大佑|童年|崔健|一无所有|朴树|平凡之路|五月天|倔强|梁静茹|勇气|莫文蔚|张惠妹|听海|田馥甄|小幸运|薛之谦|演员|\
             毛不易|消愁|李健|贝加尔湖畔|许巍|蓝莲花|汪峰|北京北京|伍佰|周华健|朋友|成龙|谭咏麟|王力宏|陶喆|方大同|苏打绿|逃跑计划|夜空中最亮的星|宋冬野|\
             赵雷|成都|新裤子|草东没有派对|筷子兄弟|小苹果",
        ),
        (
            Charset::Cp1252,
            "Beyoncé|Motörhead|Sigur Rós|Björk|Mötley Crüe|Blue Öyster Cult|Queensrÿche|Röyksopp|Édith Piaf|La vie en rose à Paris|Françoise Hardy|\
             Mylène Farmer|Céline Dion|Zoé|Café Tacvba|Julieta Venegas - Limón y sal|Maná|Shakira - Día de Enero|Ólafur Arnalds|Ágætis byrjun|Jóhann Jóhannsson|\
             Für Elise|Die Ärzte|Einstürzende Neubauten|Herbert Grönemeyer|Männer|Déjà Vu|Señorita|Peña|Håkan Hellström|Kälter als Eis|Caetano Veloso - Você é linda|\
             Antônio Carlos Jobim|João Gilberto|Don’t Stop Me Now|I’m Yours|It’s My Life|You’re Beautiful|Ain’t No Sunshine|“Heroes”|Hüsker Dü|Emilíana Torrini|\
             Noël|Hélène Grimaud|Ich weiß nicht|Bjørn Eidsvåg|Mø|À la claire fontaine|Yann Tiersen - Comptine d’un autre été|Rubén Blades",
        ),
    ];

    #[test]
    fn guessing() {
        let (mut all, mut wrong) = (0, Vec::new());
        for (set, names) in NAMES {
            for name in names.split('|') {
                let bytes = encode(name, set);
                assert_eq!(decode(&bytes, set), name);
                let got = guess(&bytes);
                if got != set {
                    wrong.push(format!("{name}, {set:?} read as {got:?}: {}", decode(&bytes, got)));
                }
                assert_eq!(guess(name.as_bytes()), Charset::Utf8, "{name}");
                all += 1;
            }
            // More text, better guess
            assert_eq!(guess(&encode(&names.replace('|', "\n"), set)), set);
        }
        println!("{} of {all} wrong: {wrong:#?}", wrong.len());
        assert!(all >= 300 && wrong.len() <= 5);
    }
    #[test]
    fn new_sets() {
        use Charset::*;
        for (set, name) in [
            (Cp1251, "Осеннее утро"),
            (Cp1253, "Πράσινο κύμα"),
            (Cp1255, "שמש כחולה"),
            (Cp1256, "حديقة الورد"),
            (Cp874, "ทะเลสีเขียว"),
            (Cp1254, "Işığın yolu"),
            (Cp1257, "Zaļā zāle"),
            (Cp1250, "Żółta łódź"),
            (Big5, "藍天與白雲"),
        ] {
            let bytes = encode(name, set);
            assert_eq!(decode(&bytes, set), name);
            assert_eq!(guess(&bytes), set, "{name}");
            assert_eq!(guess(name.as_bytes()), Utf8, "{name}");
        }
    }
    #[test]
    fn hints() {
        use Charset::*;
        for console in [Cp949, Cp932, Cp1252, Cp1251, Gbk, Big5] {
            let mut counts = [0; 4];
            for (i, (set, names)) in NAMES.into_iter().enumerate() {
                for name in names.split('|') {
                    let bytes = encode(name, set);
                    if choose(&bytes, Some(console), None, console == Cp949) != set {
                        counts[i] += 1;
                    }
                }
            }
            assert!(matches!(counts, [0, 0, 0..=5, 0]), "{console:?}: {counts:?}");
        }
    }
    /// Old Korean tags with a title in Chinese characters
    #[test]
    fn hanja() {
        let names = "美人|戀人|他人|春夏秋冬|離別|天上天下|愛|追憶|未練|男子|天地人|無題|人生|少女時代|靑春|鳳仙花|記憶|夢|漢字文章|\
             天地玄黃宇宙洪荒|東方神起|雪|祈禱|花|風|母情|故鄕|永遠|作別|悲歌|歸天|美人圖|나는 他人|戀人 (Inst.)|女子|女人|來日|流浪|\
             不如歸|月光|黃昏|小夜曲|長江|十里香|李白";
        for console in [None, Some(Charset::Cp949), Some(Charset::Cp932), Some(Charset::Cp1252)] {
            let read = |name: &&str| {
                choose(&encode(name, Charset::Cp949), console, None, console == Some(Charset::Cp949)) == Charset::Cp949
            };
            let wrong: Vec<_> = names.split('|').filter(|n| !read(n)).collect();
            assert!(wrong.len() <= if console == Some(Charset::Cp949) { 0 } else { 3 }, "{console:?}: {wrong:?}");
        }
    }
    #[test]
    fn guessing_at_the_edges() {
        for (bytes, want) in [
            (&b""[..], Charset::Utf8),
            (b"Abbey Road", Charset::Utf8),
            (b"\xff\xfe\x04\xc5", Charset::Utf16Le),
            (b"\xfe\xff\xc5\x04", Charset::Utf16Be),
            ("360°".as_bytes(), Charset::Utf8),
            ("Кино".as_bytes(), Charset::Utf8),
            // Begins like UTF-8
            (&encode("莉犬", Charset::Cp932), Charset::Cp932),
            // Only the part with letters counts, however late it comes
            (&[&b"[00:01.00] la la\n".repeat(999)[..], b"\xba\xbd\xb3\xaf"].concat(), Charset::Cp949),
            // Names cut after 30 bytes
            (&"너에게 난 나에게 넌".as_bytes()[..25], Charset::Utf8),
            (b"\xba\xbd\xb3\xaf\0\xb9\xe6\xc5\xba\xbc\0", Charset::Cp949),
        ] {
            assert_eq!(guess(bytes), want, "{bytes:x?}");
        }
    }
    #[test]
    fn decoding() {
        for (bytes, set, want) in [
            (&b"\xba\xbd\xb3\xaf"[..], Charset::Cp949, "봄날"),
            (b"\x8c\x63\xb9\xe6\xb0\xa2\xc7\xcf", Charset::Cp949, "똠방각하"),
            (b"\x89\x46\x91\xbd\x93\x63\xcb\xb6\xd9", Charset::Cp932, "宇多田ﾋｶﾙ"),
            (b"\x8d\x82\x81\x60\xfb\xfc", Charset::Cp932, "高～髙"),
            (b"\xd6\xdc\xbd\xdc\xc2\xd7 \x80", Charset::Gbk, "周杰伦 €"),
            (b"Beyonc\xe9 \x93\x81\x94", Charset::Cp1252, "Beyoncé “\u{fffd}”"),
            // Nonsense, a stray first byte before a letter, a letter cut in two
            (b"\xba\xbd\xff\xb3\xaf", Charset::Cp949, "봄\u{fffd}날"),
            (b"\xc9A\xfe\xffB", Charset::Cp949, "\u{fffd}A\u{fffd}B"),
            (b"\xba\xbd\xb3", Charset::Cp949, "봄"),
            (b"\xba\xbd\0\xb3\xaf", Charset::Cp949, "봄"),
            (b"\xef\xbb\xbf\xeb\xb4\x84\xeb\x82", Charset::Utf8, "봄"),
            (b"a\xffb\0c", Charset::Utf8, "a\u{fffd}b"),
            (b"\x04\xbd\x20\0\x3d\xd8\x00\xde\0\0a\0", Charset::Utf16Le, "봄 😀"),
            (b"\xbd\x04\xd8\x3d\0a\0", Charset::Utf16Be, "봄\u{fffd}a"),
            (b"\xff\xfe\x04\xbd", Charset::Utf16Be, "봄"),
            // Cut in two before a zero, half a 😀, nonsense at the end
            (b"\xba\xbd\xb3\0\xb3\xaf", Charset::Cp949, "봄"),
            (b"\x04\xbd\x3d\xd8", Charset::Utf16Le, "봄"),
            (b"\x04\xbd\x3d\xd8\0\0a\0", Charset::Utf16Le, "봄"),
            (b"\x04\xbd\x3d", Charset::Utf16Le, "봄"),
            (b"a\xffb\xeb\x82", Charset::Utf8, "a\u{fffd}b"),
            (b"a\0\x00\xdc", Charset::Utf16Le, "a\u{fffd}"),
            (b"a\xff", Charset::Cp949, "a\u{fffd}"),
            (b"ab\x81", Charset::Cp1252, "ab\u{fffd}"),
            (b"\xba\xbd\xc9\xff", Charset::Cp949, "봄\u{fffd}"),
            (b"", Charset::Utf16Le, ""),
        ] {
            assert_eq!(decode(bytes, set), want, "{bytes:x?}");
        }
        assert_eq!(decode(&[0xa4], Charset::Big5), "");
        // As many letters as the sets have
        let count = |set| {
            let pairs = (0x81..=0xFE).flat_map(|a| (0..=0xFF).map(move |b| [a, b]));
            pairs.filter(|b| letter(b, set).1 == 2 && letter(b, set).0 != BAD).count()
        };
        assert_eq!([Charset::Cp949, Charset::Cp932, Charset::Gbk].map(count), [17_048, 7_724, 21_791]);
    }
    #[test]
    fn packed_tables() {
        // All cells in row order, including holes. The first three sums are from the original dense tables.
        for (table, rows, expected) in
            [(CP949, 126, 0x2f07bd1f), (CP932, 60, 0x5ebc5a78), (GBK, 126, 0x8930f5f2), (BIG5, 89, 0x8a39cd8a)]
        {
            let mut sum = 0u32;
            for row in 0..rows {
                for trail in 64..=254 {
                    sum = sum.wrapping_mul(16777619).wrapping_add(pair(table, row, trail) as u32);
                }
                assert_eq!(pair(table, row, 255), 0);
            }
            assert_eq!(sum, expected);
        }
    }
    #[test]
    fn narrow_kana() {
        for b in 0xa6..=0xdd {
            guess(&[b]);
            guess(&[b, 0xff]);
            let mut mixed = decode(&[b], Charset::Cp932).into_bytes();
            mixed.push(0xff);
            guess(&mixed);
        }
        assert_eq!(guess(&encode("ｻｶﾅｸｼｮﾝ", Charset::Cp932)), Charset::Cp932);
    }
    #[test]
    fn any_bytes() {
        use Charset::*;
        let mut r = Rng::new(11);
        for _ in 0..100_000 {
            let bytes: Vec<u8> = (0..r.below(12)).map(|_| r.next() as u8 | (r.below(3) as u8) << 7).collect();
            guess(&bytes);
            for set in [
                Utf8, Utf16Le, Utf16Be, Cp949, Cp932, Gbk, Cp1252, Big5, Cp1251, Cp1253, Cp1255, Cp1256, Cp874, Cp1254,
                Cp1257, Cp1250,
            ] {
                let text = decode(&bytes, set);
                assert!(!text.contains('\0') && text.chars().count() <= bytes.len());
            }
        }
    }
}
