// SPDX-License-Identifier: MIT
//! Everything that can go wrong, one thing at a time, and the parts of the sound that numbers cannot check.
use super::*;
use ft_base::Rng;
use ft_dsp::{eq::BANDS, guise};
use std::sync::Arc;

fn tape(frames: u64) -> Tape {
    Tape { frames, ..Default::default() }
}
fn sine(frames: u64) -> Tape {
    Tape { frames, start: 0, wave: Wave::Sine { shift: 0 }, ..Default::default() }
}
/// The steepest step of the uncut sine, and a little more for a fade over 8 ms
const STEEP: i32 = 2150 + 43;
fn steepest(x: &[[i16; 2]]) -> i32 {
    x.windows(2).map(|w| (w[1][0] as i32 - w[0][0] as i32).abs()).max().unwrap_or(0)
}
fn peak(x: &[[i16; 2]]) -> i32 {
    x.iter().map(|f| (f[0] as i32).abs()).max().unwrap_or(0)
}
/// Reads little ahead
fn small() -> Config {
    Config { packed: 12_000, ready_ms: 1000, start_ms: 200, out: OUT }
}
fn events(d: &mut Desk) -> Vec<Event> {
    std::iter::from_fn(|| d.e.control.poll()).collect()
}
/// Runs until this is said, and returns everything that was said.
fn until(d: &mut Desk, last: &Event) -> Vec<Event> {
    let mut all = vec![];
    for _ in 0..20_000 {
        d.tick();
        all.extend(events(d));
        if all.contains(last) {
            return all;
        }
    }
    panic!("{last:?} never came: {all:?}");
}

#[test]
fn a_card_that_stands_still_is_not_heard() {
    let tapes = [(1, tape(900_000)), (2, tape(200_000))];
    let mut d = Desk::new(tapes.clone());
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    for _ in 0..3 {
        d.run(1500);
        assert!(d.e.control.now().safe_ms > 5000, "{:?}", d.e.control.now());
        d.stuck = true;
        d.run(5000);
        d.stuck = false;
    }
    until(&mut d, &Event::Finished { id: 2 });
    assert_eq!(all_of(&tapes, &d), []);
}
#[test]
fn a_card_that_stands_still_for_too_long() {
    let tapes = [(1, tape(400_000))];
    let mut d = Desk::with(small(), tapes.clone());
    d.e.control.play(track(1), 0, true);
    d.run(3000);
    assert_eq!(events(&mut d), [Event::Began { id: 1 }]);
    let safe = d.e.control.now().safe_ms;
    d.stuck = true;
    d.run(5000);
    let now = d.e.control.now();
    assert_eq!((now.state, now.safe_ms), (State::Loading, 0));
    d.stuck = false;
    let e = until(&mut d, &Event::Finished { id: 1 });
    let gaps = all_of(&tapes, &d);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    let ms = gaps[0] as u32 / 48;
    let Event::Dry { ms: told } = e[0] else { panic!("{e:?}") };
    assert!(told.abs_diff(ms) <= 1 && e.len() == 2, "{e:?} {ms}");
    // what it said before was honest: that much was still heard
    assert!((5000 - ms).abs_diff(safe) < 60, "{safe} {ms}");
    // and it began again as soon as 200 ms were there, which in made-up time is at once
    assert!(d.ms < 8000 + ms as u64 + 6000);
}
/// Heavier than the console can bear: a rest now and then, no stammer, and all of it is heard.
#[test]
fn a_song_that_is_decoded_too_slowly() {
    for (slow, frames) in [(75, 1_200_000), (40, 500_000), (90, 700_000), (75, 100_001)] {
        for follower in [false, true] {
            let tapes = [(1, tape(frames)), (2, tape(100_000))];
            let tapes = &tapes[..1 + follower as usize];
            let mut d = Desk::new(tapes.iter().cloned());
            d.slow = Some(slow);
            d.e.control.play(track(1), 0, true);
            if follower {
                d.e.control.follow(Some(track(2)));
            }
            until(&mut d, &Event::Finished { id: tapes.len() as u32 });
            let gaps = all_of(tapes, &d);
            let most = 4 + frames * (100 - slow) / slow / 48_000;
            assert!(gaps.len() as u64 <= most, "{slow} {frames} {follower}: {gaps:?}");
        }
    }
}
/// After a stammer more sound is waited for, but a last song that came late may be shorter than that.
#[test]
fn a_moment_of_music_behind_a_stammer() {
    let tapes = [(1, tape(300_000)), (2, tape(30_000))];
    let mut d = Desk::new(tapes.clone());
    d.slow = Some(40);
    d.e.control.play(track(1), 0, true);
    d.run(5_000);
    d.stuck = true; // all of the first is read, and the second cannot be opened before the first is over
    d.e.control.follow(Some(track(2)));
    d.run(15_000);
    assert_eq!(d.heard().len(), 300_000);
    (d.stuck, d.slow) = (false, None);
    until(&mut d, &Event::Finished { id: 2 });
    assert!(all_of(&tapes, &d).len() > 2);
}
#[test]
fn running_dry_sounds_soft() {
    let mut d = Desk::with(small(), [(1, sine(400_000))]);
    d.e.control.play(track(1), 0, true);
    d.run(2000);
    d.stuck = true;
    d.run(4000);
    assert_eq!(peak(&d.out[d.out.len() - 48_000 / 4..]), 0);
    d.stuck = false;
    d.run(2000);
    assert!(peak(&d.out[d.out.len() - 1000..]) > 16_000);
    assert!(steepest(&d.out) <= STEEP, "{}", steepest(&d.out));
}
#[test]
fn a_card_that_says_no_for_a_moment() {
    let tapes = [(1, tape(300_000)), (2, tape(100_000))];
    let mut d = Desk::with(small(), tapes.clone());
    d.card.away.store(5, Relaxed);
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    for _ in 0..12 {
        d.run(500);
        d.card.away.store(8, Relaxed);
    }
    until(&mut d, &Event::Finished { id: 2 });
    assert_eq!(all_of(&tapes, &d), []);
}
/// Going back to the beginning of a piece is reading as well.
#[test]
fn a_piece_on_a_card_that_says_no() {
    let mut d = Desk::with(small(), [(1, sine(300_000))]);
    d.e.control.play(track(1), 0, true);
    d.e.control.ab(Some((500, 1000)));
    for _ in 0..300 {
        d.run(37);
        d.card.away.store(2, Relaxed);
    }
    let e = events(&mut d);
    assert!(!e.iter().any(|e| matches!(e, Event::Failed { .. } | Event::Finished { .. })), "{e:?}");
    assert!(peak(&d.out[d.out.len() - 48_000..]) > 10_000);
}
/// It is there again before anybody could hear it, but the file that was open is lost.
#[test]
fn a_card_that_was_out_for_a_moment() {
    let tapes = [(1, tape(300_000)), (2, tape(100_000))];
    let mut d = Desk::with(small(), tapes.clone());
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    for _ in 0..5 {
        d.run(700);
        d.card.away.store(3, Relaxed);
        d.card.put_in.fetch_add(1, Relaxed);
    }
    let e = until(&mut d, &Event::Finished { id: 2 });
    assert!(!e.iter().any(|e| matches!(e, Event::Failed { .. } | Event::Dry { .. })), "{e:?}");
    assert_eq!(all_of(&tapes, &d), []);
}
/// As long as there is enough to hear, nobody has to know.
#[test]
fn a_card_that_is_out_for_seconds() {
    let away = |d: &mut Desk, ms| {
        d.card.out.store(true, Relaxed);
        d.card.put_in.fetch_add(1, Relaxed);
        d.run(ms);
        d.card.out.store(false, Relaxed);
    };
    let tapes = [(1, tape(600_000)), (2, tape(100_000))];
    let quiet = |e: &[Event]| !e.iter().any(|e| matches!(e, Event::Failed { .. } | Event::Dry { .. }));
    // in the middle of a song
    let mut d = Desk::with(Config { packed: 60_000, ..small() }, tapes.clone());
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    d.run(1000);
    away(&mut d, 3000);
    let e = until(&mut d, &Event::Finished { id: 2 });
    assert!(quiet(&e), "{e:?}");
    assert_eq!(all_of(&tapes, &d), []);
    // when the next one is to be opened
    let mut d = Desk::new(tapes.clone());
    d.e.control.play(track(1), 0, true);
    d.run(2000);
    d.card.out.store(true, Relaxed);
    d.e.control.follow(Some(track(2)));
    away(&mut d, 4000);
    let e = until(&mut d, &Event::Finished { id: 2 });
    assert!(quiet(&e), "{e:?}");
    assert_eq!(all_of(&tapes, &d), []);
    // whoever has something else in mind does not wait for the card
    let mut d = Desk::new(tapes);
    d.e.control.play(track(1), 0, true);
    d.run(2000);
    d.card.out.store(true, Relaxed);
    d.e.control.follow(Some(track(2)));
    d.run(2000);
    d.card.out.store(false, Relaxed);
    d.e.control.play(track(2), 0, true);
    d.run(100);
    assert_eq!(d.e.control.now().state, State::Playing);
}
#[test]
fn a_card_that_was_taken_out() {
    let mut d = Desk::with(small(), [(1, tape(300_000)), (2, tape(100_000))]);
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    d.run(1000);
    d.card.away.store(1000, Relaxed);
    let e = until(&mut d, &Event::Finished { id: 1 });
    let [Event::Began { id: 1 }, Event::Failed { id: 2, why: Error::Io(-1), at_ms: 0 }, Event::Failed { id: 1, why: Error::Io(-1), at_ms }, Event::Finished { id: 1 }] =
        e[..]
    else {
        panic!("{e:?}")
    };
    assert!(at_ms.abs_diff(d.heard().len() as u32 / 48) <= 1, "{at_ms} {}", d.heard().len() / 48);
    // it is back
    d.card.away.store(0, Relaxed);
    d.e.control.play(track(2), 0, true);
    let e = until(&mut d, &Event::Finished { id: 2 });
    assert_eq!(e, [Event::Began { id: 2 }, Event::Finished { id: 2 }]);
}
#[test]
fn a_file_that_breaks_off() {
    let bad = Error::Bad("made up");
    let torn = |n| Tape { tear: Some((n, bad)), ..tape(200_000) };
    let mut d = Desk::new([(1, torn(100)), (2, tape(60_000)), (3, torn(0)), (4, tape(30_000)), (5, torn(50))]);
    let e = d.play_all(&[track(1), track(2), track(3), track(4), track(5)]);
    let failed = |id, at_ms| Event::Failed { id, why: bad, at_ms };
    let at = |n: u32| (n * 1152 - 1105) / 48;
    let began = |id| Event::Began { id };
    assert_eq!(
        e,
        [
            began(1),
            failed(1, at(100)), // when the ear is there, not when the file is read
            began(2),
            began(3),
            failed(3, 0),
            began(4),
            began(5),
            failed(5, at(50)),
            Event::Finished { id: 5 }
        ]
    );
    let part = |n: u64| tape(n * 1152 - 1105);
    let gaps = all_of(&[(1, part(100)), (2, tape(60_000)), (4, tape(30_000)), (5, part(50))], &d);
    // What there is of it is joined like any other song. Only behind the third, which has no sound at all, it takes a moment.
    assert!(gaps.len() == 1 && gaps[0] < 1000, "{gaps:?}");
}
#[test]
fn a_file_that_cannot_be_opened() {
    let gone = Tape { no_open: Some(Error::Missing), ..tape(1000) };
    let odd = Tape { no_decoder: true, ..tape(1000) };
    for (bad, why) in [(gone, Error::Missing), (odd, Error::Unsupported("codec"))] {
        let failed = |id| Event::Failed { id, why, at_ms: 0 };
        let mut d = Desk::new([(1, bad.clone()), (2, bad), (3, tape(200_000)), (4, tape(50_000))]);
        // alone
        d.e.control.play(track(1), 0, true);
        let e = until(&mut d, &Event::Finished { id: 1 });
        assert_eq!(e, [failed(1), Event::Finished { id: 1 }]);
        assert_eq!(d.e.control.now().state, State::Empty);
        // the follower comes by itself
        d.e.control.play(track(1), 0, true);
        d.e.control.follow(Some(track(3)));
        let e = until(&mut d, &Event::Began { id: 3 });
        assert_eq!(e, [failed(1), Event::Began { id: 3 }]);
        // a follower that is no good is known early, so there is time for another one: at once if the file is bad, and as
        // soon as Cook comes to it if there is no decoder
        d.e.control.follow(Some(track(2)));
        d.run(if why == Error::Missing { 100 } else { 3500 });
        assert_eq!(events(&mut d), [failed(2)]);
        d.e.control.follow(Some(track(4)));
        until(&mut d, &Event::Finished { id: 4 });
        assert_eq!(all_of(&[(3, tape(200_000)), (4, tape(50_000))], &d), []);
    }
}
#[test]
fn packets_that_are_broken() {
    // the length of silence is that of what was lost
    let t = Tape { broken: 20..23, ..tape(300_000) };
    let mut d = Desk::new([(1, t)]);
    d.play_all(&[track(1)]);
    let want = whole(1, &tape(300_000)).filter(|f| !(20 * 1152..23 * 1152).contains(&f.1)).collect();
    assert_eq!(all_these(want, &d), [3 * 1152]);
    // In the middle 999 in a row are borne, and become no more than a second of silence. 1000 are not.
    let t = |broken| Tape { broken, ..tape(1_400_000) };
    let mut d = Desk::new([(1, t(100..1099))]);
    d.play_all(&[track(1)]);
    let want = whole(1, &tape(1_400_000)).filter(|f| !(100 * 1152..1099 * 1152).contains(&f.1)).collect();
    assert_eq!(all_these(want, &d), [48_000]);
    // At the beginning it is 49 and 50.
    let mut d = Desk::new([(1, t(100..1100)), (2, t(0..49)), (3, t(0..50)), (4, tape(50_000))]);
    let e = d.play_all(&[track(1), track(2), track(3), track(4)]);
    let why = Error::Bad("nothing but broken packets");
    let failed = |id, at_ms| Event::Failed { id, why, at_ms };
    let e: Vec<_> = e.into_iter().filter(|e| matches!(e, Event::Began { .. } | Event::Failed { .. })).collect();
    let began = |id| Event::Began { id };
    assert_eq!(e[..4], [began(1), failed(1, (1099 * 1152 - 1105) / 48), began(2), failed(3, 0)]);
}
/// Those of APE are decoded in pieces. A jump goes into the middle of one.
#[test]
fn very_long_packets() {
    let t = Tape { packet: 294_912 / 2, warm: 0, ..tape(700_000) };
    let mut d = Desk::new([(1, t.clone()), (2, tape(50_000))]);
    d.play_all(&[track(1), track(2)]);
    assert_eq!(all_of(&[(1, t.clone()), (2, tape(50_000))], &d), []);
    let mut d = Desk::new([(1, t)]);
    d.e.control.play(track(1), 5000, true);
    until(&mut d, &Event::Finished { id: 1 });
    let got: Vec<_> = d.heard().into_iter().map(code).collect();
    assert!((1105 + 240_000..1105 + 700_000).map(|p| (1, p)).eq(got));
}
/// Real decoders do that after garbage. A new one goes on, though not at once.
#[test]
fn a_decoder_that_is_lost_after_garbage() {
    let t = Tape { broken: 100..180, sticks: true, ..tape(400_000) };
    let mut d = Desk::new([(1, t)]);
    let e = d.play_all(&[track(1)]);
    assert!(!e.iter().any(|e| matches!(e, Event::Failed { .. })), "{e:?}");
    let want = whole(1, &tape(400_000)).filter(|f| !(100 * 1152..201 * 1152).contains(&f.1));
    // the first packet of a new one is noise in these tests
    assert!(want.eq(d.heard().into_iter().map(code).filter(|c| c.0 == 1)));
}
#[test]
fn what_is_torn_is_mended_softly() {
    // lost packets, and a repeated piece whose ends do not fit together
    let mut d = Desk::new([(1, Tape { broken: 50..51, ..sine(200_000) }), (2, sine(200_000))]);
    d.e.cook.healing = 128;
    d.play_all(&[track(1)]);
    let soft = STEEP + 2 * 16384 / 128;
    assert!(steepest(&d.out) <= soft, "{}", steepest(&d.out));
    d.out.clear();
    d.e.control.play(track(2), 0, true);
    d.e.control.ab(Some((500, 700))); // a whole number of waves
    d.run(3000);
    assert!(steepest(&d.out) <= STEEP, "{}", steepest(&d.out));
    d.e.control.ab(Some((500, 701)));
    d.run(3000);
    d.e.control.cut();
    d.tick();
    assert!(peak(&d.out[d.out.len() - 48_000..]) > 16_000);
    d.out.truncate(d.out.len() - 1000);
    assert!(steepest(&d.out) <= soft, "{}", steepest(&d.out));
}
#[test]
fn stopping_and_going_on() {
    let tapes = [(1, tape(500_000))];
    let mut d = Desk::new(tapes.clone());
    d.e.control.play(track(1), 0, true);
    for i in 0..5 {
        d.run(1000);
        d.e.control.pause();
        d.run(5 + i * 20);
        assert_eq!(d.e.control.now().state, State::Paused);
        d.e.control.resume();
    }
    until(&mut d, &Event::Finished { id: 1 });
    // The faded frames are heard, so nothing is missing and nothing comes twice.
    assert!(all_of(&tapes, &d).len() >= 4);

    let mut d = Desk::new([(1, sine(500_000)), (2, sine(500_000))]);
    d.e.control.play(track(1), 0, true);
    // the noise of the last step may stay a moment longer
    let quiet = |d: &Desk| d.out.iter().rev().take_while(|f| f[0].abs() <= 1).count();
    d.run(1000);
    d.e.control.pause();
    d.run(100);
    // the last value falls to zero a little later
    assert!((48 * 100 - FADE as usize - 128..48 * 100 - 500).contains(&quiet(&d)), "{}", quiet(&d));
    assert!(d.resting);
    d.e.control.resume();
    d.run(500);
    d.e.control.seek(3000);
    d.run(500);
    d.e.control.play(track(2), 1000, true);
    d.run(500);
    d.e.control.stop();
    d.run(500);
    assert!(d.resting && quiet(&d) > 48 * 450);
    assert!(steepest(&d.out) <= STEEP + FADE as i32, "{}", steepest(&d.out));
    d.e.control.play(track(2), 0, true);
    d.run(500);
    let n = d.out.len();
    d.e.control.cut();
    d.run(5);
    assert!(peak(&d.out[n..]) <= 1, "at once");
}
#[test]
fn loaded_but_not_running() {
    let mut d = Desk::new([(1, tape(500_000))]);
    d.e.control.play(track(1), 2000, false);
    assert_eq!(d.e.control.now(), Now { state: State::Paused, id: 1, ms: 2000, ..Now::default() });
    d.run(3000);
    assert!(d.raw.iter().all(|f| *f == [0.0; 2]) && events(&mut d).is_empty());
    let now = d.e.control.now();
    assert_eq!((now.state, now.ms, now.len_ms), (State::Paused, 2000, 500_000 / 48));
    d.raw.clear();
    d.e.control.resume();
    d.tick();
    assert_eq!(code(d.raw[0]), (1, 1105 + 96_000), "with the very next buffer");
}
#[test]
fn loaded_while_the_ring_is_full_of_others() {
    // The end of one song and the beginning of its follower are finished sound already, and then something else is wanted
    // for later. The output rests, but the new song has to get its place in the ring all the same.
    for pause in [false, true] {
        let mut d = Desk::new([(1, tape(135_000)), (2, tape(500_000)), (3, tape(500_000))]);
        d.e.control.play(track(1), 0, true);
        d.e.control.follow(Some(track(2)));
        d.run(2400);
        if pause {
            d.e.control.pause();
            d.run(1000);
        }
        d.e.control.play(track(3), 1000, false);
        // Voice comes first, as it does on the console
        d.bells.voice.store(false, Relaxed);
        while d.e.voice.fill(&mut [[0; 2]; 256]) {}
        d.resting = true;
        d.run(1000);
        assert!(d.resting);
        d.raw.clear();
        d.e.control.resume();
        d.tick();
        assert_eq!(code(d.raw[0]), (3, 1105 + 48_000));
    }
}
#[test]
fn another_song_after_the_last_one() {
    // The card is slow: the first packets are there, but not enough to begin with. The output has to go on waiting.
    let mut d = Desk::new([(1, tape(20_000)), (2, tape(200_000))]);
    d.e.control.play(track(1), 0, true);
    until(&mut d, &Event::Finished { id: 1 });
    d.run(100);
    assert!(d.resting);
    d.e.control.play(track(2), 0, true);
    (0..4).for_each(|_| _ = d.e.feeder.step());
    d.stuck = true;
    d.run(500);
    d.raw.clear();
    d.stuck = false;
    d.run(100);
    assert_eq!(d.heard().first().map(|f| code(*f)), Some((2, 1105)));
}
#[test]
fn what_follows_a_moment_of_music_is_named_late() {
    // The song is over in less time than the output waits for a follower, and only then somebody says what follows, still before
    // the news of the end were taken. The card is slow: a little sound is there, but not enough to begin with. The output has to
    // go on waiting, for nobody wakes it again.
    for frames in [1, 2_500, 9_000] {
        let mut d = Desk::new([(1, tape(frames)), (2, tape(200_000))]);
        d.e.control.play(track(1), 0, true);
        d.tick();
        assert!(!d.resting);
        let ms = d.ms;
        while !d.resting {
            d.tick();
        }
        assert!(d.ms - ms < 400, "{frames}: {} ms", d.ms - ms);
        d.e.control.follow(Some(track(2)));
        (0..4).for_each(|_| _ = d.e.feeder.step());
        d.stuck = true;
        d.run(50);
        d.raw.clear();
        d.stuck = false;
        d.run(1000);
        assert_eq!(d.heard().first().map(|f| code(*f)), Some((2, 1105)), "{frames}");
        assert_eq!(began(&events(&mut d)), [1, 2]);
    }
}
#[test]
fn a_piece_again_and_again() {
    let mut d = Desk::new([(1, tape(300_000)), (2, tape(50_000))]);
    d.e.control.play(track(1), 1000, true);
    d.e.control.follow(Some(track(2)));
    d.e.control.ab(Some((900, 1100)));
    d.run(3000);
    let frames = |a: u64, b: u64| (1105 + a * 48..1105 + b * 48).map(|p| (1, p));
    let mut want: Vec<_> = frames(1000, 1100).chain((0..20).flat_map(|_| frames(900, 1100))).collect();
    let got: Vec<_> = d.heard().into_iter().map(code).collect();
    assert!(got.len() > 48 * 2900);
    want.truncate(got.len());
    assert!(want == got);
    let last = got[got.len() - 1].1;
    assert!((d.e.control.now().ms as u64).abs_diff((last - 1105) / 48) <= 1);
    // on from there, without a pause for loading, and then to the follower
    d.raw.clear();
    d.e.control.ab(None);
    until(&mut d, &Event::Finished { id: 2 });
    let got: Vec<_> = d.heard().into_iter().map(code).collect();
    let fade = got[..FADE as usize].iter().zip(&want[want.len() - 1..]).count();
    assert_eq!(fade, 1);
    assert_eq!(got[got.len() - 50_000], (2, 1105));
    assert_eq!(got[got.len() - 50_001], (1, 1104 + 300_000));
}
/// B is often wanted at the very end of a song. The next one must not go round and round in that piece.
#[test]
fn a_piece_in_the_last_moment() {
    let mut late = 0;
    for ms in 0..80 {
        let mut d = Desk::new([(1, tape(24_000)), (2, tape(24_000))]);
        d.e.control.play(track(1), 0, true);
        d.e.control.follow(Some(track(2)));
        d.run(460 + ms);
        let told = began(&events(&mut d));
        d.e.control.ab(Some((300, 400)));
        if told == [1] && d.e.control.present() == Some(2) {
            late += 1;
            until(&mut d, &Event::Finished { id: 2 });
        }
    }
    assert!(late > 0);
}
/// The end of the song has left almost nothing of the piece. So many seams in a row are never enough sound to begin with, and it
/// would be silent for ever: the music goes on instead.
#[test]
fn a_piece_that_the_end_has_cut() {
    for left in [1, 5, 480, 2_399, 2_400, 4_800] {
        let mut d = Desk::new([(1, tape(24_000 + left)), (2, tape(24_000))]);
        d.e.control.play(track(1), 0, true);
        d.e.control.follow(Some(track(2)));
        d.e.control.ab(Some((500, 900)));
        if left < 2_400 {
            until(&mut d, &Event::Finished { id: 2 });
        } else {
            d.run(3000);
            let last = d.heard().last().map(|f| code(*f));
            assert!(last.is_some_and(|(id, p)| id == 1 && p >= 1105 + 24_000), "{left}: {last:?}");
        }
    }
}
#[test]
fn volume_and_equalizer() {
    let mut d = Desk::new([(1, sine(2_000_000))]);
    d.e.control.play(track(1), 0, true);
    let level = |d: &mut Desk| {
        d.run(1000);
        peak(&d.out[d.out.len() - 4800..])
    };
    assert!(level(&mut d).abs_diff(16384) <= 1);
    for (v, want) in [(0.5, 8192), (0.0, 0), (f32::NAN, 0), (-3.0, 0), (7.0, 16384), (f32::INFINITY, 16384)] {
        d.e.control.volume(v);
        assert!(level(&mut d).abs_diff(want) <= 1, "{v}");
    }
    // slowly
    d.e.control.fade(0.0, 4000);
    d.run(2000);
    let half = level(&mut d);
    assert!(half > 0 && half < 12_000);
    d.run(1000);
    assert_eq!(level(&mut d), 0);
    d.e.control.volume(1.0);
    d.run(1000);
    // the one before it may never have been heard of
    d.e.control.pause();
    d.run(100);
    let from = d.out.len();
    d.e.control.rise(4000);
    d.e.control.resume();
    d.run(200);
    assert!(peak(&d.out[from..]) < 4_000);
    d.run(5000);
    let mut db = [0.0; BANDS];
    db[5] = -12.0;
    d.e.control.eq(db);
    assert!(level(&mut d).abs_diff(4116) < 40);
    d.e.control.eq([0.0; BANDS]);
    assert!(level(&mut d).abs_diff(16384) <= 1);
    assert!(steepest(&d.out) <= STEEP, "{}", steepest(&d.out));
    // a radio has one speaker, and without it the song is again what it was
    d.e.control.guise(guise::Kind::Radio);
    d.run(200);
    d.out.clear();
    d.run(500);
    assert!(d.out.iter().all(|f| f[0].abs_diff(f[1]) <= 2) && level(&mut d) > 0);
    d.e.control.guise(guise::Kind::Off);
    d.run(200);
    assert!(level(&mut d).abs_diff(16384) <= 1);
}
#[test]
fn small_sounds() {
    let sound = |v: i16, n| Sound { rate: 48_000, data: vec![v; n] };
    let bank = |v: i16| Arc::new(Bank { sounds: vec![sound(v, 4800), sound(1, 0), sound(v, 9600)] });
    let cue = |sound| Cue { sound, gain: 1.0, pan: 0.0, speed: 1.0 };
    let mut d = Desk::new([]);
    d.e.control.cue(cue(0)); // no bank at all
    d.run(20);
    assert!(d.resting);
    d.e.control.bank(bank(1000));
    let long = |d: &mut Desk, c: Cue| {
        d.out.clear();
        d.e.control.cue(c);
        d.run(300);
        assert!(d.resting, "nothing sounds any more, so the output may rest");
        d.out.iter().filter(|f| **f != [0; 2]).count()
    };
    assert_eq!(long(&mut d, cue(0)), 4800);
    assert_eq!(d.out[100], [1000, 1000]);
    assert_eq!(long(&mut d, Cue { speed: 0.5, pan: -1.0, gain: 0.5, ..cue(0) }), 9600);
    assert_eq!(d.out[100], [500, 0]);
    for odd in [
        cue(1),
        cue(3),
        cue(9999),
        Cue { speed: 0.0, ..cue(0) },
        Cue { speed: f32::NAN, ..cue(0) },
        Cue { speed: 1e9, ..cue(0) },
        Cue { gain: f32::NAN, ..cue(0) },
        Cue { gain: 0.0, ..cue(0) },
    ] {
        assert_eq!(long(&mut d, odd), 0, "{odd:?}");
    }
    // eight at once; one more takes the place of the oldest, which goes within a few ms
    d.e.control.cue(cue(2));
    d.run(50);
    (0..8).for_each(|_| d.e.control.cue(cue(0)));
    d.run(25);
    assert_eq!(d.out.last(), Some(&[8000, 8000]));
    // others go softly when the bank changes, and what was asked for before does not sound with the new one
    d.e.control.cue(cue(2));
    d.e.control.bank(bank(77));
    d.run(100);
    assert!((1..2000).contains(&d.out[d.out.len() - 1][0]));
    d.run(200);
    assert!(d.out.last() == Some(&[0; 2]) && d.resting);
    d.e.control.cue(cue(0));
    d.run(5);
    assert_eq!(d.out.last(), Some(&[77; 2]));
    // the banks come back to be freed here
    let banks: Vec<_> = (0..20).map(|i| bank(i + 1)).collect();
    for b in &banks {
        d.e.control.bank(b.clone());
        d.e.control.cue(cue(0));
        d.run(5);
    }
    d.e.control.poll();
    assert_eq!(banks.iter().map(Arc::strong_count).sum::<usize>(), 21);
    assert_eq!(d.out.last(), Some(&[20; 2]));
}
#[test]
fn the_clock_is_that_of_the_ear() {
    // the output holds 30 ms, and says so
    const LATE: usize = 1440;
    let mut d = Desk::new([(1, tape(200_000)), (2, tape(200_000))]);
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    let mut sound = vec![[0.0; 2]; LATE];
    let mut r = Rng::new(3);
    for i in 0..1500 {
        d.work();
        d.ms += 5;
        let (mut x, mut y) = (vec![[0; 2]; 240], vec![[0.0; 2]; 240]);
        d.e.voice.fill(&mut x);
        d.e.voice.late(0);
        d.e.control.heard(&mut y);
        sound.extend(y);
        d.e.voice.late(LATE as u32);
        let (ear, next) = (sound[sound.len() - LATE - 1], sound[sound.len() - LATE]);
        let mut y = vec![[0.0; 2]; 240];
        d.e.control.heard(&mut y);
        assert_eq!(y[239], ear, "{i}");
        while let Some(e) = d.e.control.poll() {
            if let Event::Began { id } = e {
                assert_eq!(code(next).0, id);
            }
        }
        let now = d.e.control.now();
        if now.state == State::Playing && ear != [0.0; 2] {
            let (id, at) = code(ear);
            assert_eq!(now.id, id);
            assert!((now.ms as u64).abs_diff((at - 1105) / 48) <= 1, "{now:?} {at}");
        }
        if i % 100 == 99 {
            d.e.control.seek(r.below(4000));
        }
    }
}
#[test]
fn a_clock_that_went_round() {
    // 2^32 frames are 25 hours
    let tapes = [(1, tape(100_000)), (2, tape(100_000))];
    for before in [100, 50_000, 150_000] {
        let mut d = Desk::new(tapes.clone());
        d.e.voice.wind(0u32.wrapping_sub(before));
        assert_eq!(began(&d.play_all(&[track(1), track(2)])), [1, 2]);
        assert_eq!(all_of(&tapes, &d), []);
        let end = d.e.control.now();
        assert_eq!((end.id, end.ms), (2, 100_000 / 48));
        // the output runs on for days
        let mut x = vec![[0; 2]; 256];
        for _ in 0..12 {
            d.e.voice.wind(1 << 30);
            d.e.voice.fill(&mut x);
            assert_eq!(d.e.control.now(), end);
        }
    }
}
#[test]
fn long_rests() {
    let c = Config { packed: 200_000, ready_ms: 1500, start_ms: 200, out: Rate::NDSP };
    let mut d = Desk::with(c, [(1, Tape { rate: 44_100, ..tape(100_000_000) })]);
    d.e.control.play(track(1), 0, true);
    d.run(5000);
    d.woken = [0; 2];
    d.run(60_000);
    // half of 1.5 s, and a quarter of 26 s, which are 250 packets in four turns; and everybody looks every 5 s whether a call
    // was lost
    assert!(d.woken[1] <= 60_000 / 750 + 1 && d.woken[0] <= 60 / 6 * 4 + 60 / 5, "{:?}", d.woken);
    assert_eq!((d.e.cook.hurry(), d.e.voice.hurry()), (0, 0));
    d.e.control.pause();
    d.run(100);
    (d.woken, d.resting) = ([0; 2], true);
    d.run(60_000);
    assert!(d.resting && d.woken[0] <= 12 && d.woken[1] <= 12, "{:?}", d.woken);
}
#[test]
fn a_position_that_is_put_right_does_not_cost_the_end() {
    for slip in [0, 1152, 5 * 1152] {
        let tape = Tape { frames: 400_000, slip, ..Default::default() };
        let last = tape.start as u64 + tape.frames - 1;
        let mut d = Desk::new([(1, tape)]);
        d.e.control.play(track(1), 5000, true);
        d.run(5000);
        assert_eq!(d.heard().last().map(|f| code(*f)), Some((1, last)), "{slip}");
    }
}
#[test]
fn a_place_that_was_estimated_is_put_right_without_a_sound() {
    for slip in [900_000, -150_000] {
        let tape = Tape { frames: 48_000 * 1200, guess: Some(48_000 * 1300), slip, looks: 100, ..Default::default() };
        let start = tape.start as u64;
        let mut d = Desk::new([(1, tape)]);
        d.e.control.play(track(1), 30_000, true);
        d.run(20_000);
        let heard: Vec<_> = d.heard().iter().map(|f| code(*f).1).collect();
        assert!(heard.len() > 47_000 * 19 && heard.windows(2).all(|w| w[1] == w[0] + 1), "{slip}");
        while d.e.control.poll().is_some() {}
        let ms = (heard[heard.len() - 1] - start) * 1000 / 48_000;
        assert!(
            (d.e.control.now().ms as u64).abs_diff(ms) < 60,
            "{slip}: {ms} is heard, {} shown",
            d.e.control.now().ms
        );
        assert_eq!(d.e.control.now().len_ms, 1_200_000);
    }
}
#[test]
fn a_reopened_file_keeps_the_corrected_position() {
    for slip in [-4800, 4800, -1153, 1153] {
        let guess = (slip == 1153 || slip == -1153).then_some(48_000 * 15);
        let tape = Tape { frames: 48_000 * 14, slip, looks: 5, guess, ..Default::default() };
        let last = tape.start as u64 + tape.frames - 1;
        let mut d = Desk::with(small(), [(1, tape)]);
        d.e.control.play(track(1), 5_000, true);
        d.run(2_000);
        assert_eq!(began(&events(&mut d)), [1]);
        assert_eq!(d.e.control.now().len_ms, 14_000);
        // A fresh file can land exactly. The decoder still uses the numbers from before the correction.
        d.card.tapes.lock().unwrap().get_mut(&1).unwrap().slip = 0;
        d.card.put_in.fetch_add(1, Relaxed);
        let ended = until(&mut d, &Event::Finished { id: 1 });
        assert_eq!(d.card.opened.load(Relaxed), 2);
        let heard: Vec<_> = d.heard().into_iter().map(|f| code(f).1).collect();
        let gap = heard.windows(2).find(|w| w[1] != w[0] + 1);
        assert_eq!(gap, None, "slip {slip}");
        assert_eq!(heard.last(), Some(&last), "slip {slip}");
        assert!(!ended.iter().any(|e| matches!(e, Event::Dry { .. } | Event::Failed { .. })), "{ended:?}");
        assert!(d.e.control.now().ms.abs_diff(14_000) <= 1, "slip {slip}");
        assert_eq!(d.e.control.now().len_ms, 14_000, "slip {slip}");
    }
}
#[test]
fn the_very_end_of_a_song_waits_for_the_next_one() {
    // a decoder that is hardly faster than the music
    let mut d = Desk::new([(1, tape(480_000)), (2, tape(480_000))]);
    d.slow = Some(110);
    d.e.control.play(track(1), 9_990, true);
    d.e.control.follow(Some(track(2)));
    for _ in 0..600 {
        d.run(5);
        assert!(!matches!(d.e.control.poll(), Some(Event::Dry { .. })));
        assert!(d.e.cook.hurry() <= 128, "before the screens after {} ms", d.ms);
    }
    assert!(d.heard().len() > 48_000 * 2);
    // without a next one there is nothing to wait for
    d.e.control.play(track(1), 9_990, true);
    d.raw.clear();
    d.run(200);
    assert!(d.heard().len() >= 480);
}
#[test]
fn an_echo_of_nothing() {
    // no wish makes sense without a song, and none of them hurts
    let mut d = Desk::new([(1, tape(10_000))]);
    let c = &mut d.e.control;
    c.pause();
    c.resume();
    c.cut();
    c.seek(5);
    c.ab(Some((3, 2)));
    c.follow(Some(track(1)));
    c.stop();
    assert_eq!((c.poll(), c.now()), (None, Now::default()));
    d.run(100);
    assert!(d.resting && d.woken[1] <= 2);
    // a song that begins at its end, or far behind it
    for ms in [208, 209, 10_000, u32::MAX] {
        d.e.control.play(track(1), ms, true);
        assert_eq!(until(&mut d, &Event::Finished { id: 1 }), [Event::Began { id: 1 }, Event::Finished { id: 1 }]);
        assert!(d.heard().len() < 48);
    }
}
#[test]
fn voice_never_asks_for_memory() {
    let mut d = Desk::new([(1, tape(50_000)), (2, Tape { rate: 44_100, ..tape(50_000) })]);
    let bank = Arc::new(Bank { sounds: vec![Sound { rate: 22_050, data: vec![100; 1000] }] });
    let mut r = Rng::new(1);
    let mut x = vec![[0; 2]; 1024];
    let mut n = 0;
    for i in 0..5000 {
        match r.below(40) {
            0 => d.e.control.play(track(1), r.below(1000), true),
            1..4 => d.e.control.follow(Some(track(2))),
            4 => d.e.control.bank(bank.clone()),
            5 => d.e.control.cue(Cue { sound: 0, gain: 0.5, pan: 0.1, speed: 1.1 }),
            6 => d.e.control.eq([r.unit(); BANDS]),
            38 => d.e.control.guise(guise::Kind::ALL[r.below(5) as usize]),
            7 => d.e.control.volume(r.unit()),
            8 => d.e.control.pause(),
            9 | 10 => d.e.control.resume(),
            _ => {}
        }
        d.work();
        d.ms += 5;
        let before = memory::asked();
        d.e.voice.fill(&mut x[..1 + i % 1024]);
        d.e.voice.late(i as u32 % 500);
        n += memory::asked() - before;
        events(&mut d);
    }
    assert_eq!(n, 0);
}
/// Where one song joins the next one no large piece of memory is asked for: there may be none left.
#[test]
fn a_seam_asks_for_little() {
    let mut d = Desk::new([(1, tape(3_000)), (2, Tape { rate: 44_100, ..tape(3_000) })]);
    d.e.control.play(track(1), 0, true);
    d.e.control.follow(Some(track(2)));
    until(&mut d, &Event::Began { id: 2 });
    // what the desk keeps for itself
    (d.raw.reserve(1 << 20), d.out.reserve(1 << 20));
    let mut most = 0;
    for next in [1, 2, 2, 1, 1] {
        d.e.control.follow(Some(track(next)));
        memory::largest();
        until(&mut d, &Event::Began { id: next });
        most = most.max(memory::largest());
    }
    assert!(most < 4096, "{most} bytes");
}
/// Counts what each thread asks of the memory, and what it gives back.
mod memory {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    std::thread_local!(static ASKED: Cell<u64> = const { Cell::new(0) });
    std::thread_local!(static LARGEST: Cell<usize> = const { Cell::new(0) });
    struct Counted;
    #[global_allocator]
    static ALL: Counted = Counted;
    unsafe impl GlobalAlloc for Counted {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 {
            ASKED.set(ASKED.get() + 1);
            LARGEST.set(LARGEST.get().max(l.size()));
            unsafe { System.alloc(l) }
        }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
            ASKED.set(ASKED.get() + 1);
            unsafe { System.dealloc(p, l) }
        }
    }
    pub fn asked() -> u64 {
        ASKED.get()
    }
    /// Since the last time
    pub fn largest() -> usize {
        LARGEST.replace(0)
    }
}
#[test]
fn small_packets_leave_the_screens_a_turn() {
    // 200 packets of a few bytes come with a single read of the card
    let mut d = Desk::new([(1, Tape { packet: 480, ..tape(2_000_000) })]);
    d.e.control.play(track(1), 0, true);
    let (mut row, mut waits) = (0, 0);
    for _ in 0..1000 {
        match d.e.feeder.step() {
            ft_base::Step::Did => row += 1,
            ft_base::Step::Wait(ms) if ms < 20 => (row, waits) = (0, waits + 1),
            ft_base::Step::Wait(_) => break,
        }
        assert!(row <= 70, "{row} packets in a row");
    }
    assert!(waits > 5);
}

/// Songs that take a minute to be unpacked, for as long as somebody waits for them. Number 9 opens at once.
struct Slow(Files, Option<Patience>);
impl Opener for Slow {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        let since = std::time::Instant::now();
        if t.id == 9 {
            return self.0.open(t);
        }
        while self.1.as_ref().unwrap().tell(Some(40)) {
            assert!(since.elapsed().as_secs() < 20, "nobody has told it");
            std::thread::yield_now();
        }
        Err(Error::Stopped)
    }
    fn heed(&mut self, p: Patience) {
        self.1 = Some(p)
    }
}
#[test]
fn nobody_waits_for_a_song_that_nobody_wants() {
    let card = Arc::new(Card { tapes: Mutex::new([1, 2, 9].map(|n| (n, tape(48_000))).into()), ..Default::default() });
    let door = Slow(Files(card.clone()), None);
    let mut e = engine(&small(), Box::new(door), Box::new(Machines(card.clone())), Arc::new(Bells::default())).unwrap();
    let wait = |c: &mut Control, what: &dyn Fn(&Now) -> bool| {
        let since = std::time::Instant::now();
        while !what(&c.now()) {
            assert!(since.elapsed().as_secs() < 20, "{:?}", c.now());
            std::thread::yield_now();
        }
    };
    let mut feeder = e.feeder;
    let done = Arc::new(AtomicBool::new(false));
    std::thread::scope(|s| {
        let over = done.clone();
        s.spawn(move || {
            while !over.load(Relaxed) {
                feeder.step();
            }
        });
        for n in [1, 2] {
            e.control.play(track(n), 0, true);
            wait(&mut e.control, &|now| now.id == n && now.opened == Some(40));
        }
        e.control.play(track(9), 0, true);
        while card.opened.load(Relaxed) == 0 {
            std::thread::yield_now();
        }
        // told once more, it does not say that the last one failed
        wait(&mut e.control, &|now| now.opened.is_none());
        assert!(!std::iter::from_fn(|| e.control.poll()).any(|e| matches!(e, Event::Failed { .. })));
        done.store(true, Relaxed);
    });
}
