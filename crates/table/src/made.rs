// SPDX-License-Identifier: GPL-3.0-only
//! What was made: the notes of the drawer month by month, how each of them lies there small, and how one of them lies large on
//! the mat of the upper screen, with its date and the song that was heard. The drawer, the heap, the search and the tin all show
//! them in the same way.
use crate::{
    art::{table, things as art},
    kit::{self, Askew, Pen, Stock},
    page,
    spread::Month,
    work::{self, Asked, Large, Small},
};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::{crc32, files, Error, Files, Res};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Tex, Upload};
use ft_drawer::store::{self, Kind, Note, Place, Song};
use ft_text::{turn, wrap};
use ft_view::{
    model::{self, Cover, Shelf},
    scene::Moment,
    Intent,
};

/// Everything that was made, read month by month. The month that is looked at comes first.
#[derive(Default)]
pub struct Everything {
    /// The newest first
    pub months: Vec<Month>,
    known: bool,
    names: Option<Asked<Res<Names>>>,
    /// The month that is read, and whether it is only to be compared
    going: Option<(usize, bool, Notes)>,
    old: Vec<usize>,
    /// Months as they were last time (`store::known`), the newest last. They are compared with the card.
    doubt: Vec<usize>,
    /// Something is different from what is remembered.
    news: bool,
    /// On their way into the tin, which can take seconds: the card still names them.
    thrown: Vec<(Arc<Note>, Asked<Res<Note>>)>,
    /// Milliseconds until the card is asked again
    wait: u32,
    /// The card cannot be read at the moment.
    pub failed: Option<Error>,
}
/// The months that there are, and what was remembered of them
type Names = (Vec<String>, store::Months);
type Notes = Asked<Res<Vec<Note>>>;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// The months are known, and of some of them what lay in them last time.
    Names,
    Month(usize),
    /// `failed` has changed.
    Not,
}
impl Everything {
    /// `first`: the month that is looked at
    pub fn step(&mut self, ms: u32, first: usize, out: &mut Vec<Intent>) -> Option<Came> {
        self.wait = self.wait.saturating_sub(ms);
        while let Some(i) = self.thrown.iter().position(|t| t.1.take().is_some()) {
            // whether that has gone well or not, its month says what is there now
            let (n, _) = self.thrown.swap_remove(i);
            self.again(n.file.split('/').next().unwrap_or(""));
        }
        if let Some(answer) = self.names.as_ref().and_then(|a| a.take()) {
            self.names = None;
            return Some(match answer {
                Ok((names, was)) => {
                    self.begin(names, was);
                    Came::Names
                }
                Err(e) => self.fails(e),
            });
        }
        if let Some((i, compare, answer)) = self.going.as_ref().and_then(|(i, c, a)| a.take().map(|a| (*i, *c, a))) {
            self.going = None;
            match answer {
                Ok(mut notes) => {
                    notes.retain(|n| !self.thrown.iter().any(|t| *t.0 == *n));
                    let was = &mut self.months[i].notes;
                    let same = was.as_ref().is_some_and(|w| w.iter().map(|n| &**n).eq(&notes));
                    self.news |= !same;
                    if !same {
                        *was = Some(notes.into_iter().map(Arc::new).collect());
                    }
                    if self.failed.take().is_some() || !same || !compare {
                        return Some(Came::Month(i));
                    }
                }
                Err(e) => {
                    if compare { &mut self.doubt } else { &mut self.old }.push(i);
                    return Some(self.fails(e));
                }
            }
        }
        if self.news && self.done() && self.thrown.is_empty() {
            self.remember(out);
        }
        if self.wait > 0 || self.names.is_some() || self.going.is_some() {
            return None;
        }
        if !self.known {
            self.names = Some(work::read(out, |card, _| Ok((months(card)?, store::known(card)))));
        } else if let Some((i, compare)) = self.next(first) {
            self.going = Some((i, compare, of(out, self.months[i].name.clone())));
        }
        None
    }
    fn begin(&mut self, names: Vec<String>, mut was: store::Months) {
        let had = was.len();
        let month = |name: String| {
            let i = was.iter().position(|w| w.0 == name);
            let notes = i.map(|i| was.swap_remove(i).1.into_iter().filter(|n| !n.trash()).map(Arc::new).collect());
            Month { name, notes }
        };
        self.months = names.into_iter().map(month).collect();
        let known = |i: &usize| self.months[*i].notes.is_some();
        self.doubt = (0..self.months.len()).rev().filter(known).collect();
        self.news = self.doubt.len() < had;
        (self.known, self.failed) = (true, None);
        if self.whole() {
            // small pictures of what is seen come before a second look at everything
            self.wait = 1500;
        }
    }
    /// For the next time
    fn remember(&mut self, out: &mut Vec<Intent>) {
        self.news = false;
        let all = self.months.clone();
        // it is only quicker with it: nobody has to know when it did not work
        _ = work::write(out, move |card, _| {
            let known = all.iter().filter_map(|m| Some((&*m.name, m.notes.as_ref()?.iter().map(|n| &**n))));
            store::remember(card, known)
        });
    }
    fn next(&mut self, first: usize) -> Option<(usize, bool)> {
        let new = |i: &usize| self.months[*i].notes.is_none();
        let n = self.months.len();
        let unread = (first.min(n)..n).chain(0..first.min(n)).find(new).or_else(|| self.old.pop());
        unread.map(|i| (i, false)).or_else(|| self.doubt.pop().map(|i| (i, true)))
    }
    fn fails(&mut self, e: Error) -> Came {
        (self.failed, self.wait) = (Some(e), 3000);
        Came::Not
    }
    /// Every month is known, if only from last time.
    pub fn whole(&self) -> bool {
        self.known && self.months.iter().all(|m| m.notes.is_some())
    }
    /// Everything is known, and as it is now.
    pub fn done(&self) -> bool {
        self.whole() && self.going.is_none() && self.old.is_empty() && self.doubt.is_empty()
    }
    /// Something in this month may be different now.
    pub fn again(&mut self, month: &str) {
        let at = self.months.iter().position(|m| m.name == month);
        if at.is_some() || !self.known || month.is_empty() {
            return self.old.extend(at);
        }
        // the first thing of a new month: the others move on by one
        let i = self.months.iter().position(|m| newer(month, &m.name)).unwrap_or(self.months.len());
        self.months.insert(i, Month { name: month.into(), notes: None });
        let going = self.going.iter_mut().map(|g| &mut g.0);
        self.old.iter_mut().chain(&mut self.doubt).chain(going).filter(|k| **k >= i).for_each(|k| *k += 1);
    }
    /// Into the tin with it
    pub fn throw(&mut self, note: Arc<Note>, out: &mut Vec<Intent>) {
        self.months.iter_mut().filter_map(|m| m.notes.as_mut()).for_each(|n| n.retain(|n| *n != note));
        self.news = true;
        let gone = note.clone();
        self.thrown.push((note, work::write(out, move |card, b| store::trash(card, &gone, b.date))));
    }
    pub fn leave(&mut self, out: &mut Vec<Intent>) {
        self.names.take().iter().for_each(|a| a.stop());
        self.going.take().iter().for_each(|(_, _, a)| a.stop());
        // who never stays until all of it is read has it the next time all the same
        if self.news {
            self.remember(out);
        }
    }
}
/// `2026-12`, the newest first, what has no date at the end
pub fn months(card: &dyn Files) -> Res<Vec<String>> {
    let mut names = store::months(card)?;
    names.retain(|n| !n.eq_ignore_ascii_case("trash"));
    names.sort_unstable_by(|a, b| newer(b, a).cmp(&newer(a, b)));
    Ok(names)
}
fn newer(a: &str, b: &str) -> bool {
    let dated = |n: &str| n.as_bytes().first().is_some_and(u8::is_ascii_digit);
    (dated(a), a) > (dated(b), b)
}
/// The notes of one month, the newest first. A month whose names are broken is as good as empty.
pub fn list(card: &dyn Files, month: &str) -> Res<Vec<Note>> {
    let mut notes = match store::list(card, month) {
        Err(Error::Bad(_) | Error::TooBig | Error::Short) => Vec::new(),
        r => r?,
    };
    notes.retain(|n| !n.trash());
    Ok(notes)
}
fn of(out: &mut Vec<Intent>, month: String) -> Notes {
    work::read(out, move |card, _| list(card, &month))
}

/// A note has the same number as long as it lies in the same file.
pub fn id(n: &Note) -> u32 {
    crc32(n.place as u32, n.file.as_bytes())
}
/// The thing of the drawer that lies in this file
pub fn note_at(card: &dyn Files, path: &str) -> Res<Option<Note>> {
    let Some(place) = [Place::Ctr, Place::Dsi].into_iter().find(|p| path.starts_with(p.root())) else {
        return Ok(None);
    };
    let file = path[place.root().len()..].trim_start_matches('/');
    let Some((month, _)) = file.split_once('/') else { return Ok(None) };
    let plain = Note::new(place, file).ok();
    if plain.is_none() && !(place == Place::Dsi && (file.ends_with(".dsnew") || file.ends_with(".dsold"))) {
        return Ok(None);
    }
    // Guessing from the extension after a failed read would erase pins and song details on the next save.
    let known = store::list(card, month)?.into_iter().find(|n| n.is_at(path));
    Ok(known.or(plain))
}
/// The page that opens it
pub fn page_of(n: &Note) -> u8 {
    match n.kind {
        Kind::Memo | Kind::File | Kind::Music => page::NOTE,
        Kind::Sticky => page::STICKY,
        Kind::Paint => page::PAINT,
        Kind::Diary => page::DIARY,
        Kind::Flip => page::FLIP,
        Kind::Voice => page::VOICE,
        Kind::Photo if crate::MADE.contains(&page::BOOTH) && ft_base::files::ext(&n.file) == "png" => page::BOOTH,
        Kind::Photo => page::PHOTOS,
    }
}
/// Papers of the sticky pile, by the colour of the note: yellow, pink, blue, green, orange, purple, white, grey
pub use ft_drawer::sticky::PAPERS;

/// How a small thing lies: its middle on the screen, turned, how large, how far lifted (0 to 1)
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub at: (f32, f32),
    pub turn: f32,
    pub size: f32,
    pub rise: f32,
}
impl Way {
    pub fn lying(at: (f32, f32), turn: f32) -> Way {
        Way { at, turn, size: 1.0, rise: 0.0 }
    }
    /// A point of the picture, from its middle, on the screen
    pub fn spot(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (s, c) = ft_draw::mat::sin_cos(self.turn);
        let (x, y) = (x * self.size, y * self.size);
        (self.at.0 + x * c - y * s, self.at.1 + x * s + y * c)
    }
    /// Is a point of the screen on a picture of this size?
    pub fn has(&self, (w, h): (f32, f32), p: (f32, f32)) -> bool {
        let (s, c) = ft_draw::mat::sin_cos(self.turn);
        let (x, y) = (p.0 - self.at.0, p.1 - self.at.1);
        (x * c + y * s).abs() * 2.0 <= w * self.size && (y * c - x * s).abs() * 2.0 <= h * self.size
    }
}
/// A picture with its shade, as it lies or lifted. `look` may be tinted.
pub fn picture(l: &mut List, w: Way, look: &Sprite, shade: &Sprite, tint: Rgba) {
    let r = w.rise;
    let size = w.size * (1.0 + 0.06 * r);
    let ground = Rgba::hex(0x24140C).fade((0.62 - 0.2 * r) * tint.0[3] as f32 / 255.0);
    let (x, y) = w.at;
    l.turned(shade, x + 4.0 * r, y + 5.0 * r, w.turn, 2.0 * size * (1.0 + 0.04 * r), ground, 0.0);
    l.turned(look, x, y - 5.0 * r, w.turn, size, tint, 0.0);
}
fn paper(k: Kind) -> (&'static Sprite, &'static Sprite) {
    match k {
        Kind::Memo => (&art::LEAF, &art::LEAF_SHADE),
        Kind::Sticky => (&art::SLIP, &art::SLIP_SHADE),
        Kind::Paint | Kind::Diary | Kind::Photo => (&art::PRINT, &art::PRINT_SHADE),
        Kind::Flip => (&art::PAD, &art::PAD_SHADE),
        Kind::Voice => (&art::MICRO, &art::MICRO_SHADE),
        Kind::File | Kind::Music => (&art::ENVELOPE, &art::ENVELOPE_SHADE),
    }
}
/// How large it lies there small
pub fn size(k: Kind) -> (f32, f32) {
    paper(k).0.size()
}
/// A sticky note on which nothing was drawn is a text.
fn is_typed(n: &Note) -> bool {
    n.kind == Kind::Sticky && files::ext(&n.file) != "png"
}
/// A made thing as it lies: its paper, and on it what it really is
pub fn lay(p: &mut Pen, n: &Note, small: &Small, w: Way) {
    under(p, n, w);
    upon(p, n, small, w);
}
/// Several that do not lie over each other: first every paper, then every picture, then what is written. The chip has to
/// change its texture only twice.
pub fn lay_all(p: &mut Pen, all: &[(&Note, Way)], small: &Small) {
    all.iter().for_each(|&(n, w)| under(p, n, w));
    for written in [false, true] {
        let some =
            all.iter().filter(|a| matches!(a.0.kind, Kind::Memo | Kind::Voice | Kind::File | Kind::Music) == written);
        some.for_each(|&(n, w)| upon(p, n, small, w));
    }
}
fn under(p: &mut Pen, n: &Note, w: Way) {
    let (look, shade) = paper(n.kind);
    let tint = if n.kind == Kind::Sticky { Rgba::hex(PAPERS[n.color as usize % 8]) } else { Rgba::WHITE };
    picture(p.l, w, look, shade, tint);
}
fn upon(p: &mut Pen, n: &Note, small: &Small, w: Way) {
    let w = Way { at: (w.at.0, w.at.1 - 5.0 * w.rise), size: w.size * (1.0 + 0.06 * w.rise), ..w };
    match n.kind {
        Kind::Memo => {
            let Some(text) = small.words(n) else { return };
            write_small(p, w, (-15.0, -23.0), 36.0, 3, text, kit::INK);
        }
        Kind::Voice => {
            let day = alloc::format!("{}.{}", n.date.month, n.date.day);
            let half = p.t.width(Font::Pen, &day) as f32 * 0.55 / 2.0;
            write_small(p, w, (-half, -13.0), 60.0, 1, &day, kit::BLUE);
        }
        Kind::File | Kind::Music if n.trash() && !n.from.is_empty() => {
            write_small(p, w, (-24.0, -2.0), 48.0, 1, files::stem(files::name(&n.from)), kit::BLUE);
        }
        Kind::File | Kind::Music => {}
        Kind::Sticky if small.words(n).is_some() => {
            let text = small.words(n).unwrap_or_default();
            write_small(p, w, (-20.0, -13.0), 41.0, 3, text, kit::INK);
        }
        k => {
            let Some(s) = small.get(n) else { return };
            let (off, size) = match k {
                // up to its edges; above, the strip with the glue is free
                Kind::Sticky => ((0.0, 3.2), 0.95),
                Kind::Flip => ((3.4, -2.0), 0.96),
                _ => ((0.0, -0.5), 1.02),
            };
            let (x, y) = w.spot(off);
            p.l.turned(&s, x, y, w.turn, w.size * size, Rgba::WHITE, 0.0);
        }
    }
}
/// A few lines by hand on something small. `from`: the upper left corner, from the middle of the picture
fn write_small(p: &mut Pen, w: Way, from: (f32, f32), wide: f32, lines: usize, text: &str, ink: Rgba) {
    const SMALL: f32 = 0.55;
    let letter = |c| p.t.letter(Font::Pen, c);
    let rows = wrap::wrap(text, &letter, (wide / SMALL) as i32, lines);
    let step = p.t.line(Font::Pen).0 as f32 * SMALL;
    for (i, r) in rows.into_iter().enumerate() {
        let row = turn::line(text, r);
        let (n, cut) = wrap::fit(&row, &|c| p.t.letter(Font::Pen, c), (wide / SMALL) as i32);
        let mut line = String::from(&row[..n]);
        if cut {
            line.push('…');
        }
        let aside = if turn::from_right(&line) { wide - p.t.width(Font::Pen, &line) as f32 * SMALL } else { 0.0 };
        let at = w.spot((from.0 + aside, from.1 + i as f32 * step));
        p.write_large(Font::Pen, at, w.turn, SMALL * w.size, ink, &line);
    }
}

/// Rows on each side of the old place in which a song is looked for at once
const NEAR: u32 = 600;
/// Looks for the song of a note in the library, a few rows in every picture.
#[derive(Default)]
pub struct Finder {
    song: Song,
    row: u32,
    stamp: Option<u32>,
    /// Row in `Shelf::Songs`, and the song
    pub found: Option<(u32, u32)>,
}
impl Finder {
    pub fn seek(&mut self, song: &Song) {
        *self = Finder { song: song.clone(), ..Finder::default() };
    }
    /// Its number if this row is the song, and whether it is the same file: otherwise it is the same song in another place.
    fn fits(&self, m: &dyn model::Model, i: u32) -> Option<(u32, bool)> {
        let row = m.row(Shelf::Songs, i)?;
        let model::Kind::Song(id) = row.kind else { return None };
        if row.name != self.song.title && !self.song.title.is_empty() {
            return None;
        }
        let info = m.info(id);
        let file = self.song.path.rsplit(['/', '\\']).next().unwrap_or("");
        let same = info.file.eq_ignore_ascii_case(file);
        (same || info.artist == self.song.artist).then_some((id, same))
    }
    /// The lists are others now. What was found is nearly always still there or not far from it, and it has to be known at once,
    /// or its cover would be gone for a moment.
    fn again(&mut self, m: &dyn model::Model, total: u32) {
        let Some((old, _)) = self.found.take() else { return };
        for far in 0..NEAR {
            for i in [old.checked_sub(far), old.checked_add(far)].into_iter().flatten().filter(|&i| i < total) {
                if let Some((id, same)) = self.fits(m, i) {
                    if same {
                        (self.found, self.row) = (Some((i, id)), total);
                        return;
                    }
                    self.found = self.found.or(Some((i, id)));
                }
            }
        }
    }
    /// True when it was found.
    pub fn step(&mut self, m: &dyn model::Model) -> bool {
        let total = m.rows(Shelf::Songs);
        let mut found = false;
        if self.stamp != Some(m.stamp()) {
            (self.stamp, self.row) = (Some(m.stamp()), 0);
            self.again(m, total);
            found = self.found.is_some();
        }
        if self.song.path.is_empty() && self.song.title.is_empty() || self.row >= total {
            return found;
        }
        let end = total.min(self.row + 60);
        for i in self.row..end {
            match self.fits(m, i) {
                Some((id, true)) => {
                    (self.found, self.row) = (Some((i, id)), total);
                    return true;
                }
                Some((id, _)) if self.found.is_none() => self.found = Some((i, id)),
                _ => {}
            }
        }
        self.row = end;
        found || end == total && self.found.is_some()
    }
}

/// A line or an even part of something that lies askew. `r`: from its middle. In the ink `c` on this stock: out of the paper's
/// own texture, so that it belongs to the same order for the picture chip as the sheet
fn board(p: &mut Pen, w: Way, r: Rect, stock: Stock, c: Rgba) {
    p.l.card(stock.tex(), corners(r).map(|q| w.spot(q)), [(8.0, 8.0); 4], c, [0.0; 4]);
}
fn corners(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
/// A piece of paper: its shadow on the mat, its grain, its cut edges, of which two catch the light. `tint`: the colour of
/// white stock
fn sheet(p: &mut Pen, w: Way, r: Rect, stock: Stock, tint: Rgba) {
    let (a, high) = (tint.0[3] as f32 / 255.0, 3.5 + 7.0 * w.rise);
    let under = r.inset(-3.0 - 0.9 * high).moved(0.55 * high, 0.8 * high);
    Askew::new(w.at, w.turn).nine(p.l, &table::SHADOW, under, kit::SHADE.fade(a * (1.4 - 0.06 * high)), 0.0);
    let grain = corners(r.moved(w.at.0 * 1.7, w.at.1 * 2.3));
    p.l.card(stock.tex(), corners(r).map(|q| w.spot(q)), grain, tint, [0.0; 4]);
    let (lit, dim) = (Rgba([255, 255, 255, 110]).fade(a), Rgba([70, 52, 24, 60]).fade(a));
    let of = if stock == Stock::Kraft { Stock::White } else { stock };
    board(p, w, Rect { h: 1.0, ..r }, of, lit);
    board(p, w, Rect { w: 1.0, ..r }, of, lit);
    board(p, w, Rect { y: r.y + r.h - 1.0, h: 1.0, ..r }, of, dim);
    board(p, w, Rect { x: r.x + r.w - 1.0, w: 1.0, ..r }, of, dim);
}

/// Paper that comes down is seen through for a moment only: `high` from 1 to 0
fn there(high: f32) -> f32 {
    (2.5 * (1.0 - high * high)).min(1.0)
}

/// One made thing as it lies large on the upper screen
pub struct Shown {
    pub note: Option<Note>,
    large: Large,
    /// The same picture as it is seen from afar
    near: Option<Sprite>,
    text: Option<String>,
    reading: Option<Asked<Res<String>>>,
    pub finder: Finder,
    /// It is laid down: 0 to 1
    t: f32,
}
/// Printed lines on paper: across, and the margin
const LINE: Rgba = Rgba([88, 132, 160, 96]);
const MARGIN: Rgba = Rgba([200, 84, 70, 120]);
/// What of it is seen at most
const LARGE: (u16, u16) = (256, 192);
const PLACE: (f32, f32) = (152.0, 119.0);
/// So much of a text is looked at
const WORDS: usize = 1200;
impl Shown {
    pub fn on(tex: Tex) -> Shown {
        Shown {
            note: None,
            large: Large::on(tex),
            near: None,
            text: None,
            reading: None,
            finder: Finder::default(),
            t: 0.0,
        }
    }
    pub fn show(&mut self, note: Option<&Note>, out: &mut Vec<Intent>) {
        if self.note.as_ref() == note {
            return;
        }
        self.reading.take().iter().for_each(|a| a.stop());
        self.note = note.cloned();
        (self.near, self.text, self.t) = (None, None, 0.0);
        self.finder.seek(note.map_or(&Song::default(), |n| &n.song));
        self.large.show(None, LARGE, out);
        self.again(out);
    }
    /// It may have changed: it is read again, and seen as it was until then.
    pub fn again(&mut self, out: &mut Vec<Intent>) {
        let Some(n) = &self.note else { return };
        let path = n.path();
        match n.kind {
            _ if n.kind == Kind::Memo || is_typed(n) => {
                self.reading = Some(work::read(out, move |c, _| work::beginning(&mut *c.open(&path)?, WORDS)))
            }
            Kind::Voice | Kind::File | Kind::Music => {}
            _ => self.large.again(&path, LARGE, out),
        }
    }
    /// Until the picture has come, its small one lies there, out of focus. True while something changes.
    pub fn step_with(&mut self, m: &Moment, small: &Small) -> bool {
        let (picture, words) = self.note.as_ref().map_or((None, None), |n| (small.get(n), small.words(n)));
        self.near = picture;
        if self.text.is_none() && self.reading.is_some() {
            self.text = words.map(String::from);
        }
        self.step(m)
    }
    /// True while something changes.
    pub fn step(&mut self, m: &Moment) -> bool {
        let mut moves = self.large.step() | self.finder.step(m.model);
        if let Some(text) = self.reading.as_ref().and_then(|a| a.take()) {
            (self.reading, self.text, moves) = (None, text.ok(), true);
        }
        if self.note.is_some() && (!self.waits() || self.near.is_some() || self.text.is_some()) {
            moves |= kit::toward(&mut self.t, 1.0, m.dt, 0.16);
        }
        moves
    }
    /// It is still on its way from the card.
    pub fn waits(&self) -> bool {
        self.large.waits() || self.reading.is_some()
    }
    /// Everything for the song that was heard: its row in the list of all songs
    pub fn song(&self) -> Option<u32> {
        self.finder.found.map(|f| f.0)
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.large.uploads(out);
    }
    pub fn leave(&mut self) {
        self.reading.take().iter().for_each(|a| a.stop());
        self.large.leave();
        (self.note, self.near, self.text, self.t) = (None, None, None, 0.0);
    }
    /// The thing on the left, its card on the right. Nothing while there is nothing to show
    pub fn draw(&self, p: &mut Pen) {
        let Some(n) = &self.note else { return };
        if self.t == 0.0 {
            return;
        }
        let k = kit::ease(self.t);
        let seed = id(n);
        let turn = ((seed >> 8 & 63) as f32 / 63.0 - 0.5) * 0.07;
        self.thing(p, n, turn, 1.0 - k);
        self.card(p, n, 1.0 - k);
    }
    fn thing(&self, p: &mut Pen, n: &Note, turn: f32, high: f32) {
        let (x, y) = (PLACE.0, PLACE.1 - 10.0 * high);
        let a = there(high);
        let way = Way { at: (x, y), turn, size: 1.0, rise: high };
        match (n.kind, self.large.get().or(self.near)) {
            (Kind::Memo, _) => self.leaf(p, way, a),
            (Kind::Sticky, _) if is_typed(n) => {
                let tint = Rgba::hex(PAPERS[n.color as usize % 8]).fade(a);
                sheet(p, way, Rect::new(-123.0, -93.0, 246.0, 186.0), Stock::White, tint);
                let Some(text) = &self.text else { return };
                let rows = wrap::wrap(text, &|c| p.t.letter(Font::Pen, c), 172, 8);
                let step = p.t.line(Font::Pen).0 as f32 * 1.28;
                for (i, r) in rows.into_iter().enumerate() {
                    let row = turn::line(text, r);
                    let wide = p.t.width(Font::Pen, &row) as f32 * 1.28;
                    let aside = if turn::from_right(&row) { 218.0 - wide } else { 0.0 };
                    let at = way.spot((-109.0 + aside, -70.0 + i as f32 * step));
                    p.write_large(Font::Pen, at, turn, 1.28, kit::INK.fade(a), &row);
                }
            }
            (Kind::Voice, _) => {
                picture(p.l, way, &art::TAPE, &art::TAPE_SHADE, Rgba::WHITE.fade(a));
                let name = if n.song.title.is_empty() { files::stem(files::name(&n.file)) } else { &n.song.title };
                let (n, cut) = wrap::fit(name, &|c| p.t.letter(Font::Pen, c), 108);
                let line = if cut { alloc::format!("{}…", &name[..n]) } else { name.into() };
                p.write_large(Font::Pen, way.spot((-55.0, -33.0)), turn, 1.0, kit::BLUE.fade(a), &line);
            }
            (Kind::File | Kind::Music, _) => {
                // an envelope with its flap, and a label with what is in it
                let r = Rect::new(-104.0, -68.0, 208.0, 136.0);
                sheet(p, way, r, Stock::Kraft, Rgba::WHITE.fade(a));
                let flap = |down: f32| [(-104.0, -68.0), (104.0, -68.0), (-7.0, -4.0 + down), (7.0, -4.0 + down)];
                let shade = Rgba([60, 36, 12, 90]).fade(a);
                p.l.card(Stock::Kraft.tex(), flap(2.0).map(|q| way.spot(q)), [(8.0, 8.0); 4], shade, [0.0; 4]);
                let (at, grain) = (flap(0.0).map(|q| way.spot(q)), flap(40.0).map(|(x, y)| (x + 150.0, y + 90.0)));
                p.l.card(Stock::Kraft.tex(), at, grain, Rgba::WHITE.fade(a), [0.0; 4]);
                let file = if n.trash() && !n.from.is_empty() { &n.from } else { &n.file };
                kit::label(p, way.spot((0.0, 30.0)), 176.0, files::name(file), turn);
            }
            // it is not there or cannot be read: the empty sheet, and which one it is
            (_, None) => {
                sheet(p, way, Rect::new(-123.0, -93.0, 246.0, 186.0), Stock::White, Rgba::WHITE.fade(a));
                kit::label(p, way.at, 176.0, files::name(&n.file), turn);
            }
            (kind, Some(s)) => {
                let (w, h) = s.size();
                let most = if self.large.get().is_some() { 1.5 } else { 9.0 };
                let scale = (246.0 / w).min(186.0 / h).min(most);
                let (w, h) = (w * scale, h * scale);
                // a sticky note is written on up to its edges, everything else is on a sheet with a white rim
                let sticky = kind == Kind::Sticky;
                let edge = if sticky { 0.0 } else { 5.0 };
                let r = Rect::new(-w / 2.0 - edge, -h / 2.0 - edge, w + 2.0 * edge, h + 2.0 * edge);
                let ground = if sticky { Rgba::hex(PAPERS[n.color as usize % 8]) } else { Rgba::WHITE };
                if kind == Kind::Flip {
                    // the leaves under the first one
                    let below = Way { at: (x + 3.0, y + 3.5), ..way };
                    sheet(p, below, r, Stock::Cream, Rgba([226, 220, 206, 255]).fade(a));
                }
                sheet(p, way, r, Stock::White, ground.fade(a));
                // not beyond the middle of the outermost dots, what follows them is not of this picture
                let (x0, y0, x1, y1) =
                    (s.x as f32 + 0.5, s.y as f32 + 0.5, (s.x + s.w) as f32 - 0.5, (s.y + s.h) as f32 - 0.5);
                let at = ft_draw::list::corners(&s, x, y, turn, scale);
                // the grounds of a flipbook are of single dots and would show a pattern of their own when they lie a little
                // aslant: the mean of two dots beside each other is even
                let even = if kind == Kind::Flip { 1.0 } else { 0.0 };
                let uv = [(x0, y0), (x1 - even, y0), (x0, y1), (x1 - even, y1)];
                p.l.card(s.tex, at, uv, Rgba::WHITE.fade(a), [0.0; 4]);
                if even > 0.0 {
                    p.l.card(s.tex, at, uv.map(|(x, y)| (x + even, y)), Rgba::WHITE.fade(a / 2.0), [0.0; 4]);
                }
                let across = |top: f32, high: f32| Rect::new(r.x, top, r.w, high);
                if kind == Kind::Flip {
                    let bar = Rect::new(r.x - 9.0, r.y - 1.0, 13.0, r.h + 5.0);
                    board(p, way, bar, Stock::White, Rgba::hex(0x3A4654).fade(a));
                    board(p, way, Rect { w: 1.5, ..bar }, Stock::White, Rgba::hex(0x6C7A8A).fade(a));
                    board(p, way, Rect { x: bar.x + 11.5, w: 1.5, ..bar }, Stock::White, Rgba::hex(0x27303A).fade(a));
                } else if sticky {
                    // the glue holds it above; below it stands off the mat
                    let dark = |a0: f32, a1: f32| {
                        let c = |v: f32| Rgba([70, 46, 10, 255]).fade(v * a);
                        [c(a0), c(a0), c(a1), c(a1)]
                    };
                    for (r, c) in
                        [(across(r.y, 13.0), dark(0.0, 0.09)), (across(r.y + r.h - 34.0, 34.0), dark(0.0, 0.16))]
                    {
                        let at = corners(r).map(|q| way.spot(q));
                        p.l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], c, [0.0; 4]);
                    }
                } else {
                    let (tx, ty) = way.spot((0.0, r.y));
                    kit::tape(p, (tx, ty), turn - 0.05, id(n));
                }
            }
        }
    }
    /// A page of the writing pad with as much of the text as it holds
    fn leaf(&self, p: &mut Pen, w: Way, a: f32) {
        const STEP: f32 = 18.0;
        let r = Rect::new(w.at.0 - 100.0, w.at.1 - 101.0, 200.0, 202.0);
        let straight = Way { turn: 0.0, ..w };
        sheet(p, straight, Rect::new(-100.0, -101.0, 200.0, 202.0), Stock::Cream, Rgba::WHITE.fade(a));
        for i in 0..10 {
            let line = Rect::new(-99.0, -79.0 + i as f32 * STEP, 198.0, 1.0);
            board(p, straight, line, Stock::Cream, LINE.fade(a));
        }
        board(p, straight, Rect::new(-82.0, -100.0, 1.0, 200.0), Stock::Cream, MARGIN.fade(a));
        let Some(text) = &self.text else { return };
        let f = p.font();
        let (step, wide) = (if p.large { 2 } else { 1 }, (r.w - 30.0) as i32);
        let rows = wrap::wrap(text, &|c| p.t.letter(f, c), wide, 10 / step + 1);
        for (i, row) in rows.into_iter().take(10 / step).enumerate() {
            let line = Rect::new(r.x + 23.0, r.y + 4.0 + (i * step) as f32 * STEP, r.w - 28.0, STEP * step as f32);
            let row = turn::line(text, row);
            let side = if turn::from_right(&row) { Align::Right } else { Align::Left };
            p.t.label(p.l, f, line, side, kit::INK.fade(a), &row);
        }
        kit::tape(p, (w.at.0, r.y), -0.04, 1);
    }
    /// The card beside it, as they are kept in a box: the stamp of the day, the cover glued on, and the song that was heard
    fn card(&self, p: &mut Pen, n: &Note, high: f32) {
        // the lines are printed as far apart as the letters are high
        let (font, small, step) =
            if p.large { (Font::Title, Font::Body, 20.0) } else { (Font::Body, Font::Small, 16.0) };
        let a = there(high);
        let song = !n.song.title.is_empty();
        let r = Rect::new(290.0, 30.0 - 6.0 * high, 100.0, if song { 132.0 + 3.0 * step } else { 44.0 });
        let middle = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let way = Way { at: middle, turn: 0.0, size: 1.0, rise: high };
        sheet(p, way, Rect::new(-r.w / 2.0, -r.h / 2.0, r.w, r.h), Stock::Cream, Rgba::WHITE.fade(a));
        if song {
            let line = |y: f32| Rect::new(1.0 - r.w / 2.0, y - r.h / 2.0, r.w - 2.0, 1.0);
            board(p, way, line(40.0), Stock::Cream, MARGIN.fade(a));
            (1..4).for_each(|i| board(p, way, line(122.0 + i as f32 * step), Stock::Cream, LINE.fade(a)));
        }
        if n.date.year > 0 {
            kit::date_stamp(p, (middle.0, r.y + 21.0), &n.date, -0.05, id(n));
        }
        if !song {
            return;
        }
        let print = Way { at: (middle.0, r.y + 83.0), turn: 0.035, size: 1.0, rise: 0.0 };
        self.sleeve(p, print, a);
        let here = self.finder.found.is_some();
        let ink = if here { kit::INK } else { kit::FAINT };
        let row = |i: usize| Rect::new(r.x + 6.0, r.y + 123.0 + step * i as f32, r.w - 12.0, step);
        let rows = wrap::title(&n.song.title, &|c| p.t.letter(font, c), r.w as i32 - 12, 2);
        let last = rows.len();
        for (i, words) in rows.into_iter().enumerate() {
            p.t.label(p.l, font, row(i), Align::Middle, ink.fade(a), &turn::line(&n.song.title, words));
        }
        p.t.label(p.l, small, row(last), Align::Middle, kit::FAINT.fade(a), &n.song.artist);
    }
    fn sleeve(&self, p: &mut Pen, w: Way, a: f32) {
        let album = self.finder.found.and_then(|(_, id)| p.m.model.find(Shelf::Albums, model::Kind::Song(id)));
        cover(p, album, w, 32.0, a);
    }
    /// The album whose small cover is wanted
    pub fn cover(&self, m: &dyn model::Model) -> Option<u32> {
        self.finder.found.and_then(|(_, id)| m.find(Shelf::Albums, model::Kind::Song(id)))
    }
}
/// The cover of an album as a small print with a white rim, `half` points from its middle to its edge. `a`: opacity
pub fn cover(p: &mut Pen, album: Option<u32>, w: Way, half: f32, a: f32) {
    let print = Rect::new(-half - 3.0, -half - 3.0, 2.0 * half + 6.0, 2.0 * half + 6.0);
    sheet(p, w, print, Stock::White, Rgba::WHITE.fade(a));
    let m = p.m.model;
    let (x, y) = w.at;
    match album.and_then(|i| m.album(i)).map(|a| a.cover) {
        Some(Cover::Here(tex)) => {
            let s = Sprite { tex, x: 0, y: 0, w: 128, h: 128, scale: 1 };
            p.l.turned(&s, x, y, w.turn, 2.0 * half / 128.0, Rgba::WHITE.fade(a), 0.0)
        }
        Some(Cover::Coming(Some([c, d]))) => {
            let whole = |[r, g, b]: [u8; 3]| Rgba([r, g, b, 255]).fade(a);
            let at = corners(Rect::new(-half, -half, 2.0 * half, 2.0 * half)).map(|q| w.spot(q));
            let c = [whole(c), whole(c), whole(d), whole(d)];
            p.l.quad(Tex::NONE, Blend::Alpha, at, [(0.0, 0.0); 4], c, [0.0; 4]);
        }
        _ => {
            let size = 2.0 * half / art::RECORD.size().1;
            p.l.turned(&art::RECORD, x, y, w.turn, size, Rgba::WHITE.fade(a), 0.0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drawer::tests::Card;
    use alloc::{format, vec};
    use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
    use ft_base::{Date, Mem};
    use ft_view::model::Model;
    use ft_view::work::{Bench, Go, Work};

    /// A list has changed somewhere: the song of a note stays known, or its cover would be gone for a moment.
    #[test]
    fn found_again_at_once() {
        let mut demo = ft_view::demo::Demo::new();
        let model::Kind::Song(id) = demo.row(Shelf::Songs, 7).unwrap().kind else { panic!() };
        let i = demo.info(id);
        let song =
            Song { title: i.title.into(), artist: i.artist.into(), path: format!("/x/{}", i.file), ..Song::default() };
        let mut f = Finder::default();
        f.seek(&song);
        while !f.step(&demo) {}
        let found = f.found.unwrap();
        for _ in 0..3 {
            demo.stamp += 1;
            assert!(f.step(&demo) && f.found == Some(found) && !f.step(&demo));
        }
    }
    /// Something is thrown away from a card that is slow, and then from one that is out: it is seen again exactly when it is
    /// still there.
    #[test]
    fn thrown_away_or_not() {
        let card = Card(Mem::new(), AtomicBool::new(false));
        for day in 10..14 {
            card.0.put(&format!("{}/2026-12/12{day}-2000.txt", store::ROOT), vec![b'a'; day]);
        }
        let (mut all, mut work, mut now) = (Everything::default(), Vec::<(Work, u32)>::new(), 0);
        let mut run = |all: &mut Everything, thrown: Option<Arc<Note>>, may: bool, ms: u32| {
            let mut out = Vec::new();
            thrown.into_iter().for_each(|n| all.throw(n, &mut out));
            for _ in 0..ms / 16 {
                now += 16;
                all.step(16, 0, &mut out);
                work.extend(out.drain(..).filter_map(|i| if let Intent::Work(w) = i { Some((w, 0)) } else { None }));
                for _ in 0..work.len() {
                    let (w, at) = work.remove(0);
                    let b = Bench::new(&card, (true, may), Date::default(), now, false);
                    match if at > now { Go::Wait(at - now) } else { w.step(&b) } {
                        Go::On => work.push((w, 0)),
                        Go::Wait(ms) => work.push((w, now + ms)),
                        Go::Over => {}
                    }
                }
            }
        };
        let notes = |all: &Everything| all.months[0].notes.clone().unwrap();
        run(&mut all, None, true, 200);
        assert_eq!(notes(&all).len(), 4);
        let first = notes(&all)[0].clone();
        run(&mut all, Some(first), false, 100);
        // the page of another one was open meanwhile
        all.again("2026-12");
        run(&mut all, None, false, 1000);
        assert_eq!(notes(&all).len(), 3);
        run(&mut all, None, true, 1000);
        assert_eq!((notes(&all).len(), store::list(&card, "Trash").unwrap().len()), (3, 1));
        card.1.store(true, Relaxed);
        let first = notes(&all)[0].clone();
        run(&mut all, Some(first), true, 1000);
        assert_eq!(notes(&all).len(), 2);
        card.1.store(false, Relaxed);
        run(&mut all, None, true, 4000);
        assert_eq!((notes(&all).len(), store::list(&card, "Trash").unwrap().len()), (3, 1));
        assert!(all.done());
    }
    /// The second time everything is there at once, and what has changed on the card meanwhile is put right.
    #[test]
    fn remembered() {
        let card = Card(Mem::new(), AtomicBool::new(false));
        let path = |m: u32, d: u32| format!("{}/2026-{m:02}/{m:02}{d}-2000.txt", store::ROOT);
        for (m, d) in (1..=12).flat_map(|m| [(m, 10), (m, 11)]) {
            card.0.put(&path(m, d), *b"a");
        }
        // frames until the condition is met; what was asked of the card, one thing in a frame
        let run = |all: &mut Everything, card: &Card, until: &dyn Fn(&Everything) -> bool| {
            let (mut n, mut out) = (0, Vec::new());
            while !until(all) {
                n += 1;
                assert!(n < 300);
                all.step(16, 0, &mut out);
                for i in out.drain(..) {
                    let Intent::Work(w) = i else { continue };
                    assert_eq!(w.step(&Bench::new(card, (true, true), Date::default(), 0, false)), Go::Over);
                }
            }
            n
        };
        let count = |all: &Everything| all.months.iter().flat_map(|m| m.notes.iter().flatten()).count();
        let mut all = Everything::default();
        assert!(run(&mut all, &card, &|a| a.whole()) > 12);
        // left at once: what has been read is not lost
        let mut out = Vec::new();
        all.leave(&mut out);
        for i in out {
            let Intent::Work(w) = i else { continue };
            w.step(&Bench::new(&card, (true, true), Date::default(), 0, false));
        }
        let mut all = Everything::default();
        assert!(run(&mut all, &card, &|a| a.whole()) < 4);
        assert_eq!(count(&all), 24);

        // another console had the card
        card.0.remove(&path(3, 10)).unwrap();
        card.0.put(&path(5, 12), *b"a");
        card.0.put("/Drawer/2025-07/0701-2000.png", *b"a");
        let mut all = Everything::default();
        run(&mut all, &card, &|a| a.whole());
        run(&mut all, &card, &|a| a.done() && !a.news);
        assert_eq!((count(&all), all.months.len()), (25, 13));
        assert_eq!(all.months[9].notes.as_ref().unwrap().len(), 1);
        assert_eq!(all.months[7].notes.as_ref().unwrap().len(), 3);
        // nothing is written when nothing is new
        let mut all = Everything::default();
        run(&mut all, &card, &|a| a.done());
        assert!(!all.news && count(&all) == 25);
    }
}
