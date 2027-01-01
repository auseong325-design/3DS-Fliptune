// SPDX-License-Identifier: MIT
//! Sound archives of the DS: which songs are in them. The sequences are computed, the streams behind them are played as
//! they lie there.
use super::*;
use ft_base::room::zeros;

pub(crate) struct Song {
    /// Where its name begins in the names, or 0
    name: usize,
    /// Place and length of a stream. A sequence has none.
    pub stream: Option<(u64, u64)>,
}
pub(crate) struct Songs {
    pub all: Vec<Song>,
    names: Vec<u8>,
}
/// The lists of a larger archive are not read.
const LISTS: u32 = 1 << 20;
/// More songs of one file are not shown.
const MOST: usize = 999;

fn le32(b: &[u8], at: usize) -> u32 {
    b.get(at..).and_then(|v| v.get(..4)).map_or(0, |v| u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}

// Keep these limits and the order of occupied rows in sync with codec/render/sdat/archive.c.
// Only the small SSAR index is needed at scan time. Sequence commands are shared by
// all rows, so the selected one must still have access to the whole commands area.
const ARCHIVES: usize = 1024;
const ROWS: usize = 65536;

fn symbol(names: &[u8], list: usize, k: usize, nested: bool) -> usize {
    if list < 0x28 || k >= le32(names, list) as usize {
        return 0;
    }
    le32(names, list + if nested { 8 + k * 8 } else { 4 + k * 4 }) as usize
}

impl Songs {
    fn ssar(&mut self, src: &mut dyn Source, at: u64, room: u64, symbols: usize, left: &mut usize) -> Res<()> {
        const BAD: Error = Error::Bad("SSAR");
        if !(0x20..=LISTS as u64).contains(&room) || room > src.len().saturating_sub(at) {
            return Err(BAD);
        }
        let mut h = [0u8; 32];
        src.read_full(at, &mut h)?;
        let size = le32(&h, 8) as usize;
        let events = le32(&h, 24) as usize;
        let count = le32(&h, 28) as usize;
        if !h.starts_with(b"SSAR\xff\xfe\0\x01")
            || le32(&h, 12) != 0x10010
            || &h[16..20] != b"DATA"
            || size as u64 > room
            || size < 32
            || le32(&h, 20) as usize != size - 16
            || count > *left
            || events < 32 + count * 12
            || events >= size
        {
            return Err(BAD);
        }
        *left -= count;
        let mut rows = [0; 32 * 12];
        for first in (0..count).step_by(32) {
            let batch = (count - first).min(32);
            src.read_full(at + 32 + first as u64 * 12, &mut rows[..batch * 12])?;
            for k in 0..batch {
                let off = k * 12;
                if le32(&rows, off) as usize >= size - events || rows[off + 6] > 127 {
                    continue; // unused (-1) or outside this file
                }
                let name = symbol(&self.names, symbols, first + k, false);
                self.all.try_reserve(1).map_err(|_| Error::NoMemory)?;
                self.all.push(Song { name, stream: None });
                if self.all.len() == MOST {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
    /// `None` means this is neither SDAT nor a standalone SSAR.
    pub fn read(src: &mut dyn Source, names: bool) -> Res<Option<Self>> {
        Self::read_with(src, names, true)
    }
    // NCSF uses SSEQ numbers, and its inflater only reads forward.
    pub fn packed(src: &mut dyn Source) -> Res<Option<Self>> {
        Self::read_with(src, false, false)
    }
    fn read_with(src: &mut dyn Source, names: bool, nested: bool) -> Res<Option<Self>> {
        let mut h = [0; 0x40];
        if src.read_full(0, &mut h[..4]).is_err() {
            return Ok(None);
        }
        let mut left = ROWS;
        if nested && h.starts_with(b"SSAR") {
            let mut out = Self { all: Vec::new(), names: Vec::new() };
            let len = src.len();
            out.ssar(src, 0, len, 0, &mut left)?;
            if out.all.is_empty() {
                return Err(Error::Bad("empty SSAR"));
            }
            return Ok(Some(out));
        }
        if !h.starts_with(b"SDAT") {
            return Ok(None);
        }
        src.read_full(4, &mut h[4..])?;
        // Missing SYMB, INFO or FAT sections have no entries.
        let mut part = |at: usize, wanted: bool| {
            let (at, len) = (le32(&h, at), le32(&h, at + 4));
            let mut b = zeros(if wanted && at > 0 && len <= LISTS { len as usize } else { 0 })?;
            src.read_full(at as u64, &mut b).map(|_| b)
        };
        let names = part(0x10, names)?;
        let lists = part(0x18, true)?;
        let files = part(0x20, true)?;
        if lists.len() < 0x28 {
            return Err(Error::Bad("SDAT"));
        }
        let mut out = Self { all: Vec::new(), names };
        // Append SSAR only after all old numbers (SSEQ, then STRM).
        for group in [0, 7, 1] {
            if group == 1 && !nested {
                break;
            }
            let list = le32(&lists, 8 + 4 * group) as usize;
            if list < 0x28 || list > lists.len() - 4 {
                continue;
            }
            let count = (le32(&lists, list) as usize).min((lists.len() - 4 - list) / 4);
            let called = le32(&out.names, 8 + 4 * group) as usize;
            for k in 0..count {
                if out.all.len() == MOST || group == 1 && (k >= ARCHIVES || left == 0) {
                    break;
                }
                let at = le32(&lists, list + 4 + 4 * k) as usize;
                let nested = group == 1;
                if at < 0x28 || at > lists.len() - if nested { 4 } else { 8 } {
                    continue;
                }
                let name = symbol(&out.names, called, k, nested);
                let file = 12 + 16 * (le32(&lists, at) & if nested { 0xffff } else { 0xff_ffff }) as usize;
                let member = (le32(&files, file) as u64, le32(&files, file + 4) as u64);
                if nested {
                    let before = out.all.len();
                    if member.0 >= 0x40 {
                        match out.ssar(src, member.0, member.1, name, &mut left) {
                            Ok(()) => (),
                            Err(Error::Bad(_)) => out.all.truncate(before),
                            Err(e) => return Err(e),
                        }
                    }
                } else {
                    out.all.try_reserve(1).map_err(|_| Error::NoMemory)?;
                    out.all.push(Song { name, stream: (group == 7).then_some(member) });
                }
            }
        }
        if out.all.is_empty() {
            return Err(Error::Bad("SDAT"));
        }
        Ok(Some(out))
    }
    pub fn name(&self, song: &Song) -> &[u8] {
        let b = if song.name >= 0x28 { self.names.get(song.name..).unwrap_or(&[]) } else { &[] };
        &b[..b.len().min(100)]
    }
}

/// A piece of a file as a file
pub(crate) struct Part<S> {
    pub src: S,
    pub at: u64,
    pub len: u64,
}
impl<S: Source> Source for Part<S> {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        let n = self.len.saturating_sub(at).min(buf.len() as u64) as usize;
        self.src.read_at(self.at + at, &mut buf[..n])
    }
}

#[test]
fn sequences_and_streams() {
    let words = |w: &[u32]| w.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
    // names: a list of two for the sequences, none for the streams
    let mut names = words(&[0x424D_5953, 0, 0x28, 0, 0, 0, 0, 0, 0, 0, 2, 0x34, 0]);
    names.extend(b"SEQ_ONE\0");
    // lists: three sequences, of which the second is empty, and a stream in the file 1
    let mut lists = words(&[0x4F46_4E49, 0, 0x28, 0, 0, 0, 0, 0, 0, 0x38, 3, 0x40, 0, 0x4C, 1, 0x58]);
    lists.extend(words(&[0; 6]));
    lists.extend(words(&[1, 0]));
    let mut stream = b"STRM".to_vec();
    stream.resize(0x68, 0);
    let put = |b: &mut Vec<u8>, at: usize, w: u32| b[at..at + 4].copy_from_slice(&w.to_le_bytes());
    for (at, w) in
        [(24, 1 << 16), (28, 8000), (36, 400), (40, 0x68), (44, 1), (48, 400), (52, 400), (56, 400), (60, 400)]
    {
        put(&mut stream, at, w);
    }
    stream.resize(0x68 + 400, 5);
    let at = 0x40 + names.len();
    let files = at + lists.len();
    let data = files + 12 + 32;
    let mut b = b"SDAT".to_vec();
    b.resize(0x40, 0);
    for (k, w) in [0x40, names.len(), at, lists.len(), files, 12 + 32].into_iter().enumerate() {
        put(&mut b, 0x10 + 4 * k, w as u32);
    }
    b.extend(names);
    b.extend(lists);
    b.extend(words(&[0x2054_4146, 0, 2, 0, 0, 0, 0, data as u32, stream.len() as u32, 0, 0]));
    b.extend(&stream);
    let i = crate::probe(&mut &b[..], "a.sdat").unwrap();
    let pieces: Vec<_> = i.pieces.iter().map(|p| (&p.title[..], p.ms)).collect();
    assert_eq!(pieces, [("SEQ_ONE", 0), ("", 0), ("", 50)]);
    let open = |name| crate::open(Box::new(Arc::new(b.clone())), name).unwrap().stream().codec;
    assert_eq!((open("a.sdat*1"), open("a.sdat*2"), open("a.sdat*3")), (Codec::Render, Codec::Render, Codec::Pcm));
    assert!(crate::probe(&mut &b[..files], "a.sdat").is_err());
}

#[cfg(test)]
mod archives {
    use super::*;
    use alloc::vec;
    fn put(b: &mut [u8], at: usize, n: usize) {
        b[at..at + 4].copy_from_slice(&(n as u32).to_le_bytes());
    }
    fn ssar() -> Vec<u8> {
        let mut f = vec![0; 0x44];
        f[..8].copy_from_slice(b"SSAR\xff\xfe\0\x01");
        f[16..20].copy_from_slice(b"DATA");
        f.extend([0x80, 1, 0xff, 0x94, 0, 0, 0]);
        for (p, n) in [(8, 75), (12, 0x10010), (20, 59), (24, 68), (28, 3), (32, 3), (44, u32::MAX as usize), (56, 0)] {
            put(&mut f, p, n);
        }
        f
    }

    #[test]
    fn standalone_sparse_rows() {
        let mut f = ssar();
        let i = crate::probe(&mut &f[..], "test.ssar").unwrap();
        assert_eq!(i.pieces.len(), 2);
        let d = crate::open(Box::new(Arc::new(f.clone())), "test.ssar*2").unwrap();
        assert_eq!(d.stream().codec, Codec::Render);
        let whole = d.stream().whole.as_ref().unwrap();
        assert_eq!((whole.kind, whole.song, &whole.name[..]), (7, 2, "test.ssar"));
        assert!(matches!(crate::open(Box::new(Arc::new(f.clone())), "test.ssar*3"), Err(Error::Missing)));
        for end in 4..f.len() {
            assert!(Songs::read(&mut &f[..end], false).is_err());
        }
        put(&mut f, 32, 7);
        let i = Songs::read(&mut &f[..], false).unwrap().unwrap();
        assert_eq!(i.all.len(), 1);
        put(&mut f, 56, 8);
        assert!(Songs::read(&mut &f[..], false).is_err());
        for (at, n) in [(28, u32::MAX as usize), (12, 0), (20, 1), (24, 36), (24, u32::MAX as usize)] {
            let mut bad = ssar();
            put(&mut bad, at, n);
            assert!(Songs::read(&mut &bad[..], false).is_err());
        }
    }

    #[test]
    fn sdat_appends_named_ssar_after_existing_songs() {
        let mut names = vec![0; 96];
        names[..4].copy_from_slice(b"SYMB");
        for (p, n) in [(12, 40), (40, 1), (48, 52), (52, 3), (56, 96), (64, 102)] {
            put(&mut names, p, n);
        }
        names.extend(b"FIRST\0SECOND\0");
        let mut lists = vec![0; 84];
        lists[..4].copy_from_slice(b"INFO");
        for (p, n) in [(8, 40), (36, 48), (12, 56), (40, 1), (44, 64), (48, 1), (52, 72), (56, 1), (60, 80), (80, 1)] {
            put(&mut lists, p, n);
        }
        let mut stream = vec![0; 0x68 + 400];
        stream[..4].copy_from_slice(b"STRM");
        for (at, n) in
            [(24, 1 << 16), (28, 8000), (36, 400), (40, 0x68), (44, 1), (48, 400), (52, 400), (56, 400), (60, 400)]
        {
            put(&mut stream, at, n);
        }
        let sub = ssar();
        let info = 64 + names.len();
        let fat = info + lists.len();
        let data = fat + 44;
        let mut f = vec![0; 64];
        f[..4].copy_from_slice(b"SDAT");
        for (p, n) in [(16, 64), (20, names.len()), (24, info), (28, lists.len()), (32, fat), (36, 44)] {
            put(&mut f, p, n);
        }
        f.extend(names);
        f.extend(lists);
        f.resize(data, 0);
        f[fat..fat + 4].copy_from_slice(b"FAT ");
        for (p, n) in [(8, 2), (12, data), (16, stream.len()), (28, data + stream.len()), (32, sub.len())] {
            put(&mut f, fat + p, n);
        }
        f.extend(stream);
        f.extend(sub);
        let i = crate::probe(&mut &f[..], "set.sdat").unwrap();
        assert_eq!(
            i.pieces.iter().map(|p| (&p.title[..], p.ms)).collect::<Vec<_>>(),
            [("", 0), ("", 50), ("FIRST", 0), ("SECOND", 0)]
        );
        for (name, codec) in [
            ("set.sdat*1", Codec::Render),
            ("set.sdat*2", Codec::Pcm),
            ("set.sdat*3", Codec::Render),
            ("set.sdat*4", Codec::Render),
        ] {
            let d = crate::open(Box::new(Arc::new(f.clone())), name).unwrap();
            assert_eq!(d.stream().codec, codec);
        }
        assert_eq!(Songs::packed(&mut &f[..]).unwrap().unwrap().all.len(), 2);
        f.pop();
        assert_eq!(Songs::read(&mut &f[..], true).unwrap().unwrap().all.len(), 2);
        put(&mut f, 64 + 12, u32::MAX as usize);
        assert_eq!(Songs::read(&mut &f[..], true).unwrap().unwrap().all.len(), 2);
    }
}
