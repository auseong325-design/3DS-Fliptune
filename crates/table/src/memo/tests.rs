// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use alloc::vec;
use ft_base::{
    files::{Mem, Moody, Mortal},
    rng::Rng,
};
use ft_drawer::store::{self, Place};

const PAPER: (f32, f32) = (214.0, 28.0);
const DATE: (f32, f32) = (90.0, 28.0);

fn blank() -> Hands<Pad> {
    Hands::new(Pad::default())
}
fn opened(card: &dyn Files, path: &str) -> Hands<Pad> {
    let mut h = blank();
    h.page.given(Given::File(path.into()));
    h.wait(card, 600);
    h
}
fn write(h: &mut Hands<Pad>, card: &dyn Files, s: &str) {
    h.wait(card, 32);
    h.page.writer.as_mut().unwrap().editor.insert(s);
    h.wait(card, 64);
}
fn text(h: &Hands<Pad>) -> &str {
    h.page.writer.as_ref().unwrap().editor.text()
}
fn close(h: &mut Hands<Pad>, card: &dyn Files) {
    h.press(card, Keys::B);
    h.wait(card, 400);
    assert!(h.page.back() && !h.page.unsaved());
}
/// The line of the note with choices that does this
fn choose(h: &mut Hands<Pad>, card: &dyn Files, a: Act) {
    h.press(card, Keys::Y);
    h.wait(card, 300);
    let (sheet, acts, _) = h.page.sheet.as_ref().unwrap();
    let n = acts.iter().position(|x| *x == a).unwrap();
    assert!(!sheet.choices[n].off, "{a:?}");
    let lines = (0..n).filter(|i| !sheet.choices[*i].off).count();
    (0..lines).for_each(|_| h.press(card, Keys::DOWN));
    h.press(card, Keys::A);
    h.wait(card, 300);
}
fn notes(card: &Mem) -> Vec<Note> {
    let mut all = vec![];
    for m in store::months(card).unwrap_or_default() {
        all.extend(store::list(card, &m).unwrap());
    }
    all
}
#[test]
fn a_note_from_beginning_to_end() {
    let card = Mem::new();
    let mut h = blank();
    // somebody who only looks leaves nothing behind
    h.wait(&card, 5000);
    close(&mut h, &card);
    assert!(card.paths().is_empty(), "{:?}", card.paths());

    let mut h = blank();
    write(&mut h, &card, "우유\n");
    h.tap(&card, DATE);
    close(&mut h, &card);
    let all = notes(&card);
    assert_eq!((all.len(), all[0].kind), (1, Kind::Memo));
    // the song that played belongs to it
    assert!(!all[0].song.title.is_empty() && all[0].at.is_some());
    let path = all[0].path();
    let written = String::from_utf8(card.read(&path, 999).unwrap()).unwrap();
    assert!(written.starts_with("우유\n12월 ") && written.contains(':'), "{written}");

    let mut h = opened(&card, &path);
    assert_eq!(text(&h), written);
    assert!(!h.page.unsaved());
    write(&mut h, &card, "!");
    choose(&mut h, &card, Act::Throw);
    h.wait(&card, 300);
    assert!(text(&h).is_empty() && notes(&card).iter().all(|n| n.trash()), "{:?}", card.paths());
    close(&mut h, &card);
}
#[test]
fn a_new_sheet_after_a_full_one() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "one");
    choose(&mut h, &card, Act::New);
    h.wait(&card, 300);
    assert!(text(&h).is_empty());
    write(&mut h, &card, "two");
    close(&mut h, &card);
    assert_eq!(notes(&card).len(), 2);
}
#[test]
fn a_new_note_that_was_rubbed_out_is_none() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "one");
    choose(&mut h, &card, Act::Undo);
    h.press(&card, Keys::B);
    h.wait(&card, 100);
    close(&mut h, &card);
    assert!(card.paths().is_empty());
}
#[test]
fn a_file_keeps_its_letters_and_its_line_ends() {
    let card = Mem::new();
    // Cp949, as Windows wrote it for years
    let old = b"\xBE\xC8\xB3\xE7\xC7\xCF\xBC\xBC\xBF\xE4\r\n".to_vec();
    card.put("/books/a.txt", old.clone());
    let mut h = opened(&card, "/books/a.txt");
    assert_eq!(text(&h), "안녕하세요\n");
    write(&mut h, &card, "가");
    close(&mut h, &card);
    assert_eq!(card.read("/books/a.txt", 99).unwrap(), [&b"\xB0\xA1"[..], &old].concat());
    assert_eq!(h.page.answer(), Given::File("/books/a.txt".into()));
    let bin = card.paths().into_iter().find(|p| p.contains("Trash/") && p.ends_with(".txt")).unwrap();
    assert_eq!(card.read(&bin, 99).unwrap(), old);

    let mut h = opened(&card, "/books/a.txt");
    write(&mut h, &card, "😀");
    h.wait(&card, 4000);
    assert_eq!(h.page.said.map(|s| s.0 .1), Some("Saved as UTF-8"));
    close(&mut h, &card);
    assert_eq!(card.read("/books/a.txt", 99).unwrap(), "😀가안녕하세요\r\n".as_bytes());
}
#[test]
fn what_cannot_be_corrected_is_said_at_once() {
    let card = Mem::new();
    card.put("/long.txt", vec![b'a'; texts::LIMIT + 1]);
    card.put("/good.txt", b"abc".to_vec());
    card.put("/no.txt", b"PK\x03\x04\0\0\0".to_vec());
    assert!(matches!(opened(&card, "/long.txt").page.state, State::Shut(Error::TooBig, _)));
    assert!(matches!(opened(&card, "/no.txt").page.state, State::Shut(Error::Bad(_), _)));
    assert!(matches!(opened(&card, "/gone.txt").page.state, State::Shut(..)));
    let locked = Moody { card, fails: |c: &str, _: &str| !matches!(c, "open" | "list" | "size") };
    let mut h = opened(&locked, "/good.txt");
    assert!(matches!(h.page.state, State::Shut(WRITTEN, _)));
    h.press(&locked, Keys::B);
    assert!(h.page.back());
}
#[test]
fn as_long_as_it_may_be() {
    let card = Mem::new();
    card.put("/long.txt", vec![b'a'; texts::LIMIT]);
    let mut h = opened(&card, "/long.txt");
    assert_eq!(text(&h).len(), texts::LIMIT);
    h.tap(&card, (285.0, 188.0));
    h.press(&card, Keys::B);
    h.press(&card, Keys::X);
    h.press(&card, Keys::A);
    assert_eq!(text(&h).len(), texts::LIMIT);
}
#[test]
fn a_photograph_comes_and_goes() {
    let card = Mem::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/desk/drawer/3ds/Fliptune/Drawer/2026-08/0830-2022.png");
    card.put("/DCIM/a.png", std::fs::read(dir).unwrap());
    let mut h = blank();
    write(&mut h, &card, "with");
    choose(&mut h, &card, Act::Photo);
    assert!(matches!(h.page.wants(), Some(Want::Picture)));
    h.page.given(Given::File("/DCIM/a.png".into()));
    h.wait(&card, 1500);
    close(&mut h, &card);
    let n = notes(&card).remove(0);
    let photo = format!("{}/{}", n.place.root(), n.second().unwrap());
    assert!(card.read(&photo, 1 << 20).unwrap().starts_with(&[0xFF, 0xD8]));

    let mut h = opened(&card, &n.path());
    assert!(h.page.has_photo);
    choose(&mut h, &card, Act::Photo);
    assert!(!h.page.has_photo);
    close(&mut h, &card);
    assert!(card.size(&photo).is_err());
    // it was not lost
    let kinds: Vec<_> = notes(&card).iter().map(|n| n.kind).collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    // nobody chose one
    let mut h = opened(&card, &n.path());
    choose(&mut h, &card, Act::Photo);
    h.page.given(Given::Nothing);
    h.wait(&card, 100);
    assert_eq!(text(&h), "with");
}
#[test]
fn undo_goes_back_to_the_very_beginning() {
    let card = Mem::new();
    card.put("/a.txt", b"begin".to_vec());
    let mut h = opened(&card, "/a.txt");
    for i in 0..60 {
        write(&mut h, &card, &format!("{i}\n"));
        h.wait(&card, 1200);
    }
    let e = &mut h.page.writer.as_mut().unwrap().editor;
    while e.undo() {}
    assert_eq!(e.text(), "begin");
}
/// The pen of somebody whose hand trembles still ticks a box, and does not mark anything.
#[test]
fn a_trembling_pen_ticks() {
    let card = Mem::new();
    card.put("/a.txt", b"[ ] milk\n[ ] eggs\n".to_vec());
    let mut h = opened(&card, "/a.txt");
    let mut r = Rng::new(7);
    for _ in 0..30 {
        let before = text(&h).starts_with("[x]");
        for _ in 0..9 {
            let mut near = || r.below(5) as f32 - 2.0;
            let p = (25.0 + near(), 15.0 + near());
            h.frame(&card, Some(p), Keys(0));
        }
        h.wait(&card, 400);
        assert!(text(&h).starts_with("[x]") != before);
        assert!(h.page.writer.as_ref().unwrap().editor.marked().is_none());
    }
}
#[test]
fn a_full_card_is_said_and_nothing_is_lost() {
    let card = Moody { card: Mem::new(), fails: |c: &str, _: &str| c == "write" || c == "append" };
    let mut h = blank();
    write(&mut h, &card, "one");
    h.wait(&card, 4000);
    assert!(h.page.keep.failed().is_some() && h.page.unsaved());
    h.press(&card, Keys::B);
    h.wait(&card, 300);
    h.press(&card, Keys::B);
    h.wait(&card, 300);
    assert!(h.page.back(), "the second time it goes");
    h.wait(&card.card, 4000);
    assert_eq!(notes(&card.card).len(), 1);
}
#[test]
fn a_cut_leaves_the_old_note_or_the_new_one() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "old");
    close(&mut h, &card);
    let path = notes(&card).remove(0).path();
    for bytes in (0..2600).step_by(37) {
        let copy = Mem::new();
        card.paths().into_iter().for_each(|p| copy.put(&p, card.read(&p, 1 << 20).unwrap_or_default()));
        let m = Mortal::new(copy, bytes);
        let mut h = opened(&m, &path);
        write(&mut h, &m, " and new");
        h.wait(&m, 4000);
        store::settle(&m.card).unwrap();
        let now = m.card.read(&path, 99).unwrap();
        assert!(now == b"old" || now == b"old and new", "{bytes}: {:?}", String::from_utf8_lossy(&now));
    }
}
#[test]
fn five_thousand_things_at_random() {
    let card = Mem::new();
    card.put("/a.txt", "가나다 [ ] abc\n[x] done\n\n".repeat(30).into_bytes());
    let photo =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/desk/drawer/3ds/Fliptune/Drawer/2026-08/0830-2022.png");
    card.put("/a.png", std::fs::read(photo).unwrap());
    let mut r = Rng::new(3207);
    let keys = [Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::B];
    let mut h = opened(&card, "/a.txt");
    for n in 0..5000 {
        match r.below(8) {
            0..=2 => {
                let leave = r.below(6) == 0;
                let k = keys[r.below(7 + leave as u32) as usize];
                (0..1 + r.below(3)).for_each(|_| h.frame(&card, None, k));
            }
            3..=5 => {
                let p = (r.below(320) as f32, r.below(206) as f32);
                (0..1 + r.below(4)).for_each(|_| h.frame(&card, Some(p), Keys(0)));
            }
            6 => {
                let mut p = (r.below(320) as f32, r.below(206) as f32);
                for _ in 0..r.below(12) {
                    p = (p.0 + r.below(31) as f32 - 15.0, p.1 + r.below(31) as f32 - 15.0);
                    h.frame(&card, Some(p), Keys(0));
                }
            }
            _ => h.wait(&card, r.below(300)),
        }
        h.frame(&card, None, Keys(0));
        match h.page.wants() {
            Some(Want::Picture) => {
                h.page.given(if r.below(2) == 0 { Given::File("/a.png".into()) } else { Given::Nothing })
            }
            Some(Want::Page(page::QR, Given::Text(t))) => assert!(!t.is_empty()),
            None => {}
            _ => panic!("a wish that nobody knows"),
        }
        if h.page.back() || n % 700 == 699 {
            h.wait(&card, 4000);
            assert!(!h.page.unsaved());
            let mut out = vec![];
            h.page.leave(&mut out);
            h = if r.below(2) == 0 { blank() } else { opened(&card, "/a.txt") };
        }
    }
}
#[test]
fn the_paper_is_remembered() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "x");
    h.tap(&card, PAPER);
    assert!(h.page.down);
    choose(&mut h, &card, Act::Paper);
    assert_eq!(h.demo.kept.last().map(|k| (k.0, k.1.clone())), Some((page::NOTE, vec![1, 0])));
}
#[test]
fn a_note_of_the_other_edition_is_corrected_on_a_copy() {
    let ours = Mem::new();
    let mut h = blank();
    write(&mut h, &ours, "우유");
    close(&mut h, &ours);
    // the same files as the DSi edition keeps them
    let card = Mem::new();
    for p in ours.paths() {
        card.put(&p.replacen(Place::Ctr.root(), Place::Dsi.root(), 1), ours.read(&p, 1 << 20).unwrap());
    }
    let before: Vec<_> = card.paths().iter().map(|p| (p.clone(), card.read(p, 1 << 20).unwrap())).collect();
    let all = notes(&card);
    assert_eq!((all.len(), all[0].place), (1, Place::Dsi), "{:?}", card.paths());
    let mut h = opened(&card, &all[0].path());
    write(&mut h, &card, "빵 ");
    close(&mut h, &card);
    for (p, b) in before {
        assert!(card.read(&p, 1 << 20).unwrap() == b, "{p} was touched");
    }
    let all = notes(&card);
    let new = all.iter().find(|n| n.place == Place::Ctr).unwrap();
    let new = String::from_utf8(card.read(&new.path(), 999).unwrap()).unwrap();
    assert!(new.contains("빵") && new.contains("우유"), "{new}");
}
#[test]
fn letters_come_without_the_pen() {
    let card = Mem::new();
    let mut h = blank();
    h.wait(&card, 100);
    for way in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
        for ms in [16, 64, 400] {
            let before = h.page.writer.as_ref().unwrap().editor.changes();
            h.pad = way;
            h.wait(&card, ms);
            h.pad = (0.0, 0.0);
            h.press(&card, Keys::A);
            h.wait(&card, 48);
            assert_ne!(h.page.writer.as_ref().unwrap().editor.changes(), before, "{way:?} {ms}");
        }
    }
    assert!(text(&h).chars().any(|c| c > 'ㄱ'), "{}", text(&h));
}
/// Fingers on the keys. They know what they want to write, and find the keys for it as somebody does who looks at them.
struct Fingers<'a> {
    h: Hands<Pad>,
    card: &'a Mem,
    /// The key pressed last
    last: String,
}
const LEADS: [&str; 19] =
    ["ㄱ", "ㄲ", "ㄴ", "ㄷ", "ㄸ", "ㄹ", "ㅁ", "ㅂ", "ㅃ", "ㅅ", "ㅆ", "ㅇ", "ㅈ", "ㅉ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ"];
/// How a vowel is typed with letters, and in strokes on the telephone
const VOWELS: [(&str, &str); 21] = [
    ("ㅏ", "ㅣ·"),
    ("ㅐ", "ㅣ·ㅣ"),
    ("ㅑ", "ㅣ··"),
    ("ㅒ", "ㅣ··ㅣ"),
    ("ㅓ", "·ㅣ"),
    ("ㅔ", "·ㅣㅣ"),
    ("ㅕ", "··ㅣ"),
    ("ㅖ", "··ㅣㅣ"),
    ("ㅗ", "·ㅡ"),
    ("ㅗㅏ", "·ㅡㅣ·"),
    ("ㅗㅐ", "·ㅡㅣ·ㅣ"),
    ("ㅗㅣ", "·ㅡㅣ"),
    ("ㅛ", "··ㅡ"),
    ("ㅜ", "ㅡ·"),
    ("ㅜㅓ", "ㅡ··ㅣ"),
    ("ㅜㅔ", "ㅡ··ㅣㅣ"),
    ("ㅜㅣ", "ㅡ·ㅣ"),
    ("ㅠ", "ㅡ··"),
    ("ㅡ", "ㅡ"),
    ("ㅡㅣ", "ㅡㅣ"),
    ("ㅣ", "ㅣ"),
];
const TAILS: [&str; 28] = [
    "", "ㄱ", "ㄲ", "ㄱㅅ", "ㄴ", "ㄴㅈ", "ㄴㅎ", "ㄷ", "ㄹ", "ㄹㄱ", "ㄹㅁ", "ㄹㅂ", "ㄹㅅ", "ㄹㅌ", "ㄹㅍ", "ㄹㅎ",
    "ㅁ", "ㅂ", "ㅂㅅ", "ㅅ", "ㅆ", "ㅇ", "ㅈ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ",
];
impl Fingers<'_> {
    fn board(&self) -> &crate::kit::Board {
        &self.h.page.writer.as_ref().unwrap().board
    }
    fn hit(&mut self, what: &str) {
        let at = self.board().key_of(what).unwrap_or_else(|| panic!("no key for {what}"));
        (0..2).for_each(|_| self.h.frame(self.card, Some(at), Keys(0)));
        (0..2).for_each(|_| self.h.frame(self.card, None, Keys(0)));
        self.last = what.into();
    }
    fn letter(&mut self, c: &str) {
        for turn in ["", "Shift", "Shift", "Language", "Shift", "Shift", "Language", "Signs", "Shift"] {
            if !turn.is_empty() {
                // two quick ones on shift would lock it
                self.h.wait(self.card, 400);
                self.hit(turn);
            }
            if self.board().key_of(c).is_some() {
                return self.hit(c);
            }
        }
        panic!("no way to {c}");
    }
    /// Pressed until this letter comes; a pause where the key gave the letter before as well
    fn call(&mut self, c: &str) {
        const KEYS: [&str; 7] = ["ㄱㅋㄲ", "ㄴㄹ", "ㄷㅌㄸ", "ㅂㅍㅃ", "ㅅㅎㅆ", "ㅈㅊㅉ", "ㅇㅁ"];
        let key = KEYS.into_iter().find(|k| k.contains(c)).unwrap();
        if key.contains(&self.last) {
            self.h.wait(self.card, 960);
        }
        (0..=key.chars().position(|k| c.contains(k)).unwrap()).for_each(|_| self.hit(c));
    }
    fn write(&mut self, s: &str, phone: bool) {
        if phone && self.board().key_of("ㄱ").is_none() {
            self.hit("Language");
        }
        for c in s.chars() {
            let n = (c as u32).wrapping_sub(0xAC00) as usize;
            match c {
                ' ' => self.hit("Space"),
                '\n' => self.hit("Enter"),
                _ if n >= 11172 => self.letter(&c.to_string()),
                _ => {
                    let (lead, vowel, tail) = (LEADS[n / 588], VOWELS[n / 28 % 21], TAILS[n % 28]);
                    if phone {
                        self.call(lead);
                        vowel.1.split_inclusive(|_| true).for_each(|v| self.hit(v));
                        tail.split_inclusive(|_| true).for_each(|t| self.call(t));
                    } else {
                        self.letter(lead);
                        vowel.0.split_inclusive(|_| true).for_each(|v| self.letter(v));
                        tail.split_inclusive(|_| true).for_each(|t| self.letter(t));
                    }
                }
            }
        }
    }
    /// The paper comes down, the pen touches it, and the keys are back.
    fn points(&mut self, at: (f32, f32)) {
        self.h.press(self.card, Keys::X);
        self.h.wait(self.card, 400);
        self.h.tap(self.card, at);
        self.h.press(self.card, Keys::X);
        self.h.wait(self.card, 400);
        self.last.clear();
    }
    fn at(&self) -> usize {
        self.h.page.writer.as_ref().unwrap().editor.at()
    }
}
/// Three thousand letters, key by key: with the letters, on the telephone, corrected in the middle, taken back, and read again.
#[test]
fn a_long_letter() {
    const SAID: [&str; 7] = [
        "비가 그친 뒤에 역까지 걸었다. 물웅덩이마다 간판이 거꾸로 켜져 있었고, 괜찮은 카페는 벌써 닫았다.\n",
        "읽던 책은 끝까지 못 읽었어. 앉아서 넋을 놓고 있다가 내릴 곳을 지나쳤거든!\n",
        "우유, 달걀, 식빵, 귤 6개 (떨이). 값은 9,800원.\n",
        "그 노래 뭐였지? 후렴에서 웬 피리 소리가 나던 거. 찾으면 알려 줘.\n",
        "see you at the lighthouse, 7:30. bring the blue umbrella\n",
        "여덟 시엔 짧은 눈이 왔다. 흙 묻은 신발을 털고 옛날 사진을 봤다.\n",
        "뜻밖에 의자가 셋이나 남아서, 우리는 창가에 띄엄띄엄 앉았다.\n\n",
    ];
    const ON_PHONE: [usize; 5] = [0, 1, 3, 5, 6];
    let card = Mem::new();
    let mut f = Fingers { h: blank(), card: &card, last: String::new() };
    let mut want = String::new();
    f.h.wait(&card, 100);
    let mut round = 0;
    while want.chars().count() < 1700 {
        let s = SAID[round % SAID.len()];
        f.write(s, false);
        want.push_str(s);
        assert_eq!(text(&f.h), want, "round {round}");
        round += 1;
    }
    choose(&mut f.h, &card, Act::Phone);
    while want.chars().count() < 3000 {
        // figures, signs and Latin letters are elsewhere on the telephone
        let s: String = SAID[ON_PHONE[round % 5]].chars().filter(|c| !matches!(c, '.' | ',' | '!' | '?')).collect();
        f.write(&s, true);
        want.push_str(&s);
        assert_eq!(text(&f.h), want, "round {round}");
        round += 1;
    }
    choose(&mut f.h, &card, Act::Phone);
    // in the middle, where the pen has pointed
    for (n, at) in [(90.0, 60.0), (200.0, 100.0), (150.0, 140.0)].into_iter().enumerate() {
        (0..3 + n).for_each(|_| f.h.press(&card, Keys::UP));
        f.points(at);
        let at = f.at();
        assert!(at < want.len() && want.is_char_boundary(at));
        f.write("그리고 꽃 ", false);
        want.insert_str(at, "그리고 꽃 ");
        assert_eq!(text(&f.h), want);
        // and one letter less
        f.hit("Back");
        f.hit("Back");
        want.replace_range(at + "그리고 ".len()..at + "그리고 꽃 ".len(), "");
        assert_eq!(text(&f.h), want);
    }
    // the last thing back, and forth again
    let before = want.clone();
    f.write("말", false);
    for (act, same) in [(Act::Undo, true), (Act::Redo, false), (Act::Undo, true)] {
        choose(&mut f.h, &card, act);
        assert_eq!(text(&f.h) == before, same);
        // the slip stays for more of it
        f.h.press(&card, Keys::B);
        f.h.wait(&card, 300);
    }
    let mut h = f.h;
    close(&mut h, &card);
    let path = notes(&card)[0].path();
    assert_eq!(card.read(&path, 1 << 16).unwrap(), before.as_bytes());
    assert_eq!(text(&opened(&card, &path)), before);
}
/// Files of the card in the letters of old: corrected, saved and opened again, every sign is the same, and the rest of the file too.
#[test]
fn letters_of_old() {
    let korean = "첫 줄: 봄날은 간다.\r\n둘째 줄 - 1,200원 (할인)\r\n\r\n끝.\r\n";
    let japanese = "一行目：春が来た。\n二行目「さくら」ｶﾀｶﾅ　100円\n\n終わり\n";
    let card = Mem::new();
    for (path, s, add, code) in [
        ("/a.txt", korean, "덧붙인 줄\n", ft_text::charset::Charset::Cp949),
        ("/b.txt", japanese, "追加の行です\n", ft_text::charset::Charset::Cp932),
    ] {
        let old = ft_text::charset::encode(s, code).unwrap();
        assert!(core::str::from_utf8(&old).is_err());
        card.put(path, old.clone());
        for round in 1..=3 {
            let mut h = opened(&card, path);
            let shown = s.replace("\r\n", "\n");
            assert_eq!(text(&h), [add.repeat(round - 1), shown.clone()].concat());
            write(&mut h, &card, add);
            close(&mut h, &card);
            let whole =
                [add.repeat(round).replace('\n', if s.contains('\r') { "\r\n" } else { "\n" }), s.into()].concat();
            assert_eq!(
                card.read(path, 9999).unwrap(),
                ft_text::charset::encode(&whole, code).unwrap(),
                "{path} {round}"
            );
        }
    }
}

#[test]
fn a_slow_attachment_is_marked_and_b_still_leaves() {
    let card = Mem::new();
    let mut h = blank();
    h.wait(&card, 320);
    h.may = (false, false);
    h.page.asks = true;
    h.page.given(Given::File("/a.png".into()));
    let paper = |h: &mut Hands<Pad>| {
        let m = Moment { model: &h.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut l = List::default();
        h.page.top(&m, &mut l, &mut Type::new());
        l.verts.len()
    };
    h.wait(&card, 448);
    let before = paper(&mut h);
    h.wait(&card, 112);
    assert!(paper(&mut h) > before);
    h.frame(&card, None, Keys::B);
    assert!(h.page.back());
}

#[test]
fn opening_the_pad_again_returns_to_the_note() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "milk");
    close(&mut h, &card);
    let mut missing = Hands::new(h.page.next_opening().unwrap());
    let mut again = Hands::new(h.page.next_opening().unwrap());
    again.wait(&card, 700);
    assert_eq!(text(&again), "milk");
    assert!(!again.page.down);
    assert!(!again.page.unsaved());
    choose(&mut again, &card, Act::Throw);
    again.wait(&card, 400);
    missing.wait(&card, 700);
    assert_eq!(text(&missing), "");
    assert!(matches!(missing.page.state, State::Here));
}

#[test]
fn the_same_save_slot_survives_a_slow_card_and_a_plus_tap() {
    let card = Mem::new();
    let mut h = blank();
    h.may.1 = false;
    write(&mut h, &card, "one");
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    assert!(h.page.back() && h.page.unsaved());
    h.page = h.page.next_opening().unwrap();
    h.wait(&card, 500);
    assert_eq!(text(&h), "one");
    write(&mut h, &card, " more");
    h.may.1 = true;
    h.wait(&card, 4000);
    for down in [false, true] {
        if down {
            h.press(&card, Keys::X);
        }
        let plus = h.page.places(down).into_iter().find(|a| a.0 == Key::New).unwrap().1;
        h.tap(&card, plus.middle());
        h.wait(&card, 500);
        assert_eq!(text(&h), "");
        assert!(!h.page.down);
        write(&mut h, &card, "another");
    }
    close(&mut h, &card);
    let all = notes(&card);
    assert_eq!(all.len(), 3);
    assert!(all.iter().any(|n| card.read(&n.path(), 100).unwrap() == b"one more"));
}

/// The plus stands between short words, and long ones have its room and keep their ends.
#[test]
fn long_words_take_the_room_of_the_plus() {
    let t = crate::hands::letters(&[Font::Body, Font::Small]);
    let whole = |s: &str, r: &Rect| t.width(Font::Small, s) as f32 + 18.0 <= r.w && r.x >= 1.0 && r.x + r.w <= 319.0;
    for (words, plus) in [(["Copy", "Paste", "Keyboard", "More"], true), (["Копировать", "Вставить", "Клавиши", "Ещё"], false)] {
        let [a, b, c, d] = words;
        let keys = [(Key::Copy, a), (Key::Paste, b), (Key::Keys, c), (Key::New, ""), (Key::More, d)];
        let all = draw::row(&t, &keys);
        assert_eq!(all.len(), keys.len());
        assert_eq!(all[3].w > 0.0, plus);
        for ((_, s), r) in keys.iter().zip(&all).filter(|a| a.0 .0 != Key::New) {
            assert!(whole(s, r), "{s} {r:?}");
        }
    }
}

#[test]
fn a_filename_cannot_replace_unread_song_and_pin_details() {
    let card = Mem::new();
    let mut h = blank();
    write(&mut h, &card, "original");
    close(&mut h, &card);
    let before = notes(&card);
    let path = before[0].path();
    let silent = Moody { card: &card, fails: |call: &str, p: &str| call == "open" && p.ends_with("month.ini") };
    let mut h = opened(&silent, &path);
    assert!(matches!(h.page.state, State::Shut(Error::Io(-2), _)));
    h.hand_in();
    h.wait(&card, 4000);
    assert_eq!(notes(&card), before);
    assert_eq!(text(&opened(&card, &path)), "original");
}
