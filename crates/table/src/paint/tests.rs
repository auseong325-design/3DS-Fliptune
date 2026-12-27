// SPDX-License-Identifier: GPL-3.0-only
extern crate std;
use super::{
    canvas::{ink, paper, rgb},
    trail::Replay,
    *,
};
use ft_base::{Date, Error, Files, Mem, Mortal};
use ft_view::{
    demo::Demo,
    work::{Bench, Go},
};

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
const INKS: [u8; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25];

fn pen(d: &mut Dice) -> Pen {
    let ink = INKS[d.roll(21) as usize];
    Pen {
        ink,
        size: d.roll(48) as u8 + 1,
        mirror: d.roll(4) == 0,
        color: d.roll(32768) as u16 | PAINT,
        seed: d.roll(9999) as u16,
    }
}
/// One step of any kind
fn anything(c: &mut Canvas, d: &mut Dice) {
    let (w, h) = (c.w as u32 + 40, c.h as u32 + 40);
    let at = |d: &mut Dice| (d.roll(w) - 20, d.roll(h) - 20);
    c.active = d.roll(2) as u8;
    match d.roll(20) {
        0 => {
            let (x, y) = at(d);
            c.begin();
            c.fill(x, y, d.roll(65536) as u16);
            c.end();
        }
        1 | 2 => {
            let shape = Shape::ALL[d.roll(5) as usize];
            c.begin();
            let p = pen(d);
            let (a, b) = (at(d), at(d));
            c.shape(&p, shape, a, b);
            c.revert();
            c.shape(&p, shape, a, at(d));
            c.end();
        }
        3 => {
            let (w, h) = (d.roll(60) + 1, d.roll(40) + 1);
            let (a, b) = (at(d), at(d));
            c.begin();
            let px = c.piece(a.0, a.1, w, h).unwrap();
            c.erase_box(a.0, a.1, w, h);
            c.paste(&px, w as usize, b.0, b.1, d.roll(4) as u8 + 1);
            c.end();
        }
        4 => {
            c.begin();
            match d.roll(5) {
                0 => c.flip(d.roll(2) == 0),
                1 => c.merge(),
                2 => c.swap(),
                3 => c.erase(),
                _ => {}
            }
            c.end();
        }
        5 => {
            c.set_paper(d.roll(7) as u8);
            looks(c);
        }
        6 => _ = c.undo(),
        7 => {
            c.redo();
            while c.work() {}
        }
        _ => {
            let (mut x, mut y) = at(d);
            c.stroke(&pen(d), x * 16, y * 16);
            for _ in 0..d.roll(14) {
                (x, y) = (x + d.roll(17) - 8, y + d.roll(17) - 8);
                c.stroke_to(x * 16 + d.roll(16), y * 16 + d.roll(16));
                c.stroke_rests();
            }
            c.stroke_ends();
        }
    }
    while c.work() {}
}
fn looks(c: &Canvas) -> (Vec<u16>, Vec<u16>, Vec<u16>) {
    for l in 0..2 {
        assert_eq!(c.has_paint(l), c.layer(l).iter().any(|v| v & PAINT != 0), "layer {l}");
    }
    (c.layer(0).to_vec(), c.layer(1).to_vec(), c.flat().to_vec())
}

#[test]
fn a_story_told_again_ends_with_the_picture() {
    let mut d = Dice(77);
    for round in 0..6 {
        let mut c = Canvas::new(160, 120, paper::GRID).unwrap();
        for _ in 0..120 {
            anything(&mut c, &mut d);
        }
        let paper = c.paper();
        let story = c.trail(trail::FILE).to_vec();
        let told = Replay::look(&story).expect("it is whole");
        let mut again = Canvas::new(160, 120, paper::WHITE).unwrap();
        let mut r = Replay::default();
        while again.follow(&mut r, &story, 50) {}
        again.set_paper(paper);
        assert_eq!((r.cost, r.steps), (told.cost, told.steps));
        assert!(looks(&c) == looks(&again), "round {round}");
    }
}
#[test]
fn undo_goes_back_to_the_beginning() {
    let mut d = Dice(5);
    let start: Vec<u16> = (0..2 * 320 * 240).map(|i| if i % 7 < 3 { PAINT | (i as u16 >> 3) } else { 0 }).collect();
    let mut c = Canvas::of(320, 240, &start, paper::WHITE, 1, vec![]).unwrap();
    let first = looks(&c);
    // much more than is kept for a quick undo
    let mut past = Vec::new();
    for i in 0..400 {
        if i % 40 == 0 {
            past.push((i, looks(&c)));
        }
        let p = Pen { ink: INKS[i % 21], size: 30, color: d.roll(32768) as u16, seed: i as u16, mirror: true };
        c.stroke(&p, d.roll(5000), d.roll(3800));
        (0..4).for_each(|_| c.stroke_to(d.roll(5000), d.roll(3800)));
        c.stroke_ends();
    }
    let last = looks(&c);
    let back = |c: &mut Canvas| {
        let more = c.undo();
        while c.work() {}
        more
    };
    for i in (0..400).rev() {
        assert!(back(&mut c), "{i}");
        if let Some((_, was)) = past.iter().find(|p| p.0 == i) {
            assert!(looks(&c) == *was, "{i}");
        }
    }
    assert!(!back(&mut c) && looks(&c) == first);
    while c.redo() {
        while c.work() {}
    }
    assert!(looks(&c) == last);
}
#[test]
fn a_damaged_trail_does_no_harm() {
    let mut d = Dice(9);
    let mut c = Canvas::new(64, 48, paper::WHITE).unwrap();
    (0..60).for_each(|_| anything(&mut c, &mut d));
    let story = c.trail(trail::FILE).to_vec();
    for _ in 0..400 {
        let mut bad = story.clone();
        for _ in 0..3 {
            let at = d.roll(bad.len() as u32) as usize;
            bad[at] = d.roll(256) as u8;
        }
        bad.truncate(d.roll(bad.len() as u32) as usize);
        let mut c = Canvas::new(64, 48, paper::WHITE).unwrap();
        while c.follow(&mut Replay::default(), &bad, u32::MAX) {}
        Canvas::of(64, 48, &[PAINT; 64 * 48], 0, 0, bad).unwrap();
    }
}
#[test]
fn a_file_holds_whole_steps() {
    let mut c = Canvas::new(256, 192, paper::WHITE).unwrap();
    let mut d = Dice(3);
    (0..80).for_each(|_| anything(&mut c, &mut d));
    for most in [0, 1, 100, 999, 5000] {
        let t = c.trail(most);
        assert!(t.len() <= most && (t.is_empty() || Replay::look(t).is_some()));
    }
}
#[test]
fn a_fill_goes_under_the_soft_edge_and_over_the_printed_lines() {
    let mut c = Canvas::new(120, 120, paper::GRID).unwrap();
    let black = Pen { ink: ink::PEN, size: 4, color: rgb(0, 0, 0), ..Pen::default() };
    c.begin();
    c.shape(&black, Shape::Oval, (10, 10), (110, 110));
    c.end();
    let red = rgb(220, 40, 40);
    c.begin();
    c.fill(60, 60, red & !PAINT);
    c.end();
    for y in 30..90 {
        assert_eq!(c.colour(60, y), Some(red));
    }
    // from the middle to the line there is no point as light as the paper
    let light = |v: u16| (v & 31) + (v >> 5 & 31) + (v >> 10 & 31);
    assert!((60..108).all(|x| light(c.colour(x, 60).unwrap()) <= light(red) + 1));
    assert_eq!(c.colour(3, 3), Some(rgb(255, 255, 250)));
}
/// With what `tests/paint_exchange.sh` has drawn with the other edition's code
#[test]
fn the_drawings_of_the_other_edition() {
    let Ok(place) = std::env::var("FT_PAINT") else { return };
    let read = |name: &str| std::fs::read(std::path::Path::new(&place).join(name)).unwrap();
    let (story, dots) = (read("paint.trail"), read("paint.dots"));
    let dots: Vec<u16> = dots.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    let mut c = Canvas::new(256, 192, paper::WHITE).unwrap();
    let mut r = Replay::default();
    while c.follow(&mut r, &story, 100) {}
    c.set_paper(dots[0] as u8);
    let all = looks(&c);
    let ours = all.0.iter().chain(&all.1).chain(&all.2);
    assert!(r.steps > 200 && r.is_over(&story));
    assert_eq!(ours.zip(&dots[1..]).filter(|(a, b)| a != b).count(), 0, "points differ");
}

// ---- the page

fn letters_file(name: &str) -> Vec<u8> {
    std::fs::read(std::format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"))).unwrap()
}
/// A page, a hand and a worker
struct Table {
    page: Page,
    demo: Demo,
    works: Vec<(ft_view::work::Work, u32)>,
    now: u32,
    letters: Type,
    draws: bool,
}
impl Table {
    fn new() -> Table {
        let mut letters = Type::new();
        for (f, name) in [
            (ft_draw::Font::Small, "small"),
            (ft_draw::Font::Body, "body"),
            (ft_draw::Font::Bold, "bold"),
            (ft_draw::Font::Title, "title"),
            (ft_draw::Font::Pen, "pen"),
        ] {
            letters.add(f, letters_file(name)).unwrap();
        }
        Table { page: Page::new(), demo: Demo::new(), works: vec![], now: 1000, letters, draws: true }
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
            let today = Date { year: 2026, month: 12, day: 25, hour: 14, min: 5, sec: 0 };
            match w.step(&Bench::new(card, (true, true), today, self.now, false)) {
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
        self.wait(card, 48);
    }
    fn line(&mut self, card: &dyn Files, a: (f32, f32), b: (f32, f32)) {
        if self.page.easel.is_none() {
            // the worker brings the first sheet
            self.wait(card, 32);
        }
        for i in 0..=8 {
            let k = i as f32 / 8.0;
            self.frame(card, Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), Keys(0));
        }
        self.wait(card, 64);
    }
    fn seen(&self) -> Vec<u16> {
        self.page.easel.as_ref().unwrap().canvas.flat().to_vec()
    }
}
fn drawings(card: &dyn Files) -> Vec<(std::string::String, Vec<u16>)> {
    let all = ft_drawer::store::list(card, "2026-12").unwrap_or_default();
    all.iter()
        .filter(|n| n.kind == Kind::Paint)
        .map(|n| {
            let p = ft_drawer::page::read(&card.read(&n.path(), 4 << 20).unwrap()).unwrap();
            (n.path(), p.flat)
        })
        .collect()
}
fn same(a: &[u16], b: &[u16]) -> bool {
    a.iter().zip(b).all(|(a, b)| a & 0x7fff == b & 0x7fff)
}

/// To clear a sheet takes too long for a picture of the screen.
#[test]
fn the_worker_clears_the_first_sheet() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.frame(&card, None, Keys(0));
    assert!(t.page.easel.is_none() && t.page.opening.is_some());
    t.frame(&card, None, Keys(0));
    assert!(t.page.easel.is_some() && t.page.opening.is_none() && !t.page.failed);
}
#[test]
fn blank_paper_and_rewound_paper_match_every_point() {
    for p in 0..paper::COUNT {
        for (w, h) in [(8, 8), (37, 43), (320, 480)] {
            let mut c = Canvas::new(w, h, p).unwrap();
            for clear in [false, true] {
                if clear {
                    c.paste(&[PAINT], 1, 1, 1, 1);
                    c.clear();
                }
                assert_eq!(c.flat().len(), w * h);
                for (i, &v) in c.flat().iter().enumerate() {
                    assert_eq!(v, canvas::paper_at(p, i % w, i / w), "paper {p} point {i}");
                }
            }
        }
    }
}
#[test]
fn kraft_grain_matches_the_old_pattern_through_the_last_odd_row() {
    for (w, h) in [(8, 9), (9, 8), (10, 11), (319, 479), (320, 480)] {
        let c = Canvas::new(w, h, paper::KRAFT).unwrap();
        for (i, &v) in c.flat().iter().enumerate() {
            let (x, y) = (i % w, i / w);
            let expected = match ((x * 7 + (y >> 1) * 193) as u32).wrapping_mul(2654435761) >> 24 {
                0..9 => rgb(186, 146, 98),
                248.. => rgb(222, 188, 140),
                _ => rgb(208, 170, 120),
            };
            assert_eq!(v, expected, "kraft paper {w} x {h} at {x}, {y}");
        }
    }
}
#[test]
fn the_first_dot_on_a_new_sheet_sends_one_tile() {
    let mut e = easel::sheet(256, 192, 0, SHEET).unwrap();
    assert!(e.canvas.is_empty());
    let before = e.canvas.spent();
    e.canvas.set_paper(paper::LINED);
    assert!(e.canvas.spent() > before);
    assert_eq!(e.canvas.flat()[24], canvas::paper_at(paper::LINED, 24, 0));
    e.canvas.paste(&[PAINT], 1, 255, 191, 1);
    assert!(!e.canvas.is_empty());
    e.canvas.set_visible(1);
    assert_ne!(e.canvas.flat().last(), Some(&PAINT));
    e.canvas.set_visible(3);
    assert_eq!(e.canvas.flat().last(), Some(&PAINT));
    let mut out = vec![];
    e.uploads(&mut out);
    assert!(!e.canvas.is_empty());
    e.canvas.set_paper(paper::GRID);
    assert_eq!(e.canvas.flat().last(), Some(&PAINT));
    let parts: Vec<_> = out
        .iter()
        .filter_map(|u| match u.what {
            Fill::Part { x, y, .. } => Some((u.tex, x, y)),
            _ => None,
        })
        .collect();
    assert_eq!(parts, [(Tex::page(SHEET + 1), 240, 176)]);
    // Another desk has none of the first one's tiles.
    let mut again = Easel::new(e.canvas, SHEET);
    for _ in 0..64 {
        out.clear();
        if !again.uploads(&mut out) {
            break;
        }
    }
    assert!(out.iter().any(|u| u.tex == Tex::page(SHEET + 1) && matches!(u.what, Fill::Part { x: 240, y: 176, .. })));
}
#[test]
fn even_the_smallest_sheet_has_room_for_whole_tiles() {
    for (w, h) in [(8, 8), (320, 8), (8, 480), (35, 241)] {
        let mut e = easel::sheet(w, h, 0, SHEET).unwrap();
        e.canvas.paste(&[PAINT], 1, w as i32 - 1, h as i32 - 1, 1);
        let mut out = vec![];
        assert!(!e.uploads(&mut out));
        let mut sent = 0;
        for u in &out {
            if let Fill::Part { x, y, w, h, .. } = u.what {
                assert!(out.iter().any(|p| {
                    p.tex == u.tex && matches!(p.what, Fill::Make { w: tw, h: th, .. } if x+w <= tw && y+h <= th)
                }));
                sent += 1;
            }
        }
        assert_eq!(sent, if h > 240 { 2 } else { 1 });
    }
}
#[test]
fn sparse_layers_share_a_thumbnail_and_leave_the_paper_alone() {
    let (w, h) = (39, 263);
    let n = w * h;
    let mut layers = vec![0x1234; 2 * n]; // no paint
    let (r, g, b) = (rgb(255, 0, 0), rgb(0, 255, 0), rgb(0, 0, 255));
    layers[..4].copy_from_slice(&[b, g, r, r]);
    layers[w] = b;
    layers[n] = r;
    layers[n + 4] = g;
    layers[2 * n - 1] = b;
    let c = Canvas::of(w, h, &layers, paper::GRID, 1, vec![]).unwrap();
    assert_eq!(c.flat()[0], r);
    assert_eq!(c.flat()[w], b);
    assert_eq!(c.flat()[11], canvas::paper_at(paper::GRID, 11, 0));
    assert_eq!(c.flat()[n - 1], b);
    let mut e = Easel::new(c, SHEET);
    let mut out = vec![];
    assert!(!e.uploads(&mut out));
    let parts = out.iter().filter(|u| matches!(u.what, Fill::Part { .. }));
    assert_eq!(parts.clone().count(), 5); // three tiles, two small ones
    let mut small = parts.filter(|u| u.tex == Tex::page(SHEET + 2));
    let Fill::Part { x: 0, y: 0, ref tiles, .. } = small.next().unwrap().what else { panic!() };
    assert_eq!(&tiles[0..2], &easel::chip(rgb(80, 80, 80)).to_le_bytes()); // three dots
    assert_eq!(&tiles[2..4], &easel::chip(r).to_le_bytes()); // two
    assert_eq!(&tiles[8..10], &[0, 0]); // one
    assert!(matches!(small.next().unwrap().what, Fill::Part { x: 16, y: 128, .. }));
    assert!(small.next().is_none());
}
#[test]
fn a_long_sheet_reaches_the_last_tile_without_a_hand_then_rests() {
    let mut t = Table::new();
    t.wait(&Mem::new(), 2000);
    let (w, h) = (320, 480);
    let layers = vec![PAINT; 2 * w * h];
    let canvas = Canvas::of(w, h, &layers, 0, 1, vec![]).unwrap();
    t.page.easel = Some(Easel::new(canvas, SHEET));
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    let mut last = false;
    for n in 0..64 {
        let mut out = vec![];
        t.page.uploads(&mut out);
        for u in out {
            if let Fill::Part { x: 304, y: 464, tiles, .. } = u.what {
                if u.tex == Tex::page(SHEET + 1) {
                    assert_eq!(&tiles[tiles.len() - 2..], &easel::chip(PAINT).to_le_bytes());
                    last = true;
                }
            }
        }
        let i = Input { now: 3016 + n * 16, dt: 16, ..Input::default() };
        if !t.page.step(&m, &i, &mut vec![]) {
            assert!(last, "went idle after {} batches", n + 1);
            return;
        }
    }
    panic!("the drawing never came to rest");
}
#[test]
fn who_only_looks_leaves_nothing() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    t.press(&card, Keys::X);
    t.wait(&card, 400);
    t.press(&card, Keys::B);
    // drawn, and all of it taken back
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.press(&card, Keys::LEFT);
    t.wait(&card, 6000);
    t.press(&card, Keys::B);
    t.wait(&card, 100);
    assert!(t.page.back() && !t.page.unsaved());
    assert_eq!(drawings(&card), []);
}
#[test]
fn it_saves_itself_and_goes_on_later() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.wait(&card, 1000);
    assert_eq!(drawings(&card).len(), 0);
    t.wait(&card, 3000);
    let one = drawings(&card);
    assert!(one.len() == 1 && same(&one[0].1, &t.seen()));
    // another hand on another day
    let first = t.seen();
    let mut t = Table::new();
    t.page.given(Given::File(one[0].0.clone()));
    t.wait(&card, 400);
    assert_eq!(t.seen(), first);
    t.line(&card, (100.0, 160.0), (160.0, 90.0));
    let mut out = vec![];
    t.page.hand_in(&mut out);
    t.obey(&card, out);
    t.wait(&card, 100);
    let two = drawings(&card);
    assert!(two.len() == 1 && two[0].0 == one[0].0 && same(&two[0].1, &t.seen()) && t.seen() != first);
    // both strokes are in its making, the first one can be taken back only where it was drawn
    let c = &t.page.easel.as_ref().unwrap().canvas;
    assert_eq!(Replay::look(c.trail(1 << 20)).unwrap().steps, 2);
    t.press(&card, Keys::LEFT);
    assert_eq!(t.seen(), first);
    t.press(&card, Keys::LEFT);
    assert_eq!(t.seen(), first);
    // thrown away it lies in the tin, and an empty sheet lies here
    let mut out = vec![];
    t.page.throw(&mut out);
    t.obey(&card, out);
    t.wait(&card, 500);
    assert!(drawings(&card).is_empty() && t.page.easel.as_ref().unwrap().canvas.is_empty());
    assert_eq!(ft_drawer::store::list(&card, "Trash").unwrap().len(), 1);
}
/// Whenever the battery goes, the drawing is there as it was or as it is.
#[test]
fn the_power_goes() {
    let mut cut = 0;
    loop {
        let (card, mut t) = (Mem::new(), Table::new());
        t.draws = false;
        t.line(&card, (100.0, 60.0), (160.0, 90.0));
        t.wait(&card, 3400);
        let before = t.seen();
        t.line(&card, (60.0, 160.0), (260.0, 90.0));
        let after = t.seen();
        let card = Mortal::new(card, cut);
        t.wait(&card, 3600);
        let dead = card.dead();
        _ = store::create(&card.card, Date { year: 2026, month: 11, day: 1, ..Date::default() }, "txt");
        let there = drawings(&card.card);
        assert_eq!(there.len(), 1, "{cut}");
        assert!(same(&there[0].1, &before) || same(&there[0].1, &after), "{cut}");
        if !dead {
            break;
        }
        assert!(t.page.unsaved(), "{cut}");
        cut += if cut < 4000 { 197 } else { 1_511 };
    }
    assert!(cut > 8000, "{cut}");
}
/// The card is full: the drawing stays, says so, and is saved as soon as there is room.
#[test]
fn no_room_on_the_card() {
    let mut t = Table::new();
    let card = Mortal::new(Mem::new(), 4000);
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.wait(&card, 4000);
    assert!(t.page.keep.failed().is_some() && t.page.unsaved());
    t.press(&card, Keys::B);
    assert!(!t.page.back() || t.page.closed);
    t.wait(&card.card, 6000);
    assert!(t.page.keep.failed().is_none() && !t.page.unsaved());
    assert_eq!(drawings(&card.card).len(), 1);
}
/// Ten thousand times somebody does something: nothing breaks, and what is seen at the end is on the card.
#[test]
fn anything_in_any_order() {
    const KEYS: [Keys; 9] =
        [Keys::A, Keys::X, Keys::Y, Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::B, Keys::A];
    let (card, mut d) = (Mem::new(), Dice(77));
    let mut photo = vec![];
    let p = ft_drawer::page::Page { w: 40, h: 30, flat: vec![0x83e0; 1200], ..Default::default() };
    p.write(|b| {
        photo.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    card.write("/p.png", &photo).unwrap();
    let mut t = Table::new();
    let mut opened = 0;
    for n in 0..10_000 {
        // drawing every picture of all of it would take too long
        t.draws = n % 16 == 0;
        let at = |d: &mut Dice| (d.roll(320) as f32, d.roll(240) as f32);
        match d.roll(12) {
            0..5 => {
                let a = at(&mut d);
                let (b, k) = (at(&mut d), 1 + d.roll(4));
                for i in 0..=k {
                    let s = i as f32 / k as f32;
                    t.frame(&card, Some((a.0 + (b.0 - a.0) * s, a.1 + (b.1 - a.1) * s)), Keys(0));
                }
                (0..3).for_each(|_| t.frame(&card, None, Keys(0)));
            }
            5..7 => {
                let a = (d.roll(320) as f32, 205.0 + d.roll(30) as f32);
                (0..3).for_each(|_| t.frame(&card, Some(a), Keys(0)));
                (0..3).for_each(|_| t.frame(&card, None, Keys(0)));
            }
            7..10 => {
                let k = KEYS[d.roll(9) as usize];
                let hold = if d.roll(12) == 0 { 40 } else { 2 };
                let touch = (d.roll(6) == 0).then(|| at(&mut d));
                (0..hold).for_each(|_| t.frame(&card, touch, k));
                t.frame(&card, None, Keys(0));
            }
            10 => (0..d.roll(30)).for_each(|_| t.frame(&card, None, Keys(0))),
            _ => {
                if t.page.wants().is_some() {
                    let to = [Given::Nothing, Given::File("/p.png".into()), Given::File("/no.png".into())];
                    t.page.given(to[d.roll(3) as usize].clone());
                } else if d.roll(8) == 0 {
                    let mut out = vec![];
                    t.page.hand_in(&mut out);
                    t.obey(&card, out);
                }
            }
        }
        if t.page.back() {
            let mut out = vec![];
            t.page.leave(&mut out);
            t.page.uploads(&mut vec![]);
            t.obey(&card, out);
            t.page = Page::new();
            if d.roll(4) > 0 {
                t.demo.kept.clear();
            }
            // the next one goes on with something that is there
            let there = store::list(&card, "2026-12").unwrap_or_default();
            if let Some(n) = there.last().filter(|_| d.roll(2) == 0) {
                t.page.given(Given::File(n.path()));
                opened += 1;
            }
        }
    }
    let mut out = vec![];
    t.page.hand_in(&mut out);
    let seen = t.seen();
    let empty = t.page.easel.as_ref().unwrap().canvas.is_empty();
    t.obey(&card, out);
    t.draws = false;
    t.wait(&card, 8000);
    assert!(!t.page.unsaved() && t.page.gone.is_empty());
    let all = drawings(&card);
    assert!(all.len() > 3 && opened > 3, "{} {opened}", all.len());
    assert!(empty || all.iter().any(|a| same(&a.1, &seen)));
    std::println!("{} drawings, {opened} opened again", all.len());
}
#[test]
fn a_gif_on_the_card() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    let trail = Arc::new(t.page.easel.as_ref().unwrap().canvas.trail(1 << 20).to_vec());
    for n in 1..=2 {
        let mut out = vec![];
        let state = gif::export(&mut out, trail.clone(), 256, 192, 0);
        t.obey(&card, out);
        t.wait(&card, 16_000);
        assert_eq!(state.told(), gif::How::Done(n));
    }
    assert!(card.size(&std::format!("{}/making-002.gif", gif::FOLDER)).unwrap() > 1000);
    assert_eq!(card.size(&std::format!("{}/making.part", gif::FOLDER)), Err(Error::Missing));
}
/// Put away and taken out again, the board has the drawing on it that lay there, unless that is in the tin by now.
#[test]
fn lies_there_again() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.press(&card, Keys::B);
    t.wait(&card, 300);
    assert!(t.page.back());
    let seen = t.seen();
    for there in [true, false] {
        t.page = Page::new();
        t.wait(&card, 300);
        assert_eq!(same(&t.seen(), &seen), there);
        assert!(!t.page.failed && !t.page.unsaved());
        let day = Date { year: 2026, month: 12, day: 25, ..Date::default() };
        ft_drawer::store::list(&card, "2026-12")
            .unwrap()
            .iter()
            .for_each(|n| drop(ft_drawer::store::trash(&card, n, day)));
    }
}

// ---- what a second pair of eyes has found

fn lids(t: &mut Table, card: &dyn Files) {
    let mut out = vec![];
    t.page.hand_in(&mut out);
    t.obey(card, out);
}
fn tin(card: &dyn Files) -> Vec<store::Note> {
    ft_drawer::store::list(card, "Trash").unwrap_or_default()
}
/// An evening's drawing: undo costs no more memory than it may, and still goes back to the empty sheet.
#[test]
fn undo_of_an_evening() {
    let mut d = Dice(41);
    let mut c = Canvas::new(256, 192, paper::CREAM).unwrap();
    let first = looks(&c);
    let mut past = Vec::new();
    for i in 0..2000 {
        if i % 250 == 100 {
            past.push((i, looks(&c)));
        }
        let ink = [ink::PENCIL, ink::CRAYON, ink::PASTEL, ink::ERASER, ink::BRUSH][d.roll(5) as usize];
        let p = Pen { ink, size: 3 + d.roll(16) as u8, color: d.roll(32768) as u16, seed: i as u16, mirror: false };
        let (mut x, mut y) = (d.roll(256 * 16), d.roll(192 * 16));
        c.stroke(&p, x, y);
        for _ in 0..12 {
            (x, y) = (x + d.roll(160) - 80, y + d.roll(160) - 80);
            c.stroke_to(x, y);
        }
        c.stroke_ends();
        assert!(c.memory() <= 1 << 20, "{i}");
    }
    let last = looks(&c);
    // the paper is changed in between: it stays, back and forth
    c.set_paper(paper::BLACK);
    let layers = |c: &Canvas| (c.layer(0).to_vec(), c.layer(1).to_vec());
    let mut longest = 0;
    for i in (0..2000).rev() {
        assert!(c.has_undo() && c.undo(), "{i}");
        assert_eq!(c.paper(), paper::BLACK);
        let mut n = 0;
        while c.work() {
            n += 1;
            let mut seen = false;
            c.fresh(9999, |_, _, _, _| seen = true);
            assert!(!seen, "nobody sees how it is worked out");
        }
        longest = longest.max(n);
        if let Some((_, was)) = past.iter().find(|p| p.0 == i) {
            assert!(layers(&c) == (was.0.clone(), was.1.clone()), "{i}");
        }
    }
    assert!(!c.has_undo() && layers(&c) == (first.0, first.1));
    std::println!("at most {longest} pictures for one step back");
    assert!(longest < 400, "{longest}");
    while c.redo() {
        while c.work() {}
        assert_eq!(c.paper(), paper::BLACK);
    }
    assert!(layers(&c) == (last.0, last.1));
}
/// The lid falls in the middle of a line, or of a shape: what is there is saved, and the page says so until it is.
#[test]
fn the_lid_falls_on_the_pen() {
    for tool in [Tool::Crayon, Tool::Ruler] {
        let (card, mut t) = (Mem::new(), Table::new());
        t.wait(&card, 64);
        t.page.tools.take(tool);
        for i in 0..20 {
            t.frame(&card, Some((80.0 + i as f32 * 6.0, 60.0 + i as f32 * 3.0)), Keys(0));
        }
        lids(&mut t, &card);
        assert!(t.page.unsaved(), "{tool:?}");
        // the pen is still down, then it is gone
        t.frame(&card, Some((200.0, 120.0)), Keys(0));
        t.wait(&card, 200);
        let all = drawings(&card);
        assert!(all.len() == 1 && same(&all[0].1, &t.seen()), "{tool:?}");
        assert!(!t.page.unsaved() && !t.page.easel.as_ref().unwrap().canvas.is_empty());
    }
}
/// A line from here to there lies where the pen was, and a box is a box.
#[test]
fn the_ruler_draws_under_the_pen() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 64);
    t.page.tools.take(Tool::Ruler);
    for (shape, on) in [(Shape::Line, (150.0, 90.0)), (Shape::FullBox, (120.0, 80.0))] {
        t.page.tools.shape = shape;
        t.line(&card, (100.0, 90.0 - 20.0 * (shape == Shape::FullBox) as u8 as f32), (200.0, 90.0));
        let e = t.page.easel.as_ref().unwrap();
        let (x, y) = e.on(on);
        assert_ne!(e.canvas.layer(1)[y as usize * e.canvas.w + x as usize], 0, "{shape:?}");
        // a touch alone leaves nothing
        let was = t.seen();
        t.frame(&card, Some((40.0, 20.0)), Keys(0));
        t.wait(&card, 64);
        assert_eq!(t.seen(), was);
        t.press(&card, Keys::LEFT);
        assert!(t.page.easel.as_ref().unwrap().canvas.is_empty());
    }
}
/// While an undo is worked out the hand goes on: everything it does comes after it, in its order.
#[test]
fn a_hand_does_not_wait_for_undo() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 64);
    t.page.tools.take(Tool::Brush);
    // one very long line, and back
    for i in 0..1500 {
        let a = i as f32 * 0.07;
        t.frame(&card, Some((160.0 + a.cos() * 110.0, 100.0 + (a * 1.3).sin() * 80.0)), Keys(0));
    }
    t.wait(&card, 48);
    let whole = t.seen();
    t.press(&card, Keys::LEFT);
    let empty = t.seen();
    t.frame(&card, None, Keys::RIGHT);
    assert!(t.page.easel.as_ref().unwrap().canvas.is_behind(), "it is there at once, nothing is tried");
    // it is not done yet: a line, one step back, another line, a pour
    t.page.tools.take(Tool::Pen);
    for (a, b) in [((60.0, 30.0), (90.0, 30.0)), ((60.0, 160.0), (90.0, 160.0))] {
        (0..4).for_each(|i| t.frame(&card, Some((a.0 + (b.0 - a.0) * i as f32 / 3.0, a.1)), Keys(0)));
        t.frame(&card, None, Keys(0));
        if a.1 < 100.0 {
            t.frame(&card, None, Keys::LEFT);
            t.frame(&card, None, Keys(0));
        }
    }
    t.wait(&card, 3000);
    let c = &t.page.easel.as_ref().unwrap().canvas;
    let there = |x: f32, y: f32| {
        let (x, y) = t.page.easel.as_ref().unwrap().on((x, y));
        c.layer(1)[y as usize * c.w + x as usize] != 0
    };
    assert_eq!(Replay::look(c.trail(1 << 20)).unwrap().steps, 2);
    assert!(there(75.0, 160.0));
    t.press(&card, Keys::LEFT);
    let off = |a: &[u16], b: &[u16]| a.iter().zip(b).filter(|(a, b)| a != b).count();
    assert!(off(&whole, &empty) > 1000);
    assert_eq!(off(&t.seen(), &whole), 0);
}
/// Undo with the other hand while the pen has not left the sheet yet: this line goes, and only this one.
#[test]
fn undo_while_the_pen_is_still_down() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    let one = t.seen();
    (0..8).for_each(|i| {
        t.frame(&card, Some((60.0 + 9.0 * i as f32, 150.0)), Keys(if i == 5 { Keys::LEFT.0 } else { 0 }))
    });
    t.wait(&card, 100);
    assert!(t.seen() == one);
    t.press(&card, Keys::RIGHT);
    assert!(t.seen() != one);
}
/// Undo, other paper, redo: the paper stays.
#[test]
fn paper_stays_when_a_line_comes_back() {
    let mut c = Canvas::new(256, 192, paper::WHITE).unwrap();
    c.stroke(&Pen { ink: ink::PEN, size: 5, ..Pen::default() }, 900, 900);
    c.stroke_to(2000, 1500);
    c.stroke_ends();
    c.undo();
    c.set_paper(paper::BOARD);
    assert!(c.redo());
    while c.work() {}
    assert_eq!((c.paper(), c.colour(200, 20)), (paper::BOARD, Some(rgb(32, 78, 62))));
}
/// Drawn, thrown away and left within a moment: it lies in the tin, whatever the card does meanwhile.
#[test]
fn thrown_away_before_it_was_saved() {
    for room in [usize::MAX, 4000] {
        let (card, mut t) = (Mortal::new(Mem::new(), room), Table::new());
        t.line(&card, (100.0, 60.0), (160.0, 90.0));
        let mut out = vec![];
        t.page.throw(&mut out);
        t.obey(&card, out);
        t.frame(&card, None, Keys::B);
        t.frame(&card, None, Keys(0));
        let mut out = vec![];
        t.page.leave(&mut out);
        t.obey(&card, out);
        t.page = Page::new();
        t.draws = false;
        t.wait(&card, 2000);
        // there is room again
        t.wait(&card.card, 12_000);
        assert_eq!(drawings(&card.card), [], "{room}");
        assert_eq!(tin(&card.card).len(), 1, "{room}");
    }
}
/// The one before could not be saved: that is said, also when another sheet lies there by now.
#[test]
fn says_what_is_not_on_the_card() {
    let (card, mut t) = (Mortal::new(Mem::new(), 4000), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    let mut out = vec![];
    let next = easel::sheet(256, 192, 0, SHEET).ok();
    assert!(t.page.put(next, Keeper::new(Kind::Paint, "png"), false, &mut out));
    t.obey(&card, out);
    t.wait(&card, 1000);
    assert!(t.page.is_refused() && t.page.unsaved());
    t.wait(&card.card, 6000);
    assert!(!t.page.is_refused() && !t.page.unsaved() && drawings(&card.card).len() == 1);
}
/// Left while the card is full, it stays; later nothing makes it go away by itself.
#[test]
fn does_not_close_by_itself() {
    let (card, mut t) = (Mortal::new(Mem::new(), 4000), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.press(&card, Keys::B);
    t.wait(&card, 2000);
    assert!(!t.page.back() && t.page.is_refused());
    // there is room again, and the hand goes on
    t.wait(&card.card, 6000);
    t.line(&card.card, (100.0, 90.0), (160.0, 60.0));
    t.wait(&card.card, 6000);
    assert!(!t.page.back() && !t.page.unsaved());
    t.press(&card.card, Keys::B);
    assert!(t.page.back());
}
/// A stamp goes into the tin and comes back; those of the other edition are not touched.
#[test]
fn stamps_go_into_the_tin() {
    let (card, mut t) = (Mem::new(), Table::new());
    let p = ft_drawer::page::Page { w: 20, h: 20, flat: vec![0x83e0; 400], ..Default::default() };
    let mut data = vec![];
    p.write(|b| {
        data.extend_from_slice(b);
        Ok(())
    })
    .unwrap();
    ft_drawer::stamps::save(&card, None, &p).unwrap();
    card.put("/Drawer/Stickers/stamp-001.png", data);
    t.wait(&card, 64);
    let mut out = vec![];
    t.page.stamps.open(&mut out);
    t.obey(&card, out);
    t.wait(&card, 300);
    // my own
    t.frame(&card, Some((150.0, 175.0)), Keys(0));
    t.wait(&card, 300);
    let hold = |t: &mut Table, x: f32| {
        (0..60).for_each(|_| t.frame(&card, Some((x, 30.0)), Keys(0)));
        t.wait(&card, 300);
    };
    hold(&mut t, 76.0);
    assert!(t.page.sheet.is_none(), "the one of the other edition stays");
    hold(&mut t, 34.0);
    assert_eq!(t.page.sheet.as_ref().map(|s| s.0), Some(About::Stamp));
    // the first press shows where the hand is
    (0..2).for_each(|_| t.press(&card, Keys::A));
    t.wait(&card, 600);
    let own = |card| ft_drawer::stamps::list(card, store::Place::Ctr).unwrap_or_default().len();
    assert_eq!((own(&card), tin(&card).len()), (0, 1));
    assert!(card.size("/Drawer/Stickers/stamp-001.png").is_ok());
    ft_drawer::store::restore(&card, &tin(&card)[0]).unwrap();
    assert_eq!((own(&card), tin(&card).len()), (1, 0));
}
/// Only read: a drawing of the other edition cannot be thrown away before it was changed here.
#[test]
fn drawings_of_the_other_edition_stay() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.wait(&card, 4000);
    let mine = drawings(&card)[0].0.clone();
    card.put("/Drawer/2026-12/1201-1000.png", card.read(&mine, 1 << 20).unwrap());
    t.page.given(Given::File("/Drawer/2026-12/1201-1000.png".into()));
    t.wait(&card, 300);
    assert!(!t.page.easel.as_ref().unwrap().canvas.is_empty());
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    let last = |t: &Page| t.choices(&m, About::Main).pop().unwrap().off;
    assert!(last(&t.page));
    t.page.keep.touched();
    assert!(!last(&t.page));
}
/// The song in the note is the one that is taken, also when the next one has begun meanwhile.
#[test]
fn the_song_that_is_named() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 64);
    let title = |t: &Table| ft_view::Model::now(&t.demo).title.to_string();
    let named = title(&t);
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    t.page.open(&m, About::Cover);
    t.demo.obey(&Intent::Next);
    assert_ne!(title(&t), named);
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    t.page.picked(&m, About::Cover, 0, &mut vec![]);
    assert_eq!(t.page.keep.note.song.title, named);
}
/// A spray can that is held still sprays from the beginning on.
#[test]
fn a_spray_that_is_held_still() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 64);
    t.page.tools.take(Tool::Spray);
    (0..30).for_each(|_| t.frame(&card, Some((160.0, 100.0)), Keys(0)));
    let c = &t.page.easel.as_ref().unwrap().canvas;
    let some = c.layer(1).iter().filter(|v| **v != 0).count();
    assert!(some > 40, "{some}");
}
/// The card is out when the page opens: what lay there is remembered for the next time.
#[test]
fn the_card_is_out_for_a_moment() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    t.press(&card, Keys::B);
    t.wait(&card, 300);
    let seen = t.seen();
    t.page = Page::new();
    let out = ft_base::files::Moody { card: &card, fails: |_: &str, _: &str| true };
    t.wait(&out, 300);
    assert_ne!(t.seen(), seen);
    t.page = Page::new();
    t.wait(&card, 300);
    assert!(same(&t.seen(), &seen));
}
/// One layer alone to draw on: the other one is not seen below, and is still in the file.
#[test]
fn the_other_layer_is_hidden() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.line(&card, (100.0, 60.0), (160.0, 90.0));
    let demo = Demo::new();
    let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    let both = t.seen();
    t.page.picked(&m, About::Layers, 1, &mut vec![]);
    t.page.picked(&m, About::Layers, 2, &mut vec![]);
    assert_eq!(t.page.easel.as_ref().unwrap().canvas.visible(), 1);
    assert_ne!(t.seen(), both);
    t.page.keep.touched();
    t.wait(&card, 4000);
    assert!(same(&drawings(&card)[0].1, &both));
    t.page.picked(&m, About::Layers, 2, &mut vec![]);
    assert_eq!(t.seen(), both);
}
/// No button is needed for anything: the note, a place looked at from near, a colour of the sheet, and where the tool lies.
#[test]
fn a_whole_evening_with_the_pen_alone() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    let drag = |t: &mut Table, way: &[(f32, f32)]| {
        way.iter().for_each(|&p| (0..3).for_each(|_| t.frame(&card, Some(p), Keys(0))));
        t.wait(&card, 300);
    };
    drag(&mut t, &[(210.0, 220.0)]);
    assert!(matches!(t.page.sheet, Some((About::Main, _))));
    // beside it: it goes again
    drag(&mut t, &[(20.0, 60.0)]);
    assert!(t.page.sheet.is_none());
    // the lens is put down on the lower right corner, and then goes over the sheet
    drag(&mut t, &[(300.0, 220.0), (280.0, 180.0)]);
    let e = |t: &Table| (t.page.easel.as_ref().unwrap().zoom(), t.page.easel.as_ref().unwrap().on((160.0, 100.0)));
    let (z, corner) = e(&t);
    assert!(z == 2 && corner.0 > 130.0 && corner.1 > 100.0, "{z} {corner:?}");
    drag(&mut t, &[(300.0, 220.0), (200.0, 150.0), (20.0, 20.0)]);
    let (z, other) = e(&t);
    assert!(z == 2 && other.0 < 100.0 && other.1 < 80.0, "{z} {other:?}");
    // nothing of this has drawn anything
    assert!(!t.page.unsaved() && !t.page.easel.as_ref().unwrap().canvas.has_undo());
    // a line, and its colour comes into the dish
    let red = tools::CRAYONS[13];
    t.page.tools.color = red;
    t.page.tools.take(Tool::Marker);
    t.line(&card, (100.0, 100.0), (200.0, 100.0));
    t.page.tools.color = tools::BLACK;
    drag(&mut t, &[(240.0, 220.0), (200.0, 140.0), (150.0, 100.0)]);
    assert_ne!(t.page.tools.color, tools::BLACK);
    assert!(!t.page.tools.crayons.open);
}
/// The tool is where the pen is, and it goes back beside the board; afterwards nothing moves any more.
#[test]
fn the_tool_lies_still() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    for i in 0..20 {
        t.frame(&card, Some((60.0 + i as f32 * 6.0, 80.0)), Keys(0));
    }
    // at the end of the line, one step of the pen behind it
    assert_eq!((t.page.laid.up, t.page.laid.at), (1.0, (136.0, 76.0)));
    t.wait(&card, 6000);
    assert_eq!(t.page.laid.up, 0.0);
    let m = Moment { model: &t.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
    let mut moved = vec![];
    for n in 0..60 {
        t.now += 16;
        let i = Input { now: t.now as u64, dt: 16, ..Input::default() };
        if t.page.step(&m, &i, &mut vec![]) {
            moved.push(n);
        }
    }
    assert_eq!(moved, []);
}
/// A large sheet is filled in some pictures, none of them dear, and it looks like a fill in one go. A maze has more open rows than
/// find room at once.
#[test]
fn a_fill_stops_nobody() {
    let sheet = |dense: usize| {
        let mut c = Canvas::new(320, 480, paper::GRID).unwrap();
        c.begin();
        for (x, y) in (0..480).step_by(dense).flat_map(|y| (0..320).map(move |x| (x, y))) {
            if (x * 7 + y * 5) % 11 > 1 {
                c.paste(&[crate::paint::tools::BLACK], 1, x, y, 1);
            }
        }
        c.end();
        c
    };
    for (dense, color) in [(2, 0x1234), (3, 0x9234), (479, 0x7c1f)] {
        let (mut a, mut b) = (sheet(dense), sheet(dense));
        a.begin();
        a.fill(160, 240, color);
        a.end();
        b.fill_slowly(160, 240, color);
        assert!(b.is_behind() && b.is_busy() && !b.can_undo());
        let mut dearest = 0;
        for n in 0.. {
            let from = b.spent();
            let more = b.work();
            dearest = dearest.max(b.spent() - from);
            if !more {
                break;
            }
            assert!(n < 40);
        }
        assert!(dearest < 14_000, "{dearest}");
        assert!(looks(&a) == looks(&b), "{dense}");
        assert!(a.trail(trail::FILE) == b.trail(trail::FILE));
        assert!(b.undo() && looks(&b) == looks(&sheet(dense)));
    }
}
/// What the hand does while the colour still runs comes afterwards, and a lid that falls then loses nothing.
#[test]
fn nothing_is_lost_while_a_colour_runs() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    t.page.tools.color = tools::CRAYONS[13];
    t.page.tools.take(Tool::Bucket);
    let pour = |t: &mut Table, y| {
        t.frame(&card, Some((160.0, y)), Keys(0));
        // the hand waits a moment whether the pen has really gone
        let runs = |t: &Table| t.page.easel.as_ref().unwrap().canvas.is_behind();
        assert!((0..6).any(|_| {
            t.frame(&card, None, Keys(0));
            runs(t)
        }));
    };
    pour(&mut t, 100.0);
    // undo and redo before it is done, and a line
    t.frame(&card, None, Keys::LEFT);
    t.frame(&card, None, Keys(0));
    t.frame(&card, None, Keys::RIGHT);
    t.frame(&card, None, Keys(0));
    t.page.tools.color = tools::BLACK;
    t.page.tools.take(Tool::Marker);
    t.line(&card, (100.0, 60.0), (200.0, 60.0));
    t.wait(&card, 500);
    let c = &t.page.easel.as_ref().unwrap().canvas;
    let red = c.colour(120, 150).unwrap();
    assert!(red & 31 > 20 && red >> 10 & 31 < 12, "{red:x}");
    assert_ne!(c.colour(120, 56), Some(red));
    // the lid
    t.page.tools.color = tools::CRAYONS[7];
    t.page.tools.take(Tool::Bucket);
    pour(&mut t, 150.0);
    lids(&mut t, &card);
    let seen = t.seen();
    assert_ne!(t.page.easel.as_ref().unwrap().canvas.colour(120, 150), Some(red));
    assert!(drawings(&card).iter().any(|(_, d)| same(d, &seen)));
}
/// From note to note with the buttons: each press counts, also on the second note.
#[test]
fn notes_with_the_buttons() {
    let (card, mut t) = (Mem::new(), Table::new());
    t.wait(&card, 100);
    for k in [Keys::Y, Keys::A, Keys::DOWN, Keys::DOWN, Keys::A] {
        t.press(&card, k);
        t.wait(&card, 900);
    }
    assert_eq!(t.page.easel.as_ref().unwrap().canvas.paper(), paper::LINED);
    // the pen asks for no line
    t.frame(&card, Some((210.0, 220.0)), Keys(0));
    t.wait(&card, 400);
    assert!(t.page.sheet.as_ref().is_some_and(|(a, s)| *a == About::Main && !s.is_by_buttons()));
}
