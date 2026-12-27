// SPDX-License-Identifier: MIT
//! The cassette of the drawer in a recorder, seen from above. The hubs turn with the song, the tape goes from one reel to the
//! other, the key is down while music plays, and a counter counts the turns.
use super::{paint::*, Thing, Tick};
use crate::{
    art::savers as art,
    kit,
    model::{Intents, Now, Playing},
    scene::Moment,
    toy::{
        body::{self, Body, Eye, Hold, Writing, CM, HUBS, ZOOM},
        tape::Tape,
    },
};
use alloc::format;
use ft_draw::{Align, Blend, Font, Mat, Rect, Rgba, Tex};

/// Middle of the cassette on the screen
const AT: (f32, f32) = (196.0, 107.0);
const WELL: Rect = Rect::new(44.0, 6.0, 304.0, 202.0);
const KEYS: (f32, f32, f32) = (355.0, 10.0, 48.0);
const COUNT: (f32, f32) = (226.0, 213.0);
const CLOCK: (f32, f32) = (283.0, 213.0);
const FRAME: f32 = 1.0 / 30.0;
/// Seconds in which one cassette takes the place of another. The well is dark in the middle of that time
const SWAP: f32 = 0.4;

#[derive(Default)]
pub struct Recorder {
    tape: Option<Tape>,
    writing: Option<Writing>,
    /// What stands on the label: song and its length, sum of its name
    song: (u32, u32, u32),
    /// The place of the tape in milliseconds, which goes on evenly between the answers of the player
    place: f64,
    on: bool,
    due: f32,
    minute: u8,
    /// How far another cassette has taken the place of the one before
    swap: f32,
    begun: bool,
}
impl Recorder {
    /// The song has changed: true when the cassette in the well is another one.
    fn load(&mut self, now: &Now, dt: f32) -> bool {
        let sum = now.title.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
        let song = (now.id, now.len_ms, sum);
        let some = now.state != Playing::Nothing;
        let other = some != self.tape.is_some() || some && song != self.song;
        if !core::mem::replace(&mut self.begun, true) {
            self.swap = 1.0;
        } else if other && self.swap > 0.5 {
            // out of the light, and then back into it
            self.swap = 1.0 - self.swap;
        }
        kit::toward(&mut self.swap, 1.0, dt, SWAP);
        if !other || self.swap < 0.5 {
            return false;
        }
        self.song = song;
        self.tape = some.then(|| Tape::new(now.id, now.len_ms));
        self.writing = None;
        self.place = now.ms as f64;
        true
    }
}
impl Thing for Recorder {
    fn step(&mut self, m: &Moment, now: &Tick, _: &mut Intents) -> bool {
        let n = m.model.now();
        // between two songs the key stays down
        let on = matches!(n.state, Playing::Yes | Playing::Loading);
        let swap = self.swap;
        let mut new = self.load(&n, m.dt) | (core::mem::replace(&mut self.on, on) != on);
        new |= core::mem::replace(&mut self.minute, now.date.min) != now.date.min;
        let was = self.place;
        if n.state == Playing::Yes {
            self.place += now.past as f64 * 1000.0;
        }
        // a small difference to the clock of the player is made up for without a jerk
        let off = n.ms as f64 - self.place;
        // until it is dark the old cassette stays as it was
        if self.swap >= 0.5 {
            self.place += if !on || off.abs() > 400.0 { off } else { off * (m.dt as f64 * 1.5).min(1.0) };
        }
        self.due += m.dt;
        let moves = self.place != was || swap != self.swap;
        if new || moves && (self.due >= FRAME - 0.004 || !on || self.swap == 1.0 && swap < 1.0) {
            self.due = 0.0;
            return true;
        }
        false
    }
    fn moving(&self) -> bool {
        self.on || self.swap < 1.0
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 92.0, y: 26.0, reach: 330.0 };
        // the plate is a shade of the colour, not the colour itself: it is large
        let plastic = p.paint.body.mix(Rgba::hex(0xB4AEA6), 0.66);
        // under the shell nothing is to be seen but the dark in the holes of the hubs
        let hidden = if self.tape.is_some() { WELL.inset(12.0) } else { Rect::default() };
        p.wash(&art::RECORDER, -8.0, 0.0, 5, [0.0; 2], plastic, lamp, hidden);
        self.cassette(p);
        // the lamp shines into the well as well
        p.shine(WELL, lamp, (2.0 * self.swap - 1.0).abs());
        self.keys(p, plastic, lamp);
        self.counter(p);
        clock(p, lamp);
        super::flip::strip(p, (14.0, 214.0), 200.0, Rgba::hex(0xDDD6CA), |n| n.artist);
    }
}
impl Recorder {
    fn cassette(&mut self, p: &mut Pen) {
        let turned = |k: usize, t: &Tape| t.angle(k, self.place);
        for (k, (x, y)) in HUBS.into_iter().enumerate() {
            let a = self.tape.as_ref().map_or(0.0, |t| -turned(k, t));
            p.l.turned(&art::SPINDLE, AT.0 + x * CM, AT.1 - y * CM, a, 1.0, Rgba::hex(0xD8D4CC), 1.0);
        }
        let Some(tape) = self.tape else { return };
        // from straight above, 29 points to the centimetre
        let hold = Hold {
            at: [(AT.0 - 200.0) / CM, (120.0 - AT.1) / CM, -27.0 - body::FACE],
            turn: 0.0,
            tip: 0.0,
            side: 0.0,
            glass: 27.0,
            eyes: 0.9,
        };
        let eye = Eye::new(hold.view(), ZOOM[1], 400.0, hold.glass, hold.eyes);
        let mut b = Body::default();
        b.wound(&tape, self.place);
        let (m, t) = (p.m.model, &*p.t);
        let writing = self.writing.get_or_insert_with(|| Writing::new(m, t, &tape));
        p.l.camera(eye.cam);
        b.draw(&eye, &Mat::ONE, [&*writing; 2], p.l, p.t);
    }
    fn keys(&self, p: &mut Pen, plastic: Rgba, lamp: Lamp) {
        let signs = [&art::KEY_PLAY, &art::KEY_STOP, &art::KEY_BACK, &art::KEY_ON];
        let light = p.paint.paper.mix(Rgba::hex(0xCFC8BC), 0.5);
        for (i, sign) in signs.into_iter().enumerate() {
            let (x, y) = (KEYS.0, KEYS.1 + KEYS.2 * i as f32);
            let down = i == 0 && self.on;
            let c = if i == 0 { p.paint.body } else { light };
            p.lit(if down { &art::KEY_DOWN } else { &art::KEY_UP }, x, y, c.mix(plastic, 0.12), lamp);
            let deep = down as u8 as f32;
            let ink = if i == 0 { Rgba::hex(0xF2E6CE).fade(0.9) } else { Rgba::hex(0x2A2524).fade(0.86) };
            p.l.sprite(sign, x + 12.0 + deep, y + 16.0 + deep, ink, 0.0);
        }
    }
    /// Three wheels, one step for two turns of the reel that takes the tape. Each takes the next one along at its 9.
    fn counter(&self, p: &mut Pen) {
        let turns = self.tape.map_or(0.0, |t| (t.turns(1, self.place) - t.turns(1, 0.0)) / 2.0) as f32;
        let mut part = turns % 1.0;
        let mut whole = turns as u32;
        for i in 0..3 {
            let x = COUNT.0 + 31.0 - 14.0 * i as f32;
            let window = Rect::new(x, COUNT.1 + 2.0, 13.0, 18.0);
            p.l.rect(window, Rgba::hex(0x1B1A1C), 0.0);
            p.l.clip(Some(window));
            let up = libm::roundf(part * 16.0);
            for (n, y) in [(whole % 10, -up), (whole % 10 + 1, 16.0 - up)] {
                let r = Rect::new(x, window.y + 2.0 + y, 13.0, 14.0);
                p.text(Font::Body, r, Align::Middle, Rgba::hex(0xD9D2C2), &format!("{}", n % 10));
            }
            p.l.clip(None);
            p.l.stretch(&art::WHEEL, window, Rgba::BLACK, 0.0);
            // the next one moves only while this one goes from 9 to 0
            part = if whole % 10 == 9 { part } else { 0.0 };
            whole /= 10;
        }
    }
}
fn clock(p: &mut Pen, lamp: Lamp) {
    let (x, y) = CLOCK;
    p.lit(&art::LCD, x, y, Rgba::hex(0xB9C6A4), lamp);
    let ink = Rgba::hex(0x161C14).fade(0.94);
    let d = p.date;
    let time = format!("{}:{:02}", d.hour, d.min);
    p.text(Font::Title, Rect::new(x + 6.0, y + 2.0, 50.0, 18.0), Align::Left, ink, &time);
    p.text(Font::Body, Rect::new(x + 54.0, y + 4.0, 49.0, 14.0), Align::Right, ink, &format!("{}. {}", d.month, d.day));
}
impl Pen<'_> {
    /// Lays the light of the lamp over what is drawn already. `much`: 1 is all of it
    fn shine(&mut self, r: Rect, lamp: Lamp, much: f32) {
        let c = |x: f32, y: f32| {
            let c = lamp.at(x, y, Rgba::WHITE).mix(Rgba::BLACK, 1.0 - much);
            Rgba([c.0[0], c.0[1], c.0[2], 255])
        };
        let (n, m) = (6, 4);
        for i in 0..n * m {
            let (x, y) = ((i % n) as f32 * r.w / n as f32 + r.x, (i / n) as f32 * r.h / m as f32 + r.y);
            let (w, h) = (r.w / n as f32, r.h / m as f32);
            let at = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
            self.l.quad(Tex::NONE, Blend::Multiply, at, [(0.0, 0.0); 4], at.map(|q| c(q.0, q.1)), [0.0; 4]);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Model};

    /// The next song: the old cassette goes out of the light with its tape where it was, and the new one comes with its own.
    #[test]
    fn the_reels_belong_to_their_label() {
        let mut demo = Demo::new();
        let mut r = Recorder::default();
        let mut step = |demo: &mut Demo| {
            demo.pass(16);
            let m = Moment { model: &*demo, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
            r.step(&m, &Tick { date: demo.status.date, past: 0.016, quiet: false }, &mut vec![]);
            (r.song.0, r.place, r.swap)
        };
        demo.ms = 60_000;
        let old = step(&mut demo);
        assert!(old.1 > 59_000.0 && old.2 == 1.0);
        (demo.at, demo.ms) = (demo.at + 1, 0);
        let mut dark = 1.0f32;
        for _ in 0..40 {
            let (song, place, swap) = step(&mut demo);
            assert_eq!(song == old.0, swap < 0.5);
            assert_eq!(place > 59_000.0, song == old.0, "{place} at {swap}");
            dark = dark.min((2.0 * swap - 1.0).abs());
        }
        assert!(dark < 0.1 && r.swap == 1.0 && r.song.0 == demo.now().id);
    }
}
