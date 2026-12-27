// SPDX-License-Identifier: MIT
//! Sound of workstations, of the Amiga and of games: a small head, then plain numbers or the ADPCM of that machine.
use crate::even::Kind;
use crate::more::pieces;
use crate::pcm::{Format, Kind as Pcm};
use crate::second::*;

fn plain(
    s: File,
    kind: Pcm,
    bits: u32,
    big_endian: bool,
    ch: u32,
    rate: u32,
    data: u64,
    total: Option<u64>,
) -> Res<Track> {
    let f = Format { kind, bytes: bits.div_ceil(8).min(8) as u8, big_endian, channels: ch.min(255) as u8 };
    if data >= s.len() {
        return Err(Error::Short);
    }
    let bits = if matches!(kind, Pcm::ALaw | Pcm::MuLaw) { 0 } else { bits as u8 };
    pieces(f, bits, rate, alloc::vec![(data, s.len() - data)], total.filter(|&n| n > 0))
}
pub(crate) fn is(name: &str, ending: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| e.eq_ignore_ascii_case(ending))
}
/// Two frames of a GameCube's streamed sound: the heads are written twice.
fn twice(h: &[u8]) -> bool {
    h.len() >= 4 && h[0] == h[2] && h[1] == h[3]
}
fn westwood(h: &[u8]) -> bool {
    h.get(16..20) == Some(&[0xaf, 0xde, 0, 0]) && matches!((h[10], h[11]), (0, 1) | (0..=3, 99))
}
pub(crate) fn known(h: &[u8], name: &str) -> bool {
    h.first() == Some(&0) && h.get(65..69) == Some(b"FSSD") && h.get(128..132) == Some(b"HCOM")
        || h.starts_with(b"NIST_1A")
        || h.starts_with(b"PVF1\n")
        || h.starts_with(b" paf\0\0\0\0")
        || h.starts_with(b"fap \0\0\0\0")
        || h.starts_with(b"ALawSoundFil")
        || h.starts_with(b"IMA_ADPCM_So")
        || matches!(h.get(..4), Some(b"XAI\0" | b"XAJ\0" | b"XA\0\0"))
        || matches!(h.get(..4), Some([0x64, 0xA3, 1..=4, 0] | [0, 1..=4, 0xA3, 0x64]))
        || h.starts_with(b"FORM") && matches!(h.get(8..12), Some(b"8SVX" | b"16SV"))
        || h.starts_with(b"RIFF") && h.get(8..12) == Some(b"CDXA")
        || h.starts_with(&SYNC)
        || h.starts_with(b"CRYO_APC")
        || h.starts_with(b"2BIT")
        || crate::sniff(h).is_none()
            && (is(name, "htk") && h.get(4..10).is_some_and(|b| b[0] == 0 && b[4] == 0 && b[5] == 2)
                || westwood(h)
                || is(name, "adp") && twice(h))
}
pub(crate) fn parse(s: File, name: &str, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<12>(s, 0)?;
    if h[0] == 0 && s.len() >= 132 && &read::<4>(s, 128)? == b"HCOM" && &read::<4>(s, 65)? == b"FSSD" {
        return hcom(s);
    }
    // DTK blocks have no magic. Their sound can contain the AUD chunk marker.
    if is(name, "adp") && twice(&h) && s.len() >= 256 && read::<256>(s, 0)?.chunks(32).all(twice) {
        return Kind::adpcm(23, 4, 32, 28).packed(1024).warm(4).track(48_000, 2, &[(0, s.len())], 0, None);
    }
    if s.len() >= 20 && westwood(&read::<20>(s, 0)?) {
        return aud(s);
    }
    match &h {
        b"NIST_1A\n   1" => nist(s),
        [b'N', b'I', b'S', b'T', ..] => nist(s),
        [b'P', b'V', b'F', ..] => pvf(s),
        [b' ', b'p', b'a', b'f', ..] | [b'f', b'a', b'p', b' ', ..] => paf(s),
        [b'A', b'L', ..] => plain(s, Pcm::ALaw, 8, true, 1, 8000, 32, None),
        [b'I', b'M', b'A', ..] => iss(s),
        [b'X', b'A', ..] => maxis(s),
        [b'F', ..] => svx(s, i),
        [b'C', b'R', ..] => cryo(s),
        [b'2', b'B', ..] => avr(s),
        [b'R', ..] | [0, 0xFF, ..] => disc(s, 0, i),
        [0x64, 0xA3, ..] | [0, _, 0xA3, ..] => ircam(s),
        _ if is(name, "htk") => {
            let step = u32::from_be_bytes([h[4], h[5], h[6], h[7]]);
            let count = u32::from_be_bytes([h[0], h[1], h[2], h[3]]);
            plain(s, Pcm::Int, 16, true, 1, 10_000_000 / step.max(1), 12, Some(count as u64))
        }
        _ => Err(Error::Unsupported("container")),
    }
}

/// Lines of names and values
fn nist(s: File) -> Res<Track> {
    let n = s.len().min(4096);
    let b = bytes(s, 0, n, 4096)?;
    let text = b.split(|&c| c == b'\n').map(|l| core::str::from_utf8(l).unwrap_or(""));
    let number = |v: &str| v.trim().parse::<u32>().unwrap_or(0);
    let mut lines = text.skip(1);
    let data = number(lines.next().unwrap_or("")) as u64;
    let (mut ch, mut rate, mut wide, mut bits, mut count, mut big, mut kind) = (1, 0, 0, 0, 0, false, Pcm::Int);
    for line in lines.take(256) {
        let mut words = line.split_ascii_whitespace();
        let (Some(key), Some(_), Some(v)) = (words.next(), words.next(), words.next()) else {
            if line.trim() == "end_head" {
                break;
            }
            continue;
        };
        match key {
            "channel_count" => ch = number(v),
            "sample_rate" => rate = number(v),
            "sample_n_bytes" => wide = number(v).min(8),
            "sample_sig_bits" => bits = number(v),
            "sample_count" => count = number(v),
            "sample_byte_format" => big = !v.starts_with('0'),
            "sample_coding" => {
                kind = match v {
                    "pcm" => Pcm::Int,
                    "ulaw" | "mu-law" => Pcm::MuLaw,
                    "alaw" => Pcm::ALaw,
                    // Shorten inside of it among them
                    _ => return Err(Error::Unsupported("packed NIST")),
                }
            }
            _ => {}
        }
    }
    let wide = if kind == Pcm::Int { wide.max(bits.div_ceil(8)).max(1) } else { 1 };
    plain(s, kind, wide * 8, big, ch, rate, data, Some(count as u64))
}
fn pvf(s: File) -> Res<Track> {
    let n = s.len().saturating_sub(5).min(64);
    let b = bytes(s, 5, n, 64)?;
    let end = b.iter().position(|&c| c == b'\n').ok_or(Error::Bad("PVF head"))?;
    let mut n = core::str::from_utf8(&b[..end]).unwrap_or("").split_ascii_whitespace().map(|v| v.parse().unwrap_or(0));
    let mut next = || n.next().unwrap_or(0);
    let (ch, rate, bits) = (next(), next(), next());
    plain(s, Pcm::Int, bits, true, ch, rate, 6 + end as u64, None)
}
/// Audio Visual Research, on the Atari ST
fn avr(s: File) -> Res<Track> {
    let h = read::<32>(s, 0)?;
    let word = |k: usize| u32::from_be_bytes([h[k], h[k + 1], h[k + 2], h[k + 3]]);
    let ch = 1 + (h[12] & 1) as u32;
    // The rate has three bytes, the one before them is a number of the Atari's own.
    let (rate, count) = (word(22) & 0xFF_FFFF, word(26));
    let kind = if h[16] == 0 && h[15] == 8 { Pcm::Unsigned } else { Pcm::Int };
    if !matches!(h[12..14], [0, 0] | [255, 255]) || !matches!(h[15], 8 | 16) || h[16] == 0 && h[15] == 16 {
        return Err(Error::Unsupported("this kind of AVR"));
    }
    plain(s, kind, h[15] as u32, true, ch, rate, 128, Some(count as u64))
}
fn paf(s: File) -> Res<Track> {
    let h = read::<28>(s, 0)?;
    let word = |k: usize| {
        let b = [h[4 * k], h[4 * k + 1], h[4 * k + 2], h[4 * k + 3]];
        if h[0] == b' ' {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        }
    };
    let bits = match word(4) {
        0 => 16,
        1 => 24,
        2 => 8,
        _ => return Err(Error::Bad("bits of PAF")),
    };
    let (big, ch, rate) = (word(2) == 0, word(5), word(3));
    if bits != 24 {
        return plain(s, Pcm::Int, bits, big, ch, rate, 2048, None);
    }
    if !(1..=8).contains(&ch) {
        return Err(Error::Bad("PAF channels"));
    }
    let blocks = s.len().saturating_sub(2048) / (32 * ch as u64);
    let mut t = stream(Codec::Pcm, rate, ch, 24, Some(blocks * 10), Paf24::BLOCKS as u32 * 10, 960 * ch)?;
    t.pcm = Some(Format { kind: Pcm::Int, bytes: 3, big_endian: false, channels: ch as u8 });
    Ok((t, Box::new(Paf24 { big, blocks, at: 0 })))
}
/// 24 bits of the same: for each channel in turn 32 bytes, which are ten numbers and two bytes that are not used. The bytes
/// stand as those of numbers of 32 bits do.
struct Paf24 {
    big: bool,
    blocks: u64,
    at: u64,
}
impl Paf24 {
    /// Blocks of all channels in a packet
    const BLOCKS: usize = 32;
}
impl Reader for Paf24 {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let (at, ch) = (self.at, t.channels as usize);
        let n = (self.blocks - at).min(Self::BLOCKS as u64) as usize;
        if n == 0 {
            return Ok(None);
        }
        let out = out.get_mut(..n * 30 * ch).ok_or(Error::Short)?;
        for (k, out) in out.chunks_exact_mut(30 * ch).enumerate() {
            let place = 2048 + (at + k as u64) * 32 * ch as u64;
            for c in 0..ch {
                let mut b = read::<32>(s, place + 32 * c as u64)?;
                if self.big {
                    b.as_chunks_mut::<4>().0.iter_mut().for_each(|w| w.reverse());
                }
                for (i, x) in b.as_chunks::<3>().0.iter().enumerate() {
                    out[(i * ch + c) * 3..][..3].copy_from_slice(x);
                }
            }
        }
        self.at += n as u64;
        packet(out.len(), at * 10, n as u32 * 10)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        self.at = if to >= t.length() { self.blocks } else { to / 10 };
        Ok(self.at * 10)
    }
}
fn ircam(s: File) -> Res<Track> {
    let h = read::<16>(s, 0)?;
    // Which way round the numbers are, only the number of channels tells surely.
    let big = u32::from_le_bytes([h[8], h[9], h[10], h[11]]) > 255;
    let word = |k: usize| {
        let b = [h[k], h[k + 1], h[k + 2], h[k + 3]];
        if big {
            u32::from_be_bytes(b)
        } else {
            u32::from_le_bytes(b)
        }
    };
    let (kind, bits) = match word(12) {
        1 => (Pcm::Int, 8),
        2 => (Pcm::Int, 16),
        3 => (Pcm::Int, 24),
        4 => (Pcm::Float, 32),
        8 => (Pcm::Float, 64),
        0x40004 => (Pcm::Int, 32),
        0x10001 => (Pcm::ALaw, 8),
        0x20001 => (Pcm::MuLaw, 8),
        _ => return Err(Error::Unsupported("this kind of IRCAM")),
    };
    plain(s, kind, bits, big, word(8), f32::from_bits(word(4)) as u32, 1024, None)
}

/// The Amiga's. One channel lies behind the other, and a byte may be two steps of a curve.
struct Svx {
    /// Places of the channels, and bytes of each
    from: [u64; 2],
    each: u64,
    ch: usize,
    /// Bytes of a number
    wide: usize,
    /// How far each step goes
    steps: Option<&'static [i8; 16]>,
    at: u64,
    last: [i8; 2],
    marks: Vec<[i8; 2]>,
}
const FIBONACCI: [i8; 16] = [-34, -21, -13, -8, -5, -3, -2, -1, 0, 1, 2, 3, 5, 8, 13, 21];
const DOUBLES: [i8; 16] = [-128, -64, -32, -16, -8, -4, -2, -1, 0, 1, 2, 4, 8, 16, 32, 64];
/// Frames of a packet
const PART: u64 = 1024;
impl Svx {
    fn frames(&self) -> u64 {
        if self.steps.is_some() {
            self.each.saturating_sub(2) * 2
        } else {
            self.each / self.wide as u64
        }
    }
}
impl Reader for Svx {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let n = self.frames().saturating_sub(self.at).min(PART) as usize;
        if n == 0 {
            return Ok(None);
        }
        let (ch, w) = (self.ch, self.wide);
        let mut b = [0; 2 * PART as usize];
        let out = out.get_mut(..n * ch * w).ok_or(Error::Short)?;
        if self.steps.is_some() && self.at / PART == self.marks.len() as u64 {
            self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.marks.push(self.last);
        }
        for c in 0..ch {
            if let Some(steps) = self.steps {
                let b = &mut b[..n.div_ceil(2)];
                s.read_full(self.from[c] + 2 + self.at / 2, b)?;
                for k in 0..n {
                    let step = b[k / 2] >> (4 * (1 - k % 2)) & 15;
                    self.last[c] = self.last[c].wrapping_add(steps[step as usize]);
                    out[k * ch + c] = self.last[c] as u8;
                }
            } else {
                let b = &mut b[..n * w];
                s.read_full(self.from[c] + self.at * w as u64, b)?;
                for (k, x) in b.iter().enumerate() {
                    out[(k / w * ch + c) * w + k % w] = *x;
                }
            }
        }
        let at = self.at;
        self.at += n as u64;
        packet(out.len(), at, n as u32)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let part = to.min(self.frames()) / PART;
        if to >= self.frames() {
            self.at = self.frames();
            return Ok(self.at);
        }
        self.at = part * PART;
        if self.steps.is_some() {
            let known = part.min(self.marks.len().saturating_sub(1) as u64);
            self.last = self.marks.get(known as usize).copied().unwrap_or(self.last);
            self.at = known * PART;
            let mut out = [0; 2 * PART as usize];
            while self.at < part * PART && self.next(s, t, &mut out)?.is_some() {}
        }
        Ok(self.at)
    }
}
fn svx(s: File, i: Option<&mut Info>) -> Res<Track> {
    let wide = if &read::<4>(s, 8)? == b"16SV" { 2 } else { 1 };
    let (mut p, mut rate, mut pack, mut ch, mut names) = (12, 0, 0, 1, Vec::new());
    for _ in 0..256 {
        let c = read::<8>(s, p)?;
        p += 8;
        let n = u32::from_be_bytes([c[4], c[5], c[6], c[7]]) as u64;
        match &c[..4] {
            b"VHDR" => {
                let h = read::<16>(s, p)?;
                (rate, pack) = (u16::from_be_bytes([h[12], h[13]]) as u32, h[15]);
            }
            b"CHAN" => ch = if read::<4>(s, p)? == [0, 0, 0, 6] { 2 } else { 1 },
            b"NAME" => names.push(("title", bytes(s, p, n.min(256), 256)?)),
            b"AUTH" => names.push(("artist", bytes(s, p, n.min(256), 256)?)),
            b"BODY" => {
                if let Some(i) = i {
                    words(i, &names.iter().map(|t| (t.0, &t.1[..])).collect::<Vec<_>>());
                }
                let each = n.min(s.len().saturating_sub(p)) / ch as u64;
                let steps = match (pack, wide) {
                    (0, _) => None,
                    (1, 1) => Some(&FIBONACCI),
                    (2, 1) => Some(&DOUBLES),
                    _ => return Err(Error::Unsupported("this kind of 8SVX")),
                };
                let from = [p, p + each];
                let mut first = [0; 2];
                for c in 0..ch as usize * steps.is_some() as usize {
                    first[c] = read::<2>(s, from[c])?[1] as i8;
                }
                let r = Svx { from, each, ch: ch as usize, wide, steps, at: 0, last: first, marks: Vec::new() };
                let frames = r.frames();
                let most = PART as u32 * ch * wide as u32;
                let mut t = stream(Codec::Pcm, rate, ch, 8 * wide as u8, Some(frames), PART as u32, most)?;
                t.pcm = Some(Format { kind: Pcm::Int, bytes: wide as u8, big_endian: true, channels: ch as u8 });
                return Ok((t, Box::new(r)));
            }
            _ => {}
        }
        p += n.next_multiple_of(2);
    }
    Err(Error::Bad("no sound in 8SVX"))
}

/// Maxis' games (SimCity 2000 and others)
fn maxis(s: File) -> Res<Track> {
    let h = read::<24>(s, 0)?;
    let (ch, rate) = (u16::from_le_bytes([h[10], h[11]]) as u32, u32::from_le_bytes([h[12], h[13], h[14], h[15]]));
    if !(1..=2).contains(&ch) {
        return Err(Error::Bad("XA channels"));
    }
    let total = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64 / (2 * ch as u64);
    let kind = Kind::adpcm(29, 4, 15 * ch, 28).warm(8);
    kind.track(rate, ch, &[(24, s.len().saturating_sub(24))], 0, Some(total))
}
/// Funcom's games: a head of words
fn iss(s: File) -> Res<Track> {
    let n = s.len().min(256);
    let b = bytes(s, 0, n, 256)?;
    let mut words = b.split(|&c| c == b' ');
    // Splitting keeps the last byte before the data, and only spaces stand between.
    let mut at = 0;
    let mut n = [0u32; 10];
    for k in 0..10 {
        let w = words.next().ok_or(Error::Short)?;
        at += w.len() as u64 + 1;
        n[k] = core::str::from_utf8(w).ok().and_then(|w| w.parse().ok()).unwrap_or(0);
    }
    let (block, out, ch) = (n[1], n[3], if n[4] > 0 { 2 } else { 1 });
    let rate = 44_100 / n[6].max(1);
    let per = (block / ch).checked_sub(4).ok_or(Error::Bad("ISS block"))? * 2;
    let total = (out / ch) as u64;
    Kind::adpcm(32, 4, block, per).track(rate, ch, &[(at, s.len().saturating_sub(at))], 0, Some(total))
}
fn cryo(s: File) -> Res<Track> {
    let h = read::<32>(s, 0)?;
    let word = |k: usize| u32::from_le_bytes([h[k], h[k + 1], h[k + 2], h[k + 3]]);
    let ch = if word(28) > 0 { 2 } else { 1 };
    let kind = Kind::stream(33, 4, ch, 2).extra(&h[20..28]);
    kind.track(word(16), ch, &[(32, s.len() - 32)], 0, Some(word(12) as u64))
}

/// The data fork of a Macintosh sound. The first byte is a sample in its own right.
/// The count excludes both the padding of the final word and the resource fork.
fn hcom(s: File) -> Res<Track> {
    let h = read::<152>(s, 0)?;
    let word = |at: usize| u32::from_be_bytes([h[at], h[at + 1], h[at + 2], h[at + 3]]);
    let end = 128 + word(83) as u64;
    let size = word(132) as u64;
    let delta = word(140);
    let div = word(144);
    let n = u16::from_be_bytes([h[148], h[149]]) as usize;
    let start = 152 + 4 * n as u64;
    if !(3..=511).contains(&n)
        || !(1..=4).contains(&div)
        || delta > 1
        || end > s.len()
        || end < start
        || size > 1 + 8 * (end - start)
    {
        return Err(Error::Bad("HCOM head"));
    }
    let table = bytes(s, 150, 4 * n as u64, 2044)?;
    let mut tree = Vec::new();
    tree.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    for node in table.as_chunks::<4>().0 {
        let l = u16::from_be_bytes([node[0], node[1]]);
        let r = u16::from_be_bytes([node[2], node[3]]);
        if l == 65535 && !tree.is_empty() || (l as usize) < n && (r as usize) < n {
            tree.push([l, r]);
        } else {
            return Err(Error::Bad("HCOM tree"));
        }
    }
    let first = read::<1>(s, start - 1)?[0];
    let mut t = stream(Codec::Pcm, 22050 / div, 1, 8, Some(size), 1024, 1024)?;
    t.pcm = Some(Format { kind: Pcm::Unsigned, bytes: 1, big_endian: false, channels: 1 });
    Ok((
        t,
        Box::new(Hcom {
            tree,
            first,
            delta: delta != 0,
            start,
            end,
            pos: start,
            at: 0,
            last: first,
            bits: 0,
            left: 0,
            page: [0; 512],
            available: 0,
        }),
    ))
}
struct Hcom {
    tree: Vec<[u16; 2]>,
    first: u8,
    delta: bool,
    start: u64,
    end: u64,
    pos: u64,
    at: u64,
    last: u8,
    bits: u8,
    left: u8,
    page: [u8; 512],
    available: usize,
}
impl Reader for Hcom {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let count = (t.length() - self.at).min(1024) as usize;
        if count == 0 {
            return Ok(None);
        }
        for v in out.get_mut(..count).ok_or(Error::Short)? {
            if self.at != 0 {
                let mut node = 0;
                let mut depth = 0;
                while self.tree[node][0] != 65535 {
                    depth += 1;
                    if depth > 32 {
                        return Err(Error::Bad("HCOM depth"));
                    }
                    if self.left == 0 {
                        if self.pos >= self.end {
                            return Err(Error::Short);
                        }
                        if self.available == 0 {
                            let n = (self.end - self.pos).min(self.page.len() as u64) as usize;
                            s.read_full(self.pos, &mut self.page[512 - n..])?;
                            self.available = n;
                        }
                        self.bits = self.page[512 - self.available];
                        self.available -= 1;
                        self.left = 8;
                        self.pos += 1;
                    }
                    self.left -= 1;
                    node = self.tree[node][((self.bits >> self.left) & 1) as usize] as usize;
                }
                let x = self.tree[node][1] as u8;
                self.last = if self.delta { self.last.wrapping_add(x) } else { x };
            }
            *v = self.last;
            self.at += 1;
        }
        packet(count, self.at - count as u64, count as u32)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        if to >= t.length() {
            self.at = t.length();
            return Ok(self.at);
        }
        (self.at, self.pos, self.last, self.left, self.available) = (0, self.start, self.first, 0, 0);
        Ok(0)
    }
}

/// Westwood's games: pieces with their size before them, one curve through all of them
struct Aud {
    pos: u64,
    at: u64,
    /// Frames of a byte, zero for independently packed SND1 blocks
    per: u64,
}
impl Reader for Aud {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.pos + 8 >= s.len() {
            return Ok(None);
        }
        let h = read::<8>(s, self.pos)?;
        let n = u16::from_le_bytes([h[0], h[1]]) as usize;
        if h[4..] != [0xAF, 0xDE, 0, 0] || n == 0 {
            return Ok(None);
        }
        if self.per == 0 {
            let frames = u16::from_le_bytes([h[2], h[3]]) as u32;
            if frames == 0 || frames > 16384 {
                return Err(Error::Bad("SND1 size"));
            }
            let b = out.get_mut(..n + 4).ok_or(Error::Short)?;
            b[..4].copy_from_slice(&[h[2], h[3], h[0], h[1]]);
            s.read_full(self.pos + 8, &mut b[4..])?;
            self.pos += 8 + n as u64;
            self.at += frames as u64;
            return packet(n + 4, self.at - frames as u64, frames);
        }
        s.read_full(self.pos + 8, out.get_mut(..n).ok_or(Error::Short)?)?;
        let at = self.at;
        self.pos += 8 + n as u64;
        self.at += n as u64 * self.per;
        packet(n, at, (n as u64 * self.per) as u32)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        if self.per == 0 && to >= t.length() {
            self.pos = s.len();
            self.at = t.length();
            return Ok(self.at);
        }
        // IMA needs all its predecessors. SND1 starts afresh at every block.
        (self.pos, self.at) = (12, 0);
        if self.per == 0 {
            while self.at < to && self.pos + 8 < s.len() {
                let h = read::<8>(s, self.pos)?;
                let bytes = u16::from_le_bytes([h[0], h[1]]) as u64;
                let frames = u16::from_le_bytes([h[2], h[3]]) as u64;
                if h[4..] != [0xaf, 0xde, 0, 0] || bytes == 0 || !(1..=16384).contains(&frames) || self.at + frames > to
                {
                    break;
                }
                self.pos += bytes + 8;
                self.at += frames;
            }
        }
        Ok(self.at)
    }
}
fn aud(s: File) -> Res<Track> {
    let h = read::<20>(s, 0)?;
    let ch = 1 + (h[10] & 1) as u32;
    if h[16..] != [0xAF, 0xDE, 0, 0] {
        return Err(Error::Bad("AUD head"));
    }
    let rate = u16::from_le_bytes([h[0], h[1]]) as u32;
    let size = u32::from_le_bytes([h[6], h[7], h[8], h[9]]) as u64;
    if h[11] == 1 {
        let t = stream(Codec::Snd1, rate, 1, 8, Some(size), 16384, 16388)?;
        return Ok((t, Box::new(Aud { pos: 12, at: 0, per: 0 })));
    }
    let total = size / (2 * ch as u64);
    let mut t = stream(Codec::Adpcm, rate, ch, 0, None, 16384, 8192)?;
    t.guess = total.max(1);
    t.extra = Kind::adpcm(15, 4, 0, 1).setup(rate);
    Ok((t, Box::new(Aud { pos: 12, at: 0, per: 2 / ch as u64 })))
}

/// A sector of a CD with its head, and what a PlayStation plays from it: 18 groups of 128 bytes
const SYNC: [u8; 12] = [0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0];
const SECTOR: u64 = 2352;
struct Disc {
    data: u64,
    sectors: u64,
    /// File, channel and coding of the sound: others may lie between
    id: [u8; 3],
    per: u64,
    /// Sectors from one to the next, if it is always the same way
    step: u64,
    first: u64,
    k: u64,
    at: u64,
}
fn sector(s: File, at: u64) -> Res<Option<[u8; 3]>> {
    let h = read::<24>(s, at)?;
    // a sound in the second form, in real time
    Ok((h[..12] == SYNC && h[18] & 0x0E == 4).then_some([h[16], h[17], h[19]]))
}
impl Reader for Disc {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        while self.k < self.sectors {
            let at = self.data + self.k * SECTOR;
            self.k += 1;
            if sector(s, at)? == Some(self.id) {
                s.read_full(at + 24, out.get_mut(..2304).ok_or(Error::Short)?)?;
                self.at += self.per;
                return packet(2304, self.at - self.per, self.per as u32);
            }
        }
        Ok(None)
    }
    fn seek(&mut self, s: File, _: &Stream, to: u64) -> Res<u64> {
        let n = (to / self.per).saturating_sub(1).min(self.sectors);
        if self.step > 0 {
            self.k = (self.first + n * self.step).min(self.sectors);
            self.at = n * self.per;
            return Ok(self.at);
        }
        (self.k, self.at) = (self.first, 0);
        let mut left = n;
        while left > 0 && self.k < self.sectors {
            left -= (sector(s, self.data + self.k * SECTOR)? == Some(self.id)) as u64;
            self.k += 1;
        }
        self.at = (n - left) * self.per;
        Ok(self.at)
    }
}
pub(crate) fn xa(h: &[u8]) -> bool {
    h.starts_with(&SYNC) || h.starts_with(b"RIFF") && h.get(8..12) == Some(b"CDXA")
}
pub(crate) fn has_picture(s: File) -> Res<bool> {
    let start = if &read::<4>(s, 0)? == b"RIFF" { 44 } else { 0 };
    if s.len() < start + 2336 {
        return Ok(false);
    }
    let (offset, step) = if read::<12>(s, start)? == SYNC { (16, 2352) } else { (0, 2336) };
    for k in 0..((s.len() - start) / step).min(256) {
        let h = read::<16>(s, start + offset + k * step)?;
        if matches!(h[2] & 14, 2 | 8) && h[8..12] == [0x60, 1, 1, 0x80] {
            return Ok(true);
        }
    }
    Ok(false)
}
pub(crate) fn disc(s: File, index: usize, info: Option<&mut Info>) -> Res<Track> {
    let data = if &read::<4>(s, 0)? == b"RIFF" { 44 } else { 0 };
    let sectors = s.len().saturating_sub(data) / SECTOR;
    let mut found: Vec<u64> = Vec::new();
    let mut channels = Vec::new();
    // Interleaved programmes are identified by file, channel and coding.
    // Bound discovery to the first 512 sectors, like the old rate estimate.
    for k in 0..sectors.min(512) {
        let Some(x) = sector(s, data + k * SECTOR)? else { continue };
        if !channels.contains(&x) && channels.len() < 32 {
            channels.push(x)
        }
        if channels.get(index) == Some(&x) {
            found.push(k);
        }
    }
    if let Some(i) = info.filter(|_| channels.len() > 1) {
        for c in &channels {
            i.pieces.push(crate::Piece { title: alloc::format!("{} / {}", c[0], c[1]), ms: 0 })
        }
    }
    let (Some(&id), Some(&first)) = (channels.get(index), found.first()) else {
        return Err(Error::Unsupported("no sound in these sectors"));
    };
    if id[2] & 0x30 != 0 {
        return Err(Error::Unsupported("XA of 8 bits"));
    }
    let ch = 1 + (id[2] & 1) as u32;
    let rate = if id[2] & 4 > 0 { 18_900 } else { 37_800 };
    let step = found.get(1).map_or(1, |k| k - first);
    let even = found.windows(2).all(|w| w[1] - w[0] == step);
    let per = 18 * 28 * 8 / ch as u64;
    let count = if even { (sectors - first).div_ceil(step) } else { sectors * found.len() as u64 / sectors.min(512) };
    let mut t = stream(Codec::Adpcm, rate, ch, 0, None, per as u32, 2304)?;
    t.guess = (count * per).max(1);
    t.extra = Kind::adpcm(16, 4, 128, 224 / ch).setup(rate);
    let r = Disc { data, sectors, id, per, step: if even { step } else { 0 }, first, k: first, at: 0 };
    Ok((t, Box::new(r)))
}

#[cfg(test)]
#[test]
fn paris_with_24_bits() {
    let number = |k: u32, c: u32| (k * 70_001 + c * 5_000_003) & 0xFF_FFFF;
    for (big, ch) in [(false, 1), (true, 2), (false, 3)] {
        let word = |n: u32| if big { n.to_be_bytes() } else { n.to_le_bytes() };
        let mut b = if big { *b" paf" } else { *b"fap " }.to_vec();
        b.extend([0, !big as u32, 48_000, 1, ch, 0].into_iter().flat_map(word));
        b.resize(2048, 0);
        for block in 0..70 {
            for c in 0..ch {
                let mut one =
                    (0..10).flat_map(|k| number(block * 10 + k, c).to_le_bytes()[..3].to_vec()).collect::<Vec<_>>();
                one.extend([0xEE; 2]);
                b.extend(one.chunks(4).flat_map(|w| word(u32::from_le_bytes(w.try_into().unwrap()))));
            }
        }
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(b.clone())), "a.paf").unwrap();
        let s = d.stream().clone();
        assert_eq!((s.channels as u32, s.rate, s.bits, s.frames), (ch, 48_000, 24, Some(700)));
        let mut out = alloc::vec![0; s.packet_bytes as usize];
        for to in [0, 333] {
            let mut at = d.seek(to).unwrap() as u32;
            assert!(at as u64 <= to && to < at as u64 + 10);
            while let Some(p) = d.next(&mut out).unwrap() {
                assert_eq!(p.at, at as u64);
                for frame in out[..p.len].chunks_exact(3 * ch as usize) {
                    for (c, x) in frame.chunks_exact(3).enumerate() {
                        assert_eq!(u32::from_le_bytes([x[0], x[1], x[2], 0]), number(at, c as u32), "{at}");
                    }
                    at += 1;
                }
            }
            assert_eq!(at, 700);
        }
        assert!(crate::open(Box::new(alloc::sync::Arc::new(b[..2050].to_vec())), "a.paf").is_err());
    }
}
#[cfg(test)]
#[test]
fn heads_of_two_that_few_know() {
    let mut htk = alloc::vec![0, 0, 0, 50, 0, 0, 3, 0x8B, 0, 2, 0, 0];
    htk.extend((0..100).map(|k| k as u8));
    let mut avr = b"2BIT".to_vec();
    avr.extend([0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 0, 16, 255, 255, 0, 0, 255, 255, 0, 0, 0x2B, 0x11, 0, 0, 0, 25]);
    avr.resize(128, 0);
    avr.extend((0..100).map(|k| k as u8));
    for (file, name, ch, rate) in [(htk, "a.htk", 1, 11025), (avr, "a.avr", 2, 11025)] {
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(file)), name).unwrap();
        let s = d.stream();
        assert_eq!((s.channels, s.rate, s.frames), (ch, rate, Some(50 / ch as u64)), "{name}");
        let f = s.pcm.unwrap();
        assert!(f.big_endian && f.bytes == 2);
        let mut out = alloc::vec![0; 8192];
        let p = d.next(&mut out).unwrap().unwrap();
        assert_eq!((&out[..4], p.frames), (&[0, 1, 2, 3][..], 50 / ch as u32), "{name}");
    }
}

#[test]
fn gamecube_blocks_can_contain_a_westwood_marker() {
    // The first four bytes of every block are two copies of its predictor settings.
    // The remaining nibbles are sound, even when they spell part of an AUD header.
    let mut bytes = alloc::vec![0; 1024];
    for block in bytes.chunks_exact_mut(32) {
        block[..4].copy_from_slice(&[1, 1, 1, 1]);
    }
    bytes[10..12].copy_from_slice(&[0, 1]);
    bytes[16..20].copy_from_slice(&[0xaf, 0xde, 0, 0]);
    let mut src = alloc::sync::Arc::new(bytes);
    let info = crate::probe(&mut src, "test.adp").unwrap();
    assert_eq!((info.codec, info.rate, info.channels), (Some(Codec::Adpcm), 48_000, 2));
    let mut d = crate::open(Box::new(src), "test.adp").unwrap();
    assert_eq!((d.stream().codec, d.stream().rate), (Codec::Adpcm, 48_000));
    assert_eq!(d.next(&mut [0; 1024]).unwrap().unwrap().frames, 32 * 28);
}
