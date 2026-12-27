// SPDX-License-Identifier: MIT
//! What a console that is tipped and shaken does to the loose parts of the capsule machine and the music box
use ft_toys::{capsule::*, musicbox, musicbox::MusicBox, *};

/// Steps with the ground there; what is heard
fn tipped<R: Rules>(t: &mut Toy<R>, ground: [f32; 3], shake: f32, n: usize) -> Vec<Sound> {
    let mut heard = Vec::new();
    for _ in 0..n {
        t.ground(ground);
        t.shake(shake);
        t.step(&Tune::default());
        heard.extend(t.events().iter().map(|e| e.sound));
    }
    heard
}
fn before_the_machine() -> Capsule {
    let mut c = Capsule::new();
    c.keys(A);
    tipped(&mut c, UPRIGHT, 0., 120);
    c.keys(0);
    tipped(&mut c, UPRIGHT, 0., 50);
    c.keys(A);
    tipped(&mut c, UPRIGHT, 0., 1);
    c.keys(0);
    tipped(&mut c, UPRIGHT, 0., 60);
    assert_eq!(c.view().stage, Stage::Front);
    c
}
#[test]
fn a_capsule_on_the_mat_rolls_to_the_low_side_and_stays_there() {
    let mut c = before_the_machine();
    tipped(&mut c, direction([0.1, -1., 0.]), 0., 200);
    assert_eq!(c.view().aside, 0., "a hand that holds it does not roll it");
    let start = c.view().out().0[0];
    let mut last = 0.;
    for _ in 0..200 {
        tipped(&mut c, direction([0.7, -0.7, 0.]), 0., 1);
        let at = c.view().aside;
        assert!((at - last).abs() < 1.2, "no jump: {last} {at}");
        last = at;
    }
    let far = c.view().out().0[0];
    assert!(far > start + 8. && far <= 6.01, "{start} {far}");
    tipped(&mut c, UPRIGHT, 0., 120);
    assert!(c.rest() && c.view().out().0[0] == far, "it does not come back by itself");
    tipped(&mut c, direction([-0.7, -0.7, 0.]), 0., 200);
    assert!(c.view().out().0[0] < -9.);
    // taken up from there, and the next one lies where the first one lay
    for _ in 0..3 {
        c.keys(B);
        tipped(&mut c, UPRIGHT, 0., 1);
        c.keys(A);
        tipped(&mut c, UPRIGHT, 0., 1);
        c.keys(0);
        tipped(&mut c, UPRIGHT, 0., 200);
    }
    assert_eq!(before_the_machine().view().out().0[0], start);
}
#[test]
fn a_shake_throws_the_balls_up_and_keeps_them_in() {
    let mut c = Capsule::new();
    let mean = |c: &Capsule| c.view().caps.p.iter().map(|p| p[1]).sum::<i32>() / 20;
    let (low, mut high) = (mean(&c), 0);
    for _ in 0..120 {
        assert!(tipped(&mut c, UPRIGHT, 1., 1).len() < 3);
        high = high.max(mean(&c));
        for [x, y, z] in c.view().caps.p {
            let [a, b, d] = c.view().caps.room;
            assert!(x.abs() <= a && (0..=b).contains(&y) && z.abs() <= d, "{x} {y} {z}");
        }
    }
    assert!(high > low + 1200, "{low} {high}");
    tipped(&mut c, UPRIGHT, 0., 400);
    assert!(c.rest());
}
#[test]
fn the_lid_goes_where_its_weight_takes_it() {
    let mut b = MusicBox::new();
    let lid = |b: &MusicBox| b.view().lid;
    tipped(&mut b, direction([0.3, -0.9, 0.3]), 0., 120);
    assert_eq!(lid(&b), musicbox::OPEN, "a lean does not shut it");
    // the screen of the console looks to the ground: up of the box is away from it
    let heard = tipped(&mut b, direction([0., -0.3, 1.]), 0., 90);
    let front = lid(&b);
    tipped(&mut b, UPRIGHT, 0., 90);
    let over = {
        tipped(&mut b, direction([0., 0.3, -1.]), 0., 90);
        lid(&b)
    };
    assert_eq!((front, over), (0., musicbox::OPEN), "face down it falls shut, on its back it leans on: {heard:?}");
    // on its head it hangs open, also one that was shut
    let mut b = MusicBox::new();
    b.keys(Y);
    tipped(&mut b, UPRIGHT, 0., 2);
    b.keys(0);
    tipped(&mut b, UPRIGHT, 0., 60);
    assert_eq!(lid(&b), 0.);
    b.turned([0., 0., 1.], [0., 1., 0.]);
    let heard = tipped(&mut b, UPRIGHT, 0., 60);
    assert!((lid(&b) - 90.).abs() < 5. && b.rest(), "{}", lid(&b));
    assert!(heard.len() < 2);
    b.turned([0., 0., -1.], [0., 1., 0.]);
    tipped(&mut b, UPRIGHT, 0., 60);
    assert_eq!(lid(&b), 0., "the hand that puts it down shuts it again");
}
#[test]
fn a_shaken_box_rattles_and_not_like_a_machine_gun() {
    let mut b = MusicBox::new();
    let n = tipped(&mut b, UPRIGHT, 0.8, 60).len();
    assert!((3..9).contains(&n), "{n}");
    tipped(&mut b, UPRIGHT, 0., 60);
    assert!(b.rest() && b.view().lid == musicbox::OPEN);
}
#[test]
fn a_capsule_in_the_way_out_falls_back_up_and_comes_down_again() {
    let mut c = Capsule::new();
    c.keys(A);
    tipped(&mut c, UPRIGHT, 0., 120);
    c.keys(0);
    tipped(&mut c, UPRIGHT, 0., 60);
    assert_eq!(c.view().stage, Stage::Tray);
    let lies = c.view().out().0;
    tipped(&mut c, [0., 1., 0.], 0., 90);
    assert!(c.view().out().0[1] > lies[1] + 5.);
    tipped(&mut c, UPRIGHT, 0., 1);
    tipped(&mut c, UPRIGHT, 0., 400);
    assert!(c.view().out().0 == lies && c.rest() && c.view().stage == Stage::Tray);
}
#[test]
fn what_is_in_the_capsule_slides_and_knocks_and_lies_still() {
    let mut c = before_the_machine();
    c.keys(A);
    tipped(&mut c, UPRIGHT, 0., 1);
    c.keys(0);
    tipped(&mut c, UPRIGHT, 0., 200);
    assert_eq!((c.view().stage, c.view().inside), (Stage::Hand, [0.; 2]));
    let heard = tipped(&mut c, direction([0.8, -0.6, 0.]), 0., 200);
    assert!(c.view().inside[0] > 0.95 && heard.contains(&Sound::Knock) && c.rest(), "{:?}", c.view().inside);
    let heard = tipped(&mut c, UPRIGHT, 0.8, 120);
    let knocks = heard.iter().filter(|s| **s == Sound::Knock).count();
    assert!((4..30).contains(&knocks), "{knocks}");
    tipped(&mut c, UPRIGHT, 0., 300);
    assert!(c.rest());
}
/// How many of the flakes lie apart from each other, and the largest distance between two, in cm
fn heap(g: &globe::Globe) -> (usize, f32) {
    let p = g.view().snow.p.map(|p| p.map(|v| v as f32 / 65536.));
    let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt();
    let mut places: Vec<[f32; 3]> = Vec::new();
    let mut wide = 0f32;
    for a in p {
        wide = p.iter().fold(wide, |w, b| w.max(far(a, *b)));
        if places.iter().all(|b| far(a, *b) > 0.06) {
            places.push(a);
        }
    }
    (places.len(), wide)
}
#[test]
fn snow_lies_as_a_heap_on_whatever_side_the_console_stands() {
    for ground in
        [[0., 1., 0.], [1., 0., 0.], [-1., 0., 0.], [0., 0., 1.], [0., 0., -1.], [0.7, 0.7, 0.], [-0.5, 0.7, 0.5]]
    {
        let mut g = globe::Globe::new();
        tipped(&mut g, direction(ground), 0., 60 * 40);
        let (places, wide) = heap(&g);
        assert!(places > 55 && (1.2..3.2).contains(&wide) && g.rest(), "{ground:?}: {places} {wide}");
        // and it falls from there again
        tipped(&mut g, UPRIGHT, 0., 60 * 40);
        assert!(g.view().snow.lying > 90 && heap(&g).0 > 40, "{ground:?}: {:?}", heap(&g));
    }
}
#[test]
fn a_knock_at_the_glass_loosens_the_snow_on_it() {
    let mut g = globe::Globe::new();
    tipped(&mut g, direction([0., 0.3, 1.]), 0., 60 * 40);
    let was = g.view().snow.p;
    assert_eq!(g.view().snow.lying, 96);
    g.touch(Touch::Down(0., 0.9));
    tipped(&mut g, direction([0., 0.3, 1.]), 0., 2);
    g.touch(Touch::Up);
    tipped(&mut g, direction([0., 0.3, 1.]), 0., 12);
    let moved = g.view().snow.p.iter().zip(was).filter(|(a, b)| (0..3).any(|k| (a[k] - b[k]).abs() > 6000)).count();
    assert!(moved > 12, "{moved}");
}
#[test]
fn a_finger_pushes_what_was_in_the_capsule() {
    let mut c = before_the_machine();
    while c.view().stage != Stage::Open {
        c.keys(A);
        tipped(&mut c, UPRIGHT, 0., 1);
        c.keys(0);
        tipped(&mut c, UPRIGHT, 0., 80);
    }
    tipped(&mut c, UPRIGHT, 0., 200);
    assert_eq!(c.view().stage, Stage::Open);
    let drag = |c: &mut Capsule, from: [f32; 2], to: [f32; 2]| {
        for k in 0..=10 {
            let at = [0, 1].map(|n| from[n] + (to[n] - from[n]) * k as f32 / 10.);
            c.touch(if k == 0 { Touch::Down(at[0], at[1]) } else { Touch::Move(at[0], at[1]) });
            tipped(c, UPRIGHT, 0., 1);
        }
        c.touch(Touch::Up);
        tipped(c, UPRIGHT, 0., 5);
    };
    let [x, y, _] = TRINKET;
    drag(&mut c, [x, y], [x - 0.4, y + 0.5]);
    let [slip, toy] = c.view().pushed;
    assert!(slip == [0.; 2] && toy[0] < -0.2 && toy[1] > 0.3, "{slip:?} {toy:?}");
    drag(&mut c, [CARD[0], CARD[1]], [CARD[0] + 3., CARD[1]]);
    assert!(c.view().stage == Stage::Open && c.view().pushed[0][0] == 0.15 && c.rest());
    c.keys(B);
    tipped(&mut c, UPRIGHT, 0., 1);
    c.keys(0);
    tipped(&mut c, UPRIGHT, 0., 200);
    assert_eq!(c.view().pushed, [[0.; 2]; 2]);
}
