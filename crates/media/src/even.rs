// SPDX-License-Identifier: MIT
//! Sound in blocks of one size: speech, the ADPCMs of games, ATRAC. The file only says where they lie.
use crate::second::*;

/// Blocks of one codec, and what the decoder wants to know about them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Kind {
    pub codec: Codec,
    /// Which of the ADPCMs: the place in the list of codec/dec.c
    pub adpcm: u8,
    pub bits: u8,
    /// Bytes of a block, and the frames it becomes
    pub block: u32,
    pub per: u32,
    /// So many blocks go into a packet
    pub group: u32,
    /// So many blocks before a place bring the decoder back to where it would be; `ALL` if only the beginning does.
    pub warm: u32,
    pub bps: u32,
    pub extra: Vec<u8>,
    /// The first byte of all is no step but where the curve begins: so many frames are missing.
    pub lost: u32,
}
/// A sum that never forgets. Behind this many frames a step in the height of the curve is taken for the speed.
pub(crate) const ALL: u32 = u32::MAX;
const FAR: u64 = 1 << 21;

impl Kind {
    pub fn new(codec: Codec, block: u32, per: u32) -> Kind {
        Kind { codec, adpcm: 0, bits: 0, block, per, group: 1, warm: 0, bps: 0, extra: Vec::new(), lost: 0 }
    }
    /// An ADPCM by its number in codec/dec.c, with a head in each block
    pub fn adpcm(kind: u8, bits: u8, block: u32, per: u32) -> Kind {
        Kind { adpcm: kind, bits, ..Kind::new(Codec::Adpcm, block, per) }
    }
    /// The same without heads: `per` frames in `block` bytes, one behind the other
    pub fn stream(kind: u8, bits: u8, block: u32, per: u32) -> Kind {
        Kind { warm: ALL, ..Kind::adpcm(kind, bits, block, per).packed(1024) }
    }
    /// Small blocks: about `frames` frames of them in a packet
    pub fn packed(self, frames: u32) -> Kind {
        Kind { group: (frames / self.per.max(1)).max(1), ..self }
    }
    pub fn warm(self, blocks: u32) -> Kind {
        Kind { warm: blocks, ..self }
    }
    pub fn extra(self, extra: &[u8]) -> Kind {
        Kind { extra: extra.to_vec(), ..self }
    }
    /// What `dec_open` wants before the extra data
    pub fn setup(&self, rate: u32) -> Vec<u8> {
        let bps = if self.bps > 0 || self.per == 0 {
            self.bps
        } else {
            (self.block as u64 * 8 * rate as u64 / self.per as u64).min(99_999_999) as u32
        };
        let mut b = Vec::with_capacity(12 + self.extra.len());
        b.extend(self.block.to_le_bytes());
        b.extend([self.bits, self.adpcm, 0, 0]);
        b.extend(bps.to_le_bytes());
        b.extend(&self.extra);
        b
    }
    /// A song of these blocks, in pieces of the file (place, bytes). `total` frames of it are music, behind the first `start`.
    pub fn track(self, rate: u32, ch: u32, spans: &[(u64, u64)], start: u32, total: Option<u64>) -> Res<Track> {
        let mut places = Vec::new();
        places.try_reserve_exact(spans.len()).map_err(|_| Error::NoMemory)?;
        if self.block == 0 || self.per == 0 {
            return Err(Error::Bad("block size"));
        }
        let (mut blocks, mut tail) = (0, 0);
        for (i, &(at, len)) in spans.iter().enumerate() {
            let n = len / self.block as u64;
            tail = len % self.block as u64;
            if i + 1 < spans.len() || !matches!(self.codec, Codec::Qoa) {
                tail = 0;
            }
            if n + tail.min(1) > 0 {
                places.push((at, blocks));
            }
            blocks += n;
        }
        if blocks == 0 && tail == 0 {
            return Err(Error::Bad("no sound"));
        }
        let all = (blocks * self.per as u64).saturating_sub(start as u64 + self.lost as u64).max(1);
        // what the file says may be more than there is
        let total = total.filter(|&n| n > 0 && (n <= all || tail > 0));
        let (pf, pb) = (self.per.checked_mul(self.group), self.block.checked_mul(self.group));
        let (pf, pb) = pf.zip(pb).ok_or(Error::TooBig)?;
        let mut t = stream(self.codec, rate, ch, 0, total, pf, pb)?;
        t.guess = all;
        t.start = start;
        t.extra = self.setup(rate);
        Ok((t, Box::new(Even { kind: self, places, blocks, tail, k: 0 })))
    }
}

/// The ADPCM of OKI and Dialogic, twelve bits. There are two ways to compute it, and no file says which one its encoder went:
/// the chips cut the rest off each part of a step (SoX does it too), others only off the whole. In the wrong way the sound
/// slides away from the middle until it is cut off there, so the beginning is computed in both ways.
#[derive(Clone, Copy, Default)]
struct Oki {
    x: i32,
    at: i32,
}
impl Oki {
    /// Its place in the list of codec/dec.c, and how much of a file is looked at
    const NUMBER: u8 = 8;
    const LOOK: u64 = 16 << 10;
    /// How far a step goes
    fn far(self, d: i32, cut: bool) -> i32 {
        const STEPS: [i32; 49] = [
            16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157,
            173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166,
            1282, 1411, 1552,
        ];
        let step = STEPS[self.at.clamp(0, 48) as usize];
        if cut {
            (step >> 3) + (d & 1) * (step >> 2) + (d >> 1 & 1) * (step >> 1) + (d >> 2) * step
        } else {
            ((2 * d + 1) * step) >> 3
        }
    }
    fn step(&mut self, n: u8, cut: bool) -> i32 {
        let d = (n & 7) as i32;
        let by = self.far(d, cut);
        self.x = (if n & 8 != 0 { self.x - by } else { self.x + by }).clamp(-2048, 2047);
        self.at = (self.at + [-1, -1, -1, -1, 2, 4, 6, 8][d as usize]).clamp(0, 48);
        self.x
    }
    /// `one`: both halves of a byte belong to the same channel.
    fn cuts_each_part(b: &[u8], one: bool) -> bool {
        let slides = |cut: bool| {
            let mut c = Oki::default();
            let mean = |part: &[u8]| {
                let halves = part.iter().flat_map(|b| [Some(b >> 4), one.then_some(b & 15)]).flatten();
                halves.map(|n| c.step(n, cut)).sum::<i32>().unsigned_abs() as u64
            };
            b.chunks(2048).map(mean).sum::<u64>()
        };
        slides(true) < slides(false)
    }
}
impl Kind {
    /// What only the sound tells about how it is to be decoded: `spans` as in `track`.
    pub fn listen(self, s: File, ch: u32, spans: &[(u64, u64)]) -> Res<Kind> {
        let (Codec::Adpcm, Oki::NUMBER, Some(&(at, len))) = (self.codec, self.adpcm, spans.first()) else {
            return Ok(self);
        };
        let len = len.min(Oki::LOOK).min(s.len().saturating_sub(at));
        let b = bytes(s, at, len, Oki::LOOK as u32)?;
        // codec/more.sh: as many bits a second as nothing has
        Ok(Kind { bps: Oki::cuts_each_part(&b, ch == 1) as u32, ..self })
    }
}
#[test]
fn oki_as_its_encoder_meant_it() {
    extern crate std;
    for cut in [false, true] {
        let (mut c, mut b) = (Oki::default(), Vec::new());
        for i in 0..30_000 {
            // rises slowly and falls fast, as plucked strings do
            let want = (i * 37 % 1500 - 750) + ((i as f64 * 0.13).sin() * 300.0) as i32;
            // the step that comes nearest
            let d = (0..8).min_by_key(|&d| (c.far(d, cut) - (want - c.x).abs()).abs()).unwrap();
            let n = d as u8 | ((want < c.x) as u8) << 3;
            c.step(n, cut);
            match i % 2 {
                0 => b.push(n << 4),
                _ => *b.last_mut().unwrap() |= n,
            }
        }
        for spans in [&[(0, 15_000)][..], &[(4000, 1 << 40)], &[]] {
            let k = Kind::stream(8, 4, 1, 2).listen(&mut &b[..], 1, spans).unwrap();
            assert_eq!(k.setup(8000)[8..12] == [1, 0, 0, 0], cut && !spans.is_empty());
        }
    }
}

struct Even {
    kind: Kind,
    /// Where a piece begins, and the blocks before it
    places: Vec<(u64, u64)>,
    blocks: u64,
    /// Bytes of a last short block
    tail: u64,
    k: u64,
}
impl Reader for Even {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        let (k, one) = (self.k, &self.kind);
        let i = self.places.partition_point(|p| p.1 <= k);
        let Some(&(at, before)) = i.checked_sub(1).and_then(|i| self.places.get(i)) else { return Ok(None) };
        let pos = at + (k - before) * one.block as u64;
        if k >= self.blocks {
            if k > self.blocks || self.tail == 0 {
                return Ok(None);
            }
            s.read_full(pos, out.get_mut(..self.tail as usize).ok_or(Error::Short)?)?;
            self.k += 1;
            return packet(self.tail as usize, k * one.per as u64, 0);
        }
        let end = self.places.get(i).map_or(self.blocks, |p| p.1);
        let n = (end - k).min(one.group as u64) as u32;
        let len = (n * one.block) as usize;
        s.read_full(pos, out.get_mut(..len).ok_or(Error::Short)?)?;
        self.k += n as u64;
        let lost = if k == 0 { one.lost } else { 0 };
        packet(len, (k * one.per as u64).saturating_sub(one.lost as u64), n * one.per - lost)
    }
    fn seek(&mut self, _: File, _: &Stream, to: u64) -> Res<u64> {
        let per = self.kind.per as u64;
        let all = self.blocks + self.tail.min(1);
        if to >= all * per {
            self.k = all;
            return Ok(all * per);
        }
        let k = to / per;
        self.k = match self.kind.warm {
            ALL if k * per <= FAR || self.kind.lost > 0 => 0,
            ALL => k - 65536 / per,
            // Packets always begin at the same places.
            n => k.saturating_sub(n as u64) / self.kind.group as u64 * self.kind.group as u64,
        };
        Ok((self.k * per).saturating_sub(self.kind.lost as u64))
    }
}

/// The IMA ADPCM of Apple
pub(crate) fn apple(ch: u32) -> Kind {
    Kind::adpcm(38, 4, 34 * ch, 64).packed(1024).warm(64)
}
/// The two codecs of the first Macs that could play
pub(crate) fn mace(codec: Codec, ch: u32) -> Kind {
    Kind { bits: 8, ..Kind::new(codec, ch * if codec == Codec::Mace3 { 2 } else { 1 }, 6).packed(1536).warm(ALL) }
}
pub(crate) fn g722(ch: u32) -> Kind {
    Kind { bits: 8, ..Kind::new(Codec::G722, ch, 2).packed(1024).warm(4096) }
}
pub(crate) fn g726(bits: u32) -> Kind {
    Kind { bits: bits as u8, ..Kind::new(Codec::G726, bits, 8).packed(1024).warm(2048) }
}
/// Telephones, as Unix writes it down
pub(crate) fn gsm() -> Kind {
    Kind::new(Codec::Gsm, 33, 160).packed(480).warm(99)
}

/// The kinds of sound that a number stands for in WAV, and wherever else that number is used. `ext` is what comes behind
/// the first 18 bytes.
pub(crate) fn tagged(tag: u16, ch: u32, align: u32, bits: u32, ext: &[u8]) -> Res<Kind> {
    let no = || Err(Error::Unsupported("WAVE codec"));
    let one = ch == 1;
    let fit = |head: u32| align.checked_sub(head).filter(|_| (1..=8).contains(&ch) && align <= 1 << 16);
    let ima = |kind| {
        let (bytes, frames) = match bits {
            2 => (4, 16),
            3 => (12, 32),
            4 => (4, 8),
            5 => (20, 32),
            _ => return no(),
        };
        let n = fit(4 * ch).ok_or(Error::Bad("ADPCM block"))? / (bytes * ch) * frames;
        // the head of a block holds a frame too, except in Xbox games
        Ok(Kind::adpcm(kind, bits as u8, align, n + u32::from(kind == 0)))
    };
    Ok(match tag {
        0x02 => Kind::adpcm(1, 4, align, fit(6 * ch).ok_or(Error::Bad("ADPCM block"))? * 2 / ch),
        0x11 => ima(0)?,
        0x69 => ima(7)?,
        0x10 | 0x17 => Kind::stream(8, bits.clamp(3, 4) as u8, ch, 2),
        0x20 => Kind::stream(2, 4, ch, 2),
        0x200 => Kind::stream(3, 4, ch, 2),
        0x22 | 0x1501 if one => Kind::new(Codec::TrueSpeech, 32, 240).warm(12).extra(ext),
        0x31 | 0x32 | 0x1500 if one => Kind::new(Codec::GsmMs, 65, 320).warm(50),
        0x42 | 0x111 | 0xA100 if one => Kind::new(Codec::G7231, if align == 20 { 20 } else { 24 }, 240).warm(20),
        0x45 | 0x14 | 0x40 | 0x64 if one && (2..=5).contains(&bits) => g726(bits),
        0x41 | 0xCD02 if one => Kind::new(Codec::G728, 5, 20).packed(240).warm(200),
        0x83 | 0x2222 | 0x729A if one => Kind::new(Codec::G729, 10, 80).warm(12),
        0x61 => Kind::adpcm(6, 4, align, 1 + fit(4 * ch).ok_or(Error::Bad("ADPCM block"))? * 2 / ch),
        0x62 if ch == 2 => Kind::adpcm(5, 4, align, fit(16).ok_or(Error::Bad("ADPCM block"))? * 2 / 3 * 2),
        0x100 if one => Kind::stream(10, 4, 1, 2),
        0x125 if one && ext.len() >= 2 && (3..=5).contains(&bits) => {
            let per = u16::from_le_bytes([ext[0], ext[1]]);
            Kind::adpcm(9, bits as u8, align, per as u32).extra(&ext[..2])
        }
        0x270 if ch <= 2 && ext.len() >= 14 => Kind::new(Codec::Atrac3, align, 1024).warm(2).extra(&ext[..14]),
        0x28E if one => Kind::new(Codec::MsnSiren, 40, 320).warm(4),
        0x28F => g722(ch),
        // Intel stores one 256-sample block in 64 bytes per channel.
        0x401 if one => Kind::new(Codec::Imc, 64, 256).warm(64),
        0x402 if matches!(ch, 1 | 2) => Kind::new(Codec::Iac, 64 * ch, 256).warm(64),
        0x400 if bits == 2 => {
            let n = (align / ch.max(1)).checked_sub(4).ok_or(Error::Bad("ADPCM block"))?;
            Kind::adpcm(11, 2, align, 1 + n * 4)
        }
        0xFFFE => return guid(align, ext),
        _ => return no(),
    })
}
/// The same for the long names that newer kinds have instead of numbers
fn guid(align: u32, ext: &[u8]) -> Res<Kind> {
    let name = ext.get(6..22).ok_or(Error::Short)?;
    match name {
        b"\xBF\xAA\x23\xE9\x58\xCB\x71\x44\xA1\x19\xFF\xFA\x01\xE4\xCE\x62" => {
            Ok(Kind::new(Codec::Atrac3p, align, 2048).warm(2))
        }
        b"\xD2\x42\xE1\x47\xBA\x36\x8D\x4D\x88\xFC\x61\x65\x4F\x8C\x83\x6C" => {
            let setup = ext.get(22..34).ok_or(Error::Short)?;
            Ok(Kind { block: align, ..crate::sony::nine(setup)? })
        }
        b"\x3A\xC1\xFA\x38\x81\x1D\x43\x61\xA4\x0D\xCE\x53\xCA\x60\x7C\xD1" => Ok(dfpwm()),
        _ => Err(Error::Unsupported("WAVE codec")),
    }
}
/// One bit for a frame of the only channel that FFmpeg takes
pub(crate) fn dfpwm() -> Kind {
    Kind { bits: 1, ..Kind::new(Codec::Dfpwm, 1, 8).packed(1024).warm(ALL) }
}
/// Quite OK Audio: every frame begins with all that is needed
pub(crate) fn qoa(s: File) -> Res<Track> {
    let h = read::<16>(s, 0)?;
    let total = u32::from_be_bytes([h[4], h[5], h[6], h[7]]) as u64;
    let rate = u32::from_be_bytes([0, h[9], h[10], h[11]]);
    let (per, size) = (u16::from_be_bytes([h[12], h[13]]) as u32, u16::from_be_bytes([h[14], h[15]]) as u32);
    Kind::new(Codec::Qoa, size, per).track(rate, h[8] as u32, &[(8, s.len() - 8)], 0, Some(total))
}

#[test]
fn intel_blocks_in_windows_files() {
    for (tag, channels, codec) in [(0x401, 1, Codec::Imc), (0x402, 1, Codec::Iac), (0x402, 2, Codec::Iac)] {
        let kind = tagged(tag, channels, 0, 16, &[]).unwrap();
        assert_eq!((kind.codec, kind.block, kind.per), (codec, 64 * channels, 256));
        assert!(tagged(tag, 3, 64, 16, &[]).is_err());
    }
    assert!(tagged(0x401, 2, 128, 16, &[]).is_err());
}
