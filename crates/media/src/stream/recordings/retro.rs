// SPDX-License-Identifier: MIT
//! The original CSMP and the later RFRM wrapper use different loop units,
// channel layouts and chunk sizes. Limit all positions to the selected DATA.
use super::*;

fn plain(h: &mut Head) -> Res<Track> {
    if h.d(4)? != 1 {
        return Err(Error::Unsupported("CSMP version"));
    }
    let (head, size) = h.chunk(8, h.w.len(), b"DATA", false)?;
    if size <= 96 || h.h(head + 12)? > 1 {
        return Err(BAD);
    }
    let mut a =
        Layout { code: Code::Dsp, big: true, rate: h.d(head + 8)?, total: h.d(head)?, inputs: 1, ..Default::default() };
    if h.h(head + 12)? != 0 {
        a.start = h.d(head + 16)?;
        a.end = h.d(head + 20)?.checked_add(1).ok_or(BAD)?;
        if a.start >= a.end || a.end > a.total {
            return Err(BAD);
        }
    }
    a.all()?;
    let c = &mut a.channels[0];
    c.data = head + 96;
    h.coef(c, head + 28, true)?;
    finish(a, head + size)
}

pub(super) fn parse(h: &mut Head, framed: bool) -> Res<Track> {
    h.big = true;
    if !framed {
        return plain(h);
    }
    if &h.id(20)? != b"CSMP" {
        return Err(BAD);
    }
    let version = h.d(24)?;
    let version = if version > 255 { version.swap_bytes() } else { version };
    let modern = matches!(version, 0x1f | 0x2e);
    if !modern && !matches!(version, 10 | 17 | 18) {
        return Err(Error::Unsupported("RFRM version"));
    }
    let len = h.w.len();
    let (mut fmt, mut ras, mut data, mut end) = (0, 0, 0, 0);
    let mut p = 32;
    for _ in 0..1024 {
        if p == len {
            break;
        }
        if p + 24 > len {
            return Err(Error::Short);
        }
        let key = h.id(p)?;
        let mut size = Rd::new(h.w.get(p + 4, 8)?);
        let n = if modern { size.u64le()? } else { size.u64be()? };
        p += 24;
        if n > len - p {
            return Err(Error::Short);
        }
        match &key {
            b"FMTA" if n >= 4 && fmt == 0 => fmt = p,
            b"RAS3" if n >= 36 && ras == 0 => ras = p,
            b"DATA" if data == 0 => {
                data = p + if version == 10 { 3 } else { 0 };
                end = p + n;
                if modern {
                    break;
                }
            }
            b"FMTA" | b"RAS3" | b"DATA" => return Err(BAD),
            _ => (),
        }
        p += n;
    }
    h.big = version == 10;
    if fmt == 0 || data == 0 || data + 96 >= end {
        return Err(BAD);
    }
    let inputs = h.b(fmt + if version == 0x2e { 2 } else { 0 })? as u32;
    if !(1..=8).contains(&inputs) {
        return Err(BAD);
    }
    let mut a =
        Layout { code: Code::Dsp, big: h.big, inputs, total: h.d(data)?, rate: h.d(data + 8)?, ..Default::default() };
    let stride = if modern { 128 } else { (end - data) / inputs as u64 };
    a.data = data + if modern { stride * inputs as u64 } else { 96 };
    if stride < 96 || a.data >= end || h.h(data + 12)? > 1 || a.total == 0 || a.total > 1 << 28 {
        return Err(BAD);
    }
    if ras != 0 {
        if !modern {
            return Err(Error::Unsupported("legacy RAS3"));
        }
        let bytes = h.d(ras)?;
        let frames = h.d(ras + 8)?;
        let padding = h.d(ras + 12)?;
        if !bytes.is_multiple_of(inputs) || bytes > 1 << 27 || padding > frames || frames == 0 {
            return Err(BAD);
        }
        a.block = bytes / inputs;
        a.skip = padding / 14 * 14;
        let point = |h: &mut Head, p| -> Res<u32> {
            let offset = h.d(p + 4)?;
            h.d(p)?.checked_mul(frames).and_then(|v| v.checked_add(offset)).ok_or(BAD)
        };
        let from = point(h, ras + 20)?;
        let to = point(h, ras + 28)?;
        if to > from {
            a.start = from.checked_sub(padding).ok_or(BAD)?;
            a.end = to.checked_sub(padding).ok_or(BAD)?.min(a.total);
        } else if h.h(data + 12)? == 1 {
            return Err(BAD);
        }
        grouped(&mut a, end)?;
    } else {
        if h.h(data + 12)? == 1 {
            a.start = nibbles(h.d(data + 16)?);
            a.end = (nibbles(h.d(data + 20)?) + 1).min(a.total);
            if a.start >= a.end {
                return Err(BAD);
            }
        }
        let plane = (end - a.data) / inputs as u64;
        let step = if modern { plane } else { stride };
        let available = if modern { plane } else { stride - 96 };
        if available < a.total.div_ceil(14) as u64 * 8 {
            return Err(Error::Short);
        }
        a.slots(&[0, 1][..inputs.min(2) as usize])?;
        for c in &mut a.channels {
            c.data = a.data + c.slot as u64 * step;
        }
    }
    for c in &mut a.channels {
        let p = data + stride * c.slot as u64;
        h.coef(c, p + 28, true)?;
    }
    finish(a, end)
}
