// SPDX-License-Identifier: GPL-3.0-only
//! The threads beside the main one: who does what, in which rank, on which core, with how much stack.
//!
//! | who | rank | core, old and New | stack |
//! |---|---|---|---|
//! | Voice | 0x20 | 0 | 16 KB |
//! | Feeder | 0x28, 0x36 while it unpacks | 0 | 48 KB |
//! | Cook | 0x33, 0x2F when sound gets short | 0 / 2 | 128 KB, 224 KB on New with USAC |
//! | Film (`film.rs`), while one is open | 0x34 | 0 / 2 | 96 KB |
//! | Eye (`eye.rs`), while the cameras are open | 0x35 | 0 / 0 | 24 KB |
//! | Worker | 0x37, now and then 0x32 | 0 / 2 | 128 KB |
use crate::sys::{self, rank, Thread, Who};
use crate::{crash, gauge, out};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering::*};
use ft_base::{sync::Try, Step};
use ft_dsp::Rate;
use ft_engine::{Cook, Feeder, Voice};
use ft_shell::{share::Share, Worker};

const KB: u32 = 1024;
/// Waiting without a time: somebody will wake it.
const LONG: u32 = 3_600_000;

static ENDING: AtomicBool = AtomicBool::new(false);
// The last writes can hang in FS too. Worker waits for Main to confirm Feeder has released the card.
static SAVE: AtomicU32 = AtomicU32::new(0);
const READY: u32 = 1;
const SOUND: u32 = 2;
const DECODER: u32 = 4;
/// Voice, Feeder and Cook, by their number in `Who`: the thread, 0 while there is none, and was it sent behind all others?
static THREAD: [AtomicUsize; 3] = [const { AtomicUsize::new(0) }; 3];
static BEHIND: [AtomicBool; 3] = [const { AtomicBool::new(false) }; 3];
/// The worker, 0 while there is none
static WORKER: AtomicUsize = AtomicUsize::new(0);
/// Cook goes before the pictures now.
static HURRY: AtomicBool = AtomicBool::new(false);
/// Feeder has seconds of work before it and lets the others go first.
static UNPACKS: AtomicBool = AtomicBool::new(false);

/// Sound that gets short is more important than pictures. Asked by Cook after every step, and by the output, because a Cook that
/// does not get its turn cannot ask. 128 is an eighth of the ring; it stays above that until the ring is half full again.
pub fn hurry(how: u8) {
    let now = how > 128;
    if HURRY.load(Relaxed) != now && HURRY.swap(now, AcqRel) != now {
        gauge::SHORT.fetch_add(now as u32, Relaxed);
        settle(Who::Cook);
    }
}
fn fits(who: Who) -> i32 {
    match who {
        // also when the sound gets short: that is why it does
        _ if BEHIND[who as usize].load(Acquire) => rank::LAST,
        Who::Voice => rank::VOICE,
        Who::Feeder if UNPACKS.load(Acquire) => rank::UNPACK,
        Who::Feeder => rank::FEEDER,
        _ if HURRY.load(Acquire) => rank::COOK_HURRY,
        _ => rank::COOK,
    }
}
/// The rank that fits. Two threads may be here at once: the last one looks again, so that the wrong rank never stays.
fn settle(who: Who) {
    let thread = THREAD[who as usize].load(Acquire);
    if thread == 0 {
        return;
    }
    loop {
        let now = fits(who);
        sys::set_rank(thread, now);
        if fits(who) == now {
            return;
        }
    }
}
/// It does not come round. Whoever it is, the others go on.
pub fn behind(who: Who) {
    BEHIND[who as usize].store(true, Release);
    settle(who)
}
/// Called by the thread itself: it has come round.
pub fn back(who: Who) {
    if BEHIND[who as usize].swap(false, AcqRel) {
        settle(who)
    }
}
/// Called by Feeder after every few milliseconds of unpacking: the sound and the pictures go before the next ones. But if they
/// have left it nothing for too long it does a piece in front of them, because somebody waits for the song.
pub fn unpacks() {
    static LAST: AtomicU32 = AtomicU32::new(0);
    // it has come round, and nobody shall think that it hangs
    crash::begins(Who::Feeder);
    BEHIND[Who::Feeder as usize].store(false, Release);
    let now = ms();
    let starved = now.wrapping_sub(LAST.swap(now, Relaxed)) > STARVED;
    UNPACKS.store(!starved, Release);
    settle(Who::Feeder);
}
/// Milliseconds. A piece of work without anybody before it takes 3 to 8 on the old consoles, estimated.
const STARVED: u32 = 30;
static SHARE: Try<Share> = Try::new(Share::NEW);
fn ms() -> u32 {
    (sys::tick() / (sys::TICKS / 1000)) as u32
}
/// Called by the thread of the sound with every piece, and by the main thread, because there is not always sound. Sound that is
/// short goes before the worker in any case.
pub fn share() {
    let thread = WORKER.load(Acquire);
    // who finds somebody here comes again soon
    if let (true, Some(mut s)) = (thread != 0, SHARE.get()) {
        let worked = if WORKER_CORE.load(Relaxed) == 0 { sys::works() } else { 0 };
        if let Some(ahead) = s.look(ms(), crash::pulse(Who::Worker), worked) {
            sys::set_rank(thread, if ahead { rank::WORKER_TURN } else { rank::WORKER })
        }
    }
}
/// For the main thread, between two pictures: they may take so long that nothing is left to a worker on the same core.
pub fn give_way() {
    let thread = WORKER.load(Acquire);
    if thread == 0 || WORKER_CORE.load(Relaxed) != 0 {
        return;
    }
    let owes = SHARE.get().is_some_and(|mut s| {
        let owes = s.owes(ms(), crash::pulse(Who::Worker), sys::works());
        if owes {
            sys::set_rank(thread, rank::WORKER_TURN)
        }
        owes
    });
    if owes {
        sys::pause(Share::TURN)
    }
}
/// A song that can only just be decoded in time could stay in front of the main thread for its whole length, and buttons, HOME
/// and POWER would do nothing. So every now and then Cook steps back until the others have to wait for something.
fn step_back() {
    let cook = THREAD[Who::Cook as usize].load(Acquire);
    if cook != 0 {
        sys::set_rank(cook, rank::COOK);
        settle(Who::Cook);
    }
}
const IN_FRONT: u64 = sys::TICKS / 4;
/// A single step that never ends could not do that, and one of Feeder neither. The thread of the sound goes before all others
/// and comes round, so it asks here, and every two seconds somebody looks: who is still at the same step as the last time goes
/// behind everybody, and comes back when that step is over: it may only have waited for the card. If the thread of the sound
/// itself hangs, `crash::beat` sees it.
pub fn let_by() {
    static LAST: AtomicU32 = AtomicU32::new(0);
    static SEEN: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
    let now = (sys::tick() >> 8) as u32;
    if u64::from(now.wrapping_sub(LAST.load(Relaxed))) < (2 * sys::TICKS) >> 8 {
        return;
    }
    LAST.store(now, Relaxed);
    for (who, seen) in [Who::Feeder, Who::Cook].into_iter().zip(&SEEN) {
        let p = crash::pulse(who);
        if seen.swap(p, Relaxed) == p && p % 2 == 1 {
            behind(who)
        }
    }
}
/// For tests: whose next step never ends, plus one
#[cfg(debug_assertions)]
static HANG: AtomicU32 = AtomicU32::new(0);
#[cfg(debug_assertions)]
pub fn hang(who: Who) {
    HANG.store(who as u32 + 1, Release);
}
#[cfg(debug_assertions)]
pub fn may_hang(who: Who) {
    while HANG.load(Acquire) == who as u32 + 1 {
        core::hint::spin_loop()
    }
}
/// For tests: so many milliseconds of work more for every picture, and for every step of the decoder
#[cfg(debug_assertions)]
pub static SLOWER: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
#[cfg(debug_assertions)]
pub fn slower(which: usize) {
    let mut left = u64::from(SLOWER[which].load(Relaxed)) * (sys::TICKS / 1000);
    while left > 0 {
        let from = sys::tick();
        core::hint::spin_loop();
        // what is longer was the time of somebody who goes before this thread
        left = left.saturating_sub((sys::tick() - from).min(sys::TICKS / 100_000));
    }
}
fn work(who: Who, mut step: impl FnMut() -> Step) {
    while round(who, &mut step) {}
}
pub(crate) fn round(who: Who, step: impl FnOnce() -> Step) -> bool {
    if ENDING.load(Acquire) {
        return false;
    }
    crash::begins(who);
    #[cfg(debug_assertions)]
    may_hang(who);
    let next = step();
    crash::rests(who);
    if let Step::Wait(ms) = next {
        sys::wait(who, ms.min(LONG));
    }
    true
}
/// As `work`, and watches the others.
fn work_and_watch(who: Who, mut step: impl FnMut() -> Step) {
    let mut watch = crash::Watch::default();
    work(who, || {
        watch.look();
        match step() {
            Step::Wait(ms) => Step::Wait(ms.min(crash::Watch::EVERY_MS)),
            more => more,
        }
    })
}

pub struct Crew {
    voice: Thread<Voice>,
    feeder: Thread<()>,
    cook: Thread<()>,
    worker: Thread<bool>,
}
/// The core the worker really got, -1 as long as it has not begun
pub static WORKER_CORE: AtomicI32 = AtomicI32::new(-1);
pub struct Parts {
    pub feeder: Feeder,
    pub cook: Cook,
    pub voice: Voice,
    pub worker: Worker,
}
impl Crew {
    /// None: the system gives no threads or there is no memory for them, and the program cannot go on. Some of them may be at
    /// work already, so nothing may be taken apart.
    pub fn hire(p: Parts, is_new: bool, mono: bool, rate: Rate, wide: bool) -> Option<Crew> {
        let Parts { mut feeder, mut cook, voice, mut worker } = p;
        let voice = Thread::new(rank::VOICE, 0, 16 * KB, move || out::run(voice, rate, wide, mono))?;
        THREAD[Who::Voice as usize].store(voice.handle(), Release);
        let feeder = Thread::new(rank::FEEDER, 0, 48 * KB, move || {
            work_and_watch(Who::Feeder, || {
                let s = feeder.step();
                if UNPACKS.swap(false, AcqRel) {
                    settle(Who::Feeder);
                }
                back(Who::Feeder);
                s
            })
        })?;
        THREAD[Who::Feeder as usize].store(feeder.handle(), Release);
        // USAC speech + preroll uses up to 95 KB on the decoder side alone.
        let cook_stack = if is_new && ft_codec::LARGE_AUDIO_STACK { 224 * KB } else { 128 * KB };
        let cook = Thread::new(rank::COOK, if is_new { 2 } else { 0 }, cook_stack, move || {
            let mut since = sys::tick();
            work(Who::Cook, || {
                let made = cook.made();
                let step = || {
                    #[cfg(debug_assertions)]
                    slower(1);
                    (cook.step(), cook.made().wrapping_sub(made))
                };
                let s = gauge::cooks(is_new, || HURRY.load(Relaxed), step);
                hurry(cook.hurry());
                back(Who::Cook);
                if sys::tick() - since > IN_FRONT {
                    step_back();
                    since = sys::tick();
                }
                s
            })
        })?;
        THREAD[Who::Cook as usize].store(cook.handle(), Release);
        // Behind all others: of the first core of the old ones that is more than the quarter of the second that the system would lend
        // (docs/HARDWARE.md, chapter 1).
        let core = if is_new { 2 } else { 0 };
        let worker = Thread::new(rank::WORKER, core, 128 * KB, move || {
            // the emulator does not know this number
            WORKER_CORE.store(Some(sys::core()).filter(|n| (0..=3).contains(n)).unwrap_or(core), Relaxed);
            #[cfg(target_os = "horizon")]
            crate::pc::run(&mut worker, is_new);
            #[cfg(not(target_os = "horizon"))]
            work_and_watch(Who::Worker, || gauge::works(|| worker.step()));
            let until = sys::tick() + 12 * sys::TICKS;
            loop {
                let state = SAVE.load(Acquire);
                if state & READY != 0 {
                    if state != (READY | SOUND | DECODER) {
                        crash::did_not_end(state & SOUND != 0, state & DECODER != 0);
                    }
                    worker.finish();
                    return true;
                }
                if sys::tick() >= until {
                    return false;
                }
                sys::wait(Who::Worker, 100);
            }
        })?;
        WORKER.store(worker.handle(), Release);
        Some(Crew { voice, feeder, cook, worker })
    }
    /// Nobody may take the heaps apart until every thread, including the last writer, has ended.
    pub fn dismiss(self) -> bool {
        ENDING.store(true, Release);
        let silent = out::over(2000);
        // From here on nobody hurries.
        THREAD.iter().chain([&WORKER]).for_each(|t| t.store(0, Release));
        for t in [self.cook.handle(), self.feeder.handle(), self.worker.handle()] {
            sys::set_rank(t, rank::LAST)
        }
        for who in [Who::Feeder, Who::Cook, Who::Worker] {
            sys::wake(who);
        }
        let (mut cook, mut feeder, mut waited) = (Err(self.cook), Err(self.feeder), 0);
        // the card has been seen to stand still for 4.8 s, and Cook never asks it
        while waited < 2000 && cook.is_err() || waited < 8000 && feeder.is_err() {
            cook = turn(cook, &mut waited);
            feeder = turn(feeder, &mut waited);
        }
        let (cook, voice) = (cook.is_ok(), self.voice.over(1000).is_ok());
        if feeder.is_err() {
            return false;
        }
        // An unresponsive decoder must not prevent saving. Wait on the thread, never on the card.
        SAVE.store(READY | (SOUND * u32::from(silent && voice)) | (DECODER * u32::from(cook)), Release);
        sys::set_rank(self.worker.handle(), rank::COOK);
        sys::wake(Who::Worker);
        matches!(self.worker.over(8000), Ok(true)) && silent && cook && voice
    }
}
/// One after the other goes before the rest for a moment, so that who hangs does not keep the others from coming home.
fn turn<T: Send + 'static>(t: Result<T, Thread<T>>, waited: &mut u32) -> Result<T, Thread<T>> {
    const MS: u32 = 50;
    let t = match t {
        Err(t) => t,
        home => return home,
    };
    sys::set_rank(t.handle(), rank::COOK);
    let home = t.over(MS);
    if let Err(t) = &home {
        *waited += MS;
        sys::set_rank(t.handle(), rank::LAST);
    }
    home
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whether the sound is called short changes again after that: when the ring runs dry, with the next song, with a pause.
    #[test]
    fn who_hangs_stays_behind_until_the_step_is_over() {
        assert_eq!(fits(Who::Cook), rank::COOK);
        HURRY.store(true, Release);
        assert_eq!(fits(Who::Cook), rank::COOK_HURRY);
        for (who, own) in [(Who::Voice, rank::VOICE), (Who::Feeder, rank::FEEDER), (Who::Cook, rank::COOK_HURRY)] {
            behind(who);
            for how in [255, 0, 255] {
                hurry(how);
                assert_eq!(fits(who), rank::LAST, "it would stand in front of the pictures, HOME and POWER");
            }
            back(who);
            assert_eq!(fits(who), own);
        }
        hurry(0);
        assert_eq!(fits(Who::Cook), rank::COOK);
    }
}
