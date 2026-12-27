// SPDX-License-Identifier: MIT
use crate::second::*;
struct Tak {
    pos: u64,
    first: u64,
    end: u64,
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    let end = s.len();
    let mut end = crate::apev2::read_end(s, end, i)?;
    let mut p = 4;
    let mut meta = Vec::new();
    let mut span = None;
    for _ in 0..256 {
        let [key, a, b, c] = read(s, p)?;
        p += 4;
        let n = u32::from_le_bytes([a, b, c, 0]) as u64;
        if p + n > end {
            return Err(Error::Short);
        }
        match key & 127 {
            0 => {
                p += n;
                if let Some(len) = span {
                    end = end.min(p + len)
                }
                if meta.len() < 10 || p >= end {
                    return Err(Error::Bad("TAK metadata"));
                }
                let mut v = 0u128;
                for (j, b) in meta[..10].iter().enumerate() {
                    v |= (*b as u128) << (8 * j)
                }
                if !matches!(v & 63, 2 | 4) {
                    return Err(Error::Unsupported("TAK encoder"));
                }
                let size = ((v >> 10) & 15) as usize;
                let samples = ((v >> 14) & 0x7ffffffff) as u64;
                let rate = 6000 + ((v >> 52) & 0x3ffff) as u32;
                let bits = 8 + ((v >> 70) & 31) as u8;
                let ch = 1 + ((v >> 75) & 15) as u32;
                let q =
                    *[3, 4, 6, 8, 4096, 8192, 16384, 512, 1024, 2048].get(size).ok_or(Error::Bad("TAK duration"))?;
                let pf = if size < 4 { rate * q / 32 } else { q };
                if pf > 16384 || bits > 32 {
                    return Err(Error::Bad("TAK parameters"));
                }
                let mut t =
                    stream(Codec::Tak, rate, ch, bits, (samples != 0).then_some(samples), pf, pf * ch * 4 + 4096)?;
                t.extra = meta;
                return Ok((t, Box::new(Tak { pos: p, first: p, end })));
            }
            1 if n >= 13 => meta = bytes(s, p, n - 3, 128)?,
            7 if n == 11 => {
                let v = u64::from_le_bytes(read(s, p)?);
                span = Some((v & 0xffffffffff) + (v >> 40))
            }
            _ => {}
        }
        p += n
    }
    Err(Error::Bad("TAK metadata count"))
}
fn number(b: &[u8]) -> Option<u32> {
    if b.len() < 8 || b[..2] != [255, 160] || b[2] & 4 != 0 {
        return None;
    }
    let mut bits = 40 + 16 * (b[2] & 1) as usize;
    if b[2] & 2 != 0 {
        let bit = |n: usize| b.get(n / 8).map(|x| (x >> (n % 8)) & 1);
        let ch = 1 + ((b.get(bits / 8 + 9)? >> 3) & 15) as usize;
        bits += 80;
        if bit(bits - 1)? != 0 {
            bits += 6;
            if bit(bits - 1)? != 0 {
                bits += 6 * ch
            }
        }
        let mut ext = false;
        for _ in 0..6 {
            ext |= bit(bits)? != 0;
            bits += 1
        }
        if ext {
            bits += 25
        }
    }
    let n = bits.div_ceil(8);
    let header = b.get(..n + 3)?;
    let mut crc = 0xb704ce;
    for &x in &header[..n] {
        crc ^= (x as u32) << 16;
        for _ in 0..8 {
            crc = (crc << 1) ^ if crc & 0x800000 != 0 { 0x1864cfb } else { 0 }
        }
    }
    (crc == u32::from_le_bytes([b[n], b[n + 1], b[n + 2], 0])).then_some(u32::from_le_bytes([b[2], b[3], b[4], 0]) >> 3)
}
fn find(s: File, mut p: u64, end: u64) -> Res<Option<(u64, u32)>> {
    let mut buf = [0; 2048];
    while end.saturating_sub(p) >= 8 {
        let n = s.read_at(p, &mut buf)?;
        if n < 8 {
            break;
        }
        let step = if n == buf.len() { n - 48 } else { n };
        for j in 0..step {
            if p + j as u64 >= end {
                break;
            }
            if buf[j] == 255 {
                if let Some(i) = number(&buf[j..n]) {
                    return Ok(Some((p + j as u64, i)));
                }
            }
        }
        p += step as u64;
    }
    Ok(None)
}
impl Reader for Tak {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.pos == self.end {
            return Ok(None);
        }
        // A damaged place is passed over, unless it is very long.
        let Some((p, i)) = find(s, self.pos, self.end.min(self.pos + (4 << 20)))? else { return Ok(None) };
        let most = self.end.min(p + t.packet_bytes as u64);
        let end = find(s, p + 8, most)?.map_or(most, |v| v.0);
        let len = (end - p) as usize;
        s.read_full(p, out.get_mut(..len).ok_or(Error::Short)?)?;
        self.pos = end;
        let at = i as u64 * t.packet_frames as u64;
        let frames = t.frames.map_or(t.packet_frames, |n| n.saturating_sub(at).min(t.packet_frames as u64) as u32);
        packet(len, at, frames)
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let (mut l, mut h, mut at) = (self.first, self.end, 0);
        self.pos = l;
        while l < h {
            let m = l + (h - l) / 2;
            if let Some((p, i)) = find(s, m, h.saturating_add(7).min(self.end).min(m + t.packet_bytes as u64 + 8))? {
                let pos = i as u64 * t.packet_frames as u64;
                if pos <= to {
                    self.pos = p;
                    at = pos;
                    l = p + 8;
                    continue;
                }
            }
            h = m
        }
        Ok(at)
    }
}
/// Heads as the encoder writes them: the checksum stands with its lowest byte first.
#[test]
fn heads() {
    for (n, head) in [(1, [255, 160, 8, 0, 0, 0x26, 6, 0xC6]), (2, [255, 160, 16, 0, 0, 0x36, 0xB2, 0xDC])] {
        assert_eq!(number(&head), Some(n));
        for i in 0..8 {
            let mut bad = head;
            bad[i] ^= 0x80;
            assert_eq!(number(&bad), None);
        }
    }
}
#[test]
fn short_headers() {
    for n in 0..64 {
        let mut b = [0xff; 64];
        b[1] = 160;
        b[2] = 3;
        assert_eq!(number(&b[..n]), None)
    }
}
