// SPDX-License-Identifier: MIT
//! Folder Sky
//!
//! A pearl violet clamshell, seen open across the two screens.
//! Cut nickel wings flank the dished purple key in a turned bezel.
//! A second narrow display just above them shows the current call.
//! Index tabs mark new initials in the directory, a folded slip lifts out.
//! The call log has envelopes for queued songs and ticks for past calls.
//! Searching opens the matching contacts on the handset's main display.
//! In standby a closed phone waits. Without a cover the phone is open.
//! A cable car crosses the roofs, the moon tracks position in the song.
//! Five reception bars follow the sound and the hinge lens breathes.
//! The same windows and antennas measure the two channels and bands.
use crate::{
    art::{self, folder as a, folder_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Folder>::default() as _)
}

const GOLD: Rgba = Rgba::hex(0xFFDC87);
const INK: Rgba = Rgba::hex(0x24214F);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x504A77);
const FAINT: Rgba = Rgba::hex(0x746B95);
const RULE: Rgba = Rgba::hex(0xCCC7E8);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x5234AC);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// How far the pictures of `art/folder/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [1.0, 1.0, 1.0, 2.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(195.0, 32.0, 54.0, 19.0),
    mix: Rect::new(253.0, 32.0, 57.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 14.0, name: [33.0, 35.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xA998D7),
    shadow: a::SPOT,
    label: a::HOLDER,
    tag: a::HOLDER,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Folder {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The dial on the outside of the case rotates 13 degrees about the centre of its 128 px painting.
fn closed(l: &mut List, r: Rect, date: ft_base::Date) {
    l.stretch(&a::EMPTY, r, PALE, 0.);
    let scale = r.w / 128.;
    let (x, y) = (r.x + 65.88 * scale, r.y + 60.33 * scale);
    let min = date.min as f32 / 60.;
    let hour = ((date.hour % 12) as f32 + min) / 12.;
    let dot = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
    for (turn, len, w, c) in [(hour, 7., 1.15, GOLD), (min, 11., 0.8, PALE)] {
        let angle = (turn + 13. / 360.) * core::f32::consts::TAU;
        let (dx, dy) = (libm::sinf(angle) * scale, -libm::cosf(angle) * scale);
        let tip = |along: f32, side: f32| (x + along * dx - side * dy, y + along * dy + side * dx);
        let pos = [tip(-1., -w), tip(len, -w), tip(-1., w), tip(len, w)];
        l.quad(a::BLANK.tex, Blend::Alpha, pos, [dot; 4], [c; 4], [0.; 4]);
    }
}
/// A print chosen by the album, also used for the small copy in lists.
fn print_for(seed: u32) -> &'static ft_draw::Sprite {
    [&a::SLEEVE0, &a::SLEEVE1, &a::SLEEVE2, &a::SLEEVE3][(seed.wrapping_mul(0x9e37_79b1) >> 30) as usize]
}
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(n), _) => l.stretch(print_for(n), r, Rgba::WHITE, 0.0),
        _ => {}
    }
}
/// A key of the material: at rest or pressed. Returns the place for its letters.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = feel.down && !feel.off;
    lay(l, if down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, if feel.off { RULE } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32 - raised(r))
}
/// Letters on a low key stand a little higher: its lower edge is no place for the end of a g.
fn raised(key: Rect) -> f32 {
    (key.h <= 22.) as u32 as f32
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Folder {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK,
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_) | Kind::Genre(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => &a::DOT,
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, if f == Front::Plays { LIVE } else { c });
    }
}

impl Theme for Folder {
    fn name(&self) -> [&'static str; 2] {
        ["폴더 스카이", "Folder Sky"]
    }
    fn group(&self) -> u16 {
        art::FOLDER
    }
    fn places(&self) -> &Places {
        &PLACES
    }
    fn scene(&mut self) -> &mut dyn Scene {
        &mut self.scene
    }
    fn dress(&self) -> &Dress {
        &DRESS
    }

    fn ground(&mut self, p: &mut Pen, page: Page) {
        let g = match page {
            Page::Play => &a::G_PLAY,
            Page::Search | Page::Drawer => &a::G_KEYS,
            _ => &a::G_LIST,
        };
        p.list.blend(Blend::Solid);
        p.list.sprite(g, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let (s, c) = match (i == now, feel[i].down) {
                (true, _) => (&a::TAB_ON, PALE),
                (_, true) => (&a::TAB_DOWN, PALE),
                _ => (&a::TAB, INK),
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 2.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = at::TRACK;
            let f = p.font();
            return label(p, f, r, Align::Middle, NOTE, p.words.not_playing);
        };
        lay(p.list, &a::SLOT, RIM, line.inset(-1.0), Rgba::WHITE);
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        bar(p.list, Rect { y: line.y + 1., h: 5., ..t.full }, LIVE);
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { RULE } else { Rgba::WHITE });
        if let Some((r, s)) = t.flag {
            lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
            label(p, Font::Title, r, Align::Middle, PALE, &s);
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
                (2, false) => &a::RIGHT,
                (2, true) => &a::RIGHT_DOWN,
                (_, false) => &a::SIDE,
                (_, true) => &a::SIDE_DOWN,
            };
            put(p.list, button, x, y, Rgba::WHITE);
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(
                p.list,
                sign,
                x,
                y - 1. + 3. * f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if i == 1 {
                    PALE
                } else {
                    LIVE
                },
            );
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let selected = value.is_none() && feel.on && !feel.off;
        let r = if selected {
            lay(p.list, &a::DARK, RIM, at, PALE);
            at.moved(0., feel.down as u32 as f32)
        } else {
            cap(p.list, at, feel)
        }
        .inset(2.);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if selected { PALE } else { ink(feel) }, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let accent = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w || one.w > r.w {
                    let top = Rect { h: r.h * 0.5, ..r };
                    label(p, Font::Small, top, Align::Middle, INK, text);
                    label(p, Font::Small, top.moved(0., top.h), Align::Middle, accent, v);
                } else {
                    label(p, f, one, Align::Left, INK, text);
                    label(p, g, two, Align::Left, accent, v);
                }
            }
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        // in the queue a button stands at `mix`, on other pages without buttons the strip of letters may go up to here
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        let (r, small) = build::head(p.letters, Rect::new(16.0, 32.0, end - 16.0, 19.0), text, note, Font::Body);
        name(p, Font::Bold, r, Align::Left, INK, text);
        if let Some(r) = small {
            label(p, Font::Body, r, Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            self.small(p, PLACES.all, p.words.all, None, all);
            self.small(p, PLACES.mix, p.words.mix, None, mix);
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let from = p.list.cmds.len();
        let queue = p.page == Page::Queue;
        let carried = queue && feel.down && feel.t > 0.0;
        let lift = feel.chosen || feel.down;
        let heads = p.m.model.heads(p.shelf);
        let i = heads.partition_point(|h| h.row < p.index);
        let head = heads.get(i).filter(|h| h.row == p.index && !queue);
        let paper = match (lift, head.is_some(), queue) {
            (true, true, _) => &a::LIFT,
            (true, _, _) => &a::MARK,
            (_, true, _) => &a::SLIP,
            (_, _, true) => &a::LOG,
            _ => &a::ENTRY,
        };
        if carried {
            bar(p.list, at.moved(1., 3.), INK.fade(0.35));
        }
        p.list.nine(paper, at, Rgba::WHITE, 0.);
        let mut shape = SHAPE;
        if !queue && !heads.is_empty() {
            shape.name = [44., 48.];
            shape.sign = 31.;
        } else if queue {
            shape.sign = 16.;
        }
        if queue && row.pushed && !row.playing && !row.past {
            // Centre of the Next stamp after the envelope. Let the normal plan fit name and note together.
            // Large letters need the place of the envelope for the artist.
            let from = if p.large { 4. } else { 24. };
            shape.sign = from + (p.letters.width(Font::Body, p.words.next) as f32 + 8.) * 0.5;
        }
        let x = build::row(p, at, row, push, &shape);
        let faint = (row.broken || row.past) && !lift;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        let (sx, y) = x.sign;
        if !queue {
            self.sign(p, x.front, x.sign, note);
            if let Some(at) = x.inside {
                self.sign(p, Front::Kind(row.kind), at, note);
            }
        } else if x.front == Front::Next {
            if !p.large {
                put(p.list, &a::MAIL, at.x + 12., y, LIVE);
            }
        } else if !row.playing && !row.past {
            put(p.list, &a::MAIL, sx, y, note);
        } else {
            self.sign(p, x.front, x.sign, note);
        }
        // Pictures first, then letters: the row takes fewer orders
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, LIVE);
        }
        if let Some(head) = head {
            let col = if lift { PALE } else { NOTE };
            label(p, Font::Body, Rect { w: 20., ..at }, Align::Middle, col, head.letter);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, if faint { FAINT } else { NOTE }, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some(r) = x.next {
            bar(p.list, r, LIVE);
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, NOTE);
        }
        if let Some(t) = push {
            let text = if t.feel.on { p.words.pushed } else { p.words.push };
            // 다음에 lies on the row; 넣음 has gone into it
            let r = if t.feel.on {
                lay(p.list, &a::SLOT, RIM, t.at, Rgba::WHITE);
                t.at
            } else {
                cap(p.list, t.at, t.feel)
            };
            let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], r.w - 6.0, text);
            label(p, f, r, Align::Middle, if t.feel.on { LIVE } else { INK }, text);
        }
        if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        bar(p.list, r, if feel.down { INK } else { LIVE });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), GOLD);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { INK } else { PALE }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        closed(p.list, Rect::new(115., 59., 90., 90.), p.m.model.status().date);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let x = at.x + at.w / 2.;
        let y = libm::roundf(at.y + at.h / 2.);
        p.list.stretch(&a::BOOK, Rect::new(x - 40., y - 47., 80., 56.), PALE, 0.);
        label(p, Font::Bold, Rect { y: y + 12., h: 16., ..at }, Align::Middle, INK, text);
        label(p, Font::Small, Rect { y: y + 30., h: 12., ..at }, Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if matches!(p.page, Page::Search | Page::Drawer) {
            lay(p.list, &a::PLATE, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, FAINT);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y + feel.down as u32 as f32, PALE);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, m.font, m.title, Align::Left, INK, now.title);
        label(p, Font::Body, m.time, Align::Left, NOTE, &m.at);
        bar(p.list, m.line, FAINT);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down {
            bar(p.list, at, RULE);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::PLAYS, at.x + 10.0, at.y + at.h / 2.0, LIVE);
        }
        let f = if p.large { Font::Title } else { Font::Body };
        let r = Rect::new(at.x + 20.0, at.y, at.w - 28.0, at.h);
        name(p, f, r, Align::Left, if feel.on { INK } else { NOTE }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let (face, r, f) = build::key(p, at, text, kind, feel);
        let picture = match (kind, feel.down) {
            (_, true) => &a::KEY_DOWN,
            (KeyKind::Go, _) => &a::DARK,
            _ => &a::KEY,
        };
        lay(p.list, picture, RIM, face, if feel.off { RULE } else { Rgba::WHITE });
        let c = if kind == KeyKind::Go && !feel.down { PALE } else { ink(feel) };
        let (x, y) = r.middle();
        match (kind, text) {
            (KeyKind::Back, _) => put(p.list, &a::BACK, x, y, c),
            (KeyKind::Mode, "⇧") => {
                put(p.list, &a::SHIFT, x, y, if feel.on || feel.chosen { LIVE } else { c });
                if feel.chosen {
                    bar(p.list, Rect::new(libm::floorf(x - 4.5), y + 7.0, 9.0, 2.0), LIVE);
                }
            }
            _ => label(p, f, r, Align::Middle, c, text),
        }
        join(p.list, from);
    }
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool) {
        lay(p.list, &a::SLOT, RIM, at::TYPED, Rgba::WHITE);
        let pad = if p.naming {
            10.
        } else {
            put(p.list, &a::FIND, at::TYPED.x + 14., at::TYPED.y + 12., NOTE);
            27.
        };
        let r = Rect::new(at::TYPED.x + pad, at::TYPED.y, at::TYPED.w - pad - 12., at::TYPED.h);
        let t = build::typed(p.letters, Font::Title, r, text, open);
        label(p, Font::Title, Rect { w: r.w + 2.0, ..r }, Align::Left, INK, t.text);
        if let Some(r) = t.open {
            bar(p.list, r, LIVE);
        }
        if blink {
            bar(p.list, Rect::new(t.caret(1.0, 1.0), r.y + 5.0, 1.0, 14.0), LIVE);
        }
    }
    fn answers(
        &mut self,
        p: &mut Pen,
        rows: &[(Row, Option<Range<usize>>)],
        first: u32,
        _total: u32,
        chosen: Option<u32>,
    ) {
        build::behind(p.list, &a::WALL, 0.);
        let all = Rect::new(22., 35., 356., 144.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::BOOK, 98., 91., PALE);
                label(p, Font::Title, Rect::new(164., 69., 201., 24.), Align::Left, PALE, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(164., 95., 201., 20.), Align::Left, GOLD, text);
            }
            [(row, hit)] => {
                let pic = Rect::new(30., 43., 128., 128.);
                p.list.nine(&a::MARK, all, PALE, 0.);
                bar(p.list, pic.inset(-2.), PALE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(172., 44., 193., 124.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
                } else {
                    let details = build::about(p, row);
                    let r = Rect::new(172., if details.len() > 3 { 44. } else { 52. }, 193., 20.);
                    let end = build::only(p, r, 0., row.name, hit, [INK, LIVE]);
                    for (i, s) in details.iter().enumerate() {
                        label(p, Font::Body, r.moved(0.0, end + 5. + 17.0 * i as f32), Align::Left, NOTE, s);
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 24.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let w = (p.letters.width(Font::Body, &found) as f32 + 24.).min(354.);
        let r = Rect::new(libm::floorf(200. - w * 0.5), 182., w, 20.);
        bar(p.list, r, INK);
        label(p, Font::Body, r, Align::Middle, PALE, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            p.list.nine(if feel.down { &a::LOG } else { &a::MARK }, r, PALE, 0.);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = p.font();
        name(p, f, Rect::new(at.x + 26.0, at.y, at.w - 34.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, RULE);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        name(p, f, r, Align::Left, INK, text);
        for v in all {
            // the present value lies in a dark slot, the others are keys
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at.moved(0., -raised(v.at))
            } else {
                cap(p.list, v.at, v.feel)
            };
            let font = fit(p.letters, &[f, Font::Body, Font::Small], r.w - 6., v.text);
            label(p, font, r, Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let from = p.list.cmds.len();
        let f = p.font();
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
        join(p.list, from);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let (r, clip) = build::note(p, text, 23.0, t);
        p.list.clip(Some(clip));
        p.list.nine(&a::MARK, r, PALE, 0.);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, INK, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        if core::mem::take(&mut self.scene.standby) {
            label(p, Font::Title, Rect::new(138., 87., 227., 40.), Align::Middle, PALE, p.words.not_playing);
        }
        if p.page == Page::Drawer {
            bar(p.list, Rect::new(0., 0., 400., 24.), Rgba::hex(0xE6E2FC));
        }
        let mut c = build::status(p, s, Font::Body, 390., &SIGNS);
        let compact = c.moon.is_some_and(|x| x < 297.);
        if compact {
            c = build::status(p, s, Font::Small, 392., &Signs { gap: 3., ..SIGNS });
        }
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, INK, &c.clock);
        if let Some(text) = &c.reading {
            let w = if matches!(p.page, Page::Shelf | Page::Drawer) { 146. } else { 76. };
            let f = fit(p.letters, &[Font::Body, Font::Small], w, text);
            if let Some((done, total)) = s.scan.filter(|_| p.letters.width(f, text) as f32 > w) {
                let count = build::short(format_args!("{done}/{total}"));
                label(p, Font::Small, line(47., w), Align::Left, NOTE, &count);
            } else {
                label(p, f, line(47., w), Align::Left, NOTE, text);
            }
        }
        let mut sign = |s, x: Option<f32>| {
            if let Some(x) = x {
                p.list.sprite(s, x, 8.0, INK, 0.0);
            }
        };
        sign(&a::BATTERY, Some(c.battery));
        sign(&a::BOLT, c.bolt);
        sign(&a::PHONES, c.phones);
        sign(&a::MOON, c.moon);
        for i in 0..c.cells {
            bar(p.list, Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0), if c.low { LIVE } else { INK });
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, if compact { Font::Small } else { Font::Body }, line(c.minutes.0, w), Align::Left, INK, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(19., 135., 362., 70.);
        p.list.nine(&a::ENTRY, r, PALE, 0.);
        let band = build::band(p, Rect::new(r.x + 3., r.y + 19., r.w - 6., 32.), r.w - 24., lines[1]);
        bar(p.list, band, Rgba::hex(0xE4DEFF));
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, LIVE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        let c = LIVE.fade(0.4 + 0.6 * t);
        if two.is_empty() {
            return label(p, f, row(24.0, 22.0), Align::Middle, c, one);
        }
        label(p, f, row(20.0, 15.0), Align::Middle, c, one);
        label(p, f, row(35.0, 15.0), Align::Middle, c, &two);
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
        for (i, r) in at.iter().enumerate() {
            let x = r.x + r.w / 2.0;
            let high = build::slider(*r, gains[i]);
            for j in 0..=16 {
                let y = r.y + 106. - 6. * j as f32;
                let w = if j == 8 { 22. } else { 8. + 0.5 * j as f32 };
                let c = if on && y > high { LIVE } else { RULE };
                bar(p.list, Rect::new(x - w * 0.5, y - 2., w, 4.), c);
            }
            let held = feel[i].chosen || feel[i].down;
            put(
                p.list,
                &a::FADER,
                x + 0.5,
                high,
                if held {
                    GOLD
                } else if on {
                    PALE
                } else {
                    RULE
                },
            );
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            let c = if held {
                LIVE
            } else if on {
                INK
            } else {
                FAINT
            };
            label(p, Font::Small, Rect::new(r.x, r.y + 116.0, r.w, 14.0), Align::Middle, c, names[i]);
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
        build::behind(p.list, &a::WALL, 0.);
        // Fade into the near roofs below the cables. Leave clean sky behind the held peaks.
        let horizon = Rgba::hex(0x514384);
        p.list.shade(Rect::new(15., 31., 370., 121.), Rgba::hex(0x1B194C), horizon, 0.);
        p.list.shade(Rect::new(15., 152., 370., 16.), horizon, Rgba::hex(0x8C6DAB), 0.);
        p.list.shade(Rect::new(15., 168., 370., 18.), Rgba::hex(0x8C6DAB), horizon.fade(0.), 0.);
        // Each trace starts at a little aerial. The two sets of bars are the channel levels.
        for (j, wave) in [left, right].into_iter().enumerate() {
            let y = at.y + 22. + j as f32 * 30.;
            reception(p.list, 21., y - 9., levels[j] as f32 / 255.);
            let c = if j == 0 { GOLD } else { Rgba::hex(0xAECFFF) };
            let dot = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
            let sample = |v: u8| y + (128. - v as f32) * 0.086;
            let dx = 316. / wave.len().saturating_sub(1).max(1) as f32;
            for (i, pair) in wave.windows(2).enumerate() {
                let x = 61. + i as f32 * dx;
                let (a, b) = (sample(pair[0]), sample(pair[1]));
                let d = 0.9 + (a - b).abs() * 0.15;
                let pos = [(x, a - d), (x + dx, b - d), (x, a + d), (x + dx, b + d)];
                p.list.quad(a::BLANK.tex, Blend::Alpha, pos, [dot; 4], [c; 4], [0.; 4]);
            }
        }
        // Somebody goes to bed or comes home: every second a few windows change.
        let second = if p.m.still() { 0 } else { p.m.time as usize % 4096 };
        // Twenty-four tower blocks. Highest lit windows are the held peaks.
        for i in 0..24 {
            let x = 32. + 14. * i as f32;
            let h = build::lit(bands[i], 15);
            let peak = build::lit(peaks[i], 15);
            let y = 203. - 6. * h as f32;
            bar(p.list, Rect::new(x, y - 4., 13., 207. - y), INK);
            bar(p.list, Rect::new(x + 3., y - 7., 5., 3.), INK);
            for k in 0..h {
                for (side, dx) in [2., 7.].into_iter().enumerate() {
                    // each window has its own hour, and is dark for two seconds of nine
                    let dark = (second + 5 * i + 7 * k + 4 * side) % 9 < 2;
                    bar(
                        p.list,
                        Rect::new(x + dx, 198. - 6. * k as f32, 3., 3.),
                        match (i + k) % 3 {
                            _ if dark => Rgba::hex(0x5D4F86),
                            0 => PALE,
                            _ => GOLD,
                        },
                    );
                }
            }
            if peak > 0 {
                bar(p.list, Rect::new(x + 3., 193. - 6. * peak as f32, 5., 2.), GOLD);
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
impl Folder {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        p.list.nine(if chosen { &a::MARK } else { &a::ENTRY }, at, PALE, 0.);
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 6.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), NOTE);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, NOTE, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: at.h.min(30.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 25.0) } else { line };
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r.moved(0., 1.), LIVE);
        }
        name(p, Font::Title, line, Align::Left, INK, row.name);
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

/// The two sides of the ropeway run in opposite directions.
#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    route: f32,
    standby: bool,
    singing: bool,
}

fn reception(l: &mut List, x: f32, y: f32, v: f32) {
    l.sprite(&a::AERIAL, x, y, GOLD, 0.);
    for i in 0..5 {
        let k = i as f32;
        let h = 4. + 3. * k;
        let c = Rgba::hex(0x8178AD).mix(GOLD, (v * 5. - k).clamp(0., 1.));
        bar(l, Rect::new(x + 11. + 5. * k, y + 17. - h, 3., h), c);
    }
}

const CABINS: [&ft_draw::Sprite; 6] = [&a::CAR0, &a::CAR1, &a::CAR2, &a::CAR3, &a::CAR4, &a::CAR5];

fn cable_y(x: f32, front: bool) -> f32 {
    let k = (x - 200.) / 185.;
    (if front { 161. } else { 147. }) - 11. * k * k
}

fn cabin_x(route: f32, front: bool, car: usize) -> f32 {
    let step = if front { 0.38 + route * 6. } else { 0.23 - route * 6. };
    let place = car as f32 + 6. + step;
    (place - 6. * libm::floorf(place / 6.)) * (if front { 248. } else { 208. }) - 48.
}

#[test]
fn cabins_cross_without_reversing_or_wrapping_on_screen() {
    for front in [false, true] {
        for car in 0..CABINS.len() {
            let mut prev = cabin_x(0., front, car);
            let mut crossings = 0;
            for frame in 1..=2880 {
                let x = cabin_x(frame as f32 / 2880., front, car);
                let delta = if front { x - prev } else { prev - x };
                if delta < 0. {
                    assert!(x.min(prev) + 27. < 15. && x.max(prev) - 27. > 385.);
                } else {
                    assert!(delta > 0. && delta <= 0.52);
                    if (x - 200.) * (prev - 200.) <= 0. && prev != 200. {
                        crossings += 1;
                    }
                }
                if (-12.0..=412.0).contains(&x) {
                    assert!((130.0..=161.0).contains(&cable_y(x, front)));
                }
                prev = x;
            }
            assert_eq!(crossings, 1);
        }
    }
}

fn ropeway(l: &mut List, route: f32) {
    // Both ends of either loop are off the glass. Never draw over the bezel.
    l.clip(Some(Rect::new(15., 31., 370., 176.)));
    for front in [false, true] {
        let w = if front { 53. } else { 34. };
        for car in 0..CABINS.len() {
            let x = cabin_x(route, front, car);
            if x + w * 0.5 < 15. || x - w * 0.5 > 385. {
                continue;
            }
            let y = cable_y(x, front);
            let sprite = CABINS[if front { car } else { (car + 3) % CABINS.len() }];
            let tint = if front { Rgba::WHITE } else { Rgba::hex(0xb7badc) };
            l.stretch(sprite, Rect::new(x - w * 0.5, y - w / 12., w, w * 0.8125), tint, 0.);
        }
    }
    l.clip(None);
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::FOLDER
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        if self.stage.motor > 0. && m.run() > 0. {
            let dt = m.run() * ease(self.stage.motor);
            self.route += dt / 48.;
            if self.route >= 1. {
                self.route -= 1.;
            }
            self.phase += dt / 18.;
            if self.phase >= 1. {
                self.phase -= 1.;
            }
            true
        } else {
            went.moves
        }
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        let s = &mut self.stage;
        s.title.hidden();
        self.standby = now.state == Playing::Nothing;
        let u = if m.still() { 0.5 } else { build::over(&now, None) };
        let clock = self.phase * core::f32::consts::TAU;
        let drift = libm::sinf(clock);
        let pulse = 0.5 - 0.5 * libm::cosf(clock * 6.);
        l.sprite(&a::LUNA, 262. + 82. * u, 31. + 12. * (u - 0.5) * (u - 0.5), Rgba::WHITE, 0.);
        l.sprite(&a::WISP, 260. + 31. * drift, 53., Rgba::WHITE.fade(0.36), 0.);
        for (i, (x, y)) in [(167., 36.), (240., 33.), (317., 40.), (365., 62.)].into_iter().enumerate() {
            l.sprite(&a::SPARK, x, y, PALE.fade(if i % 2 == 0 { pulse } else { 1. - pulse }), 0.);
        }
        let loud = s.loud[0].max(s.loud[1]);
        l.sprite(&a::RING, 147., 222., PALE.fade((0.18 + pulse * 0.65 + loud * 0.17) * s.motor), 0.);
        ropeway(l, self.route);
        if self.standby {
            closed(l, Rect::new(23., 36., 128., 128.), m.model.status().date);
            return;
        }
        let pic = if self.singing { Rect::new(54., 35., 96., 96.) } else { Rect::new(30., 45., 128., 128.) };
        bar(l, pic.inset(-4.).moved(2., 3.), INK.fade(0.6));
        bar(l, pic.inset(-3.), Rgba::hex(0xece5dc));
        bar(l, pic.inset(-1.), Rgba::hex(0x736780));
        for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((t, uv))) => {
                    let p = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(t, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [0.0; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.0),
                (Face::Own(seed), _) => l.stretch(print_for(seed), pic, PALE.fade(c), 0.0),
                _ => {}
            }
        }
        let r = Rect::new(174., 74., 199., 17.);
        if t.large {
            let white = Rgba::hex(0xF5F2FF);
            let r = Rect::new(174., 71., 199., 64.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [PALE, white, white], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) =
                build::set_title(l, t, Font::Title, r, 17., Align::Left, PALE, now.title, s.title.since);
            s.title.drawn(wait);
            let mut y = r.y + 17. * lines as f32 + 4.;
            for text in [now.artist, now.album_name].into_iter().filter(|v| !v.is_empty()) {
                t.draw_in(l, Font::Body, Rect { y, h: 13., ..r }, Align::Left, Rgba::hex(0xF5F2FF), text);
                y += 15.;
            }
        }
        reception(l, 171., 46., loud);
        let time = words::time(now.ms);
        let w = t.width(Font::Body, &time) as f32 + 2.;
        t.label(l, Font::Body, Rect::new(210., 46., w, 19.), Align::Left, GOLD, &time);
        if self.singing {
            return;
        }
        if !now.format.is_empty() {
            bar(l, Rect::new(27., 175., 134., 21.), INK);
        }
        t.label(l, Font::Small, Rect::new(29., 178., 130., 17.), Align::Middle, PALE, now.format);
    }
}
