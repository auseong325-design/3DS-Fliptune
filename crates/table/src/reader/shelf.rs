// SPDX-License-Identifier: GPL-3.0-only
//! The crate with the books: backs side by side, folder after folder, and above it the one that was pulled out
use super::{
    find::{self, Book},
    held::Held,
    pics::{fit, Pics},
    print::{sorted, why},
};
use crate::{
    art::reader as art,
    kit::{self, Pen, Ruling, Stock},
    work::Watch,
};
use alloc::{format, string::String, vec::Vec};
use ft_books::Format;
use ft_draw::{Blend, Font, Rect, Rgba, Sprite};
use ft_text::{turn, wrap};
use ft_view::{input::Phase, words::dotted, Intent};

/// The foot of the books, on the lower board
const FOOT: f32 = 178.0;
/// The part of the lower screen that the crate fills
pub const CRATE: Rect = Rect::new(0.0, 0.0, 320.0, 200.0);
/// A chosen book stands out so far.
const OUT: f32 = 11.0;
/// Seconds until a book that was pulled out is looked into
pub const REST: f32 = 0.35;
const BOARD: f32 = 8.0;
/// The width of a folder at least
const LEAST: f32 = 72.0;

/// Colours of cloth and card, as the picture of the material is tinted
const CLOTHS: [u32; 10] =
    [0xB3352F, 0x2F5F92, 0x3F7A52, 0xD9A441, 0x6A4C7C, 0x3D4654, 0xB9653A, 0x4E8790, 0x8C3B52, 0xCDBE9A];
const CARDS: [u32; 8] = [0xF4EEDC, 0xE8D9B0, 0xC9663F, 0x9FB7A8, 0x5D4A78, 0xDDA9A0, 0x4B6C93, 0xE6C35C];
const GOLD: Rgba = Rgba::hex(0xEBD08C);

struct Stand {
    x: f32,
    w: f32,
    /// A book, or the board before the folder that begins with that book
    book: usize,
    board: bool,
}
pub struct Shelf {
    found: find::Shelf,
    walk: Watch,
    failed: bool,
    news: u32,
    pub done: bool,
    pub books: Vec<Book>,
    stands: Vec<Stand>,
    /// Where each folder begins and ends, and its first book
    folders: Vec<(f32, f32, usize)>,
    wide: f32,
    pub chosen: Option<usize>,
    /// Books on their way out and back in
    out: Vec<(usize, f32)>,
    x: f32,
    v: f32,
    to: Option<f32>,
    drag: Option<f32>,
    /// Since the present one was chosen
    pub rest: f32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Nothing,
    Moved,
    /// Another book was pulled out.
    Pulled,
    /// The one that stands out was touched again.
    Open,
}
fn hash(s: &str) -> u32 {
    // the volumes of a series look alike
    let same = s.chars().filter(|c| c.is_alphabetic()).take(8);
    same.fold(0x811C_9DC5u32, |n, c| (n ^ c as u32).wrapping_mul(0x0100_0193)) >> 5
}
/// Bound in cloth, or a paperback?
fn cloth(b: &Book) -> bool {
    matches!(
        &*b.ending().to_ascii_lowercase(),
        "epub" | "mobi" | "azw" | "azw3" | "azw4" | "kfx" | "prc" | "pdf" | "pdb"
    )
}
fn back(b: &Book) -> (&'static Sprite, Rgba) {
    let n = hash(&b.title());
    let of = |list: &[u32]| Rgba::hex(list[n as usize % list.len()]);
    let kb = b.size >> 10;
    if b.is_comic() {
        (&art::COMIC, of(&CLOTHS))
    } else if cloth(b) {
        let thick = [&art::CLOTH24, &art::CLOTH30, &art::CLOTH36, &art::CLOTH44];
        (thick[(kb > 400) as usize + (kb > 2000) as usize + (kb > 12000) as usize], of(&CLOTHS))
    } else {
        let thick = [&art::PAPER18, &art::PAPER24, &art::PAPER30];
        (thick[(kb > 60) as usize + (kb > 600) as usize], of(&CARDS))
    }
}
/// So broad is a folder at least: a common name is not cut on its label.
fn named(folder: &str) -> f32 {
    let name = folder.rsplit('/').next().unwrap_or("");
    let letters = name.chars().map(|c| if c < '\u{1100}' { 7.0 } else { 12.0 });
    (letters.sum::<f32>() + 36.0).clamp(LEAST, 132.0)
}
/// What is printed on a colour so that it can be read
fn print_on(c: Rgba) -> Rgba {
    let [r, g, b, _] = c.0;
    if r as u32 * 3 + g as u32 * 6 + b as u32 > 1500 {
        Rgba::hex(0x3A2E22)
    } else {
        GOLD
    }
}
#[test]
fn a_lost_walk_is_not_an_empty_shelf() {
    let mut out = Vec::new();
    let mut s = Shelf::new(0, &mut out);
    out.clear();
    assert!(s.listen(&[]) && s.done && s.failed);
    assert!(!s.listen(&[]));
}
impl Shelf {
    pub fn new(tongue: usize, out: &mut Vec<Intent>) -> Shelf {
        let (found, walk) = find::walk(tongue, out);
        Shelf {
            found,
            walk: walk.watch(),
            failed: false,
            news: 0,
            done: false,
            books: Vec::new(),
            stands: Vec::new(),
            folders: Vec::new(),
            wide: 0.0,
            chosen: None,
            out: Vec::new(),
            x: 0.0,
            v: 0.0,
            to: None,
            drag: None,
            rest: 0.0,
        }
    }
    pub fn stop(&self) {
        self.walk.stop();
    }
    /// Books that have been found meanwhile. `last`: the ones that were read, the latest first
    pub fn listen(&mut self, last: &[(u64, u8)]) -> bool {
        let Some(new) = self.found.get().and_then(|f| {
            let done = f.done || self.walk.is_over();
            (f.news != self.news || done && !self.done)
                .then(|| (f.news, done, f.books.clone(), f.failed || done && !f.done))
        }) else {
            return false;
        };
        let old = self.chosen.and_then(|i| self.books.get(i)).map(|b| b.path.clone());
        let same = new.2 == self.books;
        (self.news, self.done, self.failed) = (new.0, new.1, new.3);
        if same {
            return true;
        }
        self.books = new.2;
        self.arrange();
        let stays = old.and_then(|p| self.books.iter().position(|b| b.path == p));
        match stays {
            Some(i) => {
                (self.chosen, self.out) = (Some(i), alloc::vec![(i, 1.0)]);
                // it stays under the eye while others arrive before it
                let x = self.place(i).0;
                if x < self.x || x > self.x + 300.0 {
                    self.show(i, true);
                }
            }
            None => {
                let keys: Vec<u64> = self.books.iter().map(Book::key).collect();
                let i = last.iter().find_map(|l| keys.iter().position(|k| *k == l.0));
                self.chosen = None;
                self.out.clear();
                if let Some(i) = i.or((!self.books.is_empty()).then_some(0)) {
                    self.choose(i);
                    self.show(i, true);
                    self.out = alloc::vec![(i, 1.0)];
                }
            }
        }
        true
    }
    fn arrange(&mut self) {
        self.stands.clear();
        self.folders.clear();
        let mut x = 7f32;
        for (i, b) in self.books.iter().enumerate() {
            if i == 0 || self.books[i - 1].folder() != b.folder() {
                if i > 0 {
                    // room for the name of a folder with a single book
                    x = (x + 5.0).max(self.folders.last().unwrap().0 + named(self.books[i - 1].folder()));
                    self.folders.last_mut().unwrap().1 = x;
                    self.stands.push(Stand { x, w: BOARD, book: i, board: true });
                    x += BOARD + 5.0;
                }
                self.folders.push((x, x, i));
            }
            let w = back(b).0.w as f32;
            self.stands.push(Stand { x, w, book: i, board: false });
            x += w + 1.0;
        }
        if let Some(f) = self.folders.last_mut() {
            x = x.max(f.0 + named(self.books[f.2].folder()));
            f.1 = x;
        }
        self.wide = x + 7.0;
    }
    fn place(&self, book: usize) -> (f32, f32) {
        let i = self.stands.partition_point(|s| s.book < book || s.book == book && s.board);
        self.stands.get(i).map_or((0.0, 0.0), |s| (s.x, s.w))
    }
    fn most(&self) -> f32 {
        (self.wide - 320.0).max(0.0)
    }
    /// Moves the crate so that a book is seen.
    fn show(&mut self, book: usize, now: bool) {
        let (x, w) = self.place(book);
        let to = if now { x + w / 2.0 - 160.0 } else { self.x.clamp(x + w - 270.0, x - 50.0) };
        let to = to.clamp(0.0, self.most());
        self.v = 0.0;
        if now {
            (self.x, self.to) = (to, None);
        } else {
            self.to = Some(to);
        }
    }
    fn choose(&mut self, i: usize) {
        self.chosen = Some(i);
        self.rest = 0.0;
        if self.out.iter().all(|o| o.0 != i) {
            self.out.push((i, 0.0));
        }
    }
    /// Pulls one out and shows it.
    pub fn pull(&mut self, i: usize) {
        self.choose(i);
        self.show(i, false);
    }
    pub fn step(&mut self, dt: f32, hand: &kit::Hand) -> Did {
        let mut did = Did::Nothing;
        self.rest += dt;
        let (f, k) = (&hand.finger, hand.keys.again);
        let n = self.books.len();
        if let (Some(now), true) = (self.chosen, n > 0) {
            let step = k.has(kit::Keys::RIGHT) as isize - k.has(kit::Keys::LEFT) as isize;
            let jump = k.has(kit::Keys::DOWN) as isize - k.has(kit::Keys::UP) as isize;
            let mut to = now.saturating_add_signed(step).min(n - 1);
            if jump != 0 {
                let here = self.folders.iter().rposition(|f| f.2 <= now).unwrap_or(0);
                let there =
                    if jump < 0 && self.folders[here].2 < now { here } else { here.saturating_add_signed(jump) };
                to = self.folders.get(there).map_or(n - 1, |f| f.2);
            }
            if to != now {
                self.pull(to);
                did = Did::Pulled;
            }
        }
        match f.phase {
            Phase::Down if CRATE.has(f.at.0, f.at.1) => {
                // the hand stops the crate
                (self.drag, self.v, self.to) = (Some(self.x), 0.0, None);
            }
            Phase::Held => {
                if let (Some(from), true) = (self.drag, f.far > 6.0) {
                    let x = from + f.from.0 - f.at.0;
                    // beyond the end it follows less and less
                    let edge = x.clamp(0.0, self.most());
                    self.x = edge + (x - edge) * 0.35;
                    did = Did::Moved;
                }
            }
            Phase::Up => {
                if self.drag.take().is_some() {
                    if f.far > 6.0 {
                        self.v = -f.speed().0;
                    } else if let Some(i) = self.hit(f.at) {
                        did = if self.chosen == Some(i) {
                            Did::Open
                        } else {
                            self.pull(i);
                            Did::Pulled
                        };
                    }
                }
            }
            _ => {}
        }
        // the book in the hand is soon looked into
        if (self.moves(dt) || self.rest - dt <= REST) && did == Did::Nothing {
            did = Did::Moved;
        }
        did
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<usize> {
        if !CRATE.has(x, y) {
            return None;
        }
        let x = x + self.x;
        let near = |s: &&Stand| (s.x + s.w / 2.0 - x).abs() - s.w / 2.0;
        let books = self.stands.iter().filter(|s| !s.board);
        let s = books.min_by(|a, b| near(a).total_cmp(&near(b)))?;
        (near(&s) < 12.0).then_some(s.book)
    }
    fn moves(&mut self, dt: f32) -> bool {
        let mut moves = false;
        for o in &mut self.out {
            let to = (self.chosen == Some(o.0)) as u8 as f32;
            moves |= kit::toward(&mut o.1, to, dt, 0.16);
        }
        let chosen = self.chosen;
        self.out.retain(|o| o.1 > 0.0 || chosen == Some(o.0));
        if self.drag.is_some() {
            return moves;
        }
        if let Some(to) = self.to {
            self.x += (to - self.x) * (dt * 14.0).min(1.0);
            if (to - self.x).abs() < 0.5 {
                (self.x, self.to) = (to, None);
            }
            return true;
        }
        let edge = self.x.clamp(0.0, self.most());
        if self.x != edge {
            // back from beyond the end
            self.v = 0.0;
            self.x += (edge - self.x) * (dt * 16.0).min(1.0);
            if (edge - self.x).abs() < 0.5 {
                self.x = edge;
            }
            return true;
        }
        if self.v != 0.0 {
            self.x += self.v * dt;
            self.v -= self.v * (dt * 3.2).min(1.0);
            if self.v.abs() < 12.0 {
                self.v = 0.0;
            }
            return true;
        }
        moves
    }
    pub fn bottom(&self, p: &mut Pen, read: &[(u64, u8)]) {
        let x = libm::roundf(self.x);
        wood(p, x, (0.0, 200.0));
        let first = self.stands.partition_point(|s| s.x + s.w < x);
        for s in self.stands[first..].iter().take_while(|s| s.x < x + 320.0) {
            let left = s.x - x;
            if s.board {
                // a board on edge: the wood of the upper one, stood up
                let at = [(left, 14.0), (left + s.w, 14.0), (left, FOOT), (left + s.w, FOOT)];
                let uv = [(30.0, 3.0), (30.0, 12.0), (194.0, 3.0), (194.0, 12.0)];
                let (a, b) = (Rgba::hex(0xF2E6D6), Rgba::hex(0xB49C80));
                p.l.quad(art::CRATE, Blend::Alpha, at, uv, [a, b, a, b], [0.0; 4]);
                p.l.shade(Rect::new(left + s.w, 16.0, 5.0, FOOT - 16.0), SHADOW, SHADOW, 0.0);
                continue;
            }
            let Some(b) = self.books.get(s.book) else { continue };
            let out = self.out.iter().find(|o| o.0 == s.book).map_or(0.0, |o| kit::ease(o.1));
            book_back(
                p,
                b,
                left,
                FOOT - libm::roundf(out * OUT),
                out,
                read.iter().find(|r| r.0 == b.key()).map(|r| r.1),
            );
        }
        wood(p, x, (FOOT, 200.0));
        // the folder's name stays in sight as long as one of its books does
        for (i, &(a, b, book)) in self.folders.iter().enumerate() {
            if b < x || a > x + 320.0 {
                continue;
            }
            let folder = self.books.get(book).map_or("", |b| b.folder());
            let name = match folder.rsplit('/').next() {
                Some(n) if !n.is_empty() => n,
                _ => p.tr("카드", "Card"),
            };
            let most = (b - a - 6.0).clamp(64.0, 170.0);
            let w = (p.t.width(p.font(), name) as f32 + 26.0).clamp(64.0, most);
            // the end of its folder pushes it out
            let left = (a - x).max(0.0).min(b - x - w - 6.0) + 4.0;
            let mx = libm::roundf(left + w / 2.0);
            kit::label(p, (mx, 189.0), most, name, if i % 2 == 0 { 0.008 } else { -0.01 });
        }
        // the list of last time comes in a moment: nobody reads a word that stands there for so short a time
        if self.books.is_empty() && (self.done || self.rest > REST) {
            let s = if self.failed {
                p.tr("카드를 읽을 수 없음", "Can't read the card")
            } else if self.done {
                p.tr("책 없음", "No books")
            } else {
                p.tr("찾는 중", "Searching")
            };
            kit::label(p, (160.0, 100.0), 200.0, s, -0.015);
        }
    }
    /// The chosen one as it lies on the desk, and a slip with what is known about it
    pub fn top(&self, p: &mut Pen, h: Option<&Held>, pics: &Pics, read: Option<u8>, away: f32) {
        let Some(b) = self.chosen.and_then(|i| self.books.get(i)) else { return };
        let h = h.filter(|h| h.book == *b);
        let name = h.map_or_else(|| b.title(), |h| h.title());
        let (x, y) = (36.0, 13.0 + away);
        let c = back(b).1;
        cover(p, (x, y), c, &name, h, pics);
        if let Some(r) = read.filter(|&r| r > 0) {
            // it hangs out of the pages as far down as one has read
            let w = 7.0;
            let long = 10.0 + r.min(100) as f32 * 0.08;
            p.l.nine(&art::RIBBON, Rect::new(x + 108.0, y + 205.0, w, long), Rgba::WHITE, 0.0);
        }
        slip(p, b, &name, h, read, away);
    }
}
const SHADOW: Rgba = Rgba([20, 10, 4, 90]);
/// The crate between two rows, moved by `x`
fn wood(p: &mut Pen, x: f32, (a, b): (f32, f32)) {
    let u = x % 256.0;
    let at = [(0.0, a), (320.0, a), (0.0, b), (320.0, b)];
    p.l.quad(
        art::CRATE,
        Blend::Solid,
        at,
        [(u, a), (u + 320.0, a), (u, b), (u + 320.0, b)],
        [Rgba::WHITE; 4],
        [0.0; 4],
    );
}
/// Letters that are stacked on a back rather than laid on their side
fn stacked(s: &str) -> bool {
    s.chars().any(|c| ('\u{1100}'..'\u{1200}').contains(&c) || ('\u{2E80}'..'\u{D7B0}').contains(&c))
}
fn book_back(p: &mut Pen, b: &Book, x: f32, foot: f32, out: f32, read: Option<u8>) {
    let (s, c) = back(b);
    let (w, h) = s.size();
    let y = foot - h;
    if out > 0.0 {
        // it stands out over its neighbours
        p.l.rect(Rect::new(x - 2.0, y + 3.0, w + 5.0, h - 3.0), SHADOW.fade(out), 0.0);
    }
    if read.is_some_and(|r| r > 0 && r < 100) {
        // the ribbon looks out at the foot
        p.l.nine(&art::RIBBON, Rect::new(x + w / 2.0 - 3.0, foot - 4.0, 7.0, 17.0), Rgba::WHITE, 0.0);
    }
    p.l.sprite(s, x, y, c, 0.0);
    let ink = print_on(c);
    let name = b.title();
    // on cloth between the cords
    let (from, to) = if h == 154.0 { (y + 25.0, foot - 24.0) } else { (y + 8.0, foot - 8.0) };
    // the number of the volume stays, whatever else has to be cut
    let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    // four are a year
    let (title, volume) = name.split_at(name.len() - if digits < name.len() && digits < 4 { digits } else { 0 });
    let title = title.trim_end_matches([' ', '-', '#', '.', '(', '[']);
    let f = if w < 20.0 { Font::Small } else { Font::Body };
    let mut to = to;
    if !volume.is_empty() {
        let f = if p.t.width(f, volume) as f32 > w - 6.0 { Font::Small } else { f };
        let v = p.t.width(f, volume) as f32;
        to -= p.t.line(f).1 as f32 + 2.0;
        p.t.draw(p.l, f, x + libm::floorf((w - v) / 2.0), to, ink, volume);
        to -= 4.0;
    }
    let fits = |f: Font| tall(p, f, title, w) <= to - from + 2.0;
    // a long one lies on its side when there is room for two lines of it
    if stacked(title) && (fits(Font::Small) || w < 2.0 * p.t.line(Font::Small).0 as f32 + 4.0) {
        let f = if fits(f) { f } else { Font::Small };
        let orders = p.l.cmds.len();
        upright(p, f, title, x, w, (from, to), ink);
        sorted(p.l, orders);
        return;
    }
    // two lines on a broad back, smaller letters on a narrow one
    let room = to - from;
    let fits = |f: Font| p.t.width(f, title) as f32 <= room;
    let two = !fits(f) && w >= 2.0 * p.t.line(f).0 as f32 + 4.0;
    let f = if !two && !fits(f) { Font::Small } else { f };
    let high = p.t.line(f).0 as f32;
    let two = !fits(f) && w >= 2.0 * high + 4.0;
    let lines: Vec<String> = if two {
        let cut = wrap::title(title, &|c| p.t.letter(f, c), room as i32, 2);
        let last = cut.len().saturating_sub(1);
        let piece = |(i, r): (usize, &core::ops::Range<usize>)| {
            kit::fitting(p.t, f, &turn::line(title, r.start..if i == last { title.len() } else { r.end }), room)
                .into_owned()
        };
        cut.iter().enumerate().map(piece).collect()
    } else {
        alloc::vec![kit::fitting(p.t, f, title, room).into_owned()]
    };
    let all = lines.len() as f32 * high;
    for (i, s) in lines.iter().enumerate() {
        let right = x + libm::floorf(w / 2.0 + all / 2.0) - i as f32 * high;
        p.write(f, (right, from), core::f32::consts::FRAC_PI_2, ink, s);
    }
}
const BLANK: f32 = 5.0;
/// What stands side by side on a back: one letter, a number, a short Latin word
fn group(p: &Pen, f: Font, s: &str, w: f32) -> usize {
    let one = s.chars().next().map_or(0, char::len_utf8);
    let small = |c: char| c.is_ascii_alphanumeric();
    if !s.starts_with(small) {
        return one;
    }
    let n = s.find(|c| !small(c)).unwrap_or(s.len());
    if p.t.width(f, &s[..n]) as f32 > w - 4.0 {
        one
    } else {
        n
    }
}
fn step_of(p: &Pen, f: Font) -> f32 {
    p.t.line(f).1 as f32 + 2.0
}
/// How long a title is with its letters one under the other
fn tall(p: &Pen, f: Font, mut s: &str, w: f32) -> f32 {
    let mut y = 0.0;
    while !s.is_empty() {
        y += if s.starts_with(' ') { BLANK } else { step_of(p, f) };
        s = &s[group(p, f, s, w)..];
    }
    y
}
/// One letter under the other
fn upright(p: &mut Pen, f: Font, mut s: &str, x: f32, w: f32, (from, to): (f32, f32), ink: Rgba) {
    let step = step_of(p, f);
    let mut y = from;
    while !s.is_empty() {
        let part = &s[..group(p, f, s, w)];
        s = &s[part.len()..];
        if part == " " {
            y += BLANK;
            continue;
        }
        if y + step > to + 2.0 || y + 2.0 * step > to + 2.0 && !s.trim().is_empty() {
            // there is more
            let mx = x + libm::floorf(w / 2.0);
            for i in 0..3 {
                p.l.rect(Rect::new(mx - 1.0, y + 3.0 + i as f32 * 4.0, 2.0, 2.0), ink, 0.0);
            }
            return;
        }
        let wide = p.t.width(f, part) as f32;
        p.t.draw(p.l, f, x + libm::ceilf((w - wide) / 2.0), y, ink, part);
        y += step;
    }
}
fn cover(p: &mut Pen, (x, y): (f32, f32), c: Rgba, name: &str, h: Option<&Held>, pics: &Pics) {
    kit::shadow(p, Rect::new(x, y, 152.0, 212.0), 3.0);
    // the picture of the material is darker than the colour it is given, and there is more light than in the crate
    let lit = |v: u8| (v as u32 * 6 / 5).min(255) as u8;
    let tint = Rgba([lit(c.0[0]), lit(c.0[1]), lit(c.0[2]), 255]);
    p.l.sprite(&art::BOARDS, x, y, tint, 0.0);
    p.l.sprite(&art::PAGES, x, y + 190.0, Rgba::WHITE, 0.0);
    let id = h.and_then(|h| h.info.as_ref()?.cover);
    let picture = id.and_then(|id| pics.get(id));
    let shows = id.map_or(0.0, |id| pics.over(id));
    if shows < 1.0 {
        gilt(p, (x, y), print_on(c), name);
    }
    if let Some(s) = picture {
        // pasted on the board; a little is cut off when its shape is another one
        let at = Rect::new(x + 4.0, y + 3.0, 144.0, 184.0);
        let (sw, sh) = (s.w as f32, s.h as f32);
        let k = (at.w / sw).max(at.h / sh);
        let (u, v) = ((sw - at.w / k) / 2.0, (sh - at.h / k) / 2.0);
        let uv = [(u, v), (sw - u, v), (u, sh - v), (sw - u, sh - v)];
        let to = [(at.x, at.y), (at.x + at.w, at.y), (at.x, at.y + at.h), (at.x + at.w, at.y + at.h)];
        p.l.quad(s.tex, Blend::Alpha, to, uv, [Rgba::WHITE.fade(shows); 4], [0.0; 4]);
        // the joint, and the light from the upper left
        p.l.rect(Rect::new(at.x + 9.0, at.y, 1.0, at.h), Rgba([0, 0, 0, 70]).fade(shows), 0.0);
        p.l.rect(Rect::new(at.x + 10.0, at.y, 1.0, at.h), Rgba([255, 255, 255, 50]).fade(shows), 0.0);
        p.l.rect(Rect::new(at.x, at.y, at.w, 1.0), Rgba([255, 255, 255, 80]).fade(shows), 0.0);
        p.l.rect(Rect::new(at.x, at.y + at.h - 1.0, at.w, 1.0), Rgba([0, 0, 0, 60]).fade(shows), 0.0);
    }
}
/// The title in gold on the boards
fn gilt(p: &mut Pen, (x, y): (f32, f32), ink: Rgba, name: &str) {
    p.l.sprite(&art::GILT, x + 4.0, y + 3.0, ink, 0.0);
    // the title in the frame, over the ornament
    let (left, room) = (x + 35.0, 100.0);
    let mut f = Font::Title;
    let mut lines = wrap::title(name, &|c| p.t.letter(f, c), room as i32, 5);
    if lines.len() > 4 || wrap::broken(name, &lines) > 0 {
        f = Font::Body;
        lines = wrap::title(name, &|c| p.t.letter(f, c), room as i32, 6);
    }
    let step = p.t.line(f).0 as f32 + 2.0;
    let top = y + 76.0 - lines.len() as f32 * step / 2.0;
    let last = lines.len().saturating_sub(1);
    for (i, r) in lines.iter().enumerate() {
        let part = turn::line(name, r.start..if i == last { name.len() } else { r.end });
        let s = kit::fitting(p.t, f, &part, room);
        let w = p.t.width(f, &s) as f32;
        p.t.draw(p.l, f, left + libm::floorf((room - w) / 2.0), libm::roundf(top) + i as f32 * step, ink, &s);
    }
}
/// Name, author, kind and size, how far it was read, and why it cannot be
fn slip(p: &mut Pen, b: &Book, name: &str, h: Option<&Held>, read: Option<u8>, away: f32) {
    let (x, w) = (214.0, 166.0);
    let f = Font::Title;
    let room = w - 28.0;
    let mut lines = wrap::title(name, &|c| p.t.letter(f, c), room as i32, 5);
    let info = h.and_then(|h| h.info.as_ref());
    let author = info.map_or("", |i| i.author.trim());
    let bad = h.and_then(|h| h.failed);
    let step = p.t.line(f).0 as f32 + 3.0;
    let line = p.t.line(Font::Body).0 as f32 + 4.0;
    lines.truncate(5);
    let high = 26.0 + lines.len() as f32 * step + if author.is_empty() { 0.0 } else { line } + 8.0 + line * 2.0;
    let y = libm::floorf((226.0 - high) / 2.0) + away;
    kit::paper(p, Rect::new(x, y, w, high), Stock::White, Ruling::Plain, 0.0);
    p.turn(2.0 * x + w);
    let mut down = y + 13.0;
    let last = lines.len().saturating_sub(1);
    for (i, r) in lines.iter().enumerate() {
        let part = turn::line(name, r.start..if i == last { name.len() } else { r.end });
        let s = kit::fitting(p.t, f, &part, room);
        p.t.draw(p.l, f, x + 14.0, down, kit::INK, &s);
        down += step;
    }
    if !author.is_empty() {
        let s = kit::fitting(p.t, Font::Body, author, room);
        p.t.draw(p.l, Font::Body, x + 14.0, down, kit::INK, &s);
        down += line;
    }
    down += 4.0;
    p.l.rect(Rect::new(x + 14.0, down, 24.0, 1.0), kit::FAINT.fade(0.7), 0.0);
    down += 6.0;
    let kind = b.ending().to_uppercase();
    let size = match b.size {
        s if s >= 1 << 20 => kit::megabytes(p.words, (s as u64 * 10 >> 20) as u32),
        s => kit::kilobytes(p.words, (s as u64 >> 10).max(1)),
    };
    let mut s = if bad.is_some() { size } else { format!("{kind} · {size}") };
    if let Some(i) = info.filter(|i| matches!(i.format, Format::Comic | Format::Pdf)) {
        let n = i.lengths.len();
        s = {
            // tr: how many pages the book has
            dotted(&[kind.clone(), p.words.trn("{0}쪽", "{0} page|{0} pages", n as u32)])
        };
    }
    p.t.draw(p.l, Font::Body, x + 14.0, down, kit::FAINT, &s);
    down += line;
    let (s, ink) = match (bad, read) {
        (Some(e), _) => (
            if matches!(e, ft_base::Error::Io(_) | ft_base::Error::Missing | ft_base::Error::NoMemory) {
                String::from(why(e, p.words))
            } else {
                kind
            },
            kit::RED,
        ),
        (None, Some(r)) => (format!("{r}%"), kit::INK),
        // tr: a book that nobody has begun to read
        (None, None) => (String::from(p.tr("새 책", "New")), kit::FAINT),
    };
    p.t.draw(p.l, Font::Body, x + 14.0, down, ink, &s);
    p.turn_back();
}
/// How large the picture of the cover is asked for
pub fn cover_size() -> (u16, u16) {
    let at = fit((144, 230), Rect::new(0.0, 0.0, 144.0, 230.0));
    (at.w as u16, at.h as u16)
}
