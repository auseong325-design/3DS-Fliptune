// SPDX-License-Identifier: MIT
//! The sound of old QuickTime films: PCM and codecs whose blocks all have one size. The index counts frames there instead of
//! packets, so only the places of the chunks matter.
use crate::even::Kind;
use crate::pcm::{Format, Kind as Pcm};
use crate::second::*;

pub(crate) enum Old {
    Blocks(Kind),
    Plain(Format, u8),
}
impl Old {
    /// Frames that belong together, and their bytes
    pub fn unit(&self) -> (u32, u32) {
        match self {
            Old::Blocks(k) => (k.per, k.block),
            Old::Plain(f, _) => (1, f.bytes as u32 * f.channels as u32),
        }
    }
    pub fn track(self, rate: u32, ch: u32, spans: Vec<(u64, u64)>, total: Option<u64>) -> Res<Track> {
        match self {
            Old::Blocks(k) => k.track(rate, ch, &spans, 0, total),
            Old::Plain(f, bits) => crate::more::pieces(f, bits, rate, spans, total),
        }
    }
}
/// Apple's names for blocks that need no description
pub(crate) fn apple(id: &[u8; 4], ch: u32) -> Option<Kind> {
    Some(match id {
        b"SDX2" | b"CBD2" if (1..=2).contains(&ch) => {
            let codec = if id == b"SDX2" { Codec::Sdx2 } else { Codec::Cbd2 };
            Kind::new(codec, ch, 1).packed(1024).warm(crate::even::ALL)
        }
        b"MAC3" if ch <= 2 => crate::even::mace(Codec::Mace3, ch),
        b"MAC6" if ch <= 2 => crate::even::mace(Codec::Mace6, ch),
        b"agsm" | b"GSM " if ch == 1 => crate::even::gsm(),
        b"G722" if ch == 1 => crate::even::g722(1),
        b"G728" if ch == 1 => Kind::new(Codec::G728, 5, 20).packed(240).warm(200),
        _ => return None,
    })
}
/// `b` is the description of the sound behind its name, `wave` the box in it that some codecs have. Returns rate and channels
/// too. `None` for what is no old kind.
pub(crate) fn kind(name: &[u8; 4], b: &[u8], wave: &[u8]) -> Res<Option<(Old, u32, u32)>> {
    let word = |at: usize| b.get(at..at + 4).map_or(0, |b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let half = |at: usize| word(at) >> 16;
    let version = half(8);
    let (mut ch, mut bits, mut rate) = (half(16), half(18), word(24) >> 16);
    // Of the longer description: frames of a packet, and the bytes of it for all channels
    let (per, block) = if version == 1 { (word(28), word(36)) } else { (0, 0) };
    let little = wave.windows(6).any(|w| w == b"enda\0\x01");
    let plain = |kind, bytes: u32, big_endian| {
        let f = Format { kind, bytes: bytes as u8, big_endian, channels: ch.min(255) as u8 };
        Some(Old::Plain(f, if matches!(kind, Pcm::ALaw | Pcm::MuLaw) { 0 } else { 8 * bytes as u8 }))
    };
    let wide = bits.div_ceil(8);
    let old = match name {
        b"raw " | b"NONE" => plain(if wide == 1 { Pcm::Unsigned } else { Pcm::Int }, wide, true),
        b"twos" => plain(Pcm::Int, wide, true),
        b"sowt" => plain(Pcm::Int, wide, false),
        b"in24" => plain(Pcm::Int, 3, !little),
        b"in32" => plain(Pcm::Int, 4, !little),
        b"42ni" => plain(Pcm::Int, 3, false),
        b"23ni" => plain(Pcm::Int, 4, false),
        b"fl32" => plain(Pcm::Float, 4, !little),
        b"fl64" => plain(Pcm::Float, 8, !little),
        b"alaw" => plain(Pcm::ALaw, 1, true),
        b"ulaw" => plain(Pcm::MuLaw, 1, true),
        b"lpcm" if version == 2 => {
            rate = f64::from_bits((word(32) as u64) << 32 | word(36) as u64) as u32;
            (ch, bits) = (word(40), word(48));
            let flags = word(52);
            let f = Format {
                kind: match (flags & 1, flags & 4, bits) {
                    (1, ..) => Pcm::Float,
                    (_, 0, ..=8) => Pcm::Unsigned,
                    _ => Pcm::Int,
                },
                bytes: (word(56) / ch.max(1)).min(255) as u8,
                big_endian: flags & 2 != 0,
                channels: ch.min(255) as u8,
            };
            Some(Old::Plain(f, bits.min(255) as u8))
        }
        _ => None,
    };
    if let Some(old) = old {
        return if version == 2 && name != b"lpcm" {
            Err(Error::Unsupported("this kind of sound in MP4"))
        } else {
            Ok(Some((old, rate, ch)))
        };
    }
    if !(1..=8).contains(&ch) {
        return Ok(None);
    }
    let blocks = match name {
        b"ima4" => crate::even::apple(ch),
        b"ms\0\x02" | b"ms\0\x11" => crate::even::tagged(name[3] as u16, ch, block, 4, &[])?,
        b"MAC3" if ch <= 2 => crate::even::mace(Codec::Mace3, ch),
        b"MAC6" if ch <= 2 => crate::even::mace(Codec::Mace6, ch),
        b"agsm" if ch == 1 => crate::even::gsm(),
        b"nmos" | b"NELL" if ch == 1 => Kind::new(Codec::Nellymoser, 64, 256).packed(1024).warm(2),
        b"QDM2" => Kind::new(Codec::Qdm2, block, per).warm(4).extra(wave),
        b"QDMC" => Kind::new(Codec::Qdmc, block, per).warm(64).extra(wave),
        _ => return Ok(None),
    };
    Ok(Some((Old::Blocks(blocks), rate, ch)))
}
