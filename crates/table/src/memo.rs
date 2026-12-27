// SPDX-License-Identifier: GPL-3.0-only
//! The notepad: a pad with a wire spine whose leaves are turned over the top. Somebody writes on it with the keys below, or pulls
//! the sheet down onto the lower screen and points at it with the pen. Text files of the card lie on the same paper.
use crate::{
    art, kit,
    kit::{BoardKind, Choice, Did, Editor, Keys, Pen, Picked, Press, Sheet, Sound, Writing},
    made, page,
    reader::tools::{Find, Seek},
    texts::{self, Aside, Filer, Form},
    work::{self, Asked, Keeper, Large},
    writer::Writer,
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use ft_base::{files, Date, Error, Files, Res};
use ft_draw::{Font, List, Rect, Tex, Type, Upload};
use ft_drawer::store::{Kind, Note, Song};
use ft_image::{Fit, Loader};
use ft_view::{
    input::Phase,
    scene::Moment,
    toy::{Given, Toy, Want},
    words::{clock, Pair},
    Input, Intent,
};

mod draw;
#[cfg(test)]
mod tests;

pub fn new() -> Box<dyn Toy> {
    Box::<Pad>::default()
}

/// The photograph of a note is as large as the DSi edition keeps it.
const PHOTO: (u16, u16) = (320, 240);
/// and it is shown a little smaller.
const LARGE: (u16, u16) = (208, 152);
const ROOM: usize = 2 << 20;
/// Why a file is not opened that could be read
const WRITTEN: Error = Error::Unsupported("writing");
/// Milliseconds that something is said on the sheet
const SAID: u32 = 3000;
/// Seconds for the sheet to come down to the pen, and for a leaf to go over the wire
const DOWN: f32 = 0.24;
const TURN: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Paper {
    #[default]
    Lines,
    Squares,
    Plain,
    Grid,
}
const PAPERS: [(Paper, Pair); 4] = [
    (Paper::Lines, Pair("줄", "Lines")),
    // tr: kind of paper: a square for each letter, as Korean pupils use it
    (Paper::Squares, Pair("원고지", "Letter squares")),
    // tr: kind of paper: nothing is printed on it
    (Paper::Plain, Pair("백지", "Blank")),
    (Paper::Grid, Pair("모눈", "Squares")),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    Box,
    Date,
    Song,
    Sheet,
    Copy,
    Paste,
    Keys,
    New,
    More,
}
/// Erasers above the keys, and under the sheet when that lies below
const ABOVE: [Key; 6] = [Key::Box, Key::Date, Key::Song, Key::New, Key::Sheet, Key::More];
const UNDER: [Key; 5] = [Key::Copy, Key::Paste, Key::Keys, Key::New, Key::More];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Undo,
    Redo,
    Find,
    All,
    Paper,
    Photo,
    Phone,
    Code,
    New,
    Throw,
}
/// Where the text lies
enum Keep {
    Drawer(Box<Keeper>),
    Card(Box<Filer>),
}
impl Keep {
    fn touched(&mut self) {
        match self {
            Keep::Drawer(k) => k.touched(),
            Keep::Card(k) => k.touched(),
        }
    }
    fn failed(&self) -> Option<Error> {
        match self {
            Keep::Drawer(k) => k.failed(),
            Keep::Card(k) => k.failed(),
        }
    }
    fn unsaved(&self) -> bool {
        match self {
            Keep::Drawer(k) => k.unsaved(),
            Keep::Card(k) => k.unsaved(),
        }
    }
    fn leave(&mut self) {
        match self {
            Keep::Drawer(k) => k.leave(),
            Keep::Card(k) => k.leave(),
        }
    }
    fn is_leaving(&self) -> bool {
        match self {
            Keep::Drawer(k) => k.is_leaving(),
            Keep::Card(k) => k.is_leaving(),
        }
    }
    fn is_gone(&self) -> bool {
        match self {
            Keep::Drawer(k) => k.is_gone(),
            Keep::Card(k) => k.is_gone(),
        }
    }
    fn note(&self) -> Option<&Note> {
        match self {
            Keep::Drawer(k) => Some(&k.note),
            Keep::Card(_) => None,
        }
    }
}
/// What was read from the card
struct Opened {
    text: String,
    note: Option<Note>,
    form: Form,
}
fn open(card: &dyn Files, path: &str) -> Res<Opened> {
    let note = made::note_at(card, path)?;
    if note.as_ref().is_some_and(|n| n.kind != Kind::Memo && !texts::is_text(path)) {
        return Err(Error::Bad("kind"));
    }
    let (text, form) = texts::read(&card.read(path, texts::LIMIT)?)?;
    // a note may have nothing but its photograph, and a file cannot be empty
    let text = if text == "\n" { String::new() } else { text };
    Ok(Opened { text, note: note.filter(|n| n.kind == Kind::Memo && !n.trash()), form })
}
#[derive(Default)]
enum State {
    #[default]
    Here,
    Reading(String, Option<Asked<Res<Opened>>>),
    /// It cannot be corrected here: why, and which file it is
    Shut(Error, String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum After {
    Close,
    Fresh,
}
struct Pad {
    hand: kit::Hand,
    bar: kit::Bar,
    press: Press<Key>,
    /// Where the erasers lie across: above the keys, and under the sheet
    rows: [Vec<Rect>; 2],
    noise: kit::Noise,
    sheet: Option<(Sheet, Vec<Act>, bool)>,
    writer: Option<Writer>,
    /// The same text on the lower screen
    below: Writing,
    keep: Keep,
    state: State,
    after: Option<After>,
    want: Option<Want>,
    /// The sheet lies below, and how far it has come down
    down: bool,
    came: f32,
    /// A leaf on its way over the wire: how far, and whether it goes up
    leaf: (f32, bool),
    /// Whether the file can be corrected at all
    may: Option<Asked<Res<()>>>,
    /// Milliseconds since a file was asked for
    waited: u32,
    /// The pen pushes the sheet from its margin.
    push: Option<(f32, usize)>,
    rolled: f32,
    /// A was held while the cross marked something.
    marked: bool,
    find: Option<Find>,
    paper: Paper,
    phone: bool,
    /// The first of the erasers lies on the right.
    right: bool,
    known: bool,
    returning: bool,
    photo: Large,
    photo_wait: kit::PhotoWait,
    has_photo: bool,
    slid: f32,
    /// A photograph that is not on the card yet. Empty: it goes away.
    second: Option<Vec<u8>>,
    taking: Option<Asked<Res<Vec<u8>>>>,
    /// Somebody chooses a photograph; the one that was chosen
    asks: bool,
    picture: Option<String>,
    look: bool,
    changes: u32,
    said: Option<(Pair, u32)>,
    blink: u32,
    today: Date,
    /// A song plays that the eraser could write down.
    plays: bool,
    wrote: bool,
    fresh: bool,
}
impl Default for Pad {
    fn default() -> Pad {
        Pad {
            hand: Default::default(),
            bar: Default::default(),
            press: Default::default(),
            rows: Default::default(),
            noise: Default::default(),
            sheet: None,
            writer: None,
            below: Writing::lines(draw::BELOW, Font::Body, 18.0),
            keep: Keep::Drawer(Box::new(Keeper::new(Kind::Memo, "txt"))),
            state: State::Here,
            after: None,
            want: None,
            down: false,
            came: 0.0,
            leaf: (1.0, true),
            may: None,
            waited: 0,
            push: None,
            rolled: 0.0,
            marked: false,
            find: None,
            paper: Paper::Lines,
            phone: false,
            right: false,
            known: false,
            returning: false,
            photo: Large::on(Tex::page(0)),
            photo_wait: Default::default(),
            has_photo: false,
            slid: 0.0,
            second: None,
            taking: None,
            asks: false,
            picture: None,
            look: false,
            changes: 0,
            said: None,
            blink: 0,
            today: Date::default(),
            plays: false,
            wrote: false,
            fresh: true,
        }
    }
}
fn song_of(m: &Moment) -> Song {
    let n = m.model.now();
    if n.title.is_empty() {
        return Song::default();
    }
    Song { path: m.model.file_of(n.id).0, title: n.title.into(), artist: n.artist.into(), seconds: n.len_ms / 1000 }
}
/// A photograph as the note keeps it
fn shrink(out: &mut Vec<Intent>, path: String) -> Asked<Res<Vec<u8>>> {
    let mut loader = None;
    let mut dots: Option<(Vec<u16>, usize, ft_image::write::Writer)> = None;
    work::steps(out, move |card| {
        if let Some((px, w, j)) = &mut dots {
            if !j.step(px, *w, 10)? {
                return Ok(None);
            }
            return dots.take().map(|d| d.2.done()).ok_or(Error::Missing).map(Some);
        }
        let l = match &mut loader {
            Some(l) => l,
            none => none.insert(Loader::open(card.open(&path)?, Fit { w: PHOTO.0, h: PHOTO.1, fill: false }, ROOM)?),
        };
        for _ in 0..8 {
            if l.step()? {
                let Some(done) = loader.take() else { return Err(Error::Missing) };
                let turn = done.turn();
                let p = done.take()?.turned(turn)?;
                let (w, h) = (p.w as usize, p.h as usize);
                let mut px = Vec::new();
                px.try_reserve_exact(w * h).map_err(|_| Error::NoMemory)?;
                let to = |c: &[u8]| (c[0] as u16 >> 3) << 11 | (c[1] as u16 >> 2) << 5 | c[2] as u16 >> 3;
                px.extend(p.rgb.chunks_exact(3).take(w * h).map(to));
                dots = Some((px, w, ft_image::write::Writer::new(w, h)?));
                return Ok(None);
            }
        }
        Ok(None)
    })
}
impl Pad {
    fn writer(&mut self, m: &Moment) -> &mut Writer {
        let phone = self.phone;
        self.writer.get_or_insert_with(|| {
            let mut w = Writer::new(kit::tongue(m), kit::LIMIT);
            w.writing.pages = true;
            w.set_kind(if phone { BoardKind::Phone } else { BoardKind::Letters });
            w
        })
    }
    fn editor(&mut self) -> Option<&mut Editor> {
        self.writer.as_mut().map(|w| &mut w.editor)
    }
    fn is_empty(&self) -> bool {
        self.writer.as_ref().is_none_or(|w| w.editor.is_empty())
    }
    /// The song that plays when the first letter is written is that of the note.
    fn touched(&mut self, m: &Moment) {
        let empty = self.is_empty() && !self.has_photo && self.second.is_none();
        if let Keep::Drawer(k) = &mut self.keep {
            if k.is_new() && k.note.song.title.is_empty() {
                let now = m.model.now();
                (k.note.song, k.note.at) = (song_of(m), (!now.title.is_empty()).then_some(now.ms));
            }
            if empty && k.is_new() {
                return k.blank();
            }
        }
        self.keep.touched();
    }
    fn save(&mut self, ms: u32, out: &mut Vec<Intent>) -> bool {
        let text = self.writer.as_ref().map_or("", |w| w.editor.text());
        match &mut self.keep {
            Keep::Drawer(k) => {
                let second = &self.second;
                let make = || {
                    let body = if text.is_empty() { "\n" } else { text };
                    (Box::new(Vec::from(body)) as Box<dyn work::Body>, second.clone())
                };
                let was = k.is_new();
                let draw = k.step(ms, out, make);
                if self.second.is_some() && !k.unsaved() {
                    self.second = None;
                }
                if was && !k.is_new() {
                    self.wrote = true;
                }
                draw
            }
            Keep::Card(k) => {
                let before = k.form.set;
                let draw = k.step(ms, out, || text.into());
                if before != k.form.set {
                    // tr: the text file has another character set now, because its old one lacks a letter
                    self.said = Some((Pair("UTF-8로 저장함", "Saved as UTF-8"), SAID));
                }
                self.wrote |= k.has_written();
                draw
            }
        }
    }
    fn lay_photo(&mut self, out: &mut Vec<Intent>) {
        let path = self.keep.note().and_then(|n| Some(format!("{}/{}", n.place.root(), n.second()?)));
        self.photo.show(path.as_deref().filter(|_| self.has_photo), LARGE, out);
    }
    fn next_opening(&mut self) -> Option<Pad> {
        let Keep::Drawer(k) = &mut self.keep else { return None };
        let mut next = Pad::default();
        match &self.state {
            State::Here => {}
            State::Reading(path, _) if self.returning => {
                next.state = State::Reading(path.clone(), None);
                next.returning = true;
                return Some(next);
            }
            _ => return None,
        }
        next.down = self.down;
        next.came = self.down as u8 as f32;
        if k.unsaved() {
            // The worker may still be waiting for eight seconds of music. Keep the same save slot.
            k.stay();
            core::mem::swap(&mut next.keep, &mut self.keep);
            next.writer = self.writer.take();
            next.changes = self.changes;
            next.second = self.second.take();
            next.look = self.has_photo;
        } else if !k.is_new() {
            next.state = State::Reading(k.note.path(), None);
            next.returning = true;
        }
        Some(next)
    }
    /// A clean sheet, as when the page came up. The one before is on its way to the card.
    fn clear(&mut self) {
        let mut new = Pad { paper: self.paper, phone: self.phone, known: true, ..Pad::default() };
        // the texture goes back with the uploads of this page
        core::mem::swap(&mut new.photo, &mut self.photo);
        new.photo.leave();
        (new.bar, new.noise) = (core::mem::take(&mut self.bar), core::mem::take(&mut self.noise));
        (new.hand, new.wrote, new.blink) = (self.hand, self.wrote, self.blink);
        *self = new;
    }
    fn read(&mut self, m: &Moment, out: &mut Vec<Intent>) -> bool {
        if let Some(answer) = self.may.as_ref().and_then(|a| a.take()) {
            self.may = None;
            if let (Err(_), Keep::Card(k)) = (answer, &self.keep) {
                // said before anything is written: it lies inside an archive, or the card is locked
                self.state = State::Shut(WRITTEN, k.path.clone());
                return true;
            }
        }
        let State::Reading(path, asked) = &mut self.state else { return false };
        self.waited += (m.dt * 1000.0) as u32;
        let path = path.clone();
        let Some(job) = asked else {
            *asked = Some(work::read(out, move |card, _| open(card, &path)));
            return false;
        };
        let Some(answer) = job.take() else { return false };
        let returning = core::mem::take(&mut self.returning);
        if returning && !matches!(&answer, Ok(o) if o.note.is_some()) {
            // A thrown or missing note must never become a text file editor.
            self.state = State::Here;
            (self.down, self.came) = (false, 0.);
            return true;
        }
        match answer {
            Ok(o) => {
                self.state = State::Here;
                let e = &mut self.writer(m).editor;
                e.set(&o.text);
                // a long one is read from its beginning, a short one goes on where it ended
                let short = o.note.is_some() && o.text.len() < 200 && o.text.matches('\n').count() < 8;
                e.go_to(if short { o.text.len() } else { 0 }, false);
                self.changes = e.changes();
                self.keep = match o.note {
                    Some(n) => Keep::Drawer(Box::new(Keeper::of(n))),
                    None => {
                        self.may = Some(texts::can_write(out, path.clone()));
                        Keep::Card(Box::new(Filer::new(path, o.form, Aside::Tin)))
                    }
                };
                self.look = true;
                // An explicit file opens for reading. Returning to the pad keeps the keyboard in place.
                if !returning {
                    (self.down, self.came) = (true, 1.0);
                }
            }
            Err(e) => self.state = State::Shut(e, path),
        }
        true
    }
    fn remember(&self, out: &mut Vec<Intent>) {
        let n = PAPERS.iter().position(|p| p.0 == self.paper).unwrap_or(0);
        out.push(Intent::Keep(page::NOTE, vec![n as u8, self.phone as u8]));
    }
    fn menu(&mut self, m: &Moment, by_buttons: bool) {
        let w = m.model.words();
        let tr = |ko, en| w.tr(ko, en);
        let Some(e) = self.writer.as_ref().map(|w| &w.editor) else { return };
        let note = matches!(self.keep, Keep::Drawer(_));
        let paper = PAPERS.iter().find(|p| p.0 == self.paper).map_or("", |p| w.say(p.1));
        let mut all = vec![
            (Act::Undo, Choice::new(tr("되돌리기", "Undo")).off(!e.can_undo())),
            (Act::Redo, Choice::new(tr("다시 하기", "Redo")).off(!e.can_redo())),
            (Act::Find, Choice::new(tr("찾기", "Find")).off(e.is_empty())),
            (Act::All, Choice::new(tr("모두 고르기", "Select all")).off(e.is_empty())),
            (Act::Paper, Choice::new(tr("종이", "Paper")).value(paper)),
        ];
        if note {
            let has = self.has_photo;
            let name = if has { tr("사진 떼기", "Remove photo") } else { tr("사진 붙이기", "Attach photo") };
            all.push((Act::Photo, Choice::new(name).off(self.taking.is_some())));
        }
        let kind = if self.phone { tr("휴대폰", "Phone") } else { tr("컴퓨터", "Computer") };
        // tr: which keyboard is there, that of a telephone or that of a computer
        all.push((Act::Phone, Choice::new(tr("글자판", "Keyboard")).value(kind)));
        all.push((Act::Code, Choice::new(tr("QR 보기", "Show QR")).off(e.is_empty())));
        if note {
            let blank = self.is_empty() && !self.has_photo;
            all.push((Act::New, Choice::new(tr("새 종이", "New sheet")).off(blank)));
            all.push((Act::Throw, Choice::new(tr("버리기", "Throw away")).off(blank)));
        }
        let (acts, choices): (Vec<_>, Vec<_>) = all.into_iter().unzip();
        let from = self.places(self.down).last().map_or(kit::WORK, |k| k.1);
        let sheet = Sheet::new(from, choices);
        self.sheet = Some((if by_buttons { sheet.by_buttons() } else { sheet }, acts, by_buttons));
    }
    /// What is marked, or everything
    fn chosen(&self) -> &str {
        let Some(e) = self.writer.as_ref().map(|w| &w.editor) else { return "" };
        e.marked().and_then(|r| e.text().get(r)).unwrap_or(e.text())
    }
    /// True when the note of choices stays open
    fn act(&mut self, a: Act, m: &Moment, out: &mut Vec<Intent>) -> bool {
        let Some(w) = &mut self.writer else { return false };
        match a {
            Act::Undo => _ = w.editor.undo(),
            Act::Redo => _ = w.editor.redo(),
            Act::Find => self.find = Some(Find::new(kit::tongue(m))),
            Act::All => {
                w.editor.mark_all();
                self.down = true;
            }
            Act::Paper => {
                let i = PAPERS.iter().position(|p| p.0 == self.paper).unwrap_or(0);
                self.paper = PAPERS[(i + 1) % 4].0;
                self.remember(out);
            }
            Act::Photo if self.has_photo => {
                (self.has_photo, self.second) = (false, Some(Vec::new()));
                self.photo.show(None, (0, 0), out);
                self.touched(m);
                // tr: the photograph was taken off the note and is a thing of its own now
                self.said = Some((Pair("사진은 서랍에 있음", "The photo is in the drawer"), SAID));
            }
            Act::Photo => (self.want, self.asks) = (Some(Want::Picture), true),
            Act::Phone => {
                self.phone = !self.phone;
                w.set_kind(if self.phone { BoardKind::Phone } else { BoardKind::Letters });
                self.down = false;
                self.remember(out);
            }
            Act::Code => self.want = Some(Want::Page(page::QR, Given::Text(self.chosen().into()))),
            Act::New => {
                self.keep.leave();
                self.after = Some(After::Fresh);
            }
            Act::Throw => {
                if let Keep::Drawer(k) = &mut self.keep {
                    if k.is_new() && !k.unsaved() {
                        k.blank();
                    }
                }
                self.throw(out);
            }
        }
        matches!(a, Act::Undo | Act::Redo | Act::Paper)
    }
    /// Into the tin, written before or not, and a clean sheet comes up.
    fn throw(&mut self, out: &mut Vec<Intent>) {
        if let Keep::Drawer(k) = &mut self.keep {
            k.now();
        }
        self.save(0, out);
        if let Keep::Drawer(k) = &mut self.keep {
            k.throw(out);
        }
        self.wrote = true;
        self.clear();
    }
    /// The erasers that lie there now
    fn places(&self, under: bool) -> Vec<(Key, Rect)> {
        let y = if under { 173.0 } else { [14.0, 5.0][self.phone as usize] };
        let keys: &[Key] = if under { &UNDER } else { &ABOVE };
        let place = |r: &Rect| if self.right { Rect { y, ..*r }.turned(320.0) } else { Rect { y, ..*r } };
        let lie = |(&k, r): (&Key, &Rect)| (r.w > 0.0).then(|| (k, place(r)));
        keys.iter().zip(&self.rows[under as usize]).filter_map(lie).collect()
    }
    fn is_off(&self, k: Key) -> bool {
        match k {
            Key::New => self.keep.note().is_none() || self.is_empty() && !self.has_photo || self.taking.is_some(),
            Key::Copy => self.is_empty(),
            Key::Song => !self.plays,
            Key::Paste => crate::qr::copied().is_empty(),
            _ => false,
        }
    }
    fn tap(&mut self, k: Key, m: &Moment) {
        if k == Key::More {
            return self.menu(m, false);
        }
        if k == Key::Copy {
            crate::qr::copy(self.chosen());
            self.said = Some((Pair("복사됨", "Copied"), SAID));
            return;
        }
        let song = song_of(m);
        let now = m.model.status().date;
        let Some(w) = &mut self.writer else { return };
        w.board.rest();
        let done = match k {
            Key::Box => w.editor.give_box(),
            Key::Date => w.editor.insert(&format!("{} {}", m.model.words().day(&now), &*clock(&now))),
            Key::Song if song.title.is_empty() => true,
            Key::Song if song.artist.is_empty() => w.editor.insert(&format!("♪ {}", song.title)),
            Key::Song => w.editor.insert(&format!("♪ {} - {}", song.title, song.artist)),
            Key::Paste => w.editor.insert(&crate::qr::copied()),
            Key::Sheet | Key::Keys => {
                self.lay(k == Key::Sheet);
                true
            }
            _ => true,
        };
        if !done {
            // tr: the notepad takes no more letters
            self.said = Some((Pair("종이가 가득 참", "The sheet is full"), SAID));
        }
    }
    /// The sheet comes down to the pen, or goes up to make room for the keys.
    fn lay(&mut self, down: bool) {
        if down != self.down {
            self.down = down;
            self.press.forget();
        }
    }
    fn on_desk(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys.down;
        if self.bar.back || k.has(Keys::B) {
            self.bar.back = false;
            self.keep.leave();
            self.after = Some(After::Close);
            return true;
        }
        if k.has(Keys::Y) {
            self.menu(m, true);
            return true;
        }
        if k.has(Keys::X) {
            self.lay(!self.down);
            self.noise.make(m, i, out, Sound::Paper);
            return true;
        }
        let places = self.places(self.down);
        let hit = |(x, y): (f32, f32)| places.iter().find(|p| p.1.inset(-3.0).has(x, y)).map(|p| p.0);
        let off = [Key::Copy, Key::Paste, Key::Song, Key::New].map(|k| self.is_off(k).then_some(k));
        let did = self.press.step(&self.hand.finger, |at| hit(at).filter(|k| !off.contains(&Some(*k))));
        match did {
            Did::Down(_) => self.noise.make(m, i, out, Sound::Rubber),
            Did::Tap(k) => {
                if k == Key::New {
                    self.act(Act::New, m, out);
                } else {
                    self.tap(k, m);
                }
                if matches!(k, Key::Sheet | Key::Keys) {
                    self.noise.make(m, i, out, Sound::Paper);
                }
            }
            _ => {}
        }
        let mut draw = self.press.moves(m.dt) | (did != Did::Nothing);
        if self.press.held().is_none() && did == Did::Nothing {
            draw |= if self.down {
                self.on_sheet(i)
            } else if let Some(w) = &mut self.writer {
                w.keys(m, i, &self.hand, &mut self.noise, out)
            } else {
                false
            };
        }
        draw | self.writer(m).moves(m.dt) | self.below.moves(m.dt)
    }
    /// The pen and the buttons on the sheet that lies below
    fn on_sheet(&mut self, i: &Input) -> bool {
        let Some(w) = &mut self.writer else { return false };
        let e = &mut w.editor;
        let f = self.hand.finger;
        let mut draw = false;
        // the margins push the sheet, the text itself is marked
        let inside = self.below.at.inset(-4.0);
        match f.phase {
            Phase::Down if f.at.1 < 170.0 && !(inside.x..inside.x + inside.w).contains(&f.at.0) => {
                self.push = Some((f.at.1, self.below.top));
            }
            Phase::Held | Phase::Up if self.push.is_some() => {
                let (from, top) = self.push.unwrap_or_default();
                let rows = libm::roundf((from - f.at.1) / self.below.step) as isize;
                let most = e.rows().saturating_sub(self.below.high() / 2);
                let to = top.saturating_add_signed(rows).min(most);
                draw |= core::mem::replace(&mut self.below.top, to) != to;
                if f.phase == Phase::Up {
                    self.push = None;
                }
            }
            _ if self.push.is_none() && f.from.1 < 172.0 => draw |= self.below.touch(e, &f, i.now),
            _ => {}
        }
        // the pad turns the sheet, faster the further it is pushed
        let push = if i.pad.1.abs() > 0.3 { i.pad.1 } else { 0.0 };
        self.rolled = if push == 0.0 { 0.0 } else { self.rolled - push * i.dt as f32 * 0.018 };
        let rows = self.rolled as isize;
        if rows != 0 {
            self.rolled -= rows as f32;
            let most = e.rows().saturating_sub(self.below.high() / 2);
            self.below.top = self.below.top.saturating_add_signed(rows).min(most);
            draw = true;
        }
        let k = self.hand.keys;
        let a = i.keys.has(Keys::A);
        if w.cross(&self.hand, a) {
            self.marked |= a;
            draw = true;
        } else if k.up.has(Keys::A) && !core::mem::take(&mut self.marked) {
            // A alone ticks the box of the line, or gives it one
            let e = &mut w.editor;
            let row = e.row_of(e.at());
            let head = e.head(row).0;
            let row = e.row_of(head);
            if e.ticked(row).is_some() {
                e.tick(row);
            } else {
                e.give_box();
            }
            draw = true;
        }
        draw
    }
    fn on_find(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(f) = &mut self.find else { return false };
        if self.hand.keys.down.has(Keys::B) || core::mem::take(&mut self.bar.back) {
            self.find = None;
            return true;
        }
        let seek = f.step(m, i, &self.hand, &mut self.noise, out);
        if let (Seek::On | Seek::Back, Some(w)) = (seek, &mut self.writer) {
            let what = f.editor.text().trim();
            if !(if seek == Seek::On { w.editor.find(what) } else { w.editor.find_back(what) }) {
                self.said = Some((Pair("없음", "Not found"), SAID));
            }
        }
        seek != Seek::Nothing
    }
}
impl Toy for Pad {
    fn group(&self) -> u16 {
        art::NOTE
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        self.today = m.model.status().date;
        self.right = m.model.words().tongue.from_right();
        self.plays = !m.model.now().title.is_empty();
        if !core::mem::replace(&mut self.known, true) {
            if let [paper, phone, ..] = *m.model.kept(page::NOTE) {
                self.paper = PAPERS.get(paper as usize).map_or(Paper::Lines, |p| p.0);
                self.phone = phone != 0;
            }
        }
        self.writer(m);
        let mut draw = core::mem::take(&mut self.fresh) | self.read(m, out);
        if core::mem::take(&mut self.look) {
            self.has_photo = true;
            self.lay_photo(out);
        }
        if let Some(path) = self.picture.take() {
            self.photo.show(Some(&path), LARGE, out);
            self.taking = Some(shrink(out, path));
        }
        if self.photo.step() {
            self.has_photo &= self.photo.get().is_some() || self.second.is_some();
            draw = true;
        }
        if let Some(answer) = self.taking.as_ref().and_then(Asked::take) {
            self.taking = None;
            match answer {
                Ok(data) => {
                    (self.second, self.has_photo) = (Some(data), true);
                    self.touched(m);
                }
                _ => {
                    self.photo.show(None, (0, 0), out);
                    self.said = Some((Pair("열 수 없는 사진", "Can't open this photo"), SAID));
                }
            }
            draw = true;
        }
        draw |= self.photo_wait.step(i.dt, self.taking.is_some() || self.photo.waits());
        if let Some((_, ms)) = &mut self.said {
            *ms = ms.saturating_sub(i.dt);
            if *ms == 0 {
                (self.said, draw) = (None, true);
            }
        }
        if let Some((mut sheet, acts, by)) = self.sheet.take() {
            let picked = sheet.step(m.dt, &self.hand);
            if picked == Picked::Gone {
                draw = true;
            } else {
                let mut open = true;
                if let Picked::One(n) = picked {
                    self.noise.make(m, i, out, Sound::Pencil);
                    if self.act(acts[n], m, out) {
                        // the lines say what is so now
                        self.menu(m, by);
                        if let Some((new, _, _)) = self.sheet.take() {
                            sheet.choices = new.choices;
                        }
                        sheet.stay();
                    } else {
                        open = self.after.is_none() && acts[n] != Act::Throw;
                    }
                }
                draw |= sheet.moves();
                if open {
                    self.sheet = Some((sheet, acts, by));
                }
            }
            draw |= self.bar.waits(m) | self.press.moves(m.dt) | self.writer(m).moves(m.dt);
        } else if self.after.is_some() {
            draw |= self.bar.waits(m);
        } else {
            draw |= self.bar.step(m, &self.hand, out);
            if !matches!(self.state, State::Here) {
                if self.bar.back || self.hand.keys.down.has(Keys::B) {
                    self.keep.leave();
                    self.after = Some(After::Close);
                }
            } else if self.find.is_some() {
                draw |= self.on_find(m, i, out);
            } else {
                draw |= self.on_desk(m, i, out);
            }
        }
        let changes = self.editor().map_or(0, |e| e.changes());
        if changes != self.changes {
            self.changes = changes;
            self.touched(m);
            draw = true;
        }
        draw |= self.save(i.dt, out);
        if self.after.is_some() && !self.keep.is_leaving() {
            // it could not be saved: it stays, so that one sees it, and goes the second time
            self.after = None;
        }
        if self.after == Some(After::Fresh) && self.keep.is_gone() {
            self.clear();
            draw = true;
        }
        draw |= kit::toward(&mut self.came, self.down as u8 as f32, m.dt, DOWN);
        draw |= kit::toward(&mut self.slid, self.has_photo as u8 as f32, m.dt, DOWN);
        draw |= kit::toward(&mut self.leaf.0, 1.0, m.dt, TURN);
        let blink = (i.now / 500) as u32;
        draw | (self.sheet.is_none() && core::mem::replace(&mut self.blink, blink) != blink)
    }
    fn rest(&self) -> u32 {
        if matches!(self.state, State::Reading(..)) || self.taking.is_some() || self.photo.waits() {
            16
        } else {
            self.bar.rest().min(250)
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.above(&mut Pen::new(m, l, t));
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.beneath(&mut Pen::new(m, l, t));
    }
    fn back(&self) -> bool {
        self.after == Some(After::Close) && self.keep.is_gone()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.photo.leave();
        if let State::Reading(_, Some(a)) = &self.state {
            a.stop();
        }
        if let Some(a) = self.taking.take() {
            a.stop();
        }
        // a list that was corrected is to be seen as it is now
        if let Keep::Card(k) = &self.keep {
            if k.has_written() && files::ext(&k.path).eq_ignore_ascii_case("m3u8") {
                out.push(Intent::Look);
            }
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.photo.uploads(out);
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        match &mut self.keep {
            Keep::Drawer(k) => k.now(),
            Keep::Card(k) => k.now(),
        }
        self.save(0, out);
    }
    fn unsaved(&self) -> bool {
        self.keep.unsaved()
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        self.fresh = true;
        match g {
            Given::File(path) if core::mem::take(&mut self.asks) => self.picture = Some(path),
            _ if core::mem::take(&mut self.asks) => {}
            Given::File(path) => self.state = State::Reading(path, None),
            Given::Text(text) => {
                self.writer.get_or_insert_with(|| Writer::new(0, kit::LIMIT)).editor.insert(&text);
            }
            _ => {}
        }
    }
    fn bookmark(&mut self) -> Option<Box<dyn Toy>> {
        self.next_opening().map(|p| Box::new(p) as Box<dyn Toy>)
    }
    fn answer(&mut self) -> Given {
        match &self.keep {
            Keep::Card(k) if self.wrote => Given::File(k.path.clone()),
            _ => Given::Nothing,
        }
    }
}
