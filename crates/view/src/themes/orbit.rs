// SPDX-License-Identifier: MIT
//! Orbit Black
//!
//! A clockwork model on black glass. At first sight a vinyl planet with a red equator.
//! A spindle carries six lamp arms, their bulbs fed by the two channels.
//! A ruby moon makes one revolution per song. The motor coasts to rest.
//! A slide clips into the easel. The front rail lights up the engraved title.
//! The same rails carry the slider's two halves and the travel of its keys.
//! Cut black touch glass over red contacts, a dial sunk into the centre.
//! A pair of red brackets sights a track through the dark list window.
//! Queue positions follow the orbit of a red satellite, past contacts go out.
//! Search slides slot into a rack. Lyrics rise in the glass of the front rail.
//! Twin pickup traces and a radial spectrum share the turntable's bearings.
use crate::{
    art::{self, orbit as a, orbit_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Orbit>::default() as _)
}

const INK: Rgba = Rgba::hex(0xFFF9F5);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xD6C9CF);
const FAINT: Rgba = Rgba::hex(0xA194A0);
const RULE: Rgba = Rgba::hex(0x493F49);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xFF7382);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFF0DC);

/// How far the pictures of `art/orbit/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [1.0, 1.0, 1.0, 2.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(238.0, 3.0, 52.0, 18.0), Rect::new(222.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 17.0, name: [30.0, 33.0], end: 12.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x211C25),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Orbit {
    scene: Above,
}

/// The white texel shares a texture with the moving parts.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the ringed planet when the sleeve is missing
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
    let down = feel.down && !feel.off;
    lay(l, if down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, if feel.off { FAINT } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

fn brackets(l: &mut List, r: Rect, t: f32) {
    let h = r.h - 3.;
    for (x, k) in [(r.x + 1., 1.), (r.x + r.w - 3., -1.)] {
        let width = 5. + 3. * t;
        bar(l, Rect::new(x, r.y + 1., 2., h), LIVE);
        for y in [r.y + 1., r.y + h - 1.] {
            bar(l, Rect::new(if k > 0. { x } else { x + 2. - width }, y, width, 2.), LIVE);
        }
    }
}

impl Orbit {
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

impl Theme for Orbit {
    fn name(&self) -> [&'static str; 2] {
        ["오빗 블랙", "Orbit Black"]
    }
    fn group(&self) -> u16 {
        art::ORBIT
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
            let s = match (i == now, feel[i].down) {
                (true, _) => &a::TAB_ON,
                (_, true) => &a::TAB_DOWN,
                _ => &a::TAB,
            };
            p.list.sprite(s, r.x, 0., Rgba::WHITE, 0.);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { INK } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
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
        for i in 0..46 {
            let x = line.x + 6.0 * i as f32;
            bar(p.list, Rect::new(x, line.y + 1., 5., 5.), RULE);
            let w = (t.knob - x).clamp(0., 5.);
            if w > 0.0 {
                bar(p.list, Rect::new(x, line.y + 1., w, 5.), LIVE);
            }
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { PALE } else { Rgba::WHITE });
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
            put(
                p.list,
                sign,
                x,
                y + f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if f.down {
                    PALE
                } else {
                    Rgba::hex(0xFF3958)
                },
            );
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
                label(p, f, r, Align::Middle, if open { PALE } else { ink(Feel { on: false, ..feel }) }, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w {
                    let top = Rect { h: 11., ..r };
                    label(p, Font::Small, top, Align::Middle, INK, text);
                    label(p, Font::Small, top.moved(0., 11.), Align::Middle, c, v);
                } else {
                    label(p, f, one, Align::Left, INK, text);
                    label(p, g, two, Align::Left, c, v);
                }
            }
        }
        join(p.list, from);
    }
    fn button(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if at.y >= 55. {
            let r = cap(p.list, at, feel).inset(3.);
            if text == p.words.throw {
                // The text cannot be read until the row is fully out. The confirmation spells it out.
                put(p.list, &a::BIN, r.x + r.w - 13., r.middle().1, LIVE);
            } else {
                label(p, Font::Small, r, Align::Middle, if feel.down { INK } else { LIVE }, text);
            }
        } else {
            self.small(p, at, text, None, feel);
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
        let r = Rect { h: at.h - 1.0, ..at };
        let queue = p.page == Page::Queue;
        if queue && at.x < PLACES.rows[0].x {
            let gap = PLACES.rows[0].x - at.x;
            let reveal = Rect::new(at.x + at.w, at.y, gap, at.h);
            p.list.clip(Some(PLACES.rows[p.large as usize]));
            bar(p.list, reveal, Rgba::hex(0x461123));
            if gap >= p.letters.width(Font::Small, p.words.remove) as f32 + 5. {
                label(p, Font::Small, reveal, Align::Middle, INK, p.words.remove);
            } else if gap > 17. {
                put(p.list, &a::BACK, reveal.middle().0, reveal.middle().1, LIVE);
            }
            p.list.clip(p.clip);
        }
        if queue {
            lay(p.list, if carried { &a::DARK } else { &a::KEY }, RIM, r.inset(1.), Rgba::WHITE);
        }
        if feel.down && !carried {
            bar(p.list, r.inset(1.), RULE);
        }
        if feel.chosen || carried {
            brackets(p.list, r, ease(feel.t));
        }
        let mut shape = SHAPE;
        if queue {
            shape.sign = 18.;
        }
        let x = build::row(p, at, row, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if queue {
            let (u, v) = x.sign;
            for i in 0..5 {
                let step = at.h / 10.;
                let dx = [4., 2., 1., 0., 0.][i];
                let d = step * i as f32;
                if d + step <= at.h / 2. - if x.front == Front::Next { 7. } else { 5. } {
                    for y in [at.y + d, at.y + at.h - d - step] {
                        bar(p.list, Rect::new(u + dx, y, 1.4, step), if row.past { FAINT } else { LIVE });
                    }
                }
            }
            if x.front != Front::Next {
                if row.playing {
                    put(p.list, &a::KNOB, u, v, Rgba::WHITE);
                } else if row.past {
                    put(p.list, &a::TICK, u, v, FAINT);
                } else {
                    put(p.list, &a::ORBIT, u, v, NOTE);
                }
            }
        } else {
            self.sign(p, x.front, x.sign, note);
            if let Some(at) = x.inside {
                self.sign(p, Front::Kind(row.kind), at, note);
            }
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
            bar(p.list, r, Rgba::hex(0x8c1025));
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
        bar(p.list, r, if feel.down { RULE } else { Rgba::hex(0x120b13) });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), Rgba::hex(0x9b142b));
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
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let (x, y) = at.middle();
        p.list.stretch(&a::EMPTY, Rect::new(x - 42., y - 50., 84., 63.), INK, 0.);
        label(p, Font::Body, Rect::new(at.x, y + 14., at.w, 16.), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(at.x, y + 31., at.w, 13.), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if p.page == Page::Drawer {
            lay(p.list, &a::PLATE, RIM, at::MINI, INK);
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
        let dx = if p.naming {
            0.
        } else {
            put(p.list, &a::LENS, 22., 44., LIVE);
            17.
        };
        let r = Rect::new(at::TYPED.x + 10.0 + dx, at::TYPED.y, at::TYPED.w - 24.0 - dx, at::TYPED.h);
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
        let all = Rect::new(20., 30., 360., 180.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 200., 84., INK);
                let width = (p.letters.width(Font::Title, typed) as f32 + 36.).clamp(66., 350.);
                let r = Rect::new(200. - width / 2., 143., width, 24.);
                brackets(p.list, r, 1.);
                name(p, Font::Title, r.inset(7.), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 173.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                let pic = Rect::new(31., 55., 128., 128.);
                lay(p.list, &a::PLATE, RIM, pic.inset(-8.), INK);
                lay(p.list, &a::PLATE, RIM, Rect::new(170., 45., 210., 148.), INK);
                for y in [72., 159.] {
                    bar(p.list, Rect::new(162., y, 14., 5.), RULE);
                    bar(p.list, Rect::new(162., y, 14., 1.), LIVE);
                }
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(181., 56., 188., 124.), 0.5, 17., &rows[0], [INK, LIVE, NOTE]);
                } else {
                    let lines = build::even(p.letters, Font::Title, row.name, 188., 3);
                    let about = build::about(p, row);
                    let y = 118. - (lines.len().min(3) * 20 + about.len() * 17) as f32 / 2.;
                    let r = Rect::new(181., y, 188., 20.);
                    for (i, line) in lines.iter().take(3).enumerate() {
                        let pos = r.moved(0., i as f32 * 20.);
                        let text = ft_text::turn::line(row.name, line.clone());
                        label(p, Font::Title, pos, Align::Left, INK, &text);
                        if let Some((a, b)) = build::under(p.letters, Font::Title, pos.w, row.name, line.clone(), hit) {
                            bar(p.list, Rect::new(pos.x + a, pos.y + 18., (b - a).max(1.), 1.), LIVE);
                        }
                    }
                    for (i, s) in about.iter().enumerate() {
                        label(
                            p,
                            Font::Body,
                            r.moved(0., lines.len().min(3) as f32 * 20. + 3. + 17. * i as f32),
                            Align::Left,
                            NOTE,
                            s,
                        );
                    }
                }
            }
            _ => {
                for x in [27., 369.] {
                    bar(
                        p.list,
                        Rect::new(x, 31., 4., (30. * rows.len() as f32).max(if rows.len() < 4 { 178. } else { 0. })),
                        LIVE,
                    );
                }
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        label(p, Font::Body, Rect::new(20.0, 216.0, 360.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        lay(p.list, &a::PLATE, RIM, r, INK.fade(t * 4.));
        if r.h > 24. {
            for x in [r.x + 2., r.x + r.w - 4.] {
                bar(p.list, Rect::new(x, r.y + 6., 2., (r.h - 12.) * t), LIVE.fade(t));
            }
        }
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on {
            brackets(p.list, picture.inset(-5.), 1.);
        }
        let f = fit(p.letters, &[Font::Body, Font::Small], at.w, text);
        label(p, f, at, Align::Middle, if feel.chosen || feel.on { LIVE } else { INK }, text);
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
        lay(p.list, &a::PLATE, RIM, r, INK);
        brackets(p.list, r.inset(1.), t);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        if core::mem::take(&mut self.scene.idle) {
            label(p, Font::Body, Rect::new(18.0, 186.0, 364.0, 50.0), Align::Middle, NOTE, p.words.not_playing);
        }
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        // This rail also crosses the full-size cover and the light wood of the drawer.
        bar(p.list, Rect::new(0., 0., 400., 23.), Rgba::hex(0x160e18).fade(0.85));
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
        let r = Rect::new(8.0, 158.0, 384.0, 80.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, LIVE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(54.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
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
            let x = r.x + 15.;
            for k in -4..=4 {
                let w = if k == 0 { 22. } else { 10. };
                bar(
                    p.list,
                    Rect::new(x - w * 0.5, r.y + 58. + 12. * k as f32, w, 1.),
                    if k == 0 { FAINT } else { RULE },
                );
            }
            bar(p.list, Rect::new(x - 2., r.y + 7., 5., 103.), Rgba::hex(0x090709));
            let y = build::slider(*r, gains[i]);
            if on {
                bar(p.list, Rect::new(x, y, 1., r.y + 109. - y), LIVE);
            }
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            let x = r.x + 15.;
            let y = build::slider(*r, gains[i]);
            put(p.list, &a::FADER, x, y, if on || held { INK } else { FAINT });
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            if held {
                brackets(p.list, Rect::new(r.x + 1., build::slider(*r, gains[i]) - 10., 28., 20.), 1.);
            }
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
        build::behind(p.list, &a::METER, 0.);
        // 24 radial contacts, bass at twelve o'clock. The peak stays out beyond its contact.
        let mut v = (0., -1.);
        for i in 0..24 {
            let at = |r: f32| (108. + r * v.0, 129. + r * v.1);
            let radius = |n: u8| 39. + n as f32 * 0.145;
            if bands[i] != 0 {
                rod(p.list, at(39.), at(radius(bands[i])), 5., LIVE);
                rod(p.list, at(39.), at(radius(bands[i])), 2., Rgba::hex(0xffb68e));
            }
            if peaks[i] != 0 {
                let r = radius(peaks[i]);
                rod(p.list, at(r), at(r + 2.5), 6., INK);
            }
            v = advance(v, 0.9659258, 0.25881904);
        }
        for (i, samples) in [left, right].into_iter().enumerate() {
            let y = 87. + i as f32 * 84.;
            let dx = 133. / samples.len().saturating_sub(1).max(1) as f32;
            let point = |index: usize, n: u8| (231. + dx * index as f32, y + (128. - n as f32) * 0.17);
            for (k, pair) in samples.windows(2).enumerate() {
                let (a, b) = (point(k, pair[0]), point(k + 1, pair[1]));
                // Extend at each join, including steep turns.
                rod(p.list, (a.0 - 0.42, a.1), (b.0 + 0.42, b.1), 2., if i == 0 { PALE } else { LIVE });
            }
            let x = 231. + levels[i] as f32 * (133. / 255.);
            bar(p.list, Rect::new(231., y + 25., x - 231., 2.), LIVE);
            put(p.list, &a::LAMP, x, y + 26., PALE);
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
impl Orbit {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let glass = Rect { h: at.h - 4.0, y: at.y + 2., ..at };
        lay(p.list, &a::PLATE, RIM, glass, INK);
        if chosen {
            brackets(p.list, glass.inset(1.), 1.);
        }
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 18.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 10.0, at.y + 9.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), NOTE);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 14.0;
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

type Point = (f32, f32);
const HUB: Point = (126., 98.);

// Consecutive points of the same projected circle, without trig at each lamp.
fn advance((x, y): Point, c: f32, s: f32) -> Point {
    (x * c - y * s, x * s + y * c)
}
fn project((x, y): Point) -> Point {
    (HUB.0 + 112. * x + 12. * y, HUB.1 - 36. * x + 35. * y)
}
fn position(fraction: f32) -> Point {
    let (s, c) = libm::sincosf(fraction * core::f32::consts::TAU);
    (HUB.0 + 82. * s, 101. - 64. * c)
}
fn rod(l: &mut List, a: Point, b: Point, width: f32, colour: Rgba) {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    let k = width / libm::sqrtf((x * x + y * y).max(0.01));
    let ends = |p: Point| [(p.0 - y * k, p.1 + x * k), (p.0 + y * k, p.1 - x * k)];
    let ([p, q], [r, s]) = (ends(a), ends(b));
    l.quad(a::WIRE.tex, Blend::Alpha, [p, q, r, s], ft_draw::texels(&a::WIRE), [colour; 4], [0.; 4]);
}
#[derive(Default)]
struct Above {
    stage: Stage,
    angle: f32,
    idle: bool,
}
impl Above {
    fn model(&self, l: &mut List, now: &Now) {
        let loaded = now.state != Playing::Nothing;
        let moon = loaded.then(|| position(build::over(now, None)));
        if !loaded {
            // The spindle's bridge between the two uprights is normally behind the record.
            bar(l, Rect::new(91., 89., 71., 17.), Rgba::hex(0x190e16));
            bar(l, Rect::new(92., 90., 69., 2.), NOTE);
            bar(l, Rect::new(92., 103., 69., 2.), Rgba::hex(0x8b2638));
            for x in [97., 155.] {
                put(l, &a::ORBIT, x, HUB.1, NOTE);
                bar(l, Rect::new(x - 2., 97., 4., 1.), NOTE);
            }
        }
        let (s, c) = libm::sincosf(self.angle);
        let mut arms = [(c, s); 6];
        for i in 1..6 {
            arms[i] = advance(arms[i - 1], 0.5, 0.8660254);
        }
        for front in [false, true] {
            if front {
                if loaded {
                    put(l, &a::DISC, HUB.0, HUB.1, Rgba::WHITE);
                    l.turned(&a::LABEL, HUB.0, HUB.1, self.angle, 1., Rgba::WHITE, 0.);
                }
                l.sprite(&a::RING, 2., 56., Rgba::WHITE, 0.);
            }
            for (i, &(x, y)) in arms.iter().enumerate() {
                let p = project((x, y));
                // The outer length stays visible while the inner rod passes the disc edge.
                let near = ease((y * 4.).clamp(0., 1.));
                if (!front && near < 1.) || (front && near > 0.) {
                    let alpha = if front { near } else { 1. };
                    rod(l, (HUB.0, HUB.1 + 1.5), (p.0, p.1 + 1.5), 2.6, Rgba::BLACK.fade(0.7 * alpha));
                    rod(l, HUB, p, 2.1, Rgba::hex(0x9c5040).fade(alpha));
                    rod(l, HUB, p, 0.85, PALE.fade(alpha));
                }
                if (y >= 0.) != front {
                    continue;
                }
                let mut dir = (x, y);
                let mut end = p;
                let power = self.stage.loud[i % 2];
                let trail = if self.stage.motor > 0. { 6 } else { 0 };
                for j in 0..trail {
                    dir = advance(dir, 0.99875027, -0.04997917);
                    let tail = project(dir);
                    let lit = (1. - j as f32 / 6.) * ease(self.stage.motor);
                    rod(l, end, tail, 2.8, PALE.mix(LIVE, j as f32 / 6.).fade(lit));
                    end = tail;
                }
                let size = 1. + 0.30 * power;
                let r = 7. * size;
                l.stretch(
                    &a::LAMP,
                    Rect::new(p.0 - r, p.1 - r, 2. * r, 2. * r),
                    LIVE.mix(PALE, 0.18 + power * 0.82),
                    0.,
                );
                let inner = 1.3 + power * 2.4;
                l.stretch(
                    &a::BULB,
                    Rect::new(p.0 - inner, p.1 - inner, 2. * inner, 2. * inner),
                    PALE.fade(0.48 + power * 0.52),
                    0.,
                );
            }
            // Let the arm pass behind the vinyl without a jump at either side.
            if let Some(moon) = moon {
                let near = ease(((moon.1 - HUB.1 + 8.) / 16.).clamp(0., 1.));
                if (front && near == 0.) || (!front && near == 1.) {
                    continue;
                }
                let alpha = if front { near } else { 1. };
                rod(l, HUB, moon, 3., Rgba::hex(0x670915).fade(alpha));
                rod(l, HUB, moon, 1.5, LIVE.fade(alpha));
                l.sprite(&a::MOON_RED, moon.0 - 11., moon.1 - 11., Rgba::WHITE.fade(alpha), 0.);
            }
        }
        put(l, &a::LAMP, HUB.0, HUB.1, INK);
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::ORBIT
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let turning = self.stage.motor > 0.;
        if turning {
            self.angle += ease(self.stage.motor) * m.dt * 0.86;
            if self.angle >= core::f32::consts::TAU {
                self.angle -= core::f32::consts::TAU;
            }
        }
        went.moves || turning
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        self.model(l, &now);
        let s = &mut self.stage;
        s.title.hidden();
        self.idle = now.state == Playing::Nothing;
        if self.idle {
            return;
        }
        let pic = Rect::new(261., 40., 128., 128.);
        for (face, k) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    let at = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(tex, Blend::Alpha, at, uv, [Rgba::WHITE.fade(k); 4], [0.; 4]);
                }
                (Face::Colours([a, b]), _) => l.shade(pic, a.fade(k), b.fade(k), 0.),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(k), 0.),
            }
        }
        if t.large {
            let r = Rect::new(20., 186., 232., 48.);
            let (_, wait) =
                build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &build::one_name(&now), s.title.since);
            s.title.drawn(wait);
            if !now.artist.is_empty() {
                let f = t.larger(Font::Body, 120., now.album_name);
                t.draw_in(l, f, Rect::new(262., 196., 120., 15.), Align::Left, NOTE, now.album_name);
            }
        } else {
            let y = if t.width(Font::Title, now.title) <= 232 { 203. } else { 193. };
            let r = Rect::new(20., y, 232., 18.);
            let (_, wait) = build::set_title(l, t, Font::Title, r, 19., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            for (i, text) in [now.artist, now.album_name].into_iter().filter(|s| !s.is_empty()).enumerate() {
                t.draw_in(l, Font::Body, Rect::new(262., 190. + 15. * i as f32, 120., 15.), Align::Left, NOTE, text);
            }
        }
        let time = words::time(now.ms);
        let stat = Rect::new(262., 221., 120., 14.);
        let w = t.width(Font::Body, &time) as f32 + 6.;
        t.draw_in(l, Font::Body, stat, Align::Left, LIVE, &time);
        t.draw_in(l, Font::Small, Rect { x: stat.x + w, w: stat.w - w, ..stat }, Align::Right, NOTE, now.format);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_loaded_song_has_vinyl_even_when_paused() {
        let mut list = List::default();
        for state in [Playing::Nothing, Playing::Paused, Playing::Yes] {
            list.clear(Rgba::BLACK);
            Above::default().model(&mut list, &Now { state, ..Now::default() });
            let corner = |v: &ft_draw::list::Vtx| {
                v.u == a::DISC.x as i16 * 16 && v.v == a::DISC.y as i16 * 16 && v.x == 62 * 16 && v.y == 34 * 16
            };
            assert_eq!(list.verts.iter().any(corner), state != Playing::Nothing);
        }
    }

    #[test]
    fn moon_clears_the_status_rail_and_closes_one_turn() {
        let start = position(0.);
        let end = position(1.);
        assert!((start.0 - end.0).abs() < 0.001 && (start.1 - end.1).abs() < 0.001);
        assert!(position(0.25).0 > HUB.0 && position(0.75).0 < HUB.0);
        for i in 0..=360 {
            let (x, y) = position(i as f32 / 360.);
            assert!((35.0..=217.0).contains(&x));
            assert!((37.0..=165.0).contains(&y));
        }
    }
    #[test]
    fn six_equal_steps_bring_the_lamps_back_to_their_sockets() {
        let mut direction = (1., 0.);
        for _ in 0..60 {
            for _ in 0..6 {
                direction = advance(direction, 0.5, 0.8660254);
            }
            let p = project(direction);
            let home = project((1., 0.));
            assert!((p.0 - home.0).abs() < 0.01 && (p.1 - home.1).abs() < 0.01);
        }
    }
}
