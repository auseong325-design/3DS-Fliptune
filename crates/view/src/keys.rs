// SPDX-License-Identifier: MIT
//! The keyboard of the search and of names: the usual one of each language, in the same place in every theme.
#[cfg(test)]
mod names;
mod plans;
use crate::{skin::KeyKind, words::Words};
use alloc::string::String;
use ft_draw::Rect;
use ft_text::{fold, Composer};
use plans::{Plan, KANA, LATIN, LINES, VIETNAMESE_MARKS};

/// What can be typed; long enough for every name somebody looks for
const LONGEST: usize = 40;
const LEFT: f32 = 10.0;
const TOP: f32 = 60.0;
const HIGH: f32 = 34.0;
/// A letter, if there are not more than ten in the row; the row; shift and back
const WIDE: f32 = 30.0;
const ALL: f32 = 300.0;
const SIDE: f32 = 45.0;
/// Two touches on shift within so many milliseconds lock it
const TWICE: u64 = 350;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Counted from the upper left
    Letter(u8),
    Shift,
    Back,
    Language,
    Space,
    Go,
}
/// This key is in the first row: what it writes on a long press stands in its corner.
pub fn top(r: Rect) -> bool {
    r.y == TOP
}
/// Which keys are there at the moment, and what is printed on them
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Face {
    plan: &'static Plan,
    shift: bool,
    /// The line of the Japanese table that is open
    line: u8,
}
impl Face {
    /// QWERTY, as every language has it beside its own
    pub const LATIN: Face = Face { plan: &LATIN, shift: false, line: 0 };

    fn rows(&self) -> impl Iterator<Item = &'static str> {
        let [plain, shifted] = self.plan.keys;
        let first = if self.shift && !shifted.is_empty() { shifted } else { plain };
        let open = if self.plan == &KANA { LINES[self.shift as usize][self.line as usize % 10] } else { "" };
        first.split('/').chain(open.split('/').filter(|r| !r.is_empty()))
    }
    /// What is printed on a letter key and what it writes
    pub fn letter(&self, i: u8) -> &'static str {
        self.find(i).map_or("", |f| f.2)
    }
    /// Row and column of a letter key
    pub fn place(&self, i: u8) -> Option<(usize, usize)> {
        self.find(i).map(|(row, column, _)| (row, column))
    }
    fn find(&self, i: u8) -> Option<(usize, usize, &'static str)> {
        let mut i = i as usize;
        for (n, row) in self.rows().enumerate() {
            match row.char_indices().nth(i) {
                Some((at, c)) => return Some((n, i, &row[at..at + c.len_utf8()])),
                None => i -= row.chars().count(),
            }
        }
        None
    }
    /// What a long press writes: digits on the first row, or letters that have found no key
    pub fn held(&self, k: Key) -> Option<&'static str> {
        let Key::Letter(i) = k else { return None };
        let (at, c) = self.plan.held.char_indices().nth(i as usize)?;
        Some(&self.plan.held[at..at + c.len_utf8()]).filter(|&s| s != " ")
    }
    /// The accent that a key puts on the vowel before it: the Greek one and the five tones of Vietnamese. If there is no such
    /// vowel, the key writes its own letter.
    pub fn mark(&self, i: u8) -> Option<char> {
        Some(match self.letter(i) {
            "΄" => TONOS,
            _ if self.plan != &VIETNAMESE_MARKS => return None,
            "à" | "À" => '\u{300}',
            "á" | "Á" => TONOS,
            "ã" | "Ã" => '\u{303}',
            "ả" | "Ả" => '\u{309}',
            "ạ" | "Ạ" => '\u{323}',
            _ => return None,
        })
    }
    /// A key that opens a line of the Japanese table instead of writing
    pub fn opens(&self, k: Key) -> bool {
        self.plan == &KANA && matches!(k, Key::Letter(0..=9))
    }
    /// The line that is open looks like a key that is held down.
    pub fn open(&self, k: Key) -> bool {
        self.opens(k) && k == Key::Letter(self.line)
    }
    /// Every key with its place on the lower screen. They lie side by side without gaps inside a row.
    pub fn places(&self) -> impl Iterator<Item = (Key, Rect)> {
        let shifts = !self.plan.keys[1].is_empty();
        let mut from = 0;
        let mut beside = 0.0;
        let mut all = [None; 48];
        let mut put = all.iter_mut();
        let mut key = |k, x: f32, row: usize, w: f32| {
            if let Some(p) = put.next() {
                *p = Some((k, Rect::new(x, TOP + row as f32 * HIGH, w, HIGH)));
            }
        };
        for (y, row) in self.rows().enumerate() {
            let n = row.chars().count();
            // the third row lies between shift and back, the fourth between the language and the blank
            let (x, wide) = match y {
                2 => {
                    let sides = if shifts { 2.0 } else { 1.0 };
                    let side = SIDE.min(libm::floorf((ALL - n as f32 * WIDE) / sides)).max(ALL / (n as f32 + sides));
                    let room = ALL - sides * side;
                    let wide = room.min(n as f32 * WIDE);
                    let x = if shifts { LEFT + side + (room - wide) / 2.0 } else { LEFT };
                    (x, wide)
                }
                3 => (LEFT + 60.0, n as f32 * WIDE),
                _ => {
                    let wide = ALL.min(n as f32 * WIDE);
                    (LEFT + (ALL - wide) / 2.0, wide)
                }
            };
            let edge = |i: usize| libm::floorf(x + wide * i as f32 / n as f32);
            (0..n).for_each(|i| key(Key::Letter((from + i) as u8), edge(i), y, edge(i + 1) - edge(i)));
            from += n;
            if y == 2 {
                if shifts {
                    key(Key::Shift, LEFT, 2, SIDE.min(edge(0) - LEFT));
                }
                let side = LEFT + ALL - edge(n);
                key(Key::Back, LEFT + ALL - SIDE.min(side), 2, SIDE.min(side));
            } else if y == 3 {
                beside = wide;
            }
        }
        key(Key::Language, LEFT, 3, 60.0);
        key(Key::Space, LEFT + 60.0 + beside, 3, 165.0 - beside);
        key(Key::Go, LEFT + 225.0, 3, 75.0);
        all.into_iter().flatten()
    }
}
/// One of the two keyboards of a language, for a page that keeps the state of its keys itself. `line`: of the Japanese table
pub fn face(tongue: usize, second: bool, shift: bool, line: u8) -> Face {
    Face { plan: plans::of(tongue)[second as usize], shift, line }
}
/// What stands on a key. The Thai signs above and below a letter are hard to see alone: they have a line where the letter
/// would be, as in a primer.
pub fn cap(letter: &'static str) -> &'static str {
    const SIGNS: [&str; 15] = ["-ั", "-ิ", "-ี", "-ึ", "-ื", "-ุ", "-ู", "-ฺ", "-็", "-่", "-้", "-๊", "-๋", "-์", "-ํ"];
    SIGNS.into_iter().find(|s| s[1..] == *letter).unwrap_or(letter)
}
/// What stands on the key that changes to one of them
pub fn name(tongue: usize, second: bool) -> &'static str {
    plans::of(tongue)[second as usize].name
}
#[derive(Clone, Debug)]
pub struct Keyboard {
    pub text: String,
    /// The language of the screens: its place in `ft_text::tongue::ALL`
    pub tongue: usize,
    /// The second one of its two keyboards is open: the Latin one, or the marks and signs of a Latin one
    pub second: bool,
    shift: bool,
    locked: bool,
    shifted_at: u64,
    line: u8,
    composer: Composer,
    /// So many letters and no more
    pub most: usize,
}
impl Keyboard {
    pub fn new(tongue: usize) -> Self {
        Keyboard {
            tongue,
            second: false,
            most: LONGEST,
            text: String::new(),
            shift: false,
            locked: false,
            shifted_at: 0,
            line: 0,
            composer: Composer::default(),
        }
    }
    pub fn face(&self) -> Face {
        face(self.tongue, self.second, self.shift, self.line)
    }
    pub fn name(&self, k: Key, w: &'static Words) -> &'static str {
        match k {
            Key::Letter(i) => cap(self.face().letter(i)),
            Key::Shift => "⇧",
            Key::Back => "",
            // the one it changes to
            Key::Language => name(self.tongue, !self.second),
            Key::Space => w.space,
            Key::Go => w.show,
        }
    }
    pub fn kind(k: Key) -> KeyKind {
        match k {
            Key::Letter(_) => KeyKind::Letter,
            Key::Shift | Key::Language => KeyKind::Mode,
            Key::Back => KeyKind::Back,
            Key::Space => KeyKind::Space,
            Key::Go => KeyKind::Go,
        }
    }
    /// On for the next letter; on until it is touched again
    pub fn shift(&self) -> (bool, bool) {
        (self.shift, self.locked)
    }
    /// The last syllable is not finished
    pub fn open(&self) -> bool {
        self.composer.open()
    }
    /// A number that is another one as soon as the keys look different
    pub fn look(&self) -> u32 {
        let flags =
            self.shift as u32 | (self.locked as u32) << 1 | (self.second as u32) << 2 | (self.open() as u32) << 3;
        flags | (self.line as u32) << 4 | (self.tongue as u32) << 8
    }
    /// True when the text has changed. `held`: a long press.
    pub fn press(&mut self, k: Key, held: bool, now: u64) -> bool {
        let before = self.text.len();
        let face = self.face();
        match k {
            Key::Shift => {
                let twice = self.shift && now.saturating_sub(self.shifted_at) < TWICE;
                (self.shift, self.locked) = (twice || !self.shift, twice);
                self.shifted_at = now;
                return false;
            }
            Key::Language => {
                self.second = !self.second;
                (self.shift, self.locked) = (false, false);
                self.composer.end();
                return false;
            }
            Key::Letter(i) if face.opens(k) && !held => {
                self.line = i;
                return false;
            }
            Key::Go => return false,
            Key::Back => return self.composer.back(&mut self.text),
            _ if self.text.chars().count() >= self.most => return false,
            Key::Space => {
                // no blank in front, no two in a row
                if self.text.is_empty() || self.text.ends_with(' ') {
                    return false;
                }
                self.composer.other(&mut self.text, ' ');
            }
            Key::Letter(i) => {
                let name = face.held(k).filter(|_| held).unwrap_or(face.letter(i));
                match face.mark(i) {
                    Some(m) if add(&mut self.text, m) => {}
                    Some(TONOS) if name == "΄" => return false,
                    _ => name.chars().for_each(|c| self.composer.key(&mut self.text, c)),
                }
                // the small letters of a Japanese word are not those of its first one: katakana stays
                self.shift = self.locked || self.shift && face.plan == &KANA;
                return true;
            }
        }
        self.text.len() != before
    }
    /// The language of the screens is known: the keyboard of the last time stays, but nobody begins with a page of marks.
    pub fn begin(&mut self, tongue: usize) {
        self.tongue = tongue;
        self.second &= plans::of(tongue)[1] == &LATIN;
    }
    /// The language of the screens has changed.
    pub fn speak(&mut self, tongue: usize) {
        if self.tongue != tongue {
            (self.tongue, self.second, self.shift, self.locked, self.line) = (tongue, false, false, false, 0);
            self.composer.end();
        }
    }
    /// Takes over a text from outside.
    pub fn set(&mut self, text: &str) {
        self.text = text.chars().take(self.most).collect();
        self.composer.end();
    }
}
const TONOS: char = '\u{301}';
/// Puts a mark on the last letter, if that is a vowel that can have it.
pub fn add(text: &mut String, mark: char) -> bool {
    let Some(last) = text.chars().next_back() else { return false };
    if !matches!(fold::fold(last.encode_utf8(&mut [0; 4])).as_str(), "a" | "e" | "i" | "o" | "u" | "y")
        && !('\u{370}'..'\u{400}').contains(&last)
    {
        return false;
    }
    let both = fold::compose(&String::from_iter([last, mark]));
    let whole = both.chars().count() == 1;
    if whole {
        text.pop();
        text.push_str(&both);
    }
    whole
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_text::tongue::{self, by_code};
    /// Touches the keys with these letters; a kana behind the line it is in
    fn touch(b: &mut Keyboard, names: &str) {
        for c in names.chars() {
            let name: &str = Box::leak(String::from(c).into_boxed_str());
            let find = |b: &Keyboard| {
                let face = b.face();
                let is = |&(k, _): &(Key, Rect)| !face.opens(k) && b.name(k, &crate::words::KOREAN) == cap(name);
                let k = face.places().find(is);
                k.map(|k| k.0)
            };
            let k = find(b).unwrap_or_else(|| {
                let line = LINES[b.shift as usize].iter().position(|l| l.contains(c));
                b.press(Key::Letter(line.unwrap_or_else(|| panic!("no key {c}")) as u8), false, 0);
                find(b).unwrap()
            });
            b.press(k, false, 0);
        }
    }
    /// Every keyboard of every language, with shift and each line of the Japanese table
    fn faces() -> impl Iterator<Item = (&'static str, Face)> {
        let of = |t: usize| (0..40).map(move |n| (tongue::ALL[t].code, face(t, n & 1 != 0, n & 2 != 0, n / 4)));
        (0..tongue::ALL.len()).flat_map(of)
    }
    #[test]
    fn keys_fill_the_place_without_gaps_or_overlaps() {
        assert_eq!(Face::LATIN.places().count(), 31);
        assert_eq!(Face::LATIN.places().next(), Some((Key::Letter(0), Rect::new(10.0, 60.0, 30.0, 34.0))));
        for (code, face) in faces() {
            let all: Vec<_> = face.places().collect();
            assert!(all.iter().any(|k| k.0 == Key::Go) && all.iter().any(|k| k.0 == Key::Back), "{code}");
            let letters = all.iter().filter(|k| matches!(k.0, Key::Letter(_))).count();
            for (i, (k, a)) in all.iter().enumerate() {
                assert!(
                    a.w >= 25.0 && a.h >= 34.0 && a.x >= 10.0 && a.x + a.w <= 310.0 && a.y + a.h <= 200.0,
                    "{code} {k:?}"
                );
                assert!(a.x.fract() == 0.0 && a.w.fract() == 0.0, "{code} {k:?} {a:?}");
                for (_, b) in &all[..i] {
                    assert!(crate::kit::both(*a, *b).w * crate::kit::both(*a, *b).h == 0.0, "{code} {k:?}");
                }
                if let Key::Letter(n) = *k {
                    assert!(face.held(*k).is_none() || top(*a), "{code} {n}");
                    assert!(!face.letter(n).is_empty() && (n as usize) < letters, "{code} {n}");
                    // no letter twice
                    assert!(
                        (0..n).all(|m| face.letter(m) != face.letter(n)
                            || face.opens(Key::Letter(m))
                            || face.letter(n) == "Σ"),
                        "{code} {}",
                        face.letter(n)
                    );
                } else {
                    assert_eq!(face.held(*k), None);
                }
            }
            assert_eq!(face.letter(letters as u8), "", "{code}");
            assert!(top(all[0].1) && !top(all[letters - 1].1));
        }
    }
    /// What nobody can write with the own keyboard of a language or on its second page would be missed in every name.
    #[test]
    fn every_letter_of_every_alphabet_has_a_key() {
        for (code, letters) in [
            ("de", "äöüß"),
            ("fr", "àâæçéèêëîïôœùûüÿ"),
            ("es", "áéíñóúü"),
            ("pt-BR", "ãáàâçéêíõóôú"),
            ("it", "àèéìòù"),
            ("nl", "ëéïöü"),
            ("ca", "àçèéíïòóúü·"),
            ("sv", "åäöé"),
            ("fi", "åäöšž"),
            ("da", "æøåé"),
            ("nb", "æøåéèêóòô"),
            ("is", "áðéíóúýþæö"),
            ("pl", "ąćęłńóśźż"),
            ("cs", "áčďéěíňóřšťúůýž"),
            ("sk", "áäčďéíĺľňóôŕšťúýž"),
            ("hu", "áéíóöőúüű"),
            ("ro", "ăâîșț"),
            ("hr", "čćđšž"),
            ("sl", "čšž"),
            ("sq", "çë"),
            ("tr", "çğıiöşüâîû"),
            ("az", "çəğıiöşü"),
            ("uz", "ʻʼ"),
            ("et", "äöõüšž"),
            ("lv", "āčēģīķļņšūž"),
            ("lt", "ąčęėįšųūž"),
            ("eo", "ĉĝĥĵŝŭ"),
            ("vi", "ăâđêôơư"),
            ("ga", "áéíóú"),
            ("cy", "âêîôûŵŷ"),
            ("af", "êëéèôûîï"),
            ("eu", "ñü"),
            ("gl", "ñáéíóúü"),
            ("fil", "ñ"),
            ("ru", "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"),
            ("uk", "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя'"),
            ("be", "абвгдеёжзійклмнопрстуўфхцчшыьэюя'"),
            ("bg", "абвгдежзийклмнопрстуфхцчшщъьюя"),
            ("sr", "абвгдђежзијклљмнњопрстћуфхцчџш"),
            ("mk", "абвгдѓежзѕијклљмнњопрстќуфхцчџш"),
            ("kk", "аәбвгғдеёжзийкқлмнңоөпрстуұүфхһцчшщъыіьэюя"),
            ("mn", "абвгдеёжзийклмноөпрстуүфхцчшщъыьэюя"),
            ("el", "αβγδεζηθικλμνξοπρσςτυφχψω"),
            ("ka", "აბგდევზთიკლმნოპჟრსტუფქღყშჩცძწჭხჯჰ"),
            ("hy", "աբգդեզէըթժիլխծկհձղճմյնշոչպջռսվտրցւփքօֆև"),
            ("th", "กขฃคฆงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรลวศษสหฬอฮะัาำิีึืุูเแโใไๆฯ็่้๊๋์ฤ"),
            ("he", "אבגדהוזחטיכךלמםנןסעפףצץקרשת'"),
            ("ar", "ابتثجحخدذرزسشصضطظعغفقكلمنهويءىةؤئأإآ"),
            ("fa", "ابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهیآ"),
            ("zh-Hant", "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄧㄨㄩㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ"),
            ("ja", "あいうえおかきくけこさしすせそたちつてとなにぬねのはひふへほまみむめもやゆよらりるれろわをんがぎぐげござじずぜぞだぢづでどばびぶべぼぱぴぷぺぽぁぃぅぇぉっゃゅょゔー"),
        ] {
            let t = by_code(code).unwrap();
            let latin = tongue::ALL[t].script == tongue::Script::Latin;
            let written = |c: &str| {
                (0..40).filter(|n| latin || n & 1 == 0).any(|n| {
                    let f = face(t, n & 1 != 0, n & 2 != 0, n / 4);
                    f.places().any(|(k, _)| matches!(k, Key::Letter(i) if f.letter(i) == c) || f.held(k) == Some(c))
                })
            };
            for c in letters.chars() {
                assert!(written(c.encode_utf8(&mut [0; 4])), "{code}: {c}");
            }
            // and all of the Latin ones, somewhere
            for c in "abcdefghijklmnopqrstuvwxyz1234567890".chars() {
                let written = |n: usize| {
                    let f = face(t, n & 1 != 0, false, 0);
                    let c = String::from(c);
                    f.places().any(|(k, _)| matches!(k, Key::Letter(i) if f.letter(i) == c) || f.held(k) == Some(&c))
                };
                assert!(written(0) || written(1), "{code}: {c}");
            }
        }
    }
    #[test]
    fn large_letters_stand_where_the_small_ones_do() {
        for t in 0..tongue::ALL.len() {
            for second in [false, true] {
                let (small, large) = (face(t, second, false, 0), face(t, second, true, 0));
                for i in 0..36 {
                    let (a, b) = (small.letter(i), large.letter(i));
                    let one = a.chars().next().is_some_and(char::is_lowercase) && !a.contains('ʼ');
                    if one && tongue::ALL[t].script != tongue::Script::Georgian {
                        let up: String = match (tongue::ALL[t].code, a) {
                            ("tr" | "az", "i") => "İ".into(),
                            (_, "ß") => "ẞ".into(),
                            _ => a.to_uppercase(),
                        };
                        assert_eq!(b, up, "{}", tongue::ALL[t].code);
                    }
                }
            }
        }
    }
    #[test]
    fn typing() {
        let mut b = Keyboard::new(tongue::KOREAN);
        touch(&mut b, "ㅇㅕㄹㅡㅁ");
        assert_eq!((b.text.as_str(), b.open()), ("여름", true));
        b.press(Key::Space, false, 0);
        assert!(!b.press(Key::Space, false, 0) && !b.open());
        b.press(Key::Shift, false, 1000);
        touch(&mut b, "ㄲㅡㅌ");
        assert_eq!(b.text, "여름 끝");
        assert!(b.press(Key::Back, false, 0));
        assert_eq!(b.text, "여름 끄");
        // locked with two quick touches, off with one more
        b.press(Key::Shift, false, 2000);
        b.press(Key::Shift, false, 2200);
        assert_eq!(b.shift(), (true, true));
        touch(&mut b, "ㅆㅆ");
        b.press(Key::Shift, false, 4000);
        assert_eq!(b.shift(), (false, false));
        b.set("");
        assert!(b.text.is_empty() && !b.press(Key::Back, false, 0) && !b.press(Key::Space, false, 0));
        b.press(Key::Letter(1), true, 0);
        b.press(Key::Language, false, 0);
        touch(&mut b, "at");
        assert_eq!(b.text, "2at");
        (0..90).for_each(|_| assert!(b.press(Key::Letter(3), false, 0) || b.text.len() == LONGEST));
        assert_eq!(b.text.len(), LONGEST);
    }
    fn typed(code: &str, keys: &str) -> String {
        let mut b = Keyboard::new(by_code(code).unwrap());
        for (i, c) in (1u64..).zip(keys.chars()) {
            match c {
                '^' => _ = b.press(Key::Shift, false, i * 1000),
                '>' => _ = b.press(Key::Language, false, 0),
                '<' => _ = b.press(Key::Back, false, 0),
                ' ' => _ = b.press(Key::Space, false, 0),
                c => touch(&mut b, c.encode_utf8(&mut [0; 4])),
            }
        }
        b.text
    }
    #[test]
    fn typing_in_other_languages() {
        for (code, keys, text) in [
            ("ja", "きゃりーぱみゅ", "きゃりーぱみゅ"),
            ("ja", "^サカナ^と", "サカナと"),
            ("vi", "vi>êạ>t na>>m", "viêạt nam"),
            ("vi", "vi>ê>t nha>ạ>c", "viêt nhạc"),
            ("vi", "tho>àả", "thòả"),
            ("el", "και ^Ελλα΄δα", "και Ελλάδα"),
            ("el", "κ΄α΄΄", "κά"),
            ("es", "ca>á", "caá"),
            ("de", "^Ärger", "Ärger"),
            ("tr", "^Işık", "Işık"),
            ("ru", "кино>abc", "киноabc"),
            ("zh-Hant", "ㄓㄡㄐㄧㄝㄌㄨㄣ", "ㄓㄡㄐㄧㄝㄌㄨㄣ"),
            ("en", "ca>é1&", "caé1&"),
        ] {
            assert_eq!(typed(code, keys), text, "{code}");
        }
    }
    #[test]
    fn the_language_of_the_screens_changes() {
        let mut b = Keyboard::new(tongue::KOREAN);
        b.press(Key::Language, false, 0);
        assert!(b.second);
        b.speak(tongue::KOREAN);
        assert!(b.second);
        b.speak(by_code("ru").unwrap());
        assert!(!b.second && b.face().letter(0) == "й");
        // the page of the last time comes back, but nobody begins with marks
        b.second = true;
        b.begin(by_code("ru").unwrap());
        assert!(b.second);
        b.begin(tongue::ENGLISH);
        assert!(!b.second);
    }
}
