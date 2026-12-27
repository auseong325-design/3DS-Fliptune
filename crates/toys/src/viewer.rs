// SPDX-License-Identifier: MIT
//! A stereo viewer and its picture discs: seven pictures each. Origin in the middle of the disc, between the two eyepieces.
//! The lever on the right travels down `TRAVEL`. A claw takes the disc along; all the way down one picture has gone by, and the
//! next needs the lever to come up first. Let go before that, the disc goes back.
//! The rim that looks out above: sideways it turns the disc by hand, upwards the disc comes out and the next one goes in.
//! An eyepiece touched: the viewer comes up to the eye, and down again. While it is there a finger on an eyepiece, or the pad,
//! moves the head.
//! Buttons: A lever, left and right turn the disc, up and down change it, X to the eye, B away from it. A press that comes while
//! the disc is busy is not lost, it waits.
//! `show` tells how many discs there are. Pictures never change the song.
use super::*;

pub const FRAMES: u32 = 7;
/// From one picture to the next. The seven pictures of the other eye lie between them.
pub const PITCH: f32 = TAU / FRAMES as f32;
pub const TRAVEL: f32 = 1.4;
/// How far a disc is lifted when another one takes its place: out of sight on both screens
pub const FREE: f32 = 12.4;
/// Lifted so far, it is pulled out when the finger leaves it; the screen has not much more room above.
const PULLED: f32 = 0.062;
/// Up here the lower screen ends: a finger that took the rim at its very edge has no more room, and the disc comes out too.
const END: f32 = 4.55;
/// The rim under a finger lies so far from the middle.
const RIM: f32 = 4.1;
/// The lever moves so far before the claw takes the disc.
const SLACK: f32 = 0.14;
/// It has come up far enough for another picture. A hand that pumps does not come back to the very top each time.
const AGAIN: f32 = 0.35;
/// Under a finger that only lies on it the knob gives way a little.
const GIVE: f32 = 0.05;
/// A finger that strays less than this is a tap: pens tremble.
const TAP: f32 = 0.3;
/// On the table an eyepiece is only there to be tapped, by hasty fingers too.
const HASTY: f32 = 0.8;
/// Presses that wait at most
const WAIT: i32 = 20;

pub type Viewer = Toy<Reel>;

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Part {
    #[default]
    Nothing,
    Lever,
    Rim,
    Eyepiece,
}
impl Part {
    pub fn at(x: f32, y: f32) -> Part {
        Self::on(x, y, 0.)
    }
    fn on(x: f32, y: f32, lever: f32) -> Part {
        // The red ball and its short stem move together. Neither the slot nor the mat is a lever.
        let dy = y - (0.9 - TRAVEL * lever);
        if (6.35..8.15).contains(&x) && dy.abs() < 0.75 {
            Part::Lever
        } else if y > 2.5 && x * x + y * y < 4.7 * 4.7 {
            Part::Rim
        } else if dist([x.abs() - 3.15, y]) < 2.1 * 2.1 {
            Part::Eyepiece
        } else {
            Part::Nothing
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Pull {
    #[default]
    Unclear,
    Turn,
    Lift,
}
#[derive(Clone, Copy, Default, PartialEq)]
enum Claw {
    #[default]
    Ready,
    Holds,
    /// On its way down without a disc
    Empty,
    /// Has been all the way down
    Spent,
}
#[derive(Default)]
pub struct Reel {
    /// 0 up, 1 at its lower end
    pub lever: f32,
    /// Picture on the disc, 0 to 6, and which disc
    pub frame: u32,
    pub disc: u32,
    /// How many there are; 0 as long as nobody has said it
    pub discs: u32,
    /// 0 in the slot, 1 as far out as it goes
    pub out: f32,
    /// Held to the eye: whether, and how near it is by now
    pub near: bool,
    pub eye: f32,
    /// Where the head is while one looks in, -1 to 1
    pub pan: [f32; 2],
    claw: Claw,
    /// Where the claw took hold of the disc; before that, the highest place of the lever since it was spent
    from: f32,
    /// Where the finger wants the lever, also beyond its ends
    reach: f32,
    /// How far down it has been since it stood still
    sprung: f32,
    /// How far the claw has taken the disc, and how far it is from its place otherwise, in pictures
    taken: f32,
    turned: f32,
    by_hand: bool,
    click: bool,
    /// Presses that are still to be done: the lever, pictures by hand, other discs
    strokes: i32,
    steps: i32,
    changes: i32,
    hand: Part,
    pull: Pull,
    /// The farthest the finger has been from where it came down
    strayed: f32,
    /// The disc is on its way out by itself.
    pulled: bool,
    fall: f32,
    quiet: u8,
    turning: bool,
}
impl Toy<Reel> {
    /// So many discs lie ready. The one that is in stays, if there are still so many.
    pub fn show(&mut self, discs: u32) {
        self.state.discs = discs.max(1);
        if self.state.disc >= self.state.discs {
            (self.state.disc, self.state.frame) = (0, 0);
        }
        self.rest = false;
    }
    /// Do not look through the side of a viewer still turning back towards us.
    pub fn turning(&mut self, away: bool) {
        self.state.turning = away;
    }
    /// Away from the eye, and nothing more is waited for
    pub fn lower(&mut self) {
        self.rest &= !self.state.near;
        self.state.near = false;
        (self.state.strokes, self.state.steps) = (0, 0);
    }
}
impl Reel {
    pub fn part(&self, x: f32, y: f32) -> Part {
        Part::on(x, y, self.lever)
    }
    /// Of all pictures of all discs, the one that is in its place or nearest to it
    pub fn index(&self) -> u32 {
        self.disc * FRAMES + self.frame
    }
    /// The disc in pictures from that place, more than 0 towards the next one
    pub fn shift(&self) -> f32 {
        self.taken + self.turned
    }
    /// How far the disc is turned: clockwise, as the lever pulls it
    pub fn angle(&self) -> f32 {
        -(self.frame as f32 + self.shift()) * PITCH
    }
    /// The lever has met its lower end and has not come up again.
    pub fn latched(&self) -> bool {
        self.claw == Claw::Spent
    }
    fn seated(&self) -> bool {
        self.out == 0. && !self.pulled
    }
    fn count(&mut self, by: i32) {
        self.frame = (self.frame as i32 + by).rem_euclid(FRAMES as i32) as u32;
    }
    fn press_lever(&mut self, i: &Input, o: &mut Events) {
        // a press is a whole stroke, however short it was
        self.strokes = (self.strokes + i.press(A) as i32).min(WAIT);
        let hurry = if self.strokes > 1 { 1.7 } else { 1. };
        let down = if self.strokes > 0 { self.claw != Claw::Spent } else { i.key(A) };
        let was = self.lever;
        if i.down && self.hand == Part::Lever {
            self.reach = self.lever;
            o.hit(Sound::Tap, 0.3, 0.6, 0);
        }
        self.reach = (self.reach - i.delta[1] / TRAVEL).clamp(-0.25, 1.25);
        if down {
            approach(&mut self.lever, 1., 0.15 * hurry);
        } else if self.hand == Part::Lever && !i.cancel {
            approach(&mut self.lever, unit(self.reach).max(GIVE), 0.5);
        } else {
            approach(&mut self.lever, 0., 0.19 * hurry);
        }
        self.engage(o);
        self.sprung = self.sprung.max(self.lever);
        if was > 0. && self.lever == 0. {
            if self.sprung > SLACK {
                o.hit(Sound::Release, 0.2 + 0.35 * self.sprung, 0.6, 0);
            }
            self.sprung = 0.;
        }
    }
    /// What the claw does at this place of the lever
    fn engage(&mut self, o: &mut Events) {
        if self.claw == Claw::Spent && self.lever < AGAIN {
            (self.claw, self.from) = (Claw::Ready, self.lever);
        }
        if self.claw == Claw::Ready {
            self.from = self.from.min(self.lever);
            let catch = SLACK.max(self.from + 0.06);
            if self.lever > catch {
                self.claw = if self.seated() { Claw::Holds } else { Claw::Empty };
                self.from = catch;
                o.hit(Sound::Tooth, 0.5, 0.6, 0);
            }
        }
        if self.claw == Claw::Holds && !self.seated() {
            // the disc is pulled out of it and swings back while it goes
            (self.turned, self.taken, self.claw) = (self.turned + self.taken, 0., Claw::Empty);
        }
        if self.claw == Claw::Holds {
            self.taken = unit((self.lever - self.from) / (1. - self.from));
        }
        if matches!(self.claw, Claw::Holds | Claw::Empty) {
            if self.lever >= 1. {
                let full = self.claw == Claw::Holds;
                if full {
                    self.count(1);
                }
                (self.taken, self.claw, self.strokes) = (0., Claw::Spent, (self.strokes - 1).max(0));
                o.hit(Sound::Lever, if full { 1. } else { 0.7 }, 0.6, 0);
            } else if self.lever < self.from - 0.12 {
                (self.claw, self.from) = (Claw::Ready, self.lever);
            }
        }
    }
    fn turn(&mut self, i: &Input, o: &mut Events) {
        let step = i.press(RIGHT) as i32 - i.press(LEFT) as i32;
        self.steps = (self.steps + step).clamp(-WAIT, WAIT);
        let free = self.seated() && self.taken == 0.;
        let finger = free && self.hand == Part::Rim && self.pull == Pull::Turn;
        let by = match i.pad[0] * 0.045 {
            _ if finger => i.delta[0] / (RIM * PITCH),
            pad if free && !self.near => pad,
            _ => 0.,
        };
        if finger || by != 0. {
            self.by_hand = true;
            self.turned += by;
            // a little beyond the middle: held right there it would rattle
            if self.turned.abs() > 0.6 {
                self.settle(o);
            }
            self.click |= self.turned.abs() > 0.1;
            return;
        }
        if core::mem::take(&mut self.by_hand) && self.turned.abs() > 0.5 {
            self.settle(o);
        }
        if self.steps != 0 && free && self.turned.abs() < 0.7 {
            let d = self.steps.signum();
            self.count(d);
            (self.steps, self.turned, self.click) = (self.steps - d, self.turned - d as f32, true);
        }
        if i.up && !i.cancel && self.hand == Part::Rim && self.pull == Pull::Unclear && free {
            self.turned += 0.09 * i.start[0].signum();
            o.hit(Sound::Step, 0.4, 0., 0);
        }
        follow(&mut self.turned, 0., 0.26);
        if self.turned.abs() < 0.004 {
            self.turned = 0.;
        }
        if self.click && self.turned.abs() < 0.08 {
            self.click = false;
            o.hit(Sound::Step, 0.8, 0., 0);
        }
    }
    /// The picture that is nearer now is the one that counts.
    fn settle(&mut self, o: &mut Events) {
        let d = if self.turned > 0. { 1 } else { -1 };
        self.count(d);
        self.turned -= d as f32;
        o.hit(Sound::Step, 0.5, 0., 0);
    }
    fn lift(&mut self, i: &Input, o: &mut Events) {
        let way = i.press(UP) as i32 - i.press(DOWN) as i32;
        self.changes += way;
        if way != 0 && !self.pulled {
            self.pulled = true;
            o.hit(Sound::Paper, 0.8, 0., 0);
        }
        if self.pulled {
            approach(&mut self.out, 1., 0.042);
            if self.out >= 1. {
                let next = (self.disc as i32 + self.changes).rem_euclid(self.discs.max(1) as i32) as u32;
                if next != self.disc {
                    (self.disc, self.frame, self.turned) = (next, 0, 0.);
                }
                (self.changes, self.pulled, self.fall) = (0, false, 0.012);
                // a finger that still lies on the rim does not hold the next one up in the air
                self.pull = Pull::Unclear;
                o.hit(Sound::Paper, 0.6, 0., 1);
            }
        } else if self.hand == Part::Rim && self.pull == Pull::Lift {
            self.out = (self.out + i.delta[1] / FREE).clamp(0., 0.9);
            self.fall = 0.;
            let far = self.out > PULLED || self.out > 0. && i.pos[1] > END;
            if i.up && far && !i.cancel {
                (self.pulled, self.changes) = (true, 1);
            }
        } else if self.out > 0. {
            self.fall += 0.0028;
            self.out = (self.out - self.fall).max(0.);
            if self.out == 0. {
                o.hit(Sound::Bottom, 0.4 + self.fall * 6., 0., 0);
                self.fall = 0.;
            }
        }
    }
    fn look(&mut self, i: &Input, o: &mut Events) {
        let tap = i.up && !i.cancel && self.strayed < if self.near { TAP } else { HASTY };
        if i.press(X) || i.press(B) && self.near || tap && self.hand == Part::Eyepiece {
            self.near = !self.near;
            o.hit(Sound::Tap, 0.5, 0., 0);
        }
        let was = self.eye;
        approach(&mut self.eye, (self.near && !self.turning) as u8 as f32, 0.04);
        if was > 0. && self.eye == 0. {
            o.hit(Sound::Knock, 0.6, 0., 0);
        }
        let finger = self.hand == Part::Eyepiece && i.held;
        for k in 0..2 {
            if self.near && finger {
                self.pan[k] = axis(self.pan[k] + i.delta[k] * 0.4);
            } else {
                follow(&mut self.pan[k], if self.near { i.pad[k] } else { 0. }, 0.14);
            }
        }
    }
}
impl Rules for Reel {
    const ID: u8 = 11;
    fn tick(&mut self, i: &Input, _: &Tune<'_>, o: &mut Events) {
        if i.down {
            (self.hand, self.pull, self.strayed) = (self.part(i.start[0], i.start[1]), Pull::Unclear, 0.);
        }
        let away = [i.pos[0] - i.start[0], i.pos[1] - i.start[1]];
        self.strayed = self.strayed.max(libm::sqrtf(dist(away)));
        // a disc that is still in the air cannot be taken: the finger waits for it
        if self.hand == Part::Rim && i.drag && self.pull == Pull::Unclear && self.seated() {
            let lifts = away[1] > away[0].abs() && self.taken == 0.;
            self.pull = if lifts { Pull::Lift } else { Pull::Turn };
            if lifts {
                o.hit(Sound::Paper, 0.7, 0., 0);
            }
        }
        self.press_lever(i, o);
        self.turn(i, o);
        self.lift(i, o);
        self.look(i, o);
        self.quiet = self.quiet.saturating_sub(1);
        if i.shake > 0.35 && self.seated() && self.quiet == 0 {
            self.quiet = 9;
            o.hit(Sound::Knock, i.shake * 0.6, 0., 1);
        }
        if i.up {
            self.hand = Part::Nothing;
        }
    }
    fn idle(&self) -> bool {
        let still = [self.lever, self.taken, self.turned].iter().all(|v| *v == 0.);
        let done = self.strokes == 0 && self.steps == 0 && self.seated();
        still && done && self.eye == self.near as u8 as f32 && self.pan == [0.; 2]
    }
    /// Nothing is kept: taken out again, it shows the song that plays then.
    fn encode(&self) -> [u8; 8] {
        [0; 8]
    }
    fn decode(&mut self, _: [u8; 8]) {}
}
