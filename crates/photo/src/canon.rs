// SPDX-License-Identifier: MIT
//! Canon CR3. Follow the preview UUID even when it follows a several-gigabyte mdat.
use super::*;
use crate::raw::Found;

pub(super) fn preview(src: &mut dyn Source, found: &mut Found) -> Res<()> {
    const PREVIEW: [u8; 16] =
        [0xea, 0xf4, 0x2b, 0x5e, 0x1c, 0x98, 0x4b, 0x88, 0xb9, 0xfb, 0xb7, 0xdc, 0x40, 0x6e, 0x4d, 0x16];
    let mut at = 0u64;
    for _ in 0..128 {
        let left = src.len() - at;
        if left < 8 {
            break;
        }
        let mut h = [0; 16];
        src.read_full(at, &mut h[..8])?;
        let (n, skip) = match u32::from_be_bytes(h[..4].try_into().map_err(|_| BAD)?) {
            0 => (left, 8),
            1 => {
                src.read_full(at + 8, &mut h[8..])?;
                (u64::from_be_bytes(h[8..].try_into().map_err(|_| BAD)?), 16)
            }
            n => (n as u64, 8),
        };
        if n < skip || n > left {
            return Err(BAD);
        }
        if &h[4..8] == b"uuid" && n >= skip + 48 {
            let mut p = [0; 48];
            src.read_full(at + skip, &mut p)?;
            if p[..16] == PREVIEW && &p[28..32] == b"PRVW" {
                let len = u32::from_be_bytes(p[44..].try_into().map_err(|_| BAD)?) as u64;
                if len <= n - skip - 48 {
                    found.offer(src, at + skip + 48, len)
                }
            }
        }
        at += n;
    }
    Ok(())
}
