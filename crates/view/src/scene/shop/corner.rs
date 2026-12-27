// SPDX-License-Identifier: MIT
//! The listening corner of the shop: a record player on the counter, the sleeve of the record in its stand, a card with the
//! names. `art/shop/player.py` photographs the parts. The numbers of places here are those of its little world: the spindle is
//! the origin, x runs to the right, y up, z towards the hand.
use super::{bar, card, INK, NOTE, RULE};
use crate::{
    art::{self, shop as a},
    build,
    kit::{self, Print},
    model::{Cover, Now, Playing},
    scene::{crates, Moment, Scene},
    words,
};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use core::{
    f32::consts::{PI, TAU},
    ops::Range,
};
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Tex, Type};
use ft_text::turn;

/// The camera looks down so far that a circle is this much lower than wide; the other: what is left of a height
const UP: f32 = 0.62;
const TALL: f32 = 0.7846;
/// The foot of the spindle on the screen
const ORIGIN: (f32, f32) = (104.0, 166.0);
/// The pictures begin this far left of the screen: room for the step between the eyes
const LEFT: f32 = 8.0;

const PIVOT: [f32; 3] = [88.0, 50.0, -62.0];
/// Directions of the arm, from x towards z: as it was photographed, at rest, over the first and the last groove
const SHOT: f32 = 118.0 * PI / 180.0;
const REST: f32 = 86.5 * PI / 180.0;
const EDGE: f32 = 106.8 * PI / 180.0;
const INNER: f32 = 129.0 * PI / 180.0;
/// How far the needle rises, in points of the screen, and the length of the arm to it
const LIFT: f32 = 7.0;
const REACH: f32 = 115.0;
/// 33 1/3 turns a minute, in radians a second
const SPEED: f32 = 100.0 / 180.0 * TAU;
/// The top of the record, and the radius of its label
const TOP: f32 = 38.9;
const LABEL: f32 = 26.0;

/// Points round a circle, clockwise from the right
const ROUND: [(f32, f32); 24] = {
    const C: [f32; 7] = [1.0, 0.965_925_8, 0.866_025_4, 0.707_106_77, 0.5, 0.258_819_04, 0.0];
    let mut r = [(0.0, 0.0); 24];
    let mut i = 0;
    while i < 6 {
        let (c, s) = (C[i], C[6 - i]);
        r[i] = (c, s);
        r[i + 6] = (-s, c);
        r[i + 12] = (-c, -s);
        r[i + 18] = (s, -c);
        i += 1;
    }
    r
};

/// Where a point of the little world lies on the screen, and how far behind the glass
fn at(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    (ORIGIN.0 + x, ORIGIN.1 + z * UP - y * TALL, 4.25 - 0.04 * (y * UP + z * TALL))
}
/// How far behind the glass a level surface of height `y` lies where it is seen on row `row` of the screen
fn deep(row: f32, y: f32) -> f32 {
    at(0.0, y, (row - ORIGIN.1 + y * TALL) / UP).2
}

/// What the sleeve shows
#[derive(Clone, Copy, PartialEq)]
enum Face {
    /// The large cover
    Large(Tex),
    Small(Tex),
    /// The sleeve it has in the boxes: its paper, and the label of the record in it
    Paper(Rgba, Rgba),
}
impl Face {
    fn of(now: &Now, m: &Moment) -> Option<Face> {
        if now.state == Playing::Nothing {
            return None;
        }
        if now.cover {
            return Some(Face::Large(Tex::COVER));
        }
        Some(match now.album.and_then(|a| m.model.album(a)).map(|a| a.cover) {
            Some(Cover::Here(t)) => Face::Small(t),
            Some(Cover::Coming(Some([p, q]))) => {
                Face::Paper(Rgba([p[0], p[1], p[2], 255]), Rgba([q[0], q[1], q[2], 255]))
            }
            Some(Cover::None { seed }) => paper(seed),
            _ => paper(now.id),
        })
    }
}

fn paper(seed: u32) -> Face {
    let [paper, label] = crates::papers(seed);
    Face::Paper(paper, label)
}

pub struct Corner {
    song: Option<u32>,
    /// The sleeve, the one before it, and how far they have changed over
    face: Option<Face>,
    before: Option<Face>,
    fade: f32,
    /// What is written on them when they are of plain paper
    names: [String; 2],
    /// How far the record has turned, and 0 to 1 how far the motor has come
    turn: f32,
    motor: f32,
    /// Direction of the arm, and 0 to 1 how far it is lifted
    arm: f32,
    lift: f32,
    /// The arm crosses the record instead of following the groove
    crossing: bool,
    /// The light on the grooves follows the tilt a little behind
    light: f32,
    shown: (Playing, u32, Option<&'static crate::words::Words>),
    /// Lines of the title on the card and their letters, kept until there is another one
    title: (u32, Font, Vec<Range<usize>>),
    title_since: f32,
    /// The words of the song lie over the card, which is not drawn then
    pub sings: bool,
}
impl Corner {
    pub fn new() -> Corner {
        Corner {
            song: None,
            face: None,
            before: None,
            fade: 1.0,
            names: Default::default(),
            turn: 0.0,
            motor: 0.0,
            arm: REST,
            lift: 1.0,
            crossing: false,
            light: 0.0,
            shown: (Playing::Nothing, 0, None),
            title: (0, Font::Title, Vec::new()),
            title_since: 0.0,
            sings: false,
        }
    }
}
/// Moves `v` towards `to`, at most `most`
fn towards(v: &mut f32, to: f32, most: f32) -> bool {
    let old = *v;
    *v += (to - old).clamp(-most, most);
    *v != old
}
/// Slow, fast, slow
fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Scene for Corner {
    fn group(&self) -> u16 {
        art::SHOP
    }
    fn step(&mut self, m: &Moment) -> bool {
        let now = m.model.now();
        let (dt, plays) = (m.dt, m.plays());
        let shown = (now.state, now.ms / 1000, Some(m.model.words()));
        let mut moves = core::mem::replace(&mut self.shown, shown) != shown;

        let song = (now.state != Playing::Nothing).then_some(now.id);
        let same = song == self.song;
        // The motor already asks for every picture while the song plays.
        if !same || m.still() || self.sings {
            self.title_since = 0.0;
        } else if plays {
            self.title_since += dt;
        }
        if !same {
            // The first song after the start finds the arm where it belongs
            let first = self.song.is_none() && self.face.is_none() && song.is_some();
            self.song = song;
            self.crossing = !first;
            if first {
                self.arm = groove(&now);
                self.lift = if plays { 0.0 } else { 1.0 };
            }
            moves = true;
        }
        let face = Face::of(&now, m);
        if face != self.face {
            self.change(face, same);
            moves = true;
        }
        let name = if now.album_name.is_empty() { now.title } else { now.album_name };
        if self.names[0] != name {
            self.names[0] = name.to_string();
        }
        moves |= towards(&mut self.fade, 1.0, dt / 0.2);

        moves |= towards(&mut self.motor, if plays { 1.0 } else { 0.0 }, dt / 0.45);
        if self.motor > 0.0 {
            self.turn += SPEED * soft(self.motor) * dt;
            if self.turn > TAU {
                self.turn -= TAU;
            }
            moves = true;
        }

        let goal = if song.is_none() { REST } else { groove(&now) };
        self.crossing |= libm::fabsf(goal - self.arm) > 0.03;
        if self.crossing {
            // up, across, and down again
            if self.lift < 1.0 && goal != self.arm {
                towards(&mut self.lift, 1.0, dt / 0.16);
            } else {
                let far = libm::fabsf(goal - self.arm);
                towards(&mut self.arm, goal, dt * (0.25 + far * 5.0).min(1.8));
                self.crossing = self.arm != goal;
            }
            moves = true;
        } else {
            self.arm = goal;
            moves |= towards(&mut self.lift, if plays { 0.0 } else { 1.0 }, dt / 0.22);
        }

        let light = (m.tilt.0 * 0.9).clamp(-0.7, 0.7);
        if self.face.is_none() {
            // no record, nothing for the light to lie on
            self.light = light;
        } else if libm::fabsf(light - self.light) > 0.02 {
            // a hand is never quite still
            self.light += (light - self.light) * (dt * 8.0).min(1.0);
            moves = true;
        }
        moves
    }

    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let now = m.model.now();
        l.blend(Blend::Solid);
        l.sprite(&a::WALL, -LEFT, 0.0, Rgba::WHITE, 8.0);
        counter(l);
        l.blend(Blend::Alpha);
        match self.face {
            Some(face) => {
                slanted(l, Blend::Alpha, &a::STAND, a::STAND_AT, [4.6, 4.2]);
                self.sleeve(l, t, face);
                slanted(l, Blend::Alpha, &a::LIP, a::LIP_AT, [3.2, 3.5]);
            }
            None => {
                slanted(l, Blend::Alpha, &a::STAND, a::STAND_AT, [4.6, 4.2]);
                slanted(l, Blend::Alpha, &a::LIP, a::LIP_AT, [3.2, 3.5]);
            }
        }
        // The plate lies slanted, the front of the box upright
        let front = 195.0 - a::PLAYER_AT.1;
        let (top, low) = split(&a::PLAYER, front);
        slanted(l, Blend::Alpha, &top, a::PLAYER_AT, [deep(a::PLAYER_AT.1, 29.7), deep(195.0, 29.7)]);
        slanted(l, Blend::Alpha, &low, (a::PLAYER_AT.0, 195.0), [deep(195.0, 29.7), deep(195.0, 29.7) + 0.7]);
        match self.face {
            Some(face) => self.record(l, face),
            None => {
                let y = a::MAT_AT.1;
                slanted(l, Blend::Alpha, &a::MAT, a::MAT_AT, [deep(y, 35.0), deep(y + a::MAT.size().1, 35.0)]);
            }
        }
        let pin = at(0.0, 42.0, 0.0).2;
        l.sprite(&a::PIN, a::PIN_AT.0 - LEFT, a::PIN_AT.1, Rgba::WHITE, pin);
        self.draw_arm(l);
        if !self.sings {
            self.card(m, &now, l, t);
        }
    }
}
/// Where the needle stands at this moment of the song
fn groove(now: &Now) -> f32 {
    let t = if now.len_ms == 0 { 0.0 } else { (now.ms as f32 / now.len_ms as f32).min(1.0) };
    EDGE + (INNER - EDGE) * t
}
/// A picture whose upper and lower edge lie at different depths. `at` counts from the edge of the photographs.
fn slanted(l: &mut List, blend: Blend, s: &Sprite, at: (f32, f32), z: [f32; 2]) {
    let ((w, h), (x, y)) = (s.size(), (at.0 - LEFT, at.1));
    let p = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
    l.quad(s.tex, blend, p, ft_draw::list::texels(s), [Rgba::WHITE; 4], [z[0], z[0], z[1], z[1]]);
}
/// The counter, but not what the record player covers
fn counter(l: &mut List) {
    const TOP: u16 = 93;
    let s = a::COUNTER;
    let (x, y) = ((26, 242), (100, 206));
    for [x0, y0, x1, y1] in [[0, TOP, x.0, y.1], [x.0, TOP, x.1, y.0], [x.1, TOP, s.w, y.1], [0, y.1, s.w, TOP + s.h]] {
        let part = Sprite { x: s.x + x0, y: s.y + y0 - TOP, w: x1 - x0, h: y1 - y0, ..s };
        let (y0, y1) = (y0 as f32, y1 as f32);
        slanted(l, Blend::Solid, &part, (x0 as f32, y0), [deep(y0, 0.0), deep(y1, 0.0)]);
    }
}
/// The upper `rows` of a picture and the rest
fn split(s: &Sprite, rows: f32) -> (Sprite, Sprite) {
    let n = rows as u16 * s.scale as u16;
    (Sprite { h: n, ..*s }, Sprite { y: s.y + n, h: s.h - n, ..*s })
}

impl Corner {
    /// Another picture for the sleeve and the label. One that comes while the last two still change over does not begin anew.
    fn change(&mut self, face: Option<Face>, same: bool) {
        let old = core::mem::replace(&mut self.face, face);
        let large = |f| matches!(f, Some(Face::Large(_)));
        match self.fade {
            _ if old.is_none() => (self.before, self.fade) = (None, 1.0),
            // the large cover of the song whose small one is just coming: the one that goes was moved aside for it
            f if f < 1.0 && same => {
                if large(self.before) && large(face) {
                    self.before = Some(Face::Large(Tex::COVER_OLD));
                }
            }
            f if f < 0.5 && !(large(self.before) && large(face)) => {}
            _ => {
                self.before = if large(old) && large(face) { Some(Face::Large(Tex::COVER_OLD)) } else { old };
                self.names.swap(0, 1);
                self.fade = 0.0;
            }
        }
    }
    /// The sleeve leans in its stand; what the light does to it was photographed on white paper.
    fn sleeve(&self, l: &mut List, t: &mut Type, face: Face) {
        let (w, h) = a::SLEEVE_SHADOW.size();
        let (x, y) = a::SLEEVE_SHADOW_AT;
        l.stretch(&a::SLEEVE_SHADOW, Rect::new(x - LEFT, y, 2.0 * w, 2.0 * h), SHADOW, 5.0);
        let (x0, x1, y0, y1) = (261.0, 379.0, 50.4, 156.0);
        let z = [1.9, 1.9, 4.0, 4.0];
        let p = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
        let mut show = |face: Face, name: &str, c: f32| {
            let (tex, n) = match face {
                Face::Large(tex) => (tex, 256.0),
                Face::Small(tex) => (tex, 128.0),
                Face::Paper(paper, label) => {
                    let r = Rect::new(x0, y0, x1 - x0, y1 - y0);
                    return crates::sleeve(l, t, r, [z[0], z[2]], [paper, label], name, c);
                }
            };
            l.card(tex, p, [(0.0, 0.0), (n, 0.0), (0.0, n), (n, n)], Rgba::WHITE.fade(c), z);
        };
        if self.fade < 1.0 {
            if let Some(old) = self.before {
                show(old, &self.names[1], 1.0);
            }
        }
        show(face, &self.names[0], self.fade);
        l.blend(Blend::Multiply);
        let (light, (x, y)) = (&a::SLEEVE_LIGHT, a::SLEEVE_LIGHT_AT);
        slanted(l, Blend::Multiply, light, (x, y), [1.9, 4.0]);
        l.blend(Blend::Alpha);
        // plain paper has worn edges. On a printed one they would look like a picture that is badly cut out
        if let Face::Paper(..) = face {
            slanted(l, Blend::Alpha, &a::SLEEVE_WEAR, a::SLEEVE_WEAR_AT, [1.9, 4.0]);
        }
    }

    fn record(&self, l: &mut List, face: Face) {
        let (x, y) = a::RECORD_AT;
        let h = a::RECORD.size().1;
        slanted(l, Blend::Alpha, &a::RECORD, (x, y), [deep(y, TOP), deep(y + h, TOP)]);
        let (s, c) = (libm::sinf(self.turn), libm::cosf(self.turn));
        // The grooves are not quite even: that much of the turning can be seen on the black
        level(l, Blend::Alpha, &a::SHEEN, 74.0, (s, c), Rgba([255, 240, 220, 255]).fade(0.5));
        if let (true, Some(old)) = (self.fade < 1.0, self.before) {
            label(l, old, (s, c), 1.0);
        }
        label(l, face, (s, c), self.fade);
        let (s, c) = (libm::sinf(self.light), libm::cosf(self.light));
        let (gx, gy) = (a::GLINT_AT.0 - LEFT - ORIGIN.0, a::GLINT_AT.1 - ORIGIN.1 + TOP * TALL);
        let (w, h) = a::GLINT.size();
        let p = [(gx, gy), (gx + w, gy), (gx, gy + h), (gx + w, gy + h)].map(|p| turned(p, (s, c)));
        l.quad(
            a::GLINT.tex,
            Blend::Add,
            p.map(|p| over(p, TOP).0),
            ft_draw::list::texels(&a::GLINT),
            [Rgba::WHITE; 4],
            p.map(|p| over(p, TOP).1),
        );
        let y = ORIGIN.1 - TOP * TALL - 18.48;
        slanted(
            l,
            Blend::Alpha,
            &a::LABEL_RIM,
            (ORIGIN.0 + LEFT - 28.0, libm::roundf(y)),
            [deep(y, TOP), deep(y + 37.0, TOP)],
        );
    }
    /// One picture of the arm, taken over the middle of the record, is turned about its pivot in the plane it moves in.
    fn draw_arm(&self, l: &mut List) {
        let up = soft(self.lift) * LIFT;
        let (s, c) = (libm::sinf(self.arm - SHOT), libm::cosf(self.arm - SHOT));
        let (px, py, _) = at(PIVOT[0], PIVOT[1], PIVOT[2]);
        // how far along the arm a point of the picture lies, 1 at the needle
        let (ax, az) = (libm::cosf(SHOT) / REACH, libm::sinf(SHOT) / REACH);
        let mut put = |sprite: &Sprite, from: (f32, f32), low: (f32, f32), rise: f32, height: f32, tint: Rgba| {
            let (w, h) = sprite.size();
            let (x, y) = (from.0 - LEFT - px, from.1 - py);
            let p = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|p| {
                let along = p.0 * ax + p.1 / UP * az;
                let q = turned(p, (s, c));
                let world = PIVOT[2] + q.1 / UP;
                ((px + q.0 + low.0 * along, py + q.1 + low.1 * along - rise * along), at(0.0, height, world).2)
            });
            l.quad(sprite.tex, Blend::Alpha, p.map(|p| p.0), ft_draw::list::texels(sprite), [tint; 4], p.map(|p| p.1));
        };
        let far = soft(self.lift);
        put(&a::ARM_SHADOW, a::ARM_SHADOW_AT, (6.0 * far, 2.0 * far), 0.0, TOP, SHADOW.fade(1.0 - 0.35 * far));
        put(&a::ARM, a::ARM_AT, (0.0, 0.0), up, PIVOT[1], Rgba::WHITE);
    }

    /// The title has room for three ordinary lines or two large ones above the rule.
    /// In large letters the end runs on the last line, leaving the names and clock in place.
    fn card(&mut self, m: &Moment, now: &Now, l: &mut List, t: &mut Type) {
        let r = Rect::new(248.0, 161.0, 144.0, 72.0);
        card(l, r);
        let (x, w) = (r.x + 10.0, r.w - 20.0);
        if now.state == Playing::Nothing {
            let words = m.model.words();
            return t.label(l, Font::Body, r, Align::Middle, NOTE, words.not_playing);
        }
        let time = words::time(now.ms);
        let wide = t.width(Font::Body, &time) as f32;
        // Short titles have room for the names as well.
        if t.large && t.width(Font::Title, now.title) as f32 <= 1.7 * w {
            // the time stands at the foot, beside the last name
            let (all, foot) = (Rect::new(x, r.y + 5.0, w, r.h - 10.0), r.y + 52.0);
            let c = [INK, NOTE, NOTE];
            crate::build::told(l, t, all, w - wide - 8.0, Align::Left, c, now, 0.0);
            return t.draw_in(l, Font::Body, Rect::new(x, foot, w, 13.0), Align::Right, INK, &time);
        }
        // two lines of large letters, or three of the ordinary ones
        let of = Print::default().s(now.title).n(t.large as u32).0;
        if self.title.0 != of {
            self.title_since = 0.0;
            // large letters on one line, or on two where there is only one name below them; otherwise ordinary ones
            let most = 1 + (now.artist.is_empty() || now.album_name.is_empty()) as usize;
            let fits = |f: Font, most: usize| {
                let lines = build::even(t, f, now.title, w, most);
                let whole = lines.last().is_none_or(|a| t.width(f, &now.title[a.clone()]) as f32 <= w);
                whole.then_some((of, f, lines))
            };
            let body =
                || fits(Font::Body, 2).unwrap_or_else(|| (of, Font::Body, build::even(t, Font::Body, now.title, w, 3)));
            self.title = fits(Font::Title, most).unwrap_or_else(body);
            if t.large && self.title.1 == Font::Body {
                let lines = if self.title.2.len() == 3 { 2 } else { 1 };
                self.title = (of, Font::SmallTwice, build::even(t, Font::SmallTwice, now.title, w, lines));
            }
        }
        let (_, f, lines) = &self.title;
        // the first line and the height of one, the rule, artist, and album with the time
        let (first, high, rule, artist, foot) = match (*f, lines.len()) {
            (Font::SmallTwice, 2) => (5.0, 20.0, 46.0, None, 51.0),
            (Font::SmallTwice, _) => (10.0, 20.0, 34.0, Some(37.0), 51.0),
            (Font::Body, 3) => (5.0, 13.0, 46.0, None, 51.0),
            (Font::Body, 2) => (6.0, 13.0, 34.0, Some(37.0), 51.0),
            (_, 2) => (6.0, 16.0, 41.0, None, 49.0),
            (Font::Body, _) => (11.0, 13.0, 30.0, Some(35.0), 50.0),
            _ => (9.0, 16.0, 30.0, Some(35.0), 50.0),
        };
        for (i, a) in lines.iter().enumerate() {
            let end = if i + 1 == lines.len() { now.title.len() } else { a.end };
            let at = Rect::new(x, r.y + first + high * i as f32, w, high);
            let s = turn::line(now.title, a.start..end);
            if *f == Font::SmallTwice && i + 1 == lines.len() {
                kit::text(l, t, *f, at, Align::Left, INK, &s, self.title_since);
            } else {
                t.draw_in(l, *f, at, Align::Left, INK, &s);
            }
        }
        let mut row = |t: &mut Type, f, y, w, high, c, s: &str| {
            t.draw_in(l, f, Rect::new(x, r.y + y, w, high), Align::Left, c, s)
        };
        let (one, other) = if now.artist.is_empty() { (now.album_name, "") } else { (now.artist, now.album_name) };
        if let Some(y) = artist {
            row(t, Font::Body, y, w, 13.0, NOTE, one);
        }
        row(t, Font::Body, foot, w - wide - 8.0, 13.0, NOTE, if artist.is_some() { other } else { one });
        t.draw_in(l, Font::Body, Rect::new(x + w - wide, r.y + foot, wide + 1.0, 13.0), Align::Left, INK, &time);
        bar(l, Rect::new(x, r.y + rule, w, 1.0), RULE);
    }
}

/// The label turns with the record: a round piece of the cover, or two colours of paper.
fn label(l: &mut List, face: Face, (s, c): (f32, f32), k: f32) {
    let (tex, middle, r) = match face {
        Face::Paper(paper, label) => {
            level(l, Blend::Alpha, &a::DISC, LABEL, (s, c), label.fade(k));
            level(l, Blend::Alpha, &a::PRINT, LABEL, (s, c), paper.fade(k));
            return;
        }
        // Half of it, so that the points of the picture and of the screen are not too different
        Face::Large(t) => (t, 128.0, 68.0),
        Face::Small(t) => (t, 64.0, 52.0),
    };
    let p = |i: usize| {
        let (x, y) = ROUND[i % 24];
        let q = over((x * LABEL, y * LABEL * UP), TOP);
        (q.0, (middle + (x * c + y * s) * r, middle + (y * c - x * s) * r), q.1)
    };
    let mid = over((0.0, 0.0), TOP);
    for i in (0..24).step_by(2) {
        let (a, b, d) = (p(i), p(i + 1), p(i + 2));
        let m = (middle, middle);
        l.quad(
            tex,
            Blend::Alpha,
            [a.0, b.0, mid.0, d.0],
            [a.1, b.1, m, d.1],
            [Rgba::WHITE.fade(k); 4],
            [a.2, b.2, mid.1, d.2],
        );
    }
}

/// A point of the plane, given on the screen from the spindle, turned about it
fn turned((x, y): (f32, f32), (s, c): (f32, f32)) -> (f32, f32) {
    let z = y / UP;
    (x * c - z * s, (x * s + z * c) * UP)
}
/// The place on the screen and the depth of a point given from the spindle, on a level `y` high
fn over((x, y): (f32, f32), high: f32) -> ((f32, f32), f32) {
    let p = at(x, high, y / UP);
    ((p.0, p.1), p.2)
}
/// A round picture of radius `r` that lies on the record and has turned
fn level(l: &mut List, blend: Blend, s: &Sprite, r: f32, turn: (f32, f32), c: Rgba) {
    let p = [(-r, -r), (r, -r), (-r, r), (r, r)].map(|(x, y)| over(turned((x, y * UP), turn), TOP));
    l.quad(s.tex, blend, p.map(|p| p.0), ft_draw::list::texels(s), [c; 4], p.map(|p| p.1));
}
const SHADOW: Rgba = Rgba([30, 16, 10, 255]);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo::Demo,
        model::{Model, Shelf},
    };

    const SMALL: Face = Face::Small(Tex::EYE);
    const LARGE: Face = Face::Large(Tex::COVER);
    fn going(before: Option<Face>, face: Face, fade: f32) -> Corner {
        Corner { before, face: Some(face), fade, ..Corner::new() }
    }

    /// The small cover of a song comes at once and its large one a moment later: one change, not two.
    #[test]
    fn covers_change_over_once() {
        let old = Face::Large(Tex::COVER_OLD);
        let mut c = going(None, LARGE, 1.0);
        c.change(Some(SMALL), false);
        assert!((c.before, c.fade) == (Some(LARGE), 0.0));
        c.fade = 0.4;
        // the shell has moved the large one that goes aside
        c.change(Some(LARGE), true);
        assert!((c.before, c.face, c.fade) == (Some(old), Some(LARGE), 0.4));
        // the large one after the small one has settled
        let mut c = going(Some(LARGE), SMALL, 1.0);
        c.change(Some(LARGE), true);
        assert!((c.before, c.fade) == (Some(SMALL), 0.0));
        // through many songs quickly: what goes stays until half of it is gone
        let mut c = going(Some(SMALL), paper(1), 0.2);
        c.change(Some(paper(2)), false);
        assert!((c.before, c.face, c.fade) == (Some(SMALL), Some(paper(2)), 0.2));
        // nothing was there
        let mut c = Corner::new();
        c.change(Some(SMALL), false);
        assert!((c.before, c.fade) == (None, 1.0));
    }
    /// What came without a cover is seen in the sleeve it has in the boxes.
    #[test]
    fn the_sleeve_is_the_one_from_the_box() {
        let d = Demo::new();
        let m = Moment { model: &d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut plain = 0;
        for i in 0..d.rows(Shelf::Albums) {
            let Some(Cover::None { seed }) = d.album(i).map(|a| a.cover) else { continue };
            let now = Now { state: Playing::Yes, album: Some(i), ..Now::default() };
            let [a, b] = crates::papers(seed);
            assert!(Face::of(&now, &m) == Some(Face::Paper(a, b)));
            plain += 1;
        }
        assert!(plain > 0);
        // each keeps its own name while they change over
        let mut c = going(None, paper(1), 1.0);
        c.names[0] = "one".into();
        c.change(Some(paper(200)), false);
        assert_eq!((c.fade, &*c.names[1]), (0.0, "one"));
        (c.names[0], c.fade) = ("two".into(), 0.3);
        c.change(Some(paper(400)), false);
        assert_eq!(&*c.names[1], "one");
    }
    /// A word a little too long for large letters does not leave its last one alone on the next line.
    #[test]
    fn names_on_the_card_have_room() {
        let (d, mut t) = (Demo::new(), super::super::tests::letters());
        let m = Moment { model: &d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut lines = |title: &'static str, artist, album_name| {
            let now = Now { state: Playing::Yes, title, artist, album_name, ..Now::default() };
            let mut c = Corner::new();
            c.card(&m, &now, &mut List::default(), &mut t);
            let (_, f, lines) = c.title;
            (f, lines.into_iter().map(|r| &title[r]).collect::<Vec<_>>().join("|"))
        };
        assert_eq!(lines("Lighthousekeeper", "Mira", "Piers"), (Font::Body, "Lighthousekeeper".into()));
        assert_eq!(lines("Night Ferry to the Pier", "", "Piers"), (Font::Title, "Night Ferry|to the Pier".into()));
        assert_eq!(lines("Night Ferry to the Pier", "Mira", "Piers"), (Font::Body, "Night Ferry|to the Pier".into()));
    }
    #[test]
    fn the_last_line_runs_in_large_letters_only_while_playing() {
        let (mut d, mut t) = (Demo::new(), super::super::tests::letters());
        let song = d.queue[d.at].song as usize;
        d.songs[song].name = "The Year the Lighthouse Keeper Learned to Dance".into();
        let mut c = Corner::new();
        let mut frame = |c: &mut Corner, d: &Demo, large| {
            let m = Moment { model: d, dt: 0.1, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            c.step(&m);
            t.large = large;
            c.card(&m, &d.now(), &mut List::default(), &mut t);
        };
        frame(&mut c, &d, false);
        assert_eq!(c.title.1, Font::Body);
        frame(&mut c, &d, true);
        assert_eq!(c.title.1, Font::SmallTwice);
        assert_eq!(c.title.2.len(), 2);
        for _ in 0..20 {
            frame(&mut c, &d, true);
        }
        let at = c.title_since;
        assert!(at > 1.0);
        d.state = Playing::Paused;
        frame(&mut c, &d, true);
        assert_eq!(c.title_since, at);
        d.state = Playing::Yes;
        frame(&mut c, &d, true);
        assert_eq!(c.title_since, at + 0.1);
    }
    /// Every title that fits in two lines of large letters or three of smaller ones is on the card whole.
    #[test]
    fn titles_are_whole() {
        let (mut d, mut t) = (Demo::new(), super::super::tests::letters());
        let mut c = Corner::new();
        let mut three = 0;
        for song in 0..d.songs.len() as u32 {
            let at = d.at;
            d.queue[at].song = song;
            let m = Moment { model: &d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            c.card(&m, &d.now(), &mut List::default(), &mut t);
            let (title, (_, f, lines)) = (d.now().title, &c.title);
            assert!(lines.len() <= if *f == Font::Body { 3 } else { 2 });
            three += (*f == Font::Body) as u32;
            let end = lines.iter().fold(0, |end, r| {
                assert!(title[end..r.start].trim().is_empty(), "{title}");
                r.end
            });
            assert!(title[end..].trim().is_empty(), "{title}");
            let wide = lines.iter().map(|r| t.width(*f, &title[r.clone()])).max().unwrap_or(0);
            // the longest of all is longer than the card
            assert!(wide <= 124 || lines.len() == 3, "{title}");
        }
        assert!(three > 0);
    }
}
