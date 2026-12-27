// SPDX-License-Identifier: MIT
//! The capsule machine. Rules and movement: `crates/toys/src/capsule.rs`. Shapes and colours: art/capsule.
//! It stands on the mat, a third as large as the one the rules know. The lower screen looks at its front with the crank and the way
//! out, the upper one at all of it. What falls out rolls to the hand, and both eyes go along. In each capsule is a slip with a song of
//! the library, one for each capsule that can be drawn, and a trinket: opened, all of it lies on the mat.
use super::{
    room::{self, Hold, Ink, Spring, METAL, PAINT, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::{down_in, Solid},
    Toy, Want,
};
use crate::{
    art::{capsule as art, capsule_snd as snd},
    model::{Cover, Kind, Playing, Shelf},
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::{FRAC_PI_2, TAU};
use ft_draw::{mat::sin_cos, Blend, Font, Look, Mat, Rgba, Tex};
use ft_toys::{
    body::Motion,
    capsule::{Capsule, Machine, Stage as At, BLANK, CARD, COMES, FALLS_IN, LET_GO_AT, RISES, TRINKET, WAITS},
    phys::capsule::CAP_OUT,
    Action, Event, Sound,
};

/// Measures in cm, as in art/capsule/make.py. One of the rules' centimetres is `THIRD` here, one of the units of its balls `UNIT`.
const THIRD: f32 = 1.0 / 3.0;
const UNIT: f32 = 4.0 / 3.0 / 4096.0;
const FRONT: f32 = -3.0;
const FLOOR: f32 = -0.35;
const ROOF: f32 = 4.72;
/// The back edge, about which the lid turns
const EDGE: f32 = 2.95;
const STANDS: f32 = -6.42;
/// Half the width of the foot: when it is knocked it rocks on its edges
const FOOT: f32 = 3.78;
const AXIS: [f32; 3] = [1.933, FRONT, -3.36];
const COIN: f32 = 0.80;
const HINGE: [f32; 3] = [-1.80, FRONT - 0.14, -3.77];
/// The slip: how far below its fold the strip with the title is, and how high its printed side lies
const STRIP: f32 = -0.59;
const PRINT: f32 = 0.014;
/// The coins on the mat: the place, and how high the next one lies on them
const PILE: [f32; 3] = [3.35, -4.10, STANDS];
const ON_PILE: f32 = 0.186;
/// A capsule, and where it lies before the hand, its clear half away from it
const BALL: f32 = 0.80;
/// The slip of the last draw stands before the machine, half of it on the mat, the other half upright
const STOOD: [f32; 3] = [0.70, -3.72, STANDS + 0.012];
/// Half of the picture of its shadow
const SHADE: f32 = 1.06;
/// Half of the picture of its shade, and where the middle of that lies: it falls away from the light
const SHADES: (f32, f32) = (7.89, 6.42);
const SHADED: [f32; 3] = [2.56, -1.68, 0.0];
const HAND: [f32; 3] = [-1.2, -10.2, STANDS + 0.84];
const TIPPED: f32 = -1.30;
/// Where both halves lie when it is open, on the mat below `HAND`: the cup on its round bottom, the clear one on its rim
const HALVES: [[f32; 3]; 2] = [[0.62, 0.72, 0.80], [1.52, -0.50, 0.105]];

/// How the capsule lies before the machine, and how far it has rolled there from the way out
const LIES_SO: f32 = -0.45;
const ASKEW: f32 = 0.45;
const ROLLED: f32 = -2.8;
/// From above the open lid a capsule falls so far down to where the rules let the ball go on.
const ABOVE: f32 = 6.6;
const FALL: f32 = 2.76;
/// An eye: what it looks at, how far away, how it is turned and tipped, and how far above the middle of the screen that is seen
#[derive(Clone, Copy)]
struct Gaze {
    to: [f32; 3],
    far: f32,
    turn: f32,
    tip: f32,
    up: f32,
}
/// The machine, the capsule before the hand, and what was in it
const UPPER: [Gaze; 3] = [
    Gaze { to: [0.35, 0.0, -0.95], far: 44.0, turn: 0.40, tip: -1.13, up: 0.0 },
    Gaze { to: HAND, far: 7.6, turn: 0.15, tip: -0.72, up: 0.0 },
    Gaze { to: [HAND[0] + 0.12, HAND[1] + 0.05, STANDS + 0.25], far: 7.4, turn: 0.10, tip: -0.60, up: 0.0 },
];
/// While something goes in or out through the lid
const LID: Gaze = Gaze { to: [0.35, 0.0, 0.85], far: 49.0, ..UPPER[0] };
const LOWER: [Gaze; 3] = [
    Gaze { to: [0.0, FRONT, -3.60], far: 21.75, turn: 0.0, tip: -1.32, up: 0.80 },
    Gaze { to: HAND, far: 7.83, turn: 0.0, tip: 0.0, up: 0.17 },
    Gaze { to: [HAND[0], HAND[1], STANDS], far: 8.90, turn: 0.0, tip: 0.0, up: 0.17 },
];
impl Gaze {
    /// On the way to another one: what that looks at goes evenly to its place on the screen, so it stays in sight all the way.
    fn to(&self, o: &Gaze, t: f32) -> Gaze {
        let far = 1.0 / mix(1.0 / self.far, 1.0 / o.far, t);
        Gaze {
            to: mixed(self.to, o.to, 1.0 - (1.0 - t) * far / self.far),
            far,
            turn: mix(self.turn, o.turn, t),
            tip: mix(self.tip, o.tip, t),
            up: mix(self.up / self.far, o.up / o.far, t) * far,
        }
    }
    fn hold(&self, eyes: f32) -> Hold {
        let hold = Hold { at: [0.0; 3], turn: self.turn, tip: self.tip, side: 0.0, glass: self.far * 0.95, eyes };
        let [x, y, z] = hold.view().point(self.to);
        Hold { at: [-x, self.up - y, -self.far - z], ..hold }
    }
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mixed(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| mix(a[i], b[i], t))
}
fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
/// Up and down again while `t` goes from 0 to 1
fn bump(t: f32) -> f32 {
    4.0 * t * (1.0 - t)
}
fn moved([x, y, z]: [f32; 3]) -> Mat {
    Mat::moved(x, y, z)
}
/// From the rules' right, up and towards the hand
fn here([x, up, out]: [f32; 3], one: f32) -> [f32; 3] {
    [x * one, -out * one, up * one]
}
/// The way something is turned, as a quaternion
fn turn_of(Mat(m): &Mat) -> [f32; 4] {
    let (a, b, c) = (m[0][0], m[1][1], m[2][2]);
    let [xy, xz, yz] = [m[0][1] + m[1][0], m[0][2] + m[2][0], m[1][2] + m[2][1]];
    let [wx, wy, wz] = [m[2][1] - m[1][2], m[0][2] - m[2][0], m[1][0] - m[0][1]];
    // four times the product of each two of its parts; the row of the largest one is right to the last digit
    let rows = [
        [1.0 + a + b + c, wx, wy, wz],
        [wx, 1.0 + a - b - c, xy, xz],
        [wy, xy, 1.0 - a + b - c, yz],
        [wz, xz, yz, 1.0 - a - b + c],
    ];
    let k = (1..4).fold(0, |k, i| if rows[i][i] > rows[k][k] { i } else { k });
    let one = 0.5 / libm::sqrtf(rows[k][k].max(0.01));
    rows[k].map(|v| v * one)
}
/// From one place and way of lying to another, the short way round
fn between(a: &Mat, b: &Mat, t: f32) -> Mat {
    let (p, mut q) = (turn_of(a), turn_of(b));
    if (0..4).map(|i| p[i] * q[i]).sum::<f32>() < 0.0 {
        q = q.map(|v| -v);
    }
    let q: [f32; 4] = core::array::from_fn(|i| mix(p[i], q[i], t));
    let long = libm::sqrtf(q.iter().map(|v| v * v).sum::<f32>()).max(1e-4);
    let [w, x, y, z] = q.map(|v| v / long);
    let [i, j, k] = mixed(a.point([0.0; 3]), b.point([0.0; 3]), t);
    Mat([
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - w * z), 2.0 * (x * z + w * y), i],
        [2.0 * (x * y + w * z), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - w * x), j],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), 1.0 - 2.0 * (x * x + y * y), k],
    ])
}

/// Colours of the cups, as on the small ones in the machine
const CUPS: [Rgba; 6] = [
    Rgba::hex(0xEEBA38),
    Rgba::hex(0x4E9CCE),
    Rgba::hex(0xE2708E),
    Rgba::hex(0x70B062),
    Rgba::hex(0xE8823A),
    Rgba::hex(0x9676BE),
];
const BALLS: [Tex; 6] = [art::BALL0, art::BALL1, art::BALL2, art::BALL3, art::BALL4, art::BALL5];
fn colour(ball: usize) -> usize {
    (ball * 5 + ball / 6) % CUPS.len()
}
/// Five stones, as one plays with them: where they lie, in the capsule and on the mat, and their colours
const STONES: [([f32; 3], [f32; 2], Rgba); 5] = [
    ([-0.24, -0.20, 0.16], [-0.27, 0.14], Rgba::hex(0xF0BE3C)),
    ([0.20, -0.18, 0.20], [0.19, 0.27], Rgba::hex(0xDE4A5A)),
    ([-0.18, -0.22, -0.22], [-0.14, -0.26], Rgba::hex(0x4896D6)),
    ([0.24, -0.20, -0.16], [0.30, -0.12], Rgba::hex(0x62B45C)),
    ([0.02, -0.46, 0.00], [0.02, 0.02], Rgba::hex(0xEE8636)),
];
/// What stands upright gets light from the mat, not from the lamp.
const LACQUER: Look =
    Look { around: [0.80, 0.79, 0.75], shine: 0.36, power: 30.0, mirror: 0.55, facing: 0.08, ..PAINT };
const CHROME: Look = Look { around: [0.78, 0.79, 0.79], shine: 0.7, power: 20.0, mirror: 0.75, facing: 0.35, ..METAL };
/// Capsules, light goes through them
const SHELL: Look = Look { around: [0.70, 0.70, 0.67], shine: 0.45, power: 40.0, mirror: 0.5, facing: 0.05, ..PLASTIC };
const MILK: Look = Look { around: [0.92, 0.92, 0.90], shine: 0.16, power: 60.0, mirror: 0.35, facing: 0.08, ..PANE };
const PAPER: Look = Look { around: [0.66, 0.66, 0.63], shine: 0.05, mirror: 0.0, ..PLASTIC };

/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    /// The song on the slip: which draw it belongs to and when that was looked up, its number, its album, its title
    drawn: Option<u32>,
    stamp: u32,
    song: Option<u32>,
    album: Option<u32>,
    title: String,
    /// What plays, and the row of the queue where the song will be once it is pushed in, for so many rows
    now: (u32, Playing),
    row: u32,
    queue: Option<(u32, u32)>,
    rows: u32,
    /// A knock on the case
    rock: Spring,
    /// How far the upper eye has gone up to the open lid
    high: f32,
    /// How far the slip of the last draw has been put up before the machine
    up: f32,
    /// Where the capsule is on its way to the hand and back
    goes: [f32; 3],
    /// Where the capsule was in the last step, and where the way back into the machine begins: age and place
    stage: At,
    last: Option<Mat>,
    from: Option<(u16, Mat)>,
}

impl Scene {
    /// Other songs have come, or they stand in another order: the row where the one on the slip stands now. `k`: where it was
    fn row_now(&self, k: u32, rows: u32, m: &Moment) -> Option<u32> {
        let songs = Shelf::Songs;
        let row = |i: u32| m.model.row(songs, i).filter(|r| r.name == self.title.as_str());
        if let Some(song) = self.song.map(Kind::Song) {
            if row(k).is_some_and(|r| r.kind == song) {
                return Some(k);
            }
            if let Some(i) = m.model.find(songs, song).filter(|&i| row(i).is_some()) {
                return Some(i);
            }
        }
        // the library was made anew and counts otherwise: it went as many rows up or down as songs came or left
        let by = rows.abs_diff(self.rows.max(1)).min(2000);
        (0..=by).flat_map(|d| [k.checked_sub(d), Some(k + d)]).flatten().find(|&i| i < rows && row(i).is_some())
    }
}
/// 0 at the machine, 1 at the hand
fn eye(r: &Machine) -> f32 {
    eased(r.away)
}
/// How far the capsule is open: first its halves part, then what is in the cup comes out over its rim, last the slip unfolds.
fn open(r: &Machine) -> f32 {
    eased(r.spread * 1.9)
}
fn out(r: &Machine) -> f32 {
    eased((r.spread - 0.36) * 1.65)
}
fn unfolded(r: &Machine) -> f32 {
    eased((r.spread - 0.55) * 2.23)
}
fn held(r: &Machine) -> bool {
    matches!(r.stage, At::Lift | At::Hand | At::Open)
}
/// From above the open lid to a place before the machine: there the eye still sees all of it
fn arch(t: f32) -> [f32; 3] {
    let p = [[0.0, 0.0, ABOVE], [0.0, -2.8, ABOVE + 1.6], [HAND[0], -7.0, 5.2], [HAND[0], -6.2, -2.0]];
    let (a, b, c) = (mixed(p[0], p[1], t), mixed(p[1], p[2], t), mixed(p[2], p[3], t));
    mixed(mixed(a, b, t), mixed(b, c, t), t)
}
fn ball(r: &Machine, k: usize) -> Mat {
    let (p, m) = (r.caps.p[k], r.caps.r[k].map(|v| v as f32 / 16384.0));
    let [x, y, z] = here(p.map(|v| v as f32), UNIT);
    let m = |i: usize, j: usize| m[i * 3 + j];
    Mat([[m(0, 0), -m(0, 2), m(0, 1), x], [-m(2, 0), m(2, 2), -m(2, 1), y], [m(1, 0), -m(1, 2), m(1, 1), z + FLOOR]])
}
/// How far it has fallen when the hand has let it go above the lid
fn fallen(r: &Machine) -> f32 {
    let t = ((r.age as f32 - LET_GO_AT as f32) / FALLS_IN as f32 + 1.0).clamp(0.0, 1.0);
    FALL * t * t
}
/// The capsule outside the machine. `None`: it is still, or again, one of those in there.
fn capsule(r: &Machine) -> Option<Mat> {
    let k = r.taken?;
    let age = r.age as f32;
    let ([x, y, z], rolled) = r.out();
    let mouth = here([x, y, z], THIRD);
    let hand = moved(HAND) * Mat::turn_x(TIPPED);
    // rolled to the side, without slipping
    let aside = r.aside / 2.4 % TAU;
    // it goes with the eye
    let with = eased((r.away + r.near) * 0.5);
    match r.stage {
        At::Ready => None,
        At::Drop if r.age < 96 => None,
        At::Drop | At::Tray | At::Roll | At::Front => {
            Some(moved(mouth) * Mat::turn_y(aside) * Mat::turn_z(ASKEW) * Mat::turn_x(LIES_SO + rolled - ROLLED))
        }
        At::Lift if r.top => {
            // it waits until the lid is out of its way
            let from = ball(r, k);
            let out = eased((age - WAITS as f32) / RISES as f32);
            let at = if out < 1.0 {
                mixed(from.point([0.0; 3]), arch(0.0), out)
            } else {
                mixed(arch(eased((age - (WAITS + RISES) as f32) / COMES as f32)), HAND, with)
            };
            let [x, y, z] = at;
            let so = between(&from, &hand, eased((age - 30.0) / 80.0));
            let [a, b, c] = so.point([0.0; 3]);
            Some(Mat::moved(x - a, y - b, z - c) * so)
        }
        // on the mat, without slipping
        At::Lift => Some(
            moved(mixed(mouth, HAND, with))
                * Mat::turn_y(aside * (1.0 - with))
                * Mat::turn_z(ASKEW * (1.0 - with))
                * Mat::turn_x(mix(LIES_SO, TIPPED - TAU, with)),
        ),
        At::Hand | At::Open => {
            // shaken, it leaves the mat for a moment
            let up = Mat::moved(0.0, 0.0, if r.stage == At::Hand { 0.22 * bump(r.hop) } else { 0.0 });
            Some(up * hand * Mat::turn_y(if r.stage == At::Hand { 0.16 * sin_cos(TAU * r.hop).0 } else { 0.0 }))
        }
        At::Back if r.age < LET_GO_AT => {
            let over = 1.0 - eased((age - (LET_GO_AT - FALLS_IN) as f32) / COMES as f32 + 1.0);
            let [x, y, z] = mixed(arch(over), HAND, with);
            Some(Mat::moved(x + r.aside * THIRD, y, z - fallen(r)) * Mat::turn_x(TIPPED))
        }
        At::Back => None,
    }
}
/// Is something of a box to be seen? No, if all its corners are beyond the same edge of the screen.
fn seen(e: &Easel, at: &Mat, lo: [f32; 3], hi: [f32; 3]) -> bool {
    let on = e.eye.before(at);
    let (zoom, wide) = (e.eye.zoom(), if e.lower { 160.0 } else { 200.0 });
    let mut all = 0b1111;
    for i in 0..8 {
        let [x, y, z] = on.point([0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] }));
        // a little more than the screen: the other eye stands beside this one
        let (w, h) = (-z * (wide + 14.0), -z * 124.0);
        let far = [zoom * x > w, -zoom * x > w, zoom * y > h, -zoom * y > h];
        all &= far.iter().enumerate().fold(0, |a, (k, &f)| a | (f as u8) << k);
    }
    all == 0
}
/// The shadow of a capsule, or of a half, that rests with its middle so high above the mat
fn under(e: &mut Easel, at: &Mat, rests: f32) {
    let p = at.point([0.0; 3]);
    let high = (p[2] - STANDS - rests).max(0.0);
    // not of one that is still in the machine, or high above it
    if p[1] < FRONT - 0.3 && high < 3.0 {
        e.shadow(&art::ROUND, (SHADE, SHADE), &moved(p), STANDS + 0.002 - p[2], high, 0.60 / (1.0 + 0.3 * high));
    }
}

impl Scene {
    /// Where the upper eye looks
    fn above(&self, r: &Machine) -> Gaze {
        let stands = UPPER[0].to(&LID, eased(self.high));
        let hand = Gaze { to: self.goes, ..UPPER[1] };
        stands.to(&hand.to(&UPPER[2], eased(r.spread)), eye(r))
    }
    fn below(&self, r: &Machine) -> Gaze {
        // what goes through the lid is not to be seen here: the eye waits for it on the mat
        let through = r.top || r.stage == At::Back;
        let hand = Gaze { to: if through { HAND } else { self.goes }, ..LOWER[1] };
        LOWER[0].to(&hand.to(&LOWER[2], eased(r.spread)), eye(r))
    }
    /// `capsule`, and from wherever it was when it had to go back
    fn capsule(&self, r: &Machine) -> Option<Mat> {
        let at = capsule(r)?;
        match self.from {
            _ if r.stage == At::Back && self.stage != At::Back => self.last,
            Some((age, from)) if r.stage == At::Back => {
                // one that has not yet come out of the lid goes up to it once more, not over the front
                let inside = r.top && age + RISES + FALLS_IN < LET_GO_AT + 6 && from.point([0.0; 3])[1] > -2.6;
                let at = if inside { Mat::moved(0.0, 0.0, ABOVE - fallen(r)) * Mat::turn_x(TIPPED) } else { at };
                let left = LET_GO_AT.saturating_sub(age).max(1);
                let long = left.saturating_sub(FALLS_IN).clamp(RISES, 64).min(left);
                Some(between(&from, &at, eased((r.age - age.min(r.age)) as f32 / long as f32)))
            }
            _ => Some(at),
        }
    }
    /// Everything of the machine that is not clear, but what lies out of sight
    fn machine(&self, r: &Machine, e: &mut Easel, at: &Mat) {
        // the capsules in it, behind the glass
        let inside = seen(e, at, [-3.2, -2.6, FLOOR], [3.2, 2.6, ROOF]);
        if inside {
            e.look(SHELL);
            for k in 0..r.caps.is.len() {
                if r.caps.is[k] != CAP_OUT as u8 {
                    e.mesh(BALLS[colour(k)], art::ATLAS, &(*at * ball(r, k)));
                }
            }
        }
        e.look(LACQUER);
        if seen(e, at, [-3.8, -3.4, STANDS], [3.8, 3.2, ROOF]) {
            e.mesh(art::BODY, art::ATLAS, at);
            // turned over, it shows what it stands on
            if e.eye.before(at).direction([0.0, 0.0, 1.0])[2] < 0.25 {
                e.mesh(art::BELOW, art::ATLAS, at);
            }
            if !e.m.model.words().korean {
                e.mesh(art::PRINT_EN, art::ATLAS, at);
            }
        }
        let lid = *at * Mat::moved(0.0, EDGE, ROOF) * Mat::turn_x(-1.25 * eased(r.lid));
        if seen(e, &lid, [-3.7, -6.1, 0.0], [3.7, 0.1, 1.2]) {
            e.mesh(art::LID, art::ATLAS, &lid);
        }
        if inside {
            e.mesh(art::ROTOR, art::ATLAS, &(*at * Mat::moved(0.0, 0.0, FLOOR - 0.02) * Mat::turn_z(-r.crank * THIRD)));
        }
        // from behind nobody sees flap and crank, which stand out by a centimetre: the body is before them
        let from = e.eye.before(at);
        let [x, y, z] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|axis| {
            let (to, eye) = (from.direction(axis), from.point([0.0; 3]));
            -(0..3).map(|k| to[k] * eye[k]).sum::<f32>()
        });
        if y > 2.5 * x.abs().max(z.abs()) || !seen(e, at, [-3.2, -3.9, -5.6], [3.5, -3.0, -1.9]) {
            return;
        }
        e.mesh(art::FLAP, art::ATLAS, &self.flap(r, at));
        let axis = *at * moved(AXIS) * Mat::turn_x(FRAC_PI_2);
        let turns = axis * Mat::turn_z(-r.crank - r.play - 0.10 * e.stir);
        e.look(CHROME);
        e.mesh(art::COVER, art::ATLAS, &axis);
        e.mesh(art::CRANK, art::ATLAS, &turns);
        let there = turns * Mat::moved(0.0, COIN, 0.055);
        if r.slot > 0.0 && e.mat {
            // the next one comes from the pile
            let t = eased(1.0 - r.slot);
            let from = [PILE[0], PILE[1], PILE[2] + ON_PILE];
            let to = there.point([0.0; 3]);
            let [x, y, z] = mixed(from, to, t);
            let up = moved([x, y - 0.3 * bump(t), z + 0.5 * bump(t)]) * Mat::turn_x(FRAC_PI_2 * eased(t * 1.4));
            e.mesh(art::COIN, art::ATLAS, &up);
        } else if (r.stage == At::Ready || r.top) && r.crank < 1.75 {
            e.mesh(art::COIN, art::ATLAS, &there);
        }
    }
    fn flap(&self, r: &Machine, at: &Mat) -> Mat {
        *at * moved(HINGE) * Mat::turn_x(-r.flap)
    }
    /// The capsule in its parts: shut, or open with what was in it beside it. `shade`: only the shadows, which come before everything
    /// they do not fall on. Gives back where its clear half is, which comes last.
    fn shell(&self, r: &Machine, e: &mut Easel, at: &Mat, cup: usize, shade: bool) -> Mat {
        let open = open(r);
        let mat = Mat::moved(HAND[0], HAND[1], STANDS);
        // one half goes this way, the other that way, until the thread lets go
        let turned = r.twist / 1.2;
        let screwed = Mat::moved(0.0, 0.0, 0.05 * turned.abs().min(1.0)) * Mat::turn_z(0.95 * r.twist);
        let [low, up] = [*at * Mat::turn_z(-0.25 * r.twist), *at * screwed];
        let (low, up) = if open == 0.0 {
            (low, up)
        } else {
            let lift = Mat::moved(0.0, 0.0, 0.45 * bump(open));
            let [a, b] = HALVES.map(|h| mat * moved(h));
            let a = a * Mat::turn_z(-0.5) * Mat::turn_x(0.16);
            (lift * between(&low, &a, open), lift * between(&up, &(b * Mat::turn_z(0.4)), open))
        };
        if shade {
            under(e, &low, BALL);
            if open > 0.0 {
                under(e, &up, mix(BALL, HALVES[1][2], open));
            }
        } else {
            e.look(SHELL);
            e.l.mesh(art::CUP, 0, art::ATLAS, &low, CUPS[cup]);
            e.mesh(art::BAND, art::ATLAS, &up);
        }
        self.slip(r, e, &low, &mat, shade);
        self.trinket(r, e, &low, &mat, shade);
        up
    }
    /// It stands folded in the capsule, and lies on the mat as such paper does: the fold down, both ends a little up.
    fn slip(&self, r: &Machine, e: &mut Easel, cup: &Mat, mat: &Mat, shade: bool) {
        let (out, folded) = (out(r), unfolded(r));
        let nod = bump(r.nod);
        let from = *cup * Mat::moved(0.0, 0.02, -0.30);
        let to =
            *mat * Mat::moved(
                (CARD[0] + r.pushed[0][0] + r.slide * 0.5) * THIRD,
                (CARD[1] + r.pushed[0][1]) * THIRD,
                0.012 + 0.30 * nod,
            ) * Mat::turn_z(0.05)
                * Mat::turn_x(0.16 * nod);
        let slip = Mat::moved(0.0, 0.0, 0.9 * bump(out)) * between(&from, &to, out);
        if shade {
            if out > 0.5 {
                let p = slip.point([0.0; 3]);
                let high = p[2] - STANDS - 0.012;
                let dark = 0.50 * (out * 2.0 - 1.0) / (1.0 + 0.4 * high);
                e.shadow(&art::SQUARE, (0.84, 0.97), &moved(p), STANDS + 0.002 - p[2], high - 0.24, dark);
            }
            return;
        }
        let half = mix(1.52, 0.10 + 0.22 * nod, folded);
        // about the edge of what is printed on it, so neither picture comes through the other; and each goes on a little below the
        // other one, so that nothing is seen between them
        let [upper, lower] = [(half, -0.004), (-half, 0.004)]
            .map(|(a, y)| slip * Mat::moved(0.0, 0.0, PRINT) * Mat::turn_x(a) * Mat::moved(0.0, y, -PRINT));
        e.look(PAPER);
        e.mesh(art::SLIP_UP, art::ATLAS, &upper);
        e.mesh(art::SLIP_LOW, art::ATLAS, &lower);
        if folded > 0.0 {
            self.picture(e, &upper, &lower, true);
        }
    }
    /// It lies on the slip in the capsule and beside it on the mat. Touched, it jumps and turns once around; the top spins.
    fn trinket(&self, r: &Machine, e: &mut Easel, cup: &Mat, mat: &Mat, shade: bool) {
        const SIZE: f32 = 0.86;
        let out = out(r);
        let hop = if r.stage == At::Hand { 0.0 } else { bump(r.hop) };
        // in a capsule that is shaken it lags behind
        let lag = if r.stage == At::Hand { 0.12 * sin_cos(TAU * r.hop).0 } else { 0.0 };
        let [x, y] = r.pushed[1];
        let there = *mat * Mat::moved((TRINKET[0] + x + r.slide) * THIRD, (TRINKET[1] + y) * THIRD, 0.0);
        let way = |e: &mut Easel, wide: f32, inside: Mat, rests: Mat, up: f32| {
            let [x, y] = r.inside.map(|v| v * 0.2);
            let inside = Mat::moved(x, y, 0.0) * *cup * Mat::moved(0.5 * lag, lag, 0.0) * inside;
            let m = Mat::moved(0.0, 0.0, 0.9 * bump(out) + up) * between(&inside, &(there * rests), out);
            if shade && out > 0.5 {
                let p = m.point([0.0; 3]);
                let low = rests.point([0.0; 3])[2];
                let high = p[2] - STANDS - low;
                let k = wide / BALL;
                let dark = 0.62 * (out * 2.0 - 1.0) / (1.0 + 0.6 * high);
                e.shadow(
                    &art::ROUND,
                    (SHADE * k, SHADE * k),
                    &moved(p),
                    STANDS + 0.002 - p[2],
                    high + low - 0.30,
                    dark,
                );
            }
            m * Mat::scale(SIZE, SIZE, SIZE)
        };
        let up = 1.05 * hop;
        match r.thing {
            0 => {
                let rests = Mat::moved(0.0, 0.0, 0.42 * SIZE) * Mat::turn_z(0.5 + r.spin) * Mat::turn_x(1.1);
                let m = way(e, 0.36, Mat::moved(0.0, -0.36, 0.0) * Mat::turn_x(1.0), rests, up);
                if !shade {
                    e.look(PLASTIC);
                    e.mesh(art::LEAVES, art::ATLAS, &m);
                    e.look(PANE);
                    e.glass(art::MARBLE, art::CLEAR, &m);
                }
            }
            1 => {
                // around the middle of ring and stone together
                let rests = Mat::moved(0.0, 0.0, 0.1353 * SIZE)
                    * Mat::turn_z(0.5 + r.spin)
                    * Mat::turn_x(-1.391)
                    * Mat::moved(0.0, 0.0, -0.15 * SIZE);
                let m = way(e, 0.36, Mat::moved(0.0, -0.25, -0.13), rests, up);
                if !shade {
                    e.look(METAL);
                    e.mesh(art::RING, art::ATLAS, &m);
                }
            }
            2 => {
                let rests = Mat::moved(0.0, 0.0, 0.254 * SIZE) * Mat::turn_z(0.6 + r.spin);
                let m = way(e, 0.40, Mat::moved(0.0, -0.32, 0.0) * Mat::turn_x(FRAC_PI_2), rests, up);
                if !shade {
                    e.look(PLASTIC);
                    e.mesh(art::CAR, art::ATLAS, &m);
                }
            }
            3 => {
                // small beside the machine, in the hand large
                let stone = if r.away > 0.9 { art::STONE } else { art::FARSTONE };
                for (i, (a, [x, y], tint)) in STONES.into_iter().enumerate() {
                    // each a little later than the one before, and turned its own way
                    let late = i as f32 * 0.09;
                    let up = 1.05 * if hop > 0.0 { bump(((r.hop - late) / (1.0 - 0.36)).clamp(0.0, 1.0)) } else { 0.0 };
                    let turn = i as f32 * 1.3 + r.spin * if i % 2 == 0 { 1.0 } else { -1.0 };
                    // the last one lies on the others
                    let rests = Mat::moved(x, y, if i == 4 { 0.40 } else { 0.155 } * SIZE) * Mat::turn_z(turn);
                    let m = way(e, 0.17, moved(a) * Mat::turn_z(i as f32), rests, up);
                    if !shade {
                        e.look(PLASTIC);
                        e.l.mesh(stone, 0, art::ATLAS, &m, tint);
                    }
                }
            }
            _ => {
                // up on its point, and down on its side again when it has lost its swing
                let gone = 1.0 - libm::sqrtf((1.0 - r.spin / TAU).max(0.0));
                let stands = eased(gone / 0.2) * eased((1.0 - gone) / 0.25);
                let tip = mix(-0.80, 0.0, stands);
                let round = 0.35 * bump(stands) + 7.0 * r.spin;
                let rests = Mat::moved(0.0, -0.15, 0.0)
                    * Mat::turn_z(0.4)
                    * Mat::turn_x(tip)
                    * Mat::moved(0.0, 0.0, 0.46 * SIZE)
                    * Mat::turn_z(round);
                let m = way(e, 0.40, Mat::moved(0.0, -0.32, -0.02) * Mat::turn_x(-0.3), rests, up);
                if !shade {
                    e.look(PLASTIC);
                    e.mesh(art::TOP, art::ATLAS, &m);
                }
            }
        }
    }
    /// The slip of the last draw before the machine. It was put down folded and has opened until it stands.
    fn stood(&self, e: &mut Easel, fold: f32) {
        let (t, open) = (eased(self.up * 2.0), eased(self.up * 1.6 - 0.6));
        if t == 0.0 {
            return;
        }
        let at = moved(STOOD) * Mat::turn_z(-0.14);
        if !seen(e, &at, [-0.8, -0.9, 0.0], [0.8, 0.5, 1.0]) {
            return;
        }
        let at = at * Mat::scale(t, t, t);
        e.shadow(&art::SQUARE, (0.80 * t, 0.66 * t), &(at * Mat::moved(0.05, -0.20, 0.0)), -0.010, 0.0, 0.50 * t);
        let [upper, lower] = [(mix(3.0, 1.80 + fold, open), -0.004), (0.02, 0.004)]
            .map(|(a, y)| at * Mat::moved(0.0, 0.0, PRINT) * Mat::turn_x(a) * Mat::moved(0.0, y, -PRINT));
        e.look(PAPER);
        e.mesh(art::SLIP_UP, art::ATLAS, &upper);
        e.mesh(art::SLIP_LOW, art::ATLAS, &lower);
        self.picture(e, &upper, &lower, false);
    }
    /// The cover over the fold, and the title on the strip below it; `near`: near enough to be read
    fn picture(&self, e: &mut Easel, upper: &Mat, lower: &Mat, near: bool) {
        let album = self.album.and_then(|a| e.m.model.album(a));
        let (cover, name) = (album.map(|a| a.cover), album.map(|a| a.name));
        let (up, low, tex, tint) = match cover {
            Some(Cover::Here(t)) => (art::PIC_UP, art::PIC_LOW, t, Rgba::WHITE),
            Some(c) => (art::BLANK_UP, art::BLANK_LOW, art::ATLAS, plain(c)),
            None => (art::BLANK_UP, art::BLANK_LOW, art::ATLAS, Rgba::hex(0xD6C9AC)),
        };
        e.l.mesh(up, 0, tex, upper, tint);
        e.l.mesh(low, 0, tex, lower, tint);
        let w = e.m.model.words();
        // tr: on a round lid of a capsule machine: nothing won this time. One short word
        let large = w.tr("꽝", "Sorry!");
        // tr: below that word, small
        let small = w.tr("다음 기회에", "try again");
        // a song that is not there says nothing: only a blank is a blank
        let blank = self.drawn == Some(BLANK);
        let (title, ink) =
            if blank { (small, Rgba::hex(0xB4342E)) } else { (self.title.as_str(), Rgba::hex(0x2E3A78)) };
        // where a cover would be: the name of the album, or what a blank says
        match (cover, name) {
            (Some(Cover::None { .. }), Some(s)) if near => self.note(e, upper, s, Rgba::hex(0xF3EDDC), 1.0, 30.0),
            _ if blank => self.note(e, upper, large, ink, if large.is_ascii() { 1.6 } else { 2.2 }, 16.0),
            _ => {}
        }
        if near {
            self.note(e, lower, title, ink, 1.0, STRIP * 100.0);
        }
    }
    /// Written with the pen on one half of the slip, `high` above the fold
    fn note(&self, e: &mut Easel, on: &Mat, s: &str, color: Rgba, large: f32, high: f32) {
        let (lines, size) = room::lines(e.t, s, 116.0 / large);
        let size = size.min(1.0) * large;
        let mut pen = Ink { font: Font::Pen, color, size, cm: 100.0, face: 0.02, seed: 0.7 };
        for (i, s) in lines.iter().enumerate() {
            let wide = e.t.width(Font::Pen, s) as f32 * size;
            let foot = high + 19.0 * size * ((lines.len() - 1) as f32 / 2.0 - i as f32) - 6.0 * size;
            e.write(&pen, on, s, -wide / 2.0, foot);
            pen.seed += 1.1;
        }
    }
}
/// A plain colour for an album without a cover
fn plain(c: Cover) -> Rgba {
    match c {
        Cover::Coming(Some([[r, g, b], _])) => Rgba([r, g, b, 255]),
        Cover::None { seed } => {
            const PRINTS: [u32; 5] = [0xC8644E, 0x4E7F8E, 0xD9A44A, 0x6F8F62, 0x8A6A92];
            Rgba::hex(PRINTS[(seed >> 7) as usize % PRINTS.len()])
        }
        _ => Rgba::hex(0xCFC4AC),
    }
}
/// In the drawer it lies on its back, 1, and it stands up, 0, while the eye that looks straight down goes to where the hand holds it.
fn lying(e: &Easel) -> f32 {
    if e.mat {
        return 0.0;
    }
    let down = libm::acosf(e.unturned().direction([0.0, 0.0, 1.0])[2].clamp(-1.0, 1.0));
    (1.0 - down / (if e.lower { -LOWER[0].tip } else { -UPPER[0].tip } - 0.1)).max(0.0)
}

impl Thing for Scene {
    type Rules = Capsule;
    const NUMBER: u8 = super::CAPSULE;
    const GROUP: u16 = crate::art::CAPSULE;
    const CM: f32 = 36.0;
    const SPOT: (f32, f32) = (160.0, 0.0);
    const FACE: f32 = 0.0;
    const MAT: f32 = STANDS;
    const STILL: f32 = 4.0;

    fn upper(&self, r: &Capsule) -> Hold {
        self.above(r.view()).hold(mix(2.2, 0.40, eye(r.view())))
    }
    fn lower(&self, r: &Capsule) -> Hold {
        self.below(r.view()).hold(0.0)
    }
    fn middle(&self, r: &Capsule) -> [f32; 3] {
        self.above(r.view()).to
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("손잡이를 크게 한 바퀴 돌리면 캡슐이 나온다", "Turn the crank all the way round: a capsule comes out"),
            w.tr("쪽지를 톡 하면 거기 적힌 노래가 나온다", "Tap the slip to play the song on it"),
            w.tr(
                "앞에 세워 둔 쪽지를 톡 하면 마지막 캡슐이 다시 나온다",
                "Tap the slip that stands in front to see the last capsule again",
            ),
        ]
        .into()
    }
    fn solid(&self, r: &Capsule) -> Option<Solid> {
        let r = r.view();
        let whole = r.stage == At::Ready && r.taken.is_none() && r.lid == 0.0 && r.slot == 0.0;
        whole.then_some(Solid { middle: [0.0, -0.3, -0.3], half: [3.8, 3.5, 6.15] })
    }
    fn only_tapped(&self, r: &Capsule, at: (f32, f32)) -> bool {
        r.view().stage == At::Ready && !r.view().grip([at.0, at.1])
    }
    fn swung(&mut self, r: &mut Capsule, by: &Motion) {
        let [x, y, z] = down_in(by, LOWER[0].tip);
        let [a, b, c] = super::turn::back_in(by, LOWER[0].tip);
        r.back_axis([a, c, -b]);
        r.turned([x, z, -y]);
    }
    fn place(&self, r: &Capsule, (x, y): (f32, f32)) -> (f32, f32) {
        let r = r.view();
        let (x, y) = ((x - 160.0) / room::ZOOM[1], (120.0 - y) / room::ZOOM[1]);
        if held(r) {
            // straight from above on the capsule, or on the mat where its contents lie
            let g = LOWER[1].to(&LOWER[2], eased(r.spread));
            let far = g.far + g.to[2] - mix(HAND[2], STANDS, eased(r.spread));
            return ((x * far + g.to[0] - HAND[0]) / THIRD, (y * far - g.up + g.to[1] - HAND[1]) / THIRD);
        }
        // where the look through this point meets the level of the crank
        let g = LOWER[0];
        let (s, c) = sin_cos(g.tip);
        let front = -0.5;
        let z = (y * (g.far - s * front) - c * front - g.up) / (y * c - s);
        let far = g.far - s * front - c * z;
        (x * far / THIRD, (z + g.to[2]) / THIRD)
    }
    fn has(&self, r: &Capsule, (x, y): (f32, f32)) -> bool {
        let r = r.view();
        match r.stage {
            At::Hand => x * x + y * y < 9.0,
            At::Lift | At::Open => true,
            At::Front => {
                let ([a, b, _], _) = r.out();
                libm::hypotf(x - a, y - b) < 4.0 || x.abs() < 11.2
            }
            _ => x.abs() < 11.2 && y > -21.0,
        }
    }
    fn covers(&self, _r: &Capsule, out: &mut Vec<u32>) {
        out.extend(self.album);
    }
    fn feed(&mut self, r: &mut Capsule, m: &Moment) {
        let (rows, now) = (m.model.rows(Shelf::Songs), m.model.now());
        self.now = (now.id, now.state);
        let (last, stamp) = (r.view().last, m.model.stamp());
        if (self.rows, self.stamp, self.drawn) != (rows, stamp, last) {
            r.prizes(rows);
            // the slip keeps its song, wherever that stands now, and its title when it is gone
            let named = self.drawn == last && !self.title.is_empty();
            let row = if named { last.and_then(|k| self.row_now(k, rows, m)) } else { last };
            if let (true, Some(k)) = (named, row) {
                r.counted(k);
            }
            (self.rows, self.stamp, self.drawn) = (rows, stamp, r.view().last);
            // none at all: they are just being read
            if !named || rows > 0 {
                (self.song, self.album, self.queue) = (None, None, None);
            }
            if !named {
                self.title.clear();
            }
            let row = row.filter(|&k| k < rows).and_then(|k| m.model.row(Shelf::Songs, k));
            if let Some((Kind::Song(s), name)) = row.map(|r| (r.kind, r.name)) {
                self.song = Some(s);
                self.album = m.model.find(Shelf::Albums, Kind::Song(s));
                self.title.clear();
                self.title.push_str(name);
            }
        }
        if let (At::Open, Some(s)) = (r.view().stage, self.song) {
            // behind what has been pushed in before, or where it is among that
            let q = Shelf::Queue;
            let is = Some((now.id, m.model.rows(q)));
            if is != self.queue {
                self.queue = is;
                let first = m.model.find(q, Kind::Song(now.id)).map_or(0, |i| i + 1);
                let waits = |&i: &u32| m.model.row(q, i).is_some_and(|r| r.pushed && r.kind != Kind::Song(s));
                self.row = first + (first..m.model.rows(q)).take_while(waits).count() as u32;
            }
        }
    }
    fn step(&mut self, r: &Capsule) -> bool {
        let (was, high, up) = (self.rock, self.high, self.up);
        self.rock.step(0.0, 700.0, 16.0);
        for e in r.events() {
            match e.sound {
                Sound::Tap => self.rock.v = 9.0 * e.hard,
                Sound::Fall | Sound::Shut => self.rock.v = 1.6,
                _ => {}
            }
        }
        let r = r.view();
        // the eye goes up when the lid does, and stays until it lies there again
        let to = (r.lid > 0.0 || r.stage == At::Lift && r.top || r.stage == At::Back && r.age < 215) as u8 as f32;
        self.high += (to - self.high) * 0.09;
        if (to - self.high).abs() < 0.002 {
            self.high = to;
        }
        self.up = (self.up + if r.slip() { 0.05 } else { -0.10 }).clamp(0.0, 1.0);
        if r.stage != self.stage {
            self.from = self.last.filter(|_| r.stage == At::Back).map(|m| (r.age, m));
            self.stage = r.stage;
        }
        self.last = self.capsule(r);
        match (r.stage, self.last) {
            (At::Lift | At::Back, Some(m)) => self.goes = m.point([0.0; 3]),
            (At::Hand | At::Open, _) => self.goes = HAND,
            _ => {}
        }
        was != self.rock || high != self.high || up != self.up
    }
    fn act(&mut self, a: &Action, out: &mut Vec<Intent>) -> Option<Want> {
        // the drawn song plays now, and the queue goes on behind it
        if let (Action::Prize(_), Some(s), 1..) = (a, self.song, self.rows) {
            match self.now {
                (id, Playing::Paused) if id == s => out.push(Intent::Toggle),
                (id, Playing::Yes | Playing::Loading) if id == s => {}
                _ => out.extend([Intent::Push(s, true), Intent::Play(Shelf::Queue, self.row)]),
            }
        }
        None
    }
    fn takes_b(&self, r: &Capsule) -> bool {
        held(r.view())
    }
    fn put_down(&mut self, r: &mut Capsule) {
        r.put_away();
    }
    fn stands(&self, r: &Capsule) -> bool {
        let r = r.view();
        r.taken.is_none() && r.crank == 0.0 && r.lid == 0.0
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Tooth | Sound::Knock | Sound::Roll | Sound::Flick | Sound::Bottom => 45,
            Sound::Wind | Sound::Flap | Sound::Fall | Sound::Open => 65,
            _ => 120,
        }
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Tooth => (&snd::TOOTH, 0.55, 0.03),
            Sound::Release => (&snd::CLUNK, 0.6, 0.03),
            Sound::Stop => (&snd::CLUNK, 0.4, 0.04),
            Sound::Coin => (&snd::COIN, 0.5, 0.03),
            Sound::Knock => (&snd::BALL, 0.45, 0.08),
            Sound::Fall | Sound::Roll => (&snd::BALL, 0.6, 0.05),
            Sound::Flap => (&snd::FLAP, 0.55, 0.05),
            Sound::Open => (&snd::FLAP, 0.45, 0.04),
            Sound::Wind => (&snd::CREAK, 0.5, 0.06),
            Sound::Snap => (&snd::POP, 0.65, 0.04),
            Sound::Paper => (&snd::PAPER, 0.5, 0.05),
            Sound::Flick => (&snd::BITS, 0.4, 0.06),
            Sound::Bottom => (&snd::BITS, 0.5, 0.05),
            Sound::Tap | Sound::Shut => (&snd::CASE, 0.55, 0.04),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    /// The far edge of the mat, and the coins that lie on it
    fn beside(&mut self, r: &Capsule, e: &mut Easel) {
        let on = e.eye.before(&Mat::ONE);
        let p =
            [(-30.0, 24.3), (30.0, 24.3), (-30.0, 13.0), (30.0, 13.0)].map(|(x, y)| e.eye.spot(&on, [x, y, STANDS]));
        let (c, none) = (room::GROUND, room::GROUND.fade(0.0));
        e.l.quad(Tex::NONE, Blend::Alpha, p.map(|p| (p.0, p.1)), [(0.0, 0.0); 4], [c, c, none, none], p.map(|p| p.2));
        let at = moved(PILE);
        if seen(e, &at, [-0.8, -0.8, 0.0], [0.8, 0.8, 0.3]) {
            e.shadow(&art::ROUND, (0.62, 0.62), &at, 0.002, 0.0, 0.5);
            e.look(CHROME);
            e.mesh(art::PILE, art::ATLAS, &at);
            let flip = r.view().flip;
            if flip > 0.0 {
                // twice around in the air
                let up = Mat::moved(0.0, 0.0, ON_PILE - 0.07 + 0.9 * bump(flip));
                e.mesh(art::COIN, art::ATLAS, &(at * up * Mat::turn_x(2.0 * TAU * flip)));
            }
        }
        self.stood(e, r.view().fold);
    }
    fn draw(&mut self, r: &Capsule, e: &mut Easel) {
        // before the coins: a shadow darkens whatever is painted already
        if seen(e, &Mat::ONE, [-11.0, -9.0, STANDS], [13.0, 9.0, STANDS]) || !e.mat {
            e.shadow(&art::SHADE, SHADES, &moved(SHADED), STANDS + 0.002, 0.0, 0.60);
        }
        if e.mat {
            self.beside(r, e);
        }
        let r = r.view();
        let lies = Mat::turn_x(-FRAC_PI_2 * lying(e));
        // it rocks on the edge that is down
        let edge = if self.rock.at < 0.0 { -FOOT } else { FOOT };
        let rock =
            Mat::moved(edge, 0.0, STANDS + 0.01) * Mat::turn_y(0.09 * self.rock.at) * Mat::moved(-edge, 0.0, -STANDS);
        let at = lies * rock;
        let capsule = self.capsule(r).map(|p| if matches!(r.stage, At::Drop | At::Tray) { at * p } else { lies * p });
        let capsule = capsule.filter(|p| {
            let [x, y, z] = p.point([0.0; 3]);
            r.spread > 0.0 || seen(e, &Mat::moved(x, y, z), [-1.4, -1.4, -0.9], [1.4, 1.4, 0.9])
        });
        let capsule = capsule.zip(r.taken.map(colour)).map(|(p, cup)| {
            // far away it is one of those in the machine, on its way to the hand a rounder one
            let size = BALL * e.eye.zoom() / -e.eye.before(&p).point([0.0; 3])[2];
            // over the machine it passes so close and so fast that the round one will do longer: there is much to see behind it
            let close = if r.top || r.stage == At::Back { 60.0 } else { 34.0 };
            let near = if e.lower { 2 } else { (size > 20.0) as u8 + (size > close) as u8 };
            (p, cup, near)
        });
        match capsule {
            Some((p, cup, 2)) => _ = self.shell(r, e, &p, cup, true),
            Some((p, ..)) => under(e, &p, BALL),
            None => {}
        }
        self.machine(r, e, &at);
        let mut dome = None;
        match capsule {
            Some((p, cup, 0)) => {
                e.look(SHELL);
                e.mesh(BALLS[cup], art::ATLAS, &p);
            }
            Some((p, cup, 1)) => {
                e.look(SHELL);
                e.l.mesh(art::FARCUP, 0, art::ATLAS, &p, CUPS[cup]);
                e.mesh(art::FARTOP, art::ATLAS, &p);
            }
            Some((p, cup, _)) => dome = Some(self.shell(r, e, &p, cup, false)),
            None => {}
        }
        // what is clear, the nearest last: a capsule that is on its way out lies behind the flap
        let behind = matches!(r.stage, At::Drop | At::Tray) || r.stage == At::Roll && r.out().0[2] < 9.0;
        if let (true, Some(up)) = (behind, &dome) {
            e.look(MILK);
            e.glass(art::DOME, art::MILKY, up);
        }
        if seen(e, &at, [-3.2, -3.9, -5.8], [-0.4, -3.0, -3.6]) {
            e.look(MILK);
            e.glass(art::LEAF, art::SMOKE, &self.flap(r, &at));
        }
        if seen(e, &at, [-3.3, -2.7, FLOOR], [3.3, 2.7, ROOF]) {
            e.look(PANE);
            e.glass(art::GLASS, art::CLEAR, &at);
        }
        if let (false, Some(up)) = (behind, &dome) {
            e.look(MILK);
            e.glass(art::DOME, art::MILKY, up);
        }
    }
}
pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scene>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Intent, Keys};
    use ft_base::Rng;
    use ft_draw::{Cmd, List, Type};
    use ft_toys::capsule::SLIP as SLIP_AT;

    /// Where the trinket and the slip lie on the lower screen, and the capsule in the hand
    const TOY: (f32, f32) = (178.0, 152.0);
    const SLIP: (f32, f32) = (74.0, 100.0);
    const SHUT: (f32, f32) = (150.0, 100.0);

    struct Desk {
        toy: Stage<Scene>,
        demo: Demo,
        now: u64,
        out: Vec<Intent>,
    }
    impl Desk {
        fn new() -> Desk {
            let mut d = Desk { toy: Stage::new(), demo: Demo::new(), now: 1000, out: Vec::new() };
            d.go(Keys(0), None, 20);
            d
        }
        /// Did anything move in the last picture?
        fn step(&mut self, i: Input) -> bool {
            self.now += 17;
            let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: i.tilt, depth: 0.0 };
            self.toy.step(&m, &Input { now: self.now, dt: 17, ..i }, &mut self.out)
        }
        fn go(&mut self, keys: Keys, touch: Option<(f32, f32)>, frames: usize) {
            for _ in 0..frames {
                self.step(Input { keys, touch, ..Input::default() });
            }
        }
        fn tap(&mut self, p: (f32, f32), wait: usize) {
            self.go(Keys(0), Some(p), 3);
            self.go(Keys(0), None, wait);
        }
        fn view(&self) -> &Machine {
            self.toy.rules().view()
        }
        fn stage(&self) -> At {
            self.view().stage
        }
        fn turn(&mut self) {
            for i in 0..80 {
                let (s, c) = sin_cos(0.2 - i as f32 * 0.078);
                self.go(Keys(0), Some((230.0 + 40.0 * c, 84.0 - 40.0 * s)), 1);
            }
            self.go(Keys(0), None, 60);
        }
        fn to(&mut self, stage: At) {
            for _ in 0..40 {
                match self.stage() {
                    s if s == stage => return,
                    At::Ready => self.turn(),
                    At::Hand => self.go(Keys::A, None, 40),
                    _ => self.go(Keys::A, None, 2),
                }
                self.go(Keys(0), None, 46);
            }
            panic!("{stage:?} was not reached: {:?}", self.stage());
        }
        /// What was asked of the player since the last time, and the player does it
        fn asked(&mut self) -> Vec<Intent> {
            let out = core::mem::take(&mut self.out);
            let out: Vec<_> = out
                .into_iter()
                .filter(|o| !matches!(o, Intent::Sound(..) | Intent::Sensors(_) | Intent::Keep(..)))
                .collect();
            out.iter().for_each(|o| self.demo.obey(o));
            out
        }
        fn drawn(&mut self, lower: bool) -> List {
            let (mut l, mut t) = (List::default(), Type::default());
            let m = Moment { model: &self.demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
            if lower {
                self.toy.bottom(&m, &mut l, &mut t);
            } else {
                self.toy.top(&m, &mut l, &mut t);
            }
            l
        }
    }
    fn shows(l: &List, what: Tex) -> bool {
        l.cmds.iter().any(|c| matches!(c, Cmd::Mesh { mesh, .. } if *mesh == what))
    }
    fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
        libm::sqrtf((0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i])).sum())
    }

    #[test]
    fn a_pen_draws_a_song_that_plays_and_the_queue_goes_on() {
        let mut d = Desk::new();
        d.turn();
        assert_eq!(d.stage(), At::Tray);
        d.tap((95.0, 140.0), 45);
        assert_eq!(d.stage(), At::Front);
        d.tap((100.0, 178.0), 50);
        assert_eq!(d.stage(), At::Hand);
        for i in 0..20 {
            d.go(Keys(0), Some((130.0 + 4.0 * i as f32, 110.0)), 1);
        }
        d.go(Keys(0), None, 70);
        assert_eq!(d.stage(), At::Open);
        let song = d.toy.thing.song.expect("a song is on the slip");
        assert!(!d.toy.thing.title.is_empty() && d.toy.thing.album.is_some());
        // the trinket hops, the slip plays its song
        d.tap(TOY, 4);
        assert!(d.view().hop > 0.0);
        assert_eq!(d.asked(), []);
        d.tap(SLIP, 4);
        let asked = d.asked();
        assert!(matches!(asked[..], [Intent::Push(s, true), Intent::Play(Shelf::Queue, _)] if s == song), "{asked:?}");
        assert_eq!(crate::Model::now(&d.demo).title, d.toy.thing.title);
        // B shuts it, and only then leaves
        d.go(Keys::B, None, 3);
        d.go(Keys(0), None, 280);
        assert!(!d.toy.back() && d.stage() == At::Ready && d.toy.rules().rest());
        d.go(Keys::Y, None, 3);
        d.go(Keys(0), None, 70);
        assert_eq!((d.stage(), d.toy.thing.song), (At::Hand, Some(song)));
    }
    #[test]
    fn the_slip_before_the_machine_brings_the_last_capsule_back() {
        let mut d = Desk::new();
        assert!(!shows(&d.drawn(true), art::SLIP_UP), "nothing has been drawn yet");
        d.to(At::Open);
        let song = d.toy.thing.song;
        d.go(Keys::B, None, 3);
        d.go(Keys(0), None, 320);
        assert!(d.stage() == At::Ready && shows(&d.drawn(true), art::SLIP_UP));
        // where it is seen is where it is touched
        let eye = LOWER[0].hold(0.0).view();
        for (x, y, z) in [(0.0, 0.0, 0.35), (-0.45, -0.1, 0.55), (0.45, -0.1, 0.55), (0.0, -0.55, 0.0)] {
            let [x, y, z] = eye.point((moved(STOOD) * Mat::turn_z(-0.14)).point([x, y, z]));
            let p = (160.0 - x / z * room::ZOOM[1], 120.0 + y / z * room::ZOOM[1]);
            let at = d.toy.thing.place(d.toy.rules(), p);
            let [a, b, w, h] = SLIP_AT;
            assert!((at.0 - a).abs() < w && (at.1 - b).abs() < h, "{p:?} {at:?}");
            assert!(d.toy.thing.has(d.toy.rules(), at));
        }
        let [x, y, z] = eye.point(STOOD);
        d.tap((160.0 - x / z * room::ZOOM[1], 114.0 + y / z * room::ZOOM[1]), 70);
        assert_eq!((d.stage(), d.toy.thing.song), (At::Hand, song));
        assert_eq!(d.toy.thing.up, 0.0);
    }
    #[test]
    fn a_slip_that_is_tapped_again_and_again_does_not_fill_the_queue() {
        let mut d = Desk::new();
        d.to(At::Open);
        d.go(Keys(0), None, 40);
        d.asked();
        let was = d.demo.queue.len();
        for _ in 0..10 {
            d.tap(SLIP, 30);
            d.asked();
        }
        assert_eq!(d.demo.queue.len(), was + 1);
        assert_eq!(crate::Model::now(&d.demo).title, d.toy.thing.title);
        // it stands still: then the slip lets it go on
        d.demo.state = Playing::Paused;
        d.tap(SLIP, 30);
        assert_eq!(d.asked(), [Intent::Toggle]);
        // another song plays meanwhile: the slip still knows its own
        d.demo.obey(&Intent::Next);
        d.go(Keys(0), None, 5);
        assert_ne!(crate::Model::now(&d.demo).title, d.toy.thing.title);
        d.tap(SLIP, 30);
        d.asked();
        assert_eq!(crate::Model::now(&d.demo).title, d.toy.thing.title);
    }
    #[test]
    fn it_can_be_put_back_from_everywhere() {
        for held in [0, 40, 100, 140, 190, 230, 300, 420] {
            let mut d = Desk::new();
            for i in 0..held {
                // A over and over is all it takes
                d.go(if i > 95 && i % 12 < 2 { Keys(0) } else { Keys::A }, None, 1);
            }
            d.toy.hand_in(&mut Vec::new());
            let mut frames = 0;
            while !d.toy.back() {
                d.go(Keys::B, None, 1);
                frames += 1;
                assert!(frames < 100, "after {held}");
            }
            assert!(!super::held(d.view()), "after {held}");
            assert!(d.view().away < 0.05, "after {held}");
        }
    }
    /// B, or the button of the bar, in every moment of a round: the capsule goes on from where it is and nothing is left lying about.
    #[test]
    fn a_capsule_neither_jumps_nor_vanishes_whenever_one_stops() {
        for what in 0..4 {
            for at in (0..230).step_by(3) {
                let mut d = Desk::new();
                d.to(At::Open);
                d.go(Keys::B, None, 2);
                d.go(Keys(0), None, 130);
                if what != 1 {
                    d.go(Keys::Y, None, 2);
                } else {
                    // through the way out instead of the lid
                    d.turn();
                    d.go(Keys::A, None, 2);
                }
                let (mut was, mut aged) = (None, 0);
                for n in 0..at + 150 {
                    let keys = match (what, n) {
                        (0 | 1, n) if (at..at + 2).contains(&n) => Keys::B,
                        // hasty
                        (_, n) if n < at && n % 9 < 2 => Keys::A,
                        _ => Keys(0),
                    };
                    let bar = what == 3 && (at..at + 3).contains(&n);
                    d.go(keys, bar.then_some((20.0, 222.0)), 1);
                    let r = d.view();
                    // who is in a hurry sees it go faster, and never by more than that
                    let hurried = what == 3 || r.age > aged + 1;
                    aged = r.age;
                    let most = if hurried { 4.0 } else { 1.3 };
                    let now = d.toy.thing.capsule(r).map(|m| m.point([0.0; 3]));
                    match (was, now) {
                        (Some(a), Some(b)) => {
                            let way = far(a, b);
                            assert!(way < most, "{what} at {at}, picture {n}: {way} cm, {:?} {}", r.stage, r.age);
                        }
                        // it goes over into one of those in the machine, where that is
                        (Some(a), None) => {
                            let k = (0..20).min_by(|&i, &j| {
                                far(a, ball(r, i).point([0.0; 3])).total_cmp(&far(a, ball(r, j).point([0.0; 3])))
                            });
                            let way = far(a, ball(r, k.unwrap()).point([0.0; 3]));
                            let chute = a[1] < -0.5 && a[2] < -2.0;
                            assert!(way < most.max(1.6) || chute, "{what} at {at}: {way} cm");
                        }
                        _ => {}
                    }
                    was = now;
                    if what == 3 && d.toy.back() {
                        assert!(d.toy.thing.stands(d.toy.rules()), "{at}");
                        break;
                    }
                }
            }
        }
    }
    #[test]
    fn the_upper_eye_never_loses_the_capsule() {
        for top in [false, true] {
            let mut d = Desk::new();
            d.to(At::Open);
            d.go(Keys::B, None, 2);
            d.go(Keys(0), None, 130);
            if top {
                d.go(Keys::Y, None, 2);
            } else {
                d.to(At::Front);
                d.go(Keys::A, None, 2);
            }
            for n in 0..260 {
                d.go(if n == 120 { Keys::B } else { Keys(0) }, None, 1);
                let eye = room::upper(&d.toy.thing.upper(d.toy.rules()));
                if let Some(m) = d.toy.thing.capsule(d.view()) {
                    let (x, y, _) = eye.spot(&eye.before(&Mat::ONE), m.point([0.0; 3]));
                    assert!((30.0..370.0).contains(&x) && (12.0..228.0).contains(&y), "{top} {n}: {x} {y}");
                }
            }
            assert_eq!(d.stage(), At::Ready);
        }
    }
    #[test]
    fn b_on_the_way_to_the_hand_brings_it_back_and_does_not_leave() {
        for (key, wait) in [(Keys::Y, 6), (Keys::Y, 40), (Keys::A, 6), (Keys::A, 20)] {
            let mut d = Desk::new();
            d.to(if key == Keys::A { At::Front } else { At::Open });
            if key == Keys::Y {
                d.go(Keys::B, None, 2);
                d.go(Keys(0), None, 130);
            }
            d.go(key, None, 2);
            d.go(Keys(0), None, wait);
            assert_eq!(d.stage(), At::Lift);
            d.go(Keys::B, None, 4);
            assert_eq!(d.stage(), At::Back);
            d.go(Keys(0), None, 300);
            assert!(!d.toy.back() && d.stage() == At::Ready && d.toy.rules().rest());
        }
    }
    /// The finger trembles by a point all the time, and comes down anywhere on what it wants.
    #[test]
    fn sixty_rounds_with_a_trembling_pen() {
        let (mut d, mut rng) = (Desk::new(), Rng::new(7));
        let mut songs = Vec::new();
        for round in 0..60 {
            let (r, x0, y0) = (rng.range(24.0, 46.0), rng.range(-6.0, 6.0), rng.range(-6.0, 6.0));
            let (n, from) = (rng.range(45.0, 140.0), rng.range(0.0, TAU));
            for i in 0..=n as usize {
                let (s, c) = sin_cos(from - i as f32 / n * (TAU + 0.12));
                let shake = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                let p = (230.0 + x0 + r * c + shake.0, 84.0 + y0 - r * s + shake.1);
                d.go(Keys(0), Some(p), 1);
            }
            d.go(Keys(0), None, 60);
            assert_eq!(d.stage(), At::Tray, "round {round}");
            let mut tap = |d: &mut Desk, (x, y): (f32, f32), wide: f32, wait: usize| {
                let (x, y) = (x + rng.range(-wide, wide), y + rng.range(-wide, wide));
                for _ in 0..8 {
                    let p = (x + rng.range(-1.0, 1.0), y + rng.range(-1.0, 1.0));
                    d.go(Keys(0), Some(p), 1);
                }
                d.go(Keys(0), None, wait);
            };
            tap(&mut d, (95.0, 140.0), 20.0, 45);
            assert_eq!(d.stage(), At::Front, "round {round}");
            tap(&mut d, (100.0, 180.0), 14.0, 50);
            for n in 0..6 {
                if d.stage() == At::Open {
                    break;
                }
                assert!(n < 4 && d.stage() == At::Hand, "round {round}: {:?}", d.stage());
                tap(&mut d, SHUT, 50.0, 14);
            }
            d.go(Keys(0), None, 60);
            d.asked();
            tap(&mut d, SLIP, 30.0, 30);
            assert!(d.asked().len() <= 2, "round {round}");
            assert_eq!(crate::Model::now(&d.demo).title, d.toy.thing.title, "round {round}");
            songs.push(d.toy.thing.song);
            tap(&mut d, TOY, 20.0, 90);
            d.go(Keys::B, None, 2);
            d.go(Keys(0), None, 130);
            assert_eq!(d.stage(), At::Ready, "round {round}");
            assert!(d.view().caps.is.iter().all(|&k| k == 1), "round {round}");
            d.out.clear();
        }
        assert!(songs.windows(2).all(|w| w[0] != w[1]) && songs.iter().all(|s| s.is_some()));
        d.go(Keys(0), None, 400);
        assert!(d.toy.rules().rest());
    }
    #[test]
    fn sixty_turns_leave_all_capsules_in_it() {
        let mut d = Desk::new();
        for i in 0..60 {
            d.go(Keys::A, None, 95);
            for _ in 0..14 {
                d.go(Keys(0), None, 12);
                if d.stage() == At::Ready {
                    break;
                }
                d.go(Keys::A, None, 30);
            }
            d.go(Keys(0), None, 120);
            assert_eq!(d.stage(), At::Ready, "round {i}");
            assert!(d.view().caps.is.iter().all(|&k| k == 1), "round {i}");
            d.out.clear();
        }
        d.go(Keys(0), None, 400);
        assert!(d.toy.rules().rest());
    }
    /// Everything at once: pen, buttons, tilt, songs that change and a library that comes and goes. Left alone, it stands as before.
    #[test]
    fn whatever_a_child_does_it_comes_to_rest() {
        for seed in 0..12 {
            let (mut d, mut rng) = (Desk::new(), Rng::new(seed));
            let (mut pen, mut keys, mut tilt) = (None, Keys(0), (0.0, 0.0));
            for n in 0..6000 {
                if rng.below(14) == 0 {
                    let p = (rng.range(0.0, 320.0), rng.range(0.0, 205.0));
                    pen = (rng.below(3) > 0).then_some(p);
                }
                if let Some(p) = &mut pen {
                    let way = rng.range(-9.0, 9.0);
                    *p = ((p.0 + way).clamp(0.0, 319.0), (p.1 + rng.range(-9.0, 9.0)).clamp(0.0, 204.0));
                }
                if rng.below(9) == 0 {
                    let some = [Keys::A, Keys::X, Keys::Y, Keys(0), Keys(0), Keys::A | Keys::X, Keys::B];
                    keys = some[rng.below(some.len() as u32) as usize];
                    // B belongs to the toy only while something is in the hand
                    if keys == Keys::B && !d.toy.thing.takes_b(d.toy.rules()) {
                        keys = Keys(0);
                    }
                }
                if !d.toy.thing.takes_b(d.toy.rules()) && keys == Keys::B {
                    keys = Keys(0);
                }
                if rng.below(40) == 0 {
                    tilt = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                }
                if n % 500 == 250 {
                    // the library is read anew
                    d.toy.thing.rows = 0;
                }
                if n % 170 == 0 {
                    d.demo.obey(&Intent::Next);
                }
                d.step(Input { keys, touch: pen, tilt, ..Input::default() });
                d.out.clear();
                let r = d.view();
                let gone = r.caps.is.iter().filter(|&&k| k == CAP_OUT as u8).count();
                assert!(gone <= r.taken.is_some() as usize, "{seed} {n}: {gone}");
                assert!(r.twist.abs() < 1.3 && (0.0..6.3).contains(&r.crank) && r.flap < 1.6, "{seed} {n}");
                assert!(r.caps.p.iter().all(|p| p.iter().all(|v| v.abs() < 30_000)), "{seed} {n}");
                if n % 97 == 0 {
                    let spots = [d.drawn(false), d.drawn(true)];
                    assert!(spots.iter().all(|l| l.mats.iter().all(|m| m.0.iter().flatten().all(|v| v.is_finite()))));
                }
            }
            assert!(!d.toy.back());
            d.demo.state = Playing::Paused;
            d.go(Keys(0), None, 1200);
            assert!(d.toy.rules().rest(), "{seed}: {:?} {} {}", d.stage(), d.view().crank, d.view().slot);
            assert!(!d.step(Input::default()), "{seed}: nothing moves, so nothing is painted");
        }
    }
    #[test]
    fn a_blank_asks_for_nothing_and_stays_blank() {
        // drawn while the library was empty; now there are songs
        let mut r = Capsule::new();
        r.prizes(0);
        r.keys(ft_toys::A);
        (0..130).for_each(|_| r.step(&ft_toys::Tune::default()));
        assert_eq!(r.view().last, Some(ft_toys::capsule::BLANK));
        let (demo, mut scene, mut out) = (Demo::new(), Scene::default(), Vec::new());
        scene.feed(&mut r, &Moment { model: &demo, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 });
        assert!(scene.rows > 0 && scene.song.is_none() && scene.title.is_empty());
        assert!(scene.act(&Action::Prize(ft_toys::capsule::BLANK), &mut out).is_none() && out.is_empty());
    }
    #[test]
    fn the_slip_keeps_its_song_when_other_songs_come_or_go() {
        let mut d = Desk::new();
        d.to(At::Open);
        let (song, title) = (d.toy.thing.song.unwrap(), d.toy.thing.title.clone());
        let other = |name: &str| crate::demo::Song { name: name.into(), ..Demo::new().songs[0].clone() };
        let row =
            |d: &Desk| crate::Model::row(&d.demo, Shelf::Songs, d.view().last.unwrap()).map(|r| String::from(r.name));
        let again = |d: &mut Desk| {
            d.demo.sort();
            d.demo.stamp += 1;
            d.go(Keys(0), None, 2);
        };
        // new ones before it in the order of the shelf: the same numbers behind their names
        for name in ["0", "1", "2"] {
            d.demo.songs.push(other(name));
        }
        again(&mut d);
        assert_eq!((d.toy.thing.song, &d.toy.thing.title, row(&d).as_ref()), (Some(song), &title, Some(&title)));
        // made anew: other numbers too
        d.demo.songs.insert(0, other("3"));
        d.demo.songs.iter_mut().filter(|s| s.name == "2").for_each(|s| s.name = "4".into());
        again(&mut d);
        assert_eq!((d.toy.thing.song, &d.toy.thing.title, row(&d).as_ref()), (Some(song + 1), &title, Some(&title)));
        // all of them are being read: it says what it said, and nothing can be played
        let songs = core::mem::take(&mut d.demo.songs);
        d.demo.queue.clear();
        again(&mut d);
        assert_eq!((&d.toy.thing.title, d.view().last.is_some()), (&title, true));
        assert!(d.toy.thing.act(&Action::Prize(0), &mut d.out).is_none());
        assert!(d.asked().is_empty());
        d.demo.songs = songs;
        again(&mut d);
        assert_eq!((d.toy.thing.song, row(&d).as_ref()), (Some(song + 1), Some(&title)));
        // it is gone from the card: the slip does not turn into another one
        d.demo.songs[song as usize + 1].name = "5".into();
        again(&mut d);
        assert_eq!((d.toy.thing.song, &d.toy.thing.title), (None, &title));
    }
    #[test]
    fn what_is_printed_on_it_speaks_the_language_of_the_player() {
        for korean in [true, false] {
            let mut d = Desk::new();
            d.demo.status.language = if korean { 1 } else { 2 };
            for lower in [false, true] {
                let l = d.drawn(lower);
                assert!(shows(&l, art::BODY));
                assert_eq!(shows(&l, art::PRINT_EN), !korean);
            }
        }
    }
    #[test]
    fn a_coin_is_seen_in_the_slot_only_while_one_is_in_it() {
        let mut d = Desk::new();
        assert!(shows(&d.drawn(true), art::COIN));
        d.to(At::Tray);
        assert!(!shows(&d.drawn(true), art::COIN));
        d.to(At::Open);
        d.go(Keys::B, None, 2);
        // the next one is on its way as soon as the capsule is back
        d.go(Keys(0), None, 75);
        assert!(shows(&d.drawn(true), art::COIN));
        // the last prize costs nothing
        d.go(Keys(0), None, 60);
        d.go(Keys::Y, None, 2);
        d.go(Keys(0), None, 10);
        assert!(shows(&d.drawn(true), art::COIN));
    }
    #[test]
    fn a_tap_on_the_coins_flicks_them_and_does_not_knock_at_the_machine() {
        let mut d = Desk::new();
        d.demo.state = crate::model::Playing::Paused;
        d.out.clear();
        d.tap((282.0, 196.0), 3);
        assert!(d.toy.rules().view().flip > 0.0 && d.toy.rules().view().caps.asleep);
        d.tap((282.0, 196.0), 60);
        assert!(d.toy.rules().view().flip == 0.0);
    }
    #[test]
    fn a_way_from_one_place_to_another_keeps_its_shape() {
        let all = [
            Mat::ONE,
            Mat::turn_x(3.1),
            Mat::moved(1.0, 2.0, 3.0) * Mat::turn_z(-2.0),
            Mat::turn_y(core::f32::consts::PI),
            Mat::turn_x(TIPPED) * Mat::turn_y(0.4) * Mat::turn_z(2.5),
        ];
        for a in &all {
            for b in &all {
                for k in 0..=8 {
                    let m = between(a, b, k as f32 / 8.0);
                    let [x, y, z] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|d| m.direction(d));
                    let dot = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f32>();
                    assert!([x, y, z].iter().all(|v| (dot(*v, *v) - 1.0).abs() < 1e-3), "{a:?} {b:?} {k}");
                    assert!(dot(x, y).abs() < 1e-3 && dot(y, z).abs() < 1e-3 && dot(x, z).abs() < 1e-3);
                }
                let near = |a: &Mat, b: &Mat| (0..12).all(|i| (a.0[i / 4][i % 4] - b.0[i / 4][i % 4]).abs() < 1e-3);
                assert!(near(&between(a, b, 0.0), a) && near(&between(a, b, 1.0), b), "{a:?} {b:?}");
            }
        }
    }
    /// Under the finger is what is seen there.
    #[test]
    fn slip_trinket_and_capsule_are_where_the_finger_finds_them() {
        let mut d = Desk::new();
        let place = |d: &Desk, p: [f32; 3]| {
            let eye = room::lower(&d.toy.thing.lower(d.toy.rules()));
            let (x, y, _) = eye.spot(&eye.before(&Mat::ONE), p);
            let (x, y) = d.toy.thing.place(d.toy.rules(), (x, y));
            (x * THIRD, y * THIRD)
        };
        d.to(At::Hand);
        d.go(Keys(0), None, 90);
        let (x, y) = place(&d, HAND);
        assert!(x.abs() < 0.05 && y.abs() < 0.05, "{x} {y}");
        d.to(At::Open);
        d.go(Keys(0), None, 90);
        for [a, b] in [[CARD[0], CARD[1]], [TRINKET[0], TRINKET[1]]] {
            let (x, y) = place(&d, [HAND[0] + a * THIRD, HAND[1] + b * THIRD, STANDS]);
            assert!((x - a * THIRD).abs() < 0.05 && (y - b * THIRD).abs() < 0.05, "{x} {y}");
        }
    }
}
