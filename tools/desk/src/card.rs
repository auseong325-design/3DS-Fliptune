// SPDX-License-Identifier: GPL-3.0-only
//! The memory card of the console: one thing at a time, slow, sometimes standing still, and with faults on order.
use crate::cost::Slow;
use crate::mem::count_for;
use crate::shelf::{Data, Op, Shelf, Torn};
use crate::sim::{Ns, Sim};
use ft_base::files::Directory;
use ft_base::{Entry, Error, Files, Res, Rng, Source};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};

/// The system's number for "no card", as good as any other
const GONE: Error = Error::Io(0xc880_44cc_u32 as i32);
const BROKEN: Error = Error::Io(0xc8a0_4555_u32 as i32);

/// Is told about everything that touches the card, before it happens.
pub trait Watch: Send + Sync {
    fn card(&self, what: What, path: &str, bytes: usize);
    fn card_done(&self, what: What, took: Ns);
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Open,
    Read,
    /// To a `Watch` only: a read at one of the two ends of a file, where a song keeps its words
    Ends,
    List,
    Size,
    Write,
    /// Making, removing, renaming
    Change,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Faults {
    /// Taken out
    pub gone: bool,
    pub full: bool,
    /// So many of the next things fail
    pub errors: u32,
    /// So many of the next reads bring less than was asked for
    pub shorts: u32,
    /// The next read or write takes this much longer
    pub stall: Ns,
    /// One in so many reads fails; 0: none
    pub one_in: u32,
    /// Something happens to the call after so many others
    pub at: Option<(u32, Blow)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Blow {
    Stall(Ns),
    /// This call and so many after it fail
    Errors(u32),
    /// The card comes out while it is asked
    Gone,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Traffic {
    pub opens: u64,
    pub reads: u64,
    pub read_bytes: u64,
    pub writes: u64,
    pub written: u64,
    /// The longest anybody had to wait for one thing
    pub longest: Ns,
}
struct Doing {
    op: Op,
    from: Ns,
    to: Ns,
}
struct Inner {
    shelf: Shelf,
    rom: Shelf,
    rng: Rng,
    faults: Faults,
    /// Counts how often the card was taken out: files opened before are lost
    plugged: u32,
    free_at: Ns,
    /// Where the last read ended, to tell a jump from going on
    last: (u64, u64),
    opened: u64,
    /// Everything that was asked of the card, for `Faults::at`
    calls: u32,
    traffic: Traffic,
    doing: Vec<Doing>,
    /// Everything that was written, for trying a power cut at every place
    log: Option<Vec<(Ns, Op)>>,
}
struct Device {
    sim: Arc<Sim>,
    slow: Slow,
    m: Mutex<Inner>,
    watch: OnceLock<Weak<dyn Watch>>,
}
impl Device {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.m.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn tell(&self, f: impl FnOnce(&dyn Watch)) {
        if let Some(w) = self.watch.get().and_then(Weak::upgrade) {
            f(&*w);
        }
    }
    /// Waits for its turn, then for the card. `jumps`: how often it has to look somewhere else first.
    fn wait(&self, what: What, jumps: u32, bytes: usize, doing: Option<Op>) -> Res<()> {
        self.sim.spend(self.slow.call);
        let (to, fault) = {
            let mut g = self.lock();
            let mut t = 0;
            for _ in 0..jumps {
                let (a, b) = self.slow.jump;
                t += a + (b - a) * g.rng.below(1000) as u64 / 1000;
            }
            let (here, gone) = (g.faults.at.take(), g.faults.gone);
            match here {
                Some((0, Blow::Stall(ns))) => g.faults.stall = ns,
                Some((0, Blow::Errors(n))) => g.faults.errors = n + 1,
                Some((0, Blow::Gone)) => g.faults.gone = true,
                Some((n, b)) => g.faults.at = Some((n - 1, b)),
                None => {}
            }
            g.plugged += (g.faults.gone && !gone) as u32;
            g.calls += 1;
            let mut stall = std::mem::take(&mut g.faults.stall);
            if what == What::Write {
                let (a, b) = self.slow.write;
                let per_second = a + (b - a) * g.rng.below(1000) as u64 / 1000;
                t += bytes as u64 * crate::sim::SEC / per_second;
                if stall == 0 && g.rng.below(self.slow.stall_one_in) == 0 {
                    // most of them short, a few as long as they have been seen
                    let x = g.rng.unit();
                    stall = (self.slow.stall as f32 * x * x * x) as Ns;
                }
                g.traffic.writes += 1;
                g.traffic.written += bytes as u64;
            } else {
                t += bytes as u64 * crate::sim::SEC / self.slow.read;
                if what == What::Read {
                    g.traffic.reads += 1;
                    g.traffic.read_bytes += bytes as u64;
                }
            }
            let now = self.sim.now();
            let from = g.free_at.max(now);
            let to = from + t + stall;
            g.free_at = to;
            g.traffic.longest = g.traffic.longest.max(to - now);
            let writes = matches!(what, What::Write | What::Change);
            let one_in = what == What::Read && g.faults.one_in > 0 && {
                let n = g.faults.one_in;
                g.rng.below(n) == 0
            };
            let fault = if g.faults.gone {
                Some(GONE)
            } else if g.faults.errors > 0 {
                g.faults.errors -= 1;
                Some(BROKEN)
            } else if g.faults.full && what == What::Write {
                Some(Error::Full)
            } else {
                one_in.then_some(BROKEN)
            };
            if let (Some(op), None, true) = (doing, fault, writes) {
                g.doing.push(Doing { op, from, to });
            }
            (to, fault)
        };
        let now = self.sim.now();
        self.sim.wait_until(to);
        self.tell(|w| w.card_done(what, to - now));
        match fault {
            Some(e) => Err(e),
            // pulled out while it was waiting
            None if self.lock().faults.gone => {
                self.lock().doing.retain(|d| d.to > to);
                Err(GONE)
            }
            None => Ok(()),
        }
    }
    fn change(&self, op: Op) -> Res<()> {
        let _desk = count_for(None);
        let what = if matches!(op, Op::Write(..) | Op::WriteAt(..)) { What::Write } else { What::Change };
        self.tell(|w| w.card(what, op.path(), op.bytes()));
        self.wait(what, if what == What::Write { 2 } else { 5 }, op.bytes(), Some(op))?;
        // the thread that has waited longest is done first, and nobody was served in between
        let mut g = self.lock();
        let Doing { op, .. } = g.doing.remove(0);
        let r = g.shelf.apply(&op);
        if let (Ok(()), Some(log)) = (&r, &mut g.log) {
            log.push((self.sim.now(), op));
        }
        r
    }
}

/// The card, or with `rom` the files inside the app, which come from the same card.
pub struct Card {
    dev: Arc<Device>,
    rom: bool,
}
impl Card {
    pub fn new(sim: Arc<Sim>, slow: Slow, seed: u32, shelf: Shelf, rom: Shelf) -> (Card, Card) {
        let dev = Arc::new(Device {
            sim,
            slow,
            m: Mutex::new(Inner {
                shelf,
                rom,
                rng: Rng::new(seed ^ 0xCA2D),
                faults: Faults::default(),
                plugged: 0,
                free_at: 0,
                last: (0, 0),
                opened: 0,
                calls: 0,
                traffic: Traffic::default(),
                doing: vec![],
                log: None,
            }),
            watch: OnceLock::new(),
        });
        (Card { dev: dev.clone(), rom: false }, Card { dev, rom: true })
    }
    pub fn set_watch(&self, w: Weak<dyn Watch>) {
        _ = self.dev.watch.set(w);
    }
    pub fn traffic(&self) -> Traffic {
        self.dev.lock().traffic
    }
    pub fn faults(&self, f: impl FnOnce(&mut Faults)) {
        let mut g = self.dev.lock();
        let was = g.faults.gone;
        f(&mut g.faults);
        g.plugged += (g.faults.gone && !was) as u32;
    }
    /// Changes what lies on the card behind the player's back.
    pub fn edit<T>(&self, f: impl FnOnce(&mut Shelf) -> T) -> T {
        f(&mut self.dev.lock().shelf)
    }
    pub fn keep_log(&self) {
        self.dev.lock().log = Some(vec![]);
    }
    pub fn log(&self) -> Vec<(Ns, Op)> {
        self.dev.lock().log.clone().unwrap_or_default()
    }
    /// Nothing is wrong with it at the moment.
    pub fn sound(&self) -> bool {
        self.dev.lock().faults == Faults::default()
    }
    pub fn calls(&self) -> u32 {
        self.dev.lock().calls
    }
    /// The card as it is when the power goes at this moment.
    pub fn cut(&self, how: Torn) -> Shelf {
        let g = self.dev.lock();
        let (mut s, now) = (g.shelf.clone(), self.dev.sim.now());
        for d in g.doing.iter().filter(|d| d.from < now) {
            let part = (now - d.from) as f64 / (d.to - d.from).max(1) as f64;
            s.tear(&d.op, (d.op.bytes() as f64 * part) as usize, how);
        }
        s
    }
    fn look(&self, what: What, path: &str, jumps: u32) -> Res<Data> {
        self.dev.tell(|w| w.card(what, path, 0));
        self.dev.wait(what, jumps, 0, None)?;
        let g = self.dev.lock();
        if self.rom { &g.rom } else { &g.shelf }.get(path).cloned()
    }
    fn pages(&self, dir: &str) -> Res<Pages> {
        let _desk = count_for(None);
        self.dev.tell(|w| w.card(What::List, dir, 0));
        self.dev.wait(What::List, 2, 0, None)?;
        let (mut v, plugged) = {
            let g = self.dev.lock();
            ((if self.rom { &g.rom } else { &g.shelf }).list(dir)?, g.plugged)
        };
        // The order of a FAT folder is that of its history.
        v.sort_by_key(|(n, _)| ft_base::crc32(0, n.as_bytes()));
        Ok(Pages { dev: self.dev.clone(), plugged, rows: v.into_iter() })
    }
}
struct Pages {
    dev: Arc<Device>,
    plugged: u32,
    rows: std::vec::IntoIter<(String, Option<u64>)>,
}
impl Directory for Pages {
    fn page(&mut self, each: &mut dyn FnMut(Entry) -> bool) -> Res<bool> {
        let desk = count_for(None);
        let n = self.rows.len().min(32);
        self.dev.wait(What::List, 0, n * 0x228, None)?;
        if self.dev.lock().plugged != self.plugged {
            return Err(GONE);
        }
        for (name, size) in self.rows.by_ref().take(n) {
            let _player = crate::mem::count_as_before(&desk);
            if !each(Entry { name: &name, dir: size.is_none(), size: size.unwrap_or(0) }) {
                return Ok(false);
            }
        }
        Ok(n != 0)
    }
}
impl Files for Card {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        let _desk = count_for(None);
        // every folder on the way is looked up
        let data = self.look(What::Open, path, path.matches('/').count().min(4) as u32)?;
        let mut g = self.dev.lock();
        g.opened += 1;
        g.traffic.opens += 1;
        let (id, plugged) = (g.opened, g.plugged);
        Ok(Box::new(Handle { dev: self.dev.clone(), data, id, plugged, path: path.into() }))
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        let mut pages = self.pages(dir)?;
        while pages.page(each)? {}
        Ok(())
    }
    fn directory(&self, dir: &str) -> Res<Option<Box<dyn Directory>>> {
        Ok(Some(Box::new(self.pages(dir)?)))
    }
    fn size(&self, path: &str) -> Res<u64> {
        let _desk = count_for(None);
        self.look(What::Size, path, 2).map(|d| d.len())
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.change_card(|| Op::Write(path.into(), data.into()))
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.change_card(|| Op::WriteAt(path.into(), at, data.into()))
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.change_card(|| Op::Remove(path.into()))
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.change_card(|| Op::Rename(from.into(), to.into()))
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.change_card(|| Op::MakeDir(path.into()))
    }
    fn free(&self) -> Res<u64> {
        let full = self.dev.lock().faults.full;
        self.dev.wait(What::Size, 1, 0, None)?;
        Ok(if full { 0 } else { 8 << 30 })
    }
}
impl Card {
    fn change_card(&self, op: impl FnOnce() -> Op) -> Res<()> {
        let _desk = count_for(None);
        if self.rom {
            return Err(Error::Unsupported("the app itself is not written"));
        }
        self.dev.change(op())
    }
}

/// An open file. It keeps its contents even when somebody replaces the file, but not when the card is taken out.
struct Handle {
    dev: Arc<Device>,
    data: Data,
    id: u64,
    plugged: u32,
    path: String,
}
impl Source for Handle {
    fn len(&self) -> u64 {
        self.data.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let _desk = count_for(None);
        let mut n = (self.data.len().saturating_sub(at)).min(buf.len() as u64) as usize;
        let jump = {
            let mut g = self.dev.lock();
            let jump = g.last != (self.id, at);
            if g.plugged != self.plugged {
                return Err(GONE);
            }
            if g.faults.shorts > 0 && n > 1 {
                g.faults.shorts -= 1;
                n = 1 + g.rng.below(n as u32 - 1) as usize;
            }
            g.last = (self.id, at + n as u64);
            jump
        };
        let ends = at == 0 || at + n as u64 == self.data.len();
        self.dev.tell(|w| w.card(if ends { What::Ends } else { What::Read }, &self.path, n));
        self.dev.wait(What::Read, jump as u32, n, None)?;
        self.data.read_at(at, &mut buf[..n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{MS, SEC};
    fn card(shelf: Shelf) -> (Arc<Sim>, Card) {
        let sim = Arc::new(Sim::new([0; 5]));
        sim.sit();
        (sim.clone(), Card::new(sim, crate::cost::OLD.card, 1, shelf, Shelf::default()).0)
    }
    #[test]
    fn one_folder_read_per_page_and_no_handle_survives_removal() {
        let mut s = Shelf::default();
        for n in 0..65 {
            s.put(&format!("/a/{n}"), Data::bytes(vec![7]));
        }
        let (_sim, c) = card(s);
        let mut pages = c.directory("/a").unwrap().expect("console directory");
        let mut found = std::collections::BTreeSet::new();
        for n in [32, 32, 1, 0] {
            let before = found.len();
            let calls = c.calls();
            let more = pages.page(&mut |e| found.insert(e.name.to_owned())).unwrap();
            assert_eq!((found.len() - before, more, c.calls() - calls), (n, n > 0, 1));
        }
        let mut pages = c.directory("/a").unwrap().unwrap();
        c.faults(|f| f.gone = true);
        c.faults(|f| f.gone = false);
        assert_eq!(pages.page(&mut |_| panic!("stale folder")), Err(GONE));
    }
    #[test]
    fn as_slow_as_the_real_one() {
        let mut s = Shelf::default();
        s.put("/a", Data::made(10 << 20, |_, b| b.fill(1)));
        let (sim, c) = card(s);
        let mut f = c.open("/A").unwrap();
        let (t, mut b) = (sim.now(), vec![0; 32 << 10]);
        for i in 0..160 {
            assert_eq!(f.read_at(i * b.len() as u64, &mut b), Ok(b.len()));
        }
        let ms = (sim.now() - t) / MS;
        assert!((1015..1060).contains(&ms), "5 MB in {ms} ms");
        let t = sim.now();
        for _ in 0..200 {
            f.read_at(77, &mut b[..100]).unwrap();
        }
        let ms = (sim.now() - t) / MS;
        assert!((400..1300).contains(&ms), "200 jumps in {ms} ms");
        c.make_dir("/x").unwrap();
        let t = sim.now();
        for i in 0..300 {
            c.write_at("/x/y", i * 16384, &vec![0; 16384]).unwrap();
        }
        let per_second = 300 * 16384 * SEC / (sim.now() - t) / 1024;
        assert!((80..300).contains(&per_second), "{per_second} KB/s");
        assert!(c.traffic().longest > 300 * MS);
    }
    #[test]
    fn faults_on_order() {
        let mut s = Shelf::default();
        s.put("/a", Data::bytes(vec![7; 1000]));
        let (_sim, c) = card(s);
        let mut f = c.open("/a").unwrap();
        let mut b = [0; 1000];
        c.faults(|f| f.shorts = 1);
        assert!(f.read_at(0, &mut b).unwrap() < 1000);
        assert_eq!(f.read_full(0, &mut b), Ok(()));
        c.faults(|f| f.errors = 1);
        assert_eq!((f.read_at(0, &mut b), f.read_at(0, &mut b)), (Err(BROKEN), Ok(1000)));
        c.faults(|f| f.full = true);
        assert_eq!((c.write("/b", b"x"), c.remove("/a")), (Err(Error::Full), Ok(())));
        c.faults(|f| *f = Faults { gone: true, ..Default::default() });
        assert!(c.size("/a").is_err() && f.read_at(0, &mut b).is_err());
        c.faults(|f| f.gone = false);
        assert_eq!((c.size("/a"), f.read_at(0, &mut b)), (Err(Error::Missing), Err(GONE)));
    }
}
