// SPDX-License-Identifier: MIT
//! DSDIFF 1.5 §§3.4–3.5. FRTE describes the number of independent DSTF
//! blocks. An optional DSTC follows *each* block, and DSTI enables direct
//! access. Never search for chunk names inside compressed data.
use crate::second::*;
#[cfg(all(test, ft_all_codecs))]
mod tests;
const BAD: Error = Error::Bad("DSDIFF DST");
const MAX_FRAME: u32 = 16 * 1024;
const PLANE: u32 = 4704;
const STRIDE: u32 = 512;
// Match codec/extras/dst/dst.h. Each pair of four 32-tap groups is
// charged for the filter builds as well as the arithmetic payload.
const HEADER_BITS: usize = 8192;
const SHARED_BYTES: usize = 12_288;
const DUAL_BYTES: usize = 10_000;

#[derive(Clone, Copy)]
struct Frame {
    data: u64,
    bytes: u32,
    after: u64,
}
fn frame(s: File, header: u64, end: u64) -> Res<Frame> {
    if end.saturating_sub(header) < 12 {
        return Err(Error::Short);
    }
    let h = read::<12>(s, header)?;
    if &h[..4] != b"DSTF" {
        return Err(BAD);
    }
    let n = u64::from_be_bytes(h[4..].try_into().unwrap());
    if !(2..=u64::from(MAX_FRAME)).contains(&n) {
        return Err(BAD);
    }
    let data = header + 12;
    if n + (n & 1) > end - data {
        return Err(Error::Short);
    }
    Ok(Frame { data, bytes: n as u32, after: data + n + (n & 1) })
}

fn crc_field(s: File, at: u64, end: u64) -> Res<[u8; 4]> {
    if end.saturating_sub(at) < 16 {
        return Err(Error::Short);
    }
    let data = read::<16>(s, at)?;
    if &data[..12] != b"DSTC\0\0\0\0\0\0\0\x04" {
        return Err(BAD);
    }
    Ok(data[12..].try_into().unwrap())
}

// Check the first frame and, where indexed, a few positions throughout
// the file. Each frame is checked again in the native decoder before use.
struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn get(&mut self, n: usize) -> Res<u32> {
        if self.at + n > HEADER_BITS {
            return Err(Error::TooHeavy);
        }
        let mut v = 0;
        for _ in 0..n {
            let byte = *self.data.get(self.at >> 3).ok_or(Error::Short)?;
            v = (v << 1) | u32::from(byte >> (7 - (self.at & 7)) & 1);
            self.at += 1;
        }
        Ok(v)
    }
    fn separate(&mut self, ch: u32) -> Res<bool> {
        Ok(self.get(1)? == 0 && ch == 2 && self.get(1)? == 1)
    }
    fn skip_table(&mut self, len: u32, width: usize) -> Res<()> {
        if self.get(1)? == 0 {
            self.at += len as usize * width;
        } else {
            let seeds = self.get(2)? + 1;
            if seeds > 3 || seeds > len {
                return Err(BAD);
            }
            self.at += width * seeds as usize;
            let k = self.get(3)? as usize;
            for _ in seeds..len {
                let mut q = 0;
                while self.get(1)? == 0 {
                    q += 1;
                    if q > 2048 {
                        return Err(BAD);
                    }
                }
                if self.get(k)? != 0 || q != 0 {
                    self.at += 1;
                }
            }
        }
        Ok(())
    }
}
fn inspect(s: File, f: Frame, ch: u32) -> Res<()> {
    check_frame(&bytes(s, f.data, u64::from(f.bytes), MAX_FRAME)?, ch, true)
}

fn check_frame(raw: &[u8], ch: u32, probe: bool) -> Res<()> {
    if raw.len() < 2 {
        return Err(Error::Short);
    }
    if raw[0] & 0x80 == 0 {
        return if raw[0] & 63 == 0 && raw.len() == (1 + PLANE * ch) as usize { Ok(()) } else { Err(BAD) };
    }
    if raw[0] & 0xf0 != 0xf0 {
        return Err(Error::Unsupported("DST segmentation"));
    }
    let mut bits = Bits { data: raw, at: 4 };
    let same = bits.get(1)? != 0;
    let two = bits.separate(ch)?;
    let two_prob = if same { two } else { bits.separate(ch)? };
    bits.at += ch as usize;
    let mut long = true;
    for i in 0..=u8::from(two) {
        let taps = bits.get(7)? + 1;
        long &= taps > 96;
        // The native reader checks all table contents. In the feeder,
        // only skip the first table if another order has to be located.
        if probe || i == 0 && two {
            bits.skip_table(taps, 9)?;
        }
    }
    if ch == 2 && long && raw.len() > if two { DUAL_BYTES } else { SHARED_BYTES } {
        return Err(Error::TooHeavy);
    }
    if probe {
        for _ in 0..=u8::from(two_prob) {
            let len = bits.get(6)? + 1;
            bits.skip_table(len, 7)?;
        }
        if bits.at > HEADER_BITS {
            return Err(Error::TooHeavy);
        }
        if bits.get(1)? != 0 {
            return Err(BAD);
        }
        if raw.len() * 8 < bits.at + 12 {
            return Err(Error::Short);
        }
    }
    Ok(())
}

struct Dst {
    begin: u64,
    end: u64,
    count: u32,
    crc: bool,
    index: Option<u64>,
    marks: Vec<u64>,
    current: u32,
    pos: u64,
}

impl Dst {
    fn following(&self, f: Frame, number: u32) -> Res<u64> {
        let next = f.after.checked_add(if self.crc { 16 } else { 0 }).ok_or(BAD)?;
        if next > self.end || (next == self.end) != (number + 1 == self.count) {
            return Err(BAD);
        }
        Ok(next)
    }
    fn indexed(&self, s: File, number: u32) -> Res<(u64, Frame)> {
        let row = self.index.ok_or(BAD)? + 12 * u64::from(number);
        let entry = read::<12>(s, row)?;
        let data = u64::from_be_bytes(entry[..8].try_into().unwrap());
        let n = u32::from_be_bytes(entry[8..].try_into().unwrap());
        let pos = data.checked_sub(12).ok_or(BAD)?;
        if pos < self.begin || pos >= self.end || (pos - self.begin) & 1 != 0 || number == 0 && pos != self.begin {
            return Err(BAD);
        }
        let f = frame(s, pos, self.end)?;
        if f.bytes != n {
            return Err(BAD);
        }
        self.following(f, number)?;
        Ok((pos, f))
    }
    fn mark(&mut self, number: u32, pos: u64) {
        if self.index.is_none() && number % STRIDE == 0 {
            self.marks[(number / STRIDE) as usize] = pos;
        }
    }
    fn locate(&mut self, s: File, number: u32) -> Res<u64> {
        if number == self.count {
            return Ok(self.end);
        }
        if self.index.is_some() {
            return Ok(self.indexed(s, number)?.0);
        }
        let mut mark = number / STRIDE;
        while mark != 0 && self.marks[mark as usize] == 0 {
            mark -= 1;
        }
        let mut pos = self.marks[mark as usize];
        let mut at = mark * STRIDE;
        if at < self.current && self.current <= number {
            at = self.current;
            pos = self.pos;
        }
        while at < number {
            let f = frame(s, pos, self.end)?;
            if self.crc {
                crc_field(s, f.after, self.end)?;
            }
            pos = self.following(f, at)?;
            at += 1;
            self.mark(at, pos);
        }
        Ok(pos)
    }
}

pub(super) fn parse(s: File, ch: u32, hz: u32, chunk: (u64, u64), index: Option<(u64, u64)>) -> Res<Track> {
    if !crate::ALL_CODECS || hz != 2_822_400 || !(1..=2).contains(&ch) {
        return Err(Error::Unsupported("DST needs DSD64 mono or stereo"));
    }
    let (off, size) = chunk;
    if size < 18 || size > s.len().saturating_sub(off) {
        return Err(Error::Short);
    }
    let h = read::<18>(s, off)?;
    if &h[..12] != b"FRTE\0\0\0\0\0\0\0\x06" || h[16..] != [0, 75] {
        return Err(BAD);
    }
    let count = u32::from_be_bytes(h[12..16].try_into().unwrap());
    if count == 0 || count > 24 * 3600 * 75 || u64::from(count) * 14 > size - 18 {
        return Err(BAD);
    }
    let begin = off + 18;
    let end = off + size;
    let first = frame(s, begin, end)?;
    let crc = end - first.after >= 4 && &read::<4>(s, first.after)? == b"DSTC";
    if crc {
        crc_field(s, first.after, end)?;
    }
    let mut marks = Vec::new();
    if let Some((pos, n)) = index {
        if n != u64::from(count) * 12 || n > s.len().saturating_sub(pos) {
            return Err(BAD);
        }
    } else {
        let slots = count.div_ceil(STRIDE) as usize;
        marks.try_reserve_exact(slots).map_err(|_| Error::NoMemory)?;
        marks.resize(slots, 0);
        marks[0] = begin;
    }
    let d = Dst { begin, end, count, crc, index: index.map(|x| x.0), marks, current: 0, pos: begin };
    let next = d.following(first, 0)?;
    if count > 1 && (end - next < 12 || &read::<4>(s, next)? != b"DSTF") {
        return Err(BAD);
    }
    inspect(s, first, ch)?;
    if d.index.is_some() {
        d.indexed(s, 0)?;
        let mut prev = 0;
        for number in [count / 3, 2 * count / 3, count - 1] {
            if number == prev {
                continue;
            }
            let (_, f) = d.indexed(s, number)?;
            if crc {
                crc_field(s, f.after, end)?;
            }
            inspect(s, f, ch)?;
            prev = number;
        }
    }
    let frames = u64::from(count) * u64::from(PLANE);
    let mut t = stream(Codec::DsdMsbfPlanar, 352_800, ch, 1, Some(frames), PLANE, MAX_FRAME + if crc { 4 } else { 0 })?;
    t.extra.extend_from_slice(b"DST1");
    t.extra.push(u8::from(crc));
    t.start = crate::DSD_DELAY * 4;
    Ok((t, Box::new(d)))
}

impl Reader for Dst {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.current == self.count {
            return Ok(None);
        }
        let f = frame(s, self.pos, self.end)?;
        let next = self.following(f, self.current)?;
        let n = f.bytes as usize;
        let len = n + if self.crc { 4 } else { 0 };
        let buf = out.get_mut(..len).ok_or(Error::Short)?;
        s.read_full(f.data, &mut buf[..n])?;
        // A decoder error can be treated as one lost packet. Refuse an
        // unsupported change of profile before it enters the audio ring.
        check_frame(&buf[..n], u32::from(t.channels), false)?;
        if self.crc {
            buf[n..].copy_from_slice(&crc_field(s, f.after, self.end)?);
        }
        let pos = u64::from(self.current) * u64::from(PLANE);
        self.mark(self.current, self.pos);
        self.current += 1;
        self.pos = next;
        packet(len, pos, PLANE)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        // Decode one previous block for the DSD filter, including the
        // final filter tail. DST arithmetic and predictors do not carry over.
        let at = if to >= t.length() + u64::from(t.start) {
            self.count
        } else {
            (to.min(t.length() - 1) / u64::from(PLANE)).saturating_sub(1) as u32
        };
        let pos = self.locate(s, at)?;
        self.current = at;
        self.pos = pos;
        Ok(u64::from(at) * u64::from(PLANE))
    }
}
