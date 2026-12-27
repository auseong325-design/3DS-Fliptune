// SPDX-License-Identifier: MIT
use crate::second::*;
struct Block {
    len: u32,
    flags: u32,
    at: u64,
    frames: u32,
    total: u64,
    version: u16,
}
fn header(s: File, p: u64, end: u64) -> Res<Block> {
    let b = read::<32>(s, p)?;
    if &b[..4] != b"wvpk" {
        return Err(Error::Bad("wvpk"));
    }
    let mut r = Rd::new(&b[4..]);
    let n = r.u32le()?;
    let version = r.u16le()?;
    if version < 0x402 {
        return Err(Error::Unsupported("WavPack v3"));
    }
    if version > 0x410 || !(24..=1048576).contains(&n) || p + n as u64 + 8 > end {
        return Err(Error::Bad("WavPack block"));
    }
    let index_hi = r.u8()? as u64;
    let hi = r.u8()? as u64;
    let total = r.u32le()? as u64;
    let total = if total == 0xffffffff { 0 } else { total + hi * 0xffffffff };
    let at = r.u32le()? as u64 + (index_hi << 32);
    let frames = r.u32le()?;
    let flags = r.u32le()?;
    Ok(Block { len: n + 8, flags, at, frames, total, version })
}
/// A piece of a block by its number: where it lies, and how long it is
fn piece(s: File, mut p: u64, end: u64, number: u8) -> Res<Option<(u64, u64)>> {
    for _ in 0..128 {
        if p + 2 > end {
            break;
        }
        let [id, n] = read(s, p)?;
        p += 2;
        let mut n = n as u64;
        if id & 128 != 0 {
            n += 256 * u16::from_le_bytes(read(s, p)?) as u64;
            p += 2
        }
        if p + 2 * n > end {
            break;
        }
        if id & 63 == number {
            return Ok(Some((p, 2 * n)));
        }
        p += 2 * n
    }
    Ok(None)
}
/// How often the rate of DSD is doubled, and how its bytes are packed: 0 not at all, 1 fast, 3 strongly
fn packed(s: File, p: u64, h: &Block) -> Res<Option<[u8; 2]>> {
    piece(s, p + 32, p + h.len as u64, 14)?.map(|(at, _)| read(s, at)).transpose()
}
fn custom(s: File, p: u64, end: u64) -> Res<u32> {
    match piece(s, p, end, 39)? {
        Some((p, 4)) => {
            let [a, b, c] = read(s, p)?;
            Ok(u32::from_le_bytes([a, b, c, 0]))
        }
        _ => Err(Error::Bad("WavPack sample rate")),
    }
}
struct Wv {
    first: u64,
    pos: u64,
    end: u64,
}
fn group(s: File, p: u64, end: u64) -> Res<(Block, u32)> {
    let mut b = header(s, p, end)?;
    if b.flags & 0x800 == 0 {
        return Err(Error::Bad("WavPack initial"));
    }
    let mut ch = 0;
    let mut flags = b.flags;
    loop {
        ch += if flags & 4 == 0 { 2 } else { 1 };
        if flags & 0x1000 != 0 {
            return Ok((b, ch));
        }
        if ch >= 8 {
            return Err(Error::TooBig);
        }
        let c = header(s, p + b.len as u64, end)?;
        if c.at != b.at || c.frames != b.frames || c.flags & 0x800 != 0 {
            return Err(Error::Bad("WavPack group"));
        }
        b.len += c.len;
        flags = c.flags;
    }
}
/// The first block with sound that begins at `from` or behind, but before `to`
fn find(s: File, mut from: u64, to: u64, end: u64) -> Res<Option<(u64, Block)>> {
    let mut buf = [0; 2048];
    while from < to {
        let n = s.read_at(from, &mut buf)?;
        if n < 4 {
            break;
        }
        for (k, _) in buf[..n].windows(4).enumerate().filter(|w| w.1 == b"wvpk") {
            let p = from + k as u64;
            if p >= to {
                break;
            }
            match header(s, p, end) {
                Ok(b) if b.frames > 0 && b.flags & 0x800 != 0 => return Ok(Some((p, b))),
                Err(e @ Error::Io(_)) => return Err(e),
                _ => {}
            }
        }
        from += (n - 3) as u64;
    }
    Ok(None)
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    let end = s.len();
    let end = crate::apev2::read_end(s, end, i)?;
    let mut p = 0;
    for _ in 0..32 {
        let h = header(s, p, end)?;
        if h.frames == 0 {
            p += h.len as u64;
            continue;
        }
        let (b, ch) = group(s, p, end)?;
        let mut rate =
            [6000, 8000, 9600, 11025, 12000, 16000, 22050, 24000, 32000, 44100, 48000, 64000, 88200, 96000, 192000, 0]
                [((b.flags >> 23) & 15) as usize];
        if rate == 0 {
            rate = custom(s, p + 32, p + h.len as u64)?
        }
        if b.flags >> 31 != 0 {
            // The rate of DSD is told as that of its bytes, so many times doubled.
            let [double, _] = packed(s, p, &h)?.ok_or(Error::Bad("WavPack DSD"))?;
            let rate = rate.checked_shl(double as u32).filter(|r| matches!(r, 352_800 | 705_600));
            let rate = rate.ok_or(Error::Unsupported("DSD rate"))?;
            let most = b.frames.max(rate / 8);
            let frames = (b.total != 0).then_some(b.total);
            let mut t = stream(Codec::DsdMsbf, rate, ch, 1, frames, most, b.len.max(most * ch + 4096))?;
            t.start = crate::DSD_DELAY * (rate / 88_200);
            // Each block has its own way, and the strongest takes five times as long: look at four of them.
            let mut strong = 0;
            for k in [1, 3, 5, 7] {
                if let Some((p, h)) = find(s, p + (end - p) * k / 8, end, end)? {
                    strong += matches!(packed(s, p, &h)?, Some([_, 3])) as u8;
                }
            }
            t.extra = [&b"wvpk"[..], &b.version.to_le_bytes(), &[strong]].concat();
            return Ok((t, Box::new(Wv { first: p, pos: p, end })));
        }
        let mut t = stream(
            Codec::WavPack,
            rate,
            ch,
            8 * ((b.flags & 3) as u8 + 1),
            (b.total != 0).then_some(b.total),
            b.frames.max(rate),
            b.len.max(4 * ch * rate.min(48000) + 4096),
        )?;
        t.extra = b.version.to_le_bytes().to_vec();
        return Ok((t, Box::new(Wv { first: p, pos: p, end })));
    }
    Err(Error::Bad("WavPack metadata"))
}
impl Reader for Wv {
    fn next(&mut self, s: File, t: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        // A damaged place is passed over, unless it is very long.
        let far = self.end.min(self.pos + (4 << 20));
        for _ in 0..32 {
            if self.pos >= self.end {
                return Ok(None);
            }
            let found = match header(s, self.pos, self.end) {
                Ok(h) if h.frames == 0 => {
                    self.pos += h.len as u64;
                    continue;
                }
                h => h.and_then(|_| group(s, self.pos, self.end)),
            };
            match found {
                Ok((b, ch))
                    if ch == t.channels as u32 && b.len as usize <= out.len() && b.frames <= t.packet_frames =>
                {
                    s.read_full(self.pos, &mut out[..b.len as usize])?;
                    self.pos += b.len as u64;
                    return packet(b.len as usize, b.at, b.frames);
                }
                Err(e @ Error::Io(_)) => return Err(e),
                _ => match find(s, self.pos + 1, far, self.end)? {
                    Some((p, _)) => self.pos = p,
                    None => return Ok(None),
                },
            }
        }
        Err(Error::Bad("WavPack empty blocks"))
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        let mut at = self.go(s, t, to)?;
        // Four or eight bytes of DSD make a frame, and blocks need not be of whole ones: begin where one does.
        for _ in 0..8 {
            if t.codec != Codec::DsdMsbf || at % 8 == 0 || at >= t.length() {
                break;
            }
            at = self.go(s, t, at + 4096 - 1)?;
        }
        Ok(at)
    }
}
impl Wv {
    fn go(&mut self, s: File, t: &Stream, mut to: u64) -> Res<u64> {
        let dsd = t.codec == Codec::DsdMsbf;
        // The last sound of DSD comes out behind its last byte.
        if t.frames.is_some_and(|n| to >= n + if dsd { t.start as u64 } else { 0 }) {
            self.pos = self.end;
            return Ok(t.length());
        }
        if dsd {
            // what its filter looks back at
            to = to.min(t.length() - 1).saturating_sub(4096);
        }
        let (mut lo, mut hi, mut at) = (self.first, self.end, 0);
        self.pos = lo;
        for _ in 0..48 {
            if lo >= hi || to == at {
                break;
            }
            let mid = lo + (hi - lo) / 2;
            match find(s, mid, hi.min(mid + t.packet_bytes as u64), self.end)? {
                Some((p, b)) if b.at <= to => {
                    (self.pos, at) = (p, b.at);
                    lo = p + b.len as u64;
                    if to < at + b.frames as u64 {
                        return Ok(at);
                    }
                }
                _ => hi = mid,
            }
        }
        Ok(at)
    }
}
#[test]
fn early_version() {
    let mut b = [0; 32];
    b[..4].copy_from_slice(b"wvpk");
    b[8] = 3;
    assert!(matches!(parse(&mut &b[..], None), Err(Error::Unsupported("WavPack v3"))))
}
/// Blocks of 1022 bytes for each side, packed as `way` says
#[test]
fn dsd_blocks() {
    let file = |way: fn(u32) -> u8| {
        let mut f = Vec::new();
        for n in 0..100u32 {
            f.extend(b"wvpk");
            f.extend((24u32 + 4 + 600).to_le_bytes());
            f.extend([0x10, 4, 0, 0]);
            for v in [102_200, n * 1022, 1022, 1 << 31 | 9 << 23 | 0x1800 | 1, 0] {
                f.extend(v.to_le_bytes());
            }
            f.extend([128 | 14, 44, 1, 0, 3, way(n)]);
            f.resize(f.len() + 598, 0x55);
        }
        f
    };
    for (way, strong) in
        [((|_| 1) as fn(u32) -> u8, 0), (|n| 3 * (n == 0) as u8, 0), (|n| 1 + (n % 2) as u8 * 2, 2), (|_| 3, 4)]
    {
        let f = file(way);
        let mut f = &f[..];
        let (t, mut r) = parse(&mut f, None).unwrap();
        assert_eq!((t.codec, t.rate, t.channels, t.frames), (Codec::DsdMsbf, 352_800, 2, Some(102_200)));
        assert_eq!(t.extra[..6], *b"wvpk\x10\x04");
        if strong != 2 {
            assert_eq!(t.extra[6], strong);
        }
        let mut out = vec![0; t.packet_bytes as usize];
        for to in [0, 5_000, 50_000, 102_199] {
            let at = r.seek(&mut f, &t, to).unwrap();
            assert!(at % 8 == 0 && at <= to.saturating_sub(4096).max(4096), "{at} for {to}");
            assert_eq!(r.next(&mut f, &t, &mut out).unwrap().unwrap().at, at);
        }
    }
}
