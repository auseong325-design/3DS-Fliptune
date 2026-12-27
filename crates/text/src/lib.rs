// SPDX-License-Identifier: MIT
//! Letters: Korean syllables and typing, comparing, searching, sorting, old character sets, line breaking.
//! Knows nothing about fonts or files. Everything works on UTF-8 strings that may hold anything.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod charset;
pub mod fold;
pub mod han;
pub mod hangul;
pub mod lyrics;
pub mod marks;
pub mod order;
mod roman;
pub mod search;
pub mod sound;
pub mod tongue;
pub mod turn;
pub mod words;
pub mod wrap;

pub use charset::Charset;
pub use hangul::Composer;
pub use order::Order;
pub use search::{Query, READ};
pub use sound::Sounds;
