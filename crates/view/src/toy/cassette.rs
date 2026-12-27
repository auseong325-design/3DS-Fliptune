// SPDX-License-Identifier: MIT
//! A compact cassette with a pencil in its hub. Circles of the hand wind the tape, and the song goes along. The upper screen shows
//! it lying on a cutting mat, the lower one the same cassette from straight above, as large as it is.
use super::{
    bar::{self, Button},
    body::{self, rolled, wrapped, Body, Eye, Hold, Pencil, Spill, Writing, CM, HUBS, LEAN, LOWER, PLAY, REST, UPPER},
    room::{self, Lazy, Spring, STEP},
    stage::LIFTED,
    tape::Tape,
    turn::{self, Solid, Turn, Turned, Under},
    voices::Voices,
    Pass, Toy,
};
use crate::{
    art::{cassette as art, cassette_snd as snd},
    input::Finger,
    kit,
    model::{Now, Playing, Setting},
    scene::Moment,
    words::{self, Words},
    Input, Intent, Keys,
};
use alloc::{format, string::String, vec::Vec};
use ft_draw::{mat::sin_cos, Align, Font, List, Mat, Rect, Rgba, Type};

/// Radians a second: no hand winds faster
const FASTEST: f32 = 8.0;
/// Points a finger may tremble before it moves anything
const SLACK: f32 = 4.0;
/// Around a hub, in points: where winding can begin, and where the direction of the hand says nothing
const REACH: f32 = 34.0;
const EYE_OF_STORM: f32 = 8.0;
/// So near the pencil, in points, the pen has it
const THICK: f32 = 13.0;
/// Radians that a hand may tremble before the tape is wound: a pad that is only pushed to one side winds nothing
const BEGIN: f32 = 0.12;
/// Seconds: the card stays after the hand has let go; a pen may bounce; the pad may pass its middle; the player may take to jump
const CARD: f32 = 1.2;
const BOUNCE: f32 = 0.05;
const PASS: f32 = 0.35;
const JUMP: f32 = 2.0;
/// Until everything lies as the drawer knows it
const SETTLE: f32 = 0.12;
/// When the cassette was carried out of the drawer the other hand brings the pencil: so long after that began, and for so long. It
/// takes it away first, while everything settles, and as long as the cassette is turned in the hand.
const COMES: f32 = 0.11;
const BRINGS: f32 = 0.2;
/// Tape that hangs out: how much at most, in cm; how much for a jolt; how far its loop reaches for each cm; and how fast the deck and
/// the hand that puts the cassette away take it in, in cm/s
const SPILLS: f32 = 6.0;
const JERK: f32 = 0.007;
const SAG: f32 = 0.34;
const TAKES: [f32; 2] = [2.4, 70.0];

/// The shell, about whose middle it is turned: the thick edge stands out on both sides.
const SOLID: Solid = Solid { middle: [0.0; 3], half: [body::HALF.0, body::HALF.1, -body::MAT] };
/// Without a song there is a tape of its own in it, for the sake of winding: half an hour, and nobody hears it.
const OWN: (u32, u32) = (8, 1_800_000);

/// A hub in its hole: a little room on all sides, and the open edge lies lowest.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Loose {
    at: (f32, f32),
    v: (f32, f32),
    twist: Spring,
}
/// What pulls it down, cm/s²
const FALL: f32 = 90.0;
impl Loose {
    /// `down`: where its weight goes in the shell, 1 when that stands upright. `push`: how the shell is torn away, cm/s². Gives how
    /// hard it hits.
    fn step(&mut self, down: (f32, f32), push: (f32, f32)) -> f32 {
        let long = libm::hypotf(down.0, down.1).max(0.05);
        let low = (down.0 / long * PLAY, down.1 / long * PLAY);
        let g = (down.0 * FALL, down.1 * FALL);
        self.v.0 = (self.v.0 + (g.0 - push.0) * STEP) * 0.94;
        self.v.1 = (self.v.1 + (g.1 - push.1) * STEP) * 0.94;
        self.at.0 += self.v.0 * STEP;
        self.at.1 += self.v.1 * STEP;
        let far = libm::sqrtf(self.at.0 * self.at.0 + self.at.1 * self.at.1);
        let mut hit = 0.0;
        if far > PLAY {
            let n = (self.at.0 / far, self.at.1 / far);
            let out = self.v.0 * n.0 + self.v.1 * n.1;
            self.at = (n.0 * PLAY, n.1 * PLAY);
            if out > 0.0 {
                hit = out;
                self.v.0 = (self.v.0 - n.0 * out * 1.4) * 0.85;
                self.v.1 = (self.v.1 - n.1 * out * 1.4) * 0.85;
                self.twist.v += (n.0 * self.v.1 - n.1 * self.v.0) * 0.25 + out * 0.10 * n.0;
            }
        }
        let calm = push.0.abs() + push.1.abs() < 1.0 && self.v.0.abs() + self.v.1.abs() < 3.0 * FALL * STEP;
        if calm && (self.at.0 - low.0).abs() + (self.at.1 - low.1).abs() < 0.012 {
            (self.at, self.v) = (low, (0.0, 0.0));
        }
        // Flat on either face, friction stops a reel wherever it has come to rest.
        if down == (0., 0.) && calm && self.v.0.abs() + self.v.1.abs() < 0.02 {
            self.v = (0., 0.);
        }
        self.twist.step(0.0, 260.0, 13.0);
        self.twist.at = self.twist.at.clamp(-0.2, 0.2);
        hit
    }
}

/// What the finger holds
#[derive(Clone, Copy, Debug, PartialEq)]
enum Grip {
    /// The pencil in a hub. `last`: direction of the hand, once it has moved
    Wind {
        from: (f32, f32),
        last: Option<f32>,
    },
    /// The shell or the mat, on which nothing is to be wound: it is turned with that. `moving`: the finger has left its place
    Hold {
        from: (f32, f32),
        on: Under,
        moving: bool,
    },
    /// The exposed strip by the pressure pad. A straight pull lets tape out.
    Strip {
        from: f32,
        slack: f32,
    },
    /// The pencil: a tap takes it out
    Pencil,
    Button(Button),
    Nothing,
}
/// Tape that is being wound, or was a moment ago
#[derive(Clone, Copy, Debug)]
struct Wound {
    /// The place of the song before, in ms
    from: f64,
    /// The player has been sent somewhere else since then
    sent: bool,
    /// Seconds since the hand let go; `None` while it winds
    free: Option<f32>,
}
/// All that a picture depends on. The same twice: nothing is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Pose {
    body: Body,
    /// How far the pencil has been brought, see `Pencil::brought`
    brought: f32,
    rock: (f32, f32),
    tilt: (f32, f32),
    /// The movement of the hand that turns it: how far it is turned, and where
    turned: Option<([[f32; 3]; 3], [f32; 2])>,
    card: Option<(u32, u32, f32)>,
    secs: u32,
    state: Playing,
    pressed: Option<Button>,
}

pub struct Cassette {
    fresh: bool,
    id: Option<u32>,
    tape: Tape,
    len: f64,
    /// On side A and on side B
    writing: Option<[Writing; 2]>,
    /// Where the tape is, in ms of the song
    place: f64,
    wound: Option<Wound>,
    /// From where to where it is wound, in ms, and how much of it is there: it comes and goes softly
    card: Option<(u32, u32, f32)>,
    /// The player has been asked to jump to `goal`; until it is there its clock is not believed, for `jump` seconds at most
    goal: f64,
    jump: f32,
    /// The tape runs after a place that is far away
    chase: bool,
    // the hand
    keys: Keys,
    grip: Option<Grip>,
    finger: (f32, f32),
    gone: f32,
    pen: Finger,
    pad: Option<f32>,
    pad_gone: f32,
    owed: f32,
    ticks: f32,
    // the thing
    turn: Turn,
    /// Side B lies up
    over: bool,
    /// The hand took the pencil out, or B the tape back, in the middle of winding: pad and cross begin anew
    anew: bool,
    /// The pencil lies somewhere else
    taken: bool,
    /// The hub that is wound, as the tape counts them: the full one is 0 at the beginning of side A
    reel: usize,
    hop: f32,
    lean: (f32, f32),
    /// The pencil comes and goes by itself, and how far it has come: 1 is in its hub, less than 0 not yet on its way
    carried: bool,
    brought: f32,
    rock: [Spring; 2],
    loose: [Loose; 2],
    /// So much tape hangs out of the shell, in cm; its loop, which follows softly; and what the reels have turned to take it in
    spilled: f32,
    spill: Spill,
    more: [f32; 2],
    screws: [(f32, f32); 5],
    star: Spring,
    tabs: [Spring; 2],
    felt: Spring,
    tilt: [Lazy; 2],
    last_tilt: (f32, f32),
    rest: f32,
    // the picture
    pose: Pose,
    /// The cassette alone while it is turned
    alone: List,
    title: String,
    /// The title of the song that runs through the bar
    name: kit::Run,
    sensors: bool,
    /// Seconds since the hand wanted to put it back
    away: Option<f32>,
    voices: Voices,
}
impl Default for Cassette {
    fn default() -> Self {
        Self::new()
    }
}
impl Cassette {
    pub fn new() -> Cassette {
        let loose = Loose { at: (0.0, -PLAY), ..Loose::default() };
        Cassette {
            fresh: true,
            id: None,
            tape: Tape::new(0, 0),
            len: 0.0,
            writing: None,
            place: 0.0,
            wound: None,
            card: None,
            goal: 0.0,
            jump: 0.0,
            chase: false,
            keys: Keys::default(),
            grip: None,
            finger: (0.0, 0.0),
            gone: 0.0,
            pen: Finger::default(),
            pad: None,
            pad_gone: 0.0,
            owed: 0.0,
            ticks: 0.0,
            turn: Turn::default(),
            over: false,
            anew: false,
            taken: false,
            reel: 1,
            hop: 1.0,
            lean: REST.lean,
            carried: false,
            brought: 1.0,
            rock: [Spring::default(); 2],
            loose: [loose; 2],
            spilled: 0.0,
            spill: Spill::default(),
            more: [0.0; 2],
            screws: [(0.0, 0.0); 5],
            star: Spring::default(),
            tabs: [Spring::default(); 2],
            felt: Spring::default(),
            tilt: [Lazy::default(); 2],
            last_tilt: (0.0, 0.0),
            rest: 0.0,
            pose: Pose::default(),
            alone: List::default(),
            title: String::new(),
            name: kit::Run::default(),
            sensors: false,
            away: None,
            voices: Voices::new(),
        }
    }
    /// A song on the tape, or an empty tape
    fn load(&mut self, now: &Now) {
        let id = (now.state != Playing::Nothing).then_some(now.id);
        if self.fresh || id != self.id || self.title != now.title || id.is_some() && self.len != now.len_ms as f64 {
            let (of, len) = id.map_or(OWN, |id| (id, now.len_ms));
            (self.id, self.len) = (id, len as f64);
            // nobody knows yet how long some songs are: the tape runs all the same
            self.tape = Tape::new(of, if len > 0 { len } else { OWN.1 });
            self.place = (now.ms as f64).min(self.end());
            self.title = now.title.into();
            (self.wound, self.writing, self.jump) = (None, None, 0.0);
            self.name.begin();
        }
    }
    /// The tape moves on with the music. Small differences to the clock of the player are made up for without a jerk.
    fn run(&mut self, now: &Now, dt: f32) {
        let free = self.wound.is_none_or(|w| w.free.is_some());
        if !free || self.id.is_none() {
            return;
        }
        let plays = now.state == Playing::Yes;
        if plays {
            self.place += dt as f64 * 1000.0;
            self.goal += dt as f64 * 1000.0;
        }
        let clock = now.ms as f64;
        self.jump = if (clock - self.goal).abs() < 700.0 { 0.0 } else { (self.jump - dt).max(0.0) };
        let to = if self.jump > 0.0 { self.goal } else { clock };
        let off = to - self.place;
        self.chase = off.abs() > 400.0 || self.chase && off.abs() > 20.0;
        let quick = if self.chase || !plays { 9.0 } else { 1.5 };
        self.place += off * (dt * quick).min(1.0) as f64;
        // a player that stands has a tape that stands
        if !plays && off.abs() < 4.0 {
            self.place = to;
        }
        self.place = self.place.clamp(0.0, self.end());
    }
    /// Where the song ends on the tape, in milliseconds
    fn end(&self) -> f64 {
        if self.len > 0.0 {
            self.len
        } else {
            OWN.1 as f64
        }
    }
    /// The hand turns the hub by `angle`, as one sees it from side A
    fn wind(&mut self, angle: f32, dt: f32, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        // what hangs out goes in first, and the song stays where it is
        if self.spilled > 0.0 {
            let most = FASTEST * dt;
            let turn = angle.clamp(-most, most);
            self.spilled -= turn.abs() * self.tape.radius_angle(self.reel, self.place).0;
            self.more[self.reel] += turn;
            return self.tick(turn, i, m, out);
        }
        if self.len <= 0.0 {
            return;
        }
        self.owed = (self.owed + angle).clamp(-0.8, 0.8);
        if self.wound.is_none_or(|w| w.free.is_some()) {
            if self.owed.abs() < BEGIN {
                return;
            }
            let from = self.wound.map_or(self.place, |w| w.from);
            self.wound = Some(Wound { from, sent: self.wound.is_some(), free: None });
        }
        let most = FASTEST * dt;
        let turn = self.owed.clamp(-most, most);
        self.owed -= turn;
        let place = self.tape.wind(self.reel, self.place, turn);
        if place == self.place {
            return;
        }
        self.place = place;
        self.tick(turn, i, m, out);
    }
    fn tick(&mut self, turn: f32, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        // teeth of the hub on the edges of the pencil: sixty degrees, more or less
        self.ticks -= turn.abs();
        if self.ticks <= 0.0 {
            self.ticks = self.voices.rng.range(0.80, 1.28);
            let k = self.voices.rng.below(snd::TICKS.len() as u32) as usize;
            let (loud, speed) = (self.voices.rng.range(0.16, 0.28), self.voices.rng.range(0.93, 1.08));
            self.voices.say(m, i, out, snd::TICKS[k], loud, self.pan(self.reel), speed);
        }
    }
    fn let_go(&mut self, out: &mut Vec<Intent>) {
        if let Some(w) = self.wound.as_mut().filter(|w| w.free.is_none()) {
            w.free = Some(0.0);
            self.owed = 0.0;
            (self.goal, self.jump) = (self.place, JUMP);
            if self.id.is_some() {
                out.push(Intent::Seek(self.place as u32));
            }
        }
    }
    /// B: the tape runs back to where it was, or to where the music is if nobody has told the player
    fn undo(&mut self, out: &mut Vec<Intent>) {
        if let Some(w) = self.wound.take() {
            if self.id.is_none() {
                self.place = w.from;
            } else if w.sent || w.free.is_some() {
                (self.goal, self.jump) = (w.from, JUMP);
                out.push(Intent::Seek(w.from as u32));
            }
            self.owed = 0.0;
            // the hand that still winds has to begin anew
            self.grip = self.grip.map(|_| Grip::Nothing);
            (self.pad, self.anew) = (None, true);
        }
    }
    /// Back into the drawer: all that is loose settles first, and the pencil goes, or to the hub that it lies at in the drawer. A
    /// title that runs through the bar stands at its beginning again, as in the bar of the drawer.
    fn put_away(&mut self, out: &mut Vec<Intent>) {
        self.let_go(out);
        self.name.begin();
        (self.grip, self.pad, self.away) = (None, None, Some(0.0));
        // a hub looks the same after each of its six teeth
        self.more = self.more.map(|a| wrapped(a * 6.0) / 6.0);
        self.turn.up();
        if self.over {
            self.other_side();
            self.turn.turn_over(true);
        }
        self.turn.go_home();
        if !self.carried {
            (self.taken, self.brought) = (false, 1.0);
            if self.reel != 1 {
                (self.reel, self.hop) = (1, 0.0);
            }
        }
    }
    /// 1, or -1 when side B is up: right and left change places, and so do the ways round
    fn side(&self) -> f32 {
        if self.over {
            -1.0
        } else {
            1.0
        }
    }
    /// Which reel is seen on the left (0) or on the right (1), and the other way about
    fn seen(&self, k: usize) -> usize {
        k ^ self.over as usize
    }
    /// How far to the right a hub is heard
    fn pan(&self, reel: usize) -> f32 {
        0.3 * HUBS[self.seen(reel)].0 / 2.1
    }
    /// The side that looked away is the one that is worked on from now on. The cassette stays as it is seen, and so does the hub on
    /// the right, where the pencil goes back in.
    fn other_side(&mut self) {
        self.over = !self.over;
        self.reel = 1 - self.reel;
    }
    /// Is the pencil in it, or on its way there?
    fn wanted(&self) -> bool {
        match self.away {
            None => !self.taken && self.turn.home(),
            Some(_) => !self.carried,
        }
    }
    /// How it is turned, `there` of it on the way to the drawer
    fn turned(&self, there: f32) -> Option<Turned> {
        let t = self.turn.turned(&SOLID, &LOWER, there)?;
        let far = self.spill.far;
        Some(if far > 0.0 { Turned { end: [0.0, -body::HALF.1 - far, 0.0], ..t } } else { t })
    }
    /// The other hand, with the pencil
    fn bring(&mut self, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        let was = self.brought;
        // one that is not there yet has only its delay to wait for
        self.brought = match self.wanted() {
            true => (was + m.dt / BRINGS).min(1.0),
            false => (was - m.dt / SETTLE).max(was.min(0.0)),
        };
        if was < 1.0 && self.brought == 1.0 {
            self.voices.once(m, i, out, snd::POKE, 0.35, self.pan(self.reel));
        }
    }
    /// A finger comes down: what is it that it touches?
    fn touch(&mut self, p: (f32, f32), i: &Input, m: &Moment, out: &mut Vec<Intent>) -> Grip {
        if let Some(b) = Button::at(p, m.model) {
            return Grip::Button(b);
        }
        if p.1 > bar::AT.y - 4.0 {
            return Grip::Nothing;
        }
        let (on, q) = self.under(p);
        let (x, y) = on_shell(q);
        let near = |c: (f32, f32), r: f32| (x - c.0) * (x - c.0) + (y - c.1) * (y - c.1) < r * r;
        // A loop moves the holes up. A circle begun just below one still winds it.
        let hub = HUBS
            .iter()
            .position(|&c| {
                let reach = REACH + self.spill.far * 13.;
                near(c, REACH / CM) || y < c.1 - 0.6 && near(c, reach / CM)
            })
            .filter(|_| on == Under::Face);
        if hub.is_none() && self.brought == 1.0 && self.hop >= 1.0 && on_pencil(&self.pose.body, &self.lower(), p) {
            return Grip::Pencil;
        }
        if let Some(k) = hub.map(|k| self.seen(k)) {
            self.turn.stop();
            if self.taken {
                (self.reel, self.taken) = (k, false);
            } else if k != self.reel {
                (self.reel, self.hop) = (k, 0.0);
                self.voices.once(m, i, out, snd::POKE, 0.5, self.pan(k));
            }
            self.owed = 0.0;
            return Grip::Wind { from: p, last: None };
        }
        if on == Under::Face && self.turn.home() && self.pose.state != Playing::Yes && x.abs() < 0.65 && y < -2.75 {
            self.felt.v += 14.0;
            self.voices.once(m, i, out, snd::FELT, 0.4, x / 9.0);
            self.let_go(out);
            return Grip::Strip { from: p.1, slack: self.spilled };
        }
        self.turn.down(p);
        if on != Under::Face {
            return Grip::Hold { from: p, on, moving: false };
        }
        let pan = x / 9.0;
        if self.over {
            // no screws and no tabs on this side
            if x.abs() < 1.0 && y < -2.75 {
                self.felt.v += 14.0;
                self.voices.once(m, i, out, snd::FELT, 0.4, pan);
            } else {
                self.voices.once(m, i, out, snd::TAP, 0.3, pan);
            }
        } else if let Some(k) = body::SCREWS.iter().position(|&c| near(c, 0.42)) {
            self.screws[k].1 += body::QUARTER;
            self.voices.once(m, i, out, snd::SCREW, 0.45, pan);
        } else if near(body::STAR, 0.72) {
            self.voices.once(m, i, out, snd::PEEL, 0.35, pan);
        } else if let Some(k) = body::TABS.iter().position(|&c| near(c, 0.45)) {
            self.tabs[k].v += 14.0;
            self.voices.once(m, i, out, snd::TAB, 0.4, pan);
        } else if x.abs() < 1.0 && y < -2.75 {
            self.felt.v += 14.0;
            self.voices.once(m, i, out, snd::FELT, 0.4, pan);
        } else {
            self.voices.once(m, i, out, snd::TAP, 0.3, pan);
        }
        Grip::Hold { from: p, on, moving: false }
    }
    /// Leave room above the player bar for tape that has come out of the shell.
    fn lower(&self) -> Hold {
        let mut h = LOWER;
        h.at[1] += self.spill.far * 0.52;
        h.at[2] -= self.spill.far * 2.9;
        h
    }
    fn upper(&self) -> Hold {
        let mut h = UPPER.leaned(self.pose.tilt);
        h.at[2] -= self.pose.body.spill.far * 1.6;
        h.glass += self.pose.body.spill.far * 1.6;
        h
    }
    /// Back to the same coordinates on the label even while the loop shrinks.
    fn under(&self, p: (f32, f32)) -> (Under, (f32, f32)) {
        let h = self.lower();
        let (on, (x, y)) = self.turned(1.).map_or((Under::Face, p), |t| self.turn.under(&t, &h, body::FACE, p));
        let k = (-h.at[2] - body::FACE) / 27.;
        let q = (160. + (x - 160.) * k, 105. + (y - 120.) * k + h.at[1] * CM);
        let (x, y) = on_shell(q);
        let on = if self.turn.home() && (x.abs() >= body::HALF.0 + 0.2 || y.abs() >= body::HALF.1 + 0.25) {
            Under::Mat
        } else {
            on
        };
        (on, q)
    }
    /// The pencil comes out of its hub, and where it goes there is no screen. One that is not there because the cassette is turned in
    /// the hand comes back, and so the cassette lies down.
    fn take(&mut self, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        if !self.turn.home() {
            return self.fetch();
        }
        self.taken = !self.taken;
        if self.taken {
            self.let_go(out);
            if matches!(self.grip, Some(Grip::Wind { .. })) {
                self.grip = Some(Grip::Nothing);
            }
            (self.pad, self.anew) = (None, true);
            self.voices.once(m, i, out, snd::POKE, 0.25, self.pan(self.reel));
        }
    }
    fn fetch(&mut self) {
        self.taken = false;
        self.turn.go_home();
    }
    fn hand(&mut self, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        let dt = m.dt;
        self.pen.step(i.now, i.touch);
        // the glass makes up a last place when the pen leaves it (`Finger`)
        let Some(p) = i.touch.map(|_| self.pen.at) else {
            // a pen that bounces is one touch
            self.gone += dt;
            if self.gone < BOUNCE {
                return;
            }
            match self.grip.take() {
                Some(Grip::Wind { .. }) => self.let_go(out),
                Some(Grip::Button(b)) if Button::at(self.finger, m.model) == Some(b) => match b {
                    Button::Back => self.put_away(out),
                    Button::Pause => bar::pause(m.model, out),
                },
                Some(Grip::Pencil) => self.take(i, m, out),
                Some(Grip::Hold { from, on, .. }) if self.turn.up() => match on {
                    Under::Mat => self.turn.go_home(),
                    Under::Away => {
                        self.turn.nod((from.0 - 160.0) / 100.0, (120.0 - from.1) / 100.0);
                        self.voices.once(m, i, out, snd::TAP, 0.3, (from.0 - 160.0) / 260.0);
                    }
                    Under::Face => {}
                },
                // B has taken it out of the hand
                _ => {
                    self.turn.up();
                }
            }
            return;
        };
        self.gone = 0.0;
        self.finger = p;
        let grip = match self.grip {
            Some(g) => g,
            None => self.touch(p, i, m, out),
        };
        let away = |f: (f32, f32)| (p.0 - f.0) * (p.0 - f.0) + (p.1 - f.1) * (p.1 - f.1) >= SLACK * SLACK;
        self.grip = Some(match grip {
            Grip::Strip { from, slack } => {
                if self.pose.state == Playing::Yes {
                    Grip::Nothing
                } else {
                    self.spilled = self.spilled.max(slack + (p.1 - from - SLACK) * 2.0 / CM);
                    grip
                }
            }
            Grip::Wind { from, last } if last.is_some() || away(from) => {
                let (x, y) = on_shell(self.under(p).1);
                let hub = HUBS[self.seen(self.reel)];
                let (dx, dy) = (x - hub.0, y - hub.1);
                if dx * dx + dy * dy < (EYE_OF_STORM / CM) * (EYE_OF_STORM / CM) {
                    Grip::Wind { from: (-99.0, -99.0), last: None }
                } else {
                    let a = libm::atan2f(dy, dx);
                    // A straight stroke can cross the axle between samples.
                    let arc = last.map_or(0.0, |l| wrapped(a - l));
                    if arc.abs() < 2.5 {
                        self.wind(arc * self.side(), dt, i, m, out);
                    } else {
                        self.owed = 0.0;
                    }
                    Grip::Wind { from, last: Some(a) }
                }
            }
            Grip::Hold { from, on, .. } => Grip::Hold { from, on, moving: self.turn.to(p) },
            g => g,
        });
    }
    /// Pad and cross
    fn buttons(&mut self, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        let down = |k: Keys| i.keys.has(k) && !self.keys.has(k);
        let [a, b, x, y] = [Keys::A, Keys::B, Keys::X, Keys::Y].map(down);
        let cross = i.keys.has(Keys::RIGHT) as i32 - i.keys.has(Keys::LEFT) as i32;
        let was_cross = self.keys.has(Keys::RIGHT) || self.keys.has(Keys::LEFT);
        self.keys = i.keys;
        if a && self.id.is_some() {
            out.push(Intent::Toggle);
        }
        if x && self.grip.is_none() {
            self.other_side();
            self.turn.turn_over(true);
            self.voices.once(m, i, out, snd::TAP, 0.3, 0.0);
        }
        if y {
            self.take(i, m, out);
        }
        if b {
            match self.wound {
                Some(_) => self.undo(out),
                // and no hand touches it any more, or the pencil would never come to rest
                None => return self.put_away(out),
            }
        }
        if matches!(self.grip, Some(Grip::Wind { .. } | Grip::Strip { .. })) {
            // one hand at a time: the pad begins anew after it
            self.pad = None;
            return;
        }
        let (x, y) = i.pad;
        let around = x * x + y * y > 0.25;
        let winds = around || cross != 0;
        self.anew &= winds;
        if self.anew {
            return;
        }
        // nothing winds without the pencil
        if winds && self.brought < 1.0 {
            if self.grip.is_none() {
                self.fetch();
            }
            self.pad = None;
            return;
        }
        if around {
            let a = libm::atan2f(y, x);
            match self.pad {
                Some(last) => self.wind(wrapped(a - last) * self.side(), m.dt, i, m, out),
                None => self.owed = 0.0,
            }
            (self.pad, self.pad_gone) = (Some(a), 0.0);
        } else if cross != 0 {
            self.wind(cross as f32 * 5.0 * m.dt, m.dt, i, m, out);
        } else if self.pad.is_some() {
            self.pad_gone += m.dt;
            if self.pad_gone > PASS {
                self.pad = None;
                self.let_go(out);
            }
        } else if was_cross {
            self.let_go(out);
        }
    }
    /// Rough handling pulls tape out of the shell, a loop of it that hangs down. A deck that plays holds it, and takes it in again.
    fn spills(&mut self, shake: f32, [x, y, z]: [f32; 3]) {
        let plays = self.pose.state == Playing::Yes;
        let jolt = if self.turn.home() { 0.0 } else { self.turn.motion().jolt };
        let jolt = jolt.max(shake);
        if jolt > 5.0 && !plays && self.away.is_none() {
            self.spilled += JERK * jolt;
        }
        let takes = if self.away.is_some() { TAKES[1] } else { TAKES[0] * plays as u8 as f32 };
        self.spilled = (self.spilled - takes * STEP).clamp(0.0, SPILLS);
        let quick = if self.away.is_some() { 0.6 } else { 0.2 };
        let soft = |at: f32, to: f32, k: f32| if (to - at).abs() < 0.003 { to } else { at + (to - at) * k };
        self.spill.far = soft(self.spill.far, self.spilled * SAG, quick);
        if self.spill.far == 0.0 {
            self.spill = Spill::default();
            return;
        }
        // First tip the mat with the console, then turn the loop into the shell's frame.
        let (s, c) = sin_cos(-LOWER.tip);
        let down = turn::seen_from(self.turn.motion(), LOWER.tip, [x, y * s - z * c, y * c + z * s]);
        for (at, to) in self.spill.down.iter_mut().zip(down) {
            *at = soft(*at, to, 0.14);
        }
    }
    /// Everything that swings, in steps of 1/60 s whatever the pictures do
    fn swing(&mut self, i: &Input, m: &Moment, out: &mut Vec<Intent>) {
        let (px, py) = on_shell(self.under(self.finger).1);
        let hold = matches!(self.grip, Some(Grip::Hold { on: Under::Face, moving: false, .. }));
        let shake = (i.tilt.0 - self.last_tilt.0, i.tilt.1 - self.last_tilt.1);
        self.last_tilt = i.tilt;
        let ground = if self.sensors { i.ground } else { Input::DOWN };
        let lift = if self.sensors { (i.shake - 0.15).max(0.) } else { 0. };
        let jolt = (shake.0.abs().max(shake.1.abs()) * 40.).max(lift * 16.);
        let on_star = hold && !self.over && (px - body::STAR.0).abs() < 0.8 && (py - body::STAR.1).abs() < 0.8;
        for _ in 0..room::steps(&mut self.rest, m.dt) {
            self.turn.step();
            if self.turn.from_behind() && self.away.is_none() {
                self.other_side();
                self.turn.turned_over(true);
            }
            let side = self.side();
            // pressed down on one side it tips a little
            let press = if hold { (-py * 0.005, px * 0.004) } else { (0.0, 0.0) };
            self.rock[0].step(press.0, 600.0, 26.0);
            self.rock[1].step(press.1, 600.0, 26.0);
            let mut push = (0.0, 0.0);
            // a console that is shaken: what is below that is only a hand that holds it
            for (p, s) in [(&mut push.0, shake.0 * side), (&mut push.1, shake.1)] {
                if s.abs() > 0.05 {
                    *p += s * 1500.0;
                }
            }
            // A vertical shake has no change of tilt. Lift the hubs off their stops.
            push.1 -= lift * 820.;
            // Keep the wrist acceleration, replacing only its reference gravity.
            let [x, y, z] = ground;
            let down = if self.turn.home() {
                (x * side, y)
            } else {
                let m = self.turn.motion();
                let adjust = turn::seen_from(m, LOWER.tip, [x, y + 1., z]);
                let axis = |k: usize| (m.pull[k] / 912. + adjust[k]).clamp(-3., 3.);
                (axis(0) * side, axis(1))
            };
            for k in 0..2 {
                let hit = self.loose[k].step(down, push);
                if hit > 3.0 {
                    let n = self.voices.rng.below(snd::RATTLES.len() as u32) as usize;
                    let speed = self.voices.rng.range(0.92, 1.10);
                    let loud = (hit * 0.035).min(0.5);
                    self.voices.say(m, i, out, snd::RATTLES[n], loud, self.pan(k), speed);
                }
            }
            self.spills(jolt, ground);
            self.star.step(on_star as u32 as f32, 170.0, 20.0);
            self.star.at = self.star.at.max(0.0);
            for t in self.tabs.iter_mut().chain([&mut self.felt]) {
                t.step(0.0, 340.0, 24.0);
                t.at = t.at.clamp(0.0, 1.0);
            }
            for (at, to) in &mut self.screws {
                *at += (*to - *at) * 0.28;
                if (*to - *at).abs() < 0.004 {
                    // a cross looks the same after each quarter
                    (*at, *to) = (0.0, 0.0);
                }
            }
            self.hop = (self.hop + STEP / 0.24).min(1.0);
        }
        self.tilt[0].step(i.tilt.0, m.dt);
        self.tilt[1].step(i.tilt.1, m.dt);
    }
    /// The pencil leans towards the hand that turns it, and falls back into its corner afterwards.
    fn hold_pencil(&mut self, m: &Moment, hub: (f32, f32), angles: [f32; 2]) -> Pencil {
        let by = match self.grip {
            Some(Grip::Wind { last, .. }) => last,
            _ => self.pad,
        };
        let to = match by {
            Some(a) => {
                let (s, c) = sin_cos(a);
                (c * LEAN, s * LEAN)
            }
            None if self.away.is_none() && self.sensors => {
                // The point stays in its hub. Only the far end can rock in the clearance.
                let give = |v: f32| (v - v.clamp(-0.04, 0.04)) * 0.23;
                (REST.lean.0 + give(self.tilt[0].at), REST.lean.1 - give(self.tilt[1].at))
            }
            None => REST.lean,
        };
        let k = (m.dt * if by.is_some() { 26.0 } else { 11.0 }).min(1.0);
        self.lean.0 += (to.0 - self.lean.0) * k;
        self.lean.1 += (to.1 - self.lean.1) * k;
        if (to.0 - self.lean.0).abs() + (to.1 - self.lean.1).abs() < 0.002 {
            self.lean = to;
        }
        let (a, b) = (HUBS[self.seen(1 - self.reel)], HUBS[self.seen(self.reel)]);
        let side = self.side();
        let t = self.hop * self.hop * (3.0 - 2.0 * self.hop);
        Pencil {
            at: (a.0 + (b.0 - a.0) * t + hub.0 * side, a.1 + (b.1 - a.1) * t + hub.1),
            up: 5.6 * self.hop * (1.0 - self.hop) + 0.02,
            lean: self.lean,
            roll: rolled(angles[1 - self.reel] * side, angles[self.reel] * side, t),
        }
    }
    fn look(&mut self, now: &Now, m: &Moment) -> Pose {
        // 1 in the hand, 0 as the drawer wants it
        let k = self.away.map_or(1.0, |t| (1.0 - t / SETTLE).max(0.0));
        let both = |a: f32, b: f32| (a * k, b * k);
        let mut body = Body { star: self.star.at * k, felt: self.felt.at * k, over: self.over, ..Body::default() };
        body.wound(&self.tape, self.place);
        body.reels.iter_mut().zip(self.more).for_each(|(r, more)| r.angle += more * k);
        let angles = body.reels.map(|r| r.angle);
        for (r, l) in body.reels.iter_mut().zip(&self.loose) {
            r.at = (l.at.0 * k, l.at.1 * k - PLAY * (1.0 - k));
            r.angle += l.twist.at * k;
        }
        body.spill = self.spill;
        // a cross looks the same after each quarter
        body.screws = self.screws.map(|s| s.1 + (s.0 - s.1) * k);
        body.tabs = self.tabs.map(|t| t.at * k);
        body.pencil = Some(self.hold_pencil(m, body.reels[self.reel].at, angles));
        let card = self.card.map(|(from, to, a)| (from, to, libm::roundf(a * k * 16.0) / 16.0));
        let pressed = match self.grip {
            Some(Grip::Button(b)) if Button::at(self.finger, m.model) == Some(b) => Some(b),
            _ => None,
        };
        Pose {
            body,
            brought: self.brought,
            rock: both(self.rock[0].at, self.rock[1].at),
            tilt: both(self.tilt[0].at, self.tilt[1].at),
            turned: (!self.turn.home()).then(|| (self.turn.motion().visual(), self.turn.motion().at)),
            card,
            secs: now.ms / 1000,
            state: now.state,
            pressed,
        }
    }
    fn show(&mut self, dt: f32) {
        let whole = |ms: f64| ms as u32 / 1000 * 1000;
        match (&self.wound, &mut self.card) {
            (Some(w), c) if self.id.is_some() => {
                let a = c.map_or(0.0, |c| c.2);
                *c = Some((whole(w.from), whole(self.place), (a + dt / 0.1).min(1.0)));
            }
            (_, Some(c)) if c.2 > dt / 0.2 => c.2 -= dt / 0.2,
            _ => self.card = None,
        }
    }
    /// Where the shell lies on the mat
    fn lies(&self) -> Mat {
        let p = &self.pose;
        Mat::turn_x(p.rock.0) * Mat::turn_y(p.rock.1)
    }
    /// Before a picture. The first one may be wanted before the first step.
    fn write(&mut self, m: &Moment, t: &Type) {
        if self.fresh {
            let now = m.model.now();
            self.load(&now);
            self.pose = self.look(&now, m);
        }
        if self.writing.is_none() {
            self.writing = Some([Writing::new(m.model, t, &self.tape), Writing::other(m.model, t, &self.tape)]);
        }
    }
    /// It is laid over the mat, which has a depth of its own as long as it is turned: whatever stands out of it does not go through.
    fn draw(&mut self, eye: &Eye, lower: bool, l: &mut List, t: &mut Type) {
        let turned = self.turned(1.0);
        if turned.is_none() {
            self.ground(eye, None, 1.0, l, t);
            return self.held(eye, 1.0, l, t);
        }
        let (eye, on) = apart(eye, eye, turned.as_ref(), lower);
        self.ground(&on, turned.as_ref(), 1.0, l, t);
        let mut alone = core::mem::take(&mut self.alone);
        alone.clear(room::GROUND);
        self.held(&eye, 1.0, &mut alone, t);
        l.lay(&alone, 1.0);
        self.alone = alone;
    }
    /// The mat and the shadow on it. `there`: 1 when the cassette lies on it, 0 still in the hand
    fn ground(&self, eye: &Eye, turned: Option<&Turned>, there: f32, l: &mut List, t: &mut Type) {
        l.camera(eye.cam);
        body::mat(l, eye, t, 255);
        if let Some(turned) = turned {
            let half = (body::HALF.0 + 1.6, body::HALF.1 + 1.6);
            let (below, dark) = (body::MAT + 0.002, 0.62 * there * there);
            return turned.shadow(l, eye, &art::SHADE, half, &self.lies(), below, 0.0, dark, None);
        }
        let high = (1.0 - there) * LIFTED;
        body::shadow(l, eye, &self.lies(), body::MAT + 0.002 + high, high, 0.62 * there * there);
    }
    /// The cassette, on the mat or `there` of the way to it. The pencil is not brought before that, and when the hand turns round it
    /// is gone before the cassette is back.
    fn held(&self, eye: &Eye, there: f32, l: &mut List, t: &mut Type) {
        l.camera(eye.cam);
        let Some(w) = &self.writing else { return };
        let brought = self.pose.brought.min((there - 0.1) / 0.9);
        let body = Body { pencil: self.pose.body.pencil.and_then(|p| p.brought(brought)), ..self.pose.body };
        body.draw(eye, &self.lies(), [&w[0], &w[1]], l, t);
    }
}
/// The eye that goes round the cassette, and the one that looks at the mat below it. Both are the same while it lies there.
fn apart(eye: &Eye, on: &Eye, turned: Option<&Turned>, lower: bool) -> (Eye, Eye) {
    let Some(t) = turned else { return (*eye, *on) };
    let frame = |e: &Eye| t.framed(*e, lower);
    (frame(eye).round(&t.at), t.mat(frame(on)))
}
/// Whether the pen is on what stands out of the hub on the lower screen
fn on_pencil(b: &Body, hold: &Hold, p: (f32, f32)) -> bool {
    let Some(pencil) = &b.pencil else { return false };
    let eye = body::lower(hold);
    let [a, b] = pencil.ends().map(|e| eye.spot(&eye.cam.view, e));
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let k = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
    libm::hypotf(p.0 - a.0 - dx * k, p.1 - a.1 - dy * k) < THICK
}
/// A place on the lower screen, on the label
fn on_shell(p: (f32, f32)) -> (f32, f32) {
    ((p.0 - 160.0) / CM, (105.0 - p.1) / CM)
}
pub(super) fn card(l: &mut List, t: &mut Type, from: u32, to: u32, a: f32) {
    let s = format!("{} → {}", &*words::time(from), &*words::time(to));
    let w = t.width(Font::Body, &s) as f32 + 24.0;
    let r = Rect::new(libm::roundf(160.0 - w / 2.0), 183.0, w, 20.0);
    l.nine(&art::SOFT, r.inset(-6.0).moved(0.0, 2.0), Rgba([6, 16, 18, 130]).fade(a), 0.0);
    l.nine(&art::CARD, r, bar::CREAM.fade(a), 0.0);
    t.label(l, Font::Body, r, Align::Middle, Rgba::hex(0x463432).fade(a), &s);
}

impl Toy for Cassette {
    fn group(&self) -> u16 {
        super::drawer::GROUP
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("구멍에서 원을 그리면 테이프가 감긴다", "Draw circles on a hub to wind the tape"),
            w.tr("몸통을 끌면 돌고, X를 누르면 뒤집힌다", "Drag it to turn it. Press X for side B"),
            w.tr("연필을 톡 하면 빠지고, 구멍을 톡 하면 꽂힌다", "Tap the pencil to take it out, a hub to put it back"),
        ]
        .into()
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let now = m.model.now();
        self.load(&now);
        let tilt = m.model.setting(Setting::Tilt) != 0;
        if tilt != self.sensors {
            self.sensors = tilt;
            out.push(Intent::Sensors(tilt as u8));
        }
        if self.fresh {
            // what was held while it came up belongs to the drawer
            (self.keys, self.last_tilt) = (i.keys, i.tilt);
            self.grip = i.touch.map(|_| Grip::Nothing);
        }
        self.run(&now, m.dt);
        match &mut self.away {
            Some(t) => *t += m.dt,
            None => {
                self.hand(i, m, out);
                if self.away.is_none() {
                    self.buttons(i, m, out);
                }
            }
        }
        self.swing(i, m, out);
        self.bring(i, m, out);
        if let Some(Wound { free: Some(t), .. }) = &mut self.wound {
            *t += m.dt;
            if *t > CARD {
                self.wound = None;
            }
        }
        self.show(m.dt);
        let pose = self.look(&now, m);
        let mut moved = pose != self.pose || self.fresh || self.writing.is_none();
        (self.pose, self.fresh) = (pose, false);
        moved |= self.name.step(m.dt);
        // a finger that has just gone is looked at once more: until then its button is not pressed
        let looks = i.touch.is_none() && self.grip.is_some();
        moved || self.away.is_some() || looks
    }
    fn rest(&self) -> u32 {
        if !self.turn.rest() || !self.turn.home() && self.turn.motion().jolt > 0.0 {
            return 16;
        }
        let runs =
            self.pose.state == Playing::Yes && self.place < self.end() && self.wound.is_none_or(|w| w.free.is_some());
        if runs || self.hop < 1.0 || self.wound.is_some_and(|w| w.free.is_some()) {
            self.name.rest().min(16)
        } else {
            self.name.rest()
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        l.clear(room::GROUND);
        self.write(m, t);
        self.draw(&body::upper(&self.upper()), false, l, t);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        l.clear(room::GROUND);
        self.write(m, t);
        self.draw(&body::lower(&self.lower()), true, l, t);
        self.bar(m, l, t);
    }
    fn hold(&self, lower: bool) -> Option<Hold> {
        Some(if lower { self.lower() } else { self.upper() })
    }
    fn alone(&mut self, m: &Moment, eye: Eye, _lower: bool, l: &mut List, t: &mut Type) {
        self.write(m, t);
        self.held(&eye, 0.0, l, t);
    }
    fn passes(&mut self, m: &Moment, p: Pass, l: &mut List, t: &mut Type) {
        self.write(m, t);
        if !self.carried {
            (self.carried, self.brought, self.pose.brought) = (true, -COMES / BRINGS, 0.0);
        }
        let hold = if p.lower { self.lower() } else { self.upper() };
        let on = if p.lower { body::lower(&hold) } else { body::upper(&hold) };
        let turned = self.turned(p.there);
        let (eye, on) = apart(&p.from.to(&hold, p.there, p.lower), &on, turned.as_ref(), p.lower);
        self.ground(&on, turned.as_ref(), p.there, p.mat, t);
        self.held(&eye, p.there, l, t);
    }
    fn bar(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        if let Some((from, to, a)) = self.pose.card {
            card(l, t, from, to, a);
        }
        let wait = bar::draw(l, t, m.model, self.pose.pressed, self.name.since, 0.0);
        self.name.drawn(wait);
    }
    fn back(&self) -> bool {
        let pencil = self.hop >= 1.0 && self.pose.body.pencil.is_some_and(|p| p.lean == REST.lean);
        self.away.is_some_and(|t| t >= SETTLE)
            && self.spill == Spill::default()
            && if self.carried { self.brought <= 0.0 } else { pencil }
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.let_go(out);
        if self.sensors {
            self.sensors = false;
            out.push(Intent::Sensors(0));
        }
    }
}

#[cfg(test)]
mod tests;
