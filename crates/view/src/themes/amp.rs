// SPDX-License-Identifier: MIT
//! Amp 98
//!
//! The three snapped windows of a late-nineties stereo skin.
//! Cover in the raised left wing, green glass and timer to its right.
//! The wide analysis window hooks under both, with a brass position rider.
//! Twenty-four bands fall away under held tips. Two lamps listen separately.
//! Below, a bank of silver keys interrupts the printed meter pattern.
//! A recessed playlist inverts its selected line. Two digits precede songs.
//! The queue has its own grippers, sockets and next lamp.
//! The filter opens a preview window. Its idle clock waits for a result.
//! The same pressed steel makes the record bins and the ten fader channels.
//! Hard stops and short grainy clicks come from the moulded keys.
use crate::{
    art::{self, amp as a, amp_snd as snd},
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
    (READY || super::drafts()).then(|| Box::<Amp>::default() as _)
}

const INK: Rgba = Rgba::hex(0xB5FF8B);
/// Second things: times, artists, notes. Still 4.5 : 1 on the ground
const NOTE: Rgba = Rgba::hex(0xB0C7BF);
const FAINT: Rgba = Rgba::hex(0x88949D);
const RULE: Rgba = Rgba::hex(0x38445B);
/// The one colour that means: now, on, chosen
const LIVE: Rgba = Rgba::hex(0x8BFF37);
/// Letters on something dark
const PALE: Rgba = Rgba::hex(0x12172B);

/// How far the pictures of `art/amp/make.py` reach beyond their things: the same numbers as there
const RIM: Rim = [0.0; 4];

const PLACES: Places = Places {
    rows: [Rect::new(10.0, 55.0, 300.0, 144.0), Rect::new(10.0, 55.0, 300.0, 145.0)],
    row: [24.0, 29.0],
    push: [Rect::new(242.0, 3.0, 52.0, 18.0), Rect::new(226.0, 4.0, 68.0, 21.0)],
    letters: Rect::new(292.0, 55.0, 18.0, 144.0),
    all: Rect::new(218.0, 32.0, 44.0, 19.0),
    mix: Rect::new(266.0, 32.0, 44.0, 19.0),
};
const SHAPE: RowShape = RowShape { sign: 14.0, name: [45.0, 45.0], end: 8.0, gap: 8.0, star: 11.0, note_right: true };
const SIGNS: Signs = Signs { battery: 20.0, bolt: 6.0, phones: 11.0, moon: 8.0, gap: 6.0 };
const DRESS: Dress = Dress {
    room: a::ROOM,
    room_z: 9.0,
    ground: 120.0,
    crate_mesh: a::BOX,
    crate_tex: a::BOX_SIDE,
    crate_glass: false,
    edge: Rgba::hex(0xE1B262),
    shadow: a::SPOT,
    label: a::PLATE,
    tag: a::PLATE,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Amp {
    scene: Above,
    /// How high the columns of `BANK` are, 0 to 1, and the time of that
    bank: [f32; 8],
    lit: f64,
}

/// A plain rectangle out of the texture of the small things: the chip need not change over for every line.
fn bar(l: &mut List, r: Rect, c: Rgba) {
    l.stretch(&a::BLANK, r, c, 0.0);
}
/// The cover of an album, or the sleeve of the theme, coloured by a number
fn sleeve(l: &mut List, face: Face, r: Rect) {
    const PAPERS: [Rgba; 4] = [Rgba::hex(0xFFFFFF), Rgba::hex(0xFFE8AF), Rgba::hex(0xACFFFF), Rgba::hex(0xEFFFBE)];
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
    lay(l, if down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, if feel.off { NOTE } else { Rgba::WHITE });
    r.moved(0.0, down as u32 as f32)
}
fn ink(feel: Feel) -> Rgba {
    match feel {
        Feel { off: true, .. } => FAINT,
        Feel { on: true, .. } => LIVE,
        _ => INK,
    }
}

/// The columns that are seen between the three keys
const BANK: [u8; 8] = [0, 1, 14, 15, 30, 31, 44, 45];

impl Amp {
    /// The columns beside the keys follow the music, eight times a second: enough for lamps, and little work.
    fn bank(&mut self, p: &mut Pen) {
        let dt = (p.m.time - self.lit).clamp(0., 0.25) as f32;
        self.lit = p.m.time;
        if p.m.plays() {
            let bands = p.m.model.bands();
            for (i, v) in self.bank.iter_mut().enumerate() {
                build::swing(v, bands[1 + 3 * i].clamp(0., 1.), dt, 0.2, 0.9);
            }
            p.wait = p.wait.min(0.125);
        }
        for (i, v) in BANK.iter().zip(self.bank) {
            let n = (v * 15. + 1.5) as u16;
            lamps(p.list, 7. * *i as f32, 178., 5., 16, 5., n, (n + 2).min(16));
        }
    }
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
        put(p.list, s, x, y, c);
    }
}

impl Theme for Amp {
    fn name(&self) -> [&'static str; 2] {
        ["앰프 98", "Amp 98"]
    }
    fn group(&self) -> u16 {
        art::AMP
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
            Page::Search | Page::Drawer | Page::Settings | Page::Equalizer | Page::Lyrics => {
                bar(p.list, Rect::new(0., 0., 320., 28.), PALE);
                lay(p.list, &a::PLATE, RIM, Rect::new(0., 25., 320., 215.), Rgba::WHITE);
                return;
            }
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
            p.list.sprite(s, r.x, 0., Rgba::WHITE, 0.);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now {
                PALE
            } else if feel[i].down {
                NOTE
            } else {
                INK
            };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            kit::tab(p.list, p.letters, fonts, Rect::new(r.x + 3.0, 2.0, 58.0, 22.0), c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        self.bank(p);
        // The grille is screen printed. With the backlight off the ink stays visible.
        if now.state != Playing::Yes {
            let shade = if now.state == Playing::Nothing { 0.88 } else { 0.58 };
            bar(p.list, Rect::new(0., 89., 320., 91.), PALE.fade(shade));
        }
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 36.0, line.w, 35.0);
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
            bar(p.list, Rect { y: 61., h: 3., ..t.full }, LIVE);
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1., line.y - 2., 2., 11.), AMBER);
            bar(p.list, Rect::new(x - 2., line.y + 9., 4., 2.), AMBER);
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
            let y = y - 5. + 4. * f.down as u32 as f32;
            put(p.list, sign, x, y + 1., Rgba::WHITE);
            put(p.list, sign, x, y, if f.off { FAINT } else { PALE });
        }
    }
    fn parts(&mut self, p: &mut Pen, at: &[Rect; 4], names: &[&str; 4], feel: &[Feel; 4]) {
        let from = p.list.cmds.len();
        for (i, r) in at.iter().enumerate() {
            let on = feel[i].on;
            let face = if on {
                &a::DARK
            } else if feel[i].down {
                &a::KEY_DOWN
            } else {
                &a::KEY
            };
            lay(p.list, face, RIM, *r, Rgba::WHITE);
            let f = fit(p.letters, &[Font::Body, Font::Small], r.w - 6., names[i]);
            label(p, f, r.inset(3.), Align::Middle, if on { PALE } else { INK }, names[i]);
        }
        join(p.list, from);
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
        let picked = feel.chosen || carried || feel.down;
        let r = Rect { h: at.h - 1., ..at };
        if picked {
            lay(p.list, &a::DARK, RIM, r, if feel.down { NOTE } else { Rgba::WHITE });
        } else if queue {
            lay(p.list, &a::KEY, RIM, r, Rgba::WHITE);
        }
        // Only songs need space for a number beside the play mark.
        let shape = if matches!(row.kind, Kind::Song(_)) { SHAPE } else { RowShape { name: [27.; 2], ..SHAPE } };
        let x = build::row(p, at, row, push, &shape);
        let faint = row.broken || row.past;
        let (c, note) = if picked {
            (PALE, Rgba::hex(0x233732))
        } else if faint {
            (NOTE, Rgba::hex(0xABB5BB))
        } else {
            (INK, NOTE)
        };
        let (sx, sy) = x.sign;
        if x.front != Front::Next {
            if matches!(row.kind, Kind::Song(_)) {
                let n = if row.number > 0 && !queue {
                    u32::from(row.number)
                } else {
                    p.index.saturating_sub(crate::screens::Rows::new(p.m.model, p.shelf).ups()).saturating_add(1)
                };
                if n <= 99 {
                    for (i, d) in [n / 10, n % 10].into_iter().enumerate() {
                        let digit = build::short(format_args!("{d}"));
                        label(
                            p,
                            Font::Body,
                            Rect::new(at.x + 5. + 9. * i as f32, at.y, 10., at.h),
                            Align::Middle,
                            note,
                            &digit,
                        );
                    }
                } else {
                    self.sign(p, Front::Kind(row.kind), (sx, sy), note);
                }
            } else {
                self.sign(p, x.front, (sx, sy), if x.inside.is_some() { c } else { note });
            }
            if let Some(at) = x.inside {
                self.sign(p, Front::Kind(row.kind), at, note);
            } else if matches!(x.front, Front::Plays | Front::Heard) {
                self.sign(p, x.front, (at.x + 33., sy), c);
            }
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, c);
        }
        if let Some(r) = x.next {
            bar(p.list, r, if picked { AMBER } else { LIVE });
            label(p, Font::Body, r, Align::Middle, PALE, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            let recess = Rect::new(x - 9., libm::floorf(y) - 7., 18., 14.);
            bar(p.list, recess, if picked { note } else { PALE });
            put(p.list, &a::GRIP, x, y, if picked { LIVE } else { NOTE });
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
        asleep(p.list, 17., 197., 22);
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if p.page == Page::Drawer {
            lay(p.list, &a::SLOT, RIM, at::MINI, Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, at::MINI.inset(2.0), RULE);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y - 2. + 4. * feel.down as u32 as f32, FAINT);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y - 2. + 4. * feel.down as u32 as f32, PALE);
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
        lay(p.list, picture, RIM, face, if feel.off { NOTE } else { Rgba::WHITE });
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
        self.scene.panel = true;
        let all = Rect::new(14., 31., 372., 180.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                lay(p.list, &a::PLATE, RIM, Rect::new(35., 49., 330., 154.), Rgba::WHITE);
                asleep(p.list, 44., 194., 24);
                put(p.list, &a::EMPTY, 200., 95., Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(50., 136., 300., 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(50., 164., 300., 16.0), Align::Middle, NOTE, text);
            }
            [(row, hit)] => {
                let pic = Rect::new(20., 54., 128., 128.);
                lay(p.list, &a::PLATE, RIM, Rect::new(148., 54., 242., 135.), Rgba::WHITE);
                lay(p.list, &a::PLATE, RIM, pic.inset(-10.), Rgba::WHITE);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                sleeve(p.list, face.into(), pic);
                if p.large {
                    build::alone(p, Rect::new(170., 63., 205., 120.), 0., 16., &rows[0], [INK, AMBER, NOTE]);
                } else {
                    let r = Rect::new(170., 68., 205., 20.0);
                    let details = build::about(p, row);
                    let end = build::only(p, r.moved(0., -4.), 0., row.name, hit, [INK, AMBER]);
                    for (i, s) in details.iter().enumerate() {
                        label(p, Font::Body, r.moved(0.0, end + 3.0 + 16.0 * i as f32), Align::Left, NOTE, s);
                    }
                }
            }
            _ => {
                if rows.len() > 3 {
                    lay(p.list, &a::PLATE, RIM, Rect { h: 30. * rows.len() as f32, ..all }.inset(-6.), Rgba::WHITE);
                }
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 30.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        let w = (p.letters.width(Font::Body, &found) as f32 + 34.).min(390.);
        let tag = Rect::new(200. - libm::floorf(w * 0.5), 212., w, 25.);
        lay(p.list, &a::SLOT, RIM, tag, Rgba::WHITE);
        label(p, Font::Body, tag.inset(3.), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        lay(p.list, &a::PLATE, RIM, kit::unfold(at, from, t), Rgba::WHITE.fade(t * 4.0));
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if text.is_empty() {
            // the details of a song are written on the plate itself
            if feel.chosen || feel.down {
                bar(p.list, r, RULE);
            }
            return join(p.list, from);
        }
        if feel.chosen || feel.down {
            lay(p.list, if feel.down { &a::KEY_DOWN } else { &a::KEY }, RIM, r, Rgba::WHITE);
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], at.w - 36., text);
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
            let f = fit(p.letters, &[f, Font::Body, Font::Small], r.w - 6., v.text);
            label(p, f, r.inset(2.), Align::Middle, if v.on { PALE } else { ink(v.feel) }, v.text);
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
        if core::mem::take(&mut self.scene.idle) {
            label(p, Font::Body, Rect::new(158., 50., 225., 28.), Align::Middle, INK, p.words.not_playing);
        }
        let c = build::status(p, s, Font::Body, 390.0, &SIGNS);
        let line = |x: f32, w: f32| Rect::new(x, 5.0, w, 16.0);
        label(p, Font::Body, line(10.0, 50.0), Align::Left, INK, &c.clock);
        let end = c.moon.or(c.phones).or(c.bolt).unwrap_or(c.battery) - 6.;
        let boxes = matches!(p.page, Page::Shelf | Page::Queue) && p.m.model.setting(crate::Setting::Upper) == 0;
        if (core::mem::take(&mut self.scene.panel) || boxes) && end >= 274. && c.reading.is_none() {
            put(p.list, &a::RAIL, 200., 12., Rgba::WHITE);
        }
        if let Some(s) = &c.reading {
            label(p, Font::Body, line(56., (end - 56.).max(0.)), Align::Left, NOTE, s);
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
            bar(
                p.list,
                Rect::new(c.battery + 2.0 + 3.0 * i as f32, 10.0, 2.0, 5.0),
                if c.low { Rgba::hex(0xFF9533) } else { INK },
            );
        }
        let w = p.letters.width(Font::Body, &c.minutes.1) as f32 + 1.0;
        label(p, Font::Body, line(c.minutes.0, w), Align::Left, INK, &c.minutes.1);
    }
    fn lyrics(&mut self, p: &mut Pen, lines: [&str; 3], t: f32) {
        let r = Rect::new(8.0, 155.0, 382.0, 82.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + 4. + up, r.w - 24.0, h);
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
                bar(
                    p.list,
                    Rect::new(x - w / 2.0, r.y + 58.0 + 12.0 * j as f32, w, 1.0),
                    if j == 0 { AMBER } else { RULE },
                );
            }
            bar(p.list, Rect::new(x - 2., r.y + 6., 5., 104.), RULE);
            bar(p.list, Rect::new(x - 1., r.y + 6., 3., 104.), PALE);
            let held = feel[i].chosen || feel[i].down;
            put(
                p.list,
                &a::FADER,
                x + 0.5,
                build::slider(*r, gains[i]),
                if held {
                    AMBER
                } else if on {
                    Rgba::WHITE
                } else {
                    FAINT
                },
            );
            if held || on {
                bar(
                    p.list,
                    Rect::new(x - 7., build::slider(*r, gains[i]) - 1., 15., 2.),
                    if held { PALE } else { LIVE },
                );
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
        build::behind(p.list, &a::ROOM, 0.);
        lay(p.list, &a::PLATE, RIM, at, Rgba::WHITE);
        for (i, points) in [left, right].into_iter().enumerate() {
            let r = Rect::new(38., 40. + 36. * i as f32, 336., 30.);
            label(p, Font::Body, Rect { x: 19., w: 16., ..r }, Align::Middle, INK, ["L", "R"][i]);
            for j in 0..=16 {
                let x = r.x + 21. * j as f32;
                bar(p.list, Rect::new(x, r.y, 1., 30.), COLD);
            }
            bar(p.list, Rect::new(r.x, r.y + 15., r.w, 1.), COLD);
            trace(p.list, r, points, 1., if i == 0 { LIVE } else { AMBER });
        }
        for (i, s) in ["L", "R"].iter().enumerate() {
            label(p, Font::Small, Rect::new(349. + 13. * i as f32, 108., 15., 12.), Align::Middle, NOTE, s);
        }
        for (i, (v, peak)) in bands.iter().zip(peaks).chain(levels.iter().zip(&[0, 0])).enumerate() {
            let x = 22. + 13. * i as f32 + if i >= 24 { 17. } else { 0. };
            for j in 0..20 {
                bar(p.list, Rect::new(x, 215. - 5. * j as f32, 11., 3.), COLD);
            }
            lamps(p.list, x, 220., 11., 20, 5., build::lit(*v, 20) as u16, build::lit(*peak, 20) as u16);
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
impl Amp {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        let (ink, note, mark) = if chosen { (PALE, Rgba::hex(0x223629), PALE) } else { (INK, NOTE, AMBER) };
        let r = Rect { h: at.h - 1., ..at };
        if at.h > 40. {
            lay(p.list, &a::KEY, RIM, r, Rgba::WHITE);
        }
        if chosen {
            lay(p.list, &a::DARK, RIM, if at.h > 40. { r.inset(4.) } else { r }, Rgba::WHITE);
        }
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 18.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            sleeve(p.list, face.into(), Rect::new(at.x + 9.0, at.y + 9.0, side, side));
            x = at.x + side + 18.0;
        } else {
            self.sign(p, Front::Kind(row.kind), (at.x + 15.0, at.y + at.h / 2.0), note);
        }
        let right = match row.kind {
            Kind::Song(_) => words::length(row.ms),
            _ => build::songs(p.words, row.count),
        };
        let w = (p.letters.width(Font::Body, &right) as f32).min(at.w * 0.42);
        let end = at.x + at.w - 10.0;
        label(p, Font::Body, Rect { x: end - w, w: w + 1.0, ..at }, Align::Left, note, &right);
        let line = Rect { x, w: end - w - 10.0 - x, h: at.h.min(30.0), ..at };
        let line = if at.h > 40.0 { line.moved(0.0, at.h / 2.0 - 27.0) } else { line };
        name(p, Font::Title, line, Align::Left, ink, row.name);
        if let Some(r) = build::hit(p.letters, Font::Title, line, row.name, hit) {
            bar(p.list, r, mark);
        }
        if at.h > 40.0 {
            return label(p, Font::Body, line.moved(0.0, 20.0), Align::Left, note, row.note);
        }
        let own = p.letters.width(Font::Title, row.name) as f32 + 10.0;
        if line.w - own > 40.0 {
            label(p, Font::Body, Rect { x: x + own, w: line.w - own, ..line }, Align::Left, note, row.note);
        }
    }
}

const AMBER: Rgba = Rgba::hex(0xFFB83E);
const COLD: Rgba = Rgba::hex(0x203733);

/// The time base is a seven-segment mask, including unlit segments.
/// Narrower digits make room for hours without changing the display housing.
fn clock(l: &mut List, ms: Option<u32>) {
    let secs = ms.unwrap_or_default() / 1000;
    let time = if secs < 3600 {
        build::short(format_args!("{:02}:{:02}", secs / 60, secs % 60))
    } else {
        build::short(format_args!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60))
    };
    let n = time.len();
    let pitch = (102 / n) as f32;
    let w = pitch - 4.;
    let mut x = 208. - libm::floorf(n as f32 * pitch * 0.5) + 2.;
    let t = if w > 10. { 3. } else { 2. };
    for d in time.bytes() {
        if d == b':' {
            for y in [118., 130.] {
                bar(l, Rect::new(x + libm::floorf(w * 0.5) - 1., y, 3., 3.), INK);
            }
        } else {
            let mask = if ms.is_none() { 64 } else { [63, 6, 91, 79, 102, 109, 125, 7, 127, 111][(d - b'0') as usize] };
            let h = 15. - t;
            for (i, (dx, dy, width, height)) in [
                (1., 0., w - 2., t),
                (w - t, t, t, h),
                (w - t, 16. + t, t, h),
                (1., 32., w - 2., t),
                (0., 16. + t, t, h),
                (0., t, t, h),
                (1., 16., w - 2., t),
            ]
            .into_iter()
            .enumerate()
            {
                bar(l, Rect::new(x + dx, 108. + dy, width, height), if mask & (1 << i) != 0 { LIVE } else { COLD });
            }
        }
        x += pitch;
    }
}

/// Give a steep stroke horizontal thickness too. Adjacent strokes share an end square.
fn trace(l: &mut List, r: Rect, wave: &[u8], gain: f32, c: Rgba) {
    let step = r.w / wave.len().saturating_sub(1).max(1) as f32;
    let y = |v: u8| r.y + r.h * 0.5 + (128. - v as f32) * r.h * gain / 256.;
    for (i, v) in wave.windows(2).enumerate() {
        let x = r.x + step * i as f32;
        let (a, b) = (y(v[0]), y(v[1]));
        let f = if b > a { 0.65 } else { -0.65 };
        l.quad(
            ft_draw::Tex::NONE,
            Blend::Alpha,
            [(x + f, a - 0.72), (x + step + f, b - 0.72), (x - f, a + 0.72), (x + step - f, b + 0.72)],
            [(0., 0.); 4],
            [c; 4],
            [0.; 4],
        );
    }
}

/// An analyzer that hears nothing: `n` columns of dark lamps above `foot`, the lowest ones glow
fn asleep(l: &mut List, x: f32, foot: f32, n: usize) {
    for i in 0..n {
        let x = x + 13. * i as f32;
        for j in 1..4 {
            bar(l, Rect::new(x, foot - 4. * j as f32, 10., 3.), COLD);
        }
        bar(l, Rect::new(x, foot, 10., 2.), Rgba::hex(0x3c9a4a));
    }
}

/// Expose whole rows of the lamp strip. The amber peak has its own time constant.
#[allow(clippy::too_many_arguments)]
fn lamps(l: &mut List, x: f32, foot: f32, w: f32, count: u16, pitch: f32, level: u16, peak: u16) {
    if level > 0 {
        let h = 3 * level;
        let strip = ft_draw::Sprite { y: a::COLUMN.y + 3 * count - h, h, ..a::COLUMN };
        l.stretch(&strip, Rect::new(x, foot - pitch * level as f32, w, pitch * level as f32), Rgba::WHITE, 0.);
    }
    if peak > 0 {
        bar(l, Rect::new(x, foot - pitch * peak as f32, w, 1.), AMBER);
    }
}

#[derive(Default)]
struct Above {
    stage: Stage,
    level: [f32; 24],
    peak: [f32; 24],
    idle: bool,
    panel: bool,
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::AMP
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let target = if went.plays { m.model.bands() } else { [0.; 24] };
        let mut moves = went.moves;
        for ((level, peak), v) in self.level.iter_mut().zip(&mut self.peak).zip(target) {
            moves |= build::swing(level, v.clamp(0., 1.), m.dt, 0.04, 0.31);
            moves |= build::swing(peak, *level, m.dt, 0.01, 0.98);
        }
        moves || went.plays
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        build::behind(l, &a::WALL, 0.);
        self.panel = true;
        for (i, label) in ["L", "R"].iter().enumerate() {
            t.label(l, Font::Small, Rect::new(342. + 16. * i as f32, 169., 15., 11.), Align::Middle, NOTE, label);
        }
        let pic = Rect::new(14., 35., 120., 120.);
        let s = &mut self.stage;
        s.title.hidden();
        self.idle = now.state == Playing::Nothing;
        clock(l, (!self.idle).then_some(now.ms));
        if self.idle {
            return;
        }
        for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
            let Some(face) = face else { continue };
            match (face, face.whole()) {
                (_, Some((tex, uv))) => {
                    let p = [
                        (pic.x, pic.y),
                        (pic.x + pic.w, pic.y),
                        (pic.x, pic.y + pic.h),
                        (pic.x + pic.w, pic.y + pic.h),
                    ];
                    l.quad(tex, Blend::Alpha, p, uv, [Rgba::WHITE.fade(c); 4], [0.; 4]);
                }
                (Face::Colours([p, q]), _) => l.shade(pic, p.fade(c), q.fade(c), 0.),
                _ => l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 0.),
            }
        }
        // The print slides behind the lip and is held by spring clips.
        for i in 0..3 {
            let d = i as f32;
            let c = Rgba::BLACK.fade(0.34 - 0.1 * d);
            bar(l, Rect::new(pic.x, pic.y + d, pic.w, 1.), c);
            bar(l, Rect::new(pic.x + d, pic.y, 1., pic.h), c);
        }
        for x in [14., 134.] {
            put(l, &a::CLIP, x, 95., Rgba::WHITE);
        }
        let r = Rect::new(160., 38., 222., 18.);
        let format = (t.width(Font::Body, now.format) as f32 + 2.).min(110.);
        let base = r.moved(0., 40.);
        let free = r.w - format - 6.;
        let wait = if t.large {
            let r = Rect { y: 36., h: 58., ..r };
            build::told(l, t, r, free, Align::Left, [INK, INK, NOTE], &now, s.title.since).1
        } else {
            t.draw_in(l, Font::Body, r.moved(0., 21.), Align::Left, INK, now.artist);
            t.draw_in(l, Font::Body, Rect { w: free, ..base }, Align::Left, NOTE, now.album_name);
            kit::text(l, t, Font::Title, r, Align::Left, INK, now.title, s.title.since.max(0.001))
        };
        s.title.drawn(wait);
        t.draw_in(l, Font::Body, Rect { x: r.x + r.w - format, w: format, ..base }, Align::Right, NOTE, now.format);
        for i in 0..24 {
            let n = |v: f32| (v * 15. + 0.5) as u16;
            lamps(l, 15. + 13. * i as f32, 218., 11., 15, 3., n(self.level[i]), n(self.peak[i]));
        }
        for (i, v) in s.loud.into_iter().enumerate() {
            lamps(l, 343. + 16. * i as f32, 223., 13., 14, 3., (v.clamp(0., 1.) * 14. + 0.5) as u16, 0);
        }
        let x = 13. + libm::roundf(320. * build::over(&now, None));
        put(l, &a::RIDER, x, 223., Rgba::WHITE);
        if s.motor > 0. {
            let wave = m.model.wave();
            trace(l, Rect::new(275., 108., 107., 34.), &wave[0], s.motor, LIVE);
        } else {
            bar(l, Rect::new(275., 125., 107., 1.), LIVE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_time_stays_in_its_well() {
        for ms in [None, Some(0), Some(599_999), Some(3_600_000), Some(360_000_000), Some(u32::MAX)] {
            let mut l = List::default();
            clock(&mut l, ms);
            assert!(!l.verts.is_empty());
            assert!(l
                .verts
                .iter()
                .all(|v| (155 * 16..=260 * 16).contains(&v.x) && (106 * 16..=145 * 16).contains(&v.y)));
        }
    }

    #[test]
    fn lamp_rows_stay_in_the_strip() {
        for n in [14, 15, 16, 20] {
            for level in 0..=n {
                let mut l = List::default();
                lamps(&mut l, 15., 218., 11., n, 3., level, n);
                assert!(l.verts.iter().all(|v| (218 - 3 * n as i16) * 16 <= v.y && v.y <= 218 * 16));
                if level > 0 {
                    assert!(l.verts[..6]
                        .iter()
                        .all(|v| (a::COLUMN.y * 16..=(a::COLUMN.y + a::COLUMN.h) * 16).contains(&(v.v as u16))));
                }
            }
        }
    }
}
