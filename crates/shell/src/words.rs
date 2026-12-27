// SPDX-License-Identifier: GPL-3.0-only
//! Sidecar lyrics and CD+G pictures, including pairs inside a ZIP, and embedded lyrics.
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
    lines: Option<Vec<Line>>,
    now: Option<Reading>,
    sent: Sent<u64>,
    patience: Patience,
}
fn open(card: &dyn Files, p: &Piece, way: u8) -> Res<Reading> {
    let path = crate::song::file(&p.path);
    let zip = files::ext(path) == "zip";
    let file = match way {
        1 | 3 => {
            let ext = if way == 3 { "cdg" } else { "lrc" };
            let beside = || {
                let name = files::stem(files::name(path));
                card.open(&files::join(files::folder(path), &format!("{name}.{ext}")))
            };
            if zip {
                match ft_media::packed::companion(card.open(path)?, &p.path, ext) {
                    // A separate LRC beside the archive still applies in the absence of member lyrics.
                    Err(Error::Missing) if way == 1 => beside()?,
                    other => other?,
                }
            } else {
                beside()?
            }
        }
        _ if p.place.len == 0 || zip => return Err(Error::Missing),
        _ => ft_media::at_place(card.open(path)?, p.place)?,
    };
    Reading::new(file, if way == 3 { ft_view::cdg::LIMIT } else { MAX_BYTES })
}
impl Job for Words {
    fn step(&mut self, t: &mut Turn) -> Did {
        let Some(p) = t.wants.words.as_ref().filter(|w| !self.sent.has(t.wants, &w.key)) else {
            self.now = None;
            self.way = 0;
            self.lines = None;
            return Did::Nothing;
        };
        if self.key != p.key {
            self.lines = None;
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
        let mut graphics = None;
        let lines: Vec<Line> = match read {
            Ok(None) => return Did::Something,
            Ok(Some(data)) if self.way == 3 => {
                graphics = ft_view::cdg::Graphics::read(&data).ok().map(alloc::boxed::Box::new);
                Vec::new()
            }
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
        if self.way < 3 {
            self.lines = (!lines.is_empty()).then_some(lines);
            if p.part.is_none()
                && matches!(files::ext(crate::song::file(&p.path)).as_str(), "mp3" | "zip" | "wav" | "flac" | "ogg")
            {
                self.way = 2;
                return Did::Something;
            }
        }
        t.out.tell(News::Words(p.key, self.lines.take(), graphics));
        self.sent.add(t.out, p.key);
        Did::Something
    }
}
