// SPDX-License-Identifier: MIT
use crate::second::*;
const RATES: [u32; 4] = [44100, 48000, 37800, 32000];
/// The bands put together again come out this much later. What a file says about its length does not count it.
const LATE: u32 = 481;
fn var(r: &mut Rd) -> Res<u64> {
    let mut n = 0;
    for _ in 0..8 {
        let b = r.u8()?;
        n = (n << 7) | (b & 127) as u64;
        if b < 128 {
            return Ok(n);
        }
    }
    Err(Error::Bad("MPC number"))
}
fn chunk(s: File, p: u64, end: u64) -> Res<([u8; 2], u64, u64)> {
    let mut b = [0; 10];
    let n = s.read_at(p, &mut b)?;
    let mut r = Rd::new(&b[..n]);
    let key = r.array()?;
    let size = var(&mut r)?;
    if size < r.at as u64 || p + size > end {
        return Err(Error::Bad("MPC chunk"));
    }
    Ok((key, p + r.at as u64, p + size))
}
struct Muse {
    pos: u64,
    end: u64,
    index: u64,
    marks: Vec<u64>,
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    let end = s.len();
    let end = crate::apev2::read_end(s, end, i)?;
    let h = read::<4>(s, 0)?;
    let mut pos = 4;
    let t = if &h == b"MPCK" {
        let mut count = 0;
        let b = loop {
            let (key, p, e) = chunk(s, pos, end)?;
            pos = e;
            if &key == b"SH" {
                break bytes(s, p, e - p, 64)?;
            }
            count += 1;
            if count > 128 {
                return Err(Error::Bad("MPC stream header"));
            }
        };
        let mut r = Rd::new(&b);
        r.skip(4)?;
        if r.u8()? != 8 {
            return Err(Error::Unsupported("MPC version"));
        }
        let samples = var(&mut r)?;
        let skip = var(&mut r)?;
        let extra = r.array::<2>()?;
        let rate = *RATES.get((extra[0] >> 5) as usize).ok_or(Error::Bad("MPC rate"))?;
        let pf = 1152 << ((extra[1] & 3) * 2);
        let mut t = stream(
            Codec::Mpc8,
            rate,
            1 + (extra[1] >> 4) as u32,
            0,
            Some(samples.checked_sub(skip).ok_or(Error::Bad("MPC skip"))?),
            pf,
            262144,
        )?;
        t.extra = extra.to_vec();
        t.start = u32::try_from(skip).ok().and_then(|n| n.checked_add(LATE)).ok_or(Error::TooBig)?;
        t
    } else {
        if h[3] & 15 != 7 {
            return Err(Error::Unsupported("MPC version"));
        }
        let count = u32::from_le_bytes(read(s, 4)?);
        let b = read::<16>(s, 8)?;
        pos = 24 * 8 + 8;
        let last = (u16::from_le_bytes([b[14], b[15]]) >> 4) & 2047;
        let total = count as u64 * 1152;
        let frames = if b[15] & 128 != 0 && (1..=1152).contains(&last) && count != 0 {
            Some(total - 1152 + last as u64)
        } else {
            total.checked_sub(LATE as u64)
        };
        let mut t = stream(Codec::Mpc7, RATES[(b[2] & 3) as usize], 2, 0, frames, 1152, 131088)?;
        t.extra = b.to_vec();
        t.start = LATE;
        t
    };
    Ok((t, Box::new(Muse { pos, end, index: 0, marks: alloc::vec![pos] })))
}
impl Muse {
    fn step(&mut self, s: File, t: &Stream, out: Option<&mut [u8]>) -> Res<Option<Packet>> {
        let at = self.index * t.packet_frames as u64;
        if t.length() != 0 && at >= t.length() + t.start as u64 {
            return Ok(None);
        }
        if self.index.is_multiple_of(64) && self.index / 64 == self.marks.len() as u64 && self.marks.len() < 32768 {
            self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.marks.push(self.pos);
        }
        let len = if t.codec == Codec::Mpc7 {
            let p = self.pos / 32 * 4;
            if p >= self.end {
                return Ok(None);
            }
            let bits = (self.pos % 32) as u32;
            let mut b = [0; 8];
            let n = s.read_at(p, &mut b)?;
            if n < 4 || bits > 12 && n < 8 {
                return Err(Error::Short);
            }
            let mut r = Rd::new(&b);
            let words = (r.u32le()? as u64) << 32 | r.u32le()? as u64;
            let size = ((words >> (44 - bits)) & 0xfffff) as u32;
            let n = (bits + 20 + size).div_ceil(32) * 4;
            if p + n as u64 > self.end {
                return Err(Error::Short);
            }
            if let Some(out) = out {
                let b = out.get_mut(..4 + n as usize).ok_or(Error::Short)?;
                b[..4].copy_from_slice(&(bits + 20).to_le_bytes());
                s.read_full(p, &mut b[4..])?
            }
            self.pos += 20 + size as u64;
            4 + n as usize
        } else {
            let mut count = 0;
            loop {
                if self.pos == self.end {
                    return Ok(None);
                }
                let (key, p, e) = chunk(s, self.pos, self.end)?;
                if &key == b"SE" {
                    return Ok(None);
                }
                if &key == b"AP" {
                    if e == p || e - p > t.packet_bytes as u64 {
                        return Err(Error::Bad("MPC packet"));
                    }
                    let len = (e - p) as usize;
                    if let Some(out) = out {
                        s.read_full(p, out.get_mut(..len).ok_or(Error::Short)?)?
                    }
                    self.pos = e;
                    break len;
                }
                self.pos = e;
                count += 1;
                if count > 128 {
                    return Err(Error::Bad("MPC metadata"));
                }
            }
        };
        self.index += 1;
        packet(len, at, t.packet_frames)
    }
}
impl Reader for Muse {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        self.step(s, t, Some(out))
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let end = t.length() + t.start as u64;
        if end != 0 && to >= end {
            self.index = end.div_ceil(t.packet_frames as u64);
            self.pos = self.end;
            return Ok(end);
        }
        let goal = (to / t.packet_frames as u64).saturating_sub(if t.codec == Codec::Mpc7 { 32 } else { 1 });
        if goal > 2097152 {
            return Err(Error::TooBig);
        }
        let k = (goal as usize / 64).min(self.marks.len() - 1);
        self.index = k as u64 * 64;
        self.pos = self.marks[k];
        while self.index < goal {
            if self.step(s, t, None)?.is_none() {
                break;
            }
        }
        Ok(self.index * t.packet_frames as u64)
    }
}
#[test]
fn split_word() {
    let mut b = b"MP+\x07\x02\0\0\0".to_vec();
    b.resize(24, 0);
    b.extend([0x40, 0, 0, 0, 0, 0, 0, 0]);
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
    // The sound comes 481 frames late, and those are not counted in the length.
    assert_eq!((d.stream().start, d.stream().length()), (481, 2 * 1152 - 481));
    let mut out = [0; 16];
    assert_eq!(d.next(&mut out).unwrap().unwrap().len, 8);
    assert_eq!(out[0], 28);
    assert_eq!(d.next(&mut out).unwrap().unwrap().at, 1152);
}
