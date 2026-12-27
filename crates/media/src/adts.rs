// SPDX-License-Identifier: MIT
//! AAC as a row of frames without a container: the header of a frame, and whether SBR hides inside. `frames` walks.
use crate::{frames, frames::Head, Demux, Info};
use alloc::boxed::Box;
use ft_base::{Res, Source};

pub fn open(src: Box<dyn Source>, name: &str) -> Res<Box<dyn Demux>> {
    frames::open(src, name)
}
pub fn probe(src: &mut dyn Source, name: &str) -> Res<Info> {
    frames::probe(src, name)
}

/// By the index that AAC headers use
pub const RATES: [u32; 13] = [96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350];

pub(crate) fn head(b: &[u8]) -> Option<Head> {
    if b.len() < 7 || b[0] != 0xFF || b[1] & 0xF6 != 0xF0 {
        return None;
    }
    if !crate::ALL_CODECS && b[2] >> 6 == 2 {
        return None; // SSR
    }
    let len = (b[3] as u32 & 3) << 11 | (b[4] as u32) << 3 | b[5] as u32 >> 5;
    let channels = [2, 1, 2, 3, 4, 5, 6, 8][(b[2] as usize & 1) << 2 | b[3] as usize >> 6];
    if len as usize <= start(b) || b[6] & 3 != 0 {
        return None; // more than one block in a frame: nobody writes that, and libavcodec does not read it
    }
    Some(Head {
        len,
        // sync, profile, sampling rate, channels
        same: u32::from_be_bytes([b[0], b[1], b[2], b[3]]) & 0xFFFE_FDC0,
        rate: *RATES.get(b[2] as usize >> 2 & 15)?,
        channels,
        frames: 1024,
        kbps: 0,
    })
}
/// Where the AAC data begins, behind the header and its checksum
pub(crate) fn start(b: &[u8]) -> usize {
    7 + 2 * (b[1] & 1 == 0) as usize
}

/// Is there SBR in this AAC packet (without ADTS header), and does it bring its settings along? A packet with SBR becomes 2,048
/// frames at twice the rate; without it 1,024. Nothing else in ADTS tells, and MP4 files do not always.
///
/// SBR sits in a fill element behind the sound. To get there from the front one would have to unpack everything, so this looks
/// from the back: only the right place adds up to the end of the packet exactly. By chance that happens in one of some hundred
/// packets, so ask several.
pub fn sbr(b: &[u8]) -> Option<bool> {
    let bits = |at: usize, n: usize| {
        let word = (0..3).fold(0u32, |v, i| v << 8 | *b.get(at / 8 + i).unwrap_or(&0) as u32);
        word >> (24 - n - at % 8) & ((1 << n) - 1)
    };
    // (where its contents begin, where the next element begins)
    let fill = |at: usize| match bits(at + 3, 4) {
        15 => (at + 15, at + 15 + (bits(at + 7, 8) as usize + 14) * 8),
        n => (at + 7, at + 7 + n as usize * 8),
    };
    let total = b.len() * 8;
    for at in total.saturating_sub(275 * 8)..total {
        if bits(at, 3) != 6 {
            continue;
        }
        let (inside, mut next) = fill(at);
        let kind = bits(inside, 4);
        if kind != 13 && kind != 14 || next == inside {
            continue;
        }
        while next + 3 <= total && bits(next, 3) == 6 {
            next = fill(next).1;
        }
        if next + 3 <= total && bits(next, 3) == 7 && (next + 3).div_ceil(8) == b.len() {
            return Some(bits(inside + if kind == 14 { 14 } else { 4 }, 1) == 1);
        }
    }
    None
}
