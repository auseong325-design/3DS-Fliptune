// SPDX-License-Identifier: MIT
//! Sums that every theme needs: where things begin and end, which text has room, which cell is lit, how a scene comes to rest.
//! They return places or put a text where it belongs, and decide nothing about looks. What the hand does is in `kit`.
//! See `themes/new.rs.txt` for a complete example of their use.
use crate::{
    keys, kit,
    model::{Cover, Kind, Now, Playing, Row, Shelf, Status},
    scene::Moment,
    screens,
    skin::{at, Feel, KeyKind, Page, Pen, Push},
    words::{self, Short, Words},
};
use alloc::{borrow::Cow, string::String, vec::Vec};
use core::{fmt::Write, ops::Range};
use ft_draw::{Align, Blend, Cmd, Font, List, Nine, Rect, Rgba, Sprite, Tex, Type, Vtx};
use ft_text::{tongue::Script, turn};

// Putting things down

/// How far a picture reaches beyond the thing in it, with its shadow: left, top, right, bottom
pub type Rim = [f32; 4];
/// Draws `n` so that the thing in it covers `r`.
pub fn lay(l: &mut List, n: &Nine, rim: Rim, r: Rect, c: Rgba) {
    l.nine(n, Rect::new(r.x - rim[0], r.y - rim[1], r.w + rim[0] + rim[2], r.h + rim[1] + rim[3]), c, 0.0);
}
/// Middle on middle, on whole points
pub fn put(l: &mut List, s: &Sprite, x: f32, y: f32, c: Rgba) {
    let (w, h) = s.size();
    l.sprite(s, libm::floorf(x - w / 2.0), libm::floorf(y - h / 2.0), c, 0.0);
}
/// The same for a sign that shows to a side (`List::sign`)
pub fn put_sign(l: &mut List, s: &Sprite, x: f32, y: f32, c: Rgba) {
    let (w, h) = s.size();
    l.sign(s, libm::floorf(x - w / 2.0), libm::floorf(y - h / 2.0), c, 0.0);
}
/// A picture that fills the upper screen and lies `z` behind it: 416 wide, because the eyes see past the sides of the screen
pub fn behind(l: &mut List, s: &Sprite, z: f32) {
    l.blend(Blend::Solid);
    l.sprite(s, libm::floorf(200.0 - s.size().0 / 2.0), 0.0, Rgba::WHITE, z);
    l.blend(Blend::Alpha);
}
/// A name from a file, halfway between top and bottom of `r`: cut with `…`, and in the chosen row it runs once.
/// A word of the settings and sheets takes smaller letters first.
pub fn name(p: &mut Pen, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
    let f = if p.letters.word { p.letters.fitting(f, r.w, s) } else { f };
    if p.letters.word && p.letters.width(f, s) as f32 <= r.w + Type::RIM {
        return label(p, f, r, a, c, s);
    }
    if p.letters.word && p.letters.spare {
        return;
    }
    let r = p.letters.centre(f, r);
    p.text(f, r, a, c, s);
}
/// Any other word, halfway between top and bottom of `r`
pub fn label(p: &mut Pen, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
    p.letters.label(p.list, f, r, a, c, s);
}
/// The first of `fonts` in which `s` has room, or the last
pub fn fit(t: &Type, fonts: &[Font], w: f32, s: &str) -> Font {
    *fonts.iter().find(|f| t.needs_room(**f, s) <= w).or(fonts.last()).unwrap_or(&Font::Body)
}
/// A picture of `side` points drawn much smaller: four looks at it, a little apart, are mixed so that it does not crumble.
pub fn shrunk(l: &mut List, tex: Tex, side: f32, r: Rect, c: Rgba) {
    let d = side / r.w.max(1.0) / 4.0;
    for (i, (x, y)) in [(-d, -d), (d, d), (d, -d), (-d, d)].into_iter().enumerate() {
        let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let uv = [(x, y), (side + x, y), (x, side + y), (side + x, side + y)];
        l.quad(tex, Blend::Alpha, at, uv, [c.fade(1.0 / (i + 1) as f32); 4], [0.0; 4]);
    }
}
/// Left, top, right and bottom of these corners
fn around(all: &[Vtx]) -> [i16; 4] {
    let mut r = [i16::MAX, i16::MAX, i16::MIN, i16::MIN];
    for v in all {
        r = [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)];
    }
    r
}
/// Puts a piece, drawn since order `from` (`list.cmds.len()` before it), into the orders of the pieces before it: its things
/// under their letters, which it must not touch, and under other things if it lies beside them. Then all rows or keys and all
/// their letters are one order each. A setting or a row is a piece; something that lies over others is none.
pub fn join(l: &mut List, from: usize) {
    /// So many corners at most are moved for it
    const MOST: u32 = 256;
    let page = |t: Tex| (Tex::letters(0)..=Tex::letters(7)).contains(&t);
    let mut k = from;
    while k < l.cmds.len() {
        // A piece may begin with the clip that ends the one of the list before it
        let Cmd::Tris { tex, blend, first, count } = l.cmds[k] else {
            k += 1;
            continue;
        };
        let mut found = None;
        let r = around(&l.verts[first as usize..(first + count) as usize]);
        for (j, c) in l.cmds[..k].iter().enumerate().rev() {
            match *c {
                Cmd::Tris { tex: t, blend: b, first: f, count: n } if t == tex && b == blend => {
                    found = (first - f - n <= MOST).then_some((j, f + n));
                    break;
                }
                Cmd::Tris { tex: t, .. } if page(t) => {}
                Cmd::Tris { first: f, count: n, .. } if n <= MOST => {
                    let mut all = l.verts[f as usize..(f + n) as usize].as_chunks::<3>().0.iter().map(|c| around(c));
                    if all.any(|a| a[0] < r[2] && r[0] < a[2] && a[1] < r[3] && r[1] < a[3]) {
                        break;
                    }
                }
                _ => break,
            }
        }
        let Some((j, end)) = found else {
            k += 1;
            continue;
        };
        l.verts[end as usize..(first + count) as usize].rotate_right(count as usize);
        l.cmds.remove(k);
        for (i, c) in l.cmds[j..k].iter_mut().enumerate() {
            if let Cmd::Tris { first, count: n, .. } = c {
                if i == 0 {
                    *n += count;
                } else {
                    *first += count;
                }
            }
        }
    }
}

// Rows

/// What stands in front of a name
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Front {
    /// It plays now
    Plays,
    /// Heard already (queue)
    Heard,
    /// Pushed in as the next one (queue): the word is in `RowPlan::next`
    Next,
    /// Track of an album
    Number(Short),
    /// The way to the folder above
    Up,
    /// Anything else: a song, an album, an artist, a folder, a list
    Kind(Kind),
}
/// The measures of a theme's rows, in points. `[ordinary, large]` letters
#[derive(Clone, Copy, Debug)]
pub struct RowShape {
    /// From the left edge of the row to the middle of its sign, and to the name
    pub sign: f32,
    pub name: [f32; 2],
    /// Free at the right end; between number, star and name; width of the star
    pub end: f32,
    pub gap: f32,
    pub star: f32,
    /// The artist at the right end of the room for the name instead of right behind it
    pub note_right: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct RowPlan<'a> {
    pub front: Front,
    /// Middle of the sign or number
    pub sign: (f32, f32),
    /// A folder, an artist, a list with the song that plays: the middle of its own picture, right of the mark in `sign`
    pub inside: Option<(f32, f32)>,
    pub name: Rect,
    pub text: &'a str,
    /// The artist, where there is room and it is not known anyway
    pub note: Option<Rect>,
    /// Middle of the star
    pub star: Option<(f32, f32)>,
    /// Length of a song, number of songs, `재생할 수 없음`; in `RowPlan::font`
    pub right: Short,
    pub tail: Rect,
    /// Queue: where `다음` stands, 14 high, and the middle of the handle
    pub next: Option<Rect>,
    pub grip: Option<(f32, f32)>,
    pub font: Font,
}
/// From the mark of the song that plays to the picture of the thing it is in
const INSIDE: f32 = 16.0;
/// Room for the number of a track, from 13 points left of the middle of the sign
const NUMBER: f32 = 22.0;
/// The number of a track, in letters that leave all its digits. What even small ones do not hold, `row` has taken from the name.
pub fn number(p: &mut Pen, (x, y): (f32, f32), c: Rgba, n: &str) {
    let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], NUMBER, n);
    let w = (p.letters.width(f, n) as f32).max(NUMBER);
    label(p, f, Rect::new(x - 13.0, y - 12.0, w, 24.0), Align::Right, c, n);
}
/// Where everything stands in a row. From the right end: `push` or the handle, the number, the star; the rest is for the name.
pub fn row<'a>(p: &Pen, r: Rect, row: &Row<'a>, push: Option<Push>, s: &RowShape) -> RowPlan<'a> {
    let (f, y) = (p.font(), r.y + r.h / 2.0);
    let queue = p.page == Page::Queue;
    let song = matches!(row.kind, Kind::Song(_));
    let (up, text) = row.name.strip_prefix("↑ ").map_or((false, row.name), |s| (true, s));
    let front = match row {
        _ if up => Front::Up,
        Row { playing: true, .. } => Front::Plays,
        Row { past: true, .. } if queue => Front::Heard,
        Row { pushed: true, .. } if queue => Front::Next,
        Row { number: 1.., .. } => Front::Number(short(format_args!("{}", row.number))),
        _ => Front::Kind(row.kind),
    };
    let inside = (front == Front::Plays && !song).then_some((r.x + s.sign + INSIDE, y));
    let mut x = r.x + s.name[p.large as usize] + if inside.is_some() { INSIDE } else { 0.0 };
    if let Front::Number(n) = &front {
        x += (p.letters.width(Font::Small, n) as f32 - NUMBER).max(0.0);
    }
    let next = (front == Front::Next).then(|| {
        let w = p.letters.width(Font::Body, p.words.next) as f32 + 8.0;
        // the bows of Arabic letters hang two points lower than any other foot
        let h = if p.words.tongue.script == Script::Arabic { 18.0 } else { 14.0 };
        let at = Rect::new(r.x + (s.sign - w / 2.0).max(4.0), libm::floorf(y) - h / 2.0, w, h);
        x = x.max(at.x + w + 6.0);
        at
    });
    let mut end = match push {
        Some(t) => t.at.x - s.gap,
        None if queue => r.x + r.w - 32.0,
        None => r.x + r.w - s.end,
    };
    let right = match row {
        _ if row.broken => short(format_args!("{}", p.words.broken)),
        _ if song && row.ms > 0 => words::time(row.ms),
        _ if !song && row.count > 0 => songs(p.words, row.count),
        _ => Short::default(),
    };
    let w = p.letters.width(f, &right) as f32;
    let tail = Rect { x: end - w, w: w + 2.0, ..r };
    if w > 0.0 {
        end = tail.x - s.gap;
    }
    let star = row.starred.then(|| {
        end -= s.star;
        let x = end + s.star / 2.0;
        end -= s.gap / 2.0;
        (x, y)
    });
    let room = (end - x).max(0.0);
    let wide = (p.letters.width(f, text) as f32).min(room);
    // small letters right beside a star look as if it belonged to them
    let end = if star.is_some() { end - 4.0 } else { end };
    let left = (end - x).max(0.0) - wide - 9.0;
    let known = match p.shelf {
        Shelf::Artist(_) => true,
        Shelf::Album(i) => p.m.model.album(i).is_some_and(|a| a.artist == row.note),
        _ => false,
    };
    let note = (!row.note.is_empty() && !known && left > 34.0).then(|| {
        let own = (p.letters.width(Font::Body, row.note) as f32 + 1.0).min(left);
        let (x, w) = if s.note_right { (end - own, own) } else { (x + wide + 9.0, left) };
        // A label may borrow a few points. Take them from the title gap, away from the time and its marks.
        if queue && p.large && own == left {
            let more = p.letters.width(Font::Small, row.note) as f32 - w;
            if more > 0. && more <= Type::RIM {
                return Rect { x: x - more, w: w + more, ..r };
            }
        }
        Rect { x, w, ..r }
    });
    let grip = (queue && (p.shelf != Shelf::Queue || !row.playing)).then_some((r.x + r.w - 15.0, y));
    let sign = (r.x + s.sign, y);
    RowPlan { front, sign, inside, name: Rect { x, w: room, ..r }, text, note, star, right, tail, next, grip, font: f }
}
/// `12곡`, `1 song`
pub fn songs(w: &Words, n: u32) -> Short {
    w.songs_short(n)
}
pub fn short(s: core::fmt::Arguments) -> Short {
    let mut t = Short::default();
    let _ = t.write_fmt(s);
    t
}
/// The rows of this page are songs, not things that hold songs.
pub fn of_songs(p: &Pen) -> bool {
    let m = p.m.model;
    let last = || m.rows(p.shelf).checked_sub(1).and_then(|i| m.row(p.shelf, i));
    p.page == Page::Queue || (p.shelf != Shelf::Found && last().is_none_or(|r| matches!(r.kind, Kind::Song(_))))
}
/// In the queue another album begins with this row.
pub fn album_begins(p: &Pen, row: &Row) -> bool {
    let m = p.m.model;
    let Kind::Song(id) = row.kind else { return false };
    let Some(Kind::Song(before)) = p.index.checked_sub(1).and_then(|i| m.row(p.shelf, i)).map(|r| r.kind) else {
        return true;
    };
    let (a, b) = (m.info(id), m.info(before));
    (a.album, a.folder) != (b.album, b.folder)
}

/// Name of a list and its note behind it. The name goes first; the note stays while at least a third is left for the name, and
/// beside a word of the app only while that keeps its end.
pub fn head(t: &Type, r: Rect, name: &str, note: &str, small: Font) -> (Rect, Option<Rect>) {
    let w = t.width(small, note) as f32;
    let room = r.w - w - 9.0;
    if note.is_empty() || w + 70.0 >= r.w || t.word && t.width(Font::Small, name) as f32 > room {
        return (r, None);
    }
    let wide = (t.width(Font::Bold, name) as f32).min(room);
    (Rect { w: room, ..r }, Some(Rect { x: r.x + wide + 9.0, w: w + 2.0, ..r }))
}
/// Middle (y) of letter `i` of `n` on the strip `r`
pub fn strip(r: Rect, n: usize, i: usize) -> f32 {
    libm::roundf(r.y + r.h / n.max(1) as f32 * (i as f32 + 0.5))
}
/// Where the large letter stands beside the strip: `size` wide and high, it comes out of the strip in the way of `t`.
pub fn bubble(strip: Rect, size: (f32, f32), y: f32, t: f32) -> Rect {
    let y = (y - size.1 / 2.0).clamp(strip.y - 4.0, strip.y + strip.h + 4.0 - size.1);
    let x = strip.x - size.0 - 8.0 + 8.0 * (1.0 - kit::ease(t));
    Rect::new(libm::roundf(x), libm::roundf(y), size.0, size.1)
}

// The song that plays

/// 0 to 1: how much of the song is over, or where the finger drags to
pub fn over(now: &Now, grab: Option<f32>) -> f32 {
    grab.unwrap_or(now.ms as f32 / now.len_ms.max(1) as f32).clamp(0.0, 1.0)
}
#[derive(Clone, Copy, Debug)]
pub struct Track {
    pub title: Rect,
    /// The letters of the title: with large ones one step up, unless it would lose its end only by that
    pub font: Font,
    /// `1:12 / 3:20`; `None` while the flag would lie on it
    pub time: Option<Rect>,
    pub times: Short,
    /// The part of the line that is over, and the middle of the knob
    pub full: Rect,
    pub knob: f32,
    /// A and B of the part that is repeated
    pub marks: [Option<f32>; 2],
    /// The time it would go to, over the finger
    pub flag: Option<(Rect, Short)>,
}
/// The letters of the title above the keys. One that is too long in any letters runs, in large ones.
pub fn titled(t: &Type, w: f32, s: &str) -> Font {
    if t.width(Font::Title, s) as f32 > w + Type::RIM {
        t.up(Font::Title)
    } else {
        t.larger(Font::Title, w, s)
    }
}
/// Star, title and line of the play page. `None` when nothing plays: then only `재생 중인 곡 없음` stands there, no star.
pub fn track(t: &Type, now: &Now, grab: Option<f32>) -> Option<Track> {
    if now.state == Playing::Nothing {
        return None;
    }
    let (line, k) = (at::LINE, over(now, grab));
    let place = |k: f32| libm::roundf(line.x + line.w * k);
    let knob = place(k);
    let row = Rect::new(42.0, 36.0, 256.0, 18.0);
    let times = short(format_args!("{} / {}", &*words::time(now.ms), &*words::time(now.len_ms)));
    let wide = t.width(Font::Body, &times) as f32;
    let flag = grab.map(|g| {
        let s = words::time((now.len_ms as f32 * g.clamp(0.0, 1.0)) as u32);
        let w = t.width(Font::Title, &s) as f32 + 16.0;
        let r = Rect::new((knob - libm::floorf(w / 2.0)).clamp(8.0, 312.0 - w), 33.0, w, 20.0);
        // the line below runs to the right everywhere, and the flag stays over it
        (if t.turned { r.turned(screens::GLASS) } else { r }, s)
    });
    let time = Rect { x: row.x + row.w - wide, w: wide + 1.0, ..row };
    let free = flag.is_none_or(|(r, _)| r.x + r.w + 6.0 < time.x);
    let mark = |ms: Option<u32>| ms.filter(|_| now.len_ms > 0).map(|ms| place(ms as f32 / now.len_ms as f32));
    let title = Rect { w: row.w - wide - 10.0, ..row };
    let font = titled(t, title.w, now.title);
    Some(Track {
        // large letters keep off the knob on the line below them
        title: title.moved(0.0, if font == Font::Title { 0.0 } else { -1.0 }),
        font,
        time: free.then_some(time),
        times,
        full: Rect { w: knob - line.x, ..line },
        knob,
        marks: [mark(now.ab.0), mark(now.ab.1)],
        flag,
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Mini {
    pub cover: Rect,
    pub title: Rect,
    /// The letters of the title: large ones where all of it has room
    pub font: Font,
    pub time: Rect,
    pub at: Short,
    /// The line for the place in the song, 2 high, and the part that is over
    pub line: Rect,
    pub full: Rect,
    /// The button stops the music (two bars), otherwise it starts it
    pub plays: bool,
}
/// The small player. `None` when nothing plays: nothing but its button (dimmed) and `재생 중인 곡 없음`.
pub fn mini(t: &Type, now: &Now) -> Option<Mini> {
    if now.state == Playing::Nothing {
        return None;
    }
    let r = Rect::new(45.0, 207.0, 219.0, 17.0);
    let at = words::time(now.ms);
    let wide = t.width(Font::Body, &at) as f32;
    let line = Rect::new(r.x, 226.0, r.w, 2.0);
    let title = Rect { w: r.w - wide - 9.0, ..r };
    Some(Mini {
        cover: Rect::new(11.0, 206.0, 26.0, 26.0),
        title,
        font: t.larger(Font::Body, title.w, now.title),
        time: Rect { x: r.x + r.w - wide, w: wide + 1.0, ..r },
        at,
        line,
        full: Rect { w: libm::roundf(line.w * over(now, None)), ..line },
        plays: matches!(now.state, Playing::Yes | Playing::Loading),
    })
}
/// How a long title is set
#[derive(Clone, Debug, PartialEq)]
pub enum Title<'a> {
    One(&'a str),
    Two(&'a str, Cow<'a, str>),
}
/// `s` in at most so many lines of nearly the same length, so that no word is left alone in the last one. When there is too
/// much of it, the last line takes the rest.
pub fn even(t: &Type, f: Font, s: &str, w: f32, most: usize) -> Vec<Range<usize>> {
    use ft_text::wrap::{broken, title};
    let wrap = |w: i32, most: usize| title(s, &|c| t.letter(f, c), w, most);
    let mut lines = wrap(w as i32, most + 1);
    if lines.len() > most {
        return wrap(w as i32, most);
    }
    if lines.len() > 1 {
        let (mut narrow, mut wide) = (w as i32 / 2, w as i32);
        while wide - narrow > 3 {
            let middle = (narrow + wide) / 2;
            let l = wrap(middle, most + 1);
            if l.len() > lines.len() || broken(s, &l) > broken(s, &lines) {
                narrow = middle;
            } else {
                (wide, lines) = (middle, l);
            }
        }
    }
    lines
}
/// A title that fits on two lines is set on two; a longer one stays one line and rolls as a whole.
pub fn title<'a>(t: &Type, f: Font, w: f32, s: &'a str) -> Title<'a> {
    if t.width(f, s) as f32 <= w {
        return Title::One(s);
    }
    let r = even(t, f, s, w, 2);
    match r.as_slice() {
        [a, b] if t.width(f, &s[b.clone()]) as f32 <= w => Title::Two(&s[a.clone()], turn::line(s, b.clone())),
        _ => Title::One(s),
    }
}
/// Draws a title with the top of its first line at `r.y`, lines `step` apart. Returns how many lines, and for how
/// many seconds they stay as they are (`Run::drawn`).
/// `since`: seconds it has been there. Without a `Pen`, for scenes.
#[allow(clippy::too_many_arguments)]
pub fn set_title(
    l: &mut List,
    t: &mut Type,
    f: Font,
    r: Rect,
    step: f32,
    a: Align,
    c: Rgba,
    s: &str,
    since: f32,
) -> (usize, f32) {
    match title(t, f, r.w, s) {
        Title::One(s) => (1, kit::text(l, t, f, r, a, c, s, since.max(0.001))),
        Title::Two(x, y) => {
            t.draw_in(l, f, r, a, c, x);
            t.draw_in(l, f, r.moved(0.0, step), a, c, &y);
            (2, kit::STILL)
        }
    }
}
/// The line that is sung, `w` wide: large; or on two ordinary lines; the rest of a longer one is cut in the second. Words in
/// two languages (`\n` between them) lie under each other, each on one line.
pub fn sung<'a>(t: &Type, w: f32, s: &'a str) -> (Font, &'a str, Cow<'a, str>) {
    if let Some((first, second)) = s.split_once('\n') {
        return (Font::Body, first.trim_end(), second.split('\n').next().unwrap_or("").trim().into());
    }
    if t.width(Font::Title, s) as f32 <= w {
        return (Font::Title, s, "".into());
    }
    let r = ft_text::wrap::wrap(s, &|c| t.letter(Font::Body, c), w as i32, 2);
    match r.as_slice() {
        [a, b, ..] => (Font::Body, s[a.clone()].trim_end(), turn::line(s, b.start..s.len())),
        _ => (Font::Body, s, "".into()),
    }
}
/// From one line to the next, in names and titles
fn step(f: Font) -> f32 {
    match f {
        Font::Small => 12.0,
        Font::Title => 18.0,
        Font::SmallTwice => 21.0,
        Font::BodyTwice => 26.0,
        _ => 15.0,
    }
}
/// The letters of names that stand together, all of one size: one step up where that costs none its end. Where one of them has
/// no room even in the ordinary ones, it ends in dots either way, and all are larger.
pub fn one_size<S: AsRef<str>>(t: &Type, w: f32, names: &[S]) -> Font {
    let whole = |f: Font| names.iter().all(|s| t.width(f, s.as_ref()) as f32 <= w);
    let up = t.up(Font::Body);
    if whole(up) || !whole(Font::Body) {
        up
    } else {
        Font::Body
    }
}
/// The song for a plate that has a line for one name only: the artist, or the album where nobody knows the artist
pub fn one_name<'a>(now: &Now<'a>) -> Now<'a> {
    Now { album_name: if now.artist.is_empty() { now.album_name } else { "" }, ..*now }
}
/// What a scene says about the song when the owner has chosen large letters: in the room `r` the title in the largest letters
/// that hold all of it on one or two lines, below it the artist and the album, one step up where they keep their ends. What
/// does not have a line of its own shares one. A title that is too long for all that runs. `names_w`: the width for artist and album,
/// where something else stands at their right. `c`: title, artist, album.
/// Returns where the next line could begin, and for how many seconds all this stays as it is (`Run::drawn`).
#[allow(clippy::too_many_arguments)]
pub fn told(
    l: &mut List,
    t: &mut Type,
    r: Rect,
    names_w: f32,
    a: Align,
    c: [Rgba; 3],
    now: &Now,
    since: f32,
) -> (f32, f32) {
    let all = [(now.artist, c[1]), (now.album_name, c[2])];
    let names = || all.into_iter().filter(|n| !n.0.is_empty());
    let n = names().count();
    // the last line needs the height of its letters only
    let room = r.h + 3.0;
    // the letters of the names in so many rows: the larger ones where they cost none its end
    let sized = |t: &Type, rows: usize| {
        if rows != 1 || n != 2 {
            return one_size(t, names_w, &[now.artist, now.album_name]);
        }
        let whole = |f: Font| t.width(f, now.artist) + t.width(f, now.album_name) + 14 <= names_w as i32;
        let up = t.up(Font::Body);
        let alone = t.width(up, now.artist) as f32 <= names_w;
        if whole(up) || !whole(Font::Body) && alone {
            up
        } else {
            Font::Body
        }
    };
    let fits = |rows: usize, large: bool, high: f32| {
        let fonts = if large { [Font::BodyTwice, Font::SmallTwice] } else { [Font::Title; 2] };
        let one = fonts.into_iter().map(|f| (f, 1));
        one.chain(fonts.into_iter().map(|f| (f, 2))).find_map(|(f, lines)| {
            let wide = t.width(f, now.title) as f32;
            if step(f) * lines as f32 + high * rows as f32 > room || wide > r.w * lines as f32 {
                return None;
            }
            if lines == 1 {
                return Some((f, rows, Title::One(now.title)));
            }
            // no word is torn for the sake of larger letters
            let parts = even(t, f, now.title, r.w, 2);
            let [a, b] = &parts[..] else { return None };
            let whole = t.width(f, &now.title[b.clone()]) as f32 <= r.w
                && (!large || ft_text::wrap::broken(now.title, &parts) == 0);
            whole.then(|| (f, rows, Title::Two(&now.title[a.clone()], turn::line(now.title, b.clone()))))
        })
    };
    // rather larger names under a smaller title than the other way round; rather a title that runs than no names
    let rows = |least: usize| (least..=n).rev();
    let ways = rows(n.min(1)).flat_map(|n| [(n, true, step(sized(t, n))), (n, true, 15.0)]);
    let ways = ways.chain(rows(n.min(1)).map(|n| (n, false, 15.0)));
    let found = ways.into_iter().find_map(|(rows, large, high)| fits(rows, large, high));
    let (f, rows, title) = found.unwrap_or_else(|| {
        let f = Font::SmallTwice;
        (f, (((room - step(f)) / 15.0).max(0.0) as usize).min(n), Title::One(now.title))
    });
    let (mut y, mut wait) = (r.y, kit::STILL);
    let mut free = room - 15.0 * rows as f32;
    match title {
        Title::One(s) => {
            wait = kit::text(l, t, f, Rect { y, ..r }, a, c[0], s, since.max(0.001));
            (y, free) = (y + step(f), free - step(f));
        }
        Title::Two(one, two) => {
            t.draw_in(l, f, Rect { y, ..r }, a, c[0], one);
            t.draw_in(l, f, Rect { y: y + step(f), ..r }, a, c[0], &two);
            (y, free) = (y + 2.0 * step(f), free - 2.0 * step(f));
        }
    }
    // both names have letters of one size
    let f = if free >= 3.0 * rows as f32 { sized(t, rows) } else { Font::Body };
    let mut lines = [(Font::Body, Rect::default(), "", c[1]); 2];
    let mut used = 0;
    if rows == 1 && n == 2 {
        // side by side: the album has what the artist leaves, or no place when that is a scrap
        let w = (t.width(f, now.artist) as f32 + 1.0).min(names_w);
        lines[0] = (f, Rect { w, h: step(f), ..r }, now.artist, c[1]);
        let left = names_w - w - 12.0;
        if left >= t.width(f, now.album_name).min(60) as f32 {
            lines[1] = (f, Rect { x: r.x + w + 12.0, w: left, h: step(f), ..r }, now.album_name, c[2]);
        }
        used = 2;
    } else {
        for (s, c) in names().take(rows) {
            lines[used] = (f, Rect { w: names_w, h: step(f), ..r }, s, c);
            used += 1;
        }
    }
    // what is left stands between the title and the names
    free -= (step(f) - 15.0) * rows as f32;
    y += libm::floorf((free / 2.0).clamp(0.0, 6.0));
    for (i, (f, r, s, c)) in lines.into_iter().take(used).enumerate() {
        let r = Rect { y: if rows == 1 { y } else { y + if i > 0 { lines[0].1.h } else { 0.0 } }, ..r };
        let a = if rows == 1 && n == 2 { Align::Left } else { a };
        t.draw_in(l, f, r, a, c, s);
    }
    let end = lines.iter().take(rows.max(1)).map(|n| n.1.h).sum::<f32>();
    (y + end, wait)
}
/// A band behind the line that is sung, or two rules beside it: where that line, `w` wide, takes two rows of large letters, it is
/// a little higher than `r`.
pub fn band(p: &Pen, r: Rect, w: f32, sung: &str) -> Rect {
    let one = p.letters.width(Font::SmallTwice, sung) as f32 <= w && !sung.contains('\n');
    if p.large && !one {
        Rect { y: r.y - 3.0, h: r.h + 6.0, ..r }
    } else {
        r
    }
}
/// The words of the song over a scene in large letters: the line that is sung as large as it has room, the next one below it,
/// and the one before above it, unless the sung one needs both lines. `row` gives the place of a line by its `y` and height in a
/// strip 70 high; `c`: the neighbours, the line itself. One function for all themes: a copy for each would be 40 KB.
pub fn verse(p: &mut Pen, row: &dyn Fn(f32, f32) -> Rect, c: [Rgba; 2], lines: [&str; 3], t: f32) {
    let (w, now) = (row(0.0, 1.0).w, lines[1]);
    let said = |p: &mut Pen, y: f32, c: Rgba, s: &str| {
        let f = p.letters.larger(Font::Body, w, s);
        label(p, f, row(y, 16.0), Align::Middle, c, s);
    };
    let ink = c[1].fade(0.4 + 0.6 * t);
    if !now.contains('\n') {
        if let Some(f) = [Font::BodyTwice, Font::SmallTwice].into_iter().find(|f| p.letters.width(*f, now) as f32 <= w)
        {
            said(p, 3.0, c[0], lines[0]);
            label(p, f, row(23.0, 24.0), Align::Middle, ink, now);
            return said(p, 51.0, c[0].fade(t), lines[2]);
        }
    }
    let (f, one, two) = match title(p.letters, Font::Title, w, now) {
        Title::Two(one, two) if !now.contains('\n') => (Font::Title, one, two),
        _ => sung(p.letters, w, now),
    };
    // of two languages each has its own size
    let g = if now.contains('\n') { p.letters.larger(f, w, &two) } else { f };
    let f = if now.contains('\n') { p.letters.larger(f, w, one) } else { f };
    label(p, f, row(18.0, 16.5), Align::Middle, ink, one);
    label(p, g, row(34.5, 16.5), Align::Middle, ink, &two);
    // below two rows only ordinary letters have room
    label(p, Font::Body, row(52.0, 16.0), Align::Middle, c[0].fade(t), lines[2]);
}

// Upper right corner

/// Widths of the signs a theme has drawn
#[derive(Clone, Copy, Debug)]
pub struct Signs {
    pub battery: f32,
    pub bolt: f32,
    pub phones: f32,
    pub moon: f32,
    pub gap: f32,
}
/// Where they stand, by their left edge
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub clock: Short,
    pub battery: f32,
    /// 0 to 5 cells of the battery, and that it is time to load it
    pub cells: usize,
    pub low: bool,
    pub bolt: Option<f32>,
    pub phones: Option<f32>,
    pub moon: Option<f32>,
    /// `30분`, behind the moon; empty when it stops after this song
    pub minutes: (f32, Short),
    /// `읽는 중 312/1,204`, for a place behind the clock
    pub reading: Option<Short>,
}
/// The status, from `right` to the left
pub fn status(p: &Pen, s: &Status, f: Font, right: f32, w: &Signs) -> Corner {
    let mut x = right + w.gap;
    let mut next = |wide: f32| {
        x -= wide + w.gap;
        x
    };
    let battery = next(w.battery);
    let bolt = s.charging.then(|| next(w.bolt));
    let phones = s.plug.then(|| next(w.phones));
    let text = s.sleep.map_or(Short::default(), |m| short(format_args!("{}", p.words.minutes(m))));
    let stops = s.sleep.is_some() || s.after_song;
    let minutes = if text.is_empty() { 0.0 } else { next(p.letters.width(f, &text) as f32) };
    let moon = stops.then(|| next(w.moon));
    Corner {
        clock: words::clock(&s.date),
        battery,
        cells: s.battery.min(5) as usize,
        low: s.battery <= 1 && !s.charging,
        bolt,
        phones,
        moon,
        minutes: (minutes, text),
        reading: s.scan.map(|n| short(format_args!("{}", p.words.reading(n)))),
    }
}

// Sheets, settings, notes

/// One value of a line of the settings
#[derive(Clone, Copy, Debug)]
pub struct Value<'a> {
    pub at: Rect,
    pub text: &'a str,
    pub feel: Feel,
    /// The present one of several
    pub on: bool,
    /// It opens a sheet: a name, not a choice that is made here
    pub alone: bool,
}
/// The room for the name of a setting, whether the buttons act on this line, and its values where they are touched
pub fn values<'a>(
    p: &Pen,
    r: Rect,
    values: &'a [&'a str],
    now: usize,
    feel: &'a [Feel],
) -> (Rect, bool, impl Iterator<Item = Value<'a>>) {
    let cells = kit::cells(p.letters, p.large, r, values);
    let end = if values.is_empty() { r.x + r.w } else { cells[0].x };
    let chosen = !feel.is_empty() && feel.iter().all(|f| f.chosen);
    let alone = values.len() == 1;
    let all = values.iter().zip(cells).enumerate().map(move |(i, (text, at))| Value {
        at,
        text,
        feel: feel.get(i).copied().unwrap_or_default(),
        on: i == now && !alone,
        alone,
    });
    (Rect { x: r.x + 8.0, w: end - r.x - 14.0, ..r }, chosen, all)
}
/// A complete loop takes precedence over the queue setting. Marking A alone does not.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) enum Repeat {
    #[default]
    Off,
    All,
    One,
    Ab,
}
impl Repeat {
    pub(crate) fn of(now: &Now, queue: u8) -> Self {
        if matches!(now.ab, (Some(_), Some(_))) {
            Self::Ab
        } else {
            [Self::Off, Self::All, Self::One][queue.min(2) as usize]
        }
    }
    pub(crate) fn value(self, w: &Words) -> &'static str {
        match self {
            Self::Off => w.repeats[0],
            Self::All => w.repeats[1],
            Self::One => w.repeats[2],
            Self::Ab => "A-B",
        }
    }
    /// Where there is only room for a name, the key itself shows whether it is on.
    pub(crate) fn short<'a>(self, w: &Words, one: &'a mut Short) -> &'a str {
        match self {
            Self::Ab => "A-B",
            Self::One => {
                let _ = write!(one, "{} 1", w.repeat);
                one
            }
            _ => w.repeat,
        }
    }
}

/// Only these two keys have to show a switch position when the value has no room.
pub(crate) fn latched(at: Rect, value: Option<&str>, feel: Feel) -> bool {
    feel.on && value.is_none() && (at == at::SMALL[0] || at == at::SMALL[1])
}

/// Leave two points clear of the key and of Shop's lamp or Lagoon's drop.
/// Keep the sign for a single song even when its name would displace the lamp.
pub(crate) fn beside_lamp<'a>(p: &Pen, r: Rect, lamp_left: bool, name: &'a str) -> (Rect, &'a str) {
    let room = Rect { x: r.x + if lamp_left { 14. } else { 2. }, w: r.w - 16., ..r };
    let one = name.strip_suffix(" 1") == Some(p.words.repeat) && p.letters.width(Font::Small, name) as f32 > room.w;
    (room, if one { "1" } else { name })
}

/// The final dots in the large Arabic shuffle label lie below the usual baseline.
pub(crate) fn key_line(p: &Pen, r: Rect, name: &str) -> Rect {
    if p.large && p.words.tongue.script == Script::Arabic && name == p.words.shuffle {
        r.moved(0., -2.)
    } else {
        r
    }
}

/// A dark selected key, as in the settings. Keep descenders above its lower edge.
pub(crate) fn reversed(p: &mut Pen, at: Rect, text: &str, key: &Nine, rim: Rim, ink: Rgba) {
    lay(p.list, key, rim, at, Rgba::WHITE);
    let (f, r) = word(p, at, over_lamp(p, at), text);
    label(p, f, r, Align::Middle, ink, text);
}

/// Fixed baselines for both keys, including when the value changes. The tallest
/// pair of Body and Small would need more than the 28 points available.
pub(crate) fn stacked(script: Script, middle: f32, mut first: Rect, mut second: Rect) -> (Rect, Rect) {
    // Offsets of two 12-point lines, allowing for marks above Thai and below Arabic.
    let (a, b) = match script {
        Script::Arabic => (-15., -2.),
        Script::Thai => (-13., 1.),
        Script::Georgian => (-14., -1.),
        _ => (-14., 0.),
    };
    (first.y, second.y) = (middle + a, middle + b);
    (first.h, second.h) = (12., 12.);
    (first, second)
}

/// The two buttons that have a value, repeat and shuffle, stand side by side: how wide the longest of all their names with a
/// value is, without the gap. So both have the same shape, whatever their values are, and none changes it when it is touched.
pub fn longest_pair(p: &Pen, f: Font) -> f32 {
    longest_of(p.letters, p.words, [f; 2])
}
fn longest_of(t: &Type, w: &Words, [f, g]: [Font; 2]) -> f32 {
    let wide = |name, values: &[&str]| t.width(f, name) + values.iter().map(|v| t.width(g, v)).max().unwrap_or(0);
    wide(w.repeat, &w.repeats).max(wide(w.shuffle, &[w.off, w.on])) as f32
}
/// Name and value of such a button beside each other in its middle, small when they need it, and above each other when even
/// that is too wide; two places for `label`, `Align::Left`, and the letters of each. `at` is the button, `r` its room for words.
/// Large letters go closer to the rim, and the name is larger than the value.
pub fn pair(p: &Pen, at: Rect, r: Rect, name: &str, value: &str) -> ([Font; 2], Rect, Rect) {
    pair_of(p.letters, p.words, if p.large { close(at, r) } else { r }, name, value)
}
/// The room for large letters on a small key
fn close(at: Rect, r: Rect) -> Rect {
    Rect { x: at.x + 3.0, w: at.w - 6.0, ..r }
}
/// The word on a small key: its letters and its place
pub fn word(p: &Pen, at: Rect, r: Rect, s: &str) -> (Font, Rect) {
    if !p.large {
        return (fit(p.letters, &[Font::Body, Font::Small], r.w, s), r);
    }
    let r = close(at, r);
    (fit(p.letters, &[Font::Title, Font::Body, Font::Small], r.w, s), r)
}
/// Leave the foot of a key free for a lamp, including below Arabic dots.
pub(crate) fn over_lamp(p: &Pen, r: Rect) -> Rect {
    r.moved(0., if p.words.tongue.script == Script::Arabic { -3. } else { -1. })
}
/// Whether the small keys of the play page say their values in large letters. If not, the names alone are larger, and a key that
/// is on looks so.
pub fn valued(p: &Pen) -> bool {
    let (w, room) = (p.words, at::SMALL[0].w - 6.0);
    let fits = |f| longest_of(p.letters, w, f) + 3.0 <= room;
    let names =
        || [w.repeat, w.shuffle, w.lyrics, w.menu].iter().all(|s| p.letters.width(Font::Title, s) as f32 <= room);
    fits([Font::Title, Font::Body]) || fits([Font::Body; 2]) && !names()
}
fn pair_of(t: &Type, w: &Words, r: Rect, name: &str, value: &str) -> ([Font; 2], Rect, Rect) {
    if t.large && longest_of(t, w, [Font::Title, Font::Body]) + 3.0 <= r.w {
        let (n, v) = (t.width(Font::Title, name) as f32, t.width(Font::Body, value) as f32);
        let gap = (r.w - longest_of(t, w, [Font::Title, Font::Body])).min(5.0);
        let x = r.x + libm::floorf((r.w - n - v - gap) / 2.0);
        // both stand on one line
        let value = Rect { x: x + n + gap, w: v + 1.0, ..r }.moved(0.0, 1.0);
        return ([Font::Title, Font::Body], Rect { x, w: n + 1.0, ..r }, value);
    }
    let longest = |f| longest_of(t, w, [f; 2]) + 5.0;
    let f = if longest(Font::Body) <= r.w { Font::Body } else { Font::Small };
    // long words come closer to each other and to the rim, and then stand above each other, before one of them loses its end
    let (r, gap) = if longest(f) <= r.w { (r, 5.0) } else { (Rect { x: r.x - 2.0, w: r.w + 4.0, ..r }, 3.0) };
    if longest(f) - 5.0 + gap > r.w {
        let line = |s, y| {
            let w = (t.width(f, s) as f32 + 1.0).min(r.w);
            Rect::new(r.x + libm::floorf((r.w - w) / 2.0), y, w, r.h / 2.0)
        };
        // on a low button the two lines stand a little apart: accents above and dots below would touch
        let apart = ((26.0 - r.h) / 2.0).clamp(0.0, 1.0);
        let (a, b) = (line(name, r.y - apart), line(value, r.y + r.h / 2.0 + apart));
        let (a, b) = if w.tongue.is_tall() { stacked(w.tongue.script, r.middle().1, a, b) } else { (a, b) };
        return ([f; 2], a, b);
    }
    let (n, v) = (t.width(f, name) as f32, t.width(f, value) as f32);
    let x = r.x + libm::floorf((r.w - n - v - gap).max(0.0) / 2.0);
    ([f; 2], Rect { x, w: n + 1.0, ..r }, Rect { x: x + n + gap, w: (r.x + r.w - x - n - gap).max(0.0), ..r })
}
/// The letters of a line that says something for a moment
pub fn noted(p: &Pen, text: &str) -> Font {
    p.letters.larger(Font::Body, 280.0, text)
}
/// Its place `high` points high and as wide as its text, and what is to be clipped so
/// that it comes up from behind the player.
pub fn note(p: &Pen, text: &str, high: f32, t: f32) -> (Rect, Rect) {
    let wide = (p.letters.width(noted(p, text), text) as f32 + 30.0).min(310.0);
    // on the play page four buttons stand where the small player is on the others
    let edge = if p.page == Page::Play { 199.0 } else { 203.0 };
    let y = edge - libm::roundf((high + 2.0) * kit::ease(t));
    (Rect::new(libm::roundf(160.0 - wide / 2.0), y, wide, high), Rect::new(0.0, 0.0, 320.0, edge))
}

// Search

/// The face of a key inside the place where it is touched, the place of its letter, and in which letters
pub fn key(p: &Pen, r: Rect, name: &str, kind: KeyKind, feel: Feel) -> (Rect, Rect, Font) {
    let down = feel.down as u32 as f32;
    let face = Rect::new(r.x + 1.0, r.y + 1.0 + down, r.w - 2.0, r.h - 4.0);
    let mut text = Rect::new(face.x + 2.0, face.y - 1.0, face.w - 4.0, face.h);
    if kind != KeyKind::Letter {
        return (face, text, fit(p.letters, &[Font::Body, Font::Small], text.w, name));
    }
    // the first row has a digit in its corner
    if keys::top(r) {
        text = if r.w < 30.0 { text.moved(-3.0, 3.0) } else { text.moved(-2.0, 2.0) };
    }
    (face, text, Font::Title)
}
/// What was typed, in the room `r`: its end stays in sight, and only whole letters
#[derive(Clone, Copy, Debug)]
pub struct Typed<'a> {
    pub text: &'a str,
    /// Where it ends: the place of the next letter
    pub end: f32,
    /// The next one goes to the left of `end`: Hebrew, Arabic
    pub left: bool,
    /// Under the syllable that is still open
    pub open: Option<Rect>,
}
impl Typed<'_> {
    /// The left edge of a cursor `wide` points wide that is `off` points clear of the last letter
    pub fn caret(&self, off: f32, wide: f32) -> f32 {
        if self.left {
            self.end - off - wide
        } else {
            self.end + off
        }
    }
}
pub fn typed<'a>(t: &Type, f: Font, r: Rect, text: &'a str, open: bool) -> Typed<'a> {
    let (all, mut text, mut w) = (text.len(), text, t.width(f, text) as f32);
    let shaped = turn::needed(text);
    while let Some(c) = text.chars().next().filter(|&c| w > r.w || text.len() < all && t.letter(f, c) == 0) {
        text = &text[c.len_utf8()..];
        // joined letters are not as wide as they are alone
        w = if shaped { t.width(f, text) as f32 } else { w - t.letter(f, c) as f32 };
    }
    let (end, left) = if shaped { t.place(f, text, text.len()) } else { (w as i32, false) };
    let one = text.chars().next_back().filter(|_| open).map(|c| t.letter(f, c) as f32);
    let y = libm::roundf(r.y + r.h / 2.0) + 7.0;
    let (mut end, mut left, mut last) = (end as f32, left, one.map_or(0.0, |one| w - one));
    if t.turned {
        (end, left, last) = (w - end, !left, 0.0);
    }
    Typed { text, end: r.x + end, left, open: one.map(|one| Rect::new(r.x + last, y, one - 1.0, 1.0)) }
}
/// Places for `n` answers in `r`, from above: `high` points each when there are many, two or three share the height.
pub fn found(r: Rect, n: usize, high: f32) -> impl Iterator<Item = Rect> {
    let h = if n > 3 { high } else { libm::floorf(r.h / n.max(1) as f32) };
    (0..n).map(move |i| Rect { y: r.y + h * i as f32, h, ..r })
}
/// From where to where the letters that were typed go in one line of a name, which `ft_text::turn::line` drew on the left of a
/// place `room` wide
pub fn under(
    t: &Type,
    f: Font,
    room: f32,
    name: &str,
    line: Range<usize>,
    hit: &Option<Range<usize>>,
) -> Option<(f32, f32)> {
    let hit = hit.as_ref()?;
    let s = turn::line(name, line.clone());
    // the sign for the direction may stand in front
    let from = s.len() - line.len();
    let [a, b] = [hit.start, hit.end].map(|i| from + i.clamp(line.start, line.end) - line.start);
    t.part(f, room, &s, a..b)
}
/// The name of the only answer, with a line under what was typed: on one or two lines, or where it needs them, on three of
/// smaller letters. The first line is `r`; large letters take no more height than `high`. Returns how far below `r.y` it ends.
pub fn only(p: &mut Pen, r: Rect, high: f32, name: &str, hit: &Option<Range<usize>>, [ink, line]: [Rgba; 2]) -> f32 {
    let (f, step, lines) = only_lines(p.letters, r.w, high, name);
    let mut y = r.y;
    for part in lines {
        if let Some((a, b)) = under(p.letters, f, r.w, name, part.clone(), hit) {
            let low = match f {
                Font::SmallTwice => 12.0,
                Font::Title => 9.0,
                _ => 7.0,
            };
            let y = libm::roundf(y + r.h / 2.0) + low;
            // under the letters: the lower end of a g lies over it
            p.list.rect(Rect::new(r.x + a, y, (b - a - 1.0).max(1.0), 1.0), line, 0.0);
        }
        p.letters.draw_in(p.list, f, Rect { y, ..r }, Align::Left, ink, &turn::line(name, part));
        y += step;
    }
    y - r.y
}
/// How `only` breaks a name: in which letters, how far apart its lines are, and the lines
pub fn only_lines(t: &Type, w: f32, high: f32, name: &str) -> (Font, f32, Vec<Range<usize>>) {
    let whole = |f: Font, l: &[Range<usize>]| l.last().is_none_or(|l| t.width(f, &name[l.clone()]) as f32 <= w);
    if t.large {
        // the largest letters in which all of the name has room, no word torn
        for (f, step, most) in [(t.up(Font::Title), 22.0, 2), (Font::Title, 19.0, 3)] {
            let lines = even(t, f, name, w, most);
            let fits = step * lines.len() as f32 <= high && whole(f, &lines);
            if fits && ft_text::wrap::broken(name, &lines) == 0 {
                return (f, step, lines);
            }
        }
    }
    let lines = even(t, Font::Title, name, w, 2);
    if !whole(Font::Title, &lines) {
        return (Font::Body, 17.0, even(t, Font::Body, name, w, 3));
    }
    (Font::Title, 19.0, lines)
}
/// The only answer in the room `r`: its name by `only`, and below it all that is known about it, `step` apart, or closer under a
/// long name; before a line is lost the last two share one. `fall`: 0 at the top of the room, 0.5 in its middle.
pub fn alone(p: &mut Pen, r: Rect, fall: f32, step: f32, (row, hit): &(Row, Option<Range<usize>>), c: [Rgba; 3]) {
    let mut facts = about(p, row);
    // three facts or more keep three lines
    let free = r.h - 20.0 - 15.0 * facts.len().clamp(1, 3).saturating_sub(1) as f32;
    let (font, line, lines) = only_lines(p.letters, r.w, free, row.name);
    let high = line * lines.len() as f32;
    let gap = if lines.len() > 1 { 4.0 } else { 7.0 };
    // the last fact needs the height of its letters only
    let apart = |n: usize| libm::floorf((r.h - high - gap - 16.0) / n.saturating_sub(1).max(1) as f32).min(step);
    if facts.len() > 2 && apart(facts.len()) < 14.0 {
        let last = facts.pop().unwrap_or_default();
        if let Some(f) = facts.last_mut() {
            *f = [f, " · ", &last].concat();
        }
    }
    // larger letters stand a little further apart than the theme asks for
    let step = if p.large { step.max(18.0) } else { step };
    let step = libm::floorf((r.h - high - gap - 16.0) / facts.len().saturating_sub(1).max(1) as f32).min(step);
    let all = if facts.is_empty() { high } else { high + gap + step * (facts.len() - 1) as f32 + 16.0 };
    let first = Rect { y: r.y + libm::floorf((r.h - all).max(0.0) * fall), h: 19.0, ..r };
    let mut y = first.y + only(p, first, free, row.name, hit, [c[0], c[1]]) + gap;
    let room = font != Font::Body && (step >= 18.0 || facts.len() < 2);
    let f = if room { one_size(p.letters, r.w, &facts) } else { Font::Body };
    for s in &facts {
        label(p, f, Rect { y, h: 18.0, ..r }, Align::Left, c[2], s);
        y += step;
    }
}
/// How much was found, in small letters at the most `room` wide: first the artists are left out, then the albums.
pub fn answers(p: &Pen, room: f32) -> String {
    let [songs, albums, artists] = p.m.model.found();
    let mut all = p.words.answers([songs, albums, artists]);
    for less in [[songs, albums, 0], [songs, 0, 0]] {
        if songs > 0 && p.letters.width(Font::Small, &all) as f32 > room {
            all = p.words.answers(less);
        }
    }
    all
}
/// The line under the letters that were typed, in a name drawn by `name` in `r`
pub fn hit(t: &Type, f: Font, r: Rect, s: &str, hit: &Option<Range<usize>>) -> Option<Rect> {
    let (from, to) = t.part(f, r.w, s, hit.clone()?)?;
    let low = match f {
        Font::SmallTwice => 11.0,
        Font::Title => 8.0,
        _ => 7.0,
    };
    let y = libm::roundf(r.y + r.h / 2.0) + low;
    Some(Rect::new(r.x + from, y, (to - from - 1.0).max(1.0), 1.0))
}
/// The cover of an album, or of the album in which a song stands
pub fn cover_of(p: &Pen, k: Kind) -> Option<Cover> {
    let i = match k {
        Kind::Album(i) => i,
        Kind::Song(_) => p.m.model.find(Shelf::Albums, k)?,
        _ => return None,
    };
    p.m.model.album(i).map(|a| a.cover)
}
/// Everything that is known about the only answer, a line each: artist, album, year, length, format
pub fn about(p: &Pen, row: &Row) -> Vec<String> {
    let m = p.m.model;
    let year = |y: u16| if y > 0 { short(format_args!("{y}")) } else { Short::default() };
    let all: [String; 4] = match row.kind {
        Kind::Song(i) => {
            let i = m.info(i);
            [row.note.into(), i.album.into(), String::from(&*words::length(row.ms)), i.format.into()]
        }
        Kind::Album(i) => {
            let y = year(m.album(i).map_or(0, |a| a.year));
            [row.note.into(), String::from(&*y), p.words.about(row.count, row.ms), String::new()]
        }
        _ => [row.note.into(), p.words.about(row.count, row.ms), String::new(), String::new()],
    };
    all.into_iter().filter(|s| !s.is_empty()).collect()
}

// Sound pages

/// Middle (y) of a slider of the equalizer
pub fn slider(r: Rect, gain: i8) -> f32 {
    r.y + 58.0 - 2.0 * gain as f32
}
/// How many of `cells` are lit by a value from 0 to 255
pub fn lit(v: u8, cells: usize) -> usize {
    (v as usize * cells + 127) / 255
}
/// A wave as upright pieces that hang together; `r.h` is the way from the lowest to the highest value.
pub fn wave(r: Rect, points: &[u8]) -> impl Iterator<Item = Rect> + '_ {
    let (step, middle) = (r.w / points.len().max(1) as f32, r.y + r.h / 2.0);
    let mut before = middle;
    points.iter().enumerate().map(move |(i, v)| {
        let y = middle + libm::roundf((128.0 - *v as f32) * r.h / 256.0);
        let (top, h) = (y.min(before), 1.0 + (before - y).abs());
        before = y;
        Rect::new(r.x + step * i as f32, top, step, h)
    })
}

// Scenes

/// What a scene shows where the cover belongs
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Face {
    /// 256x256
    Large(Tex),
    /// 128x128
    Small(Tex),
    /// It is on its way, and these are its two colours
    Colours([Rgba; 2]),
    /// There is none: the sleeve of the theme, coloured by the number
    Own(u32),
}
impl Face {
    pub fn of(now: &Now, m: &Moment) -> Option<Face> {
        if now.state == Playing::Nothing {
            return None;
        }
        if now.cover {
            return Some(Face::Large(Tex::COVER));
        }
        Some(now.album.and_then(|a| m.model.album(a)).map_or(Face::Own(now.id), |a| a.cover.into()))
    }
    /// Its texture and all of it, for `quad` and `card`; `None` when the theme draws its own
    pub fn whole(self) -> Option<(Tex, [(f32, f32); 4])> {
        let square = |t, n| (t, [(0.0, 0.0), (n, 0.0), (0.0, n), (n, n)]);
        match self {
            Face::Large(t) => Some(square(t, 256.0)),
            Face::Small(t) => Some(square(t, 128.0)),
            _ => None,
        }
    }
}
impl Face {
    /// Paper and print of a sleeve without a picture
    pub fn papers(self) -> [Rgba; 2] {
        match self {
            Face::Colours(c) => c,
            Face::Own(seed) => crate::scene::crates::papers(seed),
            _ => [Rgba::WHITE; 2],
        }
    }
}
impl From<Cover> for Face {
    fn from(c: Cover) -> Face {
        let rgb = |[r, g, b]: [u8; 3]| Rgba([r, g, b, 255]);
        match c {
            Cover::Here(t) => Face::Small(t),
            Cover::Coming(Some(c)) => Face::Colours(c.map(rgb)),
            Cover::Coming(None) => Face::Own(0),
            Cover::None { seed } => Face::Own(seed),
        }
    }
}
/// What happened in this step
#[derive(Clone, Copy, Debug, Default)]
pub struct Went {
    /// The picture has to be drawn again
    pub moves: bool,
    /// Another song, and it is the first one since the start: then everything stands where it belongs already
    pub new: bool,
    pub first: bool,
    pub plays: bool,
}
/// The frame of a scene: it knows the song, changes the covers over, brings a motor to its speed and to rest, and says when nothing
/// has to be drawn. Everything goes by time, never by the number of pictures.
#[derive(Clone, Debug)]
pub struct Stage {
    song: Option<u32>,
    pub face: Option<Face>,
    pub before: Option<Face>,
    /// 0 to 1: how far `face` has come over `before`
    pub fade: f32,
    /// 0 to 1: how far the motor is at its speed. `kit::ease` it, and add `speed * dt` to an angle
    pub motor: f32,
    /// Loudness left and right, quickly up and slowly down; 0 at rest
    pub loud: [f32; 2],
    /// The theme says itself when `loud` changes its picture.
    pub unseen: bool,
    /// The title. `draw` tells it what `set_title` says, or that it is not to be seen; the theme's `rest` is the title's.
    pub title: kit::Run,
    shown: (Playing, u32, Option<&'static crate::words::Words>),
}
impl Default for Stage {
    fn default() -> Stage {
        Stage {
            song: None,
            face: None,
            before: None,
            fade: 1.0,
            motor: 0.0,
            loud: [0.0; 2],
            unseen: false,
            title: kit::Run::default(),
            shown: (Playing::Nothing, 0, None),
        }
    }
}
impl Stage {
    /// Seconds for a change of covers, and for the motor to start or stop
    const CHANGE: f32 = 0.2;
    const START: f32 = 0.45;
    pub fn step(&mut self, m: &Moment) -> Went {
        let now = m.model.now();
        let plays = m.plays();
        let shown = (now.state, now.ms / 1000, Some(m.model.words()));
        let mut went = Went { moves: core::mem::replace(&mut self.shown, shown) != shown, plays, ..Went::default() };
        let song = (now.state != Playing::Nothing).then_some(now.id);
        if song != self.song {
            went = Went { moves: true, new: true, first: self.song.is_none() && self.face.is_none(), ..went };
            self.song = song;
            self.title.begin();
        }
        let face = Face::of(&now, m);
        if face != self.face {
            self.before = match (self.face, face) {
                (Some(Face::Large(_)), Some(Face::Large(_))) => Some(Face::Large(Tex::COVER_OLD)),
                (old, _) => old,
            };
            (self.fade, self.face, went.moves) = (if self.face.is_none() { 1.0 } else { 0.0 }, face, true);
        }
        went.moves |= kit::toward(&mut self.fade, 1.0, m.dt, Self::CHANGE);
        went.moves |= kit::toward(&mut self.motor, plays as u32 as f32, m.dt, Self::START);
        let needle = if plays { m.model.needle() } else { [0.0; 2] };
        for (v, to) in self.loud.iter_mut().zip(needle) {
            went.moves |= swing(v, to, m.dt, 0.03, 0.35) && !self.unseen;
        }
        went.moves |= self.title.stand(m.still());
        went.moves |= self.title.step(m.run());
        went
    }
}
/// A needle or a light that follows a loudness: a whole way takes `up` seconds, back `down` seconds. True while it moves.
pub fn swing(v: &mut f32, to: f32, dt: f32, up: f32, down: f32) -> bool {
    kit::toward(v, to, dt, if to > *v { up } else { down })
}
/// A light that goes to and fro over `cells` places, evenly, `rate` of them a second: 0 to `cells - 1`, with the parts between
pub fn to_and_fro(seconds: f32, cells: usize, rate: f32) -> f32 {
    let way = cells.saturating_sub(1).max(1) as f32;
    let x = libm::fmodf(seconds * rate, 2.0 * way);
    if x > way {
        2.0 * way - x
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    fn letters() -> Type {
        let mut t = Type::new();
        let names = [(Font::Small, "small"), (Font::Body, "body"), (Font::Bold, "bold"), (Font::Title, "title")];
        for (f, n) in names {
            let path = std::format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"));
            t.add(f, std::fs::read(path).unwrap()).unwrap();
        }
        t
    }
    const SHAPE: RowShape =
        RowShape { sign: 13.0, name: [27.0, 32.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };

    #[test]
    fn two_lines_keep_their_marks_inside_the_key() {
        let t = letters();
        for (script, names, values) in [
            (Script::Arabic, ["تكرار", "عشوائي"], ["معطل", "مفعّل", "الكل", "واحدة"]),
            (Script::Arabic, ["تکرار", "تصادفی"], ["خاموش", "روشن", "همه", "یکی"]),
            (Script::Thai, ["เล่นซ้ำ", "สุ่มเล่น"], ["ปิด", "เปิด", "ทั้งหมด", "หนึ่ง"]),
            (Script::Hebrew, ["חזרה", "ערבוב"], ["כבוי", "פעיל", "הכול", "אחד"]),
            (Script::Latin, ["Lặp lại", "Trộn bài"], ["Tắt", "Bật", "Tất cả", "Một"]),
            (Script::Georgian, ["გამეორ.", "არევა"], ["არა", "კი", "ყველა", "ერთი"]),
        ] {
            let bounds = |f, r: Rect, words: &[&str]| {
                let y = libm::roundf(t.centre(f, r).y) as i32;
                words
                    .iter()
                    .map(|s| t.high(f, s))
                    .map(|(a, b)| (y + a, y + b))
                    .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                    .unwrap()
            };
            let r = Rect::new(0., 1., 60., 12.);
            let (a, b) = if script == Script::Hebrew { (r, r.moved(0., 14.)) } else { stacked(script, 14., r, r) };
            let (top, end) = bounds(Font::Small, a, &names);
            let (start, foot) = bounds(Font::Small, b, &values);
            assert!(top >= 1 && end <= start && foot <= 27, "{} {top}..{end} {start}..{foot}", names[0]);
        }
    }
    #[test]
    fn both_buttons_with_a_value_have_one_shape() {
        let t = letters();
        for w in [words::words(1), words::words(2)] {
            for wide in 30..100 {
                let shape = |name: &str, value: &str| {
                    let (f, a, b) = pair_of(&t, w, Rect::new(0.0, 0.0, wide as f32, 20.0), name, value);
                    (f[0] as usize, (a.y, a.h), (b.y, b.h))
                };
                let first = shape(w.repeat, w.repeats[0]);
                assert!(w.repeats.iter().all(|v| shape(w.repeat, v) == first), "{wide}");
                assert!([w.off, w.on].iter().all(|v| shape(w.shuffle, v) == first), "{wide}");
            }
        }
    }
    #[test]
    fn words_beside_each_other_have_one_size() {
        let mut t = letters();
        let (long, short) = ("Alles zusammen", "Mix");
        let room = t.width(Font::Body, long) as f32 - 1.0;
        assert_eq!(fit(&t, &[Font::Body, Font::Small], room, short) as u8, Font::Body as u8);
        // the second button is 20 points wider than the first; both have a rim of 3 points
        t.beside = [(long, room + 6.0), (short, room + 26.0), ("", 0.0), ("", 0.0)];
        for (s, room) in [(long, room), (short, room + 20.0)] {
            assert_eq!(fit(&t, &[Font::Body, Font::Small], room, s) as u8, Font::Small as u8, "{s}");
            assert_eq!(t.fitting(Font::Body, room, s) as u8, Font::Small as u8, "{s}");
            assert_eq!(t.fitting(Font::Body, room + 1.0, s) as u8, Font::Body as u8, "{s}");
        }
        assert_eq!(t.fitting(Font::Body, 5.0, "") as u8, Font::Body as u8);
        // each button is as wide as its own word wants it: a short one is no reason for small letters
        let own = |s: &str| t.width(Font::Body, s) as f32 + 10.0;
        let own = [(long, own(long)), (short, own(short)), ("", 0.0), ("", 0.0)];
        t.beside = own;
        for (s, wide) in [own[0], own[1]] {
            assert_eq!(t.fitting(Font::Body, wide - 10.0, s) as u8, Font::Body as u8, "{s}");
        }
        assert_eq!(t.fitting(Font::Body, room, "other") as u8, Font::Body as u8);
    }
    #[test]
    fn no_letter_of_a_title_is_left_alone() {
        let t = letters();
        for s in ["夕暮れのバス停で待っている", "여름 끝에서 우리가 기다리던 버스", "The Long Way Home to You"]
        {
            let all = t.width(Font::Title, s);
            for w in all / 2 + 20..all {
                let Title::Two(a, b) = title(&t, Font::Title, w as f32, s) else { panic!("{s} in {w}") };
                let (a, b) = (t.width(Font::Title, a), t.width(Font::Title, &b));
                assert!(a.max(b) <= w && 3 * a.min(b) >= a.max(b), "{s} in {w}: {a} and {b}");
            }
        }
    }
    /// The end of what is typed is seen, and the cursor stands where the next letter comes: on the left of Hebrew and Arabic
    #[test]
    fn typed_from_both_sides() {
        let t = letters();
        let r = Rect::new(20.0, 10.0, 90.0, 24.0);
        for (s, left) in
            [("Winter Orange and more", false), ("שלום עולם של מוזיקה", true), ("أغاني الصيف الطويلة جدا", true)]
        {
            for n in s.char_indices().map(|(i, c)| i + c.len_utf8()) {
                let got = typed(&t, Font::Title, r, &s[..n], false);
                let wide = t.width(Font::Title, got.text) as f32;
                assert!(s[..n].ends_with(got.text) && wide <= r.w && (n < 12 || wide > 30.0), "{s}: {got:?}");
                assert_eq!((got.left, got.end), (left, if left { r.x } else { r.x + wide }), "{s}");
                assert!(got.caret(1.0, 1.0) == if left { r.x - 2.0 } else { r.x + wide + 1.0 });
            }
        }
        // a letter is not taken from under its marks
        let thai = typed(&t, Font::Title, r, "ที่นี่มีเพลงที่นี่มีเพลงที่นี่", false).text;
        assert!(t.letter(Font::Title, thai.chars().next().unwrap()) > 0);
    }
    #[test]
    fn nothing_in_a_row_touches_another_thing() {
        let (demo, mut t, mut list) = (Demo::new(), letters(), List::default());
        let m = Moment { model: &demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let long = "아주 긴 이름의 노래와 The Longest Name of a Song There Has Ever Been in This Shop";
        for (large, page, name) in [false, true]
            .into_iter()
            .flat_map(|l| [Page::Shelf, Page::Queue].into_iter().flat_map(move |p| ["Ab", long].map(|n| (l, p, n))))
        {
            let p = Pen {
                list: &mut list,
                letters: &mut t,
                words: words::words(2),
                m: &m,
                large,
                page,
                shelf: if page == Page::Queue { Shelf::Queue } else { Shelf::Songs },
                index: 1,
                run: 0.0,
                clip: None,
                end: None,
                naming: false,
                keys: crate::keys::Face::LATIN,
                twin: ("", 0),
                wait: crate::kit::STILL,
            };
            let at = Rect::new(9.0, 55.0, 280.0, 24.0);
            let r = Row {
                name,
                note: "Harbor Lane",
                ms: 6_754_000,
                starred: true,
                pushed: true,
                ..Row::new(Kind::Song(3))
            };
            let push =
                (page == Page::Shelf).then(|| Push { at: Rect::new(230.0, 58.0, 51.0, 17.0), ..Push::default() });
            let x = row(&p, at, &r, push, &SHAPE);
            let star = x.star.unwrap().0;
            let last = push.map_or(at.x + at.w - 32.0, |p| p.at.x);
            assert!(x.name.x + x.name.w <= star - 5.0 && star + 5.0 < x.tail.x, "{x:?}");
            assert!(x.tail.x + x.tail.w <= last + 2.0 && x.name.w > 20.0, "{x:?}");
            assert_eq!(x.note.is_some(), name == "Ab");
            assert_eq!((x.next.is_some(), x.grip.is_some()), (page == Page::Queue, page == Page::Queue));
            assert!(x.next.is_none_or(|n| n.x >= at.x && n.x + n.w < x.name.x));
            if large && page == Page::Queue {
                let r = Row { name: "Winter Orange", ms: 273_000, starred: false, ..r };
                for note_right in [false, true] {
                    let s = RowShape { gap: 5., note_right, ..SHAPE };
                    let full = row(&p, Rect { w: 300., ..at }, &r, None, &s);
                    let artist = p.letters.width(Font::Small, r.note) as f32;
                    let title = p.letters.width(full.font, r.name) as f32;
                    let room = full.tail.x - s.gap - full.name.x - title - 9.;
                    for missing in 1..=5 {
                        let at = Rect { w: 300. + artist - room - missing as f32, ..at };
                        let plan = row(&p, at, &r, None, &s);
                        let note = plan.note.unwrap();
                        assert_eq!(note.w, artist);
                        assert!(note.x >= plan.name.x + title + 4.);
                        assert!(note.x + note.w <= plan.tail.x - s.gap);
                    }
                }
            }
        }
    }
    #[test]
    fn titles_take_two_lines_or_roll() {
        let t = letters();
        assert_eq!(title(&t, Font::Title, 150.0, "여름 끝의 버스"), Title::One("여름 끝의 버스"));
        let two = "Somewhere Between the Last Train";
        let w = t.width(Font::Title, "Somewhere Between") as f32 + 2.0;
        assert_eq!(title(&t, Font::Title, w, two), Title::Two("Somewhere Between", "the Last Train".into()));
        let long = "Somewhere Between the Last Train and the First Bus of the Morning";
        assert_eq!(title(&t, Font::Title, 150.0, long), Title::One(long));
        assert_eq!(title(&t, Font::Title, 150.0, ""), Title::One(""));
    }
    #[test]
    fn the_line_of_the_song() {
        let t = letters();
        let now = Now {
            state: Playing::Yes,
            ms: 60_000,
            len_ms: 240_000,
            ab: (Some(30_000), None),
            title: "x",
            ..Now::default()
        };
        let a = track(&t, &now, None).unwrap();
        assert_eq!((a.knob, a.full.w, a.marks[1], a.flag), (22.0 + 69.0, 69.0, None, None));
        assert!(a.time.is_some() && a.marks[0].is_some_and(|x| x < a.knob));
        for g in [-1.0, 0.0, 0.5, 1.0, 9.0] {
            let b = track(&t, &now, Some(g)).unwrap();
            let r = b.flag.unwrap().0;
            assert!(r.x >= 8.0 && r.x + r.w <= 312.0);
            assert!(b.time.is_none_or(|t| r.x + r.w < t.x));
        }
        assert!(track(&t, &Now::default(), None).is_none() && mini(&t, &Now::default()).is_none());
        // a song whose length is not known
        assert_eq!(track(&t, &Now { len_ms: 0, ..now }, Some(0.5)).unwrap().marks, [None, None]);
    }
    #[test]
    fn a_title_that_may_not_move_asks_for_nothing() {
        let mut run = kit::Run::default();
        run.step(2.0);
        assert!(run.stand(true), "it was on its way");
        assert!(!run.stand(true) && run.since == 0.0);
        run.drawn(0.9);
        assert_eq!(run.rest(), u32::MAX);
        run.stand(false);
        run.drawn(0.9);
        assert!(run.rest() < u32::MAX);
    }
    #[test]
    fn a_stage_comes_to_rest() {
        let mut demo = Demo::new();
        let mut s = Stage::default();
        let mut run = |demo: &Demo, n: usize| -> usize {
            (0..n)
                .filter(|_| s.step(&Moment { model: demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 }).moves)
                .count()
        };
        assert!(run(&demo, 60) > 25);
        demo.obey(&crate::Intent::Toggle);
        run(&demo, 60);
        assert_eq!(run(&demo, 200), 0);
    }
    #[test]
    fn small_sums() {
        assert_eq!([0, 1, 127, 128, 254, 255].map(|v| lit(v, 18)), [0, 0, 9, 9, 18, 18]);
        assert_eq!([0.0, 1.0, 16.0, 17.0, 32.0].map(|s| to_and_fro(s, 17, 1.0)), [0.0, 1.0, 16.0, 15.0, 0.0]);
        let w: Vec<Rect> = wave(Rect::new(0.0, 0.0, 96.0, 20.0), &[128; 96]).collect();
        assert!(w.len() == 96 && w.iter().all(|r| r.h == 1.0 && r.y == 10.0));
        assert_eq!(found(Rect::new(0.0, 0.0, 9.0, 150.0), 3, 28.0).last().map(|r| (r.y, r.h)), Some((100.0, 50.0)));
        let t = letters();
        let r = typed(&t, Font::Title, Rect::new(10.0, 32.0, 60.0, 24.0), "가나다라마바사아자차카타", true);
        assert!(r.end <= 70.0 && r.text.ends_with("타") && r.open.is_some());
        assert!(hit(&t, Font::Body, Rect::new(0.0, 0.0, 90.0, 20.0), "한글", &Some(1..3)).is_none());
    }
}
