// SPDX-License-Identifier: MIT
//! NTT DoCoMo MFi melody tracks. Only ordinary note/control streams can
//! address the built-in GM renderer. Machine-specific audio is rejected.
use super::*;

#[derive(Clone, Copy)]
struct Raw {
    tick: u32,
    serial: u16,
    track: u8,
    op: u8, // note family is 0..=62, controls are 0x80..=0xef
    value: u8,
    gate: u8,
    attr: u8,
}

fn track(data: &[u8], index: u8, version: u8, attr: bool, raw: &mut Vec<Raw>) -> Res<()> {
    let mut r = Reader(data);
    let (mut tick, mut high) = (0u32, 0u32);
    while !r.0.is_empty() {
        let delta = high + u32::from(r.byte()?);
        high = 0;
        tick = tick.checked_add(delta).ok_or(Error::TooBig)?;
        if tick > 2_448_000 || raw.len() >= MAX_EVENTS {
            return Err(Error::TooBig);
        }
        let status = r.byte()?;
        let mut ev = Raw { tick, serial: raw.len() as u16, track: index, op: 0, value: 0, gate: 0, attr: 252 };
        if status & 63 == 63 {
            if status != 255 {
                return Err(UNSUPPORTED);
            }
            ev.op = r.byte()?;
            if !(0x80..=0xef).contains(&ev.op) {
                return Err(UNSUPPORTED);
            }
            ev.value = r.byte()?;
            if ev.op == 0xdc {
                if version < 3 {
                    return Err(UNSUPPORTED);
                }
                high = u32::from(ev.value) << 8;
                continue;
            }
        } else {
            ev.op = status & 63;
            ev.value = status >> 6;
            ev.gate = r.byte()?;
            if attr {
                ev.attr = r.byte()?;
            }
        }
        raw.try_reserve(1).map_err(|_| Error::NoMemory)?;
        raw.push(ev);
        if ev.op == 0xdf {
            return if r.0.is_empty() { Ok(()) } else { Err(BAD) };
        }
    }
    Err(Error::Short)
}

#[derive(Clone, Copy)]
struct Lane {
    bank: u8,
    program: u8,
    last_patch: Option<u8>,
    drum: bool,
    output: Option<u8>,
    level: u8,
    coarse: u8,
    fine: u8,
}

impl Lane {
    const NEW: Self =
        Self { bank: 0, program: 0, last_patch: None, drum: false, output: None, level: 63, coarse: 32, fine: 32 };

    fn output(&mut self, used: &mut u16, score: &mut Score, tick: u32, volume: u8) -> Res<u8> {
        if let Some(out) = self.output {
            return Ok(out);
        }
        let ch = if self.drum {
            if *used & (1 << 9) != 0 {
                return Err(UNSUPPORTED);
            }
            9
        } else {
            (0..16).find(|&ch| ch != 9 && *used & (1 << ch) == 0).ok_or(UNSUPPORTED)?
        };
        self.output = Some(ch);
        *used |= 1 << ch;
        score.push(tick, 0xb0 | ch, 7, self.level * 2)?;
        score.push(tick, 0xb0 | ch, 11, volume)?;
        Ok(ch)
    }

    fn patch(&mut self, score: &mut Score, tick: u32, out: u8) -> Res<()> {
        // MFi 1's standard preset palette, then the two 64-program GM banks.
        // Reject unidentified native FM/PCM banks instead of truncating them.
        let patch = match (self.drum, self.bank) {
            (true, 0..=3) => 0,
            (false, 0 | 1) => *[0, 9, 16, 24, 13, 74].get(usize::from(self.program)).ok_or(UNSUPPORTED)?,
            (false, 2 | 3) => ((self.bank & 1) << 6) | self.program,
            _ => return Err(UNSUPPORTED),
        };
        if self.last_patch != Some(patch) {
            score.push(tick, 0xc0 | out, patch, 0)?;
            self.last_patch = Some(patch);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Tempo {
    at: u32,
    bpm: u8,
    base: u16,
}
impl Tempo {
    const INITIAL: Self = Self { at: 0, bpm: 125, base: 48 };
    fn span(self, end: u32) -> Res<u64> {
        let ticks = end.checked_sub(self.at).ok_or(BAD)?;
        let divisor = u64::from(self.base) * u64::from(self.bpm);
        Ok((u64::from(ticks) * u64::from(RATE) * 60 * 65536 + divisor / 2) / divisor)
    }
}

// Keep gates in raw ticks until every tempo segment is known. A tempo
// change in track zero affects notes already sounding on all other tracks.
fn clock(score: &mut Score, tempos: &[Tempo]) -> Res<()> {
    score.order();
    let (mut time, mut segment, mut next) = (0u64, Tempo::INITIAL, 0);
    let mut stamp = |tick: u32| -> Res<u32> {
        while next < tempos.len() && tempos[next].at <= tick {
            time += segment.span(tempos[next].at)?;
            segment = tempos[next];
            next += 1;
        }
        let frames = (time + segment.span(tick)? + 32768) >> 16;
        if frames > u64::from(MAX_FRAMES) {
            return Err(Error::TooBig);
        }
        Ok(frames as u32)
    };
    for e in &mut score.events {
        score.end = score.end.max(e.at);
        e.at = stamp(e.at)?;
    }
    score.end = stamp(score.end)?;
    Ok(())
}

#[derive(Default, Clone, Copy)]
struct Repeat {
    index: usize,
    start: u32,
    left: Option<u8>,
}

fn arrange(score: &mut Score, raw: &mut [Raw], version: u8) -> Res<()> {
    raw.sort_unstable_by_key(|e| (e.tick, e.serial));
    let mut lanes = [Lane::NEW; 16];
    let mut map = core::array::from_fn::<_, 16, _>(|i| i);
    let mut used = 0u16;
    let mut master = 127u8;
    let mut tempo = Tempo::INITIAL;
    let mut changes = Vec::new();
    let mut off: Vec<u16> = ft_base::room::zeros(16 * 128)?;
    let mut loops = [None::<Repeat>; 4];
    let (mut index, mut extra, mut budget) = (0usize, 0u32, 65536usize);
    while let Some(ev) = raw.get(index) {
        if budget == 0 {
            return Err(Error::TooBig);
        }
        budget -= 1;
        index += 1;
        let tick = ev.tick + extra;
        if tick > 2_448_000 {
            return Err(Error::TooBig);
        }
        score.end = score.end.max(tick);
        let value = ev.value;
        let track = usize::from(ev.track) * 4;
        if ev.op <= 62 {
            if ev.gate == 0 {
                continue;
            }
            let lane = &mut lanes[map[track + usize::from(value)]];
            let ch = lane.output(&mut used, score, tick, master)?;
            lane.patch(score, tick, ch)?;
            let transpose = [0, 12, -24, -12][usize::from(ev.attr & 3)];
            let key = (i16::from(ev.op) + if lane.drum { 35 } else { 45 } + transpose) as u8;
            let end = tick + u32::from(ev.gate);
            let last = &mut off[usize::from(ch) * 128 + usize::from(key)];
            // A repeat inside an open gate extends it without a second attack.
            if *last > 0 && score.events[*last as usize].at > tick {
                score.events[*last as usize].at = end;
            } else {
                score.note(tick, end, ch, key, (ev.attr >> 2) * 2 + 1)?;
                *last = (score.events.len() - 1) as u16;
            }
            continue;
        }

        match ev.op {
            0xde | 0xdf => (), // NOP, EOT
            0xc0..=0xcf | 0xbc if track == 0 => {
                if ev.op == 0xbc {
                    if version < 2 || value > 127 {
                        return Err(UNSUPPORTED);
                    }
                    tempo.bpm = (i16::from(tempo.bpm) + i16::from(value) - 64).clamp(20, 255) as u8;
                } else {
                    let shift = ev.op & 7;
                    if shift == 7 {
                        return Err(BAD);
                    }
                    tempo.base = (if ev.op & 8 == 0 { 6 } else { 15 }) << shift;
                    tempo.bpm = value.max(20);
                }
                tempo.at = tick;
                if changes.len() >= 4096 {
                    return Err(Error::TooBig);
                }
                changes.try_reserve(1).map_err(|_| Error::NoMemory)?;
                changes.push(tempo);
            }
            0xb0 | 0xbd if version >= 2 && track == 0 && value <= 127 => {
                master =
                    if ev.op == 0xb0 { value } else { (i16::from(master) + i16::from(value) - 64).clamp(0, 127) as u8 };
                for ch in 0..16 {
                    if used & (1 << ch) != 0 {
                        score.push(tick, 0xb0 | ch, 11, master)?;
                    }
                }
            }
            0xba if version >= 2 && track == 0 && value < 128 => {
                let lane = &mut lanes[usize::from(value >> 3)];
                let mode = value & 7;
                if mode > 1 || lane.output.is_some() && lane.drum != (mode == 1) {
                    return Err(UNSUPPORTED);
                }
                lane.drum = mode == 1;
            }
            0xdd if version >= 2 && track == 0 => {
                let slot = &mut loops[usize::from(value >> 6)];
                match value & 3 {
                    0 => *slot = Some(Repeat { index, start: ev.tick, left: None }),
                    1 => {
                        let r = slot.as_mut().ok_or(BAD)?;
                        let count = (value >> 2) & 15;
                        if count == 0 || r.start >= ev.tick {
                            return Err(UNSUPPORTED);
                        }
                        let left = r.left.get_or_insert(count);
                        if *left > 0 {
                            *left -= 1;
                            extra += ev.tick - r.start;
                            index = r.index;
                        } else {
                            *slot = None;
                        }
                    }
                    _ => return Err(UNSUPPORTED),
                }
            }
            0xe0..=0xea => {
                let local = track + usize::from(value >> 6);
                let x = value & 63;
                if ev.op == 0xe5 && version >= 2 && x < 16 {
                    map[local] = usize::from(x);
                    continue;
                }
                let lane = &mut lanes[map[local]];
                match ev.op {
                    0xe0 => {
                        lane.program = x;
                        continue;
                    }
                    0xe1 if version >= 2 => {
                        lane.bank = x;
                        continue;
                    }
                    _ => (),
                }
                let ch = lane.output(&mut used, score, tick, master)?;
                match ev.op {
                    0xe2 | 0xe6 => {
                        lane.level = if ev.op == 0xe2 {
                            x
                        } else {
                            (i16::from(lane.level) + i16::from(x) - 32).clamp(0, 63) as u8
                        };
                        score.push(tick, 0xb0 | ch, 7, lane.level * 2)?;
                    }
                    0xe3 if version >= 2 => score.push(tick, 0xb0 | ch, 10, x * 2)?,
                    0xe4 | 0xe8 | 0xe9 if version >= 3 => {
                        if ev.op == 0xe4 {
                            lane.coarse = x;
                        } else {
                            lane.fine = x;
                        }
                        if ev.op != 0xe9 {
                            let bend = (32 * u16::from(lane.coarse) + u16::from(lane.fine)) * 8;
                            let bend = bend.saturating_sub(256).min(16383);
                            score.push(tick, 0xe0 | ch, (bend & 127) as u8, (bend >> 7) as u8)?;
                        }
                    }
                    0xe7 if version >= 3 && x <= 24 => {
                        for (cc, val) in [(101, 0), (100, 0), (6, x), (101, 127), (100, 127)] {
                            score.push(tick, 0xb0 | ch, cc, val)?;
                        }
                    }
                    _ => return Err(UNSUPPORTED),
                }
            }
            _ => return Err(UNSUPPORTED),
        }
    }
    if loops.iter().any(Option::is_some) {
        return Err(BAD);
    }
    clock(score, &changes)
}

pub(super) fn read(score: &mut Score, data: &[u8]) -> Res<()> {
    let mut body = Reader(data);
    let len = body.short()?;
    let mut header = Reader(body.bytes(usize::from(len))?);
    let (major, minor, tracks) = (header.byte()?, header.byte()?, header.byte()?);
    if major != 1 || !matches!(minor, 1 | 2) || !(1..=4).contains(&tracks) {
        return Err(UNSUPPORTED);
    }
    let mut attr = None;
    let mut version = None;
    while !header.0.is_empty() {
        let id = header.bytes(4)?;
        let n = usize::from(header.short()?);
        let val = header.bytes(n)?;
        match id {
            b"vers" if version.is_none() && matches!(val, b"0100" | [b'0', b'2'..=b'5', b'0', b'0' | b'1']) => {
                version = Some(val[1] - b'0');
            }
            b"note" if attr.is_none() && matches!(val, [0, 0 | 1]) => attr = Some(val[1] == 1),
            b"titl" => score.title = label(val, Charset::Cp932)?,
            b"auth" => score.artist = label(val, Charset::Cp932)?,
            b"cuep" if n == 4 * usize::from(tracks) && val.iter().all(|&x| x == 0) => (),
            b"sorc" | b"prot" | b"copy" | b"date" | b"code" | b"supt" | b"exst" => (),
            _ => return Err(UNSUPPORTED),
        }
    }
    let version = version.ok_or(BAD)?;
    if !(1..=5).contains(&version) || version == 1 && (tracks != 1 || attr == Some(true)) {
        return Err(UNSUPPORTED);
    }
    let mut raw = Vec::new();
    for i in 0..tracks {
        let (tag, data) = body.chunk()?;
        if tag != b"trac" {
            return Err(UNSUPPORTED);
        }
        track(data, i, version, attr.unwrap_or(false), &mut raw)?;
    }
    if !body.0.is_empty() {
        return Err(BAD);
    }
    arrange(score, &mut raw, version)
}
