// SPDX-License-Identifier: MIT
//! DTS-HD Master Audio. A complete sync XLL frame must be present in the
//! selected asset. Neither EXSS sync nor a filename identifies lossless data.
//! ETSI TS 102 114 v1.5.1, extension-substream and lossless syntax (§7-8).
use crate::render::Beside;
use crate::second::{
    bytes, owned, read, stream, Box, Codec, Demux, Error, File, Packet, Reader, Res, Source, Stream, Track, Vec,
};

const CORE: [u8; 4] = [0x7f, 0xfe, 0x80, 1];
const EXSS: [u8; 4] = *b"dX %";
const SYNC: [u8; 4] = [0x41, 0xa2, 0x95, 0x47];
const BAD: Error = Error::Bad("DTS-HD XLL");
const UNSUPPORTED: Error = Error::Unsupported("DTS-HD XLL profile");
const PACKET_LIMIT: u32 = 128 * 1024;
const PREFIX_LIMIT: u32 = 12288;
const RATES: [u32; 16] = [
    8000, 16000, 32000, 64000, 128000, 22050, 44100, 88200, 176400, 352800, 12000, 24000, 48000, 96000, 192000, 384000,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub rate: u32,
    pub channels: u8,
    /// PCM precision, not the width of the storage word.
    pub bits: u8,
    pub frames: u32,
    pub len: u32,
    /// Size of the standalone legacy frame, excluding alignment bytes.
    pub core_len: u32,
    pub residual: bool,
    pub mask: u32,
    /// Lossless sync, relative to the beginning of the whole access unit.
    pub offset: u32,
    pub sync: bool,
}
impl Frame {
    pub(crate) fn compatible(&self, other: Self) -> bool {
        self.rate == other.rate
            && self.channels == other.channels
            && self.bits == other.bits
            && self.frames == other.frames
            && self.mask == other.mask
            && (self.core_len == 0) == (other.core_len == 0)
    }
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    end: usize,
}
impl<'a> Bits<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, at: 0, end: data.len() * 8 }
    }
    fn take(&mut self, n: u32) -> Res<u32> {
        if n > 32 || n as usize > self.end - self.at {
            return Err(BAD);
        }
        let stop = self.at + n as usize;
        let mut v = 0u32;
        while self.at < stop {
            let offset = self.at & 7;
            let count = (8 - offset).min(stop - self.at);
            let word = self.data[self.at / 8] as u32;
            v = (v << count) | ((word >> (8 - offset - count)) & ((1 << count) - 1));
            self.at += count;
        }
        Ok(v)
    }
    fn skip(&mut self, n: u32) -> Res<()> {
        if n as usize > self.end - self.at {
            return Err(BAD);
        }
        self.at += n as usize;
        Ok(())
    }
    fn flag(&mut self) -> Res<bool> {
        Ok(self.take(1)? != 0)
    }
    fn frequency(&mut self) -> Res<u32> {
        Ok(RATES[self.take(4)? as usize])
    }
}

const fn crc_table() -> [u16; 256] {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u16) << 8;
        let mut j = 0;
        while j < 8 {
            c = if c & 0x8000 != 0 { (c << 1) ^ 0x1021 } else { c << 1 };
            j += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}
static CHECK: [u16; 256] = crc_table();
fn checksum(data: &[u8]) -> u16 {
    let mut c = 0xffff;
    for &v in data {
        c = (c << 8) ^ CHECK[((c >> 8) as u8 ^ v) as usize];
    }
    c
}
fn protected(data: &[u8], skip: usize, size: usize) -> Res<Bits<'_>> {
    let part = data.get(..size).ok_or(Error::Short)?;
    if size < skip + 2 || checksum(&part[skip..]) != 0 {
        return Err(Error::Bad("DTS-HD checksum"));
    }
    let mut reader = Bits::new(&part[..size - 2]);
    reader.at = skip * 8;
    Ok(reader)
}

#[derive(Clone, Copy)]
struct Layout {
    core_len: u32,
    core_rate: u32,
    core_frames: u32,
    start: u32,
    header: u32,
    ext: u32,
    wide: bool,
}
impl Layout {
    fn size(self) -> u32 {
        self.start + self.ext
    }
}

pub(crate) fn candidate(head: &[u8]) -> bool {
    head.starts_with(&CORE) || head.starts_with(&EXSS) || head.starts_with(b"DTSHDH")
}

// Determine boundaries before reading anything in the next packet.
// CD-style 14-bit and swapped cores stay on the original DTS path.
fn layout(s: File, pos: u64, end: u64) -> Res<Option<Layout>> {
    if end > s.len() || pos > end || end - pos < 4 {
        return Err(Error::Short);
    }
    let tag = read::<4>(s, pos)?;
    let (core_len, core_rate, core_frames) = if tag == CORE {
        if end - pos < 16 {
            return Err(Error::Short);
        }
        let core = crate::ac3::header(s, pos, None)?;
        if core.codec != Codec::Dts || core.len as u64 > end - pos {
            return Err(BAD);
        }
        (core.len, core.rate, core.frames)
    } else if tag == EXSS {
        (0, 0, 0)
    } else {
        return Ok(None);
    };
    let start = (core_len + 3) & !3;
    if end - pos < start as u64 + 4 {
        return Ok(None);
    }
    let at = pos + start as u64;
    if read::<4>(s, at)? != EXSS {
        return Ok(None);
    }
    if end - at < 10 {
        return Err(Error::Short);
    }
    let header = read::<10>(s, at)?;
    let mut b = Bits::new(&header[5..]);
    if b.take(2)? != 0 {
        return Err(UNSUPPORTED);
    }
    let wide = b.flag()?;
    let header = b.take(if wide { 12 } else { 8 })? + 1;
    let ext = b.take(if wide { 20 } else { 16 })? + 1;
    if header < 12 || ext <= header {
        return Err(BAD);
    }
    if ext as u64 > end - at {
        return Err(Error::Short);
    }
    if ext + start > PACKET_LIMIT {
        return Err(UNSUPPORTED);
    }
    Ok(Some(Layout { core_len, core_rate, core_frames, start, header, ext, wide }))
}

struct Asset {
    rate: u32,
    channels: u32,
    bits: u32,
    direct: bool,
    start: usize,
    size: u32,
    clock: u32,
    period: u32,
}
fn speakers(mask: u32) -> u32 {
    mask.count_ones() + (mask & 0xae66).count_ones()
}

// Only one presentation/asset is decoded by the target backend. Optional
// mixing descriptors still need to be bounded even when no mix is requested.
fn asset(data: &[u8], layout: Layout) -> Res<Option<Asset>> {
    let mut b = match protected(data, 5, layout.header as usize) {
        Err(Error::Bad(_)) if data.get(layout.header as usize..).is_some_and(|d| !d.starts_with(&SYNC)) => {
            // Legacy DTS-HD can have an opaque (non-XLL) extension.
            return Err(UNSUPPORTED);
        }
        other => other?,
    };
    let width = if layout.wide { 20 } else { 16 };
    b.skip(3 + if layout.wide { 12 } else { 8 } + width)?;
    if !b.flag()? {
        return Err(UNSUPPORTED);
    }
    let clock = match b.take(2)? {
        0 => 32000,
        1 => 44100,
        2 => 48000,
        _ => return Err(BAD),
    };
    let period = (1 + b.take(3)?) * 512;
    if b.flag()? {
        b.skip(36)?;
    }
    if b.take(6)? != 0 {
        return Err(UNSUPPORTED);
    }
    if !b.flag()? || b.take(8)? != 1 {
        return Err(UNSUPPORTED);
    }
    let mut mixes = [0u32; 4];
    let mut count = 0;
    if b.flag()? {
        b.skip(2)?;
        let n = (b.take(2)? + 1) * 4;
        count = (b.take(2)? + 1) as usize;
        for v in &mut mixes[..count] {
            *v = speakers(b.take(n)?);
            if *v == 0 {
                return Err(BAD);
            }
        }
    }
    let asset_len = b.take(width)? + 1;
    if asset_len > layout.ext - layout.header {
        return Err(BAD);
    }
    let start = b.at;
    let limit = start + (b.take(9)? as usize + 1) * 8;
    if limit > b.end || limit < b.at {
        return Err(BAD);
    }
    b.end = limit;
    b.skip(3)?;
    if b.flag()? {
        b.skip(4)?;
    }
    if b.flag()? {
        b.skip(24)?;
    }
    if b.flag()? {
        let n = b.take(10)? + 1;
        b.skip(n * 8)?;
    }
    let bits = b.take(5)? + 1;
    let rate = b.frequency()?;
    let channels = b.take(8)? + 1;
    if channels > 8 || bits > 24 || rate > 192000 {
        return Err(UNSUPPORTED);
    }
    let direct = b.flag()?;
    let (mut stereo, mut six) = (false, false);
    if direct {
        stereo = channels > 2 && b.flag()?;
        six = channels > 6 && b.flag()?;
        let mut mask_width = 0;
        if b.flag()? {
            mask_width = (b.take(2)? + 1) * 4;
            if speakers(b.take(mask_width)?) != channels {
                return Err(BAD);
            }
        }
        let remap = b.take(3)? as usize;
        if remap > 0 && mask_width == 0 {
            return Err(BAD);
        }
        let mut tables = [0; 7];
        for n in &mut tables[..remap] {
            *n = speakers(b.take(mask_width)?);
        }
        for &n in &tables[..remap] {
            let width = b.take(5)? + 1;
            for _ in 0..n {
                let len = b.take(width)?.count_ones();
                b.skip(len * 5)?;
            }
        }
    } else {
        b.skip(3)?;
    }
    let drc = b.flag()?;
    if drc {
        b.skip(8)?;
    }
    if b.flag()? {
        b.skip(5)?;
    }
    if stereo && drc {
        b.skip(8)?;
    }
    if count > 0 && b.flag()? {
        b.skip(7)?;
        let code = b.take(2)?;
        b.skip(if code == 3 { 8 } else { 3 })?;
        let per_channel = b.flag()?;
        for &n in &mixes[..count] {
            b.skip(if per_channel { n * 6 } else { 6 })?;
        }
        let inputs = channels + u32::from(stereo) * 2 + u32::from(six) * 6;
        for &n in &mixes[..count] {
            for _ in 0..inputs {
                let len = b.take(n)?.count_ones();
                b.skip(len * 6)?;
            }
        }
    }
    match b.take(2)? {
        0 => {
            let mask = b.take(12)?;
            if mask & 0x200 == 0 {
                return Ok(None);
            }
            if mask & !0x20f != 0 {
                return Err(UNSUPPORTED);
            }
        }
        1 => (),
        _ => return Ok(None),
    }
    let size = b.take(width)? + 1;
    // PBR can split a lossless frame across several access units. A core
    // may still be selected at open, but these are not independent frames.
    if !b.flag()? {
        return Err(UNSUPPORTED);
    }
    b.skip(4)?;
    let delay = b.take(5)? + 1;
    if b.take(delay)? != 0 || b.take(width)? != 0 {
        return Err(UNSUPPORTED);
    }
    b.skip(3)?;
    if size > asset_len || size < 12 {
        return Err(BAD);
    }
    Ok(Some(Asset { rate, channels, bits, direct, start: layout.header as usize, size, clock, period }))
}

struct Common {
    sets: u32,
    segments: u32,
    samples: u32,
    nav_bits: u32,
    crc: u32,
    mask_bits: u32,
    lsb: bool,
}
fn common(data: &[u8], size: u32) -> Res<(Common, usize)> {
    if data.get(..4) != Some(&SYNC) {
        return Err(BAD);
    }
    let mut b = Bits::new(data.get(4..6).ok_or(Error::Short)?);
    if b.take(4)? != 0 {
        return Err(UNSUPPORTED);
    }
    let len = b.take(8)? as usize + 1;
    let mut b = protected(data, 4, len)?;
    b.skip(12)?;
    let width = b.take(5)? + 1;
    let frame_len = b.take(width)?.checked_add(1).ok_or(BAD)?;
    if frame_len > size {
        return Err(Error::Short);
    }
    if frame_len != size {
        return Err(UNSUPPORTED);
    }
    let sets = b.take(4)? + 1;
    let segments = 1u32 << b.take(4)?;
    let samples = 1u32 << b.take(4)?;
    if sets > 3 || sets * segments > 1024 || samples <= 1 || samples * segments > 8192 {
        return Err(UNSUPPORTED);
    }
    let nav_bits = b.take(5)? + 1;
    let crc = b.take(2)?;
    let lsb = b.flag()?;
    let mask_bits = b.take(5)? + 1;
    if lsb {
        b.skip(4)?;
    }
    Ok((Common { sets, segments, samples, nav_bits, crc, mask_bits, lsb }, len))
}

#[derive(Clone, Copy, Default)]
struct ChannelSet {
    mask: u32,
    rate: u32,
    bits: u32,
    storage: u32,
    residual: bool,
    lsb: [usize; 2],
}

fn channel_set(data: &[u8], header: &Common, primary: bool, prior: u32, direct: bool) -> Res<(ChannelSet, usize)> {
    let len = (u16::from_be_bytes(data.get(..2).ok_or(Error::Short)?.try_into().map_err(|_| BAD)?) >> 6) as usize + 1;
    let mut b = protected(data, 0, len)?;
    b.skip(10)?;
    let n = b.take(4)? + 1;
    if n > 8 || prior + n > 8 {
        return Err(UNSUPPORTED);
    }
    let residual = b.take(n)? != (1 << n) - 1;
    let bits = b.take(5)? + 1;
    let storage = b.take(5)? + 1;
    let rate = b.frequency()?;
    if !matches!(storage, 16 | 20 | 24) || bits > storage || rate > 192000 || b.take(4)? != 0 {
        return Err(UNSUPPORTED);
    }
    let mut downmix = false;
    let mask = if direct {
        if b.flag()? != primary {
            return Err(BAD);
        }
        let matrix = b.flag()?;
        downmix = matrix && b.flag()?;
        let rows = if matrix && primary { *[1, 2, 2, 3, 3, 4, 4].get(b.take(3)? as usize).ok_or(BAD)? } else { prior };
        if !b.flag()? && header.sets > 1 {
            return Err(UNSUPPORTED);
        }
        if matrix {
            for _ in 0..rows {
                if !primary && !(41..242).contains(&(b.take(9)? & 255)) {
                    return Err(BAD);
                }
                for _ in 0..n {
                    if b.take(9)? & 255 >= 242 {
                        return Err(BAD);
                    }
                }
            }
        }
        if !b.flag()? {
            return Err(UNSUPPORTED);
        }
        let m = b.take(header.mask_bits)?;
        if m.count_ones() != n {
            return Err(BAD);
        }
        // Only speaker positions with an explicit stereo fold-down are used.
        if m & !0x607ff != 0 || (m & 0x18 != 0 && m & 0x600 != 0) {
            return Err(UNSUPPORTED);
        }
        m
    } else {
        if n != 2 || header.sets != 1 || b.flag()? {
            return Err(UNSUPPORTED);
        }
        6
    };
    let bands = if rate > 96000 {
        if b.flag()? {
            return Err(UNSUPPORTED);
        }
        2
    } else {
        1
    };
    let mut lsb = [0; 2];
    for (band, lsb) in lsb.iter_mut().take(bands).enumerate() {
        if b.flag()? && n > 1 {
            let width = 32 - (n - 1).leading_zeros();
            let mut seen = 0;
            for _ in 0..n {
                let pos = b.take(width)?;
                if pos >= n || seen & (1u32 << pos) != 0 {
                    return Err(BAD);
                }
                seen |= 1u32 << pos;
            }
            for _ in 0..n / 2 {
                if b.flag()? {
                    b.skip(7)?;
                }
            }
        }
        let mut zeros = 0;
        let mut coefficients = 0;
        for _ in 0..n {
            let order = b.take(4)?;
            if order > header.samples {
                return Err(BAD);
            }
            if order == 0 {
                zeros += 1;
            }
            coefficients += order;
        }
        b.skip(2 * zeros)?;
        for _ in 0..coefficients {
            if b.take(8)? == 255 {
                return Err(BAD);
            }
        }
        if band != 0 && downmix {
            b.skip(1)?;
        }
        if if band == 0 { header.lsb } else { b.flag()? } {
            let len = b.take(header.nav_bits)?;
            if len > PACKET_LIMIT {
                return Err(BAD);
            }
            let crc = header.crc == 3 || (band == 0 && header.crc > 1);
            *lsb = len as usize + if len != 0 && crc { 2 } else { 0 };
            let mut low = 0;
            for _ in 0..n {
                low += b.take(4)?;
            }
            if (low * header.samples).div_ceil(8) > len {
                return Err(BAD);
            }
        }
        if if band == 0 { header.lsb } else { b.flag()? } {
            b.skip(4 * n)?;
        }
    }
    Ok((ChannelSet { mask, rate, bits, storage, residual, lsb }, len))
}

fn validate(data: &[u8], layout: Layout, full: bool) -> Res<Option<Frame>> {
    let Some(asset) = asset(data, layout)? else {
        return Ok(None);
    };
    let data = data.get(asset.start..).ok_or(Error::Short)?;
    let data = &data[..data.len().min(asset.size as usize)];
    let (common, mut cursor) = common(data, asset.size)?;
    let mut sets = [ChannelSet::default(); 3];
    let mut mask = 0u32;
    let mut residual = false;
    for i in 0..common.sets as usize {
        let (set, len) =
            channel_set(data.get(cursor..).ok_or(Error::Short)?, &common, i == 0, mask.count_ones(), asset.direct)?;
        if mask & set.mask != 0
            || i != 0 && (set.rate, set.bits, set.storage) != (sets[0].rate, sets[0].bits, sets[0].storage)
        {
            return Err(BAD);
        }
        cursor += len;
        mask |= set.mask;
        residual |= set.residual;
        sets[i] = set;
    }
    let ChannelSet { rate, bits, .. } = sets[0];
    let channels = mask.count_ones();
    if channels != asset.channels || rate != asset.rate || !(asset.bits == bits || asset.bits == sets[0].storage) {
        return Err(BAD);
    }
    if mask & 0x18 != 0 && mask & 0x600 != 0 {
        return Err(UNSUPPORTED);
    }
    let bands = if rate > 96000 { 2 } else { 1 };
    let frames = common.samples * common.segments * bands;
    if frames > 8192 || frames as u64 * asset.clock as u64 != asset.period as u64 * rate as u64 {
        return Err(BAD);
    }
    if layout.core_len != 0 {
        if frames as u64 * layout.core_rate as u64 != layout.core_frames as u64 * rate as u64 {
            return Err(BAD);
        }
    } else if residual {
        return Err(BAD);
    }
    // The decoder's recovery policy exposes the lossy downmix on a
    // discontinuity in a hierarchical residual. Do not label that XLL.
    if residual && common.sets > 1 {
        return Err(UNSUPPORTED);
    }
    let entries = common.sets * common.segments * bands;
    if entries > 1024 {
        return Err(UNSUPPORTED);
    }
    let nav_len = (entries * common.nav_bits).div_ceil(8) as usize + 2;
    let mut nav = protected(data.get(cursor..).ok_or(Error::Short)?, 0, nav_len)?;
    cursor += nav_len;
    for band in 0..bands as usize {
        for _ in 0..common.segments {
            for s in &sets[..common.sets as usize] {
                let len = nav.take(common.nav_bits)?.checked_add(1).ok_or(BAD)? as usize;
                let limit = cursor.checked_add(len).filter(|&x| x <= asset.size as usize).ok_or(BAD)?;
                let low = s.lsb[band];
                let protect_high = if band == 0 { common.crc > 0 } else { common.crc == 3 };
                let protect_low = low != 0 && (common.crc == 3 || band == 0 && common.crc > 1);
                if len <= low + if protect_high { 2 } else { 0 } {
                    return Err(BAD);
                }
                if full && protect_high {
                    protected(&data[cursor..], 0, len - low)?;
                    if protect_low && band == 0 {
                        protected(&data[limit - low..], 0, low)?;
                    }
                }
                cursor = limit;
            }
        }
    }
    if asset.size as usize > cursor.next_multiple_of(4) {
        return Err(UNSUPPORTED);
    }
    Ok(Some(Frame {
        rate,
        channels: channels as u8,
        bits: bits as u8,
        frames,
        len: layout.size(),
        core_len: layout.core_len,
        residual,
        mask,
        offset: layout.start + layout.header,
        sync: true,
    }))
}

/// Inspect one access unit. `end` is the end of its container or packet,
/// never the untrusted size in the EXSS header.
pub(crate) fn inspect(s: File, pos: u64, end: u64) -> Res<Option<Frame>> {
    let Some(l) = layout(s, pos, end)? else {
        return Ok(None);
    };
    let at = pos + l.start as u64;
    let mut head = [0; 384];
    let n = head.len().min(l.ext as usize);
    s.read_full(at, &mut head[..n])?;
    match validate(&head[..n], l, false) {
        Err(Error::Short) if n < l.ext as usize => {
            let header = bytes(s, at, l.ext.min(PREFIX_LIMIT) as u64, PREFIX_LIMIT)?;
            validate(&header, l, false)
        }
        result => result,
    }
}

/// Full packet checks are also used for XLL samples obtained from MP4.
pub(crate) fn packet(data: &[u8]) -> Res<Frame> {
    let len = data.len() as u64;
    let l = layout(&mut &data[..], 0, len)?.ok_or(BAD)?;
    if len != l.size() as u64 {
        return Err(BAD);
    }
    validate(&data[l.start as usize..], l, true)?.ok_or(BAD)
}

pub(crate) fn open(mut s: Box<dyn Source>, near: Option<&dyn Beside>) -> Res<Box<dyn Demux>> {
    let (t, r) = track(&mut s, near)?;
    Ok(owned(s, t, r))
}

// Pick the legacy core only when choosing the stream. A decoder identified
// as XLL must never start returning lossy packets later in the same stream.
pub(super) fn track(s: File, near: Option<&dyn Beside>) -> Res<Track> {
    let (start, end) = if &read::<6>(s, 0)? == b"DTSHDH" { crate::ac3::dts_bounds(s)? } else { (0, s.len()) };
    if end.saturating_sub(start) < 10 {
        return Err(Error::Short);
    }
    let legacy = read::<4>(s, start)? != EXSS;
    let first = match inspect(s, start, end) {
        Ok(Some(f)) => f,
        Ok(None) if legacy => return crate::ac3::within(s, start, end, None),
        Ok(None) => return Err(UNSUPPORTED),
        Err(Error::Unsupported(_)) if legacy => {
            return crate::ac3::within(s, start, end, None);
        }
        Err(e) => return Err(e),
    };
    if first.core_len != 0 {
        let limit = if near.is_some_and(|b| !b.new_console()) { 85 } else { 245 };
        if crate::work::xll_cost(first.rate, first.channels) > limit {
            return crate::ac3::within(s, start, end, None);
        }
    }
    let mut pos = start + first.len as u64;
    let mut count = 1u64;
    while pos < end && count < 24 {
        let f = match inspect(s, pos, end) {
            Ok(Some(f)) => f,
            Err(Error::Unsupported(_)) if legacy => return crate::ac3::within(s, start, end, None),
            Ok(None) => return Err(BAD),
            Err(e) => return Err(e),
        };
        if !first.compatible(f) {
            return Err(BAD);
        }
        pos += f.len as u64;
        count += 1;
    }
    let samples = count * first.frames as u64;
    let mut t = stream(
        Codec::Xll,
        first.rate,
        first.channels.into(),
        first.bits,
        (pos == end).then_some(samples),
        first.frames,
        PACKET_LIMIT,
    )?;
    if first.core_len == 0 {
        t.extra.try_reserve_exact(4).map_err(|_| Error::NoMemory)?;
        t.extra.extend_from_slice(b"XLL0");
    }
    t.guess = (((end - start) as u128 * samples as u128 / (pos - start) as u128).min(u64::MAX as u128)) as u64;
    let mut marks = Vec::new();
    marks.try_reserve_exact(MARKS).map_err(|_| Error::NoMemory)?;
    marks.push(start);
    Ok((t, Box::new(Raw { first, end, pos: start, index: 0, marks, stride: 64 })))
}

const MARKS: usize = 2048;
struct Raw {
    first: Frame,
    end: u64,
    pos: u64,
    index: u64,
    marks: Vec<u64>,
    stride: u64,
}
impl Raw {
    fn samples(&self) -> Res<u64> {
        self.index.checked_mul(self.first.frames as u64).ok_or(Error::TooBig)
    }
    fn advance(&mut self, f: Frame) -> Res<()> {
        if !self.first.compatible(f) {
            return Err(BAD);
        }
        self.index += 1;
        self.pos += f.len as u64;
        if self.index.is_multiple_of(self.stride) {
            let k = self.index / self.stride;
            if k < self.marks.len() as u64 {
                if self.marks[k as usize] != self.pos {
                    return Err(BAD);
                }
            } else {
                // Consolidate in place. Indexing very long files never
                // allocates on the playback thread.
                if self.marks.len() == MARKS {
                    for i in 1..MARKS / 2 {
                        self.marks[i] = self.marks[2 * i];
                    }
                    self.marks.truncate(MARKS / 2);
                    self.stride *= 2;
                }
                self.marks.push(self.pos);
            }
        }
        Ok(())
    }
}
impl Reader for Raw {
    fn next(&mut self, s: File, _: &Stream, out: &mut [u8]) -> Res<Option<Packet>> {
        if self.pos == self.end {
            return Ok(None);
        }
        let l = layout(s, self.pos, self.end)?.ok_or(BAD)?;
        let len = l.size() as usize;
        let buf = out.get_mut(..len).ok_or(Error::Short)?;
        s.read_full(self.pos, buf)?;
        let f = packet(buf)?;
        let at = self.samples()?;
        self.advance(f)?;
        crate::second::packet(len, at, f.frames)
    }
    fn seek(&mut self, s: File, _: &Stream, to: u64) -> Res<u64> {
        // A residual reuses the core synthesis filter history. Seek to an
        // earlier packet and let the caller warm that history before output.
        let guard = if self.first.core_len == 0 { 0 } else { 4096 };
        let goal = to.saturating_sub(guard) / self.first.frames as u64;
        let k = (goal / self.stride).min(self.marks.len() as u64 - 1);
        if self.index > goal || self.index < k * self.stride {
            self.index = k * self.stride;
            self.pos = self.marks[k as usize];
        }
        while self.index < goal && self.pos < self.end {
            let f = inspect(s, self.pos, self.end)?.ok_or(BAD)?;
            self.advance(f)?;
        }
        self.samples()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::sync::Arc;

    // Four 128-sample segments, common linear coding, zero-bit silence.
    // The four checksums are literals independent of the reader's table.
    const ZERO: [u8; 84] = [
        0x64, 0x58, 0x20, 0x25, 0, 4, 0x60, 0x0a, 0x78, 0, 0x80, 0x80, 0x0b, 0xc1, 0xe0, 0x3f, 0, 0x70, 0x80, 0x80,
        0x17, 0xc0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xed, 0xb9, 0x41, 0xa2, 0x95, 0x47, 0, 0xf7, 0x80, 0x17, 0x81,
        0x3b, 0xc1, 0x40, 0, 0, 0x3e, 0x69, 3, 0xc7, 0x7b, 0xf0, 0x2c, 0x60, 0, 0, 0, 0, 0, 0, 0, 0, 0x8f, 0x58, 0, 1,
        0, 0, 0, 0, 0, 0, 0x89, 0x5f, 0x80, 0, 0x40, 0x40, 0x40, 0,
    ];

    #[test]
    fn short_packet_and_nested_checksums() {
        let f = packet(&ZERO).unwrap();
        assert_eq!(
            (f.len, f.core_len, f.offset, f.rate, f.channels, f.bits, f.frames, f.mask),
            (84, 0, 36, 48000, 2, 16, 512, 6)
        );
        assert!(!f.residual && f.sync);
        for len in 0..ZERO.len() {
            assert!(packet(&ZERO[..len]).is_err(), "len={len}");
        }
        for p in [0, 6, 20, 34, 36, 41, 50, 55, 66, 68, 76] {
            let mut b = ZERO;
            b[p] ^= 1;
            assert!(packet(&b).is_err(), "corrupt offset {p}");
        }
        let mut b = ZERO;
        b[69] = 90;
        let c = checksum(&b[68..76]);
        b[76..78].copy_from_slice(&c.to_be_bytes());
        assert!(packet(&b).is_err());
        assert!(packet(&ZERO.repeat(2)).is_err());
    }

    #[test]
    fn reject_late_damage_and_preserve_aligned_core() {
        let mut core = vec![0; 511];
        core[..11].copy_from_slice(&[0x7f, 0xfe, 0x80, 1, 0, 15 << 2, 31, 0xe0, (2 << 6) | (13 << 2), 0, 0]);
        let unit = [&core[..], &[0], &ZERO].concat();
        let data = unit.repeat(38);
        let mut d = crate::open(Box::new(Arc::new(data.clone())), "a.dts").unwrap();
        assert_eq!(d.stream().codec, if crate::ALL_CODECS { Codec::Xll } else { Codec::Dts });
        let mut out = vec![0; unit.len()];
        for k in 0..38 {
            let p = d.next(&mut out).unwrap().unwrap();
            assert_eq!(p.at, k * 512);
            assert_eq!(&out[..p.len], if crate::ALL_CODECS { &unit[..] } else { &core[..] });
        }
        assert!(d.next(&mut out).unwrap().is_none());
        if !crate::ALL_CODECS {
            return;
        }
        let mut bad = data;
        bad[32 * unit.len() + 512 + 55] ^= 1;
        let mut d = crate::open(Box::new(Arc::new(bad)), "a.dts").unwrap();
        assert!(d.next(&mut out[..unit.len() - 1]).is_err());
        for _ in 0..32 {
            d.next(&mut out).unwrap().unwrap();
        }
        assert!(d.next(&mut out).is_err());
        assert!(d.seek(37 * 512 + 4096).is_err());
    }

    #[test]
    fn packed_raw_and_sparse_random_access() {
        let data = ZERO.repeat(150);
        let mut packed = b"DTSHDHDR".to_vec();
        packed.extend_from_slice(&8u64.to_be_bytes());
        packed.extend_from_slice(&[0; 8]);
        packed.extend_from_slice(b"STRMDATA");
        packed.extend_from_slice(&(data.len() as u64).to_be_bytes());
        packed.extend_from_slice(&data);
        packed.extend_from_slice(b"END-OF-STREAM");
        for bytes in [data, packed] {
            let mut src = &bytes[..];
            let res = crate::probe(&mut src, "a.dtshd");
            let stream = crate::open(Box::new(Arc::new(bytes)), "a.dtshd");
            if !crate::ALL_CODECS {
                assert!(res.is_err() && stream.is_err());
                continue;
            }
            assert_eq!(res.unwrap().codec, Some(Codec::Xll));
            let mut d = stream.unwrap();
            assert_eq!(d.stream().extra, b"XLL0");
            let mut out = [0; 84];
            for k in [137, 120, 0, 140, 149] {
                assert_eq!(d.seek(k * 512 + 1).unwrap(), k * 512);
                let p = d.next(&mut out).unwrap().unwrap();
                assert_eq!((p.at, p.len, p.frames), (k * 512, 84, 512));
                assert_eq!(out, ZERO);
            }
            assert!(d.next(&mut out).unwrap().is_none());
            assert_eq!(d.seek(u64::MAX).unwrap(), 150 * 512);
        }
    }

    #[test]
    #[ignore = "needs synthetic inputs from tools/codecs/xll_vectors.py in FT_XLL_VECTORS"]
    fn pulse_vectors() {
        struct Device(bool);
        impl Beside for Device {
            fn open(&self, _: &str) -> Res<Box<dyn Source>> {
                Err(Error::Missing)
            }
            fn new_console(&self) -> bool {
                self.0
            }
        }
        let dir = std::path::PathBuf::from(std::env::var("FT_XLL_VECTORS").unwrap());
        for name in [
            "stereo16",
            "stereo20",
            "stereo24",
            "surround24",
            "rice24",
            "split24",
            "high96",
            "residual16",
            "residual24",
            "residual51",
            "residualrice",
        ] {
            let bytes = Arc::new(std::fs::read(dir.join(format!("{name}.dtshd"))).unwrap());
            let fpk = std::fs::read(dir.join(format!("{name}.fpk"))).unwrap();
            let mut src = bytes.clone();
            let len = src.len();
            let first = inspect(&mut src, 0, len).unwrap().unwrap();
            let core = name.starts_with("residual");
            assert_eq!(first.core_len > 0, core);
            assert_eq!(first.residual, core);
            if !Codec::Xll.available() {
                for new in [false, true] {
                    let opened = crate::open_with(Box::new(bytes.clone()), "a.dts", Some(Arc::new(Device(new))));
                    if !core {
                        assert!(matches!(opened, Err(Error::Unsupported(_))), "{name}");
                        continue;
                    }
                    let mut d = opened.unwrap();
                    assert_eq!(d.stream().codec, Codec::Dts);
                    let mut buf = vec![0; d.stream().packet_bytes as usize];
                    let mut count = 0;
                    let mut n = 32;
                    while let Some(p) = d.next(&mut buf).unwrap() {
                        let len = u32::from_le_bytes(fpk[n..n + 4].try_into().unwrap()) as usize;
                        n += 4;
                        assert_eq!(p.len, first.core_len as usize);
                        assert_eq!(&buf[..p.len], &fpk[n..n + p.len]);
                        n += len;
                        count += 1;
                    }
                    assert!(count > 0);
                    assert_eq!(n, fpk.len());
                }
                continue;
            }
            let mut d = crate::open_with(Box::new(bytes.clone()), "a.dts", Some(Arc::new(Device(true)))).unwrap();
            let t = d.stream().clone();
            assert_eq!(t.codec, Codec::Xll);
            let mut buf = vec![0; t.packet_bytes as usize];
            let mut n = 32;
            let mut at = 0;
            while let Some(p) = d.next(&mut buf).unwrap() {
                let len = u32::from_le_bytes(fpk[n..n + 4].try_into().unwrap()) as usize;
                n += 4;
                assert_eq!((p.at, p.len, p.frames), (at, len, first.frames));
                assert_eq!(buf[..len], fpk[n..n + len]);
                assert!(first.compatible(packet(&buf[..len]).unwrap()));
                at += p.frames as u64;
                n += len;
            }
            assert_eq!(n, fpk.len());
            assert_eq!(at, u32::from_le_bytes(fpk[20..24].try_into().unwrap()) as u64);
            if at <= 24 * first.frames as u64 {
                assert_eq!(t.frames, Some(at));
            }
            if name == "split24" {
                let mut block = bytes[..first.len as usize].to_vec();
                let last = block.len() - 9;
                block[last] ^= 0x40;
                assert!(packet(&block).is_err());
            }
            let old = crate::open_with(Box::new(bytes), "a.dts", Some(Arc::new(Device(false)))).unwrap();
            assert_eq!(old.stream().codec, if name == "residual51" { Codec::Dts } else { Codec::Xll });
        }
    }
}
