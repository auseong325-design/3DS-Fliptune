// SPDX-License-Identifier: MIT
//! Values in CRI's UTF tables can be shared by all the rows or present in each one.
use super::*;
struct Column {
    first: u64,
    stride: u64,
    n: u64,
    strings: u64,
    data: u64,
    end: u64,
    ty: u8,
}
impl Column {
    fn find(h: &mut Head, range: (u64, u64), key: &[u8]) -> Res<Self> {
        h.big = true;
        let (at, len) = range;
        if len < 32 || at + len > h.w.len() || h.id(at)? != *b"@UTF" {
            return Err(BAD);
        }
        let base = at + 8;
        let end = base + h.off(at + 4)?;
        let rows = base + h.off(at + 8)?;
        let strings = base + h.off(at + 12)?;
        let data = base + h.off(at + 16)?;
        let cols = h.h(at + 24)?;
        let stride = h.h(at + 26)? as u64;
        let n = h.count(at + 28)?;
        if cols > 512 || rows + n * stride > strings || strings > data || data > end || end > at + len {
            return Err(BAD);
        }
        let (mut p, mut cell) = (at + 32, 0);
        for _ in 0..cols {
            let flags = h.b(p)?;
            let name = strings + h.off(p + 1)?;
            p += 5;
            let ty = flags & 15;
            let width = *[1u64, 1, 2, 2, 4, 4, 8, 8, 4, 8, 4, 8].get(ty as usize).ok_or(BAD)?;
            let first = match flags >> 4 {
                3 if p + width <= rows => p,
                5 if cell + width <= stride => rows + cell,
                1 => continue,
                _ => return Err(BAD),
            };
            if name + (key.len() as u64) < data
                && h.w.get(name, key.len())? == key
                && h.b(name + key.len() as u64)? == 0
            {
                return Ok(Self { first, stride: if flags >> 4 == 3 { 0 } else { stride }, n, strings, data, end, ty });
            }
            if flags >> 4 == 3 {
                p += width
            } else {
                cell += width
            }
            if p > rows || cell > stride {
                return Err(BAD);
            }
        }
        Err(Error::Missing)
    }
    fn at(&self, i: u64) -> Res<u64> {
        if i >= self.n {
            return Err(BAD);
        }
        Ok(self.first + self.stride * i)
    }
    fn num(&self, h: &mut Head, i: u64) -> Res<u64> {
        let p = self.at(i)?;
        match self.ty {
            0 | 1 => Ok(h.b(p)? as u64),
            2 | 3 => Ok(h.h(p)? as u64),
            4 | 5 | 10 => h.off(p),
            _ => Err(BAD),
        }
    }
    fn blob(&self, h: &mut Head, i: u64) -> Res<(u64, u64)> {
        let p = self.at(i)?;
        let at = self.data + h.off(p)?;
        let len = h.off(p + 4)?;
        if self.ty != 11 || at + len > self.end {
            return Err(BAD);
        }
        Ok((at, len))
    }
    fn title(&self, h: &mut Head, i: u64) -> Res<String> {
        let p = self.strings + self.num(h, i)?;
        if self.ty != 10 || p >= self.data {
            return Err(BAD);
        }
        h.label(p, self.data - p)
    }
}
fn table(h: &mut Head, key: &[u8]) -> Res<(u64, u64)> {
    Column::find(h, (0, h.w.len()), key)?.blob(h, 0)
}
fn names(h: &mut Head, l: &mut List, mut ids: Vec<(u32, usize)>, external: bool) -> Res<()> {
    let waves = table(h, b"WaveformTable")?;
    let names = table(h, b"CueNameTable")?;
    let cues = table(h, b"CueTable")?;
    let wave = Column::find(h, waves, if external { b"StreamAwbId" } else { b"MemoryAwbId" })
        .or_else(|_| Column::find(h, waves, b"Id"))?;
    let cue = Column::find(h, names, b"CueIndex")?;
    let label = Column::find(h, names, b"CueName")?;
    let ty = Column::find(h, cues, b"ReferenceType")?;
    let link = Column::find(h, cues, b"ReferenceIndex")?;
    let synth = table(h, b"SynthTable").and_then(|t| Column::find(h, t, b"ReferenceItems")).ok();
    ids.sort_unstable();
    let mut budget = LIMIT * 4;
    for i in 0..cue.n {
        let j = cue.num(h, i)?;
        if j >= ty.n {
            continue;
        }
        let k = link.num(h, j)?;
        let (at, n) = match ty.num(h, j)? {
            1 => (0, 1),
            2 => {
                let Some(s) = &synth else { continue };
                if k >= s.n {
                    continue;
                }
                let (p, len) = s.blob(h, k)?;
                (p, len / 4)
            }
            _ => continue,
        };
        budget = budget.checked_sub(n).ok_or(Error::TooBig)?;
        for a in 0..n {
            let row = if at == 0 {
                k
            } else {
                if h.h(at + a * 4)? != 1 {
                    continue;
                }
                h.h(at + a * 4 + 2)? as u64
            };
            if row >= wave.n {
                continue;
            }
            let id = wave.num(h, row)? as u32;
            if id == 0xffff {
                continue;
            }
            if let Ok(slot) = ids.binary_search_by_key(&id, |v| v.0) {
                let title = &mut l.info.pieces[ids[slot].1].title;
                if title.is_empty() {
                    *title = label.title(h, i)?
                }
            }
        }
    }
    Ok(())
}
fn ids(h: &mut Head, p: u64, n: usize) -> Res<Vec<(u32, usize)>> {
    h.big = false;
    let width = h.h(p + 6)?;
    let mut ids = Vec::new();
    ids.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
    for i in 0..n {
        let q = p + 16 + i as u64 * width as u64;
        ids.push((if width == 2 { h.h(q)? } else { h.d(q)? }, i))
    }
    Ok(ids)
}
pub(super) fn read(h: &mut Head, l: &mut List, name: &str, beside: Option<&dyn Beside>) -> Res<()> {
    if name.to_ascii_lowercase().ends_with(".aax") {
        let c = Column::find(h, (0, h.w.len()), b"data")?;
        if !(1..=2).contains(&c.n) {
            return Err(BAD);
        }
        for i in 0..c.n {
            let (at, len) = c.blob(h, i)?;
            l.add(h, Item { at, len, ..Default::default() }, String::new())?
        }
        return Ok(());
    }
    let (at, len) = match table(h, b"AwbFile") {
        Ok(r) => r,
        Err(Error::Missing) => (0, 0),
        Err(e) => return Err(e),
    };
    if len != 0 {
        h.big = false;
        if h.id(at)? != *b"AFS2" {
            return Err(BAD);
        }
        awb(h, l, at, at + len)?;
        if l.want == 0 {
            let map = ids(h, at, l.count)?;
            let _ = names(h, l, map, false);
        }
    } else {
        let mut s = adjacent(name, "awb", beside)?;
        let end = s.len();
        let mut sub = Head { w: Window::new(&mut s, 16384), big: false };
        if sub.id(0)? != *b"AFS2" {
            return Err(BAD);
        }
        awb(&mut sub, l, 0, end)?;
        if l.want == 0 {
            let map = ids(&mut sub, 0, l.count)?;
            let _ = names(h, l, map, true);
        }
        l.other = Some(s)
    }
    Ok(())
}
