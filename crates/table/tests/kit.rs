// SPDX-License-Identifier: GPL-3.0-only
//! The stationery in the hands of somebody who does everything at once
#[path = "../examples/common/mod.rs"]
mod common;
use common::{
    samples::{Samples, LEAVES, LETTERS, PAPER},
    Desk, LOOKS,
};
use ft_base::Rng;
use ft_draw::{Font, List, Rect};
use ft_table::kit::{fitting, Choice, Editor, Hand, Picked, Sheet, LIMIT};
use ft_view::{demo::Demo, scene::Moment, toy::Toy, Input, Keys};

fn desk(look: usize) -> Desk {
    Desk::new("table", LOOKS[look], Box::new(Samples::new(LOOKS[look].korean)), "-")
}
/// Ten thousand things that a hand can do, in all looks. Nothing breaks, and no picture gets too dear.
#[test]
fn anything_goes() {
    for look in 0..LOOKS.len() {
        let (mut d, mut rng) = (desk(look), Rng::new(look as u32 + 7));
        let keys = [Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::A, Keys::X, Keys::Y];
        let mut pen: Option<(f32, f32)> = None;
        for _ in 0..2_500 {
            pen = match rng.below(6) {
                0 => None,
                1 | 2 => Some((rng.range(0.0, 320.0), rng.range(0.0, 208.0))),
                3 => pen.map(|(x, y)| (x + rng.range(-9.0, 9.0), y + rng.range(-9.0, 9.0))),
                _ => pen,
            };
            let k = match rng.below(160) {
                0 => Keys::R, // turns the leaf
                1..=40 => keys[rng.below(7) as usize],
                _ => Keys(0),
            };
            d.frame(pen, k);
        }
        let [triangles, orders] = d.most;
        assert!(triangles < 6_000 && orders <= 60, "{triangles} triangles, {orders} orders");
    }
}
/// Nobody does anything: nothing is drawn but the clock of the song.
#[test]
fn stillness() {
    for leaf in 0..LEAVES {
        let mut d = desk(0);
        (0..leaf).for_each(|_| d.press(Keys::R));
        d.wait(4_000);
        d.drawn = 0;
        d.wait(3_000);
        assert!(d.drawn <= 4, "leaf {leaf}: {} pictures in three seconds", d.drawn);
    }
}
/// The song goes on while a note lies over the desk, and so does its clock in the bar.
#[test]
fn the_clock_goes_on_under_a_note() {
    let mut d = desk(0);
    d.press(Keys::Y);
    d.wait(1_000);
    d.drawn = 0;
    d.wait(3_000);
    assert!((2..=4).contains(&d.drawn), "{} pictures in three seconds", d.drawn);
}
/// A trembling pen that is held on a button presses it once, and one that slides off lets go of it.
#[test]
fn a_trembling_pen() {
    let (mut d, mut rng) = (desk(0), Rng::new(3));
    let sounds = d.sounds;
    for _ in 0..20 {
        d.frame(Some((260.0 + rng.range(-2.5, 2.5), 186.0 + rng.range(-2.5, 2.5))), Keys(0));
    }
    d.wait(200);
    // the eraser and the clip
    assert_eq!(d.sounds - sounds, 2);
    // beside the sheet: it goes back
    d.tap(20.0, 60.0);
    d.wait(300);
    let sounds = d.sounds;
    d.stroke(&[(260.0, 186.0), (260.0, 120.0), (160.0, 100.0)], 100);
    d.wait(200);
    assert_eq!(d.sounds - sounds, 1, "it was not let go on the eraser");
}
/// A choice is picked with the buttons only when one sees which, and never one that is off.
#[test]
fn choices_with_the_buttons() {
    let names = ["a", "b", "c", "d"].map(|n| Choice::new(n).off(n == "a" || n == "c"));
    let run = |first: Keys, keys: &[Keys]| {
        let (mut s, mut hand) = (Sheet::new(Rect::new(20.0, 170.0, 64.0, 28.0), names.to_vec()), Hand::default());
        let mut now = 1000;
        // `first`: held since before the sheet was there
        hand.step(&Input { now, dt: 16, keys: first, ..Input::default() });
        for k in [first].iter().chain(keys) {
            for keys in [*k, Keys(0)] {
                now += 16;
                hand.step(&Input { now, dt: 16, keys, ..Input::default() });
                if let Picked::One(i) = s.step(0.016, &hand) {
                    return Some(i);
                }
            }
        }
        None
    };
    let (none, down, up, a) = (Keys(0), Keys::DOWN, Keys::UP, Keys::A);
    assert_eq!(run(Keys::Y, &[a]), Some(1));
    assert_eq!(run(Keys::Y, &[down, a]), Some(3));
    assert_eq!(run(Keys::Y, &[down, down, a]), Some(1));
    assert_eq!(run(Keys::Y, &[up, a]), Some(3));
    assert_eq!(run(none, &[a]), None);
    assert_eq!(run(none, &[a, a]), Some(1));
    assert_eq!(run(none, &[down, a]), Some(1));
}
/// What the pen does with a text on paper
#[test]
fn a_pen_on_paper() {
    let mut s = Samples::new(false);
    s.leaf = PAPER;
    s.writing.at = Rect::new(16.0, 24.0, 296.0, 180.0);
    let (mut l, mut t, demo, mut now) = (List::default(), common::letters(), Demo::new(), 1000);
    let mut go = |s: &mut Samples, way: &[(f32, f32)]| {
        for touch in way.iter().map(|&p| Some(p)).chain([None, None]) {
            now += 16;
            let i = Input { now, dt: 16, touch, ..Input::default() };
            let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            s.step(&m, &i, &mut vec![]);
            l = List::default();
            s.bottom(&m, &mut l, &mut t);
        }
    };
    let row = |i: usize| 24.0 + 18.0 * i as f32 + 9.0;
    go(&mut s, &[(17.0, row(0))]);
    assert_eq!((s.editor.at(), s.editor.marked()), (0, None));
    // a second touch takes the word
    go(&mut s, &[(18.0, row(0))]);
    assert_eq!(s.editor.copy(), Some("To"));
    // a box is ticked by a touch, not by a stroke that begins there
    go(&mut s, &[(20.0, row(2))]);
    assert!(s.editor.text().contains("[x] bread"));
    go(&mut s, &[(20.0, row(3)), (40.0, row(3)), (90.0, row(3))]);
    let line = s.editor.text().find("[ ] batteries").unwrap();
    assert!(s.editor.marked().is_some_and(|m| m.start <= line + 4 && m.end > line + 4 && m.start >= line));
    // beyond the edge the text goes on line by line, and a pen that rests changes nothing
    s.editor.set(&"a line\n".repeat(60));
    s.editor.go_to(0, false);
    let long = |y: f32| [vec![(100.0, row(5))], vec![(100.0, y); 64]].concat();
    go(&mut s, &long(212.0));
    assert!((8..=14).contains(&s.writing.top), "{}", s.writing.top);
    go(&mut s, &long(10.0));
    assert_eq!(s.writing.top, 0);
    // pages turn one after the other, not all at once
    s.writing.pages = true;
    let high = s.writing.high();
    go(&mut s, &long(212.0));
    assert_eq!(s.writing.top, high);
    (s.writing.pages, s.writing.top) = (false, 0);
    // below the text is its end
    s.editor.set("one");
    go(&mut s, &[(200.0, row(9))]);
    assert_eq!(s.editor.at(), s.editor.text().len());
}
/// A name that is cut fits, and has no comma or blank before the dots.
#[test]
fn a_cut_name() {
    let t = common::letters();
    for room in 12..200 {
        let s = fitting(&t, Font::Body, "The Lighthouse Keeper, and (more) - than that", room as f32);
        assert!(t.width(Font::Body, &s) <= room, "{s}");
        let end = s.strip_suffix('…').unwrap_or("a").chars().last();
        assert!(end.is_none_or(char::is_alphanumeric) || s.contains(')'), "{s}");
    }
}
/// 64 KB: typing and drawing cost no more than with a short text.
#[test]
fn the_longest_text() {
    let type_ = |long: usize| {
        let mut d = desk(1);
        let mut s = Samples::new(false);
        s.editor = Editor::new(LIMIT);
        s.editor.set(&"The quick brown fox jumps over the lazy dog, and nobody knows why. ".repeat(1000)[..long]);
        s.leaf = LETTERS;
        d.page = Box::new(s);
        d.wait(100);
        (d.took, d.drawn) = ([0; 2], 0);
        for i in 0..50 {
            // at the end, then further up, until it is full
            d.tap(100.0, 112.0);
            if i % 9 == 0 {
                d.press(Keys::UP);
            }
        }
        assert!(d.most[0] < 6_000 && d.most[1] <= 60);
        println!("{long} bytes: step {} us, pictures {} us for {} frames", d.took[0], d.took[1], d.drawn);
        d.took
    };
    let (short, long) = (type_(400), type_(LIMIT - 4));
    assert!(long[0] < short[0] * 3 + 20_000 && long[1] < short[1] * 3 + 20_000);
}
