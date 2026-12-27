// SPDX-License-Identifier: MIT
//! 9 × 9.4 cm disk. The shutter is above y=2, label below centre.
//! On the back turn the hub at the centre, slide the lock at lower left.
//! A flips. X loads/ejects. Hold Y to open, arrows to turn.
//! Draw deck 0..1, disk_y cm and the slot on the SAME rigid transform.
//! Slot centre line y=0.55, hard stop y=5.21. Never add world offsets.
//! The drive masks the disk, not the converse. LED is light.
//! Track 0..79. Seek and Step come only from the head.
//! Film angle and flip radians. Shutter travel cm, lock 0..1.
//! Draw Tune.title. A tap on the label or the shell loads the disk.
//! No writes to the disk. Keep only the lock and the chosen face.
use super::*;
use phys::floppy::*;
pub type Floppy = Toy<Disk>;
pub const INSIDE: f32 = 5.21;
/// The last bit of the way in: the disk pushes the carriage against its spring, until the carriage tips over and falls
pub const STIFF: f32 = 0.42;
const TIPS: f32 = 0.10;
/// A pen that pushes the disk so far towards the drive, cm, has said what it wants
pub const PUSHED: f32 = 1.;
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Drive {
    #[default]
    Idle,
    Approach,
    Insert,
    Read,
    Eject,
    Leave,
}
#[derive(Default)]
pub struct Disk {
    pub drive: Drive,
    pub disk_y: f32,
    pub deck: f32,
    pub press: f32,
    pub light: bool,
    pub head: Head,
    pub shutter: Slide,
    pub film: Film,
    pub flip: f32,
    pub safe: bool,
    pub slider: f32,
    pub sheet: phys::parts::Loose,
    pub tin: phys::parts::Loose,
    flipped: bool,
    v: f32,
    age: u16,
    hand: u8,
    quiet: u8,
    frame: Option<[[f32; 3]; 2]>,
    weight: [f32; 3],
}
impl Disk {
    fn enter(&mut self, d: Drive) {
        self.age = 0;
        self.drive = d;
        self.light = false;
    }
    fn eject(&mut self, o: &mut Events) {
        self.enter(Drive::Eject);
        o.hit(Sound::Open, 0.95, 0.2, 0);
    }
}
impl Disk {
    /// A pen that is drawn from there moves a part: the shutter, on the back the lock and the hub.
    pub fn part(&self, [x, y]: [f32; 2]) -> bool {
        y > 2. || self.flipped && (x < -2.7 && y < -2.8 || dist([x, y]) < 2.)
    }
}
impl Floppy {
    /// The film and metal hub can move within the shell as the hand turns it.
    pub fn held_in(&mut self, down: [f32; 3], back: [f32; 3]) {
        let frame = Some([down.map(axis), back.map(axis)]);
        self.rest &= self.state.frame == frame;
        self.state.frame = frame;
    }
    /// The hand has already turned it over.
    pub fn turn_over(&mut self) {
        self.state.flipped = !self.state.flipped;
        self.state.flip = if self.state.flipped { PI } else { 0. };
        self.rest = false;
    }
}
impl Rules for Disk {
    const ID: u8 = 3;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        use Drive::*;
        if i.down {
            let [x, y] = i.start;
            self.hand = if self.drive != Idle {
                5
            } else if x.abs() > 4.5 || y.abs() > 4.7 {
                0
            } else if y > 2. {
                1
            } else if self.flipped && x < -2.7 && y < -2.8 {
                2
            } else if self.flipped && dist(i.start) < 2. {
                3
            } else if y < 0. {
                4
            } else {
                5
            };
        }
        let pushed = self.drive == Idle && self.hand == 4 && i.drag && i.pos[1] - i.start[1] > PUSHED - 0.01;
        if i.press(X) || pushed || i.tap() && matches!(self.hand, 4 | 5) {
            match self.drive {
                Idle => {
                    self.enter(Approach);
                    self.flipped = false;
                    self.shutter.held = false;
                    self.hand = 0;
                    self.v = 0.;
                    o.hit(Sound::Paper, 0.4, 0., 0);
                }
                Read => self.eject(o),
                Insert => {
                    self.v = 0.;
                    self.enter(Leave);
                }
                _ => {}
            }
        } else if self.drive == Idle {
            if i.press(A) {
                self.flipped = !self.flipped;
            }
            if self.hand == 2 && i.up && !i.cancel {
                self.safe = if i.drag { self.slider >= 0.5 } else { !self.safe };
                o.hit(Sound::Snap, 0.6, -0.5, 2);
            }
            let held = i.key(Y) || self.hand == 1 && i.drag;
            if held && !self.shutter.held {
                self.shutter.hand = self.shutter.x;
            }
            self.shutter.held = held;
            if held {
                self.shutter.hand = (self.shutter.hand
                    + if i.key(Y) {
                        14. / 60.
                    } else if self.flipped {
                        i.delta[0]
                    } else {
                        -i.delta[0]
                    })
                .clamp(0., 1.3);
            }
        }
        if self.hand == 2 && i.drag && i.held {
            self.slider = unit(self.slider - i.delta[1] / 0.42);
        } else {
            follow(&mut self.slider, self.safe as u8 as f32, 0.48);
        }
        approach(&mut self.flip, if self.flipped { PI } else { 0. }, 0.16);
        let [down, back] = self.frame.unwrap_or([[0., 0., -1.], [0., 1., 0.]]);
        let [x, y, z] = in_frame(i.ground, down, back);
        let (s, c) = if self.flip == 0. {
            (0., 1.)
        } else if self.flip == PI {
            (0., -1.)
        } else {
            libm::sincosf(self.flip)
        };
        let weight = [c * x - s * z, y, s * x + c * z];
        if i.shake > 0. || self.weight != weight {
            self.quiet = 0;
            self.weight = weight;
        }
        let mut pull = weight.map(|v| v * 980.);
        pull[2] += i.shake * 3200.;
        let by = if self.hand == 3 {
            i.turn(0., 0.)
        } else if i.key(Y) {
            -0.09 * i.cross()
        } else {
            0.
        };
        for k in 0..4 {
            self.age = self.age.saturating_add(1);
            approach(&mut self.press, 0., DT * 7.);
            if matches!(self.drive, Idle | Leave) {
                // Shake is unsigned. The opening half of the stroke can overcome the preload.
                let h = slide_step(&mut self.shutter, i.shake * 9000., DT);
                if h.shut > 9. {
                    o.hit(Sound::Shut, h.shut / 150., 0.15, 1);
                }
                if h.open > 6. {
                    o.hit(Sound::Stop, h.open / 125., -0.15, 1);
                }
            }
            if k % 2 == 0 {
                film_step(&mut self.film, self.hand == 3 || by != 0., (by * 0.5).clamp(-0.22, 0.22), 2. * DT);
                for (part, s, room, bounce) in
                    [(0, &mut self.sheet, [0.07, 0.07, 0.045], 0.05), (1, &mut self.tin, [0.018, 0.016, 0.006], 0.4)]
                {
                    if self.quiet > 30 {
                        continue;
                    }
                    let h = phys::parts::loose_step(s, &pull, &room, bounce, DT * 2.);
                    if h > 15. && i.shake > 0. {
                        o.hit(Sound::Knock, h / 80., 0., part);
                    }
                }
            }
            match self.drive {
                Idle => {}
                Approach => {
                    follow(&mut self.deck, 1., 0.035);
                    follow(&mut self.disk_y, -4.4, 0.035);
                    if self.age > 130 {
                        self.enter(Insert);
                    }
                }
                Insert => {
                    follow(&mut self.deck, 1., 0.05);
                    let left = INSIDE - self.disk_y;
                    let (speed, grip) = match left {
                        l if l > STIFF => (26., 0.03),
                        l if l > TIPS => (1.2, 0.10),
                        _ => (40., 0.20),
                    };
                    follow(&mut self.v, speed, grip);
                    self.disk_y += self.v * DT;
                    if left > STIFF && INSIDE - self.disk_y <= STIFF {
                        o.hit(Sound::Stop, 0.5, 0., 1);
                    }
                    if self.disk_y >= INSIDE {
                        self.disk_y = INSIDE;
                        self.deck = 1.;
                        self.v = 0.;
                        self.shutter.x = 1.3;
                        self.shutter.v = 0.;
                        self.enter(Read);
                        head_start(&mut self.head, t.id | 1);
                        o.hit(Sound::Snap, 0.95, 0., 0);
                    }
                }
                Read if self.age >= 84 => {
                    self.light = true;
                    match head_step(&mut self.head, DT) {
                        HEAD_SEEK => o.hit(Sound::Seek, 0.8, 0.05, self.head.track as u8),
                        HEAD_STEP => o.hit(Sound::Step, 0.55, 0.05, self.head.track as u8),
                        HEAD_DONE => self.eject(o),
                        _ => {}
                    }
                }
                Read => {}
                Eject => {
                    if self.age < 3 {
                        self.press = 1.;
                    }
                    if self.age > 7 {
                        self.v = (self.v + ((INSIDE - 2.2 - self.disk_y) * 1500. - self.v * 34.) * DT).clamp(-90., 90.);
                        self.disk_y = (self.disk_y + self.v * DT).min(INSIDE);
                    }
                    if self.age > 132 {
                        self.enter(Leave);
                        self.shutter.x = 1.05;
                    }
                }
                Leave => {
                    follow(&mut self.disk_y, 0., 0.045);
                    if self.disk_y < 2. {
                        follow(&mut self.deck, 0., 0.035);
                    }
                    if self.deck < 0.012 && self.disk_y.abs() < 0.02 {
                        self.deck = 0.;
                        self.disk_y = 0.;
                        self.enter(Idle);
                        o.hit(Sound::Stop, 0.4, 0., 0);
                    }
                }
            }
        }
        if i.up {
            self.hand = 0;
            self.shutter.held = i.key(Y) && self.drive == Idle;
        }
        self.quiet = self.quiet.saturating_add(1);
        if self.quiet == 31 {
            self.sheet.v = [0.; 3];
            self.tin.v = [0.; 3];
        }
    }
    fn idle(&self) -> bool {
        self.drive == Drive::Idle
            && self.shutter.x == 0.
            && self.shutter.v == 0.
            && self.film.w == 0.
            && self.flip == if self.flipped { PI } else { 0. }
            && self.slider == self.safe as u8 as f32
            && self.quiet > 30
            && self.press == 0.
    }
    fn encode(&self) -> [u8; 8] {
        [self.safe as u8, self.flipped as u8, 0, 0, 0, 0, 0, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.safe = b[0] == 1;
        self.flipped = b[1] == 1;
        self.slider = self.safe as u8 as f32;
        self.flip = if self.flipped { PI } else { 0. };
    }
}
