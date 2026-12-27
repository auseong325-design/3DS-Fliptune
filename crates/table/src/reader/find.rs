// SPDX-License-Identifier: GPL-3.0-only
//! The books on the card: a walk through its folders, one small step after the other, and the list of last time, which is there
//! at once.
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{
    files::{self, Directory},
    sync::Try,
    Files, Res,
};
use ft_text::{order::Readings, Order};
use ft_view::{
    work::{Bench, Go, Job, Work},
    Intent,
};

/// The list of last time. Only a memory: it may be deleted, and a damaged one counts as none.
const FILE: &str = "/3ds/Fliptune/Drawer/.ft-books";
const FIRST: &str = "FTBOOKS1\n";
const LARGEST: usize = 512 << 10;
const PIECE: usize = 16 << 10;
const BUSY: u32 = 100;
/// More than anybody finds something in
const BOOKS: usize = 4000;
const FOLDERS: usize = 6000;
const DEEP: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Book {
    pub path: String,
    pub size: u32,
}
impl Book {
    pub fn file(&self) -> &str {
        files::name(&self.path)
    }
    pub fn folder(&self) -> &str {
        files::folder(&self.path)
    }
    /// As somebody would write it on the back of the book
    pub fn title(&self) -> String {
        let name = self.file();
        let mut s = name.rsplit_once('.').map_or(name, |n| n.0);
        // book.kepub.epub, book.fb2.zip
        if let Some((n, "kepub" | "fb2" | "KEPUB" | "FB2")) = s.rsplit_once('.') {
            s = n;
        }
        s.split(|c: char| c == '_' || c.is_whitespace()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")
    }
    pub fn ending(&self) -> &str {
        self.file().rsplit_once('.').map_or("", |n| n.1)
    }
    pub fn is_comic(&self) -> bool {
        is(self.ending(), COMICS) || is(self.ending(), PACKED)
    }
    /// The same number as long as it lies there and is as large
    pub fn key(&self) -> u64 {
        let mut n = 0xcbf2_9ce4_8422_2325u64;
        for b in self.path.bytes().map(|b| b.to_ascii_lowercase()).chain(self.size.to_le_bytes()) {
            n = (n ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
        n
    }
}
const BOOK: &[&str] = &[
    "epub", "kepub", "fb2", "fbz", "mobi", "azw", "azw3", "kf8", "prc", "pdb", "pdf", "hwp", "hwt", "hwpx", "hml",
    "docx", "odt", "fodt", "rtf", "tcr", "pptx", "pptm", "ppsx", "xlsx", "xlsm",
];
/// Those that cannot be opened say why: better than to look for them in vain.
const COMICS: &[&str] = &["cbz", "cbt", "cbr", "cb7", "dspg"];
pub fn prepared(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, e)| is(e, &["pdf", "cbr", "cb7", "rar", "7z", "cbz", "cbt", "zip", "tar"]))
}
/// Also something else may be in these: they count as books where books are kept.
const TEXTS: &[&str] = &["txt", "text", "md", "markdown", "mdown", "html", "htm", "xhtml", "xht", "csv", "tsv"];
const MORE: &[&str] = &["log", "nfo", "srt", "vtt", "ass", "lrc", "ini", "json", "xml", "yaml", "yml", "toml", "rst"];
const PACKED: &[&str] = &["zip", "tar", "rar", "7z"];
fn is(ending: &str, of: &[&str]) -> bool {
    of.iter().any(|e| e.eq_ignore_ascii_case(ending))
}
/// Folders of the system, of other programs and of the player itself
const OTHERS: &[&str] = &[
    "3ds",
    "nintendo 3ds",
    "luma",
    "cias",
    "gm9",
    "dcim",
    "private",
    "roms",
    "retroarch",
    "files",
    "boot9strap",
    "themes",
    "splashes",
    "badges",
    "homebrew",
    "drawer",
    "system volume information",
    "$recycle.bin",
    "found.000",
    "lost.dir",
];
const SHELVES: &[&str] = &[
    "book", "ebook", "comic", "manga", "document", "novel", "text", "read", "책", "만화", "문서", "소설", "읽", "本",
    "書", "漫画",
];
/// Where the PC puts them
const SENT: [&str; 2] = ["/3ds/Fliptune/documents", "/3ds/Fliptune/books"];
/// What kind of folder a path lies in: `None`: none of ours; `true`: somebody keeps books there.
fn kept(folder: &str) -> Option<bool> {
    let mut shelf = false;
    let sent = SENT.iter().any(|s| folder.strip_prefix(s).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')));
    let folder = if sent { &folder["/3ds/Fliptune".len()..] } else { folder };
    for (i, part) in folder.split('/').filter(|p| !p.is_empty()).enumerate() {
        let part = part.to_lowercase();
        if part.starts_with(['.', '_']) || i == 0 && OTHERS.contains(&&*part) {
            return None;
        }
        shelf |= SHELVES.iter().any(|s| part.contains(s));
    }
    Some(shelf)
}
fn wanted(name: &str, shelf: bool) -> bool {
    let Some((stem, ending)) = name.rsplit_once('.') else { return false };
    if stem.is_empty() || name.starts_with("._") {
        return false;
    }
    let plain =
        !matches!(&*stem.to_ascii_lowercase(), "readme" | "license" | "licence" | "copying" | "changelog" | "credits");
    is(ending, BOOK)
        || is(ending, COMICS)
        || is(ending, TEXTS) && (shelf || plain)
        || shelf && (is(ending, PACKED) || is(ending, MORE))
}

/// What is known about the books on the card
#[derive(Default)]
pub struct Found {
    /// In the order of the shelf: folder by folder
    pub books: Vec<Book>,
    /// Another number whenever there is something new
    pub news: u32,
    pub done: bool,
    pub failed: bool,
}
pub type Shelf = Arc<Try<Found>>;

struct Walk {
    /// Names are sorted by the alphabet of this language. It is learned at the first folder: that takes longer than a picture lasts.
    tongue: usize,
    order: Option<Order>,
    out: Shelf,
    /// Folders still to be looked at, the next one at the end
    folders: Vec<String>,
    seen: usize,
    failed: bool,
    now: Option<(String, Option<Box<dyn Directory>>)>,
    /// What the present folder holds
    inside: (Vec<String>, Vec<Book>),
    all: Vec<Book>,
    before: Option<Vec<Book>>,
    /// The new list on its way to the card
    list: Option<(Vec<u8>, usize)>,
}
/// `tongue`: the language of the screens, whose alphabet the names are sorted by
pub fn walk(tongue: usize, out: &mut Vec<Intent>) -> (Shelf, Work) {
    let shelf = Shelf::default();
    let job = Walk {
        tongue,
        order: None,
        out: shelf.clone(),
        folders: SENT.into_iter().chain(["/"]).map(String::from).collect(),
        seen: 0,
        failed: false,
        now: None,
        inside: Default::default(),
        all: Vec::new(),
        before: None,
        list: None,
    };
    let work = Work::new(job);
    out.push(Intent::Work(work.clone()));
    (shelf, work)
}
fn parse(b: &[u8]) -> Option<Vec<Book>> {
    let (sum, all) = b.split_at_checked(4)?;
    let all = core::str::from_utf8(all).ok().filter(|_| sum == ft_base::crc32(0, all).to_le_bytes())?;
    let book =
        |l: &str| l.split_once(' ').and_then(|(n, path)| Some(Book { path: path.into(), size: n.parse().ok()? }));
    all.strip_prefix(FIRST)?.lines().map(book).collect()
}
fn written(books: &[Book]) -> Vec<u8> {
    use core::fmt::Write;
    let mut s = String::from(FIRST);
    for b in books {
        if s.len() + b.path.len() + 24 > LARGEST {
            break;
        }
        let _ = writeln!(s, "{} {}", b.size, b.path);
    }
    let mut b = ft_base::crc32(0, s.as_bytes()).to_le_bytes().to_vec();
    b.extend(s.as_bytes());
    b
}
/// The next piece of the list goes to the card. True when it was the last one: until then the file counts as damaged.
fn put(card: &dyn Files, (all, at): &mut (Vec<u8>, usize)) -> Res<bool> {
    let end = all.len().min(*at + PIECE);
    if *at == 0 {
        card.make_dir("/3ds/Fliptune/Drawer")?;
        card.write(FILE, &all[..end])?;
    } else {
        card.write_at(FILE, *at as u64, &all[*at..end])?;
    }
    *at = end;
    Ok(end == all.len())
}
impl Walk {
    fn tell(&self, books: &[Book], done: bool) {
        loop {
            if let Some(mut f) = self.out.get() {
                f.books = books.to_vec();
                f.news += 1;
                f.done = done;
                f.failed = self.failed;
                return;
            }
            core::hint::spin_loop();
        }
    }
    /// At most 32 names of the present folder. True when it has no more.
    fn some(&mut self, card: &dyn Files) -> Res<bool> {
        let Some((dir, open)) = &mut self.now else { return Ok(true) };
        let shelf = kept(dir).unwrap_or(false);
        let (folders, books) = &mut self.inside;
        let mut each = |e: files::Entry| {
            let path = || files::join(dir, e.name);
            if e.dir {
                folders.push(path());
            } else if wanted(e.name, shelf) && e.size > 0 && !e.name.contains('\n') {
                books.push(Book { path: path(), size: e.size.min(u32::MAX as u64) as u32 });
            }
            books.len() < BOOKS && folders.len() < FOLDERS
        };
        match open {
            Some(d) => Ok(!d.page(&mut each)?),
            None => {
                card.list(dir, &mut each)?;
                Ok(true)
            }
        }
    }
    fn close(&mut self) {
        let (mut folders, mut books) = core::mem::take(&mut self.inside);
        folders.retain(|f| kept(f).is_some() && f.split('/').count() <= DEEP);
        // Chinese characters in the order of their numbers
        let order = self.order.get_or_insert_with(|| Order::new(Order::of(self.tongue), Readings::None));
        folders.sort_by_cached_key(|f| key(order, f));
        // Keep the converted book's own size and bookmark key. No card access during discovery.
        let mut pages: Vec<_> = books
            .iter()
            .filter(|b| b.ending().eq_ignore_ascii_case("dspg"))
            .map(|b| files::stem(b.file()).to_ascii_lowercase())
            .collect();
        if !pages.is_empty() {
            pages.sort_unstable();
            books.retain(|b| {
                !prepared(b.file()) || pages.binary_search(&files::stem(b.file()).to_ascii_lowercase()).is_err()
            });
        }
        books.sort_by_cached_key(|b| key(order, b.file()));
        let room = FOLDERS.saturating_sub(self.seen + self.folders.len());
        self.folders.extend(folders.into_iter().take(room).rev());
        self.all.extend(books);
        self.all.truncate(BOOKS);
        self.now = None;
    }
}
/// `ft_text`'s order, with numbers as numbers: 2 before 10
fn key(order: &Order, name: &str) -> Vec<u8> {
    let mut key = Vec::new();
    order.key(name, &mut key);
    key
}
impl Job for Walk {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        if let Some(list) = &mut self.list {
            return match b.guarded(|card| put(card, list)) {
                None => Go::Wait(BUSY),
                Some(Ok(false)) => Go::On,
                _ => Go::Over,
            };
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        if self.before.is_none() {
            let known = card.read(FILE, LARGEST + 4).ok().and_then(|b| parse(&b)).unwrap_or_default();
            if !known.is_empty() {
                self.tell(&known, false);
            }
            self.before = Some(known);
            return Go::On;
        }
        if self.now.is_some() {
            let had = self.all.len();
            let read = self.some(card);
            if let Err(e) = read {
                self.failed |= e != ft_base::Error::Missing;
            }
            if read != Ok(false) {
                self.close();
                // the list of last time is better than half of a new one
                if self.all.len() > had && self.before.as_ref().is_some_and(|b| b.is_empty()) {
                    self.tell(&self.all, false);
                }
            }
            return Go::On;
        }
        if let Some(dir) = self.folders.pop().filter(|_| self.all.len() < BOOKS) {
            self.seen += 1;
            let open = card.directory(&dir).ok().flatten();
            self.now = Some((dir, open));
            return Go::On;
        }
        // A partial scan cannot replace a good list on the card.
        let previous = self.before.as_ref().filter(|b| self.failed && !b.is_empty());
        self.tell(previous.unwrap_or(&self.all), true);
        if self.failed || self.before.as_ref() == Some(&self.all) {
            return Go::Over;
        }
        self.list = Some((written(&self.all), 0));
        Go::On
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use ft_base::{Date, Mem};

    fn run(card: &Mem) -> Vec<String> {
        let (shelf, work) = walk(0, &mut Vec::new());
        let mut n = 0;
        while work.step(&Bench::new(card, (true, true), Date::default(), n, false)) != Go::Over {
            n += 1;
            assert!(n < 100_000);
        }
        let f = shelf.get().unwrap();
        assert!(f.done);
        f.books.iter().map(|b| b.path.clone()).collect()
    }
    #[test]
    fn the_shelf_can_wait_after_making_the_folder() {
        use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let card = Mem::new();
        card.put("/Books/a.txt", "a");
        card.put("/3ds/Fliptune/other", "");
        let (_, job) = walk(0, &mut Vec::new());
        let first = AtomicBool::new(true);
        let still = || first.swap(false, Relaxed);
        let bench = || Bench::new(&card, (true, true), Date::default(), 0, false);
        let mut go = Go::On;
        for _ in 0..100 {
            go = job.step(&bench().watched(&still));
            if go != Go::On {
                break;
            }
        }
        assert_eq!(go, Go::Wait(BUSY));
        assert!(card.size(FILE).is_err());
        assert_eq!(job.step(&bench()), Go::Over);
        assert!(card.size(FILE).is_ok());
    }
    #[test]
    fn one_unread_folder_cannot_empty_the_shelf() {
        let card = Mem::new();
        card.put("/Books/a.txt", "a");
        assert_eq!(run(&card), ["/Books/a.txt"]);
        let before = card.read(FILE, LARGEST).unwrap();
        let refused = ft_base::Moody { card: &card, fails: |_: &str, p: &str| p == "/Books" };
        let (shelf, job) = walk(0, &mut Vec::new());
        let b = Bench::new(&refused, (true, true), Date::default(), 0, false);
        assert!((0..100).any(|_| job.step(&b) == Go::Over));
        let f = shelf.get().unwrap();
        assert!(f.done && f.failed);
        assert_eq!(f.books[0].path, "/Books/a.txt");
        assert_eq!(card.read(FILE, LARGEST).unwrap(), before);
    }
    #[test]
    fn what_is_a_book() {
        let card = Mem::new();
        for p in [
            "/Books/b10.epub",
            "/Books/b2.epub",
            "/Books/notes.json",
            "/Books/more/pack.zip",
            "/Music/a/readme.txt",
            "/Music/a/words.txt",
            "/Music/a/song.lrc",
            "/Music/a/pack.zip",
            "/3ds/app/manual.pdf",
            "/3ds/Fliptune/books/more/a.zip",
            "/3ds/Fliptune/documents/b.hwp",
            "/3ds/Fliptune/c.txt",
            "/luma/config.txt",
            "/x.CBZ",
            "/._x.epub",
            "/만화/1권.cbr",
        ] {
            card.put(p, "x");
        }
        let all = run(&card);
        let want = [
            "/x.CBZ",
            "/만화/1권.cbr",
            "/Books/b2.epub",
            "/Books/b10.epub",
            "/Books/notes.json",
            "/Books/more/pack.zip",
            "/Music/a/words.txt",
            "/3ds/Fliptune/books/more/a.zip",
            "/3ds/Fliptune/documents/b.hwp",
        ];
        assert_eq!(all, want);
        assert_eq!(parse(&card.read(FILE, LARGEST).unwrap()).unwrap().len(), want.len());
        // the same again: the list of last time is there at once, and nothing is written
        let before = card.read(FILE, LARGEST).unwrap();
        assert_eq!(run(&card), want);
        assert_eq!(card.read(FILE, LARGEST).unwrap(), before);
    }
    #[test]
    fn one_converted_copy() {
        let card = Mem::new();
        for p in ["/Books/1.pdf", "/Books/1.DSPG", "/Books/2.cbr", "/Books/2.dspg", "/Books/3.cb7", "/Books/4.dspg"] {
            card.put(p, "test")
        }
        assert_eq!(run(&card), ["/Books/1.DSPG", "/Books/2.dspg", "/Books/3.cb7", "/Books/4.dspg"]);
    }
    #[test]
    fn two_thousand() {
        let card = Mem::new();
        (0..2000).for_each(|i| card.put(&format!("/Books/{}/a long name of a book, number {i}.txt", i / 100), "x"));
        assert_eq!(run(&card).len(), 2000);
        assert_eq!(parse(&card.read(FILE, LARGEST).unwrap()).unwrap().len(), 2000);
    }
    #[test]
    fn titles() {
        let title = |p: &str| Book { path: p.into(), size: 1 }.title();
        assert_eq!(title("/a/Some_Book__v1.0.kepub.epub"), "Some Book v1.0");
        assert_eq!(title("/a/x.fb2.zip"), "x");
        assert_eq!(title("/.x"), "");
    }
}

#[test]
fn both_guides_match_the_shelf() {
    use std::collections::BTreeSet;
    let (ko, en) = include_str!("../../../../docs/FORMATS.md").split_once("## English").unwrap();
    for (doc, title) in [(ko, "| 책과 만화 |"), (en, "| Books and comics |")] {
        let mut rows = doc.lines().skip_while(|s| !s.starts_with(title));
        for kinds in [[BOOK, COMICS], [TEXTS, &[]], [MORE, PACKED]] {
            let endings = rows.next().unwrap().split('|').nth(2).unwrap();
            let printed: BTreeSet<_> = endings.split_whitespace().collect();
            assert_eq!(printed, kinds.into_iter().flatten().copied().collect(), "{title}");
            for ext in printed {
                assert!(wanted(&format!("Book.{ext}"), true));
            }
        }
    }
}
