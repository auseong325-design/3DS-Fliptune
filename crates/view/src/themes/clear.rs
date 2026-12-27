// SPDX-License-Identifier: MIT
//! Clear Case, a translucent portable CD player seen through its lid.
//! A diffraction fan and clamp spin above a pickup riding twin rails.
//! A spring-loaded cell feeds the amplifier, level lamp and spindle.
//! The cover, title and clock live in an LCD on a folded flex cable.
//! A moulded lip, gate lines and screw bosses stand proud of the board.
//! Below, silicone domes press through wells onto copper contacts.
//! Lists are silk-screened footprints. Gold pads select, jumpers queue.
//! Search magnifies one package or leaves eight solder pads exposed.
//! Lit LCD lines carry lyrics. Sliders and a diode matrix monitor sound.
//! Keys buckle, the lid resonates, a jumper clips over two pins.
use crate::{
    art::{self, clear as a, clear_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Clear>::default() as _)
}

const INK: Rgba = Rgba::hex(0x143636);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x2B504B);
const FAINT: Rgba = Rgba::hex(0x60746F);
const RULE: Rgba = Rgba::hex(0x83BCAB);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x983514);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xF2F7EC);

/// How far the pictures of `art/clear/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [4.0; 4];
const COPPER: Rgba = Rgba::hex(0xE56E28);
const GOLD: Rgba = Rgba::hex(0xFFD480);
const ETCH: Rgba = Rgba::hex(0x3A260C);

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 30.0], end: 8.0, gap: 11.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x91E7CA),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Clear {
    scene: Above,
    press: [Option<f64>; 7],
    held: [bool; 7],
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0x8FA0AD), Rgba::hex(0xB59A8A), Rgba::hex(0x9AAB92), Rgba::hex(0xA79AB0)];
    match (face, face.whole()) {
        (_, Some((t, uv))) if r.w >= 64. => l.quad(
            t,
            Blend::Alpha,
            [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)],
            uv,
            [Rgba::WHITE; 4],
            [0.; 4],
        ),
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(n), _) => l.stretch(&a::SLEEVE, r, PAPERS[n as usize % PAPERS.len()], 0.0),
        _ => {}
    }
}
/// A key of the material: at rest or pressed. Returns the place for its letters.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = feel.down && !feel.off;
    lay(
        l,
        if down {
            &a::KEY_DOWN
        } else if feel.on || feel.chosen {
            &a::GOLD
        } else {
            &a::KEY
        },
        RIM,
        r,
        if feel.off { Rgba::hex(0xb1c9bf) } else { Rgba::WHITE },
    );
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => Rgba::hex(0x22443F),
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Clear {
    // The copper flashes only on the leading edge. A held key eventually sleeps too.
    fn trace(&mut self, p: &mut Pen, i: usize, down: bool) {
        if down && !self.held[i] && !p.m.still() {
            self.press[i] = Some(p.m.time);
        }
        self.held[i] = down;
        let Some(start) = self.press[i] else { return };
        let t = ((p.m.time - start) as f32 / 0.15).clamp(0., 1.);
        if t >= 1. || p.m.still() {
            self.press[i] = None;
            return;
        }
        p.wait = 0.;
        let c = Rgba::hex(0xfff6a4).fade(1. - t * t);
        let x = [56., 160., 264., 46., 122., 198., 274.][i];
        let feed = if i < 3 { x } else { 160. };
        if i >= 3 {
            bar(p.list, Rect::new(x - 1., 190., 2., 11.), c);
            bar(p.list, Rect::new(x.min(feed), 189., (x - feed).abs(), 2.), c);
            bar(p.list, Rect::new(159., 180., 2., 10.), c);
        }
        bar(p.list, Rect::new(feed - 1., 78., 2., if i == 1 || i >= 3 { 13. } else { 23. }), c);
    }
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
        put(p.list, s, x, y, c);
    }
}

fn copper(l: &mut List, r: Rect) {
    bar(l, r, GOLD);
    bar(l, Rect::new(r.x, r.y + 1., r.w, 1.), COPPER);
    bar(l, Rect::new(r.x + r.w, r.y, 2., 2.), COPPER);
}
/// The moving row exposes only part of the contact. A tiny pull can show
/// the remove key before there is space to read the whole action.
pub(crate) fn reveal(p: &mut Pen, r: Rect, action: &str) {
    if r.w <= 0. {
        return;
    }
    bar(p.list, r, GOLD);
    let f = fit(p.letters, &[Font::Body, Font::Small], r.w - 4., action);
    if p.letters.width(f, action) as f32 <= r.w - 4. {
        label(p, f, r, Align::Middle, ETCH, action);
    } else if r.w >= 16. {
        let (x, y) = r.middle();
        put(p.list, &a::BACK, x, y, ETCH);
    }
}

impl Theme for Clear {
    fn name(&self) -> [&'static str; 2] {
        ["투명 케이스", "Clear Case"]
    }
    fn group(&self) -> u16 {
        art::CLEAR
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
            Page::Search => &a::G_SEARCH,
            Page::Shelf | Page::Queue => &a::G_LIST,
            _ => &a::G_KEYS,
        };
        p.list.blend(Blend::Solid);
        p.list.sprite(g, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = match (i == now, feel[i].down) {
                (true, _) => &a::TAB_ON,
                (_, true) => &a::TAB_DOWN,
                _ => &a::TAB,
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { INK } else { PALE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 44.0, line.w, 22.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        lay(p.list, &a::SLOT, RIM, line.inset(-1.0), Rgba::WHITE);
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        // the edge of the glass is nearer than the knob: larger letters stand one lower than elsewhere
        let title = t.title.moved(0., if t.font == Font::Title { 0. } else { 1. });
        name(p, t.font, title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        bar(p.list, Rect { y: line.y + 1., h: 5., ..t.full }, COPPER);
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
            self.trace(p, i, f.down);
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
            put(p.list, button, x, y, Rgba::WHITE);
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(
                p.list,
                sign,
                x,
                y + if f.down { 2. } else { -2. },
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
        if p.page == Page::Play {
            if let Some(i) = at::SMALL.iter().position(|r| r.x == at.x && r.y == at.y) {
                self.trace(p, i + 3, feel.down);
            }
        }
        let r = cap(p.list, at, feel).inset(2.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, ink(Feel { on: false, ..feel }), text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                if two.w < p.letters.width(g, v) as f32 && r.h >= 22. {
                    let line = Rect { h: 11., ..r };
                    label(p, Font::Small, line, Align::Middle, INK, text);
                    label(p, Font::Small, line.moved(0., 11.), Align::Middle, LIVE, v);
                    join(p.list, from);
                    return;
                }
                label(p, f, one, Align::Left, INK, text);
                label(p, g, two, Align::Left, if feel.on { ETCH } else { NOTE }, v);
            }
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        // in the queue a button stands at `mix`, on other pages without buttons the strip of letters may go up to here
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        let (r, small) = build::head(p.letters, Rect::new(16.0, 32.0, end - 16.0, 19.0), text, note, Font::Body);
        name(p, fit(p.letters, &[Font::Bold, Font::Body, Font::Small], r.w, text), r, Align::Left, INK, text);
        if let Some(r) = small {
            label(p, Font::Body, r, Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            self.small(p, PLACES.all, p.words.all, None, all);
            self.small(p, PLACES.mix, p.words.mix, None, mix);
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let queue = p.page == Page::Queue;
        let from = p.list.cmds.len();
        let carried = queue && feel.down && feel.t > 0.;
        let gold = feel.chosen || feel.down;
        let r = Rect { h: at.h - if queue { 3. } else { 1. }, y: at.y + if queue { 1. } else { 0. }, ..at };
        let face = if gold {
            &a::PAD
        } else if queue {
            &a::PIN
        } else {
            &a::SILK
        };
        p.list.nine(face, r, Rgba::WHITE, 0.);
        let mut shape = SHAPE;
        let jump = queue && row.pushed && !row.playing && !row.past;
        if jump {
            let w = p.letters.width(Font::Body, p.words.next) as f32 + if p.large { 10. } else { 32. };
            shape.name = [w; 2];
        }
        let x = build::row(p, at, &Row { pushed: false, ..*row }, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if gold {
            (ETCH, ETCH)
        } else if faint {
            (Rgba::hex(0xAFCDC2), Rgba::hex(0xAFCDC2))
        } else {
            (PALE, Rgba::hex(0xB7E8CF))
        };
        let (sx, sy) = x.sign;
        if queue {
            let wire = if gold { ETCH } else { GOLD };
            let start = if p.index == 0 { sy } else { at.y };
            let end = if p.index + 1 >= p.m.model.rows(p.shelf) { sy } else { at.y + at.h };
            if end > start {
                bar(p.list, Rect::new(sx - 1., start, 2., end - start), wire);
            }
            if jump && p.large {
                // The legend sits on the contact instead of taking up a second place beside it.
                let r = Rect::new(at.x + 1., sy - 9., shape.name[0] - 4., 18.);
                bar(p.list, r, wire);
                label(p, Font::Body, r, Align::Middle, if gold { GOLD } else { ETCH }, p.words.next);
            } else {
                let part = if row.playing {
                    &a::LAMP
                } else if jump {
                    &a::JUMP
                } else {
                    &a::POST
                };
                put(p.list, part, sx, sy, Rgba::WHITE);
            }
            if jump && !p.large {
                let r = Rect::new(at.x + 24., sy - 8., shape.name[0] - 14., 16.);
                label(p, Font::Body, r, Align::Left, if gold { ETCH } else { GOLD }, p.words.next);
            }
        } else {
            self.sign(p, x.front, x.sign, if row.playing && !gold { GOLD } else { c });
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, c);
        }
        if !x.right.is_empty() && matches!(row.kind, Kind::Song(_)) {
            put(p.list, &a::TEST, x.tail.x - 6., sy, if gold { ETCH } else { GOLD });
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, if gold { LIVE } else { GOLD });
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, c);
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
        bar(p.list, r, if feel.down { FAINT } else { RULE });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { PALE } else { INK }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        let dark = matches!(p.page, Page::Queue | Page::Shelf);
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, if dark { PALE } else { INK }, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, if dark { PALE } else { NOTE }, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let r = Rect::new(at.x + 10., at.y + at.h * 0.5 - 17., at.w - 20., 17.);
        label(p, Font::Body, r, Align::Middle, PALE, text);
        label(p, Font::Small, r.moved(0., 18.), Align::Middle, PALE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if !matches!(p.page, Page::Queue | Page::Shelf) || feel.chosen {
            lay(p.list, &a::PLATE, RIM, at::MINI.inset(3.), Rgba::WHITE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, FAINT);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y + feel.down as u32 as f32, INK);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, m.font, m.title, Align::Left, INK, now.title);
        label(p, Font::Body, m.time, Align::Left, NOTE, &m.at);
        bar(p.list, m.line, FAINT);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down || feel.on {
            bar(p.list, at, if feel.down { RULE } else { Rgba::hex(0xFAFFCC) });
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
        lay(p.list, picture, RIM, face.inset(1.5), if feel.off { Rgba::hex(0xb1c9bf) } else { Rgba::WHITE });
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
        let lead = if p.naming {
            10.
        } else {
            put(p.list, &a::IC, 25., 44., Rgba::WHITE);
            31.
        };
        let r = Rect::new(at::TYPED.x + lead, at::TYPED.y, at::TYPED.w - lead - 12., at::TYPED.h);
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
        build::behind(p.list, &a::ROOM, 8.0);
        let all = Rect::new(17.0, 30.0, 366.0, 180.0);

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 88., Rgba::WHITE);
                lay(p.list, &a::DARK, RIM, Rect::new(26., 141., 348., 63.), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 150.0, 340.0, 20.0), Align::Middle, PALE, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 177.0, 340.0, 16.0), Align::Middle, GOLD, text);
            }
            [(row, hit)] => {
                p.list.nine(&a::SILK, all, Rgba::WHITE, 0.);
                for i in 0..8 {
                    for x in [14., 386.] {
                        put(p.list, &a::POST, x, 49. + 20. * i as f32, Rgba::WHITE);
                    }
                }
                let pic = Rect::new(33., 55., 128., 128.);
                lay(p.list, &a::PLATE, RIM, pic.inset(-4.), Rgba::WHITE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(174., 49., 195., 136.), 0., 18., &rows[0], [PALE, LIVE, GOLD]);
                } else {
                    let mut r = Rect::new(174., 49., 195., 20.);
                    for part in build::even(p.letters, Font::Title, row.name, r.w, 3) {
                        label(p, Font::Title, r, Align::Left, PALE, &ft_text::turn::line(row.name, part.clone()));
                        if let Some((a, b)) = build::under(p.letters, Font::Title, r.w, row.name, part, hit) {
                            copper(p.list, Rect::new(r.x + a, r.y + 18., (b - a).max(1.), 1.));
                        }
                        r.y += 20.;
                    }
                    r.y += 6.;
                    for s in build::about(p, row) {
                        let f = fit(p.letters, &[Font::Body, Font::Small], r.w, &s);
                        label(p, f, r, Align::Left, GOLD, &s);
                        r.y += 18.;
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let w = (p.letters.width(Font::Body, &found) as f32 + 24.).min(366.);
        let r = Rect::new((400. - w) * 0.5, 215., w, 20.);
        p.list.nine(&a::PAD, r, Rgba::WHITE, 0.);
        label(p, Font::Body, r, Align::Middle, ETCH, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let start = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.chosen || feel.down {
            let r = picture.inset(-2.);
            for side in [
                Rect { h: 2., ..r },
                Rect { h: 2., y: r.y + r.h - 2., ..r },
                Rect { w: 2., ..r },
                Rect { w: 2., x: r.x + r.w - 2., ..r },
            ] {
                bar(p.list, side, if feel.on { LIVE } else { INK });
            }
        }
        label(
            p,
            fit(p.letters, &[Font::Body, Font::Small], at.w, text),
            at,
            Align::Middle,
            if feel.on { LIVE } else { INK },
            text,
        );
        join(p.list, start);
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
        let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], at.w - 34., text);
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
        let title = fit(p.letters, &[f, Font::Body, Font::Small], r.w, text);
        let stack = p.letters.width(title, text) as f32 > r.w;
        if stack {
            label(p, Font::Small, Rect::new(r.x, r.y, at.w - 16., 11.), Align::Left, INK, text);
        } else {
            label(p, title, r, Align::Left, INK, text);
        }
        for v in all {
            // Keep each value over its touch area even when their combined
            // width leaves no space beside them for the name of the control.
            if stack {
                let x = v.at.x.max(at.x + 4.);
                let cell = Rect::new(x, at.y + 11., (v.at.x + v.at.w - x).max(1.), at.h - 12.);
                let active = v.on || v.feel.down;
                bar(p.list, cell, if active { INK } else { PALE });
                let font = fit(p.letters, &[Font::Body, Font::Small], cell.w - 2., v.text);
                label(p, font, cell, Align::Middle, if active { PALE } else { INK }, v.text);
                continue;
            }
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
        let from = p.list.cmds.len();
        let f = p.font();
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
        join(p.list, from);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let long = p.letters.width(Font::Body, text) > 276;
        let (r, clip) = build::note(p, text, if long { 38. } else { 23. }, t);
        p.list.clip(Some(clip));
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let mut line = Rect::new(r.x + 9., r.y + 4., r.w - 18., 15.);
        let f = build::noted(p, text);
        for span in build::even(p.letters, f, text, line.w, 2) {
            label(p, f, line, Align::Middle, PALE, &ft_text::turn::line(text, span));
            line.y += 15.;
        }
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        p.list.nine(&a::DARK, Rect::new(-6., -7., 412., 35.), Rgba::WHITE, 0.);
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, PALE, &c.clock);
        if let Some(s) = &c.reading {
            label(p, Font::Body, line(56.0, 150.0), Align::Left, PALE, s);
        }
        let mut sign = |s, x: Option<f32>| {
            if let Some(x) = x {
                p.list.sprite(s, x, 8.0, PALE, 0.0);
            }
        };
        sign(&a::BATTERY, Some(c.battery));
        sign(&a::BOLT, c.bolt);
        sign(&a::PHONES, c.phones);
        sign(&a::MOON, c.moon);
        for i in 0..c.cells {
            bar(p.list, Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0), if c.low { GOLD } else { PALE });
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.lyrics = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 160.0, 380.0, 73.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(5.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            let band = build::band(p, Rect::new(r.x + 5., r.y + 20. + up, r.w - 10., 30.), r.w - 24., lines[1]);
            bar(p.list, band, Rgba::hex(0xF9FFCB).fade(t));
            return build::verse(p, &row, [NOTE, INK], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(50.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        bar(p.list, Rect::new(r.x + 5., r.y + 20. + up, r.w - 10., 30.), Rgba::hex(0xF9FFCB).fade(t));
        let c = INK.fade(0.4 + 0.6 * t);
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
            let x = r.x + 15.;
            put(p.list, &a::RAIL, x, r.y + 58., Rgba::WHITE);
            let held = feel[i].chosen || feel[i].down;
            let y = build::slider(*r, gains[i]);
            put(p.list, &a::FADER, x, y, if on || held { Rgba::WHITE } else { RULE });
            if held {
                for x in [x - 13., x + 10.] {
                    bar(p.list, Rect::new(x, y - 3., 3., 6.), GOLD);
                }
                bar(p.list, Rect::new(x - 6., y - 1., 12., 2.), PALE);
            }
        }
        for (i, r) in at.iter().enumerate() {
            let f = feel[i];
            label(
                p,
                Font::Small,
                Rect::new(r.x, r.y + 116., r.w, 14.),
                Align::Middle,
                if f.chosen || f.down { LIVE } else { INK },
                names[i],
            );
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
        const CELLS: usize = 16;
        build::behind(p.list, &a::ROOM, 8.);
        p.list.nine(&a::SILK, at, Rgba::WHITE, 0.);
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = at.y + 22. + 36. * j as f32;
            let c = [Rgba::hex(0x86FFD1), GOLD][j];
            let r = Rect::new(48., y - 14., 296., 28.);
            bar(p.list, r, Rgba::hex(0x102F2E));
            bar(p.list, Rect::new(r.x, y, r.w, 1.), NOTE);
            let uv = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
            let dx = r.w / points.len().saturating_sub(1).max(1) as f32;
            for (i, pair) in points.windows(2).enumerate() {
                let x = r.x + i as f32 * dx;
                let [a, b] = [pair[0], pair[1]].map(|v| y + (128. - v as f32) * 0.095);
                let d = (b - a).clamp(-3., 3.) * 0.22;
                let xy = [(x + d, a - 0.8), (x + dx + d, b - 0.8), (x - d, a + 0.8), (x + dx - d, b + 0.8)];
                p.list.quad(a::BLANK.tex, Blend::Alpha, xy, [uv; 4], [c; 4], [0.; 4]);
            }
            label(p, Font::Bold, Rect::new(23., y - 10., 23., 20.), Align::Middle, PALE, ["L", "R"][j]);
            for k in 0..4 {
                put(
                    p.list,
                    &a::DIODE,
                    361.,
                    y + 10. - k as f32 * 7.,
                    if k < build::lit(levels[j], 4) { c } else { NOTE },
                );
            }
        }
        for (i, v) in bands.iter().enumerate() {
            let lit = build::lit(*v, CELLS);
            let peak = build::lit(peaks[i], CELLS);
            for j in 0..CELLS {
                let c = if j + 1 == peak {
                    Rgba::hex(0xff583c)
                } else if j < lit {
                    Rgba::hex(0xffb340)
                } else {
                    Rgba::hex(0x426859)
                };
                put(p.list, &a::DIODE, 39. + 14. * i as f32, at.y + at.h - 10. - 7. * j as f32, c);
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
impl Clear {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let r = Rect { h: at.h - 3., ..at };
        p.list.nine(if chosen { &a::PAD } else { &a::SILK }, r, Rgba::WHITE, 0.);
        for x in [at.x - 3., at.x + at.w + 3.] {
            put(p.list, &a::POST, x, r.y + r.h / 2., Rgba::WHITE);
        }
        let c = if chosen { ETCH } else { PALE };
        let note = if chosen { ETCH } else { Rgba::hex(0xb7e8cf) };
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 6.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), note);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, note, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: at.h.min(30.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 27.0) } else { line };
        name(p, Font::Title, line, Align::Left, c, row.name);
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            if chosen {
                bar(p.list, Rect { h: 2., ..r }, LIVE);
            } else {
                copper(p.list, r);
            }
        }
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, note, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, note, row.note);
        }
    }
}

/// The pickup is parked on the inner stop without a disc.
#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    pickup: f32,
    lyrics: bool,
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::CLEAR
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let old = self.stage.motor;
        if !m.plays() {
            self.stage.title.hidden();
        }
        let went = self.stage.step(m);
        let goal = build::over(&m.model.now(), None);
        if m.still() || went.first || m.model.now().state == Playing::Nothing {
            self.pickup = goal;
        }
        let slide = kit::toward(&mut self.pickup, goal, m.run(), 0.36);
        let advance = (ease(old) + ease(self.stage.motor)) * 0.5 * m.run();
        self.phase += advance * 1.45;
        if self.phase >= core::f32::consts::TAU {
            self.phase -= core::f32::consts::TAU;
        }
        went.moves || advance > 0. || slide
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let loaded = now.state != Playing::Nothing;
        let s = &mut self.stage;
        let level = s.loud[0].max(s.loud[1]);
        let white = Rgba::WHITE;
        // Leave eight points on either side for the second eye. The opaque
        // LCD hides the rest of the board and its traces from both eyes.
        l.blend(Blend::Solid);
        for (x, y, w, h) in [(0, 0, 416, 35), (0, 35, 28, 115), (232, 35, 184, 115), (0, 150, 416, 90)] {
            let piece = ft_draw::Sprite { x: a::WALL.x + x, y: a::WALL.y + y, w, h, ..a::WALL };
            l.sprite(&piece, x as f32 - 8., y as f32, white, 8.);
        }
        l.blend(Blend::Alpha);
        if !self.lyrics {
            l.sprite(&a::POWER, 2., 150., white, 5.);
        }
        l.sprite(&a::GEAR, 281., 79., white, 5.);
        l.sprite(&a::BANK, 214., 30., white, 5.);
        l.sprite(&a::FILTER, 347., 28., white, 5.);
        l.sprite(&a::PICKUP, 288., 132. + 50. * self.pickup, white, 4.);
        if loaded {
            l.turned(&a::DISC, 314., 114., self.phase, 0.965, white, 2.5);
        }
        l.turned(&a::CLAMP, 314., 114., self.phase, 1., white, 1.8);
        let lamp = Rgba::hex(0x274753).mix(white, (level * 1.65).min(1.));
        l.sprite(&a::LED, 240., 45., lamp, 2.);
        if !self.lyrics {
            l.sprite(&a::SPEAKER, 328., 167., white, 1.);
            l.turned(&a::CONE, 358., 197., 0., 0.82 + 0.31 * level, white, 0.7);
        }
        l.sprite(&a::LCD, 8., 24., white, 0.);
        s.title.hidden();
        let pic = Rect::new(19., 35., 96., 96.);
        if loaded {
            bar(l, pic.inset(-2.), Rgba::hex(0x829f90));
            for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
                let Some(face) = face else { continue };
                match (face, face.whole()) {
                    (_, Some((tex, uv))) => l.quad(
                        tex,
                        Blend::Alpha,
                        [(19., 35.), (115., 35.), (19., 131.), (115., 131.)],
                        uv,
                        [white.fade(c); 4],
                        [0.; 4],
                    ),
                    (Face::Colours([a, b]), _) => l.shade(pic, a.fade(c), b.fade(c), 0.),
                    _ => l.stretch(&a::SLEEVE, pic, white.fade(c), 0.),
                }
            }
            let r = Rect::new(122., 37., 104., 18.);
            if t.large {
                let r = Rect::new(122., 35., 104., 72.);
                let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
                if m.plays() {
                    s.title.drawn(wait);
                }
            } else {
                let (n, wait) = build::set_title(l, t, Font::Title, r, 18., Align::Left, INK, now.title, s.title.since);
                if m.plays() {
                    s.title.drawn(wait);
                }
                let y = r.y + 18. * n as f32 + 3.;
                t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, NOTE, now.artist);
                t.draw_in(l, Font::Body, Rect { y: y + 16., ..r }, Align::Left, NOTE, now.album_name);
            }
            t.draw_in(l, Font::Small, Rect { y: 113., ..r }, Align::Left, NOTE, now.format);
            let r = Rect::new(19., 133., 207., 17.);
            let left = words::time(now.ms);
            let right = words::time(now.len_ms);
            let x = r.x + t.width(Font::Body, &left) as f32 + 7.;
            let w = (r.x + r.w - x - t.width(Font::Body, &right) as f32 - 7.).max(0.);
            t.draw_in(l, Font::Body, r, Align::Left, INK, &left);
            t.draw_in(l, Font::Body, r, Align::Right, INK, &right);
            bar(l, Rect::new(x, 139., w, 5.), RULE);
            bar(l, Rect::new(x, 139., w * build::over(&now, None), 5.), COPPER);
        } else {
            put(l, &a::EMPTY, 122., 78., white);
            let msg = m.model.words().not_playing;
            let f = fit(t, &[Font::Body, Font::Small], 205., msg);
            t.label(l, f, Rect::new(19., 118., 206., 22.), Align::Middle, INK, msg);
        }
        l.sprite(&a::EDGE, -5., 0., white, -1.5);
        l.turned(&a::EDGE, 392., 120., core::f32::consts::PI, 1., white, -1.5);
        if !self.lyrics {
            l.sprite(&a::SEAM, -8., 230., white, -1.5);
        }
        // Two glints on a single polished bevel.
        let uv = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
        for (x, w, alpha) in [(287., 26., 0.105), (318., 4., 0.21)] {
            let q = [(x, 0.), (x + w, 0.), (x - 75., 240.), (x + w - 75., 240.)];
            l.quad(a::BLANK.tex, Blend::Alpha, q, [uv; 4], [white.fade(alpha); 4], [-2.; 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo::Demo,
        model::{Model, Setting},
    };

    fn advance(above: &mut Above, demo: &Demo, dt: f32) -> bool {
        above.step(&Moment { model: demo, dt, time: demo.time, tilt: (0., 0.), depth: 0. })
    }

    #[test]
    fn spindle_speed_and_pickup_are_independent_of_frame_count() {
        let mut demo = Demo::new();
        demo.state = Playing::Yes;
        demo.settings[Setting::Motion as usize] = 1;
        demo.ms = demo.now().len_ms;
        let mut scene = Above::default();
        for _ in 0..60 {
            advance(&mut scene, &demo, 1. / 60.);
        }
        assert_eq!(scene.pickup, 1.);
        let mut other = Above { phase: scene.phase, stage: scene.stage.clone(), pickup: scene.pickup, lyrics: false };
        demo.at = (demo.at + 1) % demo.queue.len();
        demo.ms = 0;
        for _ in 0..60 {
            advance(&mut scene, &demo, 1. / 60.);
        }
        for _ in 0..30 {
            advance(&mut other, &demo, 1. / 30.);
        }
        assert!((scene.phase - other.phase).abs() < 0.00002);
        assert_eq!((scene.pickup, other.pickup), (0., 0.));
        scene.stage.title.drawn(0.);
        demo.state = Playing::Paused;
        for _ in 0..60 {
            advance(&mut scene, &demo, 1. / 60.);
        }
        let stopped = scene.phase;
        assert!(!advance(&mut scene, &demo, 0.1));
        assert_eq!(stopped, scene.phase);
        assert_eq!(scene.stage.loud, [0., 0.]);
    }
}
