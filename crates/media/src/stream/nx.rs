// SPDX-License-Identifier: MIT
//! Opus packets in a Nintendo stream or with a Wwise size table.
use super::*;
const BAD: Error = Error::Bad("Opus packets");
const MAGIC: u32 = 0x80000001;
pub(super) fn parse(h: &mut Head, _probe: bool) -> Res<Track> {
    let mut total = 0;
    let p = if h.d(0)? == MAGIC {
        0
    } else if h.id(0)? == *b"sadf" && h.id(8)? == *b"opus" {
        total = h.d(40)?;
        h.off(28)?
    } else if h.d(8)? == MAGIC {
        8
    } else if h.d(16)? == MAGIC {
        16
    } else if h.id(0)? == *b"OPUS" && h.d(24)? == MAGIC {
        total = h.d(8)?;
        24
    } else if h.id(0)? == *b"OPUS" {
        h.big = true;
        let off = h.off(32)?;
        total = h.d(8)?;
        h.big = false;
        off
    } else {
        h.off(28)?
    };
    if h.d(p)? != MAGIC {
        return Err(BAD);
    }
    let ch = h.b(p + 9)? as u32;
    let data = p + h.off(p + 16)?;
    let context = h.off(p + 24)?;
    let skip = h.h(p + 28)?;
    if context != 0 && h.d(p + context)? == 0x80000003 {
        total = h.d(p + context + 12)?
    }
    if h.d(data)? != 0x80000004 {
        return Err(BAD);
    }
    let size = h.off(data + 4)?;
    let (mut t, r) = packets(h, data + 8, size, skip, total, ch, None)?;
    if context != 0 && h.d(p + context)? == 0x80000003 && h.b(p + context + 9)? != 0 {
        super::compressed::mark(&mut t, h.d(p + context + 16)?, h.d(p + context + 20)?)
    } else if p > 0 && h.id(0)? == *b"sadf" && h.b(25)? != 0 {
        super::compressed::mark(&mut t, h.d(44)?, h.d(48)?)
    }
    Ok((t, r))
}
#[derive(Clone, Copy, Default)]
struct Cursor {
    p: u64,
    k: u32,
    at: u64,
}
struct Opus {
    pos: Cursor,
    end: u64,
    table: Option<(u64, u32, bool)>,
    marks: Vec<Cursor>,
}
impl Opus {
    fn frame(&mut self, s: File) -> Res<(u64, usize, u32)> {
        let Cursor { mut p, k, at } = self.pos;
        let n = if let Some((table, count, big)) = self.table {
            if k >= count {
                return Err(Error::Short);
            }
            let b = read(s, table + k as u64 * 2)?;
            (if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }) as u32
        } else {
            let n = u32::from_be_bytes(read(s, p)?);
            p += 8;
            n
        };
        if n == 0 || n > 8192 || p + n as u64 > self.end || k >= 1_000_000 {
            return Err(BAD);
        }
        let mut header = [0; 2];
        s.read_full(p, &mut header[..n.min(2) as usize])?;
        let frames = crate::ogg::opus_frames(&header).ok_or(BAD)?;
        if k.is_multiple_of(128) && k / 128 == self.marks.len() as u32 {
            self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.marks.push(self.pos)
        }
        self.pos = Cursor { p: p + n as u64, k: k + 1, at: at + frames as u64 };
        Ok((p, n as usize, frames))
    }
    fn done(&self) -> bool {
        self.pos.p >= self.end || self.table.is_some_and(|(_, n, _)| self.pos.k >= n)
    }
}
impl Reader for Opus {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.done() {
            return Ok(None);
        }
        let at = self.pos.at;
        let (p, len, n) = self.frame(s)?;
        s.read_full(p, out.get_mut(..len).ok_or(Error::Short)?)?;
        packet(len, at, n)
    }
    fn seek(&mut self, s: File, _: &Stream, to: u64) -> Res<u64> {
        let goal = to.saturating_sub(24000);
        self.pos = self.marks[self.marks.partition_point(|v| v.at <= goal).saturating_sub(1)];
        while !self.done() && self.pos.at < goal {
            let old = self.pos;
            self.frame(s)?;
            if self.pos.at > goal {
                self.pos = old;
                break;
            }
        }
        Ok(self.pos.at)
    }
}
pub(super) fn packets(
    h: &mut Head,
    at: u64,
    size: u64,
    skip: u32,
    total: u32,
    ch: u32,
    table: Option<(u64, u32, bool)>,
) -> Res<Track> {
    if at > h.w.len() || size > h.w.len() - at || size == 0 || !(1..=2).contains(&ch) || skip > 65535 {
        return Err(BAD);
    }
    let first = Cursor { p: at, ..Default::default() };
    let mut r = Opus { pos: first, end: at + size, table, marks: Vec::new() };
    // Opening need not walk a whole large file. Stream::guess does not trim the end.

    struct View<'a, 'b>(&'a mut Window<File<'b>>);
    impl Source for View<'_, '_> {
        fn len(&self) -> u64 {
            self.0.len()
        }
        fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
            let n = self.len().saturating_sub(at).min(out.len() as u64) as usize;
            self.0.copy(at, &mut out[..n])?;
            Ok(n)
        }
    }
    for _ in 0..256 {
        r.frame(&mut View(&mut h.w))?;
        if r.done() || total > 0 {
            break;
        }
    }
    let length = if total > 0 {
        Some(total as u64)
    } else if r.done() {
        Some(r.pos.at.checked_sub(skip as u64).ok_or(BAD)?)
    } else {
        None
    };
    let mut t = stream(Codec::Opus, 48000, ch, 0, length, 5760, 8192)?;
    t.guess = (size * r.pos.at / (r.pos.p - at)).saturating_sub(skip as u64);
    t.start = skip;
    t.extra = b"OpusHead\x01".to_vec();
    t.extra.push(ch as u8);
    t.extra.extend((skip as u16).to_le_bytes());
    t.extra.extend(48000u32.to_le_bytes());
    t.extra.extend([0; 3]);
    r.pos = first;
    Ok((t, Box::new(r)))
}
