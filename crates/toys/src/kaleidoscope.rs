// SPDX-License-Identifier: MIT
//! A kaleidoscope seen from the end that is turned: a brass ring, and in it the disc with the cover behind glass.
//! The pen turns the ring outside of `GLASS`, and pushes the disc under the glass inside of it, until its rim meets the ring. The
//! circle pad turns the ring, to the right clockwise, the arrows push the disc, A gives the ring a turn. Nothing here touches the
//! song.
//! Ring and disc are one and stop with the hand, or run on when it leaves them in a movement. Nine loose pieces of glass (`PIECES`)
//! lie between the disc and the glass. The disc takes them along; each notch of the ring shakes loose the one that
//! has come highest, and it falls across the picture, down the way a console leans. A heap that was carried too far to one side
//! tips over and slides back as a whole. When it leans more, or when the thing is turned in the hand, they fall to that
//! side, lie on the rim and on each other, and click where they meet. A tap next to them knocks them away.
//! They fill more than a third of the ring, and the prism with its three mirrors reaches almost to its rim: however the pieces
//! lie, there is glass before the mirrors. The prism stands still in the middle. `spot` says which place of the cover lies at a point of the end,
//! `wedge` what the prism sees: one triangle, turned over for every second of its images.
use super::*;
pub type Kaleidoscope = Toy<Prism>;

/// Measures in cm: the glass, the outside of the ring, from the axis to a corner of the prism
pub const GLASS: f32 = 1.90;
pub const RING: f32 = 2.60;
pub const PRISM: f32 = 1.65;
/// So wide is the whole cover on the disc, and so far may its middle be from that of the glass, by its width
pub const COVER: f32 = 7.2;
const AWAY: f32 = 0.23;
/// The pieces: how large in cm, from the middle to the corner that is farthest from it, and at which `place` they lie at first
pub const PIECES: [(f32, usize); 9] =
    [(0.58, 11), (0.52, 13), (0.54, 12), (0.40, 10), (0.58, 14), (0.46, 2), (0.52, 8), (0.52, 15), (0.62, 1)];
/// Nearer to the axis than this a finger on the ring turns it less, and not at all in the middle, where a small way is half a turn.
const LEVER: f32 = 1.;
/// Radians per second: at most when it runs by itself, at least when the hand leaves it, by the pad and by A
const FAST: f32 = 8.;
const SLOW: f32 = 1.;
const PAD: f32 = 4.5;
const PUSH: f32 = 6.5;
/// From one notch of the ring to the next
const NOTCH: f32 = TAU / 20.;
/// How much of a piece is met by the others and by the rim: its corners go over and under them, so a heap is a little less wide
const MEETS: f32 = 0.70;
const RIM: f32 = 0.85;
/// Two that are pressed together, or one and the ring, hold each other by so much of what presses them
const RUBS: f32 = 0.3;
/// cm/s^2. How fast they would fall if nothing held them, by the lean of the console, by its usual slope, and what holds a piece
/// that lies: an uneven number a little more, so no two of them move alike
const FALLS: f32 = 220.;
const SLOPE: f32 = 55.;
const GRIP: f32 = 70.;
/// cm above the middle: a lower one stays where the disc holds it
const HIGH: f32 = 0.3;
/// cm that the disc carries the middle of the heap to one side until all of it tips over and slides back
const TIPS: f32 = 0.42;
/// So loose does a notch shake those that stay where they are
const SHAKES: f32 = 0.4;
/// Whoever has come no further than this in `STILL` steps lies still
const LIES: f32 = 0.05;
/// Places in which a piece is put away
const PLACES: usize = 16;
/// Steps after the last place of the finger until the ring goes on without it. One is left out when a picture took two steps.
const GONE: u8 = 2;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: [f32; 2],
    /// How it lies, in radians
    pub angle: f32,
    /// cm/s
    pub speed: [f32; 2],
    /// A notch has shaken it: 1 at once, then less
    loose: f32,
}
/// Place `n` of those in which it is put away: like the seeds of a sunflower, all equally far from each other
fn place(n: usize) -> [f32; 2] {
    let far = (GLASS - 0.45) * libm::sqrtf((n as f32 + 0.5) / PLACES as f32);
    let (s, c) = libm::sincosf(n as f32 * 2.399_963);
    [far * c, far * s]
}
/// Piece `k` at place `n`: it lies in a different way at each of them.
fn lies(n: usize, k: usize) -> Piece {
    Piece { at: place(n), angle: (n * 7 + k * 5) as f32 % TAU, ..Piece::default() }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum Hand {
    #[default]
    None,
    Disc,
    Ring,
}
pub struct Prism {
    pub ring: f32,
    pub speed: f32,
    pub pieces: [Piece; PIECES.len()],
    /// The place of the cover that lies in the middle, 0 to 1 from its upper left corner
    pub centre: [f32; 2],
    pub cover: u32,
    /// Where the weight goes as it is turned in the hand: right, up, towards the eye of who turns the ring
    down: [f32; 3],
    back: [f32; 3],
    /// Steps since a piece has moved on from `mark`, and the pull that all of them lie still in
    still: u8,
    mark: [[f32; 2]; PIECES.len()],
    lain: [f32; 2],
    hand: Hand,
    /// How fast the hand turned the ring in the last steps, and since the finger was seen last: how many steps, and how far the
    /// ring has gone on in them
    thrown: f32,
    since: f32,
    ahead: f32,
    /// How far it has turned since the last notch
    run: f32,
    /// The rim of the disc meets the ring
    met: bool,
    uv: [[f32; 2]; 3],
    /// Steps until the next notch and the next piece may be heard
    wait: [u8; 3],
}
impl Default for Prism {
    fn default() -> Self {
        let mut p = Self {
            ring: 0.,
            speed: 0.,
            pieces: core::array::from_fn(|k| lies(PIECES[k].1, k)),
            centre: [0.5; 2],
            cover: 0,
            down: [0., 0., -1.],
            back: [0., 1., 0.],
            still: STILL,
            mark: [[0.; 2]; PIECES.len()],
            lain: [0.; 2],
            hand: Hand::None,
            thrown: 0.,
            since: 0.,
            ahead: 0.,
            run: 0.,
            met: false,
            uv: [[0.; 2]; 3],
            wait: [0; 3],
        };
        p.update();
        p
    }
}
impl Prism {
    fn update(&mut self) {
        let turn = libm::sincosf(self.ring);
        const X: f32 = PRISM * 0.866_025_4;
        self.uv = [[0., PRISM], [-X, -PRISM / 2.], [X, -PRISM / 2.]].map(|p| self.spot(p, turn));
    }
    /// The place of the cover at a point of the end. `turn`: sine and cosine of `ring`
    pub fn spot(&self, [x, y]: [f32; 2], (s, c): (f32, f32)) -> [f32; 2] {
        [self.centre[0] + (x * c + y * s) / COVER, self.centre[1] - (y * c - x * s) / COVER]
    }
    /// What the corners of image `k` show: the upper corner of the prism, the left and the right one
    pub fn wedge(&self, k: usize) -> [[f32; 2]; 3] {
        let mut uv = self.uv;
        if k & 1 != 0 {
            uv.swap(1, 2);
        }
        uv
    }
    /// The disc goes along with the finger until its edge is near.
    fn shove(&mut self, [x, y]: [f32; 2], o: &mut Events) {
        if [x, y] == [0.; 2] {
            return;
        }
        let (s, c) = libm::sincosf(self.ring);
        let by = [-(x * c + y * s) / COVER, (y * c - x * s) / COVER];
        for (at, by) in self.centre.iter_mut().zip(by) {
            *at = (*at + by).clamp(0.5 - AWAY, 0.5 + AWAY);
        }
        let far = self.centre.iter().fold(0f32, |far, v| far.max((v - 0.5).abs()));
        if far >= AWAY && !self.met {
            o.hit(Sound::Bottom, 0.3, x.signum() * 0.3, 0);
        }
        self.met = far >= AWAY || self.met && far > AWAY - 0.01;
    }
    /// The ring goes with the finger. When that is gone, it goes on as it was sent, also in the steps before this is certain.
    fn hold(&mut self, i: &Input) {
        self.since += 1.;
        if i.up {
            self.speed = if i.cancel || self.thrown.abs() < SLOW { 0. } else { self.thrown.clamp(-FAST, FAST) };
        } else if i.quiet >= GONE {
            self.thrown *= 0.93;
            self.speed = if self.thrown.abs() < SLOW { 0. } else { self.thrown.clamp(-FAST, FAST) };
            self.ahead += self.speed * STEP;
        } else {
            let near = dist(i.pos) / (LEVER * LEVER);
            let by = i.turn(0., 0.) * near.min(1.);
            if i.quiet == 0 {
                self.thrown += (by / (STEP * self.since) - self.thrown) * 0.4;
                self.since = 0.;
            }
            self.speed = (by - self.ahead) / STEP;
            self.ahead = 0.;
        }
    }
    /// A tap at `p`: what lies near it jumps away from it.
    fn knock(&mut self, p: [f32; 2]) {
        for (k, piece) in self.pieces.iter_mut().enumerate() {
            let off = [piece.at[0] - p[0], piece.at[1] - p[1]];
            let (far, other) = (dist(off), if k % 2 == 0 { 1.2 } else { -1.2 });
            let hard = 15. / ((1. + 3. * far) * (libm::sqrtf(far) + 0.05));
            piece.speed[0] += off[0] * hard - off[1] * other;
            piece.speed[1] += off[1] * hard + off[0] * other;
        }
        self.still = 0;
    }
    /// Where they want to fall now, cm/s^2
    fn pull(&self, i: &Input) -> ([f32; 2], f32) {
        // The ring lies almost flat on the mat. On the other pane
        // there is no friction from the turning disc.
        let [x, y, z] = in_frame(i.ground, self.down, self.back);
        ([x * FALLS, y * FALLS + z * SLOPE], z)
    }
    /// Pieces that lie in each other or in the ring make way, and what is pressed together holds each other. `from`: where the disc
    /// alone has taken them in this step. `click`: how deep the hardest one was so far, where, and what met what
    fn meet(&mut self, from: &[[f32; 2]; PIECES.len()], click: &mut (f32, f32, u8)) {
        let on = |p: &Piece, k: usize| [p.at[0] - from[k][0], p.at[1] - from[k][1]];
        // so far back along each other, at most by what presses them
        let rub =
            |by: [f32; 2], way: [f32; 2], deep: f32| (by[1] * way[0] - by[0] * way[1]).clamp(-RUBS * deep, RUBS * deep);
        for k in 0..self.pieces.len() {
            for n in 0..k {
                let [a, b] = [self.pieces[n], self.pieces[k]];
                let (ra, rb) = (PIECES[n].0, PIECES[k].0);
                let (off, near) = ([b.at[0] - a.at[0], b.at[1] - a.at[1]], MEETS * (ra + rb));
                let far = dist(off);
                if far >= near * near {
                    continue;
                }
                let far = libm::sqrtf(far);
                let way = if far > 0.01 { off.map(|v| v / far) } else { [1., 0.] };
                // the lighter one gives way
                let part = rb * rb / (ra * ra + rb * rb);
                let (deep, [ax, ay], [bx, by]) = (near - far, on(&a, n), on(&b, k));
                let rub = rub([ax - bx, ay - by], way, deep);
                let push = [way[0] * deep - way[1] * rub, way[1] * deep + way[0] * rub];
                for m in 0..2 {
                    self.pieces[n].at[m] -= push[m] * part;
                    self.pieces[k].at[m] += push[m] * (1. - part);
                }
                if deep > click.0 {
                    *click = (deep, a.at[0], (PAIR + k) as u8);
                }
            }
        }
        for (k, p) in self.pieces.iter_mut().enumerate() {
            let (far, most) = (libm::sqrtf(dist(p.at)), GLASS - PIECES[k].0 * RIM);
            if far > most {
                let way = p.at.map(|v| v / far);
                let deep = far - most;
                let rub = rub(on(p, k), way, deep);
                p.at = [way[0] * most + way[1] * rub, way[1] * most - way[0] * rub];
                if deep > click.0 {
                    *click = (deep, p.at[0], k as u8);
                }
            }
        }
    }
    fn fall(&mut self, i: &Input, o: &mut Events) {
        let (pull, normal) = self.pull(i);
        let other = |a: [f32; 2], b: [f32; 2]| dist([a[0] - b[0], a[1] - b[1]]);
        if self.speed != 0. || i.shake > 0. || other(pull, self.lain) > 9. {
            (self.still, self.lain) = (0, pull);
        }
        if self.still >= STILL {
            self.pieces.iter_mut().for_each(|p| p.speed = [0.; 2]);
            return;
        }
        // how hard the hardest click of this step is, where, and what met what
        let mut click = (0., 0., 0u8);
        // Weight normal to the glass supplies the friction. The smooth
        // outer pane holds less than the disc underneath the pieces.
        let drag = if normal > 0. { 0.35 + 0.15 * normal } else { 0.35 - 0.65 * normal };
        let turn = self.speed;
        let (sin, cos) = libm::sincosf(turn * STEP);
        let mut from = [[0.; 2]; PIECES.len()];
        for (k, p) in self.pieces.iter_mut().enumerate() {
            if i.shake > 0. {
                let (s, c) = libm::sincosf(p.angle + k as f32 * 2.4);
                p.speed = [p.speed[0] + c * i.jerk() * 26., p.speed[1] + s * i.jerk() * 26.];
            }
            p.loose *= 0.96;
            let grip = drag * GRIP * (1. + 0.05 * k as f32) * (1. - 0.9 * p.loose);
            // the disc under it goes along with the ring
            let disc = |at: [f32; 2]| [-turn * at[1], turn * at[0]];
            let under = disc(p.at);
            let mut slip = [0, 1].map(|n| p.speed[n] + pull[n] * STEP - under[n]);
            let fast = libm::sqrtf(dist(slip));
            let kept = if fast > 0. { (1. - grip * STEP / fast).max(0.) * 0.985 } else { 0. };
            slip = slip.map(|v| v * kept);
            p.angle += (turn + (slip[0] - slip[1]) * 0.8) * STEP;
            p.angle -= whole_turn(p.angle);
            // round with the disc, not along its tangent: that would carry it outwards
            let [x, y] = p.at;
            from[k] = [x * cos - y * sin, x * sin + y * cos];
            p.at = [0, 1].map(|n| from[k][n] + slip[n].clamp(-60., 60.) * STEP);
        }
        // more than once: what one makes way for lies on the next one
        (0..6).for_each(|_| self.meet(&from, &mut click));
        // as fast as they have come on, beside that of the disc
        for (p, from) in self.pieces.iter_mut().zip(&from) {
            let under = [-turn * p.at[1], turn * p.at[0]];
            p.speed = [0, 1].map(|n| under[n] + (p.at[n] - from[n]) / STEP);
        }
        // A knock on the brass rim and a clink between two pieces can sound together.
        let voice = 1 + usize::from(click.2 as usize >= PAIR);
        // what only leans on something is not heard, and in a ring that turns fast only the hard ones are
        click.0 = click.0 / STEP - libm::sqrtf(dist(pull)) * STEP;
        if click.0 > 0.7 + 0.75 * turn.abs() && self.wait[voice] == 0 {
            o.hit(Sound::Glass, unit(0.05 + click.0 * 0.04), click.1 * 0.35, click.2);
            self.wait[voice] = 4;
        }
        // in a heap they push each other for ever: whoever comes no further lies
        let far = self.pieces.iter().zip(&self.mark).fold(0f32, |far, (p, m)| far.max(other(p.at, *m)));
        if far > LIES * LIES {
            (self.mark, self.still) = (self.pieces.map(|p| p.at), 0);
        } else {
            self.still += 1;
        }
    }
}
/// `Event::part` of a piece that meets another one is its number and this, else it has met the ring.
pub const PAIR: usize = 16;
/// Steps
const STILL: u8 = 30;
impl Toy<Prism> {
    /// The other axis of the hand's frame, away from the eye.
    pub fn back_axis(&mut self, back: [f32; 3]) {
        self.rest &= self.state.back == back;
        self.state.back = back.map(axis);
    }
    /// It is turned in the hand. Where its weight goes now: right, up, and to the end with the ring; 0, 0, -1 as it stands
    pub fn turned(&mut self, down: [f32; 3]) {
        let down = if down[2] < -0.9998 { [0., 0., -1.] } else { down.map(axis) };
        self.rest &= down == self.state.down;
        self.state.down = down;
    }
}
const STEP: f32 = 1. / 60.;
/// What has to be taken away for an angle between 0 and a full turn
fn whole_turn(a: f32) -> f32 {
    if a >= TAU {
        TAU
    } else if a < 0. {
        -TAU
    } else {
        0.
    }
}
impl Rules for Prism {
    const ID: u8 = 12;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        self.cover = t.id;
        if i.down {
            self.hand = match dist(i.start) {
                r if r < GLASS * GLASS => Hand::Disc,
                r if r < (RING + 0.8) * (RING + 0.8) => Hand::Ring,
                _ => Hand::None,
            };
            // heard and felt when the pen comes down, not when it leaves
            match self.hand {
                Hand::Disc => {
                    o.hit(Sound::Tap, 0.5, i.start[0] * 0.2, 0);
                    self.knock(i.start);
                }
                Hand::Ring => {
                    o.hit(Sound::Knock, 0.4, i.start[0] * 0.2, 0);
                    (self.thrown, self.since, self.ahead) = (0., 0., 0.);
                }
                Hand::None => {}
            }
        }
        if self.hand == Hand::Disc {
            self.shove(i.delta, o);
        }
        let push = [i.cross(), i.key(UP) as i32 as f32 - i.key(DOWN) as i32 as f32];
        self.shove(push.map(|v| v * 2.2 * STEP), o);
        if self.hand == Hand::Ring {
            // whoever holds it cannot push it at the same time
            self.hold(i);
        } else if i.press(A) {
            self.speed = -PUSH;
        } else if i.pad[0] != 0. {
            follow(&mut self.speed, -i.pad[0] * PAD, 0.25);
        } else {
            self.speed *= 0.93;
            approach(&mut self.speed, 0., 0.05);
        }
        if i.up {
            self.hand = Hand::None;
        }
        if i.cancel {
            self.speed = 0.;
        }
        self.wait = self.wait.map(|w| w.saturating_sub(1));
        self.ring += self.speed * STEP;
        // one notch after the other: a pen that trembles on the edge of one is not heard
        self.run += self.speed * STEP;
        if self.run.abs() >= NOTCH && self.wait[0] == 0 {
            o.hit(Sound::Tooth, 0.35 + self.speed.abs() * 0.08, 0., 0);
            self.wait[0] = 4;
            let (pull, _) = self.pull(i);
            let up = libm::sqrtf(dist(pull)).max(1.);
            let high = |p: &Piece| -(p.at[0] * pull[0] + p.at[1] * pull[1]) / up;
            let aside = self.pieces.iter().map(|p| p.at[0] * pull[1] - p.at[1] * pull[0]).sum::<f32>() / up;
            // the one that has come highest, unless it is on its way already
            let held = (0..PIECES.len()).filter(|&k| self.pieces[k].loose < 0.5);
            let first = held.max_by(|&a, &b| high(&self.pieces[a]).total_cmp(&high(&self.pieces[b])));
            let first = first.filter(|&k| high(&self.pieces[k]) > HIGH);
            let all = if aside.abs() > TIPS * PIECES.len() as f32 { 1. } else { SHAKES };
            for (k, p) in self.pieces.iter_mut().enumerate() {
                p.loose = if first == Some(k) { 1. } else { p.loose.max(all) };
            }
            self.run %= NOTCH;
        }
        self.ring -= whole_turn(self.ring);
        self.fall(i, o);
        self.update();
    }
    fn idle(&self) -> bool {
        self.speed == 0. && self.still >= STILL
    }
    fn encode(&self) -> [u8; 8] {
        // to the nearest step, or it creeps each time it is put away
        let near = |v: f32| libm::roundf(v) as u64;
        // four bits for where each piece lies: the nearest place that no other one has
        let mut taken = 0u32;
        let lie = self.pieces.iter().fold(0u64, |all, p| {
            let n = free(taken, p.at);
            taken |= 1 << n;
            all << 4 | n as u64
        });
        let ring = near(self.ring * (RINGS as f32 / TAU)) % RINGS;
        (lie << 28 | ring << 16 | near(self.centre[0] * 200.) << 8 | near(self.centre[1] * 200.)).to_le_bytes()
    }
    fn decode(&mut self, b: [u8; 8]) {
        let b = u64::from_le_bytes(b);
        self.ring = (b >> 16 & (RINGS - 1)) as f32 * (TAU / RINGS as f32);
        self.centre = [b >> 8, b].map(|v| ((v & 255) as f32 / 200.).clamp(0.5 - AWAY, 0.5 + AWAY));
        let mut taken = 0u32;
        for (k, p) in self.pieces.iter_mut().enumerate() {
            // a damaged one may name a place twice
            let n = free(taken, place((b >> (28 + 4 * (PIECES.len() - 1 - k)) & 15) as usize));
            taken |= 1 << n;
            *p = lies(n, k);
        }
        self.still = STILL;
        self.update();
    }
}
/// Steps of a full turn in which it is put away
const RINGS: u64 = 4096;
/// The nearest place to `at` that is not `taken`
fn free(taken: u32, at: [f32; 2]) -> usize {
    let far = |n: usize| {
        let [x, y] = place(n);
        dist([x - at[0], y - at[1]])
    };
    let free = (0..PLACES).filter(|n| taken >> n & 1 == 0);
    free.min_by(|a, b| far(*a).total_cmp(&far(*b))).unwrap_or(0)
}
