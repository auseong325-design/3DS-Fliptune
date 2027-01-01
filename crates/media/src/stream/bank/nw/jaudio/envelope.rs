// SPDX-License-Identifier: MIT
//! Volume oscillators. Evaluate a bounded list of segments at the driver's
//! control rate, including release from the actual level reached on note-off.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SourceKey {
    Old(usize),
    New(u32),
    Direct(u16),
}

#[derive(Default)]
pub(super) struct Pool {
    keys: Vec<((u8, SourceKey), u16)>,
    pub(super) curves: Vec<Envelope>,
}
impl Pool {
    pub(super) fn insert(&mut self, slot: u8, d: &Data, key: Option<SourceKey>) -> Res<u16> {
        let Some(source) = key else {
            return Ok(0);
        };
        let id = (slot, source);
        let at = match self.keys.binary_search_by_key(&id, |e| e.0) {
            Ok(k) => return Ok(self.keys[k].1),
            Err(k) => k,
        };
        if self.curves.len() >= 512 {
            return Err(Error::TooBig);
        }
        let envelope = Envelope::read(d, source)?;
        self.keys.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.curves.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.curves.push(envelope);
        let n = self.curves.len() as u16;
        self.keys.insert(at, (id, n));
        Ok(n)
    }
}

struct Point {
    end: u32,
    target: f32,
    mode: u8,
}

#[derive(Default)]
struct Curve {
    points: Vec<Point>,
    stop: bool,
    repeat: Option<u32>,
}
impl Curve {
    fn end(&self) -> u32 {
        self.points.last().map_or(0, |p| p.end)
    }
    fn read(d: &Data, mut p: usize, end: usize, rate: f32, release: bool) -> Res<Self> {
        let mut shape = Self::default();
        let mut total = 0u32;
        for _ in 0..=64 {
            if p + 6 > end {
                return Err(Error::Short);
            }
            let mode = d.short(p)?;
            let time = d.short(p + 2)?;
            let target = d.short(p + 4)?;
            p += 6;
            match mode {
                0..=2 if time <= 32767 && target <= 32767 => {
                    total += time as u32;
                    let frame = duration(total, rate)?;
                    shape.points.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    shape.points.push(Point { end: frame, target: target as f32 / 32768., mode: mode as u8 });
                }
                13 if !release => {
                    let i = target as usize;
                    if i >= shape.points.len() {
                        return Err(BAD_J);
                    }
                    let (from, level) =
                        if i == 0 { (0, 0.) } else { (shape.points[i - 1].end, shape.points[i - 1].target) };
                    if from >= shape.end() {
                        return Err(BAD_J);
                    }
                    if shape.points.last().is_none_or(|p| p.target != level) {
                        return Err(UNSUP);
                    }
                    shape.repeat = Some(from);
                    return Ok(shape);
                }
                14 if !release && !shape.points.is_empty() => return Ok(shape),
                15 => {
                    shape.stop = true;
                    return Ok(shape);
                }
                _ => return Err(UNSUP),
            }
        }
        Err(Error::TooBig)
    }
    fn value(&self, mut age: u32, start: f32) -> f32 {
        if let Some(repeat) = self.repeat {
            if age >= self.end() {
                age = repeat + (age - repeat) % (self.end() - repeat);
            }
        }
        let i = self.points.partition_point(|p| p.end <= age);
        let (at, base) = if i == 0 { (0, start) } else { (self.points[i - 1].end, self.points[i - 1].target) };
        let Some(p) = self.points.get(i) else {
            return if self.stop { 0. } else { base };
        };
        let ratio = (p.end - age) as f32 / (p.end - at) as f32;
        let part = match p.mode {
            1 => libm::sqrtf(ratio),
            2 => ratio * ratio,
            _ => ratio,
        };
        p.target + (base - p.target) * part
    }
}

// A control update covers 80 output samples. The oscillator counter
// advances by 48000 / hardware rate units per update.
fn duration(ticks: u32, rate: f32) -> Res<u32> {
    let n = (ticks as f64 * RATE as f64) / (600. * rate as f64);
    if n > MAX_FRAMES as f64 {
        return Err(Error::TooBig);
    }
    Ok((n + 0.5) as u32)
}

fn find(d: &Data, id: &[u8; 4]) -> Res<(usize, usize)> {
    let mut p = 32;
    for _ in 0..128 {
        if p + 8 > d.b.len() {
            return Err(Error::Missing);
        }
        let size = d.word(p + 4)? as usize;
        if size > d.b.len() - p - 8 {
            return Err(BAD_J);
        }
        if d.data::<4>(p)? == *id {
            return Ok((p + 8, p + 8 + size));
        }
        p += (size + 11) & !3;
    }
    Err(Error::TooBig)
}

pub(in super::super) struct Envelope {
    attack: Curve,
    release: Curve,
    scale: f32,
    vertex: f32,
    initial: f32,
}
impl Envelope {
    fn read(d: &Data, source: SourceKey) -> Res<Self> {
        let (p, base, end) = match source {
            SourceKey::Direct(r) => {
                let mode = (r >> 14) as u8;
                if mode > 2 {
                    return Err(UNSUP);
                }
                let end = duration((r & 0x3fff).into(), 1.)?;
                let mut release = Curve { stop: true, ..Curve::default() };
                release.points.try_reserve_exact(1).map_err(|_| Error::NoMemory)?;
                release.points.push(Point { end, mode, target: 0. });
                return Ok(Self { attack: Curve::default(), release, scale: 1., vertex: 0., initial: 1. });
            }
            SourceKey::Old(p) => (p, 0, d.b.len()),
            SourceKey::New(index) => {
                let (q, bound) = find(d, b"OSCT")?;
                if q + 4 > bound || index >= d.word(q)? || index as usize >= (bound - q - 4) / 28 {
                    return Err(BAD_J);
                }
                let obj = q + 4 + index as usize * 28;
                if d.data::<4>(obj)? != *b"Osci" {
                    return Err(BAD_J);
                }
                let (base, end) = find(d, b"ENVT")?;
                (obj + 4, base, end)
            }
        };
        if d.byte(p)? != 0 {
            return Err(UNSUP);
        }
        let rate = d.real(p + 4)?;
        let scale = d.real(p + 16)?;
        let vertex = d.real(p + 20)?;
        if !(0.001..=128.).contains(&rate) || scale.abs() > 8. || vertex.abs() > 8. {
            return Err(BAD_J);
        }
        let pair = |q| -> Res<Option<usize>> {
            let offset = d.word(q)?;
            if base == 0 && offset == 0 {
                return Ok(None);
            }
            if offset % 2 != 0 || offset as usize >= end - base {
                return Err(BAD_J);
            }
            Ok(Some(base + offset as usize))
        };
        let a = pair(p + 8)?;
        let b = pair(p + 12)?;
        if a.is_some() && a == b {
            return Err(UNSUP);
        }
        let attack = if let Some(pos) = a { Curve::read(d, pos, end, rate, false)? } else { Curve::default() };
        let release = if let Some(pos) = b { Curve::read(d, pos, end, rate, true)? } else { Curve::default() };
        Ok(Self { attack, release, scale, vertex, initial: if a.is_none() { 1. } else { 0. } })
    }
    pub(in super::super) fn length(&self, off: u32) -> u32 {
        if self.attack.stop && self.attack.end() <= off {
            return self.attack.end();
        }
        off.saturating_add(self.release.end())
    }
    pub(in super::super) fn amplitude(&self, age: u32, off: u32) -> i32 {
        let base = self.attack.value(age.min(off), self.initial);
        let v = if age >= off { self.release.value(age - off, base) } else { base };
        ((v * self.scale + self.vertex).clamp(0., 1.) * 16384. + 0.5) as i32
    }
}
