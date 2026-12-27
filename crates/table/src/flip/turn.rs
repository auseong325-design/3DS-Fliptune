// SPDX-License-Identifier: GPL-3.0-only
//! The pad as a thing: the thumb that bends its leaves, the leaves that fly, and how both screens see them. A leaf is a strip that
//! bends across; its two edges are a little apart in time, because the thumb lifts the corner. All of it is worked out in points of
//! the leaf: 0 at the back of the pad, 256 at the outer edge.
use super::pad::{HIGH, MOST, WIDE};
use crate::{art::flip as art, kit::Stock};
use alloc::vec::Vec;
use ft_draw::{
    list::{corner, Vtx},
    mat::sin_cos,
    Blend, List, Rgba, Tex,
};

/// Pieces of a leaf across
const N: usize = 9;
const W: f32 = WIDE as f32;
const H: f32 = HIGH as f32;
/// How thick a leaf is
const THICK: f32 = 0.085;
/// The cloth back beside the leaves
const BACK: f32 = 15.0;
/// Leaves that are in the air together at most
const MANY: usize = 7;
/// Leaves in a second at most: more than that is a blur for the eye as well as for the picture chip
const FAST: f32 = 42.0;

/// Where the eye is
#[derive(Clone, Copy)]
pub struct View {
    /// The place of the middle of the seen part, and which place of the pad that is
    at: (f32, f32),
    of: (f32, f32),
    turn: (f32, f32),
    lean: (f32, f32),
    far: f32,
    /// How much of the height becomes depth, and the depth of the desk
    deep: (f32, f32),
    size: f32,
    /// -1: for the left hand the back of the pad is at the right
    side: f32,
}
impl View {
    /// From above, a point to a point: the lower screen. `x`: where the inner edge of the leaves lies
    pub fn below(x: f32, y: f32, left: bool) -> View {
        let side = if left { -1.0 } else { 1.0 };
        View {
            at: (x, y),
            of: (0.0, 0.0),
            turn: (0.0, 1.0),
            lean: (1.0, 0.0),
            far: 1500.0,
            deep: (0.0, 0.0),
            size: 1.0,
            side,
        }
    }
    /// The upper screen: somebody sits before it
    pub fn above(left: bool, deep: f32) -> View {
        let side = if left { -1.0 } else { 1.0 };
        View {
            at: (200.0 + 22.0 * side, 146.0),
            of: (86.0, 98.0),
            turn: sin_cos(-0.085 * side),
            lean: sin_cos(1.06),
            far: 880.0,
            deep: (0.035, deep),
            size: 0.88,
            side,
        }
    }
    /// A place on the pad: x across, y towards the hand, z up
    fn see(&self, x: f32, y: f32, z: f32) -> [f32; 3] {
        let (x, y) = ((x - self.of.0) * self.side, y - self.of.1);
        let (x, y) = (x * self.turn.1 - y * self.turn.0, x * self.turn.0 + y * self.turn.1);
        let near = y * self.lean.1 + z * self.lean.0;
        let k = self.size * self.far / (self.far - near);
        [self.at.0 + x * k, self.at.1 + (y * self.lean.0 - z * self.lean.1) * k, self.deep.1 - z * self.deep.0]
    }
}

/// One leaf on its way over the back of the pad
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub leaf: usize,
    /// 0 it lies at the right, 1 at the left
    t: f32,
    /// Parts of its way in a second; less than 0: it goes back to the right
    speed: f32,
    /// How far the thumb had bent it when it slipped off
    bent: f32,
}
/// The whole movement
#[derive(Default)]
pub struct Leaves {
    pub air: Vec<Air>,
    /// The leaf that lies on top at the right, and how many lie at the left
    pub right: usize,
    pub left: usize,
    /// Where the pen has got to, in leaves, and what it still owes when it was too quick
    pub owed: f32,
    /// The part of a leaf that the thumb has bent already
    slip: f32,
    /// How far the thumb presses, and where it is: from the upper to the lower corner, 0 to 1
    pub bend: f32,
    pub thumb: f32,
    /// Seconds until the next leaf may go
    gap: f32,
}
/// What has happened in a step
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Went {
    /// Leaves that have left: forward, back
    pub on: u8,
    pub back: u8,
    pub draw: bool,
}
impl Leaves {
    pub fn put(&mut self, at: usize) {
        *self = Leaves { right: at, left: at, thumb: self.thumb, ..Leaves::default() };
    }
    /// The leaf that will be on top when nothing more comes
    pub fn at(&self) -> usize {
        match self.air.iter().filter(|a| a.speed < 0.0).map(|a| a.leaf).min() {
            Some(i) => i,
            None => self.right,
        }
    }
    pub fn is_calm(&self) -> bool {
        self.air.is_empty() && self.owed == 0.0
    }
    /// The pen has gone over the edge by so many leaves.
    pub fn push(&mut self, by: f32) {
        if self.owed * by < 0.0 {
            self.owed = 0.0;
        }
        self.owed += by;
    }
    /// One leaf leaves, now. `quick`: its flight in seconds
    pub fn send(&mut self, on: bool, quick: f32, bent: f32) {
        let speed = 1.0 / quick;
        if on {
            // one that was coming back turns round
            if let Some(a) = self.air.iter_mut().filter(|a| a.speed < 0.0).min_by_key(|a| a.leaf) {
                (a.speed, a.bent) = (speed, 0.0);
                self.right = self.right.max(a.leaf + 1);
                return;
            }
            let leaf = self.right;
            self.make_room();
            self.air.push(Air { leaf, t: 0.0, speed, bent });
            self.right = leaf + 1;
        } else {
            if let Some(a) = self.air.iter_mut().filter(|a| a.speed > 0.0).max_by_key(|a| a.leaf) {
                (a.speed, a.bent) = (-speed, 0.0);
                return;
            }
            let at = self.at();
            if at == 0 {
                return;
            }
            self.make_room();
            self.air.push(Air { leaf: at - 1, t: 1.0, speed: -speed, bent: 0.0 });
            self.left = at - 1;
        }
    }
    fn make_room(&mut self) {
        while self.air.len() >= MANY {
            let a = self.air.remove(0);
            self.lands(a);
        }
    }
    fn lands(&mut self, a: Air) {
        if a.speed > 0.0 {
            self.left = a.leaf + 1;
        } else {
            self.right = a.leaf;
        }
    }
    /// The film begins again: all leaves come back at once, a few stand for all of them.
    pub fn rewind(&mut self) {
        let n = self.at();
        self.put(0);
        let some = n.min(5);
        (self.right, self.left) = (n, 0);
        for i in 0..some {
            let leaf = i * n / some;
            self.air.push(Air { leaf, t: 1.0 - i as f32 * 0.07, speed: -5.5, bent: 0.0 });
        }
        self.air.reverse();
    }
    /// `last`: no leaf behind this one comes on top. `held`: the thumb is on the edge.
    pub fn step(&mut self, dt: f32, last: usize, held: bool) -> Went {
        let mut went = Went::default();
        for a in &mut self.air {
            a.t += a.speed * dt;
        }
        went.draw |= !self.air.is_empty();
        let mut i = 0;
        while i < self.air.len() {
            if (0.0..1.0).contains(&self.air[i].t) || (self.air[i].t < 0.0) == (self.air[i].speed > 0.0) {
                i += 1;
            } else {
                let a = self.air.remove(i);
                self.lands(a);
            }
        }
        self.gap = (self.gap - dt).max(-dt);
        // as many as the pen wants, as long as there are any
        while self.owed.abs() >= 1.0 && self.gap <= 0.0 {
            let on = self.owed > 0.0;
            let at = self.at();
            if if on { at >= last } else { at == 0 } {
                self.owed = 0.0;
                break;
            }
            let rush = (self.owed.abs() / 6.0).min(1.0);
            self.gap += 1.0 / (14.0 + (FAST - 14.0) * rush);
            self.send(on, 0.30 - 0.14 * rush, self.bend);
            self.owed -= if on { 1.0 } else { -1.0 };
            (went.on, went.back) = (went.on + on as u8, went.back + !on as u8);
        }
        if !held && self.owed.abs() < 1.0 {
            self.owed = 0.0;
        }
        // the thumb bends the next one the further, the nearer it is to slipping off
        let slip = if held { (self.owed - libm::truncf(self.owed)).max(0.0) } else { 0.0 };
        let to = if held { 0.34 + 0.4 * slip } else { 0.0 };
        let was = (self.bend, self.slip);
        self.slip = slip;
        self.bend += (to - self.bend) * (dt * if held { 26.0 } else { 15.0 }).min(1.0);
        if (self.bend - to).abs() < 0.004 {
            self.bend = to;
        }
        went.draw |= was != (self.bend, self.slip) || went.on + went.back > 0;
        went
    }
    /// The leaves that lie: the one on top, the one that was turned last, and the next one
    pub fn lying(&self) -> [Option<usize>; 3] {
        [Some(self.right), self.left.checked_sub(1), Some(self.right + 1)]
    }
    /// The leaves whose drawings are seen: the most important one first
    pub fn seen(&self) -> impl Iterator<Item = usize> + '_ {
        let ahead = self.owed <= -1.0 || self.air.iter().any(|a| a.speed < 0.0);
        let next = if ahead { self.at().checked_sub(1) } else { Some(self.right + 1) };
        [Some(self.right), self.left.checked_sub(1).filter(|_| self.right > 0)]
            .into_iter()
            .flatten()
            .chain(self.air.iter().rev().map(|a| a.leaf))
            .chain(next)
    }
}

/// A leaf bent across: places from its inner to its outer edge
type Bow = [(f32, f32); N + 1];
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// How high the leaves lie at a distance from the back: those at the left come down from it to the desk.
fn floor(x: f32, (right, left): (f32, f32)) -> f32 {
    if x >= 0.0 {
        right
    } else {
        left + (right - left).max(0.0) * (1.0 - smooth(-x / 80.0))
    }
}
/// Angles in radians: at the back, and at the outer edge
fn bow(root: f32, tip: f32, piles: (f32, f32)) -> Bow {
    let mut out = [(0.0, piles.0); N + 1];
    let long = W / N as f32;
    let (mut x, mut z) = (0.0f32, piles.0);
    for i in 0..N {
        let s = (i as f32 + 0.5) / N as f32;
        // it is held at its back, so it begins to bend a little away from it
        let a = root + (tip - root) * s * libm::sqrtf(s);
        let (sin, cos) = sin_cos(a);
        x += cos * long;
        z += sin * long;
        let least = floor(x, piles) + 0.4;
        z = z.max(least);
        out[i + 1] = (x, z);
    }
    out
}
fn flying(a: &Air, late: f32, piles: (f32, f32)) -> Bow {
    const HALF: f32 = core::f32::consts::PI;
    let on = a.speed > 0.0;
    let t = (if on { a.t } else { 1.0 - a.t } - late).clamp(0.0, 1.0);
    // the hand lifts the outer edge, the air holds it back, and it comes down last
    let root = smooth(t * 1.12);
    let sway = sin_cos(HALF * t).0;
    let tip = smooth(t) * HALF + (1.0 - t) * (1.0 - t) * (0.9 * sway + 1.7 * a.bent) - 1.25 * t * sway;
    let (root, tip) = (root * HALF, tip);
    if on {
        bow(root, tip, piles)
    } else {
        bow(HALF - root, HALF - tip, piles)
    }
}
/// The light comes from the upper left. `out`: the drawn side is seen.
/// `side`: as in `View`
fn lit(dx: f32, dz: f32, side: f32, out: bool) -> f32 {
    let long = libm::sqrtf(dx * dx + dz * dz).max(0.01);
    let (nx, nz) = (-dz / long, dx / long);
    let k = if out { 1.0 } else { -1.0 };
    let l = (nx * side * -0.42 + nz * 0.91) * k;
    if out {
        0.82 + 0.18 * l.max(-0.2)
    } else {
        0.70 + 0.24 * l.max(-0.2)
    }
}
fn grey(v: f32) -> Rgba {
    let v = (v.clamp(0.0, 1.0) * 255.0) as u8;
    Rgba([v, v, v, 255])
}

/// The drawing of a leaf, if it is on the chip
#[derive(Clone, Copy)]
pub struct Print {
    pub tex: Option<Tex>,
    /// Its paper is black.
    pub black: bool,
    /// How far its points lie from those of the leaf
    pub off: f32,
}
pub struct Drawn<'a> {
    pub view: View,
    pub leaves: &'a Leaves,
    pub print: &'a dyn Fn(usize) -> Print,
    /// Only the leaves that fly, over a sheet that somebody else has drawn
    pub only_air: bool,
}
/// Faint, as it is seen through the paper
const THROUGH: f32 = 0.15;

impl Drawn<'_> {
    fn piles(&self) -> (f32, f32) {
        if self.only_air {
            return (0.0, 0.0);
        }
        ((MOST - self.leaves.right.min(MOST)) as f32 * THICK + 1.0, self.leaves.left as f32 * THICK)
    }
    fn at(&self, x: f32, y: f32, z: f32, uv: (f32, f32), c: Rgba) -> Vtx {
        let [x, y, z] = self.view.see(x, y, z);
        corner((x, y), uv, c, z)
    }
    /// Where a place of a leaf is on its drawing: nobody writes from the right because the back of the pad is there.
    fn print_at(&self, x: f32, y: f32, off: f32) -> (f32, f32) {
        ((if self.view.side < 0.0 { W - x } else { x }) - off, y - off)
    }
    fn plate(&self, l: &mut List, tex: Tex, x: [f32; 2], y: [f32; 2], z: f32, uv: [f32; 4], c: Rgba) {
        // in perspective one large piece would tear the picture on it
        let cuts = if tex == Tex::NONE { 1 } else { 6 };
        let row = |j: f32| -> [Vtx; 7] {
            core::array::from_fn(|i| {
                let k = i.min(cuts) as f32 / cuts as f32;
                let u = uv[0] + (uv[2] - uv[0]) * k;
                self.at(x[0] + (x[1] - x[0]) * k, y[0] + (y[1] - y[0]) * j, z, (u, uv[1] + (uv[3] - uv[1]) * j), c)
            })
        };
        let rows = if cuts == 1 { 1 } else { 3 };
        let mut above = row(0.0);
        for j in 1..=rows {
            let under = row(j as f32 / rows as f32);
            l.band(tex, Blend::Alpha, &above[..=cuts], &under[..=cuts]);
            above = under;
        }
    }
    /// Everything that lies on the desk
    pub fn draw(&self, l: &mut List) {
        let piles = self.piles();
        let v = self.leaves;
        if !self.only_air {
            self.lying(l, piles);
        }
        self.shade(l, piles);
        // what the thumb has bent, the lowest one first
        if v.bend > 0.0 {
            for i in (0..3usize).rev() {
                let much = v.bend * [1.0, 0.62, 0.3][i];
                let leaf = v.right + i;
                if leaf < MOST {
                    self.bent(l, leaf, much, piles);
                }
            }
        }
        let mut order: Vec<&Air> = v.air.iter().filter(|a| (0.0..=1.0).contains(&a.t)).collect();
        // those that stand up are above the others on both sides
        order.sort_by(|a, b| (b.t - 0.5).abs().total_cmp(&(a.t - 0.5).abs()));
        for a in order {
            let up = [flying(a, 0.055, piles), flying(a, 0.0, piles)];
            self.leaf(l, a.leaf, &up);
        }
    }
    fn bent(&self, l: &mut List, leaf: usize, much: f32, piles: (f32, f32)) {
        // most of it where the thumb is
        let k = |at: f32| 1.0 - 0.5 * (self.leaves.thumb - at).abs();
        let up = [bow(0.0, much * 2.1 * k(0.0), piles), bow(0.0, much * 2.1 * k(1.0), piles)];
        self.leaf(l, leaf, &up);
    }
    fn lying(&self, l: &mut List, piles: (f32, f32)) {
        let v = self.leaves;
        let (hr, hl) = piles;
        let dark = |a: f32| Rgba([4, 24, 20, 255]).fade(a);
        // the shadow on the mat, soft in three steps
        for (i, a) in [0.13, 0.13, 0.16].into_iter().enumerate() {
            let e = 10.0 - 4.0 * i as f32;
            let from = if v.left > 0 { -W - e * 0.4 } else { -BACK - e * 0.4 };
            self.plate(l, Tex::NONE, [from, W + 6.0 + e], [2.0 - e * 0.4, H + 5.0 + e], 0.0, [0.0; 4], dark(a));
        }
        // the cardboard under it, and its thickness
        let (x, y) = ([-BACK, W + 2.0], [-2.0, H + 2.0]);
        let front = |l: &mut List, x: [f32; 2], y: f32, z: [f32; 2], tex: Tex, uv: [f32; 4], c: Rgba| {
            let p = |i: usize, j: usize| self.at(x[i], y, z[j], (uv[2 * i], uv[1 + 2 * j]), c);
            l.band(tex, Blend::Alpha, &[p(0, 1), p(1, 1)], &[p(0, 0), p(1, 0)]);
        };
        self.plate(l, Stock::Kraft.tex(), x, y, 1.0, [0.0, 0.0, W, H], grey(0.9));
        front(l, x, H + 2.0, [0.0, 1.6], Tex::NONE, [0.0; 4], Rgba::hex(0x8A6B45));
        // the leaves from the side: as many lines as there is room for
        let lines = |l: &mut List, x: [f32; 2], z: [f32; 2], c: Rgba| {
            let (n, long) = ((z[1] - z[0]) * 0.8, (x[1] - x[0]) / 4.0);
            let p = |i: usize, j: usize| self.at(x[i], H, z[j], ([0.0, n][j], [0.0, long][i]), c);
            l.band(art::EDGES, Blend::Alpha, &[p(0, 1), p(1, 1)], &[p(0, 0), p(1, 0)]);
        };
        lines(l, [0.0, W], [1.6, hr], grey(0.93));
        // the cloth goes round the back, and over the inner edge
        front(l, [-BACK, 0.0], H + 0.5, [1.0, hr + 1.0], art::CLOTH, [0.0, 0.0, BACK, hr], grey(0.72));
        self.plate(l, art::CLOTH, [-BACK, 0.0], [-0.5, H + 0.5], hr + 1.0, [0.0, 0.0, BACK, H], grey(1.0));
        self.plate(l, Tex::NONE, [-2.0, 0.0], [-0.5, H + 0.5], hr + 1.0, [0.0; 4], Rgba([16, 20, 28, 90]));
        // the leaf on top
        let Print { tex, black, off } = (self.print)(v.right);
        if v.right < MOST {
            self.paper(l, [0.0, W], hr, black, 1.0);
            if let Some(t) = tex {
                let [a, b] = [self.print_at(0.0, 0.0, off), self.print_at(W, H, off)];
                self.plate(l, t, [0.0, W], [0.0, H], hr, [a.0, a.1, b.0, b.1], Rgba::WHITE);
            }
            // the leaves behind it rise a little towards the back
            let c = Rgba([60, 48, 30, 60]);
            let p = |x: f32, y: f32, c: Rgba| self.at(x, y, hr, (0.0, 0.0), c);
            l.band(
                Tex::NONE,
                Blend::Alpha,
                &[p(0.0, 0.0, c), p(12.0, 0.0, c.fade(0.0))],
                &[p(0.0, H, c), p(12.0, H, c.fade(0.0))],
            );
        }
        // what was turned lies over the back
        if v.left > 0 {
            let flat = bow(core::f32::consts::PI, core::f32::consts::PI, piles);
            if hl > 1.0 {
                for w in flat.windows(2) {
                    let p = |q: (f32, f32), top: bool| {
                        let z = if top { q.1 } else { (q.1 - hl).max(0.0) };
                        self.at(q.0, H, z, (if top { hl * 0.8 } else { 0.0 }, q.0 / 4.0), grey(0.86))
                    };
                    l.band(
                        art::EDGES,
                        Blend::Alpha,
                        &[p(w[1], true), p(w[0], true)],
                        &[p(w[1], false), p(w[0], false)],
                    );
                }
            }
            self.leaf(l, v.left - 1, &[flat, flat]);
        }
    }
    fn paper(&self, l: &mut List, x: [f32; 2], z: f32, black: bool, light: f32) {
        let tex = if black { Stock::Black } else { Stock::White }.tex();
        self.plate(l, tex, x, [0.0, H], z, [0.0, 0.0, W, H], grey(light));
        // its cut edges
        let c = Rgba([90, 74, 48, 90]);
        self.plate(l, Tex::NONE, [x[1] - 0.9, x[1]], [0.0, H], z, [0.0; 4], c);
        self.plate(l, Tex::NONE, x, [H - 0.9, H], z, [0.0; 4], c);
        self.plate(l, Tex::NONE, x, [0.0, 0.9], z, [0.0; 4], Rgba([255, 255, 255, 120]));
    }
    /// The shade that the leaves in the air throw on those that lie
    fn shade(&self, l: &mut List, piles: (f32, f32)) {
        for a in &self.leaves.air {
            let b = flying(a, 0.0, piles);
            let tip = b[N];
            for side in [1.0f32, -1.0] {
                let far = b.iter().map(|p| p.0 * side).fold(0.0f32, f32::max).min(W);
                if far < 6.0 || side < 0.0 && self.leaves.left == 0 && !self.only_air {
                    continue;
                }
                let much = 0.30 * (1.0 - (tip.1 / W).clamp(0.0, 0.75));
                let to = far + 14.0;
                let (c, n) = (Rgba([24, 20, 14, 255]), Rgba([24, 20, 14, 0]));
                let p = |x: f32, y: f32, c: Rgba| {
                    let x = x.min(W) * side;
                    self.at(x, y, floor(x, piles) + 0.2, (0.0, 0.0), c)
                };
                let row = |y: f32| [p(0.0, y, c.fade(much)), p(far * 0.8, y, c.fade(much * 0.7)), p(to, y, n)];
                l.band(Tex::NONE, Blend::Alpha, &row(0.0), &row(H));
            }
        }
    }
    /// A leaf in any bow, both of its sides. `up`: its upper and its lower edge
    fn leaf(&self, l: &mut List, leaf: usize, up: &[Bow; 2]) {
        let Print { tex, black, off } = (self.print)(leaf);
        let at: [[[f32; 3]; N + 1]; 2] =
            core::array::from_fn(|j| core::array::from_fn(|i| self.view.see(up[j][i].0, H * j as f32, up[j][i].1)));
        // which side of each piece is seen, and how the light falls on it
        let mut side = [(true, 0.0f32); N];
        for (i, s) in side.iter_mut().enumerate() {
            let (a, b, c) = (at[0][i], at[0][i + 1], at[1][i]);
            let out = ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * self.view.side > 0.0;
            let d = |j: usize| (up[j][i + 1].0 - up[j][i].0, up[j][i + 1].1 - up[j][i].1);
            let ((ax, az), (bx, bz)) = (d(0), d(1));
            *s = (out, lit(ax + bx, az + bz, self.view.side, out));
        }
        let uv = |i: usize, j: usize| (W / N as f32 * i as f32, H * j as f32);
        let place = |i: usize, j: usize, c: Rgba| corner((at[j][i][0], at[j][i][1]), uv(i, j), c, at[j][i][2]);
        // the light goes over evenly from piece to piece on the same side
        let light = |i: usize, k: usize| {
            let (out, own) = side[i];
            let other = if k == 0 { i.checked_sub(1) } else { Some(i + 1).filter(|&n| n < N) };
            other.map_or(own, |o| if side[o].0 == out { (own + side[o].1) / 2.0 } else { own })
        };
        let paper = if black { Stock::Black } else { Stock::White }.tex();
        for i in 0..N {
            let (a, b) = (grey(light(i, 0)), grey(light(i, 1)));
            l.band(paper, Blend::Alpha, &[place(i, 0, a), place(i + 1, 0, b)], &[place(i, 1, a), place(i + 1, 1, b)]);
        }
        if let Some(t) = tex {
            let place = |i: usize, j: usize, c: Rgba| place(i, j, c).on(self.print_at(uv(i, j).0, uv(i, j).1, off));
            for (i, (out, _)) in side.iter().enumerate() {
                let c = Rgba::WHITE.fade(if *out { 1.0 } else { THROUGH });
                l.band(t, Blend::Alpha, &[place(i, 0, c), place(i + 1, 0, c)], &[place(i, 1, c), place(i + 1, 1, c)]);
            }
        }
        self.rim(l, &at);
    }
    /// The cut edge of a leaf: a line that takes away the steps of its outline
    fn rim(&self, l: &mut List, at: &[[[f32; 3]; N + 1]; 2]) {
        let c = Rgba([96, 82, 58, 130]);
        let thin = |l: &mut List, a: [f32; 3], b: [f32; 3]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let k = 0.7 / libm::sqrtf(dx * dx + dy * dy).max(0.5);
            let (nx, ny) = (-dy * k, dx * k);
            let p = |q: [f32; 3], s: f32, c: Rgba| corner((q[0] + nx * s, q[1] + ny * s), (0.0, 0.0), c, q[2]);
            let row = |s: f32, c: Rgba| [p(a, s, c), p(b, s, c)];
            l.band(Tex::NONE, Blend::Alpha, &row(-1.0, c.fade(0.0)), &row(0.0, c));
            l.band(Tex::NONE, Blend::Alpha, &row(0.0, c), &row(1.0, c.fade(0.0)));
        };
        for j in 0..2 {
            at[j].windows(2).for_each(|w| thin(l, w[0], w[1]));
        }
        thin(l, at[0][N], at[1][N]);
    }
    /// The outer edges of the leaves below, as the lower screen sees them from above: the stack leans out under the first leaf, and
    /// the thumb parts it. `room`: points beside the leaf; `gone`: how much of a leaf has slipped
    pub fn fan(&self, l: &mut List, room: f32, thumb: Option<f32>) {
        let v = self.leaves;
        let wide = ((MOST - v.right.min(MOST)) as f32 * 1.6).min(room);
        if wide < 1.0 {
            return;
        }
        const M: usize = 12;
        // the lines run towards the drawing while leaves go, a leaf at a time
        let run = (v.slip - (v.right % 16) as f32) * 4.0;
        let push = |y: f32| {
            let Some(t) = thumb else { return 0.0 };
            let d = (y - t) / 34.0;
            v.bend * 9.0 / (1.0 + d * d)
        };
        for part in 0..3 {
            let k = |i: usize| i as f32 / 3.0;
            let side = |k: f32| -> [Vtx; M + 1] {
                core::array::from_fn(|j| {
                    let y = H * j as f32 / M as f32;
                    // the thumb pushes the lower leaves in, and those above it bulge out over them
                    let x = wide * k + push(y) * libm::sinf(k * 5.2) * 0.8;
                    let light = 1.0 - 0.22 * k - push(y) * 0.012 * k;
                    let y = y + 2.5 * k;
                    self.at(W + x, y, 0.0, (wide * k + 64.0 - run, y / 2.0), grey(light))
                })
            };
            l.band(art::EDGES, Blend::Alpha, &side(k(part)), &side(k(part + 1)));
        }
        // the first leaf lies above them
        let p = |x: f32, y: f32, a: f32| self.at(W + x, y, 0.0, (0.0, 0.0), Rgba([40, 30, 16, 255]).fade(a));
        l.band(Tex::NONE, Blend::Alpha, &[p(0.0, 0.0, 0.34), p(5.0, 0.0, 0.0)], &[p(0.0, H, 0.34), p(5.0, H, 0.0)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(v: &mut Leaves, last: usize, held: bool, n: usize) -> (u32, u32) {
        (0..n).fold((0, 0), |s, _| {
            let w = v.step(0.016, last, held);
            (s.0 + w.on as u32, s.1 + w.back as u32)
        })
    }
    /// So many leaves as the pen has asked for, no more and no fewer, and they lie still at the end.
    #[test]
    fn every_leaf_arrives() {
        let mut v = Leaves::default();
        v.push(12.4);
        assert_eq!(run(&mut v, 300, false, 90), (12, 0));
        assert_eq!((v.right, v.left, v.at(), v.is_calm()), (12, 12, 12, true));
        v.push(-5.0);
        run(&mut v, 300, false, 4);
        v.push(3.0);
        run(&mut v, 300, false, 90);
        assert!(v.is_calm() && v.right == v.left && v.at() == v.right);
        v.push(-90.0);
        run(&mut v, 300, false, 200);
        assert_eq!((v.right, v.left), (0, 0));
        // no further than the last one
        v.push(50.0);
        run(&mut v, 7, false, 200);
        assert_eq!((v.right, v.left, v.is_calm()), (7, 7, true));
        v.rewind();
        run(&mut v, 7, false, 60);
        assert_eq!((v.right, v.left, v.is_calm(), v.step(0.016, 7, false).draw), (0, 0, true, false));
    }
    #[test]
    fn a_thumb_that_rests_does_not_turn() {
        let mut v = Leaves::default();
        v.push(0.6);
        assert_eq!(run(&mut v, 300, true, 200), (0, 0));
        assert!(v.bend > 0.4 && !v.step(0.016, 300, true).draw);
        run(&mut v, 300, false, 60);
        assert!(v.bend == 0.0 && !v.step(0.016, 300, false).draw);
    }
    /// A leaf keeps its length, never goes through the others, and begins and ends where they lie.
    #[test]
    fn a_leaf_is_paper() {
        let piles = (20.0, 3.0);
        for on in [1.0, -1.0] {
            for i in 0..=40 {
                let a =
                    Air { leaf: 0, t: i as f32 / 40.0, speed: on, bent: if i == 0 || on < 0.0 { 0.0 } else { 0.5 } };
                let b = flying(&a, 0.0, piles);
                for w in b.windows(2) {
                    let long = libm::hypotf(w[1].0 - w[0].0, w[1].1 - w[0].1);
                    assert!(long < W / N as f32 * 1.6 && w[1].1 >= floor(w[1].0, piles), "{i} {w:?}");
                }
                if i % 40 == 0 {
                    let to = if i == 0 { W } else { -W };
                    assert!((b[N].0 - to).abs() < 3.0 && b[N].1 < 21.0, "{on} {i} {:?}", b[N]);
                }
            }
        }
    }
}
