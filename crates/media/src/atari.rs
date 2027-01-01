// SPDX-License-Identifier: GPL-2.0-or-later
//! Native Atari 8-bit modules. Inventory only, no 6502 or POKEY in the scanner.
//! Timing and text adapted from Piotr Fusik's ASAP 8.0.1 (asapinfo.fu, see
//! codec/render/atari/upstream). Keep bounds and lengths in step with scan.inc.
use super::*;
use ft_base::room::zeros;

pub(crate) fn probe(src: &mut dyn Source, name: &str, i: &mut Info) -> Res<()> {
    if src.len() > 65_000 {
        return Err(Error::TooBig);
    }
    let (base, _) = render::split(name).ok_or(Error::Bad("Atari song number"))?;
    let ext = base.rsplit_once('.').ok_or(Error::Bad("Atari extension"))?.1;
    let mut data = zeros(src.len() as usize)?;
    src.read_full(0, &mut data)?;
    scan(&data, ext, i).ok_or(Error::Bad("Atari module"))
}

fn word(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn pair(b: &[u8], low: usize, high: usize) -> Option<usize> {
    Some(*b.get(low)? as usize | ((*b.get(high)? as usize) << 8))
}

fn next(b: &[u8], at: &mut usize) -> Option<u8> {
    let v = *b.get(*at)?;
    *at += 1;
    Some(v)
}

fn letter(c: u8) -> char {
    if (32..=124).contains(&c) && !matches!(c, 96 | 123) {
        c as char
    } else {
        ' '
    }
}

const MAX: usize = 32;

struct Inventory<'a> {
    out: &'a mut Info,
    work: u32,
    timed: bool,
}

impl Inventory<'_> {
    fn spend(&mut self) -> Option<()> {
        self.work = self.work.checked_sub(1)?;
        Some(())
    }

    fn song(&mut self, calls: u32, lines: u32, repeat: bool) -> Option<()> {
        let ms = u64::from(calls) * u64::from(lines) * 38_000 / 591_149;
        if ms > 10_800_000 || self.out.pieces.len() == MAX {
            return None;
        }
        self.timed |= ms != 0;
        let ms = if ms == 0 {
            158_000
        } else if repeat {
            2 * ms as u32 + 8_000
        } else {
            ms as u32
        };
        self.out.pieces.push(Piece { title: String::new(), ms });
        Some(())
    }
}

fn scan(b: &[u8], ext: &str, i: &mut Info) -> Option<()> {
    if !(0x30..=65_000).contains(&b.len()) || !matches!(word(b, 0)?, 0 | 65535) {
        return None;
    }
    let ext = ext.to_ascii_lowercase();
    let ext = ext.as_str();
    let start = word(b, 2)?;
    let end = word(b, 4)? + 1;
    let len = end.checked_sub(start)?;
    let relocated = start.max(if ext == "tm2" { 0x1400 } else { 0x1000 });
    if len == 0 || relocated + len > 65536 || (relocated < 0xd800 && relocated + len > 0xd000) {
        return None;
    }
    let mut out = Inventory { out: i, work: 2_000_000, timed: false };
    if matches!(ext, "mpt" | "mpd" | "md1" | "md2") {
        // Some MPT writers padded the last three tracks to the first track's length.
        mpt(b, start, len, ext == "mpd", &mut out)?;
    } else if ext == "rmt" {
        let block = b.get(..len + 6)?;
        if b.len() != len + 6 {
            if word(b, len + 6)? != end || word(b, len + 8)? + 1 + 10 != start + b.len() {
                return None;
            }
            let title = b.get(len + 10..)?;
            if title.is_empty() {
                return None;
            }
            out.out.album = title.iter().copied().take(127).take_while(|&c| c != 0).map(letter).collect();
        }
        rmt(block, start, &mut out)?;
    } else {
        if len + 6 != b.len() {
            return None;
        }
        match ext {
            "cmc" | "cm3" | "cmr" | "cms" | "dmc" => cmc(b, ext, &mut out)?,
            "dlt" if start == 0x2000 && matches!(b.len(), 0x2c06 | 0x2c07) => dlt(b, &mut out)?,
            "tmc" | "tm8" | "tm2" => theta(b, start, ext == "tm2", &mut out)?,
            _ => return None,
        }
    }
    out.timed.then_some(())
}

fn cmc(b: &[u8], ext: &str, out: &mut Inventory<'_>) -> Option<()> {
    let stereo = ext == "cms";
    if b.len() < if stereo { 0x406 } else { 0x306 } {
        return None;
    }
    let used = |i: usize| b[0x206 + i] < 0xb0 || b[0x25b + i] < 0x40 || b[0x2b0 + i] < 0x40;
    let last = (0..84).rfind(|&i| used(i) || stereo && used(i + 256)).unwrap_or(0);
    for first in 0..=last {
        if out.out.pieces.len() == MAX {
            break;
        }
        if first > 0 && !matches!(b[0x205 + first], 0x8f | 0xef) {
            continue;
        }
        let (mut pos, mut tempo, mut calls) = (first, b[0x19] as u32, 0u32);
        let (mut begin, mut end, mut left) = (0, 0, 0u8);
        // 1: control words only. 2: played. 3: played inside a finite repeat.
        let mut seen = [0u8; 85];
        let mut repeat = false;
        while pos < 85 {
            out.spend()?;
            if calls > 1_100_000 {
                return None;
            }
            if pos == end && left != 0 {
                for s in &mut seen {
                    if matches!(*s, 1 | 3) {
                        *s = 0;
                    }
                }
                left -= 1;
                pos = begin;
            }
            if seen[pos] != 0 {
                repeat = seen[pos] != 1;
                break;
            }
            seen[pos] = 1;
            let (a, x, y) = (b[0x206 + pos], b[0x25b + pos], b[0x2b0 + pos]);
            if [a, x, y].contains(&0xfe) {
                pos += 1;
                continue;
            }
            match a | if stereo { 7 } else { 15 } {
                0x87 | 0xa7 => (),
                0x8f => break,
                0x97 => {
                    if x < 128 {
                        calls = calls.checked_add(x as u32 + if y < 128 { y as u32 * 50 } else { 0 })?;
                    }
                }
                0x9f => {
                    pos = x as usize;
                    continue;
                }
                0xaf => {
                    pos = pos.wrapping_sub(x as usize);
                    continue;
                }
                0xbf => {
                    pos += x as usize;
                    continue;
                }
                0xcf if x < 128 => tempo = x as u32,
                0xcf => break,
                0xdf => {
                    begin = pos + 1;
                    end = begin + x as usize;
                    left = y.saturating_sub(1);
                }
                0xef => {
                    repeat = true;
                    break;
                }
                _ => {
                    for s in &mut seen {
                        if *s == 1 {
                            *s = if left > 0 { 3 } else { 2 };
                        }
                    }
                    calls = calls.checked_add(tempo * if ext == "cm3" { 48 } else { 64 })?;
                }
            }
            pos += 1;
        }
        out.song(calls, if ext == "dmc" { 156 } else { 312 }, repeat)?;
    }
    Some(())
}

fn dlt(b: &[u8], out: &mut Inventory<'_>) -> Option<()> {
    if b[6..].iter().all(|&v| v == 0) {
        return None;
    }
    let part = |p: usize, ch: usize| b[0x2006 + p + 256 * ch];
    let empty = |p| part(p, 0) >= 0x43 && (1..4).all(|ch| part(p, ch) >= 0x40);
    let mut seen = [false; 128];
    for mut pos in 0..128 {
        if out.out.pieces.len() == MAX {
            break;
        }
        if seen[pos] {
            continue;
        }
        while pos < 128 && !seen[pos] && empty(pos) {
            seen[pos] = true;
            pos += 1;
        }
        let (mut calls, mut tempo, mut repeat) = (0, 6, false);
        while pos < 128 {
            if seen[pos] {
                repeat = true;
                break;
            }
            seen[pos] = true;
            let value = b[0x2086 + pos];
            match part(pos, 0) {
                0x40 => break,
                _ if empty(pos) => break,
                0x41 => {
                    pos = value as usize;
                    continue;
                }
                0x42 => tempo = value as u32,
                _ => {
                    for row in 0..64 {
                        if (0..4).any(|ch| {
                            let pat = part(pos, ch) as usize;
                            let off = 6 + pat * 128 + row * 2;
                            pat < 64 && b[off] & 128 == 0 && b[off + 1] & 128 != 0
                        }) {
                            break;
                        }
                        calls += tempo;
                    }
                }
            }
            pos += 1;
        }
        if calls > 0 {
            out.song(calls, 312, repeat)?;
        }
    }
    Some(())
}

fn mpt(b: &[u8], base: usize, len: usize, double: bool, out: &mut Inventory<'_>) -> Option<()> {
    if b.len() < 0x1d0 {
        return None;
    }
    let mut addr = [0usize; 5];
    for (c, item) in addr[..4].iter_mut().enumerate() {
        *item = pair(b, 0x1c6 + c, 0x1ca + c)?;
    }
    addr[4] = (6..0xc6).step_by(2).find_map(|n| word(b, n).filter(|&v| v != 0)).unwrap_or(base + len);
    let stride = addr[1].checked_sub(addr[0])?;
    if addr[0] != base + 0x1ca
        || stride == 0
        || stride & 1 != 0
        || stride > 508
        || addr.windows(2).any(|w| w[0] > w[1])
        || addr[4] > base + len
    {
        return None;
    }
    let extra = if b.len() == len + 6 {
        0
    } else {
        if 0x1d0 + stride * 4 > b.len() {
            return None;
        }
        (0x1d0 + stride * 4) as i32 - (addr[4] + 6 - base) as i32
    };
    if b.len() as i32 - extra != len as i32 + 6 {
        return None;
    }
    let offset = |addr: usize| usize::try_from(addr as i32 + 6 - base as i32 + extra).ok();
    let mut used = [false; 256];
    let count = stride / 2;
    for mut pos in 0..count {
        if out.out.pieces.len() == MAX {
            break;
        }
        if used[pos] {
            continue;
        }
        let mut seen = [0u8; 256];
        let mut blank = [0i32; 4];
        let (mut calls, mut tempo, mut repeat) = (0, b[0x1cf] as u32, false);
        'sequence: while pos < count {
            if seen[pos] != 0 {
                repeat = seen[pos] == 2;
                break;
            }
            used[pos] = true;
            seen[pos] = 1;
            if *b.get(0x1d0 + pos * 2)? == 255 {
                pos = *b.get(0x1d1 + pos * 2)? as usize;
                continue;
            }
            let mut cursors = [0usize; 4];
            let mut skip = [0i32; 4];
            for ch in (0..4).rev() {
                let at = if extra != 0 { 0x1d0 + ch * stride } else { offset(addr[ch])? };
                let pat = *b.get(at + 2 * pos)?;
                if pat >= 64 {
                    break 'sequence;
                }
                let a = word(b, 0x46 + 2 * (pat as usize))?;
                if a != 0 {
                    cursors[ch] = offset(a)?;
                }
            }
            for s in &mut seen[..count] {
                if *s == 1 {
                    *s = 2;
                }
            }
            for _ in 0..b[0x1ce] {
                let mut last = false;
                for ch in (0..4).rev() {
                    let at = &mut cursors[ch];
                    skip[ch] -= 1;
                    if *at == 0 || skip[ch] >= 0 {
                        continue;
                    }
                    loop {
                        out.spend()?;
                        match next(b, at)? {
                            0..=0x3f | 0xfe => break,
                            0x40..=0x7f | 0xc0..=0xcf => (),
                            n @ 0x80..=0xbf => blank[ch] = (n - 0x80) as i32,
                            n @ 0xd0..=0xdf => tempo = (n - 0xcf) as u32,
                            _ => last = true,
                        }
                    }
                    skip[ch] = blank[ch];
                }
                calls += tempo;
                if last {
                    break;
                }
            }
            pos += 1;
        }
        if calls > 0 {
            out.song(calls, if double { 156 } else { 312 }, repeat)?;
        }
    }
    Some(())
}

fn theta_title(b: &[u8], starts: &[usize]) -> String {
    let mut name = String::new();
    for &start in starts {
        let s = &b[start..start + 30];
        let Some(end) = s.iter().rposition(|&c| c != b' ') else { continue };
        if !name.is_empty() {
            name.push_str(" | ");
        }
        for &byte in &s[..=end] {
            name.push(match byte & 127 {
                20 => '*',
                c @ (1 | 3 | 5 | 12 | 14 | 15 | 19) => (c + 96) as char,
                24 | 26 => 'z',
                c => letter(c),
            });
        }
    }
    name
}

fn theta(b: &[u8], base: usize, v2: bool, out: &mut Inventory<'_>) -> Option<()> {
    if b.len() < if v2 { 0x3a4 } else { 0x1d0 } || !(1..=4).contains(&b[0x25]) {
        return None;
    }
    let (control, stride, mut end) = if v2 {
        let mut first = 0xffff;
        for k in 0..=255 {
            let pat = pair(b, 0x106 + k, 0x206 + k)?;
            if pat != 0 {
                first = first.min(pat);
            }
            if k < 128 {
                let inst = pair(b, 0x86 + k, 0x306 + k)?;
                if inst != 0 {
                    first = first.min(inst);
                }
            }
        }
        let end = first.checked_sub(base + 0x380)?;
        if end + 0x386 >= b.len() {
            return None;
        }
        out.out.album = theta_title(b, &[0x27, 0x47, 0x67]);
        (918, 17, end)
    } else {
        let k = (0..64).find(|&k| b[0x66 + k] != 0)?;
        let end = pair(b, 0x26 + k, 0x66 + k)?.checked_sub(base + 0x1b0)?;
        if end + 437 >= b.len() {
            return None;
        }
        out.out.album = theta_title(b, &[6]);
        (437, 16, end)
    };
    let marker = |c: u8| c >= 128 || v2 && c == 0;
    loop {
        end = end.checked_sub(stride)?;
        if !marker(*b.get(control + end)?) {
            break;
        }
    }
    for mut pos in (0..=end).step_by(stride) {
        if out.out.pieces.len() == MAX {
            break;
        }
        if pos != 0 && !marker(b[control + pos - stride]) {
            continue;
        }
        let mut tempo = b[0x24] as u32 + 1;
        let mut calls = 0;
        let repeat = loop {
            let command = *b.get(control + pos)?;
            if marker(command) {
                break if v2 { command >= 128 } else { b[436 + pos] < 128 };
            }
            let mut cursors = [0usize; 8];
            let mut skip = [0i32; 8];
            for (ch, at) in cursors.iter_mut().enumerate() {
                let pat = b[control + pos - usize::from(v2) - 2 * ch] as usize;
                let addr = if v2 {
                    pair(b, 0x106 + pat, 0x206 + pat)?
                } else {
                    if pat >= 128 {
                        return None;
                    }
                    pair(b, 0xa6 + pat, 0x126 + pat)?
                };
                *at = (addr + 6).checked_sub(base)?;
            }
            for _ in 0..if v2 { command } else { 64 } {
                let mut last = false;
                for ch in (0..8).rev() {
                    skip[ch] -= 1;
                    if skip[ch] >= 0 {
                        continue;
                    }
                    let at = &mut cursors[ch];
                    loop {
                        out.spend()?;
                        let c = next(b, at)?;
                        if v2 {
                            match c {
                                0 | 0x40..=0x7f | 0xd0..=0xdf => *at += 1,
                                1..=0x3f => {
                                    if next(b, at)? >= 0x80 {
                                        *at += 1;
                                    }
                                }
                                0x80 => skip[ch] = next(b, at)? as i32,
                                0x81..=0xbf => (),
                                0xc0..=0xcf => {
                                    tempo = (c - 0xbf) as u32;
                                    continue;
                                }
                                0xe0..=0xef => *at += 2,
                                0xf0..=0xfe => skip[ch] = (c - 0xf0) as i32,
                                0xff => skip[ch] = 64,
                            }
                        } else {
                            match c {
                                0..=0x3f => *at += 1,
                                0x40..=0x7f => {
                                    let val = next(b, at)?;
                                    if val & 127 == 0 {
                                        last = true;
                                    } else {
                                        tempo = (val & 127) as u32 + 1;
                                    }
                                    if c != 0x40 || val >= 0x80 {
                                        *at += 1;
                                    }
                                }
                                0x80..=0xbf => continue,
                                _ => skip[ch] = (c - 0xbf) as i32,
                            }
                        }
                        if *at > b.len() {
                            return None;
                        }
                        break;
                    }
                }
                calls += tempo;
                if last {
                    break;
                }
            }
            pos += stride;
        };
        out.song(calls, if v2 { 312 / b[0x25] as u32 } else { 312 }, repeat)?;
    }
    Some(())
}

#[derive(Default, Copy, Clone)]
struct Voice {
    instrument: usize,
    started: u32,
    volume: i32,
    changed: u32,
}

// RMT scores can terminate before the last instrument falls silent, or
// contain trailing empty rows. Measure the release using the chip's volume
// quantization and the instrument's loop and slide.
fn tail(b: &[u8], base: usize, bank: usize, v: Voice, second: bool) -> Option<u32> {
    let ptr = word(b, bank + 2 * v.instrument)?;
    if ptr < 256 {
        return Some(0);
    }
    let env = b.get(ptr.checked_sub(base)? + 6..)?;
    let speed = b[12] as u32;
    let mut tick = (v.changed - v.started) * speed;
    let mut last = tick;
    let mut at = *env.first()? as usize + 1 + tick as usize * 3;
    let end = *env.get(2)? as usize + 3;
    let back = *env.get(3)? as usize;
    if back >= end {
        return Some(0);
    }
    let depth = *env.get(6)? as i32;
    let floor = *env.get(7)? as i32;
    let audible = |p: usize, vol: i32| -> Option<bool> {
        const LIMIT: [u8; 16] = [16, 8, 4, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1];
        let level = (*env.get(p)? >> if second { 4 } else { 0 }) & 15;
        Some(level >= LIMIT[vol as usize])
    };
    if at >= end {
        at = (at - end) % (end - back) + back;
    } else {
        while at < end {
            tick += 1;
            if audible(at, v.volume)? {
                last = tick;
            }
            at += 3;
        }
    }
    if depth == 0 {
        return Some(last / speed);
    }
    let (mut volume, mut slide, mut quiet) = (v.volume, 128, false);
    loop {
        if at >= end {
            if quiet {
                break;
            }
            quiet = true;
            at = back;
        }
        tick += 1;
        if audible(at, volume)? {
            last = tick;
            quiet = false;
        }
        at += 3;
        slide -= depth;
        if slide < 0 {
            slide += 256;
            volume -= 1;
            if volume <= floor {
                break;
            }
        }
    }
    Some(last / speed)
}

fn rmt(b: &[u8], base: usize, out: &mut Inventory<'_>) -> Option<()> {
    if b.get(6..9)? != b"RMT" || *b.get(13)? != 1 || !(1..=4).contains(&b[12]) {
        return None;
    }
    let width = match b[9] {
        b'4' => 4,
        b'8' => 8,
        _ => return None,
    };
    let pointer = |at| word(b, at)?.checked_sub(base)?.checked_add(6);
    let (bank, lo, hi, order) = (pointer(14)?, pointer(16)?, pointer(18)?, pointer(20)?);
    if bank < 22 || lo < bank || lo % 2 != 0 || hi < lo || hi + (hi - lo) > order || order >= b.len() {
        return None;
    }
    let mut bytes = b.len() - order;
    if width == 8 && bytes & 4 != 0 && b[b.len() - 4] == 0xfe {
        bytes += 4;
    }
    if bytes % width != 0 || bytes / width >= 256 {
        return None;
    }
    let count = bytes / width;
    let mut used = [false; 256];
    for mut pos in 0..count {
        if out.out.pieces.len() == MAX {
            break;
        }
        if used[pos] {
            continue;
        }
        let (mut tempo, mut frames, mut repeat) = (b[11] as u32, 0u32, false);
        let mut seen = [0u8; 256];
        let mut voices = [Voice::default(); 8];
        while pos < count {
            if seen[pos] != 0 {
                repeat = seen[pos] == 2;
                break;
            }
            seen[pos] = 1;
            used[pos] = true;
            let first = order + width * pos;
            if *b.get(first)? == 0xfe {
                pos = *b.get(first + 1)? as usize;
                continue;
            }
            let mut cursors = [0usize; 8];
            let mut skip = [0i32; 8];
            for ch in 0..width {
                let p = *b.get(first + ch)? as usize;
                if p == 255 {
                    skip[ch] = 256;
                    continue;
                }
                if lo + p >= hi || hi + p >= order {
                    return None;
                }
                let ptr = pair(b, lo + p, hi + p)?.checked_sub(base)? + 6;
                if ptr >= b.len() {
                    return None;
                }
                cursors[ch] = ptr;
            }
            let begin = cursors;
            for s in &mut seen[..count] {
                if *s == 1 {
                    *s = 2;
                }
            }
            'rows: for _ in 0..b[10] {
                for ch in 0..width {
                    skip[ch] -= 1;
                    if skip[ch] > 0 {
                        continue;
                    }
                    let at = &mut cursors[ch];
                    loop {
                        out.spend()?;
                        let c = next(b, at)?;
                        if c & 63 < 62 {
                            let value = c as usize + 256 * next(b, at)? as usize;
                            let v = &mut voices[ch];
                            if c & 63 != 61 {
                                v.instrument = value >> 10;
                                v.started = frames;
                            }
                            v.volume = ((value >> 6) & 15) as i32;
                            v.changed = frames;
                            break;
                        }
                        if c & 63 == 62 {
                            skip[ch] = if c == 62 { next(b, at)? as i32 } else { (c >> 6) as i32 };
                            break;
                        }
                        match c {
                            0x3f | 0x7f => tempo = next(b, at)? as u32,
                            0xbf => *at = begin[ch] + *b.get(*at)? as usize,
                            _ => break 'rows,
                        }
                    }
                }
                frames += tempo;
            }
            pos += 1;
        }
        let mut end = 0;
        for (ch, v) in voices[..width].iter().copied().enumerate() {
            end = end.max(v.started + tail(b, base, bank, v, ch >= 4)?);
        }
        if frames > end + 100 {
            repeat = false;
        }
        frames = frames.min(end);
        if frames != 0 {
            out.song(frames, 312, repeat)?;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmc_inventory_and_finite_stop() {
        let mut b = [0u8; 0x306];
        b[..6].copy_from_slice(&[0xff, 0xff, 0, 0x40, 0xff, 0x42]);
        b[0x19] = 1;
        b[0x206..0x305].fill(255);
        b[0x206..0x20a].copy_from_slice(&[0, 0xef, 0, 0x8f]);
        for (ext, first, second) in [("CMC", 10566, 1283), ("cm3", 9924, 962), ("Dmc", 9282, 641)] {
            let name = format!("test.{ext}");
            let i = crate::probe(&mut &b[..], &name).unwrap();
            assert_eq!(i.codec, Some(Codec::Render));
            assert_eq!(i.rate, 44100);
            assert_eq!(i.pieces.len(), 2);
            assert_eq!((i.pieces[0].ms, i.pieces[1].ms), (first, second));
        }
        assert!(crate::probe(&mut &b[..], "test.cms").is_err());
        b[0x19] = 0;
        assert!(crate::probe(&mut &b[..], "test.cmc").is_err());
    }

    #[test]
    fn no_spurious_modules_from_empty_blocks() {
        let mut b = [0u8; 0x2c06];
        b[..6].copy_from_slice(&[0xff, 0xff, 0, 0x20, 0xff, 0x4b]);
        for ext in ["cmc", "cm3", "cmr", "cms", "dmc", "dlt", "mpt", "mpd", "md1", "md2", "tmc", "tm8", "tm2", "rmt"] {
            assert!(scan(&b, ext, &mut Info::default()).is_none(), "{ext}");
        }
        b[0x2006..0x2406].fill(0x40);
        assert!(scan(&b, "dlt", &mut Info::default()).is_none());
    }

    #[test]
    #[ignore = "needs diagnostics from codec/render/atari/verify.py --vectors"]
    fn native_vectors() {
        let dir = std::path::PathBuf::from(std::env::var("FT_ATARI_VECTORS").unwrap());
        let manifest = std::fs::read_to_string(dir.join("manifest.txt")).unwrap();
        let mut checked = 0;
        for line in manifest.lines() {
            let mut fields = line.split_ascii_whitespace();
            let name = fields.next().unwrap();
            let mut number = || fields.next().unwrap().parse::<usize>().unwrap();
            let (track, count, frames) = (number(), number(), number());
            let b = std::fs::read(dir.join(name)).unwrap();
            let result = crate::probe(&mut &b[..], name);
            if count == 0 {
                assert!(result.is_err(), "{name} accepted");
                continue;
            }
            let info = result.unwrap_or_else(|e| panic!("{name}: {e:?}"));
            assert_eq!(info.codec, Some(Codec::Render), "{name}");
            assert_eq!(info.rate, 44100, "{name}");
            assert_eq!(count, info.pieces.len().max(1), "{name}");
            let ms = if count > 1 { info.pieces[track - 1].ms } else { info.ms };
            assert_eq!(frames as u64, u64::from(ms) * 44100 / 1000, "{name} #{track}");
            if name.ends_with(".rmt") {
                assert_eq!(info.album, "Probe");
            }
            if name.ends_with(".tm2") {
                assert_eq!(info.title, "Probe | Probe | Probe");
            }
            checked += 1;
        }
        assert!(checked >= 30);
    }
}
