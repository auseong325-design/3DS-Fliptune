// SPDX-License-Identifier: MIT
//! A bounded event pass. Track commands run in tick order; note ends and
//! parameter changes use the same tempo map, including notes across a change.
use super::*;

const UNSUPPORTED: Error = Error::Unsupported("NintendoWare sequence command");
const WORK: usize = 262144;

pub(super) struct Input<'a> {
    pub(super) bytes: &'a [u8],
    pub(super) big: bool,
    pub(super) pos: usize,
}
impl Input<'_> {
    pub(super) fn byte(&mut self) -> Res<u8> {
        let x = *self.bytes.get(self.pos).ok_or(Error::Short)?;
        self.pos += 1;
        Ok(x)
    }
    pub(super) fn word(&mut self, n: usize) -> Res<u32> {
        let mut v = 0;
        for i in 0..n {
            let shift = if self.big { n - 1 - i } else { i };
            v |= (self.byte()? as u32) << (8 * shift);
        }
        Ok(v)
    }
    pub(super) fn vl(&mut self) -> Res<u32> {
        let mut v = 0;
        for _ in 0..4 {
            let b = self.byte()?;
            v = v * 128 + (b & 127) as u32;
            if b < 128 {
                return Ok(v);
            }
        }
        Err(MALFORMED)
    }
}

#[derive(Clone, Copy)]
pub(super) struct Tempo {
    pub(super) tick: u32,
    pub(super) frame: f64,
    pub(super) speed: f64,
}
pub(super) fn frames(changes: &[Tempo], tick: u32) -> Res<f64> {
    let i = changes.partition_point(|t| t.tick <= tick);
    let p = changes[i - 1];
    let v = p.frame + p.speed * (tick - p.tick) as f64;
    if v > MAX_FRAMES as f64 {
        return Err(Error::TooBig);
    }
    Ok(v)
}
pub(super) fn when(changes: &[Tempo], tick: u32) -> Res<u32> {
    Ok((frames(changes, tick)? + 0.5) as u32)
}

#[derive(Clone, Copy)]
struct Lane {
    tick: u32,
    pc: usize,
    live: bool,
    bank: u8,
    program: u16,
    wait: bool,
    transpose: i8,
    pan: u8,
    volume: u8,
    expression: u8,
    bend: i8,
    range: u8,
    shape: [u8; 5],
    variables: [i16; 16],
    condition: bool,
    stack: [(usize, u8, bool); 8],
    depth: u8,
    cycles: u32,
    last: Option<(usize, u32)>,
}
impl Lane {
    fn new(tick: u32, pc: usize) -> Self {
        Self {
            tick,
            pc,
            live: true,
            bank: 0,
            program: 0,
            wait: true,
            transpose: 0,
            pan: 64,
            volume: 127,
            expression: 127,
            bend: 0,
            range: 2,
            shape: [255; 5],
            variables: [-1; 16],
            condition: true,
            stack: [(0, 0, false); 8],
            depth: 0,
            cycles: 0,
            last: None,
        }
    }
    fn advance(&mut self, n: u32) -> Res<()> {
        self.tick = self.tick.checked_add(n).filter(|&v| v <= MAX_FRAMES).ok_or(Error::TooBig)?;
        Ok(())
    }
    fn push(&mut self, pc: usize, n: u8, looping: bool) -> Res<()> {
        *self.stack.get_mut(self.depth as usize).ok_or(Error::TooBig)? = (pc, n, looping);
        self.depth += 1;
        Ok(())
    }
    fn back(&mut self, p: usize) -> Res<()> {
        if let Some((old, tick)) = self.last {
            if old == p && tick == self.tick {
                return Err(MALFORMED);
            }
        }
        self.last = Some((p, self.tick));
        self.cycles += 1;
        Ok(())
    }
    fn control(&self, score: &mut Score, idx: usize, tick: u32, master: u8) -> Res<()> {
        let n = score.controls.len();
        if n >= MAX_NOTES {
            return Err(Error::TooBig);
        }
        let gain = (self.volume as f32 * self.expression as f32 * master as f32) / (127. * 127. * 127.);
        let pitch = libm::exp2f(self.bend as f32 * self.range as f32 / (128. * 12.));
        score.controls.try_reserve(1).map_err(|_| Error::NoMemory)?;
        score.controls.push(Control {
            at: tick,
            track: idx as u8,
            pan: self.pan as i16 - 64,
            gain,
            pitch,
            order: n as u16,
        });
        Ok(())
    }
    fn variable<'a>(&'a mut self, vars: &'a mut [i16; 32], i: u8) -> Res<&'a mut i16> {
        match i {
            0..=31 => Ok(&mut vars[i as usize]),
            32..=47 => Ok(&mut self.variables[i as usize - 32]),
            _ => Err(MALFORMED),
        }
    }
}

fn random(seed: &mut u32, lo: i32, hi: i32) -> Res<i32> {
    if hi < lo {
        return Err(MALFORMED);
    }
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    Ok(lo + ((*seed >> 16) as i64 * (hi - lo + 1) as i64 / 65536) as i32)
}

fn extended(t: &mut Lane, vars: &mut [i16; 32], seed: &mut u32, op: u8, idx: u8, v: i16) -> Res<()> {
    let x = t.variable(vars, idx)?;
    let a = *x;
    match op {
        0x80 => *x = v,
        0x81 => *x = a.wrapping_add(v),
        0x82 => *x = a.wrapping_sub(v),
        0x83 => *x = a.wrapping_mul(v),
        0x84 if v != 0 => *x = a.wrapping_div(v),
        0x85 => {
            *x = if v >= 0 {
                if v >= 16 {
                    0
                } else {
                    a << v
                }
            } else {
                a >> v.unsigned_abs().min(15)
            }
        }
        0x86 => *x = random(seed, v.min(0) as i32, v.max(0) as i32)? as i16,
        0x87 => *x &= v,
        0x88 => *x |= v,
        0x89 => *x ^= v,
        0x8a => *x = !v,
        0x8b if v != 0 => *x = a.wrapping_rem(v),
        0x90 => t.condition = a == v,
        0x91 => t.condition = a >= v,
        0x92 => t.condition = a > v,
        0x93 => t.condition = a <= v,
        0x94 => t.condition = a < v,
        0x95 => t.condition = a != v,
        _ => return Err(UNSUPPORTED),
    }
    Ok(())
}

#[inline]
pub(super) fn sequence(
    data: &Data,
    entry: u32,
    level: u8,
    beside: Option<&dyn Beside>,
    mut instrument: impl FnMut(u8, u16, u8, u8) -> Res<Region>,
) -> Res<Score> {
    parse_score(data, entry, level, beside, &mut instrument)
}

// File and archive sources use the same event parser. Resolve instruments before playback.
#[inline(never)]
fn parse_score(
    data: &Data,
    entry: u32,
    level: u8,
    beside: Option<&dyn Beside>,
    instrument: &mut dyn FnMut(u8, u16, u8, u8) -> Res<Region>,
) -> Res<Score> {
    let base = if data.family == b'R' {
        let p = data.word(0)?.checked_sub(8).ok_or(MALFORMED)? as usize;
        if p < 4 {
            return Err(MALFORMED);
        }
        p
    } else {
        0
    };
    // The 3DS section directory is little endian, but command operands
    // are big endian. Only little-endian FSEQ changes the command order.
    let mut input =
        Input { bytes: data.b.get(base..).ok_or(Error::Short)?, big: data.family != b'F' || data.big, pos: 0 };
    let mut score = Score::default();
    let mut changes = Vec::<Tempo>::new();
    changes.try_reserve(1).map_err(|_| Error::NoMemory)?;
    changes.push(Tempo { tick: 0, frame: 0., speed: RATE as f64 / 96. });
    let (mut bpm, mut division) = (120u32, 48u32);
    let mut lanes = Vec::new();
    lanes.try_reserve_exact(16).map_err(|_| Error::NoMemory)?;
    lanes.resize(16, Lane { live: false, ..Lane::new(0, 0) });
    lanes[0] = Lane::new(0, entry as usize);
    let mut mask = 0xffff;
    let mut vars = [-1; 32];
    let mut master = 127;
    let mut seed = 0x85ac3271;
    let mut commands = 0;
    while let Some((idx, &state)) = lanes.iter().enumerate().filter(|(_, t)| t.live).min_by_key(|(_, t)| t.tick) {
        let mut t = state;
        let tick = t.tick;
        let now = when(&changes, tick)?;
        if score.fade.is_some_and(|fade| now >= fade + 8 * RATE) {
            break;
        }
        if score.fade.is_none() && lanes.iter().all(|v| !v.live || v.cycles >= 2) {
            score.fade = Some(now);
        }
        if commands >= WORK {
            return Err(Error::TooBig);
        }
        if commands % 2048 == 0 {
            if beside.is_some_and(|s| s.cancelled()) {
                return Err(Error::Stopped);
            }
        }
        commands += 1;
        input.pos = t.pc;
        let mut op = input.byte()?;
        let conditional = op == 0xa2;
        if conditional {
            op = input.byte()?;
        }
        let run = !conditional || t.condition;
        let mode = op;
        if mode == 0xa0 || mode == 0xa1 {
            op = input.byte()?;
        }
        let extra = match op {
            0..=127 | 0x88 => input.byte()?,
            0xf0 => input.byte()?,
            _ => 0,
        };
        let variable = if op == 0xf0 { input.byte()? } else { 0 };
        let value = match mode {
            0xa0 => {
                let lo = input.word(2)? as i16 as i32;
                let hi = input.word(2)? as i16 as i32;
                if run {
                    random(&mut seed, lo, hi)?
                } else {
                    0
                }
            }
            0xa1 => *t.variable(&mut vars, input.byte()?)? as i32,
            _ => match op {
                0..=0x81 => input.vl()? as i32,
                0x88..=0x8a => input.word(3)? as i32,
                0xb0..=0xb6 | 0xbd..=0xdf => input.byte()? as i32,
                0xe0 | 0xe1 | 0xe3 | 0xe4 | 0xfe => input.word(2)? as i32,
                0xf0 if matches!(extra,0x80..=0x8b|0x90..=0x95) => input.word(2)? as i16 as i32,
                0xfb..=0xfd | 0xff => 0,
                _ => return Err(UNSUPPORTED),
            },
        };
        let mut next = input.pos;
        let byte = value as u8;
        let mut update = false;
        if run {
            match op {
                0..=127 => {
                    if extra > 127 || value <= 0 {
                        return Err(UNSUPPORTED);
                    }
                    let key = (op as i16 + t.transpose as i16).clamp(0, 127) as u8;
                    if extra > 0 {
                        let mut region = instrument(t.bank, t.program, key, extra)?;
                        for (x, &override_value) in region.curve.iter_mut().zip(&t.shape) {
                            if override_value != 255 {
                                *x = override_value;
                            }
                        }
                        let ratio = region.pitch * libm::exp2f((key as f32 - region.root as f32) / 12.);
                        let gain = (extra as f32 * region.level as f32 * level as f32) / (127. * 127. * 127.);
                        let off = tick.checked_add(value as u32).ok_or(Error::TooBig)?;
                        score.push(Note {
                            at: tick,
                            off,
                            region,
                            ratio,
                            gain,
                            pan: region.pan as i16,
                            track: idx as u8,
                        })?;
                    }
                    if t.wait {
                        t.advance(value as u32)?;
                    }
                }
                0x80 if value >= 0 => t.advance(value as u32)?,
                0x81 if (0..=65535).contains(&value) => t.program = value as u16,
                0x88 if extra < 16 && mask & (1 << extra) != 0 && value >= 0 => {
                    let k = extra as usize;
                    if k == idx || lanes[k].live {
                        return Err(UNSUPPORTED);
                    }
                    lanes[k] = Lane::new(tick, value as usize);
                    lanes[k].control(&mut score, k, tick, master)?;
                }
                0x89 if value >= 0 => {
                    next = value as usize;
                    if !conditional && next <= t.pc {
                        t.back(t.pc)?;
                    }
                }
                0x8a if value >= 0 => {
                    t.push(next, 0, false)?;
                    next = value as usize;
                }
                0xb0 | 0xe1 => {
                    if op == 0xb0 {
                        division = value as u32;
                    } else {
                        bpm = value as u32;
                    }
                    if !(1..=1024).contains(&bpm) || !(1..=255).contains(&division) {
                        return Err(MALFORMED);
                    }
                    let tempo = Tempo {
                        tick,
                        frame: frames(&changes, tick)?,
                        speed: RATE as f64 * 60. / (bpm * division) as f64,
                    };
                    if changes.last().is_some_and(|x| x.tick == tick) {
                        changes.pop();
                    }
                    if changes.len() >= 4096 {
                        return Err(Error::TooBig);
                    }
                    changes.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    changes.push(tempo);
                }
                0xb1 if byte <= 127 || byte == 255 => t.shape[3] = byte,
                0xb6 if byte < 4 => t.bank = byte,
                0xc0 if byte <= 127 => {
                    t.pan = byte;
                    update = true;
                }
                0xc1 if byte <= 127 => {
                    t.volume = byte;
                    update = true;
                }
                0xc2 if byte <= 127 => {
                    master = byte;
                    for (k, lane) in lanes.iter().enumerate().filter(|(_, lane)| lane.live) {
                        lane.control(&mut score, k, tick, master)?;
                    }
                }
                0xc3 => t.transpose = byte as i8,
                0xc4 => {
                    t.bend = byte as i8;
                    update = true;
                }
                0xc5 if byte <= 48 => {
                    t.range = byte;
                    update = true;
                }
                0xc7 if byte <= 1 => t.wait = byte != 0,
                0xd0..=0xd3 if byte <= 127 || byte == 255 => {
                    t.shape[if op == 0xd3 { 4 } else { (op - 0xd0) as usize }] = byte
                }
                0xd4 => t.push(next, byte, true)?,
                0xd5 if byte <= 127 => {
                    t.expression = byte;
                    update = true;
                }
                0xf0 => extended(&mut t, &mut vars, &mut seed, extra, variable, value as i16)?,
                0xfb => t.shape = [255; 5],
                0xfc | 0xfd => {
                    if t.depth == 0 {
                        return Err(MALFORMED);
                    }
                    let i = t.depth as usize - 1;
                    let (start, n, looping) = t.stack[i];
                    if looping != (op == 0xfc) {
                        return Err(MALFORMED);
                    }
                    if looping && n != 1 {
                        if n == 0 {
                            t.back(start)?;
                        } else {
                            t.stack[i].1 -= 1;
                        }
                        next = start;
                    } else {
                        if !looping {
                            next = start;
                        }
                        t.depth -= 1;
                    }
                }
                0xfe if value > 0 => mask = value,
                0xff => {
                    t.live = false;
                    score.end = score.end.max(now);
                }
                // A priority has no effect until a voice must be stolen; this
                // renderer rejects scores that exceed the voice limit.
                0xc6 | 0xd6 => (),
                0xb2 | 0xb4 | 0xb5 | 0xc8 | 0xca | 0xce | 0xd7 | 0xd9 | 0xda | 0xdd | 0xde | 0xdf | 0xe3
                    if value == 0 =>
                {
                    ()
                }
                0xb3 | 0xd8 | 0xdb if value == 127 => (),
                _ => return Err(UNSUPPORTED),
            }
        }
        if update {
            t.control(&mut score, idx, tick, master)?;
        }
        t.pc = next;
        lanes[idx] = t;
    }
    if score.notes.is_empty() {
        return Err(MALFORMED);
    }
    for n in &mut score.notes {
        n.at = when(&changes, n.at)?;
        n.off = when(&changes, n.off)?.max(n.at + 1);
    }
    for c in &mut score.controls {
        c.at = when(&changes, c.at)?;
    }
    score.controls.sort_unstable_by_key(|c| (c.track, c.at, c.order));
    Ok(score)
}
