// SPDX-License-Identifier: MIT
//! The sky over a small town, to the south: the stars, planets and the moon that stand there at this hour of this day. It turns
//! as slowly as the real one. A window is lit while music plays, and every few minutes a star falls.
use super::{
    paint::*,
    sky::{self, Place, View},
    stars::STARS,
    Thing, Tick,
};
use crate::{
    art::savers as art,
    model::{Intents, Playing},
    scene::Moment,
};
use alloc::{format, vec::Vec};
use ft_draw::{mat::sin_cos, Align, Blend, Font, Rect, Rgba, Sprite, Tex};

/// Seconds between two pictures of the sky: in this time it moves by a quarter of a point
const PACE: i64 = 20;
/// Seconds a falling star is seen
const FALL: f32 = 0.55;

/// A light with its place, size and colour
struct Light {
    x: f32,
    y: f32,
    bright: f32,
    kind: u8,
}
#[derive(Default)]
pub struct Night {
    lights: Vec<Light>,
    /// Places of the bright band, `BESIDE` of them beside each other
    band: Vec<Option<(f32, f32)>>,
    /// The moon, and the direction of the sun as seen from it: how much of it is lit and where
    moon: Option<Moon>,
    /// How much daylight, 0 to 1
    day: f32,
    seen: i64,
    minute: u8,
    korean: bool,
    chance: u32,
    /// Seconds until the next star falls, below 0: since it began
    next: f32,
    fall: (f32, f32, f32),
}
#[derive(Clone, Copy)]
struct Moon {
    x: f32,
    y: f32,
    /// Angle on the screen towards the sun, cosine of the angle sun, moon, eye: 1 is full
    turn: f32,
    phase: f32,
}
impl Night {
    /// Everything that does not change until the sky has turned a little
    fn reckon(&mut self, date: &ft_base::Date, korean: bool) {
        let v = View::new(date, if korean { Place::SEOUL } else { Place::SOMEWHERE });
        let sun = v.sun();
        // 18 degrees below the ground the sun gives no light any more
        self.day = ((v.high(sun) + 0.309) / 0.309).clamp(0.0, 1.0);
        let moon = v.moon();
        let facing = moon[0] * sun[0] + moon[1] * sun[1] + moon[2] * sun[2];
        self.moon = v.place(moon).filter(|_| v.high(moon) > -0.1).map(|(x, y)| {
            // a step from the moon towards the sun shows where its bright side is
            let near: sky::Vec3 = core::array::from_fn(|i| moon[i] + (sun[i] - moon[i]) * 0.02);
            let to = v.place(near).unwrap_or((x + 1.0, y));
            Moon { x, y, turn: libm::atan2f(to.1 - y, to.0 - x), phase: -facing }
        });
        // moon and dusk outshine the faint ones
        let bright = self.moon.map_or(0.0, |m| (m.phase + 1.0) * 0.45);
        let limit = 4.8 - self.day * 2.6 - bright;
        self.lights.clear();
        let mut add = |dir: sky::Vec3, mag: f32, kind: u8| {
            let high = v.high(dir);
            if high < 0.03 || mag > limit {
                return;
            }
            // the air near the ground dims them
            let mag = mag + 0.22 / (high + 0.03) - 0.2;
            if let Some((x, y)) = v.place(dir).filter(|p| p.0 > -12.0 && p.0 < 412.0 && p.1 > -8.0 && mag < limit + 0.4)
            {
                self.lights.push(Light { x, y, bright: 1.0 - (mag + 1.5) / 6.6, kind });
            }
        };
        for s in &STARS {
            add([s.0, s.1, s.2].map(|v| v as f32 / 32767.0), s.3 as f32 / 10.0 - 2.0, s.4);
        }
        for (i, kind) in [2, 1, 3, 2, 2].into_iter().enumerate() {
            let (dir, mag) = v.planet(i);
            add(dir, mag, kind);
        }
        self.band.clear();
        for i in 0..BAND {
            let l = i as f32 * (360.0 / BAND as f32);
            // it is a river, not a ribbon
            let (a, b, wide) = (sin_cos(l * 0.087).0, sin_cos(l * 0.21).0, 1.0 + 0.24 * sin_cos(l * 0.14).0);
            self.band.extend(BESIDE.map(|(beside, _)| {
                let dir = sky::galaxy(l, 2.6 * a + 1.8 * b + beside * wide);
                v.place(dir).filter(|_| v.high(dir) > -0.35)
            }));
        }
    }
}
/// The bright band: pieces round the sky, how bright each is, and degrees beside its middle with their share
const BAND: usize = 72;
const BESIDE: [(f32, f32); 7] =
    [(-15.0, 0.0), (-10.0, 0.2), (-4.5, 0.8), (0.5, 0.72), (6.0, 0.85), (11.0, 0.24), (16.0, 0.0)];
#[rustfmt::skip]
const SHINE: [u8; BAND / 2] = [
    99, 92, 80, 70, 66, 64, 68, 76, 72, 60, 52, 46, 42, 38, 34, 30, 26, 24, 24, 25, 28, 30, 32, 34, 38, 44, 52, 62, 74, 80, 78, 74, 78, 84, 90, 96,
];

impl Thing for Night {
    fn step(&mut self, m: &Moment, now: &Tick, _: &mut Intents) -> bool {
        // a star that falls is shown from its beginning, even when the console has overslept it
        let past = if self.next > 0.0 { now.past.min(self.next + 0.02) } else { m.dt };
        let korean = m.model.status().language == 1;
        let at = now.date.seconds() / PACE;
        let mut new = core::mem::replace(&mut self.minute, now.date.min) != now.date.min;
        if self.seen != at || self.korean != korean {
            if self.seen == 0 {
                self.chance = at as u32 | 1;
                self.next = 45.0;
            }
            (self.seen, self.korean) = (at, korean);
            self.reckon(&now.date, korean);
            new = true;
        }
        self.next -= past;
        if self.next < -FALL {
            // three to nine minutes, never two at once
            self.next = 180.0 + self.any(360.0);
            return true;
        }
        if self.next < 0.0 && self.next + past >= 0.0 {
            let left = self.any(1.0) < 0.5;
            let slope = 0.25 + self.any(0.6);
            self.fall = (
                60.0 + self.any(280.0),
                14.0 + self.any(60.0),
                if left { core::f32::consts::PI - slope } else { slope },
            );
        }
        new || self.moving()
    }
    fn moving(&self) -> bool {
        self.next < 0.0
    }
    fn rest(&self) -> u32 {
        (self.next.max(0.0) * 1000.0) as u32
    }
    fn draw(&mut self, p: &mut Pen) {
        let body = p.paint.body;
        let day = self.day;
        // the colour of the theme lies in the haze over the town
        let top = Rgba::hex(0x05070F).mix(Rgba::hex(0x1B2A52), day).mix(body, 0.03);
        let mid = Rgba::hex(0x0C1226).mix(Rgba::hex(0x40507E), day).mix(body, 0.06);
        let low = Rgba::hex(0x232A48).mix(Rgba::hex(0xB07C78), day).mix(body, 0.20 - 0.12 * day);
        p.l.shade(Rect::new(-8.0, 0.0, 416.0, 96.0), top, mid, FAR);
        p.l.shade(Rect::new(-8.0, 96.0, 416.0, 90.0), mid, low, FAR);
        self.milky(p);
        for s in &self.lights {
            star(p, s);
        }
        if let Some(m) = self.moon {
            moon(p, m, mid);
        }
        if self.next < 0.0 {
            self.falling(p);
        }
        let ridge = Rgba::hex(0x1A2140).mix(low, 0.42);
        p.l.sprite(&art::RIDGE, -8.0, ROOFS - 16.0, ridge, 6.0);
        let town = Rgba::hex(0x39436E).mix(low, 0.25).mix(Rgba::hex(0x5A6080), day * 0.4);
        p.l.sprite(&art::ROOFS, -8.0, ROOFS, town, 2.0);
        self.windows(p);
        sill(p);
    }
}
const FAR: f32 = 11.0;
const ROOFS: f32 = 141.0;
/// The window sill
const SILL: f32 = 214.0;
/// Blue, white, cream, orange
const TINTS: [Rgba; 4] = [Rgba::hex(0xBCD0FF), Rgba::hex(0xEAF0FF), Rgba::hex(0xFFEBCB), Rgba::hex(0xFFC796)];

fn star(p: &mut Pen, s: &Light) {
    let b = s.bright.clamp(0.0, 1.35);
    let (pic, a) = match b {
        b if b > 0.62 => (&art::DOT_BIG, 0.5 + b * 0.5),
        b if b > 0.36 => (&art::DOT, 0.35 + b * 0.95),
        _ => (&art::DOT_SMALL, 0.17 + b * 1.4),
    };
    // brighter ones within a class are larger as well, so there is no step from one to the next
    let size = pic.w as f32 * if b > 0.62 { 0.62 + (b - 0.62) * 0.75 } else { 1.0 };
    let r = Rect::new(s.x - size / 2.0, s.y - size / 2.0, size, size);
    p.l.stretch(pic, r, TINTS[s.kind as usize & 3].fade(a.min(1.0)), FAR);
}
/// The moon with its phase, ten times as large as it would be: on this screen it would be a dot. The dark side hides the stars.
fn moon(p: &mut Pen, m: Moon, sky: Rgba) {
    let s = &art::MOON;
    let half = s.w as f32 / 2.0;
    let light = Rgba::hex(0xF6F1E2);
    p.l.stretch(
        &art::SPOT,
        Rect::new(m.x - 58.0, m.y - 58.0, 116.0, 116.0),
        light.fade(0.05 + 0.07 * (m.phase + 1.0)),
        FAR,
    );
    p.l.sprite(s, m.x - half, m.y - half, sky.mix(light, 0.19), FAR);
    let (sin, cos) = sin_cos(m.turn);
    // u towards the sun, v across; the picture itself does not turn with it
    let at = |u: f32, v: f32| {
        let (x, y) = (u * cos - v * sin, u * sin + v * cos);
        ((m.x + x, m.y + y), (s.x as f32 + half + x, s.y as f32 + half + y))
    };
    const ROWS: usize = 12;
    let row = |i: usize| {
        // closer to each other at the horns
        let (v, limb) = sin_cos((i as f32 / ROWS as f32 - 0.5) * core::f32::consts::PI);
        let (v, limb) = (v * (half - 1.0), limb * (half - 1.0));
        let (edge, soft) = (-limb * m.phase, limb.min(0.9));
        // the horns end where they are thinner than a point
        let c = light.fade((limb - edge).min(1.0));
        ([at(edge - soft, v), at((edge + soft).min(limb), v), at(limb + soft, v)], [light.fade(0.0), c, c])
    };
    let mut a = row(0);
    for i in 1..=ROWS {
        let b = row(i);
        for k in 0..2 {
            let q = [a.0[k], a.0[k + 1], b.0[k], b.0[k + 1]];
            let c = [a.1[k], a.1[k + 1], b.1[k], b.1[k + 1]];
            p.l.quad(s.tex, Blend::Alpha, q.map(|q| q.0), q.map(|q| q.1), c, [FAR; 4]);
        }
        a = b;
    }
}
/// We look out of a window: on its sill stand the song and the hour
fn sill(p: &mut Pen) {
    let lamp = Lamp { x: 40.0, y: 262.0, reach: 210.0 };
    p.wash(&art::SILL, -8.0, SILL - 1.0, 1, [2.0, 0.0], p.paint.wood, lamp, Rect::default());
    let c = Rgba::hex(0xF0E4CC);
    let d = p.date;
    let clock = format!("{}:{:02}", d.hour, d.min);
    p.text(Font::Title, Rect::new(326.0, SILL + 5.0, 62.0, 18.0), Align::Right, c, &clock);
    p.written(|p, now, seen| {
        let song = if now.artist.is_empty() { now.title.into() } else { format!("{}  {}", now.title, now.artist) };
        p.text(Font::Body, Rect::new(12.0, SILL + 8.0, 300.0, 14.0), Align::Left, c.fade(0.86 * seen), &song);
    });
}
impl Night {
    fn any(&mut self, below: f32) -> f32 {
        let mut x = self.chance.max(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.chance = x;
        (x >> 8) as f32 / 16_777_216.0 * below
    }
    fn milky(&self, p: &mut Pen) {
        let strength = (1.0 - self.day) * self.moon.map_or(1.0, |m| 1.0 - 0.38 * (m.phase + 1.0));
        let c = |i: usize, k: usize| {
            // every second piece lies between two of the table
            let [a, b] = [i / 2, i.div_ceil(2)].map(|i| SHINE[i % SHINE.len()] as f32);
            Rgba::hex(0xAEB8E0).fade((a + b) / 200.0 * BESIDE[k].1 * 0.15 * strength)
        };
        for i in 0..BAND {
            for k in 0..BESIDE.len() - 1 {
                let at = |i: usize, k: usize| self.band.get(i % BAND * BESIDE.len() + k).copied().flatten();
                if let (Some(a), Some(b), Some(d), Some(e)) = (at(i, k), at(i, k + 1), at(i + 1, k), at(i + 1, k + 1)) {
                    let colours = [c(i, k), c(i, k + 1), c(i + 1, k), c(i + 1, k + 1)];
                    p.l.quad(Tex::NONE, Blend::Alpha, [a, b, d, e], [(0.0, 0.0); 4], colours, [FAR; 4]);
                }
            }
        }
    }
    fn falling(&self, p: &mut Pen) {
        let k = (-self.next / FALL).clamp(0.0, 1.0);
        let (x, y, a) = self.fall;
        let (sin, cos) = sin_cos(a);
        let way = 96.0 * k;
        let s = Sprite { ..art::STREAK };
        let shine = sin_cos(k * core::f32::consts::PI).0;
        p.l.turned(&s, x + cos * way, y + sin * way, a, 0.5 + 0.35 * k, Rgba::hex(0xF2F4FF).fade(shine * 0.9), FAR);
    }
    /// Windows with light: many in the evening, few after midnight, none by day. One stays lit while music plays.
    fn windows(&self, p: &mut Pen) {
        let hour = p.date.hour;
        let lit = [2, 1, 1, 0, 0, 1, 3, 2, 0, 0, 0, 0, 0, 0, 0, 0, 2, 6, 11, 13, 13, 11, 8, 4][hour as usize % 24];
        let ours = matches!(p.m.model.now().state, Playing::Yes | Playing::Loading);
        let warm = Rgba::hex(0xFFC670);
        let shown = WINDOWS.iter().skip(1).take(lit).copied().chain(ours.then_some(WINDOWS[0]));
        for (i, (x, y, w, h)) in shown.enumerate() {
            let (x, y) = (x as f32 - 8.0, y as f32 + ROOFS);
            let c = warm.mix(Rgba::hex(0xFFE9B8), (i % 3) as f32 * 0.35);
            let r = Rect::new(x, y, w as f32, h as f32);
            p.l.stretch(&art::PANE, r.inset(-4.0), warm.fade(0.34), 2.0);
            p.l.rect(r, c.fade(0.92), 2.0);
        }
    }
}
/// Panes in the picture ROOFS: ours first, then in the order in which people go home
#[rustfmt::skip]
const WINDOWS: [(u16, u16, u16, u16); 14] = [
    (228, 58, 3, 4), (321, 54, 3, 4), (59, 56, 3, 4), (358, 47, 3, 4), (127, 65, 3, 4), (18, 44, 3, 4), (269, 64, 3, 4), (399, 44, 3, 4),
    (92, 57, 3, 4), (365, 40, 3, 4), (145, 65, 3, 4), (10, 68, 4, 5), (287, 64, 3, 4), (365, 54, 3, 4),
];
