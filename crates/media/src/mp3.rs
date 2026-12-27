// SPDX-License-Identifier: MIT
//! MPEG-1, 2 and 2.5 sound, layers 1 to 3: the header of a frame, and the first frame that carries no sound but the length
//! and a table (Xing, Info, VBRI, with LAME's additions). `frames` walks from frame to frame.
use crate::{frames, frames::Head, Demux, Info};
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Rd, Res, Source};

pub fn open(src: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    frames::open(src, name)
}
pub fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    frames::probe(src, name)
}

/// Decoding layer 3 delays the sound by this much, whatever the encoder.
pub(crate) const DECODER_DELAY: u32 = 529;

#[rustfmt::skip]
static KBPS: [[u16; 15]; 5] = [
    [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
    [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// The fields of a header that is possible at all. The bit rate may be 0: "free".
struct Fields {
    /// MPEG-2 and 2.5
    low: bool,
    layer: u8,
    rate: u32,
    kbps: u32,
    pad: u32,
    mono: bool,
}
impl Fields {
    fn read(b: &[u8]) -> Option<Self> {
        let &[0xFF, b1, b2, b3, ..] = b else { return None };
        let (version, layer, index, speed) = (b1 >> 3 & 3, 4 - (b1 >> 1 & 3), b2 >> 4, b2 >> 2 & 3);
        if b1 < 0xE0 || version == 1 || layer == 4 || index == 15 || speed == 3 {
            return None;
        }
        let low = version != 3;
        Some(Fields {
            low,
            layer,
            rate: [44100, 48000, 32000][speed as usize] >> [2, 0, 1, 0][version as usize],
            kbps: Self::kbps(low, layer, index),
            pad: (b2 >> 1 & 1) as u32,
            mono: b3 >> 6 == 3,
        })
    }
    fn kbps(low: bool, layer: u8, index: u8) -> u32 {
        let row = if low { 3 + (layer > 1) as usize } else { layer as usize - 1 };
        KBPS[row][index as usize] as u32
    }
    fn frames(&self) -> u32 {
        match (self.layer, self.low) {
            (1, _) => 384,
            (3, true) => 576,
            _ => 1152,
        }
    }
    fn len(&self, kbps: u32) -> u32 {
        let bytes = self.frames() / 8 * kbps * 1000 / self.rate;
        if self.layer == 1 {
            (bytes / 4 + self.pad) * 4
        } else {
            bytes + self.pad
        }
    }
    /// Layer 3: what stands between the header and the main data
    fn side(&self) -> usize {
        [[32, 17], [17, 9]][self.low as usize][self.mono as usize]
    }
}

pub(crate) fn head(b: &[u8]) -> Option<Head> {
    let f = Fields::read(b).filter(|f| f.kbps > 0)?;
    let kbps = f.kbps;
    Some(Head {
        len: f.len(kbps),
        // sync, version, layer, sampling rate
        same: u32::from_be_bytes([b[0], b[1], b[2], b[3]]) & 0xFFFE_0C00,
        rate: f.rate,
        channels: 2 - f.mono as u8,
        frames: f.frames(),
        kbps,
    })
}
/// No bit rate in the header: such frames do not say how long they are.
pub(crate) fn free(b: &[u8]) -> bool {
    Fields::read(b).is_some_and(|f| f.kbps == 0)
}
/// The longest frame a song with this header can have
pub(crate) fn most(b: &[u8]) -> u32 {
    Fields::read(b).map_or(0, |f| Fields { pad: 1, ..f }.len(Fields::kbps(f.low, f.layer, 14)))
}

/// How a layer 3 frame depends on those before it: bytes of its data that lie in earlier frames, and bytes of data that it
/// has room for itself.
pub(crate) fn reservoir(b: &[u8]) -> Option<(u32, u32)> {
    let f = Fields::read(b).filter(|f| f.layer == 3)?;
    let at = 4 + 2 * (b[1] & 1 == 0) as usize; // behind the checksum
    let begin = if f.low { *b.get(at)? as u32 } else { (*b.get(at)? as u32) << 1 | *b.get(at + 1)? as u32 >> 7 };
    Some((begin, b.len().saturating_sub(at + f.side()) as u32))
}

/// What the first frame says when it is not sound.
#[derive(Default, Debug, PartialEq)]
pub(crate) struct Sign {
    pub frames: u32,
    pub bytes: u32,
    /// Frame numbers and how many bytes behind the beginning of this frame they lie
    pub table: Vec<(u32, u32)>,
    /// Frames that the encoder put in front and behind
    pub trim: Option<(u32, u32)>,
    /// LAME's own measurement, in 1/100 dB
    pub gain: Option<i16>,
}
pub(crate) fn sign(b: &[u8]) -> Option<Sign> {
    let f = Fields::read(b).filter(|f| f.layer == 3)?;
    // A checksum moves everything by two bytes, but not every writer thinks of it.
    for at in [4 + f.side(), 6 + f.side()] {
        if matches!(b.get(at..at + 4), Some(b"Xing" | b"Info")) {
            return Some(xing(&b[at + 4..]).unwrap_or_default());
        }
    }
    matches!(b.get(36..40), Some(b"VBRI")).then(|| vbri(&b[40..]).unwrap_or_default())
}
fn xing(b: &[u8]) -> Res<Sign> {
    let mut r = Rd::new(b);
    let mut s = Sign::default();
    let has = r.u32be()?;
    if has & 1 != 0 {
        s.frames = r.u32be()?;
    }
    if has & 2 != 0 {
        s.bytes = r.u32be()?;
    }
    if has & 4 != 0 {
        let toc = r.take(100)?;
        if s.frames > 0 && s.bytes > 0 && toc.is_sorted() {
            let part = |x: u32, n: u64, of: u64| (x as u64 * n / of) as u32;
            // the 256ths are rounded down: the middle is the better guess
            let place = |i: usize| if i == 0 { 0 } else { toc[i] as u64 * 2 + 1 };
            s.table = (0..100).map(|i| (part(s.frames, i as u64, 100), part(s.bytes, place(i), 512))).collect();
        }
    }
    if has & 8 != 0 {
        r.u32be()?;
    }
    // LAME and those that write like it
    let Ok(lame) = r.take(24) else { return Ok(s) };
    if lame[..4].iter().all(u8::is_ascii_graphic) {
        let n = u32::from_be_bytes([0, lame[21], lame[22], lame[23]]);
        // both 0: left out by a program that only copies the rest
        s.trim = Some((n >> 12, n & 0xFFF)).filter(|&t| t != (0, 0));
        let g = u16::from_be_bytes([lame[15], lame[16]]);
        // kind 1: the song by itself; who measured it: 0 means nobody
        if g >> 13 == 1 && g >> 10 & 7 != 0 {
            let v = (g & 0x1FF) as i16 * 10;
            s.gain = Some(if g & 0x200 != 0 { -v } else { v });
        }
    }
    Ok(s)
}
fn vbri(b: &[u8]) -> Res<Sign> {
    let mut r = Rd::new(b);
    r.skip(6)?; // version, delay, quality
    let mut s = Sign { bytes: r.u32be()?, frames: r.u32be()?, ..Sign::default() };
    let (entries, scale, size, each) = (r.u16be()?, r.u16be()? as u32, r.u16be()? as usize, r.u16be()? as u32);
    if size > 4 {
        return Ok(s);
    }
    let (mut n, mut at) = (0u32, 0u32);
    for i in 0..entries {
        let Ok(b) = r.take(size) else { break };
        // a hundred places are enough
        if i % entries.div_ceil(100) == 0 {
            s.table.push((n, at));
        }
        n = n.saturating_add(each);
        at = at.saturating_add(b.iter().fold(0u32, |v, &b| v << 8 | b as u32).saturating_mul(scale));
    }
    Ok(s)
}
