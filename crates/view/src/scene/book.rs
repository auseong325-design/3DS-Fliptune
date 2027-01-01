// SPDX-License-Identifier: MIT
//! 펼침책 / Pop-up Book: a village of cut paper above, below it the table on which somebody makes such books: a page sewn into
//! its cover, index tabs, patches held by thread. A list is the table of contents, with dots from name to time and a small
//! picture before each song; what is chosen is a strip pulled out of the page. What is not a song is a sign cut out of
//! coloured paper, the queue the map of a bus line, the answers to a search boards on a sign post.
use crate::{
    art::{self, book::*, book_snd as snd},
    build,
    keys::Keyboard,
    kit,
    model::{Cover, Info, Kind, Now, Playing, Row, Shelf, Status},
    scene::{crates::Dress, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words::{clock, length, time},
};
use alloc::string::String;
use core::{fmt::Write, ops::Range};
use ft_draw::{Align, Blend, Font, List, Nine, Rect, Rgba, Sprite, Tex, Type};
use ft_text::wrap::title;

mod village;
use build::join;
use kit::ease;
use village::{hang, pastel, Village, CREAM, FAINT, INK, NOTE, SHADE};

const RED: Rgba = Rgba::hex(0xBE4232);
const PALE: Rgba = Rgba::hex(0xFCF6E8);
/// Heard already, broken, not possible
const GONE: Rgba = Rgba::hex(0xB09C88);
const PRESSED: Rgba = Rgba::hex(0xE8DCCC);
/// Cream paper under the finger, and where nothing can be done
const HELD: Rgba = Rgba::hex(0xEEDDC6);
const DULL: Rgba = Rgba::hex(0xE6D9C2);
/// Yellow of the thread on the ticket
const GOLD: Rgba = Rgba::hex(0xF6D08C);

/// Papers of the index tabs, for other things to pull
const TABBED: [Rgba; 5] =
    [Rgba::hex(0xA8BE7C), Rgba::hex(0x86BEB0), Rgba::hex(0xF0C878), Rgba::hex(0xEE9A7E), Rgba::hex(0xB4AEDA)];
const TABS: [&Sprite; 5] = [&TAB_PLAY, &TAB_SHELF, &TAB_QUEUE, &TAB_DRAWER, &TAB_SETTINGS];
/// The open page
const PAPER: Rect = Rect::new(3.0, 28.0, 314.0, 172.0);
const PICTURES: [&Sprite; 8] =
    [&ICON_BUS, &ICON_TREE, &ICON_CLOUD, &ICON_HOUSE, &ICON_SUN, &ICON_UMBRELLA, &ICON_CAT, &ICON_BOAT];
const LABELS: [&Nine; 5] = [&LABEL_0, &LABEL_1, &LABEL_2, &LABEL_3, &LABEL_4];
const PLACES: Places = Places {
    rows: [Rect::new(9.0, 54.0, 301.0, 144.0), Rect::new(9.0, 54.0, 301.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(243.0, 2.0, 52.0, 20.0), Rect::new(233.0, 3.0, 62.0, 23.0)],
    letters: Rect::new(294.0, 54.0, 17.0, 144.0),
    all: Rect::new(216.0, 32.0, 44.0, 20.0),
    mix: Rect::new(266.0, 32.0, 44.0, 20.0),
};

pub struct Book {
    village: Village,
    dress: Dress,
    /// The paper of the last key was laid anew, over its digit
    anew: bool,
}
impl Book {
    pub fn new() -> Book {
        Book {
            village: Village::default(),
            anew: false,
            dress: Dress {
                room: ROOM,
                room_z: 11.0,
                ground: 110.0,
                crate_mesh: BOX,
                crate_tex: BOARDS,
                crate_glass: false,
                edge: PALE,
                shadow: SPOT,
                label: LABEL,
                tag: SLIP,
                ink: INK,
                note: NOTE,
                rule: Rgba::hex(0xD8C4A4),
            },
        }
    }
}
impl Default for Book {
    fn default() -> Self {
        Self::new()
    }
}

fn table(l: &mut List, [x, y, w, h]: [u16; 4]) {
    let part = Sprite { x: TABLE.x + x, y: TABLE.y + y, w, h, ..TABLE };
    l.sprite(&part, x as f32, y as f32, Rgba::WHITE, 0.0);
}
/// The open page, sewn into the book at its left edge
fn leaf(l: &mut List) {
    tinted(l, &PAGE, PAPER, CREAM);
    down(l, &GUTTER, PAPER.x, PAPER.y + 1.0, PAPER.y + PAPER.h - 1.0);
}
/// A picture that repeats downwards
fn down(l: &mut List, s: &Sprite, x: f32, from: f32, to: f32) {
    let mut y = from;
    while y < to {
        let h = (to - y).min(s.h as f32);
        l.sprite(&Sprite { h: h as u16, ..*s }, x, y, Rgba::WHITE, 0.0);
        y += h;
    }
}
/// The end of what is pulled out of the page, over its edge
const OUT: f32 = 319.0;

/// A piece of paper that covers `r`; its picture has room for the shadow around it.
fn lay(l: &mut List, n: &Nine, r: Rect) {
    tinted(l, n, r, Rgba::WHITE);
}
/// Paper far above everything else, with a wide shadow
fn high(l: &mut List, r: Rect) {
    l.nine(&SHEET, Rect::new(r.x - 5.0, r.y - 4.0, r.w + 14.0, r.h + 16.0), CREAM, 0.0);
}
fn tinted(l: &mut List, n: &Nine, r: Rect, c: Rgba) {
    l.nine(n, Rect::new(r.x - 2.0, r.y - 2.0, r.w + 6.0, r.h + 7.0), c, 0.0);
}
/// With its middle at (x, y)
fn mark(l: &mut List, s: &Sprite, x: f32, y: f32, c: Rgba) {
    let (w, h) = s.size();
    l.sprite(s, libm::roundf(x - w / 2.0), libm::roundf(y - h / 2.0), c, 0.0);
}
/// A strip pulled out of the page: `t` of the way, from `x` to beyond its edge
fn pull(l: &mut List, x: f32, r: Rect, t: f32, down: bool) {
    let w = OUT - 9.0 * (1.0 - ease(t)) - x;
    tinted(l, &PULL, Rect::new(x, r.y + 1.0, w, r.h - 2.0), if down { PRESSED } else { Rgba::WHITE });
}
/// `f`, or the smallest letters where that would be too wide
fn fitting(p: &Pen, f: Font, s: &str, room: f32) -> Font {
    if p.letters.needs_room(f, s) > room {
        Font::Small
    } else {
        f
    }
}
/// A place in the page that is pressed down by a finger
fn pressed(l: &mut List, r: Rect) {
    l.nine(&SLOT, r, HELD, 0.0);
}
/// Coloured paper without edges, glued flat onto something
fn paper(l: &mut List, r: Rect, c: Rgba) {
    // From the middle of a card, so that it has the same grain and is in one order with other cards
    const FROM: Sprite = Sprite { x: CARD.sprite.x + 8, y: CARD.sprite.y + 8, w: 24, h: 12, ..CARD.sprite };
    let (mut y, right, foot) = (r.y, r.x + r.w, r.y + r.h);
    while y < foot {
        let (mut x, h) = (r.x, (foot - y).min(FROM.h as f32));
        while x < right {
            let w = (right - x).min(FROM.w as f32);
            l.sprite(&Sprite { w: w as u16, h: h as u16, ..FROM }, x, y, c, 0.0);
            x += w;
        }
        y += h;
    }
}
/// The first `w` points of a picture that repeats every 24, again and again
fn run(l: &mut List, s: &Sprite, x: f32, y: f32, w: f32) {
    let mut done = 0.0;
    while done < w {
        let n = (w - done).min(s.w as f32);
        l.sprite(&Sprite { w: n as u16, ..*s }, x + done, y, Rgba::WHITE, 0.0);
        done += n;
    }
}
/// Dots between two places, on the same places in every row
fn dots(l: &mut List, from: f32, to: f32, y: f32) {
    let (a, b) = (libm::ceilf(from / 4.0) * 4.0, libm::floorf(to / 4.0) * 4.0);
    run(l, &DOTS, a, y, b - a);
}
/// Top of a line of letters whose middle is that of `r`, on a whole point
fn top(f: Font, r: Rect) -> f32 {
    let high = match f {
        Font::Small => 11.0,
        Font::Title => 16.0,
        Font::SmallTwice => 22.0,
        Font::BodyTwice => 26.0,
        Font::Pen => 21.0,
        _ => 13.0,
    };
    libm::floorf(r.y + (r.h - high) / 2.0 + 0.5)
}
fn inside(f: Font, r: Rect, left: f32, right: f32) -> Rect {
    Rect::new(r.x + left, top(f, r), (r.w - left - right).max(0.0), 16.0)
}
fn picture(k: Kind) -> &'static Sprite {
    match k {
        Kind::Song(i) => PICTURES[(i.wrapping_mul(0x9E37_79B1) >> 29) as usize],
        Kind::Album(_) => &ICON_ALBUM,
        Kind::Artist(_) => &ICON_ARTIST,
        // each its own picture, like the songs
        Kind::Genre(i) => PICTURES[i as usize % PICTURES.len()],
        Kind::Folder(_) => &ICON_FOLDER,
        Kind::List(_) => &ICON_LIST,
        Kind::Stars => &ICON_STARS,
        Kind::Recent => &ICON_RECENT,
    }
}
fn number(k: Kind) -> u32 {
    match k {
        Kind::Song(i) | Kind::Album(i) => i,
        Kind::Artist(i) | Kind::Genre(i) | Kind::Folder(i) | Kind::List(i) => i + 1,
        Kind::Stars => 1,
        Kind::Recent => 0,
    }
}
/// A cover in a small place: the mean of four looks at it, each a little beside the last, so that nothing glitters
fn cover(l: &mut List, tex: Tex, r: Rect) {
    let size = 128.0;
    let q = size / r.w / 4.0;
    for (i, (dx, dy)) in [(-q, -q), (q, q), (q, -q), (-q, q)].into_iter().enumerate() {
        let c = Rgba::WHITE.fade(1.0 / (i + 1) as f32);
        let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let uv = [(dx, dy), (size + dx, dy), (dx, size + dy), (size + dx, size + dy)];
        l.quad(tex, Blend::Alpha, at, uv, [c; 4], [0.0; 4]);
    }
}
fn album_of(p: &Pen, k: Kind) -> Option<u32> {
    match k {
        Kind::Album(a) => Some(a),
        Kind::Song(_) => p.m.model.find(Shelf::Albums, k),
        _ => None,
    }
}
/// The cover of an album; two papers in its colours while it is on its way; a stamp for everything that has none
fn sleeve(p: &mut Pen, album: Option<u32>, kind: Kind, r: Rect) {
    let known = album.and_then(|a| p.m.model.album(a)).map(|a| a.cover);
    let l = &mut *p.list;
    let seed = match known {
        Some(Cover::Here(t)) => return cover(l, t, r),
        Some(Cover::Coming(Some([a, b]))) => {
            let k = libm::roundf(r.h * 0.65);
            paper(l, Rect { h: k, ..r }, Rgba([a[0], a[1], a[2], 255]));
            return paper(l, Rect::new(r.x, r.y + k, r.w, r.h - k), Rgba([b[0], b[1], b[2], 255]));
        }
        Some(Cover::None { seed }) => seed,
        _ => number(kind),
    };
    // Its teeth are 4 points apart
    let w = libm::ceilf(r.w / 4.0) * 4.0;
    let r = r.inset(libm::floorf((r.w - w) / 2.0));
    tinted(l, &STAMP, Rect { w, h: w, ..r }, pastel(seed));
    let (x, y) = (r.x + w / 2.0, r.y + w / 2.0);
    mark(l, if w > 70.0 { &POSTER } else { picture(kind) }, x, y, Rgba::WHITE);
}

impl Book {
    /// A song in the table of contents
    fn song(&self, p: &mut Pen, r: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let (f, y) = (p.font(), r.y + r.h / 2.0);
        let wide = |p: &Pen, f: Font, s: &str| p.letters.width(f, s) as f32;
        let ms = length(row.ms);
        let (f_end, end, s) = if row.broken { (Font::Body, GONE, p.words.broken) } else { (f, NOTE, &*ms) };
        // From the right: the bookmark, the time, the star; what is left is for the name
        let right = match push {
            Some(push) => push.at.x - 6.0,
            None if row.pushed => r.x + r.w - 29.0,
            None => r.x + r.w - 9.0,
        };
        let from_end = right - wide(p, f_end, s);
        let to = from_end - if row.starred { 16.0 } else { 7.0 };
        let from = r.x + 27.0;
        let note_from = from + wide(p, f, row.name) + 8.0;
        let mut dots_from = note_from - 3.0;
        let room = to - note_from - 5.0;
        let note = if room <= 30.0 { "" } else { row.note };
        if !note.is_empty() {
            dots_from = note_from + wide(p, Font::Body, note).min(room) + 4.0;
        }

        if feel.chosen {
            pull(p.list, r.x, r, feel.t, feel.down);
        } else {
            if feel.down {
                pressed(p.list, r.inset(1.0));
            }
            dots(p.list, dots_from, to, y + 3.0);
        }
        let icon = if row.playing { &ICON_NOW } else { picture(row.kind) };
        mark(p.list, icon, r.x + 13.0, y, if row.broken { Rgba::WHITE.fade(0.45) } else { Rgba::WHITE });
        if row.starred {
            mark(p.list, &STAR_TINY, to + 7.0, y - 1.0, Rgba::WHITE);
        }
        if row.pushed && push.is_none() {
            lay(p.list, &RIBBON_IN, Rect::new(right + 6.0, y - 5.0, 16.0, 10.0));
        }
        if let Some(push) = push {
            ribbon(p, push, row.pushed);
        }

        let (ink, pale) = match row {
            Row { broken: true, .. } => (GONE, GONE),
            Row { playing: true, .. } => (RED, FAINT),
            _ => (INK, FAINT),
        };
        p.letters.draw(p.list, f_end, from_end, top(f_end, r), end, s);
        p.text(f, Rect::new(from, top(f, r), to - 4.0 - from, 16.0), Align::Left, ink, row.name);
        let at = Rect { x: note_from, w: room, ..r };
        p.letters.label(p.list, Font::Body, at, Align::Left, pale, note);
    }
    /// Anything that has songs inside: a sign of coloured paper
    fn label(&self, p: &mut Pen, r: Rect, row: &Row, feel: Feel) {
        let f = p.font();
        let out = if feel.chosen { 8.0 * ease(feel.t) } else { 0.0 };
        let r = Rect::new(r.x + 3.0 + out, r.y + 1.0 + feel.down as u8 as f32, r.w - 11.0, r.h - 3.0);
        let nine = if feel.chosen { &LABEL_CHOSEN } else { LABELS[number(row.kind) as usize % LABELS.len()] };
        tinted(p.list, nine, r, if feel.down { PRESSED } else { Rgba::WHITE });
        let up = matches!(row.kind, Kind::Folder(_)) && row.name.starts_with('↑');
        let icon = if up {
            &ICON_UP
        } else if row.playing {
            &ICON_NOW
        } else {
            picture(row.kind)
        };
        mark(p.list, icon, r.x + 14.0, r.y + r.h / 2.0, Rgba::WHITE);
        let mut left = 28.0;
        if row.playing && !up {
            // the mark first, then what the song is in
            mark(p.list, picture(row.kind), r.x + 34.0, r.y + r.h / 2.0, Rgba::WHITE);
            left += 20.0;
        }
        let (ink, note) = if feel.chosen { (PALE, GOLD) } else { (INK, Rgba::hex(0x7E5848)) };
        let mut right = 20.0;
        if row.count > 0 {
            let s = p.words.songs(row.count);
            p.letters.draw_in(p.list, Font::Body, inside(Font::Body, r, 28.0, right), Align::Right, note, &s);
            right += p.letters.width(Font::Body, &s) as f32 + 8.0;
        }
        let name = if up { row.name.trim_start_matches(['↑', ' ']) } else { row.name };
        let at = inside(f, r, left, right);
        p.text(f, at, Align::Left, ink, name);
        let x = p.letters.width(f, name) as f32 + 8.0;
        if !row.note.is_empty() && at.w - x > 30.0 {
            let at = Rect { x: at.x + x, w: at.w - x, ..r };
            p.letters.label(p.list, Font::Body, at, Align::Left, note, row.note);
        }
    }
    /// How many there are of each kind, on the front edge of the book
    fn counts(&self, p: &mut Pen, total: u32) {
        p.list.sprite(&STRIP, -8.0, 216.0, Rgba::WHITE, 0.0);
        if total == 0 {
            return;
        }
        let s = p.words.answers(p.m.model.found());
        p.letters.draw_in(p.list, Font::Body, Rect::new(16.0, 222.0, 368.0, 14.0), Align::Middle, FAINT, &s);
    }
    /// One of several answers on its board. `found`: the letters that were typed
    fn answer(&self, p: &mut Pen, r: Rect, row: &Row, found: Option<Range<usize>>, few: bool, on: bool) {
        let (ink, note) = if on { (PALE, GOLD) } else { (INK, NOTE) };
        let s = size_of(p, row);
        let w = p.letters.width(Font::Body, &s) as f32;
        // Between the nails
        let (left, right) = (r.x + if few { 82.0 } else { 58.0 }, 318.0 + r.x - 40.0);
        let f = if few { Font::Title } else { Font::Body };
        let mut at = Rect::new(left, top(f, r), right - left - w - 8.0, 16.0);
        p.letters.label(p.list, Font::Body, Rect::new(left, r.y, right - left, r.h), Align::Right, note, &s);
        if few {
            sleeve(p, album_of(p, row.kind), row.kind, Rect::new(r.x + 34.0, r.y + 6.0, 38.0, 38.0));
            at.y = r.y + 7.0;
            p.letters.draw_in(p.list, Font::Body, Rect { y: r.y + 29.0, ..at }, Align::Left, note, row.note);
        } else {
            mark(p.list, picture(row.kind), r.x + 42.0, r.y + r.h / 2.0, Rgba::WHITE);
            let x = p.letters.width(f, row.name) as f32 + 8.0;
            if at.w - x > 24.0 {
                p.letters.draw_in(
                    p.list,
                    Font::Body,
                    Rect::new(at.x + x, at.y, at.w - x, 16.0),
                    Align::Left,
                    note,
                    row.note,
                );
            }
        }
        if let Some((a, b)) = found.and_then(|k| p.letters.part(f, at.w, row.name, k)) {
            let b = b - a;
            let y = at.y + if few { 15.0 } else { 12.0 };
            if on {
                p.list.rect(Rect::new(at.x + a, y + 1.0, b, 1.0), GOLD, 0.0);
            } else {
                run(p.list, &UNDERLINE, at.x + a, y, b);
            }
        }
        p.letters.draw_in(p.list, f, at, Align::Left, ink, row.name);
    }
    /// The only answer: its cover, and everything that is known about it
    fn one(&self, p: &mut Pen, r: Rect, row: &Row, found: &Option<Range<usize>>) {
        let c = Rect::new(r.x + 34.0, r.y + 14.0, 88.0, 88.0);
        sleeve(p, album_of(p, row.kind), row.kind, c);
        let (x, right) = (c.x + c.w + 14.0, r.x + 280.0);
        let line = |y: f32| Rect::new(x, y, right - x, 16.0);
        let t = &mut *p.letters;
        let lines = |t: &Type, f: Font| title(row.name, &|c| t.letter(f, c), (right - x) as i32, 3);
        // Two lines, or up to three of smaller letters if it needs them; then everything stands closer
        let (mut f, mut step) = (Font::Title, 19.0);
        let mut name = lines(t, f);
        if name.len() > 2 {
            (f, step) = (Font::Body, 16.0);
            name = lines(t, f);
        }
        let up = t.up(Font::Title);
        if t.large {
            let whole = crate::build::even(t, up, row.name, right - x, 2);
            let fits = whole.last().is_none_or(|l| t.width(up, &row.name[l.clone()]) as f32 <= right - x);
            if fits && ft_text::wrap::broken(row.name, &whole) == 0 {
                (f, step, name) = (up, 22.0, whole);
            }
        }
        let mut y = r.y + [21.0, 13.0, 9.0][name.len().clamp(1, 3) - 1];
        // two lines of the largest letters leave room for ordinary ones below them, a little closer to the edge
        let tall = f == up && t.large && name.len() > 1;
        y -= if tall { 5.0 } else { 0.0 };
        let ordinary = tall || f == Font::Body;
        for (i, k) in name.iter().enumerate() {
            let low = match f {
                Font::SmallTwice => 20.0,
                Font::Title => 15.0,
                _ => 12.0,
            };
            // What does not fit even then is cut at the end of the third
            let part = k.start..if i == 2 { row.name.len() } else { k.end };
            if let Some((a, b)) = crate::build::under(t, f, right - x, row.name, part.clone(), found) {
                run(p.list, &UNDERLINE, x + a, y + low, b - a);
            }
            t.draw_in(p.list, f, line(y), Align::Left, INK, &ft_text::turn::line(row.name, part));
            y += step;
        }
        y += 4.0;
        let info = match row.kind {
            Kind::Song(i) => p.m.model.info(i),
            _ => Info::default(),
        };
        let mut last = size_of(p, row);
        let year = match row.kind {
            Kind::Album(a) => p.m.model.album(a).map_or(0, |a| a.year),
            _ => info.year,
        };
        if year > 0 {
            if !last.is_empty() {
                last.push_str(" · ");
            }
            let _ = write!(last, "{year}");
        }
        let facts = [row.note, info.album, &last];
        let small = if ordinary { Font::Body } else { crate::build::one_size(p.letters, right - x, &facts) };
        for (s, c) in [(row.note, NOTE), (info.album, FAINT), (&last, FAINT)] {
            if !s.is_empty() {
                p.letters.draw_in(p.list, small, line(y), Align::Left, c, s);
                y += step.min(if small == Font::Body { 17.0 } else { 18.0 });
            }
        }
    }
    /// The line on the map: behind the bus the way that has been gone, before it the one to come
    fn way(&self, p: &mut Pen, r: Rect, row: &Row) {
        let (x, y) = (r.x + 14.0, libm::roundf(r.y + r.h / 2.0));
        let (first, last) = (p.index == 0, p.index + 1 == p.m.model.rows(Shelf::Queue));
        let (a, b) = (if first { y } else { r.y }, if last { y } else { r.y + r.h });
        let line = |l: &mut List, s: &Sprite, a: f32, b: f32| down(l, s, x - 4.0, a, b);
        if row.past {
            line(p.list, &LINE_PAST, a, b);
        } else if row.playing {
            line(p.list, &LINE_PAST, a, y);
            line(p.list, &LINE, y, b);
        } else {
            line(p.list, &LINE, a, b);
        }
        let halt = if row.past {
            &HALT_PAST
        } else if row.pushed {
            &HALT_NEXT
        } else {
            &HALT_STOP
        };
        mark(p.list, if row.playing { &ICON_BUS } else { halt }, x, y, Rgba::WHITE);
    }
    /// A stop on the map of the line. True when it has been taken off the map and lies over others
    fn halt(&self, p: &mut Pen, r: Rect, row: &Row, feel: Feel) -> bool {
        let f = p.font();
        let y = libm::roundf(r.y + r.h / 2.0);
        let map = Rect { x: PLACES.rows[0].x, ..r };
        let away = r.x < map.x;
        if away {
            self.way(p, map, row);
        }
        let over = away || feel.down && feel.t > 0.0;
        if over {
            let strip = Rect::new(r.x + 24.0, r.y, r.w - 26.0, r.h - 1.0);
            high(p.list, strip.moved(0.0, -1.0));
        } else {
            self.way(p, r, row);
            if feel.chosen {
                pull(p.list, r.x + 28.0, r, feel.t, feel.down);
            }
        }
        // The flag travels as far as the binding, then stays whole on the sliding paper.
        let flag = (r.x + 25.0).max(map.x + 2.0);
        let flag_width = if row.pushed { p.letters.width(Font::Body, p.words.next) as f32 + 22.0 } else { 0.0 };
        let left = if row.pushed { flag + flag_width + 3.0 } else { (r.x + 34.0).max(map.x + 4.0) };
        if p.shelf != Shelf::Queue || !row.playing {
            mark(p.list, &GRIP, r.x + r.w - 18.0, y, if row.past { Rgba::WHITE.fade(0.5) } else { Rgba::WHITE });
        }

        let (ink, pale, note) = match row {
            Row { broken: true, .. } | Row { past: true, .. } => (GONE, GONE, GONE),
            Row { playing: true, .. } => (RED, FAINT, NOTE),
            _ => (INK, FAINT, NOTE),
        };
        let ms = length(row.ms);
        let (f_end, s) = if row.broken { (Font::Body, p.words.broken) } else { (f, &*ms) };
        let w = p.letters.width(f_end, s) as f32;
        let end = r.x + r.w - 34.0 - w;
        if row.pushed && left <= end {
            p.list.nine(&FLAG, Rect::new(flag, y - 9.0, flag_width, 20.0), Rgba::WHITE, 0.0);
            p.letters.draw(p.list, Font::Body, flag + 8.0, y - 6.0, INK, p.words.next);
        }
        p.letters.draw(p.list, f_end, end, top(f_end, r), note, s);
        if left + 6.0 >= end {
            return over;
        }
        p.text(f, Rect::new(left, top(f, r), end - left - 6.0, 16.0), Align::Left, ink, row.name);
        let x = p.letters.width(f, row.name) as f32 + 8.0;
        let room = end - left - 8.0 - x;
        if room > 30.0 {
            let at = Rect { x: left + x, w: room, ..r };
            p.letters.label(p.list, Font::Body, at, Align::Left, pale, row.note);
        }
        over
    }
}
/// Where the posts stand that carry the answers
const POSTS: [f32; 2] = [58.0, 326.0];
fn posts(l: &mut List, from: f32) {
    for x in POSTS {
        down(l, &POST, x, from, 216.0);
    }
}
/// How long a song is, or how many songs are inside
fn size_of(p: &Pen, row: &Row) -> String {
    match row.kind {
        Kind::Song(_) => String::from(&*length(row.ms)),
        _ => p.words.songs(row.count),
    }
}
/// A small card on the table, pressed, on or dull. Where it lies now
fn card(l: &mut List, at: Rect, feel: Feel) -> Rect {
    let at = at.moved(0.0, if feel.down { 1.0 } else { 0.0 });
    match (feel.off, feel.on, feel.down) {
        (true, ..) => tinted(l, &CARD_DOWN, at, DULL),
        (_, true, false) => lay(l, &CARD_ON, at),
        (_, true, true) => lay(l, &CARD_ON_DOWN, at),
        (_, false, false) => tinted(l, &CARD, at, CREAM),
        (_, false, true) => tinted(l, &CARD_DOWN, at, HELD),
    }
    at
}
/// The paper of a key, in the 30x34 points where it is touched
fn key(l: &mut List, at: Rect, kind: KeyKind, feel: Feel) {
    // What can not be pressed is cut out of dull paper, whatever it is for
    let cream = !feel.on && (feel.off || matches!(kind, KeyKind::Letter | KeyKind::Space));
    let [up, down] = match kind {
        _ if feel.on => [&KEY_ON, &KEY_ON_DOWN],
        _ if cream => [&KEY, &KEY_DOWN],
        KeyKind::Mode => [&KEY_TEAL, &KEY_TEAL_DOWN],
        KeyKind::Back => [&KEY_CORAL, &KEY_CORAL_DOWN],
        _ => [&KEY_GREEN, &KEY_GREEN_DOWN],
    };
    let c = match (cream, feel.down) {
        (true, _) if feel.off => DULL,
        (true, true) => HELD,
        (true, false) => CREAM,
        _ => Rgba::WHITE,
    };
    let r = at.inset(1.0).moved(0.0, feel.down as u8 as f32);
    tinted(l, if feel.down || feel.off { down } else { up }, r, c);
}
fn corner(p: &mut Pen, at: Rect, digit: &str) {
    p.letters.draw(p.list, Font::Small, at.x + at.w - 8.0, at.y + 2.0, FAINT, digit);
}
/// The bookmark at the end of a chosen song. Once it is in, it hangs out over the edge of the page.
fn ribbon(p: &mut Pen, push: Push, pushed: bool) {
    let r = push.at;
    let t = ease(push.feel.t);
    let (n, name, c) = if pushed { (&RIBBON_IN, p.words.pushed, PALE) } else { (&RIBBON, p.words.push, PALE) };
    let long = if pushed { 6.0 * t } else { 0.0 };
    let r = Rect::new(r.x, r.y + push.feel.down as u8 as f32, r.w + long, r.h);
    tinted(p.list, n, r, if push.feel.down { PRESSED } else { Rgba::WHITE });
    p.letters.label(p.list, Font::Body, Rect { w: push.at.w - 2.0, ..r }, Align::Middle, c, name);
}

impl Theme for Book {
    fn name(&self) -> [&'static str; 2] {
        ["펼침책", "Pop-up Book"]
    }
    fn group(&self) -> u16 {
        art::BOOK
    }
    fn places(&self) -> &Places {
        &PLACES
    }
    fn scene(&mut self) -> &mut dyn Scene {
        &mut self.village
    }
    fn dress(&self) -> &Dress {
        &self.dress
    }

    fn ground(&mut self, p: &mut Pen, page: Page) {
        let l = &mut *p.list;
        l.blend(Blend::Solid);
        // Only what is not under the page; in the search `typed` knows whether there is one
        let seen: &[[u16; 4]] = match page {
            Page::Play => &[[0, 0, 320, 31], [0, 79, 320, 161]],
            Page::Drawer => &[[0, 0, 320, 240]],
            _ => &[[0, 0, 320, 31], [0, 31, 6, 166], [314, 31, 6, 166], [0, 197, 320, 43]],
        };
        seen.iter().for_each(|&part| table(l, part));
        l.blend(Blend::Alpha);
        match page {
            Page::Play => l.nine(&BAND, Rect::new(-6.0, 27.0, 332.0, BAND.sprite.h as f32), CREAM, 0.0),
            Page::Search | Page::Drawer => {}
            _ => leaf(l),
        }
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for i in 0..5 {
            let (open, x) = (i == now, 64.0 * i as f32);
            let down = feel[i].down && !open;
            let s = if open { &TAB_OPEN } else { TABS[i] };
            let c = if open { CREAM } else { Rgba::WHITE };
            p.list.sprite(s, x, down as u8 as f32, if down { PRESSED } else { c }, 0.0);
        }
        // the one with the arrow last: all letters are one order then
        for i in [0, 2, 3, 4, 1] {
            let name = names[i];
            let y = 9.0 - (i == now) as u8 as f32 + (feel[i].down && i != now) as u8 as f32;
            let r = Rect::new(64.0 * i as f32 + 3.0, y, 58.0, 14.0);
            kit::tab(p.list, p.letters, &[Font::Body, Font::Small], r, if i == now { RED } else { INK }, name);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let (sx, sy) = at::STAR;
        let nothing = now.state == Playing::Nothing;
        if !nothing {
            let s = if star.on { &STAR_ON } else { &STAR_OFF };
            mark(p.list, s, sx, sy + star.down as u8 as f32, if star.down { PRESSED } else { Rgba::WHITE });
        }
        let len = now.len_ms.max(1) as f32;
        let r = at::LINE;
        let place = if now.len_ms == 0 { 0.0 } else { build::over(now, grab) };
        let x = r.x + r.w * place;
        let callout = libm::roundf(x.clamp(40.0, 280.0));
        let there = p.list.place(Rect::new(callout - 37.0, 26.0, CALLOUT.size().0, CALLOUT.size().1));
        // Title, and the time at the right end
        let (now_at, all) = (time(now.ms), length(now.len_ms));
        let divider = if all.is_empty() { "" } else { " / " };
        let wide = p.letters.width(Font::Body, &now_at)
            + p.letters.width(Font::Body, divider)
            + p.letters.width(Font::Body, &all);
        let from = 302.0 - wide as f32;
        if nothing {
            let r = Rect::new(22.0, 36.0, p.end.unwrap_or(298.0) - 22.0, 16.0);
            p.letters.label(p.list, p.font(), r, Align::Left, FAINT, now.title);
        } else {
            // Not where the time under the finger hides a part of it
            if grab.is_none() || there.x + 75.0 < from {
                p.letters.pieces(p.list, Font::Body, from, 38.0, &[(&*now_at, NOTE), (divider, GONE), (&*all, NOTE)]);
            }
            let r = Rect::new(39.0, 36.0, p.end.unwrap_or(from - 10.0) - 39.0, 16.0);
            let f = crate::build::titled(p.letters, r.w, now.title);
            p.text(
                f,
                if f == Font::Title { r } else { p.letters.centre(f, r).moved(0.0, -1.0) },
                Align::Left,
                INK,
                now.title,
            );
        }
        // Stitches: red as far as the song has come
        let n = (r.w / 8.0) as i32;
        for i in 0..=n {
            let a = r.x - 2.0 + 8.0 * i as f32;
            let s = if a + 2.0 < x && !nothing { &STITCH_PAST } else { &STITCH };
            p.list.sprite(s, a, 60.0, Rgba::WHITE, 0.0);
        }
        if nothing {
            return;
        }
        let line = |ms: u32| libm::roundf(r.x + r.w * (ms as f32 / len).min(1.0));
        // Each letter under its line, or beside it where both have no room
        let near = matches!(now.ab, (Some(a), Some(b)) if line(b) - line(a) < 12.0);
        let [a, b] = if near { [(-24.0, Align::Right), (2.0, Align::Left)] } else { [(-10.0, Align::Middle); 2] };
        for (ms, name, (from, side)) in [(now.ab.0, "A", a), (now.ab.1, "B", b)] {
            let Some(x) = ms.map(line) else { continue };
            p.list.rect(Rect::new(x, 57.0, 1.0, 12.0), NOTE, 0.0);
            p.letters.draw_in(p.list, Font::Small, Rect::new(x + from, 69.0, 22.0, 12.0), side, NOTE, name);
        }
        mark(p.list, &BEAD, x + 0.5, 63.0, if grab.is_some() { PRESSED } else { Rgba::WHITE });
        if grab.is_some() {
            // Out of the bead, up to where no finger covers it, but not under the tabs
            p.list.sprite(&CALLOUT, there.x, there.y, Rgba::WHITE, 0.0);
            let r = p.list.place(Rect::new(callout - 34.0, 28.0, 66.0, 25.0));
            p.letters.label(p.list, Font::Title, r, Align::Middle, PALE, &time((place * len) as u32));
        }
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        for (i, f) in feel.iter().enumerate() {
            let (x, y, _) = at::BIG[i];
            let s = match (i, f.down) {
                (1, false) => &PATCH_BIG,
                (1, true) => &PATCH_BIG_DOWN,
                (_, false) => &PATCH,
                (_, true) => &PATCH_DOWN,
            };
            // The picture has more room for the shadow at the right and below
            let down = f.down as u8 as f32;
            mark(p.list, s, x + 1.0, y + 1.5 + 2.0 * down, if f.off { Rgba::WHITE.fade(0.55) } else { Rgba::WHITE });
        }
        for (i, f) in feel.iter().enumerate() {
            let (x, y, _) = at::BIG[i];
            let sign = match (i, middle) {
                (0, _) => &MARK_PREV,
                (2, _) => &MARK_NEXT,
                (_, Sign::Pause) => &MARK_PAUSE,
                _ => &MARK_PLAY,
            };
            let down = f.down as u8 as f32;
            mark(p.list, sign, x, y + 2.0 * down, if f.off { Rgba::WHITE.fade(0.55) } else { Rgba::WHITE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, name: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let latched = crate::build::latched(at, value, feel);
        let at = card(p.list, at, feel);
        let ink = if feel.off { GONE } else { INK };
        let Some(v) = value else {
            let (f, mut r) = build::word(p, at, at.inset(3.0), name);
            if latched {
                if p.words.tongue.script != ft_text::tongue::Script::Thai {
                    r = build::over_lamp(p, r);
                }
                mark(p.list, &UNDERLINE, at.middle().0, at.y + at.h - 3., Rgba::WHITE);
            } else {
                r = build::key_line(p, r, name);
            }
            p.letters.label(p.list, f, r, Align::Middle, if p.large && feel.on && !latched { RED } else { ink }, name);
            return join(p.list, from);
        };
        let red = if feel.on || feel.off { ink } else { RED };
        if p.large {
            let ([f, g], one, two) = crate::build::pair(p, at, at.inset(3.0), name, v);
            p.letters.label(p.list, f, one, Align::Left, ink, name);
            p.letters.label(p.list, g, two, Align::Left, red, v);
            return join(p.list, from);
        }
        let wide = |f: Font| {
            (p.letters.width(f, name) as f32, p.letters.letter(f, ' ') as f32 + 1.0, p.letters.width(f, v) as f32)
        };
        let mut f = Font::Body;
        let (mut a, mut gap, mut b) = wide(f);
        // both buttons with a value have the same shape
        if crate::build::longest_pair(p, f) + gap > at.w - 8.0 {
            f = Font::Small;
            (a, gap, b) = wide(f);
        }
        if crate::build::longest_pair(p, f) + gap > at.w - 4.0 {
            // above each other
            let ([f, _], one, two) = crate::build::pair(p, at, at.inset(3.0), name, v);
            p.letters.label(p.list, f, one, Align::Left, ink, name);
            p.letters.label(p.list, f, two, Align::Left, red, v);
            return join(p.list, from);
        }
        let x = libm::roundf(at.x + (at.w - a - b - gap) / 2.0);
        let y = top(f, at);
        p.letters.draw(p.list, f, x, y, ink, name);
        p.letters.draw(p.list, f, x + a + gap, y, red, v);
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, name: &str, note: &str, buttons: Option<[Feel; 2]>) {
        let end = p.end.map_or(if buttons.is_some() { PLACES.all.x - 8.0 } else { 306.0 }, |x| x - 2.0);
        let whole = p.letters.width(Font::Bold, name) as f32;
        let room = |note: &str| match note {
            "" => end - 18.0,
            _ => end - 27.0 - p.letters.width(Font::Body, note) as f32,
        };
        // How many there are says more than how long they last, and the name more than both
        let mut note = note;
        if whole > room(note) {
            note = note.split(" · ").next().unwrap_or(note);
        }
        // a word of the app stands whole in any language
        if (if p.letters.word { whole } else { whole.min(72.0) }) > room(note) {
            note = "";
        }
        let left = room(note);
        let w = whole.min(left);
        if !(p.letters.word && p.letters.spare && whole > left) {
            p.text(Font::Bold, Rect::new(18.0, 36.0, left, 16.0), Align::Left, INK, name);
        }
        p.letters.draw(p.list, Font::Body, 18.0 + w + 9.0, 36.0, NOTE, note);
        if let Some(feel) = buttons {
            for (r, name, f) in [(PLACES.all, p.words.all, feel[0]), (PLACES.mix, p.words.mix, feel[1])] {
                self.small(p, r, name, None, f);
            }
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let from = p.list.cmds.len();
        // Taken off the map: it lies over the other rows
        let mut over = false;
        match row.kind {
            _ if p.page == Page::Queue => over = self.halt(p, at, row, feel),
            Kind::Song(_) => self.song(p, at, row, feel, push),
            _ => self.label(p, at, row, feel),
        }
        if !over {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, _feel: Feel) {
        let r = PLACES.letters;
        lay(p.list, &INDEX, r);
        let step = r.h / letters.len().max(1) as f32;
        let line = |i: usize| Rect::new(r.x, r.y + step * i as f32, r.w, step);
        if let Some(i) = now.filter(|&i| i < letters.len()) {
            // Red paper, from the sign of what is chosen
            let red = Sprite {
                x: LABEL_CHOSEN.sprite.x + 6,
                y: LABEL_CHOSEN.sprite.y + 7,
                w: 16,
                h: 11,
                ..LABEL_CHOSEN.sprite
            };
            p.list.sprite(&red, r.x + 1.0, libm::roundf(line(i).y + step / 2.0) - 6.0, Rgba::WHITE, 0.0);
        }
        let from = p.list.cmds.len();
        for (i, s) in letters.iter().enumerate() {
            let ink = if now == Some(i) { PALE } else { Rgba::hex(0x54706A) };
            p.letters.label(p.list, Font::Small, line(i), Align::Middle, ink, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = PLACES.letters;
        let x = libm::roundf(r.x - 52.0 + 10.0 * (1.0 - ease(t)));
        let y = libm::roundf(y.clamp(r.y, r.y + r.h) - 20.0);
        p.list.sprite(&BUBBLE, x, y, Rgba::WHITE.fade(t * 2.0), 0.0);
        // Twice as large as in a list
        let w = p.letters.width(Font::Body, letter) as f32;
        let (x, y) = (x + 21.5 - w, y + 7.0);
        p.letters.draw_on(p.list, Font::Body, PALE.fade(t * 2.0), letter, &|u, v| (x + 2.0 * u, y + 2.0 * v, 0.0));
    }
    fn scroll(&mut self, p: &mut Pen, at: Rect, from: f32, to: f32) {
        // An index tab that looks out of the page
        let x = PAPER.x + PAPER.w - 3.0;
        let h = libm::roundf(at.h * (to - from)).max(12.0);
        let y = libm::roundf(at.y + (at.h - h) * (from / (1.0 - (to - from)).max(0.001)).clamp(0.0, 1.0));
        lay(p.list, &INDEX, Rect::new(x, y, 5.0, h));
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        p.list.sprite(&STANDS, 42.0, 54.0, Rgba::WHITE, 0.0);
        p.letters.draw_in(p.list, Font::Title, Rect::new(16.0, 146.0, 288.0, 16.0), Align::Middle, INK, text);
        p.letters.draw_in(p.list, Font::Small, Rect::new(16.0, 168.0, 288.0, 12.0), Align::Middle, FAINT, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        let r = at::MINI;
        tinted(p.list, &TICKET, r, if feel.chosen { PRESSED } else { Rgba::WHITE });
        if now.state != Playing::Nothing {
            sleeve(p, now.album, Kind::Song(now.id), Rect::new(r.x + 4.0, r.y + 3.0, 26.0, 26.0));
        }
        let stamp = now.album.and_then(|a| p.m.model.album(a)).is_none_or(|a| matches!(a.cover, Cover::None { .. }));
        if !stamp || now.state == Playing::Nothing {
            p.list.sprite(&CORNERS, r.x + 1.0, r.y, Rgba::WHITE, 0.0);
        }
        let nothing = now.state == Playing::Nothing;
        let (x, y) = at::MINI_BUTTON;
        let down = feel.down as u8 as f32;
        mark(p.list, if feel.down { &KNOB_DOWN } else { &KNOB }, x, y + 0.5 + down, Rgba::WHITE);
        let s = if matches!(now.state, Playing::Yes | Playing::Loading) { &MINI_PAUSE } else { &MINI_PLAY };
        mark(p.list, s, x, y + down, Rgba::WHITE.fade(if nothing { 0.4 } else { 1.0 }));
        let (from, to) = (r.x + 40.0, r.x + 246.0);
        if nothing {
            let none = p.words.not_playing;
            let f = p.letters.larger(Font::Body, to - from, none);
            let y = r.y + if f == Font::Body { 8.0 } else { 7.0 };
            return p.text(f, Rect::new(from, y, to - from, 16.0), Align::Left, PALE.fade(0.7), none);
        }
        let place = if now.len_ms == 0 { 0.0 } else { build::over(now, None) };
        let past = libm::roundf((to - from) * place);
        run(p.list, &DASHES, from, r.y + 22.0, to - from);
        run(p.list, &DASHES_PAST, from, r.y + 22.0, past);
        let s = time(now.ms);
        let w = p.letters.width(Font::Body, &s) as f32;
        p.letters.draw(p.list, Font::Body, to - w, r.y + 6.0, GOLD, &s);
        let room = to - from - w - 8.0;
        let f = p.letters.larger(Font::Body, room, now.title);
        let y = r.y + if f == Font::Body { 6.0 } else { 4.0 };
        p.text(f, Rect::new(from, y, room, 16.0), Align::Left, PALE, now.title);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let f = p.font();
        if feel.on {
            pull(p.list, at.x, at, feel.t, feel.down);
        } else if feel.down {
            pressed(p.list, at.inset(1.0));
        }
        p.text(f, inside(f, at, 10.0, 14.0), Align::Left, if feel.on { RED } else { INK }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, name: &str, kind: KeyKind, feel: Feel) {
        self.anew = feel.down || feel.off || feel.on;
        if self.anew {
            table(p.list, [at.x, at.y, at.w, at.h].map(|v| v as u16));
            key(p.list, at, kind, feel);
        }
        let r = at.moved(0.0, feel.down as u8 as f32);
        let sign = match kind {
            KeyKind::Back => Some(&SIGN_BACK),
            KeyKind::Mode if name == "⇧" => Some(if feel.chosen { &SIGN_LOCK } else { &SIGN_SHIFT }),
            _ => None,
        };
        if let Some(s) = sign {
            let (x, y) = r.middle();
            return mark(p.list, s, x, y, Rgba::WHITE);
        }
        let ink = match kind {
            _ if feel.off => GONE,
            KeyKind::Go => PALE,
            _ => INK,
        };
        let f = if kind == KeyKind::Letter { Font::Title } else { Font::Body };
        p.letters.label(p.list, f, r, Align::Middle, ink, name);
    }
    fn digit(&mut self, p: &mut Pen, at: Rect, digit: &str) {
        if self.anew {
            corner(p, at, digit);
        }
    }
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool) {
        if blink {
            table(p.list, [6, 31, 308, 166]);
            // All papers of the keys at once, and then their letters: far less to change between
            for cream in [true, false] {
                for (k, at) in p.keys.places() {
                    let kind = Keyboard::kind(k);
                    if matches!(kind, KeyKind::Letter | KeyKind::Space) == cream {
                        key(p.list, at, kind, Feel::default());
                    }
                }
            }
            for (k, at) in p.keys.places() {
                if let Some(d) = p.keys.held(k) {
                    corner(p, at, d);
                }
            }
        } else {
            leaf(p.list);
        }
        let r = at::TYPED;
        tinted(p.list, &CARD, r, CREAM);
        // a name is not looked for
        let left = if p.naming { 12.0 } else { 30.0 };
        if !p.naming {
            mark(p.list, &ICON_FIND, r.x + 15.0, r.y + r.h / 2.0, Rgba::WHITE);
        }
        // The end of what is typed stays in sight
        let at = Rect { x: r.x + left, w: r.w - left - 10.0, ..r };
        let t = crate::build::typed(p.letters, Font::Title, at, text, open);
        let y = top(Font::Title, r);
        p.letters.draw(p.list, Font::Title, at.x, y, INK, t.text);
        if let Some(open) = t.open {
            run(p.list, &UNDERLINE, open.x, y + 15.0, open.w);
        }
        if blink {
            p.list.rect(Rect::new(t.caret(1.0, 2.0), r.y + 4.0, 2.0, r.h - 8.0), RED, 0.0);
        }
    }
    fn answers(
        &mut self,
        p: &mut Pen,
        rows: &[(Row, Option<Range<usize>>)],
        first: u32,
        total: u32,
        chosen: Option<u32>,
    ) {
        self.village.behind(p.list);
        self.counts(p, total);
        let board = |l: &mut List, r: Rect, on: bool| {
            let r = if on { r.moved(9.0, 0.0) } else { r };
            let [plain, red] = if r.h > 30.0 { [&PLATE, &PLATE_CHOSEN] } else { [&PLANK, &PLANK_CHOSEN] };
            tinted(l, if on { red } else { plain }, r, if on { Rgba::WHITE } else { CREAM });
            for x in POSTS {
                mark(l, &NAIL, x + 6.0, r.y + 5.0, Rgba::WHITE);
                mark(l, &NAIL, x + 6.0, r.y + r.h - 5.0, Rgba::WHITE);
            }
            r
        };
        match rows {
            [] => {
                if p.m.model.typed().is_empty() {
                    return;
                }
                posts(p.list, 76.0);
                let r = board(p.list, Rect::new(40.0, 84.0, 316.0, 50.0), false);
                let line = |y: f32| Rect::new(74.0, r.y + y, 248.0, 16.0);
                p.letters.draw_in(p.list, Font::Title, line(8.0), Align::Middle, INK, p.m.model.typed());
                p.letters.draw_in(p.list, Font::Body, line(30.0), Align::Middle, NOTE, p.words.no_answer);
            }
            [(row, found)] if total == 1 => {
                posts(p.list, 40.0);
                let r = board(p.list, Rect::new(40.0, 52.0, 316.0, 116.0), false);
                self.one(p, r, row, found);
            }
            _ => {
                let few = total <= 3;
                let (y, high, step) = if few { (26.0, 50.0, 60.0) } else { (25.0, 25.0, 31.0) };
                posts(p.list, y - 6.0);
                for (i, (row, found)) in rows.iter().take(if few { 3 } else { 6 }).enumerate() {
                    let from = p.list.cmds.len();
                    let on = chosen == Some(first + i as u32);
                    let r = board(p.list, Rect::new(40.0, y + step * i as f32, 316.0, high), on);
                    self.answer(p, r, row, found.clone(), few, on);
                    join(p.list, from);
                }
            }
        }
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        // Folded twice, it opens away from what was touched
        let t = ease(t);
        let h = libm::roundf(at.h * (0.12 + 0.88 * t));
        let below = from.y + from.h / 2.0 < at.y + at.h / 2.0;
        let r = Rect::new(at.x, if below { at.y } else { at.y + at.h - h }, at.w, h);
        high(p.list, r);
        if t >= 1.0 {
            return;
        }
        for i in 0..3 {
            let part = Rect::new(r.x + 1.0, libm::roundf(r.y + h / 3.0 * i as f32), r.w - 2.0, h / 3.0);
            if i > 0 {
                p.list.rect(Rect { h: 1.0, ..part }, SHADE.fade(0.12), 0.0);
                p.list.rect(Rect { y: part.y + 1.0, h: 1.0, ..part }, Rgba::WHITE.fade(0.7), 0.0);
            }
            // The outer parts lean back and the middle one forward, less and less
            let (upper, lower) = if i == 1 { (0.24, 0.05) } else { (0.0, 0.16) };
            p.list.shade(part, SHADE.fade(upper * (1.0 - t)), SHADE.fade(lower * (1.0 - t)), 0.0);
        }
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, name: &str, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), at.inset(1.0));
        if feel.on || feel.chosen {
            card(p.list, Rect::new(r.x + 3.0, r.y + 1.0, r.w - 6.0, r.h - 3.0), feel);
        } else if feel.down {
            pressed(p.list, r);
        }
        let ink = if feel.off { GONE } else { INK };
        let f = p.font();
        p.letters.label(p.list, f, Rect::new(r.x + 14.0, r.y, r.w - 22.0, r.h), Align::Left, ink, name);
        join(p.list, from);
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        let at: [Rect; 4] = core::array::from_fn(|i| card(p.list, at[i], feel[i]));
        for (r, name) in at.iter().zip(names) {
            let f = fitting(p, Font::Body, name, r.w - 6.0);
            p.letters.label(p.list, f, r.inset(3.0), Align::Middle, INK, name);
        }
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, name: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let cells = kit::cells(p.letters, p.large, at, values);
        let one = values.len() == 1;
        if feel.iter().any(|f| f.chosen) {
            pull(p.list, at.x, at, 1.0, false);
        }
        let cell = |i: usize| (cells[i], feel.get(i).copied().unwrap_or_default());
        let n = values.len().min(kit::CELLS);
        for i in 0..n {
            let (r, g) = cell(i);
            if i == now || one {
                card(p.list, r, Feel { on: !one, ..g });
            } else {
                p.list.nine(&SLOT, r, if g.down { HELD } else { Rgba::WHITE }, 0.0);
            }
        }
        for (i, v) in values[..n].iter().enumerate() {
            let (r, g) = cell(i);
            let ink = if i == now || one { INK } else { FAINT };
            p.letters.label(p.list, f, r.moved(0.0, g.down as u8 as f32), Align::Middle, ink, v);
        }
        let w = cells.first().map_or(at.w, |c| c.x - at.x);
        p.letters.label(p.list, f, Rect { x: at.x + 10.0, w: w - 14.0, ..at }, Align::Left, INK, name);
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, name: &str, value: &str) {
        let from = p.list.cmds.len();
        let f = p.font();
        let r = inside(f, at, 10.0, 12.0);
        let x = p.letters.draw(p.list, f, r.x, r.y, NOTE, name) + 6.0;
        let room = r.x + r.w - x;
        let w = (p.letters.width(f, value) as f32).min(room);
        p.text(f, Rect::new(r.x + r.w - w, r.y, w, 16.0), Align::Left, INK, value);
        // a value without a name goes on with the line above
        if !name.is_empty() {
            dots(p.list, x, r.x + r.w - w - 5.0, r.y + 9.0);
        }
        join(p.list, from);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        // From behind the ticket
        let y = libm::roundf(at::MINI.y - 27.0 * ease(t));
        let edge = Rect::new(0.0, 0.0, 320.0, at::MINI.y + 1.0);
        p.list.clip(Some(p.clip.map_or(edge, |c| kit::both(c, edge))));
        let f = crate::build::noted(p, text);
        let w = (p.letters.width(f, text) as f32 + 28.0).min(312.0);
        let r = Rect::new(libm::roundf((320.0 - w) / 2.0), y, w, 34.0);
        lay(p.list, &CARD_ON, r);
        p.letters.label(p.list, f, Rect::new(r.x + 10.0, y, w - 20.0, 25.0), Align::Middle, INK, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        let tag = |l: &mut List, x: f32, w: f32| l.nine(&TAG, Rect::new(x - 2.0, 0.0, w + 6.0, 21.0), CREAM, 0.0);
        let now = clock(&s.date);
        let w = p.letters.width(Font::Body, &now) as f32;
        tag(p.list, 3.0, w + 9.0);
        // Everything at the right end, from there leftwards
        let minutes = s.sleep.map(|m| p.words.minutes(m));
        let sleeps = minutes.as_deref().or(s.after_song.then_some(p.words.after_song));
        let wide = sleeps.map_or(0.0, |t| p.letters.width(Font::Body, t) as f32 + 18.0);
        let all = 27.0 + if s.plug { 16.0 } else { 0.0 } + wide;
        tag(p.list, 396.0 - all, all);
        let mut x = 396.0 - 23.0;
        p.list.sprite(&BATTERY, x, 4.0, Rgba::WHITE, 0.0);
        let level = s.battery.min(5);
        let c = if level <= 1 && !s.charging { RED } else { INK };
        // there is no room for five cells with whole points between them
        let full = [0.0, 2.0, 5.0, 7.0, 10.0, 12.0][level as usize];
        p.list.rect(Rect::new(x + 2.0, 6.0, full, 3.0), c, 0.0);
        if s.charging {
            p.list.sprite(&BOLT, x + 6.0, 4.0, RED, 0.0);
        }
        if s.plug {
            x -= 16.0;
            p.list.sprite(&PLUG, x, 3.0, Rgba::WHITE, 0.0);
        }
        if let Some(t) = sleeps {
            x -= wide - 5.0;
            p.list.sprite(&SLEEP, x, 3.0, Rgba::WHITE, 0.0);
            p.letters.draw(p.list, Font::Body, x + 11.0, 1.0, NOTE, t);
        }
        p.letters.draw(p.list, Font::Body, 8.0, 1.0, INK, &now);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = village::WORDS_AT;
        if !self.village.words() {
            hang(p.list, r);
        }
        let clip = Rect::new(r.x + 4.0, r.y + 14.0, r.w - 8.0, r.h - 20.0);
        p.list.clip(Some(clip));
        let y = r.y + 26.0 * (1.0 - ease(t));
        let line = |y: f32| Rect::new(r.x + 14.0, libm::roundf(y), r.w - 28.0, 16.0);
        if p.large {
            let row = |at: f32, h: f32| Rect { y: libm::roundf(y + 14.0 + at), h, ..line(0.0) };
            crate::build::verse(p, &row, [FAINT, INK], lines, 1.0);
            return p.list.clip(p.clip);
        }
        p.letters.draw_in(p.list, Font::Body, line(y + 16.0), Align::Middle, GONE, lines[0]);
        p.letters.draw_in(p.list, Font::Body, line(y + 68.0), Align::Middle, FAINT, lines[2]);
        let (f, one, two) = crate::build::sung(p.letters, r.w - 28.0, lines[1]);
        if two.is_empty() {
            p.letters.draw_in(p.list, f, line(y + 40.0), Align::Middle, INK, one);
        } else {
            p.letters.draw_in(p.list, f, line(y + 34.0), Align::Middle, INK, one);
            p.letters.draw_in(p.list, f, line(y + 49.0), Align::Middle, INK, &two);
        }
        p.list.clip(p.clip);
    }
    fn equalizer(
        &mut self,
        p: &mut Pen,
        at: &[Rect; 10],
        gains: &[i8; 10],
        names: &[&str; 10],
        feel: &[Feel; 10],
        on: bool,
    ) {
        // Slits in the page, and in each a card to pull, held by a paper fastener: the coloured strip behind the slit comes out
        // as far as it was moved
        let zero = at[0].y + 58.0;
        let (from, to) = (at[0].x, at[9].x + at[9].w);
        for i in [-48.0, -24.0, 0.0, 24.0, 48.0] {
            dots(p.list, from, to, zero + i - 1.0);
        }
        for r in at {
            p.list.nine(&SLIT, Rect::new(r.x + 9.0, r.y + 2.0, 12.0, 112.0), Rgba::WHITE, 0.0);
        }
        let color = |i: usize| match (feel[i].chosen, on) {
            (true, _) => RED,
            (_, true) => TABBED[i % 5],
            _ => DULL,
        };
        let place = |i: usize| zero - libm::roundf(2.0 * gains[i] as f32);
        for (i, r) in at.iter().enumerate() {
            let y = place(i);
            paper(p.list, Rect::new(r.x + 13.0, y.min(zero), 4.0, (y - zero).abs()), color(i));
        }
        let down = |i: usize| feel[i].down as u8 as f32;
        for (i, r) in at.iter().enumerate() {
            let c = if feel[i].down { color(i).mix(INK, 0.12) } else { color(i) };
            p.list.sprite(&PULLER, r.x, place(i) - 10.0 + down(i), c, 0.0);
        }
        for (i, r) in at.iter().enumerate() {
            let c = if on { Rgba::WHITE } else { Rgba::WHITE.fade(0.5) };
            p.list.sprite(&PIN, r.x + 9.0, place(i) - 6.0 + down(i), c, 0.0);
        }
        for (i, r) in at.iter().enumerate() {
            let ink = match (feel[i].chosen, on) {
                (true, _) => RED,
                (_, true) => INK,
                _ => GONE,
            };
            let r = Rect::new(r.x, r.y + 116.0, r.w, 18.0);
            p.letters.label(p.list, Font::Small, r, Align::Middle, ink, names[i]);
        }
    }
    fn spectrum(
        &mut self,
        p: &mut Pen,
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        self.village.town(p.list, p.letters, at, [left, right], bands, peaks, levels);
    }
    fn sound(&self, s: Touch) -> Option<u16> {
        Some(match s {
            Touch::Tab => snd::PAGE,
            Touch::Row | Touch::Key => snd::TAP,
            Touch::Open => snd::UNFOLD,
            Touch::Close => snd::FOLD,
            Touch::Press => snd::PRESS,
            Touch::Release => snd::LIFT,
            Touch::On | Touch::Star => snd::RING,
            Touch::Off => snd::UNRING,
            Touch::Push => snd::RIBBON,
            Touch::Unpush => snd::SNIP,
            Touch::Flip => snd::FLIP,
            Touch::Stop => snd::EDGE,
        })
    }
}
