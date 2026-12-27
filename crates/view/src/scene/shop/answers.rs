// SPDX-License-Identifier: MIT
//! What was found, on the upper screen: cards in a drawer, one behind the other. Their number decides how large they are.
use super::{bar, centred, join, kind_sign, lay, name, sleeve, FAINT, HEAD, INK, NOTE, RED, RIM};
use crate::{
    art::shop as a,
    build,
    model::{Cover, Kind, Row},
    skin::Pen,
    words,
};
use core::ops::Range;
use ft_draw::{Align, Blend, Font, Rect, Rgba};

type Answer<'a> = (Row<'a>, Option<Range<usize>>);
/// Left edge and width of the cards, and the upper edge of the front of the drawer
const X: f32 = 18.0;
const WIDE: f32 = 364.0;
const FRONT: f32 = 204.0;
const TOP: f32 = 27.0;

pub fn draw(p: &mut Pen, rows: &[Answer], first: u32, total: u32, chosen: Option<u32>) {
    p.list.blend(Blend::Solid);
    p.list.sprite(&a::DRAWER, -8.0, 0.0, Rgba::WHITE, 7.0);
    p.list.blend(Blend::Alpha);
    match rows {
        [] => none(p),
        [one] => single(p, one),
        _ => {
            let step = if rows.len() > 3 { 28.0 } else { libm::floorf((FRONT - TOP - 4.0) / rows.len() as f32) };
            for (i, r) in rows.iter().enumerate() {
                let y = TOP + step * i as f32;
                let deep = if i + 1 == rows.len() { FRONT - y } else { step };
                file(p, Rect::new(X, y, WIDE, step), deep, r, chosen == Some(first + i as u32));
            }
        }
    }
    p.list.sprite(&a::DRAWER_FRONT, -8.0, 200.0, Rgba::WHITE, 0.0);
    let s = p.m.model.status();
    let holder = Rect::new(116.0, 212.0, 168.0, 20.0);
    match s.scan {
        Some(scan) => p.letters.label(p.list, Font::Body, holder, Align::Middle, NOTE, &p.words.reading(scan)),
        None if total == 0 => {
            // still looking: nothing to say for so short a time
            if !s.searching && !p.m.model.typed().is_empty() {
                p.letters.label(p.list, Font::Body, holder, Align::Middle, INK, p.words.no_answer);
            }
        }
        None => {
            let s = crate::build::answers(p, holder.w);
            p.letters.label(p.list, Font::Body, holder, Align::Middle, INK, &s);
        }
    }
}
/// A card in the drawer, `deep` to where the next one or the front begins. Of the last one more than the head is seen.
fn blank(p: &mut Pen, r: Rect, deep: f32) {
    lay(p.list, &a::INDEX, RIM, Rect { h: deep + 11.0, ..r }, Rgba::WHITE);
    if deep > r.h {
        bar(p.list, Rect::new(r.x + 1.0, r.y + r.h - 3.0, r.w - 2.0, 1.0), HEAD);
    }
}
fn cover_of(p: &Pen, k: Kind) -> Option<Cover> {
    let m = p.m.model;
    let i = match k {
        Kind::Album(i) => i,
        Kind::Song(_) => m.find(crate::Shelf::Albums, k)?,
        _ => return None,
    };
    m.album(i).map(|a| a.cover)
}
fn seed(k: Kind) -> u32 {
    match k {
        Kind::Song(i) | Kind::Album(i) | Kind::Artist(i) | Kind::Genre(i) | Kind::Folder(i) | Kind::List(i) => i,
        _ => 0,
    }
}
/// A name with a line of red pencil under the letters that were typed
fn marked(p: &mut Pen, f: Font, r: Rect, ink: Rgba, s: &str, hit: &Option<Range<usize>>) {
    name(p, f, r, Align::Left, ink, s);
    if let Some(line) = build::hit(p.letters, f, r, s, hit) {
        bar(p.list, line, RED);
    }
}
fn right(p: &Pen, r: &Row) -> words::Short {
    let mut s = words::Short::default();
    if matches!(r.kind, Kind::Song(_)) {
        s = words::length(r.ms);
    } else if r.count > 0 {
        let _ = core::fmt::Write::write_str(&mut s, &p.words.songs(r.count));
    }
    s
}
/// One of several: the edge of its card with the name; with few of them there is room for the cover.
fn file(p: &mut Pen, at: Rect, deep: f32, (row, hit): &Answer, chosen: bool) {
    let r = if chosen { at.moved(0.0, -3.0) } else { at };
    let large = at.h > 40.0;
    let from = p.list.cmds.len();
    blank(p, r, deep);
    if chosen {
        lay(p.list, &a::STRIPE, RIM, Rect::new(r.x + 3.0, r.y + 2.0, r.w - 6.0, at.h - 4.0), Rgba::WHITE);
    }
    let ink = if row.broken { FAINT } else { INK };
    let end = r.x + r.w - 12.0;
    let s = right(p, row);
    let wide = p.letters.width(Font::Body, &s) as f32;
    let line = Rect::new(r.x + 31.0, r.y, 0.0, at.h - 2.0);
    if !large {
        centred(p.list, kind_sign(row.kind), r.x + 17.0, r.y + line.h / 2.0, Rgba::WHITE);
        p.letters.label(p.list, Font::Body, Rect { x: end - wide, w: wide + 2.0, ..line }, Align::Left, NOTE, &s);
        let room = end - wide - 12.0 - line.x;
        let own = p.letters.width(Font::Title, row.name) as f32;
        marked(p, Font::Title, Rect { w: room, ..line }, ink, row.name, hit);
        if room - own > 48.0 && !row.note.is_empty() {
            let r = Rect { x: line.x + own + 10.0, w: room - own - 10.0, ..line };
            p.letters.label(p.list, Font::Body, r, Align::Left, FAINT, row.note);
        }
        join(p.list, from);
        return;
    }
    let side = libm::floorf((at.h - 14.0).min(64.0));
    let y = r.y + libm::floorf((at.h - side) / 2.0) - 1.0;
    let pic = Rect::new(r.x + 9.0, y, side, side);
    match cover_of(p, row.kind) {
        Some(c) => sleeve(p.list, c, seed(row.kind), pic),
        None => centred(p.list, kind_sign(row.kind), pic.x + side / 2.0, y + side / 2.0, Rgba::WHITE),
    }
    let x = pic.x + side + 12.0;
    let mid = r.y + at.h / 2.0 - 1.0;
    p.letters.label(p.list, Font::Body, Rect::new(end - wide, mid, wide + 2.0, 16.0), Align::Left, NOTE, &s);
    marked(p, Font::Title, Rect::new(x, mid - 19.0, end - x, 18.0), ink, row.name, hit);
    p.letters.label(p.list, Font::Body, Rect::new(x, mid, end - wide - 10.0 - x, 16.0), Align::Left, NOTE, row.note);
}
/// One card in front of all, with its lines
fn front(p: &mut Pen) -> Rect {
    let r = Rect::new(X, 34.0, WIDE, 160.0);
    blank(p, Rect { h: 29.0, ..r }, FRONT - r.y);
    for i in 1..9 {
        let y = r.y + 26.0 + 16.0 * i as f32;
        bar(p.list, Rect::new(r.x + 1.0, y, r.w - 2.0, 1.0), Rgba::hex(0xD5E0E2));
    }
    r
}
/// The only one: its record and all that is known about it
fn single(p: &mut Pen, (row, hit): &Answer) {
    let r = front(p);
    centred(p.list, kind_sign(row.kind), r.x + 17.0, r.y + 13.0, Rgba::WHITE);
    // the whole name stands in the head of the card, on two lines of small letters if it must
    let head = Rect::new(r.x + 31.0, r.y + 2.0, r.w - 44.0, 22.0);
    let f = build::fit(p.letters, &[p.letters.up(Font::Title), Font::Title, Font::Body, Font::Small], head.w, row.name);
    if f != Font::Small || p.letters.width(f, row.name) as f32 <= head.w {
        marked(p, f, head, INK, row.name, hit);
    } else {
        for (i, part) in build::even(p.letters, f, row.name, head.w, 2).into_iter().enumerate() {
            let line = Rect { y: head.y + 11.0 * i as f32, h: 11.0, ..head };
            p.letters.draw_in(p.list, f, line, Align::Left, INK, &ft_text::turn::line(row.name, part.clone()));
            if let Some((a, b)) = build::under(p.letters, f, line.w, row.name, part, hit) {
                bar(p.list, Rect::new(line.x + a, line.y + 11.0, (b - a - 1.0).max(1.0), 1.0), RED);
            }
        }
    }
    let m = p.m.model;
    let mut x = r.x + 31.0;
    if let Some(c) = cover_of(p, row.kind) {
        // a photograph of the record, stuck on with its white edge
        let pic = Rect::new(r.x + 14.0, r.y + 38.0, 112.0, 112.0);
        lay(p.list, &a::LABEL, super::LABEL_RIM, pic.inset(-4.0), Rgba::WHITE);
        sleeve(p.list, c, seed(row.kind), pic);
        x = pic.x + pic.w + 18.0;
    }
    let count = p.words.about(row.count, row.ms);
    let time = words::length(row.ms);
    let mut year = words::Short::default();
    let (mut album, mut format) = ("", "");
    match row.kind {
        Kind::Song(i) => (album, format) = (m.info(i).album, m.info(i).format),
        Kind::Album(i) => {
            if let Some(y) = m.album(i).map(|a| a.year).filter(|y| *y > 0) {
                let _ = core::fmt::Write::write_fmt(&mut year, format_args!("{y}"));
            }
        }
        _ => {}
    }
    let last = if matches!(row.kind, Kind::Song(_)) { &*time } else { &*count };
    let lines = [row.note, album, &year, last, format];
    let w = r.x + r.w - 14.0 - x;
    let f = if f == Font::Small { Font::Body } else { build::one_size(p.letters, w, &lines) };
    let step = if f == Font::Body { 16.0 } else { 20.0 };
    for (i, s) in lines.into_iter().filter(|s| !s.is_empty()).enumerate() {
        let at = Rect::new(x, r.y + 42.0 + step * i as f32, w, 16.0);
        p.letters.label(p.list, f, at, Align::Left, if i == 0 { INK } else { NOTE }, s);
    }
}
/// A card with what was looked for and nothing under it. Before anything is written a few blank ones.
fn none(p: &mut Pen) {
    let typed = p.m.model.typed();
    if typed.is_empty() {
        for i in 0..4 {
            let y = 62.0 + 28.0 * i as f32;
            blank(p, Rect::new(X, y, WIDE, 28.0), if i == 3 { FRONT - y } else { 28.0 });
        }
        return;
    }
    let r = front(p);
    p.letters.label(p.list, Font::Title, Rect::new(r.x + 14.0, r.y + 2.0, r.w - 28.0, 22.0), Align::Left, INK, typed);
}
