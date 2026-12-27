// SPDX-License-Identifier: MIT
//! Tape Deck
//!
//! A portable deck in cream ABS. An orange play key between two sprung paddles.
//! Three screen-printed stripes run under the controls and round the rack.
//! The open well exposes the back plate, tape packs, heads and smoked front.
//! The wound area and the turns of both reels follow the same length of tape.
//! A geared counter and twin level ladders occupy the apron below the well.
//! The song goes on the label, the cover in a clear case at the right.
//! Lists are folded J-cards with pencil marks. Queue entries splice into a tape.
//! Search opens a case with its pencil or spreads a stack of self-adhesive labels.
//! The same twin ladders sit under the signal windows of the sound page.
//! A spring, a catch and a rubber stop give each control its sound.
use crate::{
    art::{self, tape as a, tape_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Tape>::default() as _)
}

const INK: Rgba = Rgba::hex(0x1E3138);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x574234);
const FAINT: Rgba = Rgba::hex(0x807463);
const RULE: Rgba = Rgba::hex(0xDACBB0);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xB5371A);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFF8E7);

/// How far the pictures of `art/tape/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 17.0, name: [31.0, 34.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xE6DDC9),
    shadow: a::SPOT,
    label: a::HOLDER,
    tag: a::HOLDER,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Tape {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
fn stripes(l: &mut List, r: Rect, t: f32) {
    for (i, c) in [0xDF4820, 0xEFAA34, 0x216365].into_iter().enumerate() {
        bar(l, Rect { y: r.y + r.h * i as f32 / 3., h: r.h / 3., ..r }, Rgba::hex(c).fade(t));
    }
}
const MINT: Rgba = Rgba::hex(0x75E4B5);
const GOLD: Rgba = Rgba::hex(0xFFCA50);
fn lamp(i: usize) -> Rgba {
    match i {
        0..=8 => MINT,
        9..=11 => GOLD,
        _ => Rgba::hex(0xFF5525),
    }
}

// Join opposite corners of a small square at successive samples. A vertical
// strip alone leaves holes when the voltage changes by many pixels at once.
fn trace(l: &mut List, x: f32, points: &[u8], ink: Rgba) {
    let y = |v: u8| 52.5 + (128. - v as f32) * (14. / 128.);
    let step = 160. / points.len().saturating_sub(1).max(1) as f32;
    for (k, pair) in points.windows(2).enumerate() {
        let u = x + k as f32 * step;
        let (a, b) = (y(pair[0]), y(pair[1]));
        let path = stroke(u, step, a, b);
        l.quad(a::BLANK.tex, Blend::Alpha, path, uv(a::BLANK), [ink; 4], [0.; 4]);
        if let Some(&next) = points.get(k + 2) {
            if (a - b) * (y(next) - b) > 0. {
                bar(l, Rect::new(u + step - 0.85, b - 0.85, 1.7, 1.7), ink);
            }
        }
    }
}

fn stroke(x: f32, step: f32, a: f32, b: f32) -> [(f32, f32); 4] {
    let dx = if b > a { 0.82 } else { -0.82 };
    [(x + dx, a - 0.85), (x + step + dx, b - 0.85), (x - dx, a + 0.85), (x + step - dx, b + 0.85)]
}

/// The cover of an album, or the deck's printed insert.
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(_), _) => l.stretch(&a::SLEEVE, r, Rgba::WHITE, 0.0),
        _ => {}
    }
}
/// A key of the material: at rest or pressed. Returns the place for its letters.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = (feel.down || feel.on) && !feel.off;
    lay(l, if down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, if feel.off { RULE } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

fn heading(end: Option<f32>, keys: bool) -> Rect {
    let right = end.unwrap_or(if keys { PLACES.all.x - 6. } else { 306. });
    Rect::new(16., 32., (right - 16.).max(0.), 19.)
}

// A label slides underneath the fold of the insert as its right edge
// uncovers the remove button. Keep the clip on both sides.
fn swipe(at: Rect, field: Rect, clip: Option<Rect>) -> Option<Rect> {
    if at.x >= field.x {
        return None;
    }
    let paper = Rect { x: field.x + 5., w: field.w - 5., ..field };
    Some(kit::both(clip.unwrap_or(field), paper))
}

impl Tape {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK,
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => &a::DOT,
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, if f == Front::Plays { LIVE } else { c });
    }
}

impl Theme for Tape {
    fn name(&self) -> [&'static str; 2] {
        ["테이프 덱", "Tape Deck"]
    }
    fn group(&self) -> u16 {
        art::TAPE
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
        // Keep the centre last in this single order. Full sheets can then omit
        // the covered part without walking the list of controls beneath them.
        for (x, y, w, h) in
            [(0, 0, 320, 42), (0, 185, 320, 55), (0, 42, 22, 143), (298, 42, 22, 143), (22, 42, 276, 143)]
        {
            let piece = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
            p.list.sprite(&piece, x as f32, y as f32, Rgba::WHITE, 0.);
        }
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let face = match (i == now, feel[i].down) {
                (true, _) => &a::TAB_ON,
                (_, true) => &a::TAB_DOWN,
                _ => &a::TAB,
            };
            p.list.sprite(face, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { PALE } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 36.0, line.w, 34.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        lay(p.list, &a::SLOT, RIM, line.inset(-1.0), Rgba::WHITE);
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        bar(p.list, Rect { y: line.y + 1., h: 5., ..t.full }, LIVE);
        for i in 0..=24 {
            let x = line.x + libm::roundf(line.w * i as f32 / 24.);
            bar(p.list, Rect::new(x, 69., 1., if i % 6 == 0 { 4. } else { 2. }), FAINT);
        }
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
                (_, false) => &a::SIDE,
                (_, true) => &a::SIDE_DOWN,
            };
            put(
                p.list,
                button,
                x,
                y + if f.down { 2. } else { 0. },
                if f.down { Rgba::hex(0xDECCBC) } else { Rgba::WHITE },
            );
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(
                p.list,
                sign,
                x,
                y + 3. * f.down as u32 as f32 - if i == 1 { 0. } else { 4. },
                if f.off {
                    FAINT
                } else if i == 1 {
                    PALE
                } else {
                    INK
                },
            );
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        if build::latched(at, value, feel) && !feel.down {
            build::reversed(p, at, text, &a::DARK, RIM, PALE);
            return join(p.list, from);
        }
        let r = cap(p.list, at, feel).inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, ink(feel), text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                label(p, f, one, Align::Left, INK, text);
                label(p, g, two, Align::Left, if feel.on { LIVE } else { NOTE }, v);
            }
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        let room = heading(p.end, buttons.is_some() || p.page == Page::Queue);
        let (r, small) = build::head(p.letters, room, text, note, Font::Body);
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
        let slide = swipe(at, PLACES.rows[p.large as usize], p.clip);
        if slide.is_some() {
            p.list.clip(slide);
        }
        // carried in the queue: it lies over the others
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let r = Rect { h: at.h - 1.0, ..at };
        bar(p.list, Rect::new(at.x + 9.0, at.y + at.h - 1.0, at.w - 12.0, 1.0), RULE);
        if carried {
            lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(ease(feel.t)));
        } else if feel.down {
            bar(p.list, r, RULE);
        }
        let plan = if p.page == Page::Queue { RowShape { sign: 23., name: [36., 40.], ..SHAPE } } else { SHAPE };
        let mut x = build::row(p, at, row, push, &plan);
        if let Some(tag) = x.next {
            let delta = (at.x + 12. - tag.x).max(0.);
            x.name.x += delta;
            x.name.w = (x.name.w - delta).max(0.);
            if let Some(ref mut note) = x.note {
                note.x += delta;
                note.w = (note.w - delta).max(0.);
            }
        }
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if feel.chosen && !carried {
            let y = at.y + at.h - 4.;
            let c = LIVE.fade(ease(feel.t));
            let w = x.name.w.min(p.letters.width(x.font, x.text) as f32 + 6.);
            bar(p.list, Rect::new(x.name.x - 2., y, w, 1.), c);
            bar(p.list, Rect::new(x.name.x, y + 1., w * 0.68, 1.), c.fade(0.45));
        }
        if p.page == Page::Queue {
            let tape = Rect::new(at.x + 4., at.y, 6., at.h);
            bar(p.list, tape, if row.past { FAINT } else { Rgba::hex(0x49271A) });
            bar(p.list, Rect::new(tape.x - 1., at.y, 8., 3.), if row.playing { LIVE } else { RULE });
        }
        self.sign(p, x.front, x.sign, if feel.chosen { LIVE } else { note });
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, if faint { FAINT } else { NOTE }, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, LIVE);
        }
        if let Some(r) = x.next {
            let tag = Rect { x: r.x.max(at.x + 12.), ..r };
            bar(p.list, tag, INK);
            label(p, Font::Body, tag, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, if carried { LIVE } else { FAINT });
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
        if slide.is_some() {
            p.list.clip(p.clip);
        } else if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        bar(p.list, r, if feel.down { LIVE } else { INK });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), PALE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { LIVE } else { PALE }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let (x, y) = at.middle();
        if at.h >= 96. {
            p.list.stretch(&a::EMPTY, Rect::new(x - 50., y - 44., 100., 55.), Rgba::WHITE, 0.);
        }
        let top = if at.h >= 96. { y + 13. } else { y - 15. };
        label(p, Font::Body, Rect { y: top, h: 16., ..at }, Align::Middle, INK, text);
        label(p, Font::Small, Rect { y: top + 17., h: 12., ..at }, Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        // the wood of the drawer lies below, not the ground of the theme
        if p.page == Page::Drawer {
            lay(p.list, &a::PLATE, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, PALE);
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
        if p.index == 0 {
            bar(p.list, Rect::new(at.x + 8., at.y + at.h - 1., at.w - 14., 1.), RULE);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::PLAYS, at.x + 10.0, at.y + at.h / 2.0, LIVE);
        }
        let f = if p.large { Font::Title } else { Font::Body };
        let r = Rect::new(at.x + 20.0, at.y, at.w - 28.0, at.h);
        name(p, f, r, Align::Left, if feel.on { LIVE } else { NOTE }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let (face, r, f) = build::key(p, at, text, kind, feel);
        let picture = match (kind, feel.down) {
            (_, true) => &a::KEY_DOWN,
            (KeyKind::Go, _) => &a::RETURN,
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
        let r = Rect::new(at::TYPED.x + 10.0, at::TYPED.y, at::TYPED.w - 24.0, at::TYPED.h);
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
        if rows.len() <= 1 {
            build::behind(p.list, &a::INDEX, 0.);
            let info = Rect::new(194., 51., 179., 18.);
            if let Some((row, _)) = rows.first() {
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), Rect::new(20., 42., 148., 148.));
                build::alone(p, Rect { h: 116., ..info }, 0.5, 18., &rows[0], [INK, LIVE, NOTE]);
            } else {
                let status = p.m.model.status();
                let typed = p.m.model.typed();
                let lines = build::even(p.letters, Font::Title, typed, info.w, 3);
                let mut line = info.moved(0., 42. - 9. * lines.len() as f32);
                for part in lines {
                    name(p, Font::Title, line, Align::Middle, INK, &ft_text::turn::line(typed, part));
                    line.y += 18.;
                }
                bar(p.list, Rect::new(info.x, line.y + 4., info.w, 1.), RULE);
                let text = if status.searching || status.scan.is_some() { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, line.moved(0., 12.), Align::Middle, NOTE, text);
            }
        } else {
            build::behind(p.list, &a::ROOM, 0.);
            let all = Rect::new(18., 28., 364., 180.);
            let high = libm::floorf(all.h / rows.len() as f32);
            for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), high)).enumerate() {
                self.answer(p, at, row, hit, chosen == Some(first + i as u32));
            }
        }
        let found = p.words.answers(p.m.model.found());
        label(p, Font::Body, Rect::new(20., 216., 360., 18.), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        if t >= 1. && r.x <= 17. && r.y <= 37. && r.x + r.w >= 303. && r.y + r.h >= 190. {
            if let Some(Cmd::Tris { tex, blend: Blend::Solid, first: 0, count }) = p.list.cmds.first_mut() {
                if *tex == a::G_PLAY.tex && *count == 30 {
                    *count = 24;
                }
            }
        }
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t * 4.0));
        if r.h > 7. {
            stripes(p.list, Rect { y: r.y - 3., h: 4.5, ..r }, t);
        }
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        // Include the picture and its backing in the batch with the neighbouring prints.
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.down || feel.chosen {
            let r = picture.inset(-3.);
            let c = if feel.on { LIVE } else { INK };
            for edge in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                bar(p.list, edge, c);
            }
        }
        label(p, Font::Body, at, Align::Middle, ink(feel), text);
        join(p.list, from);
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, Rgba::WHITE);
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
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            label(p, f, r, Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let (from, f) = (p.list.cmds.len(), p.font());
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
        join(p.list, from);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let (r, clip) = build::note(p, text, 23.0, t);
        p.list.clip(Some(clip));
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        stripes(p.list, Rect::new(r.x + 2., r.y + 6., 7., 10.), t);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, INK, &c.clock);
        if let Some(s) = &c.reading {
            label(p, Font::Body, line(56.0, 150.0), Align::Left, NOTE, s);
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
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, INK, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 160.0, 380.0, 70.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        stripes(p.list, Rect::new(10., 155., 380., 6.), 1.);
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let band = build::band(p, Rect::new(22., 179. + up, 356., 31.), r.w - 24., lines[1]);
        for y in [band.y, band.y + band.h] {
            bar(p.list, Rect { y, h: 1., ..band }, RULE);
        }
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
            for j in -4..=4 {
                let w = if j == 0 { 24. } else { 16. };
                bar(p.list, Rect::new(x - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0), FAINT);
            }
            let rail = Rect::new(x - 2., r.y + 6., 5., 104.);
            bar(p.list, rail, INK);
            let y = build::slider(*r, gains[i]);
            bar(p.list, Rect::new(x - 1., y, 3., r.y + 110. - y), if on { LIVE } else { FAINT });
            let held = feel[i].chosen || feel[i].down;
            put(p.list, &a::FADER, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { RULE });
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
        _at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        build::behind(p.list, &a::METERS, 0.);
        for (i, points) in [left, right].into_iter().enumerate() {
            let x = 12. + 192. * i as f32;
            let c = [MINT, GOLD][i];
            trace(p.list, x + 12., points, c);
        }
        for (i, level) in levels.into_iter().enumerate() {
            for j in 0..build::lit(level, 15) {
                p.list.sprite(&a::LEVEL, 35. + 192. * i as f32 + 10. * j as f32, 80., lamp(j), 0.);
            }
        }
        for i in 0..24 {
            let (lit, top) = (build::lit(bands[i], 11), build::lit(peaks[i], 11));
            for j in 0..lit.max(top) {
                let c = if j + 1 == top {
                    PALE
                } else if j < lit {
                    lamp(j * 15 / 11)
                } else {
                    continue;
                };
                p.list.sprite(&a::BAND, 34. + 14. * i as f32, 211. - 8. * j as f32, c, 0.);
            }
        }
        for (i, s) in ["L", "R"].into_iter().enumerate() {
            label(p, Font::Body, Rect::new(17. + 192. * i as f32, 76., 16., 22.), Align::Middle, PALE, s);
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
impl Tape {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let at = at.moved(if chosen { -7. } else { 0. }, 0.);
        let tint = if chosen { Rgba::hex(0xffe4af) } else { Rgba::WHITE };
        p.list.nine(&a::SLIP, at, tint, 0.);
        let at = Rect { x: at.x + 7., y: at.y - 1., w: at.w - 12., ..at };
        let mut x = at.x + 30.0;
        if at.h >= 60.0 {
            let side = at.h - 16.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            let pic = Rect::new(at.x + 7., at.y + 8., side, side);
            bar(p.list, pic.inset(-1.), NOTE);
            sleeve(p.list, face.into(), pic);
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), NOTE);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 18.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, NOTE, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: 24., ..at };
        let line = line.moved(0., at.h / 2. - if at.h >= 60. { 22. } else { 12. });
        if chosen {
            put(p.list, &a::TICK, at.x + at.w - 6., at.y + at.h / 2., LIVE);
        }
        name(p, Font::Title, line, Align::Left, INK, row.name);
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r, LIVE);
        }
        if at.h >= 60.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

// A side lasts one track. Wound area grows linearly, so the mean radius
// over a number of turns is the average of its two end radii. Keeping the
// whole turns in double precision avoids flutter in multi-hour recordings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spool {
    radius: f32,
    turns: f64,
}

const SPEED: f64 = 107.; // points of tape per second at the head
fn wind(ms: u32, len: u32) -> [Spool; 2] {
    const HUB: f64 = 19.;
    const FULL: f64 = 41.;
    let elapsed = if len == 0 { ms } else { ms.min(len) } as f64;
    let fraction = if len == 0 { 0. } else { elapsed / len as f64 };
    let travel = elapsed * (SPEED / (1000. * core::f64::consts::PI));
    [(FULL, 1. - fraction), (HUB, fraction)].map(|(start, fill)| {
        let radius = libm::sqrt(HUB * HUB + (FULL * FULL - HUB * HUB) * fill);
        Spool { radius: radius as f32, turns: travel / (start + radius) }
    })
}

#[derive(Default)]
struct Above {
    stage: Stage,
    place: (u32, u32),
}

fn uv(s: ft_draw::Sprite) -> [(f32, f32); 4] {
    let (x, y, w, h) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
    [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
}

fn spools(l: &mut List, reels: [Spool; 2], still: bool) {
    for (i, Spool { radius, turns }) in reels.into_iter().enumerate() {
        let x = [88., 192.][i];
        let turn = if still { 0. } else { (turns - turns as u32 as f64) as f32 };
        let (sin, cos) = libm::sincosf(-core::f32::consts::TAU * turn);
        // Common outer tangent between the winding and the little guide at the end.
        let dir = if i == 0 { -1. } else { 1. };
        let (dx, dy) = (dir * 33., 49.);
        let d2 = dx * dx + dy * dy;
        let dr = radius - 8.;
        let h = libm::sqrtf(d2 - dr * dr) * dir;
        let (nx, ny) = ((dx * dr + dy * h) / d2, (dy * dr - dx * h) / d2);
        let tangent = |a: f32, b: f32, r: f32| (x + a + nx * r, 122. + b + ny * r);
        let path =
            [tangent(0., 0., radius - 1.), tangent(0., 0., radius + 1.), tangent(dx, dy, 7.), tangent(dx, dy, 9.)];
        l.quad(
            a::BLANK.tex,
            Blend::Alpha,
            path,
            uv(a::BLANK),
            [Rgba::hex(0x401c13), Rgba::hex(0xe5a15f), Rgba::hex(0x401c13), Rgba::hex(0xe5a15f)],
            [4.; 4],
        );
        for (sprite, r, z) in [(a::WIND, radius * 42. / 41., 4.), (a::HUB, 20., 3.)] {
            let at = |a: f32, b: f32| (x + r * (a * cos - b * sin), 122. + r * (a * sin + b * cos));
            let q = [at(-1., -1.), at(1., -1.), at(-1., 1.), at(1., 1.)];
            l.quad(sprite.tex, Blend::Alpha, q, uv(sprite), [Rgba::WHITE; 4], [z; 4]);
        }
    }
}

// A cam on the take-up hub engages the ratchet in the last eighth turn.
fn counter(l: &mut List, turns: f64) {
    for (x, offset) in [56., 39., 22.].into_iter().zip(drum_rows(turns)) {
        let digit = ft_draw::Sprite { y: a::DRUM.y + offset, h: 18, ..a::DRUM };
        l.sprite(&digit, x, 212., PALE, 0.);
    }
}

fn drum_rows(turns: f64) -> [u16; 3] {
    let mut whole = turns as u32;
    let mut offset = ((turns - whole as f64 - 0.875) * 144.) as u16;
    core::array::from_fn(|_| {
        let n = (whole % 10) as u16;
        let row = 18 * n + offset;
        if n != 9 {
            offset = 0;
        }
        whole /= 10;
        row
    })
}

fn case(l: &mut List, s: &Stage) {
    l.sprite(&a::CASE, 255., 24., Rgba::WHITE, 0.);
    let pic = [(271., 48.), (384., 40.), (279., 155.), (392., 147.)];
    for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
        let Some(face) = face else { continue };
        let (tex, coords, colours) = match (face, face.whole()) {
            (_, Some((tex, uv))) => (tex, uv, [Rgba::WHITE; 4]),
            (Face::Colours([a, b]), _) => (a::BLANK.tex, uv(a::BLANK), [a, a, b, b]),
            _ => (a::SLEEVE.tex, uv(a::SLEEVE), [Rgba::WHITE; 4]),
        };
        l.quad(tex, Blend::Alpha, pic, coords, colours.map(|v| v.fade(c)), [0.; 4]);
    }
    let glint = [(285., 47.), (298., 46.), (276., 89.), (278., 114.)];
    l.quad(a::BLANK.tex, Blend::Alpha, glint, uv(a::BLANK), [PALE.fade(0.15); 4], [0.; 4]);
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::TAPE
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let now = m.model.now();
        let place = (now.ms, now.len_ms);
        let moved = core::mem::replace(&mut self.place, place) != place;
        went.moves || moved && (went.plays || now.state == Playing::Paused)
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let s = &mut self.stage;
        s.title.hidden();
        build::behind(l, &a::WALL, 6.);
        let idle = now.state == Playing::Nothing;
        if !idle {
            l.sprite(&a::APRON, 14., 205., Rgba::WHITE, 0.);
            // A dark slip sheet separates the packs from the drive underneath.
            l.stretch(&a::BLANK, Rect::new(38., 88., 204., 69.), Rgba::hex(0x2a4145), 5.);
            let reels = wind(now.ms, now.len_ms);
            spools(l, reels, m.still());
            let turns = reels[1].turns;
            counter(l, if m.still() { turns as u32 as f64 } else { turns });
            bar(l, Rect::new(55., 177., 170., 4.), Rgba::hex(0x31120b));
            bar(l, Rect::new(55., 178., 170., 1.), Rgba::hex(0xa95221));
            l.sprite(&a::SHELL, 14., 29., Rgba::WHITE, 1.);
        }
        l.sprite(&a::HEAD, 39., 156., Rgba::WHITE, 0.);
        for (j, v) in s.loud.into_iter().enumerate() {
            for i in 0..15 {
                let k = (v * 15. - i as f32).clamp(0., 1.);
                if k > 0. {
                    bar(l, Rect::new(274. + i as f32 * 7., 214. + j as f32 * 8., 5., 6.), lamp(i).fade(k));
                }
            }
        }
        if idle {
            stripes(l, Rect::new(16., 213., 242., 15.), 1.);
            let w = m.model.words();
            t.label(l, Font::Title, Rect::new(45., 46., 190., 29.), Align::Middle, PALE, w.not_playing);
            return;
        }
        case(l, s);
        let title = Rect::new(63., 40., 180., 34.);
        let single = t.width(Font::Title, now.title) <= 180;
        let r = Rect::new(63., if single { 49. } else { 41. }, 180., 16.);
        let (_, wait) = if t.large {
            let now = Now { artist: "", album_name: "", ..now };
            build::told(l, t, title, title.w, Align::Left, [INK; 3], &now, s.title.since)
        } else {
            let (_, wait) = build::set_title(l, t, Font::Title, r, 16., Align::Left, INK, now.title, s.title.since);
            (0., wait)
        };
        s.title.drawn(wait);
        let f = build::one_size(t, 105., &[now.artist, now.album_name]);
        let first = if f == Font::Body { 163. } else { 160. };
        for (text, y) in [(now.artist, first), (now.album_name, 178.)] {
            t.draw_in(l, f, Rect::new(285., y, 105., 16.), Align::Left, INK, text);
        }
        let time = words::time(now.ms);
        let end = words::length(now.len_ms);
        let r = Rect::new(94., 211., 102., 20.);
        let both = !end.is_empty() && t.width(Font::Body, &time) + t.width(Font::Body, &end) < 89;
        if both {
            t.label(l, Font::Body, r, Align::Right, PALE, &end);
            let x = r.x + t.width(Font::Body, &time) as f32;
            let gap = r.x + r.w - x - t.width(Font::Body, &end) as f32;
            t.label(l, Font::Body, Rect { x, w: gap, ..r }, Align::Middle, PALE, "/");
        }
        t.label(l, Font::Body, r, if both { Align::Left } else { Align::Middle }, PALE, &time);
        let short = now.format.split_whitespace().next().unwrap_or_default();
        let format = if t.width(Font::Small, now.format) <= 62 { now.format } else { short };
        t.label(l, Font::Small, Rect::new(202., 211., 62., 20.), Align::Middle, INK, format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliding_a_label_leaves_the_fold_and_the_remove_key_clear() {
        for field in PLACES.rows {
            assert!(swipe(field, field, None).is_none());
            for shift in 1..=300 {
                let at = field.moved(-(shift as f32), 0.);
                let clip = Rect::new(0., at.y, at.x + at.w, at.h);
                let visible = swipe(at, field, Some(clip)).unwrap();
                assert_eq!(visible.x, 15.);
                assert_eq!(visible.w, (clip.w - 15.).max(0.));
            }
        }
    }

    #[test]
    fn extra_playlist_keys_take_precedence_over_the_standard_heading() {
        for keys in [false, true] {
            let room = heading(Some(155.), keys);
            assert_eq!(room.x + room.w, 155.);
            assert!(room.w < heading(None, keys).w);
        }
    }

    #[test]
    fn even_steep_slopes_have_a_full_pixel_of_ink() {
        let step = 160. / 95.;
        for j in -255..=255 {
            let rise = j as f32 * 14. / 128.;
            let [p, _, q, _] = stroke(0., step, 0., rise);
            let area = (q.1 - p.1) * step - (q.0 - p.0) * rise;
            assert!(area > 1.5 * libm::sqrtf(step * step + rise * rise));
        }
    }

    #[test]
    fn rolls_carry_only_through_nines() {
        assert_eq!(drum_rows(8.9375), [153, 0, 0]);
        assert_eq!(drum_rows(9.9375), [171, 9, 0]);
        assert_eq!(drum_rows(99.9375), [171, 171, 9]);
        assert_eq!(drum_rows(999.9375), [171; 3]);
        assert_eq!(drum_rows(1000.), [0; 3]);
        for ms in (0..1_000_000).step_by(13).chain([u32::MAX]) {
            assert!(drum_rows(wind(ms, 0)[1].turns).into_iter().all(|v| v + 18 <= a::DRUM.h));
        }
    }

    #[test]
    fn both_reels_feed_the_same_length_even_after_a_seek() {
        for len in [200_000, 7_008_000, u32::MAX] {
            assert_eq!(wind(0, len).map(|s| s.radius), [41., 19.]);
            assert_eq!(wind(len, len).map(|s| s.radius), [19., 41.]);
            assert_eq!(wind(u32::MAX, len), wind(len, len));
            let middle = wind(len / 2, len);
            assert_eq!(middle[0].radius, middle[1].radius);
            for ms in [len - 16, 0, len / 2, len / 8, len - len / 8] {
                let before = wind(ms, len);
                let after = wind(ms + 16, len);
                let [a, b] = before.map(|s| s.radius);
                assert!((a * a + b * b - 2042.).abs() < 0.001);
                let speed = core::array::from_fn::<_, 2, _>(|i| after[i].turns - before[i].turns);
                for i in 0..2 {
                    let sum = before[i].radius + after[i].radius;
                    let distance = speed[i] * core::f64::consts::PI * sum as f64;
                    assert!((distance - 0.016 * SPEED).abs() < 0.00001);
                }
                if ms < len / 2 {
                    assert!(speed[0] < speed[1]);
                }
                if ms > len / 2 {
                    assert!(speed[0] > speed[1]);
                }
            }
        }
    }

    #[test]
    fn counter_follows_the_spindle_across_a_pause_and_a_backward_seek() {
        use crate::demo::Demo;
        use crate::model::Model;
        let mut demo = Demo::new();
        demo.state = Playing::Paused;
        let mut scene = Above::default();
        for ms in [72_000, 35, 99_999, 72_000] {
            demo.ms = ms;
            let m = Moment { model: &demo, time: 0., dt: 0.016, tilt: (0., 0.), depth: 0. };
            assert!(scene.step(&m));
            assert_eq!(scene.place, (ms, demo.now().len_ms));
            assert!(!scene.step(&m));
        }
        let count = wind(72_000, 200_000)[1].turns;
        assert!((51.0..52.0).contains(&count));
        assert_eq!(drum_rows(count), [18, 90, 0]);
    }
}
