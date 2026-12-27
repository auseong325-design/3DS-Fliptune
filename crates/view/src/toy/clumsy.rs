// SPDX-License-Identifier: MIT
//! A child with a toy: pen, buttons and circle pad without any sense, in the middle of everything, and the console leant to all
//! sides and shaken. Whatever it does, a picture costs no more than it may, and the thing can be put back afterwards. Three children
//! for one minute each; `CLUMSY=10` in front of `cargo test` makes it ten.
use super::*;
use crate::{demo::Demo, Input};
use ft_draw::{Font, Group};
use ft_soft::Chip;

const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");

fn plays_with(number: u8) {
    std::thread::scope(|s| (0..3).for_each(|child| drop(s.spawn(move || plays(number, child)))));
}
/// `child`: how many numbers are thrown away before each deed, so that each of them does something else
fn plays(number: u8, child: u32) {
    let file = |name: &str| std::fs::read(std::format!("{ASSETS}/{name}")).unwrap();
    let mut chip = Chip::new();
    let (group, also) = groups(number).unwrap();
    for g in also.iter().chain([&group]) {
        let name = std::format!("{}.ftg", crate::art::GROUPS[*g as usize]);
        chip.load(*g, &Group::parse(file(&name)).unwrap());
    }
    let mut letters = Type::new();
    for (f, name) in [(Font::Pen, "pen"), (Font::Body, "body"), (Font::Small, "small")] {
        letters.add(f, file(&std::format!("fonts/{name}.ftf"))).unwrap();
    }
    let mut toy = toy(number).unwrap();
    let mut demo = Demo::new();
    // the hand with the pen, and the one that holds the console
    let (mut r, mut held) = (ft_base::Rng::new(77 + number as u32), ft_base::Rng::new(7 + number as u32));
    let (mut now, mut out) = (1000, Vec::new());
    let minutes = std::env::var("CLUMSY").ok().and_then(|v| v.parse().ok()).unwrap_or(1u64);
    let end = now + minutes * 60_000;
    let mut go = |toy: &mut Box<dyn Toy>, demo: &mut Demo, i: Input, out: &mut Vec<Intent>| {
        now += 17;
        demo.pass(17);
        toy.step(
            &Moment { model: demo, dt: 0.017, time: 0.0, tilt: i.tilt, depth: 1.0 },
            &Input { now, dt: 17, ..i },
            out,
        );
        out.clear();
        now
    };
    let spot = |r: &mut ft_base::Rng| (r.range(0.0, 320.0), r.range(0.0, 208.0));
    let (mut n, mut lean) = (0, Input::default());
    loop {
        // now and then the whole console is held another way, or shaken
        match held.below(9) {
            0 => lean = Input::default(),
            1 => {
                let ((s, c), (p, q)) = (held.range(-3.2, 3.2).sin_cos(), held.range(-1.5, 1.5).sin_cos());
                lean.ground = [s * q, -c * q, p];
                lean.tilt = ((s * 2.0).clamp(-1.0, 1.0), (p * 2.0).clamp(-1.0, 1.0));
            }
            _ => {}
        }
        let shake = if held.below(6) == 0 { held.range(0.0, 1.0) } else { 0.0 };
        for _ in 0..child {
            let _ = r.below(2);
        }
        let (a, b) = (spot(&mut r), spot(&mut r));
        let long = 1 + r.below(24);
        let keys = match r.below(3) {
            0 => Keys(0),
            _ => {
                [Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::B][r.below(8) as usize]
            }
        };
        let pad = if r.below(4) == 0 { (r.range(-1.0, 1.0), r.range(-1.0, 1.0)) } else { (0.0, 0.0) };
        let pen = r.below(4) > 0;
        let mut last = 0;
        for k in 0..long + 2 + r.below(30) {
            let t = (k as f32 / long as f32).min(1.0);
            let on = k < long;
            let touch = (on && pen).then_some((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            let i = Input {
                touch,
                keys: if on { keys } else { Keys(0) },
                pad: if on { pad } else { (0.0, 0.0) },
                shake: if on { shake } else { 0.0 },
                ..lean
            };
            last = go(&mut toy, &mut demo, i, &mut out);
            while toy.wants().is_some() {
                toy.given(Given::Nothing);
            }
            n += 1;
            if n % 41 == 0 {
                let m = Moment { model: &demo, dt: 0.017, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
                for lower in [false, true] {
                    let mut l = List::default();
                    if lower {
                        toy.bottom(&m, &mut l, &mut letters);
                    } else {
                        toy.top(&m, &mut l, &mut letters);
                    }
                    let load = chip.count_on(&l, if lower { 320 } else { 400 });
                    // three screens of points
                    let fits = load.triangles <= 3500 && load.orders <= 45 && load.points <= 288_000;
                    assert!(fits, "child {child} at {last}, lower {lower}: {load:?}");
                }
                letters.begin();
            }
        }
        if last >= end {
            break;
        }
    }
    // let go, it comes to rest, and B puts it back
    for _ in 0..240 {
        go(&mut toy, &mut demo, Input::default(), &mut out);
    }
    for _ in 0..60 {
        go(&mut toy, &mut demo, Input { keys: Keys::B, ..Input::default() }, &mut out);
    }
    for _ in 0..240 {
        go(&mut toy, &mut demo, Input::default(), &mut out);
    }
    assert!(toy.back(), "it does not go back");
    toy.leave(&mut out);
}
#[test]
fn the_cassette() {
    plays_with(CASSETTE);
}
#[test]
fn the_cd() {
    plays_with(CD);
}
#[test]
fn the_floppy() {
    plays_with(FLOPPY);
}
#[test]
fn the_keys() {
    plays_with(KEYS);
}
#[test]
fn the_music_box() {
    plays_with(MUSICBOX);
}
#[test]
fn the_spring() {
    plays_with(SPRING);
}
#[test]
fn the_capsules() {
    plays_with(CAPSULE);
}
#[test]
fn the_globe() {
    plays_with(GLOBE);
}
#[test]
fn the_pinwheel() {
    plays_with(PINWHEEL);
}
#[test]
fn the_rings() {
    plays_with(RINGS);
}
#[test]
fn the_camera() {
    plays_with(CAMERA);
}
#[test]
fn the_folding_telephone() {
    plays_with(PHONE);
}
#[test]
fn the_lying_telephone() {
    plays_with(LYING);
}
#[test]
fn the_viewer() {
    plays_with(VIEWER);
}
#[test]
fn the_kaleidoscope() {
    plays_with(KALEIDO);
}
#[test]
fn the_tilt_card() {
    plays_with(TILT);
}
