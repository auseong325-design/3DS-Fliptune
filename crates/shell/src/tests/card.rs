//! A card with bad places, one that is locked, one that does not answer for a moment.
use super::screens::sleeves;
use super::*;
use ft_view::model::Cover;
use ft_view::Shelf;

#[test]
fn one_picture_that_cannot_be_read() {
    let mut b = Bench::ready(music(30, 1, 5_000));
    *b.fake.bad.lock().unwrap() = ("Album 004/cover", u32::MAX);
    b.view().unwrap().covers = (4..20).collect();
    b.until("the other covers", |b| sleeves(b, 5..20));
    b.until("covers that nobody has asked for", |b| {
        matches!(b.shown().album(29).unwrap().cover, Cover::Coming(Some(_)))
    });
}
#[test]
fn a_locked_card_still_shows_covers() {
    let mut b = Bench::ready(music(60, 1, 5_000));
    b.fake.errors.store(u32::MAX, Relaxed);
    b.until("the owner knows", |b| b.shown().note() == Some(ft_view::model::Note::CardLocked));
    b.run(200_000);
    b.view().unwrap().covers = (40..60).collect();
    let ms = b.until("covers", |b| sleeves(b, 40..60));
    assert!(ms < 5_000, "{ms} ms");
}
#[test]
fn lists_and_words_when_the_card_does_not_answer_at_once() {
    let m = music(1, 3, 30_000);
    m.put("/Music/night.m3u8", b"#EXTM3U\nAlbum 000/02 Song 0-2.au\n".to_vec());
    m.put("/Music/Album 000/01 Song 0-1.lrc", b"[00:01.00]one\n".to_vec());
    let mut b = Bench::on(m);
    *b.fake.bad.lock().unwrap() = ("night", 1);
    b.until("lists", |b| b.shown().rows(Shelf::Lists) > 0);
    assert_eq!(b.fake.bad.lock().unwrap().1, 0);
    *b.fake.bad.lock().unwrap() = (".lrc", 1);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.until("words", |b| b.shown().lyrics().is_some());
    assert_eq!(b.fake.bad.lock().unwrap().1, 0);
}
/// Covers do not take the last room of the card.
#[test]
fn a_card_that_is_nearly_full() {
    let mut b = Bench::on(music(60, 1, 5_000));
    b.fake.free.store(20 << 20, Relaxed);
    b.until("library", |b| b.p.ui.shown().loaded && b.view().is_some());
    b.run(60_000);
    b.view().unwrap().covers = (40..60).collect();
    b.until("covers", |b| sleeves(b, 40..60));
    let covers = |b: &Bench| b.fake.mem.size("/3ds/Fliptune/covers.fcv");
    assert!(covers(&b).is_err());
    b.fake.free.store(1 << 30, Relaxed);
    b.run(120_000);
    assert!(covers(&b).is_ok_and(|n| n > 30 * 32_768));
}
#[test]
fn an_index_that_is_silent_at_first() {
    let b = Bench::ready(music(3, 4, 5_000));
    let mut b = Bench::on({
        let mut b = b;
        b.run(30_000);
        b.leave()
    });
    *b.fake.bad.lock().unwrap() = ("/3ds/Fliptune/library.", 3);
    b.until("library", |b| b.shown().loaded);
    assert!(b.shown().rows(Shelf::Songs) == 12 && !b.fake.opened.lock().unwrap().iter().any(|p| p.ends_with(".au")));
}
