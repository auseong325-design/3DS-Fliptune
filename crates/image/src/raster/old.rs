// SPDX-License-Identifier: MIT
//! Planar computer graphics, scanners and scientific images. The feed owns only the next row.
use super::*;

#[derive(Clone, Copy)]
pub(crate) enum Old {
    Amiga { planes: usize, mask: u8, transparent: u16, runs: bool, mode: u32, map: u64, colors: usize },
    Mac,
    Pict { planes: usize, packed: bool },
    Xwd { bits: usize, little: bool, masks: [u32; 3], stride: usize },
    Pfm { channels: usize, little: bool, scale: f32 },
    Hdr { mirror: bool, flip: bool },
    Fits { bits: i32, channels: usize },
    Dpx { bits: usize, planes: usize, little: bool, pad: usize },
    Pcd,
}
const UNSUP: Error = Error::Unsupported("raster");
fn kind(w: u32, h: u32, f: Old, at: u64) -> Head {
    of(w, h, Form::Old(f), at)
}

pub(super) fn probe<S: Source>(i: &mut Input<S>, m: [u8; 8]) -> Res<Head> {
    i.seek(0)?;
    match &m {
        [b'F', b'O', b'R', b'M', ..] => amiga(i),
        [0xab, b'K', b'T', b'X', b' ', b'1', b'1', 0xbb] => ktx(i),
        [b'P', b'F' | b'f', b'\n' | b'\r' | b' ', ..] => pfm(i, m[1] == b'F'),
        b"#?RADIAN" | [b'#', b'?', b'R', b'G', b'B', b'E', ..] => radiance(i),
        b"SIMPLE  " => fits(i),
        [b'S', b'D', b'P', b'X', ..] | [b'X', b'P', b'D', b'S', ..] => dpx(i, m[0] == b'X'),
        [_, _, _, _, 0, 0, 0, 7] | [_, _, _, _, 7, 0, 0, 0] => xwd(i, m[4] == 7),
        _ => {
            if i.src.len() >= 0x2000 + 192 * 128 * 3 / 2 {
                i.seek(2048)?;
                if i.word()? == 0x5043445f && i.be()? == 0x4950 {
                    return Ok(kind(192, 128, Old::Pcd, 8192));
                }
            }
            if let Ok(h) = pict(i, 512).or_else(|_| pict(i, 0)) {
                return Ok(h);
            }
            let header = if m[0] == 0 && m[1] > 0 && m[1] <= 63 {
                i.seek(65)?;
                if i.word()? == 0x504e5447 {
                    128
                } else {
                    0
                }
            } else {
                0
            };
            i.seek(header)?;
            if i.word()? <= 3 && i.src.len() >= header + 512 + 720 * 2 {
                i.seek(header + 304)?;
                let mut blank = true;
                for _ in 0..52 {
                    blank &= i.word()? == 0
                }
                if blank {
                    // MacPaint has no magic. Demand at least one complete scanline after the padding.
                    let mut left = 72usize;
                    for _ in 0..128 {
                        let c = i.byte()? as i8;
                        if c == -128 {
                            continue;
                        }
                        let run = c.unsigned_abs() as usize + 1;
                        left = left.checked_sub(run).ok_or(BAD)?;
                        i.skip(if c < 0 { 1 } else { run })?;
                        if left == 0 {
                            return Ok(kind(576, 720, Old::Mac, header + 512));
                        }
                    }
                }
            }
            Err(BAD)
        }
    }
}
fn amiga<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.skip(4)?;
    let end = i.word()? as u64 + 8;
    if i.word()? != 0x494c424d || end > i.src.len() {
        return Err(BAD);
    }
    let (mut w, mut h, mut planes, mut mask, mut transparent, mut runs) = (0, 0, 0, 0, 0, false);
    let (mut mode, mut map, mut colors) = (0, 0, 0);
    for _ in 0..256 {
        let (key, n) = (i.word()?, i.word()? as u64);
        let next = i.at() + n + (n & 1);
        if next > end {
            return Err(BAD);
        }
        match &key.to_be_bytes() {
            b"BMHD" if n >= 20 => {
                (w, h) = (i.be()? as u32, i.be()? as u32);
                i.skip(4)?;
                planes = i.byte()? as usize;
                mask = i.byte()?;
                let comp = i.byte()?;
                if !matches!(planes, 1..=8 | 24) || mask > 2 || comp > 1 {
                    return Err(UNSUP);
                }
                runs = comp == 1;
                i.skip(1)?;
                transparent = i.be()?;
            }
            b"CMAP" => {
                map = i.at();
                colors = (n / 3).min(256) as usize
            }
            b"CAMG" if n >= 4 => mode = i.word()?,
            b"BODY" if planes != 0 => {
                if mode & 0x800 != 0 && !matches!(planes, 6 | 8) {
                    return Err(UNSUP);
                }
                return Ok(kind(w, h, Old::Amiga { planes, mask, transparent, runs, mode, map, colors }, i.at()));
            }
            _ => (),
        }
        i.seek(next)?;
    }
    Err(BAD)
}
fn pict<S: Source>(i: &mut Input<S>, base: u64) -> Res<Head> {
    i.seek(base + 10)?;
    if i.word()? != 0x001102ff {
        return Err(BAD);
    }
    for _ in 0..128 {
        match i.be()? {
            0 => (),
            0x0c00 => i.skip(24)?,
            0x0001 => {
                let n = i.be()? as usize;
                i.skip(n.checked_sub(2).ok_or(BAD)?)?
            }
            0x001e => (),
            0x00a0 => i.skip(2)?,
            0x00a1 => {
                i.skip(2)?;
                let n = i.be()? as usize;
                i.skip(n.next_multiple_of(2))?
            }
            0x009a => {
                i.skip(4)?;
                let stride = i.be()? & 0x3fff;
                let (y, x) = (i.be()?, i.be()?);
                let h = i.be()?.checked_sub(y).ok_or(BAD)?;
                let w = i.be()?.checked_sub(x).ok_or(BAD)?;
                i.skip(2)?;
                let pack = i.be()?;
                i.skip(12)?;
                if i.be()? != 16 || i.be()? != 32 {
                    return Err(UNSUP);
                }
                let planes = i.be()? as usize;
                if i.be()? != 8 || !matches!(planes, 3 | 4) || !matches!(pack, 1 | 4) || stride as u32 != 4 * w as u32 {
                    return Err(UNSUP);
                }
                i.skip(12 + 18)?;
                return Ok(kind(w as u32, h as u32, Old::Pict { planes, packed: pack == 4 && stride >= 8 }, i.at()));
            }
            _ => return Err(UNSUP),
        }
    }
    Err(BAD)
}
fn ktx<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(8)?;
    if i.word()? != 0x0d0a1a0a || i.word()? != 0x01020304 {
        return Err(UNSUP);
    }
    let (ty, sz, fmt, internal) = (le32(i)?, le32(i)?, le32(i)?, le32(i)?);
    i.skip(4)?;
    let (w, h) = (le32(i)?, le32(i)?);
    if le32(i)? != 0 || le32(i)? != 0 || le32(i)? != 1 {
        return Err(UNSUP);
    }
    i.skip(4)?;
    let skip = le32(i)? as u64;
    let d = match (ty, sz, fmt, internal) {
        (0, 1, 0, 0x83f0 | 0x83f1 | 0x8c4c | 0x8c4d) => Dds::Blocks(1),
        (0, 1, 0, 0x83f2 | 0x8c4e) => Dds::Blocks(2),
        (0, 1, 0, 0x83f3 | 0x8c4f) => Dds::Blocks(3),
        (0, 1, 0, 0x8dbb) => Dds::Blocks(4),
        (0, 1, 0, 0x8dbd) => Dds::Blocks(5),
        (0x1401, 1, 0x1908, _) => rgba([255, 65280, 0xff0000, 0xff000000]),
        (0x1401, 1, 0x80e1, _) => rgba([0xff0000, 65280, 255, 0xff000000]),
        _ => return Err(UNSUP),
    };
    Ok(of(w, h, Form::Dds(d), 68 + skip))
}
fn word<S: Source>(i: &mut Input<S>, little: bool) -> Res<u32> {
    if little {
        le32(i)
    } else {
        i.word()
    }
}
fn xwd<S: Source>(i: &mut Input<S>, little: bool) -> Res<Head> {
    let mut fields = [0; 25];
    for f in &mut fields {
        *f = word(i, little)?
    }
    let (w, h) = (fields[4], fields[5]);
    let (bits, stride) = (fields[11] as usize, fields[12] as usize);
    if fields[0] < 100
        || fields[2] != 2
        || fields[6] != 0
        || fields[7] > 1
        || !matches!(bits, 16 | 24 | 32)
        || !matches!(fields[13], 4 | 5)
        || w > 32768
        || stride < w as usize * (bits / 8)
        || stride > 131072
        || fields[19] > 65536
    {
        return Err(UNSUP);
    }
    let masks = [fields[14], fields[15], fields[16]];
    if masks.contains(&0) {
        return Err(BAD);
    }
    Ok(kind(w, h, Old::Xwd { bits, little: fields[7] == 0, masks, stride }, fields[0] as u64 + 12 * fields[19] as u64))
}
fn dpx<S: Source>(i: &mut Input<S>, little: bool) -> Res<Head> {
    let half = |i: &mut Input<S>| if little { le16(i) } else { i.be() };
    i.seek(4)?;
    let at = word(i, little)?;
    i.seek(768)?;
    if half(i)? != 0 || half(i)? != 1 {
        return Err(UNSUP);
    }
    let (w, h) = (word(i, little)?, word(i, little)?);
    if word(i, little)? != 0 {
        return Err(UNSUP);
    }
    i.skip(16)?;
    let planes = match i.byte()? {
        6 => 1,
        50 => 3,
        51 => 4,
        _ => return Err(UNSUP),
    };
    i.skip(2)?;
    let bits = i.byte()? as usize;
    let pack = half(i)?;
    if half(i)? != 0 || !matches!((bits, pack, planes), (8 | 16, 0, _) | (10, 1, 3)) {
        return Err(UNSUP);
    }
    let offset = word(i, little)?;
    let pad = match word(i, little)? {
        u32::MAX => 0,
        n if n <= 4096 => n as usize,
        _ => return Err(BAD),
    };
    Ok(kind(
        w,
        h,
        Old::Dpx { bits, planes, little, pad },
        if matches!(offset, 0 | u32::MAX) { at } else { offset } as u64,
    ))
}
fn line<S: Source>(i: &mut Input<S>, buf: &mut [u8]) -> Res<usize> {
    for (k, b) in buf.iter_mut().enumerate() {
        *b = i.byte()?;
        if *b == 10 {
            return Ok(k);
        }
    }
    Err(BAD)
}
fn pfm<S: Source>(i: &mut Input<S>, rgb: bool) -> Res<Head> {
    i.skip(2)?;
    let (w, h) = (number(|| i.byte())?, number(|| i.byte())?);
    let mut buf = [0; 48];
    let n = line(i, &mut buf)?;
    let scale = core::str::from_utf8(&buf[..n]).map_err(|_| BAD)?.trim().parse::<f32>().map_err(|_| BAD)?;
    if !scale.is_finite() || scale == 0.0 {
        return Err(BAD);
    }
    Ok(kind(w, h, Old::Pfm { channels: if rgb { 3 } else { 1 }, little: scale < 0., scale: scale.abs() }, i.at()))
}
fn radiance<S: Source>(i: &mut Input<S>) -> Res<Head> {
    let mut buf = [0; 256];
    for _ in 0..128 {
        let n = line(i, &mut buf)?;
        if buf[..n].is_empty() || buf[..n] == [13] {
            let n = line(i, &mut buf)?;
            let mut words = core::str::from_utf8(&buf[..n]).map_err(|_| BAD)?.split_ascii_whitespace();
            let mut next = || words.next().ok_or(BAD);
            let flip = match next()? {
                "-Y" => false,
                "+Y" => true,
                _ => return Err(UNSUP),
            };
            let h = next()?.parse().map_err(|_| BAD)?;
            let mirror = match next()? {
                "+X" => false,
                "-X" => true,
                _ => return Err(UNSUP),
            };
            let w = next()?.parse().map_err(|_| BAD)?;
            return Ok(kind(w, h, Old::Hdr { mirror, flip }, i.at()));
        }
    }
    Err(BAD)
}
fn fits<S: Source>(i: &mut Input<S>) -> Res<Head> {
    let mut card = [0; 80];
    let (mut bits, mut dim, mut w, mut h, mut channels) = (0, 0, 0, 0, 1);
    for _ in 0..1024 {
        for b in &mut card {
            *b = i.byte()?
        }
        let num = || core::str::from_utf8(&card[10..30]).map_err(|_| BAD)?.trim().parse::<i32>().map_err(|_| BAD);
        match &card[..8] {
            b"BITPIX  " => bits = num()?,
            b"NAXIS   " => dim = num()?,
            b"NAXIS1  " => w = num()?,
            b"NAXIS2  " => h = num()?,
            b"NAXIS3  " => channels = num()?,
            b"END     " => {
                if !matches!(bits, 8 | 16 | -32) || !matches!((dim, channels), (2, 1) | (3, 3)) || w <= 0 || h <= 0 {
                    return Err(UNSUP);
                }
                return Ok(kind(
                    w as u32,
                    h as u32,
                    Old::Fits { bits, channels: channels as usize },
                    i.at().next_multiple_of(2880),
                ));
            }
            _ => (),
        }
    }
    Err(BAD)
}
impl Old {
    pub(super) fn setup(
        self,
        r: &mut Raster,
        i: &mut File,
        s: &mut Scale,
        b: &mut Budget,
        starts: &mut [u64; 4],
        planes: &mut usize,
    ) -> Res<Option<usize>> {
        let (w, h) = (s.w, s.h);
        let stride = match self {
            Self::Amiga { planes, mask, runs, map, colors, .. } => {
                let bytes = 2 * w.div_ceil(16) * (planes + usize::from(mask == 1));
                r.raw = b.array(bytes, 0)?;
                r.pal = b.array(256, [0; 3])?;
                let at = i.at();
                i.seek(map)?;
                for c in &mut r.pal[..colors] {
                    *c = [i.byte()?, i.byte()?, i.byte()?]
                }
                if colors == 0 && planes == 1 {
                    r.pal[1] = [255; 3]
                }
                i.seek(at)?;
                r.need = 2 * bytes + 256;
                (!runs).then_some(bytes)
            }
            Self::Mac => {
                r.raw = b.array(72, 0)?;
                r.need = 256;
                None
            }
            Self::Pict { planes, packed } => {
                r.raw = b.array(w * planes, 0)?;
                r.need = 8 * w + 256;
                (!packed).then_some(w * 4)
            }
            Self::Xwd { stride, .. } => {
                r.raw = b.array(stride, 0)?;
                Some(stride)
            }
            Self::Pfm { channels, .. } => {
                s.flip = true;
                Some(4 * w * channels)
            }
            Self::Hdr { flip, .. } => {
                s.flip = flip;
                r.need = 8 * w + 8;
                r.raw = b.array(w * 4, 0)?;
                None
            }
            Self::Fits { bits, channels } => {
                s.flip = true;
                let bytes = w * bits.unsigned_abs() as usize / 8;
                *planes = channels;
                *starts = [0, 1, 2, 3].map(|k| k * (h * bytes) as u64);
                Some(bytes)
            }
            Self::Dpx { bits, planes, pad, .. } => Some(w * if bits == 10 { 4 } else { planes * (bits / 8) } + pad),
            Self::Pcd => {
                r.need = 3 * w;
                r.raw = b.array(3 * w, 0)?;
                None
            }
        };
        Ok(stride)
    }
    pub(super) fn row(self, r: &mut Raster, w: usize) -> Res<()> {
        let f = &mut r.feeds[0];
        let line = &mut r.line;
        let raw = &mut r.raw;
        match self {
            Self::Amiga { planes, mask, runs, mode, transparent, .. } => {
                let stride = w.div_ceil(16) * 2;
                if runs {
                    for plane in raw.chunks_exact_mut(stride) {
                        packbits(f, plane)?
                    }
                } else {
                    f.bytes(raw)?
                }
                let mut held = r.pal[0];
                for (x, p) in line.iter_mut().enumerate() {
                    let bit = |k: usize| (raw[stride * k + x / 8] >> (7 - x % 8)) & 1;
                    let mut n = 0;
                    for k in 0..planes {
                        n |= (bit(k) as usize) << k
                    }
                    held = if planes == 24 {
                        [n as u8, (n >> 8) as u8, (n >> 16) as u8]
                    } else if mode & 0x800 != 0 {
                        let op = n >> (planes - 2);
                        let low = n & ((1 << (planes - 2)) - 1);
                        if op == 0 {
                            r.pal[low]
                        } else {
                            let k = [0, 2, 0, 1][op];
                            held[k] = if planes == 6 { low as u8 * 17 } else { (low << 2) as u8 | held[k] & 3 };
                            held
                        }
                    } else if planes == 6 && mode & 0x80 != 0 && n >= 32 {
                        r.pal[n - 32].map(|c| c >> 1)
                    } else {
                        r.pal[n]
                    };
                    *p = if mask == 1 && bit(planes) == 0 || mask == 2 && n == transparent as usize {
                        [255; 3]
                    } else {
                        held
                    };
                }
            }
            Self::Mac => {
                packbits(f, raw)?;
                for (x, p) in line.iter_mut().enumerate() {
                    *p = [255 * (1 - ((raw[x / 8] >> (7 - x % 8)) & 1)); 3]
                }
            }
            Self::Pict { planes, packed } => {
                if packed {
                    let n = if 4 * w > 250 {
                        u16::from_be_bytes([f.byte()?, f.byte()?]) as usize
                    } else {
                        f.byte()? as usize
                    };
                    let before = f.some()?.len();
                    packbits(f, raw)?;
                    let used = before - f.some().map_or(0, |s| s.len());
                    if used > n || n > before {
                        return Err(BAD);
                    }
                    f.used(n - used);
                    let start = (planes - 3) * w;
                    for (x, p) in line.iter_mut().enumerate() {
                        *p = [raw[start + x], raw[start + w + x], raw[start + 2 * w + x]]
                    }
                } else {
                    for p in line {
                        f.byte()?;
                        f.bytes(p)?
                    }
                }
            }
            Self::Xwd { bits, little, masks, .. } => {
                f.bytes(raw)?;
                for (p, d) in line.iter_mut().zip(raw.chunks_exact(bits / 8)) {
                    let mut v = 0u32;
                    for k in 0..d.len() {
                        v = v << 8 | d[if little { d.len() - k - 1 } else { k }] as u32
                    }
                    *p = masks.map(|m| (((v & m) as u64 * 255) / m as u64) as u8);
                }
            }
            Self::Pfm { channels, little, scale } => {
                for p in line {
                    let mut value = || -> Res<u8> {
                        let mut bytes = [0; 4];
                        f.bytes(&mut bytes)?;
                        let v = if little { f32::from_le_bytes(bytes) } else { f32::from_be_bytes(bytes) };
                        Ok((255. * v * scale + 0.5) as u8)
                    };
                    *p = if channels == 1 { [value()?; 3] } else { [value()?, value()?, value()?] };
                }
            }
            Self::Hdr { mirror, .. } => {
                let mut start = [0; 4];
                f.bytes(&mut start)?;
                let runs = (8..=32767).contains(&w) && start[..2] == [2, 2] && start[2] < 128;
                if runs {
                    if u16::from_be_bytes([start[2], start[3]]) as usize != w {
                        return Err(BAD);
                    }
                    for plane in raw.chunks_exact_mut(w) {
                        let mut x = 0;
                        while x < w {
                            let k = f.byte()? as usize;
                            let n = if k > 128 { k - 128 } else { k };
                            if n == 0 || x + n > w {
                                return Err(BAD);
                            }
                            if k > 128 {
                                plane[x..x + n].fill(f.byte()?)
                            } else {
                                f.bytes(&mut plane[x..x + n])?
                            }
                            x += n;
                        }
                    }
                } else {
                    raw[..4].copy_from_slice(&start);
                    f.bytes(&mut raw[4..])?
                }
                for x in 0..w {
                    let c = |k: usize| raw[if runs { k * w + x } else { x * 4 + k }];
                    let scale = f32::from_bits((c(3).saturating_sub(9) as u32) << 23);
                    line[if mirror { w - 1 - x } else { x }] = [0, 1, 2].map(|k| {
                        let v = c(k) as f32 * scale;
                        (255. * (v / (1. + v)) + 0.5) as u8
                    });
                }
            }
            Self::Fits { bits, channels } => {
                for p in line {
                    for (feed, v) in r.feeds.iter_mut().zip(p.iter_mut()) {
                        *v = match bits {
                            8 => feed.byte()?,
                            16 => {
                                let hi = feed.byte()?;
                                feed.byte()?;
                                hi ^ 128
                            }
                            _ => {
                                let mut a = [0; 4];
                                feed.bytes(&mut a)?;
                                (255. * f32::from_be_bytes(a) + 0.5) as u8
                            }
                        }
                    }
                    if channels == 1 {
                        *p = [p[0]; 3]
                    }
                }
            }
            Self::Dpx { bits, planes, little, pad } => {
                for p in line {
                    if bits == 10 {
                        let mut bytes = [0; 4];
                        f.bytes(&mut bytes)?;
                        let v = if little { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) };
                        *p = [(v >> 24) as u8, (v >> 14) as u8, (v >> 4) as u8]
                    } else {
                        let mut v = [255; 4];
                        for c in &mut v[..planes] {
                            let x = f.byte()?;
                            *c = if bits == 16 {
                                let y = f.byte()?;
                                if little {
                                    y
                                } else {
                                    x
                                }
                            } else {
                                x
                            };
                        }
                        *p = if planes == 1 { [v[0]; 3] } else { white([v[0], v[1], v[2]], v[3]) };
                    }
                }
                f.used(pad);
            }
            Self::Pcd => {
                if r.y.is_multiple_of(2) {
                    f.bytes(raw)?
                }
                for (x, p) in line.iter_mut().enumerate() {
                    let y = raw[(r.y % 2) * w + x] as i32 * 348;
                    let cb = raw[2 * w + x / 2] as i32 - 156;
                    let cr = raw[2 * w + w / 2 + x / 2] as i32 - 137;
                    *p = [y + 466 * cr, y - 110 * cb - 237 * cr, y + 568 * cb]
                        .map(|v| ((v + 128) >> 8).clamp(0, 255) as u8)
                }
            }
        }
        Ok(())
    }
}
