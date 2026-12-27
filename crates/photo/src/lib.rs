// SPDX-License-Identifier: MIT
//! Read-only photo sources and viewer state. Only workers open files.
#![no_std]
extern crate alloc;
use alloc::{boxed::Box, vec::Vec};
use ft_base::{Date, Error, Res, Source};
use ft_image::{Fit, Kind, Loader};
pub const PAPER: [u8; 3] = [251, 249, 243];
const BAD: Error = Error::Bad("photo");

fn bytes(n: usize) -> Res<Vec<u8>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    v.resize(n, 0);
    Ok(v)
}
/// Where the rows of a JPEG begin: `Job::mark`, `Job::marks`
pub use ft_image::Marks;
mod info;
pub use info::*;
mod viewer;
pub use viewer::*;
mod ani;
mod anim;
pub use anim::*;
mod cut;
pub use cut::{is_line, Sticker};
mod album;
mod canon;
mod raw;
pub use album::{listed, supported, Album};
