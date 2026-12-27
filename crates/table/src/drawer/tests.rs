// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use alloc::{boxed::Box, format};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use ft_base::{
    files::{Entry, Mem},
    Date, Error, Files, Res, Rng, Source,
};
use ft_drawer::store;
use ft_view::{
    demo::Demo,
    work::{Bench, Go, Work},
};

fn full() -> Drawer {
    let mut d = Drawer::new(|_| true);
    d.furnish(&[]);
    d
}
/// How much of a thing can be touched, in squares of 8 by 8 points
fn room(d: &Drawer, t: &Lying) -> usize {
    grid(&d.shape(t).expect("it is seen")).filter(|&p| d.hit(p) == Some(t.id)).count()
}
/// How far something sticks out of its floor, in points
fn outside(d: &Drawer, t: &Lying) -> f32 {
    let [l, up, r, b] = d.shape(t).expect("it is seen").whole();
    let mut from = 0.0;
    let mut least = f32::MAX;
    for wide in ROOMS {
        least = least.min((from - l).max(r - from - wide));
        from += wide + WALL;
    }
    least.max(-up).max(b - HIGH)
}
/// As long as pages are missing, a compartment may be empty: nobody should open the drawer and find nothing.
#[test]
fn opens_where_something_lies() {
    for there in
        [|_| true, |n| crate::MADE.contains(&n) || n < 32, |n| n < 32, |n| n == toy::SPRING] as [fn(u8) -> bool; 4]
    {
        let mut d = Drawer::new(there);
        d.furnish(&[]);
        assert!(d.things.iter().any(|t| (t.at.0 - d.push.at).abs() < 120.0), "nothing at {}", d.push.at);
        assert!(d.push.at >= push::FIRST && d.push.at <= push::LAST);
    }
    // one who has not made anything yet sees toys
    assert!(full().push.at >= push::WIDE - push::ROOMS[2]);
}
#[test]
fn everything_can_be_touched() {
    let d = full();
    assert_eq!(d.things.len(), THINGS.len());
    for t in &d.things {
        assert!(room(&d, t) >= ENOUGH, "{:?} at {:?}", t.id, t.at);
    }
}
/// Compare every exposed point with an exhaustive search, including two layers that just touch.
#[test]
fn clipping_the_grid_search_keeps_every_visible_point() {
    let mut d = full();
    let mut rng = Rng::new(733);
    for k in 0..d.things.len() {
        d.things[k].at = (100., 80.);
        if k == 2 {
            let right = d.shape(&d.things[0]).unwrap().whole()[2];
            d.things[1].at.0 = right - d.shape(&d.things[1]).unwrap().reach[0];
        }
        let around = d.things[k].at.0;
        let shapes: Vec<_> = d
            .things
            .iter()
            .enumerate()
            .filter(|(i, t)| *i != k && (t.at.0 - around).abs() < 250.)
            .filter_map(|(_, t)| d.shape(t))
            .collect();
        let actual = d.open(k);
        assert_eq!(actual.len(), shapes.len());
        for (i, t) in shapes.iter().enumerate() {
            let all: Vec<_> = grid(t).filter(|&p| !shapes[i + 1..].iter().any(|s| s.has(p))).collect();
            assert_eq!(actual[i], (t.whole(), all));
        }
        if k > 1 {
            d.things[k].at = (rng.range(50., 330.), rng.range(35., 110.));
            d.things[k].turn = rng.range(-0.3, 0.3);
        }
    }
}
/// Nothing is cut by the wood, neither where it lies at first nor in the text that says so.
#[test]
fn everything_lies_on_a_floor() {
    let d = full();
    for (t, first) in d.things.iter().zip(THINGS) {
        let at = (first.at.0 as f32, first.at.1 as f32);
        assert_eq!(t.at, on_floor(at, d.shape(t).unwrap().reach), "straight outline of {:?}", t.id);
        assert!(outside(&d, t) <= 0.01, "{:?} sticks out by {}", t.id, outside(&d, t));
        let far = (t.at.0 - first.at.0 as f32).abs().max((t.at.1 - first.at.1 as f32).abs());
        assert!(far <= 2.0, "{:?} lies {far} points beside its place in layout.py", t.id);
    }
}
/// A thousand times something is laid down anywhere: it never covers another one completely, and lies on a floor.
#[test]
fn laid_down_anywhere() {
    let (mut d, mut rng) = (full(), Rng::new(5));
    for _ in 0..1_000 {
        let id = d.things[rng.below(d.things.len() as u32) as usize].id;
        d.lift(id, None);
        d.carry(id, (rng.range(-50.0, WIDE + 50.0), rng.range(-50.0, HIGH + 50.0)));
        d.settle(id);
        d.does = Does::Nothing;
        assert!(outside(&d, d.find(id).unwrap()) <= 0.01);
        for t in &d.things {
            assert!(room(&d, t) >= ENOUGH, "{:?} at {:?}: {}", t.id, t.at, room(&d, t));
        }
    }
}
/// Near its middle a thing answers without a look at its outline: never where it is not.
#[test]
fn the_quick_answer_is_right() {
    for t in THINGS {
        let s = Shape::new((0.0, 0.0), 0.0, Outline::Round(t.lies.outline));
        assert!(s.deep > 25.0, "thing {}: {}", t.number, s.deep);
        for (x, y) in (0..14_400).map(|i| ((i % 120) as f32 - 60.0, (i / 120) as f32 - 60.0)) {
            assert_eq!(s.has((x, y)), inside(t.lies.outline, (x, y)), "thing {} at {x} {y}", t.number);
        }
    }
}
/// The cross comes to everything, from wherever it begins.
#[test]
fn the_cross_goes_everywhere() {
    let mut d = full();
    let mut seen = alloc::vec![d.things[0].id];
    let mut i = 0;
    while i < seen.len() {
        for way in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            d.chosen = Some(seen[i]);
            if let Some(to) = d.next(way).filter(|t| !seen.contains(t)) {
                seen.push(to);
            }
        }
        i += 1;
    }
    let missing: Vec<Id> = d.things.iter().map(|t| t.id).filter(|t| !seen.contains(t)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}
/// It opens where it stood.
#[test]
fn it_opens_where_it_stood() {
    let mut h = Hands::with(&[], &[]);
    h.wait(60);
    let first = h.d.push.at;
    assert!(h.kept.is_none());
    h.d.push.see(push::FIRST, 0.0);
    h.wait(2000);
    assert!(first - h.d.push.at > 100.0);
    let kept = h.kept.clone().expect("written down when it came to rest");
    assert_eq!(Hands::with(&[], &kept).d.push.at, h.d.push.at);
    // from a time when this was not written down
    let old = [&kept[..1], &kept[4..]].concat();
    let old = Hands::with(&[], &old);
    assert_eq!(old.d.things.len(), h.d.things.len());
    assert_eq!(old.d.push.at, first);
}
/// What was written down comes back, whatever else is in there.
#[test]
fn places_are_remembered() {
    let mut d = full();
    let id = Id::Thing(page::NOTE);
    d.lift(id, None);
    d.carry(id, (300.0, 60.0));
    d.settle(id);
    let b = written(&d.things, d.push.at);
    assert!(b.len() <= 1024);
    let mut again = Drawer::new(|_| true);
    again.furnish(&b);
    let place = |d: &Drawer| {
        let round = |v: f32| libm::roundf(v) as i32;
        d.things.iter().map(|t| (t.id, round(t.at.0), round(t.at.1))).collect::<Vec<_>>()
    };
    assert_eq!(place(&d), place(&again));

    let mut rng = Rng::new(9);
    for _ in 0..500 {
        let mut b = b[..rng.below(b.len() as u32) as usize].to_vec();
        for _ in 0..4 {
            let at = rng.below(b.len().max(1) as u32) as usize;
            if let Some(x) = b.get_mut(at) {
                *x = rng.below(256) as u8;
            }
        }
        let mut d = Drawer::new(|_| true);
        d.furnish(&b);
        assert_eq!(d.things.iter().filter(|t| matches!(t.id, Id::Thing(_))).count(), THINGS.len());
        let seen = d.things.iter().filter(|t| d.is_seen(t.id));
        seen.for_each(|t| assert!(outside(&d, t) <= 0.01, "{:?}", t.at));
    }
}

/// A card that can be pulled out
pub struct Card(pub Mem, pub AtomicBool);
impl Card {
    fn there(&self) -> Res<&Mem> {
        if self.1.load(Relaxed) {
            Err(Error::Io(5))
        } else {
            Ok(&self.0)
        }
    }
}
impl Files for Card {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        self.there()?.open(path)
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.there()?.list(dir, each)
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.there()?.size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.there()?.write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.there()?.write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.there()?.remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.there()?.rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.there()?.make_dir(path)
    }
}
/// Somebody in front of the drawer: pen, buttons, a card and the worker that asks it
struct Hands {
    d: Drawer,
    demo: Demo,
    card: Card,
    /// The card may be read, may be written.
    may: (bool, bool),
    now: u32,
    work: Vec<(Work, u32)>,
    kept: Option<Vec<u8>>,
    taken: Vec<(u8, Given)>,
}
const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 21, min: 14, sec: 0 };
fn memo(card: &Mem, name: &str) {
    card.put(&format!("{}/{name}.txt", store::ROOT), name.as_bytes());
}
impl Hands {
    /// `memos`: `2026-12/1224-2000`
    fn with(memos: &[&str], kept: &[u8]) -> Hands {
        let card = Card(Mem::new(), AtomicBool::new(false));
        memos.iter().for_each(|m| memo(&card.0, m));
        let mut h = Hands {
            d: Drawer::new(|_| true),
            demo: Demo::new(),
            card,
            may: (true, true),
            now: 1000,
            work: Vec::new(),
            kept: None,
            taken: Vec::new(),
        };
        h.demo.status.date = TODAY;
        h.d.furnish(kept);
        h
    }
    fn frame(&mut self, touch: Option<(f32, f32)>, keys: Keys) -> bool {
        self.now += 16;
        let i = Input { now: self.now as _, dt: 16, keys, touch, ..Input::default() };
        let m = Moment { model: &self.demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = Vec::new();
        let (moves, taken) = self.d.step(&m, &i, &mut out);
        self.taken.extend(taken);
        for o in out {
            match o {
                Intent::Work(w) => self.work.push((w, 0)),
                Intent::Keep(_, b) => self.kept = Some(b),
                _ => {}
            }
        }
        for _ in 0..4 {
            let Some(i) = self.work.iter().position(|w| w.1 <= self.now) else { break };
            let (w, _) = self.work.remove(i);
            match w.step(&Bench::new(&self.card, self.may, TODAY, self.now, false)) {
                Go::On => self.work.push((w, 0)),
                Go::Wait(ms) => self.work.push((w, self.now + ms)),
                Go::Over => {}
            }
        }
        moves
    }
    fn wait(&mut self, ms: u32) {
        (0..ms / 16).for_each(|_| _ = self.frame(None, Keys(0)));
    }
    fn hold(&mut self, k: Keys, ms: u32) {
        (0..ms / 16).for_each(|_| _ = self.frame(None, k));
        self.frame(None, Keys(0));
    }
    fn tap(&mut self, id: Id) {
        let at = self.d.find(id).unwrap().at;
        let p = Some((at.0 - self.d.push.at + 160.0, at.1 + TOP));
        (0..3).for_each(|_| _ = self.frame(p, Keys(0)));
        self.wait(32);
    }
    /// The page that was taken out last closes. For a moment nothing counts: whatever is still held was meant for it.
    fn put(&mut self) {
        self.d.put(self.taken.last().map_or(0, |t| t.0));
        self.wait(48);
    }
    fn made(&self) -> Vec<Id> {
        self.d.things.iter().map(|t| t.id).filter(|t| matches!(t, Id::Made(_)) && self.d.is_seen(*t)).collect()
    }
    /// A thing can be taken out with the buttons and be put back: the drawer is alive.
    fn alive(&mut self) {
        self.taken.clear();
        self.hold(Keys::B, 60);
        self.hold(Keys::RIGHT, 60);
        self.hold(Keys::A, 60);
        self.wait(400);
        assert_eq!(self.taken.len(), 1, "{:?} {:?}", self.d.does, self.d.chosen);
        self.put();
        self.wait(400);
        assert_eq!((self.d.does, self.d.back), (Does::Nothing, 0.0));
    }
}
/// Dropped into the tin by the buttons: nobody holds it any more, and the next A does not take it out.
#[test]
fn dropped_into_the_tin_by_the_buttons() {
    let mut h = Hands::with(&["2026-12/1224-2000"], &[]);
    h.wait(500);
    let id = h.made()[0];
    h.d.chosen = Some(id);
    h.hold(Keys::A, 700);
    assert!(matches!(h.d.does, Does::Carry { grip: None, .. }));
    h.wait(500);
    assert!(!h.frame(None, Keys(0)), "in the hand and still: no new pictures");
    let tin = h.d.find(Id::Thing(page::BIN)).unwrap().at;
    h.d.carry(id, tin);
    h.hold(Keys::A, 60);
    assert!(h.made().is_empty() && h.d.chosen.is_none());
    h.hold(Keys::A, 60);
    h.hold(Keys::A, 60);
    h.wait(400);
    assert!(h.d.find(id).is_none());
    h.put();
    h.alive();
}
/// It is taken away from the card while it is carried, touched or chosen.
#[test]
fn gone_out_of_the_hand() {
    for held in 0..3 {
        let mut h = Hands::with(&["2026-12/1224-2000", "2026-12/1223-2000"], &[]);
        h.wait(500);
        let id = *h.made().last().unwrap();
        h.d.push.at = 640.0;
        h.d.chosen = Some(id);
        match held {
            0 => h.hold(Keys::A, 700),
            1 => h.d.does = Does::Touch(Some(id)),
            _ => {}
        }
        h.card.0.remove(&format!("{}/2026-12/1224-2000.txt", store::ROOT)).unwrap();
        h.d.today.again(0, page::NOTE);
        h.wait(500);
        assert_eq!(h.made().len(), 1);
        h.alive();
    }
}
/// While something is on its way back into the drawer the next thing can be taken out, and the same one, too, without a jump.
#[test]
fn hands_are_quicker_than_things() {
    let (note, mix) = (Id::Thing(page::NOTE), Id::Thing(page::MIX));
    let mut h = Hands::with(&[], &[]);
    h.d.push.at = push::FIRST;
    h.wait(100);
    h.tap(note);
    h.wait(300);
    assert_eq!(h.taken.len(), 1);
    h.put();
    h.tap(mix);
    assert!(h.d.does == Does::Up(mix) && h.d.find(note).unwrap().up > 0.0);
    h.wait(300);
    assert_eq!(h.taken.len(), 2);
    h.put();
    // the same one again, before it lies
    let at = h.d.find(mix).unwrap().at;
    let p = Some((at.0 - h.d.push.at + 160.0, at.1 + TOP));
    h.frame(p, Keys(0));
    let mut was = falling(h.d.find(mix).unwrap().up);
    for _ in 0..12 {
        h.frame(None, Keys(0));
        let up = h.d.find(mix).unwrap().up;
        let now = if h.d.does == Does::Nothing { falling(up) } else { kit::ease(up) };
        assert!(now > 0.1 && (now - was).abs() < 0.2, "{was} {now}");
        was = now;
    }
    h.wait(300);
    assert_eq!(h.taken.len(), 3);
}
/// What was made lies where it was left: also when something else was moved before the card had answered, and in the same order.
#[test]
fn made_things_stay_where_they_were() {
    let memos = ["2026-12/1224-2000", "2026-12/1223-2000", "2026-12/1222-2000"];
    let mut h = Hands::with(&memos, &[]);
    h.wait(500);
    assert!(h.kept.is_some(), "new things are remembered where they came to lie");
    let ids = h.made();
    let lens = Id::Thing(page::SEARCH);
    for (id, at) in [(ids[2], (560.0, 30.0)), (ids[0], (700.0, 120.0)), (lens, (705.0, 100.0))] {
        h.d.lift(id, None);
        h.d.carry(id, at);
        h.d.does = Does::Nothing;
        h.d.settle(id);
    }
    h.d.things.iter_mut().filter(|t| t.id == ids[0]).for_each(|t| t.turn = ASKEW);
    let look = |d: &Drawer| -> Vec<(Id, i32, i32, i32)> {
        let round = |v: f32| libm::roundf(v) as i32;
        d.things.iter().map(|t| (t.id, round(t.at.0), round(t.at.1), round(t.turn * 100.0))).collect()
    };
    let before = look(&h.d);
    let mut again = Hands::with(&memos, &written(&h.d.things, h.d.push.at));
    // the pen is quicker than the card
    let kept = written(&again.d.things, again.d.push.at);
    let mut last = Hands::with(&memos, &kept);
    for h in [&mut again, &mut last] {
        assert!(h.made().is_empty() && h.d.next((0.0, 0.0)).is_some());
        h.wait(500);
        assert_eq!(look(&h.d), before);
    }
}
/// What was made is laid into the drawer paper by paper, from below, and no paper is empty that has something on it. When the
/// pictures do not come, the papers do.
#[test]
fn paper_by_paper() {
    let names: Vec<String> = (10..22).map(|d| format!("2026-12/12{d}-2000")).collect();
    let names: Vec<&str> = names.iter().map(|n| n.as_str()).collect();
    for slow in [false, true] {
        let mut h = Hands::with(&names, &[]);
        while h.d.pile.notes.is_empty() {
            h.frame(None, Keys(0));
        }
        h.card.1.store(slow, Relaxed);
        let mut were = h.made();
        for _ in 0..if slow { 172 } else { 72 } {
            h.frame(None, Keys(0));
            let are = h.made();
            assert!(are.len() <= were.len() + 1 && are.starts_with(&were));
            if let Some(Id::Made(id)) = are.last().filter(|_| are.len() > were.len()) {
                let n = h.d.pile.note(*id).unwrap();
                assert!(h.d.small.words(n).is_some() || slow, "{} is empty", n.file);
                assert!(h.d.find(Id::Made(*id)).unwrap().rise > 1.0);
            }
            were = are;
        }
        assert_eq!(were.len(), names.len());
        assert!(h.d.things.iter().all(|t| t.rise == 0.0));
    }
}
/// What lay there last time is seen before the months have been read. What is gone from the card goes then, and what is new comes.
#[test]
fn as_last_time() {
    let names = ["2026-12/1224-2000", "2026-12/1223-2000", "2026-10/1003-2000"];
    let mut h = Hands::with(&names, &[]);
    h.wait(3000);
    assert_eq!(h.made().len(), 3);
    let (card, kept) = (core::mem::replace(&mut h.card.0, Mem::new()), h.kept.unwrap());
    memo(&card, "2026-12/1225-0900");
    card.remove(&format!("{}/2026-10/1003-2000.txt", store::ROOT)).unwrap();

    let mut h = Hands::with(&[], &kept);
    h.card.0 = card;
    let mut out = Vec::new();
    h.d.pile.begin(&h.d.things, &mut out);
    h.work.extend(out.into_iter().filter_map(|o| if let Intent::Work(w) = o { Some((w, 0)) } else { None }));
    h.frame(None, Keys(0));
    h.frame(None, Keys(0));
    let files =
        |h: &Hands| -> Vec<String> { h.d.pile.notes.iter().map(|n| n.file.trim_end_matches(".txt").into()).collect() };
    assert_eq!(files(&h), names);
    h.wait(3000);
    assert_eq!(files(&h), ["2026-12/1225-0900", names[0], names[1]]);
    assert_eq!(h.made().len(), 3);
    // and it is known for the next time
    assert_eq!(store::known(&h.card.0).iter().map(|m| m.1.len()).sum::<usize>(), 3);
}
/// What is stuck to the lid is seen whenever the drawer is open, before anything from an earlier day.
#[test]
fn a_note_on_the_lid() {
    let mut h = Hands::with(&["2025-12/1225-2000"], &[]);
    let list = "[1103-0900.txt]\nkind=sticky\ndate=2026-11-03 09:00\npin=home\n\n[1104-0900.txt]\nkind=sticky\ndate=2026-11-04 09:00\npin=home\n\n[1105-0900.txt]\nkind=sticky\ndate=2026-11-05 09:00\npin=song\nsong=/a.mp3\n";
    h.card.0.put(&format!("{}/2026-11/month.ini", store::ROOT), list.as_bytes());
    ["1103", "1104", "1105"].iter().for_each(|d| memo(&h.card.0, &format!("2026-11/{d}-0900")));
    h.wait(800);
    let seen = |h: &Hands| h.d.today.shown.note.as_ref().map(|n| (n.date.year, n.date.month, n.date.day));
    assert_eq!(seen(&h), Some((2026, 11, 4)), "the newest one");
    for (day, next) in [(4, (2026, 11, 3)), (3, (2025, 12, 25))] {
        let n = store::list(&h.card, "2026-11").unwrap().into_iter().find(|n| n.date.day == day).unwrap();
        store::trash(&h.card, &n, TODAY).unwrap();
        h.d.today.again(0, page::STICKY);
        h.wait(800);
        assert_eq!(seen(&h), Some(next));
    }
}
/// The card takes three seconds to throw something away. It does not come back, above neither, and may be taken out of the tin.
#[test]
fn a_slow_card_throws_away() {
    // of a year ago: it lies on the upper screen as well
    let mut h = Hands::with(&["2025-12/1225-2000", "2026-12/1223-2000"], &[]);
    h.wait(500);
    let note = h.d.today.shown.note.clone().unwrap();
    assert_eq!(note.date.year, 2025);
    let id = Id::Made(made::id(&note));
    h.may = (true, false);
    let tin = h.d.find(Id::Thing(page::BIN)).unwrap().at;
    h.d.lift(id, None);
    h.d.carry(id, tin);
    h.hold(Keys::A, 60);
    h.d.today.again(0, page::NOTE);
    h.wait(3000);
    assert_eq!(h.made().len(), 1);
    h.may = (true, true);
    h.wait(600);
    assert_eq!(h.d.today.shown.note.as_ref().map(|n| n.date.year), Some(2026));
    let trash = store::list(&h.card, "Trash").unwrap();
    assert_eq!(trash.len(), 1);
    store::restore(&h.card, &trash[0]).unwrap();
    h.d.put(page::BIN);
    h.wait(1000);
    assert_eq!(h.made().len(), 2);
}
/// The card is out: what cannot be thrown away lies there again, and what could not be read comes later.
#[test]
fn the_card_is_out() {
    let mut h = Hands::with(&["2026-12/1224-2000"], &[]);
    h.wait(48);
    h.card.1.store(true, Relaxed);
    h.wait(1000);
    h.card.1.store(false, Relaxed);
    h.wait(4000);
    let made = h.made();
    assert_eq!(made.len(), 1);
    h.card.1.store(true, Relaxed);
    let tin = h.d.find(Id::Thing(page::BIN)).unwrap().at;
    h.d.lift(made[0], None);
    h.d.carry(made[0], tin);
    h.hold(Keys::A, 60);
    assert!(h.made().is_empty());
    h.wait(500);
    h.card.1.store(false, Relaxed);
    h.wait(4000);
    assert_eq!(h.made(), made);
}
/// The hand is still on its way back with a thing itself when somebody wants the same one again: it turns round where it is. A
/// button counts from the first moment on.
#[test]
fn taken_again_out_of_the_hand() {
    let mut h = Hands::with(&[], &[]);
    let id = Id::Thing(toy::GLOBE);
    h.wait(100);
    h.d.chosen = Some(id);
    h.d.push.see(h.d.find(id).unwrap().at.0, 0.0);
    h.wait(1500);
    h.hold(Keys::A, 40);
    h.wait(400);
    for frames in 0..8 {
        assert_eq!(h.taken.pop().map(|t| t.0), Some(toy::GLOBE), "{frames}");
        h.d.lend(true);
        h.d.put(toy::GLOBE);
        // the first picture of the page only looks at what is held
        (0..1 + frames).for_each(|_| _ = h.frame(None, Keys(0)));
        let was = h.d.held(true).unwrap();
        h.frame(None, Keys::A);
        let is = h.d.held(true).unwrap();
        let far = (is.at.0 - was.at.0).abs().max((is.at.1 - was.at.1).abs());
        assert!(far < 2.0 && (is.cm - was.cm).abs() < 0.3, "{frames}: from {was:?} to {is:?}");
        h.d.lend(false);
        h.wait(400);
    }
}
/// Laid down in a crowd it glides to its place, it is not there at once; and the search for that place is a short one.
#[test]
fn laid_down_without_a_jump() {
    let mut h = Hands::with(&[], &[]);
    h.wait(100);
    let id = Id::Thing(page::FILM);
    let on = h.d.find(Id::Thing(page::PC)).unwrap().at;
    h.d.lift(id, None);
    h.d.carry(id, on);
    let seen = |d: &Drawer| d.find(id).map(|t| (t.at.0 + t.off.0, t.at.1 + t.off.1)).unwrap();
    let mut was = seen(&h.d);
    h.frame(None, Keys::A);
    let far = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
    for _ in 0..40 {
        let now = seen(&h.d);
        assert!(far(was, now) < 25.0, "{was:?} {now:?}");
        was = now;
        h.frame(None, Keys(0));
    }
    assert_eq!(h.d.find(id).unwrap().off, (0.0, 0.0));
    assert!(!h.frame(None, Keys(0)));
}
/// The same bytes from a card with somebody else's things: names of files that nobody has are forgotten with the first answer.
#[test]
fn strangers_are_forgotten() {
    let mut kept = written(&full().things, push::FIRST);
    kept.extend_from_slice(&[1, 1, 2, 3, 4, 100, 0, 50, 0]);
    let mut h = Hands::with(&[], &kept);
    h.wait(200);
    assert_eq!(h.d.things.len(), THINGS.len());
}
