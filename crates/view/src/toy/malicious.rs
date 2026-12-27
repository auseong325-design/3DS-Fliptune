// SPDX-License-Identifier: MIT
//! Reproducible strokes at a rim, across a landing, and back before the pen debounce expires.
use super::{stage::Stage, *};
use crate::{demo::Demo, model::Playing};
use ft_toys::{
    phys::spring::{spring_ground, spring_length},
    spring::Place,
};

fn quiet() -> Demo {
    let mut d = Demo::new();
    d.state = Playing::Paused;
    d
}

fn frame(d: &Demo, toy: &mut impl Toy, keys: Keys, touch: Option<(f32, f32)>, index: u64) -> Vec<Intent> {
    let mut out = Vec::new();
    let m = Moment { model: d, dt: 1. / 60., time: 0., tilt: (0., 0.), depth: 1. };
    toy.step(&m, &Input { now: 1000 + index * 17, dt: 17, keys, touch, ..Input::default() }, &mut out);
    out
}

type Walker = Stage<spring::Look>;

fn switch(d: &Demo, s: &mut Walker, place: Place) {
    for _ in 0..3 {
        if s.rules().view().place == place {
            return;
        }
        frame(d, s, Keys(0), None, 0);
        frame(d, s, Keys::X, None, 1);
    }
    assert_eq!(s.rules().view().place, place);
}

fn check(s: &Walker) {
    let a = &s.rules().view().spring;
    let cm = |x: i32| x as f32 / 65536.;
    let mut energy = 0.;
    for (k, b) in a.b.iter().enumerate() {
        let ground = if a.palms { 0 } else { spring_ground(a, b.x) };
        assert!((-5.0..24.).contains(&cm(b.y - ground)), "height {b:?}");
        if k != 0 {
            let prev = a.b[k - 1];
            assert!(cm(prev.x - b.x).hypot(cm(prev.y - b.y)) < 3.6, "link {k}");
        }
        // Unit mass, unit moment of inertia. Also check after release, when the contact solver can inject energy.
        energy += cm(b.vx).powi(2) + cm(b.vy).powi(2) + cm(b.w).powi(2);
    }
    assert!(energy < 13. * (150f32.powi(2) + 200f32.powi(2) + 90f32.powi(2)), "kinetic {energy}");
    assert!(cm(spring_length(a)) < 27.);
}

#[test]
#[ignore = "run with --release --ignored"]
fn long_spring_strokes() {
    let d = quiet();
    for place in [Place::Stairs, Place::Desk, Place::Palms] {
        let mut s = Walker::new();
        let mut seed = 227u32;
        let mut rand = |n: u32| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) % n
        };
        for group in 0..200 {
            let mut i = 0;
            while i < 1000 {
                let from = [rand(320) as f32, rand(205) as f32];
                let to = [rand(320) as f32, rand(205) as f32];
                let n = rand(27) + 1;
                let gap = rand(10) + 1;
                let style = rand(6);
                let key = match rand(25) {
                    0 => Keys::UP,
                    1 => Keys::Y,
                    2 => Keys::A,
                    _ => Keys(0),
                };
                for j in 0..(n + gap).min(1000 - i) {
                    let t = match style {
                        0 => 0.,
                        1 => (j % 2) as f32,
                        2 => rand(8) as f32 / 256.,
                        _ => j as f32 / n as f32,
                    };
                    let at = [0, 1].map(|k| from[k] + (to[k] - from[k]) * t);
                    switch(&d, &mut s, place);
                    frame(&d, &mut s, if j < n { key } else { Keys(0) }, (j < n).then_some((at[0], at[1])), i as u64);
                    switch(&d, &mut s, place);
                    check(&s);
                    i += 1;
                }
            }
            let mut down = place == Place::Palms;
            for j in 0..1800 {
                frame(&d, &mut s, Keys(0), None, 1000 + j);
                check(&s);
                let v = s.rules().view();
                if j >= 3 {
                    assert!(v.free() && (v.spring.palms || !v.spring.hand[0].on));
                }
                down |= v.spring.palms || v.spring.down.contains(&true);
                if j == 119 {
                    assert!(down, "still aloft {place:?} {group}");
                }
                if s.rules().rest() {
                    break;
                }
            }
            assert!(down && s.rules().rest(), "{place:?} {group}");
        }
    }
}

#[test]
#[ignore = "run with --release --ignored"]
fn long_grid_on_each_part_of_a_step() {
    let d = quiet();
    for phase in [0, 14, 24, 25, 26, 31, 40] {
        for x in (40..282).step_by(5) {
            for y in (16..205).step_by(5) {
                let mut s = Walker::new();
                switch(&d, &mut s, Place::Stairs);
                for i in 0..55 + phase {
                    frame(&d, &mut s, if i == 55 { Keys::A } else { Keys(0) }, None, i);
                }
                for (i, dx) in [0, 0, 1, 0, -1, 0, 1].into_iter().enumerate() {
                    frame(&d, &mut s, Keys(0), Some(((x + dx) as f32, y as f32)), 100 + i as u64);
                    assert!(s.rules().view().free(), "caught at {phase} {x} {y} +{i}");
                }
                for (i, dx) in [4, 6, 10, 35, -35, 0].into_iter().enumerate() {
                    frame(&d, &mut s, Keys(0), Some(((x + dx) as f32, y as f32)), 110 + i as u64);
                    check(&s);
                }
                for i in 0..4 {
                    frame(&d, &mut s, Keys(0), None, 120 + i);
                }
                assert!(s.rules().view().free());
            }
        }
    }
}

// Cross the centre, reverse in one frame, pause near the rim, then touch again after a short gap.
#[test]
fn loose_parts_stay_in_their_cases() {
    use ft_toys::{
        kaleidoscope::{GLASS, PIECES},
        phys::capsule::{CAP_IN, CAP_R},
    };
    let d = quiet();
    let mut machine = Stage::<capsule::Scene>::new();
    let mut fan = Stage::<pinwheel::Paper>::new();
    let mut prism = Stage::<kaleido::Scene>::new();
    let mut dome = Stage::<globe::Scene>::new();
    let mut tank = Stage::<rings::Scene>::new();
    let mut turns = false;
    let mut snow = false;
    for i in 0..3000 {
        let j = i % 25;
        let a = (i / 25) as f32 * 0.21 + j.min(10) as f32 * 0.9;
        let r = match j {
            0 | 5 => 0.,
            1..=10 => 92.,
            11 => -91.,
            _ => 82.,
        };
        let touch = (i > 0 && j < 20 + i / 25 % 4).then_some((160. + r * a.cos(), 104. + r * a.sin()));
        let key = if i % 179 == 1 { Keys::A } else { Keys(0) };
        frame(&d, &mut machine, key, touch, i);
        let caps = &machine.rules().view().caps;
        for (k, &[x, y, z]) in caps.p.iter().enumerate() {
            if caps.is[k] == CAP_IN as u8 {
                assert!(
                    x.abs() <= caps.room[0] && (CAP_R..=caps.room[1]).contains(&y) && z.abs() <= caps.room[2],
                    "capsule {i} {k}"
                );
            }
        }
        frame(&d, &mut fan, key, touch, i);
        let w = fan.rules().view().wheel;
        turns |= w.caught;
        assert!(w.w.abs() <= 130. && (0.0..core::f32::consts::TAU).contains(&w.a));
        frame(&d, &mut prism, key, touch, i);
        let p = prism.rules().view();
        assert!(p.centre.iter().all(|v| (0.269..=0.731).contains(v)));
        for (piece, (radius, _)) in p.pieces.iter().zip(PIECES) {
            let [x, y] = piece.at;
            assert!(x.hypot(y) <= GLASS - radius * 0.85 + 0.001);
        }
        frame(&d, &mut dome, key, touch, i);
        let g = &dome.rules().view().snow;
        snow |= g.lying < 96;
        for flake in g.p {
            let radius2 = flake.map(|x| (x as f32 / 65536.).powi(2)).iter().sum::<f32>();
            assert!(radius2 * 1.09 * 1.09 <= 3.0 * 3.0, "snow {i} {radius2}");
        }
        assert!(g.bubble.iter().map(|x| x * x).sum::<f32>() <= 2.67 * 2.67);
        frame(&d, &mut tank, key, touch, i);
        for ring in tank.rules().view().tank.ring {
            let [x, y, z] = ring.p;
            assert!(x.abs() <= 196608 && (0..=393216).contains(&y) && z.abs() <= 47185, "water {i} {:?}", ring.p);
            assert!((-1..=2).contains(&ring.peg));
        }
    }
    for i in 3000..3010 {
        frame(&d, &mut fan, Keys(0), None, i);
    }
    assert!(turns && snow && !fan.rules().view().wheel.held);
}

#[test]
fn winding_across_the_hole_stays_on_the_tape() {
    let mut d = quiet();
    let mut t = cassette::Cassette::new();
    let mut seeks = 0;
    for i in 0..1800 {
        let j = i % 30;
        let x = if i / 30 % 2 == 0 { 98. } else { 222. };
        let r = if j == 0 || j == 9 { 0. } else { 23. };
        // Seven rounds a second. Twice as fast, two looks at the pen lie half a round apart, and nobody can tell which way it went.
        let a = j as f32 * if i / 60 % 2 == 0 { 0.75 } else { -0.75 };
        let p = (i > 60 && j < 23).then_some((x + r * a.cos(), 97. + r * a.sin()));
        for event in frame(&d, &mut t, Keys(0), p, i) {
            if let Intent::Seek(ms) = event {
                assert!(ms <= d.now().len_ms);
                assert!(j >= 23);
                d.ms = ms;
                seeks += 1;
            }
        }
    }
    assert!(seeks > 30, "{seeks} releases");
}

#[test]
fn a_cancelled_pin_and_a_flick_across_both_ends_of_the_strip() {
    use ft_toys::{musicbox::*, phys::musicbox::*, Touch, Tune};
    for len in [MB_LEAST, MB_STEPS] {
        let mut s = MusicBox::new();
        let mut t = MbTune::default();
        mb_clear(&mut t, len);
        s.put(t);
        s.unroll(true);
        let tick = |s: &mut MusicBox| {
            s.step(&Tune::default());
            let v = s.view();
            assert!((0.0..=(len as f32 - SHOWN as f32)).contains(&v.start));
            assert!(v.col < len as usize && v.row < 18 && v.tune.pin.iter().all(|v| *v < 1 << 18));
        };
        for _ in 0..60 {
            tick(&mut s);
        }
        assert!(s.view().board);
        for k in 0..60 {
            let x = BOARD.0 + STEP * (0.5 + (k % 16) as f32);
            s.touch(Touch::Down(x, 0.));
            tick(&mut s);
            s.touch(Touch::Move(x, 1.75));
            tick(&mut s);
            assert_ne!(s.view().tune.pin, t.pin);
            s.touch(Touch::Cancel);
            tick(&mut s);
            assert_eq!(s.view().tune.pin, t.pin);
            s.touch(Touch::Down(x, 0.));
            tick(&mut s);
            for _ in 0..10 {
                s.touch(Touch::Move(if k % 2 == 0 { -6. } else { 5. }, 0.));
                tick(&mut s);
            }
            s.touch(Touch::Up);
            for _ in 0..20 {
                tick(&mut s);
            }
        }
    }
}
