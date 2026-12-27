// SPDX-License-Identifier: GPL-3.0-only
//! The kitchen timer: seen from above below, where the hand turns it, and from in front above, where it is read.
use super::{calendar::DAYS, round_in, Cx, Shared, Thing, Turn, Wheels};
use crate::{
    art::{top as pic, top_snd as snd},
    kit::{self, Choice, Did, Keys, Pen, Press, Sheet, Sound},
    page,
};
use alloc::{format, vec};
use core::f32::consts::PI;
use ft_draw::{Rect, Rgba, Sprite};
use ft_view::{
    model::{Clock, Wake},
    Intent,
};

const MINUTE: u32 = 60_000;
/// 99:59
const MOST: u32 = 100 * MINUTE - 1000;
const MIDDLE: (f32, f32) = (160.0, 102.0);
const QUICK: [(u32, Rect); 4] = [
    (3, Rect::new(18.0, 6.0, 64.0, 28.0)),
    (5, Rect::new(238.0, 6.0, 64.0, 28.0)),
    (10, Rect::new(18.0, 170.0, 64.0, 28.0)),
    (25, Rect::new(238.0, 170.0, 64.0, 28.0)),
];
const GRIPS: [&Sprite; 12] = [
    &pic::GRIP0,
    &pic::GRIP1,
    &pic::GRIP2,
    &pic::GRIP3,
    &pic::GRIP4,
    &pic::GRIP5,
    &pic::GRIP6,
    &pic::GRIP7,
    &pic::GRIP8,
    &pic::GRIP9,
    &pic::GRIP10,
    &pic::GRIP11,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Quick(usize),
    Grip,
}
pub struct Timer {
    /// Milliseconds that are left when it stands, and what it was set to last
    left: u32,
    set: u32,
    song: bool,
    runs: bool,
    /// The order to start or to stop is on its way to the player: so many milliseconds it may take.
    asked: u32,
    press: Press<On>,
    turn: Turn,
    /// What the hand has turned so far, before it falls into whole minutes, and whether it has come to another one
    turned: f32,
    clicked: bool,
    /// How far the dial is turned, in minutes; it follows
    dial: f32,
    wheels: Wheels,
    rings: bool,
    shakes: f32,
    began: bool,
}
impl Default for Timer {
    fn default() -> Timer {
        Timer {
            left: 0,
            set: 5 * MINUTE,
            song: false,
            runs: false,
            asked: 0,
            press: Press::default(),
            turn: Turn::default(),
            turned: 0.0,
            clicked: false,
            dial: 0.0,
            wheels: Wheels::default(),
            rings: false,
            shakes: 0.0,
            began: false,
        }
    }
}
impl Timer {
    fn keep(&self, c: &mut Cx) {
        let mut w = vec![1, self.song as u8];
        w.extend_from_slice(&self.set.to_le_bytes());
        w.extend_from_slice(&if self.runs { 0 } else { self.left }.to_le_bytes());
        c.out.push(Intent::Keep(page::TIMER, w));
    }
    fn start(&mut self, c: &mut Cx) {
        if self.left == 0 {
            self.left = self.set;
        }
        (self.runs, self.asked) = (true, 1000);
        c.out.push(Intent::Wake(Clock::Timer, Some(Wake { at: self.left, song: self.song, days: 0 })));
        self.keep(c);
    }
    fn stop(&mut self, c: &mut Cx) {
        if core::mem::take(&mut self.runs) {
            self.asked = 1000;
            c.out.push(Intent::Wake(Clock::Timer, None));
        }
        self.keep(c);
    }
    /// Puts it to a time; it goes on when it was going.
    fn put(&mut self, c: &mut Cx, ms: u32) {
        self.left = ms.min(MOST);
        if self.left > 0 {
            self.set = self.left;
        }
        if self.left == 0 {
            self.stop(c);
        } else if self.runs {
            self.start(c);
        } else {
            self.keep(c);
        }
    }
    fn go(&mut self, c: &mut Cx) {
        c.sound(&snd::PUSH, 160.0, 0.8);
        if self.runs {
            self.stop(c);
        } else {
            self.start(c);
        }
    }
    /// What it shows: full seconds, the one that has begun counts
    fn seconds(&self) -> u32 {
        self.left.div_ceil(1000)
    }
}
impl Thing for Timer {
    fn step(&mut self, c: &mut Cx) -> bool {
        let mut draw = self.idle(c);
        let f = c.hand.finger;
        let was = self.turn.turns;
        let by = self.turn.step(&f, MIDDLE, (0.0, 98.0));
        if self.turn.turns {
            if !was {
                (self.turned, self.clicked) = (self.left as f32 / MINUTE as f32, false);
            }
            let before = libm::roundf(self.turned) as u32;
            self.turned = (self.turned + by / (2.0 * PI) * 60.0).clamp(0.0, 99.0);
            let now = libm::roundf(self.turned) as u32;
            if before != now {
                // until here it could have been a press, and one that runs goes on until the hand lets go
                self.press.forget();
                self.clicked = true;
                c.sound(&snd::CLICK, f.at.0, 0.7);
            }
            if self.clicked {
                self.left = now * MINUTE;
            }
            draw = true;
        } else if was && core::mem::take(&mut self.clicked) {
            // let go: it runs
            if self.left > 0 {
                self.set = self.left;
                self.start(c);
            } else {
                self.stop(c);
            }
            draw = true;
        }
        let did = self.press.step(&f, |(x, y)| {
            let q = QUICK.iter().position(|q| q.1.has(x, y)).map(On::Quick);
            q.or((libm::hypotf(x - MIDDLE.0, y - MIDDLE.1) < 48.0).then_some(On::Grip))
        });
        draw |= did != Did::Nothing;
        match did {
            Did::Down(On::Quick(_)) => c.noise(Sound::Rubber),
            Did::Tap(On::Quick(i)) => {
                (self.left, self.set) = (QUICK[i].0 * MINUTE, QUICK[i].0 * MINUTE);
                self.start(c);
            }
            Did::Tap(On::Grip) => self.go(c),
            _ => {}
        }
        let (k, a) = (c.hand.keys.down, c.hand.keys.again);
        let by = (a.has(Keys::UP) as i32 - a.has(Keys::DOWN) as i32) * 60 + a.has(Keys::RIGHT) as i32
            - a.has(Keys::LEFT) as i32;
        if by != 0 {
            let now = self.seconds() as i32;
            // whole minutes, whatever it stood at; one second at a press, and steps of five while the cross is held
            let step = if by.abs() > 1 { 60 } else { 5 - 4 * (k.has(Keys::RIGHT) || k.has(Keys::LEFT)) as i32 };
            let to = if by > 0 { (now / step + 1) * step } else { (now + step - 1) / step * step - step };
            self.put(c, to.max(0) as u32 * 1000);
            c.sound(&snd::CLICK, 160.0, 0.7);
            draw = true;
        }
        if k.has(Keys::A) {
            self.press.push(On::Grip);
            self.go(c);
            draw = true;
        }
        if k.has(Keys::X) {
            // back to what it was set to, and from there to nothing
            let to = if !self.runs && self.left == self.set { 0 } else { self.set };
            self.stop(c);
            self.left = to;
            self.keep(c);
            c.sound(&snd::CLICK, 160.0, 0.9);
            draw = true;
        }
        if k.has(Keys::Y) {
            let last = format!("{}:{:02}", self.set / MINUTE, self.set / 1000 % 60);
            let choices = vec![
                // tr: when the time is over
                Choice::new(c.tr("종으로 알림", "Ring the bell")).on(!self.song),
                // tr: when the time is over
                Choice::new(c.tr("음악으로 알림", "Play music")).on(self.song),
                // tr: the same time again
                Choice::new(c.tr("한 번 더", "Once more")).value(&last),
                Choice::new(c.tr("0으로", "Reset")).off(self.left == 0),
            ];
            c.desk.sheet = Some(Sheet::new(Rect::new(140.0, 60.0, 40.0, 60.0), choices));
            c.noise(Sound::Clip);
            draw = true;
        }
        draw | self.press.moves(c.m.dt)
    }
    fn picked(&mut self, c: &mut Cx, choice: usize) {
        match choice {
            0 | 1 => {
                self.song = choice == 1;
                if self.runs {
                    self.start(c);
                } else {
                    self.keep(c);
                }
            }
            2 => {
                self.left = self.set;
                self.start(c);
            }
            _ => {
                self.stop(c);
                self.left = 0;
                self.keep(c);
            }
        }
    }
    fn rest(&self) -> u32 {
        match (self.asked, self.runs) {
            (1.., _) => 50,
            (_, true) => (self.left.saturating_sub(1) % 1000 + 1).min(200),
            _ => u32::MAX,
        }
    }
    fn idle(&mut self, c: &mut Cx) -> bool {
        if !core::mem::replace(&mut self.began, true) {
            if let &[1, song, a, b, d, e, f, g, h, i] = c.m.model.kept(page::TIMER) {
                self.song = song == 1;
                self.set = u32::from_le_bytes([a, b, d, e]).clamp(1000, MOST);
                self.left = u32::from_le_bytes([f, g, h, i]).min(MOST);
            }
        }
        let seconds = self.seconds();
        self.asked = self.asked.saturating_sub(c.i.dt);
        match c.m.model.wake(Clock::Timer) {
            // the hand has it
            _ if self.clicked => {}
            Some(w) if self.runs || self.asked == 0 => {
                (self.runs, self.left) = (true, w.at.min(MOST));
                self.asked = 0;
            }
            None if self.runs && self.asked == 0 => (self.runs, self.left) = (false, 0),
            _ => {}
        }
        self.rings = c.m.model.ringing() == Some(Clock::Timer);
        let mut draw = seconds != self.seconds();
        if self.rings {
            self.shakes += c.m.dt;
            draw = true;
        } else if self.shakes > 0.0 {
            self.shakes = 0.0;
            draw = true;
        }
        let to = self.left as f32 / MINUTE as f32;
        let far = (to - self.dial).abs();
        let was = self.dial;
        if self.turn.turns {
            self.dial = self.turned;
        } else {
            // it springs into its place, and creeps back while it runs
            self.dial += (to - self.dial) * (1.0 - libm::expf(-16.0 * c.m.dt));
            if far < 0.02 {
                self.dial = to;
            }
        }
        // less than a third of a point at the rim is not seen
        draw |= far > 0.03 && self.dial != was;
        let s = self.seconds();
        let d = |n: u32| (n % 10) as u8;
        draw | self.wheels.step([d(s / 600), d(s / 60), d(s % 60 / 10), d(s)], c.m.dt, self.turn.turns)
    }
    fn top(&mut self, p: &mut Pen, _: &Shared) {
        let shake = if self.rings { libm::roundf(libm::sinf(self.shakes * 75.0) * 1.4) } else { 0.0 };
        let (x, y) = (200.0 + shake, 122.0);
        p.l.sprite(&pic::FRONT, x - 163.0, y - 105.0, Rgba::WHITE, 0.0);
        // the dial round its skirt
        for v in (0..60).step_by(5) {
            let mut a = round_in(v as f32 - self.dial, 60.0);
            if a > 30.0 {
                a -= 60.0;
            }
            let a = a * PI / 30.0;
            let c = libm::cosf(a);
            if c < 0.16 {
                continue;
            }
            let at = x + 146.0 * libm::sinf(a);
            let ink = kit::INK.fade((c * 1.6).min(1.0));
            let above = y - 83.0 + (1.0 - c) * 4.0;
            let two = v >= 10;
            for (n, dx) in [(v / 10, -13.0), (v % 10, if two { -1.0 } else { -7.0 })].into_iter().skip(!two as usize) {
                p.l.stretch(DAYS[n], Rect::new(at + dx * c, above, 14.0 * c, 22.0), ink, 0.0);
            }
            p.l.rect(Rect::new(at - c, y - 46.0 - (1.0 - c) * 3.0, 2.0 * c, 9.0), ink, 0.0);
        }
        for v in 0..60 {
            if v % 5 != 0 {
                let a = round_in(v as f32 - self.dial, 60.0) * PI / 30.0;
                let c = libm::cosf(a);
                if c > 0.12 {
                    let at = x + 146.0 * libm::sinf(a);
                    p.l.rect(Rect::new(at - c / 2.0, y - 42.0 - (1.0 - c) * 3.0, c, 5.0), kit::INK.fade(c * 0.8), 0.0);
                }
            }
        }
        self.wheels.draw(p, x - 52.0, y + 17.0);
    }
    fn bottom(&mut self, p: &mut Pen, _: &Shared) {
        for (i, (n, at)) in QUICK.iter().enumerate() {
            let name = p.words.trf("{0}분", "{0}:00", &[n]); // tr: a key that sets the timer to {0} minutes
            kit::button(p, *at, &name, self.press.feel(On::Quick(i)));
        }
        self.edge(p);
        let turn = self.dial * 6.0 * PI / 180.0;
        let (x, y) = MIDDLE;
        p.l.turned(&pic::SCALE, x, y, turn, 1.0, kit::INK, 0.0);
        // the light stays where it is: the grip has a picture for every few degrees, and turns only what is missing
        let step = PI / GRIPS.len() as f32;
        let n = libm::roundf(turn / step);
        let s = GRIPS[(n as i32).rem_euclid(GRIPS.len() as i32) as usize];
        let down = self.press.feel(On::Grip).down as u8 as f32;
        // its middle: the picture has more room for the shadow at the right and below
        let on = [(-54.0, -54.0), (54.0 + 18.0, -54.0), (-54.0, 54.0 + 20.0), (72.0, 74.0)];
        let (sin, cos) = ft_draw::mat::sin_cos(turn - n * step);
        let at = on.map(|(a, b)| (x + a * cos - b * sin, y + down + a * sin + b * cos));
        p.l.card(s.tex, at, ft_draw::list::texels(s), Rgba::WHITE, [0.0; 4]);
    }
    fn edge(&self, p: &mut Pen) {
        p.l.sprite(&pic::TIMER, MIDDLE.0 - 101.0, MIDDLE.1 - 101.0, Rgba::WHITE, 0.0);
    }
}
