// SPDX-License-Identifier: MIT
//! Speech from telephones and dictating machines. Many of these files are nothing but blocks: only the ending tells what
//! they are.
use crate::even::{g722, gsm, Kind};
use crate::second::*;

/// Kinds without a sign. `h`: the first bytes, which can speak against the ending.
fn bare(h: &[u8], name: &str) -> Option<(Kind, u32, u32)> {
    let ending = name.rsplit_once('.')?.1;
    let is = |x: &str| ending.eq_ignore_ascii_case(x);
    let first = *h.first()?;
    if crate::sniff(h).is_some() {
        return None;
    }
    Some(if is("gsm") && first >> 4 == 13 {
        (gsm(), 8000, 1)
    } else if is("g722") {
        (g722(1), 16_000, 1)
    } else if is("g728") {
        (Kind::new(Codec::G728, 5, 20).packed(240).warm(200), 8000, 1)
    } else if is("g729") {
        (Kind::new(Codec::G729, 10, 80).packed(480).warm(12), 8000, 1)
    } else if is("vox") {
        // Dialogic's boards; whether at 8000 or 6000 Hz, nobody writes down.
        (Kind::stream(8, 4, 1, 2), 8000, 1)
    } else if is("aptx") {
        (Kind::new(Codec::AptX, 4, 4).packed(1024).warm(256), 48_000, 2)
    } else if is("aptxhd") {
        (Kind::new(Codec::AptXHd, 6, 4).packed(1024).warm(256), 48_000, 2)
    } else {
        return None;
    })
}
fn speech(h: &[u8], name: &str) -> bool {
    let one = name
        .rsplit_once('.')
        .is_some_and(|(_, e)| ["g723", "g723_1", "tco", "rco"].iter().any(|x| e.eq_ignore_ascii_case(x)));
    one && h.first().is_some_and(|b| b & 3 < 3)
}
pub(crate) fn known(h: &[u8], name: &str) -> bool {
    h.starts_with(b"#!iL")
        || h.get(..4).is_some_and(|h| h == b"\x02dss" || h == b"\x03dss")
        || h.starts_with(b"RIFF") && h.get(8..12) == Some(b"QLCM")
        || bare(h, name).is_some()
        || speech(h, name)
}
pub(crate) fn parse(s: File, name: &str, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<12>(s, 0)?;
    let end = s.len();
    match &h[..4] {
        b"#!iL" => {
            let kind = match &h[4..9] {
                b"BC20\n" => Kind::new(Codec::Ilbc, 38, 160),
                b"BC30\n" => Kind::new(Codec::Ilbc, 50, 240),
                _ => return Err(Error::Unsupported("this kind of iLBC")),
            };
            kind.warm(8).track(8000, 1, &[(9, end - 9)], 0, None)
        }
        b"\x02dss" | b"\x03dss" => dss(s, i),
        b"RIFF" => qcp(s),
        _ if speech(&h, name) => crate::ac3::within(s, 0, end, Some(Codec::G7231)),
        _ => {
            let (kind, rate, ch) = bare(&h, name).ok_or(Error::Unsupported("container"))?;
            kind.listen(s, ch, &[(0, end)])?.track(rate, ch, &[(0, end)], 0, None)
        }
    }
}

/// The dictating machines of Olympus, Grundig and Philips write blocks of 512 bytes. Six of them are not sound.
struct Blocks<'a> {
    of: File<'a>,
    data: u64,
}
const BLOCK: u64 = 512;
const INSIDE: u64 = BLOCK - 6;
fn inside(all: u64) -> u64 {
    all / BLOCK * INSIDE + (all % BLOCK).saturating_sub(6)
}
impl Source for Blocks<'_> {
    fn len(&self) -> u64 {
        inside(self.of.len().saturating_sub(self.data))
    }
    fn read_at(&mut self, at: u64, b: &mut [u8]) -> Res<usize> {
        let left = INSIDE - at % INSIDE;
        let n = (b.len() as u64).min(left) as usize;
        self.of.read_at(self.data + at / INSIDE * BLOCK + 6 + at % INSIDE, &mut b[..n])
    }
}
struct Through {
    of: Box<dyn Reader>,
    data: u64,
}
impl Reader for Through {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        self.of.next(&mut Blocks { of: s, data: self.data }, t, out)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        self.of.seek(&mut Blocks { of: s, data: self.data }, t, to)
    }
}
/// Standard play: two frames share 82 bytes, and the second one lies in the gaps of the words.
struct Pairs {
    data: u64,
    frames: u64,
    k: u64,
}
impl Reader for Pairs {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.k >= self.frames {
            return Ok(None);
        }
        let mut s = Blocks { of: s, data: self.data };
        let (pair, out) = (self.k / 2 * 82, out.get_mut(..42).ok_or(Error::Short)?);
        if self.k.is_multiple_of(2) {
            s.read_full(pair, out)?;
        } else {
            let mut b = [0; 41];
            // the last byte but one of the first frame belongs to the second
            s.read_full(pair + 40, &mut b[..1])?;
            s.read_full(pair + 42, &mut b[1..])?;
            out[1] = b[0];
            for i in 0..40 {
                // odd places are three behind, even ones one before
                out[if i % 2 == 0 { i + 3 } else { i - 1 }.min(41)] = b[i + 1];
            }
        }
        out[40] = 0;
        self.k += 1;
        packet(42, (self.k - 1) * 264, 264)
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        let k = (to / 264).min(self.frames);
        self.k = if k == self.frames { k } else { k.saturating_sub(100) };
        Ok(self.k * 264)
    }
}
fn dss(s: File, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<677>(s, 0)?;
    let data = h[0] as u64 * BLOCK;
    if let Some(i) = i {
        words(i, &[("artist", &h[12..28])]);
    }
    let mut b = Blocks { of: s, data };
    let all = b.len();
    match h[0x2A4] {
        0 => {
            let frames = all / 82 * 2 + (all % 82 >= 42) as u64;
            let mut t = stream(Codec::Dss, 11_025, 1, 0, Some(frames * 264), 264, 42)?;
            t.guess = frames * 264;
            t.extra = Kind::new(Codec::Dss, 42, 264).setup(11_025);
            Ok((t, Box::new(Pairs { data, frames, k: 0 })))
        }
        2 => {
            let (t, of) = crate::ac3::within(&mut b, 0, all, Some(Codec::G7231))?;
            Ok((t, Box::new(Through { of, data })))
        }
        _ => Err(Error::Unsupported("this kind of DSS")),
    }
}

/// Qualcomm's: every packet begins with a number that tells how long it is.
struct Calls {
    data: u64,
    end: u64,
    /// Bytes of a packet by its number, 0 for what does not exist
    sizes: [u8; 256],
    /// Of all, if they are alike
    size: u8,
    pos: u64,
    k: u64,
    /// The places of every 256th packet
    marks: Vec<u32>,
}
impl Calls {
    fn step(&mut self, s: File) -> Res<Option<(u64, usize)>> {
        while self.pos < self.end {
            let n = if self.size > 0 { self.size } else { self.sizes[read::<1>(s, self.pos)?[0] as usize] };
            let pos = self.pos;
            if n == 0 {
                self.pos += 1;
                continue;
            }
            if self.k.is_multiple_of(256) && self.marks.len() as u64 == self.k / 256 {
                self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                self.marks.push((pos - self.data) as u32);
            }
            self.pos += n as u64;
            self.k += 1;
            return Ok((self.pos <= self.end).then_some((pos, n as usize)));
        }
        Ok(None)
    }
}
impl Reader for Calls {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let at = self.k * 160;
        let Some((pos, n)) = self.step(s)? else { return Ok(None) };
        s.read_full(pos, out.get_mut(..n).ok_or(Error::Short)?)?;
        packet(n, at, 160)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let k = (to / 160).saturating_sub(if to < t.length() { 50 } else { 0 });
        let i = (k / 256).min(self.marks.len().saturating_sub(1) as u64);
        (self.k, self.pos) = (i * 256, self.data + self.marks.get(i as usize).map_or(0, |&p| p as u64));
        while self.k < k && self.step(s)?.is_some() {}
        Ok(self.k * 160)
    }
}
fn qcp(s: File) -> Res<Track> {
    let h = read::<194>(s, 0)?;
    if &h[12..16] != b"fmt " {
        return Err(Error::Bad("QCP head"));
    }
    let half = |at: usize| u16::from_le_bytes([h[at], h[at + 1]]);
    let codec = match &h[22..38] {
        b"\x41\x6d\x7f\x5e\x15\xb1\xd0\x11\xba\x91\x00\x80\x5f\xb4\xb9\x7e"
        | b"\x42\x6d\x7f\x5e\x15\xb1\xd0\x11\xba\x91\x00\x80\x5f\xb4\xb9\x7e" => Codec::Qcelp,
        b"\x8d\xd4\x89\xe6\x76\x90\xb5\x46\x91\xef\x73\x6a\x51\x00\xce\xb4" => Codec::Evrc,
        _ => return Err(Error::Unsupported("this kind of QCP")),
    };
    let (mut size, rate) = (half(122), half(126) as u32);
    let mut sizes = [0; 256];
    for k in 0..(half(130) as usize).min(8) {
        let (n, mode) = (h[134 + 2 * k], h[135 + 2 * k]);
        // the packet itself, and the number before it
        sizes[mode as usize] = n.saturating_add(1).min(64);
    }
    let (mut p, mut count) = (20 + u32::from_le_bytes([h[16], h[17], h[18], h[19]]) as u64, 0);
    for _ in 0..64 {
        let c = read::<8>(s, p)?;
        p += 8;
        let n = u32::from_le_bytes([c[4], c[5], c[6], c[7]]) as u64;
        if &c[..4] == b"vrat" {
            let b = read::<8>(s, p)?;
            if b[..4] != [0; 4] {
                size = 0;
            }
            count = u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as u64;
        }
        if &c[..4] == b"data" {
            let end = s.len().min(p + n);
            if size > 64 || sizes == [0; 256] && size == 0 || end <= p || end - p > u32::MAX as u64 {
                return Err(Error::Bad("QCP sizes"));
            }
            let most = end - p;
            let mut t = stream(codec, rate, 1, 0, None, 160, 64)?;
            t.guess = 160 * if size > 0 { most / size as u64 } else { count.clamp(1, most) }.max(1);
            t.extra = Kind::new(codec, 0, 160).setup(rate);
            let reader = Calls { data: p, end, sizes, size: size as u8, pos: p, k: 0, marks: Vec::new() };
            return Ok((t, Box::new(reader)));
        }
        p += n.next_multiple_of(2);
    }
    Err(Error::Bad("no sound in QCP"))
}
