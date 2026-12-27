// SPDX-License-Identifier: MIT
use crate::second::*;
struct True {
    offsets: Vec<u64>,
    index: usize,
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    let h = read::<22>(s, 0)?;
    let mut r = Rd::new(&h[4..]);
    if r.u16le()? != 1 {
        return Err(Error::Unsupported("encrypted TTA"));
    }
    let ch = r.u16le()?;
    let bits = r.u16le()?;
    let rate = r.u32le()?;
    let total = r.u32le()?;
    if !matches!(bits, 8 | 16 | 24) || !(1000..=384000).contains(&rate) || total == 0 {
        return Err(Error::Bad("TTA"));
    }
    let frames = rate * 256 / 245;
    let count = total.div_ceil(frames);
    if count > 65535 {
        return Err(Error::TooBig);
    }
    let mut at = 26 + 4 * count as u64;
    let probe = i.is_some();
    let end = s.len();
    let end = crate::apev2::read_end(s, end, i)?;
    if at >= end {
        return Err(Error::Short);
    }
    let mut t = stream(Codec::Tta, rate, ch.into(), bits as u8, Some(total as u64), frames, 1)?;
    t.extra = h.to_vec();
    let mut offsets = Vec::new();
    if !probe {
        let table = bytes(s, 22, 4 * count as u64, 262144)?;
        let mut r = Rd::new(&table);
        offsets.try_reserve_exact(count as usize + 1).map_err(|_| Error::NoMemory)?;
        offsets.push(at);
        for _ in 0..count {
            let n = r.u32le()?;
            if !(4..=2 << 20).contains(&n) {
                return Err(Error::Bad("TTA size"));
            }
            at += n as u64;
            if at > end {
                break; // the copy was broken off: what is there can be heard
            }
            offsets.push(at);
            t.packet_bytes = t.packet_bytes.max(n)
        }
    }
    Ok((t, Box::new(True { offsets, index: 0 })))
}
impl Reader for True {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let Some(&end) = self.offsets.get(self.index + 1) else { return Ok(None) };
        let pos = self.offsets[self.index];
        let len = (end - pos) as usize;
        s.read_full(pos, out.get_mut(..len).ok_or(Error::Short)?)?;
        let at = self.index as u64 * t.packet_frames as u64;
        self.index += 1;
        packet(len, at, t.packet_frames.min((t.length() - at) as u32))
    }
    fn seek(&mut self, _: File, t: &Stream, to: u64) -> Res<u64> {
        let to = to.min(t.length());
        let pf = t.packet_frames as u64;
        if to == t.length() {
            self.index = self.offsets.len() - 1;
            return Ok(to);
        }
        self.index = ((to / pf) as usize).min(self.offsets.len() - 1);
        Ok(self.index as u64 * pf)
    }
}
#[test]
fn partial() {
    let mut b = b"TTA1\x01\0\x01\0\x10\0".to_vec();
    for v in [2450u32, 2561, 0, 4, 5, 0] {
        b.extend_from_slice(&v.to_le_bytes())
    }
    b.extend_from_slice(b"1234abcde");
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b.clone())), "").unwrap();
    assert_eq!(d.seek(2560), Ok(2560));
    let mut out = [0; 5];
    assert_eq!(d.next(&mut out).unwrap().unwrap().frames, 1);
    assert_eq!(&out, b"abcde");
    assert_eq!(d.seek(u64::MAX), Ok(2561));
    assert_eq!(d.next(&mut out), Ok(None));
    // without the last block
    b.truncate(38);
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
    assert_eq!(d.next(&mut out).unwrap().unwrap().len, 4);
    assert_eq!((d.next(&mut out), d.seek(2560), d.next(&mut out)), (Ok(None), Ok(2560), Ok(None)));
}
