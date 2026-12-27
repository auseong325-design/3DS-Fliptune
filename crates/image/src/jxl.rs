// SPDX-License-Identifier: MIT
//! Read SizeHeader and orientation before allocating any image planes.
use super::*;
struct Bits([u8; 12], usize);
impl Bits {
    fn n(&mut self, count: usize) -> Res<u32> {
        let mut out = 0;
        for j in 0..count {
            out |= (((self.0.get(self.1 / 8).ok_or(BAD)? >> (self.1 % 8)) & 1) as u32) << j;
            self.1 += 1;
        }
        Ok(out)
    }
    fn size(&mut self, short: bool) -> Res<u32> {
        if short {
            return Ok((self.n(5)? + 1) * 8);
        }
        let bits = [9, 13, 18, 30][self.n(2)? as usize];
        Ok(self.n(bits)? + 1)
    }
}
pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(Kind, u32, u32)> {
    i.seek(0)?;
    let mut b = Bits([0; 12], 16);
    if i.be()? == 0xff0a {
        i.src.read_full(0, &mut b.0)?;
    } else {
        i.seek(0)?;
        if i.word()? != 12 || i.word()? != 0x4a584c20 || i.word()? != 0x0d0a870a {
            return Err(BAD);
        }
        let mut filled = 0;
        for _ in 0..128 {
            let start = i.at();
            let len = i.word()?;
            let tag = i.word()?;
            let end = match len {
                0 => i.src.len(),
                1 => start.checked_add((i.word()? as u64) << 32 | i.word()? as u64).ok_or(BAD)?,
                n => start.checked_add(n as u64).ok_or(BAD)?,
            };
            if tag == 0x6a786c70 {
                i.skip(4)?
            }
            if end < i.at() || end > i.src.len() {
                return Err(BAD);
            }
            if matches!(tag, 0x6a786c63 | 0x6a786c70) {
                let take = (end - i.at()).min((12 - filled) as u64) as usize;
                i.src.read_full(i.at(), &mut b.0[filled..filled + take])?;
                filled += take;
                if filled == 12 {
                    break;
                }
            }
            i.seek(end)?;
        }
        if filled < 12 || !b.0.starts_with(&[255, 10]) {
            return Err(BAD);
        }
    }
    let short = b.n(1)? != 0;
    let h = b.size(short)?;
    if h > 32768 {
        return Err(Error::TooBig);
    }
    let (a, c) = [(0, 1), (1, 1), (6, 5), (4, 3), (3, 2), (16, 9), (5, 4), (2, 1)][b.n(3)? as usize];
    let w = if a == 0 { b.size(short)? } else { h * a / c };
    let turn = if b.n(1)? == 0 && b.n(1)? == 1 { b.n(3)? as u8 + 1 } else { 1 };
    Ok((Kind::Modern(turn), w, h))
}

// The profile stream is a list of instructions followed by bytes grouped by significance.
// Only reconstruct what the matrix reader needs from the fixed 128-byte header.
fn number(src: &mut &[u8]) -> Option<usize> {
    let mut n = 0;
    for shift in [0, 7, 14] {
        let b = src.split_off_first()?;
        n |= ((b & 127) as usize) << shift;
        if b & 128 == 0 {
            return Some(n);
        }
    }
    None
}
fn emit(out: &mut Vec<u8>, bytes: &[u8], size: usize) -> Option<()> {
    if bytes.len() > size - out.len() {
        return None;
    }
    out.extend_from_slice(bytes);
    Some(())
}
pub(super) fn profile(info: &[u32], mut data: &[u8]) -> Option<colour::Map> {
    let size = info[0] as usize;
    if size == 0 {
        return if info[2] == 255 { colour::Map::adobe() } else { colour::Map::cicp(info[2], info[3]) };
    }
    if !(132..=65536).contains(&size) {
        return None;
    }
    data = data.get(..info[1] as usize)?;
    let n = number(&mut data)?;
    let mut commands = data.split_off(..n)?;
    let mut out = Vec::new();
    out.try_reserve_exact(size).ok()?;
    out.extend_from_slice(data.split_off(..128)?);
    for (base, bytes) in [(12, &b"mntrRGB XYZ "[..]), (36, &b"acsp"[..])] {
        for (v, k) in out[base..].iter_mut().zip(bytes) {
            *v = v.wrapping_add(*k)
        }
    }
    if let Some(count) = number(&mut commands)?.checked_sub(1) {
        if count > (size - 132) / 12 {
            return None;
        }
        emit(&mut out, &(count as u32).to_be_bytes(), size)?;
        let mut at = 128 + 12 * count;
        let mut len = 0;
        const TAGS: &[u8] = b"rTRCrXYZcprtwtptbkptrXYZgXYZbXYZkXYZrTRCgTRCbTRCkTRCchaddescchrmdmnddmddlumi";
        loop {
            let op = *commands.split_off_first()?;
            let id = (op & 63) as usize;
            let tag = match id {
                0 => break,
                1 => data.split_off(..4)?,
                _ => TAGS.get((id - 2) * 4..(id - 1) * 4)?,
            };
            at = if op & 64 != 0 { number(&mut commands)? } else { at + len };
            len = if op & 128 != 0 {
                number(&mut commands)?
            } else if matches!(tag, b"wtpt" | b"bkpt" | b"lumi" | b"rXYZ" | b"gXYZ" | b"bXYZ" | b"kXYZ") {
                20
            } else {
                len
            };
            for c in 0..if matches!(id, 2 | 3) { 3 } else { 1 } {
                let start = if id == 3 { at + c * len } else { at };
                if start + len > size {
                    return None;
                }
                let mut name: [u8; 4] = tag.try_into().ok()?;
                if c != 0 {
                    name[0] = b"rgb"[c]
                }
                emit(&mut out, &name, size)?;
                emit(&mut out, &(start as u32).to_be_bytes(), size)?;
                emit(&mut out, &(len as u32).to_be_bytes(), size)?;
            }
        }
        if out.len() != 132 + count * 12 {
            return None;
        }
    }
    while let Some(&op) = commands.split_off_first() {
        match op {
            1..=4 => {
                let flags = if op == 4 { *commands.split_off_first()? } else { 0 };
                let width = if op == 4 { (flags & 3) as usize + 1 } else { 1 << (op - 1) };
                let order = (flags >> 2) & 3;
                let stride = if flags & 16 == 0 { width } else { number(&mut commands)? };
                let n = number(&mut commands)?;
                let src = data.split_off(..n)?;
                if width == 3 || order == 3 || stride < width || n > size - out.len() {
                    return None;
                }
                for i in (0..n).step_by(width) {
                    let mut pred = 0u32;
                    if op == 4 {
                        let mut v = [0u32; 3];
                        for (k, prev) in v[..=order as usize].iter_mut().enumerate() {
                            let start = out.len().checked_sub(stride * (k + 1))?;
                            for &x in out.get(start..start + width)? {
                                *prev = (*prev << 8) | x as u32
                            }
                        }
                        pred = match order {
                            0 => v[0],
                            1 => v[0].wrapping_mul(2).wrapping_sub(v[1]),
                            _ => v[0].wrapping_sub(v[1]).wrapping_mul(3).wrapping_add(v[2]),
                        };
                    }
                    for j in 0..width.min(n - i) {
                        let z = i / width + j * (n / width) + j.min(n % width);
                        out.push(src.get(z)?.wrapping_add((pred >> (8 * (width - j - 1))) as u8));
                    }
                }
            }
            10 => {
                emit(&mut out, b"XYZ \0\0\0\0", size)?;
                emit(&mut out, data.split_off(..12)?, size)?
            }
            16..=23 => {
                let k = 4 * (op as usize - 16);
                emit(&mut out, &b"XYZ desctextmlucparacurvsf32gbd "[k..k + 4], size)?;
                emit(&mut out, &[0; 4], size)?;
            }
            _ => return None,
        }
    }
    if out.len() != size {
        return None;
    }
    colour::Map::icc(&out)
}
