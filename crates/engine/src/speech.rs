// SPDX-License-Identifier: MIT
//! A sound beside the music that somebody else owns: a voice note, a bell. One at a time; a new one, or the same one from
//! another place, takes over within a few milliseconds and without a click.
use crate::shared::Shared;
use alloc::{boxed::Box, sync::Arc};
use core::sync::atomic::Ordering::*;
use ft_base::sync::Tx;
use ft_dsp::{chain::Slide, Frame, Rate};

#[derive(Clone)]
pub struct Speech {
    /// One value for each moment, both sides alike
    pub samples: Arc<dyn AsRef<[i16]> + Send + Sync>,
    pub rate: u32,
    /// A place behind the end is the end. Backwards from the beginning there is nothing to be heard.
    pub from_ms: u32,
    /// 1.0 = as recorded, below 0 backwards; from 0.25 to 4 either way
    pub speed: f32,
    pub gain: f32,
    /// Loudness of the music meanwhile, and in how many milliseconds it gets there and back
    pub music: f32,
    pub fade_ms: u32,
}
impl Speech {
    pub(crate) fn len_ms(&self) -> u32 {
        ((*self.samples).as_ref().len() as u64 * 1000 / self.rate.max(1) as u64) as u32
    }
}
/// With the number that `Control` gave it. `None`: silence
pub(crate) type Order = Box<(u32, Option<Speech>)>;

/// Seconds: how fast it begins, and how fast it goes when it is broken off or its end comes
const IN: f32 = 0.002;
const OUT: f32 = 0.008;
/// When it was told to be silent the music comes back in this time.
const BACK_MS: u32 = 300;

pub(crate) struct Speaker {
    /// What is not needed any more goes back, because this thread never frees memory.
    old: Tx<Order>,
    now: Option<Order>,
    /// It takes over as soon as `now` has gone.
    next: Option<Order>,
    more: Option<Order>,
    passed: u64,
    previous: i16,
    /// Place in the sound, in samples times 2^32, and how far it goes with every frame
    at: i64,
    step: i64,
    /// How loud, 0 to 1, and what it gains and loses with every frame
    loud: f32,
    up: f32,
    down: f32,
    sounds: bool,
    music: Slide,
    out: Rate,
}
impl Speaker {
    pub fn new(old: Tx<Order>, out: Rate) -> Self {
        let hz = out.f64() as f32;
        Speaker {
            old,
            now: None,
            next: None,
            more: None,
            passed: 0,
            previous: 0,
            at: 0,
            step: 0,
            loud: 0.0,
            up: 1.0 / (IN * hz),
            down: 1.0 / (OUT * hz),
            sounds: false,
            music: Slide::at(1.0),
            out,
        }
    }
    pub fn orders(&mut self, sh: &Shared) {
        if self.next.is_none() {
            self.next = sh.speech.take();
        }
        if self.next.is_some() && !self.sounds && !self.old.is_full() {
            if let Some(old) = core::mem::replace(&mut self.now, self.next.take()) {
                let _ = self.old.put(old); // there is room
            }
            self.passed = 0;
            self.previous = 0;
            self.begin(sh);
        }
        if self.more.is_none() && self.next.is_none() {
            self.more = sh.more.take();
        }
        if self.more.is_some() && !self.joins() && !self.old.is_full() {
            if let Some(old) = self.more.take() {
                let _ = self.old.put(old);
            }
        }
    }
    fn joins(&self) -> bool {
        self.sounds
            && self.next.is_none()
            && self.now.as_ref().zip(self.more.as_ref()).is_some_and(|(s, t)| {
                s.0 == t.0
                    && s.1.as_ref().zip(t.1.as_ref()).is_some_and(|(a, b)| {
                        a.rate == b.rate && a.speed == 1. && !b.samples.as_ref().as_ref().is_empty()
                    })
            })
    }
    fn begin(&mut self, sh: &Shared) {
        let Some(o) = &self.now else { return };
        let (hz, mut music) = (self.out.f64(), None);
        if let Some(s) = &o.1 {
            let n = s.samples.as_ref().as_ref().len() as i64;
            let sign = if s.speed < 0.0 { -1.0 } else { 1.0 };
            let speed = sign * s.speed.abs().clamp(0.25, 4.0);
            self.step = (s.rate as f64 * speed as f64 / hz * 4_294_967_296.0) as i64;
            let from = (s.from_ms as i64 * s.rate as i64 / 1000).min(n);
            self.at = (if self.step < 0 { from.min(n - 1) } else { from }) << 32;
            self.loud = 0.0;
            self.sounds = n > 1 && self.step != 0 && self.at >> 32 < n;
            music = self.sounds.then_some((s.music, s.fade_ms));
        }
        sh.said.at_ms.store(self.ms(0), Relaxed);
        sh.said.now.store(o.0, Release);
        match music {
            Some((to, ms)) => self.music.go(to, self.out.frames(ms as u64) as u32),
            None => self.over(sh),
        }
    }
    /// It is over: the music comes back.
    fn over(&mut self, sh: &Shared) {
        self.sounds = false;
        let Some(o) = &self.now else { return };
        sh.said.over.store(o.0, Release);
        if self.next.is_none() {
            let ms = o.1.as_ref().map_or(BACK_MS, |s| s.fade_ms);
            self.music.go(1.0, self.out.frames(ms as u64) as u32);
        }
    }
    pub fn sounds(&self) -> bool {
        self.sounds || self.next.is_some() || !self.music.still()
    }
    /// The place that the ear hears, `late` frames behind
    fn ms(&self, late: u32) -> u32 {
        let Some(s) = self.now.as_ref().and_then(|o| o.1.as_ref()) else { return 0 };
        let at = (self.at - self.step * late as i64) >> 32;
        ((self.passed as i64 + at).max(0) as u64 * 1000 / s.rate.max(1) as u64) as u32
    }
    pub fn tell(&self, sh: &Shared, late: u32) {
        if self.sounds {
            sh.said.at_ms.store(self.ms(late), Relaxed);
        }
    }
    /// The music makes room, and the sound comes over it.
    pub fn mix(&mut self, x: &mut [Frame], sh: &Shared) {
        self.music.run(x);
        if !self.sounds {
            return;
        }
        // At most one join per buffer. Retire the previous piece on the control thread, as for a new order.
        let joins = self.joins() && !self.old.is_full();
        if let Some(used) = self.part(x, joins) {
            if joins {
                if let Some(old) = core::mem::replace(&mut self.now, self.more.take()) {
                    let n = old.1.as_ref().map_or(0, |s| s.samples.as_ref().as_ref().len());
                    self.at -= (n as i64) << 32;
                    self.passed += n as u64;
                    self.previous =
                        old.1.as_ref().and_then(|s| s.samples.as_ref().as_ref().last()).copied().unwrap_or(0);
                    let _ = self.old.put(old);
                }
                if self.part(&mut x[used..], false).is_none() {
                    return;
                }
            }
            self.over(sh);
        }
    }
    fn part(&mut self, x: &mut [Frame], joins: bool) -> Option<usize> {
        let s = self.now.as_ref()?.1.as_ref()?;
        let data: &[i16] = s.samples.as_ref().as_ref();
        let gain = s.gain * (1.0 / 32768.0);
        // it goes when another one waits, and so that it is silent at its last sample
        let tail = self.down * 4_294_967_296.0 / self.step.abs() as f32;
        let (last, leaves) = (data.len() as i64 - 1, self.next.is_some());
        for (used, f) in x.iter_mut().enumerate() {
            let i = self.at >> 32;
            let left = if self.step > 0 { last - i } else { i };
            if left < 0 || i < 0 || leaves && self.loud <= 0.0 {
                return Some(used);
            }
            let i = i as usize;
            let a = if i == 0 { self.previous } else { data[i - 1] } as f32;
            let [b, c, d] = [i, i + 1, i + 2].map(|k| {
                data.get(k)
                    .or_else(|| {
                        if !joins {
                            return None;
                        }
                        self.more.as_ref()?.1.as_ref()?.samples.as_ref().as_ref().get(k - data.len())
                    })
                    .copied()
                    .unwrap_or(0) as f32
            });
            let t = (self.at as u32) as f32 * (1.0 / 4_294_967_296.0);
            // a curve through the four samples around the place
            let y = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
            self.loud = if leaves { self.loud - self.down } else { (self.loud + self.up).min(1.0) }.max(0.0);
            let k = y * gain * if joins { self.loud } else { self.loud.min(left as f32 * tail) };
            *f = [f[0] + k, f[1] + k];
            self.at += self.step;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::sync::{fifo, Rx};

    const HZ: u32 = 32_000;
    struct Bench {
        sh: Shared,
        s: Speaker,
        old: Rx<Order>,
        id: u32,
        heard: Vec<f32>,
    }
    impl Bench {
        fn new() -> Bench {
            let (put, old) = fifo(4);
            Bench { sh: Shared::new(), s: Speaker::new(put, Rate::hz(HZ)), old, id: 0, heard: Vec::new() }
        }
        fn say(&mut self, s: Option<Speech>) {
            self.id += 1;
            self.sh.speech.post(Box::new((self.id, s)));
            while self.old.take().is_some() {}
        }
        /// Music of loudness `m`
        fn run(&mut self, frames: usize, m: f32) {
            for n in (0..frames).step_by(160) {
                let mut x = [[m; 2]; 160];
                self.s.orders(&self.sh);
                self.s.mix(&mut x[..(frames - n).min(160)], &self.sh);
                self.s.tell(&self.sh, 0);
                self.heard.extend(x[..(frames - n).min(160)].iter().map(|f| f[0]));
            }
        }
        fn over(&self) -> bool {
            self.sh.said.over.load(Relaxed) == self.id
        }
        fn at(&self) -> u32 {
            self.sh.said.at_ms.load(Relaxed)
        }
        fn steepest(&self) -> f32 {
            self.heard.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
        }
    }
    #[test]
    fn continuation_keeps_the_clock_and_the_level() {
        let mut b = Bench::new();
        let mut v = sine(HZ, 32., 100);
        v.samples = Arc::new(alloc::vec![16000i16;3200]);
        b.say(Some(v.clone()));
        b.run(1000, 0.);
        b.sh.more.post(Box::new((b.id, Some(v.clone()))));
        b.run(3000, 0.);
        assert_eq!(b.at(), 125);
        assert!(b.heard[3100..3300].iter().all(|s| *s > 0.48));
        b.sh.more.post(Box::new((b.id, Some(v))));
        b.say(None);
        b.run(1000, 0.);
        assert!(b.over());
    }
    fn sine(rate: u32, hz: f32, n: usize) -> Speech {
        let v: Vec<i16> =
            (0..n).map(|i| (16_000.0 * (i as f32 * hz * core::f32::consts::TAU / rate as f32).cos()) as i16).collect();
        Speech { samples: Arc::new(v), rate, from_ms: 0, speed: 1.0, gain: 1.0, music: 0.25, fade_ms: 100 }
    }
    #[test]
    fn it_begins_ends_moves_and_turns_round_without_a_click() {
        for speed in [1.0f32, 0.5, 2.0, -1.0, -2.0] {
            let mut b = Bench::new();
            let s = sine(16_364, 200.0, 16_364);
            let of = |from_ms, speed| Some(Speech { from_ms, speed, ..s.clone() });
            b.say(of(500, speed));
            b.run(6_400, 0.0);
            let there = b.at() as f32;
            assert!((there - (500.0 + 200.0 * speed)).abs() < 2.0, "{speed}: {there}");
            b.say(of(700, 1.0));
            b.run(3_200, 0.0);
            assert!((785..=800).contains(&b.at()), "{}", b.at());
            b.say(of(100, -speed));
            b.run(HZ as usize * 3, 0.0);
            assert!(b.over());
            // twice as fast it is as steep as 400 Hz; the fades add little
            assert!(b.steepest() < 0.5 * 0.08 * speed.abs().max(1.0) + 0.02, "{speed}: {}", b.steepest());
            assert_eq!(b.heard.last(), Some(&0.0));
        }
    }
    #[test]
    fn backwards_from_the_end_and_from_the_beginning() {
        let mut b = Bench::new();
        let s = Speech { speed: -1.0, ..sine(8_000, 100.0, 8_000) };
        assert_eq!(s.len_ms(), 1_000);
        b.say(Some(Speech { from_ms: u32::MAX, ..s.clone() }));
        b.run(HZ as usize / 2, 0.0);
        assert!((498..=500).contains(&b.at()) && !b.over());
        b.heard.clear();
        // a tape that has been wound back to its beginning
        let mut b = Bench::new();
        b.say(Some(s));
        b.run(HZ as usize / 2, 0.0);
        assert!(b.over() && b.heard.iter().all(|&v| v == 0.0));
    }
    #[test]
    fn the_music_makes_room_and_comes_back() {
        let mut b = Bench::new();
        b.say(Some(Speech { gain: 0.0, ..sine(8_000, 100.0, 4_000) }));
        b.run(8_000, 1.0);
        assert!((b.heard[7_999] - 0.25).abs() < 1e-3 && !b.over());
        b.run(16_000, 1.0);
        assert!(b.over() && !b.s.sounds());
        assert_eq!(b.heard.last(), Some(&1.0));
        b.say(None);
        b.run(200, 1.0);
        assert!(b.over());
        assert!(b.steepest() < 0.01);
    }
    #[test]
    fn nothing_to_say_is_over_at_once() {
        for (n, rate, from_ms, speed) in [
            (0, 8_000, 0, 1.0),
            (1, 8_000, 0, -1.0),
            (100, 0, 0, 1.0),
            (100, 8_000, u32::MAX, 1.0),
            (9, 8_000, 3, f32::NAN),
        ] {
            let mut b = Bench::new();
            b.say(Some(Speech { from_ms, speed, ..sine(rate.max(1), 9.0, n) }).map(|s| Speech { rate, ..s }));
            b.run(HZ as usize, 1.0);
            assert!(b.over(), "{n} {rate} {from_ms} {speed}");
            assert!(b.heard.iter().all(|v| v.is_finite()));
        }
    }
}
