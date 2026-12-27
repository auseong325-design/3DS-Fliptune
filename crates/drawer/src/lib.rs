// SPDX-License-Identifier: MIT
//! Card formats. Use one writer on the background thread.
#![no_std]
extern crate alloc;
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use ft_base::{Date, Error, Files, Res};
const BAD: Error = Error::Bad("drawer");
fn array<T: Clone>(n: usize, value: T) -> Res<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    v.resize(n, value);
    Ok(v)
}
pub mod flip;
pub mod memo;
pub mod page;
pub mod store;
mod transaction;
pub mod voice;

pub mod days;
pub mod heard;
pub mod stamps;
pub mod sticky;
pub mod tape;
pub mod tin;
pub mod todo;
pub mod tunes;
fn names(fs: &dyn Files, p: store::Place, dir: &str, ext: &str, len: usize, max: usize) -> Res<Vec<String>> {
    transaction::recover(fs)?;
    let mut v = Vec::new();
    v.try_reserve(max).map_err(|_| Error::NoMemory)?;
    let r = fs.list(&format!("{}/{dir}", p.root()), &mut |e| {
        if !e.dir && e.name.len() <= len && transaction::leaf(e.name) && ft_base::files::ext(e.name) == ext {
            v.push(e.name.to_string())
        }
        v.len() < max
    });
    if r != Err(Error::Missing) {
        r?
    }
    v.sort_unstable_by(|a, b| b.bytes().map(|x| x.to_ascii_lowercase()).cmp(a.bytes().map(|x| x.to_ascii_lowercase())));
    Ok(v)
}
pub mod qr;
