// SPDX-License-Identifier: MIT
//! Crystal · a glass photo music box, as sold in the late 2000s.
//! Six millimetres of clear crown glass on a milk-white opal backing.
//! A cobalt cabochon in a turned nickel collet is the first thing you press.
//! A toothed winding wheel drives a pinned brass cylinder under glass.
//! Daylight enters at top left and comes out of the cuts at the foot.
//! A white quaver is cut into the spare slide and into the staff below it.
//! Twenty springs pluck five cut notes. A ruby tracks the song along the comb.
//! The index is engraved in grooves under a sliding reading lens.
//! Queue slips hang by blue pins. Search pulls out slips of unequal length.
//! Letter keys, switches and faders use the same ground and polished edges.
use crate::{
    art::{self, crystal as a, crystal_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Sprite, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Crystal>::default() as _)
}

const INK: Rgba = Rgba::hex(0x192F42);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x254965);
const FAINT: Rgba = Rgba::hex(0x567185);
const RULE: Rgba = Rgba::hex(0xA6CAE2);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x05568F);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xFFFFFF);

/// How far the pictures of `art/crystal/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 32.0], end: 8.0, gap: 8.0, star: 11.0, note_right: true };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: true,
    edge: Rgba::hex(0xC2E6FA),
    shadow: a::SPOT,
    label: a::LOZENGE,
    tag: a::SLIP,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Crystal {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// Draw the part behind a menu last, still in the same solid order. The
/// timer is narrower than the settings sheets and opens on the right.
fn panel(l: &mut List, play: bool) {
    let (g, left) = if play { (&a::G_PLAY, 120) } else { (&a::G_LIST, 20) };
    for (x, y, w, h) in
        [(0, 0, 320, 62), (0, 182, 320, 58), (0, 62, left, 120), (300, 62, 20, 120), (left, 62, 300 - left, 120)]
    {
        let tile = Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
        l.sprite(&tile, x as f32, y as f32, PALE, 0.);
    }
}

/// Only the flat middle of an open plate is opaque. Leave the glass edge
/// and shadow over the original pixels, including while unfolding.
fn hide_panel(l: &mut List, r: Rect) {
    let Some(Cmd::Tris { first: 0, count, tex, blend: Blend::Solid }) = l.cmds.first_mut() else { return };
    if *tex != a::G_PLAY.tex || *count != 30 {
        return;
    }
    let inside = r.inset(6.);
    let covered = |v: &ft_draw::Vtx| inside.has(v.x as f32 / 16., v.y as f32 / 16.);
    if l.verts[24..30].iter().all(covered) {
        *count -= 6;
    }
}

/// The spare slide has the same white note as the base of the box.
fn sleeve(l: &mut List, face: Face, r: Rect) {
    match (face, face.whole()) {
        (_, Some((t, uv))) => build::shrunk(l, t, uv[3].0, r, Rgba::WHITE),
        (Face::Colours([p, q]), _) => l.shade(r, p, q, 0.0),
        (Face::Own(_), _) => l.stretch(&a::SLEEVE, r, PALE, 0.0),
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

impl Crystal {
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

impl Theme for Crystal {
    fn name(&self) -> [&'static str; 2] {
        ["크리스털", "Crystal"]
    }
    fn group(&self) -> u16 {
        art::CRYSTAL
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
        p.list.blend(Blend::Solid);
        if matches!(page, Page::Search | Page::Drawer) {
            p.list.nine(&a::G_KEYS, Rect::new(0., 0., 320., 240.), PALE, 0.);
        } else if matches!(page, Page::Play | Page::Settings) {
            panel(p.list, page == Page::Play);
        } else {
            p.list.sprite(&a::G_LIST, 0., 0., PALE, 0.);
        }
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = match (i == now, feel[i].down) {
                (true, _) => &a::TAB_ON,
                (_, true) => &a::TAB_DOWN,
                _ => &a::TAB,
            };
            p.list.sprite(s, r.x, 0.0, PALE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { PALE } else { NOTE };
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
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 42.0, line.w, 22.0);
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
            bar(p.list, t.full, Rgba::hex(0x187EBF));
            bar(p.list, Rect { h: 2.0, ..t.full }, Rgba::hex(0x83D6FF));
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
            let y = y + f.down as u32 as f32;
            let face = if i == 1 { PALE } else { INK };
            put(p.list, sign, x, y + 1.0, if i == 1 { LIVE } else { PALE });
            put(p.list, sign, x, y, if f.off { RULE } else { face });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = cap(p.list, at, feel).inset(3.0);
        let lamp = match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                let r = if build::latched(at, value, feel) { build::over_lamp(p, r) } else { r };
                label(p, f, r, Align::Middle, ink(Feel { on: false, ..feel }), text);
                true
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                label(p, f, one, Align::Left, INK, text);
                label(p, g, two, Align::Left, if feel.on { LIVE } else { NOTE }, v);
                two.h == r.h
            }
        };
        if lamp && (feel.on || feel.chosen) {
            bar(p.list, Rect::new(at.x + 5., at.y + at.h - 4., at.w - 10., 2.), LIVE);
        }
        join(p.list, from);
    }
    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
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
        let r = Rect { h: at.h - 1.0, ..at };
        if queue {
            bar(p.list, Rect::new(at.x + 10., at.y, 5., at.h), NOTE);
            bar(p.list, Rect::new(at.x + 11., at.y, 2., at.h), RULE);
            let slip = Rect::new(at.x + 18., at.y, at.w - 20., at.h);
            if carried || feel.chosen {
                lay(p.list, &a::OPTIC, [2., 3., 2., 3.], slip, PALE);
            } else {
                p.list.nine(&a::SLIP, slip, PALE, 0.);
            }
        } else {
            let groove = Rect::new(at.x, at.y + at.h - 4., at.w, 6.);
            p.list.nine(&a::CHANNEL, groove, PALE, 0.);
            if feel.chosen || feel.down {
                let colour = if feel.down { RULE } else { PALE.fade(ease(feel.t)) };
                lay(p.list, &a::OPTIC, [2., 3., 2., 4.], r, colour);
            }
        }
        let mut shape = SHAPE;
        let reserved = queue && row.pushed && !row.playing && !row.past;
        if reserved && !p.large {
            // With large type the tag hangs directly on the wire instead of beside the pin.
            shape.sign = 29. + p.letters.width(Font::Body, p.words.next) as f32 * 0.5;
        }
        let x = build::row(p, at, row, push, &shape);
        let pin = (at.x + SHAPE.sign, x.sign.1);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if queue {
            if row.playing {
                let (u, v) = x.sign;
                p.list.stretch(&a::PIN, Rect::new(u - 14., v - 14., 28., 28.), PALE, 0.);
                put(p.list, &a::DOT, u, v, PALE);
            } else if row.pushed {
                if !p.large {
                    put(p.list, &a::PIN, pin.0, pin.1, PALE);
                }
            } else if row.past {
                p.list.stretch(&a::PIN, Rect::new(x.sign.0 - 13., x.sign.1 - 13., 26., 26.), FAINT, 0.);
                put(p.list, &a::TICK, x.sign.0, x.sign.1, PALE);
            } else {
                bar(p.list, Rect::new(x.sign.0 - 2., x.sign.1 - 2., 4., 4.), PALE);
            }
        } else {
            self.sign(p, x.front, x.sign, if row.playing { LIVE } else { note });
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
        lay(p.list, &a::SLOT, RIM, r, if feel.down { RULE } else { PALE });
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
        if matches!(p.page, Page::Drawer | Page::Search) {
            lay(p.list, &a::PLATE, RIM, at::MINI, PALE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, RULE);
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
        // A wrapped verse is one illuminated area, with only one leading mark.
        if feel.down || feel.on {
            bar(p.list, at, if feel.down { RULE } else { Rgba::hex(0xbce5fc) });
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
            _ => &a::KEY,
        };
        lay(
            p.list,
            picture,
            RIM,
            face.moved(0., -(feel.down as u32 as f32)),
            if feel.off { RULE } else { Rgba::WHITE },
        );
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
        let all = Rect::new(20.0, 30.0, 360.0, 180.0);
        // Only real answers hang in the rail, with their count on the foot.
        if !rows.is_empty() {
            let h = if rows.len() > 3 { rows.len() as f32 * 30. } else { all.h };
            lay(p.list, &a::SLOT, RIM, Rect::new(13., 28., 12., h + 2.), PALE);
        }
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 79., PALE);
                p.list.nine(&a::LOZENGE, Rect::new(24., 122., 352., 60.), PALE, 0.);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 129.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 155.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                p.list.nine(&a::LOZENGE, all, PALE, 0.);
                put(p.list, &a::PIN, 20., 120., PALE);
                let pic = Rect::new(32.0, 56.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                build::alone(p, Rect::new(174., 52., 196., 134.), 0.5, 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let found = p.words.answers(p.m.model.found());
        let w = (p.letters.width(Font::Body, &found) as f32 + 40.).min(372.);
        let count = Rect::new(200. - w * 0.5, 212., w, 24.);
        p.list.nine(&a::LOZENGE, count, PALE, 0.);
        label(p, Font::Body, Rect { x: count.x + 10., w: w - 20., ..count }, Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        if t >= 1. {
            let there = p.list.place(r);
            hide_panel(p.list, there);
        }
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        // A theme tile has its own caption. Batch the print and its backing
        // with the previous prints, before the captions start a new order.
        let from = p.list.cmds.len().saturating_sub(if text.is_empty() { 2 } else { 0 });
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::LENS }, RIM, r, PALE);
        }
        if !feel.chosen && !feel.down && !text.is_empty() {
            bar(p.list, Rect::new(at.x + 8., at.y + at.h - 1., at.w - 16., 1.), RULE);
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
        let f = p.font();
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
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
                if c.low { Rgba::hex(0xffc967) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 151.0, 380.0, 85.0);
        p.list.nine(&a::LOZENGE, r, PALE, 0.);
        // the new line comes up from below to the middle
        let up = 5. + libm::roundf(5.0 * (1.0 - ease(t)));
        for x in [16., 384.] {
            put(p.list, &a::PIN, x, 193., PALE);
        }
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
                let w = if j == 0 {
                    24.
                } else if j % 2 == 0 {
                    17.
                } else {
                    12.
                };
                bar(p.list, Rect::new(x - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0), FAINT);
            }
            lay(p.list, &a::SLOT, RIM, Rect::new(x - 2.0, r.y + 6.0, 5.0, 104.0), Rgba::WHITE);
            let held = feel[i].chosen || feel[i].down;
            put(p.list, &a::FADER, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { RULE });
            if held {
                bar(p.list, Rect::new(x - 7., r.y + 114., 14., 2.), LIVE);
            }
            bar(p.list, Rect::new(x - 6., build::slider(*r, gains[i]), 13., 1.), PALE);
        }
        // Print all ten legends in one pass so the sliders share one texture order.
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
        // The two parts meet at a whole pixel, on the fixed face of the box.
        p.list.blend(Blend::Solid);
        p.list.sprite(&a::BOARD, -8., 0., PALE, 0.);
        p.list.sprite(&a::RETURN, 352., 0., PALE, 0.);
        p.list.blend(Blend::Alpha);
        let slots = [46., 79.];
        for (i, y) in slots.into_iter().enumerate() {
            label(p, Font::Body, Rect::new(24., y - 10., 18., 20.), Align::Middle, PALE, ["L", "R"][i]);
        }
        for (i, points) in [left, right].into_iter().enumerate() {
            let y = slots[i] - 2.;
            let ink = [Rgba::hex(0xb5f6ff), Rgba::hex(0xffdb8c)][i];
            let blank = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
            let dx = 320. / points.len().saturating_sub(1).max(1) as f32;
            let height = |value: u8| y + (128. - value as f32) * (9. / 128.);
            for (k, pair) in points.windows(2).enumerate() {
                let x = 48. + dx * k as f32;
                let (a, b) = (height(pair[0]), height(pair[1]));
                let at = [(x, a - 1.), (x + dx, b - 1.), (x, a + 1.), (x + dx, b + 1.)];
                p.list.quad(a::BLANK.tex, Blend::Alpha, at, [blank; 4], [ink; 4], [0.; 4]);
            }
            let distance = 320. * levels[i] as f32 / 255.;
            if distance > 0. {
                bar(p.list, Rect::new(48., y + 11., distance, 2.), ink);
            }
        }
        // Each bar has a separate socket, a brass cap and a floating peak.
        for (i, v) in bands.iter().enumerate() {
            let x = 33. + 14. * i as f32;
            p.list.nine(&a::REED, reed(x, *v), PALE, 0.);
        }
        for (i, v) in peaks.iter().enumerate() {
            if *v != 0 {
                let y = reed(0., *v).y - 4.;
                bar(p.list, Rect::new(34. + 14. * i as f32, y, 10., 2.), Rgba::hex(0xffdd88));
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
impl Crystal {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let title = p.letters.width(Font::Title, row.name) as f32;
        let artist = p.letters.width(Font::Body, row.note) as f32;
        let occupied = if at.h > 40. { title.max(artist) + at.h } else { title + artist };
        let at = Rect { w: (occupied + 124.).clamp(140., at.w), ..at };
        let slip = Rect { h: at.h - 3., ..at };
        if at.h > 40. {
            p.list.nine(&a::LOZENGE, slip, if chosen { Rgba::hex(0x9ee2ff) } else { PALE }, 0.);
        } else if chosen {
            lay(p.list, &a::OPTIC, [2., 3., 2., 3.], slip, PALE);
        } else {
            p.list.nine(&a::SLIP, slip, PALE, 0.);
        }
        put(p.list, &a::PIN, at.x, at.y + at.h / 2., PALE);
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
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, NOTE, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, NOTE, row.note);
        }
    }
}

/// Keep the foot of the reed clamped at the bridge at every level.
fn reed(x: f32, level: u8) -> Rect {
    let h = 14. + level as f32 * (93. / 255.);
    Rect::new(x, 215. - h, 12., h)
}

/// A pin turns around the drum and releases a spring once per turn.
/// Zero is the release. Only half the circumference can be seen.
fn pin(phase: f32, offset: f32) -> f32 {
    let a = phase - offset;
    a - libm::floorf(a + 0.5)
}

fn peg(age: f32, rest: f32) -> Option<(f32, f32)> {
    let arc = age + 0.25 + (rest - 174.) * (1. / 168.);
    if !(0.0..0.5).contains(&arc) {
        return None;
    }
    // The cubic has horizontal tangents at both horizons. Once hidden
    // by the spring the peg cannot reappear over its root.
    let d = arc * 2.;
    let y = 138. + 56. * d * d * (3. - 2. * d);
    let opacity = (arc * 36.).min(1.) * ((rest + 3. - y) * 0.25).clamp(0., 1.);
    Some((y, opacity))
}

fn response(age: f32) -> (f32, f32) {
    let lift = if age < 0. {
        ease((1. + age * 34.).max(0.))
    } else {
        // Fast release, then the first two much smaller excursions.
        (1. - age * 160.).max(0.) - 0.26 * (1. - (age - 0.009).abs() * 190.).max(0.)
            + 0.11 * (1. - (age - 0.017).abs() * 145.).max(0.)
    };
    let light = (1. + age * 140.).min(1. - age * 18.).max(0.);
    (lift, light * light)
}

fn cursor(now: &Now) -> Option<u16> {
    (now.state != Playing::Nothing && now.len_ms != 0)
        .then(|| (220. * now.ms.min(now.len_ms) as f32 / now.len_ms as f32 + 0.5) as u16)
}

/// The two glass faces are coplanar with the lettering. Reflections on
/// the wall behind them can drift without the photograph leaving its seat.
#[derive(Default)]
struct Above {
    stage: Stage,
    phase: f32,
    position: Option<u16>,
}
impl Above {
    fn mechanism(&self, l: &mut List) {
        let drive = ease(self.stage.motor);
        let loud = self.stage.loud[0].max(self.stage.loud[1]);
        let mut notes = [0_f32; 5];
        let angle = core::f32::consts::TAU * self.phase;
        l.turned(&a::RATCHET, 40., 173., -angle, 1., Rgba::BLACK.fade(0.52), 0.);
        l.turned(&a::RATCHET, 39., 170., -angle, 1., PALE, 0.);
        put(l, &a::BOSS, 39., 170., PALE);
        // Unevenly spaced chords on the barrel. The shorter springs meet
        // their pins further down the same circular arc.
        for (i, start) in
            [7, 41, 18, 66, 32, 2, 19, 57, 6, 39, 26, 3, 61, 42, 15, 55, 24, 0, 33, 47].into_iter().enumerate()
        {
            let x = 84. + i as f32 * 12.;
            let rest = 174. + i as f32 * 0.38;
            let mut lift = 0.;
            for at in [0., 0.31 + (i % 3) as f32 * 0.027, 0.69 - (i % 4) as f32 * 0.024] {
                let age = pin(self.phase, start as f32 * 0.01 + at);
                let Some((y, opacity)) = peg(age, rest) else { continue };
                if opacity > 0. {
                    l.sprite(&a::PEG, x - 4., y - 3., PALE.fade(opacity), 0.);
                }
                let (motion, light) = response(age);
                lift += motion;
                notes[i / 4] = notes[i / 4].max(light);
            }
            let tip = rest - lift * drive * 6.;
            l.stretch(&a::TINE, Rect::new(x - 6., tip, 14., 195. - tip), PALE, 0.);
        }
        if let Some(x) = self.position {
            put(l, &a::STUD, 88. + x as f32, 202., PALE);
        }
        // The five cuts collect light from the corresponding groups of tines.
        for (i, v) in notes.into_iter().enumerate() {
            let x = [92., 135., 194., 243., 305.][i];
            let y = [225., 224., 222., 224., 225.][i];
            let cut = [&a::INTAGLIO, &a::PAIR, &a::CROTCHET, &a::INTAGLIO, &a::PAIR][i];
            let hit = v * drive;
            put(l, cut, x + 1., y + 1., Rgba::hex(0x084374));
            put(l, cut, x, y, PALE.fade(0.65 + hit * 0.35));
            if hit > 0. {
                let r = (6. + loud * 4.) * hit;
                let x = if cut == &a::PAIR { x - 5. } else { x };
                l.stretch(&a::LIGHT, Rect::new(x - 3. - r, y + 5. - r, 2. * r, 2. * r), PALE.fade(hit), 0.);
            }
        }
        // Light reflected from the flanks of the wheel onto the cobalt wall.
        let (sin, cos) = libm::sincosf(angle);
        put(l, &a::REFLEX, 194. + 100. * sin, 184., PALE.fade(0.4 + 0.6 * loud));
        for (x, y, v) in [
            (174. + 51. * cos, 15. + 4. * sin, sin),
            (272. + 28. * sin, 8. + 7. * cos, cos),
            (390. + 2. * cos, 68. + 33. * sin, -cos),
        ] {
            put(l, &a::LIGHT, x, y, PALE.fade((0.34 + 0.24 * v) * (0.55 + 0.45 * loud) * drive));
        }
    }
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::CRYSTAL
    }
    fn step(&mut self, m: &Moment) -> bool {
        let change = self.stage.step(m);
        let position = cursor(&m.model.now());
        let moved = core::mem::replace(&mut self.position, position) != position;
        if self.stage.motor == 0. {
            return change.moves || moved;
        }
        self.phase += ease(self.stage.motor) * m.dt * 0.15;
        self.phase -= libm::floorf(self.phase);
        true
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        l.blend(Blend::Solid);
        l.sprite(&a::WALL, -8.0, 0.0, Rgba::WHITE, 0.0);
        l.blend(Blend::Alpha);
        self.mechanism(l);
        let pic = Rect::new(29., 32., 104., 104.);
        let s = &mut self.stage;
        for (face, c) in
            [(s.before.filter(|_| s.fade < 1.0), if s.face.is_none() { 1. - s.fade } else { 1. }), (s.face, s.fade)]
        {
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
                _ => l.stretch(&a::SLEEVE, pic, PALE.fade(c), 0.0),
            }
        }
        let r = Rect::new(164., 34., 196., 18.);
        s.title.hidden();
        if now.state == Playing::Nothing {
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 86., ..r }, Align::Middle, NOTE, w.not_playing);
        }
        if t.large {
            let r = Rect::new(164., 33., 196., 73.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, LIVE, NOTE], &now, s.title.since);
            s.title.drawn(wait);
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 19., Align::Left, INK, now.title, s.title.since);
            s.title.drawn(wait);
            let mut y = r.y + 19. * lines as f32 + if lines == 1 { 6. } else { 1. };
            for (text, c) in [(now.artist, LIVE), (now.album_name, NOTE)] {
                if !text.is_empty() {
                    t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, c, text);
                    y += 16.;
                }
            }
        }
        let time = words::time(now.ms);
        t.draw_in(l, Font::Body, Rect { y: 107., w: 123., ..r }, Align::Left, NOTE, now.format);
        t.draw_in(l, Font::Body, Rect { y: 107., w: 69., x: 291., ..r }, Align::Right, INK, &time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    #[test]
    fn a_pin_releases_once_and_the_note_dies_away() {
        for n in 0..60 {
            let p = n as f32 / 60.;
            assert!((pin(p, p + 1.)).abs() < 0.00001);
            assert!((pin(p, p + 0.1) + 0.1).abs() < 0.00001);
        }
        assert_eq!(response(-0.04), (0., 0.));
        assert_eq!(response(0.), (1., 1.));
        assert!(response(0.009).0 < 0.);
        assert!(response(0.017).0 > 0.);
        assert_eq!(response(0.06), (0., 0.));
    }

    #[test]
    fn every_pin_reaches_its_tip_then_disappears_behind_the_comb() {
        for i in 0..20 {
            let rest = 174. + i as f32 * 0.38;
            let (contact, alpha) = peg(0., rest).unwrap();
            assert!((rest - 8. - contact).abs() < 0.15);
            assert_eq!(alpha, 1.);
            for j in -500..500 {
                if let Some((y, v)) = peg(j as f32 * 0.001, rest) {
                    assert!(v == 0. || y + 7. < 195.);
                }
            }
        }
    }

    #[test]
    fn only_the_covered_centre_of_a_panel_is_skipped() {
        for play in [false, true] {
            let mut l = List::default();
            l.blend(Blend::Solid);
            panel(&mut l, play);
            let g = if play { a::G_PLAY } else { a::G_LIST };
            for v in &l.verts {
                assert_eq!(v.u - v.x, g.x as i16 * 16);
                assert_eq!(v.v - v.y, g.y as i16 * 16);
            }
            let area = |l: &List| {
                let Cmd::Tris { count, .. } = l.cmds[0] else { unreachable!() };
                l.verts[..count as usize]
                    .chunks_exact(6)
                    .map(|p| i32::from(p[5].x - p[0].x) * i32::from(p[5].y - p[0].y) / 256)
                    .sum::<i32>()
            };
            hide_panel(&mut l, Rect::new(10., 28., 300., 150.));
            assert_eq!(area(&l), 320 * 240);
            hide_panel(&mut l, Rect::new(112., 50., 200., 150.));
            assert_eq!(area(&l), 320 * 240 - if play { 180 * 120 } else { 0 });
            hide_panel(&mut l, Rect::new(10., 28., 300., 174.));
            assert_eq!(area(&l), 320 * 240 - if play { 180 * 120 } else { 280 * 120 });
        }
    }

    #[test]
    fn caps_and_peaks_stay_in_their_sockets() {
        for v in 0..=255 {
            let r = reed(33., v);
            assert!(r.y - 4. >= 103. && r.h >= 12.);
            assert_eq!(r.y + r.h, 215.);
        }
    }

    #[test]
    fn an_empty_search_has_neither_count_strip_nor_rail() {
        let d = Demo::new();
        let m = Moment { model: &d, dt: 0., time: 0., tilt: (0., 0.), depth: 0. };
        let (mut l, mut t) = (List::default(), Type::new());
        l.clear(Rgba::BLACK);
        t.begin();
        let mut p = Pen {
            list: &mut l,
            letters: &mut t,
            words: words::words(1),
            m: &m,
            large: false,
            page: Page::Search,
            shelf: crate::model::Shelf::Found,
            index: 0,
            run: 0.,
            twin: ("", 0),
            clip: None,
            wait: kit::STILL,
            end: None,
            naming: false,
            keys: crate::keys::Face::LATIN,
        };
        Crystal::default().answers(&mut p, &[], 0, 0, None);
        // Only the room reaches the edges. The key and the answer sit centrally.
        let rest = &l.verts[6..];
        assert!(!rest.is_empty());
        assert!(rest.iter().all(|v| v.x >= 20 * 16 && v.y < 200 * 16));
    }

    #[test]
    fn jewel_follows_a_seek_even_inside_a_second() {
        let mut now = Now::default();
        assert_eq!(cursor(&now), None);
        now.state = Playing::Paused;
        assert_eq!(cursor(&now), None);
        now.len_ms = 800;
        assert_eq!(cursor(&now), Some(0));
        now.ms = 400;
        assert_eq!(cursor(&now), Some(110));
        now.ms = u32::MAX;
        assert_eq!(cursor(&now), Some(220));
    }

    #[test]
    fn play_coast_and_sleep() {
        let mut d = Demo::new();
        let mut scene = Above::default();
        let step =
            |s: &mut Above, d: &Demo| s.step(&Moment { model: d, dt: 1. / 60., time: 0., tilt: (0., 0.), depth: 0. });
        for _ in 0..60 {
            d.state = Playing::Yes;
            for _ in 0..35 {
                assert!(step(&mut scene, &d));
            }
            d.state = Playing::Paused;
            let moving = scene.phase;
            for _ in 0..60 {
                step(&mut scene, &d);
            }
            assert_ne!(scene.phase, moving);
            let still = scene.phase;
            assert!(!step(&mut scene, &d));
            assert_eq!(scene.phase, still);
        }
    }
}
