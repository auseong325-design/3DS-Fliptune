// SPDX-License-Identifier: MIT
//! Disc streams, DS SADL and console ADPCM wrappers. All positions use the
//! original file or a bounded bank member. Only the packet cache holds audio.
use super::*;

mod dsp;
mod retro;

const BAD: Error = Error::Bad("game recording");

pub(crate) fn known(h: &[u8], name: &str) -> bool {
    matches!(
        h.get(..4),
        Some(b"sadl" | b"Svag" | b"VAGm" | b"DSPW" | b"iadp" | b"CSMP" | b"iSWS" | b"NDP\0" | b"ADPX" | b"ADPY")
    ) || h.starts_with(b"WiiBGM\0\0")
        || h.starts_with(b"RFRM") && h.get(20..24) == Some(b"CSMP")
        || name.rsplit_once('.').is_some_and(|(_, ext)| {
            ["mdsp", "ste", "mpdsp", "ddsp", "kwa", "itl", "lstm", "mcadpcm", "wsd", "switch_audio", "dtk", "trk"]
                .iter()
                .any(|e| ext.eq_ignore_ascii_case(e))
                && crate::sniff(h).is_none()
                && !h.starts_with(b"ID3")
        })
}

pub(crate) fn parse(s: File, name: &str) -> Res<Track> {
    let mut h = Head { w: Window::new(s, 8192), big: false };
    let key = h.id(0)?;
    match &key {
        b"sadl" => sadl(&mut h),
        b"Svag" | b"VAGm" => svag(&mut h, &key == b"VAGm"),
        b"CSMP" | b"RFRM" => retro::parse(&mut h, &key == b"RFRM"),
        b"WiiB" => wiibgm(&mut h),
        b"STMA" | b"AMTS" if crate::odd::is(name, "lstm") => stma(&mut h, &key == b"AMTS"),
        _ if crate::odd::is(name, "trk") || crate::odd::is(name, "dtk") => disc(&mut h),
        _ => dsp::parse(&mut h, &key, name),
    }
}

// Validate the entire channel group, even if the device will take just the
// first stereo pair. The last block can be padded or shortened on the disc.
fn grouped(a: &mut Layout, end: u64) -> Res<()> {
    let (unit, width) = a.code.shape();
    if !(1..=8).contains(&a.inputs)
        || a.total == 0
        || a.total > 1 << 31
        || !(1..=1 << 24).contains(&a.block)
        || !a.block.is_multiple_of(width)
        || a.end > a.total
        || (a.end > 0 && a.start >= a.end)
    {
        return Err(BAD);
    }
    a.spb = a.block / width * unit;
    if a.skip >= a.spb || a.skip % unit != 0 {
        return Err(BAD);
    }
    let plane = end.checked_sub(a.data).ok_or(Error::Short)? / a.inputs as u64;
    let last = a.total - 1 + a.skip;
    let before = (last / a.spb) as u64 * a.block as u64;
    let final_width = plane.checked_sub(before).ok_or(Error::Short)?.min(a.block as u64) as u32;
    let needed = if a.code == Code::Dsp && a.tile == 0 {
        (last % a.spb / 14) * 8 + 2 + last % 14 / 2
    } else {
        (last % a.spb / unit + 1) * width
    };
    if final_width < needed {
        return Err(Error::Short);
    }
    if final_width < a.block {
        a.pad = final_width;
    }
    a.slots(&[0, 1][..a.inputs.min(2) as usize])
}

fn samples(blocks: u64, per: u32) -> Res<u32> {
    u32::try_from(blocks).ok().and_then(|n| n.checked_mul(per)).filter(|&n| n > 0 && n <= 1 << 31).ok_or(BAD)
}

fn sadl(h: &mut Head) -> Res<Track> {
    let inputs = h.b(0x32)? as u32;
    let flags = h.b(0x33)?;
    let looping = h.b(0x31)?;
    let rate = match flags & 6 {
        0 | 2 => 16364,
        4 => 32728,
        _ => return Err(BAD),
    };
    let (code, per) = match flags & 0xf0 {
        0 | 0x70 => (Code::RawIma(false), 32),
        0xb0 => (Code::Procyon, 30),
        _ => return Err(Error::Unsupported("SADL coding")),
    };
    let end = h.off(0x40)?;
    let data = h.off(0x48)?;
    if !(1..=2).contains(&inputs) || looping > 1 || data < 0x80 + 4 * inputs as u64 || data >= end || end > h.w.len() {
        return Err(BAD);
    }
    let stride = 16 * inputs as u64;
    if (end - data) % stride != 0 {
        return Err(Error::Short);
    }
    let total = samples((end - data) / stride, per)?;
    let mut a = Layout { code, rate, inputs, total, data, block: 16, ..Default::default() };
    if looping != 0 {
        let off = h.off(0x54)?.checked_sub(data).ok_or(BAD)?;
        if off >= end - data || off % stride != 0 {
            return Err(BAD);
        }
        a.start = (off / stride) as u32 * per;
        a.end = total;
    }
    grouped(&mut a, end)?;
    if code == Code::RawIma(false) {
        for c in &mut a.channels {
            let p = 0x80 + c.slot as u64 * 4;
            if h.h(p + 2)? > 88 {
                return Err(Error::Bad("SADL IMA step"));
            }
            h.ima(c, p)?;
        }
    }
    finish(a, end)
}

// The scale and predictor are at the end of a Procyon frame. Its history
// stays in Q6, including on a seek. Only the output goes through the DAC's
// ten-bit quantizer. Signed divisions here truncate towards zero.
#[optimize(speed)]
pub(super) fn procyon(b: &[u8], i: usize, state: &mut Ima) -> i16 {
    let header = b[15] ^ 0x80;
    let (x, y) =
        [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)].get((header >> 4) as usize).copied().unwrap_or_default();
    let nibble = ((b[i / 2] ^ 0x80) >> (i % 2 * 4)) << 4;
    let delta = (nibble as i8 >> 4) as i64;
    let predicted = (x * state.value as i64 + y * state.index as i64 + 32) / 64;
    let sample = predicted + (delta << (6 + (header & 15)));
    state.index = state.value;
    state.value = sample.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    (((sample + 32) / 64).clamp(-32768, 32767) / 64 * 64) as i16
}

fn svag(h: &mut Head, snk: bool) -> Res<Track> {
    let inputs = if snk { h.d(12)? } else { h.h(12)? };
    if !(1..=2).contains(&inputs) {
        return Err(BAD);
    }
    let mut a = Layout { code: Code::Vag, rate: h.d(8)?, inputs, ..Default::default() };
    let end;
    if snk {
        a.data = 0x20;
        a.block = 16;
        let blocks = h.off(16)?;
        a.total = samples(blocks, 28)?;
        end = a.data + blocks * 16 * inputs as u64;
        let last = h.off(28)?;
        if last > 0 {
            let first = h.off(24)?;
            if first >= last || last > blocks {
                return Err(BAD);
            }
            a.start = first as u32 * 28;
            a.end = last as u32 * 28;
        }
    } else {
        a.data = 0x800;
        a.block = h.d(16)?;
        let size = h.off(4)?;
        if size % (inputs as u64 * 16) != 0 || h.d(20)? > 1 {
            return Err(BAD);
        }
        a.total = samples(size / (inputs as u64 * 16), 28)?;
        end = a.data + size;
        if h.d(20)? == 1 {
            let first = h.d(24)?;
            if first % 16 != 0 || first as u64 * inputs as u64 >= size {
                return Err(BAD);
            }
            a.start = first / 16 * 28;
            a.end = a.total;
        }
    }
    if end > h.w.len() {
        return Err(Error::Short);
    }
    grouped(&mut a, end)?;
    finish(a, end)
}

// .trk is also used by unrelated engines. There is no magic in a disc track,
// so require complete frames and check more than a single doubled header.
pub(super) fn dtk_header(b: &[u8]) -> bool {
    b[0] == b[2] && b[1] == b[3] && b[..2].iter().all(|v| v >> 4 <= 3 && v & 15 <= 12)
}

fn disc(h: &mut Head) -> Res<Track> {
    let len = h.w.len();
    if len < 8 * 32 || len % 32 != 0 {
        return Err(BAD);
    }
    let heads = h.w.get(0, len.min(32 * 16) as usize)?;
    if !heads.chunks_exact(32).all(dtk_header) || heads.iter().all(|&x| x == 0) {
        return Err(BAD);
    }
    let total = samples(len / 32, 28)?;
    let mut a = Layout { code: Code::Dtk, inputs: 2, rate: 48000, total, ..Default::default() };
    a.all()?;
    finish(a, len)
}

// Each byte carries both channels. Disc hardware limits the prediction
// before adding the new sample and retains six fractional bits for feedback.
#[optimize(speed)]
pub(super) fn dtk(b: &[u8], i: usize, c: usize, state: &mut Ima) -> i16 {
    let header = b[c];
    let (x, y) = [(0, 0), (60, 0), (115, -52), (98, -55)][(header >> 4) as usize];
    let v = (b[i + 4] >> (4 * c)) << 4;
    let delta = ((v as i8 >> 4) as i32 * 4096) >> (header & 15);
    let prediction = ((state.value * x + state.index * y + 32) >> 6).clamp(-2097152, 2097151);
    state.index = state.value;
    state.value = prediction + delta * 64;
    (state.value >> 6).clamp(-32768, 32767) as i16
}

fn wiibgm(h: &mut Head) -> Res<Track> {
    let (inputs, rate, total, start) = wii_header(h, 0, h.w.len())?;
    let mut a = Layout {
        code: Code::Dsp,
        inputs,
        rate,
        total,
        start,
        end: if start == 0 { 0 } else { total },
        data: 0x800,
        block: 8,
        tile: 1,
        ..Default::default()
    };
    grouped(&mut a, h.w.len())?;
    for c in &mut a.channels {
        let p = 0x5c + 0x60 * c.slot as u64;
        for (i, v) in c.coef.iter_mut().enumerate() {
            *v = h.h(p + i as u64 * 2)? as i16;
        }
    }
    finish(a, h.w.len())
}

pub(super) fn wii_header(h: &mut Head, p: u64, end: u64) -> Res<(u32, u32, u32, u32)> {
    h.big = true;
    if p + 0x800 > end || h.w.get(p, 8)? != b"WiiBGM\0\0" {
        return Err(BAD);
    }
    let inputs = h.b(p + 0x23)? as u32;
    let rate = h.h(p + 0x26)?;
    let total = h.d(p + 0x10)?;
    let start = h.d(p + 0x14)?;
    if !(1..=8).contains(&inputs) || !(4000..=65535).contains(&rate) || start >= total || total > 1 << 31 {
        return Err(BAD);
    }
    if p + 0x800 + total.div_ceil(14) as u64 * 8 * inputs as u64 > end {
        return Err(Error::Short);
    }
    Ok((inputs, rate, total, start))
}

fn stma(h: &mut Head, big: bool) -> Res<Track> {
    h.big = big;
    let inputs = h.d(0x14)?;
    let bytes = h.off(0x18)?;
    if !(1..=2).contains(&inputs) || bytes + 0x800 != h.w.len() || !bytes.is_multiple_of(inputs as u64) {
        return Err(BAD);
    }
    let plane = bytes / inputs as u64;
    let mut a = Layout { rate: h.d(0x0c)?, inputs, data: 0x800, block: h.d(8)?, big, ..Default::default() };
    match (h.d(16)?, big) {
        (4, true) => return dsp::amts(h, a),
        (4, false) => {
            a.code = Code::RawIma(true);
            a.total = samples(plane, 2)?;
            if a.block == 0xc000 {
                a.block = 0x80;
            }
        }
        (16, _) => {
            a.code = Code::P16;
            if plane % 2 != 0 {
                return Err(BAD);
            }
            a.total = samples(plane / 2, 1)?;
            a.block = 2;
        }
        _ => return Err(Error::Unsupported("STMA coding")),
    }
    if !big && h.d(32)? == 1 {
        a.start = h.d(36)?;
        let end = h.off(28)?.checked_sub(a.data).ok_or(BAD)?;
        if end > bytes || !end.is_multiple_of(inputs as u64) {
            return Err(BAD);
        }
        let (unit, width) = a.code.shape();
        a.end = samples(end / inputs as u64 / width as u64, unit)?;
    }
    grouped(&mut a, h.w.len())?;
    finish(a, h.w.len())
}
