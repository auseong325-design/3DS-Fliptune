// SPDX-License-Identifier: GPL-3.0-only
//! Good songs on a card that says no now and then. What cannot be read for a moment is no fault of the song: the answer is
//! `Error::Io`, and asking again gives the same packets as if nothing had been.
use crate::song::Case;
use ft_base::{Error, Res, Rng, Source};
use ft_media::{open, probe, Demux, Packet};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// The reads that fail: one by its number, or about one in so many
#[derive(Default)]
struct Mood {
    reads: AtomicU64,
    fails: AtomicU64,
    one_in: AtomicU64,
}
struct Card(Arc<Vec<u8>>, Arc<Mood>);
impl Source for Card {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = self.1.reads.fetch_add(1, Relaxed);
        let one_in = self.1.one_in.load(Relaxed);
        if n == self.1.fails.load(Relaxed) || one_in > 0 && Rng::new(n as u32 ^ 0x5A5A).below(one_in as u32) == 0 {
            return Err(Error::Io(-1));
        }
        self.0.read_at(at, buf)
    }
}
type Heard = Vec<(Packet, u32)>;
/// `tries`: so often in a row the card may say no.
fn some(d: &mut dyn Demux, tries: u32) -> Result<Heard, String> {
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let (mut all, mut no) = (Heard::new(), 0);
    while all.len() < 300 {
        match d.next(&mut buf) {
            Ok(Some(p)) => {
                all.push((p, crate::harm::sum(&buf[..p.len])));
                no = 0;
            }
            Ok(None) => break,
            Err(Error::Io(_)) if no < tries => no += 1,
            Err(e) => return Err(format!("packet {}: {e}", all.len())),
        }
    }
    Ok(all)
}
/// All that is wrong with one song
pub fn run(c: &Case) -> Vec<String> {
    let mut wrong = vec![];
    let mood = Arc::new(Mood::default());
    mood.fails.store(u64::MAX, Relaxed);
    let card = || Box::new(Card(c.data.clone(), mood.clone()));
    let count = || mood.reads.swap(0, Relaxed);
    let info = probe(&mut *card(), &c.name);
    for k in 0..count().min(400) {
        mood.fails.store(k, Relaxed);
        let i = probe(&mut *card(), &c.name);
        if i != info && !matches!(i, Err(Error::Io(_))) {
            let what = i.map_or_else(|e| e.to_string(), |i| format!("{} ms, \"{}\"", i.ms, i.title));
            wrong.push(format!("probe takes a lost read {k} for {what}"));
            break;
        }
        count();
    }
    mood.fails.store(u64::MAX, Relaxed);
    count();
    let Ok(mut good) = open(card(), &c.name) else { return wrong };
    for k in 0..count().min(400) {
        mood.fails.store(k, Relaxed);
        match open(card(), &c.name) {
            Ok(d) if d.stream() == good.stream() => {}
            Err(Error::Io(_)) => {}
            r => {
                wrong.push(format!("open takes a lost read {k} for {:?}", r.map(|d| d.stream().length())));
                break;
            }
        }
        count();
    }
    mood.fails.store(u64::MAX, Relaxed);
    let Ok(mut d) = open(card(), &c.name) else { return wrong };
    let len = good.stream().length();
    for (i, to) in [None, Some(len / 2), Some(len / 7), Some(len * 9 / 10), Some(0)].into_iter().enumerate() {
        mood.one_in.store(0, Relaxed);
        let want = to.map_or(Ok(0), |to| good.seek(to)).map(|at| (at, some(&mut *good, 0)));
        // a search begins again after every no: it needs some luck in a row
        mood.one_in.store(8, Relaxed);
        let mut got = to.map_or(Ok(0), |to| d.seek(to));
        for _ in 0..1000 {
            if !matches!(got, Err(Error::Io(_))) {
                break;
            }
            got = to.map_or(Ok(0), |to| d.seek(to));
        }
        mood.one_in.store(3, Relaxed);
        let got = got.map(|at| (at, some(&mut *d, 100)));
        if want != got {
            let (w, g) = (format!("{want:?}"), format!("{got:?}"));
            let from = w.bytes().zip(g.bytes()).take_while(|(a, b)| a == b).count().saturating_sub(60);
            let cut = |s: &str| s.get(from..s.len().min(from + 160)).unwrap_or("").to_owned();
            wrong.push(format!("jump {i}, wanted: {}\n      got: {}", cut(&w), cut(&g)));
            break;
        }
    }
    wrong
}
