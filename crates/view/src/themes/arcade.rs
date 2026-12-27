// SPDX-License-Identifier: MIT
//! Bit Arcade
//!
//! An ice-blue seaside arcade cabinet. Its amber centre switch gets the first look.
//! The blue starburst on the deck runs down behind the three key wells.
//! Initials and times share a score board with dotted leaders and a robot cursor.
//! In the queue, tokens wait in the coin slide. The letter keys enter initials.
//! Two banks of bulbs frame a monitor overlooking a harbour freight line.
//! A headphone robot paces the sleepers, jumping to bass attacks.
//! Its route follows the song. The prize hangs from a gantry above the track.
//! Search awards prizes. With no match the robot waits at the depot.
//! The record boxes are blue freight bins with reinforced rims and printed tickets.
//! The sound page plots two live traces above stacks of cargo.
use crate::{
    art::{self, arcade as a, arcade_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Type};

const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Arcade>::default() as _)
}

const INK: Rgba = Rgba::hex(0x102660);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x15498B);
const FAINT: Rgba = Rgba::hex(0x50729B);
const RULE: Rgba = Rgba::hex(0xA3D7FB);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x0F47BA);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xF4FFFF);
/// The ground of the lists
const PAPER: Rgba = Rgba::hex(0xEFFFFF);

/// How far the pictures of `art/arcade/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [0.; 4];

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
    room_z: 0.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x77CEFF),
    shadow: a::SPOT,
    label: a::TICKET,
    tag: a::TICKET,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Arcade {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// A missing cover always uses the headphone portrait.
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
    // a low key has a thin edge below, so that large letters stand on its face
    let low = r.h <= 22.;
    lay(
        l,
        match (down, feel.on || feel.chosen) {
            (true, _) if low => &a::LOW_DOWN,
            (true, _) => &a::KEY_DOWN,
            (_, true) if low => &a::LOW_GOLD,
            (_, true) => &a::GOLD,
            _ if low => &a::LOW,
            _ => &a::KEY,
        },
        RIM,
        r,
        if feel.off { RULE } else { Rgba::WHITE },
    );
    r.moved(0.0, down as u32 as f32 - 1.)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Arcade {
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
        put(p.list, s, x, y, if f == Front::Plays { LIVE } else { c });
    }
}

impl Theme for Arcade {
    fn name(&self) -> [&'static str; 2] {
        ["비트 아케이드", "Bit Arcade"]
    }
    fn group(&self) -> u16 {
        art::ARCADE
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
        if matches!(page, Page::Settings | Page::Queue | Page::Shelf) {
            // Broad sheets hide the centre of the enamel. Keep that rectangle last
            // in the same order so an opaque sheet can omit it without a redraw.
            for (x, y, w, h) in
                [(0, 0, 320, 64), (0, 176, 320, 64), (0, 64, 32, 112), (288, 64, 32, 112), (32, 64, 256, 112)]
            {
                let part = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
                p.list.sprite(&part, x as f32, y as f32, Rgba::WHITE, 0.);
            }
        } else {
            p.list.sprite(g, 0., 0., Rgba::WHITE, 0.);
        }
        p.list.blend(Blend::Alpha);
        if page == Page::Lyrics {
            // A lyric can wrap right through the shelf's header seam.
            bar(p.list, Rect::new(9., 31., 302., 25.), Rgba::hex(0xeeffff));
        }
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let down = feel[i].down;
            let (s, tint, c) = match (i == now, down) {
                // the present one opens the kinds of lists
                (true, true) => (&a::TAB_ON, Rgba::hex(0xa8b4e0), PALE),
                (true, _) => (&a::TAB_ON, Rgba::WHITE, PALE),
                (_, true) => (&a::TAB_DOWN, Rgba::WHITE, INK),
                _ => (&a::TAB, Rgba::WHITE, NOTE),
            };
            p.list.sprite(s, r.x, 0.0, tint, 0.0);
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 4.0, 2.0 + down as u32 as f32, 56.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            put(p.list, &a::BOT, 28., 53., Rgba::WHITE);
            let r = Rect::new(48., 42.0, 248., 22.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        bar(p.list, line, INK);
        for i in 0..34 {
            bar(p.list, Rect::new(line.x + 2. + 8. * i as f32, line.y + 1., 7., 5.), RULE);
        }
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        bar(p.list, t.full.inset(1.0), Rgba::hex(0xffbe12));
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, if grab.is_some() { &a::GRABBED } else { &a::KNOB }, t.knob, 62.5, Rgba::WHITE);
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
            put(p.list, sign, x, y - 4. + if f.down { 6. } else { 0. }, if f.off { FAINT } else { INK });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        if build::latched(at, value, feel) && !feel.down {
            build::reversed(p, at, text, &a::DARK, RIM, PALE);
            return join(p.list, from);
        }
        let r = cap(p.list, at, feel).inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, ink(Feel { on: false, ..feel }), text);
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
        let queue = p.page == Page::Queue;
        let selected = feel.chosen || carried;
        if p.page == Page::Search && !(selected || feel.down) {
            // answers lie on paper, not on the plate of the keys
            bar(p.list, at, PAPER);
        }
        if selected || queue || feel.down {
            let slab = if selected {
                &a::CURSOR
            } else if feel.down {
                &a::KEY_DOWN
            } else {
                &a::SLIP
            };
            lay(p.list, slab, RIM, Rect { h: at.h - 1., ..at }, Rgba::WHITE);
        }
        let mark = selected && !queue && row.playing && matches!(row.kind, Kind::Song(_));
        let mut shape = SHAPE;
        if mark {
            shape.name = [38., 38.];
        }
        if queue && row.pushed && !row.playing && !row.past {
            shape.sign = 26. + 0.5 * p.letters.width(Font::Body, p.words.next) as f32;
        }
        let x = build::row(p, at, row, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        let (sx, sy) = x.sign;
        if !queue && selected && x.inside.is_none() && !matches!(x.front, Front::Up | Front::Number(_)) {
            put(p.list, &a::BOT, sx, sy, Rgba::WHITE);
            if mark {
                put(p.list, &a::PLAYS, sx + 15., sy, LIVE);
            }
        } else if queue && matches!(x.front, Front::Kind(_)) {
            put(p.list, &a::COIN, sx, sy, Rgba::WHITE);
        } else {
            self.sign(p, x.front, x.sign, note);
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        if !queue && !x.right.is_empty() {
            let (left, font, word) = x.note.map_or((x.name.x, x.font, x.text), |r| (r.x, Font::Body, row.note));
            let mut dot = left + p.letters.width(font, word) as f32 + 6.;
            let end = x.star.map_or(x.tail.x, |s| s.0 - 6.) - 6.;
            while dot < end {
                bar(
                    p.list,
                    Rect::new(dot, libm::floorf(sy) + 2., 2., 2.),
                    if selected { Rgba::hex(0xdb9217) } else { RULE },
                );
                dot += 6.;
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
            put(p.list, &a::COIN, at.x + 13., sy, Rgba::WHITE);
            bar(p.list, Rect { y: r.y - 1., h: r.h + 2., ..r }, INK);
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, NOTE);
        }
        if let Some(t) = push {
            let text = if t.feel.on { p.words.pushed } else { p.words.push };
            // 다음에 lies on the row; 넣음 has gone into it
            let r = cap(p.list, t.at, t.feel);
            let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], r.w - 6.0, text);
            label(p, f, r, Align::Middle, if t.feel.on { LIVE } else { INK }, text);
        }
        if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        bar(p.list, r, if feel.down { LIVE } else { INK });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), Rgba::hex(0xffdd34));
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { INK } else { PALE }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        p.list.stretch(&a::DOCK, Rect::new(80., 72., 160., 68.), Rgba::WHITE, 0.);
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
            let c = match (feel.on, feel.down) {
                (true, true) => Rgba::hex(0xf0b424),
                (true, _) => LEMON,
                _ => RULE,
            };
            bar(p.list, at, c);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::COIN, at.x + 10.0, at.y + at.h / 2.0, Rgba::WHITE);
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
        if !p.naming {
            put(p.list, &a::BOT, 24., 44., Rgba::WHITE);
        }
        let r = Rect::new(at::TYPED.x + 32.0, at::TYPED.y, at::TYPED.w - 46.0, at::TYPED.h);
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
        monitor(p.list);
        let all = Rect::new(18., 42., 364., 156.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                waiting(p.list);
                let w = (p.letters.width(Font::Title, typed) as f32 + 32.).clamp(148., 366.);
                lay(p.list, &a::DISPLAY, RIM, Rect::new(200. - w / 2., 60., w, 52.), Rgba::WHITE);
                label(p, Font::Title, Rect::new(30., 66., 340., 20.), Align::Middle, LEMON, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30., 88., 340., 16.), Align::Middle, PALE, text);
            }
            [(row, hit)] => {
                signboard(p.list);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), PRIZE);
                // the sign holds the name and the artist; what else is known hangs below it
                let r = Rect::new(164., 60., 196., 19.);
                let mut details = build::about(p, row);
                let end = build::only(p, r.moved(0., -4.), 44., row.name, hit, [LEMON, ICE]);
                let on_sign = if end > 20. { 1 } else { 2 };
                for (i, text) in details.iter().take(on_sign).enumerate() {
                    let up = if end > 40. { 3. } else { 0. };
                    label(p, Font::Body, r.moved(0., end - 2. - up + 17. * i as f32), Align::Left, PALE, text);
                }
                details.drain(..on_sign.min(details.len()));
                if let Some(last) = details.get(2).cloned() {
                    details.truncate(2);
                    details[1] = [&details[1], " · ", &last].concat();
                }
                if !details.is_empty() {
                    let tag = Rect::new(160., 138., 204., 48.);
                    lay(p.list, &a::DISPLAY, RIM, tag, Rgba::WHITE);
                    put(p.list, &a::COIN, 178., 162., Rgba::WHITE);
                    let head = build::only_lines(p.letters, r.w, 44., row.name).0;
                    let f = if head == Font::Body { head } else { build::one_size(p.letters, 162., &details) };
                    let top = 161. - 9. * details.len() as f32;
                    for (i, text) in details.iter().enumerate() {
                        let r = Rect::new(194., top + 18. * i as f32, 162., 19.);
                        label(p, f, r, Align::Left, ICE, text);
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 26.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let r = Rect::new(14., 200., 372., 24.);
        lay(p.list, &a::DISPLAY, RIM, r, Rgba::WHITE);
        label(p, Font::Body, r, Align::Middle, LEMON, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        if t >= 1.
            && matches!(p.page, Page::Settings | Page::Queue | Page::Shelf)
            && at.x <= 26.
            && at.y <= 58.
            && at.x + at.w >= 294.
            && at.y + at.h >= 182.
        {
            for cmd in &mut p.list.cmds {
                if let Cmd::Tris { tex, blend: Blend::Solid, count, .. } = cmd {
                    if *tex == a::G_LIST.tex && *count == 30 {
                        *count = 24;
                    }
                    break;
                }
            }
        }
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if text.is_empty() {
            // the details of a song are written on the plate itself
            if feel.chosen || feel.down {
                bar(p.list, r, if feel.down { LEMON } else { RULE });
            }
            return join(p.list, from);
        }
        if feel.chosen || feel.down {
            cap(p.list, r, Feel { chosen: false, ..feel });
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
        if feel.on || feel.down || feel.chosen {
            lay(p.list, &a::GOLD, RIM, at, Rgba::WHITE);
            if feel.on {
                put(p.list, &a::COIN, picture.x + 3., picture.y + 6., Rgba::WHITE);
            }
        }
        label(p, Font::Body, at, Align::Middle, INK, text);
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
            label(p, Font::Body, line(56.0, 150.0), Align::Left, ICE, s);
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
            bar(p.list, Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0), if c.low { LEMON } else { PALE });
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 150.0, 380.0, 74.0);
        lay(p.list, &a::DISPLAY, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + 2. + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [ICE, LEMON], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, ICE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, ICE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        let c = LEMON.fade(0.4 + 0.6 * t);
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
            bar(p.list, Rect::new(x - 3., r.y + 5., 6., 106.), INK);
            bar(
                p.list,
                Rect::new(x - 1., build::slider(*r, gains[i]), 2., r.y + 111. - build::slider(*r, gains[i])),
                ICE,
            );
            let held = feel[i].chosen || feel[i].down;
            let y = build::slider(*r, gains[i]);
            put(p.list, &a::FADER, x, y, if on || held { Rgba::WHITE } else { RULE });
            bar(p.list, Rect::new(x - 6., y - 1., 12., 2.), INK);
            if held {
                bar(p.list, Rect::new(x - 13., r.y + 115., 26., 16.), LEMON);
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
        at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        monitor(p.list);
        let (x, w) = (38., 336.);
        bar(p.list, Rect::new(14., 42., 372., 178.), Rgba::hex(0x081944));
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = 64. + j as f32 * 38.;
            let c = if j == 0 { ICE } else { LEMON };
            label(p, Font::Bold, Rect::new(at.x + 6., y - 10., 16., 20.), Align::Middle, c, ["L", "R"][j]);
            let dx = w / points.len().saturating_sub(1).max(1) as f32;
            let ordinate = |v: u8| y + (128. - v as f32) * 0.12;
            let uv = [(a::BLANK.x as f32 + 1., a::BLANK.y as f32 + 1.); 4];
            for (i, pair) in points.windows(2).enumerate() {
                let x = x + dx * i as f32;
                let (a, b) = (ordinate(pair[0]), ordinate(pair[1]));
                let offset = ((b - a) * 0.24).clamp(-0.85, 0.85);
                p.list.quad(
                    a::BLANK.tex,
                    Blend::Alpha,
                    [
                        (x + offset, a - 0.8),
                        (x + dx + offset, b - 0.8),
                        (x - offset, a + 0.8),
                        (x + dx - offset, b + 0.8),
                    ],
                    uv,
                    [c; 4],
                    [0.; 4],
                );
            }
            for i in 0..5 {
                bar(
                    p.list,
                    Rect::new(378., y + 14. - i as f32 * 6., 3., 4.),
                    if i < build::lit(levels[j], 5) { c } else { NOTE },
                );
            }
        }
        for i in 0..24 {
            let x = 32. + 14. * i as f32;
            bar(p.list, Rect::new(x, 128., 12., 88.), Rgba::hex(0x102862));
            let h = build::lit(bands[i], 14);
            let peak = build::lit(peaks[i], 14);
            for j in 0..h {
                let y = 210. - 6. * j as f32;
                let c = match j {
                    0..=5 => Rgba::hex(0x2496fe),
                    6..=9 => ICE,
                    _ => LEMON,
                };
                p.list.sprite(&a::CARGO, x, y, c, 0.);
            }
            if peak > 0 {
                bar(p.list, Rect::new(x, 214. - 6. * peak as f32, 12., 2.), LEMON);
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
impl Arcade {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        lay(p.list, if chosen { &a::CURSOR } else { &a::SLIP }, RIM, Rect { h: at.h - 1., ..at }, Rgba::WHITE);
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 6.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            if chosen {
                put(p.list, &a::BOT, at.x + 15., at.y + at.h / 2., Rgba::WHITE);
            } else {
                self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), NOTE);
            }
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
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r.moved(0., 1.), LIVE);
        }
        name(p, Font::Title, line, Align::Left, INK, row.name);
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

/// A tick is one display interval. Round the elapsed time before dividing by two,
/// so a 16/17 ms clock cannot alternate between long and short rail ties.
#[derive(Default)]
struct Above {
    stage: Stage,
    singing: bool,
    ticks: u16,
    jump: u16,
    bass: f32,
    /// How many lamps of the two small banks are lit, and whether there is room for them
    lamps: [u8; 2],
    banks: bool,
}

fn monitor(l: &mut List) {
    l.blend(Blend::Solid);
    l.stretch(&a::WALL, Rect::new(-8., 0., 416., 240.), Rgba::WHITE, 0.);
    l.blend(Blend::Alpha);
}
fn rail(l: &mut List, phase: u16) {
    l.clip(Some(Rect::new(10., 200., 380., 26.)));
    for i in 0..7 {
        let x = 10. + 64. * i as f32 - 2. * (phase % 32) as f32;
        l.stretch(&a::RAIL, Rect::new(x, 200., 64., 26.), Rgba::WHITE, 0.);
    }
    l.clip(None);
}
const LEMON: Rgba = Rgba::hex(0xffe34a);
const ICE: Rgba = Rgba::hex(0x8fe9ff);
const PRIZE: Rect = Rect::new(20., 58., 120., 120.);
fn signboard(l: &mut List) {
    l.stretch(&a::PRIZE, Rect::new(12., 42., 360., 144.), Rgba::WHITE, 0.);
}
fn waiting(l: &mut List) {
    rail(l, 0);
    l.stretch(&a::DOCK, Rect::new(120., 132., 160., 68.), Rgba::WHITE, 0.);
}
const STRIDE: [ft_draw::Sprite; 9] = [a::RUN0, a::RUN1, a::RUN2, a::RUN3, a::RUN4, a::RUN5, a::RUN6, a::RUN7, a::RUN8];
impl Above {
    fn advance(&mut self, dt: f32, bass: f32) {
        let ticks = libm::roundf(dt * 60.).clamp(0., 6.) as u16;
        self.ticks = (self.ticks + ticks) % 192;
        if self.jump == 0 && bass > 0.18 && bass > self.bass + 0.055 {
            self.jump = 30;
        }
        self.bass = bass;
        self.jump = self.jump.saturating_sub(ticks);
    }
    /// The song stands: the robot comes down from where it is and stays on both feet. True while the picture changes.
    fn land(&mut self, dt: f32, at_once: bool) -> bool {
        let was = (self.ticks, self.jump);
        self.ticks = 0;
        self.bass = 0.;
        // as high on the way down as it is on the way up
        self.jump = self.jump.min(36u16.saturating_sub(self.jump));
        self.jump = if at_once { 0 } else { self.jump.saturating_sub(libm::roundf(dt * 60.).clamp(1., 6.) as u16) };
        was != (self.ticks, self.jump)
    }
    /// How far the robot is over the rail
    fn height(&self) -> f32 {
        let t = self.jump.saturating_sub(6) as f32;
        2. * libm::roundf(t * (24. - t) / 36.)
    }
    fn runner(&self, l: &mut List, progress: f32) {
        let step = self.ticks / 2;
        rail(l, step);
        let h = self.height();
        let frame = if h > 0. { 8 } else { usize::from((step / 3) % 8) };
        let x = 162. + 2. * libm::roundf(progress * 76.);
        // The next pickups stay ahead of the runner, at fixed stops along the pier.
        for stop in [246., 286., 326., 366.] {
            if stop > x + 74. {
                put(l, &a::COIN, stop, 180., Rgba::WHITE);
            }
        }
        bar(l, Rect::new(x + 12. + h, 198., 48. - h * 2., 2.), INK);
        l.stretch(&STRIDE[frame], Rect::new(x, 136. - h, 72., 64.), Rgba::WHITE, 0.);
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::ARCADE
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        if went.new {
            self.ticks = 0;
            self.jump = 0;
            self.bass = 0.;
        }
        let mut moves = went.moves;
        if self.singing {
            // the words stand before the rail
        } else if went.plays {
            let bands = m.model.bands();
            let was = (self.ticks / 2, self.height());
            self.advance(m.run(), bands[0].max(bands[1]).max(bands[2]));
            moves |= was != (self.ticks / 2, self.height());
        } else {
            moves |= self.land(m.dt, m.still());
        }
        let lamps = self.stage.loud.map(|f| libm::ceilf(8. * f) as u8);
        moves |= self.banks && lamps != self.lamps;
        self.lamps = lamps;
        // the loudness is seen in these lamps only
        self.stage.unseen = true;
        moves
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        monitor(l);
        self.stage.title.hidden();
        self.banks = false;
        if now.state == Playing::Nothing {
            waiting(l);
            let w = m.model.words();
            let wtext = (t.width(Font::Title, w.not_playing) as f32 + 36.).min(372.);
            let r = Rect::new(200. - wtext / 2., 68., wtext, 30.);
            l.nine(&a::DISPLAY, r, Rgba::WHITE, 0.);
            t.label(l, Font::Title, r, Align::Middle, LEMON, w.not_playing);
            return;
        }
        let pic = if self.singing {
            l.stretch(&a::LYRIC, Rect::new(12., 42., 360., 108.), Rgba::WHITE, 0.);
            Rect::new(32., 48., 96., 96.)
        } else {
            signboard(l);
            PRIZE
        };
        let s = &mut self.stage;
        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    let pos = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(tex, Blend::Alpha, pos, uv, [Rgba::WHITE.fade(c); 4], [0.; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 0.),
            }
        }
        let r = Rect::new(164., 58., 196., 17.);
        let (n, wait) = if t.large {
            let r = Rect { y: 55., h: 60., ..r };
            (2, build::told(l, t, r, r.w, Align::Left, [LEMON, PALE, PALE], &now, s.title.since).1)
        } else {
            build::set_title(l, t, Font::Title, r, 16., Align::Left, LEMON, now.title, s.title.since)
        };
        s.title.drawn(wait);
        let y = if n == 1 { 83. } else { 91. };
        let own = !t.large;
        let names = [now.artist, now.album_name].into_iter().filter(|v| !v.is_empty() && own);
        for (i, text) in names.enumerate() {
            t.label(l, Font::Body, Rect { y: y + 14. * i as f32, ..r }, Align::Left, PALE, text);
        }
        if n == 1 {
            // Two miniature banks on the unused side of the scoreboard.
            let used = t.width(Font::Body, now.artist).max(t.width(Font::Body, now.album_name));
            self.banks = used < 138;
            if self.banks {
                for (channel, &lit) in self.lamps.iter().enumerate() {
                    let y = 87. + 14. * channel as f32;
                    for j in 0..8 {
                        let c = if lit > j {
                            if j > 5 {
                                LEMON
                            } else {
                                ICE
                            }
                        } else {
                            Rgba::hex(0x183980)
                        };
                        bar(l, Rect::new(310. + 6. * j as f32, y, 4., 6.), c);
                    }
                }
            }
        }
        if self.singing {
            return;
        }
        let clock = Rect::new(18., 184., 124., 16.);
        bar(l, clock.inset(-2.), INK);
        t.label(
            l,
            Font::Body,
            clock,
            Align::Middle,
            ICE,
            &build::short(format_args!("{} / {}", &*words::time(now.ms), &*words::time(now.len_ms))),
        );
        self.runner(l, build::over(&now, None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleepers_pass_on_alternate_refreshes_even_across_wrap() {
        let mut run = Above::default();
        for i in 1..=60 * 192 {
            let dt = if i % 3 == 0 { 0.016 } else { 0.017 };
            run.advance(dt, 0.);
            assert_eq!((run.ticks / 2) % 32, ((i / 2) % 32) as u16);
        }
    }

    #[test]
    fn bass_attack_lifts_once_then_needs_another_attack() {
        let mut run = Above::default();
        run.advance(1. / 60., 0.8);
        assert_eq!(run.jump, 29);
        for _ in 0..90 {
            run.advance(1. / 60., 0.8);
        }
        assert_eq!(run.jump, 0);
        run.advance(1. / 60., 0.1);
        run.advance(1. / 60., 0.5);
        assert_eq!(run.jump, 29);
    }

    #[test]
    fn a_pause_in_the_air_ends_on_both_feet() {
        for jump in 0..=30 {
            let mut run = Above { jump, ticks: 77, ..Above::default() };
            let mut high = run.height();
            let mut steps = 0;
            while run.land(1. / 60., false) {
                assert!(run.height() <= high);
                (high, steps) = (run.height(), steps + 1);
            }
            assert!((run.height(), run.ticks) == (0., 0) && steps <= 20, "{jump}");
            let mut run = Above { jump, ..Above::default() };
            run.land(1. / 60., true);
            assert_eq!(run.height(), 0.);
        }
    }
}
