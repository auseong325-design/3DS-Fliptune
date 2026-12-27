// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use ft_base::{
    files::{Mem, Moody},
    rng::Rng,
};
use ft_text::lyrics::{parse, Kind};
use ft_view::{demo::Demo, Model};

const LINES: &str = "one\ntwo\n\nthree\nfour\nfive\n";

fn file() -> String {
    let d = Demo::new();
    let path = d.file_of(d.now().id).0;
    path
}
fn lrc() -> String {
    format!("{}.lrc", file().rsplit_once('.').unwrap().0)
}
fn card(words: Option<&str>) -> Mem {
    let card = Mem::new();
    card.put(&file(), vec![1; 64]);
    if let Some(w) = words {
        card.put(&lrc(), w.as_bytes().to_vec());
    }
    card
}
/// The page on this card, without words inside of the song
fn desk(card: &dyn Files) -> Hands<Timing> {
    let mut h = Hands::new(Timing::default());
    h.demo.lyrics = false;
    h.demo.ms = 0;
    h.wait(card, 320);
    h
}
fn now(card: &Mem) -> String {
    String::from_utf8(card.read(&lrc(), 1 << 16).unwrap()).unwrap()
}
fn times(h: &Hands<Timing>) -> Vec<Option<u32>> {
    h.page.raw.lines.iter().map(|l| l.ms).collect()
}
fn close(h: &mut Hands<Timing>, card: &dyn Files) {
    h.press(card, Keys::B);
    h.wait(card, 300);
    assert!(h.page.back() && !h.page.unsaved());
}
#[test]
fn a_whole_song_is_stamped() {
    let card = card(Some(LINES));
    let mut h = desk(&card);
    for _ in 0..5 {
        h.wait(&card, 800);
        h.press(&card, Keys::A);
    }
    // the blank line is not sung, and nothing is stamped behind the last one
    h.press(&card, Keys::A);
    let t = times(&h);
    assert!(t[2].is_none() && t.iter().flatten().count() == 5);
    assert!(t.iter().flatten().is_sorted() && t.iter().flatten().all(|ms| ms % 10 == 0), "{t:?}");
    close(&mut h, &card);
    let words = parse(now(&card).as_bytes(), Kind::Lrc);
    assert_eq!(
        words.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
        ["one", "two", "three", "four", "five"]
    );
    assert_eq!(words.lines[0].ms, t[0]);
    assert_eq!(card.read(&format!("{}.bak", lrc()), 99).unwrap(), LINES.as_bytes());
}
#[test]
fn half_a_song_loses_no_line() {
    let card = card(Some(LINES));
    let mut h = desk(&card);
    h.wait(&card, 500);
    h.press(&card, Keys::A);
    close(&mut h, &card);
    assert_eq!(now(&card).lines().filter(|l| l.starts_with('[')).count(), 1);
    let h = desk(&card);
    assert_eq!(h.page.raw.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), LINES.lines().collect::<Vec<_>>());
}
#[test]
fn a_little_earlier_and_later() {
    let card = card(Some("[00:01.00]a\n[00:01.15]b\n[00:09.00]c\n"));
    let mut h = desk(&card);
    h.press(&card, Keys::DOWN);
    assert_eq!((h.page.next, h.page.last), (1, Some(1)));
    // not before the line in front of it
    (0..3).for_each(|_| h.press(&card, Keys::LEFT));
    assert_eq!(times(&h)[1], Some(1000));
    (0..4).for_each(|_| h.press(&card, Keys::RIGHT));
    assert_eq!(times(&h)[1], Some(1400));
    // all of that is one step
    h.page.step_back(false);
    assert_eq!(times(&h)[1], Some(1150));
    h.page.step_back(true);
    assert_eq!(times(&h)[1], Some(1400));
}
#[test]
fn a_time_that_was_overtaken_is_none() {
    let card = card(Some("[00:00.10]a\n[00:00.20]b\n[00:00.30]c\n[01:00.00]d\n"));
    let mut h = desk(&card);
    h.wait(&card, 1000);
    h.page.choose(1);
    h.press(&card, Keys::A);
    let t = times(&h);
    assert!(t[0] == Some(100) && t[1] > Some(1000) && t[2].is_none() && t[3] == Some(60_000), "{t:?}");
}
#[test]
fn rubbing_takes_a_time_away_and_touching_plays_it() {
    let card = card(Some("[00:20.00]a\n[00:30.00]b\n"));
    let mut h = desk(&card);
    h.tap(&card, (40.0, 47.0));
    assert!((17_900..18_600).contains(&h.demo.ms), "{}", h.demo.ms);
    for x in [40.0, 55.0, 38.0, 56.0, 40.0, 40.0] {
        h.frame(&card, Some((x, 48.0)), Keys(0));
        h.frame(&card, Some((x, 48.0)), Keys(0));
    }
    h.wait(&card, 100);
    assert_eq!(times(&h), [None, Some(30_000)]);
    assert_eq!(h.page.next, 0);
}
#[test]
fn a_corrected_text_keeps_its_times() {
    let line = |ms: u32, s: &str| Line { ms: Some(ms), text: s.into() };
    let old = [line(1, "a"), line(2, "bb"), line(3, "c"), line(4, "d"), line(5, "<00:01.00>e <00:02.00>f")];
    let ms = |s: &str| matched(&old, s).iter().map(|l| l.ms).collect::<Vec<_>>();
    assert_eq!(ms("a\nB\nc\nd\ne f"), [Some(1), Some(2), Some(3), Some(4), Some(5)]);
    assert_eq!(ms("a\nc\nd\ne f"), [Some(1), Some(3), Some(4), Some(5)]);
    assert_eq!(ms("a\nbb\nnew\nc\nd\ne f"), [Some(1), Some(2), None, Some(3), Some(4), Some(5)]);
    assert_eq!(matched(&old, "a\nbb\nc\nd\ne f")[4].text, "<00:01.00>e <00:02.00>f");
    assert!(matched(&old, "").is_empty());
}
#[test]
fn words_are_written_where_there_are_none() {
    let card = card(None);
    let mut h = desk(&card);
    h.wait(&card, 2000);
    h.page.writer.as_mut().unwrap().editor.insert("la\nla la\n");
    h.wait(&card, 100);
    h.press(&card, Keys::X);
    assert!(h.page.writer.is_none());
    h.press(&card, Keys::A);
    close(&mut h, &card);
    assert!(now(&card).starts_with("[00:0") && now(&card).ends_with("]la\nla la\n"), "{}", now(&card));
    // somebody who writes nothing leaves nothing
    card.remove(&lrc()).unwrap();
    let mut h = desk(&card);
    h.wait(&card, 2000);
    close(&mut h, &card);
    assert!(card.size(&lrc()).is_err());
    // the keyboard does not come up behind a slip that lies open
    let mut h = desk(&card);
    h.wait(&card, 1000);
    h.press(&card, Keys::Y);
    h.wait(&card, 3000);
    assert!(h.page.sheet.is_some() && h.page.writer.is_none());
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    assert!(h.page.sheet.is_none() && h.page.writer.is_some());
    // nor does somebody who only came upon the space bar: B goes back, and the keyboard does not come up once more
    let mut h = desk(&card);
    h.wait(&card, 2000);
    h.page.writer.as_mut().unwrap().editor.insert(" ");
    h.wait(&card, 100);
    h.press(&card, Keys::B);
    h.wait(&card, 200);
    assert!(h.page.writer.is_none() && h.page.back());
}
#[test]
fn a_text_beside_the_song_is_taken() {
    let card = card(None);
    card.put(&lrc().replace(".lrc", ".txt"), LINES.as_bytes().to_vec());
    let mut h = desk(&card);
    assert_eq!(h.page.raw.lines.len(), 6);
    h.press(&card, Keys::A);
    close(&mut h, &card);
    assert!(now(&card).starts_with('['));
    assert_eq!(card.read(&lrc().replace(".lrc", ".txt"), 99).unwrap(), LINES.as_bytes());
}
#[test]
fn a_card_that_cannot_take_them_says_so_first() {
    let locked = Moody { card: card(Some(LINES)), fails: |c: &str, _: &str| !matches!(c, "open" | "list" | "size") };
    let mut h = desk(&locked);
    assert!(h.page.locked);
    h.press(&locked, Keys::A);
    assert!(times(&h).iter().all(|t| t.is_none()));
    // a song inside of an archive is not a file of the card
    let inside = Mem::new();
    inside.put(&lrc(), LINES.as_bytes().to_vec());
    let h = desk(&inside);
    assert!(h.page.locked);
}
#[test]
fn a_song_of_a_record_leaves_the_others_alone() {
    let song = Song { part: Some((60_000, Some(120_000))), ..Song::default() };
    let raw = Raw::read("[00:01.00]a\nstill a\n[01:05.00]b\nmore b\n[02:01.00]c\n");
    let (own, others) = song.share(raw.lines.clone());
    assert_eq!(own.iter().map(|l| l.ms).collect::<Vec<_>>(), [Some(5000), None]);
    let page = Timing { raw: Raw { head: vec![], lines: own }, others, song, ..Timing::default() };
    assert_eq!(page.whole(), raw.write());
}
/// `tests/words_exchange.sh`: the DSi edition has read what was written here, and has written it anew.
#[test]
fn the_other_edition_reads_the_times() {
    let ours = "[ti:Song]\n[00:01.50]one\nno time\n[00:07.20]가사 두 줄\n[01:02.03]<01:02.03>three <01:02.50>more\n";
    let Some(dir) = std::env::var_os("FT_WORDS").map(std::path::PathBuf::from) else { return };
    if !dir.join("ours.lrc").exists() {
        return std::fs::write(dir.join("ours.lrc"), Raw::read(ours).write()).unwrap();
    }
    let lines = std::fs::read_to_string(dir.join("lines.txt")).unwrap();
    assert_eq!(lines, "1500 one\n-1 no time\n7200 가사 두 줄\n62030 three more\n");
    let theirs = Raw::read(&std::fs::read_to_string(dir.join("theirs.lrc")).unwrap());
    assert_eq!(theirs.lines, Raw::read(ours).lines);
}
#[test]
fn five_thousand_things_at_random() {
    let card = card(Some(LINES));
    let mut r = Rng::new(7);
    let keys = [Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::B];
    let mut h = desk(&card);
    for n in 0..5000 {
        match r.below(8) {
            0..=3 => {
                let leave = r.below(8) == 0;
                let k = keys[r.below(7 + leave as u32) as usize];
                (0..1 + r.below(3)).for_each(|_| h.frame(&card, None, k));
            }
            4 | 5 => {
                let p = (r.below(320) as f32, r.below(206) as f32);
                (0..1 + r.below(4)).for_each(|_| h.frame(&card, Some(p), Keys(0)));
            }
            6 => {
                let mut p = (r.below(320) as f32, r.below(206) as f32);
                for _ in 0..r.below(12) {
                    p = (p.0 + r.below(31) as f32 - 15.0, p.1 + r.below(31) as f32 - 15.0);
                    h.frame(&card, Some(p), Keys(0));
                }
            }
            _ => h.wait(&card, r.below(300)),
        }
        h.frame(&card, None, Keys(0));
        if h.page.wants().is_some() {
            let id = r.below(5);
            h.page.given(if r.below(2) == 0 { Given::Nothing } else { Given::Songs(vec![id]) });
        }
        let set: Vec<_> = times(&h).into_iter().flatten().collect();
        assert!(set.is_sorted(), "{set:?}");
        if h.page.back() || n % 900 == 899 {
            h.wait(&card, 4000);
            h.page.leave(&mut vec![]);
            h = desk(&card);
        }
    }
}
#[test]
fn the_queue_goes_on_behind_the_song() {
    let card = card(Some(LINES));
    let mut h = desk(&card);
    let row = |h: &Hands<Timing>, i| h.demo.row(Shelf::Queue, i).map(|r| r.kind);
    let (song, rows) = (h.demo.now().id, h.demo.rows(Shelf::Queue));
    // the next one has come; the stamp calls the first one back
    h.demo.obey(&Intent::Next);
    h.wait(&card, 100);
    assert_ne!(h.demo.now().id, song);
    h.press(&card, Keys::A);
    h.wait(&card, 100);
    assert_eq!((h.demo.now().id, h.demo.rows(Shelf::Queue)), (song, rows));
    // a song from elsewhere comes in between
    let here = h.demo.find(Shelf::Queue, super::Kind::Song(song)).unwrap();
    let all = 0..h.demo.rows(Shelf::Songs);
    let other = all
        .filter_map(|i| match h.demo.row(Shelf::Songs, i)?.kind {
            super::Kind::Song(id) => Some(id),
            _ => None,
        })
        .find(|id| (0..rows).all(|i| row(&h, i) != Some(super::Kind::Song(*id))))
        .unwrap();
    h.page.chosen = Some(other);
    h.wait(&card, 200);
    assert_eq!((h.demo.now().id, h.demo.rows(Shelf::Queue)), (other, rows + 1));
    assert!(h.demo.now().id != song && row(&h, here) == Some(super::Kind::Song(song)));
}
/// Sixty lines while the song plays, with the buttons alone: a pause in the middle, two lines that were stamped at the wrong moment,
/// HOME, and the way back into the page. What the player reads afterwards is what was heard.
#[test]
fn sixty_lines_in_two_sittings() {
    let mut text = String::new();
    for n in 0..60 {
        text += &format!("{}번째 줄, and a little more of it\n", n + 1);
        if n % 8 == 7 {
            text += "\n";
        }
    }
    let sung = |n: u32| 1200 + n * 2400 + n % 3 * 350;
    let card = card(Some(&text));
    let mut h = desk(&card);
    // a finger that comes up to 90 ms late, as fingers do
    let stamps = |h: &mut Hands<Timing>, from: u32, to: u32| {
        for n in from..to {
            while h.demo.ms < sung(n) + n * 37 % 90 {
                h.wait(&card, 16);
            }
            (0..3).for_each(|_| h.frame(&card, None, Keys::A));
            h.wait(&card, 32);
        }
    };
    stamps(&mut h, 0, 28);
    // the last one came too late
    (0..3).for_each(|_| h.press(&card, Keys::LEFT));
    let there = times(&h).into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(there.len(), 28);
    assert!(there[27] + 200 <= sung(27) + 90, "{} {}", there[27], sung(27));
    h.hand_in();
    h.wait(&card, 100);
    assert_eq!(parse(now(&card).as_bytes(), Kind::Lrc).lines.iter().filter(|l| l.ms.is_some()).count(), 28);
    close(&mut h, &card);

    // the next day: the song is heard from a little before that place, and the first line without a time waits for the stamp
    let mut h = desk(&card);
    assert_eq!(times(&h).iter().flatten().count(), 28);
    h.demo.ms = sung(25) + 700;
    while h.demo.ms < sung(27) + 700 {
        h.wait(&card, 16);
    }
    assert!(h.page.raw.lines[h.page.next].text.starts_with("29번째"), "{}", h.page.next);
    stamps(&mut h, 28, 45);
    // two lines were stamped at the wrong moment: up to the first of them, back in the song, and both once more
    (0..2).for_each(|_| h.press(&card, Keys::UP));
    h.demo.ms = sung(43) - 900;
    stamps(&mut h, 43, 60);
    close(&mut h, &card);

    let words = parse(now(&card).as_bytes(), Kind::Lrc);
    let lines: Vec<_> = words.lines.iter().filter(|l| !l.text.is_empty()).collect();
    assert_eq!(lines.len(), 60);
    for (n, l) in lines.iter().enumerate() {
        let (ms, n) = (l.ms.unwrap(), n as u32);
        assert!(l.text.starts_with(&format!("{}번째 줄, ", n + 1)));
        assert!(n == 27 || (sung(n)..sung(n) + 130).contains(&ms), "{n}: {ms} for {}", sung(n));
    }
    assert!(lines.is_sorted_by_key(|l| l.ms));
    assert_eq!(
        card.read(&format!("{}.bak", lrc()), 1 << 16).unwrap(),
        text.as_bytes(),
        "the words as they were at first"
    );
}

#[test]
fn the_first_key_writes_the_first_line_then_moves_its_time() {
    let card = card(None);
    let mut h = desk(&card);
    assert!(h.page.writer.is_none());
    h.tap(&card, (48.0, 186.0));
    let writer = h.page.writer.as_mut().expect("the first key opens the keyboard");
    writer.editor.insert("one");
    h.press(&card, Keys::X);
    assert!(h.page.writer.is_none());
    h.press(&card, Keys::A);
    let stamped = times(&h)[0].unwrap();
    h.tap(&card, (26.0, 186.0));
    assert!(h.page.writer.is_none());
    assert_eq!(times(&h), [Some(stamped - LITTLE)]);
}

#[test]
fn an_unread_text_is_not_an_invitation_to_write() {
    let card = card(None);
    let path = lrc().replace(".lrc", ".txt");
    card.put(&path, LINES.as_bytes().to_vec());
    let silent = Moody { card: &card, fails: |c: &str, p: &str| c == "open" && p == path };
    let mut h = desk(&silent);
    h.wait(&silent, 4000);
    assert!(matches!(h.page.state, State::Shut(Error::Io(-2))));
    assert!(h.page.writer.is_none() && h.page.keep.is_none());
    assert_eq!(desk(&card).page.raw.lines.len(), 6);
}
