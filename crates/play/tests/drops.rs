// SPDX-License-Identifier: MIT
use ft_play::{Origin, Queue};

#[test]
fn the_row_under_the_drop_marker_is_the_song_that_moves() {
    for shuffle in [false, true] {
        for guest in [false, true] {
            let mut queue = Queue::new(741);
            queue.set_shuffle(shuffle);
            queue.start((0..10).collect(), 0, Origin::Songs);
            queue.advance(true);
            queue.advance(true);
            queue.pass();
            if guest {
                queue.push(30);
                queue.advance(true);
            }
            // One queued duplicate, one new song, and an already skipped track.
            queue.push(8);
            queue.push(21);
            let n = queue.len();
            for from in 0..n {
                for to in 0..=n {
                    let mut q = queue.clone();
                    let target = q.move_target(from, to);
                    let song = q.row(from).unwrap();
                    q.shift(from, to);
                    assert_eq!(q.now(), queue.now());
                    assert_eq!(q.len(), n);
                    let Some(target) = target else {
                        assert!(song.now);
                        assert!((0..n).all(|i| q.row(i) == queue.row(i)));
                        continue;
                    };
                    assert_eq!(q.row(target).unwrap().id, song.id, "{from} to {to}");
                    let mut ids = (0..n).map(|i| queue.row(i).unwrap().id).collect::<Vec<_>>();
                    let moved = ids.remove(from);
                    ids.insert(target, moved);
                    assert!((0..n).map(|i| q.row(i).unwrap().id).eq(ids));
                    assert_eq!(q.next(), q.ahead().nth(1));
                    assert!(q.ahead().eq((0..n).map(|i| q.row(i).unwrap()).filter(|r| !r.past).map(|r| r.id)));
                }
            }
        }
    }
}
