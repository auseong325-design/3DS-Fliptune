// SPDX-License-Identifier: MIT
//! How much work a song is, before anybody has begun with it.
use crate::{Codec, Stream};

/// Estimated work of decoding and of bringing the sound to the rate of the console, in hundredths of what one core of an old
/// 3DS does. MP3, AAC, HE-AAC, FLAC and Opus are scaled from what was measured on both consoles (docs/ARCHITECTURE.md, chapter
/// 2), the others are ARM instructions counted under QEMU at 2.5 cycles for each: codec/README.md, docs/FORMATS.md. Pieces of
/// noise at the highest bit rate were counted, so ordinary songs need less.
pub fn work(codec: Option<Codec>, rate: u32, channels: u8, kbps: u32) -> u8 {
    let decode = match codec {
        Some(Codec::Mp3) => 14.0,
        // low bit rates at a full sampling rate are HE-AAC
        Some(Codec::Aac) if kbps < 100 && rate >= 32_000 => 36.0,
        Some(Codec::Aac) => 10.0,
        Some(Codec::Flac) => 8.0,
        Some(Codec::Opus) => 17.0 + kbps.min(512) as f32 / 24.0,
        Some(Codec::Vorbis) => 15.0,
        Some(Codec::Alac) => 22.0,
        Some(Codec::Pcm) => 1.0,
        // most pieces are FLAC; those in LZMA cost about 13 (estimated, docs/FORMATS.md)
        Some(Codec::Disc) => 10.0,
        // That of its third strength: `Stream::work` knows better
        Some(Codec::Ape) => 77.0,
        Some(Codec::WmaLossless) => 58.0,
        Some(Codec::WavPack) => 30.0,
        Some(Codec::Tak) => 25.0,
        Some(Codec::Tta) => 24.0,
        Some(Codec::WmaPro | Codec::Wma1 | Codec::Wma2 | Codec::Ac3 | Codec::Eac3) => 12.0,
        Some(Codec::Mpc7 | Codec::Mpc8) => 10.0,
        // whatever their rate, 88.2 kHz come out: 45 and 75, and 12 for the rest of the way
        Some(Codec::DsdLsbfPlanar | Codec::DsdMsbfPlanar | Codec::DsdMsbf) => {
            return if rate > 352_800 { 87 } else { 57 }
        }
        // More sides than two are counted below.
        Some(Codec::Dts | Codec::TrueHd | Codec::Mlp) => 20.0,
        Some(Codec::Atrac1 | Codec::Atrac3p | Codec::Atrac9 | Codec::Qdm2) => 25.0,
        Some(Codec::Hca | Codec::Xma1 | Codec::Xma2 | Codec::Cook | Codec::Ralf) => 15.0,
        Some(Codec::Als | Codec::Sbc | Codec::Atrac3) => 30.0,
        // That of a lossless one: `Stream::share` knows better
        Some(Codec::Bonk) => bonk(32),
        Some(Codec::Shorten | Codec::Osq | Codec::WavArc | Codec::Qdmc | Codec::Dss) => 20.0,
        Some(Codec::Rka) => 62.0,
        Some(Codec::AptX | Codec::AptXHd) => 57.0,
        Some(Codec::Imc | Codec::Iac) => 12.0 * channels.max(1) as f32,
        Some(Codec::Sdx2 | Codec::Cbd2 | Codec::Snd1) => 4.0,
        Some(Codec::Qoa | Codec::Adpcm | Codec::Mace3 | Codec::Mace6 | Codec::G726 | Codec::G726Le) => 6.0,
        // Speech at 8 or 16 kHz takes 1 to 5 of the console, and this one 16.
        Some(Codec::G728) => 88.0,
        Some(Codec::Ra288 | Codec::G729 | Codec::Ilbc | Codec::Evrc | Codec::G7231) => 45.0,
        Some(Codec::Acm) => 12.0,
        Some(Codec::Ra144 | Codec::Gsm | Codec::GsmMs | Codec::TwinVq | Codec::Dfpwm) => 10.0,
        Some(Codec::Sipr | Codec::Qcelp | Codec::TrueSpeech | Codec::MsnSiren | Codec::G722 | Codec::Nellymoser) => {
            15.0
        }
        Some(Codec::AmrNb | Codec::AmrWb | Codec::Speex | Codec::WmaVoice | Codec::Render) | None => 40.0,
    };
    let speed = rate as f32 / 44_100.0;
    // more sides than two are decoded, but only two go on
    (decode * speed * channels.max(2) as f32 / 2.0 + 2.0 + 5.0 * speed).min(254.0) as u8
}

/// Bonk by the taps of its filter for each sample that comes out
fn bonk(taps: u32) -> f32 {
    23.0 + 0.78 * taps as f32
}
/// What an old one and a New one can do, which is three times as fast. A tenth is left for everything else.
const MOST: [u32; 2] = [90, 270];

impl Stream {
    /// The same where only the file itself can tell, not what the library keeps of it.
    pub fn work(&self) -> Option<u8> {
        // An archive or a misleading ending can hide the need for the fast clock.
        if self.new_only() {
            return Some(100);
        }
        self.share().map(|share| share.min(254) as u8)
    }
    fn share(&self) -> Option<u32> {
        let decode = match self.codec {
            Codec::Ape => match u16::from_le_bytes(self.extra.get(2..4)?.try_into().ok()?) {
                ..=1000 => 56.0,
                1001..=2000 => 67.0,
                2001..=3000 => 77.0,
                _ => 131.0,
            },
            // its own head begins at 12
            Codec::Bonk => {
                let h = self.extra.get(24..27)?;
                bonk(u16::from_le_bytes([h[0], h[1]]) as u32 / h[2].max(1) as u32)
            }
            // The bytes of WavPack must be unpacked first: 78 for DSD64, and 373 where it is packed strongly, which the reader
            // has looked up in four places (wavpack.rs).
            Codec::DsdMsbf if self.extra.starts_with(b"wvpk") => {
                let unpack = 78.0 + 295.0 * *self.extra.get(6)? as f32 / 4.0;
                let sides = self.channels.min(2) as f32 / 2.0;
                let bits = work(Some(self.codec), self.rate, self.channels, 0) as f32;
                return Some((unpack * self.rate as f32 / 352_800.0 * sides + bits) as u32);
            }
            _ => return None,
        };
        let speed = self.rate as f32 / 44_100.0;
        Some((decode * speed * self.channels.min(2) as f32 / 2.0 + 2.0 + 5.0 * speed) as u32)
    }
    /// A program can arrive with a wrong ending or inside a packed file.
    /// Decide on the actual stream before asking the decoder to allocate its state.
    pub fn new_only(&self) -> bool {
        self.codec == Codec::Render && self.whole.as_ref().is_some_and(|w| w.kind == crate::render::USF)
    }
    /// Would the sound of it only stutter? Said of files that cannot be played better by waiting: the strongest APE is worth a
    /// second of silence now and then (codec/README.md), Bonk with long filters and DSD in WavPack are not.
    pub fn too_heavy(&self, new: bool) -> bool {
        !new && self.new_only()
            || matches!(self.codec, Codec::Bonk | Codec::DsdMsbf)
                && self.share().is_some_and(|share| share > MOST[new as usize])
    }
}

#[test]
fn bonk_by_its_filter() {
    let mut s = crate::second::stream(Codec::Bonk, 44_100, 2, 16, None, 2048, 4096).unwrap();
    assert!(s.work().is_none() && !s.too_heavy(false), "nothing known");
    // counted: 55, 80, 426 of an old one
    for (taps, less, share, old, new) in [
        (32u16, 1u8, 54, false, false),
        (128, 2, 79, false, false),
        (128, 1, 129, true, false),
        (512, 1, 254, true, true),
    ] {
        s.extra = [&[0; 24][..], &taps.to_le_bytes(), &[less, 0, 8]].concat();
        assert_eq!((s.work(), s.too_heavy(false), s.too_heavy(true)), (Some(share), old, new), "{taps}/{less}");
    }
}

#[test]
fn dsd_in_wavpack_by_its_way() {
    let mut s = crate::second::stream(Codec::DsdMsbf, 352_800, 2, 1, None, 44_100, 92_296).unwrap();
    assert!(s.work().is_none() && !s.too_heavy(false), "in DSDIFF nothing is packed");
    for (rate, strong, share, old, new) in [
        (352_800, 0, 135, true, false),
        (352_800, 1, 208, true, false),
        (352_800, 4, 254, true, true),
        (705_600, 0, 243, true, false),
        (705_600, 1, 254, true, true),
    ] {
        s.rate = rate;
        s.extra = [&b"wvpk\x10\x04"[..], &[strong]].concat();
        assert_eq!((s.work(), s.too_heavy(false), s.too_heavy(true)), (Some(share), old, new), "{rate} {strong}");
    }
}

#[test]
fn ape_level_comes_from_the_file() {
    let mut s = crate::second::stream(Codec::Ape, 44_100, 2, 16, None, 1, 1).unwrap();
    for len in 0..4 {
        s.extra.resize(len, 0);
        assert_eq!(s.work(), None);
    }
    for (level, share) in [(1000u16, 63), (2000, 74), (3000, 84), (4000, 138)] {
        s.extra = [3990u16, level, 32].into_iter().flat_map(u16::to_le_bytes).collect();
        assert_eq!(s.work(), Some(share));
    }
    s.codec = Codec::Flac;
    assert_eq!(s.work(), None);
}

#[test]
fn what_an_old_one_cannot_do() {
    let of = |codec, rate, channels, kbps| work(Some(codec), rate, channels, kbps);
    for (codec, rate, channels, kbps, share) in [
        (Codec::Mp3, 44_100, 2, 320, 21),
        (Codec::Aac, 48_000, 2, 48, 46),
        (Codec::Flac, 192_000, 2, 6_000, 58),
        (Codec::WavPack, 44_100, 2, 900, 37),
        (Codec::Opus, 48_000, 2, 128, 31),
        (Codec::Alac, 192_000, 2, 7_000, 119),
        (Codec::DsdMsbf, 705_600, 2, 11_289, 87),
    ] {
        assert!(of(codec, rate, channels, kbps).abs_diff(share) < 3, "{codec:?} {}", of(codec, rate, channels, kbps));
    }
}
