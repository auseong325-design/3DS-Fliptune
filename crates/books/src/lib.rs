// SPDX-License-Identifier: MIT
//! Worker-side document reader. Keep the source open beside the index.
//! Poll open_steps or Book::chapter once per worker turn. Drop to cancel.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{string::String, vec::Vec};
use core::{
    future::{poll_fn, Future},
    ops::Range,
    pin::Pin,
    task::{Context, Poll, Waker},
};
use ft_base::{Error, Res, Source, Step};
use ft_text::Charset;
mod archive;
mod hwp;
mod japanese;
mod legacy;
mod markup;
mod pager;
mod palm;
mod pdf;
mod state;
pub use pager::*;
pub use state::State;
const BAD: Error = Error::Bad("book");
use markup::Parser;

const CHUNK: usize = 16 * 1024;
const MAX: usize = 16 << 20;

pub fn step<T>(job: Pin<&mut impl Future<Output = Res<T>>>) -> Res<Result<T, Step>> {
    match job.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Pending => Ok(Err(Step::Did)),
        Poll::Ready(r) => r.map(Ok),
    }
}
pub fn finish<T>(job: impl Future<Output = Res<T>>) -> Res<T> {
    let mut f = core::pin::pin!(job);
    loop {
        if let Ok(done) = step(f.as_mut())? {
            return Ok(done);
        }
    }
}
async fn pause() {
    let mut ready = false;
    poll_fn(|_| if core::mem::replace(&mut ready, true) { Poll::Ready(()) } else { Poll::Pending }).await
}
fn reserve<T>(v: &mut Vec<T>, n: usize) -> Res<()> {
    v.try_reserve_exact(n).map_err(|_| Error::NoMemory)
}
fn push<T>(v: &mut Vec<T>, x: T, max: usize) -> Res<()> {
    if v.len() >= max {
        return Err(Error::TooBig);
    }
    if v.len() == v.capacity() {
        reserve(v, (max - v.len()).min(v.len().max(16)))?;
    }
    v.push(x);
    Ok(())
}
fn string(s: &str) -> Res<String> {
    let mut t = String::new();
    t.try_reserve_exact(s.len()).map_err(|_| Error::NoMemory)?;
    t.push_str(s);
    Ok(t)
}
fn short(s: &str, n: usize) -> &str {
    &s[..s.floor_char_boundary(n.min(s.len()))]
}
struct Input<'a> {
    src: &'a mut dyn Source,
    used: usize,
}
impl Input<'_> {
    async fn get(&mut self, off: u64, len: usize) -> Res<Vec<u8>> {
        if len as u64 > self.src.len().saturating_sub(off) {
            return Err(Error::Short);
        }
        let mut b = Vec::new();
        reserve(&mut b, len)?;
        b.resize(len, 0);
        let mut p = off;
        for part in b.chunks_mut(32768) {
            if self.used + part.len() > 98304 {
                pause().await;
                self.used = 0;
            }
            self.src.read_full(p, part)?;
            self.used += part.len();
            p += part.len() as u64;
        }
        Ok(b)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Markdown,
    Html,
    Fb2,
    Epub,
    Comic,
    Hwpx,
    Hwp,
    Mobi,
    Pdf,
    Rtf,
    Tcr,
    Pptx,
    Xlsx,
    Docx,
    Odt,
    Hml,
    Fodt,
    Csv,
    Tsv,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Place {
    pub chapter: u32,
    /// UTF-8 byte offset in the extracted text, including paragraph breaks.
    pub offset: u32,
}
#[derive(Debug)]
pub struct Target {
    pub title: String,
    pub place: Place,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Body,
    Heading(u8),
    Quote,
    Code,
    List(u8),
    Rule,
    Row,
    Picture(u32),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Plain,
    Strong,
    Emphasis,
    Ruby,
}
#[derive(Debug)]
pub struct Run {
    pub bytes: Range<usize>,
    pub style: Style,
}
#[derive(Debug)]
pub struct Paragraph {
    pub kind: Kind,
    pub bytes: Range<usize>,
}
#[derive(Default, Debug)]
pub struct Piece {
    pub start: Place,
    pub text: String,
    pub paragraphs: Vec<Paragraph>,
    pub runs: Vec<Run>,
    /// Links point into this book only.
    pub links: Vec<(Range<usize>, String)>,
    pub anchors: Vec<Target>,
    pub continued: bool,
}
/// Pass a borrowed sink to share the chapter parser across the index, links, search and reader.
/// Only completed pieces cross the callback boundary. No allocation is needed for the callback.
pub type PieceSink<'a> = dyn FnMut(Piece) -> Res<()> + Send + 'a;
impl Piece {
    /// Iterate the tab-separated cells of a row.
    pub fn cells<'a>(&'a self, row: &Paragraph) -> impl Iterator<Item = &'a str> {
        self.text.get(row.bytes.clone()).unwrap_or("").split('\t')
    }
    fn add(&mut self, s: &str, style: Style) -> Res<()> {
        if s.is_empty() {
            return Ok(());
        }
        if self.text.len() + s.len() > 131072 {
            return Err(Error::TooBig);
        }
        let start = self.text.len();
        self.text.try_reserve(s.len()).map_err(|_| Error::NoMemory)?;
        self.text.push_str(s);
        if let Some(r) = self.runs.last_mut().filter(|r| r.style == style && r.bytes.end == start) {
            r.bytes.end = self.text.len();
            return Ok(());
        }
        push(&mut self.runs, Run { bytes: start..self.text.len(), style }, 8192)
    }
    fn line(&mut self, start: usize, kind: Kind, more: bool) -> Res<()> {
        if start == self.text.len() && !matches!(kind, Kind::Rule | Kind::Picture(_) | Kind::Code) {
            return Ok(());
        }
        let end = self.text.len();
        push(&mut self.paragraphs, Paragraph { bytes: start..end, kind }, 8192)?;
        if !more {
            self.add("\n", Style::Plain)?
        }
        Ok(())
    }
    fn anchor(&mut self, id: &str) -> Res<()> {
        if self.anchors.len() < 256 && !id.is_empty() && id.len() <= 256 {
            let place = Place { chapter: self.start.chapter, offset: self.start.offset + self.text.len() as u32 };
            push(&mut self.anchors, Target { title: string(id)?, place }, 256)?
        }
        Ok(())
    }
    fn link(&mut self, start: usize, url: &str) -> Res<()> {
        if !url.is_empty() && url.len() <= 256 && !url.contains(':') && !url.starts_with("//") && self.links.len() < 256
        {
            push(&mut self.links, (start..self.text.len(), string(url)?), 256)?
        }
        Ok(())
    }
}
pub struct Book {
    pages: u32,
    pdf: Option<pdf::Pdf>,
    palm: Option<palm::Palm>,
    hwp: Option<hwp::Hwp>,
    archive: archive::Archive,
    pub format: Format,
    pub toc: Vec<Target>,
    /// What the book calls itself, and who wrote it; empty when it does not say
    pub title: String,
    pub author: String,
    /// The picture on its cover, for `picture`
    pub cover: Option<u32>,
    size: usize,
    encoding: Option<Charset>,
    euc_jp: bool,
}
fn ext(name: &str, choices: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| choices.split_whitespace().any(|x| x.eq_ignore_ascii_case(e)))
}
fn guess(b: &[u8]) -> Charset {
    if b.starts_with(&[255, 254]) {
        Charset::Utf16Le
    } else if b.starts_with(&[254, 255]) {
        Charset::Utf16Be
    } else {
        if core::str::from_utf8(b).err().is_none_or(|e| e.error_len().is_none()) {
            Charset::Utf8
        } else {
            ft_text::charset::guess(b)
        }
    }
}
fn decode(b: &[u8], enc: Charset) -> String {
    match enc {
        Charset::Utf8 => String::from_utf8_lossy(b).into_owned(),
        Charset::Utf16Le | Charset::Utf16Be => char::decode_utf16(b.as_chunks::<2>().0.iter().map(|p| {
            if enc == Charset::Utf16Le {
                u16::from_le_bytes([p[0], p[1]])
            } else {
                u16::from_be_bytes([p[0], p[1]])
            }
        }))
        .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect(),
        _ => ft_text::charset::decode(b, enc),
    }
}
pub fn open(src: &mut dyn Source, name: &str) -> Res<Book> {
    finish(open_steps(src, name))
}
pub async fn open_steps(src: &mut dyn Source, name: &str) -> Res<Book> {
    open_encoded(src, name, None).await
}
/// Override the encoding of a stand-alone text file when its bytes are ambiguous.
pub async fn open_encoded(src: &mut dyn Source, name: &str, encoding: Option<Charset>) -> Res<Book> {
    let size = usize::try_from(src.len()).map_err(|_| Error::TooBig)?;
    if size == 0 {
        return Err(Error::Short);
    }
    let mut input = Input { src, used: 0 };
    let h = input.get(0, 4096.min(size)).await?;
    let mut book = Book {
        pages: 0,
        hwp: None,
        palm: None,
        pdf: None,
        archive: archive::Archive::default(),
        format: Format::Text,
        size,
        toc: Vec::new(),
        title: String::new(),
        author: String::new(),
        cover: None,
        encoding: None,
        euc_jp: false,
    };
    if h.starts_with(b"DSPG") || ext(name, "dspg") {
        book.pages = ft_image::pages::count(&h, size as u64)?;
        book.format = Format::Comic;
        book.cover = Some(0);
        return Ok(book);
    }
    if h.starts_with(b"%PDF-") {
        let pdf = pdf::Pdf::open(&mut input).await?;
        book.format = if pdf.comic(&mut input).await? { Format::Comic } else { Format::Pdf };
        book.pdf = Some(pdf);
        return Ok(book);
    }
    if matches!(h.get(60..68), Some(b"BOOKMOBI" | b"TEXtREAd")) {
        book.format = Format::Mobi;
        book.palm = Some(palm::Palm::open(&mut input, &h).await?);
        return Ok(book);
    }
    if h.starts_with(b"HWP Document File") {
        return Err(Error::Unsupported("old HWP"));
    }
    if h.starts_with(b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1") {
        book.format = Format::Hwp;
        book.hwp = Some(hwp::Hwp::open(&mut input, &h).await?);
        return Ok(book);
    }
    if h.starts_with(b"PK\x03\x04") {
        archive::Archive::zip(&mut input, &mut book).await?;
        return Ok(book);
    }
    if h.get(257..262) == Some(b"ustar") {
        archive::Archive::tar(&mut input, &mut book).await?;
        return Ok(book);
    }
    if h.starts_with(b"Rar!") || h.starts_with(b"7z") {
        return Err(Error::Unsupported("archive type"));
    }
    if ext(name, "tar cbt") && !h.starts_with(b"!!8-Bit!!") {
        archive::Archive::tar(&mut input, &mut book).await?;
        return Ok(book);
    }
    // their beginning would have said so
    if ext(name, "cbr cb7 rar 7z") {
        return Err(Error::Unsupported("archive type"));
    }
    if ext(name, "epub kepub cbz fbz zip docx odt pptx pptm ppsx xlsx xlsm hwpx hwp hwt pdf") {
        return Err(Error::Bad("beginning"));
    }
    if size > MAX {
        return Err(Error::TooBig);
    }
    if h.starts_with(b"!!8-Bit!!") {
        book.format = Format::Tcr;
        return Ok(book);
    }
    if h.starts_with(b"{\\rtf") {
        book.format = Format::Rtf;
        return Ok(book);
    }
    if ext(name, "azw azw3 kf8 mobi pdb prc") && h.contains(&0) {
        book.format = Format::Mobi;
        book.palm = Some(palm::Palm::open(&mut input, &h).await?);
        return Ok(book);
    }
    let enc = encoding.unwrap_or_else(|| guess(&h));
    let head = decode(&h, enc).to_ascii_lowercase();
    let t = head.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    book.format = if t.contains("<hwpml") || ext(name, "hml") {
        Format::Hml
    } else if t.contains("<office:document") || ext(name, "fodt") {
        Format::Fodt
    } else if t.contains("<fictionbook") || ext(name, "fb2") {
        Format::Fb2
    } else if t.starts_with("<!doctype html")
        || t.starts_with("<html")
        || t.contains("<body")
        || ext(name, "html xhtml htm xht")
    {
        Format::Html
    } else if ext(name, "md markdown mdown") {
        Format::Markdown
    } else if ext(name, "csv") {
        Format::Csv
    } else if ext(name, "tsv") {
        Format::Tsv
    } else if ext(name, "txt text log nfo srt vtt ass lrc ini json xml yaml yml toml rst")
        || !h.contains(&0)
        || matches!(enc, Charset::Utf16Le | Charset::Utf16Be)
    {
        Format::Text
    } else {
        return Err(Error::Unsupported("book format"));
    };
    book.euc_jp = encoding.is_none()
        && !matches!(enc, Charset::Utf8 | Charset::Utf16Le | Charset::Utf16Be)
        && japanese::likely(&h);
    let mut set = enc;
    if encoding.is_none() && !matches!(enc, Charset::Utf8 | Charset::Utf16Le | Charset::Utf16Be | Charset::Cp949) {
        let korean = decode(&h, Charset::Cp949);
        let preferred = decode(&h, enc);
        let hangul = korean.chars().any(|c| matches!(c,'가'..='힣'|'ㄱ'..='ㆎ'));
        let kana = preferred.chars().filter(|c| matches!(c, 'ぁ'..='ヾ')).count();
        if !korean.contains(char::REPLACEMENT_CHARACTER)
            && (preferred.contains(char::REPLACEMENT_CHARACTER)
                || hangul
                    && (enc != Charset::Cp932 || kana < 3)
                    && (enc != Charset::Gbk
                        || korean.chars().any(|c| matches!(c, 'ㄱ'..='ㆎ'))
                        || h.iter().any(|c| (0x81..=0xa0).contains(c))))
        {
            set = Charset::Cp949;
        }
    }
    book.encoding = Some(if book.euc_jp { Charset::Cp949 } else { set });
    let mut toc = Vec::new();
    pause().await;
    let headings: &mut PieceSink<'_> = &mut |piece| {
        for p in &piece.paragraphs {
            if matches!(p.kind, Kind::Heading(_)) && toc.len() < 512 {
                push(
                    &mut toc,
                    Target {
                        title: string(short(&piece.text[p.bytes.clone()], 160))?,
                        place: Place { chapter: 0, offset: piece.start.offset + p.bytes.start as u32 },
                    },
                    512,
                )?
            }
        }
        Ok(())
    };
    book.chapter(input.src, 0, headings).await?;
    book.toc = toc;
    Ok(book)
}
impl Book {
    /// A scanned PDF uses comic controls but keeps PDF positions on the card.
    pub fn is_pdf(&self) -> bool {
        self.pdf.is_some()
    }
    pub fn chapters(&self) -> usize {
        if self.pages != 0 {
            return self.pages as usize;
        }
        if let Some(pdf) = &self.pdf {
            return pdf.pages.len();
        }
        self.hwp.as_ref().map_or(self.archive.order.len().max(1), |h| h.sections.len())
    }
    /// About how much text a chapter has, for how far one has read; the parts of one book can be compared with each other.
    pub fn length(&self, index: usize) -> u32 {
        if let Some(&i) = self.archive.order.get(index) {
            return if self.format == Format::Comic { 1 } else { self.archive.files[i].size.max(1) as u32 };
        }
        if self.pages != 0 || self.pdf.is_some() || self.hwp.is_some() {
            return 1;
        }
        // in UTF-8, as places are counted
        let half = match self.encoding {
            Some(Charset::Utf8) | None => 2,
            _ => 3,
        };
        (self.size as u64 * half / 2).clamp(1, u32::MAX as u64) as u32
    }
    /// The callback may move the piece into a queue. No piece is retained by the reader.
    pub async fn chapter(&self, src: &mut dyn Source, index: usize, mut emit: impl FnMut(Piece) -> Res<()>) -> Res<()> {
        if index >= self.chapters() {
            return Err(Error::Missing);
        }
        let mut input = Input { src, used: 0 };
        if self.pages != 0 {
            let mut page = Piece { start: Place { chapter: index as u32, offset: 0 }, ..Piece::default() };
            page.line(0, Kind::Picture(index as u32), false)?;
            return emit(page);
        }
        if self.format == Format::Rtf {
            return legacy::rtf(&mut input, &mut emit).await;
        }
        if self.format == Format::Tcr {
            return legacy::tcr(&mut input, &mut emit).await;
        }
        if let Some(p) = &self.pdf {
            return p.read(&mut input, index, &mut emit).await;
        }
        if let Some(p) = &self.palm {
            return p.read(&mut input, &mut emit).await;
        }
        if let Some(h) = &self.hwp {
            return h.read(&mut input, index, &mut emit).await;
        }
        if !self.archive.order.is_empty() {
            return self.archive.read(&mut input, index, self.format, &mut emit).await;
        }
        let mut parser = Parser::new(self.format, index);
        let mut at = 0;
        while at < self.size {
            let b = input.get(at as u64, CHUNK.min(self.size - at)).await?;
            let enc = self.encoding.unwrap_or_else(|| guess(&b));
            let n = boundary(&b, enc, at + b.len() == self.size);
            let text = if self.euc_jp { japanese::decode_euc(&b[..n])? } else { decode(&b[..n], enc) };
            at += n;
            parser.feed(&text, at == self.size, &mut emit).await?;
        }
        Ok(())
    }
}
fn boundary(b: &[u8], enc: Charset, last: bool) -> usize {
    if last || b.len() < 4 {
        return b.len();
    }
    match enc {
        Charset::Utf8 => core::str::from_utf8(b)
            .err()
            .filter(|e| e.error_len().is_none())
            .map_or(b.len(), |e| e.valid_up_to().max(1)),
        Charset::Utf16Le | Charset::Utf16Be => {
            let n = b.len() & !1;
            let high = b[n - if enc == Charset::Utf16Le { 1 } else { 2 }];
            if (0xd8..=0xdb).contains(&high) {
                n - 2
            } else {
                n
            }
        }
        _ => {
            let mut i = 0;
            while i < b.len() {
                let a = b[i];
                let two = match enc {
                    Charset::Cp932 => matches!(a,0x81..=0x9f|0xe0..=0xfc),
                    Charset::Cp1252 => false,
                    _ => a >= 0x81,
                };
                if two && i + 1 == b.len() {
                    break;
                }
                i += 1 + two as usize;
            }
            i
        }
    }
}
