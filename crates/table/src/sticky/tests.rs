// SPDX-License-Identifier: GPL-3.0-only
extern crate std;
use super::{leaf::Goal, *};
use ft_base::{Date, Files, Mem, Mortal};
use ft_drawer::{
    page::Page,
    sticky::{Look, LETTERS, SIZE},
    store::{Kind, Place, Song},
};
use ft_view::{
    demo::Demo,
    work::{Bench, Go},
};

const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 14, min: 5, sec: 0 };

/// The page, a hand and a worker
struct Table {
    page: Desk,
    demo: Demo,
    works: Vec<(ft_view::work::Work, u32)>,
    now: u32,
    letters: Type,
    draws: bool,
    /// The pages that were asked for
    wants: Vec<Want>,
}
impl Table {
    fn new() -> Table {
        let mut letters = Type::new();
        for (f, name) in [(Font::Small, "small"), (Font::Body, "body"), (Font::Bold, "bold"), (Font::Pen, "pen")] {
            let file = format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
            letters.add(f, std::fs::read(file).unwrap()).unwrap();
        }
        let mut demo = Demo::new();
        demo.state = ft_view::model::Playing::Paused;
        Table { page: Desk::new(), demo, works: vec![], now: 1000, letters, draws: true, wants: vec![] }
    }
    fn frame(&mut self, card: &dyn Files, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now as u64, dt: 16, keys, touch, ..Input::default() };
        let m = Moment { model: &self.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = vec![];
        let on = self.page.step(&m, &i, &mut out);
        if on && self.draws {
            let (mut l, mut up) = (<[List; 2]>::default(), vec![]);
            self.page.top(&m, &mut l[0], &mut self.letters);
            self.page.bottom(&m, &mut l[1], &mut self.letters);
            self.page.uploads(&mut up);
        }
        self.wants.extend(self.page.wants());
        for o in out {
            match o {
                Intent::Work(w) => self.works.push((w, 0)),
                o => self.demo.obey(&o),
            }
        }
        for _ in 0..12 {
            let Some(n) = self.works.iter().position(|w| w.1 <= self.now) else { break };
            let (w, _) = self.works.remove(n);
            match w.step(&Bench::new(card, (true, true), TODAY, self.now, false)) {
                Go::On => self.works.push((w, 0)),
                Go::Wait(ms) => self.works.push((w, self.now + ms)),
                Go::Over => {}
            }
        }
    }
    fn wait(&mut self, card: &dyn Files, ms: u32) {
        (0..ms / 16).for_each(|_| self.frame(card, None, Keys(0)));
    }
    fn press(&mut self, card: &dyn Files, k: Keys) {
        (0..2).for_each(|_| self.frame(card, None, k));
        self.wait(card, 64);
    }
    fn tap(&mut self, card: &dyn Files, at: (f32, f32)) {
        (0..3).for_each(|_| self.frame(card, Some(at), Keys(0)));
        self.wait(card, 64);
    }
    fn line(&mut self, card: &dyn Files, a: (f32, f32), b: (f32, f32)) {
        for i in 0..=8 {
            let k = i as f32 / 8.0;
            self.frame(card, Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), Keys(0));
        }
        self.wait(card, 64);
    }
    /// Something is drawn on the note and it is stuck on.
    fn one(&mut self, card: &dyn Files, y: f32) {
        self.line(card, (90.0, y), (220.0, y + 20.0));
        self.press(card, Keys::A);
        self.wait(card, 2600);
    }
    fn types(&mut self, card: &dyn Files, s: &str) {
        self.press(card, Keys::X);
        self.say(s);
        self.wait(card, 64);
        self.press(card, Keys::B);
    }
    /// The slip with the places, by the buttons: the first line of the one that Y brings
    fn places(&mut self, card: &dyn Files) {
        self.press(card, Keys::Y);
        assert!(matches!(self.page.menu, Some((Menu::More, _))));
        self.press(card, Keys::A);
        self.wait(card, 600);
        assert!(matches!(self.page.menu, Some((Menu::Goal, _))));
    }
    /// What the keyboard gives, without its keys
    fn say(&mut self, s: &str) {
        let l = self.page.leaf.as_mut().unwrap();
        l.words.set(s);
        self.page.touched();
    }
    fn leave(&mut self, card: &dyn Files) {
        let mut out = vec![];
        self.page.hand_in(&mut out);
        for o in out {
            if let Intent::Work(w) = o {
                self.works.push((w, 0));
            }
        }
        self.wait(card, 800);
        self.page.leave(&mut vec![]);
    }
}
fn notes(card: &dyn Files) -> Vec<Note> {
    let mut all = vec![];
    for m in store::months(card).unwrap_or_default() {
        all.extend(
            store::list(card, &m).unwrap_or_default().into_iter().filter(|n| n.kind == Kind::Sticky && !n.trash()),
        );
    }
    all.sort_by_key(|n| (n.date.seconds(), n.file.len()));
    all
}
fn page_of(card: &dyn Files, n: &Note) -> Page {
    ft_drawer::page::read(&card.read(&n.path(), 1 << 20).unwrap()).unwrap()
}
fn tin(card: &dyn Files) -> usize {
    store::list(card, "Trash").map_or(0, |t| t.len())
}

#[test]
fn who_only_looks_leaves_nothing() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 3000);
    // an empty note does not stick
    t.press(&card, Keys::A);
    t.leave(&card);
    assert!(notes(&card).is_empty() && !t.page.unsaved());
}
/// To clear a sheet takes too long for a picture of the screen.
#[test]
fn the_worker_clears_every_sheet() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.frame(&card, None, Keys(0));
    assert!(t.page.leaf.is_none() && t.page.clears.is_some());
    t.frame(&card, None, Keys(0));
    assert!(t.page.leaf.is_some() && t.page.clears.is_some());
    // and the next one is there long before it is needed
    t.frame(&card, None, Keys(0));
    assert!(t.page.spare.is_some() && t.page.clears.is_none());
}
#[test]
fn drawn_stuck_and_there_again() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    t.press(&card, Keys::DOWN);
    t.press(&card, Keys::DOWN);
    t.one(&card, 50.0);
    let all = notes(&card);
    let [n] = &all[..] else { panic!("{}", all.len()) };
    assert_eq!((n.pin, n.at, n.color, n.place), (Pin::Song, None, 2, Place::Ctr));
    assert!(!n.song.path.is_empty() && n.song.title == t.demo.now().title);
    let p = page_of(&card, n);
    assert_eq!((p.w, p.h, p.layers.len()), (SIZE.0, SIZE.1, 2 * SIZE.0 * SIZE.1));
    assert!(p.layers[SIZE.0 * SIZE.1..].iter().any(|v| v & 0x8000 != 0));
    // a new, empty one lies on the desk, the other one is above; it comes down and is changed
    assert!(t.page.leaf.as_ref().unwrap().is_empty() && t.page.here.len() == 1);
    t.press(&card, Keys::LEFT);
    t.wait(&card, 900);
    t.line(&card, (100.0, 120.0), (200.0, 120.0));
    t.press(&card, Keys::A);
    t.wait(&card, 1500);
    let again = notes(&card);
    assert_eq!((again.len(), &again[0].file), (1, &n.file), "the same note");
    let drawn = |p: &Page| p.layers.iter().filter(|v| **v & 0x8000 != 0).count();
    assert!(drawn(&page_of(&card, &again[0])) > drawn(&p));
    // another day
    let mut t = Table::new();
    t.wait(&card, 600);
    assert_eq!(t.page.here.len(), 1);
}
#[test]
fn typed_words_are_a_short_text_and_drawn_on_a_picture() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    t.types(&card, "비 오는 날\n창밖 보기");
    t.press(&card, Keys::A);
    t.wait(&card, 2600);
    let all = notes(&card);
    assert!(all.len() == 1 && all[0].file.ends_with(".txt"));
    assert_eq!(card.read(&all[0].path(), 999).unwrap(), "비 오는 날\n창밖 보기".as_bytes());
    t.press(&card, Keys::LEFT);
    t.wait(&card, 900);
    t.line(&card, (90.0, 120.0), (200.0, 130.0));
    t.press(&card, Keys::A);
    t.wait(&card, 2500);
    let all = notes(&card);
    assert!(all.len() == 1 && all[0].file.ends_with(".png"), "{all:?}");
    assert_eq!(tin(&card), 1, "the text is in the tin");
    // its words can still be changed, and the picture has them in its points for the DSi edition
    t.press(&card, Keys::LEFT);
    t.wait(&card, 900);
    let l = t.page.leaf.as_ref().unwrap();
    assert_eq!(l.words.text(), "비 오는 날\n창밖 보기");
    let p = page_of(&card, &all[0]);
    assert!(p.layers[..SIZE.0 * SIZE.1].iter().any(|v| v & 0x8000 != 0));
}
/// The longest text there is stays on the note, in every script, and so does one without a single space.
#[test]
fn long_words() {
    for s in ["가".repeat(66), "W".repeat(200), "نص ".repeat(30), "あ\n".repeat(50), "a\n\n\n\n\n\n\n\nb".into()] {
        let (card, mut t) = (Mem::new(), Table::new());
        t.wait(&card, 200);
        t.types(&card, &s);
        t.line(&card, (90.0, 120.0), (200.0, 130.0));
        t.press(&card, Keys::A);
        t.wait(&card, 1500);
        let all = notes(&card);
        assert_eq!(all.len(), 1);
        assert!(all[0].from.len() <= LETTERS * 3 + 8);
        t.press(&card, Keys::LEFT);
        t.wait(&card, 900);
        let l = t.page.leaf.as_ref().unwrap();
        assert!(l.words.text().len() <= LETTERS && s.starts_with(l.words.text().trim_end()), "{s}");
    }
}
#[test]
fn eight_and_no_more() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    (0..MOST).for_each(|i| t.one(&card, 20.0 + 12.0 * i as f32));
    assert_eq!((notes(&card).len(), t.page.here.len()), (MOST, MOST));
    t.line(&card, (90.0, 50.0), (200.0, 50.0));
    t.press(&card, Keys::A);
    t.wait(&card, 800);
    assert!(!t.page.leaf.as_ref().unwrap().is_empty(), "the ninth stays on the desk");
    // it goes somewhere else instead
    t.places(&card);
    (0..3).for_each(|_| t.press(&card, Keys::DOWN));
    t.press(&card, Keys::A);
    t.wait(&card, 400);
    t.press(&card, Keys::A);
    t.wait(&card, 1500);
    let on_lid = notes(&card).into_iter().filter(|n| n.pin == Pin::Home).count();
    assert_eq!((notes(&card).len(), on_lid), (MOST + 1, 1));
    // and all of them can be looked through, there and back
    for k in [Keys::LEFT, Keys::RIGHT] {
        for _ in 0..12 {
            t.press(&card, k);
            t.wait(&card, 700);
            assert!(t.page.leaf.is_some());
        }
    }
    t.leave(&card);
    assert_eq!(notes(&card).len(), MOST + 1, "looking changes nothing");
}
#[test]
fn a_moment_an_album_a_photograph() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    t.demo.ms = 72_500;
    t.line(&card, (90.0, 50.0), (200.0, 50.0));
    for (steps, at, album) in [(1, Some(72_500), false), (2, None, true)] {
        t.places(&card);
        // from the first line on, wherever the pencil stood
        let now = t.page.goal();
        let from = if now.at.is_some() { 1 } else { 0 };
        (from..steps).for_each(|_| t.press(&card, Keys::DOWN));
        t.press(&card, Keys::A);
        t.wait(&card, 300);
        let g = t.page.goal();
        assert_eq!((g.at, g.is_album()), (at, album), "{steps}");
    }
    t.leave(&card);
    let all = notes(&card);
    assert!(all.len() == 1 && all[0].song.path.ends_with('/'));
    // on a photograph
    let mut t = Table::new();
    t.page.given(Given::File("/DCIM/100NIN03/HNI_0001.JPG".into()));
    t.wait(&card, 600);
    assert_eq!(t.page.goal().pin, Pin::Photo);
    t.one(&card, 60.0);
    let all = notes(&card);
    let on: Vec<_> = all.iter().filter(|n| n.pin == Pin::Photo).collect();
    assert!(on.len() == 1 && on[0].song.path == "/DCIM/100NIN03/HNI_0001.JPG");
    assert_eq!((t.page.goal().pin, t.page.here.len()), (Pin::Photo, 1), "and there it is seen");
    assert_eq!(card.read("/DCIM/100NIN03/HNI_0001.JPG", 9), Err(ft_base::Error::Missing), "nothing is written there");
}
#[test]
fn thrown_away() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    t.one(&card, 50.0);
    t.one(&card, 80.0);
    t.press(&card, Keys::LEFT);
    t.wait(&card, 900);
    // by the buttons alone
    t.press(&card, Keys::Y);
    t.wait(&card, 300);
    assert!(matches!(t.page.menu, Some((Menu::More, _))));
    (0..3).for_each(|_| t.press(&card, Keys::DOWN));
    t.press(&card, Keys::A);
    t.wait(&card, 2000);
    assert_eq!((notes(&card).len(), tin(&card), t.page.here.len()), (1, 1, 1));
    // and brought back from the tin it is there again
    let gone = &store::list(&card, "Trash").unwrap()[0];
    store::restore(&card, gone).unwrap();
    let mut t = Table::new();
    t.wait(&card, 2600);
    assert_eq!(t.page.here.len(), 2);
}
/// Notes of the DSi edition, typed and drawn, are seen here and stay as they are; a changed one becomes one of ours.
#[test]
fn notes_of_the_other_edition() {
    let card = Mem::new();
    let song = {
        let t = Table::new();
        let m = Moment { model: &t.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        paint::song_of(&m, false)
    };
    let list = format!(
        "[1224-0930.png]\nkind=sticky\ndate=2026-12-24 09:30\npin=song\ncolor=3\nsong={}\ntitle={}\n\n[1224-1015.txt]\nkind=sticky\ndate=2026-12-24 10:15\npin=song\nat=31000\ncolor=1\nsong={}\n",
        song.path, song.title, song.path
    );
    card.put("/Drawer/2026-12/month.ini", list.clone().into_bytes());
    card.put("/Drawer/2026-12/1224-1015.txt", b"the drums".to_vec());
    let mut layers = vec![0u16; 2 * SIZE.0 * SIZE.1];
    layers[SIZE.0 * SIZE.1..][5000..5400].fill(0x8000 | 0x1234);
    let flat = vec![0x7fff; SIZE.0 * SIZE.1];
    let p = Page { w: SIZE.0, h: SIZE.1, flat, layers, active: 1, paper: 2, mark: 3, ..Page::default() };
    let mut png = vec![];
    p.write(&mut |b: &[u8]| {
        png.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    card.put("/Drawer/2026-12/1224-0930.png", png.clone());
    let there = notes(&card);
    assert_eq!(there.len(), 2, "{there:?}");
    let mut t = Table::new();
    t.wait(&card, 900);
    assert_eq!(t.page.here.iter().map(|n| (n.color, n.at)).collect::<Vec<_>>(), [(3, None), (1, Some(31_000))]);
    // the older one comes down and gets a line
    t.press(&card, Keys::RIGHT);
    t.wait(&card, 900);
    t.line(&card, (90.0, 120.0), (200.0, 130.0));
    t.press(&card, Keys::A);
    t.wait(&card, 2000);
    assert_eq!(card.read("/Drawer/2026-12/month.ini", 9999).unwrap(), list.into_bytes());
    assert_eq!(card.read("/Drawer/2026-12/1224-0930.png", 1 << 20).unwrap(), png);
    let all = notes(&card);
    let ours: Vec<_> = all.iter().filter(|n| n.place == Place::Ctr).collect();
    assert_eq!(ours.len(), 1);
    assert!(ours[0].date == Date { year: 2026, month: 12, day: 24, hour: 9, min: 30, sec: 0 }, "{:?}", ours[0].date);
    assert_eq!(t.page.here.len(), 2, "one of the two copies counts");
    // the other way round: what the DSi edition reads of ours
    let ini = card.read("/3ds/Fliptune/Drawer/2026-12/month.ini", 9999).unwrap().to_vec();
    let ini = std::string::String::from_utf8(ini).unwrap();
    for line in ["kind=sticky", "pin=song", "color=3"] {
        assert!(ini.contains(line), "{line} in {ini}");
    }
}
/// Whenever the power goes, a note is there as it was or as it is, and never half.
#[test]
fn the_power_goes() {
    let mut cut = 0;
    loop {
        let (card, mut t) = (Mem::new(), Table::new());
        t.draws = false;
        t.wait(&card, 100);
        t.one(&card, 40.0);
        let before = page_of(&card, &notes(&card)[0]).layers;
        t.press(&card, Keys::LEFT);
        t.wait(&card, 900);
        t.line(&card, (100.0, 120.0), (200.0, 90.0));
        let after = t.page.leaf.as_ref().unwrap().easel.canvas.layer(1).to_vec();
        let card = Mortal::new(card, cut);
        t.press(&card, Keys::A);
        t.wait(&card, 2000);
        let dead = card.dead();
        _ = store::create(&card.card, Date { year: 2026, month: 11, day: 1, ..Date::default() }, "txt");
        let there = notes(&card.card);
        assert_eq!(there.len(), 1, "{cut}");
        let now = page_of(&card.card, &there[0]).layers;
        assert!(now == before || now[SIZE.0 * SIZE.1..] == after[..], "{cut}");
        if !dead {
            break;
        }
        assert!(t.page.unsaved(), "{cut}");
        cut += if cut < 3000 { 97 } else { 611 };
    }
    assert!(cut > 1500, "{cut}");
}
#[test]
fn no_room_on_the_card_and_none_at_all() {
    let mut t = Table::new();
    let card = Mortal::new(Mem::new(), 200);
    t.wait(&card, 200);
    t.line(&card, (90.0, 50.0), (200.0, 60.0));
    t.press(&card, Keys::A);
    t.wait(&card, 3000);
    assert_eq!((t.page.unsaved(), t.page.failed(), card.dead()), (true, true, true));
    let full = card.card;
    t.wait(&full, 9000);
    assert!(!t.page.unsaved(), "saved as soon as there is room");
    assert_eq!(notes(&full).len(), 1);
}
#[test]
fn a_hand_that_trembles_draws_what_it_means() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    // a tap with a slip of the pen is a tap
    let pad = t.page.pad_at(3).middle();
    for d in [0.0, 2.0, -1.0, 1.0] {
        t.frame(&card, Some((pad.0 + d, pad.1 - d)), Keys(0));
    }
    t.wait(&card, 300);
    assert_eq!(t.page.leaf.as_ref().unwrap().color, 3);
    // the pen slides from the note over a button: nothing but the line happens
    let row = t.page.row[2].middle();
    t.line(&card, (150.0, 100.0), row);
    assert!(!t.page.leaf.as_ref().unwrap().is_empty() && t.page.up.is_none());
    // one touched and left again: neither
    t.line(&card, row, (150.0, 60.0));
    assert!(t.page.up.is_none());
}
struct Dice(u32);
impl Dice {
    fn roll(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}
#[test]
fn anything_in_any_order() {
    const KEYS: [Keys; 10] =
        [Keys::A, Keys::X, Keys::Y, Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::L, Keys::R, Keys::B];
    for seed in 1..=4 {
        let (card, mut t, mut d) = (Mem::new(), Table::new(), Dice(seed * 7919));
        card.put("/Pictures/a.png", vec![1; 300]);
        for step in 0..1250 {
            let at = (d.roll(320) as f32, d.roll(240) as f32);
            match d.roll(14) {
                0..=3 => t.press(&card, KEYS[d.roll(10) as usize]),
                4..=7 => t.tap(&card, at),
                8..=10 => t.line(&card, at, (d.roll(320) as f32, d.roll(240) as f32)),
                11 => t.wait(&card, 16 * d.roll(90)),
                12 => t.demo.obey(&Intent::Next),
                _ => {
                    let own = notes(&card).first().map(|n| n.path());
                    let what = match (d.roll(4), own) {
                        (0, _) => Given::File("/Pictures/a.png".into()),
                        (1, Some(p)) => Given::File(p),
                        (2, _) => Given::File("/gone.png".into()),
                        _ => Given::Nothing,
                    };
                    t.page.given(what);
                }
            }
            t.wants.clear();
            if t.page.back() {
                t.leave(&card);
                t.page = Desk::new();
            }
            let most = notes(&card).len();
            assert!(t.works.len() < 40, "{seed} {step} {most}");
        }
        t.leave(&card);
        t.wait(&card, 2000);
        assert!(!t.page.unsaved(), "{seed}");
        for n in notes(&card) {
            let known = ft_drawer::sticky::look(&card, &n, SIZE);
            assert!(matches!(known, Ok(Look::Words(_) | Look::Dots(_))), "{seed} {n:?}");
        }
    }
}
/// Nothing is drawn while nothing moves, with every sort of note above.
#[test]
fn what_lies_still_is_not_drawn() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 300);
    t.one(&card, 50.0);
    t.wait(&card, 2000);
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    let mut on = 0;
    for _ in 0..200 {
        t.now += 16;
        let i = Input { now: t.now as u64, dt: 16, ..Input::default() };
        on += t.page.step(&m, &i, &mut vec![]) as u32;
    }
    assert_eq!(on, 0);
}
#[test]
fn where_it_sticks() {
    let song = |p: &str| Song { path: p.into(), ..Song::default() };
    let g = |p: &str| Goal { pin: Pin::Song, at: None, till: 0, song: song(p) };
    let n = |pin, p: &str| {
        let mut n = store::create(&Mem::new(), TODAY, "txt").unwrap();
        (n.kind, n.pin, n.song) = (Kind::Sticky, pin, song(p));
        n
    };
    assert!(g("/a/b.mp3").has(&n(Pin::Song, "/A/B.MP3")));
    assert!(g("/a/b.mp3").has(&n(Pin::Song, "/a/")), "the album's is on each of its songs");
    assert!(!g("/a/").has(&n(Pin::Song, "/a/b.mp3")));
    assert!(!g("/a/b.mp3").has(&n(Pin::Photo, "/a/b.mp3")));
    assert!(Goal::lid().has(&n(Pin::Home, "")));
}
/// A page of a book: its notes are those between its two ends, and the place can be chosen again after another one.
#[test]
fn on_a_page_of_a_book() {
    let (card, mut t) = (Mem::new(), Table::new());
    let page = |at| Given::Page { path: "/Books/Sea.txt".into(), title: "Sea".into(), at };
    t.page.given(page((3000, 3900)));
    t.wait(&card, 300);
    t.one(&card, 60.0);
    t.one(&card, 90.0);
    let all = notes(&card);
    assert!(all.iter().all(|n| (n.pin, n.at, &*n.song.path) == (Pin::Page, Some(3000), "/Books/Sea.txt")));
    assert_eq!((all.len(), t.page.here.len()), (2, 2));
    // to the drawer, and back to the page
    for (line, pin) in [(3, Pin::Home), (4, Pin::Page)] {
        t.places(&card);
        let at = t.page.menu.as_ref().unwrap().1.choices.iter().position(|c| c.on).unwrap();
        let k = if at < line { Keys::DOWN } else { Keys::UP };
        (0..at.abs_diff(line)).for_each(|_| t.press(&card, k));
        t.press(&card, Keys::A);
        t.wait(&card, 400);
        assert_eq!(t.page.goal().pin, pin);
    }
    assert_eq!(t.page.here.len(), 2);
    t.leave(&card);
    // with other letters the page begins a little earlier; on the next one there is nothing
    for (at, here) in [((2800, 3500), 2), ((3500, 4400), 0)] {
        let mut t = Table::new();
        t.page.given(page(at));
        t.wait(&card, 600);
        assert_eq!(t.page.here.len(), here, "{at:?}");
        t.leave(&card);
    }
}
