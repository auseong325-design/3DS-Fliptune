// SPDX-License-Identifier: MIT
//! Where the owner is, over a restart and over a change of the library. Numbers of albums, shelves and rows are different after
//! that, names are not: what is written down has a mark beside every number, made of the name, and is looked up again.
use crate::{
    kit::Print,
    model::{Bookmark, Kind, Model, Shelf, OWN},
    screens::{Rows, Screens},
    sheets,
    skin::Page,
    toy::Given,
};
use alloc::vec::Vec;
use ft_base::{Error, Rd, Res, Wr};

const VERSION: u8 = 1;
/// Rows looked at on each side of the old place
const FAR: u32 = 4000;
const PAGES: [Page; 9] = [
    Page::Play,
    Page::Shelf,
    Page::Queue,
    Page::Search,
    Page::Drawer,
    Page::Settings,
    Page::Lyrics,
    Page::Equalizer,
    Page::Wheel,
];
const NONE: u8 = 255;

#[derive(Clone, Copy, Debug, Default)]
pub struct Place {
    /// Marks of the record in front, of the open shelf and of the chosen row
    marks: [u32; 3],
    /// The same three places, independent of displayed titles and sort order.
    keys: [Option<Bookmark>; 3],
    front: u32,
    /// What the chosen row shows
    kind: Option<Kind>,
    /// To be found again: by the marks after a restart, by its new number after a change of the library
    lost: Option<Lost>,
}
#[derive(Clone, Copy, Debug)]
enum Lost {
    Marks { shelf: Shelf, chosen: u32, top: u32 },
    Row(Kind),
}
fn mark(m: &dyn Model, s: Shelf, i: u32) -> u32 {
    m.row(s, i).map_or(0, |r| Print::default().s(r.name).s(r.note).0)
}
/// The row with this mark that is nearest to the old place. Without a mark nothing was there, and nothing is looked for: it would
/// be 8000 rows in one frame.
fn near(m: &dyn Model, s: Shelf, at: u32, wanted: u32) -> Option<u32> {
    if wanted == 0 {
        return None;
    }
    let n = m.rows(s);
    let is = |&i: &u32| i < n && mark(m, s, i) == wanted;
    let at = at.min(n);
    (0..=FAR.min(n)).find_map(|d| [at + d, at.wrapping_sub(d)].into_iter().find(is))
}
/// How the kinds of shelves are written, in the order of `sheets::SHELVES`: genres came later than the others.
const SHELVES: [u8; 8] = [0, 1, 2, 7, 3, 4, 5, 6];
/// The shelf a single one stands in, and its number there
fn outer(s: Shelf) -> Option<(Shelf, u32)> {
    match s {
        Shelf::Artist(i) => Some((Shelf::Artists, i)),
        Shelf::Genre(i) => Some((Shelf::Genres, i)),
        Shelf::List(i) => Some((Shelf::Lists, i)),
        _ => None,
    }
}
/// Which artist, genre, folder or list a shelf is, from 1 on; 0 for all others
pub fn inner(s: Shelf) -> u32 {
    match s {
        Shelf::Artist(i) | Shelf::Genre(i) | Shelf::Folder(i) | Shelf::List(i) => i + 1,
        _ => 0,
    }
}
fn inside(s: Shelf) -> Option<Kind> {
    Some(match s {
        Shelf::Artist(i) => Kind::Artist(i),
        Shelf::Genre(i) => Kind::Genre(i),
        Shelf::Folder(i) => Kind::Folder(i),
        Shelf::List(i) => Kind::List(i),
        _ => return None,
    })
}
/// Check the old slot before asking for a reverse lookup. No full scan on a normal restart.
fn locate(m: &dyn Model, old: Kind, key: Bookmark) -> Option<Kind> {
    if m.bookmark(old) == Some(key) {
        Some(old)
    } else {
        m.locate(key)
    }
}
// Optional suffix after the last v1 field. Earlier readers stop at the equalizer.
fn write_key(w: &mut Wr, key: Option<Bookmark>) {
    let (tag, id) = match key {
        None => {
            w.u8(0);
            return;
        }
        Some(Bookmark::Song(id)) => (1, id),
        Some(Bookmark::Album(id)) => (2, id),
        Some(Bookmark::Artist(id)) => (3, id),
        Some(Bookmark::Genre(id)) => (4, id),
        Some(Bookmark::Folder(id)) => (5, id),
        Some(Bookmark::List(id)) => (6, id),
    };
    w.u8(tag).u64(id);
}
fn read_key(r: &mut Rd) -> Res<Option<Bookmark>> {
    Ok(Some(match r.u8()? {
        0 => return Ok(None),
        1 => Bookmark::Song(r.u64le()?),
        2 => Bookmark::Album(r.u64le()?),
        3 => Bookmark::Artist(r.u64le()?),
        4 => Bookmark::Genre(r.u64le()?),
        5 => Bookmark::Folder(r.u64le()?),
        6 => Bookmark::List(r.u64le()?),
        _ => return Err(Error::Unsupported("bookmark")),
    }))
}
/// After the final write of a playlist, follow its actual name in the open
/// shelf and in the highlighted row. Old saves without bookmarks need no work.
pub fn follow_lists(data: &mut [u8], moved: &dyn Fn(u64) -> u64) {
    fn positions(data: &[u8]) -> Res<[Option<(usize, u64)>; 3]> {
        let mut r = Rd::new(data);
        if r.u8()? != VERSION {
            return Ok([None; 3]);
        }
        // Page and shelf, inner row, selection, top, front, three captions,
        // keyboard, settings section, drawer, then the typed text.
        r.skip(2 + 7 * 4 + 3)?;
        let text = r.u32le()?;
        r.skip(text as usize)?;
        r.skip(1)?; // equalizer
        if r.u8()? != 1 {
            return Ok([None; 3]);
        }
        let mut found = [None; 3];
        for pos in &mut found {
            if let Some(Bookmark::List(id)) = read_key(&mut r)? {
                *pos = Some((r.at - 8, id));
            }
        }
        Ok(found)
    }
    if let Ok(found) = positions(data) {
        for (at, id) in found.into_iter().flatten() {
            data[at..at + 8].copy_from_slice(&moved(id).to_le_bytes());
        }
    }
}

impl Place {
    /// Takes down where the screens are now.
    pub fn keep(&mut self, s: &Screens, m: &dyn Model) {
        if self.lost.is_some() {
            return;
        }
        self.front = s.crates.front();
        self.marks = [mark(m, Shelf::Albums, self.front), outer(s.shelf).map_or(0, |(o, i)| mark(m, o, i)), 0];
        self.keys = [m.bookmark(Kind::Album(self.front)), inside(s.shelf).and_then(|k| m.bookmark(k)), None];
        self.kind = None;
        if let Some((shelf, chosen, _)) = s.place() {
            let row = chosen.checked_sub(Rows::new(m, shelf).ups());
            if let Some(r) = row.and_then(|i| m.row(shelf, i)) {
                self.marks[2] = Print::default().s(r.name).s(r.note).0;
                self.kind = Some(r.kind);
                self.keys[2] = m.bookmark(r.kind);
            }
        }
    }
    /// The model has changed. Finds again what was lost, as soon as the library is there.
    pub fn find(&mut self, s: &mut Screens, m: &dyn Model) {
        let Some(lost) = self.lost else { return };
        // Short tracks and duplicates may only be visible in Folders.
        if m.rows(Shelf::Songs) == 0 && m.rows(Shelf::Folder(0)) == 0 {
            return;
        }
        if let Lost::Marks { shelf, .. } = lost {
            if shelf != s.shelf {
                // The owner has already opened another shelf.
                self.lost = None;
                return;
            }
            if matches!(shelf, Shelf::Lists | Shelf::List(_)) && !m.makes_lists() {
                return;
            }
        }
        self.lost = None;
        if let Lost::Marks { .. } = lost {
            let [front, shelf, _] = self.marks;
            let front = match self.keys[0] {
                Some(key) => match locate(m, Kind::Album(self.front), key) {
                    Some(Kind::Album(i)) => i,
                    _ => self.front,
                },
                None => near(m, Shelf::Albums, self.front, front).unwrap_or(self.front),
            }
            .min(m.rows(Shelf::Albums).saturating_sub(1));
            s.crates.put(front);
            let active = s.shelf;
            let parent = match (inside(active), self.keys[1]) {
                (Some(old), Some(key)) => match (active, locate(m, old, key)) {
                    (Shelf::Folder(_), Some(Kind::Folder(i))) => Some(Shelf::Folder(i)),
                    (Shelf::Artist(_), Some(Kind::Artist(i))) => Some(Shelf::Artist(i)),
                    (Shelf::Genre(_), Some(Kind::Genre(i))) => Some(Shelf::Genre(i)),
                    (Shelf::List(_), Some(Kind::List(i))) => Some(Shelf::List(i)),
                    _ => None,
                },
                _ => {
                    let one = outer(active).and_then(|(o, i)| near(m, o, i, shelf));
                    match active {
                        Shelf::Artist(_) => one.map(Shelf::Artist),
                        Shelf::Genre(_) => one.map(Shelf::Genre),
                        Shelf::List(_) => one.map(Shelf::List),
                        Shelf::Folder(i) if i > 0 && m.up(active).is_none() => None,
                        _ => Some(active),
                    }
                }
            };
            s.renumber(&|s| match s {
                Shelf::Album(_) => Some(Shelf::Album(front)),
                _ if s == active => parent,
                _ => Some(s),
            });
            if parent.is_none() {
                return;
            }
        }
        let Some((shelf, chosen, top)) = s.place() else { return };
        let ups = Rows::new(m, shelf).ups();
        let (row, chosen, top) = match lost {
            Lost::Marks { chosen, top, .. } => {
                let at = chosen.saturating_sub(ups);
                let row = match self.keys[2] {
                    Some(key) if m.row(shelf, at).and_then(|r| m.bookmark(r.kind)) == Some(key) => Some(at),
                    Some(key) => m.locate(key).and_then(|k| m.find_near(shelf, k, at)),
                    None => near(m, shelf, at, self.marks[2]),
                };
                (row, chosen, top)
            }
            Lost::Row(kind) => (m.find_near(shelf, kind, chosen.saturating_sub(ups)), chosen, top),
        };
        if let Some(i) = row {
            s.put((shelf, i + ups, top.saturating_add(i + ups).saturating_sub(chosen)));
        }
    }
    /// See `View::moved`.
    pub fn moved(&mut self, s: &mut Screens, to: &dyn Fn(Kind) -> Option<Kind>) {
        let shelf = |s: Shelf| {
            let kind = match s {
                Shelf::Album(i) => Kind::Album(i),
                Shelf::Artist(i) => Kind::Artist(i),
                Shelf::Genre(i) => Kind::Genre(i),
                Shelf::Folder(i) => Kind::Folder(i),
                Shelf::List(i) => Kind::List(i),
                s => return Some(s),
            };
            Some(match to(kind)? {
                Kind::Album(i) => Shelf::Album(i),
                Kind::Artist(i) => Shelf::Artist(i),
                Kind::Genre(i) => Shelf::Genre(i),
                Kind::Folder(i) => Shelf::Folder(i),
                Kind::List(i) => Shelf::List(i),
                _ => return None,
            })
        };
        s.renumber(&shelf);
        let song = |k: Kind| if let Kind::Song(id) = k { Some(id) } else { None };
        if let Some(songs) = &mut s.asked {
            // the page of the drawer gets the ones that were chosen, under their new numbers
            *songs = songs.iter().filter_map(|&id| to(Kind::Song(id))).filter_map(song).collect();
        }
        s.renamed(&|id| to(Kind::Song(id)).and_then(song));
        if let Some(Kind::Album(i)) = to(Kind::Album(s.crates.front())) {
            s.crates.put(i);
        }
        self.lost = self.kind.and_then(to).map(Lost::Row).or(self.lost);
    }
    pub fn save(&self, s: &Screens) -> Vec<u8> {
        let mut w = Wr::new();
        // a name that was not written to its end is gone
        let (page, keyboard) = s.naming.as_ref().map_or((s.page, &s.keyboard), |n| (n.from, &n.search));
        let page = PAGES.iter().position(|&p| p == page).unwrap_or(0) as u8;
        let inner = inner(s.shelf);
        let (_, chosen, top) = match self.lost {
            Some(Lost::Marks { shelf, chosen, top }) if shelf == s.shelf => (shelf, chosen, top),
            _ => s.place().unwrap_or_default(),
        };
        w.u8(VERSION).u8(page).u8(SHELVES[sheets::shelf_kind(s.shelf)]).u32(inner);
        w.u32(chosen).u32(top).u32(self.front);
        self.marks.iter().for_each(|&m| {
            w.u32(m);
        });
        // Old readers only inspect the two low keyboard bits. The upper
        // nibble preserves the wheel's menu level without moving any v1 field.
        let level = if s.page == Page::Wheel { s.wheel.level() } else { 0 };
        w.u8(s.typing as u8 | (!keyboard.second as u8) << 1 | level << 4).u8(s.part);
        w.u8(s.out.first().map_or(NONE, |o| o.number)).str(&keyboard.text);
        w.u8(s.tone.last as u8);
        if self.keys.iter().any(Option::is_some) {
            w.u8(1);
            for key in self.keys {
                write_key(&mut w, key);
            }
        }
        w.data
    }
    /// Damaged or foreign data is an error and changes nothing.
    pub fn restore(&mut self, s: &mut Screens, data: &[u8]) -> Res<()> {
        let mut r = Rd::new(data);
        if r.u8()? != VERSION {
            return Err(Error::Unsupported("place"));
        }
        let (page, kind, inner) = (r.u8()?, r.u8()?, r.u32le()?);
        let (chosen, top, front) = (r.u32le()?, r.u32le()?, r.u32le()?);
        let marks = [r.u32le()?, r.u32le()?, r.u32le()?];
        let (keys, part, thing, typed) = (r.u8()?, r.u8()?, r.u8()?, r.str()?);
        // not written by the first version
        let eq = r.u8().map_or(OWN, i32::from);
        let bookmarks =
            if r.u8() == Ok(1) { [read_key(&mut r)?, read_key(&mut r)?, read_key(&mut r)?] } else { [None; 3] };

        let shelf = sheets::SHELVES[SHELVES.iter().position(|&k| k == kind).unwrap_or(0)];
        s.shelf = match (shelf, inner.checked_sub(1)) {
            (Shelf::Artists, Some(i)) => Shelf::Artist(i),
            (Shelf::Genres, Some(i)) => Shelf::Genre(i),
            (Shelf::Lists, Some(i)) => Shelf::List(i),
            (Shelf::Folder(_), i) => Shelf::Folder(i.unwrap_or(0)),
            (s, _) => s,
        };
        s.page = PAGES[page as usize % PAGES.len()];
        s.crates.put(front);
        s.put((if shelf == Shelf::Albums { Shelf::Album(front) } else { s.shelf }, chosen, top));
        s.wheel.reopen(if s.page == Page::Wheel { keys >> 4 } else { 0 });
        s.typing = keys & 1 != 0;
        s.keyboard.second = keys & 2 == 0;
        s.keyboard.set(&typed);
        s.part = part % 4;
        s.tone.last = if (1..=OWN).contains(&eq) { eq } else { OWN };
        s.out.clear();
        if thing != NONE && s.page == Page::Drawer {
            s.take_out(thing, Given::Nothing);
        }
        *self = Place {
            marks,
            keys: bookmarks,
            front,
            kind: None,
            lost: Some(Lost::Marks { shelf: s.shelf, chosen, top }),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every kind has a number of its own, and the ones of the first version still mean the same.
    #[test]
    fn numbers_of_the_shelves() {
        let of = |s| SHELVES[sheets::shelf_kind(s)];
        let first =
            [Shelf::Albums, Shelf::Songs, Shelf::Artists, Shelf::Folder(0), Shelf::Lists, Shelf::Stars, Shelf::Recent];
        assert_eq!(first.map(of), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(of(Shelf::Genre(3)), 7);
    }
}
