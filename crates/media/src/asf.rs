// SPDX-License-Identifier: MIT
use crate::second::*;
use alloc::string::{String, ToString};
/// So many bytes of damaged packets are passed over, then the song is at its end.
const LOST: u32 = 4 << 20;
fn utf(b: &[u8]) -> String {
    char::decode_utf16(b.as_chunks::<2>().0.iter().map(|v| u16::from_le_bytes([v[0], v[1]])).take_while(|v| *v != 0))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}
fn tags(s: File, i: &mut Info, mut p: u64, end: u64, kind: u32) -> Res<()> {
    if kind == 0x75b22633 {
        let a = read::<10>(s, p)?;
        let mut r = Rd::new(&a);
        p += 10;
        for k in ["title", "artist"] {
            let len = r.u16le()? as u64;
            if p + len > end {
                return Err(Error::Short);
            }
            if len <= 4096 {
                crate::apev2::field_value(i, k, &utf(&bytes(s, p, len, 4096)?))
            }
            p += len
        }
        return Ok(());
    }
    let count = u16::from_le_bytes(read(s, p)?);
    p += 2;
    for _ in 0..count.min(256) {
        let (key, ty, len) = if kind == 0xd2d0a440 {
            let n = u16::from_le_bytes(read(s, p)?) as u64;
            p += 2;
            let key = utf(&bytes(s, p, n, 512)?);
            p += n;
            let b = read::<4>(s, p)?;
            p += 4;
            let mut r = Rd::new(&b);
            (key, r.u16le()?, r.u16le()? as u32)
        } else {
            let b = read::<12>(s, p)?;
            p += 12;
            let mut r = Rd::new(&b[4..]);
            let n = r.u16le()? as u64;
            let key = utf(&bytes(s, p, n, 512)?);
            p += n;
            (key, r.u16le()?, r.u32le()?)
        };
        if p + len as u64 > end {
            return Err(Error::Short);
        }
        if key.eq_ignore_ascii_case("WM/Picture") && len > 5 {
            let b = bytes(s, p, len.min(4096) as u64, 4096)?;
            let mut r = Rd::new(&b);
            let ty = r.u8()?;
            let n = r.u32le()?;
            for _ in 0..2 {
                while r.u16le()? != 0 {}
            }
            if n > 0 && n as u64 + r.at as u64 <= len as u64 && (ty == 3 || i.cover.len == 0) {
                i.cover = Place { at: p + r.at as u64, len: n, ..Default::default() }
            }
        } else if len <= 4096 {
            let b = bytes(s, p, len as u64, 4096)?;
            let mut r = Rd::new(&b);
            let v = match ty {
                0 => utf(&b),
                3 => r.u32le()?.to_string(),
                4 => r.u64le()?.to_string(),
                5 => r.u16le()?.to_string(),
                _ => String::new(),
            };
            crate::apev2::field_value(i, &key, &v)
        }
        p += len as u64
    }
    Ok(())
}
// ASF Audio Spread writes consecutive chunks down columns.
struct Spread {
    rows: usize,
    columns: usize,
    width: usize,
    buf: Vec<u8>,
}
impl Spread {
    fn restore(&mut self, b: &mut [u8]) -> Res<()> {
        if b.len() != self.rows * self.columns * self.width {
            return Err(Error::Bad("ASF spread size"));
        }
        self.buf.clear();
        self.buf.try_reserve_exact(b.len()).map_err(|_| Error::NoMemory)?;
        for row in 0..self.rows {
            for column in 0..self.columns {
                let p = (column * self.rows + row) * self.width;
                self.buf.extend_from_slice(&b[p..p + self.width]);
            }
        }
        b.copy_from_slice(&self.buf);
        Ok(())
    }
}
struct Audio {
    id: u8,
    bps: u32,
    t: Stream,
    unit: u32,
    frame: u32,
    borrows: bool,
    spread: Option<Spread>,
}
fn audio(s: File, p: u64, n: u64) -> Res<Option<Audio>> {
    if n < 72 || u32::from_le_bytes(read(s, p)?) != 0xf8699e40 {
        return Ok(None);
    }
    let b = read::<32>(s, p + 40)?;
    let mut r = Rd::new(&b);
    let size = r.u32le()?;
    let correction = r.u32le()?;
    let flags = r.u16le()?;
    if flags & 0x8000 != 0 {
        return Err(Error::Unsupported("ASF DRM"));
    }
    r.skip(4)?;
    let codec = match r.u16le()? {
        0x160 => Codec::Wma1,
        0x161 => Codec::Wma2,
        0x162 => Codec::WmaPro,
        0x163 => Codec::WmaLossless,
        10 => Codec::WmaVoice,
        // blocks that begin with all that is needed: cameras of 2000 wrote them
        2 | 0x11 => Codec::Adpcm,
        _ => return Ok(None),
    };
    if !codec.available() {
        return Ok(None);
    }
    let ch = r.u16le()?;
    let rate = r.u32le()?;
    let bps = r.u32le()?;
    let align = r.u16le()?;
    let bits = r.u16le()?;
    let cb = r.u16le()?;
    if size < 18 + cb as u32
        || size as u64 + 54 > n
        || align == 0
        || bits > 64
        || bps > 12_500_000
        || ch == 0
        || ch > 8
        || rate == 0
        || rate > 192000
        || cb > 4096
    {
        return Ok(None);
    }
    // WMA 1 and 2: frames in one of their blocks
    let old = match codec {
        Codec::Adpcm => {
            crate::even::tagged(u16::from_le_bytes([b[14], b[15]]), ch as u32, align as u32, bits as u32, &[]).ok()
        }
        _ => None,
    };
    let unit = match codec {
        Codec::Adpcm => match &old {
            Some(k) if k.per > 0 && k.block > 0 => k.per,
            _ => return Ok(None),
        },
        Codec::Wma1 | Codec::Wma2 if rate <= 16000 => 512,
        Codec::Wma1 | Codec::Wma2 if rate <= 22050 || codec == Codec::Wma1 && rate <= 32000 => 1024,
        Codec::Wma1 | Codec::Wma2 => 2048,
        _ => 0,
    };
    let mut t = stream(
        codec,
        rate,
        ch as u32,
        if codec == Codec::WmaLossless { bits.min(32) as u8 } else { 0 },
        None,
        if unit > 0 { 16 * unit } else { 65536 },
        (align as u32).max(65536),
    )?;
    if let Some(kind) = &old {
        t.extra = kind.setup(rate);
    } else {
        // dec_open consumes three little-endian words before the codec-private bytes.
        t.extra.try_reserve_exact(12 + cb as usize).map_err(|_| Error::NoMemory)?;
        for n in [align as u32, bits as u32, bps * 8] {
            t.extra.extend_from_slice(&n.to_le_bytes())
        }
        t.extra.resize(12 + cb as usize, 0);
        s.read_full(p + 72, &mut t.extra[12..])?;
    }
    // The others: frames in one of theirs, of which only the decoder sees how many a packet has.
    let frame = match codec {
        Codec::Adpcm => 1,
        Codec::WmaVoice => 480,
        Codec::WmaPro | Codec::WmaLossless => {
            let flags = t.extra.get(26).copied().unwrap_or(0);
            let usual = [16_000, 22_050, 48_000, 96_000].iter().fold(512, |n, &r| if rate > r { n * 2 } else { n });
            match flags & 6 {
                2 => usual * 2,
                4 => usual / 2,
                6 => usual / 4,
                _ => usual,
            }
        }
        _ => unit,
    };
    let borrows = old.is_none()
        && unit > 0
        && t.extra.get(if codec == Codec::Wma1 { 14 } else { 16 }).is_some_and(|flags| flags & 2 != 0);
    // The first block is the fade into the song. Encoders that borrow bits put another in front of it.
    t.start = if old.is_some() {
        0
    } else if borrows {
        2 * unit
    } else {
        unit
    };
    let mut spread = None;
    if correction >= 5
        && 54 + size as u64 + correction as u64 <= n
        && u32::from_le_bytes(read(s, p + 16)?) == 0xbfc3cd50
    {
        let b = read::<5>(s, p + 54 + size as u64)?;
        let columns = b[0] as usize;
        if columns > 1 {
            let len = u16::from_le_bytes([b[1], b[2]]) as usize;
            let width = u16::from_le_bytes([b[3], b[4]]) as usize;
            if width == 0 || len == 0 || !len.is_multiple_of(width) || len * columns > t.packet_bytes as usize {
                return Err(Error::Bad("ASF spread"));
            }
            spread = Some(Spread { rows: len / width, columns, width, buf: Vec::new() });
        }
    }
    Ok(Some(Audio { id: flags as u8 & 127, bps, t, unit, frame, borrows, spread }))
}
/// The sound that is described at the beginning of `s`, and the frames of a block if they are always the same
pub(crate) fn plain(s: File, n: u64) -> Res<Option<(Stream, u32)>> {
    Ok(audio(s, 0, n)?.map(|a| (Stream { start: 0, ..a.t }, if a.borrows { 0 } else { a.unit })))
}
#[derive(Default)]
struct Asf {
    first: u64,
    count: u64,
    stride: u32,
    preroll: u32,
    id: u8,
    unit: u32,
    frame: u32,
    /// Blocks begin in one packet and end in the next. Each packet says how many end in it.
    borrows: bool,
    spread: Option<Spread>,
    index: u64,
    buf: Vec<u8>,
    parts: Vec<Part>,
    cursor: usize,
    clock: Option<u64>,
    /// End of the last packet, or its start if only the decoder knows its length.
    floor: u64,
}
/// A piece of a block of sound, or of a picture
pub struct Part {
    /// Where it lies in the packet
    pub p: usize,
    pub len: usize,
    /// Where it lies in the whole, and how long that is; 0 if nobody says
    pub offset: usize,
    pub total: usize,
    pub ms: u32,
    /// Number of the whole
    pub seq: u32,
    /// The high bit of the stream's number was set.
    pub key: bool,
}
/// The pieces of one stream in a packet of the file
pub fn parts(buf: &[u8], stream: u8, preroll: u32, out: &mut Vec<Part>) -> Res<()> {
    let mut push = |v: Part| {
        if out.len() >= 1024 {
            return Err(Error::TooBig);
        }
        out.try_reserve(1).map_err(|_| Error::NoMemory)?;
        out.push(v);
        Ok(())
    };
    let mut r = Rd::new(buf);
    let Header { time, end, props, multi } = header(&mut r, buf.len() as u32)?;
    r.data = &buf[..end];
    for _ in 0..if multi == 0 { 1 } else { multi & 63 } {
        let first = r.u8()?;
        let (id, key) = (first & 127, first & 128 != 0);
        let seq = number(&mut r, props >> 4, 0)?;
        let offset = number(&mut r, props >> 2, 0)?;
        let rep = number(&mut r, props, 0)?;
        let info = r.take(rep as usize)?;
        let len = if multi == 0 { r.left() } else { number(&mut r, multi >> 6, 0)? as usize };
        let p = r.at;
        let data = r.take(len)?;
        if id != stream || len == 0 {
            continue;
        }
        if rep == 1 {
            let mut sub = Rd::new(data);
            let mut ms = offset;
            while sub.left() > 0 {
                let n = sub.u8()? as usize;
                let pos = p + sub.at;
                sub.skip(n)?;
                if n != 0 {
                    push(Part { p: pos, len: n, total: n, offset: 0, ms, seq, key })?
                }
                ms = ms.saturating_add(info[0] as u32)
            }
        } else {
            let mut meta = Rd::new(info);
            let (total, ms) =
                if rep == 0 { (0, time.saturating_add(preroll)) } else { (meta.u32le()? as usize, meta.u32le()?) };
            push(Part { p, len, total, offset: offset as usize, ms, seq, key })?
        }
    }
    Ok(())
}
/// When a packet is sent, in milliseconds
pub fn sent(front: &[u8], stride: u32) -> Res<u32> {
    Ok(header(&mut Rd::new(front), stride)?.time)
}
pub(super) fn parse(s: File, mut i: Option<&mut Info>) -> Res<Track> {
    let mut a = Asf::default();
    let mut best: Option<Audio> = None;
    let end = u64::from_le_bytes(read(s, 16)?);
    if end < 30 || end > s.len() {
        return Err(Error::Short);
    }
    let mut p = 30;
    let mut duration = 0;
    let mut nested = None;
    for _ in 0..1024 {
        if p == end {
            break;
        }
        if let Some((limit, next)) = nested {
            if p == limit {
                nested = None;
                p = next;
                continue;
            }
        }
        let key = u32::from_le_bytes(read(s, p)?);
        let size = u64::from_le_bytes(read(s, p + 16)?);
        if size < 24 || size > nested.map_or(end, |v| v.0).saturating_sub(p) {
            return Err(Error::Bad("ASF object"));
        }
        let next = p + size;
        p += 24;
        match key {
            0x2211b3fb | 0x298ae614 => return Err(Error::Unsupported("ASF DRM")),
            0x8cabdca1 if size >= 104 => {
                let b = read::<40>(s, p + 40)?;
                let mut r = Rd::new(&b);
                duration = r.u64le()? / 10000;
                r.skip(8)?;
                a.preroll = r.u64le()?.min(u32::MAX as u64) as u32;
                r.skip(4)?;
                a.stride = r.u32le()?;
                if a.stride != r.u32le()? {
                    return Err(Error::Unsupported("variable ASF packet size"));
                }
            }
            0xb7dc0791 => {
                if let Some(i) = i.as_deref_mut() {
                    i.film |= size >= 28 && u32::from_le_bytes(read(s, p)?) == 0xbc19efc0;
                }
                if let Some(x) = audio(s, p, size - 24)? {
                    if best.as_ref().is_none_or(|b| b.bps < x.bps) {
                        best = Some(x)
                    }
                }
            }
            0x5fbf03b5 if nested.is_none() && size >= 46 => {
                let n = u32::from_le_bytes(read(s, p + 18)?) as u64;
                if n <= size - 46 {
                    p += 22;
                    nested = Some((p + n, next));
                    continue;
                }
            }
            0x75b22633 | 0xd2d0a440 | 0xc5f8cbea | 0x44231c94 => {
                if let Some(i) = i.as_deref_mut() {
                    let _ = tags(s, i, p, next, key);
                }
            }
            _ => {}
        }
        p = next;
    }
    if p != end || !(16..=262144).contains(&a.stride) {
        return Err(Error::Bad("ASF packet size"));
    }
    let Audio { id, mut t, unit, frame, borrows, bps, spread } = best.ok_or(Error::Unsupported("ASF audio"))?;
    a.id = id;
    (a.unit, a.frame, a.borrows) = (unit, frame, borrows);
    a.spread = spread;
    t.guess = duration.saturating_sub(a.preroll as u64).saturating_mul(t.rate as u64) / 1000;
    let probe = i.is_some();
    if let Some(i) = i {
        i.kbps = (bps / 125).min(65535) as u16
    }
    for _ in 0..128 {
        let key = u32::from_le_bytes(read(s, p)?);
        let n = u64::from_le_bytes(read(s, p + 16)?);
        let left = s.len() - p;
        if key == 0x75b22636 && n >= 50 {
            a.first = p + 50;
            // fewer than there should be if the copy was broken off
            a.count = n.min(left).saturating_sub(50) / a.stride as u64;
            if a.count == 0 {
                return Err(Error::Short);
            }
            if !probe {
                a.begin(s)?;
            }
            return Ok((t, Box::new(a)));
        }
        if n < 24 || n > left {
            return Err(Error::Short);
        }
        p += n;
    }
    Err(Error::Bad("ASF data"))
}
fn number(r: &mut Rd, code: u8, default: u32) -> Res<u32> {
    match code & 3 {
        0 => Ok(default),
        1 => Ok(r.u8()? as u32),
        2 => Ok(r.u16le()? as u32),
        _ => r.u32le(),
    }
}
struct Header {
    time: u32,
    end: usize,
    props: u8,
    multi: u8,
}
fn header(r: &mut Rd, stride: u32) -> Res<Header> {
    let mut flags = r.u8()?;
    if flags & 128 != 0 {
        r.skip((flags & 15) as usize)?;
        flags = r.u8()?
    }
    let props = r.u8()?;
    let n = number(r, flags >> 5, stride)?;
    number(r, flags >> 1, 0)?;
    let pad = number(r, flags >> 3, 0)?;
    let time = r.u32le()?;
    r.skip(2)?;
    let multi = if flags & 1 != 0 { r.u8()? } else { 0 };
    if n > stride || pad >= n || (n - pad) as usize <= r.at {
        return Err(Error::Bad("ASF padding"));
    }
    Ok(Header { time, end: (n - pad) as usize, props, multi })
}
impl Asf {
    fn load(&mut self, s: File) -> Res<()> {
        let result = self.load_packet(s);
        if result.is_err() {
            self.parts.clear();
            self.cursor = 0;
        }
        result
    }
    fn load_packet(&mut self, s: File) -> Res<()> {
        self.parts.clear();
        self.cursor = 0;
        let mut buf = core::mem::take(&mut self.buf);
        if buf.is_empty() {
            buf.try_reserve_exact(self.stride as usize).map_err(|_| Error::NoMemory)?;
            buf.resize(self.stride as usize, 0)
        }
        s.read_full(self.first + self.index * self.stride as u64, &mut buf)?;
        self.index += 1;
        parts(&buf, self.id, self.preroll, &mut self.parts)?;
        self.buf = buf;
        Ok(())
    }
    /// The time in the first packet is that of the beginning, a little beside what the head says.
    fn begin(&mut self, s: File) -> Res<()> {
        match self.load(s) {
            Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
            _ => self.index = 0,
        }
        if let Some(ms) = self.parts.first().map(|p| p.ms).filter(|ms| ms.abs_diff(self.preroll) < 1000) {
            self.preroll = ms;
        }
        self.parts.clear();
        Ok(())
    }
    /// Sound begins at whole frames. The encoder in Windows writes the time at which its first block begins to fade in:
    /// up to half a frame before it, and never after it.
    fn position(&self, ms: u32, t: &Stream) -> u64 {
        let f = ms.saturating_sub(self.preroll) as u64 * t.rate as u64 / 1000;
        let frame = self.frame.max(1) as u64;
        (f + if self.unit == 0 { frame * 3 / 4 } else { frame / 2 }) / frame * frame
    }
}
impl Reader for Asf {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let (mut done, mut total, mut seq, mut ms) = (0, 0, 0, 0);
        let mut lost = 0;
        for _ in 0..8192 {
            if self.cursor >= self.parts.len() {
                if self.index >= self.count || lost > LOST {
                    return Ok(None);
                }
                match self.load(s) {
                    Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                    // A damaged one: the next begins at a known place, and has the time in it.
                    Err(_) => self.clock = None,
                    Ok(()) => {}
                }
                lost += if self.parts.is_empty() { self.stride } else { 0 };
                continue;
            }
            let v = &self.parts[self.cursor];
            self.cursor += 1;
            if v.offset == 0 {
                done = 0;
                total = if v.total == 0 { v.len } else { v.total };
                ms = v.ms;
                seq = v.seq
            } else if done == 0 {
                continue;
            }
            if v.offset != done || v.seq != seq || v.len > total.saturating_sub(done) || total > out.len() {
                // The rest of it lies in the damaged place.
                (done, self.clock) = (0, None);
                continue;
            }
            out[done..done + v.len].copy_from_slice(&self.buf[v.p..v.p + v.len]);
            done += v.len;
            if done == total {
                if let Some(spread) = &mut self.spread {
                    spread.restore(&mut out[..done])?
                }
                let align = u16::from_le_bytes([t.extra[0], t.extra[1]]) as usize;
                let mut at = self.clock.unwrap_or_else(|| self.position(ms, t));
                let blocks = if self.borrows {
                    let ends = out[..done].chunks_exact(align).map(|b| b[0] as u32 & 15).sum::<u32>();
                    // The time is that of the block before the one that began in the packet before: nobody has seen its
                    // beginning, and the first sound is that of the next.
                    let half = self.clock.is_none();
                    if half && at > 0 {
                        at += 2 * self.unit as u64;
                    }
                    ends.saturating_sub(half as u32)
                } else {
                    (done / align) as u32
                };
                let frames = if done.is_multiple_of(align) { self.unit.saturating_mul(blocks) } else { 0 };
                // A corrupt timestamp after a missing or partial object must not
                // rewind playback, or make a short recording appear hours long.
                // Duration is approximate. Allow one second beyond its end,
                // and never change a clock from known blocks.
                if self.clock.is_none() {
                    let limit = t.guess.max(self.floor).saturating_add(t.rate as u64);
                    if at < self.floor || t.guess != 0 && at > limit {
                        at = self.floor;
                    }
                }
                self.floor = at + frames as u64;
                self.clock = (frames != 0).then_some(self.floor);
                return packet(done, at, frames);
            }
        }
        Err(Error::Bad("ASF missing audio"))
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let ms = to.saturating_mul(1000) / t.rate as u64;
        let all = t.length().saturating_mul(1000) / t.rate as u64 + self.preroll as u64;
        for back in [1500, 12_000] {
            // Damaged packets are passed over.
            let goal = ms.saturating_sub(back);
            let (lo, _) = crate::flac::approach((0, 0), (self.count, all), goal, (1, 0), 64, |mid, end| {
                for i in mid..end {
                    let b = read::<40>(s, self.first + i * self.stride as u64);
                    match b.and_then(|b| header(&mut Rd::new(&b), self.stride)) {
                        Ok(h) => return Ok(Some((i, h.time as u64))),
                        Err(e @ Error::Io(_)) => return Err(e),
                        Err(_) => {}
                    }
                }
                Ok(None)
            })?;
            (self.index, self.clock) = (lo, None);
            for _ in 0..if lo > 0 { 512 } else { 0 } {
                if self.index >= self.count {
                    break;
                }
                match self.load(s) {
                    Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                    Err(_) => continue,
                    Ok(()) => {}
                }
                let Some(k) = self.parts.iter().position(|v| v.offset == 0) else { continue };
                let at = self.position(self.parts[k].ms, t);
                if at > to {
                    break;
                }
                // Only in some packets the decoder can begin: it would be silent until the next of those.
                let opens = !matches!(t.codec, Codec::WmaPro | Codec::WmaLossless);
                if let Some(k) = (k..self.parts.len()).find(|&k| {
                    let v = &self.parts[k];
                    v.offset == 0 && self.position(v.ms, t) <= to && (opens || self.buf[v.p] & 8 != 0)
                }) {
                    self.cursor = k;
                    self.floor = self.position(self.parts[k].ms, t);
                    return Ok(self.floor);
                }
            }
        }
        (self.index, self.cursor, self.clock, self.floor) = (0, 0, None, 0);
        self.parts.clear();
        Ok(0)
    }
}
#[test]
fn protected() {
    let mut b = [0; 54];
    b[16] = 54;
    b[30..34].copy_from_slice(&0x2211b3fbu32.to_le_bytes());
    b[46] = 24;
    assert!(matches!(parse(&mut &b[..], None), Err(Error::Unsupported("ASF DRM"))))
}

#[test]
fn fragments_and_failed_reload() {
    // One six-byte object across two fixed-size packets.
    let mut data = Vec::new();
    for (off, b) in [(0, b"abc"), (3, b"def")] {
        data.extend_from_slice(&[0, 0x15, 0, 0, 0, 0, 0, 0, 1, 7, off, 8, 6, 0, 0, 0, 0, 0, 0, 0]);
        data.extend_from_slice(b);
    }
    let mut a = Asf { id: 1, count: 2, stride: 23, unit: 512, frame: 512, ..Default::default() };
    let mut t = stream(Codec::Wma2, 16000, 1, 0, None, 512, 6).unwrap();
    t.extra.resize(18, 0);
    t.extra[0] = 6;
    let mut b = [0; 6];
    assert_eq!(a.next(&mut &data[..], &t, &mut b).unwrap().unwrap().frames, 512);
    assert_eq!(&b, b"abcdef");
    let mut bad = [0u8; 23];
    bad[..2].copy_from_slice(&[1, 0x15]);
    bad[8..15].copy_from_slice(&[0x42, 1, 0, 0, 0, 1, 4]);
    bad[18] = 9;
    a.index = 0;
    assert!(a.load(&mut &bad[..]).is_err());
    assert!(a.parts.is_empty());
}

#[test]
fn spread() {
    let mut b = *b"acebdf";
    let mut spread = Spread { rows: 3, columns: 2, width: 1, buf: Vec::new() };
    spread.restore(&mut b).unwrap();
    assert_eq!(&b, b"abcdef");
}

/// A file of packets with one block of data each: its first byte, and when it is to be heard
#[cfg(test)]
fn made(blocks: &[(u8, u32)]) -> (Vec<u8>, Asf) {
    let mut data = Vec::new();
    for (i, (first, ms)) in blocks.iter().enumerate() {
        data.extend([0, 0x15]);
        data.extend(ms.to_le_bytes());
        data.extend([0, 0, 1, i as u8, 0, 8, 6, 0, 0, 0]);
        data.extend(ms.to_le_bytes());
        data.extend([*first, 0, 0, 0, 0, 0]);
    }
    (data, Asf { id: 1, count: blocks.len() as u64, stride: 26, ..Default::default() })
}

#[test]
fn partial_objects_do_not_rewind_or_jump_beyond_the_recording() {
    let (data, a) = made(&[(0, 0), (0, 32), (0, u32::MAX), (0, 0), (0, 64)]);
    let mut a = Asf { unit: 512, frame: 512, ..a };
    let mut t = stream(Codec::Wma2, 16000, 1, 0, None, 512, 6).unwrap();
    t.extra = alloc::vec![4, 0]; // A six-byte object cannot predict the next timestamp.
    t.guess = 16000;
    let mut buf = [0; 6];
    let mut file = &data[..];
    for expected in [0, 512, 512, 512, 1024] {
        let p = a.next(&mut file, &t, &mut buf).unwrap().unwrap();
        assert_eq!((p.at, p.frames), (expected, 0));
    }
    assert_eq!(a.seek(&mut file, &t, 0).unwrap(), 0);
    assert_eq!(a.next(&mut file, &t, &mut buf).unwrap().unwrap().at, 0);
}

/// What the decoder in Windows cuts off, too
#[test]
fn before_the_song() {
    let frames = core::cell::Cell::new(0);
    let of = |tag: u16, rate: u32, flags: u8| {
        let mut b = [0; 90];
        b[..4].copy_from_slice(&0xf8699e40u32.to_le_bytes());
        b[40] = 36;
        b[54..56].copy_from_slice(&tag.to_le_bytes());
        b[56] = 2;
        b[58..62].copy_from_slice(&rate.to_le_bytes());
        b[66] = 200;
        b[70] = 18;
        let place = match tag {
            0x160 => 2,
            0x161 => 4,
            _ => 14,
        };
        b[72 + place] = flags;
        let found = audio(&mut &b[..], 0, 90).unwrap();
        if !crate::EXTENDED_AUDIO && matches!(tag, 0x162 | 0x163) {
            assert!(found.is_none());
            frames.set(0);
            return 0;
        }
        let a = found.unwrap();
        frames.set(a.frame);
        a.t.start
    };
    assert_eq!([of(0x161, 44100, 15), of(0x161, 44100, 1), of(0x161, 22050, 3)], [4096, 2048, 2048]);
    assert_eq!([of(0x160, 32000, 2), of(0x160, 32000, 1), of(0x162, 44100, 2)], [2048, 1024, 0]);
    // What Windows writes for 44.1 kHz, 32 kHz at a low rate, 96 kHz and speech
    for (tag, rate, flags, frame) in [
        (0x162, 44100, 0xe0, 2048),
        (0x162, 32000, 0xe2, 4096),
        (0x163, 96000, 0, 4096),
        (0x162, 192000, 6, 2048),
        (10, 8000, 0, 480),
    ] {
        of(tag, rate, flags);
        assert_eq!(frames.get(), if !crate::EXTENDED_AUDIO && tag != 10 { 0 } else { frame }, "{tag:x} {rate}");
    }
}

/// The low half of the first byte says how many blocks end in a packet.
#[test]
fn borrowed_bits() {
    let (data, a) = made(&[(2, 0), (0x13, 23), (0x24, 93), (0x32, 186)]);
    let mut a = Asf { unit: 512, frame: 512, borrows: true, ..a };
    let mut t = stream(Codec::Wma2, 22050, 1, 0, None, 8192, 6).unwrap();
    t.extra.resize(18, 0);
    t.extra[0] = 6;
    let mut b = [0; 6];
    let mut next = |a: &mut Asf| a.next(&mut &data[..], &t, &mut b).unwrap().map(|p| (p.at, p.frames));
    assert_eq!([next(&mut a), next(&mut a), next(&mut a)], [Some((0, 512)), Some((512, 1536)), Some((2048, 2048))]);
    // In the middle nobody knows the block that began before.
    (a.index, a.clock, a.floor) = (2, None, 0);
    a.parts.clear();
    assert_eq!([next(&mut a), next(&mut a)], [Some((2048 + 1024, 1536)), Some((4608, 1024))]);
    assert_eq!(next(&mut a), None);
}

/// Pro and Lossless begin only where a bit says so, and at a whole frame: the time in the file is up to half a frame early.
#[test]
#[cfg_attr(not(ft_audio_codecs), ignore = "requires WMA Lossless (FT_CODECS=audio or all)")]
fn where_the_decoder_can_begin() {
    let at = |i: u32| (i as u64 * 44_100 / 2048) * 2048;
    let early = |i: u32| [0, 512, 960, 0][i as usize % 4] * (i > 0) as u64;
    let blocks: Vec<_> = (0..20)
        .map(|i| (if [0, 3, 9, 10].contains(&i) { 8 } else { 0 }, ((at(i) - early(i)) * 1000 / 44_100) as u32))
        .collect();
    let (data, a) = made(&blocks);
    let mut a = Asf { frame: 2048, ..a };
    let mut t = stream(Codec::WmaLossless, 44100, 2, 16, None, 65536, 6).unwrap();
    t.extra.resize(18, 0);
    t.extra[0] = 6;
    for (to, from) in [(12_000, 10), (9_200, 9), (8_900, 0), (15_500, 3), (500, 0)] {
        let got = a.seek(&mut &data[..], &t, to * 44_100 / 1000).unwrap();
        assert_eq!(got, at(from), "{to}");
    }
}

/// ADPCM, as cameras of 2000 wrote it: every block begins anew, and none of the sound is a fade.
#[test]
fn blocks_of_old_cameras() {
    let mut b = [0; 78];
    b[..4].copy_from_slice(&0xf8699e40u32.to_le_bytes());
    b[40..44].copy_from_slice(&20u32.to_le_bytes());
    b[48] = 2;
    b[54..74].copy_from_slice(&[0x11, 0, 1, 0, 0xC0, 0x5D, 0, 0, 0xE0, 0x2E, 0, 0, 0, 2, 4, 0, 2, 0, 0xF9, 3]);
    let n = b.len() as u64;
    let a = audio(&mut &b[..], 0, n).unwrap().unwrap();
    assert_eq!((a.id, a.t.codec, a.t.rate, a.t.channels), (2, Codec::Adpcm, 24_000, 1));
    assert_eq!((a.unit, a.frame, a.borrows, a.t.start), (1017, 1, false, 0));
    assert_eq!(a.t.extra[..4], 512u32.to_le_bytes(), "`next` counts the blocks with it");
    // a size that no block can have
    b[66..68].copy_from_slice(&2u16.to_le_bytes());
    assert!(audio(&mut &b[..], 0, n).unwrap().is_none());
}
