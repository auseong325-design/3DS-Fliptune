// SPDX-License-Identifier: MIT
//! What the main thread spends the time of one picture on. Whoever begins another piece of work says so with `on`; what belongs
//! to nobody counts as `Part::Rest`. For the main thread only, and without a clock (on the PC, in tests) it does nothing.
use core::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Part {
    /// Buttons, the lid, the lights, whatever has no name of its own
    Rest,
    /// What the worker has sent
    News,
    /// Player and engine, and what the screens ask for
    Rules,
    /// The page or the toy moves on.
    Moves,
    Upper,
    Lower,
    /// What a page or a toy paints into pictures of its own
    Paints,
    /// Letters that were not there yet
    Letters,
    /// Another theme
    Theme,
    /// Whole files of pictures for the chip
    Files,
    /// Letters, covers and painted pictures for the chip
    Pictures,
    /// Tables of the light on solid things
    Surfaces,
    /// Orders for the chip
    Orders,
}
pub const PARTS: usize = 13;
pub const NAMES: [&str; PARTS] = [
    "rest", "news", "rules", "moves", "upper", "lower", "paints", "letters", "theme", "files", "pictures", "surfaces",
    "orders",
];

/// Address of the clock, 0 as long as there is none
static CLOCK: AtomicUsize = AtomicUsize::new(0);
static NOW: AtomicU8 = AtomicU8::new(0);
static SINCE: AtomicU32 = AtomicU32::new(0);
static SPENT: [AtomicU32; PARTS] = [const { AtomicU32::new(0) }; PARTS];

/// From now on it measures. The clock may go round.
pub fn begin(clock: fn() -> u32) {
    CLOCK.store(clock as usize, Relaxed);
    take();
}
fn clock() -> Option<fn() -> u32> {
    let at = CLOCK.load(Relaxed);
    // SAFETY: only `begin` writes it, and only the address of such a function
    (at != 0).then(|| unsafe { core::mem::transmute::<usize, fn() -> u32>(at) })
}
/// The time up to here belongs to the part before, from here on to `part`.
fn turn(now: u32, part: u8) -> u8 {
    let was = NOW.swap(part, Relaxed);
    let spent = &SPENT[was as usize % PARTS];
    spent.store(spent.load(Relaxed).wrapping_add(now.wrapping_sub(SINCE.swap(now, Relaxed))), Relaxed);
    was
}
/// The time of `f` belongs to `part`, except for what other parts take of it.
pub fn on<T>(part: Part, f: impl FnOnce() -> T) -> T {
    let Some(clock) = clock() else { return f() };
    let was = turn(clock(), part as u8);
    let done = f();
    turn(clock(), was);
    done
}
/// All that was spent since the last time, in units of the clock
pub fn take() -> [u32; PARTS] {
    let Some(clock) = clock() else { return [0; PARTS] };
    turn(clock(), Part::Rest as u8);
    SPENT.each_ref().map(|s| s.swap(0, Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;
    static TIME: AtomicU32 = AtomicU32::new(u32::MAX - 20);
    fn works(n: u32) {
        TIME.fetch_add(n, Relaxed);
    }
    #[test]
    fn each_part_has_its_own() {
        on(Part::Files, || works(1000));
        assert_eq!(take(), [0; PARTS]);
        begin(|| TIME.load(Relaxed));
        works(3);
        let answer = on(Part::Upper, || {
            works(10);
            on(Part::Letters, || works(5));
            works(20);
            7
        });
        works(4);
        let mut all = [0; PARTS];
        (all[Part::Rest as usize], all[Part::Upper as usize], all[Part::Letters as usize]) = (7, 30, 5);
        assert_eq!((answer, take(), take()), (7, all, [0; PARTS]));
        assert_eq!(Part::Orders as usize + 1, PARTS);
    }
}
