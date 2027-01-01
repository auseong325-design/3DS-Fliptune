// SPDX-License-Identifier: MIT
use crate::second::*;
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub codec: Codec,
    pub(super) rate: u32,
    ch: u32,
    pub len: u32,
    /// From here to the next one
    whole: u64,
    pub frames: u32,
    /// The decoder can begin here
    sync: bool,
}
/// Frames of sound in a packet of AC-3, E-AC-3 or DTS
pub(crate) fn frames(mut b: &[u8]) -> Option<u32> {
    header(&mut b, 0, None).ok().map(|f| f.frames)
}
/// Frames in a unit of MLP
pub(crate) fn unit(rate: u32) -> u32 {
    40 * (rate / if rate.is_multiple_of(48_000) { 48_000 } else { 44_100 }).clamp(1, 4)
}
/// MLP and TrueHD. Only some of the units say what they are; two channels of them are always there and are played.
fn lossless(b: &[u8; 16], codec: Codec) -> Res<Frame> {
    let len = 2 * u32::from(u16::from_be_bytes([b[0] & 15, b[1]]));
    let kind = match b[4..8] {
        [0xF8, 0x72, 0x6F, 0xBA] => Some((Codec::TrueHd, b[8] >> 4)),
        [0xF8, 0x72, 0x6F, 0xBB] => Some((Codec::Mlp, b[9] >> 4)),
        _ => None,
    };
    let rate = match kind {
        Some((_, k @ (0..=2 | 8..=10))) => [48_000, 44_100][(k >> 3) as usize] << (k & 3),
        Some(_) => return Err(Error::Bad("MLP rate")),
        None => 0,
    };
    if len < 8 {
        return Err(Error::Bad("MLP unit"));
    }
    let codec = kind.map_or(codec, |k| k.0);
    Ok(Frame { codec, rate, ch: 2, len, whole: len as u64, frames: unit(rate), sync: kind.is_some() })
}
/// Bluetooth's codec, written down as it came
fn sbc(b: &[u8; 16]) -> Res<Frame> {
    let (rate, ch, len, frames) = if b[0] == 0xAD {
        (16_000, 1, 57, 120)
    } else {
        let v = b[1] as u32;
        let (blocks, bands, pool) = (4 * (1 + (v >> 4 & 3)), 4 << (v & 1), b[2] as u32);
        let (ch, bits) = match v >> 2 & 3 {
            0 => (1, blocks * pool),
            1 => (2, 2 * blocks * pool),
            2 => (2, blocks * pool),
            _ => (2, bands + blocks * pool),
        };
        ([16_000, 32_000, 44_100, 48_000][(v >> 6) as usize], ch, 4 + bands * ch / 2 + bits.div_ceil(8), blocks * bands)
    };
    if !matches!(b[0], 0x9C | 0xAD) || b[2] > 250 || len < 8 {
        return Err(Error::Bad("SBC head"));
    }
    Ok(Frame { codec: Codec::Sbc, rate, ch, len, whole: len as u64, frames, sync: true })
}
/// DTS with 14 bits in 16, for discs that were to look like others: the words together again
fn thin(b: &mut [u8; 16]) -> bool {
    let big = match b[..4] {
        [0x1F, 0xFF, 0xE8, 0] => true,
        [0xFF, 0x1F, 0, 0xE8] => false,
        _ => return false,
    };
    let word = |w: &[u8]| if big { u16::from_be_bytes([w[0], w[1]]) } else { u16::from_le_bytes([w[0], w[1]]) };
    let all = b.chunks_exact(2).fold(0u128, |all, w| all << 14 | (word(w) & 0x3FFF) as u128) << 16;
    *b = all.to_be_bytes();
    true
}
pub(crate) fn header(s: File, pos: u64, mode: Option<Codec>) -> Res<Frame> {
    let mut b = [0; 16];
    let n = s.read_at(pos, &mut b)?;
    match mode {
        Some(codec @ (Codec::Mlp | Codec::TrueHd)) => return lossless(&b, codec),
        Some(Codec::Sbc) => return sbc(&b),
        Some(codec @ Codec::G7231) if n > 0 => {
            let len = [24, 20, 4, 1][(b[0] & 3) as usize];
            return Ok(Frame { codec, rate: 8000, ch: 1, len, whole: len as u64, frames: 240, sync: true });
        }
        _ => {}
    }
    let index = ((b[0] >> 3) & 15) as usize;
    if let Some(codec @ (Codec::AmrNb | Codec::AmrWb)) = mode {
        if n == 0 || b[0] & 0x83 != 0 {
            return Err(Error::Bad("AMR header"));
        }
        let (rate, len) = if codec == Codec::AmrNb {
            (8000, [13, 14, 16, 18, 20, 21, 27, 32, 6, 0, 0, 0, 0, 0, 0, 1][index])
        } else {
            (16000, [18, 24, 33, 37, 41, 47, 51, 59, 61, 6, 0, 0, 0, 0, 1, 1][index])
        };
        if len == 0 {
            return Err(Error::Bad("AMR mode"));
        }
        return Ok(Frame { codec, rate, ch: 1, len, whole: len as u64, frames: rate / 50, sync: true });
    }
    if n < 10 {
        return Err(Error::Short);
    }
    let thin = thin(&mut b);
    if b[..4] == [0xfe, 0x7f, 1, 0x80] {
        for w in b.as_chunks_mut::<2>().0 {
            w.swap(0, 1)
        }
    }
    if b[..4] == [0x7f, 0xfe, 0x80, 1] {
        let frames = 32 * (1 + (((b[4] & 1) as u32) << 6) + (b[5] >> 2) as u32);
        let len = 1 + ((b[5] & 3) as u32 * 4096) + b[6] as u32 * 16 + (b[7] >> 4) as u32;
        let cfg = ((b[7] & 15) * 4 + (b[8] >> 6)) as usize;
        let ch = *([1, 2, 2, 2, 2, 3, 3, 4, 4, 5, 6, 6, 6, 7, 8, 8].get(cfg).ok_or(Error::Bad("DTS layout"))?)
            + u32::from(b[10] & 6 != 0);
        let rate = [0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000, 192000]
            [((b[8] >> 2) & 15) as usize];
        if len < 96 || frames < 192 || rate == 0 {
            return Err(Error::Bad("DTS core"));
        }
        let len = if thin { len * 8 / 14 * 2 } else { len };
        return Ok(Frame { codec: Codec::Dts, rate, ch, len, whole: len as u64, frames, sync: true });
    }
    if b[..2] != [11, 119] {
        return Err(Error::Bad("AC3 sync"));
    }
    let bsid = b[5] >> 3;
    let sr = (b[4] >> 6) as usize;
    let rate = [48000, 44100, 32000, 0][sr];
    let channels = [2, 1, 2, 3, 3, 4, 4, 5];
    if bsid <= 10 {
        let code = (b[4] & 63) as usize;
        let mode = (b[6] >> 5) as usize;
        let kb = *([32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576, 640]
            .get(code / 2)
            .ok_or(Error::Bad("AC3 size"))?);
        let len = match sr {
            0 => kb * 4,
            1 => 2 * (kb * 320 / 147 + code as u32 % 2),
            2 => kb * 6,
            _ => return Err(Error::Bad("AC3 rate")),
        };
        let lfe = (u16::from_be_bytes([b[6], b[7]]) >> [12, 12, 10, 10, 10, 8, 10, 8][mode]) & 1;
        Ok(Frame {
            codec: Codec::Ac3,
            rate: rate >> bsid.saturating_sub(8),
            ch: channels[mode] + lfe as u32,
            len,
            whole: len as u64,
            frames: 1536,
            sync: true,
        })
    } else {
        let code = ((b[4] >> 4) & 3) as usize;
        let (rate, frames) =
            if sr == 3 { ([24000, 22050, 16000, 0][code], 1536) } else { (rate, [256, 512, 768, 1536][code]) };
        let len = 2 * (1 + (u16::from_be_bytes([b[2], b[3]]) as u32 & 2047));
        if bsid > 16 || rate == 0 || len < 10 || b[2] >> 6 == 3 {
            return Err(Error::Bad("EAC3"));
        }
        if b[2] >> 6 == 1 {
            return Err(Error::Unsupported("dependent EAC3"));
        }
        Ok(Frame {
            codec: Codec::Eac3,
            rate,
            ch: channels[((b[4] >> 1) & 7) as usize] + (b[4] & 1) as u32,
            len,
            whole: len as u64,
            frames,
            sync: true,
        })
    }
}
/// Where the frames end; and when they pretend to be PCM, the bytes that stand there for each frame of sound
type Area = (u64, u32);
struct Raw {
    pos: u64,
    at: u64,
    end: u64,
    area: Area,
    /// Units since one that could be a beginning
    since: u32,
    /// Small frames that go into one packet
    group: u32,
    /// A place was guessed: what is known of others stays as it is
    loose: bool,
    marks: Vec<(u64, u64)>,
}
pub(super) fn parse(s: File, _: Option<&mut Info>) -> Res<Track> {
    let head = read::<6>(s, 0)?;
    if crate::ALL_CODECS && crate::xll::candidate(&head) {
        return crate::xll::track(s, None);
    }
    let (pos, mode) = match &head {
        b"#!AMR\n" => (6, Some(Codec::AmrNb)),
        b"#!AMR-" if &read::<3>(s, 6)? == b"WB\n" => (9, Some(Codec::AmrWb)),
        [0x9C | 0xAD, ..] => (0, Some(Codec::Sbc)),
        [.., 0xF8, 0x72] => (0, Some(Codec::TrueHd)),
        b"DTSHDH" => return packed_dts(s),
        [0x64, 0x58, 0x20, 0x25, ..] => return Err(Error::Unsupported("DTS without its old part")),
        _ => (0, None),
    };
    let end = s.len();
    within(s, pos, end, mode)
}
fn packed_dts(s: File) -> Res<Track> {
    let (p, end) = dts_bounds(s)?;
    if read::<4>(s, p)? == *b"dX %" {
        return Err(Error::Unsupported("DTS without its old part"));
    }
    within(s, p, end, None)
}
/// The boxes of DTS-HD's own files
pub(super) fn dts_bounds(s: File) -> Res<(u64, u64)> {
    let mut p = 0;
    for _ in 0..64 {
        let h = read::<16>(s, p)?;
        let n = u64::from_be_bytes([h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]]);
        p += 16;
        if &h[..8] == b"STRMDATA" {
            let end = p.saturating_add(n).min(s.len());
            return Ok((p, end));
        }
        p = p.checked_add(n).ok_or(Error::Short)?;
    }
    Err(Error::Bad("DTS-HD file"))
}
/// DTS in a WAV that says it is PCM of two channels and 16 bits: where it begins, if two frames of it are to be seen.
/// On a disc without its decoder that is noise.
pub(crate) fn disguised(s: File, pos: u64, end: u64) -> Res<Option<u64>> {
    let mut b = alloc::vec![0; 8192];
    let n = s.read_at(pos, &mut b)?.min((end - pos) as usize);
    for i in (0..n.saturating_sub(16)).step_by(2) {
        if matches!(
            b[i..i + 4],
            [0xFF, 0x1F, 0, 0xE8] | [0xFE, 0x7F, 1, 0x80] | [0x1F, 0xFF, 0xE8, 0] | [0x7F, 0xFE, 0x80, 1]
        ) {
            let at = pos + i as u64;
            let Ok(one) = header(s, at, None) else { continue };
            let same = |f: Frame| (f.codec, f.rate, f.len) == (one.codec, one.rate, one.len);
            if header(s, at + 4 * one.frames as u64, None).is_ok_and(same) {
                return Ok(Some(at));
            }
        }
    }
    Ok(None)
}
/// Frames that lie from `pos` to `end`
pub(crate) fn within(s: File, pos: u64, end: u64, mode: Option<Codec>) -> Res<Track> {
    spaced(s, pos, (end, 0), mode)
}
pub(crate) fn spaced(s: File, pos: u64, area: Area, mode: Option<Codec>) -> Res<Track> {
    let end = area.0;
    let f = header(s, pos, mode)?;
    if pos + f.len as u64 > end || !f.sync {
        return Err(Error::Short);
    }
    let speech = matches!(mode, Some(Codec::AmrNb | Codec::AmrWb | Codec::G7231));
    let group = match f.codec {
        Codec::Mlp | Codec::TrueHd => 16,
        Codec::Sbc => 8,
        _ => 1,
    };
    let bytes = match f.codec {
        Codec::Dts => 16384,
        Codec::Mlp | Codec::TrueHd => 65536,
        Codec::Sbc => 1040 * group,
        _ if speech => 61,
        _ => 4096,
    };
    let mut t = stream(f.codec, f.rate, f.ch, 0, None, if speech { f.frames } else { 4096 }, bytes)?;
    if f.codec as u8 >= Codec::TrueHd as u8 {
        t.extra = alloc::vec![0; 12];
    }
    let mut raw = Raw { pos, at: 0, end, area, since: 0, group, loose: false, marks: alloc::vec![(0, pos)] };
    // They change their size when they are lossless: how long, only some of them can tell
    if matches!(f.codec, Codec::Dts | Codec::Mlp | Codec::TrueHd) {
        for _ in 0..24 {
            if raw.step(s, &t, None)?.is_none() {
                break;
            }
        }
    } else {
        (raw.at, raw.pos) = (f.frames as u64, pos + f.len as u64);
    }
    t.guess = ((end - pos) as u128 * raw.at as u128 / (raw.pos - pos).max(1) as u128) as u64;
    (raw.pos, raw.at, raw.since) = (pos, 0, 0);
    Ok((t, Box::new(raw)))
}
/// Bytes of the part behind a DTS frame that makes it DTS-HD. The sound is in the frame before it too.
fn finer(s: File, pos: u64) -> Res<u64> {
    let mut b = [0; 10];
    if s.read_at(pos, &mut b)? < 10 || b[..4] != [0x64, 0x58, 0x20, 0x25] {
        return Ok(0);
    }
    let v = b[4..].iter().fold(0, |v, &x| v << 8 | x as u64);
    // eight bits for anybody, two for its number; then the head and the whole have short sizes or long ones
    Ok(1 + if v >> 37 & 1 == 0 { v >> 13 & 0xFFFF } else { v >> 5 & 0xF_FFFF })
}
/// The frame at `pos`, if it is one of this song and all there
fn frame(s: File, pos: u64, (end, wide): Area, t: &Stream) -> Res<Option<Frame>> {
    match header(s, pos, Some(t.codec)) {
        Err(e @ Error::Io(_)) => Err(e),
        Ok(mut f) if f.codec == t.codec && (f.rate == t.rate || !f.sync) && f.ch == t.channels as u32 => {
            if f.codec == Codec::Dts {
                let extension = finer(s, pos + f.whole)?;
                if extension == 0 && !f.whole.is_multiple_of(4) {
                    let aligned = f.whole.next_multiple_of(4);
                    let following = finer(s, pos + aligned)?;
                    if following != 0 {
                        f.whole = aligned + following;
                    }
                } else {
                    f.whole += extension;
                }
            }
            if !f.sync {
                f.frames = unit(t.rate);
            }
            f.whole = f.whole.max((f.frames * wide) as u64);
            Ok(Some(f).filter(|f| pos + f.len as u64 <= end))
        }
        _ => Ok(None),
    }
}
/// Can a frame of this codec begin with these bytes?
fn begins(codec: Codec, b: &[u8]) -> bool {
    match codec {
        Codec::Mlp | Codec::TrueHd => b.get(4).is_none_or(|&x| x == 0xF8) && b.get(5).is_none_or(|&x| x == 0x72),
        Codec::Sbc => matches!(b[0], 0x9C | 0xAD),
        Codec::AmrNb | Codec::AmrWb | Codec::G7231 => false,
        // AC-3, DTS and DTS in thin words
        _ => {
            matches!(b[0], 0x0B | 0x7F | 0xFE | 0x1F | 0xFF)
                && b.get(1).is_none_or(|x| matches!(x, 0x77 | 0xFE | 0x7F | 0xFF | 0x1F))
        }
    }
}
impl Raw {
    /// Goes behind a damaged place, unless it is very long. The time that was lost follows from the bytes.
    fn again(&mut self, s: File, t: &Stream) -> Res<Option<Frame>> {
        let mut buf = [0; 2048];
        let (mut at, end) = (self.pos + 1, self.end.min(self.pos + (4 << 20)));
        while at < end {
            let n = s.read_at(at, &mut buf)?;
            for i in 0..n {
                if !begins(t.codec, &buf[i..n]) {
                    continue;
                }
                let pos = at + i as u64;
                let Some(f) = frame(s, pos, self.area, t)?.filter(|f| f.sync) else { continue };
                let next = pos + f.whole;
                if next == self.end || frame(s, next, self.area, t)?.is_some() {
                    let lost = (pos - self.pos + f.whole / 2) / f.whole;
                    (self.pos, self.at) = (pos, self.at + lost * f.frames as u64);
                    return Ok(Some(f));
                }
            }
            if n == 0 {
                break;
            }
            at += n as u64;
        }
        Ok(None)
    }
    /// Nearly always all frames have the same size. Then a far place is found without going through all before it.
    fn leap(&mut self, s: File, t: &Stream, goal: u64) -> Res<()> {
        let Some(one) = frame(s, self.pos, self.area, t)? else { return Ok(()) };
        let n = ((goal - self.at) / one.frames as u64).min((self.end - self.pos) / one.whole).saturating_sub(1);
        if n < 64 {
            return Ok(());
        }
        // a head of speech is one byte and proves something only with others behind it
        let row = if matches!(t.codec, Codec::AmrNb | Codec::AmrWb | Codec::G7231) { 8 } else { 1 };
        for k in [n / 4, n / 2, n / 4 * 3, n - 1, n].into_iter().flat_map(|k| k + 1 - row..=k) {
            match frame(s, self.pos + k * one.whole, self.area, t)? {
                Some(f) if (f.whole, f.frames) == (one.whole, one.frames) => {}
                _ => return self.guess(s, t, goal),
            }
        }
        (self.at, self.pos) = (self.at + n * one.frames as u64, self.pos + n * one.whole);
        Ok(())
    }
    /// Frames of all sizes: more than some megabytes ahead a place is as near as the bytes tell.
    fn guess(&mut self, s: File, t: &Stream, goal: u64) -> Res<()> {
        let left = t.guess.saturating_sub(self.at).max(1);
        let way = ((self.end - self.pos) as u128 * (goal - self.at) as u128 / left as u128) as u64;
        if way < 6 << 20 || goal >= t.guess {
            return Ok(());
        }
        let here = (self.at, self.pos);
        self.pos += way;
        self.at = 0;
        match self.again(s, t)? {
            Some(f) => {
                self.at = goal / f.frames as u64 * f.frames as u64;
                self.loose = true;
            }
            None => (self.at, self.pos) = here,
        }
        Ok(())
    }
    fn step(&mut self, s: File, t: &Stream, mut out: Option<&mut [u8]>) -> Res<Option<Packet>> {
        let (mut begin, mut len) = (self.at, 0);
        for i in 0..if out.is_some() { self.group } else { 1 } {
            if self.pos >= self.end {
                break;
            }
            // MLP says at least every 128 units what it is
            let f = match frame(s, self.pos, self.area, t)?.filter(|f| f.sync || self.since < 256) {
                Some(f) if i > 0 && f.sync && f.codec != Codec::Sbc => break,
                Some(f) => f,
                None if i > 0 => break,
                None => match self.again(s, t)? {
                    Some(f) => f,
                    None => return Ok(None),
                },
            };
            if i == 0 {
                begin = self.at;
            }
            if let Some(o) = &mut out {
                let Some(o) = o.get_mut(len..len + f.len as usize) else { break };
                s.read_full(self.pos, o)?
            }
            self.since = if f.sync { 0 } else { self.since + 1 };
            if f.sync
                && !self.loose
                && self.marks.len() < 16384
                && self.marks.last().is_some_and(|m| self.at >= m.0 + 2 * t.rate as u64)
            {
                self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                self.marks.push((self.at, self.pos));
            }
            len += f.len as usize;
            self.pos += f.whole;
            self.at += f.frames as u64;
        }
        if len == 0 {
            return Ok(None);
        }
        packet(len, begin, (self.at - begin) as u32)
    }
}
impl Reader for Raw {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        self.step(s, t, Some(out))
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let speech = matches!(t.codec, Codec::AmrNb | Codec::AmrWb | Codec::G7231);
        let goal = to.saturating_sub(if speech { t.rate / 2 } else { 4096 } as u64);
        let k = self.marks.partition_point(|m| m.0 <= goal);
        (self.at, self.pos) = self.marks[k - 1];
        (self.loose, self.since) = (false, 0);
        self.leap(s, t, goal)?;
        let mut sync = (self.at, self.pos);
        for _ in 0..2000000 {
            if self.at >= goal {
                break;
            }
            if self.step(s, t, None)?.is_none() {
                return Ok(self.at);
            }
            if self.at > goal {
                (self.at, self.pos) = sync;
                break;
            }
            // what comes next may be a beginning
            if frame(s, self.pos, self.area, t)?.is_none_or(|f| f.sync) {
                sync = (self.at, self.pos);
            }
        }
        if self.at > sync.0 {
            (self.at, self.pos) = sync;
        }
        self.since = 0;
        Ok(self.at)
    }
}
#[test]
fn a_damaged_place() {
    // twenty frames of 768 bytes at 48 kHz, 192 kbit/s, and a hole that begins in the third
    let one = [&[0x0B, 0x77, 0, 0, 20, 8 << 3, 2 << 5][..], &[0x55; 761]].concat();
    let mut b = one.repeat(20);
    b[2000..5000].fill(0);
    b.truncate(20 * 768 - 100);
    let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
    let mut buf = alloc::vec![0; 4096];
    let mut at = Vec::new();
    while let Some(p) = d.next(&mut buf).unwrap() {
        at.push(p.at / 1536);
    }
    // The third is there with its beginning, the last one is cut off.
    assert_eq!(at, (0..3).chain(7..19).collect::<Vec<u64>>());
}
/// An hour, and jumps that read a few heads of it
#[test]
fn far_away() {
    let one = [&[0x0B, 0x77, 0, 0, 20, 8 << 3, 2 << 5][..], &[0x55; 761]].concat();
    let file = crate::made::Counted::new(one.repeat(112_500));
    let mut d = file.open().unwrap();
    for to in [172_000_000, 90_000_000, 100, u64::MAX] {
        file.cost();
        let at = d.seek(to).unwrap();
        assert!(at <= to && at + 3 * 4096 > to.min(112_500 * 1536) && at % 1536 == 0, "{at} for {to}");
        assert!(file.cost().1 < 1 << 20);
        let mut buf = [0; 4096];
        assert_eq!(d.next(&mut buf).unwrap().map(|p| p.at), Some(at).filter(|&a| a < 112_500 * 1536));
    }
}
/// Speech has very small frames, and in pauses even smaller ones.
#[test]
fn far_away_in_speech() {
    let one = [&[0x3C][..], &[0x55; 31]].concat();
    let mut b = [b"#!AMR\n", &one.repeat(90_000)[..]].concat();
    for pauses in [false, true] {
        if pauses {
            let quiet = [&[0x44, 1, 2, 3, 4, 5][..], &[0x7C; 7]].concat();
            b.splice(6 + 32 * 30_000..6 + 32 * 30_000, quiet.repeat(1000));
        }
        let file = crate::made::Counted::new(b.clone());
        let mut d = file.open().unwrap();
        file.cost();
        let at = d.seek(80_000 * 160).unwrap();
        assert_eq!(at, 79_975 * 160);
        let (calls, bytes) = file.cost();
        assert!(calls < 120 && (pauses || bytes < 1 << 18), "{calls} {bytes}");
        let head = |k: usize| {
            if pauses && (30_000..38_000).contains(&k) {
                [6, 1][((k - 30_000) % 8 > 0) as usize]
            } else {
                32
            }
        };
        let mut buf = [0; 61];
        assert_eq!(d.next(&mut buf).unwrap().map(|p| (p.at, p.len)), Some((at, head(79_975))));
    }
}
/// The second part of DTS-HD is left out and takes no time.
#[test]
fn finer_dts() {
    let core = [&[0x7F, 0xFE, 0x80, 1, 0, 15 << 2, 31, 0xF0, 2 << 6 | 13 << 2, 0, 0][..], &[0x55; 501]].concat();
    let part = |n: usize| {
        let v = (n as u64 - 1) << 13 | 19 << 29;
        [&[0x64, 0x58, 0x20, 0x25][..], &v.to_be_bytes()[2..], &vec![0xAA; n - 10]].concat()
    };
    let long = |n: usize| {
        let v = (n as u64 - 1) << 5 | 19 << 25 | 1 << 37;
        [&[0x64, 0x58, 0x20, 0x25][..], &v.to_be_bytes()[2..], &vec![0xAA; n - 10]].concat()
    };
    let b = [part(900), long(70_000), part(4000)].map(|p| [&core[..], &p].concat()).concat().repeat(4);
    let all = crate::made::walk(&mut *crate::made::Counted::new(b).open().unwrap());
    assert_eq!(all.len(), 12);
    assert!(all.iter().enumerate().all(|(i, (p, data))| p.at == i as u64 * 512 && data[..] == core[..]));
}
#[test]
fn speech() {
    for (h, n) in [(b"#!AMR\n".as_slice(), 13), (b"#!AMR-WB\n", 18)] {
        let mut b = h.to_vec();
        b.resize(b.len() + n, 0);
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
        assert_eq!(d.next(&mut [0; 64]).unwrap().unwrap().len, n)
    }
}
