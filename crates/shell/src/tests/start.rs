use super::*;
use crate::model::LAST;
use ft_draw::Font;
use ft_view::model::Playing;
use ft_view::{Setting, Shelf};

#[test]
fn nothing_at_all() {
    let mut b = Bench::ready(Mem::new());
    let state = b.fake.asked.lock().unwrap().iter().filter(|p| p.contains("state")).count();
    assert_eq!(state, 2, "what is not there is looked for once");
    b.run(10_000);
    assert_eq!(b.shown().now().state, Playing::Nothing);
    assert_eq!((b.shown().rows(Shelf::Songs), b.shown().rows(Shelf::Queue)), (0, 0));
    for i in [Intent::Toggle, Intent::Next, Intent::Prev, Intent::PlayAll(Shelf::Songs, true), Intent::ClearQueue] {
        b.wish(i);
    }
    b.run(1_000);
    assert_eq!((b.heard, b.w.may_sleep, b.shown().status().scan), (0, true, None));
    assert_eq!(b.w.rest, 1_000, "the view wants to be asked again after a second");
}
#[test]
fn the_first_time_with_music() {
    let mut b = Bench::ready(music(3, 4, 10_000));
    assert_eq!(b.shown().rows(Shelf::Songs), 12);
    assert_eq!(b.shown().now().state, Playing::Nothing);
    b.wish(Intent::Play(Shelf::Album(1), 2));
    let ms = b.until("sound", |b| b.loud);
    assert!(ms < 500, "{ms} ms");
    assert_eq!((b.title().as_str(), b.shown().now().format), ("Song 1-3", "AU 8/8"));
    b.run(12_000);
    assert_eq!(b.title(), "Song 1-4");
    // the index is on the card
    assert!(b.fake.mem.size("/3ds/Fliptune/library.ftl").is_ok());
}
#[test]
fn names_come_before_pages_that_nobody_sees_yet() {
    let mut b = Bench::on(session(false));
    b.until("library", |b| b.shown().loaded);
    assert_eq!(b.shown().rows(Shelf::Songs), 12);
    let there = b.groups.len();
    b.run(5_000);
    assert_eq!((there, b.groups.len()), (1, 2));
}
/// A card with a session that ended in the middle of the second song of an album
pub(super) fn session(auto: bool) -> Arc<Mem> {
    let mut b = Bench::ready(music(3, 4, 30_000));
    b.wish(Intent::Set(Setting::AutoPlay, auto as i32));
    b.wish(Intent::Set(Setting::Theme, 2));
    b.wish(Intent::Play(Shelf::Album(1), 1));
    b.run(12_000);
    b.view().unwrap().place = vec![1, 2, 3];
    b.leave()
}
#[test]
fn saving_the_queue_during_start_waits_for_the_real_songs() {
    let mut b = Bench::on(session(false));
    b.until("view", |b| b.view().is_some());
    assert!(!b.shown().loaded);
    assert_eq!(b.shown().rows(Shelf::Queue), 1);
    b.wish(Intent::NewList("early".into(), true));
    b.until("queue saved", |b| b.shown().saved_queue() != 0);
    let mut b = Bench::ready(b.leave());
    b.until("lists", |b| b.shown().listed);
    assert_eq!(b.shown().rows(Shelf::List(0)), 4);
    assert_eq!(super::play::names(&b, Shelf::List(0)), super::play::names(&b, Shelf::Queue));
}
#[test]
fn play_all_during_start_waits_for_the_real_songs() {
    let mut b = Bench::on(session(false));
    b.until("view", |b| b.view().is_some());
    assert!(!b.shown().loaded);
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    b.until("library", |b| b.shown().loaded);
    b.run(500);
    assert_eq!(b.shown().rows(Shelf::Queue), 12);
    assert_eq!(b.title(), "Song 0-1");
    assert!(b.loud);
}
#[test]
fn the_first_index_preserves_the_plug_and_the_sleep_timer() {
    for pull in [true, false] {
        let mut b = Bench::on(music(3, 4, 30_000));
        b.p.ui.happened(Happened::Plug(true));
        b.until("view", |b| b.view().is_some());
        // Establish contact before the worker gets a chance to finish the index.
        b.fake.now.fetch_add(1_100_000, Relaxed);
        b.run(20);
        b.wish(Intent::Sleep(Some(1)));
        b.wish(Intent::PlayAll(Shelf::Songs, false));
        assert!(!b.shown().loaded);
        b.until("library", |b| b.shown().loaded);
        b.run(400);
        assert!(b.loud);
        if pull {
            b.happens(Happened::Plug(false));
        } else {
            b.fake.now.fetch_add(60_000_000, Relaxed);
            b.run(700);
        }
        assert!(!b.loud && !b.p.ui.playing(), "pull={pull}");
    }
}
#[test]
fn the_first_index_keeps_the_owners_choice_to_play_on_speakers() {
    let mut b = Bench::on(music(3, 4, 30_000));
    b.p.ui.happened(Happened::Plug(true));
    b.until("view", |b| b.view().is_some());
    b.fake.now.fetch_add(1_100_000, Relaxed);
    b.wish(Intent::Set(Setting::PauseOnUnplug, 0));
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    assert!(!b.shown().loaded);
    b.happens(Happened::Plug(false));
    b.until("library", |b| b.shown().loaded);
    b.run(500);
    assert!(!b.w.pause_on_unplug && b.loud);
    b.happens(Happened::Plug(true));
    b.run(1_100);
    b.happens(Happened::Plug(false));
    assert!(b.loud && b.p.ui.playing());
}
#[test]
fn sleep_cancels_a_play_all_waiting_for_the_first_index() {
    let mut b = Bench::on(session(false));
    b.until("view", |b| b.view().is_some());
    b.wish(Intent::Sleep(Some(1)));
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    assert!(!b.shown().loaded);
    b.fake.now.fetch_add(60_000_000, Relaxed);
    b.until("library", |b| b.shown().loaded);
    b.run(500);
    assert!(!b.loud && !b.p.ui.playing());
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    b.run(500);
    assert!(b.loud);
}
#[test]
fn back_or_a_new_choice_cancels_an_early_play_all() {
    for choice in [None, Some(Intent::Toggle), Some(Intent::Next)] {
        let mut b = Bench::on(session(false));
        b.until("view", |b| b.view().is_some());
        b.wish(Intent::PlayAll(Shelf::Songs, false));
        assert!(!b.shown().loaded);
        match choice.clone() {
            Some(intent) => b.wish(intent),
            None => b.press(Keys::B),
        }
        b.until("library", |b| b.shown().loaded);
        b.run(500);
        assert_eq!(b.shown().rows(Shelf::Queue), 4);
        assert_eq!(b.title(), if choice == Some(Intent::Next) { "Song 1-3" } else { "Song 1-2" });
        if choice.is_none() {
            assert_eq!(b.heard, 0);
        }
    }
}
#[test]
fn the_song_is_there_before_the_library() {
    let mut b = Bench::on(session(false));
    b.run(20);
    assert!(!b.shown().loaded && b.w.lights && b.w.lower, "dark screens for a moment would look like a fault");
    let now = b.shown().now();
    assert_eq!((now.id, now.title, now.album_name, now.format), (LAST, "Song 1-2", "Album 001", "AU 8/8"));
    assert_eq!((now.state, now.len_ms), (Playing::Paused, 30_000));
    assert!((11_000..13_000).contains(&now.ms), "{}", now.ms);
    assert_eq!(b.shown().setting(Setting::Theme), 2);
    assert_eq!(b.shown().row(Shelf::Queue, 0).unwrap().name, "Song 1-2");
    b.until("view", |b| b.view().is_some());
    b.until("library", |b| b.shown().loaded);
    assert_eq!(b.shown().rows(Shelf::Queue), 4);
    assert_eq!(b.view().unwrap().place, [1, 2, 3]);
    assert_eq!(b.heard, 0, "it does not start by itself");
    b.wish(Intent::Toggle);
    assert!(b.until("sound", |b| b.loud) < 100, "it was loaded already");
    b.wish(Intent::Next);
    b.run(500);
    assert_eq!(b.title(), "Song 1-3");
}
/// One that is no whole shelf any more is put together by the worker, any other one by the main thread.
#[test]
fn every_kind_of_queue_comes_back() {
    for (append, push) in [(false, false), (false, true), (true, false), (true, true)] {
        let mut b = Bench::ready(session(false));
        let other = b.shown().lib.songs()[9];
        if append {
            b.wish(Intent::Append(Shelf::Songs, 9));
        }
        if push {
            b.wish(Intent::Push(other, true));
            b.wish(Intent::Next);
        }
        let queue = |b: &Bench| {
            let rows = 0..b.shown().rows(Shelf::Queue);
            (b.title(), rows.map(|i| b.shown().row(Shelf::Queue, i).unwrap().name.to_string()).collect::<Vec<_>>())
        };
        b.run(3_000);
        let before = queue(&b);
        assert_eq!(before.1.len(), 4 + append as usize + push as usize);
        let b = Bench::ready(b.leave());
        assert_eq!(queue(&b), before);
    }
}
/// The page of the library said for more than a second of every start that there is no music on the card, because pictures for
/// the drawer were read before the index.
#[test]
fn what_is_seen_then_the_library_then_the_rest() {
    let mut b = Bench::on(session(false));
    b.until("the first pictures", |b| b.groups == [0]);
    let coming = |b: &Bench| b.shown().status().scan == Some((0, 0));
    assert!(coming(&b) && !b.shown().loaded);
    b.until("library", |b| b.shown().loaded || !coming(b));
    assert!(b.shown().loaded && !coming(&b) && b.groups == [0]);
    b.until("the others", |b| b.groups == [0, 1]);
}
/// The index is damaged, or of another version: the card is read anew, and everything comes back all the same.
#[test]
fn without_the_index() {
    let mut b = Bench::ready(music(200, 1, 30_000));
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    b.wish(Intent::Star(150, true));
    let last = b.shown().rows(Shelf::Queue) - 1;
    b.wish(Intent::Play(Shelf::Queue, last));
    b.run(12_000);
    let (title, star) = (b.title(), String::from(b.shown().row(Shelf::Stars, 0).unwrap().name));
    let card = b.leave();
    card.put("/3ds/Fliptune/library.ftl", b"nothing".to_vec());
    let mut b = Bench::on(card);
    b.run(20);
    assert_eq!(b.title(), title);
    b.whole();
    assert_eq!((b.title(), b.shown().rows(Shelf::Queue)), (title, 200));
    assert!((11_000..13_000).contains(&b.shown().now().ms), "{}", b.shown().now().ms);
    assert_eq!(b.shown().row(Shelf::Stars, 0).unwrap().name, star);
}
/// A record in one file: the second song of it is the one that comes back.
#[test]
fn a_part_of_a_file() {
    let card = music(1, 1, 5_000);
    card.put("/Music/Record/whole.au", song(60_000));
    let sheet =
        (1..4).map(|i| format!("TRACK {i:02} AUDIO\n TITLE \"Part {i}\"\n INDEX 01 00:{:02}:00\n", i * 20 - 20));
    let sheet = String::from("FILE \"whole.au\" WAVE\n") + &sheet.collect::<String>();
    card.put("/Music/Record/whole.cue", sheet.into_bytes());
    card.put("/Music/Record/whole.lrc", b"[00:01.00]one\n".to_vec());
    let mut b = Bench::ready(card);
    b.run(3_000);
    assert_eq!(b.shown().rows(Shelf::Songs), 4);
    b.wish(Intent::Play(Shelf::Songs, 1));
    b.run(8_000);
    assert_eq!((b.title().as_str(), b.shown().now().len_ms, b.shown().lyrics()), ("Part 2", 20_000, None));
    let mut b = Bench::on(b.leave());
    b.run(20);
    let now = b.shown().now();
    assert_eq!((now.id, now.title, now.len_ms, now.ms / 1_000), (LAST, "Part 2", 20_000, 7));
    b.until("library", |b| b.shown().loaded);
    b.wish(Intent::Toggle);
    b.run(5_000);
    let now = b.shown().now();
    assert_eq!((now.title, now.ms / 1_000), ("Part 2", 12));
    let heard = b.heard;
    b.run(10_000);
    assert_eq!((b.title().as_str(), b.heard - heard), ("Part 3", 10_000), "without a gap");
}
#[test]
fn plays_by_itself_if_the_owner_wants_it() {
    let mut b = Bench::on(session(true));
    let ms = b.until("sound", |b| b.loud);
    assert!(ms < 500, "{ms} ms");
    let ms = ms + b.until("view", |b| b.view().is_some());
    assert!(ms < 500, "{ms} ms until the fonts were there");
    b.until("pen", |b| b.view().unwrap().fonts == 5);
    assert!(b.shown().ready(0) && b.shown().loaded, "first what the first pictures need");
    b.until("library", |b| b.shown().loaded);
    b.run(25_000);
    assert_eq!(b.title(), "Song 1-3", "on it goes, without a stop");
    let gone = b.leave();
    assert!(gone.size("/3ds/Fliptune/playing").is_err());
}
#[test]
fn not_after_a_bad_end() {
    let card = session(true);
    let mut b = Bench::on(card.clone());
    b.run(15_000);
    assert!(b.heard > 10_000);
    drop(b);
    assert!(card.size("/3ds/Fliptune/playing").is_ok());
    let mut b = Bench::on(card);
    b.run(5_000);
    assert_eq!((b.heard, b.shown().now().state), (0, Playing::Paused));
    // leaving puts it right
    let mut b = Bench::on(b.leave());
    b.run(5_000);
    assert!(b.heard > 3_000);
}
#[test]
fn what_was_wished_before_the_library_came() {
    let mut b = Bench::on(session(false));
    b.until("view", |b| b.view().is_some());
    assert!(!b.shown().loaded, "too fast for this test");
    b.wish(Intent::Star(LAST, true));
    b.wish(Intent::Repeat(1));
    b.wish(Intent::Next);
    b.until("library", |b| b.shown().loaded);
    assert_eq!((b.title().as_str(), b.shown().repeat()), ("Song 1-3", 1));
    assert_eq!(b.shown().row(Shelf::Stars, 0).unwrap().name, "Song 1-2");
}
#[test]
fn a_damaged_state() {
    let card = session(true);
    let mut rng = ft_base::Rng::new(5);
    for i in 0..40 {
        for file in ["/3ds/Fliptune/state.a", "/3ds/Fliptune/state.b"] {
            let Ok(mut d) = card.read(file, 1 << 20) else { continue };
            if d.is_empty() {
                continue;
            }
            match i % 4 {
                0 => d.truncate(rng.below(d.len() as u32 + 1) as usize),
                _ => (0..4).for_each(|_| {
                    let n = d.len() as u32;
                    d[rng.below(n) as usize] = rng.next() as u8
                }),
            }
            card.put(file, d);
        }
        let mut b = Bench::on(card.clone());
        b.until("library", |b| b.shown().loaded);
        b.run(200);
        assert_eq!(b.shown().rows(Shelf::Songs), 12);
    }
}
#[test]
fn the_song_is_gone() {
    for auto in [false, true] {
        let card = session(auto);
        card.remove("/Music/Album 001/02 Song 1-2.au").unwrap();
        let mut b = Bench::on(card);
        // the index still knows it, the scan finds out
        b.until("scan", |b| b.shown().loaded && b.shown().rows(Shelf::Songs) == 11);
        b.run(500);
        assert_eq!(b.shown().rows(Shelf::Queue), 3);
        assert_eq!(b.title(), "Song 1-3");
        assert_eq!(b.loud, auto);
    }
}
#[test]
fn a_look_at_the_card_that_finds_nothing_says_nothing() {
    let mut b = Bench::on(session(false));
    b.until("library", |b| b.shown().loaded);
    let stamp = b.shown().stamp();
    b.fake.written.lock().unwrap().clear();
    for _ in 0..300 {
        b.run(50);
        assert_eq!((b.shown().status().scan, b.shown().note()), (None, None));
    }
    assert!(b.shown().stamp() - stamp < 20);
    assert_eq!(b.fake.written.lock().unwrap().iter().filter(|p| p.contains("library")).count(), 0);
}
/// A name has letters that are not in memory: just their part of the file is read, once, and what cannot be read is said so.
#[test]
fn letters_of_other_scripts() {
    let mut b = Bench::on(session(true));
    b.until("the heads", |b| b.view().is_some_and(|v| v.more.len() == 3));
    b.until("music", |b| b.loud);
    let need = |font, block, at| ft_draw::Need { font, block, at, len: 700 };
    let (good, bad) = (need(Font::Body, 3, 7_000), need(Font::Title, 1, 19_900));
    b.view().unwrap().missing = vec![good, bad];
    let ms = b.until("the letters", |b| b.view().unwrap().found.len() == 1);
    assert!(ms < 500, "{ms} ms");
    b.until("the others", |b| b.view().unwrap().found.len() == 2);
    b.run(5_000);
    let found = &b.view().unwrap().found;
    assert_eq!((found[0].0, found[0].1.len(), found[0].1[0]), (good, 700, (7_000 / 7) as u8));
    assert_eq!((found[1].0, found[1].1.len(), found.len()), (bad, 0, 2));
    assert!(b.shown().player.playing());
    // the card was out: when it is back, they are read after all
    b.fake.rom.put("/fonts/more-title.ftf", vec![7; 30_000]);
    b.fake.gone.store(true, Relaxed);
    b.until("no card", |b| b.shown().note() == Some(ft_view::model::Note::CardGone));
    assert_eq!(b.view().unwrap().found[1].1.len(), 0);
    b.fake.gone.store(false, Relaxed);
    b.until("the letters after all", |b| b.view().unwrap().found.get(1).is_some_and(|f| f.1.len() == 700));
    let book = need(Font::BodyTwice, 9, 27_000);
    let mut bytes = vec![0; 30_000];
    bytes[27_000..27_700].fill(13);
    b.fake.rom.put("/fonts/batang.ftf", bytes);
    b.view().unwrap().missing = vec![book];
    b.until("a block of reading letters", |b| b.view().unwrap().found.iter().any(|(n, _)| *n == book));
    let found = &b.view().unwrap().found;
    assert_eq!(found.iter().find(|(n, _)| *n == book).unwrap().1, vec![13; 700]);
}

#[test]
fn codec_change_preserves_the_card() {
    use super::play::names;
    use ft_base::slots::Slots;
    use ft_library::Marks;
    const INDEX: &str = "/3ds/Fliptune/library.ftl";
    const FIRST: &str = "/Music/Album 001/01 Song 1-1.au";
    const OTHER: &str = "/Music/Album 001/Extra.ec3";
    const DRAWER: &str = "/3ds/Fliptune/Drawer/Todo.txt";
    const LIST: &str = "/3ds/Fliptune/lists/Set.m3u8";
    const SCAN: &str = "/Music/Album 000/03 Song 0-3.au";
    let book = || Slots::new("/3ds/Fliptune/book-0000000000000001", u32::from_le_bytes(*b"FTB1"), 80);
    let mut bookmark = [0; 80];
    bookmark[4] = 91;
    bookmark[12] = 70;
    bookmark[72] = 1;
    let make = || {
        let m = music(2, 3, 30_000);
        let mut frame = [0; 128];
        frame[..6].copy_from_slice(&[11, 119, 0, 63, 0x34, 128]);
        m.put(OTHER, frame.repeat(500));
        m.put(DRAWER, "Some writing");
        book().save(&m, &bookmark).unwrap();
        let mut b = Bench::ready(m);
        b.until("lists", |b| b.shown().listed);
        let ids = [FIRST, OTHER, "/Music/Album 001/02 Song 1-2.au"].map(|p| b.shown().lib.by_path(p).unwrap());
        b.wish(Intent::Set(Setting::Theme, 2));
        for id in &ids[..2] {
            b.wish(Intent::Star(*id, true));
        }
        b.wish(Intent::PlaySide(ids.to_vec(), 0));
        b.wish(Intent::NewList("Set".into(), true));
        b.run(18_000);
        assert_eq!(b.title(), "Song 1-1");
        b.leave()
    };
    let magic = if ft_media::ALL_CODECS {
        b"FTL1"
    } else if ft_media::EXTENDED_AUDIO {
        b"FTLA"
    } else {
        b"FTLF"
    };
    // A valid footer of the opposite edition. Reopening our own footer must skip the second scan.
    let m = make();
    let mut index = m.read(INDEX, 1 << 20).unwrap();
    let at = index.windows(4).rposition(|w| w == magic).unwrap();
    index[at + 3] = if magic == b"FTL1" { b'A' } else { b'1' };
    let n = index.len() - 4;
    let sum = ft_base::crc32(0, &index[at..n]);
    index[n..].copy_from_slice(&sum.to_le_bytes());
    m.put(INDEX, index);
    let list = m.read(LIST, 4096).unwrap();
    let mut m = m;
    for scans in [1, 0] {
        let mut b = Bench::ready(m.clone());
        b.until("library and lists", |b| b.shown().listed && b.shown().status().scan.is_none());
        b.run(5_000);
        assert!(!b.trouble().contains("index:"), "{}", b.trouble());
        let opened = b.fake.opened.lock().unwrap();
        assert_eq!(opened.iter().filter(|p| *p == SCAN).count(), scans);
        drop(opened);
        assert_eq!(b.shown().setting(Setting::Theme), 2);
        assert_eq!(b.title(), "Song 1-1");
        assert!((17_000..19_000).contains(&b.shown().now().ms), "{}", b.shown().now().ms);
        assert!(b.shown().now().cover);
        assert_eq!(Marks::load(&*m).times(ft_library::mark(FIRST)), 1);
        let id = b.shown().lib.by_path(OTHER).expect("unavailable song");
        assert_eq!(b.shown().lib.is_broken(id), !ft_media::ALL_CODECS);
        assert_eq!(b.shown().rows(Shelf::Stars), 2);
        for shelf in [Shelf::Queue, Shelf::List(0)] {
            assert_eq!(names(&b, shelf), ["Song 1-1", "Extra", "Song 1-2"]);
            assert_eq!(b.shown().row(shelf, 1).unwrap().broken, !ft_media::ALL_CODECS);
        }
        m = b.leave();
        assert!(m.read(INDEX, 1 << 20).unwrap().windows(4).any(|w| w == magic));
        assert_eq!(m.read(LIST, 4096).unwrap(), list);
        assert_eq!(book().load(&*m).unwrap(), bookmark);
        assert_eq!(m.read(DRAWER, 128).unwrap(), b"Some writing");
    }
}

#[test]
fn a_paused_song_missing_its_decoder_stays_put() {
    if ft_media::ALL_CODECS {
        return;
    }
    let m = music(1, 3, 30_000);
    // The stand-in decoder understands only PCM. Keep the address and change the stream it sees.
    let last = "/Music/Album 000/01 Song 0-1.au";
    let mut b = Bench::ready(m);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(12_000);
    let m = b.leave();
    let mut frame = [0; 128];
    frame[..6].copy_from_slice(&[11, 119, 0, 63, 0x34, 128]);
    m.put(last, frame.repeat(1000));
    m.remove("/3ds/Fliptune/library.ftl").unwrap();
    let mut b = Bench::ready(m);
    b.run(6000);
    assert_eq!(b.title(), "Song 0-1");
    assert!((11_000..13_000).contains(&b.shown().now().ms));
    assert_eq!(b.shown().note(), None);
    let m = b.leave();
    // A second copy for the case where the listener actually presses Play.
    let copy = Mem::new();
    for p in m.paths() {
        copy.put(&p, m.read(&p, 1 << 20).unwrap());
    }
    let mut b = Bench::ready(copy);
    b.run(1000);
    b.wish(Intent::Toggle);
    b.run(2000);
    assert_eq!(b.title(), "Song 0-2");
    assert!(b.loud);
    assert!(
        matches!(b.shown().note(), Some(ft_view::model::Note::Skipped(name, Error::Unsupported(_))) if name == "Song 0-1")
    );
    drop(b);
    m.put(last, song(30_000));
    m.remove("/3ds/Fliptune/library.ftl").unwrap();
    let mut b = Bench::ready(m);
    b.run(6000);
    assert_eq!(b.title(), "Song 0-1");
    assert!((11_000..13_000).contains(&b.shown().now().ms));
}
