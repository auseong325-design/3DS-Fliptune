// SPDX-License-Identifier: MIT
//! Rows. Songs are printed on the paper of the case, or lie in the magazine of the changer; albums, artists and folders are
//! cases themselves, seen from their spines.
use super::{
    ink,
    page::{self, gel, name, put},
};
use crate::{
    art::lagoon as a,
    build::join,
    model::{Kind, Row, Shelf},
    skin::{Feel, Page, Pen, Push},
    words::{self, Short},
};
use core::fmt::Write;
use ft_draw::{Align, Font, Rect, Rgba};

/// Papers of cases: colour, and whether white letters are printed on it
const PAPERS: [(Rgba, bool); 8] = [
    (Rgba::hex(0xFFFFFF), false),
    (Rgba::hex(0x9ADDF0), false),
    (Rgba::hex(0xC4EE74), false),
    (Rgba::hex(0xFFFFFF), false),
    (Rgba::hex(0xFFD685), false),
    (Rgba::hex(0x2B93C0), true),
    (Rgba::hex(0xF1F7F9), false),
    (Rgba::hex(0xF9BACB), false),
];
/// Every thing keeps its colour, wherever it is seen.
pub fn paper(k: Kind) -> (Rgba, bool) {
    let (kind, id) = match k {
        Kind::Song(_) => return PAPERS[0],
        Kind::Album(i) => (3, i),
        Kind::Artist(i) => (1, i),
        Kind::Genre(i) => (8, i),
        Kind::Folder(i) => (6, i),
        Kind::List(i) => (4, i),
        Kind::Stars => (5, 0),
        Kind::Recent => (2, 0),
    };
    PAPERS[(id.wrapping_mul(5).wrapping_add(kind) % PAPERS.len() as u32) as usize]
}
/// The shelf whose first letters stand on the spine
pub fn heads_of(s: Shelf) -> Shelf {
    match s {
        Shelf::Album(_) => Shelf::Albums,
        s => s,
    }
}

/// The row is a lens of water when it is chosen; under a finger the paper becomes wet.
fn water(p: &mut Pen, r: Rect, feel: Feel, moved: bool) {
    if feel.down && !moved {
        p.list.nine(&a::WASH, r, Rgba::WHITE, 0.0);
    }
    if feel.t > 0.0 && (feel.chosen || !feel.down || moved) {
        p.list.nine(&a::DROP, r, Rgba::WHITE.fade(feel.t), 0.0);
    }
}

pub fn row(p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
    let from = p.list.cmds.len();
    match (p.page, row.kind) {
        (Page::Queue, _) => {
            queued(p, at, row, feel);
            p.list.clip(p.clip);
        }
        (Page::Search, _) => case(p, at, row, feel, push),
        (_, Kind::Song(_)) => song(p, at, row, feel, push),
        _ => case(p, at, row, feel, push),
    }
    // all rows and all their letters in few orders; one that is held or chosen lies over its neighbours
    if !(feel.down || feel.chosen) {
        join(p.list, from);
    }
}

/// Everything right of the name, from the right end leftwards: `다음에`, time, star. Returns where it begins. All pictures come
/// before the letters, so that the picture chip has to change between the two only once.
fn tail(p: &mut Pen, at: Rect, end: f32, row: &Row, push: Option<Push>, faint: bool, c: Rgba) -> f32 {
    let mut x = end;
    let mut button = None;
    if let Some(push) = push {
        x = push.at.x - 7.0;
        button = Some(if row.pushed {
            let s = p.words.pushed;
            let w = p.letters.width(Font::Body, s) as f32;
            let r = push.at;
            let from = r.x + libm::floorf((r.w - w - 14.0) / 2.0).min(r.w - w - 14.0);
            // a longer word takes its room from the time
            x += (from - r.x).min(0.0);
            put(p.list, &a::MARK_DROPLET, from + 5.0, r.y + r.h / 2.0, Rgba::WHITE);
            let c = if push.feel.down { ink::SOFT } else { ink::INK };
            (Rect::new(from + 14.0, r.y, w, r.h), c, s)
        } else {
            let (r, c) = gel(p.list, push.at, Feel { on: true, ..push.feel });
            (r, c, p.words.push)
        });
    } else if row.pushed && p.page != Page::Queue {
        put(p.list, &a::MARK_DROPLET, x - 5.0, at.y + at.h / 2.0, Rgba::WHITE);
        x -= 16.0;
    }
    let time = words::time(row.ms);
    let (f, s, c) = match row.kind {
        _ if row.broken => (Font::Small, p.words.broken, ink::FAINT),
        Kind::Song(_) if row.ms > 0 => (Font::Body, &*time, c),
        _ => (Font::Body, "", c),
    };
    let w = p.letters.width(f, s) as f32;
    let text = Rect { x: x - w, w: w + 1.0, ..at };
    if w > 0.0 {
        x -= w + 8.0;
    }
    if row.starred && !row.broken {
        let c = Rgba::WHITE.fade(if faint { 0.45 } else { 1.0 });
        put(p.list, &a::STAR_S, x - 6.0, at.y + at.h / 2.0 - 1.0, c);
        x -= 17.0;
    }
    if let Some((r, c, s)) = button {
        p.letters.label(p.list, Font::Body, r, Align::Middle, c, s);
    }
    p.letters.label(p.list, f, text, Align::Left, c, s);
    x
}

fn song(p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
    water(p, at, feel, false);
    let (cx, cy) = (at.x + 14.0, at.y + at.h / 2.0);
    let faint = row.broken || row.past;
    if row.playing {
        put(p.list, &a::MARK_PLAYING, cx, cy + 1.0, Rgba::WHITE);
    } else if row.broken {
        put(p.list, &a::MARK_BROKEN, cx, cy, Rgba::WHITE);
    } else if row.number == 0 {
        put(p.list, &a::MARK_DOT, cx, cy, Rgba::WHITE);
    }
    let end = tail(p, at, at.x + at.w - 9.0, row, push, faint, ink::SOFT);
    if row.number > 0 && !row.playing && !row.broken {
        let mut t = Short::default();
        let _ = write!(t, "{}", row.number);
        p.letters.label(p.list, Font::Body, Rect::new(cx - 10.0, at.y, 21.0, at.h), Align::Middle, ink::FAINT, &t);
    }
    let x = at.x + 27.0;
    title(p, Rect { x, w: end - x, ..at }, row, feel, faint);
}
/// Name, larger where the drop magnifies it, and the artist where there is room and something to tell
fn title(p: &mut Pen, r: Rect, row: &Row, feel: Feel, faint: bool) {
    let font = if feel.chosen && feel.t > 0.4 { Font::Title } else { p.font() };
    let w = (p.letters.width(font, row.name) as f32).min(r.w);
    name(p, font, r, Align::Left, if faint { ink::FAINT } else { ink::INK }, row.name);
    let left = r.w - w - 14.0;
    if !row.note.is_empty() && left >= 40.0 {
        let c = if faint { ink::FAINT } else { ink::SOFT };
        p.letters.label(p.list, Font::Body, Rect { x: r.x + r.w - left, w: left, ..r }, Align::Right, c, row.note);
    }
}

/// The disc lies in the groove where another album begins.
fn queued(p: &mut Pen, at: Rect, row: &Row, feel: Feel) {
    let moved = feel.down && feel.t > 0.0;
    let faint = row.past || row.broken;
    let cy = at.y + at.h / 2.0;
    let first = |p: &Pen| {
        let Kind::Song(id) = row.kind else { return false };
        let Some(Kind::Song(before)) =
            p.index.checked_sub(1).and_then(|i| p.m.model.row(Shelf::Queue, i)).map(|r| r.kind)
        else {
            return true;
        };
        let (a, b) = (p.m.model.info(id), p.m.model.info(before));
        (a.album, a.folder) != (b.album, b.folder)
    };
    let tray = super::PLACES.rows[p.large as usize].x;
    if !moved && first(p) {
        put(p.list, &a::DISC_S, tray + 13.0, cy + 1.0, Rgba::WHITE.fade(if row.past { 0.5 } else { 1.0 }));
    }
    // The groove and its discs stay fixed while a label slides out of the tray.
    if let Some(clip) = p.clip.filter(|_| at.x < tray) {
        p.list.clip(Some(Rect { x: tray + 27.0, w: (clip.x + clip.w - tray - 27.0).max(0.0), ..clip }));
    }
    let r = Rect::new(at.x + 27.0, at.y, at.w - 27.0, at.h);
    water(p, r, feel, moved);
    let cx = r.x + 13.0;
    if row.playing {
        put(p.list, &a::MARK_PLAYING, cx, cy + 1.0, Rgba::WHITE);
    } else if row.pushed {
        put(p.list, &a::MARK_DROPLET, cx, cy, Rgba::WHITE);
    } else {
        put(p.list, &a::MARK_DOT, cx, cy, Rgba::WHITE.fade(if row.past { 0.5 } else { 1.0 }));
    }
    let grip = r.x + r.w - 32.0;
    if p.shelf != Shelf::Queue || !row.playing {
        put(p.list, &a::MARK_GRIP, grip + 16.0, cy + 1.0, Rgba::WHITE);
    }
    let mut end = tail(p, at, grip, row, None, faint, if faint { ink::FAINT } else { ink::SOFT });
    if row.pushed {
        let s = p.words.next;
        let w = p.letters.width(Font::Body, s) as f32;
        if end - w < tray + 27.0 {
            return;
        }
        p.letters.label(p.list, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, ink::GOLD, s);
        end -= w + 9.0;
    }
    let x = (r.x + 24.0).max(tray + 30.0);
    if end > x {
        title(p, Rect { x, w: end - x, ..at }, row, feel, faint);
    }
}

/// A case seen from its spine
fn case(p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
    let song = matches!(row.kind, Kind::Song(_));
    let (paper, white) = paper(row.kind);
    // a stack is never quite straight; the chosen one is pulled out towards the eye
    let out = if feel.chosen { feel.t } else { 0.0 };
    let lean = [0.0, 2.0, -1.0, 1.0, -2.0][(p.index % 5) as usize];
    let side = 5.0 * (1.0 - out);
    let x = at.x + libm::roundf(side + lean * (1.0 - out));
    let r = Rect::new(x, at.y, at.w - libm::roundf(2.0 * side), at.h - 1.0);
    let (tint, edge) = if feel.down { (paper.mix(ink::SOFT, 0.2), ink::PRESSED) } else { (paper, Rgba::WHITE) };
    page::case(p.list, r, tint, edge);
    let white = white && out < 0.5;
    if out > 0.0 {
        p.list.nine(&a::DROP, Rect::new(r.x + 5.0, r.y, r.w - 10.0, r.h + 1.0), Rgba::WHITE.fade(0.92 * out), 0.0);
    }
    let (c, note) = if white { (Rgba::WHITE, Rgba::hex(0xD5F2FB)) } else { (ink::INK, ink::SOFT) };
    let c = if row.broken { ink::FAINT } else { c };
    let text = Rect { y: r.y - 0.5, ..r };
    let mut x = r.x + 15.0;
    let mut s = row.name;
    let end = r.x + r.w - 14.0;
    let end = if song {
        tail(p, text, end, row, push, false, note)
    } else if let Some(rest) = s.strip_prefix("↑ ") {
        put(p.list, &a::MARK_UP, x + 5.0, r.y + r.h / 2.0 + 0.5, Rgba::WHITE);
        (x, s) = (x + 15.0, rest);
        end
    } else {
        // an empty folder has no number
        let t = if row.count > 0 { p.words.songs_short(row.count) } else { Short::default() };
        let w = p.letters.width(Font::Body, &t) as f32;
        p.letters.label(p.list, Font::Body, Rect { x: end - w, w: w + 1.0, ..text }, Align::Left, note, &t);
        end - w - 10.0
    };
    if row.playing {
        put(p.list, &a::MARK_PLAYING, x + 5.0, r.y + r.h / 2.0 + 0.5, Rgba::WHITE);
        x += 15.0;
    }
    if matches!(row.kind, Kind::Folder(_)) && !row.name.starts_with("↑ ") {
        // A folder printed on the spine, after the playing mark. The return row has its own arrow.
        let y = r.y + r.h / 2.0 - 3.5;
        for (dx, dy, w, h) in [
            (1.0, 0.0, 4.0, 1.0),
            (0.0, 1.0, 10.0, 1.0),
            (0.0, 2.0, 1.0, 5.0),
            (10.0, 2.0, 1.0, 5.0),
            (0.0, 7.0, 11.0, 1.0),
        ] {
            p.list.rect(Rect::new(x + dx, y + dy, w, h), note, 0.0);
        }
        x += 16.0;
    }
    let font = if out > 0.4 { Font::Title } else { p.font() };
    let w = (p.letters.width(font, s) as f32).min(end - x);
    name(p, font, Rect { x, w: end - x, ..text }, Align::Left, c, s);
    let left = end - x - w - 14.0;
    if left >= 40.0 {
        let at = Rect { x: end - left, w: left, ..text };
        p.letters.label(p.list, Font::Body, at, Align::Right, note, row.note);
    }
}
