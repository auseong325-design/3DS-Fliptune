// SPDX-License-Identifier: MIT
//! The wooden drawer that the toys lie in: from straight above on the lower screen, for the hand, and from the front on the upper
//! one. A thing that is touched comes up from where it lies until it is held as its toy shows it, and goes back the same way.
use super::{
    bar,
    body::{self, Body, Eye, Hold, Pencil, Writing, LOWER, MAT, REST, UPPER},
    tape::Tape,
    voices::Voices,
    Given,
};
use crate::{
    art::{cassette as art, cassette_snd as snd},
    model::Playing,
    scene::Moment,
    Input, Intent, Keys,
};
use alloc::vec::Vec;
use ft_draw::{List, Look, Mat, Rect, Rgba, Type};

/// The group of assets that the drawer and the things in it draw from
pub const GROUP: u16 = crate::art::CASSETTE;
/// What of the lower screen is for the hand. Tabs and the small bar lie over the rest.
pub const HAND: Rect = Rect::new(7.0, 28.0, 306.0, 172.0);
/// Points to the centimetre on the floor, on the lower screen, and where the middle of the floor is seen
const CM: f32 = 11.0;
const MIDDLE: (f32, f32) = (160.0, 114.5);
/// Seconds on the way up or down
const WAY: f32 = 0.25;
const SLACK: f32 = 8.0;

/// Where a thing lies: from the middle of the floor, in cm, and turned
struct Place {
    number: u8,
    at: (f32, f32),
    turn: f32,
    /// Its outline as it lies there, in cm from `at`, counter-clockwise
    outline: &'static [(f32, f32)],
}
const THINGS: [Place; 1] = [Place {
    number: super::CASSETTE,
    at: (-1.4, 0.75),
    turn: -0.11,
    outline: &[(-5.3, -3.2), (-4.0, -4.9), (3.9, -4.9), (5.3, -3.2), (5.3, 3.4), (-5.3, 3.4)],
}];
impl Place {
    fn has(&self, p: (f32, f32)) -> bool {
        let (s, c) = ft_draw::mat::sin_cos(self.turn);
        let (x, y) = (p.0 - self.at.0, p.1 - self.at.1);
        let (x, y) = (x * c + y * s, y * c - x * s);
        let next = self.outline.iter().cycle().skip(1);
        self.outline.iter().zip(next).all(|(a, b)| (b.0 - a.0) * (y - a.1) >= (b.1 - a.1) * (x - a.0))
    }
}
/// The floor before the eye, above and below
const FLOOR: [Hold; 2] = [
    Hold { at: [0.0, 0.5, -56.0], turn: 0.0, tip: -0.56, side: 0.0, glass: 45.0, eyes: 1.5 },
    Hold {
        at: [0.0, (120.0 - MIDDLE.1) / CM, -body::ZOOM[1] / CM],
        turn: 0.0,
        tip: 0.0,
        side: 0.0,
        glass: 70.0,
        eyes: 0.0,
    },
];

pub struct Drawer {
    fresh: bool,
    /// The song, the tape and how far it was wound when the drawer was opened
    song: Option<(u32, u32)>,
    tape: Tape,
    place: f64,
    writing: Option<Writing>,
    /// 0 lies in the drawer, 1 is out. `way`: seconds it still moves up (or down, below 0)
    lift: f32,
    up: Option<bool>,
    press: f32,
    keys: Keys,
    /// Where the finger came down, and whether it was on the thing
    grip: Option<((f32, f32), bool)>,
    /// An empty place was touched: the thing stirs
    stir: f32,
    voices: Voices,
}
impl Default for Drawer {
    fn default() -> Self {
        Self::new()
    }
}
impl Drawer {
    pub fn new() -> Self {
        Drawer {
            fresh: true,
            song: None,
            tape: Tape::new(0, 0),
            place: 0.0,
            writing: None,
            lift: 0.0,
            up: None,
            press: 0.0,
            keys: Keys::default(),
            grip: None,
            stir: 0.0,
            voices: Voices::new(),
        }
    }
    /// The song that lies on the tape. True if it is another one than before.
    fn load(&mut self, m: &Moment) -> bool {
        let now = m.model.now();
        let song = (now.state != Playing::Nothing).then_some((now.id, now.len_ms));
        let other = self.fresh || song != self.song;
        if other {
            (self.song, self.writing) = (song, None);
            self.tape = Tape::new(now.id, now.len_ms);
            self.place = now.ms as f64;
        }
        other
    }
}
impl super::Chest for Drawer {
    fn group(&self) -> u16 {
        GROUP
    }
    /// B turns round what comes up. Otherwise it closes the drawer.
    fn keys(&self) -> Keys {
        if self.up == Some(true) {
            Keys::A | Keys::B
        } else {
            Keys::A
        }
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>) {
        let mut moves = self.load(m) | self.fresh;
        if self.fresh {
            // whatever is held when the drawer opens has been pressed for something else
            (self.fresh, self.keys) = (false, i.keys);
            self.grip = i.touch.map(|p| (p, false));
        }
        let down = |k: Keys| i.keys.has(k) && !self.keys.has(k);
        let (a, b) = (down(Keys::A), down(Keys::B));
        self.keys = i.keys;
        if let Some(mut up) = self.up {
            if up && b || !up && a {
                // it turns round where it is, from the one curve onto the other
                let k = self.eased();
                up = !up;
                self.up = Some(up);
                self.lift = if up {
                    1.0 - libm::sqrtf(1.0 - k)
                } else {
                    0.5 - libm::sinf(libm::asinf((1.0 - 2.0 * k).clamp(-1.0, 1.0)) / 3.0)
                };
                if up {
                    self.voices.once(m, i, out, snd::UP, 0.45, -0.1);
                }
            }
            self.lift += if up { m.dt } else { -m.dt } / WAY;
            if self.lift >= 1.0 && up {
                (self.lift, self.up, self.press) = (1.0, None, 0.0);
                return (true, Some((THINGS[0].number, Given::Nothing)));
            }
            if self.lift <= 0.0 && !up {
                (self.lift, self.up) = (0.0, None);
                self.voices.once(m, i, out, snd::DOWN, 0.5, -0.1);
            }
            return (true, None);
        }
        let mut take = a;
        match (i.touch, self.grip) {
            (Some(p), None) => {
                let floor = ((p.0 - MIDDLE.0) / CM, (MIDDLE.1 - p.1) / CM);
                let on = HAND.has(p.0, p.1) && THINGS.iter().any(|t| t.has(floor));
                if HAND.has(p.0, p.1) && !on {
                    self.stir = 1.0;
                }
                self.grip = Some((p, on));
            }
            (Some(p), Some((from, true))) if (p.0 - from.0).abs() + (p.1 - from.1).abs() > SLACK => {
                self.grip = Some((from, false));
            }
            (None, Some((_, on))) => {
                take |= on;
                self.grip = None;
            }
            _ => {}
        }
        // it comes a little towards the finger as soon as it is touched
        let to = matches!(self.grip, Some((_, true))) as u32 as f32;
        if self.press != to {
            self.press += (to - self.press) * (m.dt * 25.0).min(1.0);
            self.press = if (to - self.press).abs() < 0.01 { to } else { self.press };
            moves = true;
        }
        if self.stir > 0.0 {
            self.stir = (self.stir - m.dt / 0.2).max(0.0);
            moves = true;
        }
        if take {
            self.up = Some(true);
            self.voices.once(m, i, out, snd::UP, 0.45, -0.1);
        }
        (moves || take, None)
    }
    /// A thing comes back from where its toy showed it and is laid down where it lay.
    fn put(&mut self, _number: u8) {
        (self.lift, self.up, self.fresh) = (1.0, Some(false), true);
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.write(m, t);
        l.clear(Rgba::hex(0x1E1410));
        if self.covered() < 1.0 {
            scene(l, &body::upper(&FLOOR[0]), true);
        }
        self.thing(m, l, t, 0);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.write(m, t);
        l.clear(Rgba::hex(0x1E1410));
        if self.covered() < 1.0 {
            scene(l, &body::lower(&FLOOR[1]), false);
        }
        if self.up.is_none() {
            self.thing(m, l, t, 1);
        }
    }
    fn over(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        if self.up.is_some() {
            self.thing(m, l, t, 1);
            let below = (1.0 - self.eased()) * 36.0;
            bar::draw(l, t, m.model, None, 0.0, below);
        }
    }
}
impl Drawer {
    fn write(&mut self, m: &Moment, t: &Type) {
        self.load(m);
        if self.writing.is_none() {
            self.writing = Some(Writing::new(m.model, t, &self.tape));
        }
    }
    /// Quick to leave, slow to arrive, in both directions
    fn eased(&self) -> f32 {
        let t = self.lift.clamp(0.0, 1.0);
        match self.up {
            Some(true) => t * (2.0 - t),
            Some(false) => t * t * (3.0 - 2.0 * t),
            None => t,
        }
    }
    /// How far the mat hides the drawer. It is there before the cassette is large: the picture chip never paints all of both.
    fn covered(&self) -> f32 {
        ((self.eased() - 0.12) / 0.48).clamp(0.0, 1.0)
    }
    /// The cassette where it lies or on its way. `screen`: 0 above, 1 below
    fn thing(&self, m: &Moment, l: &mut List, t: &mut Type, screen: usize) {
        let Some(w) = &self.writing else { return };
        let k = self.eased();
        let (floor, out) = (&FLOOR[screen], [UPPER, LOWER][screen]);
        let make = [body::upper, body::lower][screen];
        let p = &THINGS[0];
        let stir = self.stir * (1.0 - self.stir) * 4.0;
        let lies = Hold {
            at: floor.view().point([p.at.0, p.at.1 + 0.25 * stir, -MAT + 0.9 * self.press]),
            turn: p.turn + 0.03 * stir,
            ..*floor
        };
        let covered = self.covered();
        if covered > 0.0 {
            l.camera(make(&out).cam);
            body::mat(l, &make(&out), t, (covered * 255.0) as u8);
        }
        let eye = make(&lies.to(&out, k));
        l.camera(eye.cam);
        let high = 5.0 * k * (1.0 - k) + 0.9 * self.press * (1.0 - k);
        body::shadow(l, &eye, &Mat::ONE, MAT + 0.002, high, 0.62 / (1.0 + high));
        let mut b = Body::still(&self.tape, self.place + (m.model.now().ms as f64 - self.place) * k as f64);
        b.pencil = Some(beside(k, b.reels[1].angle));
        b.draw(&eye, &Mat::ONE, [w, w], l, t);
    }
}
/// The pencil lies along the open edge of the cassette and is in the hub when that is up.
fn beside(k: f32, roll: f32) -> Pencil {
    let mix = |a: f32, b: f32| a + (b - a) * k;
    Pencil {
        at: (mix(-2.55, REST.at.0), mix(-4.35, REST.at.1)),
        up: mix(0.36, REST.up) + 9.0 * k * (1.0 - k),
        lean: (mix(1.0, REST.lean.0), mix(0.06, REST.lean.1)),
        roll: body::rolled(0.35, roll, k),
    }
}
fn scene(l: &mut List, eye: &Eye, desk: bool) {
    l.camera(eye.cam);
    l.look(&body::look(
        eye,
        Look { around: [0.46, 0.46, 0.46], shine: 0.26, power: 16.0, mirror: 0.25, facing: 0.02, ..Look::PAINTED },
    ));
    let white = Rgba::WHITE;
    l.mesh(art::BOX, 0, art::WOOD, &Mat::ONE, white);
    l.mesh(art::BITS, 0, art::WOOD, &Mat::ONE, white);
    if desk {
        l.mesh(art::DESK, 0, art::WOOD, &Mat::ONE, white);
    }
}
