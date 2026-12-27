// SPDX-License-Identifier: GPL-3.0-only
//! Two ways out (NDSP and CSND) behind one face, and a small player: card -> decoder -> rate -> ring -> output.
use crate::sys::*;
use alloc::{boxed::Box, sync::Arc, vec, vec::Vec};
use core::{
    cell::UnsafeCell,
    ffi::c_void,
    sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering::*},
};
use fliptune_core::{
    resample::Resampler,
    tone::chime,
    verdict::{Codec, Out},
    CSND_RATE, CSND_TIMER, NDSP_RATE,
};

pub const HUNG: i32 = -0x0DEAD;
/// What a helper thread was last seen holding when it did not come back. Nothing it may still touch is freed or used again,
/// no further step is started, and the program does not end by itself any more: the user is asked to switch the console off.
static LOST: AtomicU32 = AtomicU32::new(0);
pub const DECODER: u32 = 4;
fn bit(o: Out) -> u32 {
    if o == Out::Csnd {
        2
    } else {
        1
    }
}
pub fn lose(what: u32) {
    LOST.fetch_or(what, AcqRel);
}
pub fn lost(what: u32) -> bool {
    LOST.load(Acquire) & what != 0
}
pub fn all_back() -> bool {
    LOST.load(Acquire) == 0
}
pub fn rate(o: Out) -> f64 {
    if o == Out::Csnd {
        CSND_RATE
    } else {
        NDSP_RATE
    }
}

// ---------------------------------------------------------------- opening and closing, never waiting for ever
/// Returns the system's code (0 = fine) and how long it took. A call that does not come back is left behind in its own thread.
pub fn open(o: Out) -> (i32, f32) {
    let t = now();
    if lost(bit(o)) {
        return (HUNG, 0.0);
    }
    let code = Arc::new(AtomicI32::new(1));
    let c = code.clone();
    let f = Box::new(move || {
        #[cfg(feature = "sim")]
        crate::steps::sim::opening(o);
        let mut ch = 0;
        let r = unsafe {
            match o {
                Out::Open => p_ndsp_open(),
                Out::Csnd => p_csnd_open(&mut ch),
            }
        };
        c.store(if r == 1 { 0 } else { r }, Release)
    });
    let Some(h) = Thread::new(64 * 1024, -1, -2, f) else { return (-1, 0.0) };
    if !h.join(6000) {
        lose(bit(o));
        return (HUNG, since(t));
    }
    (code.load(Acquire), since(t))
}
pub fn close(o: Out) -> bool {
    if lost(bit(o)) {
        return false;
    }
    let Some(h) = Thread::new(
        64 * 1024,
        -1,
        -2,
        Box::new(move || unsafe {
            if o == Out::Csnd {
                p_csnd_close()
            } else {
                p_ndsp_close()
            }
        }),
    ) else {
        lose(bit(o));
        return false;
    };
    let ok = h.join(6000);
    if !ok {
        lose(bit(o))
    }
    ok
}

// ---------------------------------------------------------------- something that is playing
#[derive(Default)]
struct Ctl {
    stop: AtomicBool,
    hush: u32,
    late: AtomicU32,
    played: AtomicU32,
    code: AtomicI32,
    live: AtomicBool,
    sure: AtomicBool,
}
impl Ctl {
    /// Told to stop, or everything has to be silent because the console is about to leave.
    fn over(&self) -> bool {
        if HUSH.load(Acquire) != self.hush {
            self.code.store(AWAY, Release);
            return true;
        }
        self.stop.load(Acquire)
    }
}
pub struct Voice {
    o: Out,
    ctl: Arc<Ctl>,
    thread: Option<Thread>,
    t0: u64,
}
type Fill = Box<dyn FnMut(&mut [i16]) + Send>;
const NBUF: i32 = 4;
const NFRAMES: usize = 512;
const LOOP: u32 = 8192; // CSND: about 172 ms that go round
const AHEAD: u32 = 3840; // written ahead of the playing place: 80 ms
const TICKS_PER_FRAME: u64 = CSND_TIMER as u64 * 4; // both clocks come from the same crystal
const SURE: f32 = 40.0; // CSND: when the start took longer than this, nobody knows where it is playing
pub const VAGUE: i32 = -4;
/// The sound was ended because the console went to sleep or to the HOME menu: that says nothing about the output.
pub const AWAY: i32 = -50;

/// Both return true once the output is known to be still.
fn ndsp(ctl: &Ctl, mut fill: Fill) -> bool {
    unsafe {
        if !p_ndsp_start(NFRAMES as i32, NBUF) {
            ctl.code.store(-1, Relaxed);
            return true;
        }
        let (mut first, mut fed, mut moved, mut still) = (true, 0u32, now(), false);
        ctl.sure.store(true, Relaxed);
        while !ctl.over() {
            let wait = p_ndsp_waiting() as u32;
            let played = (fed - wait) * NFRAMES as u32;
            if !first && wait == 0 {
                ctl.late.fetch_add(1, Relaxed);
            }
            // full buffers that nobody takes are silence too: four of them last 62 ms
            if played != ctl.played.load(Relaxed) {
                ctl.played.store(played, Relaxed);
                moved = now();
                still = false
            } else if !still && since(moved) > 150.0 {
                still = true;
                ctl.late.fetch_add(1, Relaxed);
            }
            loop {
                let i = p_ndsp_free();
                if i < 0 {
                    break;
                }
                fill(core::slice::from_raw_parts_mut(p_ndsp_buf(i), NFRAMES * 2));
                p_ndsp_queue(i, NFRAMES as i32);
                fed += 1;
                if ctl.over() {
                    break;
                }
            }
            if first {
                first = false;
                ctl.live.store(true, Release)
            }
            p_ndsp_wait(8000);
        }
        p_ndsp_stop()
    }
}
fn csnd(ctl: &Ctl, mut fill: Fill) -> bool {
    unsafe {
        let mem = p_linear(LOOP * 4) as *mut i16;
        if mem.is_null() {
            ctl.code.store(-1, Relaxed);
            return true;
        }
        let (l, r) = (mem, mem.add(LOOP as usize));
        let mut tmp = vec![0i16; 512];
        let mut put = |at: u64| {
            fill(&mut tmp);
            let a = (at % LOOP as u64) as usize;
            for (i, f) in tmp.chunks_exact(2).enumerate() {
                *l.add(a + i) = f[0];
                *r.add(a + i) = f[1]
            }
            p_flush(l.add(a) as *const c_void, 512);
            p_flush(r.add(a) as *const c_void, 512);
        };
        let mut wrote = 0u64;
        while wrote < AHEAD as u64 {
            put(wrote);
            wrote += 256
        }
        // the rest must be silent, not whatever the memory held
        for i in wrote as usize..LOOP as usize {
            *l.add(i) = 0;
            *r.add(i) = 0
        }
        p_flush(mem as *const c_void, LOOP * 4);
        // the hardware goes round in this memory by itself: it is given back only when both channels are known to be still
        let quiet = || {
            core::ptr::write_bytes(mem as *mut u8, 0, LOOP as usize * 4);
            p_flush(mem as *const c_void, LOOP * 4);
            let still = p_csnd_stop();
            if still {
                p_linear_free(mem as *mut c_void)
            }
            still
        };
        let (mut t0, mut t1) = (0u64, 0u64);
        let mut rc = p_csnd_start(l, r, LOOP, CSND_TIMER, &mut t0, &mut t1);
        if rc == 0 && ms(t1 - t0) > SURE {
            rc = VAGUE
        }
        if rc != 0 {
            let still = quiet();
            ctl.code.store(rc, Release);
            return still;
        }
        let at = |t: u64| (t - t0) / TICKS_PER_FRAME;
        ctl.live.store(true, Release);
        // The place is reckoned from the clock, so the channels themselves are asked again and again whether they run at all.
        // "No" counts as a break. No answer from the beginning counts as nothing, and then nobody may say that this output works.
        let (mut asked, mut asks, mut still) = (0u64, 0u32, false);
        while !ctl.over() {
            if since(asked) > if asks < 6 { 30.0 } else { 200.0 } {
                asked = now();
                asks += 1;
                let sure = ctl.sure.load(Relaxed);
                match p_csnd_playing() {
                    1 => {
                        ctl.sure.store(true, Relaxed);
                        still = false
                    }
                    r => {
                        if sure || r == 0 && asks >= 6 {
                            if !still {
                                ctl.late.fetch_add(1, Relaxed);
                            }
                            still = true
                        }
                    }
                }
            }
            let play = at(now());
            if !still {
                ctl.played.store(play as u32, Relaxed)
            }
            if play + 64 >= wrote {
                ctl.late.fetch_add(1, Relaxed);
                wrote = (play + 512) & !255
            } // fell behind: jump, and say so
            while wrote < play + AHEAD as u64 {
                put(wrote);
                wrote += 256;
                if ctl.over() {
                    break;
                }
            }
            p_sleep_us(5000);
        }
        quiet()
    }
}
impl Voice {
    pub fn start(o: Out, fill: Fill) -> Result<Voice, i32> {
        if !all_back() || ending() {
            return Err(HUNG);
        }
        let ctl = Arc::new(Ctl { hush: HUSH.load(Acquire), ..Ctl::default() });
        let c = ctl.clone();
        PLAYING.fetch_add(1, AcqRel);
        let Some(t) = Thread::new(
            24 * 1024,
            -4,
            -2,
            Box::new(move || {
                let still = if o == Out::Csnd { csnd(&c, fill) } else { ndsp(&c, fill) };
                #[cfg(feature = "sim")]
                crate::steps::sim::stopping(o);
                if still {
                    PLAYING.fetch_sub(1, AcqRel);
                } else {
                    lose(bit(o))
                }
            }),
        ) else {
            PLAYING.fetch_sub(1, AcqRel);
            return Err(-1);
        };
        let mut v = Voice { o, ctl, thread: Some(t), t0: now() };
        while !v.ctl.live.load(Acquire) {
            let e = v.ctl.code.load(Acquire);
            if e != 0 {
                return Err(e);
            }
            if since(v.t0) > 1500.0 {
                return Err(HUNG);
            }
            sleep(1)
        }
        v.t0 = now();
        Ok(v)
    }
    /// Ended by the console leaving, not by us.
    pub fn away(&self) -> bool {
        self.ctl.code.load(Acquire) == AWAY
    }
    /// The output itself says that it runs. Without that, silence and sound look the same from here.
    pub fn sure(&self) -> bool {
        self.ctl.sure.load(Relaxed)
    }
    /// Times the output ran dry or stood still.
    pub fn late(&self) -> u32 {
        self.ctl.late.load(Relaxed)
    }
    /// Did as much go out as the time that went by asks for? One tenth and 100 ms are forgiven.
    pub fn flowed(&self) -> bool {
        let due = since(self.t0) as f64 * rate(self.o) / 1000.0;
        self.ctl.played.load(Relaxed) as f64 >= due * 0.9 - rate(self.o) * 0.1
    }
    fn end(&mut self) -> bool {
        self.ctl.stop.store(true, Release);
        match self.thread.take() {
            None => !lost(bit(self.o)),
            Some(t) => {
                if !t.join(1500) {
                    lose(bit(self.o))
                }
                !lost(bit(self.o))
            }
        }
    }
    /// Returns once the output is silent. The time it took is part of what is being measured.
    pub fn stop(mut self) -> bool {
        self.end()
    }
}
impl Drop for Voice {
    fn drop(&mut self) {
        self.end();
    }
}

// ---------------------------------------------------------------- the ring between decoder and output: one writer, one reader
pub struct Ring {
    buf: Box<[UnsafeCell<u32>]>,
    w: AtomicU32,
    r: AtomicU32,
    pub dry: AtomicU32,
    pub low: AtomicU32,
    pub on: AtomicBool,
    pub quit: AtomicBool,
    pub work: AtomicU32,
    pub bad: AtomicI32,
    pub cue: AtomicBool,
}
unsafe impl Sync for Ring {}
unsafe impl Send for Ring {}
pub const RING: u32 = 32768;
impl Ring {
    pub fn new() -> Arc<Ring> {
        Arc::new(Ring {
            buf: (0..RING).map(|_| UnsafeCell::new(0)).collect(),
            w: AtomicU32::new(0),
            r: AtomicU32::new(0),
            dry: AtomicU32::new(0),
            low: AtomicU32::new(u32::MAX),
            on: AtomicBool::new(false),
            quit: AtomicBool::new(false),
            work: AtomicU32::new(0),
            bad: AtomicI32::new(0),
            cue: AtomicBool::new(false),
        })
    }
    pub fn held(&self) -> u32 {
        self.w.load(Acquire).wrapping_sub(self.r.load(Acquire))
    }
    fn push(&self, x: &[i16]) {
        let w = self.w.load(Relaxed);
        for (i, f) in x.chunks_exact(2).enumerate() {
            unsafe {
                *self.buf[(w.wrapping_add(i as u32) % RING) as usize].get() =
                    f[0] as u16 as u32 | (f[1] as u16 as u32) << 16
            }
        }
        self.w.store(w.wrapping_add(x.len() as u32 / 2), Release);
    }
    /// Fills `x`; what is missing becomes silence and is counted.
    pub fn pull(&self, x: &mut [i16]) {
        if !self.on.load(Acquire) {
            x.fill(0);
            return;
        }
        let held = self.held();
        self.low.fetch_min(held, Relaxed);
        let want = x.len() as u32 / 2;
        let n = held.min(want);
        let r = self.r.load(Relaxed);
        for (i, f) in x.chunks_exact_mut(2).enumerate() {
            if (i as u32) < n {
                let v = unsafe { *self.buf[(r.wrapping_add(i as u32) % RING) as usize].get() };
                f[0] = v as i16;
                f[1] = (v >> 16) as i16
            } else {
                f[0] = 0;
                f[1] = 0
            }
        }
        self.r.store(r.wrapping_add(n), Release);
        if n < want {
            self.dry.fetch_add(1, Relaxed);
        }
    }
}

// ---------------------------------------------------------------- the clips built into the app
pub struct Clip {
    pub codec: i32,
    pub rate: i32,
    pub ch: i32,
    pub packets: u32,
    pub frames: u32,
    pub max: usize,
    pub extra: &'static [u8],
    pub data: &'static [u8],
}
fn word(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}
macro_rules! clip {
    ($f:literal) => {
        include_bytes!(concat!("../../codec/clips/", $f))
    };
}
pub fn raw(c: Codec) -> &'static [u8] {
    match c {
        Codec::Mp3 => clip!("mp3.fpk"),
        Codec::HeAac => clip!("heaac.fpk"),
        Codec::Flac => clip!("flac.fpk"),
        Codec::Opus => clip!("opus.fpk"),
    }
}
/// CRC-32 of the sound the ARM build makes of each clip (codec/clips/expected.txt).
pub fn expect(c: Codec, fixed: bool) -> u32 {
    match c {
        Codec::Mp3 => 0x1841_bdbb,
        Codec::HeAac if fixed => 0x8035_d867,
        Codec::HeAac => 0xe9cf_e6ee,
        Codec::Flac => 0x4e2f_a91e,
        Codec::Opus => 0xff5d_4c53,
    }
}
pub fn clip(c: Codec) -> Clip {
    let d = raw(c);
    let n = word(d, 28) as usize;
    let at = 32 + (n + 3 & !3);
    Clip {
        codec: word(d, 4) as i32,
        rate: word(d, 8) as i32,
        ch: word(d, 12) as i32,
        packets: word(d, 16),
        frames: word(d, 20),
        max: word(d, 24) as usize,
        extra: &d[32..32 + n],
        data: &d[at..],
    }
}
pub struct Dec(*mut c_void);
unsafe impl Send for Dec {}
impl Dec {
    pub fn new(c: &Clip, fixed: bool) -> Result<Dec, i32> {
        let mut e = 0;
        let d = unsafe {
            dec_open(if fixed { 3 } else { c.codec }, c.rate, c.ch, c.extra.as_ptr(), c.extra.len() as i32, &mut e)
        };
        if d.is_null() {
            Err(if e == 0 { -1 } else { e })
        } else {
            Ok(Dec(d))
        }
    }
    /// `out` holds pairs of left-justified 32-bit numbers. Returns pairs made.
    /// A packet that suddenly speaks of another rate is an error, not music.
    pub fn go(&mut self, p: &[u8], out: &mut [i32], rate: i32) -> i32 {
        let mut r = 0;
        let n =
            unsafe { dec_packet(self.0, p.as_ptr(), p.len() as i32, out.as_mut_ptr(), out.len() as i32 / 2, &mut r) };
        if n > 0 && r != rate {
            -40
        } else {
            n
        }
    }
    pub fn flush(&mut self) {
        unsafe { dec_flush(self.0) }
    }
}
impl Drop for Dec {
    fn drop(&mut self) {
        unsafe { dec_close(self.0) }
    }
}

// ---------------------------------------------------------------- reading packets from the card, a block at a time
struct Reader {
    f: *mut c_void,
    start: u32,
    size: u32,
    at: u32,
    buf: Vec<u8>,
    have: usize,
    pos: usize,
}
unsafe impl Send for Reader {}
impl Reader {
    fn open(path: &str, start: u32, size: u32) -> Option<Reader> {
        let f = unsafe { p_open(crate::journal::c(path).as_ptr(), crate::journal::c("rb").as_ptr()) };
        if f.is_null() {
            return None;
        }
        let mut r = Reader { f, start, size, at: 0, buf: vec![0; 32768], have: 0, pos: 0 };
        r.rewind().then_some(r)
    }
    fn rewind(&mut self) -> bool {
        self.at = 0;
        self.have = 0;
        self.pos = 0;
        unsafe { p_seek(self.f, self.start) }
    }
    fn take(&mut self, mut out: &mut [u8]) -> bool {
        while !out.is_empty() {
            if self.pos == self.have {
                let n = (self.size - self.at).min(self.buf.len() as u32);
                if n == 0 {
                    return false;
                }
                let g = unsafe { p_read(self.f, self.buf.as_mut_ptr(), n) };
                if g <= 0 {
                    return false;
                }
                self.have = g as usize;
                self.pos = 0;
                self.at += g as u32
            }
            let n = (self.have - self.pos).min(out.len());
            out[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
            self.pos += n;
            let t = out;
            out = &mut t[n..];
        }
        true
    }
}
impl Drop for Reader {
    fn drop(&mut self) {
        unsafe {
            p_close(self.f);
        }
    }
}

/// Plays a clip round and round until told to stop. `file`: the test file and where this clip lies in it.
pub struct Player {
    pub ring: Arc<Ring>,
    voice: Option<Voice>,
    thread: Option<Thread>,
    t0: u64,
    rate: f64,
}
impl Player {
    /// `ear`: how loud, against `gain`, when a plug is in, at whatever moment it goes in. The song always rises from nothing within a second.
    pub fn start(o: Out, c: Codec, fixed: bool, file: Option<(&str, u32)>, gain: f32, ear: f32) -> Result<Player, i32> {
        if !all_back() {
            return Err(HUNG);
        }
        let k = clip(c);
        let mut dec = Dec::new(&k, fixed)?;
        let skip = (raw(c).len() - k.data.len()) as u32;
        let mut rd = match file {
            Some((p, at)) => Some(Reader::open(p, at + skip, k.data.len() as u32).ok_or(-20)?),
            None => None,
        };
        let ring = Ring::new();
        let g = ring.clone();
        let to = rate(o);
        let base = unsafe { p_prio() };
        let work = move || {
            let mut rs = Resampler::new(k.rate as f64, to);
            let mut pcm = vec![0i32; 8192 * 2];
            let mut out = vec![0i16; 2048 * 2];
            let mut pkt = vec![0u8; k.max + 64];
            let (mut mem, mut left) = (0usize, k.packets);
            let mut high = false;
            while !g.quit.load(Acquire) && !ending() {
                let held = g.held();
                // in peace the pictures go first; when the ring runs low the music does
                if !high && held < RING * 3 / 10 {
                    high = true;
                    unsafe { p_set_prio(base - 1) }
                } else if high && held > RING * 6 / 10 {
                    high = false;
                    unsafe { p_set_prio(base + 1) }
                }
                if held > RING - 9000 {
                    sleep(6);
                    continue;
                }
                let t = now();
                // any error ends the song at once: trying again would only keep the processor busy
                if left == 0 {
                    left = k.packets;
                    mem = 0;
                    dec.flush();
                    if rd.as_mut().is_some_and(|r| !r.rewind()) {
                        g.bad.store(-20, Relaxed);
                        break;
                    }
                }
                let n = match &mut rd {
                    Some(r) => {
                        let mut h = [0u8; 4];
                        if !r.take(&mut h) {
                            g.bad.store(-21, Relaxed);
                            break;
                        }
                        let n = u32::from_le_bytes(h) as usize;
                        if n > k.max || !r.take(&mut pkt[..n]) {
                            g.bad.store(-22, Relaxed);
                            break;
                        }
                        n
                    }
                    None => {
                        let n = word(k.data, mem) as usize;
                        pkt[..n].copy_from_slice(&k.data[mem + 4..mem + 4 + n]);
                        mem += 4 + n;
                        n
                    }
                };
                left -= 1;
                let m = dec.go(&pkt[..n], &mut pcm, k.rate);
                if m < 0 {
                    g.bad.store(m, Relaxed);
                    break;
                }
                let mut at = 0;
                let end = m as usize * 2;
                loop {
                    let (u, v) = rs.run(&pcm[at..end], &mut out, gain);
                    at += u * 2;
                    g.push(&out[..v * 2]);
                    if at == end && v < out.len() / 2 {
                        break;
                    }
                }
                g.work.fetch_add(((now() - t) >> 8) as u32, Relaxed);
            }
        };
        let thread = Thread::new(96 * 1024, -1, -2, Box::new(work)).ok_or(-1)?;
        let mut p = Player { ring, voice: None, thread: Some(thread), t0: now(), rate: to };
        let t = now();
        while p.ring.held() < RING * 6 / 10 {
            let e = p.ring.bad.load(Relaxed);
            if e != 0 {
                return Err(e);
            }
            if since(t) > 5000.0 {
                return Err(-23);
            }
            sleep(2)
        }
        // the bell is laid over the song, again and again, so that there is always sound when the plug is pulled
        let g = p.ring.clone();
        let every = (to * 4.0) as u32;
        let mut bell = 0u32;
        #[cfg(feature = "sim")]
        crate::steps::sim::song_begins();
        let (mut k, up) = (0.0f32, 1.0 / to as f32);
        p.voice = Some(Voice::start(
            o,
            Box::new(move |x| {
                g.pull(x);
                #[cfg(feature = "sim")]
                crate::steps::sim::handed(x);
                let top = if crate::steps::headset() == 1 { ear } else { 1.0 };
                if k > top {
                    k = top
                }
                if k < 1.0 && g.on.load(Relaxed) {
                    for f in x.chunks_exact_mut(2) {
                        k = (k + up).min(top);
                        for v in f {
                            *v = (*v as f32 * k) as i16
                        }
                    }
                }
                if g.cue.load(Relaxed) {
                    for f in x.chunks_exact_mut(2) {
                        let y = (chime(to, bell % every) * 0.25 * 32767.0) as i32;
                        bell += 1;
                        for v in f {
                            *v = (*v as i32 + y).clamp(-32768, 32767) as i16
                        }
                    }
                }
            }),
        )?);
        p.ring.work.store(0, Relaxed);
        p.ring.low.store(u32::MAX, Relaxed);
        p.t0 = now();
        p.ring.on.store(true, Release);
        Ok(p)
    }
    /// Breaks so far, whatever their cause.
    pub fn breaks(&self) -> u32 {
        self.ring.dry.load(Relaxed) + self.voice.as_ref().map_or(0, |v| v.late())
    }
    /// Something other than speed that went wrong: reading, decoding, or an output that takes no sound.
    pub fn code(&self) -> i32 {
        let e = self.ring.bad.load(Relaxed);
        if e != 0 {
            e
        } else {
            self.voice.as_ref().map_or(0, |v| {
                if v.away() {
                    AWAY
                } else if !v.flowed() {
                    -30
                } else if !v.sure() {
                    -31
                } else {
                    0
                }
            })
        }
    }
    pub fn bell(&self) {
        self.ring.cue.store(true, Relaxed)
    }
    pub fn low_ms(&self) -> f32 {
        let l = self.ring.low.load(Relaxed);
        if l == u32::MAX {
            0.0
        } else {
            (l as f64 * 1000.0 / self.rate) as f32
        }
    }
    /// Share of the time spent reading, decoding and converting, in percent.
    pub fn busy(&self) -> f32 {
        (self.ring.work.load(Relaxed) as f64 * 256.0 / (now() - self.t0).max(1) as f64 * 100.0) as f32
    }
    /// None: there was nothing playing that could be stopped.
    pub fn mute(&mut self) -> Option<bool> {
        let r = self.voice.take().map(|v| v.stop());
        #[cfg(feature = "sim")]
        if r == Some(true) {
            crate::steps::sim::song_ended()
        }
        r
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.mute();
        self.ring.quit.store(true, Release);
        if let Some(t) = self.thread.take() {
            if !t.join(3000) {
                lose(DECODER)
            }
        }
    }
}
