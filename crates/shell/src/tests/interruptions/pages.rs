// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[test]
fn drawer_interruptions() {
    use ft_view::toy::*;
    for n in (CASSETTE..=TILT).chain([page::BOOTH]) {
        for &case in CASES {
            let mut b = ready();
            case.start(&mut b);
            let page = if n < 32 { toy(n) } else { ft_table::page(n) }.unwrap();
            b.wish(Intent::Set(Setting::Tilt, 1));
            let v = b.view().unwrap();
            v.groups = vec![page.group()];
            v.later = 0;
            v.page_under_test = Some(page);
            b.tilt = (0.2, -0.35);
            b.run(700);
            match n {
                MUSICBOX | CASSETTE => {
                    b.keys = if n == MUSICBOX { Keys::A } else { Keys::RIGHT };
                    b.run(1_200);
                    b.keys = Keys(0);
                    if case.end() {
                        // Finish the gesture's own seek before positioning the test near the cut.
                        b.run(250);
                    }
                }
                KEYS | PHONE | LYING => {
                    b.press(Keys::A);
                    b.run(1_000);
                    if n == PHONE {
                        pen(&mut b, Some((160., 147.)));
                    }
                }
                CAMERA => {
                    pen(&mut b, Some((170., 65.)));
                    pen(&mut b, None);
                    b.run(800);
                }
                page::BOOTH => b.press(Keys::A),
                _ => {}
            }
            let mic = n == PINWHEEL;
            let camera = matches!(n, CAMERA | page::BOOTH);
            assert_eq!((b.fake.mic.load(Relaxed), b.fake.camera.load(Relaxed)), (mic, camera), "before {n} {case:?}");
            let sensors = b.w.sensors;
            assert_ne!(sensors, 0);
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            assert_eq!((b.fake.mic.load(Relaxed), b.fake.camera.load(Relaxed)), (mic, camera), "{n} {case:?}");
            assert_eq!(b.w.sensors, sensors, "{n} {case:?}");
            assert_eq!(b.p.ui.playing(), !case.stops(), "{n} {case:?}");
            assert_eq!(b.loud, !case.stops(), "{n} {case:?}");
            if n == page::BOOTH {
                b.run(4_000);
                assert_eq!(b.fake.shots.load(Relaxed), u32::from(!case.leaves()), "{case:?}");
            }
            put_away(&mut b);
        }
    }
}

#[test]
fn a_toy_note_cannot_follow_the_headphones_out() {
    use ft_view::art::{GROUPS, MUSICBOX};
    for event in [Plug(false), Lid(true), Away, Asleep] {
        let mut b = ready();
        // The ordinary fixture has tiny clicks. Give the mixer a full second of
        // non-silent samples to distinguish a cut from the end of the sample.
        let mut tone = ft_base::Wr::new();
        tone.bytes(b"FTS1").u16(1).u16(0).u32(32_000).u32(32_000).u32(20);
        for _ in 0..32_000 {
            tone.i16(5000);
        }
        b.fake.rom.put(&format!("/assets/{}.fts", GROUPS[MUSICBOX as usize]), tone.data);
        b.view().unwrap().groups = vec![0, MUSICBOX];
        b.wish(Intent::Set(Setting::Clicks, 2));
        b.run(2_000);
        b.wish(Intent::Sound(MUSICBOX << 8, 1., 0., 1.));
        b.run(150);
        assert!(b.loud);
        b.happens(event);
        assert!(!b.loud, "{event:?}");
        match event {
            Lid(true) => b.happens(Lid(false)),
            Away => b.happens(Back),
            Asleep => b.happens(Awake),
            _ => {}
        }
        b.run(200);
        assert!(!b.loud, "after {event:?}");
        b.press(Keys::A);
        b.wish(Intent::Sound(MUSICBOX << 8, 1., 0., 1.));
        b.run(100);
        assert!(b.loud, "a new touch after {event:?}");
    }
}

#[test]
fn work_in_progress() {
    use ft_drawer::store::{self, Kind};
    use ft_view::toy::Given;
    const TEXT: &str = "small note";
    for n in [page::NOTE, page::DIARY, page::PAINT, page::WORDS] {
        for &case in CASES {
            let mut b = ready();
            let lyrics =
                if case == Last { "/Music/Album 000/03 Song 0-3.lrc" } else { "/Music/Album 000/01 Song 0-1.lrc" };
            if n == page::WORDS {
                b.fake.mem.put(lyrics, b"one\ntwo\nthree\n".to_vec());
            }
            case.start(&mut b);
            b.view().unwrap().page_under_test = ft_table::page(n);
            b.run(1_000);
            match n {
                page::NOTE | page::DIARY => {
                    give(&mut b, Given::Text(TEXT.into()));
                    b.run(50);
                }
                page::PAINT => {
                    for x in 0..=10 {
                        b.view().unwrap().touch = Some((100. + x as f32 * 6., 60. + x as f32 * 3.));
                        b.run(32);
                    }
                }
                _ => b.press(Keys::A),
            }
            // Paint is still under the pen. The stroke commits on lift or hand-in.
            if n != page::PAINT {
                assert!(b.view().unwrap().unsaved(), "before {n} {case:?}");
            }
            case.interrupt(&mut b);
            if case != Quit {
                if n == page::PAINT {
                    pen(&mut b, None);
                }
                assert_eq!(b.loud, !case.stops(), "{n} {case:?}");
            }
            let card = if case == Quit { b.finish() } else { b.leave() };
            if n == page::WORDS {
                let result = String::from_utf8(card.read(lyrics, 4096).unwrap()).unwrap();
                assert!(
                    result.starts_with('[') && result.contains("one") && result.contains("three"),
                    "{case:?} {result}"
                );
                continue;
            }
            let kind = match n {
                page::NOTE => Kind::Memo,
                page::DIARY => Kind::Diary,
                _ => Kind::Paint,
            };
            let rows = store::months(&*card)
                .unwrap()
                .into_iter()
                .flat_map(|mo| store::list(&*card, &mo).unwrap())
                .filter(|r| r.kind == kind)
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), 1, "{n} {case:?} {:?}", card.paths());
            let path = if n == page::DIARY {
                format!("{}/{}", rows[0].place.root(), rows[0].second().unwrap())
            } else {
                rows[0].path()
            };
            let data = card.read(&path, 1 << 20).unwrap();
            if n == page::PAINT {
                let p = ft_drawer::page::read(&data).unwrap();
                let count = p.layers.iter().filter(|&&dot| dot & 0x8000 != 0).count();
                assert!(count > 20, "{case:?} {count} of {}, trail {}", p.layers.len(), p.trail.len());
            } else {
                assert!(data.windows(TEXT.len()).any(|s| s == TEXT.as_bytes()), "{n} {case:?}");
            }
        }
    }
}

fn flipbook() -> Vec<u8> {
    use ft_drawer::flip::{Book, Frame};
    let frames = (0..4)
        .map(|i| {
            let mut bits = vec![0; 12288];
            bits[i] = 1;
            Frame { look: 4, bits }
        })
        .collect();
    let mut data = Vec::new();
    Book { looping: true, speed: 80, frames }
        .write(|p| {
            data.extend_from_slice(p);
            Ok(())
        })
        .unwrap();
    data
}

#[test]
fn books_and_shows() {
    use ft_view::toy::Given;
    let comic = std::fs::read(format!("{}/../../tools/desk/books/cat.cbz", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (n, path, bytes) in [
        (page::BOOK, "/Books/short.txt", b"First page\nSecond line\n".to_vec()),
        (page::BOOK, "/Comics/cat.cbz", comic),
        (page::PHOTOS, "/DCIM/one.png", picture([10, 40, 90])),
        (page::FLIP, "/turn.gif", flipbook()),
    ] {
        for &case in CASES {
            let mut b = ready();
            b.fake.mem.put(path, bytes.clone());
            case.start(&mut b);
            if n == page::PHOTOS {
                b.fake.mem.put("/DCIM/two.png", picture([10, 60, 40]));
                b.wish(Intent::Keep(n, b"song\n".to_vec()));
            }
            b.view().unwrap().page_under_test = ft_table::page(n);
            give(&mut b, Given::File(path.into()));
            b.run(1300);
            if n == page::FLIP {
                b.press(Keys::A);
            }
            let active = |b: &mut Bench| !b.view().unwrap().page_under_test.as_ref().unwrap().may_dim();
            assert!(b.fake.opened.lock().unwrap().iter().any(|s| s == path), "{path} not read");
            assert!(active(&mut b), "before {path} {case:?}");
            case.interrupt(&mut b);
            if case == Quit {
                continue;
            }
            assert!(active(&mut b), "{path} {case:?}");
            assert_eq!(b.loud, !case.stops(), "{path} {case:?}");
            put_away(&mut b);
        }
    }
}

#[test]
fn the_music_box_waits_for_a_new_touch_after_a_stop() {
    use ft_view::{art, toy};
    for (case, held) in [(Pull, false), (Sleep, false), (Pull, true), (Sleep, true), (End, true)] {
        let mut b = ready();
        if case == End {
            case.start(&mut b);
            b.wish(Intent::SleepAfterSong);
        }
        let group = art::MUSICBOX;
        b.fake.rom.put(&format!("/assets/{}.fts", art::GROUPS[group as usize]), sounds(128));
        b.view().unwrap().groups = vec![0, group];
        b.view().unwrap().later = 0;
        b.wish(Intent::Set(Setting::Clicks, 2));
        b.view().unwrap().page_under_test = toy::toy(toy::MUSICBOX);
        b.run(1_000);
        let wind = |b: &mut Bench| {
            b.keys = Keys::UP;
            b.run(1_000);
            b.keys = Keys(0);
            b.run(150);
        };
        if held {
            b.keys = Keys::A;
        } else {
            wind(&mut b);
        }
        let start = b.heard;
        b.run(1_000);
        assert!(b.heard > start, "music box on {case:?} held={held}");
        if case == Pull {
            b.happens(Plug(false));
        } else if case == End {
            b.wish(Intent::Seek(11_500));
            b.run(800);
            assert!(!b.p.ui.playing());
        } else {
            b.wish(Intent::Sleep(Some(1)));
            b.fake.now.fetch_add(60_000_000, Relaxed);
            b.run(20);
        }
        let stopped = b.heard;
        b.run(2_000);
        assert_eq!(b.heard, stopped, "{case:?} held={held}");
        wind(&mut b);
        b.run(1_000);
        assert!(b.heard > stopped, "new input");
    }
}
