// SPDX-License-Identifier: MIT
use super::*;
use crate::{art, demo::Demo};
use ft_base::Rng;
use ft_draw::Group;
use ft_soft::Chip;
use std::path::{Path, PathBuf};

const FRAME: f32 = 1.0 / 60.0;
const HERE: Sprite = Sprite { tex: art::demo::PAGE, x: 0, y: 0, w: 64, h: 56, scale: 1 };
const CARD: Nine = Nine { sprite: HERE, edge: [8; 4], repeat: false };
const DRESS: Dress = Dress {
    room: Sprite { tex: art::demo::WALL, x: 0, y: 0, w: 412, h: 240, scale: 1 },
    room_z: 11.0,
    ground: 120.0,
    crate_mesh: art::demo::CRATE,
    crate_tex: art::demo::WOOD,
    crate_glass: false,
    edge: Rgba::WHITE,
    shadow: HERE,
    label: CARD,
    tag: CARD,
    ink: Rgba::BLACK,
    note: Rgba::BLACK,
    rule: Rgba::BLACK,
};

struct Bench {
    crates: Crates,
    demo: Demo,
    time: f64,
}
impl Bench {
    fn new(albums: u32, at: u32) -> Bench {
        let mut b = Bench { crates: Crates::new(), demo: Demo::crowd(albums), time: 0.0 };
        b.crates.put(at);
        b.step(0.0);
        b
    }
    fn step(&mut self, dt: f32) -> (u32, bool) {
        self.pushed(0.0, dt)
    }
    fn pushed(&mut self, x: f32, dt: f32) -> (u32, bool) {
        self.time += dt as f64;
        let m = Moment { model: &self.demo, dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        self.crates.push(x, &m);
        self.crates.step(&m)
    }
    /// Seconds until nothing moves any more
    fn settle(&mut self) -> f32 {
        let from = self.time;
        while self.step(FRAME).1 {
            assert!(self.time - from < 2.0, "it does not come to rest");
        }
        (self.time - from) as f32
    }
    fn list(&mut self) -> List {
        let m = Moment { model: &self.demo, dt: 0.0, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        let (mut l, mut t) = (List::default(), letters());
        t.begin();
        self.crates.draw(&m, &DRESS, &mut l, &mut t);
        l
    }
    /// The furthest that a record in sight still has to go
    fn off(&self) -> f32 {
        let c = &self.crates;
        let far = |r: &Record| {
            let to = c.goal(r.v, r.album, r.row);
            (0..3).map(|i| (r.s[i].at - to[i]).abs()).fold(0.0, f32::max)
        };
        c.ring.iter().filter(|r| r.used).map(far).fold((c.row.at - c.row_aim as f32).abs(), f32::max)
    }
}
fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}
fn letters() -> Type {
    let mut t = Type::new();
    for (f, name) in [(Font::Small, "small"), (Font::Body, "body"), (Font::Title, "title"), (Font::Pen, "pen")] {
        t.add(f, std::fs::read(assets().join(format!("fonts/{name}.ftf"))).unwrap()).unwrap();
    }
    t
}
fn same(a: &List, b: &List) -> bool {
    a.cmds == b.cmds && a.verts == b.verts && a.mats == b.mats && a.cameras == b.cameras && a.looks == b.looks
}

#[test]
fn rest_is_rest() {
    let mut b = Bench::new(400, 72);
    let first = b.list();
    for _ in 0..200 {
        assert_eq!(b.step(FRAME), (0, false));
    }
    assert!(same(&first, &b.list()));
    // there and back again
    b.crates.step_by(1);
    assert!(b.settle() > 0.1);
    assert!(!same(&first, &b.list()));
    b.crates.step_by(-1);
    b.settle();
    assert!(same(&first, &b.list()));
}
#[test]
fn ten_thousand_flips_end_in_the_same_picture() {
    for albums in [1, 2, 3, 40, 400, 2000] {
        let mut b = Bench::new(albums, 0);
        let mut r = Rng::new(albums);
        for _ in 0..10_000 {
            match r.below(12) {
                0..=4 => b.crates.step_by(1),
                5..=8 => b.crates.step_by(-1),
                9 => b.crates.step_by(r.below(9) as i32 - 4),
                10 if r.below(4) == 0 => b.crates.go(r.below(albums + 2)),
                _ => (),
            }
            let x = r.below(5).saturating_sub(2) as f32 * 0.5 - 0.5 * r.below(3) as f32;
            b.pushed(if r.below(3) == 0 { x } else { 0.0 }, r.below(40) as f32 / 1000.0);
            assert!(b.crates.front() < albums);
        }
        b.settle();
        let mut direct = Bench::new(albums, b.crates.front());
        assert!(same(&b.list(), &direct.list()), "{albums} albums, at {}", b.crates.front());
        assert_eq!(b.crates.seen, direct.crates.seen);
    }
}
#[test]
fn barely_pushed_and_the_cross_are_one_record() {
    let mut b = Bench::new(400, 100);
    for x in [0.25, 0.38, 0.41, 0.3] {
        for _ in 0..180 {
            b.pushed(x, FRAME);
        }
        for _ in 0..20 {
            b.pushed(0.0, FRAME);
        }
    }
    assert_eq!(b.crates.front(), 104);
    b.pushed(-0.3, FRAME);
    assert_eq!(b.crates.front(), 103, "at once");
    b.step(FRAME);
    // no press is lost, however fast they come
    let mut flips = 0;
    for _ in 0..11 {
        b.crates.step_by(1);
        flips += b.step(0.004).0;
    }
    assert_eq!(b.crates.front(), 114);
    while b.crates.hand != b.crates.aim {
        flips += b.step(FRAME).0;
    }
    assert_eq!(flips, 11);
}
#[test]
fn held_grows_from_3_to_25_a_second() {
    let mut b = Bench::new(2000, 0);
    let mut at = vec![];
    for _ in 0..60 * 4 {
        b.pushed(1.0, FRAME);
        at.push(b.crates.front() as i32);
        assert!(b.crates.aim - b.crates.hand <= 4, "the hand keeps up");
    }
    let rate = |from: f32, to: f32| (at[(to * 60.0) as usize] - at[(from * 60.0) as usize]) as f32 / (to - from);
    assert_eq!(at[0], 1);
    assert!((2.0..=5.0).contains(&rate(0.3, 0.8)), "{}", rate(0.3, 0.8));
    assert!((24.0..=26.0).contains(&rate(2.5, 3.9)), "{}", rate(2.5, 3.9));
    // let go: a quarter of a second later nothing is off by more than a point of the screen
    let front = b.crates.front();
    for _ in 0..15 {
        b.pushed(0.0, FRAME);
    }
    assert_eq!(b.crates.front(), front);
    assert!(b.crates.hand == b.crates.aim && b.off() < 0.01, "{}", b.off());
}
#[test]
fn a_letter_is_never_more_than_half_a_second_away() {
    for (from, to) in [(0, 1999), (1999, 0), (10, 1445), (700, 790), (790, 700), (100, 119), (119, 100), (30, 75)] {
        let mut b = Bench::new(2000, from);
        b.crates.go(to);
        assert_eq!(b.crates.front(), to);
        let mut flips = 0;
        for _ in 0..30 {
            flips += b.step(FRAME).0;
        }
        assert!(b.off() < 0.01, "{from} to {to}: {}", b.off());
        assert!(flips >= 10, "{from} to {to}: a jump");
    }
}
/// Many goals in short order, as a finger on the strip of letters gives them
#[test]
fn a_finger_on_the_letters() {
    let mut b = Bench::new(2000, 0);
    for i in 0..60 {
        b.crates.go(i * 33);
        for _ in 0..2 {
            b.step(FRAME);
            assert!(b.crates.seen.iter().filter(|s| s.x.abs() < 0.7).count() > 3, "an empty box in the middle");
        }
    }
    assert!(b.settle() < 0.7);
    assert!(same(&b.list(), &Bench::new(2000, 59 * 33).list()));
}
#[test]
fn no_way_out_of_the_numbers() {
    let mut b = Bench::new(2000, 1000);
    let mut r = Rng::new(5);
    for _ in 0..120_000 {
        let dt = [0.1, 0.1, 0.1, 0.016, 0.0, -1.0, f32::NAN, 40.0][r.below(8) as usize];
        if r.below(9) == 0 {
            b.crates.go(r.below(2000));
        }
        b.time = 0.0;
        b.pushed([0.0, 1.0, -1.0, f32::NAN][r.below(4) as usize], dt);
        for s in &b.crates.seen {
            let [z, y, lean] = s.pose;
            assert!((-1.0..0.3).contains(&z) && (-0.5..0.25).contains(&y) && (-0.4..0.8).contains(&lean), "{s:?}");
        }
    }
}
/// The board in front is as thick as z 0.74 to 0.79, the one behind ends at -1.0. A two hundredth
/// is less than half a point.
#[test]
fn no_record_goes_through_the_box() {
    let mut b = Bench::new(400, 80);
    let mut r = Rng::new(9);
    for i in 0..4000 {
        match i % 50 {
            0 => b.crates.go(r.below(400)),
            25..=40 if i % 5 == 0 => b.crates.step_by(if i % 100 < 50 { 1 } else { -1 }),
            _ => (),
        }
        b.step(FRAME);
        for s in &b.crates.seen {
            for (y, z) in [(1.0, 0.015), (0.5, 0.015), (0.0, -0.015), (1.0, -0.015)] {
                let p = place(s).point([0.0, y, z]);
                assert!(p[2] > -1.005 && (p[2] < 0.77 || p[1] > 0.5), "{s:?} at {p:?}");
            }
        }
    }
}
#[test]
fn any_number_of_albums_and_any_change_of_it() {
    let mut b = Bench::new(0, 0);
    assert_eq!((b.crates.front(), b.step(FRAME)), (0, (0, false)));
    let mut out = vec![];
    b.crates.wants(&mut out);
    assert!(out.is_empty());
    b.crates.go(3);
    b.crates.step_by(-1);
    let mut r = Rng::new(3);
    for _ in 0..3000 {
        if r.below(5) == 0 {
            b.demo = Demo::crowd([0, 1, 2, 17, 2000][r.below(5) as usize]);
        }
        b.crates.step_by(r.below(3) as i32 - 1);
        b.crates.go(r.below(3000));
        b.step(FRAME);
        let n = b.demo.rows(Shelf::Albums);
        assert!(b.crates.front() < n.max(1));
        assert!(b.crates.seen.iter().all(|s| s.album < n));
        out.clear();
        b.crates.wants(&mut out);
        assert_eq!(out.first().copied(), (n > 0).then_some(b.crates.front()));
        assert!(out.len() <= 64 && out.iter().all(|a| *a < n));
    }
}
#[test]
fn covers_in_sight_are_wanted() {
    for at in [0, 5, 86, 87, 88, 399] {
        let b = Bench::new(400, at);
        let mut out = vec![];
        b.crates.wants(&mut out);
        assert!(b.crates.seen.iter().all(|s| out.contains(&s.album)), "at {at}");
        out.sort();
        assert!(out.windows(2).all(|w| w[0] < w[1]), "twice");
    }
}
#[test]
fn a_cover_comes_over_its_paper_and_nothing_else_moves() {
    let mut b = Bench::new(400, 72);
    b.demo.late = vec![72];
    b.step(FRAME);
    let look = |b: &Bench| b.crates.seen.iter().find(|s| s.album == 72).copied().unwrap();
    let before = look(&b);
    assert!(before.cover.is_none() && before.paper.is_some());
    b.demo.late.clear();
    let mut time = 0.0;
    while b.step(FRAME).1 {
        time += FRAME;
        let now = look(&b);
        assert_eq!((now.pose, now.paper), (before.pose, before.paper));
    }
    assert!((0.13..0.18).contains(&time), "{time}");
    assert_eq!(look(&b).shown, 1.0);
}
/// It turned from grey to the colours of the cover in one step, just before the cover came.
#[test]
fn the_colours_of_a_paper_come_softly() {
    let mut b = Bench::new(400, 72);
    b.demo.late = vec![72];
    b.demo.plain = true;
    b.step(FRAME);
    let look = |b: &Bench| b.crates.seen.iter().find(|s| s.album == 72).copied().unwrap();
    assert!(look(&b).paper.is_none());
    b.demo.plain = false;
    let mut was = 0.0;
    while b.step(FRAME).1 {
        let now = look(&b);
        assert!(now.paper.is_some() && now.warm > was && now.warm - was < 0.2, "{was} {}", now.warm);
        was = now.warm;
    }
    assert_eq!(was, 1.0);
}
#[test]
fn one_record_for_the_other_lists() {
    let mut b = Bench::new(400, 72);
    let mut t = letters();
    let mut show = |b: &mut Bench, album: Option<u32>, name: &str| {
        b.time += FRAME as f64;
        let m = Moment { model: &b.demo, dt: FRAME, time: b.time, tilt: (0.0, 0.0), depth: 1.0 };
        let mut l = List::default();
        t.begin();
        let again = b.crates.draw_one(&m, &DRESS, album, None, name, "", &mut l, &mut t);
        (again, b.crates.one.up)
    };
    assert!(!show(&mut b, Some(3), "a").0, "it is there at once");
    // eight rows go by, then it is the last one after 0.15 s
    for i in 4..12 {
        assert!(show(&mut b, Some(i), "a").0);
    }
    let mut frames = 1;
    while show(&mut b, Some(11), "a").0 {
        frames += 1;
    }
    assert!(frames <= 11 && b.crates.one.up.album == 11, "{frames}");
    show(&mut b, None, "somebody");
    while show(&mut b, None, "somebody").0 {}
    assert_eq!(b.crates.one.up.seed, sum("somebody"));
    assert!(show(&mut b, None, "somebody else").0);
}
/// 1,500 triangles, 60 orders and three and a half screens of points for one eye, wherever the hand is and however it moves
#[test]
fn within_the_budget() {
    let mut chip = Chip::new();
    for g in [art::CRATES, art::DEMO] {
        let file = std::fs::read(assets().join(format!("{}.ftg", art::GROUPS[g as usize]))).unwrap();
        chip.load(g, &Group::parse(file).unwrap());
    }
    let mut most = [0; 3];
    // with covers, and with names on paper for all of them
    for late in [0, 2000] {
        let mut b = Bench::new(2000, 72);
        b.demo.late = (0..late).collect();
        for i in 0..120 {
            match i {
                0 => b.crates.go(1445),
                30 => b.crates.go(20),
                60 => b.crates.go(21),
                _ => (),
            }
            b.pushed(if i > 70 { 1.0 } else { 0.0 }, 1.0 / 30.0);
            let n = chip.count(&b.list());
            for (most, n) in most.iter_mut().zip([n.triangles, n.orders, n.points]) {
                *most = n.max(*most);
            }
        }
    }
    assert!(most[0] <= 1500 && most[1] <= 60 && most[2] <= 336_000, "{most:?}");
}
/// However long the words are, the label stands in the middle, between the small ones, and below the chosen record.
#[test]
fn long_names_have_room() {
    let mut t = letters();
    let short = ["", "길", "겨울 방학", "Blue Bicycle"].map(String::from);
    let long = ["긴 이름 ", "가나다라", "WWWW", "The long way home ", "東京の夜"].map(|s| s.repeat(20));
    for name in short.iter().chain(&long) {
        for note in short.iter().chain(&long[..1]) {
            for (tags, room) in [([None; 2], 170), ([Some(["ㄱ", "ㄴ"]); 2], 136)] {
                let mut l = List::default();
                l.nine(&CARD, Rect::new(0.0, 0.0, 99.0, 99.0), Rgba::WHITE, 0.0);
                let nine = l.verts.len();
                l.clear(Rgba::BLACK);
                t.begin();
                assert!(!Label::default().draw(&DRESS, &mut l, &mut t, [name, note, " · 2011"], tags, FRAME));
                let at: Vec<_> = l.verts.iter().map(|v| (v.x as i32 / 16, v.y as i32 / 16)).collect();
                let small = if tags[0].is_some() { 2 * nine } else { 0 };
                let (x, y) = (at[..nine].iter().map(|p| p.0), at[..nine].iter().map(|p| p.1));
                let (x, y) = (x.clone().min().unwrap()..=x.max().unwrap(), y.clone().min().unwrap()..=y.max().unwrap());
                assert!(
                    x.start() + x.end() == 400 && x.end() - 200 <= room && *y.start() >= 168,
                    "{name}: {x:?} {y:?}"
                );
                let mut words = at[nine + small..].iter().filter(|p| small == 0 || (64..336).contains(&p.0));
                assert!(words.all(|p| x.contains(&p.0) && y.contains(&p.1)), "{name} / {note}");
            }
        }
    }
}
/// `5 songs` stays that behind a name that is written from the right.
#[test]
fn the_number_stands_behind_every_name() {
    let mut t = letters();
    let mut last = |who: &str| {
        let mut l = List::default();
        t.begin();
        Label::default().draw(&DRESS, &mut l, &mut t, ["A", who, " · 5 songs"], [None; 2], FRAME);
        l.verts.iter().rev().take(24).map(|v| (v.u, v.v)).collect::<Vec<_>>()
    };
    assert_eq!(last("Ann"), last("\u{5D0}\u{5D1}"));
}
/// Held against the end the last record gives a little once, and then all is still, however long. Without records nothing moves.
#[test]
fn the_end_is_quiet() {
    for (albums, way) in [(400, 1.0), (400, -1.0), (1, 1.0), (0, 1.0)] {
        let mut b = Bench::new(albums, if way > 0.0 { albums.saturating_sub(1) } else { 0 });
        let first = b.list();
        assert_eq!(b.pushed(way, FRAME).1, albums > 0);
        let moved = (0..180).filter(|_| b.pushed(way, FRAME).1).count();
        assert!(moved < 40, "{moved} frames");
        assert!(same(&first, &b.list()));
    }
}
/// Half the width of the label in the picture drawn last
fn half(b: &Bench) -> f32 {
    b.crates.label.size[0]
}
#[test]
fn the_label_grows_when_the_records_stand() {
    let mut b = Bench::new(400, 0);
    let mut t = letters();
    let mut frame = |b: &mut Bench, pad: f32| {
        let moves = b.pushed(pad, FRAME).1;
        let m = Moment { model: &b.demo, dt: FRAME, time: b.time, tilt: (0.0, 0.0), depth: 1.0 };
        let mut l = List::default();
        t.begin();
        (b.crates.draw(&m, &DRESS, &mut l, &mut t) || moves, l)
    };
    let mut wide = vec![];
    let mut was = (0.0, 0.0);
    for i in 0..240 {
        frame(&mut b, if i < 200 { 1.0 } else { 0.0 });
        let now = (half(&b), b.crates.label.size[1]);
        if i > 0 {
            assert!((now.0 - was.0).abs() < 13.0 && (now.1 - was.1).abs() < 10.0, "it jumps: {was:?} {now:?}");
        }
        was = now;
        wide.push(now.0);
    }
    assert!(wide[40..200].iter().all(|w| *w == wide[40]), "it twitches while the records run");
    // one by one: the same picture as without a way there, long names and short ones
    for _ in 0..40 {
        b.crates.step_by(1);
        let mut frames = 0;
        let last = loop {
            let (again, l) = frame(&mut b, 0.0);
            frames += 1;
            if !again {
                break l;
            }
        };
        assert!(frames < 45, "{frames}");
        let mut there = Bench::new(400, b.crates.front());
        assert!(same(&last, &frame(&mut there, 0.0).1), "at {}", b.crates.front());
    }
}
/// However long the list has been still before, and whatever else was moved meanwhile
#[test]
fn a_new_record_always_comes_up() {
    let mut b = Bench::new(400, 72);
    let mut t = letters();
    let mut show = |b: &mut Bench, name: &str| {
        b.time += FRAME as f64;
        let m = Moment { model: &b.demo, dt: FRAME, time: b.time, tilt: (0.0, 0.0), depth: 1.0 };
        let mut l = List::default();
        t.begin();
        b.crates.draw_one(&m, &DRESS, None, None, name, "", &mut l, &mut t)
    };
    assert!(!show(&mut b, "somebody"));
    b.time += 20.0;
    assert!(show(&mut b, "somebody else"));
    // the one that goes down keeps its name
    assert_eq!(b.crates.one.name, "somebody");
    while show(&mut b, "somebody else") {}
    assert_eq!(b.crates.one.name, "somebody else");
    b.crates.hidden();
    assert!(!show(&mut b, "a third"), "it is there when the page opens");
}
/// The wall and the ground are left out behind the boxes: nowhere may that be seen, for both eyes, wherever the boxes are.
#[test]
fn no_hole_behind_the_boxes() {
    let mut chip = Chip::new();
    for g in [art::CRATES, art::DEMO] {
        let file = std::fs::read(assets().join(format!("{}.ftg", art::GROUPS[g as usize]))).unwrap();
        chip.load(g, &Group::parse(file).unwrap());
    }
    for albums in [0, 1, 400] {
        let mut b = Bench::new(albums, 0);
        for i in 0..12 {
            if i == 1 {
                b.crates.go(200);
            }
            b.step(0.05);
            let mut l = b.list();
            l.ground = Rgba::hex(0xFF00FF);
            for eye in chip.eyes(&l, 400, 240, 1.0) {
                let holes = (0..400 * 240).filter(|i| eye.at(i % 400, i / 400) == [255, 0, 255]).count();
                assert_eq!(holes, 0, "{albums} albums, picture {i}");
            }
        }
    }
}
/// Empty glass boxes leave the back wall and floor most exposed. A full
/// background behind them must make no difference, even between two stops.
#[test]
fn glass_boxes_hide_the_same_room_for_both_eyes() {
    let d = *crate::skin::theme(crate::skin::LAGOON).dress();
    let mut chip = Chip::new();
    let g = art::LAGOON;
    let file = std::fs::read(assets().join(format!("{}.ftg", art::GROUPS[g as usize]))).unwrap();
    chip.load(g, &Group::parse(file).unwrap());
    let (model, mut t) = (Demo::new(), letters());
    t.begin();
    for shift in [0.0, -0.39, 0.67] {
        let boxes = [shift - PITCH, shift, shift + PITCH];
        let mut seen = List::default();
        room(&camera(), &d, &boxes, &mut seen);
        let points = chip.count(&seen).points;
        if shift == 0.0 {
            assert!(points > 0 && points < 48_000, "{points} points of wall and floor");
        }
        let (mut cut, mut full) = (List::default(), List::default());
        room(&camera(), &d, &[], &mut full);
        for l in [&mut cut, &mut full] {
            picture(&model, &boxes, &[], "", &d, l, &mut t);
        }
        for eye in [-1.0, 0.0, 1.0] {
            let draw = |l| chip.draw(l, 400, 240, eye);
            assert!(draw(&cut) == draw(&full), "room showing through the box at {shift}, eye {eye}");
        }
    }
}
/// In front of the glass at most 6 points, behind it at most 12
#[test]
fn easy_on_the_eyes() {
    let mut b = Bench::new(400, 72);
    let l = b.list();
    for v in &l.verts {
        assert!((-6 * 16..=12 * 16).contains(&(v.z as i32)), "{v:?}");
    }
    let c = camera();
    for z in [-1.05, 0.79] {
        for y in [0.0, 0.8] {
            let deep = project(&c, [0.0, y, z]).2;
            assert!((-6.0..=12.0).contains(&deep), "{deep}");
        }
    }
    let chosen = b.crates.seen.iter().find(|s| s.album == 72).unwrap();
    let deep = project(&c, place(chosen).point([0.0, 0.6, 0.015])).2;
    assert!((0.0..4.0).contains(&deep), "{deep}");
}

impl Bench {
    fn preview(&mut self, t: &mut Type, a: Option<u32>, track: Option<Tex>, dt: f32) -> bool {
        self.time += dt as f64;
        let m = Moment { model: &self.demo, dt, time: self.time, tilt: (0.0, 0.0), depth: 1.0 };
        let mut l = List::default();
        t.begin();
        self.crates.draw_one(&m, &DRESS, a, track, "row", "", &mut l, t)
    }
    fn preview_until_still(&mut self, t: &mut Type, a: u32) -> usize {
        for frame in 0..40 {
            let rack = &self.crates;
            if frame > 0 && (rack.row.at - rack.row_aim as f32).abs() < 0.01 {
                for side in -1..=1 {
                    assert_eq!(rack.box_at(rack.row_aim + side), rack.box_of(a as i32) + side);
                }
            }
            if !self.preview(t, Some(a), None, FRAME) {
                assert!(self.crates.calm);
                assert_eq!(self.crates.album as u32, a);
                assert_eq!(self.crates.row.at, self.crates.box_of(a as i32) as f32);
                assert_eq!(self.crates.seen.iter().filter(|s| s.album == a && s.x == 0.0).count(), 1);
                let mut out = vec![a];
                self.crates.wants(&mut out);
                assert_eq!(out.iter().filter(|&&i| i == a).count(), 1);
                assert!(self.crates.seen.iter().all(|s| out.contains(&s.album)));
                return frame;
            }
        }
        panic!("preview did not settle at {a}");
    }
}

#[test]
fn list_rows_reach_the_real_record_on_both_card_layouts() {
    // Album indices in the same 26-row folder of two different libraries.
    for (count, bookmark, expected, tracks) in [
        (
            69,
            27,
            16,
            [7, 8, 9, 36, 31, 34, 34, 34, 34, 58, 34, 34, 29, 54, 53, 22, 38, 41, 23, 37, 59, 18, 49, 30, 16, 51],
        ),
        (
            67,
            10,
            15,
            [6, 7, 8, 39, 30, 34, 34, 34, 34, 58, 34, 34, 28, 54, 53, 21, 41, 44, 22, 40, 59, 17, 49, 29, 15, 51],
        ),
    ] {
        let mut b = Bench::new(count, bookmark);
        let mut t = letters();
        let mut visited = [false; 7];
        let mut crossings = 0;
        for (k, a) in tracks.into_iter().enumerate() {
            let from = b.crates.row.at;
            let to = b.crates.box_of(a as i32);
            visited[to as usize] = true;
            if k != 0 && from != to as f32 {
                crossings += 1;
                assert!(b.preview(&mut t, Some(a), None, FRAME));
                let motion = b.crates.row.at - from;
                assert!(motion * (to as f32 - from) > 0.0 && motion.abs() < 1.0);
            }
            let frames = b.preview_until_still(&mut t, a);
            if k == 0 || tracks[k - 1] == a {
                assert_eq!(frames, 0);
            }
            assert_eq!(b.crates.front(), bookmark);
            // Same records, horizontal offsets, height and lean as opening Albums there.
            let at = Bench::new(count, a);
            let shape = |s: &Seen| (s.album, s.x, s.pose);
            assert!(at.crates.seen.iter().map(shape).eq(b.crates.seen.iter().map(shape)));
        }
        assert!(visited.into_iter().all(|v| v));
        assert_eq!(crossings, expected);
        assert_eq!(b.step(FRAME).0, 0);
        assert_eq!(b.crates.seen, Bench::new(count, bookmark).crates.seen);
    }
}
#[test]
fn list_skips_reversals_and_reindex_have_no_backlog() {
    let mut t = letters();
    let mut b = Bench::new(12000, 203);
    let mut rng = Rng::new(55);
    for i in 0..350 {
        let a = match i % 5 {
            0 => 0,
            1 => 11999,
            _ => rng.below(12000),
        };
        b.preview(&mut t, Some(a), None, [FRAME, 2.0 * FRAME, 0.0, 4.0 * FRAME][i % 4]);
        assert!((b.crates.aim - b.crates.hand).abs() <= 18);
        assert!((b.crates.row_aim as f32 - b.crates.row.at).abs() <= 4.0);
        assert_eq!(b.crates.front(), 203);
        assert!(b.crates.seen.iter().all(|s| s.album < 12000 && s.x.is_finite()));
    }
    b.preview_until_still(&mut t, 67);
    b.preview(&mut t, Some(11999), None, FRAME);
    b.demo = Demo::crowd(2);
    b.preview(&mut t, Some(11999), None, FRAME);
    assert_eq!(b.crates.one.up.album, NO_ALBUM);
    assert_eq!(b.crates.front(), 1);
    b.preview_until_still(&mut t, 0);
    b.demo = Demo::crowd(0);
    b.preview(&mut t, None, None, FRAME);
    assert!(b.crates.seen.is_empty());
    b.demo = Demo::crowd(140);
    b.crates.put(12);
    b.preview_until_still(&mut t, 121);
    b.crates.hidden();
    b.step(FRAME);
    assert_eq!(b.crates.seen, Bench::new(140, 12).crates.seen);
}
#[test]
fn a_different_track_jacket_does_not_move_the_record_or_leak_into_albums() {
    let mut b = Bench::new(69, 34);
    let mut t = letters();
    let before = b.crates.seen.clone();
    for tex in [art::demo::WOOD, art::demo::PAGE] {
        b.preview(&mut t, Some(34), Some(tex), FRAME);
        for (now, old) in b.crates.seen.iter().zip(&before) {
            assert_eq!((now.album, now.x, now.pose), (old.album, old.x, old.pose));
            assert_eq!(now.cover, if now.album == 34 { Some(tex) } else { old.cover });
        }
        assert!(b.crates.calm);
    }
    b.settle();
    assert_eq!(b.crates.seen, before);
}
