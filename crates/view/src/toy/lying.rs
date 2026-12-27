// SPDX-License-Identifier: MIT
//! The telephone whose screen lies down. Rules and movement: `crates/toys/src/lie.rs`, `handset.rs`. Shapes and colours: art/lying.
//! The lower screen shows the keys from straight above with the lower edge of the head, which a finger pushes aside. The upper one
//! looks at the head on its arm, a little nearer when it lies: that is how the paper plane is flown. Y steps back.
//! In the drawer it lies folded; it opens in the hand on its way to the mat, and folds on its way back.
mod flight;

use super::{
    phone::{half_tones, solid, tiles, Letters},
    room::{self, smooth, Hold, Spring, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{lying as art, lying_snd as snd},
    model::Playing,
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, vec, vec::Vec};
use core::f32::consts::PI;
use ft_draw::{Fill, Look, Mat, Rgba, Tex, Upload};
use ft_toys::{
    handset::PIXELS,
    lie::{Lie, KEYS},
    Event, Sound,
};

/// Measures in cm, as in art/lying/make.py: length of the lower half, where the keys stand, the pin of the lid (y, z), how high above
/// that the head turns
const LONG: f32 = 8.4;
const PLATE: f32 = 0.55;
const PIN: (f32, f32) = (0.16, 0.62);
const DISC: f32 = 4.75;
/// How far a key goes down
const WAY: f32 = 0.12;
/// The rows of keys that are drawn at once while none of them is pressed: first key, how many, mesh
const ROWS: [(usize, usize, Tex); 6] = [
    (0, 3, art::ROW1),
    (3, 3, art::ROW2),
    (6, 3, art::ROW3),
    (9, 3, art::ROW4),
    (12, 3, art::CALLS),
    (15, 2, art::SOFT),
];
const ONE: [Tex; 17] = [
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
];
const RING: usize = 17;
const OK: usize = 18;
/// Screens of the rules: calling, those of the service, the game
const TALKING: core::ops::RangeInclusive<i32> = 0..=2;
const CALLING: i32 = 2;
const ONLINE: core::ops::RangeInclusive<i32> = 3..=7;
const PLAY: i32 = 12;

/// Its display, 110 x 146 points or lying 195 x 146, in the corner of 256 x 256
const FACE: Tex = Tex::page(0);
const SIDE: u16 = 256;
const ROW: usize = 256;
const HIGH: usize = 146;
/// A display shines by itself.
const GLOW: Look =
    Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };
/// Keys with their lamps on: bright by themselves, and still round
const LAMPS: Look = Look { around: [0.74; 3], key_rgb: [0.26; 3], fill_rgb: [0.04; 3], mirror: 0.25, ..PLASTIC };
const PANE: Look = Look { shine: 0.35, mirror: 0.45, facing: 0.03, ..room::PANE };

/// What its loudspeaker plays: pictures of 1/60 s after the note before, half tones above c''. In the order of the signs of the
/// rules; those that are no melody are empty.
type Tune = &'static [(u8, i8)];
const TUNES: [Tune; 13] = [
    &[(0, 12), (6, 19), (6, 16), (10, 24)],
    &[(0, 16), (6, 19), (6, 24)],
    &[(0, 12), (6, 7)],
    &[(0, 12), (4, 16), (4, 19), (4, 24)],
    &[(0, 24), (8, 19), (8, 24)],
    &[(0, 12), (6, 12), (6, 19), (8, 24)],
    &[(0, 3), (6, 2)],
    &[],
    &[],
    &[],
    // the paper falls first
    &[(24, 19), (6, 24), (6, 28), (8, 31)],
    &[(0, 19), (4, 24)],
    &[(0, 23), (4, 28)],
];
/// Of each roof that is behind the plane
const SCALE: [i8; 5] = [12, 14, 16, 19, 21];

/// What only the eye sees
pub struct Shown {
    /// 0 the whole telephone, 1 near to its display and its keys
    near: Spring,
    /// The eye follows the lid, slower than that: 0 it looks at the folded telephone, 1 at the open one
    eye: Spring,
    /// The light of the display
    glow: Spring,
    /// Where the hinge is seen below, and points to the centimetre. It stays while a finger lies on the telephone.
    hand: ((f32, f32), f32),
    dots: Box<[u16; PIXELS]>,
    /// One number for each eight rows that the picture chip has, and whether they lie
    held: [u32; HIGH / 8 + 1],
    letters: Letters,
    made: bool,
    /// Painted since the picture chip got its points
    fresh: bool,
    lies: bool,
    /// Only the sky and writing are on the LCD. The moving pieces lie just over it.
    layers: bool,
    /// The display has to be painted again; a picture of the whole was asked for because of that
    stale: bool,
    asked: bool,
    frames: u8,
    told: Option<(bool, u8)>,
    /// All that is seen of the rules beside the display, as one number, and whether the last step left it as it was
    looks: (u32, bool),
    /// What can change on the display while the telephone sleeps: song, whether it plays, minute
    says: (u32, bool, u8),
    picture: (i32, i32, i32, i32),
    ear: Ear,
}
/// What its sounds need to know
#[derive(Default)]
struct Ear {
    pitch: f32,
    tune: Tune,
    /// Pictures until its next note
    wait: u8,
    /// Whether the exchange rings, and pictures until it is heard once more
    rings: bool,
    more: u8,
    /// Where the head was, and how many roofs the plane has passed
    roll: f32,
    roofs: usize,
    /// A digit that went down just now: its tones are heard after its knock
    digit: Option<u8>,
}
fn lit(r: &Lie) -> bool {
    let v = r.view();
    // it does not go dark over somebody who flies or waits for a game
    v.backlight > 0 || ONLINE.contains(&v.display.screen) || v.display.screen == PLAY && v.display.paused == 0
}
/// The lamp below the screen blinks while the service is there.
fn blinks(r: &Lie, frame: u8) -> bool {
    ONLINE.contains(&r.view().display.screen) && frame & 32 != 0
}
fn looks(r: &Lie, frame: u8) -> u32 {
    let v = r.view();
    let floats = [v.lid.a, v.roll.a, v.side, v.lean[0], v.lean[1]];
    let signs = [v.pressed.map_or(99, u32::from), blinks(r, frame) as u32];
    sum(floats.iter().chain(&v.depth).map(|x| x.to_bits()).chain(signs))
}
fn sum(all: impl Iterator<Item = u32>) -> u32 {
    all.fold(1, |h: u32, x| (h.rotate_left(5) ^ x).wrapping_mul(0x9E37_79B9))
}
fn no_dots() -> Option<Box<[u16; PIXELS]>> {
    ft_base::room::zeros(PIXELS).ok()?.into_boxed_slice().try_into().ok()
}
impl Default for Shown {
    fn default() -> Self {
        Shown::with(vec![0; PIXELS].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!()))
    }
}
/// How far it is open, 0 to 1, and how far its head has turned, in degrees
fn pose(r: &Lie, e: &Easel) -> (f32, f32) {
    // the hand puts the screen up and folds it before it is laid into the drawer
    let there = e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there);
    let v = r.view();
    (v.lid.a / 155.0 * there, v.roll.a * smooth((there - 0.5) / 0.5))
}
impl Shown {
    fn with(dots: Box<[u16; PIXELS]>) -> Shown {
        let near = Spring { at: 1.0, v: 0.0 };
        Shown {
            near,
            eye: near,
            glow: near,
            hand: (Self::SPOT, Self::CM),
            dots,
            held: [0; HIGH / 8 + 1],
            made: false,
            lies: false,
            layers: false,
            letters: Letters::default(),
            fresh: true,
            stale: true,
            asked: false,
            frames: 0,
            told: None,
            looks: (0, false),
            says: (0, false, 0),
            picture: (-1, 0, 0, 0),
            ear: Ear::default(),
        }
    }
    /// Where the hinge is on the lower screen while that shows all of it
    const FAR: (f32, f32) = (160.0, 106.0);
    /// The lid turns about its pin.
    fn lid(open: f32, at: &Mat) -> Mat {
        *at * Mat::moved(0.0, PIN.0, PIN.1) * Mat::turn_x((180.0 - 155.0 * open) * PI / 180.0)
    }
    fn shadows(open: f32, roll: f32, e: &mut Easel, at: &Mat) {
        let low = *at * Mat::moved(0.0, -LONG / 2.0, 0.0);
        e.shadow(&art::SHADE, (4.10, 5.80), &low, Self::MAT + 0.002, 0.0, 0.62);
        let (s, c) = ft_draw::mat::sin_cos((180.0 - 155.0 * open) * PI / 180.0);
        if c > -0.9 {
            let high = PIN.1 + s * DISC;
            let flat = Mat::moved(0.0, PIN.0 + c * DISC, 0.0)
                * Mat::scale(1.0, c.abs().max(0.12), 1.0)
                * Mat::turn_z(roll * PI / 180.0);
            let dark = 0.55 / (1.0 + 0.22 * high);
            e.shadow(&art::SHADE_LID, (4.10, 4.95), &(*at * flat), Self::MAT + 0.003, high, dark);
        }
    }
    // The foot of the keypad can be seen through the crack before the lid is high enough to show the whole keys.
    fn caps(open: f32, back: bool) -> bool {
        open > 0.025 && (back || open <= 0.20)
    }
    fn keys(r: &Lie, e: &mut Easel, at: &Mat, open: f32, caps: bool) {
        let v = r.view();
        let lit = lit(r);
        let skin = if lit { art::LIT } else { art::DAY };
        e.look(if lit { LAMPS } else { PLASTIC });
        // the lid takes the light away before it lies there
        let dim = 0.42 + 0.58 * smooth(open * 2.2);
        // below the finger it sinks into the shade of the plate
        let tint = |k: usize| {
            let g = (dim * (1.0 - if k == RING { 0.12 } else { 0.30 } * v.depth[k]) * 255.0) as u8;
            Rgba([g, g, g, 255])
        };
        let plate = *at * Mat::moved(0.0, 0.0, PLATE);
        if caps {
            e.l.mesh(art::TOPS, 0, skin, &plate, tint(0));
            return;
        }
        for (from, n, row) in ROWS {
            if (from..from + n).all(|k| v.depth[k] == 0.0) {
                e.l.mesh(row, 0, skin, &plate, tint(from));
                continue;
            }
            for k in from..from + n {
                let [x, y, ..] = KEYS[k];
                e.l.mesh(ONE[k], 0, skin, &(plate * Mat::moved(x, y, -WAY * v.depth[k])), tint(k));
            }
        }
        let d = v.depth[RING];
        // its rim just reaches the plate
        let lean = Mat::turn_y(0.12 * v.lean[0] * d) * Mat::turn_x(-0.12 * v.lean[1] * d);
        let nav = plate * Mat::moved(0.0, KEYS[RING][1], 0.0);
        e.l.mesh(art::RING, 0, skin, &(nav * Mat::moved(0.0, 0.0, -0.02 * d) * lean), tint(RING));
        e.l.mesh(art::OK, 0, skin, &(nav * Mat::moved(0.0, 0.0, -WAY * v.depth[OK])), tint(OK));
    }
    fn note(&mut self, half: i8, loud: f32) -> Voice {
        self.ear.pitch = half_tones(half - 17);
        Voice { takes: &snd::BELL, loud, vary: 0.0 }
    }
}

impl Thing for Shown {
    type Rules = Lie;
    const NUMBER: u8 = super::LYING;
    const GROUP: u16 = crate::art::LYING;
    // whole points: those of the painted keys fall on those of the screen
    const CM: f32 = 21.0;
    const SPOT: (f32, f32) = (160.5, 51.5);
    const FACE: f32 = PLATE + 0.15;
    const MAT: f32 = -0.56;
    const LONG: u64 = 120;
    const STILL: f32 = 4.5;
    const QUICK: bool = true;
    const PAD: bool = true;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("머리를 옆으로 밀거나 X를 누르면 화면이 눕는다", "Push the screen sideways or press X to rotate it"),
            w.tr("A를 누르면 TENA에 접속해 종이비행기를 받는다", "A connects to TENA, where the paper plane is"),
            w.tr("바닥을 끌면 돌고, 바닥을 톡 하면 제자리", "Drag the mat to turn it. Tap the mat to put it straight"),
        ]
        .into()
    }
    fn solid(&self, r: &Lie) -> Option<Solid> {
        let v = r.view();
        // the head reaches farther to both sides as it lies down, and less far up
        let lies = ft_draw::mat::sin_cos(v.roll.a * PI / 180.0).0 * v.lid.a / 155.0;
        Some(solid(v.lid.a / 155.0, 2.65 + 2.0 * lies, LONG, 9.4 - 2.2 * lies))
    }
    fn upper(&self, r: &Lie) -> Hold {
        let shut = Hold { at: [-0.2, 3.3, -30.5], turn: 0.30, tip: -0.62, side: 0.0, glass: 27.0, eyes: 2.0 };
        let whole = Hold { at: [0.0, -0.65, -48.0], turn: 0.42, tip: -0.86, glass: 48.5, eyes: 2.1, ..shut };
        let up = Hold { at: [0.30, -4.55, -23.8], turn: 0.12, tip: -0.60, glass: 25.0, eyes: 1.75, ..shut };
        let lies = Hold { at: [0.20, -4.55, -19.6], turn: 0.05, tip: -0.52, glass: 20.2, eyes: 1.5, ..shut };
        // The glass rises before the spring following it has caught up. Keep the whole
        // phone in sight through the high part of the arc, then come nearer to read.
        let t = smooth(r.view().roll.a / 90.0);
        let mut near = up.to(&lies, t);
        near.at[2] -= 8.0 * t * (1.0 - t);
        let lid = r.view().lid.a;
        let close = self.near.at * smooth((lid - 90.0) / 65.0);
        let track = self.eye.at.max(smooth((lid - 18.0) / 65.0));
        shut.to(&whole.to(&near, close), track)
    }
    fn lower(&self, _r: &Lie) -> Hold {
        let whole = Hold::straight(11.0, Self::FAR, Self::FACE);
        let near = Hold::straight(Self::CM, Self::SPOT, Self::FACE);
        let shut = Hold::straight(19.0, (160.5, 22.0), Self::FACE);
        shut.to(&whole.to(&near, self.near.at), self.eye.at)
    }
    fn place(&self, _r: &Lie, (x, y): (f32, f32)) -> (f32, f32) {
        let ((x0, y0), cm) = self.hand;
        ((x - x0) / cm, (y0 - y) / cm)
    }
    fn has(&self, r: &Lie, (x, y): (f32, f32)) -> bool {
        r.feels(x, y)
    }
    fn feed(&mut self, r: &mut Lie, m: &Moment) {
        let s = m.model.status();
        let korean = m.model.words().korean;
        if self.told != Some((korean, s.battery)) {
            self.told = Some((korean, s.battery));
            self.stale = true;
            r.english(!korean);
            r.battery(s.battery as i32 * 16 / 5);
        }
        let d = s.date;
        let now = m.model.now();
        let says = (now.id, now.state == Playing::Yes, d.min);
        self.stale |= self.says != says;
        self.says = says;
        let week = d.weekday() as i32;
        r.clock([d.year as i32, d.month as i32, d.day as i32, week, d.hour as i32, d.min as i32, 0]);
    }
    fn shut(&mut self, r: &mut Lie) {
        r.console_shut();
    }
    /// A plane in the air waits for its pilot.
    fn put_down(&mut self, r: &mut Lie) {
        r.console_shut();
    }
    /// While it flies B is a wing.
    fn takes_b(&self, r: &Lie) -> bool {
        let v = r.view();
        v.display.screen == PLAY && v.display.plane < 3 && v.lid.a > 100.0
    }
    fn after(&mut self, r: &Lie) -> Option<Voice> {
        self.frames = self.frames.wrapping_add(1);
        let v = r.view();
        // A flap changes the picture of the plane, but leaves the writing alone.
        let d = &v.display;
        let layers = flight::moving(r);
        let picture =
            if layers { (d.screen, d.score, d.plane.min(1), 0) } else { (d.screen, d.dirty, d.plane, d.paused) };
        self.stale |= self.layers != layers || self.picture != picture || (v.roll.a > 45.0) != self.lies;
        self.picture = picture;
        // Titles and waves run in the time of a small display. While its glass turns, paint the whole flight.
        self.stale |= lit(r)
            && v.lid.a > 45.0
            && if d.screen == PLAY {
                !layers && d.plane < 3 && d.paused == 0 && self.frames.is_multiple_of(2)
            } else {
                self.frames.is_multiple_of(8)
            };
        self.ear.pitch = 1.0;
        self.ear.roofs = v.display.score.max(0) as usize;
        let (was, roll) = (self.ear.roll, v.roll.a);
        self.ear.roll = roll;
        let rings = v.display.screen == CALLING && v.display.tone != 0;
        let begins = rings && !self.ear.rings;
        self.ear.rings = rings;
        self.ear.more = if begins { 31 } else { self.ear.more.saturating_sub(1) };
        self.ear.wait = self.ear.wait.saturating_sub(1);
        if let Some(k) = self.ear.digit.take().filter(|_| TALKING.contains(&v.display.screen)) {
            let takes = snd::DTMF.get(k as usize..k as usize + 1).unwrap_or_default();
            return Some(Voice { takes, loud: 0.55, vary: 0.0 });
        }
        if roll != was && (was == 0.0 || was == 90.0) {
            return Some(Voice { takes: &snd::TURN, loud: 0.8, vary: 0.05 });
        }
        if begins || rings && self.ear.more == 1 {
            return Some(Voice { takes: &snd::RINGS, loud: 0.6, vary: 0.0 });
        }
        if self.ear.wait == 0 {
            if let Some((&(_, half), rest)) = self.ear.tune.split_first() {
                self.ear.tune = rest;
                self.ear.wait = rest.first().map_or(0, |n| n.0);
                return Some(self.note(half, 0.6));
            }
        }
        None
    }
    fn pitch(&self) -> f32 {
        self.ear.pitch
    }
    fn step(&mut self, r: &Lie) -> bool {
        let was = (self.near, self.glow, self.eye);
        // A lid that falls shut takes the eye with it, which looks a little ahead. One that springs open is looked at first.
        let lid = &r.view().lid;
        let to = |a: f32| smooth((a - 5.0) / 105.0);
        if lid.w < -300.0 || lid.a == 0.0 {
            self.eye.step(to(lid.a + lid.w * 0.06), 900.0, 60.0);
        } else {
            self.eye.step(if lid.held { to(lid.a) } else { 1.0 }, 95.0, 19.0);
        }
        self.near.step(r.view().closeup as u8 as f32, 130.0, 22.0);
        self.glow.step(lit(r) as u8 as f32, 160.0, 25.0);
        if !r.touched() {
            let h = self.lower(r);
            let cm = room::ZOOM[1] / (-h.at[2] - Self::FACE);
            self.hand = ((160.0 + h.at[0] * cm, 120.0 - h.at[1] * cm), cm);
        }
        let looks = looks(r, self.frames);
        self.looks = (looks, looks == self.looks.0 && !flight::moving(r));
        let news = self.stale && !self.asked;
        self.asked = self.stale;
        news || was != (self.near, self.glow, self.eye)
    }
    fn unseen(&self) -> bool {
        self.looks.1
    }
    fn ticking(&self, r: &Lie) -> bool {
        let v = r.view();
        // Calls and downloads run between LCD paints. The backlight also
        // keeps time for the short wait before a fallen plane can start again.
        v.backlight != 0
            || v.lid.a > 45.0
                && (v.display.screen == CALLING
                    || ONLINE.contains(&v.display.screen)
                    || v.display.screen == PLAY && v.display.plane < 3 && v.display.paused == 0)
    }
    fn uploads(&mut self, _r: &Lie, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            self.fresh = true;
            if core::mem::take(&mut self.made) {
                out.push(Upload { tex: FACE, what: Fill::Drop });
            }
            return;
        }
        if !self.made {
            self.made = true;
            self.held = [0; HIGH / 8 + 1];
            out.push(Upload { tex: FACE, what: Fill::Make { w: SIDE, h: SIDE, clear: false, smooth: true } });
        }
        if !core::mem::take(&mut self.fresh) {
            return;
        }
        let w = if self.lies { 200 } else { 112 };
        let mut fresh = 0..0;
        for (i, (held, strip)) in self.held.iter_mut().zip(self.dots.chunks(8 * ROW)).enumerate() {
            let rows = strip.chunks(ROW).flat_map(|row| row[..w].as_chunks::<2>().0);
            let now = sum(rows.map(|p| p[0] as u32 | (p[1] as u32) << 16)) | 1;
            if core::mem::replace(held, now) != now {
                fresh = if fresh.is_empty() { i } else { fresh.start }..i + 1;
            }
        }
        if !fresh.is_empty() {
            let (y, h) = (fresh.start as u16 * 8, fresh.len() as u16 * 8);
            let all = tiles(&self.dots[..], (0, y as usize), w, h as usize);
            out.push(Upload { tex: FACE, what: Fill::Part { x: 0, y, w: w as u16, h, tiles: all } });
        }
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Button | Sound::Release | Sound::Hinge => 40,
            _ => 100,
        }
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        self.ear.pitch = 1.0;
        let (takes, loud, vary): (&'static [u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Button, k) => {
                self.ear.digit = (k < 12).then_some(k);
                (&snd::DOWN, 0.75, 0.05)
            }
            (Sound::Release, _) => (&snd::UP, 0.7, 0.06),
            (Sound::Shut, _) => (&snd::SHUT, 0.9, 0.04),
            (Sound::Open, _) => (&snd::OPEN, 0.85, 0.04),
            (Sound::Snap, _) => (&snd::CATCH, 0.9, 0.05),
            (Sound::Hinge, _) => (&snd::HINGE, 0.8, 0.06),
            (Sound::Flap, _) => (&snd::FLAP, 0.8, 0.05),
            (Sound::Call, 8) => return Some(self.note(SCALE[self.ear.roofs % 5], 0.32)),
            (Sound::Call, 9) => (&snd::CRASH, 0.8, 0.05),
            (Sound::Call, k) => {
                if let Some(&tune) = TUNES.get(k as usize).filter(|t| !t.is_empty()) {
                    self.ear.tune = tune;
                    self.ear.wait = tune[0].0 + 1;
                }
                return None;
            }
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn draw(&mut self, r: &Lie, e: &mut Easel) {
        let v = r.view();
        let (open, roll) = pose(r, e);
        // as long as the folded lid hides it a few letters at a time are enough, and none in the picture in which all the rest begins
        let hidden = open <= 0.0;
        if !(hidden && self.frames < 2) && core::mem::take(&mut self.stale) {
            let (t, letters) = (&*e.t, self.letters.most(hidden.then_some(12)));
            let layers = flight::moving(r);
            let glyph = |c, size| letters.get(t, c, size);
            let painted = if layers { r.sky(&mut self.dots, glyph) } else { r.lcd(&mut self.dots, None, glyph) };
            match painted {
                Some((w, _)) => {
                    self.fresh = true;
                    self.lies = w > 110;
                    self.layers = layers && self.lies;
                    self.stale = letters.short() || t.waits();
                    self.asked = self.stale;
                }
                // another telephone paints at the same moment
                None => {
                    self.stale = true;
                    self.asked = false;
                }
            }
        }
        let at = Mat::moved(0.0, 0.0, 0.03 * e.stir);
        let lid = Self::lid(open, &at);
        Self::shadows(open, roll, e, &at);
        let head = lid * Mat::moved(0.0, DISC, 0.0) * Mat::turn_z(roll * PI / 180.0);
        e.look(PLASTIC);
        e.mesh(art::LOW, art::ATLAS, &at);
        e.mesh(art::SIDE, art::ATLAS, &(at * Mat::moved(0.07 * v.side, 0.0, 0.0)));
        e.mesh(art::ARM, art::ATLAS, &lid);
        // folded, its face looks at the keys, and the room is not seen in it
        e.look(Look { mirror: PLASTIC.mirror * (0.15 + 0.85 * smooth(open * 4.0)), ..PLASTIC });
        e.mesh(art::HEAD, art::ATLAS, &head);
        e.look(PLASTIC);
        // open, its outside looks at the mat, and it is seen again when the whole thing is turned over. What is seen so flat that
        // nobody can tell it from the shell is left out: both sides at once are too much for one picture.
        let eye = e.eye;
        let seen = |at: &Mat| {
            let on = eye.before(at);
            let (p, n) = (on.point([0.0; 3]), on.direction([0.0, 0.0, 1.0]));
            let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            dot(p, n) < -0.21 * libm::sqrtf(dot(p, p))
        };
        let back = seen(&(lid * Mat::turn_x(PI)));
        if back {
            e.mesh(art::BACK, art::ATLAS, &lid);
        }
        // Near the display, the keys lie outside the upper picture once it is fully open.
        let near = !e.lower && e.mat && self.eye.at > 0.98 && self.near.at > 0.98 && open > 0.98;
        if open > 0.025 && !near && seen(&at) {
            Self::keys(r, e, &at, open, Self::caps(open, back));
        }
        // a small milky window; behind it the lamp
        let on = blinks(r, self.frames);
        e.look(if on { GLOW } else { PLASTIC });
        e.l.mesh(art::LAMP, 0, art::ATLAS, &lid, Rgba(if on { [255, 122, 74, 255] } else { [164, 162, 166, 255] }));
        e.look(GLOW);
        if back {
            return;
        }
        // in the drawer nobody asks for its picture
        let made = self.made || e.mat || e.ground.is_some();
        let g = ((0.26 + 0.74 * self.glow.at.clamp(0.0, 1.0)) * 255.0) as u8;
        let light = if made { Rgba([g, g, g, 255]) } else { Rgba([52, 60, 68, 255]) };
        let face = if self.lies { art::LCD_LIES } else { art::LCD };
        e.l.mesh(face, 0, if made { FACE } else { art::BLANK }, &head, light);
        if made && self.layers {
            flight::draw(r, e, &head, light);
        }
        e.look(PANE);
        e.glass(art::GLASS, art::PANE, &head);
    }
}

/// `None` without memory for its display: then it stays where it is.
pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::with(Shown::with(no_dots()?))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Intent, Keys};

    struct Hand(Stage<Shown>, Demo, u64, Vec<Intent>);
    impl Hand {
        fn new() -> Hand {
            let mut h = Hand(Stage::new(), Demo::new(), 1000, Vec::new());
            h.go(Keys(0), None, 2);
            h
        }
        fn far() -> Hand {
            let mut h = Hand::new();
            h.press(Keys::Y, 90);
            assert!(!h.0.rules().view().closeup);
            h
        }
        /// The game is there and waits for the first beat of the wings.
        fn game() -> Hand {
            let mut h = Hand::new();
            for wait in [200, 30, 330, 60] {
                h.press(Keys::A, wait);
            }
            assert_eq!((h.0.rules().view().display.screen, h.roll()), (PLAY, 90.0));
            h
        }
        fn press(&mut self, k: Keys, after: u32) {
            self.go(k, None, 3);
            self.go(Keys(0), None, after);
        }
        fn lid(&self) -> f32 {
            self.0.rules().view().lid.a
        }
        fn roll(&self) -> f32 {
            self.0.rules().view().roll.a
        }
        fn go(&mut self, keys: Keys, touch: Option<(f32, f32)>, frames: u32) -> bool {
            let mut moves = false;
            for _ in 0..frames {
                self.2 += 17;
                let m = Moment { model: &self.1, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                let i = Input { now: self.2, dt: 17, keys, touch, ..Input::default() };
                moves = self.0.step(&m, &i, &mut self.3);
            }
            moves
        }
        fn picture(&mut self, keys: Keys, ms: u32) {
            self.2 += u64::from(ms);
            let m = Moment { model: &self.1, dt: ms as f32 / 1000.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            let i = Input { now: self.2, dt: ms, keys, ..Input::default() };
            self.0.step(&m, &i, &mut self.3);
        }
        fn pieces(&self) -> Vec<(i16, i16, u8, u8)> {
            let mut p = [ft_toys::handset::FlightPiece::default(); 32];
            self.0.rules().flight(&mut p).iter().map(|a| (a.x, a.y, a.pic, a.h)).collect()
        }
        fn drag(&mut self, from: (f32, f32), by: (f32, f32), frames: u32) {
            for f in 0..=frames {
                let t = f as f32 / frames as f32;
                self.go(Keys(0), Some((from.0 + by.0 * t, from.1 + by.1 * t)), 1);
            }
            self.go(Keys(0), None, 60);
        }
        fn sounds(&mut self) -> usize {
            self.3.drain(..).filter(|o| matches!(o, Intent::Sound(..))).count()
        }
    }

    #[test]
    fn the_last_digits_show_through_a_crack_in_the_lid() {
        assert!(!Shown::caps(0., true));
        assert!(Shown::caps(12. / 155., true));
        assert!(Shown::caps(45. / 155., true));
        assert!(!Shown::caps(1., false));
    }
    #[test]
    fn both_ends_of_the_sideways_screen_can_be_pushed() {
        for x in [125.0, 195.0] {
            let mut h = Hand::far();
            h.press(Keys::X, 60);
            h.drag((x, 56.0), (160.0 - x, 0.0), 15);
            assert_eq!(h.roll(), 0.0, "x {x}");
        }
    }
    #[test]
    fn the_mat_above_the_shorter_screen_is_free() {
        let mut h = Hand::far();
        h.press(Keys::X, 60);
        h.drag((160.0, 18.0), (45.0, 0.0), 20);
        assert_eq!(h.roll(), 90.0);
    }
    #[test]
    fn the_gap_between_digits_does_not_dial() {
        let mut h = Hand::new();
        for x in [145.0, 176.0] {
            h.go(Keys(0), Some((x, 135.0)), 3);
            h.go(Keys(0), None, 4);
        }
        assert_eq!(h.0.rules().view().display.number(), "");
    }
    #[test]
    fn a_second_push_reverses_a_fold_even_before_the_head_stands() {
        for roll in [false, true] {
            for gap in 1..18 {
                let mut h = Hand::far();
                if roll {
                    h.press(Keys::X, 60);
                }
                h.press(Keys::A, gap);
                h.press(Keys::A, 90);
                assert_eq!(h.lid(), 155.0, "gap {gap}, sideways {roll}");
            }
        }
    }
    #[test]
    fn the_glass_stays_in_the_upper_picture_as_both_hinges_move() {
        for far in [true, false] {
            let mut h = if far { Hand::far() } else { Hand::new() };
            for key in [Keys::X, Keys::X, Keys::A, Keys::A] {
                if !far && key == Keys::A {
                    h.go(Keys(0), Some((160., 14.)), 3);
                }
                for f in 0..70 {
                    h.go(if f == 0 && (far || key == Keys::X) { key } else { Keys(0) }, None, 1);
                    let (r, t) = (h.0.rules(), &h.0.thing);
                    let eye = room::upper(&t.upper(r));
                    let head = Shown::lid(h.lid() / 155., &Mat::ONE)
                        * Mat::moved(0., DISC, 0.)
                        * Mat::turn_z(h.roll().to_radians());
                    for x in [-1.99, 1.99] {
                        for y in [-2.53, 2.77] {
                            let py = eye.spot(&eye.before(&head), [x, y, -0.10]).1;
                            assert!(
                                (0.0..240.0).contains(&py),
                                "far {far}, frame {f}, lid {}, roll {}, y {py}",
                                h.lid(),
                                h.roll()
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn a_finger_turns_it_from_either_side_and_back() {
        for far in [false, true] {
            for way in [1.0, -1.0] {
                let mut h = if far { Hand::far() } else { Hand::new() };
                let y = if far { 60.0 } else { 14.0 };
                h.drag((160.0, y), (90.0 * way, 0.0), 20);
                assert_eq!((h.roll(), h.lid()), (90.0, 155.0), "far {far}, {way}");
                // near, only the arm is left on the lower screen; it belongs to the head for a finger
                h.drag((160.0, y), (90.0 * way, 0.0), 20);
                assert_eq!((h.roll(), h.lid()), (0.0, 155.0), "back, far {far}, {way}");
            }
        }
    }
    #[test]
    fn buttons_do_what_a_finger_does() {
        let mut h = Hand::far();
        h.press(Keys::X, 60);
        assert_eq!(h.roll(), 90.0);
        h.press(Keys::A, 90);
        assert_eq!((h.roll(), h.lid()), (0.0, 0.0), "folded, its screen up before that");
        h.press(Keys::A, 90);
        assert_eq!(h.lid(), 155.0);
    }
    #[test]
    fn b_is_a_wing_only_while_it_flies() {
        let mut h = Hand::game();
        for _ in 0..4 {
            h.sounds();
            h.press(Keys::B, 18);
            assert!(!h.0.back() && h.sounds() > 0);
        }
        h.go(Keys(0), None, 60 * 6);
        assert_eq!(h.0.rules().view().display.plane, 3, "nobody flies it");
        h.press(Keys::B, 40);
        assert!(h.0.back());
        // folded in the middle of a flight there is nothing to fly
        let mut h = Hand::game();
        h.press(Keys::B, 10);
        h.press(Keys::Y, 30);
        h.drag((160.0, 60.0), (0.0, 60.0), 8);
        h.go(Keys(0), None, 60);
        assert_eq!((h.lid(), h.0.rules().view().display.plane), (0.0, 1));
        h.press(Keys::B, 60);
        assert!(h.0.back());
    }
    /// Quick or slow, with a pen that trembles: a digit for each touch.
    #[test]
    fn each_touch_is_one_digit() {
        let shakes = [(0.0, 0.0), (1.4, 1.4), (-1.4, -1.4), (1.9, 0.0), (-1.4, 1.4), (0.0, 1.9)];
        for (down, up) in [(3, 4), (9, 5), (200, 5)] {
            let mut h = Hand::new();
            for k in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11] {
                let (x, y) = (Shown::SPOT.0 + KEYS[k][0] * Shown::CM, Shown::SPOT.1 - KEYS[k][1] * Shown::CM);
                (0..down).for_each(|f| _ = h.go(Keys(0), Some((x + shakes[f % 6].0, y + shakes[f % 6].1)), 1));
                h.go(Keys(0), None, up);
            }
            assert_eq!(h.0.rules().view().display.number(), "123456789*#", "{down} {up}");
        }
    }
    /// Two pens, or a very quick one: it is gone for a picture or two between two keys, and for two between two presses of one.
    #[test]
    fn digits_are_not_lost_however_fast_they_come() {
        for (keys, gone) in [([0, 2, 0, 5, 9, 1, 8, 3], 1), ([0, 2, 2, 2, 9, 1, 1, 3], 2)] {
            for down in 1..4 {
                let mut h = Hand::new();
                for k in keys {
                    let at = (Shown::SPOT.0 + KEYS[k][0] * Shown::CM, Shown::SPOT.1 - KEYS[k][1] * Shown::CM);
                    h.go(Keys(0), Some(at), down);
                    h.go(Keys(0), None, gone);
                }
                h.go(Keys(0), None, 6);
                let all: String = keys.iter().map(|&k| b"123456789*0#"[k] as char).collect();
                assert_eq!(h.0.rules().view().display.number(), all, "{down} {gone}");
            }
        }
    }
    /// Every place of the mat and every key is a wing while it flies, but for the one that ends it.
    #[test]
    fn whatever_is_touched_in_a_flight_is_a_wing() {
        let on = |k: usize| (Shown::SPOT.0 + KEYS[k][0] * Shown::CM, Shown::SPOT.1 - KEYS[k][1] * Shown::CM);
        let mut places: Vec<(f32, f32)> = (0..18).filter(|&k| k != 14).map(on).collect();
        places.extend([(12.0, 120.0), (300.0, 12.0), (300.0, 195.0), (160.0, 30.0), (100.0, 100.0)]);
        let plane = |h: &Hand| h.0.rules().view().display.plane;
        for at in places {
            let mut h = Hand::game();
            assert_eq!(plane(&h), 0);
            h.go(Keys(0), Some(at), 3);
            h.go(Keys(0), None, 12);
            assert!(plane(&h) == 1 && h.roll() == 90.0 && h.lid() == 155.0, "{at:?}");
        }
        for key in [Keys::A, Keys::B, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT] {
            let mut h = Hand::game();
            h.press(key, 6);
            assert_eq!(plane(&h), 1, "{key:?}");
        }
        for end in [true, false] {
            let mut h = Hand::game();
            h.go(if end { Keys::X } else { Keys(0) }, (!end).then_some(on(14)), 3);
            h.go(Keys(0), None, 20);
            assert_ne!(h.0.rules().view().display.screen, PLAY);
        }
    }
    #[test]
    fn after_sixty_times_it_stands_where_it_stood() {
        let mut h = Hand::new();
        let stands = |h: &Hand| [false, true].map(|lower| h.0.hold(lower).unwrap().at);
        let was = stands(&h);
        for _ in 0..60 {
            h.press(Keys::X, 50);
            h.press(Keys::Y, 30);
            h.press(Keys::A, 60);
            assert_eq!((h.lid(), h.roll()), (0.0, 0.0));
            h.press(Keys::A, 60);
            h.press(Keys::Y, 30);
            assert_eq!((h.lid(), h.roll()), (155.0, 0.0));
        }
        h.go(Keys(0), None, 200);
        assert_eq!(stands(&h), was);
    }
    #[test]
    fn b_puts_it_away_from_everywhere() {
        for (key, after) in [(Keys(0), 5), (Keys::A, 4), (Keys::A, 200), (Keys::X, 5), (Keys::Y, 30)] {
            let mut h = Hand::new();
            h.press(key, after);
            h.go(Keys::B, None, 3);
            let mut frames = 0;
            while !h.0.back() {
                h.go(Keys(0), None, 1);
                frames += 1;
                assert!(frames < 240, "{after}");
            }
        }
    }
    #[test]
    fn a_pen_that_trembles_still_taps() {
        let shakes = [(1.4, 1.4), (-1.4, -1.4), (1.9, 0.0), (0.0, 0.0), (-1.4, 1.4), (1.4, -1.4), (0.0, 1.9)];
        for (far, at) in [(false, (160.0, 14.0)), (true, (160.0, 60.0))] {
            let mut h = if far { Hand::far() } else { Hand::new() };
            for (x, y) in shakes {
                h.go(Keys(0), Some((at.0 + x, at.1 + y)), 1);
            }
            h.go(Keys(0), None, 90);
            assert_eq!((h.lid(), h.roll()), (0.0, 0.0), "far {far}");
        }
    }
    #[test]
    fn whatever_is_touched_answers() {
        for (far, open) in [(false, false), (false, true), (true, true)] {
            for (x, y) in (0..26 * 40).map(|i| ((i % 40 * 8) as f32, (i / 40 * 8) as f32)) {
                let mut h = if far { Hand::far() } else { Hand::new() };
                if !open {
                    h.go(Keys(0), Some((160.0, 14.0)), 3);
                    h.go(Keys(0), None, 60);
                }
                h.sounds();
                h.go(Keys(0), Some((x, y)), 2);
                let stirs = h.0.stirs();
                h.go(Keys(0), None, 20);
                assert!(stirs || h.sounds() > 0, "far {far}, open {open}, {x} {y}");
            }
        }
    }
    /// What was painted for a screen that stands is never shown on one that lies.
    #[test]
    fn the_picture_turns_with_the_head() {
        let mut h = Hand::new();
        h.go(Keys::X, None, 1);
        for _ in 0..40 {
            h.go(Keys(0), None, 1);
            let mut t = crate::Type::new();
            let mut l = crate::List::default();
            let m = Moment { model: &h.1, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            h.0.bottom(&m, &mut l, &mut t);
            // another test may be painting at this moment
            assert!(h.0.thing.stale || h.0.thing.lies == (h.roll() > 45.0));
        }
        assert_eq!(h.roll(), 90.0);
    }
    #[test]
    fn whole_tiles_include_the_last_two_rows() {
        let dots: Vec<_> = (0..PIXELS).map(|k| (k as u16).wrapping_mul(313)).collect();
        for w in [112, 200] {
            let got = tiles(&dots, (0, 0), w, HIGH.next_multiple_of(8));
            let want = ft_draw::tiled(w, HIGH.next_multiple_of(8), |x, y| {
                let p = dots[y * ROW + x];
                (p & 31) << 11 | (p >> 5 & 31) << 6 | (p >> 10 & 31)
            });
            assert_eq!(got, want);
        }
    }
    #[test]
    fn a_call_does_not_sleep_between_lcd_paints() {
        let mut h = Hand::new();
        h.press(Keys::A, 6);
        assert_eq!(h.0.rules().view().display.screen, 3);
        let mut quiet = 0;
        for _ in 0..200 {
            if !h.go(Keys(0), None, 1) {
                assert!(h.0.rest() <= 16);
                quiet += 1;
            }
        }
        assert!(quiet > 0);
        assert_eq!(h.0.rules().view().display.screen, 5);
    }
    #[test]
    fn the_town_keeps_moving_when_a_second_tick_is_due() {
        let mut h = Hand::game();
        let mut last = 0;
        let mut cloud = None;
        // The first double tick falls inside the hundred pictures of flight.
        for frame in 1..=325u64 {
            let ms = frame * 16_712_900 / 1_000_000;
            let flap = frame >= 226 && (frame - 226).is_multiple_of(32);
            h.picture(if flap { Keys::A } else { Keys(0) }, (ms - last) as u32);
            last = ms;
            if frame >= 226 {
                assert_eq!(h.0.rules().view().display.plane, 1);
                let x = h.pieces()[0].0;
                assert_ne!(cloud, Some(x), "still at {ms} ms");
                cloud = Some(x);
            }
        }
    }
    #[test]
    fn a_long_picture_counts_a_held_wing_once() {
        let (mut late, mut regular) = (Hand::game(), Hand::game());
        late.sounds();
        regular.sounds();
        late.picture(Keys::A, 100);
        regular.go(Keys::A, None, 3);
        assert_eq!(late.0.rules().view().display.plane, 1);
        assert_eq!(late.pieces(), regular.pieces());
        assert_eq!(late.sounds(), regular.sounds());
        late.picture(Keys::A, 0);
        assert_eq!(late.pieces(), regular.pieces());
        late.picture(Keys(0), 16);
        regular.go(Keys(0), None, 1);
        assert_eq!(late.pieces(), regular.pieces());
        late.picture(Keys::A, 33);
        regular.go(Keys::A, None, 2);
        assert_eq!(late.pieces(), regular.pieces());
        assert_eq!(late.sounds(), regular.sounds());
    }
    #[test]
    fn the_town_moves_every_picture_without_repainting_the_sky() {
        let mut h = Hand::game();
        let mut t = crate::Type::new();
        t.add(ft_draw::Font::Body, include_bytes!("../../../../assets/fonts/body.ftf").to_vec()).unwrap();
        let mut l = crate::List::default();
        let mut uploads = vec![];
        let mut last = None;
        for frame in 0..100 {
            let flap = frame % 32 == 0;
            assert!(h.go(if flap { Keys::A } else { Keys(0) }, None, 1));
            let m = Moment { model: &h.1, dt: room::STEP, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            // The shared letter painter can be busy with another test on the first frame.
            for _ in 0..1000 {
                t.begin();
                h.0.top(&m, &mut l, &mut t);
                if !h.0.thing.stale {
                    break;
                }
                std::thread::yield_now();
            }
            assert!(h.0.thing.layers && !h.0.thing.stale);
            assert_eq!(h.0.rules().view().display.plane, 1);
            let cloud = l
                .cmds
                .iter()
                .find_map(|cmd| match *cmd {
                    ft_draw::Cmd::Tris { tex, first, .. } if tex == art::CLOUD.tex => Some(l.verts[first as usize]),
                    _ => None,
                })
                .unwrap();
            assert_ne!(last, Some(cloud), "cloud did not move at {frame}");
            last = Some(cloud);
            uploads.clear();
            h.0.uploads(&mut uploads);
            assert_eq!(uploads.is_empty(), frame != 0, "LCD upload at {frame}");
        }
        h.go(Keys(0), None, 180);
        assert_eq!(h.0.rules().view().display.plane, 3);
        assert!(h.0.thing.stale && !flight::moving(h.0.rules()));
    }

    /// Everything at random: nothing jumps, gets lost, costs too much, or keeps it from the drawer.
    #[test]
    fn a_child_plays_with_it() {
        let keys = [Keys::A, Keys::A, Keys::X, Keys::Y, Keys::UP, Keys::DOWN, Keys::LEFT, Keys::RIGHT];
        for seed in 1..=20 {
            let (mut rng, mut h) = (ft_base::Rng::new(seed), Hand::new());
            for _ in 0..70 {
                let (n, from) = (1 + rng.below(30), (rng.range(60.0, 250.0), rng.range(0.0, 212.0)));
                let pull = (rng.range(-9.0, 9.0), rng.range(-9.0, 9.0));
                let what = rng.below(12);
                if what == 1 {
                    h.1.at = rng.below(h.1.queue.len() as u32) as usize;
                }
                for f in 0..n {
                    let pen = match what {
                        2..=5 => Some(from),
                        6..=9 => Some((from.0 + pull.0 * f as f32, (from.1 + pull.1 * f as f32).clamp(0.0, 212.0))),
                        _ => None,
                    };
                    let key = if what >= 8 && f < 4 { keys[rng.below(8) as usize] } else { Keys(0) };
                    let was = (h.0.thing.eye.at, h.0.thing.near.at, h.lid(), h.roll());
                    h.go(key, pen, 1);
                    let now = (h.0.thing.eye.at, h.0.thing.near.at, h.lid(), h.roll());
                    let at = format!("{seed}: {was:?} to {now:?}");
                    assert!((0.0..=155.0).contains(&now.2) && (0.0..=90.0).contains(&now.3), "{at}");
                    assert!((now.0 - was.0).abs() < 0.3 && (now.1 - was.1).abs() < 0.2, "{at}");
                    assert!((now.2 - was.2).abs() < 32.0 && (now.3 - was.3).abs() < 20.0, "{at}");
                    assert!(h.0.rules().view().display.money <= 30000);
                }
                h.go(Keys(0), None, rng.below(12));
            }
            h.go(Keys(0), None, 60 * 20);
            h.go(Keys::B, None, 45);
            h.go(Keys(0), None, 60);
            assert!(h.0.back(), "{seed}: stays");
        }
    }
    /// The light burns for ten seconds after a key: drawn when the display changes, and not all the time.
    #[test]
    fn in_the_dark_it_rests() {
        let mut h = Hand::new();
        h.go(Keys(0), None, 60 * 12);
        let drawn = (0..240).filter(|_| h.go(Keys(0), None, 1)).count();
        assert!(drawn <= 8, "{drawn} of 240");
    }
}
