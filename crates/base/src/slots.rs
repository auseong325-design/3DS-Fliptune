// SPDX-License-Identifier: MIT
//! Saving that survives a power cut: two files, always overwriting the older one. Whatever happens in the middle of a write,
//! the other file still holds the state before it.
use crate::{crc32, Error, Files, Rd, Res, Wr};
use alloc::{format, string::String, string::ToString, vec::Vec};

const HEAD: usize = 20;
const PIECE: usize = 16 << 10;
/// How often a file that cannot be read keeps the other one from being used: it may be the newer one.
pub const DOUBTS: u8 = 2;

#[derive(Clone)]
pub struct Slots {
    base: String,
    /// Marks what the file is and which layout its contents have.
    kind: u32,
    /// Number of the newest state, and which file holds it (0 or 1). None: nothing usable was found yet.
    last: Option<(u32, usize)>,
    /// The checksum of the newest state
    sum: u32,
    /// So often one file was readable while the other gave no answer.
    doubts: u8,
    /// A fallback may be displayed, but it cannot choose a safe slot to replace.
    uncertain: bool,
    limit: usize,
}

impl Slots {
    /// Uses `<base>.a` and `<base>.b`. Files longer than `limit` are not looked at.
    pub fn new(base: &str, kind: u32, limit: usize) -> Self {
        Slots { base: base.to_string(), kind, last: None, sum: 0, doubts: 0, uncertain: false, limit }
    }
    fn path(&self, i: usize) -> String {
        format!("{}.{}", self.base, ["a", "b"][i])
    }
    fn look(&self, files: &dyn Files, i: usize) -> Res<(u32, u32, Vec<u8>)> {
        let mut v = files.read(&self.path(i), self.limit.saturating_add(HEAD))?;
        let mut r = Rd::new(&v);
        let (magic, kind, seq, len, crc) = (r.u32le()?, r.u32le()?, r.u32le()?, r.u32le()? as usize, r.u32le()?);
        if magic != u32::from_le_bytes(*b"FTS1") || kind != self.kind {
            return Err(Error::Bad("not this kind of state"));
        }
        if len > r.left() {
            return Err(Error::Short);
        }
        if crc32(crc32(0, &v[4..16]), &v[HEAD..HEAD + len]) != crc {
            return Err(Error::Bad("checksum"));
        }
        v.truncate(HEAD + len);
        v.drain(..HEAD);
        Ok((seq, crc, v))
    }
    /// The newest state that is whole. `Missing` if neither file was ever written; `Io` or `NoMemory` if there may be a
    /// newer state that could not be read. After `DOUBTS` such answers a file counts as lost, if the other one can be read.
    pub fn load(&mut self, files: &dyn Files) -> Res<Vec<u8>> {
        let both = [self.look(files, 0), self.look(files, 1)];
        let silent = |r: &Res<(u32, u32, Vec<u8>)>| matches!(r, Err(Error::Io(_) | Error::NoMemory));
        self.uncertain = both.iter().any(silent);
        if let Some(i) = both.iter().position(silent) {
            if silent(&both[1 - i]) || self.doubts < DOUBTS {
                self.doubts += !silent(&both[1 - i]) as u8;
                return both.into_iter().nth(i).map_or(Err(Error::Missing), |r| r.map(|r| r.2));
            }
        }
        if !self.uncertain {
            self.doubts = 0;
        }
        let [a, b] = both;
        let (i, new) = match (a, b) {
            // the counter may wrap: "newer" is a short way ahead
            (Ok(a), Ok(b)) if b.0.wrapping_sub(a.0) as i32 > 0 => (1, b),
            (Ok(a), _) => (0, a),
            (Err(_), Ok(b)) => (1, b),
            (Err(Error::Missing | Error::Io(_) | Error::NoMemory), Err(e)) | (Err(e), Err(_)) => return Err(e),
        };
        (self.last, self.sum) = (Some((new.0, i)), new.1);
        Ok(new.2)
    }
    /// Merging new entries requires an answer from both files, however many times it takes.
    pub fn load_for_update(&mut self, files: &dyn Files) -> Res<Vec<u8>> {
        self.doubts = 0;
        self.load(files)
    }
    /// A new snapshot can supersede either generation once we know which one is older.
    pub fn confirm(&mut self, files: &dyn Files) -> Res<()> {
        if self.uncertain {
            if let Err(e @ (Error::Io(_) | Error::NoMemory)) = self.load_for_update(files) {
                return Err(e);
            }
        }
        Ok(())
    }
    /// Does the card still hold the state that was read or written last? Asked after the card was out: if not, it is another
    /// card, with a state of its own. True if it does not answer.
    pub fn at_home(&self, files: &dyn Files) -> bool {
        let head = |i| -> Res<(u32, u32)> {
            let mut b = [0; HEAD];
            files.open(&self.path(i))?.read_full(0, &mut b)?;
            let mut r = Rd::new(&b[8..]);
            Ok((r.u32le()?, (r.u32le()?, r.u32le()?).1))
        };
        match self.last {
            Some((seq, i)) => head(i).map_or_else(|e| matches!(e, Error::Io(_)), |h| h == (seq, self.sum)),
            None => (0..2).all(|i| head(i).is_err()),
        }
    }
    /// Writes a new state over the older one. Call `load` once before the first `save`.
    pub fn save(&mut self, files: &dyn Files, data: &[u8]) -> Res<()> {
        self.confirm(files)?;
        let mut s = self.start(data)?;
        while !self.step(files, &mut s)? {}
        Ok(())
    }
    /// The same in small writes, for large states while music plays. Until the last one the state before it counts.
    pub fn start(&self, data: &[u8]) -> Res<Saving> {
        if self.uncertain {
            return Err(Error::Io(-2));
        }
        if data.len() > self.limit {
            return Err(Error::TooBig);
        }
        let (seq, slot) = self.last.map_or((1, 0), |(s, i)| (s.wrapping_add(1), 1 - i));
        let mut w = Wr::new();
        w.data.try_reserve_exact(HEAD + data.len()).map_err(|_| Error::NoMemory)?;
        w.bytes(b"FTS1").u32(self.kind).u32(seq).u32(data.len() as u32);
        let crc = crc32(crc32(0, &w.data[4..16]), data);
        w.u32(crc).bytes(data);
        Ok(Saving { seq, slot, data: w.data, done: 0 })
    }
    /// Writes at most 16 KB. True when the new state is whole. After an error the next step begins again.
    pub fn step(&mut self, files: &dyn Files, s: &mut Saving) -> Res<bool> {
        let (path, end) = (self.path(s.slot), s.data.len().min(s.done + PIECE));
        match core::mem::take(&mut s.done) {
            0 => files.write(&path, &s.data[..end])?,
            at => files.write_at(&path, at as u64, &s.data[at..end])?,
        }
        s.done = end;
        if end == s.data.len() {
            self.last = Some((s.seq, s.slot));
            self.sum = Rd::new(&s.data[16..]).u32le()?;
        }
        Ok(end == s.data.len())
    }
}

/// A state on its way to the card.
pub struct Saving {
    seq: u32,
    slot: usize,
    data: Vec<u8>,
    done: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Mem;
    #[test]
    fn newest_first() {
        let m = Mem::new();
        let mut s = Slots::new("/state", 7, 100);
        assert_eq!(s.load(&m), Err(Error::Missing));
        for i in 0..5u8 {
            s.save(&m, &[i; 9]).unwrap();
            assert_eq!(Slots::new("/state", 7, 100).load(&m).unwrap(), [i; 9]);
        }
        assert!(Slots::new("/state", 8, 100).load(&m).is_err());
        assert_eq!(s.save(&m, &[0; 101]), Err(Error::TooBig));
    }
    #[test]
    fn a_power_cut_anywhere_loses_only_the_newest() {
        let m = Mem::new();
        let mut s = Slots::new("/state", 7, 1000);
        s.save(&m, b"first state").unwrap();
        s.save(&m, b"second state").unwrap();
        let old = m.read("/state.a", 1000).unwrap();
        s.save(&m, b"third state").unwrap();
        let new = m.read("/state.a", 1000).unwrap();
        for cut in 0..=new.len() {
            // the card may hold the new beginning and whatever was there before, or a file that ends early
            let mut mixed = new[..cut].to_vec();
            mixed.extend_from_slice(&old[cut.min(old.len())..]);
            for v in [new[..cut].to_vec(), mixed, {
                let mut z = new[..cut].to_vec();
                z.resize(new.len(), 0);
                z
            }] {
                m.write("/state.a", &v).unwrap();
                let mut t = Slots::new("/state", 7, 1000);
                let got = t.load(&m).unwrap();
                assert!(
                    got == b"second state" || got == b"third state" || got == b"first state" && v == old,
                    "cut {cut}"
                );
                t.save(&m, b"after").unwrap();
                assert_eq!(Slots::new("/state", 7, 1000).load(&m).unwrap(), b"after");
                m.write("/state.b", &{
                    let mut x = Slots::new("/tmp", 7, 1000);
                    x.last = Some((1, 0));
                    x.save(&m, b"second state").unwrap();
                    m.read("/tmp.b", 1000).unwrap()
                })
                .unwrap();
            }
        }
    }
    #[test]
    fn a_file_that_cannot_be_read_is_not_called_damaged() {
        let m = Mem::new();
        let mut s = Slots::new("/state", 7, 100);
        s.save(&m, b"old").unwrap();
        s.save(&m, b"new").unwrap();
        m.write("/state.a", b"FTS1 something else").unwrap();
        let c = crate::Moody { card: &m, fails: |_: &str, path: &str| path == "/state.b" };
        assert_eq!(Slots::new("/state", 7, 100).load(&c), Err(Error::Io(-2)));
        assert_eq!(Slots::new("/state", 7, 100).load(&m).unwrap(), b"new");
        m.remove("/state.b").unwrap();
        assert_eq!(Slots::new("/state", 7, 100).load(&m), Err(Error::Short));
    }
    /// The newer file does not answer for a moment. Taking the older one for the newest would write over the newer one.
    #[test]
    fn a_silent_file_may_be_the_newer_one() {
        for (n, silent) in [(1, "/state.a"), (2, "/state.b"), (3, "/state.a")] {
            let m = Mem::new();
            let mut s = Slots::new("/state", 7, 100);
            (0..n).for_each(|i| s.save(&m, &[i]).unwrap());
            let c = crate::Moody { card: &m, fails: |call: &str, path: &str| call == "open" && path == silent };
            let mut t = Slots::new("/state", 7, 100);
            for _ in 0..DOUBTS {
                assert_eq!(t.load(&c), Err(Error::Io(-2)));
            }
            assert_eq!(t.clone().load(&m), Ok(vec![n - 1]));
            // it stays silent: what is left is better than nothing
            assert_eq!(t.load(&c), if n > 1 { Ok(vec![n - 2]) } else { Err(Error::Missing) });
            // A fallback can be displayed. It cannot choose which generation may be overwritten.
            assert!(t.save(&c, &[99]).is_err());
            assert_eq!(Slots::new("/state", 7, 100).load(&m), Ok(vec![n - 1]));
            t.save(&m, &[99]).unwrap();
            assert_eq!(Slots::new("/state", 7, 100).load(&m), Ok(vec![99]));
        }
    }
    #[test]
    fn another_card_is_noticed() {
        let (mine, other) = (Mem::new(), Mem::new());
        let mut s = Slots::new("/state", 7, 100);
        assert!(s.at_home(&mine));
        Slots::new("/state", 7, 100).save(&other, b"theirs").unwrap();
        assert!(!s.at_home(&other), "nothing was saved here yet");
        for text in [b"my 1", b"my 2"] {
            s.save(&mine, text).unwrap();
            assert!(s.at_home(&mine) && !s.at_home(&other) && !s.at_home(&Mem::new()));
        }
        let mut t = Slots::new("/state", 7, 100);
        t.load(&mine).unwrap();
        assert!(t.at_home(&mine) && !t.at_home(&other));
        assert!(t.at_home(&crate::Moody { card: &other, fails: |_: &str, _: &str| true }), "no answer says nothing");
    }
    #[test]
    fn after_an_error_all_of_it_is_written_again() {
        let (m, big) = (Mem::new(), vec![7u8; 40_000]);
        let mut s = Slots::new("/state", 7, 50_000);
        let mut w = s.start(&big).unwrap();
        assert_eq!(s.step(&m, &mut w), Ok(false));
        let c = crate::Moody { card: &m, fails: |_: &str, _: &str| true };
        assert!(s.step(&c, &mut w).is_err());
        // another card, or the same one after somebody has cleaned it up
        m.remove("/state.a").unwrap();
        while !s.step(&m, &mut w).unwrap() {}
        assert_eq!(Slots::new("/state", 7, 50_000).load(&m), Ok(big));
    }
    #[test]
    fn a_large_state_goes_in_pieces() {
        let (m, big) = (Mem::new(), vec![7u8; 40_000]);
        let mut s = Slots::new("/state", 7, 50_000);
        s.save(&m, b"old").unwrap();
        let mut w = s.start(&big).unwrap();
        for last in [false, false, true] {
            assert_eq!(Slots::new("/state", 7, 50_000).load(&m).unwrap(), b"old");
            assert_eq!(s.step(&m, &mut w), Ok(last));
        }
        assert_eq!(Slots::new("/state", 7, 50_000).load(&m).unwrap(), big);
        s.save(&m, b"new").unwrap();
        assert_eq!(Slots::new("/state", 7, 50_000).load(&m).unwrap(), b"new");
    }
}
