// SPDX-License-Identifier: MIT
use super::*;
mod sheet;
use ft_base::{crc32, Rd};
use ft_image::Deflate;
use markup::{attr, entities, token, Token};

#[derive(Default)]
pub(super) struct Archive {
    pub fragments: Vec<String>,
    from1904: bool,
    pub files: Vec<Entry>,
    pub order: Vec<usize>,
    limit: u64,
}
pub(super) struct Entry {
    pub name: String,
    at: u64,
    pub size: usize,
    packed: usize,
    method: u16,
    flags: u16,
    crc: Option<u32>,
}
pub struct Member<S> {
    page: Option<u32>,
    source: S,
    start: u64,
    packed: usize,
    size: usize,
    deflated: bool,
    crc: Option<u32>,
    state: Stream,
}
#[derive(Default)]
struct Stream {
    at: usize,
    read: usize,
    crc: u32,
    decoder: Option<Deflate>,
    pending: Vec<u8>,
    cursor: usize,
    done: bool,
}
impl<S: Source> Member<S> {
    fn block(&mut self, out: &mut [u8]) -> Res<usize> {
        let s = &mut self.state;
        if s.done {
            return Ok(0);
        }
        let mut n = 0;
        if self.deflated {
            if s.decoder.is_none() {
                s.decoder = Some(Deflate::new(true)?);
                reserve(&mut s.pending, 4096)?;
            }
            let decoder = s.decoder.as_mut().ok_or(BAD)?;
            let mut budget = 65536;
            while n < out.len() && !s.done {
                if s.cursor == s.pending.len() && s.read < self.packed {
                    if budget == 0 {
                        return Err(Error::TooBig);
                    }
                    let k = (self.packed - s.read).min(4096);
                    s.pending.resize(k, 0);
                    self.source.read_full(self.start + s.read as u64, &mut s.pending)?;
                    s.cursor = 0;
                    s.read += k;
                    budget -= k;
                }
                let (i, j, end) = decoder.decode(&s.pending[s.cursor..], s.read == self.packed, &mut out[n..])?;
                if i + j == 0 && !end {
                    return Err(BAD);
                }
                s.cursor += i;
                n += j;
                s.done = end;
            }
        } else {
            n = out.len().min(self.size - s.at);
            self.source.read_full(self.start + s.at as u64, &mut out[..n])?;
            s.done = s.at + n == self.size;
        }
        s.at += n;
        s.crc = crc32(s.crc, &out[..n]);
        if s.at > self.size {
            return Err(BAD);
        }
        if s.done && (s.at != self.size || self.crc.is_some_and(|v| v != s.crc)) {
            return Err(Error::Bad("ZIP checksum"));
        }
        Ok(n)
    }
    async fn chunk(&mut self) -> Res<Vec<u8>> {
        let mut b = Vec::new();
        reserve(&mut b, CHUNK + 1)?;
        b.resize((self.size - self.state.at + 1).min(CHUNK), 0);
        pause().await;
        let n = self.block(&mut b)?;
        b.truncate(n);
        Ok(b)
    }
}
impl<S: Source> Source for Member<S> {
    fn len(&self) -> u64 {
        self.size as u64
    }
    fn read_at(&mut self, at: u64, out: &mut [u8]) -> Res<usize> {
        if at >= self.len() || out.is_empty() {
            return Ok(0);
        }
        // For a DSPG page expose its descriptor in the first slot. All tile offsets are absolute.
        if let Some(page) = self.page {
            let n = out.len().min(self.size - at as usize);
            self.source.read_full(at, &mut out[..n])?;
            let start = at.max(16);
            let end = (at + n as u64).min(40);
            if page != 0 && end > start {
                self.source
                    .read_full(start + 24 * page as u64, &mut out[(start - at) as usize..(end - at) as usize])?;
            }
            return Ok(n);
        }
        let at = at as usize;
        if at < self.state.at {
            self.state = Stream::default()
        }
        let mut discard = [0; 1024];
        while self.state.at < at {
            if self.block(&mut discard[..1024.min(at - self.state.at)])? == 0 {
                return Err(BAD);
            }
        }
        let n = out.len().min(self.size - at);
        let mut k = 0;
        while k < n {
            let j = self.block(&mut out[k..n.min(k + CHUNK)])?;
            if j == 0 {
                return Err(BAD);
            }
            k += j;
        }
        if self.state.at == self.size && !self.state.done {
            self.block(&mut [0])?;
        }
        Ok(n)
    }
}
impl Archive {
    pub fn find(&self, name: &str) -> Option<usize> {
        self.files.iter().position(|e| e.name == name)
    }
    pub async fn zip(input: &mut Input<'_>, book: &mut Book) -> Res<()> {
        let a = &mut book.archive;
        let n = book.size.min(65557);
        let tail = input.get((book.size - n) as u64, n).await?;
        let off = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or(BAD)?;
        let mut r = Rd::new(&tail[off + 4..]);
        if r.u32le()? != 0 {
            return Err(Error::Unsupported("split ZIP"));
        }
        let count = r.u16le()? as usize;
        if r.u16le()? as usize != count || count > 4096 {
            return Err(Error::TooBig);
        }
        let size = r.u32le()? as usize;
        a.limit = r.u32le()? as u64;
        if size > 1 << 20 || a.limit + size as u64 > (book.size - n + off) as u64 {
            return Err(BAD);
        }
        let comment = r.u16le()? as usize;
        r.skip(comment)?;
        drop(tail);
        let directory = input.get(a.limit, size).await?;
        let mut r = Rd::new(&directory);
        reserve(&mut a.files, count)?;
        let mut names = 0;
        for _ in 0..count {
            if r.u32le()? != 0x02014b50 {
                return Err(BAD);
            }
            r.skip(4)?;
            let flags = r.u16le()?;
            let method = r.u16le()?;
            r.skip(4)?;
            let crc = Some(r.u32le()?);
            let packed = r.u32le()? as usize;
            let size = r.u32le()? as usize;
            let len = r.u16le()? as usize;
            let skip = r.u16le()? as usize + r.u16le()? as usize;
            r.skip(8)?;
            let at = r.u32le()? as u64;
            if at + 30 + packed as u64 > a.limit || len > 4096 {
                return Err(BAD);
            }
            let raw = r.take(len)?;
            r.skip(skip)?;
            let name = String::from_utf8_lossy(raw).into_owned();
            names += name.len();
            if names > 393216 {
                return Err(Error::TooBig);
            }
            a.files.push(Entry { name, at, size, packed, flags, method, crc });
        }
        drop(directory);
        if a.files.iter().any(|f| f.name.starts_with("ppt/slides/slide")) {
            book.format = Format::Pptx;
            a.office(input, true, &mut book.toc).await?
        } else if a.files.iter().any(|f| f.name.starts_with("xl/worksheets/sheet")) {
            book.format = Format::Xlsx;
            a.office(input, false, &mut book.toc).await?
        } else if a.find("Contents/content.hpf").is_some()
            || a.files.iter().any(|f| f.name.starts_with("Contents/section"))
        {
            book.format = Format::Hwpx;
            a.numbered(|s| s.starts_with("Contents/section") && ext(s, "xml"))?;
        } else if let Some(i) = a.find("word/document.xml") {
            book.format = Format::Docx;
            push(&mut a.order, i, 1)?;
        } else if let Some(i) = a.find("content.xml") {
            book.format = Format::Odt;
            push(&mut a.order, i, 1)?;
        } else if let Some(i) = a.find("META-INF/container.xml") {
            book.format = Format::Epub;
            (book.title, book.author, book.cover) = a.epub(input, i, &mut book.toc).await?;
        } else if let Some(i) = a.files.iter().position(|f| ext(&f.name, "fb2")) {
            book.format = Format::Fb2;
            push(&mut a.order, i, 4096)?;
        } else {
            book.format = Format::Comic;
            a.numbered(picture)?;
            book.cover = a.order.first().map(|&i| i as u32);
        }
        Ok(())
    }
    pub fn member<S: Source>(&self, mut source: S, id: usize) -> Res<Member<S>> {
        let e = self.files.get(id).ok_or(BAD)?;
        if e.size > MAX || e.packed > MAX + 65536 {
            return Err(Error::TooBig);
        }
        let mut start = e.at;
        if e.crc.is_some() {
            let mut header = [0; 30];
            source.read_full(start, &mut header)?;
            let mut r = Rd::new(&header);
            if r.u32le()? != 0x04034b50 {
                return Err(BAD);
            }
            r.skip(2)?;
            if (r.u16le()? | e.flags) & 0x2041 != 0 {
                return Err(Error::Unsupported("password"));
            }
            if r.u16le()? != e.method {
                return Err(BAD);
            }
            r.skip(16)?;
            start += 30 + r.u16le()? as u64 + r.u16le()? as u64;
            if start + e.packed as u64 > self.limit {
                return Err(BAD);
            }
        }
        if !matches!(e.method, 0 | 8) {
            return Err(Error::Unsupported("ZIP method"));
        }
        if e.method == 0 && e.size != e.packed {
            return Err(BAD);
        }
        Ok(Member {
            page: None,
            source,
            start,
            size: e.size,
            packed: e.packed,
            crc: e.crc,
            deflated: e.method == 8,
            state: Stream::default(),
        })
    }
    pub async fn xml(&self, input: &mut Input<'_>, id: usize) -> Res<String> {
        let mut m = self.member(&mut *input.src, id)?;
        let mut out = Vec::new();
        if m.size > 1024 * 1024 {
            return Err(Error::TooBig);
        }
        reserve(&mut out, m.size)?;
        while !m.state.done {
            out.extend_from_slice(&m.chunk().await?);
        }
        String::from_utf8(out).map_err(|_| BAD)
    }
    pub async fn read(
        &self,
        input: &mut Input<'_>,
        index: usize,
        fmt: Format,
        emit: &mut impl FnMut(Piece) -> Res<()>,
    ) -> Res<()> {
        if fmt == Format::Xlsx {
            return self.sheet(input, index, emit).await;
        }
        let id = self.order[index];
        if fmt == Format::Comic || picture(&self.files[id].name) {
            let mut m = self.member(&mut *input.src, id)?;
            while !m.state.done {
                m.chunk().await?;
            }
            let mut p = Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() };
            p.line(0, Kind::Picture(id as u32), false)?;
            return emit(p);
        }
        let mut m = self.member(&mut *input.src, id)?;
        let mut parser = Parser::new(if fmt == Format::Epub { Format::Html } else { fmt }, index);
        let mut enc = None;
        let mut carry = Vec::new();
        while !m.state.done {
            let b = m.chunk().await?;
            reserve(&mut carry, b.len())?;
            carry.extend_from_slice(&b);
            let charset = *enc.get_or_insert_with(|| guess(&carry));
            let n = boundary(&carry, charset, m.state.done);
            let text = decode(&carry[..n], charset);
            carry.drain(..n);
            parser
                .feed(&text, m.state.done, &mut |mut p: Piece| {
                    for item in &mut p.paragraphs {
                        if matches!(item.kind, Kind::Picture(_)) {
                            if let Some((_, url)) = p.links.iter().find(|(r, _)| r.start == item.bytes.start) {
                                if let Ok(i) = self.resolve(&self.files[id].name, url) {
                                    item.kind = Kind::Picture(i as u32)
                                }
                            }
                        }
                    }
                    emit(p)
                })
                .await?;
        }
        Ok(())
    }
    pub fn resolve(&self, base: &str, url: &str) -> Res<usize> {
        let url = entities(url.split('#').next().unwrap_or(""))?;
        let mut path = String::new();
        if url.len() > 4096 || url.contains(':') || url.contains('\\') {
            return Err(BAD);
        }
        if !url.starts_with('/') {
            if let Some((d, _)) = base.rsplit_once('/') {
                path = string(d)?;
            }
        }
        let mut raw = Vec::new();
        reserve(&mut raw, url.len())?;
        let mut bytes = url.bytes();
        while let Some(b) = bytes.next() {
            if b == b'%' {
                let mut read = || (bytes.next()? as char).to_digit(16);
                raw.push((read().ok_or(BAD)? * 16 + read().ok_or(BAD)?) as u8)
            } else {
                raw.push(b)
            }
        }
        path.try_reserve(raw.len() + 1).map_err(|_| Error::NoMemory)?;
        for part in core::str::from_utf8(&raw).map_err(|_| BAD)?.split('/') {
            match part {
                "" | "." => (),
                ".." => {
                    if path.is_empty() {
                        return Err(BAD);
                    }
                    path.truncate(path.rfind('/').unwrap_or(0))
                }
                _ => {
                    if !path.is_empty() {
                        path.push('/')
                    }
                    path.push_str(part)
                }
            }
        }
        self.find(&path).ok_or(Error::Missing)
    }
    /// Title, author and the number of the picture on the cover come back.
    async fn epub(
        &mut self,
        input: &mut Input<'_>,
        container: usize,
        toc: &mut Vec<Target>,
    ) -> Res<(String, String, Option<u32>)> {
        let c = self.xml(input, container).await?;
        let opf =
            tags(&c).find_map(|(key, a)| (key == "rootfile").then(|| attr(a, "full-path")).flatten()).ok_or(BAD)?;
        let oi = self.resolve("", opf)?;
        drop(c);
        let xml = self.xml(input, oi).await?;
        let mut manifest = Vec::new();
        let mut nav = None;
        let mut ncx = None;
        let (mut cover, mut named, mut guess) = (None, "", None);
        for (key, a) in tags(&xml) {
            if key == "meta" && attr(a, "name") == Some("cover") {
                named = attr(a, "content").unwrap_or("")
            } else if key == "item" {
                let id = attr(a, "id").ok_or(BAD)?;
                let url = attr(a, "href").ok_or(BAD)?;
                let target = self.resolve(&self.files[oi].name, url).ok();
                if attr(a, "properties").unwrap_or("").split_ascii_whitespace().any(|x| x == "nav") {
                    nav = target
                }
                let seen = target.filter(|&t| picture(&self.files[t].name));
                if attr(a, "properties") == Some("cover-image") || !named.is_empty() && id == named {
                    cover = cover.or(seen)
                } else if id.contains("cover") || url.contains("cover") {
                    guess = guess.or(seen)
                }
                if ext(url, "ncx") {
                    ncx = target
                }
                push(&mut manifest, (id, target), 4096)?;
            } else if key == "itemref" {
                let id = attr(a, "idref").ok_or(BAD)?;
                let item = manifest.iter().find(|(k, _)| *k == id).and_then(|e| e.1).ok_or(BAD)?;
                push(&mut self.order, item, 4096)?;
            }
        }
        if self.order.is_empty() {
            return Err(BAD);
        }
        if !named.is_empty() {
            let named = manifest.iter().find(|(k, _)| *k == named).and_then(|e| e.1);
            cover = cover.or(named.filter(|&t| picture(&self.files[t].name)))
        }
        drop(manifest);
        let about = (inside(&xml, "title")?, inside(&xml, "creator")?, cover.or(guess).map(|i| i as u32));
        drop(xml);
        for i in [nav, ncx].into_iter().flatten() {
            if let Ok(s) = self.xml(input, i).await {
                self.navigation(i, &s, toc)?;
                if !toc.is_empty() {
                    break;
                }
            }
        }
        Ok(about)
    }
    fn navigation(&mut self, i: usize, mut s: &str, toc: &mut Vec<Target>) -> Res<()> {
        let mut title = String::new();
        let mut url = None;
        let mut capture = false;
        let mut active = true;
        while let Some((t, rest)) = token(s, true)? {
            s = rest;
            match t {
                Token::Tag("nav", close, a, _) => active = !close && attr(a, "type").is_none_or(|v| v == "toc"),
                Token::Tag("a", false, a, _) if active => {
                    title.clear();
                    url = attr(a, "href");
                    capture = true;
                    continue;
                }
                Token::Tag("text", false, _, _) => {
                    title.clear();
                    capture = true;
                    continue;
                }
                Token::Tag("content", false, a, _) => url = attr(a, "src"),
                Token::Text(v) if capture => {
                    if title.len() < 160 {
                        title.push_str(short(v, 160))
                    }
                    continue;
                }
                Token::Tag("a" | "text", true, _, _) => capture = false,
                _ => continue,
            }
            if let Some(link) = url.take() {
                if let Ok(id) = self.resolve(&self.files[i].name, link) {
                    if let Some(ch) = self.order.iter().position(|v| *v == id) {
                        push(
                            toc,
                            Target {
                                title: entities(short(title.trim(), 160))?,
                                place: Place { chapter: ch as u32, offset: 0 },
                            },
                            512,
                        )?;
                        let fragment = link.split_once('#').map_or("", |(_, v)| v);
                        push(&mut self.fragments, string(short(fragment, 256))?, 512)?;
                        if toc.len() == 512 {
                            break;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
/// The text in the first `dc:` element of this name
fn inside(xml: &str, name: &str) -> Res<String> {
    let text = |open: &str| {
        let (_, s) = xml.split_once(open)?;
        let (head, s) = s.split_once('>')?;
        (!head.ends_with('/')).then(|| s.split('<').next()).flatten()
    };
    entities(short(text(&alloc::format!("<dc:{name}")).unwrap_or("").trim(), 240))
}
pub(super) fn tags(mut s: &str) -> impl Iterator<Item = (&str, &str)> {
    core::iter::from_fn(move || loop {
        let (t, next) = token(s, true).ok()??;
        s = next;
        if let Token::Tag(n, false, a, _) = t {
            return Some((n, a));
        }
    })
}
impl Book {
    pub fn picture_kind(&self, id: u32) -> Option<&'static str> {
        if self.pages != 0 {
            return Some("DSPG");
        }
        ft_image::picture_kind(&self.archive.files.get(id as usize)?.name)
    }
    /// Use an owned source for ft_image::Loader, or borrow the open file for look().
    pub fn picture<S: Source>(&self, src: S, id: u32) -> Res<Member<S>> {
        if self.pages != 0 {
            if id >= self.pages {
                return Err(BAD);
            }
            let size = self.size;
            return Ok(Member {
                page: Some(id),
                source: src,
                start: 0,
                packed: size,
                size,
                deflated: false,
                crc: None,
                state: Stream::default(),
            });
        }
        if self.pdf.is_some() {
            // the number is the place in the file; the picture says itself where it ends
            let size = (src.len().saturating_sub(id as u64) as usize).min(MAX);
            let state = Stream::default();
            return Ok(Member {
                page: None,
                source: src,
                start: id as u64,
                packed: size,
                size,
                deflated: false,
                crc: None,
                state,
            });
        }
        self.archive.member(src, id as usize)
    }
}

fn natural(mut a: &str, mut b: &str) -> core::cmp::Ordering {
    use core::cmp::Ordering::*;
    while !a.is_empty() && !b.is_empty() {
        let x = a.as_bytes()[0];
        let y = b.as_bytes()[0];
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let l = a.bytes().take_while(u8::is_ascii_digit).count();
            let r = b.bytes().take_while(u8::is_ascii_digit).count();
            let u = a[..l].trim_start_matches('0');
            let v = b[..r].trim_start_matches('0');
            let d = u.len().cmp(&v.len()).then_with(|| u.cmp(v)).then(l.cmp(&r));
            if d != Equal {
                return d;
            }
            a = &a[l..];
            b = &b[r..];
        } else {
            let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else { break };
            let d = x.to_ascii_lowercase().cmp(&y.to_ascii_lowercase());
            if d != Equal {
                return d;
            }
            a = &a[x.len_utf8()..];
            b = &b[y.len_utf8()..];
        }
    }
    a.len().cmp(&b.len())
}
fn picture(name: &str) -> bool {
    ft_image::picture_kind(name).is_some()
        && !name.starts_with("__MACOSX/")
        && !name.rsplit('/').next().unwrap_or("").starts_with("._")
}
impl Archive {
    pub fn numbered(&mut self, keep: impl Fn(&str) -> bool) -> Res<()> {
        for (i, f) in self.files.iter().enumerate() {
            if keep(&f.name) {
                push(&mut self.order, i, 4096)?
            }
        }
        if self.order.is_empty() {
            return Err(Error::Unsupported("no pages"));
        }
        self.order.sort_unstable_by(|a, b| natural(&self.files[*a].name, &self.files[*b].name).then(a.cmp(b)));
        Ok(())
    }
    pub async fn tar(input: &mut Input<'_>, book: &mut Book) -> Res<()> {
        fn oct(b: &[u8]) -> Res<u64> {
            u64::from_str_radix(core::str::from_utf8(b).map_err(|_| BAD)?.trim_matches(['\0', ' ']), 8).map_err(|_| BAD)
        }
        let a = &mut book.archive;
        let mut off = 0;
        let mut long_name = None;
        let mut names = 0;
        for _ in 0..4096 {
            let h = input.get(off, 512).await?;
            if h.iter().all(|x| *x == 0) {
                break;
            }
            let sum =
                h.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { *b as u64 }).sum::<u64>();
            if oct(&h[148..156])? != sum {
                return Err(Error::Bad("tar checksum"));
            }
            let size = usize::try_from(oct(&h[124..136])?).map_err(|_| Error::TooBig)?;
            let at = off + 512;
            off = at + (size as u64).div_ceil(512) * 512;
            if off > input.src.len() {
                return Err(Error::Short);
            }
            if matches!(h[156], b'L' | b'x') {
                if size > 16384 {
                    return Err(Error::TooBig);
                }
                let data = input.get(at, size).await?;
                let raw = core::str::from_utf8(&data).map_err(|_| BAD)?;
                let name = if h[156] == b'L' {
                    Some(raw.trim_end_matches('\0'))
                } else {
                    raw.lines().find_map(|line| line.split_once(" path=").map(|p| p.1))
                };
                if let Some(path) = name {
                    long_name = Some(string(path)?)
                }
                continue;
            }
            if !matches!(h[156], 0 | b'0') {
                continue;
            }
            let field =
                |r: Range<usize>| String::from_utf8_lossy(h[r].split(|c| *c == 0).next().unwrap_or(&[])).into_owned();
            let mut name = field(345..500);
            if !name.is_empty() {
                name.push('/')
            }
            name.push_str(&field(0..100));
            if let Some(path) = long_name.take() {
                name = path
            }
            names += name.len();
            if names > 393216 {
                return Err(Error::TooBig);
            }
            push(&mut a.files, Entry { name, size, packed: size, at, method: 0, flags: 0, crc: None }, 4096)?;
        }
        book.format = Format::Comic;
        a.numbered(picture)
    }
}
