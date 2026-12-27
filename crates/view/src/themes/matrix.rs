// SPDX-License-Identifier: MIT
//! Matrix MD. A magnesium pocket recorder with one last disc still in the slot.
//! The label projects over the disc. Through the cutout the spindle coasts to a stop.
//! The pickup travels with the song. Its display has 24 dot columns driven by the sound.
//! Below, sunk square keys flank the illuminated centre of the knurled jog dial.
//! A segmented time scale and the album index share the same green LCD.
//! In the edit list the track marks change from reserved to playing to heard.
//! The clip remote shows the volume. Matches fill an enlarged version of the display.
//! Sound pages show the channel meters, peak dots and the ten silver slider caps.
//! The rack is a ribbed clamshell with orange latches. No cover gives pixel headphones.
//! A switch click and the short chirp of a piezo transducer accompany the keys.
use crate::{
    art::{self, matrix as a, matrix_snd as snd},
    build::{self, fit, join, label, lay, name, put, Face, Front, Rim, RowShape, Signs, Stage},
    kit::{self, ease},
    model::{Cover, Kind, Now, Playing, Row, Status},
    scene::{crates::Dress, Moment, Scene},
    skin::{at, Feel, KeyKind, Page, Pen, Places, Push, Sign, Theme, Touch},
    words,
};
use alloc::boxed::Box;
use core::ops::Range;
use ft_draw::{Align, Blend, Cmd, Font, List, Rect, Rgba, Type};

/// Set this when everything is finished: from then on the theme can be chosen in the settings.
const READY: bool = true;
pub fn make() -> Option<Box<dyn Theme>> {
    (READY || super::drafts()).then(|| Box::<Matrix>::default() as _)
}

const INK: Rgba = Rgba::hex(0x0f281e);
const NOTE: Rgba = Rgba::hex(0x223b29);
const FAINT: Rgba = Rgba::hex(0x364a2c);
const DORMANT: Rgba = Rgba::hex(0x879f5f);
const RULE: Rgba = Rgba::hex(0xa4bd72);
const LIVE: Rgba = Rgba::hex(0x093b2b);
const LIT: Rgba = Rgba::hex(0xe2ffa7);
const PALE: Rgba = Rgba::hex(0xffffff);

/// How far the pictures of `art/matrix/make.py` reach beyond their things: the same numbers as there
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
    crate_glass: false,
    edge: Rgba::hex(0xD8DBDE),
    shadow: a::SPOT,
    label: a::HOLDER,
    tag: a::HOLDER,
    ink: INK,
    note: NOTE,
    rule: RULE,
};

#[derive(Default)]
pub struct Matrix {
    scene: Above,
    under_sheet: Option<(usize, u32)>,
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
    lay(
        l,
        if down {
            &a::KEY_DOWN
        } else if feel.on || feel.chosen {
            &a::LETTER
        } else {
            &a::KEY
        },
        RIM,
        r,
        if feel.off { Rgba::hex(0xd9dfdd) } else { Rgba::WHITE },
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

// Leave the wider margins on shorter tabs. The arrow needs ten points.
fn tab_area(t: &Type, r: Rect, name: &str) -> Rect {
    let wide = name.strip_suffix(" ▾").is_some_and(|word| t.width(Font::Small, word) > 44);
    let inset = if wide { 3. } else { 5. };
    Rect::new(r.x + inset, 3., r.w - 2. * inset, 22.)
}

#[test]
fn longest_times_and_library_names_fit_in_both_languages() {
    let mut t = Type::new();
    let font = std::format!("{}/../../assets/fonts/small.ftf", env!("CARGO_MANIFEST_DIR"));
    t.add(Font::Small, std::fs::read(font).unwrap()).unwrap();
    let longest = words::time(u32::MAX);
    assert!(t.width(Font::Small, &std::format!("{} / {}", &*longest, &*longest)) <= 158);
    for language in [1, 2] {
        for word in words::words(language).kinds {
            let r = tab_area(&t, at::TABS[1], &std::format!("{word} ▾"));
            assert!(t.width(Font::Small, word) as f32 + 10. <= r.w, "{word}");
        }
    }
}

fn pictogram(kind: Kind) -> &'static ft_draw::Sprite {
    match kind {
        Kind::Song(_) => &a::DOT,
        Kind::Album(_) => &a::K_ALBUM,
        Kind::Artist(_) => &a::K_ARTIST,
        Kind::Folder(_) => &a::K_FOLDER,
        Kind::List(_) => &a::LIST,
        Kind::Genre(_) => &a::GENRE,
        Kind::Stars => &a::STAR_ROW,
        Kind::Recent => &a::RECENT,
    }
}

#[test]
fn every_kind_of_list_has_a_sign_of_its_own() {
    let kinds =
        [Kind::Folder(0), Kind::List(0), Kind::Album(0), Kind::Artist(0), Kind::Genre(0), Kind::Stars, Kind::Recent];
    for (i, kind) in kinds.iter().enumerate() {
        let sign = pictogram(*kind);
        assert_ne!(sign, &a::PLAYS);
        assert!(kinds[..i].iter().all(|other| pictogram(*other) != sign));
        assert!(sign.w <= 16);
    }
    assert_ne!(a::GRIP, a::RESERVE);
}

impl Matrix {
    fn sign(&self, p: &mut Pen, f: Front, (x, y): (f32, f32), c: Rgba) {
        let s = match f {
            Front::Number(n) => return build::number(p, (x, y), c, &n),
            Front::Next => return,
            Front::Plays => &a::PLAYS,
            Front::Heard => &a::TICK,
            Front::Up => &a::UP,
            Front::Kind(kind) => pictogram(kind),
        };
        put(p.list, s, x, y, c);
    }
}

impl Theme for Matrix {
    fn name(&self) -> [&'static str; 2] {
        ["매트릭스 MD", "Matrix MD"]
    }
    fn group(&self) -> u16 {
        art::MATRIX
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
        self.under_sheet = None;
        if matches!(page, Page::Play | Page::Settings) {
            // Put the centre first in the same order as the four edges. A full
            // opaque sheet can then skip those six vertices without a scissor.
            let first = p.list.verts.len() as u32;
            for (x, y, w, h) in
                [(20, 40, 280, 148), (0, 0, 320, 40), (0, 188, 320, 52), (0, 40, 20, 148), (300, 40, 20, 148)]
            {
                let part = ft_draw::Sprite { x: g.x + x, y: g.y + y, w, h, ..*g };
                p.list.sprite(&part, x as f32, y as f32, Rgba::WHITE, 0.);
            }
            if let Some(index) = p.list.cmds.len().checked_sub(1) {
                self.under_sheet = Some((index, first));
            }
        } else {
            p.list.sprite(g, 0., 0., Rgba::WHITE, 0.);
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
            p.list.sprite(s, r.x, 0.0, Rgba::WHITE, 0.0);
        }
        for (i, r) in at::TABS.iter().enumerate() {
            let c = if i == now { PALE } else { NOTE };
            let fonts: &[Font] =
                if i == now { &[Font::Bold, Font::Body, Font::Small] } else { &[Font::Body, Font::Small] };
            let room = tab_area(p.letters, *r, names[i]);
            kit::tab(p.list, p.letters, fonts, room, c, names[i]);
        }
    }
    fn track(&mut self, p: &mut Pen, now: &Now, grab: Option<f32>, star: Feel) {
        let line = at::LINE;
        let Some(t) = build::track(p.letters, now, grab) else {
            let r = Rect::new(line.x, 45.0, line.w, 18.0);
            let f = p.font();
            return label(p, f, r, Align::Left, NOTE, p.words.not_playing);
        };

        let s = if star.on { &a::STAR } else { &a::STAR_OFF };
        put(p.list, s, at::STAR.0, at::STAR.1 + star.down as u32 as f32, if star.on { LIVE } else { NOTE });
        name(p, t.font, t.title, Align::Left, INK, now.title);
        if let Some(r) = t.time {
            label(p, Font::Body, r, Align::Left, NOTE, &t.times);
        }
        for i in 0..46 {
            let x = line.x + 6.0 * i as f32;
            bar(p.list, Rect::new(x, line.y, 5.0, line.h), if x < t.knob { INK } else { RULE });
        }
        for x in t.marks.into_iter().flatten() {
            bar(p.list, Rect::new(x - 1.0, line.y - 2.0, 2.0, 11.0), INK);
        }
        put(p.list, &a::KNOB, t.knob, 62.5, if grab.is_some() { LIT } else { Rgba::WHITE });
        if let Some((r, s)) = t.flag {
            lay(p.list, &a::DARK, RIM, r, Rgba::WHITE);
            label(p, Font::Title, r, Align::Middle, PALE, &s);
        }
    }
    fn transport(&mut self, p: &mut Pen, middle: Sign, feel: [Feel; 3]) {
        for (i, (f, (x, y, _))) in feel.iter().zip(at::BIG).enumerate() {
            let button = match (i, f.down) {
                (1, false) => &a::BIG,
                (1, true) => &a::BIG_DOWN,
                (_, false) => &a::SIDE,
                (_, true) => &a::SIDE_DOWN,
            };
            put(p.list, button, x, y, Rgba::WHITE);
        }
        for (i, (f, (x, y, _))) in feel.iter().zip(at::BIG).enumerate() {
            let sign = match (i, middle) {
                (0, _) => &a::S_PREV,
                (2, _) => &a::S_NEXT,
                (_, Sign::Pause) => &a::S_PAUSE,
                _ => &a::S_PLAY,
            };
            // a triangle looks right a little further to its point
            let x = if sign == &a::S_PLAY { x + 2.0 } else { x };
            put(
                p.list,
                sign,
                x,
                y + if i == 1 {
                    f.down as u32 as f32
                } else if f.down {
                    -2.
                } else {
                    -7.
                },
                if f.off {
                    FAINT
                } else if i == 1 {
                    LIT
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
        let end = p.end.unwrap_or(if buttons.is_some() || p.page == Page::Queue { PLACES.all.x - 6.0 } else { 306.0 });
        bar(p.list, Rect::new(11.0, 53.0, 298.0, 1.0), NOTE);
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

        // A swipe can take the text beyond the glass and onto the metal bezel.
        let swiped = at.x < PLACES.rows[0].x;
        if swiped {
            let mut clip = p.clip.unwrap_or(PLACES.rows[p.large as usize]);
            let left = clip.x.max(10.);
            clip.w = (clip.x + clip.w - left).max(0.);
            clip.x = left;
            p.list.clip(Some(clip));
        }
        let carried = p.page == Page::Queue && feel.down && feel.t > 0.0;
        let r = Rect { h: at.h - 1.0, ..at };
        if carried {
            bar(p.list, r.moved(0., 2.), NOTE.fade(0.5));
        }
        let inverted = feel.chosen && !carried && !feel.down;
        if inverted {
            bar(p.list, r, INK);
        } else if carried || feel.down {
            bar(p.list, r, INK);
            bar(p.list, r.inset(2.), if carried { LIT } else { RULE });
        } else if p.page == Page::Queue {
            // Each programmed track occupies its own slot in the editing display.
            bar(p.list, Rect::new(at.x + 2., at.y + 1., at.w - 4., at.h - 3.), RULE.fade(0.48));
        } else {
            bar(p.list, Rect::new(at.x + 5.0, at.y + at.h - 1.0, at.w - 10.0, 1.0), RULE);
        }
        let reserved = p.page == Page::Queue && row.pushed && !row.playing && !row.past;
        let bounds = if reserved { Rect { x: at.x + 9., w: at.w - 9., ..at } } else { at };
        let x = build::row(p, bounds, row, push, &SHAPE);
        let faint = row.broken || row.past;
        let (c, note) = match (inverted, faint) {
            (true, true) => (RULE, RULE),
            (true, false) => (LIT, LIT),
            (false, true) => (FAINT, FAINT),
            (false, false) => (INK, NOTE),
        };
        if x.front == Front::Plays {
            let (left, y) = x.sign;
            bar(p.list, Rect::new(left - 7., libm::floorf(y) - 7., 14., 14.), if inverted { LIT } else { INK });
            put(p.list, &a::PLAYS, left, y, if inverted { INK } else { LIT });
        } else {
            self.sign(p, x.front, x.sign, note);
        }
        if let Some(at) = x.inside {
            self.sign(p, Front::Kind(row.kind), at, c);
        }
        name(p, x.font, x.name, Align::Left, c, x.text);
        if let Some(r) = x.note {
            label(p, Font::Body, r, Align::Left, note, row.note);
        }
        label(p, x.font, x.tail, Align::Left, note, &x.right);
        if let Some((x, y)) = x.star {
            put(p.list, &a::STAR_ROW, x, y, if inverted { LIT } else { LIVE });
        }
        if let Some(r) = x.next {
            put(p.list, &a::RESERVE, r.x - 5., x.sign.1, c);
            bar(p.list, r, c);
            label(p, Font::Body, r, Align::Middle, if inverted { INK } else { LIT }, p.words.next);
        }
        if let Some((x, y)) = x.grip {
            put(p.list, &a::GRIP, x, y, note);
        }
        if let Some(t) = push {
            let text = if t.feel.on { p.words.pushed } else { p.words.push };
            // 다음에 lies on the row; 넣음 has gone into it
            let r = if t.feel.on {
                lay(p.list, &a::PLATE, RIM, t.at, Rgba::WHITE);
                t.at
            } else {
                cap(p.list, t.at, t.feel)
            };
            let f = fit(p.letters, &[p.font(), Font::Body, Font::Small], r.w - 6.0, text);
            label(p, f, r, Align::Middle, if t.feel.on { LIVE } else { INK }, text);
        }
        if swiped {
            p.list.clip(p.clip);
        } else if !carried {
            join(p.list, from);
        }
    }
    fn letters(&mut self, p: &mut Pen, letters: &[&str], now: Option<usize>, feel: Feel) {
        let (from, r) = (p.list.cmds.len(), PLACES.letters);
        bar(p.list, r, RULE);
        for (i, s) in letters.iter().enumerate() {
            let y = build::strip(r, letters.len(), i);
            let here = now == Some(i);
            if here {
                bar(p.list, Rect::new(r.x, y - 5.0, r.w, 10.0), if feel.down { PALE } else { LIT });
            }
            let line = Rect::new(r.x, y - 5.0, r.w, 10.0);
            label(p, Font::Small, line, Align::Middle, INK, s);
        }
        join(p.list, from);
    }
    fn bubble(&mut self, p: &mut Pen, y: f32, letter: &str, t: f32) {
        let r = build::bubble(PLACES.letters, (34.0, 32.0), y, t);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t));
        label(p, Font::Title, r, Align::Middle, INK.fade(t), letter);
    }
    fn empty(&mut self, p: &mut Pen, text: &str, note: &str) {
        put(p.list, &a::EMPTY, 160.0, 108.0, Rgba::WHITE);
        label(p, Font::Bold, Rect::new(16.0, 152.0, 288.0, 15.0), Align::Middle, INK, text);
        label(p, Font::Small, Rect::new(16.0, 169.0, 288.0, 12.0), Align::Middle, NOTE, note);
    }
    fn mini(&mut self, p: &mut Pen, now: &Now, feel: Feel) {
        if p.page == Page::Search || p.page == Page::Drawer {
            lay(p.list, &a::PLATE, RIM, Rect::new(8.0, 205.0, 259.0, 28.0), Rgba::WHITE);
        }
        if feel.chosen {
            bar(p.list, Rect::new(10.0, 207.0, 256.0, 24.0), LIT);
        }
        let (x, y) = at::MINI_BUTTON;
        put(p.list, if feel.down { &a::ROUND_DOWN } else { &a::ROUND }, x, y, Rgba::WHITE);
        let Some(m) = build::mini(p.letters, now) else {
            put(p.list, &a::M_PLAY, x + 1.0, y, RULE);
            let f = p.font();
            return label(p, f, Rect::new(16.0, 207.0, 240.0, 24.0), Align::Left, NOTE, p.words.not_playing);
        };
        let (s, dx) = if m.plays { (&a::M_PAUSE, 0.0) } else { (&a::M_PLAY, 1.0) };
        put(p.list, s, x + dx, y + feel.down as u32 as f32, LIT);
        let cover = now.album.and_then(|i| p.m.model.album(i)).map_or(Cover::None { seed: now.id }, |a| a.cover);
        sleeve(p.list, cover.into(), m.cover);
        name(p, m.font, m.title, Align::Left, INK, now.title);
        label(p, Font::Body, m.time, Align::Left, NOTE, &m.at);
        bar(p.list, m.line, FAINT);
        bar(p.list, m.full, LIVE);
    }
    fn line(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        if feel.down || feel.on {
            bar(p.list, at, if feel.down { RULE } else { LIT });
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
            (KeyKind::Letter, _) => &a::LETTER,
            _ => &a::KEY,
        };
        lay(p.list, picture, RIM, face, if feel.off { Rgba::hex(0xd9dfdd) } else { Rgba::WHITE });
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
        bar(p.list, at::TYPED.inset(3.0), LIT);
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
        glass(p.list);
        let all = Rect::new(21., 36., 358., 168.);
        let found = p.words.answers(p.m.model.found());
        match rows {
            [] => {
                put(p.list, &a::EMPTY, 200., 94., Rgba::WHITE);
                let status = p.m.model.status();
                let reads = status.searching || status.scan.is_some();
                let typed = p.m.model.typed();
                label(p, Font::Title, Rect::new(30.0, 140.0, 340.0, 20.0), Align::Middle, INK, typed);
                let text = if reads { p.words.reading } else { p.words.no_answer };
                return label(p, Font::Body, Rect::new(30.0, 165.0, 340.0, 16.0), Align::Middle, NOTE, text);
            }
            [(row, _)] => {
                // One match goes onto the paper of the same bare disc.
                p.list.nine(&a::MATCH, Rect::new(24., 50., 154., 146.), PALE, 0.);
                let pic = Rect::new(35., 64., 96., 96.);
                let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
                bar(p.list, Rect::new(30., 59., 106., 126.), INK);
                bar(p.list, Rect::new(32., 61., 102., 122.), Rgba::hex(0xfff5d8));
                for (j, c) in [INK, Rgba::hex(0xed6e30), Rgba::hex(0xeeb042)].into_iter().enumerate() {
                    bar(p.list, Rect::new(pic.x, 162. + 4. * j as f32, 96., 3.), c);
                }
                let id = match row.kind {
                    Kind::Song(i) | Kind::Album(i) | Kind::Artist(i) => i,
                    _ => 0,
                };
                p.list.sprite(&a::PEN, 66., 173., pen_ink(id), 0.);
                sleeve(p.list, face.into(), pic);
                build::alone(p, Rect::new(192., 60., 180., 140.), 0., 17., &rows[0], [INK, LIVE, NOTE]);
            }
            _ => {
                for (i, ((row, hit), at)) in rows.iter().zip(build::found(all, rows.len(), 28.0)).enumerate() {
                    self.answer(p, at, row, hit, chosen == Some(first + i as u32));
                }
            }
        }
        bar(p.list, Rect::new(22., 206., 356., 1.), DORMANT);
        label(p, Font::Body, Rect::new(20.0, 208.0, 360.0, 18.0), Align::Middle, INK, &found);
    }
    fn sheet(&mut self, p: &mut Pen, at: Rect, from: Rect, t: f32) {
        let r = kit::unfold(at, from, t);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE.fade(t * 4.));
        if t >= 1. && r.x <= 16. && r.x + r.w >= 304. && r.y <= 36. && r.y + r.h >= 192. {
            if let Some((index, start)) = self.under_sheet.take() {
                if let Some(Cmd::Tris { first, count, blend: Blend::Solid, tex }) = p.list.cmds.get_mut(index) {
                    if *tex == a::G_PLAY.tex && *first == start && *count == 30 {
                        *first += 6;
                        *count -= 6;
                    }
                }
            }
        }
    }
    fn choice(&mut self, p: &mut Pen, at: Rect, text: &str, feel: Feel) {
        let from = p.list.cmds.len();
        let r = Rect::new(at.x + 2.0, at.y, at.w - 4.0, at.h - 1.0);
        if feel.chosen || feel.down {
            bar(p.list, r, INK);
            bar(p.list, r.inset(1.), if feel.down { RULE } else { LIT });
        }
        if feel.on {
            put(p.list, &a::TICK, at.x + 14.0, at.y + at.h / 2.0, LIVE);
        }
        let f = p.font();
        name(p, f, Rect::new(at.x + 26.0, at.y, at.w - 34.0, at.h - 1.0), Align::Left, ink(feel), text);
        join(p.list, from);
    }
    fn tile(&mut self, p: &mut Pen, picture: Rect, at: Rect, text: &str, feel: Feel) {
        // Include the thumbnail and its backing so adjacent prints can share an order.
        let start = p.list.cmds.len().saturating_sub(2);
        if feel.on {
            let r = picture.inset(-3.);
            for edge in [
                Rect { h: 2., ..r },
                Rect { y: r.y + r.h - 2., h: 2., ..r },
                Rect { w: 2., ..r },
                Rect { x: r.x + r.w - 2., w: 2., ..r },
            ] {
                p.list.rect(edge, INK, 0.);
            }
        }
        if feel.chosen || feel.down {
            p.list.rect(at, if feel.down { RULE } else { LIT }, 0.);
        }
        label(p, Font::Body, at, Align::Middle, INK, text);
        join(p.list, start);
    }
    fn setting(&mut self, p: &mut Pen, at: Rect, text: &str, values: &[&str], now: usize, feel: &[Feel]) {
        let (from, f) = (p.list.cmds.len(), p.font());
        let (r, chosen, all) = build::values(p, at, values, now, feel);
        if chosen {
            bar(p.list, Rect { h: at.h - 1.0, ..at }, LIT);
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
        let r = Rect::new(10.0, 160.0, 380.0, 70.0);
        lay(p.list, &a::PLATE, RIM, r, Rgba::WHITE);
        // the new line comes up from below to the middle
        let up = libm::roundf(4.0 * (1.0 - ease(t)));
        let row = |y: f32, h: f32| Rect::new(r.x + 12.0, r.y + y + up, r.w - 24.0, h);
        if p.large {
            let band = Rect::new(r.x + 5., r.y + 19. + up, r.w - 10., 31.);
            bar(p.list, build::band(p, band, r.w - 24., lines[1]), LIT);
            return build::verse(p, &row, [NOTE, INK], lines, t);
        }
        label(p, Font::Body, row(5.0, 14.0), Align::Middle, NOTE, lines[0]);
        label(p, Font::Body, row(51.0, 14.0), Align::Middle, NOTE.fade(t), lines[2]);
        let (f, one, two) = build::sung(p.letters, r.w - 24.0, lines[1]);
        bar(p.list, Rect::new(r.x + 5., r.y + 19. + up, r.w - 10., 31.), LIT);
        let c = INK.fade(0.4 + 0.6 * t);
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
            let x = r.x + 15.;
            let held = feel[i].chosen || feel[i].down;
            if held {
                bar(p.list, Rect::new(r.x + 1., r.y, 28., 133.), LIT);
            }
            let mid = r.y + 58.;
            for j in -4..=4 {
                let w = if j == 0 { 26. } else { 16. };
                bar(p.list, Rect::new(x - w / 2., mid + 12. * j as f32, w, 1.), if j == 0 { NOTE } else { RULE });
            }
            let y = build::slider(*r, gains[i]);
            bar(p.list, Rect::new(x - 3., mid - 50., 6., 101.), NOTE);
            bar(p.list, Rect::new(x - 2., mid - 49., 4., 99.), RULE);
            bar(p.list, Rect::new(x - 2., mid.min(y), 4., (y - mid).abs() + 1.), INK);
            put(
                p.list,
                &a::FADER,
                x + 0.5,
                y,
                if held {
                    LIT
                } else if on {
                    Rgba::WHITE
                } else {
                    RULE
                },
            );
        }
        for (i, r) in at.iter().enumerate() {
            label(
                p,
                Font::Small,
                Rect::new(r.x, r.y + 116., 30., 14.),
                Align::Middle,
                if on || feel[i].chosen { INK } else { FAINT },
                names[i],
            );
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
        glass(p.list);
        let x = at.x + 26.;
        for (j, points) in [left, right].into_iter().enumerate() {
            let y = at.y + 20. + 31. * j as f32;
            let name = Rect::new(at.x + 7., y - 10., 16., 20.);
            label(p, Font::Bold, name, Align::Middle, INK, ["L", "R"][j]);
            trace(p.list, x, y, points);
            let lit = meter_cells(levels[j], 12);
            for k in 0..12 {
                let h = (4 + k / 3 * 2) as f32;
                let r = Rect::new(x + 278. + 5. * k as f32, y - h / 2., 4., h);
                bar(p.list, r, if k < lit { INK } else { DORMANT });
            }
        }
        let foot = at.y + at.h - 9.;
        for (i, band) in bands.iter().enumerate() {
            column(p.list, &a::COLUMN, x + 14. * i as f32, foot, 6, meter_cells(*band, 19));
        }
        for (i, peak) in peaks.iter().enumerate() {
            let k = meter_cells(*peak, 19);
            if k > meter_cells(bands[i], 19) {
                bar(p.list, Rect::new(x + 14. * i as f32, foot - 6. * k as f32, 12., 2.), LIVE);
            }
        }
        for k in 0..=18 {
            let w = if k % 3 == 0 { 10. } else { 4. };
            bar(p.list, Rect::new(x - 4. - w, foot - 4. - 6. * k as f32, w, 1.), NOTE);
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
impl Matrix {
    /// One of several answers; two or three have room for the cover.
    fn answer(&self, p: &mut Pen, at: Rect, row: &Row, hit: &Option<Range<usize>>, chosen: bool) {
        if chosen {
            let field = Rect { h: at.h - 1., ..at };
            bar(p.list, field, LIT);
            for edge in [
                Rect { h: 2., ..field },
                Rect { y: field.y + field.h - 2., h: 2., ..field },
                Rect { w: 2., ..field },
                Rect { x: field.x + field.w - 2., w: 2., ..field },
            ] {
                bar(p.list, edge, INK);
            }
        }
        let mut x = at.x + 30.0;
        if at.h > 40.0 {
            let side = at.h - 12.0;
            let face = build::cover_of(p, row.kind).unwrap_or(Cover::None { seed: 0 });
            let pic = Rect::new(at.x + 6., at.y + 6., side, side);
            bar(p.list, pic.inset(-2.), NOTE);
            bar(p.list, pic.inset(-1.), PALE);
            sleeve(p.list, face.into(), pic);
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

fn pen_ink(seed: u32) -> Rgba {
    [Rgba::hex(0x294581), Rgba::hex(0x78423b), Rgba::hex(0x443875), Rgba::hex(0x216365)][seed as usize & 3]
}

fn glass(l: &mut List) {
    l.blend(Blend::Solid);
    let mut piece = |x, left, w| {
        let s = ft_draw::Sprite { x: a::GLASS.x + left, w, ..a::GLASS };
        l.sprite(&s, x, 0., PALE, 0.);
    };
    piece(-4., 0, 24);
    for i in 0..9 {
        piece(20. + 40. * i as f32, 24, 40);
    }
    piece(380., 64, 24);
    l.blend(Blend::Alpha);
}

// Use the same pitch for active and dormant cells. Never stretch the last one.
fn column(l: &mut List, src: &ft_draw::Sprite, x: f32, foot: f32, pitch: u16, lit: usize) {
    let on = pitch * lit as u16;
    let off = src.h - on;
    if off != 0 {
        let head = ft_draw::Sprite { h: off, ..*src };
        l.sprite(&head, x, foot - src.h as f32, DORMANT, 0.);
    }
    if on != 0 {
        let tail = ft_draw::Sprite { y: src.y + off, h: on, ..*src };
        l.sprite(&tail, x, foot - on as f32, INK, 0.);
    }
}

fn trace(l: &mut List, x: f32, y: f32, points: &[u8]) {
    if points.iter().all(|v| *v == 128) {
        bar(l, Rect::new(x, y, 270., 1.), DORMANT);
        return;
    }
    let dx = 270. / points.len().saturating_sub(1).max(1) as f32;
    let height = |v: u8| y + (128. - v as f32) * (10. / 128.);
    let uv = (a::BLANK.x as f32 + 2., a::BLANK.y as f32 + 2.);
    for (k, pair) in points.windows(2).enumerate() {
        let quad = segment(x + dx * k as f32, dx, height(pair[0]), height(pair[1]));
        l.quad(a::BLANK.tex, Blend::Alpha, quad, [uv; 4], [INK; 4], [0.; 4]);
    }
}

#[test]
fn flat_trace_is_one_dormant_row() {
    let mut list = List::default();
    trace(&mut list, 38., 50., &[128; 96]);
    assert_eq!(list.verts.len(), 6);
}

// Give a steep trace horizontal thickness as well. Its endpoints stay centred
// on the samples, including the first one after a silent passage.
fn segment(x: f32, dx: f32, a: f32, b: f32) -> [(f32, f32); 4] {
    let skew = ((b - a) * 0.25).clamp(-1., 1.);
    [(x + skew, a - 1.), (x + dx + skew, b - 1.), (x - skew, a + 1.), (x + dx - skew, b + 1.)]
}

#[test]
fn stereo_trace_covers_silence_and_full_scale_edges() {
    for (a, b) in [(0., 0.), (0., 20.), (20., 0.)] {
        let [u, v, w, z] = segment(38., 3., a, b);
        assert_eq!((u.0 + w.0, u.1 + w.1), (76., 2. * a));
        assert_eq!((v.0 + z.0, v.1 + z.1), (82., 2. * b));
        let area = (v.0 - u.0) * (w.1 - u.1) - (v.1 - u.1) * (w.0 - u.0);
        assert!(area >= 2. * (b - a).abs().max(3.));
    }
}

fn meter_cells(v: u8, count: usize) -> usize {
    build::lit(v, count).max(usize::from(v != 0))
}

// A signal below one tenth still lights one cell. Silence lights none.
fn cells(level: f32, count: usize) -> usize {
    libm::ceilf(level.clamp(0., 1.) * count as f32) as usize
}

#[test]
fn tiny_and_silent_signals_have_different_readings() {
    for count in [5, 12, 19] {
        assert_eq!(meter_cells(0, count), 0);
        assert_eq!(meter_cells(1, count), 1);
        assert_eq!(meter_cells(255, count), count);
        assert!((1..=255).all(|v| meter_cells(v - 1, count) <= meter_cells(v, count)));
        assert_eq!(cells(0., count), 0);
        assert_eq!(cells(0.002, count), 1);
        assert_eq!(cells(1., count), count);
        assert_eq!(cells(1.5, count), count);
    }
}

/// The spindle coasts independently of the time readout. The pickup rides the song radius.
#[derive(Default)]
struct Above {
    stage: Stage,
    angle: f32,
    bands: [f32; 24],
}
impl Scene for Above {
    fn group(&self) -> u16 {
        art::MATRIX
    }
    fn rest(&self) -> u32 {
        self.stage.title.rest()
    }
    fn step(&mut self, m: &Moment) -> bool {
        let went = self.stage.step(m);
        let speed = ease(self.stage.motor);
        if speed > 0.0 {
            self.angle = (self.angle + 2.1 * speed * m.dt) % core::f32::consts::TAU;
        }
        let input = if went.plays { m.model.bands() } else { [0.0; 24] };
        let mut moves = went.moves || speed > 0.0;
        for (v, target) in self.bands.iter_mut().zip(input) {
            moves |= build::swing(v, target.clamp(0.0, 1.0), m.dt, 0.04, 0.30);
        }
        moves
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        let progress = build::over(&now, None);
        let s = &mut self.stage;
        let loaded = now.state != Playing::Nothing;
        build::behind(l, &a::WALL, 8.0);
        if loaded {
            let (sin, cos) = libm::sincosf(self.angle);
            // Only the part underneath the window is visible. The sampler clamps
            // to the transparent edge where the corners run past the disc.
            let pts = [(106., 48.), (166., 48.), (106., 192.), (166., 192.)];
            let uv = pts.map(|(x, y)| {
                let (dx, dy) = ((x - 83.) / 1.2, (y - 121.) / 1.2);
                (64. + dx * cos + dy * sin, 64. - dx * sin + dy * cos)
            });
            l.quad(a::DISC, Blend::Alpha, pts, uv, [Rgba::WHITE; 4], [6.; 4]);
        }
        l.sprite(&a::CARTRIDGE, -6., 36., Rgba::WHITE, 4.);
        let pic = Rect::new(9.0, 53.0, 96.0, 96.0);
        if loaded {
            for (face, c) in [(s.before.filter(|_| s.fade < 1.), 1.), (s.face, s.fade)] {
                let Some(face) = face else { continue };
                let uv = match face.whole() {
                    Some(uv) => uv,
                    None => {
                        l.stretch(&a::SLEEVE, pic, Rgba::WHITE.fade(c), 4.);
                        continue;
                    }
                };
                let pts = [(9., 53.), (105., 53.), (9., 149.), (105., 149.)];
                l.quad(uv.0, Blend::Alpha, pts, uv.1, [Rgba::WHITE.fade(c); 4], [4.; 4]);
            }
            l.sprite(&a::PEN, 41., 166., pen_ink(now.album.unwrap_or(now.id)), 4.);
            let x = 121. + 26. * progress;
            l.sprite(&a::PICKUP, x - 9., 114., Rgba::WHITE, 3.);
        } else {
            l.sprite(&a::SHUTTER, 111., 53., Rgba::WHITE, 4.);
            for i in 0..5 {
                l.rect(Rect::new(14., 75. + 14. * i as f32, 85., 1.), RULE, 4.);
            }
        }
        l.sprite(&a::CASE, 150., 26., Rgba::WHITE, 1.);
        l.sprite(&a::REMOTE, -5., 173., Rgba::WHITE, 0.);
        let volume = m.model.status().loud.min(63) as usize;
        for i in 0..10 {
            let top = 207. - (i / 2) as f32;
            let cell = Rect::new(77. + 3. * i as f32, top, 2., 6.);
            bar(l, cell, if i * 63 < volume * 10 { INK } else { RULE });
        }
        let r = Rect::new(196., 49., 170., 18.);
        s.title.hidden();
        if !loaded {
            let w = m.model.words();
            return t.label(l, Font::Body, Rect { h: 100., ..r }, Align::Middle, NOTE, w.not_playing);
        }
        let (lines, wait) = if t.large {
            let r = Rect { y: 47., h: 60., ..r };
            (2, build::told(l, t, r, r.w, Align::Left, [INK, NOTE, NOTE], &now, s.title.since).1)
        } else {
            build::set_title(l, t, Font::Title, r, 18., Align::Left, INK, now.title, s.title.since)
        };
        s.title.drawn(wait);
        let mut y = if lines == 1 { 73. } else { 84. };
        for text in [now.artist, now.album_name] {
            if !text.is_empty() && !t.large {
                t.label(l, Font::Body, Rect { y, h: 14., ..r }, Align::Left, NOTE, text);
                y += 14.;
            }
        }

        // Leave long names the whole line. Where there is room the two pickup
        // channels have their own line of electrodes next to the group names.
        if !t.large && [now.artist, now.album_name].iter().all(|name| t.width(Font::Body, name) <= 108) {
            let top = if lines == 1 { 77. } else { 88. };
            for (i, channel) in ["L", "R"].iter().enumerate() {
                let r = Rect::new(311., top - 3. + 14. * i as f32, 8., 11.);
                t.label(l, Font::Small, r, Align::Left, NOTE, channel);
            }
            for (i, level) in s.loud.iter().enumerate() {
                let y = top + 14. * i as f32;
                let lit = cells(*level, 12);
                for k in 0..12 {
                    let at = Rect::new(320. + 4. * k as f32, y, 3., 5.);
                    bar(l, at, if k < lit { INK } else { DORMANT });
                }
            }
        }
        for i in 0..34 {
            let cell = Rect::new(r.x + 5. * i as f32, 112., 4., 2.);
            bar(l, cell, if (i as f32) < progress * 34. { INK } else { RULE });
        }
        let read = Rect::new(r.x + 12., 115., r.w - 12., 16.);
        match now.state {
            Playing::Yes => put(l, &a::M_PLAY, r.x + 5., 123., INK),
            Playing::Paused => put(l, &a::M_PAUSE, r.x + 5., 123., INK),
            _ => bar(l, Rect::new(r.x, 120., 7., 7.), INK),
        }
        let elapsed = words::time(now.ms);
        let length = words::time(now.len_ms);
        let end = read.x + 8. * elapsed.len() as f32;
        let rest = build::short(format_args!("/ {}", &*length));
        let x = if elapsed.bytes().all(|b| b.is_ascii_digit() || b == b':')
            && end + 6. + (t.width(Font::Body, &rest) as f32) < read.x + read.w
        {
            const DIGITS: [ft_draw::Sprite; 11] =
                [a::D0, a::D1, a::D2, a::D3, a::D4, a::D5, a::D6, a::D7, a::D8, a::D9, a::D10];
            for (i, b) in elapsed.bytes().enumerate() {
                l.sprite(&DIGITS[(b - b'0') as usize], read.x + 8. * i as f32, 117., INK, 0.);
            }
            let tail = Rect { x: end + 4., w: read.x + read.w - end - 4., ..read };
            t.label(l, Font::Body, tail, Align::Left, INK, &rest);
            end - read.x + 10. + t.width(Font::Body, &rest) as f32
        } else {
            let time = build::short(format_args!("{} / {}", &*elapsed, &*length));
            let f = fit(t, &[Font::Body, Font::Small], read.w, &time);
            t.label(l, f, read, Align::Left, INK, &time);
            t.width(f, &time) as f32 + 6.
        };
        if t.width(Font::Small, now.format) as f32 + 2. <= read.w - x {
            t.label(l, Font::Small, read, Align::Right, NOTE, now.format);
        }
        for (i, v) in self.bands.iter().enumerate() {
            let x = r.x + 7. * i as f32;
            column(l, &a::BAND, x, 155., 4, cells(*v, 5));
        }
    }
}

#[test]
fn repeated_stops_leave_the_disc_and_all_electrodes_at_rest() {
    let mut demo = crate::demo::Demo::new();
    let mut above = Above::default();
    let mut time = 0.;
    let mut step = |above: &mut Above, demo: &crate::demo::Demo| {
        time += 0.016;
        above.step(&Moment { model: demo, dt: 0.016, time, tilt: (0., 0.), depth: 0. })
    };
    for i in 0..60 {
        demo.state = Playing::Yes;
        demo.settings[crate::Setting::Motion as usize] = 1;
        let start = above.angle;
        for _ in 0..32 {
            step(&mut above, &demo);
        }
        assert_ne!(start, above.angle);
        if i % 2 == 0 {
            demo.state = Playing::Paused;
        } else {
            demo.settings[crate::Setting::Motion as usize] = 0;
        }
        for _ in 0..90 {
            step(&mut above, &demo);
        }
        let stopped = above.angle;
        for _ in 0..60 {
            assert!(!step(&mut above, &demo));
        }
        assert_eq!(above.angle, stopped);
        assert_eq!(above.bands, [0.; 24]);
        assert_eq!(above.stage.loud, [0.; 2]);
    }
}
