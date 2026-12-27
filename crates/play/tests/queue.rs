// SPDX-License-Identifier: MIT
//! What the queue promises, first as examples, then with hundreds of thousands of random steps.
use ft_base::Rng;
use ft_play::{Id, Names, Origin, Queue, Repeat};

/// A library whose marks are easy to compute. `gone`: songs that a newer library does not have.
#[derive(Default)]
struct Lib {
    songs: Vec<Id>,
    gone: Vec<Id>,
    /// The library knows what an origin holds
    knows: bool,
}
impl Names for Lib {
    fn mark(&self, id: Id) -> u64 {
        (id as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
    }
    fn id(&self, mark: u64) -> Option<Id> {
        let id = mark.wrapping_mul(0xF1DE_83E1_9937_733D).wrapping_sub(1) as Id;
        (self.mark(id) == mark && !self.gone.contains(&id)).then_some(id)
    }
    fn list(&self, _: Origin) -> Option<Vec<Id>> {
        self.knows.then(|| self.songs.clone())
    }
}

/// The rows as they are shown: `1 2 [3] +9 4 5`; heard ones, the present one, pushed ones, the rest.
fn show(q: &Queue) -> String {
    let row = |i| {
        let r = q.row(i).unwrap();
        match (r.now, r.pushed) {
            (true, _) => format!("[{}]", r.id),
            (_, true) => format!("+{}", r.id),
            _ => r.id.to_string(),
        }
    };
    (0..q.len()).map(row).collect::<Vec<_>>().join(" ")
}
fn ids(q: &Queue) -> Vec<Id> {
    (0..q.len()).map(|i| q.row(i).unwrap().id).collect()
}
fn started(songs: &[Id], at: usize) -> Queue {
    let mut q = Queue::new(1);
    q.start(songs.to_vec(), at, Origin::Album(5));
    q
}
fn saved(q: &Queue, n: &Lib) -> Vec<u8> {
    let mut v = Vec::new();
    q.save(n, &mut v);
    assert!(v.len() <= 20_000, "{} bytes", v.len());
    v
}

#[test]
fn a_list_in_its_order() {
    let mut q = started(&[1, 2, 3, 4], 1);
    assert_eq!((show(&q).as_str(), q.origin(), q.now_row()), ("1 [2] 3 4", Origin::Album(5), Some(1)));
    assert!(q.row(0).unwrap().past && !q.row(1).unwrap().past && !q.row(2).unwrap().past && q.row(4).is_none());
    assert_eq!((q.next(), q.advance(false), q.advance(false)), (Some(3), Some(3), Some(4)));
    assert_eq!((q.next(), q.advance(false), q.advance(true), q.now()), (None, None, None, Some(4)));
    assert_eq!((q.rewind(), show(&q).as_str()), (Some(1), "[1] 2 3 4"));
}
#[test]
fn repeat() {
    let mut q = started(&[1, 2], 1);
    q.set_repeat(Repeat::All);
    assert_eq!((q.next(), q.advance(false), q.next()), (Some(1), Some(1), Some(2)));
    q.set_repeat(Repeat::One);
    assert_eq!((q.next(), q.advance(false)), (Some(1), Some(1)));
    // a finger goes on all the same, also over the end
    assert_eq!((q.advance(true), q.advance(true)), (Some(2), Some(1)));
}
#[test]
fn pushed_songs_come_first_once_and_in_the_order_of_pushing() {
    let mut q = started(&[1, 2, 3], 0);
    q.push(8);
    q.push(9);
    q.push(8);
    assert_eq!(show(&q), "[1] +8 +9 2 3");
    assert!(q.is_pushed(8) && !q.is_pushed(1));
    assert_eq!((q.next(), q.advance(false), show(&q).as_str()), (Some(8), Some(8), "1 [8] +9 2 3"));
    assert!(!q.is_pushed(8));
    q.unpush(9);
    assert_eq!((q.advance(false), show(&q).as_str()), (Some(2), "1 [2] 3"));
    q.push(9);
    q.start(vec![4, 5], 0, Origin::Songs);
    assert_eq!(show(&q), "[4] +9 5");
}
#[test]
fn back_goes_the_way_that_was_really_heard() {
    let mut q = started(&[1, 2, 3, 4, 5, 6], 1);
    q.push(9);
    q.advance(false);
    q.advance(false);
    q.go(5);
    assert_eq!(show(&q), "1 2 3 4 5 [6]");
    // 2, 9, 3, then a jump to 6
    assert_eq!((q.back(), show(&q).as_str()), (Some(3), "1 2 [3] 4 5 6"));
    assert_eq!((q.back(), show(&q).as_str()), (Some(9), "1 2 [9] 3 4 5 6"));
    assert_eq!((q.back(), show(&q).as_str()), (Some(2), "1 [2] +9 3 4 5 6"));
    // before the first one that was heard comes the row above
    assert_eq!((q.back(), q.back(), q.now()), (Some(1), None, Some(1)));
    assert_eq!((q.advance(false), q.advance(false)), (Some(9), Some(2)));
    // another list is another way
    q.start(vec![7, 8], 0, Origin::Songs);
    assert_eq!(q.back(), None);
}
#[test]
fn back_over_a_new_mix() {
    let mut q = started(&[1, 2, 3, 4, 5, 6], 1);
    q.advance(false);
    q.set_shuffle(true);
    let after = q.next();
    // 2 is still to come in the new round, but it was heard before 3 and is heard there now, too
    assert_eq!((q.back(), q.next(), q.len()), (Some(2), Some(3), 7));
    assert_eq!((q.advance(false), q.next()), (Some(3), after));
}
#[test]
fn shuffle_begins_with_the_chosen_song_and_plays_every_song_once() {
    let mut q = Queue::new(7);
    q.set_shuffle(true);
    q.set_repeat(Repeat::All);
    let all: Vec<Id> = (0..50).collect();
    q.start(all.clone(), 20, Origin::Songs);
    let mut last = None;
    let mut orders = Vec::new();
    for round in 0..40 {
        let mut heard = vec![q.now().unwrap()];
        assert!(round > 0 || heard[0] == 20);
        assert_ne!(last, Some(heard[0]), "the song that just ended comes again");
        for _ in 1..50 {
            heard.push(q.advance(false).unwrap());
        }
        last = heard.last().copied();
        orders.push(heard.clone());
        heard.sort();
        assert_eq!(heard, all);
        q.advance(false);
    }
    orders.dedup();
    assert_eq!(orders.len(), 40);
    // "mix all": any song may be the first
    let mut firsts: Vec<_> = (0..200)
        .map(|_| {
            q.start(all.clone(), usize::MAX, Origin::Songs);
            q.now()
        })
        .collect();
    firsts.sort();
    firsts.dedup();
    assert!(firsts.len() > 40);
}
#[test]
fn shuffle_on_and_off_keeps_the_present_song() {
    let mut q = started(&[1, 2, 3, 4, 5, 6, 7, 8], 3);
    q.set_shuffle(true);
    assert!(show(&q).starts_with("[4] ") && q.shuffle());
    let third = (q.advance(false), q.advance(false)).1.unwrap();
    q.set_shuffle(false);
    assert_eq!((q.now(), ids(&q)), (Some(third), vec![1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(q.next(), Some(third + 1).filter(|&n| n < 9));
    // while a pushed song plays, the list goes on behind the last one of its own
    let mut q = started(&[1, 2, 3, 4], 1);
    q.push(9);
    q.advance(false);
    q.set_shuffle(true);
    assert_eq!((q.now(), q.now_row(), q.len()), (Some(9), Some(0), 5));
    let own = q.advance(false).unwrap();
    q.push(8);
    q.advance(false);
    q.set_shuffle(false);
    assert_eq!((q.now(), q.now_row()), (Some(8), Some(own as usize)));
}
#[test]
fn a_jump_with_shuffle_passes_nobody_over() {
    let mut q = started(&[1, 2, 3, 4, 5, 6], 0);
    q.set_shuffle(true);
    let rows = ids(&q);
    assert_eq!(q.go(4), Some(rows[4]));
    assert_eq!(ids(&q), [rows[0], rows[4], rows[1], rows[2], rows[3], rows[5]]);
    // one that was heard already moves up as well, the others stay heard
    q.advance(false);
    assert_eq!((q.go(0), q.now_row(), q.next()), (Some(rows[0]), Some(2), Some(rows[2])));
    assert_eq!((q.back(), q.back()), (Some(rows[1]), Some(rows[4])));
}
#[test]
fn a_jump_to_a_pushed_song_leaves_the_others_pushed() {
    let mut q = started(&[1, 2, 3], 0);
    (7..10).for_each(|id| q.push(id));
    assert_eq!((q.go(2), show(&q).as_str()), (Some(8), "1 [8] +7 +9 2 3"));
    assert_eq!((q.go(1), q.go(6), show(&q).as_str()), (Some(8), None, "1 [8] +7 +9 2 3"));
}
#[test]
fn taking_out() {
    let mut q = started(&[1, 2, 3, 4], 1);
    q.push(9);
    q.remove(0);
    q.remove(3);
    assert_eq!(show(&q), "[2] +9 3");
    // the present one: the next takes its place
    q.remove(0);
    assert_eq!(show(&q), "[9] 3");
    q.remove(0);
    assert_eq!(show(&q), "[3]");
    q.remove(5);
    q.remove(0);
    assert_eq!((q.len(), q.now(), q.next(), q.advance(true), q.back()), (0, None, None, None, None));
    // what was taken out does not come back by going back
    let mut q = started(&[1, 2, 3], 0);
    q.advance(false);
    q.advance(false);
    q.remove(1);
    assert_eq!((show(&q).as_str(), q.back()), ("1 [3]", Some(1)));
    // the last one: back to the first
    let mut q = started(&[1, 2, 3], 2);
    q.remove(2);
    assert_eq!(show(&q), "[1] 2");
}
#[test]
fn moving_rows() {
    let moved = |from, to| {
        let mut q = started(&[1, 2, 3, 4, 5], 1);
        q.push(8);
        q.push(9);
        q.shift(from, to);
        show(&q)
    };
    assert_eq!(moved(4, 6), "1 [2] +8 +9 4 5 3");
    assert_eq!(moved(6, 4), "1 [2] +8 +9 5 3 4");
    assert_eq!(moved(2, 3), "1 [2] +9 +8 3 4 5");
    // from one sort of rows to the other
    assert_eq!(moved(5, 3), "1 [2] +8 +4 +9 3 5");
    assert_eq!(moved(2, 5), "1 [2] +9 3 4 8 5");
    // nothing goes before the present song, and that one does not move
    assert_eq!(moved(6, 0), "1 [2] +5 +8 +9 3 4");
    assert_eq!(moved(1, 4), moved(3, 3));
    assert_eq!(moved(0, 9), "[2] +8 +9 3 4 5 1");
    assert_eq!(moved(9, 2), moved(3, 3));
}
#[test]
fn rows_at_the_end_and_nothing_but_the_present_one() {
    let mut q = started(&[1, 2], 1);
    q.append(&[3, 4]);
    assert_eq!((show(&q).as_str(), q.next()), ("1 [2] 3 4", Some(3)));
    q.push(9);
    q.clear();
    assert_eq!((show(&q).as_str(), q.next()), ("[2]", None));
    // into an empty queue
    let mut q = Queue::new(0);
    q.push(5);
    q.push(6);
    assert_eq!(show(&q), "[5] +6");
    let mut q = Queue::new(0);
    q.append(&[]);
    q.clear();
    assert!(q.is_empty());
    q.append(&[5, 6]);
    assert_eq!(show(&q), "[5] 6");
}
#[test]
fn a_song_that_cannot_be_played_is_passed_over_ahead_of_time() {
    let mut q = started(&[1, 2, 3], 0);
    q.push(9);
    q.pass();
    assert_eq!((show(&q).as_str(), q.next()), ("[1] 2 3", Some(2)));
    q.pass();
    assert_eq!((show(&q).as_str(), q.next(), q.row(1).unwrap().past), ("[1] 2 3", Some(3), true));
    assert_eq!((q.advance(false), q.back()), (Some(3), Some(1)));
    // the first one of the next round
    for shuffle in [false, true] {
        let mut q = started(&[1, 2, 3], 2);
        q.set_repeat(Repeat::All);
        q.set_shuffle(shuffle);
        // to the end of the round, also when it is mixed
        q.go(1);
        q.go(2);
        let (now, bad) = (q.now(), q.next().unwrap());
        q.pass();
        assert!(q.now() == now && q.next() != Some(bad) && q.next().is_some());
    }
    let mut q = started(&[1], 0);
    q.pass();
    assert_eq!((show(&q).as_str(), q.next()), ("[1]", None));
}
#[test]
fn a_new_library() {
    let mut q = started(&[1, 2, 3, 4, 5], 1);
    q.push(9);
    q.renumber(&|id| (id % 2 == 0 || id == 9).then_some(id * 10));
    assert_eq!(show(&q), "[20] +90 40");
    q.renumber(&|id| (id == 40).then_some(4));
    assert_eq!(show(&q), "[4]");
    // the present one and all behind it are gone
    let mut q = started(&[1, 2, 3, 4], 2);
    q.renumber(&|id| (id < 3).then_some(id));
    assert_eq!(show(&q), "[1] 2");
    q.renumber(&|_| None);
    assert!(q.is_empty());
}

#[test]
fn a_new_library_for_a_long_mixed_queue() {
    let all: Vec<Id> = (0..200).collect();
    let mut q = Queue::new(5);
    q.set_shuffle(true);
    q.start(all, 70, Origin::Songs);
    for _ in 0..40 {
        q.pass();
    }
    let (now, new) = (q.now().unwrap(), |id: Id| (id % 3 > 0 || id == 70).then_some(id * 7));
    let left: Vec<Id> = ids(&q).into_iter().filter_map(|id| if id == now { Some(id * 7) } else { new(id) }).collect();
    q.renumber(&|id| if id == now { Some(id * 7) } else { new(id) });
    assert_eq!((ids(&q), q.now()), (left, Some(now * 7)));
}
#[test]
fn long_lists_are_saved_as_a_reference() {
    let mut lib = Lib { songs: (0..20_000).rev().collect(), knows: true, ..Lib::default() };
    for shuffle in [false, true] {
        let mut q = Queue::new(3);
        q.set_repeat(Repeat::All);
        q.set_shuffle(shuffle);
        q.start(lib.songs.clone(), 12_345, Origin::Songs);
        (0..3).for_each(|_| _ = q.advance(true));
        q.push(77);
        let v = saved(&q, &lib);
        assert!(v.len() < 100);
        let p = Queue::load(&v, &lib).unwrap();
        same(&q, &p);
        assert_eq!(saved(&p, &lib), v);
        q.advance(false);
        let v = saved(&q, &lib);
        same(&q, &Queue::load(&v, &lib).unwrap());
        q.advance(false);
        // the library has changed since: the same song, the same list as it is today
        let now = q.now().unwrap();
        let v = saved(&q, &lib);
        let songs = lib.songs.clone();
        lib.songs.retain(|&id| id % 7 != (now + 1) % 7);
        let p = Queue::load(&v, &lib).unwrap();
        assert_eq!((p.now(), p.len(), p.shuffle(), p.repeat()), (q.now(), lib.songs.len(), shuffle, Repeat::All));
        // the origin is no more: at least no harm
        lib.knows = false;
        assert!(Queue::load(&v, &lib).unwrap().is_empty());
        lib.knows = true;
        lib.songs = songs;
    }
}
#[test]
fn long_lists_that_were_changed_are_saved_around_the_present_song() {
    let changes: [fn(&mut Queue); 5] = [
        |q| q.remove(if q.now_row() == Some(0) { 5 } else { 0 }),
        |q| q.shift(0, 20_000),
        |q| q.shift(q.len() - 1, 0),
        // with shuffle the row moves
        |q| _ = q.go(q.now_row().unwrap() ^ 9),
        // the library has lost the same song: the list is that of its origin, but the order cannot be made from its seed
        |q| q.renumber(&|id| (id != 7).then_some(id)),
    ];
    for (shuffle, at) in [(false, 1), (false, 10_000), (false, 19_990), (true, 1), (true, 10_000), (true, 19_990)] {
        for (i, change) in changes.iter().enumerate() {
            let mut lib = Lib { songs: (0..20_000).collect(), knows: true, ..Lib::default() };
            let mut q = started(&lib.songs, if shuffle { 0 } else { at });
            q.set_shuffle(shuffle);
            (0..if shuffle { at } else { 0 }).for_each(|_| _ = q.advance(true));
            q.push(5);
            change(&mut q);
            lib.songs.retain(|&id| i != 4 || id != 7);
            let v = saved(&q, &lib);
            let p = Queue::load(&v, &lib).unwrap();
            if !shuffle && i > 2 {
                assert!(v.len() < 100);
                same(&q, &p);
                continue;
            }
            let (i, k) = (q.now_row().unwrap(), p.now_row().unwrap());
            assert!((1_900..=2_002).contains(&p.len()), "{}", p.len());
            // some rows from before, the others from behind, as far as there are any
            assert!(k == i.min(p.len() - 1) || (100..=200).contains(&k) || p.len() - k == q.len() - i, "{k}");
            assert!((0..p.len()).all(|r| p.row(r) == q.row(r + i - k)));
        }
    }
}
fn same(a: &Queue, b: &Queue) {
    assert_eq!((a.len(), a.now_row(), a.origin()), (b.len(), b.now_row(), b.origin()));
    assert_eq!((a.shuffle(), a.repeat(), a.next()), (b.shuffle(), b.repeat(), b.next()));
    assert!((0..a.len()).all(|i| a.row(i) == b.row(i)));
    // and it goes on in the same way, also over the end
    let (mut a, mut b) = (a.clone(), b.clone());
    for _ in 0..30 {
        assert_eq!(a.advance(true), b.advance(true));
    }
}
#[test]
fn damaged_files_do_no_harm() {
    let lib = Lib { songs: (0..3_000).collect(), knows: true, ..Lib::default() };
    let mut r = Rng::new(5);
    for n in [3, 3_000] {
        let mut q = Queue::new(3);
        q.set_shuffle(true);
        q.start((0..n).collect(), 1, Origin::Folder(9));
        q.push(2);
        q.advance(false);
        let whole = saved(&q, &lib);
        for i in 0..20_000 {
            let mut v = whole.clone();
            if i < whole.len() {
                v.truncate(i);
            } else {
                for _ in 0..1 + r.below(3) {
                    let k = r.below(v.len() as u32) as usize;
                    v[k] = r.next() as u8;
                }
            }
            if let Ok(mut q) = Queue::load(&v, &lib) {
                let next = q.next();
                assert!(q.repeat() == Repeat::One || q.advance(false) == next);
                q.remove(0);
                q.back();
            }
        }
        assert!(Queue::load(&[], &lib).is_err());
    }
}

/// Random steps against a plain picture of the rows.
#[test]
fn whatever_is_done_the_rows_and_the_next_song_are_right() {
    let lib = Lib::default();
    let mut r = Rng::new(20_261_224);
    for _ in 0..3_000 {
        let mut q = Queue::new(r.next());
        for _ in 0..100 {
            let before: Vec<_> = (0..q.len()).map(|i| q.row(i).unwrap()).collect();
            let rows = ids(&q);
            let (now, next, at) = (q.now(), q.next(), q.now_row());
            let id = r.below(12);
            let (i, k) = (r.below(q.len() as u32 + 2) as usize, r.below(q.len() as u32 + 2) as usize);
            let what = r.below(20);
            match what {
                0 => q.start((0..1 + r.below(12)).collect(), id as usize, Origin::Recent),
                1 => q.set_shuffle(id % 2 == 0),
                2 => q.set_repeat([Repeat::Off, Repeat::All, Repeat::One][id as usize % 3]),
                3 | 4 => {
                    let had = q.is_pushed(id);
                    q.push(id);
                    assert_eq!(q.len(), rows.len() + !had as usize);
                }
                5 => q.unpush(id),
                6 => {
                    q.append(&[id, 20]);
                    assert_eq!(ids(&q)[..rows.len()], rows);
                }
                7 => {
                    q.remove(i);
                    assert_eq!(q.len(), rows.len() - (i < rows.len()) as usize);
                    assert!(q.now() == now || at == Some(i));
                }
                8 | 9 => {
                    q.shift(i, k);
                    // the row has come to where it was put, or as near as it may
                    let mut want = rows.clone();
                    let now = at.unwrap_or(0);
                    if i < rows.len() && i != now {
                        let behind = now + (i > now) as usize;
                        let passed = before[now..].iter().take_while(|r| r.past || r.now).count() - 1;
                        let to = k.clamp(behind, (rows.len() - 1).max(behind));
                        let id = want.remove(i);
                        want.insert(to, id);
                        // rows that were passed over, and a song pushed already, bend the rule
                        if passed == 0 && ids(&q) != want {
                            assert!(before.iter().any(|r| r.pushed && r.id == id), "{rows:?} {i} {k} {}", show(&q));
                        }
                    }
                    let mut all = ids(&q);
                    all.sort();
                    want.sort();
                    assert_eq!(all, want);
                }
                10 => {
                    assert_eq!(q.go(i), rows.get(i).copied());
                    assert_eq!(q.now(), rows.get(i).copied().or(now));
                }
                11 => {
                    let there = q.back();
                    assert!(there.is_none() && q.now() == now || there == q.now());
                }
                12 if id == 0 => q.clear(),
                13 if id < 4 => q.renumber(&|id| (id % 5 != 0).then_some(id)),
                14 => {
                    if q.repeat() == Repeat::All && now != next {
                        q.pass();
                        assert_eq!(q.now(), now);
                    }
                }
                15 => {
                    q.advance(true);
                }
                _ => {
                    assert_eq!(q.advance(false), next);
                    assert_eq!(q.now(), next.or(now));
                }
            }
            check(&q);
            if r.below(10) == 0 {
                same(&q, &Queue::load(&saved(&q, &lib), &lib).unwrap());
            }
        }
    }
}
fn check(q: &Queue) {
    let rows: Vec<_> = (0..q.len()).map(|i| q.row(i).unwrap()).collect();
    assert!(q.row(rows.len()).is_none());
    let at = q.now_row();
    assert_eq!(at.is_none(), rows.is_empty());
    assert_eq!(rows.iter().position(|r| r.now), at);
    assert_eq!(rows.iter().filter(|r| r.now).count(), at.is_some() as usize);
    assert_eq!(at.map(|i| rows[i].id), q.now());
    // rows that were passed over will not come any more
    assert!(q.ahead().eq(rows.iter().filter(|r| !r.past).map(|r| r.id)), "{}", show(q));
    let mut pushed: Vec<_> = rows.iter().filter(|r| r.pushed).map(|r| r.id).collect();
    pushed.sort();
    assert!(pushed.windows(2).all(|w| w[0] != w[1]), "pushed twice: {}", show(q));
    // past ones first, then pushed ones, then the rest
    let sort: Vec<_> = rows.iter().filter(|r| !r.now).map(|r| if r.past { 0 } else { 2 - r.pushed as u8 }).collect();
    assert!(sort.is_sorted(), "{}", show(q));
    let coming = rows.iter().find(|r| !r.now && !r.past).map(|r| r.id);
    match q.repeat() {
        Repeat::One => assert_eq!(q.next(), q.now()),
        Repeat::All if coming.is_none() => assert!(q.next().is_some() || rows.iter().all(|r| r.now)),
        _ => assert_eq!(q.next(), coming),
    }
}
/// What was heard, backwards, as long as nobody moves the rows.
#[test]
fn back_is_the_way_forth_backwards() {
    let mut r = Rng::new(9);
    for _ in 0..2_000 {
        let mut q = Queue::new(r.next());
        q.set_shuffle(r.below(2) == 0);
        q.set_repeat(Repeat::All);
        let n = 2 + r.below(20);
        q.start((0..n).collect(), r.below(n) as usize, Origin::Songs);
        let mut heard = vec![q.now()];
        for i in 0..40 {
            match r.below(6) {
                0 => q.push(100 + i),
                1 => {
                    let i = r.below(q.len() as u32) as usize;
                    if q.now_row() != Some(i) {
                        heard.push(q.go(i));
                    }
                }
                _ => heard.push(q.advance(true)),
            }
        }
        heard.pop();
        while let Some(want) = heard.pop() {
            assert_eq!(q.back(), want);
        }
    }
}
/// A list as long as the largest library. Counts nothing, but a slow step would show in the time of this test.
#[test]
fn twenty_thousand_songs() {
    let mut q = Queue::new(1);
    q.set_shuffle(true);
    q.set_repeat(Repeat::All);
    q.start((0..20_000).collect(), 0, Origin::Songs);
    q.append(&[1; 9]);
    assert_eq!(q.len(), 20_000);
    let mut heard = vec![false; 20_000];
    for _ in 0..20_000 {
        assert!(!core::mem::replace(&mut heard[q.now().unwrap() as usize], true));
        assert_eq!(q.next(), q.advance(false));
    }
}
/// Somebody changes the tape that plays: what is heard goes on, and what follows is what stands behind it now.
#[test]
fn another_list_while_it_goes_on() {
    let on = |at, new: &[Id]| {
        let mut q = started(&[1, 2, 3, 4], at);
        let gone = q.relist(new.to_vec());
        (show(&q), gone)
    };
    for (at, new, rows, gone) in [
        // more behind it, one less before it, itself moved to the end, the one behind it moved before it
        (1, &[1, 2, 3, 4, 5][..], "1 [2] 3 4 5", false),
        (1, &[2, 3, 4], "[2] 3 4", false),
        (1, &[1, 3, 4, 2], "1 3 4 [2]", false),
        (1, &[1, 3, 2, 4], "1 3 [2] 4", false),
        // it is taken off itself: the next one, and behind the last one the first
        (1, &[1, 3, 4], "1 [3] 4", true),
        (3, &[1, 2, 3], "[1] 2 3", true),
        // nothing at all is no list
        (1, &[], "1 [2] 3 4", false),
    ] {
        assert_eq!(on(at, new), (rows.into(), gone), "{at} {new:?}");
    }
    // the same song twice: the one that plays stays
    let mut q = started(&[7, 1, 7, 2, 7], 2);
    assert!(!q.relist(vec![7, 1, 7, 2]));
    assert_eq!(show(&q), "7 1 [7] 2");
    // a song from outside plays: the list goes on where it was
    let mut q = started(&[1, 2, 3, 4], 1);
    q.push(9);
    q.push(8);
    q.advance(false);
    assert!(!q.relist(vec![1, 2, 5, 3, 4]));
    assert_eq!(show(&q), "1 2 [9] +8 5 3 4");
}
#[test]
fn a_tape_that_changes_all_the_time() {
    let mut r = Rng::new(26);
    let own = |q: &Queue| (0..q.len()).filter_map(|i| q.row(i)).filter(|r| !r.pushed).collect::<Vec<_>>();
    for round in 0..3000 {
        let mut list: Vec<Id> = (0..1 + r.below(9)).map(|_| r.below(6)).collect();
        let mut q = Queue::new(round);
        q.set_shuffle(round % 5 == 0);
        q.start(list.clone(), r.below(list.len() as u32) as usize, Origin::Tape);
        for _ in 0..30 {
            match r.below(5) {
                0 => drop(q.advance(true)),
                1 => q.push(100 + r.below(3)),
                2 => drop(q.back()),
                _ => {
                    let (now, guest) = (q.now(), own(&q).len() > list.len());
                    let i = r.below(list.len() as u32) as usize;
                    match r.below(3) {
                        0 => list.push(r.below(6)),
                        1 if list.len() > 1 => drop(list.remove(i)),
                        _ => {
                            let id = list.remove(i);
                            list.insert(r.below(list.len() as u32 + 1) as usize, id);
                        }
                    }
                    let gone = q.relist(list.clone());
                    // of a song that is on it twice only the one that plays counts
                    assert!(!gone || !guest);
                    assert!(gone || q.now() == now && (guest || list.contains(&now.unwrap())));
                }
            }
            // what plays may come from outside, or was heard before the list was mixed
            let guest = own(&q).len() > list.len();
            let rows: Vec<Id> = own(&q).iter().filter(|r| !(guest && r.now)).map(|r| r.id).collect();
            let sorted = |mut v: Vec<Id>| {
                v.sort();
                v
            };
            if q.shuffle() {
                assert_eq!(sorted(rows), sorted(list.clone()));
            } else {
                assert_eq!(rows, list);
            }
        }
    }
}

#[test]
fn a_failed_follower_is_not_the_resume_song() {
    for shuffle in [false, true] {
        let mut lib = Lib { songs: (0..3_000).collect(), knows: true, ..Lib::default() };
        let mut q = Queue::new(17);
        q.set_shuffle(shuffle);
        q.start(lib.songs.clone(), 201, Origin::Songs);
        // Preloading failed but song 201 is still playing.
        q.pass();
        let saved = saved(&q, &lib);
        same(&q, &Queue::load(&saved, &lib).unwrap());
        lib.songs.remove(0);
        assert_eq!(Queue::load(&saved, &lib).unwrap().now(), Some(201));
    }
}
