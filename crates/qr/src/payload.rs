// SPDX-License-Identifier: MIT
use super::{forget, wipe, Read, Res, BAD};
use alloc::vec;
use core::fmt::Write;
use ft_text::{charset, Charset};
struct Stream<'a>(&'a [u8], usize);
impl Stream<'_> {
    fn get(&mut self, width: usize) -> Res<usize> {
        let mut v = 0;
        for _ in 0..width {
            v = v * 2 + ((self.0.get(self.1 / 8).ok_or(BAD)? >> (7 - self.1 % 8)) & 1) as usize;
            self.1 += 1
        }
        Ok(v)
    }
    fn eci(&mut self) -> Res<Charset> {
        let tag = self.get(8)?;
        let id = match tag {
            0..128 => tag,
            128..192 => (tag & 63) * 256 + self.get(8)?,
            192..224 => (tag & 31) * 65536 + self.get(16)?,
            _ => return Err(BAD),
        };
        use Charset::*;
        Ok(match id {
            1 | 3 | 23 | 27 => Cp1252,
            20 => Cp932,
            21 => Cp1250,
            22 => Cp1251,
            24 => Cp1256,
            25 => Utf16Be,
            26 => Utf8,
            28 => Big5,
            29 => Gbk,
            30 => Cp949,
            _ => return Err(ft_base::Error::Unsupported("QR ECI")),
        })
    }
}
pub(super) fn parse(data: &[u8], version: usize, level: usize) -> Res<Read> {
    let group = usize::from(version >= 10) + usize::from(version >= 27);
    let mut bits = Stream(data, 0);
    let mut r = Read { version, level, text: Default::default(), part: None, binary: false };
    r.text.reserve(3 * data.len());
    let mut encoding = None;
    let mut fnc = false;
    while bits.1 + 4 <= data.len() * 8 {
        let mode = bits.get(4)?;
        match mode {
            0 => break,
            1 => {
                let mut n = bits.get(10 + 2 * group)?;
                while n > 0 {
                    let k = n.min(3);
                    let v = bits.get([0, 4, 7, 10][k])?;
                    if v >= [1, 10, 100, 1000][k] {
                        return Err(BAD);
                    }
                    for m in (0..k).rev() {
                        r.text.push((b'0' + (v / [1, 10, 100][m] % 10) as u8) as char)
                    }
                    n -= k
                }
            }
            2 => {
                let n = bits.get(9 + 2 * group)?;
                let mut second = 0;
                let mut percent = false;
                for j in 0..n {
                    let code = if j % 2 == 1 {
                        second
                    } else if j == n - 1 {
                        bits.get(6)?
                    } else {
                        let pair = bits.get(11)?;
                        second = pair % 45;
                        pair / 45
                    };
                    let c = *b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:".get(code).ok_or(BAD)? as char;
                    if percent {
                        percent = false;
                        if c != '%' {
                            r.text.push('\u{1d}')
                        }
                    } else if fnc && c == '%' {
                        percent = true;
                        continue;
                    }
                    r.text.push(c)
                }
                if percent {
                    r.text.push('\u{1d}')
                }
            }
            3 if bits.1 == 4 => {
                let i = bits.get(4)? as u8;
                let n = bits.get(4)? as u8 + 1;
                if i >= n {
                    return Err(BAD);
                }
                r.part = Some((i, n, bits.get(8)? as u8))
            }
            4 | 8 => {
                let jp = mode == 8;
                let n = bits.get(if jp {
                    8 + group * 2
                } else if group == 0 {
                    8
                } else {
                    16
                })?;
                if bits.1 + n * if jp { 13 } else { 8 } > data.len() * 8 {
                    return Err(BAD);
                }
                let mut raw = vec![0; n * if jp { 2 } else { 1 }];
                if jp {
                    for pair in raw.as_chunks_mut::<2>().0 {
                        let x = bits.get(13)?;
                        let sj = x / 192 * 256 + x % 192;
                        pair.copy_from_slice(&((sj + if sj < 0x1f00 { 0x8140 } else { 0xc140 }) as u16).to_be_bytes())
                    }
                } else {
                    for byte in &mut raw {
                        *byte = bits.get(8)? as u8
                    }
                }
                let cs = if jp { Some(Charset::Cp932) } else { encoding };
                if !matches!(cs, Some(Charset::Utf16Be))
                    && raw.iter().any(|&c| c < 32 && !matches!(c, 9 | 10 | 13 | 29))
                {
                    r.binary = true;
                    for b in &raw {
                        let _ = write!(r.text, "{b:02X}");
                    }
                } else if let (None | Some(Charset::Utf8), Ok(s)) = (cs, core::str::from_utf8(&raw)) {
                    r.text.push_str(s)
                } else {
                    let mut letters = charset::decode(&raw, cs.unwrap_or_else(|| charset::guess(&raw)));
                    r.text.push_str(&letters);
                    forget(&mut letters)
                }
                wipe(&mut raw)
            }
            5 | 9 => {
                fnc = true;
                if mode == 9 {
                    bits.get(8)?;
                }
            }
            7 => encoding = Some(bits.eci()?),
            _ => return Err(BAD),
        }
    }
    if r.text.is_empty() {
        Err(BAD)
    } else {
        Ok(r)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;
    fn bits(items: &[(usize, usize)]) -> Vec<u8> {
        let mut stream = Vec::new();
        let mut i = 0;
        for &(w, n) in items {
            for b in (0..w).rev() {
                if i % 8 == 0 {
                    stream.push(0)
                }
                stream[i / 8] |= (((n >> b) & 1) as u8) << (7 - i % 8);
                i += 1
            }
        }
        stream.push(0);
        stream
    }
    #[test]
    fn segments() {
        let stream = bits(&[
            (4, 3),
            (4, 0),
            (4, 1),
            (8, 38),
            (4, 1),
            (10, 5),
            (10, 7),
            (7, 20),
            (4, 2),
            (9, 2),
            (11, 45 * 10 + 11),
            (4, 4),
            (8, 2),
            (16, 0x4869),
        ]);
        let r = parse(&stream, 1, 0).unwrap();
        assert_eq!(r.part, Some((0, 2, 38)));
        assert_eq!(r.text, "00720ABHi");
        let stream = bits(&[(4, 8), (12, 1), (13, 0xc0 + 0x60)]);
        assert_eq!(parse(&stream, 27, 2).unwrap().text, "あ");
        for (eci, word, expected) in [(20, 0x82a0, "あ"), (30, 0xb0a1, "가"), (25, 0xac00, "가"), (26, 0xc3a9, "é")]
        {
            let stream = bits(&[(4, 7), (8, eci), (4, 4), (16, 2), (16, word)]);
            assert_eq!(parse(&stream, 10, 0).unwrap().text, expected);
            assert!(parse(&stream[..4], 10, 0).is_err())
        }
        assert!(parse(&bits(&[(4, 4), (16, 0xffff)]), 40, 0).is_err())
    }
}
