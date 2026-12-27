// SPDX-License-Identifier: GPL-3.0-only
//! The C edge (`csrc/sys.h`) as plain Rust. What a call may do, how long it takes and who may call it is written in
//! `docs/HARDWARE.md`, chapter 13.
use crate::lights::{self, Lamps, Lights};
use alloc::{boxed::Box, sync::Arc};
use core::cell::UnsafeCell;
use core::ffi::{c_char, c_int, c_void, CStr};
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct About {
    pub is_new: bool,
    pub flat: bool,
    pub lid: bool,
    pub mono: bool,
    /// CFG_Language, CFG_Region
    pub language: u8,
    pub region: u8,
    pub model: u8,
    pub one_light: bool,
    pub heap: u32,
    pub linear: u32,
}
impl About {
    /// The language it is set to, by its number in the settings
    pub fn tongue(&self) -> i32 {
        ft_shell::of_console(self.language, self.region) as i32 + 1
    }
}
/// What the hands do at this moment, as the console numbers it.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Raw {
    pub keys: u32,
    pub pad: [i16; 2],
    pub stick: [i16; 2],
    pub touch: [u16; 2],
    pub gravity: [i16; 3],
    pub depth: f32,
}
/// Who can be woken.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub enum Who {
    Voice,
    Feeder,
    Cook,
    Main,
    Worker,
    /// The main thread while it waits for the output to open or close
    Output,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Told {
    Away,
    Back,
    Asleep,
    Awake,
}

pub mod c {
    //! The declarations of `sys.h`, for this file, `card.rs`, `out.rs` and `crash.rs`.
    use super::*;
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct CardEntry {
        pub size: u64,
        pub name: [u16; 0x106],
        pub dir: u16,
    }
    #[repr(C)]
    #[derive(Default)]
    pub struct CardDir {
        card: u64,
        handle: u32,
    }
    pub const CARD_ENTRIES: usize = 32;
    pub const CARD_READ: u32 = 1;
    pub const CARD_WRITE: u32 = 2;
    pub const CARD_CREATE: u32 = 4;
    /// The card does not give the program file back yet.
    pub const ROM_LOST: c_int = -2;
    pub const DSP_PIECES: u32 = 12;
    pub const DSP_PIECE: usize = 640;
    pub const CSND_RING: usize = 8192;
    extern "C" {
        pub fn sys_open(told: extern "C" fn(c_int)) -> bool;
        pub fn sys_close();
        pub fn sys_abandon() -> !;
        pub fn sys_loop() -> bool;
        pub fn sys_may_draw() -> bool;
        pub fn sys_vblank();
        pub fn sys_say(words: *const c_char, language: u8);
        pub fn sys_sleep_allowed(on: bool);
        pub fn sys_fast(on: bool);
        pub fn sys_light(on: u32, off: u32) -> i32;
        pub fn sys_light_all() -> i32;
        pub fn sys_lit(reply: *mut crate::lights::Reply) -> i32;
        pub fn sys_console(c: *mut About);
        pub fn sys_installed() -> bool;
        pub fn sys_tick() -> u64;
        pub fn sys_clock() -> i64;
        pub fn sys_battery(charging: *mut bool) -> c_int;
        pub fn sys_lid() -> c_int;
        pub fn sys_headset() -> bool;
        pub fn sys_loud() -> c_int;
        pub fn sys_input(i: *mut Raw);
        pub fn sys_sensors(which: u32) -> u32;
        pub fn sys_wake(who: c_int);
        pub fn sys_wait(who: c_int, us: u32) -> bool;
        pub fn sys_pause(us: u32);
        pub fn sys_worked() -> u32;
        pub fn sys_worked_now() -> u32;
        pub fn sys_rests(begins: bool);
        pub fn sys_thread(
            run: extern "C" fn(*mut c_void),
            arg: *mut c_void,
            stack: u32,
            rank: c_int,
            core: c_int,
        ) -> *mut c_void;
        pub fn sys_thread_over(t: *mut c_void, ms: u32) -> bool;
        pub fn sys_priority(t: *mut c_void, rank: c_int);
        pub fn sys_core() -> c_int;
        pub fn sys_here(who: c_int);
        pub fn sys_where(who: c_int, to: *mut u32, room: u32) -> u32;
        pub fn sys_beats_missed() -> u32;
        pub fn sys_on_beat(f: extern "C" fn());
        #[cfg(debug_assertions)]
        pub fn sys_stop_beat();
        #[cfg(debug_assertions)]
        pub fn card_stop();
        #[cfg(debug_assertions)]
        pub fn sys_go_away(how: c_int);
        pub fn sys_thread_mark() -> u32;
        pub fn sys_untouched() -> u32;
        #[cfg(debug_assertions)]
        pub fn sys_heap(n: *mut u32);
        pub fn sys_linear_least() -> u32;
        pub fn sys_kept_old() -> u32;
        pub fn sys_stack_left(n: c_int) -> u32;
        pub fn sys_on_crash(tell: extern "C" fn(*const u32, c_int, u32, u32));
        #[cfg(target_os = "horizon")]
        pub fn sys_break() -> !;

        pub fn card_open(path: *const u16, n: u32, how: u32, file: *mut u32) -> i32;
        pub fn card_size(file: u32, size: *mut u64) -> i32;
        pub fn card_set_size(file: u32, size: u64) -> i32;
        pub fn card_read(file: u32, at: u64, to: *mut u8, n: u32, got: *mut u32) -> i32;
        pub fn card_write(file: u32, at: u64, from: *const u8, n: u32, last: bool) -> i32;
        pub fn card_close(file: u32) -> i32;
        pub fn card_make_dir(path: *const u16, n: u32) -> i32;
        pub fn card_remove(path: *const u16, n: u32) -> i32;
        pub fn card_rename(from: *const u16, n: u32, to: *const u16, m: u32) -> i32;
        pub fn card_free(bytes: *mut u64) -> i32;
        pub fn card_dir_open(path: *const u16, n: u32, dir: *mut CardDir) -> i32;
        pub fn card_dir_room() -> u32;
        pub fn card_dir_read(dir: *const CardDir, room: *mut u64, e: *mut CardEntry, got: *mut u32) -> i32;
        pub fn card_dir_close(dir: *const CardDir);
        pub fn rom_open() -> bool;
        pub fn rom_file(path: *const u8, size: *mut u32) -> c_int;
        pub fn rom_read(file: c_int, at: u32, to: *mut u8, n: u32) -> c_int;
        pub fn rom_close(file: c_int);

        pub fn dsp_open(rate: f32) -> i32;
        pub fn dsp_close();
        pub fn dsp_room() -> *mut [i16; 2];
        pub fn dsp_send(frames: u32, end: bool);
        pub fn dsp_dry() -> bool;
        pub fn dsp_waiting() -> u32;
        pub fn dsp_low(n: c_int);
        pub fn dsp_guard(on: bool);
        pub fn dsp_cut() -> bool;
        pub fn dsp_heard();
        pub fn dsp_empty() -> bool;
        pub fn dsp_longest() -> u32;
        pub fn csnd_open() -> i32;
        pub fn csnd_memory() -> *mut i16;
        pub fn csnd_flush(from: u32, frames: u32);
        pub fn csnd_start(timer: u32, t0: *mut u64, t1: *mut u64) -> i32;
        pub fn csnd_runs() -> c_int;
        pub fn csnd_close();

        pub fn memalign(align: usize, size: usize) -> *mut c_void;
        pub fn realloc(p: *mut c_void, size: usize) -> *mut c_void;
        pub fn free(p: *mut c_void);
        pub fn sbrk(more: isize) -> *mut c_void;
        pub static mut fake_heap_end: *mut u8;
        pub fn __malloc_lock(r: *mut c_void);
        pub fn __malloc_unlock(r: *mut c_void);
    }
}
use c::*;

// ---------------------------------------------------------------- time
/// Ticks of the system in one second, on every console at every speed
pub const TICKS: u64 = 268_111_856;
/// Ticks to microseconds: 10^6 / TICKS in 1/2^64. No division, which the processor does not have.
const US: u64 = ((1_000_000u128 << 64) / TICKS as u128) as u64;

/// Started from the HOME menu, not from the Homebrew Launcher
pub fn installed() -> bool {
    // only looks at what the start code has laid down
    unsafe { sys_installed() }
}
pub fn tick() -> u64 {
    // only reads a counter
    unsafe { sys_tick() }
}
pub fn us(ticks: u64) -> u64 {
    ((ticks as u128 * US as u128) >> 64) as u64
}
/// Milliseconds since 1970 by the clock of the console
pub fn clock() -> i64 {
    // only reads shared memory
    unsafe { sys_clock() }
}

// ---------------------------------------------------------------- waking and waiting
pub fn wake(who: Who) {
    // safe from every thread once `open` has made the events, and nothing runs before that
    unsafe { sys_wake(who as c_int) }
}
/// Until somebody wakes this one or the time is over. True if woken.
pub fn wait(who: Who, ms: u32) -> bool {
    // the C side takes microseconds; an hour is as good as for ever
    unsafe { sys_wait(who as c_int, ms.min(3_600_000) * 1000) }
}
pub fn pause(ms: u32) {
    unsafe { sys_pause(ms * 1000) }
}
/// How long the main thread has been at work, up to its last wait, in units of 2^`WORKED` ticks. Goes round after 17 minutes.
pub fn worked() -> u32 {
    // only reads a number
    unsafe { sys_worked() }
}
pub const WORKED: u32 = 6;
/// As `worked`, with the work that the main thread is at. For any thread.
pub fn works() -> u32 {
    // only reads numbers
    unsafe { sys_worked_now() }
}
/// As `worked`, up to this moment. For the main thread only.
pub fn worked_now() -> u32 {
    // as if it had waited for a moment
    unsafe {
        sys_rests(true);
        sys_rests(false);
    }
    worked()
}

// ---------------------------------------------------------------- threads
/// Ranks: a smaller number goes first. The system's own: 0x18 NDSP, 0x1A pictures, 0x30 the main thread, 0x31 HOME and sleep.
pub mod rank {
    pub const VOICE: i32 = 0x20;
    pub const FEEDER: i32 = 0x28;
    /// Cook when sound is short: before the pictures
    pub const COOK_HURRY: i32 = 0x2F;
    /// The worker for a moment, when the two after this one leave it nothing (`crew::share`). 0x31 is libctru's own.
    pub const WORKER_TURN: i32 = 0x32;
    pub const COOK: i32 = 0x33;
    pub const FILM: i32 = 0x34;
    /// The cameras, while a page looks through them: a few milliseconds for each picture
    pub const EYE: i32 = 0x35;
    /// Feeder while it unpacks: seconds of work, and only the worker can wait as long
    pub const UNPACK: i32 = 0x36;
    pub const WORKER: i32 = 0x37;
    /// Behind everybody: who hangs. Within one rank nobody gives way to another.
    pub const LAST: i32 = 0x3F;
}
/// A thread that gives something back at its end.
pub struct Thread<T> {
    t: *mut c_void,
    back: Arc<Slot<T>>,
}
// A page may have given up waiting long before shutdown. Even if the permanent crew has
// finished, ordinary libctru exit would then unmap the stack under an unconfirmed thread.
static LOST_THREAD: AtomicBool = AtomicBool::new(false);
pub fn lost_thread() -> bool {
    LOST_THREAD.load(Acquire)
}
impl<T> Drop for Thread<T> {
    fn drop(&mut self) {
        if !self.t.is_null() {
            LOST_THREAD.store(true, Release);
        }
    }
}
struct Slot<T>(UnsafeCell<Option<T>>);
// written by the thread before it ends, read by the owner after it has seen the end
unsafe impl<T: Send> Sync for Slot<T> {}
unsafe impl<T: Send> Send for Slot<T> {}

impl<T: Send + 'static> Thread<T> {
    /// On the first core if the system gives none on that one: then everything is slower, but it plays. None: no memory.
    pub fn new(rank: i32, core: i32, stack: u32, run: impl FnOnce() -> T + Send + 'static) -> Option<Self> {
        extern "C" fn enter(p: *mut c_void) {
            // the box that `new` gave away for this one call
            let run = unsafe { Box::from_raw(p.cast::<Box<dyn FnOnce()>>()) };
            plain_numbers();
            run()
        }
        let back = Arc::new(Slot(UnsafeCell::new(None)));
        let there = back.clone();
        let job: Box<dyn FnOnce()> = Box::new(move || {
            let v = run();
            // nobody else looks before this thread has ended
            unsafe { *there.0.get() = Some(v) }
        });
        let p = Box::into_raw(Box::new(job));
        // `enter` takes `p`; the thread owns everything it touches
        let mut t = unsafe { sys_thread(enter, p.cast(), stack, rank, core) };
        if t.is_null() && core != 0 {
            t = unsafe { sys_thread(enter, p.cast(), stack, rank, 0) };
        }
        if t.is_null() {
            // no thread was made, so the box is still ours
            drop(unsafe { Box::from_raw(p) });
            return None;
        }
        Some(Thread { t, back })
    }
    /// What the thread gave back, or the thread itself if it did not end in time.
    pub fn over(mut self, ms: u32) -> Result<T, Self> {
        // `t` is given to no other call after it said yes
        if !unsafe { sys_thread_over(self.t, ms) } {
            return Err(self);
        }
        self.t = core::ptr::null_mut();
        // the thread has ended, so this is the only one who looks
        let v = unsafe { (*self.back.0.get()).take() };
        Ok(v.expect("to leave this was the last act of the thread"))
    }
    /// Good for changing its rank as long as the thread has not been seen to end
    pub fn handle(&self) -> usize {
        self.t as usize
    }
}
pub fn set_rank(thread: usize, rank: i32) {
    // `thread` comes from `Thread::handle`, and threads are taken apart only after everybody who knows it has ended
    unsafe { sys_priority(thread as *mut c_void, rank) }
}
/// This thread begins a piece of work.
pub fn here(who: Who) {
    // only writes down where its stack is
    unsafe { sys_here(who as c_int) }
}
/// What `who` is at, seen from another thread: its last order to a service, then places in the program. Returns how many.
pub fn whereabouts(who: Who, to: &mut [u32]) -> usize {
    unsafe { sys_where(who as c_int, to.as_mut_ptr(), to.len() as u32) as usize }
}
/// For tests: the screens tell no more when they begin a picture.
#[cfg(debug_assertions)]
pub fn stop_beat() {
    unsafe { sys_stop_beat() }
}
/// For tests: HOME is pressed (1), or the console falls asleep (2), and two seconds later all is as before.
#[cfg(debug_assertions)]
pub fn go_away(how: i32) {
    // the main thread does it at its next look at the system
    unsafe { sys_go_away(how) }
}
/// `f` is called with every picture of the upper screen, by a thread that goes before all of ours. It has to be short.
pub fn on_beat(f: extern "C" fn()) {
    unsafe { sys_on_beat(f) }
}
/// Pictures of the screens that did not begin in time, since the start
pub fn beats_missed() -> u32 {
    unsafe { sys_beats_missed() }
}
/// The core this thread runs on
pub fn core() -> i32 {
    unsafe { sys_core() }
}
/// Different for every living thread
pub fn mark() -> u32 {
    unsafe { sys_thread_mark() }
}
/// Memory that nobody has ever asked for
pub fn untouched() -> u32 {
    unsafe { sys_untouched() }
}
/// How often gsp refused to forget old pictures; the second way was taken then
pub fn kept_old() -> u32 {
    unsafe { sys_kept_old() }
}
/// The least that was ever left of the memory for the chips
pub fn chips_least() -> u32 {
    unsafe { sys_linear_least() }
}
/// Ordinary memory: bytes in use, bytes in holes between them, number of holes. Only in builds with checks.
#[cfg(debug_assertions)]
pub fn heap() -> [u32; 3] {
    let mut n = [0; 3];
    unsafe { sys_heap(n.as_mut_ptr()) };
    n
}
/// Least untouched bytes across all sessions, by starting rank. Minus one before the first session.
pub fn stacks_left() -> [i32; 7] {
    let jobs = [0, rank::VOICE, rank::FEEDER, rank::COOK, rank::WORKER, rank::FILM, rank::EYE];
    jobs.map(|n| unsafe { c::sys_stack_left(n) as i32 })
}
/// Floating point as the compiler expects it: nearest value, tiny numbers are 0 (they would need help from a program that is
/// not there), no vectors, no traps.
pub fn plain_numbers() {
    #[cfg(target_os = "horizon")]
    // changes nothing but the way this thread calculates
    unsafe {
        core::arch::asm!("vmsr fpscr, {}", in(reg) 0x0300_0000u32)
    }
}

// ---------------------------------------------------------------- the main thread's own calls
/// Only the main thread has one: these calls keep things in the C side that nobody guards.
pub struct System {
    pub about: About,
    pub lights: Lights,
    fast: bool,
    sensors: u8,
    may_sleep: bool,
}
static TOLD: AtomicUsize = AtomicUsize::new(0);
type Tell<'a> = &'a mut dyn FnMut(&mut System, Told);

impl System {
    pub fn open() -> Option<System> {
        // called once, by `main`, before anything else
        if !unsafe { sys_open(told) } {
            return None;
        }
        let mut about = About::default();
        unsafe {
            sys_console(&mut about);
            // the console sleeps only when `run` has put the sound away
            sys_sleep_allowed(false);
        }
        ft_shell::console_language(about.language);
        Some(System { about, lights: Lights::new(about.one_light), fast: false, sensors: 0, may_sleep: false })
    }
    /// Gives everything back. All threads have ended and the renderer is closed.
    pub fn close(self) {
        // A page can also join its last thread in its destructor.
        if lost_thread() {
            self.abandon();
        }
        unsafe { sys_close() }
    }
    /// The end when something still hangs.
    pub fn abandon(self) -> ! {
        unsafe { sys_abandon() }
    }
    /// Lets the system have its say; `tell` hears of HOME and sleep while it is still in there. False: the program has to end.
    pub fn turn(&mut self, tell: Tell) -> bool {
        let mut both: (&mut System, Tell) = (self, tell);
        // `told` is only called from inside sys_loop, by this thread, so the pointer is good for as long as it can be used
        TOLD.store(&raw mut both as usize, Relaxed);
        let on = unsafe { sys_loop() };
        TOLD.store(0, Relaxed);
        on
    }
    pub fn may_draw(&self) -> bool {
        unsafe { sys_may_draw() }
    }
    /// Until the next picture begins. Without the right to draw nobody would ever say so.
    pub fn next_picture(&self) {
        if self.may_draw() {
            unsafe { sys_vblank() }
        }
    }
    /// For the few cases in which there are no screens of our own.
    pub fn say(&mut self, words: &CStr) {
        unsafe { sys_say(words.as_ptr(), self.about.language) }
    }
    pub fn may_sleep(&mut self, on: bool) {
        if on != self.may_sleep {
            self.may_sleep = on;
            unsafe { sys_sleep_allowed(on) }
        }
    }
    pub fn fast(&mut self, on: bool) {
        if on != self.fast {
            self.fast = on;
            unsafe { sys_fast(on) }
        }
    }
    /// Which screens shall be lit. Every time round, and never waits.
    pub fn light(&mut self, which: u8, now: u64) {
        self.lights.turn(which, now, &mut Screens)
    }
    pub fn tilting(&self) -> bool {
        self.sensors & 1 != 0
    }
    pub fn sensors(&mut self, which: u8) -> bool {
        if which != self.sensors {
            // SAFETY: only the main thread changes the sensors. HID can refuse either one independently.
            self.sensors = unsafe { sys_sensors(which.into()) } as u8;
        }
        self.sensors == which
    }
    /// HOME would show nothing on dark screens, and nobody else would know that they are dark. The faster clock is not for it.
    /// Separate accepted requests from a verified handoff.
    pub fn home_ready(&mut self) -> lights::Outcome {
        self.sensors(0);
        self.fast(false);
        self.lights.both(&mut Screens, crate::os::millis, || pause(5))
    }
    /// The console falls asleep. It puts the lights out itself and lights them again when it wakes, but only those that it knows
    /// to be on. Nothing comes true under a closed lid, so nobody waits for it.
    pub fn sleeps(&mut self) {
        self.sensors(0);
        self.fast(false);
        self.lights.sleep(crate::os::millis(), &mut Screens);
    }
    pub fn input(&mut self) -> Raw {
        let mut r = Raw::default();
        unsafe { sys_input(&mut r) };
        r
    }
    /// None: the console does not say
    pub fn lid_closed(&self) -> Option<bool> {
        match unsafe { sys_lid() } {
            0 => Some(true),
            1 => Some(false),
            _ => None,
        }
    }
    pub fn battery(&self) -> Option<(u8, bool)> {
        let mut charging = false;
        let level = unsafe { sys_battery(&mut charging) };
        (level >= 0).then_some((level.min(5) as u8, charging))
    }
    /// The volume slider, 0 to 63
    pub fn volume(&self) -> Option<u8> {
        u8::try_from(unsafe { sys_loud() }).ok()
    }
}
extern "C" fn told(what: c_int) {
    let p = TOLD.load(Relaxed) as *mut (&mut System, Tell);
    let what = [Told::Away, Told::Back, Told::Asleep, Told::Awake].get((what - 1) as usize);
    // set by `turn` for the time it waits in sys_loop, which is where this is called from
    if let (Some(&what), Some((s, tell))) = (what, unsafe { p.as_mut() }) {
        if matches!(what, Told::Back | Told::Awake) {
            s.lights.forget(crate::os::millis());
        }
        tell(s, what)
    }
}
/// The real ones
struct Screens;
impl Lamps for Screens {
    fn order(&mut self, on: u8, off: u8) -> i32 {
        unsafe { sys_light(on.into(), off.into()) }
    }
    fn whole(&mut self) -> i32 {
        unsafe { sys_light_all() }
    }
    fn say(&mut self, reply: &mut lights::Reply) -> Option<(u8, i32)> {
        // SAFETY: Reply has the C layout of SysLcdReply and the call retains no pointer.
        let said = unsafe { sys_lit(reply) };
        u8::try_from(said).ok().map(|s| (s, reply.result))
    }
}
/// The headphones, as the console reports them at this moment. From every thread.
pub fn headset() -> bool {
    // reads one byte of shared memory
    unsafe { sys_headset() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[no_mangle]
    extern "C" fn sys_kept_old() -> u32 {
        2
    }

    static TRIED: AtomicUsize = AtomicUsize::new(0);
    #[no_mangle]
    extern "C" fn sys_sensors(which: u32) -> u32 {
        if TRIED.fetch_add(1, Relaxed) == 0 {
            which & !1
        } else {
            which
        }
    }

    #[test]
    fn a_refused_accelerometer_is_tried_again() {
        let mut s =
            System { about: About::default(), lights: Lights::new(false), fast: false, sensors: 0, may_sleep: false };
        s.sensors(3);
        assert_eq!(s.sensors, 2);
        assert!(!s.tilting());
        s.sensors(3);
        assert_eq!(s.sensors, 3);
        assert!(s.tilting());
        s.sensors(3);
        assert_eq!(TRIED.load(Relaxed), 2);
        s.sensors(0);
        assert_eq!(s.sensors, 0);
        assert!(!s.tilting());
    }

    #[test]
    fn only_a_discarded_unjoined_thread_requires_abandoning_the_heaps() {
        let t = Thread::new(rank::EYE, 0, 24 * 1024, || 17).unwrap();
        assert_eq!(t.over(1000).ok(), Some(17));
        assert!(!lost_thread());
        // Stand-in for the Err returned on timeout. Dropping it must not touch the handle.
        let pending = Thread::<()> { t: core::ptr::dangling_mut(), back: Arc::new(Slot(UnsafeCell::new(None))) };
        assert!(!lost_thread());
        drop(pending);
        assert!(LOST_THREAD.swap(false, AcqRel));
    }
}
