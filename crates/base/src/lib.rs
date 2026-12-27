// SPDX-License-Identifier: MIT
//! What every part of Fliptune shares: errors, bytes, files, safe saving.
//! Nothing here knows a screen, a button or a console. Paths are UTF-8, start with `/` (the root of the card) and use `/`.
#![cfg_attr(not(test), no_std)]
extern crate alloc;

pub mod bytes;
pub mod files;
pub mod moves;
pub mod rng;
pub mod room;
pub mod slots;
pub mod spent;
pub mod sync;
pub mod time;
pub mod upper;
pub mod window;

pub use bytes::{crc32, Rd, Wr};
pub use files::{Entry, Files, Mem, Moody, Mortal, Source};
pub use rng::Rng;
pub use time::Date;
pub use window::{Pane, Window};

pub type Res<T> = core::result::Result<T, Error>;

/// What a part says after one short piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Something got done, come back soon.
    Did,
    /// Nothing to do until somebody wakes this part, or this many milliseconds have gone by.
    Wait(u32),
}

/// Why something did not work. Small, no memory, the same on every console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The system said no. Its own number, for the log.
    Io(i32),
    /// No such file or folder.
    Missing,
    /// The data ends before it should.
    Short,
    /// The data is not what it claims to be. The word names the rule that is broken.
    Bad(&'static str),
    /// Sound as data, but nothing here can play or show it. The word names what is missing.
    Unsupported(&'static str),
    /// No room left on the card.
    Full,
    NoMemory,
    /// Larger than a limit that protects the console.
    TooBig,
    /// This console would take longer to decode it than to play it.
    TooHeavy,
    /// Given up because somebody asked for it.
    Stopped,
}

/// Words of `Error::Unsupported` that the screens have a line of their own for
pub mod why {
    pub const LOCKED: &str = "locked archive";
    pub const PIECES: &str = "one of several volumes";
    pub const RARE: &str = "packed in a rare way";
    pub const LARGE: &str = "packed as one large piece";
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Error::Io(c) => write!(f, "io {c:#x}"),
            Error::Missing => f.write_str("missing"),
            Error::Short => f.write_str("ends too early"),
            Error::Bad(w) => write!(f, "bad: {w}"),
            Error::Unsupported(w) => write!(f, "unsupported: {w}"),
            Error::Full => f.write_str("card full"),
            Error::NoMemory => f.write_str("no memory"),
            Error::TooBig => f.write_str("too big"),
            Error::TooHeavy => f.write_str("too heavy"),
            Error::Stopped => f.write_str("stopped"),
        }
    }
}
