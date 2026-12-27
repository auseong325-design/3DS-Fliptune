// SPDX-License-Identifier: MIT
//! Jewel case, 12 cm disc centred on the origin, hinge on the left, a stub of pencil on the mat at the right.
//! A shut case opens under a tap or a pull anywhere, an open one shuts at the lid or at the tray beside the disc, both with A.
//! X or a touch of the stub takes the disc out: it lies on the cone of the stub then and turns like a top. X, a tap on the cone or beside
//! the disc returns it, A or a tap on it while it lies still turns it over, Y flicks it, a pen throws it, a finger that rests on it stops it.
//! A tap on the hub, radius 1.1 cm, lets the disc go or presses it in. A loose disc that is pulled comes out.
//! Turn the playing face to seek. One clockwise turn is five seconds. Release commits, B cancels.
//! Hold Y and use left/right or the pad to wind.
//! Draw lift and flip together. lid.a is degrees, disc.a, x, y and flip are radians, disc.a around the disc's own axis.
//! rainbow follows the viewing tilt. Draw the pickup at radius cm.
//! Open, Shut, Stop, Snap and Flick mark contacts. Snap: part 0 the catch
//! lets go, 1 it holds. Hinge: its pins creak while a hand moves the lid. Knock: the disc comes down on the cone. Roll: it turns fast, once for a throw.
//! Draw the cover for Tune.id. Preview changes no audio until Seek.
use super::*;
use phys::cd::*;
pub type Cd = Toy<Case>;
/// Left of this lies the strip beside the hinge
const LID: f32 = -6.22;
/// The hinge, how far from it the lid ends, and the eye above the lower screen: its place across and its height
const HINGE: f32 = -7.45;
const LONG: f32 = 13.9;
const EYE: (f32, f32) = (-0.5, 49.);
/// Right of this lies the stub, as long as it is not below the disc
pub const STUB: f32 = 6.6;
/// Seen from above: the disc, the hub with its petals, the cone in its middle. Squares of the radii
const DISC: f32 = 36.;
const HUB: f32 = 1.21;
const CONE: f32 = 0.81;
/// So far the loose disc or the stub is pulled before it comes, squared
const PULL: f32 = 0.2;
/// A pen that lies still trembles by less: two points of the lower screen
const SLACK: f32 = 0.08;
/// A pen that is silent for so many steps may have left; for longer: it lies still
const LATE: u8 = 4;
/// Steps after a jump in which the song may still be told at its old place
const JUMP: u8 = 120;
/// Steps until the air is heard again below a disc that turns
const AIR: u8 = 40;
#[derive(Default, PartialEq, Clone, Copy, Debug)]
pub enum Seat {
    #[default]
    Seated,
    Free,
    Out,
}
/// What the finger came down on
#[derive(Default, PartialEq, Clone, Copy)]
enum Hand {
    #[default]
    Nothing,
    Lid,
    Hub,
    /// The disc in the case, and on the cone
    Disc,
    Top,
    /// The stub, or what is left of the case while the disc is out
    Stub,
}
#[derive(Default)]
pub struct Case {
    pub lid: Cover,
    pub disc: Top,
    pub seat: Seat,
    pub lift: f32,
    pub flip: f32,
    pub press: f32,
    pub rainbow: f32,
    pub radius: f32,
    pub preview: Option<u32>,
    /// Clearance around the released hub, in cm.
    pub shift: [f32; 2],
    frame: Option<[[f32; 3]; 2]>,
    knock: u8,
    lead: i8,
    hand: Hand,
    want: bool,
    back: bool,
    /// Asked for while the disc is on its way: pushes when it lies, the lid when it is back
    pushes: u8,
    shut: bool,
    wait: u8,
    shown: f32,
    jump: u8,
    air: u8,
    track: u32,
    settle: u8,
    /// It turned when the finger came down on it.
    spun: bool,
    /// Degrees that the lid still goes in the hand until its pins creak again
    creak: f32,
    /// Where the finger is, without its trembling, and how fast it moved what it holds
    pen: [f32; 2],
    velocity: [f32; 4],
    ahead: f32,
    since: f32,
    /// Taken back with B, or the song has ended: Y winds again when it was let go
    done: bool,
    sleep: bool,
}
impl Case {
    fn swing(&mut self, way: i8) {
        self.lead = way;
        self.lid.hand = self.lid.a;
        self.hand = Hand::Nothing;
    }
    fn toggle(&mut self) {
        // pressed again on the way it turns round
        self.swing(match self.lead {
            0 if self.lid.a > 55. => -1,
            0 => 1,
            l => -l,
        });
    }
    /// Takes the disc out or puts it back
    fn fetch(&mut self) {
        self.want = !self.want;
        self.shut = false;
        self.hand = Hand::Nothing;
        self.lid.held = self.lead != 0;
        if self.want && self.lead < 0 {
            self.swing(1);
        }
    }
    fn under(&self, at: [f32; 2]) -> Hand {
        let r = dist(at);
        let (s, c) = libm::sincosf(self.lid.a.to_radians());
        // the edge of the lid is nearer to the eye than the tray, and is seen farther out
        let edge = EYE.0 + (HINGE + LONG * c - EYE.0) / (1. - LONG * s / EYE.1);
        match self.seat {
            Seat::Out if r < DISC => Hand::Top,
            Seat::Out => Hand::Stub,
            _ if at[0] > STUB => Hand::Stub,
            _ if self.lid.a < 45. || at[0] < edge.max(LID) || r > DISC => Hand::Lid,
            _ if r > HUB => Hand::Disc,
            // a moment ago the cover was there, and the second tap was meant for that
            _ if self.lead != 0 => Hand::Nothing,
            _ => Hand::Hub,
        }
    }
    /// How fast the pen moved it at last, for a second
    fn thrown(&self) -> f32 {
        self.velocity.iter().sum::<f32>() * 0.25
    }
    /// How far it goes on in this step. The pen may have left already: then it runs on as fast as it was moved.
    fn follow(&mut self, by: f32, quiet: u8) -> f32 {
        self.since += 1.;
        if quiet > 0 {
            let on = if quiet <= LATE { self.thrown() / 60. } else { 0. };
            self.ahead += on;
            return on;
        }
        self.velocity.rotate_left(1);
        self.velocity[3] = by * 60. / core::mem::take(&mut self.since);
        by - core::mem::take(&mut self.ahead)
    }
    /// The loose disc gets this speed from a hand
    fn throw(&mut self, w: f32, hard: f32, o: &mut Events) {
        top_push(&mut self.disc, w);
        o.hit(Sound::Flick, hard, 0., 0);
        if w.abs() > 12. && self.air == 0 {
            self.air = AIR;
            o.hit(Sound::Roll, w.abs() / 60., 0., 0);
        }
    }
    fn latch(&mut self, o: &mut Events) {
        self.seat = if self.seat == Seat::Seated { Seat::Free } else { Seat::Seated };
        self.press = 1.;
        self.wait = 60;
        o.hit(Sound::Snap, 0.95, 0., (self.seat == Seat::Seated) as u8);
    }
}
/// The angle between two places, around the hub
fn angle([u, v]: [f32; 2], [x, y]: [f32; 2]) -> f32 {
    // A stroke through the spindle can miss its centre between two readings.
    if u * x + v * y <= 0. || dist([u, v]) < CONE || dist([x, y]) < CONE {
        return 0.;
    }
    libm::atan2f(u * y - v * x, u * x + v * y).clamp(-0.65, 0.65)
}
/// How far outside the disc is read after so many ms of it, in cm
pub fn radius(ms: u32) -> f32 {
    disc_radius(ms as f32 * 0.001)
}
impl Rules for Case {
    const ID: u8 = 2;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        let new = self.track != t.id;
        if new || i.cancel || i.press(B) {
            self.track = t.id;
            self.preview = None;
            self.jump = 0;
            if self.hand == Hand::Disc {
                self.hand = Hand::Nothing;
            }
        }
        self.done = i.key(Y) && (self.done || i.press(B) || new);
        self.rainbow = i.tilt[0] * 0.6 + i.tilt[1] * 0.2;
        if i.down && !i.cancel {
            self.hand = self.under(i.start);
            self.pen = i.start;
            self.velocity = [0.; 4];
            self.spun = self.disc.w != 0.;
            (self.ahead, self.since) = (0., 0.);
        }
        // the lid comes down on the finger, or the disc is taken away below it
        if self.hand == Hand::Disc && (self.lid.a < 45. || self.seat == Seat::Out) {
            self.hand = Hand::Nothing;
        }
        let was = self.pen;
        if i.drag {
            for (at, to) in self.pen.iter_mut().zip(i.pos) {
                let off = to - *at;
                *at += off - off.clamp(-SLACK, SLACK);
            }
        }
        let far = dist([self.pen[0] - i.start[0], self.pen[1] - i.start[1]]);
        let loose = self.hand == Hand::Stub || self.hand == Hand::Disc && self.seat == Seat::Free && !self.want;
        let pulled = i.drag && loose && far > PULL;
        let tapped = if i.tap() { self.hand } else { Hand::Nothing };
        if i.press(X) || pulled || tapped == Hand::Stub || tapped == Hand::Top && dist(i.start) < CONE {
            self.fetch();
        }
        let over = tapped == Hand::Top && dist(i.start) >= CONE && !self.spun && self.want;
        if i.press(A) || over || tapped == Hand::Lid && self.seat != Seat::Out {
            if self.seat != Seat::Out {
                self.want = false;
                self.toggle();
            } else if self.want {
                self.back = !self.back;
            } else {
                self.shut = !self.shut;
            }
        }
        if tapped == Hand::Hub && self.seat != Seat::Out {
            self.latch(o);
        }
        if self.hand == Hand::Lid && i.drag {
            (self.lead, self.want) = (0, false);
            if !self.lid.held {
                self.lid.hand = self.lid.a;
            }
            self.lid.held = true;
            let by = self.follow((self.pen[1] - was[1] - self.pen[0] + was[0]) * 18., i.quiet);
            self.lid.hand = (self.lid.hand + by).clamp(0., 122.);
        }
        let lies = self.seat == Seat::Out && self.lift == 1. && self.flip == if self.back { PI } else { 0. };
        let mut held = self.hand == Hand::Top && lies;
        let brake = self.lid.a > 45. && i.key(Y) && !self.done && !self.want && self.seat != Seat::Out;
        // A radial stroke a couple of pixels off centre still crosses the hub.
        let [x, y] = i.start;
        let across = x * self.pen[1] - y * self.pen[0];
        let radial = self.preview.is_none() && across * across < 0.08 * dist([x - self.pen[0], y - self.pen[1]]);
        let by = if held {
            // seen from above, a disc that is turned over turns the other way around its own axis
            let way = if self.back { -1. } else { 1. };
            self.follow(angle(was, self.pen) * way, i.quiet)
        } else if self.hand == Hand::Disc && self.seat == Seat::Seated {
            if radial {
                0.
            } else {
                angle(was, self.pen)
            }
        } else if brake {
            let pad = if i.pad[0].abs() > 0.25 { i.pad[0] } else { 0. };
            -(i.cross() + pad).clamp(-1., 1.) * 0.1
        } else {
            0.
        };
        self.pushes = if self.want { self.pushes.saturating_add(i.press(Y) as u8) } else { 0 };
        if lies && self.pushes > 0 {
            self.pushes -= 1;
            let w = self.disc.w;
            self.throw(w + if w < 0. { -24. } else { 24. }, 0.8, o);
        }
        self.air = self.air.saturating_sub(1);
        if self.jump > 0 {
            let there = (t.ms as f32 - self.shown).abs() < 250.;
            self.jump = if there { 0 } else { self.jump - 1 };
        }
        if by != 0. && self.seat != Seat::Out {
            self.disc.a = (self.disc.a + by) % TAU;
            if t.length > 0 {
                if self.preview.is_none() && self.jump == 0 {
                    self.shown = t.ms as f32;
                }
                self.shown = (self.shown - by * (5000. / TAU)).clamp(0., t.length.saturating_sub(1500) as f32);
                self.preview = Some(self.shown as u32);
            }
        }
        if (!brake && self.hand != Hand::Disc || i.up || i.released & Y != 0) && !i.cancel {
            if let Some(ms) = self.preview.take() {
                self.jump = JUMP;
                o.act(Action::Seek(ms));
            }
        }
        self.radius = disc_radius(self.preview.unwrap_or(t.ms) as f32 * 0.001);
        if self.seat == Seat::Seated && self.preview.is_none() && t.playing && !brake && self.hand != Hand::Disc {
            self.disc.a = (self.disc.a - disc_rpm(self.radius) * TAU / 43200.) % TAU;
        }
        if i.up {
            if held && !i.cancel {
                let w = if i.quiet <= LATE + 1 { self.thrown() } else { 0. };
                if w.abs() > 6. {
                    self.throw(w, w.abs() / 40., o);
                } else {
                    top_push(&mut self.disc, w);
                }
            }
            held = false;
            self.hand = Hand::Nothing;
            if self.lead == 0 {
                self.lid.held = false;
            }
        }
        if self.want && self.seat != Seat::Out && self.lead == 0 && !self.lid.held && self.lid.a < 75. {
            self.swing(1);
        }
        let [d, b] = self.frame.unwrap_or([[0., 0., -1.], [0., 1., 0.]]);
        let down = in_frame(i.ground, d, b);
        let old = self.shift;
        self.knock = self.knock.saturating_sub(1);
        if self.seat == Seat::Free && !self.want {
            let shaking = i.shake > 0.3;
            let sign = if i.fro { 1. } else { -1. };
            for (at, g) in self.shift.iter_mut().zip(down) {
                let target = if shaking {
                    sign
                } else if g.abs() > 0.2 {
                    g
                } else {
                    0.
                };
                approach(at, target * 0.08, 0.04);
            }
            if shaking && self.knock == 0 && self.shift != old {
                o.hit(Sound::Knock, 0.45 * i.shake, 0., 0);
                self.knock = 9;
            }
        } else {
            self.shift = [0.; 2];
        }
        let lid = self.lid;
        for _ in 0..4 {
            if self.lead != 0 {
                self.lid.held = true;
                self.lid.hand = (self.lid.hand + self.lead as f32 * 330. * DT).clamp(0., 122.);
                if self.lead > 0 {
                    self.lid.hand = self.lid.hand.max(6.);
                }
                // let go before the end, it falls against the stop, or shut
                let falls = if self.lead > 0 { self.lid.a > 112. && self.lid.w > 200. } else { self.lid.a < 38. };
                if falls || self.lead > 0 && self.lid.a >= 121.5 {
                    self.lead = 0;
                    self.lid.held = false;
                }
            }
            let was = self.lid.a;
            // The other hand props the lid until the stand clears the tray.
            let supported = self.want || self.seat == Seat::Out;
            let hit = if supported { cover_step(&mut self.lid, DT) } else { cover_in(&mut self.lid, DT, down) };
            if self.lid.held {
                self.creak -= (self.lid.a - was).abs();
                if self.creak < 0. {
                    // never twice after the same way
                    self.creak = 21. + 1.7 * self.lid.a % 13.;
                    let quick = (self.lid.a - was).abs() / (DT * 330.);
                    o.hit(Sound::Hinge, 0.35 + 0.35 * unit(quick), -0.5, 0);
                }
            }
            if hit.loose {
                o.hit(Sound::Open, 0.9, 0.4, 0);
            }
            if hit.shut > 0. {
                o.hit(Sound::Shut, hit.shut / 260., 0.2, 0);
            }
            // after it has sprung back it only settles
            if hit.stop > 30. {
                o.hit(Sound::Stop, hit.stop / 400., -0.5, 0);
            }
            self.wait = self.wait.saturating_sub(1);
            if self.seat == Seat::Out {
                approach(&mut self.press, 0., DT * 8.);
                if !self.want {
                    // the hand stops it before it takes it up
                    approach(&mut self.disc.w, 0., 300. * DT);
                }
                if self.disc.w != 0. || held || self.settle > 0 {
                    top_step(&mut self.disc, held, by * 0.25, DT);
                    self.settle = if self.disc.w == 0. { self.settle.saturating_sub(1) } else { 160 };
                }
                let was = self.lift;
                if self.want || self.disc.w.abs() < 6. {
                    approach(&mut self.lift, if self.want { 1. } else { 0. }, 1.25 * DT);
                }
                if self.lift == 1. && was < 1. {
                    o.hit(Sound::Knock, 0.5, 0., 0);
                }
                approach(&mut self.flip, if self.want && self.back { PI } else { 0. }, 0.04);
                if self.lift == 0. {
                    self.seat = Seat::Free;
                    self.latch(o);
                    self.back = false;
                    self.disc = Top { a: self.disc.a, ..Default::default() };
                    self.settle = 0;
                    if self.hand == Hand::Top {
                        self.hand = Hand::Nothing;
                    }
                    if core::mem::take(&mut self.shut) {
                        self.swing(-1);
                    }
                }
            } else if self.want && self.lid.a > 70. {
                if self.seat == Seat::Seated {
                    self.press += DT * 5.;
                    if self.press >= 1. {
                        self.latch(o);
                    }
                } else if self.wait == 0 {
                    self.seat = Seat::Out;
                    self.settle = 160;
                }
            } else {
                approach(&mut self.press, 0., DT * 8.);
            }
        }
        // where it turns round it stands still for a moment, too
        self.sleep = self.lead == 0
            && self.lid == lid
            && self.shift == old
            && self.knock == 0
            && self.press == 0.
            && self.wait == 0
            && self.pushes == 0
            && self.settle == 0
            && self.disc.w == 0.
            && self.lift == self.want as u8 as f32
            && self.flip == if self.back { PI } else { 0. }
            && (!t.playing || self.seat != Seat::Seated);
    }
    fn idle(&self) -> bool {
        self.sleep
    }
    fn encode(&self) -> [u8; 8] {
        [u8::from(self.lid.a > 55.), u8::from(self.seat == Seat::Free), 0, 0, 0, 0, 0, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        if b[0] == 1 {
            self.lid.a = 122.;
        }
        if b[1] == 1 {
            self.seat = Seat::Free;
        }
    }
}
impl Cd {
    pub fn turned(&mut self, down: [f32; 3], back: [f32; 3]) {
        self.state.frame = Some([down.map(axis), back.map(axis)]);
        self.rest = false;
    }

    /// It goes into the drawer: a disc that is out comes back into its case.
    pub fn put_back(&mut self) {
        self.state.want = false;
        self.rest = false;
    }
}
