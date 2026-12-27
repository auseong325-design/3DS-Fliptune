// SPDX-License-Identifier: MIT
//! The stereo viewer in the hands of a child: quick, trembling, two things at once, the same again and again.
use ft_toys::{viewer::*, *};

const KNOB: f32 = 7.4;

fn frames(v: &mut Viewer, n: usize) -> Vec<Event> {
    let mut heard = Vec::new();
    for _ in 0..n {
        v.step(&Tune::default());
        heard.extend_from_slice(v.events());
    }
    heard
}
fn count(heard: &[Event], s: Sound) -> usize {
    heard.iter().filter(|e| e.sound == s).count()
}
fn hold(v: &mut Viewer, keys: u16, n: usize) -> Vec<Event> {
    v.keys(keys);
    frames(v, n)
}
/// Where the disc lies, in pictures from the first one
fn place(v: &Viewer) -> f32 {
    v.view().frame as f32 + v.view().shift()
}
fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(FRAMES as f32);
    d.min(FRAMES as f32 - d)
}

#[test]
fn a_short_press_of_the_button_is_a_whole_one() {
    for (down, up) in [(1, 30), (2, 14), (4, 8), (3, 3), (1, 1)] {
        let mut v = Viewer::new();
        for _ in 0..11 {
            hold(&mut v, A, down);
            hold(&mut v, 0, up);
        }
        hold(&mut v, 0, 200);
        assert_eq!(v.view().frame, 11 % FRAMES, "eleven presses of {down} pictures, {up} between them");
        assert!(v.rest());
    }
}
#[test]
fn a_button_that_stays_down_is_one_press() {
    let mut v = Viewer::new();
    hold(&mut v, A, 600);
    assert!(v.view().frame == 1 && v.view().lever == 1.);
    hold(&mut v, 0, 60);
    assert!(v.view().frame == 1 && v.rest());
}
#[test]
fn a_pen_that_trembles_at_the_lower_end_is_one_press_and_one_sound() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(KNOB, 0.9));
    let mut heard = frames(&mut v, 1);
    for i in 0..12 {
        v.touch(Touch::Move(KNOB, 0.9 - i as f32 * 0.15));
        heard.extend(frames(&mut v, 1));
    }
    for i in 0..200 {
        v.touch(Touch::Move(KNOB, if i % 2 == 0 { -0.75 } else { -0.50 }));
        heard.extend(frames(&mut v, 1));
    }
    assert_eq!((v.view().frame, count(&heard, Sound::Lever)), (1, 1));
}
#[test]
fn a_pen_that_trembles_at_the_upper_end_is_not_heard() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(KNOB, 0.9));
    let mut heard = frames(&mut v, 1);
    for i in 0..120 {
        v.touch(Touch::Move(KNOB, if i % 2 == 0 { 0.90 } else { 0.72 }));
        heard.extend(frames(&mut v, 1));
    }
    let loud = heard.iter().filter(|e| matches!(e.sound, Sound::Release | Sound::Tooth)).count();
    assert!(loud <= 1, "{loud} sounds");
    v.touch(Touch::Up);
    frames(&mut v, 60);
    assert!(v.view().frame == 0 && v.rest());
}
#[test]
fn the_lever_stays_under_the_pen_that_went_too_far() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(KNOB, 0.9));
    frames(&mut v, 1);
    v.touch(Touch::Move(KNOB, -0.85));
    frames(&mut v, 4);
    assert_eq!(v.view().lever, 1.);
    // it is still beyond the end
    v.touch(Touch::Move(KNOB, -0.70));
    frames(&mut v, 4);
    assert_eq!(v.view().lever, 1.);
}
#[test]
fn the_pen_pumps_without_being_lifted() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(KNOB, 0.9));
    frames(&mut v, 1);
    for n in 1..=60 {
        for y in [-0.2, -0.8, -0.3, 0.6] {
            v.touch(Touch::Move(KNOB, y));
            frames(&mut v, 4);
        }
        assert_eq!(v.view().frame, n % FRAMES);
    }
}
#[test]
fn a_tap_on_the_knob_and_on_the_rim_is_answered_and_turns_nothing() {
    for at in [(KNOB, 0.9), (1.5, 3.5)] {
        let mut v = Viewer::new();
        v.touch(Touch::Down(at.0, at.1));
        let mut heard = frames(&mut v, 4);
        v.touch(Touch::Up);
        let mut moved = 0f32;
        for _ in 0..60 {
            heard.extend(frames(&mut v, 1));
            moved = moved.max(v.view().lever).max(v.view().shift().abs());
        }
        assert!(!heard.is_empty() && moved > 0.02, "{at:?}: {moved}");
        assert!(v.view().frame == 0 && v.view().shift() == 0. && v.view().lever == 0. && v.rest());
    }
}
#[test]
fn the_disc_never_jumps_whatever_is_done_to_it_at_once() {
    // all pairs of buttons, the second one some pictures after the first
    let keys = [A, LEFT, RIGHT, UP, DOWN];
    for a in keys {
        for b in keys {
            for later in 1..14 {
                let mut v = Viewer::new();
                v.show(3);
                let (mut was, mut out) = (place(&v), 0.);
                for t in 0..200 {
                    let held = if t < 9 { a } else { 0 } | if (later..later + 6).contains(&t) { b } else { 0 };
                    hold(&mut v, held, 1);
                    let (now, o) = (place(&v), v.view().out);
                    // out of sight another disc is taken
                    if out < 1. && o < 1. {
                        assert!(apart(was, now) < 0.45, "{a} then {b} after {later}: {was} to {now} at {t}");
                    }
                    (was, out) = (now, o);
                }
                assert!(v.rest() && v.view().shift() == 0. && v.view().out == 0.);
            }
        }
    }
}
#[test]
fn the_claw_takes_no_disc_that_drops_in_while_the_lever_is_down() {
    let mut v = Viewer::new();
    v.show(3);
    hold(&mut v, DOWN, 2);
    hold(&mut v, 0, 24);
    // half down, and there it stays
    v.touch(Touch::Down(KNOB, 0.9));
    frames(&mut v, 1);
    v.touch(Touch::Move(KNOB, 0.1));
    for _ in 0..90 {
        frames(&mut v, 1);
        assert_eq!(v.view().shift(), 0.);
    }
    assert_eq!(v.view().out, 0.);
}
#[test]
fn buttons_that_come_while_the_disc_is_busy_are_done_afterwards() {
    let mut v = Viewer::new();
    v.show(9);
    for _ in 0..5 {
        hold(&mut v, RIGHT, 2);
        hold(&mut v, 0, 2);
    }
    hold(&mut v, 0, 90);
    assert_eq!(v.view().frame, 5);
    // with the lever half down
    hold(&mut v, A | LEFT, 2);
    hold(&mut v, 0, 90);
    assert_eq!(v.view().frame, 5, "one on, one back");
    // four discs further, however fast
    for _ in 0..4 {
        hold(&mut v, DOWN, 3);
        hold(&mut v, 0, 5);
    }
    hold(&mut v, 0, 240);
    assert!(v.view().disc == 4 || v.view().disc == 9 - 4, "{}", v.view().disc);
    assert!(v.rest() && v.view().out == 0.);
}
#[test]
fn a_disc_held_between_two_pictures_does_not_rattle() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(-1.8, 3.4));
    frames(&mut v, 1);
    let mid = -1.8 + 0.13 + 4.1 * PITCH * 0.5;
    let mut heard = Vec::new();
    for i in 0..120 {
        v.touch(Touch::Move(mid + if i % 2 == 0 { 0.1 } else { -0.1 }, 3.4));
        heard.extend(frames(&mut v, 1));
    }
    assert!(count(&heard, Sound::Step) <= 1, "{}", count(&heard, Sound::Step));
    v.touch(Touch::Up);
    frames(&mut v, 60);
    assert!(v.view().shift() == 0. && v.rest());
}
#[test]
fn a_trembling_tap_on_an_eyepiece_counts() {
    for d in [0., 0.1, 0.2, 0.28] {
        let mut v = Viewer::new();
        for n in 1..=11 {
            v.touch(Touch::Down(3., 0.3));
            frames(&mut v, 1);
            v.touch(Touch::Move(3. + d, 0.3));
            frames(&mut v, 1);
            v.touch(Touch::Move(3., 0.3 - d / 2.));
            frames(&mut v, 1);
            v.touch(Touch::Up);
            frames(&mut v, 4);
            assert_eq!(v.view().near, n % 2 == 1, "tap {n}, {d} cm aside");
        }
    }
    // a stroke over it is no tap
    let mut v = Viewer::new();
    v.touch(Touch::Down(3., 0.));
    frames(&mut v, 1);
    v.touch(Touch::Move(4., 0.));
    frames(&mut v, 1);
    v.touch(Touch::Move(3., 0.));
    frames(&mut v, 1);
    v.touch(Touch::Up);
    frames(&mut v, 4);
    assert!(!v.view().near);
}
#[test]
fn other_albums_do_not_turn_the_disc_back() {
    let mut v = Viewer::new();
    v.show(3);
    hold(&mut v, UP, 2);
    hold(&mut v, 0, 90);
    hold(&mut v, RIGHT, 2);
    hold(&mut v, 0, 60);
    let was = v.view().index();
    assert!(was > 0);
    v.show(5);
    assert_eq!(v.view().index(), was);
    v.show(1);
    assert!(v.view().index() < FRAMES);
}
#[test]
fn put_down_in_the_middle_of_anything_it_comes_to_rest() {
    for t in 0..40 {
        for key in [A, UP, X, LEFT] {
            let mut v = Viewer::new();
            v.show(3);
            for _ in 0..3 {
                hold(&mut v, key, 2);
                hold(&mut v, 0, 1);
            }
            frames(&mut v, t);
            v.touch(Touch::Cancel);
            v.keys(0);
            v.lower();
            frames(&mut v, 110);
            let r = v.view();
            assert!(v.rest() && !r.near && r.eye == 0. && r.out == 0. && r.shift() == 0., "{key} {t}");
        }
    }
}
/// The finger goes there within some pictures
fn stroke(v: &mut Viewer, from: (f32, f32), to: (f32, f32), n: usize) {
    for k in 1..=n {
        let t = k as f32 / n as f32;
        v.touch(Touch::Move(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        frames(v, 1);
    }
}
#[test]
fn the_disc_comes_out_wherever_the_rim_is_taken() {
    // the lower screen ends 4.8 cm above the middle
    for y in [2.6, 3.4, 4., 4.3] {
        let mut v = Viewer::new();
        v.show(3);
        v.touch(Touch::Down(0.2, y));
        frames(&mut v, 1);
        stroke(&mut v, (0.2, y), (0.3, 4.75), 6);
        v.touch(Touch::Up);
        frames(&mut v, 120);
        assert!(v.view().disc == 1 && v.view().out == 0. && v.rest(), "taken at {y}");
    }
}
#[test]
fn no_disc_hangs_in_the_air_under_a_finger_that_is_far_from_it() {
    // the finger lifts the disc a little and stays, and a button changes it; or it comes while a disc is on its way
    for later in 0..90 {
        for held in [false, true] {
            let mut v = Viewer::new();
            v.show(3);
            if held {
                v.touch(Touch::Down(0., 3.));
                frames(&mut v, 1);
                stroke(&mut v, (0., 3.), (0., 3.5), 4);
            }
            hold(&mut v, UP, 2);
            hold(&mut v, 0, later);
            if !held {
                v.touch(Touch::Down(0., 3.));
                frames(&mut v, 1);
            }
            stroke(&mut v, (0., 3.5), (0., 3.6), 4);
            frames(&mut v, 90);
            assert!(v.view().out * FREE < 0.75, "{} after {later}, {held}", v.view().out);
            v.touch(Touch::Up);
            frames(&mut v, 120);
            assert!(v.view().disc == 1 && v.view().out == 0. && v.rest(), "{later}, {held}");
        }
    }
}
#[test]
fn a_hasty_tap_that_slips_brings_the_viewer_to_the_eye() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(3., 0.));
    frames(&mut v, 1);
    stroke(&mut v, (3., 0.), (3.5, 0.4), 3);
    v.touch(Touch::Up);
    frames(&mut v, 40);
    assert!(v.view().near);
    // there the same stroke moves the head
    v.touch(Touch::Down(3., 0.));
    frames(&mut v, 1);
    stroke(&mut v, (3., 0.), (3.5, 0.4), 3);
    assert!(v.view().pan[0] > 0.1);
    v.touch(Touch::Up);
    frames(&mut v, 90);
    assert!(v.view().near && v.view().pan == [0.; 2] && v.rest());
}

#[test]
fn a_stroke_below_the_knob_does_not_advance_the_reel() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(KNOB, -1.3));
    frames(&mut v, 2);
    v.touch(Touch::Move(KNOB, -3.4));
    frames(&mut v, 6);
    v.touch(Touch::Up);
    frames(&mut v, 30);
    assert_eq!(v.view().frame, 0);
}

#[test]
fn the_bridge_is_not_a_lens_and_the_rim_is_round() {
    assert_eq!(Part::at(0., 0.), Part::Nothing);
    assert_eq!(Part::at(-3.15, 0.), Part::Eyepiece);
    assert_eq!(Part::at(3.15, 0.), Part::Eyepiece);
    assert_eq!(Part::at(3.8, 3.9), Part::Nothing);
    assert_eq!(Part::at(-1.8, 3.4), Part::Rim);
}

#[test]
fn a_disc_held_by_the_claw_cannot_be_spun_by_the_rim() {
    let mut v = Viewer::new();
    v.touch(Touch::Down(-1.8, 3.4));
    frames(&mut v, 1);
    hold(&mut v, A, 4);
    v.touch(Touch::Move(1.8, 3.4));
    hold(&mut v, A, 1);
    assert_eq!(v.view().frame, 0);
    assert!(v.view().shift() < 1.);
}
