// SPDX-License-Identifier: GPL-3.0-only
//! What is printed on a page: lines spread to the margins, small letters over others, links, tables, pictures
use super::{
    lay::{bold, face, is_bold, Page, Put, Row, Set, Spot, What},
    open::Leaf,
    pics::Pics,
};
use crate::kit::{self, Pen, Stock};
use alloc::{sync::Arc, vec::Vec};
use core::ops::Range;
use ft_base::Error;
use ft_books::{Kind, Place, Style};
use ft_draw::{Align, Cmd, Font, List, Rect, Rgba, Tex};
use ft_text::turn;
use ft_view::words::{Pair, Words};

/// A page with the text it was made from
#[derive(Default)]
pub struct Printed {
    pub page: Page,
    pub leaves: Vec<Arc<Leaf>>,
    pub from: Place,
    /// The end of its last line
    pub until: Place,
}
impl Printed {
    pub fn prepare(&self, t: &mut ft_draw::Type, set: &Set, bottom: f32) {
        t.prepare(8, |t| {
            // Look just beyond the glass. Lines already on it have their letters.
            for put in self.page.rows.iter().take_while(|r| r.column == 0).skip_while(|r| r.y < bottom).take(2) {
                let Some(leaf) = self.leaf(put.spot) else { continue };
                let Some(text) = leaf.text.get(put.row.bytes.clone()) else { continue };
                let f = face(set, put.row.kind).0;
                for c in text.chars() {
                    if !t.prepare_letter(f, c) {
                        return;
                    }
                }
            }
        });
    }
    pub fn leaf(&self, s: Spot) -> Option<&Leaf> {
        self.leaves.iter().find(|l| (l.chapter, l.start) == (s.chapter, s.leaf)).map(|l| &**l)
    }
    pub fn holds(&self, p: Place) -> bool {
        (self.from..=self.until).contains(&p)
    }
}
/// Puts the letters that were printed since order `from` last, one texture after the other. Spread letters come one by one,
/// and where they lie in two textures each change would be an order.
pub fn sorted(l: &mut List, from: usize) {
    let from = l.cmds.iter().rposition(|c| !matches!(c, Cmd::Tris { .. })).map_or(from, |last| from.max(last + 1));
    let Some(&Cmd::Tris { first: start, .. }) = l.cmds.get(from) else { return };
    let place = |c: &Cmd| match *c {
        Cmd::Tris { tex, .. } if (Tex::letters(0)..=Tex::letters(7)).contains(&tex) => tex.0,
        _ => 0,
    };
    // Neighbouring runs already share an order. A column on one texture needs no scratch copy.
    if l.cmds[from..].is_sorted_by_key(place) {
        return;
    }
    let (orders, corners) = (l.cmds.split_off(from), l.verts.split_off(start as usize));
    for at in 0..=Tex::letters(7).0 {
        for c in orders.iter().filter(|c| place(c) == at) {
            let &Cmd::Tris { tex, blend, first, count } = c else { continue };
            let (now, begin) = (l.verts.len() as u32, (first - start) as usize);
            l.verts.extend_from_slice(&corners[begin..begin + count as usize]);
            match l.cmds[from..].last_mut() {
                Some(Cmd::Tris { tex: t, blend: b, count: n, .. }) if (*t, *b) == (tex, blend) => *n += count,
                _ => l.cmds.push(Cmd::Tris { tex, blend, first: now, count }),
            }
        }
    }
}

/// A link that can be touched: where, from which chapter, where to
pub type Links = Vec<(Rect, u32, alloc::string::String)>;

pub struct Printer<'a> {
    pub set: &'a Set,
    pub stock: Stock,
    pub pics: &'a Pics,
    /// The word that was looked for: where it begins and its length
    pub found: Option<(Place, u32)>,
    pub links: &'a mut Links,
    /// Where the found word was printed
    pub at: Option<Rect>,
}
impl Printer<'_> {
    /// Fainter than the text
    pub fn faint(&self) -> Rgba {
        if self.stock == Stock::Black {
            Rgba::hex(0x908C80)
        } else {
            kit::FAINT
        }
    }
    /// The lines of one column, the first one with its top at `(x, y)`
    pub fn column(&mut self, p: &mut Pen, of: &Printed, column: usize, (x, y): (f32, f32)) {
        let from = p.l.cmds.len();
        // The paper rises over both screens. Leave room for ruby and tall accents at the edge,
        // but do not measure and sort lines that are still below this screen.
        let bottom = if self.set.apart { 400.0 } else { 240.0 };
        let seen = |r: &&Put| r.column == column && y + r.y + r.row.high > -8.0 && y + r.y < bottom + 32.0;
        for put in of.page.rows.iter().filter(seen) {
            if let Some(leaf) = of.leaf(put.spot) {
                self.row(p, leaf, put, (x, y + libm::roundf(put.y)));
            }
        }
        sorted(p.l, from);
    }
    fn row(&mut self, p: &mut Pen, leaf: &Leaf, put: &Put, (x, y): (f32, f32)) {
        let (row, set, ink) = (&put.row, *self.set, self.stock.ink());
        let faint = self.faint();
        match &row.what {
            What::Rule => {
                let w = p.t.width(Font::Body, "* * *") as f32;
                p.write(Font::Body, (x + libm::floorf((set.wide - w) / 2.0), y + 3.0), 0.0, faint, "* * *");
            }
            What::Bad => {
                let why = leaf.bad.map_or("", |e| why(e, p.words));
                p.t.label(p.l, Font::Body, Rect::new(x, y, set.wide, set.line), Align::Middle, faint, why);
            }
            What::Picture(id, (w, h)) => {
                let at = Rect::new(x + libm::floorf((set.wide - w) / 2.0), y + 4.0, *w, *h);
                match self.pics.get(*id) {
                    Some(s) => {
                        let over = self.pics.over(*id);
                        if over < 1.0 {
                            p.l.rect(at, faint.fade(0.16), 0.0);
                        }
                        p.l.stretch(&s, at, self.light().fade(over), 0.0)
                    }
                    None => {
                        p.l.rect(at, faint.fade(0.16), 0.0);
                        if let Some(e) = self.pics.bad(*id).filter(|_| at.h >= 20.0) {
                            let s = no_picture(e, p.words);
                            p.t.label(p.l, Font::Body, at, Align::Middle, faint, s);
                        }
                    }
                }
            }
            What::Cells(cells, first) => {
                let line = faint.fade(0.55);
                if *first {
                    p.l.rect(Rect::new(x, y, set.wide, 1.0), line, 0.0);
                }
                p.l.rect(Rect::new(x, y + row.high - 1.0, set.wide, 1.0), line, 0.0);
                for (cx, _, lines) in cells.iter() {
                    for (i, r) in lines.iter().enumerate() {
                        let down = y + 3.0 + i as f32 * set.line;
                        let s = leaf.text.get(r.clone()).unwrap_or("");
                        self.mark(p, leaf, r, (x + cx + 4.0, down), set.font);
                        p.t.draw(p.l, set.font, x + cx + 4.0, down, ink, s);
                    }
                }
            }
            What::Text | What::Heading(_) | What::Point => {
                let first = |c: char| c.is_ascii_digit();
                if row.what == What::Point && !leaf.text.get(row.bytes.clone()).is_some_and(|s| s.starts_with(first)) {
                    let down = y + row.high - set.line / 2.0 - 3.0;
                    p.l.rect(Rect::new(x + row.x - 9.0, libm::floorf(down), 3.0, 3.0), ink, 0.0);
                }
                self.line(p, leaf, row, (x, y));
            }
        }
    }
    /// Pictures at night do not shine.
    pub fn light(&self) -> Rgba {
        if self.stock == Stock::Black {
            Rgba::hex(0xC4C2BC)
        } else {
            Rgba::WHITE
        }
    }
    /// Where the found word lies in a line that is drawn without being spread
    fn mark(&mut self, p: &Pen, leaf: &Leaf, r: &Range<usize>, (x, y): (f32, f32), f: Font) {
        let Some((from, to)) = self.word(leaf).filter(|w| w.0 < r.end && w.1 > r.start) else { return };
        let (a, b) = (from.max(r.start), to.min(r.end));
        let wide = |to: usize| leaf.text.get(r.start..to).map_or(0, |s| p.t.width(f, s)) as f32;
        self.at = self.at.or(Some(Rect::new(x + wide(a), y, wide(b) - wide(a), p.t.line(f).0 as f32)));
    }
    fn word(&self, leaf: &Leaf) -> Option<(usize, usize)> {
        let (at, long) = self.found.filter(|(at, _)| at.chapter == leaf.chapter && at.offset >= leaf.start)?;
        let from = (at.offset - leaf.start) as usize;
        Some((from, from + long as usize))
    }
    fn line(&mut self, p: &mut Pen, leaf: &Leaf, row: &Row, (x, y): (f32, f32)) {
        let (set, r) = (*self.set, row.bytes.clone());
        let Some(s) = leaf.text.get(r.clone()) else { return };
        let (f, twice) = face(&set, row.kind);
        let high = p.t.line(f).0 as f32;
        let quote = row.kind == Kind::Quote;
        let ink = if quote { self.stock.ink().mix(self.faint(), 0.45) } else { self.stock.ink() };
        // a line with small letters over it, and a heading, stand at the foot of their room
        let top = y + row.high - set.line.max(high) + libm::floorf((set.line - high).max(0.0) / 2.0);
        let turned = turn::line(&leaf.text, r.clone());
        if turn::needed(&turned) {
            let s = &*turned;
            let w = p.t.width(f, s) as f32;
            let x = if turn::from_right(s) { x + set.wide - w - row.x } else { x + row.x };
            self.mark(p, leaf, &r, (x, top), f);
            p.t.draw(p.l, f, x, top, ink, s);
            return;
        }
        let runs = || leaf.runs.iter().filter(|q| q.0.start < r.end && q.0.end > r.start);
        let links = || leaf.links.iter().filter(|q| q.0.start < r.end && q.0.end > r.start);
        let word = self.word(leaf).filter(|w| w.0 < r.end && w.1 > r.start);
        let plain = word.is_none() && runs().next().is_none() && links().next().is_none();
        let style_at = |at: usize| runs().find(|q| q.0.contains(&at)).map_or(Style::Plain, |q| q.1);
        let set_in = |s: Style| if is_bold(s) { bold(f) } else { (f, twice) };
        // Korean, Japanese and Chinese are spread to the margin, a little between all letters; Latin letters would only get
        // holes between their few words
        let (mut wide, mut letters, mut blanks, mut east) = (0, 0, 0, 0);
        let justify = row.full && row.kind != Kind::Code && !s.is_ascii();
        if justify {
            for (style, c) in s.char_indices().map(|(i, c)| (style_at(r.start + i), c)) {
                if style == Style::Ruby {
                    continue;
                }
                wide += p.t.letter(set_in(style).0, c);
                letters += 1;
                blanks += (c == ' ') as i32;
                east += (c >= '\u{1100}' && !matches!(c, '\u{2000}'..='\u{206F}')) as i32;
            }
        }
        let right = if quote { set.wide - 32.0 + row.x } else { set.wide };
        let free = (right - row.x) as i32 - wide;
        // a blank takes as much as four letters
        let shares = (letters - 1 + blanks * 3).max(1);
        let spread = east * 2 > letters && free > 0 && free <= letters * 2;
        let (mut at, mut given, mut shared) = (x + row.x, 0, 0);
        // Plain lines have no boundaries to collect or sort. In justified text the next
        // character is already the next piece.
        let mut next = r.start;
        let mut runs = (!plain).then(|| pieces(leaf, row, word, spread).into_iter());
        let pieces = core::iter::from_fn(|| {
            if let Some(it) = &mut runs {
                return it.next();
            }
            if next >= r.end {
                return None;
            }
            let start = next;
            next = if spread { leaf.text.ceil_char_boundary(next + 1) } else { r.end };
            Some(start..next)
        });
        for c in pieces {
            let Some(piece) = leaf.text.get(c.clone()) else { continue };
            let from = c.start;
            let style = style_at(from);
            if style == Style::Ruby {
                // over the word before it
                let base = |c: char| ('\u{2E80}'..'\u{A000}').contains(&c) || ('\u{F900}'..'\u{FB00}').contains(&c);
                let below = s[..from - r.start].chars().rev().take(12).take_while(|&c| base(c));
                let below = below.map(|c| p.t.letter(f, c)).sum::<i32>().max(6) as f32;
                let w = p.t.width(Font::Small, piece) as f32;
                let left = (at - below / 2.0 - w / 2.0).clamp(x, (x + set.wide - w).max(x));
                let foot = top - 1.0 - p.t.line(Font::Small).1 as f32;
                p.t.draw(p.l, Font::Small, libm::roundf(left), foot, ink, piece);
                continue;
            }
            let begin = at;
            let (f, twice) = set_in(style);
            let start = p.l.verts.len();
            at = p.t.draw(p.l, f, begin, top, ink, piece);
            if p.t.batang && style == Style::Emphasis {
                // Lean around the middle of the line, including letters on another texture.
                lean(&mut p.l.verts[start..], top + high / 2.);
            } else if twice || p.t.batang && f == Font::Bold {
                // The bitmap face has its own bold. Batang shares one outline at both weights.
                let second = p.l.verts.len();
                p.t.draw(p.l, f, begin + 1., top, ink, piece);
                if p.t.batang {
                    for v in &mut p.l.verts[second..] {
                        v.x -= 8;
                    }
                }
            }
            if let Some((_, to)) = links().find(|q| q.0.contains(&from)) {
                let foot = top + p.t.line(f).1 as f32 + 2.0;
                let blue = if self.stock == Stock::Black { Rgba::hex(0x86A8DC) } else { kit::BLUE };
                p.l.rect(Rect::new(begin, foot, at - begin, 1.0), blue.fade(0.8), 0.0);
                // larger than the letters: a finger has to hit it
                let around = Rect::new(begin - 4.0, y - 3.0, at - begin + 8.0, row.high + 6.0);
                self.links.push((around, leaf.chapter, to.clone()));
            }
            if word.is_some_and(|w| (w.0..w.1).contains(&from)) {
                let old = self.at.unwrap_or(Rect::new(begin, top, 0.0, high));
                if old.y == top {
                    self.at = Some(Rect { w: at - old.x, ..old });
                }
            }
            if spread {
                shared += if piece == " " { 4 } else { 1 };
                let all = (free * shared.min(shares) + shares / 2) / shares;
                at += (all - core::mem::replace(&mut given, all)) as f32;
            }
        }
    }
}
fn lean(verts: &mut [ft_draw::Vtx], middle: f32) {
    let y = (middle * 16.) as i32;
    for v in verts {
        v.x += ((y - i32::from(v.y)) / 6) as i16;
    }
}
/// The parts of a line that are printed one after the other: at links, at the word that was found, where the style changes, and
/// letter by letter when the line is spread
pub fn pieces(leaf: &Leaf, row: &Row, word: Option<(usize, usize)>, spread: bool) -> Vec<Range<usize>> {
    let r = &row.bytes;
    let runs = || leaf.runs.iter().filter(|q| q.0.start < r.end && q.0.end > r.start);
    let mut cuts: Vec<usize> = Vec::new();
    for q in leaf.links.iter().filter(|q| q.0.start < r.end && q.0.end > r.start) {
        cuts.extend([q.0.start, q.0.end]);
    }
    cuts.extend(word.iter().flat_map(|w| [w.0, w.1]));
    if spread {
        cuts.extend(leaf.text.get(r.clone()).unwrap_or("").char_indices().map(|c| r.start + c.0));
    }
    // small letters over a word are one piece
    cuts.retain(|at| !runs().any(|q| q.1 == Style::Ruby && q.0.contains(at)));
    cuts.extend(runs().flat_map(|q| [q.0.start, q.0.end]));
    cuts.retain(|at| r.contains(at));
    cuts.extend([r.start, r.end]);
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2).map(|c| c[0]..c[1]).collect()
}
pub fn no_picture(e: Error, w: &Words) -> &'static str {
    w.say(match e {
        Error::NoMemory | Error::TooBig => Pair("너무 큰 그림", "Picture too big"),
        Error::Unsupported(kind) if kind.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) => return kind,
        Error::Unsupported(_) => Pair("지원하지 않는 그림", "Picture not supported"),
        _ => Pair("깨진 그림", "Damaged picture"),
    })
}
/// Why a book, or a part of it, cannot be read
pub fn why(e: Error, w: &Words) -> &'static str {
    w.say(match e {
        Error::Unsupported("password") => Pair("암호가 걸린 책", "Password-protected"),
        // tr: HWP is a Korean kind of document
        Error::Unsupported("distribution copy") => Pair("배포용 문서", "View-only HWP"),
        Error::Unsupported("old HWP") => Pair("옛 한글 문서", "Old HWP document"),
        Error::Unsupported("archive type") => Pair("RAR·7Z는 못 엶", "Can't open RAR or 7Z"),
        Error::Unsupported("split ZIP") => Pair("나뉜 압축 파일", "Split ZIP file"),
        Error::Unsupported("only pictures" | "PDF filter") => Pair("지원하지 않는 그림", "Picture not supported"),
        Error::Unsupported("HUFF/CDIC" | "Palm compression" | "ZIP method") => {
            Pair("지원하지 않는 압축", "Compression not supported")
        }
        Error::Unsupported("no pages" | "no PDF pages") => Pair("빈 책", "Empty book"),
        Error::Unsupported(_) => Pair("지원하지 않는 형식", "Format not supported"),
        Error::TooBig | Error::NoMemory => Pair("너무 큰 책", "Book too big"),
        // tr: the file is no longer on the memory card
        Error::Missing => Pair("카드에 없음", "Not on the card"),
        Error::Io(_) | Error::Stopped => Pair("카드를 읽을 수 없음", "Can't read the card"),
        _ => Pair("깨진 파일", "Damaged file"),
    })
}
