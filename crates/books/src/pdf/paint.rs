// SPDX-License-Identifier: MIT
use super::*;
use alloc::{boxed::Box, sync::Arc};
use ft_image::{Fit, Loader, Part, Picture};

const ROOM: usize = 7 << 20;
const MAX_PIXELS: usize = 720 * 1024;

pub(super) fn filters(d: &[u8]) -> Res<Vec<&[u8]>> {
    let mut out = Vec::new();
    let Some(mut names) = key(d, b"Filter") else { return Ok(out) };
    if let Some(list) = names.strip_prefix(b"[") {
        names = &list[..find(list, b"]").ok_or(BAD)?];
    } else {
        names = atom(names)
    }
    while let Some(name) = next(&mut names) {
        push(&mut out, name, 8)?;
    }
    Ok(out)
}

impl Pdf {
    async fn layer(
        &self,
        input: &mut Input<'_>,
        source: Box<dyn Source>,
        o: &Obj,
        mut data: Option<Vec<u8>>,
        within: [usize; 2],
        room: usize,
    ) -> Res<Picture> {
        if o.at == 0 && data.is_none() {
            return Err(BAD);
        }
        let [w, h] = page::dimensions(&o.d)?;
        let target = [within[0].min(w), within[1].min(h)];
        let [tw, th] = target;
        let len = if let Some(ref b) = data {
            b.len()
        } else if let Some(id) = key(&o.d, b"Length").and_then(|v| refs(v).next()) {
            let l = self.get(input, id).await?;
            int(find(&l.d, b"obj").map_or(&l.d[..], |at| &l.d[at + 3..])).ok_or(BAD)?
        } else {
            num(&o.d, b"Length").ok_or(BAD)?
        };
        if len == 0 || len > 128 << 20 || data.is_none() && len as u64 > input.src.len().saturating_sub(o.at) {
            return Err(BAD);
        }
        let mut list = filters(&o.d)?;
        let mut last = list.pop().unwrap_or_default();
        if matches!(last, b"/ASCII85Decode" | b"/A85" | b"/ASCIIHexDecode" | b"/AHx" | b"/LZWDecode" | b"/LZW") {
            list.push(last);
            last = b"";
        }
        for name in list {
            let b = match data.take() {
                Some(v) => v,
                None if len <= room / 3 => input.get(o.at, len).await?,
                _ => return Err(Error::TooBig),
            };
            data = Some(match name {
                b"/FlateDecode" | b"/Fl" => ft_image::zlib(&b, room / 3)?,
                b"/ASCII85Decode" | b"/A85" => filters::ascii85(&b)?,
                b"/ASCIIHexDecode" | b"/AHx" => hex(&b)?,
                b"/LZWDecode" | b"/LZW" => filters::lzw(&b, &o.d)?.0,
                _ => return Err(Error::Unsupported("PDF filter chain")),
            });
        }
        let available = room.checked_sub(data.as_ref().map_or(0, Vec::capacity)).ok_or(Error::TooBig)?;
        if matches!(last, b"/DCTDecode" | b"/DCT" | b"/JPXDecode") {
            let src: Box<dyn Source> = match data {
                Some(b) => Box::new(Arc::new(b)),
                None => Box::new(Part(source, o.at, len as u64)),
            };
            let expected = if last == b"/JPXDecode" { ft_image::Kind::Raster } else { ft_image::Kind::Jpeg };
            let mut src = src;
            if ft_image::look(&mut src)?.0 != expected {
                return Err(BAD);
            }
            let mut loader = Loader::open(src, Fit { w: tw as u16, h: th as u16, fill: false }, available)?;
            loader.pdf_inks(raster::reversed(&o.d));
            let mut n = 0;
            while !loader.step()? {
                n += 1;
                if n % 8 == 0 {
                    pause().await;
                }
            }
            return loader.take();
        }
        let left = available.checked_sub(tw * th * 3).ok_or(Error::TooBig)?;
        match last {
            b"" | b"/FlateDecode" | b"/Fl" => self.raster(input, o, data, len, !last.is_empty(), target).await,
            b"/CCITTFaxDecode" | b"/CCF" | b"/JBIG2Decode" => {
                let data = match data {
                    Some(v) => v,
                    None if len <= left => input.get(o.at, len).await?,
                    _ => return Err(Error::TooBig),
                };
                let room = room.checked_sub(data.capacity() + tw * th * 3).ok_or(Error::TooBig)?;
                let mut globals = Vec::new();
                if let Some(id) = num(&o.d, b"JBIG2Globals") {
                    let obj = self.get(input, id).await?;
                    globals = stream(input, &obj).await?;
                }
                mono::decode(&o.d, &data, &globals, target, room, last == b"/JBIG2Decode")
            }
            _ => Err(Error::Unsupported("PDF picture")),
        }
    }
}

fn fit([w, h]: [u16; 2], fit: Fit) -> Res<[usize; 2]> {
    if w.min(h) == 0 || fit.w.min(fit.h) == 0 || fit.w.max(fit.h) > 1024 {
        return Err(BAD);
    }
    let scale = (fit.w as f32 / w as f32).min(fit.h as f32 / h as f32);
    let [mut u, mut v] = [w, h].map(|x| ((x as f32 * scale + 0.5) as usize).max(1));
    if u * v > MAX_PIXELS {
        u = u * 5 / 6;
        v = v * 5 / 6;
    }
    Ok([u, v])
}

fn blend(dst: &mut [u8], src: [u8; 3], alpha: u8) {
    if alpha == 255 {
        dst.copy_from_slice(&src);
        return;
    }
    for i in 0..3 {
        dst[i] = ((src[i] as u16 * alpha as u16 + dst[i] as u16 * (255 - alpha as u16) + 127) / 255) as u8;
    }
}
struct Axis {
    start: usize,
    end: usize,
    first: i32,
    last: i32,
}
impl Axis {
    fn new(at: f32, delta: f32, length: usize) -> Res<Self> {
        let a = at * length as f32;
        let b = (at + delta) * length as f32;
        if !(a.abs() <= 1e6 && b.abs() <= 1e6) {
            return Err(BAD);
        }
        let [first, last] = [a, b].map(|v| (v + if v < 0. { -0.5 } else { 0.5 }) as i32);
        Ok(Self {
            start: first.min(last).clamp(0, length as i32) as usize,
            end: first.max(last).clamp(0, length as i32) as usize,
            first,
            last,
        })
    }
    fn span(&self) -> usize {
        self.first.abs_diff(self.last) as usize
    }
    fn sample(&self, i: usize, n: usize) -> usize {
        let k = if self.last > self.first { i as i32 - self.first } else { self.first - 1 - i as i32 };
        ((2 * k as usize + 1) * n) / (2 * self.span())
    }
}

impl Book {
    /// High-bit IDs refer to PDF drawing instructions, never to file offsets.
    pub fn is_scan(&self, id: u32) -> bool {
        self.pdf.is_some() && id & PACKED != 0 && id != u32::MAX
    }

    pub async fn scan_size(&self, src: &mut dyn Source, id: u32) -> Res<(u16, u16)> {
        let pdf = self.pdf.as_ref().ok_or(BAD)?;
        let mut input = Input { src, used: 0 };
        Ok(pdf.layout(&mut input, id).await?.size.into())
    }

    pub async fn scan<S: Source + Clone + 'static>(&self, mut src: S, id: u32, fit_in: Fit) -> Res<Picture> {
        let pdf = self.pdf.as_ref().ok_or(BAD)?;
        let source = src.clone();
        let mut input = Input { src: &mut src, used: 0 };
        let page = pdf.layout(&mut input, id).await?;
        let [w, h] = fit(page.size, fit_in)?;
        let mut rgb = Vec::new();
        let single = page.draws.len() == 1;
        let held: usize =
            page.draws.iter().filter_map(|d| d.inline.as_ref()).map(|(o, b)| o.d.capacity() + b.capacity()).sum();
        let mut pixels = 0usize;
        let mut painted = false;
        for draw in page.draws {
            let [a, b, c, d, x, y] = draw.matrix;
            let swap = a.abs() < 0.00001 && d.abs() < 0.00001;
            if !swap && (b.abs() > 0.00001 || c.abs() > 0.00001) {
                continue;
            }
            let mut ax = Axis::new(x, a + c, w)?;
            let mut ay = Axis::new(y, b + d, h)?;
            let [l, t, r, bottom] = draw.clip;
            ax.start = ax.start.max((l * w as f32 + 0.5) as usize);
            ay.start = ay.start.max((t * h as f32 + 0.5) as usize);
            ax.end = ax.end.min((r * w as f32 + 0.5) as usize);
            ay.end = ay.end.min((bottom * h as f32 + 0.5) as usize);
            if ax.start >= ax.end || ay.start >= ay.end {
                continue;
            }
            let mut target = [ax.span().min(1024), ay.span().min(1024)];
            if swap {
                target.swap(0, 1);
            }
            let (obj, data) = match draw.inline {
                Some((o, b)) => (o, Some(b)),
                None => (pdf.get(&mut input, draw.id).await?, None),
            };
            let [sw, sh] = page::dimensions(&obj.d)?;
            pixels += sw * sh;
            if pixels > 96_000_000 {
                return Err(Error::TooBig);
            }
            let stencil = val(&obj.d, b"ImageMask") == b"true";
            let mask = num(&obj.d, b"SMask").or_else(|| num(&obj.d, b"Mask"));
            let direct = single
                && ax.end - ax.start == w
                && ay.end - ay.start == h
                && !stencil
                && mask.is_none()
                && !swap
                && ax.first == 0
                && ay.first == 0
                && ax.last == w as i32
                && ay.last == h as i32
                && sw >= w
                && sh >= h;
            if !direct && rgb.is_empty() {
                rgb = raster::buffer(w * h * 3, 255)?;
            }
            let room = ROOM.checked_sub(rgb.capacity() + held).ok_or(Error::TooBig)?;
            let alpha = if let Some(id) = mask {
                let m = pdf.get(&mut input, id).await?;
                let mut p = pdf.layer(&mut input, Box::new(source.clone()), &m, None, target, room).await?;
                let inverse = val(&m.d, b"ImageMask") == b"true";
                let n = p.rgb.len() / 3;
                for i in 0..n {
                    p.rgb[i] = if inverse { 255 - p.rgb[i * 3] } else { p.rgb[i * 3] };
                }
                p.rgb.truncate(n);
                // Keep allocation failures recoverable on fragmented heaps.
                let mut compact = Vec::new();
                reserve(&mut compact, n)?;
                compact.extend_from_slice(&p.rgb);
                p.rgb = compact;
                Some(p)
            } else {
                None
            };
            let room = room.checked_sub(alpha.as_ref().map_or(0, |p| p.rgb.capacity())).ok_or(Error::TooBig)?;
            let p = pdf.layer(&mut input, Box::new(source.clone()), &obj, data, target, room).await?;
            if direct {
                if p.w as usize == w && p.h as usize == h {
                    return Ok(p);
                }
                rgb = raster::buffer(w * h * 3, 255)?;
            }
            let mut cols = Vec::new();
            reserve(&mut cols, ax.end - ax.start)?;
            let sizes = |p: &Picture| if swap { [p.h as usize, p.w as usize] } else { [p.w as usize, p.h as usize] };
            let [pw, ph] = sizes(&p);
            let [mw, mh] = alpha.as_ref().map_or([1, 1], sizes);
            for x in ax.start..ax.end {
                cols.push((ax.sample(x, pw), ax.sample(x, mw)));
            }
            for y in ay.start..ay.end {
                let (v, t) = (ay.sample(y, ph), ay.sample(y, mh));
                let row = &mut rgb[(y * w + ax.start) * 3..(y * w + ax.end) * 3];
                for (dst, &(u, s)) in row.as_chunks_mut::<3>().0.iter_mut().zip(&cols) {
                    let i = if swap { u * ph + v } else { v * pw + u };
                    let col = [0, 1, 2].map(|c| p.rgb[i * 3 + c]);
                    if stencil {
                        blend(dst, draw.ink, 255 - col[0]);
                    } else {
                        let opacity = alpha.as_ref().map_or(255, |m| m.rgb[if swap { s * mh + t } else { t * mw + s }]);
                        blend(dst, col, opacity);
                    }
                }
                if y % 32 == 31 {
                    pause().await;
                }
            }
            painted = true;
        }
        if !painted {
            return Err(Error::Unsupported("PDF picture"));
        }
        Ok(Picture { w: w as u16, h: h as u16, rgb })
    }
}
