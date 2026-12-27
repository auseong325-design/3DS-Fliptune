// SPDX-License-Identifier: MIT
//! Dot Pop
//!
//! A pair of folding headphones on a dimpled desk mat, beside their old box.
//! A die-cut album sticker fits inside the bow. The box carries the title.
//! The two foam pads puff independently with the stereo levels.
//! Six rubber balls rebound between them, casting shorter shadows as they land.
//! A stop on the ribbon cable shows the position in the song.
//! Below is the remote, with a raspberry pad between two cream keys.
//! Cable labels hold the names, a string of beads orders the queue.
//! Each search result hangs from a lead. An unplugged jack waits for input.
//! The sound page stretches the two leads over a bank of bouncing beads.
//! The records live in nesting mint and raspberry plastic crates.
use crate::{
    art::{self, pop as a, pop_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Pop>::default() as _)
}

const INK: Rgba = Rgba::hex(0x142954);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x18535A);
const FAINT: Rgba = Rgba::hex(0x586A79);
const RULE: Rgba = Rgba::hex(0x99DACA);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xB00E40);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFF4);

/// How far the pictures of `art/pop/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 20.0, name: [36.0, 36.0], end: 12.0, gap: 6.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x79E6C4),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Pop {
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

impl Pop {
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

impl Theme for Pop {
    fn name(&self) -> [&'static str; 2] {
        ["도트 팝", "Dot Pop"]
    }
    fn group(&self) -> u16 {
        art::POP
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
            let c = if i == now { PALE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 2.0, 4.0, 60.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 36.0, line.w, 36.0);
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
        bar(p.list, Rect { y: line.y + 1.0, h: 5.0, ..t.full }, Rgba::hex(0xF33162));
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
                y - 2.0 + 3.0 * f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if i == 1 {
                    PALE
                } else {
                    INK
                },
            );
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = if feel.on && !feel.down && value.is_none() {
            lay(p.list, &a::MINT, RIM, at, Rgba::WHITE);
            at.inset(3.)
        } else {
            cap(p.list, at, feel).inset(3.)
        };
        match value {
            None => {
                let r = if p.letters.width(Font::Small, text) as f32 > r.w {
                    Rect { x: at.x + 1., w: at.w - 2., ..r }
                } else {
                    r
                };
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, ink(Feel { on: false, ..feel }), text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w {
                    let line = Rect { h: 11., ..r };
                    label(p, Font::Small, line, Align::Middle, INK, text);
                    label(p, Font::Small, line.moved(0., 11.), Align::Middle, c, v);
                } else {
                    label(p, f, one, Align::Left, INK, text);
                    label(p, g, two, Align::Left, c, v);
                }
            }
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        // in the queue a button stands at `mix`, on other pages without buttons the strip of letters may go up to here
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        let (r, small) = build::head(p.letters, Rect::new(16.0, 32.0, end - 16.0, 19.0), text, note, Font::Body);
        let font = fit(p.letters, &[Font::Bold, Font::Body, Font::Small], r.w, text);
        name(p, font, r, Align::Left, INK, text);
        if let Some(r) = small {
            label(p, Font::Body, r, Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            self.small(p, PLACES.all, p.words.all, None, all);
            self.small(p, PLACES.mix, p.words.mix, None, mix);
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        // A partially pulled label can hide the first half of the action.
        let rows = PLACES.rows[p.large as usize];
        let gap = rows.x - at.x;
        if gap > 0. && gap < 68. && matches!(p.page, Page::Shelf | Page::Queue) {
            let action = if p.page == Page::Queue { p.words.remove } else { p.words.throw };
            let r = Rect::new(at.x + at.w, at.y, gap, at.h);
            p.list.clip(Some(rows));
            bar(p.list, r, PALE);
            let f = fit(p.letters, &[Font::Body, Font::Small], gap - 5., action);
            if p.letters.width(f, action) as f32 <= gap - 5. {
                label(p, f, r.moved(1., 0.), Align::Middle, LIVE, action);
            } else if gap >= 15. {
                put(p.list, &a::BACK, r.middle().0, r.middle().1, LIVE);
            }
            p.list.clip(p.clip);
        }
        let from = p.list.cmds.len();
        // carried in the queue: it lies over the others
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let queue = p.page == Page::Queue;
        let r = Rect { y: at.y + 1.0, h: at.h - 4.0, ..at };
        let sheet = if queue { &a::QUEUE } else { &a::STRIP };
        let hot = feel.chosen || carried || feel.down;
        lay(p.list, if hot { &a::PICK } else { sheet }, RIM, r, if feel.down { RULE } else { Rgba::WHITE });
        let x = build::row(p, at, row, push, &SHAPE);
        let (sx, sy) = x.sign;
        if !queue && !hot {
            p.list.stretch(&a::LOOP, Rect::new(at.x - 2., at.y, 10., at.h), Rgba::WHITE, 0.);
        }
        if queue {
            if let Some(next) = x.next {
                bar(p.list, Rect::new(sx - 1.5, at.y, 3., next.y - at.y), NOTE);
                let b = next.y + next.h;
                bar(p.list, Rect::new(sx - 1.5, b, 3., at.y + at.h - b), NOTE);
            } else {
                bar(p.list, Rect::new(sx - 1.5, at.y, 3.0, at.h), NOTE);
            }
            if x.front != Front::Next {
                let bead = match x.front {
                    Front::Plays => &a::HOT,
                    Front::Heard => &a::BEAD,
                    _ => &a::GOLD,
                };
                put(p.list, bead, sx, sy, if row.past { RULE } else { Rgba::WHITE });
            }
        }
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, NOTE);
        }
        if queue && x.front == Front::Plays {
            put(p.list, &a::PLAYS, sx, sy, PALE);
        } else if !queue || x.front != Front::Kind(row.kind) {
            self.sign(p, x.front, x.sign, note);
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
            lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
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
        lay(p.list, &a::DARK, RIM, r, if feel.down { RULE } else { Rgba::WHITE });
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
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let (x, y) = at.middle();
        p.list.stretch(&a::EMPTY, Rect::new(x - 69., y - 51., 138., 65.), Rgba::WHITE, 0.);
        label(p, Font::Body, Rect { y: y + 16., h: 16., ..at }, Align::Middle, INK, text);
        label(p, Font::Small, Rect { y: y + 32., h: 13., ..at }, Align::Middle, NOTE, note);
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
            put(p.list, &a::M_PLAY, x + 1.0, y - 1.0, PALE);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y - 1.0 + 2.0 * feel.down as u32 as f32, PALE);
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
            put(p.list, &a::HOT, at.x + 10., at.y + at.h / 2., Rgba::WHITE);
            put(p.list, &a::PLAYS, at.x + 10.0, at.y + at.h / 2.0, PALE);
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
        let all = Rect::new(31.0, 29.0, 355.0, 180.0);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 91., Rgba::WHITE);
                lay(p.list, &a::STRIP, RIM, Rect::new(25., 143., 350., 55.), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(35.0, 149.0, 330.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(35.0, 174.0, 330.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                lead(p.list, 117.);
                lay(p.list, &a::STRIP, RIM, Rect::new(29., 42., 359., 151.), Rgba::WHITE);
                let pic = Rect::new(42.0, 53.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(183., 52., 190., 132.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
                } else {
                    let r = Rect::new(183.0, 52.0, 190.0, 19.0);
                    let lines = build::even(p.letters, Font::Title, row.name, r.w, 3);
                    for (i, line) in lines.iter().enumerate() {
                        let at = r.moved(0., 19. * i as f32);
                        let text = ft_text::turn::line(row.name, line.clone());
                        label(p, Font::Title, at, Align::Left, INK, &text);
                        if let Some((a, b)) = build::under(p.letters, Font::Title, r.w, row.name, line.clone(), hit) {
                            bar(p.list, Rect::new(at.x + a, at.y + 17., (b - a).max(1.), 1.), LIVE);
                        }
                    }
                    for (i, s) in build::about(p, row).iter().enumerate() {
                        label(
                            p,
                            Font::Body,
                            r.moved(0.0, 5. + 19. * lines.len() as f32 + 16.0 * i as f32),
                            Align::Left,
                            NOTE,
                            s,
                        );
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    let from = p.list.cmds.len();
                    lead(p.list, at.y + at.h / 2.);
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                    join(p.list, from);
                }
            }
        }
        let w = (p.letters.width(Font::Body, &found) as f32 + 28.).clamp(72., 380.);
        let r = Rect::new(200. - w / 2., 214., w, 20.);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        label(p, Font::Body, r, Align::Middle, PALE, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::QUEUE }, RIM, r, Rgba::WHITE);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], at.w - 34., text);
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
        let fonts = [f, Font::Body, Font::Small];
        // In a long translation the caption goes above the switches. Each
        // switch keeps its full horizontal touch range and the same centre.
        let stacked = p.letters.width(Font::Small, text) as f32 > r.w;
        if stacked {
            label(p, Font::Small, Rect::new(at.x + 5., at.y, at.w - 10., 10.), Align::Left, INK, text);
        } else {
            name(p, fit(p.letters, &fonts, r.w, text), r, Align::Left, INK, text);
        }
        for mut v in all {
            if stacked {
                v.at.y = at.y + 10.;
                v.at.h = at.h - 12.;
            }
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            label(
                p,
                if stacked { Font::Small } else { fit(p.letters, &fonts, r.w - 3., v.text) },
                r,
                Align::Middle,
                if v.on { PALE } else { ink(v.feel) },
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
        let split = p.letters.width(Font::Small, text) > 282;
        let (r, clip) = build::note(p, text, if split { 31. } else { 23. }, t);
        p.list.clip(Some(clip));
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let font = fit(p.letters, &[build::noted(p, text), Font::Small], r.w - 18., text);
        if split {
            for (i, line) in build::even(p.letters, Font::Small, text, r.w - 18., 2).into_iter().enumerate() {
                let part = ft_text::turn::line(text, line);
                label(
                    p,
                    Font::Small,
                    Rect::new(r.x + 9., r.y + 3. + 12. * i as f32, r.w - 18., 12.),
                    Align::Middle,
                    PALE,
                    &part,
                );
            }
        } else {
            label(p, font, Rect::new(r.x + 9.0, r.y, r.w - 18.0, r.h), Align::Middle, PALE, text);
        }
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        if p.page == Page::Drawer {
            bar(p.list, Rect::new(0., 0., 400., 24.), PALE);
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
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 160.0, 380.0, 70.0);
        lay(p.list, &a::STRIP, RIM, r, Rgba::WHITE);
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
            lay(p.list, &a::SLOT, RIM, Rect::new(x - 2.0, r.y + 6.0, 5.0, 104.0), Rgba::WHITE);
            let held = feel[i].chosen || feel[i].down;
            let knob = if held { &a::KEEPER } else { &a::FADER };
            put(p.list, knob, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { RULE });
        }
        for (i, r) in at.iter().enumerate() {
            let c = if feel[i].chosen || feel[i].down {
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
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = at.y + 22.0 + 43.0 * j as f32;
            let c = [LIVE, NOTE][j];
            lay(p.list, &a::STRIP, RIM, Rect::new(12., y - 19., 376., 36.), Rgba::WHITE);
            trace(p.list, y, points, c, if j == 0 { 51. } else { 26. });
            let r = 17. + levels[j] as f32 * 0.05;
            let cx = if j == 0 { 35. } else { 363. };
            p.list.stretch([&a::L_EAR, &a::R_EAR][j], Rect::new(cx - r / 2., y - r / 2., r, r), Rgba::WHITE, 0.);
        }
        let foot = at.y + at.h - 9.;
        lay(p.list, &a::DARK, RIM, Rect::new(10., foot - 5., 380., 17.), Rgba::WHITE);
        for i in 0..24 {
            let x = 27.5 + i as f32 * 15.;
            let y = foot - 94. * bands[i] as f32 / 255.;
            bar(p.list, Rect::new(x - 1., y, 2., foot - y), NOTE);
            let peak = foot - 94. * peaks[i] as f32 / 255.;
            p.list.stretch(&a::GOLD, Rect::new(x - 4., peak - 12., 8., 8.), Rgba::WHITE, 0.);
            put(p.list, if i % 4 == 0 { &a::HOT } else { &a::BEAD }, x, y, Rgba::WHITE);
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
impl Pop {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        lay(
            p.list,
            if chosen { &a::MINT } else { &a::STRIP },
            RIM,
            Rect { h: at.h - 5.0, y: at.y + 2., ..at },
            Rgba::WHITE,
        );
        let mut x = at.x + 33.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 11.0, at.y + 6.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 19.0, at.y + at.h / 2.0), NOTE);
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

#[derive(Default)]
struct Above {
    stage: Stage,
    turn: f32,
    singing: bool,
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::POP
    }
    fn step(&mut self, m: &Moment) -> bool {
        let change = self.stage.step(m);
        let speed = ease(self.stage.motor);
        if speed > 0.0 {
            self.turn += m.dt * speed * 0.55;
            if self.turn >= 1.0 {
                self.turn -= 1.0;
            }
        }
        change.moves || speed > 0.0
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.0);
        let pic = Rect::new(68.0, 77.0, 104.0, 104.0);
        let s = &mut self.stage;
        s.title.hidden();
        if now.state != Playing::Nothing {
            put(l, &a::PEEL, 120.0, 129.0, Rgba::WHITE);
            for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
                let Some(face) = face else { continue };
                match (face, face.whole()) {
                    (_, Some((tex, uv))) => {
                        let p = [(68., 77.), (172., 77.), (68., 181.), (172., 181.)];
                        l.quad(tex, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [0.0; 4]);
                    }
                    (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.0),
                    _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 0.0),
                }
            }
        }
        for (i, ear) in [&a::LEFT, &a::RIGHT].into_iter().enumerate() {
            let grow = s.loud[i] * 5.0;
            let x = if i == 0 { -6.0 } else { 168.0 - grow };
            l.stretch(ear, Rect::new(x, 116.0 - grow, 78.0 + grow, 100.0 + grow * 1.6), Rgba::WHITE, 0.0);
        }
        let r = Rect::new(247.0, 58.0, 145.0, 19.0);
        if now.state == Playing::Nothing {
            let text = m.model.words().not_playing;
            let font = fit(t, &[Font::Body, Font::Small], r.w, text);
            return t.label(l, font, Rect { h: 98.0, ..r }, Align::Middle, NOTE, text);
        }
        for (i, ball) in [&a::GOLD, &a::HOT, &a::BEAD, &a::GOLD, &a::BEAD, &a::HOT].into_iter().enumerate() {
            let (x, y, h) = bounce(self.turn, i);
            l.stretch(
                &a::SPOT,
                Rect::new(x - 10.0 + h * 5.0, y - 3.0 + h * 15.0, 20., 9.),
                Rgba::WHITE.fade(0.75 - h * 0.33),
                0.,
            );
            l.stretch(ball, Rect::new(x - 8., y - 8., 16., 16.), Rgba::WHITE, 0.);
        }
        if t.large {
            let r = Rect::new(r.x, 54., r.w, 80.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) =
                build::set_title(l, t, Font::Title, r, 19.0, Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            let y = r.y + 19.0 * lines as f32 + 4.0;
            t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, NOTE, now.artist);
            t.draw_in(l, Font::Body, Rect { y: y + 16.0, ..r }, Align::Left, NOTE, now.album_name);
        }
        if !self.singing {
            let time = words::time(now.ms);
            let w = t.width(Font::Body, &time) as f32 + 5.0;
            t.draw_in(l, Font::Body, Rect { y: 152.0, ..r }, Align::Left, INK, &time);
            t.draw_in(l, Font::Body, Rect { y: 152.0, x: r.x + w, w: r.w - w, ..r }, Align::Right, NOTE, now.format);
        }
        let stop = 252. + build::over(&now, None) * 134.;
        put(l, &a::KEEPER, stop, 143., Rgba::WHITE);
    }
}

// Equally spaced launches. The upper throw clears the print and the return
// skims the table. Both end on the inner edge of the foam.
fn bounce(turn: f32, index: usize) -> (f32, f32, f32) {
    let t = turn + (index as f32 + 0.5) / 6.0;
    let t = (t - (t as u32) as f32) * 2.0;
    let u = if t < 1.0 { t } else { 2.0 - t };
    let h = 4.0 * u * (1.0 - u);
    (55.0 + 130.0 * u, 153.0 + if t < 1.0 { -99.0 * h } else { 49.0 * h }, h)
}

fn lead(l: &mut List, y: f32) {
    bar(l, Rect::new(-8., y - 2., 41., 5.), INK);
    bar(l, Rect::new(-8., y - 1., 41., 1.), RULE);
    lay(l, &a::DARK, RIM, Rect::new(14., y - 6., 19., 12.), Rgba::WHITE);
    put(l, &a::HOT, 26., y, Rgba::WHITE);
}

fn trace(l: &mut List, mid: f32, points: &[u8], color: Rgba, x: f32) {
    let mut start = (x, mid);
    let uv = [(a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.); 4];
    let dx = 322. / points.len().max(1) as f32;
    for &sample in points {
        let end = (start.0 + dx, mid + (128. - sample as f32) * 0.105);
        let side = if end.1 > start.1 { 0.75 } else { -0.75 };
        l.quad(
            a::BLANK.tex,
            Blend::Alpha,
            [
                (start.0 + side, start.1 - 1.),
                (end.0 + side, end.1 - 1.),
                (start.0 - side, start.1 + 1.),
                (end.0 - side, end.1 + 1.),
            ],
            uv,
            [color; 4],
            [0.; 4],
        );
        start = end;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ball_lands_on_both_pads_and_returns() {
        for i in 0..6 {
            let phase = 1.0 - (i as f32 + 0.5) / 6.0;
            let (x, y, _) = bounce(phase, i);
            assert!((x - 55.).abs() < 0.001 && (y - 153.).abs() < 0.001);
            let (x, y, _) = bounce(phase + 0.5, i);
            assert!((x - 185.).abs() < 0.001 && (y - 153.).abs() < 0.001);
            for tick in 0..240 {
                let t = tick as f32 / 240.;
                let (x, y, _) = bounce(t, i);
                let (u, v, _) = bounce(t + 1., i);
                assert!((x - u).abs() < 0.001 && (y - v).abs() < 0.001);
                assert!((54.9..185.1).contains(&x) && (53.9..202.1).contains(&y));
            }
        }
    }
}
