// SPDX-License-Identifier: MIT
//! For the tests: files made in memory, a source that counts, and a watch on memory.
use crate::{open, Demux, Packet};
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};
use ft_base::{Res, Rng, Source};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local!(static LARGEST: Cell<usize> = const { Cell::new(0) });
struct Watch;
#[global_allocator]
static WATCH: Watch = Watch;
// SAFETY: passes everything on to the system and only takes a note.
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = LARGEST.try_with(|c| c.set(c.get().max(l.size())));
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}
/// The largest piece of memory this thread asked for since the last question.
pub fn largest() -> usize {
    LARGEST.with(|c| c.replace(0))
}

/// Counts reads and bytes.
#[derive(Clone, Default)]
pub struct Counted {
    pub data: Arc<Vec<u8>>,
    reads: Arc<AtomicU64>,
    bytes: Arc<AtomicU64>,
}
impl Counted {
    pub fn new(data: Vec<u8>) -> Self {
        Counted { data: Arc::new(data), ..Self::default() }
    }
    /// Reads and bytes since the last question
    pub fn cost(&self) -> (u64, u64) {
        (self.reads.swap(0, Relaxed), self.bytes.swap(0, Relaxed))
    }
    pub fn open(&self) -> Res<Box<dyn Demux>> {
        open(Box::new(self.clone()), "")
    }
}
impl Source for Counted {
    fn len(&self) -> u64 {
        self.data.len() as _
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = (&self.data[..]).read_at(at, buf)?;
        let reads = self.reads.fetch_add(1, Relaxed);
        self.bytes.fetch_add(n as u64, Relaxed);
        assert!(reads < 1_000_000, "reads without end");
        Ok(n)
    }
}

/// All packets from here to the end
pub fn walk(m: &mut dyn Demux) -> Vec<(Packet, Vec<u8>)> {
    let mut buf = alloc::vec![0; m.stream().packet_bytes as usize];
    let mut all = Vec::new();
    while let Some(p) = m.next(&mut buf).unwrap() {
        assert!(p.frames <= m.stream().packet_frames && p.len > 0);
        all.push((p, buf[..p.len].to_vec()));
    }
    assert_eq!(m.next(&mut buf), Ok(None));
    all
}
/// Walking through and jumping to `tries` places give the same packets at the same positions. Returns the walk.
pub fn same_everywhere(file: &Counted, tries: u32) -> Vec<(Packet, Vec<u8>)> {
    let mut m = file.open().unwrap();
    let all = walk(&mut *m);
    assert!(all.iter().all(|a| !a.0.warm_up));
    assert!(all.windows(2).all(|w| w[0].0.at < w[1].0.at));
    let end = all.last().map_or(0, |l| l.0.at + l.0.frames as u64);
    let mut buf = alloc::vec![0; m.stream().packet_bytes as usize];
    let mut r = Rng::new(end as u32);
    for t in 0..tries {
        if t % 4 == 0 {
            m = file.open().unwrap();
        }
        let to = match t {
            0 => 0,
            1 => end,
            2 => end.saturating_sub(1),
            _ => r.below(end as u32 + 5000) as u64,
        };
        let at = m.seek(to).unwrap();
        assert!(at <= to);
        // the packet that holds `to`, or the next one if that is lost
        let holds = all.iter().position(|a| a.0.at + a.0.frames as u64 > to);
        let Some(mut i) = all.iter().position(|a| a.0.at >= at).filter(|_| to < end) else {
            assert_eq!((m.next(&mut buf), holds), (Ok(None), None), "{to} of {end}");
            continue;
        };
        for _ in 0..r.below(60) + 40 {
            let p = m.next(&mut buf).unwrap();
            let Some(want) = all.get(i) else {
                assert_eq!(p, None);
                break;
            };
            let p = p.unwrap();
            assert_eq!((p.at, p.frames, &buf[..p.len]), (want.0.at, want.0.frames, &want.1[..]), "jump to {to}");
            assert_eq!(p.warm_up, i < holds.unwrap(), "jump to {to}, packet {i}");
            i += 1;
        }
    }
    all
}

/// Damages these files in many ways and looks what happens. `ROUNDS=200000 cargo test -p ft-media damaged` takes longer.
pub fn damaged(files: &[Vec<u8>], name: &str, seed: u32, rounds: usize) {
    let rounds = std::env::var("ROUNDS").map_or(rounds, |n| n.parse().unwrap());
    let mut r = Rng::new(seed);
    for i in 0..rounds {
        let mut d = files[i % files.len()].clone();
        damage(&mut d, &mut r);
        survives(d, name, &mut r);
    }
}
/// A few wrong, missing or superfluous bytes, mostly near the beginning
fn damage(data: &mut Vec<u8>, r: &mut Rng) {
    for _ in 0..1 + r.below(6) {
        if data.is_empty() {
            return;
        }
        let all = data.len() as u32;
        let most = if r.below(2) == 0 { all.min(256) } else { all };
        let at = r.below(most) as usize;
        match r.below(8) {
            0 => data.truncate(at),
            1 => {
                let n = (r.below(300) as usize).min(data.len() - at);
                data.drain(at..at + n);
            }
            2 => {
                let n = r.below(300) as usize;
                let x = r.next() as u8;
                data.splice(at..at, core::iter::repeat_n(x, n));
            }
            // Tags where nobody expects them, with sizes that mean nothing. Chance alone never writes such words.
            4 => {
                const WORDS: [&[u8]; 9] = [
                    b"LYRICS200",
                    b"LYRICSEND",
                    b"LYRICSBEGIN",
                    b"TAG",
                    b"ID3\x04\0\x10\0\0",
                    b"3DI\x04\0\0\0\0",
                    b"APETAGEX\xD0\x07\0\0",
                    b"\0\0\0\0\0\0\0\0\0\0\0",
                    b"RIFF",
                ];
                for _ in 0..1 + r.below(3) {
                    let word = WORDS[r.below(WORDS.len() as u32) as usize];
                    let at = [at, data.len()][r.below(2) as usize];
                    let size = [r.next() as u8, r.below(3) as u8, 0, 0];
                    data.splice(at..at, word.iter().chain(&size[..r.below(5) as usize]).copied());
                }
            }
            3 => {
                let n = (r.below(16) as usize).min(data.len() - at);
                data[at..at + n].fill([0, 0xFF, 0x7F, 0x80][r.below(4) as usize]);
            }
            _ => data[at] = r.next() as u8,
        }
    }
}
/// Whatever is in the file: no panic, no endless loop, no large piece of memory.
fn survives(data: Vec<u8>, name: &str, r: &mut Rng) {
    let limit = (1 << 20) + data.len();
    let file = Counted::new(data);
    largest();
    if let Ok(i) = crate::probe(&mut file.clone(), name) {
        for place in [i.cover, i.lyrics] {
            if let Ok(mut s) = crate::at_place(Box::new(file.clone()), place) {
                let mut buf = [0; 700];
                let at = r.below(s.len() as u32 + 1) as u64;
                let n = s.read_at(at, &mut buf).unwrap();
                assert_eq!(n as u64, (s.len() - at).min(700));
            }
        }
    }
    if let Ok(mut m) = open(Box::new(file.clone()), name) {
        // Large lossless blocks use the encoded byte ceiling of second::stream.
        // Keep the smaller bound on the original fixtures and check actual allocations below.
        let max_bytes = match m.stream().codec {
            crate::Codec::WavPack | crate::Codec::Tta | crate::Codec::Ape => 2 << 20,
            crate::Codec::Flac => 1 << 20,
            crate::Codec::Mpc7 => 131_088,
            crate::Codec::Mpc8 => 262_144,
            // IMA and MS ADPCM unpack each byte to at most two 16-bit samples.
            crate::Codec::Pcm if m.stream().bits == 16 => 4 * 65536,
            _ => (1 << 17) - 1,
        };
        assert!((1..=max_bytes).contains(&m.stream().packet_bytes), "{name}: {:?}", m.stream());
        let mut buf = alloc::vec![0; m.stream().packet_bytes as usize];
        let mut last = None;
        for i in 0..4 + file.data.len() {
            match m.next(&mut buf) {
                Ok(Some(p)) => {
                    assert!(p.len <= buf.len() && p.frames <= m.stream().packet_frames);
                    // A zero count can prime overlap (Vorbis), or carry a partial block
                    // with the same coarse timestamp (ASF). The loop bound still checks progress.
                    // It may share the following packet's timestamp, never go backwards.
                    assert!(
                        last.is_none_or(|(at, frames)| p.at > at
                            || (p.at == at
                                && frames == 0
                                && matches!(
                                    m.stream().codec,
                                    crate::Codec::Vorbis
                                        | crate::Codec::Wma1
                                        | crate::Codec::Wma2
                                        | crate::Codec::WmaVoice
                                        | crate::Codec::WmaPro
                                        | crate::Codec::WmaLossless
                                ))),
                        "{name} {:?}: {last:?} then {p:?}",
                        m.stream().codec
                    );
                    last = Some((p.at, p.frames));
                }
                Ok(None) => break,
                Err(_) => {
                    assert!(i < 3 + file.data.len(), "errors without end");
                    break;
                }
            }
        }
        for _ in 0..3 {
            let to = r.below(200_000) as u64;
            if let Ok(at) = m.seek(to) {
                assert!(at <= to);
                if let Ok(Some(p)) = m.next(&mut buf) {
                    assert!(p.at >= at || !p.warm_up, "{} {at}", p.at);
                }
            }
        }
    }
    let most = largest();
    assert!(most <= limit, "{most} bytes at once for a file of {}", file.data.len());
}

/// A number as the sizes of ID3v2 are written
pub fn seven(n: usize) -> [u8; 4] {
    [21, 14, 7, 0].map(|s| (n >> s) as u8 & 0x7F)
}

/// MP3 frames whose contents tell their number. Everything a header can say comes in through `head`.
pub struct Row {
    /// Header with bit rate and padding 0
    pub head: [u8; 4],
    pub data: Vec<u8>,
    pub count: u32,
    /// Where each frame begins
    pub at: Vec<u32>,
    /// Rounding of frame sizes, as an encoder keeps it
    pub rest: u32,
}
impl Row {
    /// Layer 3, 44.1 kHz, stereo
    pub fn new() -> Self {
        Self::with([0xFF, 0xFB, 0, 0])
    }
    pub fn with(head: [u8; 4]) -> Self {
        Row { head, data: Vec::new(), count: 0, at: Vec::new(), rest: 0 }
    }
    /// One frame of this bit rate (as its index in the header), whose sound begins `back` bytes before it.
    pub fn frame(&mut self, rate: u8, back: u16) -> &mut Self {
        let mut h = self.head;
        h[2] |= rate << 4;
        let plain = crate::mp3::head(&h).unwrap();
        // a frame more often gets one byte more when the exact size is not whole
        let slot = if plain.frames == 384 { 4 } else { 1 };
        let exact = plain.frames / 8 * plain.kbps * 1000;
        self.rest += exact % (plain.rate * slot);
        if self.rest >= plain.rate * slot {
            self.rest -= plain.rate * slot;
            h[2] |= 2;
        }
        let len = crate::mp3::head(&h).unwrap().len as usize;
        let from = self.data.len();
        self.at.push(from as u32);
        self.data.extend_from_slice(&h);
        let low = h[1] & 8 == 0;
        let begin = if low { [back.min(255) as u8, 0] } else { [(back >> 1) as u8, (back << 7) as u8] };
        self.data.extend_from_slice(&begin);
        let number = self.count;
        self.data.extend([0, 7, 14, 21].map(|s| (number >> s) as u8 & 0x7F));
        self.data.extend((from + 10..from + len).map(|i| ((i as u32 * 7 + number * 13) & 0x7F) as u8));
        self.count += 1;
        self
    }
    /// The number of a frame made by `frame`
    pub fn number(b: &[u8]) -> u64 {
        (0..4).map(|i| (b[6 + i] as u64) << (7 * i)).sum()
    }
    /// The first frame, that says how the others are: `named` "Xing" or "Info", then what LAME adds.
    pub fn sign(&mut self, name: &[u8; 4], trim: Option<(u32, u32)>) -> Vec<u8> {
        let mut h = self.head;
        h[2] |= 9 << 4;
        let one = crate::mp3::head(&h).unwrap();
        let mut b = alloc::vec![0; one.len as usize];
        b[..4].copy_from_slice(&h);
        let low = h[1] & 8 == 0;
        let at = 4 + if low { 17 } else { 32 };
        b[at..at + 4].copy_from_slice(name);
        b[at + 7] = 15;
        let bytes = (b.len() + self.data.len()) as u32;
        b[at + 8..at + 12].copy_from_slice(&self.count.to_be_bytes());
        b[at + 12..at + 16].copy_from_slice(&bytes.to_be_bytes());
        for i in 0..100u32 {
            let off = b.len() as u32 + self.at[(self.count as u64 * i as u64 / 100) as usize];
            b[at + 16 + i as usize] = (off as u64 * 256 / bytes as u64) as u8;
        }
        if let Some((before, behind)) = trim {
            let l = at + 120;
            b[l..l + 9].copy_from_slice(b"LAME3.100");
            b[l + 21..l + 24].copy_from_slice(&(before << 12 | behind).to_be_bytes()[1..]);
        }
        b
    }
    /// Frames of changing size
    pub fn varied(count: u32, seed: u32) -> Self {
        let (mut row, mut r) = (Row::new(), Rng::new(seed));
        for _ in 0..count {
            let rate = 3 + r.below(11) as u8;
            row.frame(rate, r.below(500) as u16);
        }
        row
    }
}

/// An ADTS frame with this many bytes of data, for 44.1 kHz stereo
pub fn adts(data: usize, number: u32) -> Vec<u8> {
    let len = data + 7;
    let mut b =
        alloc::vec![0xFF, 0xF1, 0x50, 0x80 | (len >> 11) as u8, (len >> 3) as u8, (len << 5) as u8 | 0x1F, 0xFC];
    b.extend((0..data as u32).map(|i| ((i * 5 + number * 11) & 0x7F) as u8));
    b
}

/// The files of tools/clips, encoded by real encoders: what the manifest says about them, and jumps.
#[test]
#[ignore = "wants ~/ctr/clips"]
fn clips() {
    let dir = [&std::env::var("HOME").unwrap(), "/ctr/clips/"].concat();
    if !std::path::Path::new(&dir).join("manifest.json").is_file() {
        std::eprintln!("skipped: missing synthetic clips in {dir}");
        return;
    }
    let manifest = std::fs::read_to_string([&dir, "manifest.json"].concat()).unwrap();
    let mut seen = 0;
    for entry in manifest.split("\"path\": \"").skip(1) {
        let behind = |key: &str| entry.split_once(key).map_or("", |e| e.1);
        let word = |key: &str| behind(key).split('"').next().unwrap().to_string();
        let number = |key: &str| behind(key).split([',', '\n']).next().unwrap().parse::<u32>().unwrap();
        let name = entry.split('"').next().unwrap();
        if ![".mp3", ".aac", ".wav", ".aiff"].iter().any(|e| name.ends_with(e)) {
            continue;
        }
        let file = Counted::new(std::fs::read([&dir, name].concat()).unwrap());
        same_everywhere(&file, 100);
        let (frames, start) = (number("\"frames\": ") as u64, number("\"start\": "));
        let s = file.open().unwrap().stream().clone();
        assert_eq!((s.rate, s.channels as u32), (number("\"rate\": "), number("\"channels\": ")), "{name}");
        if ["bare.mp3", "adts.aac"].contains(&name) {
            // nothing is written in these
            assert_eq!((s.start, s.frames), (0, None));
            let all = frames + (start + number("\"end_padding\": ")) as u64;
            assert!(s.guess.abs_diff(all) < all / 50, "{name}: {} {all}", s.guess);
        } else {
            assert_eq!((s.start, s.frames), (start, Some(frames)), "{name}");
        }
        let i = crate::probe(&mut file.clone(), name).unwrap();
        let want = ["\"title\": \"", "\"artist\": \"", "\"album\": \""].map(word);
        assert_eq!([i.title, i.artist, i.album], want, "{name}");
        if !behind("\"cover\": {").is_empty() {
            let at = number("\"cover\": {\n        \"at\": ") as u64;
            assert_eq!((i.cover.at, i.cover.len), (at, number("\"size\": ")), "{name}");
        }
        seen += 1;
    }
    assert!(seen > 30, "{seen}");
}
