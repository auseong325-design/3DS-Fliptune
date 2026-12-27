// SPDX-License-Identifier: GPL-3.0-only
//! What the player asks of the console, from any thread. Nothing here waits, except the files.
use crate::card::{Card, Rom};
use crate::crew;
use crate::look::{count, LOOK};
use crate::sys::{self, About, Who};
use alloc::{fmt::Write, string::String, sync::Arc};
use core::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::*};
use ft_base::{sync::Try, Date, Files};
use ft_engine::Wake;
use ft_shell::{Console, Os};

pub struct Here {
    about: About,
    /// Kept by the main thread, which asks the console now and then
    volume: AtomicU8,
    battery: AtomicU8,
    charging: AtomicBool,
    lines: Try<String>,
    /// What `gauge` has written about this run and the worker has not fetched yet
    page: Try<String>,
}
/// Our time: the ticks of the system without those that the console slept. In units of 2^20 ticks (3.9 ms), for there are no
/// 64-bit atomics, and 32 of these bits last for 194 days.
struct Time {
    /// The tick at which it began, moved on by every sleep
    began: AtomicU32,
    /// Where it stands while the console sleeps. The other threads wake before the main thread hears of it, and what they
    /// put off by a second then must not wait for as long as the console slept.
    still: AtomicU32,
}
const RUNS: u32 = u32::MAX;
impl Time {
    fn stop(&self, tick: u64) {
        self.still.store(((tick >> 20) as u32).wrapping_sub(self.began.load(Relaxed)), Release)
    }
    fn go(&self, tick: u64) {
        let still = self.still.load(Relaxed);
        if still != RUNS {
            // on with the next unit: it never goes back
            self.began.store(((tick >> 20) as u32).wrapping_sub(still).wrapping_sub(1), Release);
            self.still.store(RUNS, Release);
        }
    }
    fn read(&self, tick: impl Fn() -> u64) -> u64 {
        loop {
            let still = self.still.load(Acquire);
            if still != RUNS {
                return u64::from(still) << 20 | 0xF_FFFF;
            }
            let began = self.began.load(Acquire);
            let now = tick();
            // the console may have slept while this thread was between two of these lines
            if self.still.load(Acquire) == RUNS && self.began.load(Acquire) == began {
                return u64::from(((now >> 20) as u32).wrapping_sub(began)) << 20 | now & 0xF_FFFF;
            }
        }
    }
    /// Has the console slept since `began` was `day`, or is it asleep now?
    fn slept(&self, day: u32) -> bool {
        self.still.load(Acquire) != RUNS || self.began.load(Acquire) != day
    }
}
static TIME: Time = Time { began: AtomicU32::new(0), still: AtomicU32::new(RUNS) };

/// More than that is not kept if the worker finds no time to write it.
const LINES: usize = 8 * 1024;
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The first digits of the hash of the finished program. `tools/stamp.py` looks this place up by its name and fills it in.
#[no_mangle]
pub static FT_BUILD: [u8; 8] = *b"--------";
/// Which program speaks, as it stands in the logs: `0.3.0-1a2b3c4d`
pub struct Build;
impl core::fmt::Display for Build {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        // SAFETY: our own bytes. Read each time, because what the compiler knew of them has been written over since.
        let b = unsafe { core::ptr::read_volatile(&FT_BUILD) };
        write!(f, "{VERSION}-{}", core::str::from_utf8(&b).unwrap_or("?"))
    }
}

impl Here {
    pub fn new(about: About) -> Self {
        Here {
            about,
            volume: AtomicU8::new(63),
            battery: AtomicU8::new(5),
            charging: AtomicBool::new(false),
            lines: Try::new(String::new()),
            page: Try::new(String::new()),
        }
    }
    /// True if it has changed, here and below.
    pub fn set_volume(&self, v: u8) -> bool {
        self.volume.swap(v, Relaxed) != v
    }
    pub fn set_battery(&self, (level, charging): (u8, bool)) -> bool {
        // both are kept, whichever has changed
        (self.battery.swap(level, Relaxed) != level) | (self.charging.swap(charging, Relaxed) != charging)
    }
    /// If the worker has its hand on it at this moment, there will be another one.
    pub fn measured(&self, page: String) {
        if let Some(mut p) = self.page.get() {
            *p = page
        }
    }
    /// A line for the trouble log that is no trouble, only a number to look at: a test that counts troubles does not count it.
    /// False if there was no room for it.
    pub fn note(&self, line: &str) -> bool {
        for _ in 0..20 {
            if let Some(mut l) = self.lines.get() {
                let room = l.len() + line.len() < LINES;
                if room {
                    // writing into a String does not fail
                    let _ = stamp(&mut *l);
                    let _ = writeln!(l, "{line}");
                }
                return room;
            }
            sys::pause(1);
        }
        false
    }
}
/// Called once, before any other thread runs.
pub fn begin() {
    TIME.began.store((sys::tick() >> 20) as u32, Release)
}
/// The console falls asleep: our time stands still until `awake`.
pub fn asleep() {
    TIME.stop(sys::tick())
}
pub fn awake() {
    TIME.go(sys::tick())
}
/// For somebody who counts ticks: what `slept` wants to know later on
pub fn day() -> u32 {
    TIME.began.load(Acquire)
}
/// The ticks since `day` are no measure of anything, because the console slept meanwhile.
pub fn slept(day: u32) -> bool {
    TIME.slept(day)
}
/// Microseconds since `begin` that the console was awake
pub fn micros() -> u64 {
    sys::us(TIME.read(sys::tick))
}
pub fn millis() -> u64 {
    micros() / 1000
}
pub fn date() -> Date {
    Date::from_seconds(sys::clock().div_euclid(1000))
}
/// Every line of the trouble log begins like this. Both kinds of the player write into the same one.
pub fn stamp(to: &mut impl Write) -> core::fmt::Result {
    let d = date();
    let kind = if sys::installed() { "cia" } else { "3dsx" };
    write!(to, "{}-{:02}-{:02} {:02}:{:02}:{:02} {Build} {kind} ", d.year, d.month, d.day, d.hour, d.min, d.sec)
}

impl Os for Here {
    fn microphone(&self) -> Option<alloc::boxed::Box<dyn ft_shell::senses::Microphone>> {
        Some(alloc::boxed::Box::new(crate::ear::Mic::default()))
    }
    fn camera(&self) -> Option<alloc::boxed::Box<dyn ft_shell::senses::Camera>> {
        Some(alloc::boxed::Box::new(crate::eye::Eyes::default()))
    }
    fn projector(&self) -> Option<alloc::boxed::Box<dyn ft_shell::cinema::Projector>> {
        Some(alloc::boxed::Box::new(crate::film::Room::new(self.about.is_new)))
    }
    fn lens(&self) -> Option<alloc::boxed::Box<dyn ft_view::work::Lens>> {
        crate::film::lens()
    }
    fn console(&self) -> Console {
        let a = &self.about;
        Console {
            new: a.is_new,
            model: a.model,
            flat: a.flat,
            lid: a.lid,
            language: a.tongue(),
            memory: a.heap as usize,
        }
    }
    fn memory(&self) -> usize {
        crate::sys::untouched() as usize
    }
    fn card(&self) -> &dyn Files {
        &Card
    }
    fn rom(&self) -> &dyn Files {
        &Rom
    }
    fn micros(&self) -> u64 {
        micros()
    }
    fn date(&self) -> Date {
        date()
    }
    fn battery(&self) -> (u8, bool) {
        (self.battery.load(Relaxed), self.charging.load(Relaxed))
    }
    fn wake(&self) -> Arc<dyn Wake> {
        Arc::new(Bell)
    }
    fn wake_worker(&self) {
        sys::wake(Who::Worker)
    }
    fn room(&self, bytes: usize) -> Option<alloc::boxed::Box<dyn ft_draw::Room>> {
        crate::gfx::Chips::new(bytes).map(|c| alloc::boxed::Box::new(c) as _)
    }
    fn pause(&self) {
        crew::unpacks()
    }
    fn volume(&self) -> u8 {
        self.volume.load(Relaxed)
    }
    fn log(&self, line: &str) {
        if self.note(line) {
            count(&LOOK.trouble);
        }
    }
    fn logged(&self) -> String {
        self.lines.get().map(|mut l| core::mem::take(&mut *l)).unwrap_or_default()
    }
    fn measured(&self) -> String {
        self.page.get().map(|mut p| core::mem::take(&mut *p)).unwrap_or_default()
    }
}

struct Bell;
impl Wake for Bell {
    fn feeder(&self) {
        sys::wake(Who::Feeder)
    }
    fn cook(&self) {
        sys::wake(Who::Cook)
    }
    fn main(&self) {
        sys::wake(Who::Main)
    }
    fn voice(&self) {
        sys::wake(Who::Voice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_plug_and_a_new_level_at_once_are_both_kept() {
        let h = Here::new(About::default());
        assert!(h.set_battery((4, true)));
        assert_eq!(h.battery(), (4, true));
        assert!(!h.set_battery((4, true)));
        assert!(h.set_battery((4, false)));
        assert_eq!(h.battery(), (4, false));
    }
    #[test]
    fn time_stands_still_in_sleep_and_never_goes_back() {
        let t = Time { began: AtomicU32::new(0), still: AtomicU32::new(RUNS) };
        let hour = 3600 * sys::TICKS;
        let start = u64::from(u32::MAX - 5) << 20 | 77; // the units of the console wrap while it plays
        t.began.store((start >> 20) as u32, Relaxed);
        let (mut now, mut last) = (start, 0);
        for i in 0..300u64 {
            now += i * 123_457;
            let before = t.read(|| now);
            assert!(before >= last && before <= now - start + (301 << 21));
            let day = t.began.load(Relaxed);
            assert!(!t.slept(day));
            t.stop(now);
            assert!(t.slept(day));
            let asleep = t.read(|| now + 8 * hour);
            assert!(asleep >= before && asleep - before <= 1 << 20);
            now += if i % 3 == 0 { 0 } else { 8 * hour };
            assert_eq!(t.read(|| now), asleep, "who wakes first sees the time of the evening");
            t.go(now);
            t.go(now + hour);
            assert!(t.slept(day), "however short it was");
            last = t.read(|| now);
            assert!(last > asleep && last - asleep <= 1 << 20);
        }
    }
}
