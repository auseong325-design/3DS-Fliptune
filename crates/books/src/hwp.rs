// SPDX-License-Identifier: MIT
//! Compound file sectors are followed by index, including mini streams.
use super::*;
fn u32at(b: &[u8], at: usize) -> Res<u32> {
    Ok(u32::from_le_bytes(b.get(at..at + 4).ok_or(Error::Short)?.try_into().map_err(|_| BAD)?))
}
fn word(b: &[u8], at: usize) -> Res<u16> {
    Ok(u16::from_le_bytes(b.get(at..at + 2).ok_or(Error::Short)?.try_into().map_err(|_| BAD)?))
}
#[derive(Default)]
pub(super) struct Hwp {
    sector: usize,
    fat: Vec<u32>,
    mini: Vec<u32>,
    root: Vec<u32>,
    pub sections: Vec<(u32, Stream)>,
    packed: bool,
    preview: Option<Stream>,
}
#[derive(Clone, Copy)]
pub(super) struct Stream {
    first: u32,
    len: usize,
}
const END: u32 = 0xfffffffe;
fn chain(fat: &[u32], mut first: u32, max: usize) -> Res<Vec<u32>> {
    let mut v = Vec::new();
    while first != END {
        push(&mut v, first, max)?;
        first = *fat.get(first as usize).ok_or(BAD)?;
    }
    Ok(v)
}
fn offset(id: u32, k: usize) -> u64 {
    (id as u64 + 1) * k as u64
}
impl Hwp {
    async fn stream(&self, input: &mut Input<'_>, s: Stream, limit: usize) -> Res<Vec<u8>> {
        if s.len > limit {
            return Err(Error::TooBig);
        }
        let mut out = Vec::new();
        reserve(&mut out, s.len)?;
        let small = s.len < 4096;
        let (k, table) = if small { (64, &self.mini) } else { (self.sector, &self.fat) };
        let ids = chain(table, s.first, s.len.div_ceil(k))?;
        for id in ids {
            let at = if small {
                let pos = (id as usize).checked_mul(64).ok_or(BAD)?;
                offset(*self.root.get(pos / self.sector).ok_or(BAD)?, self.sector) + (pos % self.sector) as u64
            } else {
                offset(id, k)
            };
            out.extend_from_slice(&input.get(at, k.min(s.len - out.len())).await?)
        }
        if out.len() != s.len {
            return Err(Error::Short);
        }
        Ok(out)
    }
    pub async fn open(input: &mut Input<'_>, h: &[u8]) -> Res<Self> {
        let k = match word(h, 30)? {
            9 => 512,
            12 => 4096,
            _ => return Err(BAD),
        };
        let mut a = Self { sector: k, ..Self::default() };
        let count = u32at(h, 44)? as usize;
        if count == 0 || count > 524288 / k {
            return Err(Error::TooBig);
        }
        let mut ids = Vec::new();
        reserve(&mut ids, count)?;
        for i in 0..109.min(count) {
            ids.push(u32at(h, 76 + 4 * i)?)
        }
        let mut next = u32at(h, 68)?;
        while ids.len() < count {
            let b = input.get(offset(next, k), k).await?;
            for i in 0..(k / 4 - 1).min(count - ids.len()) {
                ids.push(u32at(&b, i * 4)?)
            }
            next = u32at(&b, k - 4)?;
        }
        reserve(&mut a.fat, count * k / 4)?;
        for id in ids {
            let b = input.get(offset(id, k), k).await?;
            a.fat.extend(b.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes));
        }
        if u32at(h, 64)? > 0 {
            for id in chain(&a.fat, u32at(h, 60)?, 131072 / k)? {
                let b = input.get(offset(id, k), k).await?;
                reserve(&mut a.mini, k / 4)?;
                a.mini.extend(b.as_chunks::<4>().0.iter().copied().map(u32::from_le_bytes));
            }
        }
        let mut header = None;
        for id in chain(&a.fat, u32at(h, 48)?, 524288 / k)? {
            let b = input.get(offset(id, k), k).await?;
            for d in b.as_chunks::<128>().0 {
                if !matches!(d[66], 2 | 5) {
                    continue;
                }
                let name = decode(&d[..64], Charset::Utf16Le);
                let name = name.split('\0').next().unwrap_or("");
                let s = Stream { first: u32at(d, 116)?, len: u32at(d, 120)? as usize };
                match name {
                    "Root Entry" => a.root = chain(&a.fat, s.first, 16384)?,
                    "FileHeader" => header = Some(s),
                    "EncryptedPackage" | "EncryptionInfo" => return Err(Error::Unsupported("password")),
                    "PrvText" => a.preview = Some(s),
                    _ => {
                        if let Some(n) = name.strip_prefix("Section").and_then(|v| v.parse().ok()) {
                            push(&mut a.sections, (n, s), 4096)?
                        }
                    }
                }
            }
        }
        let data = a.stream(input, header.ok_or(BAD)?, 4096).await?;
        if !data.starts_with(b"HWP Document File") {
            return Err(BAD);
        }
        if u32at(&data, 32)? >> 24 < 5 {
            return Err(Error::Unsupported("old HWP"));
        }
        let flags = u32at(&data, 36)?;
        if flags & 2 != 0 {
            return Err(Error::Unsupported("password"));
        }
        if flags & 4 != 0 {
            return Err(Error::Unsupported("distribution copy"));
        }
        a.packed = flags & 1 != 0;
        a.sections.sort_unstable_by_key(|s| s.0);
        if a.sections.is_empty() {
            return Err(BAD);
        }
        Ok(a)
    }
    pub async fn read(&self, input: &mut Input<'_>, index: usize, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        let s = self.sections[index].1;
        let mut records = Records {
            p: Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() },
            ..Records::default()
        };
        let result = self.body(input, s, &mut records, emit).await;
        if matches!(result, Err(Error::Bad(_) | Error::Short)) && records.p.start.offset == 0 {
            if let Some(s) = self.preview {
                let b = self.stream(input, s, 131072).await?;
                let mut parser = Parser::new(Format::Text, index);
                return parser.feed(&decode(&b, Charset::Utf16Le), true, emit).await;
            }
        }
        result
    }
    async fn body(
        &self,
        input: &mut Input<'_>,
        s: Stream,
        r: &mut Records,
        emit: &mut impl FnMut(Piece) -> Res<()>,
    ) -> Res<()> {
        if s.len > MAX {
            return Err(Error::TooBig);
        }
        let mut def = if self.packed { Some(ft_image::Deflate::new(true)?) } else { None };
        let small = if s.len < 4096 { Some(self.stream(input, s, 4096).await?) } else { None };
        let mut id = s.first;
        let mut total = 0;
        let mut end = false;
        let mut out = Vec::new();
        reserve(&mut out, CHUNK)?;
        out.resize(CHUNK, 0);
        for at in (0..s.len).step_by(self.sector) {
            let n = self.sector.min(s.len - at);
            let sector;
            let mut part = if let Some(b) = &small {
                &b[at..at + n]
            } else {
                sector = input.get(offset(id, self.sector), n).await?;
                id = *self.fat.get(id as usize).ok_or(BAD)?;
                &sector[..]
            };
            if let Some(d) = &mut def {
                let last = at + n == s.len;
                while !end && (!part.is_empty() || last) {
                    let (used, m, done) = d.decode(part, last, &mut out)?;
                    if used + m == 0 && !done {
                        return Err(BAD);
                    }
                    total += m;
                    if total > MAX {
                        return Err(Error::TooBig);
                    }
                    r.feed(&out[..m], emit)?;
                    part = &part[used..];
                    end = done;
                    pause().await;
                }
                if end {
                    break;
                }
            } else {
                r.feed(part, emit)?;
            }
        }
        if !r.buf.is_empty() || self.packed && !end {
            return Err(Error::Short);
        }
        r.flush(emit)
    }
}
#[derive(Default)]
struct Records {
    buf: Vec<u8>,
    p: Piece,
    row: Option<(u16, u16, usize)>,
    skip: Option<u16>,
    kind: Kind,
    table: Option<u16>,
}
impl Records {
    fn flush(&mut self, emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        self.end_row()?;
        if self.p.text.is_empty() {
            return Ok(());
        }
        let start = Place { offset: self.p.start.offset + self.p.text.len() as u32, ..self.p.start };
        emit(core::mem::take(&mut self.p))?;
        self.p.start = start;
        Ok(())
    }
    fn end_row(&mut self) -> Res<()> {
        if let Some((_, _, at)) = self.row.take() {
            self.p.line(at, Kind::Row, false)?
        }
        Ok(())
    }
    fn feed(&mut self, part: &[u8], emit: &mut impl FnMut(Piece) -> Res<()>) -> Res<()> {
        let mut buf = core::mem::take(&mut self.buf);
        buf.try_reserve(part.len()).map_err(|_| Error::NoMemory)?;
        buf.extend_from_slice(part);
        let mut n = 0;
        while buf.len() - n >= 4 {
            let h = u32at(&buf, n)?;
            let mut len = (h >> 20) as usize;
            let mut header = 4;
            if len == 4095 {
                if buf.len() - n < 8 {
                    break;
                }
                header = 8;
                len = u32at(&buf, n + 4)? as usize;
            }
            if len > 262144 {
                return Err(Error::TooBig);
            }
            if buf.len() - n < header + len {
                break;
            }
            let b = &buf[n + header..n + header + len];
            n += header + len;
            let level = ((h >> 10) & 1023) as u16;
            if self.skip.is_some_and(|l| level > l) {
                continue;
            }
            self.skip = None;
            if self.table.is_some_and(|l| level < l) {
                self.end_row()?;
                self.table = None
            }
            if self.p.text.len() > 32768 || self.p.paragraphs.len() > 1024 {
                self.flush(emit)?
            }
            match h & 1023 {
                0x42 => self.kind = if b.get(10) == Some(&1) { Kind::Heading(1) } else { Kind::Body },
                0x43 => {
                    let mut bytes = Vec::new();
                    reserve(&mut bytes, b.len())?;
                    let mut i = 0;
                    while i + 1 < b.len() {
                        let code = word(b, i)?;
                        match code {
                            9 | 10 | 32.. => bytes.extend_from_slice(&code.to_le_bytes()),
                            24 | 30 | 31 => bytes.extend_from_slice(&[32, 0]),
                            _ => (),
                        }
                        i += if matches!(code,1..=9|11|12|14..=23) { 16 } else { 2 }
                    }
                    let s = decode(&bytes, Charset::Utf16Le);
                    let at = self.p.text.len();
                    if let Some((_, _, start)) = self.row {
                        if at > start && !self.p.text.ends_with('\t') {
                            self.p.add(" ", Style::Plain)?
                        }
                        self.p.add(&s, Style::Plain)?;
                    } else {
                        for line in s.split('\n') {
                            let at = self.p.text.len();
                            self.p.add(line, Style::Plain)?;
                            self.p.line(at, self.kind, false)?;
                        }
                    }
                }
                0x47 if b.starts_with(b"daeh") || b.starts_with(b"toof") => self.skip = Some(level),
                0x47 if b.starts_with(b"tudt") => {
                    let mut i = 4;
                    let start = self.p.text.len();
                    for style in [Style::Plain, Style::Ruby] {
                        let n = word(b, i)? as usize * 2;
                        i += 2;
                        self.p.add(&decode(b.get(i..i + n).ok_or(BAD)?, Charset::Utf16Le), style)?;
                        i += n;
                    }
                    self.p.line(start, Kind::Body, false)?;
                }
                0x58 if b.len() > 6 => {
                    let at = self.p.text.len();
                    self.p.add(&decode(&b[6..], Charset::Utf16Le), Style::Plain)?;
                    self.p.line(at, Kind::Code, false)?;
                }
                0x4d => {
                    self.end_row()?;
                    self.table = Some(level)
                }
                0x48 if self.table == Some(level) && b.len() >= 16 => {
                    let y = word(b, 10)?;
                    if self.row.is_some_and(|(l, r, _)| l == level && r == y) {
                        self.p.add("\t", Style::Plain)?
                    } else {
                        self.end_row()?;
                        self.row = Some((level, y, self.p.text.len()));
                    }
                }
                _ => (),
            }
        }
        buf.drain(..n);
        self.buf = buf;
        Ok(())
    }
}
