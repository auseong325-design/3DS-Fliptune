// SPDX-License-Identifier: GPL-3.0-only
//! The drawer: a wooden one with three compartments, seen from above. The pen pushes it sideways, takes a
//! thing out by touching it, lifts and moves it after half a second. The cross goes from thing to thing. On the upper screen
//! lies something from an earlier day.
//!
//! The pictures of everything that lies here are in one group that stays in memory (`art/things/make.py`), so the drawer is
//! whole in its first picture. The group of a thing is asked for when the pen comes down on it; it has the quarter of a second
//! until the thing is up, and when the card is slower the thing waits in the hand.
use crate::{
    art::{self, things as pics},
    kit::{self, Finger, Hand, Keys, Pen, LONG},
    lying::{Lies, DIGITS, THINGS},
    made::{self, Way},
    page,
    work::Small,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_draw::{Camera, Font, List, Look, Mat, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::Note;
use ft_view::{
    build::Face,
    input::Phase,
    model::{Model, Playing, Shelf},
    scene::Moment,
    toy::{
        self,
        room::{Held, Label},
        Chest, Given,
    },
    Input, Intent,
};

mod pile;
mod push;
mod sounds;
#[cfg(test)]
pub(crate) mod tests;
mod today;
use pile::Pile;
use push::{Push, ROOMS, WALL, WIDE};
use sounds::{Noise, Sound};
use today::Today;

/// What of the lower screen is for the hand. Tabs and the small bar lie over the rest.
pub const HAND: Rect = Rect::new(7.0, 28.0, 306.0, 172.0);
/// The floor on the lower screen: its upper edge and its height
const TOP: f32 = 38.0;
const HIGH: f32 = 158.0;
/// Points to the centimetre of the wood, and how far the eye is away from the floor
const CM: f32 = 11.0;
const FAR: f32 = 72.0;
/// Seconds up into the hand and back down
const UP: f32 = 0.22;
const DOWN: f32 = 0.26;
/// So much of that time and it is as good as up (0.97 of the way): the thing itself goes on from there without a stop. It has done
/// so much of the way down (0.05) when its picture takes its place again.
const READY: f32 = 0.69;
const BACK: f32 = 0.86;
/// What waits in the hand for its pictures goes up and down a little: how far, and how often in a second
const BREATH: f32 = 0.35;
const BREATHS: f32 = 0.7;
/// The pen may tremble so much on a thing.
const SLACK: f32 = 8.0;
/// How finely it is measured what of a thing lies open, in points; and so many of these squares have to stay open
const GRID: f32 = 8.0;
const ENOUGH: usize = 13;
/// Nothing lies more askew than this, beside the way it is painted.
const ASKEW: f32 = 0.2;
/// The number under which the places are remembered (`Intent::Keep`)
const KEPT: u8 = page::DRAWER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    /// A page or a toy, by its number
    Thing(u8),
    /// Something that was made (`made::id`)
    Made(u32),
}
/// A thing and where it lies: its middle, in points from the upper left corner of the first floor; `turn`: as it was put down,
/// beside the way it usually lies
struct Lying {
    id: Id,
    at: (f32, f32),
    turn: f32,
    /// 0 lies, 1 in the air, more: higher
    rise: f32,
    /// How much of the way into the hand it has done: 1 is large before the eyes
    up: f32,
    /// It is still so far away from its place and glides there.
    off: (f32, f32),
    /// Made, and not here yet: it comes down when it is known what it looks like (`Drawer::come_down`).
    comes: bool,
    /// Made, and no place was looked for yet where it covers nothing.
    lost: bool,
}
impl Lying {
    fn new(id: Id, at: (f32, f32), turn: f32) -> Lying {
        Lying { id, at, turn, rise: 0.0, up: 0.0, off: (0.0, 0.0), comes: matches!(id, Id::Made(_)), lost: false }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Does {
    Nothing,
    /// The pen has come down, on a thing or on the floor.
    Touch(Option<Id>),
    /// The pen takes the drawer along.
    Push,
    /// Lifted. `grip`: from the pen to its middle, `None` when the buttons carry it; `home`: where it lay
    Carry {
        id: Id,
        grip: Option<(f32, f32)>,
        home: (f32, f32),
    },
    /// On its way up, and out: its page has the screens now. `None`: not something that lies here
    Up(Id),
    Out(Option<Id>),
}
pub struct Drawer {
    is_there: fn(u8) -> bool,
    push: Push,
    /// Where it stood when that was written down
    stood: f32,
    /// Later ones lie over earlier ones.
    things: Vec<Lying>,
    pile: Pile,
    small: Small,
    today: Today,
    hand: Hand,
    fresh: bool,
    does: Does,
    /// By the cross
    chosen: Option<Id>,
    /// A was pressed for a thing and is still down.
    held: bool,
    /// Something falls into the tin.
    falls: Option<(Note, (f32, f32), f32)>,
    /// The page that was open last: small pictures of what is made there may be old ones.
    opened: Option<u8>,
    /// The song that is written on things, and what is written there
    song: Option<(u32, u32, Option<u32>)>,
    title: String,
    labels: Vec<(u8, Label)>,
    /// The cover of the song that plays
    face: Option<Face>,
    /// Things that can lie there with another look, and which one they have
    others: Vec<(u8, usize)>,
    /// The thing itself is in the place of this picture.
    lent: Option<Id>,
    /// Seconds for which something waits in the hand, and how far that lifts it
    waits: f32,
    breath: f32,
    /// A picture that is seen through
    page: List,
    /// How far the drawer stands back behind what is in the hand
    back: f32,
    /// Seconds since the last of the made things has come down
    since: f32,
    /// Groups of the thing that is touched or on its way
    wanted: Vec<u16>,
    /// `Status::model`
    model: u8,
    noise: Noise,
    day: (u8, bool),
}

/// The drawer with everything in it that is finished: for `View::furnish`
pub fn new() -> Box<dyn Chest> {
    // Merely checking the inventory must not construct sixteen toys (including their LCDs).
    Box::new(Drawer::new(|n| crate::MADE.contains(&n) || !crate::GROWING.contains(&n) && toy::groups(n).is_some()))
}
impl Drawer {
    /// `is_there`: which of the things lie in it
    pub fn new(is_there: fn(u8) -> bool) -> Drawer {
        Drawer {
            is_there,
            push: Push::new(push::FIRST),
            stood: push::FIRST,
            things: Vec::new(),
            pile: Pile::default(),
            small: Small::on(Tex::drawer(0)),
            today: Today::on(Tex::drawer(1)),
            hand: Hand::default(),
            fresh: true,
            does: Does::Nothing,
            chosen: None,
            held: false,
            falls: None,
            opened: None,
            song: None,
            title: String::new(),
            labels: Vec::new(),
            face: None,
            others: Vec::new(),
            lent: None,
            waits: 0.0,
            breath: 0.0,
            page: List::default(),
            back: 0.0,
            since: 0.0,
            wanted: Vec::new(),
            model: 0,
            noise: Noise::default(),
            day: (0, false),
        }
    }
    /// Everything where the hand has left it, one over the other as it was, and new things where there is room. What was made
    /// is not seen before the card has said that it is still there (`Pile::arrange`).
    fn furnish(&mut self, kept: &[u8]) {
        let there = THINGS.iter().filter(|t| (self.is_there)(t.number));
        self.things = there.map(|t| Lying::new(Id::Thing(t.number), (t.at.0 as f32, t.at.1 as f32), 0.0)).collect();
        for (over, k) in places(kept).enumerate() {
            let old = self.things.iter().position(|t| t.id == k.id);
            match (old, k.id) {
                (Some(i), _) => _ = self.things.remove(i),
                (None, Id::Made(_)) => {}
                (None, Id::Thing(_)) => continue,
            }
            self.things.insert(over.min(self.things.len()), k);
        }
        for i in 0..self.things.len() {
            self.on_its_floor(i);
        }
        if let Some(at) = stood(kept).or_else(|| push::opens_at(self.things.iter().map(|t| t.at.0))) {
            self.push = Push::new(at);
            self.stood = at;
        }
    }
    fn keep(&mut self, out: &mut Vec<Intent>) {
        self.stood = self.push.at;
        out.push(Intent::Keep(KEPT, written(&self.things, self.stood)));
    }
    fn find(&self, id: Id) -> Option<&Lying> {
        self.things.iter().find(|t| t.id == id)
    }
    /// It is seen: what was made may only be known by its place.
    fn is_seen(&self, id: Id) -> bool {
        match id {
            Id::Made(made) => self.pile.note(made).is_some() && self.find(id).is_some_and(|t| !t.comes),
            Id::Thing(_) => self.find(id).is_some(),
        }
    }
    /// The one that lies uppermost at a point of the floor
    fn hit(&self, p: (f32, f32)) -> Option<Id> {
        let on = |t: &&Lying| !t.comes && self.shape(t).is_some_and(|s| s.has(p));
        self.things.iter().rev().find(on).map(|t| t.id)
    }
    fn shape(&self, t: &Lying) -> Option<Shape> {
        let outline = match t.id {
            Id::Made(id) => {
                let (w, h) = made::size(self.pile.note(id)?.kind);
                Outline::Leaf(w / 2.0, h / 2.0)
            }
            Id::Thing(n) => Outline::Round(lies(n)?.outline),
        };
        Some(Shape::new(t.at, t.turn, outline))
    }
    /// No thing lies in the wood.
    fn on_its_floor(&mut self, i: usize) {
        let t = &self.things[i];
        // The first time the drawer opens, all the toys lie straight. No hit test
        // is needed to put them on the floor, just the four ends of their outline.
        if let (Id::Thing(n), 0.0) = (t.id, t.turn) {
            if let Some(item) = lies(n) {
                let reach = item
                    .outline
                    .iter()
                    .fold([0i8; 4], |[l, top, r, b], &(x, y)| [l.min(x), top.min(y), r.max(x), b.max(y)]);
                self.things[i].at = on_floor(t.at, reach.map(f32::from));
            }
        } else if let Some(s) = self.shape(t) {
            self.things[i].at = on_floor(s.at, s.reach);
        }
    }
    /// Under the pen, or so near that it was meant
    fn touched(&self, p: (f32, f32)) -> Option<Id> {
        let near = [(0.0, 0.0), (5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)];
        near.iter().find_map(|d| self.hit((p.0 + d.0, p.1 + d.1)))
    }
    fn on_floor(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 - 160.0 + self.push.at, p.1 - TOP)
    }
    /// The groups of a thing are asked for as soon as it may be wanted.
    fn want(&mut self, id: Id) {
        let number = match id {
            Id::Thing(n) => n,
            Id::Made(m) => match self.pile.note(m) {
                Some(n) => made::page_of(n),
                None => return,
            },
        };
        self.wanted.clear();
        if let Some((group, also)) = crate::groups(number) {
            self.wanted.push(group);
            self.wanted.extend_from_slice(also);
            if number == page::PC {
                self.wanted.push(crate::pc::pocket(self.model));
            }
        }
    }
    /// The next thing in a direction, seen from the chosen one or from the middle of the screen
    fn next(&self, way: (f32, f32)) -> Option<Id> {
        let from = self.chosen.and_then(|id| self.find(id)).map(|t| t.at);
        let (x, y) = from.unwrap_or((self.push.at, HIGH / 2.0));
        let far = |t: &&Lying| {
            let (dx, dy) = (t.at.0 - x, t.at.1 - y);
            let along = dx * way.0 + dy * way.1;
            let aside = (dx * way.1 - dy * way.0).abs();
            (Some(t.id) != self.chosen && along > 6.0 && aside < along * 2.5 + 20.0).then_some(along + 2.0 * aside)
        };
        let seen = self.things.iter().filter(|t| self.is_seen(t.id));
        if from.is_none() {
            let d = |t: &Lying| (t.at.0 - x).abs() + (t.at.1 - y).abs();
            return seen.min_by(|a, b| d(a).total_cmp(&d(b))).map(|t| t.id);
        }
        let all = seen.filter_map(|t| far(&t).map(|d| (d, t.id)));
        all.min_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
    }
    /// What one hears of a thing, from where it lies
    fn say(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, s: Sound, id: Id, loud: f32) {
        let x = self.find(id).map_or(self.push.at, |t| t.at.0);
        let pan = ((x - self.push.at) / 160.0).clamp(-1.0, 1.0) * 0.4;
        self.noise.make(m, i, out, s, id, loud, pan);
    }

    // The hand

    fn pen(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let f: Finger = self.hand.finger;
        if let (Phase::Down, Does::Carry { id, grip: None, .. }) = (f.phase, self.does) {
            // what the buttons carry is laid down before the pen does anything
            self.lay_down(m, i, out, id);
        }
        let floor = self.on_floor(f.at);
        match (f.phase, self.does) {
            (Phase::Down, Does::Nothing) if HAND.has(f.at.0, f.at.1) => {
                let was_moving = self.push.moving();
                self.push.stop();
                (self.chosen, self.held) = (None, false);
                let on = if was_moving { None } else { self.touched(floor) };
                if let Some(id) = on {
                    self.want(id);
                }
                self.does = Does::Touch(on);
            }
            (Phase::Held, Does::Touch(_)) if f.far > SLACK => {
                self.does = Does::Push;
                self.push.hold(f.from.0);
                self.push.hold(f.at.0);
            }
            (Phase::Held, Does::Touch(Some(id))) if f.ms >= LONG => {
                let at = self.find(id).map_or(floor, |t| t.at);
                self.lift(id, Some((at.0 - floor.0, at.1 - floor.1)));
                self.say(m, i, out, Sound::Take, id, 0.7);
            }
            (Phase::Held, Does::Push) => self.push.hold(f.at.0),
            (Phase::Held, Does::Carry { id, grip: Some(g), .. }) => {
                // near the edge the drawer comes along
                let edge = (f.at.0 - 290.0).max(0.0) - (30.0 - f.at.0).max(0.0);
                if edge != 0.0 {
                    self.push.at = (self.push.at + edge * 12.0 * m.dt).clamp(push::FIRST, push::LAST);
                }
                let floor = self.on_floor(f.at);
                self.carry(id, (floor.0 + g.0, floor.1 + g.1));
            }
            (Phase::Up, Does::Touch(Some(id))) => return self.take(m, i, out, id),
            (Phase::Up, Does::Push) => {
                self.push.let_go(f.speed().0);
                self.does = Does::Nothing;
            }
            (Phase::Up, Does::Carry { id, grip: Some(_), .. }) => self.lay_down(m, i, out, id),
            (Phase::Up | Phase::None, Does::Touch(_)) => self.does = Does::Nothing,
            (Phase::None, Does::Push) => {
                self.push.let_go(0.0);
                self.does = Does::Nothing;
            }
            (Phase::None, Does::Carry { id, grip: Some(_), .. }) => self.lay_down(m, i, out, id),
            _ => return false,
        }
        true
    }
    /// The thing under the pen comes up.
    fn take(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: Id) -> bool {
        self.does = Does::Nothing;
        let seen = self.is_seen(id);
        let Some(t) = self.things.iter_mut().find(|t| t.id == id && seen) else { return true };
        // it may still be on its way down, unless that is the thing itself: its picture is still up
        if self.lent != Some(id) {
            t.up = rising(falling(t.up));
        }
        self.push.stop();
        self.does = Does::Up(id);
        self.say(m, i, out, Sound::Take, id, 1.0);
        true
    }
    /// What the hand moves lies over everything from now on.
    fn lift(&mut self, id: Id, grip: Option<(f32, f32)>) {
        self.does = Does::Nothing;
        let Some(i) = self.things.iter().position(|t| t.id == id) else { return };
        let t = self.things.remove(i);
        self.does = Does::Carry { id, grip, home: t.at };
        self.things.push(t);
    }
    /// Something is not there any more: no hand holds it.
    fn let_go_of_gone(&mut self) {
        self.chosen = self.chosen.filter(|&id| self.is_seen(id));
        self.held &= self.chosen.is_some();
        if let Does::Touch(Some(id)) | Does::Carry { id, .. } | Does::Up(id) = self.does {
            if !self.is_seen(id) {
                self.does = Does::Nothing;
            }
        }
    }
    fn carry(&mut self, id: Id, to: (f32, f32)) {
        if let Some(t) = self.things.iter_mut().find(|t| t.id == id) {
            let x = to.0.clamp(10.0, WIDE - 10.0);
            // it swings a little behind the hand
            t.turn = (t.turn + (x - t.at.0) * 0.002).clamp(-ASKEW, ASKEW);
            t.at = (x, to.1.clamp(6.0, HIGH - 6.0));
        }
    }
    fn lay_down(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: Id) {
        self.does = Does::Nothing;
        let Some(at) = self.find(id).map(|t| t.at) else { return };
        if let (Id::Made(made), true) = (id, self.over_tin(at)) {
            if self.throw(m, i, out, made, at) {
                return;
            }
        }
        self.settle(id);
        if let Some(t) = self.things.iter_mut().find(|t| t.id == id) {
            t.off = (at.0 - t.at.0, at.1 - t.at.1);
        }
        self.say(m, i, out, Sound::Lay, id, 0.8);
        self.keep(out);
    }
    /// The newest things lie there now: new ones will find a place where they cover nothing (`find_places`), and stay there.
    fn arrange(&mut self) {
        self.pile.arrange(&mut self.things);
        self.let_go_of_gone();
    }
    /// One for each frame: to look for a place takes about as long as to draw everything. True as long as one had none.
    fn find_places(&mut self, out: &mut Vec<Intent>) -> bool {
        let Some(t) = self.things.iter_mut().find(|t| t.lost) else { return false };
        t.lost = false;
        let id = t.id;
        self.settle(id);
        if self.things.iter().all(|t| !t.lost) {
            self.keep(out);
        }
        true
    }
    fn over_tin(&self, at: (f32, f32)) -> bool {
        self.find(Id::Thing(page::BIN)).is_some_and(|t| (t.at.0 - at.0).abs() < 38.0 && (t.at.1 - at.1).abs() < 38.0)
    }
    /// Into the tin with it, if it may go there
    fn throw(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, id: u32, at: (f32, f32)) -> bool {
        let Some(n) = self.pile.throw(id, out) else { return false };
        self.things.retain(|t| t.id != Id::Made(id));
        self.falls = Some((n, at, 0.0));
        self.let_go_of_gone();
        self.say(m, i, out, Sound::Tin, Id::Thing(page::BIN), 1.0);
        self.keep(out);
        true
    }
    /// It lies on a floor, not in the wood, and nothing under it is out of reach.
    fn settle(&mut self, id: Id) {
        let Some(k) = self.things.iter().position(|t| t.id == id) else { return };
        self.on_its_floor(k);
        let Some(mut me) = self.shape(&self.things[k]) else { return };
        let (at, points) = (me.at, self.open(k));
        // the thing of which least is left, how much of it is left; not more than `ENOUGH` is asked for
        let left = |me: &Shape, beat: usize| {
            let mut least = ENOUGH;
            for (reach, open) in &points {
                if least <= beat {
                    break;
                }
                if me.meets(reach) {
                    let free = open.iter().filter(|&&p| !me.has(p)).take(least).count();
                    // of what was hardly to be seen before nothing more may go
                    least = least.min(free + ENOUGH.saturating_sub(open.len()));
                }
            }
            least
        };
        let mut best = (left(&me, 0), at);
        // further and further away from where the hand has let go of it
        for n in 0..20 * 16 {
            if best.0 >= ENOUGH {
                break;
            }
            let (s, c) = ft_draw::mat::sin_cos((n % 16) as f32 * core::f32::consts::TAU / 16.0);
            let far = (n / 16 + 1) as f32 * 10.0;
            me.at = on_floor((at.0 + far * c, at.1 + far * s), me.reach);
            let l = left(&me, best.0);
            if l > best.0 {
                best = (l, me.at);
            }
        }
        self.things[k].at = best.1;
    }
    /// Of every thing around this one, where it can reach to, and the points of a coarse grid at which it can be touched when
    /// this one is not there
    fn open(&self, but: usize) -> Vec<(Reach, Vec<(f32, f32)>)> {
        let around = self.things[but].at.0;
        let near = |t: &(usize, &Lying)| t.0 != but && (t.1.at.0 - around).abs() < 250.0;
        let near = self.things.iter().enumerate().filter(near);
        let shapes: Vec<(bool, Shape)> =
            near.filter_map(|(_, t)| Some((matches!(t.id, Id::Thing(_)), self.shape(t)?))).collect();
        let open = shapes.iter().enumerate().filter(|(_, t)| t.0).map(|(i, (_, t))| {
            // Reject distant layers once per object, before visiting every point of its grid.
            // Keep touching edges too, including the rounding of the rotated bounds.
            let [l, top, r, b] = t.whole();
            let bounds = [l - 0.001, top - 0.001, r + 0.001, b + 0.001];
            let above = &shapes[i + 1..];
            let covers = |o: &(bool, Shape)| o.1.meets(&bounds);
            let above = match above.iter().position(covers) {
                Some(first) => {
                    let rest = &above[first..];
                    &rest[..=rest.iter().rposition(covers).unwrap_or(0)]
                }
                None => &[],
            };
            let seen = |p: &(f32, f32)| !above.iter().any(|o| o.1.has(*p));
            (t.whole(), grid(t).filter(seen).collect())
        });
        open.collect()
    }

    // The buttons

    fn buttons(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>) {
        let k = self.hand.keys;
        let way = |k: Keys| {
            let is = |a: Keys| k.has(a) as i32 as f32;
            (is(Keys::RIGHT) - is(Keys::LEFT), is(Keys::DOWN) - is(Keys::UP))
        };
        let cross = way(k.again);
        if let Does::Carry { id, grip: None, home } = self.does {
            let Some(at) = self.find(id).map(|t| t.at) else { return (false, None) };
            let pad = |v: f32| if v.abs() > 0.2 { v * 170.0 * m.dt } else { 0.0 };
            let to = (at.0 + cross.0 * 7.0 + pad(i.pad.0), at.1 + cross.1 * 7.0 - pad(i.pad.1));
            if to != at {
                self.carry(id, to);
                self.push.see(to.0, 60.0);
            }
            if k.down.has(Keys::B) {
                self.carry(id, home);
                self.lay_down(m, i, out, id);
                self.push.see(home.0, 60.0);
            } else if k.down.has(Keys::A) {
                self.lay_down(m, i, out, id);
            }
            // held still it asks for no pictures
            return (to != at || k.down.has(Keys::A | Keys::B), None);
        }
        if let (Does::Up(id), true) = (&self.does, k.down.has(Keys::B)) {
            // on second thoughts: it falls from where it is
            let id = *id;
            self.does = Does::Nothing;
            if let Some(t) = self.things.iter_mut().find(|t| t.id == id) {
                t.up = dropping(kit::ease(t.up));
            }
            return (true, None);
        }
        if self.does != Does::Nothing {
            return (false, None);
        }
        if cross != (0.0, 0.0) {
            self.held = false;
            if let Some(id) = self.next(cross) {
                self.chosen = Some(id);
                let x = self.find(id).map_or(0.0, |t| t.at.0);
                self.push.see(x, 62.0);
                self.want(id);
                self.say(m, i, out, Sound::Stir, id, 1.0);
            }
            return (true, None);
        }
        if k.down.has(Keys::A) {
            match self.chosen {
                Some(_) => self.held = true,
                None => self.chosen = self.next((0.0, 0.0)),
            }
            return (true, None);
        }
        if let (true, Some(id)) = (self.held, self.chosen) {
            if k.up.has(Keys::A) {
                self.held = false;
                return (self.take(m, i, out, id), None);
            }
            if k.ms(Keys::A) >= LONG {
                self.held = false;
                self.lift(id, None);
                self.say(m, i, out, Sound::Take, id, 0.7);
                return (true, None);
            }
        }
        if k.down.has(Keys::Y) {
            let id = Id::Thing(page::SEARCH);
            self.want(id);
            return (self.take(m, i, out, id), None);
        }
        if let (true, Some(n)) = (k.down.has(Keys::X), &self.today.shown.note) {
            self.does = Does::Out(None);
            return (true, Some((made::page_of(n), Given::File(n.path()))));
        }
        if let (true, Some(row)) = (k.down.has(Keys::SELECT), self.today.shown.song()) {
            out.push(Intent::Play(Shelf::Songs, row));
        }
        (false, None)
    }

    // What moves by itself

    /// What was made is laid into the drawer one after another, the lowest first, each with its picture on it. When the card
    /// is slow the papers come as they are. True when one has come.
    fn come_down(&mut self, dt: f32) -> bool {
        /// Between two of them, and until nobody waits for a picture any more
        const NEXT: f32 = 0.04;
        const LATE: f32 = 1.5;
        let mut waits = self.things.iter_mut().filter(|t| t.comes);
        let next = waits.find_map(|t| match t.id {
            Id::Made(id) => Some((self.pile.note(id)?, t)),
            Id::Thing(_) => None,
        });
        let Some((n, t)) = next else {
            self.since = 0.0;
            return false;
        };
        self.since += dt;
        if self.since < NEXT || self.since < LATE && !self.small.knows(n) {
            return false;
        }
        (t.comes, t.rise) = (false, 2.2);
        // the others do not wait once more
        self.since = if self.since < LATE { 0.0 } else { LATE - NEXT };
        true
    }
    fn moves(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>) {
        let mut moves = !self.find_places(out) && self.come_down(m.dt);
        let (mut laid, glide) = (None, libm::expf(-20.0 * m.dt));
        for t in &mut self.things {
            let (to, up) = match self.does {
                Does::Touch(Some(id)) if id == t.id => (0.4, false),
                Does::Carry { id, .. } if id == t.id => (1.8, false),
                Does::Up(id) | Does::Out(Some(id)) if id == t.id => (0.0, true),
                _ if self.lent == Some(t.id) => continue,
                _ if self.chosen == Some(t.id) => (1.5, false),
                _ => (0.0, false),
            };
            moves |= kit::toward(&mut t.rise, to, m.dt, 0.12);
            if kit::toward(&mut t.up, up as u8 as f32, m.dt, if up { UP } else { DOWN }) {
                moves = true;
                laid = if t.up == 0.0 { Some(t.id) } else { laid };
            }
            if t.off != (0.0, 0.0) {
                moves = true;
                t.off = (t.off.0 * glide, t.off.1 * glide);
                if t.off.0.abs().max(t.off.1.abs()) < 0.4 {
                    t.off = (0.0, 0.0);
                }
            }
        }
        if let Some(id) = laid {
            self.say(m, i, out, Sound::Lay, id, 1.0);
        }
        let up = matches!(self.does, Does::Up(_) | Does::Out(_)) || self.lent.is_some();
        self.breath *= glide;
        moves |= kit::toward(&mut self.back, up as u8 as f32, m.dt, if up { UP } else { DOWN });
        if let Some((_, _, t)) = &mut self.falls {
            *t += m.dt / 0.2;
            moves = true;
            if *t >= 1.0 {
                self.falls = None;
            }
        }
        if let Does::Up(id) = self.does {
            let ready = if self.solid(id).is_some() { READY } else { 1.0 };
            if self.find(id).is_none_or(|t| t.up >= ready) {
                self.waits = 0.0;
                self.does = Does::Out(Some(id));
                let given = match id {
                    Id::Thing(n) => Some((n, Given::Nothing)),
                    Id::Made(id) => self.pile.note(id).map(|n| (made::page_of(n), Given::File(n.path()))),
                };
                return (true, given);
            }
        }
        (moves, None)
    }

    // Drawing

    /// 1 near, a little less while the drawer stands back behind what is in the hand
    fn eye(&self) -> Eye {
        let back = kit::ease(self.back);
        Eye { pan: self.push.at, near: 1.0 - 0.07 * back, dark: 0.45 * back }
    }
    fn wood(&self, l: &mut List, e: &Eye, mesh: Tex) {
        l.camera(e.camera());
        l.look(&Look { key: [-0.42, 0.28, 0.92], around: [0.46; 3], shine: 0.2, power: 16.0, ..Look::PAINTED });
        l.mesh(mesh, 0, pics::WOOD, &Mat::ONE, Rgba::WHITE);
    }
    fn way(t: &Lying, e: &Eye) -> Way {
        Way { at: e.spot((t.at.0 + t.off.0, t.at.1 + t.off.1)), turn: t.turn, size: e.near, rise: t.rise }
    }
    fn paint(&self, p: &mut Pen, t: &Lying, w: Way) {
        match t.id {
            Id::Made(id) => {
                if let Some(n) = self.pile.note(id) {
                    made::lay(p, n, &self.small, w);
                }
            }
            Id::Thing(n) => {
                let Some(l) = lies(n) else { return };
                let other = self.others.iter().find(|o| o.0 == n).and_then(|o| l.more.get(o.1.checked_sub(1)?));
                made::picture(
                    p.l,
                    w,
                    other.unwrap_or(p.words.either([&l.looks[0], &l.looks[1]])),
                    &l.shade,
                    Rgba::WHITE,
                );
                self.write(p, n, w);
            }
        }
    }
    /// What changes on a thing: today on the calendar, the song on the cassette
    fn write(&self, p: &mut Pen, number: u8, w: Way) {
        let w = Way { at: (w.at.0, w.at.1 - 5.0 * w.rise), size: w.size * (1.0 + 0.06 * w.rise), ..w };
        if number == page::CALENDAR && self.day.0 > 0 {
            const TURN: f32 = 0.052;
            let ink = if self.day.1 { kit::RED } else { kit::INK };
            let two = self.day.0 >= 10;
            for (i, d) in [self.day.0 / 10, self.day.0 % 10].into_iter().enumerate().filter(|d| two || d.0 == 1) {
                let x = if two { i as f32 * 12.4 - 6.2 } else { 0.0 };
                let (px, py) = w.spot((x - 1.0, 12.5 + x * TURN));
                p.l.turned(&DIGITS[d as usize], px, py, w.turn + TURN, w.size, ink, 0.0);
            }
        }
        let Some((l, (x0, y0))) = self.solid(Id::Thing(number)) else { return };
        let (s, c) = ft_draw::mat::sin_cos(l.turn);
        if let (Some((left, right, half)), Some(face)) = (toy::cover(number), self.face) {
            let at = [(left, -half), (right, -half), (left, half), (right, half)].map(|(x, y)| {
                let (x, y) = (x * l.cm, y * l.cm);
                w.spot((x0 + x * c - y * s, y0 + x * s + y * c))
            });
            let (tex, uv) = face.whole().unwrap_or((Tex::NONE, [(0.0, 0.0); 4]));
            p.l.card(tex, at, uv, face.papers()[0], [0.0; 4]);
        }
        let Some((_, label)) = self.labels.iter().find(|l| l.0 == number) else { return };
        let k = l.cm / label.cm;
        for (line, x, foot, size, ink) in &label.lines {
            // the top of the letters is 18 points above their foot
            let (x, y) = (x * k, -(foot + 18.0 * size) * k);
            let at = w.spot((x0 + x * c - y * s, y0 + x * s + y * c));
            // a hand goes up a little
            p.write_large(Font::Pen, at, w.turn + l.turn - 0.018, size * k * w.size, *ink, line);
        }
    }
    /// What is written on things that have the song on them, worked out once for each song, and what else they look like now
    fn read(&mut self, m: &Moment, t: &Type) {
        self.others.clear();
        let some = THINGS.iter().filter(|t| !t.lies.more.is_empty());
        self.others.extend(some.map(|t| (t.number, toy::look(t.number, m.model))));
        let now = m.model.now();
        let face = Face::of(&now, m);
        let song = (now.state != Playing::Nothing).then_some((now.id, now.len_ms, now.album));
        if self.labels.is_empty() || self.song != song || self.title != now.title || self.face != face {
            (self.song, self.title, self.face) = (song, now.title.into(), face);
            let there = THINGS.iter().map(|t| t.number);
            self.labels = there.filter_map(|n| Some((n, toy::label(n, m, t)?))).collect();
        }
    }
    /// Everything on its way between the floor and the hand, what goes up over what goes down. `screen`: 0 above, 1 below
    fn fly(&self, p: &mut Pen, e: &Eye, screen: usize) {
        for goes_up in [false, true] {
            let some = self.things.iter().filter(|t| t.up > 0.0 && self.goes_up(t) == goes_up);
            some.filter(|t| self.lent != Some(t.id)).for_each(|t| self.paint(p, t, self.on_its_way(e, screen, t)));
        }
    }
    fn goes_up(&self, t: &Lying) -> bool {
        self.lent == Some(t.id) || matches!(self.does, Does::Up(id) | Does::Out(Some(id)) if id == t.id)
    }
    /// Between the floor and the hand
    fn on_its_way(&self, e: &Eye, screen: usize, t: &Lying) -> Way {
        let k = if self.goes_up(t) { kit::ease(t.up) } else { falling(t.up) };
        let from = Drawer::way(t, e);
        let (w, h, lean) = match t.id {
            Id::Made(id) => {
                self.pile.note(id).map_or((50.0, 40.0, 0.0), |n| (made::size(n.kind).0, made::size(n.kind).1, 0.0))
            }
            Id::Thing(n) => lies(n).map_or((80.0, 80.0, 0.0), |l| (l.looks[0].size().0, l.looks[0].size().1, l.turn)),
        };
        let large = (250.0 / w).min(176.0 / h).min(2.7);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        let turn = mix(from.turn, -lean);
        let size = mix(from.size, large);
        let at = if screen == 1 {
            (mix(from.at.0, 160.0), mix(from.at.1, 104.0))
        } else {
            // it comes up from below, behind the edge between the screens
            (mix(from.at.0 + 40.0, 200.0), mix(from.at.1 + 240.0, 122.0))
        };
        let rise = mix(from.rise, 0.6 + self.breath) + 1.5 * k * (1.0 - k);
        Way { at, turn, size, rise }
    }
    /// How it lies, and where its origin is in the picture, if that shows the thing that one plays with
    fn solid(&self, id: Id) -> Option<(&'static Lies, (f32, f32))> {
        let Id::Thing(n) = id else { return None };
        let l = lies(n)?;
        Some((l, l.origin?))
    }
    /// What is in the hand: up, out, or on its way back
    fn in_hand(&self) -> Option<&Lying> {
        let id = match self.does {
            Does::Out(id) => self.lent.or(id),
            _ => self.lent,
        };
        self.find(id?)
    }
}
impl Chest for Drawer {
    fn group(&self) -> u16 {
        art::THINGS
    }
    fn soon(&self, out: &mut Vec<u16>) {
        out.extend_from_slice(kit::ALSO);
        out.extend_from_slice(&self.wanted);
    }
    fn keys(&self) -> Keys {
        let song = if self.today.shown.song().is_some() { Keys::SELECT } else { Keys(0) };
        let carry = matches!(self.does, Does::Carry { .. } | Does::Up(_));
        let all = Keys::A | Keys::X | Keys::Y | Keys::LEFT | Keys::RIGHT | Keys::UP | Keys::DOWN | song;
        if carry {
            all | Keys::B
        } else {
            all
        }
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>) {
        let first = self.things.is_empty();
        if first {
            self.furnish(m.model.kept(KEPT));
            self.pile.begin(&self.things, out);
        }
        if core::mem::take(&mut self.fresh) {
            // whatever is held when the drawer opens has been pressed for something else
            self.hand = Hand::default();
            if i.any() {
                self.hand.ignore(i.now);
            }
        }
        self.hand.step(i);
        self.model = m.model.status().model;
        let date = m.model.status().date;
        self.day = (date.day, date.weekday() == m.model.words().tongue.rest()[0]);
        let mut moves = first;
        moves |= self.today.step(m, date, out);
        // what lay here last time comes down before it is compared with the card
        let coming = |t: &Lying| t.comes && matches!(t.id, Id::Made(id) if self.pile.note(id).is_some());
        let coming = self.things.iter().any(coming);
        if let Some(months) = self.today.months.take_if(|_| !coming) {
            self.pile.look(months, out);
        }
        if self.pile.thrown() {
            self.today.again(0, page::BIN);
        }
        match self.pile.step(out) {
            Some(Ok(others)) => {
                if others {
                    self.arrange();
                    moves = true;
                }
                let made_there = |n: &&Note| Some(made::page_of(n)) == self.opened;
                self.pile.notes.iter().filter(made_there).for_each(|n| self.small.again(&n.path()));
            }
            None => {}
            // the card is out or busy
            Some(Err(_)) => self.today.again(3000, page::BIN),
        }
        // what lies above comes before what lies in the next compartment
        if !self.today.waits() || self.push.at > ROOMS[0] - 160.0 {
            let made = self.things.iter().filter_map(|t| match t.id {
                Id::Made(id) => self.pile.note(id),
                Id::Thing(_) => None,
            });
            self.small.want(made, out);
        }
        moves |= self.small.step();

        moves |= self.pen(m, i, out);
        let (by_keys, open) = self.buttons(m, i, out);
        if open.is_some() {
            return (true, open);
        }
        let pad = if matches!(self.does, Does::Nothing) { i.pad.0 } else { 0.0 };
        let still = matches!(self.does, Does::Up(_) | Does::Out(_));
        let slides = !still && self.push.step(m.dt, pad);
        if !slides && (self.push.at - self.stood).abs() > 20.0 {
            self.keep(out);
        }
        moves |= slides;
        let (by_itself, up) = self.moves(m, i, out);
        (moves | by_keys | by_itself, up)
    }
    fn held(&self, lower: bool) -> Option<Held> {
        let t = self.in_hand()?;
        let (l, origin) = self.solid(t.id)?;
        let w = self.on_its_way(&self.eye(), lower as usize, t);
        let w = Way { at: (w.at.0, w.at.1 - 5.0 * w.rise), size: w.size * (1.0 + 0.06 * w.rise), ..w };
        let (wide, high) = l.looks[0].size();
        Some(Held {
            at: w.spot(origin),
            cm: l.cm * w.size,
            turn: w.turn + l.turn,
            size: (wide * w.size, high * w.size),
        })
    }
    fn lend(&mut self, on: bool) {
        if on {
            self.lent = self.in_hand().map(|t| t.id);
        } else if let Some(id) = self.lent.take() {
            // it was put back meanwhile, and falls from where it is seen
            if let Some(t) = self.things.iter_mut().find(|t| t.id == id && !matches!(self.does, Does::Out(_))) {
                t.up = BACK;
            }
        }
    }
    fn picture(&mut self, m: &Moment, l: &mut List, t: &mut Type, lower: bool, much: f32) {
        self.read(m, t);
        let mut page = core::mem::take(&mut self.page);
        page.clear(Rgba::BLACK);
        if let Some(thing) = self.in_hand() {
            self.paint(&mut Pen::new(m, &mut page, t), thing, self.on_its_way(&self.eye(), lower as usize, thing));
        }
        l.lay(&page, much);
        self.page = page;
    }
    fn waits(&mut self, m: &Moment) {
        let Does::Out(Some(id)) = self.does else { return };
        if let Some(t) = self.things.iter_mut().find(|t| t.id == id) {
            kit::toward(&mut t.up, 1.0, m.dt, UP);
        }
        kit::toward(&mut self.back, 1.0, m.dt, UP);
        self.waits += m.dt;
        let (s, _) = ft_draw::mat::sin_cos(self.waits * BREATHS * core::f32::consts::TAU);
        self.breath = BREATH * s;
    }
    fn knock(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, down: bool) {
        if let Some(id) = self.in_hand().map(|t| t.id) {
            // in the middle of the screen, wherever it came from
            let (s, loud) = if down { (Sound::Lay, 1.0) } else { (Sound::Take, 0.6) };
            self.noise.make(m, i, out, s, id, loud, 0.0);
        }
    }
    fn put(&mut self, number: u8) {
        let id = match self.does {
            Does::Out(id) => id,
            // nobody took it out here: it was opened by another way
            _ => Some(Id::Thing(number)),
        };
        self.does = Does::Nothing;
        self.back = 1.0;
        if let Some(t) = self.things.iter_mut().find(|t| Some(t.id) == id && self.lent.is_none()) {
            t.up = 1.0;
        }
        self.fresh = true;
        self.wanted.clear();
        // what was changed there is being written at this moment, and a slow card may take longer than usual
        self.today.again(300, number);
        self.today.once_more(number);
        self.opened = Some(number);
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.read(m, t);
        let e = self.eye();
        let p = &mut Pen::new(m, l, t);
        self.today.draw(p);
        if e.dark > 0.0 {
            p.l.rect(Rect::new(-8.0, 0.0, 416.0, 240.0), Rgba::hex(0x140C08).fade(e.dark * 0.6), 0.0);
        }
        self.fly(p, &e, 0);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.read(m, t);
        let e = self.eye();
        l.clear(Rgba::hex(0x1E1410));
        self.wood(l, &e, pics::FLOOR);
        let p = &mut Pen::new(m, l, t);
        let carried = |t: &Lying| matches!(self.does, Does::Carry { id, .. } if id == t.id);
        let there = |t: &&Lying| !t.comes && t.up == 0.0 && !carried(t) && (t.at.0 - e.pan).abs() < 260.0;
        // the chosen one is pulled out from under the others, higher than the walls
        let (up, rest): (Vec<&Lying>, Vec<&Lying>) =
            self.things.iter().filter(there).partition(|t| Some(t.id) == self.chosen);
        for t in rest {
            self.paint(p, t, Drawer::way(t, &e));
        }
        if let Some((n, at, t)) = &self.falls {
            let tin = self.find(Id::Thing(page::BIN)).map_or(*at, |t| (t.at.0 - 4.0, t.at.1 + 8.0));
            let to = (at.0 + (tin.0 - at.0) * t, at.1 + (tin.1 - at.1) * t);
            made::lay(p, n, &self.small, Way { at: e.spot(to), turn: 0.6 * t, size: 1.0 - 0.75 * t, rise: 0.0 });
        }
        self.wood(p.l, &e, pics::WALLS);
        up.into_iter().for_each(|t| self.paint(p, t, Drawer::way(t, &e)));
        if e.dark > 0.0 {
            p.l.rect(Rect::new(0.0, 0.0, 320.0, 240.0), Rgba::hex(0x140C08).fade(e.dark), 0.0);
        }
    }
    fn over(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let e = self.eye();
        let p = &mut Pen::new(m, l, t);
        if let Does::Carry { id, .. } = self.does {
            if let Some(t) = self.find(id) {
                self.paint(p, t, Drawer::way(t, &e));
            }
        }
        self.fly(p, &e, 1);
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.small.uploads(out);
        self.today.shown.uploads(out);
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        out.extend(self.today.shown.cover(m));
    }
}

/// How the drawer is looked at: the point of the floor in the middle of the screen, how near it is, how much darker
struct Eye {
    pan: f32,
    near: f32,
    dark: f32,
}
impl Eye {
    /// A point of the floor on the lower screen
    fn spot(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (160.0 + (x - self.pan) * self.near, 120.0 + (y + TOP - 120.0) * self.near)
    }
    fn camera(&self) -> Camera {
        // what stands higher is seen a little from the hand's side, like the things in the pictures
        const LEAN: f32 = 0.12;
        let middle = (120.0 - TOP - HIGH / 2.0) / CM;
        let lean = Mat([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, LEAN, 0.0], [0.0, 0.0, 1.0, 0.0]]);
        let view = Mat::moved(-self.pan / CM, middle, -FAR / self.near) * lean;
        Camera { view, fov: 2.0 * libm::atanf(120.0 / (FAR * CM)), near: 4.0, far: 90.0, glass: FAR, eyes: 0.0 }
    }
}
/// How far something reaches from its middle: to the left and up (less than 0), to the right and down
type Reach = [f32; 4];
#[derive(Clone, Copy)]
enum Outline {
    /// Convex and clockwise, from the middle
    Round(&'static [(i8, i8)]),
    /// Half its width, half its height
    Leaf(f32, f32),
}
/// A thing as it lies, ready to be asked at many points
struct Shape {
    at: (f32, f32),
    sin_cos: (f32, f32),
    outline: Outline,
    reach: Reach,
    /// Square of the way from its middle that nowhere leads out of it
    deep: f32,
}
impl Shape {
    fn new(at: (f32, f32), turn: f32, outline: Outline) -> Shape {
        let (s, c) = ft_draw::mat::sin_cos(turn);
        let reach = match outline {
            Outline::Leaf(w, h) => {
                let (x, y) = (w * c + h * s.abs(), w * s.abs() + h * c);
                [-x, -y, x, y]
            }
            Outline::Round(all) => all.iter().fold([0.0f32; 4], |r, &(x, y)| {
                let (x, y) = (x as f32, y as f32);
                let (x, y) = (x * c - y * s, x * s + y * c);
                [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)]
            }),
        };
        let deep = match outline {
            Outline::Leaf(w, h) => w.min(h) * w.min(h),
            Outline::Round(all) => edges(all)
                .map(|(a, (dx, dy))| {
                    let side = (a.1 * dx - a.0 * dy).min(0.0);
                    side * side / (dx * dx + dy * dy)
                })
                .fold(f32::MAX, f32::min),
        };
        Shape { at, sin_cos: (s, c), outline, reach, deep }
    }
    fn whole(&self) -> Reach {
        let ([l, t, r, b], (x, y)) = (self.reach, self.at);
        [x + l, y + t, x + r, y + b]
    }
    fn meets(&self, o: &Reach) -> bool {
        let [l, t, r, b] = self.whole();
        l < o[2] && r > o[0] && t < o[3] && b > o[1]
    }
    fn has(&self, p: (f32, f32)) -> bool {
        let (x, y) = (p.0 - self.at.0, p.1 - self.at.1);
        let [l, t, r, b] = self.reach;
        if x < l || x > r || y < t || y > b {
            return false;
        }
        if x * x + y * y <= self.deep {
            return true;
        }
        let (s, c) = self.sin_cos;
        let (x, y) = (x * c + y * s, y * c - x * s);
        match self.outline {
            Outline::Leaf(w, h) => x.abs() <= w && y.abs() <= h,
            Outline::Round(all) => inside(all, (x, y)),
        }
    }
}
/// The middles of the coarse squares it lies on
fn grid(s: &Shape) -> impl Iterator<Item = (f32, f32)> + '_ {
    let ([l, t, r, b], (x, y)) = (s.reach, s.at);
    let rows = ((y + t) / GRID).max(0.0) as i32..=((y + b) / GRID) as i32;
    let row = move |k: i32| {
        let across = libm::ceilf(l / GRID) as i32..=(r / GRID) as i32;
        across.map(move |i| (x + i as f32 * GRID, (k as f32 + 0.5) * GRID))
    };
    rows.flat_map(row).filter(|p| p.1 < HIGH && s.has(*p))
}
/// The nearest place where something may lie: wholly on one of the floors, not in the wood around them
fn on_floor(at: (f32, f32), [l, t, r, b]: Reach) -> (f32, f32) {
    let mut from = 0.0;
    let mut best = (f32::MAX, at.0);
    for wide in ROOMS {
        let x = at.0.min(from + wide - r).max(from - l);
        if (x - at.0).abs() < best.0 {
            best = ((x - at.0).abs(), x);
        }
        from += wide + WALL;
    }
    (best.1, at.1.min(HIGH - b).max(-t))
}
/// The way down: it leaves the hand slowly and comes to rest softly.
fn falling(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
/// When a thing on its way up (`kit::ease`) has done so much of it
fn rising(k: f32) -> f32 {
    1.0 - libm::cbrtf(1.0 - k)
}
/// When a thing on its way down (`falling`) is there
fn dropping(k: f32) -> f32 {
    0.5 - libm::sinf(libm::asinf((1.0 - 2.0 * k).clamp(-1.0, 1.0)) / 3.0)
}
fn lies(number: u8) -> Option<&'static Lies> {
    THINGS.iter().find(|t| t.number == number).map(|t| t.lies)
}
/// In a convex outline that goes clockwise on the screen
fn inside(outline: &[(i8, i8)], (x, y): (f32, f32)) -> bool {
    edges(outline).all(|((ax, ay), (dx, dy))| dx * (y - ay) >= dy * (x - ax))
}
/// Where the edges of an outline begin, and the ways along them
fn edges(outline: &[(i8, i8)]) -> impl Iterator<Item = ((f32, f32), (f32, f32))> + '_ {
    let mut a = outline.last().map_or((0.0, 0.0), |p| (p.0 as f32, p.1 as f32));
    outline.iter().map(move |p| {
        let b = (p.0 as f32, p.1 as f32);
        let from = core::mem::replace(&mut a, b);
        (from, (b.0 - from.0, b.1 - from.1))
    })
}

/// How places are written down: a version, where the drawer stands, then for each thing, the lowest first, what it is, x, y, how
/// it is turned
const VERSION: u8 = 1;
const STANDS: u8 = 2;
fn written(things: &[Lying], at: f32) -> Vec<u8> {
    let mut b = Vec::with_capacity(4 + things.len() * 10);
    b.extend_from_slice(&[VERSION, STANDS]);
    b.extend_from_slice(&(libm::roundf(at) as i16).to_le_bytes());
    for t in things.iter().filter(|t| !t.lost) {
        match t.id {
            Id::Thing(n) => b.extend_from_slice(&[0, n]),
            Id::Made(n) => {
                b.push(1);
                b.extend_from_slice(&n.to_le_bytes());
            }
        }
        b.extend_from_slice(&(libm::roundf(t.at.0) as i16).to_le_bytes());
        b.extend_from_slice(&[libm::roundf(t.at.1) as u8, libm::roundf(t.turn * 400.0) as i8 as u8]);
    }
    // more than that is not kept for a page
    b.truncate(1024);
    b
}
fn stood(b: &[u8]) -> Option<f32> {
    let [VERSION, STANDS, x0, x1, ..] = *b else { return None };
    Some((i16::from_le_bytes([x0, x1]) as f32).clamp(push::FIRST, push::LAST))
}
/// Whatever is in there: broken bytes end the list, and nothing lies outside.
fn places(b: &[u8]) -> impl Iterator<Item = Lying> + '_ {
    let mut b = match b {
        [VERSION, STANDS, _, _, things @ ..] | [VERSION, things @ ..] => things,
        _ => &[],
    };
    core::iter::from_fn(move || {
        let (id, rest) = match *b {
            [0, n, ref rest @ ..] => (Id::Thing(n), rest),
            [1, a, b, c, d, ref rest @ ..] => (Id::Made(u32::from_le_bytes([a, b, c, d])), rest),
            _ => return None,
        };
        let [x0, x1, y, turn, ref rest @ ..] = *rest else { return None };
        b = rest;
        let at = (i16::from_le_bytes([x0, x1]) as f32, y as f32);
        Some(Lying::new(id, at, (turn as i8 as f32 / 400.0).clamp(-ASKEW, ASKEW)))
    })
}
