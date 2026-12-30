// SPDX-License-Identifier: GPL-3.0-only
//! Covers, on the side of the worker: the large one of a song, and the small ones of all albums with the file they are kept in.
use crate::drawn::Drawn;
use crate::trade::{Look, News, Sent};
use crate::worker::{room, Did, Job, Patience, Turn};
use alloc::{boxed::Box, string::String, sync::Arc, vec::Vec};
use ft_base::{room::copy, Error, Source};
use ft_image::{print, tile};
use ft_library::covers::{self, sources, Known, Seen, BYTES, SIZE};
use ft_library::Library;

/// The large cover, in points
const LARGE: usize = 256;
/// Tries before a cover counts as one that cannot be had
const TRIES: u32 = 3;
/// Covers are a convenience: so many bytes of the card are left to everybody else, and to the stars and lists of the owner.
const LEAVE: u64 = 32 << 20;
/// Writes between two looks at the free space
const LOOK_EVERY: u8 = 48;

/// Memory for reading a picture
pub(crate) fn limit(new: bool) -> usize {
    if new {
        12 << 20
    } else {
        4 << 20
    }
}

pub struct Large {
    limit: usize,
    now: Option<(u64, covers::Look)>,
    sent: Sent<u64>,
    patience: Patience,
}
impl Large {
    pub fn new(new: bool) -> Large {
        Large { limit: limit(new), now: None, sent: Sent::default(), patience: Patience::default() }
    }
}
impl Job for Large {
    fn step(&mut self, t: &mut Turn) -> Did {
        let known = |p: &&crate::trade::Piece| p.place.len > 0 || p.album.is_some() || p.drawn.is_some();
        let Some(p) = t.wants.pics.iter().filter(known).find(|p| !self.sent.has(t.wants, &p.key)) else {
            self.now = None;
            return Did::Nothing;
        };
        let side = if p.preview { SIZE } else { LARGE };
        if self.now.as_ref().is_none_or(|n| n.0 != p.key) {
            let beside = p.album.map_or(Vec::new(), |a| sources(&t.lib, a, t.os.card()));
            let mut look = covers::Look::new(&t.lib, beside, side as u16, self.limit);
            if p.place.len > 0 {
                look = look.first(String::from(&*p.path), Some(p.place));
            }
            if let Some(path) = &p.drawn {
                look = look.first(path.clone(), None);
            }
            self.now = Some((p.key, look));
            self.patience = Patience::default();
        }
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        if !t.may_read() {
            return Did::HELD;
        }
        let Some((key, look)) = &mut self.now else { return Did::Nothing };
        let picture = match look.step(t.os.card()) {
            Ok(Seen::Working) => return Did::Something,
            Ok(Seen::Picture(p)) => Some(p),
            Ok(Seen::Nothing) => None,
            Err(e) => {
                t.trouble("large cover", e);
                self.patience.failed(t.now);
                if self.patience.fails < TRIES {
                    return Did::Something;
                }
                None
            }
        };
        let ready = |mut p| print::crisp(&mut p).and_then(|_| tile::rgb565(&p, side));
        let tiles = picture.and_then(|p| ready(p).ok()).map(Arc::new);
        t.out.tell(if p.preview { News::Preview(*key, tiles) } else { News::Pic(*key, tiles) });
        self.sent.add(t.out, *key);
        self.now = None;
        Did::Something
    }
}

/// A small cover that is being made
struct Making {
    album: u32,
    key: u64,
    look: covers::Look,
}
pub struct Small {
    limit: usize,
    making: Option<Making>,
    sent: Sent<u32>,
    /// The file of covers, open as long as nothing is written into it
    file: Option<Box<dyn Source>>,
    patience: Patience,
    /// The same for writing: a card that is full or locked is still good for showing covers.
    writing: Patience,
    /// Writes until the next look at the free space
    unlooked: u8,
    /// Covers that were made wait for the card, and there is no room for more.
    full: bool,
    /// The library that `next` belongs to, and the next album to look at when there is nothing else to do
    lib: Arc<Library>,
    drawn: Arc<Drawn>,
    next: u32,
}
impl Job for Small {
    /// What the screens want, and putting onto the card what was made
    fn step(&mut self, t: &mut Turn) -> Did {
        match t.wants.covers.iter().copied().find(|a| !self.sent.has(t.wants, a)) {
            Some(album) => self.bring(album, true, t),
            None => self.write(t),
        }
    }
}
impl Small {
    pub fn new(new: bool) -> Small {
        Small {
            limit: limit(new),
            making: None,
            sent: Sent::default(),
            file: None,
            patience: Patience::default(),
            writing: Patience::default(),
            unlooked: 0,
            full: false,
            lib: Arc::new(Library::empty()),
            drawn: Arc::default(),
            next: 0,
        }
    }
    /// Makes the covers that nobody has asked for yet, album by album.
    pub fn fill(&mut self, t: &mut Turn) -> Did {
        if !Arc::ptr_eq(&self.lib, &t.lib) || !Arc::ptr_eq(&self.drawn, &t.drawn) {
            (self.lib, self.drawn, self.next) = (t.lib.clone(), t.drawn.clone(), 0);
        }
        let Some(covers) = t.covers.as_ref().filter(|c| !c.full() && !self.full) else { return Did::Nothing };
        while self.next < t.lib.albums() as u32 {
            let key = t.drawn.key(&t.lib, self.next);
            if covers.known(key) == Known::No && covers.waiting(key).is_none() {
                return self.bring(self.next, false, t);
            }
            self.next += 1;
        }
        Did::Nothing
    }
    /// One step on the way to the cover of an album.
    fn bring(&mut self, album: u32, wanted: bool, t: &mut Turn) -> Did {
        let may = t.may_read();
        let Some(covers) = t.covers.as_mut() else { return Did::Nothing };
        let key = t.drawn.key(&t.lib, album);
        if self.making.as_ref().is_some_and(|m| (m.album, m.key) != (album, key)) {
            self.making = None;
        }
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        if !may {
            return Did::HELD;
        }
        if self.making.is_none() {
            match covers.known(key) {
                Known::None => return self.tell(album, Look::Nothing, None, t),
                Known::Yes(place, two) => {
                    let mut px = room(BYTES, 0).ok_or(Error::NoMemory);
                    let read = px.as_mut().map_err(|e| *e).and_then(|px| {
                        if self.file.is_none() {
                            self.file = Some(t.os.card().open(covers.file())?);
                        }
                        self.file.as_mut().map_or(Err(Error::Missing), |f| covers.read_from(f, place, px))
                    });
                    match (read, px) {
                        (Ok(()), Ok(px)) => return self.tell(album, Look::Known(two), Some(px), t),
                        (Err(e @ (Error::Io(_) | Error::NoMemory)), _) => return self.failed(album, e, t),
                        // damaged: it will be made again
                        _ => covers.forget(key),
                    }
                    return Did::Something;
                }
                Known::No => {}
            }
            if let Some((px, two)) = covers.waiting(key) {
                return match copy(px) {
                    Ok(px) => self.tell(album, Look::Known(two), Some(px), t),
                    Err(e) => self.failed(album, e, t),
                };
            }
        }
        let new = || {
            let look = covers::Look::new(&t.lib, sources(&t.lib, album, t.os.card()), SIZE as u16, self.limit);
            let look = match t.drawn.album(&t.lib, album) {
                Some(path) => look.first(path, None),
                None => look,
            };
            Making { album, key, look }
        };
        let making = self.making.get_or_insert_with(new);
        match making.look.step(t.os.card()) {
            Ok(Seen::Working) => Did::Something,
            Ok(Seen::Picture(p)) => {
                let made = covers::small(p).and_then(|(px, two)| Ok((wanted.then(|| copy(&px)).transpose()?, px, two)));
                let (kept, px, two) = match made {
                    Ok(m) => m,
                    Err(e) => return self.failed(album, e, t),
                };
                // without room this one has to be made again another day
                self.full = covers.begin(making.key, px, two).is_err();
                self.tell(album, Look::Known(two), kept, t)
            }
            Ok(Seen::Nothing) => {
                covers.nothing(making.key);
                self.tell(album, Look::Nothing, None, t)
            }
            Err(e) => self.failed(album, e, t),
        }
    }
    fn tell(&mut self, album: u32, look: Look, px: Option<Vec<u8>>, t: &mut Turn) -> Did {
        self.making = None;
        self.patience = Patience::default();
        t.out.tell(News::Cover(album, look, px.map(Arc::new)));
        self.sent.add(t.out, album);
        Did::Something
    }
    /// The card or the memory failed, which says nothing about the picture.
    fn failed(&mut self, album: u32, e: Error, t: &mut Turn) -> Did {
        t.trouble("cover", e);
        (self.making, self.file) = (None, None);
        self.patience.failed(t.now);
        if self.patience.fails >= TRIES {
            // a bad place on the card: the other covers shall not wait for this one, which is looked for again after the next start
            self.next += (album == self.next) as u32;
            return self.tell(album, Look::Nothing, None, t);
        }
        Did::Something
    }
    fn write(&mut self, t: &mut Turn) -> Did {
        let may = t.may_write();
        let Some(covers) = t.covers.as_mut().filter(|c| !c.idle()) else { return Did::Nothing };
        if let Some(ms) = self.writing.left(t.now) {
            return Did::Later(ms);
        }
        if !may {
            return Did::Later(500);
        }
        if self.unlooked == 0 {
            if t.os.card().free().is_ok_and(|n| n < LEAVE) {
                self.writing.failed(t.now);
            } else {
                self.unlooked = LOOK_EVERY;
            }
            // that took a while: the next step asks again whether the card is free
            return Did::Something;
        }
        self.unlooked -= 1;
        self.file = None;
        match covers.step(t.os.card()) {
            Ok(_) => {
                (self.full, self.writing) = (false, Patience::default());
                // The last piece also used this turn.
                Did::Something
            }
            Err(e) => {
                t.trouble("covers", e);
                self.writing.failed(t.now);
                Did::Something
            }
        }
    }
}
