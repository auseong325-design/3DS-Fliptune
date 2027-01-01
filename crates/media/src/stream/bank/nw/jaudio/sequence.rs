// SPDX-License-Identifier: MIT
//! JAudio 2. Decode in global tick order, including child tracks and
//! changes to a controller while a note or an earlier ramp is still active.
use super::super::events::{frames, when, Input, Tempo};
use super::*;

const TRACKS: usize = 32;
const NONE: u16 = u16::MAX;
const IDLE: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Parameter {
    value: f32,
    target: f32,
    left: u16,
}
impl Parameter {
    fn change(&mut self, target: f32, length: u16) {
        self.target = target;
        self.left = length;
        if length == 0 {
            self.value = target;
        }
    }
    fn step(&mut self) {
        if self.left > 0 {
            self.value += (self.target - self.value) / self.left as f32;
            self.left -= 1;
        }
    }
}

#[derive(Clone, Copy)]
struct Lane {
    parent: u8,
    child: u8,
    tick: u32,
    pc: usize,
    live: bool,
    slot: u8,
    program: u8,
    transpose: i8,
    bend: u8,
    gate: u8,
    active: [u16; 8],
    next_move: u32,
    params: [Parameter; 3],
    stack: [(usize, Option<u16>); 8],
    depth: usize,
    last: Option<(usize, u32)>,
    cycles: u32,
}
impl Lane {
    fn new(tick: u32, pc: usize) -> Self {
        let mut params = [Parameter::default(); 3];
        params[0].value = 1.;
        params[2].value = 0.5;
        Self {
            parent: 255,
            child: 255,
            tick,
            pc,
            live: true,
            slot: 0,
            program: 0xf0,
            transpose: 0,
            bend: 12,
            gate: 100,
            active: [NONE; 8],
            next_move: IDLE,
            params,
            stack: [(0, None); 8],
            depth: 0,
            last: None,
            cycles: 0,
        }
    }
    fn wait(&mut self, delta: u32) -> Res<()> {
        self.tick = self.tick.checked_add(delta).filter(|&t| t <= MAX_FRAMES).ok_or(Error::TooBig)?;
        Ok(())
    }
    fn move_at(&mut self, tick: u32) {
        self.next_move = if self.params.iter().any(|p| p.left != 0) { tick + 1 } else { IDLE };
    }
    fn push(&mut self, at: usize, count: Option<u16>) -> Res<()> {
        *self.stack.get_mut(self.depth).ok_or(Error::TooBig)? = (at, count);
        self.depth += 1;
        Ok(())
    }
    fn back(&mut self, target: usize) -> Res<()> {
        if self.last == Some((target, self.tick)) {
            return Err(BAD_J);
        }
        self.last = Some((target, self.tick));
        self.cycles += 1;
        Ok(())
    }
    fn off(&mut self, score: &mut Score, voice: usize, tick: u32) -> Res<()> {
        let id = self.active.get_mut(voice).ok_or(BAD_J)?;
        if *id != NONE {
            let note = &mut score.notes[*id as usize];
            if tick <= note.at {
                return Err(UNSUP);
            }
            note.off = tick;
            *id = NONE;
        }
        Ok(())
    }
}

fn descendant(lanes: &[Lane], mut i: usize, origin: usize) -> bool {
    while i > origin {
        i = lanes[i].parent as usize;
    }
    i == origin
}
fn publish(lanes: &[Lane], origin: usize, tick: u32, score: &mut Score) -> Res<()> {
    for i in origin..lanes.len() {
        if !lanes[i].live || !descendant(lanes, i, origin) {
            continue;
        }
        if score.controls.len() >= MAX_NOTES {
            return Err(Error::TooBig);
        }
        let mut c = Control { at: tick, track: i as u8, order: score.controls.len() as u16, ..Control::default() };
        let mut k = i;
        let mut pan = 0.;
        loop {
            let t = &lanes[k];
            c.gain *= t.params[0].value * t.params[0].value;
            c.pitch *= libm::exp2f(t.params[1].value * t.bend as f32 / 3.);
            pan += t.params[2].value - 0.5;
            if k == 0 {
                break;
            }
            k = t.parent as usize;
        }
        c.pan = libm::roundf(128. * pan.clamp(-0.5, 0.5)) as i16;
        score.controls.try_reserve(1).map_err(|_| Error::NoMemory)?;
        score.controls.push(c);
    }
    Ok(())
}
fn finish(lanes: &mut [Lane], origin: usize, tick: u32, score: &mut Score) -> Res<()> {
    for i in origin..lanes.len() {
        if !lanes[i].live || !descendant(lanes, i, origin) {
            continue;
        }
        for v in 1..8 {
            lanes[i].off(score, v, tick)?;
        }
        lanes[i].live = false;
    }
    Ok(())
}

pub(super) fn read(
    code: &[u8],
    beside: Option<&dyn Beside>,
    mut sample: impl FnMut(u8, u8, u8, u8) -> Res<(Region, f32)>,
) -> Res<Score> {
    let mut input = Input { bytes: code, big: true, pos: 0 };
    let mut score = Score { linear_gain: true, ..Score::default() };
    let mut lanes = Vec::new();
    lanes.try_reserve_exact(TRACKS).map_err(|_| Error::NoMemory)?;
    lanes.resize(TRACKS, Lane { live: false, ..Lane::new(0, 0) });
    lanes[0].live = true;
    let mut tempos = Vec::new();
    tempos.try_reserve(1).map_err(|_| Error::NoMemory)?;
    tempos.push(Tempo { tick: 0, frame: 0., speed: RATE as f64 / 96. });
    let (mut bpm, mut ppqn) = (120u32, 48u32);
    let mut steps = 0;
    while let Some((i, &mut_state)) = lanes
        .iter()
        .enumerate()
        .filter(|(_, t)| t.live)
        .min_by_key(|(i, t)| (t.tick.min(t.next_move), t.tick < t.next_move, *i))
    {
        let mut t = mut_state;
        steps += 1;
        if steps > 262144 {
            return Err(Error::TooBig);
        }
        if steps % 1024 == 0 && beside.is_some_and(|b| b.cancelled()) {
            return Err(Error::Stopped);
        }
        let tick = t.tick.min(t.next_move);
        let now = when(&tempos, tick)?;
        if score.fade.is_some_and(|f| now >= f + 8 * RATE) {
            finish(&mut lanes, 0, tick, &mut score)?;
            score.end = now;
            break;
        }
        if lanes[0].cycles >= 2 && score.fade.is_none() {
            score.fade = Some(now);
        }
        if tick == t.next_move {
            for v in &mut t.params {
                v.step();
            }
            t.move_at(tick);
            lanes[i] = t;
            publish(&lanes, i, tick, &mut score)?;
            continue;
        }
        input.pos = t.pc;
        let op = input.byte()?;
        let mut control = false;
        let mut tempo = false;
        match op {
            0..=127 | 0xb1 | 0xb3 => {
                let (key, voice) = if op == 0xb3 {
                    let flags = input.byte()?;
                    if flags != 0 {
                        return Err(UNSUP);
                    }
                    (input.byte()?, 0)
                } else if op == 0xb1 {
                    (input.byte()?, input.byte()?)
                } else {
                    (op, input.byte()?)
                };
                let velocity = input.byte()?;
                if voice > 7 || velocity > 127 || key > 127 || op == 0xb1 && voice == 0 {
                    return Err(UNSUP);
                }
                let mut k = i;
                let mut transposed = key as i16;
                loop {
                    transposed += lanes[k].transpose as i16;
                    if k == 0 {
                        break;
                    }
                    k = lanes[k].parent as usize;
                }
                if !(0..=127).contains(&transposed) {
                    return Err(UNSUP);
                }
                let key = transposed as u8;
                let (reg, volume) = sample(t.slot, t.program, key, velocity)?;
                let ratio = reg.pitch * libm::exp2f((key as f32 - reg.root as f32) / 12.);
                let gain = velocity as f32 / 127.;
                let off = if voice == 0 {
                    let time = if op == 0xb3 { input.word(2)? } else { input.vl()? };
                    if time == 0 || t.gate == 0 {
                        return Err(UNSUP);
                    }
                    t.wait(time)?;
                    tick + (time as u64 * t.gate as u64 / 100).max(1) as u32
                } else {
                    t.off(&mut score, voice as usize, tick)?;
                    t.active[voice as usize] = score.notes.len() as u16;
                    0
                };
                score.push(Note {
                    at: tick,
                    off,
                    region: reg,
                    ratio,
                    gain: gain * gain * volume,
                    pan: reg.pan as i16,
                    track: i as u8,
                })?;
            }
            0x81..=0x87 | 0xb2 => {
                let voice = if op == 0xb2 { input.byte()? } else { op & 7 };
                if voice == 0 {
                    return Err(UNSUP);
                }
                t.off(&mut score, voice as usize, tick)?;
            }
            0xb8..=0xbb => {
                let target = input.byte()?;
                let value = if op & 1 == 0 {
                    let v = input.byte()? as i8;
                    if v < 0 {
                        v as f32 / 128.
                    } else {
                        v as f32 / 127.
                    }
                } else {
                    input.word(2)? as i16 as f32 / 32767.
                };
                let count = if op >= 0xba { input.word(2)? as u16 } else { 0 };
                match target {
                    0 => t.params[0].change(value.max(0.), count),
                    1 => t.params[1].change(value, count),
                    2 if value == 0. => (),
                    3 => t.params[2].change(value.clamp(0., 1.), count),
                    _ => return Err(UNSUP),
                }
                t.move_at(tick);
                control = true;
            }
            0xc1 | 0xc2 => {
                let child = input.byte()?;
                if child >= 16 {
                    return Err(BAD_J);
                }
                if let Some(k) = lanes.iter().position(|v| v.live && v.parent == i as u8 && v.child == child) {
                    finish(&mut lanes, k, tick, &mut score)?;
                }
                if op == 0xc1 {
                    let k = (i + 1..TRACKS).find(|&j| !lanes[j].live).ok_or(Error::TooBig)?;
                    let pos = input.word(3)? as usize;
                    if pos >= code.len() {
                        return Err(Error::Short);
                    }
                    lanes[k] =
                        Lane { parent: i as u8, child, slot: t.slot, program: t.program, ..Lane::new(tick, pos) };
                    publish(&lanes, k, tick, &mut score)?;
                }
            }
            0xc3 | 0xc7 => {
                let dest = input.word(3)? as usize;
                if op == 0xc3 {
                    t.push(input.pos, None)?;
                } else if dest <= t.pc {
                    t.back(dest)?;
                }
                input.pos = dest;
            }
            0xc5 | 0xcc => {
                let k = t.depth.checked_sub(1).ok_or(BAD_J)?;
                match (t.stack[k], op) {
                    ((at, None), 0xc5) => {
                        t.depth = k;
                        input.pos = at;
                    }
                    ((_, Some(1)), 0xcc) => t.depth = k,
                    ((at, Some(n)), 0xcc) => {
                        if n == 0 {
                            t.back(at)?;
                        } else {
                            t.stack[k].1 = Some(n - 1);
                        }
                        input.pos = at;
                    }
                    _ => return Err(BAD_J),
                }
            }
            0xcb => {
                let n = input.word(2)?;
                t.push(input.pos, Some(n as u16))?;
            }
            0xd8 => {
                let reg = input.byte()?;
                let q = input.word(2)?;
                match reg {
                    0x62 if i == 0 && (1..=4096).contains(&q) => {
                        ppqn = q;
                        tempo = true;
                    }
                    0x63 if (-127..=127).contains(&(q as i16)) => t.transpose = q as i8,
                    0x64 if q <= 48 => {
                        t.bend = q as u8;
                        control = true;
                    }
                    0x65 if q <= 100 => t.gate = q as u8,
                    0x66 | 0x6d if q == 0 => (),
                    0x67 if q <= 255 => t.slot = q as u8,
                    0x68 if q <= 255 => t.program = q as u8,
                    // Channel priorities cannot steal voices here. The
                    // score is rejected if too many sounds overlap.
                    0x6a..=0x6c => (),
                    _ => return Err(UNSUP),
                }
            }
            0xe0 if i == 0 => {
                bpm = input.word(2)?;
                if !(1..=1000).contains(&bpm) {
                    return Err(BAD_J);
                }
                tempo = true;
            }
            0xe1 => {
                t.slot = input.byte()?;
                t.program = input.byte()?;
            }
            0xe2 => t.slot = input.byte()?,
            0xe3 => t.program = input.byte()?,
            0xf0 => t.wait(input.vl()?)?,
            0xf1 => t.wait(input.byte()? as u32)?,
            0xfe => (),
            0xff => {
                finish(&mut lanes, i, tick, &mut score)?;
                score.end = score.end.max(now);
                continue;
            }
            _ => return Err(UNSUP),
        }
        if tempo {
            if tempos.len() >= 4096 {
                return Err(Error::TooBig);
            }
            let frame = frames(&tempos, tick)?;
            tempos.try_reserve(1).map_err(|_| Error::NoMemory)?;
            tempos.push(Tempo { tick, frame, speed: 60. * RATE as f64 / (ppqn * bpm) as f64 });
        }
        t.pc = input.pos;
        lanes[i] = t;
        if control {
            publish(&lanes, i, tick, &mut score)?;
        }
    }
    if score.notes.is_empty() {
        return Err(BAD_J);
    }
    for n in &mut score.notes {
        n.at = when(&tempos, n.at)?;
        if n.off == 0 {
            return Err(BAD_J);
        }
        n.off = when(&tempos, n.off)?.max(n.at + 1);
    }
    for c in &mut score.controls {
        c.at = when(&tempos, c.at)?;
    }
    score.controls.sort_unstable_by_key(|c| (c.track, c.at, c.order));
    Ok(score)
}
