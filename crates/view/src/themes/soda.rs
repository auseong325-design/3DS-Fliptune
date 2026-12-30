// SPDX-License-Identifier: MIT
//! Soda Beach. Looking out from the cold drinks counter.
//! A faded sleeve on the slatted wall, below a striped awning.
//! A sail crosses the breakers. The sun and the dial track the song.
//! A sweating bottle fizzes beside the orange set half buried in sand.
//! The cone behind the punched grille follows the bass.
//! Below, the set up close. Tangerine and mint lenses in chrome rings.
//! Memory strips latch under orange keys. Floats mark the queue.
//! Search slips hang from the kiosk, records travel in an ice chest.
//! The tuning panel doubles as a wave meter with floating peak marks.
//! Short rubber strokes with a drop of water on release.
use crate::{
    art::{self, soda as a, soda_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Soda>::default() as _)
}

const INK: Rgba = Rgba::hex(0x043647);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x075766);
const FAINT: Rgba = Rgba::hex(0x537B81);
const RULE: Rgba = Rgba::hex(0x8BD5CA);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xA93608);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFF3);

/// How far the pictures of `art/soda/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(232.0, 3.0, 54.0, 18.0), Rect::new(218.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 16.0, name: [31.0, 34.0], end: 15.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 0.0,
    ground: 159.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xFFE3AA),
    shadow: a::SPOT,
    label: a::BOARD,
    tag: a::FLOAT,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Soda {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
fn quad(l: &mut List, at: [(f32, f32); 4], colors: [Rgba; 4]) {
    let b = a::BLANK;
    l.quad(b.tex, Blend::Alpha, at, [(b.x as f32 + 2., b.y as f32 + 2.); 4], colors, [0.; 4]);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0xFFFFFF), Rgba::hex(0xFFF9EE), Rgba::hex(0xE9FFFF), Rgba::hex(0xFFEFDB)];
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
        } else if feel.chosen || feel.on {
            &a::LATCH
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

impl Soda {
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

impl Theme for Soda {
    fn name(&self) -> [&'static str; 2] {
        ["소다 비치", "Soda Beach"]
    }
    fn group(&self) -> u16 {
        art::SODA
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
            let c = if i == now { INK } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 44.0, line.w, 18.0);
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
        bar(p.list, t.full.inset(1.0), Rgba::hex(0xFF8A08));
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { Rgba::hex(0xFFD895) } else { Rgba::WHITE });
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
            if f.chosen && !f.off {
                let y = y + if i == 1 { 52. } else { 35. };
                bar(p.list, Rect::new(x - 11., y, 22., 2.), INK);
                bar(p.list, Rect::new(x - 9., y, 18., 1.), Rgba::hex(0xffce38));
            }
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
                } else if i == 1 {
                    Rgba::hex(0x71330A)
                } else {
                    INK
                },
            );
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
        bar(p.list, Rect::new(7., 52., 306., 1.), RULE);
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
        let chosen = feel.chosen || feel.down || carried;
        let strip = match (queue, chosen) {
            (false, false) => &a::MEMORY,
            (false, true) => &a::PICK,
            (true, false) => &a::FLOAT,
            (true, true) => &a::CORK,
        };
        let r = Rect { h: at.h - 1., ..at };
        p.list.nine(strip, r, Rgba::WHITE, 0.);
        let x = build::row(p, at, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        let (sx, sy) = x.sign;
        if queue && matches!(x.front, Front::Plays | Front::Kind(_)) {
            put(p.list, if row.playing { &a::FLAG } else { &a::BUOY }, sx, sy, Rgba::WHITE);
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
                cap(p.list, t.at, Feel { on: true, ..t.feel })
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
        bar(p.list, r, if feel.down { FAINT } else { RULE });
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
        if matches!(p.page, Page::Drawer | Page::Search) || feel.chosen {
            lay(p.list, if feel.chosen { &a::LATCH } else { &a::PLATE }, RIM, at::MINI, Rgba::WHITE);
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
            (_, _) if feel.chosen => &a::LATCH,
            (KeyKind::Mode | KeyKind::Back, _) => &a::LATCH,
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
        build::behind(p.list, &a::ROOM, 0.0);
        let all = Rect::new(18.0, 30.0, 364.0, 180.0);

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 184., 143., Rgba::WHITE);
                p.list.nine(&a::FLOAT, Rect::new(34., 176., 332., 50.), Rgba::WHITE, 0.);
                label(p, Font::Title, Rect::new(41.0, 180.0, 318.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(41.0, 203.0, 318.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                for x in [51., 319.] {
                    bar(p.list, Rect::new(x, 23., 4., 32.), INK);
                    bar(p.list, Rect::new(x + 1., 23., 1., 32.), PALE);
                }
                p.list.nine(&a::BOARD, Rect::new(14., 48., 372., 154.), Rgba::WHITE, 0.);
                for x in [53., 321.] {
                    bar(p.list, Rect::new(x - 9., 46., 18., 9.), INK);
                    bar(p.list, Rect::new(x - 8., 47., 16., 5.), Rgba::hex(0xffaf26));
                }
                put(p.list, &a::TRIM, 268., 184., Rgba::WHITE);
                let pic = Rect::new(28.0, 61.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                let h = if p.large { 112. } else { 122. };
                build::alone(p, Rect::new(167., 60., 202., h), 0., 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let width = (p.letters.width(Font::Body, &found) as f32 + 30.).min(380.);
        p.list.nine(&a::FLOAT, Rect::new(200. - 0.5 * width, 213., width, 24.), Rgba::WHITE, 0.);
        label(p, Font::Body, Rect::new(20.0, 216.0, 360.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        p.list.nine(&a::BOARD, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.), 0.);
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::LATCH }, RIM, r, Rgba::WHITE);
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
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let f = build::noted(p, text);
        label(p, f, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        bar(p.list, Rect::new(-8., 0., 416., 23.), INK.fade(0.95));
        bar(p.list, Rect::new(-8., 22., 416., 1.), Rgba::hex(0x67ecdf));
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
                if c.low { Rgba::hex(0xffae3d) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(7.0, 143.0, 386.0, 78.0);
        p.list.nine(&a::FLOAT, r, Rgba::WHITE, 0.);
        // the new line comes up from below to the middle
        let up = libm::roundf(5.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up + 3., r.w - 24.0, h);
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
            let y = build::slider(*r, gains[i]);
            bar(p.list, Rect::new(x - 2., r.y + 6., 5., 104.), INK);
            bar(p.list, Rect::new(x - 1., y, 3., r.y + 110. - y), Rgba::hex(0x11b6af));
            let held = feel[i].chosen || feel[i].down;
            put(p.list, if on || held { &a::FADER } else { &a::IDLE }, x + 0.5, y, Rgba::WHITE);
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
        p.list.nine(&a::BOARD, at, Rgba::WHITE, 0.);
        // Two independent pickup traces. Overlap the ends where the slope is steep.
        for (j, samples) in [left, right].into_iter().enumerate() {
            let y = at.y + 22. + 30. * j as f32;
            let c = if j == 0 { INK } else { LIVE };
            let dx = 321. / samples.len().saturating_sub(1).max(1) as f32;
            let mut x = 42.;
            for pair in samples.windows(2) {
                let h = |v: u8| y + 0.09 * (128. - v as f32);
                let (u, v) = (h(pair[0]), h(pair[1]));
                let skew = ((v - u) * 0.18).clamp(-0.8, 0.8);
                quad(
                    p.list,
                    [(x + skew, u - 0.75), (x + dx + skew, v - 0.75), (x - skew, u + 0.75), (x + dx - skew, v + 0.75)],
                    [c; 4],
                );
                x += dx;
            }
            // Split the stereo gauge across the two ends of the glass.
            let x = if j == 0 { 24. } else { 369. };
            for k in 0..10 {
                let lit = (levels[j] as f32 / 25.5 - k as f32).clamp(0., 1.);
                bar(p.list, Rect::new(x, y + 10. - 2.4 * k as f32, 8., 1.75), RULE.mix(c, lit));
            }
        }
        bar(p.list, Rect::new(22., 100., 356., 1.), NOTE);
        for j in 0..=44 {
            bar(p.list, Rect::new(23. + 8. * j as f32, 101., 1., if j % 4 == 0 { 6. } else { 3. }), NOTE);
        }
        let foot = at.y + at.h - 12.;
        let height = |v: u8| foot - 7. - v as f32 * 0.39;
        let deep = Rgba::hex(0x035977);
        let crest = Rgba::hex(0x19cfc0);
        for i in 0..24 {
            let x = 26. + 14.5 * i as f32;
            let y = height(bands[i]);
            let next = height(bands[(i + 1).min(23)]);
            let middle = (y + next) * 0.5;
            let wave = [y, y * 0.75 + middle * 0.25, middle, next * 0.75 + middle * 0.25, next];
            for (k, h) in wave.windows(2).enumerate() {
                let a = x + k as f32 * 3.625;
                let b = a + 3.625;
                let (u, v) = (h[0], h[1]);
                quad(p.list, [(a, u), (b, v), (a, foot), (b, foot)], [crest, crest, deep, deep]);
                quad(p.list, [(a, u), (b, v), (a, u + 1.6), (b, v + 1.6)], [Rgba::WHITE; 4]);
            }
            for j in 0..8 {
                let mark = foot - 12. * j as f32;
                if mark > y + 7. {
                    bar(p.list, Rect::new(x + 2., mark - 4., if j % 4 == 0 { 5. } else { 2. }, 1.), PALE.fade(0.75));
                }
            }
            let top = height(peaks[i]);
            p.list.stretch(&a::BUOY, Rect::new(x - 4., top - 5., 11., 11.), Rgba::WHITE, 0.);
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
impl Soda {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let at = Rect { h: at.h - 3., ..at };
        p.list.nine(if chosen { &a::CORK } else { &a::FLOAT }, at, Rgba::WHITE, 0.);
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
        let w = (p.letters.width(Font::Body, &right) as f32).min(at.w * 0.38);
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

/// The waves, boat and bubbles share a forty-second loop, with a soft stop.
#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    bass: f32,
    singing: bool,
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::SODA
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let low = if went.plays {
            let bands = m.model.bands();
            (bands[0] + bands[1] + bands[2]) / 3.
        } else {
            0.
        };
        let moved = build::swing(&mut self.bass, low.clamp(0., 1.), m.dt, 0.05, 0.19);
        if self.stage.motor > 0. {
            self.phase += m.dt * ease(self.stage.motor);
            if self.phase >= 40. {
                self.phase -= 40.;
            }
            return true;
        }
        went.moves || moved
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let pos = if now.len_ms == 0 { 0. } else { (now.ms as f32 / now.len_ms as f32).min(1.) };
        let sun = if now.len_ms == 0 { 0.4 } else { pos };
        let tide = libm::sinf(self.phase * core::f32::consts::FRAC_PI_2);
        build::behind(l, &a::WALL, 0.);
        l.sprite(&a::SUN, 170. + 152. * sun, 7. + 58. * (sun - 0.5) * (sun - 0.5), Rgba::WHITE, 0.);
        // Tack in the cove. Foreshorten the sail as the bow faces the shore.
        let lap = if self.phase < 20. { self.phase } else { self.phase - 20. };
        let course = build::to_and_fro(lap, 151, 15.);
        let w = 24. + 56. * ((150. - course).min(course) / 12.).min(1.);
        let boat = if lap < 10. { &a::SAIL } else { &a::BACK_SAIL };
        l.stretch(boat, Rect::new(232. + course - w * 0.5, 62. + tide * 1.5, w, 39.), Rgba::WHITE, 0.);
        l.sprite(&a::FOAM, 219. + 24. * tide, 98. + 4. * tide, Rgba::WHITE.fade(0.88), 0.);
        let s = &mut self.stage;
        s.title.hidden();
        if now.state != Playing::Nothing {
            l.sprite(&a::PAPER, 25., 28., Rgba::WHITE, 0.);
            let pic = Rect::new(34., 35., 107., 107.);
            for (face, c) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
                let Some(face) = face else { continue };
                let tint = Rgba::hex(0xfff7e4).fade(c);
                match (face, face.whole()) {
                    (_, Some((t, uv))) => {
                        let p = [
                            (pic.x, pic.y),
                            (pic.x + pic.w, pic.y),
                            (pic.x, pic.y + pic.h),
                            (pic.x + pic.w, pic.y + pic.h),
                        ];
                        l.quad(t, Blend::Alpha, p, uv, [tint; 4], [0.; 4]);
                    }
                    (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.),
                    _ => l.stretch(&a::SLEEVE, pic, tint, 0.),
                }
            }
            l.sprite(&a::TAPE, 25., 28., Rgba::WHITE, 0.);
            l.sprite(&a::AWNING, -8., 23., Rgba::WHITE, 0.);
            l.sprite(&a::NEAR, 0., 88., Rgba::WHITE, 0.);
        }
        for i in 0..8 {
            let v = self.phase * 0.5 + i as f32 * 0.37;
            let v = v - libm::floorf(v);
            let spread = 1. - 0.6 * ((v - 0.64) * 4.).clamp(0., 1.);
            let x = 26. + (((i * 7) % 16) as f32 - 7.) * spread + tide;
            let y = 211. - 92. * v;
            if !(156.0..191.0).contains(&y) {
                let w = 2.0 + v * 3.;
                l.stretch(&a::FIZZ, Rect::new(x, y, w, w), Rgba::WHITE.fade((1. - v) * 2.), 0.);
            }
        }
        let radius = 24. + 11. * self.bass;
        l.stretch(&a::CONE, Rect::new(133. - radius, 176. - radius, radius * 2., radius * 2.), Rgba::WHITE, 0.);
        put(l, &a::GRILLE, 133., 176., Rgba::WHITE);

        if self.singing {
            return;
        }
        let r = Rect::new(186., 145., 180., 18.);
        if now.state == Playing::Nothing {
            return t.label(l, Font::Body, Rect { h: 50., ..r }, Align::Middle, INK, m.model.words().not_playing);
        }
        let time = words::time(now.ms);
        let tw = t.width(Font::Body, &time) as f32 + 3.;
        let sub = Rect { y: 178., w: r.w - tw - 5., h: 15., ..r };
        if t.large {
            let r = Rect { y: 143., h: 50., ..r };
            let (_, wait) = build::told(l, t, r, sub.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
            s.title.drawn(wait);
            t.draw_in(l, Font::Body, Rect { y: 178., h: 15., ..r }, Align::Right, INK, &time);
            return;
        }
        let (lines, wait) = build::set_title(l, t, Font::Title, r, 16., Align::Left, INK, now.title, s.title.since);
        s.title.drawn(wait);
        if lines == 1 {
            t.draw_in(l, Font::Body, r.moved(0., 18.), Align::Left, NOTE, now.artist);
        }
        let detail = if lines == 2 && !now.artist.is_empty() {
            now.artist
        } else if now.album_name.is_empty() {
            now.format
        } else {
            now.album_name
        };
        t.draw_in(l, Font::Body, sub, Align::Left, NOTE, detail);
        t.draw_in(l, Font::Body, Rect { y: 178., h: 15., ..r }, Align::Right, INK, &time);
        if now.len_ms == 0 {
            return;
        }
        let x = r.x + (r.w - 1.) * pos;
        bar(l, Rect::new(x - 1., 197., 3., 13.), Rgba::hex(0xff6716));
        bar(l, Rect::new(x, 197., 1., 13.), Rgba::hex(0xffed63));
    }
}
