// SPDX-License-Identifier: MIT
//! The sound of Xbox 360 games: XMA in packets of 2048 bytes, and WMA in a WAV of its own kind.
use crate::second::*;

const PACKET: u64 = 2048;
struct Xma {
    data: u64,
    packets: u64,
    first: bool,
    many: bool,
    // Physical packet and count of 512-sample frames before it, in the first stream only.
    before: Vec<(u32, u32)>,
    k: usize,
}
// XMA1's top bits number the packet. Count starts by following the 15-bit frame sizes instead.
fn starts(b: &[u8], head: u32) -> u32 {
    let mut bit = 32 + ((head >> 11) & 0x7fff) as usize;
    let mut count = 0;
    while bit + 15 <= b.len() * 8 && count < 63 {
        let i = bit / 8;
        let word = u32::from_be_bytes([0, b[i], b[i + 1], b.get(i + 2).copied().unwrap_or(0)]);
        let n = ((word >> (9 - bit % 8)) & 0x7fff) as usize;
        if !(16..0x7fff).contains(&n) {
            break;
        }
        count += 1;
        bit += n;
        if bit >= b.len() * 8 || b[(bit - 1) / 8] & (128 >> ((bit - 1) % 8)) == 0 {
            break;
        }
    }
    count
}
impl Xma {
    fn look(&mut self, s: File) -> Res<()> {
        let &(physical, _) = self.before.last().ok_or(Error::Short)?;
        let pos = self.data + physical as u64 * PACKET;
        if self.first {
            self.note(&bytes(s, pos, PACKET, 2048)?)
        } else {
            self.note(&read::<4>(s, pos)?)
        }
    }
    fn note(&mut self, b: &[u8]) -> Res<()> {
        let &(physical, before) = self.before.last().ok_or(Error::Short)?;
        let head = u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
        let mut skip = head & if self.first { 2047 } else { 255 };
        if self.first && skip & 0x700 == 0x100 {
            skip &= 255
        }
        let padding = skip == 2047 || skip == 255;
        let n = if padding {
            0
        } else if self.first {
            starts(b, head)
        } else {
            head >> 26
        };
        let step = if self.many && !padding { 1 + skip } else { 1 };
        self.before.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.before.push((physical + step, before + n));
        Ok(())
    }
    fn beyond(&self) -> bool {
        self.before[self.before.len() - 1].0 as u64 >= self.packets
    }
}
impl Reader for Xma {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let (physical, n) = self.before[self.k];
        if physical as u64 >= self.packets {
            return Ok(None);
        }
        s.read_full(self.data + physical as u64 * PACKET, out.get_mut(..PACKET as usize).ok_or(Error::Short)?)?;
        if self.k + 1 == self.before.len() {
            self.note(&out[..PACKET as usize])?
        }
        if self.many {
            if self.first {
                out[2] &= 0xf8
            }
            out[3] = 0;
        }
        let at = n as u64 * 512 + self.k as u64;
        self.k += 1;
        packet(PACKET as usize, at, 0)
    }
    fn seek(&mut self, s: File, _: &Stream, to: u64) -> Res<u64> {
        while !self.beyond() && self.before[self.before.len() - 1].1 as u64 * 512 < to {
            self.look(s)?
        }
        self.k = self.before.partition_point(|&(_, n)| n as u64 * 512 <= to).saturating_sub(3);
        Ok((self.before[self.k].1 as u64 * 512 + self.k as u64).min(to))
    }
}
pub(crate) fn bank(s: File, at: u64, len: u64, rate: u32, ch: u32, frames: u32, first: bool) -> Res<Track> {
    let mut b = [0u8; 172];
    let streams = ch.div_ceil(2);
    if !(1..=8).contains(&ch) {
        return Err(Error::Bad("XMA channels"));
    }
    if first {
        b[0] = 0x65;
        b[1] = 1;
        b[2] = 16;
        b[8] = streams as u8;
        b[11] = 2;
        for i in 0..streams as usize {
            let p = 12 + 20 * i;
            b[p + 4..p + 8].copy_from_slice(&rate.to_le_bytes());
            b[p + 17] = (ch - 2 * i as u32).min(2) as u8;
        }
    } else {
        b[0] = 0x66;
        b[1] = 1;
        b[2] = ch as u8;
        b[18] = streams as u8;
        b[4..8].copy_from_slice(&rate.to_le_bytes());
        b[24..28].copy_from_slice(&frames.to_le_bytes());
    }
    let (mut t, r) = parse(s, &b, at, at.checked_add(len).ok_or(Error::Short)?)?;
    if frames != 0 {
        t.guess = frames as u64
    }
    Ok((t, r))
}
/// `x` is the setup: of the first kind, of the second as it stands in WAV, or as it stood in a part of its own
pub(crate) fn parse(s: File, x: &[u8], data: u64, end: u64) -> Res<Track> {
    let little =
        |at: usize| x.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).ok_or(Error::Short);
    let big = |at: usize| little(at).map(u32::swap_bytes);
    let byte = |at: usize| x.get(at).map(|&b| b as u32).ok_or(Error::Short);
    // codec, rate, channels, streams, frames, and what the decoder wants
    let (codec, rate, ch, streams, frames, extra) = match x.first() {
        Some(0x65) => {
            let n = byte(8)?;
            let ch = (0..n.min(8) as usize).map(|i| byte(29 + 20 * i)).sum::<Res<u32>>()?;
            (Codec::Xma1, little(16)?, ch, n, 0, x.get(4..12 + 20 * n as usize).ok_or(Error::Short)?)
        }
        Some(0x66) => (Codec::Xma2, little(4)?, byte(2)?, byte(18)?, little(24)?, x.get(18..52).ok_or(Error::Short)?),
        Some(&v @ (3 | 4)) => {
            let (n, more) = (byte(1)?, if v == 4 { 8 } else { 0 });
            let ch = (0..n.min(8) as usize).map(|i| byte(32 + more + 4 * i)).sum::<Res<u32>>()?;
            (Codec::Xma2, big(12)?, ch, n, big(20 + more)?, x)
        }
        _ => return Err(Error::Bad("XMA setup")),
    };
    let packets = end.saturating_sub(data) / PACKET;
    if packets == 0 || packets > 1 << 17 || !(1..=8).contains(&streams) {
        return Err(Error::Bad("XMA data"));
    }
    let first = codec == Codec::Xma1;
    let many = streams > 1;
    if !(streams..=streams * 2).contains(&ch) || ch > 8 || end > s.len() {
        return Err(Error::Bad("XMA channels"));
    }
    let mut setup = extra.to_vec();
    let pair = if first {
        for i in 0..streams as usize {
            if !(1..=2).contains(&byte(29 + 20 * i)?) || little(16 + 20 * i)? != rate {
                return Err(Error::Bad("XMA1 streams"));
            }
        }
        setup.truncate(28);
        setup[4] = 1;
        setup[5] = 0;
        byte(29)?
    } else if x[0] == 0x66 {
        setup[0] = 1;
        setup[1] = 0;
        if streams != ch.div_ceil(2) {
            return Err(Error::Bad("XMA2 streams"));
        }
        let pair = ch.min(2);
        setup[2..6].copy_from_slice(&(if pair == 1 { 4u32 } else { 3 }).to_le_bytes());
        pair
    } else {
        let p = if x[0] == 4 { 40 } else { 32 };
        if setup.len() < p + streams as usize * 4 {
            return Err(Error::Short);
        }
        for i in 0..streams as usize {
            if !(1..=2).contains(&byte(p + 4 * i)?) {
                return Err(Error::Bad("XMA2 streams"));
            }
        }
        setup[1] = 1;
        setup.truncate(p + 4);
        byte(p)?
    };
    let mut t = stream(codec, rate, pair, 0, None, 32768, PACKET as u32)?;
    t.extra = [&(PACKET as u32).to_le_bytes()[..], &[0; 8], &setup].concat();
    let mut xma = Xma { data, packets, first, many, before: alloc::vec![(0, 0)], k: 0 };
    t.guess = frames as u64;
    if frames == 0 {
        for _ in 0..8 {
            if xma.beyond() {
                break;
            }
            xma.look(s)?
        }
        let (p, n) = xma.before[xma.before.len() - 1];
        t.guess = (n as u64 * 512 * packets / p as u64).max(1);
    }
    Ok((t, Box::new(xma)))
}

/// WMA with a table of the bytes that each packet will have become: xWMA
struct Xwma {
    data: u64,
    packets: u64,
    size: u32,
    /// Frames before each packet
    table: Vec<u32>,
    k: u64,
    start: u64,
    /// Of the packet before, plus one
    least: u64,
}
impl Xwma {
    /// The table counts without the first two frames that the decoder gives.
    fn place(&self) -> u64 {
        self.table[self.k as usize] as u64 + if self.k > 0 { self.start } else { 0 }
    }
}
impl Reader for Xwma {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.k >= self.packets {
            return Ok(None);
        }
        s.read_full(self.data + self.k * self.size as u64, out.get_mut(..self.size as usize).ok_or(Error::Short)?)?;
        // the last ones can stand at the same place
        let at = self.place().max(self.least);
        (self.k, self.least) = (self.k + 1, at + 1);
        packet(self.size as usize, at, 0)
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        let k = self.table.partition_point(|&at| at as u64 + self.start <= to);
        self.k = (k as u64).min(self.packets).saturating_sub(3);
        self.least = 0;
        Ok(self.place())
    }
}
pub(crate) fn xwma(s: File) -> Res<Track> {
    let mut p = 12;
    let (mut head, mut table, mut data) = (Vec::new(), Vec::new(), None);
    for _ in 0..64 {
        if p + 8 > s.len() {
            break;
        }
        let h = read::<8>(s, p)?;
        p += 8;
        let n = (u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64).min(s.len() - p);
        match &h[..4] {
            b"fmt " => head = bytes(s, p, n, 256)?,
            b"dpds" => table = bytes(s, p, n, 1 << 18)?,
            b"data" => data = Some((p, n)),
            _ => {}
        }
        p += n.next_multiple_of(2);
    }
    let (data, len) = data.ok_or(Error::Bad("no sound in xWMA"))?;
    let mut r = Rd::new(&head);
    let (tag, ch, rate, bps, size) = (r.u16le()?, r.u16le()? as u32, r.u32le()?, r.u32le()?, r.u16le()? as u32);
    let bits = r.u16le()?;
    let codec = match tag {
        0x161 => Codec::Wma2,
        0x162 => Codec::WmaPro,
        _ => return Err(Error::Unsupported("xWMA codec")),
    };
    // The file leaves the setup out, for there is only one: the length of the frames is written in every packet.
    let extra: &[u8] = match (codec, head.get(18..).filter(|x| x.len() >= 6)) {
        (_, Some(x)) => x,
        (Codec::Wma2, _) => &[0, 0, 0, 0, 31, 0],
        _ => &[16, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xE0, 0, 0, 0],
    };
    let wide = 2 * ch.max(1);
    let mut table: Vec<u32> =
        table.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) / wide).collect();
    let packets = (len / size.max(1) as u64).min(table.len() as u64);
    if packets == 0 || table.windows(2).any(|w| w[0] > w[1]) {
        return Err(Error::Bad("xWMA table"));
    }
    let all = table[packets as usize - 1];
    table.insert(0, 0);
    let mut t = stream(codec, rate, ch, 0, None, 32768, size)?;
    t.guess = all as u64;
    let start = if codec == Codec::Wma2 { 4096 >> (u32::from(rate <= 22050) + u32::from(rate <= 16000)) } else { 0 };
    // The length is no limit: the last packets hold what the decoder still owes.
    t.start = start;
    t.extra =
        [&size.to_le_bytes()[..], &(bits as u32).to_le_bytes(), &bps.saturating_mul(8).to_le_bytes(), extra].concat();
    Ok((t, Box::new(Xwma { data, packets, size, table, k: 0, start: start as u64, least: 0 })))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{sync::Arc, vec};
    #[test]
    fn interleaved() {
        for first in [true, false] {
            let mut b = vec![0u8; 2048 * 10];
            for (i, p) in b.chunks_exact_mut(2048).enumerate() {
                p[0] = if first { ((i as u8 / 2) << 4) | 8 } else { 4 };
                p[3] = 1;
                p[4..6].copy_from_slice(&64u16.to_be_bytes());
                p[16] = i as u8;
            }
            let mut src = Arc::new(b);
            let result = bank(&mut src, 0, 20480, 44100, 4, 0, first);
            if !crate::ALL_CODECS {
                assert!(matches!(result, Err(Error::Unsupported(_))));
                continue;
            }
            let (t, mut r) = result.unwrap();
            assert_eq!((t.channels, t.guess), (2, 2560));
            let mut out = vec![0; 2048];
            for i in 0..5 {
                let p = r.next(&mut src, &t, &mut out).unwrap().unwrap();
                assert_eq!((out[3], out[16], p.at), (0, i * 2, i as u64 * 513));
            }
            assert!(r.next(&mut src, &t, &mut out).unwrap().is_none());
            r.seek(&mut src, &t, 1600).unwrap();
            r.next(&mut src, &t, &mut out).unwrap().unwrap();
            assert_eq!(out[16], 2);
        }
    }
}
