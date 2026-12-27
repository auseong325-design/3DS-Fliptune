// SPDX-License-Identifier: MIT
//! Sound that is not packed at all.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    /// 8 bit files count from 0 to 255
    Unsigned,
    Float,
    ALaw,
    MuLaw,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub kind: Kind,
    /// Bytes of one value: 1, 2, 3, 4 or 8
    pub bytes: u8,
    pub big_endian: bool,
    pub channels: u8,
}

/// Frames of `data` into pairs of left and right, 32 bit, full scale at the top. Returns how many.
/// One channel goes to both sides; more than two are mixed down by the usual rule (see `down`).
pub fn read(f: &Format, data: &[u8], out: &mut [[i32; 2]]) -> usize {
    let ch = f.channels;
    let big = f.big_endian;
    match (f.kind, f.bytes) {
        (Kind::Int, 1) => run(data, ch, out, |[a]| i32::from_be_bytes([a, 0, 0, 0])),
        (Kind::Unsigned, 1) => run(data, ch, out, |[a]| i32::from_be_bytes([a ^ 0x80, 0, 0, 0])),
        (Kind::Int, 2) if big => run(data, ch, out, |[a, b]| i32::from_be_bytes([a, b, 0, 0])),
        (Kind::Int, 2) => run(data, ch, out, |[b, a]| i32::from_be_bytes([a, b, 0, 0])),
        (Kind::Int, 3) if big => run(data, ch, out, |[a, b, c]| i32::from_be_bytes([a, b, c, 0])),
        (Kind::Int, 3) => run(data, ch, out, |[c, b, a]| i32::from_be_bytes([a, b, c, 0])),
        (Kind::Int, 4) if big => run(data, ch, out, i32::from_be_bytes),
        (Kind::Int, 4) => run(data, ch, out, i32::from_le_bytes),
        (Kind::Float, 4) if big => run(data, ch, out, |b| single(f32::from_be_bytes(b))),
        (Kind::Float, 4) => run(data, ch, out, |b| single(f32::from_le_bytes(b))),
        (Kind::Float, 8) if big => run(data, ch, out, |b| double(f64::from_be_bytes(b))),
        (Kind::Float, 8) => run(data, ch, out, |b| double(f64::from_le_bytes(b))),
        (Kind::ALaw, 1) => run(data, ch, out, |[a]| (A_LAW[a as usize] as i32) << 16),
        (Kind::MuLaw, 1) => run(data, ch, out, |[a]| (MU_LAW[a as usize] as i32) << 16),
        _ => 0,
    }
}
/// Can `read` read it?
pub fn known(f: &Format) -> bool {
    let sizes: &[u8] = match f.kind {
        Kind::Int => &[1, 2, 3, 4],
        Kind::Float => &[4, 8],
        Kind::Unsigned | Kind::ALaw | Kind::MuLaw => &[1],
    };
    sizes.contains(&f.bytes) && (1..=8).contains(&f.channels)
}

// `as` keeps what is too loud at the top and turns nonsense into silence.
fn single(x: f32) -> i32 {
    (x * 2_147_483_648.0) as i32
}
fn double(x: f64) -> i32 {
    (x * 2_147_483_648.0) as i32
}

/// `one` turns the bytes of one value into 32 bits.
#[inline(always)]
fn run<const N: usize>(data: &[u8], channels: u8, out: &mut [[i32; 2]], one: impl Fn([u8; N]) -> i32) -> usize {
    let (values, _) = data.as_chunks::<N>();
    match channels {
        1 => {
            for (v, o) in values.iter().zip(&mut *out) {
                *o = [one(*v); 2];
            }
        }
        2 => {
            for ([l, r], o) in values.as_chunks().0.iter().zip(&mut *out) {
                *o = [one(*l), one(*r)];
            }
        }
        3..=8 => {
            let part = down(channels);
            for (frame, o) in values.chunks_exact(channels as usize).zip(&mut *out) {
                let mut sum = [0i64; 2];
                for (v, p) in frame.iter().zip(part) {
                    let v = one(*v) as i64;
                    sum[0] += v * p[0] as i64;
                    sum[1] += v * p[1] as i64;
                }
                *o = sum.map(|s| (s >> 15) as i32);
            }
        }
        _ => return 0,
    }
    (values.len() / channels as usize).min(out.len())
}

/// How much of each channel goes left and right, in 1/32768: centre and surround 3 dB below the front (ITU-R BS.775), without
/// the deep channel, and all of it lowered until nothing can clip. In the order of WAV and FLAC files:
/// left, right, centre, deep, then behind and beside. Four channels are two in front and two behind.
pub fn down(channels: u8) -> &'static [[i32; 2]] {
    const fn scaled<const N: usize>(parts: [[f64; 2]; N]) -> [[i32; 2]; N] {
        let (mut sum, mut i) = (0.0, 0);
        while i < N {
            sum += parts[i][0];
            i += 1;
        }
        let mut out = [[0; 2]; N];
        i = 0;
        while i < N {
            // cut off, so that the sum stays below one
            out[i] = [(parts[i][0] / sum * 32768.0) as i32, (parts[i][1] / sum * 32768.0) as i32];
            i += 1;
        }
        out
    }
    const H: f64 = core::f64::consts::FRAC_1_SQRT_2;
    const L: [f64; 2] = [1.0, 0.0];
    const R: [f64; 2] = [0.0, 1.0];
    const C: [f64; 2] = [H, H];
    const DEEP: [f64; 2] = [0.0, 0.0];
    const LS: [f64; 2] = [H, 0.0];
    const RS: [f64; 2] = [0.0, H];
    // one speaker behind, for both sides
    const S: [f64; 2] = [0.5, 0.5];
    static D3: [[i32; 2]; 3] = scaled([L, R, C]);
    static D4: [[i32; 2]; 4] = scaled([L, R, LS, RS]);
    static D5: [[i32; 2]; 5] = scaled([L, R, C, LS, RS]);
    static D6: [[i32; 2]; 6] = scaled([L, R, C, DEEP, LS, RS]);
    static D7: [[i32; 2]; 7] = scaled([L, R, C, DEEP, S, LS, RS]);
    static D8: [[i32; 2]; 8] = scaled([L, R, C, DEEP, LS, RS, LS, RS]);
    match channels {
        3 => &D3,
        4 => &D4,
        5 => &D5,
        6 => &D6,
        7 => &D7,
        8 => &D8,
        _ => &[],
    }
}

/// ITU-T G.711, 8 bits to 16
static A_LAW: [i16; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let x = i as i32 ^ 0x55;
        let (low, seg) = ((x & 15) << 4, x >> 4 & 7);
        let v = if seg == 0 { low + 8 } else { (low + 0x108) << (seg - 1) };
        t[i] = if x & 0x80 != 0 { v } else { -v } as i16;
        i += 1;
    }
    t
};
static MU_LAW: [i16; 256] = {
    let mut t = [0; 256];
    let mut i = 0;
    while i < 256 {
        let x = !(i as i32);
        let v = ((((x & 15) << 3) + 0x84) << (x >> 4 & 7)) - 0x84;
        t[i] = if x & 0x80 != 0 { -v } else { v } as i16;
        i += 1;
    }
    t
};

#[cfg(test)]
mod tests {
    use super::*;
    fn one(kind: Kind, big_endian: bool, data: &[u8]) -> i32 {
        let f = Format { kind, bytes: data.len() as u8, big_endian, channels: 1 };
        assert!(known(&f));
        let mut out = [[0; 2]; 2];
        assert_eq!(read(&f, data, &mut out), 1);
        assert_eq!((out[0][0], out[1]), (out[0][1], [0; 2]));
        out[0][0]
    }
    #[test]
    fn every_format() {
        use Kind::*;
        assert_eq!([one(Int, false, &[0x80]), one(Int, true, &[1])], [i32::MIN, 1 << 24]);
        assert_eq!(
            [one(Unsigned, false, &[0]), one(Unsigned, false, &[128]), one(Unsigned, false, &[255])],
            [i32::MIN, 0, 127 << 24]
        );
        assert_eq!([one(Int, false, &[0x34, 0x12]), one(Int, true, &[0x12, 0x34])], [0x1234_0000; 2]);
        assert_eq!(
            [one(Int, false, &[0x56, 0x34, 0x92]), one(Int, true, &[0x92, 0x34, 0x56])],
            [0x9234_5600u32 as i32; 2]
        );
        assert_eq!([one(Int, false, &(-5i32).to_le_bytes()), one(Int, true, &(-5i32).to_be_bytes())], [-5; 2]);
        for (x, want) in [
            (0.0, 0),
            (0.5, 1 << 30),
            (-0.25, -(1 << 29)),
            (1.0, i32::MAX),
            (-1.0, i32::MIN),
            (9e9, i32::MAX),
            (-7.0, i32::MIN),
        ] {
            assert_eq!(
                [one(Float, false, &(x as f32).to_le_bytes()), one(Float, true, &(x as f32).to_be_bytes())],
                [want; 2]
            );
            assert_eq!([one(Float, false, &f64::to_le_bytes(x)), one(Float, true, &f64::to_be_bytes(x))], [want; 2]);
        }
        assert_eq!(one(Float, false, &f32::NAN.to_le_bytes()), 0);
    }
    #[test]
    fn telephone() {
        // the ends and the middle of the tables in G.711
        assert_eq!([A_LAW[0xD5], A_LAW[0x55], A_LAW[0xAA], A_LAW[0x2A], A_LAW[0x80]], [8, -8, 32256, -32256, 5504]);
        assert_eq!([MU_LAW[0xFF], MU_LAW[0x7F], MU_LAW[0x80], MU_LAW[0x00], MU_LAW[0xF0]], [0, 0, 32124, -32124, 120]);
    }
    #[test]
    fn many_channels() {
        for ch in 3..=8u8 {
            let f = Format { kind: Kind::Int, bytes: 4, big_endian: false, channels: ch };
            let part = down(ch);
            assert_eq!(part.len(), ch as usize);
            for v in [i32::MAX, i32::MIN] {
                let data: Vec<u8> = (0..ch).flat_map(|_| v.to_le_bytes()).collect();
                let mut out = [[0; 2]];
                assert_eq!(read(&f, &data, &mut out), 1);
                // full scale everywhere stays full scale, almost
                assert!(out[0].iter().all(|x| x.abs_diff(v) < 1 << 19), "{ch} {out:?}");
            }
            assert_eq!(part.iter().map(|p| p[0]).sum::<i32>(), part.iter().map(|p| p[1]).sum::<i32>());
        }
        let d = down(6);
        assert_eq!((d[0], d[3], d[2][0], d[2][1], d[4][1]), ([13572, 0], [0, 0], 9597, 9597, 0));
        assert_eq!((d[1][1], d[5]), (13572, [0, 9597]));
    }
    #[test]
    fn as_much_as_fits() {
        let f = Format { kind: Kind::Int, bytes: 2, big_endian: false, channels: 2 };
        let mut out = [[0; 2]; 3];
        assert_eq!(read(&f, &[0; 4 * 5], &mut out), 3);
        assert_eq!(read(&f, &[0; 4 * 2 + 3], &mut out), 2);
        assert_eq!(read(&f, &[], &mut out), 0);
        let odd = Format { channels: 0, ..f };
        assert_eq!((known(&odd), read(&odd, &[0; 8], &mut out)), (false, 0));
    }
}
