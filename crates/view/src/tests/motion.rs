// SPDX-License-Identifier: MIT
//! Movement off: no theme has to do anything for it.
use super::*;

/// A song with a title far too long plays in this theme. Pictures of both screens in five seconds
fn drawn(theme: i32, motion: i32, controls: bool) -> (u32, u32) {
    let mut demo = Demo::new();
    let long = demo.songs.iter().position(|s| s.name.chars().count() > 40).unwrap() as u32;
    demo.obey(&Intent::Play(Shelf::Songs, demo.find(Shelf::Songs, Kind::Song(long)).unwrap()));
    demo.settings[Setting::Theme as usize] = theme;
    demo.settings[Setting::Motion as usize] = motion;
    let mut r = Rig::new(demo);
    r.view = View::new(fonts()).unwrap();
    r.demo.state = Playing::Yes;
    r.wait(3_000);
    if controls && r.view.screens.play_wheel() {
        r.tap(160., 115.);
        r.wait(3000);
        assert!(r.view.screens.wheel.controls);
    }
    r.idle(5_000)
}
#[test]
fn every_theme_stands_still() {
    for (n, [name, _]) in skin::offers() {
        let (still, moves) = (drawn(n, 0, true), drawn(n, 1, true));
        // the clock of the song goes on, and what shows its place a point at a time
        assert!(still.0 <= 11 && moves.0 > 20 && still.1 <= 6 && moves.1 > 20, "{name}: {still:?} and {moves:?}");
    }
}
#[test]
fn a_long_title_runs_only_where_it_is_chosen() {
    let mut r = rig();
    r.demo.settings[Setting::Motion as usize] = 0;
    r.shelf(1);
    let long = |r: &Rig, i: u32| r.demo.row(Shelf::Songs, i).unwrap().name.chars().count() > 40;
    r.press(Keys::DOWN);
    assert!(!long(&r, r.view.screens.roll().chosen) && r.idle(3_000).1 <= 3);
    while !long(&r, r.view.screens.roll().chosen) {
        r.press(Keys::UP);
    }
    assert!(r.idle(3_000).1 > 20);
}
#[test]
fn sheets_and_pages_are_there_at_once() {
    let mut r = rig();
    r.demo.settings[Setting::Motion as usize] = 0;
    r.press(Keys::X);
    assert_eq!(r.view.screens.sheet.as_ref().unwrap().t, 1.0);
    r.tap_on(at::TABS[2]);
    r.tap_on(at::TABS[2]);
    assert!(r.view.glass.iter().all(|g| g.old.is_none()));
    // and with it a page lies over the old one for a moment
    r.demo.settings[Setting::Motion as usize] = 1;
    let (x, y) = at::TABS[4].middle();
    r.hold(x, y, 48);
    r.wait(32);
    assert!(r.view.glass[1].old.is_some());
}
/// The lists come up with letters that were made one row at a time while the song was looked at.
#[test]
fn the_lists_find_their_letters_ready() {
    for (n, [name, _]) in skin::offers() {
        let mut demo = Demo::new();
        demo.obey(&Intent::Play(Shelf::Songs, 20));
        demo.settings[Setting::Theme as usize] = n;
        let mut r = Rig::new(demo);
        r.view = View::new(fonts()).unwrap();
        r.demo.state = Playing::Yes;
        r.wait(3_000);
        r.view.letters.uploads();
        let (x, y) = at::TABS[1].middle();
        r.hold(x, y, 48);
        r.wait(32);
        if r.view.screens.page == Page::Wheel {
            // that one has no rows
            continue;
        }
        let new = r.view.letters.uploads().len();
        // it was more than seventy when they all came together
        assert!(new <= 36, "{name}: {new} letters at once");
    }
}

#[test]
fn the_dial_never_animates_an_invisible_lower_title() {
    for id in [3, 26] {
        let (still, moves) = (drawn(id, 0, false), drawn(id, 1, false));
        assert!(still.0 <= 11 && moves.0 > 20);
        assert!(still.1 <= 6 && moves.1 <= 6, "wheel {id}: {still:?} and {moves:?}");
    }
}
