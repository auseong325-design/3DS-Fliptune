// SPDX-License-Identifier: MIT
//! Ion Wave
//!
//! A portable scope in hammered blue enamel, lit from high on the left.
//! The round tube comes first. One real trace persists briefly on the phosphor.
//! Three ellipses expand with the motor and brighten with the input.
//! A calibrated knob tracks the song. A snapshot is taped beside the tube.
//! Lettering goes on an embossed strip and on glass between cursors.
//! The near panel carries three sprung keys across the printed reference signal.
//! Lists measure between two cursors. In the queue a patch cord runs down the jacks.
//! Search puts readings beside a graticule. The analyzer has two separate tubes.
//! Steel file drawers have folded rims and label holders.
//! A steel spring rings inside each switch, damped by its rubber seat.
use crate::{
    art::{self, ion as a, ion_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Ion>::default() as _)
}

const INK: Rgba = Rgba::hex(0xEDFAFF);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xACCADC);
const FAINT: Rgba = Rgba::hex(0x849CAD);
const RULE: Rgba = Rgba::hex(0x24435B);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x45DCFF);
/// Letters on cyan keys
const PALE: Rgba = Rgba::hex(0x021423);

/// How far the pictures of `art/ion/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 17.0, name: [31.0, 33.0], end: 10.0, gap: 5.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0x5D8393),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Ion {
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

// Keep the same touch target in long translations. Use two lines before
// tightening a particularly wide word on the narrow metal key.
fn caption(p: &mut Pen, f: Font, r: Rect, a: Align, c: Rgba, text: &str) {
    if r.w <= 1. || text.is_empty() {
        return;
    }
    let f = fit(p.letters, &[f, Font::Body, Font::Small], r.w, text);
    let wide = p.letters.width(f, text) as f32;
    if wide <= r.w {
        return label(p, f, r, a, c, text);
    }
    if r.h >= 23. && wide > r.w * 1.12 {
        let width = r.w.max(wide * 0.54);
        let lines = build::even(p.letters, f, text, width, 2);
        if let [first, last] = lines.as_slice() {
            if last.end == text.len() {
                let h = libm::floorf(r.h * 0.5);
                caption(p, f, Rect { h, ..r }, a, c, &text[first.clone()]);
                caption(p, f, Rect { y: r.y + h, h, ..r }, a, c, &text[last.clone()]);
                return;
            }
        }
    }
    let k = r.w / wide;
    if k >= 0.66 {
        let top = p.letters.centre(f, r).y;
        p.letters.draw_on(p.list, f, c, text, &|x, y| (r.x + k * x, top + y, 0.));
    } else {
        label(p, f, r, a, c, text);
    }
}

fn cursors(l: &mut List, r: Rect, t: f32) {
    lay(l, &a::PICK, RIM, r, Rgba::WHITE.fade(t));
    for (x, dir) in [(r.x + 2., 1.), (r.x + r.w - 3., -1.)] {
        for i in 0..5 {
            let k = i as f32;
            bar(l, Rect::new(x + dir * k, r.y + r.h * 0.5 - 5. + k, 1., 10. - 2. * k), LIVE.fade(t));
        }
    }
}

impl Ion {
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

impl Theme for Ion {
    fn name(&self) -> [&'static str; 2] {
        ["이온 웨이브", "Ion Wave"]
    }
    fn group(&self) -> u16 {
        art::ION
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
            Page::Search | Page::Drawer | Page::Lyrics => &a::G_KEYS,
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
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now && !feel[i].down { PALE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 2.0, 3.0, 60.0, 22.0), c, names[i]);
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
        for i in 0..=46 {
            let h = if i % 5 == 0 { 4. } else { 2. };
            bar(p.list, Rect::new(line.x + i as f32 * 6., 68., 1., h), NOTE);
        }
        if t.full.w > 0. {
            bar(p.list, Rect { y: 61., h: 3., ..t.full }, LIVE);
        }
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
                y - 2. + 2. * f.down as u32 as f32,
                if f.off {
                    FAINT
                } else if i == 1 {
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
        .inset(1.5);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                caption(p, f, r, Align::Middle, if open { PALE } else { ink(Feel { on: false, ..feel }) }, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w {
                    let line = Rect { h: 11., y: r.y + 1., ..r };
                    caption(p, Font::Small, line, Align::Middle, INK, text);
                    caption(p, Font::Small, line.moved(0., 11.), Align::Middle, c, v);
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
        caption(p, Font::Bold, r, Align::Left, INK, text);
        if let Some(r) = small {
            label(p, Font::Body, r, Align::Left, NOTE, note);
        }
        if let Some([all, mix]) = buttons {
            self.small(p, PLACES.all, p.words.all, None, all);
            self.small(p, PLACES.mix, p.words.mix, None, mix);
        }
    }
    fn button(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if at.y < 52. || at.x < 190. || !matches!(p.page, Page::Queue | Page::Shelf) {
            return self.small(p, at, text, None, feel);
        }
        let r = Rect { x: at.x.max(PLACES.rows[0].x), ..at };
        let right = PLACES.rows[0].x + PLACES.rows[0].w;
        let r = Rect { w: r.w.min(right - r.x), ..r };
        if r.w < 4. {
            return;
        }
        if let Some(clip) = p.clip {
            if clip.x > r.x + 1. {
                return;
            }
        }
        let from = p.list.cmds.len();
        let c = if feel.down { INK } else { LIVE };
        bar(p.list, r, PALE);
        let font = fit(p.letters, &[Font::Body, Font::Small], r.w - 2., text);
        caption(p, font, r, Align::Middle, c, text);
        join(p.list, from);
    }
    fn row(&mut self, p: &mut Pen, at: Rect, row: &Row, feel: Feel, push: Option<Push>) {
        // The moving row clips the action beneath it. Re-letter only the exposed
        // length, and restore the moving edge before painting the row itself.
        let rows = PLACES.rows[p.large as usize];
        let gap = rows.x - at.x;
        // far enough out on a shelf the player asks, and that button is not to be covered
        if gap > 0. && (p.page == Page::Queue || p.page == Page::Shelf && gap < crate::screens::OUT) {
            let r = Rect::new(at.x + at.w, at.y, gap.min(at.w), at.h - 1.);
            p.list.clip(Some(rows));
            bar(p.list, r, PALE);
            let action = if p.page == Page::Queue { p.words.remove } else { p.words.throw };
            // on two lines only where the words part
            if r.w >= p.letters.width(Font::Small, action) as f32 * if action.contains(' ') { 0.75 } else { 1. } + 2. {
                caption(p, Font::Body, r.inset(1.), Align::Middle, LIVE, action);
            } else if r.w > 12. {
                put(p.list, &a::BACK, r.middle().0, r.middle().1, LIVE);
            }
            p.list.clip(p.clip);
        }
        let from = p.list.cmds.len();
        // carried in the queue: it lies over the others
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let r = Rect { h: at.h - 1.0, ..at };
        let queue = p.page == Page::Queue;
        let picked = feel.chosen || carried || feel.down;
        if picked {
            cursors(p.list, r, if feel.down { 0.94 } else { 0.72 + 0.28 * ease(feel.t) });
        } else {
            let y = r.y + r.h;
            bar(p.list, Rect::new(r.x + 4., y, r.w - 8., 1.), RULE);
            for i in 0..12 {
                bar(p.list, Rect::new(r.x + 7. + 22. * i as f32, y - 2., 1., 3.), RULE);
            }
        }
        let mut shape = SHAPE;
        if !p.large && queue && row.pushed && !row.playing && !row.past {
            // the tag stands right of the wire
            shape.sign = 28. + p.letters.width(Font::Body, p.words.next) as f32 * 0.5;
        }
        let x = build::row(p, at, row, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if faint && !picked {
            (FAINT, FAINT)
        } else if picked {
            (INK, INK)
        } else {
            (INK, NOTE)
        };
        if queue {
            let (u, v) = (at.x + SHAPE.sign, x.sign.1);
            let wire = if row.past { RULE } else { LIVE };
            // With large type, put the tag in the connector's place.
            let tag = x.next.filter(|_| p.large);
            let top = tag.map_or(v - 7., |r| r.y);
            let bottom = tag.map_or(v + 7., |r| r.y + r.h);
            bar(p.list, Rect::new(u - 1., at.y, 2., top - at.y), wire);
            bar(p.list, Rect::new(u - 1., bottom, 2., at.y + at.h - bottom), wire);
            if x.front == Front::Next && tag.is_none() {
                bar(p.list, Rect::new(u - 3., v - 7., 6., 14.), wire);
                bar(p.list, Rect::new(u - 1., v - 5., 2., 10.), PALE);
            } else if x.front != Front::Next {
                bar(p.list, Rect::new(u - 7., v - 7., 14., 14.), PALE);
                bar(p.list, Rect::new(u + 7., v, 5., 1.), wire);
            }
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, note);
        }
        self.sign(p, x.front, x.sign, note);
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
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
        bar(p.list, r, if feel.down { PALE } else { RULE });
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
    fn bare(&mut self, p: &mut Pen, at: Rect, text: &str, note: &str) {
        let (x, y) = at.middle();
        if at.h >= 106. {
            put(p.list, &a::EMPTY, x, y - 17., Rgba::WHITE);
        }
        let line = Rect { y: y + if at.h >= 106. { 22. } else { -15. }, h: 16., ..at };
        caption(p, Font::Body, line, Align::Middle, INK, text);
        caption(p, Font::Small, line.moved(0., 16.), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if p.page == Page::Drawer {
            lay(p.list, &a::SLOT, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            cursors(p.list, at::MINI.inset(2.0), 1.);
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
        let c = if kind == KeyKind::Go && !feel.down && !feel.off { PALE } else { ink(feel) };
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
        build::behind(p.list, &a::BOARD, 0.0);
        let all = Rect::new(19.0, 30.0, 362.0, 180.0);

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 200., 83., Rgba::WHITE);
                label(p, Font::Title, Rect::new(30.0, 134.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 161.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                let pic = Rect::new(32., 56., 128., 128.);
                lay(p.list, &a::KEY, RIM, pic.inset(-4.), Rgba::WHITE);
                let (_, step, lines) = build::only_lines(p.letters, 182., 80., row.name);
                cursors(p.list, Rect::new(169., 59., 202., step * lines.len() as f32 + 10.), 1.);
                bar(p.list, Rect::new(164., 73., 6., 2.), LIVE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                build::alone(p, Rect::new(180., 64., 182., 130.), 0., 20., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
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
        let f = p.font();
        caption(p, f, Rect::new(at.x + 24.0, at.y, at.w - 30.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len().saturating_sub(2);
        if feel.on || feel.down {
            let r = picture.inset(-2.);
            let c = if feel.on { LIVE } else { INK };
            for side in [
                Rect { h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
            ] {
                bar(p.list, side, c);
            }
        }
        let f = fit(p.letters, &[Font::Body, Font::Small], at.w - 2., text);
        label(p, f, at, Align::Middle, if feel.on { LIVE } else { INK }, text);
        join(p.list, from);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, RULE);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        caption(p, f, Rect { x: r.x - 3., w: r.w + 6., ..r }, Align::Left, INK, text);
        for v in all {
            // the present value lies in a dark slot, the others are keys
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            caption(p, f, r, Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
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
        caption(p, f, Rect::new(r.x + 7., r.y, r.w - 14., r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        p.list.sprite(&a::RAIL, 0., 0., Rgba::WHITE, 0.);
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
        let r = Rect::new(10.0, 153.0, 380.0, 78.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(5.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            return build::verse(p, &row, [NOTE, LIVE], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(55.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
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
            put(p.list, &a::FADER, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { FAINT });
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
        _at: Rect,
        left: &[u8],
        right: &[u8],
        bands: &[u8; 24],
        peaks: &[u8; 24],
        levels: [u8; 2],
    ) {
        build::behind(p.list, &a::ANALYZER, 0.);
        for (i, data) in [left, right].into_iter().enumerate() {
            let x = 99. + 202. * i as f32;
            let r = Rect::new(x - 50., 77., 100., 52.);
            let c = if i == 0 { LIVE } else { Rgba::hex(0xffbe78) };
            trace(p.list, data, r, 4.8, c.mix(INK, 0.28));
            let lit = levels[i] as f32 * 12. / 255.;
            for j in 0..12 {
                let tick = Rect::new(x - 30. + 5. * j as f32, 134., 4., 6.);
                bar(p.list, tick, RULE.mix(c, (lit - j as f32).clamp(0., 1.)));
            }
            bar(p.list, Rect::new(x - 8., 57., 16., 15.), PALE);
            label(p, Font::Bold, Rect::new(x - 12., 57., 24., 15.), Align::Middle, c, ["L", "R"][i]);
        }
        // A swept spectrum, with peak-hold marks on the same frequency divisions.
        for i in 0..23 {
            let x = 27. + 15. * i as f32;
            let y = 229. - bands[i] as f32 * 0.155;
            let right = 229. - bands[i + 1] as f32 * 0.155;
            p.list.quad(
                ft_draw::Tex::NONE,
                Blend::Alpha,
                [(x, y), (x + 15., right), (x, 231.), (x + 15., 231.)],
                [(0., 0.); 4],
                [LIVE, LIVE, RULE, RULE],
                [0.; 4],
            );
        }
        for (i, v) in peaks.iter().enumerate() {
            let x = 27. + 15. * i as f32;
            let peak = 228. - *v as f32 * 0.155;
            bar(p.list, Rect::new(x - 3., peak, 7., 1.5), INK);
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
impl Ion {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let r = Rect { h: at.h - 2., ..at };
        if chosen {
            cursors(p.list, r, 1.);
        } else {
            bar(p.list, Rect::new(r.x + 4., r.y + r.h, r.w - 8., 1.), RULE);
        }
        let mut x = at.x + 32.0;
        if at.h > 40.0 {
            let side = at.h - 12.;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 11.0, at.y + 6.0, side, side));
            x = at.x + side + 22.0;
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

// A phosphor line has width along the normal even through vertical excursions.
// Extend each stroke half a point past the join, to keep sharp peaks connected.
fn trace(l: &mut List, points: &[u8], r: Rect, width: f32, ink: Rgba) {
    let dx = r.w / points.len().saturating_sub(1).max(1) as f32;
    let uv = ft_draw::texels(&a::BEAM);
    let y = |v: u8| r.y + (256. - v as f32) * r.h / 256.;
    for (i, pair) in points.windows(2).enumerate() {
        let (u, v) = (r.x + i as f32 * dx, y(pair[0]));
        let end = y(pair[1]);
        let dy = end - v;
        let k = width * 0.5 / libm::sqrtf(dx * dx + dy * dy);
        let (a, b) = (-dy * k, dx * k);
        let (x1, y1, x2, y2) = (u - b * 0.16, v + a * 0.16, u + dx + b * 0.16, end - a * 0.16);
        l.quad(
            a::BEAM.tex,
            Blend::Alpha,
            [(x1 - a, y1 - b), (x2 - a, y2 - b), (x1 + a, y1 + b), (x2 + a, y2 + b)],
            uv,
            [ink; 4],
            [0.; 4],
        );
    }
}

#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    last: Option<[u8; 96]>,
    echo: Option<[u8; 96]>,
}

impl Above {
    fn scope(&self, l: &mut List) {
        let s = &self.stage;
        let loud = s.loud[0].max(s.loud[1]);
        for i in 0..3 {
            let a = self.phase + i as f32 / 3.;
            let t = a - libm::floorf(a);
            let radius = 16. + t * 70.;
            let h = radius * 0.76;
            let fade = 4. * t * (1. - t) * (0.47 + 0.53 * loud) * s.motor;
            l.stretch(&a::RING, Rect::new(102. - radius, 130. - h, 2. * radius, 2. * h), LIVE.fade(fade), 0.);
        }
        let r = Rect::new(31., 88., 142., 84.);
        if let Some(prev) = &self.echo {
            trace(l, prev, r, 5., LIVE.fade(0.26 * s.motor));
        }
        if let Some(data) = &self.last {
            trace(l, data, r, 6., Rgba::hex(0x9df8ff));
        } else {
            bar(l, Rect::new(31., 129., 142., 2.), LIVE);
        }
    }

    fn photograph(&self, l: &mut List) {
        // The print and the recess rotate together, including during a cover change.
        let s = &self.stage;
        let angle = -0.066;
        l.turned(&a::PHOTO, 266., 99., angle, 1., Rgba::WHITE, 0.);
        let pic = ft_draw::corners(&a::SLEEVE, 264., 92., angle, 110. / 128.);
        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            let (tex, uv) = face.whole().unwrap_or((a::SLEEVE.tex, ft_draw::texels(&a::SLEEVE)));
            l.card(tex, pic, uv, Rgba::WHITE.fade(c), [0.; 4]);
        }
        l.turned(&a::TAPE, 259., 35., -0.14, 1., Rgba::WHITE, 0.);
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::ION
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let held = self.stage.title.since;
        if !m.plays() {
            self.stage.title.hidden();
        }
        let went = self.stage.step(m);
        if !went.plays && !went.new {
            self.stage.title.since = held;
        }
        if went.new {
            self.last = None;
            self.echo = None;
        }
        if self.stage.motor > 0. {
            self.phase += m.dt * self.stage.motor * 0.53;
            if self.phase >= 1. {
                self.phase -= 1.;
            }
        }
        if went.plays {
            let [left, _] = m.model.wave();
            self.echo = self.last.replace(left);
        }
        went.moves || went.plays
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        build::behind(l, &a::WALL, 0.);
        let now = m.model.now();
        self.stage.title.hidden();
        let playing = now.state != Playing::Nothing;
        let progress = build::over(&now, None);
        l.turned(&a::HAND, 368., 62., (progress - 0.5) * 4.538, 1., Rgba::WHITE, 0.);
        if playing {
            self.scope(l);
            self.photograph(l);
        }
        let plate = Rect::new(189., 155., 202., 49.);
        l.sprite(&a::STRIP, 185., 152., Rgba::WHITE, 0.);
        if !playing {
            return t.label(l, Font::Body, plate.inset(5.), Align::Middle, INK, m.model.words().not_playing);
        }
        let title = Rect::new(200., 161., 180., 18.);
        let s = &mut self.stage;
        if t.large {
            let r = Rect::new(200., 158., 180., 43.);
            let (_, wait) =
                build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &build::one_name(&now), s.title.since);
            if m.plays() {
                s.title.drawn(wait);
            }
        } else {
            let (n, wait) = build::set_title(l, t, Font::Title, title, 18., Align::Left, INK, now.title, s.title.since);
            if m.plays() {
                s.title.drawn(wait);
            }
            if n == 1 {
                let r = title.moved(0., 20.);
                let artist = if now.artist.is_empty() { now.album_name } else { now.artist };
                t.draw_in(l, Font::Body, r, Align::Left, NOTE, artist);
            }
        }
        let at = Rect::new(308., 209., 83., 23.);
        lay(l, &a::SLOT, RIM, at, Rgba::WHITE);
        t.label(l, Font::Title, at, Align::Middle, LIVE, &words::time(now.ms));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, model::Model};

    #[test]
    fn sweep_tracks_elapsed_time_and_keeps_the_last_sample_on_pause() {
        let mut demo = Demo::new();
        let mut scope = Above::default();
        let advance = |screen: &mut Above, demo: &Demo, dt| {
            screen.step(&Moment { model: demo, dt, time: 0., tilt: (0., 0.), depth: 0. })
        };
        for _ in 0..50 {
            advance(&mut scope, &demo, 0.02);
        }
        assert_eq!(scope.last, Some(demo.wave()[0]));
        let phase = scope.phase;
        for dt in [0.01, 0.05, 0.03, 0.01] {
            advance(&mut scope, &demo, dt);
        }
        assert!((scope.phase - phase - 0.053).abs() < 0.00001);
        let held = scope.last;
        let title_position = scope.stage.title.since;
        scope.stage.title.drawn(0.);
        demo.state = Playing::Paused;
        for _ in 0..60 {
            advance(&mut scope, &demo, 0.02);
        }
        let rest = scope.phase;
        assert!(!advance(&mut scope, &demo, 0.1));
        assert_eq!(scope.phase, rest);
        assert_eq!(scope.last, held);
        assert_eq!(scope.stage.title.since, title_position);
    }
}
