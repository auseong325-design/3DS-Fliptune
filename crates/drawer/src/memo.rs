// SPDX-License-Identifier: MIT
//! Read-only Flipnote PPM. Frame positions are offsets from the end of the table.
use super::*;
use ft_base::Rd;
const SPEEDS: [u32; 8] = [3000, 2000, 1200, 600, 400, 200, 100, 50];
const THUMB: [u16; 16] = [
    0xffff, 0xa94a, 0xffff, 0xce73, 0xa13f, 0xa559, 0xd6bf, 0x83e0, 0xfd09, 0xdd2a, 0xfeb5, 0x83e0, 0xd956, 0x83e0,
    0x83e0, 0x83e0,
];
pub struct Memo<'a> {
    pub author: String,
    pub original: String,
    pub modified: u32,
    pub thumbnail: usize,
    pub looping: bool,
    pub locked: bool,
    pub hidden: [bool; 2],
    pub damaged: bool,
    /// Frames per second times one hundred.
    pub speed: u32,
    pub recorded: u32,
    pub triggers: &'a [u8],
    pub tracks: [&'a [u8]; 4],
    data: Vec<&'a [u8]>,
    tiles: &'a [u8],
}
fn name(b: &[u8]) -> String {
    core::char::decode_utf16(b.as_chunks::<2>().0.iter().map(|p| u16::from_le_bytes(*p)).take_while(|&v| v != 0))
        .filter_map(Result::ok)
        .collect()
}
fn parse(frame: &[u8], mut layers: Option<&mut [u8]>) -> Res<u8> {
    let mut r = Rd::new(frame);
    let head = r.u8()?;
    if head & 128 != 0 {
        if let Some(b) = layers.as_deref_mut() {
            b.fill(0)
        }
    } else if head & 96 != 0 {
        let dx = r.u8()? as i8 as isize;
        let dy = r.u8()? as i8 as isize;
        if let Some(b) = layers.as_deref_mut() {
            for plane in b.as_chunks_mut::<6144>().0 {
                for j in 0..192 {
                    let y = if dy > 0 { 191 - j } else { j };
                    let mut row = [0u8; 32];
                    let old = (y as isize - dy) as usize;
                    if old < 192 {
                        for (x, v) in row.iter_mut().enumerate() {
                            let at = x as isize * 8 - dx;
                            let i = at.div_euclid(8);
                            let read = |k: isize| plane[old * 32..old * 32 + 32].get(k as usize).copied().unwrap_or(0);
                            *v = (u16::from_le_bytes([read(i), read(i + 1)]) >> at.rem_euclid(8)) as u8;
                        }
                    }
                    plane[y * 32..y * 32 + 32].copy_from_slice(&row)
                }
            }
        }
    }
    let kinds = r.take(96)?;
    for j in 0..384 {
        let k = kinds[j / 4] >> (2 * (j % 4)) & 3;
        if k == 0 {
            continue;
        }
        let flags = if k == 3 { u32::MAX } else { r.u32be()? };
        let mut bytes = r.take(flags.count_ones() as usize)?.iter();
        if let Some(b) = layers.as_deref_mut() {
            for (i, c) in b[j * 32..j * 32 + 32].iter_mut().enumerate() {
                if flags & (1 << (31 - i)) != 0 {
                    *c ^= *bytes.next().ok_or(BAD)?
                } else if k == 2 {
                    *c ^= 255
                }
            }
        }
    }
    Ok(head)
}
impl<'a> Memo<'a> {
    pub fn read(b: &'a [u8]) -> Res<Self> {
        if b.len() > 1 << 20 || b.len() < 0x6a8 || !b.starts_with(b"PARA") {
            return Err(BAD);
        }
        let mut r = Rd::new(&b[4..]);
        let size = r.u32le()? as usize;
        r.skip(4)?;
        let count = r.u16le()? as usize + 1;
        let mut table = Rd::new(&b[0x6a0..]);
        let bytes = table.u16le()? as usize;
        table.skip(4)?;
        let flags = table.u16le()?;
        if count > 4096 || size > 1 << 20 || bytes < count * 4 {
            return Err(BAD);
        }
        let end = 0x6a0 + size;
        let body = b.get(0x6a8 + bytes..end.min(b.len())).ok_or(BAD)?;
        let mut data = Vec::new();
        data.try_reserve(count).map_err(|_| Error::NoMemory)?;
        for _ in 0..count {
            let Some(f) = body.get(table.u32le()? as usize..) else { break };
            if parse(f, None).is_err() {
                break;
            }
            data.push(f);
        }
        if data.is_empty() {
            return Err(BAD);
        }
        let mut damaged = data.len() != count;
        let pos = (end + count).next_multiple_of(4);
        let (mut speed, mut recorded) = (1200, 1200);
        let mut tracks: [&[u8]; 4] = [&[]; 4];
        let triggers = b.get(end..end + count).unwrap_or_default();
        if let Some(h) = b.get(pos..pos + 32) {
            speed = SPEEDS.get(h[16] as usize).copied().unwrap_or(1200);
            recorded = SPEEDS.get(h[17] as usize).copied().unwrap_or(speed);
            let mut at = pos + 32;
            let mut sizes = Rd::new(h);
            for t in &mut tracks {
                let len = sizes.u32le()? as usize;
                let n = len.min(b.len() - at);
                damaged |= n != len;
                if n > 4 && b[at + 2] < 89 {
                    *t = &b[at..at + n]
                }
                at += n;
            }
        } else {
            damaged = true
        }
        let original = name(&b[20..42]);
        let mut author = name(&b[64..86]);
        if author.is_empty() {
            author = original.clone()
        }
        Ok(Self {
            author,
            original,
            modified: Rd::new(&b[154..]).u32le()?,
            thumbnail: (Rd::new(&b[18..]).u16le()? as usize).min(data.len() - 1),
            looping: flags & 2 != 0,
            locked: b[16] != 0 || b[17] != 0,
            hidden: [flags & 16 != 0, flags & 32 != 0],
            damaged,
            speed,
            recorded,
            triggers,
            tracks,
            data,
            tiles: &b[160..0x6a0],
        })
    }
    pub fn frames(&self) -> usize {
        self.data.len()
    }
    pub fn thumbnail_pixels(&self) -> Res<Vec<u16>> {
        let mut out = array(3072, 0)?;
        for (i, &pair) in self.tiles.iter().enumerate() {
            let tile = i / 32;
            let at = (tile / 8 * 8 + i % 32 / 4) * 64 + (tile % 8) * 8 + i % 4 * 2;
            out[at] = THUMB[(pair & 15) as usize];
            out[at + 1] = THUMB[(pair >> 4) as usize];
        }
        Ok(out)
    }
    /// Advance from the previous frame and return paper and pen flags.
    pub fn advance(&self, i: usize, layers: &mut [u8]) -> Res<u8> {
        if layers.len() != 12288 {
            return Err(BAD);
        }
        if i == 0 {
            layers.fill(0)
        }
        parse(self.data.get(i).ok_or(BAD)?, Some(layers))
    }
    pub fn seek(&self, i: usize, layers: &mut [u8]) -> Res<u8> {
        let frames = self.data.get(..=i).ok_or(BAD)?;
        let key = frames.iter().rposition(|f| f[0] & 128 != 0).unwrap_or(0);
        let mut header = 0;
        for j in key..=i {
            header = self.advance(j, layers)?
        }
        Ok(header)
    }
    /// The four ADPCM tracks are stored at 8192 Hz before speed adjustment.
    pub fn track(&self, id: usize) -> Res<impl Iterator<Item = i16> + '_> {
        let t = self.tracks.get(id).ok_or(BAD)?;
        let mut state = voice::Ima::default();
        if !t.is_empty() {
            state.value = Rd::new(t).i16le()? as i32;
            state.index = *t.get(2).filter(|&&v| v < 89).ok_or(BAD)? as usize;
        }
        Ok(t.get(4..).unwrap_or_default().iter().flat_map(|c| [c & 15, c >> 4]).map(move |c| state.apply(c)))
    }
}
