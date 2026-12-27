// SPDX-License-Identifier: GPL-3.0-only
//! Plays files through the readers and the decoders and compares with what the FFmpeg of this PC makes of them: the sound,
//! the length, places jumped to, two songs at once, and the whole way through the engine.
//!
//!     ft-songs check FILE...      one line for each; two numbers of dB are the largest difference and the mean one
//!                                 (frames.txt: how long the makers of the format find it)
//!     ft-songs from WAV FILE...   the same against the recording that an encoder made them of: does the song begin and end where
//!                                 that does?
//!     ft-songs pack FILE OUT [N]  the first N packets as FPK1, for codec/test.c
//!     ft-songs wav FILE OUT       what is heard of it, as a WAV file of 32-bit floats
//!     ft-songs run FILE N         decodes the first N packets, for counting instructions under QEMU
//!     ft-songs dsd OUT RATE       a DSD file of known sound
//!     ft-songs heard CARD OUT SONG...   what tools/formats/check.py judges
mod card;
mod dsd;
mod heard;
mod reference;
mod song;

use std::sync::Arc;
use std::{env, fs, process::exit};

pub type Frame = [f64; 2];

/// How far two sounds are apart: the loudest difference and the mean one, in dB below full scale
pub fn apart(a: &[Frame], b: &[Frame]) -> (f64, f64) {
    let (mut most, mut sum) = (0f64, 0.0);
    for (x, y) in a.iter().zip(b) {
        for c in 0..2 {
            let d = (x[c] - y[c]).abs();
            most = most.max(d);
            sum += d * d;
        }
    }
    let db = |x: f64| 20.0 * x.max(1e-12).log10();
    (db(most), db((sum / (2 * a.len().min(b.len()).max(1)) as f64).sqrt()))
}
pub fn db((most, mean): (f64, f64)) -> String {
    if most < -239.0 {
        "exact".into()
    } else {
        format!("{most:.0}/{mean:.0} dB")
    }
}
/// By how many frames `a` comes later than `b`, looked for up to `far`
pub fn shift(a: &[Frame], b: &[Frame], far: usize) -> isize {
    let n = a.len().min(b.len());
    let w = 1024.min(n / 4);
    // the loudest place, or silence would fit everywhere
    let loud = |i: usize| b[i..i + w].iter().map(|f| f[0].abs() + f[1].abs()).sum::<f64>();
    let Some(at) = (0..n - w).step_by(w.max(1)).max_by(|x, y| loud(*x).total_cmp(&loud(*y))) else { return 0 };
    let fits = |s: isize| {
        let from = at as isize + s;
        if from < 0 || from as usize + w > a.len() {
            return f64::MAX;
        }
        let a = &a[from as usize..];
        (0..w).map(|i| (a[i][0] - b[at + i][0]).abs() + (a[i][1] - b[at + i][1]).abs()).sum()
    };
    (0..=far as isize).flat_map(|s| [s, -s]).min_by(|x, y| fits(*x).total_cmp(&fits(*y))).unwrap_or(0)
}

fn check(path: &str) -> Result<(), String> {
    let data = Arc::new(fs::read(path).map_err(|e| e.to_string())?);
    let name = path.rsplit('/').next().unwrap_or(path);
    let all = song::whole(&data, name)?;
    let real = all.real();
    let (want, rate) = reference::of(path, all.dsd.then_some(all.rate))?;
    let clean = all.dsd.then(|| dsd::clean(real));
    let ours = clean.as_deref().unwrap_or(real);
    let late = shift(ours, &want, 9000);
    let (a, b) = if late < 0 { (ours, &want[-late as usize..]) } else { (&ours[late as usize..], &want[..]) };
    // What lies before and behind the bits of a DSD file is another silence for each.
    let edge = if all.dsd { 200.min(b.len() / 2) } else { 0 };
    let (a, b) = (&a[edge.min(a.len())..], &b[edge..b.len() - edge]);
    let or = |r: Result<String, String>| r.unwrap_or_else(|e| format!("FAILED {e}"));
    let own = include_str!("../frames.txt").lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(' ')?.parse().ok());
    if own.is_some_and(|n: usize| n != real.len()) {
        return Err(format!("{} frames instead of {}", real.len(), own.unwrap_or(0)));
    }
    println!(
        "{name}: {:?} {} Hz ({rate}) x{} start {} frames {} FFmpeg {:+} shift {late} {}{} | jumps {} | two {} | engine {}",
        all.codec,
        all.rate,
        all.channels,
        all.start,
        real.len(),
        want.len() as i64 - real.len() as i64,
        db(apart(a, b)),
        if all.broken > 0 { format!(" {} BROKEN", all.broken) } else { String::new() },
        or(song::jumps(&data, name, &all)),
        or(song::two(&data, name, &all)),
        or(heard::whole(&data, name, real, all.rate))
    );
    Ok(())
}
/// FFmpeg may cut a song wrongly just as we do. Whoever knows what went into the encoder sees it.
fn from(wav: &str, path: &str) -> Result<(), String> {
    let data = Arc::new(fs::read(path).map_err(|e| e.to_string())?);
    let name = path.rsplit('/').next().unwrap_or(path);
    let all = song::whole(&data, name)?;
    let ours = all.real();
    let (want, rate) = reference::of(wav, None)?;
    if rate != all.rate {
        return Err(format!("{rate} Hz went in, {} came out", all.rate));
    }
    let late = shift(ours, &want, 9000);
    let (a, b) = if late < 0 { (ours, &want[-late as usize..]) } else { (&ours[late as usize..], &want[..]) };
    let long = ours.len() as i64 - want.len() as i64;
    println!(
        "{name}: {:?} begins {late:+} long {long:+} {} | {}",
        all.codec,
        db(apart(a, b)),
        song::jumps(&data, name, &all)?
    );
    Ok(())
}
fn wav(path: &str, out: &str) -> Result<(), String> {
    let data = Arc::new(fs::read(path).map_err(|e| e.to_string())?);
    let all = song::whole(&data, path)?;
    let x: Vec<u8> = all.real().iter().flatten().flat_map(|x| (*x as f32).to_le_bytes()).collect();
    let mut f = b"RIFF".to_vec();
    let mut le = |v: u32| f.extend(v.to_le_bytes());
    le(36 + x.len() as u32);
    // "WAVE", "fmt ", floats and two channels, and "data"
    for v in
        [0x4556_4157, 0x2074_6d66, 16, 2 << 16 | 3, all.rate, all.rate * 8, 32 << 16 | 8, 0x6174_6164, x.len() as u32]
    {
        le(v);
    }
    f.extend(x);
    fs::write(out, f).map_err(|e| e.to_string())
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let mut bad = 0;
    let result = match args[..] {
        ["check", ref files @ ..] if !files.is_empty() => {
            for f in files {
                if let Err(e) = check(f) {
                    println!("{f}: FAILED: {e}");
                    bad += 1;
                }
            }
            Ok(())
        }
        ["from", wav, ref files @ ..] if !files.is_empty() => {
            for f in files {
                if let Err(e) = from(wav, f) {
                    println!("{f}: FAILED: {e}");
                    bad += 1;
                }
            }
            Ok(())
        }
        ["pack", file, out] => song::pack(file, out, usize::MAX),
        ["pack", file, out, n] => song::pack(file, out, n.parse().unwrap_or(usize::MAX)),
        ["wav", file, out] => wav(file, out),
        ["run", file, n] => song::run(file, n.parse().unwrap_or(usize::MAX)),
        ["heard", card, out, ref songs @ ..] if !songs.is_empty() => card::heard(card, out, songs),
        ["dsd", out, rate] => dsd::make(out, rate.parse().unwrap_or(2_822_400)),
        _ => Err("see the beginning of tools/songs/src/main.rs".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        bad += 1;
    }
    exit(bad.min(1));
}
