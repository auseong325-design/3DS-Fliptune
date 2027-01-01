// SPDX-License-Identifier: GPL-3.0-only
//! Workspace owned by the decoder. The native side retains no pointers to packets or output.
use super::*;
use alloc::vec::Vec;
use core::ffi::{c_int, c_void};
use ft_base::room::zeros;

unsafe extern "C" {
    fn ft_lc3_size(hr: c_int, us: c_int, rate: c_int, ch: c_int) -> usize;
    fn ft_lc3_init(mem: *mut c_void, len: usize, hr: c_int, us: c_int, rate: c_int, ch: c_int) -> c_int;
    fn ft_lc3_decode(mem: *mut c_void, data: *const u8, len: usize, out: *mut i32, frames: usize) -> c_int;
    fn ft_wvc_decode(
        mem: *mut c_void,
        cap: usize,
        data: *const u8,
        len: usize,
        ch: c_int,
        out: *mut i32,
        frames: usize,
    ) -> c_int;
}

struct Lc3 {
    state: Vec<u64>,
    rate: u32,
    us: c_int,
    high: c_int,
    channels: c_int,
    frames: c_int,
    ok: bool,
}
pub(super) fn lc3(s: &Stream) -> Res<Box<dyn Decoder>> {
    let &[hr @ 0..=1, ticks @ 1..=4] = s.extra.as_slice() else {
        return Err(Error::Bad("LC3 setup"));
    };
    let (high, us, rate, channels) = (hr as c_int, ticks as c_int * 2500, s.rate as c_int, s.channels as c_int);
    // Conversion and mode checks are repeated by the library before touching memory.
    let n = unsafe { ft_lc3_size(high, us, rate, channels) };
    if !(1..=256 * 1024).contains(&n) {
        return Err(Error::Unsupported("LC3 parameters"));
    }
    let mut d = Lc3 {
        state: zeros(n.div_ceil(8))?,
        rate: s.rate,
        us,
        high,
        channels,
        frames: s.packet_frames as c_int,
        ok: false,
    };
    d.flush();
    if !d.ok {
        return Err(Error::Bad("LC3 decoder"));
    }
    Ok(Box::new(d))
}
impl Decoder for Lc3 {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn flush(&mut self) {
        // All subobjects point inside the stable, aligned allocation.
        let frames = unsafe {
            ft_lc3_init(
                self.state.as_mut_ptr().cast(),
                self.state.len() * 8,
                self.high,
                self.us,
                self.rate as c_int,
                self.channels,
            )
        };
        self.ok = frames > 0 && frames == self.frames;
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        if !self.ok || out.len() < self.frames as usize {
            return Err(Error::Short);
        }
        // Sizes include all channels. The bridge checks capacity before writing.
        let n = unsafe {
            ft_lc3_decode(
                self.state.as_mut_ptr().cast(),
                packet.as_ptr(),
                packet.len(),
                out.as_mut_ptr().cast(),
                out.len(),
            )
        };
        if n != self.frames {
            self.flush();
            return Err(Error::Bad("LC3 frame"));
        }
        Ok(n as usize)
    }
}

struct Correction {
    scratch: Vec<u64>,
    channels: c_int,
    rate: u32,
}
pub(super) fn corrected(s: &Stream) -> Res<Box<dyn Decoder>> {
    if !(1..=2).contains(&s.channels) || s.packet_bytes > 2 << 20 {
        return Err(Error::Bad("WVC layout"));
    }
    let bytes = s.packet_bytes as usize + 96 * 1024;
    Ok(Box::new(Correction { scratch: zeros(bytes.div_ceil(8))?, channels: s.channels as c_int, rate: s.rate }))
}
impl Decoder for Correction {
    fn rate(&self) -> u32 {
        self.rate
    }
    fn flush(&mut self) {}
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        // The only native allocator is a transient arena reset per block under the shared decoder lock.
        let n = native::serial(|| unsafe {
            ft_wvc_decode(
                self.scratch.as_mut_ptr().cast(),
                self.scratch.len() * 8,
                packet.as_ptr(),
                packet.len(),
                self.channels,
                out.as_mut_ptr().cast(),
                out.len(),
            )
        });
        match n {
            -2 => Err(Error::NoMemory),
            ..=0 => Err(Error::Bad("WavPack correction")),
            _ => Ok(n as usize),
        }
    }
}
