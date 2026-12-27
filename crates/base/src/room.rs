// SPDX-License-Identifier: MIT
//! Large pieces of memory. There may be none left, and then only the picture or the table that wanted it is missing.
use crate::{Error, Res};
use alloc::vec::Vec;

/// How much stays free behind what `ask` is asked for
const SPARE: usize = 256 << 10;

/// `n` times zero, or whatever is the least of its kind. Fast: then it is a memset, and otherwise one after the other.
#[optimize(speed)]
pub fn zeros<T: Clone + Default>(n: usize) -> Res<Vec<T>> {
    let mut all = Vec::new();
    all.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    all.resize(n, T::default());
    Ok(all)
}
pub fn copy<T: Clone>(of: &[T]) -> Res<Vec<T>> {
    let mut all = Vec::new();
    all.try_reserve_exact(of.len()).map_err(|_| Error::NoMemory)?;
    all.extend_from_slice(of);
    Ok(all)
}
/// What comes one after the other, nobody knows how much
pub fn gathered<T>(things: impl IntoIterator<Item = T>) -> Res<Vec<T>> {
    let mut v = Vec::new();
    for x in things {
        v.try_reserve(1).map_err(|_| Error::NoMemory)?;
        v.push(x);
    }
    Ok(v)
}
/// Before `n` bytes are taken in many small pieces, or by C: is there room for them, and for something more? Whoever just takes
/// them gets the last ones too, and the next few bytes that are refused to somebody else end the program.
///
/// Asks for all of it at once and gives it back. In pieces that lie where small ones lie: those from 128 KB on have a place of
/// their own (`app/src/heap.rs`).
pub fn ask(n: usize) -> Res<()> {
    const PIECE: usize = 96 << 10;
    let mut all = Vec::new();
    for _ in 0..(n + SPARE).div_ceil(PIECE) {
        let mut piece = Vec::<u8>::new();
        piece.try_reserve_exact(PIECE).map_err(|_| Error::NoMemory)?;
        all.push(piece);
    }
    // otherwise the compiler leaves out what nobody uses
    drop(core::hint::black_box(all));
    Ok(())
}
