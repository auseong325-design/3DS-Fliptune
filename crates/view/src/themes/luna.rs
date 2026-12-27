// SPDX-License-Identifier: MIT
//! Luna XP. A music desktop left open on a summer hillside.
//! Blue file tabs and a pearl task bar frame the three enamel transport keys.
//! The library selects only a file and its name. The queue pins documents to a task bar.
//! Search opens a folder with large previews. Menus unfold like shortcut menus.
//! The cover and song have separate windows. An idle desktop has an open, empty folder.
//! On the hill a paper kite pulls at its line and clouds blow past in two currents.
//! Wind and both sound channels bend grass and daisies. The song brings dusk and moonrise.
//! The index holds manila folders. Words take a window just above the grass.
//! The mixer has green-tipped sliders, two traces and a bank of segmented level lights.
//! Small glass chimes and the catch of a mouse switch sound under the finger.
use crate::{
    art::{self, luna as a, luna_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::{boxed::Box, string::String};
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Type};

const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Luna>::default() as _)
}

const INK: Rgba = Rgba::hex(0x112241);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x354E78);
const PAPER: Rgba = Rgba::hex(0xFFFEF9);
const IVORY: Rgba = Rgba::hex(0xECE9D8);
const BLUE: Rgba = Rgba::hex(0x083B9D);
const GREEN: Rgba = Rgba::hex(0x9DE837);
const FAINT: Rgba = Rgba::hex(0x52617A);
const RULE: Rgba = Rgba::hex(0xB4C8EB);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x1458C6);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// Each nine-patch ends at the outer edge of its control.
const RIM: Rim = [0.0; 4];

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
    room_z: 8.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xF6BF42),
    shadow: a::SPOT,
    label: a::TAG,
    tag: a::TAG,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Luna {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// Put the centre first. A fully unfolded folder can hide it without splitting
/// a texture order, even when the backing is the painted hillside.
fn panes(x: f32, y: f32, bottom: f32) -> [Rect; 5] {
    [
        Rect::new(20.0, 60.0, 280.0, 130.0),
        Rect::new(x, y, 320.0 - 2.0 * x, 60.0 - y),
        Rect::new(x, 190.0, 320.0 - 2.0 * x, bottom - 190.0),
        Rect::new(x, 60.0, 20.0 - x, 130.0),
        Rect::new(300.0, 60.0, 20.0 - x, 130.0),
    ]
}

fn skip_hidden_pane(l: &mut List, sheet: Rect) {
    let Some(Cmd::Tris { tex, blend: Blend::Solid, first, count }) = l.cmds.first_mut() else { return };
    if *first != 0 || *count < 30 || (*tex != a::G_PLAY.tex && *tex != a::BLANK.tex) {
        return;
    }
    let clear = sheet.inset(4.0);
    if l.verts[..6].iter().all(|v| clear.has(v.x as f32 / 16.0, v.y as f32 / 16.0)) {
        *first += 6;
        *count -= 6;
    }
}
/// A small cover for the task bar or a search result.
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(_), _) => l.stretch(&a::SLEEVE, r, PALE, 0.0),
        _ => {}
    }
}
/// Pressing a key sinks the face and the lettering together.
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

impl Luna {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK_DOC,
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_) | Kind::Genre(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => &a::DOT,
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, if c == FAINT { PALE.fade(0.61) } else { PALE });
    }
}

impl Theme for Luna {
    fn name(&self) -> [&'static str; 2] {
        ["루나 XP", "Luna XP"]
    }
    fn group(&self) -> u16 {
        art::LUNA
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
        let l = &mut *p.list;
        l.blend(Blend::Solid);
        if page == Page::Play {
            for r in panes(0.0, 28.0, 240.0) {
                let g = ft_draw::Sprite {
                    x: a::G_PLAY.x + r.x as u16,
                    y: a::G_PLAY.y + r.y as u16,
                    w: r.w as u16,
                    h: r.h as u16,
                    ..a::G_PLAY
                };
                l.sprite(&g, r.x, r.y, PALE, 0.0);
            }
        } else {
            let desk = matches!(page, Page::Search | Page::Drawer);
            let bottom = if desk { 240.0 } else { 202.0 };
            let top = if matches!(page, Page::Shelf | Page::Queue) { 54.0 } else { 28.0 };
            let tint = match page {
                Page::Shelf | Page::Lyrics => PAPER,
                Page::Queue => Rgba::hex(0x83A9E0),
                _ => IVORY,
            };
            for r in panes(6.0, top, bottom) {
                bar(l, r, tint);
            }
            for x in [0.0, 314.0] {
                bar(l, Rect::new(x, 28.0, 6.0, bottom - 28.0), LIVE);
                bar(l, Rect::new(x + 1.0, 28.0, 1.0, bottom - 28.0), RULE);
                bar(l, Rect::new(x + 5.0, 28.0, 1.0, bottom - 28.0), BLUE);
            }
            if top > 28.0 {
                bar(l, Rect::new(6.0, 28.0, 308.0, 26.0), IVORY);
                bar(l, Rect::new(6.0, 28.0, 308.0, 1.0), PALE);
                bar(l, Rect::new(6.0, 53.0, 308.0, 1.0), FAINT);
            }
            if !desk {
                bar(l, Rect::new(0.0, bottom, 320.0, 38.0), LIVE);
                bar(l, Rect::new(0.0, bottom, 320.0, 2.0), Rgba::hex(0x76B6FF));
                bar(l, Rect::new(0.0, 236.0, 320.0, 4.0), BLUE);
            }
        }
        l.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let from = p.list.cmds.len();
            let (s, c) = match (i == now, feel[i].down) {
                (true, false) => (&a::TAB_ON, PALE),
                (_, true) => (&a::TAB_DOWN, NOTE),
                _ => (&a::TAB, INK),
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            let y = if feel[i].down {
                7.0
            } else if i == now {
                4.0
            } else {
                5.0
            };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, y, 58.0, 22.0), c, names[i]);
            join(p.list, from);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            put(p.list, &a::K_FOLDER, 27.0, 51.0, PALE);
            let r = Rect::new(42.0, 42.0, line.w - 20.0, 18.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        lay(p.list, &a::SLOT, RIM, line.inset(-1.0), Rgba::WHITE);
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.down { RULE } else { PALE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        if t.full.w > 0.0 {
            let full = Rect { y: 60.0, h: 5.0, ..t.full };
            bar(p.list, full, LIVE);
            bar(p.list, Rect { h: 2.0, ..full }, Rgba::hex(0x65ABF7));
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, if grab.is_some() { 63.5 } else { 62.5 }, PALE);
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
            put(p.list, button, x, y, if f.off { RULE } else { PALE });
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            let y = y + if f.down { 2.0 } else { 0.0 };
            put(p.list, sign, x + 1.0, y + 1.0, INK.fade(0.48));
            put(p.list, sign, x, y, if f.off { PALE.fade(0.8) } else { PALE });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let active = feel.on && !feel.down && !feel.off;
        let r = if active {
            lay(p.list, &a::DARK, RIM, at, PALE);
            at
        } else {
            cap(p.list, at, feel)
        }
        .inset(3.0);
        let c = if active { PALE } else { ink(Feel { on: false, ..feel }) };
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                label(p, f, r, Align::Middle, c, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                label(p, f, one, Align::Left, c, text);
                label(p, g, two, Align::Left, if active { PALE } else { NOTE }, v);
            }
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        // in the queue a button stands at `mix`, on other pages without buttons the strip of letters may go up to here
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        let file = if p.page == Page::Queue { &a::PIN } else { &a::K_FOLDER };
        put(p.list, file, 20.0, 41.0, PALE);
        let line = Rect::new(33.0, 32.0, end - 33.0, 19.0);
        let (r, small) = build::head(p.letters, line, text, note, Font::Body);
        name(p, Font::Bold, r, Align::Left, INK, text);
        if let Some(r) = small {
            label(p, Font::Body, r, Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            for (x, c) in [(211.0, FAINT), (212.0, PALE)] {
                bar(p.list, Rect::new(x, 32.0, 1.0, 18.0), c);
            }
            self.small(p, PLACES.all, p.words.all, None, all);
            self.small(p, PLACES.mix, p.words.mix, None, mix);
        }
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        let queue = p.page == Page::Queue;
        let sliding = queue && at.x < 7.0;
        if sliding {
            let clip = p.clip.unwrap_or(PLACES.rows[p.large as usize]);
            let x = clip.x.max(7.0);
            p.list.clip(Some(Rect { x, w: (clip.x + clip.w - x).max(0.0), ..clip }));
        }
        let from = p.list.cmds.len();
        let carried = queue && feel.down && feel.t > 0.0;
        let x = build::row(p, at, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (mut c, mut note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if queue {
            let r = Rect { h: at.h - 1.0, ..at };
            if carried {
                bar(p.list, r.moved(2.0, 2.0), BLUE.fade(0.55));
            }
            let face = if feel.down {
                &a::KEY_DOWN
            } else if feel.chosen || row.playing {
                &a::DARK
            } else if row.pushed {
                &a::TAG
            } else {
                &a::TASK
            };
            lay(p.list, face, RIM, r, PALE);
            if *face == a::DARK {
                c = PALE;
                note = PALE;
            }
            if let Some((x, y)) = x.grip {
                put(p.list, if row.pushed { &a::PIN } else { &a::GRIP }, x, y, PALE);
            }
        } else if feel.chosen || feel.down {
            // Selection ends at the filename. The artist and length columns stay on paper.
            let w = (p.letters.width(x.font, x.text) as f32).min(x.name.w);
            let r = Rect::new(at.x + 1.0, at.y + 2.0, x.name.x - at.x + w + 2.0, at.h - 4.0);
            bar(p.list, r, if feel.down { BLUE } else { LIVE });
            c = PALE;
        }
        self.sign(p, x.front, x.sign, c);
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, c);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, PALE);
        }
        if let Some(r) = x.next {
            bar(p.list, r, BLUE);
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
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
        if sliding {
            p.list.clip(p.clip);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        lay(p.list, &a::TASK, RIM, r, if feel.down { RULE } else { PALE });
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x + 1.0, y - 5.0, r.w - 2.0, 10.0), LIVE);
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
        lay(p.list, if feel.chosen { &a::KEY_DOWN } else { &a::DARK }, RIM, Rect::new(6.0, 204.0, 264.0, 31.0), PALE);
        let c = if feel.chosen { INK } else { PALE };
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, RULE);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, c, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y + feel.down as u32 as f32, PALE);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, m.font, m.title, Align::Left, c, now.title);
        label(p, Font::Body, m.time, Align::Left, c, &m.at);
        bar(p.list, m.line, if feel.chosen { NOTE } else { RULE });
        bar(p.list, m.full, if feel.chosen { LIVE } else { GREEN });
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.on || feel.down {
            bar(p.list, at, if feel.down { BLUE } else { LIVE });
            if p.index == 0 {
                put(p.list, &a::M_PLAY, at.x + 10.0, at.y + at.h / 2.0, PALE);
            }
        }
        let f = if p.large { Font::Title } else { Font::Body };
        let r = Rect::new(at.x + 20.0, at.y, at.w - 28.0, at.h);
        name(p, f, r, Align::Left, if feel.on || feel.down { PALE } else { NOTE }, text);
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
        if matches!(kind, KeyKind::Mode | KeyKind::Back | KeyKind::Go) {
            let marker = if kind == KeyKind::Go && !feel.down { GREEN } else { LIVE };
            bar(p.list, Rect::new(face.x + 4.0, face.y + 3.0, 5.0, 2.0), marker);
        }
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
        let start = if p.naming {
            9.0
        } else {
            put(p.list, &a::LENS, 22.0, 44.0, PALE);
            28.0
        };
        let r = Rect::new(at::TYPED.x + start, at::TYPED.y, at::TYPED.w - start - 12.0, at::TYPED.h);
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
        build::behind(p.list, &a::DESKTOP, 0.0);
        let typed = p.m.model.typed();
        let found = p.words.answers(p.m.model.found());
        let r = match rows.len() {
            0 => Rect::new(71.0, 77.0, 258.0, 119.0),
            1 => Rect::new(14.0, 37.0, 372.0, 190.0),
            2..=3 => Rect::new(27.0, 36.0, 346.0, 187.0),
            n => {
                let h = 52.0 + 24.0 * (n as f32).min(6.0);
                Rect::new(14.0, libm::floorf((264.0 - h) * 0.5), 372.0, h)
            }
        };
        window(p.list, r, true);
        caption(p.list, p.letters, r, &a::LENS, typed);
        let files = Rect::new(r.x + 7.0, r.y + 25.0, r.w - 14.0, r.h - 52.0);
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let text = if reads { p.words.reading } else { p.words.no_answer };
                put(p.list, &a::EMPTY, r.x + 65.0, r.y + 67.0, PALE);
                return label(
                    p,
                    Font::Title,
                    Rect::new(r.x + 126.0, r.y + 48.0, r.w - 137.0, 36.0),
                    Align::Middle,
                    INK,
                    text,
                );
            }
            [(row, hit)] => {
                let pic = Rect::new(files.x + 5.0, files.y + 15.0, 108.0, 108.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                bar(p.list, pic.inset(-2.0), RULE);
                sleeve(p.list, face.into(), pic);
                // A single file has room for the full match, even if it falls
                // on a second line. Keep the underline on the words it names.
                let mut line = Rect::new(files.x + 125.0, files.y + 7.0, files.w - 130.0, 20.0);
                if p.large {
                    build::alone(
                        p,
                        Rect::new(line.x, files.y + 6.0, line.w, 104.0),
                        0.0,
                        16.0,
                        &rows[0],
                        [INK, LIVE, NOTE],
                    );
                    line.y = files.y + 30.0;
                } else {
                    let spans = build::even(p.letters, Font::Title, row.name, line.w, 2);
                    if spans.len() < 2 {
                        line.y += 9.0;
                    }
                    for (i, span) in spans.into_iter().enumerate() {
                        if i > 0 {
                            line.y += 19.0;
                        }
                        let part = ft_text::turn::line(row.name, span.clone());
                        name(p, Font::Title, line, Align::Left, INK, &part);
                        if let Some((a, b)) = build::under(p.letters, Font::Title, line.w, row.name, span, hit) {
                            bar(p.list, Rect::new(line.x + a, line.y + 18.0, (b - a - 1.0).max(1.0), 1.0), LIVE);
                        }
                    }
                    for (i, s) in build::about(p, row).iter().enumerate() {
                        label(p, Font::Body, line.moved(0.0, 23.0 + 15.0 * i as f32), Align::Left, NOTE, s);
                    }
                }
                if let Kind::Song(id) = row.kind {
                    let folder = p.m.model.info(id).folder;
                    if !folder.is_empty() {
                        put(p.list, &a::K_FOLDER, line.x + 7.0, line.y + 92.0, PALE);
                        label(
                            p,
                            Font::Small,
                            Rect { x: line.x + 20.0, y: line.y + 84.0, w: line.w - 20.0, h: 16.0 },
                            Align::Left,
                            NOTE,
                            folder,
                        );
                    }
                }
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(files, rows.len(), 24.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let foot = Rect::new(r.x + 4.0, r.y + r.h - 24.0, r.w - 8.0, 20.0);
        bar(p.list, foot, IVORY);
        bar(p.list, Rect { h: 1.0, ..foot }, FAINT);
        bar(p.list, Rect { y: foot.y + 1.0, h: 1.0, ..foot }, PALE);
        label(p, Font::Body, Rect { x: foot.x + 7.0, w: foot.w - 25.0, ..foot }, Align::Left, INK, &found);
        put(p.list, &a::GRIP, foot.x + foot.w - 10.0, foot.y + 11.0, PALE);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        if t >= 1.0 {
            let there = p.list.place(r);
            skip_hidden_pane(p.list, there);
        }
        let shadow = INK.fade(0.25 * t);
        bar(p.list, Rect::new(r.x + r.w, r.y + 3.0, 3.0, r.h), shadow);
        bar(p.list, Rect::new(r.x + 3.0, r.y + r.h, (r.w - 3.0).max(0.0), 3.0), shadow);
        lay(p.list, &a::PLATE, RIM, r, PALE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        let active = feel.chosen || feel.down;
        if active {
            bar(p.list, r, if feel.down { RULE } else { Rgba::hex(0xCAE1FE) });
            for y in [r.y, r.y + r.h - 1.0] {
                bar(p.list, Rect { y, h: 1.0, ..r }, Rgba::hex(0x76A1E0));
            }
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, BLUE);
        }
        let f = p.font();
        // Leave the item value on paper at the far edge if one follows the name.
        name(
            p,
            f,
            Rect::new(at.x + 26.0, at.y, at.w - 34.0, at.h - 1.0),
            Align::Left,
            if active { INK } else { ink(feel) },
            text,
        );
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        // The thumbnail and its shadow were submitted just before its name.
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.down || feel.chosen {
            let c = if feel.on {
                LIVE
            } else if feel.down {
                BLUE
            } else {
                NOTE
            };
            let r = picture.inset(-3.0);
            for edge in [
                Rect { h: 2.0, ..r },
                Rect { y: r.y + r.h - 2.0, h: 2.0, ..r },
                Rect { w: 2.0, ..r },
                Rect { x: r.x + r.w - 2.0, w: 2.0, ..r },
            ] {
                bar(p.list, edge, c);
            }
        }
        let colour = if feel.on { LIVE } else { INK };
        label(p, Font::Body, at, Align::Middle, colour, text);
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
        let (from, f) = (p.list.cmds.len(), p.font());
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
        lay(p.list, &a::BAR, RIM, Rect::new(-8.0, 0.0, 416.0, 24.0), PALE);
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
                if c.low { Rgba::hex(0xFFC84E) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.lyrics = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 160.0, 380.0, 70.0);
        lay(p.list, &a::PLATE, RIM, r, PALE);
        let band = build::band(p, Rect::new(r.x + 3.0, r.y + 19.0, r.w - 6.0, 32.0), r.w - 24.0, lines[1]);
        lay(p.list, &a::BAR, RIM, band, PALE);
        // the new line comes up from below to the middle
        let up = libm::roundf(2.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, PALE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        let c = PALE.fade(0.65 + 0.35 * t);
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
            bar(p.list, Rect::new(x - 2.0, r.y + 6.0, 5.0, 104.0), BLUE);
            bar(p.list, Rect::new(x - 1.0, r.y + 7.0, 3.0, 102.0), LIVE);
            bar(p.list, Rect::new(x + 2.0, r.y + 7.0, 1.0, 102.0), RULE);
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
        const CELLS: usize = 16;
        const GLASS: Rgba = Rgba::hex(0x00247A);
        const GRID: Rgba = Rgba::hex(0x194693);
        const LIGHT: Rgba = Rgba::hex(0x89E138);
        const CYAN: Rgba = Rgba::hex(0x97E9FF);
        build::behind(p.list, &a::DESKTOP, 0.0);
        window(p.list, at, false);
        caption(p.list, p.letters, at, &a::METER, p.words.uppers[2]);
        let (x, y) = (at.x + 20.0, at.y + 22.0);
        let foot = at.y + at.h - 12.0;
        bar(p.list, Rect::new(at.x + 4.0, y, at.w - 8.0, at.h - 26.0), GLASS);
        for i in 0..=12 {
            bar(p.list, Rect::new(x + 27.0 * i as f32, y + 3.0, 1.0, 56.0), GRID);
        }
        for j in 0..2 {
            let mid = y + 17.0 + 28.0 * j as f32;
            bar(p.list, Rect::new(x, mid, 325.0, 1.0), GRID);
            // Two level ladders beside the traces. Silence leaves the glass dark.
            let level = build::lit(levels[j], 8);
            for i in 0..8 {
                let c = if i < level {
                    if i >= 7 {
                        PALE
                    } else {
                        LIGHT
                    }
                } else {
                    GRID
                };
                bar(p.list, Rect::new(x + 332.0, mid + 9.0 - i as f32 * 3.0, 12.0, 2.0), c);
            }
            let points = [left, right][j];
            let mut prev = None;
            let scale = 324.0 / points.len().saturating_sub(1).max(1) as f32;
            for (i, &v) in points.iter().enumerate() {
                let b = (x + i as f32 * scale, mid + (128.0 - v as f32) * (11.0 / 128.0));
                if let Some(a) = prev {
                    stroke(p.list, a, b, (0.0, 1.5), [CYAN, LIGHT][j]);
                }
                prev = Some(b);
            }
        }
        bar(p.list, Rect::new(x - 11.0, y + 62.0, 358.0, 1.0), GRID);
        for i in 0..24 {
            let (lit, peak) = (build::lit(bands[i], CELLS), build::lit(peaks[i], CELLS));
            let x = x + 1.0 + 14.0 * i as f32;
            for led in 0..CELLS {
                let c = if led + 1 == peak {
                    PALE
                } else if led < lit {
                    LIGHT
                } else {
                    GRID
                };
                bar(p.list, Rect::new(x, foot - 6.0 * (led + 1) as f32, 11.0, 4.0), c);
            }
        }
        for i in 0..=8 {
            for x in [x - 9.0, x + 338.0] {
                bar(p.list, Rect::new(x, foot - i as f32 * 12.0, if i % 2 == 0 { 7.0 } else { 4.0 }, 1.0), RULE);
            }
        }
        for (j, s) in ["L", "R"].into_iter().enumerate() {
            label(p, Font::Bold, Rect::new(at.x + 5.0, y + 7.0 + 28.0 * j as f32, 14.0, 20.0), Align::Middle, PALE, s);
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
impl Luna {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let start = p.list.cmds.len();
        let wide = at.h > 40.0;
        let mut x = at.x + 25.0;
        if wide {
            let side = at.h - 8.0;
            let pic = Rect::new(at.x + 4.0, at.y + 4.0, side, side);
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            bar(p.list, pic.inset(-1.0), RULE);
            sleeve(p.list, face.into(), pic);
            x = at.x + side + 14.0;
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let width = p.letters.width(Font::Body, &right) as f32;
        let end = at.x + at.w - 6.0;
        let spare = end - x - width - 9.0;
        let line = Rect { x, w: spare, h: if wide { 23.0 } else { at.h }, ..at };
        let font = if p.large || wide { Font::Title } else { Font::Body };
        let own = (p.letters.width(font, row.name) as f32).min(line.w);
        let left = if wide { x - 3.0 } else { at.x + 1.0 };
        if chosen {
            bar(p.list, Rect::new(left, at.y + 1.0, x + own + 3.0 - left, line.h - 2.0), LIVE);
        }
        if !wide {
            self.sign(p, Front::Kind(row.kind), (at.x + 12.0, at.y + at.h * 0.5), NOTE);
        }
        let ink = if chosen { PALE } else { INK };
        name(p, font, line, Align::Left, ink, row.name);
        if let Some(mark) = build::hit(p.letters, font, line, row.name, hit) {
            bar(p.list, mark, if chosen { GREEN } else { LIVE });
        }
        label(p, Font::Body, Rect { x: end - width, w: width + 1.0, ..line }, Align::Left, NOTE, &right);
        let folder = if let Kind::Song(id) = row.kind { p.m.model.info(id).folder } else { "" };
        if wide {
            let small = Rect { y: at.y + 23.0, w: at.w - (x - at.x) - 4.0, h: 17.0, ..line };
            label(p, Font::Body, small, Align::Left, NOTE, row.note);
            if at.h >= 58.0 && !folder.is_empty() {
                put(p.list, &a::K_FOLDER, x + 7.0, at.y + 51.0, PALE);
                label(
                    p,
                    Font::Small,
                    Rect { x: x + 19.0, y: at.y + 43.0, w: small.w - 19.0, ..small },
                    Align::Left,
                    NOTE,
                    folder,
                );
            }
        } else if spare - own > 48.0 {
            let second = Rect { x: x + own + 10.0, w: spare - own - 10.0, ..line };
            label(p, Font::Body, second, Align::Left, NOTE, if folder.is_empty() { row.note } else { folder });
        }
        join(p.list, start);
    }
}

/// A desktop window with a hollow opening for the picture. Only the exposed
/// edges cast a shadow, even when one window overlaps another.
fn window(l: &mut List, r: Rect, opaque: bool) {
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    for (dx, c) in [(2.0, 0.28), (4.0, 0.17), (6.0, 0.08)] {
        let colour = Rgba::hex(0x0D1E3D).fade(c);
        bar(l, Rect::new(x + w + dx - 2.0, y + 6.0 + dx, 2.0, h - 6.0), colour);
        bar(l, Rect::new(x + dx, y + h + dx - 2.0, w, 2.0), colour);
    }
    if opaque {
        bar(l, Rect::new(x + 4.0, y + 22.0, w - 8.0, h - 26.0), PAPER);
    }
    for (offset, c) in [(0.0, BLUE), (1.0, LIVE), (2.0, Rgba::hex(0x4085F2)), (3.0, IVORY)] {
        let high = h - 22.0 - offset;
        bar(l, Rect::new(x + offset, y + 22.0, 1.0, high), c);
        bar(l, Rect::new(x + w - offset - 1.0, y + 22.0, 1.0, high), c);
        bar(l, Rect::new(x + offset + 1.0, y + h - offset - 1.0, w - offset * 2.0 - 2.0, 1.0), c);
    }
    lay(l, &a::CAPTION, RIM, Rect { h: 22.0, ..r }, PALE);
}

fn caption(l: &mut List, t: &mut Type, r: Rect, icon: &ft_draw::Sprite, text: &str) {
    put(l, icon, r.x + 13.0, r.y + 11.0, PALE);
    t.label(l, Font::Bold, Rect::new(r.x + 26.0, r.y + 1.0, r.w - 48.0, 20.0), Align::Left, PALE, text);
}

/// The breeze has a common period. All trajectories join at its end, including
/// the two winds aloft. A stopped player keeps its position within this cycle.
const PERIOD: f32 = 48.0;
#[derive(Default)]
struct Above {
    stage: Stage,
    wind: f32,
    lyrics: bool,
    title: String,
    wrapped: Option<(String, String)>,
}

fn vertices(s: &ft_draw::Sprite) -> [(f32, f32); 4] {
    let (x, y, w, h) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
    [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
}

fn bend(l: &mut List, s: &ft_draw::Sprite, x: f32, y: f32, dx: f32, c: Rgba) {
    let (w, h) = s.size();
    let at = [(x + dx, y - h), (x + dx + w, y - h), (x, y), (x + w, y)];
    l.quad(s.tex, Blend::Alpha, at, vertices(s), [c; 4], [0.0; 4]);
}

/// Antialiased line segments with a shared edge. The same strip draws a kite
/// string in the sky and the fine continuous traces of the sound window.
fn stroke(l: &mut List, a: (f32, f32), b: (f32, f32), d: (f32, f32), c: Rgba) {
    let ((x, y), (u, v), (dx, dy)) = (a, b, d);
    for (side, colour) in [(1.0, [c, c, c.fade(0.0), c.fade(0.0)]), (-1.0, [c.fade(0.0), c.fade(0.0), c, c])] {
        let edge = [(x + side * dx, y + side * dy), (u + side * dx, v + side * dy)];
        let at = if side > 0.0 { [a, b, edge[0], edge[1]] } else { [edge[0], edge[1], a, b] };
        l.quad(a::BLANK.tex, Blend::Alpha, at, vertices(&a::BLANK), colour, [0.0; 4]);
    }
}

impl Above {
    fn sky(&self, l: &mut List, at: f32) {
        let sunrise = ease((at * 4.0).clamp(0.0, 1.0));
        let sunset = ease(((at - 0.54) * 3.5).clamp(0.0, 1.0));
        let dusk = ease(((at - 0.77) * 4.35).clamp(0.0, 1.0));
        let pigment =
            |a, b, c, d| Rgba::hex(a).mix(Rgba::hex(b), sunrise).mix(Rgba::hex(c), sunset).mix(Rgba::hex(d), dusk);
        let top = pigment(0x4878CF, 0x0756C6, 0x625597, 0x112361);
        let middle = pigment(0xFFC687, 0x59ABFB, 0xFD9360, 0x454B95);
        let horizon = pigment(0xFFE5A0, 0xD8F6FF, 0xFFCB75, 0xD88786);
        let light = pigment(0xFFE0A7, 0xFFFFFF, 0xFFC996, 0x788AB3);
        let green = pigment(0xFFC38D, 0xFFFFFF, 0xFFBA7B, 0x64739A);
        l.blend(Blend::Solid);
        l.shade(Rect::new(-8.0, 0.0, 416.0, 104.0), top, middle, 0.0);
        l.shade(Rect::new(-8.0, 104.0, 416.0, 84.0), middle, horizon, 0.0);
        l.blend(Blend::Alpha);
        if dusk > 0.0 {
            for (x, y) in [(12.0, 59.0), (155.0, 36.0), (222.0, 64.0), (335.0, 44.0), (387.0, 75.0), (60.0, 95.0)] {
                put(l, &a::TWINKLE, x, y, PALE.fade(dusk));
            }
        }
        if at < 0.83 {
            let t = (at - 0.38) * 2.4;
            l.sprite(&a::SUN, 132.0 + 102.0 * at, 15.0 + 105.0 * t * t, PALE.fade(1.0 - sunset * 0.45), 0.0);
        }
        if at > 0.60 {
            let rise = ease(((at - 0.60) * 2.5).clamp(0.0, 1.0));
            l.sprite(&a::FULL_MOON, 362.0 - 25.0 * rise, 160.0 - 124.0 * rise, PALE, 0.0);
        }
        // The endpoint of each trip is past the left or right edge.
        for (s, offset, speed, y) in [
            (&a::BANK, 0.16, 1.0, 77.0),
            (&a::WISP, 0.54, 1.0, 65.0),
            (&a::CUMULUS, 0.75, 2.0, 41.0),
            (&a::BANK, 0.35, 2.0, 25.0),
            (&a::WISP, 0.93, 3.0, 106.0),
        ] {
            let f = offset + self.wind * (speed / PERIOD);
            let x = (f - libm::floorf(f)) * 580.0 - 166.0;
            if x < 408.0 && x + s.w as f32 > -8.0 {
                l.sprite(s, x, y, light.fade(1.0 - dusk * 0.62), 0.0);
            }
        }
        let phase = self.wind * (core::f32::consts::TAU / PERIOD);
        self.kite(l, phase, light);
        l.sprite(&a::HILL, -8.0, 120.0, green, 0.0);
        if !self.lyrics {
            let swaying = 3.5 * libm::sinf(phase * 10.0);
            let [left, right] = self.stage.loud;
            for (s, x, y, k) in [
                (&a::GRASS, -16.0, 240.0, swaying + left * 4.0),
                (&a::DAISIES, 48.0, 242.0, 2.0 + swaying + left * 9.0),
                (&a::GRASS, 138.0, 243.0, 1.0 - swaying * 0.6 + left * 6.0),
                (&a::BUTTERCUPS, 192.0, 240.0, swaying + right * 8.0),
                (&a::GRASS, 251.0, 240.0, swaying * 0.7 + right * 5.0),
                (&a::DAISIES, 319.0, 242.0, swaying + right * 11.0),
            ] {
                bend(l, s, x, y, k, green);
            }
        }
    }

    fn kite(&self, l: &mut List, phase: f32, light: Rgba) {
        let wind = libm::sinf(phase * 9.0);
        let wave = libm::cosf(phase * 15.0);
        let x = 254.0 + 41.0 * libm::sinf(phase * 5.0) + wind * 5.0;
        let y = 30.0 + 2.8 * wind + 2.4 * wave;
        let dx = wind * 7.0;
        let knot = (x + 25.0 + dx * 0.66, y + 19.0);
        let mut last = knot;
        for i in 1..=12 {
            let k = i as f32 / 12.0;
            let next = (knot.0 + (385.0 - knot.0) * k - 32.0 * k * (1.0 - k), knot.1 + (211.0 - knot.1) * k);
            stroke(l, last, next, (1.0, 0.0), INK.fade(0.56));
            last = next;
        }
        // A travelling bend leaves the tail a little behind the paper.
        let tail = (x + 20.0, y + 53.0);
        let mut bows = [(0.0, 0.0); 3];
        last = tail;
        for i in 1..=18 {
            let k = i as f32 / 18.0;
            let p = k * 6.0;
            let next = (
                tail.0 - 96.0 * k,
                tail.1 - k * (12.0 + 13.0 * wind)
                    + (k * (1.0 - k) * 4.0) * (wave * (p - 3.0) + wind * (p - 1.5) * (p - 4.5)) * 2.2,
            );
            stroke(l, last, next, (0.0, 1.65), Rgba::hex(0xB84123));
            if matches!(i, 4 | 10 | 16) {
                bows[(i - 4) / 6] = next;
            }
            last = next;
        }
        for ((x, y), colour) in bows.into_iter().zip([0xFFCE31, 0xFA5830, 0xFFF5BD]) {
            bend(l, &a::BOW, x - 7.5, y + 4.5, wind * 3.0, Rgba::hex(colour));
        }
        bend(l, &a::KITE, x, y + 56.0, dx, light);
    }

    fn song(&mut self, m: &Moment, l: &mut List, t: &mut Type, now: &Now) {
        let w = m.model.words();
        let s = &mut self.stage;
        if now.state == Playing::Nothing {
            s.title.hidden();
            let r = Rect::new(65.0, 95.0, 270.0, 111.0);
            window(l, r, true);
            caption(l, t, r, &a::K_FOLDER, w.music);
            put(l, &a::EMPTY, 128.0, 158.0, PALE);
            t.label(l, Font::Body, Rect::new(188.0, 139.0, 135.0, 40.0), Align::Middle, INK, w.not_playing);
            return;
        }
        let frame = Rect::new(16.0, 38.0, 142.0, 160.0);
        let pic = Rect::new(20.0, 60.0, 134.0, 134.0);
        window(l, frame, false);
        caption(l, t, frame, &a::K_ALBUM, if now.album_name.is_empty() { w.album } else { now.album_name });
        for (face, opacity) in [(s.before.filter(|_| s.fade < 1.0), 1.0), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    let corners = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(tex, Blend::Alpha, corners, uv, [PALE.fade(opacity); 4], [0.0; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(opacity), q.fade(opacity), 0.0),
                _ => l.stretch(&a::SLEEVE, pic, PALE.fade(opacity), 0.0),
            }
        }
        let r = Rect::new(155.0, 92.0, 231.0, if self.lyrics { 72.0 } else { 113.0 });
        window(l, r, true);
        caption(l, t, r, if now.state == Playing::Yes { &a::PLAYS } else { &a::DOT }, w.info);
        let mut title = Rect::new(r.x + 13.0, r.y + 26.0, r.w - 26.0, 18.0);
        // The worker can replace a filename with tags without changing the song
        // number. Reflow only when the text changes, never on each gust.
        if !t.large && self.title != now.title {
            self.title.clear();
            self.title.push_str(now.title);
            self.wrapped = match build::title(t, Font::Title, title.w, now.title) {
                build::Title::One(_) => None,
                build::Title::Two(a, b) => Some((a.into(), b.into_owned())),
            };
        }
        let (lines, wait) = if t.large {
            let r = Rect { y: 116.0, h: if self.lyrics { 42.0 } else { 56.0 }, ..title };
            let now = Now { album_name: "", ..*now };
            (2, build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since).1)
        } else if let Some((a, b)) = &self.wrapped {
            t.draw_in(l, Font::Title, title, Align::Left, INK, a);
            t.draw_in(l, Font::Title, title.moved(0.0, 18.0), Align::Left, INK, b);
            (2, kit::STILL)
        } else {
            if !self.lyrics {
                title.y += if now.artist.is_empty() { 14.0 } else { 7.0 };
            }
            (1, kit::text(l, t, Font::Title, title, Align::Left, INK, now.title, s.title.since.max(0.001)))
        };
        s.title.drawn(wait);
        if !t.large && !now.artist.is_empty() && (!self.lyrics || lines == 1) {
            let y = title.y + 18.0 * lines as f32 + 1.0;
            t.draw_in(l, Font::Body, Rect { y, ..title }, Align::Left, NOTE, now.artist);
        }
        if !self.lyrics {
            // The blue travelling light runs through seventeen little glazed panes.
            let phase = build::to_and_fro(self.wind, 17, 12.0);
            for i in 0..17 {
                let dist = (i as f32 - phase).abs();
                let c = RULE.mix(LIVE, 1.0 - dist / 3.5);
                let at = Rect::new(title.x + 12.0 * i as f32, 175.0, 10.0, 5.0);
                bar(l, at, c);
                bar(l, Rect { h: 1.0, ..at }, c.mix(PALE, 0.45));
            }
            let time = words::time(now.ms);
            let foot = Rect { y: 182.0, h: 16.0, ..title };
            let len = (t.width(Font::Body, &time) as f32 + 12.0).min(foot.w);
            t.label(l, Font::Body, foot, Align::Right, INK, &time);
            t.label(l, Font::Body, Rect { w: foot.w - len, ..foot }, Align::Left, NOTE, now.format);
        }
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::LUNA
    }

    fn step(&mut self, m: &Moment) -> bool {
        let step = self.stage.step(m);
        if self.stage.motor > 0.0 {
            self.wind += ease(self.stage.motor) * m.dt;
            if self.wind >= PERIOD {
                self.wind -= PERIOD;
            }
            true
        } else {
            step.moves
        }
    }

    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }

    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let at =
            if now.state == Playing::Nothing || now.len_ms == 0 || m.still() { 0.36 } else { build::over(&now, None) };
        self.sky(l, at);
        self.song(m, l, t, &now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Setting};

    fn step(scene: &mut Above, song: &Demo, dt: f32) -> bool {
        scene.step(&Moment { model: song, dt, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 })
    }

    #[test]
    fn a_gust_has_the_same_length_at_different_refresh_rates() {
        let mut m = Demo::new();
        m.settings[Setting::Motion as usize] = 1;
        m.state = Playing::Yes;
        let mut slow = Above::default();
        let mut fast = Above::default();
        // Compare at cruising speed, past the motor's start-up and across a wrap.
        for scene in [&mut slow, &mut fast] {
            scene.stage.motor = 1.0;
            scene.wind = PERIOD - 0.5;
        }
        for _ in 0..60 {
            assert!(step(&mut slow, &m, 1.0 / 30.0));
        }
        for _ in 0..120 {
            assert!(step(&mut fast, &m, 1.0 / 60.0));
        }
        assert!((slow.wind - fast.wind).abs() < 0.001);
        assert!((slow.wind - 1.5).abs() < 0.001);
    }

    #[test]
    fn wind_and_both_channels_stop_between_touches() {
        let mut m = Demo::new();
        let mut scene = Above::default();
        for _ in 0..60 {
            m.settings[Setting::Motion as usize] = 1;
            m.state = Playing::Yes;
            for _ in 0..38 {
                step(&mut scene, &m, 0.016);
            }
            assert!(scene.stage.loud.iter().all(|&v| v > 0.0));
            m.state = Playing::Paused;
            for _ in 0..45 {
                step(&mut scene, &m, 0.016);
            }
            let still = scene.wind;
            assert_eq!(scene.stage.loud, [0.0; 2]);
            for _ in 0..12 {
                assert!(!step(&mut scene, &m, 0.016));
            }
            assert_eq!(scene.wind, still);
            m.settings[Setting::Motion as usize] = 0;
            m.state = Playing::Yes;
            for _ in 0..38 {
                step(&mut scene, &m, 0.016);
            }
            assert_eq!(scene.wind, still);
            assert_eq!(scene.stage.loud, [0.0; 2]);
        }
    }
}
