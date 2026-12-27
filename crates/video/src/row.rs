// SPDX-License-Identifier: MIT
//! Films that can be read only from the front to the back: how to come back to a place all the same.
use super::*;

/// One kind of file. `At` is all that has to be remembered to go on from a place.
pub(super) trait Row {
    type At: Copy;
    /// The next packet of a track that is wanted; without `out` only what it is. `at` moves behind it.
    fn step(&mut self, w: &mut Input<impl Source>, at: &mut Self::At, out: Option<&mut Vec<u8>>)
        -> Res<Option<Packet>>;
    /// A place that is not later than this time, found without reading what lies between
    fn before(&mut self, _: &mut Input<impl Source>, _: i64) -> Option<Self::At> {
        None
    }
}
pub(super) struct Reader<R: Row> {
    row: R,
    start: R::At,
    now: R::At,
    keys: Vec<(i64, R::At)>,
}
impl<R: Row> Reader<R> {
    pub fn new(row: R, start: R::At) -> Self {
        Self { row, start, now: start, keys: Vec::new() }
    }
    fn key(&mut self, pts: i64, at: R::At) -> Res<()> {
        if self.keys.len() < 1024 && self.keys.last().is_none_or(|k| pts - k.0 >= 2_000_000) {
            self.keys.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.keys.push((pts, at));
        }
        Ok(())
    }
    pub fn next(&mut self, w: &mut Input<impl Source>, info: &Info, out: &mut Vec<u8>) -> Res<Option<Packet>> {
        let here = self.now;
        let p = self.row.step(w, &mut self.now, Some(out))?;
        if let Some(p) = p.filter(|p| p.key && info.leads(w.want, p.track)) {
            self.key(p.pts, here)?;
        }
        Ok(p)
    }
    pub fn seek(&mut self, w: &mut Input<impl Source>, info: &Info, to: i64) -> Res<i64> {
        let known = self.keys.iter().rev().find(|k| k.0 <= to).copied().unwrap_or((0, self.start));
        // two seconds before it, or as much earlier as it needs until a whole picture lies between
        for back in [2, 10, 60] {
            let goal = to - back * 1_000_000;
            let Some(at) = Some(goal).filter(|g| *g > known.0).and_then(|g| self.row.before(w, g)) else { break };
            if let Some(key) = self.scan(w, info, at, to)? {
                return Ok(key);
            }
        }
        if let Some(key) = self.scan(w, info, known.1, to)? {
            return Ok(key);
        }
        self.now = self.start;
        Ok(0)
    }
    /// Goes on at the last whole picture between this place and the time, or at the last packet of sound.
    fn scan(&mut self, w: &mut Input<impl Source>, info: &Info, from: R::At, to: i64) -> Res<Option<i64>> {
        let (mut at, mut best) = (from, None);
        loop {
            let here = at;
            // where the file is torn it ends
            let p = match self.row.step(w, &mut at, None) {
                Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                Err(_) | Ok(None) => break,
                Ok(Some(p)) => p,
            };
            if info.leads(w.want, p.track) {
                if p.pts > to {
                    break;
                }
                if p.key {
                    best = Some((p.pts, here));
                }
            }
        }
        self.now = best.map_or(self.now, |b| b.1);
        Ok(best.map(|b| b.0))
    }
}
