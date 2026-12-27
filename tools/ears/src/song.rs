// SPDX-License-Identifier: GPL-3.0-only
//! A song from its first frame to its last by the shortest way: packets, decoder, and what the file says of its two ends.
use crate::Song;
use ft_base::{Error, Res, Source};
use ft_engine::{Decoder, Decoders, Opener, Track, Wake};
use ft_media::{Demux, Stream};
use std::collections::{hash_map::DefaultHasher, HashMap};
use std::fs::File;
use std::hash::Hasher;
use std::os::unix::fs::FileExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// What was asked of the card: calls and bytes
#[derive(Default)]
pub struct Reads(AtomicU64, AtomicU64);
impl Reads {
    pub fn take(&self) -> (u64, u64) {
        (self.0.swap(0, Relaxed), self.1.swap(0, Relaxed))
    }
}
pub struct OnDisk {
    file: File,
    len: u64,
    reads: Arc<Reads>,
}
impl Source for OnDisk {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        self.reads.0.fetch_add(1, Relaxed);
        self.reads.1.fetch_add(buf.len() as u64, Relaxed);
        self.file.read_at(buf, at).map_err(|_| Error::Io(-1))
    }
}
pub fn open_file(path: &PathBuf, reads: &Arc<Reads>) -> Res<OnDisk> {
    let file = File::open(path).map_err(|_| Error::Missing)?;
    let len = file.metadata().map_err(|_| Error::Io(-1))?.len();
    Ok(OnDisk { file, len, reads: reads.clone() })
}
pub fn open(path: &PathBuf, reads: &Arc<Reads>) -> Res<Box<dyn Demux>> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    ft_media::open(Box::new(open_file(path, reads)?), &name)
}

pub struct Linear {
    pub s: Stream,
    pub reads: Arc<Reads>,
    pub demux: Box<dyn Demux>,
    dec: Box<dyn Decoder>,
    packet: Vec<u8>,
    pcm: Vec<[i32; 2]>,
    piece: Vec<[i32; 2]>,
    /// Decoded position of the next frame that is wanted, and of the end
    at: u64,
    end: u64,
    pub bad: u32,
    /// Frames that were in no packet
    pub holes: u64,
    /// The first few errors
    pub said: Vec<String>,
    /// Every packet that went by, by its contents: decoded position, or `None` if there are several like it
    pub known: HashMap<u64, Option<u64>>,
    /// The last one
    pub last: (u64, u64),
}
/// The engine drains one packet before feeding another. Keep all its pieces together for the comparison.
fn unpack(dec: &mut dyn Decoder, packet: &[u8], pcm: &mut [[i32; 2]], piece: &mut [[i32; 2]]) -> Res<usize> {
    let mut n = dec.decode(packet, pcm)?;
    if piece.is_empty() || n == 0 {
        return Ok(n);
    }
    loop {
        let more = dec.more(piece)?;
        if more == 0 {
            return Ok(n);
        }
        let end = n.checked_add(more).ok_or(Error::TooBig)?;
        pcm.get_mut(n..end).ok_or(Error::TooBig)?.copy_from_slice(piece.get(..more).ok_or(Error::TooBig)?);
        n = end;
    }
}

impl Linear {
    pub fn new(song: &Song) -> Res<Self> {
        let reads = Arc::default();
        let demux = open(&song.path, &reads)?;
        let s = demux.stream().clone();
        let dec = ft_codec::Libs.make(&s)?;
        Ok(Linear {
            packet: vec![0; s.packet_bytes as usize],
            piece: vec![[0; 2]; dec.piece().unwrap_or(0) as usize],
            pcm: vec![[0; 2]; s.packet_frames as usize],
            at: s.start as u64,
            end: s.frames.map_or(u64::MAX, |n| s.start as u64 + n),
            s,
            reads,
            demux,
            dec,
            bad: 0,
            holes: 0,
            said: Vec::new(),
            known: HashMap::new(),
            last: (0, 0),
        })
    }
    /// The next one begins at song position `to`.
    pub fn jump(&mut self, to: u64) -> Res<u64> {
        self.at = self.s.start as u64 + to;
        let from = self.demux.seek(self.at);
        self.dec.flush();
        from
    }
    pub fn rate(&self) -> u32 {
        self.dec.rate()
    }
    /// Puts the next frames behind those in `out`. False at the end.
    pub fn next(&mut self, out: &mut Vec<[i32; 2]>) -> bool {
        while self.at < self.end {
            let p = match self.demux.next(&mut self.packet) {
                Ok(Some(p)) => p,
                Ok(None) => return false,
                Err(e) => {
                    self.said.push(format!("reading ends: {e}"));
                    return false;
                }
            };
            let mut hash = DefaultHasher::new();
            hash.write(&self.packet[..p.len]);
            self.last = (hash.finish(), p.at);
            self.known.entry(self.last.0).and_modify(|at| *at = at.filter(|at| *at == p.at)).or_insert(Some(p.at));
            let n = unpack(&mut *self.dec, &self.packet[..p.len], &mut self.pcm, &mut self.piece).unwrap_or_else(|e| {
                if self.said.len() < 4 {
                    self.said.push(format!("packet at {} ({} bytes): {e}", p.at, p.len));
                }
                self.bad += 1;
                let lost = self.pcm.len().min(p.frames as usize);
                self.pcm[..lost].fill([0; 2]);
                lost
            });
            if p.frames != 0 && n != p.frames as usize && self.said.len() < 4 {
                self.said.push(format!("packet at {}: {n} frames instead of {}", p.at, p.frames));
            }
            if p.warm_up {
                continue;
            }
            if p.at > self.at {
                self.holes += p.at - self.at;
                let hole = (p.at.min(self.end) - self.at).min(self.s.rate as u64);
                out.resize(out.len() + hole as usize, [0; 2]);
                self.at = p.at;
            }
            let from = (self.at - p.at).min(n as u64);
            let to = self.end.saturating_sub(p.at).min(n as u64);
            if from < to {
                out.extend_from_slice(&self.pcm[from as usize..to as usize]);
                self.at = p.at + to;
                return true;
            }
        }
        false
    }
}

/// Tracks of the engine are numbers of `songs`.
pub struct Card(pub Vec<PathBuf>, pub Arc<Reads>);
impl Opener for Card {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        open(&self.0[t.id as usize], &self.1)
    }
}
pub fn track(id: usize) -> Track {
    Track { id: id as u32, path: id.to_string().into(), part: None, gain: 1.0, measure: false }
}
pub struct Nobody;
impl Wake for Nobody {
    fn feeder(&self) {}
    fn cook(&self) {}
    fn main(&self) {}
}
pub fn db(energy: f64, values: u64) -> f64 {
    if energy == 0.0 {
        -999.0
    } else {
        10.0 * (energy / values as f64).log10()
    }
}

#[test]
fn a_packet_can_hold_several_blocks() {
    struct Blocks(i32);
    impl Decoder for Blocks {
        fn decode(&mut self, _: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
            assert_eq!(self.0, 0);
            self.0 = 3;
            self.more(out)
        }
        fn piece(&self) -> Option<u32> {
            Some(2)
        }
        fn more(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
            if self.0 == 0 {
                return Ok(0);
            }
            out[..2].fill([self.0; 2]);
            self.0 -= 1;
            Ok(2)
        }
        fn rate(&self) -> u32 {
            8000
        }
        fn flush(&mut self) {
            self.0 = 0;
        }
    }
    let mut dec = Blocks(0);
    for _ in 0..2 {
        let mut pcm = [[0; 2]; 6];
        assert_eq!(unpack(&mut dec, &[1], &mut pcm, &mut [[0; 2]; 2]), Ok(6));
        assert_eq!(pcm.map(|p| p[0]), [3, 3, 2, 2, 1, 1]);
    }
}
