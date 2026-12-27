// SPDX-License-Identifier: MIT
//! Mono WAV. One independent predictor per IMA block.
use super::*;
use ft_base::{Rd, Wr};
const STEP: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107,
    118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963,
    1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894,
    6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794,
    32767,
];
#[derive(Default)]
pub(crate) struct Ima {
    pub(crate) value: i32,
    pub(crate) index: usize,
}
impl Ima {
    pub(crate) fn apply(&mut self, c: u8) -> i16 {
        let s = STEP[self.index];
        let mut delta = s >> 3;
        for i in 0..3 {
            if c & (4 >> i) != 0 {
                delta += s >> i
            }
        }
        self.value = (self.value + if c & 8 != 0 { -delta } else { delta }).clamp(-32768, 32767);
        self.index = (self.index as i32 + [-1, -1, -1, -1, 2, 4, 6, 8][(c & 7) as usize]).clamp(0, 88) as usize;
        self.value as i16
    }
    fn code(&mut self, sample: i16) -> u8 {
        let delta = sample as i32 - self.value;
        let mut c = if delta < 0 { 8 } else { 0 };
        let mut left = delta.abs();
        for i in 0..3 {
            let step = STEP[self.index] >> i;
            if left >= step {
                c |= 4 >> i;
                left -= step
            }
        }
        self.apply(c);
        c
    }
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Format {
    Pcm,
    Ima,
}
#[derive(Debug)]
pub struct Wav<'a> {
    pub rate: u32,
    pub format: Format,
    pub frames: usize,
    data: &'a [u8],
    block: usize,
    per: usize,
}
/// Location of the samples in a file. Only the chunks up to the data are needed in memory.
#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub rate: u32,
    pub format: Format,
    pub frames: usize,
    pub start: usize,
    pub bytes: usize,
    pub block: usize,
    pub per: usize,
}
impl Layout {
    pub fn read(b: &[u8], length: u64) -> Res<Self> {
        if length > 256 << 20 || b.len() as u64 > length {
            return Err(Error::TooBig);
        }
        let mut r = Rd::new(b);
        if r.take(4)? != b"RIFF" {
            return Err(BAD);
        }
        r.skip(4)?;
        if r.take(4)? != b"WAVE" {
            return Err(BAD);
        }
        let mut fmt: Option<(u32, Format, usize, usize)> = None;
        let mut fact = 0;
        for _ in 0..1024 {
            let tag = r.take(4)?;
            let n = r.u32le()? as usize;
            if tag == b"data" {
                let (rate, format, block, per) = fmt.ok_or(BAD)?;
                let start = b.len() - r.left();
                let left = length as usize - start;
                let bytes = if n == 0 { left } else { left.min(n) };
                let tail = bytes % block;
                let mut frames = bytes / block * per;
                if format == Format::Ima {
                    if tail >= 4 {
                        frames += 1 + (tail - 4) / 4 * 8
                    }
                    if fact > 0 {
                        frames = frames.min(fact)
                    }
                }
                return Ok(Self { rate, format, frames, start, bytes, block, per });
            }
            let mut q = Rd::new(r.take(n)?);
            if tag == b"fmt " {
                let codec = q.u16le()?;
                if q.u16le()? != 1 {
                    return Err(BAD);
                }
                let rate = q.u32le()?;
                if !(4000..=48000).contains(&rate) {
                    return Err(BAD);
                }
                q.skip(4)?;
                let block = q.u16le()? as usize;
                fmt = Some(match (codec, q.u16le()?) {
                    (1, 16) if block == 2 => (rate, Format::Pcm, block, 1usize),
                    (17, 4) if (8..=2048).contains(&block) && block.is_multiple_of(4) => {
                        (rate, Format::Ima, block, block * 2 - 7)
                    }
                    _ => return Err(BAD),
                })
            } else if tag == b"fact" && n >= 4 {
                fact = q.u32le()? as usize
            }
            r.skip(n & 1)?;
        }
        Err(BAD)
    }
    /// Decode from whole blocks starting at or before the desired frame.
    pub fn samples(&self, data: &[u8], skip: usize, out: &mut [i16]) -> usize {
        if self.block == 0
            || self.per == 0
            || self.per
                != match self.format {
                    Format::Pcm if self.block == 2 => 1,
                    Format::Ima if (8..=2048).contains(&self.block) && self.block.is_multiple_of(4) => {
                        self.block * 2 - 7
                    }
                    _ => return 0,
                }
            || data.len() > 256 << 20
        {
            return 0;
        }
        let frames = data.len() / self.block * self.per
            + if self.format == Format::Ima && data.len() % self.block >= 4 {
                1 + (data.len() % self.block - 4) / 4 * 8
            } else {
                0
            };
        Wav { rate: self.rate, format: self.format, frames, data, block: self.block, per: self.per }.samples(skip, out)
    }
}
impl<'a> Wav<'a> {
    pub fn read(b: &'a [u8]) -> Res<Self> {
        let Layout { rate, format, frames, start, bytes, block, per } = Layout::read(b, b.len() as u64)?;
        Ok(Self { rate, format, frames, data: &b[start..start + bytes], block, per })
    }
    /// Return the number of frames filled, including a partial last block.
    pub fn samples(&self, at: usize, out: &mut [i16]) -> usize {
        let len = out.len().min(self.frames.saturating_sub(at));
        if len == 0 {
            return 0;
        }
        if self.format == Format::Pcm {
            for (v, pair) in out[..len].iter_mut().zip(self.data[at * 2..].as_chunks::<2>().0) {
                *v = i16::from_le_bytes(*pair)
            }
            return len;
        }
        let mut skip = at % self.per;
        let mut i = 0;
        for block in self.data[at / self.per * self.block..].chunks(self.block) {
            if block.len() < 4 {
                break;
            }
            let mut state =
                Ima { value: i16::from_le_bytes([block[0], block[1]]) as i32, index: block[2].min(88) as usize };
            for j in 0..=8 * ((block.len() - 4) / 4) {
                let sample = if j == 0 {
                    state.value as i16
                } else {
                    let k = j - 1;
                    state.apply(block[4 + k / 2] >> ((k & 1) * 4) & 15)
                };
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                out[i] = sample;
                i += 1;
                if i == len {
                    return i;
                }
            }
        }
        i
    }
}
pub fn header(rate: u32, format: Format, frames: usize) -> Res<Vec<u8>> {
    if !(4000..=48000).contains(&rate) || frames > 120_000_000 {
        return Err(BAD);
    }
    let pcm = format == Format::Pcm;
    let size = if pcm { frames * 2 } else { frames.div_ceil(505) * 256 } as u32;
    let mut w = Wr::new();
    w.bytes(b"RIFF")
        .u32(size + 504)
        .bytes(b"WAVEfmt ")
        .u32(if pcm { 16 } else { 20 })
        .u16(if pcm { 1 } else { 17 })
        .u16(1)
        .u32(rate);
    if pcm {
        w.u32(rate * 2).u16(2).u16(16);
    } else {
        w.u32(rate * 256 / 505).u16(256).u16(4).u16(2).u16(505).bytes(b"fact").u32(4).u32(frames as u32);
    }
    let pad = 496 - w.data.len();
    w.bytes(b"JUNK").u32(pad as u32);
    w.data.resize(504, 0);
    w.bytes(b"data").u32(size);
    Ok(w.data)
}
pub fn write(rate: u32, format: Format, samples: &[i16], mut put: impl FnMut(&[u8]) -> Res<()>) -> Res<()> {
    put(&header(rate, format, samples.len())?)?;
    let mut buf = array(8192, 0)?;
    let mut state = Ima::default();
    if format == Format::Pcm {
        for part in samples.chunks(4096) {
            for (s, out) in part.iter().zip(buf.as_chunks_mut::<2>().0) {
                *out = s.to_le_bytes()
            }
            put(&buf[..2 * part.len()])?
        }
    } else {
        for part in samples.chunks(32 * 505) {
            for (frames, block) in part.chunks(505).zip(buf.as_chunks_mut::<256>().0) {
                state.value = frames[0] as i32;
                block[..2].copy_from_slice(&frames[0].to_le_bytes());
                block[2] = state.index as u8;
                let mut it = frames[1..].iter().copied().chain(core::iter::repeat(0));
                for pair in &mut block[4..] {
                    *pair = state.code(it.next().unwrap_or_default()) | state.code(it.next().unwrap_or_default()) << 4
                }
            }
            put(&buf[..part.len().div_ceil(505) * 256])?
        }
    }
    Ok(())
}

#[cfg(test)]
mod stream {
    use super::*;
    #[test]
    fn header_and_one_block_are_enough() {
        for format in [Format::Ima, Format::Pcm] {
            let mut bytes = Vec::new();
            write(16000, format, &[777; 1234], |b| {
                bytes.extend_from_slice(b);
                Ok(())
            })
            .unwrap();
            let layout = Layout::read(&bytes[..512], bytes.len() as u64).unwrap();
            assert_eq!(layout.frames, 1234);
            let mut out = [0; 7];
            let at = layout.start + 505 / layout.per * layout.block;
            assert_eq!(layout.samples(&bytes[at..at + 14], 0, &mut out), 7);
            assert_eq!(out[0], 777);
        }
    }
}
