// SPDX-License-Identifier: GPL-3.0-only
use super::*;

fn screens(b: &mut Bench) -> &mut ft_view::screens::Screens {
    b.view().unwrap().screens.as_deref_mut().unwrap()
}
fn queue(b: &Bench) -> Vec<ft_view::model::Kind> {
    (0..b.shown().rows(Shelf::Queue)).map(|r| b.shown().row(Shelf::Queue, r).unwrap().kind).collect()
}

#[test]
fn hands_on_a_page() {
    use ft_view::{
        screens::Screens,
        skin::{theme, Page::*},
    };
    for (where_, doing) in [(Queue, "pull"), (Queue, "carry"), (Shelf, "sheet"), (Search, "type"), (Drawer, "drawer")] {
        for &case in CASES {
            let mut b = ready();
            case.start(&mut b);
            let mut s = Screens::new(theme(0));
            s.drawer = ft_table::drawer::new();
            s.pages = ft_table::page;
            s.go(b.shown(), where_);
            s.typing = where_ == Search;
            b.view().unwrap().screens = Some(Box::new(s));
            b.run(500);
            let order = queue(&b);
            match doing {
                "pull" | "carry" => {
                    let r = b.p.ui.view.as_ref().unwrap().screens.as_ref().unwrap().row_place(b.shown(), 1);
                    let y = r.y + r.h / 2.;
                    if doing == "pull" {
                        for x in [200., 175., 148.] {
                            pen(&mut b, Some((x, y)));
                        }
                        assert!(screens(&mut b).swiped.is_some());
                    } else {
                        let x = r.x + r.w - 10.;
                        pen(&mut b, Some((x, y)));
                        pen(&mut b, Some((x, y + r.h * 0.25)));
                        assert!(screens(&mut b).carried.is_some());
                    }
                }
                "sheet" => {
                    b.press(Keys::X);
                    assert!(screens(&mut b).sheet.is_some());
                }
                "type" => {
                    pen(&mut b, Some((25., 76.)));
                    pen(&mut b, None);
                    assert!(!screens(&mut b).keyboard.text.is_empty());
                }
                _ => {}
            }
            let typed = screens(&mut b).keyboard.text.clone();
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            pen(&mut b, None);
            b.run(400);
            let s = screens(&mut b);
            assert_eq!(s.page, where_, "{doing} {case:?}");
            assert_eq!(s.keyboard.text, typed, "{doing} {case:?}");
            assert!(s.carried.is_none() && s.swiped.is_none(), "{doing} {case:?}");
            if doing == "sheet" {
                assert!(s.sheet.is_some(), "{case:?}");
            }
            assert_eq!(queue(&b), order, "{doing} {case:?}");
            assert_eq!(b.p.ui.playing(), !case.stops(), "{doing} {case:?}");
        }
    }
}

#[test]
fn computer_interruptions() {
    use ft_link::Phase::{Connected, Discovery, Receiving};
    use ft_table::pc::{self, port};
    for phase in [Discovery, Connected, Receiving] {
        for &case in CASES {
            let mut b = ready();
            case.start(&mut b);
            let (desk, mut worker) = port::cable();
            {
                let mut state = worker.cable.state.get().unwrap();
                state.phase = phase;
                if phase == Receiving {
                    state.file = "track.au".into();
                    state.done = 1024;
                    state.total = 4096;
                }
            }
            b.view().unwrap().page_under_test = Some(pc::with_desk(desk));
            b.run(500);
            assert_eq!(b.view().unwrap().page_under_test.as_ref().unwrap().may_dim(), phase != Receiving);
            if case.leaves() {
                // The app notifies the cable first. A remote command already waiting must be discarded.
                port::interrupt(matches!(case, Home | HomeShut | Quit));
                assert!(worker.news.put(port::News::Do(Intent::Toggle)).is_ok());
            }
            case.interrupt(&mut b);
            assert_eq!(worker.cable.interrupted().is_some(), case.leaves(), "{phase:?} {case:?}");
            if case == Quit {
                continue;
            }
            assert_eq!(b.loud, !case.stops(), "{phase:?} {case:?}");
            assert_eq!(
                b.view().unwrap().page_under_test.as_ref().unwrap().may_dim(),
                case.leaves() || phase != Receiving,
                "{phase:?} {case:?}"
            );
            put_away(&mut b);
            assert!(worker.cable.interrupted().is_some());
        }
    }
}

#[test]
fn opening_and_saver() {
    use ft_view::{art, View};
    for opening in [true, false] {
        for &case in CASES {
            let mut b = ready();
            b.wish(Intent::Set(Setting::Opening, if opening { 2 } else { 0 }));
            b.wish(Intent::Set(Setting::Dim, 0));
            b.wish(Intent::Set(Setting::Saver, 1));
            let mut front = View::new(Vec::new()).unwrap();
            let mut groups = front.groups().0;
            groups.push(art::SAVERS);
            b.view().unwrap().groups = groups.clone();
            b.view().unwrap().later = 0;
            b.until("pictures", |b| groups.iter().all(|&g| b.shown().ready(g)));
            case.start(&mut b);
            if !opening {
                // The saver counts actual idle time. No need to decode an extra minute of music.
                let mut commands = Vec::new();
                for dt in [16, 60_001, 100, 100, 100, 100, 100, 100, 100, 100, 100, 100, 10_000, 16] {
                    front.frame(b.shown(), &Input { dt, ..Input::default() }, &mut commands);
                }
                assert!(!front.lower() && front.lights());
            }
            b.view().unwrap().front = Some(Box::new(front));
            b.run(100);
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            if opening {
                // 3.23 s through the last picture, 350 ms into the player, two warm-up ticks.
                b.run(3_700);
                let f = b.view().unwrap().front.as_ref().unwrap();
                assert!(!f.groups().0.contains(&art::FACE), "{case:?}");
            } else if !b.view().unwrap().lower() {
                // A wake tap is spent waking, not on play/pause.
                b.press(Keys::A);
            }
            assert!(b.view().unwrap().lower(), "{opening} {case:?}");
            assert_eq!(b.p.ui.playing(), !case.stops(), "{opening} {case:?}");
            assert_eq!(b.loud, !case.stops(), "{opening} {case:?}");
        }
    }
}

#[test]
fn before_the_first_index() {
    for auto in [false, true] {
        for &case in CASES {
            // A song cannot finish while the first library is still arriving here.
            if case.end() {
                continue;
            }
            let mut b =
                Bench::fixture(crate::tests::start::session(auto), Console { lid: true, ..Console::default() }, 32);
            b.p.ui.happened(Plug(true));
            b.until("the first page", |b| b.view().is_some());
            assert!(!b.shown().loaded);
            b.view().unwrap().rest = 16;
            // Confirm the contact without giving the worker a head start.
            b.fake.now.fetch_add(1_100_000, Relaxed);
            b.run(20);
            assert!(!b.shown().loaded);
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            b.until("first index", |b| b.shown().loaded);
            b.run(700);
            assert_eq!(b.shown().rows(Shelf::Queue), 4, "{auto} {case:?}");
            assert_eq!(b.title(), "Song 1-2");
            assert_eq!(b.loud, auto && !case.stops(), "{auto} {case:?}");
        }
    }
}
