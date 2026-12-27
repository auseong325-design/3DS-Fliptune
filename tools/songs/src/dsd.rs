// SPDX-License-Identifier: GPL-3.0-only
//! A DSD file made of a known sound, and the way of FFmpeg's DSD down to the rate of codec/rs.
use crate::Frame;
use std::f64::consts::TAU;

/// Two channels with some tones each. The ending of the name decides about the kind of file.
pub fn make(out: &str, rate: u32) -> Result<(), String> {
    let n = rate as usize / 8 * 3;
    let tones: [&[(f64, f64)]; 2] = [&[(441.0, 0.2), (6000.0, 0.15), (19000.0, 0.05)], &[(110.0, 0.3), (12000.0, 0.1)]];
    let bytes = tones.map(|tones| {
        let (mut a, mut b, mut last) = (0.0, 0.0, 0.0);
        let mut bit = |i: usize| {
            let t = i as f64 / rate as f64;
            // loud and soft by turns, so that no place looks like another
            let x: f64 =
                tones.iter().map(|(hz, h)| h * (t * hz * TAU).sin()).sum::<f64>() * (0.6 + 0.4 * (t * 1.7 * TAU).sin());
            a += x - last;
            b += a - last;
            last = if b >= 0.0 { 1.0 } else { -1.0 };
            (b >= 0.0) as u8
        };
        (0..n).map(|i| (0..8).fold(0, |x, k| x << 1 | bit(8 * i + k))).collect::<Vec<u8>>()
    });
    let mut f = Vec::new();
    if out.ends_with(".dsf") {
        let blocks = n.div_ceil(4096);
        let size = blocks * 4096 * 2;
        f.extend(b"DSD ");
        for v in [28, 92 + size as u64, 0] {
            f.extend(v.to_le_bytes());
        }
        f.extend(b"fmt ");
        f.extend(52u64.to_le_bytes());
        for v in [1, 0, 2, 2, rate, 1] {
            f.extend(v.to_le_bytes());
        }
        f.extend((n as u64 * 8).to_le_bytes());
        f.extend(4096u32.to_le_bytes());
        f.extend([0; 4]);
        f.extend(b"data");
        f.extend((12 + size as u64).to_le_bytes());
        for i in 0..blocks {
            for c in &bytes {
                let b = &c[i * 4096..n.min((i + 1) * 4096)];
                f.extend(b.iter().map(|b| b.reverse_bits()));
                f.resize(f.len() + 4096 - b.len(), 0);
            }
        }
    } else {
        let chunk = |k: &[u8], b: &[u8]| [k, &(b.len() as u64).to_be_bytes(), b].concat();
        let sound: Vec<u8> = bytes[0].iter().zip(&bytes[1]).flat_map(|(l, r)| [*l, *r]).collect();
        let kind = [&b"DSD "[..], b"\x0enot compressed\0"].concat();
        let prop = [
            b"SND ".to_vec(),
            chunk(b"FS  ", &rate.to_be_bytes()),
            chunk(b"CHNL", b"\0\x02SLFTSRGT"),
            chunk(b"CMPR", &kind),
        ];
        let body =
            [b"DSD ".to_vec(), chunk(b"FVER", &[1, 5, 0, 0]), chunk(b"PROP", &prop.concat()), chunk(b"DSD ", &sound)];
        f = chunk(b"FRM8", &body.concat());
    }
    std::fs::write(out, f).map_err(|e| e.to_string())
}
/// The middle of FFmpeg's filter of 96 taps lies so many of its frames before the last bit that went in.
const LATE: isize = 5;

/// FFmpeg gives a frame for every eight bits.
pub fn down(x: &[Frame], by: usize) -> Vec<Frame> {
    low(x, by, LATE)
}
/// Our frames still hold the noise above 22 kHz that the rate changer of the engine takes away.
pub fn clean(x: &[Frame]) -> Vec<Frame> {
    low(x, 1, 0)
}
/// Every `by`th frame behind a long filter that ends at 22 kHz
fn low(x: &[Frame], by: usize, late: isize) -> Vec<Frame> {
    let half = 100 * by as isize;
    let cut = 0.25 / by as f64; // 22 of 88.2 kHz
    let taps: Vec<f64> = (-half..=half)
        .map(|i| {
            let t = i as f64;
            let sinc = if i == 0 { 2.0 * cut } else { (TAU * cut * t).sin() / (TAU / 2.0 * t) };
            let w = (TAU / 4.0 * t / (half + 1) as f64).cos();
            sinc * w * w
        })
        .collect();
    let at = |i: isize, c: usize| if (0..x.len() as isize).contains(&i) { x[i as usize][c] } else { 0.0 };
    let sum = |from: isize, c| taps.iter().enumerate().map(|(j, h)| h * at(from + j as isize, c)).sum();
    (0..x.len() / by).map(|k| [0, 1].map(|c| sum((k * by) as isize + late - half, c))).collect()
}
