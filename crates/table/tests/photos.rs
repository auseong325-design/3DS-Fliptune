// SPDX-License-Identifier: GPL-3.0-only
//! The page of the photographs in hands that tremble, on cards that fail, with far too many pictures.
use ft_base::{
    files::{Mem, Moody, Mortal},
    Date, Files, Rng,
};
use ft_draw::{Cmd, Fill, List, Type};
use ft_table::page;
use ft_view::{
    demo::Demo,
    scene::Moment,
    toy::{Given, Toy},
    work::{Bench, Go, Work},
    Input, Intent, Keys, Setting,
};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU8, Ordering::Relaxed},
        Arc,
    },
};

macro_rules! sample {
    ($n:literal) => {
        include_bytes!(concat!("../../photo/tests/data/", $n)).as_slice()
    };
}
const NONE: Keys = Keys(0);
/// The textures that large pictures take turns on
const SHEETS: [u16; 2] = [ft_draw::Tex::page(1).0, ft_draw::Tex::page(2).0];

/// The paper that lies under a picture over the whole screen
const BLACK: u16 = ft_table::art::table::PAPER_BLACK.0;

/// A page with everything round it that it has on the console
struct Table {
    page: Box<dyn Toy>,
    demo: Demo,
    card: Arc<dyn Files>,
    works: Vec<(Work, u64)>,
    letters: Type,
    now: u64,
    /// Steps of the worker between two frames
    steps: usize,
    depth: f32,
    /// Bytes in each texture of the page
    textures: HashMap<u16, usize>,
    /// The texture of every piece that was put into one, and the frame in which it was
    parts: Vec<(u16, u64)>,
    /// The textures that the last picture of the upper screen took from
    above: Vec<u16>,
    /// There was photo paper without a picture on it
    grey: bool,
    /// What the page wrote down for the next time
    kept: Vec<String>,
}
impl Table {
    fn new(card: impl Files + 'static) -> Table {
        let mut letters = Type::new();
        use ft_draw::Font::*;
        for (f, n) in [(Small, "small"), (Body, "body"), (Bold, "bold"), (Title, "title"), (Pen, "pen")] {
            let path = format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"));
            letters.add(f, std::fs::read(path).unwrap()).unwrap();
        }
        let page = page(page::PHOTOS).unwrap();
        let (card, textures) = (Arc::new(card), HashMap::new());
        Table {
            page,
            demo: Demo::new(),
            card,
            works: vec![],
            letters,
            now: 1000,
            steps: 4,
            depth: 0.0,
            textures,
            parts: vec![],
            above: vec![],
            grey: false,
            kept: vec![],
        }
    }
    fn given(mut self, g: Given) -> Table {
        self.page.given(g);
        self
    }
    /// 16 ms. True when the page wanted to be drawn
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) -> bool {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, keys, touch, depth: self.depth, ..Input::default() };
        let m = Moment {
            model: &self.demo,
            dt: 0.016,
            time: self.now as f64 / 1000.0,
            tilt: (0.0, 0.0),
            depth: self.depth,
        };
        let mut out = vec![];
        let on = self.page.step(&m, &i, &mut out);
        if on {
            let (mut top, mut low, mut up) = (List::default(), List::default(), vec![]);
            self.page.top(&m, &mut top, &mut self.letters);
            self.page.bottom(&m, &mut low, &mut self.letters);
            self.letters.uploads();
            self.page.uploads(&mut up);
            let of = |c: &Cmd| if let Cmd::Tris { tex, .. } = c { Some(tex.0) } else { None };
            self.above = top.cmds.iter().filter_map(of).collect();
            self.grey = top.verts.iter().any(|v| v.rgba == [0xE8, 0xE6, 0xDF, 255]);
            for l in [&top, &low] {
                assert!(
                    l.verts.len() < 6_000 && l.cmds.len() < 60,
                    "{} corners, {} orders",
                    l.verts.len(),
                    l.cmds.len()
                );
            }
            for u in up {
                match u.what {
                    Fill::Make { w, h, clear, .. } => {
                        self.textures.insert(u.tex.0, w as usize * h as usize * if clear { 4 } else { 2 });
                    }
                    Fill::Drop => _ = self.textures.remove(&u.tex.0),
                    _ => {
                        assert!(self.textures.contains_key(&u.tex.0), "a part of {:?}, which is not there", u.tex);
                        self.parts.push((u.tex.0, self.now));
                    }
                }
            }
            assert!(self.textures.values().sum::<usize>() <= 4 << 20, "{:?}", self.textures);
        }
        for o in out {
            match o {
                Intent::Work(w) => self.works.push((w, 0)),
                Intent::Keep(_, k) => {
                    assert!(k.len() <= 1000);
                    self.kept.push(String::from_utf8(k).unwrap());
                }
                _ => {}
            }
        }
        self.work();
        on
    }
    /// What the worker does between two frames
    fn work(&mut self) {
        let today = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
        for _ in 0..self.steps {
            let Some(i) = self.works.iter().position(|w| w.1 <= self.now) else { break };
            let (w, _) = self.works.remove(i);
            match w.step(&Bench::new(&*self.card, (true, true), today, self.now as u32, false)) {
                Go::On => self.works.push((w, 0)),
                Go::Wait(ms) => self.works.push((w, self.now + ms as u64)),
                Go::Over => {}
            }
        }
    }
    fn wait(&mut self, frames: usize) -> usize {
        (0..frames).filter(|_| self.frame(None, NONE)).count()
    }
    fn press(&mut self, k: Keys) {
        (0..3).for_each(|_| _ = self.frame(None, k));
        self.wait(4);
    }
    /// The answer to somebody who wanted one picture
    fn answer(&mut self) -> Option<String> {
        self.page.back().then(|| match self.page.answer() {
            Given::File(f) => f,
            _ => String::new(),
        })
    }
}

/// A photograph as a camera makes it. `small`: with its own small picture in its head
fn photo(w: usize, h: usize, small: bool) -> Vec<u8> {
    let jpeg = |w: usize, h: usize| {
        let mut j = ft_image::write::Writer::new(w, h).unwrap();
        let points: Vec<u16> = (0..w * h).map(|i| (i as u16 & 31) * 0x0841).collect();
        while !j.step(&points, w, 3).unwrap() {}
        j.done()
    };
    let mut file = jpeg(w, h);
    if small {
        let t = jpeg(160, 120);
        let mut b = b"Exif\0\0II*\0\x08\0\0\0\0\0\x0e\0\0\0\x02\0".to_vec();
        for (tag, v) in [(513u16, 44u32), (514, t.len() as u32)] {
            b.extend(tag.to_le_bytes().into_iter().chain([4, 0, 1, 0, 0, 0]).chain(v.to_le_bytes()));
        }
        b.extend([0; 4].into_iter().chain(t));
        let head = [&[255, 225][..], &(b.len() as u16 + 2).to_be_bytes(), &b].concat();
        file.splice(2..2, head);
    }
    file
}
/// All kinds of pictures, and what is none
fn card() -> Mem {
    let c = Mem::new();
    c.put("/DCIM/100NIN03/HNI_0001.MPO", sample!("pair"));
    c.put("/DCIM/100NIN03/HNI_0002.JPG", sample!("side"));
    for (n, b) in [
        ("1.jpg", sample!("j")),
        ("2.png", sample!("p")),
        ("3.gif", sample!("agif")),
        ("4.png", sample!("apng")),
        ("5.webp", sample!("aweb")),
        ("6.jpg", &sample!("j")[..300]),
        ("7.bmp", b"no picture"),
        ("8.jpg", sample!("progress")),
        ("9.webp", sample!("lossy")),
        ("10.gif", sample!("g")),
    ] {
        c.put(&format!("/사진/하루/{n}"), b);
    }
    c.put(&format!("/{0}/{0}.png", "아주 긴 이름 of a folder ".repeat(7).trim()), sample!("p"));
    c.put("/Music/a/cover.jpg", sample!("j"));
    c.put("/Music/a/1.mp3", b"song".as_slice());
    c
}
/// A card that lies there as long as the test goes on
fn lay<F>(f: F) -> &'static F {
    Box::leak(Box::new(f))
}
fn all(c: &dyn Files, paths: &[String]) -> Vec<Vec<u8>> {
    paths.iter().map(|p| c.read(p, 1 << 20).unwrap_or_default()).collect()
}

#[test]
fn ten_thousand_things_at_random() {
    let (mut rng, mood) = (Rng::new(7), Arc::new(AtomicU8::new(0)));
    let (m, mem) = (mood.clone(), lay(card()));
    let before = mem.paths();
    let was = all(mem, &before);
    let make = || {
        let m = m.clone();
        let fails = move |call: &str, _: &str| match m.load(Relaxed) {
            1 => true,
            2 => call.starts_with("write"),
            _ => false,
        };
        Moody { card: mem, fails }
    };
    let keys = [Keys::A, Keys::B, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT];
    let mut t = Table::new(make());
    for k in 0..10_000 {
        if k % 1000 == 999 {
            t.demo.settings[Setting::LeftHand as usize] ^= 1;
            t.demo.settings[Setting::Letters as usize] ^= 1;
            t.demo.status.language ^= 3;
        }
        match rng.below(40) {
            0 => mood.store(rng.below(6) as u8, Relaxed),
            1 => t.depth = [0.0, 0.1, 0.5, 1.0][rng.below(4) as usize],
            2..=16 => {
                let mut at = (rng.range(0.0, 320.0), rng.range(0.0, 240.0));
                for _ in 0..rng.below(12) {
                    at = (at.0 + rng.range(-24.0, 24.0), at.1 + rng.range(-24.0, 24.0));
                    t.frame(Some(at), NONE);
                }
            }
            17..=19 => _ = t.wait(rng.below(30) as usize),
            _ => {
                let k = keys[rng.below(8) as usize];
                (0..rng.below(4)).for_each(|_| _ = t.frame(None, k));
            }
        }
        t.frame(None, NONE);
        if t.page.back() {
            t.page.leave(&mut vec![]);
            let mut up = vec![];
            t.page.uploads(&mut up);
            t = Table::new(make());
            t.depth = rng.below(2) as f32;
            t = t.given(match rng.below(4) {
                0 => Given::Choose,
                1 => Given::File("/사진/하루/3.gif".into()),
                2 => Given::File("/nowhere/3.gif".into()),
                _ => Given::Nothing,
            });
        }
    }
    // no picture was touched, and what is new lies among the stickers
    assert_eq!(all(mem, &before), was);
    let new: Vec<_> = mem.paths().into_iter().filter(|p| !before.contains(p)).collect();
    assert!(new.iter().all(|p| p.to_lowercase().starts_with("/3ds")), "{new:?}");
}
#[test]
fn two_thousand_pictures() {
    let c = Mem::new();
    let long = "사진 ".repeat(30);
    for i in 0..2000 {
        c.put(&format!("/Pictures/{long}{i}.jpg"), sample!("j"));
    }
    for i in 0..300 {
        c.put(&format!("/Pictures/{i}/{i}.png"), sample!("p"));
    }
    let mut t = Table::new(c);
    t.wait(400);
    t.press(Keys::A);
    t.wait(200);
    for k in [Keys::DOWN, Keys::A, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::B, Keys::X, Keys::UP] {
        (0..40).for_each(|_| _ = t.frame(None, k));
        t.wait(20);
    }
    // thrown with the pen
    for _ in 0..12 {
        (0..8).for_each(|i| _ = t.frame(Some((150.0, 190.0 - 22.0 * i as f32)), NONE));
        t.wait(30);
    }
    // the last push rolls on for about two seconds
    t.wait(200);
    assert_eq!(t.wait(500), 0, "it comes to rest");
}
/// Nothing is drawn as long as nothing moves.
#[test]
fn rests() {
    for (keys, name) in [
        (vec![], "envelopes"),
        (vec![Keys::A], "prints"),
        (vec![Keys::A, Keys::A], "large"),
        (vec![Keys::A, Keys::A, Keys::UP], "close"),
        (vec![Keys::A, Keys::X], "back"),
        (vec![Keys::A, Keys::Y], "slip"),
    ] {
        for depth in [0.0, 1.0] {
            let mut t = Table::new(card());
            t.depth = depth;
            t.wait(150);
            for k in keys.iter() {
                t.press(*k);
                t.wait(150);
            }
            assert_eq!(t.wait(120), 0, "{name} at {depth}");
        }
    }
}
/// The camera's envelope lies first; a finger that trembles touches what it means, and nothing rolls under it.
#[test]
fn trembles() {
    let mut rng = Rng::new(3);
    for _ in 0..40 {
        let mut t = Table::new(card()).given(Given::Choose);
        t.wait(120);
        let mut shaky = |t: &mut Table, x: f32, y: f32| {
            for _ in 0..12 {
                t.frame(Some((x + rng.range(-2.0, 2.0), y + rng.range(-2.0, 2.0))), NONE);
            }
            t.wait(80);
        };
        shaky(&mut t, 60.0, 90.0);
        shaky(&mut t, 46.0, 96.0);
        assert_eq!(t.answer(), None);
        // the eraser that says `넣기`
        shaky(&mut t, 280.0, 186.0);
        assert_eq!(t.answer().as_deref(), Some("/DCIM/100NIN03/HNI_0001.MPO"));
    }
}
#[test]
fn chosen_for_somebody() {
    let mut t = Table::new(card()).given(Given::Choose);
    t.wait(120);
    t.press(Keys::B);
    assert_eq!(t.answer().as_deref(), Some(""), "nothing was chosen");
    // a picture that cannot be opened is not given
    let mut t = Table::new(card()).given(Given::Choose);
    t.wait(120);
    t.press(Keys::RIGHT);
    t.press(Keys::RIGHT);
    t.press(Keys::A);
    t.wait(120);
    (0..6).for_each(|_| t.press(Keys::RIGHT));
    t.wait(60);
    t.press(Keys::A);
    assert_eq!(t.answer(), None);
    t.press(Keys::LEFT);
    t.press(Keys::LEFT);
    t.wait(60);
    t.press(Keys::A);
    assert!(t.answer().is_some_and(|a| a.ends_with("5.webp")));
}
/// Opened with a picture, the first way back leads out.
#[test]
fn opened_with_a_picture() {
    let mut t = Table::new(card()).given(Given::File("/사진/하루/3.gif".into()));
    t.wait(150);
    assert!(t.textures.contains_key(&SHEETS[0]) && t.above.contains(&BLACK));
    t.press(Keys::B);
    assert!(t.page.back());
}
/// Somebody asks for a picture that is no longer on the card: no other one is shown for it, and the way back leads through the
/// prints that lay round it to the envelopes. With its whole folder gone the envelopes are there at once.
#[test]
fn a_picture_that_is_gone() {
    for file in ["/DCIM/100NIN03/GONE.JPG", "/nowhere/GONE.JPG"] {
        let mut t = Table::new(card()).given(Given::File(file.into()));
        t.wait(300);
        let folder = file.starts_with("/DCIM");
        // on the mat, not over the whole screen
        assert!(!t.above.contains(&BLACK));
        assert_eq!(t.above.iter().any(|t| SHEETS.contains(t)), folder);
        t.press(Keys::B);
        t.wait(100);
        assert_eq!(t.page.back(), !folder, "{file}");
    }
}
/// Goes to the scissors with the first picture of the first envelope, and cuts something out of it.
fn cut_out(t: &mut Table) {
    t.wait(150);
    t.press(Keys::A);
    t.wait(100);
    t.press(Keys::Y);
    t.wait(20);
    // the line that cuts: `크게`, `저절로`, `스티커로 오리기`
    t.press(Keys::DOWN);
    t.press(Keys::DOWN);
    t.press(Keys::A);
    t.wait(60);
    round(t);
}
/// The pen goes round something.
fn round(t: &mut Table) {
    for i in 0..=40 {
        let a = i as f32 * 0.157;
        t.frame(Some((160.0 + 40.0 * a.cos(), 84.0 + 40.0 * a.sin())), NONE);
    }
    t.wait(60);
}
fn cut_one(t: &mut Table) {
    cut_out(t);
    t.press(Keys::A);
    t.wait(120);
}
fn stickers(paths: &[String]) -> usize {
    paths.iter().filter(|p| p.contains("stamp-") && !p.ends_with(".new")).count()
}
#[test]
fn a_sticker() {
    let c = lay(card());
    let mut t = Table::new(c);
    cut_one(&mut t);
    assert_eq!(stickers(&c.paths()), 1, "{:?}", c.paths());
    assert!(!t.page.unsaved());
}
/// The current goes away anywhere in the middle of it, or the card is full: the pictures stay as they are, the sticker is whole or
/// not there, and the page says that it is not in.
#[test]
fn a_sticker_without_a_card() {
    let plain = card();
    let (before, was) = (plain.paths(), all(&plain, &plain.paths()));
    for left in [1, 2, 3, 40, 200, 900, 2000, 4000, 6000, 9000] {
        let c = lay(Mortal::new(card(), left));
        let mut t = Table::new(c);
        cut_one(&mut t);
        assert_eq!(all(&c.card, &before), was);
        if c.dead() {
            assert!(t.page.unsaved(), "{left}");
        }
        t.press(Keys::B);
        t.wait(30);
    }
    let c = lay(Moody { card: card(), fails: |call: &str, _: &str| call.starts_with("write") });
    let mut t = Table::new(c);
    cut_one(&mut t);
    assert!(t.page.unsaved() && stickers(&c.card.paths()) == 0);
}
/// A sticker that the card did not take is not lost with the way back, nor with the way out of the page.
#[test]
fn a_sticker_waits_for_the_card() {
    for out in [false, true] {
        let mood = Arc::new(AtomicU8::new(1));
        let (m, c) = (mood.clone(), lay(card()));
        let fails = move |call: &str, _: &str| m.load(Relaxed) == 1 && call.starts_with("write");
        let mut t = Table::new(Moody { card: c, fails });
        cut_one(&mut t);
        assert!(t.page.unsaved());
        t.press(Keys::B);
        t.wait(60);
        assert!(t.page.unsaved() && stickers(&c.paths()) == 0);
        if out {
            t.page.leave(&mut vec![]);
        }
        mood.store(0, Relaxed);
        for _ in 0..400 {
            if out {
                t.now += 16;
                t.work();
            } else {
                t.frame(None, NONE);
            }
        }
        assert_eq!(stickers(&c.paths()), 1);
        assert!(!t.page.unsaved());
    }
}
/// Lines drawn before the picture has been read once more, and while the one before is being cut out, count like all others.
#[test]
fn a_hurried_hand() {
    let line = |t: &mut Table, r: f32| {
        for i in 0..=12 {
            let a = i as f32 * 0.5;
            t.frame(Some((160.0 + r * a.cos(), 84.0 + r * a.sin())), NONE);
        }
        t.wait(2);
    };
    for lines in [1, 2, 3] {
        for between in [12, 60] {
            let c = lay(card());
            let mut t = Table::new(c);
            t.wait(150);
            t.press(Keys::A);
            t.wait(100);
            t.press(Keys::Y);
            t.wait(20);
            (0..2).for_each(|_| t.press(Keys::DOWN));
            t.steps = 1;
            t.press(Keys::A);
            t.wait(between);
            // the last one is much smaller than the others, and wide: that is what has to lie there
            (1..lines).for_each(|_| line(&mut t, 50.0));
            for x in [120.0, 130.0, 150.0, 170.0, 200.0, 200.0, 170.0, 150.0, 130.0, 120.0].iter().enumerate() {
                t.frame(Some((*x.1, if x.0 < 5 { 80.0 } else { 100.0 })), NONE);
            }
            t.wait(300);
            t.press(Keys::A);
            t.wait(100);
            assert_eq!(stickers(&c.paths()), 1, "{lines} {between}");
            let name = c.paths().into_iter().find(|p| p.contains("stamp-")).unwrap();
            let name = name.rsplit('/').next().unwrap();
            let page = ft_drawer::stamps::read(c, ft_drawer::store::Place::Ctr, name).unwrap();
            assert!(page.w == 64 && page.h < 34, "{lines} {between}: {} x {}", page.w, page.h);
        }
    }
}
/// The console is closed while the picture is on its way to the scissors: it is asked for again.
#[test]
fn scissors_of_a_closed_console() {
    for frames in [1, 3, 8, 30] {
        let c = lay(card());
        let mut t = Table::new(c);
        t.wait(150);
        t.press(Keys::A);
        t.wait(100);
        t.press(Keys::Y);
        t.wait(20);
        (0..2).for_each(|_| t.press(Keys::DOWN));
        t.steps = 1;
        t.press(Keys::A);
        t.wait(frames);
        let today = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
        for (w, _) in std::mem::take(&mut t.works) {
            assert!(!matches!(w.step(&Bench::new(&*t.card, (true, true), today, 0, true)), Go::On));
        }
        t.steps = 4;
        t.wait(100);
        round(&mut t);
        t.press(Keys::A);
        t.wait(60);
        assert_eq!(stickers(&c.paths()), 1, "{frames}");
    }
}
/// The first way back gives up what was cut out, not the cutting: another line can be drawn at once.
#[test]
fn back_from_a_sticker() {
    let c = lay(card());
    let mut t = Table::new(c);
    cut_out(&mut t);
    t.press(Keys::B);
    t.wait(30);
    round(&mut t);
    t.press(Keys::A);
    t.wait(60);
    assert_eq!(stickers(&c.paths()), 1);
    // now it lies in the drawer; nothing is left behind that waits
    t.press(Keys::B);
    assert!(!t.page.back() && !t.page.unsaved());
}
/// The card is out while the picture is read once more for the scissors: it comes as soon as the card is back.
#[test]
fn scissors_without_a_card() {
    let mood = Arc::new(AtomicU8::new(0));
    let (m, c) = (mood.clone(), lay(card()));
    let mut t = Table::new(Moody { card: c, fails: move |_: &str, _: &str| m.load(Relaxed) == 1 });
    t.wait(150);
    t.press(Keys::A);
    t.wait(100);
    mood.store(1, Relaxed);
    t.press(Keys::Y);
    t.wait(20);
    (0..2).for_each(|_| t.press(Keys::DOWN));
    t.press(Keys::A);
    t.wait(60);
    mood.store(0, Relaxed);
    t.wait(200);
    round(&mut t);
    t.press(Keys::A);
    t.wait(60);
    assert_eq!(stickers(&c.paths()), 1);
}
/// Opened while the card is out: the envelopes come when it is back, without anybody doing something for it.
#[test]
fn a_card_that_comes_late() {
    let mood = Arc::new(AtomicU8::new(1));
    let m = mood.clone();
    let mut t = Table::new(Moody { card: card(), fails: move |_: &str, _: &str| m.load(Relaxed) == 1 });
    t.wait(300);
    assert_eq!(t.wait(100), 0, "it rests while it waits");
    mood.store(0, Relaxed);
    t.wait(200);
    t.press(Keys::A);
    t.wait(200);
    assert!(SHEETS.iter().any(|s| t.textures.contains_key(s)));
}
/// The settings, the envelope that was open last and the folders that have pictures are known the next time.
#[test]
fn known_the_next_time() {
    let mut t = Table::new(card());
    t.wait(200);
    t.press(Keys::RIGHT);
    t.press(Keys::RIGHT);
    t.press(Keys::A);
    t.wait(100);
    let kept = t.kept.last().unwrap().clone();
    let lines: Vec<&str> = kept.split('\n').collect();
    assert_eq!(lines[..2], ["0", "/사진/하루"], "{kept}");
    assert!(lines[2..].contains(&"/사진/하루") && lines.len() == 4, "{kept}");
    // a picture that somebody else wanted to see does not take that away
    let mut t = Table::new(card()).given(Given::File("/DCIM/100NIN03/HNI_0001.MPO".into()));
    t.demo.kept.push((page::PHOTOS, kept.clone().into_bytes()));
    t.wait(100);
    t.press(Keys::Y);
    t.press(Keys::A);
    assert_eq!(*t.kept.last().unwrap(), kept.replacen('0', "5", 1));
}
/// The card comes out while the prints lie there, and goes in again.
#[test]
fn a_card_that_comes_and_goes() {
    let mood = Arc::new(AtomicU8::new(0));
    let m = mood.clone();
    let mut t = Table::new(Moody { card: card(), fails: move |_: &str, _: &str| m.load(Relaxed) == 1 });
    t.wait(120);
    t.press(Keys::RIGHT);
    t.press(Keys::A);
    t.wait(60);
    mood.store(1, Relaxed);
    (0..4).for_each(|_| t.press(Keys::RIGHT));
    t.press(Keys::A);
    t.wait(200);
    mood.store(0, Relaxed);
    t.press(Keys::RIGHT);
    t.wait(400);
    assert!(t.textures.contains_key(&ft_draw::Tex::page(1).0));
    t.press(Keys::B);
    t.press(Keys::B);
    t.wait(60);
    t.press(Keys::B);
    assert!(t.page.back());
}
/// The small pictures in the heads of the files come before the first large one is read, and the chosen one is seen above at once.
#[test]
fn small_ones_come_first() {
    let prints = ft_draw::Tex::page(0).0;
    let c = Mem::new();
    let file = photo(1600, 1200, true);
    (0..12).for_each(|i| c.put(&format!("/Pictures/{i}.jpg"), file.clone()));
    let mut t = Table::new(c);
    t.steps = 1;
    // opened at the very moment at which its own two prints are there
    while t.parts.iter().filter(|p| p.0 == prints).count() < 3 {
        t.wait(1);
        assert!(t.now < 5000);
    }
    t.press(Keys::A);
    t.parts.clear();
    t.wait(1);
    // the first two have been seen on the envelope: one of them stands above, enlarged, before anything was read
    let begin = t.now;
    while !t.above.contains(&prints) {
        t.wait(1);
        assert!(t.now - begin < 400, "the upper screen stays empty");
    }
    assert!(!t.above.iter().any(|&t| SHEETS.contains(&t)));
    t.wait(1500);
    assert!(t.above.iter().any(|t| SHEETS.contains(t)));
    // the large one is read in many steps after its small one; the prints did not wait for them
    let ninth = t.parts.iter().filter(|p| p.0 == prints).nth(8).unwrap().1;
    let whole = t.parts.iter().filter(|p| SHEETS.contains(&p.0)).nth(1).unwrap().1;
    assert!(ninth < whole, "{:?}", t.parts);
}
/// While the envelope lies there somebody looks at it for a moment; when it is opened, its prints fall out finished.
#[test]
fn prints_are_there_when_it_is_opened() {
    let prints = ft_draw::Tex::page(0).0;
    let c = Mem::new();
    let file = photo(640, 480, true);
    for folder in ["a", "b"] {
        (0..30).for_each(|i| c.put(&format!("/Pictures/{folder}/{i}.jpg"), file.clone()));
    }
    let mut t = Table::new(c);
    t.wait(400);
    assert_eq!(t.wait(100), 0, "it comes to rest");
    let many = |t: &Table| t.parts.iter().filter(|p| p.0 == prints).count();
    // another one is chosen, and a moment later opened
    t.press(Keys::RIGHT);
    t.wait(200);
    let before = many(&t);
    t.press(Keys::A);
    t.wait(8);
    assert_eq!(many(&t), before);
    assert!(t.above.contains(&prints) || t.above.iter().any(|t| SHEETS.contains(t)));
    t.wait(100);
    t.press(Keys::A);
    t.wait(100);
    assert!(t.above.iter().any(|t| SHEETS.contains(t)));
}
/// The print before is pushed away by the next one as it is: it does not lose its picture.
#[test]
fn the_print_before_keeps_its_picture() {
    let mut t = Table::new(card());
    t.wait(300);
    t.press(Keys::A);
    t.wait(300);
    for k in [Keys::RIGHT, Keys::RIGHT, Keys::RIGHT, Keys::LEFT] {
        for i in 0..20 {
            t.frame(None, if i < 3 { k } else { NONE });
            assert!(!t.grey, "{i}");
        }
    }
}
/// A print that lies on its face is turned round before it grows over the screen.
#[test]
fn from_the_back() {
    let mut t = Table::new(card());
    t.wait(300);
    t.press(Keys::A);
    t.wait(300);
    t.press(Keys::X);
    t.wait(60);
    let seen = |t: &Table| t.above.iter().any(|t| SHEETS.contains(t));
    assert!(!seen(&t));
    t.press(Keys::A);
    assert!(!seen(&t), "it changed at once");
    t.wait(60);
    assert!(seen(&t));
    // the whole screen: the way back leads to the prints, with this side up
    t.press(Keys::B);
    t.wait(60);
    assert!(seen(&t));
}
/// Two taps on an envelope open it and nothing else; a tap a little later takes the print that lies there.
#[test]
fn two_taps() {
    for (rest, large) in [(6, false), (40, true)] {
        let mut t = Table::new(card()).given(Given::Choose);
        t.wait(300);
        // where the newest print of the camera will lie
        let tap = |t: &mut Table| (0..4).for_each(|_| _ = t.frame(Some((100.0, 90.0)), NONE));
        tap(&mut t);
        t.wait(rest);
        tap(&mut t);
        t.wait(60);
        // enlarged it is seen over the whole screen; the first way back leads to the prints, or else to the envelopes
        t.press(Keys::B);
        t.wait(60);
        t.press(Keys::B);
        t.wait(60);
        assert_eq!(t.page.back(), !large);
    }
}
/// Pictures without a small one are decoded whole: the chosen one above first, its print comes out of that, and then the others.
#[test]
fn slow_ones_come_after_the_large_one() {
    let prints = ft_draw::Tex::page(0).0;
    let c = Mem::new();
    let file = photo(1600, 1200, false);
    (0..12).for_each(|i| c.put(&format!("/Pictures/{i}.jpg"), file.clone()));
    let mut t = Table::new(c).given(Given::File("/Pictures/3.jpg".into()));
    t.steps = 1;
    let begin = t.now;
    while !t.above.iter().any(|t| SHEETS.contains(t)) {
        t.wait(1);
        assert!(t.now - begin < 9000);
    }
    let there = t.now;
    t.wait(4000);
    let when: Vec<u64> = t.parts.iter().filter(|p| p.0 == prints).map(|p| p.1).collect();
    // the empty paper, the one of the large picture, and eleven more
    assert_eq!(when.len(), 13, "{when:?}");
    assert!(when[1] <= there + 100 && when[2] > there, "{there} {when:?}");
}
/// A moving note of old with a black bar on one leaf
fn moving_note() -> Vec<u8> {
    let mut leaf = vec![0x81];
    leaf.extend((0..96).map(|i| if (10..15).contains(&i) { 255 } else { 0 }));
    leaf.extend([255; 20 * 32]);
    let mut b = vec![0u8; 0x6a8 + 4];
    b[..4].copy_from_slice(b"PARA");
    b[4..8].copy_from_slice(&(12 + leaf.len() as u32).to_le_bytes());
    b[0x6a0] = 4;
    b.extend(leaf);
    b
}
/// The moving notes of old lie among the pictures with a leaf of theirs, and the flipbook opens them. A picture with the same
/// ending stays one. So does a moving picture, and the flipbooks of the drawer are opened as those notes.
#[test]
fn moving_notes() {
    let plain = [b"P6 16 16 255\n".as_slice(), &[90; 768]].concat();
    let film = || sample!("agif").to_vec();
    for (path, file, note) in [
        ("/Pictures/a.ppm", moving_note(), true),
        ("/Pictures/a.ppm", plain, false),
        ("/Pictures/a.gif", film(), false),
        ("/3ds/Fliptune/Drawer/2026-12/1225-1010.gif", film(), true),
    ] {
        let c = Mem::new();
        c.put(path, file);
        let mut t = Table::new(c);
        t.wait(300);
        t.press(Keys::A);
        t.wait(200);
        assert!(!t.grey, "there is a picture of it");
        t.press(Keys::A);
        let want = t.page.wants();
        assert_eq!(want == Some(ft_view::toy::Want::Page(page::FLIP, Given::File(path.into()))), note, "{want:?}");
    }
}
