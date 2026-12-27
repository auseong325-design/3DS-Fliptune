// SPDX-License-Identifier: MIT
//! Finding while typing: whole letters, first letters (`ㅇㄹ`), and a last syllable that is not finished yet.
//!
//! A name that fits a text also fitted every text on the way there, keystroke by keystroke, so a longer question only has
//! to look through the answers of the shorter one.
use crate::{
    fold::{self, fold},
    hangul::{self, LAST},
    sound::{Begin, Sounds},
};
use alloc::{string::String, vec::Vec};
use core::{ops::Range, str::Chars};

/// Stands before and behind the reading of a name where both are kept together. No name has this letter.
pub const READ: char = '\u{1}';

/// What was typed, ready to be compared with folded names.
/// `ㅇㄹ` finds `여름`; `여르` and `열` find `여름` (its `ㄹ` may still move on); words may come in any order.
/// Blanks in a name may be left out: `벚꽃엔딩` finds `벚꽃 엔딩`, `acdc` finds `AC/DC`.
#[derive(Clone, Debug, Default)]
pub struct Query {
    pub text: String,
    units: Vec<Unit>,
    /// The letters of the units, if there is something to be found by its sound
    letters: Vec<char>,
    sounds: Sounds,
    begin: [Begin; 2],
}
/// One typed letter and what it may stand for.
#[derive(Clone, Debug)]
struct Unit {
    letter: char,
    /// Other letters that fit: the first one, and how many
    from: u32,
    count: u32,
    /// The last consonants of a syllable, if they may also be the beginning of the next syllables
    tail: Vec<char>,
    /// Typed after a blank
    gap: bool,
    /// The last one, still being typed
    open: bool,
}

impl Query {
    pub fn new(typed: &str) -> Self {
        let text = fold(typed);
        // A blank behind it finishes a syllable
        let open = typed.chars().next_back() == text.chars().next_back();
        let letters: Vec<char> = text
            .chars()
            .flat_map(|c| match hangul::halves(c) {
                Some((a, b)) if hangul::is_consonant(c) => [Some(a), Some(b)],
                _ => [Some(c), None],
            })
            .flatten()
            .collect();
        let mut units = Vec::with_capacity(letters.len());
        for (i, &c) in letters.iter().enumerate().filter(|(_, &c)| c != ' ') {
            let next = letters.get(i + 1);
            units.push(Unit::new(c, i > 0 && letters[i - 1] == ' ', open && next.is_none(), next.copied()));
        }
        Query { text, units, ..Query::default() }
    }
    /// Finds Chinese characters by their sound too.
    pub fn with(mut self, sounds: &Sounds) -> Query {
        (self.sounds, self.begin) = sounds.clone().only(&self.text);
        if Sounds::may(&self.text) {
            self.letters = self.units.iter().map(|u| u.letter).collect();
        }
        self
    }
    fn find(&self, units: Range<usize>, name: &str) -> Option<(u8, Range<usize>)> {
        match name.strip_prefix(READ).and_then(|s| s.split_once(READ)) {
            None => self.find_in(units, name),
            Some((read, name)) => {
                [name, read].into_iter().filter_map(|n| self.find_in(units.clone(), n)).min_by_key(|f| f.0)
            }
        }
    }
    fn find_in(&self, units: Range<usize>, name: &str) -> Option<(u8, Range<usize>)> {
        find(&self.units[units.clone()], name)
            .or_else(|| self.sounds.find(&self.begin, self.letters.get(units).filter(|l| !l.is_empty())?, name))
    }
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }
    /// How well a folded name fits; lower is better, `None` not at all. The same name always gets the same number:
    /// 0 the whole name, 1 its beginning, both with exactly these letters; 2 the whole name, 3 its beginning by first letters
    /// or with an unfinished syllable; 4 and 5 the beginning of a word, 6 and 7 inside a word, the exact ones first;
    /// 8 only when blanks are left out. Of several words the worst one counts. An empty question finds nothing.
    /// Of a name with a reading, `READ` reading `READ` name, the better one counts.
    pub fn rank(&self, folded: &str) -> Option<u8> {
        self.rank_any(&[folded])
    }
    /// The same for several names of one thing, such as title, artist and album: every word has to be in one of them.
    pub fn rank_any(&self, folded: &[&str]) -> Option<u8> {
        let best = |units: Range<usize>| {
            folded.iter().filter_map(|name| self.find(units.clone(), name)).map(|(rank, _)| rank).min()
        };
        let (mut worst, mut words) = (0, 0);
        for word in self.words() {
            worst = best(word)?.max(worst);
            words += 1;
        }
        match words {
            0 => None,
            1 => Some(worst),
            _ => best(0..self.units.len()).into_iter().chain([worst.max(1)]).min(),
        }
    }
    /// The part of the name as written that fits, for underlining. Of words that are not side by side the first in the name.
    pub fn place(&self, name: &str) -> Option<Range<usize>> {
        let (folded, ends) = fold::trace(name);
        let found = |units: Range<usize>| self.find(units, &folded).map(|(_, r)| r);
        let r = found(0..self.units.len()).or_else(|| self.words().filter_map(found).min_by_key(|r| r.start))?;
        // The letter that made a byte of the folded name is the first one after which the folded name was longer
        let start = ends.partition_point(|e| e.1 <= r.start).checked_sub(1).map_or(0, |i| ends[i].0);
        let end = ends[ends.partition_point(|e| e.1 < r.end)].0;
        let marks = name[end..].chars().take_while(|&c| fold::is_mark(c)).map(char::len_utf8).sum::<usize>();
        Some(start..end + marks)
    }
    fn words(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let mut from = 0;
        self.units.chunk_by(|_, next| !next.gap).map(move |word| {
            from += word.len();
            from - word.len()..from
        })
    }
}

impl Unit {
    fn new(letter: char, gap: bool, open: bool, next: Option<char>) -> Unit {
        let mut u = Unit { letter, from: letter as u32, count: 1, tail: Vec::new(), gap, open };
        // `ㅗ` and `ㅜ` can still become three other vowels, `ㅡ` one; they lie behind it
        let vowels = |place: u32| match place {
            8 | 13 => 4,
            18 => 2,
            _ => 1,
        };
        if let Some((f, m, l)) = hangul::split(letter) {
            // First letters may follow: `엷` also begins `열번째`
            if l > 0 && (open || next.is_some_and(hangul::is_consonant)) {
                let last = LAST[l as usize];
                u.tail = hangul::halves(last).map_or_else(|| [last].into(), |(a, b)| [a, b].into());
                (u.from, u.count) = (hangul::join(f, m, 0) as u32, 28);
            } else if l == 0 && open {
                u.count = 28 * vowels(m as u32);
            }
        } else if let Some(f) = hangul::FIRST.iter().position(|&f| f == letter) {
            (u.from, u.count) = (hangul::join(f as u8, 0, 0) as u32, 588);
        } else if letter == 'ե' && open {
            // it may still become `և`
            u.from = 'և' as u32;
        } else if hangul::is_vowel(letter) && open {
            u.count = vowels(letter as u32 - 'ㅏ' as u32);
        }
        u
    }
    fn takes(&self, c: char) -> bool {
        c == self.letter || (c as u32).wrapping_sub(self.from) < self.count
    }
    /// Which of the last consonants the syllable `c` leaves for the next ones; `None` when it has others.
    fn left_over(&self, c: char) -> Option<&[char]> {
        let Some(&typed) = self.tail.first() else { return Some(&[]) };
        let last = LAST[hangul::split(c)?.2 as usize];
        let more = || self.open && self.tail.len() == 1 && hangul::halves(last).is_some_and(|(a, _)| a == typed);
        match last {
            '\0' => Some(&self.tail),
            _ if last == typed || more() => Some(&self.tail[1..]),
            _ => None,
        }
    }
}

/// The best place for these letters in a folded name, and its rank. Most names only ever run through the first two lines
/// of the loop.
fn find(units: &[Unit], name: &str) -> Option<(u8, Range<usize>)> {
    let head = units.first()?;
    let mut best: Option<(u8, Range<usize>)> = None;
    let mut rest = name.chars();
    let mut before = ' ';
    while let Some(c) = rest.next() {
        if head.takes(c) {
            if let Some((left, loose, spaced)) = fit(units, c, rest.clone()) {
                let start = name.len() - rest.as_str().len() - c.len_utf8();
                let rank = match (start, left) {
                    (0, 0) => 2 * (loose || spaced) as u8,
                    _ if spaced => 8,
                    (0, _) => 1 + 2 * loose as u8,
                    _ => 4 + 2 * (before != ' ') as u8 + loose as u8,
                };
                if best.as_ref().is_none_or(|b| rank < b.0) {
                    best = Some((rank, start..name.len() - left));
                }
                // Behind the beginning nothing better can come
                if rank <= 4 {
                    break;
                }
            }
        }
        before = c;
    }
    best
}
/// Compares from `c` on, which fits the first unit; `rest` is behind it. Gives how many bytes are left behind, whether
/// letters stand for others, whether blanks differ.
fn fit(units: &[Unit], mut c: char, mut rest: Chars) -> Option<(usize, bool, bool)> {
    let (mut loose, mut spaced) = (false, false);
    let mut next = || {
        let c = rest.next()?;
        if c == ' ' {
            Some((rest.next()?, true))
        } else {
            Some((c, false))
        }
    };
    for (i, u) in units.iter().enumerate() {
        if i > 0 {
            let (letter, gap) = next()?;
            c = letter;
            if !u.takes(c) {
                return None;
            }
            // Between first letters blanks do not count
            spaced |= gap != u.gap && !hangul::is_consonant(u.letter);
        }
        if c != u.letter {
            loose = true;
            for &l in u.left_over(c)? {
                if hangul::first(next()?.0) != Some(l) {
                    return None;
                }
            }
        }
    }
    Some((rest.as_str().len(), loose, spaced))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hangul::keys, Composer};
    use ft_base::Rng;

    const NO: Option<u8> = None;
    /// typed, name, rank, the part that fits
    const TABLE: &[(&str, &str, Option<u8>, &str)] = &[
        // whole letters
        ("여름", "여름", Some(0), "여름"),
        ("여름", "여름밤", Some(1), "여름"),
        ("여름", "그 여름", Some(4), "여름"),
        ("여름", "한여름", Some(6), "여름"),
        ("여름", "여르", NO, ""),
        ("여름", "여른", NO, ""),
        ("여름", "겨울", NO, ""),
        ("밤편지", "밤편지 (Through the Night)", Some(1), "밤편지"),
        ("봄날", "봄날은 간다", Some(1), "봄날"),
        ("날", "봄날", Some(6), "날"),
        ("안녕", "안녕, 안녕", Some(1), "안녕"),
        // the last syllable is not finished
        ("ㅇ", "여름", Some(3), "여"),
        ("여", "여름", Some(1), "여"),
        ("열", "여름", Some(2), "여름"),
        ("여르", "여름", Some(2), "여름"),
        ("열", "열 번째", Some(1), "열"),
        ("열 ", "여름", NO, ""),
        ("열 ", "열 번째", Some(1), "열"),
        ("고", "과", Some(2), "과"),
        ("고", "괜찮아", Some(3), "괜"),
        ("고", "괴물", Some(3), "괴"),
        ("고", "곡", Some(2), "곡"),
        ("고", "구름", NO, ""),
        ("구", "귀로", Some(3), "귀"),
        ("그", "긔", Some(2), "긔"),
        ("과", "고", NO, ""),
        ("각", "갃", Some(2), "갃"),
        ("각", "가구", Some(2), "가구"),
        ("각", "가까이", NO, ""),
        ("각", "간", NO, ""),
        ("갃", "각사", Some(2), "각사"),
        ("갃", "각산", Some(2), "각산"),
        ("갃", "각자", NO, ""),
        ("있", "이쑤시개", Some(3), "이쑤"),
        ("있", "잊지 마", NO, ""),
        ("값", "갑사", Some(2), "갑사"),
        ("봄바", "봄밤", Some(2), "봄밤"),
        ("보바", "봄밤", NO, ""),
        ("벛", "벚꽃 엔딩", NO, ""),
        ("벚꼬", "벚꽃 엔딩", Some(3), "벚꽃"),
        ("아읻", "아이돌", Some(2), "아이돌"),
        // first letters
        ("ㅇㄹ", "여름", Some(2), "여름"),
        ("ㅇㄹ", "여름밤", Some(3), "여름"),
        ("ㅇㄹ", "그 여름", Some(5), "여름"),
        ("ㅇㄹ", "한여름", Some(7), "여름"),
        ("ㅇㄹ", "우리 노래", Some(3), "우리"),
        ("ㅇㄴ", "우리 노래", NO, ""),
        ("ㅇㄹㄴ", "우리 노래", Some(3), "우리 노"),
        ("ㅇㄹㄴㄹ", "우리 노래", Some(2), "우리 노래"),
        ("ㅇㄹ", "오늘의 라디오", Some(7), "의 라"),
        ("ㅇㄴㅇㄹㄷㅇ", "오늘의 라디오", Some(2), "오늘의 라디오"),
        ("ㅂㅈㅎㅈㄴㅂ", "번지 하지 노 발", Some(2), "번지 하지 노 발"),
        ("ㅂㄲㅇㄷ", "벚꽃 엔딩", Some(2), "벚꽃 엔딩"),
        ("ㅂㄱㅇㄷ", "벚꽃 엔딩", NO, ""),
        ("ㄱ", "까만 밤", NO, ""),
        ("ㄲ", "까만 밤", Some(3), "까"),
        ("ㅋㅋ", "ㅋㅋㅋ", Some(1), "ㅋㅋ"),
        ("ㄳ", "감사", Some(2), "감사"),
        ("ㅠ", "ㅠㅠ", Some(1), "ㅠ"),
        ("ㅗ", "ㅘ", Some(2), "ㅘ"),
        ("ㅂㅌㅅㄴㄷ", "방탄소년단 (BTS)", Some(3), "방탄소년단"),
        // both together
        ("봄ㅂ", "봄밤", Some(2), "봄밤"),
        ("봄ㅂ", "봄 밤", Some(2), "봄 밤"),
        ("봄ㅂ", "보물배", Some(2), "보물배"),
        ("ㅂ밤", "봄밤", Some(2), "봄밤"),
        ("엷", "열번째", Some(3), "열번"),
        ("엷ㅉ", "열 번째", Some(2), "열 번째"),
        ("아이ㅇ", "아이유", Some(2), "아이유"),
        ("앙", "아이유", Some(3), "아이"),
        ("보ㅃ", "보빠", Some(2), "보빠"),
        // blanks
        ("벚꽃엔딩", "벚꽃 엔딩", Some(2), "벚꽃 엔딩"),
        ("벚꽃엔딩", "벚꽃 엔딩 (Live)", Some(8), "벚꽃 엔딩"),
        ("벚꽃 엔딩", "벚꽃엔딩", Some(2), "벚꽃엔딩"),
        ("좋은 날", "좋은 날", Some(0), "좋은 날"),
        ("좋은 날", "참 좋은 날", Some(4), "좋은 날"),
        ("좋은 날", "좋은날에", Some(6), "좋은날"),
        ("벚꽃ㅇㄷ", "벚꽃 엔딩", Some(2), "벚꽃 엔딩"),
        ("열", "여 름", Some(2), "여 름"),
        // several words
        ("밤 봄", "봄 그리고 밤", Some(4), "봄"),
        ("아이유 밤편지", "밤편지 - 아이유", Some(4), "밤편지"),
        ("ㅂㅍㅈ 아이유", "밤편지 - 아이유", Some(2), "밤편지 - 아이유"),
        ("아이유 ㅂㅍㅈ", "밤편지 - 아이유", Some(4), "밤편지"),
        ("아이유 라일락", "밤편지 - 아이유", NO, "아이유"),
        ("봄 봄", "봄", Some(1), "봄"),
        ("love me", "Love Me Like You Do", Some(1), "Love Me"),
        ("me love", "Love Me Like You Do", Some(4), "Love"),
        // Latin, digits, marks
        ("beat", "The Beatles", Some(4), "Beat"),
        ("BEATLES", "The Beatles", Some(4), "Beatles"),
        ("eat", "The Beatles", Some(6), "eat"),
        ("beyonce", "Beyoncé", Some(0), "Beyoncé"),
        ("beyonce", "Beyonce\u{301}!", Some(0), "Beyonce\u{301}"),
        ("Björk", "Bjork", Some(0), "Bjork"),
        ("ros", "Sigur Rós", Some(4), "Rós"),
        ("strasse", "Straße 7", Some(1), "Straße"),
        ("stras", "Straße 7", Some(1), "Straß"),
        ("acdc", "AC/DC", Some(2), "AC/DC"),
        ("rem", "R.E.M.", Some(2), "R.E.M"),
        ("dont", "Don’t Stop Me Now", Some(8), "Don’t"),
        ("asap", "A$AP Rocky", Some(1), "A$AP"),
        ("2집", "2집", Some(0), "2집"),
        ("2", "Track 12", Some(6), "2"),
        ("12", "Track 12", Some(4), "12"),
        ("1989", "１９８９", Some(0), "１９８９"),
        ("feat.", "Song (feat. IU)", Some(4), "feat"),
        ("abc", "ab", NO, ""),
        ("a", "", NO, ""),
        ("", "abc", NO, ""),
        ("!?", "abc!?", NO, ""),
        // Japanese and Chinese
        ("さかな", "サカナクション", Some(1), "サカナ"),
        ("サカナクション", "ｻｶﾅｸｼｮﾝ", Some(0), "ｻｶﾅｸｼｮﾝ"),
        ("がらす", "ｶﾞﾗｽ", Some(0), "ｶﾞﾗｽ"),
        ("がらす", "ｶﾞﾗｽﾞ", NO, ""),
        ("がらず", "ｶﾞﾗｽﾞ", Some(0), "ｶﾞﾗｽﾞ"),
        ("が", "ｶﾞﾗｽﾞ", Some(1), "ｶﾞ"),
        ("宇多田", "宇多田ヒカル", Some(1), "宇多田"),
        ("ひかる", "宇多田 ヒカル", Some(4), "ヒカル"),
        ("杰伦", "周杰伦", Some(6), "杰伦"),
        // written apart, as on a Mac
        ("봄", "\u{1107}\u{1169}\u{11b7}\u{1102}\u{1161}\u{11af}", Some(1), "\u{1107}\u{1169}\u{11b7}"),
        ("ㄴ", "\u{1107}\u{1169}\u{11b7}\u{1102}\u{1161}\u{11af}", Some(7), "\u{1102}\u{1161}\u{11af}"),
    ];

    #[test]
    fn table() {
        let wrong: Vec<String> = TABLE
            .iter()
            .filter_map(|&(typed, name, rank, part)| {
                let q = Query::new(typed);
                let got = (q.rank(&fold(name)), q.place(name).map_or("", |r| &name[r]));
                (got != (rank, part)).then(|| format!("{typed:?} in {name:?}: {got:?}, not {:?}", (rank, part)))
            })
            .collect();
        assert!(wrong.is_empty(), "{} of {}\n{}", wrong.len(), TABLE.len(), wrong.join("\n"));
    }
    #[test]
    fn several_names() {
        let song = ["밤편지", "아이유", "palette"];
        let rank = |typed| Query::new(typed).rank_any(&song);
        assert_eq!(rank("아이유 밤편지"), Some(1));
        assert_eq!(rank("ㅇㅇㅇ ㅂㅍ"), Some(3));
        assert_eq!(rank("아이유"), Some(0));
        assert_eq!(rank("pal 유"), Some(6));
        assert_eq!(rank("아이유 라일락"), None);
        assert_eq!(rank(""), None);
        assert!(Query::new(" .,").is_empty() && !Query::new("ㄱ").is_empty());
    }

    /// Names made of few letters, so that much of it fits by chance.
    fn name(r: &mut Rng, max: u32) -> String {
        const LETTERS: [char; 22] = [
            '가', '각', '갃', '고', '과', '곽', '사', '살', '삵', '르', '를', '의', '으', '까', '갂', '있', 'a', 'b',
            '1', ' ', ' ', '밤',
        ];
        (0..r.below(max)).map(|_| LETTERS[r.below(LETTERS.len() as u32) as usize]).collect()
    }
    /// The slow way: keystrokes against syllables, each of them whole or only its first letter.
    fn may_fit(strokes: &[char], name: &[char]) -> bool {
        let Some((&c, rest)) = name.split_first() else { return strokes.is_empty() };
        let whole = keys(&String::from(c));
        whole.starts_with(strokes)
            || strokes.strip_prefix(&whole[..]).is_some_and(|s| may_fit(s, rest))
            || strokes[0] == whole[0] && !hangul::is_vowel(strokes[1]) && may_fit(&strokes[1..], rest)
    }
    #[test]
    fn every_step_on_the_way_fits() {
        let mut r = Rng::new(6);
        for _ in 0..30_000 {
            let name = fold(&name(&mut r, 9));
            let letters: Vec<char> = name.chars().collect();
            let from = r.below(letters.len() as u32) as usize;
            let part: String = letters[from.min(letters.len())..].iter().collect();
            let (mut typed, mut composer) = (String::new(), Composer::new());
            for k in keys(&part) {
                composer.key(&mut typed, k);
                let q = Query::new(&typed);
                assert!(q.is_empty() || q.rank(&name).is_some(), "{typed:?} in {name:?}");
            }
        }
    }
    #[test]
    fn longer_questions_find_less() {
        const KEYS: [char; 14] = ['ㄱ', 'ㄱ', 'ㅅ', 'ㅏ', 'ㅏ', 'ㅗ', 'ㅇ', 'ㄹ', 'ㅡ', 'ㅣ', 'ㅂ', 'ㅁ', ' ', 'a'];
        let mut r = Rng::new(7);
        let mut hits = 0;
        for _ in 0..200_000 {
            let name = name(&mut r, 9);
            let folded = fold(&name);
            let bare: Vec<char> = folded.chars().filter(|&c| c != ' ').collect();
            let (mut typed, mut composer) = (String::new(), Composer::new());
            let mut fitted = true;
            for _ in 0..r.below(8) {
                composer.key(&mut typed, KEYS[r.below(14) as usize]);
                let q = Query::new(&typed);
                let rank = q.rank(&folded);
                if q.is_empty() {
                    continue;
                }
                assert!(fitted || rank.is_none(), "{typed:?} in {name:?}");
                fitted = rank.is_some();
                let place = q.place(&name);
                assert!(!fitted || place.is_some());
                let strokes = keys(&q.text);
                if !q.text.contains(' ') {
                    let slow = (0..bare.len()).any(|i| may_fit(&strokes, &bare[i..]));
                    assert!(slow || !fitted, "{typed:?} in {name:?}");
                    if let Some(p) = place {
                        assert!(q.rank(&fold(&name[p])).is_some_and(|r| r % 2 == 0), "{typed:?} in {name:?}");
                        hits += 1;
                    }
                }
            }
        }
        assert!(hits > 40_000, "{hits}");
    }
    #[test]
    fn any_letters() {
        let mut r = Rng::new(8);
        let mut any = |n| -> String {
            (0..r.below(n))
                .filter_map(|_| {
                    let (from, count) =
                        [(0, 0x300), (0x1100, 0x100), (0x3040, 0x150), (0xAC00, 0x2C00), (0, 0x11_0000)]
                            [r.below(5) as usize];
                    char::from_u32(from + r.below(count))
                })
                .collect()
        };
        for _ in 0..100_000 {
            let (q, name) = (Query::new(&any(4)), any(12));
            let rank = q.rank(&fold(&name));
            let place = q.place(&name);
            assert!(rank.is_none() || place.is_some());
            place.map(|r| &name[r]);
            q.rank(&name);
        }
    }
}
