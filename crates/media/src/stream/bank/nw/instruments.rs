// SPDX-License-Identifier: MIT
//! Instrument and velocity selection. References in a region table are
//! relative to that table, not to the preceding descriptor or its item.
use super::*;

pub(super) fn bank(s: File, family: u8) -> Res<Data> {
    Data::read(s, family, b"BNK", if family == b'R' { b"DATA" } else { b"INFO" })
}

fn ctr_node(d: &Data, p: usize, key: u8) -> Res<usize> {
    let table = d.link(p, p)?;
    let record = match d.short(p)? {
        0x6000 => table,
        0x6001 => {
            let count = d.count(table, 1)?;
            if count == 0 || count > 128 {
                return Err(MALFORMED);
            }
            let bounds = &d.b[table + 4..table + 4 + count];
            if !bounds.windows(2).all(|w| w[0] < w[1]) {
                return Err(MALFORMED);
            }
            let i = bounds.iter().position(|&n| key <= n).ok_or(Error::Missing)?;
            table + 4 + count.next_multiple_of(4) + 8 * i
        }
        0x6002 => {
            let first = d.byte(table)?;
            let last = d.byte(table + 1)?;
            if !(first..=last).contains(&key) {
                return Err(Error::Missing);
            }
            table + 4 + (key - first) as usize * 8
        }
        _ => return Err(Error::Unsupported("NintendoWare region table")),
    };
    d.link(table, record)
}

fn curve(d: &Data, p: usize, flags: usize) -> Res<Option<[u8; 5]>> {
    let Some(off) = d.flag(flags, 0x200)?.filter(|&n| n != u32::MAX) else { return Ok(None) };
    let r = d.rel(p, off)?;
    if d.word(r + 4)? == u32::MAX {
        return Ok(None);
    }
    let v: [u8; 5] = d.data(d.link(r, r)?)?;
    if v.iter().any(|&x| x > 127) {
        return Err(MALFORMED);
    }
    Ok(Some(v))
}
fn ratio(bits: Option<u32>) -> Res<f32> {
    let v = bits.map(f32::from_bits).unwrap_or(1.);
    if (0.015625..=64.).contains(&v) {
        Ok(v)
    } else {
        Err(MALFORMED)
    }
}

fn checked(x: Region) -> Res<Region> {
    if x.root > 127
        || x.level > 127
        || x.pan > 127
        || x.curve.iter().any(|&v| v > 127)
        || !(0.015625..=64.).contains(&x.pitch)
    {
        return Err(MALFORMED);
    }
    Ok(x)
}

fn ctr_region(d: &Data, p: usize, base_curve: Option<[u8; 5]>) -> Res<Region> {
    let flags = p + 4;
    if d.word(flags)? & !0x21f != 0 {
        return Err(Error::Unsupported("NintendoWare region flags"));
    }
    let options = d.flag(flags, 16)?.unwrap_or(0);
    if options & 0xff > 1 || options >> 16 > 2 {
        return Err(Error::Unsupported("NintendoWare voice options"));
    }
    checked(Region {
        id: d.wave(d.word(p)?)?,
        root: d.flag(flags, 1)?.unwrap_or(60) as u8,
        level: d.flag(flags, 2)?.unwrap_or(127) as u8,
        pan: d.flag(flags, 4)?.unwrap_or(64) as u8,
        pitch: ratio(d.flag(flags, 8)?)?,
        j_env: 0,
        curve: curve(d, p, flags)?.or(base_curve).unwrap_or([127, 127, 127, 0, 127]),
        one_shot: options & 1 != 0,
        group: (options >> 8) as u8,
    })
}

fn rev_region(d: &Data, program: u16, key: u8, velocity: u8) -> Res<Region> {
    if program as usize >= d.count(0, 8)? {
        return Err(Error::Missing);
    }
    let mut reference = 4 + program as usize * 8;
    for level in 0..=2 {
        // BRSAR/RBNK references store their data type in the second byte.
        let kind = d.byte(reference + 1)?;
        if kind == 0 {
            return Err(Error::Missing);
        }
        let p = d.link(0, reference)?;
        if kind == 1 {
            let [a, decay, sustain, release] = d.data(p + 4)?;
            let [root, level, pan, span] = d.data(p + 12)?;
            if span != 0 || d.byte(p + 9)? != 0 || d.byte(p + 10)? > 1 {
                return Err(Error::Unsupported("RBNK wave options"));
            }
            let wave = d.word(p)?;
            if wave >= 65536 {
                return Err(Error::Missing);
            }
            return checked(Region {
                id: WaveId(0, wave),
                root,
                level,
                pan,
                pitch: d.real(p + 16)?,
                j_env: 0,
                curve: [a, decay, sustain, d.byte(p + 8)?, release],
                one_shot: d.byte(p + 10)? != 0,
                group: d.byte(p + 11)?,
            });
        }
        if level >= 2 {
            return Err(MALFORMED);
        }
        let value = if level == 0 { key } else { velocity };
        reference = match kind {
            2 => {
                let count = d.byte(p)? as usize;
                if !(1..=128).contains(&count) {
                    return Err(MALFORMED);
                }
                let bounds = d.b.get(p + 1..p + 1 + count).ok_or(Error::Short)?;
                if !bounds.windows(2).all(|w| w[0] < w[1]) {
                    return Err(MALFORMED);
                }
                let index = bounds.iter().position(|&v| value <= v).ok_or(Error::Missing)?;
                p + (1 + count).next_multiple_of(4) + index * 8
            }
            3 => {
                let [lo, hi] = d.data(p)?;
                if !(lo..=hi).contains(&value) {
                    return Err(Error::Missing);
                }
                p + 4 + 8 * (value - lo) as usize
            }
            _ => return Err(Error::Unsupported("RBNK region")),
        };
    }
    Err(MALFORMED)
}

pub(super) fn region(d: &Data, program: u16, key: u8, velocity: u8) -> Res<Region> {
    if d.family == b'R' {
        return rev_region(d, program, key, velocity);
    }
    let instrument = d.item(d.link(0, 8)?, program as usize)?;
    let keys = ctr_node(d, instrument, key)?;
    let p = ctr_node(d, keys, velocity)?;
    ctr_region(d, p, None)
}

pub(super) fn wsd_count(d: &Data) -> Res<usize> {
    let n = d.count(d.link(0, 8)?, 8)?;
    if n == 0 || n > 999 {
        return Err(MALFORMED);
    }
    Ok(n)
}
fn frames(v: f32) -> Res<u32> {
    if !(0.0..=1800.0).contains(&v) {
        return Err(MALFORMED);
    }
    Ok((v * RATE as f32 + 0.5) as u32)
}

pub(super) fn wsd(d: &Data, index: usize) -> Res<Score> {
    let row = d.item(d.link(0, 8)?, index)?;
    let (pan, pitch, env) = if d.word(row + 4)? == u32::MAX {
        (64, 1., None)
    } else {
        let info = d.link(row, row)?;
        if d.word(info)? & !0x307 != 0 {
            return Err(Error::Unsupported("CWSD sound flags"));
        }
        let pan = d.flag(info, 1)?.unwrap_or(64);
        if pan > 127 {
            return Err(Error::Unsupported("CWSD surround pan"));
        }
        if let Some(filter) = d.flag(info, 4)? {
            if !matches!(filter, 0x7f | 0xff | 0xff7f | 0xffff_ffff) {
                return Err(Error::Unsupported("CWSD filter"));
            }
        }
        if let Some(send) = d.flag(info, 0x100)?.filter(|&x| x != u32::MAX) {
            if d.data::<4>(d.rel(info, send)?)? != [127, 0, 0, 0] {
                return Err(Error::Unsupported("CWSD bus send"));
            }
        }
        (pan as i16, ratio(d.flag(info, 2)?)?, curve(d, info, info)?)
    };
    let tracks = d.link(row, row + 8)?;
    let notes = d.link(row, row + 16)?;
    let n = d.count(tracks, 8)?;
    if n > 32 {
        return Err(Error::TooBig);
    }
    let mut score = Score::default();
    for i in 0..n {
        let track = d.item(tracks, i)?;
        let events = d.link(track, track)?;
        for k in 0..d.count(events, 8)? {
            let p = d.item(events, k)?;
            let at = frames(d.real(p)?)?;
            let length = frames(d.real(p + 4)?)?;
            let note = d.item(notes, d.word(p + 8)? as usize)?;
            let region = ctr_region(d, note, env)?;
            score.push(Note {
                at,
                off: if length == 0 { 0 } else { at + length },
                region,
                ratio: pitch * region.pitch,
                gain: region.level as f32 / 127.,
                pan: region.pan as i16 + pan - 64,
                track: i as u8,
            })?;
        }
    }
    if score.notes.is_empty() {
        return Err(MALFORMED);
    }
    Ok(score)
}
