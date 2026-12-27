// SPDX-License-Identifier: GPL-3.0-only
//! The alarm clock: its face above, its back with the two winders, the switch and the seven pins of the week below.
use super::{cut, hand, Cx, Shared, Thing, Turn, Wheels};
use crate::{
    art::{top as pic, top_snd as snd},
    kit::{self, Choice, Chosen, Did, Keys, Pen, Press, Ruling, Sheet, Sound, Stock},
    page,
};
use alloc::{string::String, vec, vec::Vec};
use core::f32::consts::PI;
use ft_base::Date;
use ft_draw::{Font, Rect, Rgba, Sprite};
use ft_view::{
    model::{Clock, Wake},
    words::Words,
    Intent,
};

const DAY: i32 = 24 * 60;
/// The middle of the dial
const FACE: (f32, f32) = (122.0, 138.0);
/// The middle of the back, and of what is on it
const BACK: (f32, f32) = (160.0, 104.0);
const WINDERS: [(f32, f32); 2] = [(82.0, 108.0), (238.0, 108.0)];
const SWITCH: (f32, f32) = (160.0, 111.0);
const PEGS: (f32, f32, f32) = (79.0, 170.0, 27.0);
const WORKDAYS: u8 = 0b011_1110;
const WEEKEND: u8 = 0b100_0001;
const WINGS: [&Sprite; 12] = [
    &pic::WING0,
    &pic::WING1,
    &pic::WING2,
    &pic::WING3,
    &pic::WING4,
    &pic::WING5,
    &pic::WING6,
    &pic::WING7,
    &pic::WING8,
    &pic::WING9,
    &pic::WING10,
    &pic::WING11,
];

/// What the cross goes round: hours, minutes, the seven days
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Winder(usize),
    Peg(u8),
    Switch,
}
pub struct Alarm {
    /// Minutes since midnight
    at: i32,
    days: u8,
    song: bool,
    on: bool,
    /// Somebody sleeps a little longer: then it rings at this minute, whatever it is set to.
    nap: Option<i32>,
    /// The order is on its way to the player: so many milliseconds it may take.
    asked: u32,
    press: Press<On>,
    part: Chosen<On>,
    turn: [Turn; 2],
    /// How far the winders are turned, what of a turn has not yet become a step, and whether there was one
    wound: [f32; 2],
    rest: f32,
    clicked: bool,
    knob: f32,
    wheels: Wheels,
    now: Date,
    rings: bool,
    shakes: f32,
    began: bool,
}
impl Default for Alarm {
    fn default() -> Alarm {
        Alarm {
            at: 7 * 60,
            days: 0,
            song: false,
            on: false,
            nap: None,
            asked: 0,
            press: Press::default(),
            part: Chosen::new(None),
            turn: Default::default(),
            wound: [0.05, 0.4],
            rest: 0.0,
            clicked: false,
            knob: 0.0,
            wheels: Wheels::default(),
            now: Date::default(),
            rings: false,
            shakes: 0.0,
            began: false,
        }
    }
}
/// Minutes from `now` to the next time it rings
fn wait(now: &Date, at: i32, days: u8) -> i32 {
    let today = now.weekday() as i32;
    let gone = now.hour as i32 * 60 + now.min as i32;
    (0..=7)
        .find(|d| (days == 0 || days & 1 << ((today + d) % 7) != 0) && (*d > 0 || at > gone))
        .map_or(DAY, |d| d * DAY + at - gone)
}
impl Alarm {
    fn send(&mut self, c: &mut Cx) {
        let wake = Wake { at: self.at as u32, song: self.song, days: self.days };
        c.out.push(Intent::Wake(Clock::Alarm, self.on.then_some(wake)));
        let at = self.at as u16;
        c.out.push(Intent::Keep(page::CLOCK, vec![1, at as u8, (at >> 8) as u8, self.days, self.song as u8]));
        (self.asked, self.nap) = (1000, None);
    }
    /// The hours and the minutes go round each for itself.
    fn wind(&mut self, which: usize, by: i32) {
        let (h, m) = (self.at / 60, self.at % 60);
        self.at = if which == 0 { (h + by).rem_euclid(24) * 60 + m } else { h * 60 + (m + by).rem_euclid(60) };
    }
    fn flip(&mut self, c: &mut Cx) {
        self.on = !self.on;
        c.sound(&snd::CLICK, SWITCH.0, 1.0);
        self.send(c);
    }
    fn peg(&mut self, c: &mut Cx, d: u8) {
        self.days ^= 1 << d;
        let column = c.m.model.words().tongue.place(d);
        c.sound(&snd::CLICK, PEGS.0 + column as f32 * PEGS.2, 0.8);
        self.send(c);
    }
    fn when(&self, w: &Words) -> String {
        match self.days {
            // tr: the alarm rings on one day only
            0 => w.tr("한 번", "Once").into(),
            0x7F => w.tr("날마다", "Every day").into(),
            WORKDAYS => w.tr("월-금", "Mon-Fri").into(),
            WEEKEND => w.tr("토, 일", "Sat, Sun").into(),
            days => {
                let week = (0..7).map(|i| (i + w.tongue.first_day() as usize) % 7);
                let on: Vec<&str> = week.filter(|d| days & 1 << d != 0).map(|d| w.days[d]).collect();
                on.join(" ")
            }
        }
    }
    fn slip(&self, p: &mut Pen) {
        let angle = 0.03;
        let on = kit::askew(p, (310.0, 122.0), (128.0, 150.0), angle, Stock::Cream, Ruling::Lines(24.0), 38.0);
        let d = &self.now;
        let today = p.words.day_of_week(d);
        let mut lines = vec![today];
        if self.on {
            // the time stands on the counter below
            lines.push(match self.nap {
                // tr: the alarm rings again after some minutes
                Some(_) => p.tr("다시 알림", "Snooze").into(),
                None => self.when(p.words),
            });
            let left = self.nap.map_or_else(|| wait(d, self.at, self.days), |at| wait(d, at, 0));
            let (n, h, m) = (left / DAY, left % DAY / 60, left % 60);
            // the alarm rings after this time
            lines.push(match (n, h) {
                (0, 0) => p.words.trf("{0}분 뒤", "in {0} min", &[&m]), // tr: the alarm rings in {0} minutes
                // tr: the alarm rings in {0} hours and {1} minutes; short
                (0, _) => p.words.trf("{0}시간 {1}분 뒤", "in {0} h {1} min", &[&h, &m]),
                // tr: the alarm rings in {0} days and {1} hours; short
                _ => p.words.trf("{0}일 {1}시간 뒤", "in {0} d {1} h", &[&n, &h]),
            });
            // tr(*): the alarm wakes with music or with a bell
            lines.push(if self.song { p.tr("음악으로", "with music") } else { p.tr("종으로", "with the bell") }.into());
        }
        for (i, s) in lines.iter().enumerate() {
            p.hand(on.at(-54.0, -58.0 + i as f32 * 24.0), angle, 110.0, if i == 1 { kit::BLUE } else { kit::INK }, s);
        }
    }
}
impl Thing for Alarm {
    fn step(&mut self, c: &mut Cx) -> bool {
        let mut draw = self.idle(c);
        let f = c.hand.finger;
        for (i, &at) in WINDERS.iter().enumerate() {
            let was = self.turn[i].turns;
            let by = self.turn[i].step(&f, at, (0.0, 34.0));
            if self.turn[i].turns {
                if !was {
                    self.press.forget();
                    (self.rest, self.clicked) = (0.0, false);
                }
                self.wound[i] += by;
                // twelve hours or sixty minutes in one turn
                let step = if i == 0 { PI / 6.0 } else { PI / 30.0 };
                self.rest += by / step;
                let n = libm::truncf(self.rest);
                if n != 0.0 {
                    self.rest -= n;
                    self.clicked = true;
                    self.wind(i, n as i32);
                    c.sound(&snd::CLICK, at.0, 0.5);
                }
                draw = true;
            } else if was && core::mem::take(&mut self.clicked) {
                // who sets an alarm wants to be woken
                self.on = true;
                self.send(c);
            }
        }
        let tongue = c.m.model.words().tongue;
        let did = self.press.step(&f, |(x, y)| {
            if (x - SWITCH.0).abs() < 20.0 && (y - SWITCH.1).abs() < 34.0 {
                return Some(On::Switch);
            }
            let i = libm::roundf((x - PEGS.0) / PEGS.2);
            ((0.0..7.0).contains(&i) && (y - PEGS.1).abs() < 20.0).then(|| On::Peg(tongue.day_at(i as u8)))
        });
        draw |= did != Did::Nothing;
        match did {
            Did::Tap(On::Switch) => self.flip(c),
            Did::Tap(On::Peg(d)) => self.peg(c, d),
            _ => {}
        }
        let (k, a) = (c.hand.keys.down, c.hand.keys.again);
        let across = a.has(Keys::RIGHT) as i32 - a.has(Keys::LEFT) as i32;
        let up = a.has(Keys::UP) as i32 - a.has(Keys::DOWN) as i32;
        if across != 0 {
            let place = |on| match on {
                On::Winder(i) => i as i32 * 8,
                On::Switch => 0,
                On::Peg(d) => tongue.place(d) as i32 + 1,
            };
            let to = self.part.one.map_or(0, |o| (place(o) + across).rem_euclid(9));
            self.part.set(Some(match to {
                0 => On::Winder(0),
                8 => On::Winder(1),
                d => On::Peg(tongue.day_at(d as u8 - 1)),
            }));
            c.noise(Sound::Pencil);
            draw = true;
        }
        if up != 0 {
            match self.part.one {
                Some(On::Peg(d)) => {
                    if (self.days & 1 << d != 0) != (up > 0) {
                        self.peg(c, d);
                    }
                }
                part => {
                    let i = if part == Some(On::Winder(0)) { 0 } else { 1 };
                    self.part.set(Some(On::Winder(i)));
                    self.wind(i, up);
                    self.wound[i] += up as f32 * if i == 0 { PI / 6.0 } else { PI / 30.0 };
                    self.on = true;
                    c.sound(&snd::CLICK, WINDERS[i].0, 0.5);
                    self.send(c);
                }
            }
            draw = true;
        }
        if k.has(Keys::A) {
            match self.part.one {
                Some(On::Peg(d)) => self.peg(c, d),
                _ => self.flip(c),
            }
            draw = true;
        }
        if k.has(Keys::X) {
            self.flip(c);
            draw = true;
        }
        if k.has(Keys::Y) {
            let days = |d: u8| self.days == d;
            let choices = vec![
                Choice::new(c.tr("종으로 깨우기", "Wake with the bell")).on(!self.song),
                Choice::new(c.tr("음악으로 깨우기", "Wake with music")).on(self.song),
                Choice::new(c.tr("한 번", "Once")).on(days(0)),
                Choice::new(c.tr("날마다", "Every day")).on(days(0x7F)),
                Choice::new(c.tr("월-금", "Mon-Fri")).on(days(WORKDAYS)),
                Choice::new(c.tr("토, 일", "Sat, Sun")).on(days(WEEKEND)),
            ];
            c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 40.0, 40.0, 40.0), choices));
            c.noise(Sound::Clip);
            draw = true;
        }
        draw | self.press.moves(c.m.dt) | self.part.moves(c.m.dt)
    }
    fn picked(&mut self, c: &mut Cx, choice: usize) {
        match choice {
            0 | 1 => self.song = choice == 1,
            n => self.days = [0, 0x7F, WORKDAYS, WEEKEND][(n - 2).min(3)],
        }
        self.send(c);
    }
    fn rest(&self) -> u32 {
        // the second hand
        100
    }
    fn back(&mut self, _: &mut Cx) -> bool {
        self.part.set(None)
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        if !core::mem::replace(&mut self.began, true) {
            if let &[1, a, b, days, song] = c.m.model.kept(page::CLOCK) {
                self.at = (a as i32 | (b as i32) << 8).min(DAY - 1);
                (self.days, self.song) = (days & 0x7F, song == 1);
            }
            self.knob = c.m.model.wake(Clock::Alarm).is_some() as u8 as f32;
        }
        self.asked = self.asked.saturating_sub(c.i.dt);
        let wake = c.m.model.wake(Clock::Alarm);
        if self.asked == 0 {
            // a nap has another time than the alarm: it does not change what is set here
            self.on = wake.is_some();
            self.nap = wake.map(|w| w.at as i32).filter(|&at| at != self.at);
        }
        let ringing = c.m.model.ringing() == Some(Clock::Alarm);
        let mut draw = core::mem::replace(&mut self.rings, ringing) != ringing || ringing;
        self.shakes = if ringing { self.shakes + c.m.dt } else { 0.0 };
        let now = c.m.model.status().date;
        draw |= core::mem::replace(&mut self.now, now) != now;
        draw |= kit::toward(&mut self.knob, self.on as u8 as f32, c.m.dt, 0.09);
        let (h, m) = (self.at as u32 / 60, self.at as u32 % 60);
        let d = |n: u32| (n % 10) as u8;
        let turns = self.turn.iter().any(|t| t.turns);
        draw | self.wheels.step([d(h / 10), d(h), d(m / 10), d(m)], c.m.dt, turns)
    }
    fn top(&mut self, p: &mut Pen, _: &Shared) {
        self.slip(p);
        let shake = if self.rings { libm::roundf(libm::sinf(self.shakes * 80.0) * 1.5) } else { 0.0 };
        let (x, y) = (FACE.0 + shake, FACE.1);
        // it stands behind the case
        let swing = if self.rings { libm::sinf(self.shakes * 80.0) * 0.05 } else { 0.0 };
        hand(p, &pic::HAMMER, (x, y - 84.0), swing, 0.0);
        p.l.sprite(&pic::CLOCK, x - 102.0, y - 130.0, Rgba::WHITE, 0.0);
        let d = &self.now;
        let (h, m, s) = (d.hour as f32, d.min as f32, d.sec as f32);
        hand(p, &pic::ALARM, (x, y), self.at as f32 / 720.0, 1.0);
        hand(p, &pic::HOUR, (x, y), (h * 60.0 + m) / 720.0, 1.5);
        hand(p, &pic::MINUTE, (x, y), (m * 60.0 + s) / 3600.0, 2.0);
        hand(p, &pic::SECOND, (x, y), s / 60.0, 2.5);
    }
    fn bottom(&mut self, p: &mut Pen, _: &Shared) {
        self.edge(p);
        self.wheels.draw(p, BACK.0 - 52.0, BACK.1 - 58.0 - 17.0);
        let ink = Rgba::hex(0x2F2A22);
        for (i, &(x, y)) in WINDERS.iter().enumerate() {
            let step = PI / 12.0;
            let n = libm::roundf(self.wound[i] / step);
            let s = WINGS[(n as i32).rem_euclid(12) as usize];
            let left = self.wound[i] - n * step;
            let (sin, cos) = ft_draw::mat::sin_cos(left);
            let on = [(-30.0, -30.0), (40.0, -30.0), (-30.0, 42.0), (40.0, 42.0)];
            let at = on.map(|(a, b)| (x + a * cos - b * sin, y + a * sin + b * cos));
            p.l.card(s.tex, at, ft_draw::list::texels(s), Rgba::WHITE, [0.0; 4]);
        }
        let (x, y) = SWITCH;
        p.l.sprite(&pic::KNOB, x - 11.0, y - 14.0 + 15.0 - 30.0 * kit::ease(self.knob), Rgba::WHITE, 0.0);
        let tongue = p.words.tongue;
        let peg = |d: u8| PEGS.0 + tongue.place(d) as f32 * PEGS.2;
        for d in 0..7u8 {
            let inside = (self.days & 1 << d == 0) || self.press.feel(On::Peg(d)).down;
            let s = if inside { &pic::PEG_IN } else { &pic::PEG };
            p.l.sprite(s, peg(d) - 10.0, PEGS.1 - 10.0, Rgba::WHITE, 0.0);
        }
        // and then all that is printed: the fewer changes, the sooner it is drawn
        // tr(*): hours and minutes, under two knobs, in small capital letters
        for (at, name) in WINDERS.iter().zip([p.tr("시", "HOUR"), p.tr("분", "MIN")]) {
            cut(p, Font::Small, (at.0, at.1 + 31.0), name, ink, 0.35);
        }
        // tr(*): printed beside a switch, in small capital letters
        let (on, off) = (p.tr("켬", "ON"), p.tr("끔", "OFF"));
        cut(p, Font::Small, (x + 22.0, y - 22.0), on, ink, 0.35);
        cut(p, Font::Small, (x + 22.0, y + 10.0), off, ink, 0.35);
        // where the names would touch each other, their letters stand there
        let touch = p.from_right() && p.words.days.iter().any(|s| p.t.width(Font::Small, s) as f32 > PEGS.2 - 3.0);
        let names = if touch { p.words.days_letter } else { p.words.days };
        for d in 0..7u8 {
            cut(p, Font::Small, (peg(d), PEGS.1 + 11.0), names[d as usize], ink, 0.35);
        }
        // tr: printed on the back of the clock, in small capital letters: only while the player runs
        let only = p.tr("앱이 켜져 있을 때만 울림", "RINGS ONLY WHILE THIS IS OPEN");
        cut(p, Font::Small, (x, BACK.1 - 38.0), only, ink, 0.35);
        if let Some(on) = self.part.one {
            let around = match on {
                On::Winder(i) => Rect::new(WINDERS[i].0 - 36.0, WINDERS[i].1 - 34.0, 72.0, 68.0),
                On::Switch => Rect::new(x - 16.0, y - 34.0, 32.0, 68.0),
                On::Peg(d) => Rect::new(peg(d) - 12.0, PEGS.1 - 11.0, 24.0, 22.0),
            };
            kit::circle_with(p, around, 3, self.part.round(on), Rgba::hex(0xF6F1E4));
        }
    }
    fn edge(&self, p: &mut Pen) {
        p.l.sprite(&pic::BACK, BACK.0 - 140.0, BACK.1 - 100.0, Rgba::WHITE, 0.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_long_it_still_takes() {
        // a Saturday
        let now = Date { year: 2026, month: 12, day: 26, hour: 22, min: 30, ..Date::default() };
        assert_eq!(wait(&now, 23 * 60, 0), 30);
        assert_eq!(wait(&now, 7 * 60, 0), 8 * 60 + 30);
        assert_eq!(wait(&now, 7 * 60, WORKDAYS), DAY + 8 * 60 + 30);
        assert_eq!(wait(&now, 22 * 60, WEEKEND), DAY - 30);
        assert_eq!(wait(&now, 22 * 60, 0b100_0000), 7 * DAY - 30);
    }
}
