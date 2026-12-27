// SPDX-License-Identifier: GPL-3.0-only
//! Films (`codec/video`): a thread of its own reads, decodes and paints ahead of time (`ft_video::reel`), the main thread lends
//! the picture whose time has come to the chip. Pictures come out of the decoder in three planes; the chip for that (Y2R) turns
//! them into colours. Only what is too heavy for that way goes to the video chip of the New consoles (MVD).
use crate::card::Card;
use crate::sys::{self, rank, Thread, Who};
use alloc::{boxed::Box, format, string::String, sync::Arc};
use core::ffi::{c_char, c_int, c_void, CStr};
use core::fmt::Write;
use core::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU8, Ordering::*};
use ft_base::{files, sync::Try, Error, Files, Res, Source, Step};
use ft_shell::cinema::Projector;
use ft_video::can::Plan;
use ft_video::reel::{Lamp, Link, Reel, SLOTS};
use ft_video::{Info, Kind};
use ft_view::work::{Lens, Shot};

/// Bytes of the film read ahead: five to ten seconds. A card can be busy with something else for one.
const AHEAD: (usize, usize) = (768 << 10, 3 << 20);
const STACK: u32 = 96 * 1024;
/// How long the main thread waits for the end of the thread when HOME or the sleep get the console. One picture takes a tenth
/// of a second at most, a card that has to be woken half of one.
const END_MS: u32 = 2_500;

#[repr(C)]
struct Planes {
    plane: [*const u8; 3],
    stride: [c_int; 3],
    size: [c_int; 2],
    full: c_int,
    bt709: c_int,
    pts: i64,
}
#[repr(C)]
struct Decoder {
    _own: [u8; 0],
}
extern "C" {
    fn ftv_open(codec: u32, w: c_int, h: c_int, extra: *const u8, len: c_int) -> *mut Decoder;
    fn ftv_send(v: *mut Decoder, data: *const u8, len: c_int, pts: i64) -> c_int;
    fn ftv_receive(v: *mut Decoder, to: *mut Planes) -> c_int;
    fn ftv_skip(v: *mut Decoder, frames: c_int, filter: c_int);
    fn ftv_flush(v: *mut Decoder);
    fn ftv_close(v: *mut Decoder);
    fn ftv_y2r_open(w: c_int, h: c_int) -> c_int;
    fn ftv_y2r_send(p: *const Planes, to: *mut u16, pitch: c_int, bytes: usize) -> c_int;
    fn ftv_y2r_poll() -> c_int;
    fn ftv_y2r_close() -> c_int;
    fn ftv_mvd_open(w: c_int, h: c_int, extra: *const u8, len: usize, to: *mut u16, bytes: usize) -> c_int;
    fn ftv_mvd_send(data: *const u8, len: usize, pts: i64) -> c_int;
    fn ftv_mvd_next(pts: *mut i64) -> c_int;
    fn ftv_mvd_skip(how: c_int);
    fn ftv_mvd_flush();
    fn ftv_mvd_close();
    fn ftv_mvd_lost() -> bool;
    fn ftv_mvd_why(step: *mut *const c_char) -> i32;
    fn ftv_mvd_said() -> *const c_char;
    fn GSPGPU_FlushDataCache(at: *const c_void, bytes: u32) -> i32;
    fn linearMemAlign(bytes: usize, align: usize) -> *mut u16;
    fn linearFree(p: *mut u16);
}

/// Whose the pictures are: nobody's, the thread's, or only the chip may still read them.
static STATE: AtomicU8 = AtomicU8::new(NONE);
const NONE: u8 = 0;
const RUNS: u8 = 1;
const LEFT: u8 = 2;
/// A job makes a still (`lens`). There is room for one decoder only, in memory and in `video.c`.
const LOOKS: u8 = 3;
/// The main thread has reserved the decoder for a film.
const RESERVED: u8 = 4;
/// The memory of all slots, one behind the other, and the size of one
static SLOT: AtomicPtr<u16> = AtomicPtr::new(core::ptr::null_mut());
static SIZE: AtomicU32 = AtomicU32::new(0);
/// Of the last film, for `measured.log`: 1 the decoder or 2 the video chip, how large, the longest work for one picture in tenths of
/// a millisecond, pictures that were shown and left out
static WENT: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
/// And the first answers of the video chip, as `hw.h` says
static SAID: Try<String> = Try::new(String::new());
/// For the renderer, which does not know the screens
static LINK: Try<Option<Arc<Link>>> = Try::new(None);
/// A thread did not come back from a service, so nobody may touch it any more.
static LOST: AtomicBool = AtomicBool::new(false);
/// The video chip has failed in the middle of a film. It is not asked again until the player is started anew.
static GONE: AtomicBool = AtomicBool::new(false);
/// `ftv_mvd_send` and `ftv_mvd_next`: the chip or its service has failed
const FAILED: c_int = -2;

fn size() -> (usize, usize) {
    let n = SIZE.load(Acquire);
    ((n >> 16) as usize, (n & 0xFFFF) as usize)
}

enum Way {
    Closed,
    Soft(*mut Decoder),
    /// With the picture that the chip has painted, its sides padded to 16 points
    Hard {
        from: *mut u16,
        w: usize,
        h: usize,
    },
}
struct Console {
    way: Way,
    planes: Planes,
    y2r: bool,
    busy: bool,
    /// What happened to the chip, and who has not been told yet
    gone: Option<String>,
    /// The work for the next picture so far, and for the present one, ticks
    work: u64,
    done: u64,
}
// the pointers belong to the one thread that has it
unsafe impl Send for Console {}
const NO: Error = Error::Bad("film: picture");
impl Console {
    fn new() -> Console {
        let planes = Planes { plane: [core::ptr::null(); 3], stride: [0; 3], size: [0; 2], full: 0, bt709: 0, pts: 0 };
        Console { way: Way::Closed, planes, y2r: false, busy: false, gone: None, work: 0, done: 0 }
    }
    fn said() {
        if let Some(mut s) = SAID.get() {
            // SAFETY: letters with a zero behind them, which only this thread changes
            *s = unsafe { CStr::from_ptr(ftv_mvd_said()) }.to_string_lossy().into_owned();
        }
    }
    /// The step of the chip that went wrong, and the number of the system
    fn fails(&mut self) -> Error {
        Self::said();
        let mut step = core::ptr::null();
        // SAFETY: it stores the place of a word that stays
        let (number, step) = unsafe { (ftv_mvd_why(&mut step), CStr::from_ptr(step)) };
        self.gone = Some(format!("film: video chip: {} {number:08X}", step.to_str().unwrap_or("-")));
        NO
    }
    fn close(&mut self) {
        // SAFETY: the thread of the film, and nobody else has any of it
        unsafe {
            if core::mem::take(&mut self.y2r) {
                let done = (0..100).any(|_| ftv_y2r_close() == 0 || (sys::pause(1), false).1);
                if !done {
                    // the chip may still write: nobody gets this memory again
                    LOST.store(true, Release);
                }
            }
            match core::mem::replace(&mut self.way, Way::Closed) {
                Way::Closed => {}
                Way::Soft(d) => ftv_close(d),
                Way::Hard { from, .. } => {
                    Self::said();
                    ftv_mvd_close();
                    if ftv_mvd_lost() {
                        GONE.store(true, Release);
                    } else {
                        linearFree(from);
                    }
                }
            }
        }
    }
    /// The present picture has taken so long until now.
    fn took(&mut self, ticks: u64) {
        self.done += ticks;
        WENT[2].fetch_max((sys::us(self.done) / 100) as u32, Relaxed);
    }
    fn timed<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let since = sys::tick();
        let done = f(self);
        self.work += sys::tick().wrapping_sub(since);
        done
    }
    fn sent(&mut self, data: &[u8], pts: i64) -> Res<bool> {
        let (p, n) = (if data.is_empty() { core::ptr::null() } else { data.as_ptr() }, data.len());
        // SAFETY: both copy what they are given
        let rc = match &mut self.way {
            Way::Closed => -1,
            Way::Soft(d) => unsafe { ftv_send(*d, p, n as c_int, pts) },
            Way::Hard { .. } => match unsafe { ftv_mvd_send(p, n, pts) } {
                0 => 1,
                FAILED => return Err(self.fails()),
                _ => -1,
            },
        };
        if rc < 0 {
            Err(NO)
        } else {
            Ok(rc != 0)
        }
    }
    fn came(&mut self) -> Res<Option<i64>> {
        match &mut self.way {
            Way::Closed => Err(NO),
            Way::Soft(d) => {
                // SAFETY: the planes stay until the next call for this decoder, and `Reel` paints them before
                let rc = unsafe { ftv_receive(*d, &mut self.planes) };
                if rc < 0 {
                    Err(NO)
                } else {
                    Ok((rc == 1).then_some(self.planes.pts))
                }
            }
            Way::Hard { .. } => {
                let mut pts = 0;
                // SAFETY: a plain call. The chip paints into `from`, and `Reel` takes that before it asks for another one
                match unsafe { ftv_mvd_next(&mut pts) } {
                    0 => Ok(None),
                    1 => Ok(Some(pts)),
                    _ => Err(self.fails()),
                }
            }
        }
    }
    fn room(info: &Info) -> Res<()> {
        let side = |n: u16, least: usize| ((n as usize + 15) & !15).next_power_of_two().max(least);
        let (w, h) = (
            side(info.width, 256),
            side(if info.other.is_some() { info.height.saturating_mul(2) } else { info.height }, 128),
        );
        if w > 1024 || h > 512 {
            return Err(Error::TooBig);
        }
        if SLOT.load(Acquire).is_null() {
            // SAFETY: a plain call; the memory is given back in `forget` only
            let p = unsafe { linearMemAlign(w * h * 2 * SLOTS, 128) };
            if p.is_null() {
                return Err(Error::NoMemory);
            }
            SIZE.store((w as u32) << 16 | h as u32, Release);
            SLOT.store(p, Release);
        }
        Ok(())
    }
}
impl Lamp for Console {
    fn open(&mut self, info: &Info, plan: Plan) -> Res<()> {
        let track = info.tracks.iter().find(|t| matches!(t.kind, Kind::Picture(_))).ok_or(NO)?;
        let (w, h) = (info.width as c_int, info.height as c_int);
        let extra = (track.extra.as_ptr(), track.extra.len());
        Self::room(info)?;
        self.close();
        WENT[0].store(1 + (plan == Plan::Mvd) as u32, Relaxed);
        WENT[1].store((info.width as u32) << 16 | info.height as u32, Relaxed);
        if plan == Plan::Mvd {
            if GONE.load(Acquire) {
                return Err(Error::Unsupported("mvd"));
            }
            let (pw, ph) = ((w as usize + 15) & !15, (h as usize + 15) & !15);
            let bytes = pw * ph * 2;
            // SAFETY: the thread of the film; `extra` lives through the call, and the memory until `ftv_mvd_close`
            let from = unsafe { linearMemAlign(bytes, 128) };
            if from.is_null() {
                return Err(Error::NoMemory);
            }
            if unsafe { ftv_mvd_open(w, h, extra.0, extra.1, from, bytes) } < 0 {
                if !unsafe { ftv_mvd_lost() } {
                    unsafe { linearFree(from) };
                }
                return Err(self.fails());
            }
            self.way = Way::Hard { from, w: pw, h: ph };
            return Ok(());
        }
        // SAFETY: as above
        let (kind, all_w, all_h) = info.code(track);
        let d = unsafe { ftv_open(kind, all_w as c_int, all_h as c_int, extra.0, extra.1 as c_int) };
        if d.is_null() {
            return Err(Error::NoMemory);
        }
        self.way = Way::Soft(d);
        self.y2r = unsafe { ftv_y2r_open(w, h) } == 0;
        if self.y2r {
            Ok(())
        } else {
            Err(Error::Unsupported("y2r"))
        }
    }
    fn send(&mut self, data: &[u8], pts: i64) -> Res<bool> {
        self.timed(|c| c.sent(data, pts))
    }
    fn next(&mut self) -> Res<Option<i64>> {
        let came = self.timed(Console::came);
        if let Ok(Some(_)) = came {
            self.done = 0;
            let work = core::mem::take(&mut self.work);
            self.took(work);
        }
        came
    }
    fn paint(&mut self, slot: usize, below: bool) -> Res<bool> {
        let since = sys::tick();
        let (w, h) = size();
        let to = SLOT.load(Acquire);
        if to.is_null() || slot >= SLOTS {
            return Err(NO);
        }
        // SAFETY: inside the memory of the slots, and this one belongs to the thread now
        let to = unsafe { to.add(w * h * slot) };
        match self.way {
            Way::Closed => return Err(NO),
            Way::Soft(_) => {
                let p = &mut self.planes;
                p.size = p.size.map(|n| n & !1);
                // whole rows of tiles: `ft_video` takes no other height for two
                let from = if below { w * p.size[1].max(0) as usize } else { 0 };
                if from >= w * h {
                    return Err(NO);
                }
                // SAFETY: inside this slot, as is the rest that the chip is told
                if unsafe { ftv_y2r_send(p, to.add(from), w as c_int, (w * h - from) * 2) } < 0 {
                    return Err(NO);
                }
                self.busy = true;
            }
            Way::Hard { from, w: fw, h: fh } => {
                if fw > w || fh > h {
                    return Err(NO);
                }
                // SAFETY: both have been checked just now
                unsafe {
                    tile(core::slice::from_raw_parts(from, fw * fh), fw, core::slice::from_raw_parts_mut(to, w * h), w);
                    _ = GSPGPU_FlushDataCache(to.cast(), (w * h * 2) as u32);
                }
            }
        }
        self.took(sys::tick().wrapping_sub(since));
        Ok(true)
    }
    fn painted(&mut self) -> Res<bool> {
        if !self.busy {
            return Ok(true);
        }
        // SAFETY: the thread of the film
        match unsafe { ftv_y2r_poll() } {
            0 => Ok(false),
            1 => {
                self.busy = false;
                Ok(true)
            }
            _ => Err(NO),
        }
    }
    fn skip(&mut self, how: u8) {
        match self.way {
            // SAFETY: as above
            Way::Soft(d) => unsafe { ftv_skip(d, how as c_int, how as c_int) },
            Way::Hard { .. } => unsafe { ftv_mvd_skip(how as c_int) },
            Way::Closed => {}
        }
    }
    fn flush(&mut self) {
        match &mut self.way {
            // SAFETY: as above
            Way::Soft(d) => unsafe { ftv_flush(*d) },
            // it begins again with a whole one
            Way::Hard { .. } => unsafe { ftv_mvd_flush() },
            Way::Closed => {}
        }
    }
    fn gone(&mut self) -> Option<String> {
        let why = self.gone.take()?;
        // what went wrong while it was opened may be the film's own fault
        if let Way::Hard { .. } = self.way {
            GONE.store(true, Release);
        }
        Some(why)
    }
}
impl Drop for Console {
    fn drop(&mut self) {
        self.close();
    }
}
/// Rows of points become tiles of 8 x 8, in the order in which the chip wants them.
fn tile(from: &[u16], w: usize, to: &mut [u16], wide: usize) {
    for (rows, to) in from.chunks_exact(8 * w).zip(to.chunks_exact_mut(8 * wide)) {
        for (x, to) in (0..w).step_by(8).zip(to.as_chunks_mut::<64>().0) {
            for (y, row) in rows.chunks_exact(w).enumerate() {
                let up = (y & 1) << 1 | (y & 2) << 2 | (y & 4) << 3;
                for (i, p) in row[x..x + 8].iter().enumerate() {
                    to[up | i & 1 | (i & 2) << 1 | (i & 4) << 2] = *p;
                }
            }
        }
    }
}

fn run(link: Arc<Link>, open: impl FnOnce() -> Res<Box<dyn Source>>, path: String, new: bool, force: bool) {
    match open() {
        Err(e) => link.fail(e),
        Ok(file) => {
            let most = if new { AHEAD.1 } else { AHEAD.0 };
            let name = files::name(&path);
            if let Some(mut reel) = Reel::open(link.clone(), file, name, Console::new(), new, most, force) {
                sys::wake(Who::Main);
                while !link.shut.load(Acquire) {
                    if let Step::Wait(ms) = reel.step() {
                        // it is looked at again soon: the main thread takes a picture without a word
                        sys::pause(ms.clamp(1, 10));
                    }
                }
            }
        }
    }
    sys::wake(Who::Main);
    STATE.store(LEFT, Release);
}

#[derive(Default)]
pub struct Room {
    new: bool,
    reserved: bool,
    link: Option<Arc<Link>>,
    thread: Option<Thread<()>>,
}
impl Room {
    pub fn new(new: bool) -> Room {
        Room { new, reserved: false, link: None, thread: None }
    }
    fn begin(
        &mut self,
        open: impl FnOnce() -> Res<Box<dyn Source>> + Send + 'static,
        path: &str,
        force: bool,
    ) -> Option<Arc<Link>> {
        if !core::mem::take(&mut self.reserved) {
            return None;
        }
        if LOST.load(Acquire) {
            STATE.store(NONE, Release);
            return None;
        }
        let link = Arc::new(Link::default());
        let Some(mut l) = LINK.get() else {
            STATE.store(NONE, Release);
            return None;
        };
        *l = Some(link.clone());
        drop(l);
        STATE.store(RUNS, Release);
        WENT.iter().for_each(|n| n.store(0, Relaxed));
        if let Some(mut s) = SAID.get() {
            s.clear();
        }
        let (l, path, new) = (link.clone(), String::from(path), self.new);
        self.thread = Thread::new(rank::FILM, if new { 2 } else { 0 }, STACK, move || run(l, open, path, new, force));
        if self.thread.is_none() {
            STATE.store(NONE, Release);
            return None;
        }
        self.link = Some(link.clone());
        Some(link)
    }
    #[cfg(test)]
    fn start(&mut self, film: Vec<u8>) -> Option<Arc<Link>> {
        self.begin(move || Ok(Box::new(made::Bytes(film))), "a.avi", false)
    }
}
impl Projector for Room {
    fn free(&mut self) -> bool {
        if self.link.is_some() {
            return false;
        }
        if let Some(t) = self.thread.take() {
            if STATE.load(Acquire) == RUNS {
                self.thread = Some(t);
                return false;
            }
            if t.over(END_MS).is_err() {
                LOST.store(true, Release);
            }
        }
        // Reserve in the same operation as the check. A still in progress gets another frame to finish.
        self.reserved = self.reserved || STATE.compare_exchange(NONE, RESERVED, AcqRel, Acquire).is_ok();
        self.reserved
    }
    fn open(&mut self, path: &str, force: bool) -> Option<Arc<Link>> {
        let from = String::from(path);
        self.begin(move || Card.open(&from), path, force)
    }
    fn close(&mut self, wait: bool) {
        if core::mem::take(&mut self.reserved) {
            STATE.store(NONE, Release);
        }
        if let Some(link) = self.link.take() {
            link.shut.store(true, Release);
        }
        if wait && self.thread.take().is_some_and(|t| t.over(END_MS).is_err()) {
            LOST.store(true, Release);
        }
    }
    fn tex(&self) -> (u16, u16) {
        let (w, h) = size();
        (w as u16, h as u16)
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        self.close(true);
    }
}

/// The decoder without the chip, for a still
struct Eye {
    decoder: *mut Decoder,
    planes: Planes,
    shot: bool,
}
// the pointers belong to the one job that has it
unsafe impl Send for Eye {}
/// `None` while a film has the decoder or is about to
pub fn lens() -> Option<Box<dyn Lens>> {
    if LOST.load(Acquire) || STATE.compare_exchange(NONE, LOOKS, SeqCst, SeqCst).is_err() {
        return None;
    }
    let planes = Planes { plane: [core::ptr::null(); 3], stride: [0; 3], size: [0; 2], full: 0, bt709: 0, pts: 0 };
    let eye = Eye { decoder: core::ptr::null_mut(), planes, shot: false };
    Some(Box::new(eye))
}
impl Lens for Eye {
    fn open(&mut self, kind: u32, w: u16, h: u16, extra: &[u8]) -> Res<()> {
        if !self.decoder.is_null() {
            return Err(NO);
        }
        // SAFETY: it copies `extra`; `STATE` says that nobody else is in there
        self.decoder = unsafe { ftv_open(kind, w as c_int, h as c_int, extra.as_ptr(), extra.len() as c_int) };
        if self.decoder.is_null() {
            return Err(Error::NoMemory);
        }
        Ok(())
    }
    fn send(&mut self, data: &[u8]) -> Res<()> {
        self.shot = false;
        if self.decoder.is_null() {
            return Err(NO);
        }
        let p = if data.is_empty() { core::ptr::null() } else { data.as_ptr() };
        // SAFETY: it copies what it is given
        match unsafe { ftv_send(self.decoder, p, data.len() as c_int, 0) } {
            1.. => Ok(()),
            _ => Err(NO),
        }
    }
    fn next(&mut self) -> Res<Option<Shot>> {
        self.shot = false;
        if self.decoder.is_null() {
            return Err(NO);
        }
        // SAFETY: the planes stay until the next call for this decoder
        match unsafe { ftv_receive(self.decoder, &mut self.planes) } {
            1 => {
                let side = |n: c_int| u16::try_from(n).ok().filter(|n| *n > 1).ok_or(NO);
                let (w, h) = (side(self.planes.size[0])?, side(self.planes.size[1])?);
                self.shot = self.planes.plane.iter().all(|p| !p.is_null());
                Ok(self.shot.then_some(Shot { w, h, full: self.planes.full != 0, bt709: self.planes.bt709 != 0 }))
            }
            0 => Ok(None),
            _ => Err(NO),
        }
    }
    fn row(&self, plane: usize, y: usize) -> &[u8] {
        let half = (plane > 0) as usize;
        let [w, h] = self.planes.size.map(|n| (n.max(0) as usize + half) >> half);
        if !self.shot || plane > 2 || y >= h {
            return &[];
        }
        // SAFETY: inside the picture; `next` has seen that it is there, and `send` and `flush` take it away. A picture that
        // stands on its head has rows that go upwards
        unsafe {
            let from = self.planes.plane[plane].offset(y as isize * self.planes.stride[plane] as isize);
            core::slice::from_raw_parts(from, w)
        }
    }
    fn flush(&mut self) {
        self.shot = false;
        if !self.decoder.is_null() {
            // SAFETY: as above
            unsafe { ftv_flush(self.decoder) }
        }
    }
}
impl Drop for Eye {
    fn drop(&mut self) {
        if !self.decoder.is_null() {
            // SAFETY: nobody has any of it now
            unsafe { ftv_close(self.decoder) }
        }
        STATE.store(NONE, SeqCst);
    }
}

/// For the chip, between two of its frames
pub enum Picture {
    New {
        w: u32,
        h: u32,
        tiles: *const u16,
    },
    /// The film is over. Once the chip knows the picture no more, `forget`.
    Over,
}
/// Before the link goes, and whenever somebody asks
fn count(link: &Link) {
    WENT[3].store(link.shown.load(Relaxed), Relaxed);
    WENT[4].store(link.lost.load(Relaxed), Relaxed);
}
/// How the last film went: `film: chip, 854x480, 720 pictures shown, 3 left out, at most 12.4 ms for one: p4 p3 r2* r0`
pub fn told(to: &mut String) -> core::fmt::Result {
    if let Some(link) = LINK.get().as_ref().and_then(|l| l.as_ref()) {
        count(link);
    }
    let [way, size, most, shown, lost] = WENT.each_ref().map(|n| n.load(Relaxed));
    if way == 0 {
        return Ok(());
    }
    let way = if way == 1 { "decoder" } else { "chip" };
    write!(to, "film: {way}, {}x{}, {shown} pictures shown, {lost} left out, ", size >> 16, size & 0xFFFF)?;
    write!(to, "at most {}.{} ms for one", most / 10, most % 10)?;
    if let Some(s) = SAID.get().filter(|s| !s.is_empty()) {
        write!(to, ": {}", *s)?;
    }
    writeln!(to)
}
/// A film is being decoded.
pub fn runs() -> bool {
    STATE.load(Relaxed) == RUNS
}
pub fn news() -> bool {
    match STATE.load(Acquire) {
        NONE | LOOKS | RESERVED => false,
        RUNS => LINK.get().is_some_and(|l| l.as_ref().is_some_and(|l| l.due())),
        _ => true,
    }
}
pub fn fetch() -> Option<Picture> {
    match STATE.load(Acquire) {
        NONE | LOOKS | RESERVED => None,
        LEFT => Some(Picture::Over),
        _ => {
            let slot = LINK.get()?.as_ref()?.take()?;
            let ((w, h), at) = (size(), SLOT.load(Acquire));
            // SAFETY: a picture that is ready lies inside of this memory
            (!at.is_null()).then(|| Picture::New { w: w as u32, h: h as u32, tiles: unsafe { at.add(w * h * slot) } })
        }
    }
}
/// The chip does not read the pictures any more.
pub fn forget() {
    if STATE.load(Acquire) != LEFT {
        return;
    }
    let at = SLOT.swap(core::ptr::null_mut(), AcqRel);
    if !at.is_null() && !LOST.load(Acquire) {
        // SAFETY: the thread has ended, and only this one could begin another
        unsafe { linearFree(at) };
    }
    if let Some(link) = LINK.get().and_then(|mut l| l.take()) {
        count(&link);
    }
    STATE.store(NONE, Release);
}

#[cfg(test)]
#[path = "../../crates/video/tests/made/mod.rs"]
mod made;
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    /// Everything that a made-up decoder has open or has been lent
    static OPEN: AtomicUsize = AtomicUsize::new(0);
    static LAST: Mutex<Vec<i64>> = Mutex::new(Vec::new());
    static PLANE: [u8; 1 << 16] = [128; 1 << 16];
    use std::sync::Mutex;
    #[no_mangle]
    extern "C" fn ftv_open(_: u32, _: c_int, _: c_int, _: *const u8, _: c_int) -> *mut Decoder {
        OPEN.fetch_add(1, SeqCst);
        core::ptr::dangling_mut()
    }
    #[no_mangle]
    extern "C" fn ftv_send(_: *mut Decoder, p: *const u8, _: c_int, pts: i64) -> c_int {
        let mut l = LAST.lock().unwrap();
        if !p.is_null() {
            l.push(pts);
        }
        1
    }
    #[no_mangle]
    unsafe extern "C" fn ftv_receive(_: *mut Decoder, to: *mut Planes) -> c_int {
        let Some(pts) = LAST.lock().unwrap().pop() else { return 0 };
        *to = Planes { plane: [PLANE.as_ptr(); 3], stride: [320, 160, 160], size: [320, 240], full: 0, bt709: 0, pts };
        1
    }
    #[no_mangle]
    extern "C" fn ftv_skip(_: *mut Decoder, _: c_int, _: c_int) {}
    #[no_mangle]
    extern "C" fn ftv_flush(_: *mut Decoder) {
        LAST.lock().unwrap().clear();
    }
    #[no_mangle]
    extern "C" fn ftv_close(_: *mut Decoder) {
        OPEN.fetch_sub(1, SeqCst);
    }
    #[no_mangle]
    extern "C" fn ftv_y2r_open(_: c_int, _: c_int) -> c_int {
        OPEN.fetch_add(1, SeqCst);
        0
    }
    #[no_mangle]
    unsafe extern "C" fn ftv_y2r_send(p: *const Planes, to: *mut u16, pitch: c_int, bytes: usize) -> c_int {
        assert!([(512, 512 * 256 * 2), (1024, 1024 * 512 * 2)].contains(&(pitch, bytes)) && (*p).size == [320, 240]);
        core::slice::from_raw_parts_mut(to, bytes / 2).fill(((*p).pts / 1000) as u16);
        0
    }
    #[no_mangle]
    extern "C" fn ftv_y2r_poll() -> c_int {
        1
    }
    #[no_mangle]
    extern "C" fn ftv_y2r_close() -> c_int {
        OPEN.fetch_sub(1, SeqCst);
        0
    }
    /// A made-up video chip, which breaks at its hundredth picture
    static CHIP: Mutex<(usize, u32, Option<i64>)> = Mutex::new((0, 0, None));
    #[no_mangle]
    extern "C" fn ftv_mvd_open(w: c_int, h: c_int, _: *const u8, _: usize, to: *mut u16, bytes: usize) -> c_int {
        assert_eq!((w, h, bytes), (640, 480, 640 * 480 * 2));
        OPEN.fetch_add(1, SeqCst);
        *CHIP.lock().unwrap() = (to as usize, 0, None);
        0
    }
    #[no_mangle]
    extern "C" fn ftv_mvd_send(_: *const u8, _: usize, pts: i64) -> c_int {
        let mut c = CHIP.lock().unwrap();
        c.1 += 1;
        c.2 = Some(pts);
        if c.1 < 100 {
            0
        } else {
            FAILED
        }
    }
    #[no_mangle]
    unsafe extern "C" fn ftv_mvd_next(pts: *mut i64) -> c_int {
        let mut c = CHIP.lock().unwrap();
        let Some(t) = c.2.take() else { return 0 };
        *pts = t;
        core::slice::from_raw_parts_mut(c.0 as *mut u16, 640 * 480).fill((t / 1000) as u16);
        1
    }
    #[no_mangle]
    extern "C" fn ftv_mvd_skip(_: c_int) {}
    #[no_mangle]
    extern "C" fn ftv_mvd_flush() {
        CHIP.lock().unwrap().2 = None;
    }
    #[no_mangle]
    extern "C" fn ftv_mvd_close() {
        OPEN.fetch_sub(1, SeqCst);
    }
    #[no_mangle]
    extern "C" fn ftv_mvd_lost() -> bool {
        false
    }
    #[no_mangle]
    unsafe extern "C" fn ftv_mvd_why(step: *mut *const c_char) -> i32 {
        *step = c"packet".as_ptr();
        0xC920181Au32 as i32
    }
    #[no_mangle]
    extern "C" fn ftv_mvd_said() -> *const c_char {
        c"p4 p3 r2* r0".as_ptr()
    }
    #[no_mangle]
    extern "C" fn GSPGPU_FlushDataCache(_: *const c_void, _: u32) -> i32 {
        0
    }
    #[no_mangle]
    unsafe extern "C" fn linearMemAlign(bytes: usize, align: usize) -> *mut u16 {
        OPEN.fetch_add(1, SeqCst);
        let layout = std::alloc::Layout::from_size_align(bytes + 128, align).unwrap();
        let p = std::alloc::alloc(layout);
        *p.cast::<usize>() = bytes;
        p.add(128).cast()
    }
    #[no_mangle]
    unsafe extern "C" fn linearFree(p: *mut u16) {
        OPEN.fetch_sub(1, SeqCst);
        let p = p.cast::<u8>().sub(128);
        std::alloc::dealloc(p, std::alloc::Layout::from_size_align(*p.cast::<usize>() + 128, 128).unwrap());
    }

    fn wait(what: &str, mut f: impl FnMut() -> bool) {
        for _ in 0..5_000 {
            if f() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("{what}");
    }
    /// The whole way of the pictures, with real threads: opened, shown, another place, closed in the middle, and all of it again.
    #[test]
    fn a_film_from_beginning_to_end() {
        let _alone = crate::eye::tests::alone();
        let mut room = Room::default();
        let film = made::avi(8, 320);
        for round in 0..20 {
            wait("free", || {
                if news() {
                    fetch();
                    forget();
                }
                room.free()
            });
            assert_eq!((OPEN.load(SeqCst), room.link.is_some()), (0, false));
            let link = room.start(film.clone()).unwrap();
            wait("open", || link.told().is_some_and(|t| t.0 == ft_video::reel::State::Runs));
            assert_eq!(room.tex(), (512, 256));
            for to in [0, 3_000, 5_500] {
                wait("asked", || link.go(to, false, 0));
                wait("ready", || link.ready());
                let mut seen = 0;
                for ms in (to..to + 400).step_by(40) {
                    link.at(ms);
                    wait("the next one", news);
                    // the thread may have its hand on it at this moment: the chip gets it one frame later
                    let mut next = None;
                    wait("the picture", || {
                        next = fetch();
                        next.is_some()
                    });
                    let Some(Picture::New { w: 512, h: 256, tiles }) = next else { panic!("no picture") };
                    // SAFETY: it is lent until the next one
                    let (first, last) = unsafe { (*tiles, *tiles.add(512 * 256 - 1)) };
                    assert!(
                        first == last && (ms.saturating_sub(20)..ms + 41).contains(&(first as u32)),
                        "{ms}: {first} {last}"
                    );
                    seen += 1;
                }
                assert_eq!(seen, 10);
            }
            room.close(round % 2 == 0);
        }
        wait("over", || matches!(fetch(), Some(Picture::Over)));
        forget();
        wait("the end", || room.free());
        assert_eq!(OPEN.load(SeqCst), 0);
        assert!(fetch().is_none());
    }
    #[test]
    fn two_huge_eyes_do_not_fit() {
        let info = Info { width: 480, height: 32769, other: Some(1), ..Info::default() };
        assert_eq!(Console::room(&info), Err(Error::TooBig));
    }
    /// One decoder in the whole player: a film waits until a still has given it back, and no still begins while a film wants to.
    #[test]
    fn a_still_and_a_film() {
        let _alone = crate::eye::tests::alone();
        let mut room = Room::default();
        let still = {
            let mut l = lens().unwrap();
            assert!(lens().is_none() && !news() && fetch().is_none());
            l.open(1, 320, 240, &[]).unwrap();
            assert!(l.open(1, 320, 240, &[]).is_err() && l.row(0, 0).is_empty());
            l.send(&[1; 9]).unwrap();
            assert_eq!(l.next(), Ok(Some(Shot { w: 320, h: 240, full: false, bt709: false })));
            assert_eq!(
                [l.row(0, 239).len(), l.row(1, 119).len(), l.row(0, 240).len(), l.row(1, 120).len()],
                [320, 160, 0, 0]
            );
            l.flush();
            assert!(l.row(0, 0).is_empty() && l.next() == Ok(None));
            l
        };
        assert!(!room.free() && room.start(made::avi(1, 320)).is_none());
        drop(still);
        assert_eq!(OPEN.load(SeqCst), 0);
        // it has been told that it is free: nobody comes in between
        assert!(room.free() && lens().is_none() && room.free());
        assert!(!news() && fetch().is_none());
        let mut other = Room::default();
        assert!(!other.free());
        other.close(false);
        assert!(lens().is_none());
        assert!(room.start(made::avi(1, 320)).is_some() && lens().is_none());
        room.close(true);
        wait("over", || matches!(fetch(), Some(Picture::Over)));
        assert!(lens().is_none(), "the chip still reads the last picture");
        forget();
        // somebody wanted a film and went away
        assert!(room.free() && lens().is_none());
        room.close(false);
        assert!(lens().is_some() && lens().is_some());
    }
    /// A broken chip is reported once. Only the full build can continue H.264 in software.
    #[test]
    fn the_chip_breaks() {
        let _alone = crate::eye::tests::alone();
        let mut room = Room::new(true);
        for round in 0..2 {
            wait("free", || {
                if news() {
                    fetch();
                    forget();
                }
                room.free()
            });
            let link = room.start(made::h264(8, (640, 480))).unwrap();
            wait("asked", || link.go(0, false, 0));
            let refused = || {
                !ft_media::ALL_CODECS
                    && matches!(link.told(), Some((ft_video::reel::State::Failed(Error::Unsupported("video")), _)))
            };
            if round == 0 || ft_media::ALL_CODECS {
                wait("ready", || link.ready());
                for ms in (0..7_000).step_by(40) {
                    link.at(ms);
                    wait("the next one", || news() || (3_960..5_040).contains(&ms) || refused());
                    if refused() {
                        break;
                    }
                    fetch();
                }
            }
            if ft_media::ALL_CODECS {
                let mut page = String::new();
                told(&mut page).unwrap();
                assert!(page.starts_with("film: decoder, 640x480, 1"), "{page}");
                assert_eq!(page.ends_with(" ms for one: p4 p3 r2* r0\n"), round == 0, "{page}");
            } else {
                wait("no software decoder", refused);
                assert!(GONE.load(Acquire));
            }
            let line = link.trouble.get().unwrap().take();
            assert_eq!(line.as_deref(), (round == 0).then_some("film: video chip: packet C920181A"));
            room.close(true);
        }
        wait("over", || matches!(fetch(), Some(Picture::Over)));
        forget();
        wait("the end", || room.free());
        GONE.store(false, Release);
        assert_eq!(OPEN.load(SeqCst), 0);
    }
    #[test]
    fn tiles() {
        let from: Vec<u16> = (0..32 * 16).collect();
        let mut to = vec![0; 64 * 16];
        tile(&from, 32, &mut to, 64);
        for y in 0..16 {
            for x in 0..32 {
                let bits = |n: usize| n & 1 | (n & 2) << 1 | (n & 4) << 2;
                let at = (y / 8 * 8) * 64 + (x / 8) * 64 + (bits(x) | bits(y) << 1);
                assert_eq!(to[at], (y * 32 + x) as u16);
            }
        }
    }
}
