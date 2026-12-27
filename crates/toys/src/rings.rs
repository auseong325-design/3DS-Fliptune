// SPDX-License-Identifier: MIT
//! The water game with rings. Tank coordinates in cm: x -3 to 3, y 0 to 6 from its floor.
//! Two bellows at (±2.05, -1.28), also Y and A: each blows water up through a nozzle above it. A pen presses harder in their middle
//! than at their edge, slides from one to the other, and beside it lets go.
//! A finger on the tank turns the whole toy around `PIVOT`, as far as it likes; let go, it swings back until it stands. A knock on the
//! pane lets what lies near it hop. In a hand that turns it any way (`swung`) the water, the bubbles and the rings go down. The cross leans it. A console that is tilted leans what is in it: the screen leans already, so
//! the tank stays where it is, and water, bubbles and rings go to the lower side. X shakes it and so does whoever shakes the console, UP turns it
//! over once, to the left and to the right in turn, unless a finger holds it, and so does a tap on the two arrows of its case, that way round.
//! On a beat of the song a small bubble rises, for a while after the last touch, unless the sign at `SONG` was tapped.
//! The fingers are given in cm around the same origin, on the picture where `PIVOT` stays where it is.
//!
//! For the drawing: `angle` in radians, to the left, and `surface` the free surface in the tank; `tank.ring` has place, axis and peg (-1 if loose), `tank.bubble` a size of 0 if
//! hidden, all in 16.16 cm; `press` is how hard a bellows is pressed, `tank.pump[k].x` how far its water has gone; `jolt` how far the
//! shaking hand is to the right, `hop` how far above the mat; `hangs` where its tank is in a turn that no finger makes, for an eye
//! that goes back to see all of it: 0, 0 as it stands, to the right by `hangs[0]` and down by `hangs[1]`, up to 2. A hand that takes
//! hold of it keeps that eye where it is until it lets go. Only hanging rings are kept. Loose ones lie on the floor the next time.
use super::*;
use phys::rings::*;
pub type Rings = Toy<Water>;
/// Between the two bellows: what turns under a finger turns around this place
pub const PIVOT: [f32; 2] = [0., -1.28];
/// The two arrows on the case, below its label: half as wide, and up to where
const ARROWS: [f32; 2] = [0.95, -2.18];
/// A place far beside the toy: the sign for the bubbles of the song
pub const SONG: [f32; 2] = [-40., 40.];
/// The middle of the bellows
const PADS: f32 = 2.05;
/// How far the water stands below the lid while the toy stands upright, in cm
pub const AIR: f32 = 0.55;
/// Distance from the centre to either pane.
pub const DEEP: f32 = 0.72;

/// The plane dot(up, position - centre) = level cuts the same volume of air
/// off the box at every angle, even when it touches neither pane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub up: [f32; 3],
    pub level: f32,
}
impl Default for Surface {
    fn default() -> Self {
        Self { up: [0., 1., 0.], level: 3. - AIR }
    }
}
impl Surface {
    pub fn at(up: [f32; 3]) -> Self {
        // Project the box edges on the normal. The air cap is a tetrahedron
        // minus the parts beyond the two shorter edges. It never reaches
        // the longest (the tank is less than 1/6 air).
        let [x, y, z] = up;
        let mut a = 6. * x.abs();
        let mut b = 6. * y.abs();
        let mut c = 2. * DEEP * z.abs();
        if a < b {
            core::mem::swap(&mut a, &mut b);
        }
        if b < c {
            core::mem::swap(&mut b, &mut c);
        }
        if a < b {
            core::mem::swap(&mut a, &mut b);
        }
        let height = a * (AIR / 6.);
        let half = (b + c) * 0.5;
        let depth = if height >= half {
            height + half
        } else if c < 0.001 {
            libm::sqrtf(2. * b * height) + 0.5 * c
        } else {
            let volume = 6. * height * b * c;
            let (mut lo, mut hi) = (0., b + c);
            for _ in 0..14 {
                let h = (lo + hi) * 0.5;
                let cube = |v: f32| v * v * v;
                let cap = if h <= c { cube(h) } else { c * (3. * h * (h - c) + c * c) };
                if cap - cube((h - b).max(0.)) < volume {
                    lo = h;
                } else {
                    hi = h;
                }
            }
            (lo + hi) * 0.5
        };
        Self { up, level: 0.5 * a + half - depth }
    }
    fn dry(self, [x, y, z]: [f32; 3]) -> bool {
        x * self.up[0] + (y - 3.) * self.up[1] + z * self.up[2] >= self.level
    }
}

/// Ticks after the last touch in which the song still makes bubbles
const HEARS: u16 = 30 * 60;
/// The hand shakes it to and fro in so many steps, five times
const SWING: u16 = 34;
const SHAKE: u16 = 5 * SWING;
/// Half a turn, shaken upside down, and the other half
const HALF: u16 = 140;
const OVER: u16 = 2 * HALF + SHAKE;
/// A pen that trembles stays within this many cm: one and a half points of the lower screen
const SLACK: f32 = 0.045;
/// Nearer to `PIVOT` than this many cm a finger turns it no faster than here
const LEVER: f32 = 1.6;
pub struct Water {
    pub tank: Tank,
    pub angle: f32,
    pub surface: Surface,
    wave: [f32; 3],
    gravity: [f32; 3],
    last_splash: [f32; 3],
    pub press: [f32; 2],
    pub over: u16,
    pub shake: u16,
    pub hangs: [f32; 2],
    /// The song makes no bubbles.
    pub deaf: bool,
    /// Where down and backwards are for the case in a hand that turns it, and how fast it does, for the next tick only
    down: [[f32; 3]; 2],
    whirl: f32,
    hand: i8,
    /// Where the finger is, without its trembling, and what it has turned and the toy has not followed yet
    at: [f32; 2],
    lead: f32,
    /// How fast it turns, in radians each second
    spin: f32,
    /// How hard the hand shakes it, 0 to 1, and to which side first
    force: f32,
    side: f32,
    /// Which way round the water goes when it is shaken, 1 or -1, and how fast, in radians each second
    around: f32,
    twist: f32,
    /// How hard the console is shaken, 0 to 1: told in some ticks only, so it fades
    rattle: f32,
    /// The way it is turned over: to the left, the next time to the right
    round: f32,
    /// It is being put away: stands up at once
    home: bool,
    wait: u8,
    /// Ticks until water may be heard splashing again, and until a ring may be heard on a peg again
    calm: u8,
    heard: [u8; 8],
    /// The usual strength of the beat, ticks until the next bubble, ticks since somebody touched the toy
    usual: f32,
    pause: u8,
    left: u16,
    seed: u32,
    quiet: u16,
    last: [f32; 3],
    previous: [f32; 3],
    /// Ticks in which nothing has moved the toy, and what that is judged by
    steady: u16,
    was: [f32; 7],
    /// Where each ring lay when it was last seen to move, and for how many ticks it has stayed there
    lies: [([i32; 6], u8); 8],
}
impl Default for Water {
    fn default() -> Self {
        let mut tank = Tank::default();
        tank_reset(&mut tank, 17);
        Self {
            tank,
            angle: 0.,
            surface: Surface::default(),
            wave: [0.; 3],
            gravity: UPRIGHT,
            last_splash: UPRIGHT,
            press: [0.; 2],
            over: 0,
            shake: 0,
            hangs: [0.; 2],
            deaf: false,
            down: [[0., -1., 0.], [0., 0., -1.]],
            whirl: 0.,
            hand: -1,
            at: [0.; 2],
            lead: 0.,
            spin: 0.,
            force: 0.,
            side: -1.,
            around: 1.,
            twist: 0.,
            rattle: 0.,
            round: -1.,
            home: false,
            wait: 0,
            calm: 0,
            heard: [0; 8],
            usual: 0.,
            pause: 0,
            left: 0,
            seed: 31,
            quiet: 0,
            last: UPRIGHT,
            previous: UPRIGHT,
            steady: 0,
            was: [0.; 7],
            lies: [([0; 6], 0); 8],
        }
    }
}
impl Toy<Water> {
    pub fn invert(&mut self) {
        if self.state.over == 0 {
            self.state.turn();
            self.rest = false;
        }
    }
    /// A hand turns all of it, whatever it does itself: where down and backwards are for the case as it stands, x to the right, y up and
    /// z to the eye, and how fast it turns to the left, in radians each second. To be told in every step while it does
    pub fn swung(&mut self, down: [f32; 3], back: [f32; 3], spin: f32) {
        let s = &mut self.state;
        (s.down, s.whirl) = ([down, back].map(|v| v.map(finite)), finite(spin).clamp(-8., 8.));
        s.quiet = 0;
        self.rest = false;
    }
    /// The hand takes it away: whatever it does is broken off, and it stands up. To be told in every step until it does.
    pub fn put_down(&mut self) {
        self.state.home = true;
        self.rest = false;
    }
}
/// What lies under a finger
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Bellows(usize),
    Tank,
    Song,
    Nothing,
}
/// How far a turn by itself has come with so many steps left, in radians: softly on, softly off, twice
fn turned(left: u16) -> f32 {
    let half = |gone: u16| {
        let t = gone.min(HALF) as f32 / HALF as f32;
        PI * t * t * (3. - 2. * t)
    };
    half(OVER - left) + half(HALF.saturating_sub(left))
}
impl Water {
    /// The place of a finger on the toy as it stands now, in the measures of the tank
    fn under(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let (s, c) = libm::sincosf(self.angle);
        let (u, v) = (x - PIVOT[0], y - PIVOT[1]);
        [PIVOT[0] + u * c + v * s, PIVOT[1] + v * c - u * s]
    }
    pub fn part(&self, at: [f32; 2]) -> Part {
        if at == SONG {
            return Part::Song;
        }
        let [x, y] = self.under(at);
        if (-2.4..-0.1).contains(&y) && x.abs() < 3.3 && x.abs() > 0.95 {
            Part::Bellows((x >= 0.) as usize)
        } else if x.abs() < 3.8 && (-2.95..7.35).contains(&y) {
            Part::Tank
        } else {
            Part::Nothing
        }
    }
    /// The edge of the case: who takes it there leans it
    pub fn rim(&self, at: [f32; 2]) -> bool {
        let [x, y] = self.under(at);
        self.part(at) == Part::Tank && (x.abs() > 2.9 || !(-2.4..5.9).contains(&y))
    }
    /// How hard a pen presses this bellows: 1 in its middle, 0 beside it
    fn force(&self, k: usize, at: [f32; 2]) -> f32 {
        if self.part(at) != Part::Bellows(k) {
            return 0.;
        }
        let [x, y] = self.under(at);
        (1.12 - 0.62 * dist([x.abs() - PADS, y - PIVOT[1]])).clamp(0.3, 1.)
    }
    /// Gravity in the case after the whole toy and the finger have turned it.
    pub fn up(&self) -> [f32; 3] {
        let [x, y, z] = self.gravity;
        let (s, c) = libm::sincosf(self.angle);
        [-x * c - y * s, x * s - y * c, -z]
    }
    /// Follow the normal in space: no angle to wrap at half a turn, or
    /// to choose when the toy lies flat. Keep a little momentum on stopping.
    fn level(&mut self) {
        let up = self.up();
        if self.surface.up == up && self.wave == [0.; 3] && self.shake == 0 {
            return;
        }
        let old = self.surface.up;
        self.wave[0] += self.jolt() * 0.055;
        if (0..3).all(|k| (up[k] + old[k]).abs() < 0.001) {
            self.wave[if old[0].abs() < 0.8 { 0 } else { 1 }] = 0.18;
        }
        let mut next = old;
        for k in 0..3 {
            self.wave[k] = self.wave[k] * 0.68 + (up[k] - old[k]) * 0.083;
            next[k] += self.wave[k];
        }
        if (0..3).all(|k| (up[k] - next[k]).abs() < 0.0015 && self.wave[k].abs() < 0.0006) {
            next = up;
            self.wave = [0.; 3];
        } else {
            next = direction(next);
        }
        self.surface = Surface::at(next);
    }
    /// The way of the shaking hand, in cm
    pub fn jolt(&self) -> f32 {
        0.28 * self.swing()[0]
    }
    pub fn hop(&self) -> f32 {
        0.1 * (self.force - self.swing()[1])
    }
    /// How the hand shakes it, -1 to 1: to the side, and up and down twice as often
    fn swing(&self) -> [f32; 2] {
        if self.shake == 0 {
            return [0., self.force];
        }
        let (s, c) = libm::sincosf(self.shake as f32 * TAU / SWING as f32);
        [self.side * self.force * s, self.force * (c * c - s * s)]
    }
    /// What lies in a heap in one corner after a turn is in the other one after the next.
    fn turn(&mut self) {
        self.over = OVER;
        self.round = -self.round;
    }
    /// A hand that shakes twists a little, too: the water goes round and lifts the rings off that side where most of them lie.
    fn heap(&mut self) {
        let right: i32 = self.tank.ring.iter().map(|r| r.p[0].signum()).sum();
        if right != 0 {
            // upside down it is the other way round
            self.around = (right as f32 * self.up()[1]).signum();
        }
    }
    /// Shaken again while it is shaken: the hand goes on where it is
    fn jerk(&mut self) {
        self.heap();
        if self.shake == 0 {
            self.side = -self.side;
            self.shake = SHAKE;
        } else {
            self.shake = self.shake % SWING + SHAKE - SWING;
        }
    }
    fn chance(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 16) as f32 / 65536.
    }
    /// A small bubble where the song beats, too small to be heard
    fn listen(&mut self, t: &Tune<'_>) {
        self.pause = self.pause.saturating_sub(1);
        let on = t.playing && !self.deaf && t.beat > self.usual + 0.08 && self.pause == 0;
        self.usual += (t.beat - self.usual) * 0.06;
        if on && self.left < HEARS {
            self.pause = 24;
            let from = self.chance() - 0.5;
            tank_bubble(&mut self.tank, fx(from * 5.2), fx(0.12), 6 + (t.level * 3.) as i32);
        }
    }
    /// Bubbles end where the water does.
    fn rise(&mut self, o: &mut Events) {
        for b in &mut self.tank.bubble {
            if b.size == 0 {
                continue;
            }
            let p = b.p.map(|v| v as f32 / 65536.);
            if self.surface.dry(p) {
                let x = p[0];
                if b.size > 9 {
                    o.hit(Sound::Bubble, 0.1 + b.size as f32 * 0.02, x * 0.33, b.size as u8);
                }
                b.size = 0;
            }
        }
    }
    fn splash(&mut self, hard: f32, o: &mut Events) {
        if self.calm == 0 {
            self.calm = 22;
            o.hit(Sound::Roll, hard, 0., 0);
        }
    }
    /// A knuckle on the pane or on the case
    fn knock(&mut self, at: [f32; 2], o: &mut Events) {
        let [x, y] = self.under(at);
        let pane = x.abs() < 2.9 && (0. ..5.9).contains(&y);
        o.hit(Sound::Tap, 0.6 + 0.25 * self.chance(), x * 0.2, pane as u8);
        if pane {
            tank_knock(&mut self.tank, fx(x), fx(y));
            // some air has clung to the inside
            let size = 3 + (self.chance() * 5.) as i32;
            tank_bubble(&mut self.tank, fx(x), fx(y), size);
        }
        self.quiet = 0;
    }
    /// How far the finger has turned it since the last tick. Exactly with it, but close to the middle not faster than `LEVER` allows.
    fn follows(&mut self, i: &Input) {
        if !i.drag {
            return;
        }
        let from = self.at;
        for (at, to) in self.at.iter_mut().zip(i.pos) {
            let off = to - *at;
            *at += off - off.clamp(-SLACK, SLACK);
        }
        let [u, v] = [from[0] - PIVOT[0], from[1] - PIVOT[1]];
        let [x, y] = [self.at[0] - PIVOT[0], self.at[1] - PIVOT[1]];
        let cross = u * y - v * x;
        let far = libm::sqrtf(dist([u, v]) * dist([x, y]));
        let by = if far > LEVER * LEVER { libm::atan2f(cross, u * x + v * y) } else { cross / (LEVER * LEVER) };
        self.lead = (self.lead + by).clamp(-1., 1.);
    }
    /// Rings that lean on each other in a corner push each other to and fro without an end. One that has stayed about where it is lies
    /// still: within half a millimetre at first, within more the longer nobody has moved the toy.
    fn settle(&mut self) {
        let about = fx(0.05 + self.steady.saturating_sub(90).min(300) as f32 * 0.0012);
        for (k, (from, ticks)) in self.lies.iter_mut().enumerate() {
            let r = &self.tank.ring[k];
            let now = [r.p[0], r.p[1], r.p[2], r.n[0] / 2, r.n[1] / 2, r.n[2] / 2];
            let far = now.iter().zip(*from).any(|(a, b)| (a - b).abs() > about);
            if far || self.steady < 20 {
                (*from, *ticks) = (now, 0);
            } else if self.tank.awake >> k & 1 != 0 {
                *ticks += 1;
                if *ticks > 30 {
                    *ticks = 0;
                    tank_lay(&mut self.tank, k);
                }
            }
        }
    }
}
impl Rules for Water {
    const ID: u8 = 6;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        let home = core::mem::take(&mut self.home);
        if i.shake > 0. && self.rattle == 0. {
            self.heap();
        }
        self.rattle = (self.rattle - 0.05).max(i.shake).max(0.);
        if i.down {
            self.hand = match self.part(i.start) {
                Part::Bellows(k) => k as i8,
                Part::Tank => 2,
                Part::Song => 3,
                Part::Nothing => -1,
            };
            self.at = i.start;
            self.lead = 0.;
            // a turn by itself ends in the hand that catches it
            if self.hand == 2 {
                self.over = 0;
            }
        }
        if self.hand == 3 && i.tap() {
            self.deaf = !self.deaf;
            o.hit(Sound::Button, 0.5, -0.4, 0);
        }
        if home {
            self.over = 0;
            self.shake = self.shake.min(SWING);
        }
        if i.press(X) {
            self.jerk();
        }
        if i.press(UP) && self.over == 0 && self.hand != 2 {
            self.turn();
        }
        self.calm = self.calm.saturating_sub(1);
        if i.shake > 0.3 {
            self.splash(i.shake * 0.8, o);
        }
        for h in &mut self.heard {
            *h = h.saturating_sub(1);
        }
        let away = !i.down && i.keys == 0 && self.hand < 0 && i.pad == [0.; 2] && i.shake == 0.;
        self.left = if away { self.left.saturating_add(1) } else { 0 };
        self.listen(t);
        if self.idle()
            && !i.down
            && i.keys == 0
            && i.pressed == 0
            && i.pad == [0.; 2]
            && i.ground == self.last
            && i.shake == 0.
            && self.hand < 0
        {
            return;
        }
        let old = self.gravity;
        self.last = i.ground;
        self.gravity = in_frame(i.ground, self.down[0], self.down[1]);
        let [x, y, z] = self.gravity;
        let delta = [x - old[0], y - old[1], z - old[2]];
        // A slow roll changes the hydrostatic load without throwing the
        // entire water column across the tank. Leave sharp jolts to tank_step.
        for (k, d) in delta[..2].iter().enumerate() {
            self.tank.calm[k] = (self.tank.calm[k] + fx(*d * 800.)).clamp(-fx(6000.), fx(6000.));
        }
        let spin_case = ((old[1] * x - old[0] * y) * 60.).clamp(-8., 8.);
        let [a, b, c] = self.last_splash;
        if a * x + b * y + c * z < 0.5 || delta.iter().any(|v| v.abs() > 0.078) {
            self.last_splash = self.gravity;
            self.splash(0.55, o);
        }
        self.tank.dry = [-PADS, PADS].map(|x| self.surface.dry([x, 0.14, 0.]));

        for (k, key) in [Y, A].into_iter().enumerate() {
            // a pen that has come down on one of them may slide on to the other
            let pen = if (0..2).contains(&self.hand) && !i.cancel { self.force(k, i.pos) } else { 0. };
            let hard = if i.key(key) || i.press(key) { 1. } else { pen };
            let (on, old) = (hard > 0., self.press[k]);
            self.press[k] = if on { (old + 0.16).max(0.45) } else { 0. }.min(hard);
            let pan = k as f32 * 0.7 - 0.35;
            if on && old == 0. {
                o.hit(Sound::Pump, 0.25 + 0.45 * hard + 0.1 * self.chance(), pan, k as u8);
            } else if !on && old > 0. {
                // as much water as has left it comes back
                let deep = self.tank.pump[k].x as f32 / 65536.;
                o.hit(Sound::Release, 0.3 + 1.2 * deep, pan, k as u8);
            }
            let chance = self.chance();
            if self.tank.pump[k].jet > fx(0.25) && fx(chance) < self.tank.pump[k].jet >> 3 {
                tank_bubble(&mut self.tank, fx(4. * k as f32 - 2.), fx(0.25), 4 + (self.seed % 13) as i32);
            }
        }
        // that a pen has left is known some ticks late, and until then the toy runs on; if the pen comes again, it takes that way back
        let runs = i.held && i.drag && (1..4).contains(&i.quiet);
        if self.hand == 2 {
            self.follows(i);
            let [x, y] = self.under(i.start);
            if i.tap() && x.abs() < ARROWS[0] && y < ARROWS[1] {
                self.round = x.signum();
                self.turn();
            } else if i.tap() {
                self.knock(i.start, o);
            }
        }
        if i.up {
            self.hand = -1;
        }
        let moving = i.keys != 0
            || self.hand >= 0
            || self.press != [0.; 2]
            || self.rattle > 0.
            || self.shake != 0
            || self.over != 0
            || self.last != self.previous;
        self.previous = self.last;
        self.quiet = if moving { 0 } else { self.quiet.saturating_add(1) };
        // what leans it, softly, and not so far that what hangs on the pegs slides off
        let mut want = (-(i.cross() + i.pad[0]) * 0.5).clamp(-0.6, 0.6);
        if home {
            want = 0.;
        }
        if want != 0. && y < -0.8 {
            let roll = libm::atan2f(x, -y).clamp(-0.6, 0.6);
            want = want.clamp(roll - 0.6, roll + 0.6);
        }
        let (stiff, damp, fast) = if home { (400., 40., 14.) } else { (110., 17.5, 8.) };
        let whirl = core::mem::take(&mut self.whirl);
        let mut way = 0.;
        for step in 0..4 {
            let by = if self.over > 0 {
                self.over -= 1;
                if self.over == HALF + SHAKE {
                    self.jerk();
                }
                (turned(self.over) - turned(self.over + 1)) * self.round
            } else if self.hand == 2 {
                let by = if runs { self.spin * DT } else { self.lead / (4 - step) as f32 }.clamp(-0.058, 0.058);
                self.lead -= by;
                by
            } else {
                let off = want - self.angle;
                self.spin = (self.spin + (off * stiff - self.spin * damp) * DT).clamp(-fast, fast);
                if off.abs() < 0.0005 && self.spin.abs() < 0.02 {
                    self.spin = 0.;
                    off
                } else {
                    self.spin * DT
                }
            };
            way += by;
            self.angle += by;
            if self.angle.abs() > PI {
                self.angle -= TAU.copysign(self.angle);
            }
            let spin = by / DT + spin_case;
            if spin.abs() > 5. {
                self.splash(spin.abs() * 0.07, o);
            }
            if self.hand != 2 {
                let (s, c) = libm::sincosf(self.angle);
                let to = if self.over > 0 { [s, 1. - c] } else { [0.; 2] };
                self.hangs.iter_mut().zip(to).for_each(|(x, to)| follow(x, to, 0.05));
            }
            let [x, y, z] = self.up().map(|a| -950. * a);
            if matches!(self.shake, SHAKE | 80) {
                self.splash(0.8, o);
            }
            self.shake = self.shake.saturating_sub(1);
            approach(&mut self.force, (self.shake as f32 / 60.).min(1.), 1. / 12.);
            let (swing, hard) = if self.shake > 0 {
                (self.swing(), self.force)
            } else {
                // the hands on the console swing just as fast
                let (s, c) = libm::sincosf(self.tank.turn as f32 * TAU / 32.);
                ([self.rattle * s, self.rattle * (c * c - s * s)], self.rattle)
            };
            let (side, up) = (swing[0] * 3500., swing[1] * -2400.);
            approach(&mut self.twist, hard * self.around * 14., 1.);
            tank_step(
                &mut self.tank,
                &[fx(x + side), fx(y + up), fx(z)],
                fx(spin + whirl + self.twist),
                fx(hard * 10.),
                &self.press.map(fx),
            );
            self.wait = self.wait.saturating_sub(1);
            for h in &self.tank.hit[..self.tank.hits as usize] {
                let hard = h.hard as f32 / 65536.;
                let what = h.what as i32;
                // a ring that dances on the end of a peg is on and off it many times
                if matches!(what, HIT_ON | HIT_OFF) {
                    let heard = &mut self.heard[h.which as usize & 7];
                    if *heard > 0 {
                        continue;
                    }
                    *heard = 30;
                }
                let sound = match what {
                    HIT_ON => Sound::Snap,
                    HIT_OFF => Sound::Peg,
                    HIT_POP => Sound::Bubble,
                    // what the jets drive against the walls: a patter, not a drum
                    _ if hard < 2. || self.wait != 0 => continue,
                    HIT_PEG => Sound::Peg,
                    HIT_RING => Sound::Ring,
                    _ => Sound::Knock,
                };
                let loud = if sound == Sound::Bubble || sound == Sound::Snap {
                    0.1 + hard * 0.075
                } else {
                    0.04 + hard * 0.045
                };
                o.hit(sound, loud, h.pan as f32 * 0.008, h.which);
                self.wait = if sound == Sound::Knock { 24 } else { 10 };
            }
        }
        if self.hand == 2 && !runs {
            self.spin += (way / (4. * DT) - self.spin) * 0.5;
        }
        self.level();
        let now =
            [self.angle, self.press[0], self.press[1], self.gravity[0], self.gravity[1], self.gravity[2], self.force];
        let driven = now != self.was || self.shake > 0 || self.over > 0 || self.rattle > 0.;
        self.was = now;
        self.steady = if driven { 0 } else { self.steady.saturating_add(1) };
        self.settle();
        self.rise(o);
    }
    /// The water may still turn slowly, but nobody sees it.
    fn idle(&self) -> bool {
        self.over == 0
            && self.shake == 0
            && self.spin == 0.
            && self.hangs == [0.; 2]
            && self.quiet > 100
            && self.wave == [0.; 3]
            && self.tank.awake == 0
            && self.tank.bubble.iter().all(|b| b.size == 0)
    }
    fn encode(&self) -> [u8; 8] {
        let mut b = self.tank.ring.map(|r| (r.peg + 1) as u8);
        b[0] |= (self.deaf as u8) << 4;
        b
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.deaf = b[0] & 16 != 0;
        for (k, p) in b.into_iter().enumerate() {
            if (1..=3).contains(&(p & 15)) {
                tank_hang(&mut self.tank, k as i32, (p & 15) as i32 - 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_half_roll_moves_water_bubbles_and_rings() {
        let mut r = Rings::new();
        assert!(r.load(&[1, 6, 1, 0, 0, 2, 0, 3, 0, 0]));
        go(&mut r, 0, 180);
        // At half a roll the sensor's x is zero again and the hinge is down.
        r.ground([0., 1., 0.]);
        go(&mut r, 0, 240);
        let v = r.view();
        let up = v.up();
        let pegs = v.tank.ring.map(|g| g.peg);
        let mean = v.tank.ring.iter().map(|g| g.p[1] as f32 / 65536.).sum::<f32>() / 8.;
        let b = &mut r.state.tank.bubble[0];
        b.p = [0, fx(3.), 0];
        b.size = 6;
        go(&mut r, 0, 12);
        let y = r.view().tank.bubble[0].p[1] as f32 / 65536.;
        assert!(
            up[1] < -0.95 && r.view().surface.up[1] < -0.95 && pegs == [-1; 8] && mean > 5. && y < 3.,
            "up {up:?}, pegs {pegs:?}, rings {mean} cm, bubble {y} cm"
        );
    }
    #[test]
    fn pegs_hold_at_thirty_degrees_and_only_wet_nozzles_make_jets() {
        for side in [-1., 1.] {
            let mut r = Rings::new();
            assert!(r.load(&[1, 6, 1, 1, 0, 2, 3, 3, 0, 1]));
            go(&mut r, 0, 150);
            for k in 1..=30 {
                let (s, c) = libm::sincosf(k as f32 * PI / 180.);
                r.ground([side * s, -c, 0.]);
                go(&mut r, 0, 2);
            }
            go(&mut r, 0, 300);
            assert_eq!(r.view().tank.ring.map(|p| p.peg), [0, 0, -1, 1, 2, 2, -1, 0]);
            assert!(r.rest());
            r.ground([side, 1., 0.]);
            go(&mut r, 0, 300);
            go(&mut r, A | Y, 5);
            assert_eq!(r.view().tank.pump.map(|p| p.jet > 0), [side < 0., side > 0.]);
            r.ground([0., 1., 0.]);
            go(&mut r, 0, 300);
            go(&mut r, A | Y, 5);
            assert!(r.view().tank.pump.iter().all(|p| p.x > 0 && p.jet == 0));
        }
    }
    #[test]
    fn rings_and_air_change_panes_and_go_quiet() {
        let mut r = Rings::new();
        for z in [-1., 1., -1.] {
            r.ground([0., 0., z]);
            go(&mut r, 0, 550);
            let v = r.view();
            let mean = v.tank.ring.iter().map(|p| p.p[2] as f32 / 65536.).sum::<f32>() / 8.;
            assert!(mean * z > 0.09 && r.rest(), "{z}, {mean}, {}", r.rest());
            assert_eq!(v.surface.up, [0., 0., -z]);
            tank_bubble(&mut r.state.tank, 0, fx(3.), 8);
            go(&mut r, 0, 1);
            assert!(r.view().tank.bubble[0].p[2] as f32 * z < fx(0.32) as f32);
            go(&mut r, 0, 12);
            assert_eq!(r.view().tank.bubble[0].size, 0);
        }
    }
    #[test]
    fn a_whole_turn_has_no_seam_and_the_finger_turns_with_it() {
        let mut r = Rings::new();
        let mut heard = false;
        for k in 0..=180 {
            let (s, c) = libm::sincosf(k as f32 * PI / 90.);
            r.ground([s, -c, 0.]);
            let was = r.view().surface.up;
            go(&mut r, 0, 1);
            let now = r.view().surface.up;
            assert!(was[0] * now[0] + was[1] * now[1] > 0.99);
            assert!(c * now[1] - s * now[0] > 0.96);
            heard |= r.events().iter().any(|e| e.sound == Sound::Roll);
        }
        assert!(heard);
        r.ground([1., 0., 0.]);
        r.state.angle = PI * 0.5;
        r.state.gravity = in_frame(r.input.ground, r.state.down[0], r.state.down[1]);
        assert!(r.view().up()[1] > 0.999);
    }
    fn beats(r: &mut Rings, frames: u32) -> usize {
        let mut most = 0;
        for i in 0..frames {
            r.step(&Tune { playing: true, level: 0.4, beat: if i % 30 < 4 { 0.7 } else { 0.2 }, ..Tune::default() });
            most = most.max(r.view().tank.bubble.iter().filter(|b| b.size > 0).count());
        }
        most
    }
    #[test]
    fn bubbles_rise_to_the_song_while_somebody_is_there() {
        let mut r = Rings::new();
        assert!((1..=4).contains(&beats(&mut r, 600)));
        beats(&mut r, 1500);
        assert_eq!(beats(&mut r, 600), 0);
        assert!(r.rest());
        r.keys(X);
        beats(&mut r, 2);
        r.keys(0);
        assert!(beats(&mut r, 600) > 0);
    }
    #[test]
    fn a_tap_on_the_sign_ends_the_bubbles_of_the_song_and_that_is_kept() {
        let tap = |r: &mut Rings| {
            r.touch(Touch::Down(SONG[0], SONG[1]));
            beats(r, 3);
            r.touch(Touch::Up);
            beats(r, 3);
        };
        let mut r = Rings::new();
        tap(&mut r);
        beats(&mut r, 400);
        assert_eq!(beats(&mut r, 300), 0);
        let mut again = Rings::new();
        again.load(&r.save());
        assert!(again.view().deaf);
        tap(&mut again);
        assert!(beats(&mut again, 300) > 0);
    }
    #[test]
    fn a_pen_presses_hard_in_the_middle_and_softly_at_the_edge() {
        let high = |x: f32| {
            let mut r = Rings::new();
            r.touch(Touch::Down(x, PIVOT[1]));
            let mut jet = 0;
            for _ in 0..30 {
                r.step(&Tune::default());
                jet = jet.max(r.view().tank.pump[1].jet);
            }
            (r.view().press[1], jet)
        };
        let (middle, edge) = (high(PADS), high(PADS + 1.15));
        assert_eq!(middle.0, 1.);
        assert!(edge.0 < 0.4 && edge.1 * 3 < middle.1, "{middle:?} {edge:?}");
        // beside it lets go, on the other one it presses that
        let mut r = Rings::new();
        r.touch(Touch::Down(PADS, PIVOT[1]));
        for (x, press) in [(PADS, [0., 1.]), (0., [0.; 2]), (-PADS, [1., 0.])] {
            r.touch(Touch::Move(x, PIVOT[1]));
            go(&mut r, 0, 12);
            assert_eq!(r.view().press, press);
        }
    }
    #[test]
    fn the_arrows_turn_it_over_and_so_does_a_hand() {
        let hung = || {
            let mut r = Rings::new();
            (0..3).for_each(|k| tank_hang(&mut r.state.tank, k, k));
            r
        };
        let hang = |r: &Rings| r.view().tank.ring.iter().filter(|r| r.peg >= 0).count();
        let mut r = hung();
        r.touch(Touch::Down(0.4, -2.4));
        go(&mut r, 0, 3);
        r.touch(Touch::Up);
        let (mut far, mut least) = (0f32, 3);
        for _ in 0..300 {
            go(&mut r, 0, 1);
            (far, least) = (far.max(r.view().angle.abs()), least.min(hang(&r)));
        }
        // on the way back one may fall on a peg again
        assert!(far > 3. && r.view().angle == 0. && least == 0, "{far} {least}");
        // over the head of the case, about the level axis
        let mut r = hung();
        for i in 0..150 {
            let (s, c) = libm::sincosf(PI * (i as f32 / 60.).min(1.));
            r.swung([0., -c, s], [0., -s, -c], 0.);
            go(&mut r, 0, 1);
        }
        assert_eq!(hang(&r), 0);
        assert!(r.view().tank.ring.iter().all(|r| r.p[1] > fx(3.)), "they lie on the lid");
        for _ in 0..200 {
            r.swung([0., -1., 0.], [0., 0., -1.], 0.);
            go(&mut r, 0, 1);
        }
        assert!(r.view().tank.ring.iter().all(|r| r.p[1] < fx(3.)), "and on the floor");
        go(&mut r, 0, 2000);
        assert!(r.rest());
    }
    #[test]
    fn it_turns_with_the_finger_and_stands_up_again() {
        let mut r = Rings::new();
        let at = |a: f32| (PIVOT[0] - 4. * libm::sinf(a), PIVOT[1] + 4. * libm::cosf(a));
        for turns in [2.8, -2.8, 9.] {
            r.touch(Touch::Down(at(0.).0, at(0.).1));
            for i in 0..=120 {
                let (x, y) = at(turns * i as f32 / 120.);
                r.touch(Touch::Move(x, y));
                r.step(&Tune::default());
            }
            for _ in 0..30 {
                r.step(&Tune::default());
            }
            // less by the slack that a trembling pen has
            let off = r.view().angle - turns;
            let off = off - TAU * libm::roundf(off / TAU);
            assert!(off.abs() < 0.1, "{turns}: {off}");
            r.touch(Touch::Up);
            for _ in 0..90 {
                r.step(&Tune::default());
            }
            assert_eq!(r.view().angle, 0.);
        }
    }
    fn go(r: &mut Rings, keys: u16, steps: u32) -> usize {
        r.keys(keys);
        (0..steps)
            .map(|_| {
                r.step(&Tune::default());
                r.events().iter().filter(|e| matches!(e.sound, Sound::Snap | Sound::Tap)).count()
            })
            .sum()
    }
    fn turn_to(r: &mut Rings, angle: f32, steps: u32) {
        let at = |a: f32| Touch::Move(PIVOT[0] - 4. * libm::sinf(a), PIVOT[1] + 4. * libm::cosf(a));
        r.touch(Touch::Down(PIVOT[0], PIVOT[1] + 4.));
        for i in 0..=steps {
            r.touch(at(angle * i as f32 / steps as f32));
            r.step(&Tune::default());
        }
    }
    #[test]
    fn a_pen_that_trembles_beside_the_middle_does_not_shake_it() {
        for far in [0.25, 0.5, 1., 3.] {
            let mut r = Rings::new();
            r.touch(Touch::Down(0., PIVOT[1] + far));
            for i in 0..30 {
                r.touch(Touch::Move(0.01 * i as f32, PIVOT[1] + far));
                r.step(&Tune::default());
            }
            let held = r.view().angle;
            assert!(held.abs() > 0.01 && held.abs() < 0.12, "{far}: {held}");
            for i in 0..120 {
                r.touch(Touch::Move(0.27 + 0.03 * (i % 3) as f32, PIVOT[1] + far + 0.03 * (i % 2) as f32));
                r.step(&Tune::default());
                assert!((r.view().angle - held).abs() < 0.02, "{far}");
            }
        }
    }
    #[test]
    fn let_go_it_swings_back_without_a_jerk() {
        for angle in [0.6, 1.5, 3.0] {
            let mut r = Rings::new();
            turn_to(&mut r, angle, 60);
            for _ in 0..20 {
                r.touch(Touch::Move(PIVOT[0] - 4. * libm::sinf(angle), PIVOT[1] + 4. * libm::cosf(angle)));
                r.step(&Tune::default());
            }
            r.touch(Touch::Up);
            let (mut was, mut fast) = (r.view().angle, 0.);
            for i in 0..90 {
                r.step(&Tune::default());
                let now = r.view().angle - was;
                assert!((now - fast).abs() < 0.075 && now.abs() < 0.14, "{angle}, step {i}: {fast} {now}");
                (was, fast) = (r.view().angle, now);
            }
            assert_eq!(was, 0.);
        }
    }
    #[test]
    fn a_throw_runs_on_when_the_pen_leaves() {
        let mut r = Rings::new();
        turn_to(&mut r, 1.2, 12);
        let far = r.view().angle;
        // it may only bounce, so that it has left is told late
        go(&mut r, 0, 3);
        assert!(r.view().angle > far + 0.2);
        r.touch(Touch::Up);
        go(&mut r, 0, 3);
        assert!(r.view().angle > far + 0.3);
        go(&mut r, 0, 120);
        assert_eq!(r.view().angle, 0.);
    }
    #[test]
    fn shaken_again_and_again_it_never_leaps_and_the_rings_do_not_wander_to_one_side() {
        for gap in [3, 7, 20, 170] {
            let mut r = Rings::new();
            let (mut was, mut left, mut right) = ([0.; 2], 0, 0);
            for _ in 0..60 {
                for k in 0..gap {
                    go(&mut r, if k == 0 { X } else { 0 }, 1);
                    let now = [r.view().jolt(), r.view().hop()];
                    assert!((now[0] - was[0]).abs() < 0.22 && (now[1] - was[1]).abs() < 0.16, "{gap}: {was:?} {now:?}");
                    was = now;
                }
                for g in &r.view().tank.ring {
                    left += (g.p[0] < 0) as u32;
                    right += (g.p[0] > 0) as u32;
                }
            }
            assert!(left > 120 && right > 120, "{gap}: {left} {right}");
            go(&mut r, 0, 60);
            assert_eq!((r.view().jolt(), r.view().hop()), (0., 0.));
        }
    }
    #[test]
    fn a_ring_that_dances_on_a_peg_is_not_heard_every_time() {
        let mut r = Rings::new();
        let mut snaps = 0;
        for _ in 0..60 {
            snaps += go(&mut r, X, 1) + go(&mut r, 0, 19);
        }
        assert!(snaps <= 40, "{snaps}");
    }
    #[test]
    fn whatever_was_done_everything_lies_still_soon() {
        for seed in 0..40u32 {
            let (mut r, mut s) = (Rings::new(), seed * 7919 + 7);
            for _ in 0..40 {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                let keys = [0, Y, A, Y | A, LEFT, RIGHT, UP, X, DOWN, B][(s >> 16) as usize % 10];
                go(&mut r, keys, 2 + (s >> 24) % 50);
            }
            // also when it is leaned all the while
            let lean = if seed % 3 == 0 { LEFT } else { 0 };
            go(&mut r, lean, 600);
            let lies = r.view().tank.ring;
            go(&mut r, lean, 60);
            assert_eq!(lies, r.view().tank.ring, "{seed}");
            assert_eq!(r.rest(), lean == 0, "{seed}");
        }
    }
    #[test]
    fn a_knock_on_the_pane_is_heard_once_and_felt() {
        let mut r = Rings::new();
        go(&mut r, 0, 200);
        let near = r.view().tank.ring[7].p.map(|v| v as f32 / 65536.);
        r.touch(Touch::Down(near[0], near[1]));
        assert_eq!(go(&mut r, 0, 4), 0);
        r.touch(Touch::Up);
        assert_eq!(go(&mut r, 0, 1), 1);
        assert_eq!(r.view().tank.bubble.iter().filter(|b| b.size > 0).count(), 1);
        assert_eq!(go(&mut r, 0, 12), 0);
        assert!(r.view().tank.ring[7].p[1] as f32 / 65536. > near[1] + 0.1);
        assert_eq!(r.view().angle, 0.);
        // a finger that turns it does not knock
        turn_to(&mut r, 1., 30);
        r.touch(Touch::Up);
        assert_eq!(r.events().iter().filter(|e| e.sound == Sound::Tap).count() + go(&mut r, 0, 1), 0);
        go(&mut r, 0, 900);
        assert!(r.rest());
    }
    #[test]
    fn a_hand_catches_it_while_it_turns_over_and_holds_it_against_the_button() {
        let mut r = Rings::new();
        go(&mut r, UP, 30);
        let angle = r.view().angle;
        assert!(angle > 1.);
        r.touch(Touch::Down(PIVOT[0] - 3. * libm::sinf(angle), PIVOT[1] + 3. * libm::cosf(angle)));
        go(&mut r, 0, 30);
        assert!((r.view().angle - angle).abs() < 0.01 && r.view().over == 0);
        go(&mut r, UP, 30);
        assert!((r.view().angle - angle).abs() < 0.01);
        r.touch(Touch::Up);
        go(&mut r, 0, 90);
        assert_eq!((r.view().angle, r.view().hangs), (0., [0.; 2]));
        // and undisturbed it comes round, also from where it leaned
        for lean in [0, LEFT, RIGHT] {
            go(&mut r, lean, 60);
            let from = r.view().angle;
            go(&mut r, lean | UP, 1);
            go(&mut r, lean, 112);
            assert!((r.view().angle - from).abs() < 0.03, "{from} {}", r.view().angle);
        }
    }
    #[test]
    fn put_away_it_stands_up_at_once() {
        for (keys, before) in [(UP, 1), (UP, 40), (UP, 70), (X, 2), (X, 20), (Y | A, 9), (LEFT, 50)] {
            let mut r = Rings::new();
            go(&mut r, keys, before);
            for _ in 0..28 {
                r.put_down();
                go(&mut r, 0, 1);
            }
            assert!(r.view().angle.abs() < 0.04 && r.view().shake == 0, "{keys} {before}: {}", r.view().angle);
        }
    }
    #[test]
    fn what_hung_on_the_pegs_hangs_there_again() {
        let mut r = Rings::new();
        assert!(r.load(&[1, 6, 1, 1, 0, 2, 3, 3, 0, 1]));
        let pegs = r.view().tank.ring.map(|g| g.peg);
        assert_eq!(pegs, [0, 0, -1, 1, 2, 2, -1, 0]);
        go(&mut r, 0, 400);
        assert_eq!(r.view().tank.ring.map(|g| g.peg), pegs);
        assert!(r.rest());
        assert_eq!(r.save(), [1, 6, 1, 1, 0, 2, 3, 3, 0, 1]);
    }
    fn on_the_right(r: &Rings) -> [bool; 8] {
        r.view().tank.ring.each_ref().map(|g| g.p[0] > 0)
    }
    #[test]
    fn turned_over_again_and_again_the_heap_lies_left_and_right_in_turn() {
        let mut r = Rings::new();
        for k in 0..6 {
            go(&mut r, UP, 1);
            go(&mut r, 0, 300);
            assert_eq!(on_the_right(&r), [k % 2 == 0; 8], "{k}");
        }
    }
    /// With the button and with the console
    #[test]
    fn a_heap_comes_apart_when_it_is_shaken() {
        for button in [true, false] {
            let (mut crossed, mut splashes, plays) = (0, 0, 24);
            for seed in 0..plays {
                let mut r = Rings::new();
                go(&mut r, Y, seed);
                for _ in 0..1 + seed % 2 {
                    go(&mut r, UP, 1);
                    go(&mut r, 0, 300);
                }
                let from = on_the_right(&r);
                for k in 0..45 {
                    if !button && k % 3 == 0 {
                        r.shake(0.7);
                    }
                    go(&mut r, if button && k == 0 { X } else { 0 }, 1);
                    splashes += r.events().iter().filter(|e| e.sound == Sound::Roll).count() as u32;
                }
                go(&mut r, 0, 300);
                crossed += on_the_right(&r).iter().zip(from).filter(|(a, b)| **a != *b).count();
            }
            assert_eq!(splashes, plays * 2, "{button}");
            // two of eight each time, at least
            assert!(crossed as u32 > plays * 2, "{button}: {crossed}");
        }
    }
    #[test]
    fn rings_can_be_caught() {
        let mut r = Rings::new();
        let mut most = 0;
        for i in 0..60 * 60 * 2 {
            r.keys(match i % 150 {
                0..=12 => Y,
                75..=87 => A,
                _ => 0,
            });
            r.step(&Tune::default());
            most = most.max(r.view().tank.ring.iter().filter(|g| g.peg >= 0).count());
        }
        assert!(most >= 1);
        // turned over, they all fall off
        r.keys(0);
        r.invert();
        for _ in 0..300 {
            r.step(&Tune::default());
        }
        assert!(r.view().tank.ring.iter().filter(|g| g.peg >= 0).count() < most, "{most}");
    }
}
