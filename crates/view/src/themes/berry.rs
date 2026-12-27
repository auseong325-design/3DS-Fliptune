// SPDX-License-Identifier: MIT
//! Berry Charm
//!
//! A pocket player in a hand-sewn gingham case.
//! Its strap has a winged heart, a pair of cherries and a tiny bell.
//! The heart rocks on its pin. Cherries and bell answer the two channels.
//! A string of glass beads takes the colour of the song as it passes.
//! The photo is snapped in a locket, the title sewn into the case.
//! Below, a satin band runs under three clear caps.
//! The list hangs by eyelets. The queue is threaded in order.
//! Typed letters are milk plastic, answers are loose tags.
//! The sound page is an abacus of seed beads on embroidery floss.
//! Albums stand in a tin lined with paper lace.
use crate::{
    art::{self, berry as a, berry_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Berry>::default() as _)
}

const INK: Rgba = Rgba::hex(0x561333);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x813457);
const FAINT: Rgba = Rgba::hex(0x99576B);
const RULE: Rgba = Rgba::hex(0xF3BACE);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xB0074A);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFAFA);

/// How far the pictures of `art/berry/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 27.0, name: [41.0, 43.0], end: 8.0, gap: 8.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xFFDB99),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::TAG,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Berry {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0xFFF5EF), Rgba::hex(0xFFEAD8), Rgba::hex(0xE3F8FF), Rgba::hex(0xFADEFF)];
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

impl Berry {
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

impl Theme for Berry {
    fn name(&self) -> [&'static str; 2] {
        ["베리 참", "Berry Charm"]
    }
    fn group(&self) -> u16 {
        art::BERRY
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
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 34.0, line.w, 42.0);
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
        bar(p.list, t.full.inset(2.0), LIVE);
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
                } else if i == 1 {
                    PALE
                } else {
                    LIVE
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
        let from = p.list.cmds.len();
        // carried in the queue: it lies over the others
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let queue = p.page == Page::Queue;
        // While swiping, the shared word is clipped to the exposed area. Fit it there.
        if queue && at.x < PLACES.rows[0].x {
            let exposed = PLACES.rows[0].x - at.x;
            let edge = at.x + at.w;
            let r = Rect::new(edge, at.y, exposed, at.h);
            p.list.clip(Some(Rect::new(edge.max(0.), PLACES.rows[0].y, exposed, PLACES.rows[p.large as usize].h)));
            bar(p.list, r, INK);
            let f = fit(p.letters, &[Font::Body, Font::Small], exposed - 4., p.words.remove);
            // half a word says nothing: it comes when there is room for all of it
            if exposed - 4. >= p.letters.width(f, p.words.remove) as f32 {
                label(p, f, r.inset(2.), Align::Middle, PALE, p.words.remove);
            } else if exposed >= 20. {
                put(p.list, &a::BACK, r.middle().0, r.middle().1, PALE);
            }
            p.list.clip(p.clip);
        }
        let chosen = feel.chosen || carried || feel.down;
        let paper = if chosen {
            &a::PICK
        } else if queue {
            &a::TICKET
        } else {
            &a::TAG
        };
        let r = Rect::new(at.x + 6., at.y + 1., at.w - 7., at.h - 3.);
        lay(p.list, paper, RIM, r, Rgba::WHITE);
        let pin = at.x + 8.;
        let y = at.middle().1;
        bar(p.list, Rect::new(pin - 1., at.y, 2., at.h), if queue { LIVE } else { NOTE });
        bar(p.list, Rect::new(pin, at.y, 1., at.h), Rgba::hex(0xffc263));
        let next = queue && row.pushed && !row.playing && !row.past;
        // The large tag clips onto the chain in place of the pearl.
        let shape = if next && p.large {
            RowShape { sign: 13., ..SHAPE }
        } else if next {
            let half = p.letters.width(Font::Body, p.words.next) as f32 * 0.5 + 4.;
            RowShape { sign: 19. + half, ..SHAPE }
        } else {
            SHAPE
        };
        let x = build::row(p, at, row, push, &shape);
        if !next || !p.large {
            if chosen {
                put(p.list, &a::LOVE, pin + 2., y + 2. * ease(feel.t), Rgba::WHITE);
            } else {
                put(p.list, &a::PEARL, pin, y, Rgba::WHITE);
            }
        }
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
            bar(p.list, r, INK);
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::PULL, x, y, Rgba::WHITE);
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
        if p.page == Page::Drawer {
            lay(p.list, &a::TAG, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, PALE);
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
        if feel.down {
            bar(p.list, at, RULE);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::LOVE, at.x + 10.0, at.y + at.h / 2.0, Rgba::WHITE);
        }
        let f = if p.large { Font::Title } else { Font::Body };
        let r = Rect::new(at.x + 23.0, at.y, at.w - 30.0, at.h);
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
        let inset = if p.naming {
            10.
        } else {
            put(p.list, &a::LENS, at::TYPED.x + 14., at::TYPED.middle().1, LIVE);
            26.
        };
        let r = Rect::new(at::TYPED.x + inset, at::TYPED.y, at::TYPED.w - inset - 14., at::TYPED.h);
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
        if rows.len() != 1 {
            build::behind(p.list, &a::ROOM, 0.0);
        }
        let all = Rect::new(20.0, 30.0, 360.0, 180.0);

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 75., Rgba::WHITE);
                lay(p.list, &a::TAG, RIM, Rect::new(18., 117., 364., 61.), Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 126.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 150.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                build::behind(p.list, &a::WALL, 0.);
                let pic = Rect::new(25., 56., 128., 128.);
                put(p.list, &a::PENDANT, 278., 185., Rgba::WHITE);
                put(p.list, &a::CHERRY, 206., 177., Rgba::WHITE);
                put(p.list, &a::BELL, 364., 179., Rgba::WHITE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                build::alone(p, Rect::new(195., 43., 194., 89.), 0.5, 15., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let at = if rows.len() == 1 {
            let r = Rect::new(14., 217., 157., 20.);
            lay(p.list, &a::TAG, RIM, r, Rgba::WHITE);
            r
        } else {
            let r = Rect::new(16., 214., 368., 22.);
            lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
            r
        };
        label(p, Font::Body, at, Align::Middle, if rows.len() == 1 { LIVE } else { PALE }, &found);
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
        lay(p.list, &a::DARK, RIM, Rect::new(-6., -4., 412., 27.), Rgba::WHITE);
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
                if c.low { Rgba::hex(0xffdf71) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10., 160., 380., 70.);
        lay(p.list, &a::TAG, RIM, r, Rgba::WHITE);
        for x in [r.x + 3., r.x + r.w - 3.] {
            put(p.list, &a::PEARL, x, r.y + 9., Rgba::WHITE);
            put(p.list, &a::LOVE, x, r.y + 35., Rgba::WHITE);
            put(p.list, &a::PEARL, x, r.y + 61., Rgba::WHITE);
        }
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
            bar(p.list, Rect::new(x - 1., r.y + 6., 3., 104.), INK);
            bar(p.list, Rect::new(x, r.y + 6., 1., 104.), Rgba::hex(0xffcc70));
            let held = feel[i].chosen || feel[i].down;
            put(
                p.list,
                if held { &a::LOVE } else { &a::FADER },
                x,
                build::slider(*r, gains[i]),
                if on || held { Rgba::WHITE } else { RULE },
            );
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
        let cord = Rect::new(at.x + 3., at.y + 2., at.w - 6., 64.);
        lay(p.list, &a::PLATE, RIM, cord, Rgba::WHITE);
        for (i, (points, level)) in [left, right].into_iter().zip(levels).enumerate() {
            let y = cord.y + 17. + i as f32 * 29.;
            let x = cord.x + 28.;
            let k = (cord.w - 41.) / points.len().max(1) as f32;
            let hue = [LIVE, Rgba::hex(0x176466)][i];
            let mut prev = (x, y);
            for (j, v) in points.iter().enumerate() {
                let next = (x + (j + 1) as f32 * k, y + (*v as f32 - 128.) * 0.095);
                thread(p.list, prev, next, hue);
                prev = next;
            }
            put(p.list, &a::LOVE, x - 14., y, Rgba::WHITE.fade(0.28 + 0.72 * level as f32 / 255.));
            put(p.list, &a::PEARL, prev.0, prev.1, Rgba::WHITE);
        }
        let foot = at.y + at.h - 9.;
        let height = foot - cord.y - cord.h - 10.;
        let velvet = Rect::new(at.x + 4., foot - height - 5., at.w - 8., height + 13.);
        lay(p.list, &a::VELVET, RIM, velvet, Rgba::WHITE);
        let rod = Rect::new(at.x + 4., foot - height - 6., at.w - 8., 6.);
        bar(p.list, rod, INK);
        bar(p.list, Rect { y: rod.y + 1., h: 3., ..rod }, Rgba::hex(0xe78e37));
        bar(p.list, Rect { y: rod.y + 1., h: 1., ..rod }, Rgba::hex(0xffefb4));
        for i in 0..24 {
            let x = at.x + 13. + i as f32 * (at.w - 26.) / 23.;
            let y = foot - height * peaks[i] as f32 / 255.;
            bar(p.list, Rect::new(x - 1., foot - height, 2., height), NOTE);
            bar(p.list, Rect::new(x, foot - height, 1., height), Rgba::hex(0xffde93));
            put(p.list, &a::PEARL, x, foot - height - 2., Rgba::WHITE);
            let lit = build::lit(bands[i], 11);
            for j in 0..lit {
                put(
                    p.list,
                    if i % 4 < 2 { &a::BEAD } else { &a::MILK },
                    x,
                    foot - height * j as f32 / 11.,
                    Rgba::WHITE,
                );
            }
            put(p.list, &a::PEARL, x, y, Rgba::WHITE);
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
impl Berry {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let r = Rect { y: at.y + 1., h: at.h - 4., ..at };
        bar(p.list, Rect::new(at.x - 3., at.y, 2., at.h), INK);
        bar(p.list, Rect::new(at.x - 2., at.y, 1., at.h), Rgba::hex(0xffc263));
        lay(p.list, if chosen { &a::PICK } else { &a::TAG }, RIM, r, Rgba::WHITE);
        put(p.list, if chosen { &a::LOVE } else { &a::PEARL }, at.x - 2., at.middle().1, Rgba::WHITE);
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 16.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 11.0, at.y + 7.0, side, side));
            x = at.x + side + 23.0;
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

/// Floss joins the beads and forms the two traces in the sound page.
/// Give the line some width on steep slopes as well as flat ones.
fn thread(l: &mut List, (x, y): (f32, f32), (u, v): (f32, f32), c: Rgba) {
    let s = if v > y { -0.7 } else { 0.7 };
    let b = a::BLANK;
    let uv = (b.x as f32 + 2., b.y as f32 + 2.);
    l.quad(
        b.tex,
        Blend::Alpha,
        [(x - s, y - 0.8), (u - s, v - 0.8), (x + s, y + 0.8), (u + s, v + 0.8)],
        [uv; 4],
        [c; 4],
        [0.; 4],
    );
}

#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    sway: [f32; 2],
}

// The last pearl changes colour at the end, even on files with rounded durations.
fn coloured(ms: u32, duration: u32) -> u32 {
    if duration == 0 {
        return 0;
    }
    (17. * (ms.min(duration) as f32 / duration as f32) + 0.5) as u32
}

#[test]
fn beads_count_the_song_and_stop_at_the_clasp() {
    assert_eq!(coloured(0, 0), 0);
    assert_eq!(coloured(0, 1000), 0);
    assert_eq!(coloured(u32::MAX, 1000), 17);
    for i in 0..=17 {
        assert_eq!(coloured(i * 1000, 17_000), i);
    }
}

impl Above {
    fn strap(&self, l: &mut List, now: &Now) {
        if now.state != Playing::Nothing && now.len_ms > 0 {
            let full = coloured(now.ms, now.len_ms);
            let pos = |i: f32| (2. + 11. * i, 225. - 0.52 * (i - 8.) * (i - 8.));
            thread(l, (-10., 181.), pos(0.), INK);
            for i in 0..16 {
                thread(l, pos(i as f32), pos((i + 1) as f32), INK);
            }
            thread(l, pos(16.), (206., 142.), INK);
            for i in 0..17 {
                let (x, y) = pos(i as f32);
                put(l, if i < full { &a::BEAD } else { &a::MILK }, x, y, Rgba::WHITE);
            }
        }
        let [left, right] = self.sway;
        // The pivot is the centre of the first link, eight pixels into the artwork.
        for (s, x, angle) in [
            (&a::BELL, 364., (0.11 + 0.085 * right) * libm::sinf(3. * self.phase + 1.1)),
            (&a::CHERRY, 206., (0.14 + 0.13 * left) * libm::sinf(2. * self.phase - 0.6)),
            (&a::PENDANT, 278., (0.21 + 0.08 * (left + right)) * libm::sinf(2. * self.phase)),
        ] {
            let d = s.size().1 * 0.5 - 14.;
            l.turned(s, x - d * libm::sinf(angle), 142. + d * libm::cosf(angle), angle, 1., Rgba::WHITE, 0.);
        }
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::BERRY
    }

    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let speed = ease(self.stage.motor);
        if speed > 0. {
            self.phase += 1.85 * speed * m.run();
            if self.phase >= core::f32::consts::TAU {
                self.phase -= core::f32::consts::TAU;
            }
            for (v, to) in self.sway.iter_mut().zip(self.stage.loud) {
                build::swing(v, to, m.run(), 0.28, 0.55);
            }
        }
        went.moves || speed > 0.
    }

    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }

    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        self.strap(l, &now);
        let pic = Rect::new(25., 56., 128., 128.);
        let s = &mut self.stage;
        let r = Rect::new(195., 47., 195., 18.);
        s.title.hidden();
        if now.state == Playing::Nothing {
            l.stretch(&a::WAITING, pic, Rgba::WHITE, 0.);
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 82., ..r }, Align::Middle, NOTE, w.not_playing);
        }
        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    l.quad(
                        tex,
                        Blend::Alpha,
                        [(25., 56.), (153., 56.), (25., 184.), (153., 184.)],
                        uv,
                        [Rgba::WHITE.fade(c); 4],
                        [0.; 4],
                    );
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 0.),
            }
        }
        if t.large {
            let r = Rect::new(r.x, 42., r.w, 70.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 18., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            let y = if lines == 1 { 74. } else { 84. };
            t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, NOTE, now.artist);
            t.draw_in(l, Font::Body, Rect { y: y + 15., ..r }, Align::Left, NOTE, now.album_name);
        }
        let clock = Rect { y: 115., h: 15., ..r };
        t.draw_in(l, Font::Body, clock, Align::Left, LIVE, &words::time(now.ms));
        t.draw_in(l, Font::Body, Rect { x: r.x + 68., w: r.w - 68., ..clock }, Align::Right, NOTE, now.format);
    }
}
