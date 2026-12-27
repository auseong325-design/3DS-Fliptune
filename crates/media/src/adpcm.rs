// SPDX-License-Identifier: MIT
//! Independent WAV blocks and QuickTime IMA4. Output is interleaved signed little-endian PCM.
use crate::second::*;
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ima {
    pub value: i32,
    pub index: i32,
}
impl Ima {
    pub fn step(&mut self, x: u8, split: bool) -> i16 {
        const STEPS: [i32; 89] = [
            7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88,
            97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658,
            724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660,
            4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635, 13899, 15289, 16818,
            18500, 20350, 22385, 24623, 27086, 29794, 32767,
        ];
        let step = STEPS[self.index.clamp(0, 88) as usize];
        let v = (x & 7) as i32;
        self.index = (self.index + [-1, -1, -1, -1, 2, 4, 6, 8][v as usize]).clamp(0, 88);
        let delta = if split {
            (step >> 3) + (v & 1) * (step >> 2) + ((v >> 1) & 1) * (step >> 1) + (v >> 2) * step
        } else {
            ((2 * v + 1) * step) >> 3
        };
        self.value = (self.value + if x & 8 != 0 { -delta } else { delta }).clamp(-32768, 32767);
        self.value as i16
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Mode {
    Wav,
    Ms,
    Qt,
}
impl Mode {
    pub fn frames(self, len: usize, ch: usize) -> Res<usize> {
        if !(1..=2).contains(&ch) || len > 65536 {
            return Err(Error::Bad("ADPCM block"));
        }
        match self {
            Self::Wav if len >= 4 * ch && len.is_multiple_of(4 * ch) => Ok(1 + 2 * (len / ch - 4)),
            Self::Ms if len >= 7 * ch => Ok(2 + 2 * (len - 7 * ch) / ch),
            Self::Qt if len == 34 * ch => Ok(64),
            _ => Err(Error::Bad("ADPCM alignment")),
        }
    }
    pub fn decode(self, b: &[u8], out: &mut [u8], ch: usize, h: &mut [Ima; 2]) -> Res<usize> {
        let n = self.frames(b.len(), ch)?;
        if out.len() < 2 * n * ch {
            return Err(Error::Short);
        }
        for c in 0..ch {
            let mut put = |j: usize, x: i16| {
                let k = 2 * (j * ch + c);
                out[k..k + 2].copy_from_slice(&x.to_le_bytes())
            };
            if self == Self::Ms {
                let (a, d) = *[(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)]
                    .get(b[c] as usize)
                    .ok_or(Error::Bad("MS predictor"))?;
                let sample = |index: usize| {
                    let p = ch + 2 * (index * ch + c);
                    i16::from_le_bytes([b[p], b[p + 1]]) as i32
                };
                let (mut scale, mut x, mut y) = (sample(0), sample(1), sample(2));
                put(0, y as i16);
                put(1, x as i16);
                for j in 2..n {
                    let k = (j - 2) * ch + c;
                    let v = (b[7 * ch + k / 2] >> ((1 - k % 2) * 4)) & 15;
                    let next = ((a * x + d * y) / 256 + ((v << 4) as i8 >> 4) as i32 * scale).clamp(-32768, 32767);
                    let factor =
                        [230, 230, 230, 230, 307, 409, 512, 614, 768, 614, 512, 409, 307, 230, 230, 230][v as usize];
                    scale = ((scale * factor) >> 8).clamp(16, i32::MAX / 768);
                    y = x;
                    x = next;
                    put(j, x as i16)
                }
            } else {
                let qt = self == Self::Qt;
                let state = &mut h[c];
                if qt {
                    let v = i16::from_be_bytes([b[34 * c], b[34 * c + 1]]) as i32;
                    let (value, index) = (v & !127, v & 127);
                    if state.index != index || (state.value - value).abs() > 127 {
                        *state = Ima { index, value }
                    }
                } else {
                    let v = i16::from_le_bytes([b[4 * c], b[4 * c + 1]]);
                    put(0, v);
                    *state = Ima { value: v as i32, index: b[4 * c + 2] as i32 }
                }
                if state.index > 88 {
                    return Err(Error::Bad("IMA index"));
                }
                for j in 0..n - usize::from(!qt) {
                    let k = if qt { 34 * c + 2 + j / 2 } else { 4 * ch * (1 + j / 8) + 4 * c + (j / 2) % 4 };
                    put(j + usize::from(!qt), state.step(b[k] >> ((j % 2) * 4), qt))
                }
            }
        }
        Ok(n)
    }
}
#[test]
fn short() {
    assert!(Mode::Ms.frames(13, 2).is_err());
    assert!(Mode::Wav.frames(4, 2).is_err())
}
