// SPDX-License-Identifier: MIT
//! A made-up film and a made-up decoder, for the tests here and in ft-shell
#![allow(dead_code)]
use ft_base::{Res, Source};
use ft_video::{
    can::Plan,
    reel::{Lamp, SLOTS},
    Info,
};
use std::sync::{Arc, Mutex};

pub struct Bytes(pub Vec<u8>);
impl Source for Bytes {
    fn len(&self) -> u64 {
        self.0.len() as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let rest = self.0.get(at as usize..).unwrap_or(&[]);
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        Ok(n)
    }
}
pub const FPS: u32 = 25;
pub const RATE: u32 = 8_000;
pub fn chunk(tag: &[u8], data: &[u8]) -> Vec<u8> {
    let mut b = tag.to_vec();
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    b
}
pub fn words(n: &[u32]) -> Vec<u8> {
    n.iter().flat_map(|n| n.to_le_bytes()).collect()
}
/// A whole picture every second. The sound counts its samples.
pub fn avi(seconds: u32, wide: u32) -> Vec<u8> {
    sized(seconds, (wide, 240))
}
pub fn sized(seconds: u32, size: (u32, u32)) -> Vec<u8> {
    film(seconds, size, b"XVID", &[], [182, 182])
}
/// MPEG-4 with these four letters, as every encoder has its own
pub fn mpeg4(four: &[u8; 4]) -> Vec<u8> {
    film(1, (320, 240), four, &[], [182, 182])
}
/// The same as H.264, with what the video chip wants to know
pub fn h264(seconds: u32, size: (u32, u32)) -> Vec<u8> {
    film(seconds, size, b"H264", &[1, 77, 0, 31, 255, 225, 0, 0], [0x65, 0x41])
}
fn film(seconds: u32, (wide, high): (u32, u32), four: &[u8], extra: &[u8], kinds: [u8; 2]) -> Vec<u8> {
    let n = seconds * FPS;
    let head = |kind: &[u8], scale, rate, len, unit| {
        let mut h = kind.to_vec();
        h.extend(words(&[0, 0, 0, 0, scale, rate, 0, len, 0, 0, unit, 0, 0]));
        h
    };
    let mut video = words(&[40, wide, high, 24 << 16 | 1]);
    video.extend(four);
    video.extend(words(&[0; 5]));
    video.extend(extra);
    let mut sound = words(&[1 | 1 << 16, RATE, RATE * 2]);
    sound.extend([2, 0, 16, 0]);
    let list = |parts: &[Vec<u8>], name: &[u8]| chunk(b"LIST", &[name.to_vec(), parts.concat()].concat());
    let strl = |h: Vec<u8>, f: Vec<u8>| list(&[chunk(b"strh", &h), chunk(b"strf", &f)], b"strl");
    let head = list(
        &[strl(head(b"vids", 1, FPS, n, 0), video), strl(head(b"auds", 1, RATE, seconds * RATE, 2), sound)],
        b"hdrl",
    );
    let mut movi = Vec::new();
    let each = RATE / FPS;
    let (mut idx, mut at) = (Vec::new(), 4);
    for i in 0..n {
        let mut p = vec![0, 0, 1, kinds[(i % FPS != 0) as usize], if i % FPS == 0 { 0 } else { 64 }, 0];
        p.extend(i.to_le_bytes());
        p.resize(700, 9);
        idx.extend(b"00dc");
        idx.extend(words(&[(i % FPS == 0) as u32 * 16, at, 700]));
        movi.push(chunk(b"00dc", &p));
        let s: Vec<u8> = (0..each).flat_map(|k| ((i * each + k) as u16).to_le_bytes()).collect();
        idx.extend(b"01wb");
        idx.extend(words(&[16, at + 708, s.len() as u32]));
        at += 716 + s.len() as u32;
        movi.push(chunk(b"01wb", &s));
    }
    chunk(b"RIFF", &[b"AVI ".to_vec(), head, list(&movi, b"movi"), chunk(b"idx1", &idx)].concat())
}
/// As this console films with depth: a stream for each eye, 20 pictures a second, every one whole. `gap`: the right eye misses one.
pub fn two(seconds: u32, gap: Option<u32>) -> Vec<u8> {
    let list = |parts: &[Vec<u8>], name: &[u8]| chunk(b"LIST", &[name.to_vec(), parts.concat()].concat());
    let mut head = b"vids".to_vec();
    head.extend(words(&[0, 0, 0, 0, 1, 20, 0, seconds * 20, 0, 0, 0, 0, 0]));
    let mut video = words(&[40, 480, 240, 24 << 16 | 1]);
    video.extend(b"MJPG");
    video.extend(words(&[0; 5]));
    let one = list(&[chunk(b"strh", &head), chunk(b"strf", &video)], b"strl");
    let mut movi = Vec::new();
    for i in 0..seconds * 20 {
        movi.push(chunk(b"00dc", &[0; 700]));
        movi.push(chunk(b"01dc", if gap == Some(i) { &[] } else { &[0; 700] }));
    }
    chunk(b"RIFF", &[b"AVI ".to_vec(), list(&[one.clone(), one], b"hdrl"), list(&movi, b"movi")].concat())
}
/// What stands in the pictures of the chip, and how long the work so far has taken, in microseconds
#[derive(Default)]
pub struct Seen {
    pub slots: [i64; SLOTS],
    pub below: [i64; SLOTS],
    pub work: i64,
    pub cost: i64,
    pub sent: u32,
    pub fails: bool,
    /// So many packets until the video chip breaks. There is none if it is 0.
    pub chip: u32,
    pub plans: Vec<Plan>,
}
#[derive(Default)]
pub struct Made {
    pub seen: Arc<Mutex<Seen>>,
    pub done: Option<i64>,
    pub present: i64,
    pub skip: u8,
    pub busy: bool,
    pub hard: bool,
}
impl Lamp for Made {
    fn open(&mut self, _: &Info, plan: Plan) -> Res<()> {
        let mut s = self.seen.lock().unwrap();
        s.plans.push(plan);
        self.hard = plan == Plan::Mvd;
        if self.hard && s.chip == 0 || s.fails {
            return Err(ft_base::Error::NoMemory);
        }
        Ok(())
    }
    fn send(&mut self, data: &[u8], pts: i64) -> Res<bool> {
        if data.is_empty() {
            return Ok(true);
        }
        assert!(self.done.is_none());
        if self.hard {
            let mut s = self.seen.lock().unwrap();
            s.chip = s.chip.saturating_sub(1);
            if s.chip == 0 {
                return Err(ft_base::Error::Bad("chip"));
            }
        }
        if self.skip < 2 || data[4] == 0 {
            let mut s = self.seen.lock().unwrap();
            s.sent += 1;
            s.work += if self.skip > 0 { s.cost * 2 / 3 } else { s.cost };
            self.done = Some(pts);
        }
        Ok(true)
    }
    fn next(&mut self) -> Res<Option<i64>> {
        let p = self.done.take();
        self.present = p.unwrap_or(self.present);
        Ok(p)
    }
    fn paint(&mut self, slot: usize, below: bool) -> Res<bool> {
        let mut s = self.seen.lock().unwrap();
        if below {
            s.below[slot] = self.present;
        } else {
            s.slots[slot] = self.present;
        }
        s.work += 3_000;
        Ok(true)
    }
    fn painted(&mut self) -> Res<bool> {
        // the chip needs a while, and the thread goes on meanwhile
        self.busy = !self.busy;
        Ok(!self.busy)
    }
    fn skip(&mut self, how: u8) {
        self.skip = how
    }
    fn flush(&mut self) {
        self.done = None
    }
    fn gone(&mut self) -> Option<String> {
        (self.hard && self.seen.lock().unwrap().chip == 0).then(|| (self.hard = false, "gone".into()).1)
    }
}
