// SPDX-License-Identifier: MIT
//! MP4, FLAC, Ogg and Matroska from outside: files built here with every kind of table and page, walked, jumped through and damaged.
mod flac;
mod mka;
mod mp4;
mod ogg;

use ft_base::{Res, Rng, Source};
use ft_media::{at_place, open, probe, Demux, Info, Packet, Place, Stream};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::Arc;

/// Notes the largest piece of memory that a test asks for.
struct Watch;
thread_local!(static LARGEST: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        _ = LARGEST.try_with(|c| c.set(c.get().max(l.size())));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        _ = LARGEST.try_with(|c| c.set(c.get().max(size)));
        unsafe { System.realloc(p, l, size) }
    }
}
#[global_allocator]
static WATCH: Watch = Watch;

/// A file that counts how often and how much is read. Whoever reads without end is stopped.
#[derive(Clone)]
struct File {
    data: Arc<Vec<u8>>,
    reads: Arc<AtomicU64>,
    bytes: Arc<AtomicU64>,
}
impl File {
    fn new(data: &Arc<Vec<u8>>) -> Self {
        File { data: data.clone(), reads: Default::default(), bytes: Default::default() }
    }
    /// What was read since the last question
    fn spent(&self) -> (u64, u64) {
        (self.reads.swap(0, Relaxed), self.bytes.swap(0, Relaxed))
    }
}
impl Source for File {
    fn len(&self) -> u64 {
        self.data.len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = self.data.read_at(at, buf)?;
        assert!(self.reads.fetch_add(1, Relaxed) < 100_000, "reads without end");
        self.bytes.fetch_add(n as u64, Relaxed);
        Ok(n)
    }
}

fn start(data: &[u8]) -> Box<dyn Demux> {
    open(Box::new(Arc::new(data.to_vec())), "").unwrap()
}
fn info(data: &[u8]) -> Info {
    probe(&mut Arc::new(data.to_vec()), "").unwrap()
}
/// What lies at a place, with reads of odd sizes.
fn contents(data: &[u8], place: Place) -> Vec<u8> {
    let mut s = at_place(Box::new(Arc::new(data.to_vec())), place).unwrap();
    let mut all = vec![0; s.len() as usize];
    for (i, part) in all.chunks_mut(777).enumerate() {
        s.read_full(i as u64 * 777, part).unwrap();
    }
    all
}

type Walk = Vec<(Packet, Vec<u8>)>;
fn walk(d: &mut dyn Demux) -> Walk {
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let mut all = Vec::new();
    while let Some(p) = d.next(&mut buf).unwrap() {
        assert!(p.frames <= d.stream().packet_frames);
        all.push((p, buf[..p.len].to_vec()));
    }
    all
}
/// Walks through, then jumps around: from every place on, the packets have to be the same. The decoder gets `warm` frames
/// before the target, and nothing in front of it is meant to be heard.
fn check(data: &[u8], warm: u64) -> (Stream, Walk) {
    let mut d = start(data);
    let s = d.stream().clone();
    let all = walk(&mut *d);
    assert!(!all.is_empty());
    let whole = all.last().map(|(p, _)| p.at + p.frames as u64).unwrap();
    let end = s.frames.map_or(whole, |n| whole.min(s.start as u64 + n));
    let mut buf = vec![0; s.packet_bytes as usize];
    let mut rng = Rng::new(end as u32);
    for i in 0..60 {
        let to = match i {
            0 => 0,
            1 => end - 1,
            2 => s.start as u64,
            _ => rng.below(end as u32) as u64,
        };
        let from = d.seek(to).unwrap();
        assert!(from <= to && (from == 0 || from + warm <= to), "{from} for {to}");
        let mut at = all.iter().position(|(p, _)| p.at == from && p.frames > 0 || p.at >= from).unwrap();
        for k in 0..12 {
            let Some(p) = d.next(&mut buf).unwrap() else {
                assert_eq!(at, all.len());
                break;
            };
            while k == 0 && all[at].0.frames == 0 && all[at].1 != buf[..p.len] {
                at += 1;
            }
            let (q, b) = &all[at];
            assert_eq!((p.at, p.frames, p.len), (q.at, q.frames, q.len), "{k} after {to}");
            assert!(buf[..p.len] == b[..]);
            assert_eq!(p.warm_up, q.warm_up || p.at + p.frames as u64 <= to, "{p:?} for {to}");
            at += 1;
        }
    }
    assert!(d.seek(u64::MAX).unwrap() <= whole);
    assert_eq!(d.next(&mut buf).unwrap(), None);
    (s, all)
}

/// Damages files in all ways that come to mind and plays them. Nothing may break, run on forever or ask for much memory.
fn torture(files: &[Vec<u8>], rounds: u32, seed: u32) {
    let mut rng = Rng::new(seed);
    let mut opened = 0;
    for round in 0..rounds {
        let mut data = files[rng.below(files.len() as u32) as usize].clone();
        let state = rng.state();
        let len = data.len() as u32;
        for _ in 0..1 + rng.below(5) {
            // Mostly near the ends, where the tables are
            let at = match rng.below(4) {
                0 => rng.below(len),
                1 => rng.below(len.min(200)),
                2 => rng.below(len.min(3000)),
                _ => len - 1 - rng.below(len.min(3000)),
            } as usize;
            match rng.below(8) {
                0 => data[at] ^= 1 << rng.below(8),
                1 => data[at] = rng.next() as u8,
                2 => data[at] = 0xFF,
                3 => data[at] = 0,
                4 => data[at..].iter_mut().take(4).for_each(|b| *b = 0xFF),
                5 => {
                    let n = rng.below(300) as usize;
                    data[at..].iter_mut().take(n).for_each(|b| *b = rng.next() as u8);
                }
                6 => {
                    let (from, n) = (rng.below(len) as usize, rng.below(200) as usize);
                    let piece: Vec<u8> = data[from..].iter().take(n).copied().collect();
                    data.splice(at..at, piece);
                    data.truncate(len as usize);
                }
                _ if rng.below(4) == 0 && at > 1 => {
                    data.truncate(at);
                    data.resize(len as usize, 0);
                }
                _ => data[at] = data[at].wrapping_add(1),
            }
        }
        if rng.below(6) == 0 {
            data.truncate(rng.below(len) as usize);
        }
        let file = File::new(&Arc::new(data));
        LARGEST.set(0);
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| ordeal(&file, &mut rng)));
        let most = LARGEST.get();
        assert!(run.is_ok(), "round {round}, state {state:#x}");
        assert!(most <= 2 << 20, "{most} bytes in round {round}, state {state:#x}");
        opened += run.unwrap_or(false) as u32;
    }
    // Otherwise this would be a test of nothing but refusing.
    assert!(opened > rounds / 2, "only {opened} of {rounds} could be opened");
}
/// False if the file is not even opened.
fn ordeal(file: &File, rng: &mut Rng) -> bool {
    if let Ok(i) = probe(&mut file.clone(), "") {
        for place in [i.cover, i.lyrics] {
            let mut b = [0; 500];
            if let Ok(mut s) = at_place(Box::new(file.clone()), place) {
                let at = rng.below(s.len().min(1 << 31) as u32 + 1) as u64;
                _ = s.read_at(at, &mut b);
            }
        }
    }
    assert!(file.spent().0 < 3000);
    let Ok(mut d) = open(Box::new(file.clone()), "") else { return false };
    let s = d.stream().clone();
    let mut buf = vec![0; s.packet_bytes as usize];
    for _ in 0..3 {
        for _ in 0..rng.below(20) {
            match d.next(&mut buf) {
                Ok(Some(p)) => assert!(p.len <= buf.len() && p.frames <= s.packet_frames),
                _ => break,
            }
        }
        assert!(file.spent().0 < 3000);
        let to = if rng.below(8) == 0 {
            u64::MAX >> rng.below(40)
        } else {
            rng.below(s.length().min(1 << 31) as u32 + 1) as u64
        };
        if let Ok(at) = d.seek(to) {
            assert!(at <= to);
        }
        assert!(file.spent().0 < 3000);
    }
    // To the end: positions never run back, but the streams of a chain may overlap.
    let mut last = 0;
    for _ in 0..100_000 {
        match d.next(&mut buf) {
            Ok(Some(p)) if !p.warm_up => {
                assert!(p.at + p.frames as u64 >= last, "{p:?} after {last}");
                last = p.at;
            }
            Ok(Some(_)) => {}
            _ => return true,
        }
    }
    panic!("no end");
}

/// Zeros from a tenth of the file on, as a copy leaves that was broken off, with a little sound at the end. No step reads much
/// of them: whoever reads hears nothing else meanwhile, not even that another song is wanted.
fn hole(mut data: Vec<u8>) {
    let len = data.len();
    assert!(len > 12 << 20, "{len}");
    data[len / 10..len / 10 * 9].fill(0);
    let file = File::new(&Arc::new(data));
    let near = |what: &str| {
        let bytes = file.spent().1;
        assert!(bytes < 8 << 20, "{} KB for {what}", bytes >> 10);
    };
    let mut d = open(Box::new(file.clone()), "").unwrap();
    near("opening");
    let mut buf = vec![0; d.stream().packet_bytes as usize];
    let len = d.stream().length();
    while d.next(&mut buf).unwrap().is_some() {
        near("a packet");
    }
    near("the end");
    for i in 0..40 {
        d.seek(len * i / 40).unwrap();
        near("a jump");
        for _ in 0..3 {
            _ = d.next(&mut buf);
            near("a packet behind a jump");
        }
    }
}
#[test]
fn holes() {
    let mp3 = |sizes: &[(u8, usize)]| -> Vec<u8> {
        let one: Vec<_> =
            sizes.iter().flat_map(|&(b, n)| [&[0xFF, 0xFB, b, 0][..], &vec![0x55; n - 4]].concat()).collect();
        one.repeat((14 << 20) / one.len())
    };
    hole(mp3(&[(0x90, 417)]));
    hole(mp3(&[(0x90, 417), (0xB0, 626), (0xE0, 1044)]));
    let adts = |n: usize| {
        [&[0xFF, 0xF1, 0x50, 0x80, (n >> 3) as u8, (n << 5) as u8 | 0x1F, 0xFC], &vec![0x55; n - 7][..]].concat()
    };
    hole([adts(300), adts(411), adts(377)].concat().repeat(14_000));
    hole(flac::long());
}

fn all_files() -> Vec<Vec<u8>> {
    [mp4::files(), flac::files(), ogg::files(), mka::files()].concat()
}
#[test]
fn damage() {
    torture(&all_files(), 4000, 1);
}
#[test]
#[ignore = "minutes"]
fn long_damage() {
    let files = all_files();
    std::thread::scope(|s| {
        for seed in 0..4 {
            let files = &files;
            s.spawn(move || torture(files, 50_000, 100 + 2 * seed));
        }
    });
}

/// The clips of tools/clips/make.py say what they are in their manifest.
#[test]
#[ignore = "needs ~/ctr/clips"]
fn long_clips() {
    let folder = format!("{}/ctr/clips", std::env::var("HOME").unwrap());
    if !std::path::Path::new(&folder).join("manifest.json").is_file() {
        std::eprintln!("skipped: missing synthetic clips in {folder}");
        return;
    }
    let manifest = std::fs::read_to_string(format!("{folder}/manifest.json")).unwrap();
    let mut n = 0;
    for part in manifest.split("\"path\": \"").skip(1) {
        let word = |name: &str| {
            let rest = &part[part.find(&format!("\"{name}\": "))? + name.len() + 4..];
            Some(rest[..rest.find('\n')?].trim_end_matches(',').trim_matches('"').to_string())
        };
        let name = &part[..part.find('"').unwrap()];
        let warm = match name.rsplit('.').next().unwrap() {
            "m4a" if name.starts_with("alac") => 0,
            "m4a" if name.starts_with("he") => {
                if ft_media::EXTENDED_AUDIO {
                    22050
                } else {
                    11025
                }
            }
            "m4a" => 1024,
            "opus" => 3840,
            "ogg" => 1,
            "flac" => 0,
            _ => continue,
        };
        let data = std::fs::read(format!("{folder}/{name}")).unwrap();
        let (s, all) = check(&data, warm);
        let last = &all.last().unwrap().0;
        let number = |name| word(name).unwrap().parse::<u64>().unwrap();
        let (start, frames) = (number("start"), number("frames"));
        let core = !ft_media::EXTENDED_AUDIO && matches!(name, "he.m4a" | "hev2.m4a");
        let (start, frames, rate, channels) = if core {
            (start / 2 - 481, frames / 2, number("rate") / 2, if name == "hev2.m4a" { 1 } else { 2 })
        } else {
            (start, frames, number("rate"), number("channels"))
        };
        assert_eq!((s.rate as u64, s.channels as u64), (rate, channels), "{name}");
        if name == "frag.m4a" {
            // Its writer says nothing about the beginning and the end.
            assert_eq!((s.start, s.frames), (0, None));
            assert_eq!(s.guess, last.at + last.frames as u64);
        } else {
            assert_eq!((s.start as u64, s.frames), (start, Some(frames)), "{name}");
        }
        assert!(last.at + last.frames as u64 >= start + frames, "{name}");
        let i = info(&data);
        assert_eq!(i.ms as u64, s.length() * 1000 / s.rate as u64);
        for (tag, is) in [("title", &i.title), ("artist", &i.artist), ("album", &i.album)] {
            assert_eq!(&word(tag).unwrap_or_default(), is, "{name}");
        }
        n += 1;
    }
    assert!(n > 40, "{n} clips");
}

#[test]
#[ignore = "needs codec/samples.sh and tools/clips"]
fn edition_samples() {
    use ft_media::Codec::*;
    let root = std::path::PathBuf::from(std::env::var_os("HOME").unwrap()).join("ctr");
    for (file, codec) in [
        ("codec/samples/als_00_2ch48k16b.mp4", Als),
        ("codec/samples/er_ad6000np_44_ep0.mp4", Aac),
        ("codec/samples/er_eld1001np_44_ep0.mp4", Aac),
        ("codec/samples/Title_Call.xma", Xma2),
        ("clips/mka/eac3.mka", Eac3),
    ] {
        let bytes = Arc::new(std::fs::read(root.join(file)).unwrap());
        let result = open(Box::new(bytes), file);
        if ft_media::ALL_CODECS {
            assert_eq!(result.unwrap_or_else(|e| panic!("{file}: {e}")).stream().codec, codec, "{file}");
        } else {
            assert!(matches!(result, Err(ft_base::Error::Unsupported(_))), "{file}: {:?}", result.err());
        }
    }
}

/// The player's PNG with a correctly sized text chunk, large enough to span pages.
fn cover_png(extra: usize) -> Vec<u8> {
    let png = include_bytes!("../../../../app/icon-24.png");
    let mut payload = b"tEXtNote\0".to_vec();
    payload.resize(payload.len() + extra, b'a');
    let mut img = png[..33].to_vec();
    img.extend(((payload.len() - 4) as u32).to_be_bytes());
    img.extend(&payload);
    img.extend(ft_base::crc32(0, &payload).to_be_bytes());
    img.extend(&png[33..]);
    img
}
