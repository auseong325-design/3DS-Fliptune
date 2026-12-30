//! Buttons with another duty
use super::*;
use crate::{
    model::{Model, BUTTONS, DUTIES},
    screens::duty::{name, shown, Duty},
    toy::STICKY,
};

/// Gives the button in this place this duty, by hand, and goes back to the play page.
fn give(r: &mut Rig, button: usize, duty: Duty) {
    r.tap_on(at::TABS[4]);
    let part = r.names("small");
    assert!(part.len() >= 4);
    let at = crate::screens::PARTS[2];
    r.tap_on(at);
    let first = r.view.screens.lines.iter().position(|l| matches!(l, Line::Button(..))).unwrap();
    r.view.screens.set.choose((first + button) as u32, true);
    r.press(Keys::A);
    // on the leaf where it stands
    let leaf = shown().position(|d| d == duty as u8).unwrap() / 12;
    while r.view.screens.sheet.as_ref().unwrap().leaf.at as usize != leaf {
        let back = r.view.screens.sheet.as_ref().unwrap().leaf.at as usize > leaf;
        r.press(if back { Keys::L } else { Keys::R });
        r.wait(800);
    }
    r.tap_name("choice", name(&KOREAN, duty as u8));
    assert_eq!(r.wishes(), [Intent::Duty(button as u8, duty as u8)]);
    assert_eq!(r.on("choice"), [name(&KOREAN, duty as u8)]);
    r.press(Keys::B);
    r.tap_on(at::TABS[0]);
}
#[test]
fn headset_options_are_separate_switches_before_the_button_assignments() {
    for (language, letters) in [(1, 0), (1, 1), (2, 0), (2, 1)] {
        let mut demo = Demo::new();
        demo.settings[Setting::Language as usize] = language;
        demo.settings[Setting::Letters as usize] = letters;
        let mut r = Rig::new(demo);
        r.tap_on(at::TABS[4]);
        r.tap_on(crate::screens::PARTS[2]);
        for (setting, to) in [(Setting::PauseOnUnplug, 0), (Setting::HeadsetRemote, 1)] {
            let lines = &r.view.screens.lines;
            let index = lines.iter().position(|l| matches!(l, Line::Pick(s, ..) if *s == setting)).unwrap();
            assert!(index < lines.iter().position(|l| matches!(l, Line::Button(..))).unwrap());
            assert_eq!(r.demo.setting(setting), 1 - to);
            let cell: usize =
                lines[..index].iter().map(|l| if let Line::Pick(_, _, names, _) = l { names.len() } else { 1 }).sum();
            let touch = r.seen("value")[cell + to as usize].1;
            r.tap_on(touch);
            assert_eq!(r.wishes(), [Intent::Set(setting, to)]);
            assert_eq!(r.demo.setting(setting), to);
            // Reopen Controls, navigate from the first row and undo with the buttons alone.
            r.tap_on(crate::screens::PARTS[1]);
            r.press(Keys::X);
            for _ in 0..index {
                r.press(Keys::DOWN);
            }
            r.press(Keys::A);
            assert_eq!(r.wishes(), [Intent::Set(setting, 1 - to)]);
        }
    }
}
#[test]
fn every_button_can_do_something_else() {
    let mut r = rig();
    // as it is at first
    r.press(Keys::A);
    r.press(Keys::SELECT);
    r.press(Keys::LEFT);
    r.press(Keys::ZR);
    let id = r.demo.now().id;
    assert!(matches!(r.wishes()[..], [Intent::Toggle, Intent::Star(..), Intent::Prev, Intent::Next]), "{id}");
    give(&mut r, 0, Duty::Shuffle);
    r.press(Keys::A);
    assert!(matches!(r.wishes()[..], [Intent::Shuffle(_)]));
    give(&mut r, 1, Duty::Lyrics);
    r.press(Keys::X);
    assert_eq!(r.view.screens.page, Page::Lyrics);
    r.press(Keys::B);
    r.tap_on(at::TABS[0]);
    // the menu is still there for the finger
    r.tap_on(at::SMALL[3]);
    assert!(r.view.screens.sheet.is_some());
    r.press(Keys::B);
    // held, 5 seconds become more and more
    give(&mut r, 7, Duty::On);
    r.keep(Keys::DOWN, 2000);
    r.wait(100);
    let all = r.wishes();
    assert!(all.len() > 3 && all.iter().all(|i| matches!(i, Intent::SeekBy(5000..))), "{all:?}");
    give(&mut r, 7, Duty::Queue);
    r.press(Keys::DOWN);
    assert_eq!(r.view.screens.page, Page::Queue);
}
#[test]
fn short_and_long_on_the_shoulders() {
    let mut r = rig();
    r.keep(Keys::L, 1200);
    r.wait(100);
    assert!(r.wishes().iter().all(|i| matches!(i, Intent::SeekBy(-5000))));
    give(&mut r, 9, Duty::Repeat);
    // on every page, once for each time it is held, and then not the short one as well
    r.tap_on(at::TABS[1]);
    r.keep(Keys::L, 3000);
    r.wait(100);
    assert!(matches!(r.wishes()[..], [Intent::Repeat(_)]));
    r.press(Keys::L);
    assert_eq!(r.wishes(), [Intent::Prev]);
    // with nothing for long the short one waits for the end
    give(&mut r, 9, Duty::Nothing);
    r.keep(Keys::L, 900);
    r.wait(100);
    assert_eq!(r.wishes(), [Intent::Prev]);
    // the menu belongs to the play page
    give(&mut r, 10, Duty::Menu);
    r.tap_on(at::TABS[2]);
    r.press(Keys::R);
    assert_eq!(r.view.screens.page, Page::Play);
    assert_eq!(r.names("choice").len(), 9);
}
#[test]
fn every_duty_stands_on_the_sheet_once() {
    let all: std::collections::BTreeSet<_> = shown().collect();
    assert!((0..DUTIES).eq(all) && shown().count() == DUTIES as usize);
    let names: std::collections::BTreeSet<_> = shown().map(|d| name(&KOREAN, d)).collect();
    assert_eq!(names.len(), DUTIES as usize);
}
#[test]
fn the_drawer_a_note_and_the_upper_screen() {
    let mut r = rig();
    give(&mut r, 3, Duty::Upper);
    for to in [1, 2, 3, 0] {
        r.press(Keys::SELECT);
        assert_eq!(r.wishes(), [Intent::Set(Setting::Upper, to)]);
    }
    r.view.screens.pages = leaf;
    give(&mut r, 1, Duty::Note);
    r.press(Keys::X);
    r.wait(300);
    assert_eq!((r.view.screens.page, r.view.screens.out.last().map(|o| o.number)), (Page::Drawer, Some(STICKY)));
    r.press(Keys::B);
    r.wait(300);
    assert_eq!((r.view.screens.page, r.view.screens.out.len()), (Page::Play, 0));
    assert_eq!(r.wishes(), [Intent::Hush]);
    // there is nothing to put it on
    r.demo.state = Playing::Nothing;
    r.press(Keys::X);
    assert_eq!((r.view.screens.page, r.view.screens.out.len()), (Page::Play, 0));
    // from every page, with a shoulder
    give(&mut r, 9, Duty::Drawer);
    r.tap_on(at::TABS[2]);
    r.keep(Keys::L, 1200);
    r.wait(100);
    assert_eq!(r.view.screens.page, Page::Drawer);
}
#[test]
fn only_buttons_that_are_there() {
    let mut r = rig();
    r.demo.status.new = false;
    let lines = |r: &Rig| {
        let all = sheets::lines(2, &r.demo, &KOREAN, "");
        all.into_iter()
            .filter_map(|l| if let Line::Button(_, name, _) = l { Some(name) } else { None })
            .collect::<Vec<_>>()
    };
    assert_eq!(lines(&r).last(), Some(&"R 길게"));
    r.demo.status.new = true;
    assert_eq!(lines(&r).len(), BUTTONS);
    // the C-stick: one push is one time, until it has come back
    r.stick = (0.9, 0.1);
    r.wait(200);
    r.stick = (0.5, 0.0);
    r.wait(100);
    r.stick = (0.9, 0.0);
    r.wait(100);
    r.stick = (0.0, 0.0);
    r.wait(100);
    assert_eq!(r.wishes(), [Intent::SeekBy(5000)]);
    r.demo.duties[18] = Duty::Star as u8;
    r.stick = (0.0, 1.0);
    r.wait(100);
    r.stick = (0.0, 0.0);
    r.wait(100);
    assert!(matches!(r.wishes()[..], [Intent::Star(..)]));
}
#[test]
fn everything_off_and_back_again() {
    let mut r = rig();
    r.demo.duties = [Duty::Nothing as u8; BUTTONS];
    r.wait(100);
    for k in [Keys::A, Keys::X, Keys::Y, Keys::SELECT, Keys::LEFT, Keys::UP, Keys::L, Keys::R, Keys::ZL] {
        r.press(k);
        r.keep(k, 900);
        r.wait(50);
    }
    assert_eq!((r.wishes(), r.view.screens.page), (vec![], Page::Play));
    // B is never taken away, and in the settings the buttons are what they always are
    r.press(Keys::B);
    assert_eq!(r.view.screens.page, Page::Shelf);
    r.tap_on(at::TABS[4]);
    r.press(Keys::X);
    r.press(Keys::X);
    let first = r.view.screens.lines.iter().position(|l| matches!(l, Line::Button(0, ..))).unwrap();
    (0..first).for_each(|_| r.press(Keys::DOWN));
    r.press(Keys::A);
    r.press(Keys::X);
    assert_eq!(r.wishes(), [Intent::Duty(0, 0)]);
    assert_eq!(r.on("choice"), [name(&KOREAN, 0)]);
    // a number from a later version
    r.demo.duties = [200; BUTTONS];
    r.wait(100);
    assert_eq!(r.demo.duties()[0], 200);
    r.press(Keys::B);
    r.tap_on(at::TABS[0]);
    r.press(Keys::A);
    assert_eq!(r.wishes(), [Intent::Toggle]);
}

#[test]
fn resetting_a_duty_on_the_second_leaf_shows_the_default() {
    let mut r = rig();
    r.demo.duties[0] = Duty::Upper as u8;
    r.demo.duties[1] = Duty::Note as u8;
    r.tap_on(at::TABS[4]);
    r.tap_on(crate::screens::PARTS[2]);
    let first = r.view.screens.lines.iter().position(|l| matches!(l, Line::Button(..))).unwrap();
    r.view.screens.set.choose(first as u32, true);
    r.press(Keys::A);
    assert_eq!(r.on("choice"), [name(&KOREAN, Duty::Upper as u8)]);
    r.press(Keys::X);
    r.wait(500);
    assert_eq!(r.wishes(), [Intent::Duty(0, 0)]);
    assert_eq!(r.demo.duties[1], Duty::Note as u8);
    assert_eq!(r.view.screens.sheet.as_ref().unwrap().leaf.at, 0.0);
    assert_eq!(r.on("choice"), [name(&KOREAN, 0)]);
}
