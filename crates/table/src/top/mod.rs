// SPDX-License-Identifier: GPL-3.0-only
//! What stands on the long desk side by side: calculator, clock, calendar, things to do, timer, stopwatch. Below is what the hand
//! reaches, above the whole thing. The circle pad goes along the desk, and so does a touch of the neighbour at the edge; the cross
//! belongs to the thing in the middle.
use crate::{
    art,
    kit::{self, Hand, Keys, Noise, Pen, Sheet, Side, Sound},
    page,
    spread::Roll,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::PI;
use ft_base::Date;
use ft_draw::{
    list::{Blend, Cmd},
    Font, List, Rect, Rgba, Sprite, Type,
};
use ft_drawer::days::Item;
use ft_view::{
    input::{Finger, Phase},
    model::Setting,
    scene::Moment,
    toy::{voices::Voices, Given, Toy, Want},
    Input, Intent,
};

mod calculator;
mod calendar;
mod clock;
mod date;
mod lists;
mod number;
mod slips;
#[cfg(test)]
mod tests;
mod timer;
mod watch;

use lists::Lists;

/// How far one thing stands from the next, on the upper and on the lower screen. The difference is two inches of the mat: its lines
/// go on from one screen to the other wherever one stands.
const APART: (f32, f32) = (408.0, 280.0);
/// So much of a neighbour can be touched.
const EDGE: f32 = 20.0;
/// Seconds from one thing to the next
const WALK: f32 = 0.28;
/// The order on the desk. The calendar, which lies in the drawer, stands in the middle.
const ORDER: [u8; 6] = [page::CALCULATOR, page::CLOCK, page::CALENDAR, page::TODO, page::TIMER, page::STOPWATCH];

/// What a thing has beside itself in one step
struct Cx<'a> {
    m: &'a Moment<'a>,
    i: &'a Input,
    hand: &'a Hand,
    out: &'a mut Vec<Intent>,
    desk: &'a mut Shared,
}
impl Cx<'_> {
    fn tr(&self, korean: &'static str, english: &'static str) -> &'static str {
        self.m.model.words().tr(korean, english)
    }
    fn large(&self) -> bool {
        self.m.model.setting(Setting::Letters) == 1
    }
    fn font(&self) -> Font {
        if self.large() {
            Font::Title
        } else {
            Font::Body
        }
    }
    fn today(&self) -> Date {
        date::only(&self.m.model.status().date)
    }
    fn noise(&mut self, s: Sound) {
        self.desk.noise.make(self.m, self.i, self.out, s);
    }
    /// A sound of the desk's own: one of its takes
    fn sound(&mut self, takes: &[u16], x: f32, loud: f32) {
        let v = &mut self.desk.voices;
        let Some(take) = v.pick(takes) else { return };
        let (loud, speed) = (loud * v.rng.range(0.82, 1.0), v.rng.range(0.97, 1.03));
        v.say(self.m, self.i, self.out, take, loud, (x / 160.0 - 1.0) * 0.4, speed);
    }
}
/// What the things on the desk have in common
struct Shared {
    lists: Lists,
    /// The day that is chosen in the calendar
    day: Date,
    /// A slip that was taken to the calendar to get its date
    carried: Option<Carried>,
    /// One that shall be written on
    write: Option<Carried>,
    /// Things to do that another page has read, until the list is there
    brought: Option<String>,
    /// Walk there
    go: Option<u8>,
    want: Option<Want>,
    sheet: Option<Sheet>,
    noise: Noise,
    voices: Voices,
}
impl Shared {
    /// The slip in the hand goes back under the pencil, as it was.
    fn take_back(&mut self) -> bool {
        self.write = self.carried.take();
        let is = self.write.is_some();
        if is {
            self.go = Some(page::TODO);
        }
        is
    }
    /// What is wrong with the card lies on the corner of the sheet, at the same place for the calendar and the lists.
    fn wrong(&self, p: &mut Pen) {
        let failed = |w: &lists::Which| self.lists.failed(*w).is_some();
        let Some(w) = [lists::Which::Todo, lists::Which::Days].into_iter().find(failed) else { return };
        let s = match self.lists.is_there(w) {
            true => p.tr("카드에 쓸 수 없음", "Can't write to the card"),
            false => p.tr("카드를 읽을 수 없음", "Can't read the card"),
        };
        // it ends at the same place, however long it is
        let wide = p.t.width(p.font(), s) as f32 + 26.0;
        kit::label(p, (304.0 - wide / 2.0, 190.0), 200.0, s, -0.02);
    }
}
struct Carried {
    which: lists::Which,
    /// Its place in the list; `None`: it is new
    at: Option<usize>,
    item: Item,
    /// Where the hand came from, and goes when the slip is written
    back: u8,
}
trait Thing: Send {
    /// It stands in the middle and has the hand. True when it has to be drawn.
    fn step(&mut self, c: &mut Cx) -> bool;
    /// One of the choices of its sheet was picked.
    fn picked(&mut self, _c: &mut Cx, _choice: usize) {}
    /// It stands beside, or a sheet lies over it: what moves by itself goes on. True when it has to be drawn if it is seen.
    fn idle(&mut self, _c: &mut Cx) -> bool {
        false
    }
    fn top(&mut self, p: &mut Pen, desk: &Shared);
    fn bottom(&mut self, p: &mut Pen, desk: &Shared);
    /// What of it peeps in at the edge of the lower screen when a neighbour stands in the middle
    fn edge(&self, p: &mut Pen);
    /// Milliseconds until something goes on by itself
    fn rest(&self) -> u32 {
        u32::MAX
    }
    /// B: true when it has put something away itself.
    fn back(&mut self, _c: &mut Cx) -> bool {
        false
    }
    /// Something is open that needs the whole lower screen, the keys: no walking.
    fn holds(&self) -> bool {
        false
    }
    /// The page is left, or the console closed.
    fn leave(&mut self, _desk: &mut Shared) {}
    /// Another page that lay over it has gone.
    fn given(&mut self, _g: &Given) {}
}
struct Desk {
    things: [Box<dyn Thing>; ORDER.len()],
    at: usize,
    /// Where the eye is on its way: from there, and how much of the way is behind
    from: f32,
    t: f32,
    pad: bool,
    hand: Hand,
    bar: kit::Bar,
    shared: Shared,
    today: Date,
    began: bool,
    again: bool,
}

/// `which`: the one it is opened at, `page::CALENDAR` to `page::CLOCK`
pub fn new(which: u8) -> Box<dyn Toy> {
    Box::new(Desk::new(which))
}
impl Desk {
    fn new(which: u8) -> Desk {
        let at = ORDER.iter().position(|&n| n == which).unwrap_or(2);
        Desk {
            things: [
                Box::new(calculator::Calculator::default()),
                Box::new(clock::Alarm::default()),
                Box::new(calendar::Calendar::default()),
                Box::new(slips::Slips::default()),
                Box::new(timer::Timer::default()),
                Box::new(watch::Watch::default()),
            ],
            at,
            from: at as f32,
            t: 1.0,
            pad: false,
            hand: Hand::default(),
            bar: Default::default(),
            shared: Shared {
                lists: Lists::new(),
                day: Date::default(),
                carried: None,
                write: None,
                brought: None,
                go: None,
                want: None,
                sheet: None,
                noise: Noise::default(),
                voices: Voices::new(),
            },
            today: Date::default(),
            began: false,
            again: true,
        }
    }
    /// Where the eye is along the desk
    fn eye(&self) -> f32 {
        self.from + (self.at as f32 - self.from) * kit::ease(self.t)
    }
    fn walk(&mut self, to: usize) {
        if to != self.at && to < ORDER.len() {
            (self.from, self.t, self.at) = (self.eye(), 0.0, to);
        }
    }
    /// The neighbour that was touched, or the way the circle pad was pushed
    fn aside(&mut self, i: &Input) -> Option<usize> {
        let (was, x) = (self.pad, i.pad.0);
        self.pad = x.abs() > if was { 0.35 } else { 0.6 };
        let mut way = if self.pad && !was { x.signum() as i32 } else { 0 };
        let f = &self.hand.finger;
        if f.phase == Phase::Down && f.at.1 < kit::WORK.h {
            way = (f.at.0 > 320.0 - EDGE) as i32 - (f.at.0 < EDGE) as i32;
        }
        let to = self.at as i32 + way;
        (way != 0 && (0..ORDER.len() as i32).contains(&to)).then_some(to as usize)
    }
}
/// `x` on a circle of `n`: from 0 to `n`
fn round_in(x: f32, n: f32) -> f32 {
    x - libm::floorf(x / n) * n
}
/// Draws with `f` as if the thing stood in the middle, and moves it to where it is.
fn aside(p: &mut Pen, dx: f32, f: impl FnOnce(&mut Pen)) {
    let (v, c) = (p.l.verts.len(), p.l.cmds.len());
    f(p);
    p.l.clip(None);
    if dx == 0.0 {
        return;
    }
    let by = (dx * 16.0) as i16;
    p.l.verts[v..].iter_mut().for_each(|v| v.x = v.x.saturating_add(by));
    for c in &mut p.l.cmds[c..] {
        if let Cmd::Clip(Some(r)) = c {
            let (a, b) = ((r.x + dx).clamp(0.0, 400.0), (r.x + r.w + dx).clamp(0.0, 400.0));
            (r.x, r.w) = (a, b - a);
        }
    }
}
/// The mat of `kit::mat`, `dx` points further along
fn mat(p: &mut Pen, side: Side, dx: f32) {
    if dx == 0.0 {
        return kit::mat(p, side);
    }
    let (y, w, from) = if side == Side::Top { (0.0, 400.0, 0.0) } else { (240.0, 320.0, 232.0) };
    let from = round_in(from - dx, 512.0);
    let light = |y: f32| Rgba::WHITE.mix(Rgba::hex(0xB9C4C6), y / 480.0 + 0.2);
    let (at, uv) = ([(0.0, 0.0), (w, 0.0), (0.0, 240.0), (w, 240.0)], |x: f32, z: f32| (from + x, y + z));
    let c = [light(y), light(y), light(y + 240.0), light(y + 240.0)];
    let z = if side == Side::Top { kit::DEEP } else { 0.0 };
    p.l.quad(art::table::MAT, Blend::Solid, at, at.map(|a| uv(a.0, a.1)), c, [z; 4]);
}
/// The lines of a block of paper, from its first to its last one, whether something is written on them or not. `from`: where the
/// first row begins, seen from the upper edge
fn ruled(p: &mut Pen, at: Rect, high: f32, from: f32) {
    let ink = Rgba::hex(0x9C8F78).fade(0.35);
    let mut y = at.y + libm::roundf(from) + high - 1.0;
    while y < at.y + at.h - 2.0 {
        if y > at.y {
            p.l.rect(Rect::new(at.x + 6.0, y, at.w - 12.0, 1.0), ink, 0.0);
        }
        y += high;
    }
}
/// Letters that are cut into metal or pressed into plastic: the light catches their lower edge
fn cut(p: &mut Pen, f: Font, (x, y): (f32, f32), s: &str, ink: Rgba, light: f32) {
    let x = libm::roundf(x - p.t.width(f, s) as f32 / 2.0);
    p.t.draw(p.l, f, x + 1.0, y + 1.0, Rgba::WHITE.fade(light), s);
    p.t.draw(p.l, f, x, y, ink, s);
}

/// Something with an angle that a sprite is turned by, pointing up at 0; `x`, `y`: its pivot, the middle of the picture
fn hand(p: &mut Pen, s: &Sprite, (x, y): (f32, f32), turn: f32, high: f32) {
    let angle = turn * 2.0 * PI;
    // the light comes from the upper left, wherever the hand points
    p.l.turned(s, x + high * 0.7, y + high, angle, 1.0, kit::SHADE.fade(0.45), 0.0);
    p.l.turned(s, x, y, angle, 1.0, Rgba::WHITE, 0.0);
}
/// The wheels of a counter: what they show, and what they come from
#[derive(Clone, Copy)]
struct Wheels {
    now: [u8; 4],
    was: [u8; 4],
    t: f32,
}
impl Default for Wheels {
    fn default() -> Wheels {
        Wheels { now: [0; 4], was: [0; 4], t: 1.0 }
    }
}
impl Wheels {
    /// True while they turn. `at_once`: a hand turns them, faster than they could roll.
    fn step(&mut self, to: [u8; 4], dt: f32, at_once: bool) -> bool {
        let other = self.now != to;
        if other {
            *self = Wheels { now: to, was: self.now, t: if at_once { 1.0 } else { 0.0 } };
        }
        kit::toward(&mut self.t, 1.0, dt, 0.16) || other
    }
    /// Two and two of them with a colon between, from `(x, y)` on; 104 x 34 in all
    fn draw(&self, p: &mut Pen, x: f32, y: f32) {
        let at = [0.0, 24.0, 56.0, 80.0].map(|dx| Rect::new(x + dx, y, 23.0, 34.0));
        at.iter().for_each(|r| p.l.rect(*r, CREAM, 0.0));
        p.l.clip(Some(Rect::new(x, y, 103.0, 34.0)));
        for (i, r) in at.iter().enumerate() {
            let t = if self.now[i] == self.was[i] { 1.0 } else { kit::ease(self.t) };
            for (n, from) in [(self.now[i], t - 1.0), (self.was[i], t)] {
                if from.abs() < 1.0 {
                    p.l.sprite(WHEELS[n as usize % 10], r.x, y + libm::roundf(from * 34.0), kit::INK, 0.0);
                }
            }
        }
        p.l.clip(None);
        // round, so dark towards their edges
        at.iter().for_each(|r| p.l.stretch(&art::top::DRUM, *r, Rgba::hex(0x120E0A), 0.0));
        for dy in [10.0, 21.0] {
            p.l.rect(Rect::new(x + 50.0, y + dy, 3.0, 3.0), CREAM.fade(0.8), 0.0);
        }
    }
}

const CREAM: Rgba = Rgba::hex(0xF4EDDC);
const WHEELS: [&Sprite; 10] = [
    &art::top::WHEEL0,
    &art::top::WHEEL1,
    &art::top::WHEEL2,
    &art::top::WHEEL3,
    &art::top::WHEEL4,
    &art::top::WHEEL5,
    &art::top::WHEEL6,
    &art::top::WHEEL7,
    &art::top::WHEEL8,
    &art::top::WHEEL9,
];
/// A hand that turns something round: how far, as soon as the pen has moved far enough to mean it
#[derive(Clone, Copy, Debug, Default)]
struct Turn {
    last: Option<f32>,
    pub turns: bool,
}
impl Turn {
    /// `around`: its middle; the pen has to come down between `near` and `far` from it. Radians clockwise since the last step
    fn step(&mut self, f: &Finger, around: (f32, f32), (near, far): (f32, f32)) -> f32 {
        let (x, y) = (f.at.0 - around.0, f.at.1 - around.1);
        let r = libm::hypotf(x, y);
        match f.phase {
            Phase::Down => (self.last, self.turns) = ((r >= near && r <= far).then_some(0.0), false),
            Phase::Held if self.last.is_some() => {
                let now = libm::atan2f(y, x);
                if !self.turns {
                    // a hand that only wants to press trembles as far as this
                    if f.far >= 6.0 {
                        (self.turns, self.last) = (true, Some(now));
                    }
                    return 0.0;
                }
                // so near to the middle no direction means anything
                if r < 6.0 {
                    return 0.0;
                }
                let gone = now - self.last.replace(now).unwrap_or(now);
                return round_in(gone + 3.0 * PI, 2.0 * PI) - PI;
            }
            _ => *self = Turn::default(),
        }
        0.0
    }
}
/// Rows on a sheet that is longer than its place: the pen pushes them.
#[derive(Default)]
struct Rows {
    roll: Roll,
    pushed: bool,
}
impl Rows {
    /// `true`, `true`: it moves; the pen pushes, so it touches none of the rows.
    fn step(&mut self, f: &Finger, at: Rect, end: f32, dt: f32) -> (bool, bool) {
        let end = end.max(0.0);
        match f.phase {
            Phase::Down if at.has(f.at.0, f.at.1) => {
                self.pushed = self.roll.runs();
                self.roll.down(f.at.1);
            }
            Phase::Held if self.pushed || (f.at.1 - f.from.1).abs() > 5.0 && at.has(f.from.0, f.from.1) => {
                self.pushed = true;
                self.roll.hold(f.at.1, end);
            }
            Phase::Up => _ = self.roll.let_go(if self.pushed { f.speed().1 } else { 0.0 }),
            Phase::None => self.pushed = false,
            _ => {}
        }
        let moves = if f.is_down() { self.pushed } else { self.roll.step(dt, end) };
        (moves, self.pushed)
    }
}

impl Toy for Desk {
    fn group(&self) -> u16 {
        art::TOP
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.again);
        if !core::mem::replace(&mut self.began, true) {
            self.hand.ignore(i.now);
        }
        self.hand.step(i);
        let today = date::only(&m.model.status().date);
        let was = core::mem::replace(&mut self.today, today);
        if self.shared.day == was {
            // whoever has today open has it open after midnight, too
            self.shared.day = today;
        }
        let (keys, down) = (self.hand.keys.down, self.hand.finger.phase == Phase::Down);
        if down || keys.0 & !Keys::B.0 != 0 {
            self.shared.lists.stay();
        }
        let leaves = self.shared.lists.leaves();
        let looked = (self.shared.day.year, self.shared.day.month);
        draw |= self.shared.lists.step(i.dt, today, looked, out);
        if leaves && !self.shared.lists.leaves() && ORDER[self.at] != page::CALENDAR {
            // the card does not take the lists: that stands on them
            self.shared.go = Some(page::TODO);
        }
        if self.shared.lists.is_there(lists::Which::Todo) {
            if let Some(text) = self.shared.brought.take() {
                draw |= self.shared.lists.add(&text).is_ok();
            }
        }
        let sheet = self.shared.sheet.is_some();
        let busy = sheet || self.things[self.at].holds();
        let mut to = if busy { None } else { self.aside(i) };
        if to.is_some() && self.shared.take_back() {
            to = None;
        }
        let to = to.or(self.shared.go.take().and_then(|n| ORDER.iter().position(|&o| o == n)));
        if let Some(to) = to {
            self.walk(to);
            // A fresh finger on the next frame would take another step for the very same touch.
            if self.hand.finger.phase != Phase::None {
                self.hand.ignore(i.now);
            }
            self.shared.noise.make_at(m, i, out, Sound::Paper, 160.0, 0.5);
        }
        draw |= kit::toward(&mut self.t, 1.0, m.dt, WALK);
        let mut c = Cx { m, i, hand: &self.hand, out, desk: &mut self.shared };
        for (n, t) in self.things.iter_mut().enumerate() {
            if n != self.at || sheet {
                draw |= t.idle(&mut c) && n == self.at;
            }
        }
        let mut leave = false;
        if let Some(mut s) = c.desk.sheet.take() {
            let thing = &mut self.things[self.at];
            let done = s.step(m.dt, &self.hand);
            draw |= s.moves() | self.bar.waits(m);
            match done {
                kit::Picked::Gone => draw = true,
                kit::Picked::One(n) => {
                    c.noise(Sound::Pencil);
                    thing.picked(&mut c, n);
                    c.desk.sheet.get_or_insert(s);
                    draw = true;
                }
                kit::Picked::Nothing => c.desk.sheet = Some(s),
            }
        } else {
            let thing = &mut self.things[self.at];
            if !keys.has(Keys::B) {
                draw |= thing.step(&mut c);
            } else {
                draw = true;
                leave = !thing.back(&mut c);
            }
            // the keys cover the bar
            draw |= if thing.holds() { self.bar.waits(m) } else { self.bar.step(m, &self.hand, c.out) };
            // the slip in the hand is put away first
            leave |= core::mem::take(&mut self.bar.back) && !c.desk.take_back();
        }
        if leave {
            self.things.iter_mut().for_each(|t| t.leave(&mut self.shared));
            self.shared.lists.leave(out);
        }
        draw
    }
    fn rest(&self) -> u32 {
        self.shared.lists.rest().min(self.things[self.at].rest())
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        let eye = self.eye();
        let still = eye == self.at as f32;
        mat(p, Side::Top, if still { 0.0 } else { -eye * APART.0 });
        for (n, thing) in self.things.iter_mut().enumerate() {
            let dx = libm::roundf((n as f32 - eye) * APART.0);
            if dx.abs() < 400.0 {
                aside(p, dx, |p| thing.top(p, &self.shared));
            }
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        let eye = self.eye();
        let still = eye == self.at as f32;
        mat(p, Side::Bottom, if still { 0.0 } else { -eye * APART.1 });
        let holds = still && self.things[self.at].holds();
        for (n, thing) in self.things.iter_mut().enumerate() {
            let dx = libm::roundf((n as f32 - eye) * APART.1);
            if dx.abs() >= 318.0 || holds && n != self.at {
                continue;
            }
            // During a slide the third neighbour can show even less than its usual edge.
            if dx.abs() >= APART.1 {
                aside(p, dx, |p| thing.edge(p));
            } else {
                aside(p, dx, |p| thing.bottom(p, &self.shared));
            }
        }
        if !holds {
            self.bar.draw(p);
        }
        if let Some(s) = &mut self.shared.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.shared.lists.is_gone()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.hand_in(out);
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.things.iter_mut().for_each(|t| t.leave(&mut self.shared));
        if let Some(mut s) = self.shared.carried.take() {
            slips::keep(&mut self.shared, &mut s);
            self.shared.carried = Some(s);
        }
        self.shared.lists.hand_in(out);
    }
    fn unsaved(&self) -> bool {
        self.shared.lists.unsaved()
    }
    fn wants(&mut self) -> Option<Want> {
        self.shared.want.take()
    }
    fn given(&mut self, g: Given) {
        self.things[self.at].given(&g);
        match g {
            Given::Day(d) => self.shared.day = date::only(&d),
            Given::Text(s) => (self.shared.brought, self.shared.go) = (Some(s), Some(page::TODO)),
            _ => {}
        }
        // whatever was open over it may have changed something
        self.shared.lists.look_again();
        (self.again, self.began) = (true, false);
    }
}
