// SPDX-License-Identifier: GPL-3.0-only
//! Every toy and every page of the drawer as the chip gets it, for one eye and for two, while a hand is everywhere at once for
//! eight seconds. No card is there: pages with something on them, and the app around them, are in tools/chip/tour.sh.
use ft_chip::Console;
use ft_draw::{Font, Group, List, Type};
use ft_table::art;
use ft_view::{demo::Demo, model::Setting, scene::Moment, toy, Fresh, Input, Keys, View};
use std::path::Path;

fn file(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets").join(name);
    std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn hand(i: u64) -> Input {
    let t = i as f32 / 60.0;
    let place = (160.0 + 150.0 * (2.3 * t).sin(), 120.0 + 110.0 * (3.1 * t).cos());
    let keys = [Keys::A, Keys::LEFT, Keys::X, Keys::RIGHT, Keys::Y, Keys::UP, Keys::L, Keys::DOWN][i as usize / 60 % 8];
    Input {
        now: 1000 + i * 17,
        dt: 17,
        keys: if i % 60 < 8 { keys } else { Keys::default() },
        touch: (i % 90 < 60).then_some(place),
        pad: ((1.7 * t).sin(), (1.1 * t).cos()),
        tilt: ((0.9 * t).sin(), (0.7 * t).cos()),
        depth: 1.0,
        ..Input::default()
    }
}
#[test]
fn every_toy_and_page() {
    let mut c = Console::open();
    let mut seen = 0;
    for n in 0..=255 {
        let Some(mut toy) = toy::toy(n).or_else(|| ft_table::page(n)) else { continue };
        let mut groups = vec![toy.group(), ft_view::art::DEMO];
        groups.extend_from_slice(toy.also());
        groups.sort();
        groups.dedup();
        let load = |&g: &u16| art::name(g).map(|name| (g, Group::parse(file(&format!("{name}.ftg"))).unwrap()));
        c.groups(groups.iter().filter_map(load).collect(), vec![]);
        let mut letters = Type::new();
        let fonts = [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen];
        for (f, name) in fonts.into_iter().zip(["small", "body", "bold", "title", "pen"]) {
            letters.add(f, file(&format!("fonts/{name}.ftf"))).unwrap();
        }
        let model = Demo::new();
        for i in 0..480 {
            let hand = hand(i);
            let depth = if i % 16 < 8 { 0.0 } else { 1.0 };
            let m = Moment { model: &model, dt: 1.0 / 60.0, time: 0.0, tilt: hand.tilt, depth };
            toy.step(&m, &hand, &mut vec![]);
            let (mut top, mut low) = (List::default(), List::default());
            letters.begin();
            toy.top(&m, &mut top, &mut letters);
            toy.bottom(&m, &mut low, &mut letters);
            let mut new = letters.uploads();
            toy.uploads(&mut new);
            c.uploads(new);
            let done = c.frame(&format!("{n}, {i}"), &top, &low, Fresh { top: true, bottom: true }, depth);
            assert!(!done.cut && done.refused == 0, "{n}, {i}: {done:?}");
        }
        c.groups(vec![], groups);
        seen += 1;
    }
    let r = c.report();
    println!("{seen} toys and pages: {} lists, {} draws, {} words at most", r.lists, r.draws, r.longest);
    assert!(seen > 20);
    let faults: Vec<String> = r.faults.iter().map(|(f, (n, at))| format!("{f} ({n} times, first at {at})")).collect();
    assert!(faults.is_empty(), "\n  {}", faults.join("\n  "));
}

/// From the drawer to the mat and back, with both in the lists at once
#[test]
fn carried() {
    let mut c = Console::open();
    let mut seen = 0;
    macro_rules! only {
        ($($n:ident)*) => { [$((toy::$n, (|n| n == toy::$n) as fn(u8) -> bool)),*] };
    }
    for (n, is) in only!(CASSETTE GLOBE PHONE FLOPPY SPRING VIEWER) {
        let fonts = ["small", "body", "bold", "title", "pen"].map(|f| file(&format!("fonts/{f}.ftf")));
        let mut view = View::new(fonts.into()).unwrap();
        view.furnish(ft_table::page, Some(Box::new(ft_table::drawer::Drawer::new(is))));
        let mut model = Demo::new();
        model.settings[Setting::Opening as usize] = 0;
        let (mut there, mut now, mut both) = (vec![], 1000, 0);
        // the tab of the drawer, then chosen, up, and back
        let mut go = |ms: u32, touch: Option<(f32, f32)>, keys: Keys| {
            for _ in 0..ms.div_ceil(16) {
                now += 16;
                let i = Input { now, dt: 16, touch, keys, depth: 1.0, ..Input::default() };
                let fresh = view.frame(&model, &i, &mut vec![]);
                let new: Vec<u16> = view.groups().0.into_iter().filter(|g| !there.contains(g)).collect();
                there.extend(&new);
                let load = |g: u16| art::name(g).map(|name| (g, Group::parse(file(&format!("{name}.ftg"))).unwrap()));
                c.groups(new.into_iter().filter_map(load).collect(), vec![]);
                c.uploads(view.uploads());
                let done = c.frame(&format!("{n}, {now}"), &view.top, &view.bottom, fresh, 1.0);
                assert!(!done.cut && done.refused == 0, "{n}, {now}: {done:?}");
                both += view.toy().is_some() as u32;
            }
        };
        go(100, None, Keys(0));
        go(50, Some((224.0, 12.0)), Keys(0));
        go(1000, None, Keys(0));
        go(16, None, Keys::A);
        go(200, None, Keys(0));
        for at in [200, 300, 600, 1000] {
            go(16, None, Keys::A);
            go(at, None, Keys(0));
            go(16, None, Keys::B);
            go(1000, None, Keys(0));
        }
        assert!(both > 60, "{n} was never out");
        c.groups(vec![], there);
        seen += 1;
    }
    let r = c.report();
    println!("{seen} toys on their way: {} lists, {} draws, {} words at most", r.lists, r.draws, r.longest);
    let faults: Vec<String> = r.faults.iter().map(|(f, (n, at))| format!("{f} ({n} times, first at {at})")).collect();
    assert!(faults.is_empty(), "\n  {}", faults.join("\n  "));
}
