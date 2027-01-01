// SPDX-License-Identifier: MIT
//! SilverMix 7
//!
//! A slot loader with a brushed aluminium face and a white lacquer shelf.
//! Silver transport caps sit in turned wells below a green glass display.
//! The sharp blue tab and the diamond on the rail follow the original.
//! A column ledger alternates white and ice blue, selection floods the row.
//! Its queue puts a speaker, check and folded tabs in the first column.
//! Keys have clipped corners. The platen behind them holds the results.
//! A case on the shelf stands between the angled backs of its neighbours.
//! A record turns through the felt slot, lit from the upper left.
//! Stereo samples write across the LCD. A diamond shows the position.
//! An empty tray, an anodised file box and glass notes belong to this deck.
use crate::{
    art::{self, silver as a, silver_snd as snd},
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

mod flow;

const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Silver>::default() as _)
}

const INK: Rgba = Rgba::hex(0x20252B);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x424D5C);
const FAINT: Rgba = Rgba::hex(0x626D7A);
const RULE: Rgba = Rgba::hex(0xBBC6D2);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x164F98);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// How far the pictures of `art/silver/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [1.0, 1.0, 1.0, 2.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [31.0, 33.0], end: 6.0, gap: 8.0, star: 11.0, note_right: true };
const ICE: Rgba = Rgba::hex(0xE4EFFD);
const LCD: Rgba = Rgba::hex(0x243222);
const ETCH: Rgba = Rgba::hex(0x3D4A32);
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 0.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xD8DBDE),
    shadow: a::SPOT,
    label: a::HOLDER,
    tag: a::GLASS,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Silver {
    scene: Above,
    flow: flow::Gallery,
    base: Option<usize>,
}

impl Silver {
    fn panel(&mut self, list: &mut List, g: &ft_draw::Sprite) {
        list.blend(Blend::Solid);
        let start = list.verts.len();
        for i in 0..4 {
            let part = ft_draw::Sprite { x: g.x + i * 80, w: 80, ..*g };
            list.sprite(&part, i as f32 * 80., 0., PALE, 0.);
        }
        self.base = (list.verts.len() == start + 24).then_some(start);
        list.blend(Blend::Alpha);
    }
    // The menu is known after the page is drawn. Keep the four native-pitch pieces
    // in their original order and shorten only their wholly obscured interiors.
    fn behind_sheet(&mut self, l: &mut List, sheet: Rect) {
        let Some(first) = self.base.take() else { return };
        let Some(tiles) = l.verts.get_mut(first..first + 24) else { return };
        let x0 = (sheet.x + 5.).clamp(0., 320.) as i16 * 16;
        let y0 = (sheet.y + 5.).clamp(0., 240.) as i16 * 16;
        let x1 = (sheet.x + sheet.w - 5.).clamp(0., 320.) as i16 * 16;
        let y1 = (sheet.y + sheet.h - 5.).clamp(0., 240.) as i16 * 16;
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        // Positions and UVs in the native vertex buffer are in sixteenths.
        let (w, h) = (320 * 16, 240 * 16);
        let ends = [(0, 0, w, y0), (0, y1, w, h), (0, y0, x0, y1), (x1, y0, w, y1)];
        for (i, (corners, (left, top, right, bottom))) in tiles.as_chunks_mut::<6>().0.iter_mut().zip(ends).enumerate()
        {
            for v in corners {
                let x = if v.x == i as i16 * (80 * 16) { left } else { right };
                let y = if v.y == 0 { top } else { bottom };
                v.u += x - v.x;
                v.v += y - v.y;
                (v.x, v.y) = (x, y);
            }
        }
    }
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
fn empty_tray(l: &mut List, x: f32, y: f32, side: f32) {
    let r = Rect::new(x - side / 2., y - side / 2., side, side);
    bar(l, r.inset(-2.), NOTE);
    bar(l, r.inset(-1.), PALE);
    l.stretch(&a::TRAY, r, PALE, 0.);
}

fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        _ => l.stretch(&a::SLEEVE, r, Rgba::WHITE, 0.0),
    }
}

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

impl Silver {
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

impl Theme for Silver {
    fn name(&self) -> [&'static str; 2] {
        ["실버믹스 7", "SilverMix 7"]
    }
    fn group(&self) -> u16 {
        art::SILVER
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
    fn album_shelf(&mut self, p: &mut Pen, albums: &mut crate::scene::crates::Crates) -> bool {
        self.flow.draw(p, albums.front())
    }

    fn ground(&mut self, p: &mut Pen, page: Page) {
        let g = match page {
            Page::Play => &a::G_PLAY,
            Page::Search | Page::Drawer => &a::G_KEYS,
            _ => &a::G_LIST,
        };
        self.panel(p.list, g);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = match (i == now, feel[i].down) {
                (_, true) => &a::TAB_DOWN,
                (true, _) => &a::TAB_ON,
                _ => &a::TAB,
            };
            p.list.sprite(s, r.x, 0.0, PALE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now || feel[i].down { PALE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 35.0, line.w, 38.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        bar(p.list, line.moved(0., 1.), PALE);
        bar(p.list, line, ETCH);
        bar(p.list, line.inset(1.), Rgba::hex(0xA9B1A0));
        // Keep the title on the wider side of the time flag, including when
        // the rail is held at zero. The flag must not cover half a letter.
        let mut title = t.title;
        let mut show_star = true;
        if let Some((flag, _)) = &t.flag {
            show_star = flag.x >= 40.;
            let right = flag.x + flag.w + 5.;
            let end = title.x + title.w;
            if flag.x < end + 4. {
                if flag.x - title.x - 4. > end - right {
                    title.w = flag.x - title.x - 4.;
                } else {
                    title.x = right;
                    title.w = end - right;
                }
            }
        }
        if show_star {
            let s = if star.on { &a::STAR } else { &a::STAR_OFF };
            put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { ETCH });
        }
        if title.w >= 22. {
            // While the pen is on the rail, the flag is the only thing to
            // follow. Keep the clipped name still until the pen is raised.
            if grab.is_some() {
                label(p, t.font, title, Align::Left, LCD, now.title);
            } else {
                name(p, t.font, title, Align::Left, LCD, now.title);
            }
        }
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, ETCH, &t.times);
        }
        if t.full.w > 1. {
            let fill = Rect::new(line.x + 1., line.y + 1., t.full.w - 1., line.h - 2.);
            bar(p.list, fill, LIVE);
            bar(p.list, Rect { h: 2., ..fill }, Rgba::hex(0x5585C9));
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, if grab.is_some() { &a::KNOB_HELD } else { &a::KNOB }, t.knob, 62.5, Rgba::WHITE);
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
            put(p.list, button, x, y, Rgba::WHITE);
            if i == 1 && middle == Sign::Pause {
                bar(p.list, Rect::new(x - 7., y + 34., 14., 2.), LIVE);
                bar(p.list, Rect::new(x - 7., y + 36., 14., 1.), PALE);
            }
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(p.list, sign, x, y + if f.down { 1. } else { -1. }, if f.off { PALE.fade(0.44) } else { PALE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let open = value.is_none() && feel.on && !feel.down && !feel.off;
        let r = if open {
            lay(p.list, &a::DARK, RIM, at, PALE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if open { PALE } else { ink(Feel { on: false, ..feel }) }, text);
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
        let bounds = Rect::new(8., 29., 304., 26.);
        p.list.shade(bounds, Rgba::hex(0xF8FAFD), Rgba::hex(0xC6CBD2), 0.);
        bar(p.list, Rect::new(8., 54., 304., 1.), Rgba::hex(0x838A96));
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
        let selected = feel.chosen || feel.down;
        let faint = row.broken || row.past;
        let (c, note) = if selected {
            (PALE, PALE)
        } else if faint {
            (FAINT, FAINT)
        } else {
            (INK, NOTE)
        };
        let blue = if selected { PALE } else { LIVE };
        let r = if queue { Rect { h: at.h - 1., ..at } } else { at };
        let stripe = if p.index % 2 == 0 { PALE } else { ICE };
        if carried {
            bar(p.list, r.moved(1., 2.), INK.fade(0.52));
        }
        if queue && at.x < PLACES.rows[0].x {
            let reveal = PLACES.rows[0].x - at.x;
            bar(p.list, Rect::new(at.x + at.w, at.y, reveal, r.h), Rgba::hex(0xD3DAE4));
        }
        if selected {
            bar(p.list, r, if feel.down { Rgba::hex(0x113A70) } else { LIVE });
            bar(p.list, Rect { h: 1., ..r }, Rgba::hex(0x75A6DF));
        } else {
            bar(p.list, r, stripe);
        }
        let x = build::row(p, at, row, push, &SHAPE);
        let divider = |l: &mut List, u: f32| {
            if !selected {
                bar(l, Rect::new(u, r.y, 1., r.h), Rgba::hex(0xCAD6E2))
            };
        };
        if queue {
            if x.next.is_none() {
                divider(p.list, at.x + 25.);
            }
            divider(p.list, at.x + at.w - 29.);
            if !selected {
                bar(p.list, Rect::new(at.x, at.y + at.h - 1., at.w, 1.), RULE);
            }
        } else {
            divider(p.list, at.x + 25.);
        }
        self.sign(
            p,
            x.front,
            x.sign,
            if matches!(x.front, Front::Number(_) | Front::Heard) || faint { note } else { blue },
        );
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, if faint { note } else { blue });
        }
        let mut text = x.name;
        if let Some(mut artist) = x.note {
            // Keep the column only if both names fit on their own sides.
            let cut = at.x + if p.large { 156. } else { 146. };
            let name_end = text.x + p.letters.width(x.font, x.text) as f32;
            if !selected && name_end + 5. <= cut && artist.x >= cut + 6. {
                divider(p.list, cut);
                text.w = cut - 4. - text.x;
                artist.x = cut + 6.;
            }
            label(p, Font::Body, artist, Align::Left, note, row.note);
        }
        name(p, x.font, text, Align::Left, c, x.text);
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, blue);
        }
        if let Some(r) = x.next {
            bar(p.list, r, if selected { PALE } else { LIVE });
            label(p, Font::Body, r, Align::Middle, if selected { LIVE } else { PALE }, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, note);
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
        bar(p.list, r, if feel.down { RULE } else { Rgba::hex(0xD3DCE8) });
        bar(p.list, Rect { w: 1., ..r }, Rgba::hex(0x9FAFBE));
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
        empty_tray(p.list, 160., 106., 74.);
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
        let from = p.list.cmds.len();
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, PALE.fade(0.50));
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
        put(p.list, &a::POINTER, m.line.x + m.full.w, 227., PALE);
        join(p.list, from);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.on || feel.down {
            bar(p.list, at, if feel.down { ICE } else { Rgba::hex(0xE4E8CE) });
            if p.index == 0 {
                let y = libm::floorf(at.y + at.h / 2.);
                p.list.stretch(&a::PLAYS, Rect::new(at.x + 3., y - 5., 12., 11.), LIVE, 0.);
            }
        }
        let f = if p.large {
            Font::Title
        } else if feel.on {
            Font::Bold
        } else {
            Font::Body
        };
        let r = Rect::new(at.x + 20., at.y, at.w - 28., at.h);
        name(p, f, r, Align::Left, if feel.on { LCD } else { NOTE }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let (face, r, f) = build::key(p, at, text, kind, feel);
        let picture = match (kind, feel.down) {
            (_, true) => &a::DEPTH,
            (KeyKind::Go, _) => &a::DARK,
            (KeyKind::Letter, _) => &a::LETTER,
            _ => &a::SHIFT_KEY,
        };
        lay(p.list, picture, RIM, face, if feel.off { RULE } else { Rgba::WHITE });
        let c = if kind == KeyKind::Go || feel.down { PALE } else { ink(feel) };
        let (x, y) = r.middle();
        match (kind, text) {
            (KeyKind::Back, _) => put(p.list, &a::BACK, x, y, c),
            (KeyKind::Mode, "⇧") => {
                let shift = if !feel.down && (feel.on || feel.chosen) { LIVE } else { c };
                put(p.list, &a::SHIFT, x, y, shift);
                if feel.chosen {
                    bar(p.list, Rect::new(libm::floorf(x - 4.5), y + 7.0, 9.0, 2.0), shift);
                }
            }
            _ => label(p, f, r, Align::Middle, c, text),
        }
        join(p.list, from);
    }
    fn typed(&mut self, p: &mut Pen, text: &str, open: bool, blink: bool) {
        lay(p.list, &a::SLOT, RIM, at::TYPED, Rgba::WHITE);
        let margin = if p.naming {
            10.
        } else {
            put(p.list, &a::LENS, 23., 44., LIVE);
            29.
        };
        let r = Rect::new(at::TYPED.x + margin, at::TYPED.y, at::TYPED.w - 10.0 - margin, at::TYPED.h);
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
        let found = p.words.answers(p.m.model.found());
        // The large jewel case doubles as the inspection stand for a single match.
        if rows.len() < 2 {
            build::behind(p.list, &a::WALL, 0.);
            p.list.sprite(&a::GLASS_NOTE, 334., 155., PALE, 0.);
            let line = Rect::new(185., 42., 194., 18.);
            let Some((row, _)) = rows.first() else {
                p.list.sprite(&a::TRAY, 24., 65., PALE, 0.);
                let status = p.m.model.status();
                let message =
                    if status.searching || status.scan.is_some() { p.words.reading } else { p.words.no_answer };
                name(p, Font::Title, line.moved(0., 24.), Align::Middle, LCD, p.m.model.typed());
                return label(p, Font::Body, line.moved(0., 48.), Align::Middle, ETCH, message);
            };
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            Above::booklet(p.list, face.into(), 1.);
            build::alone(p, Rect::new(185., 40., 190., 96.), 0., 16., &rows[0], [LCD, LIVE, ETCH]);
            let count = Rect::new(186., 196., 145., 28.);
            lay(p.list, &a::HOLDER, RIM, count, PALE);
            return label(p, Font::Body, count.inset(5.), Align::Middle, INK, &found);
        }
        build::behind(p.list, &a::ROOM, 0.);
        let all = Rect::new(15., 33., 370., 174.);
        let n = rows.len().min(6);
        let height = if n > 3 { 29. * n as f32 } else { all.h };
        // Only a narrow flange is exposed. No second full plate behind the leaves.
        for (x, w, c) in [(11., 4., NOTE), (12., 2., PALE), (385., 4., NOTE), (386., 2., PALE)] {
            bar(p.list, Rect::new(x, all.y - 1., w, height + 2.), c);
        }
        for y in [all.y - 1., all.y + height] {
            bar(p.list, Rect::new(all.x, y, all.w, 1.), NOTE);
        }
        for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, n, 29.)).enumerate() {
            let index = first.saturating_add(i as u32);
            let selected = chosen == Some(index);
            let paper = if selected {
                LIVE
            } else if index & 1 == 0 {
                PALE
            } else {
                ICE
            };
            bar(p.list, at, paper);
            self.answer(p, at, row, hit, selected);
        }
        let r = Rect::new(12., all.y + height + 3., 376., 27.);
        lay(p.list, &a::HOLDER, RIM, r, PALE);
        label(p, Font::Body, r.inset(4.), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        if t >= 1. {
            let there = p.list.place(r);
            self.behind_sheet(p.list, there)
        }
        lay(p.list, &a::PLATE, RIM, r, PALE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2., at.y, at.w - 4., at.h);
        let selected = feel.chosen || feel.down;
        if selected {
            bar(p.list, r, if feel.down { Rgba::hex(0xA1BDE3) } else { Rgba::hex(0xC9E1FF) });
            bar(p.list, Rect { h: 1., ..r }, Rgba::hex(0x759CC8));
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14., at.y + at.h / 2., LIVE);
        }
        let f = p.font();
        name(p, f, Rect::new(at.x + 26., at.y, at.w - 34., at.h - 1.), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        let selected = feel.chosen || feel.down;
        if selected {
            bar(p.list, at, LIVE);
        }
        if feel.on {
            let r = picture.inset(-3.);
            for side in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                bar(p.list, side, LIVE);
            }
        }
        label(p, Font::Body, at, Align::Middle, if selected { PALE } else { INK }, text);
        join(p.list, from);
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        let from = p.list.cmds.len();
        for ((r, text), f) in at.iter().zip(names).zip(feel) {
            let key = match (f.on, f.down) {
                (true, true) => &a::DEPTH,
                (true, false) => &a::DARK,
                (false, true) => &a::KEY_DOWN,
                _ => &a::KEY,
            };
            lay(p.list, key, RIM, *r, PALE);
            let face = r.moved(0., f.down as u32 as f32);
            label(p, Font::Body, face, Align::Middle, if f.on { PALE } else { INK }, text);
        }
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
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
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
            bar(
                p.list,
                Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0),
                if c.low { Rgba::hex(0xFF9381) } else { Rgba::hex(0xFFE58D) },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(7., 155., 386., 80.);
        lay(p.list, &a::GLASS, RIM, r, PALE);
        let up = libm::roundf(4. * (1. - ease(t)));
        let row = |dy: f32, h: f32| Rect::new(r.x + 11., r.y + dy + up, r.w - 22., h);
        if p.large {
            return build::verse(p, &row, [ETCH, LCD], lines, t);
        }
        label(p, Font::Body, row(6., 14.), Align::Middle, ETCH, lines[0]);
        label(p, Font::Body, row(56., 14.), Align::Middle, ETCH.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 22., lines[1]);
        let c = LCD.fade(0.55 + 0.45 * t);
        if two.is_empty() {
            return label(p, f, row(27., 20.), Align::Middle, c, one);
        }
        label(p, f, row(22., 15.), Align::Middle, c, one);
        label(p, f, row(38., 15.), Align::Middle, c, &two);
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
        p.list.sprite(&a::FADER_LEFT, 8., 58., PALE, 0.);
        for i in 0..8 {
            p.list.sprite(&a::FADER_RAIL, 40. + 30. * i as f32, 58., PALE, 0.);
        }
        p.list.sprite(&a::FADER_RIGHT, 280., 58., PALE, 0.);
        for (i, r) in at.iter().enumerate() {
            let x = r.x + r.w * 0.5;
            let y = build::slider(*r, gains[i].clamp(-24, 24));
            let held = feel[i].chosen || feel[i].down;
            if on || held {
                let zero = r.y + 58.;
                bar(p.list, Rect::new(x - 1., y.min(zero), 2., (y - zero).abs()), Rgba::hex(0x66ADF4));
            }
            let knob = if held { &a::FADER_HELD } else { &a::FADER };
            put(p.list, knob, x, y, if on || held { PALE } else { RULE });
        }
        for (i, r) in at.iter().enumerate() {
            let c = if feel[i].chosen || feel[i].down {
                LIVE
            } else if on {
                LCD
            } else {
                ETCH
            };
            label(p, Font::Small, Rect::new(r.x, r.y + 115., r.w, 14.), Align::Middle, c, names[i]);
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
        const CELLS: usize = 22;
        build::behind(p.list, &a::MONITOR, 0.);
        for (j, samples) in [left, right].into_iter().enumerate() {
            let v = at.y + 5. + 41. * j as f32;
            trace(p.list, Rect::new(41., v + 5., 288., 26.), samples, 1., if j == 0 { LCD } else { LIVE });
            // Three columns per channel in the smoked window, coarse through fine.
            let lit = build::lit(levels[j], 21);
            for k in 0..lit {
                let x = 353. + 10. * (k % 3) as f32;
                let y = v + 29. - 4. * (k / 3) as f32;
                let dot = if k >= 18 { Rgba::hex(0xFFD984) } else { Rgba::hex(0x8DD7FF) };
                bar(p.list, Rect::new(x, y, 8., 3.), dot);
            }
        }
        for (i, &level) in bands.iter().enumerate() {
            let h = (4 * build::lit(level, CELLS)) as u16;
            if h > 0 {
                let bank = ft_draw::Sprite { h, ..a::ELECTRODE };
                p.list.sprite(&bank, 32. + 14. * i as f32, 218. - h as f32, PALE, 0.);
            }
        }
        for (i, &peak) in peaks.iter().enumerate() {
            let top = build::lit(peak, CELLS);
            if top > 0 {
                let x = 32. + 14. * i as f32;
                let y = 218. - 4. * top as f32;
                bar(p.list, Rect::new(x, y - 2., 11., 2.), LIVE);
                bar(p.list, Rect::new(x, y - 3., 11., 1.), Rgba::hex(0x6796BC));
            }
        }
        for (j, text) in ["L", "R"].into_iter().enumerate() {
            label(p, Font::Bold, Rect::new(18., 35. + 41. * j as f32, 16., 36.), Align::Middle, LCD, text);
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
impl Silver {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let (c, sub, mark) = if chosen { (PALE, PALE, PALE) } else { (INK, NOTE, LIVE) };
        let r = at;
        let large = r.h > 40.;
        let y = r.y + r.h * 0.5;
        let column = if large {
            let side = r.h - 12.;
            let pic = Rect::new(r.x + 10., r.y + 6., side, side);
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            bar(p.list, pic.inset(-2.), NOTE);
            bar(p.list, pic.inset(-1.), PALE);
            bar(p.list, Rect::new(r.x + 4., pic.y - 2., 4., side + 4.), Rgba::hex(0x69798D));
            sleeve(p.list, face.into(), pic);
            r.x + side + 19.
        } else {
            self.sign(p, if row.playing { Front::Plays } else { Front::Kind(row.kind) }, (r.x + 14., y), mark);
            r.x + 29.
        };
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let end = r.x + r.w - (p.letters.width(Font::Body, &right) as f32 + 16.).max(61.);
        if !chosen {
            for u in [column, end] {
                bar(p.list, Rect::new(u, r.y, 1., r.h), RULE);
            }
        }
        label(p, Font::Body, Rect::new(end + 4., r.y, r.x + r.w - end - 11., r.h), Align::Right, sub, &right);
        let line =
            Rect::new(column + 7., y - if large && !row.note.is_empty() { 21. } else { 10. }, end - column - 14., 20.);
        name(p, Font::Title, line, Align::Left, c, row.name);
        if let Some(under) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, under, mark);
        }
        if large {
            label(p, Font::Body, line.moved(0., 21.), Align::Left, sub, row.note);
        } else {
            let width = p.letters.width(Font::Title, row.name) as f32 + 12.;
            if line.w - width > 40. {
                label(p, Font::Body, Rect { x: line.x + width, w: line.w - width, ..line }, Align::Left, sub, row.note);
            }
        }
    }
}

/// PCM plotted as a connected strip. Extend each segment past the joint
/// and thicken steep slopes across x so that a transient leaves no holes.
fn trace(l: &mut List, r: Rect, samples: &[u8], gain: f32, c: Rgba) {
    let dx = r.w / samples.len().saturating_sub(1).max(1) as f32;
    let across = 0.72 / dx;
    let scale = (r.h - 2.) / 256.;
    let height = |v: u8| r.y + r.h * 0.5 + ((128. - v as f32) * gain).clamp(-128., 128.) * scale;
    let uv = ft_draw::texels(&a::BLANK);
    let mut x = r.x;
    for pair in samples.windows(2) {
        let (y, z) = (height(pair[0]), height(pair[1]));
        let (u, v) = (((z - y) * across).clamp(-0.72, 0.72), 0.66);
        let p = [(x + u - 0.4, y - v), (x + dx + u + 0.4, z - v), (x - u - 0.4, y + v), (x + dx - u + 0.4, z + v)];
        l.quad(a::BLANK.tex, Blend::Alpha, p, uv, [c; 4], [0.; 4]);
        x += dx;
    }
}

#[derive(Default)]
struct Above {
    stage: Stage,
    turn: f32,
}

impl Above {
    fn booklet(l: &mut List, face: Face, opacity: f32) {
        let Some((tex, uv)) =
            face.whole().or_else(|| matches!(face, Face::Own(_)).then(|| (a::SLEEVE.tex, ft_draw::texels(&a::SLEEVE))))
        else {
            let [top, bottom] = face.papers();
            l.shade(Rect::new(24., 65., 128., 128.), top.fade(opacity), bottom.fade(opacity), 0.);
            return;
        };
        let c = PALE.fade(opacity);
        l.quad(tex, Blend::Alpha, [(24., 65.), (152., 65.), (24., 193.), (152., 193.)], uv, [c; 4], [0.; 4]);
        // The first 40 rows above the lower edge are mirrored in the white lacquer.
        let at = [(24., 205.), (152., 205.), (24., 239.), (152., 239.)];
        let y = uv[2].1 - (uv[2].1 - uv[0].1) * 0.3125;
        let reflected = [uv[2], uv[3], (uv[0].0, y), (uv[1].0, y)];
        let (top, bottom) = (c.fade(0.42), c.fade(0.));
        l.quad(tex, Blend::Alpha, at, reflected, [top, top, bottom, bottom], [0.; 4]);
    }

    fn turntable(&self, l: &mut List) {
        // Only the print turns. The slot clips the back half. The rim, shadow
        // and spectral bands belong to the light and stay at the same angle.
        l.sprite(&a::DISC, 177., 153., PALE, 0.);
        l.clip(Some(Rect::new(180., 153., 202., 42.)));
        let xy = ft_draw::corners(&a::INK, 0., 0., self.turn, 1.).map(|(x, y)| (281. + x, 152. + y * (41. / 96.)));
        l.quad(a::INK.tex, Blend::Alpha, xy, ft_draw::texels(&a::INK), [PALE; 4], [0.; 4]);
        l.clip(None);
        l.sprite(&a::GLINT, 177., 153., PALE, 0.);
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::SILVER
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let running = self.stage.motor > 0. && !m.still();
        if running {
            self.turn += m.run() * 2.75 * ease(self.stage.motor);
            if self.turn >= core::f32::consts::TAU {
                self.turn -= core::f32::consts::TAU;
            }
        }
        running || went.moves
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        if now.state != Playing::Nothing {
            self.turntable(l);
        }
        l.sprite(&a::GLASS_NOTE, 334., 155., PALE, 0.);
        let s = &mut self.stage;
        s.title.hidden();
        let r = Rect::new(185., 41., 195., 17.);
        if now.state == Playing::Nothing {
            l.sprite(&a::TRAY, 24., 65., PALE, 0.);
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 93.0, ..r }, Align::Middle, LCD, w.not_playing);
        }
        if let Some(face) = s.before.filter(|_| s.fade < 1.) {
            Self::booklet(l, face, 1.);
        }
        if let Some(face) = s.face {
            Self::booklet(l, face, s.fade);
        }
        let mut lines = 1;
        if t.large {
            let r = Rect::new(185., 38., 195., 60.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [LCD, ETCH, ETCH], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (n, wait) = build::set_title(l, t, Font::Title, r, 17., Align::Left, LCD, now.title, s.title.since);
            s.title.drawn(wait);
            lines = n;
            let y = if lines > 1 { 76. } else { 67. };
            for (i, word) in [now.artist, now.album_name].into_iter().enumerate() {
                t.draw_in(l, Font::Body, Rect { y: y + 15. * i as f32, ..r }, Align::Left, ETCH, word);
            }
        }
        let window = if lines > 1 { Rect::new(187., 105., 190., 12.) } else { Rect::new(187., 99., 190., 18.) };
        let centre = window.y + window.h * 0.5;
        for n in 0..=10 {
            let h = if n % 5 == 0 { 3. } else { 2. };
            bar(l, Rect::new(window.x + n as f32 * 19., 120. - h, 1., h), Rgba::hex(0x7B8969));
        }
        if s.motor > 0. {
            for (samples, colour) in m.model.wave().iter().zip([Rgba::hex(0x6283B4), LIVE]) {
                trace(l, window, samples, s.motor * 1.45, colour);
            }
        } else {
            bar(l, Rect::new(window.x, centre, window.w, 1.), ETCH);
        }
        let u = window.x + window.w * build::over(&now, None);
        put(l, &a::POINTER, u, centre, PALE);
        let elapsed = words::time(now.ms);
        let duration = words::time(now.len_ms);
        let bottom = Rect { y: 119., h: 15., ..r };
        t.label(l, Font::Body, bottom, Align::Left, LCD, &elapsed);
        t.label(l, Font::Body, bottom, Align::Right, LCD, &duration);
        let ends = t.width(Font::Body, &elapsed).max(t.width(Font::Body, &duration)) as f32 + 6.;
        let format = Rect { x: r.x + ends, w: (r.w - 2. * ends).max(0.), ..bottom };
        if t.width(Font::Body, now.format) as f32 <= format.w {
            t.label(l, Font::Body, format, Align::Middle, ETCH, now.format);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Setting};
    use ft_draw::Group;
    use ft_soft::Chip;

    fn tick(scene: &mut Above, demo: &Demo, dt: f32) -> bool {
        scene.step(&Moment { model: demo, dt, time: 0., tilt: (0., 0.), depth: 1. })
    }

    #[test]
    fn rotation_follows_time_and_runs_down_to_a_full_stop() {
        let mut demo = Demo::new();
        demo.settings[Setting::Motion as usize] = 1;
        demo.state = Playing::Yes;
        let mut slow = Above::default();
        for _ in 0..60 {
            tick(&mut slow, &demo, 1. / 60.);
        }
        let mut fast = Above { stage: slow.stage.clone(), turn: slow.turn };
        for _ in 0..90 {
            assert!(tick(&mut slow, &demo, 1. / 30.));
            assert!(tick(&mut fast, &demo, 1. / 60.));
            assert!(tick(&mut fast, &demo, 1. / 60.));
        }
        assert!((slow.turn - fast.turn).abs() < 0.0001);
        demo.state = Playing::Paused;
        for _ in 0..60 {
            tick(&mut fast, &demo, 1. / 60.);
        }
        let end = fast.turn;
        for _ in 0..60 {
            assert!(!tick(&mut fast, &demo, 1. / 60.));
            assert_eq!(fast.turn, end);
        }
        demo.state = Playing::Yes;
        demo.settings[Setting::Motion as usize] = 0;
        for _ in 0..60 {
            tick(&mut fast, &demo, 1. / 60.);
            assert_eq!(fast.turn, end);
        }
    }

    #[test]
    fn fast_transients_draw_across_the_display_without_gaps() {
        let mut chip = Chip::new();
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/silver.ftg")).unwrap();
        chip.load(art::SILVER, &Group::parse(data).unwrap());
        let empty = chip.draw(&List::default(), 320, 32, 0.);
        let mut pcm = [0; 96];
        for (i, c) in pcm.iter_mut().enumerate() {
            *c = [0, 255, 127, 128, 62, 216, 54, 57][i % 8];
        }
        for (w, h) in [(190, 12), (190, 18), (288, 26)] {
            let mut list = List::default();
            trace(&mut list, Rect::new(8., 2., w as f32, h as f32), &pcm, 1., LIVE);
            let screen = chip.draw(&list, 320, 32, 0.);
            for x in 8..8 + w {
                assert!(
                    (2..2 + h).any(|y| {
                        let k = (320 * y + x) * 3;
                        screen.rgb[k..k + 3] != empty.rgb[k..k + 3]
                    }),
                    "empty column {x} at {w} x {h}"
                );
            }
        }
    }

    #[test]
    fn covered_background_saves_fill_without_changing_a_pixel() {
        let mut chip = Chip::new();
        let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/silver.ftg")).unwrap();
        assert!(data.len() <= 1_000_000);
        chip.load(art::SILVER, &Group::parse(data).unwrap());
        for rect in [Rect::new(11., 31., 296., 169.), Rect::new(110., 27., 203., 172.), Rect::new(7., 30., 125., 171.)]
        {
            let draw = |cut| {
                let mut deck = Silver::default();
                let mut list = List::default();
                deck.panel(&mut list, &a::G_LIST);
                if cut {
                    deck.behind_sheet(&mut list, rect);
                }
                lay(&mut list, &a::PLATE, RIM, rect, PALE);
                assert!(chip.missing(&list).is_empty());
                (chip.count(&list).points, chip.draw(&list, 320, 240, 0.).rgb)
            };
            let (plain, image) = draw(false);
            let (less, cut) = draw(true);
            assert!(less + 12000 < plain);
            assert!(image == cut);
        }
    }
}
