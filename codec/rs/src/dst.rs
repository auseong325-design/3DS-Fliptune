// SPDX-License-Identifier: GPL-3.0-only
//! DSDIFF DST packets are independently decodable. Predictors start afresh
//! per frame. Only the existing planar DSD low-pass filters span packets.
use super::*;
use alloc::vec::Vec;
use core::ffi::{c_int, c_void};
use ft_base::room::zeros;

#[cfg(test)]
mod tests;

unsafe extern "C" {
    fn ft_dst_size() -> usize;
    fn ft_dst_unpack(
        state: *mut c_void,
        frame: *const u8,
        bytes: u32,
        channels: u32,
        out: *mut u8,
        capacity: u32,
    ) -> c_int;
}

const PLANE: usize = 4704;
const MAX_PACKET: usize = 16 * 1024;
const BAD: Error = Error::Bad("DST frame");

struct Dst {
    state: Vec<u64>,
    bits: Vec<u8>,
    pcm: Box<dyn Decoder>,
    crc: bool,
}

pub(super) fn decoder(s: &Stream) -> Res<Box<dyn Decoder>> {
    let [b'D', b'S', b'T', b'1', crc @ 0..=1] = s.extra.as_slice() else {
        return Err(Error::Bad("DST setup"));
    };
    if s.codec != Codec::DsdMsbfPlanar
        || s.rate != 352_800
        || !(1..=2).contains(&s.channels)
        || s.bits != 1
        || s.packet_frames != PLANE as u32
        || s.packet_bytes > MAX_PACKET as u32 + 4
    {
        return Err(Error::Unsupported("DST parameters"));
    }
    // The native workspace owns lookup tables and a padded input copy.
    // The decoder never allocates in its audio callback or shares state.
    let n = unsafe { ft_dst_size() };
    if n == 0 || n > 288 * 1024 {
        return Err(Error::TooBig);
    }
    Ok(Box::new(Dst {
        state: zeros(n.div_ceil(8))?,
        bits: zeros(PLANE * usize::from(s.channels))?,
        pcm: dsd::decoder(s)?,
        crc: *crc != 0,
    }))
}

// DSDIFF 1.5 section 3.4.3 specifies x^32 + x^31 + x^4 + 1, no
// reflection or complements, over the *interleaved*, uncompressed bytes.
const fn table() -> [u32; 256] {
    let mut tab = [0; 256];
    let mut i = 0;
    while i < 256 {
        let mut x = (i as u32) << 24;
        let mut j = 0;
        while j < 8 {
            x = if x & 0x8000_0000 != 0 { (x << 1) ^ 0x8000_0011 } else { x << 1 };
            j += 1;
        }
        tab[i] = x;
        i += 1;
    }
    tab
}
fn checksum(bits: &[u8]) -> u32 {
    const TAB: [u32; 256] = table();
    let step = |c: u32, b: u8| (c << 8) ^ TAB[usize::from((c >> 24) as u8 ^ b)];
    if bits.len() == PLANE {
        bits.iter().copied().fold(0, step)
    } else {
        let (left, right) = bits.split_at(PLANE);
        left.iter().zip(right).fold(0, |c, (&a, &b)| step(step(c, a), b))
    }
}

impl Decoder for Dst {
    fn rate(&self) -> u32 {
        self.pcm.rate()
    }
    fn flush(&mut self) {
        self.pcm.flush();
    }
    fn end(&mut self, out: &mut [[i32; 2]]) -> Res<usize> {
        self.pcm.end(out)
    }
    fn decode(&mut self, packet: &[u8], out: &mut [[i32; 2]]) -> Res<usize> {
        let n = packet.len().checked_sub(if self.crc { 4 } else { 0 }).ok_or(Error::Short)?;
        if !(2..=MAX_PACKET).contains(&n) {
            return Err(BAD);
        }
        if out.len() < PLANE / 4 {
            return Err(Error::Short);
        }
        // One complete frame, two non-overlapping caller-owned buffers, and
        // the aligned state block sized above. No pointers survive this call.
        let result = unsafe {
            ft_dst_unpack(
                self.state.as_mut_ptr().cast(),
                packet.as_ptr(),
                n as u32,
                (self.bits.len() / PLANE) as u32,
                self.bits.as_mut_ptr(),
                self.bits.len() as u32,
            )
        };
        match result {
            -2 => return Err(Error::TooHeavy),
            0 => (),
            _ => return Err(BAD),
        }
        if self.crc && packet[n..] != checksum(&self.bits).to_be_bytes() {
            return Err(Error::Bad("DST CRC"));
        }
        self.pcm.decode(&self.bits, out)
    }
}
