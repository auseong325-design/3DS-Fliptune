// SPDX-License-Identifier: GPL-3.0-only
//! What was being done, written to the card before doing it. If the console has to be switched off by force,
//! the next start knows which step to leave out.
use crate::sys::*;
use alloc::{
    ffi::CString,
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const DIR: &str = "sdmc:/3ds/fliptune-check";
const STATE: &str = "sdmc:/3ds/fliptune-check/unfinished.txt";
static OPEN: AtomicBool = AtomicBool::new(false);
/// The only words this file may bring back into the program.
const STEPS: [&str; 16] = [
    "speed",
    "card",
    "out-open",
    "out-csnd",
    "decode-0",
    "decode-1",
    "decode-2",
    "decode-3",
    "pictures",
    "together-0",
    "together-1",
    "together-2",
    "together-3",
    "lid",
    "sleep",
    "home",
];

pub fn c(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}
pub fn save(path: &str, mode: &str, data: &[u8]) -> bool {
    unsafe {
        let f = p_open(c(path).as_ptr(), c(mode).as_ptr());
        if f.is_null() {
            return false;
        }
        let n = p_write(f, data.as_ptr(), data.len() as u32);
        let ok = p_close(f);
        ok && n == data.len() as i32
    }
}
pub fn load(path: &str, max: usize) -> Option<Vec<u8>> {
    unsafe {
        let f = p_open(c(path).as_ptr(), c("rb").as_ptr());
        if f.is_null() {
            return None;
        }
        let mut v = vec![0u8; max];
        let n = p_read(f, v.as_mut_ptr(), max as u32);
        p_close(f);
        v.truncate(n.max(0) as usize);
        Some(v)
    }
}
const VERSION: &str = concat!("version ", env!("CARGO_PKG_VERSION"));
fn list<'a>(steps: impl Iterator<Item = &'a String>) -> String {
    let mut s = format!("{VERSION}\n");
    for x in steps {
        s.push_str(&format!("stuck {x}\n"))
    }
    s
}
fn add(line: &str) {
    if OPEN.load(Relaxed) {
        save(STATE, "ab", line.as_bytes());
    }
}

/// Steps that never came back last time.
pub fn open() -> (bool, Vec<String>) {
    unsafe {
        if !p_mkdir(c("sdmc:/3ds").as_ptr()) || !p_mkdir(c(DIR).as_ptr()) {
            return (false, vec![]);
        }
    }
    let old = load(STATE, 65536).unwrap_or_default();
    let old = String::from_utf8_lossy(&old);
    let mut stuck: Vec<String> = vec![];
    let mut at: Option<&str> = None;
    let mut out = false;
    // what stopped another version may have been mended since: then everything is tried again
    let old = if old.lines().next() == Some(VERSION) { &old[..] } else { "" };
    for l in old.lines() {
        if l == "away" {
            out = true
        } else if l == "back" {
            out = false
        } else if let Some(s) = l.strip_prefix("begin ") {
            at = Some(s);
            out = false
        } else if l.starts_with("end ") {
            at = None
        } else if let Some(s) = l.strip_prefix("stuck ") {
            if !stuck.iter().any(|x| x == s) {
                stuck.push(s.to_string())
            }
        }
    }
    // the console had left the app and never came back: that is not the fault of what was being measured, unless leaving was what was measured
    if let Some(s) = at.filter(|s| !out || matches!(*s, "sleep" | "home")) {
        if !stuck.iter().any(|x| x == s) {
            stuck.push(s.to_string())
        }
    }
    stuck.retain(|s| STEPS.contains(&s.as_str()));
    let head = list(stuck.iter());
    let ok = save(STATE, "wb", head.as_bytes());
    OPEN.store(ok, Relaxed);
    (ok, stuck)
}
pub fn begin(s: &str) {
    add(&format!("begin {s}\n"))
}
pub fn end(s: &str) {
    add(&format!("end {s}\n"))
}
/// The console goes to sleep or to the HOME menu. If it never comes back from there, the next start (and whoever reads the card) can see that the app had let go.
pub fn away() {
    add("away\n")
}
pub fn back() {
    add("back\n")
}
/// Something in this step never answered. Said at once: what comes after may stop the console for good.
pub fn stuck(s: &str) {
    add(&format!("stuck {s}\n"))
}
/// The user left on purpose, or everything is written. A whole check forgets the steps it left out, so that the next one tries them again;
/// one that met a step without an answer keeps them all, because the next start goes on from here.
pub fn finish(before: &[String], lost: &[String]) {
    if !OPEN.swap(false, Relaxed) {
        return;
    }
    if lost.is_empty() {
        unsafe {
            p_remove(c(STATE).as_ptr());
        }
    } else {
        save(STATE, "wb", list(before.iter().chain(lost)).as_bytes());
    }
}
/// A name nobody has used yet: a console whose clock stands still must not write over an older result.
pub fn fresh(clock: &str) -> String {
    for i in 1..100 {
        let p = if i == 1 { format!("{DIR}/result-{clock}.txt") } else { format!("{DIR}/result-{clock}-{i}.txt") };
        if !unsafe { p_exists(c(&p).as_ptr()) } {
            return p;
        }
    }
    format!("{DIR}/result-last.txt")
}
/// Writes beside the old file first, so that there is a whole one at every moment.
pub fn replace(path: &str, data: &[u8]) -> bool {
    let new = format!("{path}.new");
    if !save(&new, "wb", data) {
        return false;
    }
    unsafe {
        if p_exists(c(path).as_ptr()) {
            p_remove(c(path).as_ptr());
        }
        p_rename(c(&new).as_ptr(), c(path).as_ptr())
    }
}

/// `clean`: nobody is left at work, so the program can end by itself.
pub fn panicked(i: &core::panic::PanicInfo, clean: bool) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Relaxed) {
        return;
    }
    let s = format!("{i}");
    add(&format!("panic {s}\n"));
    let mut t = crate::ui::Canvas::new(400, 240);
    t.paper(crate::ui::asset!("top.565"));
    t.text(&crate::ui::F14, 34, 60, "진단 앱이 멈췄어요", crate::ui::INK);
    let y = t.lines(
        &crate::ui::F11,
        34,
        90,
        330,
        17,
        if clean {
            "앱을 다시 열면 이 부분을 건너뛰고 이어서 확인해요. START를 누르면 끝나요."
        } else {
            "전원을 길게 눌러 꺼 주세요. 다시 열면 이 부분을 건너뛰고 이어서 확인해요."
        },
        crate::ui::INK,
    );
    t.lines(&crate::ui::F11, 34, y + 10, 330, 15, &s, crate::ui::GRAY);
    unsafe {
        g_close();
        p_light(true);
        let t0 = now();
        while alive() && !(clean && (p_keys() & 8 != 0 || since(t0) > 600_000.0)) {
            p_blit(0, t.px.as_ptr(), 400, 240);
            sleep(50)
        }
    }
}
