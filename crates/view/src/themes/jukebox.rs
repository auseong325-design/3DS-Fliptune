// SPDX-License-Identifier: MIT
//! Diner 45
//!
//! The coin-operated selector in the corner booth. The red leather roll runs under both screens.
//! A chrome arch carries two bubble tubes over a rack of singles and a picture clip.
//! The upright 45 spins in a fork. On a change the fork lowers it behind the rack.
//! The stylus tracks the song and the pumps follow the two channels.
//! The lower fascia has three cherry buttons on a band of black and cream checks.
//! Every title strip plugs into a numbered socket. Press it for the two banks of keys.
//! A lit lens and a dropped cap distinguish a choice from the press.
//! Requests go into the coin rail. Search and lyrics slide into brass holders.
//! The two pumps flank a bank of glass pipes. Peak floats sit below the arched marquee.
//! Key sounds are the return spring, the latch and the nickel striking the chute.
use crate::{
    art::{self, jukebox as a, jukebox_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch, Way},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Type};

const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Jukebox>::default() as _)
}

const INK: Rgba = Rgba::hex(0x432127);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x714037);
const FAINT: Rgba = Rgba::hex(0x886854);
const RULE: Rgba = Rgba::hex(0xE0BA8F);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xAE1733);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFADA);

/// How far the pictures of `art/jukebox/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [0.0; 4];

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
    edge: Rgba::hex(0xEFC387),
    shadow: a::SPOT,
    label: a::FRAME,
    tag: a::TAG,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Jukebox {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
// The keyboard shares the catalogue's trim. The play and settings fascias
// keep their centre last in the same draw command so a sheet can cover it.
fn fascia(l: &mut List, page: Page) {
    let g = if page == Page::Play { a::G_PLAY } else { a::G_LIST };
    l.blend(Blend::Solid);
    let keys = matches!(page, Page::Search | Page::Drawer);
    if keys || matches!(page, Page::Play | Page::Settings) {
        let (x, y, w, h) = if keys { (7, 56, 306, 143) } else { (20, 48, 280, 136) };
        let mut piece = |x, y, w, h| {
            let patch = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..g };
            l.sprite(&patch, x as f32, y as f32, Rgba::WHITE, 0.);
        };
        piece(0, 0, 320, y);
        piece(0, y + h, 320, 240 - y - h);
        piece(0, y, x, h);
        piece(x + w, y, 320 - x - w, h);
        if keys {
            bar(l, Rect::new(x as f32, y as f32, w as f32, h as f32), INK);
        } else {
            piece(x, y, w, h);
        }
    } else {
        l.sprite(&g, 0., 0., Rgba::WHITE, 0.);
    }
    l.blend(Blend::Alpha);
}

fn cover_fascia(l: &mut List, r: Rect, t: f32) {
    if t < 1. {
        return;
    }
    let Some(ft_draw::Cmd::Tris { first: 0, count, tex, blend: Blend::Solid }) = l.cmds.first_mut() else { return };
    if *count != 30 || ![a::G_PLAY.tex, a::G_LIST.tex].contains(tex) {
        return;
    }
    let opaque = r.inset(6.);
    if l.verts[24..30].iter().all(|v| opaque.has(v.x as f32 / 16., v.y as f32 / 16.)) {
        *count -= 6;
    }
}

/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0xFFF8F2), Rgba::hex(0xFFEAD6), Rgba::hex(0xEBFFFF), Rgba::hex(0xFFF0FA)];
    match (face, face.whole()) {
        (_, Some((t, uv))) if r.w >= uv[3].0 => {
            let (x, y) = (r.x + r.w, r.y + r.h);
            l.quad(t, Blend::Alpha, [(r.x, r.y), (x, r.y), (r.x, y), (x, y)], uv, [Rgba::WHITE; 4], [0.; 4]);
        }
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(n), _) => l.stretch(&a::SLEEVE, r, PAPERS[n as usize % PAPERS.len()], 0.0),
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

impl Jukebox {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK,
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_) | Kind::Genre(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => &a::DOT,
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, if f == Front::Plays { LIVE } else { c });
    }
}

impl Theme for Jukebox {
    fn name(&self) -> [&'static str; 2] {
        ["다이너 45", "Diner 45"]
    }
    fn group(&self) -> u16 {
        art::JUKEBOX
    }
    fn way(&self) -> Way {
        Way::Jukebox
    }
    fn keys_of_choice(&mut self, p: &mut Pen, at: &[Rect], names: &[&str], lit: &[Feel]) {
        p.list.sprite(&a::KEYBED, 8.0, 55.0, Rgba::WHITE, 0.0);
        for ((r, name), f) in at.iter().zip(names).zip(lit) {
            let from = p.list.cmds.len();
            let (x, y) = r.middle();
            let digits = name.as_bytes().first().is_some_and(u8::is_ascii_digit);
            let (key, tint) = if f.off {
                (&a::BANK, Rgba::hex(0xBBB19D))
            } else if f.down {
                (&a::BANK_DOWN, Rgba::WHITE)
            } else if f.chosen || f.on {
                (&a::BANK_ON, Rgba::WHITE)
            } else {
                (&a::BANK, if digits { Rgba::hex(0xC6FFF1) } else { Rgba::WHITE })
            };
            put(p.list, key, x, y, tint);
            let w = p.letters.width(Font::Bold, name) as f32;
            let c = if f.off {
                INK.fade(0.78)
            } else if f.chosen || f.down || f.on {
                LIVE
            } else {
                INK
            };
            p.letters.twice(p.list, Font::Bold, libm::floorf(x - w), y - 20.0 + 2.0 * f.down as u32 as f32, c, name);
            join(p.list, from);
        }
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
        fascia(p.list, page);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let from = p.list.cmds.len();
            let (s, c) = match (i == now, feel[i].down) {
                (true, _) => (&a::TAB_ON, PALE),
                (_, true) => (&a::TAB_DOWN, NOTE),
                _ => (&a::TAB, NOTE),
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(
                p.list,
                p.letters,
                fonts,
                Rect::new(r.x + 3.0, 2.0 + feel[i].down as u32 as f32, 58.0, 22.0),
                c,
                names[i],
            );
            join(p.list, from);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 34.0, line.w, 41.0);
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
        if t.full.w > 2.0 {
            bar(p.list, Rect { x: t.full.x + 1.0, y: t.full.y + 1.0, w: t.full.w - 1.0, h: 5.0 }, LIVE);
        }
        for i in 0..=24 {
            bar(p.list, Rect::new(line.x + 11.5 * i as f32, 69.0, 1.0, if i % 4 == 0 { 3.0 } else { 1.0 }), NOTE);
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
            put(p.list, button, x, y, Rgba::WHITE);
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(p.list, sign, x, y + f.down as u32 as f32, if f.off { RULE } else { PALE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let active = feel.on && value.is_none() && !feel.down;
        let r = if active {
            lay(p.list, &a::DARK, RIM, at, Rgba::WHITE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if active { PALE } else { ink(feel) }, text);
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
        if carried {
            bar(p.list, at.moved(1.0, 3.0), INK.fade(0.42));
        }
        let number = p.number();
        let chosen = feel.chosen || feel.down || carried;
        let strip = match (p.page == Page::Queue, chosen) {
            (true, true) => &a::REQUEST_ON,
            (true, false) => &a::REQUEST,
            (false, true) => &a::STRIP_DOWN,
            _ => &a::STRIP,
        };
        lay(p.list, strip, RIM, at, Rgba::WHITE);
        let folder = matches!(row.kind, Kind::Folder(_) | Kind::List(_));
        let shape = if number.is_some() {
            RowShape { name: [at::NUMBER + if folder { 20. } else { 4. }; 2], gap: 5., end: 6., ..SHAPE }
        } else {
            SHAPE
        };
        // the plate with the number carries the mark itself
        let playing = row.playing && number.is_none();
        let x = build::row(p, at, &Row { playing, ..*row }, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint {
            (FAINT, FAINT)
        } else if row.playing {
            (LIVE, NOTE)
        } else {
            (INK, NOTE)
        };
        if let Some(pair) = number {
            let r = Rect::new(at.x + 2.0, at.y + 1.0, at::NUMBER - 3.0, at.h - 4.0);
            lay(p.list, &a::SOCKET, RIM, Rect { y: r.y - 1., h: r.h + 2., ..r }, Rgba::WHITE);
            if chosen || row.playing {
                bar(p.list, r.inset(1.0), LIVE);
            }
            let address = core::str::from_utf8(&pair).unwrap_or_default();
            label(p, Font::Bold, Rect { w: r.w - 6.0, ..r }, Align::Middle, PALE, address);
            if folder {
                put(p.list, &a::K_FOLDER, at.x + at::NUMBER + 9., x.sign.1, note);
            }
            let (xx, yy) = (r.x + r.w - 6.0, x.sign.1 - 1.0);
            if row.playing {
                put(p.list, &a::PLAYS, xx, yy, PALE);
            } else {
                p.list.stretch(
                    &a::BULB,
                    Rect::new(xx - 2.5, yy - 2.5, 5., 5.),
                    if chosen { Rgba::WHITE } else { FAINT },
                    0.0,
                );
            }
        } else if p.page == Page::Queue && !matches!(x.front, Front::Next | Front::Heard) {
            put(p.list, if row.playing { &a::COIN_ON } else { &a::COIN }, x.sign.0, x.sign.1 - 1.0, Rgba::WHITE);
        } else {
            self.sign(p, x.front, x.sign, note);
        }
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
            let ticket = Rect { y: r.y - 3.0, h: 18., ..r };
            lay(p.list, &a::DARK, RIM, ticket, Rgba::WHITE);
            label(p, Font::Body, r.moved(0., -1.), Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::PULL, x, y - 1., Rgba::WHITE);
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
        bar(p.list, r, if feel.down { NOTE } else { INK });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { PALE } else { RULE }, s);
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
        put(p.list, s, x + dx, y + feel.down as u32 as f32, PALE);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, m.font, m.title, Align::Left, INK, now.title);
        label(p, Font::Body, m.time, Align::Left, NOTE, &m.at);
        bar(p.list, m.line, FAINT);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down || feel.on {
            lay(p.list, &a::STRIP_DOWN, RIM, at, Rgba::WHITE);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::NOTE, at.x + 10.0, at.y + at.h / 2.0, LIVE);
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
        let left = if p.naming {
            10.0
        } else {
            put(p.list, &a::LENS, 22.0, 44.0, LIVE);
            27.0
        };
        let r = Rect::new(at::TYPED.x + left, at::TYPED.y, at::TYPED.w - left - 14.0, at::TYPED.h);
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
        let all = Rect::new(23.0, 30.0, 354.0, 180.0);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 200., 80., Rgba::WHITE);
                let width = (p.letters.width(Font::Title, typed) as f32 + 34.).clamp(172., 374.);
                let at = Rect::new(200. - width / 2., 130., width, 65.);
                lay(p.list, &a::FRAME, RIM, at, Rgba::WHITE);
                label(p, Font::Title, Rect { y: 139., h: 21., ..at.inset(12.) }, Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect { y: 164., h: 18., ..at.inset(12.) }, Align::Middle, NOTE, text);
            }
            [(row, hit)] => self.single(p, row, hit),
            _ => {
                let all = answer_rack(all, rows.len());
                for x in [all.x - 12., all.x + all.w - 2.] {
                    lay(p.list, &a::PIN, RIM, Rect::new(x, all.y, 14., all.h), Rgba::WHITE);
                }
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    bar(p.list, Rect::new(at.x, at.y + at.h - 2., at.w, 2.), INK);
                    self.answer(p, Rect { h: at.h - 2., ..at }, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        lay(p.list, &a::DARK, RIM, Rect::new(38.0, 214.0, 324.0, 25.0), Rgba::WHITE);
        label(p, Font::Body, Rect::new(44.0, 216.0, 312.0, 18.0), Align::Middle, PALE, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        let there = p.list.place(r);
        cover_fascia(p.list, there, t);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::STRIP_DOWN }, RIM, r, Rgba::WHITE);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = p.font();
        name(p, f, Rect::new(at.x + 26.0, at.y, at.w - 34.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        // Include the print and its shadow in this cell. Neither can touch the previous caption.
        let end = p.list.cmds.len();
        let from = if matches!(p.list.cmds.last(), Some(ft_draw::Cmd::Tris { tex, .. }) if *tex == art::thumbs::ALL) {
            end.saturating_sub(2)
        } else {
            end
        };
        if feel.on {
            let r = picture.inset(-3.0);
            for side in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                bar(p.list, side, LIVE);
            }
        }
        if feel.down || feel.chosen {
            bar(p.list, at, RULE);
        }
        label(p, Font::Body, at, Align::Middle, if feel.on { LIVE } else { INK }, text);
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
                if c.low { Rgba::hex(0xFFDA58) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 160.0, 380.0, 70.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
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
        for (i, r) in at.iter().enumerate() {
            let x = r.x + r.w / 2.0;
            for j in -4..=4 {
                let w = if j == 0 { 22.0 } else { 12.0 };
                bar(p.list, Rect::new(x - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0), FAINT);
            }
            bar(p.list, Rect::new(x - 2.0, r.y + 6.0, 5.0, 104.0), INK);
            bar(p.list, Rect::new(x - 1.0, r.y + 7.0, 1.0, 102.0), NOTE);
            let held = feel[i].chosen || feel[i].down;
            put(p.list, &a::FADER, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { RULE });
            if held {
                bar(p.list, Rect::new(x - 10.0, build::slider(*r, gains[i]) - 1.0, 21.0, 2.0), PALE);
            }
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
        build::behind(p.list, &a::ORGAN, 0.);
        for (j, &level) in levels.iter().enumerate() {
            let x = [24., 376.][j];
            if level > 0 {
                let h = level as f32 * (70. / 255.);
                p.list.stretch(&a::LEVEL, Rect::new(x - 11., 150. - h, 22., h), Rgba::WHITE, 0.);
                if let Some(y) = float_centre(h) {
                    put(p.list, &a::BEAD, x, y, Rgba::WHITE);
                }
            }
        }
        for i in 0..24 {
            let x = 50.5 + 13. * i as f32;
            let high = 64.;
            let k = bands[i] as f32 / 255.;
            let peak = peaks[i] as f32 / 255.;
            if k > 0. {
                let h = k * high;
                p.list.stretch(&a::PIPE, Rect::new(x - 4.5, 147. - h, 9., h), Rgba::WHITE, 0.);
                put(p.list, &a::BULB, x + 0.5, bulb_height(i), Rgba::WHITE.fade(k * k));
            }
            if peak > 0. {
                let y = 144. - peak * (high - 3.);
                bar(p.list, Rect::new(x - 4.5, y, 9., 3.), LIVE);
                bar(p.list, Rect::new(x - 4.5, y, 9., 1.), PALE);
            }
        }
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = 182. + j as f32 * 30.;
            trace(p.list, y, points, [Rgba::hex(0x89EED3), PALE][j]);
        }
        for (j, letter) in ["L", "R"].into_iter().enumerate() {
            label(p, Font::Bold, Rect::new(16., 172. + 30. * j as f32, 18., 20.), Align::Middle, PALE, letter);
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
impl Jukebox {
    // Open one leaf of the rack. The pin runs between a full-size print and
    // two sprung title slips. Their height depends on what the file supplied.
    fn single(&self, p: &mut Pen, row: &Row, hit: &Option<Range<usize>>) {
        let pic = Rect::new(20., 46., 144., 144.);
        lay(p.list, &a::FRAME, RIM, pic.inset(-9.), Rgba::WHITE);
        let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
        sleeve(p.list, face.into(), pic);
        for y in [42., 186.] {
            put(p.list, &a::CLIP, 92., y + 2., Rgba::WHITE);
        }
        let (f, step, lines) = build::only_lines(p.letters, 184., 66., row.name);
        let info = build::about(p, row);
        let h = step * lines.len().max(1) as f32 + 17.;
        let extra = if info.is_empty() { 0. } else { 22. * info.len() as f32 + 12. };
        let top = 118. - (h + extra) / 2.;
        let shade = INK.fade(0.62);
        bar(p.list, Rect::new(388., top + 3., 2., h + extra - 3.), shade);
        bar(p.list, Rect::new(180., top + h + extra, 210., 3.), shade);
        let field = Rect::new(178., top, 210., h);
        lay(p.list, &a::STRIP_DOWN, RIM, field, Rgba::WHITE);
        for (j, range) in lines.into_iter().enumerate() {
            let r = Rect::new(192., top + 7. + j as f32 * step, 184., 18.);
            let part = ft_text::turn::line(row.name, range.clone());
            label(p, f, r, Align::Left, INK, &part);
            if let Some((from, to)) = build::under(p.letters, f, r.w, row.name, range, hit) {
                bar(p.list, Rect::new(r.x + from, r.y + step - 2., (to - from - 1.).max(1.), 1.), LIVE);
            }
        }
        if !info.is_empty() {
            let lower = Rect { y: top + h + 2., h: extra - 2., ..field };
            lay(p.list, &a::STRIP, RIM, lower, Rgba::WHITE);
            let small = if f == Font::Body { f } else { build::one_size(p.letters, 184., &info) };
            for (j, text) in info.iter().enumerate() {
                let r = Rect::new(192., lower.y + 5. + 22. * j as f32, 184., 20.);
                if j > 0 {
                    bar(p.list, Rect { y: r.y - 2., h: 1., ..r }, RULE);
                }
                label(p, small, r, Align::Left, NOTE, text);
            }
        }
        lay(p.list, &a::PIN, RIM, Rect::new(168., 36., 14., 164.), Rgba::WHITE);
    }

    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        lay(p.list, if chosen { &a::STRIP_DOWN } else { &a::STRIP }, RIM, at, Rgba::WHITE);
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

// Four or five matches need shorter rails than a full page.
fn answer_rack(all: Rect, count: usize) -> Rect {
    let h = if count > 3 { (count as f32 * 30.).min(all.h) } else { all.h };
    Rect { y: all.y + (all.h - h) * 0.5, h, ..all }
}

// Only the lamps follow the arch. Every pipe has the same zero and scale.
fn bulb_height(index: usize) -> f32 {
    let t = (index as f32 - 11.5) * (1. / 11.5);
    45. + libm::roundf(25. * t * t)
}

fn float_centre(height: f32) -> Option<f32> {
    (height >= 14.).then(|| libm::ceilf(150. - height) + 7.)
}

// Sweep a square nib along each segment. The leading corners change at a
// crest or valley, so fill the joint there as well.
fn trace(l: &mut List, centre: f32, points: &[u8], ink: Rgba) {
    let y = |v: u8| centre + (128. - v as f32) * (8. / 128.);
    let step = 330. / points.len().saturating_sub(1).max(1) as f32;
    let uv = [(a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.); 4];
    for (i, pair) in points.windows(2).enumerate() {
        let x = 44. + i as f32 * step;
        let (a, b) = (y(pair[0]), y(pair[1]));
        let dx = if a < b { 0.7 } else { -0.7 };
        let q = [(x + dx, a - 0.7), (x + step + dx, b - 0.7), (x - dx, a + 0.7), (x + step - dx, b + 0.7)];
        l.quad(a::BLANK.tex, Blend::Alpha, q, uv, [ink; 4], [0.; 4]);
        if points.get(i + 2).is_some_and(|&n| (a < b) != (b < y(n))) {
            bar(l, Rect::new(x + step - 0.7, b - 0.7, 1.4, 1.4), ink);
        }
    }
}

/// The fork slides down behind the magazine before the next side comes up.
#[derive(Default)]
struct Above {
    stage: Stage,
    angle: f32,
    bubbles: [f32; 2],
    change: f32,
    progress: f32,
    singing: bool,
    label: usize,
    incoming: usize,
}

// The pickup clears the record before the fork descends. It stays parked until
// the new single has reached the spindle.
fn change_pose(phase: f32) -> (f32, f32) {
    let t = phase.min(1.0 - phase);
    let lift = ease((t / 0.13).clamp(0., 1.));
    let u = ((t - 0.13) / 0.32).clamp(0., 1.);
    (132.0 * u * u * (3. - 2. * u), lift)
}

fn exchange(remaining: f32) -> f32 {
    // A second skip reverses the fork at its present height.
    remaining.max(1. - remaining)
}

fn pickup(progress: f32, parked: f32) -> f32 {
    let tracking = 0.18 + 0.49 * progress;
    tracking * (1. - parked) - 0.30 * parked
}

// Keep the beads between the collars, even at their full diameter.
fn bead(pump: f32, j: usize, i: usize) -> (Rect, f32) {
    let rise = (pump + j as f32 * 24.0 + [0.0, 13.0, 30.0, 39.0, 46.0, 66.0][i]) % 80.0;
    let x = [24.0, 376.0][j] + [-2.0, 3.0, 0.0, 4.0, -3.0, 2.0][i];
    let d = [12.0, 6.0, 10.0, 4.0, 7.0, 8.0][i];
    let at = Rect::new(x - d * 0.5, 185.0 - 0.875 * rise - d * 0.5, d, d);
    (at, (rise.min(80.0 - rise) * 0.2).min(1.0))
}

impl Above {
    fn drive(&mut self, dt: f32) {
        if dt > 0.0 {
            // 45 rpm. Keep the phase local even on a long playlist.
            self.angle = (self.angle + dt * 0.75 * core::f32::consts::TAU) % core::f32::consts::TAU;
            for (height, level) in self.bubbles.iter_mut().zip(self.stage.loud) {
                *height = (*height + dt * (18.0 + level * 46.0)) % 80.0;
            }
        }
    }

    fn player(&self, l: &mut List, now: &Now) {
        let loaded = now.state != Playing::Nothing;
        let (travel, lifted) = change_pose(self.change);
        let (x, y) = (118.0, 106.0 + travel);
        l.clip(Some(Rect::new(38.0, 32.0, 180.0, 134.0)));
        if loaded {
            l.stretch(&a::CAST, Rect::new(x - 60., y - 55., 136., 136.), Rgba::hex(0x100D19).fade(0.75), 0.);
            l.sprite(&a::VINYL, x - 62., y - 60., Rgba::hex(0x503038), 0.);
            let c = Rgba::hex([0xFF8C99, 0xA4FFEF, 0xFFE79A, 0xFF7590][self.label]);
            l.turned(&a::VINYL, x, y, self.angle, 1.0, c, 0.0);
            l.sprite(&a::SHEEN, x - 63.0, y - 63.0, Rgba::WHITE, 0.0);
            l.sprite(&a::FORK, x - 61., y - 8., Rgba::BLACK.fade(0.57), 0.);
            l.sprite(&a::FORK, x - 64.0, y - 12.0, Rgba::WHITE, 0.0);
        }
        let arm = pickup(self.progress, if loaded { lifted } else { 1. });
        l.turned(&a::PICKUP, 195.0, 77.0, arm, 1.0, Rgba::BLACK.fade(0.49), 0.0);
        l.turned(&a::PICKUP, 191.0, 71.0, arm, 1.0, Rgba::WHITE, 0.0);
        l.clip(None);
        l.sprite(&a::MAGAZINE, 55.0, 136.0, Rgba::WHITE, 0.0);
        let chase = self.angle * (9.0 / core::f32::consts::TAU);
        for i in 0..9 {
            let d = (i as f32 - chase).abs();
            let k = (1.0 - d.min(9.0 - d) * 0.65).max(0.0);
            if k > 0.0 {
                put(l, &a::BULB, 142.0 + i as f32 * 14.0, 30.0, Rgba::WHITE.fade(k));
            }
        }
        for (j, pump) in self.bubbles.iter().enumerate() {
            for i in 0..6 {
                let (at, alpha) = bead(*pump, j, i);
                l.stretch(&a::BEAD, at, Rgba::WHITE.fade(alpha), 0.0);
            }
        }
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::JUKEBOX
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        if m.still() || self.stage.face.is_none() {
            self.change = 0.0;
        } else if went.new && !went.first && went.plays {
            self.change = exchange(self.change);
        }
        if went.new {
            self.incoming = m.model.now().id as usize % 4;
        }
        let changing = self.change > 0.0;
        self.change = (self.change - m.run() / 0.86).max(0.0);
        if self.change <= 0.5 {
            self.label = self.incoming;
            self.progress = build::over(&m.model.now(), None);
        }
        let dt = m.run() * ease(self.stage.motor);
        self.drive(dt);
        went.moves || changing || dt > 0.0
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.0);
        self.player(l, &now);
        let pic = Rect::new(224.0, 53.0, 112.0, 112.0);
        let s = &mut self.stage;
        // No record leaves the cabinet's coin return visible under the clip.
        for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            let tint = Rgba::WHITE.fade(c);
            match (face, face.whole()) {
                (_, Some((tex, uv))) => l.quad(
                    tex,
                    Blend::Alpha,
                    [(224., 53.), (336., 53.), (224., 165.), (336., 165.)],
                    uv,
                    [tint; 4],
                    [0.0; 4],
                ),
                (Face::Colours([a, b]), _) => l.shade(pic, a.fade(c), b.fade(c), 0.0),
                _ => l.stretch(&a::SLEEVE, pic, tint, 0.0),
            }
        }
        for x in [227., 303.] {
            l.sprite(&a::CLIP, x, 161., Rgba::WHITE, 0.);
        }
        s.title.hidden();
        if self.singing {
            return;
        }
        if now.state == Playing::Nothing {
            let w = m.model.words();
            return t.label(l, Font::Body, Rect::new(50., 176., 300., 44.), Align::Middle, INK, w.not_playing);
        }
        let r = Rect::new(51., 181., 212., 18.);
        if t.large {
            let r = Rect::new(51., 178., 212., 40.);
            let (_, wait) =
                build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &build::one_name(&now), s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 18., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            if lines == 1 {
                let meta = if now.artist.is_empty() { now.album_name } else { now.artist };
                t.draw_in(l, Font::Body, Rect { y: 202., ..r }, Align::Left, NOTE, meta);
            }
        }
        bar(l, Rect::new(267., 180., 1., 36.), RULE);
        t.draw_in(l, Font::Title, Rect::new(272., 181., 76., 18.), Align::Right, LIVE, &words::time(now.ms));
        t.draw_in(l, Font::Body, Rect::new(272., 202., 76., 16.), Align::Right, NOTE, now.format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_large_search_print_needs_one_pass() {
        let mut l = List::default();
        sleeve(&mut l, Face::Small(ft_draw::Tex::COVER), Rect::new(20., 46., 144., 144.));
        assert_eq!(l.verts.len(), 6);
    }

    #[test]
    fn the_empty_or_parked_cabinet_stops_asking_for_frames() {
        for (state, motion) in [(Playing::Nothing, 1), (Playing::Paused, 1), (Playing::Yes, 0)] {
            let mut demo = crate::demo::Demo::new();
            let mut player = Above::default();
            let tick = |player: &mut Above, model: &crate::demo::Demo| {
                player.step(&Moment { model, dt: 0.016, time: 0., tilt: (0., 0.), depth: 0. })
            };
            demo.settings[crate::Setting::Motion as usize] = 1;
            for _ in 0..60 {
                tick(&mut player, &demo);
            }
            demo.state = state;
            demo.settings[crate::Setting::Motion as usize] = motion;
            for _ in 0..60 {
                tick(&mut player, &demo);
            }
            let at = (player.angle, player.bubbles, player.change, player.progress);
            for _ in 0..600 {
                assert!(!tick(&mut player, &demo));
            }
            assert_eq!(at, (player.angle, player.bubbles, player.change, player.progress));
        }
    }

    #[test]
    fn keep_the_fascia_until_an_opaque_sheet_covers_its_centre() {
        let full = Rect::new(10., 28., 300., 174.);
        let count = |l: &List| match l.cmds[0] {
            ft_draw::Cmd::Tris { count, .. } => count,
            _ => unreachable!(),
        };
        for page in [Page::Play, Page::Settings, Page::Search, Page::Queue] {
            let mut l = List::default();
            fascia(&mut l, page);
            let before = count(&l);
            cover_fascia(&mut l, full, 0.95);
            assert_eq!(count(&l), before);
            cover_fascia(&mut l, full.moved(40., 0.), 1.);
            assert_eq!(count(&l), before);
            cover_fascia(&mut l, full, 1.);
            assert_eq!(count(&l), if matches!(page, Page::Play | Page::Settings) { 24 } else { before });
        }
    }

    #[test]
    fn selection_rack_ends_at_the_last_leaf() {
        for n in 2..=6 {
            let rack = answer_rack(Rect::new(23., 30., 354., 180.), n);
            let last = build::found(rack, n, 30.).last().unwrap();
            assert_eq!(last.y + last.h, rack.y + rack.h);
            assert_eq!(rack.middle().1, 120.);
        }
    }

    #[test]
    fn the_two_halves_of_the_arch_follow_the_glass() {
        for i in 0..12 {
            assert_eq!(bulb_height(i), bulb_height(23 - i));
            assert!((45.0..=70.0).contains(&bulb_height(i)));
            assert!(bulb_height(i) >= bulb_height(i + 1));
        }
        for level in 0..=255 {
            let h = level as f32 * (70. / 255.);
            if let Some(y) = float_centre(h) {
                assert!(y - 7. >= 150. - h && y + 7. <= 150.);
            } else {
                assert!(h < 14.);
            }
        }
    }

    #[test]
    fn traces_accept_silence_and_full_scale_reversals() {
        let mut l = List::default();
        for input in [&[][..], &[0][..], &[255, 0, 255, 255, 0][..]] {
            trace(&mut l, 182., input, PALE);
        }
        assert!(!l.verts.is_empty());
    }

    #[test]
    fn fork_hides_the_whole_side_before_reversing() {
        let (mut down, mut last) = (true, 0.0);
        for step in 0..=100 {
            let phase = step as f32 / 100.0;
            let (travel, lift) = change_pose(phase);
            assert!(travel == 0.0 || lift == 1.0);
            assert!((0.0..=132.0).contains(&travel));
            if step > 50 {
                down = false;
            }
            assert!(if down { travel >= last } else { travel <= last });
            if (45..=55).contains(&step) {
                assert!(106.0 + travel - 63.0 > 166.0);
            }
            last = travel;
        }
        assert_eq!(last, 0.0);
        assert_eq!(change_pose(0.0), (0., 0.));
        assert_eq!(change_pose(1.0), (0., 0.));
    }

    #[test]
    fn another_skip_does_not_teleport_the_fork() {
        for step in 0..=100 {
            let phase = step as f32 / 100.;
            let (y, arm) = change_pose(phase);
            let (next_y, next_arm) = change_pose(exchange(phase));
            assert!((y - next_y).abs() < 0.001 && (arm - next_arm).abs() < 0.001);
        }
        assert!(change_pose(0.25).0 < 65.);
        assert!(change_pose(0.35).0 > 90.);
    }

    #[test]
    fn stylus_tracks_the_cut_and_clears_the_rim_at_rest() {
        let radius = |arm| {
            let (s, c) = libm::sincosf(arm);
            libm::hypotf(73. - 14. * c - 61. * s, -35. - 14. * s + 61. * c)
        };
        let mut last = 61.;
        for step in 0..=100 {
            let r = radius(pickup(step as f32 / 100., 0.));
            assert!(r < last && r > 22.);
            last = r;
        }
        assert!(radius(pickup(0., 1.)) > 61.);
    }

    #[test]
    fn beads_never_cross_the_brass_collars() {
        for pump in 0..=800 {
            for j in 0..2 {
                for i in 0..6 {
                    let (at, alpha) = bead(pump as f32 / 10., j, i);
                    assert!(at.y >= 108. && at.y + at.h <= 192.);
                    assert!((0.0..=1.0).contains(&alpha));
                }
            }
        }
    }

    #[test]
    fn forty_five_rpm_at_two_frame_rates_and_stopped() {
        for fps in [30, 60] {
            let mut player = Above::default();
            player.stage.loud = [1., 0.];
            for _ in 0..fps {
                player.drive(1.0 / fps as f32);
            }
            assert!((player.angle - core::f32::consts::TAU * 0.75).abs() < 0.0001);
            assert!((player.bubbles[0] - 64.).abs() < 0.001);
            assert!((player.bubbles[1] - 18.).abs() < 0.001);
            let at = (player.angle, player.bubbles);
            player.drive(0.0);
            assert_eq!(at, (player.angle, player.bubbles));
        }
    }
}
