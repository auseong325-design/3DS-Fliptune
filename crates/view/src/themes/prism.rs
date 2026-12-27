// SPDX-License-Identifier: MIT
//! Prism Air
//!
//! A tracing-paper mobile in a sunny window above a light table.
//! Indigo, cyan and poppy gels meet on the light box under three glass keys.
//! Song slips are folded lengthwise. Lift one corner to see the reverse.
//! The queue is a string of flags, each with a pinched tail for the finger.
//! The window cord holds the cover. A folded place card stands on the sill.
//! Paper birds swing with the breeze, opening their wings to the music.
//! A little glider follows the song through their strings.
//! The search fans out from one pin. Records sit in white card lined in tissue.
//! Two coloured rays and a fan of pleated filters make the spectrum.
//! Thin paper sliding across glass and a quiet ring when the finger lifts.
use crate::{
    art::{self, prism as a, prism_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Prism>::default() as _)
}

const INK: Rgba = Rgba::hex(0x292256);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0x514678);
const FAINT: Rgba = Rgba::hex(0x777395);
const RULE: Rgba = Rgba::hex(0xc8d6f3);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x5138ba);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0xffffff);

/// How far the pictures of `art/prism/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [3.0, 3.0, 4.0, 5.0];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 13.0, name: [26.0, 32.0], end: 12.0, gap: 5.0, star: 11.0, note_right: false };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xc1ebf8),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Prism {
    scene: Above,
    pulling: bool,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [PALE, Rgba::hex(0xffecd8), Rgba::hex(0xe4fff9), Rgba::hex(0xffdbfa)];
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
        if down { &a::KEY_DOWN } else { &a::KEY },
        RIM,
        r,
        if feel.off {
            RULE
        } else if feel.chosen {
            Rgba::hex(0xb6ecff)
        } else {
            Rgba::WHITE
        },
    );
    r.moved(0.0, down as u32 as f32)
}
// Only for translated controls. Keep file names on the normal scrolling path.
fn print(p: &mut Pen, f: Font, r: Rect, align: Align, c: Rgba, text: &str) {
    let f = fit(p.letters, &[f, Font::Body, Font::Small], r.w, text);
    let width = p.letters.width(f, text) as f32;
    if width <= r.w {
        return label(p, f, r, align, c, text);
    }
    if r.h >= 22. && width > r.w * 1.2 {
        let parts = build::even(p.letters, Font::Small, text, r.w, 2);
        if parts.len() == 2 && parts[1].end == text.len() {
            for (i, part) in parts.into_iter().enumerate() {
                let row = Rect { h: r.h * 0.5, ..r };
                print(p, Font::Small, row.moved(0., row.h * i as f32), align, c, &text[part]);
            }
            return;
        }
    }
    if r.w > 0. && width > 0. {
        let y = p.letters.centre(f, r).y;
        let scale = r.w / width;
        p.letters.draw_on(p.list, f, c, text, &|u, v| (r.x + u * scale, y + v, 0.));
    }
}

fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

impl Prism {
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

impl Theme for Prism {
    fn name(&self) -> [&'static str; 2] {
        ["프리즘 에어", "Prism Air"]
    }
    fn group(&self) -> u16 {
        art::PRISM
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
        self.pulling = false;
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
            let face = if feel[i].down {
                &a::TAB_DOWN
            } else if i == now {
                &a::TAB_ON
            } else {
                &a::TAB
            };
            p.list.sprite(face, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now && !feel[i].down { PALE } else { INK };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 1.0, 4.0, 62.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 43.0, line.w, 20.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };
        bar(p.list, line.inset(1.), RULE);
        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        bar(p.list, Rect { y: 60., h: 5., ..t.full }, LIVE);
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
        let active = feel.on && value.is_none() && !feel.down;
        let r = if active {
            lay(p.list, &a::DARK, RIM, at, PALE);
            at
        } else {
            cap(p.list, at, feel)
        };
        let r = r.inset(1.0);
        match value {
            None => {
                let (f, r) = build::word(p, at, r, text);
                print(p, f, r, Align::Middle, if active { PALE } else { ink(feel) }, text);
            }
            Some(v) => {
                let ([f, g], one, two) = build::pair(p, at, r, text, v);
                let c = if feel.on { LIVE } else { NOTE };
                if p.letters.width(g, v) as f32 > two.w {
                    let line = Rect { h: r.h * 0.5, ..r };
                    print(p, Font::Small, line, Align::Middle, INK, text);
                    print(p, Font::Small, line.moved(0., line.h), Align::Middle, c, v);
                } else {
                    print(p, f, one, Align::Left, INK, text);
                    print(p, g, two, Align::Left, c, v);
                }
            }
        }
        join(p.list, from);
    }
    fn button(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        // Wait for the moving edge before drawing the action. The confirmation
        // stays at its full touch size after the slip has been pulled aside.
        if p.page == Page::Shelf && text == p.words.throw {
            self.pulling = true;
        } else {
            self.small(p, at, text, None, feel);
        }
    }

    fn head(&mut self, p: &mut Pen, text: &str, note: &str, buttons: Option<[Feel; 2]>) {
        // in the queue a button stands at `mix`, on other pages without buttons the strip of letters may go up to here
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        let (r, small) = build::head(p.letters, Rect::new(16.0, 32.0, end - 16.0, 19.0), text, note, Font::Body);
        if p.letters.width(Font::Bold, text) as f32 <= r.w + 12. {
            print(p, Font::Bold, r, Align::Left, INK, text);
        } else {
            name(p, Font::Bold, r, Align::Left, INK, text);
        }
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
        // Print on the part uncovered by the moving slip. Its clip ends at the fold.
        let rows = PLACES.rows[p.large as usize];
        let gap = rows.x - at.x;
        if gap > 0. && (queue || (p.page == Page::Shelf && self.pulling)) {
            let r = Rect::new(at.x + at.w, at.y + 1., gap, at.h - 2.);
            p.list.clip(Some(rows));
            bar(p.list, r, LIVE);
            let action = if queue { p.words.remove } else { p.words.throw };
            // on two lines only where the words part
            if gap >= 26. && (action.contains(' ') || gap - 2. >= p.letters.width(Font::Small, action) as f32) {
                print(p, Font::Small, r.inset(1.), Align::Middle, PALE, action);
            } else if gap >= 18. {
                put(p.list, &a::BACK, r.middle().0, r.middle().1, PALE);
            }
            p.list.clip(p.clip);
        }
        let carried = queue && feel.down && feel.t > 0.0;
        let chosen = feel.chosen || feel.down || carried;
        let r = Rect { h: at.h - if queue { 3. } else { 1. }, ..at };
        let face = match (queue, chosen) {
            (true, true) => &a::MARK,
            (true, false) => &a::FLAG,
            (false, true) => &a::TURN,
            _ => &a::LEAF,
        };
        if chosen || queue || p.page == Page::Search {
            lay(p.list, face, RIM, r, if feel.down { RULE } else { PALE });
        } else {
            // Only the folded hem stands proud of the sheet.
            let y = r.y + r.h - 2.;
            bar(p.list, Rect::new(r.x, y, r.w, 2.), PALE);
            bar(p.list, Rect::new(r.x + 1., y + 2., r.w - 1., 1.), NOTE.fade(0.23));
            put(p.list, &a::HEM, r.x + r.w - 4., y - 1., PALE);
        }
        let x = build::row(p, r, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (c, note) = if faint { (FAINT, FAINT) } else { (INK, NOTE) };
        if queue && x.next.is_none() {
            let (x, y) = x.sign;
            for (top, h) in [(at.y, y - at.y - 7.), (y + 7., at.y + at.h - y - 7.)] {
                bar(p.list, Rect::new(x, top, 1., h), LIVE.fade(0.55));
            }
        }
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
        bar(p.list, r, if feel.down { Rgba::hex(0x9fcce5) } else { RULE });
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
        lay(p.list, &a::PLATE, RIM, at::MINI, if feel.chosen { RULE } else { PALE });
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
            _ => &a::KEY,
        };
        lay(
            p.list,
            picture,
            RIM,
            face,
            if feel.off {
                RULE
            } else if feel.chosen {
                Rgba::hex(0xb6ecff)
            } else {
                Rgba::WHITE
            },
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

        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                put(p.list, &a::EMPTY, 200., 82., PALE);
                lay(p.list, &a::PLATE, RIM, Rect::new(20., 135., 360., 66.), PALE);
                label(p, Font::Title, Rect::new(30.0, 147.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 174.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                lay(p.list, &a::PLATE, RIM, Rect::new(26., 43., 354., 150.), PALE);
                let pic = Rect::new(38., 54., 128., 128.);
                put(p.list, &a::BEAD, 102., 48., PALE);
                for i in 0..10 {
                    let k = i as f32;
                    bar(p.list, Rect::new(246. + k * 5.5, 176. - k * k * 0.09, 2., 2.), LIVE.fade(0.65));
                }
                put(p.list, &a::GLIDER, 326., 164., PALE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                let h = if p.large { 108. } else { 122. };
                build::alone(p, Rect::new(182., 57., 184., h), 0., 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                let h = if rows.len() > 3 { 30. } else { libm::floorf(all.h / rows.len() as f32) };
                thread(p.list, (all.x - 4., 0.), (all.x - 4., all.y + h * (rows.len() as f32 - 0.5)), 1.6, NOTE);
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let foot = Rect::new(20., 216., 360., 18.);
        label(p, fit(p.letters, &[Font::Body, Font::Small], foot.w, &found), foot, Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::TURN }, RIM, r, Rgba::WHITE);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = p.font();
        print(p, f, Rect::new(at.x + 26.0, at.y, at.w - 30.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        let start = p.list.cmds.len().saturating_sub(2);
        if feel.on {
            for r in [
                Rect { x: picture.x - 2., w: 2., ..picture },
                Rect { x: picture.x + picture.w, w: 2., ..picture },
                Rect { y: picture.y - 2., h: 2., ..picture },
                Rect { y: picture.y + picture.h, h: 2., ..picture },
            ] {
                bar(p.list, r, LIVE);
            }
        }
        if feel.chosen || feel.down {
            bar(p.list, at, RULE);
        }
        label(p, fit(p.letters, &[Font::Body, Font::Small], at.w, text), at, Align::Middle, INK, text);
        join(p.list, start);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, RULE);
        }
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        print(p, f, r, Align::Left, INK, text);
        for v in all {
            // the present value lies in a dark slot, the others are keys
            let r = if v.on {
                lay(p.list, &a::DARK, RIM, v.at, Rgba::WHITE);
                v.at
            } else {
                cap(p.list, v.at, v.feel)
            };
            print(p, f, r, Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
        }
        join(p.list, from);
    }
    fn fact(&mut self, p: &mut Pen, at: Rect, text: &str, value: &str) {
        let start = p.list.cmds.len();
        let f = p.font();
        bar(p.list, Rect::new(at.x + 4.0, at.y + at.h - 1.0, at.w - 8.0, 1.0), RULE);
        let w = (p.letters.width(f, text) as f32 + 1.0).min(at.w * 0.45);
        label(p, f, Rect::new(at.x + 8.0, at.y, w, at.h), Align::Left, NOTE, text);
        name(p, f, Rect::new(at.x + 18.0 + w, at.y, at.w - 26.0 - w, at.h), Align::Right, INK, value);
        join(p.list, start);
    }
    fn note(&mut self, p: &mut Pen, text: &str, t: f32) {
        let (r, clip) = build::note(p, text, 23.0, t);
        p.list.clip(Some(clip));
        lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
        let f = build::noted(p, text);
        print(p, f, Rect::new(r.x + 8.0, r.y, r.w - 16.0, r.h), Align::Middle, PALE, text);
        p.list.clip(p.clip);
    }
    fn status(&mut self, p: &mut Pen, s: &Status) {
        p.list.sprite(&a::LINTEL, -8., 0., PALE, 0.);
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 4.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, PALE, &c.clock);
        if let Some(s) = &c.reading {
            let w = (c.moon.unwrap_or(c.battery) - 68.).min(210.);
            label(p, fit(p.letters, &[Font::Body, Font::Small], w, s), line(56.0, w), Align::Left, PALE, s);
        }
        let mut sign = |s, x: Option<f32>| {
            if let Some(x) = x {
                p.list.sprite(s, x, 7.0, PALE, 0.0);
            }
        };
        sign(&a::BATTERY, Some(c.battery));
        sign(&a::BOLT, c.bolt);
        sign(&a::PHONES, c.phones);
        sign(&a::MOON, c.moon);
        for i in 0..c.cells {
            bar(
                p.list,
                Rect::new(c.battery + 2.0 + 3.0 * i as f32, 9.0, 2.0, 5.0),
                if c.low { Rgba::hex(0xff967a) } else { PALE },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, PALE, &c.minutes.1);
    }
    fn sings(&mut self, on: bool) {
        self.scene.singing = on;
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(10.0, 156.0, 380.0, 77.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        thread(p.list, (-2., 145.), (207., 158.), 1.5, NOTE);
        thread(p.list, (207., 158.), (401., 145.), 1.5, NOTE);
        put(p.list, &a::PEG, 42., 151., PALE);
        put(p.list, &a::PEG, 361., 151., PALE);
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
            let y = build::slider(*r, gains[i]);
            bar(p.list, Rect::new(x - 1., r.y + 8., 2., 100.), NOTE);
            let colors =
                [0xff6078, 0xee8141, 0xe5a02d, 0x9cba36, 0x33bc90, 0x28b9cd, 0x288fe1, 0x7256d4, 0xa258cc, 0xd1489e];
            bar(
                p.list,
                Rect::new(x - 4., y, 8., r.y + 108. - y),
                Rgba::hex(colors[i]).fade(if on { 0.78 } else { 0.26 }),
            );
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
        build::behind(p.list, &a::ROOM, 0.);
        let (x, w) = (at.x + 33., 326.);
        // Two edge-lit strips. The bead at the end of each ray measures its level.
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = at.y + 22. + 42. * j as f32;
            let c = [LIVE, Rgba::hex(0x056d83)][j];
            lay(p.list, &a::LEAF, RIM, Rect::new(x - 27., y - 17., 364., 35.), PALE);
            put(p.list, if j == 0 { &a::LEFT } else { &a::RIGHT }, x - 15., y, c);
            bar(p.list, Rect::new(x, y + 12., w, 1.), c.fade(0.28));
            let mut last = (x, y);
            let dx = w / points.len().max(1) as f32;
            for (i, b) in points.iter().enumerate() {
                let next = (x + (i + 1) as f32 * dx, y + (128. - *b as f32) * 0.085);
                thread(p.list, last, next, 1.8, c);
                last = next;
            }
            put(p.list, &a::BEAD, x + w * levels[j] as f32 / 255., y + 12., PALE);
        }
        let palette = [0xff5361, 0xff9146, 0xffc549, 0x33cbae, 0x12aaca, 0x647be8, 0x754ac7, 0xd454ad];
        let foot = at.y + at.h - 10.;
        // A fan of folded gels. Each half is a triangle, sharing a raised ridge.
        for i in 0..24 {
            let k = i as f32 - 11.5;
            let x = 200. + k * 14.8;
            let h = 9. + bands[i] as f32 * 0.32;
            let peak = foot - 9. - peaks[i] as f32 * 0.32;
            let c = Rgba::hex(palette[i / 3]);
            let mid = (x - k * 0.5, foot - h);
            let base = (200. + k * 12., foot);
            for (dx, shade) in [(-12., c.mix(PALE, 0.32)), (12., c)] {
                let edge = (base.0 + dx, foot);
                p.list.quad(
                    a::BLANK.tex,
                    Blend::Alpha,
                    [mid, mid, base, edge],
                    ft_draw::texels(&a::BLANK),
                    [shade.fade(0.90); 4],
                    [0.; 4],
                );
            }
            let q = Rect::new(mid.0 - 4., peak - 3., 8., 2.);
            bar(p.list, q, c.mix(INK, 0.34));
        }
        thread(p.list, (50., foot + 1.), (350., foot + 1.), 1., INK.fade(0.5));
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
impl Prism {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let r = Rect { h: at.h - 4., ..at };
        lay(p.list, if chosen { &a::TURN } else { &a::FLAG }, RIM, r, PALE);
        let y = r.y + r.h * 0.5;
        thread(p.list, (at.x - 4., y), (at.x + 6., y), 1.7, INK);
        put(p.list, &a::BEAD, at.x + 3., y, PALE);
        let at = r;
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
        let end = at.x + at.w - 16.0;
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

// A sloping string, also used for the two continuous traces.
fn thread(l: &mut List, (x, y): (f32, f32), (a, b): (f32, f32), width: f32, c: Rgba) {
    let (dx, dy) = (a - x, b - y);
    let k = width * 0.5 / libm::sqrtf((dx * dx + dy * dy).max(0.01));
    let (u, v) = (-dy * k, dx * k);
    l.quad(
        a::BLANK.tex,
        Blend::Alpha,
        [(x - u, y - v), (a - u, b - v), (x + u, y + v), (a + u, b + v)],
        ft_draw::texels(&a::BLANK),
        [c; 4],
        [0.; 4],
    );
}

#[derive(Default)]
struct Above {
    stage: Stage,
    breeze: f32,
    singing: bool,
}

impl Above {
    fn mobile(&self, l: &mut List) {
        let (s, c) = ft_draw::mat::sin_cos(self.breeze);
        let (sx, cx) = ft_draw::mat::sin_cos(self.breeze * 2.0);
        let (x, y) = (230. + 14. * s, 72. + 3. * cx);
        let (bx, by) = (352. - 7. * c, 92. + 3. * s);
        let (ax, ay) = (326. + 5. * sx, 51. + 2. * c);
        for (from, u, v) in [(232., x, y), (352., bx, by), (326., ax, ay)] {
            thread(l, (from, 21.), (u, v), 1., INK.fade(0.57));
        }
        l.turned(&a::SUN, ax, ay, s * 0.38, 0.96, PALE, 0.);
        l.turned(&a::BOAT, bx, by, -s * 0.15, 0.86 + 0.07 * cx, PALE.fade(0.94), 0.);
        // Both wings share the crease of the breast. The two channels
        // open them independently as the bird turns on its thread.
        let [left, right] = self.stage.loud;
        let wing = |l: &mut List, back: bool| {
            let sx = if back { -0.46 - 0.22 * c } else { 0.49 - 0.24 * c };
            let sy = if back { 0.56 + 0.38 * left } else { 0.73 + 0.29 * right };
            let u = x - 17. * sx;
            let v = y + 16.;
            let point = |a: f32, b: f32| (u + sx * a, v - sy * b + s * a * 0.1);
            let tint = if back { Rgba::hex(0xf491da) } else { PALE };
            l.quad(
                a::WING.tex,
                Blend::Alpha,
                [point(0., 64.), point(78., 64.), point(0., -2.), point(78., -2.)],
                ft_draw::texels(&a::WING),
                [tint.fade(0.91); 4],
                [0.; 4],
            );
        };
        wing(l, true);
        l.turned(&a::CRANE, x, y, 0.12 * s, 0.96 + 0.04 * cx, PALE, 0.);
        wing(l, false);
        for (u, v) in [(x, y - 12.), (ax, ay - 20.), (bx, by - 20.)] {
            l.sprite(&a::BEAD, u - 5., v - 5., PALE, 0.);
        }
    }

    fn flight(l: &mut List, progress: f32) {
        // One loop per record. Evaluate the route only for the
        // dots behind the nose and one tangent at the current position.
        fn point(t: f32) -> (f32, f32) {
            let (s, c) = ft_draw::mat::sin_cos(t * core::f32::consts::TAU);
            (183. + 182. * t + 49. * s, 117. + 9. * c - 8. * s)
        }
        for i in 0..44 {
            let t = i as f32 / 44.;
            if t >= progress {
                break;
            }
            let (x, y) = point(t);
            bar(l, Rect::new(x - 1., y - 1., 2., 2.), LIVE.fade(0.8));
        }
        let (x, y) = point(progress);
        let (u, v) = point(progress + 0.002);
        l.turned(&a::GLIDER, x, y, libm::atan2f(v - y, u - x) + 0.10, 0.78, PALE, 0.);
    }
}

impl Scene for Above {
    fn group(&self) -> u16 {
        art::PRISM
    }
    fn step(&mut self, m: &Moment) -> bool {
        let since = self.stage.title.since;
        let went = self.stage.step(m);
        if !went.plays && !went.new {
            self.stage.title.since = since;
        }
        let turning = self.stage.motor > 0.0;
        if turning {
            self.breeze += ease(self.stage.motor) * m.dt * 0.97;
            if self.breeze >= core::f32::consts::TAU {
                self.breeze -= core::f32::consts::TAU;
            }
        }
        went.moves || turning
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        self.mobile(l);
        let playing = now.state != Playing::Nothing;
        thread(l, (-5., 33.), (88., 40.), 1.6, NOTE);
        thread(l, (88., 40.), (179., 31.), 1.6, NOTE);
        if playing {
            l.sprite(&a::PRINT, 3., 29., PALE, 0.);
            let pic = Rect::new(22., 47., 128., 128.);
            let s = &self.stage;
            for (face, alpha) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
                let Some(face) = face else { continue };
                match (face, face.whole()) {
                    (_, Some((tex, uv))) => l.quad(
                        tex,
                        Blend::Alpha,
                        [(22., 47.), (150., 47.), (22., 175.), (150., 175.)],
                        uv,
                        [PALE.fade(alpha); 4],
                        [0.; 4],
                    ),
                    (Face::Colours([a, b]), _) => l.shade(pic, a.fade(alpha), b.fade(alpha), 0.),
                    _ => l.stretch(&a::SLEEVE, pic, PALE.fade(alpha), 0.),
                }
            }
            for (x, c) in [(86., INK.fade(0.09)), (87., PALE.fade(0.22))] {
                bar(l, Rect::new(x, 47., 1., 128.), c);
            }
        } else {
            // The paper is still hooked to the pin on the cord.
            thread(l, (130., 39.), (119., 110.), 1., NOTE.fade(0.65));
            put(l, &a::EMPTY, 85., 110., PALE);
        }
        l.sprite(&a::PEG, 31., 25., PALE, 0.);
        l.turned(&a::PEG, 130., 39., 0.19, 1., PALE, 0.);
        if playing && now.len_ms != 0 {
            Self::flight(l, (now.ms as f32 / now.len_ms as f32).clamp(0., 1.));
        }
        let s = &mut self.stage;
        s.title.hidden();
        l.sprite(&a::GLASS, -8., 158., PALE, 0.);
        if self.singing {
            return;
        }
        l.sprite(&a::TENT, 157., 134., PALE, 0.);
        let r = Rect::new(182., 146., 193., 18.);
        if !playing {
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 73., ..r }, Align::Middle, NOTE, w.not_playing);
        }
        if t.large {
            let r = Rect::new(182., 143., 193., 62.);
            let (_, wait) = build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since);
            if m.plays() {
                s.title.drawn(wait);
            }
        } else {
            let (lines, wait) = build::set_title(l, t, Font::Title, r, 17., Align::Left, INK, now.title, s.title.since);
            if m.plays() {
                s.title.drawn(wait);
            }
            let y = r.y + 16. * lines as f32 + if lines == 1 { 7. } else { 0. };
            t.draw_in(l, Font::Body, Rect { y, ..r }, Align::Left, NOTE, now.artist);
            t.draw_in(l, Font::Body, Rect { y: y + 14., ..r }, Align::Left, NOTE, now.album_name);
        }
        bar(l, Rect::new(r.x, 207., r.w, 1.), RULE);
        let bottom = Rect { y: 210., h: 14., w: 184., ..r };
        t.draw_in(l, Font::Body, bottom, Align::Left, LIVE, &words::time(now.ms));
        t.draw_in(
            l,
            Font::Body,
            Rect { x: bottom.x + 59., w: bottom.w - 59., ..bottom },
            Align::Right,
            NOTE,
            now.format,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Setting};

    #[test]
    fn mobile_uses_elapsed_time_and_rests_with_its_title() {
        let mut demo = Demo::new();
        demo.settings[Setting::Motion as usize] = 1;
        let mut scene = Above::default();
        let tick = |d: &Demo, a: &mut Above, dt| a.step(&Moment { model: d, dt, time: 0., tilt: (0., 0.), depth: 0. });
        for _ in 0..60 {
            tick(&demo, &mut scene, 1. / 60.);
        }
        let first = scene.breeze;
        for _ in 0..30 {
            tick(&demo, &mut scene, 1. / 30.);
        }
        let second = scene.breeze;
        for _ in 0..60 {
            tick(&demo, &mut scene, 1. / 60.);
        }
        assert!(first > 0. && ((second - first) - (scene.breeze - second)).abs() < 0.0001);
        demo.state = Playing::Paused;
        let title = scene.stage.title.since;
        scene.stage.title.hidden();
        for _ in 0..60 {
            tick(&demo, &mut scene, 1. / 60.);
        }
        let angle = scene.breeze;
        for _ in 0..60 {
            assert!(!tick(&demo, &mut scene, 1. / 30.));
        }
        assert_eq!((scene.breeze, scene.stage.title.since), (angle, title));
        assert_eq!(scene.stage.loud, [0.; 2]);
    }
}
