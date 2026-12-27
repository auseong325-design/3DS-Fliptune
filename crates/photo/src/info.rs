// SPDX-License-Identifier: MIT
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub length: u64,
}
impl Span {
    pub fn source(self, src: Box<dyn Source>) -> Res<Box<dyn Source>> {
        ft_image::part(src, self.start, self.length)
    }
}

/// The beginning of a file stays in memory once it was read: what a camera says about a picture and its own small picture lie
/// there, and both come with one or two readings of the card.
struct Kept(Box<dyn Source>, Vec<u8>);
const PIECE: usize = 32768;
pub(crate) const MOST: usize = 3 * PIECE;
pub(crate) fn kept(src: Box<dyn Source>) -> Box<dyn Source> {
    Box::new(Kept(src, Vec::new()))
}
impl Source for Kept {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        let end = self.len().min(MOST as u64) as usize;
        // only what goes on from what is here: nobody reads all of the beginning to get at its end
        if at < end as u64 && at as usize <= self.1.len() {
            let (at, have) = (at as usize, self.1.len());
            if at == have {
                let n = (end - have).min(PIECE);
                self.1.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
                self.1.resize(have + n, 0);
                let read = self.0.read_full(have as u64, &mut self.1[have..]);
                if let Err(e) = read {
                    self.1.truncate(have);
                    return Err(e);
                }
            }
            let n = out.len().min(self.1.len() - at);
            out[..n].copy_from_slice(&self.1[at..at + n]);
            return Ok(n);
        }
        self.0.read_at(at, out)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Format {
    Jpeg,
    Png,
    Gif,
    Bmp,
    Webp,
    Pages,
    /// One of those that never move and say nothing of a camera: TIFF, TGA, PSD, icons and their like
    Other,
}
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub kind: Format,
    /// One eye in file coordinates, before orientation.
    pub w: u16,
    pub h: u16,
    pub orientation: u8,
    pub date: Option<Date>,
    pub thumbnail: Option<Span>,
    pub right: Option<Span>,
    /// The file is one of what the sensor saw, and this is the finished picture in it.
    pub part: Option<Span>,
    pub side_by_side: bool,
    /// MP BaselineLength, in millimetres when present.
    pub baseline: Option<f32>,
    pub progressive: bool,
}
impl Info {
    pub fn stereo(&self) -> bool {
        self.right.is_some() || self.side_by_side
    }
    pub fn size(&self) -> [u16; 2] {
        if self.orientation >= 5 {
            [self.h, self.w]
        } else {
            [self.w, self.h]
        }
    }
    /// Maps normalized coordinates of the encoded image to the upright view.
    pub fn upright(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        match self.orientation {
            2 => [1. - x, y],
            3 => [1. - x, 1. - y],
            4 => [x, 1. - y],
            5 => [y, x],
            6 => [1. - y, x],
            7 => [1. - y, 1. - x],
            8 => [y, 1. - x],
            _ => [x, y],
        }
    }
    pub fn encoded(&self, p: [f32; 2]) -> [f32; 2] {
        Self {
            orientation: match self.orientation {
                6 => 8,
                8 => 6,
                n => n,
            },
            ..*self
        }
        .upright(p)
    }
    /// Rect in one eye's file pixels. JPS defaults to cross-eye order.
    pub fn open(
        &self,
        src: Box<dyn Source>,
        right: bool,
        mut rect: [u16; 4],
        mut fit: Fit,
        limit: usize,
    ) -> Res<Loader> {
        if rect[0].saturating_add(rect[2]) > self.w || rect[1].saturating_add(rect[3]) > self.h {
            return Err(BAD);
        }
        let src = match self.part {
            Some(p) => p.source(src)?,
            None => src,
        };
        let src = if self.side_by_side {
            if !right {
                rect[0] = rect[0].checked_add(self.w).ok_or(BAD)?
            }
            src
        } else if right {
            self.right.ok_or(BAD)?.source(src)?
        } else {
            src
        };
        if self.orientation >= 5 {
            core::mem::swap(&mut fit.w, &mut fit.h)
        }
        Loader::region(src, rect, fit, limit)
    }
}

// Share the probe and the small marker reads. Even a full APP1 is read in 32 KiB pieces.
struct Header<'a>(ft_base::Window<&'a mut dyn Source>);
impl Source for Header<'_> {
    fn len(&self) -> u64 {
        self.0.len()
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        if at >= self.len() {
            return Ok(0);
        }
        let n = out.len().min(32768);
        let data = self.0.peek(at, n)?;
        out[..data.len()].copy_from_slice(data);
        Ok(data.len())
    }
}

/// What a file says about its picture. All but its size is optional. Ignore malformed IFDs and offsets outside their APP segment.
pub fn inspect(src: &mut dyn Source, jps: bool) -> Res<Info> {
    let src = &mut Header(ft_base::Window::new(src, 32768));
    let found = crate::raw::raw(src)?;
    let plain = ft_image::look(src);
    if let Some((part, w, h)) = found.as_ref().and_then(|f| f.large) {
        // the picture that a TIFF shows by itself is often only a small one beside it
        if plain.as_ref().map_or(0, |p| p.1.saturating_mul(p.2)) < w * h {
            return camera(src, part, found.unwrap_or_default());
        }
    }
    let (kind, w, h) = plain?;
    if w.max(h) > 32768 || w * h > 100_000_000 {
        return Err(Error::TooBig);
    }
    let side_by_side = jps && kind == Kind::Jpeg;
    if side_by_side && w % 2 != 0 {
        return Err(BAD);
    }
    let mut out = Info {
        kind: match kind {
            Kind::Jpeg => Format::Jpeg,
            Kind::Png => Format::Png,
            Kind::Gif => Format::Gif,
            Kind::Bmp => Format::Bmp,
            Kind::Webp => Format::Webp,
            Kind::Pages => Format::Pages,
            Kind::Modern(_) | Kind::Icon | Kind::Raster => Format::Other,
        },
        w: (if side_by_side { w / 2 } else { w }) as u16,
        h: h as u16,
        orientation: found.as_ref().map_or(1, |f| f.orientation),
        date: found.and_then(|f| f.date),
        thumbnail: None,
        right: None,
        part: None,
        baseline: None,
        side_by_side,
        progressive: false,
    };
    if let Kind::Modern(turn) = kind {
        out.orientation = turn;
    }
    if kind != Kind::Jpeg {
        return Ok(out);
    }
    let mut pos = 2u64;
    let mut data = Vec::new();
    for _ in 0..128 {
        let mut head = [0; 4];
        src.read_full(pos, &mut head)?;
        if head[0] != 255 || matches!(head[1], 0xda | 0xd9) {
            break;
        }
        if head[1] == 255 {
            pos += 1;
            continue;
        }
        out.progressive |= head[1] == 0xc2;
        let len = u16::from_be_bytes([head[2], head[3]]) as usize;
        if len < 2 {
            break;
        }
        if matches!(head[1], 0xe1 | 0xe2) {
            if data.len() < len - 2 {
                data = bytes(65533)?
            }
            let block = &mut data[..len - 2];
            src.read_full(pos + 4, block)?;
            if let Some(d) = block.strip_prefix(b"Exif\0\0") {
                metadata(d, pos + 10, false, src.len(), &mut out);
            } else if let Some(d) = block.strip_prefix(b"MPF\0") {
                metadata(d, pos + 8, true, src.len(), &mut out);
            }
        }
        pos += len as u64 + 2;
        if pos > 1 << 20 {
            break;
        }
    }
    if let Some(s) = out.right {
        let mut soi = [0; 2];
        if side_by_side || s.length < 4 || src.read_full(s.start, &mut soi).is_err() || soi != [255, 216] {
            out.right = None
        }
    }
    Ok(out)
}

/// A finished picture that lies in a file of the sensor; what the file itself says holds where the picture says nothing.
fn camera(src: &mut dyn Source, part: Span, found: crate::raw::Found) -> Res<Info> {
    let mut i = inspect(&mut ft_image::Part(&mut *src, part.start, part.length), false)?;
    let small = i.thumbnail.map(|t| Span { start: part.start + t.start, ..t });
    i.thumbnail = found.small.map(|s| s.0).filter(|&s| s != part).or(small);
    if i.orientation == 1 {
        i.orientation = found.orientation
    }
    i.date = i.date.or(found.date);
    (i.part, i.right) = (Some(part), None);
    Ok(i)
}

pub(crate) struct Ifd<'a>(pub &'a [u8], pub bool);
impl<'a> Ifd<'a> {
    pub fn new(d: &'a [u8]) -> Option<Self> {
        match d.get(..4)? {
            b"II*\0" => Some(Self(d, true)),
            b"MM\0*" => Some(Self(d, false)),
            _ => None,
        }
    }
    pub fn short(&self, p: usize) -> Option<u16> {
        let d = self.0.get(p..)?.get(..2)?.try_into().ok()?;
        Some(if self.1 { u16::from_le_bytes(d) } else { u16::from_be_bytes(d) })
    }
    pub fn word(&self, p: usize) -> Option<usize> {
        let d = self.0.get(p..)?.get(..4)?.try_into().ok()?;
        Some(if self.1 { u32::from_le_bytes(d) } else { u32::from_be_bytes(d) } as usize)
    }
    pub fn entries(&self, p: usize) -> Option<core::ops::Range<usize>> {
        let n = self.short(p)? as usize;
        if n > 256 || self.0.get(p..)?.len() < 2 + n * 12 {
            return None;
        }
        Some(p + 2..p + 2 + 12 * n)
    }
    pub fn number(&self, p: usize) -> Option<usize> {
        if self.word(p + 4)? != 1 {
            return None;
        }
        match self.short(p + 2)? {
            3 => Some(self.short(p + 8)? as usize),
            4 => self.word(p + 8),
            _ => None,
        }
    }
}
fn metadata(d: &[u8], base: u64, mp: bool, len: u64, out: &mut Info) -> Option<()> {
    let t = Ifd::new(d)?;
    let first = t.word(4)?;
    let mut dirs = [first, 0, 0];
    let (mut thumb, mut size) = (0, 0);
    for i in 0..3 {
        if dirs[i] == 0 {
            continue;
        }
        let Some(range) = t.entries(dirs[i]) else { continue };
        if i == 0 {
            dirs[2] = t.word(range.end).unwrap_or(0)
        }
        for p in range.step_by(12) {
            let v = t.word(p + 8)?;
            match (mp, t.short(p)?, i) {
                (false, 274, 0) => {
                    if let Some(n @ 1..=8) = t.number(p) {
                        out.orientation = n as u8
                    }
                }
                (false, 34665, 0) => dirs[1] = v,
                (false, 306 | 36867, 0 | 1) => {
                    if let Some(date) = d.get(v..).and_then(date) {
                        out.date = Some(date)
                    }
                }
                (false, 513, 2) => thumb = v,
                (false, 514, 2) => size = v,
                (true, 0xb002, 0) if t.word(p + 4)? >= 32 && d.get(v..)?.len() >= 32 => {
                    let start = base + t.word(v + 24)? as u64;
                    let length = t.word(v + 20)? as u64;
                    if start >= base + d.len() as u64 && start + length <= len {
                        out.right = Some(Span { start, length })
                    }
                }
                (true, 0xb206, _) if d.get(v..)?.len() >= 8 => {
                    let (a, b) = (t.word(v)?, t.word(v + 4)?);
                    if b != 0 {
                        out.baseline = Some(a as f32 / b as f32)
                    }
                }
                _ => (),
            }
        }
    }
    if size >= 4 && d.get(thumb..)?.get(..size)?.starts_with(&[255, 216]) {
        out.thumbnail = Some(Span { start: base + thumb as u64, length: size as u64 })
    }
    Some(())
}
pub(crate) fn date(b: &[u8]) -> Option<Date> {
    let b = b.get(..19)?;
    if [b[4], b[7], b[10], b[13], b[16]] != *b":: ::" {
        return None;
    }
    let n = |i: usize| core::str::from_utf8(&b[i..i + 2]).ok()?.parse::<u8>().ok();
    let d = Date {
        year: n(0)? as u16 * 100 + n(2)? as u16,
        month: n(5)?,
        day: n(8)?,
        hour: n(11)?,
        min: n(14)?,
        sec: n(17)?,
    };
    (d.year > 0 && Date::from_seconds(d.seconds()) == d).then_some(d)
}
