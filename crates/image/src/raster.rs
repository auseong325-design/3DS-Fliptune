// SPDX-License-Identifier: MIT
//! Older and simpler formats, one row at each step: QOI, TGA, PCX, PNM, XBM, XPM, SGI, Sun, WBMP, DDS, the finished picture in a
//! PSD, and TIFF in strips or tiles. What says how a picture lies in its file is read first and kept in `Head`; only then memory is taken.
use super::*;
use crate::strips::{Strips, Tiff};
mod old;
use old::Old;

/// Bytes from one place of the file on. A picture whose colours lie apart has one for each of them. All that a row can need is
/// brought here before the row begins, with one reading of the card at each step; who wants more than that is damaged.
pub(super) struct Feed {
    next: u64,
    buf: Vec<u8>,
    pos: usize,
    have: usize,
    end: bool,
}
impl Feed {
    /// `n`: the most that a row needs
    pub fn new(at: u64, n: usize, b: &mut Budget) -> Res<Feed> {
        Ok(Feed { next: at, buf: b.array(n + 8192, 0)?, pos: 0, have: 0, end: false })
    }
    pub fn go(&mut self, to: u64) {
        let start = self.next - self.have as u64;
        if (start..=self.next).contains(&to) {
            self.pos = (to - start) as usize
        } else {
            (self.next, self.pos, self.have) = (to, 0, 0)
        }
    }
    /// Whether the next `n` bytes are here, or all that there are. If not, some of them are read.
    pub fn ready(&mut self, src: &mut dyn Source, n: usize) -> Res<bool> {
        self.end = self.next >= src.len();
        if self.end || self.have - self.pos >= n {
            return Ok(true);
        }
        self.buf.copy_within(self.pos..self.have, 0);
        (self.pos, self.have) = (0, self.have - self.pos);
        let room = self.buf.len().min(self.have + BUFFER);
        let n = src.read_at(self.next, &mut self.buf[self.have..room])?;
        if n == 0 || n > room - self.have {
            return Err(Error::Short);
        }
        self.have += n;
        self.next += n as u64;
        Ok(false)
    }
    /// What lies here: at least one byte
    pub fn some(&self) -> Res<&[u8]> {
        if self.pos == self.have {
            return Err(if self.end { Error::Short } else { BAD });
        }
        Ok(&self.buf[self.pos..self.have])
    }
    pub fn used(&mut self, n: usize) {
        self.pos = (self.pos + n).min(self.have)
    }
    #[inline]
    pub fn byte(&mut self) -> Res<u8> {
        let v = self.some()?[0];
        self.pos += 1;
        Ok(v)
    }
    pub fn bytes(&mut self, out: &mut [u8]) -> Res<()> {
        out.copy_from_slice(self.some()?.get(..out.len()).ok_or(Error::Short)?);
        self.pos += out.len();
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(super) enum Form {
    Old(Old),
    Qoi,
    Tga { kind: u8, bits: u8, first: usize, count: usize, depth: u8, alpha: bool, mirror: bool, down: bool },
    Pcx { bits: usize, planes: usize, stride: usize, runs: bool, pal: [Rgb; 16], large: bool },
    Pnm { kind: u8, most: u32 },
    Xbm { wide: bool },
    Xpm { colours: usize, each: usize },
    Sgi { runs: bool, deep: usize, planes: usize },
    Sun { kind: u32, bits: usize, map: usize },
    Wbmp,
    Dds(Dds),
    Psd { planes: usize, bits: usize, mode: u16, map: u64 },
    Tiff(Tiff),
}
#[derive(Clone, Copy)]
pub(super) enum Dds {
    /// Pieces of 4 by 4 points: 1, 2, 3 or 4 of the `BC` formats
    Blocks(u8),
    /// Bits of a point and what of them is red, green, blue and what can be seen through
    Points { bits: usize, masks: [u32; 4] },
}
#[derive(Clone, Copy)]
pub(super) struct Head {
    pub w: u32,
    pub h: u32,
    form: Form,
    /// Where the colours or the points begin
    at: u64,
}

fn le16<S: Source>(i: &mut Input<S>) -> Res<u16> {
    Ok(i.be()?.swap_bytes())
}
fn le32<S: Source>(i: &mut Input<S>) -> Res<u32> {
    Ok(i.word()?.swap_bytes())
}
/// What the first bytes say. `None`: it is none of these.
pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<Option<Head>> {
    i.seek(0)?;
    let mut m = [0; 8];
    for v in &mut m[..(i.src.len().min(8) as usize)] {
        *v = i.byte()?
    }
    let found = match m {
        [b'q', b'o', b'i', b'f', ..] => qoi(i),
        [b'8', b'B', b'P', b'S', 0, 1, ..] => psd(i),
        [b'D', b'D', b'S', b' ', 124, 0, 0, 0] => dds(i),
        [0x01, 0xDA, 0 | 1, 1 | 2, ..] => sgi(i),
        [0x59, 0xA6, 0x6A, 0x95, ..] => sun(i),
        [b'I', b'I', 42, 0, ..] | [b'M', b'M', 0, 42, ..] => {
            crate::strips::head(i).map(|(w, h, t)| of(w, h, Form::Tiff(t), 0))
        }
        [10, 0..=5, 0 | 1, 1 | 2 | 4 | 8, ..] => pcx(i),
        [b'P', b'1'..=b'6', c, ..] if c.is_ascii_whitespace() || c == b'#' => pnm(i, m[1] - b'0'),
        [b'#', b'd', b'e', b'f', b'i', b'n', b'e', b' '] => xbm(i),
        [b'/', b'*', b' ', b'X', b'P', b'M', b' ', b'*'] => xpm(i),
        _ => {
            // these two have no mark of their own; all that is in their heads has to fit
            return Ok(wbmp(i).or_else(|_| old::probe(i, m)).or_else(|_| tga(i)).ok());
        }
    };
    found.map(Some)
}
fn of(w: u32, h: u32, form: Form, at: u64) -> Head {
    Head { w, h, form, at }
}
fn qoi<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(4)?;
    Ok(of(i.word()?, i.word()?, Form::Qoi, 14))
}
fn tga<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(0)?;
    let (id, has, kind) = (i.byte()? as u64, i.byte()?, i.byte()?);
    let (first, count, depth) = (le16(i)? as usize, le16(i)? as usize, i.byte()?);
    i.skip(4)?;
    let (w, h, bits, how) = (le16(i)?, le16(i)?, i.byte()?, i.byte()?);
    let fits = match kind {
        1 | 9 => has == 1 && bits == 8 && count > 0 && count <= 256 && matches!(depth, 15 | 16 | 24 | 32),
        2 | 10 => has < 2 && matches!(bits, 15 | 16 | 24 | 32),
        3 | 11 => has == 0 && bits == 8,
        _ => false,
    };
    // the colours of a picture that needs none are passed over
    let map = if has == 1 { count * (depth as usize).div_ceil(8) } else { 0 };
    if !fits || how & 0xC0 != 0 || w == 0 || h == 0 || (18 + id + map as u64) >= i.src.len() {
        return Err(BAD);
    }
    let (alpha, mirror, down) = (how & 15 == 8 && bits == 32, how & 16 != 0, how & 32 != 0);
    let form = Form::Tga { kind, bits, first, count: if has == 1 { count } else { 0 }, depth, alpha, mirror, down };
    Ok(of(w as u32, h as u32, form, 18 + id))
}
fn pcx<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(1)?;
    let (version, runs, bits) = (i.byte()?, i.byte()? == 1, i.byte()? as usize);
    let [x, y, r, b] = [le16(i)?, le16(i)?, le16(i)?, le16(i)?].map(|v| v as u32);
    i.skip(4)?;
    let mut pal = [[0; 3]; 16];
    for p in pal.as_flattened_mut() {
        *p = i.byte()?
    }
    i.skip(1)?;
    let (planes, stride) = (i.byte()? as usize, le16(i)? as usize);
    if r < x || b < y || !matches!((bits, planes), (8, 1 | 3 | 4) | (1, 1..=4) | (2 | 4, 1)) {
        return Err(BAD);
    }
    let w = r - x + 1;
    if stride < (w as usize * bits).div_ceil(8) {
        return Err(BAD);
    }
    if bits * planes == 1 {
        pal = [[0; 3]; 16];
        pal[1] = [255; 3];
    } else if version == 3 || pal.as_flattened().iter().all(|&v| v == 0) {
        // the sixteen colours of the machines it was written on
        for (n, p) in pal.iter_mut().enumerate() {
            let bright = (n as u8 >> 3) * 85;
            *p = [2, 1, 0].map(|k| (n as u8 >> k & 1) * 170 + bright);
        }
        pal[6][1] = 85;
    }
    let form = Form::Pcx { bits, planes, stride, runs, pal, large: version == 5 };
    Ok(of(w, b - y + 1, form, 128))
}
/// Nobody writes more than this between two things.
const FAR: usize = 4096;
/// Passes over all up to the next quotation mark.
fn quote(mut next: impl FnMut() -> Res<u8>) -> Res<()> {
    for _ in 0..FAR {
        if next()? == b'"' {
            return Ok(());
        }
    }
    Err(BAD)
}
/// A number in letters. What stands before it is passed over, a line after `#` as well.
fn number(mut next: impl FnMut() -> Res<u8>) -> Res<u32> {
    let (mut c, mut remark, mut far) = (next()?, false, 0);
    while remark || !c.is_ascii_digit() {
        remark = (remark || c == b'#') && !matches!(c, b'\n' | b'\r');
        c = next()?;
        far += 1;
        if far > FAR {
            return Err(BAD);
        }
    }
    let mut n = 0u32;
    while c.is_ascii_digit() {
        n = n.checked_mul(10).and_then(|n| n.checked_add((c - b'0') as u32)).ok_or(BAD)?;
        c = match next() {
            Ok(c) => c,
            Err(Error::Short) => break,
            Err(e) => return Err(e),
        }
    }
    Ok(n)
}
fn pnm<S: Source>(i: &mut Input<S>, kind: u8) -> Res<Head> {
    i.seek(2)?;
    let (w, h) = (number(|| i.byte())?, number(|| i.byte())?);
    let most = if matches!(kind, 1 | 4) { 1 } else { number(|| i.byte())? };
    if !(1..=65535).contains(&most) {
        return Err(BAD);
    }
    Ok(of(w, h, Form::Pnm { kind, most }, i.at()))
}
fn xbm<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(0)?;
    let (mut size, mut wide, mut word, mut n) = ([0u32; 2], false, [0u8; 24], 0);
    // the words up to the first bracket: `_width 16`, `_height 16`, `short`
    let mut wants = None;
    for _ in 0..2048 {
        let c = i.byte()?;
        if c.is_ascii_alphanumeric() || c == b'_' {
            word.copy_within(1.., 0);
            word[23] = c;
            n += 1;
            continue;
        }
        let is = |s: &[u8]| word[24 - s.len()..] == *s;
        if n > 0 {
            if let Some(k) = wants.take() {
                let digits = &word[24 - n.min(24)..];
                size[k] = core::str::from_utf8(digits).ok().and_then(|s| s.parse().ok()).ok_or(BAD)?;
            }
            wants = if is(b"_width") {
                Some(0)
            } else if is(b"_height") {
                Some(1)
            } else {
                None
            };
            wide |= is(b"short");
            n = 0;
            word = [0; 24];
        }
        if c == b'{' {
            return if size[0] == 0 || size[1] == 0 {
                Err(BAD)
            } else {
                Ok(of(size[0], size[1], Form::Xbm { wide }, i.at()))
            };
        }
    }
    Err(BAD)
}
fn xpm<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(0)?;
    for _ in 0..2048 {
        if i.byte()? == b'"' {
            let v = [number(|| i.byte())?, number(|| i.byte())?, number(|| i.byte())?, number(|| i.byte())?];
            let [w, h, colours, each] = v;
            // the last number may be followed by the quote itself
            i.seek(i.at() - 1)?;
            while i.byte()? != b'"' {}
            if colours == 0 || colours > 4096 || !(1..=4).contains(&each) {
                return Err(BAD);
            }
            return Ok(of(w, h, Form::Xpm { colours: colours as usize, each: each as usize }, i.at()));
        }
    }
    Err(BAD)
}
fn sgi<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(2)?;
    let (runs, deep, dim) = (i.byte()? == 1, i.byte()? as usize, i.be()?);
    let (w, h, z) = (i.be()? as u32, i.be()? as u32, i.be()? as usize);
    let h = if dim == 1 { 1 } else { h };
    let planes = if dim < 3 { 1 } else { z.min(4) };
    if !(1..=3).contains(&dim) || planes == 0 {
        return Err(BAD);
    }
    Ok(of(w, h, Form::Sgi { runs, deep, planes }, 512))
}
fn sun<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(4)?;
    let (w, h, bits, _, kind) = (i.word()?, i.word()?, i.word()? as usize, i.word()?, i.word()?);
    let (map, long) = (i.word()?, i.word()? as usize);
    if kind > 3 || !matches!(bits, 1 | 8 | 24 | 32) || long > 768 || map != 1 && long > 0 || !long.is_multiple_of(3) {
        return Err(Error::Unsupported("Sun raster"));
    }
    Ok(of(w, h, Form::Sun { kind, bits, map: long / 3 }, 32))
}
fn wbmp<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(0)?;
    if i.be()? != 0 {
        return Err(BAD);
    }
    let mut side = || {
        let mut n = 0u32;
        for _ in 0..3 {
            let b = i.byte()?;
            n = n << 7 | (b & 127) as u32;
            if b < 128 {
                return Ok(n);
            }
        }
        Err(BAD)
    };
    let (w, h) = (side()?, side()?);
    let long = w.div_ceil(8) as u64 * h as u64;
    if w == 0 || h == 0 || i.at() + long != i.src.len() {
        return Err(BAD);
    }
    Ok(of(w, h, Form::Wbmp, i.at()))
}
fn dds<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(12)?;
    let (h, w) = (le32(i)?, le32(i)?);
    i.seek(80)?;
    let (flags, four, bits) = (le32(i)?, i.word()?, le32(i)? as usize);
    let masks = [le32(i)?, le32(i)?, le32(i)?, le32(i)?];
    let form = if flags & 4 != 0 {
        let mut at = 128;
        let kind = match &four.to_be_bytes() {
            b"DXT1" => 1,
            b"DXT2" | b"DXT3" => 2,
            b"DXT4" | b"DXT5" => 3,
            b"ATI1" | b"BC4U" => 4,
            b"ATI2" => 6,
            b"BC5U" => 5,
            b"DX10" => {
                i.seek(128)?;
                at = 148;
                match le32(i)? {
                    70..=72 => 1,
                    73..=75 => 2,
                    76..=78 => 3,
                    79 | 80 => 4,
                    82 | 83 => 5,
                    27..=29 => return Ok(of(w, h, Form::Dds(rgba([255, 0xFF00, 0xFF_0000, 0xFF00_0000])), at)),
                    87 | 91 => return Ok(of(w, h, Form::Dds(rgba([0xFF_0000, 0xFF00, 255, 0xFF00_0000])), at)),
                    _ => return Err(Error::Unsupported("DDS")),
                }
            }
            _ => return Err(Error::Unsupported("DDS")),
        };
        return Ok(of(w, h, Form::Dds(Dds::Blocks(kind)), at));
    } else {
        let grey = flags & 0x2_0000 != 0;
        let [r, g, b, a] = masks;
        Dds::Points {
            bits,
            masks: [r, if grey { r } else { g }, if grey { r } else { b }, if flags & 1 != 0 { a } else { 0 }],
        }
    };
    if !matches!(bits, 8 | 16 | 24 | 32) {
        return Err(Error::Unsupported("DDS"));
    }
    Ok(of(w, h, Form::Dds(form), 128))
}
fn rgba(masks: [u32; 4]) -> Dds {
    Dds::Points { bits: 32, masks }
}
fn psd<S: Source>(i: &mut Input<S>) -> Res<Head> {
    i.seek(12)?;
    let (planes, h, w, bits, mode) = (i.be()? as usize, i.word()?, i.word()?, i.be()? as usize, i.be()?);
    let need = match mode {
        0 | 1 | 2 | 8 => 1,
        3 => 3,
        4 => 4,
        _ => return Err(Error::Unsupported("PSD")),
    };
    if planes < need || !matches!(bits, 1 | 8 | 16) || (bits == 1) != (mode == 0) {
        return Err(Error::Unsupported("PSD"));
    }
    let long = i.word()? as u64;
    let map = i.at();
    if mode == 2 && long < 768 {
        return Err(BAD);
    }
    i.seek(map + long)?;
    for _ in 0..2 {
        let long = i.word()? as u64;
        i.seek(i.at() + long)?;
    }
    Ok(of(w, h, Form::Psd { planes: need, bits, mode, map }, i.at()))
}

/// A picture that is decoded row by row
pub(super) struct Raster {
    head: Head,
    feeds: Vec<Feed>,
    /// The most bytes of each of them that one row can need
    need: usize,
    pal: Vec<Rgb>,
    /// The names of the colours of an XPM, in order, beside `pal`
    names: Vec<u32>,
    line: Vec<Rgb>,
    /// The bytes of a row as they lie in the file, or the rows of a piece of blocks
    raw: Vec<u8>,
    /// Where the rows begin that are packed one by one
    rows: Vec<u32>,
    y: usize,
    /// So much of row `y` has been given on
    x: usize,
    /// A run that goes on: how often, whether it is one of single points, and the point
    left: u32,
    single: bool,
    point: [u8; 4],
    seen: Vec<[u8; 4]>,
    strips: Option<Strips>,
}
impl Raster {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        let head = head(i)?.ok_or(BAD)?;
        if (head.w as usize, head.h as usize) != (s.w, s.h) {
            return Err(BAD);
        }
        let (w, h) = (head.w as usize, head.h as usize);
        let mut r = Raster {
            feeds: Vec::new(),
            need: 0,
            pal: Vec::new(),
            names: Vec::new(),
            line: b.array(w, [255; 3])?,
            raw: Vec::new(),
            rows: Vec::new(),
            y: 0,
            x: 0,
            left: 0,
            single: false,
            point: [0, 0, 0, 255],
            seen: Vec::new(),
            strips: None,
            head,
        };
        i.seek(head.at)?;
        // where the bytes of each plane begin, and how long a row is if all of them are of one length
        let (mut starts, mut planes, mut stride) = ([0u64; 4], 1, None);
        match head.form {
            Form::Old(old) => stride = old.setup(&mut r, i, s, b, &mut starts, &mut planes)?,
            Form::Qoi => {
                r.seen = b.array(64, [0; 4])?;
                r.need = 5 * w;
            }
            Form::Tga { kind, bits, count, depth, down, .. } => {
                r.pal = b.array(count, [0; 3])?;
                for p in &mut r.pal {
                    let [red, green, blue, _] = tga_point(|| i.byte(), depth)?;
                    *p = [red, green, blue]
                }
                let one = (bits as usize).div_ceil(8);
                r.need = w * (one + 1);
                if kind < 8 {
                    stride = Some(w * one)
                }
                s.flip = !down;
            }
            Form::Pcx { bits, planes, stride: one, runs, large, pal } => {
                r.raw = b.array(one * planes, 0)?;
                r.need = 2 * one * planes;
                if bits == 8 && planes == 1 {
                    r.pal = b.array(256, [0; 3])?;
                    i.seek(i.src.len().saturating_sub(769))?;
                    if large && i.byte()? == 12 {
                        for v in r.pal.as_flattened_mut() {
                            *v = i.byte()?
                        }
                    } else {
                        r.pal.iter_mut().enumerate().for_each(|(n, p)| *p = [n as u8; 3])
                    }
                    i.seek(head.at)?
                } else {
                    r.pal = b.array(16, [0; 3])?;
                    r.pal.copy_from_slice(&pal)
                }
                if !runs {
                    stride = Some(one * planes)
                }
            }
            Form::Pnm { kind, most } => {
                let values = if matches!(kind, 3 | 6) { 3 * w } else { w };
                match kind {
                    4 => stride = Some(w.div_ceil(8)),
                    5 | 6 => stride = Some(if most > 255 { 2 * values } else { values }),
                    // written as numbers, with some room for what stands between them
                    _ => r.need = 8 * values + 1024,
                }
            }
            Form::Xbm { .. } => r.need = 16 * w.div_ceil(8) + 1024,
            Form::Wbmp => stride = Some(w.div_ceil(8)),
            Form::Xpm { colours, each } => {
                r.colours(i, colours, each, b)?;
                r.need = w * each + 1024;
            }
            Form::Sgi { runs, deep, planes: n } => {
                planes = n;
                starts = [0, 1, 2, 3].map(|k| k * (w * deep * h) as u64);
                r.raw = b.array(w * n, 0)?;
                r.need = 2 * w * deep + 2;
                if runs {
                    r.rows = b.array(h * n, 0)?;
                    for v in &mut r.rows {
                        *v = i.word()?
                    }
                } else {
                    stride = Some(w * deep)
                }
                s.flip = true;
            }
            Form::Sun { kind, bits, map } => {
                r.pal = b.array(map, [0; 3])?;
                for k in 0..3 {
                    for p in &mut r.pal {
                        p[k] = i.byte()?
                    }
                }
                let one = (w * bits).div_ceil(16) * 2;
                r.raw = b.array(one, 0)?;
                r.need = 2 * one;
                if kind != 2 {
                    stride = Some(one)
                }
            }
            Form::Dds(Dds::Blocks(kind)) => {
                r.raw = b.array(w.next_multiple_of(4) * 12, 0)?;
                r.need = w.div_ceil(4) * if matches!(kind, 1 | 4) { 8 } else { 16 };
            }
            Form::Dds(Dds::Points { bits, .. }) => {
                r.raw = b.array(w * bits / 8, 0)?;
                stride = Some(w * bits / 8)
            }
            Form::Psd { planes: n, bits, mode, map } => {
                planes = n;
                let one = (w * bits).div_ceil(8);
                r.raw = b.array(one * n, 0)?;
                r.need = 2 * one + 2;
                r.single = match i.be()? {
                    0 => false,
                    1 => true,
                    _ => return Err(Error::Unsupported("PSD")),
                };
                if r.single {
                    // the lengths of all rows of all planes, also of those that nobody looks at
                    i.seek(12)?;
                    let all = i.be()? as usize;
                    i.seek(head.at + 2)?;
                    let mut at = (all * h * 2) as u64;
                    for start in &mut starts[..n] {
                        *start = at;
                        for _ in 0..h {
                            at += i.be()? as u64
                        }
                    }
                } else {
                    starts = [0, 1, 2, 3].map(|k| k * (one * h) as u64);
                    stride = Some(one)
                }
                if mode == 2 {
                    r.pal = b.array(256, [0; 3])?;
                    i.seek(map)?;
                    for k in 0..3 {
                        for p in &mut r.pal {
                            p[k] = i.byte()?
                        }
                    }
                }
                i.seek(head.at + 2)?
            }
            Form::Tiff(t) => {
                r.pal = t.colours(i, b)?;
                r.strips = Some(Strips::new(t, w, h, i, b)?);
                planes = 0;
            }
        }
        // a part of the picture begins where one can get in without the rows before it
        let first = r.rows_seen(s).0;
        (r.need, r.y) = match (stride, head.form) {
            (Some(n), _) => (n, first),
            (_, Form::Dds(_)) => (r.need, first / 4 * 4),
            (_, Form::Sgi { .. }) => (r.need, first),
            (_, Form::Tiff(t)) => (0, first / t.rows * t.rows),
            _ => (r.need, 0),
        };
        let skip = match stride {
            Some(n) => n * r.y,
            None => r.need * r.y / 4,
        };
        r.feeds.try_reserve_exact(planes).map_err(|_| Error::NoMemory)?;
        for at in &starts[..planes] {
            r.feeds.push(Feed::new(i.at() + at + skip as u64, r.need, b)?)
        }
        Ok(r)
    }
    /// How the camera was held, as in EXIF
    pub fn turn(&self) -> u8 {
        if let Form::Tiff(t) = self.head.form {
            t.turn
        } else {
            0
        }
    }
    /// The rows of the file from and to which somebody looks at the picture
    fn rows_seen(&self, s: &Scale) -> (usize, usize) {
        let h = self.head.h as usize;
        let [_, y0, _, y1] = s.region.unwrap_or([0, 0, 0, h]);
        if s.flip {
            (h - y1, h - y0)
        } else {
            (y0, y1)
        }
    }
    /// All that the next row needs is in memory.
    fn ready(&mut self, src: &mut dyn Source) -> Res<bool> {
        if let Some(t) = &mut self.strips {
            return t.ready(src, self.y, &self.pal);
        }
        for (k, f) in self.feeds.iter_mut().enumerate() {
            if let Some(&at) = self.rows.get(k * self.head.h as usize + self.y) {
                f.go(at as u64)
            }
            if !f.ready(src, self.need)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        let (first, last) = self.rows_seen(s);
        if self.y >= last {
            return Ok(true);
        }
        let w = self.head.w as usize;
        if self.x == 0 {
            if !self.ready(&mut i.src)? {
                return Ok(false);
            }
            self.row(w)?;
            if self.y < first {
                self.y += 1;
                return Ok(false);
            }
            s.begin()
        }
        // a wide one goes on in the next step
        let [x0, _, x1, _] = s.region.unwrap_or([0, 0, w, 0]);
        let from = self.x.max(x0);
        let to = (from + 2048).min(x1);
        s.put_all(from, &self.line[from..to]);
        self.x = to;
        if to == x1 {
            s.end(self.y, 1, false, false);
            self.x = 0;
            self.y += 1
        }
        Ok(self.y >= last)
    }
    fn row(&mut self, w: usize) -> Res<()> {
        match self.head.form {
            Form::Old(old) => old.row(self, w),
            Form::Qoi => self.qoi(),
            Form::Tga { kind, bits, first, alpha, mirror, .. } => {
                for x in 0..w {
                    if kind > 8 && self.left == 0 {
                        let n = self.feeds[0].byte()?;
                        (self.left, self.single) = ((n & 127) as u32 + 1, n < 128);
                        if !self.single {
                            self.point = tga_point(|| self.feeds[0].byte(), bits)?
                        }
                    }
                    if kind < 8 || self.single {
                        self.point = tga_point(|| self.feeds[0].byte(), bits)?
                    }
                    self.left = self.left.saturating_sub(1);
                    let [r, g, b, a] = self.point;
                    let p = if matches!(kind, 1 | 9) {
                        *(r as usize).checked_sub(first).and_then(|n| self.pal.get(n)).ok_or(BAD)?
                    } else if alpha {
                        white([r, g, b], a)
                    } else {
                        [r, g, b]
                    };
                    self.line[if mirror { w - 1 - x } else { x }] = p
                }
                Ok(())
            }
            Form::Pcx { bits, planes, stride, runs, .. } => {
                for v in &mut self.raw {
                    if self.left == 0 {
                        let c = self.feeds[0].byte()?;
                        (self.left, self.point[0]) =
                            if runs && c >= 0xC0 { ((c & 63) as u32, self.feeds[0].byte()?) } else { (1, c) }
                    }
                    *v = self.point[0];
                    self.left = self.left.saturating_sub(1)
                }
                for (x, p) in self.line.iter_mut().enumerate() {
                    *p = if bits == 8 {
                        let c = [0, 1, 2].map(|k| self.raw[if planes > 1 { k * stride + x } else { x }]);
                        if planes == 1 {
                            self.pal[c[0] as usize]
                        } else {
                            c
                        }
                    } else {
                        let one = |k: usize| {
                            let at = x * bits;
                            self.raw[k * stride + at / 8] as usize >> (8 - bits - at % 8) & ((1 << bits) - 1)
                        };
                        self.pal[(0..planes).fold(0, |n, k| n | one(k) << k)]
                    }
                }
                Ok(())
            }
            Form::Pnm { kind, most } => {
                let f = &mut self.feeds[0];
                if kind == 4 {
                    return bits(f, &mut self.line, |v| [255 * (1 - v); 3]);
                }
                for p in &mut self.line {
                    let mut one = || -> Res<u8> {
                        let v = match (kind, most) {
                            // these need no space between them
                            (1, _) => loop {
                                match f.byte()? {
                                    c @ b'0'..=b'1' => break (b'1' - c) as u32,
                                    b'#' => while f.byte()? != b'\n' {},
                                    _ => {}
                                }
                            },
                            (2 | 3, _) => number(|| f.byte())?,
                            (_, ..=255) => f.byte()? as u32,
                            _ => u16::from_be_bytes([f.byte()?, f.byte()?]) as u32,
                        };
                        Ok((v.min(most) * 255 / most) as u8)
                    };
                    *p = if matches!(kind, 3 | 6) { [one()?, one()?, one()?] } else { [one()?; 3] }
                }
                Ok(())
            }
            Form::Xbm { wide } => {
                let f = &mut self.feeds[0];
                for some in self.line.chunks_mut(if wide { 16 } else { 8 }) {
                    let mut c = f.byte()?;
                    while !c.is_ascii_digit() {
                        c = f.byte()?
                    }
                    let (mut v, mut base) = (0u32, 10);
                    while c.is_ascii_alphanumeric() {
                        match (c as char).to_digit(base) {
                            Some(d) => v = v.wrapping_mul(base).wrapping_add(d),
                            None if v == 0 && matches!(c, b'x' | b'X') => base = 16,
                            None => return Err(BAD),
                        }
                        c = f.byte()?
                    }
                    some.iter_mut().enumerate().for_each(|(k, p)| *p = [if v >> k & 1 == 1 { 0 } else { 255 }; 3])
                }
                Ok(())
            }
            Form::Xpm { each, .. } => {
                let f = &mut self.feeds[0];
                quote(|| f.byte())?;
                for p in &mut self.line {
                    let mut name = 0;
                    for _ in 0..each {
                        name = name << 8 | f.byte()? as u32
                    }
                    *p = self.pal[self.names.binary_search(&name).map_err(|_| BAD)?]
                }
                quote(|| f.byte())?;
                Ok(())
            }
            Form::Sgi { runs, deep, planes } => {
                for k in 0..planes {
                    let f = &mut self.feeds[k];
                    let to = &mut self.raw[k * w..][..w];
                    // of two bytes the first one is enough
                    let one = |f: &mut Feed| -> Res<(u8, u8)> {
                        let v = f.byte()?;
                        Ok((v, if deep == 2 { f.byte()? } else { v }))
                    };
                    if !runs {
                        to.iter_mut().try_for_each(|v| one(f).map(|p| *v = p.0))?;
                        continue;
                    }
                    let mut x = 0;
                    while x < w {
                        let n = one(f)?.1;
                        let many = (n & 127) as usize;
                        if many == 0 {
                            break;
                        }
                        let end = (x + many).min(w);
                        if n > 127 {
                            to[x..end].iter_mut().try_for_each(|v| one(f).map(|p| *v = p.0))?
                        } else {
                            to[x..end].fill(one(f)?.0)
                        }
                        x = end
                    }
                }
                for (x, p) in self.line.iter_mut().enumerate() {
                    let c = |k: usize| self.raw[k * w + x];
                    *p = match planes {
                        1 => [c(0); 3],
                        2 => white([c(0); 3], c(1)),
                        3 => [c(0), c(1), c(2)],
                        _ => white([c(0), c(1), c(2)], c(3)),
                    }
                }
                Ok(())
            }
            Form::Sun { kind, bits, .. } => {
                let f = &mut self.feeds[0];
                if kind == 2 {
                    for v in &mut self.raw {
                        if self.left == 0 {
                            (self.left, self.point[0]) = match f.byte()? {
                                0x80 => match f.byte()? {
                                    0 => (1, 0x80),
                                    n => (n as u32 + 1, f.byte()?),
                                },
                                v => (1, v),
                            }
                        }
                        *v = self.point[0];
                        self.left -= 1
                    }
                } else {
                    f.bytes(&mut self.raw)?
                }
                let pal = &self.pal;
                for (x, p) in self.line.iter_mut().enumerate() {
                    let of = |n: usize, plain: u8| {
                        if pal.is_empty() {
                            Ok([plain; 3])
                        } else {
                            pal.get(n).copied().ok_or(BAD)
                        }
                    };
                    *p = match bits {
                        1 => {
                            let v = self.raw[x / 8] >> (7 - x % 8) & 1;
                            of(v as usize, 255 * (1 - v))?
                        }
                        8 => of(self.raw[x] as usize, self.raw[x])?,
                        n => {
                            // four bytes begin with one that says nothing
                            let at = x * n / 8 + n / 32;
                            let [a, b, c] = [self.raw[at], self.raw[at + 1], self.raw[at + 2]];
                            if kind == 3 {
                                [a, b, c]
                            } else {
                                [c, b, a]
                            }
                        }
                    }
                }
                Ok(())
            }
            Form::Wbmp => bits(&mut self.feeds[0], &mut self.line, |v| [255 * v; 3]),
            Form::Dds(Dds::Points { bits, masks }) => {
                self.feeds[0].bytes(&mut self.raw)?;
                let one = |v: u32, m: u32| {
                    let v = (v & m) as u64 >> m.trailing_zeros().min(31);
                    let most = (m >> m.trailing_zeros().min(31)) as u64;
                    (v * 255 / most.max(1)) as u8
                };
                for (p, d) in self.line.iter_mut().zip(self.raw.chunks_exact(bits / 8)) {
                    let v = d.iter().rev().fold(0, |v, &b| v << 8 | b as u32);
                    let rgb = [one(v, masks[0]), one(v, masks[1]), one(v, masks[2])];
                    *p = if masks[3] != 0 { white(rgb, one(v, masks[3])) } else { rgb }
                }
                Ok(())
            }
            Form::Dds(Dds::Blocks(kind)) => {
                let wide = w.next_multiple_of(4);
                if self.y.is_multiple_of(4) {
                    for x in (0..wide).step_by(4) {
                        let mut d = [0; 16];
                        let long = if matches!(kind, 1 | 4) { 8 } else { 16 };
                        self.feeds[0].bytes(&mut d[..long])?;
                        for (n, p) in block(kind, &d).into_iter().enumerate() {
                            let at = (n / 4 * wide + x + n % 4) * 3;
                            self.raw[at..at + 3].copy_from_slice(&p)
                        }
                    }
                }
                let row = &self.raw[self.y % 4 * wide * 3..][..w * 3];
                self.line.copy_from_slice(row.as_chunks::<3>().0);
                Ok(())
            }
            Form::Psd { planes, bits, mode, .. } => {
                let stride = (w * bits).div_ceil(8);
                for (f, to) in self.feeds.iter_mut().zip(self.raw.chunks_exact_mut(stride)) {
                    if self.single {
                        packbits(f, to)?
                    } else {
                        f.bytes(to)?
                    }
                }
                for (x, p) in self.line.iter_mut().enumerate() {
                    let c = |k: usize| self.raw[k * stride + x * bits / 8];
                    *p = match (mode, planes) {
                        (0, _) => [if c(0) >> (7 - x % 8) & 1 == 1 { 0 } else { 255 }; 3],
                        (2, _) => self.pal[c(0) as usize],
                        (3, _) => [c(0), c(1), c(2)],
                        // the colours of ink are kept the other way round: 255 is none
                        (4, _) => [0, 1, 2].map(|k| (c(k) as u16 * c(3) as u16 / 255) as u8),
                        _ => [c(0); 3],
                    }
                }
                Ok(())
            }
            Form::Tiff(_) => self.strips.as_mut().ok_or(BAD)?.row(&self.pal, &mut self.line, self.y),
        }
    }
    fn qoi(&mut self) -> Res<()> {
        let f = &mut self.feeds[0];
        for p in &mut self.line {
            if self.left > 0 {
                self.left -= 1
            } else {
                let [r, g, b, a] = self.point;
                let c = f.byte()?;
                self.point = match c {
                    0xFE => [f.byte()?, f.byte()?, f.byte()?, a],
                    0xFF => [f.byte()?, f.byte()?, f.byte()?, f.byte()?],
                    0..64 => self.seen[c as usize],
                    64..128 => {
                        let d = |v: u8, n: u8| v.wrapping_add(c >> n & 3).wrapping_sub(2);
                        [d(r, 4), d(g, 2), d(b, 0), a]
                    }
                    128..192 => {
                        let (n, g1) = (f.byte()?, (c & 63).wrapping_sub(32));
                        let d = |v: u8, by: u8| v.wrapping_add(g1).wrapping_sub(8).wrapping_add(by);
                        [d(r, n >> 4), g.wrapping_add(g1), d(b, n & 15), a]
                    }
                    _ => {
                        self.left = (c & 63) as u32;
                        self.point
                    }
                };
                let [r, g, b, a] = self.point.map(|v| v as usize);
                self.seen[(r * 3 + g * 5 + b * 7 + a * 11) % 64] = self.point
            }
            let [r, g, b, a] = self.point;
            *p = white([r, g, b], a)
        }
        Ok(())
    }
    /// The lines of an XPM that give a name to every colour: `"a c #FF0000"`
    fn colours(&mut self, f: &mut File, n: usize, each: usize, b: &mut Budget) -> Res<()> {
        let mut all = b.array(n, (0u32, [255u8; 3]))?;
        for one in &mut all {
            quote(|| f.byte())?;
            for _ in 0..each {
                one.0 = one.0 << 8 | f.byte()? as u32
            }
            let (mut text, mut n) = ([0u8; 96], 0);
            loop {
                match f.byte()? {
                    b'"' => break,
                    c if n < text.len() => (text[n], n) = (c.to_ascii_lowercase(), n + 1),
                    _ => {}
                }
            }
            let words = || text[..n].split(|c| c.is_ascii_whitespace()).filter(|w| !w.is_empty());
            // for a screen with colours, or else the one for shades of grey, or for black and white
            for key in [&b"c"[..], b"g", b"g4", b"m"] {
                if let Some(at) = words().position(|w| w == key) {
                    one.1 = named(words().nth(at + 1).unwrap_or_default());
                    break;
                }
            }
        }
        all.sort_unstable_by_key(|c| c.0);
        self.names = b.array(n, 0)?;
        self.pal = b.array(n, [0; 3])?;
        for (i, (name, c)) in all.into_iter().enumerate() {
            (self.names[i], self.pal[i]) = (name, c)
        }
        Ok(())
    }
}
/// `#rgb`, `#rrggbb`, `#rrrrggggbbbb`, or one of the names that are in use. What is not known, or is nothing, is paper.
fn named(s: &[u8]) -> Rgb {
    if let Some(hex) = s.strip_prefix(b"#") {
        let long = hex.len() / 3;
        let digit = |i: usize| hex.get(i).and_then(|&c| (c as char).to_digit(16)).unwrap_or(0) as u8;
        return [0, 1, 2].map(|k| match long {
            0 => 0,
            1 => digit(k) * 17,
            _ => digit(k * long) << 4 | digit(k * long + 1),
        });
    }
    match s {
        b"black" => [0; 3],
        b"red" => [255, 0, 0],
        b"green" | b"lime" => [0, 255, 0],
        b"blue" => [0, 0, 255],
        b"yellow" => [255, 255, 0],
        b"cyan" | b"aqua" => [0, 255, 255],
        b"magenta" | b"fuchsia" => [255, 0, 255],
        b"gray" | b"grey" => [190; 3],
        b"orange" => [255, 165, 0],
        b"brown" => [165, 42, 42],
        b"navy" => [0, 0, 128],
        _ => match s.strip_prefix(b"gray").or(s.strip_prefix(b"grey")) {
            Some(n) => {
                let n =
                    n.iter().filter(|c| c.is_ascii_digit()).fold(0u32, |v, c| (v * 10 + (c - b'0') as u32).min(100));
                [(n * 255 / 100) as u8; 3]
            }
            None => [255; 3],
        },
    }
}
/// Red, green, blue and how solid it is. Of an index the first one counts.
fn tga_point(mut next: impl FnMut() -> Res<u8>, bits: u8) -> Res<[u8; 4]> {
    Ok(match bits {
        8 => [next()?; 4],
        15 | 16 => {
            let v = u16::from_le_bytes([next()?, next()?]);
            let c = |n: u16| ((v >> n & 31) as u32 * 255 / 31) as u8;
            [c(10), c(5), c(0), 255]
        }
        _ => {
            let [b, g, r] = [next()?, next()?, next()?];
            [r, g, b, if bits == 32 { next()? } else { 255 }]
        }
    })
}
/// Eight points to a byte, the first one highest
fn bits(f: &mut Feed, line: &mut [Rgb], colour: impl Fn(u8) -> Rgb) -> Res<()> {
    for some in line.chunks_mut(8) {
        let v = f.byte()?;
        some.iter_mut().enumerate().for_each(|(k, p)| *p = colour(v >> (7 - k) & 1))
    }
    Ok(())
}
/// One row that is packed by itself
pub(super) fn packbits(f: &mut Feed, out: &mut [u8]) -> Res<()> {
    let mut x = 0;
    while x < out.len() {
        let n = f.byte()? as i8;
        let many = n.unsigned_abs() as usize + 1;
        let end = (x + many).min(out.len());
        match n {
            -128 => continue,
            0.. => {
                f.bytes(&mut out[x..end])?;
                // whoever wrote too much meant it for this row
                for _ in 0..(x + many).saturating_sub(end) {
                    f.byte()?;
                }
            }
            _ => out[x..end].fill(f.byte()?),
        }
        x = end
    }
    Ok(())
}
/// Sixteen points out of 8 or 16 bytes
fn block(kind: u8, d: &[u8; 16]) -> [Rgb; 16] {
    let (alpha, colour) = if matches!(kind, 1 | 4) { (&d[..8], &d[..8]) } else { d.split_at(8) };
    // eight steps between two values, of which each point names one with three bits
    let step = |alpha: &[u8], n: usize| {
        let (a, b) = (alpha[0] as u32, alpha[1] as u32);
        let bits = alpha[2..8].iter().rev().fold(0u64, |v, &b| v << 8 | b as u64);
        let k = (bits >> (3 * n) & 7) as u32;
        (match k {
            0 => a,
            1 => b,
            _ if a > b => ((8 - k) * a + (k - 1) * b) / 7,
            6 => 0,
            7 => 255,
            _ => ((6 - k) * a + (k - 1) * b) / 5,
        }) as u8
    };
    if matches!(kind, 5 | 6) {
        return core::array::from_fn(|n| {
            let (x, y) = (step(alpha, n), step(colour, n));
            if kind == 5 {
                return [x, y, 0];
            }
            // ATI 3Dc stores the axes in reverse order and leaves the normal's height implicit.
            let square = (65025i32 - i32::from(x).pow(2) - i32::from(y).pow(2)) / 2;
            let z = if square > 0 {
                let floor = square.isqrt();
                (floor + i32::from(square - floor * floor > floor)) as u8
            } else {
                127
            };
            [y, x, z]
        });
    }
    if kind == 4 {
        return core::array::from_fn(|n| [step(alpha, n); 3]);
    }
    let two = [u16::from_le_bytes([colour[0], colour[1]]), u16::from_le_bytes([colour[2], colour[3]])];
    let [p, q] = two.map(|v| {
        let c = |n: u16, most: u16| ((v >> n & most) as u32 * 255 / most as u32) as u8;
        [c(11, 31), c(5, 63), c(0, 31)]
    });
    let mix = |a: u32, b: u32| {
        let c = |k: usize| ((p[k] as u32 * a + q[k] as u32 * b) / (a + b)) as u8;
        [c(0), c(1), c(2)]
    };
    let four = if two[0] > two[1] || kind != 1 { [p, q, mix(2, 1), mix(1, 2)] } else { [p, q, mix(1, 1), [255; 3]] };
    core::array::from_fn(|n| {
        let c = four[(colour[4 + n / 4] >> (2 * (n % 4)) & 3) as usize];
        match kind {
            2 => white(c, (alpha[n / 2] >> (4 * (n % 2)) & 15) * 17),
            3 => white(c, step(alpha, n)),
            _ => c,
        }
    })
}
