// SPDX-License-Identifier: MIT
//! Four switches on 1.905 cm centres, Y X B A from the left. There are four kinds: linear, tactile, clicky, click bar. At first each is of
//! another kind; a touch of the name below a switch changes that one for the next kind, UP and DOWN change all: mixed, or all of one.
//! The origin is in the middle of the row. Press anywhere on a cap: off its middle it leans. A finger that slides along the row
//! presses one after the other. Hardware keys can chord, the circle pad presses the last one as hard as it is pushed, and keeps it.
//! Draw travel x in mm and the tilt of the cap, and `pulled`: how far a switch is out of its place while it is changed.
//! Tap, Snap, Bottom, Return, Release carry the kind of the switch, Open and Shut are one that is pulled out and pushed in.
//! `traced` says how much of the force of each kind the last press of it has felt, for the curves on the paper.
//! The slide switch at SLIDE is for the lamp: off, on, with the music. The one at PLAYER makes the caps the keys of a player; LEFT and
//! RIGHT push it too. Neither asks the other.
//! As keys of a player they act once, at the snap: pause, previous, next, star. There a finger has one key until it is lifted, and B
//! acts when it is let go, because holding it puts the toy back.
//! Brightness is glow plus the corresponding flash.
//! Drag the ring or key on the mat. In the hand see chain.rs for the two bearings and contacts.
//! Both slide switches and the kinds persist. Spring travel, ring and finger state do not.
mod chain;
use super::*;
pub use chain::Hanging;
use phys::parts::*;
pub type Keys = Toy<KeyRing>;
pub const PITCH: f32 = 1.905;
/// Middle of the slide switch, and how far apart its places are
pub const SLIDE: [f32; 2] = [-3.0, 1.40];
pub const STEP: f32 = 0.34;
/// The other one, with two places
pub const PLAYER: [f32; 2] = [3.2, 1.40];
/// Where the ring goes through the thing
pub const LUG: [f32; 2] = [3.45, 2.17];
/// Its size, the length of the key from where that hangs, and half the width of the key
const ROUND: f32 = 1.;
const LONG: f32 = 3.84;
const WIDE: f32 = 0.45;
/// Degrees that the ring turns, to the right and to the left, until the wire lies against the thing
pub const SWING: [f32; 2] = [-14., 10.];
/// A finger that lies still trembles by less to either side, in cm: one point of the lower screen
const SLACK: f32 = 0.035;
/// Nearly half a cap beside a cap a finger is off it. From there it has to come back over it to press again.
const OFF: f32 = 1.4;
const OVER: f32 = 0.95;
/// All kinds, and how fast one is changed for another, in a step
pub const KINDS: usize = 4;
const CHANGE: f32 = 1. / 32.;
/// Presses a key as far as it goes, in gf
const FULL: f32 = 190.;
/// What a finger has
#[derive(Clone, Copy, PartialEq)]
pub enum Hand {
    Key(usize),
    Slide,
    Player,
    /// The name below a switch
    Name(usize),
    Ring,
    /// The key on it
    Steel,
}
/// A finger on the ring or on the key, in degrees
#[derive(Default)]
struct Pull {
    /// How far along the key it is, in cm from the middle of the ring
    out: f32,
    /// Where it would have it, and the same without its trembling
    want: f32,
    led: f32,
    /// How far it goes in a step, and the steps since its last place
    speed: f32,
    since: f32,
    /// How far the ring has gone on while it is not certain that the finger has left
    ahead: f32,
}
pub struct KeyRing {
    pub switches: [Sw; 4],
    pub lean: [[f32; 2]; 4],
    pub flash: [f32; 4],
    pub glow: f32,
    /// 0 lamp off, 1 lamp on, 2 with the music
    pub lamp: u8,
    /// The caps are the keys of a player
    pub player: bool,
    /// Where the slide switches are seen, 0 to 2 and 0 to 1
    pub knob: f32,
    pub other: f32,
    /// Of which kind the switches are, and which are wanted
    pub kinds: [u8; 4],
    to: [u8; 4],
    /// 0: in its place; up to 1 it is changed; less than 0 it waits for its turn
    change: [f32; 4],
    /// From where to where, in mm, the last press of a switch of each kind went down and came back
    pub traced: [[f32; 2]; KINDS],
    /// The circle pad has pressed one: somebody wants to know it
    pub slow: bool,
    pub tail: f32,
    pub tail_v: f32,
    chain: chain::Chain,
    force: [f32; 4],
    fading: bool,
    hand: Option<Hand>,
    /// The finger is over its key
    on: bool,
    pull: Pull,
    last: usize,
    /// The key that the circle pad has
    pushed: Option<usize>,
    /// B has closed and acts when it is let go
    due: bool,
}
impl Default for KeyRing {
    fn default() -> Self {
        KeyRing {
            switches: Default::default(),
            lean: Default::default(),
            flash: Default::default(),
            glow: 0.,
            lamp: 2,
            player: false,
            knob: 2.,
            other: 0.,
            kinds: MIXED,
            to: MIXED,
            change: [0.; 4],
            traced: [[0.; 2]; KINDS],
            slow: false,
            tail: 0.,
            tail_v: 0.,
            chain: Default::default(),
            force: [0.; 4],
            fading: false,
            hand: None,
            on: false,
            pull: Pull::default(),
            last: 1,
            pushed: None,
            due: false,
        }
    }
}
/// One of each
const MIXED: [u8; 4] = [0, 1, 2, 3];
fn middle(k: usize) -> f32 {
    (k as f32 - 1.5) * PITCH
}
impl Toy<KeyRing> {
    /// Is there something for a finger?
    pub fn has(&self, x: f32, y: f32) -> bool {
        self.state.under([x, y]).is_some()
    }
    /// What the finger has that is there now
    pub fn held(&self) -> Option<Hand> {
        self.state.hand
    }
    /// It goes back: B, which was held for that, does nothing more.
    pub fn put_down(&mut self) {
        self.state.due = false;
    }
}
/// The force of a switch over its way, down or up: straight from one of these points to the next, mm and gf
pub fn force(kind: usize, down: bool) -> [[f32; 2]; 6] {
    let all = if down { &DOWN_CURVE } else { &UP_CURVE };
    all[kind.min(KINDS - 1)].map(|p| [p.x, p.f])
}
impl KeyRing {
    /// How far a switch is on its way: 0 in its place, 1 changed. It goes out and comes back in between.
    pub fn pulled(&self, k: usize) -> f32 {
        self.change[k].max(0.)
    }
    /// All of them for the next set, or the one before: mixed, or all of one kind
    fn set(&mut self, by: usize) {
        let sets = |n: usize| if n == 0 { MIXED } else { [n as u8 - 1; 4] };
        // from a mixture of one's own it begins at the first
        let now = (0..=KINDS).find(|&n| sets(n) == self.to);
        self.to = sets(now.map_or(0, |n| (n + by) % (KINDS + 1)));
        for k in 0..4 {
            if self.change[k] == 0. && self.to[k] != self.kinds[k] {
                self.change[k] = -0.24 * k as f32 - f32::EPSILON;
            }
        }
    }
    fn swap(&mut self, o: &mut Events) {
        for k in 0..4 {
            let pan = (k as f32 - 1.5) * 0.22;
            let c = &mut self.change[k];
            if *c == 0. && self.to[k] != self.kinds[k] {
                *c = -f32::EPSILON;
            }
            if *c == 0. {
                continue;
            }
            let was = *c;
            *c += CHANGE;
            if was <= 0. && *c > 0. {
                o.hit(Sound::Open, 0.7, pan, k as u8);
            }
            if was < 0.5 && *c >= 0.5 {
                self.kinds[k] = self.to[k];
            }
            if *c >= 1. {
                *c = 0.;
                o.hit(Sound::Shut, 0.8, pan, k as u8);
            }
        }
    }
    fn under(&self, [x, y]: [f32; 2]) -> Option<Hand> {
        if (x - SLIDE[0]).abs() < 1. && y > 1. && y < 2.1 {
            return Some(Hand::Slide);
        }
        if (x - PLAYER[0]).abs() < 0.8 && y > 1. && y < 2.1 {
            return Some(Hand::Player);
        }
        if x.abs() < 2. * PITCH && y.abs() < 1. {
            return Some(Hand::Key(((x / PITCH + 2.) as usize).min(3)));
        }
        if x.abs() < 2. * PITCH && y < -1. && y > -1.75 {
            return Some(Hand::Name(((x / PITCH + 2.) as usize).min(3)));
        }
        // seen from the middle of the ring as it lies now
        let (s, c) = libm::sincosf(self.tail.to_radians());
        let (u, v) = (x - LUG[0], y - LUG[1]);
        let (u, v) = (u * c + v * s, v * c - u * s - ROUND);
        let room = 0.35;
        let ring = dist([u, v]) < (ROUND + room) * (ROUND + room);
        let (s, c) = libm::sincosf(self.chain.swing);
        let (u, v) = (-c * u - s * v, c * v - s * u);
        let key = u > ROUND - room && u < ROUND + LONG + room && v.abs() < WIDE + room;
        if y < LUG[1] - 0.1 && x < 4.4 {
            None
        } else if key {
            Some(Hand::Steel)
        } else {
            ring.then_some(Hand::Ring)
        }
    }
    /// The middle of the ring on the mat
    fn hoop(&self) -> [f32; 2] {
        let (s, c) = libm::sincosf(self.tail.to_radians());
        [LUG[0] - ROUND * s, LUG[1] + ROUND * c]
    }
    /// What the finger has goes on: another key of the row, or its own is left
    fn finger(&mut self, i: &Input) {
        if i.down {
            self.hand = self.under(i.start);
            self.on = true;
            let c = self.hoop();
            let (out, at) = match self.hand {
                Some(Hand::Steel) => {
                    (libm::hypotf(i.pos[0] - c[0], i.pos[1] - c[1]), self.tail + self.chain.swing.to_degrees())
                }
                _ => (0., self.tail),
            };
            self.pull = Pull { out, want: at, led: at, ..Pull::default() };
        }
        let (Some(Hand::Key(mut k)), true) = (self.hand, i.held) else { return };
        let [x, y] = i.pos;
        let n = ((x / PITCH + 2.).max(0.) as usize).min(3);
        // two thumbs that take turns are one touch that jumps
        let jumps = dist(i.delta) > 1.5 * 1.5 && y.abs() < OVER;
        if n != k && (jumps || !self.player && (x - middle(k)).abs() > PITCH / 2. + 0.12) {
            k = n;
            self.hand = Some(Hand::Key(k));
            self.on |= jumps;
        }
        let far = (x - middle(k)).abs().max(y.abs());
        self.on = if self.on { far < OFF } else { far < OVER && !self.player };
    }
    fn slide(&mut self, to: i32, o: &mut Events) {
        let to = to.clamp(0, 2) as u8;
        if to != self.lamp {
            self.lamp = to;
            o.hit(Sound::Lever, 0.8, -0.5, 5);
        } else {
            o.hit(Sound::Stop, 0.4, -0.5, 5);
        }
    }
    fn plays(&mut self, to: bool, o: &mut Events) {
        if to != self.player {
            (self.player, self.due) = (to, false);
            o.hit(Sound::Lever, 0.8, 0.5, 5);
        } else {
            o.hit(Sound::Stop, 0.4, 0.5, 5);
        }
    }
    fn act(k: usize, o: &mut Events) {
        o.act([Action::Pause, Action::Previous, Action::Next, Action::Star][k]);
    }
    fn ring(&mut self, i: &Input, o: &mut Events) {
        if self.chain.flies(i, o) {
            self.tail *= 0.9;
            self.tail_v = 0.;
            return;
        }
        let push = self.chain.push(i);
        let (old, hoop) = (self.tail, self.hoop());
        let (steel, p) = (self.hand == Some(Hand::Steel), &mut self.pull);
        let hand = steel || self.hand == Some(Hand::Ring);
        let mut led = None;
        if hand && i.held {
            // about the eye goes the ring, about the middle of the ring the key
            let c = if steel { hoop } else { LUG };
            let far = libm::hypotf(i.pos[0] - c[0], i.pos[1] - c[1]);
            p.since += 1.;
            if i.quiet == 0 {
                p.want += i.turn(c[0], c[1]).to_degrees();
                let (off, slack) = (p.want - p.led, (SLACK / far.max(0.5)).to_degrees());
                let by = off - off.clamp(-slack, slack);
                p.led += by;
                p.speed += (by / p.since - p.speed) * 0.5;
                (p.since, p.ahead) = (0., 0.);
            } else if i.quiet < 6 {
                p.ahead += p.speed;
            }
            let at = p.led + p.ahead;
            let ring = if steel {
                led = Some(at.to_radians());
                // drawn along, the key takes the ring with it
                let slip = far - p.out;
                let slip = slip - slip.clamp(-SLACK, SLACK);
                old + (slip * libm::cosf(at.to_radians())).to_degrees() * 0.5
            } else {
                at
            };
            self.tail_v = (ring.clamp(SWING[0], SWING[1]) - old) * 60.;
        } else if hand && i.cancel {
            self.tail_v = 0.;
        } else {
            let rub = 7.;
            // the key pulls at the wire where it hangs
            let v = self.tail_v * 0.90
                - 83. * (push[0] + push[1] * 0.38 * libm::cosf(self.tail.to_radians() + self.chain.swing));
            self.tail_v = if v.abs() <= rub { 0. } else { v - rub.copysign(v) };
        }
        self.tail_v = self.tail_v.clamp(-900., 900.);
        let to = self.tail + self.tail_v / 60.;
        let end = to.clamp(SWING[0], SWING[1]);
        if to == end && end != SWING[0] && end != SWING[1] {
            self.tail = to;
        } else {
            // only what comes from away from the stop knocks
            let comes = (self.tail - end).abs() > 0.01;
            if comes && self.tail_v.abs() > 30. {
                self.chain.knock(o, self.tail_v.to_radians().abs() * 1.6);
                o.hit(Sound::Knock, self.tail_v.abs() / 420., 0.5, 4);
            }
            self.tail = end;
            self.tail_v = if hand || !comes || self.tail_v.abs() < 120. { 0. } else { self.tail_v * -0.3 };
        }
        self.chain.slide(o, push, [old, self.tail].map(f32::to_radians), led);
    }
}
/// In what is written down: it knows two slide switches; and `MIXED` in two bits each
const SAID: u8 = 0x80;
const ORDER: u8 = 0b1110_0100;
impl Rules for KeyRing {
    const ID: u8 = 1;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        self.finger(i);
        let on_knob = (i.pos[0] - SLIDE[0]) / STEP + 1.;
        if self.hand == Some(Hand::Slide) && !i.cancel {
            let there = libm::roundf(on_knob).clamp(0., 2.);
            if i.drag {
                // half a place further than the middle between two, or a pen on the border makes it chatter
                if there != self.lamp as f32 && (on_knob - self.lamp as f32).abs() > 0.65 {
                    self.slide(there as i32, o);
                }
            } else if i.up {
                // a tap on the knob itself pushes it on, from the end back to the beginning
                let to = if there == self.lamp as f32 { (self.lamp as i32 + 1) % 3 } else { there as i32 };
                self.slide(to, o);
            }
        }
        let on_other = (i.pos[0] - PLAYER[0]) / STEP;
        if self.hand == Some(Hand::Player) && !i.cancel {
            if i.drag {
                if on_other.abs() > 0.15 && (on_other > 0.) != self.player {
                    self.plays(on_other > 0., o);
                }
            } else if i.up {
                self.plays(!self.player, o);
            }
        }
        if i.press(LEFT) || i.press(RIGHT) {
            self.plays(i.press(RIGHT), o);
        }
        if let (Some(Hand::Name(k)), true) = (self.hand, i.tap()) {
            self.to[k] = (self.to[k] + 1) % KINDS as u8;
        }
        if i.press(UP) || i.press(DOWN) {
            self.set(if i.press(DOWN) { 1 } else { KINDS });
        }
        self.swap(o);
        approach(&mut self.knob, self.lamp as f32, 0.25);
        approach(&mut self.other, self.player as u8 as f32, 0.25);
        if self.due && !i.key(B) {
            KeyRing::act(2, o);
            self.due = false;
        }
        let want = match self.lamp {
            0 => 0.,
            1 => 0.5,
            _ if t.playing => 0.34 + t.level * 0.46 + t.beat * 0.12,
            _ => 0.34,
        };
        // it swells and sinks with the music: a lamp that jumps with each beat blinks
        let rate = if want > self.glow { 0.12 } else { 0.06 };
        follow(&mut self.glow, want, rate);
        let pad = i.pad[0].abs().max(i.pad[1].abs());
        self.pushed = self.pushed.or(Some(self.last)).filter(|_| pad > 0.15);
        for (k, key) in [Y, X, B, A].into_iter().enumerate() {
            let pan = (k as f32 - 1.5) * 0.22;
            let touch = self.hand == Some(Hand::Key(k)) && (i.held && self.on || i.down) && !i.cancel;
            let mut lean = [0.; 2];
            self.force[k] = 0.;
            if self.pushed == Some(k) {
                (self.force[k], lean) = ((pad - 0.15) * 160., i.pad);
            }
            if i.key(key) || i.press(key) {
                self.force[k] = FULL;
                self.last = k;
            }
            if touch {
                (self.force[k], lean) = (FULL, [axis(i.pos[0] - middle(k)), axis(i.pos[1])]);
                self.last = k;
            }
            for (l, to) in self.lean[k].iter_mut().zip(lean) {
                follow(l, to, 0.35);
            }
            follow(&mut self.flash[k], 0., 0.16);
            let kind = self.kinds[k] as usize;
            if self.change[k] > 0. {
                self.force[k] = 0.;
            }
            let s = &mut self.switches[k];
            let from = s.x;
            for _ in 0..4 {
                if s.x == 0. && self.force[k] == 0. {
                    break;
                }
                let flags = sw_step(s, kind as i32, self.force[k], DT) as i32;
                for (flag, sound) in [
                    (SW_TOUCHED, Sound::Tap),
                    (SW_SNAPPED, Sound::Snap),
                    (SW_BOTTOM, Sound::Bottom),
                    (SW_RETURNED, Sound::Return),
                    (SW_TOP, Sound::Release),
                ] {
                    if flags & flag == 0 {
                        continue;
                    }
                    o.hit(sound, 0.25 + s.v.abs() / 185., pan, kind as u8);
                    if flag == SW_SNAPPED && self.lamp > 0 {
                        self.flash[k] = 1.;
                    }
                    if flag == SW_SNAPPED && self.player {
                        if key == B && i.key(B) {
                            self.due = true;
                        } else {
                            KeyRing::act(k, o);
                        }
                    }
                }
            }
            // the pen on the paper: down as far as it goes, and back from there
            let [down, up] = &mut self.traced[kind];
            if s.x > from {
                if from == 0. || *up < *down {
                    *down = from;
                }
                *down = down.max(s.x);
                *up = *down;
            } else if s.x < from {
                *up = up.min(s.x);
            }
        }
        self.ring(i, o);
        self.slow |= self.pushed.is_some();
        if i.up {
            self.hand = None;
        }
        self.fading = self.glow != want;
    }
    fn idle(&self) -> bool {
        !self.fading
            && self.tail_v == 0.
            && self.chain.idle()
            && self.knob == self.lamp as f32
            && self.other == self.player as u8 as f32
            && self.change == [0.; 4]
            && self.to == self.kinds
            && self.flash == [0.; 4]
            && self.lean == [[0.; 2]; 4]
            && self.switches.iter().all(|s| s.x == 0.)
    }
    fn encode(&self) -> [u8; 8] {
        let kinds = self.to.iter().rev().fold(0, |a, k| a << 2 | k);
        // nothing changed is nothing written, as before there was a choice
        [SAID | self.lamp | (self.player as u8) << 2, kinds ^ ORDER, 0, 0, 0, 0, 0, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        // one slide switch was for both once: off, lit with the music, and that as a player
        (self.lamp, self.player) = match b[0] {
            0 => (0, false),
            n if n & SAID == 0 => (2, n == 2),
            n => ((n & 3).min(2), n & 4 != 0),
        };
        (self.knob, self.other) = (self.lamp as f32, self.player as u8 as f32);
        self.kinds = [0, 2, 4, 6].map(|n| (b[1] ^ ORDER) >> n & 3);
        self.to = self.kinds;
    }
}
