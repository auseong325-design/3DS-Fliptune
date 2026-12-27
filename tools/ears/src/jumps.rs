// SPDX-License-Identifier: GPL-3.0-only
//! Twenty jumps in every song: is the frame that comes the wanted one, does it sound as if there had been no jump, what does it
//! ask of the card, and is the place that is shown the one that is heard?
use crate::song::{db, track, Card, Linear, Nobody, Reads};
use crate::Song;
use ft_base::{Rng, Step};
use ft_dsp::Rate;
use ft_engine::{engine, Config, State};
use std::sync::Arc;

const JUMPS: usize = 20;
const FULL: f64 = 2_147_483_648.0;

/// The sound around a place, from one run through the whole song
struct Window {
    to: u64,
    from: u64,
    pcm: Vec<[i32; 2]>,
}
fn energy(a: &[[i32; 2]], b: &[[i32; 2]]) -> f64 {
    let d = |a: i32, b: i32| ((a as f64 - b as f64) / FULL).powi(2);
    a.iter().zip(b).map(|(a, b)| d(a[0], b[0]) + d(a[1], b[1])).sum()
}
/// How far `x`, which should lie at `at` in `w`, really lies from there, and how unlike it is there, in decibels.
fn place(x: &[[i32; 2]], w: &[[i32; 2]], at: usize, far: usize) -> (i64, f64) {
    let to = (at + far).min(w.len().saturating_sub(x.len()));
    let all: Vec<(i64, f64)> =
        (at.saturating_sub(far)..=to).map(|i| (i as i64 - at as i64, energy(x, &w[i..]))).collect();
    let least = all.iter().map(|a| a.1).fold(f64::MAX, f64::min);
    // the nearest of those that are as good: a tone is like itself one wave later
    let best = all.iter().filter(|a| a.1 <= least * 4.0).min_by_key(|a| a.0.abs());
    best.map_or((0, 0.0), |b| (b.0, db(b.1, x.len() as u64 * 2)))
}
pub fn run(songs: &[Song], seed: u32) {
    println!("song codec | frames beside the place: worst; first 10 ms worst dB, 10-60 ms, after it | reads KB: opening, a jump, the longest | shown - heard ms: least, most | odd");
    for song in songs {
        if let Err(e) = one(song, seed) {
            println!("{:4} {e}", song.n);
        }
    }
}
// The clock is sampled before the next fill. Wait for the engine's 12 ms fade even at high output rates.
fn skip_blocks(rate: Rate, block: u64) -> u64 {
    rate.frames(12).div_ceil(block).max(4)
}

fn one(song: &Song, seed: u32) -> Result<(), String> {
    let mut whole = Linear::new(song).map_err(|e| format!("cannot be opened: {e}"))?;
    let s = whole.s.clone();
    let (rate, len) = (s.rate as u64, s.length());
    let mut r = Rng::new(seed.wrapping_mul(7919).wrapping_add(song.n as u32));
    let mut to: Vec<u64> = (0..JUMPS).map(|_| (len as f64 * r.unit() as f64) as u64).collect();
    // as fingers do it: to the beginning, right behind it, a little on, a little back, close to the end
    (to[2], to[5], to[9]) = (0, 1.min(len), len.saturating_sub(rate / 2));
    (to[7], to[13]) = ((to[6] + 10 * rate).min(len), to[12].saturating_sub(10 * rate));
    let ms = |f: u64| f * 1000 / rate;
    let mut to: Vec<Window> = to
        .into_iter()
        .map(|t| ms(t) * rate / 1000)
        .map(|to| Window { to, from: to.saturating_sub(rate / 5), pcm: Vec::new() })
        .collect();
    let (mut at, mut pcm) = (0u64, Vec::new());
    while whole.next(&mut pcm) {
        let end = at + pcm.len() as u64;
        for w in &mut to {
            let (a, b) = (at.max(w.from), end.min(w.to + rate));
            if a < b {
                w.pcm.extend_from_slice(&pcm[(a - at) as usize..(b - at) as usize]);
            }
        }
        at = end;
        pcm.clear();
    }
    let len = at;
    to.retain(|w| w.to < len);

    let mut odd = Vec::new();
    let mut song_ = Linear::new(song).map_err(|e| e.to_string())?;
    // opened, and the first 200 ms of it
    while pcm.len() < (rate / 5) as usize && song_.next(&mut pcm) {}
    let opening = song_.reads.take();
    let (mut off, mut parts, mut sum, mut most) = (0i64, [-999.0f64; 3], (0, 0), (0, 0));
    for w in &to {
        song_.reads.take();
        pcm.clear();
        if let Err(e) = song_.jump(w.to) {
            odd.push(format!("{} ms: {e}", ms(w.to)));
            continue;
        }
        while pcm.len() < (rate / 5) as usize && song_.next(&mut pcm) {}
        let (calls, bytes) = song_.reads.take();
        sum = (sum.0 + calls, sum.1 + bytes);
        if calls * 20_000 + bytes > most.0 * 20_000 + most.1 {
            most = (calls, bytes);
        }
        while pcm.len() < (rate / 2) as usize && song_.next(&mut pcm) {}
        let here = &w.pcm[(w.to - w.from) as usize..];
        let n = pcm.len().min(here.len());
        if n < pcm.len().min((rate / 2) as usize).min((len - w.to) as usize) {
            odd.push(format!("{} ms: too short", ms(w.to)));
        }
        let (x, edge) =
            (&pcm[..n], [0, rate as usize / 100, rate as usize * 6 / 100, rate as usize / 2].map(|e| e.min(n)));
        for i in 0..3 {
            let (a, b) = (edge[i], edge[i + 1]);
            if a < b {
                parts[i] = parts[i].max(db(energy(&x[a..b], &here[a..b]), (b - a) as u64 * 2));
            }
        }
        if let Some(Some(at)) = whole.known.get(&song_.last.0) {
            let d = song_.last.1 as i64 - *at as i64;
            if d.abs() > off.abs() {
                off = d;
            }
        }
    }

    // the same with the engine: what stands on the screen, and what is heard then
    let reads = Arc::new(Reads::default());
    let config = Config { packed: 3 << 20, ready_ms: 1500, start_ms: 200, out: Rate::hz(s.rate) };
    let card = Card(vec![song.path.clone()], reads.clone());
    let mut e =
        engine(&config, Box::new(card), Box::new(ft_codec::Libs), Arc::new(Nobody)).map_err(|e| e.to_string())?;
    e.control.play(track(0), 0, true);
    let mut out = vec![[0i16; 2]; 256];
    let skip = skip_blocks(config.out, out.len() as u64);
    let (mut least, mut largest) = (i64::MAX, i64::MIN);
    for w in &to {
        if ms(len - w.to) < 200 {
            continue; // over before it can be looked at
        }
        e.control.seek(ms(w.to) as u32);
        let (mut heard, mut shown, mut after) = (Vec::new(), None, 0);
        for _ in 0..20_000 {
            while e.feeder.step() == Step::Did {}
            while e.cook.step() == Step::Did {}
            while e.control.poll().is_some() {}
            let now = e.control.now();
            if now.state == State::Playing {
                if after == skip {
                    shown = Some(now.ms as u64);
                }
                after += 1;
            }
            e.voice.fill(&mut out);
            e.voice.late(0);
            if shown.is_some() {
                heard.extend(out.iter().map(|f| f.map(|v| (v as i32) << 16)));
            }
            if heard.len() >= 4096 {
                break;
            }
        }
        let Some(shown) = shown else {
            odd.push(format!("{} ms: nothing came", ms(w.to)));
            continue;
        };
        let at = (shown * rate / 1000).saturating_sub(w.from) as usize;
        let (d, unlike) = place(&heard, &w.pcm, at, 3000);
        if unlike > -35.0 {
            odd.push(format!("{} ms: shown {shown}, heard something else ({unlike:.0} dB)", ms(w.to)));
        } else if unlike > -200.0 || heard.iter().any(|f| *f != [0; 2]) {
            // of silence nobody can say where it is
            let d = -d * 1000 / rate as i64;
            (least, largest) = (least.min(d), largest.max(d));
        }
    }
    let n = to.len().max(1) as u64;
    let range = if least <= largest { format!("{least} {largest}") } else { "unmeasured".into() };
    println!(
        "{:4} {:?} | {off:+}; {:.0} {:.0} {:.0} | {} {}, {:.1} {}, {} {} | {range} | {}",
        song.n,
        s.codec,
        parts[0],
        parts[1],
        parts[2],
        opening.0,
        opening.1 / 1024,
        sum.0 as f64 / n as f64,
        sum.1 / n / 1024,
        most.0,
        most.1 / 1024,
        odd.join("; ")
    );
    Ok(())
}

#[test]
fn compare_only_after_the_seek_fade() {
    for (hz, blocks) in [(44_100, 4), (96_000, 5), (192_000, 9)] {
        let rate = Rate::hz(hz);
        assert_eq!(skip_blocks(rate, 256), blocks);
        assert!(blocks * 256 >= rate.frames(12));
    }
}
