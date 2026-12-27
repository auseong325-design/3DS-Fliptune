// SPDX-License-Identifier: MIT
use super::*;
use core::sync::atomic::{AtomicBool, Ordering};
pub(super) struct Tile {
    pub at: u64,
    pub len: usize,
    pub w: u32,
    pub h: u32,
    pub x: u32,
    pub y: u32,
    pub alpha: bool,
}
pub(super) struct Modern {
    pub stop: Option<alloc::sync::Arc<AtomicBool>>,
    #[cfg(feature = "jxl")]
    xl: Option<[u32; 5]>,
    tiles: Vec<Tile>,
    tile: usize,
    data: Vec<u8>,
    read: usize,
    rgba: Vec<[u8; 4]>,
    room: usize,
    row: usize,
    x: u32,
    y: u32,
    mc: u32,
    range: u32,
}
extern "C" {
    #[cfg(feature = "jxl")]
    fn ft_jxl(
        data: *const u8,
        size: usize,
        room: usize,
        out: *mut u8,
        args: *const u32,
        info: *mut u32,
        profile: *mut u8,
    ) -> i32;
    #[cfg(feature = "avif")]
    fn ft_av1(data: *const u8, size: usize, room: usize, out: *mut u8, args: *const u32) -> i32;
}
impl Modern {
    pub fn new(i: &mut File, s: &mut Scale, b: &mut Budget) -> Res<Self> {
        #[cfg(feature = "jxl")]
        if matches!(i.word()?, 12 | 0xff0a0000..=0xff0affff) {
            if b.0 < 8 << 20 && s.w * s.h > 1_048_576 {
                return Err(Error::TooBig);
            }
            let len = usize::try_from(i.src.len()).map_err(|_| Error::TooBig)?;
            let data = b.array(len, 0)?;
            let dc = s.w * s.h > b.0.saturating_sub(700000) / 32 && s.w * s.h > 65536;
            let args = [s.w as u32, s.h as u32, dc as u32, 0, 0];
            if dc {
                s.reduce(8)
            }
            let rgba = b.array(s.w * s.h, [255; 4])?;
            return Ok(Self {
                xl: Some(args),
                stop: None,
                tiles: Vec::new(),
                tile: 0,
                data,
                read: 0,
                rgba,
                room: b.0,
                row: 0,
                x: 0,
                y: 0,
                mc: 0,
                range: 0,
            });
        }
        #[cfg(not(feature = "avif"))]
        return Err(BAD);
        #[cfg(feature = "avif")]
        {
            let head = avif::read(i)?;
            if (head.w as usize, head.h as usize) != (s.w, s.h) {
                return Err(BAD);
            }
            if b.0 < 8 << 20 && s.w * s.h > 1_048_576 {
                return Err(Error::TooBig);
            }
            b.charge(head.tiles.capacity() * size_of::<Tile>() + head.icc.len())?;
            s.map = colour::Map::icc(&head.icc).or_else(|| colour::Map::cicp(head.prim, head.trc));
            if s.map.is_some() {
                b.charge(16384)?
            }
            let len = head.tiles.iter().map(|v| v.len).max().ok_or(BAD)?;
            let data = b.array(len, 0)?;
            let mut d = 1;
            while d < 32 && s.cw / d / 2 >= s.pic.w as usize && s.ch / d / 2 >= s.pic.h as usize {
                d *= 2
            }
            s.reduce(d);
            let rgba = b.array(s.w * s.h, [255u8; 4])?;
            let room = b.0;
            if room < 150000 {
                return Err(Error::TooBig);
            }
            Ok(Self {
                #[cfg(feature = "jxl")]
                xl: None,
                stop: None,
                tiles: head.tiles,
                tile: 0,
                data,
                read: 0,
                rgba,
                room,
                row: 0,
                x: head.x,
                y: head.y,
                mc: head.mc,
                range: head.range,
            })
        }
    }
    pub fn step(&mut self, i: &mut File, s: &mut Scale) -> Res<bool> {
        #[cfg(feature = "jxl")]
        if let Some(args) = self.xl {
            if self.read < self.data.len() {
                let end = self.data.len().min(self.read + BUFFER);
                let n = i.src.read_at(self.read as u64, &mut self.data[self.read..end])?;
                if n == 0 || n > end - self.read {
                    return Err(Error::Short);
                }
                self.read += n;
                return Ok(false);
            }
            let mut info = [0, 0, 1, 13, 0, 0, 0];
            let mut room = Budget(self.room);
            let mut profile = room.array(65536, 0u8)?;
            guarded(self.stop.as_deref(), || {
                // SAFETY: output holds ceil(width/d)*ceil(height/d) RGBA pixels.
                unsafe {
                    ft_jxl(
                        self.data.as_ptr(),
                        self.data.len(),
                        room.0,
                        self.rgba.as_mut_ptr().cast(),
                        args.as_ptr(),
                        info.as_mut_ptr(),
                        profile.as_mut_ptr(),
                    )
                }
            })?;
            s.map = jxl::profile(&info, &profile);
            self.xl = None;
            self.data = Vec::new();
            return Ok(false);
        }
        #[cfg(feature = "avif")]
        if let Some(t) = self.tiles.get(self.tile) {
            let d = s.factor() as u32;
            let axis = |at: u32, n: u32, base: u32, max: usize| {
                let first = at.saturating_sub(base).div_ceil(d);
                let end = (at + n).saturating_sub(base).div_ceil(d).min(max as u32);
                (first, base + first * d - at, end.saturating_sub(first))
            };
            let (x, tx, w) = axis(t.x, t.w, self.x, s.w);
            let (y, ty, h) = axis(t.y, t.h, self.y, s.h);
            if w != 0 && h != 0 {
                if self.read < t.len {
                    let end = t.len.min(self.read + BUFFER);
                    let got = i.src.read_at(t.at + self.read as u64, &mut self.data[self.read..end])?;
                    if got == 0 || got > end - self.read {
                        return Err(Error::Short);
                    }
                    self.read += got;
                    return Ok(false);
                }
                let args = [t.w, t.h, tx, ty, w, h, s.w as u32, d, t.alpha as u32, self.mc, self.range];
                let target = self.rgba.get_mut(y as usize * s.w + x as usize..).ok_or(BAD)?;
                if tx + (w - 1) * d >= t.w
                    || ty + (h - 1) * d >= t.h
                    || target.len() < (h as usize - 1) * s.w + w as usize
                {
                    return Err(BAD);
                }
                guarded(self.stop.as_deref(), || {
                    // SAFETY: checked the last sample of the tile and the last write above.
                    unsafe { ft_av1(self.data.as_ptr(), t.len, self.room, target.as_mut_ptr().cast(), args.as_ptr()) }
                })?;
            }
            self.tile += 1;
            self.read = 0;
            return Ok(false);
        }
        s.begin();
        for (x, &[r, g, b, a]) in self.rgba[self.row * s.w..][..s.w].iter().enumerate() {
            s.put(x, s.over([r, g, b], a))
        }
        self.row += 1;
        s.end(self.row - 1, 1, false, self.row == s.h);
        Ok(self.row == s.h)
    }
}
#[no_mangle]
unsafe extern "C" fn ft_cancelled(flag: *const AtomicBool) -> i32 {
    // SAFETY: only passed from guarded(), with an Arc held throughout the C call.
    unsafe { (*flag).load(Ordering::Relaxed) as i32 }
}
fn guarded(flag: Option<&AtomicBool>, run: impl FnOnce() -> i32) -> Res<()> {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::Acquire) {
        return Err(Error::NoMemory);
    }
    extern "C" {
        fn ft_watch(flag: *const AtomicBool);
    }
    // SAFETY: the native guard serializes access and no pointer outlives this call.
    unsafe { ft_watch(flag.map_or(core::ptr::null(), core::ptr::from_ref)) }
    let r = run();
    // SAFETY: clear the borrowed pointer before releasing the guard.
    unsafe { ft_watch(core::ptr::null()) }

    BUSY.store(false, Ordering::Release);
    match r {
        -2 => Err(Error::Stopped),
        1 => Ok(()),
        -1 => Err(Error::TooBig),
        _ => Err(BAD),
    }
}

pub(super) fn frame(
    next: &mut u32,
    data: &[u8],
    [w, h]: [usize; 2],
    canvas: &mut [u8],
    room: usize,
) -> Res<(u32, u32)> {
    canvas.fill(255);
    #[cfg(feature = "avif")]
    if data.get(4..8) == Some(b"ftyp") {
        let (sample, ms, after) = avif::sample(data, *next)?;
        let args = [w as u32, h as u32, 0, 0, w as u32, h as u32, w as u32, 1, 0, 256, 2];
        guarded(None, || {
            // SAFETY: Sequence checked the full canvas size and the sample is a slice of the file.
            unsafe { ft_av1(sample.as_ptr(), sample.len(), room, canvas.as_mut_ptr(), args.as_ptr()) }
        })?;
        *next = after;
        for p in canvas.as_chunks_mut::<4>().0 {
            p.swap(0, 2)
        }
        return Ok((ms, 0));
    }
    #[cfg(feature = "jxl")]
    {
        let args = [w as u32, h as u32, 0, *next, 1];
        let mut info = [0, 0, 1, 13, 0, 0, 0];
        let mut b = Budget(room);
        let mut profile = b.array(65536, 0u8)?;
        guarded(None, || {
            // SAFETY: as for a still. Only the cursor and timing fields differ.
            unsafe {
                ft_jxl(
                    data.as_ptr(),
                    data.len(),
                    b.0,
                    canvas.as_mut_ptr(),
                    args.as_ptr(),
                    info.as_mut_ptr(),
                    profile.as_mut_ptr(),
                )
            }
        })?;
        let map = jxl::profile(&info, &profile);
        for p in canvas.as_chunks_mut::<4>().0 {
            if let Some(m) = &map {
                let [r, g, b] = m.rgb([p[0], p[1], p[2]]);
                p[..3].copy_from_slice(&[b, g, r]);
            } else {
                p.swap(0, 2)
            }
        }
        *next = info[4];
        Ok((info[5], info[6]))
    }
    #[cfg(not(feature = "jxl"))]
    Err(BAD)
}
