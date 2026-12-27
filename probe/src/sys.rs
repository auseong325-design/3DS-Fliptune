// SPDX-License-Identifier: GPL-3.0-only
//! The C edge (csrc/plat.h, csrc/gpu.c, codec/dec.h) and what a program without `std` has to bring itself.
#![allow(dead_code)]
use alloc::boxed::Box;
use core::alloc::{GlobalAlloc, Layout};
use core::ffi::{c_char, c_int, c_void};
use core::{
    cell::UnsafeCell,
    sync::atomic::{AtomicU32, Ordering::*},
};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SysInfo {
    pub model: i32,
    pub region: i32,
    pub language: i32,
    pub is_new: i32,
    pub homebrew: i32,
    pub memtype: i32,
    pub kernel: u32,
    pub luma: u32,
    pub runflags: u32,
    pub app_total: u32,
    pub app_free: u32,
    pub linear_free: u32,
    pub vram_free: u32,
    pub heap_block: u32,
    pub linear_block: u32,
    pub battery: i32,
    pub charging: i32,
    pub wifi: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AptLog {
    pub suspend: u32,
    pub restore: u32,
    pub sleep: u32,
    pub wakeup: u32,
    pub exit: u32,
    pub t_restore: u64,
    pub t_wakeup: u64,
    pub t_suspend: u64,
    pub t_sleep: u64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct GpuJob {
    pub views: i32,
    pub copies: i32,
    pub layers: i32,
    pub wide: i32,
}

#[rustfmt::skip]
extern "C" {
    pub fn p_init(leaving: extern "C" fn()) -> bool; pub fn p_exit(); fn p_abandon() -> !; fn p_loop() -> bool; pub fn p_gone() -> bool; fn p_thread_id() -> u32; pub fn p_sysinfo(s: *mut SysInfo); pub fn p_aptlog(a: *mut AptLog);
    pub fn p_tick() -> u64; pub fn p_sleep_us(us: u32); pub fn p_keys() -> u32; pub fn p_touch(x: *mut c_int, y: *mut c_int) -> bool;
    pub fn p_headset() -> c_int; pub fn p_lid() -> c_int; pub fn p_volume() -> c_int; pub fn p_slider() -> f32;
    pub fn p_speedup(on: bool); pub fn p_allow_sleep(on: bool); pub fn p_allow_home(on: bool); pub fn p_light(on: bool) -> bool;
    pub fn p_core1(percent: c_int) -> c_int; pub fn p_core_id() -> c_int; pub fn p_clock(out: *mut u8);
    pub fn p_thread(f: extern "C" fn(*mut c_void), arg: *mut c_void, stack: u32, prio: c_int, core: c_int) -> *mut c_void; pub fn p_join(t: *mut c_void, ms: u32) -> bool; pub fn p_prio() -> c_int; pub fn p_set_prio(prio: c_int);
    pub fn p_linear(size: u32) -> *mut c_void; pub fn p_linear_free(p: *mut c_void); pub fn p_flush(p: *const c_void, size: u32);
    pub fn p_open(path: *const c_char, mode: *const c_char) -> *mut c_void; pub fn p_read(f: *mut c_void, b: *mut u8, n: u32) -> c_int; pub fn p_write(f: *mut c_void, b: *const u8, n: u32) -> c_int; pub fn p_seek(f: *mut c_void, pos: u32) -> bool; pub fn p_close(f: *mut c_void) -> bool;
    pub fn p_mkdir(p: *const c_char) -> bool; pub fn p_remove(p: *const c_char) -> bool; pub fn p_rename(a: *const c_char, b: *const c_char) -> bool; pub fn p_exists(p: *const c_char) -> bool;
    pub fn p_blit(screen: c_int, px: *const u16, w: c_int, h: c_int);
    pub fn p_ndsp_open() -> i32; pub fn p_ndsp_start(frames: c_int, count: c_int) -> bool; pub fn p_ndsp_free() -> c_int; pub fn p_ndsp_buf(i: c_int) -> *mut i16; pub fn p_ndsp_queue(i: c_int, frames: c_int); pub fn p_ndsp_waiting() -> c_int; pub fn p_ndsp_wait(us: u32) -> bool;
    pub fn p_ndsp_frames() -> u32; pub fn p_ndsp_dropped() -> u32; pub fn p_ndsp_stop() -> bool; pub fn p_ndsp_close(); pub fn p_ndsp_load(now: *mut f32, peak: *mut f32) -> i32;
    pub fn p_csnd_open(channels: *mut u32) -> i32; pub fn p_csnd_start(l: *const i16, r: *const i16, frames: u32, timer: u32, t0: *mut u64, t1: *mut u64) -> i32; pub fn p_csnd_playing() -> c_int; pub fn p_csnd_stop() -> bool; pub fn p_csnd_close();
    pub fn p_mic_open(size: u32, gain: c_int) -> i32; pub fn p_mic_start() -> i32; pub fn p_mic_stop(d: *mut *const i16) -> c_int; pub fn p_mic_close();
    pub fn g_open(mesh: *const c_void, len: u32) -> bool; pub fn g_mode(stereo: c_int, wide: c_int, half: c_int); pub fn g_bottom(px: *const u16); pub fn g_frame(j: *const GpuJob, turn: f32, cpu: *mut f32, gpu: *mut f32); pub fn g_tris(j: *const GpuJob) -> c_int; pub fn g_close();
    pub fn dec_open(codec: c_int, rate: c_int, channels: c_int, extra: *const u8, len: c_int, err: *mut c_int) -> *mut c_void; pub fn dec_packet(d: *mut c_void, p: *const u8, len: c_int, out: *mut i32, max: c_int, rate: *mut c_int) -> c_int; pub fn dec_flush(d: *mut c_void); pub fn dec_close(d: *mut c_void); pub fn dec_versions() -> *const c_char;
    fn memalign(align: usize, size: usize) -> *mut c_void; fn free(p: *mut c_void); fn exit(code: c_int) -> !;
}

struct Newlib;
unsafe impl GlobalAlloc for Newlib {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        memalign(l.align().max(8), l.size()) as *mut u8
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        free(p as *mut c_void)
    }
}
#[global_allocator]
static HEAP: Newlib = Newlib;

/// Which thread runs `main`: the only one that may draw, write to the card or end the program.
static MAIN: AtomicU32 = AtomicU32::new(0);
pub fn i_am_main() {
    MAIN.store(unsafe { p_thread_id() }, Relaxed)
}
/// What a helper thread said when it broke: written without asking for memory, read by the main thread at its next step.
struct Last(UnsafeCell<([u8; 200], usize)>, AtomicU32);
unsafe impl Sync for Last {}
static LAST: Last = Last(UnsafeCell::new(([0; 200], 0)), AtomicU32::new(0));
impl core::fmt::Write for &Last {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let (b, n) = unsafe { &mut *self.0.get() };
        for c in s.bytes() {
            if *n < b.len() {
                b[*n] = c;
                *n += 1
            }
        }
        Ok(())
    }
}
/// Called by the main thread between its own steps: a broken helper ends the check there, not in the middle of a picture.
pub fn check_helpers() {
    if LAST.1.load(Acquire) == 2 {
        LAST.1.store(3, Relaxed);
        let (b, n) = unsafe { &*LAST.0.get() };
        panic!("{}", alloc::string::String::from_utf8_lossy(&b[..*n]))
    }
}

#[panic_handler]
fn panic(i: &core::panic::PanicInfo) -> ! {
    if unsafe { p_thread_id() } != MAIN.load(Relaxed) {
        if LAST.1.compare_exchange(0, 1, AcqRel, Relaxed).is_ok() {
            let _ = core::fmt::Write::write_fmt(&mut &LAST, format_args!("{i}"));
            LAST.1.store(2, Release)
        }
        loop {
            sleep(1000)
        }
    }
    crate::journal::panicked(i, settle(3000.0));
    depart(1)
}

// ---------------------------------------------------------------- who else is still at work
/// Helper threads that have not ended, and outputs that have not been seen to fall silent.
static LIVE: AtomicU32 = AtomicU32::new(0);
pub static PLAYING: AtomicU32 = AtomicU32::new(0);
/// Counts the times every sound had to stop at once, because the console was about to sleep or to show the HOME menu.
pub static HUSH: AtomicU32 = AtomicU32::new(0);
/// The program is ending: helpers finish what they hold and leave.
static ENDING: AtomicU32 = AtomicU32::new(0);
pub fn ending() -> bool {
    ENDING.load(Acquire) != 0
}
fn hush() {
    HUSH.fetch_add(1, AcqRel);
    let t = now();
    while PLAYING.load(Acquire) != 0 && since(t) < 1000.0 {
        sleep(1)
    }
}
/// Called by the main thread, from inside its own look at the system.
pub extern "C" fn leaving() {
    hush();
    crate::journal::away()
}
/// Everybody out. False if somebody does not answer: then the memory they may still use, and the sound hardware that may still read it, must be left alone.
pub fn settle(ms: f32) -> bool {
    ENDING.store(1, Release);
    hush();
    let t = now();
    loop {
        if LIVE.load(Acquire) == 0 {
            break;
        }
        if since(t) > ms {
            break;
        }
        sleep(2)
    }
    LIVE.load(Acquire) == 0 && PLAYING.load(Acquire) == 0 && crate::snd::all_back()
}
/// The end of the program. Memory goes back to the system only when nobody uses it any more.
pub fn depart(code: i32) -> ! {
    unsafe {
        if settle(0.0) {
            p_exit();
            exit(code)
        } else {
            p_abandon()
        }
    }
}

pub const TICKS: f64 = 268_111_856.0;
pub fn now() -> u64 {
    unsafe { p_tick() }
}
pub fn ms(t: u64) -> f32 {
    (t as f64 * (1000.0 / TICKS)) as f32
}
pub fn since(t: u64) -> f32 {
    ms(now() - t)
}
pub fn sleep(ms: u32) {
    unsafe { p_sleep_us(ms * 1000) }
}
/// Lets the system have its say. False once it wants the app to end; from then on nothing may be drawn or waited for.
pub fn alive() -> bool {
    static BACK: AtomicU32 = AtomicU32::new(0);
    check_helpers();
    let on = unsafe { p_loop() };
    let mut a = AptLog::default();
    unsafe { p_aptlog(&mut a) }
    let n = a.restore + a.wakeup;
    if BACK.swap(n, Relaxed) != n {
        crate::journal::back()
    }
    on
}
/// The same with an eye on START, for loops that draw nothing.
pub fn pump() -> bool {
    let on = alive();
    if unsafe { p_keys() } & 8 != 0 {
        crate::CUT.store(true, Relaxed)
    }
    on && !crate::cut()
}

/// A thread that owns its closure. Dropping the handle without joining leaks it on purpose: a hung system call must not take the program with it.
pub struct Thread(*mut c_void);
extern "C" fn enter(p: *mut c_void) {
    unsafe { Box::from_raw(p as *mut Box<dyn FnOnce()>)() }
    LIVE.fetch_sub(1, AcqRel);
}
impl Thread {
    /// `prio` is relative to the main thread: negative runs first. `core`: -2 = default, 0, 1, 2.
    pub fn new(stack: u32, prio: i32, core: i32, f: Box<dyn FnOnce() + Send>) -> Option<Thread> {
        let arg = Box::into_raw(Box::new(f as Box<dyn FnOnce()>)) as *mut c_void;
        LIVE.fetch_add(1, AcqRel);
        let t = unsafe { p_thread(enter, arg, stack, (p_prio() + prio).clamp(0x18, 0x3F), core) };
        if t.is_null() {
            LIVE.fetch_sub(1, AcqRel);
            unsafe { drop(Box::from_raw(arg as *mut Box<dyn FnOnce()>)) };
            None
        } else {
            Some(Thread(t))
        }
    }
    pub fn join(&self, ms: u32) -> bool {
        unsafe { p_join(self.0, ms) }
    }
}
