// SPDX-License-Identifier: MIT
//! Turning a thing in the hand, the same for every toy (`crates/toys/src/body.rs` has the movement).
//!
//! A pen that is drawn over the thing where nothing else is to be moved, or over the empty mat, turns it about both axes of the
//! screen; let go it runs on a little. A tap on the empty mat brings it back to its working side. What faces the hand keeps its
//! touches, whatever the angle; what is turned away has none.
//!
//! Nothing is drawn anew for this: both eyes go round the thing instead (`Eye::round`), and the mat stays below it, as far as the
//! thing is lifted while it is turned.
use super::room::{self, Eye, Hold, LIGHT};
use ft_draw::{mat::sin_cos, Mat, Rgba, Sprite};
use ft_toys::{
    body::{Body, Motion},
    Touch, Tune,
};

/// The box that a thing fills as it lies there, in cm. It is turned about its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub middle: [f32; 3],
    pub half: [f32; 3],
}
/// Points of the pen for one cm of the rules
const PEN: f32 = 30.0;
/// Points before the thing goes along
pub const LOOSE: f32 = 4.0;
/// And on a part that is tapped: a hasty tap slips a little
pub const SLIPS: f32 = 7.0;
/// Parts have their touches as long as the working side looks to the hand at least so much (the cosine)
const FACES: f32 = 0.5;
/// Half of the lower screen that a turned thing has for itself, in points, and the row of its middle: the bar lies below that
const ROOM: (f32, f32) = (150.0, 95.0);
const MIDDLE: f32 = 103.0;
/// So high above the mat the hand has it, in cm, once it has turned by about 0.6
const HELD: f32 = 0.7;

/// The other way of a movement that neither grows nor shears
pub fn undone(m: &Mat) -> Mat {
    let r = &m.0;
    let mut o = Mat::ONE;
    for i in 0..3 {
        for k in 0..3 {
            o.0[i][k] = r[k][i];
        }
        o.0[i][3] = -(0..3).map(|k| r[k][i] * r[k][3]).sum::<f32>();
    }
    o
}
/// A direction as the eye sees it, in the measures of a thing that `by` has turned and that is seen from `tip` at home
pub fn seen_from(by: &Motion, tip: f32, v: [f32; 3]) -> [f32; 3] {
    let ((s, c), m) = (sin_cos(-tip), &by.rotation);
    let [x, y, z] = [0, 1, 2].map(|k| m[0][k] * v[0] + m[1][k] * v[1] + m[2][k] * v[2]);
    [x, c * y - s * z, s * y + c * z]
}
/// Where down is in it: a console is held so that down there is down on the mat
pub fn down_in(by: &Motion, tip: f32) -> [f32; 3] {
    let (s, c) = sin_cos(-tip);
    seen_from(by, tip, [0.0, -s, -c])
}
/// The second axis of the same frame as down_in, away from the eye.
pub fn back_in(by: &Motion, tip: f32) -> [f32; 3] {
    let (s, c) = sin_cos(-tip);
    seen_from(by, tip, [0., c, -s])
}
/// An eye that goes back sees the mat behind the thing as far as before.
fn stepped(eye: Eye, by: [f32; 3]) -> Eye {
    let mut eye = eye.moved(by);
    eye.cam.far -= by[2].min(0.0);
    eye
}
/// Only the turning of it
fn turning(m: &Mat) -> Mat {
    let mut m = *m;
    m.0.iter_mut().for_each(|r| r[3] = 0.0);
    m
}
/// `part` of a turning, from none to all of it
fn part(r: &Mat, part: f32) -> Mat {
    let m = &r.0;
    let axis = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
    let two = libm::sqrtf(axis.iter().map(|v| v * v).sum());
    let cos = ((m[0][0] + m[1][1] + m[2][2] - 1.0) * 0.5).clamp(-1.0, 1.0);
    let angle = libm::atan2f(two * 0.5, cos) * part;
    let mut n = axis;
    if two < 1e-3 {
        if cos > 0.0 {
            return Mat::ONE;
        }
        // half a turn: the axis is what stays where it is
        let k = (0..3).fold(0, |a, b| if m[b][b] > m[a][a] { b } else { a });
        n = [0, 1, 2].map(|i| m[i][k] + (i == k) as u8 as f32);
    }
    let long = libm::sqrtf(n.iter().map(|v| v * v).sum()).max(1e-6);
    let [x, y, z] = n.map(|v| v / long);
    let (s, c) = ft_draw::mat::sin_cos(angle);
    let d = 1.0 - c;
    Mat([
        [c + x * x * d, x * y * d - z * s, x * z * d + y * s, 0.0],
        [y * x * d + z * s, c + y * y * d, y * z * d - x * s, 0.0],
        [z * x * d - y * s, z * y * d + x * s, c + z * z * d, 0.0],
    ])
}

/// A thing as it is turned, for whoever draws it and what it throws on the mat
#[derive(Clone, Copy)]
pub struct Turned {
    /// From where it lies at home to where it is, in the room
    pub at: Mat,
    /// How far it is lifted, in cm
    pub high: f32,
    pub solid: Solid,
    /// The farthest end of what hangs on it, outside of the box: that is to be seen, too
    pub end: [f32; 3],
    /// Centre and radius of a loop which can reach farther than the tip it carries.
    pub loop_at: Option<([f32; 3], f32)>,
    /// 0 at home, 1 from about 40 degrees on: what is made for the view from the front goes away with it
    pub away: f32,
}
impl Turned {
    /// The mat as the eye sees it: the thing stays where it is, and the mat goes down.
    pub fn mat(&self, eye: Eye) -> Eye {
        eye.round(&Mat::moved(0.0, 0.0, -self.high))
    }
    /// The eye of a screen while the thing is turned: it goes so far back that all of it has room, looks at its middle, and goes along
    /// where the hand would draw the thing out of the picture.
    pub fn framed(&self, eye: Eye, lower: bool) -> Eye {
        let (k, zoom) = (self.away, eye.zoom());
        let ([lo, hi], near) = self.seen(&(eye.cam.view * self.at));
        let [x, y] = [0, 1].map(|i| (lo[i] + hi[i]) * 0.5);
        let z = eye.cam.view.point(self.solid.middle)[2];
        let to = if !lower {
            let long = libm::sqrtf(self.solid.half.iter().map(|v| v * v).sum());
            let back = (long * zoom / 112.0 + z).max(0.0);
            let [x, y, _] = eye.cam.view.point(self.solid.middle);
            [-0.8 * x * k, (0.4 - y) * 0.8 * k, -back * k]
        } else {
            // below it is as large as it can be: no farther than it takes with this side to the eye. The hand still moves it a little.
            let [wide, high] = [0, 1].map(|i| (hi[i] - lo[i]) * 0.5);
            let far = ((wide / ROOM.0).max(high / ROOM.1) * zoom + near - z).max(-z);
            let up = (120.0 - MIDDLE) / zoom * far;
            [-0.75 * x * k, (up - y) * 0.75 * k, -(far + z) * k]
        };
        // what is in the picture at home stays in it, and what stands out of it there comes in as it is turned away
        let ([low, top], home) = self.seen(&eye.cam.view);
        let window = if lower { [(-ROOM.0, ROOM.0), (-78.0, 112.0)] } else { [(-190.0, 190.0), (-114.0, 114.0)] };
        let window = [0, 1].map(|i| {
            let (a, b) = window[i];
            let mix = |edge: f32, v: f32| (edge + (v * zoom / -home - edge) * (1.0 - k)) / zoom;
            (mix(a, low[i].min(a * -home / zoom)), mix(b, top[i].max(b * -home / zoom)))
        });
        let fits = [0, 1].map(|i| (hi[i] - lo[i]) / (window[i].1 - window[i].0));
        let far = (-near - to[2]).max(fits[0]).max(fits[1]);
        let stays = |i: usize| {
            let (a, b) = (window[i].0 * far, window[i].1 * far);
            to[i] + (a - lo[i] - to[i]).max(0.0) - (hi[i] + to[i] - b).max(0.0)
        };
        stepped(eye, [stays(0), stays(1), -near - far])
    }
    /// From where to where it reaches before an eye, to the right and up, and how near it comes. `on`: the thing before that eye
    fn seen(&self, on: &Mat) -> ([[f32; 2]; 2], f32) {
        let [x, y, z] = on.point(self.solid.middle);
        let [wide, high, deep] = on.0.map(|r| r.iter().zip(self.solid.half).map(|(r, h)| r.abs() * h).sum::<f32>());
        let [a, b, c] = on.point(self.end);
        let mut lo = [(x - wide).min(a), (y - high).min(b)];
        let mut hi = [(x + wide).max(a), (y + high).max(b)];
        let mut near = (z + deep).max(c);
        if let Some((centre, r)) = self.loop_at {
            let p = on.point(centre);
            for i in 0..2 {
                lo[i] = lo[i].min(p[i] - r);
                hi[i] = hi[i].max(p[i] + r);
            }
            near = near.max(p[2] + r);
        }
        ([lo, hi], near)
    }
    /// Where a point of the thing throws its shadow, on the height `level` of the mat below it
    fn falls(&self, p: [f32; 3], level: f32) -> (f32, f32) {
        let [x, y, z] = self.at.point(p);
        let up = z + self.high - level;
        (x - LIGHT[0] / LIGHT[2] * up, y - LIGHT[1] / LIGHT[2] * up)
    }
    /// What something round and long throws on the mat, from one end to the other and `r` thick. `s`: a soft rectangle, whose
    /// height goes along it
    pub fn rod(&self, l: &mut ft_draw::List, eye: &Eye, s: &Sprite, ends: [[f32; 3]; 2], [r, level, dark]: [f32; 3]) {
        let [a, b] = ends.map(|p| self.falls(p, level));
        let c = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let (dx, dy) = ((b.0 - a.0) / 2.0, (b.1 - a.1) / 2.0);
        let long = libm::hypotf(dx, dy);
        let n = if long > 0.01 { (dx / long, dy / long) } else { (0.0, 1.0) };
        let soft = 0.9 + 0.08 * self.high;
        let (wide, long) = (r + soft, long + r * 0.5 + soft);
        let color = Rgba([6, 22, 24, (dark / (1.0 + 0.10 * self.high) * 255.0) as u8]);
        room::sheet(l, eye, &eye.before(&Mat::ONE), s, (0.0, 1.0), (2, 3), ft_draw::Blend::Alpha, color, &|x, y| {
            let (u, v) = ((2.0 * x - 1.0) * wide, (1.0 - 2.0 * y) * long);
            [c.0 + n.1 * u + n.0 * v, c.1 - n.0 * u + n.1 * v, level]
        });
    }
    /// See `room::shadow`: what a flat thing at `at`, `below` above its level, throws on the mat when it is turned.
    /// `eye`: the one of `mat`. `hides`: the thing is opaque so far from the middle of `at`; what lies behind that is not painted.
    #[allow(clippy::too_many_arguments)]
    pub fn shadow(
        &self,
        l: &mut ft_draw::List,
        eye: &Eye,
        s: &Sprite,
        half: (f32, f32),
        at: &Mat,
        below: f32,
        high: f32,
        dark: f32,
        hides: Option<(f32, f32)>,
    ) {
        let on = self.at * *at;
        // along the light down to the mat: as far aside as it is higher than at home
        let level = at.point([0.0; 3])[2] + below - high;
        let fall = |[x, y, z]: [f32; 3]| (x - LIGHT[0] / LIGHT[2] * z, y - LIGHT[1] / LIGHT[2] * z);
        let [x, y, z] = on.point([0.0; 3]);
        let c = fall([x - LIGHT[0] * 0.35, y - LIGHT[1] * 0.35, z + self.high - level + below]);
        let grown = self.high * 0.1;
        let (mut a, mut b) =
            (fall(on.direction([half.0 + grown, 0.0, 0.0])), fall(on.direction([0.0, half.1 + grown, 0.0])));
        let long = |v: (f32, f32)| libm::hypotf(v.0, v.1);
        // seen by the light from its edge it is still as thick as it is
        let thick = fall(on.direction([0.0, 0.0, self.solid.half[2]]));
        let edge = 0.8 + grown;
        let fat = |a: (f32, f32), b: &mut (f32, f32)| {
            let l = long(a).max(0.01);
            let n = (-a.1 / l, a.0 / l);
            let wide = b.0 * n.0 + b.1 * n.1;
            let least = (thick.0 * n.0 + thick.1 * n.1).abs() + edge;
            let more = (least - wide.abs()).max(0.0) * if wide < 0.0 { -1.0 } else { 1.0 };
            *b = (b.0 + n.0 * more, b.1 + n.1 * more);
        };
        if long(a) > long(b) {
            fat(a, &mut b);
        } else {
            fat(b, &mut a);
        }
        let soft = dark / (1.0 + 0.24 * self.high);
        let color = Rgba([6, 22, 24, (soft * 255.0) as u8]);
        let before = eye.before(&Mat::ONE);
        let to = |x: f32, y: f32| {
            let (u, v) = (2.0 * x - 1.0, 1.0 - 2.0 * y);
            [c.0 + a.0 * u + b.0 * v, c.1 + a.1 * u + b.1 * v, level]
        };
        let Some(hides) = hides else {
            room::sheet(l, eye, &before, s, (0.0, 1.0), (4, 3), ft_draw::Blend::Alpha, color, &to);
            return;
        };
        // the eye and the mat as the thing sees them: it stands `high` above that
        let back = undone(&on) * Mat::moved(0.0, 0.0, -self.high);
        let from = back.point(undone(&eye.cam.view).point([0.0; 3]));
        const N: (usize, usize) = (6, 4);
        let mut p = [[((0.0, 0.0, 0.0), (0.0, 0.0), false); N.0 + 1]; N.1 + 1];
        for (j, row) in p.iter_mut().enumerate() {
            for (i, p) in row.iter_mut().enumerate() {
                let (x, y) = (i as f32 / N.0 as f32, j as f32 / N.1 as f32);
                let lies = to(x, y);
                let seen = back.point(lies);
                // where the line from the eye goes through the middle of the thing
                let k = from[2] / (from[2] - seen[2]);
                let [a, b] = [0, 1].map(|k0| (from[k0] + (seen[k0] - from[k0]) * k).abs());
                let hidden = from[2] * seen[2] < 0.0 && a < hides.0 && b < hides.1;
                let uv = (s.x as f32 + x * s.w as f32, s.y as f32 + y * s.h as f32);
                *p = (eye.spot(&before, lies), uv, hidden);
            }
        }
        for (i, j) in (0..N.1).flat_map(|j| (0..N.0).map(move |i| (i, j))) {
            let q = [p[j][i], p[j][i + 1], p[j + 1][i], p[j + 1][i + 1]];
            if !q.iter().all(|q| q.2) {
                let at = q.map(|q| (q.0 .0, q.0 .1));
                l.quad(s.tex, ft_draw::Blend::Alpha, at, q.map(|q| q.1), [color; 4], q.map(|q| q.0 .2));
            }
        }
    }
}

/// What the pen has come down on
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Under {
    /// The side that faces the hand
    Face,
    /// The thing, but a side of it that has nothing to touch
    Away,
    Mat,
}
/// A thing and how it is turned
#[derive(Default)]
pub struct Turn {
    body: Body,
    from: (f32, f32),
    loose: f32,
    held: bool,
    drawn: bool,
    /// It was turned since it was at home the last time
    out: bool,
    /// It has been turned over at once and is on its way round
    comes: bool,
}
impl Turn {
    /// Still at home, and nobody has it
    pub fn home(&self) -> bool {
        !self.out
    }
    pub fn rest(&self) -> bool {
        !self.held && self.body.rest()
    }
    pub fn motion(&self) -> &Motion {
        self.body.view()
    }
    pub fn down(&mut self, p: (f32, f32)) {
        self.down_on(p, LOOSE);
    }
    /// The same, and it goes along only after `loose` points.
    pub fn down_on(&mut self, p: (f32, f32), loose: f32) {
        self.loose = loose;
        (self.from, self.held, self.drawn, self.comes) = (p, true, false, false);
        self.body.touch(Touch::Down(p.0 / PEN, -p.1 / PEN));
    }
    /// True as soon as the thing goes along
    pub fn to(&mut self, p: (f32, f32)) -> bool {
        if self.held && !self.drawn && libm::hypotf(p.0 - self.from.0, p.1 - self.from.1) >= self.loose {
            (self.drawn, self.out) = (true, true);
        }
        if self.drawn {
            self.body.touch(Touch::Move(p.0 / PEN, -p.1 / PEN));
        }
        self.drawn
    }
    /// The pen is lifted. Gives whether it was only a tap
    pub fn up(&mut self) -> bool {
        let tap = self.held && !self.drawn;
        if self.held {
            self.body.touch(Touch::Up);
        }
        (self.held, self.drawn) = (false, false);
        tap
    }
    pub fn go_home(&mut self) {
        if self.out {
            self.body.home();
        }
    }
    /// It gives way a little to a tap on a side where there is nothing
    pub fn nod(&mut self, right: f32, up: f32) {
        self.out = true;
        self.body.nod(1, right.clamp(-1.0, 1.0) * 1.6);
        self.body.nod(0, -up.clamp(-1.0, 1.0) * 1.6);
    }
    /// The pen has a part of it: that stands still now
    pub fn stop(&mut self) {
        if self.out {
            self.down((0.0, 0.0));
            self.up();
        }
    }
    /// The circle pad, where the toy has no use for it
    pub fn pad(&mut self, x: f32, y: f32) {
        self.out |= x != 0.0 || y != 0.0;
        self.body.pad(x, y);
    }
    /// One step of 1/60 s. True while it moves
    pub fn step(&mut self) -> bool {
        // Before the drag threshold there is no motion to integrate or repaint.
        if self.rest() || self.held && self.home() {
            return false;
        }
        self.body.step(&Tune::default());
        if self.body.rest() && !self.held {
            let r = self.body.view().rotation;
            // what is left of it nobody sees
            if r[0][0] > 0.99999 && r[1][1] > 0.99999 {
                (self.out, self.comes) = (false, false);
            }
        }
        true
    }
    /// The toy has turned itself over about the upright axis (`side`) or the level one, so that the side which looked away is its
    /// working side now: the thing stays as it is seen.
    pub fn turned_over(&mut self, side: bool) {
        self.body.over(side);
    }
    /// The other side up, all the way round by itself
    pub fn turn_over(&mut self, side: bool) {
        self.turned_over(side);
        (self.out, self.comes) = (true, true);
        self.go_home();
    }
    /// A hand has turned it so far that what looked away could be its working side
    pub fn from_behind(&self) -> bool {
        !self.comes && self.faces() < -0.2
    }
    /// How much the working side faces the hand: 1 at home, 0 from its edge, -1 from behind
    pub fn faces(&self) -> f32 {
        self.body.view().rotation[2][2]
    }
    /// Turned before an eye at `lower`; `there`: how much of it is still seen on the way to the drawer
    pub fn turned(&self, solid: &Solid, lower: &Hold, there: f32) -> Option<Turned> {
        if !self.out {
            return None;
        }
        let v = lower.view();
        let m = self.body.view();
        let [a, b, c] = m.visual();
        let r = part(&Mat([[a[0], a[1], a[2], 0.0], [b[0], b[1], b[2], 0.0], [c[0], c[1], c[2], 0.0]]), there);
        let away = room::smooth((1.0 - r.0[2][2].min(r.0[0][0])) * 4.0);
        let [x, y, z] = v.point(solid.middle);
        let e = Mat::moved(x + m.at[0] * there, y + m.at[1] * there, z) * r * Mat::moved(-x, -y, -z);
        let at = undone(&v) * e * v;
        let reach: f32 = (0..3).map(|k| at.0[2][k].abs() * solid.half[k]).sum();
        let high = (reach - solid.half[2]).max(0.0) + HELD * away;
        Some(Turned { at, high, solid: *solid, end: solid.middle, loop_at: None, away })
    }
    /// What lies under a point of the lower screen, and where the pen would be on it if the thing lay at home. `front`: the height of
    /// what is touched.
    pub fn under(&self, t: &Turned, lower: &Hold, front: f32, p: (f32, f32)) -> (Under, (f32, f32)) {
        let home = room::lower(lower);
        let eye = t.framed(home, true);
        // the line of the eye through this point, before the eye and at the thing as it lies at home
        let back = undone(&(eye.cam.view * t.at));
        let ray = back.direction(eye.ray(p));
        let from = back.point([0.0; 3]);
        let Solid { middle, half } = t.solid;
        let (mut near, mut far) = (0.0f32, f32::MAX);
        for k in 0..3 {
            let d = if ray[k].abs() < 1e-5 { 1e-5 } else { ray[k] };
            let (a, b) = ((middle[k] - half[k] - from[k]) / d, (middle[k] + half[k] - from[k]) / d);
            (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
        }
        let hit = near < far;
        if self.faces() < FACES {
            return (if hit { Under::Away } else { Under::Mat }, p);
        }
        // the plane through the working side, square to how the hand sees it at home
        let v = home.cam.view;
        let n = undone(&turning(&v)).direction([0.0, 0.0, 1.0]);
        // what stands is touched on its front
        let on = if n[2] > 0.9 { [middle[0], middle[1], front] } else { [middle[0], middle[1] - half[1], middle[2]] };
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let k = dot([0, 1, 2].map(|i| on[i] - from[i]), n) / dot(ray, n);
        let (x, y, _) = home.spot(&v, [0, 1, 2].map(|i| from[i] + ray[i] * k));
        (if hit { Under::Face } else { Under::Mat }, (x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const BOX: Solid = Solid { middle: [0.0; 3], half: [5.0, 3.2, 0.6] };
    fn hold() -> Hold {
        Hold::straight(29.0, (160.0, 105.0), 0.435)
    }
    fn drag(t: &mut Turn, from: (f32, f32), to: (f32, f32), steps: u32) {
        t.down(from);
        for i in 1..=steps {
            let k = i as f32 / steps as f32;
            t.to((from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
            t.step();
        }
    }
    fn settle(t: &mut Turn) -> u32 {
        (0..1200).take_while(|_| t.step()).count() as u32
    }

    #[test]
    fn a_pen_turns_it_and_a_tap_on_the_mat_brings_it_back() {
        let mut t = Turn::default();
        settle(&mut t);
        assert!(t.home() && t.turned(&BOX, &hold(), 1.0).is_none());
        // a hand that only trembles turns nothing
        drag(&mut t, (20.0, 20.0), (22.0, 21.0), 6);
        assert!(!t.step());
        assert!(t.up() && t.home());
        drag(&mut t, (40.0, 120.0), (260.0, 120.0), 20);
        assert!(!t.up() && !t.home());
        let ran = settle(&mut t);
        assert!((10..600).contains(&ran), "it runs on and stops: {ran}");
        t.go_home();
        let back = settle(&mut t);
        assert!(back < 90 && t.home(), "home within a second and a half: {back}");
    }
    #[test]
    fn it_follows_the_pen_to_the_right_and_up() {
        for (to, axis) in [((230.0, 120.0), 0), ((160.0, 50.0), 1)] {
            let mut t = Turn::default();
            drag(&mut t, (160.0, 120.0), to, 20);
            let m = t.turned(&BOX, &hold(), 1.0).unwrap().at;
            let front = m.point([0.0, 0.0, 5.0]);
            assert!(front[axis] > 1.0, "{front:?}");
        }
    }
    #[test]
    fn nothing_of_it_goes_through_the_mat() {
        let mut t = Turn::default();
        t.down((0.0, 0.0));
        for i in 1..400 {
            t.to((i as f32 * 7.0, i as f32 * 3.0));
            t.step();
            let Some(m) = t.turned(&BOX, &hold(), 1.0) else { continue };
            for c in 0..8 {
                let s = |k: usize| if c >> k & 1 == 0 { -1.0 } else { 1.0 };
                let p = m.at.point([0, 1, 2].map(|k| BOX.half[k] * s(k)));
                assert!(p[2] + m.high > -BOX.half[2] - 0.01, "{p:?} {}", m.high);
            }
            let n = m.at.direction([0.0, 0.0, 1.0]);
            assert!((n.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3);
        }
    }
    #[test]
    fn all_of_it_stays_in_the_picture_below() {
        // a cassette, and a telephone of which only the keys are seen at rest
        let phone = Solid { middle: [0.0, 0.0, 0.0], half: [2.4, 9.3, 0.7] };
        // the switch tester with the ring that hangs on it
        let tester = Solid { middle: [0.0, 0.225, 0.24], half: [4.35, 1.85, 1.24] };
        let ring = [4.45, 4.27, -0.68];
        for (solid, hold, end) in [
            (BOX, hold(), None),
            (phone, Hold::straight(22.0, (160.0, 22.0), 0.7), None),
            (tester, Hold::straight(34.0, (160.0, 151.0), 1.48), Some(ring)),
        ] {
            for way in [(5.0, 3.0), (5.0, 0.0), (-5.0, 0.0), (0.0, 4.0), (0.0, -4.0)] {
                let mut t = Turn::default();
                t.down((0.0, 0.0));
                let mut last = None;
                for i in 1..500 {
                    t.to((i as f32 * way.0, i as f32 * way.1));
                    t.step();
                    let Some(m) = t.turned(&solid, &hold, 1.0) else { continue };
                    let m = Turned { end: end.unwrap_or(m.end), ..m };
                    // drawn aside at its working side, too; only the telephone is larger than the picture there
                    if solid == phone && m.away < 1.0 {
                        continue;
                    }
                    let eye = m.framed(room::lower(&hold), true);
                    let see = |p| eye.spot(&(eye.cam.view * m.at), p);
                    let corners = (0..8).map(|c| {
                        let s = |k: usize| if c >> k & 1 == 0 { -1.0 } else { 1.0 };
                        see([0, 1, 2].map(|k| solid.middle[k] + solid.half[k] * s(k)))
                    });
                    for (x, y, _) in corners.chain(end.map(see)) {
                        assert!((0.0..320.0).contains(&x) && (0.0..208.0).contains(&y), "{way:?} {i}: {x} {y}");
                    }
                    let (x, y, _) = see(solid.middle);
                    let far = last.map_or(0.0, |(a, b): (f32, f32)| libm::hypotf(x - a, y - b));
                    assert!(far < 12.0, "it jumps: {far}");
                    last = (solid != phone).then_some((x, y));
                }
            }
        }
    }
    #[test]
    fn a_part_is_found_where_it_is_seen_at_any_angle() {
        for tip in [0.0, -1.2] {
            let h = Hold { tip, ..hold() };
            let mut t = Turn::default();
            drag(&mut t, (160.0, 120.0), (185.0, 100.0), 20);
            t.up();
            settle(&mut t);
            let m = t.turned(&BOX, &h, 1.0).unwrap();
            let eye = room::lower(&h);
            let front = 0.435;
            let on = if tip == 0.0 { [0.0, 0.0, front] } else { [0.0, -BOX.half[1], 0.0] };
            // where it lies at home, and where that is seen now
            let flat = undone(&turning(&h.view()));
            for (x, y) in [(2.1, 0.3), (-4.0, -2.0), (4.0, 2.5)] {
                let d = flat.direction([x, y, 0.0]);
                let p = [0, 1, 2].map(|k| d[k] + on[k]);
                let at_home = eye.spot(&eye.cam.view, p);
                let round = m.framed(eye, true);
                let now = round.spot(&(round.cam.view * m.at), p);
                let (under, q) = t.under(&m, &h, front, (now.0, now.1));
                assert!((q.0 - at_home.0).abs() < 0.2 && (q.1 - at_home.1).abs() < 0.2, "{q:?} {at_home:?}");
                assert!(under == Under::Face || tip != 0.0);
            }
            assert_eq!(t.under(&m, &h, front, (4.0, 4.0)).0, Under::Mat);
        }
    }
    #[test]
    fn what_hangs_loose_falls_to_the_mat_at_any_angle() {
        for tip in [0.0, -1.2] {
            let h = Hold { tip, ..hold() };
            let mut t = Turn::default();
            for (x, y) in [(150.0, 0.0), (0.0, 290.0), (70.0, 90.0)] {
                drag(&mut t, (0.0, 0.0), (x, y), 40);
                let d = down_in(t.motion(), h.tip);
                let down = t.turned(&BOX, &h, 1.0).unwrap().at.direction(d);
                assert!(down[2] < -0.999, "{d:?} {down:?}");
            }
        }
        assert!(down_in(Turn::default().motion(), hold().tip)[2] < -0.999);
    }
    #[test]
    fn from_behind_there_is_only_the_thing() {
        let mut t = Turn::default();
        // half a turn is about 300 points
        drag(&mut t, (10.0, 120.0), (309.0, 120.0), 60);
        assert!(t.faces() < -0.5, "{}", t.faces());
        let m = t.turned(&BOX, &hold(), 1.0).unwrap();
        assert_eq!(t.under(&m, &hold(), 0.435, (160.0, 105.0)).0, Under::Away);
        // on the way back to the drawer less and less of it is left
        let half = t.turned(&BOX, &hold(), 0.5).unwrap();
        assert!(half.at.0[2][2].abs() < 0.4 && t.turned(&BOX, &hold(), 0.0).unwrap().at.0[2][2] > 0.999);
    }
    #[test]
    fn turned_over_by_the_toy_it_is_seen_as_before_and_goes_home_on_its_new_side() {
        let mut t = Turn::default();
        drag(&mut t, (10.0, 120.0), (300.0, 120.0), 60);
        // held still for a moment it does not run on
        for _ in 0..20 {
            t.step();
        }
        t.up();
        settle(&mut t);
        let before = t.turned(&BOX, &hold(), 1.0).unwrap().at;
        t.turned_over(true);
        // the toy draws itself turned over from now on
        let after = t.turned(&BOX, &hold(), 1.0).unwrap().at * Mat::turn_y(core::f32::consts::PI);
        for (a, b) in before.0.iter().flatten().zip(after.0.iter().flatten()) {
            assert!((a - b).abs() < 1e-3, "{before:?} {after:?}");
        }
        assert!(t.faces() > 0.8);
        t.go_home();
        assert!(settle(&mut t) < 60 && t.home());
    }
}
