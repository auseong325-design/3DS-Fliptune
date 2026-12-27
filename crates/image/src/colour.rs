// SPDX-License-Identifier: MIT
//! Matrix/TRC profiles (D50 PCS) and common video primaries. Tables live only for the decode.
use super::*;
use libm::{expf, powf};
type Matrix = [[f32; 3]; 3];
const UNIT: Matrix = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
const XYZ: Matrix =
    [[3.133856, -1.616867, -0.490615], [-0.978769, 1.916142, 0.033454], [0.071945, -0.228991, 1.405243]];
const P3: Matrix = [[1.22494, -0.22494, 0.], [-0.042057, 1.042057, 0.], [-0.019638, -0.078636, 1.098274]];
const BT2020: Matrix = [[1.660491, -0.587641, -0.07285], [-0.12455, 1.1329, -0.00835], [-0.018151, -0.100579, 1.11873]];

fn u32_at(b: &[u8], n: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(n..n + 4)?.try_into().ok()?))
}
fn fixed(b: &[u8], n: usize) -> Option<f32> {
    Some(u32_at(b, n)? as i32 as f32 / 65536.)
}
fn tag<'a>(b: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    for n in 0..u32_at(b, 128)?.min(128) as usize {
        let p = b.get(132 + n * 12..)?;
        if p.starts_with(name) {
            return b.get(u32_at(p, 4)? as usize..)?.get(..u32_at(p, 8)? as usize);
        }
    }
    None
}
fn curve(p: &[u8], x: f32) -> Option<f32> {
    if p.starts_with(b"curv") {
        let n = u32_at(p, 8)? as usize;
        if n == 0 {
            return Some(x);
        }
        let a = p.get(12..)?.get(..n.checked_mul(2)?)?;
        let y = |i: usize| u16::from_be_bytes([a[i * 2], a[i * 2 + 1]]) as f32;
        if n == 1 {
            return Some(powf(x, y(0) / 256.));
        }
        let t = (n - 1) as f32 * x;
        let j = (t as usize).min(n - 1);
        return Some((y(j) + (t - j as f32) * (y((j + 1).min(n - 1)) - y(j))) / 65535.);
    }
    if !p.starts_with(b"para") {
        return None;
    }
    let k = u32_at(p, 8)? >> 16;
    let g = fixed(p, 12)?;
    if k == 0 {
        return Some(powf(x, g));
    }
    if k > 4 {
        return None;
    }
    let (a, b) = (fixed(p, 16)?, fixed(p, 20)?);
    if a <= 0. {
        return None;
    }
    let c = if k > 1 { fixed(p, 24)? } else { 0. };
    let d = if k > 2 { fixed(p, 28)? } else { -b / a };
    let (e, f) = if k == 4 {
        (fixed(p, 32)?, fixed(p, 36)?)
    } else if k == 2 {
        (c, c)
    } else {
        (0., 0.)
    };
    Some(if x >= d {
        powf((a * x + b).max(0.), g) + e
    } else if k >= 3 {
        c * x + f
    } else {
        f
    })
}
fn transfer(x: f32, t: u32) -> f32 {
    match t {
        1 | 6 | 14 | 15 => {
            if x < 0.081 {
                x / 4.5
            } else {
                powf((x + 0.099) / 1.099, 1. / 0.45)
            }
        }
        4 => powf(x, 2.2),
        8 => x,
        16 => {
            let p = powf(x, 32. / 2523.);
            powf((p - 0.8359375).max(0.) / (18.851563 - 18.6875 * p), 16384. / 2610.) * 100.
        }
        18 => (if x <= 0.5 { x * x / 3. } else { (expf((x - 0.5599107) / 0.17883277) + 0.28466892) / 12. }) * 10.,
        _ => {
            if x <= 0.04045 {
                x / 12.92
            } else {
                powf((x + 0.055) / 1.055, 2.4)
            }
        }
    }
}
pub(crate) struct Map {
    channels: Vec<[i32; 3]>,
    encode: Vec<u8>,
}
impl Map {
    fn make(m: Matrix, decode: impl Fn(usize, f32) -> Option<f32>) -> Option<Self> {
        let mut b = Budget(16384);
        let mut channels = b.array(768, [0; 3]).ok()?;
        for c in 0..3 {
            for j in 0..256 {
                let x = decode(c, j as f32 / 255.)?.clamp(0., 1.);
                if !x.is_finite() {
                    return None;
                }
                channels[c * 256 + j] = m.map(|row| (row[c].clamp(-8., 8.) * x * 65536.) as i32);
            }
        }
        let mut encode = b.array(4097, 0).ok()?;
        for (i, v) in encode.iter_mut().enumerate() {
            let x = i as f32 / 4096.;
            let y = if x <= 0.0031308 { 12.92 * x } else { 1.055 * powf(x, 1. / 2.4) - 0.055 };
            *v = (255. * y + 0.5) as u8;
        }
        Some(Self { channels, encode })
    }
    #[cfg(feature = "jxl")]
    pub fn adobe() -> Option<Self> {
        Self::make([[1.3983, -0.3983, 0.], [0., 1., 0.], [0., -0.04294, 1.04294]], |_, x| Some(powf(x, 2.1992188)))
    }
    pub fn cicp(p: u32, t: u32) -> Option<Self> {
        let matrix = match p {
            9 => BT2020,
            12 => P3,
            _ if matches!(t, 2 | 13) => return None,
            _ => UNIT,
        };
        Self::make(matrix, |_, x| {
            let y = transfer(x, t);
            Some(if matches!(t, 16 | 18) { y / (1. + y) } else { y })
        })
    }
    pub fn icc(b: &[u8]) -> Option<Self> {
        if b.get(36..40)? != b"acsp" {
            return None;
        }
        if b.get(16..20)? == b"GRAY" {
            let k = tag(b, b"kTRC")?;
            return Self::make(UNIT, |_, x| curve(k, x));
        }
        if b.get(16..20)? != b"RGB " || b.get(20..24)? != b"XYZ " {
            return None;
        }
        let mut matrix = UNIT;
        for (j, name) in [b"rXYZ", b"gXYZ", b"bXYZ"].iter().enumerate() {
            let p = tag(b, *name)?;
            if !p.starts_with(b"XYZ ") {
                return None;
            }
            let (x, y, z) = (fixed(p, 8)?, fixed(p, 12)?, fixed(p, 16)?);
            for (row, [a, b, c]) in matrix.iter_mut().zip(XYZ) {
                row[j] = a * x + b * y + c * z;
            }
        }
        let curves = [tag(b, b"rTRC")?, tag(b, b"gTRC")?, tag(b, b"bTRC")?];
        Self::make(matrix, |c, x| curve(curves[c], x))
    }
    pub fn rgb(&self, [r, g, b]: Rgb) -> Rgb {
        let a = self.channels[r as usize];
        let d = self.channels[256 + g as usize];
        let e = self.channels[512 + b as usize];
        core::array::from_fn(|k| self.encode[((a[k] + d[k] + e[k] + 8) >> 4).clamp(0, 4096) as usize])
    }
}
pub(crate) fn over(map: Option<&Map>, rgb: Rgb, a: u8, bg: Rgb) -> Rgb {
    let p = map.map_or(rgb, |m| m.rgb(rgb));
    if a == 255 {
        return p;
    }
    core::array::from_fn(|i| ((p[i] as u16 * a as u16 + bg[i] as u16 * (255 - a as u16) + 127) / 255) as u8)
}

pub(super) fn webp(src: &mut dyn Source, room: usize) -> Res<Option<Map>> {
    let mut at = 12;
    for _ in 0..16 {
        let mut h = [0; 8];
        if at + 8 > src.len() {
            break;
        }
        src.read_full(at, &mut h)?;
        let len = u32::from_le_bytes(h[4..].try_into().map_err(|_| BAD)?) as usize;
        if &h[..4] == b"ICCP" && len <= 131072 && room >= len + 16384 {
            let mut icc = Budget(room).array(len, 0)?;
            for (i, a) in icc.chunks_mut(BUFFER).enumerate() {
                src.read_full(at + 8 + (i * BUFFER) as u64, a)?
            }
            return Ok(Map::icc(&icc));
        }
        if &h[..4] != b"VP8X" {
            break;
        }
        at += 8 + len as u64 + (len & 1) as u64;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn p3_and_hdr() {
        let p3 = Map::cicp(12, 13).unwrap();
        assert_eq!(p3.rgb([128; 3]), [128; 3]);
        let c = p3.rgb([180, 100, 50]);
        assert!(c[0] > 190 && c[1] < 99 && c[2] < 40);
        for t in [16, 18] {
            let m = Map::cicp(9, t).unwrap();
            let mut last = 0;
            for a in 0..=255 {
                let next = m.rgb([a; 3])[0];
                assert!(next >= last);
                last = next;
            }
            assert!(last > 240);
        }
        assert_eq!(over(None, [255, 0, 0], 128, [5, 9, 15]), [130, 4, 7]);
    }
    #[test]
    fn gray_and_short_tables() {
        let mut b = [0; 158];
        b[16..20].copy_from_slice(b"GRAY");
        b[36..40].copy_from_slice(b"acsp");
        b[131] = 1;
        b[132..136].copy_from_slice(b"kTRC");
        b[139] = 144;
        b[143] = 14;
        b[144..148].copy_from_slice(b"curv");
        b[155] = 1;
        b[156] = 1;
        let map = Map::icc(&b).unwrap();
        assert_eq!(map.rgb([128; 3]), [188; 3]);
        for i in 0..158 {
            assert!(Map::icc(&b[..i]).is_none())
        }
        b[152..156].fill(255);
        assert!(Map::icc(&b).is_none())
    }
}
