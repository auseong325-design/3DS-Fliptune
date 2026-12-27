// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[test]
fn player_interruptions() {
    for state in [Playing::Yes, Playing::Paused, Playing::Nothing] {
        for &case in CASES {
            if state != Playing::Yes && case.end() {
                continue;
            }
            let mut b = ready();
            if state != Playing::Nothing {
                case.start(&mut b);
                if state == Playing::Paused {
                    b.wish(Intent::Toggle);
                    b.run(100);
                }
            }
            let at = b.shown().now().ms;
            case.interrupt(&mut b);
            if case == Quit {
                assert!(!b.p.ui.playing());
                continue;
            }
            let plays = state == Playing::Yes && !case.stops();
            assert_eq!((b.p.ui.playing(), b.loud), (plays, plays), "{state:?} {case:?}");
            if state == Playing::Paused {
                assert_eq!(b.shown().now().ms, at, "{case:?}");
            }
            if state == Playing::Nothing {
                assert_eq!(b.shown().now().state, state);
            }
            if case.end() {
                assert_eq!(
                    b.title(),
                    match case {
                        Last => "Song 0-1",
                        End => "Song 0-2",
                        _ => "Song 0-3",
                    }
                );
            }
        }
    }
}

#[test]
fn ten_minutes_of_actual_audio_under_the_lid() {
    let mut b = Bench::fixture(music(1, 1, 620_000), Console { lid: true, ..Console::default() }, 32);
    b.whole();
    b.view().unwrap().rest = 16;
    b.happens(Plug(true));
    b.run(1_100);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(1_000);
    let at = b.shown().now().ms;
    let heard = b.heard;
    b.happens(Lid(true));
    b.run(600_000);
    assert!(!b.w.lights && b.loud);
    b.happens(Lid(false));
    b.run(500);
    assert!(b.heard - heard >= 600_000);
    assert!(
        b.shown().now().ms.abs_diff(at + 600_500) < 200,
        "{at} -> {} heard {}",
        b.shown().now().ms,
        b.heard - heard
    );
}

#[test]
fn recorder_interruptions() {
    for &case in CASES {
        if case.end() {
            continue;
        }
        let mut b = ready();
        case.start(&mut b);
        b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
        b.run(700);
        b.press(Keys::A);
        b.run(1_100);
        assert!(b.fake.mic.load(Relaxed) && !b.loud);
        case.interrupt(&mut b);
        if case != Quit {
            if b.fake.mic.load(Relaxed) {
                assert!(!b.loud, "{case:?}");
                b.press(Keys::A);
            }
            b.run(1_000);
            assert!(!b.fake.mic.load(Relaxed));
            assert_eq!(b.loud, !case.stops(), "{case:?}");
        }
        let card = if case == Quit { b.finish() } else { b.leave() };
        assert_eq!(card.paths().iter().filter(|p| p.ends_with(".wav")).count(), 1, "{case:?}");
    }
}

#[test]
fn recording_takes_priority_over_a_slow_seek() {
    let mut b = ready();
    b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(1_000);
    b.fake.heavy.store(1, Relaxed);
    b.fake.far.store(30, Relaxed);
    b.wish(Intent::Seek(4_000));
    b.run(400);
    assert_eq!(b.shown().now().state, Playing::Loading);
    b.press(Keys::A);
    assert!(b.fake.mic.load(Relaxed));
    b.run(5_000);
    assert!(b.fake.mic.load(Relaxed) && !b.loud);
    b.press(Keys::A);
    b.run(1_000);
    assert!(!b.fake.mic.load(Relaxed) && b.loud);
}

#[test]
fn a_voice_tape_stays_silent_after_a_stop() {
    for case in [Pull, Sleep] {
        let mut b = ready();
        b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
        b.run(700);
        b.press(Keys::A);
        // Longer than the pieces already handed to the mixer when the plug comes out.
        b.run(22_000);
        b.press(Keys::A);
        b.run(2_000);
        assert!(!b.loud && !b.fake.mic.load(Relaxed));
        b.press(Keys::X);
        b.run(800);
        assert!(b.loud && b.shown().said().is_some());
        case.interrupt(&mut b);
        b.run(500);
        assert!(!b.loud && b.shown().said().is_none(), "{case:?}");
        b.press(Keys::X);
        b.run(500);
        assert!(b.loud, "a new press after {case:?}");
    }
}

#[test]
fn the_song_behind_a_recording() {
    for (events, resumes) in [
        (&[][..], true),
        (&[Away, Back], true),
        (&[Lid(true), Lid(false)], true),
        (&[Plug(false)], false),
        (&[Plug(false), Plug(true)], false),
        (&[Lid(true), Plug(false), Lid(false)], false),
        (&[Away, Plug(false), Back], false),
        (&[], false),
    ] {
        let mut b = ready();
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
        b.run(1_000);
        assert!(b.loud);
        b.press(Keys::A);
        b.run(1_100);
        assert!(b.fake.mic.load(Relaxed) && !b.loud);
        let at = b.shown().now().ms;
        if events.is_empty() && !resumes {
            b.wish(Intent::Sleep(Some(1)));
            b.fake.now.fetch_add(60_000_000, Relaxed);
        }
        for &what in events {
            b.p.ui.happened(what);
            if matches!(what, Away | Lid(true)) {
                assert!(!b.fake.mic.load(Relaxed));
            }
        }
        if b.fake.mic.load(Relaxed) {
            b.press(Keys::A);
        }
        b.run(2_000);
        assert!(!b.fake.mic.load(Relaxed));
        assert_eq!(b.loud, resumes, "{events:?}");
        let song = b.shown().now();
        assert_eq!(song.state, if resumes { Playing::Yes } else { Playing::Paused });
        assert!(song.ms.abs_diff(at + if resumes { 2_000 } else { 0 }) < 300);
        assert_eq!(b.fake.mem.paths().iter().filter(|p| p.ends_with(".wav")).count(), 1);
    }
}

#[test]
fn the_alarm_cannot_borrow_a_song_waiting_behind_another_sound() {
    use ft_view::model::{Clock, Film, Reeling, Wake};
    for mode in ["running", "paused", "recording"] {
        let mut b = ready();
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.run(800);
        if mode == "recording" {
            b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
            b.run(700);
            b.press(Keys::A);
        } else {
            let path = "/Films/short.avi";
            b.fake.mem.put(path, crate::tests::film::made::avi(30, 320));
            b.wish(Intent::Film(Film::Open { path: path.into(), from_ms: 0, sound: 0, words: 0, force: false }));
            b.until("film", |b| b.shown().film().is_some_and(|s| s.state == Reeling::Still));
            b.wish(Intent::Film(Film::Run(true)));
            b.run(500);
            if mode == "paused" {
                b.wish(Intent::Film(Film::Run(false)));
            }
        }
        b.run(900);
        let at = b.shown().now().ms;
        assert!(!b.p.ui.playing());
        b.wish(Intent::Wake(Clock::Timer, Some(Wake { at: 100, song: true, days: 0 })));
        b.run(1_500);
        assert_eq!(b.shown().ringing(), Some(Clock::Timer));
        assert!(!b.p.ui.playing(), "{mode}");
        b.press(Keys::A);
        b.run(500);
        assert_eq!(b.shown().now().ms, at);
        assert_eq!(b.loud, mode == "running", "{mode}");
        if mode == "recording" {
            assert!(b.fake.mic.load(Relaxed));
            b.press(Keys::A);
        } else {
            b.wish(Intent::Film(Film::Close));
        }
        b.run(700);
        assert!(b.loud);
        assert!(b.shown().now().ms.abs_diff(at + 700) < 300);
    }
}

#[test]
fn one_pause_even_when_the_headphones_or_timer_stop_it_in_the_same_frame() {
    use ft_view::{
        model::Reeling,
        toy::{self, Given},
    };
    let mut bad = Vec::new();
    for n in [toy::CASSETTE, page::FILM] {
        for case in [Pull, Sleep] {
            let mut b = ready();
            b.wish(Intent::Play(Shelf::Songs, 0));
            b.run(700);
            if n == page::FILM {
                let path = "/Films/short.avi";
                b.fake.mem.put(path, crate::tests::film::made::avi(30, 320));
                b.view().unwrap().page_under_test = ft_table::page(n);
                give(&mut b, Given::File(path.into()));
                b.until("film", |b| b.shown().film().is_some_and(|s| s.state == Reeling::Runs));
            } else {
                b.view().unwrap().page_under_test = toy::toy(n);
            }
            b.run(900);
            assert!(b.loud);
            if case == Pull {
                b.p.ui.happened(Plug(false));
            } else {
                b.wish(Intent::Sleep(Some(1)));
                b.fake.now.fetch_add(60_000_000, Relaxed);
            }
            // The owner presses pause against the last picture on the screen.
            b.press(Keys::A);
            b.run(500);
            if b.loud || b.p.ui.playing() || b.shown().film().is_some_and(|s| s.state == Reeling::Runs) {
                bad.push((n, case));
                continue;
            }
            b.press(Keys::A);
            b.run(500);
            assert!(b.loud, "a later, deliberate press {n} {case:?}");
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn lifting_the_pen_from_pause_after_a_stop_does_not_play() {
    use ft_view::{model::Reeling, screens::Screens, skin, toy};
    for (n, at) in [(None, (160., 134.)), (Some(page::FILM), (160., 105.)), (Some(toy::CASSETTE), (295., 222.))] {
        for case in [Pull, Sleep] {
            let mut b = ready();
            case.start(&mut b);
            if n == Some(page::FILM) {
                let path = "/Films/short.avi";
                b.fake.mem.put(path, crate::tests::film::made::avi(30, 320));
                b.view().unwrap().page_under_test = ft_table::page(page::FILM);
                give(&mut b, toy::Given::File(path.into()));
                b.until("film", |b| b.shown().film().is_some_and(|s| s.state == Reeling::Runs));
            } else if let Some(n) = n {
                b.view().unwrap().page_under_test = toy::toy(n);
            } else {
                b.view().unwrap().screens = Some(Box::new(Screens::new(skin::theme(0))));
            }
            b.run(900);
            if case == Sleep {
                b.wish(Intent::Sleep(Some(1)));
            }
            pen(&mut b, Some(at));
            assert!(b.loud);
            if case == Pull {
                b.happens(Plug(false));
            } else {
                b.fake.now.fetch_add(60_000_000, Relaxed);
                b.run(25);
            }
            pen(&mut b, None);
            b.run(500);
            assert!(!b.loud, "old press {n:?} {case:?}");
            pen(&mut b, Some(at));
            pen(&mut b, None);
            b.run(500);
            assert!(b.loud, "fresh press {n:?} {case:?}");
        }
    }
}

#[test]
fn a_recording_started_at_the_sleep_deadline_has_no_song_to_give_back() {
    let mut b = ready();
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.view().unwrap().page_under_test = ft_table::page(page::VOICE);
    b.run(1_000);
    b.wish(Intent::Sleep(Some(1)));
    b.fake.now.fetch_add(60_000_000, Relaxed);
    b.press(Keys::A);
    b.run(1_000);
    assert!(b.fake.mic.load(Relaxed) && !b.loud);
    b.press(Keys::A);
    b.run(600);
    assert!(!b.fake.mic.load(Relaxed) && !b.loud);
}
