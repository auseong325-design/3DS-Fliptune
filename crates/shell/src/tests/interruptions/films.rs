// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[test]
fn film_interruptions() {
    use ft_view::model::{Film, Reeling};
    let mut bad = Vec::new();
    for mode in ["opening", "running", "paused", "seeking"] {
        for &case in CASES {
            if case.end() {
                continue;
            }
            let mut b = ready();
            let path = "/Films/short.avi";
            b.fake.mem.put(path, crate::tests::film::made::avi(30, 320));
            case.start(&mut b);
            let mut page = ft_table::page(page::FILM).unwrap();
            page.given(ft_view::toy::Given::File(path.into()));
            if mode == "opening" {
                // Advance to just before the deadline *before* starting the projector.
                // A full minute awaiting the first frame is a real opening timeout.
                if case == Sleep {
                    b.wish(Intent::Sleep(Some(1)));
                    b.fake.now.fetch_add(59_800_000, Relaxed);
                } else if matches!(case, Answer | Miss) {
                    let until = 60_000_000 - b.fake.now.load(Relaxed) % 60_000_000;
                    b.fake.now.fetch_add(until - 200_000, Relaxed);
                }
                b.fake.film_busy.store(12, Relaxed);
            }
            b.view().unwrap().page_under_test = Some(page);
            if mode == "opening" {
                b.run(100);
                assert_eq!(b.shown().film().unwrap().state, Reeling::Opening);
            } else {
                b.until("playing", |b| b.shown().film().is_some_and(|f| f.state == Reeling::Runs) && b.loud);
                b.run(500);
                if mode == "paused" {
                    b.wish(Intent::Film(Film::Run(false)));
                    b.run(100);
                }
                if mode == "seeking" {
                    b.view().unwrap().touch = Some((160., 24.));
                    b.run(250);
                    assert!(b.shown().film().unwrap().ms > 10_000 && !b.loud);
                }
            }
            let song = b.shown().now().ms;
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            b.view().unwrap().touch = None;
            b.run(500);
            let s = b.shown().film().unwrap_or_else(|| panic!("{mode} {case:?}"));
            let runs = mode != "paused" && !case.leaves() && !case.stops();
            if s.state != if runs { Reeling::Runs } else { Reeling::Still } {
                bad.push((mode, case, "state"));
            }
            if mode != "opening" {
                if b.loud != runs {
                    bad.push((mode, case, "sound"));
                }
                assert_eq!(b.shown().now().ms, song);
            }
            let mut out = Vec::new();
            b.view().unwrap().page_under_test.take().unwrap().leave(&mut out);
            for i in out {
                b.wish(i);
            }
            b.run(600);
            let music = !case.stops();
            if b.loud != music {
                bad.push((mode, case, "eject"));
                continue;
            }
            if mode != "opening" && music {
                assert!(b.shown().now().ms.abs_diff(song + 600) < 250);
            }
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn releasing_a_wind_key_obeys_the_new_state() {
    use ft_view::{
        model::{Film, Reeling},
        toy::Given,
    };
    let path = "/Films/short.avi";
    for case in [Home, Shut, Pull, Sleep, Low] {
        let mut b = ready();
        b.fake.mem.put(path, crate::tests::film::made::avi(80, 320));
        case.start(&mut b);
        if case == Sleep {
            b.wish(Intent::Sleep(Some(1)));
            b.fake.now.fetch_add(58_200_000, Relaxed);
        }
        b.view().unwrap().page_under_test = ft_table::page(page::FILM);
        give(&mut b, Given::File(path.into()));
        b.until("playing", |b| b.shown().film().is_some_and(|f| f.state == Reeling::Runs) && b.loud);
        b.keys = Keys::RIGHT;
        b.run(800);
        assert!(!b.loud && b.shown().film().unwrap().ms > 10_000, "before {case:?}");
        b.keys = Keys(0);
        if case == Sleep {
            b.fake.now.fetch_add(2_000_000, Relaxed);
            b.run(800);
        } else {
            case.interrupt(&mut b);
        }
        b.run(400);
        assert_eq!(b.loud, case == Low, "{case:?}");
        assert_eq!(
            b.shown().film().unwrap().state,
            if case == Low { Reeling::Runs } else { Reeling::Still },
            "{case:?}"
        );
        b.wish(Intent::Film(Film::Close));
        b.run(500);
        assert_eq!(b.loud, !case.stops(), "{case:?}");
    }
}

#[test]
fn projector_allocation_refused() {
    use ft_view::model::{Film, Reeling};
    for plays in [false, true] {
        let mut b = ready();
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.run(700);
        if !plays {
            b.wish(Intent::Toggle);
        }
        b.fake.film_refuse.store(true, Relaxed);
        b.wish(Intent::Film(Film::Open {
            path: "/Films/big.avi".into(),
            from_ms: 0,
            sound: 0,
            words: 0,
            force: false,
        }));
        b.run(600);
        assert_eq!(b.shown().film().unwrap().state, Reeling::Failed(Error::NoMemory));
        assert_eq!(b.loud, plays);
        b.wish(Intent::Film(Film::Close));
        b.run(400);
        assert_eq!(b.loud, plays);
    }
}
