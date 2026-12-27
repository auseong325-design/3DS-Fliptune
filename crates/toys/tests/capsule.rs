// SPDX-License-Identifier: MIT
//! The capsule machine under the hands of a child
use ft_toys::{capsule::*, *};
fn frames(s: &mut Capsule, n: usize) {
    for _ in 0..n {
        s.step(&Tune::default());
    }
}
fn press(s: &mut Capsule, key: u16) {
    s.keys(key);
    frames(s, 1);
    s.keys(0);
    frames(s, 1);
}
/// One frame after the other: how often each of these was heard, and what was asked for
fn heard(c: &mut Capsule, n: usize, what: &[Sound]) -> (Vec<usize>, usize) {
    let (mut heard, mut asked) = (vec![0; what.len()], 0);
    for _ in 0..n {
        frames(c, 1);
        for e in c.events() {
            asked += matches!(e.action, Action::Prize(_)) as usize;
            let at = what.iter().position(|w| *w == e.sound && e.action == Action::None);
            at.into_iter().for_each(|k| heard[k] += 1);
        }
    }
    (heard, asked)
}
fn capsule_at(stage: Stage) -> Capsule {
    let mut c = Capsule::new();
    if stage == Stage::Ready {
        return c;
    }
    c.keys(A);
    frames(&mut c, 120);
    c.keys(0);
    frames(&mut c, 1);
    for (is, wait) in [(Stage::Tray, 45), (Stage::Front, 40), (Stage::Hand, 0)] {
        assert_eq!(c.view().stage, is);
        if is == stage {
            return c;
        }
        press(&mut c, A);
        frames(&mut c, wait);
    }
    (0..3).for_each(|_| {
        frames(&mut c, 8);
        press(&mut c, A);
    });
    frames(&mut c, 80);
    assert_eq!(c.view().stage, Stage::Open);
    c
}
fn at_rest(c: &mut Capsule) {
    frames(c, 900);
    assert!(c.rest());
}
#[test]
fn the_prize_slides_and_the_standing_slip_flexes_without_playing_a_song() {
    let mut c = capsule_at(Stage::Open);
    c.shake(1.);
    frames(&mut c, 1);
    assert!(c.view().slide > 0.10);
    c.ground([-1., 0., 0.]);
    assert_eq!(heard(&mut c, 120, &[]).1, 0);
    assert_eq!(c.view().slide, -0.40);
    c.ground(UPRIGHT);
    press(&mut c, B);
    at_rest(&mut c);
    assert!(c.view().slip());
    c.shake(1.);
    frames(&mut c, 1);
    assert!(c.view().fold > 0.1);
    assert_eq!(heard(&mut c, 120, &[]).1, 0);
    assert_eq!(c.view().fold, 0.);
    at_rest(&mut c);
}
#[test]
fn capsule_reaches_all_stages_and_refills() {
    let mut c = capsule_at(Stage::Open);
    press(&mut c, A);
    frames(&mut c, 80);
    assert_eq!(c.view().stage, Stage::Ready);
    assert!(c.view().taken.is_none());
}
#[test]
fn hasty_presses_do_not_shut_the_capsule_before_it_was_seen() {
    let mut c = capsule_at(Stage::Front);
    // ten presses in a second, from the mat until it is open, and two more
    let mut open = 0;
    for _ in 0..40 {
        press(&mut c, A);
        frames(&mut c, 4);
        open += (c.view().stage == Stage::Open) as usize;
        assert!(open == 0 || c.view().stage == Stage::Open);
        if open == 3 {
            break;
        }
    }
    assert_eq!(open, 3);
    // B is never in doubt
    press(&mut c, B);
    assert_eq!(c.view().stage, Stage::Back);
}
#[test]
fn four_taps_twist_a_capsule_open_and_each_is_felt() {
    let mut c = capsule_at(Stage::Hand);
    for n in 0..4 {
        assert_eq!(c.view().stage, Stage::Hand);
        let was = c.view().twist;
        c.touch(Touch::Down(1., -1.));
        frames(&mut c, 3);
        c.touch(Touch::Up);
        let (heard, _) = heard(&mut c, 12, &[Sound::Wind]);
        assert!(c.view().twist > was + 0.25 && heard[0] > 0 || c.view().stage == Stage::Open, "tap {n}");
    }
    assert_eq!(c.view().stage, Stage::Open);
}
#[test]
fn the_last_prize_comes_back_in_its_own_capsule_with_its_own_trinket() {
    let mut c = capsule_at(Stage::Open);
    for round in 0..12 {
        let was = (c.view().taken, c.view().last, c.view().thing);
        press(&mut c, B);
        frames(&mut c, 120);
        // somebody hits the machine, or it lies in the drawer for a while
        if round % 3 == 1 {
            (0..5).for_each(|_| press(&mut c, X));
        }
        if round % 3 == 2 {
            let b = c.save();
            c = Capsule::new();
            assert!(c.load(&b));
        }
        at_rest(&mut c);
        let v = c.view();
        assert!(v.caps.p[was.0.unwrap()][1] > 2458 * 2, "round {round}: it lies on the others");
        press(&mut c, Y);
        frames(&mut c, 90);
        assert_eq!((c.view().taken, c.view().last, c.view().thing), was, "round {round}");
        assert_eq!(c.view().stage, Stage::Hand);
        c.keys(A);
        frames(&mut c, 20);
        c.keys(0);
        frames(&mut c, 60);
        assert_eq!(c.view().stage, Stage::Open);
    }
}
#[test]
fn neither_song_nor_trinket_comes_twice_in_a_row() {
    for prizes in [0, 1, 2, 5, 700] {
        let mut c = Capsule::new();
        let mut before = (None, 9);
        let mut things = [0; THINGS as usize];
        for _ in 0..60 {
            c.prizes(prizes);
            c.keys(A);
            frames(&mut c, 120);
            c.keys(0);
            frames(&mut c, 1);
            assert_eq!(c.view().stage, Stage::Tray);
            let v = (c.view().last, c.view().thing);
            assert!(prizes < 2 || v.0 != before.0, "{prizes} songs: {v:?}");
            assert!(if prizes == 0 { v.0 == Some(BLANK) } else { v.0.is_some_and(|k| k < prizes) });
            assert_ne!(v.1, before.1);
            things[v.1 as usize] += 1;
            before = v;
            (0..4).for_each(|_| {
                c.put_away();
                frames(&mut c, 1);
            });
            assert_eq!(c.view().stage, Stage::Ready);
        }
        assert!(things.iter().all(|&n| n > 5), "{things:?}");
    }
}
/// The library is read anew while the machine is out, and it is empty for a while.
#[test]
fn the_last_prize_outlives_a_library_that_is_being_read() {
    let mut c = Capsule::new();
    c.prizes(200);
    c.keys(A);
    frames(&mut c, 120);
    let last = c.view().last;
    c.prizes(0);
    frames(&mut c, 3);
    c.prizes(200);
    assert!(last.is_some() && c.view().last == last);
}
#[test]
fn a_slip_that_is_tapped_ten_times_asks_as_often_as_it_nods() {
    let mut c = capsule_at(Stage::Open);
    let mut sum = (0, 0);
    for _ in 0..10 {
        c.touch(Touch::Down(CARD[0], CARD[1]));
        frames(&mut c, 2);
        c.touch(Touch::Up);
        let (h, asked) = heard(&mut c, 30, &[Sound::Paper]);
        sum = (sum.0 + h[0], sum.1 + asked);
    }
    assert_eq!(sum, (10, 10));
    // two at once are one
    c.touch(Touch::Down(CARD[0], CARD[1]));
    frames(&mut c, 2);
    c.touch(Touch::Up);
    c.keys(Y);
    assert_eq!(heard(&mut c, 30, &[Sound::Paper]), (vec![1], 1));
}
#[test]
fn without_a_coin_the_crank_gives_a_little_and_comes_back() {
    for stage in [Stage::Tray, Stage::Front] {
        let mut c = capsule_at(stage);
        let mut most = 0f32;
        for n in 0..60 {
            let a = -0.05 * n as f32;
            let at = (5.8 + 3. * a.cos(), -10.08 + 3. * a.sin());
            c.touch(if n == 0 { Touch::Down(at.0, at.1) } else { Touch::Move(at.0, at.1) });
            let (h, _) = heard(&mut c, 1, &[Sound::Stop, Sound::Tooth]);
            assert!(h[1] == 0 && c.view().crank == 0.);
            most = most.max(c.view().play.abs());
        }
        assert!((0.05..0.1).contains(&most), "{most}");
        c.touch(Touch::Up);
        at_rest(&mut c);
        assert_eq!((c.view().play, c.view().stage), (0., stage));
    }
}
#[test]
fn a_capsule_can_be_pulled_out_as_well_as_tapped() {
    for (stage, at, then) in [(Stage::Tray, (-5.4, -14.), Stage::Roll), (Stage::Front, (-4.8, -16.8), Stage::Lift)] {
        let mut c = capsule_at(stage);
        c.touch(Touch::Down(at.0, at.1));
        frames(&mut c, 1);
        c.touch(Touch::Move(at.0, at.1 - 1.));
        frames(&mut c, 2);
        assert_eq!(c.view().stage, then);
    }
}
#[test]
fn the_flap_follows_a_finger_and_claps_shut() {
    let mut c = Capsule::new();
    at_rest(&mut c);
    c.touch(Touch::Down(-5.4, -15.));
    frames(&mut c, 1);
    for n in 0..30 {
        let was = c.view().flap;
        c.touch(Touch::Move(-5.4, -15. + 0.1 * n as f32));
        frames(&mut c, 1);
        assert!((c.view().flap - was).abs() < 0.12, "it does not jump");
    }
    assert!(c.view().flap > 0.7);
    c.touch(Touch::Up);
    let (h, _) = heard(&mut c, 60, &[Sound::Flap, Sound::Tap]);
    assert!((1..=2).contains(&h[0]) && h[1] == 0, "{h:?}");
    at_rest(&mut c);
    assert_eq!(c.view().flap, 0.);
}
#[test]
fn a_machine_that_is_put_away_in_the_middle_of_a_turn_is_whole_again() {
    for held in (0..110).step_by(5) {
        let mut c = Capsule::new();
        c.keys(A);
        frames(&mut c, held);
        c.keys(0);
        let mut n = 0;
        while c.view().taken.is_some() || c.view().crank != 0. || c.view().lid != 0. || n == 0 {
            c.put_away();
            frames(&mut c, 1);
            n += 1;
            assert!(n < 30, "after {held}: {:?}", c.view().stage);
        }
        assert_eq!(c.view().stage, Stage::Ready);
        at_rest(&mut c);
        assert!(c.view().caps.is.iter().all(|&k| k == 1), "after {held}");
    }
}
#[test]
fn a_knock_makes_them_jump_and_they_lie_still_again() {
    let mut c = Capsule::new();
    at_rest(&mut c);
    let high = |c: &Capsule| c.view().caps.p.iter().map(|p| p[1]).sum::<i32>() / 20;
    let was = high(&c);
    press(&mut c, X);
    let most = (0..10).map(|_| {
        frames(&mut c, 1);
        high(&c)
    });
    // units of 0.00033 cm: 0.2 cm at least, three points on the upper screen
    assert!(most.max().unwrap() > was + 600);
    // a child at it, and then it goes away
    (0..60).for_each(|_| press(&mut c, X));
    at_rest(&mut c);
}
#[test]
fn one_quick_circle_of_the_finger_is_one_turn() {
    // slowly, as a child does it, and beside the middle of the crank
    for (n, off) in [(180, 0.), (60, 0.), (40, 0.), (40, 0.8), (40, -0.8)] {
        let mut c = Capsule::new();
        let mut far = 0f32;
        for k in 0..=n {
            // not quite once around: a finger that sets out is late
            let a = -6.1 * k as f32 / n as f32;
            let at = (5.8 + off + 3.3 * a.cos(), -10.08 + off + 3.3 * a.sin());
            c.touch(if k == 0 { Touch::Down(at.0, at.1) } else { Touch::Move(at.0, at.1) });
            frames(&mut c, 1);
            if off == 0. && c.view().stage == Stage::Ready {
                far = far.max(-a - c.view().crank);
            }
        }
        c.touch(Touch::Up);
        frames(&mut c, 60);
        assert_eq!(c.view().stage, Stage::Tray, "{n} pictures, {off} beside it");
        assert!(far < 0.5, "it stays below the finger: {far}");
    }
}
#[test]
fn a_tap_on_a_capsule_that_still_moves_counts_as_well() {
    for (stage, tap, then) in
        [(Stage::Drop, 5, Stage::Roll), (Stage::Roll, 8, Stage::Lift), (Stage::Lift, 8, Stage::Hand)]
    {
        let mut c = capsule_at(match stage {
            Stage::Drop => Stage::Ready,
            Stage::Roll => Stage::Tray,
            _ => Stage::Front,
        });
        c.keys(A);
        while c.view().stage != stage {
            frames(&mut c, 1);
        }
        c.keys(0);
        frames(&mut c, tap);
        assert_eq!(c.view().stage, stage);
        c.touch(Touch::Down(-4.8, -14.));
        frames(&mut c, 2);
        c.touch(Touch::Up);
        let mut n = 0;
        while c.view().stage == stage {
            frames(&mut c, 1);
            n += 1;
            assert!(n < 60);
        }
        assert_eq!(c.view().stage, then);
        frames(&mut c, 20);
        assert_eq!(c.view().twist > 0.2, stage == Stage::Lift);
    }
}
#[test]
fn the_last_prize_in_the_middle_of_a_turn_leaves_the_crank_on_its_tooth() {
    let mut c = capsule_at(Stage::Open);
    press(&mut c, B);
    at_rest(&mut c);
    for held in [3, 14, 11] {
        c.keys(A);
        frames(&mut c, held);
        c.keys(0);
        let was = c.view().crank;
        press(&mut c, Y);
        frames(&mut c, 90);
        assert_eq!(c.view().stage, Stage::Hand);
        let teeth = c.view().crank / (std::f32::consts::TAU / 12.);
        assert!((teeth - teeth.round()).abs() < 1e-4 && c.view().crank <= was + 0.05, "{was} {teeth}");
        at_rest(&mut c);
        press(&mut c, B);
        frames(&mut c, 120);
        assert_eq!(c.view().stage, Stage::Ready);
    }
}
#[test]
fn a_coin_that_is_on_its_way_arrives_whatever_one_does() {
    for key in [Y, X, A] {
        let mut c = capsule_at(Stage::Open);
        press(&mut c, B);
        while c.view().slot == 0. {
            frames(&mut c, 1);
        }
        frames(&mut c, 3);
        press(&mut c, key);
        let (h, _) = heard(&mut c, 60, &[Sound::Coin]);
        assert_eq!((c.view().slot, h[0]), (0., 1), "{key}");
        at_rest(&mut c);
    }
}
#[test]
fn nothing_in_a_new_machine_stirs_before_it_is_touched() {
    let mut c = Capsule::new();
    let was = c.view().caps;
    assert!(was.asleep);
    frames(&mut c, 300);
    assert_eq!(c.view().caps, was);
    // and they lie as balls do: none in another one
    for (i, a) in was.p.iter().enumerate() {
        for b in &was.p[..i] {
            let far = (0..3).map(|k| (a[k] - b[k]) as f32 / 4916.).map(|v| v * v).sum::<f32>();
            assert!(far > 0.94, "{i}: {far}");
        }
    }
}
