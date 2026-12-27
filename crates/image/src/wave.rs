// SPDX-License-Identifier: MIT
//! The first contiguous JPEG 2000 codestream. Read at most one buffer per step.
use super::*;
use core::{
    alloc::Layout,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy)]
pub(super) struct Stream {
    at: u64,
    len: u64,
    levels: u8,
    channels: usize,
}

pub(super) fn head<S: Source>(i: &mut Input<S>) -> Res<(u32, u32, Stream)> {
    i.seek(0)?;
    let (mut pos, mut end) = (0, i.src.len());
    if i.word()? != 0xff4fff51 {
        if i.word()? != 0x6a502020 || i.word()? != 0x0d0a870a {
            return Err(BAD);
        }
        pos = 12;
        for _ in 0..128 {
            i.seek(pos)?;
            let (length, tag) = (i.word()?, i.word()?);
            let length = match length {
                0 => end - pos,
                1 => (i.word()? as u64) << 32 | i.word()? as u64,
                n => n as u64,
            };
            if length < i.at() - pos || length > end - pos {
                return Err(BAD);
            }
            if tag == 0x6a703263 {
                end = pos + length;
                pos = i.at();
                break;
            }
            pos += length;
        }
        if i.word()? != 0xff4fff51 {
            return Err(BAD);
        }
    }
    let size = i.be()?;
    i.skip(2)?;
    let (w, h) = (i.word()?, i.word()?);
    if i.word()? != 0 || i.word()? != 0 {
        return Err(Error::Unsupported("JPEG 2000 origin"));
    }
    let (tw, th) = (i.word()?, i.word()?);
    if tw == 0
        || th == 0
        || tw.max(th) > 65536
        || w.div_ceil(tw).saturating_mul(h.div_ceil(th)) > 1024
        || i.word()? != 0
        || i.word()? != 0
    {
        return Err(Error::TooBig);
    }
    let channels = i.be()?;
    if !(1..=4).contains(&channels) || size != 38 + channels * 3 {
        return Err(BAD);
    }
    for _ in 0..channels {
        if i.byte()? & 127 >= 16 || i.be()? != 0x0101 {
            return Err(Error::Unsupported("JPEG 2000 sampling"));
        }
    }
    for _ in 0..64 {
        let tag = i.be()?;
        let len = i.be()?.checked_sub(2).ok_or(BAD)? as usize;
        if tag == 0xff52 && len >= 10 {
            i.skip(5)?;
            let levels = i.byte()?;
            if levels > 16 || i.at() > end {
                return Err(BAD);
            }
            return Ok((w, h, Stream { at: pos, len: end - pos, levels, channels: channels as usize }));
        }
        i.skip(len)?;
    }
    Err(BAD)
}
pub(super) struct Wave {
    data: Vec<u8>,
    pixels: Vec<Rgb>,
    room: usize,
    loaded: usize,
    y: usize,
}
impl Wave {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget, stream: Stream) -> Res<Self> {
        let n = usize::try_from(stream.len).map_err(|_| Error::TooBig)?;
        i.seek(stream.at)?;
        let data = b.array(n, 0)?;
        let mut d = 1;
        loop {
            let count = s.w.div_ceil(d) * s.h.div_ceil(d);
            let need = count.saturating_mul(4 * stream.channels + 3).saturating_add(n).saturating_add(200_000);
            let fits = s.cw / d / 2 >= s.pic.w as usize && s.ch / d / 2 >= s.pic.h as usize;
            if d == 1 << stream.levels.min(5) || !fits && need <= b.0 {
                break;
            }
            d *= 2;
        }
        s.reduce(d);
        let pixels = b.array(s.w * s.h, [0; 3])?;
        if b.0 < 100_000 {
            return Err(Error::TooBig);
        }
        Ok(Self { data, pixels, room: b.0, loaded: 0, y: 0 })
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        if self.loaded < self.data.len() {
            let end = self.data.len().min(self.loaded + BUFFER);
            let got = i.src.read_at(i.at(), &mut self.data[self.loaded..end])?;
            if got == 0 || got > end - self.loaded {
                return Err(Error::Short);
            }
            self.loaded += got;
            i.skip(got)?;
            return Ok(false);
        }
        if self.y == 0 {
            // OpenJPEG's allocator has no context argument. Never wait for another reader.
            static BUSY: AtomicBool = AtomicBool::new(false);
            if BUSY.swap(true, Ordering::Acquire) {
                return Err(Error::NoMemory);
            }
            // SAFETY: the bridge owns the allocator until return and checks all plane lengths before writing w*h triples.
            let result = unsafe {
                ft_j2k(
                    self.data.as_ptr(),
                    self.data.len(),
                    self.pixels.as_mut_ptr(),
                    s.w,
                    s.h,
                    s.factor().trailing_zeros(),
                    self.room,
                )
            };
            BUSY.store(false, Ordering::Release);
            match result {
                1 => (),
                -1 => return Err(Error::TooBig),
                _ => return Err(BAD),
            }
            self.data = Vec::new();
        }
        let at = self.y * s.w;
        s.begin();
        s.put_all(0, &self.pixels[at..at + s.w]);
        self.y += 1;
        s.end(self.y - 1, 1, false, self.y == s.h);
        Ok(self.y == s.h)
    }
}
extern "C" {
    fn ft_j2k(data: *const u8, n: usize, rgb: *mut Rgb, w: usize, h: usize, reduce: u32, room: usize) -> i32;
}
#[no_mangle]
extern "C" fn ft_image_alloc(n: usize) -> *mut u8 {
    let Ok(layout) = Layout::from_size_align(n, 32) else { return core::ptr::null_mut() };
    // SAFETY: allocations include a nonempty header, and null is propagated.
    unsafe { alloc::alloc::alloc(layout) }
}
#[no_mangle]
unsafe extern "C" fn ft_image_free(p: *mut u8, n: usize) {
    // SAFETY: the bridge keeps the exact layout with each block.
    unsafe { alloc::alloc::dealloc(p, Layout::from_size_align_unchecked(n, 32)) }
}
