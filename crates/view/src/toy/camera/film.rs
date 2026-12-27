// SPDX-License-Identifier: MIT
//! From what the console's camera has seen to the print on the mat and a file in the drawer. By both eyes it becomes one file with
//! two pictures: the page of the photographs shows it with depth.
use crate::{
    model::Intent,
    work::{Bench, Go, Job, Work},
};
use alloc::{boxed::Box, format, string::String, sync::Arc, vec::Vec};
use ft_base::{sync::Try, Date, Error, Files, Res};
use ft_image::write::{pair, Writer};

/// Another try to look into something that the page holds at the moment
const HELD: Go = Go::Wait(1);

/// The picture on the print: points on each side, squeezed from 11 : 8
pub const SIDE: usize = 128;
const ROOT: &str = "/3ds/Fliptune/Drawer";
/// At most so much goes to the card at once, and so many pieces of a picture are written in one step (about 2 ms, estimated)
const CHUNK: usize = 16 * 1024;
const PIECES: usize = 8;

/// A quarter of a print is painted in one step: about 3 ms (estimated).
const PART: usize = SIDE * SIDE / 4;

/// The next points of the print, in tiles
fn tiles(out: &mut Vec<u8>, at: impl Fn(usize, usize) -> u16) {
    let from = out.len() / 2;
    for i in from..(from + PART).min(SIDE * SIDE) {
        let (tile, z) = (i / 64, i % 64);
        let part = |from: usize| (z >> from & 1) | (z >> (from + 2) & 1) << 1 | (z >> (from + 4) & 1) << 2;
        out.extend_from_slice(&at(tile % (SIDE / 8) * 8 + part(0), tile / (SIDE / 8) * 8 + part(1)).to_le_bytes());
    }
}
/// The mean of two points
fn mean(a: u16, b: u16) -> u16 {
    (a & b) + (((a ^ b) & 0xF7DE) >> 1)
}
/// Photographic paper: a little less dark, a little warmer
fn paper(p: u16) -> u16 {
    let (r, g, b) = (p >> 11, p >> 5 & 63, p & 31);
    (2 + r * 29 / 31) << 11 | (3 + g * 58 / 63) << 5 | (2 + b * 26 / 31)
}
/// A photograph, small, cut to the shape of the print
fn small(out: &mut Vec<u8>, dots: &[u16], w: usize, h: usize) {
    let wide = w.min(h * 11 / 8);
    let from = (w - wide) / 2;
    tiles(out, |x, y| {
        let p = |a: usize, b: usize| {
            let (x, y) = (from + (4 * x + a) * wide / (4 * SIDE), (4 * y + b) * h / (4 * SIDE));
            dots.get(y * w + x).copied().unwrap_or(0)
        };
        paper(mean(mean(p(0, 0), p(2, 2)), mean(p(2, 0), p(0, 2))))
    });
}
/// All of a print at once, for whoever is no part of what the screen waits for: `at` is the photograph
pub fn print(w: usize, h: usize, at: impl Fn(usize, usize) -> u16) -> Vec<u8> {
    let dots: Vec<u16> = (0..w * h).map(|i| at(i % w, i / w)).collect();
    let mut out = Vec::with_capacity(2 * SIDE * SIDE);
    while out.len() < 2 * SIDE * SIDE {
        small(&mut out, &dots, w, h);
    }
    out
}
/// A print as it is kept: its points, what is on it with the pen, its photograph. The last one lies there again when the camera is
/// taken out, and the viewer has a disc of the last seven.
#[derive(Clone)]
pub struct Last {
    pub dots: Vec<u8>,
    pub date: String,
    /// Always empty since a print is a photograph and nothing else
    pub name: String,
    pub file: String,
}
const PRINTS: &str = "/3ds/Fliptune/Drawer/.prints";
/// As many as a disc has pictures
const KEPT: usize = 7;
/// Their numbers, the newest last
pub fn kept(card: &dyn Files) -> Vec<u32> {
    let mut all: Vec<u32> = Vec::new();
    let _ = card.list(PRINTS, &mut |e| {
        all.extend(e.name.parse::<u32>());
        all.len() < 4 * KEPT
    });
    all.sort_unstable();
    all
}
impl Last {
    /// Points first, 32 KB, then three lines; what is older than seven prints goes
    pub fn save(self) -> impl FnMut(&dyn Files, &Bench) -> Option<()> + Send + 'static {
        let mut to = String::new();
        let mut dirs = ["/3ds", "/3ds/Fliptune", ROOT, PRINTS].into_iter();
        let mut at = 0;
        let mut published = false;
        move |card, b| {
            if !b.still() {
                return None;
            }
            if let Some(dir) = dirs.next() {
                return card.make_dir(dir).err().map(drop);
            }
            if published {
                let all = kept(card);
                let Some(old) = all.iter().rev().nth(KEPT) else { return Some(()) };
                if !b.still() {
                    return None;
                }
                return card.remove(&format!("{PRINTS}/{old}")).err().map(drop);
            }
            if to.is_empty() {
                let mut n = kept(card).last().copied().unwrap_or(0);
                for _ in 0..100 {
                    let Some(next) = n.checked_add(1) else { return Some(()) };
                    n = next;
                    let path = format!("{PRINTS}/{n}");
                    match card.size(&format!("{path}.new")) {
                        Ok(_) => continue,
                        Err(Error::Missing) => {
                            if !b.still() {
                                return None;
                            }
                            to = path;
                            break;
                        }
                        Err(_) => return Some(()),
                    }
                }
                if to.is_empty() {
                    return Some(());
                }
            }
            let tmp = format!("{to}.new");
            let end = self.dots.len().min(at + CHUNK);
            let write = if at < end {
                let part = &self.dots[at..end];
                let r = if at == 0 { card.write(&tmp, part) } else { card.write_at(&tmp, at as u64, part) };
                at = end;
                r
            } else if at == self.dots.len() {
                let words = format!("{}\n{}\n{}", self.date, self.name, self.file);
                at += 1;
                card.write_at(&tmp, self.dots.len() as u64, words.as_bytes())
            } else {
                published = true;
                card.rename(&tmp, &to)
            };
            if write.is_err() && b.still() {
                // Even a refused write can leave a file that reserves this number.
                let _ = card.remove(&tmp);
            }
            write.err().map(drop)
        }
    }
    pub fn read(card: &dyn Files, number: u32) -> Option<Last> {
        let mut dots = card.read(&format!("{PRINTS}/{number}"), 2 * SIDE * SIDE + 2048).ok()?;
        if dots.len() < 2 * SIDE * SIDE {
            return None;
        }
        let words = dots.split_off(2 * SIDE * SIDE);
        let mut words = core::str::from_utf8(&words).ok()?.split('\n').map(String::from);
        let (date, name, file) = (words.next()?, words.next()?, words.next()?);
        if file.is_empty() {
            // made by an older version out of the cover of a song
            return None;
        }
        // somebody may have thrown the photograph away
        let file = if card.size(&file).is_ok() { file } else { String::new() };
        Some(Last { dots, date, name, file })
    }
}

/// What the camera gave: RGB565, row by row
pub struct Shots {
    pub w: u16,
    pub h: u16,
    pub left: Vec<u16>,
    pub right: Option<Vec<u16>>,
}
/// What becomes of a photograph: its print first, then its file, or why there is none
#[derive(Default)]
pub struct Came {
    pub dots: Option<Vec<u8>>,
    pub end: Option<Res<String>>,
}
/// Photographs on their way to the card
#[derive(Default)]
pub struct Film {
    came: Vec<(u32, Arc<Try<Came>>)>,
    count: u32,
    work: Vec<Work>,
}
impl Film {
    /// Gives the number under which `news` tells of it.
    pub fn save(&mut self, s: Shots, date: String) -> u32 {
        let into = Arc::<Try<Came>>::default();
        self.count += 1;
        self.came.push((self.count, into.clone()));
        self.work.push(Work::new(Save {
            print: Last { dots: Vec::new(), date, name: String::new(), file: String::new() },
            now: Writer::new(s.w as usize, s.h as usize).ok(),
            first: None,
            s,
            at: At::Print,
            end: None,
            into,
        }));
        self.count
    }
    pub fn news(&mut self, mut tell: impl FnMut(u32, Came)) {
        self.came.retain(|(number, came)| {
            let Some(mut c) = came.get() else { return true };
            if c.end.is_none() && Arc::strong_count(came) == 1 {
                c.end = Some(Err(Error::Stopped));
            }
            let c = core::mem::take(&mut *c);
            let over = c.end.is_some();
            if over || c.dots.is_some() {
                tell(*number, c);
            }
            !over
        });
    }
    pub fn orders(&mut self, out: &mut Vec<Intent>) {
        out.extend(self.work.drain(..).map(Intent::Work));
    }
}
type Keep = Box<dyn FnMut(&dyn Files, &Bench) -> Option<()> + Send>;
enum At {
    /// The small picture for the page
    Print,
    Left,
    Right,
    /// The file, how much of it is on the card, its name there
    Card(Vec<u8>, usize, String),
    /// The print beside the last ones
    Kept(Keep),
}
struct Save {
    s: Shots,
    now: Option<Writer>,
    first: Option<Vec<u8>>,
    at: At,
    print: Last,
    end: Option<Res<String>>,
    into: Arc<Try<Came>>,
}
/// A name that is still free, in the folder of the month
fn name(card: &dyn Files, d: Date) -> Res<String> {
    let month = format!("{ROOT}/{:04}-{:02}", d.year, d.month);
    let base = format!("{month}/{:02}{:02}-{:02}{:02}", d.month, d.day, d.hour, d.min);
    let ends = core::iter::once(String::new()).chain((2..100).map(|i| format!("-{i}")));
    for end in ends {
        let mut taken = false;
        for e in [".jpg", ".jpg.dsnew", ".txt", ".md", ".png", ".wav", ".gif", "-p.jpg"] {
            match card.size(&format!("{base}{end}{e}")) {
                Ok(_) => {
                    taken = true;
                    break;
                }
                Err(Error::Missing) => {}
                Err(e) => return Err(e),
            }
        }
        if !taken {
            return Ok(format!("{base}{end}.jpg"));
        }
    }
    Err(Error::Full)
}
impl Save {
    /// It is told in the next step.
    fn ends(&mut self, why: Error) -> Go {
        self.end = Some(Err(why));
        Go::On
    }
    /// Puts the next part on the card. True when all of it is there
    fn write(file: &[u8], done: &mut usize, to: &str, card: &dyn Files) -> Res<bool> {
        let new = format!("{to}.dsnew");
        if *done == file.len() {
            card.rename(&new, to)?;
            return Ok(true);
        }
        let end = (*done + CHUNK).min(file.len());
        match *done {
            0 => card.write(&new, &file[..end])?,
            _ => card.write_at(&new, *done as u64, &file[*done..end])?,
        }
        *done = end;
        Ok(false)
    }
}
impl Job for Save {
    fn step(&mut self, b: &Bench) -> Go {
        if self.end.is_some() {
            let Some(mut to) = self.into.get() else { return HELD };
            to.end = self.end.take();
            // nothing more to do without a file
            return if matches!(self.at, At::Kept(_)) { Go::On } else { Go::Over };
        }
        if let At::Kept(keep) = &mut self.at {
            let Some(card) = b.writing() else { return Go::Wait(100) };
            return if keep(card, b).is_some() { Go::Over } else { Go::On };
        }
        if let At::Print = self.at {
            if self.print.dots.len() < SIDE * SIDE * 2 {
                small(&mut self.print.dots, &self.s.left, self.s.w as usize, self.s.h as usize);
                return Go::On;
            }
            let Some(mut to) = self.into.get() else { return HELD };
            to.dots = Some(self.print.dots.clone());
            self.at = At::Left;
            return Go::On;
        }
        if let At::Card(file, done, to) = &mut self.at {
            let Some(card) = b.writing() else { return Go::Wait(100) };
            let Some(result) = b.guarded(|card| {
                if to.is_empty() {
                    let d = b.date;
                    let month = format!("{ROOT}/{:04}-{:02}", d.year, d.month);
                    for dir in ["/3ds", "/3ds/Fliptune", ROOT, &month] {
                        card.make_dir(dir)?;
                    }
                    // Claim the temporary file in the same turn as choosing it.
                    *to = name(card, d)?;
                }
                Save::write(file, done, to, card)
            }) else {
                // No first write was granted. Another camera may claim this name before we return.
                if *done == 0 {
                    to.clear();
                }
                return Go::Wait(100);
            };
            return match result {
                Ok(false) => Go::On,
                Ok(true) => {
                    let file = core::mem::take(to);
                    let print =
                        Last { dots: core::mem::take(&mut self.print.dots), file: file.clone(), ..self.print.clone() };
                    (self.end, self.at) = (Some(Ok(file)), At::Kept(Box::new(print.save())));
                    Go::On
                }
                Err(e) => {
                    if !to.is_empty() && b.still() {
                        let _ = card.remove(&format!("{to}.dsnew"));
                    }
                    self.ends(e)
                }
            };
        }
        let right = matches!(self.at, At::Right);
        let dots = if right { self.s.right.as_deref().unwrap_or(&[]) } else { &self.s.left[..] };
        let Some(w) = &mut self.now else { return self.ends(Error::NoMemory) };
        match w.step(dots, self.s.w as usize, PIECES) {
            Ok(true) => {}
            Ok(false) => return Go::On,
            Err(e) => {
                // no memory for the second one: the first is a photograph too
                let Some(left) = self.first.take() else { return self.ends(e) };
                (self.s.right, self.at) = (None, At::Card(left, 0, String::new()));
                return Go::On;
            }
        }
        let Some(file) = self.now.take().map(Writer::done) else { return self.ends(Error::NoMemory) };
        let file = match self.first.take() {
            Some(left) => match pair(&left, &file) {
                Ok(both) => both,
                Err(_) => left,
            },
            None => file,
        };
        if !right && self.s.right.is_some() {
            self.s.left = Vec::new();
            self.now = Writer::new(self.s.w as usize, self.s.h as usize).ok();
            if self.now.is_some() {
                (self.first, self.at) = (Some(file), At::Right);
                return Go::On;
            }
        }
        (self.s.left, self.s.right) = (Vec::new(), None);
        self.at = At::Card(file, 0, String::new());
        Go::On
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_base::files::Mem;

    #[test]
    fn another_shot_can_claim_a_name_while_the_first_write_waits() {
        use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
        let card = Mem::new();
        let mut first = Film::default();
        first.save(shots(false), "first".into());
        let mut out = Vec::new();
        first.orders(&mut out);
        let Some(Intent::Work(job)) = out.pop() else { panic!() };
        let checks = AtomicUsize::new(0);
        let still = || checks.fetch_add(1, Relaxed) < 4;
        let b = Bench::new(&card, (true, true), date(), 0, false).watched(&still);
        for _ in 0..400 {
            if job.step(&b) == Go::Wait(100) {
                break;
            }
        }
        assert_eq!(checks.load(Relaxed), 5);
        let mut other = Film::default();
        other.save(shots(true), "other".into());
        let path = run(&mut other, &card).1.unwrap();
        first.work.push(job);
        assert_ne!(run(&mut first, &card).1.unwrap(), path);
        assert_eq!(kept(&card), [1, 2]);
    }

    #[test]
    fn a_failed_first_write_does_not_leave_a_reserved_camera_name() {
        for print in [false, true] {
            let card = Mem::new();
            let suffix = if print { ".new" } else { ".dsnew" };
            let full = ft_base::Moody {
                card: &card,
                fails: |call: &str, path: &str| {
                    if call == "write" && path.ends_with(suffix) {
                        // The console creates a file before asking for its space.
                        card.put(path, b"partial");
                        return true;
                    }
                    false
                },
            };
            let mut film = Film::default();
            film.save(shots(false), "today".into());
            assert_eq!(run(&mut film, &full).1.is_ok(), print);
            assert!(!card.paths().iter().any(|p| p.ends_with(suffix)), "stranded {suffix}");
            film.save(shots(false), "today".into());
            assert!(run(&mut film, &card).1.is_ok());
            assert_eq!(kept(&card), [1]);
        }
    }

    fn date() -> Date {
        Date { year: 2026, month: 12, day: 25, hour: 17, min: 5, sec: 0 }
    }
    fn shots(right: bool) -> Shots {
        let dots = |v: u16| (0..320 * 240).map(|i| (i as u16).wrapping_mul(7) ^ v).collect::<Vec<u16>>();
        Shots { w: 320, h: 240, left: dots(0), right: right.then(|| dots(3)) }
    }
    /// What the page hears until the job is over. The card belongs to the music for a while.
    fn run(film: &mut Film, card: &dyn Files) -> (Vec<u8>, Res<String>) {
        let mut out = Vec::new();
        film.orders(&mut out);
        let Some(Intent::Work(w)) = out.pop() else { panic!() };
        let (mut steps, mut dots, mut end) = (0, Vec::new(), None);
        while w.step(&Bench::new(card, (true, steps > 90), date(), 0, false)) != Go::Over {
            film.news(|_, c| {
                if let Some(d) = c.dots {
                    assert!(end.is_none(), "the print comes first");
                    dots = d;
                }
                end = c.end.or(end.take());
            });
            steps += 1;
            assert!(steps < 400);
        }
        film.news(|_, c| end = c.end.or(end.take()));
        assert!(film.came.is_empty());
        (dots, end.unwrap())
    }
    #[test]
    fn a_dropped_job_reports_the_failed_photograph_once() {
        let mut film = Film::default();
        let n = film.save(shots(false), "today".into());
        film.orders(&mut Vec::new());
        let mut heard = Vec::new();
        film.news(|i, c| heard.push((i, c.end)));
        assert_eq!(heard, [(n, Some(Err(Error::Stopped)))]);
        film.news(|_, _| panic!());
    }
    #[test]
    fn a_photograph_lies_in_the_drawer_and_the_next_one_beside_it() {
        let card = Mem::default();
        for (n, right, to) in [(1, false, "1225-1705.jpg"), (2, true, "1225-1705-2.jpg")] {
            let mut film = Film::default();
            film.save(shots(right), "today".into());
            let (dots, file) = run(&mut film, &card);
            let path = format!("{ROOT}/2026-12/{to}");
            assert_eq!(file.as_ref(), Ok(&path));
            let file = card.read(&path, 1 << 20).unwrap();
            assert!(file.starts_with(&[0xFF, 0xD8]) && file.ends_with(&[0xFF, 0xD9]));
            assert_eq!(file.windows(4).any(|w| w == b"MPF\0"), right);
            assert!(card.size(&format!("{path}.dsnew")).is_err());
            // and its print knows it
            let last = Last::read(&card, n).unwrap();
            assert!(last.dots == dots && last.file == path && last.date == "today");
        }
    }
    #[test]
    fn simultaneous_pictures_get_separate_negatives_and_every_change_asks() {
        use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let m = Mem::new();
        let grant = AtomicBool::new(false);
        let still = || {
            grant.store(true, Relaxed);
            true
        };
        let card = ft_base::Moody {
            card: &m,
            fails: |call: &str, path: &str| {
                if matches!(call, "make_dir" | "write" | "write_at" | "rename" | "remove") {
                    assert!(grant.swap(false, Relaxed), "{call} {path}");
                }
                false
            },
        };
        let mut film = Film::default();
        for _ in 0..2 {
            film.save(shots(false), "today".into());
        }
        let mut out = Vec::new();
        film.orders(&mut out);
        let mut names = Vec::new();
        for _ in 0..400 {
            out.retain(|i| {
                let Intent::Work(w) = i else { panic!() };
                grant.store(false, Relaxed);
                w.step(&Bench::new(&card, (true, true), date(), 0, false).watched(&still)) != Go::Over
            });
            film.news(|_, c| {
                if let Some(end) = c.end {
                    names.push(end.unwrap());
                }
            });
            if out.is_empty() {
                break;
            }
        }
        assert!(out.is_empty());
        assert_eq!(names.len(), 2);
        assert_ne!(names[0], names[1]);
        assert_eq!(kept(&m).len(), 2);
        for (i, path) in names.iter().enumerate() {
            assert_eq!(&Last::read(&m, i as u32 + 1).unwrap().file, path);
            let bytes = m.read(path, 1 << 20).unwrap();
            assert!(bytes.ends_with(&[255, 217]));
        }
    }
    #[test]
    fn a_card_that_takes_nothing_is_no_photograph() {
        let card = ft_base::files::Mortal::new(Mem::default(), 0);
        let mut film = Film::default();
        film.save(shots(true), String::new());
        let (dots, end) = run(&mut film, &card);
        assert!(dots.len() == SIDE * SIDE * 2 && end.is_err());
        assert!(kept(&card).is_empty());
    }
    #[test]
    fn a_print_has_all_its_points_whatever_comes() {
        for (w, h) in [(640, 480), (560, 420), (0, 0), (3, 900)] {
            let mut dots = Vec::new();
            (0..4).for_each(|_| small(&mut dots, &[0x1234; 99], w, h));
            assert_eq!(dots.len(), SIDE * SIDE * 2);
        }
    }
}
