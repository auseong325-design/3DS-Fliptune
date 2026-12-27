// SPDX-License-Identifier: MIT
//! A ring turning on the cross pin, a bow sliding round the wire and a blade folding about the wire.
//! In the plane of the hoop the bearing is (-cos(slide), 1 + sin(slide)). The key extends
//! radially out from there, folded by bend. Lengths in cm, seconds, radians.
use super::*;
use core::f32::consts::PI;

type V = [f32; 3];
const EYE: V = [LUG[0], LUG[1], -0.45];
const FLAT: f32 = -0.22848;
const START: V = [FLAT, 0., -0.049];
/// How the bunch lies on the mat with the blade in this direction: 0 to the left, less than 0 away from the thing. The wire rests
/// on the bow of the key, which is as high everywhere, and the blade lies down flat from there.
fn lying(swing: f32) -> V {
    let up = libm::sinf(-swing).max(0.);
    let (s, c) = (libm::sinf(FLAT) / (1. + up), 1. - 0.0258 / (1. + up));
    [libm::asinf(s), -swing, libm::atanf((-0.0477 - up * s) / c)]
}
/// The blade against the edge of the thing on the left, and beside its corner on the right
const ENDS: [f32; 2] = [-3.45, 0.15];
const MASS: f32 = 0.35;
const BALANCE: f32 = 1.35;
// Effective moments about the eye, ring centre and wire, in units of the key's mass.
const INERTIA: V = [6., 5., 3.];
fn add(a: V, b: V) -> V {
    [0, 1, 2].map(|j| a[j] + b[j])
}
fn mul(a: V, k: f32) -> V {
    a.map(|x| x * k)
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross([x, y, z]: V, [a, b, c]: V) -> V {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}

#[derive(Clone, Copy, Debug)]
pub struct Hanging {
    pub pitch: f32,
    pub slide: f32,
    pub bend: f32,
    pub roll: f32,
    pub yaw: f32,
    pub bow: V,
    pub tip: V,
}
#[derive(Clone, Copy)]
struct Links {
    bow: V,
    along: V,
    centre: V,
    tangent: V,
    normal: V,
}
impl Links {
    fn new([p, a, b]: V) -> Self {
        let ((s, c), (u, v), (h, k)) = (libm::sincosf(p), libm::sincosf(a), libm::sincosf(b));
        let bow = [-v, (1. + u) * c, (1. + u) * s];
        let along = [-v * k, u * k * c - h * s, u * k * s + h * c];
        let centre = add(add(bow, mul(along, BALANCE)), [0., MASS * c, MASS * s]);
        Self { bow, along, centre, tangent: [u, v * c, v * s], normal: [v * h, -u * h * c - k * s, -u * h * s + k * c] }
    }
    // Round the bow and sweep the full width of the shoulder along the blade. Use the two
    // boxes of the shell and the row of caps, including their feet and the slide switches.
    fn clear(&self) -> bool {
        let start = add(EYE, self.bow);
        let bow = add(start, mul(self.along, 0.50));
        // Cover the shoulder too, from just before the last corner of the bow.
        let blade = add(start, mul(self.along, 1.03));
        let end = add(start, mul(self.along, 3.84));
        for (edge, below, top, right) in [(2.07, -1., 0.52, 4.35), (1., 0.26, 1.55, 3.86)] {
            if bow[0] < right + 0.68 && bow[1] < edge + 0.68 && bow[2] < top + 0.68 && bow[2] > below - 0.68 {
                return false;
            }
            if blade[0].min(end[0]) < right + 0.36
                && blade[1].min(end[1]) < edge + 0.36
                && blade[2].min(end[2]) < top + 0.36
                && blade[2].max(end[2]) > below - 0.36
            {
                return false;
            }
        }
        true
    }
    fn torque(&self, g: V, bend: f32) -> V {
        [
            cross(self.centre, g)[0],
            (1. + BALANCE * libm::cosf(bend)) * dot(self.tangent, g),
            BALANCE * dot(self.normal, g),
        ]
    }
}

pub(super) struct Chain {
    angle: V,
    velocity: V,
    pull: V,
    w: V,
    basis: [V; 3],
    down: V,
    last: [f32; 2],
    kick: [f32; 2],
    alpha: V,
    up: bool,
    lift: f32,
    still: u8,
    cooldown: u8,
    /// The bow does not hang on the wire at this moment
    slack: bool,
    pub(super) swing: f32,
    pub(super) rate: f32,
}
impl Default for Chain {
    fn default() -> Self {
        Self {
            angle: START,
            velocity: [0.; 3],
            pull: [0.; 3],
            w: [0.; 3],
            basis: [[0.; 3]; 3],
            down: UPRIGHT,
            last: [0.; 2],
            kick: [0.; 2],
            alpha: [0.; 3],
            up: false,
            lift: 0.,
            still: 0,
            cooldown: 0,
            slack: false,
            swing: 0.,
            rate: 0.,
        }
    }
}
impl Toy<KeyRing> {
    /// The fast part of a shake has a sign. The shared tilt for light has already
    /// been smoothed and the shared shake carries only its magnitude.
    pub fn wrist(&mut self, tilt: (f32, f32)) {
        let c = &mut self.state.chain;
        for (j, t) in [axis(tilt.0), axis(tilt.1)].into_iter().enumerate() {
            let d = t - c.last[j];
            c.last[j] = t;
            let kick = (d - d.clamp(-0.04, 0.04)).clamp(-0.15, 0.15);
            if kick != 0. {
                c.kick[j] = kick;
                self.rest = false;
            }
        }
    }
    /// Wrist acceleration without the nominal gravity already in Motion::pull.
    pub fn swung(&mut self, by: &body::Motion) {
        let m = &by.rotation;
        let chain = &mut self.state.chain;
        let up = m[0][0].min(m[2][2]) < 0.99998 || by.w.iter().any(|v| v.abs() > 0.05);
        let w = [0, 1, 2].map(|j| m[0][j] * by.w[0] + m[1][j] * by.w[1] + m[2][j] * by.w[2]);
        let pull = [0, 1, 2].map(|j| by.pull[j] + 912. * m[1][j] + 353. * m[2][j]);
        let alpha = [0, 1, 2].map(|j| (w[j] - chain.w[j]) * 60.);
        if up != chain.up
            || up
                && (dot(alpha, alpha) > 0.3
                    || dot(w, w) > 0.0001
                    || (0..3).any(|j| (pull[j] - chain.pull[j]).abs() > 4.))
        {
            self.rest = false;
            chain.still = 0;
            chain.pull = pull;
        }
        chain.w = w;
        chain.alpha = alpha;
        chain.up = up;
        chain.basis = *m;
        chain.lift = ((1. - m[0][0].min(m[2][2])) * 6.).clamp(0., 1.);
    }
}
impl Chain {
    /// The hand and mat have different normals. A relaxed grip pitches the console
    /// about twelve degrees. Leave room for that and for the tremor of the sensor.
    pub(super) fn push(&mut self, i: &Input) -> [f32; 2] {
        let [x, y, z] = i.ground;
        let pitch = |a: f32| a - a.clamp(-0.27, 0.12);
        let delta = [x - self.down[0], pitch(z) - pitch(self.down[2])];
        self.down = i.ground;
        let quiet = |a: f32, cut: f32| a - a.clamp(-cut, cut);
        // Leaning a little it slides over the mat to where that is lower. On its side or upside down nothing lies on the mat
        // any more: all of the ground is in the picture.
        let hangs = i.off_mat();
        let kick = core::mem::take(&mut self.kick);
        let side = quiet(x, 0.11) + quiet(i.tilt[0], 0.24) * 0.48;
        // the lower screen is never quite level in a hand: what is shaken comes to rest nearer rather than farther away
        let away = y * hangs - (quiet(i.tilt[1], 0.24) * 0.5 + 0.03) * (1. - hangs);
        let jerk = if kick == [0.; 2] { i.shake } else { 0. };
        [
            side + quiet(delta[0], 0.028) * 9. + kick[0] * 29. - jerk * 3.,
            away - quiet(delta[1], 0.028) * 9. + kick[1] * 27. - kick[0] * 9. - jerk * 2.,
        ]
    }
    /// The bow runs round the wire, all the way over the top, also when the ring has reached the end of the eye.
    /// Dry friction holds it wherever it runs out of speed. `push` is to the right and away from the thing; `led`: a finger has
    /// the key and takes it there. `yaw` is the ring before and now.
    pub(super) fn slide(&mut self, o: &mut Events, push: [f32; 2], yaw: [f32; 2], led: Option<f32>) {
        let old = yaw[0] + self.swing;
        let (s, c) = libm::sincosf(old);
        if led.is_none() {
            self.taut(o, -(c * push[0] + s * push[1]) * 1000.);
        }
        let speed = if let Some(to) = led {
            (to - old) * 60.
        } else {
            // Uphill it would only stand on its tip against the edge: the ring, which slides on, pulls it over.
            let over = if c * push[0] > 0. { 0.3 * push[0] } else { 0. };
            let v = 0.93 * self.rate + 3.8 * (s * push[0] - c * push[1] - over) + (yaw[1] - yaw[0]) * 9.;
            v - v.clamp(-0.14, 0.14)
        }
        .clamp(-16., 16.);
        let to = old + speed / 60.;
        let end = to.clamp(ENDS[0], ENDS[1]);
        self.swing = end - yaw[1];
        self.rate = if to == end {
            speed
        } else {
            let comes = (end - old).abs() > 0.006;
            if comes {
                self.knock(o, speed.abs())
            }
            if led.is_some() || speed.abs() < 2. || !comes {
                0.
            } else {
                -speed * 0.25
            }
        };
    }

    fn acceleration(&self, links: &Links) -> V {
        let r = add([EYE[0], EYE[1] - 0.225, EYE[2] - 0.24], mul(links.centre, 1. / (1. + MASS)));
        let spin = add(cross(self.alpha, r), cross(self.w, cross(self.w, r)));
        // The sensor keeps its direction when the hand stops turning the case.
        let corrected = self.down;
        let local = [0, 1, 2].map(|j| {
            self.basis[0][j] * corrected[0] + self.basis[1][j] * corrected[1] + self.basis[2][j] * corrected[2]
        });
        add(add(self.pull, mul(local, 980.)), mul(spin, -1.)).map(|a| a.clamp(-4400., 4400.))
    }
    pub(super) fn knock(&mut self, o: &mut Events, speed: f32) {
        if speed > 3. && self.cooldown == 0 {
            o.hit(Sound::Ring, (speed / 16.).clamp(0.35, 1.), 0.42, 4);
            self.cooldown = 13;
        }
    }
    /// How hard the key pulls at the wire, cm/s2. Thrown inwards and pulled out again, the bow strikes the wire.
    fn taut(&mut self, o: &mut Events, pull: f32) {
        if pull < 0. {
            self.slack = true;
        } else if pull > 300. && core::mem::take(&mut self.slack) {
            self.knock(o, 4. + pull / 500.);
        }
    }
    pub(super) fn idle(&self) -> bool {
        if self.up {
            self.still >= 12
        } else {
            self.rate == 0. && self.angle == lying(self.swing)
        }
    }
    pub(super) fn flies(&mut self, i: &Input, o: &mut Events) -> bool {
        if self.up && (self.down != i.ground || self.kick != [0.; 2]) {
            self.still = 0;
            self.down = i.ground;
        }
        self.advance(o)
    }
    fn advance(&mut self, o: &mut Events) -> bool {
        self.cooldown = self.cooldown.saturating_sub(1);
        if !self.up {
            self.velocity = [0.; 3];
            self.angle = lying(self.swing);
            return false;
        }
        // from the hand it is laid down on the left
        self.swing *= 0.9;
        self.rate = 0.;
        if self.idle() {
            return true;
        }
        let mut links = Links::new(self.angle);
        let kick = core::mem::take(&mut self.kick);
        let g = add(
            self.acceleration(&links),
            [0, 1, 2].map(|j| (self.basis[0][j] * kick[0] + self.basis[1][j] * kick[1]) * 11000.),
        );
        self.alpha = [0.; 3];
        let [_, u, v] = self.velocity;
        self.taut(o, dot(links.along, g) + BALANCE * (u * u + v * v));
        let mut impact: f32 = 0.;
        let before = self.angle;
        for _ in 0..2 {
            let torque = links.torque(g, self.angle[2]);
            for j in 0..3 {
                let old = self.angle[j];
                let moment = INERTIA[j];
                let v0 = self.velocity[j];
                let v = ((v0 + torque[j] / (120. * moment)) * 0.935).clamp(-17., 17.);
                let (min, max) = [(-1.54, 1.54), (0., PI), (-1.88, 1.88)][j];
                let to = old + v / 120.;
                self.angle[j] = to.clamp(min, max);
                let next = Links::new(self.angle);
                let blocked = !next.clear();
                if blocked {
                    self.angle[j] = old
                }
                // Kinetic energy may come only from the drop in the direction of the load.
                let drop = if blocked { 0. } else { dot(add(next.centre, mul(links.centre, -1.)), g) };
                let available = v0 * v0 + 2. * drop / moment;
                if available < 0. {
                    self.angle[j] = old;
                    self.velocity[j] = 0.;
                    continue;
                }
                if !blocked {
                    links = next
                }
                let mut speed = v;
                if speed * speed > available {
                    speed = libm::sqrtf(available).copysign(v)
                }
                if blocked || to != self.angle[j] {
                    impact = impact.max(v0.abs());
                    speed = if v0.abs() > 2. { -0.23 * speed } else { 0. };
                }
                self.velocity[j] = speed;
            }
        }
        self.knock(o, impact);
        if (0..3).all(|j| (before[j] - self.angle[j]).abs() < 0.004) {
            self.still += 1;
            if self.idle() {
                self.velocity = [0.; 3]
            }
        } else {
            self.still = 0
        }
        true
    }
}
impl KeyRing {
    /// The drawer photograph fixes both ends of the carry. Between them the wire drops
    /// about the eye and the blade falls farther than the ring.
    pub fn hanging(&self, there: f32) -> Hanging {
        let k = there.clamp(0., 1.);
        let lift = 4. * k * (1. - k);
        let chain = &self.chain;
        let mut q = lying(chain.swing * k);
        if chain.up {
            q = core::array::from_fn(|j| q[j] + chain.lift * k * (chain.angle[j] - q[j]));
            if !Links::new(q).clear() {
                q = chain.angle;
            }
        } else {
            q[0] -= 0.71 * lift;
            q[2] -= 0.82 * lift;
        }
        let yaw = self.tail.to_radians() * k;
        let (s, c) = libm::sincosf(yaw);
        let turn = |[x, y, z]: V| [c * x - s * y, s * x + c * y, z];
        let links = Links::new(q);
        let bow = add(EYE, turn(links.bow));
        let along = turn(links.along);
        Hanging {
            pitch: q[0],
            slide: q[1],
            bend: q[2],
            // on the mat the higher edge is the one below the wire
            roll: 0.38 * libm::cosf(chain.swing * k) + if chain.up { 0.84 * k * chain.lift } else { 0.88 * lift },
            yaw,
            bow,
            tip: add(bow, mul(along, 3.74)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Independent of the contact proxies. Rotate the rim, shoulder and teeth from
    // art/keys/make.py, including the stock on either side of the centre plane.
    fn check_steel(h: Hanging, mat: bool) {
        let l = Links::new([h.pitch, h.slide, h.bend]);
        let (s, c) = h.yaw.sin_cos();
        let (a, b) = h.roll.sin_cos();
        let check = |x: f32, y: f32| {
            for z in [-0.09, 0.09] {
                let [u, v, w] = add(mul(l.along, x), add(mul(l.tangent, b * y - a * z), mul(l.normal, a * y + b * z)));
                let p = add(h.bow, [c * u - s * v, s * u + c * v, w]);
                let [right, up, out] = p;
                assert!(!mat || out >= -1., "{p:?} under mat {h:?}");
                assert!(right.abs() > 4.35 || up > 2.07 || !(-0.92..=0.26).contains(&out), "{p:?} in shell {h:?}");
                assert!(right.abs() > 3.86 || up > 1. || !(0.26..=1.55).contains(&out), "{p:?} in caps {h:?}");
            }
        };
        for k in -5..=5 {
            let (u, v) = (k as f32 * PI / 6.).sin_cos();
            check(0.50 - 0.66 * v, 0.66 * u);
        }
        for (x, y) in [(1.18, 0.33), (1.18, -0.33), (1.30, -0.24), (3.62, 0.16), (3.84, -0.06), (3.72, -0.24)] {
            check(x, y)
        }
    }
    fn energy(c: &Chain) -> f32 {
        let kinetic = (0..3).map(|j| 0.5 * INERTIA[j] * c.velocity[j] * c.velocity[j]).sum::<f32>();
        kinetic - dot(Links::new(c.angle).centre, c.pull)
    }

    #[test]
    fn ten_thousand_hands_then_hold_still() {
        let mut c = Chain { up: true, ..Chain::default() };
        let mut seed = 73u32;
        let mut pick = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 8388608. - 1.
        };
        let mut o = Events::default();
        for hand in 0..10000 {
            c.still = 0;
            c.w = [pick(), pick(), pick()].map(|x| x * 18.);
            c.alpha = [pick(), pick(), pick()].map(|x| x * 1800.);
            c.pull = [pick(), pick(), pick()].map(|x| x * 2200.);
            c.advance(&mut o);
            assert!(Links::new(c.angle).clear(), "{:?}", c.angle);
            let links = Links::new(c.angle);
            let [pitch, slide, bend] = c.angle;
            check_steel(
                Hanging { pitch, slide, bend, roll: 1.22, yaw: 0., bow: add(EYE, links.bow), tip: [0.; 3] },
                false,
            );
            // Stop the wrist in a different orientation after every throw.
            c.w = [0.; 3];
            let down = [pick(), pick(), pick()];
            c.pull = mul(down, 980. / libm::sqrtf(dot(down, down)));
            c.still = 0;
            for _ in 0..180 {
                if c.idle() {
                    break;
                }
                let was = energy(&c);
                c.advance(&mut o);
                assert!(energy(&c) <= was + 0.004, "{was} -> {}", energy(&c));
                assert!(Links::new(c.angle).clear());
            }
            assert!(c.idle(), "hand {hand}: {:?} {:?} {:?}", c.angle, c.velocity, c.pull);
        }
    }

    #[test]
    fn tilt_slips_but_a_tremor_does_not() {
        let mut k = Keys::new();
        let step = |k: &mut Keys| k.step(&Tune::default());
        let first = k.view().hanging(1.).tip;
        for j in 0..120 {
            k.ground([if j & 1 == 0 { 0.009 } else { -0.009 }, -0.98, -0.208]);
            step(&mut k);
            assert_eq!(first, k.view().hanging(1.).tip);
            assert!(k.events().is_empty());
        }
        for ground in [[1., 0., 0.], [-1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0., 0., -1.]] {
            let before = k.view().hanging(1.).tip;
            k.ground(ground);
            let mut distance = 0f32;
            for _ in 0..180 {
                step(&mut k);
                let p = k.view().hanging(1.).tip;
                distance = distance.max((p[1] - before[1]).abs());
                assert!(p[1] >= 2.31 || p[0] > 8., "{ground:?} {p:?}");
            }
            // straight out of the mat or into it there is no way to go
            assert!((distance > 0.1 || ground[2] != 0.) && k.rest(), "{ground:?} moved {distance}, rest={}", k.rest());
        }
    }
    #[test]
    fn every_position_on_the_mat_clears_the_corners() {
        for degree in -14..=10 {
            for part in 0..=72 {
                let mut key = KeyRing { tail: degree as f32, ..Default::default() };
                key.chain.swing = ENDS[0] + (ENDS[1] - ENDS[0]) * part as f32 / 72. - key.tail.to_radians();
                check_steel(key.hanging(1.), true);
            }
        }
    }
    /// Seen on the first consoles: on its side and upside down the key stopped in the middle of the empty mat.
    #[test]
    fn it_hangs_where_the_ground_is_and_the_pen_takes_it_all_the_way_round() {
        let mut k = Keys::new();
        let direction = |k: &Keys| {
            let h = k.view().hanging(1.);
            libm::atan2f(h.tip[1] - h.bow[1], h.tip[0] - h.bow[0]).to_degrees()
        };
        let roll = |k: &mut Keys, degrees: f32| {
            let (s, c) = degrees.to_radians().sin_cos();
            k.ground([s, -0.978 * c, -0.208 * c]);
            k.tilt((s * 2.).clamp(-1., 1.), 0.);
            for _ in 0..240 {
                k.step(&Tune::default());
            }
            assert!(k.rest(), "{degrees}");
        };
        for (degrees, right) in [(100., true), (-100., false), (90., true), (-90., false)] {
            roll(&mut k, degrees);
            let there = direction(&k).abs();
            assert!(if right { there < 25. } else { there > 155. }, "{degrees}: {there}");
        }
        roll(&mut k, 180.);
        assert!((direction(&k) - 90.).abs() < 20., "{}", direction(&k));
        // upright it stays there; the pen takes it down again, a little further each time
        roll(&mut k, 0.);
        assert!((direction(&k) - 90.).abs() < 20.);
        let [x, y] = k.view().hoop();
        for j in 0..=60 {
            let (s, c) = (90. + 1.5 * j as f32).to_radians().sin_cos();
            let (x, y) = (x + 1.5 * c, y + 1.5 * s);
            k.touch(if j == 0 { Touch::Down(x, y) } else { Touch::Move(x, y) });
            k.step(&Tune::default());
        }
        assert!(direction(&k).abs() > 160., "{}", direction(&k));
        k.touch(Touch::Up);
        roll(&mut k, 0.);
        assert!(direction(&k).abs() > 160.);
    }
    #[test]
    fn throwing_the_blade_keeps_it_going() {
        let mut k = Keys::new();
        for t in [Touch::Down(0., 3.15), Touch::Move(0., 3.29), Touch::Move(0., 3.52)] {
            k.touch(t);
            k.step(&Tune::default());
        }
        let tip = k.view().hanging(1.).tip;
        k.touch(Touch::Up);
        for _ in 0..3 {
            k.step(&Tune::default())
        }
        assert!(k.view().hanging(1.).tip[1] > tip[1] + 0.1);
        for _ in 0..180 {
            k.step(&Tune::default())
        }
        assert!(k.rest());
    }
}
