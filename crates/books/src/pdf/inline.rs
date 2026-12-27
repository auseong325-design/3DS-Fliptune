// SPDX-License-Identifier: MIT
//! Inline image data is binary. Only accept EI at a boundary determined by
//! the outer filter, or by the padded row length for unfiltered samples.
use super::*;

fn ended(s: &[u8]) -> bool {
    let rest = skip(s);
    rest.len() < s.len() && atom(rest) == b"EI"
}

fn dictionary(s: &mut &[u8]) -> Res<Vec<u8>> {
    let mut d = Vec::new();
    let mut depth = 0usize;
    for _ in 0..256 {
        *s = skip(s);
        let start = *s;
        let t = match start.first().ok_or(Error::Short)? {
            b'%' => {
                *s = &start[start.iter().position(|b| matches!(b, 10 | 13)).ok_or(BAD)?..];
                continue;
            }
            b'(' | b'<' if !start.starts_with(b"<<") => {
                text::literal(s)?;
                &start[..start.len() - (*s).len()]
            }
            b'[' | b'<' | b']' | b'>' => {
                let n = if matches!(start[0], b'<' | b'>') { 2 } else { 1 };
                depth = if matches!(start[0], b'[' | b'<') { depth + 1 } else { depth.checked_sub(1).ok_or(BAD)? };
                *s = start.get(n..).ok_or(BAD)?;
                &start[..n]
            }
            _ => next(s).ok_or(BAD)?,
        };
        let long: &[u8] = match t {
            b"ID" if depth == 0 => {
                if !s.first().is_some_and(|&b| b == 0 || b.is_ascii_whitespace()) {
                    return Err(BAD);
                }
                *s = &s[if s.starts_with(b"\r\n") { 2 } else { 1 }..];
                return Ok(d);
            }
            b"/W" => b"/Width",
            b"/H" => b"/Height",
            b"/F" => b"/Filter",
            b"/BPC" => b"/BitsPerComponent",
            b"/CS" => b"/ColorSpace",
            b"/D" => b"/Decode",
            b"/DP" => b"/DecodeParms",
            b"/IM" => b"/ImageMask",
            b"/I" if depth == 0 => b"/Interpolate",
            _ => t,
        };
        if d.len() + long.len() > 4096 {
            return Err(Error::TooBig);
        }
        d.try_reserve(long.len() + 1).map_err(|_| Error::NoMemory)?;
        d.extend_from_slice(long);
        d.push(b' ');
    }
    Err(Error::TooBig)
}

fn jpeg(data: &[u8]) -> Res<usize> {
    let mut p = 0;
    loop {
        p += data[p..].iter().position(|&b| b == 255).ok_or(BAD)? + 1;
        while data.get(p) == Some(&255) {
            p += 1;
        }
        let mark = *data.get(p).ok_or(BAD)?;
        p += 1;
        match mark {
            0xd9 => return Ok(p),
            0 | 1 | 0xd0..=0xd8 => (),
            _ => {
                let n = u16::from_be_bytes(data.get(p..p + 2).ok_or(BAD)?.try_into().map_err(|_| BAD)?) as usize;
                if n < 2 || n > data.len() - p {
                    return Err(BAD);
                }
                p += n;
            }
        }
    }
}

fn framed(data: &[u8], jbig: bool) -> Res<usize> {
    if !jbig && data.starts_with(&[255, 79]) {
        return data
            .windows(2)
            .enumerate()
            .find(|(i, b)| *b == [255, 217] && ended(&data[i + 2..]))
            .map(|(i, _)| i + 2)
            .ok_or(BAD);
    }
    let mut rest = data;
    for _ in 0..1024 {
        let n = if jbig {
            hayro_jbig2::segment_bytes(rest).ok_or(BAD)?
        } else {
            let n = u32::from_be_bytes(rest.get(..4).ok_or(BAD)?.try_into().map_err(|_| BAD)?) as usize;
            if n < 8 {
                return Err(BAD);
            }
            n
        };
        rest = rest.get(n..).ok_or(BAD)?;
        if ended(rest) {
            return Ok(data.len() - rest.len());
        }
    }
    Err(Error::TooBig)
}

fn length(d: &[u8], data: &[u8], work: &mut usize) -> Res<usize> {
    let [w, h] = page::dimensions(d)?;
    let name = paint::filters(d)?.first().copied().unwrap_or_default();
    match name {
        b"" => {
            let n = if val(d, b"ImageMask") == b"true" || key(d, b"ColorSpace").is_some_and(|v| v.starts_with(b"[")) {
                1
            } else {
                raster::components(val(d, b"ColorSpace"))?
            };
            let bits = num(d, b"BitsPerComponent").unwrap_or(1);
            if !matches!(bits, 1 | 2 | 4 | 8) {
                return Err(BAD);
            }
            Ok((w * n * bits).div_ceil(8) * h)
        }
        b"/ASCII85Decode" | b"/A85" => Ok(find(data, b"~>").ok_or(BAD)? + 2),
        b"/ASCIIHexDecode" | b"/AHx" => Ok(find(data, b">").ok_or(BAD)? + 1),
        b"/LZWDecode" | b"/LZW" => {
            let (b, n) = filters::lzw(data, d)?;
            *work = work.checked_sub(b.len()).ok_or(Error::TooBig)?;
            Ok(n)
        }
        b"/DCTDecode" | b"/DCT" => jpeg(data),
        b"/JPXDecode" => framed(data, false),
        b"/JBIG2Decode" => framed(data, true),
        b"/CCF" | b"/CCITTFaxDecode" => {
            *work = work.checked_sub(w * h).ok_or(Error::TooBig)?;
            struct Count;
            impl hayro_ccitt::Decoder for Count {
                fn push_row(&mut self, _: &[u32]) {}
            }
            hayro_ccitt::decode(data, &mut Count, &mono::fax(d, w, h)?).map_err(|_| BAD)
        }
        b"/Fl" | b"/FlateDecode" => {
            let mut z = ft_image::Deflate::new(false)?;
            let mut p = 0;
            let mut buf = [0; 512];
            loop {
                let (take, made, done) = z.decode(&data[p..], true, &mut buf)?;
                p += take;
                *work = work.checked_sub(made).ok_or(Error::TooBig)?;
                if done {
                    return Ok(p - z.buffered_bytes() + 4);
                } // zlib Adler-32
                if take + made == 0 {
                    return Err(BAD);
                }
            }
        }
        _ => Err(Error::Unsupported("PDF inline filter")),
    }
}

pub(super) fn read(s: &mut &[u8], work: &mut usize) -> Res<(Obj, Vec<u8>)> {
    let d = dictionary(s)?;
    let n = length(&d, s, work)?;
    let tail = s.get(n..).ok_or(BAD)?;
    if !ended(tail) {
        return Err(BAD);
    }
    let mut bytes = Vec::new();
    reserve(&mut bytes, n)?;
    bytes.extend_from_slice(&s[..n]);
    *s = &skip(tail)[2..];
    Ok((Obj { d, at: 0 }, bytes))
}
