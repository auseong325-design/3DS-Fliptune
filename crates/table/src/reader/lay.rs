// SPDX-License-Identifier: GPL-3.0-only
//! Pages: the text of the leaves broken into lines, and lines put together to pages. Where a line breaks depends on its
//! paragraph alone, so pages can be made forwards and backwards from any line.
use super::open::Leaf;
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use core::{cell::RefCell, ops::Range};
use ft_books::{Kind, Place, Style};
use ft_draw::{Font, Type};
use ft_text::wrap;

/// Where it begins, how wide it is, its lines
type Cell = (f32, f32, Vec<Range<usize>>);
/// A picture that is a whole page: the chapter, the picture, its size
pub type Plate = (u32, u32, (u16, u16));
/// It lies across: the upper half of a page is enough for it, or it is printed over both pages of a spread.
pub fn broad((w, h): (u16, u16)) -> bool {
    w as f32 > h as f32 * 1.25
}
/// A picture may become so much smaller before it goes to the next column and leaves a hole.
const SMALLER: f32 = 0.55;

/// How the text is set
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Set {
    pub font: Font,
    /// From one line to the next
    pub line: f32,
    pub wide: f32,
    /// How far the first line of a paragraph is moved in
    pub indent: f32,
    /// The height of the two columns: on the upper and on the lower screen, or left and right
    pub tall: [f32; 2],
    /// The two columns are two pages.
    pub apart: bool,
}
impl Set {
    /// Two pictures like this one go on one page (on one spread).
    fn pairs(&self, p: &Plate) -> bool {
        broad(p.2) != self.apart
    }
}
/// A line: chapter, beginning of the leaf, paragraph, line in it. In the order of the book
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spot {
    pub chapter: u32,
    pub leaf: u32,
    pub par: u32,
    pub row: u32,
}
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Text,
    Heading(u8),
    /// The first line of a point of a list
    Point,
    /// Three small stars between two parts
    Rule,
    Picture(u32, (f32, f32)),
    /// A row of a table, and whether it is the first one
    Cells(Box<[Cell]>, bool),
    /// Why the rest is missing
    Bad,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub what: What,
    pub kind: Kind,
    /// In the text of its leaf
    pub bytes: Range<usize>,
    pub x: f32,
    pub high: f32,
    /// Free room above it, but not at the top of a column
    pub before: f32,
    /// Its paragraph goes on: the line is as wide as the page.
    pub full: bool,
    /// There are small letters over some of it.
    pub ruby: bool,
}
#[derive(Clone, Debug)]
pub struct Put {
    pub spot: Spot,
    pub column: usize,
    pub y: f32,
    pub row: Row,
}
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub from: Spot,
    /// Where the next page begins; `None` at the end of the book. It may be that only empty chapters follow.
    pub to: Option<Spot>,
    pub rows: Vec<Put>,
    /// Pictures that are pages
    pub plates: Vec<Plate>,
}
/// Text that is not here yet. The place is in the leaf that is missing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Missing(pub Place);
type Got<T> = Result<T, Missing>;

/// The leaves that are here, and lines that were broken lately
#[derive(Default)]
pub struct Text {
    pub leaves: Vec<Arc<Leaf>>,
    pub chapters: u32,
    rows: RefCell<Vec<(Spot, Arc<Vec<Row>>)>>,
}
/// So many leaves are kept
const KEPT: usize = 6;
const LINES: usize = 96;
/// Stands in for small letters over a line, which take no room in it
const NOTHING: char = '\u{1}';

impl Text {
    pub fn forget(&mut self) {
        self.rows.borrow_mut().clear();
    }
    pub fn add(&mut self, l: Leaf, near: Place) {
        let l = Arc::new(l);
        self.leaves.retain(|o| (o.chapter, o.start) != (l.chapter, l.start));
        self.leaves.push(l);
        if self.leaves.len() > KEPT {
            let far =
                |l: &Arc<Leaf>| (l.chapter.abs_diff(near.chapter) as u64) << 32 | l.start.abs_diff(near.offset) as u64;
            if let Some(i) = (0..self.leaves.len() - 1).max_by_key(|&i| far(&self.leaves[i])) {
                self.leaves.swap_remove(i);
            }
        }
    }
    fn find(&self, p: Place) -> Option<&Arc<Leaf>> {
        let holds = |l: &&Arc<Leaf>| l.start <= p.offset && (p.offset < l.end() || l.last);
        self.leaves.iter().filter(|l| l.chapter == p.chapter).find(holds)
    }
    pub fn leaf(&self, s: Spot) -> Got<&Arc<Leaf>> {
        let same = |l: &&Arc<Leaf>| (l.chapter, l.start) == (s.chapter, s.leaf);
        self.leaves.iter().find(same).ok_or(Missing(Place { chapter: s.chapter, offset: s.leaf }))
    }
    fn rows(&self, t: &Type, set: &Set, s: Spot) -> Got<Arc<Vec<Row>>> {
        let s = Spot { row: 0, ..s };
        if let Some(r) = self.rows.borrow().iter().find(|r| r.0 == s) {
            return Ok(r.1.clone());
        }
        let rows = Arc::new(broken(t, set, self.leaf(s)?, s.par as usize));
        let mut all = self.rows.borrow_mut();
        if all.len() >= LINES {
            all.remove(0);
        }
        all.push((s, rows.clone()));
        Ok(rows)
    }
    /// The first line of a leaf, or the next one there is
    fn first(&self, t: &Type, set: &Set, mut s: Spot) -> Got<Option<Spot>> {
        loop {
            let l = self.leaf(s)?;
            if s.par < count(l) {
                if !self.rows(t, set, s)?.is_empty() {
                    return Ok(Some(s));
                }
                s.par += 1;
            } else if !l.last {
                s = Spot { leaf: l.end(), par: 0, ..s };
            } else if s.chapter + 1 < self.chapters {
                s = Spot { chapter: s.chapter + 1, ..Spot::default() };
            } else {
                return Ok(None);
            }
        }
    }
    fn before(&self, t: &Type, set: &Set, mut s: Spot) -> Got<Option<Spot>> {
        if s.row > 0 {
            return Ok(Some(Spot { row: s.row - 1, ..s }));
        }
        loop {
            if s.par > 0 {
                s.par -= 1;
                let n = self.rows(t, set, s)?.len();
                if n > 0 {
                    return Ok(Some(Spot { row: n as u32 - 1, ..s }));
                }
                continue;
            }
            let place = match (s.leaf, s.chapter) {
                (0, 0) => return Ok(None),
                (0, c) => Place { chapter: c - 1, offset: u32::MAX },
                (at, chapter) => Place { chapter, offset: at - 1 },
            };
            let l = self.find(place).ok_or(Missing(place))?;
            s = Spot { chapter: l.chapter, leaf: l.start, par: count(l), row: 0 };
        }
    }
    pub fn place(&self, t: &Type, set: &Set, s: Spot) -> Got<Place> {
        let l = self.leaf(s)?;
        let rows = self.rows(t, set, s)?;
        Ok(l.place(rows.get(s.row as usize).map_or(0, |r| r.bytes.start)))
    }
    /// The line with this place in it
    pub fn spot(&self, t: &Type, set: &Set, p: Place) -> Got<Spot> {
        let l = self.find(p).ok_or(Missing(p))?;
        let at = (p.offset - l.start) as usize;
        let par = l.pars.partition_point(|q| q.bytes.end < at).min(l.pars.len().saturating_sub(1));
        let s = Spot { chapter: l.chapter, leaf: l.start, par: par as u32, row: 0 };
        let row = self.rows(t, set, s)?.iter().rposition(|r| r.bytes.start <= at).unwrap_or(0);
        let s = Spot { row: row as u32, ..s };
        // a paragraph without a line, or behind the last one: the nearest there is
        match self.first(t, set, s)? {
            Some(s) => Ok(s),
            None => Ok(self.before(t, set, s)?.unwrap_or_default()),
        }
    }
    /// So many lines further up
    pub fn above(&self, t: &Type, set: &Set, mut s: Spot, lines: usize) -> Got<Spot> {
        for _ in 0..lines {
            match self.before(t, set, s)? {
                Some(b) if b.chapter == s.chapter => s = b,
                _ => break,
            }
        }
        Ok(s)
    }
    fn plate(&self, s: Spot) -> Got<Option<Plate>> {
        Ok(self.leaf(s)?.plate().map(|(id, size)| (s.chapter, id, size)))
    }
    fn chapter_after(&self, s: Spot) -> Option<Spot> {
        (s.chapter + 1 < self.chapters).then_some(Spot { chapter: s.chapter + 1, ..Spot::default() })
    }
    /// The page that begins with this line, or with the next one there is
    pub fn page(&self, t: &Type, set: &Set, from: Spot) -> Got<Option<Page>> {
        let Some(from) = self.first(t, set, from)? else { return Ok(None) };
        let mut page = Page { from, ..Page::default() };
        if let Some(plate) = self.plate(from)? {
            page.plates.push(plate);
            page.to = self.chapter_after(from);
            if let (true, Some(next)) = (set.pairs(&plate), page.to) {
                if let Some(plate) = self.plate(next)?.filter(|p| set.pairs(p)) {
                    page.plates.push(plate);
                    page.to = self.chapter_after(next);
                }
            }
            return Ok(Some(page));
        }
        let (mut s, mut column, mut y) = (from, 0, 0.0);
        loop {
            let l = self.leaf(s)?;
            if s.par >= count(l) {
                if l.last {
                    page.to = self.chapter_after(s);
                    return Ok(Some(page));
                }
                s = Spot { leaf: l.end(), par: 0, row: 0, ..s };
                continue;
            }
            let rows = self.rows(t, set, s)?;
            for row in &rows[(s.row as usize).min(rows.len())..] {
                let mut row = row.clone();
                let mut top = y + if y > 0.0 { row.before } else { 0.0 };
                // a heading does not stand alone at the foot of a column
                let company = if matches!(row.what, What::Heading(_)) { set.line * 2.0 } else { 0.0 };
                if let What::Picture(_, (w, h)) = &mut row.what {
                    let room = libm::floorf(set.tall[column] - top - 8.0);
                    if room < *h && room >= *h * SMALLER {
                        (*w, *h) = (libm::roundf(*w * room / *h), room);
                        row.high = room + 8.0;
                    }
                }
                if y > 0.0 && top + row.high + company > set.tall[column] {
                    if column == 1 {
                        page.to = Some(s);
                        return Ok(Some(page));
                    }
                    (column, top) = (1, 0.0);
                }
                y = top + row.high;
                page.rows.push(Put { spot: s, column, y: top, row });
                s.row += 1;
            }
            s = Spot { par: s.par + 1, row: 0, ..s };
        }
    }
    /// The page with the last line of a chapter at its foot
    pub fn last(&self, t: &Type, set: &Set, chapter: u32) -> Got<Option<Page>> {
        let end = Place { chapter, offset: u32::MAX };
        let l = self.find(end).ok_or(Missing(end))?;
        let page = self.page_before(t, set, Spot { chapter, leaf: l.start, par: count(l), row: 0 })?;
        Ok(page.map(|p| Page { to: self.chapter_after(p.from), ..p }))
    }
    /// The page that ends where another one begins
    pub fn page_before(&self, t: &Type, set: &Set, to: Spot) -> Got<Option<Page>> {
        let Some(last) = self.before(t, set, to)? else { return Ok(None) };
        if let Some(plate) = self.plate(last)? {
            let two = set.pairs(&plate) && last.chapter > 0;
            let first = if two { self.before(t, set, last)? } else { None };
            let first = match first {
                Some(f) if self.plate(f)?.is_some_and(|p| set.pairs(&p)) => f,
                _ => last,
            };
            return self.page(t, set, first);
        }
        // every line it could begin with, the last one first
        let (mut all, mut high, mut s) = (Vec::new(), 0.0, last);
        let begins = loop {
            let least = |r: &Row| if matches!(r.what, What::Picture(..)) { r.high * SMALLER } else { r.high };
            high += self.rows(t, set, s)?.get(s.row as usize).map_or(0.0, least);
            if high > set.tall[0] + set.tall[1] {
                break false;
            }
            all.push(s);
            match self.before(t, set, s)? {
                Some(b) if b.chapter == s.chapter => s = b,
                _ => break true,
            }
        };
        for (i, &s) in all.iter().enumerate().rev() {
            let Some(mut page) = self.page(t, set, s)? else { continue };
            if page.to.is_none_or(|p| p >= to || p.chapter > last.chapter) {
                // the first page of a chapter is full, whatever comes after it
                if begins && i + 1 == all.len() {
                    return Ok(Some(page));
                }
                if to.chapter == last.chapter {
                    page.rows.retain(|r| r.spot < to);
                    page.to = Some(to);
                }
                return Ok(Some(page));
            }
        }
        self.page(t, set, last)
    }
}
/// Paragraphs of a leaf, with the one that says why the rest is missing
fn count(l: &Leaf) -> u32 {
    l.pars.len() as u32 + l.bad.is_some() as u32
}
/// The letters of a kind of paragraph, and whether they are printed twice, a point apart: the large ones have no bold sisters.
pub fn face(set: &Set, kind: Kind) -> (Font, bool) {
    match kind {
        Kind::Heading(1 | 2) => (Font::Title, set.font == Font::Title),
        Kind::Heading(_) => bold(set.font),
        _ => (set.font, false),
    }
}
pub fn bold(f: Font) -> (Font, bool) {
    if f == Font::Body {
        (Font::Bold, false)
    } else {
        (f, true)
    }
}
pub fn is_bold(s: Style) -> bool {
    matches!(s, Style::Strong | Style::Emphasis)
}
fn broken(t: &Type, set: &Set, l: &Leaf, par: usize) -> Vec<Row> {
    let row = |what, kind, bytes, x, high| Row { what, kind, bytes, x, high, before: 0.0, full: false, ruby: false };
    let Some(p) = l.pars.get(par) else {
        return alloc::vec![row(What::Bad, Kind::Rule, l.text.len()..l.text.len(), 0.0, set.line)];
    };
    let (font, _) = face(set, p.kind);
    let letter = |c: char| if c == NOTHING { 0 } else { t.letter(font, c) };
    let (mut x, mut wide, mut first, mut high, mut before) = (0.0, set.wide, 0.0, set.line, 0.0);
    match p.kind {
        Kind::Body if !p.goes_on && !l.text[p.bytes.clone()].starts_with(char::is_whitespace) => first = set.indent,
        Kind::Body => {}
        Kind::Heading(n) => {
            before = set.line * if n < 3 { 0.8 } else { 0.5 };
            high = set.line.max(t.line(font).0 as f32 + 6.0);
        }
        Kind::Quote => (x, wide) = (16.0, wide - 32.0),
        Kind::Code => (x, wide) = (8.0, wide - 16.0),
        Kind::List(d) => {
            x = 12.0 + d.min(6) as f32 * 12.0;
            wide -= x;
        }
        Kind::Rule => return alloc::vec![row(What::Rule, p.kind, p.bytes.clone(), 0.0, set.line)],
        Kind::Row => return cells(t, set, l, par),
        Kind::Picture(id) => match l.size(id) {
            Some((w, h)) => {
                let most = set.tall[0].min(set.tall[1]) - 8.0;
                let k = (wide / w as f32).min(most / h as f32).min(1.0);
                let size = (libm::roundf(w as f32 * k).max(1.0), libm::roundf(h as f32 * k).max(1.0));
                let what = What::Picture(id, size);
                return alloc::vec![row(what, p.kind, p.bytes.clone(), 0.0, size.1 + 8.0)];
            }
            // its words stand for it
            None => (x, wide) = (16.0, wide - 32.0),
        },
    }
    // where the kind of text changes there is a little air
    let other = |q: &super::open::Par| {
        let same = |k: Kind| matches!(k, Kind::Body | Kind::Heading(_)) as u8 + 2 * matches!(k, Kind::List(_)) as u8;
        !matches!(q.kind, Kind::Heading(_) | Kind::Row | Kind::Picture(_) | Kind::Rule) && same(q.kind) != same(p.kind)
    };
    if !p.goes_on && !matches!(p.kind, Kind::Heading(_)) && par > 0 && other(&l.pars[par - 1]) {
        before = libm::roundf(set.line * 0.35);
    }
    let small = |r: &&(Range<usize>, Style)| r.1 == Style::Ruby && r.0.start < p.bytes.end && r.0.end > p.bytes.start;
    let small: Vec<_> = l.runs.iter().filter(small).map(|r| r.0.clone()).collect();
    let mut hidden = String::new();
    let mut text = &l.text[p.bytes.clone()];
    if !small.is_empty() {
        for (i, c) in text.char_indices() {
            let over = small.iter().any(|r| r.contains(&(p.bytes.start + i)));
            (0..if over { c.len_utf8() } else { 1 }).for_each(|_| hidden.push(if over { NOTHING } else { c }));
        }
        text = &hidden;
    }
    // bold letters are broader; so much is a part of the text broader than it was measured
    let (thick, _) = bold(font);
    let strong: Vec<_> = l.runs.iter().filter(|r| thick != font && is_bold(r.1)).map(|r| &r.0).collect();
    let more = |a: usize, b: usize| {
        let (a, b) = (p.bytes.start + a, p.bytes.start + b);
        let parts = strong.iter().filter_map(|r| l.text.get(r.start.max(a)..r.end.min(b)));
        parts.flat_map(str::chars).map(|c| t.letter(thick, c) - t.letter(font, c)).sum::<i32>()
    };
    let (mut rows, mut at) = (Vec::new(), 0);
    while at < text.len() {
        let room = (wide - if at == 0 { first } else { 0.0 }) as i32;
        let end = |room: i32| {
            let next = text.ceil_char_boundary(at + wrap::row(&text[at..], &letter, room).max(1));
            match p.kind {
                Kind::Body | Kind::Quote => fuller(text, at, next, &letter, room),
                _ => next,
            }
        };
        let mut next = end(room);
        let more = more(at, next);
        if more > 0 {
            next = end((room - more).max(room / 2));
        }
        let end = at + text[at..next].trim_end().len();
        let bytes = p.bytes.start + at..p.bytes.start + end;
        let ruby = small.iter().any(|r| r.start < bytes.end && r.end > bytes.start);
        let what = match p.kind {
            Kind::Heading(n) => What::Heading(n),
            Kind::List(_) if at == 0 && !p.goes_on => What::Point,
            _ => What::Text,
        };
        rows.push(Row {
            what,
            kind: p.kind,
            bytes,
            x: x + if at == 0 { first } else { 0.0 },
            high: high + if ruby { 10.0 } else { 0.0 },
            before: if at == 0 { before } else { 0.0 },
            full: next < text.len(),
            ruby,
        });
        at = next;
    }
    rows
}
/// Korean words go on in the next line, as in every printed book: with so few of them in a line there would be holes.
fn fuller(text: &str, at: usize, next: usize, letter: &dyn Fn(char) -> i32, room: i32) -> usize {
    let korean = |c: char| ('\u{AC00}'..='\u{D7A3}').contains(&c);
    let mut wide: i32 = text[at..next].chars().map(letter).sum();
    let mut end = next;
    let mut good = next;
    let mut rest = text[next..].chars().peekable();
    while let Some(c) = rest.next().filter(|&c| korean(c)) {
        wide += letter(c);
        if wide > room {
            break;
        }
        end += c.len_utf8();
        // no line begins with what closes a sentence
        match rest.peek() {
            Some(&c) if korean(c) => good = end,
            _ => break,
        }
    }
    good
}
/// So many rows above and below are looked at for the widths of the columns
const TABLE: usize = 24;
const COLUMNS: usize = 12;
/// One row of a table. Its columns are as wide as the rows around it need.
fn cells(t: &Type, set: &Set, l: &Leaf, par: usize) -> Vec<Row> {
    let is = |p: &super::open::Par| p.kind == Kind::Row;
    let from = l.pars[..par].iter().rev().take(TABLE).take_while(|p| is(p)).count();
    let to = l.pars[par..].iter().take(TABLE).take_while(|p| is(p)).count();
    let letter = |c| t.letter(set.font, c);
    let mut wide = [0f32; COLUMNS];
    let mut n = 1;
    for p in &l.pars[par - from..par + to] {
        for (i, c) in l.text[p.bytes.clone()].split('\t').take(COLUMNS).enumerate() {
            wide[i] = wide[i].max(c.chars().take(80).map(letter).sum::<i32>() as f32 + 10.0);
            n = n.max(i + 1);
        }
    }
    let wide = &mut wide[..n];
    let all: f32 = wide.iter().sum();
    if all > set.wide {
        // narrow columns keep what they need, the others share the rest
        let fair = set.wide / n as f32;
        let small: f32 = wide.iter().filter(|w| **w <= fair).sum();
        let k = (set.wide - small) / (all - small);
        wide.iter_mut().filter(|w| **w > fair).for_each(|w| *w = (*w * k).max(18.0));
    }
    let (p, mut x, mut most) = (&l.pars[par], 0.0, 1);
    let mut at = p.bytes.start;
    let lines = ((set.tall[0].min(set.tall[1]) - 6.0) / set.line) as usize;
    let mut out = Vec::new();
    for (i, c) in l.text[p.bytes.clone()].split('\t').enumerate().take(n) {
        let mut parts = wrap::wrap(c, &letter, (wide[i] - 8.0).max(8.0) as i32, lines.max(1));
        parts.iter_mut().for_each(|r| *r = r.start + at..r.end + at);
        most = most.max(parts.len());
        out.push((x, wide[i], parts));
        x += wide[i];
        at += c.len() + 1;
    }
    alloc::vec![Row {
        what: What::Cells(out.into(), from == 0),
        kind: Kind::Row,
        bytes: p.bytes.clone(),
        x: 0.0,
        high: most as f32 * set.line + 4.0,
        before: if from == 0 { 6.0 } else { 0.0 },
        full: false,
        ruby: false,
    }]
}
