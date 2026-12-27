// SPDX-License-Identifier: MIT
//! FTB1 in ft_base slots. 80 bytes LE: last and eight (chapter,offset)
//! u32 pairs, count, orientation, paper, large, wide, dual, rotation, reserved.
use super::*;
use ft_base::{crc32, slots::Slots, Files, Rd, Wr};
#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub last: Place,
    pub marks: Vec<Place>,
    pub turn: u8,
    pub paper: u8,
    pub large: bool,
    pub wide: bool,
    pub dual: bool,
    pub rotation: u8,
}
fn unpack(data: &[u8]) -> Res<State> {
    if data.len() != 80
        || data[72] > 8
        // the DSi edition has two times after which a page turns, this one six
        || data[73] > 6
        || data[74] > 2
        || data[75..78].iter().any(|b| *b > 1)
        || data[78] > 3
    {
        return Err(BAD);
    }
    let mut r = Rd::new(data);
    let mut loc = || -> Res<Place> { Ok(Place { chapter: r.u32le()?, offset: r.u32le()? }) };
    let last = loc()?;
    let mut marks = Vec::new();
    for _ in 0..data[72] {
        push(&mut marks, loc()?, 8)?
    }
    Ok(State {
        last,
        marks,
        turn: data[73],
        paper: data[74],
        large: data[75] != 0,
        wide: data[76] != 0,
        dual: data[77] != 0,
        rotation: data[78],
    })
}
fn slots(key: u64) -> Slots {
    Slots::new(&alloc::format!("/3ds/Fliptune/book-{key:016x}"), u32::from_le_bytes(*b"FTB1"), 80)
}
impl State {
    pub fn load(files: &dyn Files, key: u64) -> Res<Self> {
        unpack(&slots(key).load(files)?)
    }
    /// What can still be read while one of the two files gives no answer. It may be the older state: good enough to open the book
    /// with, never to be written over the other one.
    pub fn glimpse(files: &dyn Files, key: u64) -> Option<Self> {
        let mut s = slots(key);
        (0..=ft_base::slots::DOUBTS).find_map(|_| s.load(files).ok()).and_then(|d| unpack(&d).ok())
    }
    pub fn save(&self, files: &dyn Files, key: u64) -> Res<()> {
        if self.marks.len() > 8 {
            return Err(Error::Full);
        }
        let mut w = Wr::new();
        reserve(&mut w.data, 80)?;
        for v in core::iter::once(&self.last).chain(&self.marks) {
            w.u32(v.chapter).u32(v.offset);
        }
        w.data.resize(72, 0);
        w.bytes(&[
            self.marks.len() as u8,
            self.turn,
            self.paper,
            self.large as u8,
            self.wide as u8,
            self.dual as u8,
            self.rotation,
            0,
        ]);
        unpack(&w.data)?;
        let mut slots = slots(key);
        // none yet, or a damaged one, is as good as none
        if let Err(e @ (Error::Io(_) | Error::NoMemory)) = slots.load(files) {
            return Err(e);
        }
        slots.save(files, &w.data)
    }
    /// Match the original path bytes and the two 192-byte file samples.
    pub fn import_dsi(files: &dyn Files, path: &str, src: &mut dyn Source) -> Res<Self> {
        let size = u32::try_from(src.len()).map_err(|_| Error::TooBig)?;
        if size == 0 {
            return Err(Error::Missing);
        }
        let mut buf = [0; 192];
        let n = 192.min(size as usize);
        src.read_full(0, &mut buf[..n])?;
        let mut sum = crc32(0, &buf[..n]);
        if size > 192 {
            src.read_full((size - 192) as u64, &mut buf)?;
            sum = crc32(sum, &buf)
        }
        for name in ["/_dsimusic/reading.dat", "/_dsimusic/reading.dat.tmp", "/_dsimusic/reading.dat.bak"] {
            let Ok(d) = files.read(name, 4444) else { continue };
            if d.len() != 4444 || !d.starts_with(b"#DSM1 00001144 ") || d[23] != 10 {
                continue;
            }
            let crc = core::str::from_utf8(&d[15..23]).ok().and_then(|s| u32::from_str_radix(s, 16).ok());
            if crc != Some(crc32(0, &d[24..])) || d[24..28] != 1u32.to_le_bytes() {
                continue;
            }
            for item in d[28..].as_chunks::<92>().0 {
                let mut r = Rd::new(item);
                if r.u32le()? == crc32(0, path.as_bytes()) && r.u32le()? == sum && r.u32le()? == size {
                    return unpack(&item[12..]);
                }
            }
            break;
        }
        Err(Error::Missing)
    }
}
#[test]
fn save() {
    let f = ft_base::Mem::new();
    f.make_dir("/3ds").unwrap();
    f.make_dir("/3ds/Fliptune").unwrap();
    let s = State { marks: vec![Place { chapter: 3, offset: 8 }; 8], ..Default::default() };
    s.save(&f, 7).unwrap();
    assert_eq!(State::load(&f, 7).unwrap(), s);
    let mut data = vec![0; 4420];
    data[0] = 1;
    data[4..8].copy_from_slice(&crc32(0, b"x").to_le_bytes());
    data[8..12].copy_from_slice(&crc32(0, b"test").to_le_bytes());
    data[12] = 4;
    data[16] = 2;
    let mut d = format!("#DSM1 00001144 {:08X}\n", crc32(0, &data)).into_bytes();
    d.extend(data);
    f.put("/_dsimusic/reading.dat", d);
    assert_eq!(State::import_dsi(&f, "x", &mut &b"test"[..]).unwrap().last.chapter, 2);
}
