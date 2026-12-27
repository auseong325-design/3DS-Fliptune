// SPDX-License-Identifier: MIT
//! Sticky notes, for the page that writes them and for the player that shows them: which ones stick to a song, and what one of them
//! looks like.
use crate::{
    page::{self, Page},
    store::{same, Kind, Note, Pin, Place, Song},
};
use alloc::{string::String, vec::Vec};
use ft_base::{
    files::{ext, Files},
    room, Date, Error, Res,
};

/// Points of a note, and as it is seen on something else
pub const SIZE: (usize, usize) = (192, 144);
pub const HALF: (usize, usize) = (96, 72);
/// The same on the upper screen of the player
pub const SHOWN: (usize, usize) = (128, 96);
/// So many stick to one place.
pub const MOST: usize = 8;
/// The colours of the paper, by `Note::color`. The pads have the first five.
pub const PAPERS: [u32; 8] = [0xFFE680, 0xF9BCC8, 0xAEDCF0, 0xC4E5A6, 0xFFCB94, 0xD9C6EE, 0xFBF7EC, 0xDAD6CC];
/// Bytes of a text that has room on a note
pub const LETTERS: usize = 200;
/// Larger files are no notes of either edition.
pub const FILE: usize = 512 << 10;
const PAINT: u16 = 0x8000;

impl Note {
    /// A sticky note on this song, on a moment of it, or on the album in whose folder it lies. `s` may be such an album itself.
    pub fn is_stuck_on(&self, s: &Song) -> bool {
        let to = &self.song;
        self.kind == Kind::Sticky
            && self.pin == Pin::Song
            && !self.trash()
            && if to.path.ends_with('/') {
                same(s.path.rfind('/').map_or("", |i| &s.path[..i]), &to.path)
            } else {
                !s.path.ends_with('/') && (same(&s.path, &to.path) || s.tag(to))
            }
    }
}
/// The sticky notes of a song in the order in which they were stuck on: its own, then those on its album
pub fn stuck_on<'a, N: AsRef<Note>>(notes: impl IntoIterator<Item = &'a N>, s: &Song) -> Vec<&'a N> {
    let mut all: Vec<&N> = notes.into_iter().filter(|n| N::as_ref(n).is_stuck_on(s)).collect();
    in_order(&mut all);
    all.sort_by_key(|n| N::as_ref(n).song.path.ends_with('/'));
    all
}
/// The oldest first. A note of the DSi edition that was changed here lies in both drawers, with the same day and minute: only the new
/// one counts.
pub fn in_order<N: AsRef<Note>>(all: &mut Vec<&N>) {
    let here = |n: &Note| (n.place == Place::Ctr && n.date.year > 0).then_some(n.date);
    let days: Vec<Date> = all.iter().filter_map(|n| here(N::as_ref(n))).collect();
    all.retain(|n| N::as_ref(n).place == Place::Ctr || !days.contains(&N::as_ref(n).date));
    all.sort_by(|a, b| {
        // the second one of a minute has `-2` at the end of its name
        let key = |n: &Note| (n.date.year, n.date.seconds(), n.file.len());
        key(N::as_ref(a)).cmp(&key(N::as_ref(b))).then_with(|| N::as_ref(a).file.cmp(&N::as_ref(b).file))
    });
}

/// What is on a note
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Words(String),
    /// So many points as were asked for, blue first, the highest bit set where something is drawn
    Dots(Vec<u16>),
}
/// One of the notes on the song that plays, as the player shows it
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slip {
    /// Its file
    pub path: String,
    /// Milliseconds: the moment of the song on which it sticks
    pub at: Option<u32>,
    pub color: u8,
    /// `SHOWN` points large
    pub look: Look,
    /// It was stuck on while the song was playing.
    pub fresh: bool,
}
/// All of them, `stuck_on`
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slips {
    pub list: Vec<Slip>,
    /// Another number for another song
    pub song: u64,
    /// Another number for other notes, never 0
    pub stamp: u32,
}
/// Reads one note, `size` points large. Something that is no note of either edition is not shown: `Error::Bad`.
pub fn look(card: &dyn Files, n: &Note, size: (usize, usize)) -> Res<Look> {
    let data = card.read(&n.path(), if ext(&n.file) == "png" { FILE } else { LETTERS * 2 });
    if ext(&n.file) == "png" {
        return Ok(Look::Dots(smaller(&page::read(&data?)?, n.color, size)?));
    }
    let text = String::from_utf8(data?).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into());
    Ok(Look::Words(text.trim_start_matches('\u{feff}').trim_end().into()))
}
/// A drawn note with fewer points. Lines get a soft edge on the colour of their paper, which stays free where nothing is drawn.
pub fn smaller(p: &Page, color: u8, (w, h): (usize, usize)) -> Res<Vec<u16>> {
    if (p.w, p.h) != SIZE || w == 0 || h == 0 || w > SIZE.0 || h > SIZE.1 {
        return Err(Error::Bad("note"));
    }
    let ground = PAPERS[color as usize % 8];
    // red lies in the lowest bits
    let ground = [ground >> 16 & 255, ground >> 8 & 255, ground & 255].map(|c| c >> 3);
    let (n, two) = (p.w * p.h, p.layers.len() == 2 * p.w * p.h);
    let at = |i: usize| match two {
        true if p.layers[n + i] & PAINT != 0 => p.layers[n + i],
        true => p.layers[i],
        false => p.flat.get(i).copied().unwrap_or(0) | PAINT,
    };
    // how much of each old point lies under the new one, in parts of a new one
    let under = |i: usize, new: usize, old: usize| {
        let (from, to) = (i * old, (i + 1) * old);
        (from / new..to.div_ceil(new)).map(move |k| (k, (((k + 1) * new).min(to) - (k * new).max(from)) as u32))
    };
    let mut out = room::zeros::<u16>(w * h)?;
    for (i, v) in out.iter_mut().enumerate() {
        let (mut sum, mut all, mut drawn) = ([0; 3], 0, false);
        for (y, b) in under(i / w, h, p.h) {
            for (x, a) in under(i % w, w, p.w) {
                let (c, much) = (at(y * p.w + x), a * b);
                all += much;
                for (s, sum) in sum.iter_mut().enumerate() {
                    *sum += much * if c & PAINT != 0 { c as u32 >> (5 * s) & 31 } else { ground[s] };
                }
                drawn |= c & PAINT != 0;
            }
        }
        if drawn {
            let part = |s: usize| ((sum[s] + all / 2) / all) as u16;
            *v = PAINT | part(2) << 10 | part(1) << 5 | part(0);
        }
    }
    Ok(out)
}
