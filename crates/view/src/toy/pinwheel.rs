// SPDX-License-Identifier: MIT
//! The paper pinwheel. Rules and movement: `crates/toys/src/pinwheel.rs`. Shapes and colours: art/pinwheel.
//! It lies on its stick, the wheel free above the mat. The lower screen shows the wheel, the upper one all of it with its stick.
use super::{
    bar::{self, CREAM},
    room::{self, Hold, Spring, METAL, PAINT, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{pinwheel as art, pinwheel_snd as snd},
    model::{EAR_GAIN, EAR_RATE},
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, format, vec::Vec};
use ft_draw::{mat::sin_cos, Align, Blend, Font, List, Look, Mat, Rect, Rgba, Sprite, Tex, Type};
use ft_toys::{
    body::Motion,
    pinwheel::{Pinwheel, COUNT, EAR, OTHER},
    Event, Sound,
};

/// Measures in cm, as in art/pinwheel/make.py: the wheel, the middle of the stick, half of the pictures of the shadows
const RADIUS: f32 = 5.3;
const STICK: (f32, f32) = (1.17, -5.54);
const HALF: f32 = 6.2;
const HALF_STICK: (f32, f32) = (2.23, 6.96);
const HALF_STRAW: (f32, f32) = (1.08, 6.96);
/// Where the stick lies that is not in use, how far it is turned, and where a finger finds it on the lower screen
const ASIDE: ([f32; 2], f32) = ([7.4, -2.8], 0.10);
const FIND: (f32, f32) = (272.0, 138.0);
/// Where a wheel goes to and another one comes from
const WAY: [f32; 3] = [3.5, 13.0, 4.0];
/// Print on thin card shines less than plastic, and light comes through it.
const PAPER: Look = Look { around: [0.52, 0.53, 0.51], shine: 0.22, power: 16.0, mirror: 0.25, facing: 0.0, ..PLASTIC };
/// The bead: a small ball of hard, polished plastic
const GLOSSY: Look = Look { shine: 0.95, power: 70.0, mirror: 0.9, facing: 0.08, ..PAINT };
const SHEETS: [(Tex, [Sprite; 2]); 4] = [
    (art::PAPER0, [art::STIR0, art::BLUR0]),
    (art::PAPER1, [art::STIR1, art::BLUR1]),
    (art::PAPER2, [art::STIR2, art::BLUR2]),
    (art::PAPER3, [art::STIR3, art::BLUR3]),
];
/// Too fast for the eye the colours seem to go round at this pace, rad/s
const PACE: f32 = 12.0;
/// From here to there, rad/s, a vane is no longer to be told from the next
const BLURS: (f32, f32) = (34.0, 56.0);
/// Half of these pictures of a wheel that turns fast
const ROUND: f32 = 5.6;
/// Seconds after a breath in which the light stays on: who blows touches nothing
const DIM: f32 = 15.0;
/// The switch of the microphone on the lower screen, and how fast it turns
const SWITCH: Rect = Rect::new(6.0, 178.0, 50.0, 24.0);
const COUNTER: Rect = Rect::new(6.0, 6.0, 62.0, 34.0);
/// So many steps a number stays, or nobody could read it
const READ: u8 = 10;

/// What only the eye sees
#[derive(Default)]
pub struct Paper {
    /// How far away the wheel was in the last step
    away: f32,
    /// Where the colours seem to be when it turns too fast to see them
    drift: f32,
    /// Pressed by a finger it leans on its pin; a new one is pushed on
    lean: [Spring; 2],
    push: Spring,
    /// The microphone was asked for; the shell opens it again by itself when it fails
    open: bool,
    /// Seconds in which nobody has blown
    calm: f32,
    /// What it hears, 0 to 1
    heard: f32,
    /// Tenths of a turn a second as they are written, and steps until the next number
    rate: u16,
    read: u8,
    /// How much wider than `COUNTER` its plate is, for a long word
    wider: f32,
    /// The straw is left on the mat on the way to the drawer, where the wheel lies on its stick of wood.
    left: bool,
    /// What of the rules is seen, and whether the last step left it as it was: an open microphone keeps them awake
    shown: (f32, [f32; 3], usize, f32, f32, (u16, u8)),
    still: bool,
    pcm: Vec<i16>,
}
/// 0 below `a`, 1 above `b`
fn soft(x: f32, a: f32, b: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn seen(k: f32) -> Rgba {
    Rgba([255, 255, 255, (k * 255.0) as u8])
}
impl Paper {
    /// How many of the four beside the microphone are lit
    fn bars(&self) -> usize {
        (self.heard * 4.0 + 0.7).clamp(0.0, 4.0) as usize
    }
    /// One of the two sticks and its shadow, `aside` of the way from the wheel to the place beside it
    fn stick(&self, e: &mut Easel, straw: bool, aside: f32, [roll, slide]: [f32; 2]) {
        let ([x, y], a) = ASIDE;
        let (x, y) = (x + roll, y + slide);
        // the one that comes goes over the one that leaves
        let high = if straw { 0.0 } else { 2.6 * aside * (1.0 - aside) };
        let at = Mat::moved(x * aside, y * aside, high) * Mat::turn_z(a * aside);
        let (shade, x, half) =
            if straw { (&art::SHADE_STRAW, 0.0, HALF_STRAW) } else { (&art::SHADE_STICK, STICK.0, HALF_STICK) };
        let below = Self::MAT + 0.002 - high;
        e.shadow(shade, half, &(at * Mat::moved(x, STICK.1, 0.0)), below, high, 0.6);
        e.look(PLASTIC);
        // the straw is round and rolls about itself
        let at = if straw { at * Mat::turn_y(roll * aside / 0.28) } else { at };
        e.mesh(if straw { art::STRAW } else { art::STICK }, art::ATLAS, &at);
    }
    fn counts(&self, r: &Pinwheel) -> bool {
        self.rate != 0 || r.view().best != 0
    }
    /// The pictures of a wheel that turns fast, at `at`: one goes round with it, one at its own pace
    fn whirls(&self, e: &mut Easel, sheet: u8, fast: f32, at: [Mat; 2]) {
        let (stir, blur) = (soft(fast, 13.0, 24.0), soft(fast, BLURS.0, BLURS.1));
        let ones = &SHEETS[(sheet % 4) as usize].1;
        for ((s, k), at) in ones.iter().zip([stir * (1.0 - blur), blur]).zip(at).filter(|p| p.0 .1 > 0.0) {
            let on = e.eye.before(&at);
            room::sheet(e.l, &e.eye, &on, s, (0.0, 1.0), (4, 4), Blend::Alpha, seen(k), &|x, y| {
                let (x, y) = (ROUND * (2.0 * x - 1.0), ROUND * (1.0 - 2.0 * y));
                // the points are high above the paper near the middle
                [x, y, 1.05 - 0.23 * libm::hypotf(x, y).min(4.5)]
            });
        }
    }
    /// The soft shadow of the wheel on the mat, thrown by the light of the room: it goes round, the light does not.
    fn shade(&self, e: &mut Easel, s: &Sprite, a: f32, at: [f32; 3], dark: f32) {
        if dark <= 0.0 {
            return;
        }
        if e.ground.as_ref().is_some_and(|g| g.turned.is_some()) {
            let on = Mat::moved(at[0], at[1], at[2]) * Mat::turn_z(-a);
            return e.shadow(s, (HALF, HALF), &on, Self::MAT + 0.002 - at[2], 0.0, dark);
        }
        let Some((l, eye, up, k)) = e.floor() else { return };
        let high = at[2] + up;
        let (x, y) = (at[0] - room::LIGHT[0] * (1.0 + high), at[1] - room::LIGHT[1] * (1.0 + high));
        let (sin, cos) = sin_cos(-a);
        let half = HALF + 0.1 * high;
        let c = Rgba([6, 22, 24, (dark * k * 255.0 / (1.0 + 0.25 * high)) as u8]);
        room::sheet(l, eye, &eye.before(&Mat::ONE), s, (0.0, 1.0), (3, 3), Blend::Alpha, c, &|u, v| {
            let (u, v) = (half * (2.0 * u - 1.0), half * (1.0 - 2.0 * v));
            [x + u * cos - v * sin, y + u * sin + v * cos, Self::MAT + 0.002 - up]
        });
    }
}

impl Thing for Paper {
    type Rules = Pinwheel;
    const NUMBER: u8 = super::PINWHEEL;
    const GROUP: u16 = crate::art::PINWHEEL;
    const CM: f32 = 19.0;
    const SPOT: (f32, f32) = (160.0, 105.0);
    const FACE: f32 = 0.0;
    const MAT: f32 = -1.24;
    const LONG: u64 = 150;
    const STILL: f32 = 4.0;

    fn upper(&self, _r: &Pinwheel) -> Hold {
        Hold { at: [3.5, 1.1, -32.5], turn: -1.0, tip: -0.80, side: 0.0, glass: 31.0, eyes: 1.8 }
    }
    fn middle(&self, _r: &Pinwheel) -> [f32; 3] {
        [0.0, -2.0, 0.0]
    }
    fn place(&self, _r: &Pinwheel, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - Self::SPOT.0) / Self::CM, (Self::SPOT.1 - y) / Self::CM)
    }
    fn fixed(&self, r: &Pinwheel, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let on = |r: Rect| x < r.x + r.w + 3.0 && y > r.y - 4.0 && y < r.y + r.h + 4.0;
        let to = if on(SWITCH) {
            EAR
        } else if on(Rect { w: COUNTER.w + self.wider, ..COUNTER }) && self.counts(r) {
            COUNT
        } else if x > FIND.0 + r.view().beside[0] * Self::CM && y > FIND.1 - r.view().beside[1] * Self::CM {
            OTHER
        } else {
            return None;
        };
        Some((to[0], to[1]))
    }
    const TIPS_ABOVE: bool = true;
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr(
                "마이크에 불면 돈다. 왼쪽 아래 표시가 듣는 정도",
                "Blow at the microphone. The sign at the left sets how well it hears",
            ),
            w.tr(
                "가운데 구슬을 톡 하면 다른 종이, 옆의 대를 톡 하면 다른 대",
                "Tap the bead for another paper, the stick beside it to change sticks",
            ),
            w.tr("빈 바닥을 끌면 통째로 돈다", "Drag the empty mat to turn all of it"),
        ]
        .into()
    }
    /// With its stick, unless a hand has a part of it
    fn solid(&self, r: &Pinwheel) -> Option<Solid> {
        let whole = r.view().away() == 0.0 && r.view().traded() == 0.0;
        whole.then_some(Solid { middle: [0.0, -3.2, -0.1], half: [RADIUS, 8.5, 1.1] })
    }
    fn swung(&mut self, r: &mut Pinwheel, by: &Motion) {
        // at home it lies: what is behind it for the eye is below it
        let m = &by.rotation[2];
        let way = libm::hypotf(by.w[0], by.w[1]) * 0.05;
        r.held_in(m.map(|v| -v), by.rotation[1], if way > 0.05 { way } else { 0.0 });
    }
    fn has(&self, _r: &Pinwheel, (x, y): (f32, f32)) -> bool {
        x * x + y * y < (RADIUS + 0.2) * (RADIUS + 0.2)
    }
    fn feed(&mut self, r: &mut Pinwheel, m: &Moment) {
        self.pcm.clear();
        m.model.ear(&mut self.pcm);
        if !self.pcm.is_empty() && !r.view().deaf() {
            r.hear(&self.pcm, EAR_RATE, EAR_GAIN);
        }
        // a breath at the edge of being one stands at two thirds
        let ear = &r.view().ear;
        self.calm = if ear.on { 0.0 } else { (self.calm + m.dt).min(DIM) };
        let loud =
            if ear.on { 0.7 + 0.3 * soft(ear.loud, 1500.0, 9000.0) } else { 0.66 * (ear.loud / 1400.0).min(1.0) };
        self.heard += (loud - self.heard) * (m.dt * if loud > self.heard { 30.0 } else { 7.0 }).min(1.0);
    }
    fn put_down(&mut self, r: &mut Pinwheel) {
        r.hurry();
    }
    fn stands(&self, r: &Pinwheel) -> bool {
        r.view().away() == 0.0
    }
    fn may_dim(&self) -> bool {
        self.calm >= DIM
    }
    fn orders(&mut self, r: &mut Pinwheel, gone: bool, out: &mut Vec<Intent>) {
        let want = !gone && !r.view().deaf();
        if want != self.open {
            self.open = want;
            out.push(Intent::Ear(want));
        }
    }
    fn step(&mut self, r: &Pinwheel) -> bool {
        let s = r.view();
        let was = (self.lean, self.push);
        let press = if s.wheel.held { 0.11 } else { 0.0 };
        let (y, x) = sin_cos(-s.wheel.finger);
        self.lean[0].step(press * x, 700.0, 30.0);
        self.lean[1].step(-press * y, 700.0, 30.0);
        self.push.step(0.0, 900.0, 26.0);
        let away = s.away();
        if away == 0.0 && self.away > 0.0 {
            self.push.v = -4.0;
        }
        self.away = away;
        let w = s.wheel.w;
        self.drift =
            if w.abs() < BLURS.0 { s.wheel.a } else { room::wrapped(self.drift + PACE.copysign(w) * room::STEP) };
        self.read = self.read.saturating_sub(1);
        if self.read == 0 {
            (self.rate, self.read) = ((s.rate() * 10.0) as u16, READ);
        }
        let shown = (s.wheel.a, s.pin.p, self.bars(), away, s.traded(), (self.rate, s.best));
        self.still = shown == self.shown;
        self.shown = shown;
        !self.still || was != (self.lean, self.push)
    }
    fn unseen(&self) -> bool {
        self.still
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Flap | Sound::Knock => 34,
            Sound::Flick => 80,
            _ => Self::LONG,
        }
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Flap => (&snd::FLAP, 0.45, 0.10),
            Sound::Flick => (&snd::FLICK, 0.55, 0.08),
            Sound::Paper => (&snd::PAPER, 0.40, 0.06),
            Sound::Knock => (&snd::PIN, [0.30, 0.45][(e.part == 1) as usize], 0.08),
            Sound::Button => (&snd::PIN, 0.25, 0.05),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    /// The stick that is not in use lies there.
    fn beside(&mut self, r: &Pinwheel, e: &mut Easel) {
        let s = r.view();
        if !self.left {
            self.stick(e, !s.straw, 1.0 - s.traded(), s.beside);
        }
    }
    fn draw(&mut self, r: &Pinwheel, e: &mut Easel) {
        let s = r.view();
        // in the hand it turns to where its picture in the drawer has it
        let there = e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there);
        let turn = room::wrapped(s.wheel.a) * there;
        let fast = s.wheel.w.abs() * there;
        let far = s.away() * there;
        let [x, y, z] = WAY.map(|v| v * far);
        let off = [s.pin.p[0] + x, s.pin.p[1] + y, z + self.push.at.clamp(-0.05, 0.05)];
        self.left = s.straw && there < 1.0;

        let whirl = soft(fast, 7.0, 13.5);
        if e.mat {
            self.beside(r, e);
        }
        let at = Mat::moved(off[0], off[1], off[2]);
        let lean = [self.lean[0].at + 0.05 * e.stir, self.lean[1].at];
        // the wind presses it back and the points down
        let flat = 1.0 - 0.14 * soft(fast, 8.0, 60.0);
        let pinned = at * Mat::moved(0.0, 0.0, 0.3 * s.pin.p[2]) * Mat::turn_y(lean[0]) * Mat::turn_x(lean[1]);
        let turned = |a: f32| pinned * Mat::turn_z(-a) * Mat::scale(1.0, 1.0, flat);
        self.shade(e, &art::SHADE, turn, off, 0.55 * (1.0 - whirl));
        self.shade(e, &art::SHADE_ROUND, 0.0, off, 0.55 * whirl);
        // the pictures of a wheel that turns fast hide what is drawn before them: seen from behind that is the bead, not the stick
        let front = e.eye.faces(&at, 0.0);
        if !front {
            self.whirls(e, s.sheet, fast, [turned(turn), turned(self.drift)]);
        }
        if self.left {
            if let Some(mut e) = e.below() {
                self.stick(&mut e, true, 1.0 - there, [0.0; 2]);
            }
            self.stick(e, false, there, s.beside);
        } else {
            self.stick(e, s.straw, s.traded(), s.beside);
        }
        e.look(METAL);
        e.mesh(art::PIN, art::ATLAS, &at);
        if front {
            self.whirls(e, s.sheet, fast, [turned(turn), turned(self.drift)]);
        }
        e.look(PAPER);
        let paper = SHEETS[(s.sheet % 4) as usize].0;
        e.l.mesh(art::WHEEL, 0, paper, &turned(turn), seen(1.0 - soft(fast, 18.0, 34.0)));
        e.look(GLOSSY);
        e.mesh(art::BEAD, art::ATLAS, &at);
    }
    fn over(&mut self, r: &Pinwheel, m: &Moment, l: &mut List, t: &mut Type) {
        let (rules, r, c) = (r, r.view(), CREAM);
        bar::plate(l, SWITCH);
        let mic = if r.deaf() { &art::MIC_OFF } else { &art::MIC };
        l.sprite(mic, SWITCH.x + 7.0, SWITCH.y + 5.0, if r.deaf() { c.fade(0.6) } else { c }, 0.0);
        for i in 0..4 {
            let lit = !r.deaf() && i < self.bars();
            let high = 4.0 + 2.0 * i as f32;
            let (x, foot) = (SWITCH.x + 22.0 + 4.0 * i as f32, SWITCH.y + 17.0);
            l.rect(Rect::new(x, foot - high, 2.0, high), c.fade(if lit { 1.0 } else { 0.28 }), 0.0);
        }
        // how keen it is: one, two or three dots
        for i in 0..3 {
            let at = Rect::new(SWITCH.x + 41.0, SWITCH.y + 14.0 - 5.0 * i as f32, 3.0, 3.0);
            l.rect(at, c.fade(if i < r.keenness() { 1.0 } else { 0.28 }), 0.0);
        }
        // a number only once there is something to tell
        if !self.counts(rules) {
            return;
        }
        let ten = |v: u16| format!("{}.{}", v / 10, v % 10);
        // tr: the fastest it has turned so far: a small label before a number, short
        let (best, name) = (ten(r.best as u16), m.model.words().tr("최고", "Best"));
        // as long as the word is, and the same for each number
        let [wide, most] = [name, "00.0"].map(|s| t.width(Font::Small, s) as f32);
        self.wider = (wide + 6.0 + most + 12.0 - COUNTER.w).clamp(0.0, 60.0);
        let at = Rect { w: COUNTER.w + self.wider, ..COUNTER };
        bar::plate(l, at);
        let row = |i: f32| Rect::new(at.x + 6.0, at.y + 3.0 + 14.0 * i, at.w - 12.0, 14.0);
        t.label(l, Font::Body, row(0.0), Align::Right, c, &format!("{} /s", ten(self.rate)));
        t.label(l, Font::Small, row(1.0), Align::Right, c.fade(0.7), &best);
        t.label(l, Font::Small, Rect { w: wide.min(at.w - 18.0 - most), ..row(1.0) }, Align::Left, c.fade(0.7), name);
    }
}

/// Which paper it was put back with
pub(super) fn sheet(kept: &[u8]) -> usize {
    let mut r = Pinwheel::new();
    r.load(kept);
    r.view().sheet as usize
}
pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Paper>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, model::Playing, Input, Keys};

    struct Desk {
        demo: Demo,
        toy: Stage<Paper>,
        now: u64,
        out: Vec<Intent>,
    }
    impl Desk {
        fn new() -> Desk {
            let mut demo = Demo::new();
            demo.state = Playing::Nothing;
            Desk { demo, toy: Stage::new(), now: 1000, out: Vec::new() }
        }
        /// Pictures of 1/60 s; how many of them moved, and how many sounds were asked for
        fn go(&mut self, i: Input, frames: usize) -> (usize, usize) {
            let (mut moved, before) = (0, self.sounds());
            for _ in 0..frames {
                self.now += 17;
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
                moved += self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut self.out) as usize;
            }
            (moved, self.sounds() - before)
        }
        fn sounds(&self) -> usize {
            self.out.iter().filter(|i| matches!(i, Intent::Sound(..))).count()
        }
        fn ears(&self) -> Vec<bool> {
            self.out.iter().filter_map(|i| if let Intent::Ear(on) = i { Some(*on) } else { None }).collect()
        }
    }
    fn at(x: f32, y: f32) -> Input {
        Input { touch: Some((x, y)), ..Input::default() }
    }
    fn key(k: Keys) -> Input {
        Input { keys: k, ..Input::default() }
    }

    #[test]
    fn the_microphone_opens_by_itself_and_closes_with_the_toy() {
        let mut d = Desk::new();
        d.go(Input::default(), 30);
        assert_eq!(d.ears(), [true]);
        d.go(Input::default(), 300);
        assert_eq!(d.ears(), [true]);
        d.out.clear();
        d.demo.breath = Some(9000);
        d.go(Input::default(), 90);
        assert!(d.toy.rules().view().ear.on && d.toy.rules().view().wheel.w > 20.0);
        assert!(d.ears().is_empty());
        // switched off with a finger it hears nothing more: keen, then off
        let tap = |d: &mut Desk| {
            d.go(at(20.0, 190.0), 6);
            d.go(Input::default(), 6);
        };
        (0..2).for_each(|_| tap(&mut d));
        d.go(Input::default(), 600);
        assert_eq!(d.ears(), [false]);
        assert_eq!(d.toy.rules().view().wheel.w, 0.0);
        (0..2).for_each(|_| tap(&mut d));
        d.go(Input::default(), 60);
        assert_eq!(d.ears(), [false, true]);
        assert!(d.toy.rules().view().wheel.w > 10.0);
        crate::toy::Toy::leave(&mut d.toy, &mut d.out);
        assert_eq!(d.ears(), [false, true, false]);
    }
    #[test]
    fn whatever_is_done_is_heard_and_comes_to_rest() {
        let mut d = Desk::new();
        d.go(Input::default(), 30);
        for (i, least) in [(key(Keys::A), 3), (key(Keys::Y), 2), (at(160.0, 105.0), 2), (key(Keys::RIGHT), 1)] {
            let a = d.go(i, 8).1 + d.go(Input::default(), 120).1;
            assert!(a >= least, "{a} sounds, {least} expected");
        }
        assert_eq!(d.toy.rules().view().paper, 2);
        d.go(Input::default(), 900);
        assert_eq!(d.go(Input::default(), 60).0, 0);
    }
    /// A pen on the circle of the vanes, `a` clockwise from the right
    fn rim(a: f32) -> Input {
        at(160.0 + 80.0 * libm::cosf(a), 105.0 + 80.0 * libm::sinf(a))
    }
    #[test]
    fn a_flick_of_the_pen_is_a_flick_of_the_wheel() {
        for (by, frames) in [(0.12, 8), (0.25, 5), (0.3, 4), (-0.25, 5)] {
            let mut d = Desk::new();
            d.go(Input::default(), 30);
            (0..frames).for_each(|i| _ = d.go(rim(0.7 + by * i as f32), 1));
            for i in 0..8 {
                d.go(Input::default(), 1);
                let w = d.toy.rules().view().wheel.w / (by * 60.0);
                assert!((0.6..1.3).contains(&w), "{by}: {w} in picture {i}");
            }
        }
    }
    #[test]
    fn sixty_short_taps_are_sixty() {
        let mut d = Desk::new();
        d.go(Input::default(), 30);
        for _ in 0..61 {
            // a pen that trembles by three points and is lost for a moment
            d.go(at(160.0, 105.0), 1);
            d.go(at(162.0, 107.0), 1);
            d.go(Input::default(), 1);
            d.go(at(161.0, 104.0), 1);
            d.go(Input::default(), 5);
        }
        d.go(Input::default(), 60);
        assert_eq!((d.toy.rules().view().paper, d.toy.rules().view().sheet), (1, 1));
        d.out.clear();
        for _ in 0..62 {
            d.go(at(20.0, 190.0), 2);
            d.go(at(22.0, 188.0), 1);
            d.go(Input::default(), 5);
        }
        assert_eq!(d.ears().len(), 31);
        assert!(d.toy.rules().view().deaf());
        // on a vane they turn nothing
        for i in 0..60 {
            d.go(rim(i as f32), 2);
            d.go(Input::default(), 5);
        }
        assert_eq!((d.toy.rules().view().wheel.a, d.toy.rules().view().paper), (0.0, 1));
    }
    #[test]
    fn drawn_away_from_a_sign_the_pen_turns_it_and_the_sign_stays_as_it_was() {
        // the microphone, the other stick; how far the pen goes
        for (from, by, turns) in
            [((20.0, 190.0), 60.0, true), ((300.0, 180.0), -60.0, true), ((20.0, 190.0), 4.0, false)]
        {
            let mut d = Desk::new();
            d.go(Input::default(), 30);
            (0..20).for_each(|i| _ = d.go(at(from.0 + by * i as f32 / 19.0, from.1), 1));
            assert_eq!(d.toy.is_turned(), turns, "{from:?} {by}");
            d.go(Input::default(), 60);
            let v = d.toy.rules().view();
            assert_eq!((v.keenness(), v.straw), (if turns { 2 } else { 3 }, false), "{from:?} {by}");
        }
    }
    #[test]
    fn a_breath_is_heard_as_paper() {
        let mut d = Desk::new();
        d.go(Input::default(), 30);
        d.demo.breath = Some(9000);
        d.go(Input::default(), 60);
        d.out.clear();
        d.go(Input::default(), 60);
        let ids = d.out.iter().filter_map(|i| if let Intent::Sound(id, ..) = i { Some(*id) } else { None });
        let (flaps, others): (Vec<u16>, Vec<u16>) = ids.partition(|id| snd::FLAP.contains(id));
        assert!(flaps.len() > 20 && others.is_empty(), "{} vanes, {} others", flaps.len(), others.len());
        assert!(flaps.windows(2).all(|w| w[0] != w[1]));
    }
    #[test]
    fn it_goes_back_whole_whatever_is_done_to_it() {
        let away: [&dyn Fn(&mut Desk); 5] = [
            &|d| _ = d.go(key(Keys::Y), 2),
            &|d| {
                d.go(key(Keys::Y), 2);
                d.go(Input::default(), 14);
            },
            &|d| _ = d.go(rim(1.0), 9),
            &|d| {
                d.demo.breath = Some(9000);
                d.go(Input::default(), 60);
            },
            &|d| _ = d.go(key(Keys::A), 9),
        ];
        for (i, deed) in away.iter().enumerate() {
            let mut d = Desk::new();
            d.go(Input::default(), 30);
            deed(&mut d);
            d.go(key(Keys::B), 1);
            let mut n = 0;
            while !crate::toy::Toy::back(&d.toy) {
                d.go(Input::default(), 1);
                n += 1;
            }
            assert!(n < 24, "{i}: {n} pictures");
            let v = d.toy.rules().view();
            assert_eq!((v.away(), v.sheet), (0.0, v.paper), "{i}");
            assert!(!v.wheel.held);
            // and the drawer knows which paper it has
            let paper = v.paper as usize;
            d.out.clear();
            crate::toy::Toy::leave(&mut d.toy, &mut d.out);
            let kept = d.out.iter().find_map(|o| if let Intent::Keep(_, b) = o { Some(&b[..]) } else { None });
            assert_eq!(sheet(kept.unwrap_or(&[])), paper);
        }
    }
}
