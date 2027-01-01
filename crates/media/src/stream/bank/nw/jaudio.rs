// SPDX-License-Identifier: MIT
//! Headerless JAudio 2 bytecode. File extensions alone are ambiguous, so a
//! playable score must resolve every used instrument, scene and raw sample.
use super::*;
mod banks;
pub(super) mod envelope;
mod sequence;
mod waves;

const BAD_J: Error = Error::Bad("JAudio");
const UNSUP: Error = Error::Unsupported("JAudio voice or operation");

pub(in super::super) fn known(h: &[u8], name: &str) -> bool {
    if !name.rsplit_once('.').is_some_and(|(_, x)| x.eq_ignore_ascii_case("bms"))
        || h.len() < 4
        || crate::sniff(h).is_some()
    {
        return false;
    }
    // CWAV, text chart files and BMS with a different instruction set
    // must never be guessed from their extension.
    matches!(h[0],0xb1..=0xb3|0xb8..=0xbb|0xc1|0xc3|0xc7|0xcb|0xd8|0xe0..=0xe3|0xf0|0xf1)
        || h[0] <= 127 && h[1] <= 7 && (1..=127).contains(&h[2])
}

fn header(s: File, tag: &[u8; 4]) -> Res<Data> {
    let len = s.len();
    let b = bytes(s, 0, len, LIMIT_BYTES)?;
    let d = Data { b, big: true, family: b'J' };
    let size = d.word(4)? as u64;
    if d.data::<4>(0)? != *tag || size < 24 || size != len && size + 8 != len {
        return Err(BAD_J);
    }
    Ok(d)
}

fn ptr(d: &Data, p: usize) -> Res<usize> {
    let v = d.word(p)?;
    if v == 0 || v == u32::MAX {
        return Err(Error::Missing);
    }
    if v < 24 || v % 4 != 0 {
        return Err(BAD_J);
    }
    d.rel(0, v)
}

pub(in super::super) fn open(s: File, name: &str, beside: Option<&dyn Beside>) -> Res<Track> {
    prepare(s, name, beside, Mode::Play)?.playback()
}
pub(in super::super) fn inspect(s: File, name: &str, beside: Option<&dyn Beside>) -> Res<Stream> {
    Ok(prepare(s, name, beside, Mode::Inspect)?.stream)
}
fn prepare(s: File, name: &str, beside: Option<&dyn Beside>, mode: Mode) -> Res<voices::Plan> {
    let len = s.len();
    let code = bytes(s, 0, len, LIMIT_BYTES)?;
    let mut file = adjacent(name, "wsys", beside)?;
    let table = waves::Directory::read(&mut file)?;
    drop(file);
    let mut banks = Vec::<(u8, banks::Bank)>::new();
    let mut pool = envelope::Pool::default();
    let mut score = sequence::read(&code, beside, |slot, prog, key, velocity| {
        let index = match banks.iter().position(|it| it.0 == slot) {
            Some(i) => i,
            None => {
                if banks.len() >= 4 {
                    return Err(Error::TooBig);
                }
                let mut f =
                    adjacent(name, &format!("{slot}.ibnk"), beside).or_else(|_| adjacent(name, "ibnk", beside))?;
                let bank = banks::Bank::read(&mut f, slot)?;
                banks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                banks.push((slot, bank));
                banks.len() - 1
            }
        };
        let v = banks[index].1.select(prog, key, velocity)?;
        let (id, root) = table.find(v.system, v.wave)?;
        let j_env = pool.insert(slot, &banks[index].1.d, v.envelope)?;
        Ok((
            Region {
                id,
                root: if v.drum { key } else { root },
                level: 127,
                pan: v.pan,
                pitch: v.pitch,
                curve: [127, 127, 127, 0, 127],
                j_env,
                one_shot: false,
                group: 0,
            },
            v.volume,
        ))
    })?;
    score.j_curves = pool.curves;
    drop(banks);
    drop(code);
    let mut archive: Option<(u32, Box<dyn Source>)> = None;
    let mut work = if mode == Mode::Play { Some(ft_base::room::zeros(4608)?) } else { None };
    voices::build(score, mode, beside, |id, left| {
        if archive.as_ref().is_none_or(|v| v.0 != id.0) {
            // A WSYS name can point anywhere. Only a fixed sidecar of
            // the current score is used, or a numbered sibling per group.
            let aw = adjacent(name, &format!("{}.aw", id.0), beside).or_else(|e| {
                if table.groups == 1 {
                    adjacent(name, "aw", beside)
                } else {
                    Err(e)
                }
            })?;
            archive = Some((id.0, aw));
        }
        let (_, file) = archive.as_mut().ok_or(Error::Missing)?;
        table.load(file, id.1 as usize, left, work.as_deref_mut(), beside)
    })
}
