// SPDX-License-Identifier: MIT
use super::*;
pub trait Measure {
    fn width(&self, s: &str) -> u16;
}
impl<F: Fn(&str) -> u16> Measure for F {
    fn width(&self, s: &str) -> u16 {
        self(s)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub width: u16,
    pub height: u16,
    pub line: u16,
    pub indent: u16,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub x: u16,
    pub y: u16,
    pub bytes: Range<usize>,
    pub kind: Kind,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    pub start: Place,
    pub end: Place,
    pub lines: Vec<Line>,
}
/// Layout is lazy. Only starting offsets of pages visited in this piece are kept.
pub struct Pager<'a> {
    p: &'a Piece,
    m: &'a dyn Measure,
    l: Layout,
    at: usize,
    history: Vec<usize>,
}
impl<'a> Pager<'a> {
    pub fn new(p: &'a Piece, m: &'a dyn Measure, l: Layout) -> Self {
        Self { p, m, l, at: 0, history: Vec::new() }
    }
    pub fn seek(&mut self, offset: u32) {
        self.history.clear();
        self.at = self
            .p
            .text
            .floor_char_boundary((offset.saturating_sub(self.p.start.offset) as usize).min(self.p.text.len()));
    }
    fn place(&self, at: usize) -> Place {
        Place { offset: self.p.start.offset.saturating_add(at as u32), ..self.p.start }
    }
    pub fn forward(&mut self) -> Res<Option<Page>> {
        let Some(page) = self.page(self.at, self.p.text.len())? else { return Ok(None) };
        push(&mut self.history, self.at, 131072)?;
        self.at = (page.end.offset - self.p.start.offset) as usize;
        Ok(Some(page))
    }
    /// Return the page immediately before the cursor. A following forward returns it again.
    pub fn backward(&mut self) -> Res<Option<Page>> {
        if self.at == 0 {
            return Ok(None);
        }
        let end = self.at;
        self.at = if let Some(a) = self.history.pop() {
            a
        } else {
            let mut a = 0;
            while let Some(p) = self.page(a, end)? {
                let n = (p.end.offset - self.p.start.offset) as usize;
                if n >= end {
                    break;
                }
                push(&mut self.history, a, 131072)?;
                a = n
            }
            a
        };
        self.page(self.at, end)
    }
    fn page(&self, mut at: usize, end: usize) -> Res<Option<Page>> {
        if at >= end {
            return Ok(None);
        }
        let start = self.place(at);
        let mut lines = Vec::new();
        let dy = self.l.line.max(1);
        let rows = (self.l.height / dy).clamp(1, 128);
        let mut i = self.p.paragraphs.partition_point(|p| {
            p.bytes.end < at || p.bytes.end == at && self.p.text.as_bytes().get(at) != Some(&b'\n')
        });
        for row in 0..rows {
            if at >= end {
                break;
            }
            let Some(p) = self.p.paragraphs.get(i) else {
                at = end;
                break;
            };
            let stop = p.bytes.end.min(end);
            let mut body = self.p.text.get(at..stop).ok_or(BAD)?;
            let indent = match p.kind {
                Kind::Quote => 1,
                Kind::List(d) => d as u16 + 1,
                Kind::Body if p.bytes.start == at && !(at == 0 && self.p.continued) => 1,
                _ => 0,
            };
            let x = self.l.indent.saturating_mul(indent).min(self.l.width / 2);
            let y = row * dy;
            if p.kind == Kind::Row {
                let count = body.split('\t').take(25).count();
                let w = self.l.width as usize / count;
                if at == p.bytes.start
                    && stop == p.bytes.end
                    && w >= 16
                    && count <= 24
                    && body.len() <= 2048
                    && body.split('\t').all(|c| self.m.width(c) as usize <= w.saturating_sub(2))
                {
                    for (j, c) in body.split('\t').enumerate() {
                        push(&mut lines, Line { x: (j * w) as u16, y, bytes: at..at + c.len(), kind: p.kind }, 3072)?;
                        at += c.len() + 1;
                    }
                    at = at.min(end);
                    i += 1;
                    continue;
                }
                // Wide tables become one cell per line, wrapping long cells as body text.
                body = body.split('\t').next().unwrap_or("");
            }
            let cell_end = at + body.len();
            let text = short(body, 1024);
            let wrapped = ft_text::wrap::wrap(
                text,
                &|c| self.m.width(c.encode_utf8(&mut [0; 4])) as i32,
                (self.l.width - x) as i32,
                2,
            );
            let bytes = wrapped.first().map_or(at..at, |r| at + r.start..at + r.end);
            push(&mut lines, Line { x, y, bytes, kind: p.kind }, 3072)?;
            at += wrapped.get(1).map_or(text.len(), |r| r.start);
            if at == cell_end && at < stop {
                at += 1;
            } else if at >= stop {
                at = (stop + usize::from(self.p.text.as_bytes().get(stop) == Some(&b'\n'))).min(end);
                i += 1
            }
        }
        if at <= start.offset.saturating_sub(self.p.start.offset) as usize {
            return Err(BAD);
        }
        Ok(Some(Page { start, end: self.place(at), lines }))
    }
}
/// Small letters for large ones where that leaves every place in the text as it is
fn low(s: &str) -> String {
    let small = |c: char| {
        let mut l = c.to_lowercase();
        l.next().filter(|s| l.next().is_none() && s.len_utf8() == c.len_utf8()).unwrap_or(c)
    };
    s.chars().map(small).collect()
}
impl Book {
    pub fn percent(&self, place: Place, chapter_bytes: u32) -> u8 {
        let within = 100 * place.offset.min(chapter_bytes) as u64 / chapter_bytes.max(1) as u64;
        ((100 * place.chapter as u64 + within) / self.chapters() as u64).min(100) as u8
    }
    /// The anchor in its chapter that an entry of the contents names; empty when it is the chapter itself.
    pub fn fragment(&self, index: usize) -> &str {
        self.archive.fragments.get(index).map_or("", |s| s)
    }
    /// Resolve EPUB fragments on demand so opening a book need not inflate its chapters.
    pub async fn toc_place(&self, src: &mut dyn Source, index: usize) -> Res<Place> {
        let target = self.toc.get(index).ok_or(Error::Missing)?;
        match self.fragment(index) {
            "" => Ok(target.place),
            id => self.follow(src, target.place.chapter as usize, &alloc::format!("#{id}")).await,
        }
    }
    pub async fn follow(&self, src: &mut dyn Source, chapter: usize, href: &str) -> Res<Place> {
        let (file, id) = href.split_once('#').unwrap_or((href, ""));
        let chapter = if file.is_empty() {
            chapter
        } else {
            let from = *self.archive.order.get(chapter).ok_or(Error::Missing)?;
            let to = self.archive.resolve(&self.archive.files[from].name, file)?;
            self.archive.order.iter().position(|x| *x == to).ok_or(Error::Missing)?
        };
        if chapter >= self.chapters() {
            return Err(Error::Missing);
        }
        if id.is_empty() {
            return Ok(Place { chapter: chapter as u32, offset: 0 });
        }
        let mut found = None;
        let r = self
            .chapter(src, chapter, |p| {
                if let Some(a) = p.anchors.iter().find(|a| a.title == id) {
                    found = Some(a.place);
                    return Err(Error::Stopped);
                }
                Ok(())
            })
            .await;
        if let Some(place) = found {
            return Ok(place);
        }
        r?;
        Err(Error::Missing)
    }
    pub async fn search(&self, src: &mut dyn Source, from: Place, word: &str, back: bool) -> Res<Option<Place>> {
        if word.is_empty() || word.len() > 1024 {
            return Err(Error::Bad("query"));
        }
        let word = &*low(word);
        let mut chapter = from.chapter as usize;
        while chapter < self.chapters() {
            let mut result = None;
            let mut tail = String::new();
            let r = self
                .chapter(src, chapter, |p| {
                    let base = p.start.offset.saturating_sub(tail.len() as u32);
                    tail.try_reserve(p.text.len()).map_err(|_| Error::NoMemory)?;
                    tail.push_str(&low(&p.text));
                    for (i, _) in tail.match_indices(word) {
                        let place = Place { chapter: chapter as u32, offset: base + i as u32 };
                        if back && place < from {
                            result = Some(place)
                        } else if !back && place >= from {
                            result = Some(place);
                            return Err(Error::Stopped);
                        }
                    }
                    tail.drain(..tail.ceil_char_boundary(tail.len().saturating_sub(word.len() - 1)));
                    Ok(())
                })
                .await;
            if result.is_some() {
                return Ok(result);
            }
            r?;
            chapter = if back { chapter.wrapping_sub(1) } else { chapter + 1 };
        }
        Ok(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages() {
        let data = "가나다 abc 日本語 ".repeat(250);
        let mut s = data.as_bytes();
        let b = open(&mut s, "x.txt").unwrap();
        let pos = finish(b.search(&mut s, Place::default(), "日本", false)).unwrap().unwrap();
        assert_eq!(
            finish(b.search(&mut s, Place { chapter: 0, offset: pos.offset + 1 }, "日本", true)).unwrap(),
            Some(pos)
        );
        finish(b.chapter(&mut s, 0, |p| {
            for w in [30, 45, 67] {
                let mut r = Pager::new(&p, &|_: &str| 5, Layout { width: w, height: 60, line: 12, indent: 3 });
                let mut pages = Vec::new();
                while let Some(pg) = r.forward()? {
                    pages.push(pg)
                }
                for pg in pages.iter().rev() {
                    assert_eq!(&r.backward()?.unwrap(), pg)
                }
                r.seek(pos.offset);
                assert_eq!(r.forward()?.unwrap().start, pos);
            }
            Ok(())
        }))
        .unwrap()
    }
}
