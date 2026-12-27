// SPDX-License-Identifier: GPL-3.0-only
//! The words of a song: a file `.lrc` of the same name beside it, or what is inside of it.
use crate::packs::Reading;
use crate::trade::{News, Piece, Sent};
use crate::worker::{Did, Job, Patience, Turn};
use alloc::{format, vec::Vec};
use ft_base::{files, Error, Files, Res};
use ft_text::lyrics::{parse, Kind, MAX_BYTES};
use ft_view::model::Line;

/// Tries before a card that does not answer counts as a song without words
const TRIES: u32 = 3;

#[derive(Default)]
pub struct Words {
    key: u64,
    /// How many ways to them were tried
    way: u8,
    now: Option<Reading>,
    sent: Sent<u64>,
    patience: Patience,
}
fn open(card: &dyn Files, p: &Piece, way: u8) -> Res<Reading> {
    let file = match way {
        1 => {
            let name = files::stem(files::name(&p.path));
            card.open(&files::join(files::folder(&p.path), &format!("{name}.lrc")))?
        }
        _ if p.place.len == 0 => return Err(Error::Missing),
        _ => ft_media::at_place(card.open(&p.path)?, p.place)?,
    };
    Reading::new(file, MAX_BYTES)
}
impl Job for Words {
    fn step(&mut self, t: &mut Turn) -> Did {
        let Some(p) = t.wants.words.as_ref().filter(|w| !self.sent.has(t.wants, &w.key)) else {
            self.now = None;
            self.way = 0;
            return Did::Nothing;
        };
        if self.key != p.key {
            (self.key, self.way, self.now, self.patience) = (p.key, 0, None, Patience::default());
        }
        if let Some(ms) = self.patience.left(t.now) {
            return Did::Later(ms);
        }
        if !t.may_read() {
            return Did::HELD;
        }
        let read = match &mut self.now {
            Some(r) => r.step(),
            None => {
                self.way += 1;
                open(t.os.card(), p, self.way).and_then(|r| self.now.insert(r).step())
            }
        };
        let lines: Vec<Line> = match read {
            Ok(None) => return Did::Something,
            // a place inside of a song gives UTF-8 text too, with times written like in an LRC file
            Ok(Some(data)) => {
                let ms = |at: u32| (at as u64 * 40 / 3) as u32;
                let (from, to) = p.part.map_or((0, None), |(from, to)| (ms(from), to.map(ms)));
                // of a song in the middle of a record only its own lines
                let own = |ms: u32| ms.checked_sub(from).filter(|_| to.is_none_or(|to| ms < to));
                let lines = parse(&data, Kind::Lrc).lines.into_iter();
                let line = |ms, text| Some(Line { ms, text });
                lines.filter_map(|l| line(l.ms.map_or(Some(None), |ms| own(ms).map(Some))?, l.text)).collect()
            }
            Err(e @ Error::Io(_)) if self.patience.fails < TRIES => {
                self.patience.failed(t.now);
                (self.way, self.now) = (self.way - 1, None);
                t.trouble("words", e);
                return Did::Something;
            }
            Err(_) => Vec::new(),
        };
        self.now = None;
        if lines.is_empty() && self.way < 2 {
            return Did::Something;
        }
        t.out.tell(News::Words(p.key, (!lines.is_empty()).then_some(lines)));
        self.sent.add(t.out, p.key);
        Did::Something
    }
}
