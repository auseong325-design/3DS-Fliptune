// SPDX-License-Identifier: MIT
//! Pulse, a midnight direct-drive deck in an aluminium flight case.
//! Under a smoked lid, two grooves of a cut-off record light up and swing with the sound, one for each side.
//! Its label turns at 33 1/3 rpm. The strobe dots stay put by the lamp.
//! The stylus swings towards the label as the song goes by.
//! Below the glass, a recessed readout and three spring-loaded cue keys.
//! Turned rings around the lit centre, two opposed cuts on the other keys.
//! The list follows the lead-out groove, the queue is a stack of cue slips.
//! Search pulls sleeves out of the flight case, or leaves a bare slipmat.
//! The mixer has ten pitch faders and a bank of paired light pipes.
//! The sound is contact bounce under a short bend in pitch.
use crate::{
    art::{self, pulse as a, pulse_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Pulse>::default() as _)
}

const INK: Rgba = Rgba::hex(0xF5F4FF);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xC3C9F1);
const FAINT: Rgba = Rgba::hex(0x969EC1);
const RULE: Rgba = Rgba::hex(0x3C4068);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x62FFDB);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0x10192D);

/// How far the pictures of `art/pulse/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [2.0; 4];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [29.0, 32.0], end: 8.0, gap: 5.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x171A32),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Pulse {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::WHITE, Rgba::hex(0xD0FFFF), Rgba::hex(0xD8CBFF), Rgba::hex(0xFFF5E8)];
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
    lay(
        l,
        if down {
            &a::KEY_DOWN
        } else if feel.chosen {
            &a::LIT
        } else {
            &a::KEY
        },
        RIM,
        r,
        if feel.off { RULE } else { Rgba::WHITE },
    );
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Pulse {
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

impl Theme for Pulse {
    fn name(&self) -> [&'static str; 2] {
        ["펄스", "Pulse"]
    }
    fn group(&self) -> u16 {
        art::PULSE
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
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if now == i || feel[i].down { LIVE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 1.0, 58.0, 22.0), c, names[i]);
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
                y - 1.0 + 2.0 * f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if i == 1 || f.down {
                    LIVE
                } else {
                    INK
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
        // A sideways pull exposes only part of the remove legend at first.
        // Put the whole word inside the exposed part, or a cross if too short.
        let bounds = PLACES.rows[p.large as usize];
        let gap = bounds.x - at.x;
        if gap > 0. && gap < 60. {
            p.list.clip(Some(bounds));
            let slot = Rect::new(at.x + at.w, at.y, gap, at.h);
            bar(p.list, slot, PALE);
            let text = if p.page == Page::Queue { p.words.remove } else { p.words.throw };
            let f = fit(p.letters, &[Font::Body, Font::Small], gap - 2., text);
            if p.letters.width(f, text) as f32 <= gap - 2. {
                label(p, f, slot, Align::Middle, INK, text);
            } else if gap >= 10. {
                let (x, y) = slot.middle();
                for k in -3..=3 {
                    for sign in [-1., 1.] {
                        bar(p.list, Rect::new(x + k as f32, y + sign * k as f32, 1.5, 1.5), NOTE);
                    }
                }
            }
            p.list.clip(p.clip);
        }
        let from = p.list.cmds.len();
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let r = Rect { h: at.h - 1.0, ..at };
        let chosen = feel.chosen || carried || feel.down;
        let face = if chosen {
            &a::LIT
        } else if p.page == Page::Queue {
            &a::SLIP
        } else {
            &a::ROW
        };
        lay(p.list, face, RIM, r, Rgba::WHITE);
        if let Some(t) = push {
            put(p.list, &a::STYLUS, t.at.x - 11., r.y + r.h * 0.5, Rgba::WHITE);
        } else if p.page != Page::Queue {
            if chosen {
                put(p.list, &a::STYLUS, r.x + r.w - 12., r.y + r.h * 0.5, Rgba::WHITE);
            } else {
                put(p.list, &a::RUNOUT, r.x + r.w - 8., r.y + r.h - 12., Rgba::WHITE);
            }
        }
        let shape = RowShape {
            end: if p.page == Page::Queue {
                8.
            } else if chosen {
                25.
            } else {
                16.
            },
            ..SHAPE
        };
        let reserved = push.map(|mut key| {
            key.at.x -= 20.;
            key
        });
        let x = build::row(p, at, row, reserved, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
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
            bar(p.list, r, LIVE);
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, if carried { LIVE } else { NOTE });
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
        bar(p.list, r, if feel.down { RULE } else { PALE });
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
            _ if feel.chosen => &a::LIT,
            _ => &a::KEY,
        };
        lay(p.list, picture, RIM, face, if feel.off { RULE } else { Rgba::WHITE });
        let c = if feel.off {
            FAINT
        } else if kind == KeyKind::Go && !feel.down {
            PALE
        } else if feel.chosen {
            LIVE
        } else {
            ink(feel)
        };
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
                put(p.list, &a::EMPTY, 200., 86., Rgba::WHITE);
                lay(p.list, &a::SLIP, RIM, Rect::new(31., 138., 338., 64.), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(44.0, 147.0, 312.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(44.0, 174.0, 312.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                lay(p.list, &a::SLIP, RIM, Rect::new(184., 55., 196., 134.), Rgba::WHITE);
                put(p.list, &a::RECORD, 111., 120., Rgba::WHITE);
                let pic = Rect::new(22.0, 55.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                let h = if p.large { 118. } else { 128. };
                build::alone(p, Rect::new(195., 58., 174., h), 0.5, 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        lay(p.list, &a::PLATE, RIM, Rect::new(18., 212., 364., 26.), Rgba::WHITE);
        label(p, Font::Body, Rect::new(24.0, 216.0, 352.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        let color = if feel.on {
            LIVE
        } else if feel.chosen {
            VIOLET
        } else {
            RULE
        };
        if feel.on || feel.chosen {
            let r = picture.inset(-2.);
            for a in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                bar(p.list, a, color);
            }
        }
        let f = fit(p.letters, &[Font::Body, Font::Small], at.w - 2., text);
        label(p, f, at, Align::Middle, if feel.on { LIVE } else { INK }, text);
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
            // The latched switch has a light behind it.
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            let chosen_font = fit(p.letters, &[f, Font::Body, Font::Small], r.w - 3., v.text);
            label(p, chosen_font, r, Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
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
        if p.m.model.now().state == Playing::Nothing && p.page == Page::Play {
            label(p, Font::Body, Rect::new(23.0, 191.0, 354.0, 38.0), Align::Middle, NOTE, p.words.not_playing);
        }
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
            bar(p.list, Rect::new(x - 2., r.y + 6., 5., 104.), PALE);
            let y = build::slider(*r, gains[i]);
            bar(p.list, Rect::new(x - 1., y.min(r.y + 58.), 3., (y - r.y - 58.).abs()), if on { LIVE } else { VIOLET });
            let held = feel[i].chosen || feel[i].down;
            put(p.list, &a::FADER, x + 0.5, y, if on || held { Rgba::WHITE } else { FAINT });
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
        build::behind(p.list, &a::ROOM, 0.);
        lay(p.list, &a::PLATE, RIM, at, Rgba::WHITE);
        let y = at.y + at.h * 0.5;
        // Two curved rows of diffuser lenses face one another. A band
        // lights both halves, while each pickup drives its own outer rail.
        for i in 0..24 {
            let x = at.x + 23. + 13.5 * i as f32;
            let k = (i as f32 - 11.5) / 11.5;
            let middle = y + 9. * (k * k - 0.5);
            let lit = build::lit(bands[i], 10);
            let peak = build::lit(peaks[i], 10);
            for n in 0..10 {
                for (sign, c) in [(-1., LIVE), (1., VIOLET)] {
                    let active = if n + 1 == peak {
                        INK
                    } else if n < lit {
                        c
                    } else {
                        RULE
                    };
                    let w = 11. - n as f32 * 0.38;
                    bar(
                        p.list,
                        Rect::new(x + 6. - w * 0.5, middle + sign * (3.5 + 5.1 * n as f32) - 1.5, w, 3.),
                        active,
                    );
                }
            }
        }
        for (j, points) in [left, right].into_iter().enumerate() {
            let c = [LIVE, VIOLET][j];
            let offset = if j == 0 { at.y + 20. } else { at.y + at.h - 20. };
            let r = Rect::new(at.x + 26., offset - 13., 336., 26.);
            trace(p.list, r, points, c);
            let lit = build::lit(levels[j], 12);
            let x = at.x + at.w - 22.;
            bar(p.list, Rect::new(x, if j == 0 { y - 77. } else { y + 1. }, 11., 75.), PALE);
            for n in 0..12 {
                let x = at.x + at.w - 20.;
                let pos = if j == 0 { y - 6. - 6. * n as f32 } else { y + 4. + 6. * n as f32 };
                bar(p.list, Rect::new(x, pos, 7., 4.), if n < lit { c } else { RULE });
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
impl Pulse {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let from = p.list.cmds.len();
        lay(p.list, if chosen { &a::LIT } else { &a::SLIP }, RIM, Rect { h: at.h - 2.0, ..at }, Rgba::WHITE);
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
            label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
            return join(p.list, from);
        }
        join(p.list, from);
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

const VIOLET: Rgba = Rgba::hex(0xC699FF);

// The strip has a vertical section at each sample. Widen steep segments so
// their projection across the slope is never narrower than one pixel.
fn trace(l: &mut List, r: Rect, points: &[u8], c: Rgba) {
    let dx = r.w / points.len().saturating_sub(1).max(1) as f32;
    let sample = |i: usize, v: u8| {
        let x = i as f32 * dx;
        (r.x + x, r.y + 0.5 * r.h + (128. - v as f32) * r.h / 256.)
    };
    let uv = [(a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.); 4];
    for (i, pair) in points.windows(2).enumerate() {
        let (x, y) = sample(i, pair[0]);
        let (u, v) = sample(i + 1, pair[1]);
        let d = (v - y).abs() / dx;
        let h = 0.84 + 0.64 * d;
        let edge = |at: f32| c.fade((at.min(r.w - at) * 0.046).clamp(0., 1.));
        let (a0, a1) = (edge(x - r.x), edge(u - r.x));
        l.quad(
            a::BLANK.tex,
            Blend::Alpha,
            [(x, y - h), (u, v - h), (x, y + h), (u, v + h)],
            uv,
            [a0, a1, a0, a1],
            [0.; 4],
        );
    }
}

// One groove of the record, lit and swinging with one side of the sound. It closes behind the label, where it lies still.
fn groove(l: &mut List, points: &[u8], radius: f32, c: Rgba, gain: f32) {
    let n = points.len();
    let (s0, c0) = libm::sincosf(core::f32::consts::TAU / n.max(1) as f32);
    let uv = [(a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.); 4];
    let point = |i: usize, (x, y): (f32, f32)| {
        let end = (i.min(n - i) as f32 * 0.125).min(1.);
        let r = radius + (128. - points[i % n] as f32) * 0.11 * end * gain;
        (124. + r * x, 94. + 0.38 * r * y)
    };
    let c = c.fade(gain);
    // from the far side of the record
    let mut way = (0., -1.);
    let mut from = (124., 94. - 0.38 * radius);
    for i in 1..=n {
        way = (c0 * way.0 - s0 * way.1, s0 * way.0 + c0 * way.1);
        let to = point(i, way);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let k = 0.9 / libm::sqrtf(dx * dx + dy * dy).max(0.1);
        let (u, v) = (-dy * k, dx * k);
        l.quad(
            a::BLANK.tex,
            Blend::Alpha,
            [(from.0 - u, from.1 - v), (to.0 - u, to.1 - v), (from.0 + u, from.1 + v), (to.0 + u, to.1 + v)],
            uv,
            [c; 4],
            [0.; 4],
        );
        from = to;
    }
}

// The record turns under a fixed light. Rotate texture coordinates instead
// of the ellipse, advancing by a fixed angle with one complex multiply.
fn centre(l: &mut List, face: Face, angle: f32, alpha: f32) {
    let (tex, (u, v), radius) = match face.whole() {
        Some((tex, uv)) => {
            let r = uv[3].0 * 0.5;
            (tex, (r, r), r - 1.)
        }
        None => (a::SLEEVE.tex, (a::SLEEVE.x as f32 + 32., a::SLEEVE.y as f32 + 32.), 31.),
    };
    let (s, c) = libm::sincosf(angle);
    let point = |(x, y): (f32, f32)| {
        ((124. + 65.5 * x, 94. + 24.9 * y), (u + radius * (x * c + y * s), v + radius * (y * c - x * s)))
    };
    let mut a = (1., 0.);
    for _ in 0..24 {
        let advance = |(x, y): (f32, f32)| (0.9914449 * x - 0.1305262 * y, 0.1305262 * x + 0.9914449 * y);
        let b = advance(a);
        let d = advance(b);
        let ((p, t), (q, w), (r, z)) = (point(a), point(b), point(d));
        l.quad(tex, Blend::Alpha, [(124., 94.), p, r, q], [(u, v), t, z, w], [Rgba::WHITE.fade(alpha); 4], [0.; 4]);
        a = d;
    }
}

fn reach(position: Option<f32>) -> (f32, f32) {
    let angle = position.map_or(0.003, |f| 0.34 + 0.36 * f);
    let (s, c) = libm::sincosf(angle);
    let dx = -236. * s;
    let dy = 89.68 * c;
    (dx, dy)
}
fn arm(l: &mut List, position: Option<f32>) {
    let (dx, dy) = reach(position);
    let k = 12. / libm::sqrtf(dx * dx + dy * dy);
    if position.is_some() {
        let (x, y) = (344. + dx, 48. + dy);
        bar(l, Rect::new(x - 0.5, y - 4., 1., 5.), Rgba::hex(0xE2E7F7));
        bar(l, Rect::new(x - 1.5, y, 3., 1.), LIVE);
    }
    let a = a::ARM;
    let (x, y) = (a.x as f32, a.y as f32);
    let uv = [(x, y), (x + 166., y), (x, y + 34.), (x + 166., y + 34.)];
    for (offset, color) in [(7., Rgba::BLACK.fade(0.62)), (0., Rgba::WHITE)] {
        let p =
            |f: f32, b: f32| (344. + dx * f + dy * k * b + offset * 0.35, 48. + (dy - 5.) * f - dx * k * b + offset);
        l.quad(a.tex, Blend::Alpha, [p(0., -1.), p(1.03, -1.), p(0., 1.), p(1.03, 1.)], uv, [color; 4], [0.; 4]);
    }
    put(l, &a::PIVOT, 344., 50., Rgba::WHITE);
}

#[derive(Default)]
struct Above {
    stage: Stage,
    angle: f32,
}
impl Above {
    fn spin(&mut self, dt: f32, speed: f32) {
        if speed > 0. {
            self.angle += speed * dt * (core::f32::consts::TAU / 1.8);
            if self.angle >= core::f32::consts::TAU {
                self.angle -= core::f32::consts::TAU;
            }
        }
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::PULSE
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let speed = ease(self.stage.motor);
        self.spin(m.dt, speed);
        went.moves || speed > 0.
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let s = &mut self.stage;
        s.title.hidden();
        build::behind(l, &a::WALL, 0.);
        let present = now.state != Playing::Nothing;
        if present {
            for (face, alpha) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
                if let Some(face) = face {
                    centre(l, face, self.angle, alpha);
                }
            }
            if s.motor > 0. {
                let wave = m.model.wave();
                for (j, c) in [VIOLET, LIVE].into_iter().enumerate() {
                    groove(l, &wave[j], 90. + 30. * j as f32, c, ease(s.motor));
                }
            }
        } else {
            put(l, &a::MAT, 124., 94., Rgba::WHITE);
        }
        put(l, &a::PIN, 124., 90., Rgba::WHITE);
        let pos = (now.ms as f32 / now.len_ms.max(1) as f32).min(1.);
        arm(l, present.then_some(pos));
        if !present {
            return;
        }
        let r = Rect::new(19., 193., 205., 18.);
        let side = Rect::new(233., 193., 147., 18.);
        if t.large {
            let r = Rect::new(19., 190., 205., 42.);
            let (_, wait) =
                build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &build::one_name(&now), s.title.since);
            s.title.drawn(wait);
            if !now.artist.is_empty() {
                let f = t.larger(Font::Body, side.w, now.album_name);
                t.draw_in(l, f, side, Align::Right, NOTE, now.album_name);
            }
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 18., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            if lines == 1 {
                t.draw_in(l, Font::Body, r.moved(0., 20.), Align::Left, NOTE, now.artist);
            }
            t.draw_in(l, Font::Body, side, Align::Right, NOTE, if lines == 1 { now.album_name } else { now.artist });
        }
        let time = words::time(now.ms);
        let free = (side.w - t.width(Font::Title, &time) as f32 - 8.).max(0.);
        t.draw_in(l, Font::Small, Rect { w: free, ..side.moved(0., 20.) }, Align::Left, NOTE, now.format);
        t.draw_in(l, Font::Title, side.moved(0., 19.), Align::Right, LIVE, &time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stylus_follows_the_record_into_the_runout() {
        let mut previous = 184.;
        for i in 0..=120 {
            let (dx, dy) = reach(Some(i as f32 / 120.));
            let (x, y) = (344. + dx - 124., (48. + dy - 94.) / 0.38);
            let r = libm::sqrtf(x * x + y * y);
            assert!(r < previous && r > 67.);
            previous = r;
        }
        let (dx, _) = reach(None);
        assert!(344. + dx > 124. + 184.);
    }

    #[test]
    fn one_turn_in_eighteen_tenths_and_no_drift_while_parked() {
        for hz in [30, 60] {
            let mut a = Above { angle: 1., ..Above::default() };
            for _ in 0..(hz * 18 / 10) {
                a.spin(1. / hz as f32, 1.);
            }
            assert!((a.angle - 1.).abs() < 0.0001);
            let stopped = a.angle;
            for _ in 0..120 {
                a.spin(1. / hz as f32, 0.);
            }
            assert_eq!(a.angle, stopped);
        }
    }
}
