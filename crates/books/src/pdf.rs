// SPDX-License-Identifier: MIT
//! PDF page tree and object index. Fall back to physical object order on torn indexes.
use super::*;
mod filters;
mod inline;
mod mono;
mod page;
mod paint;
mod raster;
mod text;
const LIMIT: usize = 256 * 1024;
const PACKED: u32 = 1 << 31;
fn find(b: &[u8], s: &[u8]) -> Option<usize> {
    b.windows(s.len()).position(|w| w == s)
}
fn skip(mut b: &[u8]) -> &[u8] {
    while b.first().is_some_and(|x| x.is_ascii_whitespace() || *x == 0) {
        b = &b[1..]
    }
    b
}
fn delim(c: u8) -> bool {
    c.is_ascii_whitespace() || b"()<>[]{}/%\0".contains(&c)
}
fn atom(s: &[u8]) -> &[u8] {
    let start = usize::from(!s.is_empty());
    let n = s[start..].iter().position(|x| delim(*x)).unwrap_or(s.len() - start);
    &s[..n + start]
}
fn key<'a>(d: &'a [u8], k: &[u8]) -> Option<&'a [u8]> {
    let mut b = d;
    while let Some(n) = b.iter().position(|c| *c == b'/') {
        b = &b[n + 1..];
        if b.starts_with(k) && b.get(k.len()).is_none_or(|&x| delim(x)) {
            return Some(skip(&b[k.len()..]));
        }
    }
    None
}
// A nested font resource may have its own /Type before the page's /Type.
fn object_type(s: &[u8]) -> &[u8] {
    entry(s, b"/Type")
}
fn entry<'a>(mut s: &'a [u8], name: &[u8]) -> &'a [u8] {
    let mut depth = 0usize;
    loop {
        s = skip(s);
        if s.starts_with(b"<<") {
            depth += 1;
            s = &s[2..];
            continue;
        }
        if s.starts_with(b">>") {
            depth = depth.saturating_sub(1);
            s = &s[2..];
            continue;
        }
        if s.starts_with(b"(") || s.starts_with(b"<") {
            if text::literal(&mut s).is_err() {
                break;
            }
            continue;
        }
        if s.starts_with(b"%") {
            s = &s[s.iter().position(|v| matches!(v, 10 | 13)).unwrap_or(s.len())..];
            continue;
        }
        let Some(t) = next(&mut s) else { break };
        if depth == 1 && t == name {
            return atom(skip(s));
        }
    }
    &[]
}
fn int(s: &[u8]) -> Option<usize> {
    core::str::from_utf8(atom(skip(s))).ok()?.parse().ok()
}
fn num(d: &[u8], k: &[u8]) -> Option<usize> {
    int(key(d, k)?)
}
fn val<'a>(d: &'a [u8], k: &[u8]) -> &'a [u8] {
    key(d, k).map_or(&[], atom)
}
fn next<'a>(s: &mut &'a [u8]) -> Option<&'a [u8]> {
    let t = skip(s);
    if t.is_empty() {
        return None;
    }
    let w = atom(t);
    *s = &t[w.len()..];
    Some(w)
}
fn refs(s: &[u8]) -> impl Iterator<Item = usize> + '_ {
    let mut s = if s.starts_with(b"[") {
        s[1..].split(|x| *x == b']').next().unwrap_or_default()
    } else {
        &s[..s.len().min(40)]
    };
    let mut left = if skip(s).first().is_some_and(u8::is_ascii_digit) { 4096 } else { 0 };
    core::iter::from_fn(move || {
        if left == 0 {
            return None;
        }
        left -= 1;
        let id = int(next(&mut s)?)?;
        int(next(&mut s)?)?;
        if next(&mut s)? != b"R" {
            return None;
        }
        Some(id)
    })
}
fn nums(d: &[u8], k: &[u8]) -> Res<Vec<usize>> {
    let mut v = Vec::new();
    if let Some(mut s) = key(d, k).and_then(|s| s.strip_prefix(b"[")) {
        while let Some(t) = next(&mut s) {
            if t == b"]" {
                break;
            }
            push(&mut v, int(t).ok_or(BAD)?, 65536)?
        }
    }
    Ok(v)
}
fn hex(s: &[u8]) -> Res<Vec<u8>> {
    let mut v = Vec::new();
    let mut half = None;
    for &c in s {
        if c == b'>' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        let k = (c as char).to_digit(16).ok_or(BAD)? as u8;
        if let Some(h) = half.take() {
            push(&mut v, h * 16 + k, LIMIT)?
        } else {
            half = Some(k)
        }
    }
    if let Some(h) = half {
        push(&mut v, h * 16, LIMIT)?
    }
    Ok(v)
}
struct Obj {
    d: Vec<u8>,
    at: u64,
}
async fn read(input: &mut Input<'_>, at: u64, max: usize) -> Res<Vec<u8>> {
    input.get(at, (input.src.len().saturating_sub(at) as usize).min(max)).await
}
async fn object(input: &mut Input<'_>, off: u64) -> Res<Obj> {
    let mut b = read(input, off, 4096).await?;
    if !b.windows(6).any(|v| matches!(v, b"stream" | b"endobj")) {
        b = read(input, off, 65536).await?
    }
    let end = find(&b, b"endobj").unwrap_or(b.len());
    let mut at = 0;
    if let Some(i) = find(&b[..end], b"stream") {
        let mut start = i + 6;
        if b.get(start) == Some(&13) {
            start += 1
        }
        if b.get(start) == Some(&10) {
            start += 1
        }
        at = off + start as u64;
        b.truncate(i)
    } else {
        b.truncate(end)
    }
    Ok(Obj { d: b, at })
}
async fn stream(input: &mut Input<'_>, o: &Obj) -> Res<Vec<u8>> {
    if o.at == 0 {
        return Err(BAD);
    }
    let len = num(&o.d, b"Length").filter(|_| key(&o.d, b"Length").and_then(|s| refs(s).next()).is_none());
    let mut b = if let Some(n) = len {
        if n > LIMIT {
            return Err(Error::TooBig);
        }
        input.get(o.at, n).await?
    } else {
        read(input, o.at, LIMIT).await?
    };
    if len.is_none() {
        let n = find(&b, b"endstream").ok_or(BAD)?;
        b.truncate(n);
        while matches!(b.last(), Some(b'\n' | b'\r')) {
            b.pop();
        }
    }
    filters::filters(&o.d, b)
}
pub(super) struct Pdf {
    loc: Vec<u32>,
    pub pages: Vec<usize>,
    catalog: usize,
}
impl Pdf {
    fn put(&mut self, id: usize, off: u32, replace: bool) -> Res<()> {
        if id >= 32768 {
            return Err(Error::TooBig);
        }
        if replace || self.loc[id] == 0 {
            self.loc[id] = off
        }
        Ok(())
    }
    async fn get(&self, input: &mut Input<'_>, id: usize) -> Res<Obj> {
        let off = *self.loc.get(id).ok_or(BAD)?;
        if off == 0 {
            return Err(Error::Missing);
        }
        if off & PACKED == 0 {
            return object(input, off as u64).await;
        }
        let parent = *self.loc.get(((off >> 16) & 32767) as usize).ok_or(BAD)?;
        if parent == 0 || parent & PACKED != 0 {
            return Err(BAD);
        }
        let o = object(input, parent as u64).await?;
        let b = stream(input, &o).await?;
        let first = num(&o.d, b"First").ok_or(BAD)?;
        let mut idx = b.get(..first).ok_or(BAD)?;
        let k = (off & 65535) as usize;
        for _ in 0..k {
            next(&mut idx).ok_or(BAD)?;
            next(&mut idx).ok_or(BAD)?;
        }
        if int(next(&mut idx).ok_or(BAD)?) != Some(id) {
            return Err(BAD);
        }
        let start = int(next(&mut idx).ok_or(BAD)?).ok_or(BAD)?;
        let end = next(&mut idx).and_then(|_| int(next(&mut idx)?)).unwrap_or(b.len() - first);
        let part = b[first..].get(start..end).ok_or(BAD)?;
        let mut d = Vec::new();
        reserve(&mut d, part.len())?;
        d.extend_from_slice(part);
        Ok(Obj { d, at: 0 })
    }
    fn trailer(&mut self, d: &[u8]) -> Res<()> {
        if key(d, b"Encrypt").is_some() {
            return Err(Error::Unsupported("password"));
        }
        if self.catalog == 0 {
            self.catalog = num(d, b"Root").unwrap_or(0)
        }
        Ok(())
    }
    async fn xref(&mut self, input: &mut Input<'_>, start: usize) -> Res<()> {
        let mut todo = Vec::new();
        push(&mut todo, start, 64)?;
        let mut seen = Vec::new();
        while let Some(off) = todo.pop() {
            if seen.contains(&off) {
                continue;
            }
            push(&mut seen, off, 64)?;
            let h = read(input, off as u64, 8).await?;
            let d = if h.starts_with(b"xref") {
                let b = read(input, off as u64, 768 * 1024).await?;
                let mut s = b.get(4..).ok_or(BAD)?;
                loop {
                    let t = next(&mut s).ok_or(BAD)?;
                    if t == b"trailer" {
                        break;
                    }
                    let start = int(t).ok_or(BAD)?;
                    let n = int(next(&mut s).ok_or(BAD)?).ok_or(BAD)?;
                    if start.saturating_add(n) > 32768 {
                        return Err(BAD);
                    }
                    for id in start..start + n {
                        let offset = int(next(&mut s).ok_or(BAD)?).ok_or(BAD)?;
                        next(&mut s).ok_or(BAD)?;
                        if next(&mut s) == Some(b"n") {
                            self.put(id, offset as u32, false)?
                        }
                    }
                }
                let n = find(s, b"startxref").unwrap_or(s.len()).min(4096);
                let mut d = Vec::new();
                reserve(&mut d, n)?;
                d.extend_from_slice(&s[..n]);
                d
            } else {
                let o = object(input, off as u64).await?;
                if object_type(&o.d) != b"/XRef" {
                    return Err(BAD);
                }
                let widths = nums(&o.d, b"W")?;
                if widths.len() != 3 || widths.iter().any(|n| *n > 4) {
                    return Err(BAD);
                }
                let mut idx = nums(&o.d, b"Index")?;
                if idx.is_empty() {
                    push(&mut idx, 0, 2)?;
                    push(&mut idx, num(&o.d, b"Size").ok_or(BAD)?, 2)?;
                }
                let data = stream(input, &o).await?;
                let mut it = data.iter();
                for &[start, count] in idx.as_chunks::<2>().0 {
                    if start.saturating_add(count) > 32768 {
                        return Err(BAD);
                    }
                    for id in start..start + count {
                        let mut v = [0u32; 3];
                        for j in 0..3 {
                            for _ in 0..widths[j] {
                                v[j] = (v[j] << 8) | *it.next().ok_or(BAD)? as u32
                            }
                        }
                        match if widths[0] == 0 { 1 } else { v[0] } {
                            1 => self.put(id, v[1], false)?,
                            2 if v[1] < 32768 && v[2] < 65536 => self.put(id, PACKED | (v[1] << 16) | v[2], false)?,
                            _ => (),
                        }
                    }
                }
                o.d
            };
            self.trailer(&d)?;
            for k in [b"Prev".as_slice(), b"XRefStm"] {
                if let Some(v) = num(&d, k) {
                    push(&mut todo, v, 64)?
                }
            }
        }
        Ok(())
    }
    async fn scan(&mut self, input: &mut Input<'_>) -> Res<()> {
        self.loc.fill(0);
        self.catalog = 0;
        let mut at = 0;
        while at < input.src.len() {
            let b = read(input, at, 32768).await?;
            let mut s = b.as_slice();
            let mut consumed = 0;
            while let Some(i) = find(s, b" obj") {
                let prefix = &s[..i];
                let mut nums = prefix.rsplit(|v| v.is_ascii_whitespace()).filter(|p| !p.is_empty());
                let gen = nums.next().and_then(int);
                let id = nums.next().and_then(int);
                let off = at + (b.len() - s.len() + i + 4) as u64;
                s = &s[i + 4..];
                let Some(id) = id.filter(|id| *id < 32768 && gen.is_some()) else { continue };
                self.put(id, off as u32, true)?;
                let o = object(input, off).await?;
                match object_type(&o.d) {
                    b"/Catalog" => self.catalog = id,
                    b"/XRef" => self.trailer(&o.d)?,
                    b"/ObjStm" => {
                        let buf = stream(input, &o).await?;
                        let mut idx = buf.get(..num(&o.d, b"First").ok_or(BAD)?).ok_or(BAD)?;
                        for k in 0..num(&o.d, b"N").ok_or(BAD)?.min(32768) {
                            let n = int(next(&mut idx).ok_or(BAD)?).ok_or(BAD)?;
                            let rel = int(next(&mut idx).ok_or(BAD)?).ok_or(BAD)?;
                            let pos = num(&o.d, b"First").ok_or(BAD)?.checked_add(rel).ok_or(BAD)?;
                            let obj = buf.get(pos..).ok_or(BAD)?;
                            if val(&obj[..obj.len().min(128)], b"Type") == b"/Catalog" && obj.starts_with(b"<<") {
                                self.catalog = n
                            }
                            self.put(n, PACKED | ((id as u32) << 16) | k as u32, true)?;
                        }
                    }
                    _ => (),
                }
                if o.at > 0 {
                    let skip = o.at.checked_add(num(&o.d, b"Length").unwrap_or_default() as u64).ok_or(BAD)?;
                    if skip > at + b.len() as u64 {
                        consumed = skip - at;
                        break;
                    }
                    s = &b[(skip - at) as usize..]
                }
            }
            let advance = if consumed > 0 {
                consumed
            } else if b.len() < 32768 {
                b.len() as u64
            } else {
                32704
            };
            if advance == 0 {
                return Err(BAD);
            }
            at += advance;
        }
        Ok(())
    }
    async fn tree(&mut self, input: &mut Input<'_>) -> Res<()> {
        let root = self.get(input, self.catalog).await?;
        let mut todo = Vec::new();
        push(&mut todo, num(&root.d, b"Pages").ok_or(BAD)?, 8192)?;
        let mut seen = Vec::new();
        reserve(&mut seen, 32768)?;
        seen.resize(32768, false);
        while let Some(id) = todo.pop() {
            let visited = seen.get_mut(id).ok_or(BAD)?;
            if *visited {
                continue;
            }
            *visited = true;
            let o = self.get(input, id).await?;
            if let Some(kids) = key(&o.d, b"Kids") {
                let start = todo.len();
                for k in refs(kids) {
                    push(&mut todo, k, 8192)?
                }
                todo[start..].reverse()
            } else if object_type(&o.d) == b"/Page" {
                push(&mut self.pages, id, 4096)?
            }
        }
        if self.pages.is_empty() {
            return Err(Error::Unsupported("no PDF pages"));
        }
        Ok(())
    }
    pub async fn open(input: &mut Input<'_>) -> Res<Self> {
        if input.src.len() >= PACKED as u64 {
            return Err(Error::TooBig);
        }
        let mut loc = Vec::new();
        reserve(&mut loc, 32768)?;
        loc.resize(32768, 0);
        let mut pdf = Self { loc, pages: Vec::new(), catalog: 0 };
        let b = read(input, input.src.len().saturating_sub(4096), 4096).await?;
        if key(&b, b"Encrypt").is_some() {
            return Err(Error::Unsupported("password"));
        }
        if let Some(off) = b.windows(9).rposition(|x| x == b"startxref").and_then(|i| int(&b[i + 9..])) {
            match pdf.xref(input, off).await {
                Ok(()) => {
                    if pdf.tree(input).await.is_ok() {
                        return Ok(pdf);
                    }
                }
                Err(e @ Error::Unsupported("password")) => return Err(e),
                _ => (),
            }
        }
        pdf.pages.clear();
        pdf.scan(input).await?;
        pdf.tree(input).await?;
        Ok(pdf)
    }
}
