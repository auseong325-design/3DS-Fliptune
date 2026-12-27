// SPDX-License-Identifier: MIT
//! The rainbow spring. Rules and movement: `crates/toys/src/spring.rs`. Shapes and colours: art/spring.
//!
//! The rules know thirteen stiff bars; between every two of them lie two turns of a flat strip. Each turn is one mesh that is
//! stretched and turned into its place, so the strip goes on without a break from one end to the other.
use super::{
    dye::Dye,
    room::{self, Hold, Ink, Spring as Sway, PLASTIC, ZOOM},
    stage::{Easel, Stage, Thing, Voice},
    turn::{down_in, Solid},
    Toy,
};
use crate::{
    art::{spring as art, spring_snd as snd},
    build::Face,
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::FRAC_PI_2;
use ft_draw::{mat::sin_cos, Blend, Font, Mat, Rgba, Sprite, Tex, Upload};
use ft_toys::{
    body::Motion,
    phys::spring::{spring_ground, Spring},
    spring::{beside, Place, SpringToy, BOX, COVER},
    Event, Sound,
};

/// Measures in cm, as in art/spring/make.py
pub const COILS: usize = 24;
const OUT: f32 = 1.75;
const THICK: f32 = 0.125;
const DEEP: f32 = 4.4;
const HIGH: f32 = 2.2;
const FRONT: f32 = -2.8;
/// The ends of the strip lie on the table, the rules think of a slightly thicker one
const DOWN: f32 = -0.066;
/// How high above the mat the hands are held
const LIFT: f32 = 1.9;
/// How far they come from
const ARMS: f32 = 9.0;
/// Below that a contact of two coils is a soft one: about 11 cm in a second
const SOFT: f32 = 0.30;
/// So far its upper end goes to the side with the loudest music
const SWAYS: f32 = 0.9;
/// Where the box stands, a little turned, further away from the hands, and half of its width
const BOX_AT: [(f32, f32); 2] = [(3.3, 6.6), (6.0, 9.4)];
const BOX_TURN: f32 = 0.2;
const BOX_HALF: f32 = 1.9;
const BOX_HIGH: f32 = 3.9;
/// The card with the cover of the song stands on the other side: its foot, how it is turned and leans back, its side and the rim
/// of its paper
const CARD_AT: [(f32, f32); 2] = [(-4.3, 2.7), (-6.6, 8.0)];
const CARD_TURN: f32 = 0.24;
const CARD_TIP: f32 = 1.22;
const CARD: f32 = 3.3;
const RIM: f32 = 0.07;
/// The paper on the wall over the farthest step: how high above it, and half of its sides
const NOTE: (f32, f32, f32) = (3.45, 0.80, 0.62);
/// Points to the centimetre on the lower screen, and how far it looks down from the level
const CM: f32 = 24.5;
/// The same while it stands closed on the desk and waits for a hand
const CM_CLOSED: f32 = 28.5;
const LOWER_TIP: f32 = -FRAC_PI_2 + 0.42;
const UPPER_TIP: f32 = -0.93;
const UPPER_TURN: f32 = -0.62;

/// Most of what is seen here stands upright, turned away from the lamp: the mat and the room throw light on it
const UPRIGHT: ft_draw::Look =
    ft_draw::Look { around: [0.60, 0.60, 0.57], shine: 0.40, power: 34.0, mirror: 0.7, ..PLASTIC };
/// Bright plastic through which some light goes, with the window of the room on it
const COIL: ft_draw::Look =
    ft_draw::Look { around: [0.76, 0.75, 0.71], shine: 0.45, power: 26.0, mirror: 1.0, facing: 0.30, ..PLASTIC };
const WALL: ft_draw::Look = ft_draw::Look { around: [0.80, 0.79, 0.75], shine: 0.0, mirror: 0.0, ..PLASTIC };

/// Pitch of the meshes, and each with the side that is seen: from below, from above
const PITCH: [f32; 10] = [0.13, 0.165, 0.208, 0.262, 0.33, 0.416, 0.524, 0.66, 0.832, 1.048];
const TURNS: [[Tex; 2]; 10] = [
    [art::LOW0, art::TOP0],
    [art::LOW1, art::TOP1],
    [art::LOW2, art::TOP2],
    [art::LOW3, art::TOP3],
    [art::LOW4, art::TOP4],
    [art::LOW5, art::TOP5],
    [art::LOW6, art::TOP6],
    [art::LOW7, art::TOP7],
    [art::LOW8, art::TOP8],
    [art::LOW9, art::TOP9],
];
/// The same where the next turn is so near that it stands in the light
const NEAR: [[Tex; 2]; 4] =
    [[art::LOW0N, art::TOP0N], [art::LOW1N, art::TOP1N], [art::LOW2N, art::TOP2N], [art::LOW3N, art::TOP3N]];
/// Columns of the chest: four kinds, one to six drawers high
const COLUMNS: [[Tex; 6]; 4] = [
    [art::COL01, art::COL02, art::COL03, art::COL04, art::COL05, art::COL06],
    [art::COL11, art::COL12, art::COL13, art::COL14, art::COL15, art::COL16],
    [art::COL21, art::COL22, art::COL23, art::COL24, art::COL25, art::COL26],
    [art::COL31, art::COL32, art::COL33, art::COL34, art::COL35, art::COL36],
];

fn f(v: i32) -> f32 {
    v as f32 / 65536.0
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where the strip begins a new turn: its middle and the direction of its axis, in the upright plane of the rules
#[derive(Clone, Copy, Default)]
struct Point {
    x: f32,
    z: f32,
    turn: f32,
}
fn points(s: &Spring) -> [Point; COILS + 1] {
    let bar = |i: usize| Point { x: f(s.b[i].x), z: f(s.b[i].y), turn: f(s.b[i].a) };
    core::array::from_fn(|i| {
        let a = bar(i / 2);
        if i % 2 == 0 {
            return a;
        }
        // half way, on a curve through four bars
        let (b, before, after) = (bar(i / 2 + 1), bar((i / 2).saturating_sub(1)), bar((i / 2 + 2).min(COILS / 2)));
        let half = |a: f32, b: f32, c: f32, d: f32| (9.0 * (b + c) - a - d) / 16.0;
        Point {
            x: half(before.x, a.x, b.x, after.x),
            z: half(before.z, a.z, b.z, after.z),
            turn: (a.turn + b.turn) / 2.0,
        }
    })
}

/// Closed, `lies` of the way from standing at `x` (0) to lying on its side (1), where its last turns come apart a little
fn asleep(x: f32, lies: f32) -> [Point; COILS + 1] {
    let turn = FRAC_PI_2 * (1.0 - lies);
    let (s, c) = sin_cos(turn);
    core::array::from_fn(|i| {
        let loose = (i as f32 - 9.0).max(0.0);
        let far = 0.13 * i as f32 + 0.0095 * loose * loose * lies;
        Point {
            x: x * (1.0 - lies) - 2.7 * lies + c * far,
            z: THICK / 2.0 + (OUT - THICK / 2.0) * lies + s * far,
            turn,
        }
    })
}

/// What of one turn is needed to draw it
#[derive(Clone, Copy, Default)]
struct Turn {
    mid: [f32; 3],
    axis: [f32; 3],
    /// From its beginning to its end
    way: [f32; 3],
    lean: f32,
}
impl Turn {
    fn new(a: &Point, b: &Point) -> Turn {
        let lean = (a.turn + b.turn) / 2.0;
        let (s, c) = sin_cos(lean);
        let axis = [c, 0.0, s];
        let mut way = [b.x - a.x, 0.0, b.z - a.z];
        // never flatter than the strip is thick
        let more = (THICK - dot(way, axis)).max(0.0);
        way = [way[0] + axis[0] * more, 0.0, way[2] + axis[2] * more];
        Turn { mid: [(a.x + b.x) / 2.0, 0.0, (a.z + b.z) / 2.0], axis, way, lean }
    }
    /// How far it reaches from here to there, for a mesh with this pitch
    fn place(&self, pitch: f32, mid: [f32; 3], way: [f32; 3]) -> Mat {
        let [c, _, s] = self.axis;
        let k = 1.0 / pitch;
        Mat([[s, 0.0, way[0] * k, mid[0]], [0.0, 1.0, 0.0, mid[1]], [-c, 0.0, way[2] * k, mid[2]]])
    }
    /// Nothing can be seen between this one and that
    fn covers(&self, o: &Turn) -> bool {
        let d = [o.mid[0] - self.mid[0], 0.0, o.mid[2] - self.mid[2]];
        let up = dot(d, self.axis);
        let off = dot(d, d) - up * up;
        // two that lean differently gape at the rim
        up.abs() + OUT * (self.lean - o.lean).abs() < 0.142 && off < 0.004
    }
}

/// How the thing is held so that `focus` is in the middle of the screen, `far` away
fn hold(focus: [f32; 3], far: f32, turn: f32, tip: f32, glass: f32, eyes: f32) -> Hold {
    let [x, y, z] = (Mat::turn_x(tip) * Mat::turn_z(turn)).point(focus);
    Hold { at: [-x, -y, -z - far], turn, tip, side: 0.0, glass, eyes }
}

/// What only the eye sees: both cameras go along
pub struct Look {
    /// Middle of what is looked at, across and up, and the distance
    top: [f32; 3],
    low: [f32; 3],
    stroke: Option<Hold>,
    place: Place,
    base: i32,
    /// How far it is turned: a little behind the rules, so it starts and stops softly
    yaw: f32,
    over: f32,
    /// The farthest step that somebody has seen, and how far the paper that says so is on the wall
    best: u32,
    put: f32,
    /// 1 when it is somewhere else all at once, then down to 0
    fresh: f32,
    /// It came down on the desk, and that has not been heard yet
    lands: bool,
    begun: bool,
    dye: Dye,
    /// The card gives way to a tap. What is written on it if the song has no cover, and the size of the letters
    nod: Sway,
    dyed: bool,
    name: String,
    lines: Vec<String>,
    size: f32,
    /// In a hand that turns it the turns slide a little to where their weight goes, and hang apart: aside, back, along
    hangs: [Sway; 3],
    /// Where they are drawn to
    pull: [f32; 3],
    /// It swayed in the last step.
    sways: bool,
    /// The strip begins at the upper end
    first: bool,
    tone: f32,
}
impl Default for Look {
    fn default() -> Self {
        Look {
            top: [0.0; 3],
            low: [0.0; 3],
            stroke: None,
            place: Place::Desk,
            base: 0,
            yaw: 0.0,
            over: 0.0,
            best: 0,
            put: 0.0,
            fresh: 0.0,
            lands: false,
            begun: false,
            dye: Dye::default(),
            nod: Sway::default(),
            dyed: false,
            name: String::new(),
            lines: Vec::new(),
            size: 0.0,
            hangs: [Sway::default(); 3],
            pull: [0.0; 3],
            sways: false,
            first: true,
            tone: 1.0,
        }
    }
}
impl Look {
    /// Where the cameras want to be
    fn want(&self, r: &SpringToy) -> ([f32; 3], [f32; 3]) {
        let v = r.view();
        let s = &v.spring;
        let (mut top, mut low, mut left, mut right) = (-99.0f32, 99.0f32, 99.0f32, -99.0f32);
        for b in &s.b {
            top = top.max(f(b.y));
            low = low.min(f(b.y));
            left = left.min(f(b.x));
            right = right.max(f(b.x));
        }
        let mid = (left + right) / 2.0;
        match v.place {
            Place::Desk => {
                let high = (top - 3.2).max(0.0);
                let wide = (right - left - 1.0).max(0.0);
                // only a hand or a button makes the lower eye go back, never what the finger does then
                let closed = v.waits() && top < 3.6;
                let (z, cm) = if closed { (2.55, CM_CLOSED) } else { (2.9, CM) };
                let back = high.min(4.0) * 3.1 + (high - 4.0).max(0.0) * 1.7;
                let top = [mid * 0.55 + 1.5, 1.85 + high * 0.62, 21.5 + back + wide * 0.9];
                (top, [beside(mid), z, ZOOM[1] / cm])
            }
            Place::Stairs => {
                // what has fallen off is seen from where it stood
                let (top, low) = if v.off { (3.2, 0.0) } else { (top, low) };
                let tall = (top - low - 3.2).max(0.0);
                ([mid + 0.5, low + 1.3 + tall * 0.4, 23.5 + tall * 1.8], [mid, low + 1.9 + tall * 0.35, ZOOM[1] / CM])
            }
            Place::Palms => {
                ([0.0, LIFT + 1.2 + top * 0.36, 25.0 + (top - 3.0).max(0.0) * 1.5], [0.0, 4.5, ZOOM[1] / 20.0])
            }
        }
    }
    /// A finger on the level `y` behind the middle of the spring: across and up
    fn under(h: &Hold, p: (f32, f32), y: f32) -> (f32, f32) {
        let (sx, sy) = ((p.0 - 160.0) / ZOOM[1], (120.0 - p.1) / ZOOM[1]);
        let (s, c) = sin_cos(h.tip);
        let (ay, az) = (h.at[1] + y * c, h.at[2] + y * s);
        let z = (-sy * az - ay) / (sy * c - s);
        (-sx * (z * c + az) - h.at[0], z)
    }
    fn takes(r: &SpringToy, (x, y): (f32, f32)) -> bool {
        r.view().takes([x.clamp(-50.0, 50.0), y.clamp(-50.0, 50.0)]).is_some()
    }
    fn lift(r: &SpringToy) -> f32 {
        if r.view().place == Place::Palms {
            LIFT
        } else {
            0.0
        }
    }
    fn carton_at(r: &SpringToy) -> (f32, f32) {
        BOX_AT[(r.view().place == Place::Palms) as usize]
    }
    /// How far the stairs, or the hands with what they hold, still are from where they stop
    fn off(&self) -> f32 {
        let t = self.fresh;
        t * t * (3.0 - 2.0 * t)
    }

    /// `at`: how far it is from where the rules have it
    fn spring(&self, r: &SpringToy, e: &mut Easel, at: &Mat) {
        let v = r.view();
        let mut p = points(&v.spring);
        // in the drawer it lies on its side, and gets up on its way into the hand
        let own = if e.lower { LOWER_TIP } else { UPPER_TIP };
        let stands = sin_cos(own).1;
        let lies = ((e.unturned().direction([0.0, 0.0, 1.0])[2] - stands) / (1.0 - stands)).clamp(0.0, 1.0);
        let lies = if e.mat { 0.0 } else { lies };
        if lies > 0.0 {
            // it may be in the middle of a step when it is taken up: it draws together in the hand
            let much = (lies * 2.5).min(1.0);
            let mix = |a: f32, b: f32| a + (b - a) * much;
            let to = asleep(p[0].x, lies);
            for (p, to) in p.iter_mut().zip(to) {
                *p = Point { x: mix(p.x, to.x), z: mix(p.z, to.z), turn: mix(p.turn, to.turn) };
            }
        }
        let there = e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there);
        if there * v.sway > 0.0 {
            // the higher a turn, the further it goes with the music, and it leans that way
            let foot = p.iter().fold(f32::MAX, |a, p| a.min(p.z));
            let much = SWAYS * there * v.sway * sin_cos(v.swing).0;
            for p in &mut p {
                let high = ((p.z - foot) / 3.2).min(1.6);
                p.x += much * high * high;
                p.turn -= much * high * 2.0 / 3.2;
            }
        }
        // about its own middle, or its foot would leave the hand
        let (mid, [x, y, z]) = ((p[0].z + p[COILS].z) / 2.0, self.hangs.map(|h| h.at));
        let loose = Mat([[1.0, 0.0, x, -x * mid], [0.0, 1.0, y, -y * mid], [0.0, 0.0, 1.0 + z, -z * mid]]);
        let on = *at * loose * Mat::turn_z(0.45 * lies);
        // all its colours up
        let roll = Mat::turn_z(-1.2 * lies);
        if e.stir > 0.0 {
            // its upper end gives a little
            let first = p[0].z < p[COILS].z;
            for (i, p) in p.iter_mut().enumerate() {
                let k = if first { i } else { COILS - i } as f32 / COILS as f32;
                p.x += 0.22 * e.stir * k * k;
            }
        }
        let turns: [Turn; COILS] = core::array::from_fn(|i| Turn::new(&p[i], &p[i + 1]));
        // the dye runs down from above
        let skin = |i: usize| self.dye.skin(if self.first { i } else { COILS - 1 - i }, art::WHEEL);
        e.look(COIL);
        let eye = e.eye.before(&on);
        let faces = |mid: [f32; 3], out: [f32; 3]| dot(eye.point(mid), eye.direction(out)) < 0.0;
        for (i, t) in turns.iter().enumerate() {
            let above = faces(t.mid, t.axis);
            let pitch = libm::sqrtf(dot(t.way, t.way));
            // the next larger one from half way on
            let k = PITCH.iter().skip(1).filter(|&&p| pitch > p * 0.89).count();
            let next = if above { i + 1 } else { i.wrapping_sub(1) };
            let mesh = match (turns.get(next), NEAR.get(k)) {
                (Some(o), _) if k == 0 && t.covers(o) => art::MID,
                (Some(_), Some(near)) => near[above as usize],
                _ => TURNS[k][above as usize],
            };
            e.mesh(mesh, skin(i), &(on * t.place(PITCH[k], t.mid, t.way) * roll));
        }
        for (mesh, k, i, out) in [(art::CUT0, 0, 0, 1.0), (art::CUT1, COILS, COILS - 1, -1.0)] {
            let (p, t) = (&p[k], &turns[i]);
            let (s, c) = sin_cos(p.turn);
            let mid = [p.x, 0.0, p.z];
            if faces([p.x, OUT, p.z], [s * out, 0.0, -c * out]) {
                e.mesh(mesh, skin(i), &(on * Turn { axis: [c, 0.0, s], ..*t }.place(1.0, mid, [c, 0.0, s]) * roll));
            }
        }
    }
    /// Softer and further away the higher a part is
    fn shadows(&self, r: &SpringToy, e: &mut Easel, at: [f32; 2], up: f32) {
        let b = &r.view().spring.b;
        for i in [0, 4, 8, 12] {
            let (x, z) = (f(b[i].x), f(b[i].y) + up);
            let high = (z - 0.13).max(0.0);
            let dark = if high < 0.3 { 0.56 } else { 0.35 / (1.0 + high * 0.28) };
            e.shadow(
                &art::DISC,
                (OUT + 1.2, OUT + 1.2),
                &Mat::moved(x + at[0], at[1], high),
                0.004 + i as f32 * 0.0004,
                high,
                dark,
            );
        }
    }
    fn carton(&self, r: &SpringToy, e: &mut Easel) {
        let (x, y) = Look::carton_at(r);
        let at = Mat::moved(x, y, 0.0) * Mat::turn_z(BOX_TURN);
        e.shadow(&art::BOX_SHADE, (BOX_HALF + 1.6, BOX_HALF + 1.6), &at, 0.002, 0.0, 0.5);
        e.shadow(&art::BOX_SHADE, (BOX_HALF + 1.6, BOX_HALF + 1.6), &at, 0.003, 1.4, 0.3);
        e.look(UPRIGHT);
        e.mesh(art::BOX, art::ATLAS, &at);
    }
    fn card_at(r: &SpringToy) -> Mat {
        let (x, y) = CARD_AT[(r.view().place == Place::Palms) as usize];
        Mat::moved(x, y, 0.0) * Mat::turn_z(CARD_TURN)
    }
    /// The cover of the song on a folded card, whose colours the spring takes. A song without one has its name there.
    fn card(&mut self, r: &SpringToy, e: &mut Easel) {
        let Some(face) = Face::of(&e.m.model.now(), e.m) else { return };
        let foot = Look::card_at(r);
        let lies = foot * Mat::moved(0.0, 0.55, 0.0);
        e.shadow(&art::BOX_SHADE, (CARD / 2.0 + 1.0, 1.6), &lies, 0.002, 0.0, 0.5);
        let at = foot * Mat::turn_x(CARD_TIP - 0.5 * self.nod.at);
        let on = e.eye.before(&at);
        let (half, plain) = (CARD / 2.0, Sprite { tex: Tex::NONE, x: 0, y: 0, w: 0, h: 0, scale: 1 });
        let mut sheet =
            |s: &Sprite, b: Blend, c: Rgba, n: (usize, usize), (x0, x1): (f32, f32), (y0, y1): (f32, f32)| {
                let at = |x: f32, y: f32| [x0 + (x1 - x0) * x, y1 + (y0 - y1) * y, 0.0];
                room::sheet(e.l, &e.eye, &on, s, (0.0, 1.0), n, b, c, &at);
            };
        let (paper, inner) = (Rgba::hex(0xE9E2D0), (RIM - half, half - RIM));
        for (x, y) in [
            ((-half, inner.0), (0.0, CARD)),
            ((inner.1, half), (0.0, CARD)),
            (inner, (0.0, RIM)),
            (inner, (CARD - RIM, CARD)),
        ] {
            sheet(&plain, Blend::Alpha, paper, (1, 1), x, y);
        }
        let high = (RIM, CARD - RIM);
        if let Some((tex, uv)) = face.whole() {
            let side = uv[3].0 as u16;
            let light = Rgba([240, 240, 236, 255]);
            return sheet(&Sprite { tex, w: side, h: side, ..plain }, Blend::Solid, light, (2, 3), inner, high);
        }
        let paper = face.papers()[0];
        sheet(&plain, Blend::Alpha, paper, (1, 1), inner, high);
        let name = room::song(e.m.model);
        if name != self.name || self.size == 0.0 {
            self.name = name.into();
            (self.lines, self.size) = room::lines(e.t, name, (CARD - 0.4) * CM);
        }
        let mut ink = Ink { font: Font::Pen, color: room::pen(paper), size: self.size, cm: CM, face: 0.0, seed: 0.4 };
        for (i, s) in self.lines.iter().enumerate() {
            let wide = e.t.width(Font::Pen, s) as f32 * self.size;
            let up = 24.0 * self.size * ((self.lines.len() - 1) as f32 / 2.0 - i as f32);
            e.write(&ink, &at, s, -wide / 2.0, CARD * CM / 2.0 + up - 6.0 * self.size);
            ink.seed += 1.1;
        }
    }
    /// Where it is played with. That stays when the hand takes it up: `there` is how much of the way from the drawer it has come.
    fn around(&mut self, r: &SpringToy, e: &mut Easel, there: f32) {
        match r.view().place {
            Place::Desk => {
                self.card(r, e);
                self.carton(r, e);
            }
            Place::Stairs => self.stairs(r, e, there),
            Place::Palms => {
                self.card(r, e);
                self.carton(r, e);
                // empty hands go back the way they came
                self.palms(r, e, -ARMS * (self.off() + 1.0 - there));
            }
        }
    }
    fn stairs(&self, r: &SpringToy, e: &mut Easel, there: f32) {
        let v = r.view();
        // the chest and the wall hide the mat everywhere
        e.l.clear(room::GROUND);
        e.l.camera(e.eye.cam);
        let left = f(v.spring.left);
        e.look(WALL);
        let (x, z) = if e.lower { (self.low[0], self.low[1]) } else { (self.top[0], self.top[1]) };
        let whole = |v: f32, by: f32| libm::floorf(v / by + 0.5) * by;
        e.mesh(art::WALL, art::PAPER, &Mat::moved(left + whole(x, HIGH), 0.0, whole(z, HIGH)));
        self.farthest(v.base, left, e);
        e.look(UPRIGHT);
        let wide = if e.lower { 320.0 } else { 400.0 };
        let on = e.eye.before(&Mat::ONE);
        let picture = [(0.0, 0.0), (wide, 0.0), (wide, 240.0), (0.0, 240.0)];
        let sees = |corners: [[f32; 3]; 4]| {
            meet(
                &picture,
                &corners.map(|p| {
                    let (x, y, _) = e.eye.spot(&on, p);
                    (x, y)
                }),
            )
        };
        // looked at from the side, the picture reaches one farther up
        let first = libm::floorf((x - left) / DEEP) as i32 - 4;
        let mut columns = [(0, 0.0, 0.0, 0); 16];
        let mut n = 0;
        for k in first..first + 8 {
            let (x, top) = (left + k as f32 * DEEP, -k as f32 * HIGH);
            // with what stands out of it: the board, the frame, the knob
            let row = |z: f32| {
                let (l, r, up, down) = (x - 0.4, x + DEEP + 0.4, z + 0.4, z - HIGH - 0.4);
                [[l, FRONT, up], [r, FRONT, up], [r, FRONT, down], [l, FRONT, down]]
            };
            // the board above, and the side of the step below its far edge
            let (over, under) = (top, top - HIGH);
            let board = [
                [x - 0.2, FRONT - 0.2, over],
                [x + DEEP + 0.4, FRONT - 0.2, over],
                [x + DEEP + 0.4, -FRONT, over],
                [x - 0.2, -FRONT, over],
            ];
            let side = [
                [x + DEEP, FRONT, over],
                [x + DEEP, FRONT, under],
                [x + DEEP, -FRONT, under],
                [x + DEEP, -FRONT, over],
            ];
            // only the drawers that reach into the picture
            let mut seen = (0..12).filter(|&i| sees(row(top - i as f32 * HIGH)));
            let (from, to) = match (sees(board) || sees(side), seen.next(), seen.next_back()) {
                (true, a, b) => (0, b.or(a).unwrap_or(0) + 1),
                // each piece begins with a board: then that has to lie outside
                (_, Some(a), b) => ((a - 1).max(0), b.unwrap_or(a) + 1),
                _ => continue,
            };
            for from in (from..to).step_by(6) {
                if n < columns.len() {
                    // the drawers of a piece begin with another one for each kind: they stay where they are wherever it begins
                    let kind = (k + v.base - from).rem_euclid(4) as usize;
                    columns[n] = (kind, x, top - from as f32 * HIGH, (to - from).min(6) as usize);
                    n += 1;
                }
            }
        }
        for &(kind, x, z, rows) in &columns[..n] {
            e.mesh(COLUMNS[kind][rows - 1], art::ATLAS, &Mat::moved(x, 0.0, z));
        }
        for i in [0, 6, 12] {
            let b = &v.spring.b[i];
            let ground = f(spring_ground(&v.spring, b.x));
            let high = f(b.y) - ground - 0.13;
            let step = libm::floorf((f(b.x) - left) / DEEP);
            // only as far as the board goes
            let room = left + (step + 1.0) * DEEP - f(b.x) - OUT - 0.1;
            if high < 2.0 && room > -0.6 {
                lie(
                    e,
                    &art::TIGHT,
                    OUT + 0.35,
                    (f(b.x) + room.min(0.1), ground + 0.004),
                    0.55 * there * there / (1.0 + high.max(0.0) * 1.2),
                );
            }
        }
    }
    /// A paper on the wall over the step that is the farthest so far, with its number. `left`: where the step begins that it stands on
    fn farthest(&self, base: i32, left: f32, e: &mut Easel) {
        let k = self.best as i64 - base as i64;
        if self.best == 0 || !(-4..=4).contains(&k) {
            return;
        }
        let (up, half, high) = NOTE;
        let at = Mat::moved(left + (k as f32 + 0.5) * DEEP, -FRONT - 0.02, up - k as f32 * HIGH)
            * Mat::turn_x(FRAC_PI_2)
            * Mat::turn_z(-0.05);
        let on = e.eye.before(&at);
        let size = room::smooth(self.put);
        let mut put = |(x, y): (f32, f32), c: Rgba| {
            let plain = Sprite { tex: Tex::NONE, x: 0, y: 0, w: 0, h: 0, scale: 1 };
            room::sheet(e.l, &e.eye, &on, &plain, (0.0, 1.0), (1, 1), Blend::Alpha, c, &|u, v| {
                [x + half * size * (2.0 * u - 1.0), y + high * size * (1.0 - 2.0 * v), 0.0]
            });
        };
        put((0.06, -0.09), Rgba([60, 40, 24, 70]));
        put((0.0, 0.0), Rgba::hex(0xF6E7A6));
        if self.put < 1.0 {
            return;
        }
        let s = alloc::format!("{}", self.best);
        let ink = Ink { font: Font::Pen, color: Rgba::hex(0x3A4A86), size: 1.0, cm: CM, face: 0.0, seed: 0.3 };
        let wide = e.t.width(Font::Pen, &s) as f32;
        let size = (1.5 * half * CM / wide.max(1.0)).min(1.7);
        e.write(&Ink { size, ..ink }, &at, &s, -wide * size / 2.0, -6.0 * size);
    }
    fn palms(&self, r: &SpringToy, e: &mut Easel, away: f32) {
        let s = &r.view().spring;
        e.look(UPRIGHT);
        for (k, mesh) in [art::LEFT, art::RIGHT].into_iter().enumerate() {
            let h = &s.hand[k];
            let turn = 0.16 * (1.0 - 2.0 * k as f32);
            let at = Mat::moved(f(h.x), away, f(h.y) + LIFT - 0.13) * Mat::turn_z(-turn);
            e.mesh(mesh, art::ATLAS, &at);
        }
    }
}
/// Whether two areas share a point. Corners are one after the other around them; they do not when one lies beyond an edge of the other.
fn meet(a: &[(f32, f32); 4], b: &[(f32, f32); 4]) -> bool {
    let apart = |a: &[(f32, f32); 4], b: &[(f32, f32); 4]| {
        (0..4).any(|i| {
            let (o, p, inside) = (a[i], a[(i + 1) % 4], a[(i + 2) % 4]);
            let side = |q: (f32, f32)| (p.0 - o.0) * (q.1 - o.1) - (p.1 - o.1) * (q.0 - o.0);
            b.iter().all(|q| side(*q) * side(inside) < 0.0)
        })
    };
    !apart(a, b) && !apart(b, a)
}
/// A soft round shadow of this size on a board
fn lie(e: &mut Easel, s: &Sprite, half: f32, (x, z): (f32, f32), dark: f32) {
    let c = Rgba([26, 14, 10, (dark * 255.0) as u8]);
    let on = e.eye.before(&Mat::ONE);
    room::sheet(e.l, &e.eye, &on, s, (0.0, 1.0), (3, 3), Blend::Alpha, c, &|u, v| {
        [x + half * (2.0 * u - 1.0), half * (1.0 - 2.0 * v), z]
    });
}

impl Thing for Look {
    type Rules = SpringToy;
    const NUMBER: u8 = super::SPRING;
    const GROUP: u16 = crate::art::SPRING;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = (160.0, 190.0);
    const FACE: f32 = 0.0;
    const MAT: f32 = 0.0;
    /// The first part of a clack is all that is heard of it when others follow
    const LONG: u64 = 45;

    fn upper(&self, r: &SpringToy) -> Hold {
        let v = r.view();
        let ([x, z, far], _) = if self.begun { (self.top, self.low) } else { self.want(r) };
        let z = z + if v.place == Place::Stairs { self.off() * 5.0 } else { 0.0 };
        let (yaw, over) = if self.begun { (self.yaw, self.over) } else { (v.yaw, v.over) };
        hold([x, 0.0, z], far, UPPER_TURN + yaw, UPPER_TIP + over, far - 0.6, 1.3)
    }
    fn lower(&self, r: &SpringToy) -> Hold {
        let v = r.view();
        let (_, [x, z, far]) = if self.begun { (self.top, self.low) } else { self.want(r) };
        let z = z + if v.place == Place::Stairs { self.off() * 5.0 } else { 0.0 };
        hold([x, 0.0, z], far, 0.0, LOWER_TIP, far, 0.0)
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("끝을 잡고 옆으로 던지면 넘어간다", "Take one end and swing it over to the side"),
            w.tr("상자를 톡 하면 계단으로, 또 양손으로", "Tap the box: to the stairs, then into two hands"),
            w.tr("앨범 표지를 톡 하면 그 색으로 물든다", "Tap the cover: the spring takes its colors"),
        ]
        .into()
    }
    fn swung(&mut self, _r: &mut SpringToy, by: &Motion) {
        let [x, y, z] = down_in(by, LOWER_TIP);
        // hanging from its foot it opens most
        self.pull = [0.16 * x, 0.16 * y, 0.10 * (1.0 + z)];
    }
    /// Standing on the desk it can be turned with all its coils together, or as the bow that it is.
    fn solid(&self, r: &SpringToy) -> Option<Solid> {
        let v = r.view();
        if v.place != Place::Desk || !v.waits() {
            return None;
        }
        let mut box_ = [[f32::MAX, f32::MIN]; 2];
        for (b, (c, s)) in v.spring.b.iter().zip(v.spring.c.iter().zip(&v.spring.s)) {
            for (span, at, wide) in [(0, b.x, s), (1, b.y, c)] {
                let (at, wide) = (f(at), OUT * f(*wide).abs());
                box_[span] = [box_[span][0].min(at - wide), box_[span][1].max(at + wide)];
            }
        }
        let [[left, right], [low, high]] = box_;
        Some(Solid {
            middle: [(left + right) / 2.0, 0.0, (low + high) / 2.0],
            half: [(right - left) / 2.0, OUT, (high - low) / 2.0],
        })
    }
    fn place(&self, r: &SpringToy, p: (f32, f32)) -> (f32, f32) {
        if let Some(h) = self.stroke {
            return Look::under(&h, p, 0.0);
        }
        let h = self.lower(r);
        let (x, z) = Look::under(&h, p, 0.0);
        let at = (x, z - Look::lift(r));
        let v = r.view();
        // beside the box less is meant for the spring than elsewhere: only what covers it
        let covers = |i: usize| {
            let b = &v.spring;
            let (x, y, c, s) = (at.0 - f(b.b[i].x), at.1 - f(b.b[i].y), f(b.c[i]), f(b.s[i]));
            (x * c + y * s).abs() < 0.35 && (y * c - x * s).abs() < OUT + 0.25
        };
        if !v.free() || (0..=COILS / 2).any(covers) || v.place != Place::Desk && Look::takes(r, at) {
            return at;
        }
        if v.place == Place::Stairs {
            // the drawers, below the edge of the board above them
            let (x, z) = Look::under(&h, p, FRONT - 0.14);
            let ground = f(spring_ground(&v.spring, (x.clamp(-50.0, 50.0) * 65536.0) as i32));
            if v.waits() && z < ground - 0.3 {
                return (BOX[0], BOX[1]);
            }
        } else {
            let at = Look::carton_at(r);
            let (x, z) = Look::under(&h, p, at.1 - BOX_HALF);
            if (x - at.0).abs() < BOX_HALF + 0.3 && (-0.2..BOX_HIGH + 0.9).contains(&z) {
                return (BOX[0], BOX[1]);
            }
            let at = Look::card_at(r).point([0.0; 3]);
            let (x, z) = Look::under(&h, p, at[1]);
            if (x - at[0]).abs() < CARD / 2.0 + 0.3 && (-0.6..CARD + 0.4).contains(&z) {
                return (COVER[0], COVER[1]);
            }
        }
        at
    }
    fn has(&self, r: &SpringToy, (x, y): (f32, f32)) -> bool {
        // on the stairs and in the hands it cannot be turned round: there a finger beside it turns the view
        let v = r.view();
        v.place != Place::Desk || [BOX, COVER].contains(&[x, y]) || Look::takes(r, (x, y))
    }
    fn shut(&mut self, r: &mut SpringToy) {
        r.touch(ft_toys::Touch::Cancel);
        r.keys(0);
        r.pad(0., 0.);
        self.stroke = None;
    }
    fn feed(&mut self, r: &mut SpringToy, m: &Moment) {
        self.dye.feed(r.view().dyed, &m.model.now(), m.model.picture(), m.dt);
    }
    fn uploads(&mut self, _r: &SpringToy, gone: bool, out: &mut Vec<Upload>) {
        self.dye.uploads(gone, out);
    }
    fn step(&mut self, r: &SpringToy) -> bool {
        let v = r.view();
        if !self.dye.runs() {
            self.first = v.spring.b[0].y > v.spring.b[12].y;
        }
        let dyes = self.dye.step();
        if r.view().dyed != self.dyed {
            self.dyed = r.view().dyed;
            self.nod.v = 5.0;
        }
        let nod = self.nod;
        self.nod.step(0.0, 420.0, 22.0);
        let sways = v.sway > 0.0 || self.sways;
        self.sways = v.sway > 0.0;
        let hangs = self.hangs;
        for (h, to) in self.hangs.iter_mut().zip(self.pull) {
            h.step(to, 260.0, 7.0);
        }
        // A moving camera must never supply the motion of a pen. Save its pose before rebasing.
        if v.place == Place::Stairs && r.tracking() {
            if self.stroke.is_none() {
                self.stroke = Some(self.lower(r));
            }
        } else {
            self.stroke = None;
        }
        let (mut top, mut low) = (self.top, self.low);
        if !self.begun || v.place != self.place {
            self.fresh = if self.begun { 1.0 } else { 0.0 };
            (self.begun, self.place, self.base) = (true, v.place, v.base);
            (self.yaw, self.over, self.best, self.put) = (v.yaw, v.over, v.best, 1.0);
            self.lands = false;
            (top, low) = self.want(r);
        }
        // one step further down everything is where it was before
        let n = (v.base - self.base) as f32;
        self.base = v.base;
        top = [top[0] - n * DEEP, top[1] + n * HIGH, top[2]];
        low = [low[0] - n * DEEP, low[1] + n * HIGH, low[2]];
        let (goal_top, goal_low) = self.want(r);
        let near = |a: &mut f32, b: f32, k: f32| *a = if (b - *a).abs() < 0.004 { b } else { *a + (b - *a) * k };
        for k in 0..3 {
            near(&mut top[k], goal_top[k], 0.07);
        }
        // what a hand holds stays under the finger: on the desk the eye only goes back to where it sees all of it
        let held = v.spring.hand[0].on && v.place != Place::Palms;
        // it opens fast
        let soft = if goal_low[2] > low[2] { 0.16 } else { 0.08 };
        for k in 0..3 {
            if !held || k > 0 && v.place == Place::Desk {
                near(&mut low[k], goal_low[k], soft);
            }
        }
        let was = (self.yaw, self.over, self.put);
        near(&mut self.yaw, v.yaw, 0.2);
        near(&mut self.over, v.over, 0.2);
        // it went farther than ever: when it stands, the paper moves to that step
        if v.best != self.best && v.waits() {
            (self.best, self.put) = (v.best, 0.0);
        }
        self.put = (self.put + 0.1).min(1.0);
        let looks = was != (self.yaw, self.over, self.put);
        // it falls as far as things do in that time
        let (was, time) = (self.fresh, if v.place == Place::Desk { 10.0 } else { 26.0 });
        self.fresh = (self.fresh - 1.0 / time).max(0.0);
        self.lands |= was > 0.0 && self.fresh == 0.0 && v.place == Place::Desk;
        let moves = n != 0.0
            || (top, low) != (self.top, self.low)
            || self.fresh > 0.0
            || looks
            || dyes
            || sways
            || hangs != self.hangs
            || nod != self.nod;
        (self.top, self.low) = (top, low);
        moves
    }
    fn after(&mut self, _r: &SpringToy) -> Option<Voice> {
        self.tone = 1.0;
        core::mem::take(&mut self.lands).then_some(Voice { takes: &snd::FALL, loud: 0.4, vary: 0.05 })
    }
    fn pitch(&self) -> f32 {
        self.tone
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        // no two coils sound the same
        self.tone = if e.sound == Sound::Clack { 0.90 + 0.018 * e.part as f32 } else { 1.0 };
        let (takes, loud, vary): (&'static [u16], f32, f32) = match e.sound {
            // coils that only lay themselves down on each other tick, others clack
            Sound::Clack if e.hard < SOFT => (&snd::TICK, 0.6, 0.06),
            Sound::Clack => (&snd::CLACK, 0.42, 0.06),
            Sound::Fall => (&snd::FALL, 0.6, 0.05),
            Sound::Step => (&snd::STEP, 0.6, 0.05),
            Sound::Tap | Sound::Release => (&snd::TAP, 0.4, 0.07),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn draw(&mut self, r: &SpringToy, e: &mut Easel) {
        let place = r.view().place;
        let there = e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there);
        let at = match place {
            Place::Desk => [0.0, 2.4 * (1.0 - (1.0 - self.fresh) * (1.0 - self.fresh))],
            Place::Stairs => [0.0, 0.0],
            // they come in together from where the arms are
            Place::Palms => [-ARMS * self.off(), Look::lift(r)],
        };
        let (away, up) = (at[0] * there, DOWN + at[1] * there);
        if place != Place::Stairs {
            self.shadows(r, e, [0.0, away], up);
        }
        if e.mat {
            self.around(r, e, there);
        } else if let Some(mut mat) = e.below() {
            self.around(r, &mut mat, there);
        }
        self.spring(r, e, &Mat::moved(0.0, away, up));
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Look>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ft_toys::{Touch, Tune, A, DOWN, X};

    fn after(keys: u16, steps: u32, r: &mut SpringToy, look: &mut Look) -> bool {
        r.keys(keys);
        (0..steps).fold(false, |_, i| {
            if i == 2 {
                r.keys(0);
            }
            r.step(&Tune::default());
            look.step(r) || !r.rest()
        })
    }
    fn stairs() -> (Stage<Look>, crate::demo::Demo) {
        let mut d = crate::demo::Demo::new();
        d.state = crate::model::Playing::Paused;
        let mut s = Stage::new();
        pen(&mut s, &d, crate::Keys(0), None, 1);
        pen(&mut s, &d, crate::Keys::X, None, 1);
        pen(&mut s, &d, crate::Keys(0), None, 55);
        (s, d)
    }

    fn pen(s: &mut Stage<Look>, d: &crate::demo::Demo, keys: crate::Keys, touch: Option<(f32, f32)>, n: u64) {
        let m = Moment { model: d, dt: 1. / 60., time: 0., tilt: (0., 0.), depth: 0. };
        for now in 0..n {
            s.step(&m, &crate::Input { now: now * 17, dt: 17, keys, touch, ..Default::default() }, &mut Vec::new());
        }
    }

    fn swing(hold: u64) -> (Stage<Look>, crate::demo::Demo) {
        let (mut s, d) = stairs();
        // The two legs of a 580 ms stroke on the lower screen.
        let points = [(150., 90.), (194., 38.), (271., 125.)];
        for n in 0..=35 {
            let j = usize::from(n >= 18);
            let t = n as f32 * 2. / 35. - j as f32;
            let ((x, y), (u, v)) = (points[j], points[j + 1]);
            let p = (libm::roundf(x + (u - x) * t), libm::roundf(y + (v - y) * t));
            pen(&mut s, &d, crate::Keys(0), Some(p), 1);
        }
        pen(&mut s, &d, crate::Keys(0), Some(points[2]), hold);
        pen(&mut s, &d, crate::Keys(0), None, 120);
        (s, d)
    }

    #[test]
    fn swing_an_end_over_the_stairs() {
        let (mut s, d) = swing(0);
        let at = s.rules().view().base;
        assert!(at >= 3 && s.rules().view().spring.steps > 0);
        pen(&mut s, &d, crate::Keys::Y, None, 1);
        pen(&mut s, &d, crate::Keys(0), None, 120);
        assert!(s.rules().rest() && s.rules().view().base <= at + 1);
        let (placed, _) = swing(30);
        assert!(placed.rules().view().waits() && placed.rules().view().base <= 1);
    }

    #[test]
    fn landing_does_not_drag_a_pen_by_a_whole_step() {
        use crate::Keys;
        let (mut s, d) = stairs();
        pen(&mut s, &d, Keys::A, None, 1);
        pen(&mut s, &d, Keys(0), None, 24);
        assert_eq!(s.rules().view().base, 0);
        pen(&mut s, &d, Keys(0), Some((130., 150.)), 1);
        assert_eq!(s.rules().view().base, 1);
        pen(&mut s, &d, Keys(0), Some((131., 150.)), 12);
        assert!(s.rules().view().free() && s.rules().view().spring.steps > 0);
    }

    #[test]
    fn a_throw_downstairs_then_a_pen_beside_the_stack() {
        let (mut s, d) = stairs();
        let go = |s: &mut Stage<Look>, p, n| pen(s, &d, crate::Keys(0), p, n);
        go(&mut s, Some((160., 125.)), 1);
        // seen twice: a single reading far away is one that the glass makes up
        go(&mut s, Some((195., 55.)), 2);
        go(&mut s, None, 257);
        let v = s.rules().view();
        assert!(s.rules().rest() && v.base > 1);
        let before = v.spring.b;
        for x in [90., 94., 165.] {
            go(&mut s, Some((x, 100.)), 5);
            assert!(s.rules().view().free());
            assert_eq!(s.rules().view().spring.b, before);
        }
        go(&mut s, None, 60);
        assert!(s.rules().view().yaw > 0.);
        go(&mut s, Some((160., 100.)), 1);
        go(&mut s, Some((164., 100.)), 30);
        let v = s.rules().view();
        assert!(!v.free() && f(v.spring.hand[0].y) < 3.5);
        s.hand_in(&mut Vec::new());
        go(&mut s, Some((160., 50.)), 1);
        assert!(s.rules().view().free());
        go(&mut s, None, 120);
        assert!(s.rules().rest());
    }

    #[test]
    fn a_finger_is_where_the_eye_sees_it() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        for place in [Place::Desk, Place::Stairs, Place::Palms] {
            after(0, 200, &mut r, &mut look);
            assert_eq!(r.view().place, place);
            let eye = room::lower(&look.lower(&r));
            let up = Look::lift(&r);
            for i in [0, 5, 12] {
                let b = r.view().spring.b[i];
                let (x, y, _) = eye.spot(&eye.before(&Mat::ONE), [f(b.x), 0.0, f(b.y) + up]);
                let at = look.place(&r, (x, y));
                assert!((at.0 - f(b.x)).abs() < 0.01 && (at.1 - f(b.y)).abs() < 0.01, "{place:?} {i} {at:?}");
                assert!(look.has(&r, at));
            }
            after(X, 3, &mut r, &mut look);
        }
    }
    #[test]
    fn it_sways_with_the_music_and_stands_still_without() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(0, 200, &mut r, &mut look);
        assert!(r.rest() && !after(0, 1, &mut r, &mut look));
        let loud = Tune { playing: true, level: 0.8, beat: 0.6, ..Tune::default() };
        for place in [Place::Desk, Place::Stairs, Place::Palms] {
            let (mut most, mut moved) = (0.0f32, 0);
            for _ in 0..300 {
                r.step(&loud);
                moved += look.step(&r) as u32;
                most = most.max(r.view().sway);
            }
            // two hands hold it still
            assert_eq!((most > 0.35, moved > 290), (place != Place::Palms, place != Place::Palms), "{place:?} {most}");
            assert_eq!(r.view().place, place);
            assert!(!after(0, 400, &mut r, &mut look) && r.view().sway == 0.0, "{place:?}");
            after(X, 200, &mut r, &mut look);
        }
    }
    #[test]
    fn beside_the_stairs_and_the_hands_a_finger_turns_the_view() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        for _ in 0..2 {
            after(X, 200, &mut r, &mut look);
            let (spot, was) = ((12.0, 40.0), r.view().yaw);
            let at = look.place(&r, spot);
            assert!(look.has(&r, at) && !Look::takes(&r, at) && at.0 < 90.0, "{at:?}");
            r.touch(Touch::Down(at.0, at.1));
            for i in 0..40 {
                let at = look.place(&r, (spot.0 + 3.0 * i as f32, spot.1));
                r.touch(Touch::Move(at.0, at.1));
                after(0, 1, &mut r, &mut look);
            }
            r.touch(Touch::Up);
            after(0, 60, &mut r, &mut look);
            assert!(r.view().yaw > was + 0.3 && look.yaw == r.view().yaw && r.view().free(), "{}", r.view().yaw);
        }
    }
    #[test]
    fn the_paper_on_the_wall_is_put_over_the_farthest_step_when_the_spring_stands() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(X, 200, &mut r, &mut look);
        assert_eq!((look.best, r.view().best), (0, 0));
        after(A, 1, &mut r, &mut look);
        let mut early = 0;
        while !r.view().waits() || r.view().best == 0 {
            after(0, 1, &mut r, &mut look);
            early += (!r.view().waits() && look.best > 0) as u32;
        }
        assert_eq!(early, 0, "it stays where it is as long as the spring walks");
        after(0, 60, &mut r, &mut look);
        assert_eq!((look.best, look.put), (8, 1.0));
        assert_eq!(r.view().base as u32, r.view().best, "it stands there");
    }
    /// However it is looked at on the stairs, standing or walking: a picture costs no more than it may, and the chest fills it.
    #[test]
    fn from_every_side_the_stairs_fill_the_picture_and_cost_no_more_than_they_may() {
        let file =
            |name: &str| std::fs::read(std::format!("{}/../../assets/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let mut chip = ft_soft::Chip::new();
        let (group, also) = crate::toy::groups(Look::NUMBER).unwrap();
        for g in also.iter().copied().chain([group]) {
            let name = std::format!("{}.ftg", crate::art::GROUPS[g as usize]);
            chip.load(g, &ft_draw::Group::parse(file(&name)).unwrap());
        }
        let mut letters = ft_draw::Type::new();
        for (font, name) in [(Font::Pen, "pen"), (Font::Body, "body"), (Font::Small, "small")] {
            letters.add(font, file(&std::format!("fonts/{name}.ftf"))).unwrap();
        }
        let demo = crate::demo::Demo::new();
        let m = Moment { model: &demo, dt: 0.017, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(X, 200, &mut r, &mut look);
        let mut bad = Vec::new();
        for walks in 0..40 {
            for yaw in [-0.05, 0.0, 0.1, 0.3, 0.45] {
                for over in [-0.22, -0.1, 0.0] {
                    (look.yaw, look.over) = (yaw, over);
                    let eye = room::upper(&look.upper(&r));
                    let mut l = ft_draw::List::default();
                    look.draw(
                        &r,
                        &mut Easel {
                            l: &mut l,
                            t: &mut letters,
                            m: &m,
                            eye,
                            lower: false,
                            mat: true,
                            ground: None,
                            stir: 0.0,
                        },
                    );
                    let load = chip.count(&l);
                    // a few points of the wallpaper have that colour too
                    let bare = if walks % 10 == 0 {
                        let g = room::GROUND.0;
                        chip.draw(&l, 400, 240, 0.0).rgb.chunks(3).filter(|p| p[..] == g[..3]).count()
                    } else {
                        0
                    };
                    if load.triangles > 3500 || load.orders > 45 || load.points > 288_000 || bare > 8 {
                        bad.push((walks, yaw, over, load.triangles, load.orders, load.points / 960, bare));
                    }
                }
            }
            after(A, 7, &mut r, &mut look);
        }
        assert!(bad.is_empty(), "{} {bad:#?}", bad.len());
    }
    #[test]
    fn the_box_changes_the_place_and_only_when_tapped() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(0, 60, &mut r, &mut look);
        let p = (245.0, 95.0);
        let at = look.place(&r, p);
        assert_eq!(at, (BOX[0], BOX[1]));
        for (off, place) in [((60.0, 40.0), Place::Desk), (p, Place::Stairs)] {
            let off = look.place(&r, off);
            r.touch(Touch::Down(at.0, at.1));
            after(0, 2, &mut r, &mut look);
            r.touch(Touch::Move(off.0, off.1));
            after(0, 2, &mut r, &mut look);
            r.touch(Touch::Up);
            after(0, 2, &mut r, &mut look);
            assert_eq!(r.view().place, place);
        }
    }
    #[test]
    fn a_tap_on_the_cover_dyes_it_and_another_one_takes_the_colour_out() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(0, 200, &mut r, &mut look);
        for (place, p) in [(Place::Desk, (45.0, 110.0)), (Place::Palms, (35.0, 95.0))] {
            while r.view().place != place {
                after(X, 200, &mut r, &mut look);
            }
            let at = look.place(&r, p);
            assert_eq!(at, (COVER[0], COVER[1]), "{place:?}");
            assert!(look.has(&r, at));
            for dyed in [true, false] {
                r.touch(Touch::Down(at.0, at.1));
                after(0, 3, &mut r, &mut look);
                r.touch(Touch::Up);
                after(0, 3, &mut r, &mut look);
                assert!(r.view().dyed == dyed && r.view().place == place && r.view().waits());
                assert!(!after(0, 400, &mut r, &mut look), "it sleeps again");
            }
        }
    }
    #[test]
    fn the_strip_goes_on_without_a_break_and_everything_comes_to_rest() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        for keys in [A, X, A, DOWN, X, A, X] {
            for i in 0..1500 {
                after(if i == 0 { keys } else { 0 }, 1, &mut r, &mut look);
                let p = points(&r.view().spring);
                let end = |t: &Turn, w: f32| [0, 2].map(|k| t.mid[k] + t.way[k] * w);
                for k in 1..COILS {
                    let (a, b) = (end(&Turn::new(&p[k - 1], &p[k]), 0.5), end(&Turn::new(&p[k], &p[k + 1]), -0.5));
                    let gap = libm::hypotf(a[0] - b[0], a[1] - b[1]);
                    assert!(gap < 0.13, "{keys} {i}: {gap} at {k}");
                }
            }
            assert!(!after(0, 1, &mut r, &mut look), "after {keys} it still moves");
        }
        assert!(r.view().dyed && r.view().place == Place::Desk && r.view().best > 0);
    }
    #[test]
    fn what_is_held_stays_under_the_finger_while_the_eye_goes_back() {
        let (mut r, mut look) = (SpringToy::default(), Look::default());
        after(0, 200, &mut r, &mut look);
        let closed = look.low[2];
        // where the upper end is seen
        let seen = |r: &SpringToy, look: &Look| {
            let eye = room::lower(&look.lower(r));
            let b = r.view().spring.b[12];
            let (x, y, _) = eye.spot(&eye.before(&Mat::ONE), [f(b.x), 0.0, f(b.y)]);
            (x, y)
        };
        let mut p = seen(&r, &look);
        let at = look.place(&r, p);
        r.touch(Touch::Down(at.0, at.1));
        for i in 0..120 {
            if i < 30 {
                p = (p.0 + 1.0, p.1 - 2.0);
            }
            let at = look.place(&r, p);
            r.touch(Touch::Move(at.0, at.1));
            after(0, 1, &mut r, &mut look);
            assert!(i == 0 || !r.view().free());
        }
        let s = seen(&r, &look);
        assert!(look.low[2] > closed && (s.0 - p.0).abs() < 6.0 && (s.1 - p.1).abs() < 6.0, "{s:?} {p:?}");
    }
    #[test]
    fn a_drawer_is_drawn_when_any_of_it_is_in_the_picture_and_not_when_none_is() {
        let picture = [(0.0, 0.0), (400.0, 0.0), (400.0, 240.0), (0.0, 240.0)];
        // a leaning one: around a corner of the picture it lies beyond none of its edges and is not in it either
        let at = |x: f32, y: f32| [(x, y), (x + 90.0, y + 50.0), (x + 90.0, y + 100.0), (x, y + 50.0)];
        let (mut shown, mut round) = (0, 0);
        for x in (-120..430).step_by(7) {
            for y in (-130..260).step_by(7) {
                let d = at(x as f32, y as f32);
                let any = (0..=90).any(|u| {
                    (0..=50).any(|v| {
                        let (px, py) = (d[0].0 + u as f32, d[0].1 + v as f32 + u as f32 / 1.8);
                        px > 0.0 && px < 400.0 && py > 0.0 && py < 240.0
                    })
                });
                let is = meet(&picture, &d);
                assert!(is || !any, "{x} {y}");
                shown += is as u32;
                round += any as u32;
            }
        }
        assert!(round > 1000 && shown < round + round / 20, "{shown} {round}");
        assert!(!meet(&picture, &at(-80.0, 200.0)));
    }
    #[test]
    fn coils_drawn_as_closed_do_not_gape() {
        let turn = |x: f32, z: f32, lean: f32| {
            let (s, c) = sin_cos(lean);
            Turn { mid: [x, 0.0, z], axis: [c, 0.0, s], way: [0.0, 0.0, THICK], lean }
        };
        let a = turn(0.0, 0.0, FRAC_PI_2);
        assert!(a.covers(&turn(0.0, 0.13, FRAC_PI_2)));
        for i in 0..400 {
            let (up, lean) = (0.10 + (i % 20) as f32 * 0.005, (i / 20) as f32 * 0.002 - 0.02);
            let b = turn(0.0, up, FRAC_PI_2 + lean);
            // the furthest that the rims are apart, less what the strip is thick
            let gap = up + OUT * lean.abs() - THICK;
            assert!(!a.covers(&b) || gap < 0.02, "{up} {lean}: {gap}");
        }
    }
}
