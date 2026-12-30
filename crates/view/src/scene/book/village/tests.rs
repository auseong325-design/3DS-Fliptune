// SPDX-License-Identifier: MIT
//! The village, and the lower screen with it.
use super::*;
use crate::{
    demo::Demo,
    keys::Keyboard,
    model::{Kind, Model, Row, Shelf},
    scene::{book::Book, crates::Crates},
    skin::{at, Feel, Page as Paper, Pen, Theme},
    words::KOREAN,
};
use ft_draw::{Cmd, Group, Type};
use ft_soft::Chip;
use std::{collections::HashMap, format, fs, path::Path};

/// The theme with everything it draws with
struct Desk {
    book: Book,
    demo: Demo,
    chip: Chip,
    letters: Type,
    list: List,
}
impl Desk {
    fn new() -> Desk {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let read = |name: &str| fs::read(assets.join(name)).unwrap();
        let mut chip = Chip::new();
        for g in [art::BOOK, art::DEMO, art::CRATES] {
            chip.load(g, &Group::parse(read(&format!("{}.ftg", art::GROUPS[g as usize]))).unwrap());
        }
        let mut letters = Type::new();
        let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
        for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
            letters.add(f, read(&format!("fonts/{name}.ftf"))).unwrap();
        }
        Desk { book: Book::new(), demo: Demo::new(), chip, letters, list: List::default() }
    }
    /// Another song, 20 seconds in
    fn put(&mut self, song: u32) {
        let at = self.demo.at;
        (self.demo.queue[at].song, self.demo.ms) = (song, 20_000);
    }
    fn step(&mut self, frames: u32) -> bool {
        let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        (0..frames).fold(false, |_, _| self.book.village.step(&m))
    }
    fn draw(&mut self) {
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        // No paper has this colour
        self.list.clear(Rgba::hex(0xFF00FF));
        self.book.village.draw(&m, &mut self.list, &mut self.letters);
    }
    fn lower(&mut self, page: Paper, f: impl FnOnce(&mut Book, &mut Pen)) {
        self.list.clear(Rgba::BLACK);
        self.pen(page, f);
    }
    fn pen(&mut self, page: Paper, f: impl FnOnce(&mut Book, &mut Pen)) {
        let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        let mut p = Pen {
            list: &mut self.list,
            letters: &mut self.letters,
            words: &KOREAN,
            m: &m,
            large: false,
            page,
            shelf: Shelf::Songs,
            index: 0,
            run: 0.0,
            clip: None,
            end: None,
            naming: false,
            keys: crate::keys::Face::LATIN,
            twin: ("", 0),
            wait: crate::kit::STILL,
        };
        f(&mut self.book, &mut p);
    }
    /// Within what the picture chip has time for: screens of points, orders, triangles
    fn check(&self, name: &str, screen: f32, most: (f32, u32, u32)) {
        let n = self.chip.count(&self.list);
        let points = n.points as f32 / screen;
        assert!(
            points <= most.0 && n.orders <= most.1 && n.triangles <= most.2,
            "{name}: {points} {} {}",
            n.orders,
            n.triangles
        );
    }
}
const SCENE: (f32, u32, u32) = (3.0, 60, 2500);
const LOWER: (f32, u32, u32) = (2.5, 40, 2500);

#[test]
fn what_rests_rests() {
    let mut d = Desk::new();
    d.demo.state = Playing::Paused;
    assert!(d.step(1));
    d.step(120);
    d.draw();
    let first = d.list.verts.clone();
    for _ in 0..60 {
        assert!(!d.step(1));
        d.draw();
        assert!(first == d.list.verts);
    }
}
/// The position row stays true at both ends even on a paused seek.
#[test]
fn position_row() {
    let mut d = Desk::new();
    d.demo.state = Playing::Paused;
    let len = d.demo.now().len_ms;
    for (ms, x) in [(0, FROM), (len / 2, FROM + WAY / 2.0), (len, FROM + WAY)] {
        d.demo.ms = ms;
        d.step(180);
        assert!((d.book.village.dots - x).abs() < 0.1);
    }
}
/// Each song gets the same sheet on a return visit, even when changing songs in mid-turn.
#[test]
fn pages() {
    let mut d = Desk::new();
    let mut weather = HashMap::new();
    let songs = d.demo.songs.len() as u32;
    d.step(1);
    for song in (0..songs).chain((0..songs).rev().step_by(11)) {
        d.put(song);
        d.step(60);
        let (v, now) = (&d.book.village, d.demo.now());
        assert!(v.page.song == Some(song) && v.turn == 1.0 && v.page.title == now.title);
        assert_eq!(*weather.entry(song).or_insert(v.page.weather), v.page.weather);
    }
    assert!((0..PRINTS.len()).all(|w| weather.values().any(|&v| v == w)));
    let mut r = ft_base::Rng::new(5);
    for _ in 0..200 {
        d.put(r.below(songs));
        d.step(1 + r.below(40));
        d.draw();
    }
    let last = d.demo.now().id;
    d.step(90);
    assert!(d.book.village.page.song == Some(last) && !d.step(1));
}
#[test]
fn continuous_road() {
    let mut d = Desk::new();
    d.step(90);
    let song = d.demo.now().id;
    for ms in [0, 1_000, 180_000, PERIOD - 1, PERIOD, 36_000_000, u32::MAX - 1000] {
        d.demo.ms = ms;
        d.step(1);
        let v = &d.book.village;
        assert_eq!(v.seen.drive_ms, ms);
        assert_eq!(v.page.song, Some(song));
        assert_eq!(v.turn, 1.0);
        for speed in [8, 16, 24, 32, 48, 64] {
            assert_eq!((along(ms + 1000, speed) as u32 + CIRCUIT - along(ms, speed) as u32) % CIRCUIT, speed);
        }
    }
    assert_eq!(CIRCUIT as usize, WIDTH as usize * PLANS.len());
}

#[test]
fn reduced_motion_only_moves_the_clock_and_position() {
    let mut d = Desk::new();
    d.demo.settings[crate::model::Setting::Motion as usize] = 0;
    d.demo.ms = 45_000;
    d.step(120);
    let first = d.book.village.seen.progress;
    d.demo.ms += 250;
    assert!(!d.step(1));
    d.demo.ms += 20_000;
    assert!(d.step(1));
    assert_eq!(d.book.village.seen.drive_ms, 0);
    assert!(d.book.village.seen.progress > first);
}

#[test]
fn every_sheet_on_the_road() {
    let mut d = Desk::new();
    d.step(120);
    for weather in 0..PRINTS.len() {
        d.book.village.page.weather = weather;
        d.book.village.page.plan = weather % PLANS.len();
        for sample in 0..96 {
            d.demo.ms = sample * (PERIOD / 96);
            d.step(if sample == 0 { 120 } else { 1 });
            d.draw();
            for u in d.letters.uploads() {
                d.chip.upload(&u);
            }
            d.check(&format!("sheet {weather} at {sample}"), 96_000.0, SCENE);
            if sample == 0 {
                for eye in [-1.0, 1.0] {
                    let image = d.chip.draw(&d.list, 400, 240, eye);
                    assert!((0..96_000).all(|i| image.at(i % 400, i / 400) != [255, 0, 255]));
                }
                if let Some(dir) = std::env::var_os("FT_BOOK_PROOF") {
                    let image = d.chip.draw(&d.list, 400, 240, 0.0);
                    image.save_png(&Path::new(&dir).join(format!("sheet{weather}.png"))).unwrap();
                }
            }
        }
    }
}

#[test]
fn cost() {
    let mut d = Desk::new();
    d.step(1);
    for song in 0..40 {
        d.put(song * 9);
        d.step(60);
        d.draw();
        d.check(&format!("song {}", song * 9), 96_000.0, SCENE);
    }
    d.lower(Paper::Shelf, |b, p| {
        b.ground(p, Paper::Shelf);
        for i in 0..6 {
            let row = p.m.model.row(Shelf::Songs, i).unwrap();
            let r = Rect::new(9.0, 54.0 + 24.0 * i as f32, 283.0, 24.0);
            b.row(p, r, &row, Feel { chosen: i == 2, t: 1.0, ..Feel::default() }, None);
        }
        let now = p.m.model.now();
        b.mini(p, &now, Feel::default());
        b.tabs(p, ["재생", "곡 ▾", "대기열", "서랍", "설정"], 1, [Feel::default(); 5]);
    });
    d.check("list", 76_800.0, LOWER);
    d.lower(Paper::Search, |b, p| {
        b.ground(p, Paper::Search);
        b.typed(p, "버스", true, true);
        let k = Keyboard::new(ft_text::tongue::KOREAN);
        for (key, at) in k.face().places() {
            b.key(p, at, k.name(key, p.words), Keyboard::kind(key), Feel::default());
        }
        b.tabs(p, ["재생", "목록", "대기열", "서랍", "설정"], 1, [Feel::default(); 5]);
    });
    d.check("keyboard", 76_800.0, LOWER);
}
/// Names of any length stay between their neighbours.
#[test]
fn long_names() {
    let mut d = Desk::new();
    for name in [
        "",
        "가",
        "두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기",
        "A Very Long Name That Does Not End Where It Should",
    ] {
        d.lower(Paper::Shelf, |b, p| {
            let row = p.m.model.row(Shelf::Songs, 3).unwrap();
            let row = Row { name, note: name, ms: 6_000_000, starred: true, pushed: true, ..row };
            b.row(p, Rect::new(9.0, 54.0, 283.0, 24.0), &row, Feel::default(), None);
            b.row(
                p,
                Rect::new(9.0, 80.0, 283.0, 24.0),
                &Row { kind: Kind::Album(3), count: 12, ..row },
                Feel::default(),
                None,
            );
        });
        let right = d.list.verts.iter().map(|v| v.x / 16).max().unwrap();
        assert!(right <= 296, "{name}: {right}");
    }
}
/// The sign holds any name: on two lines, or on one that runs to its end and back once. Then the page rests.
#[test]
fn long_name_on_the_sign() {
    let mut d = Desk::new();
    let at = d.demo.at;
    let song = d.demo.queue[at].song as usize;
    for (name, runs) in [
        ("두 번째 정거장에서 내리면 보이는 바다와 오래된 등대", false),
        ("두 번째 정거장에서 내리면 보이는 바다와 오래된 등대 이야기, 그리고 마지막 버스", true),
        ("Pneumono".repeat(12).as_str(), true),
        ("", false),
    ] {
        d.demo.songs[song].name = name.into();
        d.demo.state = Playing::Paused;
        d.book = Book::new();
        d.step(60);
        d.draw();
        let v = &d.book.village;
        assert!(matches!(v.page.fits, Fits::Two(a, b) if a <= b && b < name.len()) || runs || name.is_empty());
        assert!((v.page.fits == Fits::Runs) == runs && (v.page.name.rest() <= 100) == runs);
        let (mut frames, mut last, mut moved) = (0, d.list.verts.clone(), false);
        while d.book.village.rest() < u32::MAX {
            frames += 1;
            assert!(frames < 3600);
            if !d.step(1) {
                continue;
            }
            d.draw();
            d.check(name, 96_000.0, SCENE);
            assert!(d.list.verts != last, "{name}: drawn for nothing");
            moved = true;
            last = d.list.verts.clone();
        }
        assert_eq!(moved, runs, "{name}");
        d.draw();
        d.step(600);
        assert!(d.book.village.rest() == u32::MAX && !d.step(1));
    }
}
/// The plate of a single answer shows a long name whole, in up to three lines, and nothing leaves the plate.
#[test]
fn the_only_answer() {
    let mut k = Desk::new();
    let mut letters = |name: &str| {
        let demo = Demo::new();
        let row = Row { name, ..demo.row(Shelf::Songs, 0).unwrap() };
        k.lower(Paper::Search, |b, p| b.answers(p, &[(row, None)], 0, 1, None));
        let of = |c: &Cmd| match *c {
            Cmd::Tris { tex: Tex(1..=8), first, count, .. } => first as usize..(first + count) as usize,
            _ => 0..0,
        };
        let corners: Vec<_> = k.list.cmds.iter().flat_map(of).map(|i| k.list.verts[i]).collect();
        // the line at the foot of the screen says how many answers there are
        let on: Vec<_> = corners.iter().filter(|v| v.y < 200 * 16).collect();
        assert!(on.iter().all(|v| (56 * 16..=164 * 16).contains(&v.y) && v.x < 340 * 16), "{name}");
        on.len() / 6 - name.chars().filter(|c| *c != ' ').count()
    };
    let short = letters("Sea");
    for name in ["Late Summer", "The Year the Lighthouse Keeper", "The Year the Lighthouse Keeper Learned to Dance"] {
        assert_eq!(letters(name), short, "{name}");
    }
}
/// Artist and album are set beside each other, or one below the other when they are long; each whole as long as it fits alone.
#[test]
fn names_on_the_sign() {
    let mut d = Desk::new();
    let mut seen = [0; 2];
    for song in 0..d.demo.songs.len() as u32 {
        d.put(song);
        d.book = Book::new();
        d.step(60);
        d.draw();
        let (p, now) = (&d.book.village.page, d.demo.now());
        let wide = |t: &Type, s: &str| t.width(Font::Body, s);
        let both = wide(&d.letters, now.artist) + wide(&d.letters, DOT_BETWEEN) + wide(&d.letters, now.album_name);
        assert!(p.apart == (both > TEXT.w as i32), "{} {}", now.artist, now.album_name);
        seen[p.apart as usize] += 1;
        let foot = d.book.village.sign_at();
        assert!(foot.y + foot.h <= 100.0);
        d.check(now.title, 96_000.0, SCENE);
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}
/// What hangs in the sky hangs on its thread, not beside it.
#[test]
fn threads() {
    let d = Desk::new();
    let ground = Rgba::hex(0xFF00FF);
    for print in &PRINTS {
        for h in print.hung {
            let mut l = List::default();
            l.clear(ground);
            l.sprite(h.0, 0.0, 0.0, Rgba::WHITE, 0.0);
            let i = d.chip.draw(&l, 400, 240, 0.0);
            assert!((0..5).any(|y| i.at(h.4 as usize, y) != [255, 0, 255]), "{:?}", h.0);
        }
    }
}
/// The sky is left out behind the signs: neither eye may see that, whether the words of the song come, stay or go.
#[test]
fn no_hole_in_the_sky() {
    let mut d = Desk::new();
    for (words, tilt) in [(false, 1.0), (true, 1.0), (true, -1.0), (false, -1.0), (false, 0.0)] {
        for _ in 0..60 {
            let m = Moment { model: &d.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (tilt, 0.0), depth: 1.0 };
            d.book.village.step(&m);
        }
        d.draw();
        let first = words && !d.book.village.words[1];
        if words {
            d.pen(Paper::Play, |b, p| b.lyrics(p, ["하나", "둘", "셋"], 1.0));
        }
        for u in d.letters.uploads() {
            d.chip.upload(&u);
        }
        // In the first picture with the words both signs hang there
        d.check("words", 96_000.0, (if first { 3.3 } else { SCENE.0 }, SCENE.1, SCENE.2));
        for eye in [-1.0, 1.0] {
            let i = d.chip.draw(&d.list, 400, 240, eye);
            let hole = (0..96_000).find(|n| i.at(n % 400, n / 400) == [255, 0, 255]);
            assert_eq!(hole.map(|n| (n % 400, n / 400)), None, "{words} {tilt} {eye}");
        }
    }
}
/// Tone and bands at their ends: everything stays on the page and within what may be drawn.
#[test]
fn tone_and_town() {
    let mut d = Desk::new();
    d.step(60);
    let names = ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];
    for (gain, on) in [(-24, true), (0, false), (24, true)] {
        d.lower(Paper::Settings, |b, p| {
            b.ground(p, Paper::Settings);
            let from = p.list.verts.len();
            let feel = Feel { chosen: true, down: true, t: 1.0, ..Feel::default() };
            b.equalizer(p, &at::EQ, &[gain; 10], &names, &[feel; 10], on);
            let ys = || p.list.verts[from..].iter().map(|v| v.y / 16);
            assert!(ys().min().unwrap() >= 60 && ys().max().unwrap() <= 200);
        });
        d.check("tone", 76_800.0, LOWER);
    }
    for (v, points) in [(0, 96), (128, 96), (255, 96), (255, 1), (0, 0)] {
        let wave = &[v; 96][..points];
        d.lower(Paper::Play, |b, p| {
            b.spectrum(p, at::SPECTRUM, wave, wave, &[v; 24], &[v; 24], [v; 2]);
        });
        d.check("town", 96_000.0, SCENE);
    }
}
/// The record boxes in this theme's paper
#[test]
fn boxes() {
    let mut d = Desk::new();
    for demo in [Demo::new(), Demo::crowd(1), Demo::empty()] {
        d.demo = demo;
        let mut c = Crates::new();
        let m = Moment { model: &d.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        for _ in 0..240 {
            c.step(&m);
        }
        d.list.clear(Rgba::BLACK);
        c.draw(&m, d.book.dress(), &mut d.list, &mut d.letters);
        for u in d.letters.uploads() {
            d.chip.upload(&u);
        }
        assert_eq!(d.chip.missing(&d.list), []);
        d.check("boxes", 96_000.0, (3.5, 60, 1500));
    }
}
