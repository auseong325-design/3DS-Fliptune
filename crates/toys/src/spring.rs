// SPDX-License-Identifier: MIT
//! x ±7.2 cm, y up from the desk. Grab the nearest coil end first.
//! Raise and release quickly to pour, hold until planted for a bow. A tap or a shake makes it hop.
//! Up lifts an end, on the desk until the other one hangs free; arrows and pad carry it. A right, Y left, and back again where the desk ends.
//! X, or a tap on what leads on (a finger at `BOX`), changes desk, endless stairs and two hands.
//! Down, or a tap on the cover beside it (a finger at `COVER`), dyes it with the song, and once more takes the colour out.
//! On stairs A or a swing across a tread queues eight steps and Y stops after landing.
//! In palms lift either hand with a finger. A lifts the right hand and Y the left: all of it goes over and stays there; the
//! same button once more brings them level. Arrows, pad and tilt pour it the way they point as long as they are held.
//! Beside the stairs and the hands a finger turns the view, about the upright axis and up and down; let go, it runs on a little.
//! Left alone it sways with the music.
//! Draw 24 coils through 13 bars b in 16.16 cm and radians.
//! Rebase the stairs and camera by the change in base together.
//! Clack names a link, Fall the desk, Step a stair.
//! Only the place, stack location, best walk and dye persist.
use super::*;
use phys::spring::*;
pub type SpringToy = Toy<Walker>;
/// Where the view puts a finger that touches the box it came in
pub const BOX: [f32; 2] = [99., 99.];
/// The same for the card with the cover of the song
pub const COVER: [f32; 2] = [99., 98.];
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub enum Place {
    #[default]
    Desk,
    Stairs,
    Palms,
}
pub struct Walker {
    pub spring: Spring,
    pub place: Place,
    pub base: i32,
    pub best: u32,
    pub yaw: f32,
    /// How much more from above than usual it is looked at, in radians
    pub over: f32,
    /// The view runs on: what yaw and over get in a step
    runs: [f32; 2],
    pub dyed: bool,
    boxed: bool,
    tip: f32,
    hand: Option<usize>,
    /// What the finger came down on: a bar, or in the palms a hand
    bar: i32,
    /// It came down beside all of that: it turns the view
    looks: bool,
    /// From the finger to what it holds
    grab: [f32; 2],
    /// How far a held end may go to either side, as wide as the picture
    reach: [f32; 2],
    by_key: bool,
    /// The hand that a button has lifted, as a tip: -1 the right one, 1 the left one
    pass: f32,
    /// How far it sways with what plays, and where in that it is, in radians
    pub sway: f32,
    pub swing: f32,
    /// The button or the pad is held up
    up: bool,
    /// How the console leant when that was last felt
    leant: [f32; 2],
    queue: i32,
    way: i32,
    /// Substeps until the next thud, and until the next clack
    quiet: u8,
    wait: u8,
    /// The same for each coil: one that chatters is heard once
    rang: [u8; 12],
    /// Frames until a shake is felt again
    shaken: u8,
    /// Steps for which it has stood on stairs that lean; and it has fallen off them, because everything is upside down
    tips: u8,
    /// Frames left to let go of a forward swing before it counts as a placement
    toss: u8,
    pub off: bool,
    /// Steps since the hands stood still, and since the coils in them did
    calm: u8,
    still: u8,
    /// Coils that only settle make no sound
    lively: bool,
}
impl Default for Walker {
    fn default() -> Self {
        let mut spring = Spring::default();
        spring_reset(&mut spring, 0);
        Self {
            spring,
            place: Place::Desk,
            base: 0,
            best: 0,
            yaw: 0.,
            over: 0.,
            runs: [0.; 2],
            dyed: false,
            boxed: false,
            tip: 0.,
            hand: None,
            bar: -1,
            looks: false,
            grab: [0.; 2],
            reach: [-6., 6.],
            by_key: false,
            pass: 0.,
            sway: 0.,
            swing: 0.,
            up: false,
            leant: [0., -1.],
            queue: 0,
            way: 1,
            quiet: 0,
            wait: 0,
            rang: [0; 12],
            shaken: 0,
            tips: 0,
            toss: 0,
            off: false,
            calm: 0,
            still: 0,
            lively: true,
        }
    }
}
/// So high goes an end that a button lifts: on the desk all of it hangs. And how much of that in a step
const HIGH: f32 = 16.5;
const STEP_HIGH: f32 = 7.2;
const RISES: f32 = 0.13;
/// Depth foreshortened onto the lower screen (tan of its 0.42 rad tilt).
const DEPTH: f32 = 0.45;
/// The console leans otherwise than when the stack went to sleep: it feels that.
const LEANS: f32 = 0.035;
/// So far the stairs lean before it tips over by itself, and so far everything is turned over before it falls off them: directions
/// of the ground, to the right and up
const TIPS: f32 = 0.55;
const UPWARDS: f32 = 0.35;
/// How far the eye goes round, and up and down: the chest against its wall and the mat with the box are seen from the front.
/// Farther to the left or above the chest would end within the picture, and more of its drawers be seen than can be drawn in time.
const STAIRS: [[f32; 2]; 2] = [[-0.05, 0.45], [-0.22, 0.0]];
const DESK: [[f32; 2]; 2] = [[-0.95, 1.35], [-0.22, 0.30]];
/// Radians for a centimetre of the finger, and what a view that was let go keeps of its pace in a step
const LOOKS: [f32; 2] = [0.14, -0.09];
const RUNS_ON: f32 = 0.9;
/// How near the two hands come to each other, and where they rest
const APART: f32 = 4.7;
const HOME: [f32; 2] = [-2.7, 2.7];
/// Where the lower screen looks on the desk when the middle of the spring is there: a little beside it, but never past it
pub fn beside(mid: f32) -> f32 {
    let far = (mid.abs() * 0.35).max(mid.abs() - 3.1);
    far.copysign(mid)
}
fn cm(v: i32) -> f32 {
    v as f32 / 65536.
}
/// Where the finger wants what it holds. One that flicks over the box or the card in its first moment is not there.
fn finger(i: &Input, grab: [f32; 2]) -> [f32; 2] {
    let at = if i.pos == BOX || i.pos == COVER { i.start } else { i.pos };
    [at[0] + grab[0], at[1] + grab[1]]
}
impl SpringToy {
    /// Keep measuring a stroke in the frame in which it began, even when a drawer passes under it.
    pub fn tracking(&self) -> bool {
        self.input.held && ![BOX, COVER].contains(&self.input.start)
    }
}
impl Walker {
    /// No hand has hold of it
    pub fn free(&self) -> bool {
        self.hand.is_none()
    }
    /// The hand below or beside which a finger is
    fn palm(&self, at: [f32; 2]) -> Option<usize> {
        let far = |k: usize| [at[0] - cm(self.spring.hand[k].x), at[1] - cm(self.spring.hand[k].y)];
        let on = |k: usize| far(k)[0].abs() < 2.6 && (-2.0..1.5).contains(&far(k)[1]);
        let k = usize::from(far(1)[0].abs() < far(0)[0].abs());
        (self.place == Place::Palms && on(k)).then_some(k)
    }
    /// The bar that a finger there takes, or in the palms the hand
    pub fn takes(&self, at: [f32; 2]) -> Option<i32> {
        // A foreshortened ring covers an ellipse. Prefer an end only inside its own outline.
        let s = &self.spring;
        let mut best = None;
        let mut near = f32::MAX;
        for (i, b) in s.b.iter().enumerate() {
            let (x, y) = (at[0] - cm(b.x), at[1] - cm(b.y));
            let (c, sin) = (cm(s.c[i]), cm(s.s[i]));
            let across = y * c - x * sin;
            let along = (x * c + y * sin).abs();
            let height = (along - 0.13).max(0.);
            let depth = DEPTH * sin;
            if across.abs() > 1.75 || height * height > (1.75 * 1.75 - across * across) * depth * depth {
                continue;
            }
            let score = along - if i == 0 || i == 12 { 0.9 } else { 0. };
            if score < near {
                near = score;
                best = Some(i as i32);
            }
        }
        if self.place == Place::Palms {
            let near = |k: usize| (at[0] - cm(self.spring.hand[k].x)).abs();
            return self.palm(at).map(|k| k as i32).or(best.map(|_| i32::from(near(1) < near(0))));
        }
        best
    }
    /// The view turns so far.
    fn look(&mut self, by: [f32; 2]) {
        let most = if self.place == Place::Stairs { STAIRS } else { DESK };
        self.yaw = (self.yaw + by[0]).clamp(most[0][0], most[0][1]);
        self.over = (self.over + by[1]).clamp(most[1][0], most[1][1]);
    }
    /// It feels what plays while nothing else moves it, and comes to stand when that stops.
    fn sways(&mut self, t: &Tune<'_>) {
        let calm = self.waits() && self.place != Place::Palms;
        let to = if t.playing && calm { (t.level * 0.42 + t.beat * 0.10).clamp(0., 0.5) } else { 0. };
        self.sway += (to - self.sway) * if calm { 0.04 } else { 0.2 };
        if to == 0. && self.sway < 0.004 {
            (self.sway, self.swing) = (0., 0.);
        }
        self.swing = (self.swing + 0.105 + 0.05 * t.beat.clamp(0., 1.)) % TAU;
    }
    /// It does not pour, and nobody pours it
    pub fn waits(&self) -> bool {
        self.free() && self.queue == 0 && !self.spring.lift && self.spring.pour == 0
    }
    fn setup(&mut self, p: Place, x: i32) {
        // a button that is still held began in the other place
        *self = Self { place: p, best: self.best, dyed: self.dyed, up: self.up, ..Default::default() };
        let s = &mut self.spring;
        if p == Place::Palms {
            spring_palms(s, fx(-2.7), fx(4.2), fx(2.7), fx(1.2));
            self.tip = 0.58;
        } else {
            s.stairs = p == Place::Stairs;
            s.left = fx(-2.2);
            s.deep = fx(4.4);
            s.high = fx(2.2);
            spring_reset(s, if s.stairs { 0 } else { x });
        }
    }
    /// It hops: with 1 it opens by about a centimetre and falls together again
    fn hop(&mut self, power: f32, side: f32) {
        toss(&mut self.spring, fx(52. * power), fx(14. * power * side));
        (self.calm, self.still) = (0, 0);
    }
    /// Two mittens: the finger moves one, buttons, pad and tilt tip them, and let go they come back
    fn palms(&mut self, i: &Input, o: &mut Events) {
        let s = &mut self.spring;
        let was = [0, 1].map(|k| [cm(s.hand[k].x), cm(s.hand[k].y)]);
        let mut to = was;
        if i.drag && self.hand.is_none() && self.bar >= 0 {
            let k = self.bar as usize;
            self.hand = Some(k);
            self.grab = [was[k][0] - i.start[0], was[k][1] - i.start[1]];
            o.hit(Sound::Tap, 0.4, i.start[0] * 0.15, 0);
        }
        if i.up {
            self.hand = None;
        }
        let arrows = (i.key(RIGHT) as i32 - i.key(LEFT) as i32) as f32;
        if i.press(A | Y) {
            // the hand on the side of the button goes up
            let to = if i.press(A) { -1. } else { 1. };
            self.pass = if self.pass == to { 0. } else { to };
        } else if self.hand.is_some() || arrows != 0. || i.pad[0].abs() > 0.3 {
            self.pass = 0.;
        }
        let goal = arrows + self.pass;
        let goal = if self.hand.is_some() { self.tip } else { axis(goal + i.pad[0] + 2. * i.ground[0]) };
        let go = goal - self.tip;
        self.tip += if go.abs() < 0.02 { go } else { (go * 0.06).clamp(-0.03, 0.03) };
        for k in 0..2 {
            let d = k as f32 * 2. - 1.;
            let home = [HOME[k], 2.7 - 2.6 * self.tip * d];
            for n in 0..2 {
                let off = home[n] - was[k][n];
                let most = 0.03 + 0.12 * off.abs();
                to[k][n] = was[k][n] + off.clamp(-most, most);
            }
        }
        if let Some(k) = self.hand {
            // the hands do not go through each other: one pushes the other along
            let [x, y] = finger(i, self.grab);
            let x = if k == 0 { x.clamp(-5., 5. - APART) } else { x.clamp(APART - 5., 5.) };
            to[k] = [x, y.clamp(0., 6.)];
            to[1 - k] = was[1 - k];
            to[1 - k][0] = if k == 0 { was[1][0].max(x + APART) } else { was[0][0].min(x - APART) };
        }
        self.calm = self.calm.saturating_add(1);
        // the steeper the more it is pushed, and not for ever
        let fall = (to[0][1] - to[1][1]).abs();
        let push = ((fall - 1.2) / 1.5).clamp(0., 1.) * (1. - (self.calm as f32 - 20.) / 60.).clamp(0., 1.);
        self.spring.tired = PUSH - (PUSH as f32 * push) as i32;
        for k in 0..2 {
            let far = (to[k][0] - was[k][0]).abs().max((to[k][1] - was[k][1]).abs());
            if far > 0.0005 {
                spring_aim(&mut self.spring, k as i32, fx(to[k][0]), fx(to[k][1]));
                self.still = 0;
            }
            if far > 0.02 {
                self.calm = 0;
            }
        }
    }
    /// A finger or a button holds one end, or it pours by itself
    fn carry(&mut self, i: &Input, lifts: bool, o: &mut Events) {
        let stairs = self.place == Place::Stairs;
        let side = axis(i.cross() + i.pad[0]);
        // stairs that lean downwards for a while: it tips over by itself
        let downhill = stairs && i.ground[0] > TIPS && i.ground[1] < UPWARDS;
        self.tips = if downhill && self.waits() { self.tips + 1 } else { 0 };
        if self.tips > 20 {
            (self.way, self.queue, self.tips) = (1, 1, 0);
        }
        if i.press(A | Y) && self.hand.is_none() {
            let way = if i.press(Y) { -1 } else { 1 };
            if stairs && way < 0 {
                if self.waits() {
                    self.hop(0.6, -1.);
                    o.hit(Sound::Tap, 0.5, 0., 0);
                }
                (self.queue, self.spring.steps) = (0, 0);
            } else {
                self.way = way;
                self.queue = if stairs { (self.queue + 8).min(99) } else { 1 };
            }
        }
        let mut aside = 0.;
        let s = &mut self.spring;
        if self.hand.is_none() && (lifts || i.drag && self.bar >= 0) {
            self.toss = 0;
            self.by_key = lifts;
            let k = if self.by_key { spring_rear(s, 1) } else { self.bar };
            // the lower screen looks at the middle of it, or a little beside it on the desk
            let mid = cm(s.b[0].x + s.b[12].x) / 2.;
            let mid = if stairs { mid } else { beside(mid) };
            self.reach = [mid - 5.4, mid + 5.4];
            spring_take(s, 0, k);
            self.grab = [cm(s.b[k as usize].x) - i.start[0], cm(s.b[k as usize].y) - i.start[1]];
            self.hand = Some(0);
            self.queue = 0;
            o.hit(Sound::Tap, 0.6, 0., k as u8);
        }
        if self.hand.is_some() {
            let finger = finger(i, self.grab);
            let g = [cm(s.hand[0].x), cm(s.hand[0].y)];
            let high = if stairs { cm(spring_ground(s, s.hand[0].x)) + STEP_HIGH } else { HIGH };
            let rises = ((high - g[1]) / 18.).min(RISES);
            let to = if self.by_key { [g[0] + side * 0.16, g[1] + rises] } else { finger };
            let mut x = to[0].clamp(self.reach[0], self.reach[1]);
            // A thrown spring can be many steps below the origin. spring_aim uses the actual tread.
            let mut y = if stairs { to[1] } else { to[1].clamp(-3., if self.by_key { HIGH } else { 10. }) };
            if stairs {
                // it goes over the step on its left, not into it
                let edge = cm(s.left) + libm::floorf((x - cm(s.left)) / cm(s.deep)) * cm(s.deep);
                let top = cm(spring_ground(s, fx(edge - 0.1))) + 0.13;
                if y < top && x < edge + 1.8 {
                    if top - y < 0.7 {
                        y = top;
                    } else {
                        x = edge + 1.8;
                    }
                }
            }
            spring_aim(s, 0, fx(x), fx(y));
            if stairs && !self.by_key {
                self.toss = if i.delta[0] > 0.1 { 7 } else { self.toss.saturating_sub(1) };
                // Let go over the next tread, even if the end is too high to plant a foot.
                if i.up && !i.cancel && self.toss > 0 && x - (i.start[0] + self.grab[0]) >= cm(s.deep) {
                    (self.way, self.queue) = (1, 8);
                }
            }
            if if self.by_key { !self.up } else { i.up } {
                spring_let(s, 0);
                s.loose = 0;
                self.hand = None;
                o.hit(Sound::Release, 0.4, 0., 0);
            }
        } else {
            aside = side * 0.03;
        }
        if self.queue > 0 && !s.lift && !s.hand[0].on {
            let bow = (s.b[0].x - s.b[12].x).abs() > fx(1.75);
            let mut far = s.deep;
            if !stairs {
                // where the desk ends it goes back
                let mid = cm(s.b[0].x);
                let room = |way: i32| (5.45 - mid * way as f32).clamp(0., 4.7);
                if !bow && room(self.way) < 3.6 {
                    self.way = -self.way;
                }
                far = fx(room(self.way));
            }
            // a bow falls to one side, that is all of it
            let steps = if bow && !stairs { 0 } else { self.queue };
            if spring_go(s, self.way, far, steps) || s.loose == 0 {
                self.queue = 0;
            }
        }
        self.look([aside, 0.]);
    }
}
impl Rules for Walker {
    const ID: u8 = 7;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        use Place::*;
        self.sways(t);
        if i.down {
            self.boxed = i.start == BOX;
            let beside = self.boxed || i.start == COVER;
            self.bar = if beside { -1 } else { self.takes(i.start).unwrap_or(-1) };
            self.looks = !beside && self.bar < 0 && self.place != Desk;
        }
        if self.looks && i.drag {
            let by = [i.delta[0] * LOOKS[0], i.delta[1] * LOOKS[1]];
            self.look(by);
            // a pen that has left says nothing for some steps
            if i.quiet == 0 && !i.up {
                self.runs = [0, 1].map(|k| (self.runs[k] * 0.6 + by[k] * 0.4).clamp(-0.08, 0.08));
            }
        } else if i.held {
            self.runs = [0.; 2];
        } else if self.runs != [0.; 2] {
            self.look(self.runs);
            self.runs = self.runs.map(|v| if v.abs() < 0.001 { 0. } else { v * RUNS_ON });
        }
        let up = i.key(UP) || i.pad[1] > 0.5;
        let lifts = up && !self.up;
        self.up = up;
        if i.press(DOWN) || i.tap() && i.start == COVER {
            self.dyed = !self.dyed;
            o.hit(Sound::Tap, 0.4, 0., 0);
        }
        // on the stairs a finger that is late for the spring does not end its walk
        let on = self.boxed && i.pos == BOX && (self.place != Stairs || self.waits());
        if i.press(X) || i.tap() && on {
            self.setup(
                match self.place {
                    Desk => Stairs,
                    Stairs => Palms,
                    Palms => Desk,
                },
                0,
            );
            o.hit(Sound::Tap, 0.5, 0., 0);
            return;
        }
        if i.tap() && self.bar >= 0 {
            let side = if i.start[0] < cm(self.spring.b[6].x) { 1. } else { -1. };
            self.hop(0.6, side);
            o.hit(Sound::Tap, 0.5, -side * 0.2, 0);
        }
        self.shaken = self.shaken.saturating_sub(1);
        if i.shake > 0.05 && self.shaken == 0 {
            self.shaken = 14;
            self.way = -self.way;
            self.hop(0.35 + 0.8 * i.shake, self.way as f32);
        }
        // The stairs have their own world and landing sequence: there it stands or walks. Turned over, whatever nobody holds
        // falls off them, up to the edge of the picture. Elsewhere the desk and the two hands are in the plane of the screen.
        let stairs = self.place == Stairs;
        let over = stairs && i.ground[1] > UPWARDS;
        let g = match stairs {
            true if over => [0., i.ground[1]],
            true => [0., -1.],
            false => [i.ground[0], i.ground[1]],
        };
        if (0..2).any(|k| (g[k] - self.leant[k]).abs() > LEANS) {
            self.leant = g;
            (self.spring.still, self.spring.same, self.still, self.calm) = (0, 0, 0, 0);
        }
        if self.place == Palms {
            if lifts {
                self.hop(0.8, 0.);
                o.hit(Sound::Tap, 0.4, 0., 0);
            }
            self.palms(i, o);
            if self.still >= 8 {
                return;
            }
        } else {
            self.carry(i, lifts, o);
        }
        let s = &mut self.spring;
        let [gx, gy] = g.map(|v| fx(v * 490.));
        let before = s.b;
        // what is just on its way down a step gets there first
        self.off = over && !s.hand[0].on && (self.off || s.pour == 0 && !s.lift);
        let off = self.off;
        for _ in 0..4 {
            let landed = s.landed;
            if off {
                s.stairs = false;
                held_step(s, gx, gy);
                s.stairs = true;
            } else if stairs {
                spring_step(s, 0, fx(-490.));
                corners(s);
            } else if g == [0., -1.] {
                spring_step(s, gx, gy);
            } else {
                held_step(s, gx, gy);
            }
            let thud = if stairs && !off { Sound::Step } else { Sound::Fall };
            self.wait = self.wait.saturating_sub(1);
            self.quiet = self.quiet.saturating_sub(1);
            self.rang = self.rang.map(|n| n.saturating_sub(1));
            for h in &s.hit[..s.hits as usize] {
                let hard = cm(h.hard);
                let coil = h.link < 12;
                if hard < 2.5 || !self.lively || if coil { self.wait > 0 } else { self.quiet > 0 } {
                    continue;
                }
                let pan = cm(s.b[h.link as usize].x) * 0.07;
                if coil {
                    if core::mem::replace(&mut self.rang[h.link as usize], 26) > 0 {
                        continue;
                    }
                    o.hit(Sound::Clack, 0.18 + hard * 0.011, pan, h.link);
                    self.wait = 2;
                } else {
                    o.hit(thud, 0.25 + hard * 0.008, pan, h.link);
                    self.quiet = 26;
                }
            }
            if s.landed != landed && self.quiet == 0 {
                o.hit(thud, 0.6, cm(s.b[12].x) * 0.07, 12);
                self.quiet = 26;
            }
            // A free fall never increments landed. Bring its resting tread home too.
            if stairs && !off && (s.landed != landed || (!s.hand[0].on && !s.lift && s.pour == 0 && spring_stacked(s)))
            {
                let x = s.b[if s.b[0].y < s.b[12].y { 0 } else { 12 }].x;
                let n = (x - s.left).div_euclid(s.deep);
                if n != 0 {
                    spring_shift(s, -n * s.deep, n * s.high);
                    self.base = self.base.saturating_add(n);
                    self.best = self.best.max(self.base.max(0) as u32);
                }
            }
        }
        if self.place == Palms {
            // two soft hands: it swings out within a second after they stopped, and what still trembles then is held
            let calm = self.calm as u16;
            palm_friction(s, &before, 125 - calm.min(48) / 3 - calm.saturating_sub(120) / 2);
            let quiet = self.calm > 20 && went(s, &before) < fx(0.004);
            self.still = if quiet { self.still + 1 } else { 0 };
            self.lively = went(s, &before) > fx(0.05);
        }
    }
    fn idle(&self) -> bool {
        (self.spring.still > 100 || self.still >= 8)
            && self.queue == 0
            && self.tips == 0
            && self.hand.is_none()
            && self.sway == 0.
            && self.runs == [0.; 2]
    }
    fn encode(&self) -> [u8; 8] {
        let [a, b, c, d] = self.best.to_le_bytes();
        let [x, y] = ((self.spring.b[0].x / 4096) as i16).to_le_bytes();
        [self.place as u8, x, y, a, b, c, d, self.dyed as u8]
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.best = u32::from_le_bytes([b[3], b[4], b[5], b[6]]);
        self.dyed = b[7] == 1;
        self.setup(
            [Place::Desk, Place::Stairs, Place::Palms][b[0] as usize % 3],
            i16::from_le_bytes([b[1], b[2]]).clamp(-85, 85) as i32 * 4096,
        );
    }
}
