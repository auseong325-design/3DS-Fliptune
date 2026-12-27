// SPDX-License-Identifier: GPL-3.0-only
//! CSND goes round in a ring of memory and never says where it is. Known are the two moments between which it was started and
//! how long one frame takes, both by the same crystal, so its place is known to within a fraction of a millisecond for ever.
use crate::sys::{self, c};
use ft_dsp::Rate;
use ft_engine::Voice;

const SIZE: u64 = c::CSND_RING as u64;
/// The chip reads a little ahead, and both channels do not start at the very same moment.
const MARGIN: u64 = 64;
/// What was played may lie there for 10 ms more; an emulator that makes 5 ms at a time still reads it.
const LINGER: u64 = 512;
/// 32 ms in hand, or 107 on dark screens. The check that never ran out on the consoles had 80, and looked every 5 ms, too.
const AHEAD: u64 = SIZE * 3 / 16;
const AHEAD_CALM: u64 = SIZE * 5 / 8;
/// CSND counts 67,027,964 beats a second, the system exactly four ticks for each of them.
const BEATS: u64 = sys::TICKS / 4;
/// If the start took longer, nobody knows well enough where the chip reads.
const SURE: u64 = sys::TICKS / 25;
/// The channels are asked whether they run: this often until they say yes, and this many times before no is believed. The
/// answer comes one question late, and the first ones may come before the start.
const ASK: u64 = sys::TICKS / 30;
const ASKS: u32 = 6;
/// Numbers beside those of the system and of `csnd_open`
const VAGUE: i32 = -4;

/// Places are counted from the start and only grow.
#[derive(Clone, Copy)]
struct Clock {
    /// Ticks for each frame
    step: u64,
    earliest: u64,
    latest: u64,
}
impl Clock {
    /// Everything before the first number was played; nothing from the second one on has been touched yet.
    fn at(&self, now: u64) -> (u64, u64) {
        (now.saturating_sub(self.latest) / self.step, now.saturating_sub(self.earliest) / self.step + MARGIN)
    }
}
/// The part of the ring where sound lies: `[clean, wrote)`. All the rest is zero, so whatever goes wrong is silence.
pub struct Ring {
    clock: Clock,
    clean: u64,
    wrote: u64,
    mono: bool,
    /// Frames in hand beyond what is usual, because it was not enough
    more: u64,
    /// When the channels are asked next, and how often they have not said yes since they last did
    ask_at: u64,
    not: u32,
}
impl Ring {
    pub fn open(rate: Rate, mono: bool) -> Result<Ring, i32> {
        // the output thread is the only one that calls the functions of out.c
        let rc = unsafe { c::csnd_open() };
        if rc < 0 {
            return Err(rc);
        }
        let timer = ((BEATS * rate.den as u64 + rate.num as u64 / 2) / rate.num as u64) as u32;
        // both sides of the ring, which `csnd_open` has just taken for us; zero is a valid number
        unsafe { core::ptr::write_bytes(c::csnd_memory(), 0, 2 * c::CSND_RING) };
        unsafe { c::csnd_flush(0, SIZE as u32) };
        let (mut earliest, mut latest) = (0, 0);
        let mut rc = unsafe { c::csnd_start(timer, &mut earliest, &mut latest) };
        if rc >= 0 && latest - earliest > SURE {
            rc = VAGUE
        }
        if rc < 0 {
            unsafe { c::csnd_close() };
            return Err(rc);
        }
        Ok(Ring::new(Clock { step: timer as u64 * 4, earliest, latest }, mono))
    }
    fn new(clock: Clock, mono: bool) -> Ring {
        Ring { clock, clean: 0, wrote: 0, mono, more: 0, ask_at: clock.latest + ASK, not: 0 }
    }
    /// The place is reckoned from the clock, so silence and sound look the same from here, and only the channels themselves
    /// can tell whether they run. False: they do not. Asked every two seconds; costs two calls to the sound process.
    pub fn runs(&mut self) -> bool {
        let now = sys::tick();
        if now >= self.ask_at {
            let yes = unsafe { c::csnd_runs() } == 1;
            (self.not, self.ask_at) = if yes { (0, now + 2 * sys::TICKS) } else { (self.not + 1, now + ASK) };
        }
        self.not < ASKS
    }
    /// It ran out: from now on more is kept in hand.
    pub fn more(&mut self) {
        self.more = (self.more + SIZE / 16).min(SIZE / 4);
    }
    pub fn close(self) {
        unsafe { c::csnd_close() }
    }
    /// Writes `n` frames from place `at` on, both sides, and hands them to the chip.
    fn put(&mut self, at: u64, n: u64, mut frame: impl FnMut(usize) -> [i16; 2]) {
        let ring = unsafe { c::csnd_memory() };
        let mut i = 0;
        while i < n {
            let from = ((at + i) % SIZE) as usize;
            let run = (n - i).min(SIZE - from as u64) as usize;
            for k in 0..run {
                let f = frame(i as usize + k);
                // `from + k` is below SIZE, and the ring has SIZE places for each side
                unsafe {
                    ring.add(from + k).write(f[0]);
                    ring.add(SIZE as usize + from + k).write(f[1]);
                }
            }
            unsafe { c::csnd_flush(from as u32, run as u32) };
            i += run as u64;
        }
    }
    /// Zeroes what was played, so that it is not heard again one round later.
    fn sweep(&mut self, played: u64) {
        let to = played.saturating_sub(LINGER).min(self.wrote);
        if to > self.clean {
            // after a rest it is many rounds back to `clean`, and one round before the end lies what has just been written
            let from = self.clean.max(self.wrote.saturating_sub(SIZE)).min(to);
            self.put(from, to - from, |_| [0; 2]);
            self.clean = to;
        }
    }
    pub fn feed(&mut self, voice: &mut Voice, calm: bool) -> bool {
        // counted from the last place where the chip may be: then a start that took long only means more sound in hand
        let ahead = if calm { AHEAD_CALM } else { AHEAD + self.more };
        // While the headphones are watched somebody looks every 5 ms, but each piece costs four calls to the sound process.
        if calm && self.wrote + 1024 >= self.clock.at(sys::tick()).1 + ahead {
            return true;
        }
        loop {
            let (played, touched) = self.clock.at(sys::tick());
            self.sweep(played);
            self.wrote = self.wrote.max(touched); // too late: what was missed stays silent
            if self.wrote >= touched + ahead {
                return true;
            }
            let mut piece = [[0; 2]; 256];
            let on = voice.fill(&mut piece);
            let mono = self.mono;
            self.put(self.wrote, piece.len() as u64, |i| {
                let [l, r] = piece[i];
                let m = ((l as i32 + r as i32) >> 1) as i16;
                if mono {
                    [m; 2]
                } else {
                    [l, r]
                }
            });
            self.wrote += piece.len() as u64;
            if !on {
                return false;
            }
        }
    }
    /// While nobody asks for sound. True when the whole ring is silent: until then it would go round and be heard again.
    pub fn tidy(&mut self) -> bool {
        self.sweep(self.clock.at(sys::tick()).0);
        self.clean == self.wrote
    }
    /// The chip may be where nothing was written yet, and `feed` goes on behind it.
    pub fn short(&self) -> bool {
        self.wrote < self.clock.at(sys::tick()).1
    }
    pub fn waiting(&self) -> u32 {
        self.wrote.saturating_sub(self.clock.at(sys::tick()).0) as u32
    }
    /// Silence at once.
    pub fn empty(&mut self) {
        self.put(0, SIZE, |_| [0; 2]);
        self.wrote = self.clock.at(sys::tick()).1;
        self.clean = self.wrote;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_place_lies_between_the_two_answers() {
        // 1408 beats for each frame, started somewhere between the ticks 1000 and 7000
        let c = Clock { step: 1408 * 4, earliest: 1000, latest: 7000 };
        for start in [1000, 4000, 7000] {
            for now in (start..start + 100_000_000).step_by(1_234_567) {
                let real = (now - start) / c.step;
                let (played, touched) = c.at(now);
                assert!(played <= real && real < touched, "{played} {real} {touched}");
                assert!(touched - played <= MARGIN + 2);
            }
        }
        assert_eq!(c.at(0), (0, MARGIN));
    }
    /// The console for these tests: a clock that is set by hand, and the memory that the chip would read.
    mod console {
        use super::*;
        use core::cell::Cell;
        use std::thread_local;
        thread_local! {
            pub static NOW: Cell<u64> = const { Cell::new(0) };
            static MEMORY: Cell<*mut i16> = const { Cell::new(core::ptr::null_mut()) };
        }
        pub fn heard(at: u64) -> i16 {
            unsafe { *csnd_memory().add((at % SIZE) as usize) }
        }
        #[no_mangle]
        extern "C" fn sys_tick() -> u64 {
            NOW.get()
        }
        #[no_mangle]
        extern "C" fn csnd_memory() -> *mut i16 {
            if MEMORY.get().is_null() {
                MEMORY.set(std::vec![0i16; 2 * c::CSND_RING].leak().as_mut_ptr())
            }
            MEMORY.get()
        }
        #[no_mangle]
        extern "C" fn csnd_flush(_: u32, _: u32) {}
        thread_local!(pub static RUNS: Cell<i32> = const { Cell::new(1) });
        #[no_mangle]
        extern "C" fn csnd_runs() -> i32 {
            RUNS.get()
        }
    }
    struct Nobody;
    impl ft_engine::Wake for Nobody {
        fn feeder(&self) {}
        fn cook(&self) {}
        fn main(&self) {}
    }
    impl ft_engine::Opener for Nobody {
        fn open(&mut self, _: &ft_engine::Track) -> ft_base::Res<std::boxed::Box<dyn ft_media::Demux>> {
            Err(ft_base::Error::Missing)
        }
    }
    impl ft_engine::Decoders for Nobody {
        fn make(&mut self, _: &ft_media::Stream) -> ft_base::Res<std::boxed::Box<dyn ft_engine::Decoder>> {
            Err(ft_base::Error::Missing)
        }
    }
    /// A button clicks while nothing plays. The ring goes round for ever, so the click must be gone before it comes back.
    #[test]
    fn a_short_sound_is_heard_once() {
        use std::{sync::Arc, vec};
        let (mut control, mut voice) = voice();
        let mut r = Ring::new(Clock { step: 5632, earliest: 0, latest: 0 }, false);
        for (long, calm) in [(100, false), (700, false), (1500, false), (12_000, true), (12_000, false)] {
            control.bank(Arc::new(ft_engine::Bank {
                sounds: vec![ft_engine::Sound { rate: 47_605, data: vec![9000; long] }],
            }));
            control.cue(ft_engine::Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 });
            let (mut heard, mut rounds, mut next) = (0, 0, 0);
            // as the thread does it: fill up every 5 ms, then look every 20 ms until the ring is silent, then sleep
            let mut on = true;
            for frame in console::NOW.get() / 5632..console::NOW.get() / 5632 + 5 * SIZE {
                console::NOW.set(frame * 5632);
                if frame >= next {
                    if on {
                        on = r.feed(&mut voice, calm);
                    }
                    next = match on {
                        true => frame + 238,
                        false if r.tidy() => u64::MAX,
                        false => frame + 952,
                    };
                    rounds += 1;
                }
                heard += (console::heard(frame).abs() > 1000) as usize; // the last step rounds with a little noise
            }
            assert!(heard.abs_diff(long) < 3, "{heard} frames of {long}");
            assert!(next == u64::MAX && rounds < 60 + long / 238, "{rounds}");
        }
    }
    fn voice() -> (ft_engine::Control, Voice) {
        use std::{boxed::Box, sync::Arc};
        let config = ft_engine::Config { packed: 4096, ready_ms: 100, start_ms: 50, out: Rate::CSND };
        let e = ft_engine::engine(&config, Box::new(Nobody), Box::new(Nobody), Arc::new(Nobody)).ok().unwrap();
        (e.control, e.voice)
    }
    /// However late the answer to the start came, there is sound, and none of it lies where the chip may be reading.
    #[test]
    fn a_slow_start_is_not_silence() {
        use std::{sync::Arc, vec};
        for late in [0, sys::TICKS / 100, SURE] {
            let (mut control, mut voice) = voice();
            control.bank(Arc::new(ft_engine::Bank {
                sounds: vec![ft_engine::Sound { rate: 47_605, data: vec![9000; 40_000] }],
            }));
            control.cue(ft_engine::Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 });
            for calm in [false, true] {
                let mut r = Ring::new(Clock { step: 5632, earliest: 0, latest: late }, false);
                r.more = SIZE / 4;
                for ms in 0..200 {
                    console::NOW.set(late + ms * sys::TICKS / 1000);
                    assert!(r.feed(&mut voice, calm));
                    let (played, touched) = r.clock.at(sys::tick());
                    assert!(r.wrote >= touched + AHEAD - 256 && !r.short(), "{late} {ms}");
                    assert!(r.wrote + LINGER <= played + SIZE, "{late} {ms}: round and into what is played");
                }
            }
        }
    }
    /// Whoever comes too late says so, and nobody else does.
    #[test]
    fn a_hole_is_known_before_it_is_heard() {
        use std::{sync::Arc, vec};
        let (mut control, mut voice) = voice();
        control.bank(Arc::new(ft_engine::Bank {
            sounds: vec![ft_engine::Sound { rate: 47_605, data: vec![9000; 400_000] }],
        }));
        control.cue(ft_engine::Cue { sound: 0, gain: 1.0, pan: 0.0, speed: 1.0 });
        let mut r = Ring::new(Clock { step: 5632, earliest: 0, latest: 0 }, false);
        console::NOW.set(0);
        assert!(r.feed(&mut voice, false));
        let mut frame = 1000; // the sound has begun
        let mut holes = 0;
        for late in (0..60).map(|n| 1200 + 16 * n) {
            let silent = (0..late).filter(|i| {
                let at = frame + i;
                at < r.wrote && console::heard(at).abs() < 1000
            });
            assert_eq!(silent.count(), 0, "{late}");
            let end = r.wrote;
            frame += late;
            console::NOW.set(frame * 5632);
            let short = r.short();
            assert!(r.feed(&mut voice, false));
            let hole = console::heard(end).abs() < 1000;
            assert_eq!(short, hole, "{late}: {end} {frame}");
            holes += hole as u32;
            // back to its usual place
            frame += 238;
            console::NOW.set(frame * 5632);
            assert!(!r.short() && r.feed(&mut voice, false));
        }
        assert!(holes > 10 && holes < 50, "{holes}");
    }
    #[test]
    fn channels_that_stand_still_are_noticed() {
        console::NOW.set(0);
        let mut r = Ring::new(Clock { step: 5632, earliest: 0, latest: 0 }, false);
        let mut after = |runs: i32, ms: u64| {
            console::RUNS.set(runs);
            (0..ms / 5).all(|_| {
                console::NOW.set(sys::tick() + sys::TICKS / 200);
                r.runs()
            })
        };
        assert!(after(0, 100) && after(1, 5000), "the first answers are old");
        assert!(after(-1, 100) && after(1, 3000), "once is no reason");
        assert!(!after(0, 2500));
    }
    #[test]
    fn beats_and_ticks_fit() {
        assert_eq!(BEATS * 4, sys::TICKS);
        assert_eq!((BEATS as f64 / 1408.0).round(), Rate::CSND.f64().round());
    }
}
