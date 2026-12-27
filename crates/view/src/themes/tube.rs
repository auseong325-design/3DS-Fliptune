// SPDX-License-Identifier: MIT
//! Glass Tube
//!
//! A mini component seen head on, smoked glass between the listener and a ceramic phosphor plate.
//! An aquarium swims across an album transparency in the left half of the tube.
//! A school advances on six contacts. The envelope selects one of three depths.
//! Twenty-four ladders hold the tips of the sound. A row of shells counts through the song.
//! Grid, stretched wires, glass seam, silver getter and edge reflections stand at different depths.
//! Below, the play button sits in the collar of a volume knob. Two rubber paddles flank it.
//! Lists, settings, notes and lyrics share a long window. The selected dots wake up together.
//! A queue of fish leaves bubbles behind. Searching lights the teeth under matching letters.
//! The ten tone controls are stacks of the same cells. Records stand in ribbed changer magazines.
//! Rubber domes collapse quietly. The relay closes with a smaller second contact.
use crate::{
    art::{self, tube as a, tube_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Tube>::default() as _)
}

const INK: Rgba = Rgba::hex(0x78FFE2);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x9DD6CD);
const FAINT: Rgba = Rgba::hex(0x849C9F);
const RULE: Rgba = Rgba::hex(0x1B3939);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0xFFC45C);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xEFFFFA);

/// How far the pictures of `art/tube/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [1.0, 1.0, 1.0, 2.0];
const RED: Rgba = Rgba::hex(0xFF6452);
const OFF: Rgba = Rgba::hex(0x193031);
const NIGHT: Rgba = Rgba::hex(0x061013);

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [27.0, 30.0], end: 8.0, gap: 4.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x10181C),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Tube {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [INK, PALE, NOTE, LIVE];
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
        _ => PALE,
    }
}

fn teeth(l: &mut List, r: Rect) {
    for i in 0..(r.w as usize / 4).max(1) {
        bar(l, Rect::new(r.x + i as f32 * 4., r.y, 3., 2.), LIVE);
    }
}
fn charge(l: &mut List, r: Rect, held: bool) {
    bar(l, r, if held { Rgba::hex(0x574127) } else { Rgba::hex(0x104440) });
    for i in 0..(r.w as usize / 4) {
        bar(l, Rect::new(r.x + i as f32 * 4., r.y + 2., 1., r.h - 4.), NIGHT.fade(0.22));
    }
    for i in 0..(r.h as usize / 3) {
        bar(l, Rect::new(r.x, r.y + i as f32 * 3., r.w, 1.), INK.fade(0.065));
    }
}
impl Tube {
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

// Fixed legends first borrow a smaller face, then a second line. A short
// window (the end of a rubber key) can use slightly closer horizontal pitch.
fn legend(p: &mut Pen, face: Font, r: Rect, align: Align, c: Rgba, text: &str) {
    let f = fit(p.letters, &[face, Font::Body, Font::Small], r.w, text);
    let wide = p.letters.width(f, text) as f32;
    if wide > r.w && r.h >= 23. {
        if let build::Title::Two(first, last) = build::title(p.letters, f, r.w, text) {
            let line = Rect { h: 12., y: r.middle().1 - 12., ..r };
            label(p, f, line, align, c, first);
            label(p, f, line.moved(0., 12.), align, c, &last);
            return;
        }
    }
    if wide > r.w && r.w >= wide * 0.76 {
        let top = p.letters.centre(f, r).y;
        p.letters.draw_on(p.list, f, c, text, &|x, y| (r.x + x * (r.w / wide), top + y, 0.));
    } else {
        label(p, f, r, align, c, text);
    }
}

/// When the row is only a little way out, a stamped backspace takes the place
/// of the word. Draw it in the opening, never underneath the opaque swipe lip.
pub(crate) fn reveal(p: &mut Pen, r: Rect, action: &str) {
    let r = Rect { h: r.h - 1., ..r };
    if r.w < 1. {
        return;
    }
    bar(p.list, r, Rgba::hex(0x713324));
    if r.w >= p.letters.width(Font::Small, action) as f32 + 2. {
        label(p, Font::Small, r, Align::Middle, PALE, action);
    } else if r.w >= 16. {
        put(p.list, &a::BACK, r.middle().0, r.middle().1, PALE);
    }
}

impl Theme for Tube {
    fn name(&self) -> [&'static str; 2] {
        ["유리관", "Glass Tube"]
    }
    fn group(&self) -> u16 {
        art::TUBE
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
            let s = if feel[i].down {
                &a::TAB_DOWN
            } else if i == now {
                &a::TAB_ON
            } else {
                &a::TAB
            };
            p.list.sprite(s, r.x, 0., Rgba::WHITE, 0.);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if feel[i].down {
                LIVE
            } else if i == now {
                INK
            } else {
                Rgba::hex(0xC0C6CD)
            };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 1.0, 1.0, 62.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 44.0, line.w, 20.0);
            let f = p.font();
            return label(p, f, r, Align::Middle, NOTE, p.words.not_playing);
        };

        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        for i in 0..46 {
            let x = line.x + i as f32 * 6.;
            bar(p.list, Rect::new(x, line.y, 5., 7.), if x + 3. <= t.knob { INK } else { RULE });
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        bar(p.list, Rect::new(t.knob - 1., 57., 2., 11.), LIVE);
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
            if i == 1 {
                let a = (p.m.model.status().loud as f32 / 63. - 0.5) * 4.537856;
                let (u, v) = (libm::sinf(a), -libm::cosf(a));
                for j in 39..=46 {
                    bar(p.list, Rect::new(x + u * j as f32 - 1., y + v * j as f32 - 1., 2., 2.), LIVE);
                }
            }
            if f.chosen || i == 1 {
                bar(
                    p.list,
                    Rect::new(x - 7., y + 20. + f.down as u32 as f32, 14., 2.),
                    if f.chosen { INK } else { LIVE },
                );
            }
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            let y = y + f.down as u32 as f32;
            put(p.list, sign, x, y + 1., NIGHT);
            put(
                p.list,
                sign,
                x,
                y,
                if f.off {
                    FAINT
                } else if f.down {
                    LIVE
                } else {
                    PALE
                },
            );
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = cap(p.list, at, feel).inset(2.);
        if feel.on || feel.chosen {
            bar(p.list, Rect::new(r.x + r.w / 2. - 8., r.y + r.h - 1., 16., 1.), if feel.chosen { LIVE } else { INK });
        }
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                let r = if build::latched(at, value, feel) { build::over_lamp(p, r) } else { r };
                legend(p, f, r, Align::Middle, ink(feel), text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if two.w < p.letters.width(g, v) as f32 || one.w < p.letters.width(f, text) as f32 {
                    let row = Rect { h: r.h * 0.5, ..r };
                    legend(p, Font::Small, row, Align::Middle, PALE, text);
                    legend(p, Font::Small, row.moved(0., row.h), Align::Middle, c, v);
                } else {
                    label(p, f, one, Align::Left, PALE, text);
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
        name(p, fit(p.letters, &[Font::Bold, Font::Body, Font::Small], r.w, text), r, Align::Left, INK, text);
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
        let carried = queue && feel.down && feel.t > 0.;
        let lit = feel.chosen || feel.down;
        let r = Rect { h: at.h - 1., ..at };
        if lit {
            charge(p.list, r, feel.down);
        } else {
            for x in [at.x + 3., at.x + at.w - 12.] {
                bar(p.list, Rect::new(x, at.y + r.h, 9., 1.), RULE);
            }
        }
        let mut shape = SHAPE;
        if queue && row.pushed && !p.large {
            shape.sign = 23. + (p.letters.width(Font::Body, p.words.next) as f32 + 8.) / 2.;
        }
        let x = build::row(p, at, row, push, &shape);
        let faint = row.broken || row.past;
        let c = if faint {
            FAINT
        } else if lit {
            PALE
        } else {
            INK
        };
        let note = if faint { FAINT } else { NOTE };
        // In large type the red tag takes the red fish's place.
        if !queue {
            self.sign(p, x.front, x.sign, note);
        } else if !p.large || x.next.is_none() {
            let (s, c) = if row.past {
                (&a::FOAM, FAINT)
            } else if row.playing {
                (&a::FISH, LIVE)
            } else if row.pushed {
                (&a::FISH, RED)
            } else {
                (&a::FISH, Rgba::hex(0x396364))
            };
            put(p.list, s, at.x + 12., x.sign.1, c);
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, INK);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            let f = fit(p.letters, &[Font::Body, Font::Small], r.w, row.note);
            label(p, f, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, if faint { FAINT } else { LIVE }, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, LIVE);
        }
        if let Some(r) = x.next {
            label(p, Font::Body, r, Align::Middle, RED, p.words.next);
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
            label(p, f, r, Align::Middle, if t.feel.on { LIVE } else { PALE }, text);
        }
        if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        bar(p.list, r, if feel.down { NIGHT } else { RULE });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), LIVE);
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, if here { NIGHT } else { INK }, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, PALE.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        p.list.stretch(&a::WEED, Rect::new(79., 96., 162., 43.), INK.fade(0.72), 0.);
        for i in 0..5 {
            put(p.list, &a::SWIM, 70. + 45. * i as f32, 76. + 18. * (i % 2) as f32, OFF);
        }
        label(p, Font::Bold, Rect::new(13., 146., 294., 18.), Align::Middle, INK, text);
        label(p, Font::Body, Rect::new(13., 165., 294., 17.), Align::Middle, NOTE, note);
    }
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        put(p.list, &a::WEED, 160., at.y + 27., INK.fade(0.6));
        label(p, Font::Bold, Rect { y: at.y + 50., h: 19., ..at }, Align::Middle, INK, text);
        label(p, Font::Body, Rect { y: at.y + 69., h: 17., ..at }, Align::Middle, NOTE, note);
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
        bar(p.list, m.line, OFF);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.on || feel.down {
            charge(p.list, at, feel.down);
        }
        if feel.on && p.index == 0 {
            put(p.list, &a::FISH, at.x + 10.0, at.y + at.h / 2.0, LIVE);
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
        if !p.naming {
            put(p.list, &a::FISH, 22., 44., INK);
        }
        let r = Rect::new(at::TYPED.x + 28.0, at::TYPED.y, at::TYPED.w - 39.0, at::TYPED.h);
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
        build::behind(p.list, &a::WALL, 9.);
        // The contacts stay exposed even behind a full column of results.
        let ends = match rows.len() {
            0 => [389.; 3],
            1 => [165., 165., 389.],
            _ => [17.; 3],
        };
        wires(p.list, false, ends);
        let all = Rect::new(18., 31., 364., 174.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                for i in 0..6 {
                    let x = 31. + i as f32 * 61.;
                    put(p.list, if i % 2 == 0 { &a::SWIM } else { &a::TURN }, x + 13., 59. + 14. * (i % 2) as f32, OFF);
                    put(p.list, &a::FOAM, x + 36., 53., RULE);
                }
                p.list.sprite(&a::WEED, 19., 152., INK.fade(0.82), 6.);
                p.list.stretch(&a::WEED, Rect::new(168., 144., 213., 56.), INK.fade(0.73), 6.);
                glass(p.list, false);
                label(p, Font::Title, Rect::new(30.0, 94.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 122.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                let pic = Rect::new(26., 46., 128., 128.);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                p.list.sprite(&a::MESH, 14., 47., NIGHT.fade(0.7), 0.);
                p.list.sprite(&a::WEED, 15., 143., INK, 0.);
                p.list.sprite(&a::SWIM, 173., 150., LIVE, 0.);
                p.list.sprite(&a::FOAM, 219., 148., INK, 0.);
                for i in 0..12 {
                    put(p.list, &a::SHELL, 243. + 11. * i as f32, 174., OFF);
                }
                build::alone(p, Rect::new(174., 44., 196., 104.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 29.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        glass(p.list, false);
        label(p, Font::Body, Rect::new(20., 205., 360., 18.), Align::Middle, LIVE, &found);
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
            put(p.list, &a::FISH, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let r = Rect::new(at.x + 24., at.y, at.w - 28., at.h - 1.);
        legend(p, p.font(), r, Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn choice_value(&mut self, p: &mut Pen, at: Rect, value: &str) {
        legend(p, Font::Body, Rect { w: at.w - 8., ..at }, Align::Right, NOTE, value);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, RULE);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        // Some sets of translated choices take up the whole width. Keep
        // their horizontal touch bounds and engrave the name above the keys.
        let stacked = !text.is_empty() && r.w + 6. < p.letters.width(Font::Small, text) as f32 * 0.76;
        if stacked {
            legend(p, Font::Small, Rect::new(at.x + 5., at.y, at.w - 10., 12.), Align::Left, INK, text);
        } else {
            legend(p, f, Rect { x: r.x - 3., w: r.w + 6., ..r }, Align::Left, INK, text);
        }
        for v in all {
            let key = if stacked {
                let x = v.at.x.max(at.x + 3.);
                Rect::new(x, at.y + 12., v.at.x + v.at.w - x, at.h - 14.)
            } else {
                v.at
            };
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, key, Rgba::WHITE);
                key
            } else {
                cap(p.list, key, v.feel)
            };
            legend(
                p,
                if stacked { Font::Small } else { f },
                r,
                Align::Middle,
                if v.on { LIVE } else { ink(v.feel) },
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
        bar(p.list, Rect::new(r.x + 7., r.y + 4., r.w - 14., 1.), LIVE);
        let f = build::noted(p, text);
        // larger letters keep off the line at the top
        let down = if f == Font::Body { 0. } else { 2. };
        legend(p, f, Rect::new(r.x + 6., r.y + down, r.w - 12., r.h), Align::Middle, PALE, text);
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
        self.scene.sung = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 154.0, 380.0, 73.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let band = build::band(p, Rect::new(16., r.y + 20. + up, 368., 30.), r.w - 52., lines[1]);
        bar(p.list, band, RULE);
        put(p.list, &a::FISH, 27., r.y + 34. + up, LIVE);
        let row = |y: f32, h: f32| Rect::new(r.x + 26.0, r.y + y + up, r.w - 52.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, LIVE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 52.0, lines[1]);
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
            let held = feel[i].chosen || feel[i].down;
            let y = build::slider(*r, gains[i]);
            for j in 0..=24 {
                let h = r.y + 10. + 4. * j as f32;
                let c = if j == 12 {
                    LIVE
                } else if h < y - 1. {
                    OFF
                } else if j == 0 {
                    RED
                } else if on || held {
                    INK
                } else {
                    NOTE.fade(0.55)
                };
                bar(p.list, Rect::new(r.x + 5., h - 1., 20., 3.), c);
            }
            for dx in [1., 26.] {
                bar(p.list, Rect::new(r.x + dx, y - 2., 3., 5.), if held { LIVE } else { PALE });
            }
        }
        for (i, r) in at.iter().enumerate() {
            label(
                p,
                Font::Small,
                Rect::new(r.x, r.y + 116., r.w, 14.),
                Align::Middle,
                if feel[i].chosen { LIVE } else { INK },
                names[i],
            );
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
        build::behind(p.list, &a::WALL, 9.);
        wires(p.list, false, [389.; 3]);
        for (j, wave) in [left, right].into_iter().enumerate() {
            let y = 36. + j as f32 * 36.;
            let mut last = 0;
            for (i, v) in wave.iter().take(96).enumerate() {
                let level = (*v as i32 - 128) / 11;
                let x = 46. + i as f32 * 3.5;
                bar(p.list, Rect::new(x, y + 11. - level.max(last) as f32, 3.5, (level - last).abs() as f32 + 2.), INK);
                last = level;
            }
            for i in 0..42 {
                let c = if i >= build::lit(levels[j], 42) {
                    OFF
                } else if i > 37 {
                    RED
                } else {
                    LIVE
                };
                bar(p.list, Rect::new(46. + 8. * i as f32, y + 25., 7., 3.), c);
            }
            put(p.list, if j == 0 { &a::LEFT } else { &a::RIGHT }, 30., y + 13., LIVE);
        }
        meter(p.list, &bands.map(|v| build::lit(v, 18)), &peaks.map(|v| build::lit(v, 18)), 1., true, false);
        glass(p.list, false);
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
impl Tube {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, Rgba::hex(0x134440));
        }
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
            teeth(p.list, r);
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

/// Three independently wired rows of six. The amber fish changes rows only at a contact,
/// with a dead band at each threshold so the school never chatters between two depths.
#[derive(Default)]
struct Above {
    stage: Stage,
    sung: bool,
    phase: u32,
    lane: usize,
    cells: [usize; 24],
    peaks: [f32; 24],
    hold: [f32; 24],
    controls: (bool, build::Repeat, i32),
}

const STEP: u32 = 200;
fn lane(level: f32, old: usize) -> usize {
    if level > 0.67 || (old == 0 && level > 0.55) {
        0
    } else if level < 0.23 || (old == 2 && level < 0.34) {
        2
    } else {
        1
    }
}
fn position(phase: u32) -> usize {
    let n = (phase % 10) as usize;
    n.min(10 - n)
}

fn tank(l: &mut List, x: f32, y: f32, school: Option<(u32, usize)>, power: f32, progress: f32) {
    let (tick, row) = school.unwrap_or_default();
    let place = position(tick);
    for j in 0..3 {
        for i in 0..6 {
            let front = school.is_some() && j == row && i == place;
            let behind = school.is_some() && j != row && i == position(tick + 3 + j as u32);
            let col = Rgba::hex(0x254443).fade(0.56);
            let dir = if j == 1 { &a::TURN } else { &a::SWIM };
            let xx = x + 21. * i as f32;
            let yy = y + 33. * j as f32;
            if !front && !behind {
                l.stretch(dir, Rect::new(xx + 10., yy + 8., 25., 18.), col, 7.);
            }
        }
    }
    if school.is_some() {
        for j in 0..3 {
            let big = j == row;
            let n = if big { tick } else { tick + 3 + j as u32 };
            let i = position(n);
            let xx = x + 21. * i as f32;
            let yy = y + 33. * j as f32;
            let dir = if n % 10 >= 5 { &a::TURN } else { &a::SWIM };
            if big {
                let rect = Rect::new(xx - 4., yy - 3., 54., 40.);
                l.stretch(dir, rect, Rgba::hex(0xFFD16C).fade(power), 7.);
                l.blend(Blend::Add);
                l.stretch(if n % 10 >= 5 { &a::TRAIL } else { &a::AURA }, rect, LIVE.fade(power * 0.29), 7.);
                l.blend(Blend::Alpha);
            } else {
                l.stretch(dir, Rect::new(xx + 8., yy + 6., 30., 22.), INK.fade(power * 0.96), 7.);
            }
        }
    }
    l.sprite(&a::WEED, x, y + 83., Rgba::hex(0x43DBA3).fade(power * 0.83), 6.);
    for (i, dx) in [6., 139., 71.].into_iter().enumerate() {
        for k in 0..6 {
            let yy = y + 91. - k as f32 * 16.;
            let on = school.is_some() && (k + 6 - (tick as usize + i) % 6) % 6 < 2;
            let c = if on { INK.fade(power) } else { OFF };
            l.sprite(if k % 2 == 0 { &a::BEAD } else { &a::BUBBLE }, x + dx + (k % 2) as f32 * 3., yy, c, 6.);
        }
    }
    if school.is_some() {
        for i in 0..18 {
            l.sprite(
                &a::SHELL,
                x + 4. + i as f32 * 8.,
                y + 134.,
                if i as f32 + 0.5 <= progress * 18. { LIVE.fade(power) } else { OFF },
                6.,
            );
        }
    }
}
fn wires(l: &mut List, paused: bool, ends: [f32; 3]) {
    let c = if paused { Rgba::hex(0xc77756).fade(0.42) } else { Rgba::hex(0xd19977).fade(0.19) };
    for (y, end) in [58., 115., 181.].into_iter().zip(ends) {
        l.rect(Rect::new(11., y, end - 11., 1.), c, 5.);
        if end < 389. {
            l.rect(Rect::new(383., y, 6., 1.), c, 5.);
        }
    }
}
fn glass(l: &mut List, lyric: bool) {
    l.rect(Rect::new(10., 26., 380., 1.), Rgba::hex(0x9ab3b5).fade(0.39), -1.);
    let pane = if lyric { ft_draw::Sprite { h: 131, ..a::GLASS } } else { a::GLASS };
    l.sprite(&pane, 6., 23., Rgba::hex(0xabc7d5), -3.);
}

fn digits(l: &mut List, ms: Option<u32>, power: f32) {
    let n = ms.unwrap_or(0) / 1000;
    let min = n / 60;
    let all = [&a::D0, &a::D1, &a::D2, &a::D3, &a::D4, &a::D5, &a::D6, &a::D7, &a::D8, &a::D9];
    if min >= 60 {
        let hours = min / 60;
        let count = if hours >= 1000 {
            4
        } else if hours >= 100 {
            3
        } else {
            2
        };
        let w = if count > 2 { 14. } else { 17. };
        let mut x = 15.;
        for (v, places) in [(hours, count), (min % 60, 2), (n % 60, 2)] {
            if x > 15. {
                l.stretch(&a::COLON, Rect::new(x, 193., 7., 27.), INK.fade(power), 0.);
                x += 7.;
            }
            for i in (0..places).rev() {
                let k = (v / 10u32.pow(i)) % 10;
                let r = Rect::new(x, 193., w, 27.);
                l.stretch(&a::D8, r, OFF, 0.);
                l.stretch(all[k as usize], r, INK.fade(power), 0.);
                x += w;
            }
        }
        return;
    }
    let mut x = 17.;
    let mut number = |v: u32, colon: bool| {
        for k in [v / 10 % 10, v % 10] {
            l.sprite(&a::D8, x, 190., OFF, 0.);
            if ms.is_some() {
                l.sprite(all[k as usize], x, 190., INK.fade(power), 0.);
            }
            x += 25.;
        }
        if colon {
            l.sprite(&a::COLON, x, 190., if ms.is_some() { INK.fade(power) } else { OFF }, 0.);
            x += 10.;
        }
    };
    number(min, true);
    number(n % 60, false);
}
fn meter(l: &mut List, cells: &[usize; 24], peaks: &[usize; 24], power: f32, large: bool, sung: bool) {
    let (x, strip, n, bottom) =
        if large { (20., a::WIDE, 18, 218.) } else { (166., a::LADDER, 13, if sung { 151. } else { 178. }) };
    let rows = if sung { 9 } else { n };
    for (i, (&level, &peak)) in cells.iter().zip(peaks).enumerate() {
        let xx = x + strip.w as f32 * i as f32;
        let draw = |l: &mut List, a: usize, b: usize, c: Rgba| {
            if a < b {
                let piece = ft_draw::Sprite { h: (6 * (b - a)) as u16, ..strip };
                l.sprite(&piece, xx, bottom - 6. * b as f32, c, 0.);
            }
        };
        let scale = |v: usize| (v.min(n) * rows + n / 2) / n;
        let full = scale(level);
        let high = scale(peak);
        draw(l, full, rows, OFF);
        draw(l, 0, full, INK.fade(power));
        if high > 0 {
            if large || high + 2 >= rows {
                draw(l, high - 1, high, RED.fade(power));
            } else if high > full {
                // A slice from the centre of the same strip keeps all 24 ladders in one order.
                let tip = ft_draw::Sprite { y: strip.y + 2, h: 2, ..strip };
                l.sprite(&tip, xx, bottom - 6. * high as f32 + 2., RED.fade(power), 0.);
            }
        }
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::TUBE
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let now = m.model.now();
        let since = self.stage.title.since;
        if !m.plays() {
            self.stage.title.hidden();
        }
        let went = self.stage.step(m);
        if !went.plays && !went.new {
            self.stage.title.since = since;
        }
        let mut changed = went.moves;
        let controls =
            (m.model.shuffle(), build::Repeat::of(&now, m.model.repeat()), m.model.setting(crate::model::Setting::Eq));
        changed |= core::mem::replace(&mut self.controls, controls) != controls;
        if went.new {
            self.peaks = [0.; 24];
            self.hold = [0.; 24];
            self.phase = 0;
            self.lane = 1;
        }
        if went.plays {
            let phase = now.ms / STEP;
            if phase != self.phase || went.new {
                self.phase = phase;
                self.lane = lane(self.stage.loud[0].max(self.stage.loud[1]), self.lane);
                changed = true;
            }
            let bands = m.model.bands();
            for (i, v) in bands.into_iter().enumerate() {
                let n = (v.clamp(0., 1.) * 13. + 0.5) as usize;
                let was = self.peaks[i] as usize;
                if n >= was {
                    self.peaks[i] = n as f32;
                    self.hold[i] = 0.21;
                } else if self.hold[i] > 0. {
                    self.hold[i] -= m.dt;
                } else {
                    self.peaks[i] = (self.peaks[i] - m.dt * 10.).max(n as f32);
                }
                changed |= was != self.peaks[i] as usize || self.cells[i] != n;
                self.cells[i] = n;
            }
        } else if now.state == Playing::Nothing || m.still() {
            self.cells = [0; 24];
            self.peaks = [0.; 24];
        }
        changed
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let w = m.model.words();
        let present = now.state != Playing::Nothing;
        let power = if now.state == Playing::Yes { 1. } else { 0.55 };
        let s = &mut self.stage;
        build::behind(l, &a::WALL, 9.);
        for (face, alpha) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            if let Some((tex, uv)) = face.whole() {
                l.quad(
                    tex,
                    Blend::Alpha,
                    [(31., 36.), (151., 36.), (31., 156.), (151., 156.)],
                    uv,
                    [Rgba::hex(0x5EB8B0).fade(alpha * 0.76); 4],
                    [8.; 4],
                );
            }
        }
        if s.face.is_some_and(|f| f.whole().is_some()) || (s.fade < 1. && s.before.is_some_and(|f| f.whole().is_some()))
        {
            l.sprite(&a::VIGNETTE, 14., 34., NIGHT, 8.);
        }
        let progress = build::over(&now, None);
        tank(l, 15., 36., present.then_some((self.phase, self.lane)), power, progress);
        wires(l, power < 1., [165., 389., 389.]);
        let mesh = if self.sung { ft_draw::Sprite { h: 120, ..a::MESH } } else { a::MESH };
        l.sprite(&mesh, 14., 34., NIGHT, 3.);
        l.sprite(&a::DOTS, 166., 32., INK.fade(0.78), 3.);
        meter(l, &self.cells, &self.peaks.map(|v| v as usize), power, false, self.sung);
        if !self.sung {
            digits(l, present.then_some(now.ms), power);
        }
        s.title.hidden();
        if present {
            if !self.sung {
                put(l, if now.state == Playing::Yes { &a::M_PLAY } else { &a::M_PAUSE }, 143., 207., LIVE);
            }
            let r = Rect::new(169., 36., 210., 18.);
            let (lines, wait) = if t.large {
                let (r, ink) = (Rect { y: 33., h: 60., ..r }, INK.fade(power));
                (0, build::told(l, t, r, r.w, Align::Left, [ink, NOTE, NOTE], &now, s.title.since).1)
            } else if t.width(Font::Body, now.title) <= 103 {
                // Light spilling from the sides of the two-point dots.
                for dx in [-1., 1.] {
                    t.twice(l, Font::Body, 169. + dx, 35., INK.fade(power * 0.16), now.title);
                }
                t.twice(l, Font::Body, 169., 35., INK.fade(power), now.title);
                (1, kit::STILL)
            } else {
                build::set_title(l, t, Font::Title, r, 16., Align::Left, INK.fade(power), now.title, s.title.since)
            };
            if m.plays() {
                s.title.drawn(wait);
            }
            let dy = if lines == 1 { 29. } else { 37. };
            let artist = Rect { y: r.y + dy, h: 14., ..r };
            let f = if lines == 1 { Font::Body } else { Font::Small };
            if lines > 0 {
                t.draw_in(l, f, artist, Align::Left, NOTE, now.artist);
                t.draw_in(
                    l,
                    f,
                    artist.moved(0., if lines == 1 { 15. } else { 12. }),
                    Align::Left,
                    NOTE,
                    now.album_name,
                );
            }
            if self.sung {
                glass(l, self.sung);
                return;
            }
            for i in 0..36 {
                bar(
                    l,
                    Rect::new(168. + i as f32 * 6., 184., 5., 3.),
                    if (i as f32 + 0.5) <= progress * 36. { INK.fade(power) } else { OFF },
                );
            }
            let (shuffle, repeat, eq) = self.controls;
            let mut one = words::Short::default();
            let names = [
                (now.format, true),
                (w.shuffle, shuffle),
                (repeat.short(w, &mut one), repeat != build::Repeat::Off),
                (w.eq, eq != 0),
            ];
            // The glass has fixed windows. Leave room for the 1 even when it is out.
            let mut widths = [now.format, w.shuffle, w.repeat, w.eq].map(|text| t.width(Font::Small, text) as f32 + 8.);
            widths[2] += t.width(Font::Small, " 1") as f32;
            let mut x = 166.;
            let two_rows = widths.iter().sum::<f32>() > 216.;
            let extra = (216. - widths.iter().sum::<f32>()).max(0.) / 4.;
            for (i, ((name, on), width)) in names.into_iter().zip(widths).enumerate() {
                let width = if two_rows { 108. } else { libm::floorf(width + extra) };
                if two_rows && i == 2 {
                    x = 166.;
                }
                let c = if on { INK.fade(power) } else { Rgba::hex(0x577D77) };
                let r = if two_rows {
                    Rect::new(x, 190. + 15. * (i / 2) as f32, width - 2., 14.)
                } else {
                    Rect::new(x, 198., width - 2., 18.)
                };
                if name.is_empty() {
                    x += width;
                    continue;
                }
                for y in [r.y, r.y + r.h - 1.] {
                    bar(l, Rect::new(r.x + 2., y, r.w - 4., 1.), c);
                }
                for x in [r.x, r.x + r.w - 1.] {
                    bar(l, Rect::new(x, r.y + 1., 1., r.h - 2.), c);
                }
                let lit = on && matches!(i, 1 | 2);
                if lit {
                    bar(l, r.inset(1.), c);
                }
                t.label(l, Font::Small, r, Align::Middle, if lit { NIGHT } else { c }, name);
                x += width;
            }
        } else {
            t.label(l, Font::Title, Rect::new(166., 39., 214., 47.), Align::Middle, INK, w.not_playing);
        }
        glass(l, self.sung);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, model::Setting};
    #[test]
    fn no_double_dwell_at_either_end() {
        for n in 0..600 {
            assert_eq!(position(n).abs_diff(position(n + 1)), 1);
            assert_eq!(position(n), position(n + 10));
        }
        assert_eq!(lane(0.6, 0), 0);
        assert_eq!(lane(0.6, 1), 1);
        assert_eq!(lane(0.3, 2), 2);
        assert_eq!(lane(0.3, 1), 1);
    }
    #[test]
    fn contacts_are_locked_to_music_time() {
        let mut d = Demo::new();
        d.state = Playing::Yes;
        d.settings[Setting::Motion as usize] = 1;
        let mut a = Above::default();
        let step =
            |a: &mut Above, d: &Demo| a.step(&Moment { model: d, dt: 0.016, time: 0., tilt: (0., 0.), depth: 0. });
        for ms in [0, 16, 199, 200, 392, 415, 1823, 2431, 87121] {
            d.ms = ms;
            step(&mut a, &d);
            assert_eq!(a.phase, ms / STEP);
        }
        let held = (a.phase, a.lane, a.cells, a.peaks);
        d.state = Playing::Paused;
        for _ in 0..60 {
            step(&mut a, &d);
        }
        assert!(!step(&mut a, &d));
        assert_eq!(held, (a.phase, a.lane, a.cells, a.peaks));
    }
}

#[cfg(test)]
#[test]
fn slider_redraws_the_collar_once_even_while_paused() {
    use crate::{demo::Demo, model::Setting, Input, View};
    let fonts = ["small", "body", "bold", "title", "pen"]
        .iter()
        .map(|n| std::fs::read(std::format!("{}/../../assets/fonts/{n}.ftf", env!("CARGO_MANIFEST_DIR"))).unwrap())
        .collect();
    let mut view = View::with(fonts, |_| Box::<Tube>::default()).unwrap();
    let mut d = Demo::new();
    d.settings[Setting::Opening as usize] = 0;
    d.settings[Setting::Dim as usize] = 0;
    d.state = Playing::Paused;
    let mut tick = 0;
    let mut draw = |d: &Demo| {
        tick += 16;
        view.frame(d, &Input { dt: 16, now: tick, ..Input::default() }, &mut alloc::vec::Vec::new()).bottom
    };
    for _ in 0..60 {
        draw(&d);
    }
    assert!(!draw(&d));
    for loud in [0, 31, 63] {
        d.status.loud = loud;
        assert!(draw(&d));
        assert!(!draw(&d));
    }
}
