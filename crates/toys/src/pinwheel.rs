// SPDX-License-Identifier: MIT
//! Radius 5.30 cm. Catch a vane, drag or flick it off the rim.
//! It lies on its stick, flat before the eye: only when the console leans does the heavier vane pull.
//! A flicks it, X the other way. Y or a tap on the pin changes the paper, arrows and circle pad fan the wheel, to the left backwards.
//! While another paper is fetched the wheel is not there: `away`. What was pressed meanwhile counts, the last one comes.
//! A tap on `OTHER` puts it on the other stick, a straw or one of wood: `trade`.
//! A tap on `EAR` makes the microphone keener, then deaf, then dull (`keenness`). One on `COUNT` forgets the fastest turn.
//! Turned in the hand (`hangs`) the heavier vane goes down, and the air of the way turns it.
//! Give what the microphone hears to `hear`, never retain raw recordings.
//! Start the mic on entry. Reopen when retry is true. Stop on leave.
//! Draw ear.loud and ear.on even before the wheel turns.
//! wheel.a clockwise radians, w rad/s. pin.p in cm.
//! Flap marks passing the stick, Flick a collision, Knock the pin.
//! Tune.level and beat add a gentle breeze.
//! Use `rate` and `best` for the counter, sheet 0..3 for the vanes: paper is the one that was asked for last.
//! Sensitivity 0 normal, 1 keen, 2 dull, 3 disabled.
use super::*;
use phys::{parts::*, pinwheel::*};
pub type Pinwheel = Toy<Fan>;
/// What lies outside the plane of the wheel has places of its own: the switch of the microphone, the counter, the other stick.
pub const EAR: [f32; 2] = [-40., -40.];
pub const COUNT: [f32; 2] = [-40., 40.];
pub const OTHER: [f32; 2] = [40., -40.];
/// The other stick: steps until the two have changed places
const TRADE: u8 = 26;
/// So far around the middle a finger means the pin with its bead, not a vane.
pub const PIN: f32 = 0.6;
/// Another paper: steps of 1/60 s until pin and wheel are out of sight, and until they are back in the stick, heard as `Knock` of
/// part 1
const OUT: u8 = 16;
const SWAP: u8 = 36;
/// A finger as near to the middle as this, in cm, turns the wheel less than its angle says
const LEVER: f32 = 1.;
/// A pen that lies still trembles by a point of the lower screen, in cm
const SLACK: f32 = 0.06;
/// How far wheel and pin slide to and fro, in cm
const PLAY: f32 = 0.13;
/// Slower than this, in rad/s, nothing is thrown
const SLOW: f32 = 1.;
/// Samples in a second as the rules count them
const HZ: u32 = 47605;
/// The numbers by which a breath is known were settled with recordings taken at this gain, in half decibels.
const GAIN: f32 = 43.;
pub struct Fan {
    pub wheel: Wheel,
    pub ear: Blow,
    pub pin: Loose,
    pub paper: u8,
    pub sheet: u8,
    pub turns: u32,
    /// The fastest it was, in tenths of a turn a second
    pub best: u8,
    /// Where the stick that is not in use has got to on the mat, cm from its place, and how fast it is
    pub beside: [f32; 2],
    glides: [f32; 2],
    /// It sits on the straw. On the way (`trade`) that is the one it had.
    pub straw: bool,
    pub retry: bool,
    pub wind: f32,
    lost: u8,
    fan: f32,
    breeze: f32,
    wave: f32,
    wait: u8,
    quiet: u8,
    due: u32,
    swap: u8,
    hurry: bool,
    trade: u8,
    /// Pressed once more meanwhile: back again
    again: bool,
    /// Where down is in the plane of the wheel, 1: all of it
    down: [f32; 3],
    back: [f32; 3],
    hand: Hand,
}
/// The finger that has a vane
#[derive(Default)]
struct Hand {
    /// It came down on the wheel, not on the switch, and nothing has taken the wheel away from it
    mine: bool,
    /// Its angle with all the trembling, and the one that follows it with slack
    angle: f32,
    grip: f32,
    /// How fast it turned the wheel, and steps since its last place
    speed: f32,
    since: f32,
    /// That the pen has left is known three steps late: so far the wheel ran on. If it was only bouncing that is taken back.
    ahead: f32,
}
impl Default for Fan {
    fn default() -> Self {
        Self {
            wheel: Wheel::default(),
            ear: Blow::default(),
            pin: Loose::default(),
            paper: 0,
            sheet: 0,
            turns: 0,
            best: 0,
            beside: [0.; 2],
            glides: [0.; 2],
            straw: false,
            retry: true,
            wind: 0.,
            lost: 60,
            fan: 0.,
            breeze: 0.,
            wave: 0.,
            wait: 0,
            quiet: 0,
            due: 0,
            swap: 0,
            hurry: false,
            trade: 0,
            again: false,
            down: [0., 0., -1.],
            back: [0., 1., 0.],
            hand: Hand::default(),
        }
    }
}
impl Toy<Fan> {
    pub fn microphone(&mut self, mode: u8) {
        self.state.ear = Blow { keen: mode.min(3) as i32, ..Default::default() };
        self.state.lost = 60;
        self.state.retry = mode < 3;
        self.rest = false;
    }
    /// Samples of any `rate`, one channel, from a microphone turned up by `gain` half decibels
    pub fn hear(&mut self, pcm: &[i16], rate: u32, gain: u8) {
        let (mut some, mut n) = ([0; 64], 0);
        let scale = libm::powf(10., (GAIN - gain as f32) / 40.);
        for &x in pcm {
            let x = (x as f32 * scale) as i16;
            self.state.due += HZ;
            while self.state.due >= rate.max(1000) {
                self.state.due -= rate.max(1000);
                some[n] = x;
                n += 1;
                if n == some.len() {
                    self.feed(&some);
                    n = 0;
                }
            }
        }
        self.feed(&some[..n]);
    }
    /// 47605 samples a second
    pub fn feed(&mut self, pcm: &[i16]) {
        let s = &mut self.state;
        if s.ear.keen < 3 && !pcm.is_empty() {
            blow_feed(&mut s.ear, pcm, pcm.len() as i32);
            s.lost = 0;
            s.retry = false;
            self.rest = false;
        }
    }
    /// It is to go back into the drawer: a wheel that is not there comes at once.
    pub fn hurry(&mut self) {
        self.state.hurry = self.state.swap > 0;
        self.state.again = false;
    }
    /// How it is held: where down is, x to the right and y up in the plane of the wheel; `way`: how fast the hand carries it
    /// through the air, about 0 to 1
    pub fn hangs(&mut self, down: [f32; 2], way: f32) {
        let [x, y] = down.map(axis);
        self.held_in([x, y, -libm::sqrtf((1. - x * x - y * y).max(0.))], [0., 1., 0.], way);
    }
    pub fn held_in(&mut self, down: [f32; 3], back: [f32; 3], way: f32) {
        self.state.down = down.map(axis);
        self.state.back = back.map(axis);
        self.shake(way);
        self.rest = false;
    }
}
impl Fan {
    pub fn deaf(&self) -> bool {
        self.ear.keen == 3
    }
    /// How keen the microphone is: 0 off, 1 dull, 2 as it comes, 3 keen
    pub fn keenness(&self) -> usize {
        [2, 3, 1, 0][(self.ear.keen & 3) as usize]
    }
    /// Turns a second
    pub fn rate(&self) -> f32 {
        self.wheel.w.abs() / TAU
    }
    /// How far the two sticks have changed places, 0 to 1
    pub fn traded(&self) -> f32 {
        let t = (self.trade as f32 / TRADE as f32).min(1.);
        t * t * (3. - 2. * t)
    }
    /// How far the wheel is from its stick: 0 on it, 1 out of sight
    pub fn away(&self) -> f32 {
        let t = if self.swap < OUT {
            self.swap as f32 / OUT as f32
        } else {
            (SWAP - self.swap) as f32 / (SWAP - OUT) as f32
        };
        t * t
    }
    fn change(&mut self, o: &mut Events) {
        self.paper = (self.paper + 1) % 4;
        o.hit(Sound::Paper, 0.9, 0., self.paper);
        self.take();
    }
    /// The wheel is taken off its stick.
    fn take(&mut self) {
        self.swap = match self.swap {
            0 => 1,
            // it is on its way back already and turns round where it is
            s if s >= OUT => ((SWAP - s) as u16 * OUT as u16 / (SWAP - OUT) as u16).clamp(1, OUT as u16 - 1) as u8,
            s => s,
        };
        self.let_go();
    }
    /// The stick on the mat: a straw rolls as soon as that leans a little, wood with its paper flag only slides. It gets as far as
    /// the wheel on the one side and the edge of the picture on the other.
    fn rolls(&mut self, i: &Input, o: &mut Events) {
        let rub = [if self.straw { 0.45 } else { 0.1 }, 0.45];
        let pull = [i.ground[0], i.ground[1] * i.off_mat()];
        for (k, (low, high)) in [(-2.1, 0.4), (-0.6, 2.4)].into_iter().enumerate() {
            let v = self.glides[k] + pull[k] * 6.;
            let v = (v - v.clamp(-rub[k] * 6., rub[k] * 6.)) * 0.99;
            let to = self.beside[k] + v / 60.;
            self.beside[k] = to.clamp(low, high);
            self.glides[k] = if to == self.beside[k] {
                v
            } else if v.abs() > 14. {
                o.hit(Sound::Knock, (v.abs() / 60.).min(0.6), 0.3, 1);
                v * -0.2
            } else {
                0.
            };
        }
    }
    fn trades(&mut self, o: &mut Events) {
        if self.trade == 0 {
            return;
        }
        self.trade += 1 + self.hurry as u8;
        if self.trade >= TRADE {
            (self.trade, self.straw) = (0, !self.straw);
            o.hit(Sound::Knock, 0.5, 0.2, 1);
            if core::mem::take(&mut self.again) {
                self.trade = 1;
                self.take();
            }
        }
    }
    fn let_go(&mut self) {
        self.hand = Hand::default();
        (self.wheel.held, self.wheel.caught) = (false, false);
    }
    fn fetch(&mut self, o: &mut Events) {
        if self.swap == 0 {
            return;
        }
        let was = self.swap;
        self.swap += 1 + self.hurry as u8;
        if was < OUT && self.swap >= OUT {
            self.sheet = self.paper;
        }
        if self.swap >= SWAP {
            (self.swap, self.hurry) = (0, false);
            o.hit(Sound::Knock, 0.8, 0., 1);
        }
        // between two fingers it does not turn
        self.wheel.w *= 0.7;
        if self.wheel.w.abs() < 0.5 {
            self.wheel.w = 0.;
        }
    }
    fn finger(&mut self, i: &Input, o: &mut Events) {
        let (w, h) = (&mut self.wheel, &mut self.hand);
        if i.down {
            h.mine = self.swap == 0 && dist(i.start) < 36.;
        }
        // on the pin it means that; drawn away from there it takes a vane, and so it does when it comes back from outside
        if h.mine && i.held && !w.held && (PIN * PIN..36.).contains(&dist(i.pos)) {
            wheel_touch(w, -libm::atan2f(i.pos[1], i.pos[0]));
            *h = Hand { mine: true, angle: w.finger, grip: w.finger, ..Hand::default() };
            if w.w.abs() < 7. {
                o.hit(Sound::Flick, 0.15, i.pos[0] / 6., 0);
            }
        } else if w.held && i.drag {
            h.since += 1.;
            if i.quiet == 0 {
                let far = dist(i.pos);
                h.angle -= i.turn(0., 0.) * (far / (LEVER * LEVER)).min(1.);
                let (off, slack) = (h.angle - h.grip, SLACK / libm::sqrtf(far).max(LEVER));
                let by = off - off.clamp(-slack, slack);
                h.grip += by;
                h.speed += (by / (4. * DT * h.since) - h.speed) * if h.speed == 0. { 1. } else { 0.5 };
                (h.since, h.ahead) = (0., 0.);
            } else if i.quiet < 6 && h.speed.abs() > SLOW {
                h.ahead += h.speed * 4. * DT;
            }
            wheel_drag(w, h.grip + h.ahead);
        }
        if w.held && (i.up || dist(i.pos) > 58.) {
            if w.caught {
                w.w = if h.speed.abs() < SLOW { 0. } else { (h.speed * 1.15).clamp(-75., 75.) };
            }
            (w.held, w.caught) = (false, false);
        }
        if i.up {
            h.mine = false;
            if i.cancel {
                w.w = 0.;
            }
        }
    }
}
impl Rules for Fan {
    const ID: u8 = 4;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        self.lost = self.lost.saturating_add(1);
        if self.lost >= 12 {
            self.ear.wind = 0.;
            self.ear.loud = 0.;
            self.ear.on = false;
        }
        self.retry = self.ear.keen < 3 && self.lost >= 60;
        self.finger(i, o);
        for (key, by) in [(A, 19.), (X, -19.)] {
            if i.press(key) && self.swap == 0 {
                // out of the fingers that may hold it
                self.let_go();
                self.wheel.w = (self.wheel.w + by).clamp(-75., 75.);
                o.hit(Sound::Flick, 0.7, by * 0.005, 0);
            }
        }
        let tap = i.tap();
        let at = |p: [f32; 2]| libm::hypotf(i.start[0] - p[0], i.start[1] - p[1]) < PIN;
        if tap && at(EAR) {
            self.ear = Blow { keen: [1, 3, 0, 2][(self.ear.keen & 3) as usize], ..Default::default() };
            self.lost = 60;
            o.hit(Sound::Button, 0.5, 0., 0);
        }
        if tap && at(COUNT) {
            self.best = 0;
            o.hit(Sound::Button, 0.5, 0., 0);
        }
        if tap && at(OTHER) {
            o.hit(Sound::Button, 0.8, 0.3, 0);
            if self.trade > 0 {
                self.again ^= true;
            } else {
                self.trade = 1;
                self.take();
            }
        }
        if i.press(Y) || tap && at([0.; 2]) {
            self.change(o);
        }
        self.fetch(o);
        self.trades(o);
        self.rolls(i, o);
        let there = self.swap == 0;
        let way = i.pad[0] + if i.pad[0].abs() < 0.1 { i.pad[1].abs() } else { 0. };
        let keys = i.key(UP | DOWN | RIGHT) as u8 as f32 - 1.6 * i.key(LEFT) as u8 as f32;
        follow(&mut self.fan, 1.3 * if keys == 0. { way * (1.3 - 0.3 * way.signum()) } else { keys }, 0.08);
        let want = if t.playing {
            ((t.level - 0.22) * 1.15).clamp(0., 0.62) + (t.level - 0.3).clamp(0., 0.5) * t.beat * 0.6
        } else {
            0.
        };
        let k = if want > self.breeze { 0.05 } else { 0.02 };
        follow(&mut self.breeze, want, k);
        follow(&mut self.wave, i.shake * 2., 0.22);
        self.wind = (self.fan + self.breeze + self.wave + self.ear.wind).clamp(-5., 5.);
        let down = in_frame(i.ground, self.down, self.back);
        let [wind, gx, gy] = if there { [self.wind, down[0], down[1]] } else { [0.; 3] };
        for _ in 0..4 {
            // a vane against a finger: paper has no strength
            let wind = if self.wheel.held { wind * 0.15 } else { wind };
            let h = wheel_step(&mut self.wheel, wind, gx, gy, DT);
            if h.turned {
                self.turns = (self.turns + 1).min(99999999);
            }
            self.wait = self.wait.saturating_sub(1);
            if h.slap > 0. {
                o.hit(Sound::Flick, 0.12 + h.slap * 0.022, 0.1, 0);
            }
            if h.stick != 0 && there && self.wheel.w.abs() > 1.6 && self.wait == 0 {
                o.hit(Sound::Flap, (0.05 + self.wheel.w.abs() * 0.013).min(0.5), 0.08, 0);
                self.wait = 8;
            }
            let was = self.pin.p[2].abs();
            let knock = loose_step(&mut self.pin, &[0., 0., -wind * 700.], &[0.012, 0.012, PLAY], 0.15, DT);
            // pressed against its stop it is silent
            if knock > 8. && was < PLAY * 0.9 {
                o.hit(Sound::Knock, knock / 50., 0., 0);
            }
        }
        if !self.wheel.held {
            self.best = self.best.max((self.rate() * 10.) as u8);
        }
        self.quiet = if self.wheel.w == 0. && self.wind == 0. { self.quiet.saturating_add(1) } else { 0 };
    }
    fn idle(&self) -> bool {
        self.quiet >= 4 && self.pin.v == [0.; 3] && self.glides == [0.; 2] && self.swap == 0 && self.trade == 0
    }
    fn encode(&self) -> [u8; 8] {
        let mut b = [self.paper, self.ear.keen as u8, 0, 0, 0, 0, 0, 0];
        b[2..6].copy_from_slice(&self.turns.to_le_bytes());
        (b[6], b[7]) = (self.straw as u8, self.best);
        b
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.paper = b[0] % 4;
        self.sheet = self.paper;
        self.ear.keen = (b[1] % 4) as i32;
        self.retry = self.ear.keen != 3;
        self.turns = u32::from_le_bytes([b[2], b[3], b[4], b[5]]).min(99999999);
        (self.straw, self.best) = (b[6] == 1, b[7]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;

    /// A console: the finger tells its place in every step, and that it has left is known three steps late.
    #[derive(Default)]
    struct Desk {
        toy: Pinwheel,
        /// What was heard
        sounds: Vec<Event>,
    }
    impl Desk {
        fn step(&mut self) -> f32 {
            let was = self.toy.view().wheel.a;
            self.toy.step(&Tune::default());
            self.sounds.extend(self.toy.events());
            phys_around(self.toy.view().wheel.a - was)
        }
        fn wait(&mut self, n: usize) {
            (0..n).for_each(|_| _ = self.step());
        }
        /// The finger at an angle, clockwise as the wheel counts, so far from the middle
        fn at(&mut self, a: f32, r: f32) -> f32 {
            let (x, y) = (r * libm::cosf(a), -r * libm::sinf(a));
            match self.toy.input.held {
                true => self.toy.touch(Touch::Move(x, y)),
                false => self.toy.touch(Touch::Down(x, y)),
            }
            self.step()
        }
        fn up(&mut self) {
            self.wait(3);
            self.toy.touch(Touch::Up);
            self.step();
        }
        fn key(&mut self, k: u16) {
            self.toy.keys(k);
            self.step();
            self.toy.keys(0);
        }
        fn tap(&mut self, at: [f32; 2]) {
            self.toy.touch(Touch::Down(at[0], at[1]));
            self.step();
            self.toy.touch(Touch::Up);
            self.step();
        }
        fn heard(&mut self, s: Sound) -> usize {
            core::mem::take(&mut self.sounds).iter().filter(|e| e.sound == s).count()
        }
    }
    fn phys_around(a: f32) -> f32 {
        a - libm::roundf(a / TAU) * TAU
    }

    #[test]
    fn a_throw_goes_on_as_fast_as_the_hand_was() {
        for (by, steps) in [(0.06, 14), (0.12, 8), (0.25, 5), (0.3, 4), (-0.2, 6)] {
            let mut d = Desk::default();
            for i in 0..steps {
                d.at(1. + by * i as f32, 4.2);
            }
            // also in the steps in which the pen may only be bouncing
            for i in 0..3 {
                let went = d.step() / by;
                assert!((0.75..1.6).contains(&went), "{by}: {went} of the hand's way in step {i}");
            }
            d.toy.touch(Touch::Up);
            d.step();
            let w = d.toy.view().wheel.w / (by * 60.);
            assert!((0.8..1.35).contains(&w), "{by}: {w}");
        }
    }
    #[test]
    fn a_pen_that_bounces_in_a_stroke_does_not_stop_the_wheel() {
        let mut d = Desk::default();
        let mut went = 0.;
        for i in 0..40 {
            let gone = i > 10 && i % 9 < 2;
            let by = if gone { d.step() } else { d.at(1. + 0.1 * i as f32, 4.2) };
            went += by;
            assert!(i < 6 || (0.02..0.2).contains(&by), "{by} in step {i}");
        }
        assert!((went - 3.9).abs() < 0.12, "{went}");
        assert!(d.toy.view().wheel.held);
    }
    #[test]
    fn a_trembling_pen_neither_turns_nor_rustles() {
        let mut d = Desk::default();
        d.wait(20);
        for i in 0..50 {
            d.at(-0.02 * i as f32, 4.2);
        }
        let still = d.toy.view().wheel.a;
        d.sounds.clear();
        for i in 0..600 {
            d.at(-0.98 + [0.012, -0.012, 0.0][i % 3], 4.2 + [0.05, 0.0][i % 2]);
        }
        assert!(phys_around(d.toy.view().wheel.a - still).abs() < 0.02);
        assert!(d.sounds.is_empty());
        // and lifted it leaves the wheel where it is
        d.up();
        d.wait(60);
        assert!(phys_around(d.toy.view().wheel.a - still).abs() < 0.02);
    }
    #[test]
    fn a_touch_alone_turns_nothing_but_is_heard() {
        let mut d = Desk::default();
        for i in 0..60 {
            d.at(i as f32, 3.);
            d.up();
            d.wait(2);
        }
        assert_eq!((d.toy.view().wheel.a, d.toy.view().paper), (0., 0));
        assert_eq!(d.heard(Sound::Flick), 60);
    }
    #[test]
    fn from_the_pin_a_finger_draws_a_vane_along() {
        let mut d = Desk::default();
        for i in 0..30 {
            d.at(0.05 * i as f32, 0.2 * i as f32);
        }
        assert!(d.toy.view().wheel.held && d.toy.view().wheel.a > 0.8);
        d.up();
        assert_eq!(d.toy.view().paper, 0);
    }
    #[test]
    fn a_wheel_that_is_not_there_is_not_moved() {
        let mut d = Desk::default();
        d.key(A);
        d.key(A);
        d.wait(10);
        assert!(d.toy.view().wheel.w > 20.);
        d.key(Y);
        d.wait(12);
        assert_eq!(d.toy.view().wheel.w, 0., "a hand has it");
        d.toy.state.ear.keen = 0;
        d.sounds.clear();
        d.toy.pad(1., 0.);
        for i in 0..18 {
            d.at(0.1 * i as f32, 4.);
        }
        d.key(A);
        assert_eq!(d.toy.view().wheel.w, 0.);
        assert!(d.sounds.is_empty());
        d.up();
        d.wait(60);
        assert!(d.toy.view().wheel.w > 10., "the wind has it again");
    }
    #[test]
    fn a_breath_knocks_once_and_then_only_rustles() {
        let mut d = Desk::default();
        d.toy.microphone(0);
        let mut seed = 7u32;
        for i in 0..200 {
            let mut pcm = [0; 800];
            for c in pcm.chunks_mut(80).filter(|_| i > 20) {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                c.fill((seed >> 17) as i16 - 16384);
            }
            d.toy.feed(&pcm);
            d.step();
        }
        assert!(d.toy.view().wheel.w > 40.);
        let flaps = d.sounds.iter().filter(|e| e.sound == Sound::Flap).count();
        assert!((60..120).contains(&flaps), "{flaps}");
        let knocks = d.heard(Sound::Knock);
        assert!((1..3).contains(&knocks), "{knocks}");
    }
    #[test]
    fn a_finger_stops_it_also_in_the_wind() {
        for (wind, a) in [(1., 0.4), (-1., 2.), (0., 4.)] {
            let mut d = Desk::default();
            d.toy.pad(wind, 0.);
            d.key(A);
            d.key(A);
            d.wait(60);
            d.sounds.clear();
            (0..30).for_each(|_| _ = d.at(a, 4.));
            assert!(d.toy.view().wheel.w.abs() < 0.01, "{wind}");
            assert!((1..8).contains(&d.heard(Sound::Flick)));
            d.up();
            d.wait(60);
            assert_eq!(d.toy.view().wheel.w != 0., wind != 0.);
        }
    }
    #[test]
    fn a_and_x_flick_it_both_ways() {
        let mut d = Desk::default();
        d.key(X);
        d.wait(5);
        assert!(d.toy.view().wheel.w < -14. && d.toy.view().best > 20);
        (0..2).for_each(|_| d.key(A));
        assert!(d.toy.view().wheel.w > 14.);
        // the fastest turn is kept until somebody forgets it
        let mut next = Desk::default();
        assert!(next.toy.load(&d.toy.save()));
        assert_eq!(next.toy.view().best, d.toy.view().best);
        next.tap(COUNT);
        assert_eq!(next.toy.view().best, 0);
    }
    #[test]
    fn the_straw_on_the_mat_rolls_to_where_that_is_lower_and_stays_in_the_picture() {
        let mut d = Desk::default();
        let lean = |d: &mut Desk, degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            d.toy.ground([s, -0.978 * c, -0.208 * c]);
            d.wait(400);
            assert!(d.toy.rest(), "{degrees}");
            d.toy.view().beside
        };
        assert_eq!(lean(&mut d, 1.5), [0.; 2]);
        assert_eq!(lean(&mut d, -40.)[0], -2.1);
        assert_eq!(lean(&mut d, 0.)[0], -2.1, "it stays where it got to");
        assert_eq!(lean(&mut d, 40.)[0], 0.4);
        assert_eq!(lean(&mut d, 180.)[1], 2.4);
        assert_eq!(lean(&mut d, 0.)[1], 2.4);
    }
    #[test]
    fn the_microphone_is_asked_four_ways() {
        let mut d = Desk::default();
        let mut seen = Vec::new();
        for _ in 0..5 {
            seen.push(d.toy.view().keenness());
            d.tap(EAR);
        }
        assert_eq!(seen, [2, 3, 0, 1, 2]);
    }
    #[test]
    fn the_sticks_change_places_as_often_as_one_asks() {
        for wait in 0..40 {
            for taps in 1..4 {
                let mut d = Desk::default();
                let (mut was, mut most) = (0., 0f32);
                // where the straw is: 0 beside, 1 under the wheel
                let mut look = |d: &Desk| {
                    let v = d.toy.view();
                    let at = if v.straw { 1. - v.traded() } else { v.traded() };
                    most = most.max((at - was).abs());
                    was = at;
                    assert!(v.trade == 0 || v.away() > 0. || v.trade > 20);
                };
                for _ in 0..taps {
                    d.toy.touch(Touch::Down(OTHER[0], OTHER[1]));
                    d.step();
                    look(&d);
                    d.toy.touch(Touch::Up);
                    for _ in 0..=wait {
                        d.step();
                        look(&d);
                    }
                }
                for _ in 0..200 {
                    d.step();
                    look(&d);
                }
                assert!(most < 0.13, "{wait}: a jump of {most}");
                assert!(d.toy.rest() && d.toy.view().away() == 0.);
                assert_eq!(d.toy.view().straw, taps % 2 == 1, "{wait} {taps}");
            }
        }
    }
    #[test]
    fn upright_the_heavy_vane_goes_down_and_it_comes_to_rest() {
        let mut d = Desk::default();
        d.toy.hangs([0., -1.], 0.);
        d.wait(60 * 20);
        let low = d.toy.view().wheel.a;
        assert!(d.toy.rest() && low != 0.);
        // exactly upside down it would stand on its head
        d.toy.hangs([0.4, 0.9], 0.);
        d.wait(60 * 20);
        let far = phys_around(d.toy.view().wheel.a - low).abs();
        assert!(d.toy.rest() && far > 2., "{far}");
        // the hand that carries it makes some wind
        (0..40).for_each(|_| {
            d.toy.hangs([0., 0.], 0.5);
            d.step();
        });
        assert!(d.toy.view().wheel.w > 4.);
    }
    #[test]
    fn the_last_paper_comes_and_knocks_once() {
        for wait in 0..40 {
            let mut d = Desk::default();
            let (mut far, mut most) = (0., 0f32);
            for i in 0..200 {
                if i < 11 * (wait + 1) && i % (wait + 1) == 0 && i / (wait + 1) < 11 {
                    d.key(Y);
                } else {
                    d.step();
                }
                most = most.max((d.toy.view().away() - far).abs());
                far = d.toy.view().away();
            }
            d.wait(400);
            assert!(most < 0.16, "{wait}: a jump of {most}");
            let v = d.toy.view();
            assert_eq!((v.sheet, v.away()), (v.paper, 0.), "{wait}");
            let (papers, knocks) = (d.sounds.clone(), d.heard(Sound::Knock));
            let papers = papers.iter().filter(|e| e.sound == Sound::Paper).count();
            assert_eq!(papers % 4, d.toy.view().paper as usize);
            assert!(knocks == 1 || wait > 33, "{wait}: {knocks}");
            assert!(d.toy.rest());
        }
    }
    #[test]
    fn put_back_while_a_paper_is_fetched_it_is_whole_soon() {
        for after in 0..36 {
            let mut d = Desk::default();
            d.key(Y);
            d.wait(after);
            let mut n = 0;
            while d.toy.view().away() > 0. {
                d.toy.hurry();
                d.step();
                n += 1;
            }
            assert!(n <= 18, "{after}: {n}");
            assert_eq!(d.toy.view().sheet, 1);
            // the next time it takes its time again
            d.key(Y);
            d.wait(20);
            assert!(d.toy.view().away() > 0.);
        }
    }
}
