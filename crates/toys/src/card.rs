// SPDX-License-Identifier: MIT
//! A ribbed picture card that lies across a round pen and rocks on it, 5.9 x 7 cm. The origin is its middle.
//! `angle` in radians about the pen: positive when the right edge is down, `STOP` when an edge touches the mat.
//! A finger (or an arrow, the pad) presses it down where it lies on it; a tap makes it rock wherever it comes. Let go it swings back
//! by its weight and comes to rest level, or as far aside as the console leans.
//! `next(u)`: how much of the second picture the ribs show at `u` of the width. The change runs from one side to the other.
//! Tooth: three ribs under the finger. Clack: an edge meets the mat.
//! A sends it to and fro. While something holds it aside, so that the second picture can be looked at, A plays that song.
//! `turn`: a picture is exchanged. The card rocks until each one that is to be changed was out of sight.
use super::*;
pub type Card = Toy<Print>;
#[derive(Clone, Copy, Default)]
pub struct Print {
    pub angle: f32,
    speed: f32,
    lean: f32,
    hand: bool,
    /// Steps since the finger came down
    since: u8,
    /// Where the finger lies, without its trembling, and between which threes of ribs
    finger: [f32; 2],
    rib: i32,
    /// Where it was pushed the last time
    side: f32,
    /// The first, the second picture has to be out of sight once
    hide: [bool; 2],
    aside: bool,
    more: bool,
    /// It goes back into the drawer
    away: bool,
}
/// Where an edge meets the mat: a pen 1.1 cm thick below the middle of a card 5.9 cm wide
pub const STOP: f32 = 0.395;
/// Up to here and from here on only one picture is seen.
const FIRST: f32 = 0.07;
const SECOND: f32 = 0.284;
const HALF: [f32; 2] = [2.95, 3.5];
/// Three ribs
const RIBS: f32 = 0.333;
/// A finger that lies still trembles by less: two points of the lower screen.
const SLACK: f32 = 0.08;
/// A finger that is gone after so many steps has only tapped.
const TAP: u8 = 18;
/// A finger as far out as this presses the edge down to the mat, one further out by `FIRM` times presses it firmly: it knocks.
const REACH: f32 = 1.75;
const FIRM: f32 = 1.25;
/// The weight pulls it level with this strength: a sheet 5.9 cm wide on a round of 0.55 cm swings twice a second.
const PULL: f32 = 146.;
const CALM: f32 = 3.4;
impl Print {
    pub fn next(&self, u: f32) -> f32 {
        // A rib at the border cannot sample past the print and reveal a hidden picture.
        let t = unit(((self.angle + (unit(u) - 0.5) * 0.09).abs() - 0.118) / 0.12);
        t * t * (3. - 2. * t)
    }
    /// What an eye sees that looks at it from aside: `by` more than the card itself is turned. The ribs show both pictures again
    /// and again the farther one goes round it.
    pub fn from(mut self, by: f32) -> Print {
        const ROUND: f32 = 0.88;
        let a = self.angle + by;
        let far = a.abs() % ROUND;
        self.angle = if far > ROUND / 2. { far - ROUND } else { far } * if a < 0. { -1. } else { 1. };
        self
    }
    /// Only the first picture is seen, only the second one
    pub fn shows(&self) -> [bool; 2] {
        let a = self.angle.abs();
        [a < FIRST, a > SECOND]
    }
    pub fn on(at: [f32; 2]) -> bool {
        const CORNER: f32 = 0.28;
        let [x, y] = [0, 1].map(|i| (at[i].abs() - (HALF[i] - CORNER)).max(0.));
        x * x + y * y < CORNER * CORNER
    }
    /// Along with the swing, or to the other side than last time
    fn push(&mut self, speed: f32) {
        let left = if self.speed.abs() > 1. { self.speed < 0. } else { self.side >= 0. };
        self.side = if left { -1. } else { 1. };
        self.speed = self.side * speed.max(self.speed.abs());
    }
}
impl Card {
    /// The first, the second picture is another one now: the old one is seen until the card has turned it away.
    pub fn turn(&mut self, changed: [bool; 2]) {
        for (hide, c) in self.state.hide.iter_mut().zip(changed) {
            *hide |= c;
        }
        self.rest &= self.state.hide == [false; 2] || self.state.away;
    }
    /// A hand takes it away: it lies level at once, however the console leans.
    pub fn away(&mut self) {
        self.state.away = true;
        self.rest &= self.state.idle();
    }
    /// Is there a song that A could play?
    pub fn more(&mut self, yes: bool) {
        self.state.more = yes;
    }
}
impl Rules for Print {
    const ID: u8 = 13;
    fn tick(&mut self, i: &Input, _t: &Tune<'_>, o: &mut Events) {
        let rib = |x: f32| libm::floorf(x / RIBS) as i32;
        self.away &= !i.down && i.keys == 0 && i.pad == [0.; 2];
        self.since = if i.down { 0 } else { self.since.saturating_add(1) };
        if i.down {
            self.hand = Self::on(i.start);
            self.finger = i.start;
            self.rib = rib(i.start[0]);
        }
        if self.hand && i.drag {
            for (at, to) in self.finger.iter_mut().zip(i.pos) {
                let off = to - *at;
                *at += off - off.clamp(-SLACK, SLACK);
            }
            let now = rib(self.finger[0]);
            // Sliding off releases the board just as lifting the pen does.
            self.hand = Self::on(self.finger);
            if self.hand && now != self.rib {
                o.hit(Sound::Tooth, 0.4 + i.delta[0].abs() * 2., self.finger[0] / 3., 0);
            }
            self.rib = now;
        }
        if i.up {
            // tapped near the middle, or so briefly that it has hardly moved: it rocks all the same
            if self.hand && i.tap() && self.since < TAP && self.angle.abs() < SECOND {
                let speed = 5.3 * libm::sqrtf(1. - self.angle * self.angle / (STOP * STOP));
                self.speed = if self.finger[0] < 0. { -speed } else { speed };
            }
            self.hand = false;
        }
        self.lean = (i.tilt[0] * 0.46).clamp(-STOP, STOP);
        let arrow = axis(i.cross() + i.pad[0]);
        let held = match (self.hand, arrow != 0.) {
            (true, _) => Some(STOP * (self.finger[0] / REACH).clamp(-FIRM, FIRM)),
            (_, true) => Some(STOP * FIRM * arrow),
            _ => None,
        };
        let to = held.unwrap_or(if self.away { 0. } else { self.lean });
        self.aside = to.abs() > SECOND && (self.aside || self.shows()[1]);
        if i.press(A) {
            match (self.aside, self.more) {
                (true, true) => o.act(Action::Next),
                // it knocks, and there is nothing else to be seen
                (true, false) => self.speed = -1.8 * axis(to * 9.),
                _ => self.push(6.6),
            }
        }
        if i.shake > 0.1 && held.is_none() {
            let s = i.shake * 3.;
            self.speed += if self.speed < 0. { -s } else { s };
        }
        // what holds it aside gives way until the pictures are changed
        let hides = self.hide != [false; 2];
        let (to, pull, calm) = match held {
            None if self.away => (to, 400., 40.),
            None if !hides => (to, PULL, CALM),
            None if to.abs() < FIRST => {
                if self.hide[0] && self.angle.abs() < 0.1 && self.speed.abs() < 2.5 {
                    self.push(5.);
                }
                (to, PULL, CALM)
            }
            _ if self.hide[1] => (0., 320., 30.),
            _ if hides => (if to < 0. { -STOP } else { STOP }, 320., 30.),
            _ => (to, 700., 42.),
        };
        for _ in 0..4 {
            self.speed += ((to - self.angle) * pull - self.speed * calm) * DT;
            self.angle += self.speed * DT;
            if self.angle.abs() >= STOP {
                let hard = self.speed.abs();
                self.angle = self.angle.clamp(-STOP, STOP);
                if self.speed * self.angle > 0. {
                    self.speed *= if hard > 0.8 { -0.3 } else { 0. };
                    if hard > 0.8 {
                        o.hit(Sound::Clack, hard * 0.24, self.angle, 0);
                    }
                }
            }
        }
        let to = to.clamp(-STOP, STOP);
        if (self.angle - to).abs() < 0.003 && self.speed.abs() < 0.03 {
            self.angle = to;
            self.speed = 0.;
        }
        let shows = self.shows();
        self.hide = [self.hide[0] && !shows[1], self.hide[1] && !shows[0]];
    }
    fn idle(&self) -> bool {
        let to = if self.away { 0. } else { self.lean };
        self.speed == 0. && self.angle == to && (self.away || self.hide == [false; 2])
    }
    fn encode(&self) -> [u8; 8] {
        [0; 8]
    }
    fn decode(&mut self, _: [u8; 8]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_print_is_hidden_even_at_the_outer_ribs() {
        for angle in [-SECOND - 0.001, -FIRST + 0.001, FIRST - 0.001, SECOND + 0.001] {
            let p = Print { angle, ..Default::default() };
            for u in [-0.7, 0., 1., 1.7] {
                assert_eq!(p.next(u), p.shows()[1] as u8 as f32);
            }
        }
    }
    #[test]
    fn the_mat_cannot_hold_an_edge_down_or_ask_for_the_next_song() {
        for end in [[5., 0.], [-5., 0.], [2.4, 4.2], [-2.4, -4.2]] {
            let mut c = Card::new();
            c.more(true);
            c.touch(Touch::Down(2.4, 0.));
            for _ in 0..60 {
                c.step(&Tune::default());
            }
            assert_eq!(c.view().angle, STOP);
            c.touch(Touch::Move(end[0], end[1]));
            for _ in 0..300 {
                c.step(&Tune::default());
            }
            assert_eq!(c.view().angle, 0., "{end:?}");
            c.keys(A);
            c.step(&Tune::default());
            assert!(!c.events().iter().any(|e| e.action == Action::Next));
        }
    }
}
