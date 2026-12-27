// SPDX-License-Identifier: GPL-3.0-only
//! From what the console measures to what the hand meant.
use crate::sys::Raw;
use ft_view::input::{Input, Keys};

/// The real buttons. Above them the console adds "keys" for the pads and for the pen.
const BUTTONS: u32 = 0xCFFF;
const TOUCH: u32 = 1 << 20;

/// A round pad as two axes from -1 to 1. A pad at rest does not say 0, and an old one says up to 30 or so.
#[derive(Default)]
struct Pad {
    away: bool,
}
impl Pad {
    /// It leaves its rest at ENTER and is back in it below LEAVE, so that it does not flicker in between.
    const ENTER: f32 = 40.0;
    const LEAVE: f32 = 30.0;
    /// Many never get further than this
    const FULL: f32 = 145.0;
    fn read(&mut self, raw: [i16; 2]) -> (f32, f32) {
        let (x, y) = (raw[0] as f32, raw[1] as f32);
        let r = libm::sqrtf(x * x + y * y);
        self.away = r >= if self.away { Self::LEAVE } else { Self::ENTER };
        if !self.away {
            return (0.0, 0.0);
        }
        // begins at 0 at the edge of the rest, not with a jump
        let k = ((r - Self::LEAVE) / (Self::FULL - Self::LEAVE)).min(1.0) / r;
        (x * k, y * k)
    }
}

/// How far the console leans from the way the hand has settled on. Gravity tells it, no gyroscope is needed.
#[derive(Default)]
struct Tilt {
    /// Where the ground is, without the trembling of the hand
    now: Option<[f32; 3]>,
    /// Seconds since the first answer of the sensor
    age: f32,
    rest: [f32; 3],
    /// The hand has stayed about here for so many seconds.
    held: [f32; 3],
    calm: f32,
    settling: bool,
    ground: Ground,
    /// How long the ground is for this sensor, and how hard the hand shakes: `Input::shake`
    one: f32,
    shake: f32,
}
impl Tilt {
    /// Sine of 30 degrees
    const FULL: f32 = 0.5;
    /// A sensor that has just been switched on tells for a moment how the console was held when it was last on.
    const WAKES: f32 = 0.4;
    /// All of these are lengths between two directions: 3, 5 and 45 degrees.
    const STILL: f32 = 0.06;
    const NEAR: f32 = 0.09;
    const WIDE: f32 = 0.76;
    /// A push of less than this part of the weight is a step, a key that is pressed or a quick turn, not a shake.
    const PUSH: f32 = 0.5;
    /// To the right and towards the hand: above 0 when the right side or the near edge is the lower one
    fn read(&mut self, raw: [i16; 3], dt: f32) -> (f32, f32) {
        let g = raw.map(f32::from);
        let r = long(g);
        self.shake = 0.0;
        // Nothing measured yet. The scale differs from console to console: directions count, and lengths beside `one`.
        if r < 100.0 {
            return (0.0, 0.0);
        }
        // The console says where the ground is: x to its LEFT, y out of the lower screen, z towards the hinge. So Azahar has it
        // (core/frontend/input.h: "x+ is the same direction as LEFT on D-pad"), and RetroArch and mGBA pass x on unturned to
        // cores that take it for the push of the hand, which is the other way round than the ground.
        let new = g.map(|v| v / r);
        let Some(now) = self.now.as_mut().filter(|_| self.age >= Self::WAKES) else {
            self.age += dt;
            (self.now, self.rest, self.held, self.one) = (Some(new), new, new, r);
            return (0.0, 0.0);
        };
        // up and down is a shake as well, and there only the length changes
        let push = long([0, 1, 2].map(|i| g[i] / self.one - now[i]));
        self.shake = ((push - Self::PUSH) * 0.8).clamp(0.0, 1.0);
        self.one += (r - self.one) * (dt * 0.5).min(1.0);
        for i in 0..3 {
            now[i] += (new[i] - now[i]) * (dt * 10.0).min(1.0);
        }
        let now = *now;
        self.ground.step(now, self.calm, dt);
        self.settle(now, dt);
        let [a, b, c] = self.rest;
        // Who lies on one side has x along the ground: then y says how far the console rolls.
        let right = match a {
            ..-0.7 => now[1] - b,
            0.7.. => b - now[1],
            _ => (a - now[0]) / libm::sqrtf(1.0 - a * a),
        };
        // the steeper it is held, the less z tells
        let near = (c - now[2]) / b.abs().max(0.5);
        let part = |v: f32| (v / Self::FULL).clamp(-1.0, 1.0);
        (part(right), part(near))
    }
    /// A hand that sinks a little takes the rest along. What is tilted further is meant, and stays. Only a hand that does not play
    /// any more has a new rest: soon where nobody can go on tilting (somebody lies down on the sofa), much later elsewhere.
    fn settle(&mut self, now: [f32; 3], dt: f32) {
        let far = |from: [f32; 3]| long([0, 1, 2].map(|i| now[i] - from[i]));
        if far(self.held) > Self::STILL {
            (self.held, self.calm, self.settling) = (now, 0.0, false);
        }
        self.calm += dt;
        let off = far(self.rest);
        let wait = if off > Self::WIDE { 6.0 } else { 40.0 };
        self.settling = off > 0.02 && (self.settling || off > Self::NEAR && self.calm > wait);
        let fast = if self.settling {
            1.0
        } else if off < Self::NEAR && self.calm > 1.0 {
            0.15
        } else {
            return;
        };
        for i in 0..3 {
            self.rest[i] += (now[i] - self.rest[i]) * (dt * fast).min(1.0);
        }
        let r = long(self.rest).max(0.01);
        self.rest = self.rest.map(|v| v / r);
    }
}
/// Pitch is relative to the hand, roll never is. Keep this reference separate
/// from Tilt::rest: the latter follows even a hand lying on its side.
struct Ground {
    down: [f32; 3],
    pitch: Option<[f32; 2]>,
}
impl Default for Ground {
    fn default() -> Self {
        Self { down: Input::DOWN, pitch: None }
    }
}
impl Ground {
    fn step(&mut self, raw: [f32; 3], calm: f32, dt: f32) {
        let r = long(raw);
        if r < 0.3 {
            return; // the average of two opposite readings has no direction
        }
        let [x, y, z] = raw.map(|v| v / r);
        // The upper screen stands 25 degrees off the lower one. Rotate
        // around their common hinge only, preserving the full right axis.
        let (u, v) = (0.906308 * z + 0.422618 * y, 0.906308 * y - 0.422618 * z);
        let first = self.pitch.is_none();
        let p = self.pitch.get_or_insert([1., 0.]);
        if u < -0.24 && (first && x.abs() < 0.65 || calm > 40. && x.abs() < 0.06 && u * p[0] - v * p[1] < -0.45) {
            // In the usual pose the ground points about 12 degrees behind the screen.
            let want = Input::direction([-0.978148 * u - 0.207912 * v, 0.978148 * v - 0.207912 * u, 0.]);
            for k in 0..2 {
                p[k] += (want[k] - p[k]) * if first { 1. } else { dt * 0.65 };
            }
            let h = libm::sqrtf(p[0] * p[0] + p[1] * p[1]);
            *p = p.map(|a| a / h);
        }
        let target = [-x, u * p[0] - v * p[1], v * p[0] + u * p[1]];
        let d = long([0, 1, 2].map(|k| target[k] - self.down[k]));
        if d < 0.019 {
            return;
        }
        // Limit the first reading and sudden reversals even when they are antipodal.
        let step = (dt * 8.).min(0.14);
        if d <= step {
            self.down = target;
            return;
        }
        let [a, b, c] = self.down;
        let dot = a * target[0] + b * target[1] + c * target[2];
        let mut tangent = [0, 1, 2].map(|k| target[k] - dot * self.down[k]);
        if long(tangent) < 0.001 {
            tangent = if a.abs() < 0.8 { [0., -c, b] } else { [-b, a, 0.] };
        }
        let k = step / long(tangent);
        self.down = Input::direction([0, 1, 2].map(|i| self.down[i] + k * tangent[i]));
    }
}

// A single mailbox word keeps the three signed ten-bit axes from different pictures apart.
#[cfg(debug_assertions)]
#[export_name = "ft_ground"]
static TEST_GROUND: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

fn long([x, y, z]: [f32; 3]) -> f32 {
    libm::sqrtf(x * x + y * y + z * z)
}

#[derive(Default)]
pub struct Hand {
    pad: Pad,
    stick: Pad,
    tilt: Tilt,
    depth: f32,
    before: u64,
}
impl Hand {
    /// `now` in milliseconds; `tilting`: the sensor is on. The time since the last frame is left to the caller, because not
    /// every look becomes a frame.
    pub fn read(&mut self, raw: &Raw, now: u64, tilting: bool) -> Input {
        let dt = now.saturating_sub(self.before).min(100) as f32 / 1000.0;
        self.before = now;
        if !tilting {
            self.tilt = Tilt::default();
        }
        // The slider trembles in its last digits, and every change means new pictures. Its two ends are always reached.
        if (raw.depth - self.depth).abs() > 1.0 / 64.0 || raw.depth <= 0.0 || raw.depth >= 1.0 {
            self.depth = raw.depth.clamp(0.0, 1.0);
        }
        Input {
            now,
            dt: 0,
            keys: Keys(raw.keys & BUTTONS),
            touch: (raw.keys & TOUCH != 0).then(|| (raw.touch[0] as f32, raw.touch[1] as f32)),
            pad: self.pad.read(raw.pad),
            stick: self.stick.read(raw.stick),
            tilt: if tilting { self.tilt.read(raw.gravity, dt) } else { (0.0, 0.0) },
            ground: {
                #[cfg(debug_assertions)]
                if tilting {
                    let word = TEST_GROUND.load(core::sync::atomic::Ordering::Relaxed);
                    if word != 0 {
                        self.tilt.ground.down =
                            Input::direction([0, 10, 20].map(|s| ((word << (22 - s)) as i32 >> 22) as f32));
                    }
                }
                self.tilt.ground.down
            },
            shake: self.tilt.shake,
            depth: self.depth,
        }
    }
}
/// Does the hand do something, or has it done something since? Then the screens have to hear of it at once.
pub fn busy(i: &Input, before: &Input) -> bool {
    let still = i.keys.0 == 0 && i.touch.is_none() && i.pad == (0.0, 0.0) && i.stick == (0.0, 0.0);
    let tilted = (i.tilt.0 - before.tilt.0).abs() + (i.tilt.1 - before.tilt.1).abs() > 0.004;
    !still
        || i.keys != before.keys
        || i.touch != before.touch
        || i.depth != before.depth
        || tilted
        || i.shake > 0.0
        || i.ground != before.ground
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pad(p: &mut Pad, x: i16, y: i16) -> (f32, f32) {
        p.read([x, y])
    }
    #[test]
    fn a_pad_at_rest_is_at_rest() {
        let mut p = Pad::default();
        for x in -39..40 {
            assert_eq!(pad(&mut p, x, 0), (0.0, 0.0));
        }
        assert!(pad(&mut p, 41, 0).0 > 0.0);
        assert!(pad(&mut p, 32, 0).0 > 0.0, "it does not let go at once");
        assert_eq!(pad(&mut p, 28, 0), (0.0, 0.0));
        assert_eq!(pad(&mut p, 32, 0), (0.0, 0.0));
    }
    #[test]
    fn a_pad_reaches_the_edge_and_not_more() {
        let mut p = Pad::default();
        for (x, y) in [(145, 0), (160, 0), (110, 110), (-156, 0), (0, -150), (i16::MIN, i16::MAX)] {
            let (a, b) = pad(&mut p, x, y);
            let r = (a * a + b * b).sqrt();
            assert!((0.99..=1.001).contains(&r), "{x} {y} {r}");
            assert!(a * x as f32 >= 0.0 && b * y as f32 >= 0.0);
        }
    }
    /// What the console measures: held with the hinge `up` degrees above the near edge, then rolled to the right, and trembling.
    fn held(up: f32, right: f32, n: usize) -> [i16; 3] {
        let (up, right) = (up.to_radians(), right.to_radians());
        let shiver = [3.0, -4.0, 5.0, -2.0, -3.0][n % 5];
        [-512.0 * right.sin() * up.cos() + shiver, -512.0 * right.cos() * up.cos() - shiver, -512.0 * up.sin() + shiver]
            .map(|v| v as i16)
    }
    fn hold(t: &mut Tilt, up: f32, right: f32, seconds: f32) -> (f32, f32) {
        (0..(seconds * 60.0) as usize).fold((0.0, 0.0), |_, n| t.read(held(up, right, n), 1.0 / 60.0))
    }
    #[test]
    fn what_is_lowered_is_where_things_fall() {
        let new = || {
            let mut t = Tilt::default();
            assert_eq!(t.read([0, 0, 0], 0.016), (0.0, 0.0));
            hold(&mut t, 30.0, 0.0, 3.0);
            t
        };
        let near = |a: f32, b: f32| (a - b).abs() < 0.1;
        // x of the sensor points to the left: the right side is lower when it is below 0
        let (x, y) = new().read([-512, 0, 0], 1.0);
        assert!(x == 1.0 && y.abs() < 1.1, "{x} {y}");
        let (x, y) = hold(&mut new(), 30.0, 20.0, 1.0);
        assert!(near(x, 0.6) && near(y, 0.0), "right side down: {x} {y}");
        assert!(hold(&mut new(), 30.0, -20.0, 1.0).0 < -0.5, "left side down");
        let (x, y) = hold(&mut new(), 50.0, 0.0, 1.0);
        assert!(near(x, 0.0) && y > 0.5, "near edge down: {x} {y}");
        assert!(hold(&mut new(), 10.0, 0.0, 1.0).1 < -0.5, "hinge down");
    }
    #[test]
    fn what_the_sensor_said_the_last_time_is_not_how_it_is_held_now() {
        let mut t = Tilt::default();
        hold(&mut t, 70.0, 25.0, 0.3);
        for _ in 0..20 {
            let (x, y) = hold(&mut t, 30.0, 0.0, 0.5);
            assert!(x.abs() < 0.05 && y.abs() < 0.05, "{x} {y}");
        }
        assert!(hold(&mut t, 30.0, 20.0, 1.0).0 > 0.5);
    }
    #[test]
    fn what_is_held_tilted_stays_tilted() {
        let mut t = Tilt::default();
        hold(&mut t, 30.0, 0.0, 5.0);
        let first = hold(&mut t, 30.0, 25.0, 1.0).0;
        let last = hold(&mut t, 30.0, 25.0, 30.0).0;
        assert!(first > 0.7 && (first - last).abs() < 0.03, "{first} {last}");
        // and levelled again it is level
        assert!(hold(&mut t, 30.0, 0.0, 1.0).0.abs() < 0.05);
        // a hand that sinks slowly is still level
        for n in 0..60 {
            let (x, y) = hold(&mut t, 30.0 + n as f32 * 0.25, 0.0, 2.0);
            assert!(x.abs() < 0.1 && y.abs() < 0.25, "{n}: {x} {y}");
        }
    }
    #[test]
    fn who_lies_down_plays_on() {
        // on the back with the console above the face, on one side, on the other one
        for (up, right) in [(120.0, 0.0), (20.0, 85.0), (10.0, -90.0), (-60.0, 10.0)] {
            let mut t = Tilt::default();
            hold(&mut t, 30.0, 0.0, 5.0);
            let (x, y) = hold(&mut t, up, right, 14.0);
            assert!(x.abs() < 0.05 && y.abs() < 0.05, "{up} {right}: {x} {y}");
            let (more, less) = (hold(&mut t, up, right + 20.0, 1.0).0, hold(&mut t, up, right - 20.0, 2.0).0);
            // overhead the screen is seen from below, and its right side is on the other side of the roll
            let k = if up > 90.0 { -1.0 } else { 1.0 };
            assert!(more * k > 0.2 && less * k < -0.2, "{up} {right}: {more} {less}");
        }
        // leaned back a little on the sofa: later, but not never
        let mut t = Tilt::default();
        hold(&mut t, 30.0, 0.0, 5.0);
        assert!(hold(&mut t, 60.0, 0.0, 20.0).1 > 0.8);
        assert!(hold(&mut t, 60.0, 0.0, 30.0).1.abs() < 0.05);
    }
    #[test]
    fn gravity_keeps_roll_while_the_old_lean_can_recentre() {
        let mut h = Hand::default();
        let mut before = Input::default();
        let mut n = 0;
        let mut read = |raw, on| {
            n += 17;
            let i = h.read(&Raw { gravity: raw, ..Default::default() }, n, on);
            if on {
                assert!(long([0, 1, 2].map(|k| i.ground[k] - before.ground[k])) < 0.15);
                assert!((long(i.ground) - 1.).abs() < 0.0001);
            }
            before = i;
            i.ground
        };
        for _ in 0..15 {
            assert_eq!(read([400, 0, 0], true), Input::DOWN);
        }
        for _ in 0..90 {
            read([0, -260, -424], true);
        }
        let at = read([0, -260, -424], true);
        assert!(at[1] < -0.96 && at[2] < -0.15);
        for i in -5..6 {
            assert_eq!(read([i, -260 + i, -424], true), at);
        }
        for (raw, axis, sign) in [([-500, 0, 0], 0, 1.), ([0, 260, 424], 1, 1.), ([500, 0, 0], 0, -1.)] {
            for _ in 0..3000 {
                read(raw, true);
            }
            assert!(read(raw, true)[axis] * sign > 0.96);
        }
        assert_eq!(read([0, 260, 424], false), Input::DOWN);
    }
    #[test]
    fn pitch_is_taken_again_only_after_a_long_upright_rest() {
        let mut t = Tilt::default();
        hold(&mut t, 120., 0., 3.);
        assert!(t.ground.down[1] < -0.96);
        hold(&mut t, 75., 0., 32.);
        assert!(t.ground.down[1] > -0.8);
        hold(&mut t, 75., 0., 22.);
        assert!(t.ground.down[1] < -0.96);
    }
    #[test]
    fn a_shake_is_felt_whichever_way_it_goes_and_a_step_is_not() {
        let most = |push: &dyn Fn(f32) -> [f32; 3]| {
            let (mut t, mut most) = (Tilt::default(), 0.0f32);
            hold(&mut t, 40.0, 0.0, 2.0);
            for n in 0..120 {
                let (g, p) = (held(40.0, 0.0, n), push(n as f32 / 60.0));
                t.read([0, 1, 2].map(|i| g[i] + (512.0 * p[i]) as i16), 1.0 / 60.0);
                most = most.max(t.shake);
            }
            hold(&mut t, 40.0, 0.0, 1.0);
            assert_eq!(t.shake, 0.0, "it is over with the hand");
            most
        };
        let wave = |s: f32, hz: f32| (s * hz * core::f32::consts::TAU).sin();
        // up and down is along the ground
        for way in [[1.0, 0.0, 0.0], [0.0, 0.77, 0.64], [0.0, 0.64, -0.77]] {
            assert!(most(&|s| way.map(|v| 1.4 * v * wave(s, 4.0))) > 0.5, "{way:?}");
            assert_eq!(most(&|s| way.map(|v| 0.3 * v * wave(s, 2.0))), 0.0, "{way:?}");
        }
        // turned over within a second
        let mut t = Tilt::default();
        hold(&mut t, 40.0, 0.0, 2.0);
        for n in 0..=60 {
            t.read(held(40.0, 3.0 * n as f32, n), 1.0 / 60.0);
            assert_eq!(t.shake, 0.0);
        }
    }
    #[test]
    fn a_depth_that_trembles_stands_still() {
        let mut h = Hand::default();
        let mut at = |depth| h.read(&Raw { depth, ..Default::default() }, 0, false).depth;
        let first = at(0.5078);
        for d in [0.5, 0.51, 0.505, 0.515, 0.4999] {
            assert_eq!(at(d), first);
        }
        assert_eq!([at(0.7), at(1.0), at(0.995), at(0.0), at(0.01), at(f32::NAN)], [0.7, 1.0, 1.0, 0.0, 0.0, 0.0]);
    }
    #[test]
    fn only_real_buttons_and_only_a_real_pen() {
        let mut h = Hand::default();
        let raw = Raw { keys: 1 << 28 | 1 << 25 | 1, touch: [5, 6], ..Default::default() };
        let i = h.read(&raw, 1000, false);
        assert_eq!((i.keys, i.touch), (Keys::A, None));
        let i = h.read(&Raw { keys: TOUCH, touch: [0, 239], ..Default::default() }, 1016, false);
        assert_eq!(i.touch, Some((0.0, 239.0)));
        assert!(busy(&i, &Input::default()));
        let j = h.read(&Raw::default(), 9000, false);
        assert!(busy(&j, &i), "lifting the pen has to be heard");
        assert!(!busy(&h.read(&Raw::default(), 9016, false), &j));
    }
}
