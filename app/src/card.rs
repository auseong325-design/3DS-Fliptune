// SPDX-License-Identifier: GPL-3.0-only
//! The card and the files inside the program, straight from the file system of the console. Every call opens what it needs and
//! closes it again: a card that was taken out and put back is simply there again, and no call leaves anything behind for another.
use crate::gauge::{self, Call};
use crate::sys::c::*;
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::{Entry, Error, Files, Res, Source};

/// The most the file system is given at once. A longer read keeps the card busy while the music may need it.
const PIECE: usize = 32 * 1024;

pub struct Card;
#[cfg(target_os = "horizon")]
pub fn modified(path: &str) -> u32 {
    unsafe extern "C" {
        fn card_modified(path: *const u16, n: u32, time: *mut u64) -> i32;
    }
    let Ok(w) = Wide::new(path) else { return 0 };
    let mut ms = 0;
    // FS uses a terminated UTF-16 path and returns milliseconds since 2000.
    if unsafe { card_modified(w.0.as_ptr(), w.n(), &mut ms) } != 0 {
        return 0;
    }
    (ms / 1000 + 946684800).min(u32::MAX as u64) as u32
}
/// For tests: from now on the card answers nobody.
#[cfg(debug_assertions)]
pub fn stop() {
    unsafe { card_stop() }
}

/// For tests: 1 the card is full, 2 it is not there, 0 it is there again.
#[cfg(debug_assertions)]
pub static AILS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
/// A call of the file system and how long it took
fn timed(what: Call, bytes: usize, call: impl FnOnce() -> i32) -> i32 {
    #[cfg(debug_assertions)]
    match (AILS.load(core::sync::atomic::Ordering::Relaxed), what) {
        (1, Call::Write | Call::Change) => return 0xC860_44D2u32 as i32,
        (2, _) => return 0xC8A0_448Du32 as i32,
        _ => {}
    }
    gauge::timed(what, bytes, call)
}

/// The path as the console wants it: UTF-16 with a 0 at the end. `n` counts without it.
struct Wide(Vec<u16>);
impl Wide {
    fn new(path: &str) -> Res<Wide> {
        if !path.starts_with('/') || path.contains('\0') {
            return Err(Error::Bad("path"));
        }
        // a folder is named without the slash at its end, except for the first one of all
        let path = if path.len() > 1 { path.trim_end_matches('/') } else { path };
        // libctru sends the byte count in bits 14..31 of a static buffer descriptor, including the zero.
        const UNITS: usize = (0x3ffff / 2) - 1;
        if path.len() > UNITS && path.encode_utf16().take(UNITS + 1).count() > UNITS {
            return Err(Error::Bad("path"));
        }
        let mut v = Vec::new();
        v.try_reserve_exact(path.len() + 2).map_err(|_| Error::NoMemory)?;
        v.extend(path.encode_utf16());
        if v.is_empty() {
            v.push(b'/'.into());
        }
        v.push(0);
        Ok(Wide(v))
    }
    fn n(&self) -> u32 {
        self.0.len() as u32 - 1
    }
}
/// The numbers of the file system in the words of `ft_base`. Its own reason stands in the lowest 10 bits. A card that is not there
/// is trouble with the card, not a missing file: nobody shall believe that all songs were deleted.
fn error(rc: i32) -> Error {
    if !of_files(rc) {
        return Error::Io(rc);
    }
    match rc & 0x3FF {
        110..=139 | 250 | 770 | 1018 => Error::Missing,
        180..=199 | 1020 => Error::Bad(TAKEN),
        200..=219 => Error::Full,
        702 | 703 => Error::Bad("path"), // or too long
        _ => Error::Io(rc),
    }
}
const TAKEN: &str = "name is taken";
fn of_files(rc: i32) -> bool {
    rc >> 10 & 0xFF == 17
}
/// "Name is taken" and "no room" also come as mere news, as numbers above 0 (0x082044BE and 0x086044D2, both known to libctru and
/// Luma3DS), and nothing was done then. All reasons from 100 on are troubles.
pub(crate) fn ok(rc: i32) -> Res<()> {
    if rc < 0 || of_files(rc) && rc & 0x3FF >= 100 {
        Err(error(rc))
    } else {
        Ok(())
    }
}
/// An open file. Closed when it goes away.
struct Handle(u32);
impl Handle {
    fn open(path: &Wide, how: u32) -> Res<Handle> {
        let mut h = 0;
        // `Wide` ends with a 0 and lives through the call
        ok(timed(Call::Open, 0, || unsafe { card_open(path.0.as_ptr(), path.n(), how, &mut h) }))?;
        Ok(Handle(h))
    }
    fn size(&self) -> Res<u64> {
        let mut n = 0;
        ok(unsafe { card_size(self.0, &mut n) })?;
        Ok(n)
    }
    fn write(&self, mut at: u64, data: &[u8]) -> Res<()> {
        let mut rest = data.chunks(PIECE).peekable();
        while let Some(p) = rest.next() {
            // the pointer and the length belong to the same slice
            let last = rest.peek().is_none();
            ok(timed(Call::Write, p.len(), || unsafe { card_write(self.0, at, p.as_ptr(), p.len() as u32, last) }))?;
            at += p.len() as u64;
        }
        Ok(())
    }
    /// The console tells some troubles of the card only here.
    fn close(self) -> Res<()> {
        let h = self.0;
        core::mem::forget(self);
        ok(gauge::timed(Call::Change, 0, || unsafe { card_close(h) }))
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // the only owner; nothing was written, or an error is on its way already
        unsafe { card_close(self.0) };
    }
}
struct File {
    h: Handle,
    size: u64,
}
impl Source for File {
    fn len(&self) -> u64 {
        self.size
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let left = self.size.saturating_sub(at).min(buf.len() as u64) as usize;
        let mut n = 0;
        while n < left {
            let to = &mut buf[n..left.min(n + PIECE)];
            let mut got = 0;
            // the console writes at most `to.len()` bytes, through its own view of the memory, not past the cache
            let from = at + n as u64;
            ok(timed(Call::Read, to.len(), || unsafe {
                card_read(self.h.0, from, to.as_mut_ptr(), to.len() as u32, &mut got)
            }))?;
            if got == 0 {
                break;
            }
            n += (got as usize).min(to.len());
        }
        Ok(n)
    }
}
/// A folder that is being read.
struct Dir(CardDir);
impl Drop for Dir {
    fn drop(&mut self) {
        // the only owner
        unsafe { card_dir_close(&self.0) }
    }
}
/// Keep one console directory open between PC requests, with one FSDIR_Read per page.
struct Pages {
    dir: Dir,
    room: Vec<u64>,
    found: Vec<CardEntry>,
    name: String,
}
impl ft_base::files::Directory for Pages {
    fn page(&mut self, each: &mut dyn FnMut(Entry) -> bool) -> Res<bool> {
        let mut got = 0;
        // Both buffers have the capacity required by card_dir_read.
        ok(timed(Call::Folder, 0, || unsafe {
            card_dir_read(&self.dir.0, self.room.as_mut_ptr(), self.found.as_mut_ptr(), &mut got)
        }))?;
        if got as usize > CARD_ENTRIES {
            return Err(Error::Bad("directory count"));
        }
        // Only these entries were initialized by the service.
        unsafe { self.found.set_len(got as usize) };
        for e in &self.found {
            let n = e.name.iter().position(|&c| c == 0).unwrap_or(e.name.len());
            self.name.clear();
            if char::decode_utf16(e.name[..n].iter().copied()).all(|c| c.map(|c| self.name.push(c)).is_ok())
                && !matches!(self.name.as_str(), "" | "." | "..")
                && !each(Entry { name: &self.name, dir: e.dir != 0, size: e.size })
            {
                return Ok(false);
            }
        }
        Ok(got != 0)
    }
}
impl Files for Card {
    fn directory(&self, dir: &str) -> Res<Option<Box<dyn ft_base::files::Directory>>> {
        let path = Wide::new(dir)?;
        let mut name = String::new();
        name.try_reserve_exact(3 * 0x106).map_err(|_| Error::NoMemory)?;
        let mut room = Vec::new();
        // Byte capacity for one native directory batch.
        room.try_reserve_exact(unsafe { card_dir_room() } as usize / 8 + 1).map_err(|_| Error::NoMemory)?;
        let mut found = Vec::new();
        found.try_reserve_exact(CARD_ENTRIES).map_err(|_| Error::NoMemory)?;
        let mut raw = CardDir::default();
        // The path stays alive for the call. Only a successful open creates an owner.
        ok(timed(Call::Open, 0, || unsafe { card_dir_open(path.0.as_ptr(), path.n(), &mut raw) }))?;
        Ok(Some(Box::new(Pages { dir: Dir(raw), room, found, name })))
    }
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        let h = Handle::open(&Wide::new(path)?, CARD_READ)?;
        Ok(Box::new(File { size: h.size()?, h }))
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        let path = Wide::new(dir)?;
        // 40 KB, too much for a stack
        let mut room: Vec<u64> = Vec::new();
        room.try_reserve_exact(unsafe { card_dir_room() } as usize / 8 + 1).map_err(|_| Error::NoMemory)?;
        let mut found: Vec<CardEntry> = Vec::new();
        found.try_reserve_exact(CARD_ENTRIES).map_err(|_| Error::NoMemory)?;
        let mut d = Dir(CardDir::default());
        if let Err(e) = ok(timed(Call::Open, 0, || unsafe { card_dir_open(path.0.as_ptr(), path.n(), &mut d.0) })) {
            core::mem::forget(d); // was never open
            return Err(e);
        }
        let mut name = String::new();
        loop {
            let mut got = 0;
            // fills `room`, which has the size it asked for, and the first `got` of the CARD_ENTRIES places of `found`
            ok(timed(Call::Folder, 0, || unsafe {
                card_dir_read(&d.0, room.as_mut_ptr(), found.as_mut_ptr(), &mut got)
            }))?;
            unsafe { found.set_len((got as usize).min(CARD_ENTRIES)) };
            if found.is_empty() {
                return Ok(());
            }
            for e in &found {
                let n = e.name.iter().position(|&c| c == 0).unwrap_or(e.name.len());
                name.clear();
                let whole = char::decode_utf16(e.name[..n].iter().copied()).all(|c| c.map(|c| name.push(c)).is_ok());
                let useful = whole && !matches!(name.as_str(), "" | "." | "..");
                if useful && !each(Entry { name: &name, dir: e.dir != 0, size: e.size }) {
                    return Ok(());
                }
            }
        }
    }
    fn size(&self, path: &str) -> Res<u64> {
        Handle::open(&Wide::new(path)?, CARD_READ)?.size()
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        let h = Handle::open(&Wide::new(path)?, CARD_WRITE | CARD_CREATE)?;
        // takes the room at once, so that a full card is noticed before the first byte, and cuts off what was longer
        ok(timed(Call::Change, 0, || unsafe { card_set_size(h.0, data.len() as u64) }))?;
        h.write(0, data)?;
        h.close()
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        let h = Handle::open(&Wide::new(path)?, CARD_READ | CARD_WRITE | CARD_CREATE)?;
        if at > h.size()? {
            return Err(Error::Bad("behind the end"));
        }
        h.write(at, data)?;
        h.close()
    }
    fn remove(&self, path: &str) -> Res<()> {
        let p = Wide::new(path)?;
        ok(timed(Call::Change, 0, || unsafe { card_remove(p.0.as_ptr(), p.n()) }))
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        let (a, b) = (Wide::new(from)?, Wide::new(to)?);
        ok(timed(Call::Change, 0, || unsafe { card_rename(a.0.as_ptr(), a.n(), b.0.as_ptr(), b.n()) }))
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        let p = Wide::new(path)?;
        match ok(timed(Call::Change, 0, || unsafe { card_make_dir(p.0.as_ptr(), p.n()) })) {
            Err(Error::Bad(TAKEN)) => Ok(()),
            r => r,
        }
    }
    fn free(&self) -> Res<u64> {
        let mut n = 0;
        ok(unsafe { card_free(&mut n) })?;
        Ok(n)
    }
}

/// The files the program brings along. They can only be read.
pub struct Rom;
struct RomFile {
    file: i32,
    size: u32,
}
impl Source for RomFile {
    fn len(&self) -> u64 {
        self.size.into()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let left = u64::from(self.size).saturating_sub(at).min(buf.len() as u64) as usize;
        // `at` is inside the file and so fits, the length is that of the slice
        let read = || unsafe { rom_read(self.file, at as u32, buf.as_mut_ptr(), left as u32) };
        let n = if left > 0 { timed(Call::Own, left, read) } else { 0 };
        usize::try_from(n).map_err(|_| Error::Io(n))
    }
}
impl Drop for RomFile {
    fn drop(&mut self) {
        // the only owner
        unsafe { rom_close(self.file) }
    }
}
const FIXED: Error = Error::Unsupported("writing into the program");
impl Files for Rom {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        let mut p: Vec<u8> = path.bytes().filter(|&c| c != 0).collect();
        p.push(0);
        let mut size = 0;
        // ends with a 0 and lives through the call
        let file = unsafe { rom_file(p.as_ptr(), &mut size) };
        if file < 0 {
            return Err(if file == ROM_LOST { Error::Io(file) } else { Error::Missing });
        }
        Ok(Box::new(RomFile { file, size }))
    }
    fn size(&self, path: &str) -> Res<u64> {
        Ok(self.open(path)?.len())
    }
    fn list(&self, _: &str, _: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        Err(Error::Unsupported("folders inside the program"))
    }
    fn write(&self, _: &str, _: &[u8]) -> Res<()> {
        Err(FIXED)
    }
    fn write_at(&self, _: &str, _: u64, _: &[u8]) -> Res<()> {
        Err(FIXED)
    }
    fn remove(&self, _: &str) -> Res<()> {
        Err(FIXED)
    }
    fn rename(&self, _: &str, _: &str) -> Res<()> {
        Err(FIXED)
    }
    fn make_dir(&self, _: &str) -> Res<()> {
        Err(FIXED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_as_the_console_wants_them() {
        let w = |s| Wide::new(s).map(|w| String::from_utf16(&w.0[..w.n() as usize]).unwrap());
        assert_eq!(w("/"), Ok("/".into()));
        assert_eq!(w("//"), Ok("/".into()));
        assert_eq!(w("/음악/a\u{1F3B5}.mp3"), Ok("/음악/a\u{1F3B5}.mp3".into()));
        assert_eq!(w("/음악/"), Ok("/음악".into()));
        assert_eq!(w("music"), Err(Error::Bad("path")));
        assert_eq!(w("/a\0b"), Err(Error::Bad("path")));
        assert_eq!(Wide::new("/a\u{1F3B5}").unwrap().n(), 4);
        // letters that were taken apart stay so: the name on the card is written that way
        assert_eq!(Wide::new("/\u{1112}\u{1161}").unwrap().n(), 3);
    }
    #[test]
    fn a_utf16_descriptor_cannot_wrap_at_the_final_zero() {
        let mut path = String::from("/");
        path.push_str(&"가".repeat(131_069));
        assert_eq!(Wide::new(&path).unwrap().n(), 131_070);
        path.push('x');
        assert!(matches!(Wide::new(&path), Err(Error::Bad("path"))));
    }
    #[test]
    fn numbers_of_the_file_system() {
        assert_eq!(error(0xC880_4478u32 as i32), Error::Missing); // no such file: the most frequent one
        assert_eq!(error(0xC860_44D2u32 as i32), Error::Full);
        assert_eq!(error(0xC820_44BEu32 as i32), Error::Bad(TAKEN));
        assert_eq!(error(0xE0E0_46BEu32 as i32), Error::Bad("path"));
        assert_eq!(error(0xE0E0_46BFu32 as i32), Error::Bad("path"));
        assert_eq!(ok(0x0820_44BE), Err(Error::Bad(TAKEN)));
        assert_eq!(ok(0x0860_44D2), Err(Error::Full));
        assert_eq!((ok(0), ok(1)), (Ok(()), Ok(())));
        for other in [0xC8A0_448Du32, 0xD8E0_07F7] {
            assert_eq!(error(other as i32), Error::Io(other as i32)); // no card, not from the file system
        }
    }
}
