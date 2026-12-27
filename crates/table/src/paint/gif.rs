// SPDX-License-Identifier: GPL-3.0-only
//! The making of a picture as a moving picture for everyone: it is drawn once more beside the page and goes to the card in pieces.
use super::{
    canvas::Canvas,
    trail::{Event, Replay, Told},
};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec, vec::Vec};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ft_base::{Error, Files, Res};
use ft_view::{
    work::{Bench, Go, Job, Work},
    Intent,
};

pub const FOLDER: &str = "/3ds/Fliptune/Drawer/GIF";
/// Bytes that go to the card at once
const PIECE: usize = 16 << 10;
/// Hundredths of a second for one picture, and for the finished one at the end
const EACH: u16 = 10;
const LAST: u16 = 250;
const CLEAR: u8 = 255;

/// Colours of the pictures, at most 255, and which of them stands for each of the 32,768
struct Colors {
    some: Vec<u16>,
    near: Vec<u8>,
    known: Vec<u32>,
}
fn part(c: u16) -> [i32; 3] {
    [0, 5, 10].map(|b| (c >> b & 31) as i32)
}
fn apart(a: u16, b: u16) -> i32 {
    let (a, b) = (part(a), part(b));
    // the eye sees green best and blue least
    let d = |i: usize| (a[i] - b[i]) * (a[i] - b[i]);
    3 * d(0) + 6 * d(1) + d(2)
}
impl Colors {
    /// The most frequent ones, but at first none that is nearly the same as another
    fn of(count: &[u32]) -> Colors {
        let mut all: Vec<u16> = (0..count.len() as u16).filter(|&c| count[c as usize] > 0).collect();
        all.sort_unstable_by_key(|&c| (core::cmp::Reverse(count[c as usize]), c));
        let mut some: Vec<u16> = Vec::new();
        for least in [60, 24, 9, 1] {
            for &c in all.iter().take(6000) {
                if some.len() < 255 && some.iter().all(|&s| apart(s, c) >= least) {
                    some.push(c);
                }
            }
        }
        if some.is_empty() {
            some.push(0x7fff);
        }
        Colors { some, near: vec![0; 0x8000], known: vec![0; 1024] }
    }
    fn near(&mut self, c: u16) -> u8 {
        let c = (c & 0x7fff) as usize;
        if self.known[c >> 5] & 1 << (c & 31) == 0 {
            self.known[c >> 5] |= 1 << (c & 31);
            let best = (0..self.some.len()).min_by_key(|&i| apart(self.some[i], c as u16)).unwrap_or(0);
            self.near[c] = best as u8;
        }
        self.near[c]
    }
}
/// The packer of GIF: a code for every row of points it has seen before
struct Lzw {
    /// Prefix << 8 | point, and its code: a table with holes
    keys: Vec<u32>,
    codes: Vec<u16>,
    next: u16,
    bits: u32,
    prefix: Option<u16>,
    acc: u32,
    have: u32,
    block: Vec<u8>,
}
const SLOTS: usize = 8192;
impl Lzw {
    fn new() -> Lzw {
        Lzw {
            keys: vec![0; SLOTS],
            codes: vec![0; SLOTS],
            next: 258,
            bits: 9,
            prefix: None,
            acc: 0,
            have: 0,
            block: Vec::new(),
        }
    }
    fn begin(&mut self, out: &mut Vec<u8>) {
        out.push(8);
        // the picture before may have ended with longer codes
        (self.acc, self.have, self.bits, self.prefix) = (0, 0, 9, None);
        self.reset(out);
    }
    fn reset(&mut self, out: &mut Vec<u8>) {
        self.keys.fill(u32::MAX);
        self.code(256, out);
        (self.next, self.bits) = (258, 9);
    }
    fn code(&mut self, c: u16, out: &mut Vec<u8>) {
        self.acc |= (c as u32) << self.have;
        self.have += self.bits;
        while self.have >= 8 {
            self.byte(self.acc as u8, out);
            self.acc >>= 8;
            self.have -= 8;
        }
    }
    fn byte(&mut self, b: u8, out: &mut Vec<u8>) {
        self.block.push(b);
        if self.block.len() == 255 {
            self.send(out);
        }
    }
    fn send(&mut self, out: &mut Vec<u8>) {
        out.push(self.block.len() as u8);
        out.append(&mut self.block);
    }
    fn point(&mut self, v: u8, out: &mut Vec<u8>) {
        let Some(p) = self.prefix else {
            self.prefix = Some(v as u16);
            return;
        };
        let key = (p as u32) << 8 | v as u32;
        let mut at = (key.wrapping_mul(0x9e37_79b1) >> 19) as usize;
        while self.keys[at] != u32::MAX {
            if self.keys[at] == key {
                self.prefix = Some(self.codes[at]);
                return;
            }
            at = (at + 1) % SLOTS;
        }
        self.code(p, out);
        self.prefix = Some(v as u16);
        if self.next == 4096 {
            self.reset(out);
            return;
        }
        (self.keys[at], self.codes[at]) = (key, self.next);
        self.next += 1;
        if self.next > 1 << self.bits && self.bits < 12 {
            self.bits += 1;
        }
    }
    fn end(&mut self, out: &mut Vec<u8>) {
        if let Some(p) = self.prefix.take() {
            self.code(p, out);
            self.next += 1;
            if self.next > 1 << self.bits && self.bits < 12 {
                self.bits += 1;
            }
        }
        self.code(257, out);
        if self.have > 0 {
            self.byte(self.acc as u8, out);
            (self.acc, self.have) = (0, 0);
        }
        if !self.block.is_empty() {
            self.send(out);
        }
        out.push(0);
    }
}

enum Doing {
    /// Drawn once from beginning to end, to know its colours
    Counts,
    /// Draws until the next picture
    Draws,
    /// Packs the picture: the box that has changed, and the next row
    Packs([usize; 4], usize),
    Ends,
    /// Everything is made, the rest goes to the card.
    Closes,
}
struct Making {
    trail: Arc<Vec<u8>>,
    told: Told,
    canvas: Canvas,
    replay: Replay,
    count: Vec<u32>,
    colors: Colors,
    lzw: Lzw,
    /// What the picture before this one shows
    last: Vec<u8>,
    frame: u32,
    frames: u32,
    doing: Doing,
    out: Vec<u8>,
    /// Bytes on the card
    there: u64,
}
impl Making {
    fn new(trail: Arc<Vec<u8>>, w: usize, h: usize, paper: u8) -> Res<Making> {
        let told = Replay::look(&trail).ok_or(Error::Missing)?;
        let n = w * h;
        let mut last = Vec::new();
        last.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
        last.resize(n, CLEAR);
        Ok(Making {
            told,
            canvas: Canvas::to_follow(w, h, paper)?,
            replay: Replay::from(0),
            count: vec![0; 0x8000],
            colors: Colors { some: Vec::new(), near: Vec::new(), known: Vec::new() },
            lzw: Lzw::new(),
            last,
            frame: 0,
            frames: (told.cost / 12).clamp(12, 100),
            doing: Doing::Counts,
            out: Vec::new(),
            there: 0,
            trail,
        })
    }
    fn counts(&mut self) {
        for &c in self.canvas.flat() {
            self.count[(c & 0x7fff) as usize] += 1;
        }
    }
    /// A little of it. False: everything is made.
    fn step(&mut self) -> bool {
        match self.doing {
            Doing::Counts => {
                if !self.canvas.follow(&mut self.replay, &self.trail, 60) {
                    self.counts();
                    self.colors = Colors::of(&self.count);
                    self.count = Vec::new();
                    self.canvas.clear();
                    self.replay = Replay::from(0);
                    self.head();
                    self.doing = Doing::Draws;
                }
            }
            Doing::Draws => {
                let to = (self.told.cost as u64 * (self.frame as u64 + 1) / self.frames as u64) as u32;
                let left = to.saturating_sub(self.replay.cost);
                let more = self.canvas.follow(&mut self.replay, &self.trail, left.clamp(1, 60));
                // no picture of a colour that is still being poured
                self.canvas.poured();
                if !more || self.replay.cost >= to {
                    self.doing = Doing::Packs(self.changed(), 0);
                }
            }
            Doing::Packs(at, 0) => {
                let last = self.frame + 1 == self.frames;
                self.image(at, if last { LAST } else { EACH });
                self.doing = Doing::Packs(at, 1);
            }
            Doing::Packs(at @ [x, y, w, h], row) => {
                let flat = self.canvas.flat();
                for y in y + row - 1..(y + row + 7).min(y + h) {
                    let from = y * self.canvas.w + x;
                    for (c, was) in flat[from..from + w].iter().zip(&mut self.last[from..from + w]) {
                        let v = self.colors.near(*c);
                        self.lzw.point(if v == *was { CLEAR } else { v }, &mut self.out);
                        *was = v;
                    }
                }
                self.doing = Doing::Packs(at, row + 8);
                if row + 7 >= h {
                    self.lzw.end(&mut self.out);
                    self.frame += 1;
                    self.doing = if self.frame == self.frames { Doing::Ends } else { Doing::Draws };
                }
            }
            Doing::Ends => {
                self.out.push(b';');
                self.doing = Doing::Closes;
            }
            Doing::Closes => return false,
        }
        true
    }
    fn head(&mut self) {
        let o = &mut self.out;
        o.extend(b"GIF89a");
        o.extend((self.canvas.w as u16).to_le_bytes());
        o.extend((self.canvas.h as u16).to_le_bytes());
        o.extend([0xf7, 0, 0]);
        for i in 0..256 {
            let c = part(self.colors.some.get(i).copied().unwrap_or(0));
            o.extend(c.map(|v| (v << 3 | v >> 2) as u8));
        }
        o.extend(b"\x21\xff\x0bNETSCAPE2.0\x03\x01\0\0\0");
    }
    /// The box in which something is another colour than before
    fn changed(&mut self) -> [usize; 4] {
        let w = self.canvas.w;
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, usize::MAX, 0);
        for (i, (&c, &was)) in self.canvas.flat().iter().zip(&self.last).enumerate() {
            if self.colors.near(c) != was {
                let (x, y) = (i % w, i / w);
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x + 1), y0.min(y), y + 1);
            }
        }
        if x1 == 0 {
            // a picture without anything new still takes its time
            return [0, 0, 1, 1];
        }
        [x0, y0, x1 - x0, y1 - y0]
    }
    fn image(&mut self, [x, y, w, h]: [usize; 4], time: u16) {
        let o = &mut self.out;
        o.extend([0x21, 0xf9, 4, 0x05]);
        o.extend(time.to_le_bytes());
        o.extend([CLEAR, 0, b',']);
        for v in [x, y, w, h] {
            o.extend((v as u16).to_le_bytes());
        }
        o.push(0);
        self.lzw.begin(o);
    }
    /// All of it at once, for tests
    #[cfg(test)]
    fn all(mut self) -> Vec<u8> {
        while self.step() {}
        self.out
    }
}

/// How far it is, for the page: 0 to 1000 while it is being made
#[derive(Default)]
pub struct State {
    now: AtomicU32,
    pub stopped: AtomicU32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    Part(f32),
    /// `making-001.gif`: its number
    Done(u32),
    Failed,
}
const DONE: u32 = 1 << 16;
const FAILED: u32 = 1 << 17;
impl State {
    pub fn told(&self) -> How {
        match self.now.load(Relaxed) {
            n if n & FAILED != 0 => How::Failed,
            n if n & DONE != 0 => How::Done(n & 0xffff),
            n => How::Part(n as f32 / 1000.0),
        }
    }
}
struct Export {
    what: Option<(Arc<Vec<u8>>, usize, usize, u8)>,
    making: Option<Box<Making>>,
    state: Arc<State>,
}
/// It has this name until it is whole.
const PART: &str = "making.part";
fn part_path() -> String {
    format!("{FOLDER}/{PART}")
}
pub fn name(n: u32) -> String {
    format!("making-{n:03}.gif")
}
impl Drop for Export {
    fn drop(&mut self) {
        if self.state.now.load(Relaxed) & DONE == 0 {
            self.state.now.store(FAILED, Relaxed);
        }
    }
}
#[test]
fn a_lost_export_ends_the_progress_bar() {
    let mut out = Vec::new();
    let state = export(&mut out, Arc::default(), 1, 1, 0);
    out.clear();
    assert_eq!(state.told(), How::Failed);
}
impl Export {
    fn go(&mut self, card: &dyn Files) -> Res<Option<u32>> {
        if let Some((trail, w, h, paper)) = self.what.take() {
            self.making = Some(Box::new(Making::new(trail, w, h, paper)?));
            return Ok(None);
        }
        let Some(m) = &mut self.making else { return Err(Error::Missing) };
        let more = m.out.len() < PIECE && m.step();
        if more {
            let part = m.frame * 1000 / m.frames.max(1);
            self.state.now.store(part, Relaxed);
            return Ok(None);
        }
        let n = m.out.len().min(PIECE);
        if n > 0 {
            if m.there == 0 {
                card.make_dir(FOLDER)?;
                card.write(&part_path(), &m.out[..n])?;
            } else {
                card.write_at(&part_path(), m.there, &m.out[..n])?;
            }
            m.out.drain(..n);
            m.there += n as u64;
            return Ok(None);
        }
        let mut most = 0u32;
        card.list(FOLDER, &mut |e| {
            let n = e.name.strip_prefix("making-").and_then(|n| n.strip_suffix(".gif")).and_then(|n| n.parse().ok());
            most = most.max(n.unwrap_or(0));
            true
        })?;
        let n = most.saturating_add(1u32).min(0xffff);
        card.rename(&part_path(), &format!("{FOLDER}/{}", name(n)))?;
        Ok(Some(n))
    }
}
impl Job for Export {
    fn step(&mut self, b: &Bench) -> Go {
        if self.state.stopped.load(Relaxed) != 0 || b.hurry {
            // half a picture is of no use to anybody
            if self.making.as_ref().is_some_and(|m| m.there > 0) {
                if let Some(card) = b.writing().filter(|_| b.still()) {
                    let _ = card.remove(&part_path());
                }
            }
            return Go::Over;
        }
        let Some(result) = b.guarded(|card| self.go(card)) else { return Go::Wait(30) };
        match result {
            Ok(None) => Go::On,
            Ok(Some(n)) => {
                self.state.now.store(DONE | n, Relaxed);
                Go::Over
            }
            Err(_) => {
                self.state.now.store(FAILED, Relaxed);
                _ = b.guarded(|card| card.remove(&part_path()));
                Go::Over
            }
        }
    }
}
pub fn export(out: &mut Vec<Intent>, trail: Arc<Vec<u8>>, w: usize, h: usize, paper: u8) -> Arc<State> {
    let state = Arc::new(State::default());
    let job = Export { what: Some((trail, w, h, paper)), making: None, state: state.clone() };
    out.push(Intent::Work(Work::new(job)));
    state
}
/// Which paper a trail begins with
pub fn paper_of(trail: &[u8]) -> u8 {
    match Replay::from(0).next(trail) {
        Some(Event::Step(s)) => s & 15,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use crate::paint::canvas::{ink, Pen, PAINT};
    /// Every picture of a GIF laid over the ones before it, read as the format says, nothing of the writer used
    fn read(g: &[u8]) -> (usize, Vec<[u8; 3]>) {
        let two = |at: usize| g[at] as usize | (g[at + 1] as usize) << 8;
        let (w, mut at, mut n) = (two(6), 13 + (6 << (g[10] & 7)), 0);
        let mut all = vec![[0; 3]; w * two(8)];
        loop {
            match g[at] {
                0x21 => {
                    at += 2;
                    while g[at] != 0 {
                        at += g[at] as usize + 1;
                    }
                    at += 1;
                }
                0x2c => {
                    let (x, y, iw, ih) = (two(at + 1), two(at + 3), two(at + 5), two(at + 7));
                    assert_eq!((g[at + 9], g[at + 10]), (0, 8));
                    at += 11;
                    let mut bytes = Vec::<u8>::new();
                    while g[at] != 0 {
                        bytes.extend(&g[at + 1..][..g[at] as usize]);
                        at += g[at] as usize + 1;
                    }
                    at += 1;
                    let (mut bit, mut bits, mut out) = (0, 9, Vec::<u8>::new());
                    // where each string lies in what came out, and its length
                    let (mut words, mut last) = (Vec::<(usize, usize)>::new(), None::<(usize, usize)>);
                    loop {
                        let code =
                            (0..bits).fold(0, |c, i| c | (bytes[(bit + i) / 8] as usize >> ((bit + i) % 8) & 1) << i);
                        bit += bits;
                        if code == 256 {
                            (bits, last) = (9, None);
                            words.clear();
                            continue;
                        }
                        if code == 257 {
                            break;
                        }
                        let from = out.len();
                        if let Some((a, n)) = last.filter(|_| words.len() < 4096 - 258) {
                            // what came before, and the first point of this one
                            words.push((a, n + 1));
                        }
                        if code < 256 {
                            out.push(code as u8);
                        } else {
                            let (a, n) = words[code - 258];
                            (a..a + n).for_each(|i| out.push(out[i]));
                        }
                        last = Some((from, out.len() - from));
                        if words.len() + 258 == 1 << bits && bits < 12 {
                            bits += 1;
                        }
                    }
                    assert_eq!((out.len(), bit.div_ceil(8)), (iw * ih, bytes.len()));
                    for (i, c) in out.iter().enumerate().filter(|c| *c.1 != CLEAR) {
                        all[(y + i / iw) * w + x + i % iw].copy_from_slice(&g[13 + *c as usize * 3..][..3]);
                    }
                    n += 1;
                }
                _ => break,
            }
        }
        assert_eq!((g[at], at + 1), (0x3b, g.len()));
        (n, all)
    }
    #[test]
    fn a_making_as_a_gif() {
        let mut c = Canvas::new(120, 90, 1).unwrap();
        for i in 0..6i32 {
            let color = PAINT | ((i as u16 * 5123) & 0x7fff);
            c.stroke(&Pen { ink: ink::CRAYON, size: 7, mirror: false, color, seed: i as u16 }, 160, 200 + i * 160);
            (0..40).for_each(|k| c.stroke_to(160 + k * 40, 200 + i * 160 + (k % 7) * 20));
            c.stroke_ends();
        }
        let trail = Arc::new(c.trail(1 << 20).to_vec());
        let mut out = Vec::new();
        let state = export(&mut out, trail.clone(), 120, 90, 1);
        let Some(Intent::Work(job)) = out.pop() else { panic!() };
        let card = ft_base::Mem::new();
        card.put(&format!("{FOLDER}/existing"), "");
        let bench = || Bench::new(&card, (true, true), ft_base::Date::default(), 0, false);
        let grants = AtomicU32::new(0);
        let may = || grants.fetch_add(1, Relaxed) == 0;
        let mut go = Go::On;
        for _ in 0..1000 {
            go = job.step(&bench().watched(&may));
            if go != Go::On {
                break;
            }
        }
        assert_eq!(go, Go::Wait(30));
        assert!(card.size(&part_path()).is_err());
        for _ in 0..1000 {
            if job.step(&bench()) == Go::Over {
                break;
            }
        }
        assert!(matches!(state.told(), How::Done(1)));
        let gif = Making::new(trail, 120, 90, 1).unwrap().all();
        assert_eq!(card.read(&format!("{FOLDER}/{}", name(1)), 100000).unwrap(), gif);
        assert!(gif.len() < 90_000, "{}", gif.len());
        // at the end it looks like the drawing
        let (n, all) = read(&gif);
        assert!(n > 10, "{n}");
        let far = |(a, v): (&[u8; 3], &u16)| {
            (0..3).map(|i| (a[i] as i32 / 8 - (v >> (i * 5) & 31) as i32).pow(2)).sum::<i32>()
        };
        let far: i32 = all.iter().zip(c.flat()).map(far).sum();
        assert!(far < 120 * 90 * 4, "{far}");
    }
}
