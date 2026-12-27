// SPDX-License-Identifier: MIT
//! Streaming cover readers. The caller owns the source and sets a working memory budget.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Error, Res, Source};

#[cfg(feature = "avif")]
mod avif;
mod bmp;
mod colour;
mod gif;
mod icon;
mod inflate;
pub mod jpeg;
#[cfg(feature = "jxl")]
mod jxl;
mod ls;
mod merged;
#[cfg(any(feature = "avif", feature = "jxl"))]
mod modern;
pub mod pages;
pub mod png;
pub mod print;
mod raster;
mod scale;
mod strips;
pub mod tile;
mod wave;
pub mod write;
mod xcf;
pub use scale::Frame;
use scale::Scale;
type Rgb = [u8; 3];
const BAD: Error = Error::Bad("cover");
const BUFFER: usize = 32768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
    Gif,
    Bmp,
    Webp,
    Pages,
    /// The largest one in it
    Icon,
    /// One of the older formats of computers: QOI, TGA, PCX, PNM, XBM, XPM, SGI, Sun, WBMP, DDS, PSD, TIFF
    Raster,
    Modern(u8),
}

struct Budget(usize);
impl Budget {
    fn charge(&mut self, n: usize) -> Res<()> {
        self.0 = self.0.checked_sub(n).ok_or(Error::TooBig)?;
        Ok(())
    }
    fn array<T: Clone>(&mut self, n: usize, init: T) -> Res<Vec<T>> {
        self.charge(n.checked_mul(size_of::<T>()).ok_or(Error::TooBig)?)?;
        let mut v = Vec::new();
        v.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
        v.resize(n, init);
        Ok(v)
    }
}

struct Input<S> {
    src: S,
    buf: Vec<u8>,
    pos: usize,
    end: usize,
    start: u64,
    read: bool,
}
impl<S: Source> Input<S> {
    fn new(src: S, b: &mut Budget, n: usize) -> Res<Self> {
        Ok(Self { src, buf: b.array(n, 0)?, pos: 0, end: 0, start: 0, read: false })
    }
    fn at(&self) -> u64 {
        self.start + self.pos as u64
    }
    fn seek(&mut self, offset: u64) -> Res<()> {
        if offset > self.src.len() {
            return Err(Error::Short);
        }
        if (self.start..=self.start + self.end as u64).contains(&offset) {
            self.pos = (offset - self.start) as usize
        } else {
            self.start = offset;
            self.pos = 0;
            self.end = 0
        }
        Ok(())
    }
    fn left(&self) -> usize {
        self.end - self.pos
    }
    fn fill(&mut self) -> Res<()> {
        self.start = self.at();
        self.buf.copy_within(self.pos..self.end, 0);
        self.end -= self.pos;
        self.pos = 0;
        self.read = true;
        let n = self.src.read_at(self.start + self.end as u64, &mut self.buf[self.end..])?;
        if n > self.buf.len() - self.end || n as u64 > self.src.len().saturating_sub(self.start + self.end as u64) {
            return Err(BAD);
        }
        if n == 0 && self.start + (self.end as u64) < self.src.len() {
            return Err(Error::Short);
        }
        self.end += n;
        Ok(())
    }
    // Yield before a second card read. At EOF let the decoder use the tail.
    fn ready(&mut self, n: usize) -> Res<bool> {
        if self.left() >= n || self.start + self.end as u64 == self.src.len() {
            return Ok(true);
        }
        if self.read {
            return Ok(false);
        }
        self.fill()?;
        Ok(self.left() >= n || self.start + self.end as u64 == self.src.len())
    }
    fn byte(&mut self) -> Res<u8> {
        if self.pos == self.end {
            if self.at() >= self.src.len() {
                return Err(Error::Short);
            }
            self.fill()?;
            if self.end == 0 {
                return Err(Error::Short);
            }
        }
        let v = self.buf[self.pos];
        self.pos += 1;
        Ok(v)
    }
    fn be(&mut self) -> Res<u16> {
        Ok(u16::from_be_bytes([self.byte()?, self.byte()?]))
    }
    fn word(&mut self) -> Res<u32> {
        Ok((self.be()? as u32) << 16 | self.be()? as u32)
    }
    fn skip(&mut self, n: usize) -> Res<()> {
        self.seek(self.at().checked_add(n as u64).ok_or(BAD)?)
    }
    fn head(&mut self) -> Res<(Kind, u32, u32)> {
        let a = self.be()?;
        if a == 0xffd8 {
            return jpeg::size(self);
        }
        let c = self.be()?;
        #[cfg(feature = "avif")]
        if self.src.len() >= 12 && a == 0 && c >= 16 && self.word()? == 0x66747970 {
            let h = avif::read(self)?;
            return Ok((Kind::Modern(h.turn), h.w, h.h));
        }
        #[cfg(feature = "jxl")]
        if a == 0xff0a || a == 0 && c == 12 && self.word()? == 0x4a584c20 {
            return jxl::head(self);
        }
        self.seek(4)?;
        match (a, c) {
            (0x8950, 0x4e47) if self.word()? == 0x0d0a1a0a && self.word()? == 13 && self.word()? == 0x49484452 => {
                Ok((Kind::Png, self.word()?, self.word()?))
            }
            (0x4749, 0x4638) if matches!(self.be()?, 0x3761 | 0x3961) => {
                Ok((Kind::Gif, self.be()?.swap_bytes() as u32, self.be()?.swap_bytes() as u32))
            }
            (0x424d, _) | (0x2800 | 0x6c00 | 0x7c00, 0) => {
                self.seek(if a == 0x424d { 14 } else { 0 })?;
                match self.word()?.swap_bytes() {
                    12 => Ok((Kind::Bmp, self.be()?.swap_bytes() as u32, self.be()?.swap_bytes() as u32)),
                    40.. => {
                        Ok((Kind::Bmp, self.word()?.swap_bytes(), (self.word()?.swap_bytes() as i32).unsigned_abs()))
                    }
                    _ => Err(BAD),
                }
            }
            (0x4453, 0x5047) => pages::head(self),
            (0x504b, 0x0304) => merged::head(self),
            (0x6769, 0x6d70) => xcf::head(self),
            (0, 12) | (0xff4f, 0xff51) => wave::head(self).map(|(w, h, _)| (Kind::Raster, w, h)),
            (0x5249, 0x4646) => {
                self.skip(4)?;
                let tag = self.word()?;
                if tag == 0x41434f4e {
                    return icon::largest(self).map(|(_, w, h)| (Kind::Icon, w, h));
                }
                if tag != 0x57454250 {
                    return Err(BAD);
                }
                let tag = self.word()?;
                self.skip(4)?;
                let (w, h) = match tag {
                    0x56503858 => {
                        self.skip(4)?;
                        let w = self.be()?.swap_bytes() as u32 | (self.byte()? as u32) << 16;
                        (w + 1, (self.be()?.swap_bytes() as u32 | (self.byte()? as u32) << 16) + 1)
                    }
                    0x5650384c if self.byte()? == 47 => {
                        let d = self.word()?.swap_bytes();
                        ((d & 16383) + 1, ((d >> 14) & 16383) + 1)
                    }
                    0x56503820 => {
                        self.skip(6)?;
                        ((self.be()?.swap_bytes() & 16383) as u32, (self.be()?.swap_bytes() & 16383) as u32)
                    }
                    _ => return Err(BAD),
                };
                Ok((Kind::Webp, w, h))
            }
            (0, 0x0100 | 0x0200) if self.be()? != 0 => icon::largest(self).map(|(_, w, h)| (Kind::Icon, w, h)),
            _ => raster::head(self)?.map(|r| (Kind::Raster, r.w, r.h)).ok_or(BAD),
        }
    }
}
type File = Input<Part<Box<dyn Source>>>;

/// Kind and size without decoding.
pub fn look(src: &mut dyn Source) -> Res<(Kind, u32, u32)> {
    let info = Input::new(src, &mut Budget(4096), 4096)?.head()?;
    if info.1 == 0 || info.2 == 0 {
        return Err(BAD);
    }
    Ok(info)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fit {
    pub w: u16,
    pub h: u16,
    /// Crop to fill, otherwise fit inside.
    pub fill: bool,
}
/// RGB from the top left, transparent pixels on white.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picture {
    pub w: u16,
    pub h: u16,
    pub rgb: Vec<u8>,
}
impl Picture {
    /// The right way up: `turn` as `Loader::turn` says it.
    pub fn turned(self, turn: u8) -> Res<Picture> {
        let (w, h) = (self.w as usize, self.h as usize);
        if !(2..=8).contains(&turn) || self.rgb.len() < 3 * w * h {
            return Ok(self);
        }
        let on_its_side = turn > 4;
        let (wide, high) = if on_its_side { (h, w) } else { (w, h) };
        let mut rgb = Vec::new();
        rgb.try_reserve_exact(3 * w * h).map_err(|_| Error::NoMemory)?;
        for y in 0..high {
            for x in 0..wide {
                let (a, b) = if on_its_side { (y, x) } else { (x, y) };
                let from_right = matches!(turn, 2 | 3 | 7 | 8);
                let from_below = matches!(turn, 3 | 4 | 6 | 7);
                let a = if from_right { w - 1 - a } else { a };
                let b = if from_below { h - 1 - b } else { b };
                let at = 3 * (b * w + a);
                rgb.extend_from_slice(&self.rgb[at..at + 3]);
            }
        }
        Ok(Picture { w: wide as u16, h: high as u16, rgb })
    }
}

#[allow(clippy::large_enum_variant)] // The decoder is stored in a fallible, single-element allocation.
enum Decoder {
    Jpeg(jpeg::Jpeg),
    Png(png::Png),
    Gif(gif::Gif),
    Bmp(bmp::Bmp),
    Raster(raster::Raster),
    Wave(wave::Wave),
    #[cfg(any(feature = "avif", feature = "jxl"))]
    Modern(modern::Modern, u8),
    Ls(ls::Ls),
    Layer(xcf::Layer),
    Pages(pages::Page),
}
pub struct Loader {
    input: File,
    scale: Scale,
    dec: Vec<Decoder>,
    done: bool,
    failure: Option<Error>,
}
impl Loader {
    /// The limit includes the result, loader state and buffers, excluding the caller's source.
    pub fn open(src: Box<dyn Source>, fit: Fit, limit: usize) -> Res<Self> {
        Self::open_inner(src, fit, limit, None)
    }
    /// Crop in encoded pixels before fitting. Large progressive photos may fall back to DC previews.
    pub fn region(src: Box<dyn Source>, rect: [u16; 4], fit: Fit, limit: usize) -> Res<Self> {
        Self::open_inner(src, fit, limit, Some(rect))
    }
    fn open_inner(src: Box<dyn Source>, fit: Fit, limit: usize, rect: Option<[u16; 4]>) -> Res<Self> {
        let mut b = Budget(limit);
        b.charge(size_of::<Self>())?;
        b.charge(size_of::<Decoder>())?;
        let mut state = Vec::new();
        state.try_reserve_exact(1).map_err(|_| Error::NoMemory)?;
        let len = src.len();
        let mut i = Input::new(Part(src, 0, len), &mut b, BUFFER)?;
        let (mut k, mut w, mut h) = i.head()?;
        let icon = k == Kind::Icon;
        if icon {
            let ([at, long], ..) = icon::largest(&mut i)?;
            i = Input { src: Part(i.src.0, at, long), pos: 0, end: 0, start: 0, ..i };
            (k, w, h) = i.head()?;
            if k == Kind::Bmp {
                h /= 2
            }
        }
        if k == Kind::Webp {
            return Err(Error::Unsupported("WebP"));
        }
        if w == 0 || h == 0 || fit.w == 0 || fit.h == 0 {
            return Err(BAD);
        }
        if w.max(h) > 32768 || w * h > 100_000_000 || fit.w.max(fit.h) > 1024 {
            return Err(Error::TooBig);
        }
        let (w, h) = (w as usize, h as usize);
        let mut s = if let Some([x, y, rw, rh]) = rect {
            let (x, y, rw, rh) = (x as usize, y as usize, rw as usize, rh as usize);
            if rw == 0 || rh == 0 || x + rw > w || y + rh > h {
                return Err(BAD);
            }
            let mut s = Scale::new(rw, rh, fit, &mut b)?;
            s.locate(w, h, x, y);
            s
        } else {
            Scale::new(w, h, fit, &mut b)?
        };
        i.seek(0)?;
        let dec = match k {
            Kind::Jpeg => Decoder::Jpeg(jpeg::Jpeg::new(&mut i, &mut s, &mut b)?),
            Kind::Png => Decoder::Png(png::Png::new(&mut i, &mut s, &mut b)?),
            Kind::Bmp => Decoder::Bmp(bmp::Bmp::new(&mut i, &mut s, &mut b, icon)?),
            #[cfg(any(feature = "avif", feature = "jxl"))]
            Kind::Modern(t) => Decoder::Modern(modern::Modern::new(&mut i, &mut s, &mut b)?, t),
            #[cfg(not(any(feature = "avif", feature = "jxl")))]
            Kind::Modern(_) => return Err(BAD),
            Kind::Raster => {
                let sig = i.word()?;
                if sig >> 16 == 0xffd8 {
                    Decoder::Ls(ls::Ls::new(&mut i, &s, &mut b)?)
                } else if sig == 0x504b0304 {
                    i = merged::open(i, &mut b)?;
                    if (i.word()? as usize, i.word()? as usize) != (w, h) {
                        return Err(BAD);
                    }
                    Decoder::Png(png::Png::new(&mut i, &mut s, &mut b)?)
                } else if sig == 0x67696d70 {
                    Decoder::Layer(xcf::Layer::open(&mut i, &s, &mut b)?)
                } else if matches!(sig, 12 | 0xff4fff51) {
                    let (a, c, stream) = wave::head(&mut i)?;
                    if (a as usize, c as usize) != (w, h) {
                        return Err(BAD);
                    }
                    Decoder::Wave(wave::Wave::new(&mut i, &mut s, &mut b, stream)?)
                } else {
                    Decoder::Raster(raster::Raster::new(&mut i, &mut s, &mut b)?)
                }
            }
            Kind::Pages if !icon => Decoder::Pages(pages::Page::new(&mut i, &mut s, &mut b)?),
            Kind::Gif => Decoder::Gif(gif::Gif::new(&mut i, &mut s, &mut b)?),
            Kind::Pages | Kind::Webp | Kind::Icon => return Err(Error::Unsupported("picture in a picture")),
        };
        state.push(dec);
        Ok(Self { input: i, dec: state, scale: s, done: false, failure: None })
    }
    /// One bounded unit of work. Drop to cancel.
    pub fn step(&mut self) -> Res<bool> {
        if let Some(e) = self.failure {
            return Err(e);
        }
        if self.scale.pending() {
            self.scale.advance();
            return Ok(self.done && !self.scale.pending());
        }
        if self.done {
            return Ok(true);
        }
        let (i, s) = (&mut self.input, &mut self.scale);
        i.read = false;
        let result = match &mut self.dec[0] {
            Decoder::Jpeg(j) => j.step(i, s),
            Decoder::Png(p) => p.step(i, s),
            Decoder::Gif(g) => g.step(i, s),
            Decoder::Pages(p) => p.step(i, s),
            Decoder::Bmp(g) => g.step(i, s),
            Decoder::Raster(r) => r.step(i, s),
            #[cfg(any(feature = "avif", feature = "jxl"))]
            Decoder::Modern(r, _) => r.step(i, s),
            Decoder::Wave(r) => r.step(i, s),
            Decoder::Ls(r) => r.step(i, s),
            Decoder::Layer(r) => r.step(i, s),
        };
        self.done = match result {
            Err(Error::Short | Error::Bad(_)) if s.any && !matches!(self.dec[0], Decoder::Pages(_)) => true,
            Ok(v) => v,
            Err(e) => {
                self.failure = Some(e);
                return Err(e);
            }
        };
        Ok(self.done && !s.pending())
    }
    /// Also interrupt native work inside a step when the reader turns the page.
    pub fn cancel_on(&mut self, flag: alloc::sync::Arc<core::sync::atomic::AtomicBool>) {
        #[cfg(any(feature = "avif", feature = "jxl"))]
        if let Some(Decoder::Modern(reader, _)) = self.dec.first_mut() {
            reader.stop = Some(flag)
        }
        #[cfg(not(any(feature = "avif", feature = "jxl")))]
        drop(flag);
    }
    /// CMYK JPEG in PDF normally stores ink amounts. Adobe APP14 and inverted Decode arrays store complements.
    pub fn pdf_inks(&mut self, inverted: bool) {
        if let Some(Decoder::Jpeg(j)) = self.dec.first_mut() {
            j.direct_inks = !inverted;
        }
    }
    pub fn ground(&mut self, rgb: Rgb) {
        self.scale.ground = rgb
    }
    /// Record JPEG row offsets for later zoom requests.
    pub fn mark(&mut self) {
        if let Some(Decoder::Jpeg(j)) = self.dec.first_mut() {
            j.mark()
        }
    }
    /// What was written down, when the picture is done
    pub fn marks(&mut self) -> Option<Marks> {
        match self.dec.first_mut() {
            Some(Decoder::Jpeg(j)) => j.marks(),
            _ => None,
        }
    }
    /// Before the first step of a part: begins where an earlier pass over the same file found its first row.
    pub fn jump(&mut self, m: &Marks) {
        if let Some(Decoder::Jpeg(j)) = self.dec.first_mut() {
            j.jump(&mut self.input, m)
        }
    }
    /// How the camera was held, for `Picture::turned`; what comes out of `take` is as it lies in the file.
    pub fn turn(&self) -> u8 {
        match self.dec.first() {
            #[cfg(any(feature = "avif", feature = "jxl"))]
            Some(Decoder::Modern(_, t)) => *t,
            Some(Decoder::Jpeg(j)) => j.turn,
            Some(Decoder::Raster(r)) => r.turn(),
            _ => 0,
        }
    }
    pub fn take(self) -> Res<Picture> {
        if !self.done || self.scale.pending() || !self.scale.any {
            return Err(Error::Short);
        }
        Ok(self.scale.pic)
    }
}
fn white([r, g, b]: Rgb, a: u8) -> Rgb {
    [r, g, b].map(|v| 255 - (((255 - v) as u16 * a as u16 + 127) / 255) as u8)
}

mod palette;
pub use icon::{part, Part};
pub use inflate::zlib;
pub use inflate::Deflate;
pub use jpeg::Marks;
pub use palette::colours;

const NATIVE: &str = concat!(
    "JPG JPEG JPE JFIF MPO JPS PNG APNG GIF WEBP BMP DIB TIF TIFF DSPG ",
    "QOI WBMP ICO CUR TGA ICB VDA VST PCX PSD DDS PPM PGM PBM PNM XBM XPM SGI RGB RGBA BW SUN RAS ",
    "DNG ARW SR2 CR2 NEF NRW PEF SRW RW2 ORF RAF CR3 KRA ORA XCF JP2 J2K J2C JPC JPF JPX ",
    "ILBM LBM IFF PICT PCT MAC MACP PNTG XWD ANI HDR RGBE PFM FITS FIT FTS DPX PCD KTX JLS",
);
const CONVERT: &str = "HEIC HEIF HIF AVIF AVIFS JXL ICNS EXR JXR WDP HDP DJVU DJV";

fn ending(name: &str, kinds: &'static str) -> Option<&'static str> {
    let (_, ext) = name.rsplit_once('.')?;
    kinds.split(' ').find(|e| ext.eq_ignore_ascii_case(e))
}
/// Picture names accepted by the cover scan.
pub fn supported(name: &str) -> bool {
    ending(name, NATIVE).is_some()
        || cfg!(feature = "jxl") && ending(name, "JXL").is_some()
        || cfg!(feature = "avif") && ending(name, "AVIF AVIFS").is_some()
}
/// Also show files that need conversion, with their kind if no page is available.
pub fn picture_kind(name: &str) -> Option<&'static str> {
    ending(name, NATIVE).or_else(|| ending(name, CONVERT))
}

/// Same directory, same stem. Never treat a failed conversion as its own fallback.
pub fn companion(path: &str) -> Option<alloc::string::String> {
    let (stem, ext) = path.rsplit_once('.')?;
    if ext.eq_ignore_ascii_case("dspg") || ext.contains('/') {
        return None;
    }
    Some(alloc::format!("{stem}.dspg"))
}

/// Cursor for independent complete frames. References and partial frames fall back
/// to the primary still. The caller owns both the encoded bytes and BGRA canvas.
#[derive(Default)]
pub struct Sequence {
    next: u32,
}
impl Sequence {
    pub fn frame(&mut self, data: &[u8], size: [usize; 2], canvas: &mut [u8], room: usize) -> Res<Option<(u32, u32)>> {
        if self.next == u32::MAX {
            return Ok(None);
        }
        let [w, h] = size;
        if w == 0 || h == 0 || w.max(h) > 16384 || w * h * 4 != canvas.len() {
            return Err(BAD);
        }
        #[cfg(any(feature = "avif", feature = "jxl"))]
        return modern::frame(&mut self.next, data, size, canvas, room).map(Some);
        #[cfg(not(any(feature = "avif", feature = "jxl")))]
        {
            let _ = (data, room);
            Err(BAD)
        }
    }
}
