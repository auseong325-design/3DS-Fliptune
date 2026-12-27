// SPDX-License-Identifier: GPL-3.0-only
//! What the pages give away, beside the jobs they write themselves (`ft_view::work`): one question to the card, a whole file, a
//! thing of the drawer that is saved by itself, small pictures of notes.
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};

use ft_base::{room, sync::Try, Date, Error, Files, Res, Source};
use ft_draw::{Fill, Sprite, Tex, Upload};
use ft_drawer::{
    page::{self, Page},
    store::{self, Kind, Note},
};
use ft_image::{Fit, Loader, Picture};
use ft_text::charset;
use ft_view::work::Reply;
pub use ft_view::work::{Asked, Bench, Go, Job, Watch, Work};
use ft_view::Intent;

/// Milliseconds until a job that found the card busy asks again
pub(crate) const BUSY: u32 = 100;
/// Bytes read in one step
const PIECE: usize = 32 << 10;

struct Once<T, F> {
    ask: Option<F>,
    answer: Arc<Try<Reply<T>>>,
}
impl<T: Send, F: FnOnce(&dyn Files, &Bench) -> T + Send> Job for Once<T, F> {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        if let Some(ask) = self.ask.take() {
            let answer = ask(card, b);
            hand_in(&self.answer, answer);
        }
        Go::Over
    }
}
struct Change<T, F> {
    ask: F,
    answer: Arc<Try<Reply<Res<T>>>>,
}
impl<T: Send, F: FnMut(&dyn Files, &Bench) -> Res<T> + Send> Job for Change<T, F> {
    fn step(&mut self, b: &Bench) -> Go {
        let Some(answer) = b.guarded(|card| (self.ask)(card, b)) else {
            return if b.hurry { Go::Over } else { Go::Wait(BUSY) };
        };
        hand_in(&self.answer, answer);
        Go::Over
    }
}
/// One change of the drawer that must not be lost: as long as it fails it is tried again, also when the page is gone. Every try
/// is answered, and it is over when it is done, or stopped, or when the app has ended.
pub fn insist<T: Send + 'static>(
    out: &mut Vec<Intent>,
    ask: impl FnMut(&dyn Files) -> Res<T> + Send + 'static,
) -> Asked<Res<T>> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let work = Work::new(Insist { ask, answer: answer.clone() });
    Asked::send(work, out, answer)
}
struct Insist<T, F> {
    ask: F,
    answer: Arc<Try<Reply<Res<T>>>>,
}
impl<T: Send, F: FnMut(&dyn Files) -> Res<T> + Send> Job for Insist<T, F> {
    fn step(&mut self, b: &Bench) -> Go {
        let Some(answer) = b.guarded(&mut self.ask) else {
            return if b.hurry { Go::Over } else { Go::Wait(BUSY) };
        };
        let failed = answer.is_err();
        hand_in(&self.answer, answer);
        if failed && !b.hurry {
            Go::Wait(AGAIN)
        } else {
            Go::Over
        }
    }
}
/// The other side holds it for no longer than it takes to look.
fn hand_in<T>(to: &Try<Reply<T>>, answer: T) {
    loop {
        if let Some(mut a) = to.get() {
            *a = Reply::Here(answer);
            return;
        }
        core::hint::spin_loop();
    }
}
/// One question to the card that is answered with little reading (at most 64 KB)
pub fn read<T: Send + 'static>(
    out: &mut Vec<Intent>,
    ask: impl FnOnce(&dyn Files, &Bench) -> T + Send + 'static,
) -> Asked<T> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let work = Work::read(Once { ask: Some(ask), answer: answer.clone() });
    Asked::send(work, out, answer)
}
/// One change of the drawer. It is also done when the app ends, and asked for again if the music needed the card meanwhile.
pub fn write<T: Send + 'static>(
    out: &mut Vec<Intent>,
    ask: impl FnMut(&dyn Files, &Bench) -> Res<T> + Send + 'static,
) -> Asked<Res<T>> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let work = Work::new(Change { ask, answer: answer.clone() });
    Asked::send(work, out, answer)
}
/// A question with several steps, each of them short: `None` as long as there are more
pub fn steps<T: Send + 'static>(
    out: &mut Vec<Intent>,
    ask: impl FnMut(&dyn Files) -> Res<Option<T>> + Send + 'static,
) -> Asked<Res<T>> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let work = Work::read(Steps { ask, answer: answer.clone() });
    Asked::send(work, out, answer)
}
struct Steps<T, F> {
    ask: F,
    answer: Arc<Try<Reply<Res<T>>>>,
}
impl<T: Send, F: FnMut(&dyn Files) -> Res<Option<T>> + Send> Job for Steps<T, F> {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        if let Some(answer) = (self.ask)(card).transpose() {
            hand_in(&self.answer, answer);
            return Go::Over;
        }
        Go::On
    }
}

struct Load {
    path: String,
    limit: usize,
    from: Option<Box<dyn Source>>,
    data: Vec<u8>,
    at: usize,
    answer: Arc<Try<Reply<Res<Vec<u8>>>>>,
}
impl Load {
    fn piece(&mut self, card: &dyn Files) -> Res<bool> {
        let from = match &mut self.from {
            Some(f) => f,
            none => {
                let f = card.open(&self.path)?;
                let n = usize::try_from(f.len()).ok().filter(|&n| n <= self.limit).ok_or(Error::TooBig)?;
                self.data.try_reserve_exact(n).map_err(|_| Error::NoMemory)?;
                self.data.resize(n, 0);
                none.insert(f)
            }
        };
        let end = self.data.len().min(self.at + PIECE);
        from.read_full(self.at as u64, &mut self.data[self.at..end])?;
        self.at = end;
        Ok(end == self.data.len())
    }
}
impl Job for Load {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        let answer = match self.piece(card) {
            Ok(false) => return Go::On,
            Ok(true) => Ok(core::mem::take(&mut self.data)),
            Err(e) => Err(e),
        };
        self.from = None;
        hand_in(&self.answer, answer);
        Go::Over
    }
}
/// A whole file of at most `limit` bytes, 32 KB at each step
pub fn load(out: &mut Vec<Intent>, path: &str, limit: usize) -> Asked<Res<Vec<u8>>> {
    let answer = Arc::new(Try::new(Reply::Waiting));
    let load = Load { path: path.into(), limit, from: None, data: Vec::new(), at: 0, answer: answer.clone() };
    let work = Work::read(load);
    Asked::send(work, out, answer)
}

/// What a page wants to have written: a text, a picture. Kept until it is on the card.
pub trait Body: Send {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()>;
    /// For what takes long to be made: a slice of at most 40 ms, with one writing of at most 32 KB into a file of its own.
    fn slice(&mut self, _card: &dyn Files) -> Res<Made> {
        Ok(Made::Not)
    }
}
/// How far a body is with a file of its own
pub enum Made {
    /// There will be none: `write` gives everything.
    Not,
    /// Another slice
    On,
    /// All of it lies in this file.
    Here(String),
}
impl Body for Vec<u8> {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        put(self)
    }
}
impl Body for Page {
    fn write(&self, put: &mut dyn FnMut(&[u8]) -> Res<()>) -> Res<()> {
        Page::write(self, put)
    }
}
/// Everything of one saving
pub struct Content {
    pub note: Note,
    pub body: Box<dyn Body>,
    /// The words of a diary, the picture of a note, the sound of a flipbook. `None` leaves what is there.
    pub second: Option<Vec<u8>>,
}
/// Where a page puts what has to be written, and where it finds what became of it. The newest contents take the place of older
/// ones that are not written yet, and the name a thing got stays the same whatever happens to the card.
struct Slot {
    /// The contents and their number
    content: Option<(u32, Content)>,
    /// Where the thing lies since there is a name for it
    place: Option<Note>,
    /// It was thrown away: into the tin with it as soon as all of it is on the card. The note is that of a thing that lay there.
    tin: Option<Note>,
    done: Option<(u32, Option<Error>)>,
}
struct Saving {
    slot: Arc<Try<Slot>>,
    /// The thing is new: what kind of file it becomes
    ext: Option<&'static str>,
}
impl Saving {
    /// The page holds it for no longer than it takes to look.
    fn slot<R>(&self, f: impl FnOnce(&mut Slot) -> R) -> R {
        loop {
            if let Some(mut s) = self.slot.get() {
                return f(&mut s);
            }
            core::hint::spin_loop();
        }
    }
    fn save(&self, card: &dyn Files, today: Date, c: &Content, made: Option<&str>) -> Res<()> {
        let note = match (self.slot(|s| s.place.clone()), self.ext) {
            (Some(place), _) => lies(&c.note, &place),
            (None, Some(ext)) => {
                // A diary can be written for another day. Choose its free name only at the first write.
                let today = if c.note.kind == Kind::Diary && c.note.date.year != 0 { c.note.date } else { today };
                let place = store::create(card, today, ext)?;
                // Another note may take this name before a retry. Keep it only once committed.
                lies(&c.note, &place)
            }
            (None, None) => c.note.clone(),
        };
        let second = c.second.as_deref();
        let place = match made {
            Some(made) => store::save_made(card, &note, second, made)?,
            None => store::save(card, &note, second, |s| c.body.write(&mut |b| s.put(b)))?,
        };
        self.slot(|s| s.place = Some(place));
        Ok(())
    }
    /// The way into the tin. True when it is over.
    fn throw(&self, b: &Bench) -> bool {
        // still something to write, which the other job has in its hands
        let Some(note) = self.slot(|s| s.tin.clone().filter(|_| s.content.is_none())) else { return true };
        let note = self.slot(|s| s.place.clone()).map_or_else(|| note.clone(), |place| lies(&note, &place));
        let Some(gone) = b.guarded(|card| store::trash(card, &note, b.date)) else { return false };
        // it went away in some other way: that is what was wanted
        let failed = gone.err().filter(|e| *e != Error::Missing);
        self.slot(|s| {
            s.done = Some((u32::MAX, failed));
            if failed.is_none() {
                s.tin = None;
            }
        });
        failed.is_none()
    }
}
/// A note as it is now, at the place it has on the card
fn lies(new: &Note, place: &Note) -> Note {
    let (mut n, new) = (place.clone(), new.clone());
    (n.kind, n.pin, n.color, n.weather) = (new.kind, new.pin, new.color, new.weather);
    (n.at, n.song, n.from) = (new.at, new.song, new.from);
    n
}
impl Job for Saving {
    fn step(&mut self, b: &Bench) -> Go {
        let Some((n, mut content)) = self.slot(|s| s.content.take()) else {
            return match self.throw(b) {
                true => Go::Over,
                false if b.hurry => Go::Over,
                false => Go::Wait(AGAIN),
            };
        };
        let Some(slice) = b.guarded(|card| content.body.slice(card)) else {
            self.slot(|s| _ = s.content.get_or_insert((n, content)));
            return Go::Wait(BUSY);
        };
        let made = match slice {
            Ok(Made::On) => {
                // what is newer takes its place, and is made instead
                self.slot(|s| _ = s.content.get_or_insert((n, content)));
                return Go::On;
            }
            Ok(Made::Not) => Ok(None),
            Ok(Made::Here(path)) => Ok(Some(path)),
            Err(e) => Err(e),
        };
        let save = |made: Option<String>, card: &dyn Files| self.save(card, b.date, &content, made.as_deref());
        let Some(saved) = b.guarded(|card| made.and_then(|made| save(made, card))) else {
            self.slot(|s| _ = s.content.get_or_insert((n, content)));
            return Go::Wait(BUSY);
        };
        let failed = saved.err();
        self.slot(|s| {
            s.done = Some((n, failed));
            if failed.is_some() && s.content.is_none() {
                s.content = Some((n, content));
            }
        });
        // nothing is lost while the app runs: it is tried again, also when the page is gone
        match failed {
            Some(_) if !b.hurry => Go::Wait(AGAIN),
            Some(_) => Go::Over,
            None if self.slot(|s| s.tin.is_some()) => Go::On,
            None => Go::Over,
        }
    }
}
/// Milliseconds after the last touch until a thing is saved, and until a saving that failed is tried again
const CALM: u32 = 3000;
/// Whoever never rests has it saved at least as often as this.
const LONGEST: u32 = 30_000;
pub(crate) const AGAIN: u32 = 5000;
/// A page that is left waits this long to see whether its last saving works.
const FAREWELL: u32 = 1500;

/// Keeps one thing of the drawer saved: three seconds after the last touch, when the page is left, and when the console is closed.
/// Whoever only looked writes nothing, and a new thing gets its name with the first saving.
pub struct Keeper {
    pub note: Note,
    ext: Option<&'static str>,
    slot: Arc<Try<Slot>>,
    /// Something was changed since the contents were asked for; milliseconds since the last touch and since the first one
    dirty: bool,
    calm: u32,
    long: u32,
    /// Contents that could not be put into the slot yet, because the worker looked into it at this moment
    ready: Option<Content>,
    /// How often something was put into it, and whether the last one is on the card
    puts: u32,
    waits: bool,
    thrown: bool,
    failed: Option<Error>,
    leaving: Option<u32>,
}
impl Keeper {
    /// A new thing. `kind`: `Kind::Memo`, `Kind::Paint`…; `ext`: `txt`, `png`
    pub fn new(kind: Kind, ext: &'static str) -> Keeper {
        let mut note = blank(ext);
        note.kind = kind;
        Keeper { ext: Some(ext), ..Keeper::of(note) }
    }
    /// One that lies in the drawer
    pub fn of(note: Note) -> Keeper {
        Keeper {
            note,
            ext: None,
            slot: Arc::new(Try::new(Slot { content: None, place: None, tin: None, done: None })),
            dirty: false,
            calm: 0,
            long: 0,
            ready: None,
            puts: 0,
            waits: false,
            thrown: false,
            failed: None,
            leaving: None,
        }
    }
    /// Something was changed. Call it with every change; it costs nothing.
    pub fn touched(&mut self) {
        (self.dirty, self.calm) = (true, 0);
    }
    /// A new sheet is as blank again as it was: nothing of it has to go onto the card.
    pub fn blank(&mut self) {
        if self.is_new() && !self.waits {
            self.dirty = false;
        }
    }
    /// It has never been on the card.
    pub fn is_new(&self) -> bool {
        self.ext.is_some()
    }
    /// The last saving did not work: `저장하지 못함`
    pub fn failed(&self) -> Option<Error> {
        self.failed
    }
    /// The next `step` saves what is new without waiting for three calm seconds: for `Toy::hand_in`.
    pub fn now(&mut self) {
        self.calm = CALM;
    }
    /// Not everything is on the card: for `Toy::unsaved`.
    pub fn unsaved(&self) -> bool {
        self.dirty || self.waits
    }
    /// The page wants to go. It may when `step` has made `is_gone` true.
    pub fn leave(&mut self) {
        self.leaving.get_or_insert(0);
    }
    pub fn stay(&mut self) {
        self.leaving = None;
    }
    /// It is on its way out. A saving that fails for the first time keeps it here.
    pub fn is_leaving(&self) -> bool {
        self.leaving.is_some()
    }
    /// The next `step` asks for the contents.
    pub fn is_due(&self, ms: u32) -> bool {
        self.dirty
            && (self.calm.saturating_add(ms) >= CALM
                || self.long.saturating_add(ms) >= LONGEST
                || self.leaving.is_some())
    }
    /// Something was changed that no `step` has asked for yet.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
    /// Thrown away: into the tin with it when all of it is on the card, also when nobody asks for it any more. `is_dirty` must be
    /// false. The keeper stays `unsaved` until then.
    pub fn throw(&mut self, out: &mut Vec<Intent>) {
        let note = self.note.clone();
        let job = Saving { slot: self.slot.clone(), ext: self.ext };
        job.slot(|s| {
            s.tin = Some(note);
            // the worker had it in its hands when it was to be put in
            if let Some(c) = self.ready.take() {
                s.content = Some((self.puts, c));
            }
            s.done = None;
        });
        (self.waits, self.thrown) = (true, true);
        out.push(Intent::Work(Work::new(job)));
    }
    /// Everything is saved (or nobody can help it): the page may go. When a saving has failed it stays at first; when it is
    /// left once more it goes, and the saving is tried again as long as the app runs.
    pub fn is_gone(&self) -> bool {
        let known = self.failed.is_some() && !self.dirty && self.ready.is_none();
        self.leaving.is_some_and(|ms| !self.unsaved() || known || ms >= FAREWELL)
    }
    /// Every frame. `make`: the contents as they are now, asked for only when it is time. True when something of what is shown
    /// has changed (it failed, or works again).
    pub fn step(
        &mut self,
        ms: u32,
        out: &mut Vec<Intent>,
        make: impl FnOnce() -> (Box<dyn Body>, Option<Vec<u8>>),
    ) -> bool {
        let before = self.failed;
        self.calm = self.calm.saturating_add(ms);
        self.long = if self.dirty { self.long.saturating_add(ms) } else { 0 };
        if let Some(l) = &mut self.leaving {
            *l += ms;
        }
        if self.waits {
            self.look();
        }
        if self.is_due(0) {
            let (body, second) = make();
            self.hold(body, second);
        }
        self.give(out);
        before != self.failed
    }
    /// The page goes on to something else and nobody touches this one any more: its last contents, for `follow` to give away.
    pub fn hold(&mut self, body: Box<dyn Body>, second: Option<Vec<u8>>) {
        self.ready = Some(Content { note: self.note.clone(), body, second });
        (self.dirty, self.waits, self.puts) = (false, true, self.puts.wrapping_add(1));
    }
    /// Instead of `step` for one that the page has left behind: the saving comes to its end, and `unsaved` says when.
    pub fn follow(&mut self, out: &mut Vec<Intent>) -> bool {
        let before = self.failed;
        if self.waits {
            self.look();
        }
        self.give(out);
        before != self.failed
    }
    fn give(&mut self, out: &mut Vec<Intent>) {
        // A queued job may have gone away without ever picking up the last content.
        let alone = self.waits && Arc::strong_count(&self.slot) == 1;
        if self.ready.is_some() || alone {
            // the worker holds it for a few instructions at most
            if let Some(mut s) = (0..200).find_map(|_| self.slot.get()) {
                if let Some(c) = self.ready.take() {
                    s.content = Some((self.puts, c));
                } else if s.content.is_none() && s.tin.is_none() {
                    return;
                }
                out.push(Intent::Work(Work::new(Saving { slot: self.slot.clone(), ext: self.ext })));
            }
        }
    }
    fn look(&mut self) {
        let Some(mut s) = self.slot.get() else { return };
        let Some((n, failed)) = s.done.take() else { return };
        if let Some(place) = &s.place {
            self.note = lies(&self.note, place);
        }
        if failed.is_none() {
            self.ext = None;
            // the number of a throwing is the highest
            self.waits = if self.thrown { n != u32::MAX } else { n != self.puts };
        } else if self.failed.is_none() {
            // the first time it stays, so that one sees it
            self.leaving = None;
        }
        self.failed = failed;
    }
}
/// A note without a name. `store::create` gives it one.
fn blank(ext: &str) -> Note {
    Note::new(store::Place::Ctr, &alloc::format!("undated/new.{ext}")).expect("an extension of the drawer")
}

/// Size of a small picture, and of its place in the texture
pub const SMALL: (u16, u16) = (48, 36);
const CELL: (u16, u16) = (48, 40);
const SHEET: (u16, u16) = (512, 256);
const PLACES: usize = (SHEET.0 / CELL.0) as usize * (SHEET.1 / CELL.1) as usize;

struct Place {
    path: String,
    key: u32,
    /// The frame it was wanted in last
    seen: u32,
    state: State,
    /// It may look different now.
    old: bool,
    /// The card could not be read.
    failed: bool,
}
#[derive(PartialEq)]
enum State {
    Free,
    Waiting,
    Here,
    /// It has words instead of a picture: the first ones.
    Words(String),
    /// There is nothing to be seen of it.
    None,
}
/// What notes look like from afar: small pictures, up to 60 at once in one texture of its own, or the first words of a text.
/// The first one that is wanted comes first.
pub struct Small {
    tex: Tex,
    made: bool,
    gone: bool,
    frame: u32,
    /// Frames until what could not be read is tried again
    rest: u32,
    places: Vec<Place>,
    going: Vec<(usize, Asked<Res<Afar>>)>,
    fresh: Vec<(usize, Vec<u16>)>,
}
impl Small {
    /// `page`: the picture of the page it uses (`Tex::page`), 512x256
    pub fn new(page: u16) -> Small {
        Small::on(Tex::page(page))
    }
    pub fn on(tex: Tex) -> Small {
        let free = || Place { path: String::new(), key: 0, seen: 0, state: State::Free, old: false, failed: false };
        let places = core::iter::repeat_with(free).take(PLACES).collect();
        Small { tex, made: false, gone: false, frame: 1, rest: 0, places, going: Vec::new(), fresh: Vec::new() }
    }
    /// What is seen now, the most urgent first. In every step in which something can have changed.
    pub fn want<'a>(&mut self, notes: impl Iterator<Item = &'a Note>, out: &mut Vec<Intent>) {
        self.frame += 1;
        self.rest = self.rest.saturating_sub(1);
        if self.rest == 0 {
            self.places.iter_mut().for_each(|p| p.old |= core::mem::take(&mut p.failed));
        }
        let mut next = None;
        for n in notes.take(PLACES) {
            let i = self.find(n);
            if let Some(i) = i {
                self.places[i].seen = self.frame;
            }
            if i.is_none_or(|i| self.places[i].old && !self.going.iter().any(|g| g.0 == i)) {
                next = next.or(Some((n, i)));
            }
        }
        let Some((n, i)) = next.filter(|_| self.going.len() < AT_ONCE) else { return };
        let (kind, path) = (n.kind, n.path());
        // in place of the one that was not wanted for longest
        let refresh = i.is_some();
        let i = i.or_else(|| {
            let age = |&i: &usize| if self.places[i].state == State::Free { 0 } else { self.places[i].seen };
            // A slow reply still owns its cell even after the user has scrolled away.
            (0..PLACES)
                .filter(|i| !self.going.iter().any(|g| g.0 == *i))
                .min_by_key(age)
                .filter(|&i| self.places[i].seen != self.frame)
        });
        let Some(p) = i.and_then(|i| self.places.get_mut(i)) else { return };
        if refresh {
            // Keep the previous image only when the same note still owns the cell.
            p.old = false;
        } else {
            *p = Place {
                path: path.clone(),
                key: key(n),
                seen: self.frame,
                state: State::Waiting,
                old: false,
                failed: false,
            };
        }
        let answer = Arc::new(Try::new(Reply::Waiting));
        let work = Work::read(Glance { kind, path, loader: None, answer: answer.clone() });
        let asked = Asked::send(work, out, answer);
        self.going.extend(i.map(|i| (i, asked)));
    }
    /// True when one has arrived.
    pub fn step(&mut self) -> bool {
        let was = self.going.len();
        let (places, fresh, rest) = (&mut self.places, &mut self.fresh, &mut self.rest);
        self.going.retain(|(i, asked)| {
            let Some(r) = asked.take() else { return true };
            if let Err(Error::Io(_) | Error::NoMemory | Error::Stopped) = r {
                // the card may be there again later: until then the paper is empty, or as it was
                (places[*i].failed, *rest) = (true, RETRY);
                if places[*i].state != State::Waiting {
                    return false;
                }
            }
            places[*i].state = match r {
                Ok(Afar::Dots(mut dots)) if dots.len() == SMALL.0 as usize * SMALL.1 as usize => {
                    soften(&mut dots, SMALL.0 as usize);
                    fresh.push((*i, dots));
                    State::Here
                }
                Ok(Afar::Words(words)) => State::Words(words),
                _ => State::None,
            };
            false
        });
        self.going.len() < was
    }
    /// Asked for every thing in every picture, so nothing is spelled out unless the keys are the same.
    fn find(&self, n: &Note) -> Option<usize> {
        let key = key(n);
        self.places.iter().position(|p| p.key == key && p.state != State::Free && n.is_at(&p.path))
    }
    pub fn get(&self, n: &Note) -> Option<Sprite> {
        let i = self.find(n).filter(|&i| self.places[i].state == State::Here)?;
        let (x, y) = place(i);
        Some(Sprite { tex: self.tex, x, y, w: SMALL.0, h: SMALL.1, scale: 1 })
    }
    /// Some are on their way.
    pub fn busy(&self) -> bool {
        !self.going.is_empty()
    }
    /// It is known what it looks like, or that nothing is to be seen of it.
    pub fn knows(&self, n: &Note) -> bool {
        self.find(n).is_some_and(|i| self.places[i].state != State::Waiting)
    }
    /// How a text begins, at most `FIRST` bytes of it
    pub fn words(&self, n: &Note) -> Option<&str> {
        match &self.places[self.find(n)?].state {
            State::Words(w) => Some(w),
            _ => None,
        }
    }
    /// The note may have changed: it is looked at again, and seen as it was until then.
    pub fn again(&mut self, path: &str) {
        self.places.iter_mut().filter(|p| p.path == path).for_each(|p| p.old = true);
    }
    /// For `Toy::uploads`
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            out.push(Upload { tex: self.tex, what: Fill::Drop });
        }
        if self.fresh.is_empty() {
            return;
        }
        if !self.made {
            self.made = true;
            out.push(Upload { tex: self.tex, what: Fill::Make { w: SHEET.0, h: SHEET.1, clear: true, smooth: true } });
        }
        for (i, dots) in self.fresh.drain(..) {
            let (x, y) = place(i);
            let tiles = tiles(&dots, SMALL.0 as usize, CELL.0 as usize, CELL.1 as usize);
            out.push(Upload { tex: self.tex, what: Fill::Part { x, y, w: CELL.0, h: CELL.1, tiles } });
        }
    }
    /// For `Toy::leave`: gives the texture back with the next `uploads`.
    pub fn leave(&mut self) {
        self.going.drain(..).for_each(|(_, asked)| asked.stop());
        self.fresh.clear();
        self.places.iter_mut().for_each(|p| p.state = State::Free);
        self.gone = core::mem::take(&mut self.made);
    }
}
/// A number for where a note lies
fn key(n: &Note) -> u32 {
    n.file.bytes().fold(0x811C_9DC5 ^ n.place as u32, |k, b| (k ^ b as u32).wrapping_mul(0x0100_0193))
}
fn place(i: usize) -> (u16, u16) {
    let row = (SHEET.0 / CELL.0) as usize;
    ((i % row) as u16 * CELL.0, (i / row) as u16 * CELL.1)
}
/// Frames until the card is asked again, three seconds
const RETRY: u32 = 180;
/// So many are on their way together: the card is never without work, and what comes into sight does not wait for long.
const AT_ONCE: usize = 3;
/// So much of a text is read to show how it begins.
pub const FIRST: usize = 400;
/// Memory for decoding a picture
const ROOM: usize = 1200 << 10;

/// One step of a loader is a row or two, 0.2 to 0.4 ms on the old console.
fn some_steps(l: &mut Loader) -> Res<bool> {
    for _ in 0..6 {
        if l.step()? {
            return Ok(true);
        }
    }
    Ok(false)
}

enum Afar {
    Dots(Vec<u16>),
    Words(String),
}
struct Glance {
    kind: Kind,
    path: String,
    loader: Option<Loader>,
    answer: Arc<Try<Reply<Res<Afar>>>>,
}
impl Glance {
    fn step(&mut self, card: &dyn Files) -> Res<Option<Afar>> {
        if let Some(l) = &mut self.loader {
            if !some_steps(l)? {
                return Ok(None);
            }
        }
        if let Some(l) = self.loader.take() {
            let turn = l.turn();
            return Ok(Some(Afar::Dots(dots(&l.take()?.turned(turn)?))));
        }
        match self.kind {
            // a sticky note on which nothing was drawn is a text, too
            _ if self.kind == Kind::Memo || self.kind == Kind::Sticky && ft_base::files::ext(&self.path) != "png" => {
                return Ok(Some(Afar::Words(beginning(&mut *card.open(&self.path)?, FIRST)?)));
            }
            Kind::Paint | Kind::Diary | Kind::Sticky => match page::preview(&mut *card.open(&self.path)?) {
                Ok(dots) => return Ok(Some(Afar::Dots(dots))),
                Err(Error::Missing) => {}
                Err(e) => return Err(e),
            },
            Kind::Memo | Kind::Flip | Kind::Photo => {}
            Kind::Voice | Kind::File | Kind::Music => return Err(Error::Missing),
        }
        let fit = Fit { w: SMALL.0, h: SMALL.1, fill: true };
        self.loader = Some(Loader::open(card.open(&self.path)?, fit, ROOM)?);
        Ok(None)
    }
}
impl Job for Glance {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        let answer = match Glance::step(self, card) {
            Ok(None) => return Go::On,
            Ok(Some(a)) => Ok(a),
            Err(e) => Err(e),
        };
        self.loader = None;
        hand_in(&self.answer, answer);
        Go::Over
    }
}
/// The first `most` bytes of a text in whatever letters it was written
pub fn beginning(from: &mut dyn Source, most: usize) -> Res<String> {
    let mut b = room::zeros(from.len().min(most as u64) as usize)?;
    from.read_full(0, &mut b)?;
    // the last letter may have been cut
    let whole = core::str::from_utf8(&b)
        .map_or_else(|e| if e.error_len().is_none() { e.valid_up_to() } else { b.len() }, str::len);
    let b = &b[..whole];
    let text = charset::decode(b, charset::guess(b));
    Ok(text.trim_start_matches('\u{feff}').into())
}
/// A small picture that was decoded, in the middle of a place of `SMALL` points
fn dots(p: &Picture) -> Vec<u16> {
    let (w, h, wide, high) = (p.w as usize, p.h as usize, SMALL.0 as usize, SMALL.1 as usize);
    let (x0, y0) = (wide.saturating_sub(w) / 2, high.saturating_sub(h) / 2);
    let mut to = alloc::vec![0; wide * high];
    for y in 0..h.min(high) {
        let row = p.rgb.as_chunks::<3>().0.iter().skip(y * w).take(w.min(wide));
        for (d, c) in to[(y + y0) * wide + x0..].iter_mut().zip(row) {
            *d = 0x8000 | (c[2] as u16 >> 3) << 10 | (c[1] as u16 >> 3) << 5 | c[0] as u16 >> 3;
        }
    }
    to
}

/// The outermost dots cannot be seen, so that the edge is smooth however the picture lies.
fn soften(dots: &mut [u16], wide: usize) {
    let last = dots.len().saturating_sub(wide);
    for (i, d) in dots.iter_mut().enumerate() {
        if i < wide || i >= last || i % wide == 0 || i % wide == wide - 1 {
            *d &= 0x7FFF;
        }
    }
}

/// One picture as large as the screen can show it, in a texture of its own
pub struct Large {
    tex: Tex,
    size: (u16, u16),
    made: bool,
    gone: bool,
    here: bool,
    going: Option<Asked<Res<Laid>>>,
    fresh: Option<Laid>,
}
/// A picture in tiles, as wide and as high as it is, and with what fills it up to whole tiles
struct Laid {
    size: (u16, u16),
    tiles: Vec<u8>,
}
impl Large {
    /// At most 512x256 points of it are used.
    pub fn on(tex: Tex) -> Large {
        Large { tex, size: (0, 0), made: false, gone: false, here: false, going: None, fresh: None }
    }
    /// Shows this one next, or none. It fits into `within`.
    pub fn show(&mut self, path: Option<&str>, within: (u16, u16), out: &mut Vec<Intent>) {
        if let Some(asked) = self.going.take() {
            asked.stop();
        }
        (self.here, self.fresh) = (false, None);
        if let Some(path) = path {
            self.again(path, within, out);
        }
    }
    /// It may have changed: it is looked at again, and seen as it was until then.
    pub fn again(&mut self, path: &str, within: (u16, u16), out: &mut Vec<Intent>) {
        let answer = Arc::new(Try::new(Reply::Waiting));
        let fit = Fit { w: within.0.min(512), h: within.1.min(256), fill: false };
        let work =
            Work::read(Decode { path: path.into(), fit, on_its_side: false, loader: None, answer: answer.clone() });
        self.going = Some(Asked::send(work, out, answer));
    }
    /// True when it has come, or will not come.
    pub fn step(&mut self) -> bool {
        let Some(answer) = self.going.as_ref().and_then(|a| a.take()) else { return false };
        self.going = None;
        if self.here && matches!(answer, Err(Error::Io(_) | Error::NoMemory | Error::Stopped)) {
            return true;
        }
        self.fresh = answer.ok();
        self.here = self.fresh.is_some();
        self.size = self.fresh.as_ref().map_or((0, 0), |f| f.size);
        true
    }
    pub fn waits(&self) -> bool {
        self.going.is_some()
    }
    pub fn get(&self) -> Option<Sprite> {
        self.here.then_some(Sprite { tex: self.tex, x: 0, y: 0, w: self.size.0, h: self.size.1, scale: 1 })
    }
    /// For `Toy::uploads`
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            out.push(Upload { tex: self.tex, what: Fill::Drop });
        }
        let Some(Laid { size, tiles }) = self.fresh.take() else { return };
        if !core::mem::replace(&mut self.made, true) {
            out.push(Upload { tex: self.tex, what: Fill::Make { w: 512, h: 256, clear: false, smooth: true } });
        }
        let what = Fill::Part { x: 0, y: 0, w: size.0.next_multiple_of(8), h: size.1.next_multiple_of(8), tiles };
        out.push(Upload { tex: self.tex, what });
    }
    /// For `Toy::leave`: gives the texture back with the next `uploads`.
    pub fn leave(&mut self) {
        if let Some(asked) = self.going.take() {
            asked.stop();
        }
        (self.here, self.fresh) = (false, None);
        self.gone = core::mem::take(&mut self.made);
    }
}
struct Decode {
    path: String,
    fit: Fit,
    /// It was read once and has to be read again, smaller.
    on_its_side: bool,
    loader: Option<Loader>,
    answer: Arc<Try<Reply<Res<Laid>>>>,
}
impl Decode {
    fn step(&mut self, card: &dyn Files) -> Res<Option<Laid>> {
        let Some(l) = &mut self.loader else {
            self.loader = Some(Loader::open(card.open(&self.path)?, self.fit, ROOM)?);
            return Ok(None);
        };
        if !some_steps(l)? {
            return Ok(None);
        }
        let Some(l) = self.loader.take() else { return Ok(None) };
        let turn = l.turn();
        let p = l.take()?.turned(turn)?;
        if turn > 4 && !core::mem::replace(&mut self.on_its_side, true) && p.h > self.fit.h {
            // the camera was held upright: the picture has to fit when it stands
            core::mem::swap(&mut self.fit.w, &mut self.fit.h);
            return Ok(None);
        }
        let (w, h) = (p.w as usize, p.h as usize);
        let (wide, high) = (w.next_multiple_of(8), h.next_multiple_of(8));
        let mut tiles = room::zeros(wide * high * 2)?;
        for y in 0..high {
            for x in 0..wide {
                // the rim goes on outside, so that nothing dark comes in when it is drawn at another size
                let c = (y.min(h - 1) * w + x.min(w - 1)) * 3;
                let [r, g, b] = [0, 1, 2].map(|i| p.rgb.get(c + i).copied().unwrap_or(0) as u16);
                let v = (r >> 3) << 11 | (g >> 2) << 5 | b >> 3;
                let at = ((y / 8 * (wide / 8) + x / 8) * 64 + within(x % 8, y % 8)) * 2;
                tiles[at..at + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        Ok(Some(Laid { size: (p.w, p.h), tiles }))
    }
}
impl Job for Decode {
    fn step(&mut self, b: &Bench) -> Go {
        if b.hurry {
            return Go::Over;
        }
        let Some(card) = b.reading() else { return Go::Wait(BUSY) };
        let answer = match Decode::step(self, card) {
            Ok(None) => return Go::On,
            Ok(Some(a)) => Ok(a),
            Err(e) => Err(e),
        };
        self.loader = None;
        hand_in(&self.answer, answer);
        Go::Over
    }
}
/// The number of a point in its tile
fn within(x: usize, y: usize) -> usize {
    let spread = |v: usize| v & 1 | (v & 2) << 1 | (v & 4) << 2;
    spread(x) | spread(y) << 1
}
/// Points of the drawer (blue 5, green 5, red 5, the top bit covers), `wide` in a row, as tiles for a `clear` picture of `w` by
/// `h` points. What lies outside of them is clear.
pub fn tiles(dots: &[u16], wide: usize, w: usize, h: usize) -> Vec<u8> {
    ft_draw::tiles(dots, wide, w, h, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use core::sync::atomic::Ordering::Relaxed;
    use ft_base::{files::Moody, Mem, Mortal};

    const TODAY: Date = Date { year: 2026, month: 12, day: 25, hour: 14, min: 5, sec: 0 };
    /// A page with a text, and the worker
    struct Table {
        keep: Keeper,
        text: String,
        works: Vec<(Work, u32)>,
        now: u32,
        may: bool,
    }
    impl Table {
        fn new() -> Table {
            let keep = Keeper::new(Kind::Memo, "txt");
            Table { keep, text: String::new(), works: Vec::new(), now: 0, may: true }
        }
        fn type_(&mut self, s: &str) {
            self.text.push_str(s);
            self.keep.touched();
        }
        fn page(&mut self, ms: u32) {
            let mut out = Vec::new();
            let text = &self.text;
            self.keep.step(ms, &mut out, || (Box::new(text.clone().into_bytes()), None));
            for i in out {
                let Intent::Work(w) = i else { panic!() };
                self.works.push((w, 0));
            }
        }
        fn worker(&mut self, card: &dyn Files, hurry: bool) {
            for _ in 0..self.works.len() {
                let (w, at) = self.works.remove(0);
                if at > self.now && !hurry {
                    self.works.push((w, at));
                    continue;
                }
                match w.step(&Bench::new(card, (true, self.may || hurry), TODAY, self.now, hurry)) {
                    Go::On => self.works.push((w, 0)),
                    Go::Wait(ms) if !hurry => self.works.push((w, self.now + ms)),
                    _ => {}
                }
            }
        }
        fn run(&mut self, card: &dyn Files, ms: u32) {
            for _ in 0..ms / 50 {
                self.now += 50;
                self.page(50);
                self.worker(card, false);
            }
        }
    }
    #[test]
    fn a_lost_job_leaves_one_copy_of_the_page_for_the_next_turn() {
        let (mut t, card) = (Table::new(), Mem::new());
        t.type_("still here");
        t.page(CALM);
        assert_eq!(t.works.len(), 1);
        t.works.clear();
        t.page(1);
        t.page(1);
        assert_eq!(t.works.len(), 1);
        t.run(&card, 500);
        assert!(!t.keep.unsaved());
        let found = notes(&card);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, "still here");
    }
    fn notes(card: &dyn Files) -> Vec<(String, String)> {
        let all = store::list(card, "2026-12").unwrap_or_default();
        let text = |n: &Note| String::from_utf8(card.read(&n.path(), 1 << 20).unwrap()).unwrap();
        all.iter().map(|n| (n.file.clone(), text(n))).collect()
    }
    // One grant per mutation. Refuse any one card call or let the reserve run out
    // after any mutation, then run the mender and the same job again.
    #[test]
    fn a_copy_commits_once() {
        use core::sync::atomic::AtomicUsize;
        for kind in 0..3 {
            for refuse in [false, true] {
                for at in 0..200 {
                    let m = Mem::new();
                    let old = Note::new(store::Place::Dsi, "2026-12/1225-1405.txt").unwrap();
                    m.put(&old.path(), *b"original");
                    m.put("/Drawer/2026-12/1225-1405-p.jpg", [7; 16_400]);
                    let mut out = Vec::new();
                    let make = |card: &dyn Files| {
                        let note = store::create(card, TODAY, "jpg")?;
                        store::save(card, &note, None, |s| s.put(b"photo"))
                    };
                    match kind {
                        0 => drop(write(&mut out, move |card, _| make(card))),
                        1 => drop(insist(&mut out, make)),
                        _ => {
                            let mut k = Keeper::of(old.clone());
                            k.hold(Box::new(b"copy".to_vec()), None);
                            k.follow(&mut out);
                        }
                    }
                    let Some(Intent::Work(job)) = out.pop() else { panic!() };
                    let grants = AtomicUsize::new(0);
                    let calls = AtomicUsize::new(0);
                    let writes = AtomicUsize::new(0);
                    let still = || grants.fetch_add(1, Relaxed) < at || refuse;
                    let fails = |call: &str, _: &str| {
                        if ["make_dir", "write", "write_at", "rename", "remove"].contains(&call) {
                            let i = writes.fetch_add(1, Relaxed);
                            assert!(refuse || i < at, "{kind} {at} {call} without a grant");
                        }
                        calls.fetch_add(1, Relaxed) == at && refuse
                    };
                    let card = Moody { card: &m, fails };
                    let go = job.step(&Bench::new(&card, (true, true), TODAY, 0, false).watched(&still));
                    store::settle(&m).unwrap();
                    if go != Go::Over {
                        assert_eq!(job.step(&Bench::new(&m, (true, true), TODAY, AGAIN, false)), Go::Over);
                    }
                    let all = store::list(&m, "2026-12").unwrap();
                    let copies: Vec<_> = all.iter().filter(|n| n.place == store::Place::Ctr).collect();
                    assert!(copies.len() == 1 || kind == 0 && refuse && copies.is_empty(), "{kind} {at} {refuse}");
                    if kind == 2 {
                        assert_eq!(m.read(&copies[0].path(), 8).unwrap(), b"copy");
                        assert_eq!(m.size("/3ds/Fliptune/Drawer/2026-12/1225-1405-p.jpg"), Ok(16400));
                    }
                    assert_eq!(m.read(&old.path(), 8).unwrap(), b"original");
                    if (if refuse { calls.load(Relaxed) } else { grants.load(Relaxed) }) <= at {
                        assert!(at > 10 && at < 199);
                        break;
                    }
                    assert!(at < 199);
                }
            }
        }
    }
    #[test]
    fn an_unpublished_name_does_not_belong_to_a_delayed_note() {
        let (card, mut a, mut b) = (Mem::new(), Table::new(), Table::new());
        a.type_("first");
        a.run(&Moody { card: &card, fails: |c: &str, _: &str| c == "write" }, 3200);
        b.type_("second");
        b.run(&card, 3200);
        a.run(&card, 6000);
        assert_eq!(notes(&card).len(), 2);
    }
    #[test]
    fn diary_uses_the_day_on_the_sheet() {
        let (card, mut t) = (Mem::new(), Table::new());
        t.keep = Keeper::new(Kind::Diary, "png");
        t.keep.note.date = Date { month: 11, day: 30, ..TODAY };
        t.type_("a");
        t.run(&card, 3200);
        assert_eq!(t.keep.note.file, "2026-11/1130-1405.png");
    }
    #[test]
    fn three_calm_seconds() {
        let (card, mut t) = (Mem::new(), Table::new());
        t.run(&card, 10_000);
        assert!(notes(&card).is_empty(), "whoever only looks writes nothing");
        t.type_("a");
        t.run(&card, 2_000);
        t.type_("b");
        t.run(&card, 2_900);
        assert!(notes(&card).is_empty() && t.keep.unsaved());
        t.run(&card, 200);
        assert_eq!(notes(&card), [("2026-12/1225-1405.txt".into(), "ab".into())]);
        assert!(!t.keep.unsaved() && !t.keep.is_new());
        // the same thing again, not another one
        t.type_("c");
        t.keep.leave();
        assert!(!t.keep.is_gone());
        t.run(&card, 100);
        assert_eq!(notes(&card), [("2026-12/1225-1405.txt".into(), "abc".into())]);
        assert!(t.keep.is_gone());
    }
    /// Somebody writes for minutes without a rest.
    #[test]
    fn no_calm_at_all() {
        let (card, mut t) = (Mem::new(), Table::new());
        for i in 0..700 {
            t.type_("a");
            t.run(&card, 100);
            let there = notes(&card).first().map_or(0, |n| n.1.len());
            assert!(i + 1 - there <= 302, "{i}: {there}");
        }
    }
    #[test]
    fn the_newest_wins() {
        // the card belongs to the music for a long time, then the app ends
        let (card, mut t) = (Mem::new(), Table::new());
        t.may = false;
        for c in ["a", "b", "c"] {
            t.type_(c);
            t.run(&card, 4_000);
        }
        t.type_("d");
        t.keep.now();
        t.page(0);
        t.worker(&card, true);
        assert_eq!(notes(&card), [("2026-12/1225-1405.txt".into(), "abcd".into())]);
        assert!(t.works.is_empty());
    }
    /// The power goes at every single byte. What was on the card stays, and with a new card everything goes on.
    #[test]
    fn cuts() {
        for cut in 0.. {
            let (card, mut t) = (Mem::new(), Table::new());
            t.type_("first");
            t.run(&card, 4_000);
            let card = Mortal::new(card, cut);
            let mut t = Table { keep: Keeper::of(t.keep.note), ..Table::new() };
            t.type_("second");
            t.run(&card, 4_000);
            let dead = card.dead();
            assert_eq!(t.keep.failed().is_some(), dead && t.keep.unsaved(), "{cut}");
            let card = card.card;
            _ = store::create(&card, TODAY, "txt"); // finishes or takes back what was begun
            let there = notes(&card);
            assert!(there.len() == 1 && ["first", "second"].contains(&there[0].1.as_str()), "{cut}: {there:?}");
            t.type_("!");
            t.run(&card, 6_000);
            assert_eq!(notes(&card), [("2026-12/1225-1405.txt".into(), "second!".into())], "{cut}");
            assert_eq!((t.keep.failed(), t.keep.unsaved()), (None, false));
            if !dead {
                break;
            }
        }
    }
    /// A new thing that meets a broken card does not become two.
    #[test]
    fn a_new_one_is_one() {
        for cut in 0.. {
            let card = Mortal::new(Mem::new(), cut);
            let mut t = Table::new();
            t.type_("only");
            t.run(&card, 4_000);
            let dead = card.dead();
            t.run(&card.card, 6_000);
            assert_eq!(notes(&card.card), [("2026-12/1225-1405.txt".into(), "only".into())], "{cut}");
            if !dead {
                break;
            }
        }
    }
    /// The listener goes to another song before any of the writes: it is saved later, and nobody hears of a failure.
    #[test]
    fn the_music_needs_the_card_in_the_middle() {
        for after in 0.. {
            let (card, mut t) = (Mem::new(), Table::new());
            t.type_("only");
            t.run(&card, 2_900);
            t.now += 100;
            t.page(100);
            let left = core::sync::atomic::AtomicI32::new(after);
            let still = || left.fetch_sub(1, Relaxed) > 0;
            let (w, _) = t.works[0].clone();
            let went = w.step(&Bench::new(&card, (true, true), TODAY, t.now, false).watched(&still));
            if went == Go::Over {
                assert!(after > 3, "{after}");
                break;
            }
            assert_eq!(went, Go::Wait(BUSY));
            t.run(&card, 200);
            assert_eq!((t.keep.failed(), t.keep.unsaved()), (None, false), "{after}");
            assert_eq!(notes(&card), [("2026-12/1225-1405.txt".into(), "only".into())], "{after}");
        }
    }
    /// The same while something is thrown away, taken back or erased: it happens once and as a whole.
    #[test]
    fn the_music_needs_the_card_while_something_goes() {
        for what in 0..3 {
            for after in 0.. {
                let card = Mem::new();
                let mut n = store::create(&card, TODAY, "txt").unwrap();
                n = store::save(&card, &n, None, |s| s.put(b"only")).unwrap();
                if what > 0 {
                    n = store::trash(&card, &n, TODAY).unwrap();
                }
                let mut out = Vec::new();
                let asked = write(&mut out, move |card, b| match what {
                    0 => store::trash(card, &n, b.date).map(|_| ()),
                    1 => store::restore(card, &n).map(|_| ()),
                    _ => store::erase(card, &n),
                });
                let left = core::sync::atomic::AtomicI32::new(after);
                let still = || left.fetch_sub(1, Relaxed) > 0;
                let Some(Intent::Work(w)) = out.pop() else { panic!() };
                let first = w.step(&Bench::new(&card, (true, true), TODAY, 0, false).watched(&still));
                if first != Go::Over {
                    assert!(first == Go::Wait(BUSY) && asked.take().is_none(), "{what} {after}");
                    assert_eq!(w.step(&Bench::new(&card, (true, true), TODAY, 100, false)), Go::Over);
                }
                assert_eq!(asked.take(), Some(Ok(())), "{what} {after}");
                let (there, tin) = (notes(&card), store::list(&card, "Trash").unwrap().len());
                assert_eq!((there.len(), tin), [(0, 1), (1, 0), (0, 0)][what], "{after}");
                if first == Go::Over {
                    assert!(after > 3, "{what} {after}");
                    break;
                }
            }
        }
    }
    #[test]
    fn a_failure_is_seen_once() {
        let (card, mut t) = (Mortal::new(Mem::new(), 0), Table::new());
        t.type_("a");
        t.keep.leave();
        t.run(&card, 1_000);
        assert!(t.keep.failed().is_some() && !t.keep.is_gone(), "it stays and shows it");
        t.keep.leave();
        assert!(t.keep.is_gone(), "nobody is held");
        // the page is gone, the saving is not
        drop(core::mem::replace(&mut t.keep, Keeper::new(Kind::Memo, "txt")));
        t.run(&card.card, 6_000);
        assert_eq!(notes(&card.card).len(), 1);
    }
    #[test]
    fn reading() {
        let card = Mem::new();
        let data: Vec<u8> = (0..100_000u32).map(|i| i as u8).collect();
        card.put("/a", data.clone());
        let bench = |may, hurry| Bench::new(&card, (may, true), TODAY, 0, hurry);
        let mut out = Vec::new();
        let a = load(&mut out, "/a", 1 << 20);
        let Some(Intent::Work(w)) = out.pop() else { panic!() };
        assert_eq!(w.step(&bench(false, false)), Go::Wait(BUSY));
        let steps = (0..9).take_while(|_| w.step(&bench(true, false)) == Go::On).count();
        assert!((3..5).contains(&steps) && a.take().unwrap().unwrap() == data && a.take().is_none());
        for (path, limit, e) in [("/a", 99_999, Error::TooBig), ("/b", 9, Error::Missing)] {
            let a = load(&mut out, path, limit);
            let Some(Intent::Work(w)) = out.pop() else { panic!() };
            assert_eq!((w.step(&bench(true, false)), a.take()), (Go::Over, Some(Err(e))));
        }
        // the app ends: reading is not worth it, writing is
        let a = load(&mut out, "/a", 1 << 20);
        let b = write(&mut out, |card, _| card.write("/c", b"c"));
        for i in out.drain(..) {
            let Intent::Work(w) = i else { panic!() };
            assert_eq!(w.step(&bench(true, true)), Go::Over);
        }
        assert_eq!((a.take(), b.take(), card.size("/c")), (Some(Err(Error::Stopped)), Some(Ok(())), Ok(1)));
    }
    #[test]
    fn small_pictures_take_turns() {
        let card = Mem::new();
        let paint = Page {
            w: 64,
            h: 48,
            flat: vec![0x801F; 64 * 48],
            layers: Vec::new(),
            thumb: Vec::new(),
            active: 0,
            paper: 0,
            mark: 0,
            trail: Vec::new(),
        };
        let mut file = Vec::new();
        let mut put = |b: &[u8]| {
            file.extend_from_slice(b);
            Ok(())
        };
        Body::write(&paint, &mut put).unwrap();
        let notes: Vec<Note> = (0..80)
            .map(|i| {
                let n = Note::new(store::Place::Ctr, &alloc::format!("2026-12/1225-{:02}{:02}.png", i / 60, i % 60))
                    .unwrap();
                card.put(&n.path(), file.clone());
                n
            })
            .collect();
        let (mut s, mut out, mut ups) = (Small::new(0), Vec::new(), Vec::new());
        let mut see = |s: &mut Small, some: &[Note]| {
            for _ in 0..100 {
                s.want(some.iter(), &mut out);
                for i in out.drain(..) {
                    let Intent::Work(w) = i else { panic!() };
                    w.step(&Bench::new(&card, (true, true), TODAY, 0, false));
                }
                s.step();
            }
            some.iter().filter(|n| s.get(n).is_some()).count()
        };
        assert_eq!(see(&mut s, &notes[..12]), 12);
        assert_eq!(see(&mut s, &notes[20..80]), PLACES.min(60), "as many as there are places");
        assert_eq!(see(&mut s, &notes[..12]), 12);
        s.uploads(&mut ups);
        assert!(matches!(ups[0].what, Fill::Make { .. }) && ups.len() > 60);
        s.leave();
        ups.clear();
        s.uploads(&mut ups);
        assert!(matches!(ups[..], [Upload { what: Fill::Drop, .. }]));
        assert!(s.get(&notes[0]).is_none());
    }
    /// The card was out for a moment: the small pictures come later, and those that were seen stay.
    #[test]
    fn small_ones_come_later() {
        use core::sync::atomic::{AtomicBool, Ordering::Relaxed};
        let card = crate::drawer::tests::Card(Mem::new(), AtomicBool::new(true));
        let n = Note::new(store::Place::Ctr, "2026-12/1225-2000.txt").unwrap();
        card.0.put(&n.path(), "words");
        let (mut s, mut out) = (Small::new(0), Vec::new());
        let mut see = |s: &mut Small, frames: u32| {
            for _ in 0..frames {
                s.want([&n].into_iter(), &mut out);
                for i in out.drain(..) {
                    let Intent::Work(w) = i else { panic!() };
                    w.step(&Bench::new(&card, (true, true), TODAY, 0, false));
                }
                s.step();
            }
            s.words(&n).is_some()
        };
        assert!(!see(&mut s, 10));
        card.1.store(false, Relaxed);
        assert!(see(&mut s, RETRY + 5));
        card.1.store(true, Relaxed);
        s.again(&n.path());
        assert!(see(&mut s, 2 * RETRY));
    }
}

#[cfg(test)]
mod answers;
