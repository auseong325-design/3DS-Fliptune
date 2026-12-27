// SPDX-License-Identifier: MIT
//! Glass R 2.66 cm, base below y=-2. Key centre (0,-3.5).
//! Tap glass, or press up, to lift nearby snow. The cross turns the glass on its base.
//! Y turns it upside down, and up again. However a hand turns the whole of it (`swung`), snow, water and bubble go with that.
//! Turn the key clockwise to wind, or press A: each press is one more turn. Backwards, or full, it only gives a little.
//! Base tap or X requests another cylinder. While a song plays the first one lets the comb down onto the one that is in, quietly
//! beside the song, and after the last cylinder it is lifted again.
//! A finger at `STAND` or down: the next figure, if `figures`; at `STOOD` or up: the one before. `figure` counts them.
//! Tilt moves gravity.
//! Draw flakes p in 16.16 cm. Bubble is in floating cm.
//! Inversion, platform and key angles are radians.
//! Glass, Wind and Pluck indicate the glass, pawl and tooth. Bubble is the water, Bottom the base on the table, Stop the key that
//! goes no further.
//! Supply the cylinder as sorted comb hits, with its duration and rate.
//! While another song plays the comb is lifted, unless `mix`: the town turns, the tune waits.
//! Lying snow turns with the platform. Snow is kept in the turned glass (`yaw`).
//! Save song and its place, figure and remaining spring, never the particles.
use super::*;
use phys::globe::*;
pub type Globe = Toy<Dome>;
/// Steps without anything new until the water rests; settled snow counts eightfold
const QUIET: u16 = 1600;
/// Height of the axis of the key
pub const KEY: f32 = -3.5;
/// Where the view puts a finger that touches what stands beside it
pub const STAND: [f32; 2] = [99., 99.];
pub const STOOD: [f32; 2] = [-99., 99.];
/// There are so many cylinders.
pub const SONGS: u8 = 2;
/// Turns that the spring takes, and how far the key gives where it goes no further, in radians
pub const FULL: f32 = 5.;
const GIVE: f32 = 0.24;
/// Steps of a quarter that a press of A winds: two times half a turn, the hand changes its grip in between
const TURN: u16 = 210;
/// Whether a finger there is on the base, whose shoulder goes round the glass, and not on the glass
pub fn on_base([x, y]: [f32; 2]) -> bool {
    y < 0.1 * x * x - 1.8
}
pub struct Dome {
    pub snow: phys::globe::Globe,
    pub platform: f32,
    pub key: f32,
    pub angle: f32,
    pub tempo: f32,
    pub wound: f32,
    pub figure: u8,
    pub song: u8,
    pub mix: bool,
    pub figures: bool,
    pub pluck: [f32; 18],
    pub yaw: f32,
    /// What the key gives beside `key`
    pub give: f32,
    nudge: u8,
    stuck: bool,
    notes: [Pluck; 256],
    tooth: [u8; 256],
    count: usize,
    cursor: usize,
    beat: f32,
    length: f32,
    pace: f32,
    auto: u16,
    click: f32,
    /// It was turned upside down
    flip: bool,
    hand: u8,
    /// Where down is, how fast the whole of it turns and how roughly, as it stands: x right, y away, z up
    down: [f32; 3],
    back: [f32; 3],
    spin: [f32; 3],
    jolt: f32,
    quiet: u16,
    gravity: [f32; 3],
    slosh: u8,
}
impl Default for Dome {
    fn default() -> Self {
        let mut snow = phys::globe::Globe::default();
        globe_reset(&mut snow);
        Self {
            snow,
            platform: 0.,
            key: 0.,
            angle: 0.,
            tempo: 0.,
            wound: 0.,
            figure: 0,
            song: 0,
            mix: false,
            figures: false,
            pluck: [0.; 18],
            yaw: 0.,
            give: 0.,
            nudge: 0,
            stuck: false,
            notes: [Pluck::default(); 256],
            tooth: [0; 256],
            count: 0,
            cursor: 0,
            beat: 0.,
            length: 1.,
            pace: 1.,
            auto: 0,
            click: 0.,
            flip: false,
            hand: 0,
            down: [0., 0., -1.],
            back: [0., 1., 0.],
            spin: [0.; 3],
            jolt: 0.,
            quiet: 0,
            gravity: UPRIGHT,
            slosh: 0,
        }
    }
}
impl Toy<Dome> {
    /// The other axis of the hand's frame, away from the eye.
    pub fn back_axis(&mut self, back: [f32; 3]) {
        self.rest &= self.state.back == back;
        self.state.back = back.map(axis);
    }
    pub fn cylinder(&mut self, notes: &[Pluck], length: u16, pace: f32) {
        let s = &mut self.state;
        s.count = notes.len().min(256);
        s.notes[..s.count].copy_from_slice(&notes[..s.count]);
        s.notes[..s.count].sort_unstable_by_key(|n| n.at);
        s.tooth.fill(0);
        comb_file(&s.notes, s.count as i32, &mut [0; 18], &mut s.tooth);
        s.length = length.max(1) as f32;
        s.pace = finite(pace).clamp(0.1, 60.);
        if s.beat >= s.length {
            s.beat = 0.;
        }
        s.cursor = s.notes[..s.count].partition_point(|n| (n.at as f32) < s.beat);
        self.rest = false;
    }
    /// A hand turns the whole of it: where down is now, how fast it turns, in radians per second, and how roughly, 0 to 12. All
    /// three with x to the right, y away and z up as it stands. What was said last goes on.
    pub fn swung(&mut self, down: [f32; 3], spin: [f32; 3], jolt: f32) {
        let s = &mut self.state;
        let was = s.down;
        (s.down, s.spin, s.jolt) = (down.map(finite), spin.map(finite), finite(jolt));
        if s.down != was {
            s.quiet = 0;
        }
        self.rest = false;
    }
    /// It is put on its foot.
    pub fn upright(&mut self) {
        if core::mem::take(&mut self.state.flip) {
            self.rest = false;
        }
    }
    /// Whether there are others for its place in the town
    pub fn figures(&mut self, some: bool) {
        self.state.figures = some;
    }
}
impl Rules for Dome {
    const ID: u8 = 5;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        if i.down {
            self.hand = if i.start == STAND {
                5
            } else if i.start == STOOD {
                4
            } else if on_base(i.start) {
                if i.start[0].abs() < 1. {
                    1
                } else {
                    2
                }
            } else {
                3
            };
        }
        self.flip ^= i.press(Y);
        if i.press(X) || self.hand == 2 && i.tap() {
            let first = t.playing && !self.mix;
            self.mix = t.playing && (first || self.song + 1 < SONGS);
            if !first {
                self.song = (self.song + 1) % SONGS;
                self.count = 0;
                self.beat = 0.;
                self.cursor = 0;
                o.act(Action::Song);
            }
            // a comb that was let down wants to be heard
            if self.mix && self.wound < 0.3 && self.auto == 0 {
                self.auto = TURN;
            }
            o.hit(Sound::Snap, 0.6, 0., 0);
        }
        let next = i.press(DOWN) || self.hand == 5 && i.tap();
        let back = i.press(UP) || self.hand == 4 && i.tap();
        if self.figures && next != back {
            self.figure = if next { self.figure.wrapping_add(1) } else { self.figure.wrapping_sub(1) };
            // whoever reaches in stirs up the snow
            globe_tap(&mut self.snow, 0.6, -1., libm::sincosf(self.yaw));
            self.snow.swirl = self.snow.swirl.max(1.6);
            o.hit(Sound::Bubble, 0.5, 0.2, 0);
            self.quiet = 0;
        }
        if i.press(A) || self.hand == 1 && i.tap() {
            if self.wound + f32::from(self.auto / TURN) < FULL {
                self.auto += TURN;
            } else if self.auto == 0 {
                (self.nudge, self.stuck) = (8, false);
            }
        }
        if self.hand == 3 && i.tap() {
            // the snow lives in the turned glass
            globe_tap(&mut self.snow, i.start[0], i.start[1], libm::sincosf(self.yaw));
            o.hit(Sound::Glass, 0.5, i.start[0] / 3., 0);
            self.quiet = 0;
        }
        let by = if self.hand == 1 { -i.turn(0., KEY) } else { 0. };
        let drag = 0.06 * axis(i.pad[0] + i.cross());
        if !self.figures && i.press(UP) {
            globe_tap(&mut self.snow, 0., 0., libm::sincosf(self.yaw));
            o.hit(Sound::Glass, 0.5, 0., 0);
            self.quiet = 0;
        }
        self.yaw = (self.yaw + drag) % TAU;
        let old = self.angle;
        approach(&mut self.angle, if self.flip { PI } else { 0. }, 0.11);
        for v in &mut self.pluck {
            follow(v, 0., 0.18);
        }
        if self.nudge > 0 {
            self.nudge -= 1;
            follow(&mut self.give, GIVE, 0.4);
        } else if self.hand != 1 {
            follow(&mut self.give, 0., 0.25);
        }
        let mut turned = 0.;
        for _ in 0..4 {
            let mut add = by.max(0.) * 0.25;
            // presses that wait are wound twice as fast
            for _ in 0..1 + (self.auto > TURN) as u8 {
                if self.auto > 0 {
                    self.auto -= 1;
                    if self.auto % (TURN / 2) > 26 {
                        add += TAU / 156.;
                    }
                }
            }
            // out of what it has given, on to the full spring, and there it gives again
            let loose = add.min((-self.give).max(0.));
            self.give += loose;
            add -= loose;
            let room = (FULL - self.wound) * TAU;
            let on = add.min(room);
            self.wound = if add < room { self.wound + on / TAU } else { FULL };
            self.key = (self.key + on) % TAU;
            self.click += on;
            if add > on && self.auto > 0 {
                self.auto = 0;
                (self.nudge, self.stuck) = (8, false);
            }
            let more = add - on + by.min(0.) * 0.25;
            let stiff = if more * self.give > 0. { 1. - unit(self.give.abs() / GIVE) } else { 1. };
            self.give = (self.give + more * stiff).clamp(-GIVE, GIVE);
            if self.click > PI / 6. {
                self.click -= PI / 6.;
                o.hit(Sound::Wind, 0.62 + self.wound * 0.06, 0., 0);
            }
            let run = self.wound > 0. && self.hand != 1 && self.auto == 0;
            follow(
                &mut self.tempo,
                if run { 0.58 + 0.42 * unit(self.wound * 0.83) } else { 0. },
                if run { 0.006 } else { 0.05 },
            );
            if !run && self.tempo < 0.02 {
                self.tempo = 0.;
            }
            if self.tempo >= 0.02 && self.wound > 0. {
                self.wound = (self.wound - self.tempo * DT / 34.).max(0.);
                let on = self.tempo * DT * 14. * PI / 180.;
                self.platform = (self.platform + on) % TAU;
                turned += on;
                self.key = (self.key - self.tempo * DT * TAU / 34.) % TAU;
                // the comb is lifted: no pin touches it, not even the first one
                if t.playing && !self.mix {
                    continue;
                }
                self.beat += self.tempo * self.pace * DT;
                while self.cursor < self.count && self.notes[self.cursor].at as f32 <= self.beat {
                    let k = self.tooth[self.cursor].min(17);
                    self.pluck[k as usize] = 1.;
                    o.hit(Sound::Pluck, if t.playing { 0.32 } else { 0.8 }, (k as f32 - 9.) * 0.04, k);
                    self.cursor += 1;
                }
                if self.beat >= self.length {
                    self.beat -= self.length;
                    self.cursor = 0;
                }
            }
        }
        // one knock where the key goes no further, and none again until it has come back
        if !self.stuck && self.give.abs() > 0.6 * GIVE {
            self.stuck = true;
            o.hit(Sound::Stop, 0.6, 0., 0);
        }
        self.stuck &= self.give.abs() > 0.2 * GIVE;
        let gravity = in_frame(i.ground, self.down, self.back);
        let spin = (self.angle - old) * 60.;
        let song = if t.playing { unit((t.level - 0.08) * 2.4) } else { 0. };
        let turns = self.spin != [0.; 3] || self.jolt > 0.05;
        if i.shake > 0. || drag != 0. || spin != 0. || gravity != self.gravity || song > 0. || turns {
            self.quiet = 0;
        }
        self.gravity = gravity;
        if self.quiet < QUIET {
            let (sin, cos) = libm::sincosf(self.angle);
            let (s, c) = libm::sincosf(self.yaw);
            // from the room into the glass, which stands on its head and is turned on its base; the snow has y up and z to the hand
            let into = |[x, y, z]: [f32; 3]| {
                let (x, up) = (x * cos - z * sin, x * sin + z * cos);
                [x * c + y * s, up, x * s - y * c]
            };
            let [x, y, z] = self.spin;
            let mut spins = into([x, y + spin, z]);
            spins[1] += drag * 60.;
            let before = self.snow.swirl;
            // turned over, all of it is stirred up
            let jolt = i.shake * 10. + spin.abs() * 0.6 + self.jolt * 0.35;
            globe_step(&mut self.snow, &into(gravity), &spins, jolt, song);
            let still = self.snow.lying == SNOW_N && self.snow.swirl < 0.1;
            self.quiet += if still { 8 } else { 1 };
            self.slosh = self.slosh.saturating_sub(1);
            if self.slosh == 0 && self.snow.swirl > before + 0.1 && self.snow.swirl > 1.4 {
                o.hit(Sound::Bubble, 0.2 + self.snow.swirl * 0.1, 0., 0);
                self.slosh = 24;
            }
        }
        if turned > 0. {
            globe_carry(&mut self.snow, turned);
        }
        if self.angle == 0. && old > 0. {
            o.hit(Sound::Bottom, 0.7, 0., 0);
        }
        if i.up {
            self.hand = 0;
        }
    }
    fn idle(&self) -> bool {
        self.quiet >= QUIET
            && self.tempo == 0.
            && self.auto == 0
            && self.nudge == 0
            && self.give == 0.
            && self.pluck == [0.; 18]
    }
    fn encode(&self) -> [u8; 8] {
        let [a, b] = ((self.wound * 1000.) as u16).to_le_bytes();
        let [c, d] = ((self.beat * 100.) as u16).to_le_bytes();
        [self.figure, self.song, self.mix as u8, a, b, c, d, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.figure = b[0];
        self.song = b[1] % SONGS;
        self.mix = b[2] == 1;
        self.wound = u16::from_le_bytes([b[3], b[4]]).min(5000) as f32 / 1000.;
        self.beat = u16::from_le_bytes([b[5], b[6]]) as f32 / 100.;
    }
}
