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
    b.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
impl Songs {
    /// `None`: this is no archive.
    pub fn read(src: &mut dyn Source, names: bool) -> Res<Option<Self>> {
        let mut h = [0; 0x40];
        if src.read_full(0, &mut h).is_err() || !h.starts_with(b"SDAT") {
            return Ok(None);
        }
        // names, lists, places of the files: a part that is missing is empty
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
        let mut all = Vec::new();
        for (group, streams) in [(0, false), (7, true)] {
            let list = le32(&lists, 8 + 4 * group) as usize;
            if list < 0x28 || list > lists.len() - 4 {
                continue;
            }
            let count = (le32(&lists, list) as usize).min((lists.len() - 4 - list) / 4);
            let called = le32(&names, 8 + 4 * group) as usize;
            for k in 0..count {
                let at = le32(&lists, list + 4 + 4 * k) as usize;
                if at < 0x28 || at > lists.len() - 8 {
                    continue; // an empty place
                }
                let stream = streams.then(|| {
                    let file = 12 + 16 * (le32(&lists, at) & 0xFF_FFFF) as usize;
                    (le32(&files, file) as u64, le32(&files, file + 4) as u64)
                });
                let name = if called >= 0x28 && k < le32(&names, called) as usize {
                    le32(&names, called + 4 + 4 * k) as usize
                } else {
                    0
                };
                if all.len() < MOST {
                    all.push(Song { name, stream });
                }
            }
        }
        if all.is_empty() {
            return Err(Error::Bad("SDAT"));
        }
        Ok(Some(Songs { all, names }))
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
