// SPDX-License-Identifier: GPL-3.0-only
//! One clock and one fault table for every kind of Asked. Never sleep on the host.
use super::*;
use ft_base::{files::Entry, Mem, Moody};

struct NoRoom;
impl Files for NoRoom {
    fn open(&self, _: &str) -> Res<Box<dyn Source>> {
        Err(Error::NoMemory)
    }
    fn list(&self, _: &str, _: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        Err(Error::NoMemory)
    }
    fn size(&self, _: &str) -> Res<u64> {
        Err(Error::NoMemory)
    }
    fn write(&self, _: &str, _: &[u8]) -> Res<()> {
        Err(Error::NoMemory)
    }
    fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
        Err(Error::NoMemory)
    }
    fn remove(&self, _: &str) -> Res<()> {
        Err(Error::NoMemory)
    }
    fn rename(&self, _: &str, _: &str) -> Res<()> {
        Err(Error::NoMemory)
    }
    fn make_dir(&self, _: &str) -> Res<()> {
        Err(Error::NoMemory)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fault {
    Refused,
    Late,
    Twice,
    Dropped,
    Stopped,
    Hurry,
    Memory,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Once,
    Steps,
    Load,
    Glance,
    Decode,
    Change,
    Insist,
}

type Poll = Box<dyn Fn() -> Option<Res<()>>>;
fn poll<T: 'static>(asked: Asked<Res<T>>) -> Poll {
    Box::new(move || asked.take().map(|r| r.map(drop)))
}
fn ask(kind: Kind, n: &Note) -> (Poll, Work) {
    let mut out = Vec::new();
    let path = n.path();
    let save = |c: &dyn Files| c.write("/saved", b"whole");
    let take = match kind {
        Kind::Once => poll(read(&mut out, move |c, _| c.size(&path))),
        Kind::Steps => {
            let mut first = true;
            poll(steps(&mut out, move |c| {
                let len = c.size(&path)?;
                Ok((!core::mem::take(&mut first)).then_some(len))
            }))
        }
        Kind::Load => poll(load(&mut out, &path, 1 << 20)),
        Kind::Glance => {
            let mut s = Small::new(0);
            s.want(core::iter::once(n), &mut out);
            poll(s.going.pop().unwrap().1)
        }
        Kind::Decode => {
            let mut l = Large::on(Tex::page(0));
            l.show(Some(&path), (64, 48), &mut out);
            poll(l.going.take().unwrap())
        }
        Kind::Change => poll(write(&mut out, move |c, _| save(c))),
        Kind::Insist => poll(insist(&mut out, save)),
    };
    let Some(Intent::Work(w)) = out.pop() else { panic!() };
    (take, w)
}

#[test]
fn every_question_reports_its_end_once() {
    use self::Kind::*;
    use Fault::*;
    let n = Note::new(store::Place::Ctr, "2026-12/1225-1405.png").unwrap();
    let page = Page { w: 64, h: 48, flat: alloc::vec![0x801F; 64 * 48], ..Page::default() };
    let mut bytes = Vec::new();
    page.write(|p: &[u8]| {
        bytes.extend_from_slice(p);
        Ok(())
    })
    .unwrap();
    for kind in [Once, Steps, Load, Glance, Decode, Change, Insist] {
        for fault in [Refused, Late, Twice, Dropped, Stopped, Hurry, Memory] {
            let card = Mem::new();
            card.put(&n.path(), bytes.clone());
            let refused = Moody { card: &card, fails: |_: &str, _: &str| true };
            let fs: &dyn Files = match fault {
                Memory => &NoRoom,
                Refused => &refused,
                _ => &card,
            };
            let (take, job) = ask(kind, &n);
            let delay = if fault == Twice { 2 * FAREWELL } else { FAREWELL };
            for now in (0..=delay).step_by(100) {
                assert!(matches!(job.step(&Bench::new(fs, (false, false), Date::default(), now, false)), Go::Wait(_)));
                assert_eq!(take(), None);
            }
            assert_eq!(card.size("/saved"), Err(Error::Missing));
            let writes = matches!(kind, Change | Insist);
            let expected = match fault {
                Refused => Err(Error::Io(-2)),
                Memory => Err(Error::NoMemory),
                Dropped | Stopped => Err(Error::Stopped),
                Hurry if !writes => Err(Error::Stopped),
                _ => Ok(()),
            };
            if fault == Stopped {
                job.stop();
            }
            if fault != Dropped {
                let bench = Bench::new(fs, (true, true), Date::default(), delay, fault == Hurry);
                let go = (0..100).map(|_| job.step(&bench)).find(|&go| go != Go::On).unwrap();
                if kind == Insist && matches!(fault, Memory | Refused) {
                    assert_eq!(go, Go::Wait(AGAIN));
                    assert_eq!(take(), Some(expected));
                    assert_eq!(take(), None);
                    assert_eq!(
                        job.step(&Bench::new(&card, (true, true), Date::default(), delay + AGAIN, false)),
                        Go::Over
                    );
                } else {
                    assert_eq!(go, Go::Over);
                }
            }
            let retry = kind == Insist && matches!(fault, Memory | Refused);
            let expected = if retry { Ok(()) } else { expected };
            drop(job);
            assert_eq!(take(), Some(expected), "{kind:?} {fault:?}");
            assert_eq!(take(), None);
            assert_eq!(card.size("/saved").is_ok(), writes && expected.is_ok());
        }
    }
}

#[test]
fn an_old_answer_and_its_memory_belong_only_to_the_old_page() {
    let mut out = Vec::new();
    let card = Mem::new();
    let b = Bench::new(&card, (true, false), Date::default(), 0, false);
    for _ in 0..60 {
        let data = Arc::new(alloc::vec![0u8; 128 << 10]);
        let seen = Arc::downgrade(&data);
        let old = read(&mut out, move |_, _| Res::Ok(data));
        let new = read(&mut out, |_, _| Ok(42));
        let Some(Intent::Work(last)) = out.pop() else { panic!() };
        let Some(Intent::Work(first)) = out.pop() else { panic!() };
        assert_eq!(last.step(&b), Go::Over);
        drop(old);
        assert_eq!(first.step(&b), Go::Over);
        assert!(seen.upgrade().is_none());
        assert_eq!(new.take(), Some(Ok(42)));
        assert_eq!(new.take(), None);
    }
}

#[test]
fn the_slowest_thumbnail_cannot_replace_another_note() {
    let card = Mem::new();
    let mut s = Small::new(0);
    let mut out = Vec::new();
    let b = Bench::new(&card, (true, false), Date::default(), 0, false);
    let note = |i| Note::new(store::Place::Ctr, &alloc::format!("2026-12/n{i}.txt")).unwrap();
    let old = note(0);
    card.put(&old.path(), b"old");
    s.want(core::iter::once(&old), &mut out);
    let Some(Intent::Work(late)) = out.pop() else { panic!() };
    s.again(&old.path());
    for i in 1..=PLACES {
        let n = note(i);
        card.put(&n.path(), b"new");
        s.want(core::iter::once(&n), &mut out);
        let Some(Intent::Work(job)) = out.pop() else { panic!() };
        assert_eq!(job.step(&b), Go::Over);
        assert!(s.step());
    }
    assert_eq!(late.step(&b), Go::Over);
    assert!(s.step());
    assert_eq!(s.words(&note(PLACES)), Some("new"));
    // The invalidated cell is now the oldest. Reusing it must change its owner.
    let other = note(PLACES + 1);
    card.put(&other.path(), b"other");
    s.want(core::iter::once(&other), &mut out);
    let Some(Intent::Work(job)) = out.pop() else { panic!() };
    assert_eq!(job.step(&b), Go::Over);
    assert!(s.step());
    assert_eq!(s.words(&old), None);
    assert_eq!(s.words(&other), Some("other"));
    s.leave();
    assert!(!s.busy() && s.words(&old).is_none());
}
