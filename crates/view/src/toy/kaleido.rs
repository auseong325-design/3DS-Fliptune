// SPDX-License-Identifier: MIT
//! The kaleidoscope. Rules and movement: `crates/toys/src/kaleidoscope.rs`. Shapes and colours: art/kaleido.
//! The lower screen shows the ring that is turned, with the cover behind its glass and the three mirrors in the middle of it; the
//! upper one the other end, into which one looks. What is seen there is worked out as mirrors do it: the triangle between them,
//! turned over at each of its sides, again and again, on the level where the cover lies, 13 cm behind the opening.
use super::{
    room::{self, Hold, Spring, METAL, PAINT, PANE},
    stage::{Easel, Stage, Thing, Voice},
    turn::{down_in, Solid},
    Toy,
};
use crate::{
    art::{kaleido as art, kaleido_snd as snd},
    model::Cover,
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use ft_draw::{list::Vtx, mat::sin_cos, Blend, Look, Mat, Rgba, Tex};
use ft_toys::{
    body::Motion,
    kaleidoscope::{Kaleidoscope, Prism, GLASS, PAIR, PIECES, PRISM, RING},
    Event, Sound,
};

/// Measures in cm, as in art/kaleido/make.py: how long it is, how far below the ring the cover and the loose pieces lie
const LONG: f32 = 13.0;
const BED: f32 = -0.55;
const LOOSE: f32 = -0.42;
/// The opening for the eye: how far behind its rim the picture begins, and its radius there. A part of it is hidden by the cup:
/// each eye sees another piece of what lies so far behind.
const BEHIND: f32 = -0.42;
const OPEN: f32 = 2.24;
/// What is seen of the level of the cover is at most so much larger than the opening.
const MOST: f32 = 2.05;
/// Corners of the circle that cuts the picture
const SIDES: usize = 24;
/// Triangles of the net on each side of the one in the middle
const NET: i32 = 5;
/// No more images of the prism than that are seen through the hole.
const IMAGES: usize = 48;
/// Card in the light that comes back from the mat
const CARD: Look =
    Look { around: [0.70, 0.70, 0.66], key_rgb: [0.62, 0.58, 0.50], shine: 0.30, power: 26.0, mirror: 0.40, ..PAINT };
const BRASS: Look = Look { shine: 0.70, power: 20.0, mirror: 0.75, facing: 0.40, ..METAL };
const CLEAR: Look = Look { shine: 0.6, power: 90.0, mirror: 0.5, facing: 0.06, ..PANE };
/// Steps of 1/60 s, a second and a half
const PATIENCE: u8 = 90;
/// Radians that it leans for each cm of its springs
const LEANS: f32 = 0.35;
const DARK: Rgba = Rgba([10, 9, 12, 255]);
/// The back of the mirrors
const BACK: Rgba = Rgba([14, 16, 22, 190]);

/// A corner of something flat: where it is on its level, and the place of the picture there
#[derive(Clone, Copy, Default)]
struct Corner {
    at: [f32; 2],
    uv: [f32; 2],
}
/// A flat shape with all corners outwards, at most as many as a square or a triangle can get from being cut
#[derive(Clone, Copy, Default)]
struct Shape {
    p: [Corner; 12],
    n: usize,
}
impl Shape {
    fn new(p: &[Corner]) -> Shape {
        let mut s = Shape::default();
        p.iter().for_each(|c| s.push(*c));
        s
    }
    fn push(&mut self, c: Corner) {
        if let Some(p) = self.p.get_mut(self.n) {
            *p = c;
            self.n += 1;
        }
    }
    fn corners(&self) -> &[Corner] {
        &self.p[..self.n]
    }
    /// Only what lies where `far` is not above 0 stays.
    fn cut(&self, far: impl Fn(&Corner) -> f32) -> Shape {
        let mut s = Shape::default();
        self.cut_to(&mut s, far);
        s
    }
    fn cut_to(&self, s: &mut Shape, far: impl Fn(&Corner) -> f32) {
        s.n = 0;
        let Some(mut a) = self.corners().last().copied() else { return };
        let mut u = far(&a);
        for &b in self.corners() {
            let v = far(&b);
            if u <= 0.0 {
                s.push(a);
            }
            if (u <= 0.0) != (v <= 0.0) {
                let t = u / (u - v);
                let mix = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                s.push(Corner { at: mix(a.at, b.at), uv: mix(a.uv, b.uv) });
            }
            (a, u) = (b, v);
        }
    }
}
/// The hole one looks through, on the level of what is seen: its middle and its radius
#[derive(Clone, Copy)]
struct Hole {
    at: [f32; 2],
    r: f32,
    rays: [(f32, f32); SIDES],
}
/// So many sides of the hole, to the left and to the right of the one that a triangle of the net lies at, can cut it: it is
/// 32 degrees wide there at most, and what stands out by its own size stands out over 42 more.
const NEAR: usize = 5;
/// The cup around the opening is drawn after the picture and hides what reaches out of the hole by less than that
const CUP: f32 = 1.08;
/// The hole is never smaller than that where the net is seen, or all sides are asked.
const WIDE: f32 = 2.4;
/// Here everything lies around the middle of the hole.
impl Hole {
    /// The side that lies in the same direction as a point, found from another one that is not far from it
    fn side(&self, [x, y]: [f32; 2], from: usize) -> usize {
        let along = |k: usize| x * self.rays[k % SIDES].1 + y * self.rays[k % SIDES].0;
        let (mut k, mut best) = (from, along(from));
        for way in [1, SIDES - 1] {
            while along(k + way) > best {
                k = (k + way) % SIDES;
                best = along(k);
            }
        }
        k
    }
    /// What is seen of `s` through the hole. It lies near `side`, and none but `NEAR` sides beside its own can cut it.
    fn cut(&self, mut s: Shape, side: usize) -> Shape {
        let inner = self.r * 0.99;
        if s.corners().iter().all(|c| square(c.at) < inner * inner) {
            return s;
        }
        let far = |c: &Corner, k: usize| c.at[0] * self.rays[k].1 + c.at[1] * self.rays[k].0 - self.r;
        let (first, sides) = if self.r < WIDE * PRISM {
            (0, SIDES)
        } else {
            let most = self.side(s.corners().iter().fold([0.0; 2], |a, c| [a[0] + c.at[0], a[1] + c.at[1]]), side);
            // many of the pieces at the rim are behind it altogether
            if s.corners().iter().all(|c| far(c, most) >= 0.0) {
                return Shape { n: 0, ..s };
            }
            (most + SIDES - NEAR, 2 * NEAR + 1)
        };
        let mut other = s;
        for k in first..first + sides {
            let k = k % SIDES;
            if s.corners().iter().any(|c| far(c, k) > 0.0) {
                s.cut_to(&mut other, |c| far(c, k));
                core::mem::swap(&mut s, &mut other);
            }
        }
        s
    }
}
fn square([x, y]: [f32; 2]) -> f32 {
    x * x + y * y
}
/// Something flat on the level `z` of `on`, which is before the eye
struct Level<'a, 'b> {
    e: &'a mut Easel<'b>,
    on: Mat,
    z: f32,
}
impl Level<'_, '_> {
    fn draw(&mut self, tex: Tex, s: &Shape, tint: Rgba) {
        if s.n < 3 {
            return;
        }
        let mut v = [Vtx::default(); 12];
        for (v, c) in v.iter_mut().zip(s.corners()) {
            let (x, y, deep) = self.e.eye.spot(&self.on, [c.at[0], c.at[1], self.z]);
            *v = ft_draw::list::corner((x, y), (c.uv[0], c.uv[1]), tint, deep);
        }
        self.e.l.fan(tex, Blend::Alpha, &v[..s.n]);
    }
    /// A strip along a side of the prism, from one distance to another by that of the side itself, each with its colour
    fn along(
        &mut self,
        tex: Tex,
        side: [[f32; 2]; 2],
        inner: (f32, Rgba),
        outer: (f32, Rgba),
        uv: impl Fn([f32; 2]) -> [f32; 2],
    ) {
        let at = [(0, inner), (1, inner), (0, outer), (1, outer)].map(|(k, (by, c))| (side[k].map(|v| v * by), c));
        let to = at.map(|([x, y], _)| self.e.eye.spot(&self.on, [x, y, self.z]));
        self.e.l.quad(
            tex,
            Blend::Alpha,
            to.map(|p| (p.0, p.1)),
            at.map(|(p, _)| (uv(p)[0], uv(p)[1])),
            at.map(|p| p.1),
            to.map(|p| p.2),
        );
    }
    /// A ring of light or shade between two circles, `inner` and `outer`: radius, middle, colour
    fn ring(&mut self, inner: (f32, [f32; 2], Rgba), outer: (f32, [f32; 2], Rgba)) {
        let row = |(r, m, c): (f32, [f32; 2], Rgba)| {
            core::array::from_fn::<_, { SIDES + 1 }, _>(|k| {
                let (s, o) = sin_cos((k % SIDES) as f32 * TAU / SIDES as f32);
                let (x, y, deep) = self.e.eye.spot(&self.on, [m[0] + r * o, m[1] + r * s, self.z]);
                ft_draw::list::corner((x, y), (0.0, 0.0), c, deep)
            })
        };
        let (a, b) = (row(inner), row(outer));
        self.e.l.band(Tex::NONE, Blend::Alpha, &a, &b);
    }
}
/// The corners of the prism, as `Prism::wedge` names them
fn prism() -> [[f32; 2]; 3] {
    const X: f32 = PRISM * 0.866_025_4;
    [[0.0, PRISM], [-X, -PRISM / 2.0], [X, -PRISM / 2.0]]
}
/// All images of the prism that are seen through the hole: which corner of the prism each corner is, where it is, and how far away
/// the image is from the middle, 1 at the edge. Three mirrors at 60 degrees fill the level without a gap, and a corner is always an
/// image of the same corner of the prism.
/// All of it around the middle of the hole, and with the side of the hole that it lies at, or none if the hole cuts nothing of it
fn images(hole: &Hole, mut each: impl FnMut([(usize, [f32; 2]); 3], f32, Option<usize>)) {
    const SIDE: f32 = PRISM * 1.732_050_8;
    const ROW: f32 = PRISM * 1.5;
    let cj = libm::roundf(hole.at[1] / ROW) as i32;
    let ci = libm::roundf(hole.at[0] / SIDE - cj as f32 * 0.5) as i32;
    let node = |i: i32, j: i32| {
        let (i, j) = (i + ci, j + cj);
        (
            (i + 2 * j).rem_euclid(3) as usize,
            [(i as f32 + j as f32 * 0.5) * SIDE - hole.at[0], j as f32 * ROW - hole.at[1]],
        )
    };
    let reach = hole.r + PRISM;
    let within = (hole.r * 0.99 - PRISM).max(0.0);
    for j in -NET..NET {
        // the whole row lies behind the rim
        let y = (j + cj) as f32 * ROW - hole.at[1];
        if y > reach || y + ROW < -reach {
            continue;
        }
        // Both triangles share an edge. The far edge of each pair starts the next one.
        let mut a = node(-NET, j);
        let mut b = node(-NET, j + 1);
        for i in -NET..NET {
            let c = node(i + 1, j);
            let d = node(i + 1, j + 1);
            let left = a.1[0];
            let pair = [[a, c, b], [c, d, b]];
            (a, b) = (c, d);
            if left > reach || d.1[0] < -reach {
                continue;
            }
            for t in pair {
                let middle = [0, 1].map(|k| (t[0].1[k] + t[1].1[k] + t[2].1[k]) / 3.0);
                let off = square(middle);
                if off < reach * reach {
                    let side = (off >= within * within).then(|| hole.side(middle, 0));
                    each(t, off / (hole.r * hole.r), side);
                }
            }
        }
    }
}
/// The side of a cell of `art::PIECES`: 2.4 of the radii of its piece
const CELL: f32 = 42.0;
/// The part of its cell that a piece fills, in its radii: left, below, right, above
const ROOM: [[f32; 4]; PIECES.len()] = [
    [-0.88, -1.03, 1.03, 1.06],
    [-1.04, -1.06, 1.04, 1.06],
    [-0.94, -1.08, 0.96, 0.60],
    [-1.08, -1.08, 1.08, 1.08],
    [-1.08, -0.50, 1.08, 0.50],
    [-1.02, -1.08, 1.05, 0.93],
    [-0.69, -0.98, 0.69, 1.06],
    [-1.03, -0.90, 1.04, 1.08],
    [-1.08, -0.48, 1.08, 0.20],
];
/// One of the loose pieces as it lies on the disc now
fn piece(p: &Prism, k: usize) -> Shape {
    let size = PIECES[k].0;
    let [px, py] = p.pieces[k].at;
    let (t, d) = sin_cos(p.pieces[k].angle);
    let [u, v] = [k % 3, k / 3].map(|n| (n as f32 + 0.5) * CELL);
    let corner = |x: f32, y: f32| Corner {
        at: [px + size * (x * d - y * t), py + size * (x * t + y * d)],
        uv: [u + CELL / 2.4 * x, v - CELL / 2.4 * y],
    };
    let [left, low, right, high] = ROOM[k];
    Shape::new(&[corner(left, low), corner(right, low), corner(right, high), corner(left, high)])
}

/// What is seen of a loose piece between the mirrors, by how much of the corners of the prism there is in its own: the same for
/// all images. Its middle, how far it reaches from there in cm, and its corners with their places in the texture
#[derive(Clone, Copy)]
struct Loose {
    shape: Shape,
    middle: [f32; 2],
    r: f32,
    ready: [Vtx; 12],
}
impl Loose {
    fn new(shape: Shape, prism: [[f32; 2]; 3]) -> Loose {
        let n = shape.n as f32;
        let middle = shape.corners().iter().fold([0.0; 2], |a, c| [a[0] + c.at[0] / n, a[1] + c.at[1] / n]);
        let on =
            |c: [f32; 2]| [0, 1].map(|k| (1.0 - c[0] - c[1]) * prism[0][k] + c[0] * prism[1][k] + c[1] * prism[2][k]);
        let m = on(middle);
        let far = |c: &Corner| {
            let [x, y] = on(c.at);
            square([x - m[0], y - m[1]])
        };
        let r = libm::sqrtf(shape.corners().iter().map(far).fold(0.0, f32::max));
        let mut ready = [Vtx::default(); 12];
        ready.iter_mut().zip(shape.corners()).for_each(|(v, c)| *v = v.on((c.uv[0], c.uv[1])));
        Loose { shape, middle, r, ready }
    }
}

/// What the disc shows
#[derive(Clone, Copy, PartialEq, Default)]
enum Print {
    /// The one it came with, for songs without a cover
    #[default]
    Own,
    Album(u32),
}
/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    print: Print,
    /// The light behind the disc, 0 to 1: it goes out while another cover is put in
    light: f32,
    /// The album that plays, and the steps that its cover has been waited for
    asked: Option<u32>,
    waits: u8,
    /// The whole thing leans on its foot when it is touched: to the right, and towards the hand
    lean: [Spring; 2],
}
/// On the mat it stands on one of its ends, on the upper screen on the other one. In the drawer it lies on its side, with what is
/// written on it above, and the hand turns it over that side on the way: the writing is never upside down.
fn held(lower: bool, there: f32) -> Mat {
    let over = FRAC_PI_2 * (1.0 - there);
    let over = if lower { -over } else { over - PI };
    Mat::moved(0.0, 0.0, -0.5 * LONG * there) * Mat::turn_y(over) * Mat::moved(0.0, 0.0, 0.5 * LONG)
}
impl Scene {
    fn picture(&self, m: &Moment) -> Option<Tex> {
        match self.print {
            Print::Own => Some(art::OWN),
            Print::Album(a) => match m.model.album(a)?.cover {
                Cover::Here(tex) => Some(tex),
                _ => None,
            },
        }
    }
    /// The disc under its glass. The mirrors keep the light together: between them the cover is bright.
    fn draw_disc(&self, p: &Prism, e: &mut Easel, at: &Mat) {
        let turn = sin_cos(p.ring);
        let tex = self.picture(e.m);
        let on = e.eye.before(at);
        let mut level = Level { e, on, z: BED };
        let corner = |at: [f32; 2]| Corner { at, uv: p.spot(at, turn).map(|v| v * 128.0) };
        let tex = tex.unwrap_or(Tex::NONE);
        let light = if tex == Tex::NONE { 0.0 } else { self.light };
        let shine = |v: f32| DARK.mix(Rgba::WHITE, v * light);
        let rim = |k: usize| {
            let (s, c) = sin_cos((k % SIDES) as f32 * TAU / SIDES as f32);
            corner([(GLASS + 0.04) * c, (GLASS + 0.04) * s])
        };
        // all around the prism, whose corners stand at 90, 210 and 330 degrees
        let window = prism();
        for third in 0..3 {
            let mut s = Shape::new(&[corner(window[(third + 1) % 3]), corner(window[third])]);
            (0..=SIDES / 3).for_each(|k| s.push(rim(SIDES / 4 + third * SIDES / 3 + k)));
            level.draw(tex, &s, shine(0.44));
        }
        // the disc spreads a little of the light over the edge of the mirrors
        for k in 0..3 {
            level.along(tex, [window[k], window[(k + 1) % 3]], (1.0, shine(0.72)), (1.15, shine(0.44)), |at| {
                corner(at).uv
            });
        }
        level.draw(tex, &Shape::new(&window.map(corner)), shine(1.0));
        // the mirrors stand behind the disc with their edges to the eye: dark at the back, and silver, as bright as it is in there
        let silver = Rgba([236, 240, 232, 30]).mix(Rgba([236, 240, 232, 170]), light);
        for k in 0..3 {
            let mut band =
                |inner, outer| level.along(Tex::NONE, [window[k], window[(k + 1) % 3]], inner, outer, |_| [0.0; 2]);
            band((1.02, BACK), (1.16, BACK.fade(0.0)));
            band((0.93, silver.fade(0.0)), (0.99, silver));
            band((0.99, silver), (1.045, silver.fade(0.0)));
        }
        // the pieces lie before the disc: some light comes from this side
        let lit = DARK.mix(Rgba::WHITE, 0.55 + 0.45 * light);
        for k in 0..PIECES.len() {
            let s = piece(p, k);
            // clear glass: its shade beside it, and in that the light that came through, in its own colour
            let mut below = s;
            below.p.iter_mut().for_each(|c| c.at = [c.at[0] + 0.08, c.at[1] - 0.065]);
            level.draw(art::PIECES, &below, DARK.mix(lit, 0.42).fade(0.55));
            // in a heap one lies on the other
            level.z = LOOSE + 0.01 * k as f32;
            level.draw(art::PIECES, &s, lit);
            level.z = BED;
        }
        // the brass throws its shade on what lies below it, more of it where the light comes from
        level.ring((GLASS - 0.42, [0.07, -0.05], Rgba([8, 8, 14, 0])), (GLASS + 0.05, [0.0; 2], Rgba([8, 8, 14, 170])));
    }
    /// What the eye sees between the mirrors
    fn draw_mirrored(&self, p: &Prism, e: &mut Easel, at: &Mat) {
        // where the eye is, as the thing sees it: below the opening, and the cover is above that
        let on = e.eye.before(at);
        let from = on.point([0.0; 3]);
        let eye = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| {
            let to = on.direction(axis);
            -(0..3).map(|i| to[i] * from[i]).sum::<f32>()
        });
        let opening = -LONG - BEHIND;
        let high = opening - eye[2];
        if high < 1.0 {
            return;
        }
        // without a picture it is dark in there, but there is no hole
        let (tex, light) = self.picture(e.m).map_or((Tex::NONE, 0.0), |t| (t, self.light));
        let z = (eye[2] + MOST * high).min(BED);
        let grown = (z - eye[2]) / high;
        let hole = Hole {
            at: [eye[0] * (1.0 - grown), eye[1] * (1.0 - grown)],
            r: OPEN * grown,
            rays: core::array::from_fn(|k| sin_cos((k as f32 + 0.5) * TAU / SIDES as f32)),
        };
        // the pieces between the mirrors: how much of each corner of the prism there is in theirs, once for all images
        let corners = prism();
        let share = |at: [f32; 2]| {
            let k = corners.map(|c| (1.0 + 2.0 * (at[0] * c[0] + at[1] * c[1]) / (PRISM * PRISM)) / 3.0);
            [k[1], k[2]]
        };
        let mut seen = [None::<Loose>; PIECES.len()];
        for (k, to) in seen.iter_mut().enumerate() {
            let mut s = piece(p, k);
            s.p[..s.n].iter_mut().for_each(|c| c.at = share(c.at));
            let s = s.cut(|c| -c.at[0]).cut(|c| -c.at[1]).cut(|c| c.at[0] + c.at[1] - 1.0);
            *to = (s.n > 2).then(|| Loose::new(s, corners));
        }
        let uv = p.wedge(0).map(|uv| uv.map(|v| v * 128.0));
        let mut level = Level { e, on: on * Mat::moved(hole.at[0], hole.at[1], 0.0), z };
        // a little light is lost at each mirror
        let lit = |far: f32| DARK.mix(Rgba::WHITE, (1.0 - 0.42 * far).max(0.4) * light);
        // all of the picture first, then all of the pieces: two orders for the picture chip
        // the net of images is laid once, and gone through twice
        let mut net = [None; IMAGES];
        let mut n = 0;
        images(&hole, |t, far, side| {
            if let Some(to) = net.get_mut(n) {
                *to = Some((t, far, side));
                n += 1;
            }
        });
        for &(t, far, side) in net[..n].iter().flatten() {
            let s = Shape::new(&t.map(|(kind, at)| Corner { at, uv: uv[kind] }));
            let s = side.map_or(s, |k| hole.cut(s, k));
            level.draw(tex, &s, lit(far));
        }
        for &(t, far, side) in net[..n].iter().flatten() {
            let (tint, mut by) = (lit(far), [[0.0; 2]; 3]);
            t.iter().for_each(|(kind, at)| by[*kind] = *at);
            let e = [1, 2].map(|k| [by[k][0] - by[0][0], by[k][1] - by[0][1]]);
            // the same three before the eye: from them a corner goes straight to the screen
            let v = by.map(|[x, y]| level.on.point([x, y, z]));
            let [b, d] = [v[1], v[2]].map(|w| [0, 1, 2].map(|k| w[k] - v[0][k]));
            for l in seen.iter_mut().flatten() {
                let on = |c: [f32; 2]| {
                    [by[0][0] + c[0] * e[0][0] + c[1] * e[1][0], by[0][1] + c[0] * e[0][1] + c[1] * e[1][1]]
                };
                // of those at the rim most are behind it altogether
                let off = square(on(l.middle));
                let (inner, outer) = ((hole.r * CUP - l.r).max(0.0), hole.r + l.r);
                if side.is_some() && off > outer * outer {
                    continue;
                }
                if side.is_some() && off >= inner * inner {
                    let mut s = l.shape;
                    s.p[..s.n].iter_mut().for_each(|c| c.at = on(c.at));
                    // it is small: one straight cut leaves nothing that the cup does not hide
                    let ([x, y], far) = (on(l.middle), libm::sqrtf(off));
                    level.draw(art::PIECES, &s.cut(|c| c.at[0] * x + c.at[1] * y - hole.r * far), tint);
                    continue;
                }
                // Only the texture coordinates survive from one reflection to the next.
                // The projected corners are overwritten here before the fan copies them.
                let out = &mut l.ready;
                for (o, c) in out.iter_mut().zip(l.shape.corners()) {
                    let at = level.e.eye.place([
                        v[0][0] + c.at[0] * b[0] + c.at[1] * d[0],
                        v[0][1] + c.at[0] * b[1] + c.at[1] * d[1],
                        v[0][2] + c.at[0] * b[2] + c.at[1] * d[2],
                    ]);
                    *o = Vtx { u: o.u, v: o.v, ..ft_draw::list::corner((at.0, at.1), (0.0, 0.0), tint, at.2) };
                }
                level.e.l.fan(art::PIECES, Blend::Alpha, &out[..l.shape.n]);
            }
        }
        // the edge of the opening is out of focus so near to the eye
        (level.on, level.z) = (on, opening);
        level.ring((EDGE.0, [0.0; 2], Rgba([8, 8, 12, 0])), (EDGE.1, [0.0; 2], Rgba([8, 8, 12, 210])));
    }
}
/// Radii of the soft edge of the opening
const EDGE: (f32, f32) = (1.60, 2.10);

impl Thing for Scene {
    type Rules = Kaleidoscope;
    const NUMBER: u8 = super::KALEIDO;
    const GROUP: u16 = crate::art::KALEIDO;
    const CM: f32 = 39.0;
    const SPOT: (f32, f32) = (160.0, 104.0);
    const FACE: f32 = 0.0;
    const MAT: f32 = -LONG - 0.09;
    const LONG: u64 = 70;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("고리를 돌리면 유리 조각이 굴러다닌다", "Turn the ring: the pieces of glass tumble"),
            w.tr("본체를 기울이면 그쪽으로 떨어진다", "Lean the console: they fall to that side"),
            w.tr("유리를 톡 하면 튀고, 끌면 그림이 움직인다", "Tap the glass: they jump. Drag it: the picture moves"),
        ]
        .into()
    }
    fn swung(&mut self, r: &mut Kaleidoscope, by: &Motion) {
        let tip = self.lower(r).tip;
        r.back_axis(super::turn::back_in(by, tip));
        r.turned(down_in(by, tip));
        r.shake((by.jolt - 3.0) * 0.06);
    }
    fn solid(&self, _r: &Kaleidoscope) -> Option<Solid> {
        Some(Solid { middle: [0.0, 0.0, -LONG / 2.0], half: [RING + 0.1, RING + 0.1, LONG / 2.0 + 0.09] })
    }
    fn upper(&self, _r: &Kaleidoscope) -> Hold {
        Hold { at: [2.1, 0.15, -16.5], turn: 0.30, tip: -0.13, side: 0.50, glass: 17.0, eyes: 0.64 }
    }
    fn has(&self, _r: &Kaleidoscope, (x, y): (f32, f32)) -> bool {
        x * x + y * y < (RING + 0.3) * (RING + 0.3)
    }
    fn covers(&self, _r: &Kaleidoscope, out: &mut Vec<u32>) {
        out.extend(self.asked);
    }
    fn feed(&mut self, _r: &mut Kaleidoscope, m: &Moment) {
        let album = m.model.now().album;
        if album != self.asked {
            (self.asked, self.waits) = (album, 0);
        }
        let want = match album.and_then(|a| Some((a, m.model.album(a)?.cover))) {
            Some((a, Cover::Here(_))) => Print::Album(a),
            // dark until it is there, but not for long
            Some((a, Cover::Coming(_))) if self.waits < PATIENCE => {
                self.waits += 1;
                Print::Album(a)
            }
            _ => Print::Own,
        };
        if self.print != want {
            self.light = (self.light - 0.09).max(0.0);
            if self.light == 0.0 {
                self.print = want;
            }
        } else {
            // a cover that is taken away comes up again from the dark
            self.light = if self.picture(m).is_some() { (self.light + 0.05).min(1.0) } else { 0.0 };
        }
    }
    fn step(&mut self, _r: &Kaleidoscope) -> bool {
        let before = self.lean;
        self.lean.iter_mut().for_each(|s| s.step(0.0, 900.0, 26.0));
        before != self.lean || self.light < 1.0
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary, felt): (&[u16], f32, f32, f32) = match e.sound {
            Sound::Glass if e.part as usize >= PAIR => (&snd::PAIR, 0.42, 0.10, 0.0),
            Sound::Glass => (&snd::PIECE, 0.5, 0.08, 0.0),
            Sound::Tooth => (&snd::NOTCH, 0.35, 0.05, 0.0),
            Sound::Tap => (&snd::TAP, 0.5, 0.05, 1.0),
            Sound::Knock => (&snd::RIM, 0.5, 0.05, 0.7),
            Sound::Bottom => (&snd::RIM, 0.5, 0.05, 0.3),
            _ => return None,
        };
        self.lean[0].v += felt * e.pan;
        self.lean[1].v += felt * 0.6;
        Some(Voice { takes, loud, vary })
    }
    fn draw(&mut self, r: &Kaleidoscope, e: &mut Easel) {
        let p = r.view();
        let shaded = Mat::moved(SHADED.0, SHADED.1, 0.0);
        let turned = e.ground.as_ref().and_then(|g| g.turned.map(|t| (t, g.there * g.there)));
        if let Some((t, there)) = turned {
            let Some((l, eye, ..)) = e.floor() else { return };
            // that of the tube as it stands goes, and that of the tube in the hand comes
            room::shadow(l, eye, &art::SHADE, SHADE, &shaded, Self::MAT + 0.002, 0.0, 0.62 * there * (1.0 - t.away));
            let ends = [[0.0; 3], [0.0, 0.0, -LONG]];
            t.rod(l, eye, &art::SHADE_ROD, ends, [RING, Self::MAT + 0.002, 0.5 * there * t.away]);
        } else {
            e.shadow(&art::SHADE, SHADE, &shaded, Self::MAT + 0.002, 0.0, 0.62);
        }
        // it stands on its foot, 13 cm below the ring, and turns a little when an empty place is touched
        let [right, down] = self.lean.map(|s| s.at);
        let foot = Mat::moved(0.0, 0.0, Self::MAT);
        let give = foot
            * Mat::turn_y(LEANS * right + 0.004 * e.stir)
            * Mat::turn_x(LEANS * down)
            * Mat::moved(0.0, 0.0, -Self::MAT)
            * Mat::turn_z(0.05 * e.stir);
        let there = if e.mat { 1.0 } else { e.ground.as_ref().map_or(0.0, |g| g.there) };
        let at = give * held(e.lower, there);
        // which end is turned to the eye
        let on = e.eye.before(&at);
        let axis = on.direction([0.0, 0.0, 1.0]);
        let to = |z: f32| on.point([0.0, 0.0, z]).iter().zip(axis).map(|(p, n)| p * n).sum::<f32>();
        let (ring, eye) = (to(0.0) < 0.0, to(-LONG) > 0.0);
        // what lies behind the pictures first, then the pictures, then what stands around them
        let turned = at * Mat::turn_z(p.ring);
        let ends = [(art::END, &at), (art::RING, &turned)];
        let [far, near] = if ring { ends } else { [ends[1], ends[0]] };
        e.look(CARD);
        e.mesh(art::BODY, art::ATLAS, &at);
        e.look(BRASS);
        // straight from above nothing is seen of the end it stands on
        if !(e.mat && e.lower) {
            e.mesh(art::BEAD, art::ATLAS, &at);
            e.mesh(far.0, art::ATLAS, far.1);
        }
        if ring {
            self.draw_disc(p, e, &at);
        }
        if eye {
            self.draw_mirrored(p, e, &at);
        }
        e.mesh(near.0, art::ATLAS, near.1);
        e.look(CLEAR);
        if ring {
            e.glass(art::PANE, art::CLEAR, &turned);
        }
        if eye {
            e.glass(art::LENS, art::CLEAR, &at);
        }
    }
}
/// Half of the picture of its shade, and where the middle of that lies: it falls away from the light
const SHADE: (f32, f32) = (6.08, 5.38);
const SHADED: (f32, f32) = (2.02, -1.33);

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scene>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::room::upper as upper_eye;
    use crate::{demo::Demo, Input, Intent, Keys};
    use ft_draw::{Cmd, Group, List, Type};
    use ft_soft::Chip;

    fn area(s: &Shape) -> f32 {
        let c = s.corners();
        (0..c.len())
            .map(|i| (c[i].at, c[(i + 1) % c.len()].at))
            .map(|(a, b)| (a[0] * b[1] - a[1] * b[0]) / 2.0)
            .sum::<f32>()
    }
    #[test]
    fn the_images_fill_the_opening_without_a_gap() {
        let rays = core::array::from_fn(|k| sin_cos((k as f32 + 0.5) * TAU / SIDES as f32));
        for n in 0..60 {
            let r = OPEN * (1.0 + (MOST - 1.0) * n as f32 / 59.0);
            let hole = Hole { at: [n as f32 * 0.37 - 9.0, 6.0 - n as f32 * 0.23], r, rays };
            let (mut sum, mut most, mut all) = (0.0, 0, 0);
            images(&hole, |t, _, side| {
                all += 1;
                assert_eq!(t.iter().map(|c| 1 << c.0).sum::<i32>(), 7, "each corner of the prism once");
                let s = Shape::new(&t.map(|c| Corner { at: c.1, uv: [0.0; 2] }));
                let s = side.map_or(s, |k| hole.cut(s, k));
                sum += area(&s);
                most = most.max(s.n);
            });
            let whole = SIDES as f32 * libm::tanf(PI / SIDES as f32) * r * r;
            assert!((sum / whole - 1.0).abs() < 0.001, "{n}: {sum} of {whole}");
            assert!(most < 12, "no corner is left out");
            assert!(all <= IMAGES, "{all} images");
        }
    }
    /// The thing on the table of the demo, and somebody who touches it
    struct Desk {
        toy: Stage<Scene>,
        demo: Demo,
        now: u64,
        out: Vec<Intent>,
    }
    impl Desk {
        fn new() -> Desk {
            let mut d = Desk { toy: Stage::new(), demo: Demo::new(), now: 1000, out: Vec::new() };
            d.go(Input::default(), 60);
            d
        }
        fn go(&mut self, i: Input, pictures: usize) {
            for _ in 0..pictures {
                self.now += 17;
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
                self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut self.out);
            }
        }
        fn pen(&mut self, at: Option<(f32, f32)>, pictures: usize) {
            self.go(Input { touch: at, ..Input::default() }, pictures);
        }
        fn heard(&mut self, takes: &[u16]) -> usize {
            self.out.drain(..).filter(|o| matches!(o, Intent::Sound(id, ..) if takes.contains(id))).count()
        }
        /// How bright each point of a screen is with so much light in the thing
        fn seen(&mut self, chip: &Chip, lower: bool, light: f32) -> impl Fn(usize, usize) -> u32 {
            // with the paper it came with: the covers of the demo are not loaded here
            (self.toy.thing.print, self.toy.thing.light) = (Print::Own, light);
            let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            let (mut l, mut t) = (List::default(), Type::default());
            if lower {
                self.toy.bottom(&m, &mut l, &mut t)
            } else {
                self.toy.top(&m, &mut l, &mut t)
            }
            let image = chip.draw(&l, if lower { 320 } else { 400 }, 240, 0.0);
            move |x, y| image.at(x, y).iter().map(|v| *v as u32).sum::<u32>() / 3
        }
    }
    fn chip() -> Chip {
        let mut chip = Chip::new();
        let groups: [(u16, &[u8]); 2] = [
            (Scene::GROUP, include_bytes!("../../../../assets/kaleido.ftg")),
            (crate::art::CASSETTE, include_bytes!("../../../../assets/cassette.ftg")),
        ];
        groups.into_iter().for_each(|(n, bytes)| chip.load(n, &Group::parse(bytes.to_vec()).unwrap()));
        chip
    }
    #[test]
    fn a_pen_that_leaves_the_ring_in_a_movement_lets_it_run_on() {
        let mut d = Desk::new();
        let round = |n: usize| {
            let (s, c) = sin_cos(n as f32 * 0.1);
            Some((160.0 + 86.0 * c, 104.0 - 86.0 * s))
        };
        (0..12).for_each(|n| d.pen(round(n), 1));
        let ring = |d: &Desk| d.toy.rules().view().ring;
        let mut last = ring(&d);
        d.pen(None, 1);
        for n in 0..8 {
            last = ring(&d);
            d.pen(None, 1);
            assert!(ring(&d) - last > 0.05, "picture {n} after the pen: {}", ring(&d) - last);
        }
        d.pen(None, 200);
        assert!(ring(&d) > last + 0.3);
        // held still before it leaves: it stays
        let mut d = Desk::new();
        (0..12).for_each(|n| d.pen(round(n), 1));
        d.pen(round(11), 15);
        let at = ring(&d);
        d.pen(None, 100);
        assert_eq!(ring(&d), at);
    }
    #[test]
    fn eleven_quick_taps_are_heard_eleven_times_and_turn_nothing() {
        for (at, takes) in [((168.0, 90.0), &snd::TAP), ((245.0, 104.0), &snd::RIM)] {
            let mut d = Desk::new();
            d.out.clear();
            for _ in 0..11 {
                d.pen(Some(at), 2);
                // the pen bounces once
                d.pen(None, 1);
                d.pen(Some((at.0 + 1.0, at.1 - 2.0)), 2);
                d.pen(None, 6);
            }
            assert_eq!(d.heard(takes), 11);
            let p = d.toy.rules().view();
            assert_eq!((p.ring, p.centre), (0.0, [0.5; 2]));
        }
    }
    #[test]
    fn the_last_reading_that_the_glass_makes_up_costs_no_tap() {
        let mut d = Desk::new();
        let mut now = 1000;
        let mut pen = |d: &mut Desk, touch| {
            now += 17;
            d.go(Input { touch, now, dt: 17, ..Input::default() }, 1)
        };
        (0..30).for_each(|_| pen(&mut d, None));
        d.out.clear();
        for by in [(-35.0, 12.0), (3.0, -30.0), (-8.0, -17.0), (0.0, 0.0)] {
            (0..5).for_each(|_| pen(&mut d, Some((298.0, 222.0))));
            pen(&mut d, Some((298.0 + by.0, 222.0 + by.1)));
            (0..6).for_each(|_| pen(&mut d, None));
            let asked = d.out.drain(..).filter(|o| *o == Intent::Toggle).count();
            assert_eq!(asked, 1, "{by:?}");
        }
    }
    /// How much of the triangle between the mirrors lies behind glass, `PIECES` with their real outlines, 0 to 1. And how many of
    /// them can be seen there
    fn filled(p: &Prism, glass: &ft_soft::Pic) -> (f32, usize) {
        const N: usize = 24;
        let corners = prism();
        let (mut all, mut covered, mut each) = (0, 0, [0; PIECES.len()]);
        for (a, b) in (0..N).flat_map(|a| (0..N - a).map(move |b| (a, b))) {
            let [a, b] = [a, b].map(|v| (v as f32 + 1.0 / 3.0) / N as f32);
            let at = [0, 1].map(|k| corners[0][k] * (1.0 - a - b) + corners[1][k] * a + corners[2][k] * b);
            all += 1;
            let upper = (0..PIECES.len()).rev().find(|&k| {
                // from the middle of the cell along its own axes
                let c = piece(p, k);
                let [o, x, y] = [c.p[0], c.p[1], c.p[3]];
                let along = |to: Corner| {
                    let e = [to.at[0] - o.at[0], to.at[1] - o.at[1]];
                    ((at[0] - o.at[0]) * e[0] + (at[1] - o.at[1]) * e[1]) / square(e)
                };
                let [x, y] = [(along(x), o.uv[0], x.uv[0]), (along(y), o.uv[1], y.uv[1])]
                    .map(|(t, from, to)| (t, ((from + (to - from) * t) * 256.0) as i64));
                let within = |t: f32| (0.0..1.0).contains(&t);
                within(x.0) && within(y.0) && glass.at(x.1, y.1, 0)[3] > 100
            });
            covered += upper.is_some() as usize;
            upper.into_iter().for_each(|k| each[k] += 1);
        }
        (covered as f32 / all as f32, each.iter().filter(|n| **n * 50 > all).count())
    }
    #[test]
    fn there_is_always_glass_between_the_mirrors() {
        let group = Group::parse(include_bytes!("../../../../assets/kaleido.ftg").to_vec()).unwrap();
        let t = &group.entries[art::PIECES.split().unwrap().1 as usize];
        let glass = ft_soft::Pic::read(t, group.bytes(t));
        // held still in 64 ways: on its edge to all sides, and as much as a hand leans it on the mat
        let mut held = Vec::new();
        for n in 0..64 {
            let (s, c) = sin_cos(n as f32 * TAU / 64.0);
            let mut k = Kaleidoscope::new();
            k.ground(if n % 2 == 0 { [s, 0.0, c] } else { [s * 0.6, -0.8, c * 0.6] });
            (0..240).for_each(|_| k.step(&Default::default()));
            held.push(filled(k.view(), &glass));
        }
        // and somebody who does not know what he wants
        let (mut r, mut k, mut wild) = (ft_base::Rng::new(5), Kaleidoscope::new(), Vec::new());
        for n in 0..5000 {
            if n % 40 == 0 {
                let ((s, c), up) = (sin_cos(r.range(0.0, TAU)), r.range(-1.0, 1.0));
                k.ground([s, up, c]);
                k.pad(if r.below(3) == 0 { r.range(-1.0, 1.0) } else { 0.0 }, 0.0);
                k.shake(if r.below(5) == 0 { r.range(0.0, 1.0) } else { 0.0 });
            }
            k.step(&Default::default());
            wild.push(filled(k.view(), &glass));
        }
        for (name, mut all) in [("held", held), ("wild", wild)] {
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (least, most) = (all[0].0, all[all.len() - 1].0);
            let mean = all.iter().map(|a| a.0).sum::<f32>() / all.len() as f32;
            let colours = all.iter().map(|a| a.1).min().unwrap();
            println!(
                "{name}: {least:.2} to {most:.2} of the triangle, {mean:.2} in the mean; at least {colours} pieces"
            );
            // with a cover of one colour there are three at least
            assert!(colours >= 2, "{name}: {colours}");
            assert!(least > 0.15 && mean > 0.35 && most < 0.85, "{name}: {least} to {most}, {mean}");
        }
    }
    #[test]
    fn the_glass_in_the_tube_stays_within_fourteen_points_of_the_screen() {
        let mut d = Desk::new();
        let mut t = Type::default();
        for x in [-1.0, 0.0, 1.0] {
            for y in [-1.0, 0.0, 1.0] {
                let tilt = (x, y);
                d.go(Input { tilt, ..Input::default() }, 90);
                let m = Moment { model: &d.demo, dt: 0.0, time: 0.0, tilt, depth: 1.0 };
                let mut l = List::default();
                d.toy.top(&m, &mut l, &mut t);
                let mut far = 0;
                for cmd in &l.cmds {
                    if let ft_draw::Cmd::Tris { tex: art::PIECES, first, count, .. } = *cmd {
                        for v in &l.verts[first as usize..(first + count) as usize] {
                            far = far.max(v.z);
                        }
                    }
                }
                assert!((8 * 16..=14 * 16).contains(&far), "{tilt:?}: {far}/16");
            }
        }
    }
    #[test]
    fn nothing_shines_past_the_rim_however_the_console_leans() {
        let chip = chip();
        for k in 0..25 {
            let mut d = Desk::new();
            d.go(Input { tilt: ((k % 5) as f32 * 0.5 - 1.0, (k / 5) as f32 * 0.5 - 1.0), ..Input::default() }, 90);
            // the opening just within the lip of the cup, a corner for each 15 degrees
            let eye = upper_eye(&d.toy.hold(false).unwrap());
            let on = eye.before(&held(false, 1.0));
            let rim: [(f32, f32); SIDES] = core::array::from_fn(|k| {
                let (s, c) = sin_cos(k as f32 * TAU / SIDES as f32);
                let (x, y, _) = eye.spot(&on, [2.12 * c, 2.12 * s, -LONG]);
                (x, y)
            });
            let side = |p: (f32, f32), k: usize| {
                let (a, b) = (rim[k], rim[(k + 1) % SIDES]);
                (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)
            };
            // without light in it there is only the soft shine of the lens
            let (at, mut within) = (d.seen(&chip, false, 0.0), 0);
            for (x, y) in (0..240).flat_map(|y| (0..400).map(move |x| (x, y))) {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let sign = side(p, 0) > 0.0;
                if (0..SIDES).all(|k| (side(p, k) > 0.0) == sign) {
                    within += 1;
                    let beside = at(x - 2, y).max(at(x + 2, y));
                    assert!(at(x, y) < beside + 40, "a light point at {x}, {y}, lean {k}: {}", at(x, y));
                }
            }
            assert!(within > 8000, "{within}");
        }
    }
    #[test]
    fn the_writing_is_never_upside_down() {
        // art/kaleido: the heads of all letters are towards y, and it is read from the ring to the eye on the side of x, from the
        // eye to the ring on the other one
        for (lower, there) in [(true, 1.0), (true, 0.4), (false, 1.0), (false, 0.4), (true, 0.0), (false, 0.0)] {
            let at = held(lower, there);
            assert!(at.direction([0.0, 1.0, 0.0])[1] > 0.999);
            for over in [-FRAC_PI_2, FRAC_PI_2].map(Mat::turn_y) {
                let at = over * at;
                for side in [1.0, -1.0] {
                    // what is written on the side that the eye sees runs to the right
                    let (up, runs) = (at.direction([side, 0.0, 0.0]), at.direction([0.0, 0.0, -side]));
                    assert!(up[2] < 0.1 || runs[0] > 0.1 * up[2], "{lower} {there}: {runs:?}");
                }
            }
        }
        // the same picture in the drawer for both screens
        let ends = [true, false].map(|lower| held(lower, 0.0).point([0.0, 0.0, -LONG]));
        assert!(ends[0].iter().zip(ends[1]).all(|(a, b)| (a - b).abs() < 1e-3) && ends[0][0] > 6.0);
    }
    #[test]
    fn in_the_dark_the_mirrors_do_not_shine() {
        let (chip, mut d) = (chip(), Desk::new());
        // the middle of the lower edge of the prism
        let y = (104.0 + PRISM / 2.0 * 39.0) as usize;
        let mut edge = |light| {
            let at = d.seen(&chip, true, light);
            // where no piece of glass lies on it: some light falls on that from this side
            (110..210)
                .step_by(2)
                .map(|x| (y - 4..y + 5).map(|y| at(x, y)).max().unwrap())
                .fold((u32::MAX, 0), |(a, b), v| (a.min(v), b.max(v)))
        };
        let (dark, bright) = (edge(0.0).0, edge(1.0).1);
        assert!(dark < 90 && bright > 180, "{dark} {bright}");
    }
    /// Pages until it sleeps, and what both screens cost at most
    fn rest(toy: &mut Box<dyn Toy>, d: &Demo, i: &mut Input) -> (usize, usize) {
        let mut most = 0;
        for n in 0..900 {
            let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            let moves = toy.step(&m, i, &mut Vec::<Intent>::new());
            i.keys = Keys(0);
            for lower in [false, true] {
                let (mut l, mut t) = (List::default(), Type::default());
                if lower {
                    toy.bottom(&m, &mut l, &mut t)
                } else {
                    toy.top(&m, &mut l, &mut t)
                }
                let n = l.cmds.iter().map(|c| if let Cmd::Tris { count, .. } = c { *count as usize / 3 } else { 0 });
                most = most.max(n.sum());
            }
            if !moves {
                return (n, most);
            }
        }
        panic!("it never sleeps");
    }
    #[test]
    fn it_sleeps_and_never_shows_too_many_images() {
        let mut d = Demo::new();
        d.state = crate::model::Playing::Paused;
        let mut toy = make().expect("a toy");
        let mut i = Input::default();
        rest(&mut toy, &d, &mut i);
        for _ in 0..12 {
            i.keys = Keys::A;
            let (steps, most) = rest(&mut toy, &d, &mut i);
            assert!(steps > 30, "the pieces go on for a while: {steps}");
            assert!(most < 900, "{most} triangles besides the meshes");
        }
    }
}
