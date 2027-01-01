// SPDX-License-Identifier: MIT
//! DSP containers differ mainly in where each channel's 96-byte header
//! sits relative to its data. Offsets here are absolute byte positions.
use super::*;

const HEAD: u64 = 96;

#[derive(Clone, Copy, PartialEq)]
struct Header {
    count: u32,
    nibbles: u32,
    rate: u32,
    start: u32,
    end: u32,
}

fn header(h: &mut Head, p: u64) -> Res<Header> {
    h.w.get(p, HEAD as usize)?;
    let count = h.d(p)?;
    let size = h.d(p + 4)?;
    let rate = h.d(p + 8)?;
    let looping = h.h(p + 12)?;
    let first = h.d(p + 24)?;
    if !(1..=1 << 28).contains(&count)
        || size > 1 << 29
        || nibbles(size) < count
        || !(4000..=192000).contains(&rate)
        || looping > 1
        || h.h(p + 14)? != 0
        || h.h(p + 60)? != 0
        || h.h(p + 62)? > 0x7f
        || !matches!(first, 0 | 2) && first != h.d(p + 16)?
    {
        return Err(Error::Bad("DSP stream header"));
    }
    let (start, end) = if looping == 1 {
        let start = nibbles(h.d(p + 16)?);
        let end = (nibbles(h.d(p + 20)?) + 1).min(count);
        if start >= end {
            return Err(Error::Bad("DSP loop"));
        }
        (start, end)
    } else {
        (0, 0)
    };
    Ok(Header { count, nibbles: size, rate, start, end })
}

#[derive(Clone, Copy)]
enum Body {
    // The complete right channel starts this many bytes after the left.
    Planes(u64),
    // Regular interleave, with optional bytes before the first frame of each channel.
    Blocks(u32, u32),
    // The channels alternate even within a DSP frame.
    Tiled(u8),
}

struct Map {
    inputs: u32,
    head: u64,
    step: u64,
    data: u64,
    end: u64,
    body: Body,
}
impl Map {
    fn blocks(inputs: u32, head: u64, data: u64, step: u32, end: u64) -> Self {
        Self { inputs, head, step: HEAD, data, end, body: Body::Blocks(step, 0) }
    }

    fn separate(inputs: u32, head: u64, step: u64, end: u64) -> Self {
        Self { inputs, head, step, data: head + HEAD, end, body: Body::Planes(step) }
    }

    fn first(inputs: u32, head: u64, step: u32, end: u64) -> Self {
        Self { inputs, head, step: step as u64, data: head, end, body: Body::Blocks(step, HEAD as u32) }
    }

    fn load(&self, h: &mut Head) -> Res<Track> {
        let Self { inputs, head, step, data, end, body } = *self;
        if !(1..=8).contains(&inputs)
            || end > h.w.len()
            || data >= end
            || step > end
            || head + (inputs - 1) as u64 * step + HEAD > end
        {
            return Err(BAD);
        }
        let shared = inputs == 2 && step == 0;
        if inputs > 1 && step < HEAD && !shared {
            return Err(BAD);
        }
        let top = header(h, head)?;
        let divisor = if shared { 2 } else { 1 };
        if top.count % divisor != 0 {
            return Err(BAD);
        }
        let mut a = Layout {
            code: Code::Dsp,
            big: h.big,
            rate: top.rate,
            inputs,
            total: top.count / divisor,
            start: top.start / divisor,
            end: top.end / divisor,
            data,
            ..Default::default()
        };
        if a.end != 0 && a.end <= a.start {
            return Err(Error::Bad("DSP channel loop"));
        }
        match body {
            Body::Planes(dist) => {
                let last = a.total - 1;
                let need = (last / 14) as u64 * 8 + 2 + (last % 14 / 2) as u64;
                if inputs > 1 && (dist < need || (step == dist && data + need > head + step))
                    || data + dist * (inputs - 1) as u64 + need > end
                {
                    return Err(Error::Short);
                }
                a.slots(&[0, 1][..inputs.min(2) as usize])?;
                for c in &mut a.channels {
                    c.data = data + dist * c.slot as u64;
                }
            }
            Body::Blocks(width, skip) => {
                if (skip == 0 && head + step * (inputs - 1) as u64 + HEAD > data) || skip % 8 != 0 || skip >= width {
                    return Err(BAD);
                }
                a.block = width;
                a.skip = skip / 8 * 14;
                grouped(&mut a, end)?;
            }
            Body::Tiled(tile) => {
                a.tile = tile;
                a.block = 8;
                if data + a.total.div_ceil(14) as u64 * 8 * inputs as u64 > end {
                    return Err(Error::Short);
                }
                grouped(&mut a, end)?;
            }
        }
        for (i, c) in a.channels.iter_mut().enumerate() {
            let p = head + step * i as u64;
            if i > 0 && !shared && header(h, p)? != top {
                return Err(Error::Bad("DSP channels disagree"));
            }
            h.coef(c, p + 28, true)?;
        }
        for c in &a.channels {
            let (pos, local, _) = a.locate(c, 0)?;
            let first = if a.tile == 0 { pos + (local / 14) as u64 * 8 } else { data + c.slot as u64 * a.tile as u64 };
            let ps = h.b(first)?;
            if ps >= 128 || (!shared || c.slot == 0) && ps as u32 != h.h(head + step * c.slot as u64 + 62)? {
                return Err(Error::Bad("DSP predictor"));
            }
        }
        finish(a, end)
    }
}

fn capcom(h: &mut Head) -> Res<Map> {
    let inputs = h.d(24)?;
    let mut end = h.off(8)?;
    if !(1..=6).contains(&inputs) || end > h.w.len() || end < 32 + (HEAD + 2) * inputs as u64 {
        return Err(BAD);
    }
    if &h.id(end - 16)? == b"tIME" {
        end -= 16;
    }
    // Marker data may follow the last channel. Search only the bounded
    // trailer, in one read, and never accept a marker inside a header.
    let first = end.saturating_sub(4096).max(32 + HEAD * inputs as u64);
    if first < end {
        let tail = h.w.get(first, (end - first) as usize)?;
        if let Some(i) = tail.rchunks_exact(4).position(|v| v == b"mrkr") {
            end -= (i as u64 + 1) * 4;
        }
    }
    if !(end - 32).is_multiple_of(inputs as u64) {
        return Err(BAD);
    }
    Ok(Map::separate(inputs, 32, (end - 32) / inputs as u64, end))
}

fn mdsp(h: &mut Head, end: u64) -> Res<Map> {
    let inputs = h.h(74)?.max(1);
    let data = HEAD * inputs as u64;
    let block = h.h(76)? * 8;
    if inputs > 8 || end <= data {
        return Err(BAD);
    }
    let mut m = Map::blocks(inputs, 0, data, block, end);
    if block == 0 || inputs == 1 {
        let width = header(h, 0)?.count.div_ceil(14) as u64 * 8;
        m.body = Body::Planes(width);
    }
    Ok(m)
}

fn split(h: &mut Head, end: u64, le: bool) -> Res<Map> {
    h.big = !le;
    let top = header(h, 0)?;
    let mono = HEAD + top.count.div_ceil(14) as u64 * 8;
    if le && end < mono + HEAD {
        return Ok(Map::separate(1, 0, 0, end));
    }
    if end % 2 != 0 {
        return Err(BAD);
    }
    Ok(Map::separate(2, 0, end / 2, end))
}

pub(super) fn amts(h: &mut Head, a: Layout) -> Res<Track> {
    if h.d(0x28)? != a.rate {
        return Err(BAD);
    }
    Map::blocks(a.inputs, 0x20, a.data, a.block, h.w.len()).load(h)
}

pub(super) fn parse(h: &mut Head, key: &[u8; 4], name: &str) -> Res<Track> {
    use crate::odd::is;
    let end = h.w.len();
    h.big = true;
    let map = match key {
        b"DSPW" => capcom(h)?,
        b"iadp" => {
            let n = h.d(4)?;
            if !(1..=2).contains(&n) {
                return Err(BAD);
            }
            Map::blocks(n, 32, h.off(28)?, h.d(8)?, end)
        }
        b"iSWS" => {
            let n = h.d(8)?;
            let p = 8 + h.off(4)?;
            if p < 20 || !(1..=2).contains(&n) {
                return Err(BAD);
            }
            Map::blocks(n, p, p + HEAD * n as u64, h.d(16)?, end)
        }
        b"NDP\0" => {
            h.big = false;
            let n = h.d(16)?;
            if h.off(8)? + 24 != end || !(1..=2).contains(&n) {
                return Err(BAD);
            }
            h.big = true;
            Map { inputs: n, head: 24, step: HEAD, data: 24 + HEAD * n as u64, end, body: Body::Tiled(4) }
        }
        b"ADPY" => {
            h.big = false;
            let n = h.h(6)?;
            if !(1..=2).contains(&n) {
                return Err(BAD);
            }
            Map::blocks(n, 16, 16 + HEAD * n as u64, 8, end)
        }
        b"ADPX" => {
            h.big = false;
            let size = h.off(4)?;
            if size != h.off(8)? || size <= HEAD || h.d(12)? != 0 || 28 + 2 * size > end {
                return Err(BAD);
            }
            Map::separate(2, 28, size, 28 + 2 * size)
        }
        _ if is(name, "mdsp") => mdsp(h, end)?,
        _ if is(name, "ste") || is(name, "mpdsp") => Map { step: 0, ..Map::blocks(2, 0, HEAD, 0xf000, end) },
        _ if is(name, "ddsp") || is(name, "switch_audio") => split(h, end, is(name, "switch_audio"))?,
        _ if is(name, "kwa") => {
            let n = h.d(4)?;
            if h.d(0)? != 3 || !(1..=4).contains(&n) {
                return Err(BAD);
            }
            Map::first(n, 32, h.d(12)?, end)
        }
        _ if is(name, "itl") => {
            if end >= HEAD * 2 && h.d(HEAD)? == h.d(0)? && h.d(HEAD + 8)? == h.d(8)? {
                Map::blocks(2, 0, 2 * HEAD, 0x23c0, end)
            } else {
                Map::first(2, 0, 0x10000, end)
            }
        }
        _ if is(name, "lstm") => {
            let n = h.d(4)?;
            if h.h(0)? != 0x0200 || !(1..=2).contains(&n) {
                return Err(BAD);
            }
            // Even already aligned lengths advance to the next 32-byte boundary.
            let width = (h.off(8)? / 32 + 1) * 32;
            Map::blocks(n, 0x40, 0x100, width.try_into().map_err(|_| BAD)?, end)
        }
        _ if is(name, "mcadpcm") => {
            h.big = false;
            let n = h.d(0)?;
            let head = h.off(4)?;
            if !(1..=2).contains(&n) || head < 4 + 8 * n as u64 {
                return Err(BAD);
            }
            let step = if n == 1 { 0 } else { h.off(12)?.checked_sub(head).ok_or(BAD)? };
            if n == 2 && step <= HEAD {
                return Err(BAD);
            }
            Map::separate(n, head, step, end)
        }
        _ if is(name, "wsd") => {
            let right = h.off(4)?;
            if h.d(0)? != 32 || h.d(8)? != h.d(12)? || right <= 32 + HEAD {
                return Err(BAD);
            }
            Map::separate(2, 32, right - 32, end)
        }
        _ => return Err(BAD),
    };
    map.load(h)
}
