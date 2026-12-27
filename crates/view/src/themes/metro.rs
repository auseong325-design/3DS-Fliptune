// SPDX-License-Identifier: MIT
//! Metro FM. A pocket receiver on the sill, looking down the railway at night.
//! The amber pointer on the dial follows the song. Title and time sit under the same glass.
//! A train crosses the river and the windows of the far bank follow the music.
//! The motor coasts when paused. With the lid still the last lights go out.
//! The cover is a lamp-lit roof poster. A bare frame shows its slats.
//! Below, two spring keys beside a milled tuning knob and four memory keys.
//! Vertical dial on the station list, preset switches on the programme queue.
//! Searching tunes the scale. With no station there is only a pointer.
//! The equalizer has sliding thumbwheels and the stereo meter has rows of amber slits.
//! Black folded steel with an orange stencil holds the records.
use crate::{
    art::{self, metro as a, metro_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Metro>::default() as _)
}

const INK: Rgba = Rgba::hex(0xFFF2DE);
const NOTE: Rgba = Rgba::hex(0xDDD1C6);
const FAINT: Rgba = Rgba::hex(0xA19BA4);
const RULE: Rgba = Rgba::hex(0x52444C);
const LIVE: Rgba = Rgba::hex(0xFFAB44);
const PALE: Rgba = Rgba::hex(0x2B1207);
const AMBER: Rgba = Rgba::hex(0xFFE199);
const COPPER: Rgba = Rgba::hex(0xFF8234);
const DARK: Rgba = Rgba::hex(0x16141E);

/// Shadow outside the edge of a stamped key.
const RIM: Rim = [1.0, 1.0, 1.0, 2.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 32.0, name: [45.0, 48.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const PRESETS: RowShape = RowShape { sign: 16.0, name: [31.0, 33.0], ..SHAPE };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x515161),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Metro {
    scene: Above,
    panel: Option<usize>,
}

// The middle section can be left out when a large opaque sheet covers it.
const INSERT: Rect = Rect::new(18.0, 36.0, 284.0, 156.0);

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// Small covers on the receiver. The printed skyline goes into an empty sleeve.
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        _ => l.stretch(&a::SLEEVE, r, Rgba::WHITE, 0.0),
    }
}

/// The print goes down with the cap.
fn cap(l: &mut List, r: Rect, feel: Feel) -> Rect {
    let down = feel.down && !feel.off;
    lay(l, if down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, if feel.off { RULE } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } | Feel { chosen: true, .. } => LIVE,
        _ => INK,
    }
}

impl Metro {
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
        put(p.list, s, x, y, if f == Front::Plays && c != PALE { LIVE } else { c });
    }
}

impl Theme for Metro {
    fn name(&self) -> [&'static str; 2] {
        ["메트로 FM", "Metro FM"]
    }
    fn group(&self) -> u16 {
        art::METRO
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
        let part = |l: &mut List, x, y, w, h| {
            let cut = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
            l.sprite(&cut, x as f32, y as f32, Rgba::WHITE, 0.0);
        };
        let (x, y, w, h) = (INSERT.x as u16, INSERT.y as u16, INSERT.w as u16, INSERT.h as u16);
        part(p.list, 0, 0, g.w, y);
        part(p.list, 0, y + h, g.w, g.h - y - h);
        part(p.list, 0, y, x, h);
        part(p.list, x + w, y, g.w - x - w, h);
        let base = p.list.verts.len();
        part(p.list, x, y, w, h);
        self.panel = (p.list.verts.len() == base + 6).then_some(base);
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = if feel[i].down {
                &a::TAB_DOWN
            } else if i == now {
                &a::TAB_ON
            } else {
                &a::TAB
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if feel[i].down {
                LIVE
            } else if i == now {
                PALE
            } else {
                NOTE
            };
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
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let Some(t) = build::track(p.letters, now, grab) else {
            for x in [20.0, 278.0] {
                for i in 0..5 {
                    let h = 4.0 + i as f32 * 3.0;
                    bar(p.list, Rect::new(x + i as f32 * 5.0, 63.0 - h, 3.0, h), RULE);
                }
            }
            let f = p.letters.up(Font::Title);
            return label(p, f, at::TRACK, Align::Middle, NOTE, p.words.not_playing);
        };
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, AMBER, &t.times);
        }
        // The dial is printed once. A pointer can stop between its divisions.
        for i in 0..46 {
            let x = at::LINE.x + 6.0 * i as f32;
            let lamp = Rect::new(x, 60.0, 5.0, 6.0);
            bar(p.list, lamp, RULE);
            if x < t.knob {
                bar(p.list, Rect { w: (t.knob - x).min(5.0), ..lamp }, LIVE);
            }
            let h = if i % 5 == 0 { 4.0 } else { 2.0 };
            bar(p.list, Rect::new(x, 68.0, 1.0, h), FAINT);
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 2.0, 57.0, 4.0, 15.0), DARK);
            bar(p.list, Rect::new(x - 1.0, 57.0, 2.0, 15.0), INK);
        }
        put(p.list, &a::KNOB, t.knob + 0.5, 64.5, Rgba::WHITE);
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
            let x = if sign == &a::S_PLAY { x + 1.0 } else { x };
            let y = y - 1.0 + 2.0 * f.down as u32 as f32;
            let paint = if f.off {
                FAINT
            } else if f.down {
                AMBER
            } else {
                LIVE
            };
            put(p.list, sign, x, y + 1.0, DARK);
            put(p.list, sign, x, y, paint);
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = cap(p.list, at, feel).inset(3.0).moved(0.0, -1.0);
        let lamp = match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                let on = build::latched(at, value, feel);
                label(p, f, if on { build::over_lamp(p, r) } else { r }, Align::Middle, ink(feel), text);
                on
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r.moved(0.0, -1.0), text, v);
                label(p, f, one, Align::Left, INK, text);
                label(p, g, two, Align::Left, if feel.on { LIVE } else { NOTE }, v);
                two.h == r.h
            }
        };
        if lamp {
            let y = at.y + at.h - if value.is_some() { 6. } else { 4. };
            bar(p.list, Rect::new(at.middle().0 - 7.5, y, 15.0, 2.0), if feel.on { LIVE } else { DARK });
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
        let x = build::row(p, at, row, push, if queue { &PRESETS } else { &SHAPE });
        let faint = row.broken || row.past;
        let chosen = feel.chosen || feel.down;
        let r = Rect { h: at.h - 1.0, ..at };
        if queue {
            // Each programme has a memory key. Dragging unseats just that key.
            let cap = if carried {
                &a::DARK
            } else if row.past || row.playing || feel.down {
                &a::KEY_DOWN
            } else {
                &a::KEY
            };
            lay(p.list, cap, RIM, r, Rgba::WHITE);
            if chosen && !carried {
                bar(p.list, Rect::new(at.x + 6.0, at.y + 1.0, at.w - 12.0, 1.0), LIVE);
            }
        } else {
            // The gold tuning flag crosses the scale, then runs along the chosen legend.
            let ticks = if p.large { &a::TALL } else { &a::TICKS };
            p.list.sprite(ticks, at.x, at.y, Rgba::WHITE, 0.0);
            if chosen {
                let c = if feel.down { COPPER } else { LIVE };
                bar(p.list, Rect::new(r.x + 19.0, r.y + 1.0, r.w - 19.0, r.h - 1.0), Rgba::hex(0x482D26));
                bar(p.list, Rect::new(r.x + 19.0, r.y + 1.0, r.w - 19.0, 1.0), c);
                put(p.list, &a::TUNE, at.x + 11.5, x.sign.1, c);
            }
        }
        let (c, note) = if carried {
            (PALE, PALE)
        } else if faint {
            (FAINT, FAINT)
        } else if chosen || row.playing {
            (AMBER, INK)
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
            put(p.list, &a::STAR_ROW, x, y, if carried { PALE } else { LIVE });
        }
        if let Some(r) = x.next {
            bar(p.list, r, DARK);
            label(p, Font::Body, r, Align::Middle, AMBER, p.words.next);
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
        bar(p.list, r, if feel.down { RULE } else { DARK });
        bar(p.list, Rect::new(r.x, r.y, 1.0, r.h), RULE);
        bar(p.list, Rect::new(r.x + 1.0, r.y, 1.0, r.h), Rgba::hex(0x070810));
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
        put(p.list, s, x + dx, y - 1.0 + 2.0 * feel.down as u32 as f32, LIVE);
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
        name(p, f, r, Align::Left, if feel.on { LIVE } else { NOTE }, text);
    }
    fn key(&mut self, p: &mut Pen, at: Rect, text: &str, kind: KeyKind, feel: Feel) {
        let from = p.list.cmds.len();
        let (face, r, f) = build::key(p, at, text, kind, feel);
        let lit = kind == KeyKind::Go && !feel.down && !feel.off;
        let picture = if lit {
            &a::DARK
        } else if feel.down && !feel.off {
            &a::KEY_DOWN
        } else {
            &a::KEY
        };
        lay(p.list, picture, RIM, face, if feel.off { RULE } else { Rgba::WHITE });
        let c = if lit { PALE } else { ink(feel) };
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
        let gap = if p.naming {
            10.0
        } else {
            put(p.list, &a::LENS, 23.5, 44.5, LIVE);
            30.0
        };
        let r = Rect::new(at::TYPED.x + gap, at::TYPED.y, at::TYPED.w - gap - 14.0, at::TYPED.h);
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
        if rows.is_empty() {
            // The pointer waits between stations. No empty labels and no list rail.
            self.scene.city(p.list);
            p.list.sprite(&a::TANK, -8.0, 40.0, Rgba::WHITE, ROOF);
            p.list.sprite(&a::RECEIVER, -8.0, 150.0, Rgba::WHITE, 0.6);
            p.list.sprite(&a::NEEDLE, 208.0, 207.0, Rgba::WHITE, 0.0);
            let status = p.m.model.status();
            let text = if status.searching || status.scan.is_some() { p.words.reading } else { p.words.no_answer };
            let f = fit(p.letters, &[Font::Body, Font::Small], 91.0, text);
            label(p, Font::Title, Rect::new(25.0, 163.0, 249.0, 41.0), Align::Middle, INK, p.m.model.typed());
            return label(p, f, Rect::new(287.0, 163.0, 91.0, 41.0), Align::Middle, LIVE, text);
        }
        build::behind(p.list, &a::ROOM, 8.0);
        let all = Rect::new(40.0, 30.0, 348.0, 180.0);
        if let [(row, _)] = rows {
            let pic = Rect::new(25.0, 42.0, 150.0, 150.0);
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            lay(p.list, &a::PLATE, RIM, pic.inset(-6.0), Rgba::WHITE);
            sleeve(p.list, face.into(), pic);
            // A single match fills the receiver's programme window.
            let panel = Rect::new(182.0, 44.0, 204.0, 146.0);
            lay(p.list, &a::SLOT, RIM, panel, Rgba::WHITE);
            build::alone(p, Rect::new(192., 53., 184., 109.), 0., 16., &rows[0], [INK, LIVE, NOTE]);
            for j in 0..37 {
                let height = if j % 6 == 0 { 10.0 } else { 4.0 };
                bar(
                    p.list,
                    Rect::new(194.0 + j as f32 * 5.0, 178.0 - height, 1.0, height),
                    if j % 6 == 0 { LIVE } else { FAINT },
                );
            }
            put(p.list, &a::KNOB, 284.5, 172.5, Rgba::WHITE);
        } else {
            let high = if rows.len() > 3 { (rows.len() * 30).min(180) as u16 } else { 180 };
            let strip = ft_draw::Sprite { h: high, ..a::DIAL };
            p.list.sprite(&strip, 11.0, 30.0, Rgba::WHITE, 0.0);
            for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                self.answer(p, at, row, hit, chosen == Some(first + i as u32));
            }
        }
        let found = p.words.answers(p.m.model.found());
        let w = (p.letters.width(Font::Body, &found) as f32 + 32.0).min(378.0);
        let footer = Rect::new(libm::floorf(200.0 - w * 0.5), 214.0, w, 22.0);
        lay(p.list, &a::SLOT, RIM, footer, Rgba::WHITE);
        label(p, Font::Body, footer, Align::Middle, AMBER, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let room = p.list.place(at).inset(4.0);
        if t >= 1.0 && room.has(INSERT.x, INSERT.y) && room.has(INSERT.x + INSERT.w, INSERT.y + INSERT.h) {
            if let Some(quad) = self.panel.take().and_then(|i| p.list.verts.get_mut(i..i + 6)) {
                quad.fill(quad[0]);
            }
        }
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
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.chosen || feel.down {
            let c = if feel.on { LIVE } else { NOTE };
            let r = picture.inset(-2.0);
            for edge in [
                Rect { h: 2.0, ..r },
                Rect { y: r.y + r.h - 2.0, h: 2.0, ..r },
                Rect { w: 2.0, ..r },
                Rect { x: r.x + r.w - 2.0, w: 2.0, ..r },
            ] {
                bar(p.list, edge, c);
            }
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
            // The selected cell has an amber lens.
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            label(
                p,
                f,
                r,
                Align::Middle,
                if v.on {
                    PALE
                } else if v.alone && v.feel.on {
                    AMBER
                } else {
                    INK
                },
                v.text,
            );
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
        self.scene.lyrics = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(18.0, 161.0, 364.0, 72.0);
        bar(p.list, r, Rgba::hex(0x21131C));
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 5.0, r.y + y + up, r.w - 10.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, LIVE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(49.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 10.0, lines[1]);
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
        for r in at {
            let x = r.x + r.w / 2.0;
            for j in -4..=4 {
                let w = if j == 0 { 22.0 } else { 12.0 };
                bar(p.list, Rect::new(x - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0), FAINT);
            }
            bar(p.list, Rect::new(x - 2.0, r.y + 6.0, 6.0, 104.0), RULE);
            bar(p.list, Rect::new(x - 2.0, r.y + 6.0, 5.0, 103.0), Rgba::hex(0x080811));
            bar(p.list, Rect::new(x - 1.0, r.y + 57.0, 3.0, 2.0), COPPER);
        }
        for (i, r) in at.iter().enumerate() {
            let x = r.x + r.w / 2.0;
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
        build::behind(p.list, &a::SCOPE, 0.0);
        for (i, signal) in [left, right].into_iter().enumerate() {
            let y = 50.0 + 40.0 * i as f32;
            let hot = i == 0;
            let c = if hot { AMBER } else { LIVE };
            Self::trace(p.list, signal, y, c);
            let filled = levels[i] as f32 * (6.0 / 255.0);
            for k in 0..6 {
                let at = Rect::new(336.0 + 6.0 * k as f32, y - 12.0, 4.0, 24.0);
                let t = (filled - k as f32).clamp(0.0, 1.0);
                bar(p.list, at, if k < 4 { c.fade(t) } else { COPPER.fade(t) });
            }
        }
        // Each slit has an opaque mask behind it and a separate held peak.
        const SLOTS: usize = 17;
        for (i, (&v, &peak)) in bands.iter().zip(peaks).enumerate() {
            let x = 33.0 + 14.0 * i as f32;
            let max = build::lit(peak, SLOTS);
            let total = build::lit(v, SLOTS);
            let cell = |j: usize| Rect::new(x, 217.0 - 6.0 * j as f32, 11.0, 4.0);
            for j in 0..total {
                let c = if j < 6 {
                    AMBER
                } else if j < 13 {
                    LIVE
                } else {
                    COPPER
                };
                bar(p.list, cell(j), c);
            }
            if max > 0 {
                bar(p.list, Rect { h: 2.0, ..cell(max - 1) }, INK);
            }
        }
        for i in 0..2 {
            let r = Rect::new(33.0, 38.0 + 40.0 * i as f32, 18.0, 24.0);
            label(p, Font::Bold, r, Align::Middle, if i == 0 { AMBER } else { LIVE }, ["L", "R"][i]);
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
impl Metro {
    /// Slanted strokes have a horizontal shoulder as well. The two ends meet at
    /// the sample, even between a sudden peak and the next trough.
    fn trace(l: &mut List, samples: &[u8], y: f32, c: Rgba) {
        let dx = 264.0 / samples.len().saturating_sub(1).max(1) as f32;
        let at = |v: u8| y + (128.0 - v as f32) * (12.0 / 128.0);
        let mut x = 56.0;
        for pair in samples.windows(2) {
            let (a, b) = (at(pair[0]), at(pair[1]));
            let d = ((b - a) * 0.25).clamp(-0.9, 0.9);
            let u = x + dx;
            let corners = [(x + d, a - 0.85), (u + d, b - 0.85), (x - d, a + 0.85), (u - d, b + 0.85)];
            l.quad(ft_draw::Tex::NONE, Blend::Alpha, corners, [(0.0, 0.0); 4], [c; 4], [0.0; 4]);
            x = u;
        }
    }

    /// Each match comes out of the long tuning scale.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let y = at.middle().1;
        let trim = if chosen { LIVE } else { RULE };
        bar(p.list, Rect::new(at.x - 12.0, y - 1.0, 16.0, 2.0), trim);
        if chosen {
            put(p.list, &a::TUNE, 24.5, y + 0.5, LIVE);
        }
        let slot = Rect { h: at.h - 2.0, ..at };
        lay(p.list, if chosen { &a::PLATE } else { &a::SLOT }, RIM, slot, Rgba::WHITE);
        if chosen {
            bar(p.list, Rect::new(slot.x + 5.0, slot.y + 1.0, slot.w - 10.0, 1.0), LIVE);
        }
        let mut x = at.x + 31.0;
        let tall = at.h > 40.0;
        if tall {
            let side = at.h - 16.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 7.0, at.y + 7.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 16.0, y - 1.0), if chosen { LIVE } else { NOTE });
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..slot }, Align::Left, AMBER, &right);
        let line = Rect::new(x, y - if tall { 23.0 } else { 12.0 }, end - w - 10.0 - x, 21.0);
        name(p, Font::Title, line, Align::Left, if chosen { AMBER } else { INK }, row.name);
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r, COPPER);
        }
        if tall {
            return label(p, Font::Body, line.moved(0.0, 22.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

/// Sixty points of track per second at cruising speed.
/// One revolution of the phase is also a whole number of ripple periods.
#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    lit: [f32; 24],
    lyrics: bool,
}

const LAP: f32 = 720.0;
const ROOF: f32 = 2.75;
const POSTER: Rect = Rect::new(19.0, 31.0, 112.0, 112.0);

impl Above {
    fn coast(&mut self, seconds: f32) {
        self.phase += 60.0 * seconds * ease(self.stage.motor);
        if self.phase >= LAP {
            self.phase -= LAP;
        }
    }

    fn nose(&self) -> f32 {
        let x = 244.0 - self.phase;
        if x < -230.0 {
            x + LAP
        } else {
            x
        }
    }

    fn city(&self, l: &mut List) {
        build::behind(l, &a::SKY, 9.0);
        l.sprite(&a::TOWN, -8.0, 22.0, Rgba::WHITE, 6.5);
        for (i, &lit) in self.lit.iter().enumerate() {
            let h = (lit * 72.0 + 0.5) as u16;
            if h == 0 {
                continue;
            }
            let s =
                ft_draw::Sprite { x: a::WINDOWS.x + i as u16 * 10, y: a::WINDOWS.y + 72 - h, w: 10, h, ..a::WINDOWS };
            l.sprite(&s, 150.0 + 10.0 * i as f32, 100.0 - h as f32, Rgba::WHITE, 6.5);
        }
        // The reflection crosses under the piers. The highlights turn over in place.
        for i in 0..20 {
            let a = (self.phase + (i * 17) as f32) * (1.0 / 48.0);
            let t = a - a as u32 as f32;
            let w = 3.0 + (i * 5 % 9) as f32;
            let x = 282.0 + (i * 17 % 29) as f32 + 11.0 * t;
            let y = 126.0 + i as f32;
            let c = AMBER.fade(2.9 * t * (1.0 - t));
            l.rect(Rect::new(x, y, w, 1.0), c, 5.8);
        }
        let train = self.nose();
        l.sprite(&a::TRAIN, train, 97.0, Rgba::WHITE, 5.0);
        for i in 0..4 {
            let x = train + 23.0 + 50.0 * i as f32;
            for (j, (dx, w)) in [(0.0, 35.0), (6.0, 16.0), (10.0, 26.0), (19.0, 9.0)].into_iter().enumerate() {
                let y = 131.0 + j as f32 * 3.0;
                l.rect(Rect::new(x + dx, y, w, 1.0), LIVE.fade(0.39 - 0.07 * j as f32), 5.8);
            }
        }
        l.sprite(&a::VIADUCT, -8.0, 90.0, Rgba::WHITE, 4.5);

        l.sprite(&a::AERIAL, 307.0, 24.0, Rgba::WHITE, 1.5);
    }

    fn poster(&self, l: &mut List) {
        let s = &self.stage;
        if s.face.is_none() && s.fade >= 1.0 {
            l.sprite(&a::TANK, -8.0, 40.0, Rgba::WHITE, ROOF);
            return;
        }
        l.sprite(&a::ROOF, -8.0, 21.0, Rgba::WHITE, ROOF);
        let r = POSTER;
        let old = if s.face.is_none() { 1.0 - s.fade } else { 1.0 };
        for (face, c) in [(s.before.filter(|_| s.fade < 1.0), old), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    let at = [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
                    l.quad(tex, Blend::Alpha, at, uv, [Rgba::WHITE.fade(c); 4], [ROOF; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(r, p.fade(c), q.fade(c), ROOF),
                _ => l.sprite(&a::SLEEVE, r.x, r.y, Rgba::WHITE.fade(c), ROOF),
            }
        }
        l.shade(Rect { h: 4.0, ..r }, Rgba::BLACK.fade(0.27), Rgba::BLACK.fade(0.0), ROOF);
        for x in [30.0, 74.0, 117.0] {
            l.quad(
                ft_draw::Tex::NONE,
                Blend::Alpha,
                [(x - 5.0, 31.0), (x + 5.0, 31.0), (x - 17.0, 48.0), (x + 17.0, 48.0)],
                [(0.0, 0.0); 4],
                [AMBER.fade(0.19), AMBER.fade(0.19), AMBER.fade(0.0), AMBER.fade(0.0)],
                [ROOF; 4],
            );
        }
    }

    fn dial(&mut self, l: &mut List, t: &mut Type, now: &Now) {
        let x = 54.0 + 320.0 * build::over(now, None);
        l.sprite(&a::NEEDLE, x - 6.0, 207.0, Rgba::WHITE, 0.0);
        let title = Rect::new(25.0, 162.0, 249.0, 17.0);
        let s = &mut self.stage.title;
        let (lines, wait) = if t.large {
            let r = Rect { y: 162.0, h: 41.0, ..title };
            (1, build::told(l, t, r, r.w, Align::Left, [INK, AMBER, NOTE], now, s.since).1)
        } else {
            build::set_title(l, t, Font::Title, title, 16.0, Align::Left, INK, now.title, s.since)
        };
        s.drawn(wait);
        let details = Rect::new(25.0, if lines == 1 { 185.0 } else { 193.0 }, 249.0, 14.0);
        match (now.artist.is_empty(), now.album_name.is_empty()) {
            _ if t.large => {}
            (false, false) => {
                let w = (t.width(Font::Body, now.artist) as f32 + 1.0).min(146.0);
                let other = Rect { x: details.x + w + 15.0, w: details.w - w - 15.0, ..details };
                t.label(l, Font::Body, Rect { w, ..details }, Align::Left, AMBER, now.artist);
                t.label(l, Font::Body, other, Align::Left, NOTE, now.album_name);
                bar(l, Rect::new(details.x + w + 5.0, details.y + 6.0, 3.0, 2.0), COPPER);
            }
            (false, true) => t.label(l, Font::Body, details, Align::Left, AMBER, now.artist),
            (true, false) => t.label(l, Font::Body, details, Align::Left, NOTE, now.album_name),
            _ => {}
        }
        let time = words::time(now.ms);
        let end = Rect::new(287.0, 164.0, 91.0, 18.0);
        let clock = fit(t, &[Font::Title, Font::Body, Font::Small], end.w, &time);
        t.label(l, clock, end, Align::Middle, LIVE, &time);
        let format = fit(t, &[Font::Body, Font::Small], end.w, now.format);
        t.label(l, format, end.moved(0.0, 20.0), Align::Middle, AMBER, now.format);
        // A pair of dots inside the chrome lip, fed by the two receiver channels.
        for (i, power) in self.stage.loud.iter().enumerate() {
            bar(l, Rect::new(322.0 + 20.0 * i as f32, 153.0, 16.0, 2.0), RULE.mix(LIVE, *power));
        }
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::METRO
    }
    fn step(&mut self, m: &Moment) -> bool {
        let mut went = self.stage.step(m);
        let bands = if went.plays { m.model.bands() } else { [0.0; 24] };
        if self.stage.motor > 0.0 && m.run() > 0.0 {
            self.coast(m.run());
            went.moves = true;
        }
        for (lamp, to) in self.lit.iter_mut().zip(bands) {
            let to = if to.is_finite() { to.clamp(0.0, 1.0) } else { 0.0 };
            went.moves |= build::swing(lamp, to, m.dt, 0.12, 0.48);
        }
        went.moves
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.city(l);
        self.poster(l);
        l.sprite(&a::RECEIVER, -8.0, 150.0, Rgba::WHITE, 0.6);
        self.stage.title.hidden();
        if self.lyrics {
            return;
        }
        let now = m.model.now();
        if now.state == Playing::Nothing {
            let w = m.model.words();
            t.label(l, Font::Title, Rect::new(25.0, 163.0, 249.0, 41.0), Align::Middle, NOTE, w.not_playing);
            return t.label(l, Font::Title, Rect::new(287.0, 163.0, 91.0, 41.0), Align::Middle, LIVE, "FM");
        }
        self.dial(l, t, &now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Setting};

    #[test]
    fn rail_speed_does_not_depend_on_frame_count() {
        let mut a = Above::default();
        a.stage.motor = 1.0;
        for _ in 0..60 {
            for _ in 0..720 {
                a.coast(1.0 / 60.0);
            }
            assert_eq!(a.nose(), 244.0);
        }
        let mut b = Above::default();
        b.stage.motor = 1.0;
        for _ in 0..120 {
            a.coast(1.0 / 60.0);
            b.coast(1.0 / 90.0);
            b.coast(1.0 / 180.0);
        }
        assert!((a.nose() - b.nose()).abs() < 0.01);
        assert!((a.nose() - 124.0).abs() < 0.01);
    }

    #[test]
    fn both_pause_and_motion_off_let_the_windows_go_dark() {
        for pause in [true, false] {
            let mut demo = Demo::new();
            demo.state = Playing::Yes;
            demo.settings[Setting::Motion as usize] = 1;
            let mut view = Above::default();
            let step = |s: &mut Above, d: &Demo| {
                s.step(&Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 })
            };
            for _ in 0..90 {
                step(&mut view, &demo);
            }
            assert!(view.lit.iter().any(|v| *v > 0.01));
            let at = view.nose();
            if pause {
                demo.state = Playing::Paused;
            } else {
                demo.settings[Setting::Motion as usize] = 0;
            }
            for _ in 0..90 {
                step(&mut view, &demo);
            }
            assert_eq!(view.stage.motor, 0.0);
            assert_eq!(view.lit, [0.0; 24]);
            if pause {
                assert!(view.nose() < at);
            } else {
                assert_eq!(view.nose(), at);
            }
            let stopped = view.phase;
            for _ in 0..640 {
                assert!(!step(&mut view, &demo));
            }
            assert_eq!(view.phase, stopped);
        }
    }

    #[test]
    fn both_eyes_see_the_poster_within_the_roof_and_the_dial_within_the_set() {
        assert_eq!(POSTER.w, a::SLEEVE.w as f32);
        assert_eq!(POSTER.h, a::SLEEVE.h as f32);
        for eye in [-0.5, 0.0, 0.5] {
            let left = POSTER.x + eye * ROOF;
            let right = left + POSTER.w;
            assert!(left >= 0.0 && right < -8.0 + a::ROOF.w as f32 + eye * ROOF);
            assert!(54.0 - 6.0 > 16.0 + eye * 0.6 && 374.0 + 7.0 < 384.0 + eye * 0.6);
        }
    }
}
