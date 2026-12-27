// SPDX-License-Identifier: GPL-3.0-only
//! Stands in for app/src/eye.rs, here and in tools/pages: pictures of the two cameras that never change.
use core::sync::atomic::{AtomicPtr, AtomicU8, Ordering::*};

pub enum Pictures {
    New([*const u16; 2]),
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
pub fn fetch() -> Option<Pictures> {
    match NEWS.swap(0, Relaxed) {
        1 => {
            if MEMORY.load(Relaxed).is_null() {
                // SAFETY: asked for like by the camera's own code
                MEMORY.store(unsafe { linearAlloc(2 * 512 * 256 * 2) }, Relaxed);
            }
            let left = MEMORY.load(Relaxed);
            Some(Pictures::New([left, left.wrapping_add(512 * 256)]))
        }
        2 => Some(Pictures::Over),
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

// Clippy with --all-targets also reads the app's gfx.rs tests, which share the camera lock.
#[cfg(test)]
pub mod tests {
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        crate::ONE.lock().unwrap_or_else(|e| e.into_inner())
    }
}
