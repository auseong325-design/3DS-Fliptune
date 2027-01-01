// SPDX-License-Identifier: MIT
// Shared typesetting and controls for the keepsakes and desktop editions. The plates,
// moving subjects and type placement live in their respective modules.
use crate::{
    art,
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

pub fn make() -> Option<Box<dyn Theme>> {
    Some(Box::<Keepsake>::default())
}

const PALE: Rgba = Rgba::hex(0xfff9e8);
// Tab lettering is chosen for a textured button. Flat badges and the
// alphabet strip have their own background, sometimes the opposite tone.
const fn on_solid(bg: Rgba) -> Rgba {
    let [r, g, b, _] = bg.0;
    if 299 * r as u32 + 587 * g as u32 + 114 * b as u32 >= 145_000 {
        Rgba::hex(0x122338)
    } else {
        Rgba::hex(0xffffff)
    }
}
// These three palettes invert the paper when a row is selected.
const INVERT_ROW: bool = matches!(GROUP, art::CANYON | art::KOI | art::CATCHER);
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
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: RULE,
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
struct Keepsake {
    scene: Above,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
fn sleeve(l: &mut List, face: Face, r: Rect) {
    if let Some((texture, uv)) = face.whole() {
        build::shrunk(l, texture, uv[3].0, r, Rgba::WHITE);
    } else {
        l.stretch(&a::JACKET, r, Rgba::WHITE, 0.0);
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

impl Keepsake {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => {
                let f = p.font();
                return label(p, f, Rect::new(x - 13.0, y - 12.0, 22.0, 24.0), Align::Right, c, &n);
            }
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK,
            Front::Up => &a::UP,
            Front::Kind(Kind::Album(_) | Kind::Genre(_)) => &a::K_ALBUM,
            Front::Kind(Kind::Artist(_)) => &a::K_ARTIST,
            Front::Kind(Kind::Song(_)) => &a::DOT,
            Front::Kind(_) => &a::K_FOLDER,
        };
        put(p.list, s, x, y, c);
    }
}

impl Theme for Keepsake {
    fn name(&self) -> [&'static str; 2] {
        NAMES
    }
    fn group(&self) -> u16 {
        GROUP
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
            _ => &a::G_LIST,
        };
        p.list.blend(Blend::Solid);
        p.list.sprite(g, 0.0, 0.0, Rgba::WHITE, 0.0);
        p.list.blend(Blend::Alpha);
    }
    fn tabs(&mut self, p: &mut Pen, names: [&str; 5], now: usize, feel: [Feel; 5]) {
        for (i, r) in at::TABS.iter().enumerate() {
            let s = if i == now {
                &a::TAB_ON
            } else if feel[i].down {
                &a::TAB_DOWN
            } else {
                &a::TAB
            };
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        // The five labels stay inside their own tabs, so the backgrounds can share one draw.
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { SELECTED } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 4.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 36.0, line.w, 18.0);
            return label(p, Font::Body, r, Align::Left, NOTE, p.words.not_playing);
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
            let ink = if GROUP == art::SEVEN && i != 1 { Rgba::hex(0x19528c) } else { SYMBOL };
            put(p.list, sign, x, y + f.down as u32 as f32, if f.off { ink.fade(0.44) } else { ink });
        }
    }
    fn small(&mut self, p: &mut Pen, at: Rect, text: &str, value: Option<&str>, feel: Feel) {
        let from = p.list.cmds.len();
        let r = cap(p.list, at, feel).inset(3.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                let latched = build::latched(at, value, feel);
                label(p, f, if latched { build::over_lamp(p, r) } else { r }, Align::Middle, ink(feel), text);
                if latched {
                    let x = at.middle().0;
                    let y = at.y + at.h - 4.0;
                    bar(p.list, Rect::new(x - 8.0, y, 16.0, 2.0), if feel.on { LIVE } else { RULE });
                }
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
        let r = Rect { h: at.h - 1.0, ..at };
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let focused = feel.chosen || carried;
        let inverse = focused && INVERT_ROW;
        let accent = if !inverse {
            LIVE
        } else if GROUP == art::CANYON {
            Rgba::hex(0x7a301b)
        } else {
            Rgba::hex(0xffe494)
        };
        if focused {
            let opacity = if inverse { 0.96 + 0.04 * ease(feel.t) } else { 0.70 + 0.30 * ease(feel.t) };
            bar(p.list, r, FOCUS.fade(opacity));
            bar(p.list, Rect::new(r.x, r.y, 2.0, r.h), accent);
        } else if feel.down {
            bar(p.list, r, RULE);
        }
        let x = build::row(p, at, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (c, note) = if inverse {
            (SELECTED, SELECTED)
        } else if faint && !focused {
            (FAINT, FAINT)
        } else {
            (INK, NOTE)
        };
        self.sign(p, x.front, x.sign, if x.front == Front::Plays { accent } else { note });
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, accent);
        }
        if let Some(r) = x.next {
            let badge = if inverse { SELECTED } else { INK };
            bar(p.list, r, badge);
            label(p, Font::Body, r, Align::Middle, on_solid(badge), p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, note);
        }
        if let Some(t) = push {
            let text = if t.feel.on { p.words.pushed } else { p.words.push };
            // 다음에 lies on the row; 꽂음 has gone into it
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
            label(p, Font::Small, line, Align::Middle, if here { on_solid(LIVE) } else { INK }, s);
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
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, FAINT);
            return label(p, Font::Body, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y + feel.down as u32 as f32, INK);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, Font::Body, m.title, Align::Left, INK, now.title);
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
        let all = Rect::new(20.0, 30.0, 360.0, 180.0);
        lay(p.list, &a::PLATE, RIM, all.inset(-4.0), Rgba::WHITE);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 94.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 122.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                let pic = Rect::new(32.0, 44.0, 128.0, 128.0);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                let r = Rect::new(174.0, 44.0, 196.0, 20.0);
                name(p, Font::Title, r, Align::Left, INK, row.name);
                if let Some(r) = build::hit(p.letters, Font::Title, r, row.name, hit) {
                    bar(p.list, r, LIVE);
                }
                for (i, s) in build::about(p, row).iter().enumerate() {
                    label(p, Font::Body, r.moved(0.0, 26.0 + 17.0 * i as f32), Align::Left, NOTE, s);
                }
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
        label(p, Font::Body, Rect::new(r.x + 12.0, r.y, r.w - 24.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, STATUS, &c.clock);
        if let Some(s) = &c.reading {
            label(p, Font::Body, line(56.0, 150.0), Align::Left, STATUS, s);
        }
        let mut sign = |s, x: Option<f32>| {
            if let Some(x) = x {
                p.list.sprite(s, x, 8.0, STATUS, 0.0);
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
                if c.low { Rgba::hex(0xff916d) } else { STATUS },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, STATUS, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(6.0, 162.0, 388.0, 74.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(8.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(49.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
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
            put(p.list, &a::FADER, x + 0.5, build::slider(*r, gains[i]), if on || held { Rgba::WHITE } else { RULE });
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
        crate::instrument::analyser(p, self.group(), left, right, bands, peaks, levels);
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
impl Keepsake {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        if chosen {
            lay(p.list, &a::KEY, RIM, Rect { h: at.h - 1.0, ..at }, Rgba::WHITE);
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

/// The upper screen while a song plays: the cover in a frame, the names beside it, and a light that follows the loudness.

/// All travel is integrated from the audio UI's time step. A seek, a low
/// update rate or a change of song cannot teleport the moving highlights.
/// The period is exactly divisible by every animation loop.
#[derive(Default)]
struct Above {
    stage: Stage,
    seconds: f32,
}

impl Scene for Above {
    fn group(&self) -> u16 {
        GROUP
    }

    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        if went.plays {
            self.seconds = (self.seconds + m.dt.clamp(0.0, 0.25)) % 240.0;
        }
        went.moves || went.plays
    }

    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        l.blend(Blend::Solid);
        // Each eye samples at most 3.5 px into the eight-point bleed.
        let depth = match GROUP {
            art::CANYON => 7.0,
            art::KOI => 5.0,
            art::CATCHER => 6.0,
            _ => 1.0,
        };
        l.sprite(&a::WALL, -8.0, 0.0, Rgba::WHITE, depth);
        l.blend(Blend::Alpha);
        landscape(l, self.seconds);
        let stage = &mut self.stage;
        if let Some(old) = stage.before.filter(|_| stage.fade < 1.0) {
            jacket(l, Some(old), 1.0);
        }
        jacket(l, stage.face, if stage.before.is_none() { 1.0 } else { stage.fade });
        stage.title.hidden();
        let now = m.model.now();
        if now.state == Playing::Nothing {
            t.label(l, Font::Body, IDLE, Align::Middle, NOTE, m.model.words().not_playing);
        } else {
            show_record(l, t, stage, &now);
        }
    }
}

fn jacket(l: &mut List, cover: Option<Face>, opacity: f32) {
    let pic = PHOTO;
    let tint = Rgba::WHITE.fade(opacity);
    if let Some((texture, uv)) = cover.and_then(Face::whole) {
        let p = [(pic.x, pic.y), (pic.x + pic.w, pic.y), (pic.x, pic.y + pic.h), (pic.x + pic.w, pic.y + pic.h)];
        l.quad(texture, Blend::Alpha, p, uv, [tint; 4], [0.0; 4]);
    } else {
        l.stretch(&a::SLEEVE, pic, tint, 0.0);
    }
}

fn counter(l: &mut List, t: &mut Type, now: &Now, r: Rect) {
    let elapsed = words::time(now.ms);
    let duration = words::time(now.len_ms);
    let clock = Rect::new(r.x, r.y - 2.0, 57.0, 16.0);
    t.label(l, Font::Small, clock, Align::Left, INK, &elapsed);
    if now.len_ms == 0 {
        t.label(l, Font::Small, Rect::new(r.x + 60.0, r.y - 2.0, r.w - 60.0, 16.0), Align::Right, NOTE, now.format);
        return;
    }
    t.label(l, Font::Small, clock.moved(r.w - clock.w, 0.0), Align::Right, NOTE, &duration);
    let lane = Rect::new(r.x + 54.0, r.y + 5.0, r.w - 108.0, 2.0);
    bar(l, lane, RULE);
    let w = lane.w * (now.ms as f32 / now.len_ms as f32).min(1.0);
    bar(l, Rect { w, ..lane }, LIVE);
    bar(l, Rect::new(lane.x + w - 1.0, lane.y - 1.0, 2.0, 4.0), LIVE);
}

fn shimmer(l: &mut List, x: f32, y: f32, size: f32, value: f32) {
    let r = Rect::new(x - size * 0.5, y - size * 0.5, size, size);
    l.stretch(&a::GLEAM, r, Rgba::WHITE.fade(value), 1.0);
}
