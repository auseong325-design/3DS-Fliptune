// SPDX-License-Identifier: GPL-3.0-only
use super::radio::*;
use crate::{
    hands::TODAY,
    work::{Bench, Go},
};
use ft_base::{Mem, Res};
use ft_drawer::store;
use ft_link::handoff::{Radio, State, FRAME};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        Arc, Mutex,
    },
};

type Queue = Arc<Mutex<VecDeque<Vec<u8>>>>;
struct Wire {
    inbox: Queue,
    out: Queue,
    live: Arc<AtomicUsize>,
    silent: bool,
}
impl Device for Wire {
    fn open(&mut self, _: bool, p: Peer) -> Result<(), Stop> {
        assert!(p.name().len() <= 10);
        self.live.fetch_add(1, Relaxed);
        Ok(())
    }
    fn poll(&mut self) -> Result<bool, Stop> {
        Ok(true)
    }
    fn close(&mut self) {
        assert!(self.live.fetch_sub(1, Relaxed) > 0)
    }
}
impl Radio for Wire {
    fn send(&mut self, b: &[u8]) -> Res<()> {
        if !self.silent {
            self.out.lock().unwrap().push_back(b.into())
        }
        Ok(())
    }
    fn receive(&mut self, b: &mut [u8; FRAME]) -> Res<usize> {
        let Some(v) = self.inbox.lock().unwrap().pop_front() else { return Ok(0) };
        b[..v.len()].copy_from_slice(&v);
        Ok(v.len())
    }
}
#[test]
fn two_workers_and_two_cards() {
    for why in [Stop::File, Stop::Lid, Stop::Sleep, Stop::Home, Stop::Closed] {
        interrupted(why);
    }
    for why in [Stop::Closed, Stop::Lid, Stop::Home, Stop::Sleep, Stop::Third, Stop::Lost] {
        let (a, b) = (Mem::new(), Mem::new());
        let (x, y) = (Queue::default(), Queue::default());
        let live = Arc::<AtomicUsize>::default();
        let open = |host, card: &Mem, data: &[u8], inbox, out| {
            let n = store::create(card, TODAY, "txt").unwrap();
            store::save(card, &n, None, |s| s.put(data)).unwrap();
            let peer = Peer { id: if host { 5678 } else { 1234 }, model: if host { 1 } else { 4 } };
            begin(Wire { inbox, out, live: live.clone(), silent: false }, host, peer, Some(Leaf::Note(n)))
        };
        let (da, wa) = open(true, &a, &[b'a'; 2049], x.clone(), y.clone());
        let (db, wb) = open(false, &b, b"b", y.clone(), x.clone());
        let tick = |now, write| {
            for (job, card) in [(&wa, &a), (&wb, &b)] {
                job.step(&Bench::new(card, (true, write), TODAY, now, false));
            }
        };
        for t in 0..80 {
            tick(t * 10, false)
        }
        assert_eq!(da.look().unwrap().other.unwrap().model, 4);
        assert_eq!(db.look().unwrap().other.unwrap().id, 5678);
        for d in [&da, &db] {
            assert!(d.touch(Hand::Give))
        }
        for t in 80..90 {
            tick(t * 10, false)
        }
        for d in [&da, &db] {
            assert_eq!(d.look().unwrap().taking, State::Offered);
            assert!(d.touch(Hand::Take));
        }
        for t in 90..128 {
            tick(t * 10, false)
        }
        for d in [&da, &db] {
            assert_eq!(d.look().unwrap().taking, State::Saving);
            assert_ne!(d.look().unwrap().sending, State::Done);
        }
        assert_eq!(store::list(&a, "2026-12").unwrap().len(), 1);
        match why {
            Stop::Closed => {
                for t in 128..160 {
                    tick(t * 10, true)
                }
                for d in [&da, &db] {
                    assert_eq!(d.look().unwrap().taking, State::Done);
                    assert_eq!(d.look().unwrap().sending, State::Done);
                }
                da.close();
                tick(1700, true);
            }
            Stop::Third => {
                let mut third = b"FTN1".to_vec();
                third.extend_from_slice(&[5, 0, 0, 0, 0, 0, 0, 0, 1]);
                for q in [&x, &y] {
                    q.lock().unwrap().push_front(third.clone())
                }
                tick(1300, true);
            }
            Stop::Lost => tick(30000, true),
            _ => {
                interrupt(why);
                tick(1300, true)
            }
        }
        assert_eq!(live.load(Relaxed), 0, "{why:?}");
        for d in [&da, &db] {
            assert_eq!(d.look().unwrap().stop, Some(why));
            if why != Stop::Closed {
                assert_eq!(d.look().unwrap().taking, State::Stopped);
            }
        }
        for c in [&a, &b] {
            assert_eq!(store::list(c, "2026-12").unwrap().len(), if why == Stop::Closed { 2 } else { 1 });
        }
        assert_eq!(wa.step(&Bench::new(&a, (true, true), TODAY, 40000, false)), Go::Over);
    }
    #[cfg(feature = "wireless")]
    check_instrument();
}

#[cfg(feature = "wireless")]
fn check_instrument() {
    use ft_base::Files;
    for case in 0..3 {
        let (a, b) = (Mem::new(), Mem::new());
        let (x, y) = (Queue::default(), Queue::default());
        let live = Arc::<AtomicUsize>::default();
        let peers = [Peer { id: 23, model: 0 }, Peer { id: 4567, model: 5 }];
        let start = |k: usize, inbox, out| {
            begin(Wire { inbox, out, live: live.clone(), silent: false }, k == 0, peers[k], Some(Leaf::Sample))
        };
        let (da, wa) = start(0, x.clone(), y.clone());
        let (db, wb) = start(1, y, x);
        let turn = |now| {
            for (job, card) in [(&wa, &a), (&wb, &b)] {
                job.step(&Bench::new(card, (true, true), TODAY, now, false));
            }
        };
        for t in 0..60 {
            turn(10 * t);
        }
        for d in [&da, &db] {
            assert!(d.touch(Hand::Give));
        }
        for t in 60..70 {
            turn(10 * t);
        }
        for d in [&da, &db] {
            assert_eq!(d.look().unwrap().taking, State::Offered);
            assert!(d.touch(if case == 0 { Hand::Refuse } else { Hand::Take }));
        }
        for t in 70..80 {
            turn(10 * t);
        }
        if case == 1 {
            assert!(matches!(da.look().unwrap().taking, State::Moving(1..=63, 64)));
            db.close();
        }
        for t in 80..300 {
            turn(10 * t);
        }
        for (d, card, peer) in [(&da, &a, peers[1]), (&db, &b, peers[0])] {
            let s = d.look().unwrap();
            let state = [State::Refused, State::Stopped, State::Done][case];
            assert_eq!((s.sending, s.taking), (state, state));
            let notes = store::list(card, "2026-12").unwrap();
            assert_eq!(notes.len(), usize::from(case == 2));
            if let Some(n) = notes.first() {
                assert_eq!(card.read(&n.path(), 65536).unwrap(), super::check::sample(peer).unwrap().bytes());
            }
            d.close();
        }
        turn(3000);
        assert_eq!(live.load(Relaxed), 0);
    }
}

// On removal the worker refuses expendable jobs without giving them another step.
fn interrupted(why: Stop) {
    for cut in 0..20 {
        let (a, b) = (Mem::new(), Mem::new());
        let (x, y) = (Queue::default(), Queue::default());
        let live = Arc::<AtomicUsize>::default();
        let open = |id, card: &Mem, inbox, out| {
            let n = store::create(card, TODAY, "txt").unwrap();
            store::save(card, &n, None, |s| s.put(&[b'a'; 2049])).unwrap();
            let wire = Wire { inbox, out, live: live.clone(), silent: false };
            begin(wire, id == 1, Peer { id, model: 1 }, Some(Leaf::Note(n)))
        };
        let (da, wa) = open(1, &a, x.clone(), y.clone());
        let (db, wb) = open(2, &b, y, x);
        for t in 0..cut {
            for (d, job, card) in [(&da, &wa, &a), (&db, &wb, &b)] {
                let v = d.look().unwrap();
                if v.other.is_some() && v.sending == State::Empty {
                    d.touch(Hand::Give);
                } else if v.taking == State::Offered {
                    d.touch(Hand::Take);
                }
                job.step(&Bench::new(card, (true, t >= 17), TODAY, t * 100, false));
            }
        }
        let done = da.look().unwrap().taking == State::Done;
        if why == Stop::File {
            assert!(wa.refuse_read(), "card removed at {cut}");
        } else {
            if why == Stop::Closed {
                da.close()
            } else {
                interrupt(why)
            }
            assert_eq!(wa.step(&Bench::new(&a, (true, true), TODAY, 2050, false)), Go::Over);
        }
        assert_eq!(da.look().unwrap().stop, Some(why));
        assert!(!matches!(da.look().unwrap().taking, State::Moving(..) | State::Saving | State::Offered));
        assert_eq!(wa.step(&Bench::new(&a, (true, true), TODAY, 2100, false)), Go::Over);
        assert_eq!(store::list(&a, "2026-12").unwrap().len(), 1 + usize::from(done));
        db.close();
        wb.step(&Bench::new(&b, (true, true), TODAY, 2100, false));
        assert_eq!(live.load(Relaxed), 0);
    }
}
