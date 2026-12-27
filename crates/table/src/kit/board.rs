// SPDX-License-Identifier: GPL-3.0-only
//! The keys of an organiser: letters in the places of the keyboard of the search, or twelve keys as on a telephone
use super::{Did, Editor, Hand, Noise, Pen, Press, Sound};
use crate::art::table as art;
use alloc::vec::Vec;
use ft_draw::{Align, Font, Nine, Rect, Rgba, Sprite};
use ft_view::{input::Phase, keys, scene::Moment, Input, Intent};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Letters,
    /// Twelve large keys and four beside them: ㅣ · ㅡ, consonants by pressing again
    Phone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum K {
    /// In the order of `keys::Key::Letter`; on the telephone the twelve from the upper left
    Letter(u8),
    Shift,
    Back,
    Language,
    Signs,
    Space,
    Enter,
}
/// Signs in the places of the Latin letters, and more of them with shift
const SIGNS: [&str; 2] = ["1234567890-/:;()~@\".,?!'&%", "[]{}#*+=_\\<>|^°·…“”☆♪♡→※×₩"];
/// On a long press: what is printed small on the second row; the first one has its own, see `keys::Face::held`
const LONG: &str = "-/:()~!?.";
const KOREAN: [&str; 11] = ["ㅣ", "·", "ㅡ", "ㄱㅋㄲ", "ㄴㄹ", "ㄷㅌㄸ", "ㅂㅍㅃ", "ㅅㅎㅆ", "ㅈㅊㅉ", ".,?!", "ㅇㅁ"];
const ENGLISH: [&str; 11] = [".,?!'", "abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz", "", "-/:@"];
const FIGURES: [&str; 11] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".,:-/", "0"];
/// Strokes of a vowel (1 ㅣ, 2 the point, 3 ㅡ) and what they make
const VOWELS: [(&str, &str); 24] = [
    ("1", "ㅣ"),
    ("12", "ㅏ"),
    ("122", "ㅑ"),
    ("21", "ㅓ"),
    ("221", "ㅕ"),
    ("23", "ㅗ"),
    ("223", "ㅛ"),
    ("3", "ㅡ"),
    ("32", "ㅜ"),
    ("322", "ㅠ"),
    ("121", "ㅐ"),
    ("1221", "ㅒ"),
    ("211", "ㅔ"),
    ("2211", "ㅖ"),
    ("231", "ㅚ"),
    ("2312", "ㅘ"),
    ("23121", "ㅙ"),
    ("321", "ㅟ"),
    ("31", "ㅢ"),
    ("3221", "ㅝ"),
    ("32211", "ㅞ"),
    ("2", "·"),
    ("22", "··"),
    ("222", "·"),
];
/// A key pressed again within so many milliseconds gives its next letter.
const AGAIN: u32 = 900;
/// Two touches on shift within so many milliseconds lock it.
const TWICE: u64 = 350;
/// Back repeats after half a second, so many milliseconds apart.
const REPEAT: u32 = 70;

/// What the hand types goes into an `Editor`.
pub struct Board {
    pub kind: Kind,
    tongue: usize,
    /// The second one of its keyboards: see `ft_view::keys`
    second: bool,
    /// The line of the Japanese table that is open
    line: u8,
    signs: bool,
    shift: bool,
    locked: bool,
    shifted_at: u64,
    press: Press<K>,
    /// Milliseconds since back was pressed and since it took something the last time
    held: u32,
    /// The key pressed last, how often, and how many milliseconds it still waits
    tap: Option<(u8, usize, u32)>,
    /// Strokes of the vowel that is being made, a figure for each
    vowel: u32,
    /// The cursor and the changes of the text as the keys left them
    left: (usize, u32),
}
impl Board {
    pub fn new(tongue: usize) -> Board {
        Board {
            kind: Kind::Letters,
            tongue,
            second: false,
            line: 0,
            signs: false,
            shift: false,
            locked: false,
            shifted_at: 0,
            press: Press::default(),
            held: 0,
            tap: None,
            vowel: 0,
            left: (0, 0),
        }
    }
    /// The keys of the telephone write Korean.
    fn korean(&self) -> bool {
        self.tongue == ft_text::tongue::KOREAN && !self.second
    }
    fn face(&self) -> keys::Face {
        if self.signs {
            keys::Face::LATIN
        } else {
            keys::face(self.tongue, self.second, self.shift, self.line)
        }
    }
    /// What it covers of the lower screen
    pub fn plate(&self) -> Rect {
        match self.kind {
            Kind::Letters => Rect::new(3.0, 55.0, 314.0, 146.0),
            Kind::Phone => Rect::new(0.0, 38.0, 320.0, 166.0),
        }
    }
    /// Same keycaps for a page that points to them with the cross.
    pub(crate) fn places(&self) -> Vec<Rect> {
        self.keys().into_iter().map(|(_, r)| r).collect()
    }
    fn keys(&self) -> Vec<(K, Rect)> {
        match self.kind {
            Kind::Letters => {
                // letters beside the blank stand behind the signs here
                let mut beside = 0.0;
                let same = self.face().places().map(move |(k, r)| match k {
                    keys::Key::Letter(i) if r.y > 160.0 => {
                        beside += r.w;
                        (K::Letter(i), r.moved(36.0, 0.0))
                    }
                    keys::Key::Letter(i) => (K::Letter(i), r),
                    keys::Key::Shift => (K::Shift, r),
                    keys::Key::Back => (K::Back, r),
                    keys::Key::Go => (K::Enter, r),
                    keys::Key::Language => (K::Language, Rect { w: 48.0, ..r }),
                    keys::Key::Space => (K::Space, Rect { x: 106.0 + beside, w: 129.0 - beside, ..r }),
                });
                same.chain([(K::Signs, Rect::new(58.0, 162.0, 48.0, 34.0))]).collect()
            }
            Kind::Phone => {
                let at = |i: u8| Rect::new(4.0 + (i % 4) as f32 * 78.0, 41.0 + (i / 4) as f32 * 40.0, 78.0, 40.0);
                let key = |i: u8| match (i % 4, i / 4) {
                    (3, 0) => K::Back,
                    (3, 1) => K::Signs,
                    (3, 2) => K::Language,
                    (3, _) => K::Enter,
                    (2, 3) => K::Space,
                    (0, 3) if !self.korean() && !self.signs => K::Shift,
                    (x, y) => K::Letter(y * 3 + x),
                };
                (0..16).map(|i| (key(i), at(i))).collect()
            }
        }
    }
    /// True when keys have to be drawn again. Whether the text has changed is known by `Editor::changes`.
    pub fn step(
        &mut self,
        m: &Moment,
        i: &Input,
        hand: &Hand,
        noise: &mut Noise,
        out: &mut Vec<Intent>,
        e: &mut Editor,
    ) -> bool {
        let shift = self.shift;
        // somebody else has moved the cursor or changed the text: what the keys have begun there is over
        if self.left != (e.at(), e.changes()) {
            self.rest();
        }
        match &mut self.tap {
            Some(t) if t.2 > i.dt => t.2 -= i.dt,
            Some(_) => self.rest(),
            None => {}
        }
        let all = self.keys();
        let did = self.press.step(&hand.finger, |(x, y)| all.iter().find(|k| k.1.has(x, y)).map(|k| k.0));
        match did {
            Did::Nothing => {}
            Did::Down(k) => {
                noise.make_at(m, i, out, Sound::Key, hand.finger.at.0, if k == K::Space { 1.0 } else { 0.8 });
                if k == K::Back {
                    self.held = 0;
                    self.type_(k, false, i.now, e);
                }
            }
            Did::Long(k) => {
                if matches!(k, K::Letter(_)) {
                    self.type_(k, true, i.now, e);
                }
            }
            Did::Tap(k) => {
                if k != K::Back {
                    self.type_(k, false, i.now, e);
                }
            }
        }
        if self.press.held() == Some(K::Back) && hand.finger.phase == Phase::Held {
            self.held += i.dt;
            if self.held >= super::LONG + REPEAT {
                self.held -= REPEAT;
                e.back();
            }
        }
        self.left = (e.at(), e.changes());
        self.press.moves(m.dt) || did != Did::Nothing || shift != self.shift
    }
    /// Instead of `step` while a note lies over the keys: what was pressed comes up again.
    pub fn moves(&mut self, dt: f32) -> bool {
        self.press.moves(dt)
    }
    /// The hand has gone elsewhere: the next touch of a key is a new letter.
    pub fn rest(&mut self) {
        if self.tap.take().is_some() {
            self.shift = self.locked;
        }
        self.vowel = 0;
    }
    fn type_(&mut self, k: K, long: bool, now: u64, e: &mut Editor) {
        if self.kind == Kind::Phone {
            if let K::Letter(n) = k {
                return self.call(n, long, e);
            }
            // a point that has not become a vowel goes
            if matches!(self.vowel, 2 | 22) && k != K::Back {
                e.key_again("");
            }
        }
        self.rest();
        match k {
            K::Letter(n) => {
                let face = self.face();
                if !long && !self.signs && face.opens(keys::Key::Letter(n)) {
                    self.line = n;
                    return;
                }
                let sign = self.sign(n).or_else(|| self.above(n).filter(|_| long));
                match sign {
                    Some(c) => e.insert(c.encode_utf8(&mut [0; 4])),
                    None => self.letter(n, e),
                };
                self.shift = self.locked || self.shift && self.face().opens(keys::Key::Letter(0));
            }
            K::Shift => {
                let twice = self.shift && now.saturating_sub(self.shifted_at) < TWICE;
                (self.shift, self.locked, self.shifted_at) = (twice || !self.shift, twice, now);
            }
            K::Back => _ = e.back(),
            K::Language | K::Signs => {
                (self.shift, self.locked) = (false, false);
                if k == K::Signs {
                    self.signs = !self.signs;
                } else if !core::mem::take(&mut self.signs) {
                    self.second = !self.second;
                }
            }
            K::Space => _ = e.insert(" "),
            K::Enter => _ = e.enter(),
        }
    }
    fn sign(&self, n: u8) -> Option<char> {
        SIGNS[self.shift as usize].chars().nth(n as usize).filter(|_| self.signs)
    }
    /// What is printed small on a letter key
    fn above(&self, n: u8) -> Option<char> {
        let face = self.face();
        match face.place(n)? {
            (0, _) => face.held(keys::Key::Letter(n)).and_then(|s| s.chars().next()),
            (1, column) => LONG.chars().nth(column),
            _ => None,
        }
    }
    /// A key that writes its letter, or puts its accent on the one before the cursor
    fn letter(&self, n: u8, e: &mut Editor) -> bool {
        let face = self.face();
        if let Some(mark) = face.mark(n) {
            let mut last: alloc::string::String = e.text()[..e.at()].chars().next_back().into_iter().collect();
            if keys::add(&mut last, mark) {
                return e.back() && e.insert(&last);
            }
        }
        e.key(face.letter(n))
    }
    fn table(&self) -> &'static [&'static str; 11] {
        match (self.signs, self.korean()) {
            (true, _) => &FIGURES,
            (_, true) => &KOREAN,
            _ => &ENGLISH,
        }
    }
    /// A key of the telephone
    fn call(&mut self, n: u8, long: bool, e: &mut Editor) {
        let stroke = self.korean() && !self.signs && !long && n < 3;
        if matches!(self.vowel, 2 | 22) && !stroke {
            e.key_again("");
        }
        if long {
            self.rest();
            e.insert(if n == 10 { "0" } else { FIGURES[n as usize % 11] }.get(..1).unwrap_or(""));
            return;
        }
        let letters = self.table()[n as usize % 11];
        if stroke {
            // one stroke more of the vowel, or the first one of the next
            let more = self.vowel * 10 + n as u32 + 1;
            let made = |v: u32| VOWELS.iter().find(|s| s.0.parse() == Ok(v)).map(|s| s.1);
            (_, self.vowel) = match made(more).filter(|_| self.vowel > 0) {
                // three points are one again
                Some(v) => (e.key_again(v), if more == 222 { 2 } else { more }),
                None => (e.key(made(n as u32 + 1).unwrap_or("")), n as u32 + 1),
            };
            self.tap = None;
            return;
        }
        self.vowel = 0;
        let count = letters.chars().count().max(1);
        let times = self.tap.filter(|t| t.0 == n && count > 1).map_or(0, |t| (t.1 + 1) % count);
        if self.tap.is_some_and(|t| t.0 != n) {
            self.rest();
        }
        let c = letters.chars().nth(times).unwrap_or(' ');
        let c = if self.shift { c.to_ascii_uppercase() } else { c };
        let mut one = [0; 4];
        let c: &str = c.encode_utf8(&mut one);
        if self.tap.is_some_and(|t| t.0 == n && count > 1) {
            e.key_again(c);
        } else {
            e.key(c);
        }
        self.tap = Some((n, times, if count > 1 { AGAIN } else { 1 }));
    }
    pub fn draw(&self, p: &mut Pen) {
        let plate = self.plate();
        super::shadow(p, plate, 3.0);
        p.l.nine(&art::PLATE, plate, Rgba::WHITE, 0.0);
        let all = self.keys();
        let face = self.face();
        let latched = |k: K| match k {
            K::Shift => self.shift,
            K::Signs => self.signs,
            K::Letter(n) => self.kind == Kind::Letters && !self.signs && face.open(keys::Key::Letter(n)),
            _ => false,
        };
        for &(k, at) in &all {
            let down = self.press.feel(k).down || latched(k);
            let picture: &Nine = match (matches!(k, K::Letter(_)), down) {
                (true, false) => &art::KEY,
                (true, true) => &art::KEY_DOWN,
                (false, false) => &art::KEY_B,
                (false, true) => &art::KEY_B_DOWN,
            };
            p.l.nine(picture, at, Rgba::WHITE, 0.0);
        }
        for (k, at) in all {
            let down = self.press.feel(k).down || latched(k);
            self.print(p, k, at.moved(0.0, down as u8 as f32), if down { PRINT.fade(0.85) } else { PRINT });
        }
    }
    fn print(&self, p: &mut Pen, k: K, at: Rect, c: Rgba) {
        let sign: Option<&Sprite> = match k {
            K::Back => Some(&art::SIGN_BACK),
            K::Shift if self.shift => Some(&art::SIGN_SHIFTED),
            K::Shift => Some(&art::SIGN_SHIFT),
            K::Enter => Some(&art::SIGN_ENTER),
            K::Space => Some(&art::SIGN_SPACE),
            _ => None,
        };
        if let Some(s) = sign {
            let (w, h) = s.size();
            let (x, y) = at.middle();
            let y = if k == K::Space { y + 3.0 } else { y };
            p.l.sprite(s, libm::floorf(x - w / 2.0), libm::floorf(y - h / 2.0), c, 0.0);
            if k == K::Shift && self.locked {
                p.l.rect(Rect::new(libm::floorf(x - 5.0), libm::floorf(y + h / 2.0 + 2.0), 11.0, 1.0), c, 0.0);
            }
            return;
        }
        let mut one = [0; 4];
        match k {
            K::Letter(1) if self.kind == Kind::Phone && self.korean() && !self.signs => {
                // the point of the vowels, larger than any font has it
                let (x, y) = at.middle();
                let (x, y) = (libm::floorf(x), libm::floorf(y));
                p.l.rect(Rect::new(x - 1.0, y - 2.0, 2.0, 4.0), c, 0.0);
                p.l.rect(Rect::new(x - 2.0, y - 1.0, 1.0, 2.0), c, 0.0);
                p.l.rect(Rect::new(x + 1.0, y - 1.0, 1.0, 2.0), c, 0.0);
            }
            K::Letter(n) if self.kind == Kind::Phone => {
                let name = self.table()[n as usize % 11];
                let name = if self.korean() && !self.signs && (3..9).contains(&n) {
                    name.get(..6).unwrap_or(name)
                } else {
                    name
                };
                if self.shift {
                    p.t.label(p.l, Font::Title, at, Align::Middle, c, &name.to_ascii_uppercase());
                } else {
                    p.t.label(p.l, Font::Title, at, Align::Middle, c, name);
                }
            }
            K::Letter(n) => {
                let name = match self.sign(n) {
                    Some(c) => c.encode_utf8(&mut one),
                    None => keys::cap(self.face().letter(n)),
                };
                let second = self.above(n).filter(|_| !self.signs);
                // beside a second print the first one makes room
                let place = if second.is_some() { at.moved(-2.0, 4.0) } else { at };
                p.t.label(p.l, Font::Title, place, Align::Middle, c, name);
                if let Some(s) = second {
                    let corner = Rect::new(at.x + at.w - 13.0, at.y + 3.0, 11.0, 11.0);
                    p.t.label(p.l, Font::Small, corner, Align::Middle, SECOND, s.encode_utf8(&mut [0; 4]));
                }
            }
            K::Signs => {
                let name = if self.kind == Kind::Phone { "123" } else { "1?#" };
                p.t.label(p.l, Font::Body, at, Align::Middle, c, name);
            }
            // the one it changes to
            _ => {
                let name = keys::name(self.tongue, self.second == self.signs);
                p.t.label(p.l, Font::Body, at, Align::Middle, c, name);
            }
        }
    }
}
#[cfg(test)]
impl Board {
    /// For hands in a test: the middle of the key that writes this letter now, or that has this name
    pub(crate) fn key_of(&self, what: &str) -> Option<(f32, f32)> {
        let writes = |k: K| match k {
            K::Letter(n) if self.kind == Kind::Phone => self.table()[n as usize % 11].contains(what),
            K::Letter(n) => match self.sign(n) {
                Some(c) => what.chars().eq([c]),
                None => self.face().letter(n) == what,
            },
            k => alloc::format!("{k:?}") == what,
        };
        self.keys().into_iter().find(|k| writes(k.0)).map(|k| k.1.middle())
    }
}
/// What is printed on the keys, and the second print in their corners
const PRINT: Rgba = Rgba::hex(0xF6F2E6);
const SECOND: Rgba = Rgba::hex(0xE0A25C);

#[cfg(test)]
mod tests {
    use super::*;

    /// Presses keys by what is printed on them; `_` is a pause.
    fn call(b: &mut Board, e: &mut Editor, keys: &str) {
        for c in keys.chars() {
            match c {
                '_' => b.rest(),
                '<' => b.type_(K::Back, false, 0, e),
                ' ' => b.type_(K::Space, false, 0, e),
                '^' => b.type_(K::Shift, false, 9999, e),
                c => {
                    let n = b.table().iter().position(|t| t.contains(c)).unwrap();
                    b.type_(K::Letter(n as u8), false, 0, e);
                }
            }
        }
        b.left = (e.at(), e.changes());
    }
    fn phone(korean: bool, keys: &str) -> alloc::string::String {
        let mut b = Board { kind: Kind::Phone, ..Board::new(!korean as usize) };
        let mut e = Editor::new(1000);
        call(&mut b, &mut e, keys);
        e.text().into()
    }
    #[test]
    fn a_telephone_writes_korean() {
        assert_eq!(phone(true, "ㅇㅣ··ㄴㄴㅡㅇㅇ"), "야름");
        assert_eq!(phone(true, "ㅇ··ㅣㄴㄴㅡㅇㅇ ㄱㄱㄱㅡㄷㄷ"), "여름 끝");
        assert_eq!(phone(true, "ㅇㅡ·ㄴㅇㅡㅣ"), "운의");
        assert_eq!(phone(true, "ㄱ·ㅡㅣ·ㄴㅇㅡ··ㅣㄴㄴ"), "관월");
        assert_eq!(phone(true, "ㅅ·ㅡㅣ·ㅣ ㅇㅡ··ㅣㅣ"), "쇄 웨");
        // the same key after a pause is the same letter again
        assert_eq!(phone(true, "ㄱㅣ·ㄱ_ㄱㅣ·"), "각가");
        assert_eq!(phone(true, "ㅎㅎㅣ·ㅎㅎ"), "핳");
        // round again, and a vowel that begins anew
        assert_eq!(phone(true, "ㄱㄱㄱㄱㅣㅣ"), "기ㅣ");
        // a point that came to nothing
        assert_eq!(phone(true, "ㄱ·ㄴ"), "ㄱㄴ");
        assert_eq!(phone(true, "ㄱ··· ㅣ"), "ㄱ ㅣ");
        assert_eq!(phone(true, "ㄱㅣ·<<"), "");
        assert_eq!(phone(true, ".."), ",");
    }
    /// Pressed for half a second
    fn hold(b: &mut Board, e: &mut Editor, n: u8) {
        b.type_(K::Letter(n), true, 0, e);
    }
    #[test]
    fn long_presses_give_what_is_printed_small() {
        let (mut b, mut e) = (Board::new(1), Editor::new(100));
        (0..20).for_each(|n| hold(&mut b, &mut e, n));
        assert_eq!(e.text(), "1234567890-/:()~!?.z");
        // among the signs there is no second print
        (b.signs, e) = (true, Editor::new(100));
        (0..26).for_each(|n| hold(&mut b, &mut e, n));
        assert_eq!(e.text(), SIGNS[0]);
        // on the telephone a figure, and a point that came to nothing goes
        let (mut b, mut e) = (Board { kind: Kind::Phone, ..Board::new(0) }, Editor::new(100));
        call(&mut b, &mut e, "ㄱ·");
        hold(&mut b, &mut e, 4);
        assert_eq!(e.text(), "ㄱ5");
    }
    /// Everything that a step needs, without a pen
    fn step(b: &mut Board, e: &mut Editor, dt: u32) -> bool {
        let demo = ft_view::demo::Demo::new();
        let m = Moment { model: &demo, dt: dt as f32 / 1000.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let i = Input { dt, ..Input::default() };
        b.step(&m, &i, &Hand::default(), &mut Noise::default(), &mut Vec::new(), e)
    }
    #[test]
    fn the_hand_goes_elsewhere() {
        let (mut b, mut e) = (Board { kind: Kind::Phone, ..Board::new(0) }, Editor::new(100));
        // taken back: the next stroke is the first one of a vowel
        step(&mut b, &mut e, 16);
        call(&mut b, &mut e, "ㄱㅣ");
        step(&mut b, &mut e, 16);
        while e.undo() {}
        step(&mut b, &mut e, 16);
        call(&mut b, &mut e, "·");
        assert_eq!(e.text(), "·");
        // the cursor was moved: the same key begins a letter of its own
        e.set("");
        step(&mut b, &mut e, 16);
        call(&mut b, &mut e, "ㄱ");
        step(&mut b, &mut e, 16);
        e.go(super::super::Way::First, false);
        step(&mut b, &mut e, 16);
        call(&mut b, &mut e, "ㄱ");
        assert_eq!(e.text(), "ㄱㄱ");
    }
    #[test]
    fn shift_comes_up_by_itself() {
        let (mut b, mut e) = (Board { kind: Kind::Phone, ..Board::new(1) }, Editor::new(100));
        call(&mut b, &mut e, "^a");
        assert!(b.shift && !step(&mut b, &mut e, 100), "it stays while the same key may be pressed again");
        assert!(step(&mut b, &mut e, AGAIN) && !b.shift, "that has to be drawn");
        assert!(!step(&mut b, &mut e, 100));
    }
    #[test]
    fn a_telephone_writes_english() {
        assert_eq!(phone(false, "aabdee"), "cf");
        assert_eq!(phone(false, "^ghi_ghij"), "Iij");
    }
    #[test]
    fn keys_lie_side_by_side() {
        for kind in [Kind::Letters, Kind::Phone] {
            let b = Board { kind, ..Board::new(0) };
            let all = b.keys();
            for (i, (k, a)) in all.iter().enumerate() {
                assert!(a.w >= 30.0 && a.h >= 34.0 && b.plate().has(a.x, a.y) && a.y + a.h <= 204.0, "{k:?}");
                for (_, o) in &all[..i] {
                    let apart = a.x + a.w <= o.x || o.x + o.w <= a.x || a.y + a.h <= o.y || o.y + o.h <= a.y;
                    assert!(apart, "{k:?}");
                }
            }
        }
    }
}
