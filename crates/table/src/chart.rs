// SPDX-License-Identifier: GPL-3.0-only
//! Songs of the month: a chart written by hand, as record shops had them, no two months laid out alike. Below lies the whole list,
//! and beside it some of the things that were made in that month. Songs are only counted when the owner has ticked the empty box.
use crate::{
    art::{self as groups, table},
    kit::{self, Bar, Hand, Keys, Noise, Pen, Press, Ruling, Side, Sound, Stock},
    made::{self, Way},
    page,
    spread::Roll,
    work::{self, Asked, Small},
};
use alloc::{boxed::Box, format, vec, vec::Vec};
use ft_base::{Files, Res};
use ft_draw::{Align, Font, List, Rect, Rgba, Sprite, Type, Upload};
use ft_drawer::{
    heard::{self, heard, Heard},
    store::{Kind, Note},
};
use ft_view::{
    input::Phase,
    model::{self, Shelf},
    scene::Moment,
    toy::{Given, Toy, Want},
    Input, Intent, Model,
};

mod poster;
mod sheet;
#[cfg(test)]
mod tests;

/// For `Toy::also`: its tapes are those of the drawer.
pub const ALSO: &[u16] = &[groups::TABLE, ft_view::art::CASSETTE, groups::THINGS];
/// The switch as it is kept: 1 counts
const ON: u8 = 1;

/// Has this much of a song been heard that it counts? Half a minute, of a shorter one than a minute half
pub fn counts(heard_ms: u32, len_ms: u32) -> bool {
    len_ms > 0 && heard_ms >= (len_ms / 2).min(30_000)
}
fn is_on(m: &dyn Model) -> bool {
    m.kept(page::CHART).first() == Some(&ON)
}
/// A song has been heard. It is written down for its month if the owner has switched that on.
pub fn count(m: &dyn Model, song: u32, out: &mut Vec<Intent>) {
    if !is_on(m) {
        return;
    }
    let (i, (path, part)) = (m.info(song), m.file_of(song));
    let mut h = Heard::new(&path, i.title, i.artist, i.ms / 1000, part.map_or(0, |p| p.0), Default::default());
    work::write(out, move |card, b| {
        h.at(b.date);
        heard(card, &h, b.date)
    });
}
pub fn new() -> Box<dyn Toy> {
    Box::new(Chart {
        hand: Hand::default(),
        bar: Bar::default(),
        press: Press::default(),
        noise: Noise::default(),
        small: Small::new(0),
        names: None,
        months: Vec::new(),
        names_failed: false,
        now: Month::default(),
        old: None,
        slide: 0.0,
        load: None,
        chosen: None,
        tick: 0.0,
        again: None,
        want: None,
        begun: false,
        back: false,
    })
}

type When = (u16, u8);
/// Songs of a month that are played one after the other
const SONGS: usize = 200;
/// Things that lie below, and how many of them have room beside the songs
const MADE: usize = 6;
const BESIDE: usize = 4;
/// What goes onto a tape, in seconds: one that plays an hour. A song that nobody has measured counts as four minutes.
const TAPE: u32 = 3600;
const UNKNOWN: u32 = 240;
/// Seconds in which one month pushes the other one away
const SLIDES: f32 = 0.28;
/// So far a pen may tremble before it pushes
const PUSHES: f32 = 5.0;
/// So long the old month waits for the new one to come from the card, in ms
const PATIENCE: u32 = 300;
/// A page that has closed has put its thing onto the card by then, in ms
const SOON: u32 = 400;
const AGAIN: u32 = 2000;
/// Songs looked up in the library between two pictures
const LOOKS: usize = 8;
/// Songs of the library compared by name between two pictures, for files that lie somewhere else now
const NAMES: u32 = 128;

const YEAR: Rect = Rect::new(8.0, 6.0, 304.0, 28.0);
const FIRST: f32 = 58.0;
const CELL: f32 = 20.5;
const LINE: f32 = 175.0;
const PLAY: Rect = Rect::new(14.0, LINE, 64.0, kit::HIGH);
const TO_TAPE: Rect = Rect::new(84.0, LINE, 88.0, kit::HIGH);
const COUNT: Rect = Rect::new(192.0, LINE, 120.0, kit::HIGH);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Year,
    Month(u8),
    Made(usize),
    Song(usize),
    Play,
    Tape,
    Count,
}
/// What the buttons are on
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pick {
    Song(usize),
    Made(usize),
}
#[derive(Default)]
struct Month {
    when: When,
    songs: Vec<Heard>,
    /// Those songs in the library, and how many of them have been looked for in the lists as they are now. The others are known
    /// from before: nothing goes away for a moment only because a song has come to its end.
    ids: Vec<Option<u32>>,
    looked: usize,
    /// Row of the library up to which the names have been compared
    names: u32,
    all: u32,
    made: Vec<Note>,
    /// On how many days something was heard, and how many songs altogether
    total: (u32, u32),
    known: bool,
    failed: bool,
    stamp: u32,
    roll: Roll,
}
#[derive(Default)]
struct Found {
    songs: Vec<Heard>,
    made: Vec<Note>,
    total: (u32, u32),
}
impl Month {
    fn take(&mut self, found: Res<Found>) {
        self.failed = found.is_err();
        let f = found.unwrap_or_default();
        (self.songs, self.made, self.total) = (f.songs, f.made, f.total);
        (self.known, self.looked, self.names) = (true, 0, 0);
        self.ids = vec![None; self.songs.len()];
    }
    /// All songs have been looked for: one without a number is not on the card.
    fn is_through(&self) -> bool {
        self.looked == self.songs.len() && self.names >= self.all && self.all > 0
    }
    /// Looks for some of the songs. True when something was found, or is gone.
    fn find(&mut self, m: &dyn Model) -> bool {
        if core::mem::replace(&mut self.stamp, m.stamp()) != m.stamp() {
            (self.names, self.all) = (0, m.rows(Shelf::Songs));
            self.looked = 0;
        }
        let from = self.looked;
        for (h, id) in self.songs.iter().zip(&mut self.ids).skip(from).take(LOOKS) {
            let here = m.song_of(&format!("/{}", h.path), "/", Some(h.cue).filter(|&c| c > 0));
            // it lies somewhere else, and that was found out already
            *id = here.or(id.filter(|&i| !h.title.is_empty() && m.info(i).title == h.title));
            self.looked += 1;
        }
        if self.looked > from {
            return true;
        }
        if self.names >= self.all || !self.ids.contains(&None) {
            self.names = self.all;
            return false;
        }
        // the file is not where it was: the same title by the same artist is the same song
        let mut new = false;
        let to = (self.names + NAMES).min(self.all);
        for row in (self.names..to).filter_map(|i| m.row(Shelf::Songs, i)) {
            let model::Kind::Song(id) = row.kind else { continue };
            for (h, at) in self.songs.iter().zip(&mut self.ids) {
                if at.is_none() && !h.title.is_empty() && h.title == row.name && h.artist == row.note {
                    (*at, new) = (Some(id), true);
                }
            }
        }
        self.names = to;
        new || to == self.all
    }
    /// Everything that is on the card, and at which of these the one in this line is, or else the next one
    fn from(&self, line: usize) -> (Vec<u32>, u32) {
        let ids: Vec<u32> = self.ids.iter().flatten().copied().collect();
        let at = self.ids.iter().take(line).flatten().count();
        let at = if at < ids.len() { at } else { 0 };
        (ids, at as u32)
    }
    fn album(&self, m: &dyn Model, i: usize) -> Option<u32> {
        m.find(Shelf::Albums, model::Kind::Song((*self.ids.get(i)?)?))
    }
}
/// The songs of a month, and what was made: pictures first, of each kind the newest
fn read(card: &dyn Files, (year, month): When) -> Res<Found> {
    let mut songs = heard::month(card, year, month)?;
    let days = songs.iter().fold(0, |d, h| d | h.days);
    let total = (days.count_ones(), songs.iter().fold(0u32, |n, h| n.saturating_add(h.count)));
    songs.truncate(SONGS);
    let mut made = made::list(card, &format!("{year:04}-{month:02}"))?;
    let picture = |n: &Note| matches!(n.kind, Kind::Paint | Kind::Diary | Kind::Photo | Kind::Flip);
    made.sort_by_key(|n| !picture(n));
    made.truncate(if songs.is_empty() { MADE } else { BESIDE });
    Ok(Found { songs, made, total })
}
/// Every month with something in it, the oldest first
fn all_months(card: &dyn Files) -> Res<Vec<When>> {
    let mut all = heard::months(card)?;
    all.extend(made::months(card)?.iter().filter_map(|n| heard::year_month(n)));
    all.sort_unstable();
    all.dedup();
    Ok(all)
}
struct Chart {
    hand: Hand,
    bar: Bar,
    press: Press<Thing>,
    noise: Noise,
    small: Small,
    names: Option<Asked<Res<Vec<When>>>>,
    months: Vec<When>,
    names_failed: bool,
    now: Month,
    /// The month that is pushed away, and how far there is still to go: from 1 to 0, below 0 when an earlier month comes
    old: Option<Month>,
    slide: f32,
    load: Option<Load>,
    chosen: Option<Pick>,
    /// How much of the tick is drawn
    tick: f32,
    /// Milliseconds until the month is read once more
    again: Option<u32>,
    want: Option<Want>,
    begun: bool,
    back: bool,
}
struct Load {
    when: When,
    asked: Asked<Res<Found>>,
    /// Milliseconds since it was asked for
    ms: u32,
}
/// What a song is called, or else its file
fn title(h: &Heard) -> &str {
    if h.title.is_empty() {
        ft_base::files::stem(ft_base::files::name(&h.path))
    } else {
        &h.title
    }
}
/// Where one of `all` things lies, and how it is turned: at the right of the songs, or in one row or two around the middle
fn way(i: usize, all: usize, beside: bool, n: &Note) -> Way {
    let turn = ((made::id(n) >> 5) % 21) as f32 / 100.0 - 0.10;
    if beside {
        let (rows, last) = (all.div_ceil(2), all % 2 == 1 && i + 1 == all);
        let x = 251.0 + if last { 0.0 } else { 31.0 * (2.0 * (i % 2) as f32 - 1.0) };
        let y = 105.0 + 62.0 * ((i / 2) as f32 - (rows - 1) as f32 / 2.0);
        return Way::lying((x, y), turn);
    }
    let (row, two) = (i / 3, all > 3);
    let in_row = (all - 3 * row).min(3);
    let x = 160.0 + 98.0 * ((i % 3) as f32 - (in_row - 1) as f32 / 2.0);
    let y = if two { 71.0 + 66.0 * row as f32 } else { 104.0 };
    Way { size: if two { 1.25 } else { 1.5 }, ..Way::lying((x, y), turn) }
}
impl Chart {
    fn ask(&mut self, when: When, out: &mut Vec<Intent>) {
        self.load.take().iter().for_each(|l| l.asked.stop());
        self.load = Some(Load { when, asked: work::read(out, move |card, _| read(card, when)), ms: 0 });
    }
    /// Goes to a month, the newer ones come from the right.
    fn go(&mut self, when: When, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.aim() != when {
            self.ask(when, out);
            self.noise.make(m, i, out, Sound::Paper);
        }
    }
    /// The month that is seen, or that is on its way
    fn aim(&self) -> When {
        self.load.as_ref().map_or(self.now.when, |l| l.when)
    }
    fn next(&self, by: isize) -> Option<When> {
        let at = self.months.iter().position(|&w| w == self.aim())?;
        self.months.get(at.checked_add_signed(by)?).copied()
    }
    /// The same month in the year before, or what is nearest to it; before the first one lies the last one.
    fn other_year(&self) -> Option<When> {
        let (year, month) = self.aim();
        let mut years: Vec<u16> = self.months.iter().map(|w| w.0).collect();
        years.dedup();
        let at = years.iter().position(|&y| y == year)?;
        let to = *years.get(at.checked_sub(1).unwrap_or(years.len() - 1)).filter(|&&y| y != year)?;
        self.months.iter().filter(|w| w.0 == to).min_by_key(|w| w.1.abs_diff(month)).copied()
    }
    fn loaded(&mut self, ms: u32) -> bool {
        let Some(l) = &mut self.load else { return false };
        l.ms = l.ms.saturating_add(ms);
        let found = l.asked.take();
        if found.is_none() && (l.ms < PATIENCE || self.now.when == l.when) {
            return false;
        }
        if self.now.when != l.when {
            let from = if l.when > self.now.when { 1.0 } else { -1.0 };
            let new = Month { when: l.when, ..Month::default() };
            let old = core::mem::replace(&mut self.now, new);
            (self.slide, self.chosen) = (if old.when.0 > 0 { from } else { 0.0 }, None);
            self.old = Some(old).filter(|o| o.when.0 > 0);
        }
        if let Some(f) = found {
            self.now.take(f);
            self.load = None;
            // a card that does not answer is asked again
            self.again = self.again.or(self.now.failed.then_some(AGAIN));
            self.chosen = self.chosen.filter(|&c| match c {
                Pick::Song(i) => i < self.now.songs.len(),
                Pick::Made(i) => i < self.now.made.len(),
            });
        }
        true
    }
    /// An hour of it onto a tape, with the name of the month on it
    fn record(&mut self, m: &Moment) {
        let mut sum = 0u32;
        // what was written down when it was heard is as good as what the library knows
        let long = |(h, id): (&Heard, &Option<u32>)| {
            let ms = m.model.info((*id)?).ms;
            Some(((*id)?, if ms > 0 { ms.div_ceil(1000) } else { h.seconds }))
        };
        let fits = |s: &(u32, u32)| {
            sum = sum.saturating_add(if s.1 > 0 { s.1 } else { UNKNOWN });
            sum <= TAPE
        };
        let songs: Vec<_> = self.now.songs.iter().zip(&self.now.ids).filter_map(long).take_while(fits).collect();
        let (year, month) = self.now.when;
        let w = m.model.words();
        // tr: name of a tape. {0}: a month and its year as they stand alone; a colon does where a language would bend them
        let title = w.trf("{0}의 노래", "Songs of {0}", &[&w.month_of(year, month)]);
        if !songs.is_empty() {
            self.want = Some(Want::Page(page::MIX, Given::Tape { title, color: month % 4, songs }));
        }
    }
    /// The next one for the cross. The things lie above the first song, or in their own order when there are no songs.
    fn other(&self, down: bool) -> Option<Pick> {
        let (songs, made) = (self.now.songs.len(), self.now.made.len());
        match self.chosen {
            _ if songs + made == 0 => None,
            None if songs == 0 => down.then_some(Pick::Made(0)),
            None if down => Some(Pick::Song(0)),
            None => (made > 0).then_some(Pick::Made(0)),
            Some(Pick::Made(i)) if songs == 0 && down => Some(Pick::Made((i + 1).min(made - 1))),
            Some(Pick::Made(i)) if songs == 0 => i.checked_sub(1).map(Pick::Made),
            Some(Pick::Made(0)) if down => Some(Pick::Song(0)),
            Some(Pick::Made(i)) if down => Some(Pick::Made(i - 1)),
            Some(Pick::Made(i)) => Some(Pick::Made((i + 1).min(made - 1))),
            Some(Pick::Song(i)) if down => Some(Pick::Song((i + 1).min(songs - 1))),
            Some(Pick::Song(0)) => (made > 0).then_some(Pick::Made(0)),
            Some(Pick::Song(i)) => Some(Pick::Song(i - 1)),
        }
    }
    fn hit(&self, m: &Moment, p: (f32, f32)) -> Option<Thing> {
        let any = self.now.ids.iter().any(Option::is_some);
        let all = [(Thing::Play, PLAY, any), (Thing::Tape, TO_TAPE, any), (Thing::Count, COUNT, true)];
        if let Some(b) = all.into_iter().find(|b| b.1.has(p.0, p.1)) {
            return b.2.then_some(b.0);
        }
        if YEAR.has(p.0, p.1) {
            let i = libm::floorf((p.0 - FIRST) / CELL);
            return Some(if i < 0.0 { Thing::Year } else { Thing::Month((i as u8).min(11) + 1) });
        }
        let on = |(i, n): (usize, &Note)| {
            let (w, h) = made::size(n.kind);
            let w_ = way(i, self.now.made.len(), !self.now.songs.is_empty(), n);
            w_.has((w + 6.0, h + 6.0), p).then_some(Thing::Made(i))
        };
        let made = self.now.made.iter().enumerate().find_map(on);
        made.or_else(|| sheet::hit(m, &self.now, p).map(Thing::Song))
    }
    fn act(&mut self, t: Thing, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        match t {
            Thing::Year => {
                if let Some(w) = self.other_year() {
                    self.go(w, m, i, out);
                }
            }
            Thing::Month(n) => {
                let w = (self.aim().0, n);
                if self.months.contains(&w) {
                    self.go(w, m, i, out);
                }
            }
            Thing::Made(n) => {
                if let Some(n) = self.now.made.get(n) {
                    self.want = Some(Want::Page(made::page_of(n), Given::File(n.path())));
                }
            }
            Thing::Play | Thing::Song(_) => {
                let (ids, at) = self.now.from(if let Thing::Song(n) = t { n } else { 0 });
                if !ids.is_empty() {
                    out.push(Intent::PlaySide(ids, at));
                }
            }
            Thing::Tape => self.record(m),
            Thing::Count => {
                let on = !is_on(m.model);
                out.push(Intent::Keep(page::CHART, vec![on as u8 * ON]));
                self.tick = 0.0;
                self.noise.make(m, i, out, Sound::Pencil);
            }
        }
    }
    fn hands(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut press = core::mem::take(&mut self.press);
        let did = press.step(&self.hand.finger, |p| self.hit(m, p));
        self.press = press;
        let mut act = None;
        match did {
            kit::Did::Down(Thing::Play | Thing::Tape | Thing::Count) => self.noise.make(m, i, out, Sound::Rubber),
            kit::Did::Tap(Thing::Song(_)) if self.hand.finger.far > PUSHES => {}
            kit::Did::Tap(t) => act = Some(t),
            _ => {}
        }
        let moves = self.push(m);
        let (k, again) = (self.hand.keys.down, self.hand.keys.again);
        let by = again.has(Keys::RIGHT) as isize - again.has(Keys::LEFT) as isize;
        if let Some(w) = self.next(by).filter(|_| by != 0) {
            self.go(w, m, i, out);
        }
        if again.has(Keys::DOWN | Keys::UP) {
            let next = self.other(again.has(Keys::DOWN));
            if core::mem::replace(&mut self.chosen, next) != next {
                self.noise.make(m, i, out, Sound::Pencil);
            }
            if let Some(Pick::Song(n)) = next {
                let (y, h) = (n as f32 * sheet::high(m), sheet::high(m));
                self.now.roll.see(y, y + h, sheet::LONG, sheet::end(m, self.now.songs.len()));
            }
        }
        let any = self.now.ids.iter().any(Option::is_some);
        for (key, t) in [(Keys::A, Thing::Play), (Keys::Y, Thing::Tape), (Keys::X, Thing::Count)] {
            if !k.has(key) || act.is_some() {
                continue;
            }
            if let (Keys::A, Some(c)) = (key, self.chosen) {
                act = Some(match c {
                    Pick::Made(n) => Thing::Made(n),
                    Pick::Song(n) => Thing::Song(n),
                });
            } else if any || t == Thing::Count {
                self.press.push(t);
                act = Some(t);
            }
        }
        if let Some(t) = act {
            self.act(t, m, i, out);
        }
        self.back |= k.has(Keys::B);
        moves || self.hand.finger.phase != Phase::None && did != kit::Did::Nothing || k != Keys(0) || again != Keys(0)
    }
    /// The pen pushes the sheet up and down. True while it moves
    fn push(&mut self, m: &Moment) -> bool {
        let (f, o) = (&self.hand.finger, &mut self.now);
        let end = sheet::end(m, o.songs.len());
        match f.phase {
            Phase::Down if sheet::hit(m, o, f.at).is_some() => o.roll.down(f.at.1),
            Phase::Held if f.far > PUSHES => o.roll.hold(f.at.1, end),
            Phase::Up => {
                o.roll.let_go(if f.far > PUSHES { f.speed().1 } else { 0.0 });
            }
            _ => {}
        }
        // a pen that only lies on it moves nothing
        o.roll.step(m.dt, end) && !(f.phase == Phase::Held && f.far <= PUSHES)
    }
    fn year(&self, p: &mut Pen) {
        kit::paper(p, YEAR, Stock::White, Ruling::Plain, 0.0);
        let (year, month) = self.aim();
        if year == 0 {
            return;
        }
        let r = Rect::new(YEAR.x, YEAR.y, FIRST - YEAR.x, YEAR.h);
        p.t.label(p.l, Font::Body, r, Align::Middle, kit::INK, &format!("{year}"));
        p.l.rect(Rect::new(FIRST - 2.0, YEAR.y + 5.0, 1.0, YEAR.h - 10.0), kit::FAINT.fade(0.5), 0.0);
        for n in 1..=12u8 {
            let r = Rect::new(FIRST + CELL * (n - 1) as f32, YEAR.y, CELL, YEAR.h);
            let ink = if self.months.contains(&(year, n)) { kit::INK } else { kit::FAINT.fade(0.55) };
            p.t.label(p.l, Font::Body, r, Align::Middle, ink, &format!("{n}"));
            if n == month {
                kit::circle(p, Rect::new(r.x - 1.0, r.y + 3.0, r.w + 2.0, 22.0), n as u32, 1.0);
            }
        }
    }
    fn things(&self, p: &mut Pen, o: &Month, x: f32, now: bool) {
        let mut all = Vec::with_capacity(MADE);
        for (i, n) in o.made.iter().enumerate() {
            let mut w = way(i, o.made.len(), !o.songs.is_empty(), n);
            w.at.0 += x;
            w.rise = if now && self.press.held() == Some(Thing::Made(i)) { 0.5 } else { 0.0 };
            all.push((n, w));
        }
        made::lay_all(p, &all, &self.small);
        let chosen = if let Some(Pick::Made(c)) = self.chosen.filter(|_| now) { all.get(c) } else { None };
        if let Some(&(n, w)) = chosen {
            let (x, y) = made::size(n.kind);
            let (x, y) = (x * w.size + 16.0, y * w.size + 14.0);
            kit::circle_with(p, Rect::new(w.at.0 - x / 2.0, w.at.1 - y / 2.0, x, y), 3, 1.0, Rgba::hex(0xF3EAD6));
        }
    }
    /// The empty box, and its tick
    fn box_(&self, p: &mut Pen) {
        let on = is_on(p.m.model);
        let down = self.press.feel(Thing::Count).down;
        let r = COUNT.moved(0.0, if down { 1.0 } else { 0.0 });
        kit::paper(p, r, Stock::White, Ruling::Plain, 0.0);
        let (x, y) = (r.x + 9.0, r.y + 8.0);
        p.turn(2.0 * r.x + r.w);
        for (i, (a, b)) in [
            ((0.0, 0.0), (12.0, 0.5)),
            ((12.0, 0.0), (11.5, 12.0)),
            ((12.0, 12.0), (0.0, 11.5)),
            ((0.5, 12.0), (0.0, 0.0)),
        ]
        .into_iter()
        .enumerate()
        {
            kit::stroke(p, (x + a.0, y + a.1), (x + b.0, y + b.1), i as u32 + 2, 1.0, kit::PENCIL);
        }
        if on {
            let s = &table::TICK;
            let part = Sprite { w: libm::ceilf(s.w as f32 * self.tick) as u16, ..*s };
            p.l.sprite(&part, x + 1.0, y - 4.0, kit::RED, 0.0);
        }
        let text = Rect::new(r.x + 26.0, r.y, r.w - 26.0, r.h);
        // tr: key: counts what was heard this month
        let words = p.tr("들은 곡 세기", "Count plays");
        p.t.label(p.l, Font::Body, text, Align::Left, kit::INK, words);
        p.turn_back();
    }
}
impl Toy for Chart {
    fn group(&self) -> u16 {
        groups::CHART
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = !self.begun;
        if !core::mem::replace(&mut self.begun, true) {
            self.hand.ignore(i.now);
            self.names = Some(work::read(out, |card, _| all_months(card)));
            self.tick = 1.0;
        }
        self.hand.step(i);
        if let Some(all) = self.names.as_ref().and_then(|a| a.take()) {
            self.names = None;
            self.names_failed = all.is_err();
            if let Ok(months) = all {
                self.months = months;
            } else {
                self.again = Some(AGAIN);
            }
            // the month that runs is always there, also before something was heard
            let d = m.model.status().date;
            let today = (d.year, d.month);
            if d.year > 2000 && self.months.last().is_none_or(|&l| l < today) {
                self.months.push(today);
            }
            if self.now.when.0 == 0 {
                if let Some(&w) = self.months.last() {
                    self.ask(w, out);
                }
            }
            draw = true;
        }
        if let Some(ms) = &mut self.again {
            *ms = ms.saturating_sub(i.dt);
            if *ms == 0 {
                self.again = None;
                if self.now.failed || self.names_failed {
                    self.names = Some(work::read(out, |card, _| all_months(card)));
                }
                if self.load.is_none() {
                    self.now.made.iter().for_each(|n| self.small.again(&n.path()));
                    self.ask(self.now.when, out);
                }
            }
        }
        draw |= self.loaded(i.dt);
        draw |= self.hands(m, i, out);
        draw |= self.bar.step(m, &self.hand, out);
        self.back |= core::mem::take(&mut self.bar.back);
        draw |= self.now.find(m.model);
        self.small.want(self.now.made.iter().chain(self.old.iter().flat_map(|o| &o.made)), out);
        draw |= self.small.step();
        if self.slide != 0.0 {
            let mut left = self.slide.abs();
            kit::toward(&mut left, 0.0, m.dt, SLIDES);
            self.slide = left * self.slide.signum();
            if left == 0.0 {
                (self.slide, self.old) = (0.0, None);
            }
            draw = true;
        }
        if is_on(m.model) {
            draw |= kit::toward(&mut self.tick, 1.0, m.dt, 0.12);
        }
        draw | self.press.moves(m.dt)
    }
    fn rest(&self) -> u32 {
        // the search goes on with the next picture, and a new month comes in time also without its songs
        let seeks = self.now.looked < self.now.songs.len() || self.now.names < self.now.all;
        let load = self.load.as_ref().filter(|l| l.when != self.now.when).map(|l| PATIENCE.saturating_sub(l.ms));
        self.again.into_iter().chain(load).chain(seeks.then_some(0)).chain([self.bar.rest()]).min().unwrap_or(u32::MAX)
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        for o in core::iter::once(&self.now).chain(&self.old) {
            for a in (0..poster::ROWS).filter_map(|i| o.album(m, i)) {
                if !out.contains(&a) {
                    out.push(a);
                }
            }
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Top);
        let (new, old) = self.places(400.0);
        if let Some(o) = &self.old {
            poster::draw(p, o, old);
        }
        if self.now.when.0 > 0 {
            poster::draw(p, &self.now, new);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        let (new, old) = self.places(320.0);
        for (o, x, now) in self.old.iter().map(|o| (o, old, false)).chain([(&self.now, new, true)]) {
            // a month of which nothing is known has an empty sheet
            if (!o.songs.is_empty() || o.made.is_empty()) && o.when.0 > 0 {
                let line = if let Some(Pick::Song(n)) = self.chosen.filter(|_| now) { Some(n) } else { None };
                sheet::draw(p, o, x, line);
            }
            self.things(p, o, x, now);
            if o.failed || now && self.names_failed && o.songs.is_empty() && o.made.is_empty() {
                let s = p.tr("카드를 읽을 수 없음", "Can't read the card");
                p.t.label(p.l, Font::Body, sheet::lines(false).moved(x, 0.0), Align::Middle, kit::RED, s);
            }
        }
        self.year(p);
        let off = !self.now.ids.iter().any(Option::is_some);
        for (t, r, name) in
            // tr(To mixtape): key: makes a mixtape of these songs
            [
                (Thing::Play, PLAY, p.tr("틀기", "Play")),
                (Thing::Tape, TO_TAPE, p.tr("믹스테이프로", "To mixtape")),
            ]
        {
            kit::button(p, r, name, kit::Feel { off, ..self.press.feel(t) });
        }
        self.box_(p);
        self.bar.draw(p);
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.small.uploads(out);
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, _: Given) {
        // it may have been changed, or thrown away; what is new is on the card a moment later
        self.again = (self.now.when.0 > 0).then_some(SOON);
    }
    fn back(&self) -> bool {
        self.back
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        self.small.leave();
        self.names.take().iter().for_each(|a| a.stop());
        self.load.take().iter().for_each(|l| l.asked.stop());
    }
}
impl Chart {
    /// Where the new month and the old one are, on a screen of this width
    fn places(&self, wide: f32) -> (f32, f32) {
        let s = self.slide.abs();
        let left = 1.0 - kit::ease(1.0 - s);
        let side = self.slide.signum() * (wide + 12.0);
        (libm::roundf(side * left), libm::roundf(side * (left - 1.0)))
    }
}
