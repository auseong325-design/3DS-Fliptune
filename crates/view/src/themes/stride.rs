// SPDX-License-Identifier: MIT
//! Stride — the departure board over a sunlit platform.
//! First the clock, its ivory numbers on split leaves. The destination
//! turns over in a wave. A glazed poster clips over the left upright.
//! A train passes under it at constant speed. Signal vanes take the sound,
//! a red wedge travels the length of the fascia with the song.
//! Below, square keys in the dispatcher's enamel desk, coloured like the
//! station signs. The index starts each group with one large initial.
//! Queue slips follow a bent route. Search uses the poster and timetable.
//! Sliders and sound levels are switch blades and banks of signal flags.
//! The plan drawers have folded lips and riveted pulls.
use crate::{
    art::{self, stride as a, stride_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Stride>::default() as _)
}

const INK: Rgba = Rgba::hex(0x132939);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x25535A);
const FAINT: Rgba = Rgba::hex(0x656D68);
const RULE: Rgba = Rgba::hex(0xA6B8AC);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xB52D14);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFBE9);

/// How far the pictures of `art/stride/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(209.0, 32.0, 45.0, 19.0),
    mix: Rect::new(258.0, 32.0, 52.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 32.0], end: 8.0, gap: 5.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x138479),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Stride {
    scene: Above,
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
        (Face::Own(_), _) => l.stretch(&a::SLEEVE, r, Rgba::WHITE, 0.0),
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

impl Stride {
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

impl Theme for Stride {
    fn name(&self) -> [&'static str; 2] {
        ["스트라이드", "Stride"]
    }
    fn group(&self) -> u16 {
        art::STRIDE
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
        if page == Page::Lyrics {
            bar(p.list, Rect::new(8.0, 32.0, 304.0, 166.0), PALE);
        }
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
            let c = if i == now { PALE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 2.0, 4.0, 60.0, 22.0), c, names[i]);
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
        if t.full.w > 0.0 {
            bar(p.list, Rect { y: line.y + 1.0, h: 5.0, ..t.full }, LIVE);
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
            put(p.list, sign, x, y - 4.0 + 4.0 * f.down as u32 as f32, if f.off { RULE } else { PALE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        if build::latched(at, value, feel) && !feel.down {
            build::reversed(p, at, text, &a::DARK, RIM, PALE);
            return join(p.list, from);
        }
        let r = cap(p.list, at, feel).inset(2.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, ink(feel), text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w {
                    let line = Rect { y: r.middle().1 - 11.0, h: 11.0, ..r };
                    label(p, Font::Small, line, Align::Middle, INK, text);
                    label(p, Font::Small, line.moved(0.0, 11.0), Align::Middle, c, v);
                } else {
                    label(p, f, one, Align::Left, INK, text);
                    label(p, g, two, Align::Left, c, v);
                }
            }
        }
        join(p.list, from);
    }
    fn button(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if text == p.words.throw {
            let r = cap(p.list, at, feel);
            put(p.list, &a::CANCEL, r.x + r.w - 14.0, r.middle().1, LIVE);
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
        let queue = p.page == Page::Queue;
        if queue && at.x < PLACES.rows[0].x {
            // Print only on the part uncovered by the sliding ticket.
            let field = PLACES.rows[p.large as usize];
            let gap = Rect::new(at.x + at.w, at.y, field.x - at.x, at.h);
            p.list.clip(Some(field));
            bar(p.list, gap, LIVE);
            if gap.w >= p.letters.width(Font::Small, p.words.remove) as f32 + 4.0 {
                label(p, Font::Small, gap, Align::Middle, PALE, p.words.remove);
            } else if gap.w >= 18.0 {
                put(p.list, &a::CANCEL, gap.middle().0, gap.middle().1, PALE);
            }
            p.list.clip(p.clip);
        }
        let carried = queue && feel.down && feel.t > 0.0;
        let selected = feel.chosen || feel.down;
        let offset = if selected && !queue { 4.0 * ease(feel.t) } else { 0.0 };
        let r = Rect { x: at.x + offset, w: at.w - offset, h: at.h - if queue { 2.0 } else { 1.0 }, ..at };
        p.list.nine(if selected { &a::PICK } else { &a::SLIP }, r, Rgba::WHITE, 0.0);
        let heads = p.m.model.heads(p.shelf);
        let indexed = !queue && !heads.is_empty() && matches!(row.kind, Kind::Song(_)) && row.number == 0;
        let mut shape = SHAPE;
        if indexed || queue {
            shape.name = [33.0; 2];
            shape.sign = 16.0;
        }
        // With large type the tag itself is the stop. Keep the space beside it for the artist.
        if !p.large && queue && row.pushed && !row.playing && !row.past {
            shape.sign = 29.0 + p.letters.width(Font::Body, p.words.next) as f32 * 0.5;
        }
        let x = build::row(p, r, row, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        let sy = x.sign.1;
        if queue {
            let sx = r.x + 16.0;
            // The line changes track at the song being played.
            let top = if row.past || row.playing { sx - 6.0 } else { sx + 3.0 };
            let bottom = if row.past { sx - 6.0 } else { sx + 3.0 };
            let route = if row.past { FAINT } else { LIVE };
            let tag = x.next.filter(|_| p.large);
            let above = tag.map_or(sy - 5., |r| r.y);
            let below = tag.map_or(sy + 5., |r| r.y + r.h);
            if p.index > 0 && !carried {
                bar(p.list, Rect::new(top - 1.0, at.y, 2.0, above - at.y), route);
            }
            if p.index + 1 < p.m.model.rows(p.shelf) && !carried {
                bar(p.list, Rect::new(bottom - 1.0, below, 2.0, at.y + at.h - below), route);
            }
            if row.playing {
                bar(p.list, Rect::new(top - 2.0, sy - 5.0, 10.0, 10.0), LIVE);
                bar(p.list, Rect::new(top + 5.0, sy - 3.0, 6.0, 6.0), LIVE);
                put(p.list, &a::PLAYS, sx + 6.0, sy, LIVE);
            } else if x.front == Front::Heard {
                self.sign(p, x.front, (top, sy), note);
            } else if tag.is_none() {
                bar(p.list, Rect::new(top - 3.0, sy - 4.0, 6.0, 8.0), route);
            }
        } else if indexed {
            if let Ok(i) = heads.binary_search_by_key(&p.index, |h| h.row) {
                label(p, Font::Title, Rect::new(r.x + 2.0, r.y, 21.0, r.h), Align::Middle, LIVE, heads[i].letter);
            }
            if row.playing {
                self.sign(p, x.front, (r.x + 25.0, sy), LIVE);
            }
        } else {
            self.sign(p, x.front, x.sign, note);
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, LIVE);
        }
        if let Some(r) = x.next {
            bar(p.list, r, INK);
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
        bar(p.list, r, if feel.down { NOTE } else { INK });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, PALE, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        put(p.list, &a::EMPTY, 160.0, 106.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if matches!(p.page, Page::Search | Page::Drawer) {
            lay(p.list, &a::PLATE, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y - 3.0, RULE);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y - 3.0 + 4.0 * feel.down as u32 as f32, PALE);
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
        let picture = match (kind, feel.down) {
            (_, true) => &a::KEY_DOWN,
            (KeyKind::Go, _) => &a::TAG,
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
        let field = at::TYPED;
        let start = if p.naming {
            10.0
        } else {
            put(p.list, &a::LENS, field.x + 14.0, field.middle().1, NOTE);
            27.0
        };
        let r = Rect::new(field.x + start, field.y, field.w - start - 14.0, field.h);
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
        build::behind(p.list, &a::HALL, 0.0);
        let all = Rect::new(12.0, 40.0, 376.0, 160.0);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200.0, 83.0, Rgba::WHITE);
                lay(p.list, &a::PLATE, RIM, Rect::new(27.0, 129.0, 346.0, 57.0), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 133.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                label(p, Font::Body, Rect::new(30.0, 159.0, 340.0, 18.0), Align::Middle, NOTE, text);
                p.list.sprite(&a::TRAIN, 0.0, 207.0, Rgba::WHITE, 0.0);
                p.list.sprite(&a::TRAIN, 256.0, 207.0, Rgba::WHITE, 0.0);
                return;
            }
            [(row, hit)] => {
                p.list.nine(&a::SLIP, Rect::new(18.0, 48.0, 144.0, 144.0), Rgba::WHITE, 0.0);
                let pic = Rect::new(26.0, 56.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                p.list.sprite(&a::GLASS, pic.x, pic.y, Rgba::WHITE, 0.0);
                p.list.nine(&a::PICK, Rect::new(168.0, 48.0, 214.0, 38.0), Rgba::WHITE, 0.0);
                let r = Rect::new(177.0, 57.0, 196.0, 20.0);
                let f = p.letters.larger(Font::Title, r.w, row.name);
                let about = build::about(p, row);
                let mut small = build::one_size(p.letters, r.w, &about);
                if p.letters.width(f, row.name) as f32 <= r.w {
                    name(p, f, r, Align::Left, INK, row.name);
                    if let Some(r) = build::hit(p.letters, f, r, row.name, hit) {
                        bar(p.list, r, LIVE);
                    }
                } else {
                    let f = Font::Body;
                    small = f;
                    let lines = build::even(p.letters, f, row.name, r.w, 2);
                    let top = 67.0 - 8.0 * lines.len() as f32;
                    for (i, part) in lines.into_iter().enumerate() {
                        let line = Rect { y: top + 16.0 * i as f32, h: 16.0, ..r };
                        label(p, f, line, Align::Left, INK, &ft_text::turn::line(row.name, part.clone()));
                        if let Some((x, end)) = build::under(p.letters, f, r.w, row.name, part, hit) {
                            bar(p.list, Rect::new(r.x + x, line.y + 15.0, (end - x).max(1.0), 1.0), LIVE);
                        }
                    }
                }
                for (i, s) in about.iter().enumerate() {
                    let line = r.moved(0.0, 35.0 + 24.0 * i as f32);
                    p.list.nine(&a::SLIP, Rect::new(168.0, line.y - 1.0, 214.0, 23.0), Rgba::WHITE, 0.0);
                    label(p, small, line, Align::Left, NOTE, s);
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 26.0)).enumerate() {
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
        let left = if !feel.on && p.letters.width(Font::Small, text) as f32 > at.w - 34.0 { 18.0 } else { 26.0 };
        let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], at.w - left - 8.0, text);
        name(p, f, Rect::new(at.x + left, at.y, at.w - left - 8.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, RULE);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        // Use the margins too when translated controls leave only a narrow column.
        let r = if p.letters.width(Font::Small, text) as f32 > r.w {
            Rect { x: r.x - 5.0, w: (r.w + 8.0).max(0.0), ..r }
        } else {
            r
        };
        let font = fit(p.letters, &[f, Font::Body, Font::Small], r.w, text);
        if p.letters.width(font, text) as f32 > r.w && r.w > 8.0 {
            for (i, part) in build::even(p.letters, font, text, r.w, 2).into_iter().enumerate() {
                let line = Rect { y: r.middle().1 - 11.0 + 11.0 * i as f32, h: 11.0, ..r };
                label(p, font, line, Align::Left, INK, &ft_text::turn::line(text, part));
            }
        } else {
            name(p, font, r, Align::Left, INK, text);
        }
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
        let f = fit(p.letters, &[build::noted(p, text), Font::Body, Font::Small], 276.0, text);
        let wrap = p.letters.width(f, text) > 276;
        let (r, clip) = build::note(p, text, if wrap { 32.0 } else { 23.0 }, t);
        p.list.clip(Some(clip));
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let inner = Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h);
        if wrap {
            for (i, part) in build::even(p.letters, f, text, inner.w, 2).into_iter().enumerate() {
                let line = Rect { y: inner.y + 4.0 + i as f32 * 12.0, h: 12.0, ..inner };
                label(p, f, line, Align::Middle, PALE, &ft_text::turn::line(text, part));
            }
        } else {
            label(p, f, inner, Align::Middle, PALE, text);
        }
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        bar(p.list, Rect::new(-8.0, 0.0, 416.0, 22.0), INK);
        bar(p.list, Rect::new(-8.0, 21.0, 416.0, 1.0), YELLOW);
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
            bar(p.list, Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0), if c.low { YELLOW } else { PALE });
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 157.0, 380.0, 70.0);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [PALE, YELLOW], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, PALE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, PALE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        let c = YELLOW.fade(0.4 + 0.6 * t);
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
            bar(p.list, Rect::new(x - 2.0, r.y + 6.0, 4.0, 104.0), INK);
            bar(p.list, Rect::new(x - 1.0, r.y + 7.0, 1.0, 101.0), NOTE);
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
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        build::behind(p.list, &a::HALL, 0.0);
        let _ = at;
        for (j, wave) in [left, right].into_iter().enumerate() {
            let y = 58.0 + j as f32 * 34.0;
            let ink = if j == 0 { YELLOW } else { Rgba::hex(0x5be0c1) };
            let v = levels[j] as f32 / 255.0;
            p.list.nine(&a::SLIP, Rect::new(15.0, y - 15.0, 28.0, 30.0), PALE.mix(YELLOW, v), 0.0);
            label(p, Font::Title, Rect::new(15.0, y - 15.0, 28.0, 30.0), Align::Middle, INK, ["L", "R"][j]);
            bar(p.list, Rect::new(49.0, y - 15.0, 336.0, 30.0), INK);
            let sprite = a::BLANK;
            let uv = [(sprite.x as f32 + 1.0, sprite.y as f32 + 1.0); 4];
            let step = 332.0 / wave.len().saturating_sub(1).max(1) as f32;
            for (i, pair) in wave.windows(2).enumerate() {
                let x = 51.0 + i as f32 * step;
                let y0 = y + (128.0 - pair[0] as f32) * 0.099;
                let y1 = y + (128.0 - pair[1] as f32) * 0.099;
                let w = (y1 - y0).clamp(-step, step) * 0.2;
                p.list.quad(
                    sprite.tex,
                    Blend::Alpha,
                    [(x + w, y0 - 1.0), (x + step + w, y1 - 1.0), (x - w, y0 + 1.0), (x + step - w, y1 + 1.0)],
                    uv,
                    [ink; 4],
                    [0.0; 4],
                );
            }
        }
        for i in 0..24 {
            let x = 21.0 + i as f32 * 15.0;
            let h = 8.0 + 76.0 * bands[i] as f32 / 255.0;
            let peak = 8.0 + 76.0 * peaks[i] as f32 / 255.0;
            let c = [Rgba::hex(0xe95330), YELLOW, Rgba::hex(0x21bfab)][i / 8];
            p.list.stretch(&a::VANE, Rect::new(x, 111.0, 13.0, 86.0), INK, 0.0);
            p.list.stretch(&a::VANE, Rect::new(x, 197.0 - h, 13.0, h), c, 0.0);
            p.list.stretch(&a::VANE, Rect::new(x, 192.0 - peak, 13.0, 5.0), PALE, 0.0);
        }
        for (i, v) in levels.iter().enumerate() {
            let x = 16.0 + i as f32 * 192.0;
            for k in 0..18 {
                let c = if k < build::lit(*v, 18) {
                    if k < 14 {
                        PETROL
                    } else {
                        LIVE
                    }
                } else {
                    RULE
                };
                p.list.stretch(&a::VANE, Rect::new(x + k as f32 * 10.0, 220.0, 8.0, 14.0), c, 0.0);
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
impl Stride {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        p.list.nine(if chosen { &a::PICK } else { &a::SLIP }, Rect { h: at.h - 2.0, ..at }, Rgba::WHITE, 0.0);
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 14.0;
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
        let w = (p.letters.width(Font::Body, &right) as f32).min(112.0);
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, NOTE, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: (at.h - 2.0).min(28.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 25.0) } else { line };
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

/// The train and the two split-flap cassettes share one clock.
#[derive(Default)]
struct Above {
    stage: Stage,
    travel: f32,
    change: f32,
    second: u32,
    flip: f32,
}

const LEAVES: [ft_draw::Sprite; 12] = [
    a::LEAF0,
    a::LEAF1,
    a::LEAF2,
    a::LEAF3,
    a::LEAF4,
    a::LEAF5,
    a::LEAF6,
    a::LEAF7,
    a::LEAF8,
    a::LEAF9,
    a::LEAF10,
    a::LEAF11,
];
const YELLOW: Rgba = Rgba::hex(0xffc637);
const PETROL: Rgba = Rgba::hex(0x00796c);

fn clock_text(ms: u32) -> words::Short {
    if ms < 600_000 {
        build::short(format_args!("0{}", &*words::time(ms)))
    } else {
        words::time(ms)
    }
}

fn clock(l: &mut List, now: &Now, flip: f32) {
    let time = clock_text(now.ms);
    let old = clock_text(now.ms.saturating_sub(1000));
    let blank = now.state == Playing::Nothing;
    let n = time.len();
    let width = libm::floorf(154.0 / n as f32);
    let h = 50.0_f32.min(2.0 * width);
    let y = 74.0 - h / 2.0;
    let index = |v: u8| (v - b'0') as usize;
    for (i, v) in time.bytes().enumerate() {
        let x = libm::floorf(234.0 - width * n as f32 / 2.0) + i as f32 * width;
        let next = if blank { 11 } else { index(v) };
        let prev = if old.len() == n { index(old.as_bytes()[i]) } else { 11 };
        let at = Rect::new(x, y, width, h);
        let phase = ((flip - 0.022 * (n - i - 1) as f32) * 5.5).clamp(0.0, 1.0);
        if blank || prev == next || phase >= 1.0 {
            l.stretch(&LEAVES[next], at, Rgba::WHITE, 0.0);
            continue;
        }
        // Behind the turning leaf the new top and the old foot already show.
        let half = |digit: usize, bottom: bool| {
            let mut s = LEAVES[digit];
            s.h /= 2;
            if bottom {
                s.y += s.h;
            }
            s
        };
        let mid = y + h / 2.0;
        l.stretch(&half(next, false), Rect { h: h / 2.0, ..at }, Rgba::WHITE, 0.0);
        l.stretch(&half(prev, true), Rect { y: mid, h: h / 2.0, ..at }, Rgba::WHITE, 0.0);
        let fall = 2.0 * phase - 1.0;
        let high = fall.abs() * h / 2.0;
        if high >= 0.5 {
            let piece = if fall < 0.0 { half(prev, false) } else { half(next, true) };
            l.stretch(
                &piece,
                Rect { y: if fall < 0.0 { mid - high } else { mid }, h: high, ..at },
                INK.mix(Rgba::WHITE, 0.4 + 0.6 * fall.abs()),
                0.0,
            );
        }
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::STRIDE
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let since = self.stage.title.since;
        let went = self.stage.step(m);
        if m.model.now().state == Playing::Paused && !went.new {
            self.stage.title.since = since;
            self.stage.title.hidden();
        }
        let second = m.model.now().ms / 1000;
        if went.new {
            self.change = if went.first || !went.plays { 1.0 } else { 0.0 };
        }
        if !went.plays || went.new || second != self.second {
            self.flip = if went.plays && !went.new && second == self.second + 1 { 0.0 } else { 1.0 };
            self.second = second;
        }
        if !went.plays {
            self.change = 1.0;
        }
        self.flip = (self.flip + m.run()).min(1.0);
        self.change = (self.change + m.run()).min(1.0);
        self.travel += m.run() * ease(self.stage.motor) * 48.0;
        if self.travel >= 256.0 {
            self.travel -= 256.0;
        }
        went.moves || self.stage.motor > 0.0
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.0);
        for i in 0..3 {
            l.sprite(&a::TRAIN, 256.0 * i as f32 - self.travel, 200.0, Rgba::WHITE, 0.0);
        }
        let pic = Rect::new(6.0, 47.0, 128.0, 128.0);
        let s = &mut self.stage;

        for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((t, uv))) => {
                    let p = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(t, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [0.0; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.0),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 0.0),
            }
        }
        if now.state == Playing::Nothing {
            put(l, &a::EMPTY, 70.0, 114.0, Rgba::WHITE);
        }
        l.sprite(&a::GLASS, pic.x, pic.y, Rgba::WHITE, 0.0);
        clock(l, &now, self.flip);
        let loud = (s.loud[0] + s.loud[1]) * 0.5;
        for i in 0..9 {
            let amount = (9.0 * loud - i as f32).clamp(0.0, 1.0);
            let h = 9.0 + 23.0 * amount;
            let c = if i < 6 {
                PALE
            } else if i < 8 {
                YELLOW
            } else {
                Rgba::hex(0xff5830)
            };
            l.stretch(
                &a::VANE,
                Rect::new(323.0 + 7.5 * i as f32, 95.0 - h, 6.5, h),
                INK.mix(c, 0.36 + 0.64 * amount),
                0.0,
            );
        }
        s.title.hidden();
        let dest = Rect::new(165.0, 110.0, 222.0, 40.0);
        if now.state == Playing::Nothing {
            // The closed legend shows the fascia of the train.
            bar(l, Rect::new(155.0, 159.0, 241.0, 31.0), PETROL);
            for x in [162.0, 176.0, 190.0, 204.0] {
                l.stretch(&a::VANE, Rect::new(x, 162.0, 11.0, 25.0), YELLOW, 0.0);
            }
            t.label(l, Font::Title, dest, Align::Middle, PALE, m.model.words().not_playing);
            return;
        }
        let wide = t.width(Font::Title, now.title) as f32;
        if wide <= dest.w / 2.0 {
            let r = t.centre(Font::Title, Rect::new(0.0, 0.0, 111.0, 20.0));
            t.twice(l, Font::Title, dest.x, dest.y + 2.0 * r.y, PALE, now.title);
        } else if t.large {
            let (r, now) = (Rect { y: 109.0, h: 42.0, ..dest }, Now { artist: "", album_name: "", ..now });
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [PALE; 3], &now, s.title.since);
            if now.state != Playing::Paused {
                s.title.drawn(wait);
            }
        } else {
            let r = if wide <= dest.w { t.centre(Font::Title, dest) } else { Rect { y: 112.0, ..dest } };
            let (_, wait) = build::set_title(l, t, Font::Title, r, 20.0, Align::Left, PALE, now.title, s.title.since);
            if now.state != Playing::Paused {
                s.title.drawn(wait);
            }
        }
        if self.change < 0.48 {
            for i in 0..9 {
                let t = (self.change - 0.03 * i as f32).clamp(0.0, 0.24) / 0.24;
                let x = 159.0 + 26.0 * i as f32;
                if t < 1.0 {
                    let h = 21.0 * (1.0 - t);
                    bar(l, Rect::new(x, 130.0 - h, 25.0, h), INK.mix(RULE, t * 0.5));
                    bar(l, Rect::new(x, 130.0, 25.0, h), INK);
                }
            }
        }
        let line = Rect::new(161.0, 158.0, 227.0, 14.0);
        // two lines of larger letters have no room here, one with both names has
        let up = t.up(Font::Body);
        let wide = t.width(up, now.artist) as f32 + 1.0;
        let gap = if now.artist.is_empty() { 0.0 } else { 14.0 };
        if t.large && wide + gap + t.width(up, now.album_name) as f32 <= line.w {
            let r = t.centre(up, Rect { h: 27.0, ..line });
            t.draw_in(l, up, r, Align::Left, INK, now.artist);
            t.draw_in(l, up, r.moved(wide + gap, 0.0), Align::Left, NOTE, now.album_name);
        } else {
            t.label(l, Font::Bold, line, Align::Left, INK, now.artist);
            t.label(l, Font::Body, line.moved(0.0, 14.0), Align::Left, NOTE, now.album_name);
        }
        bar(l, Rect::new(320.0, 45.0, 74.0, 15.0), INK);
        t.label(l, Font::Small, Rect::new(321.0, 46.0, 72.0, 12.0), Align::Middle, PALE, now.format);
        l.sprite(&a::WEDGE, 156.0 + 210.0 * build::over(&now, None), 185.0, Rgba::WHITE, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Setting};

    #[test]
    fn carriage_keeps_its_speed_and_comes_to_rest() {
        let mut d = Demo::new();
        d.state = Playing::Yes;
        d.settings[Setting::Motion as usize] = 1;
        let mut s = Above::default();
        let run = |s: &mut Above, d: &Demo, n, dt| {
            let frame = Moment { model: d, dt, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            for _ in 0..n {
                s.step(&frame);
            }
            s.step(&frame)
        };
        run(&mut s, &d, 59, 1.0 / 60.0);
        let x = s.travel;
        run(&mut s, &d, 29, 1.0 / 30.0);
        assert!((s.travel - x - 48.0).abs() < 0.001);
        run(&mut s, &d, 59, 1.0 / 60.0);
        assert!((s.travel - x - 96.0).abs() < 0.001);
        let since = s.stage.title.since;
        s.stage.title.drawn(0.002);
        d.state = Playing::Paused;
        assert!(!run(&mut s, &d, 59, 1.0 / 60.0));
        let stopped = s.travel;
        assert!(!run(&mut s, &d, 59, 1.0 / 60.0));
        assert_eq!(s.travel, stopped);
        assert_eq!(s.stage.title.since, since);
        assert_eq!(s.rest(), u32::MAX);
    }

    #[test]
    fn clock_can_grow_an_hour_field() {
        for (ms, text) in
            [(0, "00:00"), (599_999, "09:59"), (600_000, "10:00"), (3_600_000, "1:00:00"), (u32::MAX, "1193:02:47")]
        {
            assert_eq!(&*clock_text(ms), text);
        }
    }
}
