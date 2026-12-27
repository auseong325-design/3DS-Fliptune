// SPDX-License-Identifier: MIT
//! The water game with rings. Rules and movement: `crates/toys/src/rings.rs`. Shapes and colours: art/rings.
//! It stands on the mat, and leans over its lower corners. Of a tilted console only the water knows. The lower screen looks straight at the bellows and the pegs, the upper
//! one at all of it from a little above, where the water is seen from its surface down to the floor.
use super::{
    bar::{self, CREAM},
    room::{self, smooth, Hold, Spring, PAINT, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::{self, Solid},
    Toy,
};
use crate::{
    art::{rings as art, rings_snd as snd},
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, vec::Vec};
use core::f32::consts::FRAC_PI_2;
use ft_draw::{mat::sin_cos, Blend, List, Look, Mat, Rect, Rgba, Sprite, Tex, Type};
use ft_toys::{
    body::Motion,
    phys::rings::Ring,
    rings::{Part, Rings, Surface, DEEP, PIVOT, SONG},
    Event, Sound,
};

/// Measures in cm, as in art/rings/make.py: the middle of the case above the floor of the tank, its outline without the round
/// corners and how round they are, its face, the middle of the tank and half of its depth, the pane
const MIDDLE: f32 = 2.2;
const CORNER: (f32, f32) = (2.75, 4.1);
const ROUND: f32 = 1.05;
const FACE: f32 = 1.1;
const IN: f32 = 0.18;
const PADS: f32 = 2.05;
/// The lower screen: points to the centimetre on the face, where it shows the place between the bellows, and how far it looks down
// Keep the lid in reach when the rings lie against it.
const CM: f32 = 21.6;
const SPOT: (f32, f32) = (160.0, 168.0);
const TIP: f32 = -1.42;
/// Points to the centimetre when all of it is in the picture
const WHOLE: f32 = 18.0;
/// The sign for the bubbles of the song, on the lower screen
const SIGN: Rect = Rect::new(4.0, 176.0, 26.0, 26.0);

/// Soft vinyl and moulded plastic in the light that comes back from the mat
const SHELL: Look = Look { around: [0.79, 0.78, 0.75], shine: 0.36, power: 30.0, mirror: 0.55, facing: 0.08, ..PAINT };
const VINYL: Look = Look { around: [0.74, 0.72, 0.67], shine: 0.42, power: 22.0, mirror: 0.45, facing: 0.05, ..PAINT };
/// Light goes through the water from all sides, and through the rings
const SWIMS: Look =
    Look { around: [0.86, 0.89, 0.90], shine: 0.40, power: 24.0, mirror: 0.30, facing: 0.05, ..PLASTIC };
const CLEAR: Look = Look { shine: 0.45, power: 60.0, mirror: 0.62, facing: 0.10, ..PANE };
const COLOURS: [Rgba; 8] = [
    Rgba::hex(0xDA4A48),
    Rgba::hex(0xF2C540),
    Rgba::hex(0x52A868),
    Rgba::hex(0xE57FA8),
    Rgba::hex(0xE98A3C),
    Rgba::hex(0xF4EFDF),
    Rgba::hex(0x8A6CB4),
    Rgba::hex(0xDA4A48),
];
const BRIGHT: Rgba = Rgba([246, 253, 255, 215]);

/// A corner of the water, in the tank
type Spot = (f32, f32);
/// Place and axis of a ring, in cm
type Lie = [f32; 6];
/// A ring that is pushed to and fro by less than this looks as if it lay still
const SLACK: f32 = 0.02;

/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    surface: Option<Surface>,
    film: Film,
    /// The case gives way to the thumbs, and each bellows is pushed in.
    give: Spring,
    dip: [Spring; 2],
    hint: bool,
    rings: [Lie; 8],
    /// The air above the water at the back and at the pane.
    air: [Air; 2],
    high: f32,
}

/// The air above the water at one depth of the tank, once around, and the two ends of the surface
#[derive(Clone, Copy, Default)]
struct Air {
    round: [Spot; 8],
    n: usize,
    ends: Option<[Spot; 2]>,
}
/// Clip the pane to the air side of the plane.
fn above(surface: Surface, z: f32) -> Air {
    let [s, c, front] = surface.up;
    let level = surface.level - front * z;
    let box_: [Spot; 4] = [(-3.0, 0.0), (3.0, 0.0), (3.0, 6.0), (-3.0, 6.0)];
    let up = |p: Spot| p.0 * s + (p.1 - 3.0) * c - level;
    let (mut out, mut ends, mut k) = (Air::default(), [(0.0, 0.0); 2], 0);
    for i in 0..4 {
        let (p, q) = (box_[i], box_[(i + 1) % 4]);
        let (u, v) = (up(p), up(q));
        if u >= 0.0 {
            out.round[out.n] = p;
            out.n += 1;
        }
        if (u >= 0.0) != (v >= 0.0) {
            let t = u / (u - v);
            let e = (p.0 + (q.0 - p.0) * t, p.1 + (q.1 - p.1) * t);
            out.round[out.n] = e;
            out.n += 1;
            if k < 2 {
                ends[k] = e;
            }
            k += 1;
        }
    }
    out.ends = (k == 2).then_some(ends);
    out
}
/// The surface itself. Its edge can pass around a corner and it can
/// float entirely between the two panes. Project along the strongest
/// axis and trim the resulting rectangle against the two remaining walls.
#[derive(Clone, Copy, Default)]
struct Film {
    at: [[f32; 3]; 8],
    n: usize,
}
impl Film {
    fn new(surface: Surface) -> Self {
        let half = [3., 3., DEEP];
        let up = surface.up;
        let mut k = 0;
        for i in 1..3 {
            if up[i].abs() > up[k].abs() {
                k = i;
            }
        }
        let (i, j) = ((k + 1) % 3, (k + 2) % 3);
        let mut film = Self::default();
        for (a, b) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
            let mut v = [0.; 3];
            v[i] = a * half[i];
            v[j] = b * half[j];
            v[k] = (surface.level - v[i] * up[i] - v[j] * up[j]) / up[k];
            film.add(v);
        }
        for sign in [-1., 1.] {
            let prev = film;
            film.n = 0;
            let mut p = prev.at[prev.n - 1];
            for &q in &prev.at[..prev.n] {
                let (a, b) = (half[k] - sign * p[k], half[k] - sign * q[k]);
                if (a >= 0.) != (b >= 0.) {
                    let t = a / (a - b);
                    film.add([0, 1, 2].map(|m| p[m] + (q[m] - p[m]) * t));
                }
                if b >= 0. {
                    film.add(q);
                }
                p = q;
            }
            if film.n == 0 {
                break;
            }
        }
        film
    }
    fn add(&mut self, p: [f32; 3]) {
        self.at[self.n] = p;
        self.n += 1;
    }
}

/// 0 it stands on the mat, 1 it lies on its back in the drawer
fn lying(e: &Easel) -> f32 {
    if e.mat {
        return 0.0;
    }
    (1.0 - e.down() / if e.lower { -TIP - 0.1 } else { 1.0 }).max(0.0)
}
/// How far the hand lifts it so that its lowest corner stays above the mat
fn lifted(a: f32) -> f32 {
    let (s, c) = sin_cos(a);
    CORNER.0 * s.abs() + CORNER.1 * (c.abs() - 1.0) + 0.22 * (a.abs() * 5.0).min(1.0)
}
/// The case where the rules have it, before the thumbs push it back
fn stands(r: &Rings) -> Mat {
    let v = r.view();
    Mat::moved(v.jolt(), 0.0, lifted(v.angle) + v.hop())
        * Mat::turn_x(FRAC_PI_2)
        * Mat::turn_z(v.angle)
        * Mat::moved(0.0, -MIDDLE, 0.0)
}
/// The place between the bellows
fn pivot(r: &Rings) -> [f32; 3] {
    stands(r).point([PIVOT[0], PIVOT[1], FACE])
}
/// How far the case reaches above its middle when it is turned by an angle with this sine and cosine
fn reach(s: f32, c: f32) -> f32 {
    CORNER.0 * s.abs() + CORNER.1 * c.abs() + ROUND
}
/// Points to the centimetre below, and where the place between the bellows is seen there. In a turn that no finger makes the eye goes
/// back, and the middle of the case comes to the middle of what is free above the bar: all of it is seen.
fn framed(r: &Rings) -> (f32, (f32, f32)) {
    let [side, low] = r.view().hangs;
    let (k, far) = (smooth((low * 1.4).min(1.0)), MIDDLE - PIVOT[1]);
    let to = |a: f32, b: f32| a + (b - a) * k;
    // corner to corner it is longest
    let cm = to(CM, (96.0 / reach(side, 1.0 - low)).min(WHOLE));
    (cm, (to(SPOT.0, 160.0 + far * side * cm), to(SPOT.1, 103.0 + far * (1.0 - low) * cm)))
}
fn square(e: &mut Easel, f: Sprite, (x, y, deep): (f32, f32, f32), half: f32, c: Rgba) {
    let at = [(x - half, y - half), (x + half, y - half), (x - half, y + half), (x + half, y + half)];
    e.l.quad(f.tex, Blend::Alpha, at, ft_draw::list::texels(&f), [c; 4], [deep; 4]);
}
/// A flat piece in space with a colour in each corner, in the order of `List::quad`
fn sheet(e: &mut Easel, tex: Tex, on: &Mat, at: [[f32; 3]; 4], uv: [(f32, f32); 4], c: [Rgba; 4]) {
    let p = at.map(|p| e.eye.spot(on, p));
    e.l.quad(tex, Blend::Alpha, p.map(|p| (p.0, p.1)), uv, c, p.map(|p| p.2));
}
fn lie(r: &Ring) -> Lie {
    let [[x, y, z], [u, v, w]] = [r.p, r.n].map(|a| a.map(|v| v as f32 / 65536.0));
    [x, y, z + IN, u, v, w]
}

impl Scene {
    /// What the rings throw on the picture behind them
    fn casts(&self, e: &mut Easel, at: &Mat) {
        let on = e.eye.before(at);
        for [x, y, z, u, v, w] in self.rings {
            let away = z - (IN - DEEP);
            let (x, y) = (x + 0.30 * away, y - 0.22 * away);
            let long = libm::sqrtf(u * u + v * v).max(1e-3);
            let (u, v) = (u / long, v / long);
            let (a, b) = (0.74, 0.74 * w.abs().clamp(0.24, 1.0));
            let p = |i: f32, j: f32| {
                let (x, y) = (x - v * a * i + u * b * j, y + u * a * i + v * b * j);
                [x.clamp(-2.98, 2.98), y.clamp(0.02, 5.98), IN - DEEP + 0.03]
            };
            let c = Rgba([16, 62, 84, (105.0 / (1.0 + 0.7 * away)) as u8]);
            let corners = [p(-1.0, 1.0), p(1.0, 1.0), p(-1.0, -1.0), p(1.0, -1.0)];
            sheet(e, art::CAST.tex, &on, corners, ft_draw::list::texels(&art::CAST), [c; 4]);
        }
    }
    fn rings(&self, e: &mut Easel, at: &Mat) {
        let mesh = if e.lower { art::RING } else { art::RING_FAR };
        for ([x, y, z, u, v, w], c) in self.rings.into_iter().zip(COLOURS) {
            // two directions across its axis
            let (a, b) = if w.abs() < 0.9 { ((v, -u, 0.0), u * u + v * v) } else { ((0.0, w, -v), v * v + w * w) };
            let k = 1.0 / libm::sqrtf(b.max(1e-6));
            let a = [a.0 * k, a.1 * k, a.2 * k];
            let b = [v * a[2] - w * a[1], w * a[0] - u * a[2], u * a[1] - v * a[0]];
            let on = Mat([[a[0], b[0], u, x], [a[1], b[1], v, y], [a[2], b[2], w, z]]);
            e.l.mesh(mesh, 0, art::ATLAS, &(*at * on), c);
        }
    }
    /// The air under the lid, the surface of the water and its bright edge at the pane
    fn water(&self, e: &mut Easel, at: &Mat, full: f32) {
        let on = e.eye.before(at);
        let Some(surface) = self.surface else {
            return;
        };
        let Air { round: p, n, .. } = self.air[0];
        let none = [(0.0, 0.0); 4];
        let pale = Rgba([240, 250, 250, 78]).fade(full * (1. - 0.55 * surface.up[2].abs()));
        let back = |i: usize| [p[i.min(n - 1)].0, p[i.min(n - 1)].1, IN - DEEP + 0.05];
        for i in (1..n.max(1) - 1).step_by(2) {
            sheet(e, Tex::NONE, &on, [back(0), back(i), back(i + 2), back(i + 1)], none, [pale; 4]);
        }
        let [x, y, z] = surface.up;
        let f = libm::sqrtf(x * x + y * y).max(0.001);
        let (s, c) = (x / f, y / f);
        let (front, far) = (IN + DEEP - 0.01, IN - DEEP + 0.05);
        let Film { at, n } = self.film;
        let point = |i: usize| {
            let [x, y, w] = at[i.min(n - 1)];
            [x, y + 3., IN + w.clamp(-DEEP + 0.05, DEEP - 0.01)]
        };
        for i in (1..n.saturating_sub(1)).step_by(2) {
            let p = [point(0), point(i), point(i + 2), point(i + 1)];
            let colour = p.map(|v| {
                let w = (v[2] - IN + DEEP) / (2. * DEEP);
                Rgba([150 + (72. * w) as u8, 204 + (40. * w) as u8, 214 + (32. * w) as u8, 150 + (40. * w) as u8])
                    .fade(full * (1. - 0.78 * z.abs()))
            });
            sheet(e, Tex::NONE, &on, p, none, colour);
        }
        // it climbs a little where it touches: bright on the edge, dark below it
        let mut line = |k: usize, from: f32, to: f32, light: Rgba| {
            let (Some([a, b]), z) = (self.air[k].ends, [far, front][k]) else { return };
            let q = |p: Spot, h: f32| [p.0 + s * h, p.1 + c * h, z];
            sheet(e, Tex::NONE, &on, [q(a, to), q(b, to), q(a, from), q(b, from)], none, [light.fade(full); 4]);
        };
        line(0, -0.05, 0.03, Rgba([232, 248, 248, 150]));
        line(1, -0.10, -0.02, Rgba([44, 104, 128, 110]));
        line(1, -0.02, 0.05, BRIGHT);
    }
    fn fill(&mut self, surface: Surface) {
        self.surface = Some(surface);
        self.air = [-DEEP, DEEP].map(|z| above(surface, z));
        self.film = Film::new(surface);
    }
    fn bubbles(&self, r: &Rings, e: &mut Easel, at: &Mat) {
        let on = e.eye.before(at);
        for b in r.view().tank.bubble.iter().filter(|b| b.size > 0) {
            let [x, y, z] = b.p.map(|v| v as f32 / 65536.0);
            let p = [x, y, z.clamp(-0.6, 0.6) + IN];
            let half = e.eye.zoom() * (0.035 + b.size as f32 * 0.0125) / -on.point(p)[2];
            let to = e.eye.spot(&on, p);
            square(e, art::BUBBLE, to, half, Rgba::WHITE);
        }
    }
}

impl Thing for Scene {
    type Rules = Rings;
    const NUMBER: u8 = super::RINGS;
    const GROUP: u16 = crate::art::RINGS;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = SPOT;
    const FACE: f32 = 0.0;
    const MAT: f32 = -5.17;
    const LONG: u64 = 110;

    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Roll => 230,
            Sound::Pump | Sound::Release => 90,
            _ => 45,
        }
    }
    fn stands(&self, r: &Rings) -> bool {
        let v = r.view();
        v.angle.abs() < 0.04 && v.shake == 0
    }
    fn put_down(&mut self, r: &mut Rings) {
        if !self.stands(r) {
            r.put_down();
        }
    }
    const TIPS_ABOVE: bool = true;
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("노란 펌프는 가운데를 누를수록 세다", "The yellow pumps are strongest in the middle"),
            w.tr(
                "파란 테두리를 잡으면 기울고, 화살표를 톡 하면 뒤집힌다",
                "Hold the blue rim to lean it. Tap the arrows to turn it over",
            ),
            w.tr("왼쪽 아래 표시는 노래에 맞춰 오르는 거품", "The sign at the left: bubbles that rise to the song"),
        ]
        .into()
    }
    fn solid(&self, r: &Rings) -> Option<Solid> {
        let v = r.view();
        let (s, c) = sin_cos(v.angle);
        let (s, c) = (s.abs(), c.abs());
        Some(Solid {
            middle: [v.jolt(), -0.3, lifted(v.angle) + v.hop()],
            half: [3.8 * c + 5.15 * s, 1.4, 5.15 * c + 3.8 * s],
        })
    }
    /// A hand leans it by its rim. Whoever takes the window has all of it.
    fn only_tapped(&self, r: &Rings, at: (f32, f32)) -> bool {
        let at = [at.0, at.1];
        r.view().part(at) == Part::Tank && !r.view().rim(at)
    }
    fn swung(&mut self, r: &mut Rings, by: &Motion) {
        // it stands: its front looks to the hand, along -y of the mat
        let stood = |[x, y, z]: [f32; 3]| [x, z, -y];
        let back = turn::back_in(by, TIP);
        r.swung(stood(turn::down_in(by, TIP)), stood(back), stood(turn::seen_from(by, TIP, by.w))[2]);
    }
    fn fixed(&self, _r: &Rings, (x, y): (f32, f32)) -> Option<(f32, f32)> {
        let on = x < SIGN.x + SIGN.w + 2.0 && y > SIGN.y - 6.0 && y < SIGN.y + SIGN.h + 4.0;
        on.then_some((SONG[0], SONG[1]))
    }
    fn upper(&self, _r: &Rings) -> Hold {
        Hold { at: [0.0, -0.3, -37.0], turn: 0.36, tip: -1.12, side: 0.0, glass: 38.5, eyes: 1.2 }
    }
    /// The place between the bellows stays where it is, however the case is turned.
    fn lower(&self, r: &Rings) -> Hold {
        let [x, y, z] = pivot(r);
        let [x, y, z] = Mat::turn_x(TIP).point([x - r.view().jolt(), y, z - r.view().hop()]);
        let (cm, spot) = framed(r);
        let at = [(spot.0 - 160.0) / cm - x, (120.0 - spot.1) / cm - y, -room::ZOOM[1] / cm - z];
        Hold { at, turn: 0.0, tip: TIP, side: 0.0, glass: 24.0, eyes: 0.0 }
    }
    /// Where the look through this point meets the face
    fn place(&self, r: &Rings, (x, y): (f32, f32)) -> (f32, f32) {
        let (x, y) = ((x - 160.0) / room::ZOOM[1], (120.0 - y) / room::ZOOM[1]);
        let (s, c) = sin_cos(TIP);
        let (cm, spot) = framed(r);
        let (u, v, far) = ((spot.0 - 160.0) / cm, (120.0 - spot.1) / cm, room::ZOOM[1] / cm);
        let t = (s * far - c * v) / (s - c * y);
        (PIVOT[0] + x * t - u, PIVOT[1] - s * (y * t - v) + c * (far - t))
    }
    fn miss(&mut self, r: &Rings, (x, y): (f32, f32)) {
        // Project onto the row of pumps, which can be upside down.
        let (s, c) = sin_cos(r.view().angle);
        self.hint = (x - PIVOT[0]) * c + (y - PIVOT[1]) * s >= 0.0;
    }
    fn has(&self, r: &Rings, at: (f32, f32)) -> bool {
        r.view().part([at.0, at.1]) != Part::Nothing
    }
    fn step(&mut self, r: &Rings) -> bool {
        if r.rest()
            && self.surface == Some(r.view().surface)
            && self.give == Spring::default()
            && self.dip == [Spring::default(); 2]
        {
            return false;
        }
        let v = r.view();
        let was = (self.surface, self.give, self.dip);
        if self.surface != Some(v.surface) {
            self.fill(v.surface);
        }
        self.give.step(v.press[0] + v.press[1], 420.0, 26.0);
        for (dip, press) in self.dip.iter_mut().zip(v.press) {
            dip.step(press, 1100.0, 48.0);
        }
        for (seen, ring) in self.rings.iter_mut().zip(&v.tank.ring) {
            for (at, to) in seen.iter_mut().zip(lie(ring)) {
                let off = to - *at;
                *at += off - off.clamp(-SLACK, SLACK);
            }
        }
        was != (self.surface, self.give, self.dip)
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        self.high = 1.0;
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Pump => (&snd::PRESS, 0.42, 0.05),
            Sound::Release => (&snd::SUCK, 0.40, 0.05),
            Sound::Snap => (&snd::ON, 0.70, 0.05),
            Sound::Peg => (&snd::PEG, 0.50, 0.07),
            Sound::Ring => (&snd::RING, 0.45, 0.07),
            Sound::Knock => (&snd::WALL, 0.50, 0.07),
            Sound::Tap => {
                self.give.v += 5.0;
                // the pane sounds higher than the case
                self.high = if e.part > 0 { 1.0 } else { 0.78 };
                (&snd::TAP, 0.45, 0.05)
            }
            Sound::Roll => (&snd::SLOSH, 0.40, 0.08),
            Sound::Bubble => {
                self.high = (20.0 / (e.part as f32 + 6.0)).clamp(0.75, 1.5);
                (&snd::BUBBLE, 0.36, 0.08)
            }
            Sound::Button => (&snd::TAP, 0.35, 0.05),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn pitch(&self) -> f32 {
        self.high
    }
    fn draw(&mut self, r: &Rings, e: &mut Easel) {
        if self.surface.is_none() {
            self.fill(r.view().surface);
            self.rings = r.view().tank.ring.each_ref().map(lie);
        }
        let v = r.view();
        let (s, c) = sin_cos(v.angle);
        let up = lifted(v.angle) + v.hop();
        for (f, half, k) in [(&art::SHADE, (8.46, 4.92), c * c), (&art::SHADE_SIDE, (8.88, 4.30), s * s)] {
            if k > 0.01 {
                let below = Self::MAT + 0.002 + up;
                e.shadow(f, half, &Mat::moved(v.jolt(), 0.0, 0.0), below, up, 0.60 * k / (1.0 + 0.15 * up));
            }
        }
        let lies = lying(e);
        let foot = Mat::moved(v.jolt(), 0.9, Self::MAT + up);
        let push = Mat::turn_x(-0.022 * self.give.at);
        let at = foot
            * push
            * Mat::moved(0.0, -0.9, -Self::MAT)
            * Mat::turn_x(FRAC_PI_2 * (1.0 - lies))
            * Mat::turn_z(v.angle)
            * Mat::moved(0.0, -MIDDLE, 0.0);
        // flat pieces hide nothing: what is in the water comes first, then the case around the window. From behind the case hides it
        let front = e.eye.faces(&at, 0.0);
        if front {
            e.look(SWIMS);
            e.mesh(art::TANK, art::ATLAS, &at);
            self.casts(e, &at);
            self.rings(e, &at);
            self.water(e, &at, 1.0 - lies);
            self.bubbles(r, e, &at);
        }
        e.look(SHELL);
        e.mesh(art::CASE, art::ATLAS, &at);
        e.look(VINYL);
        for (k, x) in [-PADS, PADS].into_iter().enumerate() {
            // a dome, and with the dent of a thumb: scaled by much, a mesh catches the light of another shape
            let hint = if k == self.hint as usize { 0.45 * e.stir } else { 0.0 };
            let p = self.dip[k].at.clamp(hint, 1.1);
            let (mesh, high) = if p < 0.5 { (art::PAD, 1.0 - 0.6 * p) } else { (art::PAD_IN, 1.6 - 0.6 * p) };
            e.mesh(mesh, art::ATLAS, &(at * Mat::moved(x, PIVOT[1], FACE) * Mat::scale(1.0, 1.0, high)));
        }
        if front {
            e.look(CLEAR);
            e.glass(art::PANE, art::CLEAR, &at);
        }
    }
    fn over(&mut self, r: &Rings, _m: &Moment, l: &mut List, _t: &mut Type) {
        bar::plate(l, SIGN);
        let (sign, c) = if r.view().deaf { (&art::SONG_OFF, CREAM.fade(0.6)) } else { (&art::SONG, CREAM) };
        l.sprite(sign, SIGN.x + 5.0, SIGN.y + 5.0, c, 0.0);
    }
}
pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scene>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, model::Playing, scene::Moment, Input, Keys};
    use alloc::vec::Vec;
    use core::f32::consts::PI;

    fn go(t: &mut Stage<Scene>, d: &Demo, i: Input, frames: usize) {
        for _ in 0..frames {
            let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
            t.step(&m, &Input { now: 1000, dt: 17, ..i }, &mut Vec::new());
        }
    }
    #[test]
    fn a_miss_shows_the_nearer_pump_even_upside_down() {
        for inverted in [false, true] {
            for right in [false, true] {
                let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
                go(&mut t, &d, Input::default(), 2);
                if inverted {
                    go(&mut t, &d, Input { keys: Keys::UP, ..Input::default() }, 1);
                }
                go(&mut t, &d, Input::default(), 50);
                assert_eq!(t.rules().view().angle.abs() > FRAC_PI_2, inverted);
                let x = if right { 315.0 } else { 5.0 };
                go(&mut t, &d, Input { touch: Some((x, 100.0)), ..Input::default() }, 2);
                go(&mut t, &d, Input::default(), 4);
                assert!(t.stirs());
                assert_eq!(t.thing.hint, right != inverted);
                assert_eq!(t.thing.dip, [Spring::default(); 2]);
                go(&mut t, &d, Input::default(), 24);
                assert!(!t.stirs());
            }
        }
    }
    #[test]
    fn the_finger_is_where_the_eye_sees_it() {
        let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
        let mut angles = Vec::new();
        for (keys, frames) in [(Keys(0), 24), (Keys::LEFT, 24), (Keys::RIGHT, 40), (Keys::UP, 20), (Keys(0), 30)] {
            go(&mut t, &d, Input { keys, ..Input::default() }, frames);
            let r = t.rules();
            angles.push(r.view().angle);
            // where the hand would be if it did not shake
            let still = Mat::moved(-r.view().jolt(), 0.0, -r.view().hop());
            let eye = room::lower(&t.thing.lower(r));
            let on = eye.before(&(still * stands(r)));
            for (x, y) in [(-2.05, -1.28), (2.05, -1.28), (0.0, -2.8), (3.5, 2.0)] {
                let (px, py, _) = eye.spot(&on, [x, y, FACE]);
                let at = t.thing.place(r, (px, py));
                let (s, c) = sin_cos(r.view().angle);
                let (u, v) = (at.0 - PIVOT[0], at.1 - PIVOT[1]);
                let back = (PIVOT[0] + u * c + v * s, PIVOT[1] + v * c - u * s);
                assert!((back.0 - x).abs() + (back.1 - y).abs() < 0.02, "{x} {y}: {back:?}");
                if y == -1.28 {
                    assert_eq!(r.view().part([at.0, at.1]), Part::Bellows((x > 0.0) as usize));
                }
            }
        }
        assert!(
            angles[1] > 0.3 && angles[2] < -0.3 && angles[3] > 0.3 && t.rules().view().hangs[1] > 1.0,
            "{angles:?}"
        );
    }
    /// Where the middle of the lid is seen below
    fn lid(t: &Stage<Scene>) -> [f32; 2] {
        let r = t.rules();
        let eye = room::lower(&t.thing.lower(r));
        let (x, y, _) = eye.spot(&eye.before(&stands(r)), [0.0, 7.3, FACE]);
        [x, y]
    }
    fn at(x: f32, y: f32) -> Input {
        Input { touch: Some((x, y)), ..Input::default() }
    }
    #[test]
    fn caught_while_it_turns_over_it_does_not_leap() {
        let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
        go(&mut t, &d, Input::default(), 2);
        go(&mut t, &d, Input { keys: Keys::UP, ..Input::default() }, 45);
        let mut was = lid(&t);
        assert!(t.rules().view().hangs[1] > 1.5);
        for i in 0..60 {
            // beside the bellows, then along with a hand that leaves
            go(&mut t, &d, if i < 40 { at(160.0, 190.0 + i as f32) } else { Input::default() }, 1);
            let now = lid(&t);
            let way = libm::hypotf(now[0] - was[0], now[1] - was[1]);
            // at eight radians in a second the lid goes 39 points in a picture
            assert!(way < 45.0, "{i}: {way}");
            assert_eq!(t.rules().view().over, 0);
            was = now;
        }
    }
    #[test]
    fn turned_over_by_its_arrows_all_of_it_is_seen() {
        for x in [150.0, 170.0] {
            let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
            go(&mut t, &d, Input::default(), 2);
            go(&mut t, &d, at(x, SPOT.1 + CM * 1.12), 3);
            let (mut seen, mut was) = (0, lid(&t));
            for i in 0..125 {
                go(&mut t, &d, Input::default(), 1);
                let now = lid(&t);
                assert!(libm::hypotf(now[0] - was[0], now[1] - was[1]) < 40.0, "{x} {i}: it leaps");
                was = now;
                // from a quarter turn on; while it swings the eye is a little behind, and an edge may go out for a moment
                let free = if (40..70).contains(&i) { 0.0..208.0 } else { -30.0..236.0 };
                if t.rules().view().angle.abs() < FRAC_PI_2 {
                    continue;
                }
                seen += 1;
                let eye = room::lower(&t.thing.lower(t.rules()));
                let on = eye.before(&stands(t.rules()));
                for k in 0..32 {
                    // around each of the four corners
                    let (s, c) = sin_cos(k as f32 * PI / 16.0);
                    let (x, y) = (CORNER.0.copysign(c) + ROUND * c, MIDDLE + CORNER.1.copysign(s) + ROUND * s);
                    let (x, y, _) = eye.spot(&on, [x, y, FACE]);
                    assert!((0.0..320.0).contains(&x) && free.contains(&y), "{i}: {x} {y}");
                }
            }
            assert!(seen > 60, "{seen}");
        }
    }
    #[test]
    fn sixty_quick_taps_of_a_trembling_pen_are_sixty() {
        let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
        go(&mut t, &d, Input::default(), 60);
        let mut out = Vec::new();
        for k in 0..60 {
            let x = SPOT.0 + CM * if k % 2 == 0 { -PADS } else { PADS };
            for i in 0..9 {
                let touch = (i < 4 && !(k % 5 == 0 && i == 2)).then_some((x + (i % 2) as f32, SPOT.1 + (i % 3) as f32));
                let m = Moment { model: &d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                let now = 1000 + 17 * (k * 9 + i) as u64;
                t.step(&m, &Input { now, dt: 17, touch, ..Input::default() }, &mut out);
            }
        }
        let heard = |takes: &[u16]| {
            out.iter().filter(|o| matches!(o, crate::Intent::Sound(id, ..) if takes.contains(id))).count()
        };
        assert!(heard(&snd::PRESS) >= 57 && heard(&snd::PRESS) <= 60, "{}", heard(&snd::PRESS));
        assert_eq!(t.rules().view().angle, 0.0);
    }
    #[test]
    fn b_takes_it_away_from_everywhere_and_it_stands() {
        for (keys, touch, frames) in [
            (Keys::UP, None, 30),
            (Keys::UP, None, 60),
            (Keys::X, None, 12),
            (Keys::LEFT, None, 40),
            (Keys::A, Some((SPOT.0 - PADS * CM, SPOT.1)), 10),
            (Keys(0), Some((160.0, 60.0)), 30),
        ] {
            let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
            go(&mut t, &d, Input::default(), 2);
            go(&mut t, &d, Input { keys, touch, ..Input::default() }, frames);
            let mut n = 0;
            while !t.back() {
                go(&mut t, &d, Input { keys: Keys::B, touch, ..Input::default() }, 1);
                n += 1;
                assert!(n < 40, "{keys:?}");
            }
            assert!(t.thing.stands(t.rules()), "{keys:?} {}", t.rules().view().angle);
        }
    }
    #[test]
    fn what_lies_still_is_drawn_still() {
        let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
        for keys in [Keys::X, Keys(0), Keys::A, Keys::Y, Keys(0), Keys::UP, Keys(0), Keys::X, Keys(0)] {
            go(&mut t, &d, Input { keys, ..Input::default() }, 40);
        }
        go(&mut t, &d, Input::default(), 420);
        let was = (t.thing.rings, t.thing.surface, t.thing.give, t.thing.dip);
        for _ in 0..60 {
            go(&mut t, &d, Input::default(), 1);
            assert_eq!(was, (t.thing.rings, t.thing.surface, t.thing.give, t.thing.dip));
        }
    }
    #[test]
    fn in_a_hand_that_is_never_still_the_rings_lie_still() {
        let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
        go(&mut t, &d, Input { keys: Keys::X, ..Input::default() }, 100);
        let mut was = t.thing.rings;
        for k in 0..1500 {
            let wave = |fast: f32| sin_cos(k as f32 / 60.0 * fast).0;
            let tilt = (0.05 * wave(0.9) + 0.02 * wave(37.0), 0.4 + 0.05 * wave(0.7) + 0.02 * wave(31.0));
            go(&mut t, &d, Input { tilt, ..Input::default() }, 1);
            assert!(k < 900 || was == t.thing.rings, "{k}");
            was = t.thing.rings;
        }
    }
    #[test]
    fn a_tilted_console_leans_the_water_and_not_the_tank() {
        for right in [-0.9f32, 0.9] {
            let (mut t, d) = (Stage::<Scene>::new(), Demo::new());
            let tilt =
                Input { ground: Input::direction([right * 0.5, -0.89, 0.]), tilt: (right, 0.0), ..Input::default() };
            go(&mut t, &d, Input::default(), 60);
            for _ in 0..4 {
                go(&mut t, &d, Input { keys: Keys(Keys::A.0 | Keys::Y.0), ..tilt }, 20);
                go(&mut t, &d, tilt, 60);
            }
            go(&mut t, &d, tilt, 240);
            let v = t.rules().view();
            let mean = v.tank.ring.iter().map(|r| r.p[0] as f32 / 65536.0).sum::<f32>() / 8.0;
            assert!(mean * right.signum() > 0.9, "{right}: {mean}");
            assert_eq!(v.angle, 0.0);
            // the surface is lower on the other side, and it is still that much air
            let Some([a, b]) = t.thing.air[1].ends else { panic!() };
            let (left, on_the_right) = if a.0 < b.0 { (a, b) } else { (b, a) };
            assert!((on_the_right.1 - left.1) * right.signum() > 1.0, "{right}: {a:?} {b:?}");
            // the hand still turns the tank, no further than what hangs there holds
            go(&mut t, &d, Input { keys: if right > 0.0 { Keys::RIGHT } else { Keys::LEFT }, ..tilt }, 60);
            let v = t.rules().view();
            assert!(v.up()[1] > 0.81 && v.angle * right < 0.0, "{} {:?}", v.angle, v.up());
        }
    }
    /// Buttons, pad, tilt, a pen that leaps about, other songs, pauses
    #[test]
    fn whatever_comes_at_once_nothing_gets_out_and_it_comes_to_rest() {
        for seed in 0..12u32 {
            let (mut t, mut d, mut s) = (Stage::<Scene>::new(), Demo::new(), seed * 7919 + 7);
            let mut next = |n: u32| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 16) % n
            };
            for _ in 0..60 {
                match next(8) {
                    0 => d.state = [Playing::Yes, Playing::Paused, Playing::Nothing][next(3) as usize],
                    1 => d.at += 1,
                    2 => d.ms = next(200_000),
                    _ => {}
                }
                let keys = [Keys(0), Keys::A, Keys::Y, Keys::X, Keys::UP, Keys::LEFT, Keys::RIGHT, Keys::DOWN];
                let mut any = || next(200) as f32 / 100.0 - 1.0;
                let (tilt, pad, down) = ((any(), any()), (any().max(0.6) - 0.6, 0.0), any() < -0.4);
                let keys = keys[next(8) as usize];
                for _ in 0..3 + next(40) {
                    let touch = down.then(|| (128.0 + next(64) as f32, 90.0 + next(40) as f32));
                    go(&mut t, &d, Input { keys, tilt, pad, touch, ..Input::default() }, 1);
                    let inside = |r: &Lie| r[0].abs() < 3.1 && (-0.1..6.1).contains(&r[1]) && r[2].abs() < 1.0;
                    assert!(t.thing.rings.iter().all(inside), "{seed}: {:?}", t.thing.rings);
                }
            }
            go(&mut t, &d, Input::default(), 600);
            assert!(t.rules().rest() && t.thing.stands(t.rules()), "{seed}");
        }
    }
    #[test]
    fn no_corner_goes_into_the_mat() {
        for k in -31..=31 {
            let a = k as f32 * 0.1;
            let (s, c) = sin_cos(a);
            assert!(lifted(a) - reach(s, c) > Scene::MAT + 0.002, "{a}");
        }
    }
    #[test]
    fn the_air_stays_the_same_and_its_surface_level() {
        use ft_toys::rings::AIR;
        for k in 0..64 {
            let (s, c) = sin_cos(k as f32 * PI / 32.);
            for lean in [0., 0.5, -3., 20., -1000.] {
                let surface = Surface::at(Input::direction([s, c, lean]));
                let film = Film::new(surface);
                assert!((3..=6).contains(&film.n));
                for &[x, y, z] in &film.at[..film.n] {
                    let [a, b, d] = surface.up;
                    assert!((x * a + y * b + z * d - surface.level).abs() < 0.001);
                    assert!(x.abs() < 3.001 && y.abs() < 3.001 && z.abs() < DEEP + 0.001);
                }
                let mut size = 0.;
                for i in 0..256 {
                    let Air { round: p, n, .. } = above(surface, DEEP * ((i as f32 + 0.5) / 128. - 1.));
                    for j in 0..n {
                        let (a, b) = (p[j], p[(j + 1) % n]);
                        size += (a.0 * b.1 - b.0 * a.1) / 512.;
                    }
                }
                assert!((size - 6. * AIR).abs() < 0.08, "{surface:?}: {size}");
            }
        }
    }
}
