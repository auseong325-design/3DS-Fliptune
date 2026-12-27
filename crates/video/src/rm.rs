// SPDX-License-Identifier: MIT
//! RealMedia: .rm and .rmvb. Only the pictures; `Sound` leaves the sound to `ft_media`, which knows this file for itself.
use super::*;

pub(super) struct Real {
    stream: (u16, u8),
    end: u64,
    /// Places of the pictures that stand for themselves: where the list lies and how many there are
    list: Option<(u64, u64)>,
    data: u64,
    span: i64,
}
/// A packet of the file, and how much of what is in it is gone already
#[derive(Clone, Copy, Default)]
pub(super) struct At {
    packet: u64,
    used: u32,
}
/// A number of 14 or 30 bits
fn number(b: &[u8], p: &mut usize) -> Res<u32> {
    let two = b.get(*p..*p + 2).ok_or(Error::Short)?;
    let n = be(two) as u32;
    *p += 2;
    if n & 0x4000 != 0 {
        return Ok(n & 0x3fff);
    }
    let more = b.get(*p..*p + 2).ok_or(Error::Short)?;
    *p += 2;
    Ok((n & 0x3fff) << 16 | be(more) as u32)
}
/// Where the contents of a packet lie, how long they are, its time and its flags
type Head = (u64, u32, u32, u8);
impl Real {
    /// The packet at this place and whether it has our pictures; then where the next one begins.
    fn head(&self, w: &mut Input<impl Source>, p: u64) -> Res<Option<(Head, bool, u64)>> {
        let p = if p == 0 { self.data } else { p };
        if p + 13 > self.end {
            return Ok(None);
        }
        let b = w.get(p, 13)?;
        let (version, len) = (be(&b[..2]), be(&b[2..4]) as u32);
        let front = 12 + (version == 1) as u32;
        let next = p + len as u64;
        if version > 1 || len < front || next > self.end {
            return Ok(None);
        }
        let ours = self.stream == (be(&b[4..6]) as u16, (b[10] >> 1).saturating_sub(1));
        Ok(Some(((p + front as u64, len - front, be(&b[6..10]) as u32, b[11]), ours, next)))
    }
}
impl row::Row for Real {
    type At = At;
    fn step(&mut self, w: &mut Input<impl Source>, at: &mut At, mut out: Option<&mut Vec<u8>>) -> Res<Option<Packet>> {
        // of the picture that comes in slices: its number, bytes so far, all of them, the places of the slices, time and key
        let (mut picture, mut done, mut slices, mut time) = (None, 0, Vec::new(), (0, false));
        while let Some(((p, len, ms, flags), ours, next)) = self.head(w, at.packet)? {
            if !ours || at.used >= len {
                *at = At { packet: next, used: 0 };
                continue;
            }
            let p = p + at.used as u64;
            let b = w.get(p, (len - at.used).min(16) as usize)?;
            let kind = b[0] >> 6;
            let mut n = 1 + (kind != 3) as usize;
            let (mut total, mut place) = (0, 0);
            let first = kind & 1 == 0 && b.get(1).ok_or(Error::Short)? & 127 == 1;
            let count = (b[0] as usize & 63) * 2 + 1;
            let mut number_of = 0;
            if kind != 1 {
                (total, place) = (number(b, &mut n)?, number(b, &mut n)?);
                number_of = *b.get(n).ok_or(Error::Short)?;
                n += 1;
            }
            let rest = (len - at.used).checked_sub(n as u32).ok_or(Error::Short)?;
            let from = p + n as u64;
            if kind & 1 != 0 {
                // whole; several of the other kind stand in one packet
                let (n_bytes, ms) = if kind == 3 { (total, place) } else { (rest, ms) };
                if n_bytes > rest || n_bytes == 0 {
                    *at = At { packet: next, used: 0 };
                    continue;
                }
                let begins = at.used == 0;
                *at = At { packet: at.packet, used: at.used + n as u32 + n_bytes };
                if let Some(out) = &mut out {
                    w.copy(from, n_bytes as u64, out)?;
                    out.splice(0..0, [0, 1, 0, 0, 0, 0, 0, 0, 0]);
                }
                let pts = ms as i64 * 1000;
                let key = flags & 2 != 0 && begins;
                return Ok(Some(Packet { track: 0, pts, dts: pts, duration: self.span, key }));
            }
            if first || picture != Some(number_of) {
                (picture, done, time) = (Some(number_of), 0, (ms, flags & 2 != 0));
                slices.clear();
                if let Some(out) = &mut out {
                    out.clear();
                }
            }
            // the last slice tells in the place of its own how long it is
            let size = if kind == 2 { rest.min(place) } else { rest };
            if slices.len() >= count.max(1) || done + size > total || total as usize > MAX {
                picture = None;
                *at = At { packet: next, used: 0 };
                continue;
            }
            slices.push(done);
            if let Some(out) = &mut out {
                let mut left = size as usize;
                let mut from = from;
                out.try_reserve(left).map_err(|_| Error::NoMemory)?;
                while left > 0 {
                    let n = left.min(PAGE);
                    out.extend_from_slice(w.get(from, n)?);
                    from += n as u64;
                    left -= n;
                }
            }
            done += size;
            *at = At { packet: at.packet, used: at.used + n as u32 + size };
            if kind == 2 || done == total {
                if let Some(out) = &mut out {
                    let places = slices.iter().flat_map(|s| [1u32.to_le_bytes(), s.to_le_bytes()]).flatten();
                    let front: Vec<u8> = core::iter::once(slices.len() as u8 - 1).chain(places).collect();
                    out.splice(0..0, front);
                }
                let pts = time.0 as i64 * 1000;
                return Ok(Some(Packet { track: 0, pts, dts: pts, duration: self.span, key: time.1 }));
            }
        }
        Ok(None)
    }
    fn before(&mut self, w: &mut Input<impl Source>, to: i64) -> Option<At> {
        let (at, n) = self.list?;
        let ms = (to / 1000) as u64;
        let (mut lo, mut hi) = (0, n);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if w.num(at + mid * 14 + 2, 4).ok()? > ms {
                hi = mid
            } else {
                lo = mid
            }
        }
        let place = w.num(at + lo * 14 + 6, 4).ok()?;
        (place >= self.data && place < self.end).then_some(At { packet: place, used: 0 })
    }
}
pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<row::Reader<Real>> {
    let mut r = Real { stream: (0, 0), end: 0, list: None, data: 0, span: 0 };
    let (mut p, mut lists, mut sound) = (0, 0, false);
    let mut best = 0;
    while p + 10 <= w.end {
        let b = w.get(p, 10)?;
        let (tag, size) = ([b[0], b[1], b[2], b[3]], be(&b[4..8]));
        match &tag {
            b"PROP" if size >= 50 => {
                let b = w.get(p, 50)?;
                info.duration = be(&b[30..34]) as i64 * 1000;
                lists = be(&b[38..42]);
                if be(&b[48..50]) & 0x200 != 0 {
                    return Err(Error::Unsupported("RealMedia DRM"));
                }
            }
            b"MDPR" if size >= 46 => {
                let b = w.get(p, size.min(PAGE as u64) as usize)?;
                let id = be(&b[10..12]) as u16;
                let speed = be(&b[16..20]);
                let name = 41 + b[40] as usize;
                let mime = b.get(name..).ok_or(BAD)?;
                let own = mime.first().and_then(|n| mime.get(1 + *n as usize..)).ok_or(BAD)?;
                let own = own.get(4..).unwrap_or(&[]);
                sound |= own.starts_with(b".ra") || own.starts_with(b"LSD:");
                // of several speeds of the same film the best
                if own.len() >= 26 && &own[4..8] == b"VIDO" && (best == 0 || speed > best) {
                    let v = match &own[8..12] {
                        b"RV10" => Video::Rv10,
                        b"RV20" | b"RVTR" => Video::Rv20,
                        b"RV30" => Video::Rv30,
                        b"RV40" => Video::Rv40,
                        _ => return Err(Error::Unsupported("video")),
                    };
                    (info.width, info.height) = (be(&own[12..14]) as u16, be(&own[14..16]) as u16);
                    let fps = be(&own[22..26]) as u32;
                    let mut t = Track::new(0, Kind::Picture(v));
                    t.extra = own[26..].to_vec();
                    info.tracks.clear();
                    info.fps = (fps, 65536);
                    info.add(t)?;
                    (r.stream, best) = ((id, 0), speed.max(1));
                }
            }
            b"DATA" => {
                r.data = p + 18;
                r.end = if size > 18 { (p + size).min(w.end) } else { w.end };
                break;
            }
            b".RMF" | b"CONT" | b"PROP" | b"MDPR" => {}
            _ if size < 10 => return Err(BAD),
            _ => {}
        }
        p += size.max(10);
    }
    if r.data == 0 || info.tracks.is_empty() {
        return Err(Error::Unsupported("video"));
    }
    while lists != 0 && lists + 20 <= w.end {
        let b = w.get(lists, 20)?;
        if &b[..4] != b"INDX" {
            break;
        }
        let (n, id, next) = (be(&b[10..14]), be(&b[14..16]) as u16, be(&b[16..20]));
        if id == r.stream.0 && n > 0 && lists + 20 + n * 14 <= w.end {
            r.list = Some((lists + 20, n));
            break;
        }
        if next <= lists {
            break;
        }
        lists = next;
    }
    if sound {
        info.lend(Audio::Cook)?;
    }
    r.span = if info.fps.0 > 65536 { 65536 * 1_000_000 / info.fps.0 as i64 } else { asf::rate(&mut r, w)? };
    info.fps = (1_000_000, r.span.clamp(1, 1 << 30) as u32);
    Ok(row::Reader::new(r, At::default()))
}
