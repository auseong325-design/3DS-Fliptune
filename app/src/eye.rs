// SPDX-License-Identifier: GPL-3.0-only
//! The cameras (`csrc/eye.c`). They have a thread of their own while a page looks through them: opening takes up to a second,
//! and every picture is waited for. The main thread says what it wants, fetches what is ready, and waits
//! only when HOME or the sleep get the console: until everything has been given back.
use crate::look::{count, LOOK};
use crate::sys::{self, rank, Thread, Who};
use alloc::{sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::*};
use ft_base::sync::Try;
use ft_shell::senses::Camera;
use ft_view::model::{Eye, Seeing, Shoot, Shot};

pub const W: usize = 400;
pub const H: usize = 240;
const LARGE: (usize, usize) = (640, 480);
const NO_MEMORY: i32 = -2;
/// A camera gives ten pictures in a second even in the dark.
const WAIT_MS: u32 = 300;
/// The first one after it was switched on
const FIRST_MS: u32 = 1_000;
/// So many troubles in a row, and the cameras are closed and opened again.
const TRIES: u32 = 4;
/// Milliseconds until the next try, when they could not be opened
const PAUSE: u32 = 1_000;
/// How long the main thread waits for the thread to end, when HOME wants the console. It takes a tenth of a second, in the
/// middle of a photograph half of one, and this long only if the cameras do not answer.
const END_MS: u32 = 2_500;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Apart {
    x: f32,
    y: f32,
    angle: f32,
    chart: f32,
    apart: f32,
    width: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Window {
    x: i16,
    y: i16,
    w: i16,
    h: i16,
}
/// How large a photograph is
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Size {
    w: u16,
    h: u16,
}
/// How the ports of the cameras have behaved (`EyeStory`)
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Story {
    pub stops: u32,
    /// Milliseconds until they had come to rest
    pub longest: u32,
    /// So often one needed one more picture for that.
    pub again: u32,
    /// So often they had not after all that time.
    pub restless: u32,
    /// Pictures that the port could not get rid of, and those that did not come in time
    pub lost: u32,
    pub late: u32,
    /// Photographs: both eyes at once, one after the other, the last picture of the finder, none
    pub shots: [u32; 4],
    /// Milliseconds of the longest one
    pub shot: u32,
    pub said: i32,
    pub answer: i32,
    /// Last failure to invalidate camera data before the CPU read it
    pub cache: i32,
}
extern "C" {
    fn eye_power(on: bool) -> i32;
    fn eye_clashes() -> u32;
    fn eye_story(to: *mut Story);
    fn eye_apart(a: *mut Apart) -> bool;
    fn eye_open(which: i32, windows: *const Window) -> i32;
    fn eye_close();
    fn eye_look(ms: u32) -> i32;
    fn eye_again() -> i32;
    fn eye_grey(to: *mut u8) -> bool;
    fn eye_shoot(to: *mut *mut u16, size: *mut Size) -> i32;
    fn eye_shot_free(shot: *mut u16, size: Size);
    fn eye_ready() -> bool;
    fn eye_take(to: *mut *const u16) -> bool;
    fn eye_forget();
    fn eye_call();
}

/// Requests turned down because the other user of Y2R still owned the converter.
pub fn clashes() -> u32 {
    // SAFETY: reads a single atomic counter.
    unsafe { eye_clashes() }
}

pub fn story() -> Story {
    let mut s = Story::default();
    // SAFETY: copies some numbers, of which one may be a moment older than the others
    unsafe { eye_story(&mut s) };
    s
}

/// How far the right picture lies beside the left one for the same thing, in points of 640x480, when the depth of the screen is
/// at `NEAR`: what stands there has no depth, everything behind it lies behind the glass.
const NEAR: f32 = 700.0;
fn shift(a: &Apart) -> (i32, i32) {
    // the lenses are 35 mm apart and see 64 degrees; both are nearly the same in every console
    let distance = |apart: f32, angle: f32| 320.0 / libm::tanf(angle.to_radians() / 2.0) * apart;
    let usual = || distance(35.0, 64.0);
    let far = if a.apart > 10.0 && a.angle > 30.0 && a.angle < 120.0 { distance(a.apart, a.angle) } else { usual() };
    // Keep at least 400 of the 640 columns even with 80 more points of measured shift.
    // A damaged lens distance can otherwise reach i32::MIN before the crop takes its absolute value.
    if !far.is_finite() || far > NEAR * 160.0 {
        return (libm::roundf(-usual() / NEAR) as i32, 0);
    }
    let known = a.chart > 100.0 && a.width > 0.0;
    let k = if known { 640.0 / a.width } else { 0.0 };
    // measured with a chart at a known distance, which is a shift of its own
    let (x, y) = if known { (a.x * k + far / a.chart, a.y * k) } else { (0.0, 0.0) };
    if x.abs() > 80.0 || y.abs() > 40.0 || !(x + y).is_finite() {
        return ((-far / NEAR) as i32, 0);
    }
    (libm::roundf(x - far / NEAR) as i32, libm::roundf(y) as i32)
}
/// Two windows of the same size, one shifted against the other, as large as both pictures allow. Everything is even, like all
/// the windows that the console has of its own: the colours of two points beside each other belong together.
fn windows((dx, dy): (i32, i32)) -> [Window; 2] {
    let (dx, dy) = (dx & !1, dy & !1);
    let w = (640 - dx.abs()).min((480 - dy.abs()) * 5 / 3) / 10 * 10;
    let h = w * 3 / 5;
    let (x, y) = (((640 - w - dx) / 2) & !1, ((480 - h - dy) / 2) & !1);
    let at = |x: i32, y: i32| Window { x: x as i16, y: y as i16, w: w as i16, h: h as i16 };
    [at(x, y), at(x + dx, y + dy)]
}

#[derive(Default)]
struct Link {
    /// `Eye` as a number, or `GONE`. Above it the turn, a new one each time the page says what it wants.
    want: AtomicU32,
    /// The number of the order, and in the lowest two bits what it asks for: 1 grey, 2 a photograph
    shoot: AtomicU32,
    /// The order that counts. What was taken for an earlier one belongs to a page that has gone.
    order: AtomicU32,
    /// The turn, and in the lower half how many pictures it has brought: none while the camera opens. Written by the thread only.
    count: AtomicU32,
    /// Why it did not open, 0 when all is well
    why: AtomicI32,
    shot: Try<Option<(u32, Shot)>>,
}
/// Written by the thread as it leaves: it has seen `Off`, and nobody has wanted anything since.
const GONE: u32 = 4;
fn wanted(word: u32) -> Eye {
    [Eye::Off, Eye::Outer, Eye::Both, Eye::Inner][word as usize & 3]
}
impl Link {
    /// False: the thread has gone.
    fn tell(&self, turn: u32, eye: Eye) -> bool {
        // only the thread knows when it is over
        if eye != Eye::Off || wanted(self.want.load(Acquire)) != Eye::Off {
            CHANGES.store(true, Release);
        }
        let next = turn << 3 | eye as u32;
        let there = self.want.try_update(AcqRel, Acquire, |w| (w & GONE == 0).then_some(next)).is_ok();
        // SAFETY: may be called at any time
        unsafe { eye_call() };
        there
    }
    /// Also when the cameras close meanwhile: `Eyes::close` takes what is finished along.
    fn hand_out(&self, order: u32, s: Shot) {
        // the main thread holds it for a moment only
        while self.order.load(Acquire) == order {
            if let Some(mut to) = self.shot.get() {
                if !matches!(s, Shot::Failed(_)) {
                    count(&LOOK.shots);
                }
                *to = Some((order, s));
                break;
            }
            sys::pause(1);
        }
        sys::wake(Who::Main);
    }
}
/// The life of the thread
fn look(link: &Link) {
    // SAFETY, for this whole function: only this thread calls these, and `Eyes` lets no second one begin before it has ended
    let mut at = (0, 0);
    let mut open = Eye::Off;
    let mut troubles = 0;
    loop {
        let word = link.want.load(Acquire);
        let (want, turn) = (wanted(word), word >> 3 << 16);
        if want == Eye::Off {
            CHANGES.store(true, Release);
            unsafe {
                eye_close();
                eye_power(false);
            }
            open = Eye::Off;
            if link.want.compare_exchange(word, GONE, AcqRel, Acquire).is_ok() {
                PICTURES.store(LEFT, Release);
                CHANGES.store(false, Release);
                sys::wake(Who::Main);
                return;
            }
            continue;
        }
        if want != open || troubles >= TRIES {
            CHANGES.store(true, Release);
            link.count.store(turn, Release);
            (open, troubles) = (want, 0);
            let rc = unsafe { opened(want, &mut at) };
            link.why.store(rc.min(0), Release);
            if rc < 0 {
                // A failed restart may still own both services.
                unsafe {
                    eye_close();
                    eye_power(false);
                }
                open = Eye::Off;
                CHANGES.store(false, Release);
                sys::wake(Who::Main);
                (0..PAUSE / 20).take_while(|_| link.want.load(Acquire) == word).for_each(|_| sys::pause(20));
            }
            // it took a while, and something else may be wanted by now
            continue;
        }
        let asked = link.shoot.swap(0, AcqRel);
        match asked & 3 {
            1 => link.hand_out(asked >> 2, grey()),
            2 => {
                CHANGES.store(true, Release);
                #[cfg(debug_assertions)]
                count(&crate::look::EXPOSURES);
                link.hand_out(asked >> 2, photograph(open, at))
            }
            _ => {}
        }
        let first = link.count.load(Relaxed) as u16 == 0;
        if unsafe { eye_look(if first { FIRST_MS } else { WAIT_MS }) } == 0 {
            troubles = 0;
            // a photograph or another eye that was asked for in the meantime comes at once
            let more = link.want.load(Acquire) != word || link.shoot.load(Acquire) & 3 == 2;
            CHANGES.store(more, Release);
            count(&LOOK.seen);
            let before = Some(link.count.load(Relaxed)).filter(|c| c >> 16 << 16 == turn).unwrap_or(0) as u16;
            link.count.store(turn | before.wrapping_add(1).max(1) as u32, Release);
            sys::wake(Who::Main);
        } else if link.want.load(Acquire) == word {
            troubles += 1;
            unsafe { eye_again() };
        }
    }
}
/// For tests: the console does not give its cameras away.
#[cfg(debug_assertions)]
pub static REFUSES: AtomicBool = AtomicBool::new(false);
unsafe fn opened(want: Eye, at: &mut (i32, i32)) -> i32 {
    #[cfg(debug_assertions)]
    if REFUSES.load(Relaxed) {
        return -77;
    }
    let rc = eye_power(true);
    if rc < 0 {
        return rc;
    }
    let mut a = Apart::default();
    *at = if want == Eye::Both {
        eye_apart(&mut a);
        shift(&a)
    } else {
        (0, 0)
    };
    eye_open(want as i32, windows(*at).as_ptr())
}
fn grey() -> Shot {
    let mut to = Vec::new();
    if to.try_reserve_exact(W * H).is_err() {
        return Shot::Failed(NO_MEMORY);
    }
    to.resize(W * H, 0);
    // SAFETY: the thread of the cameras, and there is room for the whole picture
    match unsafe { eye_grey(to.as_mut_ptr()) } {
        true => Shot::Grey(to),
        false => Shot::Failed(-1),
    }
}
/// The part that both eyes see, in the order of the rows
fn photograph(eye: Eye, (dx, dy): (i32, i32)) -> Shot {
    let (mut raw, mut size) = ([core::ptr::null_mut::<u16>(); 2], Size::default());
    // SAFETY: the thread of the cameras
    let rc = unsafe { eye_shoot(raw.as_mut_ptr(), &mut size) };
    if rc < 0 {
        return Shot::Failed(rc);
    }
    let all = (size.w as usize, size.h as usize);
    // a picture of the finder shows the same piece in both eyes already
    let both = eye == Eye::Both && !raw[1].is_null() && all == LARGE;
    let (dx, dy) = if both { (dx, dy) } else { (0, 0) };
    let (w, h) = ((all.0 - dx.unsigned_abs() as usize) & !15, (all.1 - dy.unsigned_abs() as usize) & !15);
    let (x, y) = ((all.0 as i32 - w as i32 - dx) / 2, (all.1 as i32 - h as i32 - dy) / 2);
    let mut sides = [(x, y), (x + dx, y + dy)].into_iter().zip(raw).filter(|s| !s.1.is_null()).map(|((x, y), from)| {
        // SAFETY: eye_shoot has written the whole picture, and nobody else knows it
        let dots = unsafe { core::slice::from_raw_parts(from, all.0 * all.1) };
        let mut to = Vec::new();
        let fits = to.try_reserve_exact(w * h).is_ok();
        for row in dots.chunks_exact(all.0).skip(y as usize).take(if fits { h } else { 0 }) {
            to.extend_from_slice(&row[x as usize..][..w]);
        }
        unsafe { eye_shot_free(from, size) };
        to
    });
    let (left, right) = (sides.next().unwrap_or_default(), sides.next());
    if left.is_empty() || right.as_ref().is_some_and(|r| r.is_empty()) {
        return Shot::Failed(NO_MEMORY);
    }
    Shot::Picture { w: w as u16, h: h as u16, left, right }
}

/// The main thread's end
#[derive(Default)]
pub struct Eyes {
    link: Arc<Link>,
    thread: Option<Thread<()>>,
    /// The last order given
    order: u32,
    turn: u32,
}
/// A thread did not come back from the service, so nobody may touch the cameras any more.
static LOST: AtomicBool = AtomicBool::new(false);
/// The cameras open, close or take a photograph. The system is busy with them then, and the word of the DSP that it wants more
/// sound may come late (23 ms measured on a New console): the output has more in hand as long as this lasts.
static CHANGES: AtomicBool = AtomicBool::new(false);
pub fn shutdown_timed_out() -> bool {
    LOST.load(Relaxed)
}
pub fn changes() -> bool {
    CHANGES.load(Acquire) && !LOST.load(Relaxed)
}
/// Whose the memory with the pictures is: nobody has asked for any, the cameras write, only the chip may still read.
static PICTURES: AtomicU8 = AtomicU8::new(NONE);
const NONE: u8 = 0;
const WRITTEN: u8 = 1;
const LEFT: u8 = 2;

impl Eyes {
    /// What was finished, and not fetched yet
    fn end(&mut self) -> Option<Shot> {
        self.link.tell(self.turn, Eye::Off);
        if self.thread.take().is_some_and(|t| t.over(END_MS).is_err()) {
            LOST.store(true, Release);
        }
        let last = self.shot();
        self.link = Arc::default();
        last
    }
    /// Whatever is on its way now comes too late.
    fn next(&mut self) -> u32 {
        self.order = self.order.wrapping_add(1) & (u32::MAX >> 2);
        self.link.order.store(self.order, Release);
        self.order
    }
}
impl Camera for Eyes {
    fn want(&mut self, eye: Eye) {
        self.next();
        self.turn = (self.turn + 1) & 0xFFFF;
        self.link.shoot.store(0, Release);
        let there = self.link.tell(self.turn, eye);
        if eye == Eye::Off {
            return;
        }
        if !there {
            self.end();
            self.link.tell(self.turn, eye);
        }
        if self.thread.is_none() && !LOST.load(Acquire) {
            PICTURES.store(WRITTEN, Release);
            let link = self.link.clone();
            self.thread = Thread::new(rank::EYE, 0, 24 * 1024, move || look(&link));
            // A lost thread may still be writing its tiles. Only undo our own failed start.
            if self.thread.is_none() {
                PICTURES.store(LEFT, Release);
            }
        }
        if self.thread.is_none() {
            // Nobody will answer a later request to switch off.
            self.link.want.store(Eye::Off as u32, Release);
            self.link.why.store(NO_MEMORY, Release);
            CHANGES.store(false, Release);
        }
    }
    fn close(&mut self) -> Option<Shot> {
        self.end()
    }
    fn seeing(&mut self) -> Seeing {
        let seen = self.link.count.load(Acquire);
        match self.link.why.load(Acquire) {
            // pictures of an earlier turn are of another camera
            0 if seen >> 16 != self.turn || seen as u16 == 0 => Seeing::Opening,
            0 => Seeing::Yes(seen & 0xFFFF),
            why => Seeing::Failed(why),
        }
    }
    fn shoot(&mut self, what: Shoot) {
        CHANGES.fetch_or(what == Shoot::Picture, Release);
        let order = self.next();
        self.link.shoot.store(order << 2 | (1 + (what == Shoot::Picture) as u32), Release);
    }
    fn shot(&mut self) -> Option<Shot> {
        let (order, shot) = self.link.shot.get()?.take()?;
        (order == self.order).then_some(shot)
    }
}
impl Drop for Eyes {
    fn drop(&mut self) {
        self.end();
    }
}

/// For the chip, between two of its frames: what has become of the pictures
pub enum Pictures {
    /// Left and right take the place of those before. The right one is NULL when only one camera looks.
    New([*const u16; 2]),
    /// The cameras are closed. Once the chip knows them no more, `forget`.
    Over,
}
pub fn news() -> bool {
    match PICTURES.load(Acquire) {
        NONE => false,
        // SAFETY: may be asked at any time
        WRITTEN => unsafe { eye_ready() },
        _ => true,
    }
}
pub fn fetch() -> Option<Pictures> {
    if PICTURES.load(Acquire) == LEFT {
        return Some(Pictures::Over);
    }
    let mut to = [core::ptr::null(); 2];
    // SAFETY: main thread; the chip has finished the frame that showed the ones before
    (news() && unsafe { eye_take(to.as_mut_ptr()) }).then_some(Pictures::New(to))
}
pub fn forget() {
    if PICTURES.compare_exchange(LEFT, NONE, AcqRel, Relaxed).is_ok() {
        // SAFETY: main thread; the thread of the cameras has closed them for good, and only this one could begin another
        unsafe { eye_forget() }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use core::ffi::c_void;
    use std::sync::Mutex;

    /// A made-up service. Every call is written down as long as it matters which one came last.
    #[derive(Default)]
    struct Fake {
        power: bool,
        open: i32,
        looks: u32,
        /// Answers of the next looks and openings
        trouble: Vec<i32>,
        refuses: bool,
        shots: i32,
        /// More than one thing open at a time, or something left
        wrong: bool,
        /// The next photograph is the last picture of the finder.
        small: bool,
    }
    static FAKE: Mutex<Option<Fake>> = Mutex::new(None);
    /// `PICTURES` is there once, and the tests of `gfx` look at it, too: whoever uses it is alone.
    static ALONE: Mutex<()> = Mutex::new(());
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        let guard = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        PICTURES.store(NONE, Release);
        guard
    }
    fn fake<T>(f: impl FnOnce(&mut Fake) -> T) -> T {
        f(FAKE.lock().unwrap().get_or_insert_with(Fake::default))
    }
    std::thread_local!(static NO_THREAD: core::cell::Cell<bool> = const { core::cell::Cell::new(false) });
    type Run = std::thread::JoinHandle<()>;
    #[no_mangle]
    extern "C" fn sys_thread(run: extern "C" fn(*mut c_void), p: *mut c_void, _: u32, _: i32, _: i32) -> *mut c_void {
        if NO_THREAD.get() {
            return core::ptr::null_mut();
        }
        let p = p as usize;
        Box::into_raw(Box::new(std::thread::spawn(move || run(p as *mut c_void)))).cast()
    }
    #[no_mangle]
    unsafe extern "C" fn sys_thread_over(t: *mut c_void, _: u32) -> bool {
        Box::from_raw(t.cast::<Run>()).join().is_ok()
    }
    #[no_mangle]
    extern "C" fn sys_pause(us: u32) {
        std::thread::sleep(std::time::Duration::from_micros(us as u64 / 50));
    }
    #[no_mangle]
    extern "C" fn sys_wake(_: i32) {}
    #[no_mangle]
    extern "C" fn eye_clashes() -> u32 {
        0
    }
    #[no_mangle]
    extern "C" fn eye_story(_: *mut Story) {}
    #[no_mangle]
    extern "C" fn eye_power(on: bool) -> i32 {
        fake(|f| {
            f.wrong |= !on && f.open != 0;
            f.power = on;
            0
        })
    }
    #[no_mangle]
    extern "C" fn eye_apart(_: *mut Apart) -> bool {
        false
    }
    #[no_mangle]
    extern "C" fn eye_open(which: i32, _: *const Window) -> i32 {
        fake(|f| {
            f.wrong |= !f.power || !changes();
            if f.refuses {
                return -77;
            }
            f.open = which;
            0
        })
    }
    #[no_mangle]
    extern "C" fn eye_close() {
        fake(|f| {
            f.wrong |= f.open != 0 && !changes();
            f.open = 0
        })
    }
    #[no_mangle]
    extern "C" fn eye_look(_: u32) -> i32 {
        std::thread::sleep(std::time::Duration::from_micros(200));
        fake(|f| {
            f.wrong |= f.open == 0;
            f.looks += 1;
            f.trouble.pop().unwrap_or(0)
        })
    }
    #[no_mangle]
    extern "C" fn eye_again() -> i32 {
        0
    }
    #[no_mangle]
    unsafe extern "C" fn eye_grey(to: *mut u8) -> bool {
        to.write_bytes(9, W * H);
        true
    }
    #[no_mangle]
    unsafe extern "C" fn eye_shoot(to: *mut *mut u16, size: *mut Size) -> i32 {
        fake(|f| f.wrong |= !changes());
        let (w, h) = if fake(|f| f.small) { (W, H) } else { LARGE };
        *size = Size { w: w as u16, h: h as u16 };
        for i in 0..if fake(|f| f.open) == 2 { 2 } else { 1 } {
            let v: Vec<u16> = (0..w * h).map(|p| (p % w) as u16 + 1000 * i as u16).collect();
            *to.add(i) = Box::into_raw(v.into_boxed_slice()).cast();
            fake(|f| f.shots += 1);
        }
        0
    }
    #[no_mangle]
    unsafe extern "C" fn eye_shot_free(shot: *mut u16, s: Size) {
        drop(Box::from_raw(core::ptr::slice_from_raw_parts_mut(shot, s.w as usize * s.h as usize)));
        fake(|f| f.shots -= 1);
    }
    #[no_mangle]
    extern "C" fn eye_ready() -> bool {
        false
    }
    #[no_mangle]
    extern "C" fn eye_take(_: *mut *const u16) -> bool {
        false
    }
    #[no_mangle]
    extern "C" fn eye_call() {}
    #[no_mangle]
    extern "C" fn eye_forget() {
        fake(|f| f.wrong |= f.open != 0)
    }

    /// Numbers as a real console gives them
    const REAL: Apart = Apart { x: -87.7, y: -7.64, angle: 64.76, chart: 250.0, apart: 35.0, width: 640.0 };
    #[test]
    fn invalid_lens_distances_still_give_two_valid_windows() {
        for apart in [f32::INFINITY, f32::MAX, 1000.0] {
            let at = shift(&Apart { apart, ..REAL });
            assert_eq!(at, shift(&Apart::default()));
            for w in windows(at) {
                assert!(w.w >= 400 && w.x >= 0 && w.x + w.w <= 640);
            }
        }
    }
    #[test]
    fn two_cameras_look_at_the_same_place() {
        let (dx, dy) = shift(&REAL);
        // far things: 17 beside each other because the lenses are not quite straight, and 25 for the glass
        assert!((-45..=-38).contains(&dx) && dy == -8, "{dx} {dy}");
        for bad in
            [Apart::default(), Apart { x: f32::NAN, ..REAL }, Apart { y: 300.0, ..REAL }, Apart { width: 0.0, ..REAL }]
        {
            assert!(matches!(shift(&bad), (-26..=-24, 0)), "{:?}", shift(&bad));
        }
        for s in [(dx, dy), (0, 0), (80, 40), (-80, -40), (-25, 0), (3, -39)] {
            let [a, b] = windows(s);
            assert_eq!((b.x - a.x, b.y - a.y), (s.0 as i16 & !1, s.1 as i16 & !1));
            assert!(a.w >= 400 && a.w * 3 == a.h * 5 && (a.w, a.h) == (b.w, b.h));
            for w in [a, b] {
                assert!(w.x >= 0 && w.y >= 0 && w.x + w.w <= 640 && w.y + w.h <= 480, "{s:?} {w:?}");
                assert!([w.x, w.y, w.w, w.h].iter().all(|n| n & 1 == 0), "{s:?} {w:?}");
            }
        }
        assert_eq!(windows((0, 0))[0], Window { x: 0, y: 48, w: 640, h: 384 }, "what the console itself takes");
    }
    fn until(what: &str, mut f: impl FnMut() -> bool) {
        for _ in 0..20_000 {
            if f() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_micros(100));
        }
        panic!("{what}");
    }
    #[test]
    fn no_camera_thread_leaves_the_output_free() {
        let _alone = alone();
        let mut e = Eyes::default();
        NO_THREAD.set(true);
        e.want(Eye::Both);
        NO_THREAD.set(false);
        assert_eq!(e.seeing(), Seeing::Failed(NO_MEMORY));
        e.want(Eye::Off);
        let busy = changes();
        drop(e);
        assert!(!CHANGES.swap(false, AcqRel) && !busy);
    }

    #[test]
    fn a_lost_camera_thread_still_owns_its_tiles() {
        let _alone = alone();
        PICTURES.store(WRITTEN, Release);
        LOST.store(true, Release);
        let mut e = Eyes::default();
        e.want(Eye::Outer);
        let seen = e.seeing();
        drop(e);
        LOST.store(false, Release);
        CHANGES.store(false, Release);
        assert_eq!(seen, Seeing::Failed(NO_MEMORY));
        assert_eq!(PICTURES.swap(NONE, AcqRel), WRITTEN);
    }

    /// All in one, because there is only one made-up service.
    #[test]
    fn on_and_off_a_thousand_times() {
        let _alone = alone();
        let mut e = Eyes::default();
        for i in 0..2_000 {
            e.want([Eye::Outer, Eye::Both, Eye::Inner][i % 3]);
            if i % 7 == 0 {
                e.want(Eye::Both);
            }
            if i % 50 == 0 {
                until("a picture", || matches!(e.seeing(), Seeing::Yes(n) if n > 2));
                assert!(!changes());
            }
            e.want(Eye::Off);
            assert_eq!(e.seeing(), Seeing::Opening);
            match i % 4 {
                // a page has gone, and the next one comes at once or a little later
                0 => {}
                1 => until("closed", || fake(|f| !f.power)),
                2 => until("gone", || news() && matches!(fetch(), Some(Pictures::Over))),
                // HOME
                _ => {
                    e.close();
                    assert!(fake(|f| !f.power && f.open == 0) && !changes());
                }
            }
            assert!(fake(|f| !f.wrong));
        }
        e.want(Eye::Outer);
        e.close();
        assert!(matches!(fetch(), Some(Pictures::Over)));
        forget();
        assert!(!news() && fetch().is_none());

        // what is lost now and then is not worth a word; when it does not end the cameras are opened anew
        fake(|f| f.trouble = vec![-4; 3]);
        e.want(Eye::Both);
        until("over it", || matches!(e.seeing(), Seeing::Yes(n) if n > 2));
        // Hold the refusal until the client has observed it, even if a retry runs first.
        fake(|f| (f.trouble, f.refuses) = (vec![-3; 4], true));
        until("refused", || e.seeing() == Seeing::Failed(-77));
        fake(|f| f.refuses = false);
        until("again", || matches!(e.seeing(), Seeing::Yes(_)));

        let shot = |e: &mut Eyes, s| {
            e.shoot(s);
            let mut got = None;
            until("a shot", || {
                got = e.shot();
                got.is_some()
            });
            got
        };
        assert_eq!(shot(&mut e, Shoot::Grey), Some(Shot::Grey(vec![9; W * H])));
        let Some(Shot::Picture { w, h, left, right: Some(right) }) = shot(&mut e, Shoot::Picture) else { panic!() };
        assert_eq!((w % 16, h % 16, left.len(), right.len()), (0, 0, w as usize * h as usize, left.len()));
        until("the finder again", || !changes());
        // HOME right after the photograph: it is given back with the cameras, and once
        let taken = LOOK.shots.load(Relaxed);
        e.shoot(Shoot::Picture);
        until("taken", || LOOK.shots.load(Relaxed) > taken);
        assert!(matches!(e.close(), Some(Shot::Picture { right: Some(_), .. })) && e.shot().is_none());
        e.want(Eye::Both);
        until("back", || matches!(e.seeing(), Seeing::Yes(_)));
        assert!(e.shot().is_none() && e.close().is_none());
        // the page has gone, and the next one is there at once: it gets nothing that it has not asked for
        for i in 0..200 {
            e.want(Eye::Both);
            until("open", || matches!(e.seeing(), Seeing::Yes(_)));
            e.shoot(Shoot::Picture);
            std::thread::sleep(std::time::Duration::from_micros(i * 10));
            e.want(Eye::Off);
            e.want(Eye::Both);
            until("open again", || matches!(e.seeing(), Seeing::Yes(n) if n > 2));
            assert!(e.shot().is_none());
        }
        assert!((24..=26).contains(&(left[0] as i32 - (right[0] as i32 - 1000))), "what stands there has no depth");
        // the console could not do better than the finder: whole, and both eyes as they were shown there
        fake(|f| f.small = true);
        let Some(Shot::Picture { w: 400, h: 240, left, right: Some(right) }) = shot(&mut e, Shoot::Picture) else {
            panic!()
        };
        assert_eq!((left.len(), left[0], left[399], right[0]), (W * H, 0, 399, 1000));
        fake(|f| f.small = false);
        e.want(Eye::Inner);
        until("inner", || matches!(e.seeing(), Seeing::Yes(_)));
        assert!(matches!(shot(&mut e, Shoot::Picture), Some(Shot::Picture { w: 640, h: 480, right: None, .. })));
        drop(e);
        assert!(fake(|f| !f.power && f.shots == 0 && !f.wrong));
    }
}
