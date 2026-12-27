// SPDX-License-Identifier: GPL-3.0-only
//! Only a finished leaf crosses the upper edge. The worker reads it and writes a new one.
//! All names and dates on the destination card come from that console.
#[cfg(feature = "wireless")]
pub mod check;
#[cfg(all(target_os = "horizon", feature = "wireless"))]
pub mod native;
pub mod radio;
use crate::work::Bench;
use alloc::{format, vec::Vec};
use ft_base::{files, room, Error, Files, Rd, Res};
use ft_drawer::{
    page, sticky,
    store::{self, Kind, Note, Pin},
    tape::Tape,
};
use ft_link::handoff::{Kind as What, Parcel, LIMIT};

const BAD: Error = Error::Bad("paper");
const DIARY: usize = 400;

/// Parse and print again on both sides. This removes PNG metadata, stale thumbnails,
/// undo strokes, unknown chunks, trailing bytes and any references to other files.
fn picture(what: What, bytes: &[u8], into: &mut Vec<u8>) -> Res<()> {
    let mut p = page::read(bytes)?;
    let size = (p.w, p.h);
    let (w, h) = crate::paint::canvas::MOST;
    if !match what {
        What::Diary => size == (256, 384) && p.layers.len() == 2 * 256 * 384,
        What::Ink => size == sticky::SIZE && p.layers.len() == 2 * p.w * p.h,
        What::Drawing => (8..=w).contains(&p.w) && (8..=h).contains(&p.h),
        _ => false,
    } {
        return Err(BAD);
    }
    p.thumb.clear();
    p.trail.clear();
    p.paper = p.paper.min(7);
    p.mark = match what {
        What::Ink => p.mark % 8,
        What::Drawing => p.mark & 0x1f,
        _ => 0,
    };
    p.write(|chunk| {
        if chunk.len() > LIMIT - into.len() {
            return Err(Error::TooBig);
        }
        into.try_reserve(chunk.len()).map_err(|_| Error::NoMemory)?;
        into.extend_from_slice(chunk);
        Ok(())
    })
}

fn text(bytes: &[u8], max: usize) -> Res<&[u8]> {
    if bytes.len() > max {
        return Err(Error::TooBig);
    }
    let s = core::str::from_utf8(bytes).map_err(|_| BAD)?;
    if s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(BAD);
    }
    Ok(bytes)
}

/// Only the printed list. In particular a line from a stranger never names a file to play.
/// A missing title on the source gets its filename stem, never the parent folders.
fn list(mut t: Tape) -> Res<Tape> {
    if t.tracks.is_empty() || t.tracks.len() > 2000 || t.title.len() > 95 {
        return Err(BAD);
    }
    t.date.clear();
    t.extra.clear();
    t.tail.clear();
    t.bom = false;
    t.crlf = false;
    for (i, s) in t.tracks.iter_mut().enumerate() {
        if s.title.trim().is_empty() {
            s.title = files::stem(s.path.rsplit(['/', char::from(92)]).next().unwrap_or("")).into();
        }
        if s.title.is_empty() || s.title.len() > 1024 || s.title.chars().any(char::is_control) {
            return Err(BAD);
        }
        s.path = format!("Track-{:04}", i + 1);
        s.attributes.clear();
        s.directives.clear();
    }
    Ok(t)
}

pub fn tape(t: Tape) -> Res<Parcel> {
    Parcel::new(What::Tape, list(t)?.encode()?.into_bytes())
}

/// The caller supplies the drawer entry from the local index, never a path from a datagram.
pub fn page_to_give(card: &dyn Files, n: &Note) -> Res<Parcel> {
    if n.trash() {
        return Err(BAD);
    }
    let png = files::ext(&n.file) == "png";
    let what = match n.kind {
        Kind::Memo => What::Note,
        Kind::Sticky if png => What::Ink,
        Kind::Sticky => What::Sticky,
        Kind::Paint => What::Drawing,
        Kind::Diary => What::Diary,
        _ => return Err(BAD),
    };
    let raw = card.read(&n.path(), LIMIT)?;
    let mut body = Vec::new();
    match what {
        What::Note => return Parcel::new(what, crate::texts::read(text(&raw, crate::texts::LIMIT)?)?.0.into_bytes()),
        What::Sticky | What::Ink => body.push(n.color % 8),
        What::Diary => {
            let path = format!("{}/{}", n.place.root(), n.second().ok_or(BAD)?);
            let words = match card.read(&path, DIARY) {
                Err(Error::Missing) => Vec::new(),
                r => r?,
            };
            body.push(n.weather.min(5));
            body.extend_from_slice(&(words.len() as u16).to_le_bytes());
            body.extend_from_slice(text(&words, DIARY)?);
        }
        _ => {}
    }
    if what == What::Sticky {
        if raw.is_empty() {
            return Err(BAD);
        }
        body.extend_from_slice(text(&raw, sticky::LETTERS)?);
    } else {
        picture(what, &raw, &mut body)?;
    }
    Parcel::new(what, body)
}

/// Parse once before asking the worker for write permission. Retain through a music refusal.
pub struct Paper(Contents);
enum Contents {
    List(Tape),
    Page { kind: Kind, ext: &'static str, color: u8, weather: u8, body: Vec<u8>, words: Option<Vec<u8>> },
}
impl Paper {
    pub fn read(parcel: Parcel) -> Res<Self> {
        let bytes = parcel.bytes();
        let mut r = Rd::new(bytes);
        let (mut color, mut weather, mut words) = (0, 0, None);
        let what = parcel.kind();
        let (kind, ext) = match what {
            What::Note => (Kind::Memo, "txt"),
            What::Sticky | What::Ink => {
                color = r.u8()?;
                if color >= 8 {
                    return Err(BAD);
                }
                (Kind::Sticky, if what == What::Ink { "png" } else { "txt" })
            }
            What::Drawing => (Kind::Paint, "png"),
            What::Diary => {
                weather = r.u8()?;
                if weather > 5 {
                    return Err(BAD);
                }
                let len = r.u16le()? as usize;
                words = Some(room::copy(text(r.take(len)?, DIARY)?)?);
                (Kind::Diary, "png")
            }
            What::Tape => {
                // Bound allocation before parsing arbitrarily many very short M3U lines.
                if bytes.split(|&c| c == b'\n').enumerate().any(|(i, line)| i > 4005 || line.len() > 1100) {
                    return Err(BAD);
                }
                let t = list(Tape::read(bytes)?)?;
                if t.encode()?.as_bytes() != bytes {
                    return Err(BAD);
                }
                return Ok(Self(Contents::List(t)));
            }
        };
        let data = r.take(r.left())?;
        let mut body = Vec::new();
        if ext == "png" {
            picture(what, data, &mut body)?;
        } else {
            let max = if what == What::Sticky { sticky::LETTERS } else { crate::texts::LIMIT };
            if data.is_empty() {
                return Err(BAD);
            }
            body = crate::texts::read(text(data, max)?)?.0.into_bytes();
            if body.is_empty() || body.len() > max {
                return Err(BAD);
            }
        }
        Ok(Self(Contents::Page { kind, ext, color, weather, body, words }))
    }
    /// None yields until the next safe turn. Success includes a durable journal
    /// whose remaining renames belong to the drawer's mender.
    pub fn put(&self, b: &Bench) -> Option<Res<()>> {
        self.put_while(b, &|| true)
    }
    fn put_while(&self, b: &Bench, alive: &(dyn Fn() -> bool + Sync)) -> Option<Res<()>> {
        if b.hurry {
            return Some(Err(BAD));
        }
        files::guarded(b.writing()?, &|| alive() && b.still(), |card| match &self.0 {
            Contents::List(t) => t.keep(card, None, b.date).map(drop),
            Contents::Page { kind, ext, color, weather, body, words } => {
                let mut note = store::create(card, b.date, ext)?;
                note.kind = *kind;
                note.color = *color;
                note.weather = *weather;
                if *kind == Kind::Sticky {
                    note.pin = Pin::Home
                }
                store::save(card, &note, words.as_deref(), |s| s.put(body)).map(drop)
            }
        })
    }
}
#[cfg(test)]
mod air;
#[cfg(test)]
mod tests;
