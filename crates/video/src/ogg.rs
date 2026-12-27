// SPDX-License-Identifier: MIT
//! Ogg with pictures: Theora, and what was called OGM. Only the pictures; `Sound` leaves the sound to `ft_media`.
use super::*;

pub(super) struct Ogg {
    serial: u32,
    /// Theora: bits of the granule that count from the last whole picture, and what the first picture is called
    shift: u32,
    first: u64,
    kind: Way,
    rate: (u32, u32),
    data: u64,
}
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Theora,
    Vp8,
    /// OGM: the packets of an AVI, each behind a small head
    Avi,
}
/// The page, how many of its pieces are gone, the number of the next picture if it is known, and whether what comes first
/// is the rest of a picture that nobody has seen the beginning of
#[derive(Clone, Copy)]
pub(super) struct At {
    page: u64,
    piece: usize,
    next: Option<u64>,
    torn: bool,
}
struct Page {
    /// The number of the last picture that ends on it
    last: Option<u64>,
    sizes: Vec<u8>,
    data: u64,
    next: u64,
    goes_on: bool,
}
impl Ogg {
    /// The page at this place, or the next one of our stream behind it
    fn page(&self, w: &mut Input<impl Source>, mut p: u64) -> Res<Option<Page>> {
        while p + 27 <= w.end {
            let b = w.get(p, 27)?;
            if &b[..4] != b"OggS" {
                // damaged: the next page begins somewhere
                let n = (w.end - p).min(4096) as usize;
                let b = w.get(p, n)?;
                p += b.windows(4).skip(1).position(|x| x == b"OggS").map_or(n - 3, |i| i + 1) as u64;
                continue;
            }
            let (flags, granule, serial, n) = (b[5], le64(&b[6..14]), le(&b[14..18]), b[26] as usize);
            let sizes = w.get(p + 27, n)?.to_vec();
            let data = p + 27 + n as u64;
            let next = data + sizes.iter().map(|n| *n as u64).sum::<u64>();
            if serial != self.serial || p < self.data {
                p = next;
                continue;
            }
            let last = (granule != u64::MAX).then(|| {
                if self.kind == Way::Vp8 {
                    return (granule >> 32).saturating_sub(1);
                }
                let whole = granule >> self.shift;
                let n = whole + (granule & ((1 << self.shift) - 1));
                n.saturating_sub(self.first)
            });
            return Ok(Some(Page { last, sizes, data, next, goes_on: flags & 1 != 0 }));
        }
        Ok(None)
    }
    fn time(&self, n: u64) -> i64 {
        us(n.saturating_mul(self.rate.1 as u64), self.rate.0)
    }
}
impl row::Row for Ogg {
    type At = At;
    fn step(&mut self, w: &mut Input<impl Source>, at: &mut At, mut out: Option<&mut Vec<u8>>) -> Res<Option<Packet>> {
        if let Some(out) = &mut out {
            out.clear();
        }
        let (mut size, mut first) = (0u64, 0);
        while let Some(page) = self.page(w, at.page)? {
            if at.piece == 0 {
                at.torn |= page.goes_on && size == 0;
                if at.torn && !page.goes_on {
                    at.torn = false;
                }
            }
            if at.piece >= page.sizes.len() {
                (at.page, at.piece) = (page.next, 0);
                continue;
            }
            let mut from = page.data + page.sizes[..at.piece].iter().map(|n| *n as u64).sum::<u64>();
            let mut ends = false;
            let mut here = 0;
            while !ends && at.piece < page.sizes.len() {
                let n = page.sizes[at.piece];
                here += n as u64;
                ends = n < 255;
                at.piece += 1;
            }
            if size == 0 && here > 0 {
                first = w.get(from, 1)?[0];
            }
            size += here;
            if size > MAX as u64 {
                return Err(Error::TooBig);
            }
            if let Some(out) = out.as_mut().filter(|_| !at.torn) {
                out.try_reserve(here as usize).map_err(|_| Error::NoMemory)?;
                while here > 0 {
                    let n = here.min(PAGE as u64);
                    out.extend_from_slice(w.get(from, n as usize)?);
                    from += n;
                    here -= n;
                }
            }
            if !ends {
                (at.page, at.piece) = (page.next, 0);
                continue;
            }
            // counted back from the last picture that ends on this page
            let later = page.sizes[at.piece..].iter().filter(|n| **n < 255).count() as u64;
            let number = page.last.map(|n| n.saturating_sub(later)).or(at.next);
            at.next = number.map(|n| n.saturating_add(1));
            let (torn, bytes) = (core::mem::take(&mut at.torn), core::mem::take(&mut size));
            // a head, or a picture that is the same as the one before
            let front = 1 + (first >> 6 | (first & 2) << 1) as usize;
            let (head, empty) = match self.kind {
                Way::Theora => (first & 128 != 0, bytes == 0),
                Way::Vp8 => (first == b'O' && page.last == Some(0), bytes == 0),
                Way::Avi => (first & 1 != 0, bytes <= front as u64),
            };
            let Some(number) = number.filter(|_| !torn && !head && !empty) else {
                if head {
                    at.next = Some(0);
                }
                if let Some(out) = &mut out {
                    out.clear();
                }
                continue;
            };
            let pts = self.time(number);
            let duration = self.time(1);
            if let Some(out) = out.filter(|_| self.kind == Way::Avi) {
                out.drain(..front);
            }
            let key = match self.kind {
                Way::Theora => first & 0x40 == 0,
                Way::Vp8 => first & 1 == 0,
                Way::Avi => first & 8 != 0,
            };
            return Ok(Some(Packet { track: 0, pts, dts: pts, duration, key }));
        }
        Ok(None)
    }
    fn before(&mut self, w: &mut Input<impl Source>, to: i64) -> Option<At> {
        let (mut lo, mut hi) = (self.data, w.end);
        while hi - lo > 2 * PAGE as u64 {
            let mid = (lo + hi) / 2;
            match self.page(w, mid) {
                Ok(Some(p)) if p.last.is_some_and(|n| self.time(n) <= to) && p.next < hi => lo = p.next,
                Ok(_) => hi = mid,
                Err(_) => return None,
            }
        }
        Some(At { page: lo, piece: 0, next: None, torn: false })
    }
}
/// Matroska puts the three heads of Theora one behind the other, with their lengths in steps of 255.
pub(super) fn heads(b: &[u8]) -> Res<Vec<u8>> {
    let mut rest = b.strip_prefix(&[2]).ok_or(BAD)?;
    let mut sizes = [0; 3];
    for n in &mut sizes[..2] {
        loop {
            let (&x, b) = rest.split_first().ok_or(BAD)?;
            rest = b;
            *n += x as usize;
            if x < 255 {
                break;
            }
        }
    }
    sizes[2] = rest.len().checked_sub(sizes[0] + sizes[1]).ok_or(BAD)?;
    let mut out = Vec::with_capacity(rest.len() + 6);
    for n in sizes {
        let (one, b) = rest.split_at(n);
        out.extend(u16::try_from(n).map_err(|_| BAD)?.to_be_bytes());
        out.extend(one);
        rest = b;
    }
    Ok(out)
}
pub(super) fn open(w: &mut Input<impl Source>, info: &mut Info) -> Res<row::Reader<Ogg>> {
    let mut found: Option<(Ogg, Track)> = None;
    let mut sound = false;
    let mut p = 0;
    // the first packets of all streams stand at the beginning
    for _ in 0..12 {
        let b = w.get(p, 27)?;
        if &b[..4] != b"OggS" || b[5] & 2 == 0 {
            break;
        }
        let (serial, n) = (le(&b[14..18]), b[26] as usize);
        let size: u64 = w.get(p + 27, n)?.iter().map(|n| *n as u64).sum();
        let at = p + 27 + n as u64;
        let b = w.get(at, size.min(512) as usize)?;
        if b.len() >= 42 && b.starts_with(b"\x80theora") {
            let version = be(&b[7..10]);
            let place = (b[20] as u16, b[21] as u16);
            (info.width, info.height) = (be(&b[14..17]) as u16, be(&b[17..20]) as u16);
            let coded = ((be(&b[10..12]) as u16).wrapping_mul(16), (be(&b[12..14]) as u16).wrapping_mul(16));
            // what the decoder gives is the picture without its hidden edge
            if place != (0, 0) && (info.width > coded.0 || info.height > coded.1) {
                return Err(BAD);
            }
            let rate = (be(&b[22..26]) as u32, be(&b[26..30]) as u32);
            let sar = (be(&b[30..33]) as u32, be(&b[33..36]) as u32);
            if sar.0 > 0 && sar.1 > 0 {
                info.sar = sar;
            }
            let shift = (be(&b[40..42]) >> 5) as u32 & 31;
            let first = (version >= 0x30201) as u64;
            let ogg = Ogg { serial, shift, first, kind: Way::Theora, rate, data: 0 };
            found.get_or_insert((ogg, Track::new(0, Kind::Picture(Video::Theora))));
        } else if b.len() >= 26 && b.starts_with(b"OVP80\x01") {
            (info.width, info.height) = (be(&b[8..10]) as u16, be(&b[10..12]) as u16);
            let rate = (be(&b[18..22]) as u32, be(&b[22..26]) as u32);
            let ogg = Ogg { serial, shift: 0, first: 0, kind: Way::Vp8, rate, data: 0 };
            found.get_or_insert((ogg, Track::new(0, Kind::Picture(Video::Vp8))));
        } else if b.len() >= 53 && b.starts_with(b"\x01video") {
            let Some(v) = Video::named([b[9], b[10], b[11], b[12]]) else { break };
            let unit = le64(&b[17..25]).clamp(1, 1 << 31) as u32;
            (info.width, info.height) = (le(&b[45..49]) as u16, le(&b[49..53]) as u16);
            let ogg = Ogg { serial, shift: 0, first: 0, kind: Way::Avi, rate: (10_000_000, unit), data: 0 };
            found.get_or_insert((ogg, Track::new(0, Kind::Picture(v))));
        } else {
            sound |= [&b"\x01vorbis"[..], b"OpusHead", b"\x7fFLAC", b"fLaC", b"Speex", b"\x01audio"]
                .iter()
                .any(|s| b.starts_with(s));
        }
        p = at + size;
    }
    let (mut ogg, mut track) = found.ok_or(Error::Unsupported("video"))?;
    if ogg.rate.0 == 0 || ogg.rate.1 == 0 {
        return Err(BAD);
    }
    info.fps = ogg.rate;
    if ogg.kind == Way::Theora {
        // three heads, each with its length before it
        let (mut heads, mut piece, mut at) = (Vec::new(), Vec::new(), 0);
        'pages: while let Some(page) = ogg.page(w, at)? {
            let mut from = page.data;
            for n in &page.sizes {
                piece.extend_from_slice(w.get(from, *n as usize)?);
                from += *n as u64;
                if piece.len() > 65_000 {
                    return Err(Error::TooBig);
                }
                if *n < 255 {
                    heads.push(core::mem::take(&mut piece));
                    if heads.len() == 3 {
                        break 'pages;
                    }
                }
            }
            at = page.next;
        }
        for head in heads {
            track.extra.extend((head.len() as u16).to_be_bytes());
            track.extra.extend(head);
        }
    }
    info.add(track)?;
    if sound {
        info.lend(Audio::Vorbis)?;
    }
    // the last page of the pictures tells how long it is
    for back in [1u64 << 16, 1 << 20] {
        let mut p = w.end.saturating_sub(back);
        while let Some(page) = ogg.page(w, p)? {
            if let Some(n) = page.last {
                info.duration = ogg.time(n.saturating_add(1));
            }
            p = page.next;
        }
        if info.duration > 0 {
            break;
        }
    }
    ogg.data = 0;
    Ok(row::Reader::new(ogg, At { page: 0, piece: 0, next: Some(0), torn: false }))
}
