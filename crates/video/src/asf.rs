// SPDX-License-Identifier: MIT
//! Windows Media: ASF. Only the pictures; `Sound` leaves the sound to `ft_media`, which knows this file for itself.
use super::*;
use ft_media::asf::{parts, sent, Part};

pub(super) struct Asf {
    first: u64,
    count: u64,
    stride: u32,
    preroll: u32,
    id: u8,
    buf: Vec<u8>,
    parts: Vec<Part>,
    loaded: Option<u64>,
    span: i64,
}
/// The packet of the file, and the piece in it
#[derive(Clone, Copy, Default)]
pub(super) struct At {
    packet: u64,
    piece: usize,
}
impl Asf {
    fn load(&mut self, w: &mut Input<impl Source>, packet: u64) -> Res<()> {
        if self.loaded != Some(packet) {
            self.loaded = None;
            self.parts.clear();
            w.copy(self.first + packet * self.stride as u64, self.stride as u64, &mut self.buf)?;
            if parts(&self.buf, self.id, self.preroll, &mut self.parts).is_err() {
                // a damaged one: the next begins at a known place
                self.parts.clear();
            }
            self.loaded = Some(packet);
        }
        Ok(())
    }
}
impl row::Row for Asf {
    type At = At;
    fn step(&mut self, w: &mut Input<impl Source>, at: &mut At, mut out: Option<&mut Vec<u8>>) -> Res<Option<Packet>> {
        // of the picture that is being put together: number, bytes so far, all of them, time, whether it is a whole one
        let mut whole: Option<(u32, usize, usize, u32, bool)> = None;
        while at.packet < self.count {
            self.load(w, at.packet)?;
            let Some(v) = self.parts.get(at.piece) else {
                *at = At { packet: at.packet + 1, piece: 0 };
                continue;
            };
            at.piece += 1;
            if v.offset == 0 {
                let total = if v.total == 0 { v.len } else { v.total };
                whole = Some((v.seq, 0, total, v.ms, v.key));
                if total > MAX {
                    whole = None;
                }
                if let Some(out) = &mut out {
                    out.clear();
                }
            }
            let Some((seq, done, total, ms, key)) = &mut whole else { continue };
            if *seq != v.seq || *done != v.offset || v.len > *total - *done {
                whole = None; // the rest of it lies in the damaged place
                continue;
            }
            if let Some(out) = &mut out {
                out.try_reserve(v.len).map_err(|_| Error::NoMemory)?;
                out.extend_from_slice(&self.buf[v.p..v.p + v.len]);
            }
            *done += v.len;
            if done == total {
                let pts = (*ms as i64 - self.preroll as i64) * 1000;
                return Ok(Some(Packet { track: 0, pts, dts: pts, duration: self.span, key: *key }));
            }
        }
        Ok(None)
    }
    fn before(&mut self, w: &mut Input<impl Source>, to: i64) -> Option<At> {
        let ms = to / 1000;
        let (mut lo, mut hi) = (0, self.count);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            let n = self.stride.min(64) as usize;
            match w.get(self.first + mid * self.stride as u64, n).and_then(|b| sent(b, self.stride)) {
                Ok(t) if t as i64 > ms => hi = mid,
                Ok(_) => lo = mid,
                Err(_) => return None,
            }
        }
        // the packets are sent before the pictures in them are shown
        Some(At { packet: lo, piece: 0 })
    }
}
/// A stream with pictures: its number, the track, and its width and height
fn pictures(b: &[u8], id: u8) -> Option<(u8, Track, u16, u16)> {
    let size = b.get(9..11).map(|n| le(n) as usize)?;
    let f = b.get(11..11 + size.min(b.len() - 11)).filter(|f| f.len() >= 40)?;
    let v = Video::named([f[16], f[17], f[18], f[19]])?;
    let mut t = Track::new(0, Kind::Picture(v));
    t.extra = f[40..].to_vec();
    t.bits = f[14];
    t.letters([f[16], f[17], f[18], f[19]]);
    Some((id, t, le(&f[4..8]).try_into().ok()?, (le(&f[8..12]) as i32).unsigned_abs().try_into().ok()?))
}
pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<row::Reader<Asf>> {
    let end = le64(w.get(16, 8)?);
    let (mut p, mut limit) = (30, end.min(w.end));
    let mut a = Asf {
        first: 0,
        count: 0,
        stride: 0,
        preroll: 0,
        id: 0,
        buf: Vec::new(),
        parts: Vec::new(),
        loaded: None,
        span: 0,
    };
    let mut best: Option<(u8, Track, u16, u16)> = None;
    let (mut sound, mut length) = (false, 0i64);
    let mut mute = false;
    let mut span = [0u32; 128];
    while p + 24 <= limit {
        let b = w.get(p, 24)?;
        let (key, size) = (le(&b[..4]), le64(&b[16..24]));
        let next = p.checked_add(size).filter(|n| size >= 24 && *n <= limit);
        p += 24;
        // the packets, of which a copy that was broken off has only some
        if key == 0x75b22636 && size >= 50 {
            break;
        }
        let next = next.ok_or(BAD)?;
        match key {
            0x2211b3fb | 0x298ae614 => return Err(Error::Unsupported("ASF DRM")),
            0x8cabdca1 if size >= 104 => {
                let b = w.get(p + 40, 40)?;
                length = (le64(&b[..8]) / 10).min(1 << 60) as i64;
                a.preroll = le64(&b[16..24]).min(u32::MAX as u64) as u32;
                a.stride = le(&b[28..32]);
                if a.stride != le(&b[32..36]) {
                    return Err(Error::Unsupported("variable ASF packet size"));
                }
            }
            0xb7dc0791 if size >= 78 => {
                let b = w.get(p, (size - 24).min(4096) as usize)?;
                let (kind, id) = (le(&b[..4]), b[48]);
                if b[49] & 128 != 0 {
                    return Err(Error::Unsupported("ASF DRM"));
                }
                if kind == 0xbc19efc0 {
                    if let Some(v) = pictures(&b[54..], id & 127) {
                        let points = |v: &(u8, Track, u16, u16)| v.2 as u32 * v.3 as u32;
                        if best.as_ref().is_none_or(|b| points(b) < points(&v)) {
                            best = Some(v);
                        }
                    }
                }
                if kind == 0xf8699e40 {
                    if !ft_media::ALL_CODECS && matches!(b.get(54..56), Some([0x62 | 0x63, 1])) {
                        mute = true;
                    } else {
                        sound = true;
                    }
                }
            }
            // what newer files say about a stream, and the list that this stands in
            0x14e6a5cb if size >= 88 => {
                let b = w.get(p, 64)?;
                span[b[48] as usize & 127] = le64(&b[52..60]).min(u32::MAX as u64) as u32 / 10;
                // the description itself may follow behind some names
                let names = (le(&b[60..62]), le(&b[62..64]));
                p += 64;
                for _ in 0..names.0 {
                    p += 4 + le(&w.get(p, 4)?[2..]) as u64;
                }
                for _ in 0..names.1 {
                    p += 22 + le(&w.get(p, 22)?[18..]) as u64;
                }
                if p + 24 <= next {
                    continue;
                }
            }
            0x5fbf03b5 if size >= 46 => {
                p += 22;
                continue;
            }
            _ => {}
        }
        p = next;
        if p >= end {
            limit = w.end;
        }
    }
    let (id, track, width, height) = best.ok_or(Error::Unsupported("video"))?;
    if !(16..=262_144).contains(&a.stride) || p + 26 > w.end {
        return Err(BAD);
    }
    a.first = p + 26;
    a.count = (w.end - a.first) / a.stride as u64;
    a.id = id;
    (info.width, info.height) = (width, height);
    info.duration = (length - a.preroll as i64 * 1000).max(0);
    info.add(track)?;
    if sound {
        info.lend(Audio::Wma2)?;
    } else if mute {
        info.add(Track::new(u64::MAX, Kind::Mute))?;
    }
    a.span = span[id as usize] as i64;
    if a.span == 0 {
        a.span = rate(&mut a, w)?;
    }
    info.fps = (1_000_000, a.span.clamp(1, u32::MAX as i64) as u32);
    Ok(row::Reader::new(a, At::default()))
}
/// How long a picture stands: the shortest time between two of the first ones that is no accident
pub(super) fn rate<R: row::Row<At: Default>>(row: &mut R, w: &mut Input<impl Source>) -> Res<i64> {
    let (mut at, mut last, mut times) = (R::At::default(), None, Vec::new());
    for _ in 0..48 {
        let Ok(Some(p)) = row.step(w, &mut at, None) else { break };
        if let Some(d) = last.map(|t| p.pts - t).filter(|d| (10_000..=1_000_000).contains(d)) {
            times.push(d);
        }
        last = Some(p.pts);
    }
    times.sort_unstable();
    Ok(times.get(times.len() / 2).copied().unwrap_or(40_000))
}
