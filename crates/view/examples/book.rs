// SPDX-License-Identifier: MIT
//! Pictures of the theme Pop-up Book in all its states, as shots/book/*.png.
//!     cargo run --release -p ft-view --example book [name]
use ft_draw::{Font, Group, List, Rect, Rgba, Type};
use ft_soft::{Chip, Image};
use ft_view::{
    art,
    demo::Demo,
    keys::{self, Keyboard},
    kit,
    model::{Kind, Model, Playing, Row, Shelf},
    scene::{book::Book, crates::Crates, Moment},
    skin::{at, Feel, Page, Pen, Push, Sign, Theme},
    words::{Words, ENGLISH, KOREAN},
};
use std::path::{Path, PathBuf};

/// Seen where nothing was drawn
const HOLE: Rgba = Rgba::hex(0xFF00FF);

struct Desk {
    chip: Chip,
    letters: Type,
    out: PathBuf,
    only: Option<String>,
    l: List,
    /// It is the upper screen
    top: bool,
}
impl Desk {
    fn new() -> Desk {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut chip = Chip::new();
        let group = |g: u16| {
            Group::parse(std::fs::read(root.join(format!("assets/{}.ftg", art::GROUPS[g as usize]))).unwrap()).unwrap()
        };
        for g in [art::BOOK, art::DEMO, art::CRATES] {
            chip.load(g, &group(g));
        }
        let mut letters = Type::new();
        for (f, name) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen]
            .into_iter()
            .zip(["small", "body", "bold", "title", "pen"])
        {
            letters.add(f, std::fs::read(root.join(format!("assets/fonts/{name}.ftf"))).unwrap()).unwrap();
        }
        let out = root.join("shots/book");
        std::fs::create_dir_all(&out).unwrap();
        Desk { chip, letters, out, only: std::env::args().nth(1), l: List::default(), top: true }
    }
    fn wants(&self, name: &str) -> bool {
        self.only.as_deref().is_none_or(|o| name.starts_with(o))
    }
    fn picture(&mut self, eye: f32) -> Image {
        self.letters.uploads().iter().for_each(|u| self.chip.upload(u));
        assert_eq!(self.chip.missing(&self.l), []);
        self.chip.draw(&self.l, if self.top { 400 } else { 320 }, 240, eye)
    }
    fn save(&self, name: &str, i: &Image) {
        i.save_png(&self.out.join(format!("{name}.png"))).unwrap();
    }
    fn load(&self, name: &str) {
        let n = self.chip.count(&self.l);
        let screen = if self.top { 96000.0 } else { 76800.0 };
        println!("{name:14} {:.2} screens, {} orders, {} triangles", n.points as f32 / screen, n.orders, n.triangles);
    }
}
fn moment(d: &Demo, dt: f32, tilt: (f32, f32)) -> Moment<'_> {
    Moment { model: d, dt, time: 0.0, tilt, depth: 1.0 }
}
fn run(b: &mut Book, d: &Demo, seconds: f32, tilt: (f32, f32)) {
    for _ in 0..(seconds * 60.0) as u32 {
        b.scene().step(&moment(d, 1.0 / 60.0, tilt));
    }
}

/// Draws one screen and gives the picture
#[allow(clippy::too_many_arguments)]
fn screen(
    k: &mut Desk,
    b: &mut Book,
    d: &Demo,
    w: &'static Words,
    large: bool,
    page: Page,
    top: bool,
    f: impl FnOnce(&mut Book, &mut Pen),
) -> Image {
    k.l.clear(HOLE);
    k.top = top;
    let m = moment(d, 0.0, (0.0, 0.0));
    let mut p = Pen {
        list: &mut k.l,
        letters: &mut k.letters,
        words: w,
        m: &m,
        large,
        page,
        shelf: Shelf::Songs,
        index: 0,
        run: 0.0,
        clip: None,
        end: None,
        naming: false,
        keys: ft_view::keys::Face::LATIN,
        twin: ("", 0),
        wait: ft_view::kit::STILL,
    };
    f(b, &mut p);
    k.picture(0.0)
}
const REST: Feel = Feel { down: false, on: false, chosen: false, off: false, t: 0.0 };
const DOWN: Feel = Feel { down: true, ..REST };
const ON: Feel = Feel { on: true, t: 1.0, ..REST };
const CHOSEN: Feel = Feel { chosen: true, t: 1.0, ..REST };
const OFF: Feel = Feel { off: true, ..REST };

fn tabs(b: &mut Book, p: &mut Pen, now: usize, down: Option<usize>) {
    let w = p.words;
    let feel = std::array::from_fn(|i| if down == Some(i) { DOWN } else { REST });
    b.tabs(p, [w.play, w.shelf, w.queue, w.drawer, w.settings], now, feel);
}
fn play(b: &mut Book, p: &mut Pen, grab: Option<f32>, down: bool) {
    let now = p.m.model.now();
    let hand = if down { DOWN } else { REST };
    b.ground(p, Page::Play);
    b.track(p, &now, grab, Feel { on: now.starred, ..hand });
    let sign = if now.state == Playing::Yes { Sign::Pause } else { Sign::Play };
    b.transport(p, sign, [hand; 3]);
    let w = p.words;
    let r = at::SMALL;
    b.small(
        p,
        r[0],
        w.repeat,
        Some(w.repeats[p.m.model.repeat() as usize]),
        Feel { on: p.m.model.repeat() > 0, ..hand },
    );
    b.small(
        p,
        r[1],
        w.shuffle,
        Some(if p.m.model.shuffle() { w.on } else { w.off }),
        Feel { on: p.m.model.shuffle(), ..hand },
    );
    b.small(p, r[2], w.lyrics, None, if p.m.model.lyrics().is_some() { hand } else { OFF });
    b.small(p, r[3], w.menu, None, hand);
    tabs(b, p, 0, down.then_some(2));
}
#[allow(clippy::too_many_arguments)]
fn list(
    b: &mut Book,
    p: &mut Pen,
    s: Shelf,
    first: u32,
    chosen: Option<u32>,
    down: Option<u32>,
    slide: f32,
    pushing: bool,
) {
    let page = if s == Shelf::Queue { Page::Queue } else { Page::Shelf };
    p.shelf = s;
    b.ground(p, page);
    let m = p.m.model;
    let (name, note, _) = m.title(s);
    let head = m.heads(s);
    if s == Shelf::Queue {
        let n = p.words.songs(m.rows(s));
        b.head(p, p.words.queue, &n, None);
        let r = b.places().mix;
        b.button(p, Rect::new(r.x - 16.0, r.y, r.w + 16.0, r.h), p.words.clear, REST);
    } else {
        b.head(p, name, note, Some([REST, if down.is_some() { DOWN } else { REST }]));
    }
    let i = p.large as usize;
    let (mut rows, high, push) = (b.places().rows[i], b.places().row[i], b.places().push[i]);
    let strip = b.places().letters;
    let mut gone = 0.0;
    if !head.is_empty() {
        gone = rows.x + rows.w - (strip.x - 2.0);
        rows.w -= gone;
    }
    let field = Rect::new(0.0, rows.y, 320.0, rows.h);
    p.list.clip(Some(field));
    p.clip = Some(field);
    let mut y = rows.y - slide;
    let mut i = first;
    while y < rows.y + rows.h {
        let Some(row) = m.row(s, i) else { break };
        let r = Rect::new(rows.x, y, rows.w, high);
        let feel = Feel { down: down == Some(i), ..if chosen == Some(i) { CHOSEN } else { REST } };
        let push = (chosen == Some(i) && matches!(row.kind, Kind::Song(_)) && s != Shelf::Queue).then(|| Push {
            at: push.moved(r.x - gone, r.y),
            feel: Feel { down: pushing, on: row.pushed, t: 1.0, ..REST },
        });
        p.index = i;
        b.row(p, r, &row, feel, push);
        y += high;
        i += 1;
    }
    p.list.clip(None);
    p.clip = None;
    if !head.is_empty() {
        let names: Vec<&str> = kit::marks(strip.h, head).collect();
        let now = kit::letter_of(first, head);
        b.letters(p, &names, now, REST);
        if pushing {
            b.bubble(p, strip.y + 60.0, "ㅂ", 1.0);
        }
    } else if m.rows(s) > (rows.h / high) as u32 {
        let n = m.rows(s) as f32;
        b.scroll(p, Rect::new(311.0, rows.y, 5.0, rows.h), first as f32 / n, (first as f32 + rows.h / high) / n);
    }
    b.mini(p, &m.now(), if pushing { DOWN } else { REST });
    tabs(b, p, if s == Shelf::Queue { 2 } else { 1 }, None);
}
fn search(b: &mut Book, p: &mut Pen, text: &str, korean: bool, shift: bool, down: Option<usize>) {
    let mut keyboard = Keyboard::new(!korean as usize);
    keyboard.set(text);
    b.ground(p, Page::Search);
    b.typed(p, text, korean, true);
    for (i, (key, r)) in keyboard.face().places().enumerate() {
        let f = if down == Some(i) { DOWN } else { REST };
        let on = shift && key == keys::Key::Shift;
        b.key(p, r, keyboard.name(key, p.words), Keyboard::kind(key), Feel { on, chosen: on && down.is_some(), ..f });
        if let Some(d) = keyboard.face().held(key) {
            b.digit(p, r, d);
        }
    }
    tabs(b, p, 1, None);
}
/// The answers as a list, after `보기`
fn found(b: &mut Book, p: &mut Pen) {
    p.shelf = Shelf::Found;
    let m = p.m.model;
    b.ground(p, Page::Search);
    b.typed(p, m.typed(), false, false);
    let rows = Rect::new(9.0, 60.0, 301.0, 138.0);
    for i in (0..5).filter(|&i| i != 3).chain([3]) {
        let Some(row) = m.row(Shelf::Found, i) else { continue };
        p.index = i;
        let feel = if i == 3 { CHOSEN } else { REST };
        b.row(p, Rect::new(rows.x, rows.y + 24.0 * i as f32, rows.w, 24.0), &row, feel, None);
    }
    b.scroll(p, Rect::new(310.0, rows.y, 3.0, rows.h), 0.0, 0.2);
    b.mini(p, &m.now(), REST);
    tabs(b, p, 1, None);
}
/// A made-up answer, with the place of the letters that were typed
fn answers(b: &mut Book, p: &mut Pen, d: &Demo, first: u32, chosen: Option<u32>, most: usize) {
    let typed = d.typed().to_string();
    let rows: Vec<(Row, Option<std::ops::Range<usize>>)> = (first..d.rows(Shelf::Found))
        .filter_map(|i| d.row(Shelf::Found, i))
        .take(most)
        .map(|r| (r, r.name.find(&typed).map(|a| a..a + typed.len())))
        .collect();
    b.answers(p, &rows, first, d.rows(Shelf::Found), chosen);
    let s = d.status();
    b.status(p, &s);
}

fn main() {
    let mut k = Desk::new();
    scene(&mut k);
    lower(&mut k);
    upper(&mut k);
    boxes(&mut k);
    sounds(&mut k);
}

/// How the music looks, and its tone
fn sounds(k: &mut Desk) {
    let (mut b, d) = (Book::new(), Demo::new());
    if k.wants("eq") {
        let names = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
        let mut all = Vec::new();
        for (gains, chosen, on) in [
            ([10, 14, 8, 2, -4, -6, 0, 6, 12, 9], Some((2, false)), true),
            ([24, 24, 0, 0, -24, -24, 1, -1, 3, -3], Some((4, true)), true),
            ([0; 10], None, true),
            ([6, 6, 2, 0, 0, 0, 0, 2, 4, 4], None, false),
        ] {
            all.push(screen(k, &mut b, &d, &KOREAN, false, Page::Settings, false, |b, p| {
                b.ground(p, Page::Settings);
                b.head(p, "이퀄라이저", "", None);
                let feel = std::array::from_fn(|i| match chosen {
                    Some((c, down)) if c == i => Feel { down, ..CHOSEN },
                    _ => REST,
                });
                b.equalizer(p, &at::EQ, &gains, &names, &feel, on);
                b.mini(p, &d.now(), REST);
                tabs(b, p, 4, None);
            }));
            k.load("eq");
        }
        k.save("eq", &Image::beside(&all, 8));
    }
    if k.wants("town") {
        let wave = |a: f32, f: f32| -> [u8; 96] {
            std::array::from_fn(|i| {
                let x = i as f32 / 96.0 * std::f32::consts::TAU;
                (128.0 + a * ((x * f).sin() * 0.6 + (x * f * 3.7 + 1.0).sin() * 0.3 + (x * 21.0).sin() * 0.1)) as u8
            })
        };
        let mut all = Vec::new();
        for (loud, album) in [(1.0f32, 24), (0.55, 9), (0.0, 13), (0.8, 33)] {
            let bands: [u8; 24] = std::array::from_fn(|i| {
                let i = i as f32;
                (loud * (250.0 - i * 7.0) * (0.72 + 0.28 * (i * 2.4 + loud).sin())) as u8
            });
            let peaks = bands.map(|v| if v == 0 { 0 } else { v.saturating_add(18) });
            let mut d = Demo::new();
            d.queue[d.at].song = d.songs.iter().position(|s| s.album == album).unwrap_or(0) as u32;
            run(&mut b, &d, 1.5, (0.0, 0.0));
            let (left, right) = (wave(120.0 * loud, 3.0), wave(100.0 * loud, 5.0));
            let levels = [(loud * 230.0) as u8, (loud * 180.0) as u8];
            all.push(screen(k, &mut b, &d, &KOREAN, false, Page::Play, true, |b, p| {
                b.spectrum(p, at::SPECTRUM, &left, &right, &bands, &peaks, levels);
                b.status(p, &d.status());
            }));
            k.load("town");
        }
        k.save("town", &Image::beside(&all, 8));
    }
}

/// The record boxes
fn boxes(k: &mut Desk) {
    let b = Book::new();
    let status = |k: &mut Desk, d: &Demo, w: &'static Words| {
        let (mut b, m) = (Book::new(), moment(d, 0.0, (0.0, 0.0)));
        let mut p = Pen {
            list: &mut k.l,
            letters: &mut k.letters,
            words: w,
            m: &m,
            large: false,
            page: Page::Shelf,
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
        b.status(&mut p, &d.status());
    };
    let rest = |c: &mut Crates, d: &Demo| while c.step(&moment(d, 1.0 / 60.0, (0.0, 0.0))).1 {};
    let draw = |k: &mut Desk, c: &mut Crates, d: &Demo| {
        k.l.clear(HOLE);
        k.top = true;
        c.draw(&moment(d, 0.0, (0.0, 0.0)), b.dress(), &mut k.l, &mut k.letters);
        status(k, d, &KOREAN);
    };
    for (name, mut d, album) in [
        ("box", Demo::new(), 24),
        ("box-first", Demo::new(), 0),
        ("box-last", Demo::new(), 39),
        ("box-few", Demo::crowd(3), 1),
        ("box-lone", Demo::crowd(1), 0),
        ("box-none", Demo::empty(), 0),
        ("box-english", Demo::new(), 34),
    ] {
        if !k.wants(name) {
            continue;
        }
        d.settings[1] = if name == "box-english" { 2 } else { 1 };
        let mut c = Crates::new();
        c.step(&moment(&d, 0.0, (0.0, 0.0)));
        c.go(album);
        rest(&mut c, &d);
        draw(k, &mut c, &d);
        k.load(name);
        let p = k.picture(0.0);
        k.save(name, &p);
        if name == "box" {
            let eyes = [k.picture(-1.0), k.picture(1.0)];
            k.save("box-eyes", &Image::beside(&eyes, 8));
            // Three records on, then into the next box
            let mut all = Vec::new();
            for i in 0..24 {
                if i % 2 == 0 && i < 20 {
                    c.step_by(1);
                }
                c.step(&moment(&d, 1.0 / 30.0, (0.0, 0.0)));
                draw(k, &mut c, &d);
                all.push(k.picture(0.0));
            }
            let rows: Vec<Image> =
                all.into_iter().step_by(2).collect::<Vec<_>>().chunks(4).map(|r| Image::beside(r, 4)).collect();
            k.save("box-film", &Image::below(&rows, 4));
        }
    }
    if k.wants("box-song") {
        let d = Demo::new();
        let mut c = Crates::new();
        rest(&mut c, &d);
        let mut all = Vec::new();
        for (album, name, note) in [(Some(24), "여름 끝의 버스", "오후네시"), (None, "Harbor Lane", "31곡")]
        {
            for i in 0..40 {
                k.l.clear(HOLE);
                k.top = true;
                let m = Moment { time: i as f64 / 60.0, ..moment(&d, 1.0 / 60.0, (0.0, 0.0)) };
                c.draw_one(&m, b.dress(), album, None, name, note, &mut k.l, &mut k.letters);
            }
            all.push(k.picture(0.0));
        }
        k.save("box-song", &Image::beside(&all, 8));
    }
}

/// The village in every weather, turning pages, driving
fn scene(k: &mut Desk) {
    let ids = |d: &Demo, album: usize| {
        let mut d2 = 0;
        for (i, s) in d.songs.iter().enumerate() {
            if s.album == album as u32 {
                d2 = i;
                break;
            }
        }
        d2 as u32
    };
    let song = |d: &mut Demo, album: usize, ms: u32| {
        d.queue[d.at].song = ids(d, album);
        d.ms = ms;
    };
    let draw = |k: &mut Desk, b: &mut Book, d: &Demo, tilt| {
        k.l.clear(HOLE);
        k.top = true;
        b.scene().draw(&moment(d, 0.0, tilt), &mut k.l, &mut k.letters);
    };
    if k.wants("play") {
        let all = [24, 25, 13, 5, 9, 32, 3, 33, 30, 31, 38, 7];
        for (i, album) in all.into_iter().enumerate() {
            let (mut b, mut d) = (Book::new(), Demo::new());
            d.cover = false;
            song(&mut d, album, 20_000 + 14_000 * i as u32);
            run(&mut b, &d, 1.0, (0.0, 0.0));
            draw(k, &mut b, &d, (0.0, 0.0));
            k.load(&format!("play-{album}"));
            let p = k.picture(0.0);
            k.save(&format!("play-{album}"), &p);
            if i == 0 {
                let eyes = [k.picture(-1.0), k.picture(1.0)];
                k.save("eyes", &Image::beside(&eyes, 8));
                run(&mut b, &d, 1.0, (1.0, 0.0));
                draw(k, &mut b, &d, (1.0, 0.0));
                let p = k.picture(0.0);
                k.save("tilt", &p);
            }
        }
        let (mut b, d) = (Book::new(), Demo::empty());
        run(&mut b, &d, 1.0, (0.0, 0.0));
        draw(k, &mut b, &d, (0.0, 0.0));
        let p = k.picture(0.0);
        k.save("play-none", &p);
    }
    if k.wants("sign") {
        // Every way a name is set: title and artist, and the seconds that a long one has run
        let long = "지난여름 바닷가 작은 마을에서 우리가 함께 듣던 모든 노래들의 목록";
        let (person, people) = ("김달", "The Saturday Mail Order Orchestra of the Upper Valley");
        let all = [
            ("집", person, 0.0),
            ("집", people, 0.0),
            ("A Room with Two Windows", person, 0.0),
            ("A Room with Two Windows", people, 0.0),
            ("두 번째 정거장에서 내리면 보이는 바다와 오래된 등대", person, 0.0),
            ("두 번째 정거장에서 내리면 보이는 바다와 오래된 등대", people, 0.0),
            (long, person, 0.0),
            (long, person, 2.0),
            (long, people, 4.0),
        ];
        let mut signs = Vec::new();
        for (title, artist, t) in all {
            let (mut b, mut d) = (Book::new(), Demo::new());
            song(&mut d, 7, 20_000);
            let i = d.queue[d.at].song as usize;
            (d.songs[i].name, d.songs[i].artist) = (title.into(), artist.into());
            for _ in 0..1 + (t * 60.0) as u32 {
                run(&mut b, &d, 0.017, (0.0, 0.0));
                draw(k, &mut b, &d, (0.0, 0.0));
            }
            k.load("sign");
            signs.push(k.picture(0.0));
        }
        let rows: Vec<Image> = signs.chunks(3).map(|r| Image::beside(r, 4)).collect();
        k.save("sign", &Image::below(&rows, 4));
    }
    if k.wants("turn") {
        let (mut b, mut d) = (Book::new(), Demo::new());
        run(&mut b, &d, 1.0, (0.0, 0.0));
        song(&mut d, 25, 1000);
        let mut all = Vec::new();
        for i in 0..32 {
            run(&mut b, &d, 1.0 / 60.0 + 0.001, (0.0, 0.0));
            draw(k, &mut b, &d, (0.0, 0.0));
            if i % 8 == 0 {
                k.load(&format!("turn-{i}"));
            }
            all.push(k.picture(0.0));
        }
        let some: Vec<Image> = all.into_iter().skip(1).step_by(2).collect();
        let rows: Vec<Image> = some.chunks(4).map(|r| Image::beside(r, 4)).collect();
        k.save("turn", &Image::below(&rows, 4));
    }
    if k.wants("drive") {
        let (mut b, mut d) = (Book::new(), Demo::new());
        run(&mut b, &d, 1.0, (0.0, 0.0));
        let mut all = Vec::new();
        for i in 0..12 {
            if i == 6 {
                d.state = Playing::Paused;
            }
            d.pass(1500);
            run(&mut b, &d, 0.5, (0.0, 0.0));
            draw(k, &mut b, &d, (0.0, 0.0));
            all.push(k.picture(0.0));
        }
        let rows: Vec<Image> = all.chunks(4).map(|r| Image::beside(r, 4)).collect();
        k.save("drive", &Image::below(&rows, 4));
    }
}

/// The pages of the lower screen
fn lower(k: &mut Desk) {
    let (mut b, mut d) = (Book::new(), Demo::new());
    run(&mut b, &d, 1.0, (0.0, 0.0));
    let mut shot = |k: &mut Desk, d: &Demo, name: &str, w, large, page, f: &mut dyn FnMut(&mut Book, &mut Pen)| {
        if k.wants(name) {
            let p = screen(k, &mut b, d, w, large, page, false, |b, p| f(b, p));
            k.load(name);
            k.save(name, &p);
        }
    };
    shot(k, &d, "low-play", &KOREAN, false, Page::Play, &mut |b, p| play(b, p, None, false));
    shot(k, &d, "low-play-down", &KOREAN, false, Page::Play, &mut |b, p| play(b, p, Some(0.62), true));
    d.state = Playing::Paused;
    (d.shuffle, d.repeat, d.lyrics, d.ab) = (true, 2, false, (Some(40_000), Some(120_000)));
    shot(k, &d, "low-play-en", &ENGLISH, false, Page::Play, &mut |b, p| play(b, p, None, false));
    d = Demo::new();
    let e = Demo::empty();
    shot(k, &e, "low-play-none", &KOREAN, false, Page::Play, &mut |b, p| play(b, p, None, false));
    shot(k, &d, "low-songs", &KOREAN, false, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Songs, 0, Some(2), None, 0.0, false)
    });
    shot(k, &d, "low-songs-en", &ENGLISH, true, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Songs, 330, Some(332), None, 10.0, true)
    });
    let home = Shelf::Album(24);
    shot(k, &d, "low-album", &KOREAN, false, Page::Shelf, &mut |b, p| {
        list(b, p, home, 0, Some(1), Some(3), 0.0, false)
    });
    shot(k, &d, "low-album-large", &KOREAN, true, Page::Shelf, &mut |b, p| {
        list(b, p, home, 0, Some(1), None, 0.0, false)
    });
    shot(k, &d, "low-albums", &KOREAN, false, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Albums, 0, Some(2), None, 0.0, false)
    });
    shot(k, &d, "low-artists", &ENGLISH, true, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Artists, 8, Some(9), None, 0.0, false)
    });
    shot(k, &d, "low-lists", &KOREAN, false, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Lists, 0, None, Some(1), 0.0, false)
    });
    shot(k, &d, "low-folder", &KOREAN, false, Page::Shelf, &mut |b, p| {
        list(b, p, Shelf::Folder(0), 0, None, None, 0.0, false)
    });
    shot(k, &d, "low-queue", &KOREAN, false, Page::Queue, &mut |b, p| {
        list(b, p, Shelf::Queue, 1, None, None, 0.0, false)
    });
    shot(k, &d, "low-queue-large", &ENGLISH, true, Page::Queue, &mut |b, p| {
        list(b, p, Shelf::Queue, 1, Some(4), None, 0.0, false)
    });
    shot(k, &d, "low-queue-move", &KOREAN, false, Page::Queue, &mut |b, p| {
        list(b, p, Shelf::Queue, 0, None, None, 0.0, false);
        let row = p.m.model.row(Shelf::Queue, 9).unwrap();
        p.index = 9;
        let r = b.places().rows[0];
        b.row(p, Rect::new(r.x, r.y + 80.0, r.w, 24.0), &row, Feel { down: true, t: 1.0, ..REST }, None);
    });
    shot(k, &d, "low-search", &KOREAN, false, Page::Search, &mut |b, p| search(b, p, "버ㅅ", true, false, None));
    shot(k, &d, "low-search-en", &ENGLISH, false, Page::Search, &mut |b, p| {
        search(b, p, "Night", false, true, Some(14))
    });
    d.search("오");
    shot(k, &d, "low-found", &KOREAN, false, Page::Search, &mut |b, p| found(b, p));
    d.search("");
    shot(k, &e, "low-empty", &KOREAN, false, Page::Shelf, &mut |b, p| {
        b.ground(p, Page::Shelf);
        b.head(p, p.words.kinds[1], "", None);
        b.empty(p, p.words.no_music, "/Music");
        let now = p.m.model.now();
        b.mini(p, &now, REST);
        tabs(b, p, 1, None);
    });
    for (name, w, large) in [("low-settings", &KOREAN, false), ("low-settings-en", &ENGLISH, true)] {
        shot(k, &d, name, w, large, Page::Settings, &mut |b, p| {
            b.ground(p, Page::Settings);
            let step = 75.0;
            let r = std::array::from_fn(|i| Rect::new(10.0 + step * i as f32, 31.0, step - 3.0, 22.0));
            b.parts(p, &r, &w.parts, &[ON, REST, REST, REST]);
            let i = large as usize;
            let (rows, high) = (b.places().rows[i], b.places().row[i].max(28.0));
            let theme = b.name()[large as usize];
            let lines: [(&str, Vec<&str>, usize); 5] = [
                (w.theme, vec![theme], 0),
                (w.language, vec![w.system, "한국어", "English"], 1),
                (w.letters, w.sizes.to_vec(), i),
                (w.depth, vec!["0", "1", "2", "3"], 2),
                (w.dim, w.dims.to_vec(), 1),
            ];
            for (n, (name, values, now)) in lines.iter().enumerate() {
                let r = Rect::new(rows.x, rows.y + 1.0 + high * n as f32, rows.w, high);
                let feel =
                    if n == 3 { [Feel { chosen: true, ..REST }; 6] } else { [REST, DOWN, REST, REST, REST, REST] };
                b.setting(p, r, name, values, *now, &feel[..values.len()]);
            }
            let now = p.m.model.now();
            b.mini(p, &now, REST);
            b.note(p, w.no_stars, 1.0);
            tabs(b, p, 4, None);
        });
    }
    shot(k, &d, "low-facts", &KOREAN, false, Page::Settings, &mut |b, p| {
        play(b, p, None, false);
        let w = p.words;
        b.sheet(p, Rect::new(24.0, 34.0, 272.0, 164.0), at::SMALL[3], 1.0);
        let facts = [
            (w.title, "여름 끝의 버스"),
            (w.artist, "오후네시"),
            (w.album, "두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기 (라이브 실황 완전판)"),
            (w.year, "2011"),
            (w.length, "3:20"),
            (w.format, "FLAC 24/96"),
        ];
        for (i, (n, v)) in facts.iter().enumerate() {
            b.fact(p, Rect::new(32.0, 42.0 + 24.0 * i as f32, 256.0, 24.0), n, v);
        }
    });
    for (name, t) in [("low-menu", 1.0), ("low-menu-half", 0.4)] {
        shot(k, &d, name, &KOREAN, false, Page::Play, &mut |b, p| {
            play(b, p, None, false);
            let w = p.words;
            let r = Rect::new(130.0, 42.0, 182.0, 156.0);
            b.sheet(p, r, at::SMALL[3], t);
            if t == 1.0 {
                let names = [w.to_album, w.lyrics, w.ab, w.sleep, w.info];
                for (i, n) in names.into_iter().enumerate() {
                    let f = [REST, DOWN, ON, REST, OFF][i];
                    b.choice(p, Rect::new(r.x + 5.0, r.y + 6.0 + 29.0 * i as f32, r.w - 10.0, 29.0), n, f);
                }
            }
        });
    }
    shot(k, &d, "low-lyrics", &KOREAN, false, Page::Lyrics, &mut |b, p| {
        b.ground(p, Page::Lyrics);
        let all = p.m.model.lyrics().unwrap();
        for (i, line) in all.iter().skip(4).take(6).enumerate() {
            let r = Rect::new(9.0, 32.0 + 28.0 * i as f32, 301.0, 28.0);
            b.line(p, r, &line.text, if i == 3 { ON } else { REST });
        }
        let now = p.m.model.now();
        b.mini(p, &now, REST);
        tabs(b, p, 0, None);
    });
    drop(shot);
}

/// Answers, words of a song, status
fn upper(k: &mut Desk) {
    let (mut b, mut d) = (Book::new(), Demo::new());
    run(&mut b, &d, 1.0, (0.0, 0.0));
    for (name, typed, first, chosen) in [
        ("top-many", "오", 0, Some(2)),
        ("top-few", "버스", 0, Some(1)),
        ("top-one", "after the", 0, None),
        ("top-none", "우주선", 0, None),
    ] {
        if !k.wants(name) {
            continue;
        }
        d.search(typed);
        let p = screen(k, &mut b, &d, &KOREAN, false, Page::Search, true, |b, p| answers(b, p, &d, first, chosen, 6));
        println!("{typed}: {}", d.rows(Shelf::Found));
        k.load(name);
        k.save(name, &p);
    }
    if k.wants("top-lyrics") {
        d.status.sleep = Some(30);
        d.status.charging = true;
        let p = screen(k, &mut b, &d, &KOREAN, false, Page::Play, true, |b, p| {
            b.scene().draw(p.m, p.list, p.letters);
            b.lyrics(
                p,
                [
                    "해가 조금 짧아진 저녁에",
                    "바람이 먼저 내리고",
                    "이어폰을 나눠 낀 채로 아무 말 없이 창밖의 불빛을 하나씩 세어 보는 우리",
                ],
                1.0,
            );
            let s = p.m.model.status();
            b.status(p, &s);
        });
        k.save("top-lyrics", &p);
    }
}
