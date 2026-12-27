// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use ft_base::sync::{fifo, Rx, Tx};
use ft_view::model::{Say, Voice};
use tape::{Reader, Reel};
use work::{Bench, Go, Job, Watch, Work};

struct Feed {
    n: Note,
    r: Option<Reader>,
    reel: Reel,
    part: Vec<i16>,
    tx: Tx<Res<Arc<Voice>>>,
}
impl Feed {
    fn step_on(&mut self, b: &Bench) -> Res<Go> {
        if self.tx.is_full() {
            return Ok(Go::Wait(50));
        }
        let Some(card) = b.reading() else { return Ok(Go::Wait(50)) };
        let Some(r) = &mut self.r else {
            self.r = Some(Reader::open(card, &self.n)?);
            return Ok(Go::On);
        };
        let rate = r.layout.rate;
        // A short first piece to start quickly, then six seconds in front of the head.
        let part = if self.reel.done == self.part.len() { rate as usize / 2 } else { rate as usize * 6 };
        if self.part.is_empty() {
            self.part
                .try_reserve_exact(part.min(self.reel.cut.frames() - self.reel.done))
                .map_err(|_| Error::NoMemory)?;
        }
        let count = 1010.min(part - self.part.len());
        self.reel.pull(r, &mut self.part, count)?;
        let done = self.reel.done == self.reel.cut.frames();
        if done || self.part.len() == part {
            let samples = core::mem::take(&mut self.part);
            let _ = self.tx.put(Ok(Arc::new(Voice { rate, samples })));
        }
        Ok(if done { Go::Over } else { Go::On })
    }
}
impl Job for Feed {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        match self.step_on(b) {
            Ok(g) => g,
            Err(e) => {
                let _ = self.tx.put(Err(e));
                Go::Over
            }
        }
    }
}
pub(super) struct Player {
    rx: Rx<Res<Arc<Voice>>>,
    work: Watch,
    cut: Cut,
    rate: usize,
    sent: usize,
    base: usize,
    join: usize,
}
impl Player {
    pub fn start(n: &Note, file: &File, cut: Cut, out: &mut Vec<Intent>) -> Self {
        let (tx, rx) = fifo(2);
        let work =
            Work::new(Feed { n: n.clone(), r: None, reel: Reel::new(cut, file.strip.peak), part: Vec::new(), tx });
        let watch = work.send(out);
        Self { rx, work: watch, cut, rate: file.layout.rate as usize, sent: 0, base: 0, join: 0 }
    }
    pub fn tick(&mut self, m: &Moment, out: &mut Vec<Intent>, at: &mut usize) -> Res<bool> {
        let mut heard = self.base;
        if self.sent > self.base {
            if let Some(ms) = m.model.said() {
                heard += (ms as u64 * self.rate as u64 / 1000) as usize;
                *at = self.cut.position(heard);
            } else {
                self.base = self.sent;
                heard = self.base;
                *at = self.cut.position(heard);
                if self.sent == self.cut.frames() {
                    return Ok(false);
                }
            }
        }
        if self.sent < self.cut.frames() && heard >= self.join {
            if let Some(v) = self.rx.take() {
                let v = v?;
                let first = self.base == self.sent;
                self.join = self.sent;
                self.sent += v.samples.len();
                out.push(if first {
                    Intent::Say(Some(Say { voice: v, from_ms: 0, speed: 1., alone: true }))
                } else {
                    Intent::SayMore(v)
                });
            } else if self.work.is_over() && self.rx.is_empty() {
                return Err(Error::Short);
            }
        }
        Ok(true)
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.work.stop()
    }
}
