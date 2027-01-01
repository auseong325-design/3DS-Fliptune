// SPDX-License-Identifier: MIT
//! Files as the parts see them. The console, the PC and the tests each bring their own.
use crate::{Error, Res};
use alloc::{boxed::Box, collections::BTreeMap, string::String, string::ToString, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Bytes that can be read from any place. One owner, one thread at a time.
#[allow(clippy::len_without_is_empty)]
pub trait Source: Send {
    fn len(&self) -> u64;
    /// Reads at most `buf.len()` bytes from `at`. Less than that only at the end; 0 at or behind the end.
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize>;
    /// All of `buf`, or `Error::Short`.
    fn read_full(&mut self, at: u64, buf: &mut [u8]) -> Res<()> {
        let mut n = 0;
        while n < buf.len() {
            match self.read_at(at + n as u64, &mut buf[n..])? {
                0 => return Err(Error::Short),
                k => n += k,
            }
        }
        Ok(())
    }
}
impl<S: Source + ?Sized> Source for &mut S {
    fn len(&self) -> u64 {
        (**self).len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        (**self).read_at(at, buf)
    }
}
impl<S: Source + ?Sized> Source for Box<S> {
    fn len(&self) -> u64 {
        (**self).len()
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        (**self).read_at(at, buf)
    }
}
impl Source for &[u8] {
    fn len(&self) -> u64 {
        <[u8]>::len(self) as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let a = at.min(<[u8]>::len(self) as u64) as usize;
        let n = buf.len().min(<[u8]>::len(self) - a);
        buf[..n].copy_from_slice(&self[a..a + n]);
        Ok(n)
    }
}
/// Bytes shared by reference count, as a source of its own.
impl Source for Arc<Vec<u8>> {
    fn len(&self) -> u64 {
        Vec::len(self) as u64
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        (&self[..]).read_at(at, buf)
    }
}

/// One line of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub name: &'a str,
    pub dir: bool,
    pub size: u64,
}

/// A forward-only folder for clients that must yield between directory reads.
pub trait Directory: Send {
    /// At most 32 entries. False at the end, also if the callback asked to stop.
    fn page(&mut self, each: &mut dyn FnMut(Entry) -> bool) -> Res<bool>;
}

/// A card. Used from several threads at once, so nothing here keeps a "current folder".
/// Every call may take long on the console: a single write has been seen to block for 4.8 seconds.
pub trait Files: Send + Sync {
    fn open(&self, path: &str) -> Res<Box<dyn Source>>;
    /// Calls `each` for every entry except `.` and `..`, in the card's own order, until it returns false.
    /// Names that are not valid UTF-16 are left out.
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()>;
    /// None for cards with only the whole-folder interface.
    fn directory(&self, _dir: &str) -> Res<Option<Box<dyn Directory>>> {
        Ok(None)
    }
    fn size(&self, path: &str) -> Res<u64>;
    /// The whole file, new or replaced. Not safe against a power cut: see `slots`.
    fn write(&self, path: &str, data: &[u8]) -> Res<()>;
    /// Writes into an existing or new file from `at` on, which is at most the present length.
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()>;
    fn remove(&self, path: &str) -> Res<()>;
    /// Fails if `to` exists.
    fn rename(&self, from: &str, to: &str) -> Res<()>;
    /// Makes one folder. Fine if it is there already.
    fn make_dir(&self, path: &str) -> Res<()>;
    /// Bytes still free on the card, if the system says so quickly.
    fn free(&self) -> Res<u64> {
        Err(Error::Unsupported("free space"))
    }
    fn append(&self, path: &str, data: &[u8]) -> Res<()> {
        let at = match self.size(path) {
            Ok(n) => n,
            Err(Error::Missing) => 0,
            Err(e) => return Err(e),
        };
        self.write_at(path, at, data)
    }
    /// The whole file into memory, if it is no longer than `limit`.
    fn read(&self, path: &str, limit: usize) -> Res<Vec<u8>> {
        let mut f = self.open(path)?;
        let n = f.len();
        if n > limit as u64 {
            return Err(Error::TooBig);
        }
        let mut v = Vec::new();
        v.try_reserve_exact(n as usize).map_err(|_| Error::NoMemory)?;
        v.resize(n as usize, 0);
        f.read_full(0, &mut v)?;
        Ok(v)
    }
}

impl<F: Files + ?Sized> Files for &F {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        (**self).open(path)
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        (**self).list(dir, each)
    }
    fn directory(&self, dir: &str) -> Res<Option<Box<dyn Directory>>> {
        (**self).directory(dir)
    }
    fn size(&self, path: &str) -> Res<u64> {
        (**self).size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        (**self).write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        (**self).write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        (**self).remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        (**self).rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        (**self).make_dir(path)
    }
    fn free(&self) -> Res<u64> {
        (**self).free()
    }
}

/// `/music/a.mp3` → `/music`; `/a.mp3` → `/`
pub fn folder(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &path[..i],
    }
}
/// `/music/a.mp3` → `a.mp3`
pub fn name(path: &str) -> &str {
    &path[path.rfind('/').map_or(0, |i| i + 1)..]
}
/// `a.b.mp3` → `a.b`. A name that begins with its only dot keeps it.
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(0) | None => name,
        Some(i) => &name[..i],
    }
}
/// Lower-case extension of at most 8 letters, without the dot. `song.FLAC` → `flac`
pub fn ext(path: &str) -> String {
    let n = name(path);
    match n.rfind('.') {
        Some(i) if i > 0 && (n.len() - i <= 9 || n[i + 1..].eq_ignore_ascii_case("switch_audio")) => {
            n[i + 1..].to_ascii_lowercase()
        }
        _ => String::new(),
    }
}
pub fn join(dir: &str, name: &str) -> String {
    let mut s = String::with_capacity(dir.len() + name.len() + 1);
    s.push_str(dir);
    if !s.ends_with('/') {
        s.push('/');
    }
    s.push_str(name);
    s
}

/// A card in memory, for tests and demonstrations. Names are compared the way FAT does it: capitals do not matter for A-Z.
#[derive(Default)]
pub struct Mem {
    files: spin::Lock<BTreeMap<String, (String, Option<Arc<Vec<u8>>>)>>,
}
impl Mem {
    pub fn new() -> Self {
        Self::default()
    }
    /// Puts a file and all folders above it.
    pub fn put(&self, path: &str, data: impl Into<Vec<u8>>) {
        let mut d = folder(path);
        let mut m = self.files.lock();
        while d != "/" {
            m.entry(d.to_ascii_lowercase()).or_insert_with(|| (d.to_string(), None));
            d = folder(d);
        }
        m.insert(path.to_ascii_lowercase(), (path.to_string(), Some(Arc::new(data.into()))));
    }
    pub fn paths(&self) -> Vec<String> {
        self.files.lock().values().filter(|v| v.1.is_some()).map(|v| v.0.clone()).collect()
    }
}
impl Files for Mem {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        match self.files.lock().get(&path.to_ascii_lowercase()) {
            Some((_, Some(d))) => Ok(Box::new(d.clone())),
            _ => Err(Error::Missing),
        }
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        let key = dir.to_ascii_lowercase();
        let m = self.files.lock();
        if key != "/" && !matches!(m.get(&key), Some((_, None))) {
            return Err(Error::Missing);
        }
        let inside = if key == "/" { key } else { key + "/" };
        let v: Vec<_> = m
            .range(inside.clone()..)
            .take_while(|(k, _)| k.starts_with(&inside))
            .map(|(_, v)| v)
            .filter(|(p, _)| folder(p).eq_ignore_ascii_case(dir))
            .map(|(p, d)| (name(p).to_string(), d.as_ref().map(|d| d.len() as u64)))
            .collect();
        drop(m);
        for (n, d) in &v {
            if !each(Entry { name: n, dir: d.is_none(), size: d.unwrap_or(0) }) {
                break;
            }
        }
        Ok(())
    }
    fn size(&self, path: &str) -> Res<u64> {
        match self.files.lock().get(&path.to_ascii_lowercase()) {
            Some((_, Some(d))) => Ok(d.len() as u64),
            _ => Err(Error::Missing),
        }
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        let k = path.to_ascii_lowercase();
        let up = folder(&k).to_string();
        let mut m = self.files.lock();
        if up != "/" && !matches!(m.get(&up), Some((_, None))) || matches!(m.get(&k), Some((_, None))) {
            return Err(Error::Missing);
        }
        m.insert(k, (path.to_string(), Some(Arc::new(data.to_vec()))));
        Ok(())
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        let mut v = match self.open(path) {
            Ok(_) => self.read(path, usize::MAX)?,
            Err(_) => Vec::new(),
        };
        if at > v.len() as u64 {
            return Err(Error::Bad("write behind the end"));
        }
        let end = (at as usize + data.len()).max(v.len());
        v.resize(end, 0);
        v[at as usize..at as usize + data.len()].copy_from_slice(data);
        self.write(path, &v)
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.files.lock().remove(&path.to_ascii_lowercase()).map(|_| ()).ok_or(Error::Missing)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        let mut m = self.files.lock();
        if m.contains_key(&to.to_ascii_lowercase()) {
            return Err(Error::Bad("name is taken"));
        }
        let v = m.remove(&from.to_ascii_lowercase()).ok_or(Error::Missing)?;
        m.insert(to.to_ascii_lowercase(), (to.to_string(), v.1));
        Ok(())
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        let mut m = self.files.lock();
        m.entry(path.to_ascii_lowercase()).or_insert_with(|| (path.to_string(), None));
        Ok(())
    }
}

/// A card that loses its power after so many written bytes: the last write is cut short, everything after it fails. For tests.
/// Emptying, removing, renaming a file and making a folder count as one byte, so that a cut can fall between any two of them.
pub struct Mortal<F> {
    pub card: F,
    left: AtomicUsize,
}
impl<F: Files> Mortal<F> {
    pub fn new(card: F, bytes: usize) -> Self {
        Mortal { card, left: AtomicUsize::new(bytes) }
    }
    pub fn dead(&self) -> bool {
        self.left.load(Relaxed) == 0
    }
    /// How many of `n` bytes still get through.
    fn spend(&self, n: usize) -> usize {
        let had = self.left.load(Relaxed);
        self.left.store(had.saturating_sub(n), Relaxed);
        had.min(n)
    }
    fn alive<T>(&self, f: impl FnOnce(&F) -> Res<T>) -> Res<T> {
        if self.dead() {
            Err(Error::Io(-1))
        } else {
            f(&self.card)
        }
    }
}
impl<F: Files> Files for Mortal<F> {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        self.alive(|c| c.open(path))
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.alive(|c| c.list(dir, each))
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.alive(|c| c.size(path))
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.alive(|c| {
            self.spend(1);
            let n = self.spend(data.len());
            c.write(path, &data[..n])
        })?;
        self.alive(|_| Ok(()))
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.alive(|c| c.write_at(path, at, &data[..self.spend(data.len())]))?;
        self.alive(|_| Ok(()))
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.alive(|c| c.remove(path)).inspect(|_| _ = self.spend(1))
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.alive(|c| c.rename(from, to)).inspect(|_| _ = self.spend(1))
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.alive(|c| c.make_dir(path)).inspect(|_| _ = self.spend(1))
    }
}

/// A card on which single calls fail: `fails` is asked with the name of the call and the path. For tests, and for giving up a
/// long saving in the middle.
pub struct Moody<F, Q> {
    pub card: F,
    pub fails: Q,
}
impl<F: Files, Q: Fn(&str, &str) -> bool + Send + Sync> Moody<F, Q> {
    fn ask(&self, call: &str, path: &str) -> Res<&F> {
        if (self.fails)(call, path) {
            Err(Error::Io(-2))
        } else {
            Ok(&self.card)
        }
    }
}
impl<F: Files, Q: Fn(&str, &str) -> bool + Send + Sync> Files for Moody<F, Q> {
    fn open(&self, path: &str) -> Res<Box<dyn Source>> {
        self.ask("open", path)?.open(path)
    }
    fn list(&self, dir: &str, each: &mut dyn FnMut(Entry) -> bool) -> Res<()> {
        self.ask("list", dir)?.list(dir, each)
    }
    fn directory(&self, dir: &str) -> Res<Option<Box<dyn Directory>>> {
        self.ask("directory", dir)?.directory(dir)
    }
    fn free(&self) -> Res<u64> {
        self.ask("free", "")?.free()
    }
    fn size(&self, path: &str) -> Res<u64> {
        self.ask("size", path)?.size(path)
    }
    fn write(&self, path: &str, data: &[u8]) -> Res<()> {
        self.ask("write", path)?.write(path, data)
    }
    fn write_at(&self, path: &str, at: u64, data: &[u8]) -> Res<()> {
        self.ask("write_at", path)?.write_at(path, at, data)
    }
    fn remove(&self, path: &str) -> Res<()> {
        self.ask("remove", path)?.remove(path)
    }
    fn rename(&self, from: &str, to: &str) -> Res<()> {
        self.ask("rename", from)?.rename(from, to)
    }
    fn make_dir(&self, path: &str) -> Res<()> {
        self.ask("make_dir", path)?.make_dir(path)
    }
}

/// Replace a staging file in individually checked pieces, including an empty file.
pub fn stage(card: &dyn Files, path: &str, bytes: &[u8]) -> Res<()> {
    let mut pieces = bytes.chunks(16 << 10);
    card.write(path, pieces.next().unwrap_or_default())?;
    for (i, part) in pieces.enumerate() {
        card.write_at(path, ((i + 1) << 14) as u64, part)?;
    }
    Ok(())
}

/// A batch that can yield to playback. No call goes through after the
/// first refusal. Success still counts if only journal cleanup had to wait.
pub fn guarded<T>(
    card: &dyn Files,
    may: &(dyn Fn() -> bool + Sync),
    ask: impl FnOnce(&dyn Files) -> Res<T>,
) -> Option<Res<T>> {
    use core::sync::atomic::AtomicBool;
    let held = AtomicBool::new(false);
    let fails = |call: &str, _: &str| {
        if !held.load(Relaxed) && matches!(call, "write" | "write_at" | "make_dir" | "remove" | "rename") && !may() {
            held.store(true, Relaxed);
        }
        held.load(Relaxed)
    };
    let answer = ask(&Moody { card, fails });
    (answer.is_ok() || !held.load(Relaxed)).then_some(answer)
}

/// The smallest lock there is, only for `Mem`: on the console nothing that plays ever waits for a lock.
mod spin {
    use core::cell::UnsafeCell;
    use core::ops::{Deref, DerefMut};
    use core::sync::atomic::{AtomicBool, Ordering::*};
    #[derive(Default)]
    pub struct Lock<T> {
        busy: AtomicBool,
        v: UnsafeCell<T>,
    }
    unsafe impl<T: Send> Sync for Lock<T> {}
    unsafe impl<T: Send> Send for Lock<T> {}
    pub struct Guard<'a, T>(&'a Lock<T>);
    impl<T> Lock<T> {
        pub fn lock(&self) -> Guard<'_, T> {
            while self.busy.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
                core::hint::spin_loop();
            }
            Guard(self)
        }
    }
    impl<T> Deref for Guard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.0.v.get() }
        }
    }
    impl<T> DerefMut for Guard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.0.v.get() }
        }
    }
    impl<T> Drop for Guard<'_, T> {
        fn drop(&mut self) {
            self.0.busy.store(false, Release)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guarding_the_drawer_keeps_the_other_card_queries() {
        let card = Moody { card: Mem::new(), fails: |call: &str, _: &str| matches!(call, "free" | "directory") };
        let guarded = Moody { card: &card, fails: |_: &str, path: &str| path.ends_with("/.ft-ready") };
        // The recorder and the shelves must still reach the underlying card, including its errors.
        assert_eq!(guarded.free(), Err(Error::Io(-2)));
        assert!(matches!(guarded.directory("/DCIM"), Err(Error::Io(-2))));
    }
    #[test]
    fn names() {
        assert_eq!((folder("/a/b.mp3"), name("/a/b.mp3"), folder("/b")), ("/a", "b.mp3", "/"));
        assert_eq!((ext("/a.b/C.FLAC"), ext("/a.b/c"), ext("/.x")), ("flac".into(), "".into(), "".into()));
        assert_eq!(
            (stem("a.b.mp3"), stem(".x"), join("/", "a"), join("/a", "b")),
            ("a.b", ".x", "/a".into(), "/a/b".into())
        );
    }
    #[test]
    fn a_card_in_memory() {
        let m = Mem::new();
        m.put("/music/가/1.mp3", vec![1, 2, 3]);
        m.put("/Music/2.mp3", vec![4]);
        let mut v = vec![];
        m.list("/MUSIC", &mut |e| {
            v.push((e.name.to_string(), e.dir, e.size));
            true
        })
        .unwrap();
        v.sort();
        assert_eq!(v, [("2.mp3".into(), false, 1), ("가".into(), true, 0)]);
        assert_eq!(m.read("/music/가/1.MP3", 10), Ok(vec![1, 2, 3]));
        assert_eq!(m.read("/music/가/1.MP3", 2), Err(Error::TooBig));
        m.append("/music/2.mp3", &[5, 6]).unwrap();
        m.write_at("/music/2.mp3", 1, &[9]).unwrap();
        assert_eq!(m.read("/music/2.mp3", 10), Ok(vec![4, 9, 6]));
        assert_eq!(m.write("/nowhere/x", &[]), Err(Error::Missing));
        assert_eq!(m.rename("/music/2.mp3", "/music/가"), Err(Error::Bad("name is taken")));
        m.remove("/music/2.mp3").unwrap();
        assert!(m.open("/music/2.mp3").is_err());
    }
    #[test]
    fn a_card_that_dies() {
        for bytes in 0..12 {
            let m = Mem::new();
            m.put("/x", vec![1, 2, 3]);
            let c = Mortal::new(m, bytes);
            // 1 + 4, 2, 1, 1
            let all = c
                .write("/x", &[9; 4])
                .and_then(|_| c.write_at("/x", 3, &[8, 8]))
                .and_then(|_| c.rename("/x", "/y"))
                .and_then(|_| c.remove("/y"));
            assert_eq!((all.is_ok(), c.dead()), (bytes >= 9, bytes <= 9), "{bytes}");
            let want: Option<&[u8]> = match bytes {
                0 => Some(&[1, 2, 3]),
                1..=5 => Some(&[9; 4][..bytes - 1]),
                6 => Some(&[9, 9, 9, 8]),
                7 => Some(&[9, 9, 9, 8, 8]),
                _ => None,
            };
            assert_eq!(c.card.read("/x", 9).ok().as_deref(), want, "{bytes}");
            assert_eq!(c.card.paths().len(), (bytes < 9) as usize);
        }
    }
}
