// SPDX-License-Identifier: GPL-3.0-only
//! Stands in for app/src/film.rs, here and in tools/pages: one picture of a film that never changes.
use core::sync::atomic::{AtomicPtr, AtomicU8, Ordering::*};

pub enum Picture {
    New { w: u32, h: u32, tiles: *const u16 },
    Over,
}
extern "C" {
    fn linearAlloc(n: usize) -> *mut u16;
    fn linearFree(p: *mut u16);
}
/// 0 nothing new, 1 pictures, 2 over
static NEWS: AtomicU8 = AtomicU8::new(0);
static MEMORY: AtomicPtr<u16> = AtomicPtr::new(core::ptr::null_mut());

pub fn set(on: bool) {
    NEWS.store(if on { 1 } else { 2 }, Relaxed)
}
pub fn news() -> bool {
    NEWS.load(Relaxed) > 0
}
pub fn fetch() -> Option<Picture> {
    match NEWS.swap(0, Relaxed) {
        1 => {
            if MEMORY.load(Relaxed).is_null() {
                // SAFETY: asked for like by the film's own code
                MEMORY.store(unsafe { linearAlloc(512 * 256 * 2) }, Relaxed);
            }
            Some(Picture::New { w: 512, h: 256, tiles: MEMORY.load(Relaxed) })
        }
        2 => Some(Picture::Over),
        _ => None,
    }
}
pub fn forget() {
    let p = MEMORY.swap(core::ptr::null_mut(), Relaxed);
    if !p.is_null() {
        // SAFETY: from linearAlloc above, and no list shows it any more
        unsafe { linearFree(p) }
    }
}
