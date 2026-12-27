// SPDX-License-Identifier: GPL-3.0-only
//! The microphone (`csrc/ear.c`): what the service has written into its ring since the last look goes to the shell. Main
//! thread only.
use crate::look::LOOK;
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use ft_shell::senses::{Microphone, Samples};
use ft_view::model::{EAR_GAIN, EAR_RATE};

extern "C" {
    fn ear_start(gain: i32) -> i32;
    fn ear_stop();
    fn ear_at() -> i32;
    fn ear_copy(at: u32, to: *mut i16, n: u32) -> bool;
}
/// Samples in the ring, four seconds
const ROOM: u32 = 0xFFFE;
/// Milliseconds without a single new sample: the service has given up.
const DEAD: u64 = 350;
const SILENT: i32 = -4;
/// After whole rounds were missed only what is surely not written at this moment counts.
const SURE: u32 = ROOM - 1024;

#[derive(Default)]
pub struct Mic {
    at: u32,
    /// Milliseconds: when there was something new
    last: u64,
    level: Level,
}
/// For `measured.log`: how loud the quietest and the loudest tenth of a second were (root mean square), and what of the loudest
/// lay below some 130 Hz. There is most of a breath, and nothing that the console's own speakers can play.
static LEVELS: [AtomicU32; 3] = [AtomicU32::new(u32::MAX), AtomicU32::new(0), AtomicU32::new(0)];
const TENTH: u32 = EAR_RATE / 10;
pub fn levels() -> Option<[u32; 3]> {
    let all = LEVELS.each_ref().map(|v| v.load(Relaxed));
    (all[1] > 0).then_some(all)
}
#[derive(Default)]
struct Level {
    n: u32,
    /// Tenths of a second that went by: the first three are the switching on.
    tenths: u32,
    slow: [i32; 2],
    /// Of everything and of what is low: the sum, and that of the squares
    sum: [i64; 2],
    square: [u64; 2],
}
impl Level {
    fn add(&mut self, some: &[i16]) {
        for &x in some {
            let x = x as i32;
            self.slow[0] += ((x << 8) - self.slow[0]) >> 4;
            self.slow[1] += (self.slow[0] - self.slow[1]) >> 4;
            for (i, v) in [x, self.slow[1] >> 8].into_iter().enumerate() {
                self.sum[i] += v as i64;
                self.square[i] += (v * v) as u64;
            }
            self.n += 1;
            if self.n == TENTH {
                self.count();
            }
        }
    }
    fn count(&mut self) {
        let [all, low] = [0, 1].map(|i| {
            let mean = self.sum[i] as f32 / TENTH as f32;
            libm::sqrtf((self.square[i] as f32 / TENTH as f32 - mean * mean).max(0.0)) as u32
        });
        *self = Level { tenths: self.tenths + 1, slow: self.slow, ..Level::default() };
        if self.tenths > 3 {
            LEVELS[0].fetch_min(all, Relaxed);
            if all > LEVELS[1].fetch_max(all, Relaxed) {
                LEVELS[2].store(low, Relaxed);
            }
        }
    }
}
/// How many samples lie between two places of the ring, and how many went by before those, `ms` after the last look. Nobody
/// counts the rounds, but time tells.
fn since(from: u32, to: u32, ms: u64) -> (u32, u32) {
    let n = (ROOM + to - from) % ROOM;
    let passed = ms.min(86_400_000) * EAR_RATE as u64 / 1000;
    let rounds = (passed + ROOM as u64 / 2).saturating_sub(n as u64) / ROOM as u64;
    if rounds == 0 {
        return (n, 0);
    }
    (SURE, (rounds * ROOM as u64 + n as u64 - SURE as u64) as u32)
}
impl Microphone for Mic {
    fn start(&mut self, now: u64) -> Result<(), i32> {
        *self = Mic { last: now, ..Mic::default() };
        // SAFETY: main thread; whatever fails is put back by the C side
        match unsafe { ear_start(EAR_GAIN as i32) } {
            rc if rc < 0 => Err(rc),
            _ => Ok(()),
        }
    }
    fn poll(&mut self, now: u64, into: &mut Samples) -> Result<(), i32> {
        // SAFETY: main thread; asks for a number
        let end = unsafe { ear_at() };
        if end < 0 {
            return Err(end);
        }
        let end = end as u32 % ROOM;
        let ms = now.saturating_sub(self.last);
        let (mut n, lost) = since(self.at, end, ms);
        if n == 0 {
            return if ms < DEAD { Ok(()) } else { Err(SILENT) };
        }
        if lost > 0 {
            into.missed(lost);
            self.at = (end + ROOM - SURE) % ROOM;
        }
        self.last = now;
        let mut some = [0; 512];
        while n > 0 {
            let size = n.min(ROOM - self.at).min(some.len() as u32);
            // SAFETY: `some` has room for them, and the C side checks the place
            if !unsafe { ear_copy(self.at, some.as_mut_ptr(), size) } {
                return Err(SILENT);
            }
            let loud = some[..size as usize].iter().map(|v| v.unsigned_abs()).max();
            LOOK.heard.fetch_max(loud.unwrap_or(0) as u32, Relaxed);
            self.level.add(&some[..size as usize]);
            into.push(&some[..size as usize]);
            self.at = (self.at + size) % ROOM;
            n -= size;
        }
        Ok(())
    }
    fn stop(&mut self) {
        // SAFETY: main thread; does nothing when nothing runs
        unsafe { ear_stop() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    thread_local!(static AT: Cell<i32> = const { Cell::new(0) });
    /// There is one place for the levels, as there is one microphone.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    #[no_mangle]
    extern "C" fn ear_start(_: i32) -> i32 {
        AT.set(0);
        0
    }
    #[no_mangle]
    extern "C" fn ear_stop() {}
    #[no_mangle]
    extern "C" fn ear_at() -> i32 {
        AT.get()
    }
    /// Every sample is its own place.
    #[no_mangle]
    unsafe extern "C" fn ear_copy(at: u32, to: *mut i16, n: u32) -> bool {
        assert!(at + n <= ROOM);
        (0..n).for_each(|i| to.add(i as usize).write((at + i) as u16 as i16));
        true
    }
    #[test]
    fn the_quietest_and_the_loudest_moment_are_kept() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        // what another test has heard before
        LEVELS.iter().zip([u32::MAX, 0, 0]).for_each(|(l, v)| l.store(v, Relaxed));
        let mut level = Level::default();
        let tone = |hz: f32, high: f32, n: u32| -> Vec<i16> {
            (0..n).map(|i| (libm::sinf(i as f32 * hz * 6.283_185_5 / EAR_RATE as f32) * high) as i16 + 90).collect()
        };
        level.add(&[i16::MAX; 3 * TENTH as usize]);
        level.add(&tone(1000.0, 100.0, 4 * TENTH));
        level.add(&tone(1000.0, 9000.0, 4 * TENTH));
        let [quiet, loud, low] = levels().unwrap();
        assert!((60..80).contains(&quiet) && (6200..6500).contains(&loud) && low < loud / 10, "{quiet} {loud} {low}");
        level.add(&tone(40.0, 20000.0, 4 * TENTH));
        let [_, loud, low] = levels().unwrap();
        assert!(loud > 13_500 && low > loud * 3 / 4, "{loud} {low}");
    }
    #[test]
    fn rounds_are_told_by_the_time() {
        assert_eq!(since(10, 283, 17), (273, 0));
        assert_eq!(since(ROOM - 5, 5, 1), (10, 0));
        assert_eq!(since(7, 6, 4_004), (ROOM - 1, 0));
        let (n, lost) = since(0, 100, 4_011);
        assert_eq!((n, lost), (SURE, ROOM + 100 - SURE));
        assert_eq!(since(0, 0, 8_009), (SURE, 2 * ROOM - SURE));
    }
    #[test]
    fn the_ring_goes_round_without_a_gap() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        let (mut mic, mut to, mut heard) = (Mic::default(), Samples::default(), Vec::new());
        mic.start(0).unwrap();
        let mut count = 0u64;
        for frame in 1..1_000 {
            let now = frame * 50 / 3;
            count = now * EAR_RATE as u64 / 1000;
            AT.set((count % ROOM as u64) as i32);
            mic.poll(now, &mut to).unwrap();
            assert_eq!(to.take(&mut heard), 0);
        }
        assert_eq!(heard.len() as u64, count);
        assert!(heard.iter().enumerate().all(|(i, &v)| v == (i % ROOM as usize) as u16 as i16));
        assert!(mic.poll(16_990, &mut to).is_ok());
        assert_eq!(mic.poll(17_100, &mut to), Err(SILENT));
    }
}
