// SPDX-License-Identifier: MIT
//! A record player seen from above. The label is the cover and turns 33 1/3 times a minute; the needle stands where the song is.
//! 30 pictures a second while music plays; otherwise the arm is lifted and all of it rests.
use super::{paint::*, Thing, Tick};
use crate::{
    art::savers as art,
    model::{Intents, Now, Playing},
    scene::Moment,
};
use alloc::format;
use ft_draw::{list::texels, mat::sin_cos, Align, Blend, Font, Rect, Rgba, Sprite, Tex};
use ft_text::turn;

/// Axle of the record, axle of the arm, on the screen
const AT: (f32, f32) = (130.0, 102.0);
const BASE: (f32, f32) = (326.0, 30.0);
/// From the axle of the arm to the needle
const ARM: f32 = 215.0;
/// The groove from the first to the last note, and beside the record
const GROOVE: (f32, f32) = (141.0, 63.0);
const BESIDE: f32 = 172.0;
/// Radians in a second
const SPEED: f32 = core::f32::consts::TAU * 100.0 / 3.0 / 60.0;
const FRAME: f32 = 1.0 / 30.0;

#[derive(Default)]
pub struct Record {
    /// How far the platter has turned
    turn: f32,
    /// 0 stands, 1 full speed
    speed: f32,
    /// Radius at which the needle stands, and how far it is lifted, 1 to 0
    needle: f32,
    up: f32,
    /// All of it stands where it belongs
    still: bool,
    /// Something has moved since the picture was made, and the time since then
    moved: bool,
    due: f32,
    begun: bool,
    minute: u8,
}
/// Goes to `to`, at most `by`
fn near(v: f32, to: f32, by: f32) -> f32 {
    v + (to - v).clamp(-by, by)
}
impl Thing for Record {
    fn step(&mut self, m: &Moment, now: &Tick, _: &mut Intents) -> bool {
        let n = m.model.now();
        // between two songs the platter turns on
        let on = matches!(n.state, Playing::Yes | Playing::Loading);
        let part = if n.len_ms > 0 { (n.ms as f32 / n.len_ms as f32).min(1.0) } else { 0.0 };
        let to = if n.state == Playing::Nothing { BESIDE } else { GROOVE.0 + (GROOVE.1 - GROOVE.0) * part };
        if !core::mem::replace(&mut self.begun, true) {
            (self.speed, self.needle, self.up) = (on as u8 as f32, to, !on as u8 as f32);
        }
        let was = (self.speed, self.needle, self.up);
        // a new song: the arm goes up, over, down. A song that runs moves it by less than it can be seen to jump.
        let far = (self.needle - to).abs() > 1.0;
        self.up = near(self.up, (!on || far) as u8 as f32, m.dt / 0.3);
        if !far {
            self.needle = to;
        } else if self.up >= 1.0 {
            self.needle = near(self.needle, to, m.dt * 90.0);
        }
        self.speed = near(self.speed, on as u8 as f32, m.dt / 0.7);
        self.turn = (self.turn + self.speed * SPEED * m.dt) % core::f32::consts::TAU;
        self.still = self.speed == 0.0 && !on && !far && self.up == 1.0;
        self.due += m.dt;
        let minute = core::mem::replace(&mut self.minute, now.date.min) != now.date.min;
        self.moved |= self.speed > 0.0 || was != (self.speed, self.needle, self.up);
        // the last step before the rest is shown as well
        if minute || self.moved && (self.due >= FRAME - 0.004 || self.still) {
            (self.moved, self.due) = (false, 0.0);
            return true;
        }
        false
    }
    fn moving(&self) -> bool {
        !self.still
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 60.0, y: 30.0, reach: 330.0 };
        let deck = p.paint.wood.mix(p.paint.body, 0.12);
        p.wash(&art::DECK, -8.0, 0.0, 5, [3.0; 2], deck, lamp, Rect::default());
        self.disc(p);
        fittings(p, lamp);
        song(p, lamp);
        self.arm(p, lamp);
    }
}
impl Record {
    fn disc(&self, p: &mut Pen) {
        // no record lies quite flat: its sheen sways a little with every turn
        let a = 0.022 * sin_cos(self.turn).0;
        let s = &art::RECORD;
        let r = s.h as f32 / 2.0;
        let uv = texels(s);
        // light of the lamp at its corners; where the halves meet both have the same
        let (warm, above, below, cool) =
            (Rgba::hex(0xFFEACE), Rgba::hex(0xDCCCC4), Rgba::hex(0xB8ACBC), Rgba::hex(0x948EB0));
        for (turned, c) in [(0.0, [warm, above, above, below]), (core::f32::consts::PI, [cool, below, below, above])] {
            let half = Turn::new(AT, a + turned);
            let at = [(-r, -r), (0.0, -r), (-r, r), (0.0, r)].map(|q| half.at(q));
            p.l.quad(s.tex, Blend::Alpha, at, uv, c, [0.0; 4]);
        }
        p.covers(|p, tex, seen| self.label(p, tex, seen));
        p.l.sprite(&art::RING, AT.0 - 54.0, AT.1 - 54.0, Rgba::WHITE, 0.0);
    }
    /// The turning paper in the middle, a fan of 24 pieces
    fn label(&self, p: &mut Pen, cover: Option<Tex>, seen: f32) {
        // of the cover twice the size of the label, so that every point is the middle of four
        let (s, half, c) = match cover {
            Some(tex) => (Sprite { tex, ..COVER }, 100.0, Rgba::hex(0xF4E4D0)),
            None => (art::LABEL, 50.0, p.paint.body.mix(Rgba::WHITE, 0.25)),
        };
        let (c, blend) = if seen < 1.0 { (c.fade(seen), Blend::Alpha) } else { (c, Blend::Solid) };
        let mid = (s.x as f32 + s.w as f32 / 2.0, s.y as f32 + s.h as f32 / 2.0);
        let turn = Turn::new(AT, self.turn);
        let rim = |i: usize| {
            let (y, x) = sin_cos(i as f32 * core::f32::consts::TAU / 24.0);
            (turn.at((x * 51.0, y * 51.0)), (mid.0 + x * half, mid.1 + y * half))
        };
        let mut a = rim(0);
        for i in 0..12 {
            let (b, d) = (rim(i * 2 + 1), rim(i * 2 + 2));
            p.l.quad(s.tex, blend, [a.0, b.0, AT, d.0], [a.1, b.1, mid, d.1], [c; 4], [0.0; 4]);
            a = d;
        }
    }
    fn arm(&self, p: &mut Pen, lamp: Lamp) {
        let a = angle(self.needle);
        let high = 3.0 + 5.0 * self.up;
        let head = p.paint.body.mix(Rgba::WHITE, 0.15);
        let parts = [(&art::ARM, (22.0, 48.0), Rgba::hex(0xFFF0DC)), (&art::HEAD, (13.0, -186.0), head)];
        for (s, axle, _) in parts {
            swing(p, s, (BASE.0 + high * 0.8, BASE.1 + high * 1.3), axle, a, [Rgba([14, 8, 14, 105]); 2], 0.0);
        }
        for (s, axle, c) in parts {
            swing(p, s, BASE, axle, a, [c, lamp.at(200.0, 200.0, c).mix(c, 0.5)], -1.0);
        }
    }
}
/// The angle of the arm, 0 being straight down, with the needle at this distance from the axle of the record. Of the triangle
/// axle, axle, needle all three sides are known.
fn angle(r: f32) -> f32 {
    let (dx, dy) = (AT.0 - BASE.0, AT.1 - BASE.1);
    let d2 = dx * dx + dy * dy;
    let cos = (d2 + ARM * ARM - r * r) / (2.0 * ARM * libm::sqrtf(d2));
    // from "down" to the axle of the record, then back outwards
    libm::atan2f(-dx, dy) - libm::acosf(cos.clamp(-1.0, 1.0))
}
/// Turns places round a point of the screen
struct Turn {
    at: (f32, f32),
    sin: f32,
    cos: f32,
}
impl Turn {
    fn new(at: (f32, f32), a: f32) -> Turn {
        let (sin, cos) = sin_cos(a);
        Turn { at, sin, cos }
    }
    fn at(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.at.0 + x * self.cos - y * self.sin, self.at.1 + x * self.sin + y * self.cos)
    }
}
/// A picture turned round `axle`, a place in it, which lies at `at`. Colours above and below.
fn swing(p: &mut Pen, s: &Sprite, at: (f32, f32), axle: (f32, f32), a: f32, c: [Rgba; 2], z: f32) {
    let t = Turn::new(at, a);
    let (l, u, r, b) = (-axle.0, -axle.1, s.w as f32 - axle.0, s.h as f32 - axle.1);
    let at = [(l, u), (r, u), (l, b), (r, b)].map(|q| t.at(q));
    p.l.quad(s.tex, Blend::Alpha, at, texels(s), [c[0], c[0], c[1], c[1]], [z; 4]);
}
/// What is screwed to the plate
fn fittings(p: &mut Pen, lamp: Lamp) {
    let metal = Rgba::hex(0xF4E6D6);
    p.lit(&art::BASE, BASE.0 - 33.0, BASE.1 - 31.0, metal, lamp);
    p.lit(&art::POST, 293.0, 88.0, metal, lamp);
    let (x, y) = (361.0, 90.0);
    p.lit(&art::SWITCH, x, y, metal, lamp);
    for (s, y) in [("45", y - 12.0), ("33", y + 31.0)] {
        p.text(Font::Small, Rect::new(x - 4.0, y, 30.0, 11.0), Align::Middle, Rgba::hex(0xEADFC8).fade(0.8), s);
    }
}
/// Room for words on the slip: "nothing is playing" is one line
const WIDE: f32 = 100.0;
fn title<'n>(p: &Pen, now: &Now<'n>) -> &'n str {
    if now.title.is_empty() {
        p.words.not_playing
    } else {
        now.title
    }
}
/// A slip of paper with the song at the edge of the player
fn song(p: &mut Pen, lamp: Lamp) {
    let lines = |p: &Pen, s: &str| ft_text::wrap::title(s, &|c| p.t.letter(Font::Bold, c), WIDE as i32, 2);
    let more = p.between(|p, n| (lines(p, title(p, n)).len() > 1) as u8 as f32 * 9.0);
    let more = libm::roundf(more);
    let r = Rect::new(281.0, 158.0 - more, WIDE + 14.0, 66.0 + more);
    p.shadow(Rect::new(r.x - 6.0, r.y - 3.0, r.w + 18.0, r.h + 16.0), 0.5, 2.0);
    let paper = p.paint.paper.mix(lamp.at(r.x, r.y, Rgba::WHITE), 0.30);
    p.l.nine(&art::CARD, r, paper, 0.0);
    let (ink, note) = (p.paint.ink, p.paint.note);
    p.written(|p, now, seen| {
        let mut y = r.y + 7.0;
        let title = title(p, now);
        for line in lines(p, title) {
            p.text(
                Font::Bold,
                Rect::new(r.x + 7.0, y, WIDE, 14.0),
                Align::Left,
                ink.fade(seen),
                &turn::line(title, line),
            );
            y += 15.0;
        }
        p.text(Font::Body, Rect::new(r.x + 7.0, y + 2.0, WIDE, 14.0), Align::Left, note.fade(seen), now.artist);
    });
    let time = format!("{}:{:02}", p.date.hour, p.date.min);
    p.text(Font::Small, Rect::new(r.x + 7.0, r.y + r.h - 15.0, WIDE, 11.0), Align::Right, note, &time);
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;

    /// The last song is over: the arm goes up and out in one movement, though the console is told when it may rest.
    #[test]
    fn the_arm_goes_back_in_one_movement() {
        for state in [Playing::Paused, Playing::Nothing] {
            let mut demo = Demo::new();
            demo.ms = demo.songs[demo.queue[demo.at].song as usize].ms - 500;
            let mut r = Record::default();
            let step = |r: &mut Record, demo: &Demo| {
                let was = r.needle;
                let ms = if r.moving() { 16 } else { 975 };
                let now = Tick { date: demo.status.date, past: ms as f32 / 1000.0, quiet: false };
                let dt = (ms as f32 / 1000.0).min(0.1);
                let m = Moment { model: demo, dt, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
                r.step(&m, &now, &mut alloc::vec![]);
                ((r.needle - was).abs(), ms)
            };
            step(&mut r, &demo);
            assert!((r.needle - GROOVE.1).abs() < 1.0);
            (demo.state, demo.ms) = (state, 0);
            let (mut passed, mut way) = (0, 0.0);
            while r.moving() || passed == 0 {
                let (by, ms) = step(&mut r, &demo);
                assert!(by < 2.0, "{state:?}: the needle jumps by {by} after {passed} ms");
                (passed, way) = (passed + ms, way + by);
                assert!(passed < 4000, "{state:?}: no end");
            }
            assert!(way > 70.0 && r.up == 1.0, "{state:?}: {way}");
            assert_eq!(step(&mut r, &demo).0, 0.0);
        }
    }
}
