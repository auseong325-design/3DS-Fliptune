// SPDX-License-Identifier: GPL-3.0-only
//! The upper screen: the cassette, or a CD, on its case. As much tape lies on its reels as there are songs on this side, and they
//! turn while it plays.
use crate::{
    art::mix as art,
    kit::{self, Pen, Side},
};
use alloc::string::String;
use ft_draw::{Font, Mat, Rgba};
use ft_drawer::tape::Kind;
use ft_text::turn;
use ft_view::toy::{
    body::{self, Body, Reel, Writing, MAT},
    room::{self, Hold, Spring, STEP},
    tape::Tape,
};

/// Points to the centimetre, and where the middle of the cassette lies
const CM: f32 = 25.0;
const AT: (f32, f32) = (244.0, 134.0);
const CASE: (f32, f32) = (10.0, 24.0);
const CD_CASE: (f32, f32) = (16.0, 25.0);
const CD: (f32, f32) = (186.0, 22.0);
/// So wide is what may be written on the part of the case that is seen
const NAME: f32 = 78.0;
const FAR: f32 = room::ZOOM[0] / CM;
const HOLD: Hold = Hold {
    at: [(AT.0 - 200.0) / CM, (120.0 - AT.1) / CM, -FAR - body::FACE],
    turn: 0.055,
    tip: 0.0,
    side: 0.0,
    glass: FAR + 0.8,
    eyes: 0.9,
};
/// Seconds to turn it over, and to bring another one up from the desk below
const TURNS: f32 = 0.5;
const COMES: f32 = 0.26;

/// What is to be seen
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub title: String,
    /// In red beside it: the day
    pub date: String,
    /// On the paper in the case
    pub to: String,
    pub kind: Kind,
    pub color: u8,
    pub side_b: bool,
    /// How many songs there are on both sides, and how many seconds they last
    pub songs: usize,
    pub whole: u32,
    /// Milliseconds of this side, and how much of it has been heard
    pub long: u32,
    pub at: u32,
}
#[derive(Default)]
pub struct Deck {
    shown: Shown,
    /// Tape on both reels as it is seen, in ms
    long: f32,
    at: f32,
    /// 0 to 1 while it is turned over; `after`: the other side is up already
    turn: Option<(f32, Shown)>,
    /// 1: still below the screen
    low: f32,
    jolt: Spring,
    writing: Option<Writing>,
    /// Something else lies there than was drawn last.
    other: bool,
    drawn: (f32, f32),
}
impl Deck {
    /// Another tape comes up from the lower screen.
    pub fn bring(&mut self, s: Shown) {
        (self.long, self.at) = (s.long as f32, s.at as f32);
        (self.shown, self.turn, self.low, self.writing, self.other) = (s, None, 1.0, None, true);
    }
    /// The motor stops at the end of the side.
    pub fn stop(&mut self) {
        self.jolt.v = 1.1;
    }
    pub fn turns(&self) -> bool {
        self.turn.is_some()
    }
    /// True when it has to be drawn.
    pub fn step(&mut self, dt: f32, s: Shown) -> bool {
        let mut moves = kit::toward(&mut self.low, 0.0, dt, COMES);
        if let Some((t, new)) = &mut self.turn {
            let was = *t;
            *t += dt / TURNS;
            *new = s.clone();
            if was < 0.5 && *t >= 0.5 {
                self.wear(s, true);
            } else if *t >= 1.0 {
                self.turn = None;
            }
            moves = true;
        } else if s.side_b != self.shown.side_b && s.kind != Kind::Cd80 && self.shown.kind != Kind::Cd80 {
            self.turn = Some((0.0, s));
            moves = true;
        } else {
            self.wear(s, false);
        }
        let (long, at) = (self.shown.long as f32, self.shown.at as f32);
        // songs that come and go wind the tape on and off; what plays moves by itself
        let near = 1.0 - libm::expf(-9.0 * dt);
        self.long = if (long - self.long).abs() < 400.0 { long } else { self.long + (long - self.long) * near };
        self.at = if (at - self.at).abs() < 1500.0 { at } else { self.at + (at - self.at) * near };
        if self.jolt.at != 0.0 || self.jolt.v != 0.0 {
            (0..(dt / STEP + 0.5) as u32).for_each(|_| self.jolt.step(0.0, 900.0, 34.0));
            if self.jolt.at.abs() < 0.002 && self.jolt.v.abs() < 0.02 {
                self.jolt = Spring::default();
            }
            moves = true;
        }
        let new = (self.long, self.at);
        moves | (core::mem::replace(&mut self.drawn, new) != new) | self.other
    }
    fn wear(&mut self, s: Shown, at_once: bool) {
        let o = &self.shown;
        if (&s.title, &s.date, s.kind, s.color) != (&o.title, &o.date, o.kind, o.color) {
            (self.writing, self.other) = (None, true);
        }
        if at_once {
            (self.long, self.at) = (s.long as f32, s.at as f32);
        }
        self.shown = s;
    }
    pub fn draw(&mut self, p: &mut Pen) {
        self.other = false;
        kit::mat(p, Side::Top);
        let low = kit::ease(1.0 - self.low);
        let down = libm::roundf((1.0 - low) * 11.0 * CM);
        self.case(p, down);
        if self.shown.kind == Kind::Cd80 {
            return self.cd(p, down);
        }
        let minutes = if self.shown.kind == Kind::C60 { 60 } else { 90 };
        let writing =
            &self.writing.get_or_insert_with(|| Writing::of(p.t, &self.shown.title, self.shown.date.clone(), minutes));
        let eye = body::upper(&HOLD);
        let t = self.turn.as_ref().map_or(0.0, |t| t.0);
        // seen from the edge halfway: there the other side takes its place, and what is written on it is never mirrored
        let half = room::smooth(t);
        let angle = (if t < 0.5 { half } else { half - 1.0 }) * core::f32::consts::PI;
        let (up, _) = ft_draw::mat::sin_cos(half * core::f32::consts::PI);
        let at = Mat::moved(self.jolt.at * 0.4, (low - 1.0) * 11.0, 2.6 * up) * Mat::turn_y(-angle);
        p.l.camera(eye.cam);
        body::shadow(p.l, &eye, &at, -MAT, 2.6 * up, 0.62 * (1.0 - 0.5 * up));
        let tape = Tape::side(minutes, (self.long as u32).min(minutes as u32 * 30_000));
        let ms = (self.at as f64).min(self.long as f64);
        let reel = |i| Reel { at: (0.0, -body::PLAY), angle: tape.angle(i, ms), radius: tape.radius(i, ms) as f32 };
        Body { reels: [reel(0), reel(1)], ..Body::default() }.draw(&eye, &at, [&**writing; 2], p.l, p.t);
        // the other print on its label: every colour has its own, and every side its letter
        p.l.look(&body::look(&eye, body::PLASTIC));
        let band = [None, Some(art::BAND1), Some(art::BAND2), Some(art::BAND3)][self.shown.color as usize % 4];
        for m in band.into_iter().chain(self.shown.side_b.then_some(art::LETTER_B)) {
            p.l.mesh(m, 0, art::LABELS, &at, Rgba::WHITE);
        }
    }
    /// What it lies on, with the name of the one who gets it
    fn case(&self, p: &mut Pen, down: f32) {
        let cd = self.shown.kind == Kind::Cd80;
        let ((x, y), s) = if cd { (CD_CASE, &art::CD_CASE) } else { (CASE, &art::CASE) };
        let y = y + down;
        kit::shadow(p, ft_draw::Rect::new(x, y, s.w as f32, s.h as f32), 2.0);
        p.l.sprite(s, x, y, Rgba::WHITE, 0.0);
        let bands = match cd {
            true => [&art::CD_BAND1, &art::CD_BAND2, &art::CD_BAND3],
            false => [&art::CASE_BAND1, &art::CASE_BAND2, &art::CASE_BAND3],
        };
        if let Some(b) = (self.shown.color as usize % 4).checked_sub(1) {
            p.l.sprite(bands[b], x, y + 17.0, Rgba::WHITE, 0.0);
        }
        // what is read from the right begins beside the cassette, where the shorter ends of the others may lie at it
        let name = |p: &Pen, s: &str| if p.from_right() || turn::from_right(s) { NAME - 10.0 } else { NAME };
        let room = name(p, &self.shown.to) + if cd { 50.0 } else { 0.0 };
        p.hand_on((x + 31.0, y + 58.0), 0.0, room, kit::BLUE, &self.shown.to);
        // how much is on it, in pencil
        let n = self.shown.songs;
        if n > 0 {
            let songs = p.words.songs_short(n as u32);
            let y = y + s.h as f32 - 60.0;
            let room = name(p, &songs);
            p.hand_on((x + 31.0, y), 0.0, room, kit::PENCIL, &songs);
            if self.shown.whole > 0 {
                p.hand_on((x + 31.0, y + 22.0), 0.0, room, kit::PENCIL, &super::inlay::clock(self.shown.whole));
            }
        }
    }
    fn cd(&self, p: &mut Pen, down: f32) {
        let (x, y) = (CD.0, CD.1 + down);
        p.l.sprite(&art::CD, x, y, Rgba::WHITE, 0.0);
        let mid = |p: &Pen, s: &str, room: f32| x + 100.0 - ((p.t.width(Font::Pen, s) as f32).min(room)) / 2.0;
        let at = mid(p, &self.shown.title, 132.0);
        p.hand((at, y + 35.0), 0.0, 132.0, kit::BLUE, &self.shown.title);
        let at = mid(p, &self.shown.date, 110.0);
        p.hand((at, y + 135.0), 0.0, 110.0, kit::RED, &self.shown.date);
    }
}
