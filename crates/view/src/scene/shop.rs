// SPDX-License-Identifier: MIT
//! Record Shop: a wooden counter with everything that belongs to it. A list of songs is the back of a sleeve, names of albums and
//! artists are the dividers in a box, the queue is a till receipt, answers are index cards, settings an order form, and the keyboard
//! that of a label maker. `art/shop` draws and photographs the things.
mod answers;
mod corner;

use crate::{
    art::{self, shop as a, shop_snd as snd},
    build,
    build::name,
    keys,
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Shelf, Status},
    scene::{crates::Dress, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::vec::Vec;
use core::ops::Range;
use corner::Corner;
use ft_draw::{Align, Cmd, Font, List, Nine, Rect, Rgba, Sprite, Tex};
use ft_text::turn;

const INK: Rgba = Rgba::hex(0x342A28);
/// Second things: rust brown, like the red ink of the forms after some years
const NOTE: Rgba = Rgba::hex(0x9A5A3E);
const FAINT: Rgba = Rgba::hex(0xA89884);
const RULE: Rgba = Rgba::hex(0xE6D9BC);
const RED: Rgba = Rgba::hex(0xC4482F);
/// The line under the head of an index card
const HEAD: Rgba = Rgba::hex(0xD9937F);
/// Paint on wood
const CREAM: Rgba = Rgba::hex(0xFBF2DC);
const DIM: Rgba = Rgba::hex(0xDCBF98);
const AMBER: Rgba = Rgba::hex(0xF5B849);
const DARK: Rgba = Rgba::hex(0x2A1A12);

/// The paper of the queue
const RECEIPT: Rgba = Rgba::hex(0xF6F6EE);

/// Room for the shadow around the pictures of things: left, top, right, bottom
const RIM: [f32; 4] = [3.0, 3.0, 5.0, 5.0];
const CARD_RIM: [f32; 4] = [5.0, 4.0, 9.0, 9.0];
const SHEET_RIM: [f32; 4] = [5.0, 3.0, 9.0, 9.0];
const NOTE_RIM: [f32; 4] = [4.0, 4.0, 7.0, 6.0];
const LABEL_RIM: [f32; 4] = [1.0, 1.0, 2.0, 2.0];
const FACE_RIM: [f32; 4] = [3.0, 3.0, 6.0, 7.0];
const EMBOSS_RIM: [f32; 4] = [2.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(9.0, 55.0, 302.0, 144.0), Rect::new(9.0, 55.0, 302.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(247.0, 3.0, 51.0, 17.0), Rect::new(231.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(295.0, 55.0, 18.0, 144.0),
    all: Rect::new(221.0, 32.0, 42.0, 18.0),
    mix: Rect::new(266.0, 32.0, 42.0, 18.0),
};
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_WOOD,
    crate_glass: false,
    edge: Rgba::hex(0xE9DCC0),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::SHEET_EDGE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};
/// The slot of the time line, a little larger than the way of its knob
const SLOT: Rect = Rect::new(at::LINE.x - 2.0, at::LINE.y - 1.0, at::LINE.w + 4.0, 9.0);
/// What a row is made of
#[derive(Clone, Copy, PartialEq)]
enum Stuff {
    /// Printed on the back of a sleeve
    Print,
    /// A divider in the box, with a paper label on it
    Divider,
    /// An index card
    Card,
    /// A line of the till receipt
    Receipt,
}
/// The rows of this page stand in the box, not on paper
fn boxed(p: &Pen) -> bool {
    let m = p.m.model;
    let last = m.rows(p.shelf).checked_sub(1).and_then(|i| m.row(p.shelf, i));
    match last {
        _ if p.shelf == Shelf::Found => true,
        Some(r) => !matches!(r.kind, Kind::Song(_)),
        // a folder with nothing in it still has the board that leads out of it
        None => matches!(p.shelf, Shelf::Folder(1..)),
    }
}

pub struct Shop {
    corner: Corner,
    /// `boxed`, asked once for each picture
    boxed: bool,
    /// A long line that is sung, broken into two
    sung: (u32, Vec<Range<usize>>),
}
impl Shop {
    pub fn new() -> Shop {
        Shop { corner: Corner::new(), boxed: false, sung: (0, Vec::new()) }
    }
}
impl Default for Shop {
    fn default() -> Self {
        Self::new()
    }
}

/// A thing of the size `r`; its picture is larger by the rim.
fn lay(l: &mut List, n: &Nine, rim: [f32; 4], r: Rect, c: Rgba) {
    l.nine(n, Rect::new(r.x - rim[0], r.y - rim[1], r.w + rim[0] + rim[2], r.h + rim[1] + rim[3]), c, 0.0);
}
/// A board or a card in its box, from `top`, one row high or, if it is the last one, down to the bottom. It has no lower edge:
/// the next one stands in front of it. The chosen one is pulled up a little and drawn after the others: it ends where the next
/// one begins.
fn stand(p: &mut Pen, n: &Nine, at: Rect, top: f32, up: f32, last: bool, c: Rgba) -> Rect {
    let rows = PLACES.rows[p.large as usize];
    let end = rows.y + rows.h;
    let h = if last { (end - at.y).max(at.h) } else { at.h } + 6.0;
    let b = Rect::new(at.x, at.y + top - up, at.w, h);
    if last || at.y + at.h > end - 2.0 {
        lay(p.list, n, RIM, b, c);
        return b;
    }
    // behind the round corners of the next one it goes on a little
    let h = if up == 0.0 { at.h + 4.0 } else { at.h + up - 1.0 };
    let edge = [n.edge[0], n.edge[1], n.edge[2], 0];
    let cut = Nine { sprite: Sprite { h: n.sprite.h - n.edge[3] as u16, ..n.sprite }, edge, ..*n };
    lay(p.list, &cut, [RIM[0], RIM[1], RIM[2], 0.0], Rect { h, ..b }, c);
    b
}
/// Puts a piece, drawn since order `from`, into the orders of the pieces before it: its things under their letters, which it does
/// not touch. Then all keys and all their letters are one order each. Only as long as few corners have to move for it.
fn join(l: &mut List, from: usize) {
    const MOST: u32 = 256;
    let page = |t: Tex| (Tex::letters(0)..=Tex::letters(7)).contains(&t);
    let mut k = from;
    while k < l.cmds.len() {
        let Cmd::Tris { tex, blend, first, count } = l.cmds[k] else { return };
        let mut found = None;
        for (j, c) in l.cmds[..k].iter().enumerate().rev() {
            match *c {
                Cmd::Tris { tex: t, blend: b, first: f, count: n } if t == tex && b == blend => {
                    found = (first - f - n <= MOST).then_some((j, f + n));
                    break;
                }
                Cmd::Tris { tex: t, .. } if page(t) => {}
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
/// The front of something made of brushed metal, lighter where it leans to the lamp
fn front(l: &mut List, r: Rect) {
    let from = l.verts.len();
    lay(l, &a::FACE, FACE_RIM, r, Rgba::WHITE);
    for v in &mut l.verts[from..] {
        let k = ((v.y as f32 / 16.0 - r.y) / r.h).clamp(0.0, 1.0);
        v.rgba = Rgba::WHITE.mix(Rgba::hex(0xCBC2B8), k).0;
    }
}
/// Only the border of a picture whose middle is empty: the chip need not look at every point of that
fn hollow(l: &mut List, n: &Nine, r: Rect, c: Rgba) {
    let (s, e) = (n.sprite, n.edge.map(|v| v as u16));
    let part = |k: usize, size: u16, e: [u16; 2], to: (f32, f32)| {
        let [a, b] = e.map(|v| v as f32);
        [
            (0, e[0], to.0, a),
            (e[0], size - e[0] - e[1], to.0 + a, to.1 - a - b),
            (size - e[1], e[1], to.0 + to.1 - b, b),
        ][k]
    };
    for (i, j) in (0..9).map(|k| (k % 3, k / 3)).filter(|k| *k != (1, 1)) {
        let (u, w, x, wide) = part(i, s.w, [e[0], e[2]], (r.x, r.w));
        let (v, h, y, high) = part(j, s.h, [e[1], e[3]], (r.y, r.h));
        l.stretch(&Sprite { x: s.x + u, y: s.y + v, w, h, ..s }, Rect::new(x, y, wide, high), c, 0.0);
    }
}
/// A card of the shop with its printed frame
fn card(l: &mut List, r: Rect) {
    lay(l, &a::CARD, CARD_RIM, r, Rgba::WHITE);
    hollow(l, &a::FRAME, r.inset(1.0), NOTE.fade(0.55));
}
/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
fn centred(l: &mut List, s: &Sprite, x: f32, y: f32, c: Rgba) {
    let (w, h) = s.size();
    l.sprite(s, libm::floorf(x - w / 2.0), libm::floorf(y - h / 2.0), c, 0.0);
}
fn label(p: &mut Pen, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
    p.letters.label(p.list, f, r, a, c, s);
}
/// A cover much smaller than its picture: four looks at it, a little apart, are mixed so that it does not crumble.
fn cover(l: &mut List, tex: Tex, side: f32, r: Rect) {
    let d = side / r.w / 4.0;
    for (i, (x, y)) in [(-d, -d), (d, d), (d, -d), (-d, d)].into_iter().enumerate() {
        let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        let uv = [(x, y), (side + x, y), (x, side + y), (side + x, side + y)];
        l.quad(tex, ft_draw::Blend::Alpha, at, uv, [Rgba::WHITE.fade(1.0 / (i + 1) as f32); 4], [0.0; 4]);
    }
}
/// The sleeve of an album, or a small one of plain paper in the colours it has in the boxes
fn sleeve(l: &mut List, c: Cover, seed: u32, r: Rect) {
    let plain = |seed| super::crates::papers(seed).into();
    let (paper, label) = match c {
        Cover::Here(t) => return cover(l, t, 128.0, r),
        Cover::Coming(Some([p, q])) => (Rgba([p[0], p[1], p[2], 255]), Rgba([q[0], q[1], q[2], 255])),
        Cover::Coming(None) => plain(seed),
        Cover::None { seed } => plain(seed),
    };
    let (x, y) = r.middle();
    bar(l, r.inset(r.w * 0.3), DARK);
    let d = r.w * 0.3;
    l.stretch(&a::DOT, Rect::new(x - d / 2.0, y - d / 2.0, d, d), label, 0.0);
    l.stretch(&a::KRAFT, r, paper, 0.0);
}
/// Where the cover of the song that plays can be found small
fn sleeve_now(p: &Pen, now: &Now) -> Cover {
    match now.album.and_then(|i| p.m.model.album(i)).map(|a| a.cover) {
        Some(c) => c,
        None => Cover::None { seed: now.id },
    }
}

impl Shop {
    fn stuff(&self, p: &Pen, row: &Row) -> Stuff {
        match (p.page, p.shelf, row.kind) {
            (Page::Queue, ..) => Stuff::Receipt,
            (_, Shelf::Found, _) => Stuff::Card,
            // the folders beside songs are written on the same paper
            (_, _, Kind::Song(_)) => Stuff::Print,
            _ if !self.boxed => Stuff::Print,
            _ => Stuff::Divider,
        }
    }
    /// `다음에` as a price tag on the row; when the song is in, another tag hangs there at an angle.
    fn tag(&self, p: &mut Pen, push: Push) {
        let r = push.at;
        let [up, down, inn] = match p.large {
            false => [&a::TAG, &a::TAG_DOWN, &a::TAG_IN],
            true => [&a::TAG_L, &a::TAG_DOWN_L, &a::TAG_IN_L],
        };
        let (x, w) = (r.x + 10.0, r.w - 13.0);
        let s = if push.feel.on { p.words.pushed } else { p.words.push };
        let large = if p.large { Font::Title } else { Font::Body };
        let f = [large, Font::Body, Font::Small].into_iter().find(|f| p.letters.width(*f, s) as f32 <= w);
        let f = f.unwrap_or(Font::Small);
        // for a long word the paper is longer between its hole and its end
        let longer = r.w - PLACES.push[p.large as usize].w;
        let hang = |l: &mut List, paper: &Sprite, y: f32, c: Rgba| {
            let at = Rect::new(r.x - 3.0, r.y - y, paper.w as f32 + longer, paper.h as f32);
            l.nine(&Nine { sprite: *paper, edge: [20, 4, 12, 4], repeat: false }, at, c, 0.0);
        };
        if !push.feel.on {
            hang(p.list, if push.feel.down { down } else { up }, 3.0, Rgba::WHITE);
            label(p, f, Rect::new(x, r.y, w, r.h), Align::Middle, CREAM, s);
            return;
        }
        hang(p.list, inn, 5.0, if push.feel.down { DIM } else { Rgba::WHITE });
        // the letters climb with the tag, each one point at a time
        let wide = p.letters.width(f, s) as f32;
        let x = x + ((w - wide) / 2.0).max(0.0);
        let top = p.letters.centre(f, r).y;
        p.letters.climb(p.list, f, RED, s, &|a| {
            let up = (r.x + r.w / 2.0 - x - a) * 0.09 * (r.w - longer) / r.w;
            (x + a, top + libm::roundf(up))
        });
    }
    /// The right end of a row: length or number of songs, a star. Returns where the name has to end.
    fn tail(&self, p: &mut Pen, at: Rect, row: &Row, end: f32, ink: Rgba) -> f32 {
        let f = p.font();
        let song = matches!(row.kind, Kind::Song(_));
        let mut x = end;
        let mut put = |p: &mut Pen, s: &str| {
            let w = p.letters.width(f, s) as f32;
            label(p, f, Rect::new(x - w, at.y, w + 2.0, at.h), Align::Left, ink, s);
            x -= w + 8.0;
        };
        match song {
            _ if row.broken => put(p, p.words.broken),
            true if row.ms > 0 => put(p, &words::time(row.ms)),
            false if row.count > 0 => put(p, &p.words.songs(row.count)),
            _ => {}
        }
        if row.starred {
            centred(p.list, &a::STAR_ROW, x - 3.0, at.y + at.h / 2.0, Rgba::WHITE);
            x -= 12.0;
        }
        x
    }
    /// The name, and behind it in small rust letters whose it is, where there is room
    fn who(&self, p: &mut Pen, r: Rect, row: &Row, ink: Rgba, note: Rgba) {
        let f = p.font();
        let wide = p.letters.width(f, row.name) as f32;
        name(p, f, r, Align::Left, ink, row.name);
        let left = r.w - wide - 9.0;
        if !row.note.is_empty() && left > 34.0 {
            label(p, Font::Body, Rect::new(r.x + wide + 9.0, r.y, left, r.h), Align::Left, note, row.note);
        }
    }
    fn printed(&self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        // the mark that shows how far the list has come keeps its own margin
        let over = (at.x + at.w - 308.0).max(0.0);
        let at = Rect { w: at.w - over, ..at };
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        if feel.chosen {
            // the strip comes out from under the numbers
            let w = 34.0 + (at.w - 34.0) * ease(feel.t);
            lay(p.list, &a::STRIPE, RIM, Rect::new(at.x, at.y, w, at.h - 1.0), Rgba::WHITE);
        } else if feel.down {
            bar(p.list, Rect::new(at.x + 1.0, at.y, at.w - 2.0, at.h - 1.0), RULE);
        }
        let ink = if row.broken { FAINT } else { INK };
        let mut gap = if p.large { 32.0 } else { 27.0 };
        let y = at.y + at.h / 2.0;
        let folder = !matches!(row.kind, Kind::Song(_));
        if folder {
            let mut x = at.x + 13.0;
            if row.playing && matches!(row.kind, Kind::Folder(_)) {
                centred(p.list, &a::PLAYS, x, y, Rgba::WHITE);
                x += 14.0;
                gap += 14.0;
            }
            centred(p.list, kind_sign(row.kind), x, y, Rgba::WHITE);
        } else if row.playing {
            centred(p.list, &a::PLAYS, at.x + 13.0, y, Rgba::WHITE);
        } else if row.pushed && push.is_none() {
            // chosen for a page of the drawer; the row under the hand has its tag
            centred(p.list, &a::TICK, at.x + 13.0, y, Rgba::WHITE);
        } else if row.number > 0 {
            let mut n = words::Short::default();
            let _ = core::fmt::Write::write_fmt(&mut n, format_args!("{}", row.number));
            label(
                p,
                p.font(),
                Rect::new(at.x, at.y, gap - 7.0, at.h),
                Align::Right,
                if row.broken { FAINT } else { NOTE },
                &n,
            );
        } else {
            centred(p.list, &a::GROOVE, at.x + 13.0, y, Rgba::WHITE);
        }
        let end = match push {
            Some(t) => {
                let t = Push { at: t.at.moved(-over, 0.0), ..t };
                self.tag(p, t);
                t.at.x - 7.0
            }
            None => at.x + at.w - 8.0,
        };
        let end = self.tail(p, at, row, end, if row.broken { FAINT } else { NOTE });
        let x = at.x + gap;
        if folder && !feel.chosen {
            // a label pasted on the paper: what leads somewhere else is no song
            let wide = (p.letters.width(p.font(), row.name) as f32 + 12.0).min(end - x + 5.0);
            lay(p.list, &a::LABEL, LABEL_RIM, Rect::new(x - 5.0, at.y + 3.0, wide, at.h - 7.0), Rgba::WHITE);
        }
        self.who(p, Rect::new(x, at.y, end - x, at.h), row, ink, FAINT);
    }
    fn divider(&self, p: &mut Pen, at: Rect, row: &Row, feel: Feel) {
        let last = p.index + 1 == p.m.model.rows(p.shelf);
        let up = if feel.chosen { libm::roundf(2.0 * ease(feel.t)) } else { 0.0 };
        const TONES: [Rgba; 4] = [Rgba::WHITE, Rgba::hex(0xE0DAD6), Rgba::hex(0xF6EAD8), Rgba::hex(0xEDDCD0)];
        let tone = TONES[(p.index.wrapping_mul(7) >> 1) as usize % 4];
        // The last board shows its whole face
        let b = stand(p, &a::BOARD, at, 3.0, up, last, if feel.down { tone.mix(DIM, 0.6) } else { tone });
        let line = Rect::new(b.x, b.y, b.w, at.h - 2.0);
        let end = self.tail(p, line, row, at.x + at.w - 9.0, Rgba::hex(0x6B4226));
        let f = p.font();
        let folder = matches!(row.kind, Kind::Folder(_)) && !row.name.starts_with("↑ ");
        let lead = if row.playing { 12.0 } else { 0.0 };
        let mark = lead + if folder { 15.0 } else { 0.0 };
        let wide = (p.letters.width(f, row.name) as f32 + 15.0 + mark).clamp(40.0, end - at.x - 8.0);
        let paper = Rect::new(at.x + 7.0, b.y + 3.0, wide, line.h - 6.0);
        if feel.chosen {
            lay(p.list, &a::STRIPE, RIM, paper.inset(-1.0), Rgba::WHITE);
        } else {
            lay(p.list, &a::LABEL, LABEL_RIM, paper, Rgba::WHITE);
        }
        if row.playing {
            centred(p.list, &a::PLAYS, paper.x + 10.0, line.y + line.h / 2.0, Rgba::WHITE);
        }
        if folder {
            centred(p.list, &a::K_FOLDER, paper.x + lead + 12.0, line.y + line.h / 2.0, Rgba::WHITE);
        }
        let text = Rect::new(paper.x + 7.0 + mark, line.y, paper.w - 12.0 - mark, line.h);
        name(p, f, text, Align::Left, INK, row.name);
        let x = paper.x + paper.w + 8.0;
        if !row.note.is_empty() && end - x > 34.0 {
            label(p, Font::Body, Rect::new(x, line.y, end - x, line.h), Align::Left, Rgba::hex(0x7A5233), row.note);
        }
    }
    fn card(&self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let last = p.index + 1 == p.m.model.rows(p.shelf);
        let up = if feel.chosen { libm::roundf(2.0 * ease(feel.t)) } else { 0.0 };
        let b = stand(p, &a::INDEX, at, 2.0, up, last, if feel.down { RULE } else { Rgba::WHITE });
        let line = Rect::new(b.x, b.y, b.w, at.h - 3.0);
        if last {
            // its whole face is seen, with the lines printed on it
            bar(p.list, Rect::new(b.x + 1.0, b.y + at.h - 4.0, b.w - 2.0, 1.0), HEAD);
            let mut y = b.y + at.h + 8.0;
            while y < b.y + b.h - 6.0 {
                bar(p.list, Rect::new(b.x + 1.0, y, b.w - 2.0, 1.0), Rgba::hex(0xC9D8DC));
                y += 12.0;
            }
        }
        if feel.chosen {
            lay(
                p.list,
                &a::STRIPE,
                RIM,
                Rect::new(line.x + 2.0, line.y + 1.0, line.w - 6.0, line.h - 1.0),
                Rgba::WHITE,
            );
        }
        let end = match push {
            Some(t) => {
                self.tag(p, Push { at: t.at.moved(-7.0, 1.0 - up), ..t });
                t.at.x - 14.0
            }
            None => at.x + at.w - 11.0,
        };
        let end = self.tail(p, line, row, end, if row.broken { FAINT } else { NOTE });
        let mut x = at.x + 27.0;
        if row.playing {
            centred(p.list, &a::PLAYS, at.x + 14.0, line.y + line.h / 2.0, Rgba::WHITE);
            if matches!(row.kind, Kind::Folder(_)) {
                centred(p.list, &a::K_FOLDER, x + 1.0, line.y + line.h / 2.0, Rgba::WHITE);
                x += 15.0;
            }
        } else if row.pushed && push.is_none() {
            centred(p.list, &a::TICK, at.x + 14.0, line.y + line.h / 2.0, Rgba::WHITE);
        } else {
            centred(p.list, kind_sign(row.kind), at.x + 14.0, line.y + line.h / 2.0, Rgba::WHITE);
        }
        self.who(p, Rect::new(x, line.y, end - x, line.h), row, if row.broken { FAINT } else { INK }, FAINT);
    }
    fn receipt(&self, p: &mut Pen, at: Rect, row: &Row, feel: Feel) {
        let moved = feel.down && feel.t > 0.0;
        if at.x < PLACES.rows[p.large as usize].x {
            // pushed to the side the line is a strip of its own, and what is written under it comes out at its end
            let strip = Rect::new(at.x + 3.0, at.y, at.w - 3.0, at.h);
            bar(p.list, strip, RECEIPT);
            // it lies over the paper: light on its upper edge, shade below it and at its end
            for (r, k) in [
                (Rect { y: at.y - 1.0, h: 1.0, ..strip }, 0.16),
                (Rect { y: at.y + at.h - 1.0, h: 1.0, ..strip }, 0.34),
                (Rect { y: at.y + at.h, h: 1.0, ..strip }, 0.14),
                (Rect::new(at.x + at.w, at.y, 1.0, at.h), 0.34),
                (Rect::new(at.x + at.w + 1.0, at.y, 2.0, at.h), 0.14),
            ] {
                bar(p.list, r, DARK.fade(k));
            }
        }
        let mut at = Rect::new(at.x + 5.0, at.y, at.w - 10.0, at.h);
        if moved {
            at.y -= libm::roundf(2.0 * ease(feel.t));
            lay(p.list, &a::STRIPE, RIM, at, Rgba::WHITE);
        } else if feel.chosen {
            let w = 16.0 + (at.w - 16.0) * ease(feel.t);
            p.list.nine(&a::MARKER, Rect::new(at.x, at.y + 1.0, w, at.h - 2.0), Rgba::WHITE, 0.0);
        } else if feel.down {
            bar(p.list, at, Rgba::hex(0xEAE4D4));
        }
        let y = at.y + at.h / 2.0;
        let (mut ink, mut note) = (INK, NOTE);
        if row.past || row.broken {
            (ink, note) = (FAINT, FAINT);
        }
        // one column for the signs, so that all names begin at the same place
        if p.shelf != Shelf::Queue || !row.playing {
            centred(p.list, &a::GRIP, at.x + at.w - 13.0, y, Rgba::WHITE);
        }
        let end = self.tail(p, at, row, at.x + at.w - 30.0, note);
        let left = PLACES.rows[0].x + 5.0;
        let sign = at.x + 16.0;
        let mut x = (at.x + 34.0).max(left + 3.0);
        if row.past {
            centred(p.list, &a::STAMP, sign, y, Rgba::WHITE);
        } else if row.playing {
            centred(p.list, &a::PLAYS, sign, y, Rgba::WHITE);
        } else if row.pushed {
            let w = p.letters.width(Font::Small, p.words.next) as f32 + 4.0;
            // a long word pushes the name of the song on
            let slip = Rect::new(libm::roundf(sign - w / 2.0).max(left), y - 7.0, w, 14.0);
            x = x.max(slip.x + w + 4.0);
            if x > end {
                return;
            }
            // the feet and marks of some writings reach beyond the paper of the others
            let (high, low) = p.letters.high(Font::Small, p.words.next);
            let line = p.letters.centre(Font::Small, slip).y;
            let top = slip.y.min(line + high as f32 - 1.0);
            let h = (slip.y + slip.h).max(line + low as f32 + 1.0) - top;
            bar(p.list, Rect { y: top, h, ..slip }, INK);
            label(p, Font::Small, slip, Align::Middle, Rgba::hex(0xF7F4EA), p.words.next);
        }
        if x < end {
            self.who(p, Rect::new(x, at.y, end - x, at.h), row, ink, FAINT);
        }
    }
}
/// Small signs in front of answers
fn kind_sign(k: Kind) -> &'static Sprite {
    match k {
        Kind::Song(_) => &a::GROOVE,
        Kind::Album(_) | Kind::Genre(_) => &a::K_ALBUM,
        Kind::Artist(_) => &a::K_ARTIST,
        _ => &a::K_FOLDER,
    }
}

impl Theme for Shop {
    fn name(&self) -> [&'static str; 2] {
        ["음반 가게", "Record Shop"]
    }
    fn group(&self) -> u16 {
        art::SHOP
    }
    fn places(&self) -> &Places {
        &PLACES
    }
    fn scene(&mut self) -> &mut dyn Scene {
        &mut self.corner
    }
    fn dress(&self) -> &Dress {
        &DRESS
    }

    fn ground(&mut self, p: &mut Pen, page: Page) {
        self.boxed = page == Page::Shelf && boxed(p);
        let g = match page {
            Page::Play => &a::G_PLAY,
            Page::Lyrics => &a::G_LEAF,
            Page::Queue => &a::G_RECEIPT,
            Page::Settings | Page::Equalizer | Page::Wheel => &a::G_FORM,
            Page::Drawer => &a::G_DRAWER,
            Page::Search => &a::G_KEYS,
            Page::Shelf if self.boxed => &a::G_BIN,
            Page::Shelf => &a::G_SLEEVE,
        };
        p.list.blend(ft_draw::Blend::Solid);
        // The opaque amplifier face and the wood behind the little player hide the paper beneath.
        let hole = match p.page {
            Page::Equalizer => Some([13, 68, 307, 193]),
            Page::Shelf if self.boxed => Some([41, 204, 311, 234]),
            _ => None,
        };
        if let Some([x, y, right, bottom]) = hole {
            for [x0, y0, x1, y1] in [[0, 0, 320, y], [0, y, x, bottom], [right, y, 320, bottom], [0, bottom, 320, 240]]
            {
                let part = Sprite { x: g.x + x0, y: g.y + y0, w: x1 - x0, h: y1 - y0, ..*g };
                p.list.sprite(&part, x0 as f32, y0 as f32, Rgba::WHITE, 0.0);
            }
        } else {
            p.list.sprite(g, 0.0, 0.0, Rgba::WHITE, 0.0);
        }
        p.list.blend(ft_draw::Blend::Alpha);
        if page == Page::Queue {
            p.list.nine(&a::DASHES, Rect::new(20.0, 53.0, 282.0, 1.0), Rgba::WHITE, 0.0);
        }
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, f) in feel.iter().enumerate().filter(|f| f.0 != now) {
            let (x, y) = (at::TABS[i].x, if f.down { 2.0 } else { 0.0 });
            let s = if i % 2 == 0 { &a::TAB_A } else { &a::TAB_B };
            let r = Rect::new(x + 4.5, 5.0 + y, 58.0, 23.0);
            // pushed down it goes deeper into the box
            let from = p.list.cmds.len();
            let s = Sprite { h: s.h - y as u16, ..*s };
            p.list.sprite(&s, x - 1.0, 1.0 + y, if f.down { DIM } else { Rgba::WHITE }, 0.0);
            kit::tab(p.list, p.letters, &[Font::Body], r.moved(0.0, 1.0), DARK.fade(0.55), names[i]);
            kit::tab(p.list, p.letters, &[Font::Body], r, CREAM.fade(if f.off { 0.5 } else { 1.0 }), names[i]);
            join(p.list, from);
        }
        if let Some(name) = names.get(now) {
            let x = at::TABS[now].x;
            let tone = match p.page {
                Page::Queue => RECEIPT,
                Page::Lyrics => Rgba::hex(0xFCF4E4),
                _ => Rgba::hex(0xFBF3E2),
            };
            // It lies in front of its neighbours and is a little wider, but not wider than the page below it
            let (left, right) = (if now > 0 { 3.0 } else { 0.0 }, if now < 4 { 3.0 } else { 0.0 });
            let ((w, h), wide) = (a::TAB_ON.size(), left + right);
            let tab = Nine { sprite: a::TAB_ON, edge: [20, 0, 20, 0], repeat: false };
            p.list.nine(&tab, Rect::new(x - 2.0 - left, 0.0, w + wide, h), tone, 0.0);
            let down = if feel[now].down { NOTE } else { INK };
            kit::tab(
                p.list,
                p.letters,
                &[Font::Bold, Font::Body, Font::Small],
                Rect::new(x + 5.0 - left, 3.0, 54.0 + wide, 24.0),
                down,
                name,
            );
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        if now.state == Playing::Nothing {
            // an empty line on the card, and in small letters why
            p.list.nine(&a::SLOT, SLOT, Rgba::WHITE, 0.0);
            let f = p.font();
            let w = p.end.unwrap_or(298.0) - 22.0;
            return label(p, f, Rect::new(22.0, 36.0, w, 18.0), Align::Left, FAINT, now.title);
        }
        let (x, y) = at::STAR;
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        centred(p.list, s, x, y + if star.down { 1.0 } else { 0.0 }, if star.down { DIM } else { Rgba::WHITE });
        let line = at::LINE;
        let k = match (grab, now.len_ms) {
            (Some(g), _) => g,
            (_, 0) => 0.0,
            (_, len) => (now.ms as f32 / len as f32).min(1.0),
        };
        let place = |k: f32| line.x + line.w * k.clamp(0.0, 1.0);
        let mut t = words::time(now.ms);
        if now.len_ms > 0 {
            let _ = core::fmt::Write::write_fmt(&mut t, format_args!(" / {}", &*words::time(now.len_ms)));
        }
        let row = Rect::new(42.0, 36.0, 256.0, 18.0);
        let wide = p.letters.width(Font::Body, &t) as f32;
        // the flag would hide half of the numbers
        let over = |g: f32| p.list.place(Rect::new(place(g), line.y - 20.0, 0.0, 0.0)).x;
        if grab.is_none_or(|g| over(g) + 34.0 < row.x + row.w - wide) {
            label(p, Font::Body, row, Align::Right, NOTE, &t);
        }
        let r = Rect { w: p.end.map_or(row.w - wide - 10.0, |end| end - row.x), ..row };
        let f = build::titled(p.letters, r.w, now.title);
        name(p, f, r, Align::Left, INK, now.title);
        p.list.nine(&a::SLOT, SLOT, Rgba::WHITE, 0.0);
        let here = libm::roundf(place(k));
        if here > line.x {
            bar(p.list, Rect::new(line.x, line.y + 2.0, here - line.x, 3.0), RED);
        }
        if now.len_ms > 0 {
            for ms in [now.ab.0, now.ab.1].into_iter().flatten() {
                let x = libm::roundf(place(ms as f32 / now.len_ms as f32));
                bar(p.list, Rect::new(x - 1.0, line.y - 3.0, 2.0, 13.0), INK);
            }
        }
        p.list.sprite(&a::KNOB, here - 10.0, line.y - 7.0, if grab.is_some() { DIM } else { Rgba::WHITE }, 0.0);
        if let Some(g) = grab {
            // the time it would go to, on a small flag over the finger
            let s = words::time((now.len_ms as f32 * g) as u32);
            let w = p.letters.width(Font::Title, &s) as f32 + 16.0;
            let r = p.list.place(Rect::new((here - w / 2.0).clamp(8.0, 312.0 - w), 33.0, w, 20.0));
            bar(p.list, Rect::new(here - 1.0, 52.0, 2.0, 6.0), Rgba::hex(0xA93C28));
            lay(p.list, &a::FLAG, RIM, r, Rgba::WHITE);
            label(p, Font::Title, r, Align::Middle, CREAM, &s);
        }
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        for (i, (f, (x, y, _))) in feel.iter().zip(at::BIG).enumerate() {
            let sign = match (i, middle) {
                (0, _) => &a::S_PREV,
                (2, _) => &a::S_NEXT,
                (_, Sign::Pause) => &a::S_PAUSE,
                _ => &a::S_PLAY,
            };
            let button = match (i, f.down) {
                (1, false) => &a::BIG,
                (1, true) => &a::BIG_DOWN,
                (_, false) => &a::SIDE,
                (_, true) => &a::SIDE_DOWN,
            };
            // a button that does nothing lies in the shade, not only its sign
            let tone = match f {
                Feel { off: true, .. } => Rgba::hex(0xB3A89C),
                Feel { down: true, .. } => Rgba::hex(0xE6DDD0),
                _ => Rgba::WHITE,
            };
            centred(p.list, button, x, y, tone);
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            centred(p.list, sign, x, y, Rgba::WHITE.fade(if f.off { 0.5 } else { 1.0 }));
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let latched = build::latched(at, value, feel);
        let (n, y) = if feel.down || latched { (&a::IVORY_DOWN, 1.0) } else { (&a::IVORY, 0.0) };
        lay(p.list, n, RIM, at, if feel.off { Rgba::hex(0xC9BDA6) } else { Rgba::WHITE });
        let ink = if feel.off { Rgba::hex(0x94866F) } else { INK };
        let r = at.moved(0.0, y);
        let Some(value) = value else {
            if latched {
                let (room, text) = build::beside_lamp(p, r, false, text);
                centred(p.list, &a::LAMP_ON, r.x + r.w - 7.0, r.middle().1, Rgba::WHITE);
                label(p, Font::Title, build::over_lamp(p, room), Align::Middle, ink, text);
                return join(p.list, from);
            }
            let (f, r) = build::word(p, at, r.inset(4.0), text);
            let r = build::key_line(p, r, text);
            label(p, f, r, Align::Middle, if p.large && feel.on { RED } else { ink }, text);
            return join(p.list, from);
        };
        if p.large {
            let ([f, g], one, two) = build::pair(p, at, r.inset(2.0), text, value);
            label(p, f, one, Align::Left, ink, text);
            label(p, g, two, Align::Left, if feel.on { RED } else { NOTE }, value);
            return join(p.list, from);
        }
        let lamp = if feel.on { &a::LAMP_ON } else { &a::LAMP };
        centred(p.list, lamp, r.x + r.w - 9.0, r.y + 20.0, Rgba::WHITE);
        let w = at.w - 10.0;
        let one = Rect::new(r.x + 7.0, r.y + 2.0, w, 13.0);
        let two = Rect::new(r.x + 7.0, r.y + 15.0, w - 13.0, 10.0);
        let (font, one, two) = if p.words.tongue.is_tall() {
            let (a, b) = build::stacked(p.words.tongue.script, r.middle().1, one, two);
            (Font::Small, a, b)
        } else {
            (Font::Body, one, two)
        };
        label(p, font, one, Align::Left, ink, text);
        label(p, Font::Small, two, Align::Left, if feel.on { RED } else { NOTE }, value);
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        let end = p.end.unwrap_or(if buttons.is_some() { PLACES.all.x - 6.0 } else { 306.0 });
        // the receipt is narrower than the other papers
        let x = if p.page == Page::Queue { 20.0 } else { 15.0 };
        let r = Rect::new(x, 32.0, end - x, 19.0);
        let wide = p.letters.width(Font::Bold, text) as f32;
        let small = p.letters.width(Font::Body, note) as f32;
        // The name first; the note stays while there is room for both, or for the name of a kind of lists in any language
        let both = wide.min(72.0) + small + 9.0 <= r.w;
        let room = if both && small > 0.0 { r.w - small - 9.0 } else { r.w };
        name(p, Font::Bold, Rect { w: room, ..r }, Align::Left, INK, text);
        if room < r.w {
            label(p, Font::Body, Rect::new(r.x + wide.min(room) + 9.0, r.y, small + 2.0, r.h), Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            self.button(p, PLACES.all, p.words.all, all);
            self.button(p, PLACES.mix, p.words.mix, mix);
        }
    }
    fn button(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        // the receipt ends before the other papers do
        let at = if p.page == Page::Queue { Rect { w: at.w.min(304.0 - at.x), ..at } } else { at };
        let n = if feel.down || feel.on { &a::KRAFT_DOWN } else { &a::KRAFT_SLIP };
        lay(p.list, n, RIM, at, Rgba::WHITE);
        let ink = if feel.off { FAINT } else { INK };
        let at = match p.button_room(at, text, 6.0) {
            Ok(room) => room,
            Err(room) => return p.minus(room, ink),
        };
        let font = build::fit(p.letters, &[Font::Body, Font::Small], at.w - 6.0, text);
        label(p, font, Rect::new(at.x + 1.0, at.y, at.w - 1.0, at.h), Align::Middle, ink, text);
        join(p.list, from);
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let from = p.list.cmds.len();
        match self.stuff(p, row) {
            Stuff::Print => self.printed(p, at, row, feel, push),
            Stuff::Divider => self.divider(p, at, row, feel),
            Stuff::Card => self.card(p, at, row, feel, push),
            Stuff::Receipt => self.receipt(p, at, row, feel),
        }
        // a line of the receipt that is being moved lies over the others
        if !(feel.down && p.page == Page::Queue) {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let r = PLACES.letters;
        let dark = self.boxed;
        if feel.down {
            bar(p.list, r, if dark { Rgba::hex(0x5A3D2A) } else { RULE });
        }
        let step = r.h / letters.len().max(1) as f32;
        for (i, s) in letters.iter().enumerate() {
            let y = libm::roundf(r.y + step * (i as f32 + 0.5));
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x + 2.0, y - 5.0, r.w - 4.0, 10.0), RED);
            }
            let ink = match (here, dark) {
                (true, _) => CREAM,
                (_, true) => DIM,
                _ => NOTE,
            };
            label(p, Font::Small, Rect::new(r.x, y - 5.0, r.w, 10.0), Align::Middle, ink, s);
        }
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = PLACES.letters;
        let y = libm::roundf((y - 16.0).clamp(r.y - 4.0, r.y + r.h - 28.0));
        let x = r.x - 42.0 + libm::roundf(8.0 * (1.0 - ease(t)));
        p.list.sprite(&a::BUBBLE, x - 1.0, y - 4.0, Rgba::WHITE.fade(t), 0.0);
        label(p, Font::Title, Rect::new(x, y, 34.0, 32.0), Align::Middle, RED.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        let thing = if p.page == Page::Queue { &a::STAMP_TOOL } else { &a::EMPTY };
        let (w, h) = thing.size();
        // the thing itself in the middle, not the thing with its shadow
        if p.page != Page::Queue {
            p.list.stretch(&a::EMPTY_SHADOW, Rect::new(160.0 - 70.0, 60.0, w, h), DARK, 0.0);
        }
        let (x, y) = if p.page == Page::Queue { (160.0 - 20.0, 96.0) } else { (160.0 - 70.0, 60.0) };
        p.list.stretch(thing, Rect::new(x, y, w, h), Rgba::WHITE, 0.0);
        let y = if p.page == Page::Queue { 150.0 } else { 163.0 };
        label(p, Font::Bold, Rect::new(16.0, y, 288.0, 14.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, y + 17.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        // the inside of the folder is dark
        let y = at.y + at.h / 2.0 - 16.0;
        label(p, Font::Body, Rect { y, h: 16.0, ..at }, Align::Middle, DIM, text);
        label(p, Font::Small, Rect { y: y + 18.0, h: 12.0, ..at }, Align::Middle, DIM, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        let r = at::MINI;
        let tone = if feel.chosen { Rgba::hex(0xDCCFC2) } else { Rgba::WHITE };
        p.list.sprite(&a::MINI, r.x - 3.0, r.y - 3.0, tone, 0.0);
        let button = if feel.down { &a::ROUND_DOWN } else { &a::ROUND };
        let (x, y) = at::MINI_BUTTON;
        centred(p.list, button, x, y, if feel.down { Rgba::hex(0xDCD3C6) } else { Rgba::WHITE });
        let plays = now.state == Playing::Yes || now.state == Playing::Loading;
        let sign = if plays { &a::M_PAUSE } else { &a::M_PLAY };
        let nothing = now.state == Playing::Nothing;
        let x = if plays { x + 0.5 } else { x + 1.0 };
        centred(p.list, sign, x, y + 0.5, Rgba::WHITE.fade(if nothing { 0.4 } else { 1.0 }));
        if nothing {
            // without a sleeve its place is not hollow: the wood beside it, turned over, so that the grain goes on
            let wood = Sprite { x: a::MINI.x + 35, y: a::MINI.y + 4, w: 29, h: 30, ..a::MINI };
            let [top_l, top_r, foot_l, foot_r] = ft_draw::list::texels(&wood);
            let at = ft_draw::list::corners(&wood, r.x + 17.5, r.y + 16.0, 0.0, 1.0);
            p.list.quad(wood.tex, ft_draw::Blend::Alpha, at, [top_r, top_l, foot_r, foot_l], [tone; 4], [0.0; 4]);
            let f = p.letters.larger(Font::Body, 219.0, p.words.not_playing);
            return name(p, f, Rect::new(45.0, 206.0, 219.0, 26.0), Align::Left, DIM.fade(0.75), p.words.not_playing);
        }
        let line = Rect::new(45.0, 207.0, 219.0, 17.0);
        sleeve(p.list, sleeve_now(p, now), now.id, Rect::new(11.0, 206.0, 26.0, 26.0));
        let time = words::time(now.ms);
        let wide = p.letters.width(Font::Body, &time) as f32;
        label(p, Font::Body, line, Align::Right, DIM, &time);
        let r = Rect { w: line.w - wide - 9.0, ..line };
        let f = p.letters.larger(Font::Body, r.w, now.title);
        name(p, f, r, Align::Left, CREAM, now.title);
        let k = if now.len_ms == 0 { 0.0 } else { (now.ms as f32 / now.len_ms as f32).min(1.0) };
        bar(p.list, Rect::new(line.x, 226.0, line.w, 3.0), DARK);
        bar(p.list, Rect::new(line.x, 226.0, libm::roundf(line.w * k), 2.0), AMBER);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down {
            bar(p.list, at, Rgba::hex(0xEDE6D4));
        }
        let r = Rect::new(at.x + 18.0, at.y, at.w - 26.0, at.h);
        if feel.on && p.index == 0 {
            centred(p.list, &a::PLAYS, at.x + 9.0, at.y + at.h / 2.0, Rgba::WHITE);
        }
        let f = match (p.large, feel.on) {
            (true, _) => Font::Title,
            (_, true) => Font::Bold,
            _ => Font::Body,
        };
        name(p, f, r, Align::Left, if feel.on { INK } else { Rgba::hex(0x857868) }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let n = match (kind, feel.down) {
            (KeyKind::Letter | KeyKind::Space, false) => &a::KEY_LETTER,
            (KeyKind::Letter | KeyKind::Space, true) => &a::KEY_LETTER_DOWN,
            // with nothing to show it is a plain key
            (KeyKind::Go, _) if feel.off => &a::KEY_LETTER,
            (KeyKind::Go, false) => &a::KEY_GO,
            (KeyKind::Go, true) => &a::KEY_GO_DOWN,
            (_, false) => &a::KEY_MODE,
            (_, true) => &a::KEY_MODE_DOWN,
        };
        let r = Rect::new(at.x + 1.0, at.y + if feel.down { 2.0 } else { 1.0 }, at.w - 3.0, at.h - 4.0);
        lay(p.list, n, RIM, r, if feel.off { Rgba::hex(0xD8CDB8) } else { Rgba::WHITE });
        let (x, y) = r.middle();
        let y = y - 1.0;
        let ink = if feel.off { FAINT } else { INK };
        // the keys of the first row have a digit in the corner
        let aside = if keys::top(at) { 3.0 } else { 0.0 };
        match (kind, text) {
            (KeyKind::Back, _) => centred(p.list, &a::BACK, x, y, ink),
            (KeyKind::Mode, "⇧") => {
                let ink = if feel.on || feel.chosen { RED } else { ink };
                centred(p.list, &a::UP, x, y - if feel.chosen { 2.0 } else { 0.0 }, ink);
                if feel.chosen {
                    bar(p.list, Rect::new(libm::floorf(x - 4.5), y + 4.0, 9.0, 2.0), ink);
                }
            }
            _ => {
                let f = if kind == KeyKind::Letter { Font::Title } else { Font::Body };
                let ink = if kind == KeyKind::Go && !feel.off { CREAM } else { ink };
                label(
                    p,
                    f,
                    Rect::new(r.x + 2.0 - aside, r.y - 1.0 + aside, r.w - 4.0, r.h - 1.0),
                    Align::Middle,
                    ink,
                    text,
                );
            }
        }
        join(p.list, from);
    }
    fn digit(&mut self, p: &mut Pen, at: Rect, digit: &str) {
        p.letters.draw(p.list, Font::Small, at.x + at.w - 11.0, at.y + 3.0, NOTE, digit);
    }
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool) {
        let r = at::TYPED;
        let f = Font::Title;
        // the end of a long text is what is being written
        let t = build::typed(p.letters, f, Rect { x: r.x + 14.0, w: r.w - 34.0, ..r }, text, open);
        let w = p.letters.width(f, t.text) as f32 + 26.0;
        let tape = Rect::new(r.x + 4.0, r.y + 2.0, w, 20.0);
        lay(p.list, &a::EMBOSS, EMBOSS_RIM, tape, Rgba::WHITE);
        let line = Rect::new(r.x + 14.0, tape.y, w, tape.h);
        label(p, f, line.moved(1.0, 1.0), Align::Left, Rgba::hex(0x7A1E16), t.text);
        label(p, f, line, Align::Left, Rgba::hex(0xFFF1E4), t.text);
        if let Some(r) = t.open {
            bar(p.list, Rect { y: tape.y + 17.0, ..r }, Rgba::hex(0xFFF1E4));
        }
        if blink {
            // two points wide and apart from the word: one beside it reads as an l
            p.list.stretch(&a::CARET, Rect::new(t.caret(3.0, 2.0), tape.y + 3.0, 2.0, 14.0), Rgba::WHITE, 0.0);
        }
    }
    fn answers(
        &mut self,
        p: &mut Pen,
        rows: &[(Row, Option<core::ops::Range<usize>>)],
        first: u32,
        total: u32,
        chosen: Option<u32>,
    ) {
        answers::draw(p, rows, first, total, chosen);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        // It comes out of the thing that was touched: downwards from a tab, upwards from a key
        let h = libm::roundf(at.h * ease(t));
        let up = from.y > at.y;
        let r = Rect::new(at.x, if up { at.y + at.h - h } else { at.y }, at.w, h.max(12.0));
        lay(p.list, &a::SHEET, SHEET_RIM, r, Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        if feel.chosen {
            lay(p.list, &a::STRIPE, RIM, Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0), Rgba::WHITE);
        } else if feel.down {
            bar(p.list, Rect::new(at.x + 1.0, at.y, at.w - 2.0, at.h - 1.0), RULE);
        }
        bar(p.list, Rect::new(at.x + 6.0, at.y + at.h - 1.0, at.w - 12.0, 1.0), RULE);
        if feel.on {
            centred(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, Rgba::WHITE);
        }
        let ink = match feel {
            Feel { off: true, .. } => FAINT,
            Feel { on: true, .. } => RED,
            _ => INK,
        };
        let r = Rect::new(at.x + 25.0, at.y, at.w - 33.0, at.h - 1.0);
        name(p, p.font(), r, Align::Left, ink, text);
        join(p.list, from);
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        // the thick letters of the open part are the widest
        let small = names.iter().zip(at).any(|(s, r)| p.letters.width(Font::Bold, s) as f32 > r.w - 9.0);
        for i in 0..4 {
            let from = p.list.cmds.len();
            let (r, f) = (at[i], feel[i]);
            let r = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 3.0, r.h - 3.0);
            if f.on {
                p.list.nine(&a::FORM_FULL, r, Rgba::WHITE, 0.0);
            } else {
                p.list.nine(&a::FORM_BOX, r, Rgba::WHITE, 0.0);
                if f.down {
                    bar(p.list, r.inset(2.0), RULE);
                }
            }
            let font = match (small, f.on) {
                (true, _) => Font::Small,
                (_, true) => Font::Bold,
                _ => Font::Body,
            };
            label(p, font, r.inset(3.0), Align::Middle, if f.on { CREAM } else { INK }, names[i]);
            join(p.list, from);
        }
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let from = p.list.cmds.len();
        let f = p.font();
        let cells = kit::cells(p.letters, p.large, at, values);
        if !feel.is_empty() && feel.iter().all(|f| f.chosen) {
            let r = Rect::new(at.x, at.y, at.w, at.h - 1.0);
            p.list.nine(&a::MARKER, r, Rgba::WHITE, 0.0);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let left = cells[0].x - at.x - 14.0;
        name(p, f, Rect::new(at.x + 8.0, at.y, left, at.h), Align::Left, INK, text);
        for (i, v) in values.iter().enumerate().take(kit::CELLS) {
            let r = cells[i];
            let feel = feel.get(i).copied().unwrap_or_default();
            // one value alone opens a sheet: it is a name, not a choice that is made
            let on = i == now && values.len() > 1;
            if on {
                p.list.nine(&a::FORM_FULL, r, Rgba::WHITE, 0.0);
            } else {
                p.list.nine(&a::FORM_BOX, r, Rgba::WHITE, 0.0);
            }
            if feel.down {
                bar(p.list, r.inset(2.0), if on { Rgba::hex(0xA93C28) } else { RULE });
            }
            let ink = match (feel.off, on) {
                (true, _) => FAINT,
                (_, true) => CREAM,
                _ if values.len() == 1 => RED,
                _ => INK,
            };
            label(p, f, r, Align::Middle, ink, v);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let (from, f) = (p.list.cmds.len(), p.font());
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let wide = p.letters.width(f, text) as f32;
        label(p, f, Rect::new(at.x + 8.0, at.y, at.w * 0.45, at.h), Align::Left, NOTE, text);
        let x = at.x + 16.0 + wide.min(at.w * 0.45);
        name(p, f, Rect::new(x, at.y, at.x + at.w - 8.0 - x, at.h), Align::Right, INK, value);
        join(p.list, from);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let f = build::noted(p, text);
        let wide = (p.letters.width(f, text) as f32 + 30.0).min(312.0);
        // from behind the small player, or the row of keys on the play page
        let edge = if p.page == Page::Play { 195.0 } else { 203.0 };
        let y = edge - libm::roundf(25.0 * ease(t));
        let r = Rect::new(libm::roundf(160.0 - wide / 2.0), y, wide, 30.0);
        p.list.clip(Some(Rect::new(0.0, 0.0, 320.0, edge)));
        lay(p.list, &a::NOTE, NOTE_RIM, r, Rgba::WHITE);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, 25.0), Align::Middle, INK, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        let paint = |p: &mut Pen, x: f32, s: &str| {
            p.letters.draw(p.list, Font::Body, x + 1.0, 8.0, DARK.fade(0.6), s);
            p.letters.draw(p.list, Font::Body, x, 7.0, CREAM, s)
        };
        let sign = |p: &mut Pen, s: &Sprite, x: f32, y: f32| {
            p.list.sprite(s, x + 1.0, y + 1.0, DARK.fade(0.6), 0.0);
            p.list.sprite(s, x, y, CREAM, 0.0);
        };
        paint(p, 9.0, &words::clock(&s.date));
        let mut x = 368.0;
        sign(p, &a::BATTERY, x, 8.0);
        for i in 0..s.battery.min(5) as usize {
            let c = if s.battery <= 1 { AMBER } else { CREAM };
            bar(p.list, Rect::new(x + 3.0 + 3.0 * i as f32, 11.0, 2.0, 3.0), c);
        }
        if s.charging {
            x -= 9.0;
            sign(p, &a::BOLT, x, 9.0);
        }
        if s.plug {
            x -= 16.0;
            sign(p, &a::PHONES, x, 8.0);
        }
        if s.sleep.is_some() || s.after_song {
            if let Some(m) = s.sleep {
                let t = p.words.minutes(m);
                x -= p.letters.width(Font::Body, &t) as f32 + 6.0;
                paint(p, x, &t);
            }
            x -= 11.0;
            sign(p, &a::MOON, x, 8.0);
        }
    }
    fn sings(&mut self, on: bool) {
        self.corner.sings = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(8.0, 160.0, 384.0, 72.0);
        card(p.list, r);
        // The new line comes up from below to the middle
        let d = libm::roundf(8.0 * (1.0 - ease(t)));
        // Even at the start of the rise the neighbouring lines stay inside the printed border.
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + (y + d).clamp(6.0, r.h - 6.0 - h), r.w - 24.0, h);
        let pale = Rgba::hex(0x9C8F7E);
        if p.large {
            return build::verse(p, &row, [pale, INK], lines, t);
        }
        label(p, Font::Body, row(7.0, 14.0), Align::Middle, pale, lines[0]);
        // a line too wide for the large letters is written in smaller ones, and then on two lines if it must be; nothing runs up here
        let ink = INK.fade(0.4 + 0.6 * t);
        let w = r.w - 24.0;
        if lines[1].contains('\n') {
            // in two languages
            let (_, one, two) = build::sung(p.letters, w, lines[1]);
            name(p, Font::Bold, row(22.0, 14.0), Align::Middle, ink, one);
            name(p, Font::Body, row(36.0, 14.0), Align::Middle, ink, &two);
        } else if p.letters.width(Font::Title, lines[1]) as f32 <= w {
            name(p, Font::Title, row(26.0, 20.0), Align::Middle, ink, lines[1]);
        } else {
            let of = kit::Print::default().s(lines[1]).0;
            if self.sung.0 != of {
                self.sung = (of, build::even(p.letters, Font::Bold, lines[1], w, 2));
            }
            let part = &self.sung.1;
            let top = if part.len() > 1 { 22.0 } else { 29.0 };
            for (i, at) in part.iter().enumerate() {
                // what does not fit into two lines either ends in the second
                let end = if i == 1 { lines[1].len() } else { at.end };
                let s = &turn::line(lines[1], at.start..end);
                p.letters.draw_in(p.list, Font::Bold, row(top + 14.0 * i as f32, 14.0), Align::Middle, ink, s);
            }
        }
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, pale.fade(t), lines[2]);
    }
    fn scroll(&mut self, p: &mut Pen, at: Rect, from: f32, to: f32) {
        let (way, thumb) = match p.page {
            // beside the receipt: a groove in the wood
            Page::Queue => (Rgba::hex(0x8F643A), CREAM),
            _ if self.boxed => (DARK, DIM),
            _ => (RULE, NOTE),
        };
        bar(p.list, at, way);
        let y = libm::roundf(at.y + at.h * from);
        let h = libm::roundf(at.h * (to - from)).max(8.0).min(at.y + at.h - y);
        bar(p.list, Rect::new(at.x, y, at.w, h), thumb);
    }
    /// The front of an amplifier: brushed metal, ten slots with black sliders
    fn equalizer(
        &mut self,
        p: &mut Pen,
        at: &[Rect; 10],
        gains: &[i8; 10],
        names: &[&str; 10],
        feel: &[Feel; 10],
        on: bool,
    ) {
        front(p.list, Rect::new(7.0, 62.0, 306.0, 137.0));
        p.list.clip(p.clip);
        for r in at {
            p.list.sprite(&a::SCALE, r.x, r.y + 2.0, Rgba::WHITE.fade(if on { 1.0 } else { 0.55 }), 0.0);
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            let s = if held { &a::FADER_ON } else { &a::FADER };
            let y = r.y + 51.0 - 2.0 * gains[i] as f32;
            p.list.sprite(s, r.x + 2.0, y - 2.0, if on || held { Rgba::WHITE } else { Rgba::hex(0xA8A4A0) }, 0.0);
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            let ink = match (held, on) {
                (true, _) => RED,
                (_, true) => INK,
                _ => Rgba::hex(0x8A7C6C),
            };
            label(p, Font::Small, Rect::new(r.x, r.y + 114.0, r.w - 1.0, 16.0), Align::Middle, ink, names[i]);
        }
        p.list.clip(None);
    }
    /// The meter of the shop's amplifier on its shelf: bands and waves glow behind a dark pane, the levels in a second one below.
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
        const UNLIT: Rgba = Rgba::hex(0x33251B);
        const GLOW: Rgba = Rgba::hex(0xF7A53A);
        const HOT: Rgba = Rgba::hex(0xE8553A);
        const PANE: Rgba = Rgba::hex(0x1B1411);
        /// Cells of a band and how high one is; the upper ones are red
        const CELLS: (f32, f32, f32) = (18.0, 4.0, 14.0);
        p.list.blend(ft_draw::Blend::Solid);
        let r = Rect::new(at.x + 14.0, at.y + 4.0, at.w - 28.0, 182.0);
        // the wall, but not what the amplifier covers, whichever eye looks
        let (x, y) = ((r.x as u16 + 20, (r.x + r.w) as u16 - 4), (r.y as u16 + 6, (r.y + r.h) as u16 - 6));
        let s = a::ROOM;
        for [x0, y0, x1, y1] in [[0, 0, s.w, y.0], [0, y.0, x.0, y.1], [x.1, y.0, s.w, y.1], [0, y.1, s.w, s.h]] {
            let part = Sprite { x: s.x + x0, y: s.y + y0, w: x1 - x0, h: y1 - y0, ..s };
            p.list.sprite(&part, x0 as f32 - 8.0, y0 as f32, Rgba::WHITE, 8.0);
        }
        p.list.blend(ft_draw::Blend::Alpha);
        p.list.stretch(&a::SPOT, Rect::new(r.x - 14.0, r.y + r.h - 13.0, r.w + 40.0, 26.0), Rgba::WHITE, 0.0);
        front(p.list, r);
        for (x, y) in [(5.0, 5.0), (r.w - 12.0, 5.0), (5.0, r.h - 12.0), (r.w - 12.0, r.h - 12.0)] {
            p.list.sprite(&a::SCREW, r.x + x - 1.0, r.y + y - 1.0, Rgba::WHITE, 0.0);
        }
        let (x, w) = (r.x + 30.0, 288.0);
        let pane = Rect::new(x - 13.0, r.y + 14.0, w + 26.0, 121.0);
        let low = Rect::new(pane.x, pane.y + pane.h + 6.0, pane.w, 28.0);
        p.list.nine(&a::GLASS, pane, Rgba::WHITE, 0.0);
        p.list.nine(&a::GLASS, low, Rgba::WHITE, 0.0);
        // two lines for the waves
        for (j, wave) in [left, right].into_iter().enumerate() {
            let middle = pane.y + 14.0 + 20.0 * j as f32;
            bar(p.list, Rect::new(x, middle, w, 1.0), UNLIT);
            let step = w / wave.len().max(1) as f32;
            let mut before = middle;
            for (i, v) in wave.iter().enumerate() {
                let y = middle + libm::roundf((128.0 - *v as f32) * 0.07);
                let high = 1.0 + (before - y).abs();
                bar(p.list, Rect::new(x + step * i as f32, y.min(before), step, high), GLOW);
                before = y;
            }
        }
        let (n, high, red) = CELLS;
        let foot = pane.y + pane.h - 7.0;
        for i in 0..24 {
            let column =
                |from: f32, to: f32| Rect::new(x + 12.0 * i as f32 + 1.0, foot - to * high, 10.0, (to - from) * high);
            let lit = libm::roundf(bands[i] as f32 * n / 255.0);
            let top = libm::roundf(peaks[i] as f32 * n / 255.0);
            bar(p.list, column(lit, n), UNLIT);
            if lit > 0.0 {
                bar(p.list, column(0.0, lit.min(red)), GLOW);
            }
            if lit > red {
                bar(p.list, column(red, lit), HOT);
            }
            if top > lit {
                bar(p.list, column(top - 1.0, top), if top > red { HOT } else { GLOW });
            }
        }
        // one line between the cells of all bands
        for j in 0..n as usize {
            bar(p.list, Rect::new(x, foot - high * (j + 1) as f32, w, 1.0), PANE);
        }
        for (j, v) in levels.into_iter().enumerate() {
            let y = low.y + 6.0 + 11.0 * j as f32;
            let part = |from: f32, to: f32| Rect::new(x + 8.0 * from, y, 8.0 * (to - from), 5.0);
            let lit = libm::roundf(v as f32 * 36.0 / 255.0);
            bar(p.list, part(lit, 36.0), UNLIT);
            bar(p.list, part(0.0, lit.min(29.0)), GLOW);
            if lit > 29.0 {
                bar(p.list, part(29.0, lit), HOT);
            }
        }
        for i in 1..37 {
            bar(p.list, Rect::new(x + 8.0 * i as f32 - 1.0, low.y + 5.0, 1.0, 18.0), PANE);
        }
        for (j, s) in ["L", "R"].into_iter().enumerate() {
            for y in [pane.y + 9.0 + 20.0 * j as f32, low.y + 3.0 + 11.0 * j as f32] {
                label(p, Font::Small, Rect::new(x - 11.0, y, 9.0, 11.0), Align::Middle, DIM, s);
            }
        }
    }
    fn sound(&self, s: Touch) -> Option<u16> {
        Some(match s {
            Touch::Tab => snd::TAB,
            Touch::Row => snd::ROW,
            Touch::Open => snd::OPEN,
            Touch::Close => snd::CLOSE,
            Touch::Press => snd::PRESS,
            Touch::Release => snd::RELEASE,
            Touch::On => snd::ON,
            Touch::Off => snd::OFF,
            Touch::Push => snd::PUSH,
            Touch::Unpush => snd::UNPUSH,
            Touch::Key => snd::KEY,
            Touch::Star => snd::STAR,
            Touch::Flip => snd::FLIP,
            Touch::Stop => snd::STOP,
        })
    }
}

#[cfg(test)]
mod tests;
