// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::hands::Hands;
use core::sync::atomic::Ordering::Relaxed;
use ft_base::{files::Mem, Files, Moody, Mortal, Rng};
use ft_view::demo::Demo;

const OWN: &str = "/3ds/Fliptune/Drawer/Mixtapes";

impl Hands<Mix> {
    fn on(card: &dyn Files) -> Hands<Mix> {
        let mut h = Hands::new(Mix::default());
        h.wait(card, 400);
        h
    }
    fn songs(&self) -> &Songs {
        &self.page.open.as_ref().unwrap().songs
    }
    fn titles(&self, b: bool) -> Vec<String> {
        let s = self.songs();
        (0..s.count(b)).map(|i| s.track(b, i).unwrap().title.clone()).collect()
    }
    fn give(&mut self, card: &dyn Files, ids: &[u32]) {
        self.page.given(Given::Songs(ids.to_vec()));
        self.wait(card, 48);
    }
}
fn middle(r: Rect) -> (f32, f32) {
    r.middle()
}
fn row(i: usize) -> (f32, f32) {
    (80.0, inlay::LIST.y + 24.0 * i as f32 + 12.0)
}

#[test]
fn a_tape_is_made_and_filed() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    // the drawer was empty: a blank one lies there, and as long as nothing is on it nothing is written
    assert!(h.page.open.is_some());
    h.wait(&card, 4000);
    assert!(ft_drawer::tape::list(&card, Drawer::Ctr).unwrap().is_empty());
    h.give(&card, &[3, 5, 8]);
    h.wait(&card, 3500);
    let names = ft_drawer::tape::list(&card, Drawer::Ctr).unwrap();
    assert_eq!(names, ["2026-12-25.m3u8"]);
    h.press(&card, Keys::B);
    h.wait(&card, 1000);
    assert!(h.page.open.is_none() && !h.page.back);
    assert_eq!(h.page.shelf.count(), 1);
    // it is taken out again with a touch on a tape that is chosen already
    h.tap(&card, (150.0, 20.0));
    h.wait(&card, 300);
    assert_eq!(h.songs().count(false), 3);
}
/// The songs of a month become a tape: what does not fit on side A goes on on side B, and B leads back to the chart.
#[test]
fn from_the_chart() {
    let card = Mem::new();
    let mut h = Hands::new(Mix::default());
    h.page.given(Given::Songs((0..14).collect()));
    h.wait(&card, 500);
    let s = h.songs();
    assert!(s.count(true) > 0 && s.count(false) + s.count(true) == 14 && s.over(false) == 0);
    h.press(&card, Keys::B);
    h.wait(&card, 1000);
    assert!(h.page.back());
    assert_eq!(ft_drawer::tape::list(&card, Drawer::Ctr).unwrap().len(), 1);
}
#[test]
fn a_side_plays_to_its_end_and_waits() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.demo.tape = true;
    h.give(&card, &[3, 5]);
    h.press(&card, Keys::RIGHT);
    h.wait(&card, 700);
    h.give(&card, &[8]);
    h.press(&card, Keys::LEFT);
    h.wait(&card, 700);
    h.tap(&card, middle(PLAY));
    assert_eq!(h.page.open.as_ref().unwrap().plays, Some(false));
    assert_eq!(h.demo.now().id, 3);
    for _ in 0..2 {
        let long = h.demo.now().len_ms;
        h.demo.obey(&Intent::Seek(long - 200));
        h.wait(&card, 1000);
    }
    let o = h.page.open.as_ref().unwrap();
    assert_eq!((o.plays, o.over, o.side), (None, Some(false), false));
    // turned over it goes on
    h.press(&card, Keys::RIGHT);
    h.wait(&card, 700);
    let o = h.page.open.as_ref().unwrap();
    assert_eq!((o.plays, o.side, h.demo.now().id), (Some(true), true, 8));
}
#[test]
fn a_trembling_pen_carries_nothing() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &[1, 2, 3, 4]);
    let before = h.titles(false);
    let mut r = Rng::new(7);
    for i in 0..60 {
        let (x, y) = if i % 2 == 0 { row(1) } else { (294.0, row(2).1) };
        for _ in 0..5 {
            let by = |r: &mut Rng| r.below(5) as f32 - 2.0;
            let p = (x + by(&mut r), y + by(&mut r));
            h.frame(&card, Some(p), Keys(0));
        }
        h.wait(&card, 100);
        if h.page.sheet.is_some() {
            h.press(&card, Keys::B);
        }
        assert_eq!(h.titles(false), before);
        assert!(h.page.open.is_some());
    }
    // a steady one does
    let grip = (294.0, row(0).1);
    (0..12).for_each(|_| h.frame(&card, Some(grip), Keys(0)));
    (0..12).for_each(|i| h.frame(&card, Some((grip.0, grip.1 + 4.4 * i as f32)), Keys(0)));
    h.wait(&card, 400);
    assert_eq!(h.titles(false), [&before[1], &before[2], &before[0], &before[3]].map(String::clone));
}
/// Whatever hands do: the page stays whole, everything can be taken back, and the card has what is seen.
#[test]
fn ten_thousand_things() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    let mut r = Rng::new(20261225);
    let keys = [Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT, Keys::A, Keys::B, Keys::X, Keys::Y];
    let mut seen = 0;
    for n in 0..10_000 {
        match r.below(12) {
            0..=4 => {
                let p = (r.below(320) as f32, r.below(224) as f32);
                (0..2).for_each(|_| h.frame(&card, Some(p), Keys(0)));
            }
            5..=7 => h.frame(&card, None, keys[r.below(8) as usize]),
            8 => {
                let (a, b) = ((294.0, r.below(224) as f32), (r.below(320) as f32, r.below(224) as f32));
                for i in 0..8 {
                    let k = i as f32 / 7.0;
                    h.frame(&card, Some((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), Keys(0));
                }
            }
            9 if r.below(8) == 0 => h.give(&card, &[r.below(40), r.below(40)]),
            _ => {}
        }
        (0..1 + r.below(6)).for_each(|_| h.frame(&card, None, Keys(0)));
        h.page.want = None;
        if core::mem::take(&mut h.page.back) {
            h.page = Mix::default();
            h.wait(&card, 100);
        }
        if let Some(o) = &h.page.open {
            let s = &o.songs;
            assert_eq!(s.tape(o.side).tracks.len(), s.count(false) + s.count(true), "{n}");
            assert!(s.look.kind != Kind::Cd80 || !o.side && s.count(true) == 0, "{n}");
            seen += 1;
        }
    }
    assert!(seen > 2000, "{seen}");
    h.page = Mix::default();
    h.wait(&card, 300);
    if h.page.open.is_none() {
        h.press(&card, Keys::X);
    }
    h.give(&card, &[1, 2, 3]);
    h.wait(&card, 3500);
    let name = h.page.open.as_ref().unwrap().store.name.clone().unwrap();
    let on_card = Tape::open(&card, Drawer::Ctr, &name).unwrap();
    assert_eq!(on_card, h.songs().tape(false));
}
#[test]
fn everything_can_be_taken_back() {
    let (d, mut r) = (Demo::new(), Rng::new(3));
    let mut s = Songs::new(Tape::default());
    s.add(&d, false, &(0..30).collect::<Vec<_>>());
    let first = {
        let mut t = Songs::new(s.tape(false));
        while t.find(&d, "/") {}
        t.look.clone()
    };
    let mut s = Songs::new(s.tape(false));
    let mut looks = vec![];
    for i in 0..1500 {
        looks.push(s.look.clone());
        let (b, n) = (r.below(2) == 1, r.below(12) as usize);
        let done = s.changes();
        match r.below(6) {
            0 => drop(s.add(&d, b, &[r.below(40)])),
            1 => s.remove(b, n),
            2 => s.shift(b, n, r.below(12) as usize),
            3 => s.across(b, n),
            4 => s.set_kind([Kind::C60, Kind::C90, Kind::Cd80][r.below(3) as usize]),
            _ => drop(s.change(|l| l.title = format!("{i}"))),
        }
        if s.changes() == done {
            looks.pop();
        }
    }
    let mut n = 0;
    while s.undo() {
        n += 1;
        // the newest thousand one after the other, then at once to the beginning
        if n < 500 {
            assert_eq!(Some(&s.look), looks.iter().rev().nth(n - 1));
        }
    }
    assert!(n >= 500, "{n}");
    assert_eq!(s.look, first);
}
/// The power goes at any moment while a tape gets another title: it is there whole, under the old name or the new one.
#[test]
fn a_power_cut() {
    let make = || {
        let card = Mem::new();
        let mut h = Hands::<Mix>::on(&card);
        h.give(&card, &[1, 2, 3]);
        h.wait(&card, 3500);
        card
    };
    let long = 4000;
    for cut in (0..long).step_by(97) {
        let card = Mortal::new(make(), cut);
        let mut h = Hands::<Mix>::on(&card);
        if h.page.open.is_none() {
            h.press(&card, Keys::A);
            h.wait(&card, 200);
        }
        if let Some(o) = &mut h.page.open {
            o.songs.change(|l| l.title = "밤의 노래".into());
            o.store.touched();
        }
        h.wait(&card, 3600);
        let whole = card.card;
        let h = Hands::<Mix>::on(&whole);
        assert_eq!(h.page.shelf.count(), 1, "{cut}: {:?}", ft_drawer::tape::list(&whole, Drawer::Ctr));
        let name = &h.page.shelf.case().unwrap().name;
        assert_eq!(Tape::open(&whole, Drawer::Ctr, name).unwrap().tracks.len(), 3, "{cut}");
    }
}
#[test]
fn a_card_that_does_not_take_it() {
    let full = core::sync::atomic::AtomicBool::new(false);
    let fails = |call: &str, _: &str| full.load(Relaxed) && matches!(call, "write" | "write_at");
    let card = Moody { card: Mem::new(), fails };
    let mut h = Hands::<Mix>::on(&card);
    full.store(true, Relaxed);
    h.give(&card, &[1, 2]);
    h.wait(&card, 3500);
    let o = h.page.open.as_ref().unwrap();
    assert!(o.store.failed.is_some() && o.store.unsaved());
    // put away it lies in the pile as it is, and can be taken out again
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    assert!(h.page.open.is_none() && !h.page.back && h.page.unsaved());
    assert_eq!((h.page.shelf.count(), h.page.shelf.tape().unwrap().tracks.len()), (1, 2));
    h.press(&card, Keys::A);
    h.give(&card, &[3]);
    assert_eq!(h.songs().count(false), 3);
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    assert!(h.page.open.is_none());
    // the page is left and opened again: there it is
    h.press(&card, Keys::B);
    assert!(h.page.back);
    h.page.leave(&mut Vec::new());
    h.page = Mix::default();
    h.wait(&card, 1000);
    assert_eq!((h.page.shelf.count(), h.page.shelf.tape().unwrap().tracks.len()), (1, 3));
    assert!(h.page.unsaved());
    // left once more, and as soon as there is room it is on the card
    h.page.leave(&mut Vec::new());
    h.page = Mix::default();
    full.store(false, Relaxed);
    h.wait(&card, 6000);
    assert!(!h.page.unsaved() && h.page.shelf.count() == 1);
    let names = ft_drawer::tape::list(&card, Drawer::Ctr).unwrap();
    assert_eq!(names, ["2026-12-25.m3u8"]);
    assert_eq!(Tape::open(&card, Drawer::Ctr, &names[0]).unwrap().tracks.len(), 3);
}
/// What is chosen stays chosen when the card has something new to say: the pen may be on its way to the bin.
#[test]
fn the_chosen_one_stays() {
    let bad = core::sync::atomic::AtomicBool::new(false);
    let fails = |call: &str, _: &str| bad.load(Relaxed) && matches!(call, "write" | "write_at" | "rename");
    let card = Moody { card: Mem::new(), fails };
    for (name, n) in [("가", 1), ("나", 2), ("다", 3)] {
        let songs = "/x.mp3\n".repeat(n);
        card.card.put(&format!("{OWN}/{name}.m3u8"), format!("#EXTM3U\n#PLAYLIST:{name}\n{songs}"));
    }
    let mut h = Hands::<Mix>::on(&card);
    let name = |h: &Hands<Mix>| h.page.shelf.case().unwrap().name.clone();
    // one is put away, and while the card still has to do with it another one is chosen
    h.press(&card, Keys::X);
    h.give(&card, &[4]);
    h.may.1 = false;
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    h.press(&card, Keys::DOWN);
    h.press(&card, Keys::DOWN);
    assert_eq!((name(&h), h.page.shelf.count()), ("나.m3u8".into(), 4));
    h.may.1 = true;
    h.wait(&card, 1000);
    assert_eq!((name(&h), h.page.unsaved()), ("나.m3u8".into(), false));
    // and one that the card does not let go of at first is not back in the pile, but gone as soon as it does
    bad.store(true, Relaxed);
    h.tap(&card, middle(THROW));
    h.wait(&card, 3000);
    assert_eq!((h.page.shelf.count(), h.page.unsaved()), (3, true));
    bad.store(false, Relaxed);
    h.wait(&card, 6000);
    let names = ft_drawer::tape::list(&card, Drawer::Ctr).unwrap();
    assert_eq!((names.len(), names.contains(&"나.m3u8".into()), h.page.unsaved()), (3, false, false));
}
/// Tapes are made, changed, put away, taken out again and thrown away while the card refuses, is busy, or belongs to the music,
/// and the page is left now and then. In the end the card has every tape as it was seen last, and no other one.
#[test]
fn an_evening_with_a_bad_card() {
    let bad = core::sync::atomic::AtomicBool::new(false);
    let fails = |call: &str, _: &str| bad.load(Relaxed) && matches!(call, "write" | "write_at" | "rename" | "make_dir");
    for seed in 0..16 {
        let card = Moody { card: Mem::new(), fails };
        let mut h = Hands::<Mix>::on(&card);
        let mut r = Rng::new(seed);
        let on = |t: &Tape| t.tracks.iter().map(|t| t.path.clone()).collect::<Vec<_>>();
        // the tapes as they should be, and which of them is on the desk
        let (mut all, mut at) = (vec![vec![]], Some(0));
        for n in 0..150 {
            let now = |h: &Hands<Mix>| on(&h.page.open.as_ref().unwrap().songs.tape(false));
            bad.store(r.below(3) == 0, Relaxed);
            h.may.1 = r.below(4) > 0;
            match (at, r.below(9)) {
                (Some(_), 8) => {
                    let o = h.page.open.as_mut().unwrap();
                    o.songs.change(|l| l.title = ["", "여름", "겨울"][r.below(3) as usize].into());
                    o.store.touched();
                    h.wait(&card, r.below(2) * 3200);
                }
                (Some(i), 0..=2) => {
                    h.give(&card, &[r.below(40), r.below(40)]);
                    all[i] = now(&h);
                }
                (Some(i), 3) => {
                    let o = h.page.open.as_mut().unwrap();
                    let b = o.songs.count(false) == 0;
                    o.songs.remove(b, 0);
                    o.store.touched();
                    all[i] = now(&h);
                }
                (Some(i), 4..=6) => {
                    let (empty, new) = (all[i].is_empty(), h.page.open.as_ref().unwrap().store.name.is_none());
                    for _ in 0..3 {
                        if h.page.open.is_some() {
                            h.press(&card, Keys::B);
                            h.wait(&card, r.below(3) * 1000);
                        }
                    }
                    h.wait(&card, 1600);
                    assert!(h.page.open.is_none(), "{seed} {n}: it cannot be put away");
                    if empty && new && !h.page.shelf.tape().is_some_and(|t| t.tracks.is_empty()) {
                        all.remove(i);
                    }
                    at = None;
                }
                (None, 0..=1) => {
                    let to = [Keys::DOWN, Keys::UP][r.below(2) as usize];
                    (0..r.below(4)).for_each(|_| h.press(&card, to));
                }
                (None, 2..=4) if h.page.shelf.count() > 0 => {
                    h.press(&card, Keys::A);
                    h.wait(&card, 300);
                    assert!(h.page.open.is_some(), "{seed} {n}: it cannot be taken out");
                    let is = now(&h);
                    at = all.iter().position(|a| *a == is);
                    assert!(at.is_some(), "{seed} {n}: nobody made {is:?}");
                }
                (None, 5) => {
                    h.press(&card, Keys::X);
                    all.push(vec![]);
                    at = Some(all.len() - 1);
                }
                (None, 6) if all.len() > 2 && h.page.shelf.count() > 0 => {
                    let Some(is) = h.page.shelf.tape().map(on) else { panic!("{seed} {n}: nobody has read it") };
                    h.tap(&card, middle(THROW));
                    all.remove(all.iter().position(|a| *a == is).unwrap());
                }
                (None, _) => {
                    h.page.leave(&mut vec![]);
                    h.page = Mix::default();
                    h.wait(&card, 400);
                    at = h.page.open.is_some().then(|| {
                        all.push(vec![]);
                        all.len() - 1
                    });
                }
                _ => h.wait(&card, r.below(4) * 1000),
            }
            assert_eq!(at.is_some(), h.page.open.is_some(), "{seed} {n}");
        }
        bad.store(false, Relaxed);
        h.may.1 = true;
        h.page.put_away();
        h.wait(&card, 9000);
        assert!(!h.page.unsaved());
        let names = ft_drawer::tape::list(&card, Drawer::Ctr).unwrap();
        let mut is: Vec<_> = names.iter().map(|n| on(&Tape::open(&card, Drawer::Ctr, n).unwrap())).collect();
        all.retain(|a| !a.is_empty());
        is.retain(|a| !a.is_empty());
        all.sort();
        is.sort();
        assert_eq!(is, all, "{seed}");
    }
}
/// Y and A put the song that is on onto the tape, however often. Undo is one step further up.
#[test]
fn with_two_buttons() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    for n in 1..4 {
        h.press(&card, Keys::Y);
        h.press(&card, Keys::A);
        h.wait(&card, 500);
        assert_eq!(h.songs().count(false), n);
    }
    h.press(&card, Keys::Y);
    h.press(&card, Keys::UP);
    h.press(&card, Keys::A);
    h.wait(&card, 500);
    assert_eq!(h.songs().count(false), 2);
}
/// The first time that it cannot be saved is when it is put away: it stays, so that one sees it.
#[test]
fn it_stays_once() {
    let fails = |call: &str, _: &str| matches!(call, "write" | "write_at");
    let card = Moody { card: Mem::new(), fails };
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &[1, 2]);
    h.press(&card, Keys::B);
    h.wait(&card, 2500);
    assert!(h.page.open.as_ref().is_some_and(|o| o.store.failed.is_some()));
    h.press(&card, Keys::B);
    assert!(h.page.open.is_none() && h.page.shelf.count() == 1);
}
/// The music needs the card for seconds while the tape is still changed.
#[test]
fn a_change_while_the_card_is_busy() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.may = (true, false);
    h.give(&card, &[1, 2]);
    h.wait(&card, 3500);
    h.give(&card, &[3]);
    h.press(&card, Keys::B);
    h.wait(&card, 3000);
    assert!(h.page.open.is_none(), "nobody waits for longer");
    assert_eq!((h.page.shelf.count(), h.page.shelf.tape().unwrap().tracks.len()), (1, 3));
    h.may = (true, true);
    h.wait(&card, 600);
    assert!(!h.page.unsaved());
    let name = h.page.shelf.case().unwrap().name.clone();
    assert_eq!(name, "2026-12-25.m3u8");
    assert_eq!(Tape::open(&card, Drawer::Ctr, &name).unwrap().tracks.len(), 3);
    // the console is closed at such a moment
    h.press(&card, Keys::A);
    h.wait(&card, 300);
    h.may = (true, false);
    h.give(&card, &[4]);
    h.wait(&card, 3500);
    h.give(&card, &[5]);
    let mut out = vec![];
    h.page.hand_in(&mut out);
    let works: Vec<_> = out.into_iter().filter_map(|i| if let Intent::Work(w) = i { Some(w) } else { None }).collect();
    let b = work::Bench::new(&card, (true, true), crate::hands::TODAY, 0, true);
    assert_eq!(works.len(), 1);
    while works[0].step(&b) != work::Go::Over {}
    assert_eq!(Tape::open(&card, Drawer::Ctr, &name).unwrap().tracks.len(), 5);
}
/// What is thrown away can be found again in the tin, also when it was made a moment ago.
#[test]
fn into_the_tin() {
    let card = Mem::new();
    let tin = || card.paths().into_iter().filter(|p| p.contains("/Trash/") && p.ends_with(".m3u8")).collect::<Vec<_>>();
    let mut h = Hands::<Mix>::on(&card);
    let last = |h: &mut Hands<Mix>| {
        // the choice begins below "Undo"
        let up = 1 + h.songs().can_undo() as usize;
        h.press(&card, Keys::Y);
        h.wait(&card, 300);
        (0..up).for_each(|_| h.press(&card, Keys::UP));
        h.press(&card, Keys::A);
        h.wait(&card, 600);
    };
    h.give(&card, &[1, 2]);
    last(&mut h);
    assert!(h.page.open.is_none() && !h.page.unsaved());
    assert_eq!((ft_drawer::tape::list(&card, Drawer::Ctr).unwrap().len(), tin().len()), (0, 1));
    assert_eq!(Tape::read(&card.read(&tin()[0], 9999).unwrap()).unwrap().tracks.len(), 2);
    // while it gets another name
    h.press(&card, Keys::X);
    h.give(&card, &[3]);
    h.wait(&card, 3500);
    h.page.open.as_mut().unwrap().songs.change(|l| l.title = "밤".into());
    h.page.open.as_mut().unwrap().store.touched();
    last(&mut h);
    assert_eq!((ft_drawer::tape::list(&card, Drawer::Ctr).unwrap().len(), tin().len()), (0, 2));
    assert_eq!(h.page.shelf.count(), 0);
    // nothing on it, nothing in the tin
    h.press(&card, Keys::X);
    last(&mut h);
    assert!(h.page.open.is_none());
    assert_eq!(tin().len(), 2);
}
/// Whoever changes the tape that plays hears what is on it.
#[test]
fn it_is_changed_while_it_plays() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    let queue = |h: &Hands<Mix>| h.demo.queue.iter().map(|q| q.song).collect::<Vec<_>>();
    h.give(&card, &[3, 5]);
    h.tap(&card, middle(PLAY));
    h.give(&card, &[8, 9]);
    assert_eq!((queue(&h), h.demo.now().id), (vec![3, 5, 8, 9], 3));
    let change = |h: &mut Hands<Mix>, f: &dyn Fn(&mut Songs)| {
        f(&mut h.page.open.as_mut().unwrap().songs);
        h.wait(&card, 100);
    };
    change(&mut h, &|s| s.shift(false, 0, 2));
    assert_eq!((queue(&h), h.demo.now().id, h.demo.at), (vec![5, 8, 3, 9], 3, 2));
    // the one that plays goes to the other side: the next one
    change(&mut h, &|s| s.across(false, 2));
    assert_eq!((queue(&h), h.demo.now().id), (vec![5, 8, 9], 9));
    // it still ends where the side ends now
    h.demo.tape = true;
    let long = h.demo.now().len_ms;
    h.demo.obey(&Intent::Seek(long - 200));
    h.wait(&card, 1000);
    let o = h.page.open.as_ref().unwrap();
    assert_eq!((o.plays, o.over), (None, Some(false)));
    // somebody else's queue is left alone
    h.demo.obey(&Intent::Play(Lists::Songs, 4));
    let was = queue(&h);
    h.give(&card, &[11]);
    assert_eq!(queue(&h), was);
}
/// A song that is pushed in between does not end the side, and the tape stands still meanwhile.
#[test]
fn a_song_in_between() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &[3, 5, 8]);
    h.tap(&card, middle(PLAY));
    h.wait(&card, 2000);
    h.demo.obey(&Intent::Push(20, true));
    h.demo.obey(&Intent::Next);
    h.wait(&card, 500);
    let o = h.page.open.as_ref().unwrap();
    assert_eq!((h.demo.now().id, o.plays), (20, Some(false)));
    assert!((1500..3000).contains(&o.heard), "{}", o.heard);
    h.demo.obey(&Intent::Next);
    h.wait(&card, 500);
    let o = h.page.open.as_ref().unwrap();
    assert_eq!((h.demo.now().id, o.plays), (5, Some(false)));
    assert!(o.heard / 1000 >= h.songs().before(false, 1));
}
#[test]
fn the_tape_is_wound() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &[3, 5, 8]);
    let at = |h: &Hands<Mix>, i: usize, half: f32| {
        let s = h.songs();
        let secs = s.before(false, i) as f32 + half * s.track(false, i).unwrap().seconds.unwrap() as f32;
        (18.0 + secs / 1800.0 * 216.0, 160.0)
    };
    // it stands: it plays from there
    let p = at(&h, 1, 0.5);
    h.tap(&card, p);
    assert_eq!(h.demo.now().id, 5);
    let half = h.demo.now().len_ms / 2;
    assert!(h.demo.now().ms.abs_diff(half) < 6000, "{} {half}", h.demo.now().ms);
    // it plays: within the song, and to another one; the pen takes its time
    let p = at(&h, 1, 0.1);
    h.tap(&card, p);
    assert!(h.demo.now().id == 5 && h.demo.now().ms < half);
    let p = at(&h, 2, 0.5);
    (0..90).for_each(|i| h.frame(&card, Some((p.0 - 30.0 + (i as f32).min(30.0), p.1)), Keys(0)));
    h.wait(&card, 100);
    assert_eq!(h.demo.now().id, 8);
    // where nothing is on it, nothing happens
    let was = h.demo.now().ms;
    h.tap(&card, (18.0 + 214.0, 160.0));
    assert!(h.demo.now().id == 8 && h.demo.now().ms >= was);
}
/// New ones take their colours in turn, and are as long as the last one.
#[test]
fn a_new_one_is_not_like_the_last() {
    let card = Mem::new();
    card.put(&format!("{OWN}/a.m3u8"), b"#EXTM3U\n#DSI-TAPE:kind=C90,side=A,color=0\nx.mp3\n".to_vec());
    let mut h = Hands::<Mix>::on(&card);
    h.press(&card, Keys::X);
    assert_eq!((h.songs().look.color, h.songs().look.kind), (1, Kind::C90));
}
/// The card is gone, and with it everybody who would say so: it must not look as if the tape lay on it.
#[test]
fn a_card_that_says_nothing() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.may = (false, false);
    h.give(&card, &[1, 2]);
    // three seconds of calm, and as many until a song has begun
    h.wait(&card, 6000);
    assert!(!h.page.open.as_ref().unwrap().store.off());
    h.wait(&card, 2500);
    assert!(h.page.open.as_ref().unwrap().store.off());
    h.press(&card, Keys::B);
    h.wait(&card, 2000);
    assert!(h.page.open.is_none() && h.page.shelf.is_off());
    h.may = (true, true);
    h.wait(&card, 600);
    assert!(!h.page.unsaved() && !h.page.shelf.is_off());
}
/// The card answers late, and by then there is another one on the desk.
#[test]
fn the_one_on_the_desk_stays() {
    let card = Mem::new();
    card.put(&format!("{OWN}/a.m3u8"), b"#EXTM3U\nx.mp3\n".to_vec());
    let mut h = Hands::<Mix>::on(&card);
    h.may = (false, false);
    h.press(&card, Keys::A);
    h.press(&card, Keys::X);
    h.give(&card, &[1, 2, 3]);
    h.may = (true, true);
    h.wait(&card, 500);
    assert_eq!(h.songs().count(false), 3);
}
/// The chart gives a title, a colour and lengths. The same tape is not made a second time.
#[test]
fn a_tape_of_the_month() {
    let card = Mem::new();
    let songs: Vec<(u32, u32)> = (0..14).map(|i| (i, 200)).collect();
    let tape = |n: usize| Given::Tape { title: "12월의 노래".into(), color: 2, songs: songs[..n].to_vec() };
    for (n, tapes) in [(14, 1), (14, 1), (13, 2), (13, 2)] {
        let mut h = Hands::new(Mix::default());
        h.page.given(tape(n));
        h.wait(&card, 800);
        let s = h.songs();
        assert_eq!((&s.look.title[..], s.look.color, s.count(false) + s.count(true)), ("12월의 노래", 2, n));
        assert!(s.count(true) > 0 && s.over(false) == 0);
        h.press(&card, Keys::B);
        h.wait(&card, 1000);
        assert!(h.page.back());
        assert_eq!(ft_drawer::tape::list(&card, Drawer::Ctr).unwrap().len(), tapes);
    }
}
/// The library is still being made: nobody knows how long the songs are, but their files do.
#[test]
fn songs_are_measured() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    let long = 8000 * 1500u32;
    let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    for v in [16, 1 | 1 << 16, 8000, 8000, 1 | 8 << 16] {
        wav.extend(u32::to_le_bytes(v));
    }
    wav.extend(b"data");
    wav.extend(u32::to_le_bytes(long));
    wav.resize(44 + long as usize, 128);
    for id in [3, 5] {
        h.demo.songs[id as usize].ms = 0;
        card.put(&h.demo.file_of(id).0, wav.clone());
    }
    h.give(&card, &[3, 5]);
    h.wait(&card, 300);
    assert_eq!(h.songs().seconds(false), 3000);
    // a list without sides and lengths gets sides as soon as it is known how long it is
    let list: String = [3, 5].iter().map(|&i| format!("{}\n", h.demo.file_of(i).0)).collect();
    card.put(&format!("{OWN}/zz.m3u8"), format!("#EXTM3U\n{list}").into_bytes());
    let mut h2 = Hands::new(Mix::default());
    [3, 5].iter().for_each(|&i| h2.demo.songs[i as usize].ms = 0);
    h2.wait(&card, 400);
    h2.page.shelf.choose_named("zz.m3u8");
    h2.wait(&card, 300);
    h2.press(&card, Keys::A);
    h2.wait(&card, 500);
    assert_eq!((h2.songs().count(false), h2.songs().count(true), h2.songs().look.kind), (1, 1, Kind::C60));
}
#[test]
fn two_thousand_tapes_and_long_ones() {
    let card = Mem::new();
    let long = "가나다라 마바사 ".repeat(12);
    for i in 0..1990 {
        card.put(&format!("{OWN}/{i:04}.m3u8"), format!("#EXTM3U\n#PLAYLIST:{long}\nx{i}.mp3\n").into_bytes());
    }
    let songs: String = (0..3000).map(|i| format!("#EXTINF:200,{long}{i}\n/M/{i}.mp3\n")).collect();
    card.put(&format!("{OWN}/zz.m3u8"), format!("#EXTM3U\n#PLAYLIST:{long}{long}\n{songs}").into_bytes());
    card.put(&format!("{OWN}/zzz.m3u8"), vec![0xFF; 500]);
    let mut h = Hands::<Mix>::on(&card);
    assert_eq!(h.page.shelf.count(), 1992);
    h.page.shelf.choose(1991);
    h.wait(&card, 500);
    assert!(h.page.shelf.broken());
    h.press(&card, Keys::A);
    h.wait(&card, 500);
    assert!(h.page.open.is_none(), "nobody can read it");
    h.press(&card, Keys::UP);
    h.press(&card, Keys::A);
    h.wait(&card, 1500);
    let s = h.songs();
    assert_eq!(s.count(false) + s.count(true), songs::MOST);
    // more than goes onto a tape: it is never written back without its end, and what is made of it is another one
    let before = card.read(&format!("{OWN}/zz.m3u8"), 1 << 20).unwrap();
    let o = h.page.open.as_mut().unwrap();
    (0..5).for_each(|_| o.songs.remove(false, 0));
    o.store.touched();
    h.wait(&card, 3500);
    h.press(&card, Keys::B);
    h.wait(&card, 1500);
    assert_eq!(card.read(&format!("{OWN}/zz.m3u8"), 1 << 20).unwrap(), before);
    let new = &h.page.shelf.case().unwrap().name;
    assert_eq!(h.page.shelf.count(), 1993);
    assert_eq!(Tape::open(&card, Drawer::Ctr, new).unwrap().tracks.len(), songs::MOST - 5);
}
#[test]
fn it_is_written_on() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &[1]);
    h.press(&card, Keys::X);
    assert!(h.page.typing.is_some());
    h.page.typing.as_mut().unwrap().editor.set("비 오는 날: 1/2");
    h.wait(&card, 48);
    h.tap(&card, middle(DONE));
    assert_eq!(h.songs().look.title, "비 오는 날: 1/2");
    h.wait(&card, 1000);
    assert_eq!(ft_drawer::tape::list(&card, Drawer::Ctr).unwrap(), ["비 오는 날 1 2.m3u8"]);
    // thrown away it lies in the tin, and the page starts anew
    h.page.throw(
        &Moment { model: &h.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 },
        &Input::default(),
        &mut vec![],
    );
    assert!(h.page.open.is_none());
}
/// Whatever lies there, a tape or a disc, open or in the pile: when nothing moves, nothing is drawn.
#[test]
fn what_lies_still_is_not_drawn() {
    for kind in [Kind::C60, Kind::C90, Kind::Cd80] {
        let card = Mem::new();
        let mut h = Hands::<Mix>::on(&card);
        h.demo.state = Playing::Paused;
        h.give(&card, &[3, 5]);
        let o = h.page.open.as_mut().unwrap();
        o.songs.set_kind(kind);
        o.store.touched();
        for open in [true, false] {
            h.wait(&card, 8000);
            assert_eq!(h.page.open.is_some(), open);
            let before = h.pictures;
            h.wait(&card, 4000);
            assert_eq!(h.pictures - before, 0, "{kind:?}, open: {open}");
            h.press(&card, Keys::B);
        }
    }
}
/// The paper rolls on by its weight and comes to rest: the speed of a pen that is long gone does not push it again and again,
/// neither to its end nor against it, where every picture would be drawn for nothing.
#[test]
fn a_push_ends() {
    let card = Mem::new();
    let mut h = Hands::<Mix>::on(&card);
    h.give(&card, &(0..40).collect::<Vec<_>>());
    h.wait(&card, 4000);
    h.page.open.as_mut().unwrap().inlay.roll.go(0.0);
    let push = |h: &mut Hands<Mix>, by: f32| {
        for n in 0..6 {
            h.frame(&card, Some((80.0, 100.0 - by * n as f32)), Keys(0));
        }
        let at = h.page.open.as_ref().unwrap().inlay.roll.at;
        h.wait(&card, 4000);
        (at, h.page.open.as_ref().unwrap().inlay.roll.at)
    };
    let (up, rest) = push(&mut h, 4.0);
    assert!(rest > up + 40.0 && rest < 40.0 * 24.0 - inlay::LIST.h - 100.0, "{up} {rest}");
    for _ in 0..3 {
        push(&mut h, 14.0);
    }
    let was = h.pictures;
    // the bar has one for every second of the song
    h.wait(&card, 8000);
    assert!(h.pictures <= was + 9, "it comes to rest: {}", h.pictures - was);
}
