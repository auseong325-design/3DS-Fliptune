// SPDX-License-Identifier: MIT
//! Wheel Classic
//! Clear resin over a warm white face with a rolled steel back.
//! The upper LCD goes to the edges of its gasket, with the lead crossing its lower corner.
//! Tilt the cover over its reflection. A tiny print of the player stands in for missing covers.
//! Two ladders follow the channels. A travelling light runs inside the elapsed track.
//! The wheel sits flush in a deep circular cut with its own sprung centre.
//! Turning advances an eight-line LCD menu, with the initial magnified in a wheel hub.
//! Each white transport key seats separately in a polished recess.
//! Queue entries show the direction of play. Search and settings use the same inverse bar.
//! The sound page pairs scope traces with stepped LCD meters. Records live in white paperboard.
//! A dry dome click under the wheel, a lighter tick under each key.
use crate::{
    art::{self, wheel as a, wheel_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Shelf, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch, Way},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Wheel>::default() as _)
}

const INK: Rgba = Rgba::hex(0x121D2A);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x36495D);
const FAINT: Rgba = Rgba::hex(0x657384);
const RULE: Rgba = Rgba::hex(0xC5D1DD);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x10589E);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// How far the pictures of `art/wheel/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 32.0], end: 8.0, gap: 8.0, star: 11.0, note_right: true };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xD8DBDE),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Wheel {
    scene: Above,
    seek_hub: Option<(f32, f32)>,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(_), _) => l.stretch(&a::SLEEVE, r, PALE, 0.0),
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

fn inverse(l: &mut List, r: Rect, held: bool) {
    let top = if held { LIVE } else { Rgba::hex(0x2a79c3) };
    l.shade(r, top, if held { Rgba::hex(0x092655) } else { Rgba::hex(0x07468c) }, 0.);
    l.rect(Rect { h: 1., ..r }, PALE.fade(0.19), 0.);
}

fn groove(l: &mut List, r: Rect, progress: f32) {
    l.shade(r, FAINT, RULE, 0.);
    l.rect(Rect { h: 1., ..r }, NOTE, 0.);
    let w = libm::roundf(progress * r.w);
    if w > 0. {
        l.shade(Rect { w, ..r }, Rgba::hex(0x58aff6), LIVE, 0.);
    }
}

impl Wheel {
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
        put(
            p.list,
            s,
            x,
            y,
            if c != PALE && matches!(f, Front::Plays | Front::Kind(Kind::Song(_))) { LIVE } else { c },
        );
    }
}

impl Theme for Wheel {
    fn way(&self) -> Way {
        Way::Wheel
    }
    fn name(&self) -> [&'static str; 2] {
        ["휠 클래식", "Wheel Classic"]
    }
    fn group(&self) -> u16 {
        art::WHEEL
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
            Page::Wheel => &a::G_WHEEL,
            Page::Search | Page::Drawer => &a::G_KEYS,
            _ => &a::G_LIST,
        };
        p.list.blend(Blend::Solid);
        // Tabs are opaque. Keep the centre last so an open sheet can skip it.
        for (x, y, w, h) in
            [(0, 28, 320, 16), (0, 180, 320, 60), (0, 44, 20, 136), (300, 44, 20, 136), (20, 44, 280, 136)]
        {
            let part = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
            p.list.sprite(&part, x as f32, y as f32, PALE, 0.);
        }
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = match (i == now, feel[i].down) {
                (_, true) => &a::TAB_DOWN,
                (true, _) => &a::TAB_ON,
                _ => &a::TAB,
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if feel[i].down || i == now { PALE } else { INK };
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
        groove(p.list, line, build::over(now, grab));
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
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
            put(
                p.list,
                sign,
                x,
                y + f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if f.down || f.chosen {
                    LIVE
                } else {
                    NOTE
                },
            );
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = if feel.on && !feel.down && value.is_none() {
            lay(p.list, &a::DARK, RIM, at, PALE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, if feel.on && !feel.down { PALE } else { ink(feel) }, text);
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
        p.list.shade(Rect::new(9., 31., 302., 23.), PALE, RULE, 0.);
        bar(p.list, Rect::new(9., 54., 302., 1.), FAINT);
        // An editable playlist can have a third button before All.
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
        let selected = feel.chosen || feel.down;
        if carried {
            bar(p.list, at.moved(1., 3.), INK.fade(0.36));
        }
        if selected {
            inverse(p.list, at, feel.down);
        }
        let x = build::row(p, at, row, push, &SHAPE);
        let (c, note) = if selected {
            (PALE, PALE)
        } else if row.broken || row.past {
            (FAINT, FAINT)
        } else if row.playing {
            (LIVE, LIVE)
        } else {
            (INK, NOTE)
        };
        self.sign(p, x.front, x.sign, note);
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, if selected { PALE } else { LIVE });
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
        bar(p.list, r, if feel.down { Rgba::hex(0xaecae4) } else { RULE });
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
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        // The mini player receives the live seek target, even while the model
        // still reports the position from before the finger moved.
        if p.page == Page::Wheel {
            if let Some((x, y)) = self.seek_hub.take() {
                put(p.list, &a::KNOB, x + libm::roundf(36. * build::over(now, None)) - 18., y, PALE);
            }
        }
        if matches!(p.page, Page::Search | Page::Drawer) {
            p.list.shade(Rect::new(7., 202., 306., 35.), PALE, RULE, 0.);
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
        let start = p.list.cmds.len();
        bar(p.list, m.line, FAINT);
        if m.full.w > 0. {
            bar(p.list, m.full, LIVE);
        }
        join(p.list, start);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down {
            bar(p.list, at, RULE);
        }
        if feel.on {
            bar(p.list, at, if feel.down { INK } else { LIVE });
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::PLAYS, at.x + 10.0, at.y + at.h / 2.0, PALE);
        }
        let f = if p.large { Font::Title } else { Font::Body };
        let r = Rect::new(at.x + 20.0, at.y, at.w - 28.0, at.h);
        name(p, f, r, Align::Left, if feel.on { PALE } else { NOTE }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let (face, r, f) = build::key(p, at, text, kind, feel);
        let picture = match (kind, feel.down) {
            (_, true) => &a::KEY_DOWN,
            (KeyKind::Go, _) => &a::DARK,
            _ => &a::KEY,
        };
        let tint = match kind {
            _ if feel.off => RULE,
            KeyKind::Mode | KeyKind::Back => Rgba::hex(0xd7e4f0),
            _ => PALE,
        };
        lay(p.list, picture, RIM, face, tint);
        bar(
            p.list,
            Rect::new(face.x + 1., face.y + face.h - 2., face.w - 2., 1.),
            if kind == KeyKind::Go { LIVE } else { NOTE },
        );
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
        build::behind(p.list, &a::WALL, 0.);
        let all = Rect::new(24., 28., 344., 168.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 196., 79., PALE);
                label(p, Font::Title, Rect::new(30., 111., 332., 20.), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30., 139., 332., 16.), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                album(p.list, face.into(), 1.);
                let details = build::about(p, row);
                // A single entry opens out into the player's full-height song information.
                let lines = build::even(p.letters, Font::Title, row.name, 178., 3);
                let count = match lines.last() {
                    Some(r) if p.letters.width(Font::Title, &row.name[r.clone()]) <= 178 => lines.len(),
                    _ => 1,
                };
                let h = 9. + 20. * count as f32;
                let step = if count == 3 { 23. } else { 25. };
                let y = libm::roundf(112. - (h + 2. + step * details.len() as f32) * 0.5);
                let line = Rect::new(173., y, 195., h);
                inverse(p.list, line, false);
                let title = Rect::new(181., y, 178., 29.);
                if count > 1 {
                    for (i, range) in lines.into_iter().enumerate() {
                        let r = title.moved(0., i as f32 * 20.);
                        let text = ft_text::turn::line(row.name, range.clone());
                        label(p, Font::Title, r, Align::Left, PALE, &text);
                        if let Some((a, b)) = build::under(p.letters, Font::Title, r.w, row.name, range, hit) {
                            bar(p.list, Rect::new(r.x + a, r.y + 23., (b - a - 1.).max(1.), 1.), PALE);
                        }
                    }
                } else {
                    let f = p.letters.larger(Font::Title, title.w, row.name);
                    answer_name(p, f, title, row.name, hit, true);
                }
                let small = build::one_size(p.letters, 178., &details);
                for (i, s) in details.iter().enumerate() {
                    let r = Rect::new(181., y + line.h + 2. + step * i as f32, 178., step);
                    if i > 0 {
                        bar(p.list, Rect { h: 1., ..r }, RULE);
                    }
                    label(
                        p,
                        if i == 0 { Font::Title } else { small },
                        r,
                        Align::Left,
                        if i == 0 { INK } else { NOTE },
                        s,
                    );
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 28.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        inverse(p.list, Rect::new(24., 196., 344., 21.), false);
        label(p, Font::Body, Rect::new(30., 196., 332., 21.), Align::Middle, PALE, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        if t >= 1. && r.x <= 18. && r.y <= 42. && r.x + r.w >= 302. && r.y + r.h >= 182. {
            if let Some(Cmd::Tris { first: 0, count, blend: Blend::Solid, tex }) = p.list.cmds.first_mut() {
                if *tex == a::G_LIST.tex && *count == 30 {
                    *count -= 6;
                }
            }
        }
        if p.page == Page::Wheel {
            bar(p.list, Rect::new(0., 28., 320., 175.), INK.fade(0.32 * t));
        }
        // Only the exposed edges of the shadow need paint.
        let shadow = INK.fade(0.22 * t);
        bar(p.list, Rect::new(r.x + r.w, r.y + 3., 3., r.h), shadow);
        bar(p.list, Rect::new(r.x + 2., r.y + r.h, r.w - 2., 3.), shadow);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            p.list.shade(r, PALE, if feel.down { Rgba::hex(0x91c2ef) } else { Rgba::hex(0xa7d3fb) }, 0.);
            bar(p.list, Rect { y: r.y + r.h - 1., h: 1., ..r }, LIVE);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = p.font();
        name(p, f, Rect::new(at.x + 26.0, at.y, at.w - 34.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        // The previous two draws are the thumbnail's shadow and print.
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on {
            let r = picture.inset(-3.);
            for side in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                p.list.rect(side, LIVE, 0.);
            }
        }
        if feel.chosen || feel.down {
            inverse(p.list, at, feel.down);
        }
        label(p, Font::Body, at, Align::Middle, if feel.chosen || feel.down { PALE } else { INK }, text);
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
            // Current values share the blue of the inverse menu.
            let r = if v.on && !v.feel.down {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            label(p, f, r, Align::Middle, if v.on && !v.feel.down { PALE } else { ink(v.feel) }, v.text);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let f = p.font();
        let from = p.list.cmds.len();
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        join(p.list, from);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let (r, clip) = build::note(p, text, 23.0, t);
        p.list.clip(Some(clip));
        inverse(p.list, Rect { x: 8., w: 304., ..r }, false);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        p.list.shade(Rect::new(0., 0., 400., 24.), Rgba::hex(0x657f99), Rgba::hex(0x2f4864), 0.);
        bar(p.list, Rect::new(0., 23., 400., 1.), INK);
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, PALE, &c.clock);
        if let Some(s) = &c.reading {
            label(p, Font::Body, line(56.0, 150.0), Align::Left, PALE, s);
        }
        if c.reading.is_none() {
            let state = p.m.model.now().state;
            if matches!(state, Playing::Yes | Playing::Paused) {
                let icon = if state == Playing::Yes { &a::M_PLAY } else { &a::M_PAUSE };
                put(p.list, icon, 60., 12., PALE);
            }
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
                if c.low { Rgba::hex(0xff986b) } else { Rgba::hex(0xf9db65) },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.lyrics = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(24., 133., 344., 84.);
        p.list.shade(r, PALE, Rgba::hex(0xd8e6f0), 0.);
        bar(p.list, Rect { h: 1., ..r }, NOTE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 6., r.y + 6. + y + up, r.w - 12., h);
        let band = build::band(p, Rect::new(r.x, r.y + 25. + up, r.w, 32.), r.w - 12., lines[1]);
        inverse(p.list, band, false);
        if p.large {
            return build::verse(p, &row, [NOTE, PALE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 12.0, lines[1]);
        let c = PALE.fade(0.74 + 0.26 * t);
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
            let y = build::slider(*r, gains[i]);
            let held = feel[i].chosen || feel[i].down;
            let blue = if on || held { LIVE } else { FAINT };
            let centre = r.y + 58.;
            for j in -8..=8 {
                let row = centre + 6. * j as f32;
                let w = if j == 0 { 22. } else { 12. };
                let fill = row >= y.min(centre) && row <= y.max(centre);
                bar(p.list, Rect::new(x - w * 0.5, row - 2., w, 4.), if fill { blue } else { RULE });
            }
        }
        for (i, r) in at.iter().enumerate() {
            let held = feel[i].chosen || feel[i].down;
            put(p.list, &a::FADER, r.x + 15., build::slider(*r, gains[i]), if held { LIVE } else { PALE });
        }
        for (i, r) in at.iter().enumerate() {
            let c = if feel[i].chosen || feel[i].down {
                LIVE
            } else if on {
                INK
            } else {
                NOTE
            };
            label(p, Font::Small, Rect::new(r.x, r.y + 116., r.w, 14.), Align::Middle, c, names[i]);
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
        build::behind(p.list, &a::WALL, 0.);
        // Two silver traces over the dark LCD. The level ladders are independently driven.
        p.list.shade(Rect::new(24., 28., 344., 65.), Rgba::hex(0x172f49), Rgba::hex(0x375e7d), 0.);
        let ice = Rgba::hex(0x82d5ff);
        for (j, points) in [left, right].into_iter().enumerate() {
            let x = 31. + j as f32 * 169.;
            let r = Rect::new(x, 34., 159., 34.);
            for k in 1..8 {
                bar(p.list, Rect::new(x + k as f32 * 20., 34., 1., 34.), ice.fade(0.17));
            }
            bar(p.list, Rect::new(x, 51., 159., 1.), ice.fade(0.28));
            build::wave(r, points).for_each(|v| bar(p.list, v, PALE));
            for k in 0..18 {
                let a = (levels[j] as f32 * (18. / 255.) - k as f32).clamp(0., 1.);
                bar(p.list, Rect::new(x + 16. + k as f32 * 8., 76., 6., 9.), INK.mix(ice, a));
            }
            label(p, Font::Bold, Rect::new(x, 70., 14., 20.), Align::Left, PALE, ["L", "R"][j]);
        }
        // Same twenty-four columns as the audio analyser, with a held peak on each.
        let foot = 208.;
        const N: usize = 18;
        for i in 0..24 {
            let x = 29. + 14. * i as f32;
            let n = build::lit(bands[i], N);
            let peak = build::lit(peaks[i], N);
            let cell = |lo: usize, hi: usize| Rect::new(x, foot - hi as f32 * 6., 11., (hi - lo) as f32 * 6.);
            bar(p.list, cell(0, N), RULE);
            if n > 0 {
                bar(p.list, cell(0, n), LIVE);
            }
            if peak > 0 {
                bar(p.list, cell(peak - 1, peak), INK);
            }
        }
        for k in 1..N {
            bar(p.list, Rect::new(29., foot - k as f32 * 6., 334., 1.), PALE);
        }
    }
    fn wheel(&mut self, p: &mut Pen, (x, y): (f32, f32), radius: f32, hub: f32, angle: f32, feel: [Feel; 5]) {
        let mid = (radius + hub) * 0.5;
        let ink = |i: usize| if feel[i].down || feel[i].chosen { LIVE } else { NOTE };
        let dip = |i: usize| feel[i].down as u32 as f32;
        label(p, Font::Bold, Rect::new(x - 30., y - mid - 10. + dip(0), 60., 20.), Align::Middle, ink(0), "MENU");
        put(p.list, &a::S_NEXT, x + mid, y + dip(1), ink(1));
        put(p.list, &a::BOTH, x, y + mid + dip(2), ink(2));
        put(p.list, &a::S_PREV, x - mid, y + dip(3), ink(3));
        let press = feel[4].down;
        let seek = feel[4].on;
        put(p.list, if press { &a::HUB_DOWN } else { &a::HUB }, x, y, if seek { Rgba::hex(0x337dcc) } else { PALE });
        self.seek_hub = seek.then_some((x, y + dip(4)));
        if let Some((x, cy)) = self.seek_hub {
            bar(p.list, Rect::new(x - 18., cy - 1., 36., 2.), PALE);
        } else {
            put(p.list, &a::TICK, x, y + dip(4), ink(4));
        }
        if feel[..4].iter().any(|f| f.down) {
            let (dx, dy) = (libm::sinf(angle), -libm::cosf(angle));
            let orbit = radius - 10.;
            put(p.list, &a::CONTACT, x + dx * orbit, y + dy * orbit, LIVE);
        }
    }

    fn wheel_list(
        &mut self,
        p: &mut Pen,
        title: &str,
        rows: &[Row],
        first: u32,
        total: u32,
        chosen: u32,
        letter: (&str, f32),
    ) {
        build::behind(p.list, &a::WALL, 0.);
        let head = Rect::new(24., 28., 344., 21.);
        p.list.shade(head, PALE, RULE, 0.);
        bar(p.list, Rect::new(24., 48., 344., 1.), FAINT);
        name(p, Font::Bold, Rect::new(32., 28., 218., 21.), Align::Left, INK, title);
        let count = if total == 0 {
            build::short(format_args!(""))
        } else {
            build::short(format_args!("{} / {}", chosen.saturating_add(1).min(total), total))
        };
        label(p, Font::Body, Rect::new(252., 28., 108., 21.), Align::Right, NOTE, &count);
        if total == 0 {
            put(p.list, &a::EMPTY, 196., 85., PALE);
        }
        let scroll = total > rows.len() as u32;
        let (font, run) = (p.font(), p.run);
        for (i, row) in rows.iter().enumerate() {
            let start = p.list.cmds.len();
            let here = first + i as u32 == chosen;
            let r = Rect::new(24., 49. + 21. * i as f32, if scroll { 336. } else { 344. }, 21.);
            if here {
                inverse(p.list, r, false);
            }
            let c = if here {
                PALE
            } else if row.broken || row.past {
                FAINT
            } else {
                INK
            };
            let n = if here { PALE } else { NOTE };
            let mut end = r.x + r.w - 9.;
            let cy = r.y + 11.;
            let song = matches!(row.kind, Kind::Song(_));
            let folder =
                matches!((p.shelf, row.kind), (Shelf::Folder(_), Kind::Folder(_)) | (Shelf::Lists, Kind::List(_)));
            if folder {
                put(p.list, &a::K_FOLDER, end - 6., cy, if here { PALE } else { LIVE });
                end -= 16.;
            }
            if row.playing || (!song && !folder) {
                let ink = if here { PALE } else { LIVE };
                if row.playing {
                    put(p.list, &a::PLAYS, end - 6., cy, ink);
                } else {
                    build::put_sign(p.list, &a::CHEV, end - 6., cy, ink);
                }
                end -= 22.;
            }
            if row.broken || (song && row.ms > 0) {
                let time = words::length(row.ms);
                let text = if row.broken { p.words.broken } else { &time };
                let w = p.letters.width(Font::Body, text) as f32 + 2.;
                label(p, Font::Body, Rect { x: end - w, w, ..r }, Align::Right, n, text);
                end -= w + 9.;
            }
            if row.starred {
                put(p.list, &a::STAR_ROW, end - 6., cy, n);
                end -= 18.;
            }
            p.run = if here { run } else { 0. };
            let line = Rect { x: r.x + 9., w: end - r.x - 9., ..r };
            name(p, font, line, Align::Left, c, row.name);
            let left = line.x + p.letters.width(font, row.name) as f32 + 12.;
            if song && end - left > 36. {
                label(p, Font::Body, Rect { x: left, w: end - left, ..r }, Align::Left, n, row.note);
            }
            join(p.list, start);
        }
        p.run = run;
        if scroll {
            let h = (168. * rows.len() as f32 / total as f32).max(9.);
            let y = 49. + (168. - h) * first as f32 / (total - rows.len() as u32) as f32;
            bar(p.list, Rect::new(360., 49., 8., 168.), RULE);
            inverse(p.list, Rect::new(361., libm::roundf(y), 6., libm::roundf(h)), false);
        }
        if letter.1 > 0. {
            let alpha = ease(letter.1);
            let x = 200. + libm::roundf((1. - alpha) * 22.);
            put(p.list, &a::HUB, x, 132., LIVE.fade(alpha));
            let w = p.letters.width(Font::Title, letter.0) as f32;
            let r = p.letters.centre(Font::Title, Rect::new(0., 0., 32., 32.));
            let from = p.list.verts.len();
            p.letters.twice(p.list, Font::Title, x - w, 100. + 2. * r.y, PALE.fade(alpha), letter.0);
            // Enlarge the single initial about its printed centre, including its bearings.
            let glyph = &mut p.list.verts[from..];
            if w <= 16. && !glyph.is_empty() {
                let (mut lo, mut hi) = ([i16::MAX; 2], [i16::MIN; 2]);
                for v in glyph.iter() {
                    lo = [lo[0].min(v.x), lo[1].min(v.y)];
                    hi = [hi[0].max(v.x), hi[1].max(v.y)];
                }
                let scale = |v: i16, i: usize| (2 * i32::from(v) - (i32::from(lo[i]) + i32::from(hi[i])) / 2) as i16;
                for v in glyph {
                    v.x = scale(v.x, 0);
                    v.y = scale(v.y, 1);
                }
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
impl Wheel {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        if chosen {
            inverse(p.list, at, false);
        }
        let n = if chosen { PALE } else { NOTE };
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 6.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), n);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, n, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: at.h.min(30.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 25.0) } else { line };
        answer_name(p, Font::Title, line, row.name, hit, chosen);
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, n, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, n, row.note);
        }
    }
}

/// A print standing just off the LCD, with the bottom fifth reflected below the foot.
fn album(l: &mut List, face: Face, alpha: f32) {
    let paper = a::SLEEVE;
    let (x, y) = (paper.x as f32, paper.y as f32);
    let (tex, uv) = face.whole().unwrap_or((paper.tex, [(x, y), (x + 128., y), (x, y + 128.), (x + 128., y + 128.)]));
    let mut colours = [PALE; 4];
    let (tex, uv) = if let Face::Colours([a, b]) = face {
        colours = [a, a, b, b];
        let s = a::BLANK;
        (s.tex, [(s.x as f32 + 2., s.y as f32 + 2.); 4])
    } else {
        (tex, uv)
    };
    let points = [(37., 40.), (163., 48.), (37., 171.), (163., 163.)];
    let [a, b, c, d] = uv;
    let shade = INK.fade(0.4 * alpha);
    let patch = a::BLANK;
    l.quad(
        patch.tex,
        Blend::Alpha,
        [(37., 171.), (163., 163.), (37., 175.), (163., 167.)],
        [(patch.x as f32 + 2., patch.y as f32 + 2.); 4],
        [shade, shade, shade.fade(0.), shade.fade(0.)],
        [0.; 4],
    );
    let part = |q: (f32, f32), v: (f32, f32)| (q.0, q.1 + (v.1 - q.1) * 0.23);
    let edge = PALE.fade(0.32 * alpha);
    let zero = PALE.fade(0.);
    l.quad(
        tex,
        Blend::Alpha,
        [(37., 173.), (163., 165.), (37., 203.), (163., 191.)],
        [c, d, part(c, a), part(d, b)],
        [edge, edge, zero, zero],
        [0.; 4],
    );
    l.quad(tex, Blend::Alpha, points, uv, colours.map(|v| v.fade(alpha)), [0.; 4]);
}

/// Only the selected result travels. Carry the underline with the same letters,
/// including names that start at the right edge of the window.
fn answer_name(p: &mut Pen, f: Font, line: Rect, text: &str, hit: &Option<Range<usize>>, chosen: bool) {
    let mut window = line;
    let ink = if chosen { PALE } else { INK };
    let over = p.letters.width(f, text) as f32 - line.w;
    let (gone, wait) = if chosen && over > 2. && p.run > 0. { kit::run_at(over, p.run) } else { (0., kit::STILL) };
    p.wait = p.wait.min(wait);
    if gone > 0. {
        p.letters.pass(p.list, f, p.letters.centre(f, line), gone, ink, text);
        window.x -= if ft_text::turn::from_right(text) { over - gone } else { gone };
        window.w += over;
    } else {
        label(p, f, line, Align::Left, ink, text);
    }
    if let Some(mut r) = build::hit(p.letters, f, window, text, hit) {
        let end = (r.x + r.w).min(line.x + line.w);
        r.x = r.x.max(line.x);
        r.w = end - r.x;
        if r.w > 0. {
            bar(p.list, r, if chosen { PALE } else { LIVE });
        }
    }
}

/// A soft diagonal reflection across the polished plastic.
fn sweep(l: &mut List, x: f32, alpha: f32) {
    // The earphone rests on top. Lose the window before reaching it.
    let alpha = alpha * ((380. - x) / 50.).clamp(0., 1.);
    if alpha == 0. {
        return;
    }
    let s = a::BLANK;
    let uv = [(s.x as f32 + 2., s.y as f32 + 2.); 4];
    for (u, v, k, m, tint) in [
        (-69., -10., 0., 0.08, LIVE),
        (-10., 1., 0.08, 0., LIVE),
        (0., 3., 0., 0.26, PALE),
        (3., 32., 0.26, 0., PALE),
        (36., 39., 0., 0.18, PALE),
        (39., 46., 0.18, 0., PALE),
    ] {
        let (a, b) = (tint.fade(alpha * k), tint.fade(alpha * m));
        l.quad(
            s.tex,
            Blend::Alpha,
            [(x + u, 25.), (x + v, 25.), (x + u - 95., 240.), (x + v - 95., 240.)],
            uv,
            [a, b, a, b],
            [0.; 4],
        );
    }
}

#[derive(Default)]
struct Above {
    stage: Stage,
    seconds: f32,
    lyrics: bool,
}
impl Scene for Above {
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn group(&self) -> u16 {
        art::WHEEL
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let moving = self.stage.motor > 0.;
        let lit = self.seconds < 2.;
        if moving {
            self.seconds += m.dt * ease(self.stage.motor);
            if self.seconds >= 12. {
                self.seconds -= 12.;
            }
        }
        went.moves || (moving && (!self.lyrics || lit || self.seconds < 2.))
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        let s = &mut self.stage;
        s.title.hidden();
        if now.state == Playing::Nothing {
            let w = m.model.words();
            put(l, &a::EMPTY, 196., 94., PALE);
            return t.label(l, Font::Title, Rect::new(32., 131., 328., 24.), Align::Middle, NOTE, w.not_playing);
        }

        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            if let Some(face) = face {
                album(l, face, c);
            }
        }
        // Only the window and the album reflect the light. It never washes out type.
        if self.seconds < 2. && s.motor > 0. {
            sweep(l, self.seconds * 220. - 51., s.motor);
        }
        let r = Rect::new(179., 44., 176., 19.);
        if t.large {
            let r = Rect::new(179., 42., 176., 82.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, INK, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 20., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            let y = r.y + lines as f32 * 20. + if lines == 1 { 11. } else { 5. };
            t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, INK, now.artist);
            t.draw_in(
                l,
                Font::Body,
                Rect { y: y + if lines == 1 { 20. } else { 17. }, ..r },
                Align::Left,
                NOTE,
                now.album_name,
            );
        }
        if self.lyrics {
            return;
        }
        for (j, v) in s.loud.into_iter().enumerate() {
            let y = 132. + j as f32 * 13.;
            for i in 0..20 {
                let amount = (v * 20. - i as f32).clamp(0., 1.);
                bar(l, Rect::new(r.x + 16. + i as f32 * 8., y, 6., 8.), RULE.mix(LIVE, amount));
            }
        }
        for (j, channel) in ["L", "R"].iter().enumerate() {
            t.label(l, Font::Small, Rect::new(r.x, 130. + j as f32 * 13., 11., 12.), Align::Left, NOTE, channel);
        }
        let line = Rect::new(r.x, 164., r.w, 10.);
        let progress = build::over(&now, None);
        groove(l, line, progress);
        // The original travelling light rides on the bar, behind the position line.
        if s.motor > 0. {
            let centre = line.x + 32. + build::to_and_fro(self.seconds, 113, 56.);
            let v = a::BLANK;
            let uv = [(v.x as f32 + 2., v.y as f32 + 2.); 4];
            let clear = PALE.fade(0.);
            let light = PALE.fade(0.68 * s.motor);
            let y = line.y + 1.;
            for (dx, a, b) in [(-30., clear, light), (0., light, clear)] {
                let x = centre + dx;
                l.quad(
                    v.tex,
                    Blend::Alpha,
                    [(x + 2., y), (x + 32., y), (x - 2., y + 8.), (x + 28., y + 8.)],
                    uv,
                    [a, b, a, b],
                    [0.; 4],
                );
            }
        }
        let at = libm::roundf(line.x + progress * line.w);
        bar(l, Rect::new(at - 1., line.y - 2., 2., 14.), INK);
        let r = Rect { y: 179., ..r };

        let clocks = words::time(now.ms);
        let duration = words::time(now.len_ms);
        t.draw_in(l, Font::Body, r, Align::Left, INK, &clocks);
        t.draw_in(l, Font::Body, r, Align::Right, INK, &duration);
        let pad = t.width(Font::Body, &clocks).max(t.width(Font::Body, &duration)) as f32 + 5.;
        t.label(
            l,
            Font::Small,
            Rect::new(r.x + pad, r.y, (r.w - pad * 2.).max(0.), r.h),
            Align::Middle,
            NOTE,
            now.format,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    use ft_draw::Tex;

    fn both_sizes(mut check: impl FnMut(&mut Wheel, &mut Pen)) {
        let demo = Demo::new();
        let moment = Moment { model: &demo, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
        let (mut l, mut t) = (List::default(), Type::new());
        for (font, file) in [(Font::Body, "body"), (Font::Bold, "bold"), (Font::Title, "title")] {
            let path = format!("{}/../../assets/fonts/{file}.ftf", env!("CARGO_MANIFEST_DIR"));
            t.add(font, std::fs::read(path).unwrap()).unwrap();
        }
        let mut wheel = Wheel::default();
        for large in [false, true] {
            l.clear(INK);
            t.begin();
            let mut p = Pen {
                list: &mut l,
                letters: &mut t,
                words: &words::KOREAN,
                m: &moment,
                large,
                page: Page::Shelf,
                shelf: crate::Shelf::Songs,
                index: 0,
                run: 0.,
                twin: ("", 0),
                clip: None,
                wait: kit::STILL,
                end: Some(158.),
                naming: false,
                keys: crate::keys::Face::LATIN,
            };
            check(&mut wheel, &mut p);
        }
    }

    #[test]
    fn wheel_uses_the_seek_position_passed_to_the_mini_player() {
        both_sizes(|wheel, p| {
            p.page = Page::Wheel;
            let (centre, r, hub) = at::WHEEL;
            let mut feel = [Feel::default(); 5];
            feel[4].on = true;
            for (ms, x) in [(0, 142), (500, 160), (1000, 178)] {
                wheel.wheel(p, centre, r, hub, 0., feel);
                let start = p.list.verts.len();
                let now = Now { state: Playing::Paused, ms, len_ms: 1000, ..Now::default() };
                wheel.mini(p, &now, Feel::default());
                assert_eq!(p.list.verts[start].x, (x - a::KNOB.w as i16 / 2) * 16);
                assert!(wheel.seek_hub.is_none());
            }
        });
    }

    #[test]
    fn list_editor_leaves_room_for_edit() {
        both_sizes(|wheel, p| {
            wheel.head(p, "Morning train and other songs from the journey", "18 songs", None);
            let mut seen = false;
            for c in &p.list.cmds {
                if let Cmd::Tris { tex, first, count, .. } = *c {
                    if (Tex::letters(0)..=Tex::letters(7)).contains(&tex) {
                        seen = true;
                        assert!(p.list.verts[first as usize..(first + count) as usize].iter().all(|v| v.x <= 158 * 16));
                    }
                }
            }
            assert!(seen);
        });
    }

    #[test]
    fn song_details_share_their_rules() {
        both_sizes(|wheel, p| {
            for i in 0..9 {
                wheel.fact(p, Rect::new(8., 28. + i as f32 * 19., 304., 19.), "Artist", "June");
            }
            let rules = p.list.cmds.iter().filter(|c| matches!(c, Cmd::Tris {tex, ..} if *tex == a::BLANK.tex)).count();
            assert!(rules <= 3, "{rules} separate orders for nine dividers");
        });
    }

    #[test]
    fn only_a_fully_open_wide_sheet_can_hide_the_middle_of_the_ground() {
        both_sizes(|wheel, p| {
            for (width, t, expected) in [(300., 0.9, 30), (132., 1., 30), (300., 1., 24)] {
                p.list.clear(INK);
                wheel.ground(p, Page::Settings);
                wheel.sheet(p, Rect::new(10., 28., width, 174.), at::TABS[1], t);
                assert!(matches!(p.list.cmds[0], Cmd::Tris { count, .. } if count == expected));
            }
        });
    }

    #[test]
    fn the_match_follows_only_the_selected_name_and_stays_inside_its_window() {
        both_sizes(|_, p| {
            let name = "Autumn lights along the platform on the other side of the bay";
            let line = Rect::new(24., 50., 140., 28.);
            let over = p.letters.width(Font::Title, name) as f32 - line.w;
            let prefix = p.letters.width(Font::Title, &name[..7]) as f32;
            let crossing = (1..300).map(|i| i as f32 / 30.).find(|&time| kit::run_at(over, time).0 > prefix).unwrap();
            let mut mark = |chosen, run| {
                p.list.clear(INK);
                p.wait = kit::STILL;
                p.run = run;
                answer_name(p, Font::Title, line, name, &Some(7..13), chosen);
                assert!(matches!(p.list.cmds.last(), Some(Cmd::Tris { tex, .. }) if *tex == a::BLANK.tex));
                let v = p.list.verts.last().unwrap();
                assert!(v.x <= 164 * 16);
                (p.list.verts[p.list.verts.len() - 6].x, p.wait)
            };
            let (x, _) = mark(true, 0.);
            assert_eq!(mark(false, 1.5), (x, kit::STILL));
            let (moved, wait) = mark(true, 1.5);
            assert_eq!(moved, x - kit::run_at(over, 1.5).0 as i16 * 16);
            assert!(wait.is_finite());
            assert_eq!(mark(true, crossing).0, 24 * 16);
            assert_eq!(mark(true, 60.), (x, kit::STILL));
        });
    }

    #[test]
    fn a_single_result_keeps_the_match_visible_in_the_middle_of_a_long_title() {
        both_sizes(|wheel, p| {
            let mut song = p.m.model.row(crate::Shelf::Songs, 0).unwrap();
            song.name = "The Year the Lighthouse Keeper Learned to Dance";
            let start = song.name.find("Lighthouse").unwrap();
            let width = p.letters.width(Font::Title, "Lighthouse") as i16 - 1;
            wheel.answers(p, &[(song, Some(start..start + 10))], 0, 1, Some(0));
            assert!(p.list.verts.chunks_exact(6).any(|v| {
                v[0].x >= 181 * 16
                    && v[5].x <= 359 * 16
                    && v[0].y > 60 * 16
                    && v[0].y < 100 * 16
                    && v[5].x - v[0].x == width * 16
                    && v[5].y - v[0].y == 16
            }));
        });
    }

    #[test]
    fn light_stops_at_pause_and_with_motion_off() {
        let mut demo = Demo::new();
        let mut top = Above::default();
        let step = |top: &mut Above, model: &Demo| {
            top.step(&Moment { model, dt: 1. / 60., time: 0., tilt: (0., 0.), depth: 0. })
        };
        for i in 0..60 {
            demo.state = Playing::Yes;
            demo.settings[crate::Setting::Motion as usize] = 1;
            for _ in 0..36 {
                assert!(step(&mut top, &demo));
            }
            if i % 2 == 0 {
                demo.state = Playing::Paused;
            } else {
                demo.settings[crate::Setting::Motion as usize] = 0;
            }
            for _ in 0..36 {
                step(&mut top, &demo);
            }
            let stopped = top.seconds;
            assert!(!step(&mut top, &demo));
            assert_eq!(stopped, top.seconds);
        }
    }
}
