// SPDX-License-Identifier: GPL-3.0-only
//! A book that is open: the worker holds the file and answers questions about it, one short step at a time. The text comes in
//! `Leaf`s of some 30 KB, cut between paragraphs and always at the same places.
use alloc::{boxed::Box, collections::VecDeque, string::String, sync::Arc, vec::Vec};
use core::{
    cell::RefCell,
    future::{poll_fn, Future},
    ops::Range,
    pin::Pin,
    task::{Context, Poll, Waker},
};
use ft_base::{
    sync::{Held, Try},
    Error, Res, Source,
};
use ft_books::{Book, Format, Kind, Piece, Place, Style};
use ft_image::Fit;
use ft_text::Charset;
use ft_view::{
    work::{Bench, Go, Job, Watch, Work},
    Intent,
};

/// Milliseconds until a job that found the card busy, or nobody with a question, looks again
const BUSY: u32 = 100;
const IDLE: u32 = 20;
const HEARD: u32 = 60;
/// and until a file that could not be read any more is opened again: the card may be back
const AGAIN: u32 = 4000;
/// A leaf ends with the first paragraph after so many bytes, and at the latest after so many
const LEAF: usize = 24 << 10;
const MOST: usize = 96 << 10;
/// A paragraph that is longer is laid out in parts of this length: a file without line ends must not stop the screen.
const PART: usize = 3 << 10;
/// Memory for decoding one picture; the largest are enlarged pages of nearly 1000 x 625 points, three bytes each
const ROOM: usize = 2200 << 10;

fn reserve<T>(v: &mut Vec<T>, n: usize) -> Res<()> {
    v.try_reserve(n).map_err(|_| Error::NoMemory)
}
pub struct Par {
    pub kind: Kind,
    pub bytes: Range<usize>,
    /// It goes on with the one before it.
    pub goes_on: bool,
}
/// Some of the text of a chapter
#[derive(Default)]
pub struct Leaf {
    pub chapter: u32,
    pub start: u32,
    pub text: String,
    pub pars: Vec<Par>,
    /// Only what is not plain
    pub runs: Vec<(Range<usize>, Style)>,
    pub links: Vec<(Range<usize>, String)>,
    /// How large its pictures are in points; one that cannot be shown is not here.
    pub sizes: Vec<(u32, (u16, u16))>,
    /// Nothing comes after it in this chapter.
    pub last: bool,
    /// Why the rest of this chapter cannot be read
    pub bad: Option<Error>,
    /// Entries of the contents that turned out to be in it, or in the chapter before it
    pub entries: Vec<(usize, Place)>,
}
impl Leaf {
    pub fn end(&self) -> u32 {
        self.start + self.text.len() as u32
    }
    pub fn place(&self, at: usize) -> Place {
        Place { chapter: self.chapter, offset: self.start + at as u32 }
    }
    pub fn size(&self, picture: u32) -> Option<(u16, u16)> {
        self.sizes.iter().find(|s| s.0 == picture).map(|s| s.1)
    }
    /// The picture, if the whole chapter is nothing else: a page of a comic
    pub fn plate(&self) -> Option<(u32, (u16, u16))> {
        match &self.pars[..] {
            [Par { kind: Kind::Picture(id), .. }] if self.last && self.start == 0 => Some((*id, self.size(*id)?)),
            _ => None,
        }
    }
    fn add(&mut self, p: Piece) -> Res<()> {
        let base = self.text.len();
        self.text.try_reserve(p.text.len()).map_err(|_| Error::NoMemory)?;
        self.text.push_str(&p.text);
        let moved = |r: &Range<usize>| r.start + base..r.end + base;
        for (i, q) in p.paragraphs.iter().enumerate() {
            let mut r = moved(&q.bytes);
            let mut goes_on = i == 0 && p.continued;
            if let Some(before) = self.pars.last_mut().filter(|b| goes_on && b.kind == q.kind && b.bytes.end == r.start)
            {
                if before.bytes.len() < PART {
                    before.bytes.end = r.end;
                    r = before.bytes.clone();
                    goes_on = before.goes_on;
                    self.pars.pop();
                }
            }
            while r.len() > PART * 3 / 2 && q.kind != Kind::Row {
                let near = self.text.floor_char_boundary(r.start + PART);
                let cut = self.text[r.start..near].rfind(". ").map_or(near, |i| r.start + i + 2);
                reserve(&mut self.pars, 1)?;
                self.pars.push(Par { kind: q.kind, bytes: r.start..cut, goes_on });
                (r.start, goes_on) = (cut, true);
            }
            reserve(&mut self.pars, 1)?;
            self.pars.push(Par { kind: q.kind, bytes: r, goes_on });
        }
        let styled = p.runs.iter().filter(|r| r.style != Style::Plain);
        self.runs.extend(styled.map(|r| (moved(&r.bytes), r.style)));
        self.links.extend(p.links.iter().map(|(r, to)| (moved(r), to.clone())));
        Ok(())
    }
}
struct Gather {
    book: Arc<Book>,
    leaf: Leaf,
    out: Arc<Try<VecDeque<Leaf>>>,
}
impl Gather {
    fn hand_on(&mut self, last: bool) {
        let next = Leaf { chapter: self.leaf.chapter, start: self.leaf.end(), ..Leaf::default() };
        let mut done = core::mem::replace(&mut self.leaf, next);
        done.last = last;
        with(&self.out, |o| o.push_back(done));
    }
    fn add(&mut self, p: Piece) -> Res<()> {
        let n = self.leaf.text.len();
        if n >= LEAF && !p.continued || n + p.text.len() > MOST && n > 0 {
            self.hand_on(false);
        }
        if !p.anchors.is_empty() {
            for (i, _) in self.book.toc.iter().enumerate().filter(|t| t.1.place.chapter == self.leaf.chapter) {
                let id = self.book.fragment(i);
                if let Some(a) = p.anchors.iter().find(|a| !id.is_empty() && a.title == id) {
                    self.leaf.entries.push((i, a.place));
                }
            }
        }
        self.leaf.add(p)
    }
}

/// A picture as large as it will be drawn: number, and the frame it fits into
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub id: u32,
    pub within: (u16, u16),
}
/// RGB565 in tiles, both sides filled up to whole tiles
pub struct Laid {
    pub size: (u16, u16),
    pub tiles: Vec<u8>,
}
pub enum Ask {
    /// The leaf with this place in it, or the last one of the chapter
    Leaf(Place),
    /// Where an entry of the contents, a link of a chapter, a word is
    Entry(usize),
    Link(u32, String),
    Word {
        word: String,
        from: Place,
        back: bool,
    },
    Picture(Wanted),
}
impl Ask {
    fn is_question(&self) -> bool {
        !matches!(self, Ask::Leaf(_) | Ask::Picture(_))
    }
}
pub enum News {
    /// Also once more, after the card was away: then everything that was asked before is forgotten.
    Open(Info),
    /// It cannot be opened, or not be read any more.
    Failed(Error),
    Leaf(Leaf),
    Place(Option<Place>),
    Entry(usize, Place),
    Picture(Wanted, Res<Laid>),
}
pub struct Info {
    pub format: Format,
    pub pdf: bool,
    pub title: String,
    pub author: String,
    pub cover: Option<u32>,
    /// How much of the book each chapter is
    pub lengths: Vec<u32>,
    pub toc: Vec<Entry>,
}
pub struct Entry {
    pub name: String,
    pub place: Place,
    /// Not only the chapter, but where in it
    pub sure: bool,
}
#[derive(Default)]
struct Desk {
    asks: VecDeque<Ask>,
    news: Vec<News>,
    ended: bool,
    /// Another number: what was asked before does not matter any more.
    round: u32,
}
/// Only for the worker: the page goes before it and holds one of these for no longer than it takes to look. The other way round the
/// page would keep the worker, on the same core, from ever giving it back.
pub(super) fn with<T, R>(t: &Try<T>, f: impl FnOnce(&mut T) -> R) -> R {
    loop {
        if let Some(mut v) = t.get() {
            return f(&mut v);
        }
        core::hint::spin_loop();
    }
}

/// The side of the page
pub struct Reading {
    work: Watch,
    desk: Arc<Try<Desk>>,
    /// The worker was at the desk when this was to be put there: whether everything before it is to be forgotten, and what comes then
    late: RefCell<(bool, Vec<Ask>)>,
}
#[test]
fn a_lost_reader_reports_the_interruption_once() {
    let mut out = Vec::new();
    let r = Reading::new("/a.txt", "a.txt", None, &mut out);
    out.clear();
    assert!(matches!(r.news().as_slice(), [News::Failed(Error::Stopped)]));
    assert!(r.news().is_empty());
}
impl Reading {
    /// `name`: whose ending says what is in it; `charset`: when the listener knows better
    pub fn new(path: &str, name: &str, charset: Option<Charset>, out: &mut Vec<Intent>) -> Reading {
        let desk = Arc::new(Try::new(Desk::default()));
        let job = Reader {
            path: path.into(),
            name: name.into(),
            charset,
            desk: desk.clone(),
            round: 0,
            source: None,
            book: None,
            opening: None,
            stream: None,
            leaf: None,
            measure: None,
            side: None,
            question: false,
            told: false,
            again: false,
            lost: 0,
            anew: false,
        };
        let work = Work::new(job);
        let watch = work.send(out);
        Reading { work: watch, desk, late: RefCell::default() }
    }
    fn at_desk(&self) -> Option<Held<'_, Desk>> {
        let mut d = self.desk.get()?;
        let mut late = self.late.borrow_mut();
        if core::mem::take(&mut late.0) {
            d.asks.retain(Ask::is_question);
            d.news.retain(|n| !matches!(n, News::Leaf(_) | News::Picture(..)));
            d.round = d.round.wrapping_add(1);
        }
        d.asks.extend(late.1.drain(..));
        Some(d)
    }
    pub fn ask(&self, a: Ask) {
        self.late.borrow_mut().1.push(a);
        self.at_desk();
    }
    /// Forgets the text and the pictures that were asked for, but not where somebody wants to go.
    pub fn hush(&self) {
        let mut late = self.late.borrow_mut();
        late.0 = true;
        late.1.retain(Ask::is_question);
        drop(late);
        self.at_desk();
    }
    pub fn news(&self) -> Vec<News> {
        let Some(mut d) = self.at_desk() else { return Vec::new() };
        if !d.ended && self.work.is_over() {
            d.ended = true;
            d.news.push(News::Failed(Error::Stopped));
        }
        core::mem::take(&mut d.news)
    }
    /// Somebody else has the desk meanwhile.
    #[cfg(test)]
    pub fn at_the_desk(&self, f: impl FnOnce()) {
        let _his = self.desk.get().unwrap();
        f()
    }
    /// The worker does not know everything yet: `news` has to be asked again soon.
    pub fn owes(&self) -> bool {
        let late = self.late.borrow();
        late.0 || !late.1.is_empty()
    }
}
impl Drop for Reading {
    fn drop(&mut self) {
        self.work.stop();
    }
}

/// The one open file, for the text and for the pictures in it
#[derive(Clone)]
struct Same(Arc<Try<Box<dyn Source>>>);
impl Source for Same {
    fn len(&self) -> u64 {
        with(&self.0, |s| s.len())
    }
    fn read_at(&mut self, at: u64, buf: &mut [u8]) -> Res<usize> {
        with(&self.0, |s| s.read_at(at, buf))
    }
}
type Task<T> = Pin<Box<dyn Future<Output = Res<T>> + Send>>;
fn poll<T>(t: &mut Task<T>) -> Option<Res<T>> {
    match t.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(r) => Some(r),
        Poll::Pending => None,
    }
}
/// The rest belongs to the next step.
async fn pause() {
    let mut again = false;
    poll_fn(|_| if core::mem::replace(&mut again, true) { Poll::Ready(()) } else { Poll::Pending }).await
}
/// A chapter that is being read, from its beginning on
struct Stream {
    chapter: u32,
    /// What came before this place was handed over or left out.
    at: u32,
    task: Option<Task<()>>,
    ready: Arc<Try<VecDeque<Leaf>>>,
    /// Of leaves that were left out
    entries: Vec<(usize, Place)>,
}
impl Stream {
    fn new(book: Arc<Book>, mut src: Same, chapter: u32) -> Stream {
        let ready = Arc::new(Try::new(VecDeque::new()));
        let leaf = Leaf { chapter, ..Leaf::default() };
        let mut all = Gather { book: book.clone(), leaf, out: ready.clone() };
        let task = Box::pin(async move {
            let append: &mut ft_books::PieceSink<'_> = &mut |p| all.add(p);
            let read = book.chapter(&mut src, chapter as usize, append).await;
            // the other chapters may be sound
            match read {
                Err(e @ (Error::Io(_) | Error::NoMemory)) => return Err(e),
                other => all.leaf.bad = other.err().map(of_the_book),
            }
            all.hand_on(true);
            Ok(())
        });
        Stream { chapter, at: 0, task: Some(task), ready, entries: Vec::new() }
    }
}
struct Reader {
    path: String,
    name: String,
    charset: Option<Charset>,
    desk: Arc<Try<Desk>>,
    round: u32,
    source: Option<Same>,
    book: Option<Arc<Book>>,
    opening: Option<Task<Book>>,
    stream: Option<Stream>,
    leaf: Option<Place>,
    /// Text that has come, while its pictures are measured
    measure: Option<Task<News>>,
    side: Option<Task<News>>,
    /// That is the answer to a question.
    question: bool,
    /// There are answers since the last rest, and the one who asked has to be woken for them.
    told: bool,
    again: bool,
    /// The card is away: 2 until the page has been woken for that, 1 until it is time to look again
    lost: u8,
    /// It has been away: what was asked before is asked again.
    anew: bool,
}
impl Reader {
    fn tell(&mut self, n: News) {
        self.told = true;
        with(&self.desk, |d| {
            d.ended = matches!(n, News::Failed(_));
            d.news.push(n);
        });
    }
    fn open(&mut self, b: &Bench) -> Res<Go> {
        let Some(card) = b.reading() else { return Ok(Go::Wait(BUSY)) };
        let Some(task) = &mut self.opening else {
            // A cached shelf or a direct request may still name the PDF or archive.
            let prepared = super::find::prepared(&self.path).then(|| ft_image::companion(&self.path)).flatten();
            let file = match prepared.and_then(|p| card.open(&p).ok()) {
                Some(f) => f,
                None => card.open(&self.path)?,
            };
            let src = Same(Arc::new(Try::new(file)));
            let (mut s, name, charset) = (src.clone(), self.name.clone(), self.charset);
            self.source = Some(src);
            self.opening = Some(Box::pin(async move { ft_books::open_encoded(&mut s, &name, charset).await }));
            return Ok(Go::On);
        };
        let Some(book) = poll(task) else { return Ok(Go::On) };
        self.opening = None;
        let mut book = book.map_err(of_the_book)?;
        let toc = core::mem::take(&mut book.toc);
        let mut lengths = Vec::new();
        reserve(&mut lengths, book.chapters())?;
        lengths.extend((0..book.chapters()).map(|i| book.length(i)));
        let info = Info {
            format: book.format,
            pdf: book.is_pdf(),
            title: core::mem::take(&mut book.title),
            author: core::mem::take(&mut book.author),
            cover: book.cover,
            lengths,
            toc: Vec::new(),
        };
        // `toc_place` looks into it
        book.toc = toc;
        let entry = |(i, t): (usize, &ft_books::Target)| Entry {
            name: t.title.clone(),
            place: t.place,
            sure: book.fragment(i).is_empty(),
        };
        let info = Info { toc: book.toc.iter().enumerate().map(entry).collect(), ..info };
        self.book = Some(Arc::new(book));
        if core::mem::take(&mut self.anew) {
            with(&self.desk, |d| d.asks.clear());
        }
        self.tell(News::Open(info));
        Ok(Go::On)
    }
    /// Goes on reading until the leaf with this place has come.
    fn text(&mut self, book: &Arc<Book>, src: &Same, to: Place) -> Res<Option<Leaf>> {
        let fits = |s: &&mut Stream| s.chapter == to.chapter && s.at <= to.offset;
        let s = match self.stream.as_mut().filter(fits) {
            Some(s) => s,
            None => self.stream.insert(Stream::new(book.clone(), src.clone(), to.chapter)),
        };
        while let Some(mut l) = with(&s.ready, |r| r.pop_front()) {
            s.at = l.end();
            s.entries.append(&mut l.entries);
            if l.last || l.end() > to.offset {
                l.entries = core::mem::take(&mut s.entries);
                return Ok(Some(l));
            }
        }
        match &mut s.task {
            Some(t) => {
                if let Some(end) = poll(t) {
                    s.task = None;
                    end?;
                }
                Ok(None)
            }
            // the end was handed over before: once more from the beginning
            None => {
                self.stream = None;
                Ok(None)
            }
        }
    }
    fn begin(&mut self, a: Ask) {
        let (Some(book), Some(src)) = (self.book.clone(), self.source.clone()) else { return };
        let mut s = src.clone();
        self.question = a.is_question();
        self.side = Some(match a {
            Ask::Leaf(p) => {
                self.leaf = Some(p);
                return;
            }
            Ask::Entry(i) => Box::pin(async move {
                // a book may name a place that it does not have; the chapter is there
                let near = || book.toc.get(i).map_or(Place::default(), |t| t.place);
                Ok(News::Entry(i, book.toc_place(&mut s, i).await.unwrap_or_else(|_| near())))
            }),
            Ask::Link(chapter, to) => {
                Box::pin(async move { Ok(News::Place(book.follow(&mut s, chapter as usize, &to).await.ok())) })
            }
            Ask::Word { word, from, back } => {
                // a damaged chapter ends the search, not the reading
                Box::pin(async move {
                    Ok(News::Place(sound(book.search(&mut s, from, &word, back).await)?.unwrap_or(None)))
                })
            }
            Ask::Picture(w) => Box::pin(async move {
                let result = sound(picture(&book, src, w).await)?.map_err(|e| match e {
                    Error::NoMemory | Error::Missing => e,
                    _ => book.picture_kind(w.id).map_or(e, Error::Unsupported),
                });
                Ok(News::Picture(w, result))
            }),
        });
    }
    fn answer(&mut self) -> Res<Go> {
        let (Some(book), Some(src)) = (self.book.clone(), self.source.clone()) else { return Ok(Go::Over) };
        // a page is laid out as soon as there is text; a picture that is being decoded lets it pass
        if self.leaf.is_none() && self.measure.is_none() && !(self.question && self.side.is_some()) {
            self.leaf = with(&self.desk, |d| {
                let i = d.asks.iter().position(|a| !matches!(a, Ask::Picture(_)))?;
                match d.asks[i] {
                    Ask::Leaf(p) => d.asks.remove(i).map(|_| p),
                    _ => None,
                }
            });
        }
        if let Some(to) = self.leaf {
            if let Some(leaf) = self.text(&book, &src, to)? {
                self.leaf = None;
                self.measure = Some(Box::pin(async move { measured(&book, src, leaf).await.map(News::Leaf) }));
            }
            return Ok(Go::On);
        }
        if let Some(t) = &mut self.measure {
            if let Some(news) = poll(t) {
                self.measure = None;
                self.tell(news?);
            }
            return Ok(Go::On);
        }
        if let Some(t) = &mut self.side {
            if let Some(news) = poll(t) {
                self.side = None;
                self.tell(news?);
            }
            return Ok(Go::On);
        }
        match with(&self.desk, |d| d.asks.pop_front()) {
            Some(a) => {
                self.begin(a);
                Ok(Go::On)
            }
            // the main thread is told only now and then that a job goes on, and may have missed the last answer
            None if core::mem::take(&mut self.told) => {
                self.again = true;
                Ok(Go::Wait(HEARD))
            }
            None if core::mem::take(&mut self.again) => Ok(Go::On),
            None => Ok(Go::Wait(IDLE)),
        }
    }
}
impl Job for Reader {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        match self.lost {
            2 => {
                self.lost = 1;
                return Go::On;
            }
            1 => {
                self.lost = 0;
                return Go::Wait(AGAIN);
            }
            _ => {}
        }
        let round = with(&self.desk, |d| d.round);
        if core::mem::replace(&mut self.round, round) != round {
            (self.leaf, self.measure) = (None, None);
            self.side = self.side.take().filter(|_| self.question);
        }
        let done = if self.book.is_none() {
            self.open(b)
        } else if b.reading().is_none() {
            Ok(Go::Wait(BUSY))
        } else {
            self.answer()
        };
        done.unwrap_or_else(|e| {
            self.tell(News::Failed(e));
            let away = matches!(e, Error::Io(_) | Error::Missing) || e == Error::NoMemory && self.book.is_some();
            if !away {
                return Go::Over;
            }
            // a file that was open does not come back with the card
            (self.stream, self.leaf, self.measure, self.side, self.opening) = (None, None, None, None, None);
            (self.book, self.source, self.lost, self.anew) = (None, None, 2, true);
            Go::Wait(HEARD)
        })
    }
}
/// Something is missing in the file, not the file on the card.
fn of_the_book(e: Error) -> Error {
    if e == Error::Missing {
        Error::Bad("a part is missing")
    } else {
        e
    }
}
/// What is damaged stays so; what the card did not give may still come. That is the error of the whole book.
fn sound<T>(r: Res<T>) -> Res<Res<T>> {
    match r {
        Err(e @ Error::Io(_)) => Err(e),
        r => Ok(r),
    }
}
/// The pictures of a leaf need room on the page before they are there.
async fn measured(book: &Book, src: Same, mut leaf: Leaf) -> Res<Leaf> {
    for i in 0..leaf.pars.len() {
        let Kind::Picture(id) = leaf.pars[i].kind else { continue };
        if id == u32::MAX || leaf.size(id).is_some() || leaf.sizes.len() >= 256 {
            continue;
        }
        pause().await;
        if book.is_scan(id) {
            match sound(book.scan_size(&mut src.clone(), id).await)? {
                Ok(size) => leaf.sizes.push((id, size)),
                Err(_) => leaf.sizes.push((id, (160, 120))),
            }
            continue;
        }
        let look = |mut m| ft_photo::inspect(&mut m, false);
        if let Ok(info) = sound(book.picture(src.clone(), id).and_then(look))? {
            leaf.sizes.push((id, info.size().into()));
        } else if book.format == Format::Comic {
            // Keep the page in its place, with room to show the kind of the missing picture.
            leaf.sizes.push((id, (160, 120)));
        }
    }
    Ok(leaf)
}
async fn picture(book: &Book, src: Same, w: Wanted) -> Res<Laid> {
    let fit = Fit { w: w.within.0, h: w.within.1, fill: false };
    let p = if book.is_scan(w.id) {
        book.scan(src, w.id, fit).await?
    } else {
        let from = book.picture(src, w.id)?;
        let (turn, mut l) = ft_photo::still(Box::new(from), fit, ROOM)?;
        let mut n = 0;
        while !l.step()? {
            n += 1;
            if n % 8 == 0 {
                pause().await;
            }
        }
        let ft_photo::Answer::Pixels(p) = l.finish()? else { return Err(Error::Short) };
        p.turned(turn)?
    };
    let (w, h) = (p.w as usize, p.h as usize);
    let (wide, high) = (w.next_multiple_of(8), h.next_multiple_of(8));
    let mut tiles = Vec::new();
    reserve(&mut tiles, wide * high * 2)?;
    // others have their turn after each step, so none should be much shorter than the two milliseconds it may take
    let rows = (12_000 / (wide * 8)).max(1);
    for row in (0..high).step_by(8) {
        if row / 8 % rows == 0 {
            pause().await;
        }
        tiles.extend(ft_draw::tiled(wide, 8, |x, y| {
            // the rim goes on outside, so that nothing dark comes in when it is drawn at another size
            let at = ((row + y).min(h - 1) * w + x.min(w - 1)) * 3;
            let [r, g, b] = [0, 1, 2].map(|i| p.rgb.get(at + i).copied().unwrap_or(0) as u16);
            (r >> 3) << 11 | (g >> 2) << 5 | b >> 3
        }));
    }
    Ok(Laid { size: (p.w, p.h), tiles })
}
