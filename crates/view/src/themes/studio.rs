// SPDX-License-Identifier: MIT
//! Studio 11
//!
//! A walnut monitor and a desk of channel strips, lit from the left.
//! The amber transport sits between two steel rocker switches.
//! Songs are names taped above the patch bay, with a solo lamp for selection.
//! The queue shows the plugged channel and the next lead.
//! The sleeve rests across the left side of the cabinet, beside two VU meters.
//! Each needle has its own velocity and follows its channel into silence.
//! Below the glass a cone works behind cloth. The tuning cursor tracks the song.
//! Search puts a sleeve by its patch label or leaves the sockets unplugged.
//! The analyzer has two traces and peak lamps. Records travel in a felt-lined case.
//! The sound is the throw of switches and the catch of their contacts.
use crate::{
    art::{self, studio as a, studio_snd as snd},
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

const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Studio>::default() as _)
}

const RED: Rgba = Rgba::hex(0x942A0F);
const PENCIL: Rgba = Rgba::hex(0x694225);
const INK: Rgba = Rgba::hex(0xFFF4DB);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xE2CDB0);
const FAINT: Rgba = Rgba::hex(0xAA9C8C);
const RULE: Rgba = Rgba::hex(0x64564A);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xFFB238);
/// Ink on the paper labels, aluminium and brass
const DYE: Rgba = Rgba::hex(0x2E1905);

/// How far the pictures of `art/studio/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [0.0; 4];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 16.0, name: [27.0, 32.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xD6AA63),
    shadow: a::SPOT,
    label: a::HOLDER,
    tag: a::HOLDER,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Studio {
    scene: Above,
}

/// Lines share the fader atlas.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0xFFFFFF), Rgba::hex(0xFFDCAE), Rgba::hex(0xFFEBC9), Rgba::hex(0xFFEACF)];
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(n), _) => l.stretch(&a::SLEEVE, r, PAPERS[n as usize % PAPERS.len()], 0.0),
        _ => {}
    }
}
/// A key of the material: at rest or pressed. Returns the place for its letters.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = feel.down && !feel.off;
    // a low key has a thin edge below, so that large letters stand on its face
    let low = r.h <= 22.;
    let key = match (down, low) {
        (true, true) => &a::LOW_DOWN,
        (true, _) => &a::KEY_DOWN,
        (_, true) => &a::LOW,
        _ => &a::KEY,
    };
    lay(l, key, RIM, r, if feel.off { Rgba::hex(0xb7a994) } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32 - low as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Studio {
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
        put(p.list, s, x, y, if f == Front::Plays { RED } else { c });
    }
}

impl Theme for Studio {
    fn name(&self) -> [&'static str; 2] {
        ["스튜디오 11", "Studio 11"]
    }
    fn group(&self) -> u16 {
        art::STUDIO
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
            Page::Search | Page::Drawer | Page::Lyrics => &a::G_KEYS,
            _ => &a::G_LIST,
        };
        p.list.blend(Blend::Solid);
        p.list.sprite(g, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let sprite = if i == now {
                &a::TAB_ON
            } else if feel[i].down {
                &a::TAB_DOWN
            } else {
                &a::TAB
            };
            p.list.sprite(sprite, r.x, 0., Rgba::WHITE, 0.);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { DYE } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 43.0, line.w, 18.0);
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
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { LIVE } else { Rgba::WHITE });
        if let Some((r, s)) = t.flag {
            lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
            label(p, Font::Title, r, Align::Middle, DYE, &s);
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
            put(p.list, button, x, y + 2.0 * f.down as u32 as f32, Rgba::WHITE);
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(p.list, sign, x, y + f.down as u32 as f32, if f.off { RULE } else { DYE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let open = value.is_none() && feel.on && !feel.down && !feel.off;
        let r = if open {
            lay(p.list, &a::DARK, RIM, at, Rgba::WHITE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if open { DYE } else { ink(Feel { on: false, ..feel }) }, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                label(p, f, one, Align::Left, INK, text);
                label(p, g, two, Align::Left, if feel.on { LIVE } else { NOTE }, v);
            }
        }
        join(p.list, from);
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        for ((r, name), feel) in at.iter().zip(names).zip(feel) {
            if !feel.on {
                self.small(p, *r, name, None, *feel);
                continue;
            }
            let from = p.list.cmds.len();
            lay(p.list, if r.h <= 22. { &a::LOW_DARK } else { &a::DARK }, RIM, *r, Rgba::WHITE);
            let r = r.inset(3.).moved(0., feel.down as u32 as f32 - 1.);
            let f = fit(p.letters, &[Font::Body, Font::Small], r.w, name);
            label(p, f, r, Align::Middle, DYE, name);
            join(p.list, from);
        }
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
        let queue = p.page == Page::Queue;
        let selected = feel.chosen || carried || feel.down;
        let shape = if queue { RowShape { sign: 13., name: [30., 32.], ..SHAPE } } else { SHAPE };
        let x = build::row(p, at, row, push, &shape);
        let (sx, sy) = x.sign;
        let tag = if selected { &a::SOLO } else { &a::PAPER };
        let start = if queue { 21.0 } else { 0.0 };
        let r = Rect::new(at.x + start, at.y, at.w - start, at.h - 1.0);
        lay(p.list, tag, RIM, r, if feel.down { NOTE } else { Rgba::WHITE });
        let faint = row.broken || row.past;
        let (c, note) = if faint { (PENCIL, PENCIL) } else { (DYE, PENCIL) };
        if queue && x.next.is_none() {
            put(p.list, if row.playing { &a::PLUG } else { &a::JACK }, sx - 2.0, sy, Rgba::WHITE);
            if row.past {
                put(p.list, &a::TICK, sx - 2.0, sy, LIVE);
            } else if row.playing {
                bar(p.list, Rect::new(at.x, sy - 2.0, 12.0, 5.0), RED);
                bar(p.list, Rect::new(at.x, sy - 1.0, 11.0, 2.0), LIVE);
            }
        } else {
            self.sign(p, x.front, x.sign, note);
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        // Keep the badge, grip and star with the row surface. This also
        // works for the floating row, which cannot be batched behind its neighbours.
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, RED);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, PENCIL);
        }
        if let Some(r) = x.next {
            bar(p.list, r, RED);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some(r) = x.next {
            label(p, Font::Body, r, Align::Middle, INK, p.words.next);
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
        bar(p.list, r, if feel.down { Rgba::hex(0x332f2b) } else { Rgba::hex(0x504335) });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { DYE } else { INK }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, DYE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if p.page == Page::Drawer {
            lay(p.list, &a::SLOT, RIM, at::MINI, Rgba::WHITE);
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
        put(p.list, s, x + dx, y + feel.down as u32 as f32, DYE);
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
        lay(p.list, picture, RIM, face, if feel.off { Rgba::hex(0xb7a994) } else { Rgba::WHITE });
        let c = if kind == KeyKind::Go && !feel.down { DYE } else { ink(feel) };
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
        build::behind(p.list, &a::ROOM, 8.0);
        let all = Rect::new(20.0, 30.0, 360.0, 180.0);

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 94., Rgba::WHITE);
                lay(p.list, &a::HOLDER, RIM, Rect::new(25., 146., 350., 58.), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(40.0, 154.0, 320.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(40.0, 178.0, 320.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                let pic = Rect::new(23., 48., 142., 142.);
                lay(p.list, &a::PAPER, RIM, pic.inset(-5.), Rgba::WHITE);
                lay(p.list, &a::HOLDER, RIM, Rect::new(171., 48., 222., 142.), Rgba::WHITE);
                put(p.list, &a::PLUG, 193., 70., Rgba::WHITE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(206., 58., 171., 124.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
                } else {
                    let r = Rect::new(206.0, 60.0, 171.0, 20.0);
                    let details = build::about(p, row);
                    // everything stands in the middle of the plate
                    let end = build::only(p, r.moved(0., -2.), 0., row.name, hit, [INK, LIVE]);
                    for (i, s) in details.iter().enumerate() {
                        label(p, Font::Body, r.moved(0.0, end + 4.0 + 17.0 * i as f32), Align::Left, NOTE, s);
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        lay(p.list, &a::HOLDER, RIM, Rect::new(16., 211., 368., 27.), Rgba::WHITE);
        label(p, Font::Body, Rect::new(20.0, 216.0, 360.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::HOLDER, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.chosen || feel.down {
            let c = if feel.on { LIVE } else { NOTE };
            for side in [
                Rect::new(picture.x - 2., picture.y - 2., picture.w + 4., 2.),
                Rect::new(picture.x - 2., picture.y + picture.h, picture.w + 4., 2.),
                Rect::new(picture.x - 2., picture.y, 2., picture.h),
                Rect::new(picture.x + picture.w, picture.y, 2., picture.h),
            ] {
                bar(p.list, side, c);
            }
        }
        label(p, Font::Body, at, Align::Middle, if feel.on { LIVE } else { INK }, text);
        join(p.list, from);
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 4.0, at.y, at.w - 8.0, at.h - 1.0);
        if text.is_empty() {
            // the details of a song are written on the plate itself
            if feel.chosen || feel.down {
                bar(p.list, r, DYE);
            }
            return join(p.list, from);
        }
        if feel.chosen || feel.down {
            cap(p.list, r, feel);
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
                lay(p.list, &a::LOW_DARK, RIM, v.at, Rgba::WHITE);
                v.at.moved(0., -1.)
            } else {
                cap(p.list, v.at, v.feel)
            };
            label(p, f, r, Align::Middle, if v.on { DYE } else { ink(v.feel) }, v.text);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let f = p.font();
        let from = p.list.cmds.len();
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
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, DYE, text);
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
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        // a sheet on the ledge of the stand, before the loudspeaker
        let r = Rect::new(10.0, 141.0, 380.0, 89.0);
        lay(p.list, &a::STAND, RIM, Rect::new(4., 138., 392., 102.), Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up + 4., r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [PENCIL, RED], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, PENCIL, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, PENCIL.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        let c = RED.fade(0.65 + 0.35 * t);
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
            lay(p.list, &a::SLOT, RIM, Rect::new(x - 2.0, r.y + 6.0, 5.0, 104.0), Rgba::WHITE);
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
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        build::behind(p.list, &a::RACK, 8.);
        let y0 = at.y + 31.;
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = y0 + 40. * j as f32;
            let mut prev = None;
            for (i, &v) in points.iter().enumerate() {
                let pos = (51. + 3. * i as f32, y + (128. - v as f32) * 0.12);
                if let Some(start) = prev {
                    stroke(p.list, start, pos, if j == 0 { LIVE } else { INK });
                }
                prev = Some(pos);
            }
            for n in 0..8 {
                let full = (levels[j] as f32 * (8. / 255.) - n as f32).clamp(0., 1.);
                let lamp = if n < 6 { LIVE } else { Rgba::hex(0xff5631) };
                bar(p.list, Rect::new(350., y + 10. - 3. * n as f32, 13., 2.), DYE.mix(lamp, full));
            }
        }
        for (i, (&band, &peak)) in bands.iter().zip(peaks).enumerate() {
            let x = 34. + 14. * i as f32;
            let count = build::lit(band, 16);
            let hold = build::lit(peak, 16);
            for j in 0..16 {
                let c = if hold == j + 1 {
                    INK
                } else if j >= count {
                    Rgba::hex(0x44362a)
                } else if j < 12 {
                    LIVE
                } else {
                    Rgba::hex(0xff4a24)
                };
                bar(p.list, Rect::new(x, 200. - 5. * j as f32, 10., 3.), c);
            }
        }
        for (i, x) in ["L", "R"].into_iter().enumerate() {
            label(p, Font::Bold, Rect::new(25., y0 - 10. + 40. * i as f32, 18., 20.), Align::Middle, INK, x);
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
impl Studio {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        lay(p.list, if chosen { &a::SOLO } else { &a::PAPER }, RIM, Rect { h: at.h - 1., ..at }, Rgba::WHITE);
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 6.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            put(p.list, if chosen { &a::PLUG } else { &a::JACK }, at.x + 15., at.y + at.h / 2., Rgba::WHITE);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, PENCIL, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: at.h.min(30.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 27.0) } else { line };
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r.moved(0., 1.), RED);
        }
        name(p, Font::Title, line, Align::Left, DYE, row.name);
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, PENCIL, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, PENCIL, row.note);
        }
    }
}

/// Two overlapping square ends, with extra width on steep portions.
fn stroke(l: &mut List, (x, y): (f32, f32), (u, v): (f32, f32), c: Rgba) {
    let s = if v >= y { 1. } else { -1. };
    let corners = [(x - 0.7, y + 0.75 * s), (u - 0.7, v + 0.75 * s), (x + 0.7, y - 0.75 * s), (u + 0.7, v - 0.75 * s)];
    let uv = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
    l.quad(a::BLANK.tex, Blend::Alpha, corners, [uv; 4], [c; 4], [0.; 4]);
}

/// A critically damped movement. Retaining velocity keeps the tip from
/// reversing instantly at each drum hit. Snap only below 1/32 pixel.
#[derive(Default, Clone, Copy)]
struct Coil {
    pos: f32,
    velocity: f32,
}
impl Coil {
    fn follow(&mut self, signal: f32, dt: f32) -> bool {
        let old = self.pos;
        let target = signal.clamp(0., 1.);
        if self.velocity == 0. && old == target {
            return false;
        }
        let rate = 27.;
        let x = old - target;
        let advance = (self.velocity + rate * x) * dt;
        let decay = libm::expf(-rate * dt);
        self.pos = target + (x + advance) * decay;
        self.velocity = (self.velocity - rate * advance) * decay;
        if (self.pos - target).abs() < 0.00025 && self.velocity.abs() < 0.004 {
            self.pos = target;
            self.velocity = 0.;
        }
        old != self.pos || self.velocity != 0.
    }
}

#[derive(Default)]
struct Above {
    stage: Stage,
    coils: [Coil; 2],
    bass: f32,
    singing: bool,
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::STUDIO
    }
    fn step(&mut self, m: &Moment) -> bool {
        let step = self.stage.step(m);
        let mut moves = step.moves;
        let (levels, bass) = if step.plays {
            let bands = m.model.bands();
            (m.model.needle(), 0.6 * bands[0] + 0.4 * bands[1])
        } else {
            ([0.; 2], 0.)
        };
        for (coil, level) in self.coils.iter_mut().zip(levels) {
            moves |= coil.follow(level, m.dt);
        }
        // the words stand before the loudspeaker
        moves |= build::swing(&mut self.bass, bass.clamp(0., 1.), m.dt, 0.045, 0.15) && !self.singing;
        moves
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 7.);
        let s = &mut self.stage;
        let r = 42.0 + 6.0 * self.bass;
        if !self.singing {
            l.stretch(&a::CONE, Rect::new(61. - r, 218. - r, 2. * r, 2. * r), Rgba::WHITE, 5.);
        }
        l.sprite(&a::CLOTH, -8., 172., Rgba::WHITE, 3.);
        for (i, dial) in [&a::DIAL_L, &a::DIAL_R].into_iter().enumerate() {
            let x = 201. + 126. * i as f32;
            l.sprite(dial, x - 56., 43., Rgba::WHITE, 5.);
            let angle = self.coils[i].pos * 1.84 - 0.92;
            // The pivot is behind the black apron. The shadow falls on the paper.
            let dx = libm::sinf(angle) * 29.;
            let dy = libm::cosf(angle) * 29.;
            for (offset, tint, z) in [(1.8, DYE.fade(0.27), 5.), (0., Rgba::hex(0x351408), 3.)] {
                l.turned(&a::NEEDLE, x + dx + offset, 109. - dy + offset, angle, 1., tint, z);
            }
            l.sprite(&a::GLASS, x - 62., 37., Rgba::WHITE, 1.);
            for n in 0..16 {
                let strength = (s.loud[i] * 16. - n as f32).clamp(0., 1.);
                let lamp = if n < 12 { LIVE } else { Rgba::hex(0xff4920) };
                bar(l, Rect::new(x - 47. + 6. * n as f32, 126., 5., 4.), DYE.mix(lamp, strength));
            }
        }
        s.title.hidden();
        let r = Rect::new(152., 143., 224., 18.);
        if now.state == Playing::Nothing {
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 70., ..r }, Align::Middle, NOTE, w.not_playing);
        }
        let pic = Rect::new(-3., 37., 123., 123.);
        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            if let Some((tex, uv)) = face.whole() {
                let p =
                    [(pic.x, pic.y), (pic.x + pic.w, pic.y), (pic.x, pic.y + pic.h), (pic.x + pic.w, pic.y + pic.h)];
                l.quad(tex, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [2.; 4]);
            } else {
                l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 2.);
            }
        }
        l.sprite(&a::JACKET, -10., 33., Rgba::WHITE, 2.);
        if self.singing {
            return;
        }
        if t.large {
            let r = Rect::new(152., 138., 224., 55.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 17., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            // both have their line; under a title on two lines they share one
            let last = Rect { y: 177., ..r };
            let alone = now.artist.is_empty() || now.album_name.is_empty();
            if lines == 1 || alone {
                let by = if now.artist.is_empty() { now.album_name } else { now.artist };
                t.label(l, Font::Body, if lines == 1 { r.moved(0., 18.) } else { last }, Align::Left, NOTE, by);
                if !alone {
                    t.label(l, Font::Body, last, Align::Left, NOTE, now.album_name);
                }
            } else {
                let [a, b] = [now.artist, now.album_name].map(|s| t.width(Font::Body, s) as f32 + 1.);
                let half = (r.w - 13.) / 2.;
                let a = a.min(half.max(r.w - 13. - b));
                t.label(l, Font::Body, Rect { w: a, ..last }, Align::Left, NOTE, now.artist);
                bar(l, Rect::new(last.x + a + 5., 186., 2., 2.), LIVE);
                let x = a + 13.;
                t.label(l, Font::Body, Rect { x: last.x + x, w: r.w - x, ..last }, Align::Left, NOTE, now.album_name);
            }
        }
        let foot = Rect { y: 203., ..r };
        t.label(l, Font::Body, foot, Align::Left, LIVE, &words::time(now.ms));
        t.label(l, Font::Body, foot, Align::Right, NOTE, &words::time(now.len_ms));
        t.label(l, Font::Body, Rect::new(205., 203., 118., 18.), Align::Middle, NOTE, now.format);
        let x = 152. + libm::roundf((now.ms as f32 / now.len_ms.max(1) as f32).min(1.) * 220.);
        // what is over glows, and a brass pointer rides on the scale
        bar(l, Rect::new(153., 201., 221., 2.), Rgba::hex(0x5c4a30));
        bar(l, Rect::new(153., 201., x - 152., 2.), LIVE);
        for i in 0..=44 {
            let (at, h) = (153. + 5. * i as f32, if i % 4 == 0 { 4. } else { 2. });
            bar(l, Rect::new(at, 201. - h, 1., h), if at <= x { LIVE } else { Rgba::hex(0xa9874f) });
        }
        bar(l, Rect::new(x - 2., 196., 7., 9.), Rgba::hex(0x1c1716));
        bar(l, Rect::new(x - 1., 197., 5., 7.), Rgba::hex(0xe0a552));
        bar(l, Rect::new(x - 1., 197., 5., 1.), Rgba::hex(0xfff0ca));
        bar(l, Rect::new(x + 1., 199., 1., 5.), DYE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn meter_retains_momentum_and_settles_at_either_frame_rate() {
        for fps in [30, 60] {
            let dt = 1. / fps as f32;
            let mut coil = Coil::default();
            assert!(coil.follow(1., dt));
            let rising = coil.pos;
            assert!(rising > 0. && rising < 0.3);
            coil.follow(0., dt);
            assert!(coil.pos > rising);
            for _ in 0..60 {
                for signal in [1., 0.] {
                    for _ in 0..fps {
                        coil.follow(signal, dt);
                        assert!((0.0..=1.).contains(&coil.pos));
                    }
                    assert_eq!(coil.pos, signal);
                    assert!(!coil.follow(signal, dt));
                }
            }
        }
    }
}
