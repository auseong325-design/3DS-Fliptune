// SPDX-License-Identifier: MIT
use super::*;
pub(super) fn ascii85(b: &[u8]) -> Res<Vec<u8>> {
    let mut out = Vec::new();
    let mut v = 0u64;
    let mut k = 0;
    for &c in b.strip_prefix(b"<~").unwrap_or(b) {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'~' {
            break;
        }
        if c == b'z' && k == 0 {
            for _ in 0..4 {
                push(&mut out, 0, LIMIT)?
            }
            continue;
        }
        if !(33..=117).contains(&c) {
            return Err(BAD);
        }
        v = v * 85 + (c - 33) as u64;
        k += 1;
        if k == 5 {
            for byte in u32::try_from(v).map_err(|_| BAD)?.to_be_bytes() {
                push(&mut out, byte, LIMIT)?
            }
            k = 0;
            v = 0
        }
    }
    if k == 1 {
        return Err(BAD);
    }
    if k > 1 {
        for _ in k..5 {
            v = v * 85 + 84
        }
        for &byte in &u32::try_from(v).map_err(|_| BAD)?.to_be_bytes()[..k - 1] {
            push(&mut out, byte, LIMIT)?
        }
    }
    Ok(out)
}
pub(super) fn lzw(data: &[u8], d: &[u8]) -> Res<(Vec<u8>, usize)> {
    let early = num(d, b"EarlyChange").unwrap_or(1).min(1);
    let mut out = Vec::new();
    let mut starts = Vec::new();
    reserve(&mut starts, 4096)?;
    starts.resize(258, 0usize);
    let (mut bit, mut width) = (0, 9);
    loop {
        let mut code = 0;
        for _ in 0..width {
            let b = data.get(bit / 8).ok_or(Error::Short)?;
            code = code * 2 + ((b >> (7 - bit % 8)) & 1) as usize;
            bit += 1
        }
        match code {
            256 => {
                starts.truncate(258);
                width = 9;
                continue;
            }
            257 => break,
            _ => (),
        }
        let here = out.len();
        if code < 256 {
            push(&mut out, code as u8, LIMIT)?
        } else {
            let start = *starts.get(code).ok_or(BAD)?;
            let end = starts.get(code + 1).copied().unwrap_or(here);
            for i in start..=end {
                let v = *out.get(i).ok_or(BAD)?;
                push(&mut out, v, LIMIT)?
            }
        }
        if starts.len() < 4096 {
            starts.push(here);
            if starts.len() - 1 + early == 1 << width && width < 12 {
                width += 1
            }
        }
    }
    Ok((out, bit.div_ceil(8)))
}
pub(super) fn filters(d: &[u8], mut b: Vec<u8>) -> Res<Vec<u8>> {
    let Some(f) = key(d, b"Filter") else { return Ok(b) };
    let mut names = if f.starts_with(b"[") { f[1..].split(|x| *x == b']').next().ok_or(BAD)? } else { atom(f) };
    for _ in 0..8 {
        names = skip(names);
        if names.is_empty() {
            break;
        }
        let name = atom(names);
        names = &names[name.len()..];
        b = match name {
            b"/FlateDecode" | b"/Fl" => ft_image::zlib(&b, LIMIT)?,
            b"/ASCII85Decode" | b"/A85" => ascii85(&b)?,
            b"/ASCIIHexDecode" | b"/AHx" => hex(&b)?,
            b"/LZWDecode" | b"/LZW" => lzw(&b, d)?.0,
            _ => return Err(Error::Unsupported("PDF filter")),
        }
    }
    let predictor = num(d, b"Predictor").unwrap_or(1);
    if predictor >= 10 {
        let w = num(d, b"Columns").unwrap_or(1);
        if w == 0 || w > LIMIT {
            return Err(BAD);
        }
        let mut j = 0;
        for i in (0..b.len()).step_by(w + 1) {
            if i + w >= b.len() {
                return Err(Error::Short);
            }
            let mode = b[i];
            for x in 0..w {
                let left = if x > 0 { b[j - 1] } else { 0 };
                let up = if j >= w { b[j - w] } else { 0 };
                b[j] = b[i + x + 1].wrapping_add(match mode {
                    0 => 0,
                    1 => left,
                    2 => up,
                    3 => ((left as u16 + up as u16) / 2) as u8,
                    4 => {
                        let diag = if j >= w && x > 0 { b[j - w - 1] } else { 0 };
                        let p = left as i32 + up as i32 - diag as i32;
                        [left, up, diag].into_iter().min_by_key(|&v| p.abs_diff(v as i32)).unwrap_or(0)
                    }
                    _ => return Err(BAD),
                });
                j += 1;
            }
        }
        b.truncate(j)
    }
    Ok(b)
}
#[test]
fn streams() {
    assert_eq!(ascii85(b"87cURD]j7BEbo80~>").unwrap(), b"Hello world!");
    let mut b = Vec::new();
    let mut word = 0u32;
    let mut bits = 0;
    for c in [256, 65, 66, 258, 257] {
        word = word << 9 | c;
        bits += 9;
        while bits >= 8 {
            bits -= 8;
            b.push((word >> bits) as u8)
        }
    }
    b.push((word << (8 - bits)) as u8);
    assert_eq!(lzw(&b, b"").unwrap().0, b"ABAB");
}
