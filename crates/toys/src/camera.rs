// SPDX-License-Identifier: MIT
//! Body 10.7 x 5.3 cm. Shutter (-2.25,2.65), flash (3.55,-0.22), eye (-0.2,2.03).
//! Thumb wheel at WHEEL, lying: a place on it is given by x and, instead of the height, by how far it lies from the hand.
//! It turns one way; a pawl holds it at the last tooth, so a hand that goes back and forth or trembles gains nothing.
//! A shutter, X winds eight teeth or hold, Y finder (B goes back from it), up flash, down print, left and right or a tap on the
//! card turn it over: then its lens looks at the hand that holds it.
//! Tapping the print at the right (x beyond 5.35) opens the drawer, the cord above it swings when it is flicked.
//! Draw wheel + give radians, press, eye and turn 0..1, blade and burst frames.
//! Draw cord.p in 20.12 cm in the same space as the body, `cords[0]` for who sees its lens and `cords[1]` for who stands behind it: a
//! console that leans has another side of it down for each of them.
//! Lamp follows charge, Flash is emitted only at full charge. While the button is down and nothing sees yet the lamp blinks.
//! Pressed, it asks for a photograph with TakePhoto and waits. Then `fire` when the eye of the console is open, `taken` when the
//! picture is there, only now the frame counts, or `failed`. `give_back` if it could not be kept.
//! After 27 pictures the film runs on to its end and stops. Another camera comes out of its box: `fresh` counts down.
use super::*;
use phys::camera::*;
pub type Camera = Toy<FilmCamera>;
const TIES: [[i32; 3]; 2] = [[22600, 4900, 0], [22600, -4900, 0]];
/// Middle and radius of the thumb wheel
pub const WHEEL: [f32; 2] = [-3.95, 2.6];
const RADIUS: f32 = 1.12;
const TOOTH: f32 = TAU / 24.;
/// What the cord weighs in a step (`cord_step` has it for a camera that stands), and what a console that leans by 30 degrees adds
const WEIGHT: f32 = 140.;
const SLIPS: f32 = 80.;
/// Steps: another camera comes, and one blink of the lamp while it waits
pub const FRESH: u16 = 600;
const BLINK: u16 = 60;
/// Steps: so long a loaded flash waits for its picture
const LOADED: u16 = 240 * 90;
pub struct FilmCamera {
    pub left: u8,
    pub wind: f32,
    pub wheel: f32,
    /// How far the wheel gives when it is pushed against its pawl or its stop
    pub give: f32,
    pub wound: bool,
    pub press: f32,
    pub eye: f32,
    pub blade: u8,
    pub burst: u8,
    pub volts: f32,
    pub lamp: f32,
    pub flash: bool,
    pub rewind: u16,
    pub print: bool,
    /// Steps until the new camera stands there, from `FRESH`
    pub fresh: u16,
    /// Its lens looks at the hand; how far it has come round
    pub turned: bool,
    pub turn: f32,
    pub cords: [Cord; 2],
    /// Where down is for it as it stands, in a hand that turns it: x to the right, y up, z to the eye
    down: [f32; 3],
    back: [f32; 3],
    ground: [f32; 3],
    leant: [f32; 2],
    want: f32,
    drive: u8,
    hand: u8,
    clicked: bool,
    /// This stroke of the thumb has felt the stop of the wheel already
    stopped: bool,
    look: bool,
    /// The button was pressed: until the picture is there, how long already; its shutter opens in the next step, or has
    waits: bool,
    pulse: u16,
    fires: bool,
    open: bool,
    quiet: u8,
    flash_ticks: u16,
    minimum: u8,
}
impl Default for FilmCamera {
    fn default() -> Self {
        let mut cord = Cord::default();
        cord_reset(&mut cord, &TIES[0], &TIES[1]);
        Self {
            left: 27,
            wind: 0.,
            wheel: 0.,
            give: 0.,
            wound: false,
            press: 0.,
            eye: 0.,
            blade: 0,
            burst: 0,
            volts: 0.,
            lamp: 0.,
            flash: false,
            rewind: 0,
            print: false,
            fresh: 0,
            turned: false,
            turn: 0.,
            cords: [cord; 2],
            down: UPRIGHT,
            back: [0., 0., -1.],
            ground: UPRIGHT,
            leant: [0.; 2],
            want: 0.,
            drive: 0,
            hand: 0,
            clicked: false,
            stopped: false,
            look: false,
            waits: false,
            pulse: 0,
            fires: false,
            open: false,
            quiet: 0,
            flash_ticks: 0,
            minimum: 0,
        }
    }
}
impl Toy<FilmCamera> {
    pub fn printed(&mut self, present: bool) {
        self.state.print = present;
        self.rest = false;
    }
    /// Away from the eye, and the flash off: it is put back.
    pub fn lower(&mut self) {
        let s = &mut self.state;
        (s.look, s.flash, s.turned) = (false, false, false);
        s.done();
        if s.fresh > 0 {
            (s.fresh, s.left) = (0, 27);
        }
        self.rest = false;
    }
    /// A hand turns it: its cord hangs down where down is now. To be told in every step while it does
    pub fn hangs(&mut self, down: [f32; 3]) {
        (self.state.down, self.state.quiet) = (down.map(finite), 0);
        self.rest = false;
    }
    /// The other axis lets the strap follow the console after the pen stops.
    pub fn back_axis(&mut self, back: [f32; 3]) {
        self.rest &= self.state.back == back;
        self.state.back = back.map(axis);
    }
    /// The hand has turned it round: its other side looks to the hand, and nothing has to move for it. Not while a picture is on its
    /// way
    pub fn turn_over(&mut self) -> bool {
        let s = &mut self.state;
        if s.waits || s.fresh > 0 || s.look {
            return false;
        }
        s.turned = !s.turned;
        s.turn = s.turned as u8 as f32;
        self.rest = false;
        true
    }
    /// The eye of the console sees: the shutter opens now.
    pub fn fire(&mut self) {
        self.state.fires = self.state.waits;
        self.rest = false;
    }
    /// The picture is there, and its frame is used up.
    pub fn taken(&mut self) {
        let s = &mut self.state;
        s.done();
        (s.wound, s.wind) = (false, 0.);
        s.left = s.left.saturating_sub(1);
        if s.left == 0 {
            s.rewind = 1058;
        }
        self.rest = false;
    }
    /// There was no picture: everything is as before the press.
    pub fn failed(&mut self) {
        self.state.done();
        self.rest = false;
    }
    /// The picture was taken, but could not be kept: that was no picture.
    pub fn give_back(&mut self) {
        let s = &mut self.state;
        if s.fresh > 0 || s.left >= 27 {
            return;
        }
        (s.left, s.rewind) = (s.left + 1, 0);
        if !s.waits && s.wind == 0. {
            (s.wound, s.wind) = (true, TAU);
        }
        self.rest = false;
    }
}
impl FilmCamera {
    /// The finger that came down on the wheel is still there.
    pub fn at_wheel(&self) -> bool {
        self.hand == 1
    }
    /// The cord gets a push, most of all in its middle.
    fn flick(&mut self, by: [i32; 3]) {
        for c in &mut self.cords {
            for (k, q) in c.q.iter_mut().enumerate().take(12).skip(1) {
                let far = 6 - (k as i32 - 6).abs();
                (0..3).for_each(|n| q[n] -= far * by[n]);
            }
        }
        self.quiet = 0;
    }
    fn done(&mut self) {
        (self.waits, self.pulse, self.fires, self.open) = (false, 0, false, false);
    }
    /// Somebody has pressed the button and there is no picture yet.
    pub fn waits(&self) -> bool {
        self.waits
    }
    /// Held to the eye, or on its way there
    pub fn looks(&self) -> bool {
        self.look
    }
    /// The way of the thumb along the rim, in radians: the near side of the wheel goes with a finger to -x, the far side to +x.
    fn stroke(i: &Input) -> f32 {
        let far = i.pos[1] - WHEEL[1] > 0.45 * RADIUS;
        i.delta[0] / RADIUS * if far { 1. } else { -1. }
    }
    fn turn(&mut self, pushed: bool, o: &mut Events) {
        if self.wound {
            // the stop is felt once, and again after the thumb has gone back
            if self.want < -0.1 {
                self.stopped = false;
            } else if (self.drive > 0 || self.want > 0.22) && !self.stopped {
                self.stopped = true;
                o.hit(Sound::Knock, 0.7, -0.3, 0);
            }
            let to = if pushed || self.want > 0.05 { 0.05 } else { 0. };
            follow(&mut self.give, to, 0.12);
            self.want *= 0.97;
            self.drive = 0;
        } else {
            if self.drive > 0 && self.want < 0.06 {
                self.want += 0.024;
            }
            let old = (self.wind / TOOTH + 0.001) as u8;
            let most = if self.wind / TOOTH - old as f32 > 0.7 { 0.015 } else { 0.042 };
            let by = self.want.clamp(-0.042, most);
            self.want -= by;
            let to = (self.wind + by).max(old as f32 * TOOTH);
            self.wheel = (self.wheel + to - self.wind) % TAU;
            follow(&mut self.give, if self.wind + by < to - 0.004 { -0.05 } else { 0. }, 0.12);
            self.wind = to;
            let n = (self.wind / TOOTH + 0.001) as u8;
            if n > old {
                self.drive = self.drive.saturating_sub(1);
                o.hit(Sound::Wind, 0.62, -0.25, n);
                if n == 24 {
                    self.wind = TAU;
                    (self.wound, self.stopped) = (true, true);
                    self.drive = 0;
                    o.hit(Sound::Snap, 0.95, -0.25, 0);
                }
            }
        }
        // without the thumb it stops where it is
        if self.hand != 1 && self.drive == 0 {
            self.want *= 0.9;
        }
        if self.want.abs() < 0.002 {
            self.want = 0.;
        }
    }
}
impl Rules for FilmCamera {
    const ID: u8 = 9;
    fn tick(&mut self, i: &Input, _: &Tune<'_>, o: &mut Events) {
        self.blade = self.blade.saturating_sub(1);
        self.burst = self.burst.saturating_sub(1);
        if i.down {
            let [x, y] = i.start;
            self.hand = if x > 5.35 && y > 1. {
                6
            } else if x > 5.35 && self.print {
                5
            } else if y > 1.2 && x < -2.6 {
                1
            } else if y > 1.5 && x < -1.15 {
                2
            } else if (x - 3.55).abs() < 1. && y.abs() < 1.5 {
                3
            } else if y > 1.1 && x.abs() < 1.15 {
                4
            } else if x.abs() < 5.35 && y > -2.7 {
                7
            } else {
                0
            };
        }
        if self.hand == 6 && i.down {
            // away from the hand that flicks it, and a little outwards
            self.flick([110, 0, -190]);
            self.quiet = 0;
            o.hit(Sound::Knock, 0.5, 0.6, 1);
        }
        if self.hand == 3 && i.tap() || i.press(UP) {
            self.flash = !self.flash;
            self.flash_ticks = 0;
            o.hit(Sound::Button, 0.5, 0.4, 0);
        }
        // with the picture on its way that lens stays where it is
        if (i.press(Y) || self.look && i.press(B) || self.hand == 4 && i.tap()) && !(self.waits && self.turned) {
            self.look = !self.look && self.fresh == 0;
            self.turned = false;
        }
        if (self.hand == 7 && i.tap() || i.press(LEFT | RIGHT)) && !self.waits && self.fresh == 0 {
            (self.turned, self.look) = (!self.turned, false);
            self.quiet = 0;
            o.hit(Sound::Knock, 0.5, 0.2, 1);
        }
        if self.hand == 5 && i.tap() || self.print && i.press(DOWN) {
            o.act(Action::Photo);
        }
        if i.down {
            self.want = 0.;
        }
        if self.hand == 1 && i.drag {
            self.want = (self.want + Self::stroke(i)).clamp(-0.3, 0.9);
        }
        if i.down || i.press(X) {
            self.stopped = false;
        }
        if i.press(X) {
            self.drive = 8;
        }
        if i.key(X) {
            self.drive = self.drive.max(2);
        }
        if i.press(A) || self.hand == 2 && i.down {
            self.minimum = 9;
        }
        if i.cancel {
            self.minimum = 0;
        }
        follow(&mut self.eye, self.look as u8 as f32, 0.18);
        follow(&mut self.turn, self.turned as u8 as f32, 0.2);
        for _ in 0..4 {
            let pressed = i.key(A) || self.hand == 2 && i.held || self.minimum > 0;
            self.minimum = self.minimum.saturating_sub(1);
            follow(&mut self.press, pressed as u8 as f32, if pressed { 0.16 } else { 0.22 });
            if !self.clicked && self.press > 0.72 {
                self.clicked = true;
                if self.wound && self.rewind == 0 && self.fresh == 0 && !self.waits {
                    self.waits = true;
                    o.act(Action::TakePhoto { inner: self.turned });
                } else {
                    o.hit(Sound::Button, 0.85, -0.1, 0);
                }
            }
            if self.clicked && self.press < 0.35 {
                self.clicked = false;
                o.hit(Sound::Release, 0.6, -0.1, 0);
            }
            if core::mem::take(&mut self.fires) {
                self.open = true;
                self.blade = 2;
                self.quiet = 0;
                o.hit(Sound::Shutter, 1., 0., 0);
                if self.flash && self.volts > 0.955 {
                    self.burst = 2;
                    self.flash = false;
                    self.volts = 0.15;
                    self.lamp = 0.;
                    o.hit(Sound::Flash, 0.9, 0.2, 0);
                }
            }
            if self.fresh > 0 {
                self.fresh -= 1;
                (self.drive, self.want) = (0, 0.);
                if self.fresh == FRESH / 10 * 7 {
                    (self.left, self.wheel) = (27, 0.);
                    o.hit(Sound::Knock, 0.8, 0., 2);
                }
            } else if self.rewind > 0 {
                self.rewind -= 1;
                self.drive = 0;
                self.want = 0.;
                follow(&mut self.give, 0., 0.12);
                if self.rewind == 888 {
                    o.hit(Sound::Rewind, 0.9, 0., 0);
                }
                if self.rewind < 888 {
                    self.wheel = (self.wheel + 0.05 * (self.rewind as f32 / 90.).clamp(0.1, 1.)) % TAU;
                }
                if self.rewind == 0 {
                    (self.fresh, self.look, self.turned) = (FRESH, false, false);
                    o.hit(Sound::Stop, 0.9, -0.2, 0);
                }
            } else {
                self.turn(i.key(X), o);
            }
            follow(&mut self.volts, if self.flash { 1.05 } else { 0. }, if self.flash { DT / 0.95 } else { DT / 6. });
            if self.flash && self.volts > 0.955 {
                self.flash_ticks += 1;
                if self.flash_ticks > LOADED {
                    self.flash = false;
                }
            }
            let lit = if self.waits && !self.open {
                self.pulse = (self.pulse + 1) % BLINK;
                self.pulse < BLINK / 2
            } else {
                self.flash && self.volts > 0.955
            };
            follow(&mut self.lamp, lit as u8 as f32, 0.08);
        }
        if i.shake > 0. {
            // up, and to one side after the other
            let by = i.jerk();
            self.flick([(by * 70.) as i32, (by.max(0.) * 220.) as i32, (by * 40.) as i32]);
        }
        if i.tilt != self.leant || self.turn != self.turned as u8 as f32 || i.ground != self.ground {
            self.ground = i.ground;
            self.leant = i.tilt;
            self.quiet = 0;
        }
        if self.quiet < 120 {
            self.quiet += 1;
            let mut hard = 0;
            let down = in_frame(self.ground, self.down, self.back);
            // Tilt alone is still available on a desk without a direction sensor.
            let slips = if self.ground == UPRIGHT { SLIPS } else { 0. };
            for (side, c) in self.cords.iter_mut().enumerate() {
                // which way the lowered side of the console is, for who sees the lens and for who does not
                let sees = libm::cosf(self.turn * PI) * if side == 0 { 1. } else { -1. };
                let by = [
                    (i.tilt[0] * slips + down[0] * WEIGHT) * sees,
                    (down[1] + 1.) * WEIGHT,
                    (i.tilt[1] * slips + down[2] * WEIGHT) * sees,
                ]
                .map(|v| v as i32);
                for q in &mut c.q[1..CORD as usize - 1] {
                    (0..3).for_each(|k| q[k] -= by[k]);
                }
                const STILL: [[i32; 4]; 3] = [[4096, 0, 0, 0], [0, 4096, 0, 0], [0, 0, 4096, 0]];
                hard = hard.max(cord_step(c, &TIES[0], &TIES[1], &STILL, &[22323, 11264, 5324]));
            }
            if hard > 450 {
                o.hit(Sound::Knock, hard as f32 / 2600., 0.6, 1);
            }
        }
        if i.up {
            self.hand = 0;
        }
    }
    fn idle(&self) -> bool {
        self.quiet >= 120
            && self.press == 0.
            && self.drive == 0
            && self.rewind == 0
            && self.fresh == 0
            && !self.waits
            && self.turn == self.turned as u8 as f32
            && self.want == 0.
            && self.give == 0.
            && !self.flash
            && self.volts == 0.
            && self.lamp == 0.
            && self.eye == self.look as u8 as f32
    }
    fn encode(&self) -> [u8; 8] {
        let [a, b] = ((self.wind * 1000.) as u16).to_le_bytes();
        [self.left, self.wound as u8, a, b, 0, 0, 0, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.left = if (1..=27).contains(&b[0]) { b[0] } else { 27 };
        self.wound = b[1] == 1;
        self.wind = if self.wound { TAU } else { (u16::from_le_bytes([b[2], b[3]]) as f32 / 1000.).min(TAU - 0.001) };
        self.wheel = self.wind;
    }
}
