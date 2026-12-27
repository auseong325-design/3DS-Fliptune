// SPDX-License-Identifier: MIT
//! Machine centred on the box. Crank axis (5.80,-10.08) cm.
//! Turn clockwise. A advances a tooth, hold for a whole turn. Without a coin the crank only gives by `play`.
//! Tap or pull tray, then ball, then twist the upper shell: a tap or A twists it a notch. A tap on the case moves it, the flap follows a finger.
//! Open: CARD is the slip with the song, Y or a tap asks for it (`nod`). TRINKET is what else was inside, X or a tap makes it hop.
//! B, A or a tap elsewhere shuts the capsule and drops it through the lid of the machine. X in the hand rattles it.
//! Y recalls the last prize: `top`, its capsule comes out through the lid. X knocks the case.
//! Draw reservoir p in 20.12 units of 4 cm, orientation r in Q14.
//! The rotor takes one ball at tooth nine and returns it from above.
//! Draw drop before tray, roll before front, lift before hand: `out` is where the capsule is until the hand has it.
//! crank, play, flap, twist and spin are radians. near, spread, lid, hop, nod are 0..1. slot is 1 while the next coin is on its way.
//! Coin, Tooth, Release, Knock, Roll, Snap follow the machine, Prize its contents.
//! Supply the number of prizes. The last prize, its trinket and which ball it was in survive a reload.
use super::*;
use phys::capsule::*;
/// Middle and half the size of what lies there when the capsule is open, in cm of these rules around its middle
pub const CARD: [f32; 4] = [-2.95, 0., 1.95, 2.35];
pub const TRINKET: [f32; 3] = [0.6, -1.65, 1.55];
/// How many trinkets there are
pub const THINGS: u8 = 5;
/// The prize out of a machine that has none
pub const BLANK: u32 = 0xFF_FFFE;
/// The way out of the machine: middle and half the size
pub const CHUTE: [f32; 4] = [-5.40, -14.08, 3.6, 2.8];
/// The slip of the last draw, which stands on the mat before the machine: middle and half the size, as `CHUTE`
pub const SLIP: [f32; 4] = [2.1, -18.7, 2.2, 2.0];
/// The coins beside it on the mat, likewise
pub const COINS: [f32; 4] = [10.2, -19.5, 1.7, 1.5];
/// As far as the flap opens (radians)
const OPENS: f32 = 1.5;
const AXIS: [f32; 2] = [5.80, -10.08];
const TOOTH: f32 = TAU / 12.;
const LAST: u8 = 11;
/// How far the crank gives while no coin holds its pawl up
const PLAY: f32 = 0.09;
/// What a tap twists
const NOTCH: f32 = 0.31;
/// Substeps after which A and a tap beside the things shut an open capsule. Before that they belong to the tapping that opened it.
const SEEN: u16 = 200;
pub type Capsule = Toy<Machine>;
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Stage {
    #[default]
    Ready,
    Drop,
    Tray,
    Roll,
    Front,
    Lift,
    Hand,
    Open,
    Back,
}
pub struct Machine {
    pub caps: Caps,
    pub stage: Stage,
    pub crank: f32,
    pub play: f32,
    pub flap: f32,
    pub twist: f32,
    pub near: f32,
    pub away: f32,
    pub spread: f32,
    pub drop: f32,
    pub taken: Option<usize>,
    pub last: Option<u32>,
    /// The trinket beside the last prize
    pub thing: u8,
    pub coin: bool,
    pub age: u16,
    /// It came out through the lid, not through the chute
    pub top: bool,
    pub lid: f32,
    pub slot: f32,
    pub spin: f32,
    pub hop: f32,
    pub nod: f32,
    /// Travel across the mat in cm. Paper catches sooner than the heavier prize.
    pub slide: f32,
    speed: f32,
    /// How far the capsule on the mat has rolled to the side
    pub aside: f32,
    rolls: f32,
    /// Turned over, one in the way out falls back up behind the front, 0..1
    climb: f32,
    climbs: f32,
    /// Where the trinket lies in the shut capsule in the hand: to the right and away from it, -1..1
    pub inside: [f32; 2],
    slips: [f32; 2],
    /// How far a finger has pushed the slip and the trinket on the mat, in cm, and which of them it has
    pub pushed: [[f32; 2]; 2],
    has: Option<usize>,
    /// The uppermost coin has been flicked, 0..1
    pub flip: f32,
    /// Deflection of the fold in the slip that stands in front.
    pub fold: f32,
    flutter: f32,
    /// How far the trinket has come with its turn, 0..1
    turns: f32,
    hurry: bool,
    drive: bool,
    hand: bool,
    /// The finger came down on the crank, on the flap
    grips: bool,
    lifts: bool,
    /// Tapped while it is still on its way: it goes on at once when it is there
    eager: bool,
    pull: f32,
    peek: f32,
    want: f32,
    prizes: u32,
    seed: u32,
    /// The ball the last prize was in, and the trinkets that came out since all of them did
    mine: usize,
    bag: u8,
    flap_w: f32,
    wait: u8,
    /// Where the weight goes when a hand turns the whole machine: right, up, towards the hand
    down: [f32; 3],
    back: [f32; 3],
}
impl Default for Machine {
    fn default() -> Self {
        let mut caps = Caps::default();
        caps_reset(&mut caps, 2.40, 3.74, 1.90);
        // they lie as they have settled, not in rows: nothing stirs before a hand does
        for (k, (p, r)) in SETTLED.into_iter().enumerate() {
            (caps.p[k], caps.r[k]) = (p, r);
        }
        (caps.felt, caps.asleep) = ([0, FALLS, 0], true);
        Self {
            caps,
            stage: Stage::Ready,
            crank: 0.,
            play: 0.,
            flap: 0.,
            twist: 0.,
            near: 0.,
            away: 0.,
            spread: 0.,
            drop: 0.,
            taken: None,
            last: None,
            thing: 0,
            coin: false,
            age: 0,
            top: false,
            lid: 0.,
            slot: 0.,
            spin: 0.,
            hop: 0.,
            nod: 0.,
            slide: 0.,
            speed: 0.,
            aside: 0.,
            rolls: 0.,
            climb: 0.,
            climbs: 0.,
            inside: [0.; 2],
            slips: [0.; 2],
            pushed: [[0.; 2]; 2],
            has: None,
            flip: 0.,
            fold: 0.,
            flutter: 0.,
            turns: 0.,
            hurry: false,
            drive: false,
            hand: false,
            grips: false,
            lifts: false,
            eager: false,
            pull: 0.,
            peek: 0.,
            want: 0.,
            prizes: 8,
            seed: 1,
            mine: 0,
            bag: 0,
            flap_w: 0.,
            wait: 0,
            down: [0., -1., 0.],
            back: [0., 0., -1.],
        }
    }
}
impl Toy<Machine> {
    /// The other axis of the hand's frame, away from the eye.
    pub fn back_axis(&mut self, back: [f32; 3]) {
        self.rest &= self.state.back == back;
        self.state.back = back.map(axis);
    }
    /// How many there are to win. The last one stays, also while the songs are being counted anew.
    pub fn prizes(&mut self, n: u32) {
        self.state.prizes = n.min(BLANK);
    }
    /// The prizes have been counted anew: what the last one was has this number now.
    pub fn counted(&mut self, k: u32) {
        if self.state.last.is_some_and(|last| last != BLANK) {
            self.state.last = Some(k.min(BLANK - 1));
        }
    }
    /// It is turned in the hand: capsules and flap fall to where the weight goes now (right, up, towards the hand).
    pub fn turned(&mut self, down: [f32; 3]) {
        // the last bit of its way home
        self.state.down = if down[1] < -0.9998 { [0., -1., 0.] } else { down.map(unit_way) };
        self.rest = false;
    }
    /// The hand wants to put the machine away: what is out goes back at once, a turn that was begun is undone.
    pub fn put_away(&mut self) {
        let m = &mut self.state;
        m.hurry = true;
        match m.stage {
            Stage::Roll | Stage::Front | Stage::Lift | Stage::Hand | Stage::Open => m.back(),
            Stage::Drop | Stage::Tray => m.stage = Stage::Drop,
            _ => {}
        }
    }
}
/// The capsule in the way out, and before the machine: right, up, towards the hand
const IN: [f32; 3] = [-5.40, -14.52, 6.78];
const OUT: [f32; 3] = [-4.80, -16.86, 13.50];
const BALL: f32 = 2.40;
/// The capsule before the machine: how far to the left it is still seen, and to the right it meets the coins; what the mat holds,
/// what a lean gives, in cm and steps
const SIDES: [f32; 2] = [-9.6, 6.0];
const HOLDS: f32 = 0.17;
/// How far the slip and the trinket can be pushed, to the right and away from the hand
const ROOM: [[[f32; 2]; 2]; 2] = [[[-0.6, 0.15], [-0.6, 0.6]], [[-0.5, 0.35], [-0.5, 0.7]]];
const ROLLS: f32 = 0.055;
/// The axis of the flap: up, towards the hand; its length
const HINGE: [f32; 3] = [-11.46, 9.42, 5.0];
/// What a ball falls in one step, in units of `Caps`, and how fast one arrives that was let go above the open lid
const FALLS: i32 = -280;
const LET_GO: i32 = -2180;
/// So long after its lift it is above the lid and nowhere else, and so long after the way back began it has fallen as far as the balls go
const ABOVE: u16 = 100;
pub const LET_GO_AT: u16 = 190;
/// The last prize waits so long until the lid is out of its way, and is so long on its way up; so long it falls back in
pub const WAITS: u16 = 24;
pub const RISES: u16 = 42;
pub const FALLS_IN: u16 = 30;
/// From above the lid to before the machine, and from there back
pub const COMES: u16 = 88;
/// How it is held then: on its side, the clear half away from the hand
const LET_GO_SO: [i16; 9] = [16383, 0, 0, 0, 4383, 15787, 0, -15787, 4383];
impl Machine {
    /// Where the capsule is between the machine and the hand, and how far it has rolled, in radians
    pub fn out(&self) -> ([f32; 3], f32) {
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        match self.stage {
            // down the slide, faster and faster, against the flap
            Stage::Drop => {
                let t = ((self.age as f32 - 96.) / 32.).clamp(0., 1.);
                let t = 1. - t * t;
                ([IN[0], IN[1] + 6.2 * t, IN[2] - 4.4 * t], 2.5 * t)
            }
            Stage::Tray if self.climb > 0. => {
                let t = self.climb * 0.9;
                ([IN[0], IN[1] + 6.2 * t, IN[2] - 4.4 * t], 2.5 * t)
            }
            // which throws it back a little
            Stage::Tray => {
                let t = (self.age as f32 / 44.).min(1.);
                let t = t * (1. - t);
                ([IN[0], IN[1] + 1.1 * t, IN[2] - 1.5 * t], 0.6 * t)
            }
            Stage::Ready => (IN, 0.),
            _ => {
                let t = if self.stage == Stage::Roll { ((self.age as f32 - 26.) / 100.).clamp(0., 1.) } else { 1. };
                let s = t * (2. - t);
                // over the sill, down, and up again once
                let fall = ((t - 0.225) / 0.16).clamp(0., 1.);
                let again = ((t - 0.385) / 0.2).clamp(0., 1.);
                let up = mix(IN[1], OUT[1], fall * fall) + 2.4 * again * (1. - again);
                ([mix(IN[0], OUT[0], s) + self.aside, up, mix(IN[2], OUT[2], s)], (IN[2] - OUT[2]) * s / BALL)
            }
        }
    }
    /// The flap lies on the capsule that comes through under it.
    fn pushed(&self) -> f32 {
        let ([_, up, out], _) = self.out();
        let (down, out) = (HINGE[0] - up, out - HINGE[1]);
        let far = libm::sqrtf(down * down + out * out);
        if self.stage != Stage::Roll || far <= BALL || far * far - BALL * BALL > HINGE[2] * HINGE[2] {
            return 0.;
        }
        (libm::atan2f(out, down) + libm::asinf(BALL / far)).clamp(0., OPENS)
    }
    /// Is the slip of the last draw on the mat? There it waits to be asked for once more.
    pub fn slip(&self) -> bool {
        self.stage == Stage::Ready && self.taken.is_none() && self.lid == 0. && self.last.is_some()
    }
    /// A finger there draws at something: at the crank, or at the flap
    pub fn grip(&self, at: [f32; 2]) -> bool {
        dist([at[0] - AXIS[0], at[1] - AXIS[1]]) <= 25. || within(CHUTE, at)
    }
    fn loose(&mut self, i: &Input) {
        let kick = (i.shake - 0.06).max(0.);
        if self.slip() && !i.held {
            self.flutter += 0.25 * kick - 0.26 * self.fold;
            self.flutter *= 0.76;
            self.fold = (self.fold + self.flutter).clamp(-0.35, 0.55);
            if self.fold.abs() + self.flutter.abs() < 0.003 {
                (self.fold, self.flutter) = (0., 0.);
            }
        } else {
            (self.fold, self.flutter) = (0., 0.);
        }
        if self.stage == Stage::Open && self.spread == 1. && !i.held {
            let x = i.ground[0];
            let push = if i.tilt[0] < 0. { -kick } else { kick };
            let force = (x.abs() - 0.25).max(0.).copysign(x) * 0.045 + push * 0.18;
            self.speed = (self.speed + force) * 0.78;
            self.slide = (self.slide + self.speed).clamp(-0.40, 0.40);
            if self.slide.abs() >= 0.40 || self.speed.abs() < 0.002 {
                self.speed = 0.;
            }
        } else {
            self.speed = 0.;
            if self.spread == 0. {
                self.slide = 0.;
            }
        }
    }
    /// A ball on the mat goes to where the console leans, and stays there. The hand that wants it stops it.
    fn wander(&mut self, i: &Input, o: &mut Events) {
        if self.stage != Stage::Front || i.held {
            self.rolls = 0.;
            if !matches!(self.stage, Stage::Front | Stage::Lift) {
                approach(&mut self.aside, 0., if self.stage == Stage::Back { 0.2 } else { SIDES[1] - SIDES[0] });
            }
            return;
        }
        let x = i.ground[0];
        self.rolls += (x.abs() - HOLDS).max(0.).copysign(x) * ROLLS + i.jerk() * 0.09;
        self.rolls *= 0.985;
        approach(&mut self.rolls, 0., 0.0025);
        let to = OUT[0] + self.aside + self.rolls;
        self.aside = to.clamp(SIDES[0], SIDES[1]) - OUT[0];
        if self.aside != to - OUT[0] {
            if self.rolls.abs() > 0.06 {
                let what = if to > 0. { Sound::Coin } else { Sound::Roll };
                o.hit(what, unit(self.rolls.abs() * 1.4), to.signum() * 0.8, 0);
            }
            self.rolls *= if self.rolls.abs() > 0.06 { -0.3 } else { 0. };
        }
    }
    /// What falls back up the way out, and what slides in the capsule in the hand
    fn tumble(&mut self, i: &Input, down: [f32; 3], o: &mut Events) {
        if self.stage == Stage::Tray && (down[1] > 0.3 || self.climb > 0.) && self.age >= 44 {
            self.climbs += if down[1] > 0.3 { 0.006 } else { -0.006 };
            self.climb += self.climbs;
            if !(0. ..=1.).contains(&self.climb) {
                if self.climbs.abs() > 0.03 {
                    o.hit(Sound::Fall, 0.5, -0.4, 0);
                }
                (self.climb, self.climbs) = (self.climb.clamp(0., 1.), 0.);
            }
        } else {
            self.climbs = 0.;
        }
        if self.stage != Stage::Hand {
            self.inside.iter_mut().for_each(|p| approach(p, 0., 0.04));
            self.slips = [0.; 2];
            return;
        }
        let pull = [i.ground[0], -i.ground[2]];
        let throw = [i.jerk() * 0.05, i.jerk() * 0.03];
        for k in 0..2 {
            let v = &mut self.slips[k];
            *v += (pull[k].abs() - 0.3).max(0.).copysign(pull[k]) * 0.02 + throw[k];
            *v *= 0.94;
            approach(v, 0., 0.0015);
            self.inside[k] += *v;
        }
        let far = libm::sqrtf(dist(self.inside));
        if far > 1. {
            let way = self.inside.map(|p| p / far);
            let hard = self.slips[0] * way[0] + self.slips[1] * way[1];
            self.inside = way;
            for (v, w) in self.slips.iter_mut().zip(way) {
                *v -= w * hard * if hard > 0.04 { 1.3 } else { 1. };
            }
            if hard > 0.04 && self.wait == 0 {
                self.wait = 5;
                o.hit(Sound::Knock, unit(0.15 + hard * 2.), way[0] * 0.3, 0);
            }
        }
    }
    /// Slip and trinket go along with a finger, as far as there is room between the halves.
    fn push(&mut self, i: &Input, o: &mut Events) {
        if self.stage != Stage::Open || self.spread < 1. {
            self.has = None;
            if self.spread == 0. {
                self.pushed = [[0.; 2]; 2];
            }
            return;
        }
        if i.down {
            self.has = if self.on_trinket(i.start) { Some(1) } else { within(self.card(), i.start).then_some(0) };
        }
        if let (true, Some(k)) = (i.drag && !i.cancel, self.has) {
            let (was, room) = (self.pushed[k], ROOM[k]);
            for n in 0..2 {
                self.pushed[k][n] = (was[n] + i.delta[n]).clamp(room[n][0], room[n][1]);
            }
            // it meets the half that lies there
            let far = self.pushed[k][0] == room[0][1];
            if far && was[0] < room[0][1] && i.delta[0] > 0.05 {
                o.hit(if k == 0 { Sound::Paper } else { Sound::Knock }, 0.25, 0.3, 0);
            }
        }
        if i.up {
            self.has = None;
        }
    }
    fn on_trinket(&self, p: [f32; 2]) -> bool {
        let ([x, y, r], by) = (TRINKET, self.pushed[1]);
        dist([p[0] - x - by[0] - self.slide, p[1] - y - by[1]]) < r * r
    }
    fn card(&self) -> [f32; 4] {
        let ([x, y, w, h], by) = (CARD, self.pushed[0]);
        [x + by[0] + self.slide * 0.5, y + by[1], w, h]
    }
    fn go(&mut self, next: Stage) {
        self.stage = next;
        self.age = 0;
        self.hand = false;
        self.want = 0.;
        self.drive = false;
        self.lifts = false;
        self.eager = false;
        (self.climb, self.climbs) = (0., 0.);
    }
    fn back(&mut self) {
        let near = self.stage == Stage::Lift && self.top;
        let age = self.age;
        if near && age <= WAITS {
            // it still lies there
            let c = &mut self.caps;
            c.is[self.mine] = CAP_IN as u8;
            (c.asleep, c.calm, c.alone) = (false, 0, 0);
            (self.taken, self.top) = (None, false);
            return self.go(Stage::Ready);
        }
        self.go(Stage::Back);
        if near {
            // back the way it has come: up through the lid, or over it as far as it has got
            let above = LET_GO_AT - FALLS_IN;
            let over = age.saturating_sub(WAITS + RISES).min(COMES);
            self.age = above - if age < WAITS + RISES { RISES } else { over };
        }
    }
    fn hops(&mut self, o: &mut Events) {
        if self.hop == 0. {
            self.hop = 0.001;
            o.hit(Sound::Flick, 0.7, 0.3, 0);
        }
    }
    fn leap(&mut self, o: &mut Events) {
        self.turns = self.turns.max(0.001);
        self.hops(o);
    }
    fn ask(&mut self, o: &mut Events) {
        if let Some(k) = self.last.filter(|_| self.nod == 0.) {
            self.nod = 0.001;
            o.hit(Sound::Paper, 0.6, -0.2, 0);
            o.act(Action::Prize(k));
        }
    }
    fn random(&mut self, n: u32) -> u32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) % n.max(1)
    }
    /// A song that is not the last one again, and a trinket: all of them come out before one comes twice.
    fn draw(&mut self, id: u32) {
        let n = self.prizes;
        let k = (self.random(BLANK) ^ id) % n.max(1);
        let k = if self.last == Some(k) && n > 1 { (k + 1) % n } else { k };
        self.last = Some(if n == 0 { BLANK } else { k });
        self.mine = self.taken.unwrap_or(0);
        if self.bag.count_ones() as u8 >= THINGS {
            self.bag = 1 << self.thing;
        }
        self.thing = self.random(THINGS as u32) as u8;
        while self.bag >> self.thing & 1 == 1 {
            self.thing = (self.thing + 1) % THINGS;
        }
        self.bag |= 1 << self.thing;
    }
    /// Somebody hits the case: all of them jump, each a little differently.
    fn jolt(&mut self) {
        let c = &mut self.caps;
        for k in (0..CAPS as usize).filter(|&k| c.is[k] == CAP_IN as u8) {
            for (i, least, more) in [(0, -250, 500), (1, 700, 500), (2, -200, 400)] {
                c.seed = c.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                c.v[k][i] += least + (c.seed >> 8) as i32 % more;
            }
        }
        (c.asleep, c.calm, c.alone) = (false, 0, 0);
    }
}
fn unit_way(v: f32) -> f32 {
    finite(v).clamp(-1., 1.)
}
fn within([x, y, w, h]: [f32; 4], p: [f32; 2]) -> bool {
    libm::fabsf(p[0] - x) < w && libm::fabsf(p[1] - y) < h
}
impl Rules for Machine {
    const ID: u8 = 8;
    fn tick(&mut self, i: &Input, t: &Tune<'_>, o: &mut Events) {
        use Stage::*;
        self.loose(i);
        self.wander(i, o);
        let down = in_frame(i.ground, self.down, self.back);
        self.tumble(i, down, o);
        self.push(i, o);
        if i.down {
            let crank = dist([i.start[0] - AXIS[0], i.start[1] - AXIS[1]]) <= 25.;
            self.hand = match self.stage {
                Ready => crank,
                Hand => dist(i.start) < 9.,
                _ => true,
            };
            self.grips = crank && !matches!(self.stage, Lift | Hand | Open);
            self.lifts = self.stage == Ready && within(CHUTE, i.start);
        }
        let beside = self.stage == Ready && i.tap() && !self.hand;
        let door = beside && within(CHUTE, i.start);
        let again = beside && self.slip() && within(SLIP, i.start);
        let coins = beside && within(COINS, i.start);
        if (coins || i.shake > 0.3) && self.flip == 0. {
            self.flip = 0.001;
            o.hit(Sound::Coin, 0.35, 0.6, 0);
        }
        let knock = i.press(X) && !matches!(self.stage, Lift | Hand | Open) || beside && !door && !again && !coins;
        if knock {
            o.hit(Sound::Tap, 0.8, 0., 0);
            self.jolt();
        }
        if door {
            self.flap_w = 6.;
        }
        // whoever draws at the capsule or at the flap before it wants it out
        let ([x, y, _], _) = self.out();
        let pulls = self.hand && i.drag && !self.grips && {
            let near = dist([i.start[0] - x - self.slide, i.start[1] - y]) < 16.;
            self.stage == Tray && (near || within(CHUTE, i.start)) || self.stage == Front && near
        };
        if (i.press(Y) || again) && self.stage == Ready && self.taken.is_none() {
            if self.slip() {
                self.caps.is[self.mine] = CAP_OUT as u8;
                self.taken = Some(self.mine);
                self.top = true;
                self.go(Lift);
            } else if self.play == 0. && self.last.is_none() {
                // nothing has come out yet: the crank is what there is to turn
                self.play = PLAY;
                o.hit(Sound::Stop, 0.6, 0.22, 0);
            }
        } else if self.stage == Hand && (i.press(X) || i.shake > 0.3) {
            self.hops(o);
        } else if self.stage == Open && i.press(X) {
            self.leap(o);
        } else if self.stage == Open && i.press(Y) {
            self.ask(o);
        } else if matches!(self.stage, Lift | Hand | Open) && i.press(B) {
            self.back();
        } else if i.press(A) || i.tap() && self.hand || pulls {
            match self.stage {
                Ready => self.drive = true,
                // it has fallen back up
                Tray if self.climb > 0. => {}
                Tray => {
                    self.go(Roll);
                    self.flap_w = 10.;
                }
                Front => self.go(Lift),
                Drop | Roll | Lift => self.eager = true,
                Hand => self.want = (self.want.max(0.) + NOTCH).min(2. * NOTCH),
                Open => {
                    if i.tap() && self.on_trinket(i.start) {
                        self.leap(o);
                    } else if i.tap() && within(self.card(), i.start) {
                        self.ask(o);
                    } else if self.age >= SEEN {
                        self.back();
                    }
                }
                _ => {}
            }
        }
        let mut turn = 0.;
        if i.drag {
            turn = i.turn(AXIS[0], AXIS[1]);
            if self.hand && self.stage == Ready {
                self.want = (self.want - turn).clamp(-0.3, 2.5);
            }
            if self.hand && self.stage == Hand {
                self.want = (self.want + i.delta[0] * 0.80).clamp(-0.6, 0.6);
            }
        }
        // no coin, no turn: it gives a little and stops
        if self.grips && i.drag && !matches!(self.stage, Ready | Lift | Hand | Open) {
            let pull = (self.pull - turn).clamp(-PLAY, PLAY);
            if pull.abs() == PLAY && self.pull.abs() < PLAY {
                o.hit(Sound::Stop, 0.6, 0.22, 0);
            }
            self.pull = pull;
        } else {
            self.pull = 0.;
        }
        // the finger takes the lower edge of the flap along
        self.peek = if self.lifts && i.drag && i.held { ((i.pos[1] - i.start[1]) * 0.3).clamp(0., 1.3) } else { 0. };
        if i.up {
            self.hand = false;
            self.grips = false;
            self.lifts = false;
            if i.cancel {
                self.want = 0.;
            }
        }
        let was = self.crank;
        for _ in 0..if self.hurry { 9 } else { 4 } {
            self.age = self.age.saturating_add(1);
            // through the lid it is seen coming before the eye goes away from there, and on its way back it is shut first
            let close = match self.stage {
                Lift => !self.top || self.age >= ABOVE,
                Back => self.age < 50 && !self.hurry,
                s => matches!(s, Hand | Open),
            };
            if close {
                follow(&mut self.away, 1., 0.034);
                if self.away > 0.55 {
                    follow(&mut self.near, 1., 0.036);
                }
            } else {
                follow(&mut self.near, 0., 0.036);
                if self.near < 0.35 {
                    follow(&mut self.away, 0., 0.034);
                }
            }
            follow(&mut self.play, self.pull, 0.10);
            if self.stage != Ready && self.crank > 0. {
                // the last prize was asked for in the middle of a turn: it falls back on its tooth
                self.crank = (self.crank - 0.012).max((self.crank / TOOTH + 0.001) as u8 as f32 * TOOTH);
            }
            let finger = if self.peek > self.flap { self.flap + (self.peek - self.flap) * 0.08 } else { self.peek };
            let least = self.pushed().max(finger);
            // it hangs as its weight goes
            let hangs = libm::atan2f(down[2], -down[1]);
            let hangs = if hangs < -2.4 { OPENS } else { hangs.clamp(0., OPENS) };
            self.flap_w += ((hangs - self.flap) * 250. - self.flap_w * 3.5) * DT;
            self.flap += self.flap_w * DT;
            if hangs > 0. && (self.flap - hangs).abs() < 0.004 && self.flap_w.abs() < 0.03 {
                (self.flap, self.flap_w) = (hangs, 0.);
            }
            if least > 0. && self.flap < least {
                (self.flap, self.flap_w) = (least, self.flap_w.max(0.));
            }
            if self.flap > OPENS {
                (self.flap, self.flap_w) = (OPENS, self.flap_w * -0.3);
            }
            if self.flap < 0. {
                self.flap = 0.;
                if self.flap_w < -2. {
                    o.hit(Sound::Flap, self.flap_w * -0.08, -0.4, 0);
                }
                self.flap_w = if self.flap_w < -1.2 { -self.flap_w * 0.38 } else { 0. };
            }
            let up =
                self.stage == Back && (110..195).contains(&self.age) || self.stage == Lift && self.top && self.age < 90;
            if self.lid > 0. || up {
                if self.lid == 0. {
                    o.hit(Sound::Open, 0.5, 0., 0);
                }
                approach(&mut self.lid, up as u8 as f32, DT * 5.);
                if self.lid == 0. {
                    o.hit(Sound::Shut, 0.8, 0., 0);
                }
            }
            if self.hop > 0. {
                self.hop += DT * 2.6;
                if self.hop >= 1. {
                    self.hop = 0.;
                    o.hit(Sound::Bottom, 0.7, 0.3, 0);
                }
            }
            if self.flip > 0. {
                self.flip += DT * 2.4;
                if self.flip >= 1. {
                    self.flip = 0.;
                    o.hit(Sound::Coin, 0.3, 0.6, 0);
                }
            }
            if self.nod > 0. {
                self.nod += DT * 3.;
                if self.nod >= 1. {
                    self.nod = 0.;
                }
            }
            if self.turns > 0. {
                // once around, slower and slower, and it lies as it lay before
                self.turns += DT * 0.8;
                if self.turns >= 1. {
                    self.turns = 0.;
                }
                self.spin = TAU * self.turns * (2. - self.turns);
            }
            if self.slot > 0. && !self.hurry {
                approach(&mut self.slot, 0., DT * 2.2);
                if self.slot == 0. {
                    o.hit(Sound::Coin, 0.4, 0.3, 0);
                }
            }
            match self.stage {
                Ready if self.hurry => {
                    // the turn that was begun, back to its beginning
                    approach(&mut self.crank, 0., 0.05);
                    self.coin = false;
                    self.slot = 0.;
                    self.give_back();
                }
                // the next coin has to be there first
                Ready if self.slot > 0. => {}
                Ready => {
                    let n = (self.crank / TOOTH + 0.001) as u8;
                    // the last bit of each tooth is stiff. A finger may turn it twice around in a second.
                    let stiff = self.crank / TOOTH - n as f32 > 0.72;
                    let by = if self.drive {
                        if stiff {
                            0.014
                        } else {
                            0.030
                        }
                    } else if self.hand || self.want.abs() > 0.001 {
                        self.want.clamp(-0.03, if stiff { 0.040 } else { 0.075 })
                    } else {
                        -0.012
                    };
                    if !self.drive {
                        self.want = if self.hand || self.want.abs() > 0.001 { self.want - by } else { 0. };
                    }
                    // at the end the pawl draws it into its deep notch: nobody has to go on to the last degree
                    let by = if n == LAST { by.max(0.030) } else { by };
                    self.crank = (self.crank + by).max(n as f32 * TOOTH);
                    let now = (self.crank / TOOTH + 0.001) as u8;
                    if now > n {
                        self.drive = i.key(A);
                        o.hit(Sound::Tooth, 0.65, 0.22, now);
                        if now == 1 {
                            self.coin = true;
                        }
                        if now == 3 {
                            o.hit(Sound::Coin, 0.85, 0.25, 0);
                        }
                        if now == 9 {
                            let idx = caps_lowest(&self.caps, -1);
                            let k = if idx < 0 { 0 } else { idx as usize };
                            self.taken = Some(k);
                            self.caps.is[k] = CAP_SINKS as u8;
                        }
                        if now >= 12 {
                            self.crank = 0.;
                            self.coin = false;
                            self.draw(t.id);
                            self.go(Drop);
                            o.hit(Sound::Release, 1., 0.2, 0);
                        }
                    }
                }
                // back up behind the front
                Drop if self.hurry => {
                    self.age = self.age.min(128).saturating_sub(3);
                    if self.age < 96 {
                        self.give_back();
                        self.go(Ready);
                        self.drop = 0.;
                    }
                }
                Drop => {
                    self.drop = self.age as f32 / 128.;
                    if self.age >= 128 {
                        self.go(if self.eager { Roll } else { Tray });
                        self.flap_w = 3.2;
                        o.hit(Sound::Fall, 0.65, -0.4, 0);
                    }
                }
                Roll => {
                    if self.age == 64 || self.age == 84 {
                        o.hit(Sound::Roll, if self.age == 64 { 0.7 } else { 0.3 }, -0.6, 0);
                    }
                    if self.age >= 150 {
                        self.go(if self.eager { Lift } else { Front });
                    }
                }
                Lift => {
                    // over the mat, or down on it
                    if self.age == 30 && !self.top || self.age == 190 {
                        o.hit(Sound::Roll, 0.25, -0.2, 0);
                    }
                    if self.age > if self.top { 230 } else { 128 } {
                        // a pen that is there already may turn it
                        let (hand, eager) = (self.hand, self.eager);
                        self.go(Hand);
                        self.hand = hand;
                        self.want = if eager { NOTCH } else { 0. };
                    }
                }
                Hand => {
                    let held = i.key(A) && self.want == 0.;
                    let by = if held { 0.022 } else { self.want.clamp(-0.022, 0.022) };
                    let was = (self.twist * 4.) as i32;
                    self.twist += by;
                    if (self.twist * 4.) as i32 != was {
                        o.hit(Sound::Wind, 0.6, 0., 0);
                    }
                    if !held {
                        self.want -= by;
                    }
                    if self.twist.abs() >= 1.2 {
                        self.go(Open);
                        o.hit(Sound::Snap, 1., 0., 0);
                    }
                }
                Open => {
                    approach(&mut self.spread, 1., DT * 1.6);
                    if self.age == 70 {
                        o.hit(Sound::Paper, 0.7, -0.2, 0);
                    }
                }
                Back => {
                    if self.spread > 0. {
                        approach(&mut self.spread, 0., DT * 4.);
                        if self.spread == 0. {
                            o.hit(Sound::Snap, 0.5, 0., 0);
                        }
                    }
                    if self.age == LET_GO_AT {
                        if let Some(k) = self.taken.take() {
                            caps_put(&mut self.caps, k as i32);
                            // through the middle of the opening, as fast as it has become
                            (self.caps.p[k][0], self.caps.p[k][2]) = (0, 0);
                            self.caps.v[k][1] = LET_GO;
                            self.caps.r[k] = LET_GO_SO;
                        }
                    }
                    if self.age > 240 {
                        self.go(Ready);
                        self.slot = if self.top { 0. } else { 1. };
                        self.top = false;
                        self.twist = 0.;
                        self.drop = 0.;
                    }
                }
                _ => {}
            }
        }
        self.hurry = false;
        let mut h = CapHit::default();
        let w = ((self.crank - was) * -1500.) as i32;
        // a shake throws them up, and to one side after the other
        let kick = i.jerk();
        caps_step(
            &mut self.caps,
            &[
                (kick * 190. - down[0] * FALLS as f32) as i32,
                (kick.max(0.) * 460. - down[1] * FALLS as f32) as i32,
                (-down[2] * FALLS as f32) as i32,
            ],
            // at the end of its turn it begins anew
            if w.abs() < 2000 { w.clamp(-300, 300) } else { 0 },
            &mut h,
        );
        self.wait = self.wait.saturating_sub(1);
        if h.hard > 330 && self.wait == 0 {
            self.wait = if i.shake > 0. { 7 } else { 3 };
            o.hit(Sound::Knock, (h.hard - 280) as f32 * 0.00065, h.x as f32 / 20000., 0);
        }
    }
    fn idle(&self) -> bool {
        matches!(self.stage, Stage::Ready | Stage::Tray | Stage::Front | Stage::Hand | Stage::Open)
            && self.caps.asleep
            && self.lid == 0.
            && self.slot == 0.
            && self.turns == 0.
            && self.hop == 0.
            && self.nod == 0.
            && self.speed == 0.
            && self.rolls == 0.
            && self.climbs == 0.
            && self.slips == [0.; 2]
            && (self.stage == Stage::Hand || self.inside == [0.; 2])
            && self.flip == 0.
            && self.flutter == 0.
            && self.fold == 0.
            && self.play == 0.
            && !self.drive
            && self.want == 0.
            && self.flap_w == 0.
            && (self.stage != Stage::Tray || self.age >= 44)
            && (self.near == 0. || self.near == 1.)
            && (self.away == 0. || self.away == 1.)
            && (self.stage != Stage::Open || self.spread == 1.)
            && self.crank < (LAST as f32 - 0.1) * TOOTH
            && (self.crank / TOOTH - libm::roundf(self.crank / TOOTH)).abs() < 0.00001
    }
    fn encode(&self) -> [u8; 8] {
        let last = self.last.map_or(u32::MAX, |k| k & 0xFF_FFFF | (self.thing as u32) << 24 | (self.mine as u32) << 27);
        let [a, b, c, d] = last.to_le_bytes();
        let [e, f, g, h] = self.seed.to_le_bytes();
        [a, b, c, d, e, f, g, h]
    }
    fn decode(&mut self, b: [u8; 8]) {
        let k = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        self.seed = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        let mine = (k >> 27) as usize;
        if mine < CAPS as usize {
            self.last = Some(k & 0xFF_FFFF);
            self.thing = (k >> 24 & 7) as u8 % THINGS;
            self.mine = mine;
            // it was dropped in last, so it lies on the others
            let c = &mut self.caps;
            c.p.swap(mine, TOPMOST);
            c.r.swap(mine, TOPMOST);
            c.w.swap(mine, TOPMOST);
        }
    }
}
/// One of the upper layer, in the middle, as `caps_reset` lays them
const TOPMOST: usize = 17;
impl Machine {
    /// The ball that the rotor has taken goes back between the others, from below.
    fn give_back(&mut self) {
        if let Some(k) = self.taken.take() {
            (self.caps.p[k][1], self.caps.v[k]) = (CAP_R / 2, [0; 3]);
            self.caps.is[k] = CAP_IN as u8;
            (self.caps.asleep, self.caps.calm, self.caps.alone) = (false, 0, 0);
        }
    }
}
/// Where the balls come to rest after `caps_reset` when nobody touches them, and how they are turned then
#[rustfmt::skip]
const SETTLED: [([i32; 3], [i16; 9]); 20] = [
    ([-7372, 2458, -5324], [-13148, -7159, -6660, -7060, -770, 14765, -6764, 14717, -2467]),
    ([-2480, 2458, -5324], [12589, -8651, 5924, 4587, -3779, -15269, 9429, 13392, -482]),
    ([2414, 2458, -5324], [-11298, -10677, -5182, 11483, -11638, -1057, -2992, -4360, 15508]),
    ([7372, 2458, -5324], [-16367, -669, -381, 744, -15809, -4243, -194, -4255, 15822]),
    ([-2497, 2538, -432], [-14723, -4470, 5633, 2732, -15351, -5037, 6651, -3585, 14540]),
    ([2556, 2458, -433], [-10194, -8841, -9297, 5271, -13711, 7259, -11695, 1525, 11375]),
    ([3163, 8357, -549], [-5811, 14271, -5569, -5319, 3705, 15047, 14366, 7145, 3318]),
    ([7372, 2458, 432], [-4042, 15682, 2485, -15825, -4192, 710, 1316, -2225, 16181]),
    ([-7372, 2458, 5324], [-12258, 10742, 1667, -10603, -12369, 1750, 2407, 231, 16205]),
    ([-2428, 2458, 5324], [15246, 2790, -5311, -3200, 16050, -757, 5074, 1742, 15480]),
    ([2479, 2458, 5324], [4789, -15272, -3504, 15463, 5200, -1521, 2529, -2862, 15933]),
    ([7372, 2458, 5324], [6681, -14559, -3443, 3444, 5166, -15164, 14558, 5461, 5166]),
    ([-7372, 2458, 364], [-3949, 2101, 15763, 15837, -944, 4093, 1435, 16222, -1804]),
    ([-5422, 5928, -2480], [5972, 15054, 2483, -14780, 5045, 4954, 3787, -4046, 15419]),
    ([-563, 6281, -2944], [5474, 14751, -4572, -14202, 2903, -7636, -6064, 6513, 13756]),
    ([3611, 7202, -5324], [-6459, 14230, -4920, 12362, 8070, 7106, 8595, -909, -13919]),
    ([-4788, 5887, 2712], [-15323, -373, -5793, 1734, 15310, -5573, 5539, -5823, -14280]),
    ([86, 5581, 2409], [13742, 1764, -8745, -375, 16162, 2666, 8912, -2035, 13596]),
    ([5059, 6365, 3499], [-7448, -11868, 8494, 12724, -607, 10305, -7148, 11279, 9492]),
    ([7372, 6541, -2264], [1303, 5484, 15383, 8474, 12966, -5341, -13963, 8379, -1806]),
];
