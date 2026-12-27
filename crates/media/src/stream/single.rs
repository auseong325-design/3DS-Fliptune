// SPDX-License-Identifier: MIT
//! Ports of the same recordings use different arrangements of the same blocks.
use super::*;
use crate::even;

fn pair(a: &mut Layout) -> Res<()> {
    a.slots(&[0, 1][..a.inputs.min(2) as usize])
}
fn blocks(a: &mut Layout, bytes: u64) -> Res<()> {
    let (unit, w) = a.code.shape();
    if a.inputs == 0 || a.block > 1 << 24 || a.block == 0 || !a.block.is_multiple_of(w) {
        return Err(Error::Bad("interleave"));
    }
    a.spb = a.block / w * unit;
    if a.total == 0 {
        a.total = (bytes / a.inputs as u64 / w as u64 * unit as u64).try_into().map_err(|_| Error::TooBig)?
    }
    let plane = bytes / a.inputs as u64;
    if plane < a.total.div_ceil(a.spb) as u64 * a.block as u64 {
        a.pad = (plane % a.block as u64) as u32
    }
    Ok(())
}
pub(super) fn parse(h: &mut Head, key: &[u8; 4], probe: bool) -> Res<Track> {
    let mut a = Layout::default();
    let mut end = h.w.len();
    match key {
        b"IDSP" => {
            h.big = true;
            a.inputs = h.d(8)?;
            a.code = Code::Dsp;
            let q = h.off(32)?;
            let stride = h.off(36)?;
            a.data = h.off(40)?;
            a.block = h.d(28)?;
            if a.block == 0 {
                a.block = h.d(44)?
            }
            a.rate = h.d(q + 8)?;
            a.total = h.d(q)?;
            if h.h(q + 12)? != 0 {
                a.start = nibbles(h.d(q + 16)?);
                a.end = (nibbles(h.d(q + 20)?) + 1).min(a.total)
            }
            pair(&mut a)?;
            for c in &mut a.channels {
                h.coef(c, q + c.slot as u64 * stride + 28, true)?
            }
        }
        b"KTSS" => {
            a.rate = h.d(44)?;
            a.inputs = h.b(40)? as u32 * h.b(41)? as u32;
            a.total = h.d(48)?;
            a.start = h.d(52)?;
            a.end = a.start.saturating_add(h.d(56)?);
            if h.b(32)? == 9 {
                let at = h.off(64)?;
                let size = h.off(68)?;
                let skip = h.h(88)?;
                let (mut t, r) = super::nx::packets(h, at, size, skip, a.total, a.inputs, None)?;
                super::compressed::mark(&mut t, a.start, a.end);
                return Ok((t, r));
            }
            if h.b(32)? != 2 {
                return Err(Error::Unsupported("KTSS codec"));
            }
            let (p, step) = match h.b(34)? {
                1 => (64, 46),
                3 => (92, 96),
                _ => return Err(Error::Unsupported("KTSS version")),
            };
            a.data = 32 + h.off(36)?;
            a.block = 8;
            a.code = Code::Dsp;
            pair(&mut a)?;
            for c in &mut a.channels {
                h.coef(c, p + c.slot as u64 * step, true)?
            }
        }
        b"MADP" => {
            let version = h.h(4)?;
            a.inputs = h.h(8)?;
            a.block = h.h(10)?;
            a.total = h.d(12)?;
            a.rate = h.d(16)?;
            a.start = h.d(20)?;
            a.end = h.d(24)?.min(a.total);
            a.code = Code::Dsp;
            pair(&mut a)?;
            let len = h.off(32)?;
            let tail = end.checked_sub(len).ok_or(Error::Short)?;
            let head = if version == 3 { tail } else { h.off(28)? };
            let base = head.checked_sub(48 * a.inputs as u64).ok_or(Error::Short)?;
            let table = base + if version >= 4 { 20 * h.h(40)? as u64 } else { 0 };
            a.data = match version {
                3 | 4 => tail,
                5 if base >= 4 => h.off(base - 4)?,
                _ => return Err(Error::Unsupported("MCA version")),
            };
            end = end.min(a.data + len);
            for c in &mut a.channels {
                h.coef(c, table + 48 * c.slot as u64, true)?
            }
        }
        b"BNS " => {
            h.big = true;
            let info = h.off(16)?;
            let data = h.off(24)?;
            if h.id(info)? != *b"INFO" || h.id(data)? != *b"DATA" || h.b(info + 8)? != 0 {
                return Err(Error::Bad("BNS head"));
            }
            let p = info + 8;
            a.inputs = h.b(p + 2)? as u32;
            a.rate = h.h(p + 4)?;
            a.total = h.d(p + 12)?;
            if h.b(p + 1)? != 0 {
                a.start = h.d(p + 8)?;
                a.end = a.total
            }
            a.code = Code::Dsp;
            pair(&mut a)?;
            let table = p + h.off(p + 16)?;
            for c in &mut a.channels {
                let q = p + h.off(table + c.slot as u64 * 4)?;
                c.data = data + 8 + h.off(q)?;
                let r = p + h.off(q + 4)?;
                h.coef(c, r, true)?
            }
        }
        b"RWSD" => {
            h.big = true;
            let p = h.off(24)?;
            if h.id(p)? != *b"WAVE" || h.d(p + 8)? != 1 {
                return Err(Error::Unsupported("RWSD wave table"));
            }
            a.inputs = h.b(p + 18)? as u32;
            a.rate = h.h(p + 20)?;
            a.total = nibbles(h.d(p + 28)?);
            if h.b(p + 17)? != 0 {
                a.start = nibbles(h.d(p + 24)?);
                a.end = a.total
            }
            a.code = Code::parse(h.b(p + 16)?)?;
            pair(&mut a)?;
            let mut data = h.off(8)?;
            if h.id(data)? == *b"LABL" {
                data += h.off(data + 4)?
            }
            let step = h.off(p + 80)?;
            for c in &mut a.channels {
                c.data = data + step * c.slot as u64;
                if a.code == Code::Dsp {
                    h.coef(c, p + 108 + c.slot as u64 * 48, true)?
                }
            }
        }
        b" HAL" => {
            if h.id(4)? != *b"PST\0" {
                return Err(Error::Bad("HPS head"));
            }
            h.big = true;
            a.rate = h.d(8)?;
            a.inputs = h.d(12)?;
            a.total = nibbles(h.d(24)?) + 1;
            a.code = Code::Dsp;
            pair(&mut a)?;
            let first = 128.max((16 + 56 * a.inputs as u64).next_multiple_of(32));
            a.gap = (4 + 8 * a.inputs).next_multiple_of(32);
            a.block = h.d(first)? / a.inputs;
            a.data = first + a.gap as u64;
            if a.block == 0 || a.block > 1 << 24 || a.block % 8 != 0 {
                return Err(Error::Bad("HPS block"));
            }
            let stride = a.block as u64 * a.inputs as u64 + a.gap as u64;
            let last = (a.total - 1) / (a.block / 8 * 14);
            let tail = first + last as u64 * stride;
            let next = h.off(tail + 8)?;
            if next >= first && next <= tail && (next - first).is_multiple_of(stride) {
                a.start = ((next - first) / stride) as u32 * (a.block / 8 * 14);
                a.end = a.total
            }
            a.pad = h.d(tail)? / a.inputs;
            for c in &mut a.channels {
                h.coef(c, 32 + c.slot as u64 * 56, true)?
            }
        }
        b"SShd" => {
            if h.id(32)? != *b"SSbd" {
                return Err(Error::Bad("ADS head"));
            }
            a.code = match h.d(8)? {
                1 | 0x80000001 => Code::P16,
                2 | 16 => Code::Vag,
                _ => return Err(Error::Unsupported("ADS codec")),
            };
            a.rate = h.d(12)?;
            a.inputs = h.d(16)?;
            a.block = h.d(20)?;
            pair(&mut a)?;
            let len = h.off(36)?;
            a.data = if end >= len + 2048 { 2048 } else { 40 };
            end = end.min(a.data + len);
            if a.inputs == 1 {
                a.block = a.code.shape().1
            }
        }
        b"VgS!" => {
            a.rate = h.d(8)?;
            let mut n = h.d(12)?;
            for j in 0..8 {
                let rate = h.d(8 + 8 * j)?;
                if rate == 0 {
                    break;
                }
                if rate != a.rate {
                    return Err(Error::Unsupported("VGS rates"));
                }
                n = n.min(h.d(12 + 8 * j)?);
                a.inputs += 1
            }
            a.total = n.checked_mul(28).ok_or(Error::TooBig)?;
            a.data = 128;
            a.block = 16;
            a.code = Code::Vag;
            pair(&mut a)?
        }
        b"XVAG" => {
            h.big = h.b(8)? & 1 != 0;
            a.data = h.off(4)?;
            let (p, len) = h.chunk(32, a.data, b"fmat", false)?;
            if len < 28 || len >= 36 && h.d(p + 28)? > 1 {
                return Err(Error::Unsupported("XVAG layers"));
            }
            a.inputs = h.d(p)?;
            a.total = h.d(p + 8)?;
            a.rate = h.d(p + 20)?;
            pair(&mut a)?;
            match h.d(p + 4)? {
                6 => {
                    a.code = Code::Vag;
                    a.block = h.d(p + 16)?.checked_mul(16).ok_or(Error::TooBig)?
                }
                9 => {
                    let (q, n) = h.chunk(32, a.data, b"a9in", false)?;
                    if n < 24 {
                        return Err(Error::Short);
                    }
                    let mut setup = [0; 12];
                    setup[0] = 1;
                    setup[4..8].copy_from_slice(&h.id(q + 8)?);
                    return crate::sony::nine(&setup)?.track(
                        a.rate,
                        a.inputs,
                        &[(a.data, end.saturating_sub(a.data))],
                        h.d(q + 20)?,
                        Some(a.total as u64),
                    );
                }
                _ => return Err(Error::Unsupported("XVAG codec")),
            }
        }
        [b'M', b'S', b'F', _] => {
            h.big = true;
            let ty = h.d(4)?;
            a.data = 64;
            a.inputs = h.d(8)?;
            a.rate = h.d(16)?;
            pair(&mut a)?;
            end = end.min(64 + h.off(12)?);
            if (4..=6).contains(&ty) && a.inputs <= 2 {
                if a.rate == u32::MAX {
                    a.rate = 44100
                }
                let joint = (ty == 4) as u8;
                let mut extra = [1, 0, 0, 0, 0, 0, joint, 0, joint, 0, 1, 0, 0, 0];
                extra[2..6].copy_from_slice(&a.rate.to_le_bytes());
                let kind = even::Kind::new(Codec::Atrac3, [96, 152, 192][ty as usize - 4] * a.inputs, 1024)
                    .warm(2)
                    .extra(&extra);
                return kind.track(a.rate, a.inputs, &[(64, end.saturating_sub(64))], 1162, None);
            }
            a.code = match ty {
                0 | 1 => Code::P16,
                3 => Code::Vag,
                _ => return Err(Error::Unsupported("MSF codec")),
            };
            a.block = a.code.shape().1;
            let flags = h.d(20)?;
            if flags != u32::MAX && flags & 3 != 0 {
                let (u, w) = a.code.shape();
                let span = |n: u32| (n / (w * a.inputs)).saturating_mul(u);
                a.start = span(h.d(24)?);
                a.end = span(h.d(24)?.saturating_add(h.d(28)?))
            }
            h.big = ty == 0;
        }
        b"THP\0" => return thp(h),
        _ => return super::nx::parse(h, probe),
    }
    a.big = h.big;
    if a.block > 0 {
        let size = end.checked_sub(a.data).ok_or(Error::Short)?;
        let pad = a.pad;
        blocks(&mut a, size)?;
        if pad > 0 {
            a.pad = pad
        }
    }
    finish(a, end)
}

struct Film {
    big: bool,
    blocks: u32,
    first: (u64, u64),
    pos: (u64, u64),
    k: u32,
    at: u64,
}
impl Film {
    fn take(&mut self, s: File, ch: u8) -> Res<(u64, usize, u32)> {
        let (p, size) = self.pos;
        if size < 16 || size > s.len().saturating_sub(p) {
            return Err(Error::Short);
        }
        let num = |b: [u8; 4]| if self.big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) };
        let next = num(read(s, p)?) as u64;
        let audio = p + 16 + num(read(s, p + 8)?) as u64;
        let bytes = num(read(s, p + 12)?) as u64;
        if bytes < 80 || audio + bytes > p + size {
            return Err(Error::Short);
        }
        let plane = num(read(s, audio)?) as u64;
        let frames = num(read(s, audio + 4)?);
        if frames == 0
            || frames > 16384
            || plane > 16384
            || plane * ch as u64 + 80 > bytes
            || plane != frames.div_ceil(14) as u64 * 8
        {
            return Err(Error::Bad("THP audio size"));
        }
        self.pos = (p + size, next);
        self.k += 1;
        self.at += frames as u64;
        Ok((audio, plane as usize * ch as usize, frames))
    }
}
impl Reader for Film {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.k >= self.blocks || self.at >= t.length() {
            return Ok(None);
        }
        let at = self.at;
        let (p, bytes, n) = self.take(s, t.channels)?;
        let head = 8 + t.channels as usize * 36;
        let b = out.get_mut(..head + bytes).ok_or(Error::Short)?;
        if t.channels == 1 {
            s.read_full(p, &mut b[..40])?;
            s.read_full(p + 72, &mut b[40..44])?;
            s.read_full(p + 80, &mut b[44..])?
        } else {
            s.read_full(p, b)?
        }
        packet(b.len(), at, n)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        self.k = 0;
        self.at = 0;
        self.pos = self.first;
        while self.k < self.blocks && self.at < to {
            let old = (self.pos, self.at);
            self.take(s, t.channels)?;
            if self.at > to {
                (self.pos, self.at) = old;
                self.k -= 1;
                break;
            }
        }
        Ok(self.at)
    }
}
fn thp(h: &mut Head) -> Res<Track> {
    h.big = true;
    if !matches!(h.d(4)?, 0x10000 | 0x11000) {
        h.big = false
    }
    let p = h.off(32)?;
    if h.d(p)? != 2 || h.w.get(p + 4, 2)? != [0, 1] {
        return Err(Error::Unsupported("THP components"));
    }
    let q = p + match h.d(4)? {
        0x10000 => 28,
        0x11000 => 32,
        _ => return Err(Error::Bad("THP version")),
    };
    let ch = h.d(q)?;
    let rate = h.d(q + 4)?;
    let frames = h.off(q + 8)?;
    let blocks = h.d(20)?;
    if !(1..=2).contains(&ch) || blocks == 0 || blocks > 200000 || blocks as u64 * 96 > h.w.len() {
        return Err(Error::Bad("THP head"));
    }
    let first = (h.off(40)?, h.off(24)?);
    let mut t = stream(Codec::Adpcm, rate, ch, 0, Some(frames), 16384, 32848)?;
    t.extra = even::Kind::adpcm(if h.big { 20 } else { 21 }, 4, 0, 1).setup(rate);
    Ok((t, Box::new(Film { big: h.big, blocks, first, pos: first, k: 0, at: 0 })))
}
