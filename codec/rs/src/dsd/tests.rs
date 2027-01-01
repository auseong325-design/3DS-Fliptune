// SPDX-License-Identifier: GPL-3.0-only
use super::*;

/// A tone as one bit, second order
fn tone(n: usize, hz: f64, height: f64) -> Vec<u8> {
    let (mut a, mut b, mut last) = (0.0, 0.0, 0.0);
    let mut bit = |i: usize| {
        a += height * (i as f64 * hz * core::f64::consts::TAU / 2_822_400.0).sin() - last;
        b += a - last;
        last = if b >= 0.0 { 1.0 } else { -1.0 };
        b >= 0.0
    };
    (0..n).map(|i| (0..8).fold(0, |x, k| x << 1 | bit(8 * i + k) as u8)).collect()
}
fn stream(codec: Codec, rate: u32, channels: u8) -> Stream {
    Stream {
        codec,
        rate,
        channels,
        bits: 1,
        extra: vec![],
        start: 0,
        frames: None,
        guess: 0,
        packet_frames: 4096,
        packet_bytes: 4096 * channels as u32,
        pcm: None,
        whole: None,
    }
}
fn play(s: &Stream, packets: &[Vec<u8>]) -> Vec<[i32; 2]> {
    let mut d = decoder(s).unwrap();
    let mut out = vec![[0; 2]; 4096];
    let mut all = vec![];
    for p in packets {
        let n = d.decode(p, &mut out).unwrap();
        all.extend_from_slice(&out[..n]);
    }
    while let Ok(n @ 1..) = d.end(&mut out) {
        all.extend_from_slice(&out[..n]);
    }
    all
}
/// Both filters as one, in double precision
fn slowly(bits: &[u8], by: usize) -> Vec<f64> {
    let whole = |h: &[i32], k: f64| -> Vec<f64> { h.iter().chain(h.iter().rev()).map(|x| *x as f64 * k).collect() };
    let first = whole(first_half(by), (0.5f64).powi(29));
    let mut half = [0.0; 23];
    half[11] = 0.5;
    for (k, h) in HALF.iter().enumerate() {
        half[2 * k] = *h as f64 * (0.5f64).powi(32);
        half[22 - 2 * k] = half[2 * k];
    }
    let mut both = vec![0.0; 22 * 16 * by + first.len()];
    for (i, h) in half.iter().enumerate() {
        for (j, f) in first.iter().enumerate() {
            both[16 * by * i + j] += h * f;
        }
    }
    let bit = |i: isize| {
        let b = if i < 0 { QUIET } else { *bits.get(i as usize / 8).unwrap_or(&QUIET) };
        if b >> (7 - i.rem_euclid(8)) & 1 == 1 {
            1.0
        } else {
            -1.0
        }
    };
    let frame = 32 * by as isize;
    let count = bits.len() as isize * 8 / frame + DSD_DELAY as isize;
    (0..count).map(|n| both.iter().enumerate().map(|(t, h)| h * bit((n + 1) * frame - 1 - t as isize)).sum()).collect()
}
#[test]
fn as_slowly() {
    let bits = tone(8192, 1000.0, 0.5);
    for (rate, by) in [(352_800, 1), (705_600, 2), (1_411_200, 4), (2_822_400, 8)] {
        let s = stream(Codec::DsdMsbf, rate, 1);
        let x = play(&s, &bits.chunks(4096).map(<[u8]>::to_vec).collect::<Vec<_>>());
        let want = slowly(&bits, by);
        assert_eq!(x.len(), want.len());
        for (a, b) in x.iter().zip(&want) {
            assert!((a[0] as f64 / 2f64.powi(31) - b).abs() < 2e-7 && a[0] == a[1], "{a:?} {b}");
        }
    }
}
#[test]
fn a_tone_keeps_its_height_and_place() {
    let bits = tone(1 << 16, 1000.0, 0.5);
    let x = play(&stream(Codec::DsdMsbf, 352_800, 1), &bits.chunks(4096).map(<[u8]>::to_vec).collect::<Vec<_>>());
    let x = &x[DSD_DELAY as usize..];
    assert_eq!(x.len(), (1 << 16) / 4);
    let (mut re, mut im) = (0.0, 0.0);
    let whole = 882 * 18; // turns of the tone
    for (i, f) in x[88..88 + whole].iter().enumerate() {
        let w = (i + 88) as f64 * 1000.0 * core::f64::consts::TAU / 88_200.0;
        re += f[0] as f64 / 2f64.powi(31) * w.sin();
        im += f[0] as f64 / 2f64.powi(31) * w.cos();
    }
    let (re, im) = (re * 2.0 / whole as f64, im * 2.0 / whole as f64);
    assert!((re - 0.5).abs() < 0.001 && im.abs() < 0.001, "{re} {im}");
}
#[test]
fn every_order_of_the_bytes_is_the_same_sound() {
    let (l, r) = (tone(6000, 440.0, 0.4), tone(6000, 5000.0, 0.3));
    let turned = |x: &[u8]| x.iter().map(|b| b.reverse_bits()).collect::<Vec<_>>();
    let mixed: Vec<Vec<u8>> =
        l.chunks(700).zip(r.chunks(700)).map(|(l, r)| l.iter().zip(r).flat_map(|(l, r)| [*l, *r]).collect()).collect();
    let planes = |l: &[u8], r: &[u8], n| l.chunks(n).zip(r.chunks(n)).map(|(l, r)| [l, r].concat()).collect::<Vec<_>>();
    let a = play(&stream(Codec::DsdMsbf, 352_800, 2), &mixed);
    // packets that do not end with a frame
    let b = play(&stream(Codec::DsdMsbfPlanar, 352_800, 2), &planes(&l, &r, 333));
    let c = play(&stream(Codec::DsdLsbfPlanar, 352_800, 2), &planes(&turned(&l), &turned(&r), 4096));
    assert_eq!((a.len(), a == b), (1500 + 6, true));
    assert!(a == c);
}
#[test]
fn silence_and_nonsense() {
    let s = stream(Codec::DsdMsbf, 705_600, 6);
    let most = play(&s, &[vec![QUIET; 6 * 4096]]).iter().flatten().map(|x| x.abs()).max();
    assert!(most < Some(1 << 16), "{most:?}");
    for b in [0, 255] {
        let x = play(&s, &[vec![b; 6 * 4096]]);
        assert!(x[100][0].unsigned_abs() > 0x7fff_0000);
    }
    let mut d = decoder(&s).unwrap();
    assert_eq!(d.decode(&[0; 7], &mut [[0; 2]; 8]), Err(Error::Short));
    assert_eq!(d.decode(&[0; 6 * 80], &mut [[0; 2]; 8]), Err(Error::Short));
    assert!(decoder(&stream(Codec::DsdMsbf, 384_000, 2)).is_err());
}

/// Straight signed FIR, independent of the table layout, carry updates and byte order of the decoder.
fn exact(bits: &[u8], by: usize) -> Vec<i32> {
    let h = first_half(by);
    let count = bits.len() / (4 * by) + DSD_DELAY as usize;
    let mut padded = vec![QUIET; 10 * by];
    padded.extend_from_slice(bits);
    padded.resize(10 * by + count * 4 * by, QUIET);
    let mut mid = vec![0i32; KEPT];
    for block in padded.windows(12 * by).step_by(2 * by) {
        let mut sum = 0i64;
        for (i, &tap) in h.iter().chain(h.iter().rev()).enumerate() {
            let sign = if block[i / 8] >> (7 - i % 8) & 1 == 0 { -1 } else { 1 };
            sum += sign * i64::from(tap);
        }
        mid.push(i32::try_from(sum).unwrap());
    }
    mid.windows(23)
        .step_by(2)
        .map(|x| {
            let mut pcm = i64::from(x[11]) >> 1;
            for (i, &h) in HALF.iter().enumerate() {
                pcm += (i64::from(x[i * 2] + x[22 - 2 * i]) * i64::from(h)) >> 32;
            }
            (pcm.clamp(-1 << 29, (1 << 29) - 1) << 2) as i32
        })
        .collect()
}

#[test]
fn integer_fir_across_packet_boundaries() {
    let mut x = 0x6375_8931u32;
    let mut noise = || {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        x as u8
    };
    for by in [1, 2, 4, 8] {
        let rate = 352_800 * by as u32;
        let n = 4 * by * (2 * FRAMES + 3) - 1;
        let a: Vec<_> = (0..n).map(|_| noise()).collect();
        let b: Vec<_> = (0..n).map(|_| noise()).collect();
        let left = exact(&a, by);
        let right = exact(&b, by);
        let stereo: Vec<_> = left.iter().zip(&right).map(|(&l, &r)| [l, r]).collect();
        for codec in [Codec::DsdMsbf, Codec::DsdMsbfPlanar, Codec::DsdLsbfPlanar] {
            let s = stream(codec, rate, 2);
            let mut decoder = decoder(&s).unwrap();
            let mut out = vec![[0; 2]; stereo.len()];
            for split in [false, true] {
                decoder.flush();
                assert_eq!(decoder.end(&mut out).unwrap(), 0);
                let (mut at, mut got) = (0, 0);
                for len in [1, 2, 13, 31, 32, 63, 64, 127, 128, 257, n] {
                    let end = if split { (at + len).min(n) } else { n };
                    let (l, r) = (&a[at..end], &b[at..end]);
                    let packet: Vec<u8> = match codec {
                        Codec::DsdMsbf => l.iter().zip(r).flat_map(|(&l, &r)| [l, r]).collect(),
                        Codec::DsdMsbfPlanar => [l, r].concat(),
                        _ => l.iter().chain(r).map(|x| x.reverse_bits()).collect(),
                    };
                    if end / (by * 4) > at / (by * 4) {
                        assert_eq!(decoder.decode(&packet, &mut []), Err(Error::Short));
                    }
                    got += decoder.decode(&packet, &mut out[got..]).unwrap();
                    at = end;
                    if at == n {
                        break;
                    }
                }
                assert_eq!(got, n / (4 * by));
                assert_eq!(decoder.end(&mut []).unwrap(), 0);
                while got < out.len() {
                    assert_eq!(decoder.end(&mut out[got..got + 1]).unwrap(), 1);
                    got += 1;
                }
                assert_eq!(decoder.end(&mut out).unwrap(), 0);
                assert_eq!(out, stereo);
            }
        }
    }
}

#[test]
fn table_and_complement_cover_all_bytes() {
    for by in [1, 2, 4, 8] {
        let h = first_half(by);
        let bound = 2 * h.iter().map(|&v| i64::from(v).abs()).sum::<i64>();
        assert!(2 * bound <= i64::from(i32::MAX)); // Two samples are added before the half-band multiply.
        let taps: Vec<_> = h.iter().chain(h.iter().rev()).copied().collect();
        for lsb_first in [false, true] {
            let tables = prepare(by, lsb_first).unwrap();
            assert_eq!(tables.len() * core::mem::size_of::<Contributions>(), by * 3072);
            for (k, row) in tables.as_chunks::<ROWS>().0.iter().enumerate() {
                for x in 0..=255u8 {
                    let byte = if lsb_first { x.reverse_bits() } else { x };
                    for (p, sum) in lookup(row, x).into_iter().enumerate() {
                        let at = ((5 - p) * 2 * by + k) * 8;
                        let mut expected = 0;
                        for bit in 0..8 {
                            let tap = taps[at + bit];
                            expected += if byte >> (7 - bit) & 1 == 0 { -tap } else { tap };
                        }
                        assert_eq!(sum, expected);
                    }
                }
            }
        }
    }
}
