// SPDX-License-Identifier: MIT
//! What the upper screen shows over the scene, and what was found while typing: cases that float on the water.
use super::{
    ink,
    page::{case, cover, even, lay, name, put, VEIL},
    rows::paper,
    Pool,
};
use crate::{
    art::lagoon as a,
    model::{Cover, Kind, Row, Shelf, Status},
    skin::Pen,
    words::{self, Short},
};
use core::ops::Range;
use ft_draw::{Align, Font, Rect, Rgba, Sprite};
use ft_text::turn;

/// White letters over water, with a hard edge of deep water: they are read on the brightest light, and nothing lies behind them
fn say(p: &mut Pen, f: Font, r: Rect, align: Align, s: &str) {
    for (x, y) in [(-1.0, 0.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        p.letters.label(p.list, f, r.moved(x, y), align, ink::UNDER.fade(0.8), s);
    }
    p.letters.label(p.list, f, r, align, Rgba::WHITE, s);
}

pub fn status(p: &mut Pen, s: &Status) {
    let line = Rect::new(10.0, 6.0, 380.0, 16.0);
    say(p, Font::Title, line, Align::Left, &words::clock(&s.date));
    let mut x = 390.0;
    let mut mark = |p: &mut Pen, s: &Sprite, gap: f32| {
        x -= s.w as f32;
        p.list.sprite(s, x, libm::floorf(14.0 - s.h as f32 / 2.0 + 0.5), Rgba::WHITE, 0.0);
        x -= gap;
        x
    };
    let cell = mark(p, &a::MARK_CELL, 5.0) + 5.0;
    let full = libm::roundf(14.0 * s.battery.min(5) as f32 / 5.0).max(2.0);
    let c = if s.battery <= 1 && !s.charging { ink::GOLD } else { Rgba::WHITE };
    p.list.rect(Rect::new(cell + 3.0, 11.0, full, 5.0), c, 0.0);
    if s.charging {
        mark(p, &a::MARK_BOLT, 5.0);
    }
    if s.plug {
        mark(p, &a::MARK_PHONES, 6.0);
    }
    if s.sleep.is_some() || s.after_song {
        if let Some(min) = s.sleep {
            let left = p.words.minutes(min);
            let w = p.letters.width(Font::Body, &left) as f32;
            x -= w;
            say(p, Font::Body, Rect { x, w: w + 1.0, ..line }, Align::Left, &left);
            x -= 4.0;
        }
        p.list.sprite(
            &a::MARK_MOON,
            x - a::MARK_MOON.w as f32,
            libm::floorf(14.0 - a::MARK_MOON.h as f32 / 2.0 + 0.5),
            Rgba::WHITE,
            0.0,
        );
    }
}

pub fn lyrics(p: &mut Pen, lines: [&str; 3], t: f32) {
    let seen = |c: Rgba| c.fade(t);
    let r = Rect::new(12.0, 156.0 + libm::roundf(10.0 * (1.0 - t)), 376.0, 76.0);
    lay(p.list, &a::VEIL, r, VEIL, seen(Rgba::WHITE));
    let text = Rect { x: r.x + 14.0, w: r.w - 28.0, ..r };
    let row = |y: f32, h: f32| Rect { y: r.y + y, h, ..text };
    if p.large {
        let row = |y: f32, h: f32| row(y + 2.0, h);
        return crate::build::verse(p, &row, [seen(ink::FAINT), ink::INK], lines, t);
    }
    p.letters.label(p.list, Font::Body, row(6.0, 16.0), Align::Middle, seen(ink::FAINT), lines[0]);
    p.letters.label(p.list, Font::Body, row(54.0, 16.0), Align::Middle, seen(ink::FAINT), lines[2]);
    // the line that is sung: large, or in two smaller ones
    let now = lines[1];
    if now.contains('\n') {
        let (_, one, two) = crate::build::sung(p.letters, text.w, now);
        p.letters.label(p.list, Font::Bold, row(23.0, 15.0), Align::Middle, seen(ink::INK), one);
        return p.letters.label(p.list, Font::Body, row(38.0, 15.0), Align::Middle, seen(ink::INK), &two);
    }
    if p.letters.width(Font::Title, now) as f32 <= text.w {
        return p.letters.label(p.list, Font::Title, row(26.0, 24.0), Align::Middle, seen(ink::INK), now);
    }
    let parts = even(p.letters, Font::Body, now, text.w, 2);
    for (i, r) in parts.into_iter().enumerate() {
        p.letters.label(
            p.list,
            Font::Body,
            row(23.0 + 15.0 * i as f32, 15.0),
            Align::Middle,
            seen(ink::INK),
            &turn::line(now, r),
        );
    }
}

type Answer<'a> = (Row<'a>, Option<Range<usize>>);

pub fn answers(p: &mut Pen, pool: &mut Pool, rows: &[Answer], first: u32, total: u32, chosen: Option<u32>) {
    p.list.clear(ink::MIDDLE);
    pool.floor(p.list);
    let found = crate::build::answers(p, 260.0);
    // of long names only the chosen one runs
    let run = p.run;
    match total {
        0 => none(p, pool),
        1 => rows.first().into_iter().for_each(|r| one(p, r)),
        2 | 3 => {
            let step = 400.0 / total as f32;
            for (i, r) in rows.iter().take(3).enumerate() {
                let chosen = chosen == Some(first + i as u32);
                p.run = if chosen { run } else { 0.0 };
                few(p, r, step * (i as f32 + 0.5), chosen);
            }
        }
        _ => {
            for (i, r) in rows.iter().take(6).enumerate() {
                let i = i as u32;
                p.run = if chosen == Some(first + i) { run } else { 0.0 };
                many(p, r, 30.0 + 34.0 * i as f32, first + i, chosen == Some(first + i));
            }
        }
    }
    p.run = 0.0;
    if total > 0 {
        say(p, Font::Body, Rect::new(70.0, 6.0, 260.0, 16.0), Align::Middle, &found);
    }
}

/// The part of the name that was typed, underlined in the line of it that lies in `r`
fn mark(p: &mut Pen, f: Font, r: Rect, s: &str, line: Range<usize>, part: &Option<Range<usize>>) {
    if let Some((a, b)) = crate::build::under(p.letters, f, r.w, s, line, part) {
        let y = libm::roundf(r.y + r.h / 2.0) + 8.0;
        p.list.rect(Rect::new(r.x + a, y, (b - a - 1.0).max(1.0), 2.0), ink::GOLD, 0.0);
    }
}
/// A name in lines of `high` points, with what was typed underlined
fn lines(p: &mut Pen, f: Font, r: Rect, high: f32, align: Align, (row, part): &Answer, lines: &[Range<usize>]) {
    let top = r.y + libm::floorf((r.h - high * lines.len() as f32) / 2.0);
    for (i, at) in lines.iter().enumerate() {
        // what does not fit into the last line is cut in it
        let end = if i + 1 == lines.len() { row.name.len() } else { at.end };
        let s = &turn::line(row.name, at.start..end);
        let w = (p.letters.width(f, s) as f32).min(r.w);
        let x = if align == Align::Middle { libm::floorf(r.x + (r.w - w) / 2.0) } else { r.x };
        let at_line = Rect::new(x, top + high * i as f32, if w < r.w { w + 1.0 } else { r.w }, high);
        name(p, f, at_line, Align::Left, ink::INK, s);
        mark(p, f, at_line, row.name, at.start..end, part);
    }
}
/// The album in which a row is found, for its cover
fn album(p: &Pen, k: Kind) -> Option<u32> {
    match k {
        Kind::Album(i) => Some(i),
        k => p.m.model.find(Shelf::Albums, k),
    }
}
fn picture(p: &Pen, k: Kind) -> Option<Cover> {
    album(p, k).and_then(|i| p.m.model.album(i)).map(|a| a.cover)
}
fn many(p: &mut Pen, (row, part): &Answer, y: f32, i: u32, chosen: bool) {
    // they float, so none lies exactly under the other
    let lean = [0.0, 4.0, -3.0, 2.0, -4.0, 3.0, -1.0][(i % 7) as usize];
    let side = if chosen { 12.0 } else { 18.0 };
    let r = Rect::new(side + if chosen { 0.0 } else { lean }, y, 400.0 - 2.0 * side, 29.0);
    let (paper, white) = paper(row.kind);
    case(p.list, r, paper, Rgba::WHITE);
    if chosen {
        p.list.nine(&a::DROP, Rect::new(r.x + 6.0, r.y + 1.0, r.w - 12.0, r.h - 1.0), Rgba::WHITE.fade(0.9), 0.0);
    }
    let (c, note) = if white && !chosen { (Rgba::WHITE, Rgba::hex(0xD5F2FB)) } else { (ink::INK, ink::SOFT) };
    let x = r.x + 40.0;
    let cy = r.y + r.h / 2.0;
    if matches!(row.kind, Kind::Album(_)) {
        put(p.list, &a::DISC_S, r.x + 24.0, cy + 1.0, Rgba::WHITE);
    } else if row.playing {
        put(p.list, &a::MARK_PLAYING, r.x + 24.0, cy + 1.0, Rgba::WHITE);
    } else {
        put(p.list, &a::MARK_DOT, r.x + 24.0, cy, Rgba::WHITE);
    }
    let right = much(p, row);
    let w = p.letters.width(Font::Body, &right) as f32;
    let end = r.x + r.w - 18.0;
    p.letters.label(p.list, Font::Body, Rect { x: end - w, w: w + 1.0, ..r }, Align::Left, note, &right);
    // the name goes first, the artist has what is left, at least a quarter; the lengths and counts of all rows have one column
    let column = (p.letters.width(Font::Body, &p.words.songs_short(888)) as f32 + 6.0).max(50.0);
    let room = end - column - x;
    let by = p.letters.width(Font::Body, row.note) as f32;
    let n = p.letters.width(Font::Title, row.name) as f32;
    let by = by.min((room - n - 14.0).max(if by > 0.0 { room * 0.25 } else { 0.0 }));
    let at = Rect { x, w: (room - by - if by > 0.0 { 14.0 } else { 0.0 }).max(0.0), ..r };
    name(p, Font::Title, at, Align::Left, c, row.name);
    mark(p, Font::Title, at, row.name, 0..row.name.len(), part);
    p.letters.label(p.list, Font::Body, Rect { x: x + room - by, w: by, ..r }, Align::Right, note, row.note);
}

/// A case with its cover, `size` points large; (x, y) is the top left corner of the picture
fn front(p: &mut Pen, c: Option<Cover>, x: f32, y: f32, size: f32) {
    let r = Rect::new(x, y, size, size);
    cover(p.list, c, r, 0.0);
    p.list.stretch(&a::GLARE, r, Rgba::WHITE, 0.0);
    p.list.nine(&a::FRONT, Rect::new(x - 14.0, y - 4.0, size + 19.0, size + 10.0), Rgba::WHITE, 0.0);
}
/// How long a song is, or how many songs there are
fn much(p: &Pen, row: &Row) -> Short {
    match row.kind {
        Kind::Song(_) => words::length(row.ms),
        _ => p.words.songs_short(row.count),
    }
}
/// Two or three: cases that lie side by side, below each its name on paper in a spine of clear plastic
fn few(p: &mut Pen, answer: &Answer, x: f32, chosen: bool) {
    let row = &answer.0;
    let up = if chosen { 5.0 } else { 0.0 };
    let shadow = Rect::new(x - 66.0, 52.0, 132.0, 116.0);
    p.list.stretch(&a::SPOT, shadow, Rgba::WHITE.fade(if chosen { 0.8 } else { 0.55 }), 0.0);
    front(p, picture(p, row.kind), libm::roundf(x - 43.0), 38.0 - up, 95.0);
    let r = Rect::new(libm::roundf(x - 64.0), 154.0, 128.0, 71.0);
    p.list.nine(&a::LABEL, r, Rgba::WHITE, 0.0);
    if chosen {
        p.list.nine(&a::DROP, Rect::new(r.x + 7.0, r.y + 6.0, r.w - 15.0, 37.0), Rgba::WHITE, 0.0);
    }
    let text = Rect::new(r.x + 11.0, r.y + 7.0, r.w - 23.0, 33.0);
    p.list.rect(Rect::new(text.x - 2.0, r.y + 45.0, text.w + 4.0, 1.0), ink::RULE, 0.0);
    // large in one line, else in two of the ordinary size
    let one = p.letters.width(Font::Title, row.name) as f32 <= text.w;
    let (f, high) = if one { (Font::Title, 20.0) } else { (Font::Body, 16.0) };
    let parts = even(p.letters, f, row.name, text.w, 2);
    lines(p, f, text, high, Align::Middle, answer, &parts);
    let right = much(p, row);
    let w = p.letters.width(Font::Body, &right) as f32;
    let note = Rect { y: r.y + 46.0, h: 17.0, ..text };
    p.letters.label(p.list, Font::Body, Rect { w: note.w - w - 6.0, ..note }, Align::Left, ink::SOFT, row.note);
    p.letters.label(p.list, Font::Body, note, Align::Right, ink::SOFT, &right);
}
/// One alone: the case large, and all that is known about it on its paper
fn one(p: &mut Pen, answer: &Answer) {
    let row = &answer.0;
    p.list.stretch(&a::SPOT, Rect::new(10.0, 60.0, 196.0, 160.0), Rgba::WHITE.fade(0.7), 0.0);
    front(p, picture(p, row.kind), 42.0, 56.0, 128.0);
    const WIDE: f32 = 162.0;
    let (mut f, mut high) = (Font::Title, 20.0);
    let mut title = even(p.letters, f, row.name, WIDE, 3);
    if p.large {
        let up = p.letters.up(f);
        let whole = even(p.letters, up, row.name, WIDE, 2);
        let fits = whole.last().is_none_or(|l| p.letters.width(up, &row.name[l.clone()]) as f32 <= WIDE);
        if fits && ft_text::wrap::broken(row.name, &whole) == 0 {
            (f, high, title) = (up, 24.0, whole);
        }
    }
    let (about, time) = (p.words.about(row.count, row.ms), words::length(row.ms));
    let (album, last) = match row.kind {
        Kind::Song(i) => (p.m.model.info(i).album, &*time),
        _ => ("", &*about),
    };
    let notes = [(row.note, ink::SOFT), (album, ink::SOFT), (last, ink::INK)];
    let notes = notes.into_iter().filter(|n| !n.0.is_empty());
    let small = crate::build::one_size(p.letters, WIDE, &[row.note, album, last]);
    let step = if small == Font::Body { 17.0 } else { 19.0 };
    let name = high * title.len() as f32;
    let h = name + step * notes.clone().count() as f32 + 27.0;
    let r = Rect::new(195.0, 121.0 - libm::floorf(h / 2.0), WIDE + 28.0, h);
    p.list.nine(&a::LABEL, r, Rgba::WHITE, 0.0);
    let text = Rect::new(r.x + 14.0, r.y + 8.0, WIDE, name);
    p.list.rect(Rect::new(text.x - 4.0, text.y + name + 4.0, WIDE + 7.0, 1.0), ink::RULE, 0.0);
    lines(p, f, text, high, Align::Left, answer, &title);
    let mut y = text.y + name + 8.0;
    for (s, c) in notes {
        p.letters.draw_in(p.list, small, Rect { y, ..text }, Align::Left, c, s);
        y += step;
    }
}
/// Nothing typed: only the disc in the water. Typed and not found: a case without its disc
fn none(p: &mut Pen, pool: &mut Pool) {
    let typed = p.m.model.typed();
    if typed.is_empty() {
        return pool.disc(p.list);
    }
    if p.m.model.status().searching {
        return;
    }
    p.list.stretch(&a::SPOT, Rect::new(52.0, 70.0, 156.0, 140.0), Rgba::WHITE.fade(0.7), 0.0);
    p.list.sprite(&a::EMPTY, 62.0, 62.0, Rgba::WHITE, 0.0);
    let r = Rect::new(212.0, 92.0, 166.0, 60.0);
    p.list.nine(&a::LABEL, r, Rgba::WHITE, 0.0);
    let line = |y: f32| Rect { x: r.x + 11.0, y: r.y + y, w: r.w - 23.0, h: 20.0 };
    p.list.rect(Rect::new(r.x + 9.0, r.y + 30.0, r.w - 19.0, 1.0), ink::RULE, 0.0);
    p.letters.label(p.list, Font::Title, line(8.0), Align::Middle, ink::INK, p.words.no_answer);
    p.letters.label(p.list, Font::Body, line(33.0), Align::Middle, ink::SOFT, typed);
}
