// SPDX-License-Identifier: MIT
//! Pictures of the theme Lagoon CD in all its states, as shots/lagoon/*.png.
//!     cargo run --release -p ft-view --example lagoon [name]
use ft_draw::{Font, Group, List, Rect, Rgba, Tex, Type};
use ft_soft::{Chip, Image, Level, Pic};
use ft_view::{
    art,
    demo::{Demo, HOME},
    keys, kit,
    model::{Kind, Model, Playing, Setting, Shelf},
    scene::{
        crates::Crates,
        lagoon::{Lagoon, Pool},
        Moment, Scene,
    },
    skin::{at, Feel, Page, Pen, Push, Sign, Theme, LAGOON},
    words::{self, Words},
    Input, Keys, View,
};
use std::path::{Path, PathBuf};

struct Desk {
    chip: Chip,
    demo: Group,
    letters: Type,
    out: PathBuf,
    only: Option<String>,
}
impl Desk {
    fn new() -> Desk {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut chip = Chip::new();
        let group = |g: u16| {
            Group::parse(std::fs::read(root.join(format!("assets/{}.ftg", art::GROUPS[g as usize]))).unwrap()).unwrap()
        };
        let demo = group(art::DEMO);
        chip.load(art::LAGOON, &group(art::LAGOON));
        chip.load(art::DEMO, &demo);
        for g in [art::CRATES, art::CASSETTE, art::THUMBS] {
            chip.load(g, &group(g));
        }
        let mut letters = Type::new();
        for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
            .into_iter()
            .zip(["small", "body", "bold", "title", "pen"])
        {
            letters.add(f, std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let out = root.join("shots/lagoon");
        std::fs::create_dir_all(&out).unwrap();
        Desk { chip, demo, letters, out, only: std::env::args().nth(1) }
    }
    fn wants(&self, name: &str) -> bool {
        self.only.as_deref().is_none_or(|o| name.starts_with(o))
    }
    /// The cover of the song that plays, out of the group with the made-up ones
    fn cover(&mut self, i: u16) {
        let e = &self.demo.entries[i as usize];
        let small = Pic::read(e, self.demo.bytes(e));
        let n = 256;
        let points = (0..n * n).map(|k| small.at((k % n) as i64 * 128 + 64, (k / n) as i64 * 128 + 64, 0)).collect();
        let before = Pic { levels: vec![Level { w: n, h: n, points }], ..small };
        self.chip.set(Tex::COVER_OLD, before.clone());
        self.chip.set(Tex::COVER, before);
    }
    fn top(&mut self, l: &List, eye: f32) -> Image {
        self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
        assert_eq!(self.chip.missing(l), []);
        self.chip.draw(l, 400, 240, eye)
    }
    fn save(&self, name: &str, i: &Image) {
        i.save_png(&self.out.join(format!("{name}.png"))).unwrap();
    }
    fn load(&self, name: &str, l: &List, screen: f32) {
        let n = self.chip.count(l);
        println!("{name:12} {:.2} screens, {} orders, {} triangles", n.points as f32 / screen, n.orders, n.triangles);
    }
}
fn moment(d: &Demo, dt: f32, tilt: (f32, f32)) -> Moment<'_> {
    Moment { model: d, dt, time: 0.0, tilt, depth: 1.0 }
}

fn main() {
    let mut k = Desk::new();
    scene(&mut k);
    pages(&mut k);
    above(&mut k);
    boxes(&mut k);
    tour(&mut k);
}

/// Both screens as the listener sees them, driven by a hand through every page
struct Hall<'a> {
    k: &'a mut Desk,
    view: View,
    demo: Demo,
    now: u64,
    tail: &'static str,
}
impl Hall<'_> {
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) {
        self.now += 16;
        let i = Input { now: self.now, dt: 16, keys, touch, depth: 1.0, ..Input::default() };
        let mut out = vec![];
        self.view.frame(&self.demo, &i, &mut out);
        out.iter().for_each(|o| self.demo.obey(o));
        self.demo.pass(16);
        self.view.uploads().iter().for_each(|u| self.k.chip.upload(u));
    }
    fn wait(&mut self, ms: u32) {
        (0..ms.div_ceil(16)).for_each(|_| self.frame(None, Keys(0)));
    }
    fn hold(&mut self, x: f32, y: f32) {
        (0..8).for_each(|_| self.frame(Some((x, y)), Keys(0)));
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.hold(x, y);
        self.wait(500);
    }
    fn press(&mut self, k: Keys) {
        (0..3).for_each(|_| self.frame(None, k));
        self.wait(500);
    }
    fn tab(&mut self, i: usize) {
        self.tap(32.0 + 64.0 * i as f32, 14.0);
    }
    /// Another kind of shelf from the sheet under its tab
    fn kind(&mut self, i: usize) {
        self.tab(1);
        self.tap(130.0, 44.0 + 24.0 * i as f32);
    }
    fn take(&mut self, name: &str) {
        let both = [(&self.view.top, 400, "up"), (&self.view.bottom, 320, "low")].map(|(l, w, screen)| {
            assert_eq!(self.k.chip.missing(l), [], "{name}");
            self.k.load(&format!("{name}-{screen}"), l, w as f32 * 240.0);
            self.k.chip.draw(l, w, 240, 0.0)
        });
        self.k.save(&format!("tour-{name}{}", self.tail), &Image::below(&both, 4));
    }
}
fn tour(k: &mut Desk) {
    if !k.wants("tour") {
        return;
    }
    for (tail, language, large, empty) in [("", 1, 0, false), ("-en", 2, 1, false), ("-none", 1, 0, true)] {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        let fonts =
            ["small", "body", "bold", "title", "pen"].map(|n| std::fs::read(root.join(format!("{n}.ftf"))).unwrap());
        let mut demo = if empty { Demo::empty() } else { Demo::new() };
        demo.settings[Setting::Theme as usize] = LAGOON;
        demo.settings[Setting::Opening as usize] = 0;
        demo.settings[Setting::Dim as usize] = 0;
        demo.settings[Setting::Language as usize] = language;
        demo.settings[Setting::Letters as usize] = large;
        k.cover(0);
        let view = View::new(fonts.to_vec()).unwrap();
        let mut h = Hall { k, view, demo, now: 0, tail };
        h.wait(3000);
        h.take("play");
        h.hold(160.0, 134.0);
        h.take("press");
        h.wait(400);
        h.hold(200.0, 62.0);
        h.take("grab");
        h.wait(400);
        h.press(Keys::X);
        h.take("menu");
        h.press(Keys::B);
        h.tap(197.0, 216.0);
        h.take("words");
        h.press(Keys::B);
        h.tab(1);
        h.wait(1500);
        h.take("albums");
        h.press(Keys::RIGHT);
        h.press(Keys::DOWN);
        h.wait(800);
        h.take("next");
        h.tab(1);
        h.take("kinds");
        h.press(Keys::B);
        for (i, name) in [(1, "songs"), (2, "artists"), (3, "folder"), (4, "lists"), (5, "stars"), (6, "recent")] {
            h.kind(i);
            h.press(Keys::DOWN);
            h.wait(600);
            h.take(name);
        }
        h.kind(2);
        h.hold(303.0, 120.0);
        h.wait(0);
        h.hold(303.0, 126.0);
        h.take("strip");
        h.wait(300);
        h.tab(2);
        h.take("queue");
        h.tab(3);
        h.take("drawer");
        h.tab(4);
        for i in 0..4 {
            h.tap(48.0 + 75.0 * i as f32, 44.0);
            h.take(["set", "set-sound", "set-hand", "set-card"][i]);
        }
        h.tap(48.0, 44.0);
        h.tap(270.0, 74.0);
        h.take("themes");
        h.press(Keys::B);
        h.press(Keys::Y);
        h.take("search");
        for (x, y) in [(200.0, 120.0), (100.0, 120.0), (40.0, 80.0)] {
            h.tap(x, y);
        }
        h.take("found");
        h.tap(290.0, 180.0);
        h.take("show");
        h.tab(0);
        h.demo.note.replace(ft_view::demo::notes().first().cloned());
        h.demo.status.loud = 40;
        h.demo.stamp += 1;
        h.wait(600);
        h.take("note");
    }
}

/// The record boxes in the theme's clear plastic: a full one, the first, the last, while the row moves, and one record half out
fn boxes(k: &mut Desk) {
    if !k.wants("box") {
        return;
    }
    let (d, th) = (Demo::new(), Lagoon::default());
    let mut c = Crates::new();
    let mut l = List::default();
    c.step(&moment(&d, 0.0, (0.0, 0.0)));
    for (name, album) in [("box", 16), ("box-first", 0), ("box-last", 39)] {
        c.go(album);
        while c.step(&moment(&d, 1.0 / 60.0, (0.0, 0.0))).1 {}
        k.letters.begin();
        l.clear(Rgba::BLACK);
        c.draw(&moment(&d, 0.0, (0.0, 0.0)), th.dress(), &mut l, &mut k.letters);
        let i = k.top(&l, 0.0);
        k.save(name, &i);
        k.load(name, &l, 96_000.0);
        if album == 16 {
            let eyes = [k.top(&l, -1.0), k.top(&l, 1.0)];
            k.save("box-eyes", &Image::beside(&eyes, 4));
        }
    }
    c.go(20);
    let mut film = vec![];
    for i in 0..48 {
        c.step(&moment(&d, 1.0 / 60.0, (0.0, 0.0)));
        if i % 6 == 0 {
            k.letters.begin();
            l.clear(Rgba::BLACK);
            c.draw(&moment(&d, 0.0, (0.0, 0.0)), th.dress(), &mut l, &mut k.letters);
            film.push(k.top(&l, 0.0));
        }
    }
    let rows: Vec<Image> = film.chunks(4).map(|r| Image::beside(r, 4)).collect();
    k.save("box-film", &Image::below(&rows, 4));
}

/// What the screens will do with the theme, as far as pictures need it
struct Hand<'a> {
    th: &'a mut Lagoon,
    d: &'a Demo,
}
fn words(d: &Demo) -> &'static Words {
    d.words()
}
fn feel(chosen: bool, t: f32) -> Feel {
    Feel { chosen, t, ..Feel::default() }
}
const DOWN: Feel = Feel { down: true, on: false, chosen: false, off: false, t: 0.0 };
const ON: Feel = Feel { down: false, on: true, chosen: false, off: false, t: 0.0 };
const OFF: Feel = Feel { down: false, on: false, chosen: false, off: true, t: 0.0 };

impl Hand<'_> {
    fn draw(&mut self, l: &mut List, t: &mut Type, page: Page, shelf: Shelf, f: &mut dyn FnMut(&mut Lagoon, &mut Pen)) {
        l.clear(ft_draw::Rgba::BLACK);
        let m = moment(self.d, 0.0, (0.0, 0.0));
        let large = self.d.settings[Setting::Letters as usize] == 1;
        let words = words(self.d);
        let mut p = Pen {
            list: l,
            letters: t,
            words,
            m: &m,
            large,
            page,
            shelf,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: false,
            keys: ft_view::keys::Face::LATIN,
            twin: ("", 0),
            wait: ft_view::kit::STILL,
        };
        f(self.th, &mut p);
    }
    /// A list with its head, tabs and small player
    #[allow(clippy::too_many_arguments)]
    fn list(&mut self, l: &mut List, t: &mut Type, page: Page, shelf: Shelf, top: f32, chosen: u32, down: Option<u32>) {
        let d = self.d;
        self.draw(l, t, page, shelf, &mut |th, p| {
            let w = p.words;
            let places = *th.places();
            let (r, row) = (places.rows[p.large as usize], places.row[p.large as usize]);
            let heads = d.heads(if let Shelf::Album(_) = shelf { Shelf::Albums } else { shelf });
            th.ground(p, page);
            p.clip = Some(r);
            p.list.clip(p.clip);
            let n = d.rows(shelf);
            for i in 0..n {
                let y = r.y + i as f32 * row - top;
                if y + row <= r.y || y >= r.y + r.h {
                    continue;
                }
                let at = Rect::new(r.x, y, r.w, row);
                let x = d.row(shelf, i).unwrap();
                let song = matches!(x.kind, Kind::Song(_)) && page != Page::Queue;
                let push = (i == chosen && song)
                    .then(|| Push { at: places.push[p.large as usize].moved(r.x, y), feel: Feel::default() });
                p.index = i;
                let f = Feel { down: down == Some(i), ..feel(i == chosen, (i == chosen) as u32 as f32) };
                th.row(p, at, &x, f, push);
            }
            p.clip = None;
            p.list.clip(None);
            let (name, _, ms) = d.title(shelf);
            let name = match shelf {
                Shelf::Queue => w.queue,
                Shelf::Songs => w.kinds[1],
                Shelf::Artists => w.kinds[2],
                Shelf::Folder(_) => w.kinds[4],
                Shelf::Lists => w.kinds[5],
                Shelf::Stars => w.kinds[6],
                Shelf::Recent => w.kinds[7],
                _ => name,
            };
            if page != Page::Search {
                let songs = d.row(shelf, 0).is_some_and(|x| matches!(x.kind, Kind::Song(_)));
                let about = if songs { w.about(n, ms) } else { String::new() };
                th.head(p, name, &about, (page == Page::Shelf && songs).then_some([Feel::default(); 2]));
            }
            if page == Page::Queue && n > 1 {
                let r = Rect { w: places.mix.x + places.mix.w - places.all.x, ..places.all };
                th.button(p, r, w.clear, Feel::default());
            }
            if !heads.is_empty() {
                let letters: Vec<&str> = kit::marks(places.letters.h, heads).collect();
                th.letters(p, &letters, Some(1), Feel::default());
            }
            if n == 0 {
                match page {
                    Page::Queue => th.empty(p, w.no_queue, ""),
                    _ => th.empty(p, w.no_music, words::FORMATS),
                }
            }
            frame(th, p, d, page, shelf);
        });
    }
}
fn names(w: &Words, shelf: Shelf) -> [&'static str; 5] {
    let kind = match shelf {
        Shelf::Songs => 1,
        Shelf::Artists | Shelf::Artist(_) => 2,
        Shelf::Folder(_) => 4,
        Shelf::Lists | Shelf::List(_) => 5,
        Shelf::Stars => 6,
        Shelf::Recent => 7,
        _ => 0,
    };
    [w.play, w.kinds[kind], w.queue, w.drawer, w.settings]
}
fn frame(th: &mut Lagoon, p: &mut Pen, d: &Demo, page: Page, shelf: Shelf) {
    let now = [Page::Play, Page::Shelf, Page::Queue, Page::Drawer, Page::Settings];
    let tab = now.iter().position(|q| *q == page).unwrap_or(1);
    th.tabs(p, names(p.words, shelf), tab, [Feel::default(); 5]);
    if page != Page::Play {
        th.mini(p, &d.now(), Feel::default());
    }
}
fn play(th: &mut Lagoon, p: &mut Pen, d: &Demo, how: u8) {
    let w = p.words;
    th.ground(p, Page::Play);
    frame(th, p, d, Page::Play, Shelf::Albums);
    let now = d.now();
    let star = Feel { on: now.starred, ..Feel::default() };
    th.track(p, &now, (how == 1).then_some(0.7), star);
    let f = |i: u8| if how == 1 && i % 2 == 0 { DOWN } else { Feel::default() };
    let sign = if now.state == Playing::Yes { Sign::Pause } else { Sign::Play };
    th.transport(p, sign, [f(0), f(1), f(2)]);
    let small = at::SMALL;
    let [repeat, mix] = [w.repeats[d.repeat as usize], if d.shuffle { w.on } else { w.off }];
    th.small(p, small[0], w.repeat, Some(repeat), Feel { on: d.repeat > 0, down: how == 1, ..Feel::default() });
    th.small(p, small[1], w.shuffle, Some(mix), Feel { on: d.shuffle, ..Feel::default() });
    th.small(p, small[2], w.lyrics, None, if d.lyrics { Feel::default() } else { OFF });
    th.small(p, small[3], w.menu, None, f(0));
}

fn pages(k: &mut Desk) {
    let mut l = List::default();
    let mut th = Lagoon::default();
    let mut shown = |k: &mut Desk, d: &Demo, name: &str, f: &mut dyn FnMut(&mut Hand, &mut List, &mut Type)| {
        if !k.wants(name) {
            return;
        }
        f(&mut Hand { th: &mut th, d }, &mut l, &mut k.letters);
        k.load(name, &l, 76800.0);
        k.letters.uploads().iter().for_each(|u| k.chip.upload(u));
        assert_eq!(k.chip.missing(&l), []);
        let i = k.chip.draw(&l, 320, 240, 0.0);
        k.save(name, &i);
    };
    for (tail, language, large) in [("", 1, 0), ("-en", 2, 0), ("-large", 1, 1), ("-en-large", 2, 1)] {
        let mut d = Demo::new();
        d.settings[Setting::Language as usize] = language;
        d.settings[Setting::Letters as usize] = large;
        let songs = Shelf::Album(HOME);
        let mut s = |name: &str, d: &Demo, page: Page, shelf: Shelf, top: f32, chosen: u32, down: Option<u32>| {
            shown(k, d, &format!("low-{name}{tail}"), &mut |h, l, t| h.list(l, t, page, shelf, top, chosen, down));
        };
        s("album", &d, Page::Shelf, songs, 0.0, 2, Some(4));
        s("songs", &d, Page::Shelf, Shelf::Songs, 24.0 * 12.0 + 9.0, 14, None);
        s("artists", &d, Page::Shelf, Shelf::Artists, 0.0, 1, Some(3));
        s("folder", &d, Page::Shelf, Shelf::Folder(0), 0.0, 2, None);
        s("lists", &d, Page::Shelf, Shelf::Lists, 0.0, 2, None);
        s("stars", &d, Page::Shelf, Shelf::Stars, 0.0, 0, None);
        s("broken", &d, Page::Shelf, Shelf::Album(25), 24.0, 5, None);
        s("queue", &d, Page::Queue, Shelf::Queue, 0.0, 3, Some(1));
        d.search("ㅇㄹ");
        s("found", &d, Page::Search, Shelf::Found, 0.0, 1, None);
        let e = {
            let mut e = Demo::empty();
            e.settings = d.settings;
            e
        };
        s("none", &e, Page::Shelf, Shelf::Songs, 0.0, 0, None);
        s("none-queue", &e, Page::Queue, Shelf::Queue, 0.0, 0, None);

        let play_page = |d: &Demo, how: u8, h: &mut Hand, l: &mut List, t: &mut Type| {
            h.draw(l, t, Page::Play, Shelf::Albums, &mut |th, p| play(th, p, d, how));
        };
        shown(k, &d, &format!("low-play{tail}"), &mut |h, l, t| play_page(h.d, 0, h, l, t));
        let mut o = Demo::new();
        o.settings = d.settings;
        (o.repeat, o.shuffle, o.lyrics, o.state, o.at) = (2, true, false, Playing::Paused, 0);
        o.ab = (Some(30_000), Some(120_000));
        o.queue[0].song = 25 * 10 + 9;
        shown(k, &o, &format!("low-play-down{tail}"), &mut |h, l, t| play_page(h.d, 1, h, l, t));
        shown(k, &e, &format!("low-play-none{tail}"), &mut |h, l, t| play_page(h.d, 0, h, l, t));
        for (name, on) in [("tone", true), ("tone-off", false)] {
            shown(k, &d, &format!("low-{name}{tail}"), &mut |h, l, t| {
                let d = h.d;
                h.draw(l, t, Page::Settings, Shelf::Albums, &mut |th, p| tone(th, p, d, on));
            });
        }
        // a sheet on its way: its choices never stand beside the plate
        for (name, kinds) in [("menu-half", false), ("kinds-half", true)] {
            shown(k, &d, &format!("low-{name}{tail}"), &mut |h, l, t| {
                let d = h.d;
                h.draw(l, t, Page::Play, Shelf::Albums, &mut |th, p| {
                    play(th, p, d, 0);
                    sheet(th, p, kinds, 0.2);
                });
            });
        }
        shown(k, &e, &format!("low-keys-none{tail}"), &mut |h, l, t| {
            let d = h.d;
            h.draw(l, t, Page::Search, Shelf::Found, &mut |th, p| keyboard(th, p, d, false));
        });
        for (i, name) in
            ["keys", "keys-shift", "settings", "settings-2", "menu", "kinds", "words", "bubble"].iter().enumerate()
        {
            shown(k, &d, &format!("low-{name}{tail}"), &mut |h, l, t| {
                let d = h.d;
                match i {
                    0 | 1 => h.draw(l, t, Page::Search, Shelf::Found, &mut |th, p| keyboard(th, p, d, i == 1)),
                    2 | 3 => h.draw(l, t, Page::Settings, Shelf::Albums, &mut |th, p| settings(th, p, d, i == 3)),
                    4 | 5 => h.draw(l, t, Page::Play, Shelf::Albums, &mut |th, p| {
                        play(th, p, d, 0);
                        sheet(th, p, i == 5, 1.0);
                    }),
                    6 => h.draw(l, t, Page::Lyrics, Shelf::Albums, &mut |th, p| {
                        th.ground(p, Page::Lyrics);
                        let (n, row) = if p.large { (6, 28.0) } else { (8, 21.0) };
                        for (i, s) in d.lines.iter().skip(1).take(n).enumerate() {
                            let f = Feel { on: i == 3, down: i == 5, ..Feel::default() };
                            th.line(p, Rect::new(14.0, 32.0 + i as f32 * row, 292.0, row), &s.text, f);
                        }
                        frame(th, p, d, Page::Lyrics, Shelf::Albums);
                    }),
                    _ => {
                        h.list(l, t, Page::Shelf, Shelf::Artists, 0.0, 0, None);
                        let mut b = List::default();
                        h.draw(&mut b, t, Page::Shelf, Shelf::Artists, &mut |th, p| {
                            th.bubble(p, 120.0, "ㅅ", 1.0);
                            th.note(p, &p.words.note(&ft_view::demo::notes()[0]), 1.0);
                        });
                        l.lay(&b, 1.0);
                    }
                }
            });
        }
    }
}
fn keyboard(th: &mut Lagoon, p: &mut Pen, d: &Demo, shift: bool) {
    th.ground(p, Page::Search);
    let mut board = keys::Keyboard::new(!p.words.korean as usize);
    if shift {
        board.press(keys::Key::Shift, false, 1000);
        board.press(keys::Key::Shift, false, 1100);
    }
    for (i, (k, r)) in board.face().places().enumerate() {
        let (on, locked) = if k == keys::Key::Shift { board.shift() } else { (false, false) };
        let off = k == keys::Key::Go && d.rows(Shelf::Found) == 0;
        let f = Feel { on, chosen: locked, down: i == 13, off, ..Feel::default() };
        th.key(p, r, board.name(k, p.words), keys::Keyboard::kind(k), f);
        if let Some(n) = board.face().held(k) {
            th.digit(p, r, n);
        }
    }
    let text = if shift {
        "아주 길게 적어 넣은 이름이라서 칸보다 훨씬 더 긴 글자들"
    } else {
        "여름 끝"
    };
    th.typed(p, text, true, true);
    frame(th, p, d, Page::Search, Shelf::Found);
}
fn settings(th: &mut Lagoon, p: &mut Pen, d: &Demo, second: bool) {
    let w = p.words;
    th.ground(p, Page::Settings);
    let parts: [Rect; 4] = core::array::from_fn(|i| Rect::new(12.0 + 74.0 * i as f32, 31.0, 72.0, 26.0));
    let open = second as usize;
    th.parts(p, &parts, &w.parts, &core::array::from_fn(|i| if i == open { ON } else { Feel::default() }));
    let lines: Vec<(&str, Vec<&str>, usize)> = if second {
        vec![
            (w.clicks, w.click.to_vec(), 1),
            (w.eq, vec![w.eqs[4]], 0),
            (w.level, w.levels.to_vec(), 2),
            (w.opening, w.openings.to_vec(), 2),
            (w.music, vec![w.rescan], 1),
        ]
    } else {
        vec![
            (w.theme, vec!["라군 CD"], 0),
            (w.language, vec![w.system, "한국어", "English"], 0),
            (w.letters, w.sizes.to_vec(), p.large as usize),
            (w.depth, vec![w.off, "1", "2", "3", "4"], 2),
            (w.tilt, vec![w.off, w.on], 1),
        ]
    };
    for (i, (name, values, now)) in lines.iter().enumerate() {
        let at = Rect::new(10.0, 60.0 + 28.0 * i as f32, 300.0, 28.0);
        let f = vec![Feel { chosen: i == 3, ..Feel::default() }; values.len().max(1)];
        th.setting(p, at, name, values, *now, &f);
    }
    frame(th, p, d, Page::Settings, Shelf::Albums);
}
fn tone(th: &mut Lagoon, p: &mut Pen, d: &Demo, on: bool) {
    th.ground(p, Page::Settings);
    let line = Rect::new(10.0, 32.0, 300.0, 28.0);
    th.setting(p, line, p.words.eq, &[p.words.off, p.words.on], on as usize, &[Feel::default(); 2]);
    let gains = if on { [8, 6, 2, -3, -6, -2, 0, 9, 24, -24] } else { [0; 10] };
    let mut feel = [Feel::default(); 10];
    if on {
        feel[4] = Feel { chosen: true, ..DOWN };
    }
    let names = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
    th.equalizer(p, &at::EQ, &gains, &names, &feel, on);
    frame(th, p, d, Page::Settings, Shelf::Albums);
}
fn sheet(th: &mut Lagoon, p: &mut Pen, kinds: bool, t: f32) {
    let w = p.words;
    let (at, from, h, names): (Rect, Rect, f32, Vec<&str>) = if kinds {
        (Rect::new(64.0, 28.0, 132.0, 174.0), at::TABS[1], 21.0, w.kinds.to_vec())
    } else {
        let names = vec![w.to_album, w.ab, w.sleep, w.eq, w.info];
        (Rect::new(116.0, 53.0, 196.0, 148.0), at::SMALL[3], 28.0, names)
    };
    th.sheet(p, at, from, t);
    p.clip = Some(kit::unfold(at, from, t));
    p.list.clip(p.clip);
    for (i, s) in names.iter().enumerate() {
        let r = Rect::new(at.x + 4.0, at.y + 4.0 + i as f32 * h, at.w - 8.0, h);
        let f = Feel { on: i == 1, chosen: i == 2, off: !kinds && i == 4, ..Feel::default() };
        th.choice(p, r, s, f);
    }
    p.clip = None;
    p.list.clip(None);
}

fn above(k: &mut Desk) {
    let mut l = List::default();
    for (tail, language) in [("", 1), ("-en", 2)] {
        let mut d = Demo::new();
        d.settings[Setting::Language as usize] = language;
        for (name, typed) in
            [("0", "없는 이름"), ("1", "파도 소리"), ("2", "버스"), ("3", "방"), ("many", "ㅇㄹ"), ("start", "")]
        {
            let name = format!("found-{name}{tail}");
            if !k.wants(&name) {
                continue;
            }
            d.search(typed);
            let mut th = Lagoon::default();
            let n = d.rows(Shelf::Found).min(if name.contains('2') {
                2
            } else if name.contains('3') {
                3
            } else {
                99
            });
            let want = ft_text_find(typed);
            Hand { th: &mut th, d: &d }.draw(&mut l, &mut k.letters, Page::Search, Shelf::Found, &mut |th, p| {
                let rows: Vec<_> =
                    (0..n.min(6)).map(|i| d.row(Shelf::Found, i).unwrap()).map(|r| (r, want(r.name))).collect();
                th.answers(p, &rows, 0, n, Some(1));
                th.status(p, &d.status);
            });
            println!("{typed}: {n}");
            k.load(&name, &l, 96000.0);
            let i = k.top(&l, 0.0);
            k.save(&name, &i);
        }
        let wave = |f: f32, g: f32| -> Vec<u8> {
            let high = |i: f32| 128.0 + 70.0 * (i * f).sin() + 45.0 * (i * g + 1.0).sin();
            (0..96).map(|i| high(i as f32) as u8).collect()
        };
        let bands = core::array::from_fn(|i| (215.0 - 5.0 * i as f32 + 40.0 * (i as f32 * 1.9).sin()) as u8);
        let peaks = bands.map(|b: u8| b.saturating_add(26));
        let quiet = bands.map(|b| b / 9);
        for (name, waves, bands, peaks, levels) in [
            ("tone", [wave(0.35, 0.93), wave(0.31, 1.1)], bands, peaks, [236, 180]),
            ("tone-low", [vec![120; 96], vec![131; 96]], quiet, quiet, [40, 22]),
            ("tone-still", [vec![128; 96], vec![128; 96]], [0; 24], [0; 24], [0; 2]),
        ] {
            let name = format!("up-{name}{tail}");
            if !k.wants(&name) {
                continue;
            }
            let mut th = Lagoon::default();
            Hand { th: &mut th, d: &d }.draw(&mut l, &mut k.letters, Page::Play, Shelf::Albums, &mut |th, p| {
                th.spectrum(p, at::SPECTRUM, &waves[0], &waves[1], &bands, &peaks, levels);
                th.status(p, &d.status);
            });
            k.load(&name, &l, 96000.0);
            let i = k.top(&l, 0.0);
            k.save(&name, &i);
        }
        for (i, name) in ["words", "words-long", "words-cover"].iter().enumerate() {
            let name = format!("up-{name}{tail}");
            if !k.wants(&name) {
                continue;
            }
            d.cover = i == 2;
            d.search("");
            d.status.sleep = Some(25);
            d.status.charging = i == 1;
            d.status.battery = [1, 3, 5][i];
            let mut th = Lagoon::default();
            for n in 0..200 {
                let m = moment(&d, 1.0 / 60.0, (0.0, 0.0));
                th.scene().step(&m);
                if n > 20 {
                    th.scene().draw(&m, &mut l, &mut k.letters);
                    let mut p = Pen {
                        list: &mut l,
                        letters: &mut k.letters,
                        words: words(&d),
                        m: &m,
                        large: false,
                        page: Page::Play,
                        shelf: Shelf::Albums,
                        index: 0,
                        run: 0.0,
                        clip: None,
                        end: None,
                        naming: false,
                        keys: ft_view::keys::Face::LATIN,
                        twin: ("", 0),
                        wait: ft_view::kit::STILL,
                    };
                    let at = if i == 1 { 10 } else { 7 };
                    let w = |i: usize| d.lines[i].text.as_str();
                    th.lyrics(&mut p, [w(at - 1), w(at), w(at + 1)], 1.0);
                    th.status(&mut p, &d.status);
                }
            }
            k.load(&name, &l, 96000.0);
            let i = k.top(&l, 0.0);
            k.save(&name, &i);
        }
    }
}
/// The part of a name that was typed, for names that hold it as it is
fn ft_text_find(typed: &str) -> impl Fn(&str) -> Option<core::ops::Range<usize>> + '_ {
    move |name| name.to_lowercase().find(typed).map(|i| i..i + typed.len()).filter(|_| !typed.is_empty())
}

fn scene(k: &mut Desk) {
    let mut l = List::default();
    let run = |p: &mut Pool, d: &mut Demo, s: f32, tilt| {
        for _ in 0..(s * 60.0) as u32 {
            p.step(&moment(d, 1.0 / 60.0, tilt));
        }
    };
    if k.wants("play") {
        for (name, cover, tilt) in
            [("play", false, (0.0, 0.0)), ("play-cover", true, (0.0, 0.0)), ("play-tilt", false, (0.8, -0.6))]
        {
            let (mut p, mut d) = (Pool::default(), Demo::new());
            d.cover = cover;
            k.cover(0);
            run(&mut p, &mut d, 9.0, tilt);
            p.draw(&moment(&d, 0.0, tilt), &mut l, &mut k.letters);
            k.load(name, &l, 96000.0);
            let i = k.top(&l, 0.0);
            k.save(name, &i);
            let eyes = [k.top(&l, -1.0), k.top(&l, 1.0)];
            k.save(&format!("{name}-eyes"), &Image::beside(&eyes, 8));
        }
    }
    if k.wants("film") {
        let (mut p, mut d) = (Pool::default(), Demo::new());
        d.cover = true;
        run(&mut p, &mut d, 6.0, (0.0, 0.0));
        let mut all = Vec::new();
        for i in 0..12 {
            if i == 6 {
                d.state = Playing::Paused;
            }
            p.draw(&moment(&d, 0.0, (0.0, 0.0)), &mut l, &mut k.letters);
            all.push(k.top(&l, 0.0));
            run(&mut p, &mut d, 0.25, (0.0, 0.0));
        }
        let rows: Vec<Image> = all.chunks(4).map(|r| Image::beside(r, 4)).collect();
        k.save("film", &Image::below(&rows, 4));
    }
}
