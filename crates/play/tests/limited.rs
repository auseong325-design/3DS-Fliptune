// SPDX-License-Identifier: MIT
//! Refuse growth, not the existing queue. Isolated test binary with its own allocator.
use ft_play::{Names, Origin, Player, Queue};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

struct Limited;
static DENY_LARGE: AtomicBool = AtomicBool::new(false);
unsafe impl GlobalAlloc for Limited {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if DENY_LARGE.load(Relaxed) && layout.size() >= 4096 {
            return core::ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Limited = Limited;

#[test]
fn keep_the_queue_when_memory_is_tight() {
    moving_into_a_full_round();
    going_back_from_a_pushed_song();
    restoring_a_long_mixed_round();
    saving_a_shelf_does_not_need_a_second_copy();
    renumbering_a_full_queue();
    restoring_songs_saved_one_by_one();
    a_changed_list_remembers_the_same_duplicate_after_shuffle();
}

fn moving_into_a_full_round() {
    for shuffle in [false, true] {
        let mut q = Queue::new(123);
        q.set_shuffle(shuffle);
        q.start((0..2048).collect(), 0, Origin::Songs);
        q.push(3000);
        let rows = |q: &Queue| (0..q.len()).map(|i| q.row(i).unwrap()).collect::<Vec<_>>();
        let before = rows(&q);
        DENY_LARGE.store(true, Relaxed);
        q.shift(1, 32);
        DENY_LARGE.store(false, Relaxed);
        assert!(q.refused());
        assert_eq!(q.next(), Some(3000));
        assert_eq!(rows(&q), before);
        q.shift(1, 32);
        assert!(!q.refused());
        assert_eq!(q.row(32).unwrap().id, 3000);
        assert_eq!(q.len(), before.len());
        let front = q.now();
        let mut full = Queue::new(234);
        full.set_shuffle(shuffle);
        full.start((0..20_000).collect(), 0, Origin::Songs);
        full.push(25_000);
        // A single deletion shouldn't require a temporary map of 20,000 rows.
        DENY_LARGE.store(true, Relaxed);
        full.remove(5000);
        full.shift(5000, 1);
        DENY_LARGE.store(false, Relaxed);
        assert_eq!(full.len(), 20_000);
        assert_eq!(full.now(), front);
        assert!(full.row(1).unwrap().pushed);
        assert_eq!(full.row(2).unwrap().id, 25_000);
    }
}

fn going_back_from_a_pushed_song() {
    let mut q = Queue::new(37);
    q.start(vec![1, 2], 1, Origin::Songs);
    q.push(3);
    q.advance(true);
    for id in 4..1028 {
        q.push(id);
    }
    let before = (q.now(), q.next(), q.len());
    DENY_LARGE.store(true, Relaxed);
    let answer = q.back();
    DENY_LARGE.store(false, Relaxed);
    assert_eq!(answer, None);
    assert!(q.refused());
    assert_eq!((q.now(), q.next(), q.len()), before);
    assert_eq!((q.back(), q.next()), (Some(2), Some(3)));
}

struct Shelf(Cell<Vec<u32>>);
impl Names for Shelf {
    fn mark(&self, id: u32) -> u64 {
        id as u64 + 1
    }
    fn id(&self, m: u64) -> Option<u32> {
        m.checked_sub(1)?.try_into().ok()
    }
    fn list(&self, _: Origin) -> Option<Vec<u32>> {
        Some(self.0.take())
    }
}

fn restoring_a_long_mixed_round() {
    for guest in [false, true] {
        let mut q = Queue::new(45);
        q.set_shuffle(true);
        let songs: Vec<_> = (0..5000).collect();
        q.start(songs.clone(), 4000, Origin::List(42));
        q.advance(true);
        let last = q.now().unwrap();
        if guest {
            q.push(5001);
            q.advance(true);
        }
        let mut data = Vec::new();
        q.save(&Shelf(Cell::new(songs.clone())), &mut data);
        assert!(data.len() < 100);
        let shelf = Shelf(Cell::new(songs));
        DENY_LARGE.store(true, Relaxed);
        let back = Queue::load(&data, &shelf);
        DENY_LARGE.store(false, Relaxed);
        let mut back = back.unwrap();
        assert!(back.refused());
        assert!(!back.shuffle());
        assert_eq!((back.now(), back.len()), (q.now(), q.len()));
        assert_eq!(back.next(), Some(last + 1));
        back.set_shuffle(true);
        assert!(back.shuffle());
        assert_eq!(back.now(), q.now());
    }
}

fn renumbering_a_full_queue() {
    for shuffle in [false, true] {
        for guest in [false, true] {
            let mut q = Queue::new(65);
            q.set_shuffle(shuffle);
            q.start((0..20_000).collect(), 217, Origin::Songs);
            for _ in 0..5500 {
                q.advance(true);
            }
            for id in 20_000..21_030 {
                q.push(id);
            }
            if guest {
                q.advance(true);
            }
            let now = q.now().unwrap();
            let new = |id: u32| (id == now || id % 3 != 1).then_some(id + 10);
            let expected: Vec<_> = (0..q.len())
                .filter_map(|i| {
                    let mut row = q.row(i)?;
                    row.id = new(row.id)?;
                    Some(row)
                })
                .collect();
            DENY_LARGE.store(true, Relaxed);
            q.renumber(&new);
            DENY_LARGE.store(false, Relaxed);
            assert_eq!(q.now(), Some(now + 10));
            assert_eq!(q.len(), expected.len());
            assert_eq!(q.shuffle(), shuffle);
            assert!((0..q.len()).all(|i| Some(expected[i]) == q.row(i)));
        }
    }
}

fn restoring_songs_saved_one_by_one() {
    for shuffle in [false, true] {
        for len in [800, 1800] {
            let mut q = Queue::new(31);
            q.set_shuffle(shuffle);
            q.start((0..len).collect(), 44, Origin::Search);
            q.advance(true);
            q.push(2500);
            let p = Player::new(q);
            let names = Shelf(Cell::new(Vec::new()));
            let mut data = p.save(&names);
            data.data[..4].copy_from_slice(&7345u32.to_le_bytes());
            DENY_LARGE.store(true, Relaxed);
            let loaded = Player::restore(&data, &names);
            DENY_LARGE.store(false, Relaxed);
            let mut back = loaded.unwrap();
            assert_eq!(back.place(), Some((p.queue.now().unwrap(), 7345)));
            if len == 800 {
                // The queue fits. A temporary copy of all its marks would not.
                assert_eq!(back.queue.len(), p.queue.len());
                assert!((0..p.queue.len()).all(|i| p.queue.row(i) == back.queue.row(i)));
            } else {
                assert!(back.queue.refused());
                assert_eq!(back.queue.len(), 1);
            }
        }
    }
}

fn a_changed_list_remembers_the_same_duplicate_after_shuffle() {
    let mut q = Queue::new(900);
    q.set_shuffle(true);
    let mut songs: Vec<_> = (0..5000).map(|i| i % 11).collect();
    q.start(songs.clone(), 4495, Origin::List(42));
    for _ in 0..100 {
        q.advance(true);
    }
    let mut data = Vec::new();
    q.save(&Shelf(Cell::new(songs.clone())), &mut data);
    songs.pop();
    let mut back = Queue::load(&data, &Shelf(Cell::new(songs))).unwrap();
    q.set_shuffle(false);
    back.set_shuffle(false);
    assert_eq!((q.now(), q.now_row()), (back.now(), back.now_row()));
}

fn saving_a_shelf_does_not_need_a_second_copy() {
    struct Indexed(Vec<u32>);
    impl Names for Indexed {
        fn mark(&self, id: u32) -> u64 {
            id as u64 + 1
        }
        fn id(&self, m: u64) -> Option<u32> {
            m.checked_sub(1)?.try_into().ok()
        }
        fn rows(&self, _: Origin) -> Option<std::borrow::Cow<'_, [u32]>> {
            Some(std::borrow::Cow::Borrowed(&self.0))
        }
    }
    let index = Indexed((0..20_000).collect());
    for from in [Origin::FolderRows(3), Origin::Folder(3), Origin::Albums, Origin::Songs] {
        let mut q = Queue::new(1234);
        q.start(index.0.clone(), 12345, from);
        q.set_shuffle(true);
        q.advance(true);
        let mut data = Vec::new();
        DENY_LARGE.store(true, Relaxed);
        q.save(&index, &mut data);
        DENY_LARGE.store(false, Relaxed);
        assert!(data.len() < 100);
        let again = Queue::load(&data, &index).unwrap();
        assert_eq!(again.origin(), from);
        assert_eq!(again.len(), q.len());
        assert!((0..q.len()).all(|k| q.row(k) == again.row(k)));
        let player = Player::new(q);
        let mut saved = player.save(&index);
        saved.data[..4].copy_from_slice(&7345u32.to_le_bytes());
        DENY_LARGE.store(true, Relaxed);
        let back = Player::restore(&saved, &index);
        DENY_LARGE.store(false, Relaxed);
        let mut back = back.unwrap();
        assert_eq!(back.place(), Some((player.queue.now().unwrap(), 7345)));
        assert_eq!(back.queue.len(), 1);
        assert!(back.queue.refused());
    }
}
