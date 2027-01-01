// SPDX-License-Identifier: MIT
//! IBNK v0 indirect key ranges and v1 LIST programs. A raw bank has no
//! archive-level remapping. Require the declared bank and wave system IDs.
use super::envelope::SourceKey;
use super::*;

pub(super) struct Patch {
    pub(super) system: u16,
    pub(super) wave: u16,
    pub(super) volume: f32,
    pub(super) pitch: f32,
    pub(super) pan: u8,
    pub(super) drum: bool,
    pub(super) envelope: Option<SourceKey>,
}

pub(super) struct Bank {
    pub(super) d: Data,
    list: usize,
    programs: usize,
}

impl Bank {
    pub(super) fn read(s: File, slot: u8) -> Res<Self> {
        let d = header(s, b"IBNK")?;
        if d.word(8)? != slot as u32 {
            return Err(Error::Missing);
        }
        match d.word(12)? {
            0 if d.data::<4>(32)? == *b"BANK" => return Ok(Self { d, list: 0, programs: 128 }),
            1 => (),
            _ => return Err(UNSUP),
        }
        let mut p = 32;
        while p + 8 <= d.b.len() {
            let size = d.word(p + 4)? as usize;
            if size > d.b.len() - p - 8 {
                return Err(BAD_J);
            }
            if d.data::<4>(p)? == *b"LIST" {
                let programs = d.count(p + 8, 4)?;
                if programs == 0 || programs > 256 || 4 + programs * 4 > size {
                    return Err(BAD_J);
                }
                return Ok(Self { d, list: p + 12, programs });
            }
            p += (size + 11) & !3;
        }
        Err(Error::Missing)
    }

    pub(super) fn select(&self, program: u8, key: u8, vel: u8) -> Res<Patch> {
        let prg = program as usize;
        let d = &self.d;
        if self.list == 0 {
            return self.old(prg, key, vel);
        }
        if prg >= self.programs {
            return Err(Error::Missing);
        }
        let p = ptr(d, self.list + prg * 4)?;
        match &d.data::<4>(p)? {
            b"Inst" => {
                let (envelope, fx) = match d.word(p + 4)? {
                    0 => (None, p + 8),
                    1 => (Some(SourceKey::New(d.word(p + 8)?)), p + 12),
                    _ => return Err(UNSUP),
                };
                if d.word(fx)? != 0 {
                    return Err(UNSUP);
                }
                let n = d.count(fx + 4, 8)?;
                if !(1..=128).contains(&n) {
                    return Err(BAD_J);
                }
                let mut q = fx + 8;
                let mut selected = None;
                let mut low = 0;
                for _ in 0..n {
                    let high = d.byte(q)?;
                    if high < low || high > 127 {
                        return Err(BAD_J);
                    }
                    let v = d.count(q + 4, 16)?;
                    if !(1..=128).contains(&v) {
                        return Err(BAD_J);
                    }
                    if (low..=high).contains(&key) {
                        selected = Some(velocity(d, q + 8, v, vel, false)?);
                    }
                    low = high + 1;
                    q += 8 + v * 16;
                }
                patch(d, selected.ok_or(Error::Missing)?, q, 64, false, envelope)
            }
            b"Perc" => {
                if key as usize >= d.count(p + 4, 4)? {
                    return Err(Error::Missing);
                }
                let q = ptr(d, p + 8 + key as usize * 4)?;
                if &d.data::<4>(q)? != b"Pmap" {
                    return Err(BAD_J);
                }
                if d.word(q + 16)? != 0 {
                    return Err(UNSUP);
                }
                let release = d.short(q + 14)?;
                let v = velocity(d, q + 24, d.count(q + 20, 16)?, vel, false)?;
                patch(d, v, q + 4, d.byte(q + 12)?, true, (release != 0).then_some(SourceKey::Direct(release)))
            }
            _ => Err(UNSUP),
        }
    }

    fn old(&self, prg: usize, key: u8, vel: u8) -> Res<Patch> {
        let d = &self.d;
        if (0xe4..0xf0).contains(&prg) {
            let p = ptr(d, 32 + 0x394 + 4 * (prg - 0xe4))?;
            let k = key as usize;
            let (pan, release) = match &d.data::<4>(p)? {
                b"PERC" => (64, 0),
                b"PER2" => (d.byte(p + 0x288 + k)?, d.short(p + 0x308 + 2 * k)?),
                _ => return Err(UNSUP),
            };
            let q = ptr(d, p + 0x88 + 4 * k)?;
            if d.word(q + 8)? != 0 || d.word(q + 12)? != 0 {
                return Err(UNSUP);
            }
            let v = velocity(d, q + 20, d.count(q + 16, 4)?, vel, true)?;
            return patch(d, v, q, pan, true, (release != 0).then_some(SourceKey::Direct(release)));
        }
        if prg >= 128 {
            return Err(Error::Missing);
        }
        let p = ptr(d, 36 + 4 * prg)?;
        if &d.data::<4>(p)? != b"INST" {
            return Err(UNSUP);
        }
        let envelope = if d.word(p + 16)? == 0 { None } else { Some(SourceKey::Old(ptr(d, p + 16)?)) };
        for k in 1..6 {
            if d.word(p + 16 + 4 * k)? != 0 {
                return Err(UNSUP);
            }
        }
        let n = d.count(p + 40, 4)?;
        if !(1..=128).contains(&n) {
            return Err(BAD_J);
        }
        let mut low = 0;
        for i in 0..n {
            let q = ptr(d, p + 44 + i * 4)?;
            let high = d.byte(q)?;
            if high < low || high > 127 {
                return Err(BAD_J);
            }
            if key <= high {
                let v = velocity(d, q + 8, d.count(q + 4, 4)?, vel, true)?;
                return patch(d, v, p + 8, 64, false, envelope);
            }
            low = high + 1;
        }
        Err(Error::Missing)
    }
}

fn velocity(d: &Data, p: usize, n: usize, value: u8, indirect: bool) -> Res<usize> {
    if !(1..=128).contains(&n) {
        return Err(BAD_J);
    }
    let mut low = 0;
    for i in 0..n {
        let v = if indirect { ptr(d, p + i * 4)? } else { p + i * 16 };
        let high = d.byte(v)?;
        if high < low || high > 127 {
            return Err(BAD_J);
        }
        if high >= value {
            return Ok(v);
        }
        low = high + 1;
    }
    Err(Error::Missing)
}

fn patch(d: &Data, v: usize, level: usize, pan: u8, drum: bool, envelope: Option<SourceKey>) -> Res<Patch> {
    let scale = d.real(level)?;
    let gain = d.real(v + 8)?;
    let tune = d.real(level + 4)?;
    let fine = d.real(v + 12)?;
    if pan > 127
        || !(0.0..=8.).contains(&scale)
        || !(0.0..=8.).contains(&gain)
        || !(0.001..=32.).contains(&tune)
        || !(0.001..=32.).contains(&fine)
    {
        return Err(BAD_J);
    }
    Ok(Patch {
        system: d.short(v + 4)?,
        wave: d.short(v + 6)?,
        volume: scale * gain,
        pitch: tune * fine,
        pan,
        drum,
        envelope,
    })
}
