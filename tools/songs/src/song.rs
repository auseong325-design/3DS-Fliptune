// SPDX-License-Identifier: GPL-3.0-only
//! A song packet by packet, as the engine takes it.
use crate::{apart, db, shift, Frame};
use ft_base::Error;
use ft_engine::{Decoder, Decoders};
use ft_media::{open, Codec, Demux, Packet, Stream};
use std::sync::Arc;

type Data = Arc<Vec<u8>>;

pub struct Whole {
    pub codec: Codec,
    pub channels: u8,
    /// Of the decoder. `start` and `frames` are counted in it.
    pub rate: u32,
    pub start: u64,
    pub frames: Option<u64>,
    /// From the first frame of the decoder on, with what it held back at the end
    pub sound: Vec<Frame>,
    pub broken: usize,
    pub dsd: bool,
}
impl Whole {
    /// What of it is heard
    pub fn real(&self) -> &[Frame] {
        let x = &self.sound[(self.start as usize).min(self.sound.len())..];
        &x[..self.frames.map_or(x.len(), |n| n as usize).min(x.len())]
    }
}
struct Player {
    demux: Box<dyn Demux>,
    dec: Box<dyn Decoder>,
    s: Stream,
    buf: Vec<u8>,
    pcm: Vec<[i32; 2]>,
    broken: usize,
}
impl Player {
    fn new(data: &Data, name: &str) -> Result<Self, String> {
        let demux = open(Box::new(data.clone()), name).map_err(|e| format!("open: {e}"))?;
        let s = demux.stream().clone();
        let dec = ft_codec::Libs.make(&s).map_err(|e| format!("decoder: {e}"))?;
        let most = dec.piece().unwrap_or(s.packet_frames) as usize;
        Ok(Player { demux, dec, buf: vec![0; s.packet_bytes as usize], pcm: vec![[0; 2]; most], s, broken: 0 })
    }
    /// The next packet and its sound
    fn next(&mut self) -> Result<Option<(Packet, Vec<Frame>)>, String> {
        let Some(p) = self.demux.next(&mut self.buf).map_err(|e| format!("packet: {e}"))? else { return Ok(None) };
        let mut out = Vec::new();
        let mut got = self.dec.decode(&self.buf[..p.len], &mut self.pcm);
        while let Ok(n) = got {
            out.extend(self.pcm[..n].iter().map(real));
            if n == 0 || self.dec.piece().is_none() {
                break;
            }
            got = self.dec.more(&mut self.pcm);
        }
        self.broken += got.is_err() as usize;
        if got == Err(Error::NoMemory) {
            return Err("no memory".into());
        }
        Ok(Some((p, out)))
    }
    /// An error is no more sound, as the engine takes it.
    fn end(&mut self) -> Vec<Frame> {
        let mut out = Vec::new();
        while let Ok(n @ 1..) = self.dec.end(&mut self.pcm) {
            out.extend(self.pcm[..n].iter().map(real));
        }
        out
    }
    /// A place of the file in frames of the decoder
    fn scaled(&self, at: u64) -> u64 {
        at * self.dec.rate() as u64 / self.s.rate as u64
    }
}
fn real(f: &[i32; 2]) -> Frame {
    f.map(|x| x as f64 / 2_147_483_648.0)
}

pub fn whole(data: &Data, name: &str) -> Result<Whole, String> {
    let mut p = Player::new(data, name)?;
    let mut sound: Vec<Frame> = Vec::new();
    while let Some((k, x)) = p.next()? {
        let at = p.scaled(k.at) as usize;
        if k.frames != 0 && at != sound.len() && !x.is_empty() {
            return Err(format!("a packet for {at} comes at {}", sound.len()));
        }
        sound.extend(x);
    }
    sound.extend(p.end());
    let frames = p.s.frames.map(|n| p.scaled(n));
    Ok(Whole {
        codec: p.s.codec,
        channels: p.s.channels,
        rate: p.dec.rate(),
        start: p.scaled(p.s.start as u64),
        frames,
        sound,
        broken: p.broken,
        dsd: matches!(p.s.codec, Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf),
    })
}
/// Forwards and backwards: from the wanted place on it has to sound as in one go.
pub fn jumps(data: &Data, name: &str, all: &Whole) -> Result<String, String> {
    let mut p = Player::new(data, name)?;
    let end = all.sound.len() as u64;
    let (mut worst, mut mean, mut far, mut late) = (-999f64, -999f64, 0, 0isize);
    for part in [50u64, 90, 10, 70, 30, 99, 1, 0, 60, 20] {
        let to = (end * part / 100).max(all.start);
        let asked = (to as u128 * p.s.rate as u128).div_ceil(all.rate as u128) as u64;
        let from = p.demux.seek(asked).map_err(|e| format!("seek: {e}"))?;
        let from = p.scaled(from);
        far = far.max(to - from.min(to));
        p.dec.flush();
        let mut pos = None;
        let mut x: Vec<Frame> = Vec::new();
        let mut first = 0;
        while x.len() < (to - from.min(to)) as usize + all.rate as usize / 2 {
            let Some((k, more)) = p.next()? else {
                x.extend(p.end());
                break;
            };
            if pos.is_none() {
                first = p.scaled(k.at);
                pos = Some(first);
            }
            x.extend(more);
        }
        if first > to || p.broken > 0 {
            return Err(format!("to {to} it begins at {first}, {} packets broken", p.broken));
        }
        let x = &x[(to - first).min(x.len() as u64) as usize..];
        let want = &all.sound[to as usize..];
        let mut s = if x.len() > 4000 { shift(x, want, 40000) } else { 0 };
        // Speech that has not settled yet fits nowhere well.
        let off = |s: isize| {
            let (a, b) = if s < 0 { (x, &want[-s as usize..]) } else { (&x[s as usize..], want) };
            apart(a, b).1
        };
        if off(s) > off(0) - 12.0 {
            s = 0;
        }
        late = if s.abs() > late.abs() { s } else { late };
        let (a, b) = if s < 0 { (x, &want[-s as usize..]) } else { (&x[s as usize..], want) };
        let (m, r) = apart(a, b);
        if x.is_empty() && !want.is_empty() {
            return Err(format!("nothing behind {to} of {end}"));
        }
        (worst, mean) = (worst.max(m), mean.max(r));
    }
    Ok(format!("{} beside by {late}, run-up {far}", db((worst, mean))))
}
/// A second one of the same format, a few packets behind the first
pub fn two(data: &Data, name: &str, all: &Whole) -> Result<String, String> {
    let mut p = [Player::new(data, name)?, Player::new(data, name)?];
    let mut x = [Vec::new(), Vec::new()];
    let mut more = [true; 2];
    for turn in 0.. {
        for i in 0..2 {
            if more[i] && turn >= 3 * i {
                match p[i].next()? {
                    Some((_, s)) => x[i].extend(s),
                    None => {
                        x[i].extend(p[i].end());
                        more[i] = false
                    }
                }
            }
        }
        if more == [false; 2] {
            break;
        }
    }
    Ok(if x[0] == all.sound && x[1] == all.sound { "same" } else { "DIFFERENT" }.into())
}
pub fn run(file: &str, most: usize) -> Result<(), String> {
    let data = Arc::new(std::fs::read(file).map_err(|e| e.to_string())?);
    let mut p = Player::new(&data, file)?;
    let mut frames = 0;
    for _ in 0..most {
        let Some((_, x)) = p.next()? else { break };
        frames += x.len();
    }
    println!("{frames} frames at {} Hz", p.dec.rate());
    Ok(())
}
pub fn pack(file: &str, out: &str, most: usize) -> Result<(), String> {
    let data = Arc::new(std::fs::read(file).map_err(|e| e.to_string())?);
    let mut p = open(Box::new(data), file).map_err(|e| e.to_string())?;
    let s = p.stream().clone();
    let mut extra = Vec::new();
    if s.codec == Codec::Ape {
        extra.extend([0, 0, 0, 0, s.bits, 0, 0, 0, 0, 0, 0, 0]); // as codec/rs does it
    }
    extra.extend(&s.extra);
    let mut buf = vec![0; s.packet_bytes as usize];
    let (mut body, mut n, mut longest) = (Vec::new(), 0u32, 0);
    while let Some(k) = p.next(&mut buf).map_err(|e| e.to_string())? {
        body.extend((k.len as u32).to_le_bytes());
        body.extend(&buf[..k.len]);
        longest = longest.max(k.len as u32);
        n += 1;
        if n as usize == most {
            break;
        }
    }
    let mut all = b"FPK1".to_vec();
    for v in [s.codec as u32, s.rate, s.channels as u32, n, 0, longest, extra.len() as u32] {
        all.extend(v.to_le_bytes());
    }
    extra.resize(extra.len().next_multiple_of(4), 0);
    all.extend(extra);
    all.extend(body);
    std::fs::write(out, all).map_err(|e| e.to_string())
}
