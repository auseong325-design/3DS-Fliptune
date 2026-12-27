// SPDX-License-Identifier: MIT
//! Centimetres, the origin in the middle of the box. Crank at (4.3, 0), key at (-4.3, 0), both turn clockwise like the real ones.
//! Between them, from the front: the card with the name, the comb (18 teeth, x -2.7 to 2.7), the cylinder, the lid.
//! Crank: the speed of the hand is the speed of the tune. Key: winds a spring that plays until it is empty; a closed lid stops it.
//! The spring goes on by itself when the crank is let go or the board is rolled up.
//! Along the comb: plucks. Card: the list of all cylinders, see `names`; drawn out of its frame to the side it is thrown away with its cylinder, see
//! `pull`. Cylinder: rolls it out, see `board`.
//! A one beat for each press, held it runs. UP held winds. Pad to the side goes along the comb from its middle. LEFT and RIGHT another
//! cylinder. DOWN held draws the card out. Y the lid, held a closer look. X the board: there the arrows walk, A sets or pulls a pin, Y plays, B or a tap on the lid behind it rolls it up again.
//! Board: x -5.2 to 2.8 are 16 steps, y -2.98 to 2.15 the teeth, low ones in front. It follows what is played. A drag to the side moves it
//! along, and it runs on a little; up and down a pin goes along with the finger, and each tooth that it passes is heard.
//! Draw `motion.crank`, `key` and `motion.fan` in radians, lid in degrees, `close` 0 to 1.
//! The cylinder has turned by `motion.at / tune.steps`. `Tooth`, `Pluck`, `Clack` and `Peg`, a pin that
//! is pulled, name the tooth in `part`.
use super::*;
use phys::musicbox::*;
pub type MusicBox = Toy<BoxState>;

/// Where the crank and the key stand, to the right and to the left. The finger holds them far above the comb: from above their middle
/// is seen at `HELD`, on the level of the board at `POST`.
pub const POST: f32 = 4.3;
pub const HELD: f32 = 4.64;
/// The comb: its left end and the way from one tooth to the next
pub const COMB: f32 = -2.7;
pub const TOOTH: f32 = 0.3;
/// What is seen of the board: its corner, a step, a tooth, and how many steps
pub const BOARD: (f32, f32) = (-5.2, -2.98);
pub const STEP: f32 = 0.5;
pub const ROW: f32 = 0.285;
pub const SHOWN: usize = 16;
/// The card is out of its frame, and nothing of it is seen any more
const OUT: f32 = 3.2;
const GONE: f32 = 9.0;
/// Open, in degrees
pub const OPEN: f32 = 94.0;
/// So far open the lid lets the works go
const FREE: f32 = 12.0;
/// The seconds that a full spring plays, those of a radian, and the radians from one tooth of its ratchet to the next
pub const FULL: f32 = 200.0;
pub const WOUND: f32 = 6.0;
const RATCHET: f32 = 0.42;
/// A pen trembles: so far back the key goes before it winds again, in radians, and so far beyond its edge a tooth keeps the pen, in
/// teeth
const BACK: f32 = 0.2;
const KEEPS: f32 = 0.15;
/// What a board that was let go keeps of its pace in a step, and the most, in steps
const RUNS_ON: f32 = 0.93;
const FAST: f32 = 1.2;
/// The steps in which the board comes out or goes back: a finger that taps twice does not reach what is below or on it
const ROLLS: u8 = 18;
/// Degrees that the lid has to leave its end before it knocks there again, and what it turns in a step by itself
const LEAVES: f32 = 8.0;
const SWINGS: f32 = 5.5;
/// and the most that a hand moves it, wherever the pen comes down next
const HEAVY: f32 = 20.;
/// One beat ends so many steps behind its pins: the next ones do not touch their teeth yet.
const BEHIND: f32 = 0.3;

#[derive(Clone, Copy, PartialEq)]
enum Hand {
    None,
    Crank,
    Key,
    Lid,
    Comb,
    Cylinder,
    Card,
    Board,
    Beside,
}
/// A pin between two fingers: its step, all pins of that step before, the others, and the tooth where it is now
#[derive(Clone, Copy)]
struct Pin {
    col: usize,
    was: u32,
    others: u32,
    row: usize,
}
pub struct BoxState {
    pub motion: MbMove,
    pub tune: MbTune,
    pub lid: f32,
    pub close: f32,
    pub board: bool,
    pub col: usize,
    pub row: usize,
    /// The first step that is seen of the board, in steps
    pub start: f32,
    pub preview: bool,
    pub key: f32,
    pub teeth: [f32; 18],
    /// A pin was set or pulled; whoever keeps the tune clears it.
    pub dirty: bool,
    /// So many cylinders further on, or back: `put` brings that one.
    pub ask: i8,
    /// The card was touched: somebody wants to see all of them.
    names: bool,
    /// The board is asked to come out, or to go back, by a paper over the box.
    wants: Option<bool>,
    /// What such a paper sounds like
    says: Option<(Sound, f32)>,
    /// This one may be thrown away; another only gives a little.
    pub loose: bool,
    /// How far its card is drawn out to the right, and whether it has gone
    pub pull: f32,
    pub away: bool,
    /// The button that has thrown one away is still held: it does not take the next one too.
    spent: bool,
    hand: Hand,
    open: bool,
    near: bool,
    /// Steps that Y has been held
    hold: u8,
    a: u8,
    /// Steps until the board is out or back, and whether that has just begun: the place under the finger is another one then
    rolls: u8,
    fresh: bool,
    /// The spring played when the crank or the board took its place.
    went: bool,
    /// Where down is for the box, right, away and up, and the other axis of the hand's frame
    down: [f32; 3],
    away_axis: [f32; 3],
    /// It is tipped so far that the lid goes where its weight takes it, to this angle.
    fell: Option<f32>,
    /// Steps until a shake makes the lid knock again
    rattle: u8,
    /// The lid has knocked and has not left that end since.
    struck: bool,
    /// The other card is on its way in
    slid: bool,
    remaining: f32,
    goal: f32,
    last: Option<usize>,
    skip: bool,
    ratchet: f32,
    back: f32,
    /// Where the board is on its way to
    want: f32,
    repeat: u8,
    pin: Option<Pin>,
    /// The finger on the board draws it to the side, or a pin up and down
    sideways: Option<bool>,
    /// It looks at another place than the one that is played.
    aside: bool,
    /// The board was let go while it moved: steps in a step
    flick: f32,
}
impl Default for BoxState {
    fn default() -> Self {
        let mut tune = MbTune::default();
        mb_clear(&mut tune, 48);
        Self {
            motion: MbMove::default(),
            tune,
            lid: OPEN,
            close: 0.,
            board: false,
            col: 0,
            row: 0,
            start: 0.,
            preview: false,
            key: 0.,
            teeth: [0.; 18],
            dirty: false,
            ask: 0,
            names: false,
            wants: None,
            says: None,
            loose: false,
            pull: 0.,
            away: false,
            spent: false,
            hand: Hand::None,
            open: true,
            near: false,
            hold: 0,
            a: 0,
            rolls: 0,
            fresh: false,
            went: false,
            down: [0., 0., -1.],
            away_axis: [0., 1., 0.],
            fell: None,
            rattle: 0,
            struck: true,
            slid: false,
            remaining: 0.,
            goal: 0.,
            last: None,
            skip: false,
            ratchet: 0.,
            back: 0.,
            want: 0.,
            repeat: 0,
            pin: None,
            sideways: None,
            aside: false,
            flick: 0.,
        }
    }
}
impl Toy<BoxState> {
    /// Another cylinder. Lid, spring and hands stay as they are.
    pub fn put(&mut self, mut t: MbTune) {
        t.steps = t.steps.clamp(MB_LEAST as i16, MB_STEPS as i16);
        t.beat = t.beat.clamp(1, 12);
        t.bar = t.bar.clamp(1, 12);
        t.tempo = t.tempo.clamp(30, 900);
        let s = &mut self.state;
        s.slid = s.ask != 0;
        s.tune = t;
        (s.motion.at, s.motion.lash, s.remaining) = (0., 0., 0.);
        (s.col, s.start, s.want, s.dirty, s.ask) = (0, 0., 0., false, 0);
        (s.pin, s.flick) = (None, 0.);
        self.rest = false;
    }
    /// The same cylinder with another name, tempo or length, or other pins. It turns on from where it is.
    pub fn alter(&mut self, t: &MbTune) {
        let s = &mut self.state;
        s.tune = *t;
        let steps = t.steps.max(1);
        if s.motion.at >= steps as f32 {
            (s.motion.at, s.motion.lash) = (0., 0.);
        }
        s.col = s.col.min(steps as usize - 1);
        (s.start, s.want) = (s.first(s.start), s.first(s.want));
        self.rest = false;
    }
    /// The board moves to where this step is in its middle.
    pub fn look_at(&mut self, step: f32) {
        let s = &mut self.state;
        (s.want, s.flick, s.aside) = (s.first(finite(step) - SHOWN as f32 / 2.), 0., true);
        self.rest = false;
    }
    /// The list of all cylinders was asked for since the last time.
    pub fn names(&mut self) -> bool {
        core::mem::take(&mut self.state.names)
    }
    /// The board comes out, or goes back, without a button.
    pub fn unroll(&mut self, out: bool) {
        self.state.wants = Some(out);
        self.rest = false;
    }
    /// A paper that lies over the box is heard too.
    pub fn say(&mut self, sound: Sound, hard: f32) {
        self.state.says = Some((sound, hard));
        self.rest = false;
    }
    /// The card has gone, and nothing is in its frame until the next one comes in.
    pub fn gone(&mut self) -> bool {
        let gone = core::mem::take(&mut self.state.away);
        if gone {
            self.state.pull = 0.;
        }
        gone
    }
    /// Whether this one may be thrown away
    pub fn loose(&mut self, may: bool) {
        self.state.loose = may;
    }
    /// The changed pins are kept.
    pub fn kept(&mut self) {
        self.state.dirty = false;
    }
    /// One pin, in or out
    pub fn pin(&mut self, step: usize, tooth: usize) {
        if step < self.state.tune.steps as usize && tooth < 18 {
            self.state.tune.pin[step] ^= 1 << tooth;
        }
    }
    pub fn wind(&mut self, seconds: f32) {
        let m = &mut self.state.motion;
        m.spring = finite(seconds).clamp(0., FULL);
        m.runs = m.spring > 0.;
        self.rest = false;
    }
    /// It is turned in the hand: where down is in it now, and the other axis of the hand's frame. Tipped to the front the lid falls
    /// shut and holds the works, on its head it hangs open. The hand that puts it down puts the lid back as well.
    pub fn turned(&mut self, down: [f32; 3], back: [f32; 3]) {
        let s = &mut self.state;
        (s.down, s.away_axis) = (down.map(axis), back.map(axis));
        self.rest = false;
    }
    /// It goes back into the drawer: nothing in it runs on.
    pub fn still(&mut self) {
        let s = &mut self.state;
        s.let_go(true);
        s.flick = 0.;
        (s.motion.runs, s.went, s.preview, s.board, s.remaining, s.goal, s.a) = (false, false, false, false, 0., 0., 0);
        s.motion.crank_w = 0.;
    }
}
impl BoxState {
    /// The card follows the hand to the side. Out of its frame it goes on by itself when it is let go, before that it slides back.
    fn draw_out(&mut self, i: &Input, o: &mut Events) {
        if self.away {
            return;
        }
        let was = self.pull.abs();
        self.spent &= i.key(DOWN);
        let pen = self.hand == Hand::Card && i.held && !i.cancel;
        let key = i.key(DOWN) && !self.spent && self.ask == 0;
        let most = if self.loose { GONE } else { 0.2 };
        if self.loose && !pen && was >= OUT {
            self.pull += 0.45 * self.pull.signum();
            self.away = self.pull.abs() >= GONE;
            self.spent = self.away;
        } else if pen && i.drag {
            let by = i.pos[0] - i.start[0];
            self.pull = (by.abs() - 0.3).clamp(0., most) * by.signum();
        } else if key {
            self.pull = (self.pull + 0.06).min(most);
        } else {
            approach(&mut self.pull, 0., 0.3);
        }
        if (was < OUT) != (self.pull.abs() < OUT) {
            o.hit(Sound::Paper, 0.6, 0., 0);
        }
    }
    fn strike(&mut self, k: usize, s: Sound, p: f32, o: &mut Events) {
        self.teeth[k] = p;
        o.hit(s, p, (k as f32 - 8.5) * 0.06, k as u8);
    }
    /// The lid holds the works while it is shut.
    fn free(&self) -> bool {
        self.lid > FREE
    }
    /// The finger lets go of a pin: it stays where it is, or goes back to where it came from.
    fn let_go(&mut self, stays: bool) {
        let Some(p) = self.pin.take() else { return };
        if !stays {
            self.tune.pin[p.col] = p.was;
        }
        self.dirty |= self.tune.pin[p.col] != p.was;
    }
    /// A finger that goes up or down on the board takes a pin along, a new one where there was none.
    fn slide(&mut self, i: &Input, o: &mut Events) {
        let row = |y: f32| (y - BOARD.1) / ROW;
        let (at, first) = (row(i.pos[1]), (row(i.start[1]).max(0.) as usize).min(17));
        let mut p = match self.pin {
            Some(p) => p,
            None => {
                let c = self.start + (i.start[0] - BOARD.0) / STEP;
                if c >= self.tune.steps as f32 {
                    return;
                }
                let was = self.tune.pin[c as usize];
                Pin { col: c as usize, was, others: was & !(1 << first), row: first }
            }
        };
        if self.pin.is_none() || (at - p.row as f32 - 0.5).abs() > 0.5 + KEEPS {
            p.row = (at.max(0.) as usize).min(17);
            self.strike(p.row, Sound::Pluck, 0.45, o);
        }
        self.tune.pin[p.col] = p.others | 1 << p.row;
        (self.col, self.row, self.pin) = (p.col, p.row, Some(p));
    }
    fn roll(&mut self, out: bool, o: &mut Events) {
        self.let_go(true);
        (self.flick, self.aside) = (0., false);
        // the board comes when the lid is up
        self.fresh = true;
        self.rolls = ROLLS + if out { ((OPEN - self.lid) / SWINGS) as u8 } else { 0 };
        self.board = out;
        self.went |= self.motion.runs;
        self.motion.runs = !out && self.went && self.motion.spring > 0.;
        self.went &= out;
        // a hand on the crank stays there; a button that is still held means nothing any more
        if self.hand != Hand::Crank {
            self.hand = Hand::None;
        }
        (self.preview, self.skip, self.remaining, self.a, self.hold) = (false, true, 0., 0, 0);
        self.open |= out;
        self.col = (self.motion.at as usize).min(self.tune.steps as usize - 1);
        self.want = self.first(self.col as f32 - 3.);
        self.start = self.want;
        o.hit(Sound::Release, if out { 0.7 } else { 0.5 }, 0., 0);
    }
    fn first(&self, at: f32) -> f32 {
        at.clamp(0., (self.tune.steps as f32 - SHOWN as f32).max(0.))
    }
    /// The wood beside crank and key: there is nothing for the finger.
    pub fn wood(&self, [x, y]: [f32; 2]) -> bool {
        !self.board && x.abs() > POST - 1.25 && y.abs() > 1.75
    }
    /// What lies there is only tapped.
    pub fn taps(&self, at: [f32; 2]) -> bool {
        matches!(self.grip(at), Hand::Cylinder | Hand::None)
    }
    fn grip(&self, [x, y]: [f32; 2]) -> Hand {
        if self.wood([x, y]) {
            Hand::None
        } else if x > POST - 1.25 {
            Hand::Crank
        } else if self.rolls > 0 {
            Hand::None
        } else if self.board {
            let on = x >= BOARD.0 && (BOARD.1..BOARD.1 + 18. * ROW).contains(&y) && x < BOARD.0 + SHOWN as f32 * STEP;
            if on {
                Hand::Board
            } else {
                Hand::Beside
            }
        } else if x < 1.25 - POST {
            Hand::Key
        } else if y < -2.3 {
            Hand::Card
        } else if y > 1.7 || self.lid < 45. {
            Hand::Lid
        } else if y > 0.1 {
            Hand::Cylinder
        } else {
            Hand::Comb
        }
    }
    fn wind(&mut self, d: f32, o: &mut Events) {
        let m = &mut self.motion;
        let was = m.spring;
        m.spring = (was + d * WOUND).min(FULL);
        m.runs = false;
        self.ratchet += (m.spring - was) / WOUND;
        if self.ratchet >= RATCHET {
            self.ratchet %= RATCHET;
            // a full spring is stiff
            o.hit(Sound::Wind, 0.6 + 0.4 * m.spring / FULL, -0.7, 0);
        }
        if m.spring == FULL && was < FULL {
            o.hit(Sound::Stop, 0.8, -0.7, 0);
        }
    }
    /// Along the comb as far as `x`, in teeth: none is left out
    fn along(&mut self, x: f32, o: &mut Events) {
        if self.last.is_some_and(|l| (x - l as f32 - 0.5).abs() <= 0.5 + KEEPS) {
            return;
        }
        let k = (x.max(0.) as usize).min(17);
        if self.last == Some(k) {
            return;
        }
        // farther than any hand strokes in a step: the pen was lifted and has come down there
        let from = self.last.filter(|l| l.abs_diff(k) <= 9).unwrap_or(k);
        for j in 1..=from.abs_diff(k).max(1) {
            let next = match k.cmp(&from) {
                core::cmp::Ordering::Greater => from + j,
                core::cmp::Ordering::Less => from - j,
                core::cmp::Ordering::Equal => k,
            };
            self.strike(next, Sound::Pluck, 0.6, o);
        }
        self.last = Some(k);
    }
    fn walk(&mut self, i: &Input, o: &mut Events) {
        const WAY: u16 = LEFT | RIGHT | UP | DOWN;
        self.repeat = if i.keys & WAY == 0 || i.pressed & WAY != 0 { 0 } else { self.repeat + 1 };
        let again = self.repeat >= 22;
        if again {
            self.repeat = 17;
        }
        let go = |k| i.press(k) || again && i.key(k);
        let end = self.tune.steps as usize - 1;
        let (was, row) = (self.col, self.row);
        // it is a cylinder: whoever sets out anew at one end goes on at the other
        if go(LEFT) {
            self.col = if was == 0 && i.press(LEFT) { end } else { was.saturating_sub(1) };
        }
        if go(RIGHT) {
            self.col = if was == end && i.press(RIGHT) { 0 } else { (was + 1).min(end) };
        }
        if go(UP) {
            self.row = (self.row + 1).min(17);
        }
        if go(DOWN) {
            self.row = self.row.saturating_sub(1);
        }
        if self.row != row {
            self.strike(self.row, Sound::Pluck, 0.3, o);
        }
        if self.col != was {
            self.flick = 0.;
            let c = self.col as f32;
            self.want = self.first(self.want.clamp(c - (SHOWN - 2) as f32, (c - 1.).max(0.)));
        }
    }
    fn board_input(&mut self, i: &Input, o: &mut Events) {
        if i.press(Y) {
            (self.preview, self.aside) = (!self.preview, false);
        }
        self.walk(i, o);
        let mut set = i.press(A) && self.pin.is_none();
        if self.hand == Hand::Board {
            let by = i.delta[0] / STEP;
            let far = [0, 1].map(|k| (i.pos[k] - i.start[k]).abs());
            if i.down {
                (self.want, self.flick, self.sideways) = (self.start, 0., None);
            }
            if i.drag && self.sideways.is_none() {
                self.sideways = Some(far[0] >= far[1]);
            }
            match self.sideways {
                Some(false) if i.cancel => self.let_go(false),
                Some(false) if i.drag => {
                    self.slide(i, o);
                    if i.up {
                        self.let_go(true);
                    }
                }
                Some(true) if i.drag => {
                    // under the finger it stands still
                    self.want = self.first(self.start - by);
                    (self.start, self.aside) = (self.want, true);
                    // a pen that has left says nothing for some steps
                    if i.quiet == 0 && !i.up {
                        self.flick = (self.flick * 0.6 - by * 0.4).clamp(-FAST, FAST);
                    }
                }
                _ => {}
            }
            let c = self.start + (i.start[0] - BOARD.0) / STEP;
            if i.tap() && c < self.tune.steps as f32 {
                self.col = c as usize;
                self.row = (((i.start[1] - BOARD.1) / ROW) as usize).min(17);
                set = true;
            }
        }
        if set {
            self.tune.pin[self.col] ^= 1 << self.row;
            self.dirty = true;
            let sound = if self.tune.pin[self.col] >> self.row & 1 != 0 { Sound::Pluck } else { Sound::Peg };
            self.strike(self.row, sound, 0.6, o);
        }
        if i.press(B) || self.hand == Hand::Beside && i.tap() {
            self.roll(false, o);
        }
        if self.hand != Hand::Board || i.up {
            self.flick = if self.flick.abs() < 0.02 { 0. } else { self.flick * RUNS_ON };
            if self.flick != 0. {
                self.want = self.first(self.start + self.flick);
                self.start = self.want;
            }
        }
        // the step that is played stays in sight, but for a hand that looks at another place: until it comes by there
        if self.motion.speed.abs() > 0.2 && self.hand != Hand::Board {
            let at = self.motion.at;
            let seen = (self.want + 2.0..=self.want + SHOWN as f32 - 5.).contains(&at);
            self.aside &= !seen;
            if !seen && !self.aside {
                self.want = self.first(at - 3.);
            }
        }
        follow(&mut self.start, self.want, 0.18);
    }
    fn box_input(&mut self, i: &Input, o: &mut Events) {
        if self.hand == Hand::Key && i.drag {
            let way = self.back - i.turn(-HELD, 0.);
            self.back = way.clamp(-BACK, 0.);
            self.wind(way.max(0.), o);
        }
        if i.key(UP) {
            self.wind(0.075, o);
        }
        if i.released & UP != 0 {
            self.motion.runs = self.motion.spring > 0.;
        }
        if self.hand == Hand::Lid && i.drag {
            let was = self.lid;
            self.lid = (was + (i.delta[1] * 24.).clamp(-HEAVY, HEAVY)).clamp(0., OPEN);
            self.open = self.lid >= 45.;
            self.lands(0.3 + 0.3 * ((self.lid - was).abs() / SWINGS).min(1.), o);
        }
        if self.lid > 45. {
            let pad = i.pad[0];
            if self.hand == Hand::Comb && !i.cancel {
                self.along((i.pos[0] - COMB) / TOOTH, o);
            } else if pad.abs() > if self.last.is_some() { 0.08 } else { 0.3 } {
                // it sets out from the middle
                self.last = self.last.or(Some(if pad > 0. { 8 } else { 9 }));
                self.along((pad * 1.1 + 1.) * 9., o);
            } else {
                self.last = None;
            }
        }
        if i.up {
            match self.hand {
                Hand::Key => self.motion.runs = self.motion.spring > 0.,
                Hand::Lid if i.tap() => self.open = !self.open,
                Hand::Cylinder if i.tap() => return self.roll(true, o),
                _ => {}
            }
        }
        self.draw_out(i, o);
        self.names |= self.hand == Hand::Card && i.tap();
        let on = i.press(RIGHT) as i8 - i.press(LEFT) as i8;
        if on != 0 && self.ask == 0 {
            o.hit(Sound::Paper, 0.6, 0., 0);
        }
        self.ask = self.ask.saturating_add(on);
        if i.press(A) {
            self.skip = self.motion.runs;
            self.motion.runs = false;
            self.remaining = if self.skip { 0. } else { self.beat() };
        }
        self.a = if i.key(A) && !self.skip { self.a.saturating_add(1) } else { 0 };
        if i.press(Y) || i.key(Y) && self.hold > 0 {
            self.hold = self.hold.saturating_add(1);
            if self.hold == 24 {
                self.near = !self.near;
                self.open |= self.near;
            }
        }
        if i.released & Y != 0 {
            if (1..24).contains(&self.hold) {
                self.open = !self.open;
            }
            self.hold = 0;
        }
        self.near &= self.open;
    }
    /// The steps from here to a little behind the next beat, or behind one more than those that still wait
    fn beat(&self) -> f32 {
        let (at, beat) = (self.motion.at, self.tune.beat as f32);
        let from = if self.remaining > 0. { at + self.remaining - BEHIND } else { at };
        ((from / beat + 0.01) as i32 + 1) as f32 * beat + BEHIND - at
    }
    /// Steps in a second
    fn pace(&self) -> f32 {
        self.tune.tempo as f32 / 60.
    }
    /// A lid is held up by its stop and shut by its weight, until the box is tipped so far that neither does it.
    fn falls(&mut self, i: &Input) {
        let [_, y, z] = in_frame(i.ground, self.down, self.away_axis);
        let was = self.fell;
        let tipped = z > -0.25 || y < -0.75;
        self.fell = if tipped || was.is_some() && (z > -0.55 || y < -0.55) {
            let to = libm::atan2f(z, -y).to_degrees();
            Some(if y * y + z * z < 0.12 {
                // on its side the hinge stands upright, and the weight does nothing
                was.unwrap_or(self.lid)
            } else if to < -90. {
                OPEN
            } else {
                to.clamp(0., OPEN)
            })
        } else {
            None
        };
        // whoever tips the console and not the box in it finds the lid as it fell
        if was.is_some() && self.fell.is_none() && i.ground != UPRIGHT {
            self.open = self.lid >= 45.;
        }
    }
    /// Shaken, it leaves its end a little and knocks there.
    fn rattles(&mut self, i: &Input) {
        self.rattle = self.rattle.saturating_sub(1);
        let end = self.lid == 0. || self.lid == OPEN;
        if i.shake > 0.25 && self.rattle == 0 && end && self.lid == self.target() {
            self.rattle = 11;
            let by = LEAVES + 7. * i.shake;
            self.lid = if self.lid == 0. { by } else { OPEN - by };
            self.struck = false;
        }
    }
    fn swing(&mut self, o: &mut Events) {
        let to = self.target();
        approach(&mut self.lid, to, SWINGS);
        self.lands(0.6, o);
    }
    /// It is not shut before the board is back.
    fn target(&self) -> f32 {
        if let (Some(to), true) = (self.fell, self.rolls == 0 && !self.board) {
            to
        } else if self.open || self.rolls > 0 {
            OPEN
        } else {
            0.
        }
    }
    /// The lid knocks at both ends, whoever brings it there; open it lets the spring go.
    fn lands(&mut self, hard: f32, o: &mut Events) {
        let end = self.lid == 0. || self.lid == OPEN;
        if end && !self.struck {
            o.hit(if self.lid == 0. { Sound::Shut } else { Sound::Open }, hard, 0., 0);
            self.motion.runs |= self.lid == OPEN && self.motion.spring > 0. && !self.board;
        }
        self.struck = end || self.struck && !(LEAVES..OPEN - LEAVES).contains(&self.lid);
    }
    fn plays(&self) -> bool {
        self.motion.runs && self.free()
    }
}
impl Rules for BoxState {
    const ID: u8 = 10;
    fn tick(&mut self, i: &Input, _: &Tune<'_>, o: &mut Events) {
        for v in &mut self.teeth {
            follow(v, 0., 0.2);
        }
        if let Some((sound, hard)) = self.says.take() {
            o.hit(sound, hard, 0., 0);
        }
        if i.down {
            self.hand = self.grip(i.start);
        }
        if self.hand == Hand::Crank && i.drag && !self.fresh {
            self.went |= self.motion.runs;
            (self.motion.runs, self.remaining) = (false, 0.);
            self.goal = (self.goal - i.turn(if self.board { POST } else { HELD }, 0.)).clamp(-1., 1.);
        }
        self.fresh = false;
        self.rolls = self.rolls.saturating_sub(1);
        if core::mem::take(&mut self.slid) {
            o.hit(Sound::Paper, 0.4, 0., 0);
        }
        let wants = self.wants.take().is_some_and(|w| w != self.board);
        if i.press(X) || wants {
            self.roll(!self.board, o);
        } else if self.board {
            self.board_input(i, o);
        } else {
            self.box_input(i, o);
        }
        if i.up {
            if self.hand == Hand::Crank && !self.board {
                self.motion.runs |= core::mem::take(&mut self.went) && self.motion.spring > 0.;
            }
            self.hand = Hand::None;
            self.goal = 0.;
        }
        if self.hand != Hand::Lid {
            self.falls(i);
            self.rattles(i);
            self.swing(o);
        }
        follow(&mut self.close, self.near as u8 as f32, 0.14);
        self.key = self.motion.spring / WOUND;
        if self.motion.runs && !self.free() {
            self.motion.speed = 0.;
            return;
        }
        for _ in 0..4 {
            let goal = if self.hand == Hand::Crank {
                self.goal * 32.
            } else if self.preview || self.a >= 22 {
                self.pace() / mb_ratio(&self.tune)
            } else if self.remaining > 0. {
                // beats that still wait hurry it on, and softly it comes to its end
                let more = (self.remaining / self.tune.beat as f32 - 1.).max(0.);
                (self.pace() * (1. + 3. * more)).min(self.remaining * 9.) / mb_ratio(&self.tune)
            } else {
                0.
            };
            let mut hits = [MbHit::default(); 8];
            let n = mb_step(&mut self.motion, &self.tune, goal, &mut hits, 8, DT);
            if self.hand == Hand::Crank {
                self.goal = (self.goal - self.motion.crank_w * DT).clamp(-1., 1.);
            }
            self.remaining -= self.motion.speed.max(0.) * DT;
            if self.remaining < 0.02 {
                self.remaining = 0.;
            }
            for h in &hits[..n as usize] {
                let mut mask = self.tune.pin[h.step as usize] & 0x3ffff;
                while mask != 0 {
                    let j = mask.trailing_zeros() as usize;
                    mask &= mask - 1;
                    let sound = match h.what as i32 {
                        MB_TOUCH => Sound::Tooth,
                        MB_PLUCK => Sound::Pluck,
                        _ => Sound::Clack,
                    };
                    self.strike(j, sound, h.hard, o);
                }
            }
        }
    }
    fn idle(&self) -> bool {
        !self.plays()
            && self.motion.crank_w == 0.
            && !self.preview
            && self.remaining == 0.
            && self.ask == 0
            && self.pull == 0.
            && self.says.is_none()
            && self.wants.is_none()
            && self.rolls == 0
            && self.start == self.want
            && self.flick == 0.
            && self.pin.is_none()
            && self.teeth == [0.; 18]
            && self.lid == self.target()
            && self.close == self.near as u8 as f32
    }
    fn encode(&self) -> [u8; 8] {
        let [a, b] = ((self.motion.spring * 100.) as u16).to_le_bytes();
        [self.open as u8, a, b, self.motion.runs as u8, 0, 0, 0, 0]
    }
    fn decode(&mut self, b: [u8; 8]) {
        self.open = b[0] == 1;
        self.lid = if self.open { OPEN } else { 0. };
        self.motion.spring = u16::from_le_bytes([b[1], b[2]]).min(20000) as f32 / 100.;
        self.motion.runs = b[3] == 1 && self.motion.spring > 0.;
        self.key = self.motion.spring / WOUND;
    }
}
