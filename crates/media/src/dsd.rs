// SPDX-License-Identifier: MIT
use crate::second::*;
struct Dsd {
    data: u64,
    at: u64,
}
pub(super) fn parse(s: File, mut info: Option<&mut Info>) -> Res<Track> {
    let (codec, ch, hz, frames, block, data, size) = if &read::<4>(s, 0)? == b"DSD " {
        let b = read::<92>(s, 0)?;
        if u64::from_le_bytes(read(s, 4)?) != 28 || &b[28..32] != b"fmt " || &b[80..84] != b"data" {
            return Err(Error::Bad("DSF chunks"));
        }
        let tag = u64::from_le_bytes(read(s, 20)?);
        if let Some(i) = info.as_deref_mut().filter(|_| tag >= 92) {
            crate::second::tags(s, tag, i)?
        }
        let mut r = Rd::new(&b[32..]);
        if r.u64le()? != 52 || r.u32le()? != 1 || r.u32le()? != 0 {
            return Err(Error::Unsupported("DSF format"));
        }
        r.skip(4)?;
        let ch = r.u32le()?;
        let hz = r.u32le()?;
        let codec = match r.u32le()? {
            1 => Codec::DsdLsbfPlanar,
            8 => Codec::DsdMsbfPlanar,
            _ => return Err(Error::Bad("DSF bit order")),
        };
        let frames = r.u64le()? / 8;
        let block = r.u32le()?;
        r.skip(8)?;
        (codec, ch, hz, frames, block, 92, r.u64le()?.checked_sub(12).ok_or(Error::Short)?)
    } else {
        let size = u64::from_be_bytes(read(s, 4)?);
        if size > s.len().saturating_sub(12) || &read::<4>(s, 12)? != b"DSD " {
            return Err(Error::Bad("DFF form"));
        }
        let mut p = 16;
        let mut end = size + 12;
        let mut prop = None;
        let (mut compression, mut dst, mut index) = (None, None, None);
        let (mut ch, mut hz, mut data, mut size) = (0, 0, 0, 0);
        for _ in 0..512 {
            if p >= end {
                if let Some(next) = prop.take() {
                    end = next;
                    continue;
                }
                break;
            }
            let key = read::<4>(s, p)?;
            let n = u64::from_be_bytes(read(s, p + 4)?);
            p += 12;
            if p > end || n > end - p {
                return Err(Error::Short);
            }
            match &key {
                b"PROP" if n >= 4 && prop.is_none() && &read::<4>(s, p)? == b"SND " => {
                    prop = Some(end);
                    end = p + n;
                    p += 4;
                    continue;
                }
                b"FS  " if n == 4 => hz = u32::from_be_bytes(read(s, p)?),
                b"CHNL" if n >= 2 => ch = u16::from_be_bytes(read(s, p)?) as u32,
                b"CMPR" if n >= 4 => {
                    let tag = read::<4>(s, p)?;
                    if !matches!(&tag, b"DSD " | b"DST ") {
                        return Err(Error::Unsupported("DFF compression"));
                    }
                    if compression.replace(tag).is_some() {
                        return Err(Error::Bad("duplicate DFF compression"));
                    }
                }
                b"DST " if prop.is_none() => {
                    if dst.replace((p, n)).is_some() {
                        return Err(Error::Bad("duplicate DFF DST"));
                    }
                }
                b"DSTI" if prop.is_none() => {
                    if index.replace((p, n)).is_some() {
                        return Err(Error::Bad("duplicate DFF DST index"));
                    }
                }
                b"ID3 " => {
                    if let Some(i) = info.as_deref_mut() {
                        crate::second::tags(s, p, i)?
                    }
                }
                b"DSD " if prop.is_none() => {
                    data = p;
                    size = n
                }
                _ => {}
            }
            p += n.next_multiple_of(2)
        }
        if compression == Some(*b"DST ") {
            if data != 0 {
                return Err(Error::Bad("mixed DFF compression"));
            }
            return crate::dst::parse(s, ch, hz, dst.ok_or(Error::Bad("missing DFF DST"))?, index);
        }
        if dst.is_some() || index.is_some() {
            return Err(Error::Bad("DFF compression mismatch"));
        }
        if ch == 0 || size % ch as u64 != 0 {
            return Err(Error::Bad("DFF channels"));
        }
        (Codec::DsdMsbf, ch, hz, size / ch as u64, 4096, data, size)
    };
    if !matches!(hz, 2822400 | 5644800)
        && !(crate::ALL_CODECS && matches!(hz, 11_289_600 | 22_579_200) && matches!(ch, 1 | 2))
    {
        return Err(Error::Unsupported("DSD rate"));
    }
    if hz > 5_644_800 && (block < 512 || block % 32 != 0) {
        return Err(Error::Unsupported("DSD block size"));
    }
    if size > s.len().saturating_sub(data) || block == 0 || frames > size || ch > 8 {
        return Err(Error::Short);
    }
    let padded = if codec == Codec::DsdMsbf {
        frames
    } else {
        frames.checked_next_multiple_of(block as u64).ok_or(Error::TooBig)?
    };
    if padded.checked_mul(ch as u64).ok_or(Error::TooBig)? > size {
        return Err(Error::Short);
    }
    let mut t = stream(codec, hz / 8, ch, 1, Some(frames), block, block.checked_mul(ch).ok_or(Error::TooBig)?)?;
    t.start = crate::DSD_DELAY * (t.rate / 88_200);
    Ok((t, Box::new(Dsd { data, at: 0 })))
}
impl Reader for Dsd {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.at >= t.length() {
            return Ok(None);
        }
        let at = self.at;
        let p = self.data + at * t.channels as u64;
        let n = (t.length() - at).min(t.packet_frames as u64) as usize;
        let len = n * t.channels as usize;
        let b = out.get_mut(..len).ok_or(Error::Short)?;
        if t.codec == Codec::DsdMsbf || n == t.packet_frames as usize {
            s.read_full(p, b)?
        } else {
            for (c, plane) in b.chunks_exact_mut(n).enumerate() {
                s.read_full(p + c as u64 * t.packet_frames as u64, plane)?
            }
        }
        self.at += n as u64;
        packet(len, at, n as u32)
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        let pf = t.packet_frames as u64;
        // The last of its sound comes out behind the last byte.
        let end = t.length() + t.start as u64;
        self.at = if to >= end { t.length() } else { (to.min(t.length() - 1) / pf).saturating_sub(1) * pf };
        Ok(self.at)
    }
}
#[test]
fn planar_tail() {
    let mut d = Dsd { data: 0, at: 0 };
    let t = stream(Codec::DsdLsbfPlanar, 352800, 2, 1, Some(2), 4, 8).unwrap();
    let mut b = [0; 4];
    d.next(&mut &b"AB--CD--"[..], &t, &mut b).unwrap();
    assert_eq!(&b, b"ABCD")
}

#[test]
fn high_rate_planes_share_card_reads_and_survive_a_backward_seek() {
    use alloc::{sync::Arc, vec};
    use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    struct Card(Vec<u8>, Arc<AtomicUsize>);
    impl Source for Card {
        fn len(&self) -> u64 {
            self.0.len() as u64
        }
        fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
            assert!(out.len() <= 32_768);
            self.1.fetch_add(1, Relaxed);
            self.0.as_slice().read_at(at, out)
        }
    }
    if !crate::ALL_CODECS {
        return;
    }
    for (codec, rate, ch) in [
        (Codec::DsdLsbfPlanar, 2_822_400, 1u32),
        (Codec::DsdLsbfPlanar, 1_411_200, 2),
        (Codec::DsdMsbf, 1_411_200, 2),
    ] {
        let block = 4096;
        let bytes = block * ch;
        let t = stream(codec, rate, ch, 1, Some(32 * block as u64), block, bytes).unwrap();
        let count = Arc::new(AtomicUsize::new(0));
        let size = bytes as usize;
        let mut raw = vec![0; 92];
        for i in 0..32 {
            raw.extend(core::iter::repeat_n(i as u8, size));
        }
        let mut song = owned(Box::new(Card(raw, count.clone())), t, Box::new(Dsd { data: 92, at: 0 }));
        let mut out = vec![0; size];
        for i in 0..32 {
            let p = song.next(&mut out).unwrap().unwrap();
            assert_eq!((p.at, p.len), (i * 4096, size));
            assert!(out.iter().all(|&v| v == i as u8));
        }
        assert!(song.next(&mut out).unwrap().is_none());
        assert_eq!(count.load(Relaxed), 32 * size / 32_768);
        let actual = song.seek(9 * 4096 + 7).unwrap();
        let p = song.next(&mut out).unwrap().unwrap();
        assert_eq!(p.at, actual);
        assert!(out.iter().all(|&v| v as u64 == actual / 4096));
    }
}
