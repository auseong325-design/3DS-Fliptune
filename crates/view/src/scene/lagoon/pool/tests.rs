// SPDX-License-Identifier: MIT
use super::*;
use crate::{demo::Demo, model::Model, scene::lagoon::tests::*};

const FRAME: f32 = 1.0 / 60.0;

#[test]
fn the_disc_rests_upright_within_seconds() {
    for from in 0..40 {
        for fast in 0..=20 {
            let mut p = Pool { angle: from as f32 / 40.0, speed: SPEED * fast as f32 / 20.0, ..Pool::default() };
            let (first, mut before, mut time) = (p.speed, (p.angle, p.speed), 0.0);
            while p.spin(false, FRAME) {
                time += FRAME;
                assert!(time < 2.0, "from {first} at {from}");
                // never faster than it ran, never with a jerk
                assert!(p.speed.abs() <= SPEED * 1.01, "{first} at {from}: {}", p.speed);
                assert!((p.speed - before.1).abs() < 0.08, "{first} at {from}: {} to {}", before.1, p.speed);
                let way = p.angle - before.0;
                assert!((way - libm::roundf(way)).abs() <= SPEED * FRAME * 1.1);
                before = (p.angle, p.speed);
            }
            assert_eq!((p.angle, p.speed), (0.0, 0.0));
            assert!(!p.spin(false, FRAME));
        }
    }
}

#[test]
fn a_disc_that_stops_can_start_again() {
    let mut p = Pool::default();
    for i in 0..600 {
        let before = p.speed;
        // the button is pressed over and over
        p.spin(i / 7 % 2 == 0, FRAME);
        assert!((p.speed - before).abs() < 0.08 && (-0.01..=1.01).contains(&p.angle.rem_euclid(1.0)));
    }
}

#[test]
fn a_disc_leaves_with_its_own_cover() {
    let mut d = Demo::new();
    d.cover = true;
    let mut p = Pool::default();
    let show = |p: &mut Pool, d: &Demo| {
        let mut l = List::default();
        p.step(&moment(d, FRAME));
        p.disc(&mut l);
        (quads(&l, Tex::COVER).count() > 0, quads(&l, Tex::COVER_OLD).count() > 0)
    };
    for _ in 0..60 {
        assert!(!show(&mut p, &d).1);
    }
    // the next song is on another album, and its cover is there at once
    let home = d.now().album;
    for i in 0..d.songs.len() {
        d.queue[d.at].song = i as u32;
        if d.now().cover && d.now().album != home {
            break;
        }
    }
    let mut left = 0;
    for _ in 0..60 {
        match show(&mut p, &d) {
            (false, true) => left += 1,
            // out of sight, or the new one: never the new picture on the old disc
            (new, _) => assert!(!new || p.album == Some(d.now().album)),
        }
    }
    assert!((15..25).contains(&left), "{left}");
    assert_eq!(show(&mut p, &d), (true, false));
}

#[test]
fn the_floor_has_no_holes_and_no_strange_shade() {
    let count = |lift| {
        let mut l = List::default();
        Pool { lift, ..Pool::default() }.floor(&mut l);
        (l.verts.len(), l.verts.iter().map(|v| v.rgba[2]).min().unwrap())
    };
    // words of a song lay over it before
    assert_eq!(count(1.0), count(0.0));
    // nothing floats over it, so nothing keeps the light from it
    assert!(count(0.0).1 >= ink::DEEP.0[2]);
}
/// Paused, or nothing to play: after a while nothing moves any more.
#[test]
fn everything_comes_to_rest() {
    for state in [Playing::Nothing, Playing::Paused] {
        let mut d = Demo::new();
        let (mut p, mut l, mut t) = (Pool::default(), List::default(), letters());
        d.cover = true;
        let mut frame = |d: &Demo| {
            let moves = p.step(&moment(d, FRAME));
            p.draw(&moment(d, 0.0), &mut l, &mut t);
            (moves, l.verts.clone())
        };
        (0..300).for_each(|_| _ = frame(&d));
        if state == Playing::Nothing {
            d.queue.clear();
        }
        d.state = state;
        let mut time = 0.0;
        while frame(&d).0 {
            time += FRAME;
            assert!(time < 2.0, "{state:?}");
        }
        // and stays there to the last point
        let frozen = frame(&d).1;
        for _ in 0..180 {
            let (changed, picture) = frame(&d);
            assert!(!changed && picture == frozen);
        }
    }
}

#[test]
fn bubbles_pick_up_where_the_water_stopped() {
    let (mut p, mut d) = (Pool::default(), Demo::new());
    for _ in 0..300 {
        p.step(&moment(&d, FRAME));
    }
    d.state = Playing::Paused;
    for _ in 0..120 {
        p.step(&moment(&d, FRAME));
    }
    let y = |p: &Pool| p.bubbles.iter().flatten().next().unwrap().y;
    let frozen = (y(&p), p.wait, p.time);
    for _ in 0..600 {
        assert!(!p.step(&moment(&d, FRAME)));
    }
    assert_eq!(frozen, (y(&p), p.wait, p.time));
    d.state = Playing::Yes;
    p.step(&moment(&d, FRAME));
    assert!((frozen.0 - y(&p)).abs() < 0.01);
    for _ in 0..60 {
        p.step(&moment(&d, FRAME));
    }
    assert!(y(&p) < frozen.0 - 1.0);
}

#[test]
fn the_format_stands_clear_of_both_times() {
    let (d, mut t) = (Demo::new(), letters());
    // from, to of the letters of a colour below the bar
    let mut seen = |ms: u32, len_ms: u32, format: &str| {
        let mut l = List::default();
        t.begin();
        Pool::default().card(&Now { ms, len_ms, format, ..d.now() }, &mut l, &mut t);
        let of = |c: Rgba| {
            let all = (0..8).flat_map(|i| quads(&l, Tex::letters(i))).filter(|q| q[0].rgba == c.0);
            all.filter(|q| q[0].y as f32 / 16.0 > CARD.y + 90.0)
                .flatten()
                .map(|v| v.x as f32 / 16.0)
                .collect::<Vec<_>>()
        };
        let middle = CARD.x + CARD.w / 2.0;
        let (at, len): (Vec<_>, Vec<_>) = of(ink::INK).into_iter().partition(|x| *x < middle);
        let end = |v: &[f32]| v.iter().copied().fold(f32::MIN, f32::max);
        let start = |v: &[f32]| v.iter().copied().fold(f32::MAX, f32::min);
        let format = of(ink::FAINT);
        [end(&at), start(&format), end(&format), start(&len)]
    };
    for f in ["FLAC 24/96", "OPUS 24/48", "MP3 320k"] {
        for (ms, len) in [(72_000, 200_000), (74_000, 7_004_000), (3_700_000, 7_004_000), (36_100_000, 40_000_000)] {
            let [a, b, c, d] = seen(ms, len, f);
            assert!(b < c && b - a >= 3.0 && d - c >= 3.0, "{f} {ms} {len}: {a} {b} {c} {d}");
        }
        // it does not move with the seconds
        assert_eq!(seen(71_000, 200_000, f)[1..3], seen(82_000, 200_000, f)[1..3]);
    }
}
