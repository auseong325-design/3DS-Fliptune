// SPDX-License-Identifier: MIT
//! The same for every toy whose rules are in `crates/toys`: finger, buttons, pad and tilt go to the rules, the bar with the way back,
//! sounds, a few bytes that are kept, and sleep when nothing moves. A toy writes a `Thing`: what it looks like and how it sounds.
use super::{
    bar::{self, Button},
    room::{self, Eye, Hold, Lazy},
    turn::{Solid, Turn, Turned, Under},
    voices::Voices,
    Given, Pass, Toy, Want,
};
use crate::{
    input::Finger,
    kit,
    model::{Now, Playing, Setting},
    scene::Moment,
    words::Words,
    Input, Intent, Keys, Model,
};
use alloc::{borrow::Cow, string::String, vec::Vec};
use ft_draw::{List, Look, Mat, Rgba, Sprite, Tex, Type, Upload};
use ft_text::turn;
use ft_toys as rules;

/// Seconds: a pen may bounce; the nearest part stirs when an empty place is touched; after B the hand takes the thing up as it is, or
/// waits so long for one that has to be brought back first (`Thing::stands`); B held so long goes back even when the toy has its own
/// use for it
const BOUNCE: f32 = 0.05;
/// The same where keys are typed on: one picture without the pen; and how far apart two keys are at least, in points
const BLINK: f32 = 0.025;
const KEY: f32 = 10.0;
const STIR: f32 = 0.2;
const SETTLE: f32 = 0.15;
const LONG: f32 = 0.5;
const HOLD: f32 = 0.5;
/// So high above the mat the hand is when it comes out of the drawer, in cm: from there the shadow draws together
pub const LIFTED: f32 = 3.0;

/// The rules of a toy: `Toy` and `Handset` of `crates/toys`
pub trait Machine: Default + Send {
    fn touch(&mut self, t: rules::Touch);
    fn keys(&mut self, held: u16);
    fn pad(&mut self, x: f32, y: f32);
    fn tilt(&mut self, x: f32, y: f32);
    fn ground(&mut self, _down: [f32; 3]) {}
    fn shake(&mut self, power: f32);
    fn step(&mut self, t: &rules::Tune);
    fn events(&self) -> &[rules::Event];
    fn rest(&self) -> bool;
    fn bytes(&self) -> Vec<u8>;
    fn load(&mut self, b: &[u8]) -> bool;
}
macro_rules! machine {
    ($t:ty $(, $m:ident)?) => {
        impl$(<$m: rules::Rules + Send>)? Machine for $t {
            fn touch(&mut self, t: rules::Touch) { self.touch(t) }
            fn keys(&mut self, held: u16) { self.keys(held) }
            fn pad(&mut self, x: f32, y: f32) { self.pad(x, y) }
            fn tilt(&mut self, x: f32, y: f32) { self.tilt(x, y) }
            fn ground(&mut self, down: [f32; 3]) { self.ground(down) }
            fn shake(&mut self, power: f32) { self.shake(power) }
            fn step(&mut self, t: &rules::Tune) { self.step(t) }
            fn events(&self) -> &[rules::Event] { self.events() }
            fn rest(&self) -> bool { self.rest() }
            fn bytes(&self) -> Vec<u8> { self.save().to_vec() }
            fn load(&mut self, b: &[u8]) -> bool { self.load(b) }
        }
    };
}
machine!(rules::Toy<M>, M);
machine!(rules::phone::Phone);
machine!(rules::lie::Lie);

/// What a toy has to keep besides the bytes of its rules: with them at most 1 KB
pub trait Note: Default + Send {
    fn put(&self, out: &mut Vec<u8>);
    fn read(b: &[u8]) -> Self;
}
/// A path or a name
impl Note for String {
    fn put(&self, out: &mut Vec<u8>) {
        out.extend(self.as_bytes());
    }
    fn read(b: &[u8]) -> String {
        core::str::from_utf8(b).unwrap_or_default().into()
    }
}
/// Rules, and a note that is kept with them
#[derive(Default)]
pub struct Noted<R, N> {
    rules: R,
    pub note: N,
}
/// How many bytes `Toy::save` of `crates/toys` has
const SAVED: usize = 10;
impl<R, N: Note> Noted<R, N> {
    /// The note in what was kept (`Model::kept`)
    pub fn note(kept: &[u8]) -> N {
        N::read(kept.get(SAVED..).unwrap_or_default())
    }
}
impl<R, N> core::ops::Deref for Noted<R, N> {
    type Target = R;
    fn deref(&self) -> &R {
        &self.rules
    }
}
impl<R, N> core::ops::DerefMut for Noted<R, N> {
    fn deref_mut(&mut self) -> &mut R {
        &mut self.rules
    }
}
impl<R: Machine, N: Note> Machine for Noted<R, N> {
    fn touch(&mut self, t: rules::Touch) {
        self.rules.touch(t)
    }
    fn keys(&mut self, held: u16) {
        self.rules.keys(held)
    }
    fn pad(&mut self, x: f32, y: f32) {
        self.rules.pad(x, y)
    }
    fn tilt(&mut self, x: f32, y: f32) {
        self.rules.tilt(x, y)
    }
    fn ground(&mut self, down: [f32; 3]) {
        self.rules.ground(down)
    }
    fn shake(&mut self, power: f32) {
        self.rules.shake(power)
    }
    fn step(&mut self, t: &rules::Tune) {
        self.rules.step(t)
    }
    fn events(&self) -> &[rules::Event] {
        self.rules.events()
    }
    fn rest(&self) -> bool {
        self.rules.rest()
    }
    fn bytes(&self) -> Vec<u8> {
        let mut b = self.rules.bytes();
        self.note.put(&mut b);
        b
    }
    fn load(&mut self, b: &[u8]) -> bool {
        self.note = Self::note(b);
        self.rules.load(b.get(..SAVED).unwrap_or(b))
    }
}

/// How something sounds
pub struct Voice {
    /// The same knock recorded several times, one of them is heard
    pub takes: &'static [u16],
    /// Loudness of the hardest hit, 0 to 1. Beside music 0.5 is much.
    pub loud: f32,
    /// How far the pitch may differ from one time to the next, 0.05 for most things
    pub vary: f32,
}

/// What only this toy knows
pub trait Thing: Default + Send {
    type Rules: Machine;
    /// Its number in `toy` and its pictures in `art`
    const NUMBER: u8;
    const GROUP: u16;
    /// The lower screen: points to the centimetre, where the origin of the rules is seen, and the height that the finger touches,
    /// above the origin of what is drawn
    const CM: f32;
    const SPOT: (f32, f32);
    const FACE: f32;
    /// How far below the origin the mat lies: what is drawn stands on it
    const MAT: f32;
    /// The longest sound, in ms
    const LONG: u64 = 125;
    /// Points that a pen may tremble before it moves something, if that is more than the `SLOP` of the rules: for things that are
    /// shown small
    const STILL: f32 = 0.0;
    /// Keys are typed on it: the shortest time without the pen divides two presses.
    const QUICK: bool = false;
    /// How long the sound of this event is, if they differ much. Three are heard at once: a long one must not keep short ones waiting.
    /// 0: it waits for none of them.
    fn lasts(&self, _e: &rules::Event) -> u64 {
        Self::LONG
    }

    /// How it is held on the upper screen: a little from the side, never the same picture as below
    fn upper(&self, r: &Self::Rules) -> Hold;
    fn lower(&self, _r: &Self::Rules) -> Hold {
        Hold::straight(Self::CM, Self::SPOT, Self::FACE)
    }
    /// What the upper eye looks at: when the console leans, it goes around this place
    fn middle(&self, _r: &Self::Rules) -> [f32; 3] {
        [0.0; 3]
    }
    /// The place under a finger, in the measures of the rules
    fn place(&self, _r: &Self::Rules, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - Self::SPOT.0) / Self::CM, (Self::SPOT.1 - y) / Self::CM)
    }
    /// A place of the rules that lies flat over the lower screen (`over`) and stays there while the thing is turned
    fn fixed(&self, _r: &Self::Rules, _p: (f32, f32)) -> Option<(f32, f32)> {
        None
    }
    /// See `Toy::tips`.
    fn tips(&self, _w: &Words) -> Vec<&'static str> {
        Vec::new()
    }
    /// See `Toy::tips_above`.
    const TIPS_ABOVE: bool = false;
    /// The box it fills, about whose middle a hand turns it (`turn.rs`). `None`: not now, or not at all
    fn solid(&self, _r: &Self::Rules) -> Option<Solid> {
        None
    }
    /// The farthest end of something that hangs on it and stands out of that box: turned, it stays in the picture.
    fn end(&self, _r: &Self::Rules) -> Option<[f32; 3]> {
        None
    }
    /// The pose of a loose part on the way to the drawer. It can be folded back over the case.
    fn hanging(&self, _r: &Self::Rules, _there: f32, _turned: &mut Turned) {}
    /// Something for the finger that is only tapped: who draws the pen away from there turns the whole thing.
    fn only_tapped(&self, _r: &Self::Rules, _at: (f32, f32)) -> bool {
        false
    }
    /// A stroke that began on something that is only tapped, as the rules see it: does it push the thing along the mat instead of
    /// turning it? `None`: that is not to be told yet.
    fn pushes(&self, _r: &Self::Rules, _from: (f32, f32), _to: (f32, f32)) -> Option<bool> {
        Some(false)
    }
    /// It is being turned: what hangs loose in it, what sounds. `Motion::pull` is where its weight goes, seen from the thing.
    fn swung(&mut self, _r: &mut Self::Rules, _by: &rules::body::Motion) {}
    /// Its back is turned to the hand. If that is a working side too, the rules turn it over at once, without a way: about the
    /// upright axis (true) or the level one. `None`: there is only one working side.
    fn turned_over(&mut self, _r: &mut Self::Rules) -> Option<bool> {
        None
    }
    /// It has no use for the circle pad, or only while Y is held: that turns it then.
    const PAD: bool = false;
    /// Choose the part to show on a miss. Only its drawing moves.
    fn miss(&mut self, _r: &Self::Rules, _at: (f32, f32)) {}
    /// Is there something for the finger? If not, the nearest part stirs (`Easel::stir`).
    fn has(&self, r: &Self::Rules, at: (f32, f32)) -> bool;
    /// Albums whose small covers it shows, the most urgent first: nobody loads them otherwise
    fn covers(&self, _r: &Self::Rules, _out: &mut Vec<u32>) {}
    /// Before the rules move on: what else they want to be told (a clock, a battery, how many covers there are)
    fn feed(&mut self, _r: &mut Self::Rules, _m: &Moment) {}
    /// What the rules do not know and only the eye sees, by one step of 1/60 s. True while it moves
    fn step(&mut self, _r: &Self::Rules) -> bool {
        false
    }
    /// The rules are not at rest, but the last step changed nothing that is seen: a light that burns on, a pen that lies still
    fn unseen(&self) -> bool {
        false
    }
    /// A quiet picture can still have a clock running behind it.
    fn ticking(&self, _r: &Self::Rules) -> bool {
        false
    }
    /// After the rules moved on, before the sounds of their events are asked for. A sound that no event asks for, a hum that goes on
    fn after(&mut self, _r: &Self::Rules) -> Option<Voice> {
        None
    }
    /// The console is closed, or the app may end.
    fn shut(&mut self, _r: &mut Self::Rules) {}
    /// See `Toy::lid`.
    fn lid(&mut self, _r: &mut Self::Rules) {}
    /// What it asks the player for without an action of the rules: the camera, work. Once in every picture, and with `gone` when it
    /// goes back, where it closes what it has opened.
    fn orders(&mut self, _r: &mut Self::Rules, _gone: bool, _out: &mut Vec<Intent>) {}
    /// See `Toy::uploads`. `gone`: it has been put back, what it made is dropped now.
    fn uploads(&mut self, _r: &Self::Rules, _gone: bool, _out: &mut Vec<Upload>) {}
    /// How high the voice that was asked for last shall be, 1 as it was recorded: for things that play notes
    fn pitch(&self) -> f32 {
        1.0
    }
    /// `None`: silent
    fn sound(&mut self, e: &rules::Event) -> Option<Voice>;
    /// What it asks for besides pause, next, previous and a place of the song, which are done already
    fn act(&mut self, _a: &rules::Action, _out: &mut Vec<Intent>) -> Option<Want> {
        None
    }
    fn given(&mut self, _g: Given) {}
    /// B belongs to the rules for the moment: there is something to take back, or the toy has a use for it
    fn takes_b(&self, _r: &Self::Rules) -> bool {
        false
    }
    /// It goes back into the drawer: what the rules would hold on to for ever is let go
    fn put_down(&mut self, _r: &mut Self::Rules) {}
    /// See `Toy::may_dim`
    fn may_dim(&self) -> bool {
        true
    }
    /// After `put_down`: no, as long as it stands in a way that cannot be turned into its picture in the drawer
    fn stands(&self, _r: &Self::Rules) -> bool {
        true
    }
    /// The part of the way up from the mat on which the hand only pulls it out of something that stays there: the eye begins to move
    /// after that. See `Easel::below`.
    fn pulled(&self, _r: &Self::Rules) -> f32 {
        0.0
    }
    /// What stands on the mat beside the thing and is not carried along (`Easel::mat` is true here): `draw` calls it when the
    /// thing lies there too; while that is on its way between the drawer and the mat, the `Stage` does.
    fn beside(&mut self, _r: &Self::Rules, _e: &mut Easel) {}
    /// Draws all of it, on both screens with the same measures
    fn draw(&mut self, r: &Self::Rules, e: &mut Easel);
    /// Flat things over the lower screen, under the bar: a card with numbers
    fn over(&mut self, _r: &Self::Rules, _m: &Moment, _l: &mut List, _t: &mut Type) {}
}

/// One of the two screens while a thing is drawn on it. The mat lies there already.
pub struct Easel<'a> {
    pub l: &'a mut List,
    pub t: &'a mut Type,
    pub m: &'a Moment<'a>,
    pub eye: Eye,
    pub lower: bool,
    /// Lies on the mat. If not, it is in a hand.
    pub mat: bool,
    /// The mat below the hand. Without it and without `mat` the thing is seen alone and throws no shadow.
    pub ground: Option<Ground<'a>>,
    /// 0, and once up to 1 and back after an empty place was touched
    pub stir: f32,
}
/// The mat while the thing is above it. It is seen by the eye that looks at the thing when that lies there, and it has its own list,
/// which comes in slowly.
pub struct Ground<'a> {
    pub l: &'a mut List,
    pub eye: Eye,
    /// How far the thing is still above its place, in cm
    pub high: f32,
    /// How much of the way from the drawer it has come: 0 in the hand, 1 on the mat
    pub there: f32,
    /// How the thing is turned by hand. The eye of the thing goes round with it, shadows of `Easel::shadow` too; who throws one of
    /// its own (`Easel::floor`) has to ask here.
    pub turned: Option<Turned>,
}
impl Easel<'_> {
    /// 0 while it lies as it was made for, 1 when it is turned away: what is painted for the view from the front goes with it.
    pub fn away(&self) -> f32 {
        self.ground.as_ref().and_then(|g| g.turned.as_ref()).map_or(0.0, |t| t.away)
    }
    /// How the thing lies before the eye without what a hand has turned: for what depends on its way out of the drawer
    pub fn unturned(&self) -> Mat {
        let view = self.eye.cam.view;
        self.ground.as_ref().and_then(|g| g.turned.as_ref()).map_or(view, |t| view * super::turn::undone(&t.at))
    }
    /// The angle at which the eye looks down on the mat, 0 straight from above. A hand that turns the thing before it does not count.
    pub fn down(&self) -> f32 {
        libm::acosf(self.unturned().direction([0.0, 0.0, 1.0])[2].clamp(-1.0, 1.0))
    }
    /// What the meshes that follow are made of (`room::PLASTIC` and so on)
    pub fn look(&mut self, l: Look) {
        self.l.look(&room::look(&self.eye, l));
    }
    pub fn mesh(&mut self, mesh: Tex, tex: Tex, at: &Mat) {
        self.l.mesh(mesh, 0, tex, at, Rgba::WHITE);
    }
    /// Clear parts, after everything that is seen through them
    pub fn glass(&mut self, mesh: Tex, tex: Tex, at: &Mat) {
        self.l.mesh(mesh, 1, tex, at, Rgba::WHITE);
    }
    /// See `room::shadow`. Before the thing itself
    pub fn shadow(&mut self, s: &Sprite, half: (f32, f32), at: &Mat, below: f32, high: f32, dark: f32) {
        if let Some(Ground { l, eye, there, turned: Some(t), .. }) = &mut self.ground {
            t.shadow(l, eye, s, half, at, below, high, dark * *there * *there, None);
        } else if let Some((l, eye, up, k)) = self.floor() {
            room::shadow(l, eye, s, half, at, below + up, high + up, dark * k);
        }
    }
    /// The same for something opaque that lies on the mat, which hides most of its own shadow: that is not painted. `hides`: how far
    /// it reaches from the middle of `at` for certain
    pub fn shadow_beside(&mut self, s: &Sprite, half: (f32, f32), hides: (f32, f32), at: &Mat, below: f32, dark: f32) {
        if let Some(Ground { l, eye, there, turned: Some(t), .. }) = &mut self.ground {
            t.shadow(l, eye, s, half, at, below, 0.0, dark * *there * *there, Some(hides));
        } else if let Some((l, eye, _, 1.0)) = self.floor() {
            room::shadow_beside(l, eye, s, half, hides, at, below, dark);
        } else {
            self.shadow(s, half, at, below, 0.0, dark);
        }
    }
    /// The mat, if there is one: its list and the eye on it, how far above it the thing is held, and how much is to be seen of
    /// shadows
    pub fn floor(&mut self) -> Option<(&mut List, &Eye, f32, f32)> {
        match &mut self.ground {
            // a shadow is sharp and dark only below what lies there
            Some(g) => Some((g.l, &g.eye, g.high, g.there * g.there)),
            None if self.mat => Some((self.l, &self.eye, 0.0, 1.0)),
            None => None,
        }
    }
    /// The mat below the hand, for what stands there and moves while the thing is carried: how much of the way it has come is in
    /// `Ground::there`
    pub fn below(&mut self) -> Option<Easel<'_>> {
        let g = self.ground.as_mut()?;
        let (m, lower, stir) = (self.m, self.lower, self.stir);
        Some(Easel { l: g.l, t: self.t, m, eye: g.eye, lower, mat: true, ground: None, stir })
    }
    /// A line of writing on something at `at`, see `room::Ink`
    pub fn write(&mut self, ink: &room::Ink, at: &Mat, s: &str, x: f32, foot: f32) {
        let on = self.eye.before(at);
        ink.write(self.l, self.t, &self.eye, &on, s, x, foot);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Thing,
    /// A part that is only tapped: the pen may still turn the whole thing
    Loose,
    Turn(Under),
    /// See `Thing::fixed`; it is only tapped, too.
    Fixed,
    Button(Button),
    Nothing,
}
/// What of the bar can change
type Bar = (Playing, u32, u32, Option<Button>);

pub struct Stage<T: Thing> {
    pub thing: T,
    rules: T::Rules,
    kept: Option<Vec<u8>>,
    grip: Option<Grip>,
    turn: Turn,
    /// Its box as it was the last time that one could turn it
    solid: Option<Solid>,
    /// The thing alone while it is turned: it is laid over the mat
    alone: List,
    finger: (f32, f32),
    /// Where the finger came down, and what is left out of its way since it moves
    from: (f32, f32),
    still: Option<(f32, f32)>,
    /// A stroke that may yet become a push (`Thing::pushes`)
    pushing: bool,
    gone: f32,
    /// What was held while it came up belongs to the drawer, until it is let go
    old: Keys,
    held_b: f32,
    took_b: bool,
    owed: f32,
    stir: f32,
    tilt: [Lazy; 2],
    last_tilt: (f32, f32),
    sensors: bool,
    pen: Finger,
    voices: Voices,
    wants: Option<Want>,
    /// Put back, and `uploads` has not been told yet
    left: bool,
    /// Seconds since the hand wanted to put it back
    away: Option<f32>,
    bar: Option<Bar>,
    title: String,
    /// The title of the song that runs through the bar
    name: kit::Run,
}
impl<T: Thing> Default for Stage<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T: Thing> Stage<T> {
    pub fn new() -> Self {
        Self::with(T::default())
    }
    pub fn with(thing: T) -> Self {
        Stage {
            thing,
            rules: T::Rules::default(),
            kept: None,
            grip: None,
            turn: Turn::default(),
            solid: None,
            alone: List::default(),
            finger: (0.0, 0.0),
            from: (0.0, 0.0),
            still: None,
            pushing: false,
            gone: 0.0,
            old: Keys::default(),
            held_b: 0.0,
            took_b: false,
            owed: 0.0,
            stir: 0.0,
            tilt: [Lazy::default(); 2],
            last_tilt: (0.0, 0.0),
            sensors: false,
            pen: Finger::default(),
            voices: Voices::lasting(T::LONG),
            wants: None,
            left: false,
            away: None,
            bar: None,
            title: String::new(),
            name: kit::Run::default(),
        }
    }
    #[cfg(test)]
    pub fn stirs(&self) -> bool {
        self.stir > 0.0
    }
    pub fn rules(&self) -> &T::Rules {
        &self.rules
    }
    /// Lies as it was left the last time
    fn begin(&mut self, m: &Moment) {
        if self.kept.is_none() {
            self.rules.load(m.model.kept(T::NUMBER));
            self.kept = Some(self.rules.bytes());
            self.thing.feed(&mut self.rules, m);
        }
    }
    fn hand(&mut self, m: &Moment, i: &Input, dt: f32) {
        if T::QUICK && self.gone > 0.0 {
            self.pen = Finger::default();
        }
        self.pen.step(i.now, i.touch);
        // the glass makes up a last place when the pen leaves it: it is no push, and no button is missed for it
        let Some(p) = i.touch.map(|_| self.pen.at) else {
            // a pen that bounces is one touch
            self.gone += dt;
            if self.gone < if T::QUICK { BLINK } else { BOUNCE } {
                return;
            }
            match self.grip.take() {
                Some(Grip::Thing | Grip::Fixed) => self.rules.touch(rules::Touch::Up),
                Some(Grip::Loose) => {
                    // a push that stopped on its way is no tap
                    let part = core::mem::take(&mut self.pushing);
                    self.rules.touch(if part { rules::Touch::Cancel } else { rules::Touch::Up });
                    self.turn.up();
                }
                Some(Grip::Turn(under)) if self.turn.up() => match under {
                    Under::Mat => self.turn.go_home(),
                    _ => self.turn.nod((self.from.0 - 160.0) / 100.0, (120.0 - self.from.1) / 100.0),
                },
                _ => {}
            }
            return;
        };
        let far = |a: (f32, f32), b: (f32, f32)| libm::hypotf(b.0 - a.0, b.1 - a.1);
        let away = core::mem::take(&mut self.gone) > 0.0;
        // gone for one picture and back on another key: that is the next press
        let next = T::QUICK && away && far(self.from, self.finger) < KEY && far(self.finger, p) > KEY;
        if next {
            if let Some(Grip::Thing | Grip::Fixed | Grip::Loose) = self.grip.take() {
                self.rules.touch(rules::Touch::Up);
            }
            // a hand that is still said to hold it would keep it from coming home
            self.turn.up();
        }
        self.finger = p;
        // where it would be on the thing as it lies at home
        let turned = self.turned(1.0);
        let (under, q) = match &turned {
            Some(t) => self.turn.under(t, &self.thing.lower(&self.rules), T::FACE, p),
            None => (Under::Face, p),
        };
        match self.grip {
            Some(Grip::Loose) => {
                let [from, to] = [self.from, q].map(|p| self.thing.place(&self.rules, p));
                let pushes = self.thing.pushes(&self.rules, from, to);
                self.pushing = pushes.is_none();
                match pushes {
                    Some(true) => {
                        self.turn.up();
                        self.grip = Some(Grip::Thing);
                        self.rules.touch(rules::Touch::Move(to.0, to.1));
                    }
                    Some(false) if self.turn.to(p) => {
                        self.rules.touch(rules::Touch::Cancel);
                        self.grip = Some(Grip::Turn(under));
                    }
                    _ => {}
                }
            }
            // drawn away from a sign it is the whole thing that the pen means
            Some(Grip::Fixed) if far(self.from, p) >= super::turn::SLIPS => {
                if self.thing.solid(&self.rules).is_some() {
                    self.rules.touch(rules::Touch::Cancel);
                    self.turn.down_on(p, 0.0);
                    self.grip = Some(Grip::Turn(under));
                }
            }
            Some(Grip::Turn(_)) => {
                self.turn.to(p);
            }
            Some(Grip::Thing) => {
                let p = q;
                if self.still.is_none() && far(self.from, p) > T::STILL {
                    // the rules see it set out just now
                    let way = far(self.thing.place(&self.rules, self.from), self.thing.place(&self.rules, p));
                    let k = (1.0 - rules::SLOP / way.max(rules::SLOP)) * (T::STILL > 0.0) as u8 as f32;
                    self.still = Some(((p.0 - self.from.0) * k, (p.1 - self.from.1) * k));
                }
                if let Some(s) = self.still {
                    let at = self.thing.place(&self.rules, (p.0 - s.0, p.1 - s.1));
                    self.rules.touch(rules::Touch::Move(at.0, at.1));
                }
            }
            Some(_) => {}
            None => {
                let fixed = self.thing.fixed(&self.rules, p);
                let at = fixed.unwrap_or_else(|| self.thing.place(&self.rules, q));
                (self.from, self.still) = (if fixed.is_some() { p } else { q }, None);
                let turns = self.thing.solid(&self.rules).is_some();
                self.grip = Some(match Button::at(p, m.model) {
                    Some(b) => Grip::Button(b),
                    None if p.1 > bar::AT.y - 4.0 => Grip::Nothing,
                    None if fixed.is_some() => {
                        self.rules.touch(rules::Touch::Down(at.0, at.1));
                        Grip::Fixed
                    }
                    None if under == Under::Face && self.thing.has(&self.rules, at) => {
                        self.rules.touch(rules::Touch::Down(at.0, at.1));
                        if turns && self.thing.only_tapped(&self.rules, at) {
                            self.turn.down_on(p, super::turn::SLIPS);
                            Grip::Loose
                        } else {
                            self.turn.stop();
                            Grip::Thing
                        }
                    }
                    None => {
                        if turned.is_none() {
                            self.thing.miss(&self.rules, at);
                            self.stir = 1.0;
                        }
                        if turns {
                            self.turn.down(p);
                            Grip::Turn(if turned.is_none() { Under::Mat } else { under })
                        } else {
                            Grip::Nothing
                        }
                    }
                });
            }
        }
    }
    /// The button of the bar that would do something if the finger were lifted now
    fn pressed(&self, m: &dyn Model) -> Option<Button> {
        match self.grip {
            Some(Grip::Button(b)) if Button::at(self.finger, m) == Some(b) => Some(b),
            _ => None,
        }
    }
    fn buttons(&mut self, i: &Input, dt: f32) {
        let pairs = [
            (Keys::A, rules::A),
            (Keys::X, rules::X),
            (Keys::Y, rules::Y),
            (Keys::LEFT, rules::LEFT),
            (Keys::RIGHT, rules::RIGHT),
            (Keys::UP, rules::UP),
            (Keys::DOWN, rules::DOWN),
        ];
        self.old = Keys(self.old.0 & i.keys.0);
        let held = |k: Keys| i.keys.has(k) && !self.old.has(k);
        let mut keys = pairs.iter().filter(|p| held(p.0)).fold(0, |a, p| a | p.1);
        let b = i.keys.has(Keys::B) && !self.old.has(Keys::B);
        self.held_b = if b { self.held_b + dt } else { 0.0 };
        // one press has one meaning, also when the rules have done with it before it is let go
        self.took_b = b && (self.took_b || self.thing.takes_b(&self.rules)) && self.held_b < HOLD;
        if self.took_b {
            keys |= rules::B;
        } else if b {
            self.away = Some(0.0);
        }
        self.rules.keys(keys);
        let turns = T::PAD && !i.keys.has(Keys::Y) && self.thing.solid(&self.rules).is_some();
        let (mine, theirs) = if turns { (i.pad, (0.0, 0.0)) } else { ((0.0, 0.0), i.pad) };
        self.turn.pad(mine.0, mine.1);
        self.rules.pad(theirs.0, theirs.1);
    }
    /// Lets go of everything
    fn let_go(&mut self) {
        if let Some(Grip::Thing | Grip::Loose | Grip::Fixed) = self.grip.take() {
            self.rules.touch(rules::Touch::Cancel);
        }
        self.turn.up();
        self.turn.pad(0.0, 0.0);
        self.turn.go_home();
        self.rules.keys(0);
        self.rules.pad(0.0, 0.0);
        self.thing.put_down(&mut self.rules);
    }
    fn lean(&mut self, i: &Input, dt: f32) -> bool {
        let was = self.tilt;
        self.tilt[0].step(i.tilt.0, dt);
        self.tilt[1].step(i.tilt.1, dt);
        self.rules.tilt(self.tilt[0].at, self.tilt[1].at);
        // what is below that is only a hand that holds it
        let d = (i.tilt.0 - self.last_tilt.0).abs().max((i.tilt.1 - self.last_tilt.1).abs());
        let power = i.shake.max((d - 0.05) * 4.0);
        if power > 0.0 {
            self.rules.shake(power);
        }
        self.last_tilt = i.tilt;
        was != self.tilt
    }
    #[cfg(test)]
    pub fn is_turned(&self) -> bool {
        !self.turn.home()
    }
    /// How it is turned, `there` of it on the way to the drawer
    fn turned(&self, there: f32) -> Option<Turned> {
        if self.turn.home() {
            return None;
        }
        let turned = self.turn.turned(self.solid.as_ref()?, &self.thing.lower(&self.rules), there)?;
        let mut turned = Turned { end: self.thing.end(&self.rules).unwrap_or(turned.end), ..turned };
        self.thing.hanging(&self.rules, there, &mut turned);
        Some(turned)
    }
    /// One step of the hand that turns it. True while it moves
    fn turns(&mut self) -> bool {
        if self.turn.home() && self.turn.rest() {
            return false;
        }
        match self.thing.solid(&self.rules) {
            // it went into something, or stands on something: it comes home
            None => self.turn.go_home(),
            now => self.solid = now,
        }
        let moves = self.turn.step();
        if moves {
            self.thing.swung(&mut self.rules, self.turn.motion());
        }
        if self.turn.from_behind() && self.away.is_none() {
            if let Some(side) = self.thing.turned_over(&mut self.rules) {
                self.turn.turned_over(side);
            }
        }
        moves
    }
    /// One step of the rules, and what comes out of it
    fn tick(&mut self, m: &Moment, now: &Now, i: &Input, out: &mut Vec<Intent>) {
        let bands = m.model.bands();
        // a display of its own puts one letter after the other from left to right, and shows the right end first if told so
        let [title, artist] = [now.title, now.artist].map(|s| match turn::seen(s) {
            Cow::Owned(seen) if turn::from_right(s) => ["\u{200F}", &seen].concat().into(),
            seen => seen,
        });
        self.rules.step(&rules::Tune {
            id: now.id,
            next: 0,
            title: &title,
            artist: &artist,
            playing: now.state == Playing::Yes,
            ms: now.ms,
            length: now.len_ms,
            level: m.model.needle().iter().sum::<f32>() * 0.5,
            beat: bands[..4].iter().sum::<f32>() * 0.25,
            queue: 0,
            index: 0,
        });
        let mut say = |v: Voice, long: u64, part: u8, hard: f32, pan: f32, pitch: f32| {
            let Some(id) = self.voices.pick(v.takes) else { return };
            let speed = pitch * self.voices.rng.range(1.0 - v.vary, 1.0 + v.vary);
            (self.voices.long, self.voices.part) = (long, part);
            self.voices.say(m, i, out, id, v.loud * hard, pan * 0.4, speed);
        };
        if let Some(v) = self.thing.after(&self.rules) {
            say(v, T::LONG, 0, 1.0, 0.0, self.thing.pitch());
        }
        for e in self.rules.events() {
            if let (rules::Action::None, Some(v)) = (&e.action, self.thing.sound(e)) {
                say(v, self.thing.lasts(e), e.part, e.hard, e.pan, self.thing.pitch());
            }
        }
        for e in self.rules.events() {
            match e.action {
                rules::Action::None => {}
                rules::Action::Pause => out.push(Intent::Toggle),
                rules::Action::Next => out.push(Intent::Next),
                rules::Action::Previous => out.push(Intent::Prev),
                rules::Action::Seek(ms) => out.push(Intent::Seek(ms)),
                ref a => self.wants = self.thing.act(a, out).or(self.wants.take()),
            }
        }
    }
    fn draw(&mut self, m: &Moment, l: &mut List, t: &mut Type, lower: bool) {
        self.begin(m);
        l.clear(room::GROUND);
        let hold = self.hold(lower).unwrap_or(Hold::straight(T::CM, T::SPOT, T::FACE));
        let eye = if lower { room::lower(&hold) } else { room::upper(&hold) };
        let stir = self.stirred();
        if let Some(turned) = self.turned(1.0) {
            let eye = turned.framed(eye, lower);
            let (on, eye) = (turned.mat(eye), eye.round(&turned.at));
            l.camera(on.cam);
            room::mat(l, &on, t, T::MAT, 255);
            self.alone.clear(room::GROUND);
            self.alone.camera(eye.cam);
            let ground = Some(Ground { l, eye: on, high: 0.0, there: 1.0, turned: Some(turned) });
            let e = &mut Easel { l: &mut self.alone, t, m, eye, lower, mat: false, ground, stir };
            self.thing.draw(&self.rules, e);
            self.thing.beside(&self.rules, &mut Easel { l, t, m, eye: on, lower, mat: true, ground: None, stir });
            l.lay(&self.alone, 1.0);
            return;
        }
        l.camera(eye.cam);
        room::mat(l, &eye, t, T::MAT, 255);
        self.thing.draw(&self.rules, &mut Easel { l, t, m, eye, lower, mat: true, ground: None, stir });
    }
    fn stirred(&self) -> f32 {
        self.stir * (1.0 - self.stir) * 4.0
    }
}
impl Pass<'_> {
    // The camera path and mat are the same for all thirty toys. Keep one copy of their
    // geometry setup in the executable, outside the generic Stage.
    #[inline(never)]
    fn cameras(&mut self, hold: &Hold, pulled: f32, turned: Option<&Turned>, height: f32, t: &mut Type) -> (Eye, Eye) {
        let lower = self.lower;
        let eye = self.from.to(hold, (self.there / (1.0 - pulled)).min(1.0), lower);
        let on = if lower { room::lower(hold) } else { room::upper(hold) };
        let (eye, on) = turned.map_or((eye, on), |t| (t.framed(eye, lower).round(&t.at), t.mat(t.framed(on, lower))));
        self.mat.camera(on.cam);
        room::mat(self.mat, &on, t, height, 255);
        (eye, on)
    }
}
impl<T: Thing> Toy for Stage<T> {
    fn group(&self) -> u16 {
        T::GROUP
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        self.thing.tips(w)
    }
    fn tips_above(&self) -> bool {
        T::TIPS_ABOVE
    }
    /// Mat, room and bar are kept with the drawer.
    fn also(&self) -> &'static [u16] {
        &[super::drawer::GROUP]
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let now = m.model.now();
        let fresh = self.bar.is_none();
        if fresh {
            self.begin(m);
            (self.old, self.last_tilt) = (i.keys, i.tilt);
            self.grip = i.touch.map(|_| Grip::Nothing);
        }
        let tilt = m.model.setting(Setting::Tilt) != 0;
        if tilt != self.sensors {
            self.sensors = tilt;
            out.push(Intent::Sensors(tilt as u8));
        }
        match &mut self.away {
            Some(t) => *t += m.dt,
            None => {
                let was = self.pressed(m.model);
                self.hand(m, i, m.dt);
                match was.filter(|_| self.grip.is_none()) {
                    Some(Button::Back) => self.away = Some(0.0),
                    Some(Button::Pause) => bar::pause(m.model, out),
                    None => self.buttons(i, m.dt),
                }
            }
        }
        if self.away.is_some() {
            self.let_go();
        }
        self.rules.ground(if tilt { i.ground } else { rules::UPRIGHT });
        let mut moves = self.lean(i, m.dt) || fresh || self.stir > 0.0;
        self.stir = (self.stir - m.dt / STIR).max(0.0);
        self.thing.feed(&mut self.rules, m);
        // whole steps, and none left out because a picture came a little early
        for _ in 0..room::steps(&mut self.owed, m.dt) {
            moves |= self.turns();
            let mut busy = !self.rules.rest();
            // and once more after the last one: what happened in that would be told again and again to a toy that sleeps
            if busy || now.state == Playing::Yes || !self.rules.events().is_empty() {
                self.tick(m, &now, i, out);
                busy |= !self.rules.rest();
            }
            moves |= self.thing.step(&self.rules);
            moves |= busy && !self.thing.unseen();
        }
        // a picture that came a little early had no step in it, and yet the next one is wanted
        moves |= !self.rules.rest() && !self.thing.unseen();
        self.thing.orders(&mut self.rules, false, out);
        if self.title != now.title {
            self.title = now.title.into();
            self.name.begin();
        }
        moves |= self.name.step(m.dt);
        let bar = Some((now.state, now.id, now.ms / 1000, self.pressed(m.model)));
        moves |= bar != self.bar;
        self.bar = bar;
        // a finger that has just gone is looked at once more: until then its button is not pressed
        let looks = i.touch.is_none() && self.grip.is_some();
        moves || self.away.is_some() || looks
    }
    fn rest(&self) -> u32 {
        if self.thing.ticking(&self.rules) {
            self.name.rest().min(16)
        } else {
            self.name.rest()
        }
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.draw(m, l, t, false);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.draw(m, l, t, true);
        self.bar(m, l, t);
    }
    fn bar(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.thing.over(&self.rules, m, l, t);
        let wait = bar::draw(l, t, m.model, self.pressed(m.model), self.name.since, 0.0);
        self.name.drawn(wait);
    }
    fn back(&self) -> bool {
        self.away.is_some_and(|t| {
            t >= LONG
                || t > 0.0 && self.rules.rest() && self.turn.home()
                || t >= SETTLE && self.thing.stands(&self.rules)
        })
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.let_go();
        self.thing.orders(&mut self.rules, true, out);
        self.left = true;
        let now = self.rules.bytes();
        if self.kept.as_ref().is_some_and(|k| *k != now) {
            self.kept = Some(now.clone());
            out.push(Intent::Keep(T::NUMBER, now));
        }
        if core::mem::take(&mut self.sensors) {
            out.push(Intent::Sensors(0));
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.thing.uploads(&self.rules, core::mem::take(&mut self.left), out);
    }
    fn covers(&self, _m: &dyn Model, out: &mut Vec<u32>) {
        self.thing.covers(&self.rules, out);
    }
    fn lid(&mut self) {
        self.thing.lid(&mut self.rules);
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.thing.shut(&mut self.rules);
        // the app may end now: what was made by hand goes to the card
        if self.kept.is_some() && !self.left {
            self.thing.orders(&mut self.rules, false, out);
        }
    }
    fn hold(&self, lower: bool) -> Option<Hold> {
        Some(match lower {
            true => self.thing.lower(&self.rules),
            false => {
                let lean = (self.tilt[0].at, self.tilt[1].at);
                self.thing.upper(&self.rules).around(lean, self.thing.middle(&self.rules))
            }
        })
    }
    fn alone(&mut self, m: &Moment, eye: Eye, lower: bool, l: &mut List, t: &mut Type) {
        self.begin(m);
        l.camera(eye.cam);
        let stir = self.stirred();
        self.thing.draw(&self.rules, &mut Easel { l, t, m, eye, lower, mat: false, ground: None, stir });
    }
    fn passes(&mut self, m: &Moment, mut p: Pass, l: &mut List, t: &mut Type) {
        self.begin(m);
        let (lower, there, stir) = (p.lower, p.there, self.stirred());
        let Some(hold) = self.hold(lower) else { return };
        let turned = self.turned(there);
        let (eye, on) = p.cameras(&hold, self.thing.pulled(&self.rules), turned.as_ref(), T::MAT, t);
        let mat = p.mat;
        l.camera(eye.cam);
        let ground = Some(Ground { l: mat, eye: on, high: (1.0 - there) * LIFTED, there, turned });
        self.thing.draw(&self.rules, &mut Easel { l, t, m, eye, lower, mat: false, ground, stir });
        self.thing.beside(&self.rules, &mut Easel { l: mat, t, m, eye: on, lower, mat: true, ground: None, stir });
    }
    fn may_dim(&self) -> bool {
        self.thing.may_dim()
    }
    fn wants(&mut self) -> Option<Want> {
        self.wants.take()
    }
    fn given(&mut self, g: Given) {
        self.thing.given(g);
    }
}

#[cfg(test)]
mod tests {
    use super::{super::floppy, *};
    use crate::demo::Demo;

    struct Desk(alloc::boxed::Box<dyn Toy>, Demo, u64, Vec<Intent>);
    impl Desk {
        fn new() -> Desk {
            Desk(floppy::make().unwrap(), Demo::new(), 1000, Vec::new())
        }
        /// Whether it still moves after so many pictures with these buttons and this finger
        fn go(&mut self, keys: Keys, touch: Option<(f32, f32)>, frames: u32) -> bool {
            let mut moves = false;
            for _ in 0..frames {
                self.2 += 17;
                let m = Moment { model: &self.1, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                moves = self.0.step(&m, &Input { now: self.2, dt: 17, keys, touch, ..Input::default() }, &mut self.3);
            }
            moves
        }
        fn sounds(&mut self) -> usize {
            self.3.drain(..).filter(|o| matches!(o, Intent::Sound(..))).count()
        }
    }

    #[test]
    fn a_button_and_a_finger_reach_the_rules_and_it_sleeps_again() {
        for (keys, touch) in [(Keys::X, None), (Keys(0), Some((160.0, 150.0)))] {
            let mut d = Desk::new();
            assert!(!d.go(Keys(0), None, 90), "sleeps when nobody touches it");
            d.sounds();
            d.go(keys, touch, 6);
            assert!(d.go(Keys(0), None, 40), "the disk goes in");
            d.go(Keys(0), None, 40);
            assert!(d.sounds() >= 3);
            d.go(Keys::X, None, 3);
            assert!(!d.go(Keys(0), None, 1500), "it lies there again and sleeps");
            assert!(!d.0.back());
        }
    }
    #[test]
    fn b_puts_it_back_from_everywhere_and_keeps_it() {
        for (key, before) in [(Keys::X, 0), (Keys::X, 20), (Keys::X, 45), (Keys::X, 200), (Keys::A, 5)] {
            let mut d = Desk::new();
            d.go(Keys(0), None, 2);
            d.go(key, None, 3);
            d.go(Keys(0), None, before);
            d.go(Keys::B, None, 3);
            let mut frames = 0;
            while !d.0.back() {
                d.go(Keys(0), None, 1);
                frames += 1;
                assert!(frames < 240, "after {before}");
            }
            d.0.leave(&mut d.3);
            // only the side that lies up has changed, and only then something is written
            assert_eq!(d.3.iter().any(|o| matches!(o, Intent::Keep(..))), key == Keys::A);
        }
    }
}
