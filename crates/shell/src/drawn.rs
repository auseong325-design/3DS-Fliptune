// SPDX-License-Identifier: GPL-3.0-only
//! Covers that somebody has drawn for a song or for an album (`ft_table::paint`). They go before every other picture of it. And the
//! sticky notes, for the player: which ones stick to the song that plays is known without asking the card again.
use crate::trade::News;
use crate::worker::{Did, Job, Patience, Turn};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::{Error, Files, Res};
use ft_drawer::store::{self, Kind, Note, Pin};
use ft_library::{covers, mark, Library};

/// Tries before a drawer that cannot be read is left alone until something is drawn again
const TRIES: u32 = 3;

#[derive(Clone, Debug, PartialEq)]
struct Own {
    note: Note,
    /// Another number for another picture, also in a file of the same name. Never 0.
    stamp: u64,
}
impl AsRef<Note> for Own {
    fn as_ref(&self) -> &Note {
        &self.note
    }
}
impl Own {
    fn new(files: &dyn Files, note: Note) -> Res<Own> {
        let path = note.path();
        let mut file = files.open(&path)?;
        let long = file.len();
        // a .png ends with the sum over its points and the piece that says that it is over
        let mut end = [0; 16];
        file.read_full(long.checked_sub(16).ok_or(Error::Short)?, &mut end)?;
        let [a, b] = [&end[..8], &end[8..]].map(|e| u64::from_le_bytes(e.try_into().unwrap_or_default()));
        Ok(Own { note, stamp: (mark(&path) ^ long.rotate_left(40) ^ a ^ b.rotate_left(17)).max(1) })
    }
}
/// All of them, as both threads know them
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    covers: Vec<Own>,
    pub notes: Vec<Arc<Note>>,
    /// Every month has been read once.
    pub known: bool,
}
/// What one month has of them
#[derive(Default, PartialEq)]
struct Month {
    covers: Vec<Own>,
    notes: Vec<Arc<Note>>,
}
impl Drawn {
    /// The cover of a song: its own, or that of its album. Its path and its stamp
    pub fn song(&self, lib: &Library, song: &store::Song, album: Option<u32>) -> Option<(String, u64)> {
        let own = store::cover_of_song(&self.covers, song).or_else(|| self.of(lib, album?))?;
        Some((own.note.path(), own.stamp))
    }
    pub fn album(&self, lib: &Library, album: u32) -> Option<String> {
        self.of(lib, album).map(|o| o.note.path())
    }
    fn of(&self, lib: &Library, album: u32) -> Option<&Own> {
        if self.covers.is_empty() {
            return None;
        }
        let a = lib.album(album);
        store::cover_of_album(&self.covers, a.name, &|path| {
            a.songs.iter().any(|&s| store::same(lib.folder(lib.song(s).folder).path, path))
        })
    }
    fn stamp(&self, lib: &Library, album: u32) -> u64 {
        self.of(lib, album).map_or(0, |o| o.stamp)
    }
    /// The number under which the picture of an album is kept (`ft_library::covers::key`), another one with another drawing
    pub fn key(&self, lib: &Library, album: u32) -> u64 {
        covers::key(lib, album) ^ self.stamp(lib, album)
    }
}

/// On the side of the worker: looks for them in the drawer. What was known of that last time comes at once, then every month is
/// read, and again after a drawing was saved or thrown away.
#[derive(Default)]
pub struct Drawings {
    pub now: Arc<Drawn>,
    months: Vec<(String, Month)>,
    begun: bool,
    /// `store::drawings` when the months were read last
    seen: Option<u32>,
    /// Names of all months, those that are still to be read
    going: Option<(u32, Vec<String>, usize)>,
    patience: Patience,
}
impl Job for Drawings {
    fn step(&mut self, t: &mut Turn) -> Did {
        if t.torn {
            return Did::HELD;
        }
        if !self.begun {
            if !t.may_read() {
                return Did::HELD;
            }
            self.begun = true;
            let files = t.os.card();
            let known =
                store::known(files).into_iter().filter_map(|(m, notes)| Some((m, month_of(files, notes).ok()?)));
            self.months = known.collect();
            self.tell(t);
            return Did::Something;
        }
        if self.seen.is_some_and(|n| n != store::drawings()) {
            return self.read(t);
        }
        Did::Nothing
    }
}
impl Drawings {
    /// The rest, when there is nothing else to do
    pub fn check(&mut self, t: &mut Turn) -> Did {
        if self.begun && self.seen.is_none() && !t.torn {
            return self.read(t);
        }
        Did::Nothing
    }
    /// This is another card.
    pub fn moved(&mut self) {
        *self = Drawings { now: self.now.clone(), ..Drawings::default() };
    }
    /// One month
    fn read(&mut self, t: &mut Turn) -> Did {
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        if !t.may_read() {
            return Did::HELD;
        }
        match self.month(t.os.card()) {
            Ok(changed) => {
                self.patience = Patience::default();
                if changed {
                    self.tell(t);
                }
            }
            Err(e) => {
                t.trouble("drawn covers", e);
                self.going = None;
                self.patience.failed(t.now);
                if self.patience.fails >= TRIES {
                    (self.seen, self.patience) = (Some(store::drawings()), Patience::default());
                }
            }
        }
        Did::Something
    }
    fn month(&mut self, files: &dyn Files) -> Res<bool> {
        let now = store::drawings();
        // something was drawn meanwhile: from the beginning, the newest month first
        let going = self.going.take().filter(|g| g.0 == now);
        let (of, names, i) = match going {
            Some(g) => g,
            None => (now, store::months(files)?, 0),
        };
        let Some(name) = names.get(i) else {
            let before = self.months.len();
            self.months.retain(|m| names.contains(&m.0));
            let first = self.seen.replace(of).is_none();
            return Ok(first || self.months.len() != before);
        };
        let new = month_of(files, store::list(files, name)?)?;
        let old = self.months.iter_mut().find(|m| m.0 == *name);
        let changed = match old {
            Some(m) if m.1 == new => false,
            Some(m) => {
                m.1 = new;
                true
            }
            None if new == Month::default() => false,
            None => {
                self.months.push((name.clone(), new));
                true
            }
        };
        self.going = Some((of, names, i + 1));
        Ok(changed)
    }
    fn tell(&mut self, t: &mut Turn) {
        let mut all: Vec<Own> = self.months.iter().flat_map(|m| m.1.covers.iter().cloned()).collect();
        // of two for the same song the newest counts
        all.sort_by_key(|o| core::cmp::Reverse(o.note.date.seconds()));
        let new = Arc::new(Drawn {
            covers: all,
            notes: self.months.iter().flat_map(|m| m.1.notes.iter().cloned()).collect(),
            known: self.seen.is_some(),
        });
        if new == self.now {
            return;
        }
        let other = |a: &u32| new.stamp(&t.lib, *a) != self.now.stamp(&t.lib, *a);
        let albums = (0..t.lib.albums() as u32).filter(other).collect();
        t.out.tell(News::Drawn(new.clone(), albums));
        self.now = new;
    }
}
fn month_of(files: &dyn Files, notes: Vec<Note>) -> Res<Month> {
    let (stuck, others): (Vec<_>, Vec<_>) =
        notes.into_iter().filter(|n| !n.trash()).partition(|n| n.kind == Kind::Sticky && n.pin == Pin::Song);
    let drawn = others.into_iter().filter(|n| n.pin == Pin::Cover);
    // one that is damaged or gone is none; a card that does not answer says nothing
    let covers = drawn.map(|n| Own::new(files, n)).filter(|o| !matches!(o, Err(Error::Missing | Error::Short)));
    Ok(Month { covers: covers.collect::<Res<_>>()?, notes: stuck.into_iter().map(Arc::new).collect() })
}
