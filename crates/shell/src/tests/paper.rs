use super::*;
use crate::state::State;
use ft_view::model::Shelf;
use ft_view::Setting;

#[test]
fn a_state_that_could_not_be_written_is_tried_again() {
    let mut b = Bench::ready(music(1, 2, 5_000));
    b.run(5_000);
    b.fake.errors.store(2, Relaxed);
    b.wish(Intent::Set(Setting::Theme, 2));
    b.run(10_000);
    assert_eq!(b.fake.errors.load(Relaxed), 0);
    assert_eq!(State::load(&*b.fake.mem).0.settings.get(Setting::Theme), 2);
}
/// A card can hold a write for seconds, and the first pictures are still to be read.
#[test]
fn the_first_two_seconds_belong_to_the_pictures() {
    let theme = |b: &Bench| State::load(&*b.fake.mem).0.settings.get(Setting::Theme);
    let mut b = Bench::ready(music(1, 2, 5_000));
    let before = theme(&b);
    b.wish(Intent::Set(Setting::Theme, before + 1));
    b.run(1_900 - b.now());
    assert_eq!(theme(&b), before);
    b.run(5_000);
    assert_eq!(theme(&b), before + 1);
}
#[test]
fn an_empty_log_leaves_the_card_alone() {
    let mut b = Bench::ready(music(1, 2, 5_000));
    b.run(30_000);
    let sizes = b.fake.sizes.load(Relaxed);
    b.run(120_000);
    assert_eq!(b.fake.sizes.load(Relaxed), sizes);
    let log = |b: &Bench| b.fake.mem.read("/3ds/Fliptune/trouble.log", 99_999).unwrap_or_default().len();
    let before = log(&b);
    // what is written into it gets there, also when the card fails first
    b.p.ui.os().log("something");
    b.fake.errors.store(1, Relaxed);
    b.run(45_000);
    assert_eq!((b.fake.errors.load(Relaxed), log(&b) > before + 9), (0, true));
}
/// One page for each run: the newest takes the place of the last one, and those of other runs stay.
#[test]
fn numbers_about_a_run() {
    let file = |b: &Bench, end| {
        let v = b.fake.mem.read(&format!("/3ds/Fliptune/measured.{end}"), 99_999);
        v.map(|v| String::from_utf8(v).unwrap()).unwrap_or_default()
    };
    let new = |b: &mut Bench, text: &str| {
        *b.fake.page.lock().unwrap() = text.into();
        b.run(25_000);
    };
    let mut b = Bench::ready(music(1, 2, 5_000));
    new(&mut b, "one, and long\n");
    assert_eq!(file(&b, "log"), "one, and long\n");
    b.fake.errors.store(1, Relaxed);
    new(&mut b, "two\n");
    b.run(25_000);
    assert_eq!(b.fake.errors.load(Relaxed), 0);
    assert_eq!(file(&b, "log").trim_end(), "two");
    let before = b.fake.written.lock().unwrap().len();
    b.run(60_000);
    assert_eq!(b.fake.written.lock().unwrap().len(), before, "nothing new is not written");

    // the last page of a run is written when it ends
    *b.fake.page.lock().unwrap() = "three, longer than the others\n".into();
    let mut b = Bench::ready(b.leave());
    assert!(file(&b, "log").ends_with("three, longer than the others\n"));
    for (text, n) in [("next run\n", 1_500), ("another\n", 1_900)] {
        new(&mut b, &text.repeat(n));
        b = Bench::ready(b.leave());
    }
    let full = file(&b, "log");
    assert!(full.contains("others\nnext run\n") && full.ends_with("\nanother\n") && file(&b, "old").is_empty());
    new(&mut b, &"more\n".repeat(1_500));
    let mut b = Bench::ready(b.leave());
    new(&mut b, "a new file\n");
    b.run(60_000);
    assert_eq!(file(&b, "log"), "a new file\n");
    assert!(file(&b, "old").starts_with(&full));
}
/// While the worker waits for the card, somebody goes to another song: nothing is in hand any more, so nothing is written.
#[test]
fn a_jump_just_before_a_write() {
    let mut b = Bench::ready(music(1, 2, 5_000));
    b.run(30_000);
    b.p.ui.os().log("something");
    let shared = b.p.worker.shared.clone();
    *b.fake.meanwhile.lock().unwrap() = Some(Box::new(move |fake| {
        shared.set_safe(0, Some(0));
        fake.safe.store(0, Relaxed);
    }));
    b.run(45_000);
    assert!(b.fake.meanwhile.lock().unwrap().is_none());
    let log = b.fake.mem.read("/3ds/Fliptune/trouble.log", 99_999).unwrap();
    assert!(String::from_utf8(log).unwrap().contains("something"));
}
/// While the card is out it becomes another one, which has been in a player before: its stars are its own.
#[test]
fn another_card() {
    let star = |b: &mut Bench, row| {
        let Some(ft_view::model::Kind::Song(id)) = b.shown().row(Shelf::Songs, row).map(|r| r.kind) else { panic!() };
        b.wish(Intent::Star(id, true));
    };
    let names = |b: &Bench| play::names(b, Shelf::Stars);
    let mut theirs = Bench::ready(music(2, 3, 10_000));
    star(&mut theirs, 4);
    let theirs = theirs.leave();

    let mut b = Bench::ready(music(1, 3, 10_000));
    for row in [0, 1] {
        star(&mut b, row);
        b.run(70_000);
    }
    b.wish(Intent::Set(Setting::Theme, 2));
    b.run(5_000);
    b.fake.gone.store(true, Relaxed);
    b.wish(Intent::Play(Shelf::Songs, 0));
    b.run(3_000);
    for p in b.fake.mem.paths() {
        b.fake.mem.remove(&p).unwrap();
    }
    for p in theirs.paths() {
        b.fake.mem.put(&p, theirs.read(&p, 1 << 20).unwrap());
    }
    b.fake.gone.store(false, Relaxed);
    b.run(20_000);
    assert_eq!((names(&b), b.shown().rows(Shelf::Songs)), (vec!["Song 1-2".into()], 6));
    star(&mut b, 0);
    b.wish(Intent::Set(Setting::Depth, 77));
    b.run(70_000);
    let b = Bench::ready(b.leave());
    assert_eq!(names(&b), ["Song 1-2", "Song 0-1"]);
    assert_eq!(b.shown().setting(Setting::Theme), 2, "the player that was used last");
}
/// What a toy keeps is there at once and in the next run. One that keeps something before the card was read wins.
#[test]
fn toys_find_again_what_they_keep() {
    let kept = |b: &Bench, n| b.shown().kept(n).to_vec();
    let mut b = Bench::ready(music(1, 2, 5_000));
    b.wish(Intent::Keep(3, vec![7; 20]));
    b.wish(Intent::Keep(32, vec![1; 1_024]));
    b.wish(Intent::Keep(33, vec![1; 1_025]));
    assert_eq!((kept(&b, 3), kept(&b, 33)), (vec![7; 20], vec![]));
    b.run(10_000);
    b.fake.errors.store(1, Relaxed);
    b.wish(Intent::Keep(4, vec![4]));
    b.run(10_000);
    b.wish(Intent::Keep(3, vec![8]));
    let mem = b.leave();
    let mut b = Bench::on(mem);
    b.p.ui.want_too(Intent::Keep(32, vec![2]));
    b.whole();
    b.run(5_000);
    assert_eq!([3, 4, 32, 33].map(|n| kept(&b, n)), [vec![8], vec![4], vec![2], vec![]]);
}
/// Pages and the drawer wait for what they have kept, but not for ever.
#[test]
fn nobody_forgets_because_the_card_was_slow() {
    let mut b = Bench::ready(music(1, 2, 5_000));
    b.wish(Intent::Keep(3, vec![7; 20]));
    b.run(3_000);
    let mem = b.leave();
    for (fails, known) in [(0, true), (2, true), (4, true), (1_000, false)] {
        let mut b = Bench::on(mem.clone());
        *b.fake.bad.lock().unwrap() = ("/kept.", fails);
        let from = b.now();
        while !b.shown().remembers() {
            assert!(b.shown().kept(3).is_empty() && b.now() < from + 6_000, "{fails}");
            b.run(5);
        }
        assert_eq!(!b.shown().kept(3).is_empty(), known, "{fails}");
        // it is read later
        b.fake.bad.lock().unwrap().1 = 0;
        b.run(20_000);
        assert_eq!(b.shown().kept(3), [7; 20], "{fails}");
    }
    let mut b = Bench::on(mem);
    b.fake.gone.store(true, Relaxed);
    b.run(6_000);
    assert!(b.shown().remembers(), "without a card");
}
