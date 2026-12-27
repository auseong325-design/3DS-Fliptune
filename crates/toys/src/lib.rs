// SPDX-License-Identifier: MIT
//! Rules only. One frame per step, four substeps for the fast mechanisms.
//! Feed debounced touch edges (a missing sample isn't Up) and held buttons.
//! Origin at the object centre, +x right, +y up. Angles in radians unless marked.
//! Read events after each step, including the last frame that reached rest.
#![no_std]
pub mod cd;
pub mod floppy;
pub mod globe;
pub mod keys;
pub mod phys;
pub mod pinwheel;
use core::f32::consts::{PI, TAU};
pub const A: u16 = 1;
pub const B: u16 = 2;
pub const X: u16 = 4;
pub const Y: u16 = 8;
pub const LEFT: u16 = 16;
pub const RIGHT: u16 = 32;
pub const UP: u16 = 64;
pub const DOWN: u16 = 128;
pub const SLOP: f32 = 0.13;
const DT: f32 = 1. / 240.;
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Tune<'a> {
    pub id: u32,
    pub next: u32,
    pub title: &'a str,
    pub artist: &'a str,
    pub playing: bool,
    pub ms: u32,
    pub length: u32,
    pub level: f32,
    pub beat: f32,
    pub queue: u16,
    pub index: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sound {
    #[default]
    Tap,
    Snap,
    Bottom,
    Return,
    Release,
    Knock,
    Wind,
    Stop,
    Open,
    Shut,
    Seek,
    Step,
    Flick,
    Paper,
    Flap,
    Glass,
    Bubble,
    Peg,
    Ring,
    Pump,
    Fall,
    Coin,
    Roll,
    Shutter,
    Flash,
    Rewind,
    Tooth,
    Pluck,
    Clack,
    Button,
    Call,
    Hinge,
    Lever,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Action {
    #[default]
    None,
    Pause,
    Previous,
    Next,
    Star,
    Seek(u32),
    Note,
    Photo,
    /// `inner`: of the one who holds it, by the eye beside the upper screen
    TakePhoto {
        inner: bool,
    },
    Prize(u32),
    Cylinder,
    Song,
    Hint,
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub sound: Sound,
    pub hard: f32,
    pub pan: f32,
    pub part: u8,
    pub action: Action,
}
#[derive(Default)]
pub struct Events {
    items: [Event; 32],
    len: usize,
}
impl Events {
    pub fn list(&self) -> &[Event] {
        &self.items[..self.len]
    }
    fn push(&mut self, event: Event) {
        if self.len < self.items.len() {
            self.items[self.len] = event;
            self.len += 1;
        } else if let Some(idx) = self
            .items
            .iter()
            .position(|e| e.action == Action::None && (e.hard < event.hard || event.action != Action::None))
        {
            self.items[idx] = event;
        }
    }
    fn hit(&mut self, sound: Sound, hard: f32, pan: f32, part: u8) {
        self.push(Event { sound, hard: unit(hard), pan: axis(pan), part, ..Event::default() });
    }
    fn act(&mut self, action: Action) {
        self.push(Event { action, ..Event::default() });
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(f32, f32),
    Move(f32, f32),
    Up,
    Cancel,
}
/// Touches that came before the step that sees the last one end: a new one begins in the step after it.
#[derive(Default, Clone, Copy, Debug)]
struct Later {
    touches: [Option<Touch>; 4],
    n: usize,
}
/// Gravity in the upper screen's frame when the sensor is off.
pub const UPRIGHT: [f32; 3] = [0., -1., 0.];

#[derive(Clone, Copy, Debug)]
pub struct Input {
    later: Later,
    pub start: [f32; 2],
    pub pos: [f32; 2],
    pub delta: [f32; 2],
    pub down: bool,
    pub held: bool,
    pub drag: bool,
    pub up: bool,
    pub cancel: bool,
    /// Steps since the last place of the finger came in: a pen that lies still tells its place in every picture, one that has left
    /// says nothing for some steps before `up`
    pub quiet: u8,
    pub keys: u16,
    pub pressed: u16,
    pub released: u16,
    pub tilt: [f32; 2],
    /// Unit direction of the ground, x right, y up, z towards the eye.
    pub ground: [f32; 3],
    pub shake: f32,
    /// To and fro: the way of a shake, and for how many steps already
    fro: bool,
    shaken: u8,
    pub pad: [f32; 2],
}
impl Default for Input {
    fn default() -> Self {
        Self {
            later: Later::default(),
            start: [0.; 2],
            pos: [0.; 2],
            delta: [0.; 2],
            down: false,
            held: false,
            drag: false,
            up: false,
            cancel: false,
            quiet: 0,
            keys: 0,
            pressed: 0,
            released: 0,
            tilt: [0.; 2],
            ground: UPRIGHT,
            shake: 0.,
            fro: false,
            shaken: 0,
            pad: [0.; 2],
        }
    }
}

pub fn direction([x, y, z]: [f32; 3]) -> [f32; 3] {
    let r = x * x + y * y + z * z;
    if !(r.is_finite() && r > 0.000001) {
        return UPRIGHT;
    }
    let k = 1. / libm::sqrtf(r);
    [x * k, y * k, z * k]
}

/// Resolve the ground in the axes of an object the pen has turned.
/// The cross product of down and back points right.
fn in_frame([x, y, z]: [f32; 3], d: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    if [x, y, z] == UPRIGHT {
        return d;
    }
    let right = [d[1] * b[2] - d[2] * b[1], d[2] * b[0] - d[0] * b[2], d[0] * b[1] - d[1] * b[0]];
    direction([0, 1, 2].map(|k| x * right[k] - y * d[k] - z * b[k]))
}
fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.
    }
}
fn axis(x: f32) -> f32 {
    finite(x).clamp(-1., 1.)
}
fn unit(x: f32) -> f32 {
    finite(x).clamp(0., 1.)
}
fn follow(x: &mut f32, want: f32, rate: f32) {
    *x += (want - *x) * rate;
    if (*x - want).abs() < 0.0001 {
        *x = want;
    }
}
fn approach(x: &mut f32, want: f32, rate: f32) {
    *x += (want - *x).clamp(-rate, rate);
}
pub fn fx(x: f32) -> i32 {
    (x * 65536.) as i32
}
fn dist([x, y]: [f32; 2]) -> f32 {
    x * x + y * y
}
/// Steps that a hand pushes one way when it shakes without a pause
const SWAY: u8 = 6;
impl Input {
    /// How much of the ground is in the picture for something that lies on the mat: 0 as long as the mat carries it, 1 when the
    /// console stands on its side or upside down
    fn off_mat(&self) -> f32 {
        let [_, y, z] = self.ground;
        ((0.88 + 0.978 * y + 0.208 * z) * 1.6).clamp(0., 1.)
    }
    fn key(&self, k: u16) -> bool {
        self.keys & k != 0
    }
    fn press(&self, k: u16) -> bool {
        self.pressed & k != 0
    }
    fn cross(&self) -> f32 {
        self.key(RIGHT) as i32 as f32 - self.key(LEFT) as i32 as f32
    }
    /// A shake goes to and fro: above 0 one way, below it the other
    fn jerk(&self) -> f32 {
        if self.fro {
            -self.shake
        } else {
            self.shake
        }
    }
    fn tap(&self) -> bool {
        self.up && !self.drag && !self.cancel
    }
    fn turn(&self, cx: f32, cy: f32) -> f32 {
        let [x, y] = [self.pos[0] - cx, self.pos[1] - cy];
        let [u, v] = [x - self.delta[0], y - self.delta[1]];
        if !self.drag || self.delta == [0.; 2] || dist([u, v]) < 0.04 || dist([x, y]) < 0.04 {
            return 0.;
        }
        libm::atan2f(u * y - v * x, u * x + v * y).clamp(-0.65, 0.65)
    }
}
macro_rules! controls {
    () => {
        pub fn events(&self) -> &[Event] {
            self.out.list()
        }
        pub fn rest(&self) -> bool {
            self.rest
        }
        pub fn touch(&mut self, t: Touch) {
            let i = &mut self.input;
            if i.later.n > 0 || i.up && matches!(t, Touch::Down(..)) {
                if let Some(free) = i.later.touches.get_mut(i.later.n) {
                    *free = Some(t);
                    i.later.n += 1;
                }
                self.rest = false;
                return;
            }
            match t {
                Touch::Down(x, y) if !i.held && !i.up && x.is_finite() && y.is_finite() => {
                    i.start = [x.clamp(-100., 100.), y.clamp(-100., 100.)];
                    i.pos = i.start;
                    i.held = true;
                    i.down = true;
                    i.quiet = 0;
                }
                Touch::Move(x, y) if i.held && x.is_finite() && y.is_finite() => {
                    i.quiet = 0;
                    let p = [x.clamp(-100., 100.), y.clamp(-100., 100.)];
                    let d = [p[0] - i.start[0], p[1] - i.start[1]];
                    if !i.drag && dist(d) <= SLOP * SLOP {
                        return;
                    }
                    let first = !i.drag;
                    i.drag = true;
                    let f = if first { SLOP / libm::sqrtf(dist(d)) } else { 0. };
                    for k in 0..2 {
                        i.delta[k] = (i.delta[k] + p[k] - i.pos[k] - d[k] * f).clamp(-3., 3.);
                    }
                    i.pos = p;
                }
                Touch::Up | Touch::Cancel if i.held => {
                    i.up = true;
                    i.held = false;
                    i.cancel = t == Touch::Cancel;
                    if i.cancel {
                        i.delta = [0.; 2];
                    }
                }
                _ => return,
            }
            self.rest = false;
        }
        pub fn keys(&mut self, held: u16) {
            let i = &mut self.input;
            i.pressed |= held & !i.keys;
            i.released |= i.keys & !held;
            if i.keys != held {
                self.rest = false;
            }
            i.keys = held;
        }
        pub fn pad(&mut self, x: f32, y: f32) {
            let p = [axis(x), axis(y)];
            self.rest &= p == self.input.pad;
            self.input.pad = p;
        }
        pub fn tilt(&mut self, x: f32, y: f32) {
            let p = [axis(x), axis(y)].map(|v| if v.abs() < 0.04 { 0. } else { v });
            self.rest &= p == self.input.tilt;
            self.input.tilt = p;
        }
        pub fn ground(&mut self, down: [f32; 3]) {
            if self.input.ground != down {
                let p = direction(down);
                self.rest &= p == self.input.ground;
                self.input.ground = p;
            }
        }
        pub fn shake(&mut self, power: f32) {
            self.input.shake = self.input.shake.max(unit(power));
            self.rest &= self.input.shake == 0.;
        }
        fn finish(&mut self, idle: bool) {
            let i = &mut self.input;
            let was = i.shaken;
            self.rest = idle && !i.held && i.keys == 0 && i.shake == 0. && i.pad == [0.; 2];
            i.shaken = if i.shake > 0. { i.shaken + 1 } else { 0 };
            // a new push, or one that lasts
            if i.shaken == SWAY || i.shaken == 0 && was > 0 {
                (i.fro, i.shaken) = (!i.fro, 0);
            }
            i.shake = 0.;
            i.pressed = 0;
            i.released = 0;
            i.down = false;
            i.up = false;
            i.cancel = false;
            i.delta = [0.; 2];
            i.quiet = i.quiet.saturating_add(1);
            if !i.held {
                i.drag = false;
            }
            for t in core::mem::take(&mut i.later).touches.into_iter().flatten() {
                self.touch(t);
            }
        }
    };
}
pub trait Rules: Default {
    const ID: u8;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, out: &mut Events);
    fn idle(&self) -> bool;
    fn encode(&self) -> [u8; 8];
    fn decode(&mut self, b: [u8; 8]);
}
pub struct Toy<M: Rules> {
    state: M,
    input: Input,
    out: Events,
    rest: bool,
}
impl<M: Rules> Default for Toy<M> {
    fn default() -> Self {
        Self { state: M::default(), input: Input::default(), out: Events::default(), rest: false }
    }
}
impl<M: Rules> Toy<M> {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn view(&self) -> &M {
        &self.state
    }
    controls!();
    pub fn step(&mut self, t: &Tune<'_>) {
        self.out.len = 0;
        let t = Tune { level: unit(t.level), beat: unit(t.beat), ms: t.ms.min(t.length), ..*t };
        self.state.tick(&self.input, &t, &mut self.out);
        self.finish(self.state.idle());
    }
    pub fn save(&self) -> [u8; 10] {
        let mut b = [1, M::ID, 0, 0, 0, 0, 0, 0, 0, 0];
        b[2..].copy_from_slice(&self.state.encode());
        b
    }
    pub fn load(&mut self, b: &[u8]) -> bool {
        let [1, id, rest @ ..] = b else {
            return false;
        };
        if *id != M::ID || rest.len() != 8 {
            return false;
        }
        let mut data = [0; 8];
        data.copy_from_slice(rest);
        *self = Self::new();
        self.state.decode(data);
        true
    }
}
pub mod camera;
pub mod capsule;
pub mod card;
pub mod kaleidoscope;
pub mod musicbox;
pub mod rings;
pub mod spring;
pub mod viewer;

pub mod body;
pub mod handset;
pub mod lie;
pub mod phone;
