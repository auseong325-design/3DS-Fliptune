// SPDX-License-Identifier: MIT
//! Jumps to every whole picture of a film and compares what comes with what comes when it is read from its beginning.
//! Says how much of the file one jump has read at most.
use ft_base::{Res, Source};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
static READ: AtomicU64 = AtomicU64::new(0);
struct Bytes(std::sync::Arc<Vec<u8>>);
impl Source for Bytes {
    fn len(&self) -> u64 {
        Source::len(&self.0)
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        READ.fetch_add(buf.len() as u64, Relaxed);
        self.0.read_at(at, buf)
    }
}
fn main() {
    let name = std::env::args().nth(1).unwrap();
    let mut f = ft_video::Film::open(Bytes(std::fs::read(&name).unwrap().into()), &name).unwrap();
    let (mut b, mut keys) = (Vec::new(), Vec::new());
    while let Some(p) = f.packet(&mut b).unwrap() {
        if p.track == 0 && p.key {
            keys.push((p.pts, b.clone()));
        }
    }
    // and the sound that belongs to them, as far as every packet of it is known
    f.seek(0).unwrap();
    let mut sounds = Vec::new();
    while let Some(p) = f.packet(&mut b).unwrap() {
        if p.track == 1 && p.duration > 0 {
            sounds.push((p.pts, p.duration));
        }
    }
    let exact = [&b"ftyp"[..], b"moov"].contains(&&std::fs::read(&name).unwrap()[4..8]);
    let mut most = 0;
    for (k, (key, bytes)) in keys.iter().enumerate().rev() {
        READ.store(0, Relaxed);
        assert_eq!(f.seek(key + 1000).unwrap(), *key, "{name}: {k}");
        most = most.max(READ.load(Relaxed));
        let (mut seen, mut heard) = (false, None);
        while let Some(p) = f.packet(&mut b).unwrap() {
            if p.track == 0 && !seen {
                assert!(p.key && p.pts == *key && b == *bytes, "{name}: {k} {} {key}", p.pts);
                seen = true;
            }
            if p.track == 1 && heard.is_none() {
                heard = Some(p.pts - key);
            }
            if seen && heard.is_some() {
                break;
            }
        }
        let of = sounds.iter().find(|s| s.0 + s.1 > *key).map(|s| s.0 - key);
        assert!(!exact || heard == of, "{name}: {k} {heard:?} {of:?}");
        // any place between two of them leads to the first
        let next = keys.get(k + 1).map_or(key + 5000, |n| n.0);
        assert_eq!(f.seek((key + next) / 2).unwrap(), *key, "{name}: {k} between");
        assert!(seen && heard.is_none_or(|h| h.abs() < 1_500_000), "{name}: {k} {heard:?}");
    }
    println!("{name} {} {most}", keys.len());
}
