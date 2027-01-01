// SPDX-License-Identifier: MIT
//! NintendoWare sequences and wave sounds. All relative references are bounded
//! to the containing section. A bank ID is not a wave number or a file index.
use super::*;
pub(super) mod archive;
mod events;
mod instruments;
pub(super) mod jaudio;
#[cfg(test)]
mod tests;
mod voices;

const MALFORMED: Error = Error::Bad("NintendoWare");
const LIMIT_BYTES: u32 = 1 << 20;
const RATE: u32 = 32728;
const MAX_FRAMES: u32 = 30 * 60 * RATE;
const MAX_NOTES: usize = 32768;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Inspect,
    Play,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct WaveId(u32, u32);

#[derive(Clone, Copy)]
struct Region {
    id: WaveId,
    root: u8,
    level: u8,
    pan: u8,
    pitch: f32,
    // Attack, decay, sustain, hold and release.
    curve: [u8; 5],
    j_env: u16, // 1-based index into the JAudio envelope pool
    one_shot: bool,
    group: u8,
}

#[derive(Clone, Copy)]
struct Note {
    at: u32,
    off: u32, // 0: play the recorded tail of a one-shot sample
    region: Region,
    ratio: f32,
    gain: f32,
    pan: i16,
    track: u8,
}

#[derive(Clone, Copy)]
struct Control {
    at: u32,
    track: u8,
    gain: f32,
    pitch: f32,
    pan: i16,
    order: u16,
}
impl Default for Control {
    fn default() -> Self {
        Self { at: 0, track: 0, gain: 1., pitch: 1., pan: 0, order: 0 }
    }
}

#[derive(Default)]
struct Score {
    controls: Vec<Control>,
    notes: Vec<Note>,
    end: u32,
    fade: Option<u32>,
    j_curves: Vec<jaudio::envelope::Envelope>,
    linear_gain: bool, // JAudio passes a precomputed amplitude.
}
impl Score {
    fn push(&mut self, n: Note) -> Res<()> {
        if self.notes.len() >= MAX_NOTES || n.at >= MAX_FRAMES || n.off > MAX_FRAMES {
            return Err(Error::TooBig);
        }
        self.notes.try_reserve(1).map_err(|_| Error::NoMemory)?;
        self.notes.push(n);
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Section {
    start: u64,
    len: u64,
    big: bool,
    family: u8,
}

// A common block reader also serves bank and wave archive companions.
fn section(src: File, family: u8, suffix: &[u8; 3], tag: &[u8; 4]) -> Res<Section> {
    let mut h = Head { w: Window::new(src, 1024), big: true };
    let magic = h.id(0)?;
    if !matches!(family, b'F' | b'C' | b'R') || magic[0] != family || magic[1..] != suffix[..] {
        return Err(MALFORMED);
    }
    h.big = match h.h(4)? {
        0xfeff => true,
        0xfffe if family != b'R' => false,
        _ => return Err(MALFORMED),
    };
    let rev = family == b'R';
    let end = h.off(if rev { 8 } else { 12 })?;
    let count = h.h(if rev { 14 } else { 16 })? as u64;
    let head = h.h(if rev { 12 } else { 6 })? as u64;
    let (first, stride) = if rev { (16, 8) } else { (20, 12) };
    if count == 0 || count > 16 || first + count * stride > head || head > end || end > h.w.len() {
        return Err(MALFORMED);
    }
    let mut found = None;
    for i in 0..count {
        let p = first + stride * i + if rev { 0 } else { 4 };
        let at = h.off(p)?;
        let n = h.off(p + 4)?;
        if at == 0xffff_ffff && n == 0 {
            continue;
        }
        if at < head || n < 8 || at + n > end {
            return Err(MALFORMED);
        }
        if &h.id(at)? == tag {
            let size = h.off(at + 4)?;
            if size < 8 || size > n || found.is_some() {
                return Err(MALFORMED);
            }
            found = Some(Section { start: at + 8, len: size - 8, big: h.big, family });
        }
    }
    found.ok_or(MALFORMED)
}

struct Data {
    b: Vec<u8>,
    big: bool,
    family: u8,
}

impl Data {
    fn read(s: File, family: u8, suffix: &[u8; 3], tag: &[u8; 4]) -> Res<Self> {
        let block = section(s, family, suffix, tag)?;
        let b = bytes(s, block.start, block.len, LIMIT_BYTES)?;
        Ok(Self { b, big: block.big, family: block.family })
    }
    fn byte(&self, p: usize) -> Res<u8> {
        self.b.get(p).copied().ok_or(Error::Short)
    }
    fn data<const N: usize>(&self, p: usize) -> Res<[u8; N]> {
        self.b.get(p..).and_then(|b| b.first_chunk()).copied().ok_or(Error::Short)
    }
    fn short(&self, p: usize) -> Res<u16> {
        let v = self.data(p)?;
        Ok(if self.big { u16::from_be_bytes(v) } else { u16::from_le_bytes(v) })
    }
    fn word(&self, p: usize) -> Res<u32> {
        let v = self.data(p)?;
        Ok(if self.big { u32::from_be_bytes(v) } else { u32::from_le_bytes(v) })
    }
    fn real(&self, p: usize) -> Res<f32> {
        let x = f32::from_bits(self.word(p)?);
        if x.is_finite() {
            Ok(x)
        } else {
            Err(MALFORMED)
        }
    }
    fn rel(&self, base: usize, off: u32) -> Res<usize> {
        if off == u32::MAX {
            return Err(Error::Missing);
        }
        base.checked_add(off as usize).filter(|&v| v < self.b.len()).ok_or(MALFORMED)
    }
    fn link(&self, base: usize, r: usize) -> Res<usize> {
        self.rel(base, self.word(r + 4)?)
    }
    fn count(&self, p: usize, width: usize) -> Res<usize> {
        let count = self.word(p)? as usize;
        if count > 65536 || count * width > self.b.len().saturating_sub(p + 4) {
            return Err(MALFORMED);
        }
        Ok(count)
    }
    fn item(&self, p: usize, index: usize) -> Res<usize> {
        if index >= self.count(p, 8)? {
            return Err(Error::Missing);
        }
        self.link(p, p + 4 + index * 8)
    }
    fn flag(&self, p: usize, mask: u32) -> Res<Option<u32>> {
        let flags = self.word(p)?;
        if flags & mask == 0 {
            return Ok(None);
        }
        let before = (flags & (mask - 1)).count_ones();
        Ok(Some(self.word(p + 4 + 4 * before as usize)?))
    }
    fn wave(&self, i: u32) -> Res<WaveId> {
        let p = self.link(0, 0)?;
        if i as usize >= self.count(p, 8)? {
            return Err(Error::Missing);
        }
        let q = p + 4 + i as usize * 8;
        let slot = self.word(q)?;
        let index = self.word(q + 4)?;
        if slot == u32::MAX || index >= 65536 {
            return Err(Error::Missing);
        }
        Ok(WaveId(slot & 0xff_ffff, index))
    }
}

fn companion(
    name: &str,
    family: u8,
    kind: &str,
    number: Option<u32>,
    beside: Option<&dyn Beside>,
) -> Res<Box<dyn Source>> {
    let ch = (family as char).to_ascii_lowercase();
    let part = number.map_or(String::new(), |n| format!("{n}."));
    let path = format!("{part}{ch}{kind}");
    let bpath = format!("{part}b{ch}{kind}");
    adjacent(name, &bpath, beside).or_else(|_| adjacent(name, &path, beside))
}

fn family(s: File) -> Res<u8> {
    let token = read::<4>(s, 0)?;
    if !known(&token) {
        return Err(MALFORMED);
    }
    Ok(token[0])
}
pub(super) fn known(h: &[u8]) -> bool {
    matches!(h.get(..4), Some(b"CSEQ" | b"FSEQ" | b"RSEQ" | b"CWSD"))
}

fn single(s: File, name: &str, which: usize, beside: Option<&dyn Beside>, mode: Mode) -> Res<(voices::Plan, usize)> {
    let fam = family(s)?;
    let (score, count) = if &read::<4>(s, 0)? == b"CWSD" {
        let data = Data::read(s, fam, b"WSD", b"INFO")?;
        let n = instruments::wsd_count(&data)?;
        if which >= n {
            return Err(Error::Missing);
        }
        (instruments::wsd(&data, which)?, n)
    } else {
        if which != 0 {
            return Err(Error::Missing);
        }
        let sequence = Data::read(s, fam, b"SEQ", b"DATA")?;
        let mut banks = Vec::<(u8, Data)>::new();
        let score = events::sequence(&sequence, 0, 127, beside, |slot, program, key, vel| {
            let idx = match banks.iter().position(|x| x.0 == slot) {
                Some(i) => i,
                None => {
                    if banks.len() >= 4 {
                        return Err(Error::TooBig);
                    }
                    let mut f = companion(name, fam, "bnk", Some(slot.into()), beside).or_else(|e| {
                        if slot == 0 {
                            companion(name, fam, "bnk", None, beside)
                        } else {
                            Err(e)
                        }
                    })?;
                    let bank = instruments::bank(&mut f, fam)?;
                    banks.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    banks.push((slot, bank));
                    banks.len() - 1
                }
            };
            instruments::region(&banks[idx].1, program, key, vel)
        })?;
        (score, 1)
    };
    let first = score.notes.first().ok_or(MALFORMED)?.region.id;
    let one_archive = score.notes.iter().all(|n| n.region.id.0 == first.0);
    let one_wave = one_archive && score.notes.iter().all(|n| n.region.id.1 == first.1);
    let mut current: Option<(u32, Box<dyn Source>, voices::War)> = None;
    let track = voices::build(score, mode, beside, |id, left| {
        if current.as_ref().is_none_or(|v| v.0 != id.0) {
            let file = companion(name, fam, "war", Some(id.0), beside).or_else(|e| {
                if one_archive {
                    companion(name, fam, "war", None, beside)
                } else {
                    Err(e)
                }
            });
            let mut file = match file {
                Ok(file) => file,
                Err(Error::Missing) if one_wave => {
                    let mut wav = companion(name, fam, "wav", None, beside)?;
                    return voices::wave(&mut wav, fam, left, mode);
                }
                Err(e) => return Err(e),
            };
            let war = voices::War::open(&mut file, fam)?;
            current = Some((id.0, file, war));
        }
        let (_, file, dir) = current.as_mut().ok_or(Error::Missing)?;
        dir.load(file, id.1, left, mode)
    })?;
    Ok((track, count))
}

pub(super) fn open(s: File, name: &str, num: u16, beside: Option<&dyn Beside>) -> Res<Track> {
    single(s, name, num.max(1) as usize - 1, beside, Mode::Play)?.0.playback()
}

pub(super) fn probe(s: File, name: &str, beside: Option<&dyn Beside>) -> Res<Info> {
    let (track, count) = single(s, name, 0, beside, Mode::Inspect)?;
    let mut i = crate::second::told(&track.stream, s.len(), Info::default());
    if count > 1 {
        i.pieces.try_reserve_exact(count).map_err(|_| Error::NoMemory)?;
        for k in 0..count {
            i.pieces.push(Piece { title: String::new(), ms: if k == 0 { i.ms } else { 0 } });
        }
    }
    Ok(i)
}
