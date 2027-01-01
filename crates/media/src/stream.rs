// SPDX-License-Identifier: MIT
//! Game audio. Track numbers are zero-based. Packets are interleaved PCM16.
//! Histories are captured on packet boundaries so that a seek never guesses predictors.
use crate::adpcm::Ima;
use crate::pcm::{Format, Kind};
use crate::second::*;
use ft_base::Window;
pub(crate) mod bank;
pub(crate) mod compressed;
mod console;
#[cfg(test)]
mod console_tests;
mod hps;
mod nx;
pub(crate) mod pair;
#[cfg(test)]
mod recording_tests;
pub(crate) mod recordings;
mod repeat;
mod single;

impl Stream {
    /// Half-open range in decoded frames, if the file specifies a loop.
    pub fn loop_points(&self) -> Option<(u64, u64)> {
        if self.codec != Codec::Pcm || !self.extra.starts_with(b"GAME") {
            return None;
        }
        let mut r = Rd::new(&self.extra[4..]);
        let start = r.u32le().ok()? as u64;
        let end = r.u32le().ok()? as u64;
        (start < end && end <= self.length()).then_some((start, end))
    }
    pub fn track_count(&self) -> u8 {
        if self.codec == Codec::Pcm && self.extra.starts_with(b"GAME") {
            self.extra.get(12).copied().unwrap_or(1).max(1)
        } else {
            1
        }
    }
}
pub fn open_track(mut src: Box<dyn Source>, index: u8) -> Res<Box<dyn Demux>> {
    let (t, d) = game(&mut src, index, false)?;
    Ok(crate::second::owned(src, t, d))
}
pub(super) fn parse(s: File, i: Option<&mut Info>) -> Res<Track> {
    game(s, 0, i.is_some())
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Code {
    Unsigned,
    Wwise,
    P8,
    #[default]
    P16,
    Dsp,
    Ima,
    DsIma,
    // Continuous IMA with a full signed 16-bit range, high nibble first for DVI.
    RawIma(bool),
    Procyon,
    Dtk,
    Adx(u8),
    Vag,
}
impl Code {
    fn parse(n: u8) -> Res<Self> {
        [Self::P8, Self::P16, Self::Dsp, Self::Ima]
            .get(n as usize)
            .copied()
            .ok_or(Error::Unsupported("stream encoding"))
    }
    fn shape(self) -> (u32, u32) {
        match self {
            Self::Wwise => (64, 36),
            Self::Unsigned | Self::P8 => (1, 1),
            Self::P16 => (1, 2),
            Self::Dsp => (14, 8),
            Self::Ima | Self::DsIma | Self::RawIma(_) => (2, 1),
            Self::Procyon => (30, 16),
            Self::Dtk => (28, 32),
            Self::Adx(_) => (32, 18),
            Self::Vag => (28, 16),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Channel {
    slot: u32,
    data: u64,
    coef: [i16; 16],
    init: Ima,
}
#[derive(Default)]
struct Layout {
    code: Code,
    big: bool,
    rate: u32,
    total: u32,
    start: u32,
    end: u32,
    inputs: u32,
    tracks: u8,
    channels: Vec<Channel>,
    data: u64,
    block: u32,
    spb: u32,
    pad: u32,
    gap: u32,
    // Initial header or padding inside the first block of each channel, in frames.
    skip: u32,
    // Physical unit for sub-interleaved 8-byte DSP frames (1 or 4 bytes).
    tile: u8,
}
impl Layout {
    fn slots(&mut self, slots: &[u8]) -> Res<()> {
        if self.inputs == 0 || self.inputs > 32 || slots.len() > 8 || slots.is_empty() {
            return Err(Error::Bad("stream channels"));
        }
        for &slot in slots {
            if slot as u32 >= self.inputs {
                return Err(Error::Bad("stream channel index"));
            }
            self.channels.push(Channel { slot: slot as u32, ..Default::default() })
        }
        Ok(())
    }
    fn all(&mut self) -> Res<()> {
        let slots = [0, 1, 2, 3, 4, 5, 6, 7];
        self.slots(slots.get(..self.inputs as usize).ok_or(Error::TooBig)?)
    }
    fn locate(&self, ch: &Channel, at: u32) -> Res<(u64, u32, u32)> {
        if self.block == 0 {
            return Ok((ch.data, at, self.total - at));
        }
        let pos = at + self.skip;
        let k = pos / self.spb;
        let local = pos % self.spb;
        let last = k == (self.total - 1 + self.skip) / self.spb;
        let width = if last && self.pad != 0 { self.pad } else { self.block };
        let stride = self.block as u64 * self.inputs as u64 + self.gap as u64;
        let off = self.data.checked_add(stride.checked_mul(k as u64).ok_or(Error::TooBig)?).ok_or(Error::TooBig)?;
        if off > 1 << 44 {
            return Err(Error::TooBig);
        }
        Ok((off + ch.slot as u64 * width as u64, local, (self.spb - local).min(self.total - at)))
    }
}
struct Head<'a> {
    w: Window<File<'a>>,
    big: bool,
}
impl Head<'_> {
    fn b(&mut self, p: u64) -> Res<u8> {
        Ok(self.w.get(p, 1)?[0])
    }
    fn h(&mut self, p: u64) -> Res<u32> {
        let mut r = Rd::new(self.w.get(p, 2)?);
        Ok(if self.big { r.u16be()? } else { r.u16le()? } as u32)
    }
    fn d(&mut self, p: u64) -> Res<u32> {
        let mut r = Rd::new(self.w.get(p, 4)?);
        if self.big {
            r.u32be()
        } else {
            r.u32le()
        }
    }
    fn off(&mut self, p: u64) -> Res<u64> {
        Ok(self.d(p)? as u64)
    }
    fn coef(&mut self, c: &mut Channel, p: u64, gain: bool) -> Res<()> {
        for (j, v) in c.coef.iter_mut().enumerate() {
            *v = self.h(p + 2 * j as u64)? as i16
        }
        let q = p + 34 + 2 * gain as u64;
        c.init = Ima { value: self.h(q)? as i16 as i32, index: self.h(q + 2)? as i16 as i32 };
        Ok(())
    }
    fn ima(&mut self, c: &mut Channel, p: u64) -> Res<()> {
        c.init = Ima { value: self.h(p)? as i16 as i32, index: self.b(p + 2)?.min(88) as i32 };
        Ok(())
    }
    fn section(&mut self, id: u32, key: &[u8]) -> Res<u64> {
        for j in 0..self.h(16)?.min(16) {
            let p = 20 + 12 * j as u64;
            if self.h(p)? == id {
                let q = self.off(p + 4)?;
                if self.w.get(q, 4)? == key {
                    return Ok(q);
                }
            }
        }
        Err(Error::Bad("stream section"))
    }
}
fn nibbles(n: u32) -> u32 {
    n / 16 * 14 + (n % 16).saturating_sub(2)
}

fn nintendo(h: &mut Head, key: &[u8], index: u8, a: &mut Layout) -> Res<()> {
    let rev = matches!(key, b"RSTM" | b"RWAV");
    let wave = key.ends_with(b"WAV");
    h.big = rev || h.w.get(4, 2)? == [254, 255];
    let early = key == b"RSTM" && h.h(6)? == 1;
    let base = if rev {
        if early {
            h.h(12)? as u64
        } else {
            h.off(16)?
        }
    } else {
        h.section(if wave { 0x7000 } else { 0x4000 }, b"INFO")?
    };
    let zero = base + 8;
    let p = if wave || early { zero } else { zero + h.off(base + 12)? };
    a.code = Code::parse(h.b(p)?)?;
    a.rate = if rev { h.b(p + 3)? as u32 * 65536 + h.h(p + 4)? } else { h.d(p + 4)? };
    a.total = h.d(p + 12)?;
    let mut from = h.d(p + 8)?;
    if rev && wave && a.code == Code::Dsp {
        a.total = nibbles(a.total);
        from = nibbles(from)
    }
    if h.b(p + 1)? != 0 {
        a.start = from;
        a.end = a.total
    }
    if wave {
        let data = if rev { h.off(24)? } else { h.section(0x7001, b"DATA")? };
        a.inputs = if rev { h.b(p + 2)? as u32 } else { h.d(p + 20)? };
        a.all()?;
        let list = if rev { zero + h.off(p + 16)? } else { base + 28 };
        for c in &mut a.channels {
            let j = c.slot as u64;
            let (ptr, params) = if rev {
                let q = zero + h.off(list + 4 * j)?;
                (h.off(q)?, zero + h.off(q + 4)?)
            } else {
                let q = list + h.off(list + 8 + j * 8)?;
                (h.off(q + 4)?, q + h.off(q + 12)?)
            };
            c.data = data + 8 + ptr;
            if a.code == Code::Dsp {
                h.coef(c, params, rev)?
            } else if a.code == Code::Ima {
                h.ima(c, params)?
            }
        }
        return Ok(());
    }
    a.inputs = h.b(p + 2)? as u32;
    let q = p + if rev { 4 } else { 0 };
    a.block = h.d(q + 20)?;
    a.spb = h.d(q + 24)?;
    a.pad = h.d(q + 36)?;
    a.data = if rev { h.off(p + 16)? } else { h.section(0x4002, b"DATA")? + 8 + h.off(p + 52)? };
    if a.block == 0 {
        return Err(Error::Bad("stream block size"));
    }
    let tracks = zero + h.off(base + 20)?;
    if !early && tracks < h.w.len() && h.h(base + 16)? != 0 {
        let count = if rev { h.b(tracks)? as u32 } else { h.d(tracks)? };
        if count > 0 && count <= 255 {
            a.tracks = count as u8;
            if index >= a.tracks {
                return Err(Error::Missing);
            }
            let link = h.off(tracks + 8 + 8 * index as u64)?;
            let (list, n) = if rev {
                let q = zero + link + if h.b(tracks + 1)? != 0 { 8 } else { 0 };
                (q + 1, h.b(q)? as usize)
            } else {
                let q = tracks + link;
                let list = q + h.off(q + 8)?;
                (list + 4, h.d(list)? as usize)
            };
            if n > 8 {
                return Err(Error::TooBig);
            }
            a.slots(h.w.get(list, n)?)?;
        }
    }
    if a.channels.is_empty() {
        a.all()?
    }
    if matches!(a.code, Code::Dsp | Code::Ima) {
        let list = zero + h.off(base + 28)?;
        for c in &mut a.channels {
            let j = c.slot as u64;
            let params = if early {
                base + 56 + 48 * j
            } else {
                let q = if rev { zero } else { list } + h.off(list + 8 + 8 * j)?;
                let off = h.off(q + 4)?;
                if rev {
                    if off == 0 {
                        q + 8
                    } else {
                        zero + off
                    }
                } else {
                    q + off
                }
            };
            if a.code == Code::Dsp {
                h.coef(c, params, rev)?
            } else {
                h.ima(c, params)?
            }
        }
    }
    Ok(())
}
fn nds(h: &mut Head, a: &mut Layout, swav: bool) -> Res<()> {
    let kind = h.b(24)?;
    a.code = match kind {
        0 => Code::P8,
        1 => Code::P16,
        2 if swav => Code::Ima,
        2 => Code::DsIma,
        _ => return Err(Error::Unsupported("DS encoding")),
    };
    a.inputs = if swav { 1 } else { h.b(26)? as u32 };
    a.all()?;
    if swav {
        a.rate = h.h(26)?;
        let mut start = h.h(30)?;
        let mut words = start.checked_add(h.d(32)?).ok_or(Error::TooBig)?;
        let scale = match kind {
            0 => 4,
            1 => 2,
            _ => 8,
        };
        let c = &mut a.channels[0];
        c.data = 36;
        if kind == 2 {
            h.ima(c, 36)?;
            c.data += 4;
            start = start.saturating_sub(1);
            words = words.saturating_sub(1)
        }
        a.start = start * scale;
        a.total = words.checked_mul(scale).ok_or(Error::TooBig)?;
    } else {
        a.rate = h.h(28)?;
        a.start = h.d(32)?;
        a.total = h.d(36)?;
        a.data = h.off(40)?;
        a.block = h.d(48)?;
        a.spb = h.d(52)?;
        a.pad = h.d(56)?;
        if a.block == 0 {
            return Err(Error::Bad("STRM block"));
        }
    }
    if h.b(25)? != 0 {
        a.end = a.total
    }
    Ok(())
}
fn bwav(h: &mut Head, a: &mut Layout) -> Res<()> {
    a.inputs = h.h(14)?;
    a.all()?;
    a.rate = h.d(20)?;
    a.total = h.d(28)?;
    a.start = h.d(80)?;
    a.end = h.d(76)?;
    a.code = match h.h(16)? {
        0 => Code::P16,
        1 => Code::Dsp,
        _ => return Err(Error::Unsupported("BWAV encoding")),
    };
    for c in &mut a.channels {
        let p = 16 + c.slot as u64 * 76;
        c.data = h.off(p + 52)?;
        for (j, v) in c.coef.iter_mut().enumerate() {
            *v = h.h(p + 16 + 2 * j as u64)? as i16
        }
    }
    Ok(())
}

fn adx(h: &mut Head, a: &mut Layout) -> Res<()> {
    h.big = true;
    a.data = h.h(2)? as u64 + 4;
    let ty = h.b(4)?;
    let version = h.b(18)?;
    if !matches!(ty, 2..=4) || h.b(5)? != 18 || h.b(6)? != 4 || a.data < 20 {
        return Err(Error::Unsupported("ADX format"));
    }
    if h.b(19)? != 0 {
        return Err(Error::Unsupported("encrypted ADX"));
    }
    if !matches!(version, 3..=5) {
        return Err(Error::Unsupported("ADX version"));
    }
    a.code = Code::Adx(ty | if version == 3 { 128 } else { 0 });
    a.inputs = h.b(7)? as u32;
    a.all()?;
    a.rate = h.d(8)?;
    a.total = h.d(12)?;
    a.spb = 32;
    a.block = 18;
    if a.rate < 1000 {
        return Err(Error::Bad("ADX rate"));
    }
    let loops = if version == 4 { 24 + 4 * a.inputs.max(2) as u64 } else { 20 };
    if matches!(version, 3 | 4) && loops + 30 <= a.data && h.d(loops + 4)? != 0 {
        a.start = h.d(loops + 8)?;
        a.end = h.d(loops + 16)?
    }
    let z = libm::cos(core::f64::consts::TAU * h.h(16)? as f64 / a.rate as f64);
    let x = core::f64::consts::SQRT_2 - z;
    let y = core::f64::consts::SQRT_2 - 1.;
    let f = (x - libm::sqrt((x - y) * (x + y))) / y;
    for c in &mut a.channels {
        if version == 4 {
            let p = 24 + 4 * c.slot as u64;
            c.init = Ima { value: h.h(p)? as i16 as i32, index: h.h(p + 2)? as i16 as i32 }
        }
        if ty == 2 {
            c.coef[..8].copy_from_slice(&[0, 0, 3840, 0, 7360, -3328, 6272, -3520])
        } else {
            c.coef[0] = (8192. * f) as i16;
            c.coef[1] = (-4096. * f * f) as i16
        }
    }
    Ok(())
}
fn ast(h: &mut Head, a: &mut Layout, big: bool) -> Res<()> {
    h.big = big;
    if h.h(8)? != 1 || !matches!(h.w.get(64, 4)?, b"BLCK" | b"KCLB") {
        return Err(Error::Unsupported("AST encoding"));
    }
    a.inputs = h.h(12)?;
    a.all()?;
    a.rate = h.d(16)?;
    a.total = h.d(20)?;
    if h.h(14)? != 0 {
        a.start = h.d(24)?;
        a.end = h.d(28)?
    }
    a.data = 96;
    a.gap = 32;
    a.block = h.d(68)?;
    a.spb = a.block / 2;
    if a.spb == 0 || a.total == 0 || a.block > 1 << 24 {
        return Err(Error::Bad("AST block"));
    }
    let last = (a.total - 1) / a.spb;
    a.pad = h.d(68 + last as u64 * (a.block as u64 * a.inputs as u64 + 32))?;
    Ok(())
}
fn vag(h: &mut Head, a: &mut Layout, id: u8, probe: bool) -> Res<()> {
    h.big = true;
    a.code = Code::Vag;
    a.rate = h.d(16)?;
    let mut n = h.d(12)?;
    a.data = 48;
    a.inputs = 1;
    if id == b'i' {
        a.inputs = 2;
        a.data = 2048;
        h.big = false;
        a.block = h.d(8)?;
        h.big = true
    } else if id == b'2' {
        a.inputs = 2;
        a.data = 64;
        a.block = 2048
    } else if id == b'1' || matches!(h.d(4)?, 0x20001 | 0x30000) {
        if id == b'1' {
            a.data = 64
        }
        let ch = h.b(30)? as u32;
        if (2..=8).contains(&ch) {
            a.inputs = ch;
            a.block = 16;
            n /= ch
        }
    }
    if !a.block.is_multiple_of(16) || a.block > 1 << 20 || a.inputs > 1 && a.block == 0 {
        return Err(Error::Bad("VAG interleave"));
    }
    a.spb = a.block / 16 * 28;
    a.all()?;
    a.channels[0].data = a.data;
    let limit = h.w.len().saturating_sub(a.data) / a.inputs as u64;
    let frames = limit.min(if n == 0 { u32::MAX } else { n } as u64) / 16;
    a.total = (frames * 28).try_into().map_err(|_| Error::TooBig)?;
    let flag = |h: &mut Head, a: &Layout, j: u32| -> Res<u8> {
        let (p, k, _) = a.locate(&a.channels[0], j * 28)?;
        h.b(p + (k / 28) as u64 * 16 + 1)
    };
    if frames > 0 {
        flag(h, a, (frames as u32).saturating_sub(64))?; // the card is read forwards
    }
    for j in (0..frames as u32).rev().take(64) {
        let v = flag(h, a, j)? & 15;
        if v == 7 {
            if a.total == (j + 1) * 28 {
                a.total = j * 28
            }
            continue;
        }
        if v & 1 != 0 {
            a.total = (j + 1) * 28;
            if v & 2 != 0 && !probe {
                for i in 0..=j.min(2000000) {
                    if flag(h, a, i)? & 4 != 0 {
                        a.start = i * 28;
                        a.end = a.total;
                        break;
                    }
                }
            }
            break;
        }
    }
    Ok(())
}
fn dsp(h: &mut Head, a: &mut Layout) -> Res<()> {
    h.big = true;
    if !(4000..=192000).contains(&h.d(8)?) {
        h.big = false
    }
    a.rate = h.d(8)?;
    a.total = h.d(0)?;
    a.code = Code::Dsp;
    if !(4000..=192000).contains(&a.rate)
        || h.h(12)? > 1
        || h.h(14)? != 0
        || h.h(60)? != 0
        || h.h(62)? > 255
        || a.total > 1 << 28
        || nibbles(h.d(4)?) < a.total
    {
        return Err(Error::Bad("DSP header"));
    }
    if h.h(12)? == 1 {
        a.start = nibbles(h.d(16)?);
        a.end = (nibbles(h.d(20)?) + 1).min(a.total)
    }
    let ch = h.h(74)?;
    let step = h.h(76)? * 8;
    let plane = a.total.div_ceil(14) * 8;
    let pair = h.w.len() > 192 && h.d(96)? == a.total && h.d(104)? == a.rate;
    // A pair of complete files (DDSP) is sometimes given the mono ending.
    // Only claim it when the channel boundaries and both headers agree.
    let half = h.w.len() / 2;
    if !pair
        && h.w.len() % 2 == 0
        && half >= 96 + plane as u64
        && half - 96 - plane as u64 <= 0x800
        && h.d(half)? == a.total
        && h.d(half + 4)? == h.d(4)?
        && h.d(half + 8)? == a.rate
        && h.h(half + 12)? == h.h(12)?
        && h.h(half + 14)? == 0
        && h.h(half + 60)? == 0
        && h.h(half + 62)? == h.b(half + 96)? as u32
        && h.h(62)? == h.b(96)? as u32
    {
        a.inputs = 2;
        a.all()?;
        for c in &mut a.channels {
            let head = c.slot as u64 * half;
            h.coef(c, head + 28, true)?;
            c.data = head + 96;
        }
        return Ok(());
    }
    a.inputs = if pair {
        if (2..=8).contains(&ch) {
            ch
        } else {
            2
        }
    } else {
        1
    };
    a.all()?;
    a.data = 96 * a.inputs as u64;
    if pair && step > 0 {
        a.block = step;
        a.spb = step / 8 * 14
    }
    // the last blocks are as short as they need to be, or filled up
    if a.block > 0 && h.w.len() < a.data + (plane.next_multiple_of(step) * a.inputs) as u64 {
        a.pad = plane % step
    }
    for c in &mut a.channels {
        h.coef(c, 96 * c.slot as u64 + 28, true)?;
        c.data = a.data + c.slot as u64 * plane as u64
    }
    Ok(())
}

struct Game {
    a: Layout,
    at: u32,
    hist: [Ima; 8],
    marks: Vec<[Ima; 8]>,
    /// Where the channels lie far apart each has a part of it of its own
    cache: Vec<u8>,
    lanes: usize,
    /// What each part holds: place in the file, bytes
    held: [(u64, usize); 8],
}
pub(crate) fn other(key: &[u8]) -> bool {
    matches!(
        key,
        b"IDSP"
            | b"KTSS"
            | b"BNS "
            | b" HAL"
            | b"MADP"
            | b"RWSD"
            | b"SShd"
            | b"VgS!"
            | b"XVAG"
            | b"THP\0"
            | b"OPUS"
            | b"sadf"
            | b"\x01\0\0\x80"
            | [b'M', b'S', b'F', 0..=0x7f]
    )
}
fn game(s: File, index: u8, probe: bool) -> Res<Track> {
    if s.len() > 1 << 44 {
        return Err(Error::TooBig);
    }
    let key = read::<4>(s, 0)?;
    // HPS indexing visits many scattered 32-byte headers before playback.
    let mut h = Head { w: Window::new(s, if &key == b" HAL" { 512 } else { 8192 }), big: false };
    let mut a = Layout::default();
    match &key {
        b"RSTM" | b"CSTM" | b"FSTM" | b"RWAV" | b"CWAV" | b"FWAV" => nintendo(&mut h, &key, index, &mut a)?,
        b"BWAV" => bwav(&mut h, &mut a)?,
        // GameCube and Wii: the same four letters as on the DS, told apart by the first block's sign
        b"STRM" | b"MRTS" if matches!(h.w.get(64, 4), Ok(b"BLCK" | b"KCLB")) => ast(&mut h, &mut a, key[0] == b'S')?,
        b"SWAV" | b"STRM" => nds(&mut h, &mut a, &key == b"SWAV")?,
        b"VAGp" | b"VAGi" | b"VAG1" | b"VAG2" => vag(&mut h, &mut a, key[3], probe)?,
        b"STRG" | b"GRTS" => ast(&mut h, &mut a, key[0] == b'S')?,
        [128, 0, _, _] => adx(&mut h, &mut a)?,
        _ if other(&key) || matches!(h.d(8), Ok(0x80000001)) || matches!(h.d(16), Ok(0x80000001)) => {
            return single::parse(&mut h, &key, index, probe)
        }
        _ => dsp(&mut h, &mut a)?,
    }
    a.big = h.big;
    if index >= a.tracks.max(1) {
        return Err(Error::Missing);
    }
    if a.block > 0 && a.data == 0 || a.block == 0 && a.channels.iter().any(|c| c.data == 0) {
        return Err(Error::Short);
    }
    finish(a, h.w.len())
}
fn finish(a: Layout, end: u64) -> Res<Track> {
    if !(1000..=384000).contains(&a.rate) || a.total == 0 || a.total > 1 << 31 || a.block > 1 << 24 || a.pad > 1 << 24 {
        return Err(Error::Bad("stream dimensions"));
    }
    let (unit, width) = a.code.shape();
    if a.block != 0 && (a.spb == 0 || a.spb > 1 << 26 || a.skip >= a.spb || a.spb.div_ceil(unit) * width > a.block) {
        return Err(Error::Bad("stream geometry"));
    }
    for c in &a.channels {
        let (p, k, _) = a.locate(c, a.total - 1)?;
        let need = k as u64 / unit as u64 * width as u64
            + if a.code == Code::Dsp { 2 + (k % 14 / 2) as u64 } else { width as u64 }
            + if a.code == Code::DsIma { 4 } else { 0 };
        if p + need > end {
            return Err(Error::Short);
        }
    }
    Ok(repeat::wrap(game_stream(&a)?, Box::new(Game::new(a))))
}
fn game_stream(a: &Layout) -> Res<Stream> {
    let ch = a.channels.len() as u32;
    let mut t = stream(Codec::Pcm, a.rate, ch, 16, Some(a.total as u64), 1024, 2048 * ch)?;
    t.pcm = Some(Format { kind: Kind::Int, bytes: 2, big_endian: false, channels: ch as u8 });
    t.extra.extend_from_slice(b"GAME");
    t.extra.extend_from_slice(&a.start.to_le_bytes());
    t.extra.extend_from_slice(&a.end.to_le_bytes());
    t.extra.push(a.tracks.max(1));
    Ok(t)
}
impl Game {
    fn new(a: Layout) -> Self {
        let ch = a.channels.len();
        let lanes = if (a.block == 0 && a.code != Code::Dtk) || a.block * ch as u32 >= 16384 { ch } else { 1 };
        let mut hist = [Ima::default(); 8];
        for (v, c) in hist.iter_mut().zip(&a.channels) {
            *v = c.init;
        }
        Self { a, at: 0, hist, marks: Vec::new(), cache: Vec::new(), lanes, held: [(0, 0); 8] }
    }
    fn fetch(&mut self, s: File, c: usize, p: u64, n: usize) -> Res<&[u8]> {
        // 1024 frames of 16 bits are the most that is asked for at once
        let size = (16384 / self.lanes).max(4096);
        if self.cache.is_empty() {
            self.cache.try_reserve_exact(size * self.lanes).map_err(|_| Error::NoMemory)?;
            self.cache.resize(size * self.lanes, 0)
        }
        let c = if self.lanes > 1 { c } else { 0 };
        let cache = &mut self.cache[c * size..][..size];
        let (base, have) = &mut self.held[c];
        if p < *base || p + n as u64 > *base + *have as u64 {
            *have = 0;
            *base = p;
            // A read may cross a short backing extent even before EOF.
            while *have < n {
                let got = s.read_at(p + *have as u64, &mut cache[*have..])?;
                if got == 0 {
                    break;
                }
                *have += got;
            }
        }
        if p + n as u64 > *base + *have as u64 {
            return Err(Error::Short);
        }
        let k = (p - *base) as usize;
        Ok(&cache[k..k + n])
    }
    fn run(&mut self, s: File, out: Option<&mut [u8]>) -> Res<Option<Packet>> {
        if self.at >= self.a.total {
            return Ok(None);
        }
        let n = (self.a.total - self.at).min(1024) as usize;
        let ch = self.a.channels.len();
        if out.as_ref().is_some_and(|b| b.len() < 2 * ch * n) {
            return Err(Error::Short);
        }
        if self.at.is_multiple_of(32768) && self.at / 32768 == self.marks.len() as u32 && self.marks.len() < 4096 {
            self.marks.try_reserve(1).map_err(|_| Error::NoMemory)?;
            self.marks.push(self.hist);
        }
        let at = self.at;
        self.decode(s, out, n)?;
        packet(2 * n * ch, at as u64, n as u32)
    }
    #[optimize(speed)]
    fn decode(&mut self, s: File, mut out: Option<&mut [u8]>, n: usize) -> Res<()> {
        let ch = self.a.channels.len();
        let code = self.a.code;
        let big = self.a.big;
        let (unit, width) = code.shape();
        let tile = self.a.tile as usize;
        let inputs = self.a.inputs as usize;
        let mut states = self.hist;
        for (c, state) in states.iter_mut().enumerate().take(ch) {
            let info = self.a.channels[c];
            let mut j = 0;
            while j < n {
                let (mut p, k, room) = self.a.locate(&info, self.at + j as u32)?;
                if code == Code::DsIma {
                    if k == 0 {
                        let b = self.fetch(s, c, p, 4)?;
                        *state = Ima { value: i16::from_le_bytes([b[0], b[1]]) as i32, index: b[2].min(88) as i32 }
                    }
                    p += 4
                }
                let first = k % unit;
                let m = room.min((n - j) as u32);
                let len = if code == Code::Dsp {
                    let count = first + m;
                    (count - 1) / 14 * 8 + 2 + ((count - 1) % 14) / 2
                } else {
                    (first + m).div_ceil(unit) * width
                };
                let mut frame = [0u8; 8];
                let b: &[u8] = if tile != 0 {
                    // G1L / NDP weave bytes inside the frame. Read the group into
                    // the shared cache once, then gather just this channel.
                    let base = p - info.slot as u64 * 8;
                    let all = self.fetch(s, 0, base, inputs * 8)?;
                    for (part, dst) in frame.chunks_exact_mut(tile).enumerate() {
                        let off = (part * inputs + info.slot as usize) * tile;
                        dst.copy_from_slice(&all[off..off + tile]);
                    }
                    &frame
                } else {
                    self.fetch(s, c, p + (k / unit) as u64 * width as u64, len as usize)?
                };
                if code == Code::Dtk && c == 0 && !b.chunks_exact(32).all(recordings::dtk_header) {
                    return Err(Error::Bad("DTK predictor"));
                }
                for x in 0..m as usize {
                    let i = first as usize + x;
                    let value = match code {
                        Code::Unsigned => ((b[i] as i16) - 128) << 8,
                        Code::Wwise => {
                            if i == 0 {
                                let v = [b[0], b[1]];
                                state.value = if big { i16::from_be_bytes(v) } else { i16::from_le_bytes(v) } as i32;
                                state.index = b[2].min(88) as i32;
                                state.value as i16
                            } else {
                                state.step(b[4 + (i - 1) / 2] >> ((i - 1) % 2 * 4), false)
                            }
                        }
                        Code::P8 => (b[i] as i8 as i16) << 8,
                        Code::P16 => {
                            let v = [b[2 * i], b[2 * i + 1]];
                            if big {
                                i16::from_be_bytes(v)
                            } else {
                                i16::from_le_bytes(v)
                            }
                        }
                        Code::RawIma(high) => state.step(b[i / 2] >> ((i % 2 ^ high as usize) * 4), true),
                        Code::Procyon => recordings::procyon(&b[i / 30 * 16..], i % 30, state),
                        Code::Dtk => recordings::dtk(&b[i / 28 * 32..], i % 28, c, state),
                        Code::Ima | Code::DsIma => {
                            let v = state.step(b[i / 2] >> (i % 2 * 4), true).max(-32767);
                            state.value = v as i32;
                            v
                        }
                        _ => predict(
                            code,
                            &b[i / unit as usize * width as usize..],
                            i % unit as usize,
                            &info.coef,
                            state,
                        ),
                    };
                    if let Some(out) = out.as_mut() {
                        let dest = ((j + x) * ch + c) * 2;
                        out[dest..dest + 2].copy_from_slice(&value.to_le_bytes())
                    }
                }
                j += m as usize
            }
        }
        self.hist = states;
        self.at += n as u32;
        Ok(())
    }
}
fn predict(code: Code, b: &[u8], i: usize, co: &[i16; 16], h: &mut Ima) -> i16 {
    let byte = b[if code == Code::Dsp { 1 } else { 2 } + i / 2];
    let high = i % 2 == usize::from(code == Code::Vag);
    let q = (if high { byte as i8 >> 4 } else { (byte << 4) as i8 >> 4 }) as i64;
    let a = h.value as i64;
    let d = h.index as i64;
    let value = match code {
        Code::Dsp => {
            let k = ((b[0] >> 4) & 7) as usize * 2;
            ((q << (11 + (b[0] & 15))) + 1024 + co[k] as i64 * a + co[k + 1] as i64 * d) >> 11
        }
        Code::Adx(ty) => {
            let early = ty & 128 != 0;
            let ty = ty & 127;
            let word = u16::from_be_bytes([b[0], b[1]]);
            let k = if ty == 2 { (word >> 13) as usize % 4 * 2 } else { 0 };
            let scale = if word & 32768 != 0 {
                0
            } else if ty == 3 {
                word as i64 + 1
            } else if ty == 4 {
                4096 >> (word & 15)
            } else {
                (word & 8191) as i64 + 1
            };
            let x = co[k] as i64 * a;
            let y = co[k + 1] as i64 * d;
            q * scale + if early { (x >> 12) + (y >> 12) } else { (x + y) >> 12 }
        }
        _ => {
            let (c1, c2) = [(0, 0), (60, 0), (115, -52), (98, -55), (122, -60)]
                .get((b[0] >> 4) as usize)
                .copied()
                .unwrap_or_default();
            let shift = if b[0] & 15 > 12 { 9 } else { b[0] & 15 };
            if b[1] & 15 == 7 {
                0
            } else {
                ((q * 4096) >> shift) + ((a * c1 + d * c2) >> 6)
            }
        }
    };
    h.index = h.value;
    let clipped = value.clamp(-32768, 32767);
    h.value = if code == Code::Vag { value.clamp(i32::MIN as i64, i32::MAX as i64) } else { clipped } as i32;
    clipped as i16
}
impl Reader for Game {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        self.run(s, Some(out))
    }
    fn seek(&mut self, s: File, t: &Stream, to: u64) -> Res<u64> {
        if to >= t.length() {
            self.at = self.a.total;
            return Ok(t.length());
        }
        let goal = to as u32 / 1024 * 1024;
        if matches!(self.a.code, Code::P8 | Code::P16) {
            self.at = goal;
            return Ok(goal as u64);
        }
        if self.at > goal || goal - self.at > 32768 {
            let k = ((goal / 32768) as usize).min(self.marks.len().saturating_sub(1));
            self.at = k as u32 * 32768;
            if let Some(v) = self.marks.get(k) {
                self.hist = *v
            } else {
                for (v, c) in self.hist.iter_mut().zip(&self.a.channels) {
                    *v = c.init
                }
            }
        }
        if goal - self.at > 32_000_000 {
            return Err(Error::TooBig);
        }
        while self.at < goal {
            self.run(s, None)?;
        }
        Ok(self.at as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nibbles_and_clipping() {
        let mut h = Ima::default();
        let coef = [0; 16];
        let b = [0, 0x1f, 0, 0, 0, 0, 0, 0];
        assert_eq!(predict(Code::Dsp, &b, 0, &coef, &mut h), 1);
        assert_eq!(predict(Code::Dsp, &b, 1, &coef, &mut h), -1);
        assert_eq!(predict(Code::Adx(3), &[0, 2, 0x8f], 0, &coef, &mut h), -24);
        assert_eq!(predict(Code::Vag, &[12, 0, 0x8f], 0, &coef, &mut h), -1);
        assert_eq!(predict(Code::Vag, &[12, 0, 0x8f], 1, &coef, &mut h), -8);
    }
    #[test]
    fn ast_has_the_name_of_another() {
        let mut b = alloc::vec![0;96];
        b[..4].copy_from_slice(b"STRM");
        (b[9], b[13], b[23], b[67], b[71]) = (1, 2, 3, b'K', 32); // PCM, 2 channels, 3 frames, blocks of 32 bytes
        b[64..67].copy_from_slice(b"BLC");
        b[18..20].copy_from_slice(&32000u16.to_be_bytes());
        for x in 1..=32u8 {
            b.extend([0, x]);
        }
        let mut d = crate::open(Box::new(alloc::sync::Arc::new(b)), "a.ast").unwrap();
        let mut out = [0; 4096];
        assert_eq!(d.next(&mut out).unwrap().unwrap().frames, 3);
        assert_eq!(out[..12], [1, 0, 17, 0, 2, 0, 18, 0, 3, 0, 19, 0]);
    }
    #[test]
    fn wave_loop() {
        let mut b = alloc::vec![0;44];
        b[..4].copy_from_slice(b"SWAV");
        b[16..20].copy_from_slice(b"DATA");
        b[24..28].copy_from_slice(&[1, 1, 128, 62]);
        b[30] = 1;
        b[32] = 1;
        let d = crate::open(Box::new(alloc::sync::Arc::new(b)), "").unwrap();
        assert_eq!(d.stream().loop_points(), Some((2, 4)));
    }
}

#[test]
fn select_second_track() {
    // Two one-channel tracks reference the planes in reverse order.
    let mut b = alloc::vec![0;280];
    b[..4].copy_from_slice(b"CSTM");
    b[4..6].copy_from_slice(&[255, 254]);
    b[16] = 2;
    b[21] = 64;
    b[24] = 64;
    b[32] = 2;
    b[33] = 64;
    b[37] = 1;
    b[64..68].copy_from_slice(b"INFO");
    b[76] = 32;
    b[80] = 1;
    b[84] = 96;
    b[104..108].copy_from_slice(&[1, 1, 2, 0]);
    b[108..112].copy_from_slice(&32000u32.to_le_bytes());
    b[112] = 2;
    b[116] = 4;
    b[120] = 1;
    b[124] = 8;
    b[128] = 4;
    b[140] = 8;
    b[168] = 2;
    b[176] = 24;
    b[184] = 48;
    b[200] = 12;
    b[204] = 1;
    b[208] = 1;
    b[224] = 12;
    b[228] = 1;
    b[232] = 0;
    b[256..260].copy_from_slice(b"DATA");
    b[264] = 7;
    b[272] = 9;
    let src = alloc::sync::Arc::new(b);
    for (id, value) in [(0, 9), (1, 7)] {
        let mut d = open_track(Box::new(src.clone()), id).unwrap();
        assert_eq!(d.stream().track_count(), 2);
        assert_eq!(d.stream().loop_points(), Some((2, 4)));
        let mut out = [0; 8];
        assert_eq!(d.next(&mut out).unwrap().unwrap().len, 8);
        assert_eq!(out[0], value);
        // the same by its name, where the first one is 1
        let mut d = crate::open(Box::new(src.clone()), &alloc::format!("a.bcstm*{}", id + 1)).unwrap();
        d.next(&mut out).unwrap();
        assert_eq!(out[0], value);
    }
    assert_eq!(crate::probe(&mut src.clone(), "a.bcstm").unwrap().pieces.len(), 2);
    assert!(crate::open(Box::new(src.clone()), "a.bcstm*3").is_err());
    assert!(open_track(Box::new(src), 2).is_err());
}
