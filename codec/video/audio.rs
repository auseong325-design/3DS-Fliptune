// SPDX-License-Identifier: MIT
//! Plays the sound of films that hold one steady tone, without a loudspeaker: the frames come from `Sound`, as in the player,
//! through the real decoders. What is missing, doubled or cut in the wrong place breaks the tone.
use ft_engine::Decoders;
use ft_video::Sound;
/// How much of these samples is no tone of 440 Hz: 0 nothing, 1 all
fn noise(b: &[f64], rate: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * 440.0 / rate;
    let mut m = [0.0; 5];
    for (i, &x) in b.iter().enumerate() {
        let (s, c) = (w * i as f64).sin_cos();
        for (m, v) in m.iter_mut().zip([s * s, s * c, c * c, s * x, c * x]) {
            *m += v
        }
    }
    let det = m[0] * m[2] - m[1] * m[1];
    let (a, d) = ((m[3] * m[2] - m[4] * m[1]) / det, (m[4] * m[0] - m[3] * m[1]) / det);
    let all: f64 = b.iter().map(|x| x * x).sum();
    (1.0 - (a * m[3] + d * m[4]) / all.max(1e-9)).max(0.0)
}
fn play(name: &str, from: u64) -> (f64, f64, f64, usize) {
    let data: &'static [u8] = std::fs::read(name).unwrap().leak();
    let mut s = Sound::open(Box::new(data), name, 0).unwrap();
    let stream = s.stream().clone();
    let mut d = ft_codec::Libs.make(&stream).unwrap();
    let mut pcm = vec![[0i32; 2]; stream.packet_frames as usize];
    let mut buf = vec![0; stream.packet_bytes as usize];
    let first = s.seek(from * stream.rate as u64).unwrap();
    let (mut all, mut bad, mut drift) = (Vec::new(), 0, 0.0f64);
    while let Some(p) = s.next(&mut buf).unwrap() {
        let at = p.at as f64 / stream.rate as f64;
        match d.decode(&buf[..p.len], &mut pcm) {
            Ok(n) => {
                drift = drift.max((at - first as f64 / stream.rate as f64 - all.len() as f64 / d.rate() as f64).abs());
                all.extend(pcm[..n].iter().map(|p| p[0] as f64 / 2147483648.0));
            }
            Err(_) => bad += 1,
        }
    }
    let rate = d.rate() as f64;
    // the first tenth of a second wakes the decoder up
    let (skip, end) = ((rate / 10.0) as usize, all.len().saturating_sub((rate / 10.0) as usize));
    let worst = all[skip..end].chunks(2048).filter(|b| b.len() > 500).map(|b| noise(b, rate)).fold(0.0, f64::max);
    (all.len() as f64 / rate, worst, drift, bad)
}
/// The sound of any film as values of 32 bits, left and right, for `samples.py sound`
fn raw(name: &str) {
    use std::io::Write;
    let data: &'static [u8] = std::fs::read(name).unwrap().leak();
    let mut s = Sound::open(Box::new(data), name, 0).unwrap_or_else(|e| panic!("{e:?}"));
    let stream = s.stream().clone();
    let mut d = ft_codec::Libs.make(&stream).unwrap_or_else(|e| panic!("{:?} {e:?}", stream.codec));
    let mut pcm = vec![[0i32; 2]; stream.packet_frames as usize];
    let mut buf = vec![0; stream.packet_bytes as usize];
    let (mut out, mut bad, mut far, mut all) = (std::io::stdout().lock(), 0, 0.0f64, 0);
    while let Some(p) = s.next(&mut buf).unwrap() {
        far = far.max((p.at as f64 / stream.rate as f64 - all as f64 / d.rate() as f64).abs());
        let mut some = d.decode(&buf[..p.len], &mut pcm);
        while let Ok(n @ 1..) = some {
            all += n;
            pcm[..n].iter().flatten().for_each(|v| out.write_all(&v.to_le_bytes()).unwrap());
            some = d.more(&mut pcm);
        }
        bad += some.is_err() as u32;
    }
    eprintln!("{:?} {} {} {bad} {far:.3}", stream.codec, d.rate(), stream.channels);
}
fn main() {
    if let (Some("raw"), Some(name)) = (std::env::args().nth(1).as_deref(), std::env::args().nth(2)) {
        return raw(&name);
    }
    for name in std::env::args().skip(1) {
        for from in [0, 2] {
            let (seconds, worst, drift, bad) = play(&name, from);
            println!("{name} from {from}: {seconds:.2} s, noise {worst:.5}, drift {drift:.3}, errors {bad}");
            assert!((3.9 - from as f64..4.4).contains(&seconds) && worst < 0.02 && drift < 0.2 && bad <= from as usize);
        }
    }
}
