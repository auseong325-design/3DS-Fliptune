// SPDX-License-Identifier: MIT
//! A drop each second. The upper glass counts from 60 to 1 every minute. During a sleep timer it
//! holds minutes instead, using the full ninety marks. Levels depend on the RTC or timer, never
//! on frames drawn. The wider lower glass collects the balance.
use super::{paint::*, sound, wall::SMALL, Thing, Tick};
use crate::{
    art::{savers as art, savers_snd as snd},
    build::short,
    model::{Intents, Model, Playing},
    scene::Moment,
    words,
};
use ft_draw::{list::texels, Align, Blend, Font, Rect, Rgba, Sprite};

/// Minutes that fit in
pub const FULL: f32 = 90.0;
/// The axis of the stand, the middle of the floors of the glasses, points of the screen for a minute: the lower glass is twice as
/// wide in area
const X: f32 = 132.0;
const FLOOR: [f32; 2] = [112.0, 202.0];
const POINT: [f32; 2] = [1.0, 0.5];
/// Where a drop lets go, and how fast it gets faster: points for a second and a second
const TIP: f32 = 143.0;
const FALL: f32 = 1500.0;
/// Seconds: the ring on the water; the next drop begins to grow, hangs there
const RING: f32 = 0.40;
const GROWS: (f32, f32) = (0.28, 0.66);
const FRAME: f32 = 1.0 / 30.0;

/// What the timer says
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Left {
    #[default]
    /// Only while the timer is being edited.
    Off,
    /// Seconds into the current minute, from the RTC.
    Clock(u8),
    Minutes(u16),
    /// Milliseconds until the end of the song
    Song(u32),
}
impl Left {
    fn of(m: &dyn Model, sec: u8) -> Left {
        let s = m.status();
        match s.sleep {
            Some(min) => Left::Minutes(min),
            None if s.after_song => {
                let n = m.now();
                Left::Song(n.len_ms.saturating_sub(n.ms) / 1000 * 1000)
            }
            None => Left::Clock(sec.min(59)),
        }
    }
    fn minutes(self) -> f32 {
        match self {
            Left::Off => 0.0,
            Left::Clock(sec) => 60.0 - sec as f32,
            Left::Minutes(m) => (m as f32).min(FULL),
            Left::Song(ms) => (ms as f32 / 60_000.0).min(FULL),
        }
    }
}

#[derive(Default)]
pub struct Water {
    left: Left,
    /// Set by the hand that still holds it
    held: Option<u16>,
    /// Minutes as the upper glass shows them: it follows quickly, but does not jump
    level: f32,
    begun: bool,
    /// Seconds since the last drop let go
    drop: f32,
    drips: bool,
    /// The next drop is heard: the first one after the time was set
    heard: bool,
    sec: u8,
    minute: u8,
    /// Something has changed since the last picture, and how long ago that was
    new: bool,
    due: f32,
}
impl Water {
    /// The surface in one of the glasses
    fn top(&self, glass: usize) -> f32 {
        let minutes = if glass == 0 { self.level } else { FULL - self.level };
        FLOOR[glass] - libm::roundf(minutes * POINT[glass])
    }
    /// Seconds a drop needs down to the water
    fn way(&self) -> f32 {
        libm::sqrtf(2.0 * (self.top(1) - TIP).max(1.0) / FALL)
    }
}
impl Thing for Water {
    fn step(&mut self, m: &Moment, now: &Tick, out: &mut Intents) -> bool {
        let real = Left::of(m.model, now.date.sec);
        let left = self.held.map_or(real, |h| if h == 0 { Left::Off } else { Left::Minutes(h) });
        let was = core::mem::replace(&mut self.left, left);
        let first = !core::mem::replace(&mut self.begun, true);
        let ended = matches!(was, Left::Minutes(0 | 1) | Left::Song(0..=1500)) && matches!(left, Left::Clock(_));
        if !first && ended && self.held.is_none() {
            sound(out, snd::LAST, 0.6, 1.0, now.quiet);
        }
        let grown = |a: Left, b: Left| matches!(b, Left::Minutes(_)) && b.minutes() != a.minutes() - 1.0 && a != b;
        if !first && grown(was, left) {
            self.heard = true;
        } else if matches!(left, Left::Clock(_) | Left::Off) {
            // The ordinary clock and the end of a timer cannot queue a setting sound.
            self.heard = false;
        }
        self.new |= was != left;
        self.new |= core::mem::replace(&mut self.minute, now.date.min) != now.date.min;

        // the water
        let to = left.minutes();
        let before = (self.top(0), self.top(1));
        let by = m.dt * ((to - self.level).abs() * 9.0).max(6.0);
        self.level = if first || (now.past > 1.5 && matches!(left, Left::Clock(_))) {
            to
        } else {
            self.level + (to - self.level).clamp(-by, by)
        };
        self.new |= before != (self.top(0), self.top(1));

        // the drop: one with every second of the clock
        self.drips = left != Left::Off && !(matches!(left, Left::Song(_)) && m.model.now().state != Playing::Yes);
        let second = core::mem::replace(&mut self.sec, now.date.sec) != now.date.sec;
        let old = self.drop;
        self.drop += m.dt;
        if second && self.drips && !first {
            self.drop = 0.0;
        } else if old < self.way() && self.drop >= self.way() && core::mem::take(&mut self.heard) {
            sound(out, snd::DROP, 0.5, 1.0, now.quiet);
        }
        self.new |= self.drips && old < (self.way() + RING).max(GROWS.1);
        self.due += m.dt;
        if self.new && self.due >= FRAME - 0.004 || first {
            (self.new, self.due) = (false, 0.0);
            return true;
        }
        false
    }
    fn moving(&self) -> bool {
        let drops = self.drips && self.drop < (self.way() + RING).max(GROWS.1);
        self.new || drops || self.level != self.left.minutes()
    }
    fn pour(&mut self, minutes: Option<u16>) {
        self.held = minutes;
    }
    fn draw(&mut self, p: &mut Pen) {
        let lamp = Lamp { x: 60.0, y: 70.0, reach: 250.0 };
        p.room(lamp, Rect::default());
        p.table(lamp);
        self.stand(p, lamp);
        // water in glass takes a little of the colour of the room, but the yellow lamp must not turn it grey
        let water = Rgba::hex(0x6CC8EA).mix(p.paint.body, 0.05);
        let glass = Rgba::hex(0xF2F6FF);
        for (k, [back, body, top, front]) in GLASSES.into_iter().enumerate().rev() {
            if k == 0 {
                self.tap(p, lamp, water);
            }
            let (x, foot) = (X - front.w as f32 / 2.0, FLOOR[k]);
            // the picture of the glass ends so far below the floor
            let y = foot + UNDER[k] - front.h as f32;
            p.l.sprite(back, x, y, glass, 0.0);
            let level = self.top(k);
            if level < foot {
                let whole = foot + UNDER[k] - body.h as f32;
                let cut = ((level - whole).max(0.0) as u16).min(body.h - 1);
                let part = Sprite { y: body.y + cut, h: body.h - cut, ..*body };
                p.clear(&part, x, whole + cut as f32, water, lamp, CLEAR);
                let (w, h) = top.size();
                p.clear(top, X - w / 2.0, level - h / 2.0, water.mix(Rgba::WHITE, 0.3), lamp, CLEAR);
            }
            if k == 1 {
                self.ring(p, level.min(foot));
            }
            p.l.sprite(front, x, y, glass, 0.0);
        }
        card(p, self.left, lamp);
    }
}
/// Back wall, water, its surface, front wall
const GLASSES: [[&Sprite; 4]; 2] = [
    [&art::UPPER_BACK, &art::UPPER_WATER, &art::UPPER_TOP, &art::UPPER_FRONT],
    [&art::LOWER_BACK, &art::LOWER_WATER, &art::LOWER_TOP, &art::LOWER_FRONT],
];
/// Points from the middle of the floor to the lower edge of the pictures, as in art/savers/water.py
const UNDER: [f32; 2] = [12.0, 14.0];
/// Of the colour of the water, what no lamp takes from it
const CLEAR: f32 = 0.78;
/// The boards of the stand
const SHELF: f32 = 108.0;
const FOOT: f32 = 194.0;

impl Water {
    fn stand(&self, p: &mut Pen, lamp: Lamp) {
        p.shadow(Rect::new(X - 104.0, FOOT + 6.0, 232.0, 34.0), 0.75, 0.0);
        // the lamp shines through the water onto the table
        let s = &art::THROUGH;
        let much = ((FULL - self.level) / FULL).clamp(0.0, 1.0);
        let c = Rgba::hex(0xFFD9A0).mix(Rgba::BLACK, 1.0 - 0.34 * (0.25 + 0.75 * much));
        let (x, y, w, h) = (X + 62.0, FOOT + 2.0, 150.0, 40.0);
        p.l.quad(s.tex, Blend::Add, [(x, y), (x + w, y), (x, y + h), (x + w, y + h)], texels(s), [c; 4], [0.0; 4]);

        let wood = p.paint.wood.mix(Rgba::hex(0x5A3A26), 0.25);
        let brass = Rgba::hex(0xE8C382);
        p.lit(&art::FOOT, X - 88.0, FOOT - 1.0, wood, lamp);
        for x in [X - 70.0, X + 70.0] {
            let (top, foot) = (SHELF + 4.0, FOOT + 8.0);
            p.shadow(Rect::new(x - 7.0, foot - 4.0, 20.0, 8.0), 0.5, 0.0);
            p.l.stretch(
                &art::ROD,
                Rect::new(x - 4.0, top, 8.0, foot - top),
                lamp.at(x, 160.0, brass).mix(brass, 0.45),
                0.0,
            );
        }
    }
    /// Spout with its lever, the drop, and the board that covers the upper end of both
    fn tap(&self, p: &mut Pen, lamp: Lamp, water: Rgba) {
        let brass = Rgba::hex(0xF0CC8C);
        if self.drips {
            let (y, size) = match self.drop {
                t if t < self.way() => (TIP + FALL * t * t / 2.0, 1.0),
                t => (TIP, ((t - GROWS.0) / (GROWS.1 - GROWS.0)).clamp(0.0, 1.0)),
            };
            let s = &art::WATERDROP;
            if size > 0.0 {
                let (w, h) = (s.w as f32 * size, s.h as f32 * size);
                p.l.stretch(s, Rect::new(X - w / 2.0, y - 2.0, w, h), water.mix(Rgba::WHITE, 0.35), 0.0);
            }
        }
        p.lit(&art::SPOUT, X - 14.0, TIP - 22.0, brass, lamp);
        // along the pipe it is open, across it is shut
        let turn = if self.left == Left::Off { 0.0 } else { core::f32::consts::FRAC_PI_2 };
        let s = &art::LEVER;
        let (sin, cos) = ft_draw::mat::sin_cos(turn);
        let (far, y) = (s.w as f32 / 2.0 - 4.5, TIP - 11.0);
        p.l.turned(s, X + far * cos, y + far * sin, turn, 1.0, lamp.at(X, y, brass).mix(brass, 0.55), 0.0);
        let wood = p.paint.wood.mix(Rgba::hex(0x5A3A26), 0.25);
        p.lit(&art::SHELF, X - 80.0, SHELF - 1.0, wood, lamp);
        for x in [X - 70.0, X + 70.0] {
            p.lit(&art::NUT, x - 8.0, SHELF - 5.0, brass, lamp);
        }
        p.shadow(Rect::new(X - 46.0, SHELF, 96.0, 12.0), 0.45, 0.0);
    }
    /// One ring for one drop
    fn ring(&self, p: &mut Pen, level: f32) {
        let k = (self.drop - self.way()) / RING;
        if self.drips && k > 0.0 && k < 1.0 {
            let s = &art::RIPPLE;
            let size = 0.12 + 1.35 * k * (1.6 - 0.6 * k);
            let (w, h) = (s.w as f32 * size, s.h as f32 * size);
            let r = Rect::new(X - w / 2.0, level - h / 2.0, w, h);
            p.l.stretch(s, r, Rgba::WHITE.fade(0.85 * (1.0 - k)), 0.0);
        }
    }
}
/// A folded card beside it: how long still, the hour, the song
fn card(p: &mut Pen, left: Left, lamp: Lamp) {
    let w = p.words;
    let r = Rect::new(240.0, 100.0, 146.0, 110.0);
    // Long translations need their own line. Keep the height stable as the hour changes.
    let wide = r.w - 24.0;
    let stacked = !matches!(left, Left::Clock(_)) && p.t.width(Font::Body, w.sleep) as f32 > wide - 44.0;
    let paper = if stacked { Rect { y: r.y - 16.0, h: r.h + 16.0, ..r } } else { r };
    // away from the lamp, and close and dark where it stands on the table
    p.shadow(Rect::new(r.x - 2.0, r.y + r.h - 13.0, r.w + 40.0, 27.0), 0.6, 0.0);
    p.shadow(Rect::new(r.x - 8.0, r.y + r.h - 6.0, r.w + 16.0, 11.0), 0.95, 0.0);
    let stock = p.paint.paper.mix(lamp.at(r.x, r.y + 20.0, Rgba::WHITE), 0.34);
    p.l.nine(&art::CARD, paper, stock, 0.0);
    let (ink, note) = (p.paint.ink, p.paint.note);
    let x = r.x + 12.0;
    let head = Rect::new(x, r.y + 7.0, wide, 14.0);
    let d = p.date;
    if !matches!(left, Left::Clock(_)) {
        let time = words::clock(&d);
        let caption = Rect { y: paper.y + 7.0, ..head };
        p.text(Font::Body, caption, Align::Left, note, w.sleep);
        p.text(Font::Body, head, if stacked { Align::Left } else { Align::Right }, ink, &time);
    }
    let big = Rect::new(x, r.y + 44.0, wide, 18.0);
    match left {
        Left::Clock(sec) => {
            let date = short(format_args!("{:04}.{:02}.{:02}", d.year, d.month, d.day));
            let day = w.days[d.weekday() as usize % 7];
            p.text(Font::Body, head, Align::Left, note, &date);
            let gap = p.t.width(Font::Body, &date) as f32 + 4.0;
            p.text(Font::Body, Rect { x: x + gap, w: (wide - gap).max(1.0), ..head }, Align::Right, ink, day);
            // Use exactly the same numerals as the wall clock's calendar.
            let digits = [d.hour / 10, d.hour % 10, d.min / 10, d.min % 10];
            for (n, offset) in digits.into_iter().zip([0.0, 28.0, 68.0, 96.0]) {
                let dest = Rect::new(x + offset, r.y + 27.0, 26.0, 38.0);
                p.l.stretch(SMALL[n.min(9) as usize], dest, ink, 0.0);
            }
            for y in [37.0, 51.0] {
                p.l.rect(Rect::new(x + 59.0, r.y + y, 4.0, 4.0), ink, 0.0);
            }
            let line = Rect::new(x, r.y + 73.0, 120.0, 2.0);
            p.l.rect(line, p.paint.paper.mix(note, 0.28), 0.0);
            if sec > 0 {
                p.l.rect(Rect { w: sec as f32 * 2.0, ..line }, note, 0.0);
            }
            p.l.rect(Rect::new(x + sec as f32 * 2.0, r.y + 71.0, 2.0, 6.0), ink, 0.0);
        }
        Left::Off => p.text(Font::Title, big, Align::Left, ink, w.off),
        Left::Minutes(min) => {
            let min = min.min(999);
            let mut at = x - 2.0;
            for d in [min / 100, min / 10 % 10, min % 10].into_iter().skip((min < 10) as usize + (min < 100) as usize) {
                p.l.sprite(SMALL[d as usize], at, r.y + 28.0, ink, 0.0);
                at += SMALL[0].w as f32 + 2.0;
            }
            p.text(Font::Title, Rect::new(at + 4.0, r.y + 54.0, 60.0, 18.0), Align::Left, ink, w.minute);
        }
        Left::Song(ms) => {
            p.text(Font::Body, Rect { y: r.y + 34.0, h: 14.0, ..big }, Align::Left, ink, w.after_song);
            p.text(Font::Title, Rect { y: r.y + 54.0, ..big }, Align::Left, ink, &words::time(ms));
        }
    }
    p.l.rect(Rect::new(x, r.y + 83.0, wide, 1.0), p.paint.paper.mix(note, 0.5), 0.0);
    p.written(|p, now, seen| {
        p.text(Font::Body, Rect::new(x, r.y + 89.0, wide, 14.0), Align::Left, note.fade(seen), now.title);
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    use ft_base::Date;

    #[test]
    fn a_real_minute_gives_sixty_drops_and_no_timer_sounds() {
        let mut demo = Demo::new();
        demo.status.sleep = None;
        demo.status.after_song = false;
        let mut w = Water::default();
        let mut out = alloc::vec![];
        let m = Moment { model: &demo, dt: 0.1, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
        for sec in (0..60).chain([0, 1, 44, 59, 0]) {
            let now = Tick { date: Date { sec, ..demo.status.date }, past: 0.1, quiet: false };
            for _ in 0..10 {
                w.step(&m, &now, &mut out);
            }
            assert_eq!(w.level, 60.0 - sec as f32);
            assert!(w.drips && !w.moving());
            assert!(out.is_empty());
        }
        // Re-enter after a long sleep, independent of how many animation frames were missed.
        let later = Tick { date: Date { sec: 37, ..demo.status.date }, past: 157.0, quiet: false };
        w.step(&m, &later, &mut out);
        assert_eq!(w.level, 23.0);
        assert!(out.is_empty());
    }

    #[test]
    fn the_water_is_right_to_the_minute() {
        let mut demo = Demo::new();
        let mut w = Water::default();
        let mut out = alloc::vec![];
        // the console sleeps between two minutes
        let mut step = |w: &mut Water, demo: &Demo, times: u32| {
            let now = Tick { date: Date { min: 1, ..demo.status.date }, past: 60.0, quiet: false };
            let m = Moment { model: demo, dt: 0.1, time: 0.0, tilt: (0.0, 0.0), depth: 1.0 };
            (0..times).for_each(|_| {
                w.step(&m, &now, &mut out);
            });
            core::mem::take(&mut out).len()
        };
        demo.status.sleep = Some(90);
        step(&mut w, &demo, 1);
        for min in (0..=90).rev() {
            demo.status.sleep = Some(min);
            assert_eq!(step(&mut w, &demo, 2), 0);
            // a point for a minute above; below half a point
            assert_eq!((w.top(0), w.level), (FLOOR[0] - min as f32, min as f32));
            assert_eq!(w.top(1), FLOOR[1] - libm::roundf((90 - min) as f32 / 2.0));
        }
        // the last drops are heard, once
        demo.status.sleep = None;
        assert_eq!(step(&mut w, &demo, 5), 1);
        assert!(matches!(w.left, Left::Clock(_)) && w.drips);
        assert_eq!(step(&mut w, &demo, 10), 0);
        // the hand
        w.pour(Some(45));
        step(&mut w, &demo, 40);
        assert_eq!((w.level, w.left), (45.0, Left::Minutes(45)));
        w.pour(None);
        step(&mut w, &demo, 60);
        assert_eq!(w.level, 60.0 - demo.status.date.sec as f32);
        w.pour(Some(0));
        assert_eq!(step(&mut w, &demo, 60), 0);
        assert_eq!((w.left, w.level, w.drips), (Left::Off, 0.0, false));
        w.pour(None);
        // more than fits in
        demo.status.sleep = Some(240);
        step(&mut w, &demo, 60);
        assert_eq!(w.level, FULL);
    }
}
