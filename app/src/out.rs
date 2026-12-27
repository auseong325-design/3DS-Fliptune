// SPDX-License-Identifier: GPL-3.0-only
//! The thread of the sound. It owns the output of the console, NDSP or CSND, and nobody else touches it: the others leave a wish
//! and wake it. Between opening and closing it does nothing but ask `Voice` for the next moment and hand it on.
use crate::look::{count, LOOK};
use crate::ring::Ring;
use crate::sys::{self, c, Who};
use crate::{crash, crew};
use crate::{gauge, heap};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::*};
use ft_dsp::Rate;
use ft_engine::Voice;

const SHUT: u8 = 0;
const OPEN: u8 = 1;
const OVER: u8 = 2;

/// What the main thread wants, and how it is
static WANT: AtomicU8 = AtomicU8::new(SHUT);
static IS: AtomicU8 = AtomicU8::new(SHUT);
// aptDspSleep runs before the application hears of sleep. Closing the handle in that interval
// makes libctru panic on wake. The NDSP hook covers both ends, including reinitialisation.
static DSP_ASLEEP: AtomicBool = AtomicBool::new(false);
#[cfg(target_os = "horizon")]
#[no_mangle]
pub extern "C" fn ft_dsp_suspend(asleep: bool) {
    DSP_ASLEEP.store(asleep, Release);
    if !asleep {
        sys::wake(Who::Voice);
    }
}
/// Also check for shutdown if the console never notifies us of a wake.
fn wait_for_dsp() {
    while DSP_ASLEEP.load(Acquire) && WANT.load(Acquire) != OVER {
        doze(100);
    }
}
/// Nobody looks and nobody presses anything: long pieces, few awakenings
static CALM: AtomicBool = AtomicBool::new(false);
/// Fall silent without asking when the headphones come out
static GUARD: AtomicBool = AtomicBool::new(false);
/// It has done so, and waits until the main thread has settled what happens now
static CUT: AtomicBool = AtomicBool::new(false);

/// For the trouble log: why NDSP and CSND did not open or did not go on, pieces that ran out, the longest time between two
/// frames of the DSP in ms, new starts
pub static REFUSED: [AtomicI32; 2] = [const { AtomicI32::new(0) }; 2];
pub static DRY: AtomicU32 = AtomicU32::new(0);
pub static LONGEST: AtomicU32 = AtomicU32::new(0);
pub static AGAIN: AtomicU32 = AtomicU32::new(0);
/// Beside the numbers of the system: it has opened, but takes no sound
const MUTE: i32 = -5;

/// For tests: milliseconds that somebody else keeps the processor
#[cfg(debug_assertions)]
static HOLD: AtomicU32 = AtomicU32::new(0);
#[cfg(debug_assertions)]
pub fn hold(ms: u32) {
    HOLD.store(ms, Relaxed)
}

/// What the thread is at, and since when, in 256 ticks. Only while it opens or closes does it depend on others; `crash::Watch`
/// writes down where exactly it stands.
static STEP: AtomicU8 = AtomicU8::new(0);
static SINCE: AtomicU32 = AtomicU32::new(0);
const STEPS: [&str; 5] = ["", "opening ndsp", "opening csnd", "closing ndsp", "closing csnd"];
fn step(to: usize) {
    SINCE.store((sys::tick() >> 8) as u32, Relaxed);
    STEP.store(to as u8, Release);
    if to > 0 {
        crash::begins(Who::Voice)
    } else {
        crash::rests(Who::Voice)
    }
}
/// For the main thread: the thread of the sound has been waiting for the console much longer than it ever should, and at what.
/// Told once for each time.
pub fn stuck() -> Option<&'static str> {
    let at = STEP.load(Acquire);
    let since = ((sys::tick() >> 8) as u32).wrapping_sub(SINCE.load(Relaxed));
    let long = at != 0 && since as u64 > (5 * sys::TICKS) >> 8;
    (long && STEP.compare_exchange(at, 0, AcqRel, Relaxed).is_ok()).then(|| STEPS[at as usize])
}

/// Sleeps, for `crash::Watch` as well. True: somebody has called.
fn doze(ms: u32) -> bool {
    crash::rests(Who::Voice);
    crew::back(Who::Voice);
    sys::wait(Who::Voice, ms)
}

// ---------------------------------------------------------------- for the main thread
pub fn open() {
    if WANT.swap(OPEN, AcqRel) != OPEN {
        sys::wake(Who::Voice)
    }
}
/// Silence, and the output back to the console. Done when `is_shut`, which takes 0.05 to 0.2 s; the main thread is woken then.
pub fn close() {
    if WANT.swap(SHUT, SeqCst) == OPEN {
        sys::wake(Who::Voice)
    }
}
/// As `close`, but waits for it. False if it did not get there in time.
pub fn shut(ms: u64) -> bool {
    close();
    wait_shut(ms)
}
/// As `shut`, for good: the thread ends.
pub fn over(ms: u64) -> bool {
    WANT.store(OVER, SeqCst);
    wait_shut(ms)
}
fn wait_shut(ms: u64) -> bool {
    sys::wake(Who::Voice);
    let end = sys::tick() + ms * sys::TICKS / 1000;
    while IS.load(SeqCst) != SHUT {
        if sys::tick() > end {
            return false;
        }
        sys::wait(Who::Output, 20);
    }
    true
}
pub fn is_shut() -> bool {
    IS.load(SeqCst) == SHUT
}
pub fn calm(on: bool) {
    if CALM.swap(on, AcqRel) != on {
        sys::wake(Who::Voice)
    }
}
pub fn guard(on: bool) {
    if GUARD.swap(on, AcqRel) != on {
        sys::wake(Who::Voice)
    }
}
/// The headphones came out and the sound was cut off. `heard` lets it go on.
pub fn cut() -> bool {
    CUT.load(Acquire)
}
pub fn heard() {
    if CUT.swap(false, AcqRel) {
        sys::wake(Who::Voice)
    }
}

// ---------------------------------------------------------------- the two devices
enum Device {
    /// Frames in one piece while pieces are short: what the DSP takes in one of its frames. And so many of them in hand: one
    /// more each time they were not enough.
    Dsp {
        piece: u32,
        ahead: u32,
    },
    Csnd(Ring),
}
/// Between the queue and the ear the DSP keeps one or two frames of 160.
const ON_THE_WAY: u32 = 240;
/// 29 ms, by which every press is heard later; this thread may come 20 ms too late, and after some holes 44. The check that never
/// ran out on the consoles had between 47 and 62 in hand.
const AHEAD: u32 = 6;

impl Device {
    fn open(wide: bool, rate: Rate, mono: bool) -> Result<Device, i32> {
        if wide {
            return Ring::open(rate, mono).map(Device::Csnd);
        }
        // this thread is the only one that calls the functions of out.c, here and below
        match unsafe { c::dsp_open(rate.f64() as f32) } {
            rc if rc < 0 => Err(rc),
            _ => Ok(Device::Dsp { piece: (rate.f64() * 160.0 / Rate::NDSP.f64() + 0.99) as u32, ahead: AHEAD }),
        }
    }
    fn close(self) {
        match self {
            Device::Dsp { .. } => unsafe { c::dsp_close() },
            Device::Csnd(r) => r.close(),
        }
    }
    /// Has there been a hole since the last time, or can it not be avoided any more?
    fn dry(&mut self) -> bool {
        match self {
            // The DSP itself says so. What waits here does not tell: it has read one or two frames more than it says it plays.
            Device::Dsp { .. } => unsafe { c::dsp_dry() },
            Device::Csnd(r) => r.short(),
        }
    }
    /// It ran out.
    fn more(&mut self) {
        match self {
            Device::Dsp { ahead, .. } => *ahead = (*ahead + 1).min(c::DSP_PIECES),
            Device::Csnd(r) => r.more(),
        }
    }
    /// Fills up what is missing. False: from here on there is only silence.
    fn feed(&mut self, voice: &mut Voice, calm: bool) -> bool {
        match self {
            &mut Device::Dsp { piece, ahead } => {
                let (piece, ahead) = if calm { (c::DSP_PIECE as u32, 7) } else { (piece, ahead) };
                let ahead = ahead * piece;
                loop {
                    let waiting = self.waiting();
                    if waiting >= ahead {
                        return true;
                    }
                    let p = unsafe { c::dsp_room() };
                    if p.is_null() {
                        return true;
                    }
                    // The first one is long. The DSP begins as soon as it has something, and if the next one is not there after
                    // one of its frames there is a hole.
                    let piece = if waiting < 2 * piece { (3 * piece).min(c::DSP_PIECE as u32) } else { piece };
                    // room for DSP_PIECE pairs that belongs to this thread until `dsp_send`
                    let on = voice.fill(unsafe { core::slice::from_raw_parts_mut(p, piece as usize) });
                    unsafe { c::dsp_send(piece, !on) };
                    if !on {
                        return false;
                    }
                }
            }
            Device::Csnd(r) => r.feed(voice, calm),
        }
    }
    /// Frames that were handed on and not yet played
    fn waiting(&self) -> u32 {
        match self {
            Device::Dsp { .. } => unsafe { c::dsp_waiting() },
            Device::Csnd(r) => r.waiting(),
        }
    }
    /// Frames that the ear has not heard yet
    fn late(&self) -> u32 {
        match self.waiting() {
            0 => 0,
            n if matches!(self, Device::Dsp { .. }) => n + ON_THE_WAY,
            n => n,
        }
    }
    /// Sleeps until more is needed. False: this device has stopped working.
    fn rest(&mut self, calm: bool, guard: bool) -> bool {
        match self {
            Device::Dsp { ahead, .. } => {
                // Counted with the one that is over. Then it may take 20 ms until the next one comes, and 34 on dark screens.
                unsafe { c::dsp_low(if calm { 3 } else { *ahead as i32 }) };
                LONGEST.fetch_max(unsafe { c::dsp_longest() }, Relaxed);
                let before = self.waiting();
                // less than 0.16 s are in hand, so somebody calls long before that; if not, does the DSP take anything at all?
                // Twice, for the menu of Luma3DS stops all threads but not the clock, and after it we are the first to go on.
                (0..2).any(|_| doze(160) || self.waiting() < before)
            }
            Device::Csnd(r) => {
                // the answer may take its time: asked while the ring is full
                let runs = r.runs();
                // nobody tells when it runs low, and nobody but us watches the headphones
                doze(if calm && !guard { 40 } else { 5 });
                runs
            }
        }
    }
    /// Sleeps until somebody wants something, and looks from time to time whether a call was lost. The silence is on its way
    /// already.
    fn sleep(&mut self, voice: &mut Voice) {
        if let Device::Dsp { .. } = self {
            unsafe { c::dsp_low(-1) }
        }
        loop {
            voice.late(self.late());
            let busy = match self {
                Device::Dsp { .. } => self.waiting() > 0,
                Device::Csnd(r) => !r.tidy(),
            };
            if doze(if busy { 20 } else { 2_000 }) || !busy && voice.expects() {
                return;
            }
            crew::let_by()
        }
    }
    /// Has the sound just been cut off because the headphones came out?
    fn came_out(&mut self, guard: bool) -> bool {
        match self {
            Device::Dsp { .. } => {
                let cut = unsafe { c::dsp_cut() };
                unsafe { c::dsp_guard(guard && !cut) };
                cut
            }
            Device::Csnd(_) => guard && !sys::headset(),
        }
    }
    /// Throws away what waits. False: the device does not answer.
    fn empty(&mut self) -> bool {
        match self {
            Device::Dsp { .. } => unsafe { c::dsp_empty() },
            Device::Csnd(r) => {
                r.empty();
                true
            }
        }
    }
    fn heard(&mut self) {
        if let Device::Dsp { .. } = self {
            unsafe { c::dsp_heard() }
        }
    }
}

// ---------------------------------------------------------------- the thread
/// Runs until `over`. `wide`: CSND first, NDSP if that does not work; otherwise the other way round. Both take every rate.
pub fn run(mut voice: Voice, rate: Rate, wide: bool, mono: bool) -> Voice {
    // Is it the turn of the second choice? And has the first one ever worked?
    let (mut second, mut good) = (false, false);
    loop {
        crew::let_by();
        wait_for_dsp();
        match WANT.load(Acquire) {
            OPEN => {}
            want => {
                if IS.swap(SHUT, AcqRel) != SHUT {
                    // it may have been refused only for a moment, after HOME or sleep
                    second &= !good;
                    sys::wake(Who::Output);
                    sys::wake(Who::Main);
                }
                if want == OVER {
                    return voice;
                }
                doze(2_000);
                continue;
            }
        }
        if cut() {
            doze(100);
            continue;
        }
        // Pair with close/is_shut: a request withdrawn before the main thread saw this
        // reservation must not open the DSP after sleep has already been allowed.
        IS.store(OPEN, SeqCst);
        if WANT.load(SeqCst) != OPEN {
            continue;
        }
        let which = (wide != second) as usize;
        step(1 + which);
        let device = Device::open(which == 1, rate, mono);
        step(0);
        match device {
            Ok(d) => {
                let since = sys::tick();
                heap::never_here(true);
                let (d, works) = play(d, &mut voice);
                heap::never_here(false);
                wait_for_dsp();
                step(3 + which);
                d.close();
                step(0);
                let lasted = sys::tick() - since >= 2 * sys::TICKS;
                good |= lasted && !second;
                if !works {
                    REFUSED[which].store(MUTE, Relaxed);
                    AGAIN.fetch_add(1, Relaxed);
                    // one that opens and does not play is no better than one that does not open
                    second ^= !lasted;
                }
            }
            Err(rc) => {
                REFUSED[which].store(rc, Relaxed);
                second = !second;
                doze(500);
            }
        }
    }
}
/// Plays until the main thread wants the output closed, or until the device stops working (false).
fn play(mut d: Device, voice: &mut Voice) -> (Device, bool) {
    let mut silent = true;
    loop {
        wait_for_dsp();
        crash::begins(Who::Voice);
        #[cfg(debug_assertions)]
        crew::may_hang(Who::Voice);
        let (calm, guard) = (CALM.load(Acquire), GUARD.load(Acquire));
        if WANT.load(Acquire) != OPEN {
            // Shutdown can interrupt wait_for_dsp. A sleeping DSP cannot play the fade.
            if !DSP_ASLEEP.load(Acquire) {
                farewell(&mut d, voice);
            }
            return (d, true);
        }
        if d.came_out(guard) {
            GUARD.store(false, Release);
            CUT.store(true, Release);
            sys::wake(Who::Main);
            if !d.empty() {
                return (d, false);
            }
            voice.late(0);
            // the main thread asks the rules; whatever they say, the next moment of sound comes after it
            while cut() && WANT.load(Acquire) == OPEN {
                doze(100);
                crew::let_by();
            }
            d.heard();
            silent = true;
            continue;
        }
        #[cfg(debug_assertions)]
        match HOLD.swap(0, Relaxed) {
            0 => {}
            ms => sys::pause(ms),
        }
        if d.dry() && !silent {
            DRY.fetch_add(1, Relaxed);
            count(&LOOK.gaps);
            d.more();
        }
        silent = !gauge::fills(|| d.feed(voice, calm));
        crew::hurry(voice.hurry());
        crew::share();
        crew::let_by();
        if silent {
            d.sleep(voice);
        } else {
            voice.late(d.late());
            // A DSP under the control of the system cannot consume the next buffer.
            if !d.rest(calm, guard) && !DSP_ASLEEP.load(Acquire) {
                return (d, false);
            }
        }
    }
}
/// The rules have most likely stopped the music by now. Its short fade and what was handed on before are still played, so that
/// the output closes in silence and not with a click. On dark screens the fade comes behind 0.14 s of long pieces.
fn farewell(d: &mut Device, voice: &mut Voice) {
    let end = sys::tick() + sys::TICKS / 4;
    while sys::tick() < end && d.feed(voice, false) {
        d.rest(false, false);
    }
    while sys::tick() < end && d.waiting() > 0 {
        sys::pause(2);
    }
    voice.late(0);
}
