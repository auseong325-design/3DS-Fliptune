// SPDX-License-Identifier: GPL-3.0-only
//! What goes to the card and what comes from it: the GIF that both editions draw in, any other GIF as leaves, and the moving notes
//! of old (`.ppm`), which can only be watched.
use super::pad::Pad;
use crate::work::{self, Asked, Body, Made};
use alloc::{string::String, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use ft_base::{files, room, Error, Files, Res, Source};
use ft_drawer::{
    flip::{self, Album, Frame, Making, Opening, Packed},
    memo::Memo,
    store::{self, Note},
};
use ft_view::Intent;

/// The thickest pad, with leaves as full as they can be, stays below this. A larger file is some film.
const MOST: usize = 7 << 20;
const PIECE: usize = 16 << 10;
/// Pictures made in one step of the worker: each takes an old console about eleven milliseconds
const AT_ONCE: usize = 2;

/// The pad as it is now, for the card
pub struct Book {
    leaves: Vec<Arc<Packed>>,
    speed: u16,
    looping: bool,
    file: Option<File>,
}
/// The file as far as it is made. A thick book takes seconds, and the music may want the card at any moment: so it grows beside
/// the drawer, and goes on where it was.
struct File {
    name: Name,
    making: Making,
    /// There is more to be made.
    more: bool,
    /// Made, but not on the card yet; and how much is
    waits: Vec<u8>,
    written: u64,
}
/// Two books can be on their way at the same time, the one that is open and one that was put away. Each has a file of its own.
struct Name(usize);
static NAMES: AtomicUsize = AtomicUsize::new(0);
impl Name {
    fn new() -> Name {
        let free = |all: usize| all | 1 << all.trailing_ones().min(usize::BITS - 1);
        Name(NAMES.update(Relaxed, Relaxed, free).trailing_ones() as usize)
    }
}
impl Drop for Name {
    fn drop(&mut self) {
        NAMES.fetch_and(!(1usize.checked_shl(self.0 as u32).unwrap_or(0)), Relaxed);
    }
}
impl Book {
    pub fn of(p: &Pad) -> Book {
        let mut leaves = p.leaves();
        if leaves.is_empty() {
            // everything was taken off a book that is on the card already
            let blank = room::zeros(2 * super::pad::PLANE).and_then(|bits| Packed::of(&Frame { look: p.look(), bits }));
            leaves.extend(blank.ok().map(Arc::new));
        }
        Book { leaves, speed: p.speed, looping: p.looping, file: None }
    }
    fn step(&mut self, card: &dyn Files) -> Res<Made> {
        let f = match &mut self.file {
            Some(f) => f,
            none => {
                let making = Making::new(self.leaves.len(), self.speed, self.looping)?;
                none.insert(File { name: Name::new(), making, more: true, waits: Vec::new(), written: 0 })
            }
        };
        let path = store::making(f.name.0);
        let mut pictures = 0;
        while f.more && f.waits.len() < PIECE && pictures < AT_ONCE {
            pictures += f.making.draws() as usize;
            f.more = f.making.step(
                |i| &*self.leaves[i],
                |b| {
                    f.waits.try_reserve(b.len()).map_err(|_| Error::NoMemory)?;
                    f.waits.extend_from_slice(b);
                    Ok(())
                },
            )?;
        }
        if f.more && f.waits.len() < PIECE {
            return Ok(Made::On);
        }
        if !f.waits.is_empty() {
            let now = f.waits.len().min(PIECE);
            match f.written {
                0 => store::begin(card, &path, &f.waits[..now])?,
                at => card.write_at(&path, at, &f.waits[..now])?,
            }
            f.written += now as u64;
            f.waits.drain(..now);
            return Ok(Made::On);
        }
        // the card may have been another one meanwhile, or the file has gone into a saving that did not come to its end
        match card.size(&path) {
            Ok(n) if n == f.written => Ok(Made::Here(path)),
            Ok(_) | Err(Error::Missing) => {
                self.file = None;
                Ok(Made::On)
            }
            Err(e) => Err(e),
        }
    }
}
impl Body for Book {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        flip::write(self.leaves.len(), |i| &*self.leaves[i], self.speed, self.looping, put)
    }
    fn slice(&mut self, card: &dyn Files) -> Res<Made> {
        let made = self.step(card);
        if made.is_err() {
            if let Some(f) = self.file.take() {
                // it takes room on a card that may be full
                _ = card.remove(&store::making(f.name.0));
            }
        }
        made
    }
}
pub struct Opened {
    pub pad: Pad,
    /// Where it lies, if it may be written there again
    pub note: Option<Note>,
    /// A note of old: nobody draws in it.
    pub only_seen: bool,
}
enum Reads {
    Gif(Opening),
    /// The file, its layers so far, and the leaves that are done
    Old(Vec<u8>, Vec<u8>, Vec<Packed>),
}
pub fn open(out: &mut Vec<Intent>, path: String) -> Asked<Res<Opened>> {
    let mut from: Option<alloc::boxed::Box<dyn Source>> = None;
    let (mut data, mut at) = (Vec::new(), 0);
    let mut reads: Option<Reads> = None;
    work::steps(out, move |card| {
        let Some(r) = &mut reads else {
            let f = match &mut from {
                Some(f) => f,
                none => none.insert(card.open(&path)?),
            };
            let long = usize::try_from(f.len()).unwrap_or(usize::MAX);
            if long > MOST {
                return Err(Error::TooBig);
            }
            if data.is_empty() {
                data = room::zeros(long)?;
            }
            let end = long.min(at + PIECE);
            f.read_full(at as u64, &mut data[at..end])?;
            at = end;
            if at == long {
                let data = core::mem::take(&mut data);
                from = None;
                reads = Some(match files::ext(&path).eq_ignore_ascii_case("ppm") {
                    true => Reads::Old(data, room::zeros(2 * super::pad::PLANE)?, Vec::new()),
                    false => Reads::Gif(Opening::new(data)?),
                });
            }
            return Ok(None);
        };
        match r {
            Reads::Gif(o) => {
                let Some(album) = o.step()? else { return Ok(None) };
                let note = if album.own { crate::made::note_at(card, &path)? } else { None };
                Ok(Some(Opened { pad: pad_of(album)?, note, only_seen: false }))
            }
            Reads::Old(data, layers, leaves) => {
                let m = Memo::read(data)?;
                for _ in 0..4 {
                    let i = leaves.len();
                    if i == m.frames().min(super::pad::MOST) {
                        let album = Album {
                            looping: m.looping,
                            speed: (m.speed / 10) as u16,
                            leaves: core::mem::take(leaves),
                            own: false,
                        };
                        return Ok(Some(Opened { pad: pad_of(album)?, note: None, only_seen: true }));
                    }
                    let look = old_look(m.advance(i, layers)?);
                    let bits = seen(&m, room::copy(layers)?);
                    leaves.push(Packed::of(&Frame { look, bits })?);
                }
                Ok(None)
            }
        }
    })
}
/// How much of a moving note is read for one leaf of it
const HEAD: usize = 64 << 10;
/// The leaf of a moving note that its maker chose to stand for it, as a GIF, or the last one before it that lies near the beginning
/// of the file. `None`: it is no such note.
pub fn one_leaf(f: &mut dyn Source) -> Res<Option<Vec<u8>>> {
    let mut data = room::zeros(usize::try_from(f.len()).unwrap_or(HEAD).min(HEAD))?;
    f.read_full(0, &mut data)?;
    if !data.starts_with(b"PARA") {
        return Ok(None);
    }
    let m = Memo::read(&data)?;
    let mut layers = room::zeros(2 * super::pad::PLANE)?;
    let look = old_look(m.seek(m.thumbnail, &mut layers)?);
    let leaf = Packed::of(&Frame { look, bits: seen(&m, layers) })?;
    let mut out = Vec::new();
    flip::write(1, |_| &leaf, 80, false, |b| Ok(out.extend_from_slice(b)))?;
    Ok(Some(out))
}
/// Without the layers that its maker had switched off
fn seen(m: &Memo, mut layers: Vec<u8>) -> Vec<u8> {
    for (half, _) in layers.chunks_mut(super::pad::PLANE).zip(m.hidden).filter(|h| h.1) {
        half.fill(0);
    }
    layers
}
/// Here and not on the page: three hundred leaves take a while to be laid one on the other.
fn pad_of(a: Album) -> Res<Pad> {
    Pad::of(a.leaves, a.speed, a.looping)
}
/// Paper and pens of a note of old: 0 and 1 stand out from the paper, 2 red, 3 blue
fn old_look(head: u8) -> u8 {
    let ink = |v: u8| [0, 0, 1, 2][(v & 3) as usize];
    let dark = (head & 1 == 0) as u8;
    ink(head >> 1) | ink(head >> 3) << 2 | dark << 4
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The same file as in one go, in steps with one writing each; and again from the beginning when it is not there any more.
    #[test]
    fn a_book_goes_in_slices() {
        let mut rng = 7u32;
        let mut leaf = |full: bool| {
            let mut bits = alloc::vec![0; 2 * super::super::pad::PLANE];
            for b in bits.iter_mut().step_by(if full { 1 } else { 97 }) {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (rng >> 24) as u8;
            }
            Packed::of(&Frame { look: super::super::pad::LOOK, bits }).unwrap()
        };
        for (n, full) in [(1, false), (40, false), (120, true)] {
            let pad = Pad::of((0..n).map(|_| leaf(full)).collect(), 80, true).unwrap();
            let (card, mut want) = (ft_base::Mem::new(), Vec::new());
            let mut b = Book::of(&pad);
            b.write(&mut |p| Ok(want.extend_from_slice(p))).unwrap();
            for _ in 0..2 {
                let mut steps = 0;
                let path = loop {
                    steps += 1;
                    match b.slice(&card).unwrap() {
                        Made::On => {}
                        Made::Here(path) => break path,
                        Made::Not => panic!(),
                    }
                };
                assert!(card.read(&path, MOST).unwrap() == want);
                assert!(steps <= n / AT_ONCE + want.len() / PIECE + 5, "{steps} for {n}");
                card.remove(&path).unwrap();
            }
            assert!(want.len() < MOST * 120 / 300 || !full, "{}", want.len());
        }
        let two = [Name::new(), Name::new()];
        assert!(two[0].0 != two[1].0);
    }
}
