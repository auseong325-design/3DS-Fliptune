// SPDX-License-Identifier: MIT
//! 8x8 tiles in Z order, first row at the top.
use crate::Picture;
use alloc::vec::Vec;
use ft_base::{room, Res};

/// `size` by `size` points as RGB565 with ordered dither and repeated edge pixels.
pub fn rgb565(p: &Picture, size: usize) -> Res<Vec<u8>> {
    let mut out = room::zeros(2 * size * size)?;
    pack(p, size, &mut out, true);
    Ok(out)
}
fn pack(p: &Picture, size: usize, out: &mut [u8], dither: bool) {
    let (w, h) = (p.w as usize, p.h as usize);
    if w == 0 || h == 0 || p.rgb.len() / 3 < w * h || size < 8 || !size.is_power_of_two() || out.len() / size / 2 < size
    {
        return;
    }
    const B: [u16; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    for y in 0..size {
        let sy = y.min(h - 1);
        for x in 0..size {
            let sx = x.min(w - 1);
            let a = 3 * (sy * w + sx);
            let t = B[(sy & 3) * 4 + (sx & 3)] * 16 + 8;
            let q = |i: usize, bits: u32| -> u16 {
                let v = p.rgb[a + i] as u16;
                if dither {
                    (v * ((1u16 << bits) - 1u16) + t) / 255
                } else {
                    v >> (8 - bits)
                }
            };
            let (c, at) = (q(0usize, 5) << 11 | q(1, 6) << 5 | q(2, 5), 2 * morton(x, y, size));
            out[at..at + 2].copy_from_slice(&c.to_le_bytes());
        }
    }
}
pub const fn morton(x: usize, y: usize, width: usize) -> usize {
    let (a, b) = (x & 7, y & 7);
    let z = (a & 1) | (b & 1) << 1 | (a & 2) << 1 | (b & 2) << 2 | (a & 4) << 2 | (b & 4) << 3;
    (y >> 3) * width * 8 + (x >> 3) * 64 + z
}
#[test]
fn raw() {
    let p = Picture { w: 16, h: 16, rgb: include_bytes!("../tests/data/tile.rgb").to_vec() };
    let mut out = [0; 512];
    pack(&p, 16, &mut out, false);
    assert_eq!(out, include_bytes!("../tests/data/tile.bin")[4..]);
}
