// SPDX-License-Identifier: MIT
//! What a hand does to the four switches
use ft_toys::{keys::*, *};

fn run(s: &mut Keys, n: usize, mut see: impl FnMut(&Event)) {
    for _ in 0..n {
        s.step(&Tune { playing: false, ..Tune::default() });
        s.events().iter().for_each(&mut see);
    }
}
fn count(s: &mut Keys, n: usize, what: Sound) -> usize {
    let mut c = 0;
    run(s, n, |e| c += (e.action == Action::None && e.sound == what) as usize);
    c
}
fn x(k: usize) -> f32 {
    (k as f32 - 1.5) * PITCH
}

#[test]
fn the_shortest_press_of_a_button_goes_down_once() {
    for (k, key) in [Y, X, B, A].into_iter().enumerate() {
        let mut s = Keys::new();
        let (mut snaps, mut ends) = (0, 0);
        for _ in 0..60 {
            s.keys(key);
            run(&mut s, 1, |e| snaps += (e.sound == Sound::Snap && e.action == Action::None) as usize);
            s.keys(0);
            run(&mut s, 11, |e| {
                snaps += (e.sound == Sound::Snap && e.part == k as u8) as usize;
                ends += (e.sound == Sound::Release) as usize;
            });
        }
        assert_eq!((snaps, ends), (60, 60), "key {k}");
        run(&mut s, 120, |_| {});
        assert!(s.rest());
    }
}
#[test]
fn a_finger_along_the_row_presses_all_four() {
    let mut s = Keys::new();
    s.touch(Touch::Down(x(0), 0.));
    let mut heard = [0; 4];
    for n in 0..60 {
        s.touch(Touch::Move(x(0) + 3. * PITCH * n as f32 / 59., 0.02 * (n % 2) as f32));
        run(&mut s, 1, |e| heard[e.part as usize & 3] += (e.sound == Sound::Snap && e.action == Action::None) as usize);
    }
    s.touch(Touch::Up);
    run(&mut s, 90, |_| {});
    assert_eq!(heard, [1; 4]);
    assert!(s.rest());
}
#[test]
fn as_keys_of_a_player_a_finger_stays_on_one() {
    let mut s = Keys::new();
    s.keys(RIGHT);
    run(&mut s, 5, |_| {});
    s.keys(0);
    assert!(s.view().player);
    s.touch(Touch::Down(x(0), 0.));
    let mut acts = 0;
    for n in 0..60 {
        s.touch(Touch::Move(x(0) + 3. * PITCH * n as f32 / 59., 0.));
        run(&mut s, 1, |e| acts += (e.action != Action::None) as usize);
    }
    assert_eq!(acts, 1);
}
#[test]
fn b_acts_when_it_is_let_go_and_not_when_the_toy_goes_back() {
    let mut s = Keys::new();
    s.keys(RIGHT);
    run(&mut s, 5, |_| {});
    let mut acts = 0;
    let mut go = |s: &mut Keys, n| run(s, n, |e| acts += (e.action == Action::Next) as usize);
    s.keys(B);
    go(&mut s, 12);
    s.keys(0);
    go(&mut s, 12);
    s.keys(B);
    go(&mut s, 30);
    s.keys(0);
    s.put_down();
    go(&mut s, 30);
    assert_eq!(acts, 1);
}
#[test]
fn the_slide_switch_knows_a_tap_and_a_push() {
    let mut s = Keys::new();
    let tap = |s: &mut Keys, at: f32| {
        s.touch(Touch::Down(SLIDE[0] + at * STEP, SLIDE[1]));
        run(s, 3, |_| {});
        s.touch(Touch::Up);
        let n = count(s, 20, Sound::Lever);
        (s.view().lamp, n)
    };
    assert_eq!(tap(&mut s, 0.), (1, 1));
    assert_eq!(tap(&mut s, 1.), (2, 1));
    assert_eq!(tap(&mut s, 1.), (0, 1));
    assert_eq!(tap(&mut s, 1.), (2, 1));
    // a pen that trembles on the border moves it once
    s.touch(Touch::Down(SLIDE[0] + STEP, SLIDE[1]));
    let mut n = 0;
    for k in 0..90 {
        s.touch(Touch::Move(SLIDE[0] + (0.5 + 0.06 * (k % 2) as f32 - 0.004 * k as f32) * STEP, SLIDE[1]));
        n += count(&mut s, 1, Sound::Lever);
    }
    s.touch(Touch::Up);
    assert_eq!((s.view().lamp, n), (1, 1));
    assert_eq!(tap(&mut s, -1.), (0, 1));
    run(&mut s, 200, |_| {});
    assert_eq!(s.view().glow, 0.);
}
#[test]
fn the_lamp_and_the_player_do_not_ask_each_other() {
    let mut s = Keys::new();
    s.keys(RIGHT);
    assert_eq!(count(&mut s, 20, Sound::Lever), 1);
    s.keys(0);
    for lamp in [0, 1, 2, 0u8] {
        s.touch(Touch::Down(SLIDE[0] + (lamp as f32 - 1.) * STEP, SLIDE[1]));
        run(&mut s, 3, |_| {});
        s.touch(Touch::Up);
        run(&mut s, 20, |_| {});
        assert!(s.view().player);
    }
    let mut again = Keys::new();
    again.load(&s.save());
    assert_eq!((again.view().lamp, again.view().knob), (0, 0.));
    assert!(again.view().player && again.view().other == 1.);
    // in the dark it plays
    s.keys(Y);
    assert_eq!(acts(&mut s, 20), 1);
    s.keys(0);
    for _ in 0..2 {
        s.touch(Touch::Down(PLAYER[0], PLAYER[1]));
        run(&mut s, 3, |_| {});
        s.touch(Touch::Up);
        run(&mut s, 20, |_| {});
    }
    assert!(s.view().player);
    s.keys(LEFT);
    run(&mut s, 200, |_| {});
    assert!(!s.view().player && s.view().glow == 0.);
}
/// What was written down when there was one slide switch for both, and no choice of switches
#[test]
fn an_old_one_comes_back_as_it_was() {
    for (mode, lamp, plays) in [(0, 0, false), (1, 2, false), (2, 2, true)] {
        let mut s = Keys::new();
        s.load(&[1, 1, mode, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!((s.view().lamp, s.view().player, s.view().kinds), (lamp, plays, [0, 1, 2, 3]));
    }
}
#[test]
fn a_switch_is_changed_for_another_kind() {
    let mut s = Keys::new();
    run(&mut s, 200, |_| {});
    let tap = |s: &mut Keys, k: usize| {
        s.touch(Touch::Down(x(k), -1.3));
        run(s, 2, |_| {});
        s.touch(Touch::Up);
        let mut n = [0; 2];
        run(s, 50, |e| {
            n[0] += (e.sound == Sound::Open) as usize;
            n[1] += (e.sound == Sound::Shut) as usize;
        });
        n
    };
    for want in [2, 3, 0, 1] {
        assert_eq!(tap(&mut s, 1), [1, 1]);
        assert_eq!(s.view().kinds, [0, want, 2, 3]);
        assert!(s.rest());
        let mut again = Keys::new();
        again.load(&s.save());
        assert_eq!(again.view().kinds, s.view().kinds);
    }
    // all of one kind, one after the other, and mixed again
    for want in [[0; 4], [1; 4], [2; 4], [3; 4], [0, 1, 2, 3]] {
        s.keys(DOWN);
        run(&mut s, 2, |_| {});
        s.keys(0);
        run(&mut s, 120, |_| {});
        assert_eq!(s.view().kinds, want);
    }
    s.keys(UP);
    run(&mut s, 120, |_| {});
    s.keys(0);
    assert_eq!(s.view().kinds, [3; 4]);
    // and then it feels and sounds like that one
    let mut part = 9;
    s.keys(Y);
    run(&mut s, 20, |e| part = if e.sound == Sound::Snap { e.part } else { part });
    assert_eq!(part, 3);
}
#[test]
fn a_slow_press_is_traced_there_and_back() {
    let mut s = Keys::new();
    s.keys(X);
    run(&mut s, 6, |_| {});
    s.keys(0);
    run(&mut s, 60, |_| {});
    assert!(!s.view().slow);
    s.pad(0., -0.4);
    run(&mut s, 60, |_| {});
    let [down, up] = s.view().traced[1];
    assert!(s.view().slow && down > 0.05 && down < 1. && up == down, "{down} {up}");
    s.pad(0., -1.);
    run(&mut s, 60, |_| {});
    assert_eq!(s.view().traced[1], [4.; 2]);
    s.pad(0., 0.);
    run(&mut s, 60, |_| {});
    assert_eq!(s.view().traced[1], [4., 0.]);
    // what a tactile one is: harder before the bump than behind it, and softer on its way back
    // the bump of the tactile one: up, and down again behind it. Coming back it pushes less than it was pushed.
    let down = force(1, true).map(|p| p[1]);
    assert!(down.windows(2).any(|w| w[0] > w[1] + 5.0));
    let at = |way: bool, x: f32| {
        let f = force(1, way);
        let w = f.windows(2).find(|w| x <= w[1][0]).unwrap();
        w[0][1] + (w[1][1] - w[0][1]) * (x - w[0][0]) / (w[1][0] - w[0][0])
    };
    assert!((0..40).all(|x| at(false, x as f32 * 0.1) <= at(true, x as f32 * 0.1) + 0.01));
}
#[test]
fn the_ring_stays_where_it_was_left_and_knocks_once() {
    let mut s = Keys::new();
    assert!(s.has(0., 3.) && !s.has(-3.5, 3.), "beside the key lies nothing");
    let at = on_ring;
    let (x, y) = at(60.);
    s.touch(Touch::Down(x, y));
    let mut n = 0;
    for k in 0..40 {
        let (x, y) = at(60. - k as f32 * 2.);
        s.touch(Touch::Move(x, y));
        n += count(&mut s, 1, Sound::Knock);
    }
    assert_eq!((s.view().tail, n), (SWING[0], 1));
    for k in 0..20 {
        let (x, y) = at(-18. + 4. * k as f32);
        s.touch(Touch::Move(x, y));
        run(&mut s, 1, |_| {});
    }
    // the pen rests before it is lifted: nothing is thrown
    for _ in 0..20 {
        let (x, y) = at(58.);
        s.touch(Touch::Move(x, y));
        run(&mut s, 1, |_| {});
    }
    s.touch(Touch::Up);
    run(&mut s, 240, |_| {});
    assert!(s.rest() && (-6.0..2.).contains(&s.view().tail), "{}", s.view().tail);
}
#[test]
fn the_pad_presses_as_hard_as_it_is_pushed() {
    let mut s = Keys::new();
    s.pad(0., -0.4);
    run(&mut s, 120, |_| {});
    assert!(s.view().switches[1].x < 1.);
    s.pad(0., -1.);
    run(&mut s, 60, |_| {});
    assert!(s.view().switches[1].x > 3.8);
    s.pad(0., 0.);
    run(&mut s, 200, |_| {});
    assert!(s.rest());
}
/// Every act of the player and every snap while `n` steps go by
fn acts(s: &mut Keys, n: usize) -> usize {
    let mut c = 0;
    run(s, n, |e| c += (e.action != Action::None) as usize);
    c
}
fn player() -> Keys {
    let mut s = Keys::new();
    s.load(&[1, 1, 2, 0, 0, 0, 0, 0, 0, 0]);
    s
}
#[test]
fn a_pen_that_trembles_on_the_edge_of_a_key_presses_it_once() {
    for edge in [1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, -1.0, -1.1, -1.2, -1.3, -1.4, -1.5, -1.6f32] {
        let mut s = player();
        s.touch(Touch::Down(x(0), 0.));
        let mut n = acts(&mut s, 5);
        for k in 0..240 {
            s.touch(Touch::Move(x(0), edge + [0.04, -0.04][k / 6 % 2]));
            n += acts(&mut s, 1);
        }
        s.touch(Touch::Up);
        n += acts(&mut s, 60);
        assert_eq!(n, 1, "at {edge}");
    }
}
#[test]
fn a_key_comes_up_when_the_finger_leaves_it() {
    for (k, to) in [(0, [x(0) - 1.7, 0.]), (3, [x(3) + 1.7, 0.]), (1, [x(1), 2.]), (2, [x(2), -2.])] {
        let mut s = player();
        s.touch(Touch::Down(x(k), 0.));
        run(&mut s, 12, |_| {});
        assert_eq!(s.view().switches[k].x, 4.);
        for n in 1..=10 {
            s.touch(Touch::Move(x(k) + (to[0] - x(k)) * n as f32 / 10., to[1] * n as f32 / 10.));
            run(&mut s, 1, |_| {});
        }
        run(&mut s, 60, |_| {});
        assert_eq!(s.view().switches[k].x, 0., "key {k}");
    }
}
#[test]
fn the_pad_keeps_the_key_it_has_taken() {
    let mut s = player();
    s.keys(X);
    run(&mut s, 3, |_| {});
    s.keys(0);
    run(&mut s, 30, |_| {});
    s.pad(0., 1.);
    let mut n = [acts(&mut s, 30), 0, 0];
    assert_eq!(s.view().switches[1].x, 4.);
    s.keys(Y);
    n[1] = acts(&mut s, 10);
    s.keys(0);
    n[2] = acts(&mut s, 60);
    assert_eq!(n, [1, 1, 0]);
    assert_eq!(
        [0, 1].map(|k| s.view().switches[k].x),
        [0., 4.],
        "the button is up again, and the pad holds what it held"
    );
}
#[test]
fn two_thumbs_one_after_the_other_press_two_keys() {
    let mut s = player();
    s.touch(Touch::Down(x(0), 0.));
    let mut n = acts(&mut s, 6);
    // the screen never says that nobody touches it
    s.touch(Touch::Move(x(2), 0.1));
    n += acts(&mut s, 6);
    s.touch(Touch::Up);
    n += acts(&mut s, 60);
    assert_eq!(n, 2);
}
/// A place on the ring when that lies at `a` - 60 degrees to the left: its far side, where the key is not
fn on_ring(a: f32) -> (f32, f32) {
    let (s, c) = (a - 60.).to_radians().sin_cos();
    (LUG[0] - 2. * s, LUG[1] + 2. * c)
}
#[test]
fn the_ring_stays_under_the_pen() {
    for fast in [0.5, 1.5, 3.0f32] {
        let mut s = Keys::new();
        let (x, y) = on_ring(60.);
        s.touch(Touch::Down(x, y));
        run(&mut s, 2, |_| {});
        let mut a = 60.0f32;
        // far beyond both stops and back again, with a rest at each end
        for (to, tail) in [(50., -10.), (30., -14.), (50., -10.), (80., SWING[1]), (62., 2.), (55., -5.)] {
            while a != to {
                a += (to - a).clamp(-fast, fast);
                let (x, y) = on_ring(a);
                s.touch(Touch::Move(x, y));
                run(&mut s, 1, |_| {});
            }
            for _ in 0..20 {
                let (x, y) = on_ring(a);
                s.touch(Touch::Move(x, y));
                run(&mut s, 1, |_| {});
            }
            // what a finger does not get: the way before a drag begins
            assert!((s.view().tail - tail).abs() < 5., "{fast}: at {a}: {} not {tail}", s.view().tail);
        }
    }
}
#[test]
fn a_pen_that_trembles_on_the_ring_is_not_heard() {
    let mut s = Keys::new();
    let (x, y) = on_ring(60.);
    s.touch(Touch::Down(x, y));
    for k in 0..12 {
        let (x, y) = on_ring(60. - k as f32 * 0.5);
        s.touch(Touch::Move(x, y));
        run(&mut s, 1, |_| {});
    }
    run(&mut s, 20, |_| {});
    let (x, y) = on_ring(54.);
    let (mut was, mut n) = (0., 0);
    for k in 0..300 {
        s.touch(Touch::Move(x + 0.03 * (k % 2) as f32, y + 0.03 * (k / 2 % 2) as f32));
        n += count(&mut s, 1, Sound::Ring);
        if k == 8 {
            (was, n) = (s.view().tail, 0);
        }
        assert!(k < 8 || s.view().tail == was, "{} {}", s.view().tail, was);
    }
    assert_eq!(n, 0);
}
#[test]
fn only_what_lies_there_can_be_gripped() {
    let s = Keys::new();
    for (x, y) in [(3.45, 3.2), (2.5, 3.2), (0., 3.2), (-1., 3.1), (3.45, 4.1), (3.45, 2.3)] {
        assert!(s.has(x, y), "{x} {y}");
    }
    // the upper edge of the case, the mat before and behind the key
    for (x, y) in [(0., 1.9), (-2., 1.95), (0., 4.3), (-2.3, 2.3), (0., 2.2), (-3.4, 3.2)] {
        assert!(!s.has(x, y), "{x} {y}");
    }
}
/// A child with a pen, both thumbs, the pad and a console that is shaken: whatever it does, all four come up again, the ring lies
/// between its stops, nothing is done to the music that no key was pressed for, and it falls asleep.
#[test]
fn whatever_a_child_does_it_lies_there_again() {
    let mut seed = 7u32;
    let mut roll = |n: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 12) % n
    };
    for _ in 0..200 {
        let mut s = Keys::new();
        let (mut acts, mut snaps, mut held, mut p) = (0, 0, false, (0., 0.));
        for _ in 0..600 {
            match roll(24) {
                0 | 1 if !held => {
                    p = (roll(900) as f32 / 100. - 4.5, roll(600) as f32 / 100. - 1.6);
                    s.touch(Touch::Down(p.0, p.1));
                    held = true;
                }
                0 | 1 => {
                    s.touch(Touch::Up);
                    held = false;
                }
                2 => s.keys(roll(256) as u16),
                3 => s.keys(0),
                4 => s.pad(roll(200) as f32 / 100. - 1., roll(200) as f32 / 100. - 1.),
                5 => s.tilt(roll(200) as f32 / 100. - 1., 0.),
                6 => s.shake(1.),
                _ if held => {
                    p = (p.0 + roll(80) as f32 / 100. - 0.4, p.1 + roll(40) as f32 / 100. - 0.2);
                    s.touch(Touch::Move(p.0, p.1));
                }
                _ => {}
            }
            run(&mut s, 1, |e| {
                acts += (e.action != Action::None) as usize;
                snaps += (e.sound == Sound::Snap && e.action == Action::None) as usize;
            });
            assert!((SWING[0]..=SWING[1]).contains(&s.view().tail));
        }
        assert!(acts <= snaps);
        s.touch(Touch::Up);
        s.keys(0);
        s.pad(0., 0.);
        s.tilt(0., 0.);
        run(&mut s, 300, |_| {});
        assert!(s.rest(), "it never sleeps");
        assert_eq!(s.view().switches.each_ref().map(|k| k.x), [0.; 4]);
    }
}
#[test]
fn sixty_taps_are_sixty_wherever_they_land_on_a_key() {
    for (k, off) in [(0, [-0.85, 0.8]), (1, [0.9, -0.9]), (2, [0., 0.]), (3, [0.85, 0.85])] {
        let mut s = player();
        let mut n = 0;
        for j in 0..60 {
            s.touch(Touch::Down(x(k) + off[0], off[1]));
            n += acts(&mut s, 3 + j % 5);
            s.touch(Touch::Up);
            n += acts(&mut s, 6);
        }
        assert_eq!(n, 60, "key {k}");
    }
}
