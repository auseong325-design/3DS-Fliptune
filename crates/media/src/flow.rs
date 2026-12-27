// SPDX-License-Identifier: MIT
//! Rare lossless files without places to jump to (Shorten, OSQ, WavArc, Bonk, ACM): they can only be read from the
//! beginning, and only the decoder counts. Then two with frames that can be found: RKA and TwinVQ.
use crate::second::*;

struct Flow {
    data: u64,
    end: u64,
    pos: u64,
    at: u64,
}
impl Reader for Flow {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let len = (self.end - self.pos).min(out.len() as u64);
        if len == 0 {
            return Ok(None);
        }
        s.read_full(self.pos, &mut out[..len as usize])?;
        // about here
        let way = (self.pos - self.data) as u128 * t.length() as u128 / (self.end - self.data) as u128;
        let at = if self.pos == self.data { 0 } else { (way as u64).max(self.at + 1) };
        (self.pos, self.at) = (self.pos + len, at);
        packet(len as usize, at, 0)
    }
    fn seek(&mut self, _: File, _: &Stream, _: u64) -> Res<u64> {
        (self.pos, self.at) = (self.data, 0);
        Ok(0)
    }
}
/// So far the head of a Bonk file is looked for.
const BONK_TEXT: u64 = 1 << 16;

struct Form {
    codec: Codec,
    rate: u32,
    ch: u32,
    bits: u8,
    frames: u64,
    /// The most frames at once
    most: u32,
    /// Stands before the extra data
    word: u32,
}
fn flow(s: File, f: Form, data: u64, extra: &[u8]) -> Res<Track> {
    let mut t = stream(f.codec, f.rate, f.ch, f.bits, Some(f.frames), f.most, 4096)?;
    t.guess = f.frames;
    t.extra = [&[0; 4][..], &[f.bits, 0, 0, 0], &f.word.to_le_bytes(), extra].concat();
    let end = s.len();
    if data >= end {
        return Err(Error::Short);
    }
    Ok((t, Box::new(Flow { data, end, pos: data, at: 0 })))
}

/// Bits from the highest down. Behind the end there are only zeros.
struct Bits<'a>(&'a [u8], usize);
impl Bits<'_> {
    fn bit(&mut self) -> u32 {
        let b = self.0.get(self.1 / 8).copied().unwrap_or(0) >> (7 - self.1 % 8) & 1;
        self.1 += 1;
        b as u32
    }
    /// A number of Shorten: the upper part as zeros before a one, then `low` bits
    fn small(&mut self, low: u32) -> Res<u32> {
        let mut v = 0;
        while self.bit() == 0 {
            v += 1;
            if self.1 > self.0.len() * 8 {
                return Err(Error::Short);
            }
        }
        for _ in 0..low {
            v = v << 1 | self.bit();
        }
        Ok(v)
    }
    fn large(&mut self) -> Res<u32> {
        let n = self.small(2)?;
        if n > 31 {
            return Err(Error::Bad("Shorten number"));
        }
        self.small(n)
    }
}
/// Rate, channels, bits and frames from the head of a WAV that was packed with its sound
fn wave_head(b: &[u8]) -> Res<(u32, u32, u8, u64)> {
    let mut r = Rd::new(b);
    if r.take(4)? != b"RIFF" {
        return Err(Error::Unsupported("packed sound that was no WAV"));
    }
    r.skip(8)?;
    let (mut rate, mut ch, mut bits, mut block) = (0, 0, 0, 0);
    loop {
        let (id, n) = (r.array::<4>()?, r.u32le()?);
        if id == *b"data" && block > 0 {
            return Ok((rate, ch, bits, (n / block) as u64));
        }
        let b = r.take(n as usize)?;
        if id == *b"fmt " {
            let mut r = Rd::new(b);
            r.skip(2)?;
            (ch, rate) = (r.u16le()? as u32, r.u32le()?);
            r.skip(4)?;
            (block, bits) = (r.u16le()? as u32, r.u16le()?.min(64) as u8);
        }
    }
}
fn shorten(s: File) -> Res<Track> {
    let mut b = [0; 2048];
    let n = s.read_at(0, &mut b)?;
    let mut r = Bits(b.get(5..n).ok_or(Error::Short)?, 0);
    let _kind = r.large()?;
    let (ch, size) = (r.large()?, r.large()?);
    for _ in 0..3 {
        r.large()?;
    }
    if r.small(2)? != 9 {
        return Err(Error::Unsupported("Shorten without a head"));
    }
    let len = r.small(5)?.min(1024);
    let mut head = Vec::new();
    for _ in 0..len {
        head.push(r.small(8)? as u8);
    }
    let (rate, have, bits, frames) = wave_head(&head)?;
    if have != ch || !(1..=65535).contains(&size) {
        return Err(Error::Bad("Shorten head"));
    }
    flow(s, Form { codec: Codec::Shorten, rate, ch, bits, frames, most: size, word: 0 }, 0, &[])
}
fn osq(s: File) -> Res<Track> {
    let h = bytes(s, 8, 48, 48)?;
    let long = |at: usize| u32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    // the head of the WAV follows, up to its sound
    let mut p = 68;
    for _ in 0..64 {
        let c = read::<8>(s, p)?;
        p += 8;
        if &c[..4] == b"data" {
            let most = u16::from_le_bytes([h[8], h[9]]) as u32;
            let form = Form {
                codec: Codec::Osq,
                rate: long(4),
                ch: h[3] as u32,
                bits: h[2],
                frames: long(16) as u64,
                most,
                word: 0,
            };
            return flow(s, form, p, &h);
        }
        p += u32::from_le_bytes([c[4], c[5], c[6], c[7]]) as u64;
    }
    Err(Error::Bad("OSQ head"))
}
/// The name of the file stands before everything.
pub(crate) fn arc(h: &[u8]) -> bool {
    let n = h.first().map_or(0, |&n| n as usize);
    n > 0
        && h.get(n + 1) == Some(&0)
        && matches!(h.get(n + 2..n + 6), Some(b"0CPY" | b"1DIF" | b"2SLP" | b"3NLP" | b"4ALP" | b"5ELP"))
}
fn wavarc(s: File) -> Res<Track> {
    let at = read::<1>(s, 0)?[0] as u64 + 2;
    let word = u32::from_le_bytes(read(s, at)?);
    let mut n = 0;
    let mut b = [0; 1024];
    while n < b.len() {
        match s.read_at(at + 4 + n as u64, &mut b[n..])? {
            0 => break,
            k => n += k,
        }
    }
    let b = &b[..n];
    let (rate, ch, bits, frames) = wave_head(b.get(16..).ok_or(Error::Short)?)?;
    let len = u32::from_le_bytes([b[32], b[33], b[34], b[35]]).min(64) as usize;
    let extra = b.get(..36 + len).ok_or(Error::Short)?;
    // `wave_head` has seen that it is there
    let data = b.windows(4).position(|w| w == b"data").ok_or(Error::Short)? as u64;
    flow(s, Form { codec: Codec::WavArc, rate, ch, bits, frames, most: 640, word }, at + 4 + data + 8, extra)
}
/// The sign with the version behind it. The encoder writes artist, title and a comment before it, as text.
const BONK: &[u8] = b"\0BONK\0";
pub(crate) fn bonk(s: File, i: Option<&mut Info>) -> Res<Track> {
    let far = s.len().min(BONK_TEXT);
    let text = bytes(s, 0, far, BONK_TEXT as u32)?;
    let at = text.windows(BONK.len()).position(|w| w == BONK).ok_or(Error::Bad("Bonk without a head"))?;
    if let Some(i) = i {
        let said = |line: &[u8]| {
            let colon = line.iter().position(|&c| c == b':')?;
            let key = match &line[..colon] {
                b"Artist" => "artist",
                b"Title" => "title",
                _ => return None,
            };
            Some((key, colon + 1))
        };
        let lines = text[..at].split(|&c| c == b'\n');
        words(i, &lines.filter_map(|l| said(l).map(|(key, n)| (key, &l[n..]))).collect::<Vec<_>>());
    }
    let x = read::<17>(s, at as u64 + 5)?;
    let long = |at: usize| u32::from_le_bytes([x[at], x[at + 1], x[at + 2], x[at + 3]]);
    let ch = x[9] as u32;
    let frames = long(1) as u64 / ch.max(1) as u64;
    let most = x[14] as u32 * u16::from_le_bytes([x[15], x[16]]) as u32;
    let form = Form { codec: Codec::Bonk, rate: long(5), ch, bits: 16, frames, most, word: 0 };
    flow(s, form, at as u64 + 22, &x)
}
fn acm(s: File) -> Res<Track> {
    let h = read::<14>(s, 0)?;
    let ch = u16::from_le_bytes([h[8], h[9]]) as u32;
    let rate = u16::from_le_bytes([h[10], h[11]]) as u32;
    let frames = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64 / ch.max(1) as u64;
    // a block, and the decoder takes none of more than 2^20 numbers
    let block = (h[12] as u32 >> 4 | (h[13] as u32) << 4) << (h[12] & 15);
    let most = block.div_ceil(ch.max(1));
    flow(s, Form { codec: Codec::Acm, rate, ch, bits: 16, frames, most, word: 0 }, 14, &h)
}

struct Rka {
    /// Where the frames begin, and the end of the last one
    places: Vec<u32>,
    per: u32,
    k: usize,
}
impl Reader for Rka {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let k = self.k;
        let Some(&[at, end]) = self.places.get(k..k + 2) else { return Ok(None) };
        s.read_full(at as u64, out.get_mut(..(end - at) as usize).ok_or(Error::Short)?)?;
        self.k += 1;
        let at_frame = k as u64 * self.per as u64;
        let frames = t.length().saturating_sub(at_frame).min(self.per as u64) as u32;
        packet((end - at) as usize, at_frame, frames)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        let last = self.places.len() - 1;
        self.k = if to >= t.length() { last } else { (to / self.per as u64).min(last as u64) as usize };
        Ok((self.k as u64 * self.per as u64).min(t.length()))
    }
}
fn rka(s: File, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<20>(s, 0)?;
    let long = |at: usize| u32::from_le_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    let (ch, bits, table) = (h[12] as u32, h[13], long(16) as u64);
    if !(1..=2).contains(&ch) || !matches!(bits, 8 | 16) || table < 20 {
        return Err(Error::Bad("RKA head"));
    }
    let wide = ch * bits as u32 / 8;
    let size = s.len();
    crate::apev2::read_end(s, size, i)?;
    let count = long(4).div_ceil(131_072) as usize;
    let sizes = bytes(s, table, (count as u64 * 3).min(size.saturating_sub(table)), 1 << 17)?;
    let mut places = alloc::vec![20u32];
    let mut most = 1;
    for c in sizes.chunks_exact(3) {
        let at = places[places.len() - 1];
        let n = u32::from_le_bytes([c[0], c[1], c[2], 0]);
        // the last one goes up to the table
        let n = if n == 0 { (table as u32).saturating_sub(at) } else { n };
        if n == 0 || at as u64 + n as u64 > table {
            break;
        }
        most = most.max(n);
        places.push(at + n);
    }
    let per = 131_072 / wide;
    let all = (long(4) / wide) as u64;
    let mut t =
        stream(Codec::Rka, long(8), ch, bits, Some(all.min((places.len() - 1) as u64 * per as u64)), per, most)?;
    t.extra = [&[0; 4][..], &[bits, 0, 0, 0], &[0; 4], &h[..16]].concat();
    Ok((t, Box::new(Rka { places, per, k: 0 })))
}

/// Frames of a certain number of bits, one directly behind the other: the packet tells how many bits of its first byte
/// belong to the one before, and brings that byte again.
struct Vqf {
    data: u64,
    end: u64,
    /// Bits of a frame, and frames of sound in it
    bits: u64,
    per: u32,
    k: u64,
}
impl Reader for Vqf {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let k = self.k;
        let (from, to) = (k * self.bits, (k + 1) * self.bits);
        let (first, last) = (self.data + from / 8, self.data + to.div_ceil(8));
        if last > self.end {
            return Ok(None);
        }
        let len = (last - first) as usize;
        let out = out.get_mut(..len + 2).ok_or(Error::Short)?;
        s.read_full(first, &mut out[2..])?;
        let skip = (from % 8) as u8;
        (out[0], out[1]) = (8, 0);
        if skip > 0 {
            (out[0], out[1]) = (skip, out[2]);
            out.copy_within(3.., 2);
        }
        let len = len + if skip > 0 { 1 } else { 2 };
        self.k += 1;
        packet(len, k * self.per as u64, 0)
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        self.k = (to / self.per as u64).min((self.end - self.data) * 8 / self.bits).saturating_sub(3);
        Ok(self.k * self.per as u64)
    }
}
fn vqf(s: File, i: Option<&mut Info>) -> Res<Track> {
    let mut p = 16;
    let mut comm = [0; 12];
    let mut texts = Vec::new();
    for _ in 0..256 {
        let h = read::<8>(s, p)?;
        p += 8;
        let n = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as u64;
        let key = match &h[..4] {
            b"DATA" => {
                p -= 4; // no size
                break;
            }
            b"COMM" => {
                comm = read(s, p)?;
                None
            }
            b"NAME" => Some("title"),
            b"AUTH" | b"SING" => Some("artist"),
            b"MUSC" => Some("composer"),
            b"GENR" => Some("genre"),
            b"TRCK" => Some("track"),
            b"YEAR" => Some("year"),
            _ => None,
        };
        if let (Some(key), 1..=512) = (key, n) {
            texts.push((key, bytes(s, p, n, 512)?));
        }
        p = p.checked_add(n).ok_or(Error::Short)?;
    }
    if let Some(i) = i {
        words(i, &texts.iter().map(|t| (t.0, &t.1[..])).collect::<Vec<_>>());
    }
    let v = |at: usize| u32::from_be_bytes([comm[at], comm[at + 1], comm[at + 2], comm[at + 3]]);
    let (ch, kbps, flag) = (v(0).saturating_add(1), v(4), v(8));
    let rate = match flag {
        44 => 44_100,
        22 => 22_050,
        11 => 11_025,
        n @ 1..=48 => n * 1000,
        _ => return Err(Error::Bad("TwinVQ rate")),
    };
    if !(1..=2).contains(&ch) {
        return Err(Error::Bad("TwinVQ channels"));
    }
    let per = match (rate / 1000, kbps / ch) {
        (11, 8 | 10) | (8, 8) | (22, 32) => 512,
        (16, 16) | (22, 20 | 24) => 1024,
        (44, 40 | 48) => 2048,
        _ => return Err(Error::Unsupported("this kind of TwinVQ")),
    };
    let bits = kbps as u64 * 1000 * per as u64 / rate as u64;
    let end = s.len();
    let mut t = stream(Codec::TwinVq, rate, ch, 0, None, 2 * per, (bits / 8 + 4) as u32)?;
    t.guess = end.saturating_sub(p) * 8 / bits * per as u64;
    t.extra = [&[0; 8][..], &(kbps * 1000).to_le_bytes(), &comm].concat();
    if t.guess == 0 {
        return Err(Error::Short);
    }
    Ok((t, Box::new(Vqf { data: p, end, bits, per, k: 0 })))
}

pub(crate) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    match &read::<4>(s, 0)? {
        b"ajkg" => shorten(s),
        b"OSQ " => osq(s),
        b"RKA7" => rka(s, i),
        b"TWIN" => vqf(s, i),
        b"\0BON" => bonk(s, i),
        b"\x97\x28\x03\x01" => acm(s),
        _ => wavarc(s),
    }
}
