// SPDX-License-Identifier: GPL-3.0-only
//! All songs one after another through the whole engine, as an evening of music: what comes out must be what the decoders give,
//! laid end to end and brought to the rate of the output, frame for frame, over every joint.
use crate::song::{track, Card, Linear, Nobody};
use crate::Song;
use ft_base::Step;
use ft_dsp::{resample::Resampler, Frame, Rate};
use ft_engine::{engine, Config, Event};
use std::collections::VecDeque;
use std::sync::Arc;

/// The same sound by the plainest way
struct Plain<'a> {
    songs: std::slice::Iter<'a, Song>,
    now: Option<Linear>,
    out: Rate,
    rate: u32,
    change: Resampler,
    ready: VecDeque<Frame>,
    /// Where each song begins in the sound that comes out, and how many frames of that are a second of the song
    starts: Vec<(usize, u64, f64)>,
    made: u64,
    over: bool,
}
impl Plain<'_> {
    fn flush(&mut self) {
        let mut x = [[0.0; 2]; 256];
        loop {
            match self.change.flush(&mut x) {
                0 => return,
                n => self.put(&x[..n]),
            }
        }
    }
    fn put(&mut self, x: &[Frame]) {
        self.ready.extend(x);
        self.made += x.len() as u64;
    }
    fn fill(&mut self, want: usize) {
        let (mut pcm, mut x) = (Vec::new(), [[0.0; 2]; 256]);
        while self.ready.len() < want && !self.over {
            let Some(now) = &mut self.now else {
                let Some(s) = self.songs.next() else {
                    self.flush();
                    self.over = true;
                    return;
                };
                self.now = Linear::new(s).ok();
                let rate = self.now.as_ref().map_or(self.rate, |n| n.s.rate);
                if rate != self.rate {
                    self.flush();
                    self.change = Resampler::new(Rate::hz(rate), self.out);
                    self.rate = rate;
                }
                let inside = self.change.inside() as f64 * self.out.f64() / rate as f64;
                self.starts.push((s.n, self.made + inside as u64, self.change.ratio() * rate as f64));
                continue;
            };
            pcm.clear();
            if !now.next(&mut pcm) {
                self.now = None;
                continue;
            }
            let sound: Vec<Frame> = pcm.iter().map(|f| f.map(|v| v as f32 * (1.0 / 2_147_483_648.0))).collect();
            let mut at = 0;
            while at < sound.len() {
                let (taken, put) = self.change.run(&sound[at..], &mut x);
                at += taken;
                self.put(&x[..put]);
            }
        }
    }
}
/// What `ft_dsp::chain::Finish` does with sound above -1 dB
fn bend(v: f32) -> f32 {
    const KNEE: f32 = 0.891_250_9;
    let u = ((v.abs() - KNEE) / (1.0 - KNEE)).min(3.0);
    if u > 0.0 {
        (KNEE + (1.0 - KNEE) * u * (27.0 + u * u) / (27.0 + 9.0 * u * u)).copysign(v)
    } else {
        v
    }
}
pub fn run(songs: &[Song], hz: u32) {
    let out = if hz == 0 { Rate::NDSP } else { Rate::hz(hz) };
    let config = Config { packed: 3 << 20, ready_ms: 1500, start_ms: 200, out };
    let card = Card(songs.iter().map(|s| s.path.clone()).collect(), Arc::default());
    let e = engine(&config, Box::new(card), Box::new(ft_codec::Libs), Arc::new(Nobody));
    let Ok(mut e) = e else { return println!("no engine") };
    let mut plain = Plain {
        songs: songs.iter(),
        now: None,
        out,
        rate: 44_100,
        change: Resampler::new(Rate::hz(44_100), out),
        ready: VecDeque::new(),
        starts: Vec::new(),
        made: 0,
        over: false,
    };
    e.control.play(track(0), 0, true);
    let follow = |id: usize| (id < songs.len()).then(|| track(id));
    e.control.follow(follow(1));
    let mut x = vec![[0i16; 2]; 256];
    let (mut at, mut began, mut wrong, mut loud, mut most, mut still) = (0u64, 0, 0u64, 0u64, 0.0f32, 0);
    let mut late = ((0i64, 0, 0.0), (0i64, 0, 0.0));
    loop {
        while e.feeder.step() == Step::Did {}
        while e.cook.step() == Step::Did {}
        let busy = e.voice.fill(&mut x);
        e.voice.late(0);
        let mut ended = false;
        while let Some(ev) = e.control.poll() {
            match ev {
                Event::Began { id } => {
                    began = id as usize;
                    e.control.follow(follow(began + 1));
                }
                Event::Finished { .. } => ended = true,
                Event::Failed { id, why, at_ms } => println!("{:4} fails at {at_ms} ms: {why}", songs[id as usize].n),
                Event::Dry { ms } => println!("dry for {ms} ms"),
                Event::Length { .. } | Event::Loud { .. } => {}
            }
        }
        plain.fill(x.len());
        let here = |at: u64| {
            let (n, from, second) = *plain.starts.iter().rev().find(|s| s.1 <= at).unwrap_or(&(0, 0, 1.0));
            (n, (at - from) as f64 / second)
        };
        // the clock is asked in the middle of songs
        let (n, s) = here(at + x.len() as u64);
        if s > 1.0 && plain.ready.len() == x.len() && n == songs[began].n {
            let d = e.control.now().ms as i64 - (s * 1000.0) as i64;
            if d < late.0 .0 {
                late.0 = (d, n, s);
            }
            if d > late.1 .0 {
                late.1 = (d, n, s);
            }
        }
        for (i, o) in x.iter().enumerate() {
            let w = plain.ready.pop_front().unwrap_or([0.0; 2]);
            for c in 0..2 {
                let apart = (o[c] as f32 - bend(w[c]) * 32768.0).abs();
                loud += (w[c].abs() > 0.891) as u64;
                most = most.max(apart);
                if apart > 1.6 {
                    if wrong % 100_000 < 3 {
                        let (n, s) = here(at + i as u64);
                        println!("{n:4} at {s:.4} s: {} instead of {:.1}", o[c], w[c] * 32768.0);
                    }
                    wrong += 1;
                }
            }
        }
        at += x.len() as u64;
        still = if busy { 0 } else { still + 1 };
        if ended && plain.over && plain.ready.is_empty() || still > 5000 || wrong > 1_000_000 {
            break;
        }
    }
    let hours = at as f64 / out.f64() / 3600.0;
    println!(
        "{} songs, {} joints, {hours:.2} hours: {wrong} values differ, by {most:.2} steps at most; the clock is {} ms (song {} at {:.1} s) to {} ms (song {} at {:.1} s) off; \
         {:.3} % of the values are above -1 dB; {}",
        songs.len(),
        plain.starts.len().saturating_sub(1),
        late.0 .0,
        late.0 .1,
        late.0 .2,
        late.1 .0,
        late.1 .1,
        late.1 .2,
        loud as f64 * 100.0 / at.max(1) as f64 / 2.0,
        if plain.over && still < 5000 { "both end together" } else { "they do not end together" },
    );
}
