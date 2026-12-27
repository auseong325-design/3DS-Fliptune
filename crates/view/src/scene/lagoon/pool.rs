// SPDX-License-Identifier: MIT
//! The upper screen: a disc floats in the lagoon, light wanders over the floor, bubbles rise. While music plays the disc
//! turns 40 times a minute; when it stops, it runs out until its picture stands upright, the water calms down, and then
//! nothing moves any more.
use super::{ink, wave};
use crate::{
    art::{self, lagoon as a},
    kit,
    model::{Now, Playing},
    scene::{Moment, Scene},
    words,
};
use alloc::{boxed::Box, string::String, string::ToString};
use ft_base::Rng;
use ft_draw::{list::corner, mat::sin_cos, Align, Blend, Font, List, Nine, Rect, Rgba, Sprite, Tex, Type, Vtx};
use ft_text::turn;

#[cfg(test)]
mod tests;

const TURN: f32 = core::f32::consts::TAU;
/// Middle and radius of the disc, and how far behind the glass it floats
const DISC: (f32, f32, f32, f32) = (101.0, 122.0, 88.0, 4.0);
/// Rings of the disc as `art/lagoon/scene.py` paints them, 1 is the edge
const HUB: f32 = 0.385;
const EDGE: f32 = 0.965;
/// Corners round the disc. The outline is off by a fifth of a point at most.
const SIDES: usize = 48;
/// Turns a second
const SPEED: f32 = 40.0 / 60.0;
/// Seconds to start the current and to let it run out
const START: f32 = 2.5;
const CALM: f32 = 1.5;
/// After so many seconds the water is where it was: every wave and drift fits in a whole number of times
const ROUND: f32 = 900.0;

/// The card with the title, without its shadow
pub const CARD: Rect = Rect::new(206.0, 66.0, 184.0, 124.0);
/// How far it moves up to make room for the words of the song
const LIFT: f32 = 44.0;

const ACROSS: usize = 16;
const DOWN: usize = 10;
/// The first row of corners that the second net reaches
const DARK: usize = 2;
/// A corner of the water. Everything that does not change is worked out once.
#[derive(Clone, Copy, Default)]
struct Corner {
    /// Place in the two nets, and what the waves count from
    floor: (f32, f32),
    net: (f32, f32),
    phase: (f32, f32),
    /// The floor in the shade of the disc, the same without it, the light on it
    shaded: Vtx,
    clear: Vtx,
    light: Vtx,
}
type Sea = [[Corner; ACROSS + 1]; DOWN + 1];

fn sea() -> Box<Sea> {
    let mut s = Box::new([[Corner::default(); ACROSS + 1]; DOWN + 1]);
    for (j, row) in s.iter_mut().enumerate() {
        for (i, c) in row.iter_mut().enumerate() {
            // a little beyond the sides, where the eyes look past the edge of the glass
            let (x, y) = (-12.0 + 424.0 * i as f32 / ACROSS as f32, 240.0 * j as f32 / DOWN as f32);
            let q = y / 240.0;
            // the floor comes towards the eye: finer and further away above
            let here = |c: Rgba| corner((x, y), (0.0, 0.0), c, 14.0 - 6.0 * q);
            let near = 1.5 - 0.62 * q;
            let v = y * (1.5 - 0.31 * q) * 1.2;
            c.floor = ((x - 200.0) * near + 256.0, v);
            c.net = ((x - 200.0) * near * 0.74 + 128.0, v * 0.80);
            c.phase = (x / 150.0 + y / 260.0, y / 120.0 + x / 330.0);
            // the disc keeps the light from the floor
            let (dx, dy) = ((x - 112.0) / 96.0, (y - 180.0) / 46.0);
            let far = dx * dx + dy * dy;
            let shade = 1.0 / (1.0 + far * far * far);
            let glow = 1.0 / (1.0 + ((x - 330.0) / 150.0) * ((x - 330.0) / 150.0) + (y / 110.0) * (y / 110.0));
            let depth = match q {
                q if q < 0.5 => ink::SHALLOW.mix(ink::MIDDLE, q * 2.0),
                q => ink::MIDDLE.mix(ink::DEEP, q * 2.0 - 1.0),
            };
            let clear = depth.mix(Rgba::WHITE, 0.45 * glow);
            c.clear = here(clear);
            c.shaded = here(clear.mix(ink::SHADE, 0.85 * shade));
            c.light = here(ink::NET.fade(1.3 * (q - DARK as f32 / DOWN as f32).max(0.0) * (1.0 - 0.88 * shade)));
        }
    }
    s
}

/// A bubble on its way up
#[derive(Clone, Copy, Default)]
struct Bubble {
    x: f32,
    y: f32,
    /// Points a second
    speed: f32,
    size: f32,
    phase: f32,
    front: bool,
}
const BUBBLES: [Sprite; 5] = [a::BUBBLE0, a::BUBBLE1, a::BUBBLE2, a::BUBBLE3, a::BUBBLE4];
/// Bubbles that cling to something: which picture, where its middle lies, depth
const RESTING: [(usize, f32, f32, f32); 5] = [
    (1, 193.0, 213.0, 2.0),
    (3, 206.0, 224.0, 2.0),
    (4, 372.0, 34.0, 6.0),
    (3, 226.0, 40.0, 7.0),
    (2, 381.0, 217.0, 5.0),
];

/// How the disc comes to rest: from this angle and speed, over `way` turns, in `time` seconds. Upright, like a thing that floats
/// with its weight below, and always within a few seconds, wherever and however slowly it turned.
#[derive(Clone, Copy)]
struct Rest {
    from: f32,
    speed: f32,
    way: f32,
    time: f32,
    since: f32,
}
impl Rest {
    fn new(from: f32, speed: f32) -> Rest {
        // on to the next upright place that leaves room to slow down; from a slow start it may be nearer to swing back
        let slow = speed < 0.9 * SPEED;
        let to = if slow { whole(from + 0.5 * speed) } else { libm::ceilf(from + 0.1 * speed) };
        let way = to - from;
        // three times the way at this speed is the time in which water slows it down evenly
        let calm = (0.9 + 1.8 * way.abs()).min(1.95);
        // Even just short of upright, allow a little overshoot instead of stopping abruptly.
        let time = if way * speed > 0.0 { calm.min(3.0 * way / speed).max(0.6) } else { calm };
        // For most of a turn keep cruising until the cubic can brake without first speeding up.
        let coast = if slow { 0.0 } else { (3.0 * way / speed - 2.0 * time).max(0.0) };
        let travel = coast * speed;
        Rest { from: from + travel, speed, way: way - travel, time: time - coast, since: -coast }
    }
    /// Angle and speed now: a curve that begins with the speed the disc had and ends with none
    fn at(&self) -> (f32, f32) {
        if self.since < 0.0 {
            return (self.from + self.speed * self.since, self.speed);
        }
        let u = self.since / self.time;
        let (start, end) = (self.speed * self.time, self.way);
        let angle = self.from + u * (start + u * (3.0 * end - 2.0 * start + u * (start - 2.0 * end)));
        (angle, (1.0 - u) * (self.speed + u * (6.0 * end / self.time - 3.0 * self.speed)))
    }
}

/// Corners at `SIDES` places round the disc, on an inner and an outer ring
type Rings = [[Vtx; SIDES + 1]; 2];
/// The disc as it lies in the water, with everything but what turns. It lies still most of the time.
struct Disc {
    /// What it was worked out for: tilt, place, how much of the cover is printed on it
    of: [f32; 4],
    silver: Rings,
    print: Rings,
    rainbow: Rings,
    rim: Rings,
    hub: [Vtx; 4],
}
pub struct Pool {
    sea: Box<Sea>,
    round: [(f32, f32); SIDES + 1],
    lies: Option<Box<Disc>>,
    /// Seconds of moving water, and how fast it moves, 0 to 1
    time: f32,
    flow: f32,
    /// Turns of the disc, 0 to 1
    angle: f32,
    speed: f32,
    rest: Option<Rest>,
    tilt: (f32, f32),
    bubbles: [Option<Bubble>; 7],
    wait: f32,
    rng: Rng,
    /// How much of the cover is printed on the disc, and whether that is the cover before the present one
    print: f32,
    before: bool,
    /// 1: the disc is out of sight, being changed
    out: f32,
    album: Option<Option<u32>>,
    away: f32,
    /// How far the card is up, and whether words of the song were shown with the last picture
    lift: f32,
    pub words: bool,
    title: String,
    name: kit::Run,
    /// What the last picture showed
    seen: (u32, u32, Playing, bool, Option<&'static crate::words::Words>),
}
impl Default for Pool {
    fn default() -> Self {
        Pool {
            sea: sea(),
            round: core::array::from_fn(|i| {
                let (s, c) = sin_cos((i % SIDES) as f32 * TURN / SIDES as f32);
                (c, s)
            }),
            lies: None,
            time: 0.0,
            flow: 0.0,
            angle: 0.0,
            speed: 0.0,
            rest: None,
            tilt: (0.0, 0.0),
            bubbles: [None; 7],
            wait: 1.2,
            rng: Rng::new(5),
            print: 0.0,
            before: false,
            out: 0.0,
            album: None,
            away: 0.0,
            lift: 0.0,
            words: false,
            title: String::new(),
            name: kit::Run::default(),
            seen: (u32::MAX, 0, Playing::Nothing, false, None),
        }
    }
}

/// Moves `v` towards `to` by at most `by`. True while it is on its way.
fn near(v: &mut f32, to: f32, by: f32) -> bool {
    let d = to - *v;
    if d.abs() <= by {
        *v = to;
    } else {
        *v += by.copysign(d);
    }
    d != 0.0
}
fn soft(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Pool {
    /// The disc runs, or runs out so that it comes to rest upright. True while it turns.
    fn spin(&mut self, on: bool, dt: f32) -> bool {
        if on {
            self.rest = None;
            near(&mut self.speed, SPEED, dt * SPEED / 0.9);
            self.angle += self.speed * dt;
            self.angle -= libm::floorf(self.angle);
        } else if self.speed != 0.0 || self.angle != 0.0 {
            let (angle, speed) = (self.angle, self.speed);
            let rest = self.rest.get_or_insert_with(|| Rest::new(angle, speed));
            rest.since += dt;
            if rest.since >= rest.time {
                self.rest = None;
                (self.angle, self.speed) = (0.0, 0.0);
                return true;
            }
            (self.angle, self.speed) = rest.at();
        } else {
            return false;
        }
        true
    }
    /// Another album: the disc leaves to the left, the next one comes in when its cover is there, or without it.
    fn change(&mut self, now: &Now, dt: f32) -> bool {
        let album = Some(now.album);
        if self.album.is_none() || now.state == Playing::Nothing {
            if self.album.is_none() && now.cover {
                // it was there before this water was
                self.print = 1.0;
            }
            self.album = album;
        }
        if self.album != album {
            self.away = 0.0;
            if self.out >= 1.0 {
                self.album = album;
                self.print = 0.0;
                self.before = false;
            } else {
                self.out = (self.out + dt / 0.32).min(1.0);
                // its own picture until it is out of sight, although the next one may be there already
                self.before = now.cover;
            }
            return true;
        }
        self.before = false;
        if self.out > 0.0 {
            self.away += dt;
            if now.cover || self.away > 0.5 {
                self.out = (self.out - dt / 0.5).max(0.0);
            }
            if now.cover && self.out > 0.95 {
                self.print = 1.0;
            }
            return true;
        }
        near(&mut self.print, now.cover as u32 as f32, dt / 0.3)
    }
    fn rise(&mut self, dt: f32) {
        for slot in &mut self.bubbles {
            if let Some(b) = slot {
                b.y -= b.speed * dt * (0.75 + 0.25 * b.size);
                b.size = (b.size + dt * 0.055).min(1.15);
                b.phase += dt * 0.42;
                if b.y < -24.0 {
                    *slot = None;
                }
            }
        }
        self.wait -= dt;
        if self.wait <= 0.0 {
            self.wait = self.rng.range(1.6, 4.2);
            // a large one with one or two small ones behind it, now and then a lone small one
            let front = self.rng.below(3) == 0;
            let x = if front { self.rng.range(24.0, 190.0) } else { self.rng.range(196.0, 392.0) };
            let n = self.rng.below(3);
            for k in 0..=n {
                let size = if k == 0 && n > 0 { self.rng.range(0.55, 0.8) } else { self.rng.range(0.2, 0.42) };
                let b = Bubble {
                    x: x + self.rng.range(-9.0, 9.0) * k as f32,
                    y: 252.0 + 15.0 * k as f32,
                    speed: 26.0 + 26.0 * size + self.rng.range(0.0, 6.0),
                    size,
                    phase: self.rng.unit(),
                    front,
                };
                if let Some(slot) = self.bubbles.iter_mut().find(|s| s.is_none()) {
                    *slot = Some(b);
                }
            }
        }
    }

    /// Only the floor, for pages that show other things on the water
    pub fn floor(&self, l: &mut List) {
        self.water(l, false, None);
    }
    /// `light`: with the light that plays on it and the shade of the disc
    fn water(&self, l: &mut List, light: bool, note: Option<Rect>) {
        let t = self.time;
        // both nets drift, against each other; the tiles are 512 and 256 points wide
        let drift = |v: f32, size: f32| v - size * (v / size) as i32 as f32;
        let tiles = |n: f32, size: f32| drift(t * n * size / ROUND, size);
        let (fx, fy) = (tiles(9.0, 512.0), tiles(8.0, 256.0));
        let (nx, ny) = (256.0 - tiles(23.0, 256.0), tiles(5.0, 256.0));
        let floor = |c: &Corner| {
            let (p, q) = c.phase;
            let u = c.floor.0 + 5.0 * wave(q + t * 0.11) + 2.5 * wave(p * 1.7 + t * 0.07);
            let v = c.floor.1 + 4.0 * wave(p - t * 0.09);
            if light { c.shaded } else { c.clear }.on((u + fx, v + fy))
        };
        let net = |c: &Corner| {
            let (p, q) = c.phase;
            let (u, v) = (c.net.0 - 6.0 * wave(p - t * 0.09), c.net.1 + 5.0 * wave(q * 1.3 + t * 0.13));
            c.light.on((u + nx, v + ny))
        };
        // Corners 2..5 of rows 3..6 span x = 41..120.5. Leave seven points for each eye.
        let hidden = note.is_some_and(|r| r.has(34.0, 72.0) && r.has(128.0, 144.0));
        self.rows(l, (a::WATER, Blend::Solid), 0, light, hidden, floor);
        if light {
            // begins where the water becomes deeper
            self.rows(l, (a::NET, Blend::Add), DARK, light, hidden, net);
        }
    }
    fn rows(
        &self,
        l: &mut List,
        (tex, blend): (Tex, Blend),
        from: usize,
        light: bool,
        hidden: bool,
        at: impl Fn(&Corner) -> Vtx,
    ) {
        let row = |j: usize| -> [Vtx; ACROSS + 1] { core::array::from_fn(|i| at(&self.sea[j][i])) };
        let mut above = row(from);
        for j in from..DOWN {
            let below = row(j + 1);
            // nothing of the middle is seen through the plate with the words of the song
            if light && self.lift >= 1.0 && (7..9).contains(&j) {
                l.band(tex, blend, &above[..2], &below[..2]);
                l.band(tex, blend, &above[ACROSS - 1..], &below[ACROSS - 1..]);
            } else if hidden && (3..6).contains(&j) {
                l.band(tex, blend, &above[..=2], &below[..=2]);
                l.band(tex, blend, &above[5..], &below[5..]);
            } else {
                l.band(tex, blend, &above, &below);
            }
            above = below;
        }
    }
    fn some(&self, l: &mut List, front: bool) {
        for b in self.bubbles.iter().flatten().filter(|b| b.front == front) {
            let points = 36.0 * b.size;
            let i = BUBBLES.iter().rposition(|s| s.w as f32 - 2.0 >= points).unwrap_or(0);
            let s = &BUBBLES[i];
            let x = b.x + (3.0 + 3.0 * b.size) * wave(b.phase);
            l.turned(s, x, b.y, 0.0, points / (s.w as f32 - 2.0), Rgba::WHITE, if front { 1.0 } else { 6.0 });
        }
    }

    /// The disc for this tilt, this place and so much of the cover on it
    fn lies(&self, of: [f32; 4]) -> Box<Disc> {
        let (cx, cy, r, z) = DISC;
        let [across, along, out, print] = of;
        let cx = cx - 215.0 * out * out;
        // how it lies in the water: two small angles, sines and cosines of them good enough
        let (yaw, pitch) = (0.24 + 0.16 * across, -0.20 + 0.14 * along);
        let (cy_, cp) = (1.0 - yaw * yaw / 2.0, 1.0 - pitch * pitch / 2.0);
        let place = |x: f32, y: f32| {
            let deep = (y * pitch - x * yaw) * r;
            let near = 1.0 - deep / 900.0;
            let at = (cx + (x * cy_ + y * pitch * yaw) * r * near, cy + y * cp * r * near);
            (at, z + deep * 0.12)
        };
        let ring = |k: f32, v: f32, c: &dyn Fn(f32) -> Rgba| -> [Vtx; SIDES + 1] {
            core::array::from_fn(|i| {
                let (at, z) = place(self.round[i].0 * k, self.round[i].1 * k);
                corner(at, (4.0, v), c(i as f32 / SIDES as f32), z)
            })
        };
        // the silver, or what is printed on it. Broad light from above lies across it and does not turn along.
        let light = -0.33 + 0.10 * across + 0.08 * along;
        let sheen = |p: f32| {
            let v = 0.5 + 0.34 * wave(2.0 * (p - light)) + 0.16 * wave(3.0 * (p - light) + 0.2);
            ink::SILVER_DARK.mix(ink::SILVER, v)
        };
        let printed = |p: f32| sheen(p).mix(Rgba::WHITE, 0.72).fade(print);
        let faint = |_: f32| Rgba::WHITE.fade(1.0 - 0.62 * print);
        let lit = |p: f32| ink::SILVER_DARK.mix(Rgba::WHITE, 0.55 + 0.45 * wave(p + 0.62));
        let k = a::HUB.w as f32 / 2.0 / r;
        let uv = ft_draw::list::texels(&a::HUB);
        Box::new(Disc {
            of,
            silver: [HUB, EDGE].map(|k| ring(k, 0.0, &sheen)),
            print: [HUB, EDGE].map(|k| ring(k, 0.0, &printed)),
            rainbow: [HUB, EDGE].map(|k| ring(k, 0.0, &faint)),
            // the clear edge and the clear middle
            rim: [ring(0.948, 0.0, &lit), ring(1.016, 16.0, &lit)],
            hub: core::array::from_fn(|i| {
                let (at, z) = place(if i & 1 == 0 { -k } else { k }, if i < 2 { -k } else { k });
                corner(at, uv[i], Rgba::WHITE, z)
            }),
        })
    }
    pub fn disc(&mut self, l: &mut List) {
        let of = [self.tilt.0, self.tilt.1, self.out, self.print];
        let d = match self.lies.take() {
            Some(d) if d.of == of => d,
            _ => self.lies(of),
        };
        let (sin, cos) = sin_cos(self.angle * TURN);
        let skin = |l: &mut List, tex: Tex, half: f32, rings: &Rings| {
            let turned = |n: usize, k: f32| -> [Vtx; SIDES + 1] {
                core::array::from_fn(|i| {
                    let (x, y) = self.round[i];
                    let (u, v) = ((x * cos + y * sin) * k * half, (y * cos - x * sin) * k * half);
                    rings[n][i].on((128.0 + u, 128.0 + v))
                })
            };
            l.band(tex, Blend::Alpha, &turned(0, HUB), &turned(1, EDGE));
        };
        if self.print < 1.0 {
            skin(l, a::SILVER, 125.0, &d.silver);
        }
        if self.print > 0.0 {
            let cover = if self.before { Tex::COVER_OLD } else { Tex::COVER };
            skin(l, cover, 128.0 / EDGE, &d.print);
        }
        // the rainbow stays where the light is; a disc is never quite flat, so it sways a little with every turn
        let light = -0.33 + 0.10 * self.tilt.0 + 0.08 * self.tilt.1;
        let sway = 0.018 * wave(self.angle) * (self.speed / SPEED).min(1.0);
        let from = 0.5 * (light + sway + 0.24 * self.tilt.0 + 0.12 * self.tilt.1);
        let bow = |n: usize, v: f32| -> [Vtx; SIDES + 1] {
            core::array::from_fn(|i| d.rainbow[n][i].on(((i as f32 / SIDES as f32 - from) * 512.0, v)))
        };
        l.band(a::RAINBOW, Blend::Alpha, &bow(0, 0.5), &bow(1, 31.5));
        l.band(a::RIM, Blend::Alpha, &d.rim[0], &d.rim[1]);
        l.band(a::HUB.tex, Blend::Alpha, &d.hub[..2], &d.hub[2..]);
        self.lies = Some(d);
    }

    fn card(&mut self, now: &Now, l: &mut List, t: &mut Type) {
        let y = CARD.y - whole(LIFT * soft(self.lift));
        l.sprite(&a::CARD, CARD.x - 8.0, y - 8.0, Rgba::WHITE, 0.0);
        let (x, w) = (CARD.x + 10.0, CARD.w - 20.0);
        let line = |dy: f32| Rect::new(x, y + dy, w, 16.0);
        if t.large {
            let r = Rect { h: 76.0, ..line(7.0) };
            let c = [ink::INK, ink::SOFT, ink::SOFT];
            let (_, wait) = crate::build::told(l, t, r, r.w, Align::Middle, c, now, self.name.since);
            self.name.drawn(wait);
        } else {
            self.names(now, l, t, line);
        }
        let bar = Rect::new(x + 5.0, y + 85.0, w - 10.0, 9.0);
        progress(l, bar, now, None, &a::FILL_GREEN);
        let y = y + 98.0;
        let (at, len) = (words::time(now.ms), words::length(now.len_ms));
        t.draw(l, Font::Body, bar.x, y, ink::INK, &at);
        t.draw_in(l, Font::Body, Rect::new(bar.x, y, bar.w, 0.0), Align::Right, ink::INK, &len);
        // the format in the middle of the bar, or between the times when one of them has hours. As if all digits were wide:
        // it must not move with every second
        let room =
            |s: &str| s.chars().map(|c| t.width(Font::Body, if c == ':' { ":" } else { "0" })).sum::<i32>() as f32;
        let (left, right) = (room(&at) + 6.0, room(&len) + 6.0);
        let want = t.width(Font::Small, now.format) as f32;
        let edge = left.max(right);
        let (left, right) = if bar.w - 2.0 * edge >= want { (edge, edge) } else { (left, right) };
        let between = Rect::new(bar.x + left, y + 1.0, bar.w - left - right, 0.0);
        // both have hours: only the kind of file, not half a number
        let kind = now.format.split(' ').next().unwrap_or("");
        let format = if want <= between.w { now.format } else { kind };
        t.draw_in(l, Font::Small, between, Align::Middle, ink::FAINT, format);
    }
    /// Title, artist and album on it in ordinary letters
    fn names(&mut self, now: &Now, l: &mut List, t: &mut Type, line: impl Fn(f32) -> Rect) {
        let Rect { x, w, .. } = line(0.0);
        let y = line(0.0).y;
        // the title: large when it is short, in two lines when it is long, and running when that is not enough
        let title = now.title;
        if t.width(Font::Body, title) as f32 * 2.0 <= w {
            let from = x + whole((w - t.width(Font::Body, title) as f32 * 2.0) / 2.0);
            t.twice(l, Font::Body, from, y + 11.0, ink::INK, title);
        } else {
            let lines = super::page::even(t, Font::Title, title, w, 3);
            match lines.len() {
                1 => t.draw_in(l, Font::Title, line(18.0), Align::Middle, ink::INK, title),
                2 => {
                    for (i, r) in lines.into_iter().enumerate() {
                        t.draw_in(
                            l,
                            Font::Title,
                            line(10.0 + 17.0 * i as f32),
                            Align::Middle,
                            ink::INK,
                            &turn::line(title, r),
                        );
                    }
                }
                _ => {
                    let r = line(18.0);
                    let wait = kit::text(l, t, Font::Title, r, Align::Left, ink::INK, title, self.name.since);
                    self.name.drawn(wait);
                }
            }
        }
        t.draw_in(l, Font::Title, line(45.0), Align::Middle, ink::SOFT, now.artist);
        t.draw_in(l, Font::Body, line(65.0), Align::Middle, ink::SOFT, now.album_name);
    }
}

pub fn whole(v: f32) -> f32 {
    (v + 0.5) as i32 as f32
}

/// The groove for the place in the song, what has been heard, the knob. `at`: 9 points high
pub fn progress(l: &mut List, at: Rect, now: &Now, grab: Option<f32>, fill: &Nine) -> f32 {
    let part = if now.len_ms == 0 { 0.0 } else { crate::build::over(now, grab) };
    let x = whole(at.x + part * at.w);
    l.nine(&a::TROUGH, at, Rgba::WHITE, 0.0);
    // the ends of an A-B repeat
    for ms in [now.ab.0, now.ab.1].into_iter().flatten() {
        let x = whole(at.x + at.w * (ms as f32 / now.len_ms.max(1) as f32).min(1.0));
        l.rect(Rect::new(x - 1.0, at.y - 3.0, 2.0, at.h + 6.0), ink::GOLD, 0.0);
    }
    if x > at.x {
        l.nine(fill, Rect::new(at.x, at.y + 1.0, x - at.x, 7.0), Rgba::WHITE, 0.0);
    }
    l.sprite(&a::KNOB, x - 10.0, at.y - 5.0, Rgba::WHITE, 0.0);
    x
}

impl Scene for Pool {
    fn group(&self) -> u16 {
        art::LAGOON
    }
    fn step(&mut self, m: &Moment) -> bool {
        let (now, dt) = (m.model.now(), m.dt);
        let on = m.plays();
        let mut moves = self.spin(on, dt);
        moves |= self.change(&now, dt);
        moves |= near(&mut self.flow, on as u32 as f32, dt / if on { START } else { CALM });
        if self.flow > 0.0 {
            // The water and bubbles share one clock, including the wait for the next bubble.
            let water = dt * soft(self.flow);
            self.time += water;
            if self.time > ROUND {
                self.time -= ROUND;
            }
            self.rise(water);
            moves = true;
        }
        for (v, to) in [(&mut self.tilt.0, m.tilt.0), (&mut self.tilt.1, m.tilt.1)] {
            // a hand is never quite still
            if (to - *v).abs() > 0.02 {
                *v += (to - *v) * (dt * 9.0).min(1.0);
                moves = true;
            }
        }
        moves |= near(&mut self.lift, self.words as u32 as f32, dt / 0.18);
        if self.title != now.title {
            self.title = now.title.to_string();
            self.name.begin();
            moves = true;
        }
        moves |= self.name.step(m.run());
        let seen = (now.id, now.ms / 1000, now.state, now.cover, Some(m.model.words()));
        moves |= seen != self.seen;
        self.seen = seen;
        moves
    }
    fn rest(&self) -> u32 {
        self.name.rest()
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.draw_under(m, l, t, None);
    }
    fn draw_under(&mut self, m: &Moment, l: &mut List, t: &mut Type, note: Option<Rect>) {
        let now = m.model.now();
        l.clear(ink::MIDDLE);
        self.water(l, true, note);
        for &(i, x, y, z) in RESTING.iter().filter(|b| b.3 > 4.0) {
            let s = &BUBBLES[i];
            l.sprite(s, x - (s.w / 2) as f32, y - (s.h / 2) as f32, Rgba::WHITE, z);
        }
        self.some(l, false);
        self.disc(l);
        self.some(l, true);
        for &(i, x, y, z) in RESTING.iter().filter(|b| b.3 <= 4.0) {
            let s = &BUBBLES[i];
            l.sprite(s, x - (s.w / 2) as f32, y - (s.h / 2) as f32, Rgba::WHITE, z);
        }
        self.name.hidden();
        if now.state != Playing::Nothing {
            return self.card(&now, l, t);
        }
        let r = Rect::new(212.0, 106.0, 166.0, 41.0);
        l.nine(&a::LABEL, r, Rgba::WHITE, 0.0);
        let at = Rect::new(r.x + 8.0, r.y + 10.0, r.w - 17.0, 20.0);
        t.label(l, Font::Title, at, Align::Middle, ink::INK, m.model.words().not_playing);
    }
}
