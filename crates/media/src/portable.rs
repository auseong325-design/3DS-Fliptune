// SPDX-License-Identifier: MIT
//! Small audio transports without a separate decoder. Keep detection identical in scan and playback.
use crate::even;
use crate::second::*;

pub(super) enum Format {
    Dfpwm,
    Smaf,
}

pub(super) fn detect(path: &str, head: &[u8]) -> Option<Format> {
    let ext = path.rsplit_once('.').map_or("", |p| p.1);
    if ext.eq_ignore_ascii_case("dfpwm") {
        // A raw bit stream has no magic. Even apparently recognizable prefixes are samples.
        Some(Format::Dfpwm)
    } else if head.starts_with(b"MMMD") && ext.eq_ignore_ascii_case("mmf") {
        Some(Format::Smaf)
    } else {
        None
    }
}

impl Format {
    pub(super) fn track(self, s: File, _info: Option<&mut Info>) -> Res<Track> {
        match self {
            Self::Dfpwm => {
                let frames = s.len().checked_mul(8).ok_or(Error::TooBig)?;
                even::dfpwm().track(48_000, 1, &[(0, s.len())], 0, Some(frames))
            }
            Self::Smaf => smaf(s),
        }
    }
}

// A mono waveform holds two samples in one byte, stereo one frame. In a score each
// Awa may be an individual instrument. Never concatenate those as if they were a recording.
fn smaf(s: File) -> Res<Track> {
    let mut left = 512u32;
    let mut chunk = |s: File, at: u64, end: u64| -> Res<([u8; 4], u64)> {
        left = left.checked_sub(1).ok_or(Error::TooBig)?;
        if at + 8 > end {
            return Err(Error::Short);
        }
        let h = read::<8>(s, at)?;
        let next = at + 8 + u32::from_be_bytes(h[4..].try_into().unwrap()) as u64;
        if next > end {
            return Err(Error::Short);
        }
        Ok((h[..4].try_into().unwrap(), next))
    };
    let size = s.len();
    let (_, end) = chunk(s, 0, size)?;
    let mut at = 8;
    let mut wave = None;
    while at < end {
        if end - at == 2 {
            break;
        } // optional SMAF checksum
        let (id, next) = chunk(s, at, end)?;
        at += 8;
        match &id {
            b"CNTI" | b"OPDA" => {}
            [b'A', b'T', b'R', _] if wave.is_none() => {
                if next - at < 6 {
                    return Err(Error::Short);
                }
                let [format, seq, params, bits, _, _] = read::<6>(s, at)?;
                at += 6;
                if format != 0 || seq != 0 || params & 0x70 != 0x10 || bits != 0 {
                    return Err(Error::Unsupported("SMAF audio encoding"));
                }
                let rate = *[4000, 8000, 11025, 22050, 44100]
                    .get((params & 15) as usize)
                    .ok_or(Error::Unsupported("SMAF sample rate"))?;
                let ch = 1 + (params >> 7) as u32;
                while at < next {
                    let (key, tail) = chunk(s, at, next)?;
                    at += 8;
                    match &key {
                        b"Atsq" | b"AspI" => {}
                        [b'A', b'w', b'a', _] if wave.is_none() => {
                            wave = Some((rate, ch, at, tail - at));
                        }
                        _ => return Err(Error::Unsupported("SMAF audio sequence")),
                    }
                    at = tail;
                }
            }
            _ => return Err(Error::Unsupported("SMAF score")),
        }
        at = next;
    }
    let (rate, ch, start, bytes) = wave.ok_or(Error::Bad("SMAF waveform"))?;
    let per = 2 / ch;
    even::Kind::stream(2, 4, 1, per).track(rate, ch, &[(start, bytes)], 0, Some(bytes * per as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{sync::Arc, vec};

    #[test]
    fn raw_is_literal_and_streamed() {
        let mut b = vec![0x55; 6000];
        b[..4].copy_from_slice(b"RIFF");
        let info = crate::probe(&mut &b[..], "x.DFPWM").unwrap();
        assert_eq!((info.codec, info.rate, info.channels, info.ms), (Some(Codec::Dfpwm), 48_000, 1, 1000));
        let mut d = crate::open(Box::new(Arc::new(b.clone())), "x.dfpwm").unwrap();
        let mut block = [0; 128];
        let mut seen = 0;
        while let Some(p) = d.next(&mut block).unwrap() {
            assert_eq!(p.at, (8 * seen) as u64);
            assert_eq!(&block[..p.len], &b[seen..seen + p.len]);
            seen += p.len;
        }
        assert_eq!(seen, b.len());
        assert_eq!(d.seek(22_001).unwrap(), 0);
        assert!(crate::probe(&mut &[][..], "x.dfpwm").is_err());
    }
    fn block(id: &[u8; 4], data: &[u8]) -> Vec<u8> {
        [&id[..], &(data.len() as u32).to_be_bytes(), data].concat()
    }
    #[test]
    fn only_a_single_recording_is_a_track() {
        for (params, channels, ms) in [(0x11, 1, 1000), (0x91, 2, 500)] {
            let mut sound = vec![0, 0, params, 0, 2, 2];
            let wave = block(b"Awa\x01", &vec![0x88; 4000]);
            sound.extend_from_slice(&wave);
            let file = block(b"MMMD", &block(b"ATR\0", &sound));
            let mut input = &file[..];
            let info = crate::probe(&mut input, "x.MMF").unwrap();
            assert_eq!((info.codec, info.rate, info.channels, info.ms), (Some(Codec::Adpcm), 8000, channels, ms));
            for n in 0..36 {
                assert!(crate::probe(&mut &file[..n], "x.mmf").is_err());
            }
            sound.extend_from_slice(&wave);
            for kind in [b"ATR\0", b"MTR\0"] {
                let bad = block(b"MMMD", &block(kind, &sound));
                assert!(crate::probe(&mut &bad[..], "x.mmf").is_err());
            }
        }
    }
}
