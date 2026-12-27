// SPDX-License-Identifier: MIT
//! What names of files, folders and albums tell when nothing better is written anywhere.
use crate::mark;
use crate::sort::Groups;
use crate::table::push;
use alloc::{string::String, vec::Vec};
use core::ops::Range;
use ft_base::Res;

/// What the name of a file says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Guess {
    pub disc: u8,
    pub track: u16,
    pub artist: Range<usize>,
    pub title: Range<usize>,
    /// Lines stand for blanks
    pub lines: bool,
}
/// `1-03 Someone - Song` → disc 1, track 3, `Someone`, `Song`; `Someone - Record - 03. Song` too. Without the ending of
/// the file. `numbered`: the files of this folder are called `01 Song`, `02 Song`…, so a number and a blank are enough.
/// `tail`: what `tail` has found in this folder
pub fn guess(name: &str, numbered: bool, tail: &str) -> Guess {
    let mut g = Guess::default();
    let all = trim(name, 0..name.strip_suffix(tail).unwrap_or(name).len());
    let Range { start: mut at, end } = without_copy(name, without_page(name, all));
    if let Some((disc, track, len)) = number(&name[at..end], numbered) {
        (g.disc, g.track) = (disc, track);
        // An untagged rip may consist entirely of “001 Track”, “002 Track”, …
        // Keep the only part that distinguishes those songs, including leading zeroes.
        if !name[at + len..end].eq_ignore_ascii_case("Track") {
            at += len;
        }
    }
    g.title = trim(name, at..end);
    for line in [" - ", " \u{2013} ", " \u{2014} ", "_-_"] {
        let Range { start, end } = g.title;
        let Some(i) = name[start..end].find(line) else { continue };
        let (artist, mut title) = (trim(name, start..start + i), trim(name, start + i + line.len()..end));
        if artist.is_empty() || title.is_empty() {
            continue;
        }
        let mut from = title.start;
        while g.track == 0 {
            let two = name[from..end].bytes().take(2).all(|b| b.is_ascii_digit());
            if let Some((disc, track, len)) = number(&name[from..end], false).filter(|n| two || n.0 > 0) {
                (g.disc, g.track, title.start) = (disc, track, from + len);
            }
            let Some(next) = name[from..end].find(line) else { break };
            from += next + line.len();
        }
        (g.artist, g.title) = (artist, title);
        break;
    }
    // `some-body_a-song`: two marks, so they do not mean the same
    let s = &name[g.title.clone()];
    if let Some((artist, title)) = s.split_once('_').filter(|_| g.artist.is_empty() && !s.contains(' ')) {
        let words = |s: &str| !s.contains('_') && s.contains('-') && s.split('-').any(|w| w.chars().count() > 3);
        if words(artist) && words(title) {
            let Range { start, end } = g.title;
            (g.artist, g.title, g.lines) = (start..start + artist.len(), end - title.len()..end, true);
        }
    }
    g
}
/// What the names of a folder end with because a program has written it there, `_new` say: at least three names that have
/// blanks of their own end with the same `_word`.
pub fn tail<'a>(names: impl Iterator<Item = &'a str>) -> Res<&'a str> {
    let (mut groups, mut all) = (Groups::default(), Vec::<(u16, &str)>::new());
    for name in names {
        for (at, _) in name.rmatch_indices('_').take(3) {
            let (front, tail) = name.split_at(at);
            if front.trim().contains(' ') && !tail.contains(' ') && (3..40).contains(&tail.len()) {
                let (n, new) = groups.of(mark(tail))?;
                if new {
                    push(&mut all, (0, tail))?;
                }
                all[n as usize].0 += 1;
            }
        }
    }
    let best = all.into_iter().filter(|t| t.0 >= 3).max_by_key(|t| (t.0, t.1.len()));
    Ok(best.map_or("", |t| t.1))
}
/// A name without any blank, with blanks for what stands in their place: `Some_Song`, `an-old-song`. `None`: it is right as
/// it is. `a-ha`, `Ob-La-Di` and `T-R-O-U-B-L-E` are. `sure`: lines do stand for blanks.
pub fn spaced(name: &str, sure: bool) -> Option<String> {
    let count = |c| name.bytes().filter(|&b| b == c).count();
    let (low, lines) = (count(b'_'), count(b'-'));
    let word = || name.split(['-', '_']).any(|w| w.chars().count() > 3);
    let lines = sure || lines > low && low + lines > 2 && word();
    if low == 0 && !lines || name.contains(' ') {
        return None;
    }
    let mut out = String::with_capacity(name.len());
    for word in name.split(|c| c == '_' || c == '-' && lines).filter(|w| !w.is_empty()) {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    (!out.is_empty()).then_some(out)
}

/// The page that a song was taken from is not a part of its name: `page.com - Song`, `[page.com] Song`, `Song (page.com)`.
/// Neither is the number it has on YouTube: `Song [dQw4w9WgXcQ]`.
pub fn without_page(name: &str, r: Range<usize>) -> Range<usize> {
    const OPEN: [char; 2] = ['[', '('];
    const CLOSE: [char; 2] = [']', ')'];
    let (mut from, mut end) = (r.start, r.end);
    if name[r.clone()].contains('.') {
        let s = &name[from..end];
        let inside = s.strip_prefix(OPEN).unwrap_or(s);
        let rest = &inside[page(inside)..];
        let rest = match rest.strip_prefix(CLOSE) {
            Some(rest) if inside.len() < s.len() => rest,
            _ if inside.len() == s.len() && rest.trim_start().starts_with(['-', '_']) => rest,
            _ => s,
        };
        let rest = if rest.len() < s.len() { rest.trim_start_matches([' ', '-', '_']) } else { s };
        if !rest.is_empty() {
            from = end - rest.len();
        }
        let s = &name[from..end];
        if let Some(at) = s.rfind([' ', '_', '[', '(']) {
            let (front, word) = (&s[..at], s[at + 1..].trim_end_matches(CLOSE));
            let apart = !s[at..].starts_with(' ') || front.ends_with('-');
            let front = front.trim_end_matches([' ', '-', '_', '[', '(']);
            if apart && !front.is_empty() && is_page(word) {
                end = from + front.len();
            }
        }
    }
    let s = &name[from..end];
    let id = s.len().checked_sub(14).and_then(|at| s.get(at..)).and_then(|s| s.strip_prefix(" [")?.strip_suffix(']'));
    if id.is_some_and(is_random) {
        end -= 14;
    }
    trim(name, from..end)
}
/// Is it nothing but the address of a page?
pub fn is_page(s: &str) -> bool {
    !s.is_empty() && page(s) == s.len()
}
/// How long the address of a page is that `s` begins with.
fn page(s: &str) -> usize {
    const LAST: [&str; 9] = ["com", "net", "org", "info", "biz", "ru", "kr", "cc", "club"];
    let n = s.bytes().take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')).count();
    for (dot, _) in s[..n].match_indices('.') {
        let word = s[dot + 1..n].split(['.', '-']).next().unwrap_or("");
        let end = dot + 1 + word.len();
        if dot > 1 && !s[end..n].starts_with('.') && LAST.iter().any(|l| l.eq_ignore_ascii_case(word)) {
            return end;
        }
    }
    0
}
/// Eleven letters, digits and lines that no word looks like
fn is_random(s: &str) -> bool {
    let kind = |b: u8| match b {
        b'a'..=b'z' => 1,
        b'A'..=b'Z' => 2,
        b'0'..=b'9' => 3,
        b'-' | b'_' => 4,
        _ => 0,
    };
    s.bytes().all(|b| kind(b) > 0) && s.as_bytes().windows(2).filter(|w| kind(w[0]) != kind(w[1])).count() > 3
}
/// `Song - Copy`, `Song - 복사본 (2)`, as Windows calls them
fn without_copy(name: &str, r: Range<usize>) -> Range<usize> {
    let s = &name[r.clone()];
    let plain = s.strip_suffix(')').and_then(|s| s.trim_end_matches(|c: char| c.is_ascii_digit()).strip_suffix(" ("));
    let left = [" - 복사본", " - Copy", " - コピー", " - 副本"].iter().find_map(|c| plain.unwrap_or(s).strip_suffix(c));
    r.start..r.start + left.unwrap_or(s).len()
}
/// Those who have made a record together, or nobody knows who: no artist of that name has ever sung.
pub fn is_various(artist: &str) -> bool {
    const THEY: [&str; 9] = [
        "various artists",
        "various",
        "various artist",
        "v.a.",
        "va",
        "v/a",
        "여러 아티스트",
        "여러 음악가",
        "ヴァリアス・アーティスト",
    ];
    THEY.iter().any(|t| t.eq_ignore_ascii_case(artist.trim()))
}

/// Do the files of a folder begin with `01 `? Nobody writes titles with a zero in front.
pub fn is_numbered(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() > 3 && b[0] == b'0' && b[1].is_ascii_digit() && b[2] == b' ' && b[3] != b'-'
}

fn trim(s: &str, r: Range<usize>) -> Range<usize> {
    let part = &s[r.clone()];
    let from = r.start + part.len() - part.trim_start().len();
    from..from + part.trim().len()
}
fn digits(s: &str) -> (u16, usize) {
    let n = s.bytes().take(4).take_while(u8::is_ascii_digit).count();
    (s[..n].parse().unwrap_or(0), n)
}
/// Disc, track, and how many bytes they take together with what separates them from the title.
fn number(s: &str, numbered: bool) -> Option<(u8, u16, usize)> {
    let (mut disc, (mut track, mut n)) = (0, digits(s));
    if !(1..=3).contains(&n) {
        return None;
    }
    if n == 1 && s[1..].starts_with(['-', '.']) {
        let (t, m) = digits(&s[2..]);
        if m == 2 {
            (disc, track, n) = (track as u8, t, m + 2);
        }
    }
    let rest = &s[n..];
    let zero = disc > 0 || n > 1 && s.starts_with('0');
    let mark = rest.trim_start().chars().next()?;
    let len = match mark {
        '_' if rest.starts_with("_-_") => 3,
        '.' | ')' | '_' | '-' | '\u{2013}' | '\u{2014}' => rest.len() - rest.trim_start().len() + mark.len_utf8(),
        _ if rest.starts_with(' ') && (zero || numbered) => 1,
        _ => return None,
    };
    let title = &rest[len..];
    // `3.5` and `50-50` are no tracks
    let ok =
        !title.trim().is_empty() && (zero || rest.starts_with(' ') || !title.starts_with(|c: char| c.is_ascii_digit()));
    ok.then(|| (disc, track, n + len + title.len() - title.trim_start().len()))
}

/// `Songs (Disc 2)`, `Songs CD2`, `CD 2` → 2, and how much of the name is left without it.
pub fn disc(name: &str) -> Option<(usize, u8)> {
    let s = name.trim_end().trim_end_matches([')', ']']);
    let n = s.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (word, number) = s.split_at(s.len() - n);
    let number = number.parse().ok().filter(|n| (1..100).contains(n))?;
    let word = word.trim_end_matches([' ', '.', '#', '_', '-']);
    let len = ["disc", "disk", "cd"].iter().find(|w| {
        word.len() >= w.len() && word.as_bytes()[word.len() - w.len()..].eq_ignore_ascii_case(w.as_bytes())
    })?;
    let left = &word[..word.len() - len.len()];
    if left.ends_with(char::is_alphanumeric) {
        return None;
    }
    let left = left.trim_end_matches([' ', '(', '[', '-', '_', ',', ':', '\u{2013}']);
    Some((left.len(), number))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn all(name: &str, numbered: bool) -> (u8, u16, &str, &str) {
        let g = guess(name, numbered, "");
        (g.disc, g.track, &name[g.artist], &name[g.title])
    }
    #[test]
    fn songs_without_tags() {
        for (name, want) in [
            ("001 Track", (0, 1, "", "001 Track")),
            ("002 TRACK", (0, 2, "", "002 TRACK")),
            ("02. Track three", (0, 2, "", "Track three")),
            ("03 - 여름", (0, 3, "", "여름")),
            ("03. 여름", (0, 3, "", "여름")),
            ("3.여름", (0, 3, "", "여름")),
            ("1-03 여름", (1, 3, "", "여름")),
            ("2.11 Song", (2, 11, "", "Song")),
            ("03 Song", (0, 3, "", "Song")),
            ("03_Song", (0, 3, "", "Song")),
            ("12) Song", (0, 12, "", "Song")),
            ("007 - Song", (0, 7, "", "Song")),
            ("03 - 아이유 - 팔레트", (0, 3, "아이유", "팔레트")),
            ("아이유 - 팔레트 (feat. G-DRAGON)", (0, 0, "아이유", "팔레트 (feat. G-DRAGON)")),
            ("Björk \u{2013} Jóga", (0, 0, "Björk", "Jóga")),
            ("001 아이유 - 밤편지", (0, 1, "아이유", "밤편지")),
            // the number behind the artist, and the record between them
            ("하나 - 02. 바람", (0, 2, "하나", "바람")),
            ("Someone - 12 - Song", (0, 12, "Someone", "Song")),
            ("Someone - Record - 03. Song - Live", (0, 3, "Someone", "Song - Live")),
            ("Someone - Record - 1-03 Song", (1, 3, "Someone", "Song")),
            ("Someone - 5. Symphony", (0, 0, "Someone", "5. Symphony")),
            ("Someone - 21 Questions", (0, 0, "Someone", "21 Questions")),
            ("Someone - 1979 - Song", (0, 0, "Someone", "1979 - Song")),
            ("some-body_an-old-song", (0, 0, "some-body", "an-old-song")),
            ("03_some-body_an-old-song", (0, 3, "some-body", "an-old-song")),
            ("Some_Song-Live", (0, 0, "", "Some_Song-Live")),
            ("an-old-song_128kbps", (0, 0, "", "an-old-song_128kbps")),
            // where it was taken from, and that it was copied
            ("page.net--Some-Song", (0, 0, "", "Some-Song")),
            ("[www.page.co.kr] 03. 여름", (0, 3, "", "여름")),
            ("page.com_Someone - Song", (0, 0, "Someone", "Song")),
            ("Someone - Song (page.ru)", (0, 0, "Someone", "Song")),
            ("Song_page.com", (0, 0, "", "Song")),
            ("Someone - Song - www.page.com", (0, 0, "Someone", "Song")),
            ("Someone - Song [dQw4w9WgXcQ]", (0, 0, "Someone", "Song")),
            ("Song [Instruments]", (0, 0, "", "Song [Instruments]")),
            ("Page.com Blues", (0, 0, "", "Page.com Blues")),
            ("page.com", (0, 0, "", "page.com")),
            ("[page.com]", (0, 0, "", "[page.com]")),
            ("will.i.am - Song", (0, 0, "will.i.am", "Song")),
            ("여름 - 복사본", (0, 0, "", "여름")),
            ("03 Song - Copy (2)", (0, 3, "", "Song")),
            // these are titles
            ("99 Luftballons", (0, 0, "", "99 Luftballons")),
            ("7 rings", (0, 0, "", "7 rings")),
            ("24시간이 모자라", (0, 0, "", "24시간이 모자라")),
            ("1999", (0, 0, "", "1999")),
            ("1979 - Live", (0, 0, "1979", "Live")),
            ("50-50", (0, 0, "", "50-50")),
            ("3.5", (0, 0, "", "3.5")),
            ("03", (0, 0, "", "03")),
            ("03 - ", (0, 0, "", "03 -")),
            (" - x", (0, 0, "", "- x")),
            ("a-ha", (0, 0, "", "a-ha")),
            ("", (0, 0, "", "")),
            ("  ", (0, 0, "", "")),
        ] {
            assert_eq!(all(name, false), want, "{name}");
        }
        assert_eq!(all("10 Song", true), (0, 10, "", "Song"));
        assert_eq!(
            (is_numbered("01 a"), is_numbered("01 - a"), is_numbered("10 a"), is_numbered("0")),
            (true, false, false, false)
        );
    }
    #[test]
    fn what_a_program_has_written_behind_them() {
        let find = |names: &[&str]| tail(names.iter().copied()).unwrap().to_string();
        assert_eq!(
            find(&["01. 봄_new_try", "02. 여름_new_try", "가을_new_try", "Red Sky_new_try", "Red Sky"]),
            "_new_try"
        );
        assert_eq!(find(&["01. 봄_new", "02. 여름_new", "03. 가을"]), "");
        // here the lines are the blanks
        assert_eq!(find(&["red_sky_live", "blue_sky_live", "green_sky_live"]), "");
        assert_eq!(find(&["A b_1", "A b_2", "A b_3", "_x y_", "x _"]), "");
        let g = guess("02. 여름_new_try", false, "_new_try");
        assert_eq!((g.track, &"02. 여름_new_try"[g.title]), (2, "여름"));
        assert_eq!(guess("_new", false, "_new").title, 0..0);
    }
    #[test]
    fn blanks() {
        for (name, want) in [
            ("Some_Song", Some("Some Song")),
            ("Some_Song-Live_Version", Some("Some Song-Live Version")),
            ("an-old-song-1-vx", Some("an old song 1 vx")),
            ("some-body_red-sky", Some("some body red sky")),
            ("__봄__여름_", Some("봄 여름")),
            ("Some Song_2", None),
            ("a-ha", None),
            ("Ob-La-Di-Ob-La-Da", None),
            ("T-R-O-U-B-L-E", None),
            ("Red-Sky-Live", None),
            ("Red-Sky", None),
            ("_", None),
            ("", None),
        ] {
            assert_eq!(spaced(name, false).as_deref(), want, "{name}");
        }
    }
    #[test]
    fn discs() {
        for (name, want) in [
            ("Songs (Disc 2)", Some(("Songs", 2))),
            ("Songs [CD2]", Some(("Songs", 2))),
            ("Songs - disc 10", Some(("Songs", 10))),
            ("Songs CD 1", Some(("Songs", 1))),
            ("노래(CD1)", Some(("노래", 1))),
            ("CD1", Some(("", 1))),
            ("Disc.03", Some(("", 3))),
            ("Songs", None),
            ("Songs 2", None),
            ("ABCD1", None),
            ("Songs (Disc)", None),
            ("CD 0", None),
            ("CD 2026", None),
            ("2", None),
            ("", None),
        ] {
            assert_eq!(disc(name).map(|(n, d)| (&name[..n], d)), want, "{name}");
        }
    }
    #[test]
    fn anything_at_all() {
        let mut r = ft_base::Rng::new(9);
        let some: Vec<char> = "0123 .-_)([]–cdCDisk가é.com".chars().collect();
        for _ in 0..200_000 {
            let s: String = (0..r.below(12)).map(|_| some[r.below(some.len() as u32) as usize]).collect();
            let g = guess(&s, r.below(2) == 0, ["", "_a"][r.below(2) as usize]);
            assert!(spaced(&s, false).is_none_or(|s| !s.is_empty()));
            let (_, _) = (&s[g.artist], &s[g.title]);
            if let Some((n, _)) = disc(&s) {
                let _ = &s[..n];
            }
        }
    }
}
