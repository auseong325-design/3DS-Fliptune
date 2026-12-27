//! Playing: a whole album, what is written down about it, trouble with files and with the card.
use super::*;
use ft_base::why;
use ft_view::model::{Kind, Note, Playing};
use ft_view::{Setting, Shelf};

pub fn names(b: &Bench, s: Shelf) -> Vec<String> {
    (0..b.shown().rows(s)).map(|i| b.shown().row(s, i).unwrap().name.into()).collect()
}
#[test]
fn an_album_from_beginning_to_end() {
    let mut b = Bench::ready(music(3, 4, 8_000));
    b.wish(Intent::PlayAll(Shelf::Album(2), false));
    let mut heard = Vec::new();
    while b.shown().now().state != Playing::Paused {
        b.run(100);
        if heard.last() != Some(&b.title()) {
            heard.push(b.title());
        }
    }
    assert_eq!(heard, ["Song 2-1", "Song 2-2", "Song 2-3", "Song 2-4", "Song 2-1"], "and the first one is ready again");
    assert!((31_900..=32_100).contains(&b.heard), "{} ms of 32,000", b.heard);
    assert_eq!(names(&b, Shelf::Recent), ["Song 2-4", "Song 2-3", "Song 2-2", "Song 2-1"]);
    // it is still known after the next start
    let mut b = Bench::ready(b.leave());
    b.run(100);
    assert_eq!(names(&b, Shelf::Recent), ["Song 2-4", "Song 2-3", "Song 2-2", "Song 2-1"]);
}
#[test]
fn only_what_was_heard_counts() {
    let mut b = Bench::ready(music(1, 3, 20_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(5_000);
    b.wish(Intent::Seek(18_000));
    b.run(5_000);
    assert_eq!(b.title(), "Song 0-2");
    assert_eq!(b.shown().rows(Shelf::Recent), 0, "seven seconds of twenty");
    b.run(12_000);
    assert_eq!(names(&b, Shelf::Recent), ["Song 0-2"]);
}
#[test]
fn a_file_that_is_no_music() {
    let card = music(1, 4, 10_000);
    let mut b = Bench::ready(card);
    b.run(1_000);
    // the index has seen a good one
    b.fake.mem.put("/Music/Album 000/02 Song 0-2.au", vec![0; 5_000]);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(12_000);
    assert_eq!(b.title(), "Song 0-3");
    assert!(matches!(b.shown().note(), Some(Note::Skipped(name, _)) if name == "Song 0-2"));
    assert!(b.shown().row(Shelf::Songs, 1).unwrap().broken);
    let log = b.trouble();
    assert!(log.contains("cannot play") && !log.contains("Song"), "{log}");
}
#[test]
fn stars_and_marks() {
    let mut b = Bench::ready(music(2, 3, 10_000));
    for i in [4, 1] {
        let Some(ft_view::model::Kind::Song(id)) = b.shown().row(Shelf::Songs, i).map(|r| r.kind) else { panic!() };
        b.wish(Intent::Star(id, true));
        b.wish(Intent::Star(id, true));
    }
    let stars = names(&b, Shelf::Stars);
    assert_eq!(stars, ["Song 1-2", "Song 0-2"]);
    let b = Bench::ready(b.leave());
    assert_eq!(names(&b, Shelf::Stars), stars);
    assert!(b.shown().row(Shelf::Songs, 1).unwrap().starred);
}
#[test]
fn settings_and_queue_stay() {
    let mut b = Bench::ready(music(2, 6, 10_000));
    b.wish(Intent::Set(Setting::Eq, 3));
    b.wish(Intent::Set(Setting::Depth, 77));
    b.wish(Intent::Play(Shelf::Songs, 2));
    b.wish(Intent::Shuffle(true));
    b.wish(Intent::Repeat(2));
    b.run(500);
    let queue = names(&b, Shelf::Queue);
    b.run(4_000);
    assert!(b.fake.written.lock().unwrap().iter().any(|p| p.contains("state")), "two seconds after the last change");
    let mut b = Bench::ready(b.leave());
    b.run(100);
    assert_eq!((b.shown().setting(Setting::Eq), b.shown().setting(Setting::Depth)), (3, 2));
    assert_eq!((b.shown().shuffle(), b.shown().repeat(), names(&b, Shelf::Queue)), (true, 2, queue));
}
/// The card goes away while a song plays.
#[test]
fn the_card_is_pulled_out() {
    let card = music(1, 6, 5_000);
    card.put("/Music/Album 000/02 Song 0-2.au", large(60_000));
    let mut b = Bench::ready(card);
    b.wish(Intent::Play(Shelf::Songs, 1));
    b.run(5_000);
    b.fake.gone.store(true, Relaxed);
    let ms = b.until("silence", |b| !b.loud);
    assert!(ms > 10_000, "everything in hand was played: {ms} ms");
    b.run(3_000);
    let now = b.shown().now();
    assert_eq!((now.state, now.title), (Playing::Paused, "Song 0-2"), "the queue does not run through");
    assert_eq!(now.len_ms, 60_000, "what could not be read still belongs to the song");
    let ms = now.ms;
    assert_eq!(b.shown().note(), Some(Note::CardGone));
    for _ in 0..2 {
        b.wish(Intent::Toggle);
        b.run(3_000);
        assert_eq!((b.loud, b.shown().now().state), (false, Playing::Paused));
        assert_eq!(b.shown().note(), Some(Note::CardGone), "whoever tries again is told again");
    }
    b.fake.gone.store(false, Relaxed);
    b.run(5_000);
    assert!(!b.loud, "not by itself");
    b.wish(Intent::Toggle);
    b.run(1_000);
    assert!(b.loud);
    let now = b.shown().now();
    assert!(now.title == "Song 0-2" && (ms..ms + 5_000).contains(&now.ms), "{} {ms}", now.ms);
}
/// The present song is in hand as a whole, the next one cannot be read.
#[test]
fn the_card_is_pulled_out_between_two_songs() {
    let card = music(1, 6, 8_000);
    for i in 2..=6 {
        card.put(&format!("/Music/Album 000/{i:02} Song 0-{i}.au"), large(30_000));
    }
    let mut b = Bench::ready(card);
    b.fake.stall.store(0, Relaxed);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(300);
    b.fake.gone.store(true, Relaxed);
    b.run(40_000);
    let now = b.shown().now();
    assert_eq!((now.state, now.title), (Playing::Paused, "Song 0-2"), "{} ms heard", b.heard);
    let ms = now.ms;
    b.fake.gone.store(false, Relaxed);
    b.run(5_000);
    let heard = b.heard;
    b.wish(Intent::Toggle);
    b.run(3_000);
    let now = b.shown().now();
    assert!(b.loud && b.heard - heard > 2_000, "{} ms", b.heard - heard);
    assert!(now.title == "Song 0-2" && (ms..ms + 4_000).contains(&now.ms), "{} {ms}", now.ms);
    b.run(30_000);
    assert_eq!(b.title(), "Song 0-3");
}
/// The song that is in hand ends, and what follows it could not be read when it was asked for: it is asked for again.
#[test]
fn the_card_is_out_for_a_moment() {
    let mut b = Bench::ready(music(1, 4, 10_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.fake.gone.store(true, Relaxed);
    b.run(4_000);
    b.fake.gone.store(false, Relaxed);
    b.run(1_000);
    let title = b.title();
    if !b.shown().player.playing() {
        b.wish(Intent::Toggle);
    }
    b.run(12_000);
    assert!(b.loud && title == "Song 0-1", "{title}");
    assert_eq!(b.title(), "Song 0-2");
    assert!(b.shown().broken.is_empty());
}
#[test]
fn equal_loudness_changes_the_song_that_plays() {
    let mut b = Bench::ready(music(1, 3, 20_000));
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(5_000);
    let ms = b.p.ui.engine_now().ms;
    b.wish(Intent::Set(Setting::Level, 1));
    b.run(1_000);
    let now = b.p.ui.engine_now();
    assert!(b.loud && (ms..ms + 1_100).contains(&now.ms), "{ms} {now:?}");
    b.run(16_000);
    assert_eq!(b.title(), "Song 0-2");
    assert_eq!(names(&b, Shelf::Recent).len(), 1, "it is the same song");
}
/// Most files do not say how loud they are. What is heard once is known from then on.
#[test]
fn songs_that_do_not_say_how_loud_they_are() {
    let tone = |level: f32, ms: usize| {
        let mut au = song(ms);
        au[24..].iter_mut().enumerate().for_each(|(i, v)| {
            *v = (libm::sinf(i as f32 * core::f32::consts::TAU / 16.0) * level) as i8 as u8;
        });
        au
    };
    let m = Mem::new();
    m.put("/Music/A/1.au", tone(100.0, 6_000));
    m.put("/Music/A/2.au", tone(20.0, 6_000));
    let mut b = Bench::ready(m);
    // the highest value of each song, played one after the other
    let heard = |b: &mut Bench, level: i32| {
        b.wish(Intent::Set(Setting::Level, level));
        b.wish(Intent::Play(Shelf::Songs, 0));
        let mut peaks = [0i16; 2];
        b.run(1_000);
        for _ in 0..10_800 / 20 {
            b.run(20);
            let n = (b.title() == "2") as usize;
            let ms = b.p.ui.engine_now().ms;
            if (500..5_500).contains(&ms) {
                peaks[n] = peaks[n].max(b.peak);
            }
        }
        peaks.map(|p| p as f32 / 32_768.0)
    };
    let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.05;
    let [a, c] = heard(&mut b, 0);
    assert!(near(a, 0.78) && near(a, c * 5.0), "as they are: {a} {c}");
    assert!(b.shown().loud.iter().all(|l| l.gain().is_none()), "nobody has asked");
    let [a, c] = heard(&mut b, 1);
    assert!(near(a, 0.78 * crate::song::USUAL) && near(a, c * 5.0), "nothing is known yet: {a} {c}");
    let mut b = Bench::ready(b.leave());
    let [a, c] = heard(&mut b, 1);
    assert!(near(a, c) && near(a, 0.135), "a tone of 500 Hz with -18 LUFS: {a} {c}");
    let [a, c] = heard(&mut b, 2);
    assert!(
        near(a, c * 5.0) && (0.135..0.27).contains(&a),
        "songs of one album stay as they are to each other: {a} {c}"
    );
}
#[test]
fn a_slow_card() {
    let mut b = Bench::ready(music(4, 4, 30_000));
    b.wish(Intent::PlayAll(Shelf::Songs, false));
    let mut rng = ft_base::Rng::new(1);
    for i in 0..60 {
        if i % 5 == 0 {
            b.fake.stall.store(4_800_000, Relaxed);
        }
        b.wish(Intent::Set(Setting::Theme, i % 6));
        b.run(1_000 + rng.below(4_000) as u64);
    }
    assert!(b.fake.written.lock().unwrap().len() > 20);
    assert!(!b.trouble().contains("no sound"), "slow is not silent: {}", b.trouble());
}
/// A file that takes longer to decode than to listen to: the fast clock of a New one helps, an old one says what is the matter.
#[test]
fn a_song_that_is_too_heavy() {
    for new in [false, true] {
        let mut b = Bench::with(music(1, 6, 60_000), Console { new, lid: true, ..Console::default() });
        b.fake.heavy.store(1_300_000, Relaxed);
        b.until("the list", |b| b.shown().rows(Shelf::Songs) == 6);
        b.wish(Intent::Play(Shelf::Songs, 1));
        let mut said = 0;
        for _ in 0..50 {
            b.run(1_000);
            said += (b.shown().note() == Some(Note::Heavy)) as u32;
        }
        let gaps = b.trouble().matches("gap").count();
        if new {
            assert!(gaps <= 2 && said == 0 && b.w.fast, "{gaps} {said}");
        } else {
            assert!(gaps > 3 && (1..10).contains(&said), "once, for a moment: {gaps} {said}");
        }
        assert!(!matches!(b.shown().now().state, Playing::Paused));
    }
}
/// What is known to be too much for an old one is said when it begins, once, before anything has skipped.
#[test]
fn much_is_said_before() {
    // DSD128, two seconds
    let blocks = 344u64;
    let mut dsf = b"DSD ".to_vec();
    dsf.extend([28, 28 + 52 + 12 + blocks * 8192, 0].iter().flat_map(|n| n.to_le_bytes()));
    dsf.extend(b"fmt ");
    dsf.extend(52u64.to_le_bytes());
    dsf.extend([1u32, 0, 2, 2, 5_644_800, 1].iter().flat_map(|n| n.to_le_bytes()));
    dsf.extend((blocks * 4096 * 8).to_le_bytes());
    dsf.extend([4096u32, 0].iter().flat_map(|n| n.to_le_bytes()));
    dsf.extend(b"data");
    dsf.extend((12 + blocks * 8192).to_le_bytes());
    dsf.resize(dsf.len() + blocks as usize * 8192, 0x69);
    for new in [false, true] {
        let m = music(1, 2, 60_000);
        m.put("/Music/Album 000/heavy.dsf", dsf.clone());
        let mut b = Bench::with(m, Console { new, lid: true, ..Console::default() });
        b.until("the list", |b| b.shown().rows(Shelf::Songs) == 3);
        let at = (0..3).find(|&i| b.shown().row(Shelf::Songs, i).is_some_and(|r| &*r.name == "heavy")).unwrap();
        b.wish(Intent::Play(Shelf::Songs, at));
        b.until("the song", |b| b.shown().now().state == Playing::Yes);
        b.run(100);
        assert_eq!(b.shown().note() == Some(Note::Much), !new);
        assert!(!b.trouble().contains("gap") && b.w.fast == new);
    }
}
/// What this console cannot play in time is passed over with a word instead of stuttering: DSD in WavPack on an old one, and
/// packed strongly on a New one too.
#[test]
fn too_heavy_is_passed_over() {
    let song = |way| {
        let mut f = Vec::new();
        for n in 0..200u32 {
            f.extend(b"wvpk");
            f.extend((24u32 + 4 + 600).to_le_bytes());
            f.extend([0x10, 4, 0, 0]);
            for v in [200 * 4096, n * 4096, 4096, 1 << 31 | 9 << 23 | 0x1800 | 1, 0] {
                f.extend(v.to_le_bytes());
            }
            f.extend([128 | 14, 44, 1, 0, 3, way]);
            f.resize(f.len() + 598, 0x55);
        }
        f
    };
    for (new, way, plays) in [(false, 1, false), (true, 1, true), (true, 3, false)] {
        let m = music(1, 2, 60_000);
        m.put("/Music/Album 000/heavy.wv", song(way));
        let mut b = Bench::with(m, Console { new, lid: true, ..Console::default() });
        b.until("the list", |b| b.shown().rows(Shelf::Songs) == 3);
        let at = (0..3).find(|&i| b.shown().row(Shelf::Songs, i).is_some_and(|r| &*r.name == "heavy")).unwrap();
        b.wish(Intent::Play(Shelf::Songs, at));
        let mut said = false;
        for _ in 0..30 {
            b.run(100);
            said |= matches!(b.shown().note(), Some(Note::Skipped(_, Error::TooHeavy)));
        }
        assert_eq!(said, !plays, "{new} {way}");
        assert!(b.shown().now().state == Playing::Yes, "it or the next one plays");
        assert!(!b.trouble().contains("gap"));
    }
}
/// Computed music needs half a minute to a place: the listener sees how far it is, and nobody says that something is broken.
#[test]
fn a_long_way() {
    let mut b = Bench::ready(music(1, 6, 60_000));
    b.wish(Intent::Play(Shelf::Songs, 1));
    b.run(3_000);
    b.fake.heavy.store(1, Relaxed); // the bench allows silence
    b.fake.far.store(300, Relaxed);
    b.wish(Intent::Seek(30_000));
    b.run(400);
    assert_eq!((b.shown().now().state, b.shown().way()), (Playing::Loading, None));
    let mut seen = Vec::new();
    for _ in 0..60 {
        b.run(500);
        seen.extend(b.shown().way());
    }
    assert!(seen.len() > 50 && seen.is_sorted() && seen.iter().all(|w| w.1 == Some(30_000)), "{seen:?}");
    assert!(seen[0].0 < 10 && seen.last().unwrap().0 > 90, "{seen:?}");
    b.run(2_000);
    assert_eq!((b.shown().now().state, b.shown().way()), (Playing::Yes, None));
    assert!(!b.trouble().contains("no sound"), "{}", b.trouble());
    // who does not want to wait goes on to the next song
    b.fake.far.store(300, Relaxed);
    b.wish(Intent::Seek(50_000));
    b.run(3_000);
    assert!(b.shown().way().is_some());
    b.fake.far.store(0, Relaxed);
    b.wish(Intent::Next);
    b.run(1_500);
    assert_eq!((b.shown().now().state, b.shown().way()), (Playing::Yes, None));
}
/// A thread that never comes back from its step: the card does not answer, or the decoder goes round for ever.
#[test]
fn nobody_answers() {
    for who in [FEEDER, COOK] {
        let mut b = Bench::on(music(1, 6, 60_000));
        b.until("the list", |b| b.shown().rows(Shelf::Songs) == 6);
        b.wish(Intent::Play(Shelf::Songs, 1));
        b.run(6_000);
        assert_eq!(b.shown().now().state, Playing::Yes);
        b.until[who] = u64::MAX - 1;
        b.wish(Intent::Next);
        let mut said = [0; 60];
        for s in &mut said {
            b.run(1_000);
            *s = (b.shown().note() == Some(Note::Silent)) as u32;
        }
        assert_eq!(said[..10], [0; 10], "a card may take five seconds");
        assert_eq!(said.iter().sum::<u32>(), 2, "and once more after half a minute: {said:?}");
        b.wish(Intent::Toggle);
        b.run(60_000);
        assert_eq!(b.shown().note(), None, "who has paused it expects no sound");
    }
}
/// The screens go dark after a minute, and nobody takes the lines away that wait for them.
#[test]
fn nobody_answers_in_the_dark() {
    for who in [FEEDER, COOK] {
        let mut b = Bench::on(music(1, 6, 60_000));
        b.until("the list", |b| b.shown().rows(Shelf::Songs) == 6);
        b.wish(Intent::Play(Shelf::Songs, 1));
        b.run(6_000);
        b.fake.heavy.store(1, Relaxed); // the bench allows a gap
        b.view().unwrap().lights = false;
        b.until[who] = u64::MAX - 1;
        b.run(200_000);
        let waits = |b: &Bench| b.shown().notes.borrow().iter().cloned().collect::<Vec<_>>();
        assert_eq!(waits(&b), [Note::Silent], "once is enough for whoever looks again");
        b.until[who] = 0;
        b.run(3_000);
        assert!(b.loud);
        assert_eq!(waits(&b), [], "and it is wrong as soon as something is heard");
    }
}
/// A side of a tape stops at its end, whatever repeats otherwise, and it is counted for the month where that is switched on.
#[test]
fn a_side_of_a_tape() {
    let mut b = Bench::ready(music(2, 3, 8_000));
    let id = |b: &Bench, i| match b.shown().row(Shelf::Songs, i).unwrap().kind {
        ft_view::model::Kind::Song(id) => id,
        _ => panic!(),
    };
    let side = vec![id(&b, 4), id(&b, 0)];
    let (file, part) = b.shown().file_of(side[1]);
    assert_eq!((b.shown().song_of(&file, "/", None), part), (Some(side[1]), None));
    assert_eq!(b.shown().song_of(&format!("..{file}"), "/3ds", None), Some(side[1]));
    b.wish(Intent::Repeat(1));
    b.wish(Intent::Shuffle(true));
    b.wish(Intent::Keep(ft_table::page::CHART, vec![1]));
    b.wish(Intent::PlaySide(side, 0));
    b.run(20_000);
    assert_eq!((b.shown().now().state, b.shown().repeat()), (Playing::Paused, 1));
    let file = |p: &String| p.starts_with("/3ds/Fliptune/Drawer/Heard/");
    let path = b.fake.mem.paths().into_iter().find(file).unwrap();
    let text = String::from_utf8(b.fake.mem.read(&path, 9_999).unwrap()).unwrap();
    let mut names: Vec<_> = text.lines().filter_map(|l| l.split('\t').nth(6)).collect();
    names.sort();
    assert_eq!(names, ["Song 0-1", "Song 1-2"]);
}
/// Who chooses a song that cannot be played hears why, and what plays goes on.
#[test]
fn why_not() {
    let archive =
        |name: &str| std::fs::read(format!("{}/../pack/tests/archives/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let m = music(1, 2, 20_000);
    m.put("/Music/Locked.7z", archive("locked.7z"));
    m.put("/Music/Rare.7z", archive("ppmd.7z"));
    let mut b = Bench::ready(m);
    b.whole();
    assert_eq!(b.shown().title(Shelf::Songs).2, 40_000, "what cannot be played has no length that is missing");
    let of = |known: usize| crate::model::together((0..20).map(|i| Some(if i < known { 1_000 } else { 0 })));
    assert_eq!((of(18), of(17), of(0)), (18_000, 0, 0));
    let id = |b: &Bench, path: &str| b.shown().lib.by_path(path).unwrap();
    let song = id(&b, "/Music/Album 000/01 Song 0-1.au");
    let at = (0..4).find(|&i| b.shown().row(Shelf::Songs, i).is_some_and(|r| r.kind == Kind::Song(song))).unwrap();
    b.wish(Intent::Play(Shelf::Songs, at));
    b.run(1_000);
    for (name, why) in [("Locked", why::LOCKED), ("Rare", why::RARE)] {
        let id = id(&b, &format!("/Music/{name}.7z"));
        assert!(b.shown().lib.is_broken(id));
        b.wish(Intent::Why(id));
        b.run(500);
        assert_eq!(b.shown().note(), Some(Note::Skipped(name.into(), Error::Unsupported(why))));
    }
    assert_eq!((b.shown().now().state, b.shown().now().id), (Playing::Yes, song));
}

#[test]
fn unavailable_sound_is_named_at_its_turn() {
    if ft_media::ALL_CODECS {
        return;
    }
    let mut b = Bench::ready(music(1, 4, 10_000));
    b.run(1_000);
    // The cached names stay the same. On the next open the file contains WMA Pro or Lossless.
    let pro = include_bytes!("../../../../codec/clips/tone-pro.wma");
    let at = pro.windows(4).position(|w| w == 0xf8699e40u32.to_le_bytes()).unwrap() + 54;
    assert_eq!(&pro[at..at + 2], &[0x62, 1]);
    for (i, tag) in [(2, 0x62), (3, 0x63)] {
        let mut file = pro.to_vec();
        file[at] = tag;
        b.fake.mem.put(&format!("/Music/Album 000/0{i} Song 0-{i}.au"), file);
    }
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("both unsupported tracks read", |b| b.shown().row(Shelf::Songs, 2).unwrap().broken);
    assert_eq!(b.title(), "Song 0-1");
    assert_eq!(b.shown().note(), None);
    b.until("the next playable song", |b| b.title() == "Song 0-4");
    for expected in ["Song 0-2", "Song 0-3"] {
        assert!(matches!(b.shown().note(), Some(Note::Skipped(name, Error::Unsupported(_))) if name == expected));
    }
    assert_eq!(b.shown().note(), None);
}

#[test]
fn a_failed_follower_is_named_only_at_its_turn() {
    for leave in [false, true] {
        let mut b = Bench::ready(music(1, 5, 10_000));
        b.run(1000);
        for i in [2, 3] {
            b.fake.mem.put(&format!("/Music/Album 000/0{i} Song 0-{i}.au"), vec![0; 5_000]);
        }
        b.wish(Intent::Play(Shelf::Songs, 0));
        b.until("bad tracks already read", |b| b.shown().row(Shelf::Songs, 2).unwrap().broken);
        assert_eq!(b.title(), "Song 0-1");
        assert_eq!(b.shown().note(), None);
        if leave {
            b.wish(Intent::Play(Shelf::Songs, 4));
            b.run(11_000);
            assert_eq!(b.shown().note(), None);
        } else {
            b.until("the fourth song", |b| b.title() == "Song 0-4");
            for expected in ["Song 0-2", "Song 0-3"] {
                assert!(matches!(b.shown().note(), Some(Note::Skipped(name, _)) if name == expected));
            }
            assert_eq!(b.shown().note(), None);
        }
    }
}

#[test]
fn an_unplayable_last_song_waits_for_the_end_even_when_paused() {
    let mut b = Bench::ready(music(1, 2, 10_000));
    b.run(1000);
    b.fake.mem.put("/Music/Album 000/02 Song 0-2.au", vec![0; 5_000]);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("bad last song", |b| b.shown().row(Shelf::Songs, 1).unwrap().broken);
    b.wish(Intent::Toggle);
    b.run(12_000);
    assert_eq!(b.shown().note(), None);
    b.wish(Intent::Toggle);
    b.run(11_000);
    assert!(matches!(b.shown().note(), Some(Note::Skipped(name, _)) if name == "Song 0-2"));
}
