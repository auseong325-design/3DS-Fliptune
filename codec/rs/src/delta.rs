// SPDX-License-Identifier: GPL-3.0-only
//! Short codes of early CD games. The 3DO keeps two sums. Westwood restarts each block.
use super::*;

pub(super) fn open(s: &Stream) -> Res<Box<dyn Decoder>> {
    if !(1..=2).contains(&s.channels) || (s.codec == Codec::Snd1 && s.channels != 1) || s.rate == 0 {
        return Err(Error::Bad("delta sound"));
    }
    Ok(Box::new(Delta { last: [0; 2], channels: s.channels as usize, codec: s.codec, rate: s.rate }))
}

struct Delta {
    last: [i32; 2],
    channels: usize,
    codec: Codec,
    rate: u32,
}
impl Decoder for Delta {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn flush(&mut self) {
        self.last = [0; 2];
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        if self.codec == Codec::Snd1 {
            return snd1(packet, out);
        }
        let n = packet.len() / self.channels;
        if n == 0 || n * self.channels != packet.len() || n > out.len() {
            return Err(Error::Short);
        }
        for (frame, pair) in packet.chunks_exact(self.channels).zip(out) {
            for (sum, &code) in self.last.iter_mut().zip(frame) {
                let x = code as i8 as i32;
                let d = if self.codec == Codec::Sdx2 { 2 * x * x.abs() } else { x * x * x / 64 };
                *sum = (d + if x & 1 == 0 { 0 } else { *sum }).clamp(-32768, 32767);
            }
            *pair = [self.last[0] << 16, self.last[self.channels - 1] << 16];
        }
        Ok(n)
    }
}

fn snd1(packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
    let &[a, b, c, d, ref data @ ..] = packet else { return Err(Error::Short) };
    let n = u16::from_le_bytes([a, b]) as usize;
    if n == 0 || data.len() != u16::from_le_bytes([c, d]) as usize {
        return Err(Error::Bad("SND1 block"));
    }
    let out = out.get_mut(..n).ok_or(Error::Short)?;
    let sample = |v: u8| [((v as i32) - 128) << 24; 2];
    if n == data.len() {
        for (o, &v) in out.iter_mut().zip(data) {
            *o = sample(v);
        }
        return Ok(n);
    }
    let mut x = 128u8;
    let mut input = data.iter().copied();
    let mut dst = out.iter_mut();
    while let Some(op) = input.next() {
        let count = 1 + (op & 63) as usize;
        let mut push = |v| {
            *dst.next().ok_or(Error::Short)? = sample(v);
            Ok::<_, Error>(())
        };
        match op {
            0..=127 => {
                let bits = if op < 64 { 2 } else { 4 };
                for _ in 0..count {
                    let mut v = input.next().ok_or(Error::Short)?;
                    for _ in 0..8 / bits {
                        let step = if bits == 2 {
                            (v & 3) as i8 - 2
                        } else {
                            [-9, -8, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 8][(v & 15) as usize]
                        };
                        x = x.saturating_add_signed(step);
                        push(x)?;
                        v >>= bits;
                    }
                }
            }
            128..=159 => {
                for _ in 0..count {
                    x = input.next().ok_or(Error::Short)?;
                    push(x)?;
                }
            }
            160..=191 => {
                x = x.saturating_add_signed((op << 3) as i8 >> 3);
                push(x)?;
            }
            _ => {
                for _ in 0..count {
                    push(x)?;
                }
            }
        }
    }
    if dst.len() != 0 {
        return Err(Error::Short);
    }
    Ok(n)
}

#[test]
fn each_command_and_boundary() {
    let mut out = [[0; 2]; 12];
    let p = [12, 0, 8, 0, 0, 0xe4, 64, 0xf0, 128, 254, 0xa5, 0xc3];
    assert_eq!(snd1(&p, &mut out), Ok(12));
    assert_eq!(out.map(|x| (x[0] >> 24) + 128), [126, 125, 125, 126, 117, 125, 254, 255, 255, 255, 255, 255]);
    for i in 0..p.len() {
        assert!(snd1(&p[..i], &mut out).is_err());
    }
    for i in 0..out.len() {
        assert!(snd1(&p, &mut out[..i]).is_err());
    }
    for codec in [Codec::Sdx2, Codec::Cbd2] {
        let mut d = Delta { last: [0; 2], channels: 2, rate: 22050, codec };
        d.decode(&[126, 128, 127, 129], &mut out).unwrap();
        assert_eq!(out[1], [32767 << 16, i32::MIN]);
        d.flush();
        d.decode(&[1, 255], &mut out).unwrap();
        assert_eq!(out[0], if codec == Codec::Sdx2 { [2 << 16, -2 << 16] } else { [0; 2] });
    }
}
