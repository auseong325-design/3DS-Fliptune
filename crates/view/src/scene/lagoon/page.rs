// SPDX-License-Identifier: MIT
//! What the lower screen is made of: gel, clear plastic, paper, water.
use super::{ink, pool::progress, rows, PLACES};
pub use crate::build::even;
use crate::{
    art::lagoon as a,
    keys,
    kit::{self, ease},
    model::{Cover, Now, Playing, Shelf},
    skin::{at, Feel, KeyKind, Page, Pen, Sign},
    words::{self, Short},
};
use core::fmt::Write;
use ft_draw::{Align, Blend, Font, List, Nine, Rect, Rgba, Sprite, Type};
use ft_text::turn;

/// How far a picture reaches beyond the thing in it, with its shadow: left, top, right, bottom
pub type Around = [f32; 4];
pub const PLATE: Around = [2.0, 1.0, 2.0, 3.0];
pub const CASE: Around = [1.0, 1.0, 1.0, 3.0];
const SLIT: Around = [1.0, 1.0, 1.0, 2.0];
pub const VEIL: Around = [4.0, 2.0, 4.0, 6.0];
const GEL: Around = [2.0, 1.0, 2.0, 5.0];
const KEY: Around = [1.0, 1.0, 1.0, 3.0];
const SHEET: Around = [4.0, 1.0, 4.0, 5.0];
const STRIP: Around = [2.0, 2.0, 2.0, 3.0];
const FIELD: Around = [1.0; 4];
const PEARL: Around = [5.0, 4.0, 5.0, 8.0];

/// The case or the tray that a list lies in
const PAPER: Rect = Rect::new(7.0, 29.0, 306.0, 174.0);

/// Draws `n` so that the thing in it covers `r`.
pub fn lay(l: &mut List, n: &Nine, r: Rect, [left, up, right, down]: Around, c: Rgba) {
    l.nine(n, Rect::new(r.x - left, r.y - up, r.w + left + right, r.h + up + down), c, 0.0);
}
/// A case seen from its spine; `r` without its shadow
pub fn case(l: &mut List, r: Rect, paper: Rgba, c: Rgba) {
    lay(l, &a::SLIP, r, SLIT, paper);
    // around the paper only: a picture chip fills what is clear as slowly as what is not
    let (s, e) = (&a::SLIT.sprite, a::SLIT.edge.map(|v| v as f32));
    let r = Rect::new(r.x - SLIT[0], r.y - SLIT[1], r.w + SLIT[0] + SLIT[2], r.h + SLIT[1] + SLIT[3]);
    let parts = |at: f32, long: f32, from: u16, size: u16, a: f32, b: f32| {
        let (n, m) = (size as f32, from as f32);
        [(at, a, m, a), (at + a, long - a - b, m + a, n - a - b), (at + long - b, b, m + n - b, b)]
    };
    for (i, (x, w, u, uw)) in parts(r.x, r.w, s.x, s.w, e[0], e[2]).into_iter().enumerate() {
        for (j, (y, h, v, vh)) in parts(r.y, r.h, s.y, s.h, e[1], e[3]).into_iter().enumerate() {
            if (i, j) != (1, 1) {
                let part = Sprite { x: u as u16, y: v as u16, w: uw as u16, h: vh as u16, ..*s };
                l.stretch(&part, Rect::new(x, y, w, h), c, 0.0);
            }
        }
    }
}
/// Middle on middle, on whole points
pub fn put(l: &mut List, s: &Sprite, x: f32, y: f32, c: Rgba) {
    l.sprite(s, libm::floorf(x - s.w as f32 / 2.0 + 0.5), libm::floorf(y - s.h as f32 / 2.0 + 0.5), c, 0.0);
}
/// A name that may run, in the middle of the height of `r`
pub fn name(p: &mut Pen, f: Font, r: Rect, align: Align, c: Rgba, s: &str) {
    let f = if p.letters.word { p.letters.fitting(f, r.w, s) } else { f };
    if p.letters.word && p.letters.spare && p.letters.width(f, s) as f32 > r.w + Type::RIM {
        return;
    }
    let y = r.y + libm::roundf((r.h - p.letters.line(f).1 as f32 - 1.0) / 2.0);
    p.text(f, Rect { y, ..r }, align, c, s);
}
/// A word on a button, small letters when it is too long for the ordinary ones
fn word(p: &mut Pen, r: Rect, c: Rgba, s: &str) {
    let small = p.letters.tabs_small || p.letters.needs_room(Font::Body, s) > r.w;
    p.letters.label(p.list, if small { Font::Small } else { Font::Body }, r, Align::Middle, c, s);
}
/// Letters on the spine of a case: turned, to be read from above to below
fn spine(l: &mut List, t: &mut Type, x: f32, y: f32, room: f32, s: &str) {
    let (n, cut) = ft_text::wrap::fit(s, &|c| t.letter(Font::Small, c), room as i32);
    if cut && turn::needed(s) {
        // the dots stand where the line goes on, which may be at the other end
        t.draw_on(l, Font::Small, Rgba::WHITE, &[&s[..n], "…"].concat(), &|px, py| (x - py, y + px, 0.0));
        return;
    }
    t.draw_on(l, Font::Small, Rgba::WHITE, &s[..n], &|px, py| (x - py, y + px, 0.0));
    if cut {
        let y = y + t.width(Font::Small, &s[..n]) as f32;
        let dots = turn::dots(&s[..n], "");
        t.draw_on(l, Font::Small, Rgba::WHITE, dots.encode_utf8(&mut [0; 4]), &|px, py| (x - py, y + px, 0.0));
    }
}

fn piece(l: &mut List, r: Rect) {
    let s = a::SHORE;
    let part = Sprite { x: s.x + r.x as u16, y: s.y + r.y as u16, w: r.w as u16, h: r.h as u16, ..s };
    l.sprite(&part, r.x, r.y, Rgba::WHITE, 0.0);
}
/// The shore, without the part that something opaque will cover anyway
fn shore(l: &mut List, hole: Rect) {
    let (right, foot) = (hole.x + hole.w, hole.y + hole.h);
    l.blend(Blend::Solid);
    for r in [
        Rect::new(0.0, 0.0, 320.0, hole.y),
        Rect::new(0.0, hole.y, hole.x, hole.h),
        Rect::new(right, hole.y, 320.0 - right, hole.h),
        Rect::new(0.0, foot, 320.0, 240.0 - foot),
    ] {
        piece(l, r);
    }
    l.blend(Blend::Alpha);
}
/// Even through the milky sheet of song details the keys show. The shore under the keys never does.
fn under_keys(l: &mut List) {
    l.blend(Blend::Solid);
    let [(a, y, _), (b, _, _), (c, _, _)] = at::BIG;
    // Stepped inside the solid rims of gel.py's two 68 x 58 buttons and the 94 x 94 one.
    // Distance from the middle, half width of each side button and of the middle button.
    let mut prev = 0.0;
    for (d, side, mid) in [
        (8.0, 31.0, 44.0),
        (16.0, 27.0, 42.0),
        (22.0, 21.0, 39.0),
        (26.0, 14.0, 37.0),
        (33.0, 0.0, 31.0),
        (40.0, 0.0, 21.0),
        (44.0, 0.0, 11.0),
    ] {
        for top in [y - d, y + prev] {
            let mut strip = |x, end| piece(l, Rect::new(x, top, end - x, d - prev));
            if side > 0.0 {
                strip(0.0, a - side);
                strip(a + side, b - mid);
                strip(b + mid, c - side);
                strip(c + side, 320.0);
            } else {
                strip(0.0, b - mid);
                strip(b + mid, 320.0);
            }
        }
        prev = d;
    }
    piece(l, Rect::new(0.0, 0.0, 320.0, y - prev));
    let small = at::SMALL[0].inset(3.0);
    piece(l, Rect::new(0.0, y + prev, 320.0, small.y - y - prev));
    let mut left = 0.0;
    for r in at::SMALL.map(|r| r.inset(3.0)) {
        piece(l, Rect::new(left, r.y, r.x - left, r.h));
        left = r.x + r.w;
    }
    piece(l, Rect::new(left, small.y, 320.0 - left, small.h));
    let foot = small.y + small.h;
    piece(l, Rect::new(0.0, foot, 320.0, 240.0 - foot));
    l.blend(Blend::Alpha);
}
/// The two noses of the lid that hold the paper
fn clips(l: &mut List) {
    [58.0, 232.0].into_iter().for_each(|x| l.sprite(&a::CLIP, x, 29.0, Rgba::WHITE, 0.0));
}
pub fn ground(p: &mut Pen, page: Page) {
    let l = &mut *p.list;
    let paper = match page {
        Page::Shelf => &a::INLAY,
        Page::Queue => &a::TRAY,
        Page::Settings | Page::Lyrics | Page::Equalizer | Page::Wheel => &a::LID,
        Page::Play => return under_keys(l),
        Page::Search | Page::Drawer => return shore(l, Rect::default()),
    };
    shore(l, PAPER.inset(6.0));
    lay(l, paper, PAPER, CASE, Rgba::WHITE);
    match page {
        Page::Shelf => {
            l.sprite(&a::BAND, 27.0, 31.0, Rgba::WHITE, 0.0);
            // the foot of the paper is printed, too: to be seen when a short list leaves it free
            let top = PAPER.y + PAPER.h - 7.0 - a::CODE.h as f32;
            let rows = PLACES.rows[p.large as usize];
            let end = rows.y + p.m.model.rows(p.shelf) as f32 * PLACES.row[p.large as usize];
            if end + 12.0 <= top {
                l.sprite(&a::CODE, rows.x + rows.w - 8.0 - a::CODE.w as f32, top, Rgba::WHITE, 0.0);
            }
        }
        Page::Lyrics => clips(l),
        _ => {}
    }
}

const FRONT: Nine = Nine { sprite: a::TAB, edge: [12, 0, 12, 0], repeat: false };
/// The open tab lies over its neighbours, a little wider than they are, but not wider than the page
fn front(i: usize) -> Rect {
    let r = at::TABS[i];
    let (left, right) = (if i > 0 { 3.0 } else { 0.0 }, if i < 4 { 3.0 } else { 0.0 });
    Rect::new(r.x - left, 0.0, r.w + left + right, a::TAB.h as f32)
}

pub fn tabs(p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
    if p.page == Page::Drawer {
        // the drawer has painted over the shore
        p.list.sprite(&Sprite { h: at::PAPER.y as u16, ..a::SHORE }, 0.0, 0.0, Rgba::WHITE, 0.0);
    }
    for (i, r) in at::TABS.iter().enumerate() {
        if i == now {
            p.list.nine(&FRONT, front(i), Rgba::WHITE, 0.0);
        } else if feel[i].down {
            p.list.sprite(&a::TAB, r.x, 0.0, Rgba::WHITE.fade(0.35), 0.0);
        } else if i > 0 && i - 1 != now {
            p.list.sprite(&a::TAB_LINE, r.x - 2.0, 5.0, Rgba::WHITE, 0.0);
        }
    }
    for (i, r) in at::TABS.into_iter().enumerate() {
        let r = if i == now { front(i) } else { r };
        // the arrow only where the kind of list can be changed
        let (s, more) = names[i].strip_suffix(" ▾").map_or((names[i], false), |s| (s, true));
        let r = Rect::new(r.x + 4.0, 4.0, r.w - 8.0, 23.0);
        let long = more && p.letters.width(Font::Small, s) as f32 > r.w - a::MARK_MORE.w as f32 - 5.0 + Type::RIM;
        let (s, more) = if long { (p.letters.tabs_else, false) } else { (s, more) };
        let c = if i == now { ink::INK } else { Rgba::WHITE };
        if more {
            // name and arrow together stand in the middle, clear of the edges of the tab
            let room = r.w - a::MARK_MORE.w as f32 - 5.0;
            let w = p.letters.width(Font::Body, s) as f32;
            let w =
                if w <= room && !p.letters.tabs_small { w } else { (p.letters.width(Font::Small, s) as f32).min(room) };
            let (gap, arrow) = (((r.w - w) / 6.0).clamp(1.0, 4.0), a::MARK_MORE.w as f32);
            let x = libm::roundf(r.x + (r.w - w - gap - arrow) / 2.0);
            word(p, Rect { x, w, ..r }, c, s);
            put(p.list, &a::MARK_MORE, libm::roundf(x + w + gap) + arrow / 2.0, 16.0, Rgba::WHITE);
        } else {
            word(p, r, c, s);
        }
    }
}

/// `1:12 / 3:20`, its right end at `x`. Returns where it begins
fn times(p: &mut Pen, x: f32, r: Rect, now: &Now) -> f32 {
    let (all, over) = (words::length(now.len_ms), words::time(now.ms));
    let divider = if all.is_empty() { "" } else { " / " };
    let pieces = [(&*over, ink::INK), (divider, ink::SOFT), (&*all, ink::SOFT)];
    let x = x - pieces.iter().map(|s| p.letters.width(Font::Body, s.0) as f32).sum::<f32>();
    let y = p.letters.centre(Font::Body, r).y;
    p.letters.pieces(p.list, Font::Body, x, y, &pieces);
    x
}
pub fn track(p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
    lay(p.list, &a::PLATE, at::TRACK, PLATE, Rgba::WHITE);
    let line = Rect::new(at::LINE.x, at::LINE.y - 1.0, at::LINE.w, 9.0);
    let r = Rect::new(41.0, 36.0, 250.0, 19.0);
    if now.state == Playing::Nothing {
        p.list.nine(&a::TROUGH, line, Rgba::WHITE, 0.0);
        let s = p.words.not_playing;
        let w = p.end.unwrap_or(272.0) - 22.0;
        p.letters.label(p.list, p.font(), Rect { x: 22.0, w, ..r }, Align::Left, ink::FAINT, s);
        return;
    }
    let (x, y) = at::STAR;
    let s = if star.on { &a::STAR } else { &a::STAR_OFF };
    put(p.list, s, x, y + star.down as u32 as f32, if star.down { ink::PRESSED } else { Rgba::WHITE });
    // the drop over the knob tells the time while it is dragged
    let end = if grab.is_none() { times(p, 297.0, r, now) } else { 300.0 };
    let r = Rect { w: p.end.unwrap_or(end - 10.0) - r.x, ..r };
    let f = if p.large { crate::build::titled(p.letters, r.w, now.title) } else { Font::Body };
    let r = if f == Font::SmallTwice { r.moved(0.0, -1.0) } else { r };
    name(p, f, r, Align::Left, ink::INK, now.title);
    let knob = progress(p.list, line, now, grab, &a::FILL);
    if let Some(g) = grab {
        let t = words::time((g.clamp(0.0, 1.0) * now.len_ms as f32) as u32);
        let w = p.letters.width(Font::Title, &t) as f32 + 24.0;
        let r = p.list.place(Rect::new(libm::roundf((knob - w / 2.0).clamp(4.0, 316.0 - w)), 25.0, w, 27.0));
        lay(p.list, &a::PEARL_WIDE, r, PEARL, Rgba::WHITE);
        p.letters.label(p.list, Font::Title, r, Align::Middle, ink::INK, &t);
    }
}

pub fn transport(p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
    let marks = [&a::MARK_PREV, if middle == Sign::Pause { &a::MARK_PAUSE } else { &a::MARK_PLAY }, &a::MARK_NEXT];
    for (i, (x, y, _)) in at::BIG.into_iter().enumerate() {
        let f = feel[i];
        let down = f.down && !f.off;
        let (s, mx, my) = match (i, down) {
            (1, false) => (&a::MIDDLE, 51.0, 50.0),
            (1, true) => (&a::MIDDLE_DOWN, 51.0, 50.0),
            // the colour has run out of a button that does nothing
            (_, _) if f.off => (&a::SIDE_OFF, 38.0, 32.0),
            (_, false) => (&a::SIDE, 38.0, 32.0),
            (_, true) => (&a::SIDE_DOWN, 38.0, 32.0),
        };
        p.list.sprite(s, x - mx, y - my, Rgba::WHITE, 0.0);
        let c = if f.off && i != 1 { ink::DRY } else { Rgba::WHITE };
        put(p.list, marks[i], x, y + 1.0 + down as u32 as f32, c);
    }
}

/// Buttons of gel: ordinary and low ones; at rest, down, on, on and down, not available
const GELS: [[&Nine; 5]; 2] = [
    [&a::PILL, &a::PILL_DOWN, &a::PILL_ON, &a::PILL_ON_DOWN, &a::PILL_OFF],
    [&a::CHIP, &a::CHIP_DOWN, &a::CHIP_ON, &a::CHIP_ON_DOWN, &a::CHIP_OFF],
];
/// Returns the place for its letters and their colour
pub fn gel(l: &mut List, r: Rect, f: Feel) -> (Rect, Rgba) {
    let state = if f.off { 4 } else { 2 * f.on as usize + f.down as usize };
    lay(l, GELS[(r.h < 24.0) as usize][state], r, GEL, Rgba::WHITE);
    let r = Rect::new(r.x + 4.0, r.y + (f.down && !f.off) as u32 as f32, r.w - 8.0, r.h);
    (r, if f.off { ink::FAINT.fade(0.75) } else { ink::INK })
}
pub fn small(p: &mut Pen, at: Rect, name: &str, value: Option<&str>, feel: Feel) {
    let (r, c) = gel(p.list, at, feel);
    let Some(v) = value else {
        if !p.large {
            return word(p, r, c, name);
        }
        let r = crate::build::key_line(p, r, name);
        if crate::build::latched(at, value, feel) {
            let (text, name) = crate::build::beside_lamp(p, Rect { y: r.y, ..at }, true, name);
            put(p.list, &a::MARK_DROPLET, at.x + 7., r.middle().1, Rgba::WHITE);
            return p.letters.label(p.list, Font::Title, text, Align::Middle, c, name);
        }
        let (f, r) = crate::build::word(p, at, r, name);
        return p.letters.label(p.list, f, r, Align::Middle, c, name);
    };
    let ([f, g], one, two) = crate::build::pair(p, at, Rect { x: r.x + 1.0, w: r.w - 2.0, ..r }, name, v);
    p.letters.label(p.list, f, one, Align::Left, c, name);
    p.letters.label(p.list, g, two, Align::Left, if feel.on || feel.off { c } else { ink::SOFT }, v);
}
/// The groups of the settings: first the buttons, then the words on them
pub fn parts(p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
    let gels: [_; 4] = core::array::from_fn(|i| gel(p.list, at[i], feel[i]));
    for ((r, c), name) in gels.into_iter().zip(names) {
        word(p, r, c, name);
    }
}
/// A button above a list, only as wide as its word, at the right end of the place it is touched at
pub fn button(p: &mut Pen, at: Rect, name: &str, feel: Feel) {
    let at = match p.button_room(at, name, 8.0) {
        Ok(room) => room,
        Err(room) => {
            let (_, c) = gel(p.list, at, feel);
            return p.minus(room, c);
        }
    };
    let w = (p.letters.width(Font::Body, name) as f32 + 24.0).clamp(at.w.min(50.0), at.w);
    let (r, c) = gel(p.list, Rect::new(at.x + at.w - w, at.y, w, at.h), feel);
    word(p, r, c, name);
}

/// Name, note and buttons in the print on top of the paper, and the name once more on the spines
pub fn head(p: &mut Pen, name: &str, note: &str, buttons: Option<[Feel; 2]>, places: [Rect; 2], strip: bool) {
    let queue = p.page == Page::Queue;
    let left = if queue { 19.0 } else { 34.0 };
    let end = p.end.unwrap_or(if buttons.is_some() || queue { places[0].x - 6.0 } else { 284.0 });
    let r = Rect::new(left, 31.0, end - left, 21.0);
    let (n, w) = (p.letters.width(Font::Bold, name) as f32, p.letters.width(Font::Small, note) as f32);
    // the note only if the name keeps enough room beside it
    let room = r.w - w - 9.0;
    let beside = !note.is_empty() && room >= if p.letters.word { n } else { n.min(84.0) };
    let end = if beside { n.min(room) } else { r.w };
    self::name(p, Font::Bold, Rect { w: end, ..r }, Align::Left, ink::INK, name);
    if beside {
        let at = Rect::new(r.x + end + 8.0, r.y + 1.0, w + 1.0, r.h);
        p.letters.label(p.list, Font::Small, at, Align::Left, ink::SOFT, note);
    }
    if let Some(feel) = buttons {
        let marks = [(&a::MARK_ALL, p.words.all), (&a::MARK_MIX, p.words.mix)];
        // both words in one size, and with their signs only where both have room beside these
        let room = places[0].w.min(places[1].w) - 4.0;
        let wide =
            |p: &Pen, f| marks.iter().map(|m| m.0.w as f32 + 3.0 + p.letters.width(f, m.1) as f32).fold(0.0, f32::max);
        let font = [Font::Body, Font::Small].into_iter().find(|&f| wide(p, f) <= room);
        for ((at, f), (mark, s)) in places.into_iter().zip(feel).zip(marks) {
            let (r, c) = gel(p.list, at, f);
            let Some(font) = font else {
                word(p, r.inset(2.0), c, s);
                continue;
            };
            let (m, w) = (mark.w as f32, p.letters.width(font, s) as f32);
            let x = r.x + libm::floorf((r.w - m - 3.0 - w) / 2.0);
            put(p.list, mark, x + m / 2.0, r.y + r.h / 2.0, Rgba::WHITE.fade(if f.off { 0.4 } else { 1.0 }));
            // the size is chosen already
            let at = Rect { x: x + m + 3.0, w: p.letters.needs_room(font, s), ..r };
            p.letters.label(p.list, font, at, Align::Left, c, s);
        }
    }
    if !queue {
        spine(p.list, p.letters, 23.0, 38.0, 122.0, name);
        // where the number of a record stands
        if let Some(album) =
            if let Shelf::Album(i) = p.shelf { p.m.model.album(i) } else { None }.filter(|a| a.year > 0)
        {
            let mut year = Short::default();
            let _ = write!(year, "{}", album.year);
            let w = p.letters.width(Font::Small, &year) as f32;
            spine(p.list, p.letters, 23.0, 194.0 - w, w, &year);
        }
        if !strip {
            spine(p.list, p.letters, 306.0, 38.0, 152.0, name);
        }
    }
}

pub fn letters(p: &mut Pen, at: Rect, letters: &[&str], now: Option<usize>, feel: Feel) {
    let step = at.h / letters.len().max(1) as f32;
    let middle = |i: usize| libm::roundf(at.y + step * (i as f32 + 0.5));
    if feel.down {
        p.list.rect(at, Rgba::WHITE.fade(0.16), 0.0);
    }
    if let Some(i) = now {
        p.list.sprite(&a::HERE, at.x, middle(i) - 6.0, Rgba::WHITE, 0.0);
    }
    // letters are nine points high: when many would touch each other, a drop stands for every second one
    let tight = step < 11.0;
    let short = |i: usize| tight && now != Some(i) && (i % 2 == 1 || now.is_some_and(|n| n.abs_diff(i) == 1));
    for i in (0..letters.len()).filter(|&i| short(i)) {
        p.list.rect(Rect::new(at.x + at.w / 2.0 - 1.0, middle(i) - 1.0, 2.0, 2.0), Rgba::WHITE.fade(0.75), 0.0);
    }
    for (i, s) in letters.iter().enumerate().filter(|l| !short(l.0)) {
        let c = if now == Some(i) { ink::INK } else { Rgba::WHITE };
        p.letters.label(p.list, Font::Small, Rect::new(at.x, middle(i) - 6.0, at.w, 12.0), Align::Middle, c, s);
    }
}
/// A drop grows out of the strip and carries the letter
pub fn bubble(p: &mut Pen, y: f32, letter: &str, t: f32) {
    let t = ease(t);
    let (x, y, k) = (297.0 - 40.0 * t, libm::roundf(y.clamp(54.0, 178.0)), 0.3 + 0.7 * t);
    p.list.turned(&a::PEARL, x, y + 2.0, 0.0, k, Rgba::WHITE.fade((t * 2.0).min(1.0)), 0.0);
    let w = p.letters.width(Font::Body, letter) as f32;
    p.letters.twice(p.list, Font::Body, x - w, y - 13.0, ink::INK.fade(t * t), letter);
}
/// A slider of gel: in a groove down the spine of the case, in the rail of the lid, at the wall of the magazine
pub fn scroll(p: &mut Pen, at: Rect, from: f32, to: f32) {
    if p.page == Page::Lyrics {
        // the lines pass under what holds the paper
        clips(p.list);
    }
    let x = libm::roundf(at.x + at.w / 2.0) - 3.0;
    let groove = if p.page == Page::Shelf { ink::UNDER.fade(0.4) } else { ink::FAINT.fade(0.35) };
    p.list.rect(Rect::new(x + 1.0, at.y, 3.0, at.h), groove, 0.0);
    let h = libm::roundf(at.h * (to - from)).max(14.0);
    let y = libm::roundf(at.y + at.h * from).min(at.y + at.h - h);
    p.list.nine(&a::SLIDER, Rect::new(x, y, 5.0, h), Rgba::WHITE, 0.0);
}

/// A case without its disc, and beside it what is missing
pub fn empty(p: &mut Pen, text: &str, note: &str) {
    let x = if p.page == Page::Queue { 54.0 } else { 36.0 };
    p.list.sprite(&a::EMPTY, x, 65.0, Rgba::WHITE, 0.0);
    let (x, w) = (x + 140.0, 290.0 - x - 140.0);
    let mut y = 0.0;
    let mut lines = [("", Font::Body); 7];
    let mut n = 0;
    for (s, f) in [(text, Font::Body), (note, Font::Small)] {
        for r in even(p.letters, f, s, w, 4) {
            if n < lines.len() {
                lines[n] = (s[r].trim_end_matches([' ', '·']), f);
                y += if f == Font::Body { 16.0 } else { 13.0 };
                n += 1;
            }
        }
    }
    let mut y = 126.0 - libm::roundf(y / 2.0);
    for (s, f) in lines.into_iter().take(n) {
        let (h, c) = if f == Font::Body { (16.0, ink::INK) } else { (13.0, ink::SOFT) };
        p.letters.draw(p.list, f, x, y, c, s);
        y += h;
    }
}

/// The cover of an album in a square, or what stands for it
pub fn cover(l: &mut List, c: Option<Cover>, r: Rect, z: f32) {
    match c {
        Some(Cover::Here(tex)) => l.stretch(&Sprite { tex, x: 0, y: 0, w: 128, h: 128, scale: 1 }, r, Rgba::WHITE, z),
        Some(Cover::Coming(Some([a, b]))) => {
            let c = |[r, g, b]: [u8; 3]| Rgba([r, g, b, 255]);
            l.shade(r, c(a), c(b), z);
        }
        _ => l.stretch(&a::NO_COVER, r, Rgba::WHITE, z),
    }
}
pub fn mini(p: &mut Pen, now: &Now, feel: Feel) {
    lay(p.list, &a::PLATE, at::MINI, PLATE, Rgba::WHITE);
    let (bx, by) = at::MINI_BUTTON;
    if now.state == Playing::Nothing {
        let s = p.words.not_playing;
        let r = Rect { x: at::MINI.x + 12.0, ..at::MINI };
        p.letters.label(p.list, p.font(), r, Align::Left, ink::FAINT, s);
        return;
    }
    if feel.chosen {
        lay(p.list, &a::WASH, Rect::new(42.0, 205.0, 222.0, 27.0), [2.0; 4], Rgba::WHITE);
    }
    let r = Rect::new(13.0, 206.0, 26.0, 26.0);
    p.list.rect(r.inset(-1.0), ink::FAINT, 0.0);
    let album = now.album.and_then(|i| p.m.model.album(i));
    cover(p.list, album.map(|a| a.cover), r, 0.0);
    let (ball, mark) = (
        if feel.down { &a::BEAD_DOWN } else { &a::BEAD },
        if now.state == Playing::Yes { &a::MARK_PAUSE_S } else { &a::MARK_PLAY_S },
    );
    p.list.sprite(ball, bx - 14.0, by - 14.0, Rgba::WHITE, 0.0);
    put(p.list, mark, bx, by + feel.down as u32 as f32, Rgba::WHITE);
    let line = Rect::new(47.0, 228.0, 217.0, 2.0);
    p.list.rect(line, ink::FAINT.fade(0.45), 0.0);
    let part = if now.len_ms == 0 { 0.0 } else { crate::build::over(now, None) };
    p.list.rect(Rect { w: libm::roundf(line.w * part), ..line }, ink::LINE, 0.0);
    let r = Rect::new(47.0, 207.0, 217.0, 19.0);
    let end = times(p, r.x + r.w, r, now);
    let r = Rect { w: end - 10.0 - r.x, ..r };
    let f = p.letters.larger(Font::Body, r.w, now.title);
    name(p, f, r, Align::Left, ink::INK, now.title);
}

pub fn line(p: &mut Pen, at: Rect, text: &str, feel: Feel) {
    let h = at.h.min(24.0);
    let r = Rect::new(at.x + 1.0, at.y + libm::floorf((at.h - h) / 2.0), at.w - 2.0, h);
    if feel.on {
        // one glass over all the lines that are sung at once
        let part = text.as_bytes().as_ptr_range();
        let mut whole = p.m.model.lyrics().unwrap_or(&[]).iter().map(|l| l.text.trim_end().as_bytes().as_ptr_range());
        let more = whole.any(|l| l.contains(&part.start) && part.end < l.end);
        let Nine { sprite, edge: [left, top, right, foot], repeat } = a::DROP;
        // the two rows in its middle are the ones that stretch
        let flat = top as u16;
        let from = if p.index == 0 { (0, top, r.y) } else { (flat, 0, at.y) };
        let to = if more { (flat + 2, 0, at.y + at.h) } else { (sprite.h, foot, r.y + r.h) };
        let sprite = Sprite { y: sprite.y + from.0, h: to.0 - from.0, ..sprite };
        let glass = Nine { sprite, edge: [left, from.1, right, to.1], repeat };
        p.list.nine(&glass, Rect { y: from.2, h: to.2 - from.2, ..r }, Rgba::WHITE, 0.0);
    } else if feel.down {
        p.list.nine(&a::WASH, r, Rgba::WHITE, 0.0);
    }
    let c = if feel.on { ink::INK } else { ink::SOFT };
    p.letters.label(p.list, p.font(), at.inset(0.0), Align::Middle, c, text);
}

/// What a key looks like: its picture, and by how much its letter goes down with it
fn cap(kind: KeyKind, feel: Feel) -> &'static Nine {
    match (kind, feel.on, feel.down) {
        _ if feel.off => &a::KEY_OFF,
        (KeyKind::Go, _, false) | (KeyKind::Mode, true, false) => &a::KEY_GREEN,
        (KeyKind::Go, _, true) | (KeyKind::Mode, true, true) => &a::KEY_GREEN_DOWN,
        (KeyKind::Mode | KeyKind::Back, _, false) => &a::KEY_AQUA,
        (KeyKind::Mode | KeyKind::Back, _, true) => &a::KEY_AQUA_DOWN,
        (_, _, false) => &a::KEY_WHITE,
        (_, _, true) => &a::KEY_WHITE_DOWN,
    }
}
pub fn key(p: &mut Pen, at: Rect, name: &str, kind: KeyKind, feel: Feel) {
    let body = |r: Rect| Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 3.0);
    // all keys at rest are drawn with the first one: one order for the picture chip instead of thirty
    if keys::top(at) && p.keys.places().next().is_some_and(|(_, first)| first == at) {
        for (k, r) in p.keys.places() {
            lay(p.list, cap(keys::Keyboard::kind(k), Feel::default()), body(r), KEY, Rgba::WHITE);
        }
    }
    let r = body(at);
    if feel.down || feel.on || feel.off {
        lay(p.list, cap(kind, feel), r, KEY, Rgba::WHITE);
    }
    let down = feel.down && !feel.off;
    let r = Rect::new(r.x + 2.0, r.y - 1.0 + down as u32 as f32, r.w - 4.0, r.h);
    let (x, y) = r.middle();
    match (kind, name) {
        (KeyKind::Back, _) => put(p.list, &a::MARK_BACK, x, y, Rgba::WHITE),
        (_, "⇧") => {
            put(p.list, &a::MARK_SHIFT, x, y - feel.chosen as u32 as f32, Rgba::WHITE);
            if feel.chosen {
                p.list.rect(Rect::new(x - 6.0, y + 7.0, 13.0, 2.0), ink::INK, 0.0);
            }
        }
        // the first row has digits in the corner
        (KeyKind::Letter, _) if at.y < 90.0 => {
            p.letters.label(p.list, Font::Title, r.moved(-2.0, 2.0), Align::Middle, ink::INK, name);
        }
        (KeyKind::Letter, _) => p.letters.label(p.list, Font::Title, r, Align::Middle, ink::INK, name),
        (KeyKind::Space, _) => word(p, r, ink::FAINT, name),
        _ => word(p, r, if feel.off { ink::FAINT.fade(0.75) } else { ink::INK }, name),
    }
}
pub fn typed(p: &mut Pen, text: &str, open: bool, blink: bool) {
    let at = at::TYPED.moved(0.0, -2.0);
    lay(p.list, &a::FIELD, at, FIELD, Rgba::WHITE);
    let left = if p.naming { 10.0 } else { 26.0 };
    if !p.naming {
        put(p.list, &a::MARK_LENS, at.x + 13.0, at.y + 13.0, ink::SOFT);
    }
    let r = Rect::new(at.x + left, at.y, at.w - left - 10.0, at.h);
    // the end stays in sight, and only whole letters
    let t = crate::build::typed(p.letters, Font::Title, Rect { w: r.w - 2.0, ..r }, text, open);
    p.letters.label(p.list, Font::Title, r, Align::Left, ink::INK, t.text);
    if let Some(open) = t.open {
        p.list.rect(Rect { y: r.y + 20.0, ..open }, ink::SOFT, 0.0);
    }
    if blink {
        p.list.rect(Rect::new(t.caret(0.0, 1.0), r.y + 5.0, 1.0, 15.0), ink::INK, 0.0);
    }
}

/// The plate grows out of the edge it was opened at, exactly as far as its choices are to be seen.
pub fn sheet(p: &mut Pen, at: Rect, from: Rect, t: f32) {
    lay(p.list, &a::SHEET, kit::unfold(at, from, t), SHEET, Rgba::WHITE);
}
pub fn choice(p: &mut Pen, at: Rect, name: &str, feel: Feel) {
    let r = Rect::new(at.x + 1.0, at.y + libm::floorf((at.h - 24.0) / 2.0), at.w - 2.0, 24.0);
    if feel.on {
        p.list.nine(&a::DROP, r, Rgba::WHITE, 0.0);
    }
    if (feel.down || feel.chosen) && !feel.off {
        p.list.nine(&a::WASH, r, Rgba::WHITE.fade(if feel.on { 0.6 } else { 1.0 }), 0.0);
    }
    let c = if feel.off { ink::FAINT.fade(0.7) } else { ink::INK };
    let room = Rect::new(at.x + 14.0, at.y, at.w - 28.0, at.h);
    let f = p.font();
    self::name(p, f, room, Align::Left, c, name);
}

/// A groove with the values; the present one is a drop of gel in it. One value alone opens a sheet, and one that is not the
/// present one is a button that does something.
pub fn setting(p: &mut Pen, at: Rect, name: &str, values: &[&str], now: usize, feel: &[Feel]) {
    if feel.iter().any(|f| f.chosen) {
        let r = Rect::new(at.x + 1.0, at.y + 2.0, at.w - 2.0, at.h - 4.0);
        p.list.nine(&a::WASH, r, Rgba::WHITE, 0.0);
    }
    let cells = kit::cells(p.letters, p.large, at, values);
    let n = values.len().min(kit::CELLS);
    let first = if n > 0 { cells[0].x } else { at.x + at.w };
    let font = p.font();
    let touched = feel.first().copied().unwrap_or_default();
    let room = Rect::new(at.x + 8.0, at.y, first - at.x - 14.0, at.h);
    // all pictures before all letters: the picture chip changes between the two only once in a line
    match n {
        0 => self::name(p, font, room, Align::Left, ink::INK, name),
        1 => {
            let c = cells[0];
            let more = now == 0;
            let r = if more { Rect::new(c.x - 14.0, c.y, c.w + 14.0, c.h) } else { c };
            let (t, ink) = gel(p.list, r, Feel { on: false, ..touched });
            if more {
                put(p.list, &a::MARK_MORE, r.x + r.w - 10.0, t.y + t.h / 2.0 + 1.0, Rgba::WHITE);
            }
            let w = if more { t.w - 11.0 } else { t.w };
            self::name(p, font, Rect { w: r.x - room.x - 6.0, ..room }, Align::Left, ink::INK, name);
            p.letters.label(p.list, font, Rect { w, ..t }, Align::Middle, ink, values[0]);
        }
        _ => {
            let last = cells[n - 1];
            let all = Rect::new(first - 1.0, last.y, last.x + last.w - first + 2.0, last.h);
            lay(p.list, &a::FIELD, all, FIELD, Rgba::WHITE);
            for (i, c) in cells[..n].iter().enumerate() {
                let f = feel.get(i).copied().unwrap_or_default();
                if i == now {
                    let r = Rect::new(c.x, c.y + 1.0, c.w, c.h - 2.0);
                    gel(p.list, r, Feel { on: true, down: f.down, ..Feel::default() });
                } else if f.down {
                    p.list.nine(&a::WASH, *c, Rgba::WHITE, 0.0);
                }
            }
            self::name(p, font, room, Align::Left, ink::INK, name);
            for (i, (c, s)) in cells[..n].iter().zip(values).enumerate() {
                let ink = if i == now { ink::INK } else { ink::SOFT };
                p.letters.label(p.list, font, Rect { y: c.y - 0.5, ..*c }, Align::Middle, ink, s);
            }
        }
    }
}
pub fn fact(p: &mut Pen, at: Rect, name: &str, value: &str) {
    // the values stand below each other, only a name longer than its column moves its own
    let font = p.font();
    let f = if p.large { font } else { p.letters.fitting(font, 68.0, name) };
    let x = (p.letters.width(f, name) as f32 + 9.0).clamp(68.0, at.w / 2.0);
    p.letters.label(p.list, f, Rect::new(at.x + 8.0, at.y, x, at.h), Align::Left, ink::SOFT, name);
    self::name(p, font, Rect::new(at.x + x + 12.0, at.y, at.w - x - 20.0, at.h), Align::Left, ink::INK, value);
}
/// Comes up behind the player.
pub fn note(p: &mut Pen, text: &str, t: f32) {
    let f = crate::build::noted(p, text);
    let w = (p.letters.width(f, text) as f32 + 30.0).min(312.0);
    let r = Rect::new(libm::roundf(160.0 - w / 2.0), 204.0 - libm::roundf(27.0 * ease(t)), w, 23.0);
    p.list.clip(Some(Rect::new(0.0, 28.0, 320.0, 174.0)));
    lay(p.list, &a::STRIP, r, STRIP, Rgba::WHITE);
    p.letters.label(p.list, f, Rect::new(r.x + 12.0, r.y, w - 24.0, r.h), Align::Middle, Rgba::WHITE, text);
    p.list.clip(p.clip);
}

/// A strip of letters is shown beside this list.
pub fn strip(p: &Pen) -> bool {
    !p.m.model.heads(rows::heads_of(p.shelf)).is_empty()
}
