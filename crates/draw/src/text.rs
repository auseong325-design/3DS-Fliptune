// SPDX-License-Identifier: MIT
//! Letters. Fonts are bitmaps in files (`tools/font.py`); letters are put on pages of the picture chip when they are first
//! needed and stay there until the room is wanted. A frame never loses a letter it has already drawn.
//!
//! # Pages
//!
//! 256x256 points, opacity only, **A8 on the chip**: 64 KB each. The fonts have 16 steps, so A4 would do, but there two points
//! share a byte, and a letter could not be put in without a look at its neighbour. A page consists of shelves, a shelf of equal
//! cells, and a cell holds one letter with at least one clear point on every side. Two pages are used freely, then letters give
//! way that were not drawn for the longest time (see `lost`), and only when a single frame needs more a page is added.
//!
//! # Files
//!
//! Least significant byte first. The parts follow each other without gaps:
//!
//! | bytes | |
//! |---|---|
//! | 20 | `FTF1`, u8 from line to line, u8 from the top of a line to the foot of its letters, u8 to the head of `가`, u8 1 for a smooth font, u16 pages, u16 shapes, u32 letters, u32 length of the file |
//! | 256 | for the upper byte of a character: number of its page of codes, from 1, or 0 |
//! | 44 a page | u16 number of the first letter, u16 0, 8 x u8 how many letters come before each word, 8 x u32 one bit for every character there is |
//! | 4096 | odds: how often of 256 the answer is no |
//! | 6 a shape | u8 width and height, i8 place of its top left corner from the start and the top of the line, u8 to the next letter, u8 0 |
//! | 4 for 16 letters | u32 where the code of every 16th letter begins |
//! | 2 a letter | u16 shape |
//! | 1 a letter | u8 length of the code |
//! | the rest | the codes |
//!
//! Letter 0 is the box for a font that lacks even the sign for what no font has, `〓`. The code of a letter answers yes-no questions for its points, row by row, through
//! a range coder with fixed odds (`Answers`); the points around a point say which odds. That halves the files.
//!
//! # Second files
//!
//! What the first files lack (rare Chinese characters, in the hand nearly all of them, other scripts and rare syllables) is in
//! `more-<size>.ftf`, too much to be kept in memory. Only its head is, 8 to 25 KB; the letters are asked for in blocks of 128 when
//! a line needs them (`wants`) and come some frames later (`give`). What the program itself writes is always in the first files.
//! Until then a letter is an empty place of the right width. Blocks are thrown away when they are more than
//! `ROOM` together: the letters drawn from them stay on their pages. The common characters lie together in the first blocks.
//!
//! | bytes | |
//! |---|---|
//! | 20 | `FTM1`, u32 length of the head, u16 pages, u16 widths, u16 letters beyond U+FFFF, u16 blocks, u32 letters |
//! | 40 a page | u16 upper byte of its characters, u16 number of the first letter, u16 how far the next letter is, or 256 + place in the widths, u16 0, 8 x u32 one bit for every character there is |
//! | 4 for each | u32 characters beyond U+FFFF, rising; on the pages they have the codes from U+E100 on |
//! | 4 a block and 4 | u32 where each block begins, and the end of the file |
//! | the rest | widths, one byte a letter |
//!
//! There may be several pages for the same upper byte. A block: u8 shapes, u8 letters, 4 bytes a shape (width, height, place),
//! two bytes a letter (shape, length of the code), the codes. The odds are those of the first file.
//!
//! # What it costs
//!
//! Counted in QEMU for an ARM11: 155 instructions for a letter that is on a page, 150 more when it has to be cut to a width, 40
//! more when it is placed from the right or in the middle. A letter that is not on a page yet: 8,000, of the smooth font 25,000.
//! So 300 letters are about 0.3 to 0.5 ms on the console, and 100 new ones once 4 ms (estimated).
use crate::near::{near, NOWHERE};
use crate::{list::fix, Blend, Fill, List, Rect, Rgba, Tex, Upload, Vtx};
use alloc::{boxed::Box, string::String, sync::Arc, vec, vec::Vec};
use core::{cell::RefCell, ops::Range};
use ft_base::spent::{self, Part};
use ft_base::{Error, Rd, Res};
use ft_text::{marks, turn};

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Font {
    /// Galmuri 9: the smallest, for numbers and notes
    Small,
    /// Galmuri 11: lists, buttons
    Body,
    /// Galmuri 11 Bold
    Bold,
    /// Galmuri 14: titles
    Title,
    /// Nanum Pen, smooth, 22 points high: handwriting on labels and paper
    Pen,
    /// `Small` with every point twice as wide and high, 18 points: one step above `Title`, for who has chosen large letters
    SmallTwice,
    /// `Body` likewise, 22 points
    BodyTwice,
}
/// So many have a file. The others are made of these.
pub const FONTS: usize = 5;
impl Font {
    /// The font whose file it is, and whether its points are drawn twice as large
    fn file(self) -> (Font, bool) {
        match self {
            Font::SmallTwice => (Font::Small, true),
            Font::BodyTwice => (Font::Body, true),
            f => (f, false),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Left,
    Middle,
    Right,
}
impl Align {
    /// On a thing that is turned round (`List::turn`)
    pub fn turned(self) -> Align {
        match self {
            Align::Left => Align::Right,
            Align::Middle => Align::Middle,
            Align::Right => Align::Left,
        }
    }
}

/// Which of 256 characters a font has, and the number of the first
struct Codes {
    first: u16,
    before: [u8; 8],
    bits: [u32; 8],
}
#[derive(Clone, Copy, Default)]
struct Shape {
    w: u8,
    h: u8,
    x: i8,
    y: i8,
    step: u8,
}
/// A font file, looked through once. The large tables stay in `data`, at these places.
struct Face {
    data: Vec<u8>,
    line: u8,
    foot: u8,
    head: u8,
    smooth: bool,
    codes: Vec<Codes>,
    shapes: Vec<Shape>,
    odds: usize,
    starts: usize,
    shape: usize,
    length: usize,
    code: usize,
}
const PAGE_OF: usize = 20;
const ODDS: usize = 4096;
/// No letter is larger: 28 points and one between neighbours
const MOST: u8 = 28;

impl Face {
    fn parse(data: Vec<u8>) -> Res<Face> {
        let mut r = Rd::new(&data);
        if r.take(4)? != b"FTF1" {
            return Err(Error::Bad("font"));
        }
        let [line, foot, head, smooth] = r.array()?;
        let (pages, shapes, letters) = (r.u16le()? as usize, r.u16le()? as usize, r.u32le()? as usize);
        if r.u32le()? as usize != data.len() || letters == 0 || letters > 0xFFFF {
            return Err(Error::Bad("font"));
        }
        let page_of = r.take(256)?;
        let codes = (0..pages)
            .map(|_| {
                let first = r.u16le()?;
                r.skip(2)?;
                let before = r.array()?;
                let mut bits = [0; 8];
                for b in &mut bits {
                    *b = r.u32le()?;
                }
                Ok(Codes { first, before, bits })
            })
            .collect::<Res<Vec<_>>>()?;
        if page_of.iter().any(|&p| p as usize > pages) {
            return Err(Error::Bad("font"));
        }
        let odds = r.at;
        r.skip(ODDS)?;
        let shapes = (0..shapes)
            .map(|_| {
                let [w, h, x, y, step, _] = r.array()?;
                Ok(Shape { w: w.min(MOST), h: h.min(MOST), x: x as i8, y: y as i8, step })
            })
            .collect::<Res<Vec<_>>>()?;
        let starts = r.at;
        r.skip(letters.div_ceil(16) * 4)?;
        let shape = r.at;
        r.skip(letters * 2)?;
        let length = r.at;
        r.skip(letters)?;
        let code = r.at;
        Ok(Face { line, foot, head, smooth: smooth != 0, codes, shapes, odds, starts, shape, length, code, data })
    }
    /// Number of a letter, 0 when the font lacks it
    fn find(&self, c: char) -> usize {
        let c = c as usize;
        if c > 0xFFFF {
            return 0;
        }
        let Some(p) = self.codes.get((self.data[PAGE_OF + (c >> 8)] as usize).wrapping_sub(1)) else { return 0 };
        let (word, bit) = (c >> 5 & 7, c & 31);
        if p.bits[word] >> bit & 1 == 0 {
            return 0;
        }
        p.first as usize + p.before[word] as usize + (p.bits[word] & ((1 << bit) - 1)).count_ones() as usize
    }
    fn shape(&self, n: usize) -> Shape {
        let at = self.shape + 2 * n;
        match self.data.get(at..at + 2) {
            Some(&[a, b]) => self.shapes.get(a as usize | (b as usize) << 8).copied().unwrap_or_default(),
            _ => Shape::default(),
        }
    }
    /// The points of a letter, 0 to 255, into rows that are `wide` apart. Whatever is in the file, only the shape is written to.
    fn paint(&self, n: usize, wide: usize, out: &mut [u8]) {
        let word = |at: usize| self.data.get(at..at + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        let lengths = self.data.get(self.length + n / 16 * 16..self.length + n).unwrap_or(&[]);
        let from =
            self.code + word(self.starts + n / 16 * 4) as usize + lengths.iter().map(|&l| l as usize).sum::<usize>();
        let len = self.data.get(self.length + n).map_or(0, |&l| l as usize);
        self.points(self.shape(n), self.data.get(from..from + len).unwrap_or(&[]), wide, out);
    }
    fn points(&self, s: Shape, code: &[u8], wide: usize, out: &mut [u8]) {
        let Some(odds) = self.data[self.odds..].first_chunk() else { return };
        let (a, rows) =
            (Answers::new(code, odds), out.chunks_mut(wide).take(s.h as usize).map(|r| &mut r[..s.w as usize]));
        if self.smooth {
            smooth(a, rows);
        } else {
            plain(a, rows);
        }
    }
}

/// The head of a second file
struct More {
    pages: Vec<Page>,
    /// Characters beyond U+FFFF
    far: Vec<u32>,
    /// Where the blocks begin, and the end
    blocks: Vec<u32>,
    widths: Vec<u8>,
}
struct Page {
    high: u16,
    first: u16,
    step: u16,
    bits: [u32; 8],
}
/// Letters in a block
const BLOCK: usize = 128;
/// Bytes of blocks that are kept
const ROOM: usize = 64 << 10;
const FAR: u32 = 0xE100;
impl More {
    fn parse(data: &[u8]) -> Res<More> {
        let mut r = Rd::new(data);
        if r.take(4)? != b"FTM1" || r.u32le()? as usize != data.len() {
            return Err(Error::Bad("font"));
        }
        let (pages, widths, far) = (r.u16le()?, r.u16le()? as usize, r.u16le()?);
        let (blocks, _) = (r.u16le()?, r.u32le()?);
        let pages = (0..pages)
            .map(|_| {
                let (high, first, step) = (r.u16le()?, r.u16le()?, r.u16le()?);
                r.skip(2)?;
                let mut bits = [0; 8];
                for b in &mut bits {
                    *b = r.u32le()?;
                }
                Ok(Page { high, first, step, bits })
            })
            .collect::<Res<_>>()?;
        let far = (0..far).map(|_| r.u32le()).collect::<Res<_>>()?;
        let blocks = (0..=blocks).map(|_| r.u32le()).collect::<Res<_>>()?;
        Ok(More { pages, far, blocks, widths: r.take(widths)?.to_vec() })
    }
    /// Number of a letter, and how far the next one is
    fn find(&self, c: char) -> Option<(usize, u8)> {
        let mut c = c as u32;
        if c > 0xFFFF {
            c = FAR + self.far.binary_search(&c).ok()? as u32;
        }
        let (word, bit) = ((c >> 5 & 7) as usize, c & 31);
        let p = self.pages.iter().find(|p| p.high as u32 == c >> 8 && p.bits[word] >> bit & 1 != 0)?;
        let before = p.bits[..word].iter().map(|b| b.count_ones()).sum::<u32>();
        let n = (before + (p.bits[word] & ((1 << bit) - 1)).count_ones()) as usize;
        let step = match p.step {
            s @ 0..256 => s as u8,
            s => self.widths.get(s as usize - 256 + n).copied()?,
        };
        Some((p.first as usize + n, step))
    }
}
/// A part of a second file: its font, its number there, and where its bytes are
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Need {
    pub font: Font,
    pub block: u16,
    pub at: u32,
    pub len: u32,
}
// A doubled body normally maps to Body before requesting a block, so this file id is free.
// Its FTM1 header holds smooth odds in place of widths: advances always come from the original face.
const BOOK: Font = Font::BodyTwice;
const DIRECTORY: Need = Need { font: BOOK, block: u16::MAX, at: 0, len: 18432 };
const SERIF: u32 = 1 << 25;
impl Need {
    pub fn is_batang(self) -> bool {
        self.font == BOOK
    }
}
struct Block {
    font: Font,
    number: u16,
    /// The frame that took a letter from it last
    used: u16,
    /// Empty: it cannot be had
    data: Vec<u8>,
}
impl Block {
    /// Shape and code of a letter. What a damaged file leaves out is an empty letter.
    fn letter(&self, i: usize, step: u8) -> (Shape, &[u8]) {
        let d = &self.data;
        let get = || {
            let (&[shapes, letters], rest) = d.split_first_chunk()?;
            let (shapes, rest) = rest.split_at_checked(4 * shapes as usize)?;
            let (letters, codes) = rest.split_at_checked(2 * letters as usize)?;
            let (&[shape, len], before) = letters.get(..2 * i + 2)?.split_last_chunk().map(|(b, l)| (l, b))?;
            let &[w, h, x, y] = shapes.as_chunks().0.get(shape as usize)?;
            let from = before.iter().skip(1).step_by(2).map(|&l| l as usize).sum::<usize>();
            let s = Shape { w: w.min(MOST), h: h.min(MOST), x: x as i8, y: y as i8, step };
            Some((s, codes.get(from..from + len as usize)?))
        };
        get().unwrap_or((Shape { step, ..Shape::default() }, &[]))
    }
}
/// Where a letter comes from
#[derive(Clone, Copy)]
enum From {
    First(usize),
    /// A block that is here, and the place in it
    Second(usize, usize),
    /// Not here yet
    Nowhere(Need),
}
struct Found {
    face: Font,
    from: From,
    /// As it is drawn, and whether that is a column wider than its picture
    shape: Shape,
    bold: bool,
}

/// The decoder: every answer has cut a share out of a range of 32 bits.
struct Answers<'a> {
    code: core::slice::Iter<'a, u8>,
    odds: &'a [u8; ODDS],
    at: u32,
    size: u32,
}
impl<'a> Answers<'a> {
    fn new(code: &'a [u8], odds: &'a [u8; ODDS]) -> Self {
        let mut a = Answers { code: code.iter(), odds, at: 0, size: u32::MAX };
        for _ in 0..4 {
            a.at = a.at << 8 | a.byte();
        }
        a
    }
    #[inline(always)]
    fn byte(&mut self) -> u32 {
        self.code.next().copied().unwrap_or(0) as u32
    }
    /// Always inline: the state then stays in registers while a letter is painted.
    #[inline(always)]
    fn ask(&mut self, about: u32) -> bool {
        let no = (self.size >> 8) * self.odds[about as usize % ODDS] as u32;
        let yes = self.at >= no;
        if yes {
            self.at -= no;
            self.size -= no;
        } else {
            self.size = no;
        }
        while self.size < 1 << 24 {
            self.at = self.at << 8 | self.byte();
            self.size <<= 8;
        }
        yes
    }
}

/// A point depends on three to its left, then five, three and one in the rows above.
/// Keep each of the last three rows in one word, with its leftmost point in bit 31.
fn plain<'a>(mut a: Answers, rows: impl Iterator<Item = &'a mut [u8]>) {
    let (mut one, mut two, mut three) = (0u32, 0u32, 0u32);
    for row in rows {
        let (mut above, mut over, mut back) = (one >> 2, two >> 1, three);
        let width = row.len() as u32;
        let mut left = 0u32;
        for out in row {
            // The same twelve neighbours as tools/font.py, with zeros outside the letter.
            let about = (left & 7) | (above >> 24 & 0xf8) | (over >> 21 & 0x700) | (back >> 20 & 0x800);
            let ink = a.ask(about);
            *out = if ink { 255 } else { 0 };
            left = left << 1 | ink as u32;
            above <<= 1;
            over <<= 1;
            back <<= 1;
        }
        (one, two, three) = (left.rotate_right(width), one, two);
    }
}
/// Points of the smooth font: 0, 15, or 1 to 14 from the highest bit down. The odds depend on how dark the points above to the
/// right, above, above to the left and to the left are, in four classes, two bits each.
fn smooth<'a>(mut a: Answers, rows: impl Iterator<Item = &'a mut [u8]>) {
    const DARK: [u8; 16] = [0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3];
    // The row above, one place to the right
    let mut dark = [0u8; 32];
    for row in rows {
        let (mut above, mut left) = (dark[1] as u32, 0);
        for (x, out) in row.iter_mut().enumerate().take(MOST as usize) {
            above = (above << 2 | dark[x + 2] as u32) & 63;
            let about = (above | left << 6) << 4;
            let mut v = 0;
            if a.ask(about) {
                v = 15;
                if !a.ask(about + 8) {
                    v = 1;
                    while v < 8 {
                        v = 2 * v + a.ask(about + v) as u32;
                    }
                    // Nothing is left to ask about 1 and 14
                    v = match v {
                        8 => 1,
                        15 => 14,
                        _ => 2 * v + a.ask(about + v) as u32 - 16,
                    };
                }
            }
            *out = 17 * v as u8;
            left = DARK[v as usize & 15] as u32;
            dark[x + 1] = left as u8;
        }
    }
}

/// A letter on a page. 16 bytes, two to a cache line.
#[derive(Clone, Copy, Default)]
struct Cell {
    /// Font and character
    key: u32,
    /// The next one with the same place in `heads`, or the next free one of the same size
    next: u16,
    /// The frame that drew it last
    used: u16,
    u: u8,
    v: u8,
    shape: Shape,
    /// Page, and the size in `SIZES` times 8
    place: u8,
}
impl Cell {
    fn page(&self) -> Tex {
        Tex::letters(self.place as u16 & 7)
    }
}
/// The key of a letter and its place in `heads`
fn key(f: Font, c: char, twice: bool) -> (u32, usize) {
    let key = (twice as u32) << 24 | (f as u32) << 21 | c as u32;
    (key, (key.wrapping_mul(0x9E37_79B1) >> (32 - HEADS.ilog2())) as usize)
}
/// From the top of a line to about its middle
const MIDDLE: f32 = 7.0;
const NONE: u16 = u16::MAX;
const FREE: u32 = u32::MAX;
/// Sizes of cells, small ones first: the first that holds a letter with its clear edge is taken
const SIZES: [(u8, u8); 9] =
    [(8, 12), (12, 12), (10, 16), (16, 16), (25, 13), (13, 22), (18, 22), (22, 25), (MOST + 1, MOST + 1)];
/// In `place` of a letter without points, which needs no cell on a page
const BLANK: u8 = SIZES.len() as u8 * 8;
const PAGES: usize = 8;
/// Opened before a letter is thrown out
const EASY: usize = 2;
const HEADS: usize = 1024;

/// A few short labels recur in measurements, fitting and drawing. Only the order and joining
/// of letters survive here, never font metrics or coordinates in a texture.
#[derive(Default)]
struct Joined {
    text: String,
    visual: Option<Arc<str>>,
}
/// All fonts and the pages of letters.
pub struct Type {
    faces: [Option<Face>; FONTS],
    more: [Option<More>; FONTS],
    blocks: Vec<Block>,
    book: Option<Box<More>>,
    /// Only inside a column of an open book, on both halves of the paper.
    pub batang: bool,
    needs: RefCell<Vec<Need>>,
    joined: RefCell<Vec<Joined>>,
    cells: Vec<Cell>,
    /// First cell for each remainder of the keys
    heads: Vec<u16>,
    /// A line may be measured several times before any of its letters have been drawn.
    advances: Vec<core::cell::Cell<u32>>,
    free: [u16; SIZES.len()],
    /// How far down each page is divided into shelves
    pages: Vec<u16>,
    now: u16,
    lost: bool,
    /// Only inside prepare: 0 draws normally, 1 ran short, 2 + the remaining allowance otherwise.
    allowance: u8,
    new: Vec<Upload>,
    /// What is drawn now is a word of the screen and not a name of the music. The player says so, and whoever draws lets it take
    /// smaller letters before it is cut.
    pub word: bool,
    /// Something else on the screen says that word as well: where it has no room it is left out and not cut.
    pub spare: bool,
    /// One of the tabs needs small letters: then all of them take these, or they look thrown together.
    pub tabs_small: bool,
    /// Words that stand on buttons beside each other, each with how wide its button is: as long as they are here, all of them take
    /// small letters when one needs these.
    pub beside: [(&'static str, f32); 4],
    /// The owner has chosen large letters: see [`Type::up`]
    pub large: bool,
    /// The place that is drawn now is turned round (`List::turn`): what is told about the inside of a line is told from its other end.
    pub turned: bool,
    /// What a tab says when the name of the kind it shows would lose its end
    pub tabs_else: &'static str,
}
impl Type {
    pub fn new() -> Type {
        Type {
            faces: Default::default(),
            more: Default::default(),
            blocks: Vec::new(),
            book: None,
            batang: false,
            needs: RefCell::default(),
            joined: RefCell::default(),
            cells: Vec::new(),
            heads: vec![NONE; HEADS],
            advances: vec![core::cell::Cell::new(FREE); HEADS / 2],
            free: [NONE; SIZES.len()],
            pages: Vec::new(),
            now: 0,
            lost: false,
            allowance: 0,
            new: Vec::new(),
            word: false,
            spare: false,
            tabs_small: false,
            turned: false,
            beside: [("", 0.0); 4],
            large: false,
            tabs_else: "",
        }
    }
    /// The contents of a font file. A letter that no font has is shown as `〓`, never as nothing.
    pub fn add(&mut self, f: Font, data: Vec<u8>) -> Res<()> {
        self.faces[f as usize] = Some(Face::parse(data)?);
        self.anew();
        Ok(())
    }
    /// Until then its letters come from `Body`.
    pub fn has(&self, f: Font) -> bool {
        self.faces[f.file().0 as usize].is_some()
    }
    /// The head of its second file: as many bytes as `head` says for its beginning
    pub fn add_more(&mut self, f: Font, head: &[u8]) -> Res<()> {
        self.more[f as usize] = Some(More::parse(head)?);
        self.anew();
        Ok(())
    }
    /// How long the head of a second file is, by its first 8 bytes
    pub fn head(first: [u8; 8]) -> Option<usize> {
        let [b'F', b'T', b'M', b'1', len @ ..] = first else { return None };
        Some(u32::from_le_bytes(len) as usize)
    }
    /// Letters drawn before came from the font that was there instead.
    fn anew(&mut self) {
        self.advances.fill(core::cell::Cell::new(FREE));
        if !self.cells.is_empty() {
            let (faces, more) = (core::mem::take(&mut self.faces), core::mem::take(&mut self.more));
            let (blocks, needs) = (core::mem::take(&mut self.blocks), core::mem::take(&mut self.needs));
            *self = Type { faces, more, blocks, needs, book: self.book.take(), now: self.now, ..Type::new() };
        }
    }
    /// Parts of second files that lines have needed since the last one came, those asked for first first
    pub fn wants(&self) -> Vec<Need> {
        self.needs.borrow().clone()
    }
    pub fn waits(&self) -> bool {
        !self.needs.borrow().is_empty()
    }
    /// One of them, empty if it cannot be had. Now everything has to be drawn again, and what is still missing asks again:
    /// what has gone by meanwhile is not read any more.
    pub fn give(&mut self, n: Need, data: Vec<u8>) {
        // A missing block can change the fallback font, even for a letter with no cell.
        self.advances.fill(core::cell::Cell::new(FREE));
        self.needs.get_mut().clear();
        self.blocks.retain(|b| (b.font, b.number) != (n.font, n.block));
        if n == DIRECTORY {
            self.book = More::parse(&data).ok().filter(|m| m.widths.len() == ODDS).map(Box::new);
            if self.book.is_some() {
                return;
            }
            self.blocks.push(Block { font: BOOK, number: n.block, used: self.now, data: Vec::new() });
            return;
        }
        self.blocks.push(Block { font: n.font, number: n.block, used: self.now, data });
        while self.blocks.iter().map(|b| b.data.len()).sum::<usize>() > ROOM && self.blocks.len() > 1 {
            let old = |b: &Block| self.now.wrapping_sub(b.used);
            // never the one that has just come; of several that were not used the first
            let i = (0..self.blocks.len() - 1).rev().max_by_key(|&i| old(&self.blocks[i])).unwrap_or(0);
            self.blocks.remove(i);
        }
    }
    /// The card is back: what could not be had is asked for again when it is drawn. True if there is any of it, then all letters
    /// go onto their pages anew, for `〓` stands there in place of some.
    pub fn retry(&mut self) -> bool {
        let all = self.blocks.len();
        self.blocks.retain(|b| !b.data.is_empty());
        let any = self.blocks.len() < all;
        if any {
            self.anew();
        }
        any
    }
    /// Where a letter comes from: its own font, its second file, `Body`, the second file of that, otherwise it is `〓`.
    fn seek(&self, f: Font, c: char) -> Option<Found> {
        let f = f.file().0;
        if marks::ON && c == marks::MARK {
            let shape = Shape { w: 0, h: 0, x: 0, y: 0, step: 0 };
            return Some(Found { face: f, from: From::First(0), shape, bold: false });
        }
        let own = if self.faces[f as usize].is_some() { f } else { Font::Body };
        let mine = self.faces[own as usize].as_ref()?;
        // nearly every letter: there, and none of those that another one stands for
        if c < '\u{E000}' {
            let n = mine.find(c);
            if n != 0 {
                return Some(Found { face: own, from: From::First(n), shape: mine.shape(n), bold: false });
            }
        }
        let (c, foot) = (near(c), mine.foot);
        let hit = |face: Font| {
            let first = self.faces[face as usize].as_ref()?;
            let (from, shape) = match first.find(c) {
                0 => {
                    let more = self.more[face as usize].as_ref()?;
                    let (n, step) = more.find(c)?;
                    let (number, i) = (n / BLOCK, n % BLOCK);
                    match self.blocks.iter().position(|b| (b.font, b.number as usize) == (face, number)) {
                        Some(b) if self.blocks[b].data.is_empty() => return None,
                        Some(b) => (From::Second(b, i), self.blocks[b].letter(i, step).0),
                        None => {
                            let (at, end) = (*more.blocks.get(number)?, *more.blocks.get(number + 1)?);
                            let need = Need { font: face, block: number as u16, at, len: end.checked_sub(at)? };
                            (From::Nowhere(need), Shape { step, ..Shape::default() })
                        }
                    }
                }
                n => (From::First(n), first.shape(n)),
            };
            Some((face, from, shape, first.foot))
        };
        let found = hit(own).or_else(|| hit(Font::Body).filter(|_| own != Font::Body));
        let Some((face, from, mut shape, its)) = found else {
            if c != NOWHERE {
                return self.seek(f, NOWHERE);
            }
            let shape = self.faces[own as usize].as_ref()?.shape(0);
            return Some(Found { face: own, from: From::First(0), shape, bold: false });
        };
        shape.y = shape.y.saturating_add_unsigned(foot).saturating_sub_unsigned(its);
        // letters from `Body` get the weight of `Bold`: every point is drawn twice
        let bold = own == Font::Bold && face != own && shape.step > 0;
        if bold {
            shape.w = (shape.w + (shape.w > 0) as u8).min(MOST);
            shape.step = shape.step.saturating_add(1);
        }
        Some(Found { face, from, shape, bold })
    }
    /// The points of a letter that was sought, into rows that are `wide` apart
    fn points(&self, t: &Found, wide: usize, out: &mut [u8]) {
        let Some(first) = &self.faces[t.face as usize] else { return };
        match t.from {
            From::First(n) => first.paint(n, wide, out),
            From::Second(b, i) => {
                let (shape, code) = self.blocks[b].letter(i, 0);
                if self.blocks[b].font == BOOK {
                    if let Some(odds) = self.book.as_ref().and_then(|m| m.widths.first_chunk()) {
                        let rows = out.chunks_mut(wide).take(shape.h as usize).map(|r| &mut r[..shape.w as usize]);
                        smooth(Answers::new(code, odds), rows);
                    }
                } else {
                    first.points(shape, code, wide, out);
                }
            }
            From::Nowhere(_) => {}
        }
        if t.bold {
            // but a gap that is one point wide stays open, or a dense Chinese letter would be a blot
            for row in out.chunks_mut(wide) {
                for x in (1..row.len()).rev() {
                    if row[x] > 0 || row.get(x + 1).is_none_or(|&r| r == 0) {
                        row[x] = row[x].max(row[x - 1]);
                    }
                }
            }
        }
    }
    fn need(&self, n: Need) {
        let mut all = self.needs.borrow_mut();
        if !all.contains(&n) {
            all.push(n);
        }
    }
    /// How far the next letter is, in points
    pub fn letter(&self, f: Font, c: char) -> i32 {
        let (f, twice) = f.file();
        let (key, head) = key(f, c, false);
        // A normal-size key uses 21 bits for the character and three for the face.
        let slot = &self.advances[head / 2];
        let saved = slot.get();
        let step = if saved >> 8 == key {
            saved as u8
        } else if let Some(cell) = self.look(key, head) {
            cell.shape.step
        } else {
            let step = self.seek(f, c).map_or(0, |t| t.shape.step);
            slot.set(key << 8 | u32::from(step));
            step
        };
        (step as i32) << twice as u32
    }
    fn shaped(&self, s: &str) -> Option<Arc<str>> {
        if !turn::needed(s) {
            return None;
        }
        if s.len() > 96 {
            return Some(Arc::from(turn::arrange(s)));
        }
        let mut all = self.joined.borrow_mut();
        if all.is_empty() {
            all.resize_with(128, Joined::default);
        }
        let hash = s.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
        let at = (hash.wrapping_mul(0x9e3779b1) >> 27) as usize * 4;
        let bucket = &mut all[at..at + 4];
        if let Some(i) = bucket.iter().position(|entry| entry.text == s) {
            bucket.swap(0, i);
        } else {
            bucket.rotate_right(1);
            bucket[0].text.clear();
            bucket[0].text.push_str(s);
            bucket[0].visual = Some(Arc::from(turn::arrange(s)));
        }
        bucket[0].visual.clone()
    }
    pub fn width(&self, f: Font, s: &str) -> i32 {
        self.shaped(s).as_deref().unwrap_or(s).chars().map(|c| self.letter(f, c)).sum()
    }
    /// The highest and the lowest point of what is written there, from the top of the line: letters of some scripts stand above
    /// and below the others.
    pub fn high(&self, f: Font, s: &str) -> (i32, i32) {
        let (f, twice) = f.file();
        let joined = self.shaped(s);
        let line = joined.as_deref().unwrap_or(s);
        let shape = |c| {
            let (key, head) = key(f, c, false);
            self.look(key, head).map(|cell| cell.shape).or_else(|| Some(self.seek(f, c)?.shape))
        };
        let shapes = line.chars().filter_map(shape).filter(|s| s.h > 0);
        let all = shapes.map(|s| (s.y as i32, s.y as i32 + s.h as i32));
        let (top, foot) = all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or_default();
        (top << twice as u32, foot << twice as u32)
    }
    /// The points of a letter as rows of bits, the lowest bit on the left, for pictures that are made of points themselves (the display
    /// of a telephone). `rows` begin at the top of the line. How far the next letter is, and where the lowest bit lies: left of
    /// the place of the letter for a mark that belongs to the one before. Letters go where they are put: lines that are written
    /// from the right go through `ft_text::turn::seen` first.
    pub fn dots(&self, f: Font, c: char, rows: &mut [u16; 16]) -> (i32, i32) {
        const W: usize = MOST as usize;
        let Some(t) = self.seek(f, c) else { return (0, 0) };
        if let From::Nowhere(n) = t.from {
            self.need(n);
        }
        let (s, mut full) = (t.shape, [0; W * W]);
        self.points(&t, W, &mut full);
        for (y, line) in full.chunks(W).take(s.h as usize).enumerate() {
            let Some(row) = rows.get_mut((s.y as i32 + y as i32).max(0) as usize) else { break };
            for (x, _) in line.iter().enumerate().filter(|p| *p.1 > 7) {
                *row |= 1u16.checked_shl((s.x.max(0) as usize + x) as u32).unwrap_or(0);
            }
        }
        (s.step as i32, (s.x as i32).min(0))
    }
    /// A letter with its soft edges, for pictures into which it is written for good: `put` gets each point and how much of it is
    /// covered, 1 to 255, from the left end of the letter and the top of the line. How far the next letter is.
    pub fn soft(&self, f: Font, c: char, mut put: impl FnMut(i32, i32, u8)) -> i32 {
        const W: usize = MOST as usize;
        let Some(t) = self.seek(f, c) else { return 0 };
        if let From::Nowhere(n) = t.from {
            self.need(n);
        }
        let (s, mut full) = (t.shape, [0; W * W]);
        self.points(&t, W, &mut full);
        for (i, &v) in full.iter().enumerate().filter(|p| *p.1 > 0) {
            put(s.x as i32 + (i % W) as i32, s.y as i32 + (i / W) as i32, v);
        }
        s.step as i32
    }
    /// From one line to the next, and from the top of a line to the foot of its letters
    pub fn line(&self, f: Font) -> (i32, i32) {
        let (f, twice) = f.file();
        let (line, foot) = self.faces[f as usize].as_ref().map_or((16, 12), |f| (f.line as i32, f.foot as i32));
        (line << twice as u32, foot << twice as u32)
    }

    fn look(&self, key: u32, head: usize) -> Option<&Cell> {
        let mut i = self.heads[head];
        while let Some(cell) = self.cells.get(i as usize) {
            if cell.key == key {
                return Some(cell);
            }
            i = cell.next;
        }
        None
    }
    /// A trial drawing off screen. Stop making new bitmaps after this many. The caller can
    /// repeat the same piece next time until it fits. Visible drawings always get every letter.
    pub fn prepare(&mut self, letters: u8, draw: impl FnOnce(&mut Self)) -> bool {
        self.allowance = letters.saturating_add(2);
        draw(self);
        core::mem::take(&mut self.allowance) != 1
    }
    /// Put one letter on its page ahead of its first visible frame.
    /// False when this drawing has used up its allowance.
    pub fn prepare_letter(&mut self, f: Font, c: char) -> bool {
        self.hand(f, c, false);
        self.allowance != 1
    }
    /// The letter on its page, put there if it is not there yet
    fn hand(&mut self, f: Font, c: char, twice: bool) -> Cell {
        let twice = twice || f.file().1;
        let f = f.file().0;
        let (key, head) = key(f, c, twice);
        let mut i = self.heads[head];
        while let Some(cell) = self.cells.get_mut(i as usize) {
            if cell.key == key {
                cell.used = self.now;
                return *cell;
            }
            i = cell.next;
        }
        let Some(t) = self.seek(f, c) else { return Cell::default() };
        spent::on(Part::Letters, || self.fetch(t, twice, key, head))
    }
    // Keep the old dots at their final advances while the worker is getting the outlines' coverage.
    fn reading(&mut self, f: Font, c: char) -> Option<Cell> {
        if !matches!(f, Font::Body | Font::Title | Font::Bold) || c.is_whitespace() {
            return None;
        }
        let (key, head) = key(f, c, false);
        let key = key | SERIF;
        let mut i = self.heads[head];
        while let Some(cell) = self.cells.get_mut(i as usize) {
            if cell.key == key {
                cell.used = self.now;
                return Some(*cell);
            }
            i = cell.next;
        }
        let Some(book) = &self.book else {
            if !self.blocks.iter().any(|b| b.font == BOOK && b.number == DIRECTORY.block) {
                self.need(DIRECTORY);
            }
            return None;
        };
        let (n, _) = book.find(c)?;
        let (number, i) = (n / BLOCK, n % BLOCK);
        let Some(b) = self.blocks.iter().position(|b| b.font == BOOK && b.number as usize == number) else {
            let at = *book.blocks.get(number)?;
            let len = book.blocks.get(number + 1)?.checked_sub(at)?;
            if len > 0 && len <= ROOM as u32 {
                self.need(Need { font: BOOK, block: number as u16, at, len });
            }
            return None;
        };
        let step = self.letter(f, c) as u8;
        let (shape, _) = self.blocks[b].letter(i, step);
        if step == 0 || shape.w == 0 || shape.h == 0 {
            return None;
        }
        let t = Found { face: f, shape, from: From::Second(b, i), bold: false };
        Some(spent::on(Part::Letters, || self.fetch(t, false, key, head)))
    }
    /// Drop the reader's directory and compressed blocks when the page is put away.
    pub fn close_book(&mut self) {
        if self.book.take().is_some() {
            self.blocks.retain(|b| b.font != BOOK);
        }
        self.needs.get_mut().retain(|n| !n.is_batang());
    }
    #[cold]
    fn fetch(&mut self, t: Found, twice: bool, key: u32, head: usize) -> Cell {
        let mut s = t.shape;
        let large = s.w > MOST / 2 || s.h > MOST / 2;
        if twice {
            // no cell holds twice a letter that is that large, it stays as it is in the middle of its place
            let (k, x, y) = if large { (1, s.w as i8 / 2, s.h as i8 / 2) } else { (2, 0, 0) };
            let (x, y) = (s.x.saturating_mul(2).saturating_add(x), s.y.saturating_mul(2).saturating_add(y));
            s = Shape { w: k * s.w, h: k * s.h, x, y, step: s.step.saturating_mul(2) };
        }
        let blank = Cell { key, used: self.now, shape: s, place: BLANK, ..Cell::default() };
        match t.from {
            // asked for again until it is here
            From::Nowhere(n) => {
                self.need(n);
                return blank;
            }
            From::Second(b, _) => self.blocks[b].used = self.now,
            From::First(_) => {}
        }
        let i = if s.w == 0 || s.h == 0 {
            self.cells.push(blank);
            self.cells.len() - 1
        } else {
            if matches!(self.allowance, 1 | 2) {
                self.allowance = 1;
                return blank;
            }
            let size = SIZES.iter().position(|&(w, h)| s.w < w && s.h < h).unwrap_or(SIZES.len() - 1);
            // Only when one frame shows some thousand different letters: this one is left out
            let Some(i) = self.room(size) else { return Cell { shape: Shape { w: 0, ..s }, ..blank } };
            self.allowance = self.allowance.saturating_sub(1);
            let cell = &mut self.cells[i];
            *cell = Cell { u: cell.u, v: cell.v, place: cell.place, ..blank };
            self.paint(&t, twice && !large, size, i);
            i
        };
        // `room` may have changed the chain
        self.cells[i].next = self.heads[head];
        self.heads[head] = i as u16;
        self.cells[i]
    }
    fn paint(&mut self, t: &Found, twice: bool, size: usize, i: usize) {
        let (w, h) = SIZES[size];
        let mut rows = vec![0; w as usize * h as usize];
        self.points(t, w as usize, &mut rows);
        if twice {
            let s = t.shape;
            // from the far corner on, so that nothing is read after it was written; the last row and column stay clear
            let (w, h, (sw, sh)) =
                (w as usize, h as usize, (2 * s.w.min(MOST / 2) as usize, 2 * s.h.min(MOST / 2) as usize));
            for i in (0..w * h).rev() {
                let (x, y) = (i % w, i / w);
                rows[i] = if x < sw && y < sh { rows[y / 2 * w + x / 2] } else { 0 };
            }
        }
        let cell = &self.cells[i];
        let (page, x, y) = (cell.place & 7, cell.u as u16, cell.v as u16);
        self.load(page as u16, Fill::Letters { x, y, w: w as u16, h: h as u16, rows });
    }
    fn load(&mut self, page: u16, what: Fill) {
        self.new.push(Upload { tex: Tex::letters(page), what });
    }
    /// A free cell. First from what is free, then a new shelf, then in place of old letters, then on a new page.
    fn room(&mut self, size: usize) -> Option<usize> {
        // Trial drawings never evict a visible letter or open a reserve page.
        if self.free[size] == NONE
            && !self.shelf(size, EASY)
            && (self.allowance != 0 || !self.forget(size) && !self.shelf(size, PAGES))
        {
            return None;
        }
        let i = self.free[size] as usize;
        self.free[size] = self.cells[i].next;
        Some(i)
    }
    /// A new shelf where there is room, with at most `pages` pages. The first row and column of a page stay clear.
    fn shelf(&mut self, size: usize, pages: usize) -> bool {
        let (w, h) = (SIZES[size].0 as u16, SIZES[size].1 as u16);
        let page = match self.pages.iter().position(|&y| y + h <= 256) {
            Some(p) => p,
            None if self.pages.len() < pages => {
                self.pages.push(1);
                let p = self.pages.len() - 1;
                self.clean(p, 0, 1);
                p
            }
            None => return false,
        };
        let v = self.pages[page];
        self.pages[page] += h;
        for u in (1..=256 - w).step_by(w as usize) {
            let place = page as u8 | (size as u8) << 3;
            let next = core::mem::replace(&mut self.free[size], self.cells.len() as u16);
            self.cells.push(Cell { key: FREE, next, u: u as u8, v: v as u8, place, ..Cell::default() });
        }
        self.clean(page, v, h);
        true
    }
    /// Rows without letters. The app need not empty its pages.
    fn clean(&mut self, page: usize, y: u16, h: u16) {
        self.load(page as u16, Fill::Letters { x: 0, y, w: 256, h, rows: vec![0; 256 * h as usize] });
    }
    /// Frees the cells of one size whose letters have not been drawn for longer than half as long as the oldest one: one look
    /// at all cells makes room for many letters.
    fn forget(&mut self, size: usize) -> bool {
        let now = self.now;
        let age = |c: &Cell| if c.place >> 3 == size as u8 && c.key != FREE { now.wrapping_sub(c.used) } else { 0 };
        let oldest = self.cells.iter().map(age).max().unwrap_or(0);
        if oldest == 0 {
            return false;
        }
        self.lost = true;
        for head in 0..HEADS {
            let mut before = NONE;
            let mut i = self.heads[head];
            while i != NONE {
                let next = self.cells[i as usize].next;
                if age(&self.cells[i as usize]) > oldest / 2 {
                    match before {
                        NONE => self.heads[head] = next,
                        b => self.cells[b as usize].next = next,
                    }
                    let first = core::mem::replace(&mut self.free[size], i);
                    let c = &mut self.cells[i as usize];
                    (c.key, c.next) = (FREE, first);
                } else {
                    before = i;
                }
                i = next;
            }
        }
        true
    }

    /// One line. `y` is the top of the line; pixel fonts land on whole points. Returns where the text ends.
    pub fn draw(&mut self, l: &mut List, f: Font, x: f32, y: f32, c: Rgba, s: &str) -> f32 {
        if let Some(sum) = l.turns_at(y + MIDDLE) {
            let wide = self.width(f, s) as f32;
            self.straight(l, |t, l| t.draw(l, f, sum - x - wide, y, c, s));
            return x + wide;
        }
        self.write(l, f, false, x, y, c, s, None)
    }
    /// One line of pieces in different colours that follow each other from left to right in every language: `1:12 / 3:20`
    pub fn pieces(&mut self, l: &mut List, f: Font, x: f32, y: f32, all: &[(&str, Rgba)]) {
        let mut x = x;
        if let Some(sum) = l.turns_at(y + MIDDLE) {
            x = sum - x - all.iter().map(|s| self.width(f, s.0) as f32).sum::<f32>();
        }
        self.straight(l, |t, l| {
            for (s, c) in all {
                x = t.draw(l, f, x, y, *c, s);
            }
        });
    }
    /// A line that begins `gone` points to the left of `r` and runs past behind it: at an end where it goes on its letters come
    /// and go softly, none is cut off. `r.y` is the top of the line, the height does not matter.
    pub fn pass(&mut self, l: &mut List, f: Font, r: Rect, gone: f32, c: Rgba, s: &str) {
        if let Some(sum) = l.turns_at(r.y + MIDDLE) {
            return self.straight(l, |t, l| t.pass(l, f, r.turned(sum), gone, c, s));
        }
        let over = self.width(f, s) as f32 - r.w;
        // a line that is read from the right shows its right end first
        let gone = if over > 0.0 && turn::needed(s) && turn::from_right(s) { over - gone } else { gone };
        let more = over - gone;
        let soft = |d: f32| fix(d.clamp(0.0, 10.0));
        self.write(l, f, false, r.x - gone, r.y, c, s, Some((fix(r.x), fix(r.x + r.w), soft(gone), soft(more))));
    }
    /// The same with every point of the letters twice as wide and high, and as hard: twice `width`, twice `line`. Not for `Pen`,
    /// and letters of more than 14 points stay as they are.
    pub fn twice(&mut self, l: &mut List, f: Font, x: f32, y: f32, c: Rgba, s: &str) -> f32 {
        if let Some(sum) = l.turns_at(y + MIDDLE) {
            let wide = 2.0 * self.width(f, s) as f32;
            self.straight(l, |t, l| t.twice(l, f, sum - x - wide, y, c, s));
            return x + wide;
        }
        self.write(l, f, true, x, y, c, s, None)
    }
    /// Draws letters whose place has been turned round already.
    fn straight<R>(&mut self, l: &mut List, draw: impl FnOnce(&mut Type, &mut List) -> R) -> R {
        let turned = l.keep_turn(None);
        let end = draw(self, l);
        l.keep_turn(turned);
        end
    }
    /// `through`: left and right edge of the window it is seen in, and how far from each of them it is soft
    #[allow(clippy::too_many_arguments)]
    fn write(
        &mut self,
        l: &mut List,
        f: Font,
        twice: bool,
        x: f32,
        y: f32,
        c: Rgba,
        s: &str,
        through: Option<(i32, i32, i32, i32)>,
    ) -> f32 {
        let joined = self.shaped(s);
        let s = joined.as_deref().unwrap_or(s);
        let twice = twice || f.file().1;
        let f = f.file().0;
        let (mut x, mut y) = (fix(x), fix(y));
        if f != Font::Pen {
            (x, y) = ((x + 8) & !15, (y + 8) & !15);
        }
        // The letters of one page after the other: a line whose letters lie on two pages is two orders, not one for each change
        // Justified lines come one letter at a time. Its page is already the only possible order.
        let single = s.len() <= 4 && s.chars().nth(1).is_none();
        let (from, mut page, mut left, mut all) = (x, if single { None } else { l.letters() }, 0u32, false);
        loop {
            x = from;
            for ch in s.chars() {
                // Far enough outside for any letter: it is not even fetched
                if c.0[3] == 0 || l.hidden(x - 256, y - 256, x + 768, y + 768, 0) {
                    x += self.letter(f, ch) * if twice { 32 } else { 16 };
                    continue;
                }
                let cell = if self.batang && !twice && through.is_none() {
                    self.reading(f, ch).unwrap_or_else(|| self.hand(f, ch, twice))
                } else {
                    self.hand(f, ch, twice)
                };
                let s = &cell.shape;
                if s.w > 0 && *page.get_or_insert(cell.page()) == cell.page() {
                    let (x0, y0) = (x + 16 * s.x as i32, y + 16 * s.y as i32);
                    let (w, h) = (16 * s.w as i32, 16 * s.h as i32);
                    let (dw, dh) = if cell.key & SERIF != 0 {
                        let tall = if f == Font::Title { (5 * h + 32) / 64 * 16 } else { h };
                        // CJK faces have space at the sides. Latin uses the full advance,
                        // especially for narrow stems like I and l.
                        let width = if ch >= '\u{3000}' { s.step.saturating_sub(1).max(1) } else { s.step };
                        (16 * i32::from(width), tall)
                    } else {
                        (w, h)
                    };
                    let v = |dx: i32, dy: i32, rgba: [u8; 4]| Vtx {
                        x: (x0 + if dx == w { dw } else { dx }) as i16,
                        y: (y0 + if dy == h { dh } else { dy }) as i16,
                        z: 0,
                        pad: 0,
                        u: (16 * cell.u as i32 + dx) as i16,
                        v: (16 * cell.v as i32 + dy) as i16,
                        rgba,
                    };
                    let Some((left, right, begins, ends)) = through else {
                        l.put(cell.page(), Blend::Alpha, &[v(0, 0, c.0), v(w, 0, c.0), v(0, h, c.0), v(w, h, c.0)]);
                        x += 16 * cell.shape.step as i32;
                        continue;
                    };
                    let (a, b) = ((left - x0).max(0), (right - x0).min(w));
                    if a < b {
                        let near = |way: i32, soft: i32| if way < soft { way as f32 / soft as f32 } else { 1.0 };
                        let ink = |dx: i32| c.fade(near(x0 + dx - left, begins).min(near(right - x0 - dx, ends))).0;
                        let (p, q) = (ink(a), ink(b));
                        l.put(cell.page(), Blend::Alpha, &[v(a, 0, p), v(b, 0, q), v(a, h, p), v(b, h, q)]);
                    }
                } else if s.w > 0 && !all {
                    left |= 1 << (cell.place & 7);
                }
                x += 16 * s.step as i32;
            }
            if left == 0 {
                break;
            }
            page = Some(Tex::letters(left.trailing_zeros() as u16));
            left &= left - 1;
            all = true;
        }
        if marks::ON && through.is_none() && c.0[3] > 0 {
            let points = l.over((from, x), (y, y + ((16 * self.line(f).0) << twice as u32)));
            if points > 1 {
                marks::lost(s, 0, points, "over the edge");
            }
        }
        x as f32 / 16.0
    }
    /// How much of a line there is room for, and whether that is less than all of it
    fn fit(&self, f: Font, room: f32, s: &str) -> (usize, bool) {
        let (n, cut) = ft_text::wrap::fit(s, &|c| self.letter(f, c), room as i32);
        // two Arabic letters that become one sign, vowels that are taken apart: a line may be shorter than its letters
        if cut && turn::needed(s) && self.width(f, s) <= room as i32 {
            return (s.len(), false);
        }
        (n, cut)
    }
    /// From where to where `part` of a line goes that `draw_in` puts on the left of a place `room` wide: for the line under what
    /// was found. Nothing if it is in what was cut off.
    pub fn part(&self, f: Font, room: f32, s: &str, part: Range<usize>) -> Option<(f32, f32)> {
        let (n, cut) = self.fit(f, room, s);
        let mut shown = String::from(&s[..n]);
        if cut {
            shown.push('…');
        }
        // the dots stand for the rest of a part that is cut
        let part = part.start..if part.start < n && part.end > n { shown.len() } else { part.end.min(n) };
        let (mut x, mut both) = (0, None);
        for (c, inside) in turn::marked(&shown, part) {
            let next = x + self.letter(f, c);
            if inside {
                both = Some((both.map_or(x, |b: (i32, i32)| b.0), next));
            }
            x = next;
        }
        // `x` is as wide as the line now
        both.map(|(a, b)| if self.turned { (x - b, x - a) } else { (a, b) }).map(|(a, b)| (a as f32, b as f32))
    }
    /// One line inside a width: placed left, in the middle or right, cut with `…` when it does not fit, nothing when not even
    /// that has room. `r.y` is the top of the line, the height does not matter.
    pub fn draw_in(&mut self, l: &mut List, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
        if let Some(sum) = l.turns_at(r.y + MIDDLE) {
            return self.straight(l, |t, l| t.draw_in(l, f, r.turned(sum), a.turned(), c, s));
        }
        let (n, cut) = self.fit(f, r.w, s);
        if marks::ON && cut && !l.is_out(r) {
            marks::lost(s, n, self.width(f, s) - r.w as i32, "cut");
        }
        let s = &s[..n];
        let dots = if cut { self.letter(f, '…') } else { 0 };
        if dots as f32 > r.w {
            return;
        }
        if cut && turn::needed(s) {
            // the dots stand where the line goes on, which may be on the left
            let mut whole = String::from(s);
            whole.push('…');
            let free = r.w - self.width(f, &whole) as f32;
            let x = r.x + if a == Align::Left { 0.0 } else { free / if a == Align::Middle { 2.0 } else { 1.0 } };
            self.draw(l, f, x, r.y, c, &whole);
            return;
        }
        let mut x = r.x;
        if a != Align::Left {
            let free = r.w - (self.width(f, s) + dots) as f32;
            x += if a == Align::Middle { free / 2.0 } else { free };
        }
        x = self.draw(l, f, x, r.y, c, s);
        if cut {
            self.draw(l, f, x, r.y, c, turn::dots(s, "").encode_utf8(&mut [0; 4]));
        }
    }
    /// How much of the rim a word may take that is a little too long
    pub const RIM: f32 = 5.0;
    /// The same, and halfway between the top and the bottom of `r`: for buttons and rows. `가` stands exactly in the middle.
    /// The place was made for a short word, and the same word is long in another language: it takes smaller letters before it
    /// is cut, and then up to five points of the rim.
    pub fn label(&mut self, l: &mut List, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
        let f = self.fitting(f, r.w, s);
        let mut r = self.centre(f, r);
        let more = self.width(f, s) as f32 - r.w;
        if more > 0.0 && more <= Type::RIM {
            r.x -= [0.0, libm::floorf(more / 2.0), more][a as usize];
            r.w += more;
        }
        self.draw_in(l, f, r, a, c, s);
    }
    /// `f` or the next smaller letters in which `s` has room, or the smallest
    pub fn fitting(&self, f: Font, room: f32, s: &str) -> Font {
        let smaller: &[Font] = match f {
            Font::BodyTwice => &[Font::BodyTwice, Font::SmallTwice, Font::Title, Font::Body, Font::Small],
            Font::SmallTwice => &[Font::SmallTwice, Font::Title, Font::Body, Font::Small],
            Font::Title => &[Font::Title, Font::Body, Font::Small],
            Font::Body => &[Font::Body, Font::Small],
            Font::Bold => &[Font::Bold, Font::Small],
            Font::Small | Font::Pen => return f,
        };
        *smaller.iter().find(|&&f| self.needs_room(f, s) <= room).unwrap_or(&Font::Small)
    }
    /// `f`, and with large letters the next larger ones
    pub fn up(&self, f: Font) -> Font {
        match f {
            _ if !self.large => f,
            Font::Small => Font::Body,
            Font::Body | Font::Bold => Font::Title,
            Font::Title => Font::SmallTwice,
            Font::SmallTwice => Font::BodyTwice,
            Font::BodyTwice | Font::Pen => f,
        }
    }
    /// The same where `s` keeps its end by it: nothing is cut because it is large.
    pub fn larger(&self, f: Font, room: f32, s: &str) -> Font {
        Some(self.up(f)).filter(|&f| self.width(f, s) as f32 <= room).unwrap_or(f)
    }
    /// How wide a place must be for `s`: as wide as the word. For one of [`Type::beside`] so wide that the others have room in
    /// their buttons too, with the same rim.
    pub fn needs_room(&self, f: Font, s: &str) -> f32 {
        let Some(own) = self.beside.iter().find(|b| !s.is_empty() && b.0 == s) else { return self.width(f, s) as f32 };
        let all = self.beside.iter().filter(|b| !b.0.is_empty());
        all.map(|b| self.width(f, b.0) as f32 - b.1).fold(f32::NEG_INFINITY, f32::max) + own.1
    }
    /// `r` moved so that a line which begins at its top has `가` halfway between the top and the bottom of `r`
    pub fn centre(&self, f: Font, r: Rect) -> Rect {
        let (f, twice) = f.file();
        let (head, foot) = self.faces[f as usize].as_ref().map_or((1, 12), |f| (f.head, f.foot));
        let all = (head as f32 + foot as f32) * if twice { 2.0 } else { 1.0 };
        Rect { y: r.y + (r.h - all) / 2.0, ..r }
    }
    /// How far from the left end of a line the cursor stands before the letter at `at`, and whether the next one goes to its left
    pub fn place(&self, f: Font, s: &str, at: usize) -> (i32, bool) {
        turn::place(s, at, &|c| self.letter(f, c))
    }
    /// A line on something that lies a little askew: its letters climb or fall and keep their whole points instead of being
    /// smeared. `at` gives the top of the line at the middle of a letter, so far from the left end of the line.
    pub fn climb(&mut self, l: &mut List, f: Font, c: Rgba, s: &str, at: &dyn Fn(f32) -> (f32, f32)) {
        let (mut x, mut end) = (0, (0, 0));
        let turned = l.turns_at(at(0.0).1 + MIDDLE);
        let all = turned.map_or(0.0, |_| self.width(f, s) as f32);
        let at = |x: f32| match turned {
            None => at(x),
            Some(sum) => {
                let (x, y) = at(all - x);
                (sum - x, y)
            }
        };
        for ch in self.shaped(s).as_deref().unwrap_or(s).chars() {
            let cell = self.hand(f, ch, false);
            let (s, page) = (cell.shape, cell.page());
            let step = s.step as i32;
            // a mark stays with its letter
            let (left, top) = if step == 0 && x > 0 {
                end
            } else {
                let (mx, my) = at(x as f32 + step as f32 / 2.0);
                (libm::roundf(mx - step as f32 / 2.0) as i32, libm::roundf(my) as i32)
            };
            if s.w > 0 {
                let (w, h) = (s.w as i32, s.h as i32);
                let v = |dx: i32, dy: i32| Vtx {
                    x: (16 * (left + s.x as i32 + dx)) as i16,
                    y: (16 * (top + s.y as i32 + dy)) as i16,
                    z: 0,
                    pad: 0,
                    u: 16 * (cell.u as i32 + dx) as i16,
                    v: 16 * (cell.v as i32 + dy) as i16,
                    rgba: c.0,
                };
                l.put(page, Blend::Alpha, &[v(0, 0), v(w, 0), v(0, h), v(w, h)]);
            }
            (x, end) = (x + step, (left + step, top));
        }
    }
    /// Letters on something that lies deeper or is turned: every corner goes through `at` (x, y → x, y, z). The text begins at
    /// (0, 0), the top of its line. The half point around each letter that comes with it keeps turned edges soft.
    pub fn draw_on(&mut self, l: &mut List, f: Font, c: Rgba, s: &str, at: &dyn Fn(f32, f32) -> (f32, f32, f32)) {
        if let Some(sum) = l.turns_at(at(0.0, MIDDLE).1) {
            let all = self.width(f, s) as f32;
            let at = |x: f32, y: f32| {
                let (x, y, z) = at(all - x, y);
                (sum - x, y, z)
            };
            return self.straight(l, |t, l| t.draw_on(l, f, c, s, &at));
        }
        let joined = self.shaped(s);
        let s = joined.as_deref().unwrap_or(s);
        // page by page, as in `write`
        let (mut page, mut left, mut all) = (l.letters(), 0u32, false);
        loop {
            let mut x = 0.0;
            for ch in s.chars() {
                let cell = self.hand(f, ch, false);
                let s = &cell.shape;
                if s.w > 0 && *page.get_or_insert(cell.page()) == cell.page() {
                    let corner = |i: usize| {
                        let (dx, dy) =
                            ((s.w as f32 + 1.0) * (i & 1) as f32 - 0.5, (s.h as f32 + 1.0) * (i >> 1) as f32 - 0.5);
                        (at(x + s.x as f32 + dx, s.y as f32 + dy), (cell.u as f32 + dx, cell.v as f32 + dy))
                    };
                    let p: [_; 4] = core::array::from_fn(corner);
                    l.quad(
                        cell.page(),
                        Blend::Alpha,
                        p.map(|p| (p.0 .0, p.0 .1)),
                        p.map(|p| p.1),
                        [c; 4],
                        p.map(|p| p.0 .2),
                    );
                } else if s.w > 0 && !all {
                    left |= 1 << (cell.place & 7);
                }
                x += s.step as f32;
            }
            if left == 0 {
                break;
            }
            page = Some(Tex::letters(left.trailing_zeros() as u16));
            left &= left - 1;
            all = true;
        }
    }
    /// Call before the lists of a new frame are made.
    pub fn begin(&mut self) {
        self.now = self.now.wrapping_add(1);
        self.lost = false;
    }
    /// Letters have given way since `begin`. A list from an earlier frame that is still to be shown has to be made again then,
    /// within this frame: it may point to other letters now.
    pub fn lost(&self) -> bool {
        self.lost
    }
    /// New letters for the pages, to be handed over with the lists that need them.
    pub fn uploads(&mut self) -> Vec<Upload> {
        core::mem::take(&mut self.new)
    }
}
impl Default for Type {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::crc32;

    const NAMES: [(Font, &str); FONTS] = [
        (Font::Small, "small"),
        (Font::Body, "body"),
        (Font::Bold, "bold"),
        (Font::Title, "title"),
        (Font::Pen, "pen"),
    ];
    fn file(name: &str) -> Vec<u8> {
        contents(name).to_vec()
    }
    /// Read once: a block at a time is asked for some thousand times
    fn contents(name: &str) -> &'static [u8] {
        static READ: std::sync::Mutex<Vec<(String, &'static [u8])>> = std::sync::Mutex::new(Vec::new());
        let mut read = READ.lock().unwrap();
        if let Some(f) = read.iter().find(|f| f.0 == name) {
            return f.1;
        }
        let data = std::fs::read(format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"))).unwrap();
        read.push((name.into(), data.leak()));
        read[read.len() - 1].1
    }
    fn all() -> Type {
        let mut t = Type::new();
        for (f, name) in NAMES {
            t.add(f, file(name)).unwrap();
        }
        for (f, name) in SECOND {
            let data = file(name);
            t.add_more(f, &data[..Type::head(*data.first_chunk().unwrap()).unwrap()]).unwrap();
        }
        t
    }
    const SECOND: [(Font, &str); 4] =
        [(Font::Small, "more-small"), (Font::Body, "more-body"), (Font::Title, "more-title"), (Font::Pen, "more-pen")];
    #[test]
    fn short_labels_are_shaped_once_and_never_confused_with_a_reused_buffer() {
        let mut t = all();
        assert!(t.shaped("Repeat").is_none() && t.joined.borrow().is_empty());
        for label in ["تكرار", "הגדרות", "ตั้งค่า", "پخش", "हिन्दी"] {
            let a = t.shaped(label).unwrap();
            let mut l = List::default();
            let end = t.draw(&mut l, Font::Body, 0., 0., Rgba::WHITE, label);
            assert_eq!(end, t.width(Font::Body, label) as f32);
            assert_eq!(&*a, turn::arrange(label));
            assert!(Arc::ptr_eq(&a, &t.shaped(label).unwrap()));
        }
        for n in 0..512 {
            let s = std::format!("{} معطل", n);
            assert_eq!(&*t.shaped(&s).unwrap(), turn::arrange(&s));
        }
        assert_eq!(t.joined.borrow().len(), 128);
    }
    #[test]
    fn measuring_before_a_font_arrives_does_not_keep_the_old_width() {
        let mut t = Type::new();
        let width = |t: &Type| t.letter(Font::Body, '문');
        assert_eq!(width(&t), 0);
        t.add(Font::Body, file("body")).unwrap();
        assert!(width(&t) > 0);
        for c in "문자A語문".chars() {
            let step = t.seek(Font::Body, c).unwrap().shape.step;
            for _ in 0..2 {
                assert_eq!(t.letter(Font::Body, c), i32::from(step));
            }
        }
    }
    #[test]
    fn reading_keeps_the_line_ends() {
        let mut t = all();
        let data = contents("batang");
        assert!(data.len() <= 3_000_000);
        let mut l = List::default();
        let words = "밤에 École Αθήνα Русь わカ 漢字 힣";
        let end = t.width(Font::Body, words);
        t.batang = true;
        t.draw(&mut l, Font::Body, 0., 0., Rgba::WHITE, "가");
        assert_eq!(t.wants(), [DIRECTORY]);
        t.give(DIRECTORY, Vec::new());
        t.draw(&mut l, Font::Body, 0., 0., Rgba::WHITE, "가");
        assert!(!t.waits() && t.retry());
        t.batang = true;
        for f in [Font::Body, Font::Title] {
            let width = t.width(f, words) as f32;
            for _ in 0..64 {
                t.begin();
                l.clear(Rgba::BLACK);
                assert_eq!(t.draw(&mut l, f, 0., 0., Rgba::WHITE, words), width);
                let Some(n) = t.wants().first().copied() else { break };
                if n.is_batang() {
                    t.give(n, data[n.at as usize..][..n.len as usize].to_vec());
                } else {
                    bring(&mut t, n);
                }
            }
            assert!(!t.waits());
            assert!(words.chars().filter(|c| !c.is_whitespace()).all(|c| t.reading(f, c).is_some()));
            assert!(t.blocks.iter().map(|b| b.data.len()).sum::<usize>() <= ROOM);
        }
        let book = t.book.as_ref().unwrap();
        for c in '가'..='힣' {
            assert!(book.find(c).is_some(), "{c}");
        }
        for c in '一'..='鿿' {
            assert!(book.find(c).is_some(), "{c}");
        }
        let mut cover = [false; 16];
        for upload in t.uploads() {
            if let Fill::Letters { rows, .. } = upload.what {
                for v in rows {
                    assert_eq!(v % 17, 0);
                    cover[(v / 17) as usize] = true;
                }
            }
        }
        assert_eq!(cover, [true; 16]);
        t.batang = false;
        t.close_book();
        assert!(t.book.is_none() && !t.blocks.iter().any(|b| b.font == BOOK));
        assert_eq!(t.width(Font::Body, words), end);
    }
    /// All that is asked for, as the app reads it
    fn feed(t: &mut Type) -> usize {
        let needs = t.wants();
        needs.iter().for_each(|&n| bring(t, n));
        needs.len()
    }
    fn bring(t: &mut Type, n: Need) {
        let data = contents(SECOND.iter().find(|s| s.0 == n.font).unwrap().1);
        t.give(n, data[n.at as usize..][..n.len as usize].to_vec());
    }
    #[test]
    fn preparing_rows_limits_only_new_letters_and_never_visible_text() {
        let mut t = all();
        let made = |t: &mut Type| t.uploads().iter().filter(|u| matches!(u.what, Fill::Letters { x: 1.., .. })).count();
        let row = |t: &mut Type| {
            for c in "abcdefg".chars() {
                t.prepare_letter(Font::Body, c);
            }
        };
        assert!(!t.prepare(3, row));
        assert_eq!(made(&mut t), 3);
        assert!(!t.prepare(3, row));
        assert_eq!(made(&mut t), 3);
        assert!(t.prepare(3, row));
        assert_eq!(made(&mut t), 1);
        assert!(t.prepare(0, row));
        assert!(!t.prepare(0, |t| {
            t.prepare_letter(Font::Body, 'z');
        }));
        t.prepare_letter(Font::Body, 'z');
        assert_eq!(made(&mut t), 1);
    }
    #[test]
    fn preparation_stops_when_only_the_reserve_is_left() {
        let mut t = all();
        t.pages = vec![256; EASY];
        assert!(t.prepare(1, |t| {
            for c in "abc".chars() {
                t.prepare_letter(Font::Body, c);
            }
        }));
        assert!(t.uploads().is_empty() && !t.lost());
        t.prepare_letter(Font::Body, 'a');
        assert!(!t.uploads().is_empty());
    }
    /// Every letter of every font is what `tools/font.py` has drawn.
    #[test]
    fn letters() {
        for line in include_str!("../tests/fonts.txt").lines() {
            let [name, count, crc] = line.split(' ').collect::<Vec<_>>()[..] else { panic!() };
            if name.starts_with("more") {
                continue;
            }
            let f = Face::parse(file(name)).unwrap();
            let (mut n, mut sum) = (1, 0);
            let codes = core::iter::once('\0').chain((1..=0xFFFF).filter_map(char::from_u32));
            for c in codes.filter(|&c| c == '\0' || f.find(c) != 0) {
                let i = f.find(c);
                assert!(i == n || c == '\0' && i == 0);
                n = i + 1;
                let s = f.shape(i);
                let mut rows = vec![0; 28 * 28];
                f.paint(i, 28, &mut rows);
                let [a, b] = (c as u16).to_le_bytes();
                sum = crc32(sum, &[a, b, s.w, s.h, s.x as u8, s.y as u8, s.step]);
                for row in rows.chunks(28).take(s.h as usize) {
                    sum = crc32(sum, &row[..s.w as usize].iter().map(|v| v / 17).collect::<Vec<_>>());
                }
            }
            assert_eq!((n.to_string().as_str(), format!("{sum:08x}").as_str()), (count, crc), "{name}");
        }
    }

    /// The same for the second files, through the blocks
    #[test]
    fn second() {
        for line in include_str!("../tests/fonts.txt").lines().filter(|l| l.starts_with("more")) {
            let [name, count, crc] = line.split(' ').collect::<Vec<_>>()[..] else { panic!() };
            let f = SECOND.iter().find(|s| s.1 == name).unwrap().0;
            let (data, mut t) = (file(name), all());
            let m = t.more[f as usize].take().unwrap();
            // the codes from U+E100 on are those of the letters beyond U+FFFF there
            let mut letters: Vec<_> = (1..0xE000)
                .chain(0xF700..0x40000)
                .filter_map(char::from_u32)
                .filter_map(|c| m.find(c).map(|(n, step)| (n, step, c as u32)))
                .collect();
            letters.sort_unstable();
            let mut sum = 0;
            for (i, &(n, step, c)) in letters.iter().enumerate() {
                assert_eq!(i, n);
                if n % BLOCK == 0 {
                    let (a, b) = (m.blocks[n / BLOCK], m.blocks[n / BLOCK + 1]);
                    let data = data[a as usize..b as usize].to_vec();
                    t.blocks = vec![Block { font: f, number: 0, used: 0, data }];
                }
                let (s, code) = t.blocks[0].letter(n % BLOCK, step);
                assert!(s.w > 0 || code.is_empty());
                let mut rows = vec![0; 28 * 28];
                t.faces[f as usize].as_ref().unwrap().points(s, code, 28, &mut rows);
                let code = if c > 0xFFFF { FAR + m.far.binary_search(&c).unwrap() as u32 } else { c };
                let [a, b] = (code as u16).to_le_bytes();
                sum = crc32(sum, &[a, b, s.w, s.h, s.x as u8, s.y as u8, s.step]);
                for row in rows.chunks(28).take(s.h as usize) {
                    sum = crc32(sum, &row[..s.w as usize].iter().map(|v| v / 17).collect::<Vec<_>>());
                }
            }
            assert_eq!((letters.len().to_string().as_str(), format!("{sum:08x}").as_str()), (count, crc), "{name}");
        }
    }
    /// A Chinese list: places of the right width at first, the letters when their blocks have come, and never more than there is
    /// room for.
    #[test]
    fn blocks() {
        let (mut t, mut p) = (all(), Pages(vec![vec![0xAA; 65536]; PAGES]));
        let line = |t: &mut Type| {
            let mut l = List::default();
            t.begin();
            let end = t.draw(&mut l, Font::Body, 3.0, 0.0, Rgba::WHITE, "鹩鹮 鹦鹧 ab");
            (end, quads(&l).count(), t.uploads())
        };
        let first = line(&mut t);
        assert_eq!(first.1, 2);
        assert!(feed(&mut t) > 0 && t.wants().is_empty());
        let then = line(&mut t);
        assert_eq!((then.0, then.1), (first.0, 6));
        let mut r = ft_base::Rng::new(1);
        for _ in 0..300 {
            let lines: Vec<_> = (0..8).map(|_| some(&mut r, 9, 9000)).collect();
            for _ in 0..9 {
                t.begin();
                let mut l = List::default();
                lines.iter().for_each(|(f, s)| _ = t.draw(&mut l, *f, 3.0, 0.0, Rgba::WHITE, s));
                p.take(t.uploads());
                if feed(&mut t) == 0 {
                    break;
                }
            }
            assert!(t.wants().is_empty(), "all has come after some rounds");
            assert!(t.blocks.iter().map(|b| b.data.len()).sum::<usize>() <= ROOM);
        }
        // what cannot be had is a sign like the others that are nowhere
        let mut t = all();
        line(&mut t);
        t.wants().into_iter().for_each(|n| t.give(n, Vec::new()));
        assert_eq!(line(&mut t).1, 6);
        assert!(t.wants().is_empty());
        // until the card is back
        assert!(t.retry() && !t.retry());
        assert_eq!(line(&mut t).1, 2);
        assert!(feed(&mut t) > 0);
        assert_eq!(line(&mut t).1, then.1);
    }
    /// A list that runs by asks only for what it shows now, not for all that it has shown.
    #[test]
    fn what_has_gone_by() {
        let mut t = all();
        let row = |t: &mut Type, s: &str| {
            t.begin();
            t.draw(&mut List::default(), Font::Body, 0.0, 0.0, Rgba::WHITE, s);
            t.wants()
        };
        let first = row(&mut t, "鹩");
        let both = row(&mut t, "अ");
        assert_eq!((first.len(), both.len()), (1, 2));
        bring(&mut t, first[0]);
        assert_eq!(row(&mut t, "अ"), [both[1]]);
        bring(&mut t, both[1]);
        assert!(row(&mut t, "鹩 अ").is_empty());
    }
    /// The memory of the picture chip, dirty at first as it may be there
    struct Pages(Vec<Vec<u8>>);
    impl Pages {
        fn take(&mut self, new: Vec<Upload>) {
            for u in new {
                let Fill::Letters { x, y, w, h, rows } = u.what else { panic!() };
                assert!(rows.len() == w as usize * h as usize && x + w <= 256 && y + h <= 256);
                for (i, row) in rows.chunks(w as usize).enumerate() {
                    let at = (y as usize + i) * 256 + x as usize;
                    self.0[u.tex.0 as usize - 1][at..at + w as usize].copy_from_slice(row);
                }
            }
        }
        /// What a rectangle of a list shows, with the point around it
        fn read(&self, l: &List, (tex, first): (Tex, usize)) -> (usize, Vec<u8>) {
            let (a, b) = (l.verts[first], l.verts[first + 5]);
            let (u, v) = (a.u as usize / 16, a.v as usize / 16);
            let (w, h) = ((b.u - a.u) as usize / 16, (b.v - a.v) as usize / 16);
            let page = &self.0[tex.0 as usize - 1];
            (
                w + 2,
                (v - 1..v + h + 1).flat_map(|y| page[y * 256 + u - 1..y * 256 + u + w + 1].iter().copied()).collect(),
            )
        }
    }
    /// Page and first corner of every letter in a list
    fn quads(l: &List) -> impl Iterator<Item = (Tex, usize)> + '_ {
        l.cmds.iter().flat_map(|c| match *c {
            crate::Cmd::Tris { tex, first, count, .. } => {
                (first..first + count).step_by(6).map(move |i| (tex, i as usize))
            }
            _ => panic!(),
        })
    }
    fn check(t: &mut Type, pages: &mut Pages, texts: &[(Font, String)]) {
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        t.begin();
        // first everything that is missing: the list below is of one frame
        for (f, s) in texts {
            t.draw(&mut List::default(), *f, 0.0, 0.0, Rgba::WHITE, s);
        }
        while feed(t) > 0 {
            for (f, s) in texts {
                t.draw(&mut List::default(), *f, 0.0, 0.0, Rgba::WHITE, s);
            }
        }
        for (i, (f, s)) in texts.iter().enumerate() {
            let end = t.draw(&mut l, *f, 3.0, (i % 8) as f32 * 28.0, Rgba::WHITE, s);
            assert_eq!(end as i32, 3 + t.width(*f, s));
        }
        pages.take(t.uploads());
        let mut quads: Vec<_> = quads(&l).collect();
        for (i, (f, s)) in texts.iter().enumerate() {
            let mut x = 3;
            for c in s.chars() {
                let mut found = t.seek(*f, c).unwrap();
                if let From::Nowhere(n) = found.from {
                    bring(t, n);
                    found = t.seek(*f, c).unwrap();
                }
                let shape = found.shape;
                x += shape.step as i32;
                if shape.w == 0 || x - shape.step as i32 >= 416 {
                    continue;
                }
                // A line comes page by page, so its letters are found by their place
                let at = (16 * (x - shape.step as i32 + shape.x as i32), 16 * ((i % 8) as i32 * 28 + shape.y as i32));
                let n_th = quads.iter().position(|q| (l.verts[q.1].x as i32, l.verts[q.1].y as i32) == at).unwrap();
                let (wide, got) = pages.read(&l, quads.remove(n_th));
                let mut want = vec![0; wide * (shape.h as usize + 2)];
                t.points(&found, wide, &mut want[wide + 1..]);
                assert!(got == want, "{f:?} {c}");
            }
        }
        assert!(quads.is_empty());
    }
    fn some(r: &mut ft_base::Rng, n: usize, all: u32) -> (Font, String) {
        let c = |r: &mut ft_base::Rng| match r.below(4) {
            0 => 0x21 + r.below(0x240),
            1 => 0x4E00 + r.below(all),
            _ => 0xAC00 + r.below(all.min(11172)),
        };
        (NAMES[r.below(5) as usize].0, (0..n).filter_map(|_| char::from_u32(c(r))).collect())
    }
    /// Frame after frame with other letters: all that a frame shows is on the pages, whole and with a clear rim.
    #[test]
    fn pages() {
        let (mut t, mut p, mut r) = (all(), Pages(vec![vec![0xAA; 65536]; PAGES]), ft_base::Rng::new(7));
        for i in 0..400 {
            let lines = (0..8).map(|_| some(&mut r, 25, if i % 100 < 50 { 300 } else { 4000 })).collect::<Vec<_>>();
            check(&mut t, &mut p, &lines);
        }
        assert!(t.pages.len() <= 4, "{} pages", t.pages.len());
        // 1,600 letters at once, on more pages; then the ordinary again
        let lots = (0..64).map(|_| some(&mut r, 25, 9000)).collect::<Vec<_>>();
        check(&mut t, &mut p, &lots);
        check(&mut t, &mut p, &lots[..8]);
        t.begin();
        let mut l = List::default();
        for f in NAMES {
            for c in ('가'..='힣').step_by(3) {
                t.draw(&mut l, f.0, 0.0, 0.0, Rgba::WHITE, c.encode_utf8(&mut [0; 4]));
            }
        }
        p.take(t.uploads());
        check(&mut t, &mut p, &lots[..8]);
    }
    /// A line whose letters lie on several pages is one order for each page, and none at all for a page that is open already.
    #[test]
    fn orders() {
        let (mut t, mut p) = (all(), Pages(vec![vec![0; 65536]; PAGES]));
        let mut l = List::default();
        t.begin();
        let lots: String = ('가'..='힣').step_by(20).take(450).collect();
        for (i, c) in lots.chars().enumerate() {
            t.draw(&mut l, Font::Title, (i % 12) as f32 * 30.0, 0.0, Rgba::WHITE, c.encode_utf8(&mut [0; 4]));
        }
        p.take(t.uploads());
        // First and last letters of all these in turn
        let all: Vec<char> = lots.chars().collect();
        let line: String = (0..6).flat_map(|i| [all[i], all[all.len() - 1 - i]]).collect();
        l.clear(Rgba::BLACK);
        t.draw(&mut l, Font::Title, 0.0, 0.0, Rgba::WHITE, &line);
        let pages = |l: &List| quads(l).map(|q| q.0).collect::<std::collections::BTreeSet<_>>().len();
        assert_eq!((pages(&l), l.cmds.len(), quads(&l).count()), (2, 2, 12));
        // The next line begins with the page that the last one ended with
        t.draw(&mut l, Font::Title, 0.0, 40.0, Rgba::WHITE, &line);
        assert_eq!((l.cmds.len(), quads(&l).count()), (3, 24));
    }
    /// Letters of twice their size: every point four times, on whole points, beside the ordinary ones on the pages
    #[test]
    fn twice() {
        let (mut t, mut p) = (all(), Pages(vec![vec![0xAA; 65536]; PAGES]));
        for f in [Font::Small, Font::Body, Font::Bold] {
            let s = "여름 끝의 버스 뷁 Wgj1:20—漢";
            let mut l = List::default();
            l.clear(Rgba::BLACK);
            t.begin();
            assert_eq!(t.draw(&mut l, f, 3.0, 9.0, Rgba::WHITE, s) as i32, 3 + t.width(f, s));
            assert_eq!(t.twice(&mut l, f, 3.0, 40.0, Rgba::WHITE, s) as i32, 3 + 2 * t.width(f, s));
            p.take(t.uploads());
            // a font of its own is the same letters
            for (own, _) in [(Font::SmallTwice, f), (Font::BodyTwice, f)].iter().filter(|(a, f)| a.file().0 == *f) {
                let mut other = List::default();
                other.clear(Rgba::BLACK);
                t.draw(&mut other, *own, 3.0, 40.0, Rgba::WHITE, s);
                assert!(t.uploads().is_empty() && l.verts.ends_with(&other.verts));
                let (r, line) = (Rect::new(0.0, 0.0, 300.0, 40.0), t.line(f));
                assert_eq!((t.width(*own, s), t.line(*own)), (2 * t.width(f, s), (2 * line.0, 2 * line.1)));
                assert_eq!(t.centre(*own, r).y, 2.0 * t.centre(f, Rect { h: 20.0, ..r }).y);
            }
            let all: Vec<_> = quads(&l).map(|q| p.read(&l, q)).collect();
            let (one, two) = all.split_at(all.len() / 2);
            assert!(one.len() == two.len() && one.len() > 15);
            for ((w, a), (w2, b)) in one.iter().zip(two) {
                assert_eq!(2 * (w - 2) + 2, *w2);
                let dot = |x: usize, y: usize| if x == 0 || y == 0 { 0 } else { a[y.div_ceil(2) * w + x.div_ceil(2)] };
                assert!(b.iter().enumerate().all(|(i, &v)| v == dot(i % w2, i / w2)), "{f:?}");
            }
        }
    }
    /// A line that runs past behind a window: nothing outside, soft where it goes on, as ever where it ends.
    #[test]
    fn passing() {
        let mut t = all();
        let s = "아주 긴 제목이 창문 뒤로 지나간다 Wgj";
        let r = Rect::new(20.0, 9.0, 90.0, 0.0);
        let over = t.width(Font::Title, s) as f32 - r.w;
        for gone in 0..=over as i32 {
            let mut l = List::default();
            t.begin();
            t.pass(&mut l, Font::Title, r, gone as f32, Rgba::WHITE, s);
            assert!(l.verts.iter().all(|v| (320..=1760).contains(&v.x) && v.x & 15 == 0), "{gone}");
            let at = |x: i16| l.verts.iter().filter(|v| v.x == x).map(|v| v.rgba[3]).max();
            assert!(gone == 0 || at(320).is_none_or(|a| a == 0), "{gone}");
            assert!(gone == over as i32 || at(1760).is_none_or(|a| a == 0), "{gone}");
            assert!(l.verts.iter().all(|v| !(480..=1600).contains(&v.x) || v.rgba[3] == 255), "{gone}");
            // a letter that is cut shows the same points of its picture as a whole one
            assert!(l.verts.chunks(6).all(|q| q[2].u - q[0].u == q[2].x - q[0].x && q[2].x > q[0].x));
        }
    }
    /// A list that is not made again shows the same letters until `lost` says otherwise.
    #[test]
    fn kept() {
        let (mut t, mut p, mut r) = (all(), Pages(vec![vec![0; 65536]; PAGES]), ft_base::Rng::new(9));
        let mut l = List::default();
        l.clear(Rgba::BLACK);
        t.begin();
        t.draw(&mut l, Font::Title, 0.0, 0.0, Rgba::WHITE, "가나다라마바사 abc");
        p.take(t.uploads());
        let see = |p: &Pages| quads(&l).map(|q| p.read(&l, q)).collect::<Vec<_>>();
        let first = see(&p);
        let mut frames = 0;
        while !t.lost() {
            assert!(see(&p) == first && frames < 1000);
            check(&mut t, &mut p, &[some(&mut r, 10, 9000)]);
            frames += 1;
        }
        assert!(frames > 50);
    }
    /// Never beyond the width, whole points for pixel fonts, the right end where it belongs.
    #[test]
    fn inside() {
        let (mut t, mut r) = (all(), ft_base::Rng::new(3));
        for _ in 0..2000 {
            let n = 1 + r.below(14) as usize;
            let (f, s) = some(&mut r, n, 9000);
            let a = [Align::Left, Align::Middle, Align::Right][r.below(3) as usize];
            let (x, w) = (r.range(0.0, 200.0), r.below(170) as f32);
            let mut l = List::default();
            t.begin();
            t.draw_in(&mut List::default(), f, Rect::new(x, 30.3, w, 0.0), a, Rgba::WHITE, &s);
            feed(&mut t);
            t.draw_in(&mut l, f, Rect::new(x, 30.3, w, 0.0), a, Rgba::WHITE, &s);
            let full = t.width(f, &s) as f32;
            if l.verts.is_empty() {
                assert!(w < t.letter(f, '…') as f32 || full < 9.0);
                continue;
            }
            let left = l.verts.iter().map(|v| v.x).min().unwrap() as f32 / 16.0;
            let right = l.verts.iter().map(|v| v.x).max().unwrap() as f32 / 16.0;
            // Some letters, and those of the pen, reach a little into their neighbours
            assert!(left > x - 4.0 && right < x + w + 4.0, "{f:?} {s} {a:?}: {left}..{right} in {x}+{w}");
            assert!(f == Font::Pen || l.verts.iter().all(|v| v.x & 15 == 0 && v.y & 15 == 0));
            if a == Align::Right && full <= w {
                assert!(x + w - right < 18.0);
            }
        }
        assert!(['\u{200D}', '\n', '\u{301}'].iter().all(|&c| t.letter(Font::Pen, c) == 0));
        let from = |f, c| match t.seek(f, c).unwrap().from {
            From::First(n) => n,
            _ => usize::MAX,
        };
        for f in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen] {
            let nowhere = from(f, NOWHERE);
            assert!(nowhere != 0 && ['\u{E005}', '\u{F8FF}', '\u{10330}'].iter().all(|&c| from(f, c) == nowhere));
            for c in "\u{1F3B6}\u{1F499}\u{1F525}\u{1F6F8}\u{1F1F0}\u{1D4D0}\u{9AD9}\u{6FF5}".chars() {
                assert!(from(f, c) != nowhere, "{c} has a sign that is near to it");
            }
        }
    }
    /// Names in the languages of the world: none has a letter that is nowhere, and all of them come out of the files.
    #[test]
    fn names() {
        let mut t = all();
        for line in include_str!("../tests/names.txt").lines() {
            let name = turn::seen(line.split_once('\t').unwrap().1);
            for (f, c) in NAMES.iter().flat_map(|n| name.chars().map(move |c| (n.0, c))) {
                assert!(NOWHERE != near(c), "{line}: {c}");
                let mut found = t.seek(f, c).unwrap();
                if let From::Nowhere(n) = found.from {
                    let step = found.shape.step;
                    bring(&mut t, n);
                    found = t.seek(f, c).unwrap();
                    assert_eq!(found.shape.step, step, "the line does not move when its letters come");
                }
                let nowhere = t.seek(f, NOWHERE).unwrap();
                let same = matches!((found.from, nowhere.from), (From::First(a), From::First(b)) if a == b);
                assert!(!same || found.face != nowhere.face, "{line}: {c} U+{:04X} in {f:?}", c as u32);
            }
        }
    }
    /// Arabic letters meet: the line on which they stand has no hole where one ends and the next begins
    #[test]
    fn arabic_letters_meet() {
        let t = all();
        for f in [Font::Small, Font::Body, Font::Title] {
            let foot = t.line(f).1 as usize - 1;
            let both = "بتثجحخسشصضطظعغفقكلمنيپچکگیٹ".chars().map(|c| [c, 'ب'].into_iter().collect::<String>());
            for end in both.chain("ادذرزوآأإئؤة".chars().map(String::from)) {
                let word = String::from("ب") + &end;
                let (mut x, mut line, mut ends) = (8, 0u64, Vec::new());
                for c in turn::seen(&word).chars() {
                    let mut rows = [0; 16];
                    let (step, left) = t.dots(f, c, &mut rows);
                    line |= (rows[foot] as u64) << (x + left);
                    x += step;
                    ends.push(x);
                }
                ends.pop();
                assert!(ends.iter().all(|x| line >> (x - 1) & 3 == 3), "{word} in {f:?}: {line:b}, {ends:?}");
            }
        }
    }
    /// Letters on something askew are those of the line itself: joined, in order, each mark over its letter
    #[test]
    fn climbing() {
        let mut t = all();
        for (f, s) in
            [(Font::Body, "أُضيفت"), (Font::Title, "เพิ่มแล้ว"), (Font::Small, "נוסף abc"), (Font::Bold, "Đã thêm")]
        {
            let line = |t: &mut Type, askew: Option<f32>| {
                let mut l = List::default();
                match askew {
                    None => _ = t.draw(&mut l, f, 20.0, 30.0, Rgba::WHITE, s),
                    Some(k) => t.climb(&mut l, f, Rgba::WHITE, s, &|x| (20.0 + x, 30.0 - x * k)),
                }
                let mut all: Vec<_> = l.verts.iter().map(|v| (v.x, v.y, v.u, v.v)).collect();
                all.sort_unstable();
                all
            };
            let (flat, straight, askew) = (line(&mut t, None), line(&mut t, Some(0.0)), line(&mut t, Some(0.1)));
            assert!(flat.len() > 12 && flat == straight, "{s}");
            assert!(askew.iter().map(|v| (v.0, v.2, v.3)).eq(flat.iter().map(|v| (v.0, v.2, v.3))) || f == Font::Title);
            assert!(askew.iter().all(|v| v.1 % 16 == 0) && askew != flat, "{s}");
        }
    }
    /// What the program itself writes, as it stands on the screen, is in memory in every size: the words of all languages, the
    /// letters on the keys and on the strip beside a list. In the hand those come from its second file: nothing is printed by hand.
    #[test]
    fn words_of_the_screens() {
        let (mut t, root) = (all(), concat!(env!("CARGO_MANIFEST_DIR"), "/../../"));
        let hand = t.more[Font::Pen as usize].take().unwrap();
        t.more = Default::default();
        let read = |p: &str| std::fs::read_to_string([root, p].concat()).unwrap();
        let mut texts: Vec<(String, String)> = Vec::new();
        for f in std::fs::read_dir([root, "lang"].concat()).unwrap().map(|f| f.unwrap()) {
            if f.path().extension().is_some_and(|e| e == "tsv") {
                let name = f.path().to_str().unwrap().to_string();
                texts.push((std::fs::read_to_string(&name).unwrap(), name));
            }
        }
        assert!(texts.len() >= ft_text::tongue::ALL.len() - 2);
        texts.push((
            ft_text::tongue::ALL.iter().map(|t| t.name).collect::<Vec<_>>().join("\n"),
            "the names of the languages".into(),
        ));
        // the same files as KEYS in tools/fontworld.py; what stands between two quotation marks there is written, all else is not
        for p in ["view/src/keys/plans.rs", "table/src/kit/board.rs", "text/src/order.rs"] {
            let all = read(&format!("crates/{p}"));
            let code = all.split("#[cfg(test)]").next().unwrap().lines().filter(|l| !l.trim_start().starts_with("//"));
            let strings = code.flat_map(|l| l.split('"').skip(1).step_by(2)).filter(|s| !s.contains('\\'));
            texts.push((strings.collect::<Vec<_>>().join("\n"), p.into()));
        }
        let nowhere = NAMES.map(|f| t.seek(f.0, NOWHERE).unwrap());
        for (text, name) in &texts {
            let (mut seen, mut shown) = (std::collections::BTreeSet::new(), 0);
            text.lines().flat_map(|l| l.split('\t')).for_each(|s| seen.extend(turn::seen(s).chars()));
            for &c in &seen {
                for ((font, file), no) in NAMES.iter().zip(&nowhere) {
                    let found = t.seek(*font, c).unwrap();
                    let same = found.face == no.face
                        && matches!((found.from, no.from), (From::First(a), From::First(b)) if a == b);
                    if *font == Font::Pen && !name.ends_with("tsv") && hand.find(c).is_some() {
                        continue;
                    }
                    // points of vowels and joiners are nothing in any font
                    let nothing = (found.shape.w, found.shape.step) == (0, 0);
                    assert!(
                        nothing || !same && (found.face == *font || *font == Font::Bold),
                        "{c} {:04X} of {name} is not in {file}.ftf: run tools/font.py",
                        c as u32
                    );
                    shown += !nothing as usize;
                }
            }
            assert!(shown > 100, "{name}");
        }
    }
    #[test]
    fn how_high_a_line_stands() {
        let mut t = all();
        assert_eq!(t.high(Font::Small, " "), (0, 0));
        let (top, foot) = t.high(Font::Small, "가g");
        assert!(top >= 0 && foot <= 12, "{top} to {foot}");
        "ที่".chars().for_each(|c| _ = t.dots(Font::Small, c, &mut [0; 16]));
        feed(&mut t);
        let (top, foot) = t.high(Font::Small, "ที่");
        assert!(foot - top > 10, "{top} to {foot}");
    }
    /// Where a part of a line stands, also where the line runs from the right, has marks of its own or is cut
    #[test]
    fn a_part_of_a_line() {
        let t = all();
        let f = Font::Body;
        let w = |s: &str| t.width(f, s) as f32;
        let part = |s: &str, what: &str, room: f32| {
            let at = s.find(what).unwrap();
            t.part(f, room, s, at..at + what.len())
        };
        assert_eq!(part("Best of Live", "of", 200.0), Some((w("Best "), w("Best of"))));
        assert_eq!(part("하나 둘", "둘", 200.0), Some((w("하나 "), w("하나 둘"))));
        // on the screen: (Live) stands on the left
        let (hebrew, seen) = ("שיר אהבה (Live)", w("שיר אהבה (Live)"));
        assert_eq!(part(hebrew, "Live", 200.0), Some((w("("), w("(Live"))));
        assert_eq!(part(hebrew, "שיר", 200.0), Some((seen - w("שיר"), seen)));
        // a name from a Mac: two letters of the text are one
        assert_eq!(part("Cafe\u{301} Live", "Live", 200.0), Some((w("Café "), w("Café Live"))));
        // cut in the middle of the part, and before it
        let room = w("Best of…");
        assert_eq!(part("Best of Live", "of Live", room), Some((w("Best "), room)));
        assert_eq!(part("Best of Live", "Live", room), None);
        assert_eq!(t.part(f, 200.0, "Best", 9..12), None);
    }
    /// Lam and alef are one sign: a line that fits only because of that is not cut.
    #[test]
    fn shorter_than_its_letters() {
        let mut t = all();
        let name = "لا تنسى الأيام";
        let raw: i32 = name.chars().map(|c| t.letter(Font::Body, c)).sum();
        let wide = t.width(Font::Body, name);
        assert!(wide < raw);
        for (room, dots) in [(wide, 0), (wide - 1, 1)] {
            let mut l = List::default();
            for _ in 0..9 {
                l.clear(Rgba::BLACK);
                t.begin();
                t.draw_in(&mut l, Font::Body, Rect::new(0.0, 0.0, room as f32, 0.0), Align::Left, Rgba::WHITE, name);
                feed(&mut t);
            }
            let cell = t.hand(Font::Body, '…', false);
            let is_dots = |q: &(Tex, usize)| {
                (q.0, l.verts[q.1].u, l.verts[q.1].v) == (cell.page(), 16 * cell.u as i16, 16 * cell.v as i16)
            };
            assert_eq!(quads(&l).filter(is_dots).count(), dots, "{room} of {wide}");
        }
    }
    /// Handwriting on a sleeve whose letters lie on two pages: two orders, and every letter once
    #[test]
    fn written_on_things() {
        let mut t = all();
        t.begin();
        let near = |c: &char| t.faces[Font::Pen as usize].as_ref().unwrap().find(*c) != 0;
        let many: Vec<char> = ('가'..='힣').filter(near).take(400).collect();
        for c in &many {
            t.hand(Font::Pen, *c, false);
        }
        let on = |t: &mut Type, p: usize| {
            many.iter()
                .copied()
                .filter(|c| t.hand(Font::Pen, *c, false).page() == Tex::letters(p as u16))
                .take(6)
                .collect::<Vec<_>>()
        };
        let (a, b) = (on(&mut t, 0), on(&mut t, 1));
        assert_eq!((a.len(), b.len()), (6, 6));
        let name: String = a.iter().zip(&b).flat_map(|(a, b)| [*a, *b]).collect();
        let mut l = List::default();
        t.draw_on(&mut l, Font::Pen, Rgba::WHITE, &name, &|x, y| (x, y, 0.0));
        assert_eq!((l.cmds.len(), l.verts.len()), (2, 6 * 12));
    }
    /// Files with wrong bytes give wrong letters or an error, nothing else.
    #[test]
    fn damaged() {
        let (good, mut r) = (file("bold"), ft_base::Rng::new(5));
        let tables = Face::parse(good.clone()).unwrap().code as u32;
        for i in 0..400 {
            let mut d = good.clone();
            for _ in 0..1 + r.below(20) {
                let at = r.below(if i % 2 == 0 { tables } else { 5000 }) as usize;
                d[at] = r.next() as u8;
            }
            if i % 8 == 0 {
                d.truncate(r.below(good.len() as u32) as usize);
            }
            let mut t = Type::new();
            if t.add(Font::Body, d).is_ok() {
                let mut l = List::default();
                for _ in 0..20 {
                    t.begin();
                    t.draw(&mut l, Font::Title, 0.0, 0.0, Rgba::WHITE, &some(&mut r, 30, 11172).1);
                }
            }
        }
        let mut t = Type::new();
        assert_eq!(
            (t.letter(Font::Pen, 'a'), t.draw(&mut List::default(), Font::Body, 5.0, 0.0, Rgba::WHITE, "ab")),
            (0, 5.0)
        );
    }
}
