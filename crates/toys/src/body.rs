// SPDX-License-Identifier: MIT
//! Shared free turn from body.c. Give it only gestures starting on the shell.
//! The caller owns capture until Up or Cancel, even beyond the silhouette.
//! Drag distances are cm on the glass, about 30 points per cm.
//! The D-pad and circle pad turn. A takes the object back to its rest.
//! The rows of rotation face the eye. visual() includes the short nod.
//! at is the offset in cm. Apply the same transform to every attached part.
//! pull is local gravity in cm/s² including the moving wrist.
//! jolt is 0..12. nod adds a bounded impact in radians per second.
//! No sounds here. Contacts and their strength belong to each toy.
//! Only the initial presentation angles persist across visits.
use super::*;
pub type Body = Toy<Motion>;
type Matrix = [[f32; 3]; 3];
const ID: Matrix = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn spin(m: &mut Matrix, w: [f32; 3], dt: f32) {
    let [x, y, z] = w.map(|v| v * dt);
    if x * x + y * y + z * z < 1e-12 {
        return;
    }
    let [a, b, c] = *m;
    for k in 0..3 {
        m[0][k] = a[k] + y * c[k] - z * b[k];
        m[1][k] = b[k] + z * a[k] - x * c[k];
    }
    let n = 1.5 - 0.5 * dot(m[0], m[0]);
    m[0] = m[0].map(|v| v * n);
    let k = dot(m[0], m[1]);
    for j in 0..3 {
        m[1][j] -= k * m[0][j];
    }
    let n = 1.5 - 0.5 * dot(m[1], m[1]);
    m[1] = m[1].map(|v| v * n);
    let [a, b, _] = *m;
    m[2] = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}
fn error(m: Matrix, home: Matrix) -> [f32; 3] {
    let e = home.map(|h| m.map(|r| dot(h, r)));
    let d = [e[2][1] - e[1][2], e[0][2] - e[2][0], e[1][0] - e[0][1]].map(|v| v * 0.5);
    if e[0][0] + e[1][1] + e[2][2] >= 1. {
        return d;
    }
    let s = libm::sqrtf(dot(d, d));
    if s < 0.05 {
        // Near half a turn, use the largest diagonal to recover its axis.
        let mut k = 0;
        for j in 1..3 {
            if e[j][j] > e[k][k] {
                k = j;
            }
        }
        let mut axis = e[k];
        axis[k] += 1.;
        let n = libm::sqrtf(dot(axis, axis)).max(0.01);
        return axis.map(|v| v / n);
    }
    d.map(|v| v * ((2. - s) / s))
}
pub struct Motion {
    pub rotation: Matrix,
    pub at: [f32; 2],
    pub pull: [f32; 3],
    pub jolt: f32,
    pub w: [f32; 3],
    home: Matrix,
    angles: [f32; 2],
    nod: [f32; 3],
    rate: [f32; 3],
    to: [f32; 2],
    speed: [f32; 2],
    acc: [f32; 2],
    pending: [f32; 2],
    past: [[f32; 2]; 16],
    turn: usize,
    homing: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            rotation: ID,
            at: [0.; 2],
            pull: [0., -912., -353.],
            jolt: 0.,
            w: [0.; 3],
            home: ID,
            angles: [0.; 2],
            nod: [0.; 3],
            rate: [0.; 3],
            to: [0.; 2],
            speed: [0.; 2],
            acc: [0.; 2],
            pending: [0.; 2],
            past: [[0.; 2]; 16],
            turn: 0,
            homing: false,
        }
    }
}
impl Toy<Motion> {
    pub fn pose(&mut self, pitch: f32, yaw: f32) {
        *self = Self::new();
        self.state.place(pitch, yaw);
    }
    pub fn home(&mut self) {
        self.state.homing = true;
        self.rest = false;
    }
    /// What lay on its back has become the front: half a turn less about the upright axis of the thing (`side`) or its level one.
    pub fn over(&mut self, side: bool) {
        let k = !side as usize;
        for row in &mut self.state.rotation {
            row[k] = -row[k];
            row[2] = -row[2];
        }
        self.rest = false;
    }
    pub fn nod(&mut self, axis: usize, speed: f32) {
        if let Some(w) = self.state.rate.get_mut(axis) {
            *w = (*w + finite(speed)).clamp(-6., 6.);
            self.rest = false;
        }
    }
}
impl Motion {
    fn place(&mut self, x: f32, y: f32) {
        self.angles = [finite(x) % TAU, finite(y) % TAU];
        let (a, b) = libm::sincosf(self.angles[0]);
        let (c, d) = libm::sincosf(self.angles[1]);
        let (s, t) = libm::sincosf(-libm::atan2f(a * c, b));
        self.home = [
            [d * t, -d * s, c],
            [a * c * t + b * s, b * t - a * c * s, -a * d],
            [a * s - b * c * t, b * c * s + a * t, b * d],
        ];
        self.rotation = self.home;
    }
    pub fn visual(&self) -> Matrix {
        let mut m = self.rotation;
        spin(&mut m, self.nod, 1.);
        m
    }
    fn advance(&mut self, held: bool) {
        if held {
            for k in 0..2 {
                let target = self.pending[k] * (0.0105 * 240.);
                self.w[k] += (target - self.w[k]) * 0.30;
                self.w[k] = self.w[k].clamp(-18., 18.);
                self.past[self.turn][k] = self.w[k];
                self.pending[k] = (self.pending[k] - self.w[k] * DT / 0.0105).clamp(-60., 60.);
            }
            self.turn = (self.turn + 1) & 15;
        } else if self.homing {
            let e = error(self.rotation, self.home);
            let mut n = 0.;
            for (v, d) in self.w.iter_mut().zip(e) {
                *v += ((d * 13.).clamp(-11., 11.) - *v) * 0.075;
                n += d * d + *v * *v * 0.001;
            }
            if n < 1e-5 {
                self.homing = false;
                self.rotation = self.home;
                self.w = [0.; 3];
            }
        } else {
            let k = 1. - DT * if self.w.iter().map(|v| v.abs()).sum::<f32>() > 1. { 1.7 } else { 4. };
            for v in &mut self.w {
                *v *= k;
                if v.abs() < 0.00024 {
                    *v = 0.;
                }
            }
        }
        spin(&mut self.rotation, self.w, DT);
        for (a, w) in self.nod.iter_mut().zip(&mut self.rate) {
            *w += (-900. * *a - 26. * *w) * DT;
            *a += *w * DT;
            if a.abs() < 1e-4 && w.abs() < 1e-2 {
                *a = 0.;
                *w = 0.;
            }
        }
        let mut g = [0., -912., -353.];
        for (k, gravity) in g.iter_mut().take(2).enumerate() {
            let a = (self.to[k] - self.at[k]) * 900. - self.speed[k] * 42.;
            self.speed[k] += a * DT;
            self.at[k] += self.speed[k] * DT;
            self.acc[k] += (a - self.acc[k]) * 0.5;
            if (self.at[k] - self.to[k]).abs() < 1e-5 && self.speed[k].abs() < 1e-3 && self.acc[k].abs() < 1e-2 {
                self.at[k] = self.to[k];
                self.speed[k] = 0.;
                self.acc[k] = 0.;
            }
            *gravity -= self.acc[k] * 2.2;
        }
        let rough = (self.acc[0].abs() + self.acc[1].abs()) * 0.006
            + if held { (self.w[0].abs() + self.w[1].abs()) * 0.12 } else { 0. };
        let rate = if rough > self.jolt { 0.2 } else { 0.015 };
        follow(&mut self.jolt, rough.min(12.), rate);
        for k in 0..3 {
            self.pull[k] = self.rotation[0][k] * g[0] + self.rotation[1][k] * g[1] + self.rotation[2][k] * g[2];
        }
    }
}

impl Rules for Motion {
    const ID: u8 = 16;
    fn tick(&mut self, i: &Input, _: &Tune<'_>, _: &mut Events) {
        if i.down {
            self.homing = false;
            self.past = [[0.; 2]; 16];
            self.pending = [0.; 2];
            self.to = self.at;
            self.w = [0.; 3];
        }
        if i.held {
            self.pending[0] -= i.delta[1] * 30.;
            self.pending[1] += i.delta[0] * 30.;
            for (k, cap) in [1.5, 1.2].into_iter().enumerate() {
                self.to[k] = (self.to[k] + i.delta[k] * 0.66).clamp(-cap, cap);
            }
        } else if i.up {
            self.w = [0.; 3];
            if i.drag && !i.cancel {
                for n in 8..16 {
                    let a = self.past[self.turn.wrapping_sub(n) & 15];
                    self.w[0] += a[0] * 0.125;
                    self.w[1] += a[1] * 0.125;
                }
                self.w = self.w.map(|v| (v * 0.85).clamp(-8., 8.));
            }
            self.to = [0.; 2];
        } else {
            let axes = [i.key(DOWN) as i32 as f32 - i.key(UP) as i32 as f32 - i.pad[1], i.cross() + i.pad[0]];
            if i.press(A) {
                self.homing = true;
            } else if axes != [0.; 2] {
                self.homing = false;
                for (v, d) in self.w.iter_mut().zip(axes) {
                    *v = (*v + axis(d) * 7. / 60.).clamp(-8., 8.);
                }
            }
        }
        for _ in 0..4 {
            self.advance(i.held);
        }
    }
    fn idle(&self) -> bool {
        !self.homing
            && self.w == [0.; 3]
            && self.at == [0.; 2]
            && self.speed == [0.; 2]
            && self.jolt == 0.
            && self.rate == [0.; 3]
            && self.nod == [0.; 3]
    }
    fn encode(&self) -> [u8; 8] {
        let [a, b, c, d] = self.angles[0].to_le_bytes();
        let [e, f, g, h] = self.angles[1].to_le_bytes();
        [a, b, c, d, e, f, g, h]
    }
    fn decode(&mut self, [a, b, c, d, e, f, g, h]: [u8; 8]) {
        self.place(f32::from_le_bytes([a, b, c, d]), f32::from_le_bytes([e, f, g, h]));
    }
}
