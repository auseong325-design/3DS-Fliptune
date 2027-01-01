// SPDX-License-Identifier: MIT
//! MPEG-H Audio Stream (MHAS) and the access units shared with MP4. The small decoder takes one
//! configuration, one channel-based signal group, and a fixed stereo output.
//! No sync-word search inside compressed payloads.
use crate::{render, second, Codec, Demux, Info, Packet, Stream, Study};
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use ft_base::{Error, Pane, Res, Source, Window};

const BAD: Error = Error::Bad("MHAS packet");
const MODE: Error = Error::Unsupported("MPEG-H profile or configuration");
const SYNC: &[u8] = b"\xc0\x01\xa5";
const READ: usize = 24 * 1024;
pub(super) const MAX: usize = 1664 + 2 + 64 + 5 + 2 * 7;
const MARKS: usize = 2048;
const N: u64 = 1024;

pub(super) fn known(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mhas") || ext.eq_ignore_ascii_case("mha"))
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}
impl Bits<'_> {
    fn take(&mut self, n: usize) -> Res<u32> {
        let mut v = 0;
        for _ in 0..n {
            let b = *self.data.get(self.at / 8).ok_or(Error::Short)?;
            v = v * 2 + u32::from((b >> (7 - self.at % 8)) & 1);
            self.at += 1;
        }
        Ok(v)
    }

    fn element(&mut self, kind: u32) -> Res<()> {
        if self.take(2)? != kind {
            return Err(MODE);
        }
        match kind {
            0 | 1 => {
                // No time-warped MDCT or full-band LPD. Noise filling,
                // including the optional IGF grid, remains available.
                if self.take(2)? != 0 {
                    return Err(MODE);
                }
                self.take(1)?;
                if self.take(1)? == 1 {
                    self.take(13 + kind as usize)?;
                }
                // QCE, shifted channel and stereo LPD signaling.
                if kind == 1 && self.take(4)? != 0 {
                    return Err(MODE);
                }
            }
            2 => {}                        // LFE
            3 if self.take(10)? == 0 => {} // Fill, no payload configuration.
            _ => return Err(MODE),
        }
        Ok(())
    }
}

pub(super) fn setup(cfg: &[u8]) -> Res<Stream> {
    if !(6..=64).contains(&cfg.len()) {
        return Err(MODE);
    }
    let mut b = Bits { data: cfg, at: 0 };
    let profile = b.take(8)?;
    let rate = match b.take(5)? {
        3 => 48000,
        4 => 44100,
        _ => return Err(MODE),
    };
    if !matches!(profile, 0x0b | 0x0c) || b.take(3)? != 1 || b.take(1)? != 0 {
        return Err(MODE);
    }
    b.take(1)?; // receiver delay compensation (one group)
    if b.take(2)? != 0 {
        return Err(MODE);
    }
    let channels = b.take(6)?;
    let (elements, limit): (&[u32], u32) = match channels {
        1 => (&[0], 768),
        2 => (&[1], 1536),
        6 if profile == 0x0c => (&[1, 0, 2, 1], 1664),
        _ => return Err(MODE),
    };
    // Single channel-based signal group, same layout as the reference.
    if b.take(8)? != 0 || b.take(5)? + 1 != channels || b.take(1)? != 0 {
        return Err(MODE);
    }
    let count = 1 + b.take(4)? as usize;
    if !(elements.len()..=elements.len() + 1).contains(&count) || b.take(1)? != 0 {
        return Err(MODE);
    }
    for &kind in elements {
        b.element(kind)?;
    }
    if count > elements.len() {
        b.element(3)?;
    }
    if b.take(1)? != 0 || b.at.div_ceil(8) != cfg.len() {
        return Err(MODE);
    }
    if b.take(cfg.len() * 8 - b.at)? != 0 {
        return Err(BAD);
    }
    let mut s = second::stream(Codec::Mpegh, rate, channels, 0, None, N as u32, limit)?;
    s.start = if rate == 48000 { 496 } else { 256 };
    s.extra = cfg.to_vec();
    Ok(s)
}

// Restrict each packet to label 1 and a short size. A 5.1 block may borrow
// one extra block from the bit reservoir, but a sustained >384 kbit/s at
// 48 kHz exceeds the measured real-time budget for the New 3DS.
#[derive(Clone, Copy, Debug)]
struct Pos {
    unit: u64,
    at: u64,
    debt: u32,
}
struct Unit<'a> {
    body: &'a [u8],
    independent: bool,
    next: Pos,
}

// The supported checksum packets have the same label (1) and immediately
// follow the protected payload. Verify the zero residue including the
// parity bytes. Global, prefixed, and alternate-label records are unsupported.
// CRCs are aligned at the top of the register so both widths use one loop.
fn parity(data: &[u8], suffix: &[u8]) -> Res<usize> {
    let (bytes, mut crc, poly) = match suffix {
        [0xe0, 0x48, 2, ..] => (5, 0xffff_0000u32, 0x8021_0000),
        [0xe0, 0x68, 4, ..] => (7, 0xffff_ffffu32, 0x04c1_1db7),
        [0xe0 | 0xe1, ..] => return Err(Error::Unsupported("MHAS extended packet")),
        _ => return Ok(0),
    };
    let stored = suffix.get(3..bytes).ok_or(Error::Short)?;
    for &b in data.iter().chain(stored) {
        crc ^= u32::from(b) << 24;
        for _ in 0..8 {
            crc = (crc << 1) ^ (0u32.wrapping_sub(crc >> 31) & poly);
        }
    }
    if crc != 0 {
        return Err(Error::Bad("MHAS CRC"));
    }
    Ok(bytes)
}

fn parse_unit<'a>(s: &Stream, p: Pos, raw: &'a [u8]) -> Res<Unit<'a>> {
    let mut q = raw;
    if q.starts_with(SYNC) {
        q = &q[SYNC.len()..];
    }
    if q.first() == Some(&0x28) {
        let n = *q.get(1).ok_or(Error::Short)? as usize;
        if n != s.extra.len() || q.get(2..2 + n).ok_or(Error::Short)? != s.extra.as_slice() {
            return Err(Error::Unsupported("MPEG-H configuration change"));
        }
        q = &q[2 + n..];
        q = &q[parity(&s.extra, q)?..];
    }
    let h = u16::from_be_bytes(q.get(..2).ok_or(Error::Short)?.try_into().unwrap());
    // No checksum, truncation, scene, global or secondary-label packets are
    // discarded unseen. In particular the reference decoder skips CRCs.
    if h >> 11 != 9 {
        return Err(Error::Unsupported("MHAS packet type or label"));
    }
    let len = u32::from(h & 0x7ff);
    if len > s.packet_bytes {
        return Err(Error::TooHeavy);
    }
    let body = q.get(2..2 + len as usize).ok_or(Error::Short)?;
    let (independent, debt) = body_check(s, body, p.unit == 0 || q.len() != raw.len(), p.debt)?;
    let after = 2 + len as usize;
    let taken = raw.len() - q.len() + after + parity(body, &q[after..])?;
    let next = Pos { unit: p.unit + 1, at: p.at + taken as u64, debt };
    Ok(Unit { body, independent, next })
}

fn body_check(s: &Stream, body: &[u8], first: bool, previous: u32) -> Res<(bool, u32)> {
    if body.len() < 2 {
        return Err(BAD);
    }
    if body.len() > s.packet_bytes as usize {
        return Err(Error::TooHeavy);
    }
    let debt = if s.channels == 6 { (previous + body.len() as u32).saturating_sub(1024) } else { 0 };
    if debt > 1024 {
        return Err(Error::TooHeavy);
    }
    let independent = body[0] & 0x80 != 0;
    if first && !independent {
        return Err(BAD);
    }
    let td = if s.channels == 1 { 0x40 } else { 0x60 };
    if body[0] & td != 0 {
        return Err(Error::Unsupported("MPEG-H time-domain audio"));
    }
    Ok((independent, debt))
}

/// An ISO file sample carries exactly one raw frame or one MHAS access unit.
pub(super) fn sample<'a>(
    s: &Stream,
    framed: bool,
    data: &'a [u8],
    first: bool,
    debt: u32,
) -> Res<(&'a [u8], bool, u32)> {
    if !framed {
        let (independent, next) = body_check(s, data, first, debt)?;
        return Ok((data, independent, next));
    }
    let u = parse_unit(s, Pos { unit: u64::from(!first), at: 0, debt }, data)?;
    if u.next.at != data.len() as u64 {
        return Err(BAD);
    }
    Ok((u.body, u.independent, u.next.debt))
}

pub(super) fn warm(s: &Stream) -> u64 {
    if s.channels == 6 {
        s.rate as u64 * 4
    } else {
        4 * N
    }
}

fn length(s: &Stream, p: Pos) -> u64 {
    p.unit.saturating_mul(N).saturating_sub(s.start as u64)
}
pub(super) fn configured(data: &[u8]) -> Res<(Stream, usize)> {
    if !data.starts_with(SYNC) || data.get(3) != Some(&0x28) {
        return Err(BAD);
    }
    let len = *data.get(4).ok_or(Error::Short)? as usize;
    let s = setup(data.get(5..5 + len).ok_or(Error::Short)?)?;
    let crc = parity(&s.extra, &data[5 + len..])?;
    Ok((s, 5 + len + crc))
}

fn begin(src: &mut dyn Source) -> Res<(Stream, Pos)> {
    let end = src.len();
    if end > (1u64 << 40) {
        return Err(Error::TooBig);
    }
    let data = second::bytes(src, 0, end.min(READ as u64), READ as u32)?;
    let (mut s, used) = configured(&data)?;
    let first = Pos { unit: 0, at: used as u64, debt: 0 };
    let mut p = first;
    while p.at < data.len() as u64 && p.unit < 128 {
        let bytes = &data[p.at as usize..];
        if end > data.len() as u64 && bytes.len() < MAX {
            break;
        }
        p = parse_unit(&s, p, bytes)?.next;
    }
    if p.unit == 0 {
        return Err(Error::Short);
    }
    if p.at == end {
        s.frames = Some(length(&s, p));
    } else {
        s.guess = (end - first.at).saturating_mul(p.unit * N) / (p.at - first.at);
        s.guess = s.guess.saturating_sub(s.start as u64);
    }
    Ok((s, first))
}

struct Mhas {
    input: Window<Box<dyn Source>>,
    other: Pane,
    s: Stream,
    pos: Pos,
    scanned: Pos,
    marks: Vec<Pos>,
    stride: u64,
    end: u64,
    target: u64,
    beside: Option<Arc<dyn render::Beside>>,
}
impl Mhas {
    fn step(&mut self, p: Pos, out: Option<&mut [u8]>) -> Res<(Pos, usize, bool)> {
        let n = (self.end - p.at).min(MAX as u64) as usize;
        let u = parse_unit(&self.s, p, self.input.get(p.at, n)?)?;
        let len = u.body.len();
        if let Some(out) = out {
            out.get_mut(..len).ok_or(Error::Short)?.copy_from_slice(u.body);
        }
        if p.at == self.scanned.at {
            self.scanned = u.next;
            if u.independent && p.unit >= self.marks.last().unwrap().unit + self.stride {
                if self.marks.len() == MARKS {
                    for i in 0..MARKS / 2 {
                        self.marks[i] = self.marks[2 * i];
                    }
                    self.marks.truncate(MARKS / 2);
                    self.stride *= 2;
                }
                self.marks.push(p);
            }
        }
        Ok((u.next, len, u.independent))
    }
    fn index(&mut self) -> Res<Study> {
        let at = self.scanned.at;
        for _ in 0..256 {
            if self.scanned.at == self.end || self.scanned.at - at >= (READ - MAX) as u64 {
                break;
            }
            self.step(self.scanned, None)?;
        }
        if self.scanned.at == self.end {
            self.s.frames = Some(length(&self.s, self.scanned));
            Ok(Study { length: self.s.frames, ..Study::default() })
        } else {
            Ok(Study { more: true, ..Study::default() })
        }
    }
}

impl Demux for Mhas {
    fn stream(&self) -> &Stream {
        &self.s
    }
    fn next(&mut self, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.pos.at == self.end {
            return Ok(None);
        }
        let at = self.pos.unit * N;
        let (next, len, _) = self.step(self.pos, Some(out))?;
        self.pos = next;
        Ok(Some(Packet { len, at, frames: N as u32, warm_up: at + N <= self.target }))
    }
    fn seek(&mut self, to: u64) -> Res<u64> {
        // The stereo renderer carries overlap and limiter history. The
        // adaptive surround downmix needs longer for its energy estimates.
        let warm = warm(&self.s);
        let want = to.saturating_sub(warm) / N;
        let i = self.marks.partition_point(|m| m.unit <= want);
        let mut p = self.marks[i - 1];
        let mut found = p;
        let mut report = p;
        while p.at < self.end && p.unit <= want {
            let (after, _, independent) = self.step(p, None)?;
            if independent {
                found = p;
            }
            p = after;
            if p.at - report.at >= 65536 || p.unit - report.unit >= 256 {
                if let Some(b) = self.beside.as_deref() {
                    b.rest(p.at, self.end)?;
                }
                report = p;
            }
        }
        if p.at == self.end && to >= p.unit * N {
            found = p;
        }
        self.pos = found;
        self.target = to;
        Ok(found.unit * N)
    }
    fn study(&mut self) -> Res<Study> {
        if self.s.frames.is_some() {
            return Ok(Study::default());
        }
        self.input.exchange(&mut self.other);
        let r = self.index();
        self.input.exchange(&mut self.other);
        r
    }
}
pub(super) fn open(mut src: Box<dyn Source>, beside: Option<Arc<dyn render::Beside>>) -> Res<Box<dyn Demux>> {
    let (s, first) = begin(&mut *src)?;
    if beside.as_deref().is_some_and(|b| !b.new_console()) {
        return Err(Error::TooHeavy);
    }
    let end = src.len();
    let mut marks = Vec::new();
    marks.try_reserve_exact(MARKS).map_err(|_| Error::NoMemory)?;
    marks.push(first);
    Ok(Box::new(Mhas {
        input: Window::new(src, READ),
        other: Pane::default(),
        s,
        pos: first,
        scanned: first,
        marks,
        stride: 64,
        end,
        target: 0,
        beside,
    }))
}
pub(super) fn probe(src: &mut dyn Source) -> Res<Info> {
    let (s, first) = begin(src)?;
    Ok(second::told(&s, src.len() - first.at, Info::default()))
}

#[cfg(all(test, ft_all_codecs))]
mod tests {
    use super::*;
    use alloc::vec;
    const T: &[u8] = &[11, 25, 0, 128, 2, 18, 1, 128, 0];
    const SIX: &[u8] = &[12, 25, 1, 128, 10, 66, 0, 4, 128, 96, 0];

    fn header(cfg: &[u8]) -> Vec<u8> {
        let mut b = SYNC.to_vec();
        b.extend([0x28, cfg.len() as u8]);
        b.extend_from_slice(cfg);
        b
    }
    fn add(b: &mut Vec<u8>, unit: usize, n: u16) {
        b.extend((0x4800 | n).to_be_bytes());
        b.push(if unit % 25 == 0 { 0x80 } else { 0 });
        b.resize(b.len() + n as usize - 1, 0);
    }
    fn source(b: Vec<u8>) -> Box<dyn Source> {
        Box::new(Arc::new(b))
    }
    fn fixture(n: usize) -> Vec<u8> {
        let mut b = header(T);
        for i in 0..n {
            add(&mut b, i, 70);
        }
        b
    }

    #[test]
    fn source_profile_and_bounds() {
        assert!(known("file.MHAS") && known("file.mHa") && !known("file.mha1"));
        let b = fixture(1);
        let (s, _) = begin(&mut b.as_slice()).unwrap();
        assert_eq!((s.rate, s.channels, s.start, s.frames), (48000, 2, 496, Some(528)));
        assert_eq!(setup(SIX).unwrap().channels, 6);
        let mut cd = T.to_vec();
        cd[1] = 0x21;
        assert_eq!(setup(&cd).unwrap().start, 256);
        for e in 0..b.len() {
            assert!(begin(&mut &b[..e]).is_err(), "{e}");
        }
        for at in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] {
            let mut bad = b.clone();
            bad[at] = 0xff;
            assert!(begin(&mut bad.as_slice()).is_err(), "{at}");
        }
        let mut over = header(SIX);
        add(&mut over, 0, 1650);
        add(&mut over, 1, 1650);
        assert!(matches!(begin(&mut over.as_slice()), Err(Error::TooHeavy)));
        let mut crc = header(T);
        crc.extend([0xe0, 0x48, 0x02, 0, 0]);
        add(&mut crc, 0, 70);
        assert!(begin(&mut crc.as_slice()).is_err());
    }

    #[test]
    fn local_crc_follows_its_payload() {
        assert_eq!(parity(b"123456789", &[0xe0, 0x48, 2, 0x1f, 0xde]), Ok(5));
        assert_eq!(parity(b"123456789", &[0xe0, 0x68, 4, 3, 0x76, 0xe6, 0xe7]), Ok(7));
        let mut b = header(T);
        b.extend([0xe0, 0x48, 2, 0xa0, 0xb2]);
        add(&mut b, 0, 2);
        b.extend([0xe0, 0x68, 4, 0x82, 0x3b, 0xbc, 0xe5]);
        let mut f = open(source(b.clone()), None).unwrap();
        let mut packet = [0u8; 2];
        assert_eq!(f.next(&mut packet).unwrap().unwrap().len, 2);
        assert_eq!(packet, [0x80, 0]);
        assert!(f.next(&mut packet).unwrap().is_none());
        for i in [17, 18, 22, 26, 27, 28, 29] {
            let mut broken = b.clone();
            broken[i] ^= 1;
            assert!(begin(&mut broken.as_slice()).is_err(), "byte {i}");
        }
        for i in (b.len() - 6)..b.len() {
            assert!(begin(&mut &b[..i]).is_err());
        }
        assert!(parity(b"123456789", &[0xe1, 8, 3, 1, 0, 0]).is_err());
        assert!(parity(b"123456789", &[0xe0, 0x50, 2, 0x1f, 0xde]).is_err());
    }

    #[test]
    fn sparse_index_and_repeated_config() {
        let mut b = fixture(500);
        b.extend(header(T));
        add(&mut b, 500, 70);
        let mut f = open(source(b.clone()), None).unwrap();
        let mut out = vec![0; 1536];
        assert_eq!(f.next(&mut out).unwrap().unwrap().at, 0);
        while f.study().unwrap().more {}
        assert_eq!(f.stream().frames, Some(501 * N - 496));
        assert_eq!(f.next(&mut out).unwrap().unwrap().at, N);
        assert_eq!(f.seek(490 * N).unwrap(), 475 * N);
        let p = f.next(&mut out).unwrap().unwrap();
        assert!(p.warm_up && p.at == 475 * N && out[0] & 128 != 0);
        let mut count = 1;
        while f.next(&mut out).unwrap().is_some() {
            count += 1;
        }
        assert_eq!(count, 26);
        assert_eq!(f.seek(0).unwrap(), 0);
        let first = b.len() - 72 - header(T).len();
        b[first + 6] = 0x21;
        let mut f = open(source(b), None).unwrap();
        loop {
            match f.study() {
                Ok(x) if x.more => (),
                Err(Error::Unsupported(_)) => break,
                _ => panic!("changed configuration was not rejected"),
            }
        }
    }
    struct Old;
    impl render::Beside for Old {
        fn open(&self, _: &str) -> Res<Box<dyn Source>> {
            Err(Error::Stopped)
        }
    }
    #[test]
    fn old_console_stops_before_indexing() {
        assert!(matches!(open(source(fixture(2)), Some(Arc::new(Old))), Err(Error::TooHeavy)));
    }

    struct Stop;
    impl render::Beside for Stop {
        fn new_console(&self) -> bool {
            true
        }
        fn open(&self, _: &str) -> Res<Box<dyn Source>> {
            Err(Error::Stopped)
        }
        fn rest(&self, _: u64, _: u64) -> Res<()> {
            Err(Error::Stopped)
        }
    }
    #[test]
    fn cancelled_seek_keeps_position() {
        let mut f = open(source(fixture(1000)), Some(Arc::new(Stop))).unwrap();
        assert!(matches!(f.seek(850 * N), Err(Error::Stopped)));
        assert_eq!(f.next(&mut [0; 1536]).unwrap().unwrap().at, 0);
    }
}
