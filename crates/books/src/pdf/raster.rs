// SPDX-License-Identifier: MIT
//! Expand one row at a time. Packed TIFF differences are between samples,
//! PNG differences between bytes, even when several samples share a byte.
use super::*;
use ft_image::{Deflate, Picture};

pub(super) fn buffer<T: Copy>(n: usize, v: T) -> Res<Vec<T>> {
    let mut data = Vec::new();
    reserve(&mut data, n)?;
    data.resize(n, v);
    Ok(data)
}

fn sample(b: &[u8], i: usize, bits: usize) -> u8 {
    let at = i * bits;
    (b[at / 8] >> (8 - bits - at % 8)) & (255 >> (8 - bits))
}

fn predict(row: &mut [u8], prev: &[u8], step: usize, mode: u8) -> Res<()> {
    for i in 0..row.len() {
        let a = if i >= step { row[i - step] } else { 0 };
        let b = prev[i];
        row[i] = row[i].wrapping_add(match mode {
            0 => return Ok(()),
            1 => a,
            2 => b,
            3 => ((a as u16 + b as u16) / 2) as u8,
            4 => {
                let c = if i >= step { prev[i - step] } else { 0 };
                let p = a as i32 + b as i32 - c as i32;
                let [x, y, z] = [a, b, c].map(|v| p.abs_diff(v as i32));
                if x <= y && x <= z {
                    a
                } else if y <= z {
                    b
                } else {
                    c
                }
            }
            _ => return Err(BAD),
        });
    }
    Ok(())
}
fn rgb([a, b, c, k]: [u8; 4], n: usize) -> [u8; 3] {
    match n {
        1 => [a; 3],
        4 => [a, b, c].map(|v| ((255 - v as u16) * (255 - k as u16) / 255) as u8),
        _ => [a, b, c],
    }
}
pub(super) fn components(name: &[u8]) -> Res<usize> {
    match name {
        b"/DeviceGray" | b"/G" | b"/CalGray" => Ok(1),
        b"/DeviceRGB" | b"/RGB" | b"/CalRGB" => Ok(3),
        b"/DeviceCMYK" | b"/CMYK" => Ok(4),
        _ => Err(Error::Unsupported("PDF colour space")),
    }
}
pub(super) fn reversed(d: &[u8]) -> bool {
    let Some(mut s) = key(d, b"Decode").and_then(|s| s.strip_prefix(b"[")) else { return false };
    let v = |s: &[u8]| core::str::from_utf8(s).ok()?.parse::<f32>().ok();
    matches!((next(&mut s).and_then(v),next(&mut s).and_then(v)),(Some(a),Some(b)) if a>b)
}

struct Colour {
    n: usize,
    palette: Vec<[u8; 3]>,
    reverse: bool,
}
impl Pdf {
    async fn colour(&self, input: &mut Input<'_>, d: &[u8]) -> Res<Colour> {
        let mut colour = Colour { n: 1, palette: Vec::new(), reverse: reversed(d) };
        if val(d, b"ImageMask") == b"true" {
            return Ok(colour);
        }
        let mut s = key(d, b"ColorSpace").ok_or(BAD)?;
        let obj;
        if let Some(id) = refs(s).next() {
            obj = self.get(input, id).await?;
            s = &obj.d;
            if !skip(s).starts_with(b"[") && !skip(s).starts_with(b"/") {
                s = s.get(find(s, b"obj").ok_or(BAD)? + 3..).ok_or(BAD)?;
            }
        }
        s = skip(s);
        s = s.strip_prefix(b"[").unwrap_or(s);
        match next(&mut s).ok_or(BAD)? {
            b"/ICCBased" => {
                let o = self.get(input, refs(s).next().ok_or(BAD)?).await?;
                colour.n = num(&o.d, b"N").filter(|n| matches!(n, 1 | 3 | 4)).ok_or(BAD)?;
            }
            b"/Indexed" | b"/I" => {
                let n = components(next(&mut s).ok_or(BAD)?)?;
                let entries = int(next(&mut s).ok_or(BAD)?).filter(|n| *n < 256).ok_or(BAD)? + 1;
                s = skip(s);
                let data = if let Some(id) = refs(s).next() {
                    let o = self.get(input, id).await?;
                    stream(input, &o).await?
                } else if matches!(s.first(), Some(b'(' | b'<')) {
                    text::literal(&mut s)?
                } else {
                    return Err(BAD);
                };
                for part in data.get(..entries * n).ok_or(BAD)?.chunks_exact(n) {
                    let mut c = [0; 4];
                    c[..n].copy_from_slice(part);
                    push(&mut colour.palette, rgb(c, n), 256)?;
                }
            }
            name => colour.n = components(name)?,
        }
        Ok(colour)
    }

    pub(super) async fn raster(
        &self,
        input: &mut Input<'_>,
        o: &Obj,
        mut data: Option<Vec<u8>>,
        len: usize,
        flate: bool,
        target: [usize; 2],
    ) -> Res<Picture> {
        let [w, h] = page::dimensions(&o.d)?;
        let [tw, th] = target;
        let colour = self.colour(input, &o.d).await?;
        let n = colour.n;
        let bits = num(&o.d, b"BitsPerComponent").unwrap_or(1);
        let pred = num(&o.d, b"Predictor").unwrap_or(1);
        if !matches!(bits, 1 | 2 | 4 | 8) || !matches!(pred, 1 | 2 | 10..=15) {
            return Err(BAD);
        }
        let mask = 255u8 >> (8 - bits);
        let bytes = (w * n * bits).div_ceil(8);
        let tag = usize::from(pred >= 10);
        let mut buf = buffer(bytes + tag, 0u8)?;
        let mut prev = buffer(bytes, 0u8)?;
        let mut out = buffer(tw * th * 3, 0u8)?;
        let mut z = if flate { Some(Deflate::new(false)?) } else { None };
        let (mut pos, mut left) = (0, if data.is_some() { 0 } else { len });
        let mut sum = buffer(tw, [0u64; 3])?;
        let mut begin = 0;
        let mut dest = 0;
        let xends = (0..tw).map(|x| ((x + 1) * w) / tw).collect::<Vec<_>>();
        for y in 0..h {
            let mut done = 0;
            while done < buf.len() {
                if left != 0 && data.as_ref().is_none_or(|b| pos == b.len()) {
                    let chunk = left.min(32768);
                    data = Some(input.get(o.at + (len - left) as u64, chunk).await?);
                    left -= chunk;
                    pos = 0;
                }
                let b = &data.as_deref().ok_or(Error::Short)?[pos..];
                if let Some(z) = &mut z {
                    let (take, made, _) = z.decode(b, left == 0, &mut buf[done..])?;
                    if take + made == 0 {
                        return Err(Error::Short);
                    }
                    pos += take;
                    done += made;
                } else {
                    let take = b.len().min(buf.len() - done);
                    if take == 0 {
                        return Err(Error::Short);
                    }
                    buf[done..done + take].copy_from_slice(&b[..take]);
                    pos += take;
                    done += take;
                }
            }
            let mode = buf[0];
            let row = &mut buf[tag..];
            if tag != 0 {
                predict(row, &prev, (n * bits).div_ceil(8), mode)?;
                prev.copy_from_slice(row);
            }
            let mut last = [0u8; 4];
            let mut x = 0;
            for (acc, &end) in sum.iter_mut().zip(&xends) {
                while x < end {
                    let mut c = [0; 4];
                    for i in 0..n {
                        let mut v = sample(row, x * n + i, bits);
                        if pred == 2 {
                            v = v.wrapping_add(last[i]) & mask;
                            last[i] = v;
                        }
                        if colour.reverse {
                            v = mask - v;
                        }
                        c[i] = v;
                    }
                    let pixel = if colour.palette.is_empty() {
                        rgb(c.map(|v| v * (255 / mask)), n)
                    } else {
                        *colour.palette.get(c[0] as usize).ok_or(BAD)?
                    };
                    for j in 0..3 {
                        acc[j] += pixel[j] as u64;
                    }
                    x += 1;
                }
            }
            if y + 1 == (dest + 1) * h / th {
                let mut from = 0;
                for (i, acc) in sum.iter_mut().enumerate() {
                    let count = ((xends[i] - from) * (y + 1 - begin)) as u64;
                    from = xends[i];
                    let start = (dest * tw + i) * 3;
                    for j in 0..3 {
                        out[start + j] = ((acc[j] + count / 2) / count) as u8;
                    }
                    *acc = [0; 3];
                }
                dest += 1;
                begin = y + 1;
            }
            if y % ((16384 / w).max(1)) == 0 {
                pause().await;
            }
        }
        Ok(Picture { w: tw as u16, h: th as u16, rgb: out })
    }
}
