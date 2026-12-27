// SPDX-License-Identifier: MIT
//! Deluxe Paint pages, Escape catalogues and paired Delphine packets.
use super::*;

pub(super) struct Anm {
    table: u64,
    pages: u64,
    count: u64,
    fps: u32,
}
impl Anm {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<(Self, u32)> {
        let h = w.get(0, 1280)?;
        if &h[16..20] != b"ANIM" || le(&h[4..6]) != 256 || h[24] != 0 || h[28] != 0 || h[29] != 1 || h[31] != 1 {
            return Err(BAD);
        }
        let pages = le(&h[6..8]) as u64;
        let count = (le(&h[8..12]) as u64).saturating_sub(u64::from(h[26] != 0));
        let table = le(&h[14..16]) as u64;
        let fps = le(&h[68..70]);
        if !(1..=120).contains(&fps)
            || !(1..=256).contains(&pages)
            || count == 0
            || count > pages * 32768
            || table < 1280
        {
            return Err(BAD);
        }
        info.width = le(&h[20..22]) as u16;
        info.height = le(&h[22..24]) as u16;
        info.duration = us(count, fps);
        let mut t = Track::new(0, Kind::Picture(Video::Anm));
        t.extra = h[128..].to_vec();
        info.add(t)?;
        Ok((Self { table, pages, count, fps }, fps))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
    ) -> Res<Option<Packet>> {
        loop {
            if at.n >= self.count {
                return Ok(None);
            }
            if at.n == at.end {
                // Pages can be in any physical order.
                for i in 0..self.pages {
                    let h = w.get(self.table + 6 * i, 6)?;
                    if le(&h[..2]) as u64 != at.n {
                        continue;
                    }
                    let count = le(&h[2..4]);
                    if count == 0 || count >= 32764 {
                        return Err(BAD);
                    }
                    let sizes = self.table + 1536 + (i << 16) + 8;
                    at.part = sizes as u32;
                    at.p = sizes + 2 * count as u64;
                    at.end = at.n + count as u64;
                    break;
                }
                if at.end == at.n {
                    return Err(BAD);
                }
            }
            let size = le(w.get(at.part as u64, 2)?) as u64;
            if size == 0 {
                // A zero-length delta holds the last picture for another tick.
                at.part += 2;
                at.n += 1;
                continue;
            }
            let keep = w.wants(0);
            take(w, out.filter(|_| keep), &[], at.p, size)?;
            at.p += size;
            at.part += 2;
            let pts = us(at.n, self.fps);
            at.n += 1;
            return Ok(Some(Packet { track: 0, pts, dts: pts, duration: us(at.n, self.fps) - pts, key: at.n == 1 }));
        }
    }
}

pub(super) fn cin(w: &mut Input<impl Source>, at: &mut At, out: Option<&mut Vec<u8>>) -> Res<Option<Packet>> {
    if at.part != 0 {
        // The first burst can be several seconds. DPCM state survives packet boundaries.
        let n = at.part.min(32768);
        at.part -= n;
        let n = n as u64;
        let keep = w.wants(1);
        take(w, out.filter(|_| keep), &[], at.p, n)?;
        at.p += n;
        let mut packet = pc::sound(at, 22050, n - u64::from(at.heard == 0))?;
        if let Some(p) = packet.as_mut() {
            p.key = p.pts == 0;
        }
        return Ok(packet);
    }
    if at.p + 16 > w.end {
        return Ok(None);
    }
    let h = w.get(at.p, 16)?;
    if h[12..] != [0x55, 0xaa, 0x55, 0xaa] {
        return Err(BAD);
    }
    let colors = le(&h[2..4]) as i16;
    let mode = u8::from(colors < 0);
    let count = colors.unsigned_abs();
    let size = le(&h[4..8]) as u64 + count as u64 * (3 + mode as u64);
    at.part = le(&h[8..12]);
    if count > 256 || size > MAX as u64 - 4 || at.part > MAX as u32 {
        return Err(BAD);
    }
    let front = [mode, count as u8, (count >> 8) as u8, h[0]];
    let keep = w.wants(0);
    take(w, out.filter(|_| keep), &front, at.p + 16, size)?;
    at.p += 16 + size;
    let pts = us(at.n, 12);
    at.n += 1;
    Ok(Some(Packet { track: 0, pts, dts: pts, duration: us(at.n, 12) - pts, key: at.n == 1 }))
}

pub(super) struct Rpl {
    cat: Vec<[u32; 3]>,
    per: u32,
    fps: u32,
    unit: u32,
}
fn decimal(b: &[u8]) -> Res<u32> {
    let b = b.split(|n| !n.is_ascii_digit()).next().ok_or(BAD)?;
    core::str::from_utf8(b).map_err(|_| BAD)?.parse().map_err(|_| BAD)
}
impl Rpl {
    pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<(Self, u32, u32)> {
        let b = w.get(0, w.end.min(4096) as usize)?;
        let mut h = b.split(|&v| v == 10).skip(4);
        let mut line = || decimal(h.next().ok_or(BAD)?);
        let video = match line()? {
            124 => Video::Escape124,
            130 => Video::Escape130,
            _ => return Err(BAD),
        };
        info.width = line()?.try_into().map_err(|_| BAD)?;
        info.height = line()?.try_into().map_err(|_| BAD)?;
        if line()? != 16 {
            return Err(BAD);
        }
        let fps = line()?;
        if !(1..=60).contains(&fps) {
            return Err(BAD);
        }
        info.add(Track::new(0, Kind::Picture(video)))?;
        let (fmt, hz, ch, bits) = (line()?, line()?, line()?, line()?);
        let (mut rate, mut unit) = (0, 0);
        if matches!(fmt, 1 | 101) && matches!(bits, 8 | 16) && matches!(ch, 1 | 2) && (1000..=192000).contains(&hz) {
            unit = ch * bits / 8;
            rate = hz;
            values(info, hz, ch, if bits == 8 { pcm::Kind::Unsigned } else { pcm::Kind::Int }, (bits / 8) as u8)?;
        }
        let (per, last) = (line()?, line()?);
        if !(1..=256).contains(&per) || video == Video::Escape130 && per != 1 || last > 65535 {
            return Err(BAD);
        }
        line()?;
        line()?;
        let mut cursor = line()? as u64;
        let mut cat = Vec::new();
        cat.try_reserve_exact(last as usize + 1).map_err(|_| Error::NoMemory)?;
        for _ in 0..=last {
            if cursor >= w.end {
                return Err(BAD);
            }
            let text = w.get(cursor, (w.end - cursor).min(96) as usize)?;
            let row = text.split(|&v| v == 10).next().ok_or(BAD)?;
            cursor += row.len() as u64 + 1;
            let mut ints = row.split(|v| matches!(v, b',' | b';'));
            let mut value = || decimal(ints.next().ok_or(BAD)?);
            let (p, n, m) = (value()?, value()?, value()?);
            if p as u64 + n as u64 + m as u64 > w.end || n < 8 || m > 16 << 20 || unit > 0 && !m.is_multiple_of(unit) {
                return Err(BAD);
            }
            cat.push([p, n, m]);
        }
        info.duration = us(cat.len() as u64 * per as u64, fps);
        Ok((Self { cat, per, fps, unit }, fps, rate))
    }
    pub(super) fn step(
        &self,
        w: &mut Input<impl Source>,
        at: &mut At,
        out: Option<&mut Vec<u8>>,
        rate: u32,
    ) -> Res<Option<Packet>> {
        if at.part != 0 {
            let n = at.part.min(16384);
            let keep = w.wants(1);
            take(w, out.filter(|_| keep), &[], at.p, n as u64)?;
            at.p += n as u64;
            at.part -= n;
            return pc::sound(at, rate, (n / self.unit) as u64);
        }
        let Some(&[start, bytes, audio]) = self.cat.get((at.n / self.per as u64) as usize) else { return Ok(None) };
        if at.n.is_multiple_of(self.per as u64) {
            at.p = start as u64;
        }
        let n = if self.per == 1 { bytes } else { le(w.get(at.p + 4, 4)?) };
        let end = start as u64 + bytes as u64;
        if n < 8 || n > MAX as u32 || at.p + n as u64 > end {
            return Err(BAD);
        }
        let keep = w.wants(0);
        take(w, out.filter(|_| keep), &[], at.p, n as u64)?;
        at.p += n as u64;
        let pts = us(at.n, self.fps);
        at.n += 1;
        if at.n.is_multiple_of(self.per as u64) && self.unit != 0 {
            at.p = end;
            at.part = audio;
        }
        Ok(Some(Packet { track: 0, pts, dts: pts, duration: us(at.n, self.fps) - pts, key: at.n == 1 }))
    }
}
