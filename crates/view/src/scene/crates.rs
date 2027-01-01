// SPDX-License-Identifier: MIT
//! Choosing an album: records in boxes, flipped with the circle pad. The boxes, the room and the labels come from the theme.
//!
//! # How it moves
//!
//! The hand stands at a whole number: the record that is up. Wishes only move the place it wants to go to (`aim`), and the hand
//! follows from record to record, one at a time, faster the further it is. Each record has three springs, forwards, up and lean,
//! which pull it to the place it has as seen from the hand; so several can be on their way at once, and wherever they come from
//! they end in the same place. At rest nothing of the way is left: every record is put exactly where it belongs.
//!
//! A long way is not run through. The hand flips through the records that are in sight, then through those just before the goal;
//! what lies between is left out. That is why places have numbers of their own (`v`) which run on, whatever album stands there.
//! The row of boxes does the same.
//!
//! # For the themes: how to build a box
//!
//! Units: the side of a sleeve is 1. The origin is the middle of the floor of the box, x to the right, y up, z towards the eye,
//! which looks down a little (about 23 degrees) from the front. Outer size: 1.22 wide (x -0.61 to 0.61), z from -1.05 to 0.79; the
//! front board 0.50 high, the back board up to 0.80, the sides 0.50 or rising towards the back. Keep free for the records:
//! x -0.55 to 0.55, z -0.98 to 0.72, everything above y 0.02. Boxes stand 1.40 apart and move sideways only, so all sides but the
//! underneath are seen. Closed boards with thickness, at most 200 triangles, one texture, lit by `Look::PAINTED`. Work the shade
//! of the inside into the corner colours: it is dark down there.
use super::Moment;
use crate::{
    art::crates as art,
    model::{Cover, Model, Shelf},
};
use alloc::{
    format,
    string::{String, ToString},
    vec::Vec,
};
use ft_draw::{Align, Blend, Camera, Font, List, Look, Mat, Nine, Rect, Rgba, Sprite, Tex, Type};
use ft_text::turn;

/// What a theme gives the boxes to look like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dress {
    /// The room behind and the ground. Middle on middle; 412x240 or more, because the eyes see past its sides
    pub room: Sprite,
    /// How far behind the glass the wall lies, 8 to 12
    pub room_z: f32,
    /// Where on the screen the wall ends and the ground begins (y): from there it comes forward. 240: no ground
    pub ground: f32,
    /// Mesh of one box, open at the top, and its texture
    pub crate_mesh: Tex,
    pub crate_tex: Tex,
    /// The mesh has a glass part, which is drawn over the records. What is seen through it has to be closed: the room is not
    /// painted behind a box
    pub crate_glass: bool,
    /// Paper of a sleeve that has no colours of its own
    pub edge: Rgba,
    /// A soft round spot, dark in the middle: the shadow under a box is made of it
    pub shadow: Sprite,
    /// The label with the name of the album; the small ones with the range of letters of the boxes beside it
    pub label: Nine,
    pub tag: Nine,
    pub ink: Rgba,
    pub note: Rgba,
    pub rule: Rgba,
}

/// From one box to the next
const PITCH: f32 = 1.40;
/// Records in sight behind the hand, and in front of it
const BACK: i32 = 7;
const FRONT: i32 = 4;
/// Records with springs reach a little further, so that all come and go out of sight.
const FAR_BACK: i32 = BACK + 2;
const FAR_FRONT: i32 = FRONT + 3;
/// Places in the row of records with springs; more than `FAR_BACK + FAR_FRONT + 1`
const RING: usize = 32;
/// A place in the row of boxes that is never reached
const NOWHERE: i32 = i32::MIN / 2;
/// How far the record that is up is pulled out
const LIFT: f32 = 0.16;
/// Where records stand by their distance from the hand, from `-FRONT` to `BACK`: forwards, up, lean towards the eye
const PLACES: [[f32; 3]; (FRONT + BACK + 1) as usize] = [
    [0.22, -0.42, 0.50],
    [0.20, -0.33, 0.54],
    [0.17, -0.22, 0.58],
    [0.12, -0.13, 0.60],
    [-0.03, 0.00, -0.11],
    [-0.23, 0.00, -0.17],
    [-0.34, 0.00, -0.17],
    [-0.45, 0.00, -0.17],
    [-0.55, 0.00, -0.17],
    [-0.65, 0.00, -0.17],
    [-0.74, 0.00, -0.17],
    [-0.79, -0.05, -0.17],
];
/// The eye: how far it looks down, how far away it is, the height it looks at
const DOWN: f32 = 0.48;
// Leave a clear sight line between the status bar and the top edge of the lifted sleeve.
const AWAY: f32 = 5.76;
const HEIGHT: f32 = 0.745;
const FOV: f32 = 0.3578;
/// Light from the front, a little from the left above, so that a cover looks like its picture. Paper does not shine.
const PAPER: Look = Look {
    around: [0.54, 0.50, 0.46],
    key: [-0.35, 0.42, 0.84],
    key_rgb: [0.73, 0.79, 0.86],
    fill_rgb: [0.0; 3],
    shine: 0.0,
    mirror: 0.0,
    ..Look::PAINTED
};
/// Below this the pad is at rest; below the second it is barely pushed: one record, however long
const PUSHED: f32 = 0.18;
const HELD: f32 = 0.42;

/// A value that swings to its goal
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spring {
    at: f32,
    speed: f32,
}
impl Spring {
    fn still(at: f32) -> Spring {
        Spring { at, speed: 0.0 }
    }
    /// `pull`: how fast (rad/s), `hold`: 1 without swinging over
    fn step(&mut self, to: f32, pull: f32, hold: f32, h: f32) {
        self.speed += (pull * (to - self.at) - 2.0 * hold * self.speed) * pull * h;
        self.at += self.speed * h;
    }
    /// Less than a tenth of a point of the screen is left: it is there
    fn settle(&mut self, to: f32) -> bool {
        let there = (self.at - to).abs() < 0.0008 && self.speed.abs() < 0.02;
        if there {
            *self = Spring::still(to);
        }
        there
    }
}
/// Forwards, up, lean
type Pose = [f32; 3];
const PULL: [(f32, f32); 3] = [(27.0, 1.0), (27.0, 1.0), (28.0, 0.72)];

#[derive(Clone, Copy, Debug, Default)]
struct Record {
    /// Its place in the row of records, the album there (perhaps none has this number), and the place of its box
    v: i32,
    album: i32,
    row: i32,
    used: bool,
    s: [Spring; 3],
}
/// What stands in the picture, from the back to the front
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    album: u32,
    /// Middle of its box
    x: f32,
    pose: Pose,
    cover: Option<Tex>,
    /// How much of the cover has come over the paper
    shown: f32,
    /// Its colours without a cover, if they are known
    paper: Option<[Rgba; 2]>,
    /// How much of them has come over the plain paper that was seen before they were known
    warm: f32,
}
/// The boxes and where the hand is in them. One for the whole app; it outlives a change of the theme.
pub struct Crates {
    /// Albums there are
    count: i32,
    /// Position in Albums. Previewing a row in another list never changes this bookmark.
    chosen: i32,
    /// Physical target of the hand, and its place
    album: i32,
    aim: i32,
    /// The place the hand has reached, and the time until it can flip the next one
    hand: i32,
    wait: f32,
    /// Everything is in its place.
    calm: bool,
    ring: [Record; RING],
    /// The row of boxes: where it is, where it wants to be, which box stands at a place
    row: Spring,
    row_aim: i32,
    boxes: [(i32, i32); 8],
    /// Which way the pad is held, for how long, parts of a record still to go
    way: i32,
    held: f32,
    due: f32,
    /// It is held, and the records run
    runs: bool,
    seen: Vec<Seen>,
    next: Vec<Seen>,
    /// The record of the other lists
    one: One,
    label: Label,
}
impl Crates {
    pub fn new() -> Self {
        Crates {
            count: 0,
            chosen: 0,
            album: 0,
            aim: 0,
            hand: 0,
            wait: 0.0,
            calm: true,
            ring: [Record::default(); RING],
            row: Spring::default(),
            row_aim: 0,
            boxes: [(NOWHERE, 0); 8],
            way: 0,
            held: 0.0,
            due: 0.0,
            runs: false,
            seen: Vec::new(),
            next: Vec::new(),
            one: One::default(),
            label: Label::default(),
        }
    }
    /// The hand: -1 to 1 from the circle pad. Barely pushed is one record, held grows faster, let go settles on the nearest.
    pub fn push(&mut self, x: f32, m: &Moment) {
        let size = x.abs();
        let way = match () {
            _ if size > PUSHED || size > PUSHED * 0.6 && self.way as f32 * x > 0.0 => 1 - 2 * (x < 0.0) as i32,
            _ => 0,
        };
        self.runs = false;
        if way != self.way {
            (self.way, self.held, self.due) = (way, 0.0, 0.0);
            self.step_by(way);
        } else if size > HELD && self.more(way) {
            self.held += m.dt;
            // 3 a second at first, 25 after a second and a half, less when the pad is not pushed all the way
            let t = self.held - 0.3;
            if t > 0.0 {
                self.runs = true;
                let most = 3.0 + 22.0 * ((size - HELD) / (0.9 - HELD)).min(1.0);
                self.due += (3.0 * libm::expf(t * 1.6)).min(most) * m.dt;
                let n = self.due as i32;
                self.due -= n as f32;
                self.step_by(way * n);
            }
        }
    }
    /// There is a record on this side of the one that is up.
    pub fn more(&self, way: i32) -> bool {
        (0..self.count).contains(&(self.chosen + way))
    }
    /// Exactly one record further or back
    pub fn step_by(&mut self, n: i32) {
        let to = (self.chosen + n).clamp(0, (self.count - 1).max(0));
        if n != 0 && to == self.chosen && self.count > 0 && !self.one.there {
            // the end: it only gives a little
            let r = &mut self.ring[slot(self.aim)];
            if r.used && self.hand == self.aim && r.s[2] == Spring::still(r.s[2].at) {
                r.s[2].speed = -1.6 * n.signum() as f32;
                self.calm = false;
            }
        }
        self.go(to as u32);
    }
    /// Flies there, past all others (letters strip, "go to the album")
    pub fn go(&mut self, album: u32) {
        let to = (album.min(i32::MAX as u32) as i32).min(self.count - 1);
        if self.count <= 0 {
            // before the first look at the model
            return self.put(album);
        }
        self.chosen = to;
        if !self.one.there {
            self.target(to);
        }
    }
    /// Aim at one real record, even if the list skipped most of the library.
    fn target(&mut self, to: i32) {
        if to == self.album {
            return;
        }
        self.calm = false;
        let b = self.box_of(to);
        let near = [self.row_aim + b - self.box_of(self.album)];
        self.row_aim = near.into_iter().find(|&r| self.boxes_fit(r, b)).unwrap_or_else(|| {
            let here = self.row.at;
            if to > self.album {
                libm::ceilf(here) as i32 + 3
            } else {
                libm::floorf(here) as i32 - 3
            }
        });
        let under = &self.ring[slot(self.hand)];
        let near = [self.aim + to - self.album, self.hand + to - under.album];
        self.aim = near.into_iter().find(|&a| self.fits(a, to)).unwrap_or(if to > self.album {
            // the records in sight, then those that lie in front of the goal
            self.hand + FAR_BACK + FRONT + 1
        } else {
            self.hand - FAR_FRONT - BACK - 1
        });
        self.album = to;
    }
    /// Stands there at once, without a way: after the start, and when the library was built anew and albums have new numbers
    pub fn put(&mut self, album: u32) {
        self.chosen = album.min(i32::MAX as u32) as i32;
        self.album = self.chosen;
        // the next step looks at the model afresh
        self.count = -1;
    }
    /// If the goal has the place `aim`, all records in sight stand where they belong, and it is not too far to run there.
    fn fits(&self, aim: i32, album: i32) -> bool {
        (aim - self.hand).abs() <= 18
            && self
                .ring
                .iter()
                .all(|r| !r.used || !(aim - FRONT..=aim + BACK).contains(&r.v) || r.album == album + r.v - aim)
    }
    fn boxes_fit(&self, aim: i32, b: i32) -> bool {
        (aim as f32 - self.row.at).abs() < 3.5
            && self.boxes.iter().all(|&(row, n)| (row - aim).abs() > 1 || n == b + row - aim)
    }
    /// Something else is on the upper screen. When the boxes are seen again all is in its place, without a way there.
    pub fn hidden(&mut self) {
        if (!self.calm || self.album != self.chosen) && self.count > 0 {
            self.album = self.chosen;
            self.rest();
        }
        self.one.there = false;
        self.label.there = false;
    }
    /// The record in front, the one the lower screen shows
    pub fn front(&self) -> u32 {
        self.chosen as u32
    }

    /// How many albums share a box: what is in sight, and more in large collections, so that there are not hundreds of boxes
    fn box_count(&self) -> i32 {
        let size = 10 + self.count / 50;
        ((self.count + size - 1) / size).max(1)
    }
    fn box_of(&self, album: i32) -> i32 {
        let count = self.count.max(1);
        ((album.clamp(0, count - 1) + 1) * self.box_count() - 1) / count
    }
    /// First and last album of a box
    fn range(&self, b: i32) -> (i32, i32) {
        let n = self.box_count();
        let start = |b: i32| b * self.count / n;
        (start(b), start(b + 1) - 1)
    }
    /// The box at a place of the row
    fn box_at(&self, row: i32) -> i32 {
        let (r, b) = self.boxes[(row & 7) as usize];
        if r == row {
            b
        } else {
            self.box_of(self.album) + row - self.row_aim
        }
    }
    /// What is seen of a box: the first and the last album, and between them the one that the hand is at. In the boxes beside,
    /// that is the third from the side where the hand went out or will come in.
    fn shown(&self, row: i32) -> (i32, i32, i32) {
        let (mut first, mut last) = self.range(self.box_at(row));
        let under = &self.ring[slot(self.hand)];
        if row == under.row {
            return (first, under.album, last);
        }
        if row == self.row_aim && under.album + self.aim - self.hand != self.album {
            // it comes in where the records before the goal begin
            (first, last) = (first.max(self.album - FRONT), last.min(self.album + BACK));
        }
        (first, if row < under.row { (last - 2).max(first) } else { (first + 2).min(last) }, last)
    }
    /// The row that the hand is in
    fn here(&self) -> i32 {
        self.ring[slot(self.hand)].row
    }
    /// Where a record belongs
    fn goal(&self, v: i32, album: i32, row: i32) -> Pose {
        let here = row == self.here();
        let k = if here { v - self.hand } else { album - self.shown(row).1 };
        let mut p = PLACES[(k.clamp(-FRONT, BACK) + FRONT) as usize];
        if k != 0 || !here {
            p[2] += chance(album, 0) * 0.035;
        } else if album > self.range(self.box_of(album)).0 {
            // the ones before it hide that its lower edge hangs in the air; the first of a box has none
            p[1] = LIFT;
        }
        p
    }
    /// Gives a place its album and lets the record stand where it belongs.
    fn fill(&mut self, v: i32) {
        let album = self.album + v - self.aim;
        let row = self.row_aim + self.box_of(album) - self.box_of(self.album);
        // first where it stands: the record under the hand says which box the hand is in
        self.ring[slot(v)] = Record { v, album, row, used: true, ..Record::default() };
        self.ring[slot(v)].s = self.goal(v, album, row).map(Spring::still);
    }
    /// All records in reach of the hand get springs, the others lose them.
    fn reach(&mut self) {
        for v in self.hand - FAR_FRONT..=self.hand + FAR_BACK {
            if !self.ring[slot(v)].used || self.ring[slot(v)].v != v {
                self.fill(v);
            }
        }
        let hand = self.hand;
        for r in &mut self.ring {
            r.used &= (hand - FAR_FRONT..=hand + FAR_BACK).contains(&r.v);
        }
    }
    /// Everything exactly in its place, whatever the way there was. Also after the shelf has changed.
    fn rest(&mut self) {
        self.album = self.album.clamp(0, (self.count - 1).max(0));
        (self.aim, self.hand, self.wait, self.calm) = (self.album, self.album, 0.0, true);
        self.row_aim = self.box_of(self.album);
        self.row = Spring::still(self.row_aim as f32);
        self.boxes = [(NOWHERE, 0); 8];
        self.ring = [Record::default(); RING];
        self.fill(self.hand);
        self.reach();
    }

    /// A new index invalidates both the physical positions and the old cover fades.
    fn sync(&mut self, m: &Moment) -> bool {
        let count = m.model.rows(Shelf::Albums).min(1 << 20) as i32;
        if count == self.count {
            return false;
        }
        self.count = count;
        self.chosen = self.chosen.clamp(0, (count - 1).max(0));
        self.seen.clear();
        true
    }
    /// How many records went by in this step (for the sound), and whether the picture is another one than before
    pub fn step(&mut self, m: &Moment) -> (u32, bool) {
        if self.sync(m) || self.one.there {
            self.album = self.chosen;
            self.rest();
            self.one.there = false;
        }
        self.advance(m, None)
    }
    fn advance(&mut self, m: &Moment, track: Option<Tex>) -> (u32, bool) {
        let dt = pace(m);
        let was = self.calm;
        let mut flips = 0;
        if !was {
            // Lists can jump many boxes per key repeat. Keep the motion bounded and
            // let the actual frame time drive the cover fade independently.
            let travel = if self.one.there { (dt * 2.0).min(0.1) } else { dt };
            flips = self.flip(travel);
            if self.swing(travel) {
                self.rest();
            }
        }
        self.look_round(m.model, dt, track);
        (flips, !was || self.seen != self.next)
    }
    /// The hand goes on to the next record as soon as it can.
    fn flip(&mut self, dt: f32) -> u32 {
        let mut n = 0;
        self.wait -= dt;
        while self.hand != self.aim && self.wait <= 0.0 {
            self.hand += (self.aim - self.hand).signum();
            self.wait += match (self.aim - self.hand).abs() {
                0 | 1 => 0.034,
                2 => 0.026,
                3 => 0.020,
                _ => 0.014,
            };
            self.reach();
            n += 1;
        }
        self.wait = self.wait.max(0.0);
        n
    }
    /// All springs. True: everything is in its place.
    fn swing(&mut self, dt: f32) -> bool {
        let steps = libm::ceilf(dt * 240.0);
        let h = dt / steps.max(1.0);
        let mut still = self.hand == self.aim;
        for i in 0..RING {
            let r = self.ring[i];
            if !r.used {
                continue;
            }
            let to = self.goal(r.v, r.album, r.row);
            if r.s == to.map(Spring::still) {
                continue;
            }
            let r = &mut self.ring[i];
            for (s, (to, (pull, hold))) in r.s.iter_mut().zip(to.into_iter().zip(PULL)) {
                for _ in 0..steps as u32 {
                    s.step(to, pull, hold, h);
                }
                still &= s.settle(to);
            }
        }
        for _ in 0..steps as u32 {
            self.row.step(self.row_aim as f32, 21.0, 1.0, h);
        }
        still & self.row.settle(self.row_aim as f32)
    }
    /// Makes the list of what stands in the picture.
    fn look_round(&mut self, model: &dyn Model, dt: f32, track: Option<Tex>) {
        let middle = libm::roundf(self.row.at) as i32;
        // Keep the identity of boxes that are still in sight. A skipped run
        // can reuse an offscreen slot for a different neighbour of the target.
        let mut visible = [(NOWHERE, 0); 8];
        for row in middle - 2..=middle + 2 {
            if ((row as f32 - self.row.at) * PITCH).abs() < 2.42 {
                visible[(row & 7) as usize] = (row, self.box_at(row));
            }
        }
        self.boxes = visible;
        let mut next = core::mem::take(&mut self.next);
        next.clear();
        if self.count > 0 {
            for row in middle - 2..=middle + 2 {
                let x = (row as f32 - self.row.at) * PITCH;
                if x.abs() < 2.42 && (0..self.box_count()).contains(&self.box_at(row)) {
                    self.look_into(model, dt, row, x, track, &mut next);
                }
            }
        }
        self.next = core::mem::replace(&mut self.seen, next);
    }
    fn look_into(&self, model: &dyn Model, dt: f32, row: i32, x: f32, track: Option<Tex>, out: &mut Vec<Seen>) {
        let springs = || self.ring.iter().filter(|r| r.used && r.row == row);
        let (first, at, last) = self.shown(row);
        let shift = if row == self.here() { self.hand - at } else { springs().next().map_or(0, |r| r.v - r.album) };
        // On a long skip the springs can be thousands of records from the
        // visible pile. Only these two short intervals can contribute a pose.
        let (lo, hi) = (at + shift - FRONT, at + shift + BACK);
        let (start, end) = springs().fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r.v), b.max(r.v)));
        let back = start.max(hi + 1)..=end;
        let front = start..=end.min(lo - 1);
        for v in front.chain(lo..=hi).chain(back).rev() {
            let r = self.ring[slot(v)];
            let (album, pose) = if r.used && r.v == v && r.row == row {
                (r.album, r.s.map(|s| s.at))
            } else if (lo..=hi).contains(&v) && (first..=last).contains(&(v - shift)) {
                // no springs where the hand is not near
                (v - shift, self.goal(v, v - shift, row))
            } else {
                continue;
            };
            // both ends of the row are out of sight, at the back wall and below the edge in front
            if pose[0] < -0.785 || pose[1] < -0.40 {
                continue;
            }
            let Some(a) = model.album(album as u32) else { continue };
            let (cover, mut paper) = dressed(a.cover);
            let cover = if album == self.album { track.or(cover) } else { cover };
            let old = self.seen.iter().find(|s| s.album == album as u32);
            let shown = match (cover, old) {
                (None, _) => 0.0,
                (_, None) => 1.0,
                (_, Some(o)) => {
                    // it comes over the paper that was there
                    paper = o.paper;
                    (o.shown + dt / 0.15).min(1.0)
                }
            };
            let warm = match (paper, old) {
                (None, _) => 0.0,
                (_, Some(o)) if cover.is_some() || o.cover.is_none() => (o.warm + dt / 0.15).min(1.0),
                _ => 1.0,
            };
            out.push(Seen { album: album as u32, x, pose, cover, shown, paper, warm });
        }
    }

    /// Albums whose covers are or will soon be seen, the most urgent first
    pub fn wants(&self, out: &mut Vec<u32>) {
        let mut add = |a: i32| {
            if (0..self.count).contains(&a) && !out.contains(&(a as u32)) {
                out.push(a as u32);
            }
        };
        let a = self.album;
        add(a);
        for k in 1..=BACK {
            add(a + k);
            if k <= FRONT {
                add(a - k);
            }
        }
        let b = self.box_of(a);
        for b in [b - 1, b + 1] {
            let (first, last) = self.range(b);
            let at = if b < self.box_of(a) { (last - 2).max(first) } else { (first + 2).min(last) };
            for k in [0, -1, 1, -2, 2, -3, 3, 4, 5, 6] {
                if self.box_of(at + k) == b {
                    add(at + k);
                }
            }
        }
        for k in 1..=24 {
            add(a + k * self.way);
        }
    }

    /// After `step`. True as long as the label still moves and has to be drawn again.
    pub fn draw(&mut self, m: &Moment, d: &Dress, l: &mut List, t: &mut Type) -> bool {
        self.one.there = false;
        let words = m.model.words();
        self.display(m.model, "", d, l, t);
        let Some(a) = m.model.album(self.front()) else {
            // the lower screen says that there is none
            return false;
        };
        // a long name of an artist gives way to the year and the number of songs
        let mut end = words.songs(a.songs);
        if a.year > 0 {
            end = format!("{} · {end}", a.year);
        }
        if !a.artist.is_empty() {
            end = format!(" · {end}");
        }
        let b = self.box_of(self.album);
        let tags = [b - 1, b + 1].map(|b| {
            let (first, last) = self.range(b);
            (0..self.box_count()).contains(&b).then(|| [first, last].map(|a| letter(m.model, a)))
        });
        let still = !self.runs && (self.aim - self.hand).abs() < 2;
        self.label.draw(d, l, t, [a.name, a.artist, &end], tags, if still { pace(m) } else { -1.0 })
    }
    /// The boxes as they are, for a list with nothing in it. The lower screen says what is missing.
    pub fn draw_none(&mut self, m: &Moment, d: &Dress, l: &mut List, t: &mut Type) -> bool {
        let (_, moves) = self.step(m);
        (self.one.there, self.label.there) = (false, false);
        self.display(m.model, "", d, l, t);
        moves
    }
    /// One record half out of the box, for the other lists: of the chosen song's album, or, if that is `None`, a plain sleeve with
    /// the name on it. Moves by itself, `step` is not needed: true as long as it has to be drawn again.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_one(
        &mut self,
        m: &Moment,
        d: &Dress,
        album: Option<u32>,
        track: Option<Tex>,
        name: &str,
        note: &str,
        l: &mut List,
        t: &mut Type,
    ) -> bool {
        let rebuilt = self.sync(m);
        let fresh = rebuilt || !self.one.there;
        let album = album.filter(|&a| a < self.count as u32);
        if fresh {
            (self.way, self.held, self.due, self.runs) = (0, 0.0, 0.0, false);
            self.album = album.map_or(self.chosen, |a| a as i32);
            self.rest();
            self.seen.clear();
        } else if let Some(a) = album {
            self.target(a as i32);
        } else if !self.calm {
            // An unfiled sleeve has no destination. Give it a stationary box.
            self.rest();
        }
        self.one.there = true;
        let dt = pace(m);
        let (_, moves) = self.advance(m, album.and(track));
        let mut still = self.calm;
        let mut fading = false;
        if let Some(a) = album {
            // Keep the true pile, including the spring, depth and neighbours of
            // this record. A new track on the same album only updates its jacket.
            self.one.up = Up { album: a, seed: 0 };
            self.one.high = 1.0;
            if self.one.name != name {
                self.one.name.clear();
                self.one.name.push_str(name);
            }
            self.display(m.model, "", d, l, t);
        } else {
            // Only a row without an album needs a temporary sleeve. Restore
            // the real record before the next frame compares its cover state.
            let first = self.album == self.range(self.row_aim).0;
            let sleeve;
            (sleeve, still, fading) = self.one.plain(name, track, first, fresh, dt);
            let slot = self.seen.iter().position(|s| s.album == self.album as u32);
            let original = slot.map(|i| core::mem::replace(&mut self.seen[i], sleeve));
            if original.is_none() {
                self.seen.push(sleeve);
            }
            self.display(m.model, &self.one.name, d, l, t);
            if let (Some(i), Some(s)) = (slot, original) {
                self.seen[i] = s;
            } else {
                self.seen.pop();
            }
        }
        let label = self.label.draw(d, l, t, [name, note, ""], [None; 2], if still { dt } else { -1.0 });
        moves && !fresh || label || !still || fading
    }
    /// The name on the one record of `draw_one`
    #[cfg(test)]
    pub fn held(&self) -> &str {
        &self.one.name
    }
    /// Only the two boxes on each side of the nearest one can be in view.
    fn display(&self, model: &dyn Model, name: &str, d: &Dress, l: &mut List, t: &mut Type) {
        let middle = libm::roundf(self.row.at) as i32;
        let mut places = [0.0; 5];
        let mut n = 0;
        for row in middle - 2..=middle + 2 {
            let x = (row as f32 - self.row.at) * PITCH;
            if x.abs() < 2.42 && (0..self.box_count()).contains(&self.box_at(row)) {
                places[n] = x;
                n += 1;
            }
        }
        picture(model, &places[..n], &self.seen, name, d, l, t);
    }
}
impl Default for Crates {
    fn default() -> Self {
        Self::new()
    }
}

const NO_ALBUM: u32 = u32::MAX;
/// What `draw_one` shows: an album, or something by the sum of its name
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Up {
    album: u32,
    seed: u32,
}
#[derive(Clone, Debug, Default)]
struct One {
    up: Up,
    /// What is written on it when it is no album. It goes down with it
    name: String,
    /// 0 to 1: how far it has come out
    high: f32,
    /// As in `Seen`
    shown: f32,
    paper: Option<[Rgba; 2]>,
    /// It is on the screen
    there: bool,
}

impl One {
    fn plain(&mut self, name: &str, track: Option<Tex>, first: bool, fresh: bool, dt: f32) -> (Seen, bool, bool) {
        let wanted = Up { album: NO_ALBUM, seed: sum(name) };
        if fresh || self.up.album != NO_ALBUM {
            (self.up, self.high, self.shown, self.paper) = (wanted, 1.0, 1.0, None);
        }
        if self.up == wanted {
            self.high = (self.high + dt / 0.085).min(1.0);
        } else {
            self.high -= dt / 0.065;
            if self.high <= 0.0 {
                (self.up, self.high, self.shown, self.paper) = (wanted, 0.0, 1.0, None);
            }
        }
        if self.up == wanted && self.name != name {
            self.name.clear();
            self.name.push_str(name);
        }
        let cover = track.filter(|_| self.up == wanted);
        if cover.is_some() {
            self.shown = (self.shown + dt / 0.15).min(1.0);
        } else {
            (self.shown, self.paper) = (0.0, dressed(Cover::None { seed: self.up.seed }).1);
        }
        let still = self.up == wanted && self.high >= 1.0;
        let fading = cover.is_some() && self.shown < 1.0;
        let [z, _, lean] = PLACES[FRONT as usize];
        let top = if first { 0.0 } else { LIFT + 0.12 };
        let pose = [z, -0.45 + (top + 0.45) * self.high * (2.0 - self.high), lean];
        let sleeve = Seen { album: NO_ALBUM, x: 0.0, pose, cover, shown: self.shown, paper: self.paper, warm: 1.0 };
        (sleeve, still, fading)
    }
}
/// Seconds of this step; never less than none, and never something that is no number
fn pace(m: &Moment) -> f32 {
    if m.dt > 0.0 {
        m.dt.min(0.1)
    } else {
        0.0
    }
}
fn slot(v: i32) -> usize {
    v as usize & (RING - 1)
}
/// Always the same for the same album, -1 to 1: how a record stands a little askew. `n`: which of several
fn chance(album: i32, n: u32) -> f32 {
    let h = (album as u32).wrapping_mul(0x9E37_79B9).rotate_left(7 * n + 5).wrapping_mul(0x85EB_CA6B);
    (h >> 16) as f32 / 32768.0 - 1.0
}
fn sum(name: &str) -> u32 {
    name.bytes().fold(0x811C_9DC5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}
/// Papers and labels for albums that have no cover anywhere
const PAPERS: [[u32; 2]; 8] = [
    [0xE9DCC0, 0xC9503E],
    [0xC9A878, 0x3E6F74],
    [0x9DB4B0, 0xE3B24A],
    [0xE2B7A0, 0x7A4652],
    [0xB9BE95, 0xC9683E],
    [0xD9D3C4, 0x4E6E94],
    [0x8FA7BC, 0xF0DDB0],
    [0xE4C76E, 0x4F5B50],
];
pub fn papers(seed: u32) -> [Rgba; 2] {
    PAPERS[(seed >> 7) as usize % PAPERS.len()].map(Rgba::hex)
}
fn dressed(c: Cover) -> (Option<Tex>, Option<[Rgba; 2]>) {
    match c {
        Cover::Here(tex) => (Some(tex), None),
        Cover::Coming(c) => (None, c.map(|c| c.map(|[r, g, b]| Rgba([r, g, b, 255])))),
        Cover::None { seed } => (None, Some(papers(seed))),
    }
}
/// The letter a shelf lies under
fn letter(model: &dyn Model, album: i32) -> &'static str {
    let heads = model.heads(Shelf::Albums);
    let n = heads.partition_point(|h| h.row <= album as u32);
    n.checked_sub(1).map_or("", |n| heads[n].letter)
}

/// Where the eye is, as the picture chip and as flat drawing need it
fn camera() -> Camera {
    let view = Mat::moved(0.0, 0.0, -AWAY) * Mat::turn_x(DOWN) * Mat::moved(0.0, -HEIGHT, 0.0);
    Camera { view, fov: FOV, near: 2.0, far: 12.0, glass: 5.21, eyes: 0.27 }
}
/// A place in the room on the screen: x, y, and how far behind the glass
fn project(c: &Camera, p: [f32; 3]) -> (f32, f32, f32) {
    let q = c.view.point(p);
    let far = 1.0 / -q[2];
    // half the height of the screen, by the opening of the eye
    let f = 120.0 / 0.180_83;
    (200.0 + f * q[0] * far, 120.0 - f * q[1] * far, f * c.eyes * (1.0 / c.glass - far))
}
/// All of it, with boxes at these places. `name`: of the record that is no album
fn picture(model: &dyn Model, at: &[f32], seen: &[Seen], name: &str, d: &Dress, l: &mut List, t: &mut Type) {
    let c = camera();
    room(&c, d, at, l);
    for &x in at {
        shadow(&c, d, x, l);
    }
    l.camera(c);
    let boxes = |part: u8, l: &mut List| {
        l.look(&Look::PAINTED);
        for &x in at {
            l.mesh(d.crate_mesh, part, d.crate_tex, &Mat::moved(x, 0.0, 0.0), Rgba::WHITE);
        }
    };
    boxes(0, l);
    if !d.crate_glass {
        boxes(1, l);
    }
    records(&c, model, seen, name, d, l, t);
    if d.crate_glass {
        boxes(1, l);
    }
}
/// Wall and ground, leaving out what lies behind the boxes for both eyes.
fn room(c: &Camera, d: &Dress, boxes: &[f32], l: &mut List) {
    let (w, h) = d.room.size();
    let (left, top) = ((400.0 - w) / 2.0, (240.0 - h) / 2.0);
    let (right, low) = (left + w, top + h);
    let ground = d.ground.clamp(top, low);
    let depth = |y: f32| if y > ground { d.room_z * (low - y) / (low - ground) } else { d.room_z };
    let mut part = |x0: [f32; 2], x1: [f32; 2], y0: f32, y1: f32| {
        if (x1[0] <= x0[0] && x1[1] <= x0[1]) || y1 <= y0 {
            return;
        }
        let at = [(x0[0], y0), (x1[0], y0), (x0[1], y1), (x1[1], y1)];
        let s = d.room.scale as f32;
        let uv = at.map(|(x, y)| (d.room.x as f32 + (x - left) * s, d.room.y as f32 + (y - top) * s));
        l.quad(d.room.tex, Blend::Solid, at, uv, [Rgba::WHITE; 4], at.map(|(_, y)| depth(y)));
    };
    // A line inside either side board, from near the top of the back to the foot
    // of the front. Follow its slope as the boxes go past the edge of the room.
    let (far, high, back) = project(c, [1.0, 0.68, -1.0]);
    let (near, foot, front) = project(c, [1.0, 0.0, 0.74]);
    for (a, b) in [(top, high), (foot, low)] {
        part([left; 2], [right; 2], a, ground.min(b));
        part([left; 2], [right; 2], ground.max(a), b);
    }
    let joint = ground.clamp(high, foot);
    for (a, b) in [(high, joint), (joint, foot)] {
        if b <= a {
            continue;
        }
        let ends = [a, b].map(|y| {
            let k = (y - high) / (foot - high);
            let scale = far + (near - far) * k - 200.0;
            // Each eye moves the room and the box by a different amount.
            let margin = (depth(y) - (back + (front - back) * k)).abs() * 0.5 + 2.0;
            (scale, margin)
        });
        let edge = |x: f32, side: f32| {
            ends.map(|(scale, margin)| (200.0 + (x + side * 0.55) * scale - side * margin).clamp(left, right))
        };
        let mut from = [left; 2];
        for &x in boxes {
            part(from, edge(x, -1.0), a, b);
            from = edge(x, 1.0);
        }
        part(from, [right; 2], a, b);
    }
}
/// The shadow that a box throws on the ground, at its sides and in front
fn shadow(c: &Camera, d: &Dress, x: f32, l: &mut List) {
    const WIDE: f32 = 26.0;
    const DEEP: f32 = 14.0;
    let s = &d.shadow;
    let half = (s.w as f32 / 2.0, s.h as f32 / 2.0);
    let middle = (s.x as f32 + half.0, s.y as f32 + half.1);
    // a corner of the box and how far from it, 0 or 1 in both directions
    let mut part = |p: [([f32; 2], f32, f32); 4]| {
        let foot = p.map(|([x, z], ..)| project(c, [x, 0.0, z]));
        let at = core::array::from_fn(|i| (foot[i].0 + p[i].1 * WIDE, foot[i].1 + p[i].2 * DEEP));
        let uv = p.map(|(_, u, v)| (middle.0 + u * half.0, middle.1 + v * half.1));
        // it begins softly at the wall
        let dark = p.map(|([_, z], ..)| Rgba::WHITE.fade(if z < 0.0 { 0.12 } else { 0.5 }));
        l.quad(s.tex, Blend::Alpha, at, uv, dark, foot.map(|f| f.2));
    };
    let (back, front) = (-1.05, 0.79);
    for side in [-1.0, 1.0] {
        let (b, f) = ([x + side * 0.61, back], [x + side * 0.61, front]);
        part([(b, 0.0, 0.0), (b, side, 0.0), (f, 0.0, 0.0), (f, side, 0.0)]);
        part([(f, 0.0, 0.0), (f, side, 0.0), (f, 0.0, 1.0), (f, side, 1.0)]);
    }
    let (a, b) = ([x - 0.61, front], [x + 0.61, front]);
    part([(a, 0.0, 0.0), (b, 0.0, 0.0), (a, 0.0, 1.0), (b, 0.0, 1.0)]);
    // a box may stand on less than its outline: no light comes between it and its shadow
    let under = front - 0.12;
    for side in [-1.0, 1.0] {
        let (o, i) = (x + side * 0.61, x + side * 0.5);
        part([[i, back], [o, back], [i, under], [o, under]].map(|p| (p, 0.0, 0.0)));
    }
    part([[a[0], under], [b[0], under], a, b].map(|p| (p, 0.0, 0.0)));
}
/// Where a record stands in the room
fn place(s: &Seen) -> Mat {
    let [z, y, lean] = s.pose;
    // a record that is pulled out stands straight
    let askew = 1.0 - (y / LIFT).clamp(0.0, 1.0);
    let roll = chance(s.album as i32, 1) * 0.026 * askew;
    let (sin, cos) = (libm::sinf(lean), libm::cosf(lean));
    Mat([
        [1.0, -roll, 0.0, s.x + chance(s.album as i32, 2) * 0.028 * askew],
        [cos * roll, cos, -sin, y],
        [sin * roll, sin, cos, z],
    ])
}
/// From the back to the front
fn records(c: &Camera, model: &dyn Model, all: &[Seen], name: &str, d: &Dress, l: &mut List, t: &mut Type) {
    l.look(&PAPER);
    let mut next = all.first().map(place);
    for (i, s) in all.iter().enumerate() {
        let Some(at) = next else { break };
        let before = all.get(i + 1);
        next = before.map(place);
        let y = |at: &Mat, y: f32, z: f32| project(c, at.point([0.0, y, z])).1;
        // how much of it shows above the one before it, and a little more, because they stand askew
        let shows = match next.as_ref().filter(|_| before.is_some_and(|b| b.x == s.x)) {
            Some(n) => {
                let top = y(&at, 1.0, 0.015);
                (y(n, 1.0, -0.015) - top) / (y(&at, 0.0, 0.015) - top) + 0.04
            }
            None => 1.0,
        };
        let mesh = match shows {
            f if f < 0.14 => art::SLEEVE_RIM,
            f if f < 0.38 => art::SLEEVE_TOP,
            _ => art::SLEEVE,
        };
        let [z, high, _] = s.pose;
        // is it still in the picture, for both eyes? No box comes to rest at the very edge, so what is only a line there may go
        // a little earlier
        let edge = if shows < 0.14 { 385.0 } else { 408.0 };
        if project(c, [s.x.abs() - 0.54, 0.5, z]).0 > edge {
            continue;
        }
        // less light towards the back of the box, and in the boxes beside
        let light = (1.0 - 0.42 * (-0.10 - z).clamp(0.0, 1.0)) * (1.0 - 0.07 * s.x.abs().min(1.0));
        let grey = |c: Rgba, a: f32| {
            let [r, g, b, _] = c.0.map(|v| (v as f32 * light) as u8);
            Rgba([r, g, b, (a * 255.0) as u8])
        };
        if high > 0.0 {
            hung(c, &at, (high / LIFT).min(1.0), l);
        }
        if s.shown < 1.0 || s.cover.is_none() {
            let plain = [d.edge, d.note];
            let paper = s.paper.unwrap_or(plain);
            let [paper, middle] = [0, 1].map(|i| plain[i].mix(paper[i], s.warm));
            l.mesh(mesh, 1, art::PAPER, &at, grey(paper, 1.0));
            // label and name fade where a box leaves the picture
            let near = ((1.8 - s.x.abs()) / 0.2).min(1.0);
            if shows > 0.44 && near > 0.0 {
                l.mesh(art::MIDDLE, 1, art::LABEL, &at, grey(middle, near));
            }
            // letters know no depth: not on a record that the front of the box hides
            if shows >= 0.14 && high > -0.2 && near > 0.0 {
                let name = model.album(s.album).map_or(name, |a| a.name);
                let on = |x, down| project(c, at.point([x, 1.0 - down, 0.016]));
                written(&on, 116.0, pencil(paper).fade(near), name, if shows > 0.3 { 2 } else { 1 }, l, t);
            }
        }
        if let Some(tex) = s.cover {
            l.mesh(mesh, 1, tex, &at, grey(Rgba::WHITE, s.shown));
        }
    }
}
/// The shadow of a record that is pulled out, on the ones behind it: only what looks out behind it. The light comes from the left.
fn hung(c: &Camera, at: &Mat, much: f32, l: &mut List) {
    let dark = |a: f32| Rgba::BLACK.fade(a * much);
    let (left, right, top, low) = (-0.57, 0.64, 1.06, -0.1);
    // at the side it gives way downwards, where the pile stands closer to the record
    for (x0, x1, y0, y1, end) in [(left, right, top, 0.96, 0.55), (0.47, right, 0.96, 0.3, 0.0)] {
        let p = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
        let on = p.map(|(x, y)| project(c, at.point([x, y, -0.06])));
        let uv = p.map(|(x, y)| ((x - left) / (right - left) * 32.0, (top - y) / (top - low) * 32.0));
        let dark = [dark(0.55), dark(0.55), dark(end), dark(end)];
        l.quad(art::SHADE, Blend::Alpha, on.map(|p| (p.0, p.1)), uv, dark, on.map(|p| p.2));
    }
}
/// The sleeve of an album without a cover, for scenes that show it from the front: the same as in the boxes. `z`: how deep its
/// upper and its lower edge lie, `much`: how far it has come.
pub fn sleeve(l: &mut List, t: &mut Type, r: Rect, z: [f32; 2], [paper, label]: [Rgba; 2], name: &str, much: f32) {
    let on = |x: f32, down: f32| (r.x + r.w * (0.5 + x), r.y + r.h * down, z[0] + (z[1] - z[0]) * down);
    let mut part = |tex: Tex, side: f32, texels: f32, middle: f32, c: Rgba| {
        let (w, top, low) = (side / 2.0, middle - side / 2.0, middle + side / 2.0);
        let at = [on(-w, top), on(w, top), on(-w, low), on(w, low)];
        let uv = [(0.0, 0.0), (texels, 0.0), (0.0, texels), (texels, texels)];
        l.quad(tex, Blend::Alpha, at.map(|p| (p.0, p.1)), uv, [c.fade(much); 4], at.map(|p| p.2));
    };
    part(art::PAPER, 1.0, 128.0, 0.5, paper);
    part(art::LABEL, 0.24, 64.0, 72.0 / 128.0, label);
    // whole points for each point of a letter: those that are drawn in points stay clear
    let size = r.w / libm::roundf(r.w / 116.0).max(1.0);
    written(&on, size, pencil(paper).fade(much), name, 2, l, t);
}
/// What one writes with on such a paper
fn pencil(paper: Rgba) -> Rgba {
    let [r, g, b, _] = paper.0.map(|v| v as u32);
    Rgba::hex(if r * 3 + g * 6 + b < 1100 { 0xF6EEDC } else { 0x3A3038 })
}
/// The name of the album on its paper, by hand. `on`: where a point of the sleeve lies, from its middle and from its top.
/// `size`: points of the letters on one side, `lines`: how many can be seen
#[allow(clippy::too_many_arguments)]
fn written(
    on: &dyn Fn(f32, f32) -> (f32, f32, f32),
    size: f32,
    ink: Rgba,
    name: &str,
    lines: usize,
    l: &mut List,
    t: &mut Type,
) {
    /// From the top to the first line, and from one line to the next
    const FIRST: f32 = 5.0;
    const NEXT: f32 = 18.0;
    if !t.has(Font::Pen) {
        // a moment after the start: no print first, and then the hand
        return;
    }
    let long = size as i32 - 14;
    let parts = ft_text::wrap::title(name, &|c| t.letter(Font::Pen, c), long, 2);
    for (i, part) in parts.into_iter().take(lines).enumerate() {
        let part = cut(t, Font::Pen, &turn::line(name, part), long);
        let from = libm::floorf(t.width(Font::Pen, &part) as f32 / -2.0);
        let top = FIRST + NEXT * i as f32;
        t.draw_on(l, Font::Pen, ink, &part, &|x, y| on((from + x) / size, (top + y) / size));
    }
}
fn cut(t: &Type, f: Font, s: &str, room: i32) -> String {
    let (n, short) = ft_text::wrap::fit(s, &|c| t.letter(f, c), room);
    s[..n].to_string() + if short { "…" } else { "" }
}
/// The label is this wide, wider for long words: up to the small ones beside it, or further if there are none
const LABEL: f32 = 232.0;
const BESIDE: f32 = 272.0;
const ALONE: f32 = 340.0;
/// What is left free of its width at both sides together
const EDGE: f32 = 20.0;
/// From one line of a long name to the next
const NEXT: f32 = 16.0;
/// The label with a name and a line below it. It is as large as its words need: a long name makes it wider, a longer one gets a
/// second line, and it grows upwards. It takes its new size within a tenth of a second and keeps it while records fly past, for a
/// label that twitches with every record cannot be read. Until it is large enough the words are cut to what there is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Label {
    /// It is on the screen
    there: bool,
    /// Half its width, and how much higher it is than with one line
    size: [f32; 2],
}
impl Label {
    /// `name`, and below it `who` and `rest`: a long name of an artist gives way to the year and the number of songs. `tags`: the
    /// first and last letter of the boxes left and right. `dt` below 0: records fly past. True: it has to be drawn again.
    /// All the paper first, then all the ink: that is two orders instead of six.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        d: &Dress,
        l: &mut List,
        t: &mut Type,
        [name, who, rest]: [&str; 3],
        tags: [Option<[&str; 2]>; 2],
        dt: f32,
    ) -> bool {
        let tag = |side: usize| Rect::new([11.0, 341.0][side], 206.0, 48.0, 25.0);
        let there = [0, 1].into_iter().filter_map(|side| Some((side, tags[side]?)));
        let most = if tags == [None; 2] { ALONE } else { BESIDE };
        let font = if t.width(Font::Title, name) as f32 <= LABEL - EDGE { Font::Title } else { Font::Body };
        let below = (t.width(Font::Body, who) + t.width(Font::Body, rest)) as f32;
        let (to, lines) = Self::fitting(t, font, name, below, most);
        let mut again = false;
        if !self.there {
            *self = Label { there: true, size: to };
        }
        self.size[0] = self.size[0].min(most / 2.0);
        for (at, to) in self.size.iter_mut().zip(to) {
            let left = to - *at;
            *at = if left.abs() < 0.6 { to } else { *at + left * (dt * 28.0).clamp(0.0, 1.0) };
            again |= *at != to;
        }
        let [half, more] = self.size.map(libm::roundf);
        let all = Rect::new(200.0 - half, 184.0 - more, 2.0 * half, 51.0 + more);
        let room = (all.w - EDGE) as i32;
        let lines = match () {
            _ if !again => lines,
            _ if more >= NEXT && t.width(font, name) > room => {
                ft_text::wrap::title(name, &|c| t.letter(font, c), room, 2)
            }
            _ => Vec::new(),
        };
        l.blend(Blend::Alpha);
        l.nine(&d.label, all, Rgba::WHITE, 0.0);
        for (side, _) in there.clone() {
            l.nine(&d.tag, tag(side), Rgba::WHITE, 0.0);
        }
        let line = |y: f32, h: f32| Rect::new(all.x + 9.0, 187.0 + y, all.w - EDGE, h);
        let high = if below == 0.0 { 42.0 } else { 23.0 };
        if lines.len() < 2 {
            t.label(l, font, line(-more, high + more), Align::Middle, d.ink, name);
        } else {
            for (y, part) in [-more, 0.0].into_iter().zip(lines) {
                t.label(l, font, line(y, high), Align::Middle, d.ink, &turn::line(name, part));
            }
        }
        if below > 0.0 {
            l.rect(line(23.0, 1.0), d.rule, 0.0);
            let who = cut(t, Font::Body, who, room - t.width(Font::Body, rest));
            // one after the other and not as one line: `5 songs` behind a name from the right would be turned to `songs 5`
            let r = t.centre(Font::Body, line(24.0, 17.0));
            let free = r.w - (t.width(Font::Body, &who) + t.width(Font::Body, rest)) as f32;
            let x = t.draw(l, Font::Body, r.x + free / 2.0, r.y, d.note, &who);
            t.draw(l, Font::Body, x, r.y, d.note, rest);
        }
        for (side, [first, last]) in there {
            let r = tag(side);
            let r = Rect::new(r.x + 2.0, r.y, r.w - 6.0, r.h - 2.0);
            let letters = if first == last { first.to_string() } else { format!("{first}–{last}") };
            t.label(l, Font::Body, r, Align::Middle, d.note, &letters);
        }
        again
    }
    /// The size for a name and a line of `below` points under it, and the parts of the name if it needs two lines
    fn fitting(t: &Type, font: Font, name: &str, below: f32, most: f32) -> ([f32; 2], Vec<core::ops::Range<usize>>) {
        let wide = |s: &str| t.width(font, s) as f32 + EDGE;
        let mut lines = Vec::new();
        let mut words = wide(name);
        if words > most {
            // both lines about as long, if that is enough
            for room in [(words / 2.0 + 24.0).clamp(LABEL, most), most] {
                lines = ft_text::wrap::title(name, &|c| t.letter(font, c), (room - EDGE) as i32, 2);
                words = lines.iter().fold(0.0, |w, part| wide(&name[part.clone()]).max(w));
                if words <= room {
                    break;
                }
            }
        }
        // half of an even width, so that its middle and the letters stand on whole points
        let half = libm::ceilf((words.max(below + EDGE) + 8.0).clamp(LABEL, most) / 2.0);
        ([half, NEXT * lines.len().saturating_sub(1) as f32], lines)
    }
}

#[cfg(test)]
mod tests;
