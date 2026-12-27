// SPDX-License-Identifier: GPL-3.0-only
//! What lies on a made-up card: names as FAT compares them, files in memory, out of a real folder or worked out while they
//! are read. No time and no faults here. A clone is a copy of the whole card and costs next to nothing.
use ft_base::{files, Error, Res};
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Unbounded};
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::Arc;

/// Writes the bytes from a place on into the buffer.
pub type Make = dyn Fn(u64, &mut [u8]) + Send + Sync;
#[derive(Clone)]
enum Part {
    Bytes(Arc<Vec<u8>>),
    Host(Arc<Path>, u64),
    Made(Arc<Make>, u64),
}
impl Part {
    fn len(&self) -> u64 {
        match self {
            Part::Bytes(b) => b.len() as u64,
            Part::Host(_, n) | Part::Made(_, n) => *n,
        }
    }
}
/// The contents of a file: pieces one behind the other.
#[derive(Clone, Default)]
pub struct Data(Vec<Part>);
impl Data {
    pub fn bytes(b: impl Into<Vec<u8>>) -> Data {
        Data(vec![Part::Bytes(Arc::new(b.into()))])
    }
    pub fn host(path: &Path, len: u64) -> Data {
        Data(vec![Part::Host(path.into(), len)])
    }
    pub fn made(len: u64, f: impl Fn(u64, &mut [u8]) + Send + Sync + 'static) -> Data {
        Data(vec![Part::Made(Arc::new(f), len)])
    }
    pub fn then(mut self, more: Data) -> Data {
        self.0.extend(more.0);
        self
    }
    pub fn len(&self) -> u64 {
        self.0.iter().map(Part::len).sum()
    }
    /// Reads until `out` is full or the end is there.
    pub fn read_at(&self, mut at: u64, mut out: &mut [u8]) -> Res<usize> {
        let mut done = 0;
        for p in &self.0 {
            if at >= p.len() {
                at -= p.len();
                continue;
            }
            let n = out.len().min((p.len() - at) as usize);
            let (now, rest) = out.split_at_mut(n);
            match p {
                Part::Bytes(b) => now.copy_from_slice(&b[at as usize..at as usize + n]),
                Part::Host(path, _) => {
                    let f = std::fs::File::open(path).map_err(|_| Error::Missing)?;
                    f.read_exact_at(now, at).map_err(|_| Error::Short)?;
                }
                Part::Made(f, _) => f(at, now),
            }
            (done, at, out) = (done + n, 0, rest);
            if out.is_empty() {
                break;
            }
        }
        Ok(done)
    }
    pub fn all(&self) -> Res<Vec<u8>> {
        let mut v = vec![0; self.len() as usize];
        self.read_at(0, &mut v)?;
        Ok(v)
    }
}

/// One change of a card, the smallest pieces a power cut can fall between
#[derive(Clone, Debug)]
pub enum Op {
    /// The whole file, new or replaced
    Write(String, Vec<u8>),
    WriteAt(String, u64, Vec<u8>),
    Remove(String),
    Rename(String, String),
    MakeDir(String),
}
impl Op {
    pub fn path(&self) -> &str {
        match self {
            Op::Write(p, _) | Op::WriteAt(p, ..) | Op::Remove(p) | Op::Rename(p, _) | Op::MakeDir(p) => p,
        }
    }
    pub fn bytes(&self) -> usize {
        match self {
            Op::Write(_, d) | Op::WriteAt(_, _, d) => d.len(),
            _ => 0,
        }
    }
}
/// What a cut leaves of the file that was just being written. FAT writes the data, the chain and the length one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Torn {
    /// The bytes that got through
    Short,
    /// The length was never written: new files are empty, old ones as long as before
    Length,
    /// The last block holds something else
    Junk,
}

#[derive(Clone, Default)]
pub struct Shelf {
    /// By the path in small letters; `None` is a folder
    all: BTreeMap<String, (String, Option<Data>)>,
}
fn key(path: &str) -> String {
    path.to_ascii_lowercase()
}
impl Shelf {
    /// A folder of this PC as a card. It is only read.
    pub fn folder(root: &Path) -> std::io::Result<Shelf> {
        let mut s = Shelf::default();
        let mut todo = vec![(root.to_path_buf(), String::new())];
        while let Some((dir, at)) = todo.pop() {
            for e in std::fs::read_dir(dir)? {
                let e = e?;
                let Ok(name) = e.file_name().into_string() else { continue };
                let path = format!("{at}/{name}");
                let meta = std::fs::metadata(e.path())?;
                if meta.is_dir() {
                    s.all.insert(key(&path), (path.clone(), None));
                    todo.push((e.path(), path));
                } else {
                    s.all.insert(key(&path), (path, Some(Data::host(&e.path(), meta.len()))));
                }
            }
        }
        Ok(s)
    }
    /// With everything of another card as well
    pub fn with(mut self, other: Shelf) -> Shelf {
        self.all.extend(other.all);
        self
    }
    /// Writes the files whose paths begin like this into a folder of this PC.
    pub fn save(&self, begin: &str, to: &Path) -> std::io::Result<()> {
        for (path, d) in self.all.values().filter(|v| v.0.starts_with(begin)) {
            let there = to.join(&path[1..]);
            match d {
                None => std::fs::create_dir_all(there)?,
                Some(d) => {
                    std::fs::create_dir_all(there.parent().unwrap_or(to))?;
                    std::fs::write(there, d.all().map_err(|e| std::io::Error::other(e.to_string()))?)?;
                }
            }
        }
        Ok(())
    }
    /// Puts a file, with the folders above it.
    pub fn put(&mut self, path: &str, d: Data) {
        let mut dir = files::folder(path);
        while dir != "/" {
            self.all.entry(key(dir)).or_insert_with(|| (dir.into(), None));
            dir = files::folder(dir);
        }
        self.all.insert(key(path), (path.into(), Some(d)));
    }
    pub fn get(&self, path: &str) -> Res<&Data> {
        self.all.get(&key(path)).and_then(|(_, d)| d.as_ref()).ok_or(Error::Missing)
    }
    pub fn is_dir(&self, path: &str) -> bool {
        path == "/" || matches!(self.all.get(&key(path)), Some((_, None)))
    }
    /// Names in one folder, with their sizes; folders have none.
    pub fn list(&self, dir: &str) -> Res<Vec<(String, Option<u64>)>> {
        if !self.is_dir(dir) {
            return Err(Error::Missing);
        }
        let mut up = key(dir);
        if up != "/" {
            up.push('/');
        }
        let mut v = vec![];
        let mut from = up.clone();
        while let Some((k, (path, d))) = self.all.range::<str, _>((Excluded(from.as_str()), Unbounded)).next() {
            let Some(rest) = k.strip_prefix(&up) else { break };
            match rest.split_once('/') {
                // inside of a folder that was seen already: jump behind all of it ('0' follows '/')
                Some((sub, _)) => from = format!("{up}{sub}0"),
                None => {
                    v.push((files::name(path).into(), d.as_ref().map(Data::len)));
                    from.clone_from(k);
                    continue;
                }
            }
            // a name that is exactly that must not be stepped over
            if let Some((path, d)) = self.all.get(&from) {
                v.push((files::name(path).into(), d.as_ref().map(Data::len)));
            }
        }
        Ok(v)
    }
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.all.values().filter(|v| v.1.is_some()).map(|v| v.0.as_str())
    }
    /// Does it, or says why not, as the card of the console would.
    pub fn apply(&mut self, op: &Op) -> Res<()> {
        let room = |s: &Shelf, p: &str| s.is_dir(files::folder(p)) && !s.is_dir(p);
        match op {
            Op::Write(p, d) => {
                if !room(self, p) {
                    return Err(Error::Missing);
                }
                self.all.insert(key(p), (p.clone(), Some(Data::bytes(d.clone()))));
            }
            Op::WriteAt(p, at, d) => {
                if !room(self, p) {
                    return Err(Error::Missing);
                }
                let e = self.all.entry(key(p)).or_insert_with(|| (p.clone(), Some(Data::default())));
                let old = e.1.get_or_insert_default();
                if *at > old.len() {
                    return Err(Error::Bad("write behind the end"));
                }
                if !matches!(&old.0[..], [Part::Bytes(_)]) {
                    *old = Data::bytes(old.all()?);
                }
                if let [Part::Bytes(b)] = &mut old.0[..] {
                    let (b, at) = (Arc::make_mut(b), *at as usize);
                    b.resize(b.len().max(at + d.len()), 0);
                    b[at..at + d.len()].copy_from_slice(d);
                }
            }
            Op::Remove(p) => _ = self.all.remove(&key(p)).ok_or(Error::Missing)?,
            Op::Rename(a, b) => {
                if self.all.contains_key(&key(b)) {
                    return Err(Error::Bad("name is taken"));
                }
                if !self.is_dir(files::folder(b)) {
                    return Err(Error::Missing);
                }
                let v = self.all.remove(&key(a)).ok_or(Error::Missing)?;
                self.all.insert(key(b), (b.clone(), v.1));
            }
            Op::MakeDir(p) => _ = self.all.entry(key(p)).or_insert_with(|| (p.clone(), None)),
        }
        Ok(())
    }
    /// The power goes while this is being done, after `n` bytes. Changes without bytes either happen or do not.
    pub fn tear(&mut self, op: &Op, n: usize, how: Torn) {
        let n = n.min(op.bytes());
        let before = self.get(op.path()).map(Data::len).ok();
        let cut = match op {
            Op::Write(p, d) => Op::Write(p.clone(), d[..n].to_vec()),
            Op::WriteAt(p, at, d) => Op::WriteAt(p.clone(), *at, d[..n].to_vec()),
            _ => return,
        };
        if self.apply(&cut).is_err() || how == Torn::Short {
            return;
        }
        let Some((_, Some(d))) = self.all.get_mut(&key(op.path())) else { return };
        let Ok(mut b) = d.all() else { return };
        let end = if let Op::WriteAt(_, at, _) = op { *at as usize + n } else { n };
        match how {
            Torn::Length => b.truncate(if matches!(op, Op::Write(..)) { 0 } else { before.unwrap_or(0) as usize }),
            _ => {
                let from = (end.saturating_sub(1) & !511).min(end);
                b[from..end].iter_mut().enumerate().for_each(|(i, v)| *v = (i * 73 + 41) as u8);
            }
        }
        *d = Data::bytes(b);
    }
    /// Turns some bytes of a file over.
    pub fn damage(&mut self, path: &str, seed: u32, places: u32) -> Res<()> {
        let mut b = self.get(path)?.all()?;
        let mut r = ft_base::Rng::new(seed);
        for _ in 0..places.min(b.len() as u32) {
            let i = r.below(b.len() as u32) as usize;
            b[i] ^= 1 << r.below(8);
        }
        self.put(path, Data::bytes(b));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_and_names() {
        let mut s = Shelf::default();
        for p in ["/Music/가/1.mp3", "/Music/가/2.mp3", "/Music/b/c/x", "/Music/b0", "/Music/b.txt", "/music/B/y"] {
            s.put(p, Data::bytes(p.as_bytes()));
        }
        let names = |d: &str| {
            let mut v: Vec<_> = s.list(d).unwrap().into_iter().map(|(n, l)| (n, l.is_none())).collect();
            v.sort();
            v
        };
        let v = |w: &[(&str, bool)]| w.iter().map(|&(n, d)| (n.to_string(), d)).collect::<Vec<_>>();
        assert_eq!(names("/"), v(&[("Music", true)]));
        assert_eq!(names("/MUSIC"), v(&[("b", true), ("b.txt", false), ("b0", false), ("가", true)]));
        assert_eq!(names("/music/B"), v(&[("c", true), ("y", false)]));
        assert_eq!(s.list("/music/b0"), Err(Error::Missing));
        assert_eq!(s.get("/music/가/2.MP3").unwrap().len(), 16);
    }
    #[test]
    fn contents_in_pieces() {
        let d = Data::bytes(*b"head")
            .then(Data::made(1000, |at, b| b.iter_mut().enumerate().for_each(|(i, v)| *v = (at + i as u64) as u8)));
        let mut b = [0; 8];
        assert_eq!((d.len(), d.read_at(2, &mut b)), (1004, Ok(8)));
        assert_eq!(b, [b'a', b'd', 0, 1, 2, 3, 4, 5]);
        assert_eq!((d.read_at(1000, &mut b), d.read_at(2000, &mut b)), (Ok(4), Ok(0)));
    }
    #[test]
    fn what_a_cut_leaves() {
        let mut s = Shelf::default();
        s.apply(&Op::MakeDir("/a".into())).unwrap();
        s.apply(&Op::Write("/a/x".into(), vec![1; 1000])).unwrap();
        let left = |op: Op, n, how| {
            let mut t = s.clone();
            t.tear(&op, n, how);
            t.get(op.path()).and_then(Data::all).unwrap()
        };
        let w = Op::Write("/a/x".into(), vec![2; 1000]);
        assert_eq!(left(w.clone(), 10, Torn::Short), [2; 10]);
        assert_eq!(left(w, 10, Torn::Length), []);
        let at = Op::WriteAt("/a/x".into(), 900, vec![3; 200]);
        assert_eq!(left(at.clone(), 150, Torn::Length).len(), 1000);
        let junk = left(at, 200, Torn::Junk);
        assert_eq!((junk.len(), junk[950], junk[1023] == 3, junk[1050] == 3), (1100, 3, true, false));
        let mut t = s.clone();
        t.tear(&Op::Remove("/a/x".into()), 0, Torn::Short);
        assert!(t.get("/a/x").is_ok());
        assert_eq!(s.apply(&Op::Rename("/a/x".into(), "/b/x".into())), Err(Error::Missing));
        s.apply(&Op::Rename("/a/x".into(), "/A/Y".into())).unwrap();
        assert_eq!(s.paths().collect::<Vec<_>>(), ["/A/Y"]);
    }
}
