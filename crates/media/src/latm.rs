// SPDX-License-Identifier: MIT
//! Single-program AAC in LOAS or byte-aligned, self-describing AudioMuxElements.
//! Strip only the transport. Pass the original ASC and unmodified access units to AAC.
use super::*;
use crate::framed::{Layout, Record};
use ft_base::Window;

const BAD: Error = Error::Bad("LATM");
const MULTI: Error = Error::Unsupported("LATM multiplex");
const MAX_ASC: usize = 32;
const LIMIT: usize = 8191;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Config {
    asc: [u8; MAX_ASC],
    len: usize,
    side: usize,
}

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}
impl Bits<'_> {
    fn take(&mut self, n: usize) -> Res<u32> {
        if n > 32 || self.pos + n > self.data.len() * 8 {
            return Err(Error::Short);
        }
        let mut value = 0;
        let end = self.pos + n;
        while self.pos < end {
            let left = 8 - self.pos % 8;
            let k = (end - self.pos).min(left);
            let part = self.data[self.pos / 8] as u32 >> (left - k);
            value = value << k | part & ((1 << k) - 1);
            self.pos += k;
        }
        Ok(value)
    }
    fn value(&mut self) -> Res<u32> {
        let n = self.take(2)? as usize + 1;
        self.take(8 * n)
    }
    fn frequency(&mut self) -> Res<u32> {
        Ok(match self.take(4)? {
            15 => self.take(24)?,
            n @ 0..=12 => {
                [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350][n as usize]
            }
            _ => return Err(BAD),
        })
    }
    fn config(&mut self) -> Res<Config> {
        let version = self.take(1)?;
        if version != 0 {
            if self.take(1)? != 0 {
                return Err(MULTI);
            }
            self.value()?; // taraBufferFullness
        }
        // allStreamsSameTimeFraming, numSubFrames, numProgram, numLayer.
        if self.take(14)? != 1 << 13 {
            return Err(MULTI);
        }
        let declared = if version != 0 {
            let len = self.value()? as usize;
            if !(16..=MAX_ASC * 8).contains(&len) {
                return Err(BAD);
            }
            Some(len)
        } else {
            None
        };
        let start = self.pos;
        let mut object = self.take(5)?;
        let core = self.frequency()?;
        if !(7350..=96000).contains(&core) {
            return Err(BAD);
        }
        if !matches!(self.take(4)?, 1..=7) {
            return Err(Error::Unsupported("LATM channel map"));
        }
        if matches!(object, 5 | 29) {
            let high = self.frequency()?;
            if high != core && high != core * 2 {
                return Err(BAD);
            }
            object = self.take(5)?;
        }
        if !matches!(object, 1 | 2 | 4) {
            return Err(Error::Unsupported("LATM AAC profile"));
        }
        self.take(1)?; // frameLengthFlag
        if self.take(1)? != 0 {
            self.take(14)?;
        }
        if self.take(1)? != 0 && self.take(1)? != 0 {
            return Err(MULTI);
        } // extensionFlag3
        let n = declared.unwrap_or(self.pos - start);
        if n < self.pos - start {
            return Err(BAD);
        }
        self.pos = start;
        let mut cfg = Config { asc: [0; MAX_ASC], len: n.div_ceil(8), side: 0 };
        for k in 0..cfg.len {
            let take = (n - k * 8).min(8);
            cfg.asc[k] = (self.take(take)? << (8 - take)) as u8;
        }
        if self.take(3)? != 0 {
            return Err(MULTI);
        } // frameLengthType
        self.take(8)?;
        if self.take(1)? != 0 {
            let mut size = 0u32;
            if version != 0 {
                size = self.value()?;
            } else {
                loop {
                    let more = self.take(1)?;
                    size = size.checked_mul(256).ok_or(BAD)? | self.take(8)?;
                    if more == 0 {
                        break;
                    }
                    if self.pos > 512 {
                        return Err(BAD);
                    }
                }
            }
            if size > LIMIT as u32 * 8 {
                return Err(BAD);
            }
            cfg.side = size as usize;
        }
        if self.take(1)? != 0 {
            self.take(8)?;
        } // config checksum
        Ok(cfg)
    }
}

fn sync(data: &[u8]) -> bool {
    matches!(data, [0x56, 0xE0..=0xFF, ..])
}
pub(super) fn known(name: &str, data: &[u8]) -> bool {
    let Some((_, ext)) = name.rsplit_once('.') else { return false };
    ext.eq_ignore_ascii_case("latm")
        || ext.eq_ignore_ascii_case("loas")
        || ext.eq_ignore_ascii_case("aac") && sync(data)
}

struct Transport {
    loas: bool,
    cfg: Option<Config>,
}
impl Transport {
    fn element(&self, data: &[u8]) -> Res<(Record, Option<Config>)> {
        let header = if self.loas { 3 } else { 0 };
        let body = if self.loas {
            if !sync(data) {
                return Err(BAD);
            }
            let n = ((data[1] as usize & 31) << 8) | *data.get(2).ok_or(Error::Short)? as usize;
            data.get(3..3 + n).ok_or(Error::Short)?
        } else {
            data
        };
        let mut bits = Bits { data: body, pos: 0 };
        let new = if bits.take(1)? == 0 { Some(bits.config()?) } else { None };
        if let (Some(old), Some(cfg)) = (&self.cfg, &new) {
            if old != cfg {
                return Err(Error::Unsupported("LATM configuration change"));
            }
        }
        let cfg = new.as_ref().or(self.cfg.as_ref()).ok_or(BAD)?;
        let mut bytes = 0;
        loop {
            let part = bits.take(8)? as usize;
            bytes += part;
            if bytes > LIMIT {
                return Err(Error::TooBig);
            }
            if part != 255 {
                break;
            }
        }
        if bytes == 0 {
            return Err(BAD);
        }
        let size = (bits.pos + bytes * 8 + cfg.side).div_ceil(8);
        if size > body.len() {
            return Err(Error::Short);
        }
        if size > LIMIT || self.loas && size != body.len() {
            return Err(BAD);
        }
        Ok((Record { skip_bits: header * 8 + bits.pos, bytes, size: size + header }, new))
    }

    fn inspect(s: &mut dyn Source, info: Option<&mut Info>) -> Res<(Self, Stream, u64, u64, u32)> {
        let mut input = Window::new(s, 16 << 10);
        let mut tags = id3::Tags::default();
        let first = id3::front(&mut input, 0, info.as_ref().map(|_| &mut tags))?;
        let end = input.len();
        if first >= end {
            return Err(Error::Short);
        }
        let mut layout = Self { loas: sync(input.get(first, 2)?), cfg: None };
        let mut count = 0u64;
        let mut at = first;
        let mut sbr = 0;
        let mut payload = Vec::new();
        // Encoders often start with silence or a bit reservoir. Estimating the whole
        // file from eight packets can inflate the length by minutes. Count complete
        // short clips, then cap both bytes and work for long or very small packets.
        // SBR detection still examines only the original prefix.
        let sample_bytes = if end - first <= 256 << 10 { 256 << 10 } else { 48 << 10 };
        let mut examined = 0;
        while count < 1024 && at < end && at - first < sample_bytes {
            let body = input.peek(at, Self::MAX)?;
            let (r, config) = layout.element(body)?;
            if count == 0 {
                layout.cfg = config;
            }
            let head = count < 8 && at - first < 8192;
            examined += head as u64;
            if head && crate::EXTENDED_AUDIO && r.bytes <= 2048 {
                if payload.is_empty() {
                    payload = ft_base::room::zeros(2048)?;
                }
                let n = r.copy(body, &mut payload)?;
                sbr += adts::sbr(&payload[..n]).is_some() as u64;
            }
            count += 1;
            at += r.size as u64;
        }
        let cfg = layout.cfg.as_ref().ok_or(BAD)?;
        let asc = &cfg.asc[..cfg.len];
        let a = mp4::Aac::read(asc)?;
        let implicit = examined >= 3 && sbr > examined * 3 / 4 && !a.sbr && a.rate <= 24000;
        let high = crate::EXTENDED_AUDIO && (a.sbr || implicit);
        let each = a.frame << high as u32;
        let rate = a.rate << implicit as u32;
        let total = (at == end).then_some(count * each as u64);
        let mut stream = second::stream(Codec::Aac, rate, a.channels as u32, 0, total, each, LIMIT as u32)?;
        stream.extra = asc.to_vec();
        stream.guess = (end - first).saturating_mul(count * each as u64) / (at - first);
        let warm = mp4::warm(&stream, each, high);
        if let Some(i) = info {
            tags.finish(i);
        }
        Ok((layout, stream, first, end, warm))
    }
}

impl Layout for Transport {
    const MAX: usize = LIMIT + 3;
    fn record(&self, data: &[u8]) -> Res<Record> {
        self.element(data).map(|p| p.0)
    }
}

pub(super) fn open(mut src: Box<dyn Source>, beside: Option<Arc<dyn render::Beside>>) -> Res<Box<dyn Demux>> {
    let (layout, stream, first, end, warm) = Transport::inspect(&mut *src, None)?;
    framed::open(src, layout, stream, first, end, warm, beside)
}
pub(super) fn probe(src: &mut dyn Source) -> Res<Info> {
    let mut info = Info::default();
    let (_, stream, first, end, _) = Transport::inspect(src, Some(&mut info))?;
    Ok(second::told(&stream, end - first, info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    // A separately packed bit stream, including a sync byte inside the payload.
    fn packet(v1: bool, same: bool, side: u8, bytes: &[u8], loas: bool) -> Vec<u8> {
        let mut b = Vec::<u8>::new();
        let mut n = 0usize;
        let mut put = |value: u32, bits: usize| {
            for shift in (0..bits).rev() {
                if n % 8 == 0 {
                    b.push(0);
                }
                b[n / 8] |= (((value >> shift) & 1) as u8) << (7 - n % 8);
                n += 1;
            }
        };
        put(same as u32, 1);
        if !same {
            put(v1 as u32, 1);
            if v1 {
                put(0, 1);
                put(0, 10);
            }
            put(1 << 13, 14);
            if v1 {
                put(16, 10);
            }
            put(0x1210, 16); // 44.1 kHz AAC LC stereo
            put(0, 3);
            put(255, 8);
            put((side != 0) as u32, 1);
            if side != 0 {
                put(side as u32, if v1 { 10 } else { 9 });
            }
            put(0, 1);
        }
        for _ in 0..bytes.len() / 255 {
            put(255, 8);
        }
        put((bytes.len() % 255) as u32, 8);
        for &v in bytes {
            put(v.into(), 8);
        }
        if side != 0 {
            put(7, side as usize);
        }
        if loas {
            let len = b.len();
            let mut full = vec![0x56, 0xe0 | ((len >> 8) as u8), len as u8];
            full.extend_from_slice(&b);
            full
        } else {
            b
        }
    }

    #[test]
    fn both_mux_versions_preserve_unaligned_payload_and_skip_other_data() {
        for v1 in [false, true] {
            for loas in [false, true] {
                for side in [0, 3, 11] {
                    let a = vec![0x56; 510];
                    let b = [0xea, 0xe3, 1, 2, 4];
                    let first = packet(v1, false, side, &a, loas);
                    let next = packet(v1, true, side, &b, loas);
                    let mut bytes = first.clone();
                    bytes.extend_from_slice(&next);
                    let mut s = open(Box::new(Arc::new(bytes)), None).unwrap();
                    let t = s.stream();
                    assert_eq!(
                        (t.rate, t.channels, t.frames, t.extra.as_slice()),
                        (44100, 2, Some(2048), &[0x12, 0x10][..])
                    );
                    let mut out = [0; LIMIT];
                    for (i, expected) in [a.as_slice(), &b[..]].into_iter().enumerate() {
                        let p = s.next(&mut out).unwrap().unwrap();
                        assert_eq!((p.at, &out[..p.len]), (i as u64 * 1024, expected));
                    }
                    assert!(s.next(&mut out).unwrap().is_none());
                    let tr = Transport { loas, cfg: None };
                    assert!(tr.element(&next).is_err());
                    for end in 0..first.len() {
                        assert!(tr.element(&first[..end]).is_err());
                    }
                }
            }
        }
    }

    #[test]
    fn variable_rate_clip_length_uses_more_than_its_quiet_prefix() {
        for loas in [false, true] {
            let mut bytes = packet(false, false, 0, &[1; 8], loas);
            for i in 1..424 {
                let samples = vec![0x56; if i < 8 { 7 } else { 384 }];
                bytes.extend_from_slice(&packet(false, true, 0, &samples, loas));
            }
            let mut src = Arc::new(bytes);
            assert_eq!(probe(&mut src).unwrap().ms, 424 * 1024 * 1000 / 44100);
            let s = open(Box::new(src), None).unwrap();
            assert_eq!(s.stream().frames, Some(424 * 1024));
        }
    }

    #[test]
    fn bad_multiplexes_and_configuration_changes_fail_closed() {
        let tr = Transport { loas: false, cfg: None };
        let p = packet(true, false, 0, &[0x55; 24], false);
        let (_, cfg) = tr.element(&p).unwrap();
        let mut unsupported = p.clone();
        unsupported[0] |= 0x20; // audioMuxVersionA
        assert!(tr.element(&unsupported).is_err());
        unsupported = p.clone();
        unsupported[3] |= 0x20; // another layer
        assert!(tr.element(&unsupported).is_err());
        assert!(tr.element(&packet(true, false, 0, &[], false)).is_err());
        let set = Transport { loas: false, cfg };
        assert!(set.element(&packet(true, false, 1, &[2], false)).is_err());
        assert!(set.element(&packet(true, true, 0, &vec![3; LIMIT + 1], false)).is_err());
        let mut bad = packet(false, false, 0, &[1, 2, 3], true);
        bad[2] += 1;
        bad.push(0);
        assert!(Transport { loas: true, cfg: None }.element(&bad).is_err());
    }
}
