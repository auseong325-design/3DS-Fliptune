// SPDX-License-Identifier: MIT
//! A clock with falling leaves, as they stood beside beds in the seventies. Each leaf carries two figures; at the full minute
//! the upper half falls over its axle and shows its back.
use super::{paint::*, sound, Thing, Tick};
use crate::{
    art::{savers as art, savers_snd as snd},
    model::{Intents, Now, Playing},
    scene::Moment,
};
use ft_draw::{mat::sin_cos, Align, Blend, Font, Rect, Rgba, Sprite};

/// Where the shell lies, and the leaves on it
const X: f32 = 45.0;
const Y: f32 = 28.0;
const LEAVES: [f32; 2] = [X + 28.0, X + 158.0];
const TOP: f32 = Y + 22.0;
const H: f32 = 52.0;
/// Seconds a leaf needs to fall, and to come to rest
const FALL: f32 = 0.26;
const REST: f32 = 0.40;
/// The leaf of the hour is let go so much later than that of the minute: two at once are one loud noise
const LATER: f32 = 0.11;

/// One drum of leaves
#[derive(Clone, Copy, Default)]
struct Drum {
    shows: Option<u8>,
    before: u8,
    /// Seconds since the leaf was let go, below 0: it still stands, `REST` and more: it lies
    t: f32,
}
#[derive(Default)]
pub struct Flip {
    drums: [Drum; 2],
}
impl Thing for Flip {
    fn step(&mut self, m: &Moment, now: &Tick, out: &mut Intents) -> bool {
        let mut new = false;
        let both = self.drums[1].shows != Some(now.date.min);
        for (i, (d, v)) in self.drums.iter_mut().zip([now.date.hour, now.date.min]).enumerate() {
            if d.shows != Some(v) {
                *d = Drum {
                    shows: Some(v),
                    before: d.shows.unwrap_or(v),
                    t: match i {
                        _ if d.shows.is_none() => REST,
                        0 if both => -LATER,
                        _ => 0.0,
                    },
                };
                new = true;
            } else if d.t < REST {
                let down = d.t < FALL;
                d.t += m.dt;
                new = true;
                if down && d.t >= FALL {
                    // nothing of its own accord into the music, and no two after each other are the same
                    let k = (v as u32 * 5 % 7) as f32 / 7.0;
                    let quiet = now.quiet || m.model.now().state == Playing::Yes;
                    sound(out, snd::FLAP, 0.44 + 0.12 * k, [0.93, 1.03 - 0.06 * k][i], quiet);
                }
            }
        }
        new
    }
    fn moving(&self) -> bool {
        self.drums.iter().any(|d| d.t < REST)
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 168.0, y: 84.0, reach: 215.0 };
        p.room(lamp, Rect::new(X + 8.0, Y + 8.0, 294.0, 140.0));
        p.table(lamp);
        p.shadow(Rect::new(X - 26.0, Y + 146.0, 372.0, 54.0), 0.62, 1.0);
        let body = p.paint.body;
        let away = body.mix(Rgba::hex(0x1C1830), 0.30);
        p.blend(&art::FLIP_LEFT, X, Y, [body, body.mix(away, 0.7), body.mix(away, 0.4), away], 0.0);
        p.blend(&art::FLIP_RIGHT, X + art::FLIP_LEFT.w as f32, Y, [body.mix(away, 0.7), away, away, away], 0.0);
        // a leaf on its way comes near the eye, but not through the window
        p.l.clip(Some(Rect::new(X + 22.0, Y + 17.0, 264.0, 114.0)));
        for (d, x) in self.drums.iter().zip(LEAVES) {
            d.draw(p, x);
        }
        p.l.clip(None);
        // the rim of the window lies between lamp and leaves
        for x in [22.0, 149.0, 153.0, 280.0] {
            p.l.sprite(&art::BEARING, X + x, TOP + H - 8.0, Rgba::hex(0xD8D2C4), 0.0);
        }
        p.l.shade(Rect::new(X + 22.0, Y + 17.0, 264.0, 13.0), Rgba::BLACK.fade(0.55), Rgba::BLACK.fade(0.0), 0.0);
        p.l.sprite(&art::FLIP_LIGHT, X, Y, Rgba::hex(0xFFF2DC), 0.0);
        label(p);
    }
}
/// The date in its small window and the song on a strip of a label maker
fn label(p: &mut Pen) {
    let (x, y) = (X + 212.0, Y + 136.0);
    p.l.sprite(&art::DAY, x, y, NIGHT, 0.0);
    let date = alloc::format!("{}.{}", p.date.month, p.date.day);
    let cream = Rgba::hex(0xE9E0CB);
    p.text(Font::Body, Rect::new(x + 3.0, y + 4.0, 42.0, 14.0), Align::Middle, cream, &date);
    let day = p.date.weekday() as usize;
    let c = if day as u8 == p.words.tongue.rest()[0] { Rgba::hex(0xF08A72) } else { cream };
    // the leaf is narrow: where a name has no room on it, all have their letter there
    let fit = p.words.days.iter().all(|d| p.t.width(Font::Small, d) <= 24);
    let days = if fit { &p.words.days } else { &p.words.days_letter };
    let large = days.iter().all(|d| p.t.width(Font::Body, d) <= 16);
    let (font, down) = if large { (Font::Body, 4.0) } else { (Font::Small, 5.0) };
    p.text(font, Rect::new(x + 47.0, y + down, 24.0, 14.0), Align::Middle, c, days[day]);
    strip(p, (X + 24.0, Y + 137.0), 178.0, Rgba::hex(0xF6F2E8), |n| n.title);
}
/// A name on a strip of a label maker, as long as the name is and at most `most`
pub fn strip(p: &mut Pen, (x, y): (f32, f32), most: f32, c: Rgba, name: for<'n> fn(&Now<'n>) -> &'n str) {
    let w = p.between(|p, n| match name(n) {
        "" => 0.0,
        s => (p.t.width(Font::Body, s) as f32 + 20.0).min(most),
    });
    // one that comes from nothing or goes begins at this length
    let there = (w / 24.0).min(1.0);
    if there > 0.0 {
        let r = Rect::new(x, y, libm::roundf(w).max(24.0), 18.0);
        p.l.nine(&art::TAPE, r, p.paint.ink.mix(Rgba::BLACK, 0.45).fade(there), 0.0);
    }
    p.written(|p, n, seen| {
        let s = name(n);
        let wide = (p.t.width(Font::Body, s) as f32).min(most - 20.0);
        p.text(Font::Body, Rect::new(x + 10.0, y + 3.0, wide, 14.0), Align::Left, c.fade(seen), s);
    });
}

/// How a piece of a leaf is seen: distance from the axle upwards, how light, how far in front
#[derive(Clone, Copy)]
struct Seen {
    turn: (f32, f32),
    shade: f32,
}
/// The eye is so many points away, and here on the screen
const EYE: (f32, f32, f32) = (640.0, 200.0, TOP + H - 6.0);
impl Seen {
    fn place(&self, x: f32, r: f32) -> ((f32, f32), f32) {
        let front = r * self.turn.0;
        let k = EYE.0 / (EYE.0 - front);
        let y = TOP + H - r * self.turn.1;
        ((EYE.1 + (x - EYE.1) * k, EYE.2 + (y - EYE.2) * k), -front * 0.03)
    }
}
/// Bands that a leaning leaf is cut into, because the picture chip draws flat triangles without perspective
const BANDS: usize = 4;

impl Drum {
    fn draw(&self, p: &mut Pen, x: f32) {
        let new = self.shows.unwrap_or(0);
        if self.t >= REST {
            half(p, x, new, false, 0.94);
            half(p, x, new, true, 0.94);
            return;
        }
        let a = self.angle();
        let turn = sin_cos(a);
        half(p, x, new, false, 0.94);
        // the falling leaf takes the light away from the one below
        half(p, x, self.before, true, 0.94 - 0.40 * (a / core::f32::consts::PI));
        let (upper, shade) = (turn.1 > 0.0, if turn.1 > 0.0 { 0.94 - 0.5 * turn.0 } else { 0.94 + 0.06 * turn.0 });
        let seen = Seen { turn, shade };
        let value = if upper { self.before } else { new };
        let leaf = if upper { &art::LEAF_UP } else { &art::LEAF_DOWN };
        lean(p, leaf, x, !upper, (H, 0.0), LEAF, seen);
        for (s, at) in figures(value) {
            let s = cut(s, !upper);
            lean(p, &s, x + at, !upper, (s.h as f32, 0.0), CREAM, seen);
        }
    }
    /// 0: upright, half a turn: it lies. Falls faster and faster, jumps up a little once.
    fn angle(&self) -> f32 {
        use core::f32::consts::PI;
        if self.t < FALL {
            let k = (self.t / FALL).max(0.0);
            PI * k * k * (0.35 + 0.65 * k)
        } else {
            PI - 0.20 * sin_cos((self.t - FALL) / (REST - FALL) * PI).0
        }
    }
}
const BIG: [&Sprite; 10] = {
    use art::*;
    [&BIG_0, &BIG_1, &BIG_2, &BIG_3, &BIG_4, &BIG_5, &BIG_6, &BIG_7, &BIG_8, &BIG_9]
};
/// Black in the light of a lamp
const LEAF: Rgba = Rgba::hex(0xFFF6EE);
const NIGHT: Rgba = Rgba::hex(0xF0ECE4);
const CREAM: Rgba = Rgba::hex(0xF3EAD4);
/// The two figures of a number and where they stand on the leaf
fn figures(v: u8) -> [(&'static Sprite, f32); 2] {
    let (a, b) = ((v / 10 % 10) as usize, (v % 10) as usize);
    // Centre the narrower flag of 1 within the pair. All four halves use the same bearings.
    [(BIG[a], if a == 1 { 8.0 } else { 7.0 }), (BIG[b], if b == 1 { 61.0 } else { 65.0 })]
}
/// The upper or the lower half of a figure
fn cut(s: &Sprite, lower: bool) -> Sprite {
    Sprite { y: s.y + if lower { s.h / 2 } else { 0 }, h: s.h / 2, ..*s }
}
fn dim(c: Rgba, k: f32) -> Rgba {
    Rgba([(c.0[0] as f32 * k) as u8, (c.0[1] as f32 * k) as u8, (c.0[2] as f32 * k) as u8, c.0[3]])
}
/// Half a number that lies still
fn half(p: &mut Pen, x: f32, v: u8, lower: bool, shade: f32) {
    let y = TOP + if lower { H } else { 0.0 };
    p.l.sprite(if lower { &art::LEAF_DOWN } else { &art::LEAF_UP }, x, y, dim(LEAF, shade), 0.0);
    for (s, at) in figures(v) {
        let s = cut(s, lower);
        p.l.sprite(&s, x + at, if lower { y } else { y + H - s.h as f32 }, dim(CREAM, shade), 0.0);
    }
}
/// A picture on a leaf that leans. Its first row lies `ends.0` from the axle (or `ends.1` on the lower side).
fn lean(p: &mut Pen, s: &Sprite, x: f32, lower: bool, ends: (f32, f32), c: Rgba, seen: Seen) {
    let (from, to) = if lower { (ends.1, ends.0) } else { ends };
    let c = [dim(c, seen.shade); 4];
    let (u0, u1) = (s.x as f32, (s.x + s.w) as f32);
    let row = |i: usize| {
        let k = i as f32 / BANDS as f32;
        let r = from + (to - from) * k;
        (seen.place(x, r), seen.place(x + s.w as f32, r), s.y as f32 + s.h as f32 * k)
    };
    for i in 0..BANDS {
        let ((a, za), (b, _), v0) = row(i);
        let ((d, zd), (e, _), v1) = row(i + 1);
        p.l.quad(s.tex, Blend::Alpha, [a, b, d, e], [(u0, v0), (u1, v0), (u0, v1), (u1, v1)], c, [za, za, zd, zd]);
    }
}
