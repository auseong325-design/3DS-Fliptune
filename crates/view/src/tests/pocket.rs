// SPDX-License-Identifier: MIT
//! Locked in a pocket
use super::*;

/// START is held for so long and let go.
fn start(r: &mut Rig, ms: u32) {
    r.keys = Keys::START;
    r.wait(ms);
    r.keys = Keys(0);
    r.wait(100);
}
#[test]
fn a_second_of_start_locks_and_unlocks() {
    let mut r = rig();
    // shorter it only turns the screens off, and it does so at once
    r.keys = Keys::START;
    r.wait(48);
    assert!(!r.view.lights());
    start(&mut r, 800);
    r.press(Keys::A);
    assert!(r.view.lights() && r.view.lower());
    r.demo.settings[Setting::Clicks as usize] = 2;
    r.wait(300);
    r.sounds = 0;
    start(&mut r, 1100);
    assert!(!r.view.lights());
    assert_eq!(r.sounds, 2, "the screens go off, and it clicks");
    assert_eq!(r.idle(5000), (0, 0));
    assert_eq!(r.view.rest(), u32::MAX);
    // whatever is touched does nothing but show the time
    let (page, wishes) = (r.view.screens.page, r.wishes().len());
    for k in [Keys::A, Keys::R, Keys::UP, Keys::START, Keys::SELECT] {
        r.press(k);
        assert!(r.view.lights() && !r.view.lower(), "{k:?}");
        r.wait(2200);
        assert!(!r.view.lights());
        assert_eq!(r.view.rest(), u32::MAX);
    }
    r.tap_on(at::TABS[3]);
    assert!(r.view.lights() && !r.view.lower());
    assert_eq!(r.idle(1000), (0, 0), "one picture is enough");
    r.wait(1500);
    assert!(!r.view.lights());
    assert_eq!((r.view.screens.page, r.wishes().len()), (page, wishes));
    // the lid is opened, the HOME menu is left
    r.view.again();
    r.due = 0;
    r.wait(100);
    assert!(r.view.lights() && !r.view.lower());
    r.wait(2200);
    start(&mut r, 1100);
    assert!(r.view.lights() && r.view.lower());
    assert_eq!(r.names("tab").len(), 5);
    r.tap_on(at::TABS[2]);
    assert_eq!(r.view.screens.page, Page::Queue);
}
/// What rings is said on the lit screens, and afterwards the player is still locked.
#[test]
fn a_bell_in_the_pocket() {
    let mut r = rig();
    start(&mut r, 1100);
    r.demo.ringing = Some(Clock::Timer);
    r.view.again();
    r.due = 0;
    r.wait(400);
    assert!(r.view.lights() && r.view.lower());
    assert_eq!(r.names("note").len(), 1);
    r.demo.ringing = None;
    r.due = 0;
    r.wait(100);
    assert!(!r.view.lower());
    r.wait(2200);
    assert!(!r.view.lights());
    r.press(Keys::A);
    assert!(!r.view.lower());
}
/// After a long rest the first step does not count as a second of holding.
#[test]
fn a_long_rest_is_no_hold() {
    let mut r = rig();
    r.press(Keys::START);
    r.view.frame(&r.demo, &Input { now: 60_000, dt: 60_000, keys: Keys::START, ..Input::default() }, &mut Vec::new());
    assert!(r.view.lights() && r.view.lower());
}

#[test]
fn the_waking_hand_does_not_reach_a_drawer_page() {
    for saver in [0, 1] {
        let mut r = desk();
        r.demo.settings[Setting::Dim as usize] = 30;
        r.demo.settings[Setting::Saver as usize] = saver;
        r.wait(40_000);
        assert!(!r.view.lower());
        r.wishes();
        r.press(Keys::A);
        assert!(r.view.lights() && r.view.lower());
        assert_eq!(r.wishes(), [], "saver {saver}");
        r.wait(40_000);
        r.tap(100.0, 50.0);
        assert_eq!(r.view.toy(), Some(100));
        assert!(r.view.lights() && r.view.lower());
    }
}

#[test]
fn an_interruption_cancels_the_old_press() {
    let mut r = rig();
    let (x, y, _) = at::BIG[1];
    r.hold(x, y, 100);
    r.view.hand_in(&mut r.out);
    r.view.again();
    r.due = 0;
    r.wait(200);
    assert_eq!(r.wishes(), []);
    r.tap(x, y);
    assert_eq!(r.wishes(), [Intent::Toggle]);
}

#[test]
fn only_one_uninterrupted_start_hold_can_unlock() {
    let mut r = rig();
    start(&mut r, 1100);
    r.keys = Keys::START;
    r.wait(700);
    r.view.hand_in(&mut r.out);
    r.view.again();
    start(&mut r, 800);
    assert!(!r.view.lower(), "two short presses either side of HOME must not unlock");
    start(&mut r, 1100);
    assert!(r.view.lower());
}

#[test]
fn time_away_is_not_idle_time_after_returning() {
    for locked in [false, true] {
        let mut r = rig();
        r.demo.settings[Setting::Dim as usize] = 30;
        if locked {
            start(&mut r, 1100);
        }
        r.view.hand_in(&mut r.out);
        r.view.again();
        r.now += 60_000;
        r.due = 0;
        let fresh = r.frame(None);
        assert!(r.view.lights() && fresh.top, "locked {locked}");
        assert_eq!(r.view.lower(), !locked);
        r.wait(2100);
        assert_eq!(r.view.lights(), !locked);
    }
}

#[test]
fn a_weight_on_a_button_does_not_keep_a_locked_screen_lit() {
    let mut r = rig();
    start(&mut r, 1100);
    r.keys = Keys::A;
    r.wait(100);
    assert!(r.view.lights() && !r.view.lower());
    r.wait(2_100);
    assert!(!r.view.lights());
    r.keys = Keys::A | Keys::B;
    r.wait(100);
    assert!(r.view.lights() && !r.view.lower());
    assert_eq!(r.wishes(), []);
}

#[test]
fn start_from_a_saver_goes_straight_to_dark() {
    let mut r = rig();
    r.demo.settings[Setting::Dim as usize] = 30;
    r.demo.settings[Setting::Saver as usize] = 1;
    r.wait(40_000);
    assert!(r.view.lights() && !r.view.lower());
    r.press(Keys::START);
    assert!(!r.view.lights());
    r.press(Keys::A);
    assert!(r.view.lower() && r.wishes().is_empty());
}
