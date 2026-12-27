// SPDX-License-Identifier: MIT
//! The folding telephone. Rules and movement: `crates/toys/src/phone.rs`, `handset.rs`. Shapes and colours: art/phone.
//! The lower screen shows the keys from straight above, the upper one the whole telephone: the lid comes towards the eye as it
//! opens, and the eye goes near to its display. Y steps back, then both screens show all of it.
use super::{
    room::{self, smooth, Hold, Spring, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{phone as art, phone_snd as snd},
    model::Playing,
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, vec, vec::Vec};
use core::f32::consts::PI;
use ft_draw::{Blend, Fill, Font, Look, Mat, Rgba, Tex, Type, Upload};
use ft_toys::{
    body::Motion,
    handset::{Glyph, PIXELS},
    phone::{Phone, KEYS},
    Event, Sound,
};

/// Measures in cm, as in art/phone/make.py: half of the shell, its length, where the keys stand, the pin of the lid (y, z)
const HALF: f32 = 2.35;
const LONG: f32 = 9.3;
const PLATE: f32 = 0.525;
const PIN: (f32, f32) = (0.16, 0.62);
const TALL: f32 = 8.85;
/// How far a key goes down
const WAY: f32 = 0.13;
/// The tube of the aerial on the right edge
const TAIL: [f32; 3] = [2.47, 0.03, 0.02];
const BEAD: f32 = 0.235;
/// Where the strap begins in the rules
const EYE: (f32, f32) = (-2.34, -0.42);
/// The rows of keys that are drawn at once while none of them is pressed: first key, mesh
const ROWS: [(usize, usize, Tex); 6] = [
    (0, 3, art::ROW1),
    (3, 3, art::ROW2),
    (6, 3, art::ROW3),
    (9, 3, art::ROW4),
    (12, 3, art::CALLS),
    (15, 4, art::SOFT),
];
const ONE: [Tex; 19] = [
    art::KEY0,
    art::KEY1,
    art::KEY2,
    art::KEY3,
    art::KEY4,
    art::KEY5,
    art::KEY6,
    art::KEY7,
    art::KEY8,
    art::KEY9,
    art::KEY10,
    art::KEY11,
    art::KEY12,
    art::KEY13,
    art::KEY14,
    art::KEY15,
    art::KEY16,
    art::KEY17,
    art::KEY18,
];
const RING: usize = 19;
const OK: usize = 20;
const BEADS: [Tex; 5] = [art::BEAD0, art::BEAD1, art::BEAD2, art::BEAD3, art::BEAD4];

/// Screens of the telephone, as in crates/toys/c/phone.h
const TALK: i32 = 3;
const MUSIC: i32 = 9;
const CALLING: i32 = 2;

/// What hangs from its strap, by `Display::charm`; nothing from the third on
const PENDANTS: [Tex; 2] = [art::STAR, art::HEART];
/// Its beads are so far apart
const LINK: f32 = 0.5;

/// What it rings with: sixteenths, half tones above c''; `R` rests. And the chord of each bar
const R: i8 = 99;
#[rustfmt::skip]
const LEAD: [i8; 64] = [
    -8, R, -5, R, 0, R, R, -1, -3, R, -5, R, -8, R, R, R, -7, R, -3, R, 2, R, R, 0, -1, R, -3, R, -5, R, R, R,
    4, R, 4, R, 2, R, 0, R, -3, R, R, 0, -5, R, R, R, -7, R, -3, R, 0, R, -1, R, -5, R, -1, R, 0, R, R, R,
];
const CHORDS: [[i8; 3]; 4] = [[0, 4, 7], [2, 5, 9], [-3, 0, 4], [-5, -1, 2]];
/// Which note of the chord, or which drum from 3 on: deep, snare, tick
#[rustfmt::skip]
const UNDER: [i8; 16] = [0, R, 5, 1, 4, R, 2, R, 0, R, 3, 1, 4, R, 2, R];
/// Half tones above the lowest key when the keys are a piano
const SCALE: [i8; 12] = [0, 2, 4, 5, 7, 9, 11, 12, 14, 16, 17, 19];

const CM: f32 = 22.0;
/// Its two displays: inside 128 x 128 points, outside 48 x 27 in the corner of 64 x 32
const INNER: Tex = Tex::page(0);
const OUTER: Tex = Tex::page(1);
const ROW: usize = 256;

/// A display shines by itself.
const GLOW: Look =
    Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };
/// Keys with their lamps on: bright by themselves, and still round
const LAMPS: Look = Look { around: [0.74; 3], key_rgb: [0.26; 3], fill_rgb: [0.04; 3], mirror: 0.25, ..PLASTIC };
const PANE: Look = Look { shine: 0.35, mirror: 0.45, facing: 0.03, ..room::PANE };

/// What only the eye sees
pub struct Shown {
    /// 0 the whole telephone, 1 near to its display and its keys
    near: Spring,
    /// The eye follows the lid, slower than that: 0 it looks at the folded telephone, 1 at the open one
    eye: Spring,
    /// The light of the display
    glow: Spring,
    /// Where the hinge is seen below, and points to the centimetre. It stays while a finger lies on the telephone: the picture
    /// follows the lid, and the finger that holds that would move by itself.
    hand: ((f32, f32), f32),
    /// Points of both displays, and those that the picture chip has
    dots: Box<[u16; PIXELS]>,
    held: Vec<u16>,
    letters: Letters,
    made: bool,
    /// Painted since the picture chip got its points
    fresh: bool,
    /// The displays have to be painted again; a picture of the whole was asked for because of that
    stale: bool,
    asked: bool,
    frames: u8,
    told: Option<(bool, u8)>,
    /// All that is seen of the rules beside the displays, as one number, and whether the last step left it as it was
    looks: (u32, bool),
    /// What can change on a display while the telephone sleeps: song, whether it plays, minute, second
    says: (u32, bool, u8, u32),
    ear: Ear,
    /// While the hand turns the telephone, the strap hangs from it: where its weight goes, and the direction of its upper and of
    /// its lower end
    pull: [f32; 3],
    basis: [[f32; 3]; 3],
    hangs: [[Spring; 3]; 2],
}
/// What its sounds need to know
#[derive(Default)]
struct Ear {
    pitch: f32,
    /// The key that went down last, the note of its own melody, the step of the one it came with, frames since that step
    key: usize,
    note: i32,
    step: usize,
    quiet: u8,
    /// Its screen, and frames since that came up; the second of the clock
    screen: i32,
    since: u32,
    sec: u8,
    /// Frames until the next piece of a sound that goes on
    hum: u8,
    far: u8,
    whip: f32,
    slides: bool,
}
fn looks(r: &Phone, frame: u8) -> u32 {
    let v = r.view();
    let floats = [v.lid.a, v.roll.a, v.whip, v.side, v.lean[0], v.lean[1]];
    let signs = [v.pressed.map_or(99, u32::from), v.thumb as u32, if v.display.buzz > 0 { frame as u32 } else { 256 }];
    let beads = v.beads.p.iter().flatten().map(|&x| x as u32);
    let all = floats.iter().chain(&v.depth).map(|x| x.to_bits()).chain(signs).chain(beads);
    all.fold(0, |h: u32, x| (h.rotate_left(5) ^ x).wrapping_mul(0x9E37_79B9))
}
pub(super) fn half_tones(n: i8) -> f32 {
    libm::exp2f(n as f32 / 12.0)
}
/// Always the same one out of a row of sounds
fn only(all: &'static [u16], k: usize) -> &'static [u16] {
    all.get(k..k + 1).unwrap_or(&[])
}
impl Default for Shown {
    fn default() -> Self {
        Shown::with(vec![0; PIXELS].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()))
    }
}
impl Shown {
    fn with(dots: Box<[u16; PIXELS]>) -> Shown {
        Shown {
            near: Spring { at: 1.0, v: 0.0 },
            eye: Spring::default(),
            glow: Spring { at: 1.0, v: 0.0 },
            hand: (Self::SPOT, Self::CM),
            dots,
            held: Vec::new(),
            made: false,
            letters: Letters::default(),
            fresh: true,
            stale: true,
            asked: false,
            looks: (0, false),
            frames: 0,
            told: None,
            says: (0, false, 0, 0),
            ear: Ear::default(),
            pull: [0., -912., -353.],
            basis: Motion::default().rotation,
            hangs: [DOWN.map(|at| Spring { at, v: 0.0 }); 2],
        }
    }
}
/// On the mat the strap runs towards the hand.
const DOWN: [f32; 3] = [0.0, -1.0, 0.0];
/// The box around a telephone with half its width, the length of its lower half and of its lid, `open` from 0 to 1
pub(super) fn solid(open: f32, half: f32, long: f32, lid: f32) -> Solid {
    let (s, c) = ft_draw::mat::sin_cos((180.0 - 155.0 * open) * PI / 180.0);
    let (y, z) = (0.16 + c * lid, 0.62 + s * lid);
    let ([y0, y1], [z0, z1]) = ([-long, y.max(0.6)], [-0.55, (z + 0.35).max(1.35)]);
    Solid { middle: [0.0, (y0 + y1) / 2.0, (z0 + z1) / 2.0], half: [half, (y1 - y0) / 2.0, (z1 - z0) / 2.0] }
}
/// 0 folded, 1 open
fn open(r: &Phone, e: &Easel) -> f32 {
    // the hand folds it before it is laid into the drawer
    let folds = e.ground.as_ref().map_or(1.0, |g| smooth((g.there - 0.05) / 0.9));
    r.view().lid.a / 155.0 * folds
}
/// The letters of a display, as they were taken out of the font. That is the dearest part of painting one: each line is measured
/// before it is written, and the same lines come again with every step of the clock and of a title that runs.
#[derive(Default)]
pub(super) struct Letters {
    all: Vec<(char, u8, Glyph)>,
    /// How many more may be taken out for this painting, if that is not to take long, and whether one was left out for that
    left: Option<u8>,
    short: bool,
}
impl Letters {
    /// More than any screen of the two telephones has
    const MOST: usize = 96;
    /// Before each painting
    pub(super) fn most(&mut self, n: Option<u8>) -> &mut Letters {
        (self.left, self.short) = (n, false);
        self
    }
    pub(super) fn short(&self) -> bool {
        self.short
    }
    pub(super) fn get(&mut self, t: &Type, c: char, size: u8) -> Glyph {
        if let Some(l) = self.all.iter().find(|l| (l.0, l.1) == (c, size)) {
            return l.2;
        }
        let mut g = Glyph::default();
        if self.left == Some(0) {
            self.short = true;
            return g;
        }
        self.left = self.left.map(|n| n - 1);
        let (step, left) = t.dots(if size > 12 { Font::Title } else { Font::Body }, c, &mut g.rows);
        (g.width, g.left) = (step.clamp(0, 16) as u8, left.max(-16) as i8);
        // one that is still on its way from the card is asked for again
        if !t.waits() {
            if self.all.len() >= Self::MOST {
                self.all.clear();
            }
            self.all.push((c, size, g));
        }
        g
    }
}
/// `h` rows of a display from `y0` on (blue 5, green 5, red 5 from the top) as RGB565 in tiles
#[optimize(speed)]
pub(super) fn tiles(dots: &[u16], (x0, y0): (usize, usize), w: usize, h: usize) -> Vec<u8> {
    // Both LCDs have complete 256-point rows, even at the foot of the glass.
    // Pack adjacent colours together and write them directly in chip order.
    let mut out = vec![0; w * h * 2];
    let strips = dots[y0 * ROW..].as_chunks::<{ 8 * ROW }>().0.iter();
    for (strip, dest) in strips.zip(out.chunks_exact_mut(16 * w)) {
        for (x, tile) in dest.as_chunks_mut::<128>().0.iter_mut().enumerate() {
            let from = x0 + 8 * x;
            let block = &strip[from..from + 7 * ROW + 8];
            let pairs = tile.as_chunks_mut::<4>().0;
            for (y, base) in [0, 1, 4, 5, 16, 17, 20, 21].into_iter().enumerate() {
                let row = &block[y * ROW..y * ROW + 8];
                // Neighbouring pixels share one conversion. Most of the background repeats that pair.
                let dots = |i: usize| u32::from(row[i]) | u32::from(row[i + 1]) << 16;
                let pair =
                    |v: u32| ((v & 0x001F_001F) << 11 | (v & 0x03E0_03E0) << 1 | (v >> 10 & 0x001F_001F)).to_le_bytes();
                let (a, b, c, d) = (dots(0), dots(2), dots(4), dots(6));
                let first = pair(a);
                pairs[base] = first;
                if a == b && a == c && a == d {
                    pairs[base + 2] = first;
                    pairs[base + 8] = first;
                    pairs[base + 10] = first;
                } else {
                    pairs[base + 2] = pair(b);
                    pairs[base + 8] = pair(c);
                    pairs[base + 10] = pair(d);
                }
            }
        }
    }
    out
}

impl Shown {
    fn above(&self, r: &Phone) -> f32 {
        if (r.view().display.charm as usize) < PENDANTS.len() {
            smooth(r.weight()[1] * 1.5)
        } else {
            0.
        }
    }
    /// Where the hinge is on the lower screen while that shows all of it
    const FAR: (f32, f32) = (166.0, 102.0);
    /// The lid turns about its pin.
    fn lid(open: f32, at: &Mat) -> Mat {
        *at * Mat::moved(0.0, PIN.0, PIN.1) * Mat::turn_x((180.0 - 155.0 * open) * PI / 180.0)
    }
    fn shadows(&self, open: f32, e: &mut Easel, at: &Mat) {
        let low = *at * Mat::moved(0.0, -LONG / 2.0, 0.0);
        e.shadow(&art::SHADE, (3.95, 6.25), &low, Self::MAT + 0.002, 0.0, 0.62);
        let (s, c) = ft_draw::mat::sin_cos((180.0 - 155.0 * open) * PI / 180.0);
        if c > -0.9 {
            let high = PIN.1 + s * TALL / 2.0;
            let flat = Mat::moved(0.0, PIN.0 + c * TALL / 2.0, 0.0) * Mat::scale(1.0, c.abs().max(0.12), 1.0);
            e.shadow(&art::SHADE, (3.95, 6.25), &(*at * flat), Self::MAT + 0.003, high, 0.55 / (1.0 + 0.22 * high));
        }
    }
    fn keys(&self, r: &Phone, e: &mut Easel, at: &Mat) {
        let v = r.view();
        let lit = v.backlight > 0 && v.display.off == 0;
        let skin = if lit { art::LIT } else { art::DAY };
        e.look(if lit { LAMPS } else { PLASTIC });
        // the lid takes the light away before it lies there
        let dim = 0.42 + 0.58 * smooth(open(r, e) * 2.2);
        let thumb = |k: usize| k == v.thumb as usize;
        let tint = |k: usize| {
            // below the finger it sinks into the shade of the plate
            let g = if lit && !thumb(k) { 0.92 } else { 1.0 } * dim * (1.0 - 0.34 * v.depth[k]) * 255.0;
            Rgba([g as u8, g as u8, (g * if thumb(k) { 1.0 } else { 1.06 }).min(255.0) as u8, 255])
        };
        let plate = *at * Mat::moved(0.0, 0.0, PLATE);
        for (from, n, row) in ROWS {
            if (from..from + n).all(|k| v.depth[k] == 0.0 && !thumb(k)) {
                e.l.mesh(row, 0, skin, &plate, tint(from));
                continue;
            }
            for k in from..from + n {
                let [x, y, ..] = KEYS[k];
                e.l.mesh(ONE[k], 0, skin, &(plate * Mat::moved(x, y, -WAY * v.depth[k])), tint(k));
            }
        }
        let d = v.depth[RING];
        let lean = Mat::turn_y(0.16 * v.lean[0] * d) * Mat::turn_x(-0.16 * v.lean[1] * d);
        let nav = plate * Mat::moved(0.0, KEYS[RING][1], 0.0);
        e.l.mesh(art::RING, 0, skin, &(nav * Mat::moved(0.0, 0.0, -0.05 * d) * lean), tint(RING));
        e.l.mesh(art::OK, 0, skin, &(nav * Mat::moved(0.0, 0.0, -WAY * v.depth[OK])), tint(OK));
    }
    /// The strap lies beside the telephone: what the rules let hang down runs along the mat towards the hand.
    fn beads(&self, r: &Phone, stir: f32) -> [[f32; 3]; 11] {
        let b = &r.view().beads.p;
        let z0 = b[0][2] as f32 / 65536.0;
        core::array::from_fn(|i| {
            let [x, y] = r.bead_at(i, stir);
            let z = b[i][2] as f32 / 65536.0;
            [x, y, Self::MAT + BEAD + (z - z0).abs().min(1.2)]
        })
    }
    /// The strap as it hangs from the hand, outside of the shell
    fn hanging(&self, open: f32) -> [[f32; 3]; 11] {
        let top = if open > 0.5 { PLATE + 0.05 } else { 1.35 };
        let mut at = [EYE.0 - 0.20, EYE.1 - 0.20, 0.0];
        core::array::from_fn(|i| {
            if i > 0 {
                let t = i as f32 / 10.0;
                let d = [0, 1, 2].map(|k| self.hangs[0][k].at * (1.0 - t) + self.hangs[1][k].at * t);
                let long = libm::sqrtf(d.iter().map(|v| v * v).sum()).max(0.1);
                at = [0, 1, 2].map(|k| at[k] + d[k] / long * LINK);
            }
            let [x, y, z] = at;
            let over = x > -HALF - BEAD && (-LONG..0.6).contains(&y);
            let (low, high) = (Self::MAT - BEAD, top + BEAD);
            [
                x,
                y,
                if !over || z < low || z > high {
                    z
                } else if z > 0.0 {
                    high
                } else {
                    low
                },
            ]
        })
    }
    fn strap(&self, r: &Phone, e: &mut Easel) {
        let Some(&pendant) = PENDANTS.get(r.view().display.charm as usize) else { return };
        let mut ends = self.beads(r, e.stir);
        let (away, floor) = (e.away(), Self::MAT + BEAD);
        if away > 0.0 {
            for (a, b) in ends.iter_mut().zip(self.hanging(open(r, e))) {
                *a = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * away);
            }
        }
        let small = |e: &mut Easel, p: [f32; 3], k: f32| {
            let at = Mat::moved(p[0], p[1], 0.0) * Mat::scale(k, k, 1.0);
            let Some((l, eye, up, dark)) = e.floor() else { return };
            let on = eye.before(&at);
            let (dx, dy) = (0.10 + 0.4 * (p[2] - floor + up), -0.07 - 0.3 * (p[2] - floor + up));
            room::sheet(
                l,
                eye,
                &on,
                &art::SPOT,
                (0.0, 1.0),
                (1, 1),
                Blend::Alpha,
                Rgba([6, 22, 24, (150.0 * dark * (1.0 - away)) as u8]),
                &|x, y| [dx + 0.74 * (2.0 * x - 1.0), dy + 0.74 * (1.0 - 2.0 * y), Self::MAT + 0.004],
            );
        };
        // the star hangs by its tip from the last bead
        let (a, b) = (ends[9], ends[10]);
        let turn = libm::atan2f(b[0] - a[0], a[1] - b[1]);
        let up = [-libm::sinf(turn), libm::cosf(turn)];
        let star = [b[0] - 0.30 * up[0], b[1] - 0.30 * up[1]];
        if (e.mat || e.ground.is_some()) && away < 1.0 {
            ends[1..10].iter().for_each(|p| small(e, *p, 1.0));
            small(e, [star[0], star[1], floor], 1.9);
        }
        e.look(PLASTIC);
        // the cord from the eye of the shell to the first bead
        let line = |e: &mut Easel, a: [f32; 3], b: [f32; 3]| {
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let flat = libm::sqrtf(d[0] * d[0] + d[1] * d[1]).max(1e-4);
            let len = libm::sqrtf(flat * flat + d[2] * d[2]);
            let m = Mat::moved(a[0], a[1], a[2])
                * Mat::turn_z(libm::atan2f(-d[0], d[1]))
                * Mat::turn_x(libm::atan2f(d[2], flat))
                * Mat::scale(1.0, len, 1.0);
            e.mesh(art::CORD, art::ATLAS, &m);
        };
        line(e, [EYE.0 - 0.20, EYE.1 - 0.20, 0.0], ends[1]);
        for (i, p) in ends[1..10].iter().enumerate() {
            e.mesh(BEADS[i % 5], art::ATLAS, &Mat::moved(p[0], p[1], p[2]));
        }
        // on the mat it lies flat, from the hand it hangs on as the strap does
        let down = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let tip = -libm::atan2f(down[2], libm::hypotf(down[0], down[1])) * away;
        let z = (Self::MAT + 0.21) * (1.0 - away) + b[2] * away;
        let on = Mat::moved(b[0], b[1], z) * Mat::turn_z(turn) * Mat::turn_x(tip) * Mat::moved(0.0, -0.30, 0.0);
        line(e, a, on.point([0.0, 0.58, 0.0]));
        e.mesh(pendant, art::ATLAS, &on);
    }
}

impl Thing for Shown {
    type Rules = Phone;
    const NUMBER: u8 = super::PHONE;
    const GROUP: u16 = crate::art::PHONE;
    const CM: f32 = CM;
    // half points: the points of the painted keys fall on those of the screen
    const SPOT: (f32, f32) = (160.5, 22.4);
    const FACE: f32 = PLATE + 0.17;
    const MAT: f32 = -0.54;
    // its melody plays two notes at once, eight steps a second
    const LONG: u64 = 110;
    const STILL: f32 = 4.5;
    const QUICK: bool = true;
    const PAD: bool = true;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("끝에 달린 별을 톡 하면 하트가 된다", "Tap the star on its strap: it becomes a heart"),
            w.tr("덮은 채 옆 버튼을 두 번 누르면 벨이 울린다", "Closed, press the side button twice: it rings"),
            w.tr("116에 걸면 시각, *을 길게 누르면 매너 모드", "Call 116 for the time. Hold * for silent mode"),
        ]
        .into()
    }
    /// The star hangs down to where a paper lies below.
    const TIPS_ABOVE: bool = true;
    fn solid(&self, r: &Phone) -> Option<Solid> {
        Some(solid(r.view().lid.a / 155.0, HALF + 0.35, LONG, TALL))
    }
    /// The strap where it hangs
    fn end(&self, r: &Phone) -> Option<[f32; 3]> {
        let v = r.view();
        PENDANTS.get(v.display.charm as usize).map(|_| self.hanging(v.lid.a / 155.0)[10])
    }
    fn swung(&mut self, r: &mut Phone, by: &Motion) {
        self.pull = by.pull;
        self.basis = by.rotation;
        r.shake((by.jolt - 3.0) * 0.06);
    }
    fn upper(&self, r: &Phone) -> Hold {
        let shut = Hold { at: [-1.2, 3.5, -31.0], turn: 0.30, tip: -0.62, side: 0.0, glass: 27.3, eyes: 2.0 };
        // A pendant that falls above the hinge still has to fit beside the folded telephone.
        let shut = shut.to(&Hold { at: [-0.25, 2., -40.], glass: 36.3, ..shut }, self.above(r));
        let whole = Hold { at: [0.0, -0.6, -46.0], turn: 0.42, tip: -0.86, glass: 45.5, eyes: 2.1, ..shut };
        let near = Hold { at: [0.45, -5.95, -17.6], turn: 0.10, tip: -0.60, glass: 19.4, eyes: 1.0, ..shut };
        // A lid held halfway up still stands over the keypad. Approach the glass only as it opens.
        let close = self.near.at * smooth((r.view().lid.a - 85.0) / 65.0);
        let track = self.eye.at.max(smooth((r.view().lid.a - 18.0) / 65.0));
        shut.to(&whole.to(&near, close), track)
    }
    fn lower(&self, r: &Phone) -> Hold {
        let whole = Hold::straight(11.0, Self::FAR, Self::FACE);
        let near = Hold::straight(CM, Self::SPOT, Self::FACE);
        let shut = Hold::straight(18.4, (160.5, 20.0), Self::FACE);
        let shut = shut.to(&Hold::straight(12.6, (160.5, 83.), Self::FACE), self.above(r));
        shut.to(&whole.to(&near, self.near.at), self.eye.at)
    }
    fn place(&self, _r: &Phone, (x, y): (f32, f32)) -> (f32, f32) {
        let ((x0, y0), cm) = self.hand;
        ((x - x0) / cm, (y0 - y) / cm)
    }
    fn has(&self, r: &Phone, (x, y): (f32, f32)) -> bool {
        r.feels(x, y)
    }
    fn feed(&mut self, r: &mut Phone, m: &Moment) {
        let s = m.model.status();
        let korean = m.model.words().korean;
        if self.told != Some((korean, s.battery)) {
            self.told = Some((korean, s.battery));
            r.english(!korean);
            r.battery(s.battery as i32 * 16 / 5);
        }
        let d = s.date;
        self.ear.sec = d.sec;
        // only the speaking clock wants to know the second: the others would never sleep
        let sec = if r.view().display.screen == TALK { d.sec } else { 0 };
        let now = m.model.now();
        let ms = if r.view().display.screen == MUSIC { now.ms / 1000 } else { 0 };
        let says = (now.id, now.state == Playing::Yes, d.min, ms);
        self.stale |= self.says != says;
        self.says = says;
        r.clock([d.year as i32, d.month as i32, d.day as i32, 0, d.hour as i32, d.min as i32, sec as i32]);
    }
    fn shut(&mut self, r: &mut Phone) {
        r.console_away();
    }
    fn lid(&mut self, r: &mut Phone) {
        r.console_shut();
    }
    fn after(&mut self, r: &Phone) -> Option<Voice> {
        self.frames = self.frames.wrapping_add(1);
        // titles run and signs blink in the time of the display
        self.stale |= r.view().display.dirty != 0 || !r.rest() && self.frames % 8 == 0;
        let (v, ear) = (r.view(), &mut self.ear);
        let d = &v.display;
        ear.pitch = 1.0;
        ear.note = d.note;
        ear.since = if ear.screen == d.screen { ear.since.saturating_add(1) } else { 0 };
        ear.screen = d.screen;
        (ear.hum, ear.far) = (ear.hum.saturating_sub(1), ear.far.saturating_sub(1));
        ear.quiet = ear.quiet.saturating_add(1);
        let (was, whip) = (ear.whip, v.whip);
        ear.whip = whip;
        if d.cues & 1 << 6 != 0 {
            ear.step = if ear.quiet > 20 { 0 } else { (ear.step + 1) % 64 };
            ear.quiet = 0;
            return match UNDER[ear.step % 16] {
                R => None,
                k @ 0..=2 => {
                    ear.pitch = half_tones(CHORDS[ear.step / 16][k as usize]);
                    Some(Voice { takes: &snd::PIANO, loud: 0.45, vary: 0.0 })
                }
                k => Some(Voice { takes: only(&snd::DRUM, k as usize - 3), loud: 0.5, vary: 0.02 }),
            };
        } else if d.buzz > 0 && ear.hum == 0 {
            ear.hum = 15;
            return Some(Voice { takes: &snd::HUM, loud: 0.7, vary: 0.02 });
        } else if ear.far == 1 && d.screen == CALLING {
            return Some(Voice { takes: &snd::FAR, loud: 0.6, vary: 0.0 });
        } else if (whip - was).abs() > 0.06 && !ear.slides {
            ear.slides = true;
            return Some(Voice { takes: &snd::SLIDE, loud: 0.7, vary: 0.06 });
        } else if ear.slides && (whip - was).abs() < 0.02 {
            ear.slides = false;
            if !(0.1..3.1).contains(&whip) {
                return Some(Voice { takes: &snd::SEAT, loud: 0.7, vary: 0.05 });
            }
        }
        None
    }
    fn pitch(&self) -> f32 {
        self.ear.pitch
    }
    fn step(&mut self, r: &Phone) -> bool {
        let was = (self.near, self.glow, self.eye);
        // What of the telephone is seen best with the lid like this. A lid that falls shut takes the eye with it, which looks a
        // little ahead, or there would be nothing before it for a moment. One that springs open is looked at first.
        let lid = &r.view().lid;
        let to = |a: f32| smooth((a - 5.0) / 105.0);
        if lid.w < -300.0 || lid.a == 0.0 {
            self.eye.step(to(lid.a + lid.w * 0.06), 900.0, 60.0);
        } else {
            self.eye.step(if lid.held { to(lid.a) } else { 1.0 }, 95.0, 19.0);
        }
        let hung = self.hangs;
        // Motion::pull includes the wrist. Replace only its fixed gravity,
        // even when a roll came after the finger let go.
        let [x, y, z] = r.weight();
        let d = [980. * x, 912. * (y + 1.) - 353. * z, 353. * (y + 1.) + 912. * z];
        let [a, b, c] = self.basis;
        let pull = ft_toys::direction([0, 1, 2].map(|k| self.pull[k] + a[k] * d[0] + b[k] * d[1] + c[k] * d[2]));
        for k in 0..3 {
            self.hangs[0][k].step(pull[k], 110.0, 9.0);
            self.hangs[1][k].step(self.hangs[0][k].at, 70.0, 6.0);
        }
        self.near.step(r.view().closeup as u8 as f32, 130.0, 22.0);
        self.glow.step((r.view().backlight > 0) as u8 as f32, 160.0, 25.0);
        if !r.touched() {
            let h = self.lower(r);
            let cm = room::ZOOM[1] / (-h.at[2] - Self::FACE);
            self.hand = ((160.0 + h.at[0] * cm, 120.0 - h.at[1] * cm), cm);
        }
        let looks = looks(r, self.frames);
        self.looks = (looks, looks == self.looks.0);
        let news = self.stale && !self.asked;
        self.asked = self.stale;
        news || hung != self.hangs || was != (self.near, self.glow, self.eye)
    }
    /// The light burns for ten seconds after every key, and there may be nothing to see of it but a sign that blinks.
    fn unseen(&self) -> bool {
        self.looks.1
    }
    fn uploads(&mut self, _r: &Phone, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            self.fresh = true;
            if core::mem::take(&mut self.made) {
                out.extend([INNER, OUTER].map(|tex| Upload { tex, what: Fill::Drop }));
            }
            self.held = Vec::new();
            return;
        }
        if !self.made {
            self.made = true;
            for (tex, w, h) in [(INNER, 128, 128), (OUTER, 64, 32)] {
                out.push(Upload { tex, what: Fill::Make { w, h, clear: false, smooth: true } });
            }
        }
        if !core::mem::take(&mut self.fresh) {
            return;
        }
        let fresh = self.held.is_empty();
        // Keep just the two visible rectangles, without the padding of the LCD painter.
        const INNER_POINTS: usize = 128 * 128;
        if fresh && self.held.try_reserve_exact(INNER_POINTS + 48 * 32).is_err() {
            self.fresh = true;
            return;
        }
        for (tex, x0, w, h, start) in [(INNER, 0, 128, 128, 0), (OUTER, 128, 48, 32, INNER_POINTS)] {
            let row = |y: usize| &self.dots[y * ROW + x0..][..w];
            let stored = |y: usize| start + y * w..start + (y + 1) * w;
            let other = |y: &usize| fresh || row(*y) != &self.held[stored(*y)];
            let Some(from) = (0..h).find(other).map(|y| y & !7) else { continue };
            let to = (0..h).rev().find(other).map_or(h, |y| (y | 7) + 1);
            let tiles = tiles(&self.dots[..], (x0, from), w, to - from);
            let part = Fill::Part { x: 0, y: from as u16, w: w as u16, h: (to - from) as u16, tiles };
            out.push(Upload { tex, what: part });
            for y in from..to {
                if fresh {
                    self.held.extend_from_slice(row(y));
                } else {
                    self.held[stored(y)].copy_from_slice(row(y));
                }
            }
        }
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let ear = &mut self.ear;
        ear.pitch = 1.0;
        let k = ear.key;
        let (takes, loud, vary): (&'static [u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Button, part) => {
                ear.key = part as usize;
                (&snd::DOWN, 0.75, 0.05)
            }
            (Sound::Release, _) => (&snd::UP, 0.7, 0.06),
            (Sound::Shut, _) => (&snd::SHUT, 0.9, 0.04),
            (Sound::Open, _) => (&snd::OPEN, 0.85, 0.04),
            (Sound::Hinge, _) => (&snd::HINGE, 0.8, 0.06),
            (Sound::Clack, _) => (&snd::BEAD, 0.8, 0.10),
            (Sound::Call, 0) if k < 12 => (only(&snd::DTMF, k), 0.65, 0.0),
            (Sound::Call, 0 | 2) => {
                ear.pitch = if k < 12 { 1.0 } else { 0.75 };
                (&snd::BEEP, 0.6, 0.0)
            }
            (Sound::Call, 1) => (&snd::TOCK, 0.8, 0.04),
            (Sound::Call, 3) => {
                ear.pitch = half_tones(SCALE.get(k).map_or(12, |&n| n) - 7);
                (&snd::PIANO, 0.8, 0.0)
            }
            (Sound::Call, 4) => {
                ear.pitch = 0.85 + 0.15 * (k / 4).min(3) as f32;
                (only(&snd::DRUM, k % 3), 0.8, 0.02)
            }
            (Sound::Call, 5) => {
                ear.pitch = half_tones((ear.note & 31) as i8 - 13);
                (&snd::PIANO, 0.8, 0.0)
            }
            (Sound::Call, 6) if LEAD[ear.step] != R => {
                ear.pitch = half_tones(LEAD[ear.step]);
                (&snd::BELL, 0.75, 0.0)
            }
            // a key that does nothing here; the long one is in `after`
            (Sound::Call, 7) if ear.hum == 0 => (&snd::HUM, 0.5, 0.03),
            (Sound::Call, 8) => (&snd::CHIME, 0.7, 0.0),
            (Sound::Call, 9) => match ear.screen {
                CALLING if ear.since < 700 => {
                    ear.far = 31;
                    (&snd::FAR, 0.6, 0.0)
                }
                TALK if ear.sec % 10 != 0 => (&snd::PIP, 0.6, 0.0),
                TALK | CALLING => (&snd::LONG_PIP, 0.6, 0.0),
                _ => (&snd::CUT, 0.6, 0.0),
            },
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn draw(&mut self, r: &Phone, e: &mut Easel) {
        let v = r.view();
        if core::mem::take(&mut self.stale) {
            let t = &*e.t;
            // it can only be busy when another telephone paints at the same moment; letters may still be on their way
            let letters = &mut self.letters;
            self.stale = r.lcd(&mut self.dots, None, |c, size| letters.get(t, c, size)).is_none() || t.waits();
            self.fresh = true;
        }
        let hum = if v.display.buzz > 0 { 0.012 * (1 - 2 * (self.frames as i32 & 1)) as f32 } else { 0.0 };
        let at = Mat::moved(hum, 0.0, 0.0);
        let open = open(r, e);
        let lid = Self::lid(open, &at);
        self.shadows(open, e, &at);
        self.strap(r, e);
        e.look(PLASTIC);
        e.mesh(art::LOW, art::ATLAS, &at);
        e.mesh(art::SIDE, art::ATLAS, &(at * Mat::moved(0.07 * v.side, 0.0, 0.0)));
        e.mesh(art::LID, art::ATLAS, &lid);
        let [x, y, z] = TAIL;
        // it leans out as it comes, or the open lid hides it
        let whip = Mat::moved(x, y, z) * Mat::turn_z(-0.045 * v.whip) * Mat::moved(0.0, v.whip, 0.0);
        e.mesh(art::AERIAL, art::ATLAS, &(at * whip));
        // near to the display the keys lie outside of the upper screen
        let near = !e.lower && e.mat && open > 0.96 && self.eye.at > 0.98 && self.near.at > 0.98;
        if open > 0.04 && !near {
            self.keys(r, e, &at);
        }
        e.look(GLOW);
        // in the drawer nobody asks for their pictures
        let made = self.made || e.mat || e.ground.is_some();
        let g = (0.26 + 0.74 * self.glow.at.clamp(0.0, 1.0)) * 255.0;
        let light = if made { Rgba([g as u8, g as u8, g as u8, 255]) } else { Rgba([52, 60, 68, 255]) };
        e.l.mesh(art::LCD, 0, if made { INNER } else { art::BLANK }, &lid, light);
        if v.display.screen == MUSIC && v.display.off == 0 && e.m.model.now().cover {
            e.l.mesh(art::ART, 0, Tex::COVER, &lid, light);
        }
        let (outer, light) = if made { (OUTER, Rgba::WHITE) } else { (art::BLANK, Rgba([190, 220, 232, 255])) };
        e.l.mesh(art::LCD_OUT, 0, outer, &lid, light);
        e.look(PANE);
        e.glass(art::GLASS, art::PANE, &lid);
    }
}

/// `None` without memory for its displays: then it stays where it is.
pub fn make() -> Option<Box<dyn Toy>> {
    let dots = ft_base::room::zeros(PIXELS).ok()?.into_boxed_slice().try_into().ok()?;
    Some(Box::new(Stage::with(Shown::with(dots))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Intent, Keys};

    #[test]
    fn the_pendant_also_turns_after_the_pen_has_stopped() {
        let mut shown = Shown::default();
        let mut phone = Phone::new();
        shown.swung(&mut phone, &Motion::default());
        for sign in [-1., 1., -1.] {
            phone.ground([0., sign, 0.]);
            for _ in 0..180 {
                shown.step(&phone);
            }
            let cord = shown.hanging(0.);
            assert!((cord[10][1] - cord[0][1]) * sign > 2., "{sign}: {:?}", cord[10]);
        }
    }
    struct Hand(Stage<Shown>, Demo, u64, Vec<Intent>, (f32, f32));
    impl Hand {
        fn new() -> Hand {
            let mut h = Hand(Stage::new(), Demo::new(), 1000, Vec::new(), (0.0, 0.0));
            h.go(Keys(0), None, 2);
            h
        }
        /// Open, and seen from near or as a whole
        fn opened(near: bool) -> Hand {
            let mut h = Hand::new();
            h.press(Keys::A, 90);
            if !near {
                h.press(Keys::Y, 90);
            }
            assert!(h.lid() == 155.0 && h.0.rules().view().closeup == near);
            h
        }
        fn press(&mut self, k: Keys, after: u32) {
            self.go(k, None, 3);
            self.go(Keys(0), None, after);
        }
        fn lid(&self) -> f32 {
            self.0.rules().view().lid.a
        }
        fn go(&mut self, keys: Keys, touch: Option<(f32, f32)>, frames: u32) -> bool {
            let mut moves = false;
            for _ in 0..frames {
                self.2 += 17;
                let m = Moment { model: &self.1, dt: 1.0 / 60.0, time: 0.0, tilt: self.4, depth: 0.0 };
                let i = Input { now: self.2, dt: 17, keys, touch, tilt: self.4, ..Input::default() };
                moves = self.0.step(&m, &i, &mut self.3);
            }
            moves
        }
        fn sounds(&mut self) -> usize {
            self.3.drain(..).filter(|o| matches!(o, Intent::Sound(..))).count()
        }
    }

    /// The light burns on for ten seconds after a key. Meanwhile it is drawn when something of it changes, and not all the time.
    #[test]
    fn it_is_drawn_when_it_changes() {
        let mut h = Hand::opened(true);
        h.go(Keys(0), None, 120);
        let mut drawn = 0;
        for _ in 0..240 {
            drawn += h.go(Keys(0), None, 1) as u32;
            let mut t = crate::Type::new();
            let mut l = crate::List::default();
            let m = Moment { model: &h.1, dt: 1.0 / 60.0, time: 0.0, tilt: h.4, depth: 0.0 };
            h.0.bottom(&m, &mut l, &mut t);
        }
        assert!(h.0.rules().view().backlight > 0 && !h.0.rules().rest());
        assert!((0..=35).contains(&drawn), "{drawn} of 240");
        assert!((0..3).any(|_| h.go(Keys::DOWN, None, 1)), "a key is seen at once");
    }
    #[test]
    fn opened_and_shut_sixty_times() {
        let mut h = Hand::new();
        for i in 0..60 {
            h.go(Keys::A, None, 3);
            h.go(Keys(0), None, 60);
            assert!(h.sounds() >= 1, "move {i} is heard");
        }
        h.go(Keys(0), None, 1200);
        h.sounds();
        h.go(Keys(0), None, 600);
        assert_eq!(h.sounds(), 0, "folded, it is quiet");
    }
    #[test]
    fn eleven_short_taps_are_eleven_keys() {
        let mut h = Hand::new();
        h.go(Keys::A, None, 3);
        h.go(Keys(0), None, 90);
        for i in 0..11 {
            h.sounds();
            h.go(Keys(0), Some((160.0, 147.0)), 2);
            h.go(Keys(0), None, 4);
            assert!(h.sounds() >= 1, "tap {i}");
        }
    }
    #[test]
    fn b_puts_it_away_from_everywhere() {
        for (key, after) in [(Keys(0), 5), (Keys::A, 4), (Keys::A, 100), (Keys::X, 30), (Keys::Y, 30)] {
            let mut h = Hand::new();
            h.go(key, None, 3);
            h.go(Keys(0), None, after);
            h.go(Keys::B, None, 3);
            let mut frames = 0;
            while !h.0.back() {
                h.go(Keys(0), None, 1);
                frames += 1;
                assert!(frames < 240, "{after}");
            }
        }
    }
    /// Points around the first one, never more than 4 of them away from each other
    const SHAKES: [(f32, f32); 8] =
        [(1.4, 1.4), (-1.4, -1.4), (1.9, 0.0), (0.0, 0.0), (-1.4, 1.4), (1.4, -1.4), (0.0, 1.9), (-1.9, 0.0)];
    #[test]
    fn a_pen_that_trembles_still_taps() {
        for (near, at) in [(true, (160.0, 10.0)), (false, (160.0, 60.0)), (false, (180.0, 60.0))] {
            for first in 0..8 {
                let mut h = Hand::opened(near);
                for (x, y) in (0..8).map(|f| SHAKES[(f + first) % 8]) {
                    h.go(Keys(0), Some((at.0 + x, at.1 + y)), 1);
                }
                h.go(Keys(0), None, 60);
                assert_eq!((h.lid(), h.0.rules().view().whip), (0.0, 0.0), "near {near}, {at:?}, from {first}");
            }
        }
    }
    #[test]
    fn the_lid_follows_a_pen_without_a_jump() {
        for near in [true, false] {
            for from in [70.0, 100.0, 180.0] {
                let mut h = Hand::opened(near);
                h.press(Keys::A, 60);
                let (mut last, mut y) = (0.0, from);
                while h.lid() < 40.0 && y > 0.0 {
                    h.go(Keys(0), Some((160.0, y)), 1);
                    assert!((h.lid() - last).abs() < 8.0, "near {near}, from {from}: {last} to {}", h.lid());
                    (last, y) = (h.lid(), y - 1.0);
                }
                assert!(last > 30.0);
            }
        }
    }
    #[test]
    fn whatever_is_touched_answers() {
        for (near, open) in [(true, false), (true, true), (false, true)] {
            for (x, y) in (0..26 * 40).map(|i| ((i % 40 * 8) as f32, (i / 40 * 8) as f32)) {
                let mut h = Hand::opened(near);
                if !open {
                    h.press(Keys::A, 60);
                }
                h.sounds();
                h.go(Keys(0), Some((x, y)), 2);
                let stirs = h.0.stirs();
                h.go(Keys(0), None, 20);
                assert!(stirs || h.sounds() > 0, "near {near}, open {open}, {x} {y}");
            }
        }
    }
    #[test]
    fn a_lid_pushed_back_midway_stays_before_the_eye() {
        let mut h = Hand::new();
        h.go(Keys(0), None, 60);
        for y in (78..=175).rev().step_by(4).chain((78..=124).step_by(3)).chain([124; 30]) {
            h.go(Keys(0), Some((160., y as f32)), 1);
            let (r, t) = (h.0.rules(), &h.0.thing);
            let eye = room::upper(&t.upper(r));
            let lid = eye.before(&Shown::lid(r.view().lid.a / 155.0, &Mat::ONE));
            let on = (1..9).filter(|&y| (0.0..240.0).contains(&eye.spot(&lid, [0., y as f32, -0.5]).1)).count();
            assert!(on >= 3, "pen {y}, angle {}, visible {on}", h.lid());
        }
    }

    #[test]
    fn a_falling_lid_stays_before_the_eye() {
        for near in [true, false] {
            let mut h = Hand::opened(near);
            h.go(Keys::A, None, 1);
            for f in 0..40 {
                h.go(Keys(0), None, 1);
                let (r, t) = (h.0.rules(), &h.0.thing);
                let eye = room::upper(&t.upper(r));
                let seen =
                    |y: f32| eye.spot(&eye.before(&Shown::lid(r.view().lid.a / 155.0, &Mat::ONE)), [0.0, y, -0.5]).1;
                let on = (1..9).filter(|&y| (0.0..240.0).contains(&seen(y as f32))).count();
                assert!(on >= 3, "near {near}, picture {f}: {on} of 8 places on the lid");
            }
        }
    }
    #[test]
    fn upside_down_the_star_can_still_be_tapped() {
        let mut shown = Shown::default();
        let mut r = Phone::new();
        r.ground([0., 1., 0.]);
        for _ in 0..300 {
            r.step(&ft_toys::Tune::default());
            shown.step(&r);
        }
        let p = shown.beads(&r, 0.)[10];
        for eye in [room::upper(&shown.upper(&r)), room::lower(&shown.lower(&r))] {
            let (x, y, _) = eye.spot(&eye.before(&Mat::ONE), p);
            assert!((14.0..306.0).contains(&x) && (14.0..196.0).contains(&y), "{p:?} at {x} {y}");
        }
    }
    #[test]
    fn the_strap_stays_in_its_eye() {
        for tilt in [(-1.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            let mut h = Hand::opened(true);
            h.4 = tilt;
            for _ in 0..90 {
                h.go(Keys(0), None, 1);
                let [x, y, _] = h.0.thing.beads(h.0.rules(), 0.0)[1];
                let far = libm::hypotf(x - EYE.0 + 0.2, y - EYE.1 + 0.2);
                assert!((0.2..0.9).contains(&far), "{tilt:?}: {far} cm of cord");
            }
        }
    }
    /// Everything at random, with songs that change under it: nothing jumps, gets lost, or keeps it from sleep and from the drawer.
    #[test]
    fn a_child_plays_with_it() {
        let keys = [Keys::A, Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT];
        for seed in 1..=30 {
            let (mut rng, mut h) = (ft_base::Rng::new(seed), Hand::new());
            for _ in 0..70 {
                let (n, from) = (1 + rng.below(30), (rng.range(60.0, 250.0), rng.range(0.0, 215.0)));
                let pull = (rng.range(-5.0, 5.0), rng.range(-9.0, 9.0));
                let what = rng.below(12);
                if what == 0 {
                    h.4 = (rng.range(-1.0, 1.0), rng.range(-1.0, 1.0));
                } else if what == 1 {
                    h.1.at = rng.below(h.1.queue.len() as u32) as usize;
                    h.1.state = if rng.below(3) == 0 { Playing::Paused } else { Playing::Yes };
                }
                for f in 0..n {
                    let pen = match what {
                        2..=5 => Some(from),
                        6..=9 => Some((from.0 + pull.0 * f as f32, (from.1 + pull.1 * f as f32).clamp(0.0, 215.0))),
                        _ => None,
                    };
                    let key = if what >= 8 && f < 4 { keys[rng.below(8) as usize] } else { Keys(0) };
                    let was = (h.0.thing.eye.at, h.0.thing.near.at, h.lid());
                    h.go(key, pen, 1);
                    let v = h.0.rules().view();
                    let (eye, near) = (h.0.thing.eye.at, h.0.thing.near.at);
                    let at = format!(
                        "{seed}: eye {} to {eye}, near {} to {near}, lid {} to {}",
                        was.0, was.1, was.2, v.lid.a
                    );
                    assert!((0.0..=155.0).contains(&v.lid.a) && (0.0..=3.3).contains(&v.whip), "{at}, {}", v.whip);
                    assert!((eye - was.0).abs() < 0.3 && (near - was.1).abs() < 0.2, "{at}");
                    assert!((v.lid.a - was.2).abs() < 32.0, "{at}");
                }
                h.go(Keys(0), None, rng.below(12));
            }
            h.4 = (0.0, 0.0);
            h.go(Keys(0), None, 60 * 60);
            h.sounds();
            assert!(h.0.rules().rest(), "{seed}: awake on screen {}", h.0.rules().view().display.screen);
            h.go(Keys(0), None, 120);
            assert_eq!(h.sounds(), 0, "{seed}: asleep, it is quiet");
            h.press(Keys::B, 1);
            let mut frames = 0;
            while !h.0.back() {
                h.go(Keys(0), None, 1);
                frames += 1;
                assert!(frames < 240, "{seed}: stays");
            }
        }
    }

    /// The chip gets only the rows that have changed, and has the whole display all the same.
    #[test]
    fn displays_are_whole_on_the_chip() {
        let mut h = Hand::opened(true);
        let mut chip = [(INNER, 0, 128, vec![0u16; 128 * 128]), (OUTER, 128, 48, vec![0u16; 48 * 32])];
        let (mut whole, mut parts) = (0, 0);
        let (mut l, mut t) = (crate::List::default(), crate::Type::new());
        for f in 0..900 {
            let key = [Keys::A, Keys::A, Keys::DOWN, Keys::DOWN, Keys::X, Keys::RIGHT, Keys::Y][f / 40 % 7];
            h.go(if f % 40 < 3 { key } else { Keys(0) }, None, 1);
            let m = Moment { model: &h.1, dt: 0.016, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            l.clear(crate::toy::room::GROUND);
            t.begin();
            h.0.bottom(&m, &mut l, &mut t);
            let mut ups = vec![];
            h.0.uploads(&mut ups);
            for u in ups {
                let Fill::Part { x: 0, y, w, h: high, tiles } = u.what else { continue };
                let (_, _, wide, points) = chip.iter_mut().find(|c| c.0 == u.tex).unwrap();
                assert!((y | high) % 8 == 0 && w as usize == *wide && tiles.len() == w as usize * high as usize * 2);
                *(if points.len() == tiles.len() / 2 { &mut whole } else { &mut parts }) += 1;
                for (i, c) in tiles.as_chunks::<2>().0.iter().enumerate() {
                    let bit = |b: usize| i >> b & 1;
                    let (tx, ty) = (i / 64 % (*wide / 8), i / 64 / (*wide / 8));
                    let at = (
                        tx * 8 + bit(0) + bit(2) * 2 + bit(4) * 4,
                        y as usize + ty * 8 + bit(1) + bit(3) * 2 + bit(5) * 4,
                    );
                    points[at.1 * *wide + at.0] = u16::from_le_bytes(*c);
                }
            }
            for (_, x0, wide, points) in &chip {
                for (i, c) in points.iter().enumerate() {
                    let p = h.0.thing.dots[i / wide * ROW + x0 + i % wide];
                    assert_eq!(*c, (p & 31) << 11 | (p >> 5 & 31) << 6 | (p >> 10 & 31), "{f}: point {i}");
                }
            }
        }
        assert_eq!(h.0.thing.held.len(), 128 * 128 + 48 * 32);
        assert!(whole >= 2 && parts > 5, "{whole} whole ones, {parts} parts");
    }
}
