// SPDX-License-Identifier: MIT
//! One spelling for things that look alike, for comparing only.
use crate::hangul::{self, FIRST, LAST};
use alloc::{string::String, vec::Vec};

/// Both tables: see `tables/make.py`.
static PAIRS: &[[u8; 6]] = include_bytes!("../tables/pairs.bin").as_chunks().0;
static PLAIN: &[[u8; 5]] = include_bytes!("../tables/plain.bin").as_chunks().0;
/// The narrow katakana U+FF66 to U+FF9D as hiragana.
static NARROW: [char; 56] = [
    'を', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ', 'ゃ', 'ゅ', 'ょ', 'っ', 'ー', 'あ', 'い', 'う', 'え', 'お', 'か', 'き', 'く',
    'け', 'こ', 'さ', 'し', 'す', 'せ', 'そ', 'た', 'ち', 'つ', 'て', 'と', 'な', 'に', 'ぬ', 'ね', 'の', 'は', 'ひ',
    'ふ', 'へ', 'ほ', 'ま', 'み', 'む', 'め', 'も', 'や', 'ゆ', 'よ', 'ら', 'り', 'る', 'れ', 'ろ', 'わ', 'ん',
];
const VOICED: char = '\u{3099}';
const HALF_VOICED: char = '\u{309a}';

/// Puts letters and marks written apart back together (names from a Mac): `ㅂㅗㅁ` in conjoining letters → `봄`, `e` + `´` → `é`.
pub fn compose(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let both = if is_mark(c) { out.chars().next_back().and_then(|base| attach(base, c)) } else { None };
        if both.is_some() {
            out.pop();
        }
        out.push(both.unwrap_or(c));
    }
    out
}
/// The comparing form: composed, small letters, full width → half width, katakana → hiragana, marks off Latin letters,
/// every run of blanks and punctuation → one blank, none at the ends. `$` counts as the letter it stands for in names.
/// Never longer in bytes than the original; in letters only where one stands for two or three (`ß` → `ss`, `Ⅲ` → `iii`).
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    fold_into(s, &mut out);
    out
}
/// `fold` onto the end of `out`, so that thousands of names need one block of memory.
pub fn fold_into(s: &str, out: &mut String) {
    let mut f = Folder::new(out);
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        // Most of most names stays as it is and is copied in one go
        let n = unchanged(rest.as_bytes());
        if n > 0 {
            f.letters(&rest[..n]);
            rest = &rest[n..];
        } else {
            f.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
}
/// `fold`, but the letters in `keep` become what stands beside them: those that an alphabet counts as letters of their own.
/// Sorted by letter.
pub(crate) fn fold_but(s: &str, keep: &[(char, char)], out: &mut String) {
    let mut f = Folder { keep, ..Folder::new(out) };
    s.chars().for_each(|c| _ = f.push(c));
}
/// `fold`, and for every letter of the original where it ends and how long the comparing form was after it.
pub(crate) fn trace(s: &str) -> (String, Vec<(usize, usize)>) {
    let mut out = String::new();
    let mut f = Folder::new(&mut out);
    let ends = s.char_indices().map(|(i, c)| (i + c.len_utf8(), f.push(c))).collect();
    (out, ends)
}

/// Belongs to the letter before it and must not be parted from it.
pub fn is_mark(c: char) -> bool {
    c >= '\u{300}'
        && matches!(c, '\u{300}'..='\u{36f}' | '\u{1160}'..='\u{11ff}' | '\u{200d}' | '\u{20d0}'..='\u{20ff}'
            | VOICED | HALF_VOICED | '\u{fe00}'..='\u{fe0f}' | 'ﾞ' | 'ﾟ')
}

/// How many bytes at the beginning stay as they are: small letters, digits, syllables, Han and single blanks between them.
fn unchanged(b: &[u8]) -> usize {
    let mut n = 0;
    while let Some(&x) = b.get(n) {
        let next = || b.get(n + 1).copied().unwrap_or(0);
        n += match x {
            b'a'..=b'z' | b'0'..=b'9' => 1,
            // Han from U+5000, syllables but for the first and the last ones
            0xE5..=0xE9 | 0xEB..=0xEC => 3,
            0xEA if next() >= 0xB0 => 3,
            0xED if next() < 0x9E => 3,
            b' ' if n > 0 && matches!(next(), b'a'..=b'z' | b'0'..=b'9' | 0xEB..=0xEC) => 1,
            _ => break,
        }
    }
    n
}
/// Of a narrow katakana
fn hiragana(c: char) -> char {
    NARROW[c as usize - 'ｦ' as usize]
}
pub(crate) fn katakana(c: char) -> char {
    match hiragana(c) {
        'ー' => 'ー',
        h => char::from_u32(h as u32 + 0x60).unwrap_or(h),
    }
}
/// All letters with a mark: the letter without it, the mark, both together
pub(crate) fn pairs() -> impl Iterator<Item = (char, char, char)> {
    let one = |r: &[u8; 6], i| char::from_u32(u16::from_le_bytes([r[i], r[i + 1]]) as u32).unwrap_or(' ');
    PAIRS.iter().map(move |r| (one(r, 0), one(r, 2), one(r, 4)))
}
/// A letter with a mark: without its last one, and that
pub(crate) fn apart(c: char) -> Option<(char, char)> {
    pairs().find(|p| p.2 == c).map(|p| (p.0, p.1))
}
pub(crate) fn attach(base: char, mark: char) -> Option<char> {
    let (b, m) = (base as u32, mark as u32);
    match mark {
        '\u{1161}'..='\u{1175}' => {
            let first = FIRST.iter().position(|&f| f == base).or(b.checked_sub(0x1100).map(|i| i as usize))?;
            (first < 19).then(|| hangul::join(first as u8, (m - 0x1161) as u8, 0))
        }
        '\u{11a8}'..='\u{11c2}' => {
            let (f, v, l) = hangul::split(base)?;
            (l == 0).then(|| hangul::join(f, v, (m - 0x11A7) as u8))
        }
        _ => {
            let word = |r: &[u8; 6], i| u16::from_le_bytes([r[i], r[i + 1]]) as u32;
            let i = PAIRS.binary_search_by_key(&(b, m), |r| (word(r, 0), word(r, 2))).ok()?;
            char::from_u32(word(&PAIRS[i], 4))
        }
    }
}

struct Folder<'a> {
    out: &'a mut String,
    /// Where this name begins in `out`
    from: usize,
    /// A blank is due before the next letter
    gap: bool,
    /// See `fold_but`
    keep: &'a [(char, char)],
}
impl<'a> Folder<'a> {
    fn new(out: &'a mut String) -> Self {
        Folder { from: out.len(), out, gap: false, keep: &[] }
    }
    /// Returns how long the form is now.
    fn push(&mut self, c: char) -> usize {
        if let Ok(i) = self.keep.binary_search_by_key(&c, |k| k.0) {
            self.letter(self.keep[i].1);
            return self.out.len();
        }
        match c {
            'a'..='z' | '0'..='9' | '가'..='힣' | 'ぁ'..='ゖ' | '一'..='\u{9fff}' => self.letter(c),
            'A'..='Z' => self.letter(c.to_ascii_lowercase()),
            '$' => self.letter('s'),
            '\0'..='\x7f' => self.gap = true,
            'ァ'..='ヶ' | 'ヽ' | 'ヾ' => self.moved(c, 'ァ', 'ぁ'),
            '！'..='～' => {
                self.push((c as u32 - 0xFEE0) as u8 as char);
            }
            'ｦ'..='ﾝ' => self.letter(hiragana(c)),
            // A mark that fits nowhere is dropped, a part of a syllable becomes a letter of its own
            '\u{300}'..='\u{36f}' => {}
            VOICED | '\u{309b}' | 'ﾞ' => _ = self.mark(VOICED),
            HALF_VOICED | '\u{309c}' | 'ﾟ' => _ = self.mark(HALF_VOICED),
            '\u{1100}'..='\u{1112}' => self.letter(FIRST[c as usize - 0x1100]),
            '\u{1161}'..='\u{1175}' | '\u{11a8}'..='\u{11c2}' if self.mark(c) => {}
            '\u{1161}'..='\u{1175}' => self.moved(c, '\u{1161}', 'ㅏ'),
            '\u{11a8}'..='\u{11c2}' => self.letter(LAST[c as usize - 0x11A7]),
            _ => self.rare(c),
        }
        self.out.len()
    }
    fn letter(&mut self, c: char) {
        self.blank();
        self.out.push(c);
    }
    fn letters(&mut self, s: &str) {
        self.blank();
        self.out.push_str(s);
    }
    fn blank(&mut self) {
        if self.gap && self.out.len() > self.from {
            self.out.push(' ');
        }
        self.gap = false;
    }
    /// A letter of one row as the one in the same place of another.
    fn moved(&mut self, c: char, row: char, to: char) {
        self.letter(char::from_u32(c as u32 - row as u32 + to as u32).unwrap_or(c));
    }
    /// Changes the letter before it. False when they do not fit together.
    fn mark(&mut self, mark: char) -> bool {
        let base = self.out[self.from..].chars().next_back().filter(|_| !self.gap);
        let both = base.and_then(|b| attach(b, mark));
        if let Some(c) = both {
            self.out.pop();
            self.out.push(c);
        }
        both.is_some()
    }
    fn rare(&mut self, c: char) {
        let key = |r: &[u8; 5]| u16::from_le_bytes([r[0], r[1]]) as u32;
        if let Ok(i) = PLAIN.binary_search_by_key(&(c as u32), key) {
            let s = core::str::from_utf8(&PLAIN[i][2..]).unwrap_or(" ").trim_end_matches('\0');
            match s {
                " " => self.gap = true,
                // marks of Hebrew, Arabic, Thai: nothing at all
                "" => {}
                _ => self.letters(s),
            }
            return;
        }
        match c {
            // Nothing to be seen: soft hyphens, zero widths, marks of direction and of picture style
            '\u{ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' => {}
            // Letters that look like blanks
            '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' => self.gap = true,
            // Armenian writes ե and վ (once ւ) as one letter, but not in capitals
            'վ' | 'ւ' | 'Վ' | 'Ւ' if !self.gap && self.out[self.from..].ends_with('ե') => {
                self.out.pop();
                self.out.push('և');
            }
            _ if c.is_alphanumeric() => self.letter(c.to_lowercase().next().unwrap_or(c)),
            _ => self.gap = true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::Rng;

    #[test]
    fn put_together() {
        for (apart, whole) in [
            ("\u{1107}\u{1169}\u{11b7}", "봄"),
            ("\u{1112}\u{1161}\u{11ab}\u{1100}\u{1173}\u{11af} \u{1106}\u{1175}", "한글 미"),
            ("가\u{11a8}", "각"),
            ("각\u{11a8}", "각\u{11a8}"),
            ("\u{1161}a", "\u{1161}a"),
            ("Beyonce\u{301}", "Beyoncé"),
            ("Mo\u{308}torhead", "Mötorhead"),
            ("e\u{323}\u{302}", "ệ"),
            ("か\u{3099}ハ\u{309a}", "がパ"),
            ("x\u{301}", "x\u{301}"),
            ("\u{301}", "\u{301}"),
            ("plain", "plain"),
            ("", ""),
        ] {
            assert_eq!(compose(apart), whole);
        }
    }
    #[test]
    fn comparing_form() {
        for (name, form) in [
            ("Beyoncé", "beyonce"),
            ("BEYONCE\u{301}", "beyonce"),
            ("Sigur Rós – Ágætis byrjun", "sigur ros agaetis byrjun"),
            ("Trịnh Công Sơn", "trinh cong son"),
            ("Tri\u{323}nh Đình", "trinh dinh"),
            ("Dvořák, Łódź", "dvorak lodz"),
            ("Straße", "strasse"),
            ("İstanbul ışık", "istanbul isik"),
            ("Виктор Цой, ЁЛКА", "виктор цои елка"),
            ("Μίκης Θεοδωράκης", "μικησ θεοδωρακησ"),
            ("ＡＢＣ　１２３！", "abc 123"),
            ("サカナクション", "さかなくしょん"),
            ("ｻｶﾅｸｼｮﾝ ｶﾞ ﾊﾟ", "さかなくしょん が ぱ"),
            ("カ\u{3099}", "が"),
            ("ヴァイオリン・スーパー", "ゔぁいおりん すーぱー"),
            ("宇多田ヒカル", "宇多田ひかる"),
            ("  여름,   밤 (Live)  ", "여름 밤 live"),
            ("\u{110b}\u{1167}\u{1105}\u{1173}\u{11b7}", "여름"),
            ("\u{1100}\u{1100}\u{1161}\u{1161}\u{11a8}", "ㄱ가ㅏㄱ"),
            ("ㅇㄹ ㅠㅠ", "ㅇㄹ ㅠㅠ"),
            ("AC/DC", "ac dc"),
            ("Ke$ha", "kesha"),
            ("Part Ⅲ ②", "part iii 2"),
            ("ﬁn № 5", "fin no 5"),
            ("...", ""),
            ("♥사랑♥", "사랑"),
            ("a\0b\nc", "a b c"),
            // the languages of the screens
            ("Əfqan ƏLİYEV", "efqan eliyev"),
            ("Қайрат Нұртас, Өнер", "каират нуртас онер"),
            ("Ґонґадзе Їжак Єва Ў", "гонгадзе іжак єва у"),
            ("Ёлка Й", "елка и"),
            ("أُمّ كُلثوم", "ام كلثوم"),
            ("فيـــروز آمال مكتبة ليلى", "فيروز امال مكتبه ليلي"),
            ("محسن یگانه کوه ۲۰۲۴ ٣", "محسن يگانه كوه 2024 3"),
            ("שָׁלוֹם חנוך", "שלומ חנוכ"),
            ("เพลง น้ำตา ๒๕", "เพลง นำตา 25"),
            ("ვახტანგ ᲙᲐᲮᲘᲫᲔ", "ვახტანგ კახიძე"),
            ("Արամ ԽԱՉԱՏՐՅԱՆ", "արամ խաչատրյան"),
            ("Ænima Œuvre Łąka Đorđe Þór", "aenima oeuvre laka dorde thor"),
            // Not to be seen: a zero width blank, a soft hyphen, marks of direction and of picture style
            ("\u{202a}아이\u{200b}유\u{202c}", "아이유"),
            ("un\u{ad}for\u{200d}get\u{feff}table", "unforgettable"),
            ("1\u{fe0f}\u{20e3} 별\u{fe0f}빛", "1 별빛"),
            // Looks like a blank, counts as a letter
            ("봄\u{3164}날 \u{3164}\u{ffa0}", "봄 날"),
        ] {
            assert_eq!(fold(name), form);
        }
        let mut pool = String::from("앞");
        fold_into("- 뒤\u{3099}", &mut pool);
        fold_into("\u{11a8} x", &mut pool);
        assert_eq!(pool, "앞뒤ㄱ x");
    }
    #[test]
    fn armenian() {
        for name in ["Երևան", "ԵՐԵՎԱՆ", "երեվան", "Երեւան"] {
            assert_eq!(fold(name), "երևան");
        }
        assert_eq!([fold("ե վ"), fold("վե")], ["ե վ", "վե"]);
    }
    #[test]
    fn every_letter() {
        for c in (0..0x11_0000).filter_map(char::from_u32) {
            let (name, form) = (String::from(c), fold(&String::from(c)));
            assert!(form.len() <= name.len(), "{c} {form}");
            assert_eq!(fold(&form), form, "{c}");
            assert_eq!(fold(&compose(&name)), form, "{c}");
        }
    }
    #[test]
    fn any_letters() {
        const ODD: &str = "aZ9 -$éßＡ가각힣ㄱㅏ\u{1100}\u{1161}\u{11a8}\u{301}\u{3099}\u{309a}かハｶﾞﾟ漢一\0Ⅲ😀";
        let odd: Vec<char> = ODD.chars().collect();
        let mut r = Rng::new(5);
        for _ in 0..100_000 {
            let s: String = (0..r.below(12)).map(|_| odd[r.below(odd.len() as u32) as usize]).collect();
            let form = fold(&s);
            assert!(form.len() <= s.len() && fold(&form) == form, "{s:?} {form:?}");
            assert!(!form.starts_with(' ') && !form.ends_with(' ') && !form.contains("  "));
            assert_eq!(fold(&compose(&s)), form, "{s:?}");
            let (traced, ends) = trace(&s);
            assert_eq!((&traced, ends.len()), (&form, s.chars().count()));
            assert_eq!(ends.last().copied().unwrap_or_default(), (s.len(), form.len()));
        }
    }
}
