// SPDX-License-Identifier: MIT
//! Wii wave tables and PlayStation stream headers.
use super::*;

// The two section descriptors may appear in either order. The RWSD DATA
// section is metadata. Its sample bank follows the sections and optional LABL.
pub(super) fn wave(h: &mut Head, bns: bool) -> Res<Track> {
    h.big = true;
    let meta = h.off(8)?;
    let head = h.h(12)? as u64;
    let version = if bns { 0xfeff0100 } else { 0xfeff0102 };
    if h.d(4)? != version || head < 32 || head > meta || meta > h.w.len() || h.h(14)? != 2 {
        return Err(Error::Bad("Wii wave header"));
    }
    let mut info = 0;
    let mut info_end = 0;
    let mut data = 0;
    let mut end = 0;
    let name = if bns { b"INFO" } else { b"WAVE" };
    for p in [16, 24] {
        let at = h.off(p)?;
        let n = h.off(p + 4)?;
        if at < head || n < 8 || at + n > meta || h.off(at + 4)? != n {
            return Err(Error::Bad("Wii wave section"));
        }
        let id = h.id(at)?;
        if id == *name {
            info = at;
            info_end = at + n;
        } else if id == *b"DATA" {
            data = at;
            end = at + n;
        } else {
            return Err(Error::Bad("Wii wave section"));
        }
    }
    if info == 0 || data == 0 || info < end && data < info_end {
        return Err(Error::Bad("Wii wave table"));
    }
    if bns {
        info += 8;
        data += 8;
    } else {
        if info + 16 > info_end || h.d(info + 8)? != 1 {
            return Err(Error::Unsupported("RWSD wave table"));
        }
        let wave = h.off(info + 12)?;
        if wave < 16 || info + wave > info_end {
            return Err(Error::Bad("RWSD wave offset"));
        }
        info += wave;
        data = meta;
        end = h.w.len();
        if data + 8 <= end && h.id(data)? == *b"LABL" {
            let n = h.off(data + 4)?;
            if n < 8 || data + n > end {
                return Err(Error::Bad("RWSD labels"));
            }
            data += n;
        }
    }

    // Older BNS files put the list immediately after its pointer at byte 20.
    let (fixed, entry) = if bns { (20, 12) } else { (28, 28) };
    if info + fixed > info_end || h.b(info + 1)? > 1 {
        return Err(Error::Bad("Wii wave record"));
    }
    let code = match (bns, h.b(info)?) {
        (true, 0) if h.b(info + 3)? == 0 && h.h(info + 6)? == 0 => Code::Dsp,
        (false, n @ 0..=2) if h.b(info + 6)? == 0 => Code::parse(n)?,
        _ => return Err(Error::Unsupported("Wii wave encoding")),
    };
    let mut a = Layout {
        code,
        big: true,
        inputs: h.b(info + 2)? as u32,
        rate: (h.b(info + 3)? as u32) << 16 | h.h(info + 4)?,
        total: h.d(info + 12)?,
        ..Default::default()
    };
    if !(1..=2).contains(&a.inputs) {
        return Err(Error::Bad("Wii wave channels"));
    }
    let mut start = h.d(info + 8)?;
    if !bns && code == Code::Dsp {
        a.total = nibbles(a.total);
        start = nibbles(start);
    }
    if h.b(info + 1)? != 0 {
        a.start = start;
        a.end = a.total;
    }
    let list = info + h.off(info + 16)?;
    let list_end = list + 4 * a.inputs as u64;
    if list < info + fixed || list_end > info_end {
        return Err(Error::Bad("Wii wave channel table"));
    }
    if !bns {
        data += h.off(info + 20)?;
    }
    let (unit, width) = code.shape();
    let need = a.total.div_ceil(unit) as u64 * width as u64;
    a.all()?;
    for c in &mut a.channels {
        let p = info + h.off(list + c.slot as u64 * 4)?;
        if p < list_end || p + entry > info_end {
            return Err(Error::Bad("Wii wave channel"));
        }
        c.data = data + h.off(p)?;
        if c.data + need > end {
            return Err(Error::Short);
        }
        if code == Code::Dsp {
            let q = info + h.off(p + 4)?;
            if q < p + entry || q + 48 > info_end {
                return Err(Error::Bad("Wii DSP record"));
            }
            h.coef(c, q, true)?;
        }
    }
    if a.inputs == 2 && a.channels[0].data.abs_diff(a.channels[1].data) < need {
        return Err(Error::Bad("overlapping Wii channels"));
    }
    finish(a, end)
}

pub(super) fn ads(h: &mut Head) -> Res<Track> {
    let kind = h.d(8)?;
    let code = match kind {
        1 | 0x80000001 => Code::P16,
        2 | 16 => Code::Vag,
        _ => return Err(Error::Unsupported("ADS codec")),
    };
    let rate = h.d(12)?;
    let inputs = h.d(16)?;
    let block = h.d(20)?;
    if !matches!(h.d(4)?, 24 | 32)
        || h.id(32)? != *b"SSbd"
        || !(1..=32).contains(&inputs)
        || kind == 2 && inputs != 2
        || inputs > 1 && block == 0
    {
        return Err(Error::Bad("ADS head"));
    }
    if code == Code::P16 && rate == 12000 && block == 512 {
        return Err(Error::Unsupported("ambiguous ADS coding"));
    }
    let bytes = h.d(36)?;
    let extra = h.w.len().checked_sub(bytes as u64).ok_or(Error::Short)?;
    if !(40..4096).contains(&extra) || !matches!(extra, 40 | 2048) && !h.w.len().is_multiple_of(2048) {
        return Err(Error::Bad("ADS size"));
    }
    let data = if extra >= 2048 {
        if h.w.get(40, 2048 - 40)?.iter().any(|&v| v != 0) {
            return Err(Error::Bad("ADS sector"));
        }
        2048
    } else {
        40
    };
    let (unit, width) = code.shape();
    let group = width * inputs;
    if bytes == 0 || !bytes.is_multiple_of(group) || !block.is_multiple_of(width) || block > 1 << 24 {
        return Err(Error::Bad("ADS interleave"));
    }
    let total = (bytes / group).checked_mul(unit).ok_or(Error::TooBig)?;
    let mut a = Layout { code, rate, inputs, total, data, ..Default::default() };
    a.slots(&[0, 1][..inputs.min(2) as usize])?;
    if inputs == 1 {
        a.channels[0].data = data;
    } else {
        a.block = block;
        a.spb = block / width * unit;
        a.pad = bytes / inputs % block;
    }
    if let Some((from, to)) = markers(&a, kind, bytes, h.d(24)?, h.d(28)?) {
        a.start = from;
        a.end = to;
    }
    finish(a, data + bytes as u64)
}

// Several ADS writers use samples, others count byte groups across all channels.
// Only infer a group size when the end marker accounts for the complete body.
fn markers(a: &Layout, kind: u32, bytes: u32, from: u32, to: u32) -> Option<(u32, u32)> {
    if from >= to || to == 0 {
        return None;
    }
    let byte_loop = |at: u32| {
        let (unit, width) = a.code.shape();
        let group = a.inputs * width;
        (at < bytes && at.is_multiple_of(group)).then(|| (at / group * unit, a.total))
    };
    if to == u32::MAX {
        return match kind {
            2 if bytes > 512 && from < (bytes - 512) / 16 => byte_loop(from * 16),
            16 if a.data == 2048 && from != 0 && from.is_multiple_of(2048) => byte_loop(from - 2048),
            _ => None,
        };
    }
    if bytes.is_multiple_of(to) {
        let size = bytes / to;
        if matches!(size, 16 | 32) || a.code == Code::P16 && matches!(size, 112 | 512) {
            return byte_loop(from * size);
        }
    }
    (to == a.total || to < a.total && to > bytes / 16).then_some((from, to))
}
