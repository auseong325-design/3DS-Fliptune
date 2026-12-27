// SPDX-License-Identifier: MIT
use super::*;
use ft_base::Rng;

#[test]
fn two_and_ten_and_a_hundred() {
    for n in [1, 2, 10, 100] {
        let tapes: Vec<_> = (1..=n)
            .map(|c| (c, Tape { frames: 30_000 + c as u64 * 77, start: c * 13 % 2000, ..Default::default() }))
            .collect();
        let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
        let mut d = Desk::new(tapes.clone());
        let e = d.play_all(&songs);
        assert_eq!(all_of(&tapes, &d), []);
        assert_eq!(began(&e), (1..=n).collect::<Vec<_>>());
        assert_eq!(e.last(), Some(&Event::Finished { id: n }));
        assert_eq!(e.len(), n as usize + 1, "{e:?}");
        assert!(d.resting);
    }
}
#[test]
fn computed_music_ends_where_its_decoder_says() {
    let made = |c, frames| (c, Tape { frames, start: 0, computed: Some(40), ..Default::default() });
    let read = |c| (c, Tape { frames: 40_000, ..Default::default() });
    let tapes = [made(1, 90_000), made(2, 30_001), read(3), made(4, 70_000), made(5, 1), read(6)];
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    let mut d = Desk::new(tapes.clone());
    let e = d.play_all(&songs);
    let gaps = all_of(&tapes, &d);
    assert!(gaps.iter().all(|g| *g < 1000), "{gaps:?}"); // the song of one frame cannot be joined
    assert_eq!(began(&e), [1, 2, 3, 4, 5, 6]);
    assert_eq!(e.last(), Some(&Event::Finished { id: 6 }));
    assert!(
        e.iter().all(|e| matches!(e, Event::Began { .. } | Event::Finished { .. } | Event::Length { .. })),
        "{e:?}"
    );
}
/// A jump of computed music tells how far it has got, and nothing any more as soon as it is there or something else is wanted.
#[test]
fn a_long_way() {
    let tape = Tape { frames: 480_000, start: 0, computed: Some(40), ..Default::default() };
    let mut d = Desk::new([(1, tape.clone()), (2, tape)]);
    d.e.control.play(track(1), 0, true);
    d.run(500);
    assert_eq!(d.e.control.now().way, None);
    // one step of each at a time, as the console has them
    let steps = |d: &mut Desk, n| {
        let mut seen = Vec::new();
        for _ in 0..n {
            d.e.feeder.step();
            d.e.cook.step();
            d.e.voice.fill(&mut [[0; 2]; 48]);
            seen.extend(d.e.control.now().way);
        }
        seen
    };
    d.e.control.seek(8_000);
    let seen = steps(&mut d, 200);
    assert_eq!(seen, (1..=40).collect::<Vec<_>>());
    d.run(100);
    assert_eq!(d.e.control.now().state, State::Playing);
    d.e.control.seek(4_000);
    assert!(!steps(&mut d, 30).is_empty());
    d.e.control.play(track(2), 0, true);
    assert_eq!(steps(&mut d, 20), []);
    d.run(100);
    let now = d.e.control.now();
    assert_eq!((now.state, now.id, now.way), (State::Playing, 2, None));
}
#[test]
fn songs_of_a_moment() {
    // A follower is named only when the song before has begun, so the shortest ones cannot be joined; but nothing is lost.
    let long = |c| (c, Tape { frames: 40_000, ..Default::default() });
    let short = |c, frames| (c, Tape { frames, ..Default::default() });
    let tapes =
        [long(1), short(2, 1), short(3, 1), long(4), short(5, 100), short(6, 100), short(7, 0), short(8, 1), long(9)];
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    let mut d = Desk::new(tapes.clone());
    let e = d.play_all(&songs);
    let gaps = all_of(&tapes, &d);
    assert!(gaps.iter().all(|g| *g < 1000), "{gaps:?}");
    assert_eq!(began(&e), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
    // a second is enough to find the next one in time
    let tapes: Vec<_> = (1..=30).map(|c| short(c, 9_600 + c as u64)).collect();
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    let mut d = Desk::new(tapes.clone());
    d.play_all(&songs);
    assert_eq!(all_of(&tapes, &d), []);
}
#[test]
fn one_file_with_many_songs() {
    // cut at 1/75 s, in a rate that does not divide by 75
    let tapes = [(1, Tape { rate: 11_025, frames: 90_000, guess: Some(100_000), ..Default::default() })];
    let cuts = [0, 100, 151, 250, 333, 480];
    let part = |i: usize| Track { id: i as u32, part: Some((cuts[i], cuts.get(i + 1).copied())), ..track(1) };
    let songs: Vec<_> = (0..cuts.len()).map(part).collect();
    let mut d =
        Desk::with(Config { packed: 100_000, ready_ms: 1500, start_ms: 200, out: Rate::hz(11_025) }, tapes.clone());
    let e = d.play_all(&songs);
    assert_eq!(all_of(&tapes, &d), []);
    assert_eq!(d.card.opened.load(Relaxed), 1, "the same file stays open");
    // only the last one can turn out shorter than the guess
    let lengths: Vec<_> = e.iter().filter(|e| matches!(e, Event::Length { .. })).collect();
    assert_eq!(lengths, [&Event::Length { id: 5, ms: 90_000 * 1000 / 11_025 - 6400 }]);
}
/// WMA is like that: the last sound is still in the decoder when the file is at its end.
#[test]
fn a_decoder_that_is_behind() {
    let tapes: Vec<_> = (1..=3)
        .map(|c| (c, Tape { rough: c != 2, warm: 0, frames: 60_000 + c as u64, ..Default::default() }))
        .collect();
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    let mut d = Desk::new(tapes.clone());
    d.play_all(&songs);
    assert_eq!(all_of(&tapes, &d), []);
}
#[test]
fn the_same_song_again_and_again() {
    let tapes: Vec<_> = (0..5).map(|_| (1, Tape { frames: 50_000, ..Default::default() })).collect();
    let mut d = Desk::new(tapes.clone());
    let e = d.play_all(&vec![track(1); 5]);
    assert_eq!(all_of(&tapes, &d), []);
    assert_eq!(began(&e), [1; 5]);
}

/// The whole chain with the real filters: what is heard of these songs, one after another
fn through(out: Rate, tapes: &[(u32, Tape)]) -> Vec<Frame> {
    let c = Config { packed: 200_000, ready_ms: 1500, start_ms: 200, out };
    let mut d = Desk::with(c, tapes.iter().cloned());
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    d.play_all(&songs);
    let first = d.raw.iter().position(|f| *f != [0.0; 2]).unwrap();
    let last = d.raw.iter().rposition(|f| *f != [0.0; 2]).unwrap();
    d.raw[first..=last].to_vec()
}
#[test]
fn a_sine_cut_in_pieces_is_the_same_sine() {
    let sine =
        |rate, shift, frames, start| Tape { rate, frames, start, wave: Wave::Sine { shift }, ..Default::default() };
    for (rate, out) in
        [(44_100, Rate::NDSP), (48_000, Rate::NDSP), (44_100, Rate::CSND), (96_000, Rate::NDSP), (22_050, Rate::NDSP)]
    {
        let n = rate as u64 * 4;
        let one = through(out, &[(1, sine(rate, 0, n, 1105))]);
        let (a, b) = (n / 3 + 17, n / 5 + 1);
        let c = n - a - b;
        let cut =
            through(out, &[(1, sine(rate, 0, a, 1105)), (2, sine(rate, a, b, 0)), (3, sine(rate, a + b, c, 2112))]);
        // not only alike: the filter has seen the same frames
        assert_eq!(one.len(), cut.len());
        assert!(one == cut, "{rate}");
        // the rate changer may be off by 1/5 cent
        let want = out.frames(4000) as usize;
        assert!(one.len().abs_diff(want) <= 3 + want / 8000, "{rate} {} {want}", one.len());
    }
}
#[test]
fn a_follower_that_changes_its_mind_leaves_no_trace() {
    let sine = |shift, frames| Tape { rate: 44_100, frames, wave: Wave::Sine { shift }, ..Default::default() };
    let other = Tape { rate: 44_100, frames: 300_000, ..Default::default() };
    let slow = Tape { rate: 32_000, frames: 300_000, ..Default::default() };
    let none = Tape { no_decoder: true, ..Default::default() };
    let tapes = [(1, sine(0, 150_000)), (2, sine(150_000, 100_000)), (3, other), (4, slow), (5, none)];
    let want = through(Rate::NDSP, &tapes[..2]);
    // the wrong song is taken back when its sound has long been made: the last second of the first song
    for wrong in [&[3][..], &[4], &[3, 4, 3], &[4, 0, 3], &[5, 3], &[3, 5, 0, 4]] {
        for late in [0, 1000, 2000, 2500, 3000, 3200, 3300] {
            let c = Config { packed: 200_000, ready_ms: 1500, start_ms: 200, out: Rate::NDSP };
            let mut d = Desk::with(c, tapes.iter().cloned());
            d.e.control.play(track(1), 0, true);
            for w in wrong {
                d.e.control.follow((*w > 0).then(|| track(*w)));
                d.run(late / wrong.len() as u32);
            }
            d.e.control.follow(Some(track(2)));
            while d.e.control.now().id != 2 || d.e.control.now().state != State::Empty {
                assert!(d.ms < 10_000, "{wrong:?} {late}");
                d.run(100);
                d.e.control.poll();
            }
            let first = d.raw.iter().position(|f| *f != [0.0; 2]).unwrap();
            assert!(d.raw[first..first + want.len()] == want, "{wrong:?} {late}");
            assert!(d.raw[first + want.len()..].iter().all(|f| *f == [0.0; 2]));
        }
    }
}
#[test]
fn another_rate_in_the_middle() {
    let t = |rate, frames| Tape { rate, frames, ..Default::default() };
    let tapes = [(1, t(48_000, 60_001)), (2, t(44_100, 60_000)), (3, t(96_000, 100_003)), (4, t(48_000, 50_000))];
    let songs: Vec<_> = tapes.iter().map(|t| track(t.0)).collect();
    let mut d = Desk::new(tapes.clone());
    d.play_all(&songs);
    let got = d.heard();
    // the numbers of the songs do not change much on their way through a filter, except at the edges
    let count = |c: u32| got.iter().filter(|f| ((f[1] * 8_388_608.0).round() - c as f32).abs() < 0.4).count();
    for (c, t) in &tapes {
        let want = (t.frames as f64 * 48_000.0 / t.rate as f64).round() as usize;
        assert!(count(*c) <= want + 9 && count(*c) + 200 > want, "{c}: {} {want}", count(*c));
    }
    // and no frame came between
    let total: f64 = tapes.iter().map(|(_, t)| (t.frames as f64 * 48_000.0 / t.rate as f64).round()).sum();
    let first = d.raw.iter().position(|f| *f != [0.0; 2]).unwrap();
    let last = d.raw.iter().rposition(|f| *f != [0.0; 2]).unwrap();
    assert!((last - first + 1).abs_diff(total as usize) <= 10, "{} {total}", last - first + 1);
}
#[test]
fn any_rates_in_any_order() {
    // Between two rates one song dies away in the filter before the next one rises: 16 frames on each side, at the lowest rate.
    const EDGE: usize = 200;
    for seed in 0..30 {
        let mut r = Rng::new(seed);
        let out = [Rate::NDSP, Rate::CSND, OUT][r.below(3) as usize];
        let c = Config { packed: 100_000 << r.below(4), ready_ms: 600 + r.below(1000), start_ms: r.below(250), out };
        let mut d = Desk::with(c, []);
        // Every number is a song with a level of its own. Returns it and how much is to be heard of it.
        let song = |d: &Desk, id: u32| {
            let mut r = Rng::new(id + 1000 * seed);
            let rate = [8_000, 11_025, 22_050, 32_000, 44_100, 48_000, 96_000, 192_000][r.below(8) as usize];
            let frames = rate as u64 * (600 + r.below(1500) as u64) / 1000;
            let twice = rate < 48_000 && r.below(4) == 0;
            let t = Tape {
                rate,
                frames,
                start: r.below(3_000),
                guess: (r.below(4) == 0).then_some(frames + 1000),
                packet: 100 + r.below(2_000),
                warm: r.below(3) as u64,
                wave: Wave::Level(1 + id as i32 % 60),
                true_rate: if twice { rate * 2 } else { 0 },
                ..Default::default()
            };
            d.card.tapes.lock().unwrap().insert(id, t);
            (track(id), (frames as f64 * out.f64() / rate as f64) as usize)
        };
        d.e.control.play(song(&d, 1).0, 0, true);
        let (mut id, mut chain) = (1, vec![]);
        while chain.len() < 25 || d.e.control.now().state != State::Empty {
            let (mut other, late) = (r.below(60) == 0, d.e.control.now());
            // nobody can change the song in the last moment without being heard
            other &= late.ms + 400 < late.len_ms;
            while let Some(e) = d.e.control.poll() {
                match e {
                    Event::Began { id } => (chain.push(id), other = true).1,
                    Event::Length { .. } | Event::Finished { .. } => {}
                    _ => panic!("{seed}: {e:?}"),
                }
            }
            if other {
                id += 1;
                let next = (chain.len() < 25).then(|| song(&d, id).0);
                d.e.control.follow(next);
            }
            d.tick();
        }
        let first = d.raw.iter().position(|f| *f != [0.0; 2]).unwrap();
        let last = d.raw.iter().rposition(|f| *f != [0.0; 2]).unwrap();
        let mut heard = &d.raw[first..=last];
        let gap = heard.iter().position(|f| *f == [0.0; 2]);
        assert!(gap.is_none(), "{seed}: {gap:?} {chain:?}");
        // the rate changer may be off by 1/5 cent
        let (all, mut total) = (heard.len(), 0);
        for (i, id) in chain.iter().enumerate() {
            let ((_, n), level) = (song(&d, *id), |id: u32| (1 + id % 60) as f32 / 64.0);
            let own = level(*id);
            // up to where the next song is nearer
            let middle = chain.get(i + 1).map_or(own / 2.0, |next| (own + level(*next)) / 2.0);
            let len = heard.iter().skip(EDGE).position(|f| (f[0] > middle) != (own > middle));
            let len = len.map_or(heard.len(), |n| n + EDGE);
            assert!(len.abs_diff(n) <= EDGE / 2 + n / 8000, "{seed}: {len} frames of {n} of {id}, {chain:?}");
            total += n;
            let steady =
                heard[..len].iter().skip(EDGE).take(n - 2 * EDGE - n / 8000).all(|f| (f[0] - own).abs() < 0.001);
            assert!(steady, "{seed}: {id} of {chain:?}");
            heard = &heard[len..];
        }
        assert!(all.abs_diff(total) <= 2 * chain.len() + total / 8000, "{seed}: {all} frames of {total}");
    }
}
#[test]
fn the_decoder_knows_better() {
    // HE-AAC in a file that does not say so: twice the rate, twice the frames, the same time
    let t = |true_rate, rate| Tape { rate, true_rate, frames: 50_000, start: 1000, ..Default::default() };
    let mut d = Desk::new([(1, t(48_000, 24_000))]);
    d.play_all(&[track(1)]);
    let got: Vec<_> = d.heard().into_iter().map(code).collect();
    assert_eq!((got.len(), got[0], got[99_999]), (100_000, (1, 2000), (1, 101_999)));
    d.e.control.play(track(1), 1000, true);
    d.raw.clear();
    d.run(300);
    assert_eq!(code(d.heard()[0]), (1, 50_000));
    assert!(d.e.control.now().ms.abs_diff(1000 + d.heard().len() as u32 / 48) <= 1);
}
#[test]
fn how_loud_a_whole_song_is() {
    let sine = |c, frames| (c, Tape { frames, wave: Wave::Sine { shift: 0 }, ..Default::default() });
    let tapes = [sine(1, 100_000), sine(2, 100_000), sine(3, 10_000), sine(4, 100_000)];
    let songs: Vec<_> = tapes.iter().map(|t| Track { measure: t.0 != 4, ..track(t.0) }).collect();
    let quiet = Track { gain: 0.25, ..songs[1].clone() };
    let mut d = Desk::new(tapes.clone());
    let e = d.play_all(&[songs[0].clone(), quiet, songs[2].clone(), songs[3].clone()]);
    let loud: Vec<_> =
        e.iter().filter_map(|e| if let Event::Loud { id, is } = e { Some((*id, *is)) } else { None }).collect();
    // nobody asks for the fourth
    assert_eq!(loud.iter().map(|l| l.0).collect::<Vec<_>>(), [1, 2, 3], "{e:?}");
    assert!((loud[0].1.lufs + 6.0).abs() < 0.3, "a sine of 1 kHz at half of full scale: {loud:?}");
    assert!((loud[0].1.lufs - loud[1].1.lufs).abs() < 0.1, "the correction does not count: {loud:?}");
    assert!((loud[0].1.peak - loud[1].1.peak).abs() < 0.01, "{loud:?}");
    // a part of it says nothing
    let mut d = Desk::new(tapes);
    d.e.control.play(songs[0].clone(), 500, true);
    d.run(3_000);
    d.e.control.play(songs[1].clone(), 0, true);
    d.run(200);
    d.e.control.ab(Some((400, 900)));
    d.run(3_000);
    d.e.control.ab(None);
    d.run(3_000);
    while let Some(e) = d.e.control.poll() {
        assert!(!matches!(e, Event::Loud { .. }), "{e:?}");
    }
}
