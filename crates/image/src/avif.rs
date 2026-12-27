// SPDX-License-Identifier: MIT
//! HEIF item references are IDs, never file offsets. Only a primary AV1 item
//! or one layer of grid tiles can reach the decoder.
use super::modern::Tile;
use super::*;

#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let (s, t) = self.0.split_at_checked(n).ok_or(BAD)?;
        self.0 = t;
        Ok(s)
    }
    fn n(&mut self, n: usize) -> Res<u32> {
        if n > 8 {
            return Err(BAD);
        }
        let mut v = 0u64;
        for b in self.take(n)? {
            v = v * 256 + *b as u64;
        }
        v.try_into().map_err(|_| Error::TooBig)
    }
    fn next(&mut self) -> Res<(&'a [u8], Self)> {
        let n = self.n(4)?;
        let tag = self.take(4)?;
        let len = match n {
            0 => self.0.len(),
            1 => self.n(8)?.checked_sub(16).ok_or(BAD)? as usize,
            n => n.checked_sub(8).ok_or(BAD)? as usize,
        };
        Ok((tag, Self(self.take(len)?)))
    }
    fn find(mut self, tag: &[u8]) -> Res<Self> {
        while !self.0.is_empty() {
            let (t, b) = self.next()?;
            if t == tag {
                return Ok(b);
            }
        }
        Err(BAD)
    }
}
#[derive(Default, Clone, Copy)]
struct Item<'a> {
    id: u32,
    at: u64,
    len: usize,
    w: u32,
    h: u32,
    codec: bool,
    alpha: bool,
    turn: u8,
    clap: Option<Bytes<'a>>,
    colr: Option<Bytes<'a>>,
    icc: Option<&'a [u8]>,
    depth: u8,
}
fn item<'a>(items: &[Item<'a>], id: u32) -> Res<Item<'a>> {
    items.iter().find(|p| p.id == id).copied().ok_or(BAD)
}
fn props<'a>(it: &mut Item<'a>, tag: &[u8], mut p: Bytes<'a>) -> Res<()> {
    match tag {
        b"ispe" => {
            p.take(4)?;
            it.w = p.n(4)?;
            it.h = p.n(4)?;
        }
        b"av1C" => {
            if p.n(1)? != 129 {
                return Err(BAD);
            }
            p.take(1)?;
            let bits = p.n(1)?;
            it.depth = if bits & 64 == 0 {
                8
            } else if bits & 32 == 0 {
                10
            } else {
                12
            };
            it.codec = true;
        }
        b"pixi" => {
            p.take(4)?;
            let n = p.n(1)? as usize;
            if !(1..=4).contains(&n) || p.take(n)?.iter().any(|v| !matches!(v, 8 | 10 | 12)) {
                return Err(BAD);
            }
        }
        b"auxC" => {
            p.take(4)?;
            it.alpha = p.0.starts_with(b"urn:mpeg:mpegB:cicp:systems:auxiliary:alpha\0");
        }
        b"clap" => it.clap = Some(p),
        b"irot" => {
            for _ in 0..(p.n(1)? & 3) {
                it.turn = [0, 8, 5, 6, 7, 4, 1, 2, 3][it.turn as usize];
            }
        }
        b"imir" => {
            it.turn = if p.n(1)? & 1 == 1 { [0, 2, 1, 4, 3, 6, 5, 8, 7] } else { [0, 4, 3, 2, 1, 8, 7, 6, 5] }
                [it.turn as usize];
        }
        b"colr" => match p.take(4)? {
            b"nclx" => it.colr = Some(p),
            b"prof" | b"rICC" => it.icc = Some(p.0),
            _ => {}
        },
        _ => {}
    }
    Ok(())
}
fn crop(side: u32, num: u32, den: u32, offset: u32, unit: u32) -> Res<(u32, u32)> {
    if den == 0 || unit == 0 || !num.is_multiple_of(den) || num / den > side {
        return Err(BAD);
    }
    let n = num / den;
    let start = (side as i64 - n as i64) * unit as i64 + 2 * offset as i32 as i64;
    if n == 0
        || n > side
        || start < 0
        || start % (2 * unit as i64) != 0
        || start / (2 * unit as i64) > (side - n) as i64
    {
        return Err(BAD);
    }
    Ok(((start / (2 * unit as i64)) as u32, n))
}
pub(super) struct Header {
    pub w: u32,
    pub h: u32,
    pub turn: u8,
    pub tiles: Vec<Tile>,
    pub x: u32,
    pub y: u32,
    pub mc: u32,
    pub range: u32,
    pub prim: u32,
    pub trc: u32,
    pub icc: Vec<u8>,
}
fn valid(w: u32, h: u32) -> Res<()> {
    if w == 0 || h == 0 || w.max(h) > 32768 || w * h > 100_000_000 {
        return Err(Error::TooBig);
    }
    Ok(())
}
pub(super) fn read<S: Source>(i: &mut Input<S>) -> Res<Header> {
    i.seek(0)?;
    let mut brand = false;
    let mut meta = Vec::new();
    let mut base = 0;
    for _ in 0..128 {
        let start = i.at();
        let n = i.word()?;
        let tag = i.word()?;
        let end = match n {
            0 => i.src.len(),
            1 => start.checked_add((i.word()? as u64) << 32 | i.word()? as u64).ok_or(BAD)?,
            _ => start.checked_add(n as u64).ok_or(BAD)?,
        };
        if end < i.at() || end > i.src.len() {
            return Err(BAD);
        }
        if tag == 0x66747970 {
            for j in 0..((end - i.at()) / 4).min(64) {
                let name = i.word()?;
                brand |= j != 1 && matches!(name, 0x61766966 | 0x61766973);
            }
            if !brand {
                return Err(BAD);
            }
        } else if brand && tag == 0x6d657461 {
            base = i.at() + 4;
            let n = end.checked_sub(base).filter(|&n| n <= 131072).ok_or(Error::TooBig)? as usize;
            meta = Budget(131072).array(n, 0)?;
            i.src.read_full(base, &mut meta)?;
            break;
        }
        i.seek(end)?
    }
    let m = Bytes(&meta);
    let mut pitm = m.find(b"pitm")?;
    let width = if pitm.n(4)? >> 24 == 0 { 2 } else { 4 };
    let main = pitm.n(width)?;
    let mut loc = m.find(b"iloc")?;
    let v = loc.n(4)? >> 24;
    if v > 2 {
        return Err(BAD);
    }
    let packed = loc.n(2)? as usize;
    let id_size = if v < 2 { 2 } else { 4 };
    let count = loc.n(id_size)? as usize;
    if count > 256 {
        return Err(Error::TooBig);
    }
    let mut items = Budget(65536).array(count, Item::default())?;
    for it in &mut items {
        it.turn = 1;
        it.id = loc.n(id_size)?;
        let how = if v == 0 { 0 } else { loc.n(2)? };
        if loc.n(2)? != 0 {
            return Err(BAD);
        }
        let off = loc.n(packed >> 4 & 15)? as u64;
        if loc.n(2)? != 1 {
            return Err(Error::Unsupported("AVIF extents"));
        }
        if v > 0 {
            loc.n(packed & 15)?;
        }
        it.at = off + loc.n(packed >> 12)? as u64;
        it.len = loc.n(packed >> 8 & 15)? as usize;
        if how == 1 {
            let idat = m.find(b"idat")?;
            if it.at + it.len as u64 > idat.0.len() as u64 {
                return Err(BAD);
            }
            it.at += base + (idat.0.as_ptr() as usize - meta.as_ptr() as usize) as u64;
        } else if how != 0 {
            return Err(BAD);
        }
        if it.at + it.len as u64 > i.src.len() {
            return Err(BAD);
        }
    }
    let pr = m.find(b"iprp")?;
    let mut co = pr.find(b"ipco")?;
    let mut props_list = Vec::new();
    props_list.try_reserve_exact(256).map_err(|_| Error::NoMemory)?;
    while !co.0.is_empty() {
        if props_list.len() == 256 {
            return Err(Error::TooBig);
        }
        props_list.push(co.next()?);
    }
    let mut ma = pr.find(b"ipma")?;
    let flags = ma.n(4)?;
    let n = ma.n(4)?;
    if n > 256 {
        return Err(Error::TooBig);
    }
    for _ in 0..n {
        let id = ma.n(if flags >> 24 == 0 { 2 } else { 4 })?;
        let it = items.iter_mut().find(|p| p.id == id).ok_or(BAD)?;
        for _ in 0..ma.n(1)? {
            let index = if flags & 1 != 0 { ma.n(2)? & 32767 } else { ma.n(1)? & 127 };
            if index > 0 {
                let &(tag, p) = props_list.get(index as usize - 1).ok_or(BAD)?;
                props(it, tag, p)?;
            }
        }
    }
    let main = item(&items, main)?;
    valid(main.w, main.h)?;
    let mut out = Header {
        w: main.w,
        h: main.h,
        turn: main.turn,
        tiles: Vec::new(),
        x: 0,
        y: 0,
        mc: 256,
        range: 2,
        prim: 1,
        trc: 13,
        icc: Vec::new(),
    };
    if let Some(mut p) = main.colr {
        out.prim = p.n(2)?;
        out.trc = p.n(2)?;
        out.mc = p.n(2)?;
        out.range = p.n(1)? >> 7;
    }
    if let Some(p) = main.icc {
        out.icc.try_reserve_exact(p.len()).map_err(|_| Error::NoMemory)?;
        out.icc.extend_from_slice(p);
    }
    if let Some(mut p) = main.clap {
        let mut a = [0; 8];
        for v in &mut a {
            *v = p.n(4)?;
        }
        (out.x, out.w) = crop(main.w, a[0], a[1], a[4], a[5])?;
        (out.y, out.h) = crop(main.h, a[2], a[3], a[6], a[7])?;
    }
    let mut alpha = None;
    let mut refs = m.find(b"iref").unwrap_or(Bytes(&[]));
    let size = if refs.0.is_empty() || refs.n(4)? >> 24 == 0 { 2 } else { 4 };
    let mut links = refs;
    while !links.0.is_empty() {
        let (tag, mut link) = links.next()?;
        if tag == b"auxl" {
            let a = item(&items, link.n(size)?)?;
            if link.n(2)? == 1 && link.n(size)? == main.id && a.alpha {
                alpha = Some(a)
            }
        }
    }
    out.tiles.try_reserve_exact(256).map_err(|_| Error::NoMemory)?;
    for (is_alpha, layer) in [(false, Some(main)), (true, alpha)] {
        let Some(layer) = layer else { continue };
        if (layer.w, layer.h) != (main.w, main.h) {
            return Err(BAD);
        }
        let (nx, ny, mut ids) = if layer.codec {
            (1, 1, Bytes(&[]))
        } else {
            let mut grid = [0u8; 12];
            if !matches!(layer.len, 8 | 12) {
                return Err(BAD);
            }
            i.src.read_full(layer.at, &mut grid[..layer.len])?;
            let mut g = Bytes(&grid[..layer.len]);
            let z = if g.n(2)? == 1 { 4 } else { 2 };
            let (nx, ny) = (g.n(1)? + 1, g.n(1)? + 1);
            if nx * ny > 256 || g.n(z)? != main.w || g.n(z)? != main.h {
                return Err(BAD);
            }
            let mut links = refs;
            loop {
                let (tag, mut link) = links.next()?;
                if tag == b"dimg" && link.n(size)? == layer.id {
                    if link.n(2)? != nx * ny {
                        return Err(BAD);
                    }
                    break (nx, ny, link);
                }
            }
        };
        let mut dims = None;
        for j in 0..nx * ny {
            let t = if layer.codec { layer } else { item(&items, ids.n(size)?)? };
            valid(t.w, t.h)?;
            if !cfg!(feature = "avif-high") && t.depth > 8 {
                return Err(Error::Unsupported("AVIF >8 bpc"));
            }
            if !t.codec
                || t.len == 0
                || out.tiles.len() == 256
                || *dims.get_or_insert((t.w, t.h)) != (t.w, t.h)
                || t.w * nx < main.w
                || t.h * ny < main.h
                || t.w * (nx - 1) >= main.w
                || t.h * (ny - 1) >= main.h
            {
                return Err(BAD);
            }
            out.tiles.push(Tile {
                at: t.at,
                len: t.len,
                w: t.w,
                h: t.h,
                x: j % nx * t.w,
                y: j / nx * t.h,
                alpha: is_alpha,
            });
        }
    }
    Ok(out)
}

// avifenc writes one track with one chunk for a run of independent pictures.
// Other layouts, tracks needing references and auxiliary tracks stay still.
pub(super) fn sample(data: &[u8], index: u32) -> Res<(&[u8], u32, u32)> {
    let moov = Bytes(data).find(b"moov")?;
    let mut scan = moov;
    let mut tracks = 0;
    while !scan.0.is_empty() {
        if scan.next()?.0 == b"trak" {
            tracks += 1;
        }
    }
    if tracks != 1 {
        return Err(BAD);
    }
    let media = moov.find(b"trak")?.find(b"mdia")?;
    let mut mdhd = media.find(b"mdhd")?;
    let skip = if mdhd.n(1)? == 1 { 19 } else { 11 };
    mdhd.take(skip)?;
    let rate = mdhd.n(4)? as u64;
    let st = media.find(b"minf")?.find(b"stbl")?;
    let mut desc = st.find(b"stsd")?;
    desc.take(8)?;
    if desc.next()?.0 != b"av01" || rate == 0 {
        return Err(BAD);
    }
    let mut size = st.find(b"stsz")?;
    size.take(4)?;
    let fixed = size.n(4)?;
    let count = size.n(4)?;
    if !(2..=4096).contains(&count) || index >= count {
        return Err(BAD);
    }
    if let Ok(mut keys) = st.find(b"stss") {
        keys.take(4)?;
        if keys.n(4)? != count {
            return Err(BAD);
        }
        for n in 1..=count {
            if keys.n(4)? != n {
                return Err(BAD);
            }
        }
    }
    let mut chunk = st.find(b"stsc")?;
    chunk.take(4)?;
    if chunk.n(4)? != 1 || chunk.n(4)? != 1 || chunk.n(4)? != count || chunk.n(4)? != 1 {
        return Err(BAD);
    }
    let mut addr = st.find(b"stco")?;
    addr.take(4)?;
    if addr.n(4)? != 1 {
        return Err(BAD);
    }
    let mut input = Bytes(data);
    input.take(addr.n(4)? as usize)?;
    let mut frame = &[][..];
    for _ in 0..=index {
        let n = if fixed == 0 { size.n(4)? } else { fixed };
        frame = input.take(n as usize)?;
    }
    let mut times = st.find(b"stts")?;
    times.take(4)?;
    let mut at = index;
    for _ in 0..times.n(4)?.min(count) {
        let n = times.n(4)?;
        let ticks = times.n(4)? as u64;
        if at < n {
            return Ok((
                frame,
                (ticks * 1000 / rate).clamp(1, u32::MAX as u64) as u32,
                if index + 1 == count { u32::MAX } else { index + 1 },
            ));
        }
        at -= n;
    }
    Err(BAD)
}
