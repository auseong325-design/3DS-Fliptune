// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::{Hands, TODAY};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use ft_base::{files::Mem, Date, Moody, Rng};
use ft_view::{
    demo::Demo,
    work::{Bench, Go},
};

fn chart() -> Chart {
    Chart {
        hand: Hand::default(),
        bar: Bar::default(),
        press: Press::default(),
        noise: Noise::default(),
        small: Small::new(0),
        names: None,
        months: Vec::new(),
        names_failed: false,
        now: Month::default(),
        old: None,
        slide: 0.0,
        load: None,
        chosen: None,
        tick: 0.0,
        again: None,
        want: None,
        begun: false,
        back: false,
    }
}
fn on(card: &dyn Files) -> Hands<Chart> {
    let mut h = Hands::new(chart());
    h.wait(card, 500);
    h
}
/// Songs of the demo in a month, the first one most often
fn listen(card: &dyn Files, (year, month): When, songs: core::ops::Range<u32>) {
    let d = Demo::new();
    for id in songs.clone() {
        let (i, path) = (d.info(id), d.file_of(id).0);
        for t in 0..songs.end - id {
            let when = Date { year, month, day: 1 + t as u8 % 28, ..TODAY };
            heard(card, &Heard::new(&path, i.title, i.artist, i.ms / 1000, 0, when), when).unwrap();
        }
    }
}
#[test]
fn what_counts() {
    assert!(counts(30_000, 200_000) && !counts(29_999, 200_000));
    assert!(counts(10_000, 20_000) && !counts(9_999, 20_000) && !counts(0, 0));
    let (mut d, card) = (Demo::new(), Mem::new());
    let mut out = vec![];
    count(&d, 3, &mut out);
    assert!(out.is_empty(), "nobody has switched it on");
    d.kept.push((page::CHART, vec![ON]));
    count(&d, 3, &mut out);
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    let b = Bench::new(&card, (true, true), TODAY, 0, false);
    while !matches!(w.step(&b), Go::Over) {}
    let all = heard::month(&card, 2026, 12).unwrap();
    assert_eq!((all.len(), all[0].count, &all[0].title[..]), (1, 1, d.info(3).title));
}
#[test]
fn from_month_to_month() {
    let card = Mem::new();
    listen(&card, (2025, 11), 0..3);
    listen(&card, (2026, 10), 5..11);
    let mut h = on(&card);
    // the month that runs has nothing yet, and stands there all the same
    assert_eq!((h.page.months.len(), h.page.now.when, h.page.now.songs.len()), (3, (2026, 12), 0));
    h.press(&card, Keys::A);
    assert!(h.wishes.is_empty(), "there is nothing to play");
    h.press(&card, Keys::LEFT);
    h.wait(&card, 500);
    assert_eq!((h.page.now.when, h.page.now.songs.len(), h.page.now.songs[0].count), ((2026, 10), 6, 6));
    assert!(h.page.old.is_none());
    h.press(&card, Keys::A);
    assert_eq!(h.wishes, [Intent::PlaySide((5..11).collect(), 0)]);
    // the year, and back
    h.tap(&card, (30.0, 20.0));
    h.wait(&card, 500);
    assert_eq!(h.page.now.when, (2025, 11));
    h.press(&card, Keys::LEFT);
    assert_eq!(h.page.aim(), (2025, 11), "there is none before it");
    h.tap(&card, (30.0, 20.0));
    h.wait(&card, 500);
    // of the later year the month that is nearest
    assert_eq!(h.page.now.when, (2026, 10));
    h.tap(&card, (FIRST + CELL * 2.5, 20.0));
    assert_eq!(h.page.aim(), (2026, 10), "March is empty");
}
#[test]
fn an_hour_goes_onto_a_tape() {
    let card = Mem::new();
    listen(&card, (2026, 12), 0..40);
    let mut h = on(&card);
    h.press(&card, Keys::Y);
    let Some(Want::Page(page::MIX, Given::Tape { title, color, songs })) = h.page.wants() else { panic!() };
    assert_eq!((&title[..], color), ("2026년 12월의 노래", 0));
    let long = |n: usize| (0..n as u32).map(|i| h.demo.info(i).ms.div_ceil(1000)).sum::<u32>();
    assert_eq!(songs, (0..songs.len() as u32).map(|i| (i, h.demo.info(i).ms.div_ceil(1000))).collect::<Vec<_>>());
    assert!(long(songs.len()) <= TAPE && long(songs.len() + 1) > TAPE);
    // a library that is still being made knows no lengths: what was written down counts, and nothing at all is not endless
    (0..40).for_each(|i| h.demo.songs[i].ms = 0);
    h.press(&card, Keys::Y);
    let Some(Want::Page(_, Given::Tape { songs: again, .. })) = h.page.wants() else { panic!() };
    assert!(again.len().abs_diff(songs.len()) <= 1 && again.iter().all(|s| s.1 > 0));
    h.page.now.songs.iter_mut().for_each(|s| s.seconds = 0);
    h.press(&card, Keys::Y);
    let Some(Want::Page(_, Given::Tape { songs, .. })) = h.page.wants() else { panic!() };
    assert_eq!(songs.len(), 15);
}
/// Every song of the month is there, not only the five on the poster, and it plays from any of them.
#[test]
fn the_whole_list() {
    let card = Mem::new();
    listen(&card, (2026, 12), 0..30);
    let mut h = on(&card);
    assert_eq!(h.page.now.total, (28, 465));
    h.tap(&card, (90.0, 45.0 + 24.0 * 2.0 + 12.0));
    assert_eq!(h.wishes, [Intent::PlaySide((0..30).collect(), 2)]);
    // the pen pushes it, and plays nothing while it does
    h.wishes.clear();
    (0..12).for_each(|i| h.frame(&card, Some((90.0, 150.0 - 8.0 * i as f32)), Keys(0)));
    h.wait(&card, 1000);
    assert!(h.wishes.is_empty() && h.page.now.roll.at > 80.0, "{}", h.page.now.roll.at);
    // the cross goes down to the last one
    (0..40).for_each(|_| h.press(&card, Keys::DOWN));
    assert_eq!(h.page.chosen, Some(Pick::Song(29)));
    assert_eq!(h.page.now.roll.at, 30.0 * 24.0 - sheet::LONG);
    h.press(&card, Keys::A);
    assert_eq!(h.wishes, [Intent::PlaySide((0..30).collect(), 29)]);
    // another month begins at its top
    listen(&card, (2026, 11), 0..9);
    let mut h = on(&card);
    (0..12).for_each(|_| h.press(&card, Keys::DOWN));
    h.press(&card, Keys::LEFT);
    h.wait(&card, 600);
    assert_eq!((h.page.chosen, h.page.now.roll.at), (None, 0.0));
}
/// Somebody has tidied up the card: a song is known by its title and artist, one that is gone is passed over.
#[test]
fn files_that_were_moved() {
    let (card, d) = (Mem::new(), Demo::new());
    for (n, id) in [4u32, 5, 6].into_iter().enumerate() {
        let i = d.info(id);
        let title = if id == 5 { "그런 노래는 없다" } else { i.title };
        for t in 0..9 - n as u8 {
            let when = Date { min: t, ..TODAY };
            heard(&card, &Heard::new(&format!("/old/{id}.mp3"), title, i.artist, 200, 0, when), when).unwrap();
        }
    }
    let mut h = on(&card);
    assert_eq!(h.page.now.ids, [Some(4), None, Some(6)]);
    assert!(h.page.now.is_through());
    // from the one that is gone: the next one
    h.tap(&card, (90.0, 45.0 + 24.0 + 12.0));
    assert_eq!(h.wishes, [Intent::PlaySide(vec![4, 6], 1)]);
}
#[test]
fn the_cross_finds_everything() {
    let card = Mem::new();
    listen(&card, (2026, 12), 0..3);
    for i in 1..4 {
        card.put(&format!("/3ds/Fliptune/Drawer/2026-12/120{i}-2000.txt"), b"a".to_vec());
    }
    let mut h = on(&card);
    assert_eq!(h.page.now.made.len(), 3);
    let way = |h: &mut Hands<Chart>, k: Keys, n: usize| {
        (0..n).for_each(|_| h.press(&card, k));
        h.page.chosen
    };
    assert_eq!(way(&mut h, Keys::DOWN, 2), Some(Pick::Song(1)));
    assert_eq!(way(&mut h, Keys::UP, 2), Some(Pick::Made(0)));
    assert_eq!(way(&mut h, Keys::UP, 9), Some(Pick::Made(2)));
    assert_eq!(way(&mut h, Keys::DOWN, 3), Some(Pick::Song(0)));
    h.press(&card, Keys::UP);
    h.press(&card, Keys::A);
    assert!(matches!(h.page.wants(), Some(Want::Page(_, Given::File(_)))));
}
#[test]
fn the_box_is_ticked() {
    let card = Mem::new();
    let mut h = on(&card);
    assert!(!is_on(&h.demo));
    h.tap(&card, COUNT.middle());
    assert!(is_on(&h.demo));
    h.press(&card, Keys::X);
    assert!(!is_on(&h.demo));
}
#[test]
fn the_index_is_asked_again_even_if_the_present_month_can_be_read() {
    let out = AtomicBool::new(false);
    let card = Moody {
        card: Mem::new(),
        fails: |call: &str, p: &str| call == "list" && p.ends_with("/Heard") && out.load(Relaxed),
    };
    listen(&card, (2026, 11), 0..4);
    out.store(true, Relaxed);
    let mut h = on(&card);
    assert!(h.page.names_failed && !h.page.now.failed);
    out.store(false, Relaxed);
    h.wait(&card, 2200);
    assert!(!h.page.names_failed && h.page.months.contains(&(2026, 11)));
}
#[test]
fn a_card_that_does_not_answer() {
    let out = AtomicBool::new(false);
    let card = Moody { card: Mem::new(), fails: |_: &str, _: &str| out.load(Relaxed) };
    listen(&card, (2026, 11), 0..4);
    let mut h = on(&card);
    out.store(true, Relaxed);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 600);
    assert!(h.page.now.failed && h.page.now.songs.is_empty());
    // it is there again
    out.store(false, Relaxed);
    h.wait(&card, 2200);
    assert_eq!((h.page.now.failed, h.page.now.songs.len()), (false, 4));
    // also when it did not answer from the beginning
    out.store(true, Relaxed);
    let mut h = on(&card);
    assert!(h.page.now.failed && h.page.months.len() == 1);
    out.store(false, Relaxed);
    h.wait(&card, 2200);
    assert_eq!((h.page.now.failed, h.page.months.len()), (false, 2));
}
/// Forty years, a month with a thousand songs of the longest names, things that cannot be read, and hands that do anything
#[test]
fn ten_thousand_things() {
    let card = Mem::new();
    let long = "가나다라 마바사 ".repeat(40);
    for n in 0..480u16 {
        let (year, month) = (1987 + n / 12, (n % 12) as u8 + 1);
        card.put(
            &format!("/_dsimusic/heard/{year}-{month:02}.dat"),
            b"abcdefgh\t2\t3\t5\t200\t0\tM/x.mp3\tx\ty\n".to_vec(),
        );
    }
    let name = "가나다라 마바사 ".repeat(9);
    let rows: String = (0..1500)
        .map(|i| format!("{}\t{:x}\t{i}\t200\t0\tM/{i}.mp3\t{i}{name}\t{name}\t.\n", 1600 - i, u32::MAX >> 1))
        .collect();
    let own = "/3ds/Fliptune/Drawer";
    card.put(&format!("{own}/Heard/2026-12.txt"), rows.into_bytes());
    card.put(&format!("{own}/Heard/9999-99.txt"), vec![0xFF; 40]);
    for i in 0..30 {
        card.put(&format!("{own}/2026-12/12{:02}-2000.txt", 1 + i), long.clone().into_bytes());
        card.put(&format!("{own}/2026-12/12{:02}-2100.png", 1 + i), vec![i; 300]);
    }
    let mut h = on(&card);
    assert_eq!((h.page.now.songs.len(), h.page.now.made.len()), (SONGS, BESIDE));
    let mut r = Rng::new(5);
    let keys = [Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::A, Keys::X, Keys::Y];
    let mut seen = 0;
    for _ in 0..10_000 {
        match r.below(8) {
            0..=2 => {
                let p = (r.below(320) as f32, r.below(224) as f32);
                (0..2).for_each(|_| h.frame(&card, Some(p), Keys(0)));
            }
            3..=5 => h.frame(&card, None, keys[r.below(7) as usize]),
            6 => h.page.given(Given::Nothing),
            _ => {}
        }
        (0..1 + r.below(5)).for_each(|_| h.frame(&card, None, Keys(0)));
        h.page.want = None;
        h.wishes.clear();
        assert!(h.page.months.contains(&h.page.aim()));
        seen += (h.page.now.when != (2026, 12)) as u32;
    }
    assert!(seen > 1000, "{seen}");
    h.wait(&card, 1000);
    assert!(h.page.load.is_none() && h.page.old.is_none() && h.page.slide == 0.0);
}
