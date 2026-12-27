// SPDX-License-Identifier: MIT
//! A clock on the wall. Its second hand steps, as the cheap good ones do. Beside it a calendar whose days are torn off, and a
//! memo with the song.
use super::{paint::*, Thing, Tick};
use crate::{art::savers as art, model::Intents, scene::Moment};
use alloc::format;
use ft_base::Date;
use ft_draw::{Align, Blend, Font, Rect, Rgba, Sprite};

/// The axle
const AT: (f32, f32) = (124.0, 120.0);
const PAD: (f32, f32) = (254.0, 40.0);

#[derive(Default)]
pub struct Wall {
    seen: Date,
}
impl Thing for Wall {
    fn step(&mut self, _: &Moment, now: &Tick, _: &mut Intents) -> bool {
        core::mem::replace(&mut self.seen, now.date) != now.date
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 96.0, y: 70.0, reach: 260.0 };
        papered(p, lamp);
        p.shadow(Rect::new(AT.0 - 112.0, AT.1 - 104.0, 256.0, 258.0), 0.62, NEAR - 1.0);
        let light = Rgba::hex(0xFFF1DA);
        let dusk = Rgba::hex(0xB9A9B4);
        p.blend(&art::FACE, AT.0 - 86.0, AT.1 - 86.0, [light, light.mix(dusk, 0.5), light.mix(dusk, 0.5), dusk], 2.0);
        let d = p.date;
        let turn = |of: f32| of * core::f32::consts::TAU;
        let min = d.min as f32 / 60.0;
        let red = p.paint.body.mix(Rgba::hex(0xD03020), 0.75);
        let hands: [(&Sprite, f32, Rgba, f32); 3] = [
            (&art::HOUR, turn((d.hour % 12) as f32 / 12.0 + min / 12.0), Rgba::hex(0x1E1C1E), 2.0),
            (&art::MINUTE, turn(min + d.sec as f32 / 3600.0), Rgba::hex(0x1E1C1E), 3.0),
            (&art::SECOND, turn(d.sec as f32 / 60.0), red, 4.0),
        ];
        for (s, a, _, high) in hands {
            p.l.turned(s, AT.0 + high * 0.7, AT.1 + high, a, 1.0, Rgba([24, 14, 20, 64]), 2.0);
        }
        for (s, a, c, _) in hands {
            p.l.turned(s, AT.0, AT.1, a, 1.0, c, 1.0);
        }
        p.l.sprite(&art::CAP, AT.0 - 7.0, AT.1 - 7.0, Rgba::hex(0x5A5450), 1.0);
        let body = p.paint.body;
        let away = body.mix(Rgba::hex(0x1C1830), 0.36);
        p.blend(&art::RIM, AT.0 - 100.0, AT.1 - 100.0, [body, body.mix(away, 0.6), body.mix(away, 0.5), away], 0.0);
        calendar(p, lamp);
        memo(p, lamp);
    }
}
/// How far the wall lies behind what hangs on it
const NEAR: f32 = 4.0;

/// Wallpaper in the colour of the theme. Its rooms are no good here: many of them show a table or the ground, and nothing hangs
/// on those. The pattern is as wide and as high as two of the pieces that the lamp lights.
fn papered(p: &mut Pen, lamp: Lamp) {
    const W: f32 = 26.0 * 2.0;
    const H: f32 = 48.0;
    // points that the picture goes on beyond the pattern
    const OVER: f32 = 2.0;
    let colour = p.paint.body.mix(p.paint.paper, 0.58);
    let s = &art::WALL;
    let hidden = Rect::new(AT.0 - 70.0, AT.1 - 60.0, 140.0, 120.0);
    for i in 0..8 * 5 {
        let (n, m) = ((i % 8) as f32, (i / 8) as f32);
        let (x, y) = (n * W - 8.0, m * H);
        if hidden.has(x - NEAR, y) && hidden.has(x + W + NEAR, y + H) {
            continue;
        }
        let (u, v) = (s.x as f32 + OVER + W * (n % 2.0), s.y as f32 + OVER + H * (m % 2.0));
        let at = [(x, y), (x + W, y), (x, y + H), (x + W, y + H)];
        let uv = [(u, v), (u + W, v), (u, v + H), (u + W, v + H)];
        p.l.quad(s.tex, Blend::Solid, at, uv, at.map(|q| lamp.at(q.0, q.1, colour)), [NEAR; 4]);
    }
}

fn calendar(p: &mut Pen, lamp: Lamp) {
    let (x, y) = PAD;
    p.shadow(Rect::new(x - 8.0, y - 8.0, 126.0, 134.0), 0.5, NEAR - 1.0);
    let white = Rgba::hex(0xFFF8EA);
    p.lit(&art::PAD, x + 2.0, y + 14.0, white, lamp);
    p.lit(&art::BOARD, x, y - 6.0, p.paint.body, lamp);
    let d = p.date;
    let day = d.weekday();
    let [red, blue] = p.words.tongue.rest();
    let c = match day {
        d if d == red => Rgba::hex(0xB23A2C),
        d if d == blue => Rgba::hex(0x2F5C94),
        _ => p.paint.ink,
    };
    let month = p.words.months_short[(d.month as usize).wrapping_sub(1) % 12];
    p.text(Font::Body, Rect::new(x + 10.0, y + 23.0, 40.0, 14.0), Align::Left, c, month);
    p.text(Font::Body, Rect::new(x + 54.0, y + 23.0, 40.0, 14.0), Align::Right, c, &format!("{}", d.year));
    let (a, b) = (d.day / 10 % 10, d.day % 10);
    if a > 0 {
        p.l.sprite(SMALL[a as usize], x + 14.0, y + 42.0, c, 0.0);
        p.l.sprite(SMALL[b as usize], x + 56.0, y + 42.0, c, 0.0);
    } else {
        p.l.sprite(SMALL[b as usize], x + 35.0, y + 42.0, c, 0.0);
    }
    let name = p.words.days_long[day as usize];
    p.text(Font::Body, Rect::new(x + 4.0, y + 99.0, 96.0, 14.0), Align::Middle, c, name);
}
/// The song, written on a slip of paper that hangs on a piece of tape
fn memo(p: &mut Pen, lamp: Lamp) {
    // without a song there is none
    let there = p.between(|_, n| !n.title.is_empty() as u8 as f32);
    if there == 0.0 {
        return;
    }
    let high = p.between(|_, n| if n.artist.is_empty() { 32.0 } else { 52.0 });
    let w = p.between(|p, n| {
        (p.t.width(Font::Pen, n.title).max(p.t.width(Font::Pen, n.artist)) as f32 + 22.0).clamp(84.0, 150.0)
    });
    let w = libm::roundf(w);
    let r = Rect::new(libm::roundf((306.0 - w / 2.0).min(392.0 - w)), 174.0, w, libm::roundf(high));
    p.shadow(Rect::new(r.x - 5.0, r.y - 3.0, r.w + 16.0, r.h + 14.0), 0.42 * there, NEAR - 1.0);
    let light = lamp.at(r.x, r.y, Rgba::WHITE);
    p.l.nine(&art::CARD, r, p.paint.paper.mix(light, 0.34).fade(there), 0.0);
    let ink = p.paint.ink.mix(Rgba::hex(0x1D3A78), 0.55);
    p.written(|p, now, seen| {
        for (i, s) in [now.title, now.artist].into_iter().enumerate() {
            let y = r.y + 7.0 + 19.0 * i as f32;
            p.text(Font::Pen, Rect::new(r.x + 10.0, y, w - 20.0, 22.0), Align::Left, ink.fade(seen), s);
        }
    });
    p.l.sprite(
        &art::MASK,
        libm::roundf(r.x + w / 2.0) - 22.0,
        r.y - 8.0,
        p.paint.body.mix(Rgba::hex(0xE8DCC0), 0.62).fade(there),
        0.0,
    );
}
pub const SMALL: [&Sprite; 10] = {
    use art::*;
    [&DAY_0, &DAY_1, &DAY_2, &DAY_3, &DAY_4, &DAY_5, &DAY_6, &DAY_7, &DAY_8, &DAY_9]
};
