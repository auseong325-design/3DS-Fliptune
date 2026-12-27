// SPDX-License-Identifier: MIT
//! Count ink under each output pixel. Do not throw away narrow stems or
//! ledger lines by choosing just one sample from a block of white paper.
use super::*;
use ft_image::Picture;
use hayro_ccitt::{DecodeSettings, EncodingMode};

struct Ink {
    w: usize,
    h: usize,
    y: usize,
    tw: usize,
    th: usize,
    out_y: usize,
    top: usize,
    ends: Vec<usize>,
    sums: Vec<u32>,
    pixels: Vec<u8>,
    flip: bool,
}
impl Ink {
    fn run(&mut self, mut x: usize, end: usize) {
        let mut i = x * self.tw / self.w;
        while x < end && i < self.tw {
            let stop = self.ends[i].min(end);
            self.sums[i] += (stop - x) as u32;
            x = stop;
            i += 1;
        }
    }
    fn finish(&mut self) {
        self.y += 1;
        if self.y < (self.out_y + 1) * self.h / self.th {
            return;
        }
        let mut left = 0;
        let start = self.out_y * self.tw * 3;
        let mut dst = self.pixels[start..].as_chunks_mut::<3>().0.iter_mut();
        for (i, n) in self.sums.iter_mut().enumerate() {
            let right = self.ends[i];
            let area = ((self.y - self.top) * (right - left)) as u32;
            let ink = if *n == 0 {
                0
            } else if *n == area {
                255
            } else if *n <= 16_000_000 {
                ((*n * 255 + area / 2) / area) as u8
            } else {
                ((*n as u64 * 255 + area as u64 / 2) / area as u64) as u8
            };
            let value = if self.flip { ink } else { 255 - ink };
            if let Some(pixel) = dst.next() {
                pixel.fill(value)
            }
            *n = 0;
            left = right;
        }
        self.top = self.y;
        self.out_y += 1;
    }
    fn words(&mut self, row: &[u32]) {
        if self.y >= self.h {
            return;
        }
        for (i, &word) in row.iter().enumerate() {
            let mut bits = word;
            while bits != 0 {
                let first = bits.leading_zeros();
                let ones = (bits << first).leading_ones();
                let start = i * 32 + first as usize;
                self.run(start, (start + ones as usize).min(self.w));
                bits &= u32::MAX.checked_shr(first + ones).unwrap_or_default();
            }
        }
        self.finish();
    }
}
impl hayro_ccitt::Decoder for Ink {
    fn push_row(&mut self, changes: &[u32]) {
        if self.y >= self.h {
            return;
        }
        for pair in changes.chunks(2) {
            self.run(pair[0] as usize, pair.get(1).map_or(self.w, |v| *v as usize));
        }
        self.finish()
    }
}

pub(super) fn decode(
    d: &[u8],
    data: &[u8],
    globals: &[u8],
    target: [usize; 2],
    room: usize,
    jbig: bool,
) -> Res<Picture> {
    let [w, h] = page::dimensions(d)?;
    let [tw, th] = target;
    let mut ink = Ink {
        w,
        h,
        y: 0,
        tw,
        th,
        out_y: 0,
        top: 0,
        ends: (1..=tw).map(|i| (i * w).div_ceil(tw)).collect(),
        sums: raster::buffer(tw, 0)?,
        pixels: raster::buffer(tw * th * 3, 0)?,
        flip: raster::reversed(d),
    };
    if jbig {
        use core::sync::atomic::{AtomicUsize, Ordering};
        use hayro_jbig2::{CancelHandle, DecodeSettings, Globals, Page};
        let count = AtomicUsize::new(0);
        let mut settings = DecodeSettings {
            strict: true,
            memory_limit: Some(768 << 10),
            cancel: Some(CancelHandle::new(move || count.fetch_add(1, Ordering::Relaxed) > 32768)),
        };
        let left =
            room.checked_sub(globals.len() + if globals.is_empty() { 0 } else { 768 << 10 }).ok_or(Error::TooBig)?;
        let globals = if globals.is_empty() { None } else { Some(Globals::new(globals, &settings).map_err(|_| BAD)?) };
        settings.memory_limit = Some(left);
        let page = Page::new_embedded(data, globals.as_ref(), &settings).map_err(|_| BAD)?;
        if page.width() as usize != w || page.height() as usize != h {
            return Err(BAD);
        }
        if !page.stream_rows(&mut ink).map_err(|_| BAD)? {
            let bitmap = page.decode().map_err(|e| match e {
                hayro_jbig2::DecodeError::MemoryLimitExceeded => Error::TooBig,
                _ => BAD,
            })?;
            for row in bitmap.rows() {
                ink.words(row);
            }
        }
    } else {
        let settings = fax(d, w, h)?;
        ink.flip ^= val(d, b"BlackIs1") == b"true";
        hayro_ccitt::decode(data, &mut ink, &settings).map_err(|_| BAD)?;
    }
    if ink.y != h {
        return Err(Error::Short);
    }
    Ok(Picture { w: tw as u16, h: th as u16, rgb: ink.pixels })
}
impl hayro_jbig2::RowSink for Ink {
    fn words(&mut self, row: &[u32]) {
        Ink::words(self, row);
    }
}

pub(super) fn fax(d: &[u8], w: usize, h: usize) -> Res<DecodeSettings> {
    if num(d, b"Columns").unwrap_or(w) != w {
        return Err(BAD);
    }

    let k = core::str::from_utf8(val(d, b"K")).ok().and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    let settings = DecodeSettings {
        columns: w as u32,
        rows: h as u32,
        end_of_block: val(d, b"EndOfBlock") != b"false",
        end_of_line: val(d, b"EndOfLine") == b"true",
        rows_are_byte_aligned: val(d, b"EncodedByteAlign") == b"true",
        encoding: match k {
            0 => EncodingMode::Group3_1D,
            1.. => EncodingMode::Group3_2D,
            _ => EncodingMode::Group4,
        },
        strict: true,
        cancel: None,
    };
    Ok(settings)
}
