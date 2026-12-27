// SPDX-License-Identifier: GPL-3.0-only
extern crate std;
use super::*;
use ft_base::{Date, Files, Mem, Mortal};
use ft_drawer::flip::{Book as Whole, Frame, Packed};
use ft_view::{
    demo::Demo,
    model::{Seeing, Shot},
    work::{Bench, Go},
};
use std::sync::OnceLock;

/// Numbers that are always the same ones
struct Dice(u32);
impl Dice {
    fn roll(&mut self, n: u32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 % n) as i32
    }
}
/// A page, a hand and a worker
struct Table {
    page: Page,
    demo: Demo,
    works: Vec<(ft_view::work::Work, u32)>,
    now: u32,
    letters: Type,
    draws: bool,
    drawn: u32,
}
const REST: Keys = Keys(0);
impl Table {
    fn new() -> Table {
        static FONTS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
        const NAMES: [&str; 5] = ["small", "body", "bold", "title", "pen"];
        let read = |n: &&str| std::fs::read(std::format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR")));
        let files = FONTS.get_or_init(|| NAMES.iter().map(|n| read(n).unwrap()).collect());
        let mut letters = Type::new();
        use ft_draw::Font::*;
        [Small, Body, Bold, Title, Pen].into_iter().zip(files).for_each(|(f, b)| letters.add(f, b.clone()).unwrap());
        Table { page: Page::new(), demo: Demo::new(), works: vec![], now: 1000, letters, draws: true, drawn: 0 }
    }
    /// A new page with what lay on it the last time
    fn again(&mut self) {
        self.page = Page::new();
        self.works.clear();
    }
    fn frame(&mut self, card: &dyn Files, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now as u64, dt: 16, keys, touch, ..Input::default() };
        let m = Moment { model: &self.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = vec![];
        if self.page.step(&m, &i, &mut out) {
            self.drawn += 1;
            if self.draws {
                let (mut l, mut up) = (<[List; 2]>::default(), vec![]);
                self.page.top(&m, &mut l[0], &mut self.letters);
                self.page.bottom(&m, &mut l[1], &mut self.letters);
                self.page.uploads(&mut up);
            }
        }
        self.obey(card, out);
    }
    fn obey(&mut self, card: &dyn Files, out: Vec<Intent>) {
        for o in out {
            match o {
                Intent::Work(w) => self.works.push((w, 0)),
                Intent::Keep(n, b) => self.demo.kept.push((n, b)),
                o => self.demo.obey(&o),
            }
        }
        for _ in 0..12 {
            let Some(n) = self.works.iter().position(|w| w.1 <= self.now) else { break };
            let (w, _) = self.works.remove(n);
            let today = Date { year: 2026, month: 12, day: 26, hour: 14, min: 5, sec: 0 };
            match w.step(&Bench::new(card, (true, true), today, self.now, false)) {
                Go::On => self.works.push((w, 0)),
                Go::Wait(ms) => self.works.push((w, self.now + ms)),
                Go::Over => {}
            }
        }
    }
    fn wait(&mut self, card: &dyn Files, ms: u32) {
        (0..ms / 16).for_each(|_| self.frame(card, None, REST));
    }
    fn press(&mut self, card: &dyn Files, k: Keys) {
        (0..2).for_each(|_| self.frame(card, None, k));
        self.wait(card, 48);
    }
    fn line(&mut self, card: &dyn Files, a: (f32, f32), b: (f32, f32)) {
        for i in 0..=8 {
            let k = i as f32 / 8.0;
            self.frame(card, Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), REST);
        }
        self.wait(card, 64);
    }
    fn tap(&mut self, card: &dyn Files, at: (f32, f32)) {
        (0..3).for_each(|_| self.frame(card, Some(at), REST));
        self.wait(card, 48);
    }
    /// The n-th choice of the notes, with the buttons
    fn choose(&mut self, card: &dyn Files, name: &str) {
        self.press(card, Keys::Y);
        self.wait(card, 300);
        let all = ["new", "copy", "out", "speed", "repeat", "camera", "through", "black", "book", "throw"];
        let n = all.iter().position(|a| *a == name).unwrap();
        self.page.sheet = None;
        let m = Moment { model: &self.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = vec![];
        self.page.picked(&m, About::Main, n, true, &mut out);
        self.obey(card, out);
        self.wait(card, 600);
    }
    fn seen(&self) -> Vec<Packed> {
        self.page.pad.as_ref().map_or(vec![], |p| p.leaves().iter().map(|l| (**l).clone()).collect())
    }
    fn at(&self) -> usize {
        self.page.pad.as_ref().unwrap().at()
    }
    fn hand_in(&mut self, card: &dyn Files) {
        let mut out = vec![];
        self.page.hand_in(&mut out);
        self.obey(card, out);
        self.wait(card, 300);
    }
    fn asked_for(&self, f: impl Fn(&(u8, Vec<u8>)) -> bool) -> bool {
        self.demo.kept.iter().any(f)
    }
}
type Shelf = Vec<(String, Vec<Packed>)>;
fn read(card: &dyn Files, path: &str) -> Vec<Packed> {
    let b = ft_drawer::flip::read(&card.read(path, 8 << 20).unwrap()).unwrap();
    b.frames.iter().map(|f| Packed::of(f).unwrap()).collect()
}
fn books(card: &dyn Files) -> Shelf {
    let all = store::list(card, "2026-12").unwrap_or_default();
    let all = all.iter().filter(|n| n.kind == Kind::Flip).map(|n| n.path());
    all.map(|p| (p.clone(), read(card, &p))).collect()
}
fn some_book(n: usize) -> Vec<u8> {
    let leaf = |i: usize| {
        let mut f = Frame { look: pad::LOOK, bits: vec![0; 2 * pad::PLANE] };
        (0..600).for_each(|k| f.bits[(k * (i + 3) * 7) % (2 * pad::PLANE)] = 1 << (k % 8));
        (0..pad::PLANE).for_each(|k| f.bits[k + pad::PLANE] &= !f.bits[k]);
        f
    };
    let mut out = vec![];
    let b = Whole { looping: false, speed: 80, frames: (0..n).map(leaf).collect() };
    b.write(|p| Ok(out.extend_from_slice(p))).unwrap();
    out
}
fn put(card: &Mem, path: &str, what: &[u8]) {
    card.write(path, what).unwrap();
}
const EDGE: f32 = 298.0;
/// The thumb runs down over the edge, and the leaves follow; up, and they come back.
#[test]
fn the_thumb_turns() {
    let (card, mut t) = (Mem::new(), Table::new());
    put(&card, "/a.gif", &some_book(60));
    t.page.given(Given::File("/a.gif".into()));
    t.wait(&card, 1200);
    assert_eq!((t.at(), t.seen().len()), (0, 60));
    // a thumb that lies there and trembles turns nothing
    (0..60).for_each(|i| t.frame(&card, Some((EDGE + (i % 3) as f32 - 1.0, 50.0 + (i % 2) as f32 * 2.0)), REST));
    assert!(t.page.leaves.at() == 0 && t.page.leaves.bend > 0.2);
    // slowly down, and it stays where it is
    (0..80).for_each(|i| t.frame(&card, Some((EDGE, 50.0 + i as f32)), REST));
    (0..20).for_each(|_| t.frame(&card, Some((EDGE, 129.0)), REST));
    let there = t.page.leaves.at();
    assert!((8..16).contains(&there), "{there}");
    t.wait(&card, 600);
    assert_eq!(t.at(), t.page.leaves.at());
    // quickly up again: further back in fewer pictures
    (0..10).for_each(|i| t.frame(&card, Some((EDGE, 180.0 - i as f32 * 14.0)), REST));
    t.wait(&card, 1500);
    assert_eq!(t.at(), 0);
    // one tap, one leaf; never past the last one that is drawn
    t.tap(&card, (EDGE, 100.0));
    t.wait(&card, 600);
    assert_eq!(t.at(), 1);
    for _ in 0..6 {
        (0..12).for_each(|i| t.frame(&card, Some((EDGE, 20.0 + i as f32 * 14.0)), REST));
        t.wait(&card, 600);
    }
    t.wait(&card, 1500);
    assert_eq!(t.at(), 59);
    // whoever only looks changes nothing, and nothing is drawn while all is still
    assert!(!t.page.unsaved() && books(&card).is_empty());
    let n = t.drawn;
    t.wait(&card, 3000);
    assert_eq!(t.drawn, n);
}
#[test]
fn draws_saves_and_goes_on() {
    let (card, mut t) = (Mem::new(), Table::new());
    for i in 0..3 {
        t.line(&card, (60.0, 60.0 + i as f32 * 20.0), (200.0, 90.0));
        t.press(&card, Keys::RIGHT);
        t.wait(&card, 500);
    }
    assert_eq!((t.at(), t.seen().len()), (3, 3));
    // the blank one behind the last is the end
    t.press(&card, Keys::RIGHT);
    t.wait(&card, 4000);
    assert_eq!(t.at(), 3);
    let one = books(&card);
    assert!(one.len() == 1 && one[0].1 == t.seen());
    // the next time it lies there again, and the same file goes on
    t.press(&card, Keys::B);
    assert!(t.page.back());
    t.again();
    t.wait(&card, 600);
    assert_eq!(t.seen(), one[0].1);
    t.line(&card, (60.0, 160.0), (200.0, 90.0));
    t.hand_in(&card);
    let two = books(&card);
    assert!(two.len() == 1 && two[0].0 == one[0].0 && two[0].1 == t.seen() && two != one);
    // away with it: it lies in the tin, and a blank pad is here
    t.choose(&card, "throw");
    assert!(books(&card).is_empty() && t.seen().is_empty());
    assert_eq!(store::list(&card, "Trash").unwrap().len(), 1);
}
#[test]
fn who_only_looks_leaves_nothing() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.press(&card, Keys::RIGHT);
    t.press(&card, Keys::A);
    t.press(&card, Keys::X);
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.tap(&card, (250.0, 220.0));
    assert!(t.seen().iter().all(|l| l.is_blank()));
    t.wait(&card, 6000);
    t.press(&card, Keys::B);
    t.wait(&card, 100);
    assert!(t.page.back() && !t.page.unsaved() && books(&card).is_empty());
}
/// Whenever the battery goes, the book is there as it was or as it is.
#[test]
fn the_power_goes() {
    let mut cut = 0;
    loop {
        let (card, mut t) = (Mem::new(), Table::new());
        t.draws = false;
        t.line(&card, (60.0, 60.0), (160.0, 90.0));
        t.wait(&card, 3400);
        let before = t.seen();
        t.line(&card, (60.0, 160.0), (260.0, 90.0));
        let after = t.seen();
        let card = Mortal::new(card, cut);
        t.wait(&card, 3600);
        let dead = card.dead();
        // the drawer puts right what it finds
        _ = store::create(&card.card, Date { year: 2026, month: 11, day: 1, ..Date::default() }, "txt");
        let there = books(&card.card);
        assert_eq!(there.len(), 1, "{cut}");
        assert!(there[0].1 == before || there[0].1 == after, "{cut}");
        if !dead {
            break;
        }
        assert!(t.page.unsaved(), "{cut}");
        cut += 29;
    }
    assert!(cut > 900, "{cut}");
}
#[test]
fn no_room_on_the_card() {
    let (card, mut t) = (Mortal::new(Mem::new(), 300), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.wait(&card, 4000);
    assert!(t.page.is_refused() && t.page.unsaved());
    t.press(&card, Keys::B);
    assert!(!t.page.back() || t.page.closed);
    t.wait(&card.card, 6000);
    assert!(!t.page.is_refused() && !t.page.unsaved() && books(&card.card).len() == 1);
}
/// A book from the DSi edition or from anywhere else stays as it is; what is drawn on it is a new one.
#[test]
fn books_of_others_stay() {
    let (card, mut t) = (Mem::new(), Table::new());
    let was = some_book(5);
    put(&card, "/a.gif", &was);
    t.page.given(Given::File("/a.gif".into()));
    t.wait(&card, 600);
    assert_eq!(t.seen().len(), 5);
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.hand_in(&card);
    assert_eq!(card.read("/a.gif", 8 << 20).unwrap(), was);
    let b = books(&card);
    assert!(b.len() == 1 && b[0].1 == t.seen() && b[0].1[1..] == read(&card, "/a.gif")[1..]);
    // what is no book is said, and nothing is lost
    put(&card, "/b.gif", b"GIF89a and then nothing");
    t.page.given(Given::File("/b.gif".into()));
    t.wait(&card, 600);
    assert!(t.page.failed && !t.page.unsaved());
    t.press(&card, Keys::B);
    assert!(t.page.back());
}
#[test]
fn the_film_runs() {
    let (card, mut t) = (Mem::new(), Table::new());
    put(&card, "/a.gif", &some_book(12));
    t.page.given(Given::File("/a.gif".into()));
    t.wait(&card, 600);
    t.press(&card, Keys::A);
    t.wait(&card, 1000);
    assert!(t.page.film.is_some() && (7..=9).contains(&t.page.leaves.at()), "{}", t.page.leaves.at());
    t.wait(&card, 2000);
    assert!(t.page.film.is_none() && t.at() == 11);
    // round and round, until a pen comes
    t.choose(&card, "repeat");
    t.press(&card, Keys::A);
    t.wait(&card, 5000);
    assert!(t.page.film.is_some() && t.page.leaves.at() < 12);
    t.tap(&card, (100.0, 100.0));
    t.wait(&card, 500);
    assert!(t.page.film.is_none() && t.at() == t.page.leaves.at() && t.seen().len() == 12);
    // with the song, or steadily when it says nothing
    t.page.beats = true;
    assert_eq!(t.demo.state, Playing::Yes);
    t.press(&card, Keys::A);
    let beat = |t: &mut Table, seconds: usize| {
        let mut went = 0;
        for _ in 0..seconds * 60 {
            let at = t.page.leaves.at();
            t.demo.pass(16);
            t.frame(&card, None, REST);
            went += (at != t.page.leaves.at()) as usize;
        }
        went
    };
    beat(&mut t, 4);
    // its deep sounds beat 1.9 times a second
    let n = beat(&mut t, 20);
    assert!((30..46).contains(&n), "{n}");
    t.demo.state = Playing::Paused;
    let n = beat(&mut t, 5);
    assert!((34..44).contains(&n), "{n}");
}
#[test]
fn the_camera_draws() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.choose(&card, "camera");
    assert!(t.page.camera.is_on());
    t.demo.seeing = Seeing::Yes(3);
    t.wait(&card, 50);
    for n in 1..=3 {
        *t.demo.shot.borrow_mut() = Some(Shot::Grey((0..96000).map(|i| (i % 400 / n) as u8).collect()));
        if n == 2 {
            t.tap(&card, (120.0, 100.0));
        } else {
            t.press(&card, Keys::A);
        }
        t.wait(&card, 700);
        assert_eq!((t.at() + 1, t.seen().len()), (n, n));
    }
    assert!(!t.page.may_dim());
    // the other camera with a button and with the pen, and that is no picture
    for outer in [false, true] {
        match outer {
            false => t.tap(&card, (118.0, 218.0)),
            true => t.press(&card, Keys::X),
        }
        assert_eq!((t.page.camera.outer(), t.seen().len()), (Some(outer), 3));
    }
    t.press(&card, Keys::B);
    assert!(!t.page.camera.is_on() && !t.page.back());
    // one that cannot be opened is said, and does no harm
    t.choose(&card, "camera");
    t.demo.seeing = Seeing::Failed(-3);
    t.wait(&card, 100);
    t.press(&card, Keys::A);
    assert!(t.page.camera.failed && t.seen().len() == 3);
    t.press(&card, Keys::B);
    t.press(&card, Keys::B);
    assert!(t.page.closed);
}
/// The thickest pad: it opens, turns, is saved, and stays within what a page may have.
#[test]
fn three_hundred_leaves() {
    let (card, mut t) = (Mem::new(), Table::new());
    put(&card, "/a.gif", &some_book(300));
    t.page.given(Given::File("/a.gif".into()));
    t.wait(&card, 6000);
    assert_eq!(t.seen().len(), 300);
    t.page.leaves.put(299);
    t.wait(&card, 100);
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.press(&card, Keys::RIGHT);
    t.wait(&card, 600);
    assert_eq!(t.at(), 299);
    t.choose(&card, "new");
    assert_eq!(t.seen().len(), 300);
    t.wait(&card, 100);
    t.hand_in(&card);
    t.wait(&card, 3000);
    assert_eq!(books(&card)[0].1, t.seen());
}
/// Five thousand times somebody does something: nothing breaks, and what is seen at the end is on the card.
#[test]
fn anything_in_any_order() {
    const KEYS: [Keys; 10] =
        [Keys::A, Keys::X, Keys::Y, Keys::LEFT, Keys::RIGHT, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::B, Keys::RIGHT];
    let (card, mut d) = (Mem::new(), Dice(77));
    put(&card, "/p.gif", &some_book(9));
    let mut t = Table::new();
    let (mut opened, mut most) = (0, 0);
    for n in 0..5000 {
        t.draws = n % 8 == 0;
        t.demo.seeing = if n % 1000 < 900 { Seeing::Yes(n) } else { Seeing::Failed(-1) };
        if n % 7 == 0 {
            *t.demo.shot.borrow_mut() = Some(Shot::Grey((0..96000).map(|i| (i * n / 400) as u8).collect()));
        }
        let at = |d: &mut Dice| (d.roll(320) as f32, d.roll(240) as f32);
        match d.roll(12) {
            0..5 => {
                let a = at(&mut d);
                let (b, k) = (at(&mut d), 1 + d.roll(8));
                for i in 0..=k {
                    let s = i as f32 / k as f32;
                    t.frame(&card, Some((a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s)), REST);
                }
                (0..3).for_each(|_| t.frame(&card, None, REST));
            }
            5..7 => {
                let a = (d.roll(320) as f32, 205.0 + d.roll(30) as f32);
                (0..3).for_each(|_| t.frame(&card, Some(a), REST));
                (0..3).for_each(|_| t.frame(&card, None, REST));
            }
            7..10 => {
                let k = KEYS[d.roll(10) as usize];
                let hold = if d.roll(12) == 0 { 40 } else { 2 };
                let touch = (d.roll(6) == 0).then(|| at(&mut d));
                (0..hold).for_each(|_| t.frame(&card, touch, k));
                t.frame(&card, None, REST);
            }
            10 => (0..d.roll(40)).for_each(|_| t.frame(&card, None, REST)),
            _ if d.roll(6) == 0 => t.hand_in(&card),
            _ => {}
        }
        most = most.max(t.seen().len());
        if t.page.back() {
            let mut out = vec![];
            t.page.leave(&mut out);
            t.page.uploads(&mut vec![]);
            t.obey(&card, out);
            t.page = Page::new();
            match d.roll(4) {
                0 => t.page.given(Given::File("/p.gif".into())),
                1 => t.page.given(Given::File("/none.gif".into())),
                2 => t.demo.kept.clear(),
                _ => {}
            }
            opened += 1;
        }
    }
    t.wait(&card, 3000);
    t.hand_in(&card);
    t.wait(&card, 8000);
    assert!(!t.page.unsaved() && t.page.gone.is_empty());
    let all = books(&card);
    let seen = t.seen();
    assert!(all.len() > 3 && opened > 3, "{} {opened}", all.len());
    assert!(seen.is_empty() || t.page.failed || all.iter().any(|a| a.1 == seen) || read(&card, "/p.gif") == seen);
    assert!(t.asked_for(|k| k.0 == page::FLIP));
    std::println!("{} books, {opened} opened, {most} leaves at most", all.len());
}
