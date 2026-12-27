// SPDX-License-Identifier: GPL-3.0-only
//! Signs for `tools/count`, which reads in the ARM build how many instructions each step of the player takes: it follows the
//! addresses that are run, and these are easy to know again. They do nothing.
use crate::sim::Who;
use std::hint::black_box;

macro_rules! signs {
    ($($name:ident $n:literal)*) => { $(
        #[no_mangle]
        #[inline(never)]
        pub extern "C" fn $name() {
            black_box($n);
        }
    )* };
}
signs! { count_voice 1 count_feeder 2 count_main 3 count_cook 4 count_worker 5 count_end 6 count_player 7 count_desk 8 }

/// Counts what happens inside for this part.
pub fn step<T>(who: Who, f: impl FnOnce() -> T) -> T {
    match who {
        Who::Voice => count_voice(),
        Who::Feeder => count_feeder(),
        Who::Main => count_main(),
        Who::Cook => count_cook(),
        _ => count_worker(),
    }
    let r = f();
    count_end();
    r
}
/// From here on it is the player that works, or the desk around it.
pub fn player(yes: bool) {
    if yes {
        count_player()
    } else {
        count_desk()
    }
}
/// A line for the list that `tools/count` lays beside its numbers
pub fn note(text: impl FnOnce() -> String) {
    if cfg!(target_arch = "arm") {
        eprintln!("{}", text());
    }
}
