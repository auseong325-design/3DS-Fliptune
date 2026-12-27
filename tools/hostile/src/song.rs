// SPDX-License-Identifier: GPL-3.0-only
//! One song the whole way: what the scan reads of it, its cover and its words, its packets, its sound, and the song behind it.
use crate::meter::{File, Reads, Worst};
use ft_base::{Error, Res, Rng, Source, Step};
use ft_dsp::Rate;
use ft_engine::{engine, Config, Event, Opener, Track, Wake};
use ft_image::{Fit, Loader};
use ft_media::{at_place, Demux, Info};
use ft_text::lyrics::{parse, Kind};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

/// Now and then there is no memory for the decoders of FFmpeg.
pub static POOR: AtomicBool = AtomicBool::new(false);
unsafe extern "C" {
    safe fn av_max_alloc(max: usize);
}
pub type Costs = BTreeMap<&'static str, Worst>;
pub struct Case {
    pub data: Arc<Vec<u8>>,
    pub name: String,
    /// The song behind it
    pub good: Arc<Vec<u8>>,
    pub seed: u32,
    /// New 3DS: more memory for covers and packets
    pub new: bool,
}
/// How many milliseconds of it sounded; `costs` gets the worst of every step. An error names the law that was broken.
pub fn run(c: &Case, costs: &mut Costs) -> Result<u32, String> {
    let reads = Arc::new(Reads::default());
    let file = || Box::new(File { data: c.data.clone(), reads: reads.clone() });
    let info = reads.step(cost(costs, "probe"), || ft_media::probe(&mut *file(), &c.name));
    if let Ok(i) = &info {
        look_at(i)?;
        for (what, place) in [("cover", i.cover), ("lyrics", i.lyrics)] {
            if place.len == 0 {
                continue;
            }
            let Ok(mut src) = reads.step(cost(costs, what), || at_place(file(), place)) else { continue };
            if what == "lyrics" {
                let n = src.len().min(ft_text::lyrics::MAX_BYTES as u64) as usize;
                let mut text = vec![0; n];
                let n = reads.step(cost(costs, "lyrics read"), || src.read_at(0, &mut text)).unwrap_or(0);
                reads.step(cost(costs, "lyrics parse"), || parse(&text[..n], Kind::Plain));
                continue;
            }
            for size in [128, 256] {
                let limit = if c.new { 12 << 20 } else { 3 << 20 };
                let fit = Fit { w: size, h: size, fill: true };
                let Ok(src) = at_place(file(), place) else { break };
                let Ok(mut l) = reads.step(cost(costs, "picture open"), || Loader::open(src, fit, limit)) else {
                    break;
                };
                let mut n = 0;
                while let Ok(false) = reads.step(cost(costs, "picture step"), || l.step()) {
                    n += 1;
                    if n > 2_000_000 {
                        return Err("a picture without an end".into());
                    }
                }
                let _ = l.take();
            }
        }
    }
    packets(c, &reads, file(), costs)?;
    sound(c, &reads, costs)
}
fn cost<'a>(costs: &'a mut Costs, what: &'static str) -> &'a mut Worst {
    costs.entry(what).or_default()
}
fn look_at(i: &Info) -> Result<(), String> {
    if i.pieces.len() > 1000 {
        return Err(format!("{} pieces", i.pieces.len()));
    }
    let long = [&i.title, &i.artist, &i.album, &i.album_artist, &i.genre, &i.composer].iter().map(|s| s.len()).max();
    if long > Some(64 << 10) {
        return Err(format!("a name of {long:?} bytes"));
    }
    Ok(())
}
/// The packets by themselves: everything a reader promises.
fn packets(c: &Case, reads: &Reads, file: Box<File>, costs: &mut Costs) -> Result<(), String> {
    let Ok(mut d) = reads.step(cost(costs, "open"), || ft_media::open(file, &c.name)) else { return Ok(()) };
    let s = d.stream().clone();
    if s.packet_bytes > 1 << 22 || s.packet_frames > 1 << 17 || s.rate == 0 || s.channels == 0 {
        return Ok(()); // the engine turns it away
    }
    let mut buf = vec![0; s.packet_bytes as usize];
    let mut r = Rng::new(c.seed);
    let mut one = |d: &mut Box<dyn Demux>, costs: &mut Costs| -> Result<Option<u64>, String> {
        match reads.step(cost(costs, "next"), || d.next(&mut buf)) {
            Ok(Some(p)) if p.len > s.packet_bytes as usize => Err(format!("{p:?} longer than {}", s.packet_bytes)),
            Ok(Some(p)) if p.frames > s.packet_frames => Err(format!("{p:?} more frames than {}", s.packet_frames)),
            Ok(Some(p)) => Ok(Some(p.at)),
            Ok(None) | Err(_) => Ok(None),
        }
    };
    // every packet has at least one byte, or it would go on for ever
    let most = c.data.len() * 8 + 1000;
    let mut n = 0;
    while one(&mut d, costs)?.is_some() {
        n += 1;
        if n > most {
            return Err(format!("{n} packets in {} bytes", c.data.len()));
        }
    }
    let len = s.length();
    for i in 0..12 {
        let to = match i {
            0 => 0,
            1 => len,
            2 => u64::MAX,
            3 => len.saturating_sub(1),
            _ => s.start as u64 + (len as f64 * r.unit() as f64) as u64,
        };
        match reads.step(cost(costs, "seek"), || d.seek(to)) {
            Ok(at) if at > to => return Err(format!("seek to {to} came to {at}")),
            Ok(_) | Err(_) => {}
        }
        for _ in 0..3 {
            if one(&mut d, costs)?.is_none() {
                break;
            }
        }
    }
    Ok(())
}
struct Card {
    bad: (Arc<str>, Arc<Vec<u8>>),
    good: Arc<Vec<u8>>,
    reads: Arc<Reads>,
}
impl Opener for Card {
    fn open(&mut self, t: &Track) -> Res<Box<dyn Demux>> {
        let (data, name) = if t.path == self.bad.0 { (&self.bad.1, &*t.path) } else { (&self.good, "good.wav") };
        ft_media::open(Box::new(File { data: data.clone(), reads: self.reads.clone() }), name)
    }
}
struct Nobody;
impl Wake for Nobody {
    fn feeder(&self) {}
    fn cook(&self) {}
    fn main(&self) {}
}
/// Through the engine with the real decoders. Whatever the song is, the one behind it plays to its end.
fn sound(c: &Case, reads: &Arc<Reads>, costs: &mut Costs) -> Result<u32, String> {
    let out = Rate::hz(32_728);
    let config = Config { packed: if c.new { 10 << 20 } else { 3 << 20 }, ready_ms: 1500, start_ms: 200, out };
    let name: Arc<str> = c.name.as_str().into();
    let card = Card { bad: (name.clone(), c.data.clone()), good: c.good.clone(), reads: reads.clone() };
    let e = engine(&config, Box::new(card), Box::new(ft_codec::Libs), Arc::new(Nobody));
    let mut e = e.map_err(|e| format!("engine: {e}"))?;
    let track = |id, path: &Arc<str>| Track { id, path: path.clone(), part: None, gain: 1.0, measure: false };
    let good: Arc<str> = "good.wav".into();
    e.control.play(track(1, &name), 0, true);
    e.control.follow(Some(track(2, &good)));
    let mut r = Rng::new(c.seed ^ 7);
    // half of them are only listened to, the others are jumped around in
    let mut jumps = if c.seed == 0 || r.below(2) == 0 { 0 } else { r.below(6) };
    let mut buf = vec![[0i16; 2]; 512];
    let (mut on, mut idle, mut heard) = (1, 0, 0u64);
    let ms = |frames: u64| (frames * 1000 / 32_728) as u32;
    // two hours of sound
    for turn in 0u64..460_000 {
        let mut busy = false;
        for _ in 0..200 {
            if reads.step(cost(costs, "feeder"), || e.feeder.step()) != Step::Did {
                break;
            }
            busy = true;
        }
        for _ in 0..200 {
            if POOR.load(Relaxed) {
                av_max_alloc(if r.below(30) == 0 { 16 << r.below(16) } else { i32::MAX as usize });
            }
            if reads.step(cost(costs, "cook"), || e.cook.step()) != Step::Did {
                break;
            }
            busy = true;
        }
        busy |= e.voice.fill(&mut buf);
        heard += if on == 1 { buf.iter().filter(|f| **f != [0; 2]).count() as u64 } else { 0 };
        e.voice.late(0);
        while let Some(ev) = e.control.poll() {
            match ev {
                Event::Began { id } => on = id,
                Event::Finished { id: 2 } => return Ok(ms(heard)),
                Event::Finished { id } => return Err(format!("{id} finished, and nothing followed")),
                Event::Failed { id: 1, why, at_ms } if c.seed == 0 => {
                    println!("  {} ends at {at_ms} ms: {why}", c.name)
                }
                Event::Failed { id: 2, why, .. } => return Err(format!("the good song failed: {why}")),
                _ => {}
            }
        }
        idle = if busy { 0 } else { idle + 1 };
        if idle > 2000 {
            return Err(format!("silence for ever in song {on}, {:?}", e.control.now()));
        }
        if on == 1 && jumps > 0 && turn % 16 == 3 {
            jumps -= 1;
            let len = e.control.now().len_ms;
            match r.below(6) {
                0 => e.control.seek(len.saturating_sub(100)),
                1 => e.control.seek(u32::MAX),
                2 => e.control.ab(Some((r.below(len.max(1)), r.below(len.max(1))))),
                3 => e.control.ab(None),
                _ => e.control.seek(r.below(len.max(1))),
            }
            if jumps == 0 {
                e.control.ab(None);
            }
        }
    }
    let n = e.control.now();
    match n.id {
        // a file may really be that long
        1 if n.len_ms > 7_000_000 || c.data.len() > 1 << 20 => Ok(ms(heard)),
        _ => Err(format!("no end after two hours: {n:?}")),
    }
}
/// The same for the errors the readers may give: what is no error of the file must not come out of bytes in memory.
pub fn honest(c: &Case) -> Result<(), String> {
    let data = c.data.clone();
    match ft_media::probe(&mut data.clone(), &c.name) {
        Err(e @ (Error::Io(_) | Error::Missing | Error::Stopped | Error::Full)) => Err(format!("probe says {e}")),
        _ => Ok(()),
    }
}
