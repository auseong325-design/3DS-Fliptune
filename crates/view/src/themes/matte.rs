// SPDX-License-Identifier: MIT
//! Matte Black
//!
//! A small player of 2007, black as a material: a shell of rubber paint with seams, worn to grey plastic at its edges; windows of
//! smoked plastic sunk into it; switches that lie side by side in one bay; slots with an orange lamp behind.
//! - Seen first: seventeen slots across the upper screen, one light that goes to and fro in them while music plays, a cell every
//!   1/17 second by the place in the song; the louder the brighter. At pause it stays where it is and is dimmed.
//! - Play: a round key in a ring of light with a printed scale, square keys with a lower ledge, holes of the loudspeaker around.
//! - Lists: the row of input switches on the front of an amplifier. A name is printed on every switch, only the chosen one is in.
//! - The queue is the order in which lamps come on: heard ones are out, the present one is lit, the next ones glimmer, on one wire.
//! - Whatever the machine says itself (words of a song, notes, typed letters, values) is orange in a black window.
//! - Nothing there: the plug of the headphones lies pulled out.
use crate::{
    art::{self, matte as a, matte_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Matte>::default() as _)
}

const INK: Rgba = Rgba::hex(0xE6E8EB);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xA6ABB2);
const FAINT: Rgba = Rgba::hex(0x757A82);
const RULE: Rgba = Rgba::hex(0x3E4146);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xFF7A1A);
/// The hottest part of a lamp
const PEAK: Rgba = Rgba::hex(0xFFD2A0);
/// Letters on something lit
const BLACK: Rgba = Rgba::hex(0x15161A);
/// Glass of a lamp that is out
const OUT: Rgba = Rgba::hex(0x6A3A1C);
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// How far the pictures of `art/matte/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 32.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x55585D),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Matte {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album. Where there is none, the holes of the loudspeaker with the lamp behind them, as in the window above.
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        // on a small one the holes would run into each other
        (Face::Own(_), _) => l.stretch(if r.w < 44.0 { &a::SLEEVE_SMALL } else { &a::SLEEVE }, r, Rgba::WHITE, 0.0),
        _ => {}
    }
}
/// A key of the material: at rest or pressed. Returns the place for its letters.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = feel.down && !feel.off;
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

impl Matte {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => return put(p.list, &a::LAMP, x, y, Rgba::WHITE),
            Front::Heard => return bar(p.list, Rect::new(x - 5.0, y - 1.0, 10.0, 3.0), OUT),
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_) | Kind::Genre(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => return bar(p.list, Rect::new(x - 5.0, y - 1.0, 10.0, 3.0), OUT),
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, c);
    }
}

impl Theme for Matte {
    fn name(&self) -> [&'static str; 2] {
        ["매트 블랙", "Matte Black"]
    }
    fn group(&self) -> u16 {
        art::MATTE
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
        if page == Page::Lyrics {
            // there is no head line: the slot begins right below the tabs
            let top = Sprite { y: g.y + 52, h: 70, ..*g };
            p.list.sprite(&top, 0.0, 28.0, Rgba::WHITE, 0.0);
        }
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let (s, c) = match (i == now, feel[i].down) {
                (true, _) => (&a::TAB_ON, INK),
                (_, true) => (&a::TAB_DOWN, NOTE),
                _ => (&a::TAB, NOTE),
            };
            let from = p.list.cmds.len();
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            let y = if i == now { 1.0 } else { 3.0 };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, y, 58.0, 20.0), c, names[i]);
            if i == now {
                for x in [-7.0, 0.0, 7.0] {
                    put(p.list, &a::LAMP, r.x + 32.0 + x, 22.5, Rgba::WHITE);
                }
            }
            join(p.list, from);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 36.0, line.w, 18.0);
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
        bar(p.list, t.full.inset(2.0), LIVE);
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { RULE } else { Rgba::WHITE });
        if let Some((r, s)) = t.flag {
            lay(p.list, &a::KEY, RIM, r, Rgba::WHITE);
            label(p, Font::Title, r, Align::Middle, LIVE, &s);
        }
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        // the lamp under the big key
        let (x, y, _) = at::BIG[1];
        p.list.blend(Blend::Add);
        put(p.list, &a::RING, x, y, Rgba::WHITE.fade(if middle == Sign::Pause { 1.0 } else { 0.25 }));
        p.list.blend(Blend::Alpha);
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
            put(p.list, button, x, y, Rgba::WHITE);
            // the ledge of the square keys is lower: the sign stands in the middle of what lies above it
            let y = if i == 1 { y } else { y - 4.0 };
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(p.list, sign, x, y + f.down as u32 as f32, if f.off { FAINT } else { INK });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let open = value.is_none() && feel.on && !feel.down && !feel.off;
        let r = if open {
            lay(p.list, &a::ROW_IN, RIM, at, Rgba::WHITE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0)
        .moved(0.0, -1.5);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if open { LIVE } else { ink(Feel { on: false, ..feel }) }, text);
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
        // carried in the queue: it lies over the others
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let r = Rect { h: at.h - 1.0, ..at };
        let deep = if carried || !(feel.chosen || feel.down) { 0.0 } else { ease(feel.t.max(feel.down as u32 as f32)) };
        if deep < 1.0 {
            lay(p.list, if carried { &a::PLATE } else { &a::ROW }, RIM, r, Rgba::WHITE);
        }
        if deep > 0.0 {
            lay(p.list, &a::ROW_IN, RIM, r, Rgba::WHITE.fade(deep));
        }
        let x = build::row(p, at, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if p.page == Page::Queue && x.next.is_none() {
            // the wire from lamp to lamp
            bar(p.list, Rect::new(x.sign.0 - 0.5, at.y, 1.0, at.h), FAINT.fade(0.5));
        }
        self.sign(p, x.front, x.sign, note);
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
            label(p, Font::Body, r, Align::Middle, LIVE, p.words.next);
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
                cap(p.list, t.at, t.feel).moved(0.0, -1.0)
            };
            // the jack for the next song: open, or with something in it
            let c = if t.feel.on { LIVE } else { INK };
            put(p.list, if t.feel.on { &a::JACK_IN } else { &a::JACK }, r.x + 9.0, r.y + r.h / 2.0, c);
            let r = Rect { x: r.x + 16.0, w: r.w - 19.0, ..r };
            let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], r.w, text);
            label(p, f, r, Align::Middle, c, text);
        }
        if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        lay(p.list, &a::SLOT, RIM, r, if feel.down { Rgba::WHITE } else { INK });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { BLACK } else { NOTE }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, LIVE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        put(p.list, &a::EMPTY, 160.0, 112.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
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
        bar(p.list, m.line, RULE);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down {
            bar(p.list, at, RULE);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::LAMP, at.x + 9.0, at.y + at.h / 2.0, Rgba::WHITE);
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
            (KeyKind::Go, _) => &a::LIVE_KEY,
            _ => &a::KEY,
        };
        lay(p.list, picture, RIM, face, if feel.off { RULE } else { Rgba::WHITE });
        let c = if kind == KeyKind::Go && !feel.down { BLACK } else { ink(feel) };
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
        lay(p.list, &a::DARK, RIM, at::TYPED, Rgba::WHITE);
        let r = Rect::new(at::TYPED.x + 10.0, at::TYPED.y, at::TYPED.w - 24.0, at::TYPED.h);
        let t = build::typed(p.letters, Font::Title, r, text, open);
        label(p, Font::Title, Rect { w: r.w + 2.0, ..r }, Align::Left, LIVE, t.text);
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
        let all = Rect::new(20.0, 30.0, 360.0, 180.0);
        // several answers are switches of their own, side by side
        if rows.len() < 2 {
            lay(p.list, &a::PLATE, RIM, all.inset(-4.0), Rgba::WHITE);
        }
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 200.0, 80.0, Rgba::WHITE);
                label(p, Font::Title, Rect::new(30.0, 122.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 147.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                let pic = Rect::new(32.0, 44.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                build::alone(p, Rect::new(174., 44., 196., 140.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        label(p, Font::Body, Rect::new(20.0, 216.0, 360.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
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
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        for ((r, text), feel) in at.iter().zip(names).zip(feel) {
            if !feel.on {
                self.small(p, *r, text, None, *feel);
                continue;
            }
            let from = p.list.cmds.len();
            lay(p.list, &a::ROW_IN, RIM, *r, Rgba::WHITE);
            let f = fit(p.letters, &[Font::Body, Font::Small], r.w - 6.0, text);
            label(p, f, *r, Align::Middle, LIVE, text);
            join(p.list, from);
        }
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
            // the key of the present value stays in, and its letters are lit
            let r = if v.on {
                lay(p.list, &a::ROW_IN, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel).moved(0.0, -1.5)
            };
            label(p, f, r, Align::Middle, if v.on { LIVE } else { ink(v.feel) }, v.text);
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
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, LIVE, text);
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
        // in the window, so that the lamps go on below
        let r = Rect::new(20.0, 109.0, 360.0, 70.0);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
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
        // one kind of thing after the other: each kind is one order
        let x = |r: &Rect| r.x + r.w / 2.0;
        for r in at {
            for j in -4..=4 {
                let w = if j == 0 { 22.0 } else { 12.0 };
                bar(p.list, Rect::new(x(r) - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0), FAINT);
            }
        }
        for r in at {
            lay(p.list, &a::SLOT, RIM, Rect::new(x(r) - 2.0, r.y + 6.0, 5.0, 104.0), Rgba::WHITE);
        }
        let held = |i: usize| feel[i].chosen || feel[i].down;
        for (i, r) in at.iter().enumerate() {
            let c = if on || held(i) { Rgba::WHITE } else { NOTE };
            put(p.list, &a::FADER, x(r) + 0.5, build::slider(*r, gains[i]), c);
        }
        for (i, r) in at.iter().enumerate().filter(|_| on) {
            put(p.list, &a::LAMP, x(r) + 0.5, build::slider(*r, gains[i]), Rgba::WHITE);
        }
        for (i, r) in at.iter().enumerate() {
            let c = match (held(i), on) {
                (true, _) => LIVE,
                (_, true) => INK,
                _ => FAINT,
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
        const CELLS: usize = 20;
        build::behind(p.list, &a::ROOM, 8.0);
        lay(p.list, &a::DARK, RIM, at, Rgba::WHITE);
        let (x, w) = (at.x + 26.0, 336.0);
        for (j, points) in [left, right].into_iter().enumerate() {
            let r = Rect::new(x, at.y + 8.0 + 26.0 * j as f32, w, 22.0);
            trace(p.list, r, points);
            let lit = build::lit(levels[j], 17);
            for i in 0..17 {
                let slot = Rect::new(x + 20. * i as f32, r.y + 23., 16., 2.);
                bar(
                    p.list,
                    slot,
                    if i >= lit {
                        OUT
                    } else if i + 1 == lit {
                        PEAK
                    } else {
                        LIVE
                    },
                );
            }
            label(p, Font::Body, Rect::new(at.x + 6.0, r.y, 16.0, 22.0), Align::Middle, INK, ["L", "R"][j]);
        }
        let foot = at.y + at.h - 8.0;
        for i in 0..24 {
            let (lit, top) = (build::lit(bands[i], CELLS), build::lit(peaks[i], CELLS));
            let cell = |from: usize, to: usize| {
                Rect::new(x + 14.0 * i as f32, foot - 6.0 * to as f32, 12.0, 6.0 * (to - from) as f32)
            };
            bar(p.list, cell(0, CELLS), OUT.mix(BLACK, 0.7));
            bar(p.list, cell(0, lit), LIVE);
            if top > 0 {
                bar(p.list, cell(top - 1, top), PEAK);
            }
        }
        // one line between the cells of all bands
        (1..CELLS).for_each(|j| bar(p.list, Rect::new(x, foot - 6.0 * j as f32, w, 1.0), BLACK));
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
/// A narrow continuous trace inside the smoked window. Lean into steep rises and falls.
fn trace(l: &mut List, r: Rect, points: &[u8]) {
    let dx = r.w / points.len().max(1) as f32;
    let uv = [(a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.); 4];
    let (mut x, mut y) = (r.x, r.y + 11.);
    for &sample in points {
        let next = r.y + 11. + (128. - sample as f32) * (10. / 128.);
        let lean = ((next - y) * 0.25).clamp(-0.85, 0.85);
        l.quad(
            a::BLANK.tex,
            Blend::Alpha,
            [(x + lean, y - 1.), (x + dx + lean, next - 1.), (x - lean, y + 1.), (x + dx - lean, next + 1.)],
            uv,
            [NOTE; 4],
            [0.; 4],
        );
        x += dx;
        y = next;
    }
}

impl Matte {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        lay(p.list, if chosen { &a::ROW_IN } else { &a::ROW }, RIM, Rect { h: at.h - 1.0, ..at }, Rgba::WHITE);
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
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 27.0) } else { line };
        name(p, Font::Title, line, Align::Left, INK, row.name);
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r, LIVE);
        }
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

/// The upper screen while a song plays: cover and names behind smoked plastic, and below them the slots with the lamp
#[derive(Default)]
struct Above {
    stage: Stage,
}
/// How far the shell lies behind the glass of the screen; what is part of it lies there too
const DEEP: f32 = 8.0;
const CELLS: usize = 17;
impl Scene for Above {
    fn group(&self) -> u16 {
        art::MATTE
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        went.moves || went.plays
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        l.blend(Blend::Solid);
        l.sprite(&a::WALL, -8.0, 0.0, Rgba::WHITE, DEEP);
        l.blend(Blend::Alpha);
        let pic = Rect::new(31.0, 37.0, 132.0, 132.0);
        let s = &mut self.stage;
        for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((t, uv))) => {
                    let (x, y) = (pic.x + pic.w, pic.y + pic.h);
                    let p = [(pic.x, pic.y), (x, pic.y), (pic.x, y), (x, y)];
                    l.quad(t, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [DEEP; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), DEEP),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), DEEP),
            }
        }
        // what the window mirrors
        l.sprite(&a::GLARE, 24.0, 31.0, Rgba::WHITE.fade(0.10), DEEP);
        s.title.hidden();
        if now.state == Playing::Nothing {
            let w = m.model.words();
            put(l, &a::EMPTY, 200., 84., PALE);
            return t.label(l, Font::Body, Rect::new(30., 108., 340., 32.), Align::Middle, NOTE, w.not_playing);
        }
        let r = Rect::new(178.0, 40.0, 190.0, 20.0);
        if t.large {
            let r = Rect::new(178., 37., 190., 110.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [PALE, INK, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) =
                build::set_title(l, t, Font::Title, r, 20.0, Align::Left, PALE, now.title, s.title.since);
            s.title.drawn(wait);
            let r = Rect { y: r.y + 20.0 * lines as f32 + 8.0, h: 16.0, ..r };
            t.draw_in(l, Font::Body, r, Align::Left, INK, now.artist);
            t.draw_in(l, Font::Body, r.moved(0.0, 18.0), Align::Left, NOTE, now.album_name);
        }
        t.draw_in(l, Font::Body, Rect { y: 151.0, ..r }, Align::Left, NOTE, now.format);
        let line = Rect::new(22.0, 207.0, 356.0, 16.0);
        t.draw_in(l, Font::Body, line, Align::Left, NOTE, &words::time(now.ms));
        t.draw_in(l, Font::Body, line, Align::Right, NOTE, &words::time(now.len_ms));

        // one lamp behind the slots; its light needs a moment to fade
        let power = 0.45 + 0.55 * ease(s.motor) * (0.6 + 0.4 * s.loud[0].max(s.loud[1]));
        let seconds = now.ms as f32 / 1000.0;
        l.blend(Blend::Add);
        for i in 0..CELLS {
            let mut v = 0.0f32;
            for k in 0..6 {
                let x = build::to_and_fro((seconds - 0.05 * k as f32).max(0.0), CELLS, CELLS as f32);
                v = v.max((1.0 - (x - i as f32).abs()) * (1.0 - 0.17 * k as f32));
            }
            if v > 0.02 {
                l.sprite(&a::GLOW, 5.0 + 21.0 * i as f32, 178.0, Rgba::WHITE.fade(v * power), DEEP);
            }
        }
        l.blend(Blend::Alpha);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art;
    use ft_draw::Group;
    use ft_soft::Chip;
    #[test]
    fn the_trace_keeps_its_width_at_silence_and_reaches_both_extremes() {
        let mut l = List::default();
        let r = Rect::new(38., 32., 336., 22.);
        trace(&mut l, r, &[128; 96]);
        assert_eq!(l.verts.len(), 96 * 6);
        assert!(l.verts.iter().all(|v| matches!(v.y, 672 | 704)));
        l.clear(Rgba::BLACK);
        trace(&mut l, r, &[0, 255].repeat(48));
        let ys = l.verts.iter().map(|v| v.y / 16);
        assert_eq!((ys.clone().min(), ys.max()), (Some(32), Some(54)));
    }
    /// It was a hole in the small bar: a dark sleeve on the dark ground.
    #[test]
    fn an_album_without_a_cover_can_be_seen_at_every_size() {
        let file = std::format!("{}/../../assets/{}.ftg", env!("CARGO_MANIFEST_DIR"), art::GROUPS[art::MATTE as usize]);
        let (mut chip, mut l) = (Chip::new(), List::default());
        chip.load(art::MATTE, &Group::parse(std::fs::read(file).unwrap()).unwrap());
        for side in [26.0, 60.0, 128.0] {
            l.clear(Rgba::BLACK);
            sleeve(&mut l, Face::Own(7), Rect::new(10.0, 10.0, side, side));
            let (seen, end) = (chip.draw(&l, 320, 240, 0.0), 10 + side as usize);
            // the rubber between the holes, at two of its corners
            for corner in [11, end - 5] {
                let patch = (0..16).map(|k| seen.at(corner + k % 4, corner + k / 4)[0]);
                assert!(patch.max() > Some(0x34), "{side}");
            }
            let lit = (10..end).flat_map(|y| (10..end).map(move |x| (x, y))).filter(|&(x, y)| seen.at(x, y)[0] > 0x98);
            assert!(lit.count() as f32 > side * side * 0.05, "{side}");
        }
    }
}
