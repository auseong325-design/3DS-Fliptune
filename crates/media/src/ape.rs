// SPDX-License-Identifier: MIT
use crate::second::*;
struct Monkey {
    starts: Vec<u64>,
    index: usize,
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<32>(s, 0)?;
    let mut r = Rd::new(&h[4..]);
    let version = r.u16le()?;
    if version < 3930 {
        return Err(Error::Unsupported("APE before 3.93"));
    }
    let probe = i.is_some();
    let size = s.len();
    let end = crate::apev2::read_end(s, size, i)?;
    let (level, flags, pf, last, count, bits, ch, rate, table, n, first, tail) = if version >= 3980 {
        r.skip(2)?;
        let desc = r.u32le()? as u64;
        let header = r.u32le()? as u64;
        let n = r.u32le()? as u64;
        let wav = r.u32le()? as u64;
        if desc < 52 || header < 24 {
            return Err(Error::Bad("APE descriptor"));
        }
        let tail = u32::from_le_bytes(read(s, 32)?);
        let b = read::<24>(s, desc)?;
        let mut h = Rd::new(&b);
        (
            h.u16le()?,
            h.u16le()?,
            h.u32le()?,
            h.u32le()?,
            h.u32le()?,
            h.u16le()?,
            h.u16le()?,
            h.u32le()?,
            desc + header,
            n,
            desc + header + n + wav,
            tail,
        )
    } else {
        let level = r.u16le()?;
        let flags = r.u16le()?;
        let ch = r.u16le()?;
        let rate = r.u32le()?;
        let wav = r.u32le()? as u64;
        let tail = r.u32le()?;
        let count = r.u32le()?;
        let last = r.u32le()?;
        let mut table = if flags & 4 != 0 { 36 } else { 32 };
        let n = if flags & 16 != 0 {
            let c = u32::from_le_bytes(read(s, table)?);
            table += 4;
            c
        } else {
            count
        } as u64
            * 4;
        if flags & 32 == 0 {
            table += wav
        }
        (
            level,
            flags,
            if version >= 3950 { 294_912 } else { 73_728 },
            last,
            count,
            if flags & 1 != 0 {
                8
            } else if flags & 8 != 0 {
                24
            } else {
                16
            },
            ch,
            rate,
            table,
            n,
            table + n,
            tail,
        )
    };
    let end = end.checked_sub(tail as u64).ok_or(Error::Short)?;
    if count == 0
        || count > 65535
        || n < 4 * count as u64
        || last == 0
        || last > pf
        || first >= end
        || ch > 2
        || !matches!(bits, 8 | 16 | 24 | 32)
    {
        return Err(Error::Bad("APE header"));
    }
    // Neither console could keep up with "Insane", and nearly all of its files are too long for a packet, too.
    if level >= 5000 {
        return Err(Error::Unsupported("APE Insane"));
    }
    let total = pf as u64 * (count - 1) as u64 + last as u64;
    let mut t = stream(Codec::Ape, rate, ch.into(), bits as u8, Some(total), if count == 1 { last } else { pf }, 1)?;
    for v in [version, level, flags] {
        t.extra.extend_from_slice(&v.to_le_bytes())
    }
    let mut starts = Vec::new();
    if !probe {
        let b = bytes(s, table, 4 * count as u64, 262144)?;
        let mut r = Rd::new(&b[4..]);
        starts.try_reserve_exact(count as usize + 1).map_err(|_| Error::NoMemory)?;
        let mut pos = first;
        for j in 1..=count {
            starts.push(pos);
            let next = if j == count { end } else { r.u32le()? as u64 };
            // The copy was broken off: the whole frames before that can be heard.
            if next > end && j > 1 {
                starts.pop();
                break;
            }
            if next <= pos || next > end || next - pos > (2 << 20) - 16 {
                return Err(Error::Bad("APE seek table"));
            }
            t.packet_bytes = t.packet_bytes.max((next - pos) as u32 + 16);
            pos = next;
        }
        starts.push(pos);
    }
    Ok((t, Box::new(Monkey { starts, index: 0 })))
}
impl Reader for Monkey {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let Some(&end) = self.starts.get(self.index + 1) else { return Ok(None) };
        let at = self.index as u64 * t.packet_frames as u64;
        let frames = (t.length() - at).min(t.packet_frames as u64) as u32;
        let p = self.starts[self.index];
        let shift = (p - self.starts[0]) & 3;
        let p = p - shift;
        let data = (end - p).next_multiple_of(4);
        let len = 8 + data as usize;
        let b = out.get_mut(..len).ok_or(Error::Short)?;
        b[..4].copy_from_slice(&frames.to_le_bytes());
        b[4..8].copy_from_slice(&(shift as u32).to_le_bytes());
        let n = s.read_at(p, &mut b[8..])?;
        if (n as u64) < end - p {
            return Err(Error::Short);
        }
        b[8 + n..].fill(0);
        self.index += 1;
        packet(len, at, frames)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        if to >= t.length() {
            self.index = self.starts.len() - 1;
            return Ok(t.length());
        }
        self.index = ((to / t.packet_frames as u64) as usize).min(self.starts.len() - 1);
        Ok(self.index as u64 * t.packet_frames as u64)
    }
}
#[test]
fn broken_off() {
    let mut b = b"MAC ".to_vec();
    b.extend(3990u16.to_le_bytes().into_iter().chain([0; 2]));
    b.extend([52u32, 24, 12, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()));
    b.resize(52, 0);
    b.extend([2000u16, 0].iter().flat_map(|n| n.to_le_bytes()));
    b.extend([294_912u32, 100, 3].iter().flat_map(|n| n.to_le_bytes()));
    b.extend([16u16, 2].iter().flat_map(|n| n.to_le_bytes()));
    b.extend([44_100u32, 88, 188, 288].iter().flat_map(|n| n.to_le_bytes()));
    b.resize(400, 7);
    let frames = |b: &[u8]| {
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(b.to_vec())), "").unwrap();
        assert_eq!(d.stream().frames, Some(2 * 294_912 + 100));
        d.seek(294_912 * 2).unwrap();
        d.seek(0).unwrap();
        let mut buf = alloc::vec![0; 1000];
        core::iter::from_fn(|| d.next(&mut buf).unwrap()).count()
    };
    assert_eq!((frames(&b), frames(&b[..250]), frames(&b[..200])), (3, 1, 1));
    b[52..54].copy_from_slice(&5000u16.to_le_bytes());
    assert_eq!(crate::probe(&mut &b[..], "").err(), Some(Error::Unsupported("APE Insane")));
}
#[test]
fn overlap() {
    let mut d = Monkey { starts: alloc::vec![0, 5, 12], index: 1 };
    let t = stream(Codec::Ape, 44100, 2, 16, Some(11), 10, 20).unwrap();
    let mut b = [0; 16];
    d.next(&mut &b"123456789012"[..], &t, &mut b).unwrap();
    assert_eq!(&b, b"\x01\0\0\0\x01\0\0\0\x356789012")
}

#[test]
fn legacy_ape_blocks_and_seek() {
    for (version, frames) in [(3930u16, 73_728u32), (3940, 73_728), (3950, 294_912)] {
        let mut b = b"MAC ".to_vec();
        // Peak, explicit seek count and an embedded WAVE header precede the table.
        b.extend([version, 2000, 4 | 16, 2].iter().flat_map(|n| n.to_le_bytes()));
        b.extend([44100u32, 4, 0, 2, 73, 0, 2, 0, 52, 65].iter().flat_map(|n| n.to_le_bytes()));
        b.resize(80, 7);
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(b.clone())), "old.ape").unwrap();
        assert_eq!(d.stream().frames, Some(u64::from(frames) + 73));
        assert_eq!(&d.stream().extra[..2], &version.to_le_bytes());
        let mut out = [0; 64];
        d.next(&mut out).unwrap().unwrap();
        assert_eq!(&out[..4], &frames.to_le_bytes());
        d.seek(u64::from(frames) + 1).unwrap();
        let last = d.next(&mut out).unwrap().unwrap();
        assert_eq!(last.at, u64::from(frames));
        assert_eq!(&out[..8], &[73, 0, 0, 0, 1, 0, 0, 0]);
        assert!(d.next(&mut out).unwrap().is_none());
        b[4..6].copy_from_slice(&3920u16.to_le_bytes());
        assert_eq!(crate::probe(&mut &b[..], "old.ape").err(), Some(Error::Unsupported("APE before 3.93")));
    }
}
