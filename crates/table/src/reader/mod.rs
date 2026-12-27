// SPDX-License-Identifier: GPL-3.0-only
//! Books: a crate with all that lie on the card, back beside back, and the open one, a sheet of paper as high as both screens
mod draw;
mod find;
mod held;
mod lay;
mod noise;
mod notes;
mod open;
mod pics;
mod print;
mod save;
mod shelf;
#[cfg(test)]
mod tests;
pub mod tools;

use crate::{
    art,
    kit::{self, Bar, Choice, Hand, Keys, Pen, Picked, Sheet, Side, Stock},
    page, texts,
    work::{Bench, Go, Job, Work},
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use draw::Look;
use ft_books::{Format, State};
use ft_draw::{List, Rect, Rgba, Type, Upload};
use ft_text::charset::Charset;
use ft_view::{
    input::Phase,
    model::Setting,
    scene::Moment,
    toy::{Given, Toy, Want},
    words::{Pair, Words},
    Input, Intent,
};
use held::{Held, Hold, TIMES};
use noise::{Noise, Sound};
use notes::Notes;
use open::Wanted;
use pics::Pics;
use print::Links;
use save::Saving;
use shelf::Shelf;
use tools::{Contents, Find, Seek, Wish};

pub fn new() -> Box<dyn Toy> {
    Box::new(Reader::default())
}
/// The stationery, and the paper of the sticky notes
pub const ALSO: &[u16] = &[art::TABLE, ft_view::art::CASSETTE, art::STICKY];
/// Seconds until the page has come up from the desk
const UP: f32 = 0.34;
/// How many books it remembers the reading of, for the crate
const READ: usize = 64;
/// Where one is goes to the card with a page that is turned so many milliseconds after the last time.
const LATE: u64 = 60_000;

#[derive(Default)]
enum Tool {
    #[default]
    None,
    Contents(Contents),
    Find(Box<Find>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Mark,
    Contents,
    Find,
    Letters,
    Face,
    Zoom,
    Paper,
    Hold,
    Auto,
    Note,
    Charset,
    Raw,
    Edit,
    Back,
}
/// A job that is over after so many milliseconds: then this page is asked again, however still everything was.
struct Alarm(Option<u32>);
impl Job for Alarm {
    fn step(&mut self, b: &Bench) -> Go {
        match self.0.take() {
            Some(ms) if !b.hurry => Go::Wait(ms),
            _ => Go::Over,
        }
    }
}
#[derive(Default)]
struct Reader {
    hand: Hand,
    bar: Bar,
    noise: Noise,
    desk: kit::Noise,
    shelf: Option<Shelf>,
    open: Option<Held>,
    saving: Saving,
    pics: Pics,
    notes: Notes,
    /// The book is open, not only looked into.
    on: bool,
    up: f32,
    tool: Tool,
    sheet: Option<(Sheet, Vec<Act>)>,
    links: Links,
    /// A picture is enlarged: how far, which one of the page, and where its corner lies
    zoom: (bool, f32),
    which: usize,
    at: (f32, f32),
    /// Where its corner is on the way to
    glide: Option<(f32, f32)>,
    from: (f32, f32),
    circle: f32,
    /// Since when nobody has touched anything, for pages that turn by themselves
    calm: u64,
    alarm: Option<Work>,
    saved: u64,
    /// How books are set that are opened for the first time
    usual: State,
    dots: bool,
    /// Books that were read, the latest first, and how far
    read: Vec<(u64, u8)>,
    remembered: bool,
    /// Another page has sent this book: there is no crate.
    direct: Option<String>,
    want: Option<Want>,
    /// It has come back from the page where it is corrected.
    corrected: bool,
    /// Another page was open over it.
    returned: bool,
    /// The pen has done something else than touch.
    deaf: bool,
    shown: bool,
    back: bool,
}
impl Reader {
    /// What this page has kept: how books are set, and how far the last ones were read
    fn remember(&mut self, m: &Moment) {
        self.remembered = true;
        self.usual.large = m.model.setting(Setting::Letters) == 1;
        let d = m.model.kept(page::BOOK);
        let Some((&[1, paper, large, wide, dots], rest)) = d.split_first_chunk::<5>() else { return };
        self.dots = dots == 1;
        (self.usual.paper, self.usual.large, self.usual.wide) = (paper.min(2), large != 0, wide != 0);
        for c in rest.as_chunks::<9>().0.iter().take(READ) {
            let [k @ .., much] = c;
            self.read.push((u64::from_le_bytes(*k), *much));
        }
    }
    fn keep(&mut self, out: &mut Vec<Intent>) {
        let u = &self.usual;
        let mut d = alloc::vec![1, u.paper, u.large as u8, u.wide as u8, self.dots as u8];
        for (k, much) in &self.read {
            d.extend(k.to_le_bytes());
            d.push(*much);
        }
        out.push(Intent::Keep(page::BOOK, d));
    }
    /// Everything that is not on the card yet
    fn save(&mut self, out: &mut Vec<Intent>) {
        let Some(h) = &mut self.open else { return };
        h.save(&mut self.saving, out);
        if self.on && h.now().is_some() {
            let new = (h.key, h.percent() as u8);
            if self.read.first() != Some(&new) {
                self.read.retain(|r| r.0 != new.0);
                self.read.insert(0, new);
                self.read.truncate(READ);
                self.keep(out);
            }
        }
    }
    fn hold(&self) -> Hold {
        let free = matches!(self.tool, Tool::None) && self.sheet.is_none();
        match self.open.as_ref().map(|h| h.state.rotation) {
            Some(1) if free && self.on => Hold::Left,
            Some(2 | 3) if free && self.on => Hold::Right,
            _ => Hold::Flat,
        }
    }
    fn look_into(&mut self, book: find::Book, out: &mut Vec<Intent>) {
        self.save(out);
        self.pics.clear();
        self.open = Some(Held::new(book, &self.usual, out));
    }
    fn take_up(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(book) = self.shelf.as_ref().and_then(|s| s.books.get(s.chosen?)).cloned() else { return };
        if self.open.as_ref().is_none_or(|h| h.book != book) {
            self.look_into(book, out);
        }
        // why it cannot be read stands on the slip
        if self.open.as_ref().is_some_and(|h| h.failed.is_none()) {
            self.on = true;
            self.calm = i.now;
            self.noise.make(m, i, out, Sound::Open, 0.8, 0.0);
        } else {
            self.desk.make(m, i, out, kit::Sound::Paper);
        }
    }
    fn put_back(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.save(out);
        (self.on, self.zoom.0) = (false, false);
        self.notes.leave(out);
        self.noise.make(m, i, out, Sound::Shut, 0.8, 0.0);
        self.back |= self.direct.is_some();
    }
    fn at_shelf(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(shelf) = &mut self.shelf else { return false };
        let mut draw = shelf.listen(&self.read);
        let was = shelf.chosen;
        let did = shelf.step(m.dt, &self.hand);
        draw |= did != shelf::Did::Nothing;
        let pan = |x: f32| (x / 160.0 - 1.0) * 0.4;
        match did {
            shelf::Did::Pulled if shelf.chosen != was => {
                self.noise.make(m, i, out, Sound::Pull, 0.7, pan(self.hand.finger.at.0));
                self.save(out);
                self.open = None;
                self.pics.clear();
            }
            shelf::Did::Open => self.take_up(m, i, out),
            _ => {}
        }
        if self.hand.keys.down.has(Keys::A) {
            self.take_up(m, i, out);
        }
        self.back |= self.hand.keys.down.has(Keys::B);
        // a book that rests in the hand is looked into: its cover, who wrote it, whether it can be read
        let chosen = self.shelf.as_ref().filter(|s| s.rest > shelf::REST).and_then(|s| s.books.get(s.chosen?)).cloned();
        if let Some(b) = chosen {
            if self.open.as_ref().is_none_or(|h| h.book != b) {
                self.look_into(b, out);
            }
        }
        if let Some(h) = self.open.as_mut().filter(|_| self.up == 0.0) {
            let cover = h.info.as_ref().and_then(|i| i.cover);
            let cover = cover.map(|id| Wanted { id, within: shelf::cover_size() });
            h.pictures_ahead(cover, &mut self.pics);
        }
        draw
    }
    fn turn(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, back: bool, held: bool) -> bool {
        self.calm = i.now;
        let Some(h) = &mut self.open else { return false };
        if h.stop() {
            return true;
        }
        if !h.over(back, held) {
            return false;
        }
        self.noise.make(m, i, out, Sound::Turn, 0.75, if back { -0.25 } else { 0.25 });
        true
    }
    /// Pages that were asked for before they were there, or many at once
    fn riffle(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(h) = &mut self.open else { return false };
        let Some(back) = h.next() else { return h.owes() };
        self.calm = i.now;
        if h.over(back, false) {
            self.noise.make(m, i, out, Sound::Turn, 0.45, if back { -0.25 } else { 0.25 });
        }
        true
    }
    /// The way of the enlarged picture under the two screens
    fn pan(&mut self, dx: f32, dy: f32) -> bool {
        let Some(size) = self.open.as_ref().and_then(|h| Some(h.plates().get(self.which)?.2)) else { return false };
        let (r, room) = (held::zoomed(size, self.hold()), self.hold().room());
        let within = |v: f32, long: f32, room: f32| {
            if long <= room {
                libm::floorf((room - long) / 2.0)
            } else {
                v.clamp(room - long, 0.0)
            }
        };
        let was = self.at;
        self.at = (within(self.at.0 + dx, r.w, room.0), within(self.at.1 + dy, r.h, room.1));
        was != self.at
    }
    /// As one reads an enlarged picture: to the right, then further down on the left
    fn next_piece(&self) -> Option<(f32, f32)> {
        let size = self.open.as_ref()?.plates().get(self.which)?.2;
        let (r, at) = (held::zoomed(size, self.hold()), self.glide.unwrap_or(self.at));
        let room = self.hold().room();
        let next = |at: f32, long: f32, room: f32| {
            let (end, to) = (room - long, at - room * 0.88);
            // no steps for the last few points
            (long > room && at > end + 2.0).then_some(if to < end + 70.0 { end } else { to })
        };
        match next(at.0, r.w, room.0) {
            Some(x) => Some((x, at.1)),
            None => Some((if r.w > room.0 { 0.0 } else { at.0 }, next(at.1, r.h, room.1)?)),
        }
    }
    fn enlarge(&mut self) {
        self.zoom.0 = !self.zoom.0 && self.open.as_ref().is_some_and(|h| !h.plates().is_empty());
        if self.zoom.0 {
            self.which = 0;
            self.begin_corner();
        }
    }
    /// The upper left corner of a page is where one begins to read.
    fn begin_corner(&mut self) {
        (self.at, self.glide) = ((0.0, 0.0), None);
        self.pan(0.0, 0.0);
    }
    fn reading(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let hold = self.hold();
        let (k, f) = (self.hand.keys, self.hand.finger);
        let [left, right, up, down] = hold.cross();
        if k.held.0 != 0 || f.phase != Phase::None {
            self.calm = i.now;
        }
        if k.down.0 != 0 || f.phase == Phase::Down {
            if let Some(h) = &mut self.open {
                h.nothing = false;
            }
        }
        if k.down.has(Keys::B) {
            if self.zoom.0 {
                self.zoom.0 = false;
            } else if !self.notes.fold() {
                self.put_back(m, i, out);
            }
            return true;
        }
        if k.down.has(Keys::Y) {
            self.choices(m, Rect::new(130.0, 202.0, 60.0, 30.0));
            self.desk.make(m, i, out, kit::Sound::Clip);
            return true;
        }
        if k.down.has(Keys::X) {
            if self.open.as_ref().is_some_and(|h| h.plates().is_empty()) {
                if let Some(h) = &mut self.open {
                    h.state.large = !h.state.large;
                }
                self.set_anew(out);
            } else {
                self.enlarge();
            }
            return true;
        }
        if self.zoom.0 {
            return self.enlarged(m, i, out, hold);
        }
        let mut draw = false;
        if self.notes.is_open() && k.down.has(Keys::A) {
            let did = self.notes.take();
            return self.noted(did, m, i, out);
        }
        if k.again.0 != 0 {
            draw |= self.notes.fold();
        }
        if k.again.has(right) || k.down.has(Keys::A) {
            draw |= self.turn(m, i, out, false, false);
        } else if k.again.has(left) {
            draw |= self.turn(m, i, out, true, false);
        } else if (k.down.has(up) || k.down.has(down))
            && self.open.as_mut().is_some_and(|h| h.chapter(k.down.has(down)))
        {
            self.noise.make(m, i, out, Sound::Turn, 0.9, 0.0);
            draw = true;
        }
        draw |= self.pen(m, i, out, hold);
        draw | self.by_itself(m, i, out)
    }
    /// Turns the page when its time has come. The page rests meanwhile, and a job wakes it.
    fn by_itself(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(h) = &self.open else { return false };
        let time = TIMES[(h.state.turn as usize).min(TIMES.len() - 1)] as u64 * 1000;
        if time == 0 || self.up < 1.0 || !h.has(false) || h.turn.is_some() {
            return false;
        }
        let due = self.calm + time;
        if i.now >= due {
            return self.turn(m, i, out, false, false);
        }
        if self.alarm.as_ref().is_none_or(Work::is_over) {
            let work = Work::new(Alarm(Some((due - i.now) as u32)));
            out.push(Intent::Work(work.clone()));
            self.alarm = Some(work);
        }
        false
    }
    fn pen(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, hold: Hold) -> bool {
        let f = self.hand.finger;
        if f.phase == Phase::None || hold == Hold::Flat && f.from.1 >= kit::WORK.h - 2.0 {
            return false;
        }
        let (at, from) = (draw::on_paper(hold, f.at), draw::on_paper(hold, f.from));
        let (dx, dy) = (at.0 - from.0, at.1 - from.1);
        let holds = self.open.as_ref().is_some_and(|h| h.turn.as_ref().is_some_and(|t| t.held));
        match f.phase {
            Phase::Down => {
                // a finger on the pages stops them, and does nothing else
                self.deaf = self.open.as_mut().is_some_and(Held::stop);
            }
            Phase::Held if holds => {
                if let Some(h) = &mut self.open {
                    h.pull(at.0, hold, m.dt);
                }
                return true;
            }
            Phase::Held if !self.deaf && dx.abs() > 9.0 && dx.abs() > dy.abs() => {
                self.deaf = true;
                return self.turn(m, i, out, dx > 0.0, true);
            }
            Phase::Held if !self.deaf && f.far < 7.0 && f.ms >= kit::LONG => {
                self.deaf = true;
                self.choices(m, Rect::new(f.at.0 - 10.0, f.at.1 - 10.0, 20.0, 20.0));
                self.desk.make(m, i, out, kit::Sound::Clip);
                return true;
            }
            Phase::Up if holds => {
                let v = f.speed();
                let fast = match hold {
                    Hold::Flat => v.0,
                    Hold::Left => v.1,
                    Hold::Right => -v.1,
                };
                if let Some(h) = &mut self.open {
                    let Some(t) = &h.turn else { return false };
                    let far = if t.back { 1.0 - t.t } else { t.t };
                    let on = if fast.abs() > 90.0 { (fast > 0.0) == t.back } else { far > 0.3 };
                    h.drop_page(on);
                }
                return true;
            }
            Phase::Up if !self.deaf && f.far < 9.0 => {
                let did = self.open.as_ref().map_or(notes::Did::Nothing, |h| self.notes.tap(f.at, h, hold));
                if did != notes::Did::Nothing {
                    return self.noted(did, m, i, out);
                }
                return self.touch(m, i, out, hold, at);
            }
            _ => {}
        }
        false
    }
    fn noted(&mut self, did: notes::Did, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.desk.make(m, i, out, kit::Sound::Paper);
        if let notes::Did::Take(path) = did {
            self.save(out);
            self.want = Some(Want::Page(page::STICKY, Given::File(path)));
        }
        true
    }
    fn touch(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, hold: Hold, at: (f32, f32)) -> bool {
        let Some(h) = &mut self.open else { return false };
        let link = self.links.iter().find(|l| l.0.has(at.0, at.1)).cloned();
        if let (Some((_, chapter, to)), None) = (link, &h.turn) {
            (h.found, h.seeking) = (None, None);
            h.reading.ask(open::Ask::Link(chapter, to));
            self.desk.make(m, i, out, kit::Sound::Pencil);
            return true;
        }
        if hold == Hold::Flat && at.0 > 272.0 && at.1 > 402.0 {
            self.change(Act::Mark, m, i, out);
            return true;
        }
        let back = match hold {
            Hold::Flat => at.0 < 110.0,
            // the page under the pen is the left or the right one
            Hold::Left => at.0 < 300.0,
            Hold::Right => at.0 < 150.0,
        };
        self.turn(m, i, out, back, false)
    }
    fn enlarged(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, hold: Hold) -> bool {
        let (k, f) = (self.hand.keys, self.hand.finger);
        let speed = 420.0 * m.dt;
        let way = |a: Keys, b: Keys| k.held.has(a) as i32 as f32 - k.held.has(b) as i32 as f32;
        let [left, right, up, down] = hold.cross();
        let mut draw = self.pan(way(left, right) * speed, way(up, down) * speed);
        if draw || f.phase != Phase::None {
            self.glide = None;
        }
        if let Some(to) = self.glide {
            let k = (m.dt * 16.0).min(1.0);
            self.at = (self.at.0 + (to.0 - self.at.0) * k, self.at.1 + (to.1 - self.at.1) * k);
            if (to.0 - self.at.0).abs() + (to.1 - self.at.1).abs() < 1.0 {
                (self.at, self.glide) = (to, None);
            }
            draw = true;
        }
        if f.phase == Phase::Down {
            self.from = self.at;
            self.deaf = hold == Hold::Flat && f.from.1 >= kit::WORK.h - 2.0;
        }
        if f.phase == Phase::Held && f.far > 5.0 && !self.deaf {
            let (to, from) = (draw::on_paper(hold, f.at), draw::on_paper(hold, f.from));
            self.at = (self.from.0 + to.0 - from.0, self.from.1 + to.1 - from.1);
            self.pan(0.0, 0.0);
            draw = true;
        }
        if f.phase == Phase::Up && f.far <= 5.0 && !self.deaf {
            self.zoom.0 = false;
            draw = true;
        }
        if k.down.has(Keys::A) {
            if let Some(to) = self.next_piece() {
                self.glide = Some(to);
            } else if self.open.as_ref().is_some_and(|h| h.plates().len() > self.which + 1) {
                self.which += 1;
                self.begin_corner();
            } else if let Some(h) = self.open.as_mut().filter(|h| h.has(false)) {
                h.over(false, false);
                if let Some(t) = &mut h.turn {
                    t.t = 1.0;
                }
                h.settle();
                self.which = 0;
                self.begin_corner();
                self.noise.make(m, i, out, Sound::Turn, 0.75, 0.2);
            }
            draw = true;
        }
        draw
    }
    /// What can be done beside reading
    fn choices(&mut self, m: &Moment, from: Rect) {
        let w = m.model.words();
        let Some(h) = self.open.as_mut().filter(|h| h.info.is_some()) else { return };
        h.settle();
        let Some(info) = &h.info else { return };
        let picture = !h.plates().is_empty();
        let mut acts = alloc::vec![Act::Mark, Act::Contents];
        if h.is_comic() {
            acts.push(Act::Zoom);
        } else {
            acts.extend([Act::Find, Act::Letters]);
            if picture {
                acts.insert(3, Act::Zoom);
            }
        }
        acts.extend([Act::Paper, Act::Hold, Act::Auto, Act::Note]);
        match info.format {
            Format::Text | Format::Csv | Format::Tsv | Format::Html if !h.raw => acts.push(Act::Charset),
            Format::Markdown => acts.push(Act::Raw),
            _ if h.raw => acts.push(Act::Raw),
            _ => {}
        }
        if h.was.is_some() && acts.len() < 10 {
            acts.push(Act::Back);
        }
        if texts::is_text(&h.book.path) && acts.len() < 10 {
            acts.push(Act::Edit);
        }
        if m.wide() && !h.is_comic() {
            acts.push(Act::Face);
        }
        let list = acts.iter().map(|&a| choice(a, h, w, self.dots)).collect();
        self.sheet = Some((Sheet::new(from, list), acts));
    }
    /// True: the sheet stays, because there is another value to be chosen.
    fn change(&mut self, a: Act, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let w = m.model.words();
        let Some(h) = &mut self.open else { return false };
        match a {
            Act::Mark => {
                if h.mark() {
                    self.desk.make(m, i, out, kit::Sound::Paper);
                } else {
                    // there are eight, and these are they
                    let mut c = Contents::new(h, w);
                    c.show_corner();
                    self.tool = Tool::Contents(c);
                    self.desk.make(m, i, out, kit::Sound::Rubber);
                }
                return false;
            }
            Act::Contents => {
                self.tool = Tool::Contents(Contents::new(h, w));
                return false;
            }
            Act::Find => {
                self.tool = Tool::Find(Box::new(Find::new(kit::tongue(m))));
                return false;
            }
            Act::Zoom => {
                self.enlarge();
                return false;
            }
            Act::Back => {
                if let Some(p) = h.was {
                    h.jump(p);
                    self.noise.make(m, i, out, Sound::Turn, 0.9, 0.0);
                }
                return false;
            }
            Act::Note => {
                let at = h.now().and_then(|p| Some((notes::number(h, p.from)?, notes::number(h, p.until)?)));
                if let Some(at) = at {
                    let (path, title) = (h.book.path.clone(), h.title());
                    self.want = Some(Want::Page(page::STICKY, Given::Page { path, title, at }));
                    self.save(out);
                }
                return false;
            }
            // both alone, then both together
            Act::Letters => {
                (h.state.large, h.state.wide) = match (h.state.large, h.state.wide) {
                    (false, false) => (true, false),
                    (true, false) => (false, true),
                    (false, true) => (true, true),
                    (true, true) => (false, false),
                }
            }
            Act::Face => {
                self.dots = !self.dots;
                self.keep(out);
                return true;
            }
            Act::Paper => h.state.paper = (h.state.paper + 1) % 3,
            Act::Hold => h.state.rotation = (h.state.rotation + 1) % 3,
            Act::Auto => h.state.turn = (h.state.turn + 1) % TIMES.len() as u8,
            Act::Charset => {
                let now = CHARSETS.iter().position(|c| c.0 == h.charset).unwrap_or(0);
                h.charset = CHARSETS[(now + 1) % CHARSETS.len()].0;
                h.again(out, &mut self.pics);
            }
            Act::Edit => {
                self.want = Some(Want::Page(page::NOTE, Given::File(h.book.path.clone())));
                return false;
            }
            Act::Raw => {
                h.raw = !h.raw;
                h.again(out, &mut self.pics);
            }
        }
        self.set_anew(out);
        true
    }
    /// The book is set otherwise from now on, and the next new one begins like it.
    fn set_anew(&mut self, out: &mut Vec<Intent>) {
        let Some(h) = &mut self.open else { return };
        h.touched();
        let new = State { paper: h.state.paper, large: h.state.large, wide: h.state.wide, ..State::default() };
        if new != self.usual {
            self.usual = new;
            self.keep(out);
        }
    }
    fn on_sheet(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some((mut sheet, acts)) = self.sheet.take() else { return false };
        self.calm = i.now;
        let picked = sheet.step(m.dt, &self.hand);
        if picked == Picked::Gone {
            return true;
        }
        if let Picked::One(n) = picked {
            self.desk.make(m, i, out, kit::Sound::Pencil);
            if self.change(acts[n], m, i, out) {
                sheet.stay();
                if let Some(h) = &self.open {
                    for (c, &a) in sheet.choices.iter_mut().zip(&acts) {
                        *c = choice(a, h, m.model.words(), self.dots);
                    }
                }
            }
        }
        let moves = sheet.moves();
        self.sheet = Some((sheet, acts));
        moves
    }
    fn on_tool(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(h) = &mut self.open else { return false };
        self.calm = i.now;
        let close = self.hand.keys.down.has(Keys::B);
        let mut go = None;
        let draw = match &mut self.tool {
            Tool::None => return false,
            Tool::Contents(c) => match c.step(m.dt, &self.hand, h) {
                Wish::Nothing => false,
                Wish::Draw => true,
                Wish::Go(g) => {
                    go = Some(g);
                    true
                }
                Wish::Unfold(p) => {
                    h.state.marks.retain(|m| *m != p);
                    h.touched();
                    c.fill(h, m.model.words());
                    self.desk.make(m, i, out, kit::Sound::Paper);
                    true
                }
            },
            Tool::Find(f) => match f.step(m, i, &self.hand, &mut self.desk, out) {
                Seek::Nothing => false,
                Seek::Draw => true,
                s => {
                    let word = String::from(f.editor.text().trim());
                    h.find(&word, s == Seek::Back);
                    self.circle = 0.0;
                    true
                }
            },
        };
        if let Some(g) = go {
            (h.found, h.seeking) = (None, None);
            match g {
                tools::Go::At(p) => h.jump(p),
                tools::Go::Near(p) => h.jump_near(p),
                tools::Go::Entry(e) => h.open_at(e),
            }
            self.noise.make(m, i, out, Sound::Turn, 0.9, 0.0);
            // the ruler and the cross go on from here, a line is where one wanted to go
            let stays = self.hand.keys.again.0 & (Keys::LEFT.0 | Keys::RIGHT.0) != 0;
            if !stays {
                self.tool = Tool::None;
            }
        }
        if close {
            (h.found, h.seeking, h.nothing) = (None, None, false);
            self.tool = Tool::None;
        }
        draw || close
    }
    fn look(&self) -> Option<Look<'_>> {
        let h = self.open.as_ref()?;
        let hold = self.hold();
        let zoom = h.plates().get(self.which).map_or(Rect::default(), |p| held::zoomed(p.2, hold));
        Some(Look {
            hold,
            set: hold.set(h.state.large, h.state.wide),
            batang: self.on && self.up == 1. && self.pics.wide && !self.dots && !h.is_comic(),
            pics: &self.pics,
            notes: &self.notes,
            down: libm::roundf((1.0 - kit::ease(self.up)) * 490.0),
            zoom: (self.zoom.1, self.which, zoom.moved(libm::roundf(self.at.0), libm::roundf(self.at.1))),
            bare: !matches!(self.tool, Tool::None),
            circle: self.circle,
        })
    }
    fn stock(&self) -> Stock {
        self.open.as_ref().map_or(Stock::White, draw::stock)
    }
}
const CHARSETS: [(Option<Charset>, Pair); 5] = [
    // tr: kind of text encoding: found by itself
    (None, Pair("자동", "Auto")),
    (Some(Charset::Cp949), Pair("한국어", "Korean")),
    (Some(Charset::Cp932), Pair("일본어", "Japanese")),
    (Some(Charset::Gbk), Pair("중국어", "Chinese")),
    // tr: kind of text encoding: Western Europe
    (Some(Charset::Cp1252), Pair("서유럽", "Western")),
];
fn choice(a: Act, h: &Held, w: &Words, dots: bool) -> Choice {
    let tr = |ko, en| w.tr(ko, en);
    let yes = |on: bool| if on { tr("켬", "On") } else { tr("끔", "Off") };
    match a {
        // tr: takes away the folded corner that marks a page
        Act::Mark if h.marked() => Choice::new(tr("접은 귀 펴기", "Unfold the corner")),
        // tr: marks the page of a book, as one does with paper
        Act::Mark => Choice::new(tr("귀 접기", "Fold the corner")),
        Act::Contents => {
            let much = match (&h.info, h.is_comic()) {
                (Some(i), true) => format!("{} / {}", h.anchor.chapter + 1, i.lengths.len()),
                _ => format!("{}%", h.percent()),
            };
            // tr: the table of contents of a book
            Choice::new(tr("차례", "Contents")).value(&much)
        }
        Act::Find => Choice::new(tr("찾기", "Find")),
        // tr: opens a text file in the notepad
        Act::Edit => Choice::new(tr("고치기", "Edit")),
        Act::Zoom => Choice::new(tr("크게 보기", "Enlarge")),
        // tr: size of the letters in a book
        Act::Letters => {
            let large = tr("크게", "Large");
            // tr: space between lines
            let wide = tr("넓게", "Wide");
            Choice::new(tr("글자", "Text size")).value(&match (h.state.large, h.state.wide) {
                (false, false) => String::from(tr("보통", "Normal")),
                (true, false) => large.into(),
                (false, true) => wide.into(),
                (true, true) => format!("{large} · {wide}"),
            })
        }
        Act::Note => Choice::new(tr("쪽지 붙이기", "Add a note")),
        // tr: typeface for the pages of a book
        Act::Face => Choice::new(tr("글씨", "Typeface")).value(if dots {
            // tr: bitmap letters
            tr("점", "Dots")
        } else {
            // tr: the name of a Korean serif typeface
            tr("바탕", "Batang")
        }),
        Act::Paper => Choice::new(tr("종이", "Paper")).value(match h.state.paper {
            0 => tr("하양", "White"),
            // tr: colour of paper
            1 => tr("미색", "Cream"),
            // tr: white letters on black
            _ => tr("밤", "Night"),
        }),
        // tr: the console is held turned, like a book
        Act::Hold => Choice::new(tr("옆으로 잡기", "Hold sideways")).value(match h.state.rotation {
            0 => yes(false),
            // tr: the console is turned so that the upper screen is on the left
            1 => tr("위 화면 왼쪽", "Upper screen left"),
            _ => tr("위 화면 오른쪽", "Upper screen right"),
        }),
        Act::Auto => {
            let s = TIMES[(h.state.turn as usize).min(TIMES.len() - 1)];
            let much = w.trf("{0}초", "{0} s", &[&s]); // tr: {0} seconds, as short as it can be
                                                       // tr: pages turn after some seconds
            Choice::new(tr("자동 넘김", "Auto page turn")).value(if s == 0 { yes(false) } else { &much })
        }
        Act::Charset => {
            let c = CHARSETS.iter().find(|c| c.0 == h.charset).unwrap_or(&CHARSETS[0]);
            Choice::new(tr("인코딩", "Encoding")).value(w.say(c.1))
        }
        // tr: shows a Markdown text without its layout
        Act::Raw => Choice::new(tr("원문", "Plain text")).value(yes(h.raw)),
        Act::Back => {
            let much = h.was.map_or(0, |p| (h.share(p) * 100.0) as u32);
            Choice::new(tr("보던 자리로", "Back to my place")).value(&format!("{much}%"))
        }
    }
}
impl Toy for Reader {
    fn group(&self) -> u16 {
        art::READER
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.pics.wide = m.wide();
        let mut draw = !core::mem::replace(&mut self.shown, true);
        if !self.remembered {
            self.remember(m);
            self.hand.ignore(i.now);
            match self.direct.clone() {
                Some(path) => {
                    self.look_into(find::Book { path, size: 0 }, out);
                    self.on = true;
                }
                None => self.shelf = Some(Shelf::new(kit::tongue(m), out)),
            }
        }
        self.hand.step(i);
        if let (true, Some(h)) = (core::mem::take(&mut self.corrected), &mut self.open) {
            h.corrected(out, &mut self.pics);
        }
        if core::mem::take(&mut self.returned) {
            self.notes.again(m.model.status().date);
        }
        draw |= self.saving.listen();
        if let Some(h) = &mut self.open {
            draw |= h.listen(&mut self.pics);
            draw |= h.moves(m.dt);
            draw |= (self.on || h.ahead()) && h.waits();
            draw |= self.on && self.notes.step(m.dt, i.dt, h, out);
        }
        draw |= self.on && self.riffle(m, i, out);
        draw |= kit::toward(&mut self.up, self.on as u8 as f32, m.dt, UP);
        draw |= kit::toward(&mut self.zoom.1, self.zoom.0 as u8 as f32, m.dt, 0.2);
        let found = self.open.as_ref().is_some_and(|h| h.found.is_some());
        draw |= found && kit::toward(&mut self.circle, 1.0, m.dt, kit::ROUND * 1.5);
        let upright = self.hold() == Hold::Flat;
        if self.sheet.is_some() {
            draw |= self.on_sheet(m, i, out) | self.bar.waits(m);
        } else {
            if upright {
                draw |= self.bar.step(m, &self.hand, out);
                if core::mem::take(&mut self.bar.back) {
                    self.hand.keys.down = self.hand.keys.down | Keys::B;
                }
            }
            draw |= if !self.on {
                self.at_shelf(m, i, out)
            } else if matches!(self.tool, Tool::None) {
                self.reading(m, i, out)
            } else {
                self.on_tool(m, i, out)
            };
        }
        if self.on || self.up > 0.0 {
            let (hold, zoom) = (self.hold(), self.zoom.0.then_some(self.which));
            if let Some(h) = &mut self.open {
                h.pictures(hold, zoom, &mut self.pics);
            }
        }
        if self.on && i.now.saturating_sub(self.saved) > LATE
            || !self.on && self.open.as_ref().is_some_and(|h| h.unsaved())
        {
            self.saved = i.now;
            self.save(out);
        }
        draw | self.pics.moves(if m.still() { 1.0 } else { m.dt })
            | self.open.as_ref().is_some_and(|h| h.reading.owes())
    }
    fn rest(&self) -> u32 {
        // the months of the notes come one after the other
        self.bar.rest().min(if self.on && self.notes.waits() { 200 } else { u32::MAX })
    }
    fn turning_page(&self) -> bool {
        self.up != self.on as u8 as f32 || self.open.as_ref().is_some_and(|h| h.turn.is_some())
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let layout = self.look().map(|l| (l.set, l.down));
        if let (Some(h), Some((set, down))) = (&mut self.open, layout) {
            if self.on || h.ahead() {
                h.lay(t, &set);
                // The sheet starts below the lower edge. Make a few of its letters on each
                // step before the whole first column passes through the lower screen.
                if self.up < 0.5 && h.state.rotation == 0 {
                    if let Some(page) = h.now() {
                        let bottom = 480.0 - down - Hold::Flat.column(0).1;
                        page.prepare(t, &set, bottom);
                    }
                }
            }
        }
        let p = &mut Pen::new(m, l, t);
        p.l.wide = self.on && self.up == 1. && m.wide() && self.open.is_some();
        kit::mat(p, Side::Top);
        if let Some(s) = self.shelf.as_ref().filter(|_| self.up < 1.0) {
            let chosen = s.chosen.and_then(|i| s.books.get(i));
            let read = chosen.and_then(|b| self.read.iter().find(|r| r.0 == b.key())).map(|r| r.1);
            s.top(p, self.open.as_ref(), &self.pics, read, 0.0);
        }
        self.sheet_of(p, Side::Top);
        if self.open.as_ref().is_some_and(|h| h.nothing) {
            // tr: the word is not in the book
            kit::label(p, (200.0, 206.0), 200.0, p.tr("없음", "Not found"), -0.012);
        } else if self.saving.failed || self.open.as_ref().is_some_and(Held::unkept) {
            kit::label(p, (200.0, 222.0), 300.0, p.tr("카드에 쓸 수 없음", "Can't write to the card"), 0.0);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        if let Some(s) = self.shelf.as_ref().filter(|_| self.up < 1.0) {
            s.bottom(p, &self.read);
        }
        self.sheet_of(p, Side::Bottom);
        let (stock, upright) = (self.stock(), self.hold() == Hold::Flat);
        // the sheet with the choices goes first
        if let Some(h) = self.open.as_ref().filter(|_| self.sheet.is_none()) {
            match &mut self.tool {
                Tool::None => {}
                Tool::Contents(c) => c.draw(p, h, stock),
                Tool::Find(f) => f.draw(p, h.seeking.is_some()),
            }
        }
        if upright {
            self.bar.draw(p);
            if self.up > 0.0 && stock == Stock::Black {
                p.l.rect(Rect::new(0.0, 200.0, 320.0, 40.0), Rgba([0, 0, 0, (90.0 * self.up) as u8]), 0.0);
            }
        }
        if let Some((s, _)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.save(out);
        self.shelf.take().iter().for_each(Shelf::stop);
        self.open = None;
        self.alarm.take().iter().for_each(Work::stop);
        self.pics.leave();
        self.notes.leave(out);
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.pics.uploads(out);
        self.notes.uploads(out);
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.save(out);
    }
    fn unsaved(&self) -> bool {
        self.saving.waits || self.open.as_ref().is_some_and(Held::unsaved)
    }
    fn given(&mut self, g: Given) {
        if let Given::File(path) = g {
            if self.remembered {
                self.corrected = true;
            } else {
                self.direct = Some(path);
            }
        }
        self.returned |= self.remembered;
        self.shown = false;
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn may_dim(&self) -> bool {
        !self.on
    }
}
impl Reader {
    fn sheet_of(&mut self, p: &mut Pen, side: Side) {
        if self.up == 0.0 {
            return;
        }
        let mut links = core::mem::take(&mut self.links);
        if let (Some(h), Some(look)) = (&self.open, self.look()) {
            draw::book(p, side, h, &look, &mut links);
            draw::ear(p, side, h, &look);
            draw::unfolded(p, side, &look);
        }
        self.links = links;
    }
}
