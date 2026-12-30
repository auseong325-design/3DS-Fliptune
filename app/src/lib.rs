// SPDX-License-Identifier: GPL-3.0-only
//! 3DS Fliptune on the console. Everything a PC could do as well lives in `crates/`; this is the rest: threads (`crew`), sound
//! (`out`, `ring`), card (`card`), buttons (`hand`), the main thread (`life`) and what happens when it breaks (`crash`).
//! The app uses libctru through `csrc/` and the PC worker through `link/ctr.c`.
#![cfg_attr(target_os = "horizon", no_std)]
extern crate alloc;

mod card;
mod crash;
mod crew;
mod ear;
mod eye;
mod film;
mod gauge;
mod gfx;
mod hand;
mod heap;
mod life;
mod lights;
mod look;
mod os;
mod out;
#[cfg(target_os = "horizon")]
mod pc;
mod remote;
mod ring;
mod sys;

#[cfg_attr(target_os = "horizon", no_mangle)]
pub extern "C" fn main() -> core::ffi::c_int {
    sys::plain_numbers();
    os::begin();
    let Some(system) = sys::System::open() else {
        crash::no_start("the console gives no screens");
        return 1;
    };
    crash::watch();
    sys::on_beat(crash::beat);
    life::live(system);
    0
}
