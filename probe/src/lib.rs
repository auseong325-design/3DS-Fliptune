// SPDX-License-Identifier: GPL-3.0-only
//! 3DS Fliptune check: start it, leave it alone, get one page that says what this console can do.
#![no_std]
extern crate alloc;
mod journal;
mod snd;
mod steps;
mod sys;
mod ui;
use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
use fliptune_core::verdict::Report;

/// The user pressed START: finish what is open, skip the rest, show the result.
pub static CUT: AtomicBool = AtomicBool::new(false);
pub fn cut() -> bool {
    CUT.load(Relaxed)
}

#[no_mangle]
pub extern "C" fn main(_argc: i32, _argv: *const *const u8) -> i32 {
    sys::i_am_main();
    if !unsafe { sys::p_init(sys::leaving) } {
        return 1;
    }
    unsafe {
        sys::p_allow_home(false);
        sys::p_allow_sleep(false)
    }
    let (card, stuck) = journal::open();
    let mut clock = [0u8; 20];
    unsafe { sys::p_clock(clock.as_mut_ptr()) }
    let clock: alloc::string::String =
        core::str::from_utf8(clock.split(|&b| b == 0).next().unwrap_or(&[])).unwrap_or("").into();
    let path = journal::fresh(&clock);
    let mut j = steps::Job {
        path,
        ui: ui::Ui::new(&steps::NAMES),
        r: Report { version: env!("CARGO_PKG_VERSION"), clock, sim: cfg!(feature = "sim"), ..Report::default() },
        stuck,
        card,
        fixed: false,
        saved: sys::now(),
    };
    j.device();
    j.card();
    j.sound();
    j.decoders();
    j.pictures();
    j.together();
    j.moves();
    j.finish();
    drop(j);
    sys::depart(0)
}
