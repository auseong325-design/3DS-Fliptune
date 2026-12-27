// SPDX-License-Identifier: GPL-3.0-only
extern crate std;
use super::{
    held::Hold,
    lay::{Missing, Spot, Text},
    open::{Ask, News, Reading},
    *,
};
use ft_base::{Date, Entry, Error, Files, Mem, Mortal, Res, Rng, Source};
use ft_books::Place;
use ft_draw::Font;
use ft_view::words::{ENGLISH, KOREAN};
use ft_view::{
    demo::Demo,
    model::Model,
    work::{Bench, Go, Work},
};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
        Arc,
    },
    vec,
};

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn sample(name: &str) -> Vec<u8> {
    std::fs::read(root().join("tools/desk/books").join(name)).unwrap()
}
fn letters() -> Type {
    crate::hands::letters(&[Font::Small, Font::Body, Font::Title, Font::Pen])
}
/// A card that can be pulled out, and be full
#[derive(Default)]
struct Card {
    mem: Mem,
    away: AtomicBool,
    full: AtomicBool,
    /// The files with this ending of what is remembered of a book give no answer: 1 for .a, 2 for .b
    silent: AtomicU32,
    /// How often it was pulled out: what was open then is dead.
    times: Arc<AtomicU32>,
}
struct Opened {
    from: Box<dyn Source>,
    time: u32,
    times: Arc<AtomicU32>,
}
impl Source for Opened {
    fn len(&self) -> u64 {
        self.from.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        if self.times.load(Relaxed) != self.time {
            return Err(Error::Io(3));
        }
        self.from.read_at(at, buf)
    }
}
impl Card {
    fn put(&self, path: &str, data: Vec<u8>) {
        self.mem.put(path, data);
    }
    fn pull(&self, out: bool) {
        self.away.store(out, Relaxed);
        self.times.fetch_add(out as u32, Relaxed);
    }
    fn there(&self) -> Res<&Mem> {
        if self.away.load(Relaxed) {
            Err(Error::Io(1))
        } else {
            Ok(&self.mem)
        }
    }
    fn room(&self) -> Res<&Mem> {
        if self.full.load(Relaxed) {
            Err(Error::Full)
        } else {
            self.there()
        }
    }
}
impl Files for Card {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        let end = [".a", ".b"].iter().position(|e| path.contains("/book-") && path.ends_with(e));
        if end.is_some_and(|e| self.silent.load(Relaxed) >> e & 1 != 0) {
            return Err(Error::Io(4));
        }
        let (from, times) = (self.there()?.open(path)?, self.times.clone());
        Ok(Box::new(Opened { from, time: times.load(Relaxed), times }))
    }
    fn list(&self, path: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.there()?.list(path, each)
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.there()?.size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.room()?.write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.room()?.write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.there()?.remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.room()?.rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.room()?.make_dir(path)
    }
}
struct Table {
    page: Reader,
    demo: Demo,
    card: Arc<Card>,
    works: Vec<Work>,
    letters: Type,
    now: u64,
    /// Textures there are, and the bytes of all of them at most
    pictures: Vec<(u16, usize)>,
    most: usize,
    /// The card may be read, and written to: the music is not in need of it.
    may: (bool, bool),
}
impl Table {
    fn new(card: Arc<Card>) -> Table {
        let (page, letters, demo) = (Reader::default(), letters(), Demo::new());
        Table { page, demo, card, works: vec![], letters, now: 1000, pictures: vec![], most: 0, may: (true, true) }
    }
    /// With this book open on the desk
    fn reading(card: Arc<Card>, path: &str) -> Table {
        let mut d = Table::new(card);
        d.page.given(Given::File(path.into()));
        d.wait(90);
        assert!(d.held().now().is_some(), "{path} does not open");
        d
    }
    fn held(&self) -> &Held {
        self.page.open.as_ref().unwrap()
    }
    fn at(&self) -> Place {
        self.held().anchor
    }
    /// So short that the next one comes while the page is still on its way
    fn quick(&mut self, k: Keys) {
        self.frame(None, k);
        self.frame(None, Keys(0));
    }
    fn tap(&mut self, at: (f32, f32)) {
        (0..3).for_each(|_| self.frame(Some(at), Keys(0)));
        self.frame(None, Keys(0));
    }
    fn obey(&mut self, out: Vec<Intent>) {
        for o in out {
            match o {
                Intent::Work(w) => self.works.push(w),
                Intent::Keep(n, d) => {
                    assert!(d.len() <= 1024);
                    self.demo.kept.retain(|k| k.0 != n);
                    self.demo.kept.push((n, d));
                }
                o => self.demo.obey(&o),
            }
        }
    }
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, keys, touch, ..Input::default() };
        let mut out = vec![];
        let m = Moment { model: &self.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let turning = |p: &Reader| p.open.as_ref().is_some_and(|h| h.turn.is_some());
        let was = turning(&self.page);
        let draw = self.page.step(&m, &i, &mut out);
        assert!(draw || !was, "a page stands still on its way");
        if draw {
            let mut l = <[List; 2]>::default();
            self.page.top(&m, &mut l[0], &mut self.letters);
            self.page.bottom(&m, &mut l[1], &mut self.letters);
        }
        self.obey(out);
        let mut up = vec![];
        self.page.uploads(&mut up);
        for u in up {
            match u.what {
                ft_draw::Fill::Make { w, h, .. } => {
                    self.pictures.retain(|p| p.0 != u.tex.0);
                    self.pictures.push((u.tex.0, w as usize * h as usize * 2));
                }
                ft_draw::Fill::Drop => self.pictures.retain(|p| p.0 != u.tex.0),
                _ => {}
            }
        }
        self.most = self.most.max(self.pictures.iter().map(|p| p.1).sum());
        self.jobs(8);
    }
    fn jobs(&mut self, n: usize) {
        for _ in 0..n {
            let card = self.card.clone();
            let b = Bench::new(&*card, self.may, Date::default(), self.now as u32, false);
            self.works.retain(|w| !matches!(w.step(&b), Go::Over));
        }
    }
    fn wait(&mut self, frames: usize) {
        (0..frames).for_each(|_| self.frame(None, Keys(0)));
    }
    fn press(&mut self, k: Keys) {
        (0..3).for_each(|_| self.frame(None, k));
        self.wait(40);
    }
    fn leave(&mut self) {
        let mut out = vec![];
        self.page.leave(&mut out);
        self.obey(out);
        // the page is not asked any more
        self.jobs(200);
        let mut up = vec![];
        self.page.uploads(&mut up);
        self.pictures.retain(|p| !up.iter().any(|u| u.tex.0 == p.0));
        assert!(self.pictures.is_empty(), "pictures are left behind");
    }
}
fn card() -> Arc<Card> {
    let m = Card::default();
    m.put("/Books/a.epub", sample("ko/story.epub"));
    m.put("/Books/b.txt", sample("ko/text.txt"));
    m.put("/Books/c.md", sample("en/list.md"));
    m.put("/Books/d.epub", vec![7; 5000]);
    m.put("/Books/e.txt", vec![]);
    m.put("/Comics/cat.cbz", sample("cat.cbz"));
    m.put("/Comics/cat.cbr", vec![1; 5000]);
    let long = "가나다라마바사 ".repeat(9000);
    m.put("/Texts/one line.txt", long.into_bytes());
    Arc::new(m)
}
/// The whole text of a book in leaves
fn read(card: &dyn Files, path: &str) -> Text {
    let mut out = vec![];
    let r = Reading::new(path, path, None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(card, (true, true), Date::default(), 0, false);
    let mut text = Text::default();
    let mut next = Some(Place::default());
    let mut all = vec![];
    for _ in 0..100_000 {
        w.step(&b);
        for n in r.news() {
            match n {
                News::Open(i) => {
                    text.chapters = i.lengths.len() as u32;
                    r.ask(Ask::Leaf(next.take().unwrap()));
                }
                News::Leaf(l) => {
                    let to = match l.last {
                        true if l.chapter + 1 < text.chapters => Some(Place { chapter: l.chapter + 1, offset: 0 }),
                        true => None,
                        false => Some(Place { chapter: l.chapter, offset: l.end() }),
                    };
                    all.push(Arc::new(l));
                    let Some(p) = to else {
                        text.leaves = all;
                        return text;
                    };
                    r.ask(Ask::Leaf(p));
                }
                News::Failed(e) => panic!("{e:?}"),
                _ => {}
            }
        }
    }
    panic!("no end")
}
/// The page never waits for the worker: what it asks while the worker is at the desk gets there with the next look for news, and
/// what was to be forgotten does not come any more.
#[test]
fn it_asks_without_waiting() {
    let card = card();
    let mut out = vec![];
    let r = Reading::new("/Books/a.epub", "/Books/a.epub", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&*card, (true, true), Date::default(), 0, false);
    let leaf = |chapter| Ask::Leaf(Place { chapter, offset: 0 });
    let answers = |r: &Reading| {
        for _ in 0..2000 {
            w.step(&b);
        }
        let of = |n| if let News::Leaf(l) = n { Some(l.chapter) } else { None };
        r.news().into_iter().filter_map(of).collect::<Vec<_>>()
    };
    r.ask(leaf(1));
    assert!(!r.owes());
    r.at_the_desk(|| {
        r.ask(leaf(0));
        assert!(r.owes() && r.news().is_empty());
    });
    assert_eq!(answers(&r), [1], "the second question is still with the page");
    assert_eq!((r.owes(), answers(&r)), (false, vec![0]));
    r.ask(leaf(1));
    r.at_the_desk(|| {
        r.ask(leaf(1));
        r.hush();
        r.ask(leaf(0));
        assert!(r.owes());
    });
    assert!(r.news().is_empty() && !r.owes());
    assert_eq!(answers(&r), [0], "what was asked before is forgotten");
}
/// Every line is on one page, and one comes to the first page again when one turns back.
#[test]
fn pages_both_ways() {
    let (card, t) = (card(), letters());
    for path in ["/Books/a.epub", "/Books/b.txt", "/Books/c.md", "/Comics/cat.cbz", "/Texts/one line.txt"] {
        let mut text = read(&*card, path);
        for hold in [Hold::Flat, Hold::Left] {
            for (large, wide) in [(false, false), (true, true)] {
                text.forget();
                let set = hold.set(large, wide);
                let page = |s| text.page(&t, &set, s).unwrap_or_else(|Missing(p)| panic!("{p:?}"));
                let mut ends = vec![];
                let mut at = Some(Spot::default());
                while let Some(p) = at.and_then(page) {
                    for r in &p.rows {
                        assert!(r.y + r.row.high <= set.tall[r.column] + 0.5, "{path}: a line under the page");
                    }
                    assert!(p.to.is_none_or(|to| to > p.from), "{path}: it goes on");
                    ends.push(p.from);
                    at = p.to;
                }
                let mut back = *ends.last().unwrap();
                let mut n = 1;
                while let Some(p) = text.page_before(&t, &set, back).unwrap() {
                    assert!(p.from < back, "{path}: it goes back");
                    // the first page of a chapter is a full one: only there something may come twice
                    let first = (p.from.par, p.from.row, p.from.leaf) == (0, 0, 0);
                    assert!(p.to.is_some_and(|to| to == back || to > back && first), "{path}: {:?} {back:?}", p.to);
                    back = p.from;
                    n += 1;
                    assert!(n < 2 * ends.len() + 9, "{path}: no end");
                }
                assert_eq!(back, ends[0], "{path}");
            }
        }
    }
}
/// What was read, folded and chosen is there again, also after the console was switched off.
#[test]
fn it_is_remembered() {
    let card = card();
    let mut d = Table::new(card.clone());
    d.wait(120);
    d.press(Keys::A);
    d.wait(60);
    (0..3).for_each(|_| d.press(Keys::A));
    d.press(Keys::Y);
    // the first line: fold the corner
    d.press(Keys::A);
    d.wait(30);
    d.press(Keys::B);
    d.leave();
    let key = find::Book { path: "/Books/a.epub".into(), size: sample("ko/story.epub").len() as u32 }.key();
    let s = State::load(&*card, key).unwrap();
    assert!(s.last.offset > 0 && s.marks == [s.last], "{s:?}");
    let kept = Model::kept(&d.demo, page::BOOK).to_vec();
    assert!(kept.len() == 5 + 9 && kept[5..13] == key.to_le_bytes());
    let mut again = Table::new(card.clone());
    again.demo = d.demo;
    again.wait(120);
    again.press(Keys::A);
    again.wait(60);
    again.press(Keys::B);
    again.leave();
    assert_eq!(State::load(&*card, key).unwrap(), s);
}
/// The power goes at any moment of a saving: the old state or the new one, never none
#[test]
fn power_cut() {
    let old = State { last: Place { chapter: 1, offset: 2 }, ..State::default() };
    let new = State { last: Place { chapter: 3, offset: 4 }, large: true, ..State::default() };
    'next: for generation in 1..=3 {
        for bytes in 0..400 {
            let c = Mem::new();
            c.make_dir("/3ds").unwrap();
            c.make_dir("/3ds/Fliptune").unwrap();
            for _ in 1..generation {
                State::default().save(&c, 5).unwrap();
            }
            old.save(&c, 5).unwrap();
            let c = Mortal::new(c, bytes);
            let whole = new.save(&c, 5).is_ok() && !c.dead();
            let there = State::load(&c.card, 5).unwrap();
            assert!(there == new || !whole && there == old, "after {bytes} bytes");
            if whole {
                continue 'next;
            }
        }
        panic!("it was never saved");
    }
}
/// Nobody touches anything, and still the pages go over, one after each time.
#[test]
fn it_turns_by_itself() {
    let mut d = Table::new(card());
    d.wait(120);
    d.press(Keys::A);
    d.wait(60);
    d.press(Keys::Y);
    // the last line but one: once round is ten seconds
    (0..6).for_each(|_| d.press(Keys::DOWN));
    d.press(Keys::A);
    d.press(Keys::B);
    d.wait(60 * 35);
    d.press(Keys::B);
    d.leave();
    let key = find::Book { path: "/Books/a.epub".into(), size: sample("ko/story.epub").len() as u32 }.key();
    let s = State::load(&*d.card, key).unwrap();
    assert!(s.turn == 1 && s.last.offset > 1500, "{s:?}");
}
/// Ten thousand things that a hand could do
#[test]
fn anything_goes() {
    let keys = [
        Keys::A,
        Keys::B,
        Keys::X,
        Keys::Y,
        Keys::UP,
        Keys::DOWN,
        Keys::LEFT,
        Keys::RIGHT,
        Keys::A,
        Keys::RIGHT,
        Keys::DOWN,
    ];
    for seed in 0..5 {
        let mut r = Rng::new(seed + 11);
        let mut d = Table::new(card());
        let mut at = (100.0, 100.0);
        for n in 0..2000 {
            match r.below(6) {
                0..3 => {
                    let k = keys[r.below(keys.len() as u32) as usize];
                    // back out of the page is the end of it
                    d.frame(None, if k == Keys::B && r.below(3) > 0 { Keys::A } else { k });
                    let n = r.below(12);
                    d.wait(n as usize);
                }
                3 => {
                    at = (r.range(0.0, 319.0), r.range(0.0, 199.0));
                    d.frame(Some(at), Keys(0));
                    d.frame(Some(at), Keys(0));
                    d.wait(3);
                }
                4 => {
                    let v = (r.range(-14.0, 14.0), r.range(-9.0, 9.0));
                    for _ in 0..r.below(40) {
                        // the pen trembles
                        let shake = (r.range(-1.5, 1.5), r.range(-1.5, 1.5));
                        at = ((at.0 + v.0).clamp(0.0, 319.0), (at.1 + v.1).clamp(0.0, 199.0));
                        d.frame(Some((at.0 + shake.0, at.1 + shake.1)), Keys(0));
                    }
                    d.wait(4);
                }
                _ => {
                    let n = r.below(60);
                    d.wait(n as usize);
                }
            }
            if d.page.back() || n == 1999 {
                d.leave();
                d.page = Reader::default();
            }
        }
        assert!(d.most <= 7 << 19, "{} bytes of pictures", d.most);
    }
}
/// A resting pen that trembles does not turn a page while the choices come up.
#[test]
fn a_trembling_pen() {
    let mut d = Table::new(card());
    d.wait(120);
    d.press(Keys::A);
    d.wait(60);
    d.frame(Some((200.0, 100.0)), Keys(0));
    for i in 0..60 {
        d.frame(Some((200.0 + (i % 3) as f32, 100.0 - (i % 2) as f32)), Keys(0));
    }
    d.wait(40);
    d.press(Keys::B);
    d.press(Keys::B);
    d.leave();
    let c = d.card.clone();
    let key = find::Book { path: "/Books/a.epub".into(), size: sample("ko/story.epub").len() as u32 }.key();
    assert!(State::load(&*c, key).map_or(true, |s| s.last == Place::default()));
}
#[test]
fn two_thousand_books() {
    let m = Card::default();
    for i in 0..2000 {
        m.put(&format!("/Books/{:02}/Volume {i}.txt", i / 40), vec![b'a'; 10]);
    }
    let mut d = Table::new(Arc::new(m));
    d.wait(2500);
    let begin = std::time::Instant::now();
    for i in 0..600 {
        d.frame(None, if i % 2 == 0 { Keys::DOWN } else { Keys(0) });
    }
    // on this PC; the console has a fiftieth of its speed and 16 ms for a frame
    assert!(begin.elapsed().as_millis() < 600 * 2, "{:?}", begin.elapsed());
    d.leave();
}

/// What a card did not take is not lost: it goes there as soon as there is room, also when the page is gone, and a book that is
/// opened meanwhile lies open where it was.
#[test]
fn a_full_card() {
    let card = card();
    let mut d = Table::reading(card.clone(), "/Books/a.epub");
    d.press(Keys::A);
    card.full.store(true, Relaxed);
    let mut out = vec![];
    d.page.hand_in(&mut out);
    d.obey(out);
    assert!(d.page.unsaved());
    d.wait(5);
    // it says so, and does not keep the console awake for it
    assert!(!d.page.unsaved() && d.page.saving.failed);
    d.press(Keys::A);
    let at = d.at();
    d.leave();
    assert_eq!(d.works.len(), 1, "one job tries on, that of the last page");
    let key = find::Book { path: "/Books/a.epub".into(), size: sample("ko/story.epub").len() as u32 }.key();
    assert!(State::load(&*card, key).is_err());
    let mut again = Table::reading(card.clone(), "/Books/a.epub");
    assert_eq!(again.at(), at);
    again.press(Keys::A);
    let at = again.at();
    again.leave();
    again.works.append(&mut d.works);
    card.full.store(false, Relaxed);
    again.now += 6000;
    again.jobs(20);
    assert_eq!(State::load(&*card, key).unwrap().last, at);
    assert!(again.works.is_empty(), "{} jobs are left", again.works.len());
}
/// The music has the card while one book is put back and another one taken: nobody waits, and both are remembered.
#[test]
fn two_books_while_a_song_starts() {
    let card = card();
    let mut d = Table::reading(card.clone(), "/Books/a.epub");
    d.press(Keys::A);
    let a = d.at();
    d.may.1 = false;
    d.leave();
    d.page = Reader::default();
    d.page.given(Given::File("/Books/b.txt".into()));
    d.wait(90);
    d.press(Keys::A);
    let b = d.at();
    d.leave();
    d.page = Reader::default();
    d.page.given(Given::File("/Books/a.epub".into()));
    d.wait(90);
    assert_eq!(d.at(), a);
    d.leave();
    d.may.1 = true;
    d.now += 1000;
    d.jobs(20);
    for (path, sample, at) in
        [("/Books/a.epub", self::sample("ko/story.epub"), a), ("/Books/b.txt", self::sample("ko/text.txt"), b)]
    {
        let key = find::Book { path: path.into(), size: sample.len() as u32 }.key();
        assert_eq!(State::load(&*card, key).unwrap().last, at, "{path}");
    }
}
/// The card is pulled out in the middle of a book: what is printed stays, and when it is back one reads on.
#[test]
fn a_card_that_was_away() {
    let card = card();
    let mut d = Table::reading(card.clone(), "/Texts/one line.txt");
    d.press(Keys::A);
    card.pull(true);
    // far enough that the text has to be read
    let far = Place { chapter: 0, offset: 150_000 };
    d.page.open.as_mut().unwrap().jump(far);
    d.wait(30);
    assert!(d.held().failed.is_some() && d.held().now().is_none());
    // pages that nobody can see are not counted
    (0..9).for_each(|_| d.quick(Keys::A));
    card.pull(false);
    d.wait(400);
    assert!(d.held().failed.is_none() && d.held().now().is_some());
    assert_eq!(d.at(), far);
    d.press(Keys::A);
    assert!(d.at() > far);
    d.leave();
}
/// A card that says nothing when a book is opened has not forgotten where it lay open.
#[test]
fn a_card_that_comes_late() {
    let card = card();
    let mut d = Table::reading(card.clone(), "/Books/a.epub");
    d.press(Keys::A);
    let at = d.at();
    d.leave();
    card.pull(true);
    let mut d = Table::new(card.clone());
    d.page.given(Given::File("/Books/a.epub".into()));
    d.wait(90);
    assert!(d.held().now().is_none() && d.held().failed.is_some());
    card.pull(false);
    d.wait(700);
    assert_eq!((d.at(), d.held().failed), (at, None));
    d.leave();
}
/// A press is a page, however quickly they come: after eleven short ones one is where eleven long ones lead.
#[test]
fn every_press_is_a_page() {
    for path in ["/Books/a.epub", "/Books/b.txt", "/Texts/one line.txt"] {
        let mut slow = Table::reading(card(), path);
        (0..11).for_each(|_| slow.press(Keys::A));
        let mut quick = Table::reading(card(), path);
        (0..11).for_each(|_| quick.quick(Keys::A));
        quick.wait(60);
        assert_eq!(quick.at(), slow.at(), "{path}");
        (0..4).for_each(|_| slow.press(Keys::LEFT));
        (0..4).for_each(|_| quick.quick(Keys::LEFT));
        quick.wait(60);
        assert_eq!(quick.at(), slow.at(), "{path}, back");
        if !path.ends_with("epub") {
            // no links under the pen
            let at = quick.at();
            (0..5).for_each(|_| quick.tap((250.0, 90.0)));
            quick.wait(60);
            assert!(quick.at() > at);
            (0..5).for_each(|_| quick.tap((50.0, 90.0)));
            quick.wait(60);
            assert_eq!(quick.at(), at, "{path}, with the pen");
        }
        slow.leave();
        quick.leave();
    }
}
/// Up and down in a text without chapters: ten pages, there and back again, and at the end it stays at the end.
#[test]
fn ten_pages() {
    let mut d = Table::reading(card(), "/Texts/one line.txt");
    d.press(Keys::A);
    let first = d.at();
    (0..10).for_each(|_| d.press(Keys::A));
    let tenth = d.at();
    d.press(Keys::UP);
    d.wait(60);
    assert_eq!(d.at(), first);
    d.press(Keys::DOWN);
    d.wait(60);
    assert_eq!(d.at(), tenth);
    for _ in 0..40 {
        d.press(Keys::DOWN);
        d.wait(60);
    }
    let end = d.at();
    assert_eq!(d.held().percent(), 100);
    d.press(Keys::DOWN);
    d.press(Keys::A);
    assert_eq!(d.at(), end);
    // a finger on the pages stops them
    d.quick(Keys::UP);
    d.wait(8);
    d.tap((250.0, 90.0));
    d.wait(30);
    let stopped = d.at();
    d.wait(60);
    assert!(d.at() == stopped && stopped < end);
    d.leave();
}
/// The mark of the ruler at its end: the last page, and a full one
#[test]
fn the_end_is_a_page() {
    let mut d = Table::reading(card(), "/Books/b.txt");
    d.press(Keys::Y);
    d.press(Keys::DOWN);
    d.press(Keys::A);
    for _ in 0..25 {
        d.press(Keys::RIGHT);
    }
    d.press(Keys::B);
    let last = d.held().now().unwrap().clone();
    assert!(last.page.to.is_none());
    let high: f32 = last.page.rows.iter().map(|r| r.row.high).sum();
    assert!(high > 300.0, "{high} points of text on it");
    d.press(Keys::LEFT);
    assert!(d.held().now().unwrap().page.to.is_some());
    d.leave();
}
/// A ZIP in which nothing is packed
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (vec![], vec![]);
    for (name, data) in files {
        let head = [
            &20u16.to_le_bytes()[..],
            &[0; 8],
            &ft_base::crc32(0, data).to_le_bytes(),
            &(data.len() as u32).to_le_bytes(),
            &(data.len() as u32).to_le_bytes(),
            &(name.len() as u16).to_le_bytes(),
            &[0; 2],
        ]
        .concat();
        let at = out.len() as u32;
        out.extend([b"PK\x03\x04", &head[..], name.as_bytes(), data].concat());
        list.extend([b"PK\x01\x02", &[20, 0][..], &head, &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
    }
    let (at, n) = (out.len() as u32, files.len() as u16);
    let end = [&n.to_le_bytes()[..], &n.to_le_bytes(), &(list.len() as u32).to_le_bytes(), &at.to_le_bytes(), &[0; 2]];
    out.extend(list.iter().copied().chain(*b"PK\x05\x06\0\0\0\0").chain(end.concat()));
    out
}
/// Six chapters in two files, as many books have them. The last entry names a place that is not there.
fn anchored() -> Vec<u8> {
    let text =
        "<p>Some words that make the chapter so long that it takes more than one page of the book.</p>".repeat(30);
    let file = |from: usize| {
        let of = |i| format!("<h2 id=\"c{i}\">Chapter {i}</h2>{text}");
        format!("<html><body>{}</body></html>", (from..from + 3).map(of).collect::<String>())
    };
    let point = |i: usize| {
        let (file, id) = (if i < 3 { "a" } else { "b" }, if i == 6 { 99 } else { i });
        format!(
            "<navPoint><navLabel><text>Chapter {i}</text></navLabel><content src=\"{file}.xhtml#c{id}\"/></navPoint>"
        )
    };
    let item =
        |id: &str, kind: &str| format!("<item id=\"{id}\" href=\"{id}.{kind}\" media-type=\"application/{kind}\"/>");
    let opf = format!(
        "<package><metadata><dc:title>Six</dc:title></metadata><manifest>{}{}<item id=\"ncx\" href=\"toc.ncx\" \
         media-type=\"application/x-dtbncx+xml\"/></manifest><spine toc=\"ncx\"><itemref idref=\"a\"/><itemref \
         idref=\"b\"/></spine></package>",
        item("a", "xhtml"),
        item("b", "xhtml")
    );
    zip(&[
        ("mimetype", b"application/epub+zip"),
        ("META-INF/container.xml", b"<container><rootfiles><rootfile full-path=\"x.opf\"/></rootfiles></container>"),
        ("x.opf", opf.as_bytes()),
        ("toc.ncx", format!("<ncx><navMap>{}</navMap></ncx>", (0..7).map(point).collect::<String>()).as_bytes()),
        ("a.xhtml", file(0).as_bytes()),
        ("b.xhtml", file(3).as_bytes()),
    ])
}
/// Chapters that begin in the middle of a file: one after the other, forwards and back, also when the hand is quicker than the card
#[test]
fn chapters_in_one_file() {
    let card = card();
    card.put("/Books/six.epub", anchored());
    let mut d = Table::reading(card, "/Books/six.epub");
    let name = |d: &Table| {
        let page = d.held().now().unwrap();
        let row = &page.page.rows[0];
        String::from(&page.leaf(row.spot).unwrap().text[row.row.bytes.clone()])
    };
    assert_eq!(d.held().info.as_ref().unwrap().toc.len(), 7);
    for i in 0..6 {
        if i > 0 {
            d.press(Keys::DOWN);
        }
        assert_eq!((name(&d), d.held().entry()), (format!("Chapter {i}"), Some(i)));
        // it stays the same chapter on its next pages
        d.press(Keys::A);
        assert_eq!(d.held().entry(), Some(i));
        d.press(Keys::LEFT);
    }
    for i in (0..5).rev() {
        d.press(Keys::UP);
        assert_eq!(name(&d), format!("Chapter {i}"));
    }
    // no room for the answers in between
    d.may.0 = false;
    (0..4).for_each(|_| d.quick(Keys::DOWN));
    d.may.0 = true;
    d.wait(60);
    assert_eq!(name(&d), "Chapter 4");
    d.may.0 = false;
    (0..3).for_each(|_| d.quick(Keys::UP));
    d.may.0 = true;
    d.wait(60);
    assert_eq!(name(&d), "Chapter 1");
    // one that the book does not have: at least its file
    d.press(Keys::Y);
    d.press(Keys::DOWN);
    d.press(Keys::A);
    (0..9).for_each(|_| d.press(Keys::DOWN));
    d.press(Keys::A);
    assert_eq!(name(&d), "Chapter 3");
    d.leave();
}
/// Where somebody wants to go is not forgotten because the pictures of the page are not needed any more.
#[test]
fn questions_stay() {
    let card = card();
    let mut out = vec![];
    let r = Reading::new("/Books/a.epub", "/Books/a.epub", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&*card, (true, true), Date::default(), 0, false);
    (0..2000).for_each(|_| _ = w.step(&b));
    r.news();
    r.ask(Ask::Entry(1));
    r.hush();
    r.at_the_desk(|| {
        r.ask(Ask::Entry(0));
        r.hush();
    });
    r.news();
    (0..2000).for_each(|_| _ = w.step(&b));
    let of = |n| if let News::Entry(i, _) = n { Some(i) } else { None };
    assert_eq!(r.news().into_iter().filter_map(of).collect::<Vec<_>>(), [1, 0]);
}
/// A picture that takes long does not keep the text waiting: whoever leafs on sees where he is.
#[test]
fn text_goes_before_pictures() {
    let card = card();
    card.put("/Comics/cat.cbz", std::fs::read(root().join("tools/desk/books/cat.cbz")).unwrap());
    let mut out = vec![];
    let r = Reading::new("/Comics/cat.cbz", "/Comics/cat.cbz", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&*card, (true, true), Date::default(), 0, false);
    let leaf = |chapter| Ask::Leaf(Place { chapter, offset: 0 });
    let mut came = vec![];
    let mut look = |n: usize| {
        for _ in 0..n {
            w.step(&b);
            came.extend(r.news().into_iter().filter_map(|n| match n {
                News::Leaf(l) => Some((l.chapter, l.plate()?.0)),
                News::Picture(w, p) => p.is_ok().then_some((9, w.id)),
                _ => None,
            }));
        }
        core::mem::take(&mut came)
    };
    r.ask(leaf(0));
    let first = look(300)[0].1;
    let picture = Wanted { id: first, within: (300, 434) };
    r.ask(Ask::Picture(picture));
    assert_eq!(look(4), []);
    (1..4).for_each(|i| r.ask(leaf(i)));
    assert_eq!(look(3000).iter().map(|n| n.0).collect::<Vec<_>>(), [1, 2, 3, 9]);
}
/// After three pages at once the third is decoded first, not the one that was to come next before.
#[test]
fn the_page_in_sight_goes_first() {
    let card = card();
    card.put("/Comics/cat.cbz", std::fs::read(root().join("tools/desk/books/cat.cbz")).unwrap());
    let mut out = vec![];
    let r = Reading::new("/Comics/cat.cbz", "/Comics/cat.cbz", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&*card, (true, true), Date::default(), 0, false);
    let look = |n: usize| {
        (0..n).for_each(|_| _ = w.step(&b));
        let of = |n| if let News::Picture(w, _) = n { Some(w.id) } else { None };
        r.news().into_iter().filter_map(of).collect::<Vec<_>>()
    };
    look(300);
    let [two, three, four, five] = [2, 3, 4, 5].map(|id| Wanted { id, within: (300, 434) });
    let mut pics = Pics::default();
    assert!(!pics.want(&[two, three], &r));
    look(3);
    assert!(pics.want(&[four, five, three], &r));
    // and once is enough
    assert!(!pics.want(&[four, five, three], &r));
    assert_eq!(look(5000), [4, 5, 3]);
}
/// Small letters over a word are one piece, also in a line that is spread to the margin.
#[test]
fn small_letters_stay_together() {
    use super::{lay, print};
    let (t, set) = (letters(), Hold::Flat.set(false, false));
    let mut text = String::from("이른 아침 역 앞에는 ");
    let from = text.len();
    text += "三毛猫";
    let over = text.len();
    text += "삼색이";
    let to = text.len();
    text += "가 앉아 있었다. 비가 그친 길 위로 햇빛이 내려앉고, 가게들은 하나씩 불을 켰다. 아무도 서두르지 않았다.";
    let leaf = open::Leaf {
        pars: vec![open::Par { kind: ft_books::Kind::Body, bytes: 0..text.len(), goes_on: false }],
        runs: vec![(over..to, ft_books::Style::Ruby)],
        text,
        last: true,
        ..Default::default()
    };
    let mut all = Text::default();
    all.chapters = 1;
    all.add(leaf, Place::default());
    let page = all.page(&t, &set, Spot::default()).unwrap().unwrap();
    let row = &page.rows[0].row;
    assert!(row.ruby && row.full && row.bytes.contains(&from));
    let pieces = print::pieces(&all.leaves[0], row, None, true);
    assert!(pieces.contains(&(over..to)) && pieces.iter().all(|p| p.end <= over || p.start >= to || *p == (over..to)));
    assert!(matches!(row.what, lay::What::Text));
}

/// Bold letters are broader than they were before they were bold: they stay on the page.
#[test]
fn bold_lines_fit() {
    use super::lay;
    let t = letters();
    let text =
        "**굵은 글씨로만 적힌 긴 단락은 줄마다 더 넓다.** Bold words and **more bold words in a row**. ".repeat(20);
    let card = Card::default();
    card.put("/a.md", text.into_bytes());
    let all = read(&card, "/a.md");
    let set = Hold::Flat.set(false, false);
    let mut at = Some(Spot::default());
    let mut lines = 0;
    while let Some(p) = at.and_then(|s| all.page(&t, &set, s).unwrap()) {
        for r in &p.rows {
            let leaf = all.leaf(r.spot).unwrap();
            let wide: i32 = leaf.text[r.row.bytes.clone()]
                .char_indices()
                .map(|(i, c)| {
                    let at = r.row.bytes.start + i;
                    let strong = leaf.runs.iter().any(|q| q.0.contains(&at) && lay::is_bold(q.1));
                    t.letter(if strong { Font::Bold } else { Font::Body }, c)
                })
                .sum();
            assert!(wide as f32 + r.row.x <= set.wide, "{wide}");
            lines += 1;
        }
        at = p.to;
    }
    assert!(lines > 20);
}
/// The head of a picture, which is enough to know how large it is
fn head(w: u32, h: u32) -> Vec<u8> {
    let mut d = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    d.extend([&w.to_be_bytes()[..], &h.to_be_bytes(), &[8, 0, 0, 0, 0]].concat());
    d.extend(ft_base::crc32(0, &d[12..]).to_be_bytes());
    d.extend([0; 64]);
    d
}
/// Slides: two on a page, one on each screen, and enlarged one is read after the other. A page that stands is alone.
#[test]
fn pictures_that_lie_across() {
    let card = card();
    let (broad, high) = (head(1600, 900), head(700, 1000));
    let pages = [&high, &broad, &broad, &broad, &high, &broad, &broad];
    let names: Vec<_> = (0..7).map(|i| format!("{i}.png")).collect();
    let files: Vec<_> = names.iter().map(|n| &**n).zip(pages.iter().map(|p| &p[..])).collect();
    card.put("/Comics/slides.cbz", zip(&files));
    let mut d = Table::reading(card, "/Comics/slides.cbz");
    let on = |d: &Table| d.held().plates().iter().map(|p| p.0).collect::<Vec<_>>();
    let all = [vec![0], vec![1, 2], vec![3], vec![4], vec![5, 6]];
    for (i, want) in all.iter().enumerate() {
        if i > 0 {
            d.press(Keys::A);
        }
        assert_eq!(on(&d), *want);
    }
    // going back the pairs may be others, and at the first one something comes twice
    for want in [vec![4], vec![2, 3], vec![1, 2], vec![0]] {
        d.press(Keys::LEFT);
        assert_eq!(on(&d), want);
    }
    // enlarged: four pieces of the one that stands, then two of each that lies
    d.press(Keys::X);
    for want in [(0, 0), (0, 0), (0, 0), (0, 0), (1, 0), (1, 0), (1, 1), (1, 1), (3, 0)] {
        assert_eq!((on(&d)[0], d.page.which), want);
        d.press(Keys::A);
    }
    d.press(Keys::B);
    // on its side: two that stand beside each other, one that lies over both pages
    d.page.open.as_mut().unwrap().state.rotation = 1;
    d.page.open.as_mut().unwrap().jump(Place::default());
    d.wait(60);
    for want in [vec![0], vec![1], vec![2], vec![3], vec![4], vec![5]] {
        assert_eq!(on(&d), want);
        d.press(Keys::A);
    }
    // enlarged there: the last corner of it can be reached, with the cross as this hand sees it, and with the pen
    d.press(Keys::X);
    let size = held::zoomed((1600, 900), Hold::Left);
    assert!(d.page.zoom.0 && size.w > 900.0);
    (0..200).for_each(|_| d.frame(None, Keys(Keys::DOWN.0 | Keys::LEFT.0)));
    assert_eq!(d.page.at, (480.0 - size.w, 320.0 - size.h));
    d.frame(Some((100.0, 20.0)), Keys(0));
    (0..20).for_each(|n| d.frame(Some((100.0, 20.0 + n as f32 * 10.0)), Keys(0)));
    d.frame(None, Keys(0));
    assert_eq!(d.page.at, (480.0 - size.w + 190.0, 320.0 - size.h));
    d.leave();
}
/// A picture becomes a little smaller before it leaves a hole on this half of the page.
#[test]
fn pictures_fit_in() {
    let t = letters();
    let set = Hold::Flat.set(false, false);
    let words = |n: usize| format!("<p>{}</p>", "word ".repeat(n));
    for lines in 0..12 {
        let mut leaf = open::Leaf { text: String::new(), last: true, ..Default::default() };
        let par = |leaf: &mut open::Leaf, kind, text: &str| {
            let from = leaf.text.len();
            leaf.text += text;
            leaf.pars.push(open::Par { kind, bytes: from..leaf.text.len(), goes_on: false });
            leaf.text += "\n";
        };
        (0..lines).for_each(|_| par(&mut leaf, ft_books::Kind::Body, "A line."));
        par(&mut leaf, ft_books::Kind::Picture(7), "[p]");
        par(&mut leaf, ft_books::Kind::Body, &words(60));
        leaf.sizes.push((7, (544, 340)));
        let mut all = Text::default();
        all.chapters = 1;
        all.add(leaf, Place::default());
        let page = all.page(&t, &set, Spot::default()).unwrap().unwrap();
        let put = page.rows.iter().find(|r| matches!(r.row.what, super::lay::What::Picture(..))).unwrap();
        let super::lay::What::Picture(_, (w, h)) = put.row.what else { panic!() };
        assert!(put.y + h <= set.tall[put.column] && (w / h - 1.6).abs() < 0.05, "{lines}");
        assert_eq!(put.column, (lines as f32 * set.line + 0.55 * 170.0 + 8.0 > set.tall[0]) as usize, "{lines}");
    }
}
/// The picture of a book comes over its boards, and the title in gold does not vanish in one frame.
#[test]
fn a_cover_comes_softly() {
    let mut d = Table::new(card());
    let mut seen = Vec::new();
    for _ in 0..400 {
        d.wait(1);
        let Some(id) = d.page.open.as_ref().and_then(|h| h.info.as_ref()?.cover) else { continue };
        if d.page.pics.get(id).is_some() {
            seen.push(d.page.pics.over(id));
        }
    }
    assert!(seen.len() > 20 && seen[0] < 0.3 && seen.last() == Some(&1.0), "{:?}", &seen[..seen.len().min(9)]);
    assert!(seen.windows(2).all(|w| (0.0..0.3).contains(&(w[1] - w[0]))));
}
/// A comic that lies there closed is ready to be read: its page is sharp in the moment in which it is opened.
#[test]
fn a_comic_is_ready() {
    let mut d = Table::new(card());
    d.wait(60);
    for _ in 0..20 {
        if d.page.open.as_ref().is_some_and(|h| h.is_comic()) {
            break;
        }
        d.press(Keys::RIGHT);
        d.wait(60);
    }
    d.wait(400);
    let id = d.held().plates()[0].1;
    assert!(!d.page.on && d.page.pics.get(id).is_some_and(|s| s.h > 400));
    assert!(!d.held().waits(), "and then there is nothing left to draw");
    d.press(Keys::A);
    assert!(d.page.on);
    d.leave();
}
#[test]
fn batang_shows_both_kinds_of_emphasis() {
    use ft_draw::{Cmd, Tex};
    use ft_view::model::Setting;
    let card = Arc::new(Card::default());
    card.put("/Books/test.md", b"**B** *I*".to_vec());
    let mut d = Table::reading(card, "/Books/test.md");
    d.letters.add(Font::Bold, include_bytes!("../../../../assets/fonts/bold.ftf").to_vec()).unwrap();
    d.demo.status.wide = true;
    d.demo.settings[Setting::Wide as usize] = 1;
    d.wait(800);
    let data = include_bytes!("../../../../assets/fonts/batang.ftf");
    let m = Moment { model: &d.demo, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
    let mut l = List::default();
    for _ in 0..8 {
        d.letters.begin();
        l.clear(Rgba::WHITE);
        d.page.top(&m, &mut l, &mut d.letters);
        let Some(n) = d.letters.wants().into_iter().find(|n| n.is_batang()) else { break };
        d.letters.give(n, data[n.at as usize..][..n.len as usize].to_vec());
    }
    let mut heavy = false;
    let mut italic = false;
    for cmd in &l.cmds {
        if let Cmd::Tris { tex, first, count, .. } = *cmd {
            if !(Tex::letters(0)..=Tex::letters(7)).contains(&tex) {
                continue;
            }
            let v = &l.verts[first as usize..][..count as usize];
            italic |= v.chunks_exact(6).any(|q| q[0].x > q[1].x);
            heavy |= v
                .chunks_exact(6)
                .zip(v.chunks_exact(6).skip(1))
                .any(|(a, b)| a.iter().zip(b).all(|(a, b)| (a.x + 8, a.y, a.u, a.v) == (b.x, b.y, b.u, b.v)));
        }
    }
    assert!(heavy && italic, "second stroke {heavy}, slant {italic}");
}
#[test]
fn reading_face_is_optional_and_remembered() {
    use ft_view::model::Setting;
    let mut d = Table::reading(card(), "/Books/a.epub");
    assert!(!d.letters.wants().iter().any(|n| n.is_batang()));
    d.demo.status.wide = true;
    d.demo.settings[Setting::Wide as usize] = 1;
    d.press(Keys::Y);
    assert!(d.letters.wants().iter().any(|n| n.is_batang()));
    assert!(!d.letters.batang && !d.page.dots);
    let (_, acts) = d.page.sheet.as_ref().unwrap();
    let which = acts.iter().position(|&a| a == Act::Face).unwrap();
    let before = d.at();
    for _ in 0..which {
        d.press(Keys::DOWN);
    }
    d.press(Keys::A);
    assert!(d.page.dots);
    assert_eq!(before, d.at());
    assert_eq!(d.demo.kept(page::BOOK)[4], 1);
    d.leave();
}
#[test]
fn wide_comic_uses_the_same_cache() {
    use ft_view::model::Setting;
    let mut d = Table::new(card());
    d.demo.settings[Setting::Wide as usize] = 1;
    d.page.given(Given::File("/Comics/cat.cbz".into()));
    d.wait(400);
    let (_, id, size) = d.held().plates()[0];
    let top = |d: &mut Table| {
        let m = Moment { model: &d.demo, dt: 0., time: 0., tilt: (0., 0.), depth: 1. };
        let mut l = List::default();
        d.page.top(&m, &mut l, &mut d.letters);
        l.wide
    };
    assert!(!top(&mut d)); // An unknown machine, even with settings from another one.
    let small = d.page.pics.get(id).unwrap();
    d.demo.status.wide = true;
    d.wait(400);
    assert!(top(&mut d));
    let big = d.page.pics.get(id).unwrap();
    assert!(big.w > small.w && big.h > small.h);
    d.press(Keys::X);
    d.wait(400);
    let at = held::zoomed(size, Hold::Flat);
    let zoom = d.page.pics.get(id).unwrap();
    assert_eq!((zoom.w, zoom.h), (at.w as u16, at.h as u16));
    assert!(d.most <= 3 << 20);
    d.leave();
}
/// Enlarged pages get sharp however the console is held: there is memory for the largest one.
#[test]
fn enlarged_pages_come() {
    let mut out = vec![];
    let card = card();
    let r = Reading::new("/Comics/cat.cbz", "/Comics/cat.cbz", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&*card, (true, true), Date::default(), 0, false);
    // one that stands, one that lies
    for (id, size) in [(0, (480, 690)), (4, (900, 640))] {
        for hold in [Hold::Flat, Hold::Left] {
            let at = held::zoomed(size, hold);
            r.ask(Ask::Picture(Wanted { id, within: (at.w as u16, at.h as u16) }));
            let mut came = None;
            for _ in 0..20_000 {
                w.step(&b);
                came = came.or(r.news().into_iter().find_map(|n| match n {
                    News::Picture(_, p) => Some(p.map(|l| l.size)),
                    _ => None,
                }));
                if came.is_some() {
                    break;
                }
            }
            assert_eq!(came, Some(Ok((at.w as u16, at.h as u16))));
        }
    }
}

/// Same generated folder as the cover test. Exercise both the album and a stored CBZ member.
#[test]
#[ignore]
fn long_picture_names() {
    let dir = std::env::var_os("FT_PICTURES").unwrap();
    let card = Mem::new();
    let mut tested = 0;
    for file in std::fs::read_dir(dir).unwrap() {
        let path = file.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let bytes = std::fs::read(&path).unwrap();
        card.put(&format!("/Pictures/{name}"), bytes.clone());
        card.put("/Books/one.cbz", zip(&[(name, &bytes)]));
        let mut out = vec![];
        let r = Reading::new("/Books/one.cbz", "one.cbz", None, &mut out);
        let Some(Intent::Work(w)) = out.pop() else { panic!() };
        let b = Bench::new(&card, (true, true), Date::default(), 0, false);
        'reading: for step in 0..10_000 {
            w.step(&b);
            for n in r.news() {
                match n {
                    News::Open(_) => r.ask(Ask::Leaf(Place::default())),
                    News::Leaf(l) => {
                        let (id, _) = l.plate().unwrap_or_else(|| panic!("{name}"));
                        r.ask(Ask::Picture(Wanted { id, within: (160, 120) }));
                    }
                    News::Picture(_, p) => {
                        assert!(!p.unwrap_or_else(|e| panic!("{name} {e:?}")).tiles.is_empty());
                        tested += 1;
                        break 'reading;
                    }
                    News::Failed(e) => panic!("{name} {e:?}"),
                    _ => {}
                }
            }
            assert!(step < 9999, "{name}");
        }
    }
    let mut a = ft_photo::Album::folder("/Pictures", 1 << 20).unwrap();
    while !a.step(&card).unwrap() {}
    let all = a.finish().unwrap();
    assert!(tested >= 47);
    assert_eq!(all.len(), tested);
    for photo in all {
        let mut v = ft_photo::Viewer::new(vec![photo], 0, 3200 << 10).unwrap();
        for _ in 0..4 {
            let req = v.request(false).unwrap();
            let mut j = req.open(card.open(&v.current().path).unwrap()).unwrap();
            for _ in 0..10_000 {
                if j.step().unwrap() {
                    break;
                }
            }
            v.accept(req, j.finish());
            if v.ready(false) {
                break;
            }
        }
        assert!(v.ready(false), "{}", v.current().name());
    }
    std::println!("album and reader: {tested}")
}

#[test]
#[ignore]
fn long_prepared_books() {
    let dir = std::path::PathBuf::from(std::env::var_os("FT_KINDS").unwrap());
    let data = std::fs::read(dir.join("small.dspg")).unwrap();
    let card = Mem::new();
    card.put("/Books/test.DSPG", data);
    for name in ["pdf", "cbr", "rar", "cb7", "7z", "cbz", "zip", "cbt", "tar", "dspg"] {
        let path = format!("/Books/test.{name}");
        if name != "dspg" {
            card.put(&path, "unreadable")
        }
        let mut out = vec![];
        let r = Reading::new(&path, &path, None, &mut out);
        let Some(Intent::Work(w)) = out.pop() else { panic!() };
        let b = Bench::new(&card, (true, true), Date::default(), 0, false);
        let mut first = None;
        let mut done = false;
        for step in 0..10_000 {
            w.step(&b);
            for n in r.news() {
                match n {
                    News::Open(i) => {
                        assert_eq!(i.lengths, [1, 1]);
                        r.ask(Ask::Leaf(Place::default()))
                    }
                    News::Leaf(l) => {
                        let (id, size) = l.plate().unwrap();
                        assert_eq!(size, (100, 72));
                        r.ask(Ask::Picture(Wanted { id, within: size }));
                    }
                    News::Picture(w, p) => {
                        let p = p.unwrap();
                        if w.id == 0 {
                            first = Some(p.tiles);
                            r.ask(Ask::Leaf(Place { chapter: 1, offset: 0 }));
                        } else {
                            assert_ne!(first.take().unwrap(), p.tiles);
                            done = true;
                            break;
                        }
                    }
                    News::Failed(e) => panic!("{name} {e:?}"),
                    _ => {}
                }
            }
            if done {
                break;
            }
            assert!(step < 9999);
        }
    }
}

#[test]
fn unsupported_comic_page_keeps_its_place() {
    let card = Mem::new();
    card.put("/one.cbz", zip(&[("1.HeIc", b"unknown picture")]));
    let mut out = vec![];
    let r = Reading::new("/one.cbz", "one.cbz", None, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&card, (true, true), Date::default(), 0, false);
    for _ in 0..1000 {
        w.step(&b);
        for n in r.news() {
            match n {
                News::Open(_) => r.ask(Ask::Leaf(Place::default())),
                News::Leaf(l) => {
                    let (id, within) = l.plate().unwrap();
                    r.ask(Ask::Picture(Wanted { id, within }));
                }
                News::Picture(_, Err(e)) => {
                    for w in [&ENGLISH, &KOREAN] {
                        assert_eq!(super::print::no_picture(e, w), "HEIC");
                    }
                    return;
                }
                News::Failed(e) => panic!("{e:?}"),
                _ => {}
            }
        }
    }
    panic!("missing comic page");
}
/// A note that either edition stuck on a page shows itself there and nowhere else, unfolds, and lies on the desk when it is taken.
#[test]
fn notes_on_a_page() {
    let card = card();
    let story = card.mem.read("/Books/a.epub", 1 << 20).unwrap();
    card.put("/Books/A story.epub", story);
    let on = |file: &str, song: &str, at: u32| {
        format!("[{file}]\nkind=sticky\ndate=2026-12-20 09:00\npin=page\nat={at}\nsong={song}\ntitle=x\n")
    };
    let dsi = format!("{}/2026-11", ft_drawer::store::Place::Dsi.root());
    card.put(&format!("{dsi}/1120-0900.txt"), b"far in".to_vec());
    card.put(&format!("{dsi}/1121-0900.txt"), b"second chapter".to_vec());
    let ini = on("1120-0900.txt", "/books/B.TXT", 700) + &on("1121-0900.txt", "/Books/A story.epub", 1 << 21 | 3);
    card.put(&format!("{dsi}/month.ini"), ini.into_bytes());

    let mut d = Table::reading(card.clone(), "/Books/b.txt");
    d.wait(60);
    let seen = |d: &Table| {
        let p = d.held().now().unwrap();
        d.page.notes.all_on(p)
    };
    let mut pages = 0;
    while seen(&d).is_empty() {
        d.press(Keys::A);
        pages += 1;
        assert!(pages < 9, "it is on no page");
    }
    let p = d.held().now().unwrap();
    assert!((p.from.offset..=p.until.offset).contains(&700));
    // the pen on its strip unfolds it, beside it the page turns
    d.tap((307.0, 22.0));
    d.wait(30);
    assert!(d.page.notes.is_open());
    let here = d.at();
    d.press(Keys::B);
    assert!(!d.page.notes.is_open() && d.page.on && d.at() == here);
    d.tap((307.0, 22.0));
    d.wait(30);
    d.tap((160.0, 100.0));
    d.wait(3);
    let file = format!("{dsi}/1120-0900.txt");
    assert_eq!(d.page.wants(), Some(Want::Page(page::STICKY, Given::File(file))));
    // and with the buttons a new one for this page
    d.page.notes.fold();
    d.press(Keys::Y);
    let (sheet, acts) = d.page.sheet.as_ref().unwrap();
    assert!(sheet.choices.len() <= 10);
    let line = acts.iter().position(|a| *a == Act::Note).unwrap();
    (0..line).for_each(|_| d.press(Keys::DOWN));
    d.press(Keys::A);
    let Some(Want::Page(page::STICKY, Given::Page { path, at, .. })) = d.page.wants() else { panic!() };
    assert!(path == "/Books/b.txt" && (at.0..=at.1).contains(&700));
    d.leave();

    // chapters have their number in front of the place
    let mut d = Table::reading(card, "/Books/A story.epub");
    d.wait(60);
    let p = Place { chapter: 1, offset: 3 };
    assert_eq!(notes::number(d.held(), p), Some(1 << 21 | 3));
    assert!(seen(&d).is_empty());
    d.page.open.as_mut().unwrap().jump(p);
    d.wait(60);
    assert_eq!(seen(&d).len(), 1);
    d.leave();
}

/// Two generations of what is remembered of this book, each with one corner more. Which file does not answer, what it says then
fn half_remembered(silent: u32) -> (Arc<Card>, find::Book, State) {
    let c = card();
    let path = "/Books/b.txt";
    let book = find::Book { path: path.into(), size: c.size(path).unwrap() as u32 };
    c.make_dir("/3ds").unwrap();
    c.make_dir("/3ds/Fliptune").unwrap();
    let mut old = State::default();
    for offset in [1, 2] {
        old.marks.push(Place { chapter: 0, offset });
        old.last = Place { chapter: 0, offset };
        old.save(&*c, book.key()).unwrap();
    }
    c.silent.store(silent, Relaxed);
    (c, book, old)
}
#[test]
fn a_book_opens_though_one_file_of_its_bookmarks_never_answers() {
    for silent in 1..=3 {
        let (c, book, old) = half_remembered(silent);
        let mut d = Table::new(c.clone());
        d.page.given(Given::File(book.path.clone()));
        d.wait(100);
        assert!(d.held().now().is_some(), "no page, silent {silent}");
        assert_eq!(d.held().state.marks.len(), [0, 2, 1, 0][silent as usize]);
        assert!(!d.held().unkept(), "nothing was done yet");
        d.press(Keys::RIGHT);
        d.wait(1000);
        assert!(d.held().unkept() && !d.page.unsaved(), "it says so, and does not keep anybody waiting");
        d.leave();
        c.silent.store(0, Relaxed);
        assert_eq!(State::load(&*c, book.key()).unwrap(), old, "written over what gave no answer, silent {silent}");
    }
}
#[test]
fn bookmarks_that_answer_late_come_together_with_the_new_ones() {
    for (silent, read_on) in [(1, false), (2, false), (3, false), (1, true), (2, true), (3, true)] {
        let (c, book, old) = half_remembered(silent);
        let mut d = Table::new(c.clone());
        d.page.given(Given::File(book.path.clone()));
        d.wait(100);
        assert!(d.held().now().is_some());
        if read_on {
            d.press(Keys::RIGHT);
            d.press(Keys::RIGHT);
            assert!(d.page.open.as_mut().unwrap().mark());
        }
        let at = d.at();
        c.silent.store(0, Relaxed);
        d.wait(1000);
        assert!(d.held().now().is_some() && !d.held().unkept(), "silent {silent}, read on {read_on}");
        assert_eq!(d.at(), if read_on { at } else { old.last }, "silent {silent}, read on {read_on}");
        d.leave();
        let kept = State::load(&*c, book.key()).unwrap();
        assert!(old.marks.iter().all(|m| kept.marks.contains(m)), "a corner is lost: {kept:?}");
        assert_eq!((kept.last, kept.marks.len()), if read_on { (at, 3) } else { (old.last, 2) });
    }
}

#[test]
fn a_late_file_cannot_revive_a_removed_corner_or_evict_a_newer_one() {
    let (c, book, _) = half_remembered(0);
    let latest =
        State { marks: (10..18).map(|offset| Place { chapter: 0, offset }).collect(), paper: 2, ..State::default() };
    latest.save(&*c, book.key()).unwrap();
    c.silent.store(1, Relaxed);
    let mut d = Table::new(c.clone());
    d.page.given(Given::File(book.path.clone()));
    d.wait(100);
    assert_eq!(d.held().state.marks.len(), 2);
    d.press(Keys::RIGHT);
    c.silent.store(0, Relaxed);
    d.wait(1000);
    d.leave();
    let kept = State::load(&*c, book.key()).unwrap();
    assert_eq!(kept.marks, latest.marks);
    assert_eq!(kept.paper, latest.paper);
}

#[test]
fn unfolding_a_corner_while_one_file_is_silent_sticks() {
    let (c, book, _) = half_remembered(1);
    let mut d = Table::new(c.clone());
    d.page.given(Given::File(book.path.clone()));
    d.wait(100);
    assert!(d.page.open.as_mut().unwrap().mark());
    assert!(d.held().state.marks.is_empty());
    c.silent.store(0, Relaxed);
    d.wait(1000);
    d.leave();
    assert!(State::load(&*c, book.key()).unwrap().marks.is_empty());
}

#[test]
fn scanned_pdf_keeps_text_edition_sticky_positions() {
    let card = card();
    let path = "/Books/scan.pdf";
    let s = "q 200 0 0 300 0 0 cm /A Do Q BT 3 Tr (words) Tj ET";
    let mut pdf = format!(
        "%PDF-1.7\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n\
         2 0 obj << /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [0 0 200 300] >> endobj\n\
         5 0 obj << /Length {} >> stream\n{s}\nendstream endobj\n\
         6 0 obj << /Type /XObject /Subtype /Image /Width 2 /Height 3 /ColorSpace /DeviceGray \
         /BitsPerComponent 8 /Length 6 >> stream\nabcdef\nendstream endobj\n",
        s.len()
    );
    for i in [3, 4] {
        pdf.push_str(&format!(
            "{i} 0 obj << /Type /Page /Parent 2 0 R /Contents 5 0 R /Resources << /XObject << /A 6 0 R >> >> >> endobj\n"
        ));
    }
    card.put(path, pdf.into_bytes());
    let folder = format!("{}/2026-11", ft_drawer::store::Place::Ctr.root());
    card.put(&format!("{folder}/1120-0900.txt"), b"second page".to_vec());
    let entry = format!(
        "[1120-0900.txt]\nkind=sticky\ndate=2026-11-20 09:00\npin=page\nat={}\nsong={path}\ntitle=x\n",
        (1 << 21) | 2
    );
    card.put(&format!("{folder}/month.ini"), entry.into_bytes());
    let mut d = Table::reading(card, path);
    assert!(d.held().is_comic());
    assert!(d.page.notes.all_on(d.held().now().unwrap()).is_empty());
    d.press(Keys::A);
    d.wait(60);
    assert_eq!(d.at().chapter, 1);
    assert_eq!(d.page.notes.all_on(d.held().now().unwrap()).len(), 1);
    assert_eq!(notes::number(d.held(), d.at()), Some(1 << 21));
}

#[test]
fn a_closed_text_book_has_its_first_page_and_a_new_choice_drops_it() {
    let card = Arc::new(Card::default());
    card.put("/Books/a.txt", sample("ko/text.txt"));
    card.put("/Books/b.txt", sample("ko/text.txt"));
    let mut d = Table::new(card);
    d.wait(120);
    let first = Arc::downgrade(d.held().now().unwrap());
    assert!(!d.page.on);
    d.press(Keys::RIGHT);
    d.wait(90);
    assert!(first.upgrade().is_none());
    let page = Arc::downgrade(d.held().now().unwrap());
    d.frame(None, Keys::A);
    assert!(d.page.on && Arc::ptr_eq(d.held().now().unwrap(), &page.upgrade().unwrap()));
    assert!(d.page.turning_page());
    d.wait(40);
    assert!(!d.page.turning_page());
    d.leave();
}
