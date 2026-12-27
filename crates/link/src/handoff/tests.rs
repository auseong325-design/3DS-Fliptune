// SPDX-License-Identifier: MIT
use super::*;
use alloc::vec;

#[derive(Default)]
struct Air {
    queue: Vec<Vec<u8>>,
    other: Vec<Vec<u8>>,
    count: usize,
    chaos: bool,
}
impl Radio for Air {
    fn send(&mut self, b: &[u8]) -> Res<()> {
        self.count += 1;
        if self.chaos {
            if self.count % 7 == 1 || b[12] == SAVED && self.count % 2 == 0 {
                return Ok(());
            }
            if self.count % 3 == 1 {
                self.other.insert(0, b.to_vec())
            }
        }
        self.other.push(b.to_vec());
        Ok(())
    }
    fn receive(&mut self, b: &mut [u8; FRAME]) -> Res<usize> {
        let Some(v) = self.queue.pop() else { return Ok(0) };
        b[..v.len()].copy_from_slice(&v);
        Ok(v.len())
    }
}
fn pair() -> (Visit, Visit) {
    (Visit::new(1, 2, 0).unwrap(), Visit::new(2, 1, 0).unwrap())
}
fn exchange(give_b: bool, refuse: bool) {
    let (mut a, mut b) = pair();
    let (mut x, mut y) = (Air { chaos: true, ..Air::default() }, Air { chaos: true, ..Air::default() });
    let data: Vec<_> = (0..LIMIT).map(|v| (v >> 5) as u8).collect();
    a.give(Parcel::new(Kind::Drawing, data.clone()).unwrap(), 0).unwrap();
    if give_b {
        b.give(Parcel::new(Kind::Note, vec![7; 1025]).unwrap(), 0).unwrap()
    }
    let mut saves = [0; 2];
    for t in (0..IDLE).step_by(15) {
        for (i, v, r) in [(0, &mut a, &mut x), (1, &mut b, &mut y)] {
            v.step(r, t);
            if v.taking() == State::Offered && t >= 900 {
                assert!(v.body.capacity() == 0);
                v.decide(!refuse, t).unwrap();
            }
            if let Some(p) = v.collect() {
                if i == 0 {
                    assert_eq!(p.bytes(), &[7; 1025])
                } else {
                    assert_eq!(p.bytes(), data)
                }
                saves[i] += 1;
                assert!(v.collect().is_none());
                v.saved(true, t);
            }
        }
        // Stale frames arrive after later frames.
        if t % 105 != 0 {
            x.queue.append(&mut y.other)
        }
        if t % 90 != 0 {
            y.queue.append(&mut x.other)
        }
        let goal = if refuse { State::Refused } else { State::Done };
        if a.sending() == goal && (!give_b || b.sending() == goal) {
            assert_eq!(saves, if refuse { [0, 0] } else { [give_b as usize, 1] });
            return;
        }
    }
    panic!("did not finish {:?} {:?}", a.sending(), b.sending())
}
#[test]
fn lost_delayed_doubled_and_reordered() {
    exchange(false, false);
    exchange(true, false);
    exchange(true, true);
}
#[test]
fn stranger_and_stale_visit() {
    assert!(Visit::new(1, 1, 0).is_err());
    assert!(Parcel::new(Kind::Drawing, vec![1; LIMIT + 1]).is_err());
    let (mut a, mut b) = pair();
    let mut r = Air::default();
    a.give(Parcel::new(Kind::Note, vec![1; 1025]).unwrap(), 0).unwrap();
    a.step(&mut r, 1);
    let offer = r.other.pop().unwrap();
    for len in 0..=FRAME {
        if len != offer.len() {
            let mut frame = offer.clone();
            frame.resize(len, 0);
            b.packet(&frame, 2);
        }
    }
    for (i, n) in [(0, 0), (4, 3), (8, 4), (12, 44), (13, 1), (HEAD, 255), (HEAD + 4, 1)] {
        let mut m = offer.clone();
        m[i] = n;
        b.packet(&m, 2);
    }
    assert_eq!(b.incoming(), None);
    b.packet(&offer, 3);
    let mut packet = vec![0; FRAME];
    a.header(&mut packet, DATA, 0);
    b.packet(&packet, 4);
    assert_eq!(b.taking(), State::Offered);
    b.decide(true, 4).unwrap();
    for i in [1, 2, u16::MAX] {
        a.header(&mut packet, DATA, i);
        b.packet(&packet[..HEAD + 1], 5);
    }
    a.header(&mut packet, DATA, 0);
    b.packet(&packet[..FRAME - 1], 5);
    assert_eq!(b.taking(), State::Moving(0, 2));
    b.packet(&packet, 6);
    b.packet(&packet, 7);
    assert_eq!(b.taking(), State::Moving(1, 2));
    a.header(&mut packet, DATA, 1);
    b.packet(&packet[..HEAD + 1], 8);
    assert_eq!(b.taking(), State::Failed);
    assert!(b.collect().is_none());
    b.step(&mut r, 9);
    a.packet(&r.other.pop().unwrap(), 10);
    assert_eq!(a.sending(), State::Failed);
}
#[test]
fn break_while_moving_or_waiting_for_commit() {
    for n in [1, 1025] {
        let (mut a, mut b) = pair();
        let mut r = Air::default();
        a.give(Parcel::new(Kind::Note, vec![3; n]).unwrap(), 0).unwrap();
        a.step(&mut r, 1);
        b.packet(&r.other.pop().unwrap(), 2);
        b.decide(true, 2).unwrap();
        b.step(&mut r, 3);
        a.packet(&r.other.pop().unwrap(), 4);
        a.step(&mut r, 4);
        let first = r.other.pop().unwrap();
        b.packet(&first, 4);
        b.step(&mut r, 5);
        if n == 1 {
            assert!(r.other.is_empty());
            assert_eq!(b.taking(), State::Saving)
        } else {
            assert_eq!(b.taking(), State::Moving(1, 2))
        }
        a.cancel(&mut r);
        b.packet(&r.other.pop().unwrap(), 6);
        assert_eq!(b.end(), Some(End::Peer));
        assert!(b.collect().is_none());
        assert_eq!(b.taking(), State::Stopped);
    }
}
#[test]
fn idle_is_progress_even_across_wrap() {
    let (mut a, mut b) = pair();
    let mut r = Air::default();
    a.give(Parcel::new(Kind::Note, vec![1]).unwrap(), 0).unwrap();
    a.step(&mut r, 0);
    let frame = r.other.pop().unwrap();
    let t = u32::MAX - 100;
    b.packet(&frame, t);
    b.packet(&frame, 1);
    b.step(&mut r, t.wrapping_add(IDLE - 1));
    assert_eq!(b.end(), None);
    b.step(&mut r, t.wrapping_add(IDLE));
    assert_eq!(b.end(), Some(End::Timeout));
    assert!(b.decide(true, 5).is_err());
}
