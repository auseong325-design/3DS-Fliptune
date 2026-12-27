// SPDX-License-Identifier: MIT
//! What stands on the upper screen when nobody touches the console: one thing on a table at night, in the room and the colours
//! of the theme in use, and the song that plays. The lower screen is dark meanwhile.
//!
//! They are drawn when something on them has changed: a minute, a second, a drop. Only the record and the cassette move while
//! music plays, 30 pictures a second, and a leaf of the clock while it falls.
use super::{crates::Dress, Moment};
use crate::{
    art::SAVERS,
    kit,
    model::{Cover, Intent, Intents, Model, Now, Playing},
    toy::drawer,
    words::Words,
};
use alloc::{boxed::Box, string::String};
use ft_base::Date;
use ft_draw::{List, Rgba, Tex, Type};

mod card;
mod flip;
mod night;
mod paint;
mod record;
mod sky;
mod stars;
mod tape;
#[cfg(test)]
mod tests;
mod wall;
mod water;

pub use paint::Paint;
use paint::{Change, Pen};

/// The savers by the number of `Setting::Saver`; 0 is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Clock,
    Song,
    Analog,
    Record,
    Night,
    Cassette,
    /// The water clock while the music is going to stop by itself, otherwise `Clock`
    Water,
}
impl Kind {
    pub const ALL: [Kind; 7] =
        [Kind::Clock, Kind::Song, Kind::Analog, Kind::Record, Kind::Night, Kind::Cassette, Kind::Water];
    pub fn of(setting: i32) -> Option<Kind> {
        Kind::ALL.get((setting as usize).wrapping_sub(1)).copied()
    }
    /// The water clock runs only while the music is going to stop by itself.
    pub fn fitting(self, m: &dyn Model) -> Kind {
        let s = m.status();
        if self == Kind::Water && s.sleep.is_none() && !s.after_song {
            Kind::Clock
        } else {
            self
        }
    }
    /// Its pictures are in memory
    pub fn ready(self, m: &dyn Model) -> bool {
        m.ready(SAVERS) && (self != Kind::Cassette || m.ready(drawer::GROUP))
    }
}

/// What a saver does. `step` gets whole seconds of the clock, so a picture never depends on how often it was drawn.
trait Thing: Send {
    /// Moves on; true when the picture is another one.
    fn step(&mut self, m: &Moment, now: &Tick, out: &mut Intents) -> bool;
    /// Something moves right now: the next picture is wanted soon
    fn moving(&self) -> bool {
        false
    }
    /// Milliseconds until the next picture, for what does not follow the seconds of the clock
    fn rest(&self) -> u32 {
        u32::MAX
    }
    fn draw(&mut self, p: &mut Pen);
    /// The hand moves the water to so many minutes; `None`: it has let go
    fn pour(&mut self, _minutes: Option<u16>) {}
}
/// The time on the wall, as the savers see it
struct Tick {
    date: Date,
    /// Seconds since the last step, however long the console has rested. `Moment::dt` is at most 0.1, for what moves.
    past: f32,
    /// Between ten at night and seven in the morning nothing makes a sound by itself
    quiet: bool,
}
/// The words that a saver writes about a song
#[derive(Clone, Default, PartialEq)]
struct Told {
    id: u32,
    title: String,
    artist: String,
    album: String,
    len_ms: u32,
}
impl Told {
    fn of(n: &Now) -> Told {
        Told { id: n.id, title: n.title.into(), artist: n.artist.into(), album: n.album_name.into(), len_ms: n.len_ms }
    }
    /// The names come from the memory of the library: a song may get its names later.
    fn is(&self, n: &Now) -> bool {
        (self.id, self.len_ms) == (n.id, n.len_ms)
            && (&*self.title, &*self.artist, &*self.album) == (n.title, n.artist, n.album_name)
    }
}

pub struct Saver {
    kind: Kind,
    thing: Box<dyn Thing>,
    date: Option<Date>,
    /// Milliseconds since the second changed
    since: u32,
    /// Seconds since it appeared
    age: f32,
    playing: Playing,
    /// What it tells about the song, what it told before, how long the song had been going then, how far they have changed over
    now: Told,
    before: Told,
    ms: [u32; 2],
    told: f32,
    /// The same for the cover, which may come later than the names. `album` is the one whose large cover is on the chip
    face: Change,
    album: Option<Option<u32>>,
    /// Seconds for which the cover of the next song has been on its way
    late: Option<f32>,
    due: f32,
}
/// The scene before goes dark, then the saver comes up out of the dark. Seconds, both together
pub const COMING: f32 = 0.55;
pub const DARK: f32 = 0.22;
/// Seconds in which another song takes the place of the one before, and between two pictures meanwhile
const CHANGE: f32 = 0.35;
const FRAME: f32 = 1.0 / 30.0;
/// The old cover stays so long when the new one is still being read: nothing else shows for a moment between the two.
const LATE: f32 = 0.8;

impl Saver {
    pub fn new(kind: Kind) -> Saver {
        let thing: Box<dyn Thing> = match kind {
            Kind::Song => Box::new(card::Card::default()),
            Kind::Analog => Box::new(wall::Wall::default()),
            Kind::Record => Box::new(record::Record::default()),
            Kind::Cassette => Box::new(tape::Recorder::default()),
            Kind::Night => Box::new(night::Night::default()),
            Kind::Water => Box::new(water::Water::default()),
            Kind::Clock => Box::new(flip::Flip::default()),
        };
        Saver {
            kind,
            thing,
            date: None,
            since: 0,
            age: 0.0,
            playing: Playing::Nothing,
            now: Told::default(),
            before: Told::default(),
            ms: [0; 2],
            told: 1.0,
            face: Change::default(),
            album: None,
            late: None,
            due: 0.0,
        }
    }
    /// Without coming up: it takes the place of another picture
    pub fn shown(kind: Kind) -> Saver {
        Saver { age: COMING, ..Saver::new(kind) }
    }
    /// The hand moves the water of the water clock; `None`: it has let go
    pub fn pour(&mut self, minutes: Option<u16>) {
        self.thing.pour(minutes);
    }
    pub fn kind(&self) -> Kind {
        self.kind
    }
    /// Moves on. False: the picture is the same as before and need not be drawn.
    /// `ms`: since the last step, however long the console has rested
    pub fn step(&mut self, m: &Moment, ms: u32, out: &mut Intents) -> bool {
        let date = m.model.status().date;
        let first = self.date.is_none();
        self.since = self.since.saturating_add(ms);
        if self.date != Some(date) {
            self.since = 0;
            self.date = Some(date);
        }
        let coming = self.age < COMING;
        self.age += m.dt;
        let quiet = date.hour >= 22 || date.hour < 7;
        let new = self.thing.step(m, &Tick { date, past: ms as f32 / 1000.0, quiet }, out);
        let n = m.model.now();
        let state = core::mem::replace(&mut self.playing, n.state) != n.state;
        let other = self.song(m.model, &n, first, ms);
        let changes =
            kit::toward(&mut self.told, 1.0, m.dt, CHANGE) | kit::toward(&mut self.face.seen, 1.0, m.dt, CHANGE);
        self.due += m.dt;
        if new || state || coming || other || changes && (self.due >= FRAME - 0.004 || !self.changes()) {
            self.due = 0.0;
            return true;
        }
        false
    }
    /// Another song still takes the place of the one before.
    fn changes(&self) -> bool {
        self.told < 1.0 || self.face.seen < 1.0
    }
    /// Notices another song, and its cover.
    fn song(&mut self, m: &dyn Model, n: &Now, first: bool, ms: u32) -> bool {
        let other = !self.now.is(n);
        if other {
            self.before = core::mem::replace(&mut self.now, Told::of(n));
            (self.ms, self.told) = ([self.ms[1], n.ms], first as u8 as f32);
        }
        self.ms[1] = n.ms;
        let album = n.cover.then_some(n.album);
        let coming = || n.album.and_then(|a| m.album(a)).is_some_and(|a| !matches!(a.cover, Cover::None { .. }));
        if album.is_none() && self.album.is_some() && n.state != Playing::Nothing && coming() {
            let late = self.late.unwrap_or(0.0) + ms as f32 / 1000.0;
            self.late = Some(late);
            if late < LATE {
                return other;
            }
        }
        let late = self.late.take().is_some();
        let was = core::mem::replace(&mut self.album, album);
        // the shell has moved the old cover aside when there is another one
        let aside = was.is_some() && album.is_some() && (was != album || late);
        let to = n.cover.then_some(Tex::COVER);
        if !aside && to == self.face.to {
            return other;
        }
        let from = if aside { Some(Tex::COVER_OLD) } else { self.face.to };
        self.face = Change { from, to, seen: first as u8 as f32 };
        true
    }
    /// How much of the scene before still shows, 1 to 0. While it is above 0 the scene is drawn with `veil` over it, then
    /// the saver.
    pub fn before(&self) -> f32 {
        (1.0 - self.age / DARK).max(0.0)
    }
    /// Milliseconds until something can change by itself
    pub fn rest(&self) -> u32 {
        if self.age < COMING || self.changes() || self.thing.moving() {
            return 0;
        }
        // a cover that does not come is given up
        let late = self.late.map_or(u32::MAX, |t| ((LATE - t).max(0.0) * 1000.0) as u32);
        // a little before the next second begins, then look at every frame
        self.thing.rest().min(late).min(975u32.saturating_sub(self.since))
    }
    pub fn draw(&mut self, m: &Moment, dress: &Dress, words: &'static Words, l: &mut List, t: &mut Type) {
        self.thing.draw(&mut Pen {
            l,
            t,
            m,
            dress,
            words,
            paint: Paint::of(dress),
            date: self.date.unwrap_or_default(),
            now: m.model.now(),
            before: (self.told < 1.0).then_some(Now {
                title: &self.before.title,
                artist: &self.before.artist,
                album_name: &self.before.album,
                len_ms: self.before.len_ms,
                ms: self.ms[0],
                ..Now::default()
            }),
            told: self.told,
            face: self.face,
        });
        veil(l, 1.0 - (self.age - DARK) / (COMING - DARK));
    }
}
/// Darkens what was drawn so far
pub fn veil(l: &mut List, dark: f32) {
    if dark > 0.0 {
        l.clip(None);
        l.rect(ft_draw::Rect::new(-8.0, 0.0, 416.0, 240.0), Rgba::BLACK.fade(dark), 0.0);
    }
}
/// A sound at the loudness that fits a night. `speed`: 1 is as it was recorded
fn sound(out: &mut Intents, number: u16, loud: f32, speed: f32, quiet: bool) {
    if !quiet {
        out.push(Intent::Sound(number, loud, 0.0, speed));
    }
}
