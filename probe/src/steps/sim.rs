// SPDX-License-Identifier: GPL-3.0-only
//! Stands in for the hands and the room when the app runs in an emulator. Results from this build say so.
use super::*;
use core::sync::atomic::AtomicI32;
static HEADSET: AtomicI32 = AtomicI32::new(0);
static LID: AtomicI32 = AtomicI32::new(1);
static DUE: AtomicU32 = AtomicU32::new(0);
static NEXT: AtomicI32 = AtomicI32::new(-1);
fn tenths() -> u32 {
    (now() / 26_811_186) as u32
}
// what the pretend user does, from sdmc:/3ds/fliptune-sim.txt: "model 3", "new 0", "nophones", "quiet", "cut 20", "leave 4", "panic 10", "helper 10" (a helper thread breaks), "gone 10" (the system closes the app), "hang 1" (opening output 1 never comes back), "stay 1" (output 1 never stops)
static CUT_AT: AtomicI32 = AtomicI32::new(-1);
static LEAVE: AtomicI32 = AtomicI32::new(-1);
static NOPHONES: AtomicBool = AtomicBool::new(false);
static QUIET: AtomicBool = AtomicBool::new(false);
static PANIC: AtomicI32 = AtomicI32::new(-1);
static HELPER: AtomicI32 = AtomicI32::new(-1);
static GONE: AtomicI32 = AtomicI32::new(-1);
static HANG: AtomicI32 = AtomicI32::new(-1);
static STAY: AtomicI32 = AtomicI32::new(-1);
extern "C" {
    fn p_sim_gone();
    fn p_sim_away();
}
// "plug 12": somebody puts the headphones in at a moment nobody asked for it; "away 40": the power button takes the console to the HOME menu for a moment
// "flick 5": the plug lets go for a moment that many tenths of a second after it went in, once; from 10 on it stays out. "right 30": the right speaker is heard at 30 % of the left
static FLICK: AtomicI32 = AtomicI32::new(-1);
static SLIP: AtomicU32 = AtomicU32::new(0);
static RIGHT: AtomicI32 = AtomicI32::new(100);
// sleep and HOME are played too, unless "stays". "hole 2": the next two short listens have a gap in them; "silent 1": they hear nothing
static STAYS: AtomicBool = AtomicBool::new(false);
static HOLE: AtomicI32 = AtomicI32::new(0);
static SILENT: AtomicBool = AtomicBool::new(false);
extern "C" {
    fn p_sim_sleep();
}
// "brief": only the first song and two pictures, to get to the hands-on part sooner
static BRIEF: AtomicBool = AtomicBool::new(false);
pub fn songs() -> &'static [Codec] {
    if BRIEF.load(Relaxed) {
        &CODECS[..1]
    } else {
        &CODECS
    }
}
static PLUG: AtomicI32 = AtomicI32::new(-1);
static AWAY: AtomicI32 = AtomicI32::new(-1);
// "dump 1": everything handed to the output is also kept, and written to handed-N.raw when the song stops
static DUMP: AtomicBool = AtomicBool::new(false);
static SONG: AtomicU32 = AtomicU32::new(0);
struct Kept(core::cell::UnsafeCell<Vec<i16>>);
unsafe impl Sync for Kept {}
static KEPT: Kept = Kept(core::cell::UnsafeCell::new(Vec::new()));
pub fn song_begins() {
    if DUMP.load(Relaxed) {
        unsafe { *KEPT.0.get() = Vec::with_capacity(1 << 20) }
    }
}
pub fn handed(x: &[i16]) {
    if DUMP.load(Relaxed) {
        let k = unsafe { &mut *KEPT.0.get() };
        if k.len() + x.len() <= k.capacity() {
            k.extend_from_slice(x)
        }
    }
}
pub fn song_ended() {
    if DUMP.load(Relaxed) {
        let k = unsafe { core::mem::take(&mut *KEPT.0.get()) };
        if !k.is_empty() {
            let n = SONG.fetch_add(1, Relaxed);
            journal::save(&format!("{}/handed-{n}.raw", journal::DIR), "wb", unsafe {
                core::slice::from_raw_parts(k.as_ptr() as *const u8, k.len() * 2)
            });
        }
    }
}
fn due(a: &AtomicI32, sec: f32) -> bool {
    let v = a.load(Relaxed);
    v >= 0 && sec > v as f32 && {
        a.store(-1, Relaxed);
        true
    }
}
fn for_ever() -> ! {
    loop {
        sleep(1000)
    }
}
pub fn opening(o: Out) {
    if HANG.load(Relaxed) == o as i32 {
        for_ever()
    }
}
pub fn stopping(o: Out) {
    if STAY.load(Relaxed) == o as i32 {
        for_ever()
    }
}
pub fn script(s: &mut SysInfo) {
    let t = journal::load("sdmc:/3ds/fliptune-sim.txt", 4096).unwrap_or_default();
    let t = String::from_utf8_lossy(&t);
    for l in t.lines() {
        let mut w = l.split(' ');
        let (k, v) = (w.next().unwrap_or(""), w.next().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
        match k {
            "model" => s.model = v,
            "new" => s.is_new = v,
            "nophones" => NOPHONES.store(true, Relaxed),
            "quiet" => QUIET.store(true, Relaxed),
            "cut" => CUT_AT.store(v, Relaxed),
            "leave" => LEAVE.store(v, Relaxed),
            "panic" => PANIC.store(v, Relaxed),
            "helper" => HELPER.store(v, Relaxed),
            "gone" => GONE.store(v, Relaxed),
            "hang" => HANG.store(v, Relaxed),
            "stay" => STAY.store(v, Relaxed),
            "dump" => DUMP.store(true, Relaxed),
            "brief" => BRIEF.store(true, Relaxed),
            "stays" => STAYS.store(true, Relaxed),
            "hole" => HOLE.store(v, Relaxed),
            "silent" => SILENT.store(true, Relaxed),
            "flick" => FLICK.store(v, Relaxed),
            "right" => RIGHT.store(v, Relaxed),
            "plug" => PLUG.store(v, Relaxed),
            "away" => AWAY.store(v, Relaxed),
            _ => {}
        }
    }
}
pub fn press(sec: f32) {
    if due(&CUT_AT, sec) {
        crate::CUT.store(true, Relaxed)
    }
    if due(&GONE, sec) {
        unsafe { p_sim_gone() }
    }
    if due(&PANIC, sec) {
        panic!("시험용으로 일부러 멈춤")
    }
    if due(&PLUG, sec) {
        HEADSET.store(1, Relaxed)
    }
    if due(&AWAY, sec) {
        unsafe { p_sim_away() }
    }
    if due(&HELPER, sec) {
        let _ = Thread::new(16 * 1024, -1, -2, Box::new(|| panic!("시험용으로 도우미가 멈춤")));
    }
}
pub fn leave(ms: f32) -> bool {
    let l = LEAVE.load(Relaxed);
    l >= 0 && ms > l as f32 * 1000.0
}
pub fn expect(w: Want) {
    if w == Want::Plug && NOPHONES.load(Relaxed) {
        return;
    }
    if w == Want::Home {
        if !STAYS.load(Relaxed) {
            unsafe { p_sim_away() }
        }
        return;
    }
    if w == Want::Open && !STAYS.load(Relaxed) {
        unsafe { p_sim_sleep() }
    }
    NEXT.store(w as i32, Relaxed);
    DUE.store(tenths() + 25, Relaxed)
}
fn turn() {
    if NEXT.load(Relaxed) >= 0 && tenths() >= DUE.load(Relaxed) {
        match NEXT.swap(-1, Relaxed) {
            0 => {
                HEADSET.store(1, Relaxed);
                SLIP.store(tenths(), Relaxed)
            }
            1 => HEADSET.store(0, Relaxed),
            2 => LID.store(0, Relaxed),
            _ => LID.store(1, Relaxed),
        }
    }
    let (f, s) = (FLICK.load(Relaxed), SLIP.load(Relaxed));
    if f > 0 && s > 0 {
        let e = (tenths() - s) as i32;
        if e >= f + 3 {
            FLICK.store(-1, Relaxed);
            if f < 10 {
                HEADSET.store(1, Relaxed)
            }
        } else if e >= f {
            HEADSET.store(0, Relaxed)
        }
    }
}
pub fn headset() -> i32 {
    turn();
    HEADSET.load(Relaxed)
}
pub fn lid() -> i32 {
    turn();
    LID.load(Relaxed)
}
pub fn volume() -> i32 {
    32
}
/// Plays for real, but the recording is made up from what should have been heard.
pub fn record(o: Out, amp: f32, _gain: i32, ms: f32, j: &mut Job) -> Option<(Vec<i16>, f32, f32)> {
    if ears() {
        return None;
    }
    let before = away();
    let v = Voice::start(o, tones(o, amp));
    let mut plugged = false;
    j.ui.wait(ms, || {
        plugged = ears();
        plugged
    });
    let ok = v.is_ok_and(|v| v.stop());
    if !ok || plugged || cut() || away() != before {
        return None;
    }
    let (mut a, mut b) = (Tone::new(1000.0, MIC_RATE), Tone::new(1500.0, MIC_RATE));
    let mut s = 1u32;
    let short = ms < 1500.0;
    let hole = short && HOLE.load(Relaxed) > 0 && HOLE.fetch_sub(1, Relaxed) > 0;
    let none = QUIET.load(Relaxed) || short && SILENT.load(Relaxed);
    let n = |t: f32| (t as f64 * MIC_RATE / 1000.0) as usize;
    let (on, off) = (n(212.0), n(200.0 + ms + 6.0));
    Some((
        (0..n(ms + 450.0))
            .map(|i| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let e = (s >> 24) as f32 - 128.0;
                let (x, y) = (a.next(), b.next());
                (if i >= on && i < off && !none && !(hole && (i as i32 - n(700.0) as i32).abs() < n(20.0) as i32) {
                    (x + y * RIGHT.load(Relaxed) as f32 / 100.0) * 3000.0 * amp
                } else {
                    0.0
                } + e * 0.3) as i16
            })
            .collect(),
        200.0,
        200.0 + ms,
    ))
}
