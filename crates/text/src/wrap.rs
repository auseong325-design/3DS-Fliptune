// SPDX-License-Identifier: MIT
//! Fitting text into a width. The caller knows how wide a letter is.
use crate::fold::{compose, is_mark};
use alloc::vec::Vec;
use core::{iter::from_fn, ops::Range};

/// Lines of at most `width`, at most `lines` of them; the last one takes the rest when there is too much text (see `fit`).
/// Breaks at blanks first and behind a `-` or `_` inside a name, then between syllables; no line starts with a closing mark or
/// ends with an opening one.
/// Japanese and Chinese may break between any two letters. A line end in the text ends the line. The lines have no blanks
/// at their ends. A letter wider than `width` gets a line of its own.
pub fn wrap(text: &str, letter: &dyn Fn(char) -> i32, width: i32, lines: usize) -> Vec<Range<usize>> {
    let end = text.trim_end().len();
    let mut out = Vec::new();
    let mut at = 0;
    while at < end && out.len() < lines {
        at += text[at..].len() - text[at..].trim_start_matches(is_blank).len();
        let (stop, next) = if out.len() + 1 == lines { (end, end) } else { line(&text[..end], at, letter, width) };
        out.push(at..at + text[at..stop].trim_end_matches(is_blank).len());
        at = next;
    }
    out
}
/// `wrap` for the name of something. The dot between two parts of a name (`A · B`) goes where the name is broken: there the
/// new line says the same.
pub fn title(name: &str, letter: &dyn Fn(char) -> i32, width: i32, lines: usize) -> Vec<Range<usize>> {
    let mut out = wrap(name, letter, width, lines);
    let broken = out.len().saturating_sub(1);
    for r in &mut out[..broken] {
        if let Some(part) = name[r.clone()].strip_suffix('·').filter(|part| part.ends_with(is_blank)) {
            r.end = r.start + part.trim_end_matches(is_blank).len();
        }
    }
    out
}
/// How many of the lines that `wrap` made begin in the middle of a word
pub fn broken(text: &str, lines: &[Range<usize>]) -> usize {
    let inside = |r: &&Range<usize>| {
        let (before, c) = (text[..r.start].chars().next_back(), text[r.start..].chars().next());
        before.zip(c).is_some_and(|(b, c)| !(b.is_whitespace() || is_tie(b) || is_free(b) || is_free(c)))
    };
    lines.iter().skip(1).filter(inside).count()
}
/// Where the second line of `text` begins: for texts that are laid out piece by piece. Blanks belong to the line before, at the
/// beginning of a text they count. The end of the text when all of it fits.
pub fn row(text: &str, letter: &dyn Fn(char) -> i32, width: i32) -> usize {
    line(text, 0, letter, width).1
}
/// How many bytes of `text` fit in `width`, and whether something had to go. When it had to, room for `…` is left.
/// Never cuts inside a letter with its marks. What follows a line end in the text does not fit.
pub fn fit(text: &str, letter: &dyn Fn(char) -> i32, width: i32) -> (usize, bool) {
    let text = text.trim_end();
    let dots = letter('…');
    let (mut used, mut room) = (0i32, 0);
    for (c, r) in clusters(text) {
        used = used.saturating_add(width_of(c, &text[r.clone()], letter));
        if used > width || c == '\n' {
            return (text[..room].trim_end_matches(|c| is_blank(c) || is_opening(c)).len(), true);
        }
        if used.saturating_add(dots) <= width {
            room = r.end;
        }
    }
    (text.len(), false)
}

/// Where the line that begins at `at` ends, and where the next one begins.
fn line(text: &str, at: usize, letter: &dyn Fn(char) -> i32, width: i32) -> (usize, usize) {
    let mut used = 0i32;
    // The last places to break at: between words, at a syllable, anywhere
    let mut places = [None; 3];
    // The letter before, whether there are blanks behind it, and whether it ties two parts of a name together
    let (mut before, mut gap, mut tie) = (None, false, false);
    for (c, r) in clusters(&text[at..]) {
        let (start, end) = (at + r.start, at + r.end);
        if c == '\n' {
            return (start, end);
        }
        used = used.saturating_add(width_of(c, &text[start..end], letter));
        if is_blank(c) {
            gap = true;
            continue;
        }
        if let Some(b) = before {
            if !is_closing(c) && !is_opening(b) && (gap || !is_leading(b)) {
                let syllable = is_syllable(b) || is_syllable(c) || is_leading(c);
                let kind = if gap || tie && !is_tie(c) || is_free(b) || is_free(c) { 0 } else { 2 - syllable as usize };
                places[kind] = Some(start);
            }
            if used > width {
                let stop = places.into_iter().flatten().next().unwrap_or(start);
                return (stop, stop);
            }
        }
        tie = is_tie(c) && !gap && before.is_some();
        (before, gap) = (Some(c), false);
    }
    (text.len(), text.len())
}
/// Letters with their marks: the first character, and where they are.
fn clusters(text: &str) -> impl Iterator<Item = (char, Range<usize>)> + '_ {
    let mut at = 0;
    from_fn(move || {
        let (start, mut rest) = (at, text[at..].chars());
        let c = rest.next()?;
        at += c.len_utf8();
        // no mark is an ASCII letter: most text ends here
        if text.as_bytes().get(at).is_some_and(|b| !b.is_ascii()) && !c.is_whitespace() {
            // two pictures with a joiner between them are one
            let mut joined = false;
            let hangs = |m: &char| core::mem::replace(&mut joined, *m == '\u{200d}') || is_mark(*m) || is_hanging(*m);
            at += rest.take_while(hangs).map(char::len_utf8).sum::<usize>();
        }
        Some((c, start..at))
    })
}
/// How wide the letter `c` is with what hangs on it. One that is written apart is as wide as the one that is drawn for it (see
/// `turn`).
fn width_of(c: char, cluster: &str, letter: &dyn Fn(char) -> i32) -> i32 {
    if cluster.len() == c.len_utf8() {
        return letter(c);
    }
    let sum = |s: &str| s.chars().fold(0, |w: i32, c| w.saturating_add(letter(c)));
    if cluster.chars().nth(1).is_some_and(is_mark) {
        sum(&compose(cluster))
    } else {
        sum(cluster)
    }
}
/// Where the letter begins that the byte at `at` belongs to, with its marks
pub fn start(text: &str, at: usize) -> usize {
    clusters(text).map(|(_, r)| r).find(|r| r.end > at).map_or(text.len(), |r| r.start)
}

fn is_blank(c: char) -> bool {
    c != '\n' && c != '\u{a0}' && c.is_whitespace()
}
/// `Artist-Song_live`: names of files have these instead of blanks. A minus with a blank before it is no such thing.
fn is_tie(c: char) -> bool {
    matches!(c, '-' | '_')
}
/// Vowels and signs that stand around the letter before them, in writings that `is_mark` leaves alone because they mean
/// something in a search: Hebrew, Arabic, India, Thai, Lao, Myanmar, Khmer; and the colour of a skin
fn is_hanging(c: char) -> bool {
    let c = c as u32;
    match c {
        // most letters, at once
        0x17D4..=0x1F3FA => false,
        0x900..=0xD7F => matches!(c & 0x7F, 0..=3 | 0x3C | 0x3E..=0x4D | 0x51..=0x57 | 0x62 | 0x63),
        _ => {
            matches!(c, 0x591..=0x5BD | 0x64B..=0x65F | 0x670 | 0xD81..=0xD83 | 0xDCA..=0xDDF | 0xE2F..=0xE3A | 0xE45..=0xE4E
            | 0xEAF..=0xEBC | 0xEC6..=0xECE | 0x102B..=0x103E | 0x17B4..=0x17D3 | 0x1F3FB..=0x1F3FF)
        }
    }
}
/// The vowels of Thai and Lao that stand before their letter: a syllable begins there.
fn is_leading(c: char) -> bool {
    matches!(c, 'เ'..='ไ' | 'ເ'..='ໄ')
}
fn is_opening(c: char) -> bool {
    matches!(
        c,
        '(' | '<' | '[' | '{' | '«' | '‘' | '“' | '〈' | '《' | '「' | '『' | '【' | '〔' | '（' | '［' | '｛' | '｢'
    )
}
/// Not a search in a text of them: this is asked for every letter of a page.
fn is_closing(c: char) -> bool {
    if c.is_ascii_alphanumeric() || is_syllable(c) {
        return false;
    }
    let western =
        matches!(c, '!' | '%' | ')' | ',' | '.' | ':' | ';' | '>' | '?' | ']' | '}' | '·' | '»' | '’' | '”' | '…');
    let marks = matches!(
        c,
        '、' | '。' | '々' | '〉' | '》' | '」' | '』' | '】' | '〕' | 'ゝ' | 'ゞ' | 'ヵ' | 'ヶ' | '・'..='ヾ'
    );
    // katakana lie 0x60 behind hiragana
    let hiragana = if c >= 'ァ' { char::from_u32(c as u32 - 0x60).unwrap_or(c) } else { c };
    let small = matches!(hiragana, 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ' | 'っ' | 'ゃ' | 'ゅ' | 'ょ' | 'ゎ');
    let wide = matches!(c, '！' | '％' | '）' | '，' | '．' | '：' | '；' | '？' | '］' | '｝');
    western || c >= '、' && (marks || small || wide || matches!(c, '｡' | '｣'..='･' | 'ｧ'..='ｰ'))
}
fn is_syllable(c: char) -> bool {
    matches!(c, '가'..='힣' | '\u{1100}'..='\u{115F}')
}
/// Kana, Han, full width letters and narrow kana: they need no blank to break at.
fn is_free(c: char) -> bool {
    matches!(c, '\u{2e80}'..='\u{312f}' | '\u{3190}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff9f}'
        | '\u{20000}'..='\u{3ffff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use ft_base::Rng;

    /// Like the pixel fonts: Korean and Han two wide, marks nothing, the rest one.
    fn letter(c: char) -> i32 {
        match c {
            _ if is_mark(c) => 0,
            '\u{1100}'.. if c != '…' && c != '“' && c != '”' => 2,
            _ => 1,
        }
    }
    fn wrapped(text: &str, width: i32, lines: usize) -> String {
        wrap(text, &letter, width, lines).into_iter().map(|r| &text[r]).collect::<Vec<_>>().join("|")
    }

    #[test]
    fn lines() {
        for (text, width, want) in [
            ("좋은 날", 20, "좋은 날"),
            ("너의 의미 그리고 나", 10, "너의 의미|그리고 나"),
            ("너의 의미 그리고 나", 9, "너의 의미|그리고 나"),
            ("너의 의미 그리고 나", 8, "너의|의미|그리고|나"),
            ("가나다라마바사", 6, "가나다|라마바|사"),
            ("가나다라마바사", 7, "가나다|라마바|사"),
            ("a supercalifragilistic word", 10, "a|supercalif|ragilistic|word"),
            ("사랑은rainbow", 9, "사랑은|rainbow"),
            ("  앞뒤   빈칸  ", 4, "앞뒤|빈칸"),
            ("앞뒤          ", 4, "앞뒤"),
            ("夏の思い出がいっぱい", 8, "夏の思い|出がいっ|ぱい"),
            ("サカナクション", 8, "サカナク|ション"),
            ("僕は「夏」が好き。", 6, "僕は|「夏」|が好|き。"),
            ("ｻｶﾅｸｼｮﾝ", 4, "ｻｶ|ﾅｸ|ｼｮ|ﾝ"),
            ("ｱｲｼｬ", 6, "ｱｲ|ｼｬ"),
            ("ｶﾞｷﾞｸﾞ", 3, "ｶﾞ|ｷﾞ|ｸﾞ"),
            ("ｱｲ｢ｳｴ｣ｵ", 6, "ｱｲ|｢ｳ|ｴ｣ｵ"),
            ("봄날 (봄 노래)", 7, "봄날|(봄|노래)"),
            ("가나다라)마", 8, "가나다|라)마"),
            ("가나다 ) 라", 6, "가나|다 )|라"),
            ("aa “bb” cc", 5, "aa|“bb”|cc"),
            ("하나\n둘 셋\r\n\n넷", 20, "하나|둘 셋||넷"),
            ("파도 소리!_remix_b", 8, "파도|소리!_|remix_b"),
            ("long-road-home", 10, "long-road-|home"),
            ("long--road", 6, "long--|road"),
            ("at -5 below", 5, "at -5|below"),
            ("한글", 1, "한|글"),
            ("한(글", 0, "한|(|글"),
            ("", 10, ""),
            (" \n ", 10, ""),
            ("e\u{301}e\u{301}e\u{301}", 2, "e\u{301}e\u{301}|e\u{301}"),
            ("a\u{a0}b c", 3, "a\u{a0}b|c"),
        ] {
            assert_eq!(wrapped(text, width, 99), want, "{text:?} {width}");
        }
        assert_eq!(wrapped("하나 둘 셋 넷", 4, 2), "하나|둘 셋 넷");
        assert_eq!(wrapped("하나 둘", 4, 1), "하나 둘");
        assert_eq!(wrapped("하나 둘", 4, 0), "");
        assert_eq!(wrap("아주 긴 글", &|_| 0, 0, 9).len(), 1);
        assert_eq!(wrap("아주 긴", &|_| i32::MAX / 2, i32::MAX - 1, 9).len(), 2);
    }
    #[test]
    fn a_dot_between_two_parts_of_a_name() {
        let parts = |name: &str, width, lines| {
            title(name, &|_| 1, width, lines).into_iter().map(|r| name[r].to_string()).collect::<Vec<_>>()
        };
        assert_eq!(parts("창밖의 바다 · 다락방", 9, 2), ["창밖의 바다", "다락방"]);
        // where it is not at an end it stays, and so does one that belongs to a word
        assert_eq!(parts("창밖의 바다 · 다락방", 12, 2), ["창밖의 바다 · 다락방"]);
        assert_eq!(parts("한·일 노래", 3, 2), ["한·일", "노래"]);
        assert_eq!(parts("하나· 둘", 3, 2), ["하나·", "둘"]);
        assert_eq!(parts("하나 ·", 9, 2), ["하나 ·"]);
        assert_eq!(parts("· 하나", 1, 3), ["·", "하", "나"]);
        assert!(parts("", 9, 2).is_empty());
    }
    /// Names from a Mac, every letter in its parts: as wide and broken at the same places as the whole ones
    #[test]
    fn written_apart() {
        for (apart, whole) in [
            ("\u{1107}\u{1169}\u{11B7}\u{1102}\u{1161}\u{11AF}\u{110B}\u{1174} 01", "봄날의 01"),
            ("i\u{302}i\u{302} o\u{31B}i\u{302}", "îî ơî"),
        ] {
            assert_eq!(crate::fold::compose(apart), whole);
            let letter = |c| if "îơ".contains(c) { 3 } else { letter(c) };
            for width in 0..12 {
                let lines = |s: &str| {
                    wrap(s, &letter, width, 9).into_iter().map(|r| crate::fold::compose(&s[r])).collect::<Vec<_>>()
                };
                assert_eq!(lines(apart), lines(whole), "{whole} in {width}");
                let part = |s: &str| (crate::fold::compose(&s[..fit(s, &letter, width).0]), fit(s, &letter, width).1);
                assert_eq!(part(apart), part(whole), "{whole} in {width}");
            }
        }
        let name = "a\u{1107}\u{1169}\u{11B7}ที่";
        assert_eq!([0, 1, 4, 7, 9, 10, 13, 16, 19].map(|i| start(name, i)), [0, 1, 1, 1, 1, 10, 10, 10, 19]);
    }
    /// No line begins with a vowel or a sign that belongs to the letter before it.
    #[test]
    fn signs_of_other_writings() {
        for (text, width, want) in
            [("สวัสดีชาวโลก", 11, "สวัสดีชาว|โลก"), ("ที่นี่", 2, "ที่|นี่"), ("पागल", 2, "पा|गल"), ("👩🏽‍🚀👩🏽‍🚀", 9, "👩🏽‍🚀|👩🏽‍🚀")]
        {
            assert_eq!(wrapped(text, width, 9), want, "{text:?} in {width}");
        }
        let text = "Internationale · Lied";
        assert_eq!(broken(text, &wrap(text, &letter, 16, 9)), 0);
        assert_eq!(broken(text, &wrap(text, &letter, 12, 9)), 1);
        assert_eq!(broken("夜明けの駅", &wrap("夜明けの駅", &letter, 4, 9)), 0);
    }
    #[test]
    fn marks_at_the_ends_of_lines() {
        let [opening, closing] = [
            "([{<«“‘〈《「『【〔（［｛｢",
            ")]}>»”’,.!?:;…·%、。〉》」』】〕，．！？：；）］｝・％ー々ゝゞヽヾぁぃぅぇぉっゃゅょゎァィゥェォッャュョヮヵヶ｡｣､･ｧｨｩｪｫｬｭｮｯｰ",
        ];
        for c in '\0'..=char::MAX {
            assert_eq!((is_opening(c), is_closing(c)), (opening.contains(c), closing.contains(c)), "{c}");
        }
    }
    #[test]
    fn fitting() {
        for (text, width, want) in [
            ("좋은 날", 7, ("좋은 날", false)),
            ("좋은 날", 6, ("좋은", true)),
            ("좋은 날", 5, ("좋은", true)),
            ("좋은 날", 4, ("좋", true)),
            ("좋은 날", 1, ("", true)),
            ("좋은 날", 0, ("", true)),
            ("좋은   ", 4, ("좋은", false)),
            ("", 0, ("", false)),
            ("봄 (노래)", 5, ("봄", true)),
            ("하나\n둘", 9, ("하나", true)),
            ("ae\u{301}e\u{301}x", 3, ("ae\u{301}", true)),
        ] {
            let (n, cut) = fit(text, &letter, width);
            assert_eq!((&text[..n], cut), want, "{text:?} {width}");
        }
    }
    #[test]
    fn any_text() {
        let odd: Vec<char> = "가나다 夏の「」（）abcd() ,.\n\u{301}ーッ\u{3000}\u{1100}\u{1161}".chars().collect();
        let whole = |s: &str| clusters(s).map(|(c, r)| width_of(c, &s[r], &letter)).sum::<i32>();
        let mut r = Rng::new(10);
        for _ in 0..100_000 {
            let text: String = (0..r.below(20)).map(|_| odd[r.below(odd.len() as u32) as usize]).collect();
            let (width, lines) = (r.below(12) as i32, r.below(6) as usize);
            let got = wrap(&text, &letter, width, lines);
            assert!(got.len() <= lines);
            let mut at = 0;
            for (i, l) in got.iter().enumerate() {
                // Nothing but blanks is lost, nothing comes twice
                assert!(text[at..l.start].chars().all(char::is_whitespace), "{text:?}");
                let s = &text[l.clone()];
                assert_eq!(s, s.trim_matches(is_blank));
                assert!(i + 1 == lines || clusters(s).count() < 2 || whole(s) <= width, "{text:?} {width}");
                at = l.end;
            }
            assert!(lines == 0 || text[at..].trim().is_empty(), "{text:?} {width} {lines}");

            let (n, cut) = fit(&text, &letter, width);
            let dots = if cut { 1 } else { 0 };
            assert!(n == 0 || whole(&text[..n]) + dots <= width);
            assert!(!text[n..].starts_with(is_mark) || n == 0);
        }
    }
}
