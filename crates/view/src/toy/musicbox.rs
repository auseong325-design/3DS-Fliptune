// SPDX-License-Identifier: MIT
//! The music box. Rules and movement: `crates/toys/src/musicbox.rs`. Shapes and colours: art/musicbox. The cylinders: musicbox/tunes.txt.
//! Below the works from straight above, for the hand; above the open box with the paper in its lid.
use super::{
    asks::{self, Asked},
    room::{self, smooth, Hold, Ink, Spring, METAL, PAINT, PLASTIC},
    stage::{Easel, Machine, Stage, Thing, Voice},
    turn::{down_in, undone, Solid},
    Toy,
};
use crate::{
    art::{musicbox as art, musicbox_snd as snd},
    build::even,
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::{PI, TAU};
use ft_draw::{mat::sin_cos, Blend, Font, List, Look, Mat, Rect, Rgba, Sprite, Tex, Type};
use ft_drawer::{
    store::{self, Place},
    tunes,
};
use ft_text::{tongue, turn};
use ft_toys::{
    self as rules,
    body::Motion,
    musicbox::{MusicBox, BOARD, COMB, OPEN, POST, ROW, SHOWN, STEP, TOOTH},
    phys::musicbox::{mb_clear, mb_read, mb_word, mb_write, MbTune, MB_LEAST, MB_STEPS},
    Event, Sound,
};

mod panel;
use panel::{Bar, Does, Page, Panel, Tool};

/// Measures in cm, as in art/musicbox/make.py
const HALF: (f32, f32) = (5.45, 3.1);
const FOOT: f32 = -2.99;
const PIVOT: f32 = 2.60;
/// The cylinder: its middle, its radius, the angle where the teeth touch it, and the upper side of the comb
const AXIS: (f32, f32) = (0.85, -1.33);
const ROUND: f32 = 0.85;
const TOUCH: f32 = 2.742;
const TEETH: f32 = -1.0;
/// Where the teeth begin, the lowest and what each one is shorter
const ROOT: (f32, f32) = (-1.436, 0.0278);
const FAN: (f32, f32) = (1.75, 2.16);
/// How crank and key stand when nobody has turned them yet, in radians
const ARM: f32 = -0.9;
const KEY: f32 = 0.45;
const CARD: f32 = -2.70;
/// So far to the right the card is turned over, clear of its frame
const AWAY: f32 = 3.75;
/// The board lies above the key; its middle.
const HIGH: f32 = 1.25;
const SHEET: (f32, f32) = (-1.2, -0.42);
/// The middle of the paper in the lid from the hinge, and its height there
const PAPER: (f32, f32) = (2.435, 0.363);

/// Lacquered wood, and brass and steel with the light of the room from all sides
const WOOD: Look = Look { shine: 0.30, power: 26.0, mirror: 0.32, facing: 0.10, ..PAINT };
const WORKS: Look = Look { around: [0.58, 0.58, 0.56], shine: 0.62, power: 20.0, mirror: 0.42, facing: 0.45, ..METAL };

/// The cylinders of the box, an empty one, and from `OWN` on those that are texts on the card
const TUNES: &str = include_str!("musicbox/tunes.txt");
const EMPTY: u8 = 8;
const OWN: u8 = 9;
/// More pins than that are not kept: a toy has a kilobyte on the card.
const MOST: usize = 300;
/// Steps in which the card goes out, turns over and comes in again, and those of the way
const CHANGE: u8 = 32;
const SLIDES: u8 = 11;

fn cylinder(n: u8) -> MbTune {
    let mut t = MbTune::default();
    let read = TUNES.split("=\n").nth(n as usize).is_some_and(|text| mb_read(&mut t, text.as_bytes()));
    if !read {
        mb_clear(&mut t, 96);
        let title = "title: 내 가락|My Tune".as_bytes();
        t.title[..title.len() - 7].copy_from_slice(&title[7..]);
    }
    t
}

/// A cylinder that is a text on the card
struct Own {
    place: Place,
    file: String,
    tune: MbTune,
    /// Its text has been read, or it was made here.
    there: bool,
}
impl Own {
    fn new(place: Place, file: String, text: Option<&[u8]>) -> Own {
        let mut tune = MbTune::default();
        let there = text.is_some_and(|t| mb_read(&mut tune, t));
        if !there {
            mb_clear(&mut tune, 96);
        }
        if tune.title[0] == 0 {
            name(&mut tune, ft_base::files::stem(&file));
        }
        Own { place, file, tune, there }
    }
    fn is(&self, file: &str) -> bool {
        self.file.eq_ignore_ascii_case(file)
    }
}
/// `title: ` of a tune, as much as there is room for
fn name(t: &mut MbTune, title: &str) {
    let end = (0..t.title.len().min(title.len() + 1)).rev().find(|&i| title.is_char_boundary(i)).unwrap_or(0);
    t.title = [0; 72];
    t.title[..end].copy_from_slice(&title.as_bytes()[..end]);
}
/// What a file shall be from now on. Without pins it stays an empty tune: only a hand throws one away, and then it lies in the tin.
#[derive(Clone)]
enum What {
    Tune(Box<MbTune>),
    Tin(String),
}
impl What {
    fn is_tune(&self) -> bool {
        matches!(self, What::Tune(_))
    }
}
type Written = (String, What);

/// The rules with the cylinders that belong to the box, and what was changed on them
#[derive(Default)]
pub struct Works {
    toy: MusicBox,
    which: u8,
    /// Pins that are not as they were: cylinder, step << 4, tooth << 12
    changed: Vec<u32>,
    /// Steps until the card is in its frame again
    change: u8,
    /// It is being put back into the drawer.
    hurry: bool,
    ready: bool,
    files: Vec<Own>,
    /// All of them are known.
    all: bool,
    /// The cylinder of the card that is in the box was changed.
    fresh: bool,
    /// For the card, the oldest first
    writes: Vec<Written>,
    korean: bool,
    tongue: usize,
    /// The papers over the box
    panel: Panel,
    /// The one that was chosen from the list comes in instead of the next one
    chosen: Option<u8>,
    /// All pins as they were before the rubber
    rubbed: Option<[u32; 144]>,
    /// Counts the names that were given: the cards are written anew.
    named: u32,
    /// So many things have room in the tin, once it was looked into.
    room: Option<usize>,
}
/// From the level of the board to the points of the lower screen, as `Scene::place` the other way
fn on_glass((x, y): (f32, f32)) -> (f32, f32) {
    let cm = on_board();
    (160.0 + x * cm, 120.0 - (y + (120.0 - Scene::SPOT.1) / Scene::CM) * cm)
}
/// Points for a centimetre on the board, which lies higher than the comb
fn on_board() -> f32 {
    room::ZOOM[1] / (room::ZOOM[1] / Scene::CM + Scene::FACE - HIGH)
}
/// Beats in a minute, and how many bars there are
fn beats(t: &MbTune) -> (i32, i32) {
    let (beat, bar) = (t.beat.max(1) as i32, t.bar.max(1) as i32);
    ((t.tempo as i32 + beat / 2) / beat, (t.steps as i32 + beat * bar - 1) / (beat * bar))
}
/// So far out is the board when the strip with its tools comes, and when it hides all of the works
const STRIP: f32 = 0.9;
const HIDES: f32 = STRIP;
/// What is written in the lid has so many points between the lines of the frame; what is wider is squeezed.
const ROOM: i32 = 74;
/// The composer: what is wider is written smaller, or without its year.
fn in_the_lid<'a>(t: &Type, by: &'a str) -> (Font, &'a str) {
    let who = by.rsplit_once(", ").map_or(by, |b| b.0);
    let ways = [(Font::Body, by), (Font::Small, by), (Font::Body, who)];
    ways.into_iter().find(|&(f, s)| t.width(f, s) <= ROOM).unwrap_or((Font::Small, who))
}
/// Beats in a minute: the least, the most, and one touch
const BEATS: (i32, i32, i32) = (40, 240, 4);
impl Works {
    /// The cylinder in a row of the list: those of the box, those of the card, the empty one
    fn row(&self, row: usize) -> u8 {
        match row.checked_sub(EMPTY as usize) {
            None => row as u8,
            Some(i) if i < self.files.len() => OWN + i as u8,
            _ => EMPTY,
        }
    }
    /// The row of the one in the box
    fn now(&self) -> usize {
        (0..self.rows()).find(|&i| self.row(i) == self.which).unwrap_or(0)
    }
    fn rows(&self) -> usize {
        EMPTY as usize + self.files.len() + 1
    }
    /// Title and composer of each row
    fn names(&self) -> Vec<(String, String)> {
        let of = |row| match self.row(row) {
            n if n >= OWN => self.files[(n - OWN) as usize].tune,
            n => cylinder(n),
        };
        (0..self.rows()).map(of).map(|t| (word(&t.title, self.korean), word(&t.by, self.korean))).collect()
    }
    /// A change of this one can be kept.
    fn can(&self) -> bool {
        match self.own() {
            Some(o) => o.there,
            None => self.all && self.files.len() < tunes::MOST,
        }
    }
    /// Another name, tempo, length or other pins. One of the box becomes one of our own with that.
    fn alter(&mut self, f: impl FnOnce(&mut MbTune)) {
        if !self.can() {
            return;
        }
        if self.which < OWN {
            self.adopt();
        }
        let Some(o) = self.which.checked_sub(OWN).and_then(|i| self.files.get_mut(i as usize)) else { return };
        o.tune.pin = self.toy.view().tune.pin;
        f(&mut o.tune);
        self.fresh = true;
        self.named += 1;
        self.toy.alter(&o.tune);
    }
    fn tool(&mut self, tool: Tool) {
        if tool == Tool::Back {
            return self.toy.unroll(false);
        }
        if !self.can() {
            return self.toy.say(Sound::Tap, 0.4);
        }
        self.toy.say(if tool == Tool::Clear { Sound::Flick } else { Sound::Tap }, 0.7);
        let (tempo, bars) = beats(&self.toy.view().tune);
        let by = |plus: bool| if plus { 1 } else { -1 };
        match tool {
            Tool::Name => {
                let title = word(&self.toy.view().tune.title, self.korean);
                self.panel.name(self.tongue, &title);
            }
            Tool::Slower | Tool::Faster => {
                let to = (tempo + by(tool == Tool::Faster) * BEATS.2).clamp(BEATS.0, BEATS.1);
                self.alter(|t| t.tempo = (to * t.beat.max(1) as i32).clamp(30, 900) as i16);
            }
            Tool::Shorter | Tool::Longer => self.alter(|t| {
                let bar = t.beat.max(1) as i32 * t.bar.max(1) as i32;
                let least = (MB_LEAST + bar - 1) / bar;
                t.steps = ((bars + by(tool == Tool::Longer)).clamp(least, (MB_STEPS / bar).max(least)) * bar) as i16;
            }),
            Tool::Clear => match self.rubbed.take() {
                Some(pins) => self.alter(|t| t.pin = pins),
                None if self.toy.view().tune.pin == [0; 144] => {}
                None => {
                    let pins = self.toy.view().tune.pin;
                    self.alter(|t| t.pin = [0; 144]);
                    self.rubbed = Some(pins);
                }
            },
            Tool::Back => {}
        }
    }
    /// What a finger or a button wanted from the paper
    fn does(&mut self, d: Does) {
        match d {
            Does::Tap => self.toy.say(Sound::Tap, 0.5),
            Does::Tool(t) => self.tool(t),
            Does::Look(part) => self.toy.look_at(part * self.toy.view().tune.steps as f32),
            Does::Shut => self.lay(Page::None),
            Does::Take(row) => {
                let to = self.row(row);
                self.lay(Page::None);
                if to != self.which && self.change == 0 {
                    (self.chosen, self.change) = (Some(to), CHANGE);
                }
            }
            Does::Name(s) => {
                self.lay(Page::None);
                if !s.is_empty() && s != word(&self.toy.view().tune.title, self.korean) {
                    self.alter(|t| name(t, &s));
                }
            }
            Does::Throw(yes) => {
                self.lay(Page::None);
                if yes {
                    self.thrown();
                } else {
                    self.put();
                    self.change = SLIDES;
                }
            }
        }
    }
    /// A paper comes, or goes.
    fn lay(&mut self, page: Page) {
        if page == Page::List {
            self.panel.rows = self.names();
            self.panel.at = self.now();
        }
        self.panel.show(page);
        self.toy.say(Sound::Paper, 0.7);
    }
    fn own(&self) -> Option<&Own> {
        self.files.get(self.which.checked_sub(OWN)? as usize)
    }
    /// The cylinder as it was before anything was changed on it
    fn plain(&self) -> MbTune {
        self.own().map_or_else(|| cylinder(self.which), |o| o.tune)
    }
    /// The next one: those of the box, those of the card, the empty one
    fn walk(&self, by: i8) -> u8 {
        let n = EMPTY as i32 + self.files.len() as i32;
        let at = match self.which {
            EMPTY => n,
            w if w >= OWN => w as i32 - 1,
            w => w as i32,
        };
        match (at + by as i32).rem_euclid(n + 1) as u8 {
            at if at as i32 == n => EMPTY,
            at if at >= EMPTY => at + 1,
            at => at,
        }
    }
    /// The file of one that is a text on the card
    fn file(&self, n: u8) -> Option<String> {
        self.files.get(n.checked_sub(OWN)? as usize).map(|o| o.file.clone())
    }
    /// The number of the one with this file
    fn number(&self, file: &str) -> Option<u8> {
        self.files.iter().position(|o| o.is(file)).map(|i| OWN + i as u8)
    }
    /// All that is on the card. The one in the box stays there, unless its file is gone, and so do the one that is on its way into
    /// the box and the row that the buttons are at: with the others that were found they have other numbers.
    fn found(&mut self, (mut all, room): Found) {
        self.room = room;
        let now = self.file(self.which);
        let comes = self.chosen.and_then(|n| self.file(n));
        let row = self.file(self.row(self.panel.at));
        // what was made in the meantime is newer than what was read
        for o in self.files.drain(..) {
            if let Some(same) = all.iter_mut().find(|a| a.is(&o.file)) {
                if o.there {
                    *same = o;
                }
            } else if o.there && o.place == Place::Ctr {
                all.push(o);
            }
        }
        (self.files, self.all) = (all, true);
        if let Some(f) = comes {
            self.chosen = self.number(&f);
        }
        if self.panel.page == Page::List {
            self.panel.rows = self.names();
            let at = row.and_then(|f| self.number(&f));
            self.panel.at = at.map_or(self.panel.at, |n| (n - OWN + EMPTY) as usize).min(self.rows() - 1);
        }
        let Some(now) = now else { return };
        self.which = self.number(&now).unwrap_or(0);
        if self.own().is_none_or(|o| o.tune != self.toy.view().tune) {
            self.put();
        }
    }
    /// Its card was drawn out: the cylinder goes into the tin, and the next one is put in its place.
    fn thrown(&mut self) {
        let Some(i) = self.which.checked_sub(OWN).map(usize::from).filter(|&i| i < self.files.len()) else { return };
        let o = self.files.remove(i);
        self.writes.push((o.file, What::Tin(word(&o.tune.title, self.korean))));
        self.room = self.room.map(|n| n.saturating_sub(1));
        if i >= self.files.len() {
            self.which = EMPTY;
        }
        self.put();
        self.change = SLIDES;
    }
    /// What was done on the board becomes a file: the hand is done with it. A cylinder of the box stays as it was.
    fn finish(&mut self) {
        if self.which >= OWN {
            if !core::mem::take(&mut self.fresh) {
                return;
            }
            let i = (self.which - OWN) as usize;
            let Some(o) = self.files.get_mut(i) else { return };
            // one of the DSi edition stays as it is: ours lies before it
            o.place = Place::Ctr;
            let (file, tune) = (o.file.clone(), o.tune);
            return self.write(file, tune);
        }
        let bare = self.toy.view().tune.pin == [0; 144];
        let changed = self.changed.iter().any(|c| c & 15 == self.which as u32);
        if changed && !bare && self.can() {
            self.adopt();
        }
    }
    /// One of the box becomes a file of its own, as it is now.
    fn adopt(&mut self) {
        let mut tune = self.toy.view().tune;
        let title = word(&tune.title, self.korean);
        let taken = |f: &str| self.files.iter().any(|o| o.is(f));
        // a second one of a name has its number on the card in the box too
        let (file, n) = tunes::name(&title, if self.which == EMPTY { 1 } else { 2 }, &taken);
        if n > 1 {
            let both = [true, false].map(|k| alloc::format!("{} {n}", word(&tune.title, k)));
            name(&mut tune, &both.join("|"));
        }
        self.changed.retain(|c| c & 15 != self.which as u32);
        self.write(file.clone(), tune);
        self.which = OWN + self.files.len() as u8;
        self.files.push(Own { place: Place::Ctr, file, tune, there: true });
        self.toy.alter(&tune);
    }
    fn write(&mut self, file: String, tune: MbTune) {
        // instead of the one before, unless that has yet to go into the tin
        if let Some(i) = self.writes.iter().rposition(|w| w.0 == file).filter(|&i| self.writes[i].1.is_tune()) {
            self.writes.remove(i);
        }
        self.writes.push((file, What::Tune(Box::new(tune))));
    }
    fn view(&self) -> &rules::musicbox::BoxState {
        self.toy.view()
    }
    fn put(&mut self) {
        self.ready = true;
        self.fresh = false;
        self.rubbed = None;
        self.toy.put(self.plain());
        for &c in self.changed.iter().filter(|&c| c & 15 == self.which as u32) {
            self.toy.pin((c >> 4 & 255) as usize, (c >> 12) as usize);
        }
    }
    /// Pins were set or pulled.
    fn note(&mut self) {
        self.rubbed = None;
        if self.which >= OWN {
            let pin = self.toy.view().tune.pin;
            match self.files.get_mut((self.which - OWN) as usize) {
                Some(o) if o.there => (o.tune.pin, self.fresh) = (pin, true),
                // it is still on its way from the card
                _ => self.put(),
            }
            return self.toy.kept();
        }
        let was = cylinder(self.which);
        self.changed.retain(|&c| c & 15 != self.which as u32);
        let now = self.toy.view().tune.pin;
        for (s, (a, b)) in now.iter().zip(&was.pin).enumerate() {
            for t in (0..18).filter(|t| (a ^ b) >> t & 1 != 0) {
                if self.changed.len() < MOST {
                    self.changed.push(self.which as u32 | (s as u32) << 4 | t << 12);
                } else {
                    self.toy.pin(s, t as usize);
                }
            }
        }
        self.toy.kept();
    }
    /// How far the card is out of its frame, 0 to 1, and how far it is turned over, in radians: at a quarter its other side comes up
    fn card(&self) -> (f32, f32) {
        if self.panel.page == Page::Full {
            return (1.0, 0.0);
        }
        let (left, half) = (self.change as f32, (CHANGE / 2) as f32);
        let out = smooth(left.min(CHANGE as f32 - left) / SLIDES as f32) + self.toy.view().pull / AWAY;
        let turn = smooth((half - left) / (2.0 * (half - SLIDES as f32)) + 0.5) * PI;
        (out, if left > half { turn } else { turn - PI })
    }
}
impl Machine for Works {
    fn touch(&mut self, t: rules::Touch) {
        // the strip of tools is flat on the glass, the board under it is not
        let open = self.panel.open();
        let glass = |x: f32, y: f32| if open { (x, y) } else { on_glass((x, y)) };
        let paper = match t {
            rules::Touch::Down(x, y) => {
                let (x, y) = glass(x, y);
                let on = open || self.view().board && self.change == 0 && self.panel.tool((x, y));
                on.then_some(rules::Touch::Down(x, y))
            }
            _ if !self.panel.holds() => None,
            rules::Touch::Move(x, y) => {
                let (x, y) = glass(x, y);
                Some(rules::Touch::Move(x, y))
            }
            t => Some(t),
        };
        match paper {
            Some(t) => self.panel.touch(t).into_iter().for_each(|d| self.does(d)),
            None => self.toy.touch(t),
        }
    }
    fn keys(&mut self, held: u16) {
        let on = self.panel.buttons(held);
        if let Some(d) = on {
            self.does(d);
        }
        self.toy.keys(self.panel.left(held))
    }
    fn pad(&mut self, x: f32, y: f32) {
        let free = !self.panel.open();
        self.toy.pad(if free { x } else { 0.0 }, if free { y } else { 0.0 })
    }
    fn tilt(&mut self, _x: f32, _y: f32) {}
    fn ground(&mut self, down: [f32; 3]) {
        self.toy.ground(down);
    }
    fn shake(&mut self, power: f32) {
        self.toy.shake(power);
    }
    fn step(&mut self, t: &rules::Tune) {
        if !self.ready {
            self.put();
        }
        self.toy.step(t);
        if self.toy.view().dirty {
            self.note();
        }
        if !self.toy.view().board {
            self.finish();
        }
        if self.toy.gone() {
            // a full tin loses its oldest thing for this one: that is asked first
            if self.room == Some(0) {
                self.lay(Page::Full);
            } else {
                self.thrown();
            }
        }
        if self.toy.names() && self.change == 0 {
            self.lay(Page::List);
        }
        if let Some(d) = self.panel.step() {
            self.does(d);
        }
        self.toy.loose(self.own().is_some_and(|o| o.there && o.place == Place::Ctr));
        let (ask, hurry) = (self.toy.view().ask, core::mem::take(&mut self.hurry));
        if self.change == 0 && ask != 0 {
            self.change = if hurry { CHANGE / 2 + 1 } else { CHANGE };
        }
        let was = self.change;
        self.change = was.saturating_sub(1 + hurry as u8);
        // all that was asked for until the card turns over
        if was > CHANGE / 2 && self.change <= CHANGE / 2 {
            let new = self.chosen == Some(EMPTY);
            self.which = self.chosen.take().unwrap_or_else(|| self.walk(ask));
            self.put();
            if new {
                // there is nothing on it to hear: it was taken to make one
                self.toy.unroll(true);
            }
        }
    }
    fn events(&self) -> &[Event] {
        self.toy.events()
    }
    fn rest(&self) -> bool {
        self.toy.rest() && self.change == 0 && self.panel.rest()
    }
    fn bytes(&self) -> Vec<u8> {
        let mut b = self.toy.save().to_vec();
        b.push(self.which.min(OWN));
        if let Some(o) = self.own() {
            b.extend([(o.place == Place::Dsi) as u8, o.file.len() as u8]);
            b.extend(o.file.as_bytes());
        }
        b.extend(self.changed.iter().flat_map(|c| [*c as u8, (c >> 8) as u8, (c >> 16) as u8]));
        b
    }
    fn load(&mut self, b: &[u8]) -> bool {
        let Some((head, [which, pins @ ..])) = b.split_at_checked(10) else {
            self.put();
            return false;
        };
        let good = self.toy.load(head);
        self.which = if good { (*which).min(OWN) } else { 0 };
        let mut pins = pins;
        if self.which == OWN {
            // its name, and its tune as soon as it is read
            let own = pins.split_first_chunk::<2>().and_then(|([place, n], rest)| {
                let (file, rest) = rest.split_at_checked(*n as usize)?;
                pins = rest;
                let place = if *place == 0 { Place::Ctr } else { Place::Dsi };
                Some(Own::new(place, core::str::from_utf8(file).ok()?.into(), None))
            });
            match own {
                Some(o) => self.files = alloc::vec![o],
                None => (self.which, pins) = (0, &[]),
            }
        }
        let pin = |c: &[u8; 3]| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
        self.changed = pins.as_chunks().0.iter().take(MOST).map(pin).filter(|c| c & 15 <= EMPTY as u32).collect();
        self.put();
        good
    }
}

/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    /// The board on its way out of the cylinder
    sheet: Spring,
    /// The cylinder is turned to the step that the hand is at on the board, in steps
    ahead: f32,
    /// The cylinder that is in the box, how far it is turned, and how far its pins are drawn in, 0 to 1
    which: Option<u8>,
    way: f32,
    sunk: f32,
    /// The whole box gives way to a knock.
    down: Spring,
    /// Steps since each tooth was plucked
    since: [u8; 18],
    high: f32,
    /// Teeth that are plucked in this very step
    chord: usize,
    /// How much of a tone the lid lets out
    out: f32,
    names: Option<Names>,
    /// The cylinder in the box, all of them, and what is being written
    one: Option<Asked<Option<Vec<u8>>>>,
    all: Option<Asked<Option<Found>>>,
    writes: Option<(Asked<bool>, Vec<Written>)>,
    /// The card refused: it is asked once more when the box goes back.
    refused: bool,
    hint_key: bool,
}
/// All tunes, and how many things have room in the tin
type Found = (Vec<Own>, Option<usize>);
/// Every tune of both editions, one more with each look at the card. Without a card there is no answer.
fn all() -> impl FnMut(&dyn ft_base::Files, &crate::work::Bench) -> Option<Option<Found>> + Send + 'static {
    let (mut names, mut out) = (None, Vec::new());
    move |card, _| {
        let Some(names) = &mut names else {
            let mut all: Vec<(Place, String)> = Vec::new();
            for place in [Place::Ctr, Place::Dsi] {
                let Ok(some) = tunes::list(card, place) else { return Some(None) };
                for f in some {
                    if !all.iter().any(|(_, a)| a.eq_ignore_ascii_case(&f)) {
                        all.push((place, f));
                    }
                }
            }
            all.sort_unstable_by_key(|(_, f)| f.to_lowercase());
            all.truncate(tunes::MOST);
            names = Some(all.into_iter());
            return None;
        };
        let Some((place, file)) = names.next() else {
            return Some(Some((core::mem::take(&mut out), store::room(card).ok())));
        };
        if let Ok(text) = tunes::read(card, place, &file) {
            let o = Own::new(place, file, Some(&text));
            if o.there {
                out.push(o);
            }
        }
        None
    }
}
/// What is written on the cards, in one of the two languages
struct Names {
    key: (u8, bool, u32),
    title: String,
    by: String,
    /// The title for the paper in the lid
    lines: Vec<String>,
}
impl Names {
    fn new(key: (u8, bool, u32), tune: &MbTune, t: &Type) -> Names {
        let title = word(&tune.title, key.1);
        let lines =
            even(t, Font::Bold, &title, 82.0, 2).into_iter().map(|r| turn::line(&title, r).into_owned()).collect();
        Names { key, title, by: word(&tune.by, key.1), lines }
    }
}
fn word(both: &[u8], korean: bool) -> String {
    let mut out = [0; 72];
    let n = mb_word(&mut out, both, !korean);
    String::from_utf8_lossy(&out[..n.min(72)]).into_owned()
}
/// A line across the board
fn stroke(e: &mut Easel, on: &Mat, (x, w): (f32, f32), (y0, y1): (f32, f32), c: Rgba) {
    let p = [(x - w, y1), (x + w, y1), (x - w, y0), (x + w, y0)].map(|(x, y)| e.eye.spot(on, [x, y, 0.004]));
    e.l.quad(Tex::NONE, Blend::Alpha, p.map(|p| (p.0, p.1)), [(0.0, 0.0); 4], [c; 4], p.map(|p| p.2));
}
fn dot(e: &mut Easel, s: Sprite, (x, y, deep): (f32, f32, f32), half: f32, c: Rgba) {
    let (u, v, w, h) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
    let at = [(x - half, y - half), (x + half, y - half), (x - half, y + half), (x + half, y + half)];
    e.l.quad(s.tex, Blend::Alpha, at, [(u, v), (u + w, v), (u, v + h), (u + w, v + h)], [c; 4], [deep; 4]);
}
/// What a pen paints knows no depth: whether the wood or the lid stands between the eye and a place, both seen from the box
struct Sight {
    eye: [f32; 3],
    /// Sine and cosine of how far the lid is open
    lid: (f32, f32),
}
impl Sight {
    fn new(e: &Easel, at: &Mat, lid: f32) -> Sight {
        Sight { eye: undone(&e.eye.before(at)).point([0.0; 3]), lid: sin_cos(lid.to_radians()) }
    }
    fn free(&self, p: [f32; 3]) -> bool {
        let (e, (s, c)) = (self.eye, self.lid);
        // so far on the way to the eye the line goes through a level: the values there of what is 0 on it
        let through = |a: f32, b: f32| (a * b < 0.0).then_some(a / (a - b));
        let there = |k: f32| [0, 1, 2].map(|i| p[i] + (e[i] - p[i]) * k);
        if let Some(k) = through(p[2] - 0.02, e[2]) {
            let [x, y, _] = there(k);
            // out of the works only through the opening; what stands on the wood is hidden by all of the box
            let hole = x.abs() < 3.08 && (-2.33..2.65).contains(&y);
            let wood = x.abs() < HALF.0 && y.abs() < HALF.1;
            if if e[2] > 0.0 { !hole } else { wood } {
                return false;
            }
        } else if p[2] < 0.0 {
            return false;
        }
        let of = |[_, y, z]: [f32; 3]| (y - PIVOT) * s + z * c;
        through(of(p), of(e)).is_none_or(|k| {
            let [x, y, z] = there(k);
            !(x.abs() < 2.97 && (0.0..4.9).contains(&(z * s - (y - PIVOT) * c)))
        })
    }
}
impl Scene {
    /// A tune is on its way into the tin.
    fn throws(&self, r: &Works) -> bool {
        let sent = self.writes.iter().flat_map(|w| &w.1);
        sent.chain(&r.writes).any(|w| !w.1.is_tune())
    }
    /// The pins on the side of the cylinder that the eye sees
    fn pins(&self, t: &MbTune, e: &mut Easel, at: &Mat, turned: f32, sight: &Sight) {
        let roll = &(*at * Mat::moved(0.0, AXIS.0, AXIS.1) * Mat::turn_x(-turned));
        let on = e.eye.before(roll);
        let (turn, lamp) = (TAU / t.steps as f32, e.eye.room(room::LIGHT));
        let out = 1.0 - self.sunk;
        if out <= 0.0 {
            return;
        }
        for (i, &pins) in t.pin.iter().take(t.steps as usize).enumerate().filter(|(_, p)| **p != 0) {
            let (s, c) = sin_cos(TOUCH + i as f32 * turn);
            let (n, foot) = (on.direction([0.0, c, s]), on.point([0.0, ROUND * c, ROUND * s]));
            let far = -foot[2];
            if (0..3).map(|k| n[k] * foot[k]).sum::<f32>() > -0.06 * far {
                continue;
            }
            // steel in the light, dark where the cylinder turns away
            let lit = (0..3).map(|k| n[k] * lamp[k]).sum::<f32>().max(0.0);
            let light = Rgba([96, 84, 70, 255]).mix(Rgba([246, 246, 242, 255]), lit);
            let r = ROUND + 0.07 * out;
            let (b, a) = sin_cos(TOUCH + i as f32 * turn - turned);
            let (y, z) = (AXIS.0 + r * a, AXIS.1 + r * b);
            for k in (0..18).filter(|k| pins >> k & 1 != 0) {
                let x = COMB + TOOTH * (k as f32 + 0.5);
                if !sight.free([x, y, z]) {
                    continue;
                }
                let (foot, head) = (e.eye.spot(&on, [x, ROUND * c, ROUND * s]), e.eye.spot(&on, [x, r * c, r * s]));
                let zoom = e.eye.zoom() / far;
                dot(
                    e,
                    art::DOT,
                    (foot.0 + 0.03 * zoom, foot.1 + 0.03 * zoom, foot.2),
                    zoom * 0.095,
                    Rgba([74, 44, 16, 190]).fade(out),
                );
                dot(e, art::DOT, head, zoom * 0.075, light.fade(out));
            }
        }
    }
    /// The shadow of the box. Where it stands nobody sees the mat: there nothing is painted.
    fn under(&self, e: &mut Easel, at: &Mat) {
        let hides = (HALF.0 - 0.25, HALF.1 - 0.3);
        e.shadow_beside(&art::SHADE, (HALF.0 + 1.0, HALF.1 + 1.0), hides, at, Self::MAT + 0.002, 0.62);
    }
    /// The shadow of the board on the box: only what is not below it, on the sides that are away from the light
    fn shade(&self, e: &mut Easel, at: &Mat, much: f32) {
        let on = e.eye.before(at);
        let (x0, x1, y0, y1) = (SHEET.0 - 4.1, SHEET.0 + 4.1, SHEET.1 - 2.63, SHEET.1 + 2.63);
        let (dark, none) = (Rgba([20, 10, 8, (130.0 * much) as u8]), Rgba([20, 10, 8, 0]));
        let mut quad = |p: [(f32, f32); 4], c: [Rgba; 4]| {
            let p = p.map(|(x, y)| e.eye.spot(&on, [x, y, 0.1]));
            e.l.quad(Tex::NONE, Blend::Alpha, p.map(|p| (p.0, p.1)), [(0.0, 0.0); 4], c, p.map(|p| p.2));
        };
        quad([(x1, y1 - 0.4), (x1 + 0.9, y1 - 0.8), (x1, y0), (x1 + 0.9, y0)], [dark, none, dark, none]);
        quad([(x0, y0), (x0 + 0.9, y0), (x0 + 0.3, y0 - 0.5), (x0 + 0.9, y0 - 0.6)], [none, dark, none, none]);
        quad([(x0 + 0.9, y0), (x1, y0), (x0 + 0.9, y0 - 0.6), (x1, y0 - 0.6)], [dark, dark, none, none]);
        quad([(x1, y0), (x1 + 0.9, y0), (x1, y0 - 0.6), (x1 + 0.7, y0 - 0.5)], [dark, none, none, none]);
    }
    /// The shadows of lid, key and crank on the box
    fn shades(&self, (arm, key): (f32, f32), e: &mut Easel, at: &Mat, lid: f32, hidden: bool) {
        let to = |h: f32| (-room::LIGHT[0] / room::LIGHT[2] * h, -room::LIGHT[1] / room::LIGHT[2] * h);
        let mut lay = |s: &Sprite, on: &Mat, p: [(f32, f32); 4], dark: u8| {
            let on = e.eye.before(on);
            let p = p.map(|(x, y)| e.eye.spot(&on, [x, y, 0.012]));
            let (u, v, w, h) = (s.x as f32, s.y as f32, s.w as f32, s.h as f32);
            let uv = [(u, v), (u + w, v), (u, v + h), (u + w, v + h)];
            e.l.quad(s.tex, Blend::Alpha, p.map(|p| (p.0, p.1)), uv, [Rgba([24, 10, 8, dark]); 4], p.map(|p| p.2));
        };
        let (up, _) = sin_cos(lid.to_radians());
        if up > 0.05 {
            let (x, y) = to(4.9 * up);
            // the picture of the shadow has room around it
            let p =
                [(-3.55, PIVOT + 0.15), (3.55, PIVOT + 0.15), (x - 3.55, PIVOT + y - 0.5), (x + 3.55, PIVOT + y - 0.5)];
            lay(&art::SHADE, at, p, 90);
        }
        let turned = |x: f32, a: f32, h: f32| {
            let (dx, dy) = to(h);
            *at * Mat::moved(x + dx, dy, 0.0) * Mat::turn_z(a)
        };
        let flat = |(x, y): (f32, f32)| [(-x, y), (x, y), (-x, -y), (x, -y)];
        lay(&art::ARM_SHADE, &turned(POST, arm, 0.4), flat((1.56, 0.65)), 120);
        if !hidden {
            lay(&art::KEY_SHADE, &turned(-POST, key, 0.45), flat((1.27, 0.56)), 120);
        }
    }
    /// The cylinder rolled out flat
    fn board(&self, r: &Works, e: &mut Easel, at: &Mat) {
        // the end of the way is slow: it is back a little before
        let (s, out) = (r.view(), (self.sheet.at - 0.06) / 0.94);
        // first up from the cylinder, where it is a line, over the key, then out to all sides
        let (up, wide) = (smooth(out * 2.5), smooth(out * 1.6 - 0.6));
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let lies = *at
            * Mat::moved(SHEET.0 * wide, mix(AXIS.0, SHEET.1, wide), mix(AXIS.1 + ROUND, HIGH, up))
            * Mat::scale(mix(0.67, 1.0, wide), mix(0.12 * up, 1.0, wide), 1.0)
            * Mat::moved(-SHEET.0, -SHEET.1, 0.0);
        self.shade(e, at, wide);
        e.look(Look { mirror: 0.12, shine: 0.25, ..WORKS });
        e.mesh(art::BOARD, art::ATLAS, &lies);
        let on = e.eye.before(&lies);
        let end = BOARD.0 + SHOWN as f32 * STEP;
        let x = |step: f32| BOARD.0 + (step - s.start) * STEP;
        let (low, high) = (BOARD.1, BOARD.1 + 18.0 * ROW);
        let first = s.start as usize;
        let bar = (s.tune.beat as usize * s.tune.bar as usize).max(1);
        for i in first..(first + SHOWN + 1).min(s.tune.steps as usize + 1) {
            let at = x(i as f32);
            if at < BOARD.0 - 0.001 || at > end + 0.001 {
                continue;
            }
            let (w, dark) = match i {
                i if i % bar == 0 => (0.026, 200),
                i if i % s.tune.beat.max(1) as usize == 0 => (0.018, 105),
                _ => (0.018, 40),
            };
            stroke(e, &on, (at, w), (low, high), Rgba([104, 70, 30, dark]).fade(up));
        }
        // where the comb is now
        let now = x(s.motion.at + 0.5);
        if (BOARD.0..end).contains(&now) {
            stroke(e, &on, (now, 0.13), (low, high), Rgba([255, 244, 214, 90]).fade(wide));
            stroke(e, &on, (now, 0.022), (low - 0.05, high + 0.05), Rgba([86, 92, 104, 255]).fade(wide));
        }
        let half = e.eye.zoom() * 0.155 / -on.point([SHEET.0, SHEET.1, 0.0])[2];
        let col = x(s.col as f32 + 0.5);
        if (BOARD.0..end).contains(&col) {
            let at = e.eye.spot(&on, [col, BOARD.1 + (s.row as f32 + 0.5) * ROW, 0.01]);
            dot(e, art::DOT, at, half * 1.9, Rgba([255, 250, 232, 170]).fade(wide));
        }
        for (i, &pins) in s.tune.pin.iter().enumerate().take(s.tune.steps as usize).skip(first).take(SHOWN + 1) {
            let at = x(i as f32 + 0.5);
            if !(BOARD.0..end).contains(&at) {
                continue;
            }
            // what goes over the edge of the board fades
            let near = ((at - BOARD.0).min(end - at) / 0.22).min(1.0);
            for k in (0..18).filter(|k| pins >> k & 1 != 0) {
                let at = e.eye.spot(&on, [at, BOARD.1 + (k as f32 + 0.5) * ROW, 0.02]);
                dot(e, art::PIN, at, half, Rgba::WHITE.fade(near * wide));
            }
        }
    }
}

impl Thing for Scene {
    type Rules = Works;
    const NUMBER: u8 = super::MUSICBOX;
    const GROUP: u16 = crate::art::MUSICBOX;
    const CM: f32 = 26.5;
    const SPOT: (f32, f32) = (160.0, 111.0);
    const FACE: f32 = TEETH;
    const MAT: f32 = FOOT - 0.02;

    fn upper(&self, r: &Works) -> Hold {
        let far = Hold { at: [-0.3, -1.05, -36.5], turn: 0.30, tip: -0.86, side: 0.0, glass: 35.0, eyes: 2.0 };
        let near = Hold { at: [0.1, -1.12, -22.0], turn: 0.16, tip: -0.74, side: 0.0, glass: 21.4, eyes: 1.2 };
        far.to(&near, smooth(r.view().close.max(self.sheet.at)))
    }
    fn middle(&self, _r: &Works) -> [f32; 3] {
        [0.0, 0.4, -1.0]
    }
    fn place(&self, r: &Works, (x, y): (f32, f32)) -> (f32, f32) {
        if r.panel.open() {
            return (x, y);
        }
        let cm = if r.view().board { on_board() } else { Self::CM };
        ((x - 160.0) / cm - (Self::SPOT.0 - 160.0) / Self::CM, (120.0 - y) / cm - (120.0 - Self::SPOT.1) / Self::CM)
    }
    fn miss(&mut self, _: &Works, (x, _): (f32, f32)) {
        self.hint_key = x < 0.0;
    }
    fn has(&self, r: &Works, (x, y): (f32, f32)) -> bool {
        let s = r.view();
        r.panel.open() || s.board || x.abs() < HALF.0 + 0.3 && y > -HALF.1 && y < HALF.1 + 0.9 && !s.wood([x, y])
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr(
                "손잡이는 돌리고, 왼쪽 열쇠는 태엽을 감는다",
                "Turn the crank, or wind the key on the left and let go",
            ),
            w.tr("이름표를 톡 하면 곡 목록이 나온다", "Tap the name to choose from all the tunes"),
            w.tr("원통을 톡 하면 펼쳐져서 직접 곡을 만든다", "Tap the cylinder: it unrolls, and you make a tune"),
        ]
        .into()
    }
    fn solid(&self, r: &Works) -> Option<Solid> {
        let s = r.view();
        let whole = !r.panel.open() && !s.board && self.sheet.at < 0.02 && r.change == 0 && s.pull == 0.0;
        // as high as the lid stands, or the grip of the crank
        let top = (4.9 * sin_cos(s.lid.to_radians()).0).max(1.33);
        whole.then_some(Solid { middle: [0.0, 0.0, (top + FOOT) / 2.0], half: [HALF.0, HALF.1, (top - FOOT) / 2.0] })
    }
    fn only_tapped(&self, r: &Works, (x, y): (f32, f32)) -> bool {
        !r.panel.open() && r.view().taps([x, y])
    }
    fn swung(&mut self, r: &mut Works, by: &Motion) {
        let tip = self.lower(r).tip;
        r.toy.turned(down_in(by, tip), super::turn::back_in(by, tip));
        r.toy.shake((by.jolt - 3.0) * 0.06);
    }
    fn takes_b(&self, r: &Works) -> bool {
        r.view().board || r.panel.open()
    }
    fn put_down(&mut self, r: &mut Works) {
        if r.panel.page == Page::Full {
            r.does(Does::Throw(false));
        }
        if r.panel.open() {
            r.panel.away();
        }
        r.hurry = true;
        r.toy.still();
    }
    fn stands(&self, r: &Works) -> bool {
        self.sheet.at < 0.02 && r.change == 0 && r.view().ask == 0
    }
    fn feed(&mut self, r: &mut Works, m: &Moment) {
        let w = m.model.words();
        (r.korean, r.tongue) = (w.korean, tongue::by_code(w.tongue.code).unwrap_or(tongue::ENGLISH));
        if let Some(text) = self.one.as_ref().and_then(Asked::take).flatten() {
            if let (Some(o), false) = (r.files.first_mut(), r.all) {
                *o = Own::new(o.place, o.file.clone(), Some(&text));
                if r.which == OWN {
                    r.put();
                }
            }
        }
        if let Some(all) = self.all.as_ref().and_then(Asked::take).flatten() {
            if self.throws(r) {
                // it was read before that one had gone
                self.all = None;
            } else {
                r.found(all);
            }
        }
    }
    fn shut(&mut self, r: &mut Works) {
        r.finish();
    }
    fn orders(&mut self, r: &mut Works, gone: bool, out: &mut Vec<Intent>) {
        if self.all.is_none() && !gone && !self.throws(r) {
            if let Some((place, file)) = r.own().filter(|_| !r.all).map(|o| (o.place, o.file.clone())) {
                self.one = Some(asks::read(out, move |card, _| Some(tunes::read(card, place, &file).ok())));
            }
            self.all = Some(asks::read(out, all()));
        }
        let good = self.writes.as_ref().and_then(|w| w.0.take());
        if good.is_some() || gone {
            // what was not written is asked for once more, unless there is something newer
            if good == Some(true) && self.throws(r) {
                // one of the DSi edition may lie below the one that has gone
                self.all = None;
            }
            for w in self.writes.take().into_iter().flat_map(|(w, sent)| {
                w.stop();
                sent.into_iter().rev().filter(|_| good != Some(true))
            }) {
                let newer = r.writes.iter().find(|n| n.0 == w.0).is_some_and(|n| n.1.is_tune());
                if !newer || !w.1.is_tune() {
                    r.writes.insert(0, w);
                }
            }
            self.refused = good == Some(false);
        }
        if gone {
            r.finish();
        }
        if r.writes.is_empty() || !gone && (self.writes.is_some() || self.refused) {
            return;
        }
        let todo = core::mem::take(&mut r.writes);
        let sent = todo.clone();
        let mut todo = todo.into_iter().peekable();
        let mut good = true;
        let work = asks::write(out, move |_, b| {
            let Some((file, tune)) = todo.peek() else { return Some(good) };
            let saved = b.guarded(|card| match tune {
                What::Tin(title) => match store::trash_tune(card, file, title, b.date) {
                    Ok(_) | Err(ft_base::Error::Missing) => Ok(()),
                    Err(e) => Err(e),
                },
                What::Tune(t) => {
                    let mut text = alloc::vec![0; tunes::TEXT];
                    let n = mb_write(t, &mut text);
                    if n == 0 {
                        return Err(ft_base::Error::Short);
                    }
                    tunes::save(card, file, &text[..n])
                }
            })?;
            good &= saved.is_ok();
            todo.next();
            None
        });
        self.writes = Some((work, sent));
    }
    fn step(&mut self, r: &Works) -> bool {
        let s = r.view();
        let was = (self.sheet, self.ahead, self.down, self.sunk);
        // not through the lid
        self.sheet.step((s.board && s.lid > 70.0) as u8 as f32, 220.0, 27.0);
        self.down.step(0.0, 900.0, 26.0);
        for t in &mut self.since {
            *t = t.saturating_add(1);
        }
        for e in r.events() {
            match e.sound {
                Sound::Shut => self.down.v = 0.8,
                Sound::Open | Sound::Stop => self.down.v = 0.35,
                Sound::Pluck => self.since[e.part.min(17) as usize] = 0,
                _ => {}
            }
        }
        let long = s.tune.steps as f32;
        self.sunk = r.card().0.abs().min(1.0);
        if self.which.replace(r.which).is_some_and(|w| w != r.which) {
            // another one in its place turns back to its beginning
            self.ahead = room::wrapped((self.way - s.motion.at / long) * TAU) / TAU * long;
        }
        let still = s.board && s.motion.speed.abs() < 0.2;
        let to = if still { room::wrapped((s.col as f32 - s.motion.at) / long * TAU) / TAU * long } else { 0.0 };
        self.ahead += (to - self.ahead) * 0.16;
        if (to - self.ahead).abs() < 0.01 {
            self.ahead = to;
        }
        self.way = (s.motion.at + self.ahead) / long;
        was != (self.sheet, self.ahead, self.down, self.sunk)
    }
    fn after(&mut self, r: &Works) -> Option<Voice> {
        self.chord = r.events().iter().filter(|e| e.sound == Sound::Pluck).count();
        self.out = 0.35 + 0.65 * (r.view().lid / 45.0).min(1.0);
        None
    }
    fn lasts(&self, e: &Event) -> u64 {
        // each tone of a chord is heard, and none keeps a click waiting while it rings out
        match e.sound {
            Sound::Pluck => 0,
            _ => 30,
        }
    }
    fn pitch(&self) -> f32 {
        self.high
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        self.high = 1.0;
        let k = e.part.min(17) as usize;
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Pluck => {
                self.high = snd::TUNED[k];
                // also a slow hand plucks: the pin always lets go at the same height. More than three share what the speakers bear
                let share = libm::sqrtf(3.0 / self.chord.max(3) as f32);
                (&snd::TEETH[k / 2..k / 2 + 1], 0.60 * share * (0.45 + 0.55 * e.hard) / e.hard.max(0.05), 0.0)
            }
            // a tooth that is still makes no sound when the pin comes
            Sound::Tooth if self.since[k] < 40 => (&snd::DAMP, 0.30, 0.05),
            Sound::Clack | Sound::Peg => (&snd::CLACK, 0.45, 0.05),
            Sound::Tap => (&snd::PENCIL, 0.5, 0.05),
            Sound::Flick => (&snd::RUB, 0.6, 0.04),
            Sound::Wind => (&snd::WIND, 0.42, 0.03),
            Sound::Stop => (&snd::OPEN, 0.6, 0.03),
            Sound::Open => (&snd::OPEN, 0.7, 0.04),
            Sound::Shut => (&snd::SHUT, 0.8, 0.04),
            Sound::Paper => (&snd::SLIP, 0.7, 0.05),
            Sound::Release => (&snd::SHEET, 0.4, 0.04),
            _ => return None,
        };
        let within = matches!(e.sound, Sound::Pluck | Sound::Tooth | Sound::Clack);
        Some(Voice { takes, loud: if within { loud * self.out } else { loud }, vary })
    }
    fn draw(&mut self, r: &Works, e: &mut Easel) {
        let s = r.view();
        // the hand shuts it before it is laid into the drawer, and turns crank and key as they are in its picture there
        let there = e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there);
        let lid = s.lid * there;
        let turned = |a: f32| room::wrapped(a) * there;
        let (mut arm, mut key) = (ARM - turned(s.motion.crank), KEY - turned(s.key));
        let hint = 0.14 * e.stir * there;
        if self.hint_key {
            key -= hint;
        } else {
            arm -= hint;
        }
        let at = Mat::moved(0.0, 0.0, -self.down.at.max(0.0) * 0.4);
        let sight = Sight::new(e, &at, lid);
        if e.lower && r.panel.covers() {
            return;
        }
        if let (true, Some(y)) = (e.lower, r.panel.edge_above()) {
            e.l.clip(Some(Rect::new(0.0, 0.0, 320.0, y)));
        }
        self.under(e, &at);
        e.look(WOOD);
        e.mesh(art::CASE, art::ATLAS, &at);
        e.look(WORKS);
        // the board hides what is below it, as the lid does
        let hidden = e.lower && (self.sheet.at > HIDES || r.panel.hides());
        if lid > 2.0 && !hidden {
            let way = TAU * (s.motion.at + self.ahead) / s.tune.steps as f32;
            e.mesh(art::ROLL, art::ATLAS, &(at * Mat::moved(0.0, AXIS.0, AXIS.1) * Mat::turn_x(-way)));
            self.pins(&s.tune, e, &at, way, &sight);
            e.mesh(art::WORKS, art::ATLAS, &at);
            // a tooth that swings is seen twice, and it catches the light
            let swung = s.teeth.iter().enumerate().filter(|(_, v)| **v > 0.03).map(|(k, &v)| {
                let root = ROOT.0 + ROOT.1 * k as f32;
                let long = -0.02 - root;
                let tooth = Mat::moved(COMB + TOOTH * (k as f32 + 0.5), root, TEETH + 0.002)
                    * Mat::turn_x(0.22 * v)
                    * Mat::scale(1.0, long, 1.0)
                    * Mat::moved(0.0, 1.0, 0.0);
                (at * tooth, v)
            });
            swung.clone().take(6).for_each(|(tooth, _)| e.mesh(art::TOOTH, art::ATLAS, &tooth));
            for (tooth, v) in swung.filter(|_| sight.free([0.0, -0.5, TEETH])) {
                let on = e.eye.before(&tooth);
                let p = [(-0.118, 0.0), (0.118, 0.0), (-0.118, -1.0), (0.118, -1.0)];
                let p = p.map(|(x, y)| e.eye.spot(&on, [x, y, 0.004]));
                let (tip, root) = (Rgba([255, 253, 240, 255]).fade((1.6 * v).min(0.85)), Rgba([255, 253, 240, 0]));
                let uv = [(0.0, 0.0); 4];
                e.l.quad(Tex::NONE, Blend::Alpha, p.map(|p| (p.0, p.1)), uv, [tip, tip, root, root], p.map(|p| p.2));
            }
            e.mesh(art::FAN, art::ATLAS, &(at * Mat::moved(FAN.0, FAN.1, 0.0) * Mat::turn_z(s.motion.fan)));
        }
        e.mesh(art::TRIM, art::ATLAS, &at);
        // the wood that they fall on looks to the eye
        if sight.eye[2] > 0.0 {
            self.shades((arm, key), e, &at, lid, hidden);
        }
        let post = |x: f32, a: f32| at * Mat::moved(x, 0.0, 0.0) * Mat::turn_z(a);
        if !hidden {
            e.mesh(art::KEY, art::ATLAS, &post(-POST, key));
        }
        let crank = post(POST, arm);
        e.mesh(art::CRANK, art::ATLAS, &crank);
        e.look(PLASTIC);
        e.mesh(art::GRIP, art::ATLAS, &crank);
        let korean = e.m.model.words().korean;
        let (out, over) = r.card();
        let card = at * Mat::moved(AWAY * out, CARD, 0.24 * sin_cos(over).0.abs()) * Mat::turn_x(over);
        e.mesh(art::CARD, art::ATLAS, &card);
        let of = (r.which, korean, r.named);
        let names = match self.names.take().filter(|n| n.key == of) {
            Some(n) => n,
            None => Names::new(of, &s.tune, e.t),
        };
        let title = &names.title;
        let ink =
            Ink { font: Font::Small, color: Rgba([52, 44, 58, 255]), size: 1.0, cm: 27.4, face: 0.034, seed: 0.0 };
        let wide = e.t.width(Font::Small, title) as f32;
        // its picture in the drawer is too small for the name: that comes with the hand
        let color = ink.color.fade(smooth(there * 1.6));
        let ink = Ink { size: (92.0 / wide.max(1.0)).min(1.0), color, ..ink };
        if sight.free([0.0, CARD, 0.1]) {
            e.write(&ink, &card, title, -wide * ink.size / 2.0, -12.0);
        }
        // the paper stands in the light that comes back from the mat
        e.look(Look { around: WOOD.around.map(|v| v + 0.24 * lid / OPEN), ..WOOD });
        let hinge = at * Mat::moved(0.0, PIVOT, 0.0) * Mat::turn_x(-lid.to_radians());
        e.mesh(art::LID, art::ATLAS, &hinge);
        // in the middle of its two lines
        let (up, back) = sin_cos(lid.to_radians());
        let lines = [1.2, 0.3].map(|y| sight.free([0.0, PIVOT - (PAPER.0 + y) * back - 0.4 * up, (PAPER.0 + y) * up]));
        // on the lower screen the strip of tools lies over it
        let below = e.lower && (self.sheet.at > HIDES || r.panel.lies());
        if lid > OPEN * 0.4 && lines == [true; 2] && !below {
            let paper = hinge * Mat::turn_x(PI) * Mat::moved(0.0, PAPER.0, 0.0);
            // the name of the next cylinder comes as its pins do
            let ink = |r, g, b| Rgba([r, g, b, 255]).fade(1.0 - self.sunk);
            let (dark, brown) = (ink(40, 26, 30), ink(96, 60, 44));
            // as large as its letters are painted, or they break
            let (small, who) = in_the_lid(e.t, &names.by);
            let mut line = |font, line: &str, head: f32, color| {
                let cm = 18.6;
                let wide = e.t.width(font, line) as f32;
                let size = (ROOM as f32 / wide.max(1.0)).min(1.0);
                let ink = Ink { font, color, size, cm, face: PAPER.1, seed: 0.0 };
                e.write(&ink, &paper, line, -wide * size / 2.0, head * cm - 18.0 * size);
            };
            let by = match &names.lines[..] {
                [one] if one.chars().count() < 6 => (line(Font::Title, one, 1.36, dark), 0.26).1,
                [one] => (line(Font::Bold, one, 1.22, dark), 0.26).1,
                more => {
                    more.iter().enumerate().for_each(|(i, l)| line(Font::Bold, l, 1.50 - 0.66 * i as f32, dark));
                    0.10
                }
            };
            line(small, who, by, brown);
        }
        self.names = Some(names);
        if e.lower && self.sheet.at > 0.06 && !r.panel.hides() {
            self.board(r, e, &at);
        }
        if e.lower {
            e.l.clip(None);
        }
    }
    fn over(&mut self, r: &Works, m: &Moment, l: &mut List, t: &mut Type) {
        let w = m.model.words();
        // it comes when the board has: then the works are not painted any more
        if let (true, Some(names)) = (self.sheet.at > STRIP && !r.panel.covers(), &self.names) {
            let (tempo, bars) = beats(&r.view().tune);
            let (there, back) = ((self.sheet.at - STRIP) / (1.0 - STRIP), r.rubbed.is_some());
            if let Some(y) = r.panel.edge_above() {
                l.clip(Some(Rect::new(0.0, 0.0, 320.0, y)));
            }
            r.panel.strip(l, t, &Bar { there, title: &names.title, tempo, bars, can: r.can(), back });
            let v = r.view();
            // last, when nothing of the works is painted any more
            r.panel.whole(l, &v.tune, v.start, v.motion.at, ((self.sheet.at - HIDES) / (1.0 - HIDES)).min(1.0));
            l.clip(None);
        }
        r.panel.draw(l, t, w, r.now());
    }
}
pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scene>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art, demo::Demo, scene::Moment, toy::Pass, Input, Intent, Keys};
    use ft_draw::{Cmd, List};

    /// So many pictures with these buttons and this finger, and what came out of them
    fn go(d: &mut (Box<dyn Toy>, Demo, u64), keys: Keys, touch: Option<(f32, f32)>, pictures: u32) -> Vec<Intent> {
        let mut out = Vec::new();
        for _ in 0..pictures {
            d.2 += 17;
            let m = Moment { model: &d.1, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            d.0.step(&m, &Input { now: d.2, dt: 17, keys, touch, ..Input::default() }, &mut out);
        }
        out
    }
    fn sounds(out: &[Intent], from: &[u16]) -> usize {
        out.iter().filter(|o| matches!(o, Intent::Sound(s, ..) if from.contains(s))).count()
    }

    #[test]
    fn every_cylinder_reads_and_no_pin_stands_outside_the_comb() {
        for n in 0..EMPTY {
            let t = cylinder(n);
            let pins: u32 = t.pin.iter().map(|p| p.count_ones()).sum();
            assert!(t.steps >= 96 && pins > 60 && t.pin.iter().all(|p| p >> 18 == 0), "{n}: {} {pins}", t.steps);
            assert!(!word(&t.title, true).is_empty() && !word(&t.title, false).contains('|'));
        }
        assert_eq!(cylinder(EMPTY).pin, [0; 144]);
        assert_eq!(word(&cylinder(EMPTY).title, false), "My Tune");
    }
    #[test]
    fn pins_and_cylinder_are_kept_and_foreign_bytes_do_no_harm() {
        let mut w = Works { which: EMPTY, ..Works::default() };
        w.put();
        w.toy.keys(rules::X);
        let t = rules::Tune::default();
        w.step(&t);
        for _ in 0..3 {
            w.toy.keys(rules::A);
            w.step(&t);
            w.toy.keys(rules::RIGHT);
            w.step(&t);
        }
        let bytes = w.bytes();
        assert_eq!(bytes.len(), 11 + 9);
        let mut again = Works::default();
        assert!(again.load(&bytes));
        assert_eq!((again.which, again.view().tune.pin), (EMPTY, w.view().tune.pin));
        // a pin that was set and pulled again leaves nothing behind
        w.toy.keys(rules::LEFT);
        w.step(&t);
        w.toy.keys(rules::A);
        w.step(&t);
        assert_eq!(w.bytes().len(), 11 + 6);
        let mut bad = bytes;
        for i in 0..bad.len() {
            bad[i] = 255;
            Works::default().load(&bad);
            Works::default().load(&bad[..i]);
        }
    }
    #[test]
    fn what_is_made_on_the_board_is_a_file_that_both_editions_read() {
        use crate::work::{Bench, Go, Work};
        use ft_base::{files::Mem, time::Date};
        let card = Mem::new();
        card.put("/Drawer/Musicbox/Theirs.txt", "title: Theirs\ntempo: 200\nbeat: 2\nbar: 2\nG4\nA4 C5\n-\nG6\n");
        let demo = Demo::new();
        let m = Moment { model: &demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut works: Vec<Work> = Vec::new();
        let mut run = |(s, w): &mut (Scene, Works), held: u16, n: u32| {
            for i in 0..n {
                let mut out = Vec::new();
                w.toy.keys(if i < 2 { held } else { 0 });
                s.feed(w, &m);
                w.step(&rules::Tune::default());
                s.orders(w, false, &mut out);
                works.extend(out.into_iter().filter_map(|i| if let Intent::Work(w) = i { Some(w) } else { None }));
                works.retain(|w| w.step(&Bench::new(&card, (true, true), Date::default(), 0, false)) != Go::Over);
            }
        };
        let own = || card.paths().into_iter().filter(|p| p.starts_with("/3ds/")).collect::<Vec<_>>();
        let count = |path: &str| {
            let mut t = MbTune::default();
            assert!(mb_read(&mut t, &ft_base::Files::read(&card, path, tunes::TEXT).unwrap()));
            t.pin.iter().map(|p| p.count_ones()).sum::<u32>()
        };
        // a pin on the empty one, then the board is rolled up again
        let mut d = (Scene::default(), Works { which: EMPTY, ..Works::default() });
        run(&mut d, 0, 30);
        for key in [rules::X, rules::A, rules::X] {
            run(&mut d, key, 90);
        }
        assert!(own().len() == 1 && !own()[0].contains('|') && count(&own()[0]) == 1, "{:?}", own());
        assert!(d.1.changed.is_empty() && d.1.which >= OWN);
        // it is in the box again the next time, and the empty one is empty
        let bytes = d.1.bytes();
        d = Default::default();
        assert!(d.1.load(&bytes));
        run(&mut d, 0, 30);
        assert_eq!(d.1.view().tune.pin.iter().map(|p| p.count_ones()).sum::<u32>(), 1);
        // the one of the DSi edition; a change on it is written to our side, and theirs stays
        let theirs = d.1.files.iter().position(|o| o.file == "Theirs.txt").unwrap();
        assert_eq!((d.1.files.len(), d.1.files[theirs].tune.steps), (2, 16));
        d.1.which = OWN + theirs as u8;
        d.1.put();
        for key in [rules::X, rules::A, rules::X] {
            run(&mut d, key, 90);
        }
        assert_eq!(count("/Drawer/Musicbox/Theirs.txt"), 4);
        assert!(own().len() == 2 && [3, 5].contains(&count("/3ds/Fliptune/Drawer/Musicbox/Theirs.txt")));
        // without its last pin it stays there as an empty one
        let first = d.1.files.iter().position(|o| o.file != "Theirs.txt").unwrap();
        d.1.which = OWN + first as u8;
        d.1.put();
        for key in [rules::X, rules::A, rules::X] {
            run(&mut d, key, 90);
        }
        let empty = own().into_iter().find(|p| !p.ends_with("Theirs.txt")).unwrap();
        assert!(own().len() == 2 && count(&empty) == 0 && d.1.files.len() == 2);
        let bytes = d.1.bytes();
        d = Default::default();
        assert!(d.1.load(&bytes));
        run(&mut d, 0, 30);
        assert_eq!(d.1.files.len(), 2);
        // through all of them, and round
        let mut seen = Vec::new();
        for _ in 0..11 {
            seen.push(d.1.which);
            d.1.which = d.1.walk(1);
        }
        assert_eq!(d.1.which, seen[0]);
        seen.sort_unstable();
        assert_eq!(seen, (0..11).collect::<Vec<_>>());
    }
    #[test]
    fn a_waiting_cylinder_is_neither_moved_nor_forgotten() {
        use crate::work::{Bench, Go};
        use ft_base::{Date, Files, Mem};
        let mut scene = Scene::default();
        let mut works = Works::default();
        let card = Mem::new();
        let path = "/3ds/Fliptune/Drawer/Musicbox/One.txt";
        card.put(path, b"test");
        works.writes.push(("One.txt".into(), What::Tin("One".into())));
        let mut out = Vec::new();
        scene.orders(&mut works, false, &mut out);
        let Some(Intent::Work(job)) = out.pop() else { panic!() };
        let bench = Bench::new(&card, (true, true), Date::default(), 0, false);
        assert_eq!(job.step(&bench.watched(&|| false)), Go::On);
        assert_eq!(card.size(path), Ok(4));
        let bench = Bench::new(&card, (true, true), Date::default(), 0, false);
        assert_eq!(job.step(&bench), Go::On);
        assert_eq!(job.step(&bench), Go::Over);
        assert!(card.size(path).is_err());
        assert_eq!(store::list(&card, "Trash").unwrap().len(), 1);
    }
    #[test]
    fn a_card_that_is_drawn_out_goes_into_the_tin_and_comes_back() {
        use crate::work::{Bench, Go, Work};
        use ft_base::{files::Mem, time::Date};
        let card = Mem::new();
        let text = |t: &str| alloc::format!("title: {t}\ntempo: 200\nbeat: 2\nbar: 2\nG4\nA4 C5\n-\nG6\n");
        card.put("/Drawer/Musicbox/Theirs.txt", text("Theirs"));
        for n in ["One", "Two"] {
            card.put(&alloc::format!("/3ds/Fliptune/Drawer/Musicbox/{n}.txt"), text(n));
        }
        let demo = Demo::new();
        let m = Moment { model: &demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut works: Vec<Work> = Vec::new();
        let (mut s, mut w) = (Scene::default(), Works::default());
        // for `n` steps the pen draws from where the card is as far as `x`, or a key is held
        let mut run = |w: &mut Works, x: Option<f32>, key: u16, n: u32| {
            for i in 0..n {
                let mut out = Vec::new();
                w.toy.keys(key);
                match x {
                    Some(_) if i == 0 => w.toy.touch(rules::Touch::Down(0.0, -2.7)),
                    Some(x) => w.toy.touch(rules::Touch::Move(x * (i as f32 / n as f32), -2.7)),
                    None => w.toy.touch(rules::Touch::Up),
                }
                s.feed(w, &m);
                w.step(&rules::Tune::default());
                s.orders(w, false, &mut out);
                works.extend(out.into_iter().filter_map(|i| if let Intent::Work(w) = i { Some(w) } else { None }));
                works.retain(|w| w.step(&Bench::new(&card, (true, true), Date::default(), 0, false)) != Go::Over);
            }
        };
        run(&mut w, None, 0, 60);
        let find = |w: &Works, n: &str| w.files.iter().position(|o| o.file == n).unwrap() as u8 + OWN;
        let paths = |p: &str| card.paths().into_iter().filter(|f| f.contains(p) && f.ends_with(".txt")).count();
        // a cylinder of the box and one of the DSi edition only give a little, and one's own slides back from half the way
        for (which, far, key) in
            [(0, 6.0, 0), (find(&w, "Theirs.txt"), 6.0, 0), (find(&w, "One.txt"), 2.0, 0), (0, 0.0, rules::DOWN)]
        {
            w.which = which;
            w.put();
            run(&mut w, None, 0, 40);
            run(&mut w, (key == 0).then_some(far), key, 120);
            run(&mut w, None, 0, 60);
            assert!(w.which == which && w.files.len() == 3 && w.view().pull == 0.0 && w.rest(), "{which}");
        }
        w.which = find(&w, "One.txt");
        w.put();
        run(&mut w, None, 0, 40);
        run(&mut w, Some(-5.0), 0, 30);
        run(&mut w, None, 0, 90);
        assert!(w.files.len() == 2 && w.rest() && paths("Drawer/Trash/") == 1 && paths("Musicbox/") == 2);
        w.which = find(&w, "Two.txt");
        w.put();
        run(&mut w, None, 0, 40);
        run(&mut w, None, rules::DOWN, 100);
        run(&mut w, None, 0, 60);
        assert!(w.files.len() == 1 && paths("Drawer/Trash/") == 2 && paths("Fliptune/Drawer/Musicbox/") == 0);
        for n in store::list(&card, "Trash").unwrap() {
            assert!(!n.song.title.is_empty());
            store::restore(&card, &n).unwrap();
        }
        assert_eq!((paths("Drawer/Trash/"), paths("Fliptune/Drawer/Musicbox/")), (0, 2));
        assert!(card.paths().iter().any(|p| p.ends_with("Musicbox/One.txt")));
    }
    /// The card, the box and what it asks of the card, step by step
    struct Desk {
        card: ft_base::files::Mem,
        demo: Demo,
        works: Vec<crate::work::Work>,
        s: Scene,
        w: Works,
    }
    impl Desk {
        fn new(card: ft_base::files::Mem) -> Desk {
            let mut d = Desk {
                card,
                demo: Demo::new(),
                works: Vec::new(),
                s: Scene::default(),
                w: Works { which: EMPTY, ..Works::default() },
            };
            d.run(60);
            d
        }
        fn run(&mut self, n: u32) {
            use crate::work::{Bench, Go};
            for _ in 0..n {
                let mut out = Vec::new();
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                self.s.feed(&mut self.w, &m);
                self.w.step(&rules::Tune::default());
                self.s.step(&self.w);
                self.s.orders(&mut self.w, false, &mut out);
                self.works.extend(out.into_iter().filter_map(|i| match i {
                    Intent::Work(w) => Some(w),
                    _ => None,
                }));
                let day = ft_base::time::Date::default();
                let card = &self.card;
                self.works.retain(|w| w.step(&Bench::new(card, (true, true), day, 0, false)) != Go::Over);
            }
        }
        /// A finger on the glass, for so many steps
        fn tap(&mut self, p: (f32, f32), n: u32) {
            let at = self.s.place(&self.w, p);
            assert!(self.s.has(&self.w, at), "{p:?}");
            self.w.touch(rules::Touch::Down(at.0, at.1));
            self.run(n);
            self.w.touch(rules::Touch::Up);
            self.run(60);
        }
        fn press(&mut self, key: u16) {
            self.w.keys(key);
            self.run(2);
            self.w.keys(0);
            self.run(60);
        }
        fn throw(&mut self) {
            self.w.keys(rules::DOWN);
            self.run(100);
            self.w.keys(0);
            self.run(90);
        }
        fn paths(&self, of: &str) -> usize {
            self.card.paths().iter().filter(|f| f.contains(of) && f.ends_with(".txt")).count()
        }
    }
    const OURS: &str = "Fliptune/Drawer/Musicbox/";

    #[test]
    fn the_name_opens_the_list_and_a_row_brings_its_tune() {
        let mut d = Desk::new(ft_base::files::Mem::new());
        d.press(rules::RIGHT);
        assert_eq!(d.w.which, 0);
        d.tap((160.0, 183.0), 3);
        assert!(d.w.panel.page == Page::List && d.w.which == 0 && d.s.takes_b(&d.w) && d.s.solid(&d.w).is_none());
        // the third row; and once more: that one is in the box already
        for _ in 0..2 {
            d.tap((150.0, 76.0), 3);
            assert!(d.w.which == 2 && !d.w.panel.open() && d.w.rest());
            d.tap((160.0, 183.0), 3);
        }
        // a finger that pulls chooses nothing, and the list stops at its end
        let at = |y| rules::Touch::Move(150.0, y);
        d.w.touch(rules::Touch::Down(150.0, 180.0));
        for y in 0..30 {
            d.w.touch(at(180.0 - 6.0 * y as f32));
            d.run(1);
        }
        d.w.touch(rules::Touch::Up);
        d.run(90);
        assert!(d.w.panel.page == Page::List && d.w.which == 2);
        // the last row is a new one, and the board comes with it
        d.tap((150.0, 186.0), 3);
        assert!(d.w.which == EMPTY && d.w.view().board && !d.w.panel.open());
        // a check mark puts the board away, without a button
        d.tap((287.0, 178.0), 3);
        assert!(!d.w.view().board && d.w.rest());
        // beside the paper, and B: it goes, and the button is not one for the box
        d.tap((160.0, 183.0), 3);
        d.tap((12.0, 100.0), 3);
        assert!(!d.w.panel.open() && d.w.which == EMPTY);
        d.tap((160.0, 183.0), 3);
        d.w.keys(rules::A);
        d.run(40);
        assert!(!d.w.panel.open() && d.w.view().motion.at == 0.0, "a held button does not go on below the paper");
    }
    #[test]
    fn name_tempo_length_and_pins_are_changed_and_kept() {
        let mut d = Desk::new(ft_base::files::Mem::new());
        d.press(rules::RIGHT);
        let was = d.w.view().tune;
        d.press(rules::X);
        d.tap((184.0, 24.0), 3);
        assert_eq!((d.w.which, d.w.view().tune.tempo), (OWN, was.tempo + 4 * was.beat as i16));
        // held it goes on, to an end
        d.tap((118.0, 24.0), 900);
        assert_eq!(beats(&d.w.view().tune).0, BEATS.0);
        d.tap((213.0, 24.0), 3);
        assert_eq!(d.w.view().tune.steps, was.steps - was.beat as i16 * was.bar as i16);
        d.tap((266.0, 24.0), 900);
        assert!(d.w.view().tune.steps > MB_STEPS as i16 - 12 && d.w.view().tune.steps <= MB_STEPS as i16);
        // the rubber, back again, and once more
        d.tap((298.0, 24.0), 3);
        assert_eq!(d.w.view().tune.pin, [0; 144]);
        d.tap((298.0, 24.0), 3);
        assert_eq!(d.w.view().tune.pin, was.pin);
        d.tap((298.0, 24.0), 3);
        // another name: a letter more, and it is saved
        d.tap((50.0, 24.0), 3);
        assert_eq!(d.w.panel.page, Page::Name);
        d.tap((95.0, 77.0), 3);
        d.tap((280.0, 180.0), 3);
        assert!(!d.w.panel.open() && d.w.view().board);
        d.press(rules::X);
        let files: Vec<_> = d.card.paths().into_iter().filter(|p| p.contains(OURS) && p.ends_with(".txt")).collect();
        assert_eq!(files.len(), 1);
        let mut t = MbTune::default();
        assert!(mb_read(&mut t, &ft_base::Files::read(&d.card, &files[0], tunes::TEXT).unwrap()));
        assert_eq!((t.pin, t.tempo, t.steps), ([0; 144], d.w.view().tune.tempo, d.w.view().tune.steps));
        assert!(word(&t.title, true) == word(&d.w.view().tune.title, true) && t.title != was.title);
        // the one of the box is as it was
        assert_eq!(cylinder(0).tempo, was.tempo);
        assert!(d.w.files.len() == 1 && d.w.changed.is_empty());
    }
    #[test]
    fn what_was_chosen_comes_also_when_the_card_is_read_meanwhile() {
        let text = |t: &str| alloc::format!("title: {t}\ntempo: 200\nbeat: 2\nbar: 2\nG4\nA4 C5\n-\nG6\n");
        let card = ft_base::files::Mem::new();
        for name in ["Bee", "Cat"] {
            card.put(&alloc::format!("/Drawer/Musicbox/{name}.txt"), text(name));
        }
        let mut d = Desk::new(card);
        d.tap((160.0, 183.0), 3);
        // from the empty one, the last row, to the second of the two
        d.press(rules::UP);
        let on = |d: &Desk| d.w.panel.rows[d.w.panel.at].0.clone();
        assert_eq!(on(&d), "Cat");
        let again = |d: &mut Desk, name: &str| {
            d.card.put(&alloc::format!("/Drawer/Musicbox/{name}.txt"), text(name));
            d.s.all = None;
        };
        again(&mut d, "Ant");
        d.run(30);
        assert_eq!((on(&d).as_str(), d.w.panel.rows.len()), ("Cat", EMPTY as usize + 4));
        d.w.keys(rules::A);
        d.run(1);
        d.w.keys(0);
        again(&mut d, "Aal");
        d.run(90);
        assert_eq!(word(&d.w.view().tune.title, true), "Cat");
        assert!(d.w.own().is_some_and(|o| o.file == "Cat.txt") && d.w.rest());
    }
    #[test]
    fn title_and_composer_of_every_tune_of_the_box_are_read_whole() {
        let mut t = Type::new();
        for (font, name) in [(Font::Body, "body"), (Font::Small, "small")] {
            let file = alloc::format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
            t.add(font, std::fs::read(file).unwrap()).unwrap();
        }
        for language in [1, 2] {
            let mut d = Desk::new(ft_base::files::Mem::new());
            d.demo.settings[crate::Setting::Language as usize] = language;
            d.run(2);
            for row in &d.w.names()[..EMPTY as usize] {
                let (title, by) = (t.width(Font::Body, &row.0) as f32, t.width(Font::Small, &row.1) as f32);
                assert!(Panel::by(&t, row) == by, "{row:?}");
                assert!(23.0 + title + 8.0 + by + 10.0 <= 252.0, "{row:?}");
                // and inside the red frame of the paper in the lid
                let (font, who) = in_the_lid(&t, &row.1);
                assert!(t.width(font, who) as f32 * 0.85 <= ROOM as f32, "{row:?}: {who}");
            }
        }
    }
    #[test]
    fn a_long_name_that_is_only_looked_at_stays_whole() {
        let card = ft_base::files::Mem::new();
        let long = "The Forty Two Letters of a Very Long Title";
        card.put("/Drawer/Musicbox/a.txt", alloc::format!("title: {long}\nG4\nA4\n"));
        let mut d = Desk::new(card);
        d.w.which = OWN;
        d.w.put();
        d.press(rules::X);
        d.tap((50.0, 24.0), 3);
        d.press(rules::A);
        assert_eq!(word(&d.w.view().tune.title, true), long);
        assert!(d.paths(OURS) == 0 && !d.w.panel.open());
        // as many as the keys take are kept, also of three bytes each
        d.tap((50.0, 24.0), 3);
        d.w.does(Does::Name("가".repeat(23)));
        assert_eq!(word(&d.w.view().tune.title, true).chars().count(), 23);
    }
    #[test]
    fn the_small_picture_below_the_board_leads_to_every_part_of_the_tune() {
        let mut d = Desk::new(ft_base::files::Mem::new());
        d.w.which = 0;
        d.w.put();
        d.press(rules::X);
        let (steps, pins) = (d.w.view().tune.steps as f32, d.w.view().tune.pin);
        for (x, start) in [(240.0, steps - SHOWN as f32), (126.0, steps / 2.0 - SHOWN as f32 / 2.0), (10.0, 0.0)] {
            d.tap((x, 203.0), 3);
            assert!((d.w.view().start - start).abs() < 0.7, "{x}: {} {start}", d.w.view().start);
        }
        // drawn along, also when the finger leaves it
        d.w.touch(rules::Touch::Down(10.0, 203.0));
        let at = d.s.place(&d.w, (240.0, 120.0));
        d.w.touch(rules::Touch::Move(at.0, at.1));
        d.w.touch(rules::Touch::Up);
        d.run(60);
        assert!(d.w.view().board && d.w.view().tune.pin == pins && d.w.rest());
    }
    #[test]
    fn a_full_tin_asks_and_what_lay_below_comes_up_again() {
        let card = ft_base::files::Mem::new();
        let text = |t: &str| alloc::format!("title: {t}\ntempo: 200\nbeat: 2\nbar: 2\nG4\nA4 C5\n-\nG6\n");
        card.put("/Drawer/Musicbox/Theirs.txt", text("Theirs"));
        for n in 0..31 {
            card.put(&alloc::format!("/3ds/Fliptune/Drawer/Musicbox/{n:02}.txt"), text("One"));
        }
        card.put("/3ds/Fliptune/Drawer/Musicbox/Theirs.txt", text("Ours"));
        let mut d = Desk::new(card);
        let go = |d: &mut Desk, file: &str| {
            d.w.which = d.w.files.iter().position(|o| o.file == file).unwrap() as u8 + OWN;
            d.w.put();
            d.run(40);
        };
        go(&mut d, "Theirs.txt");
        d.throw();
        // theirs is there again, and only gives a little
        let theirs = d.w.files.iter().find(|o| o.file == "Theirs.txt").unwrap();
        assert!(theirs.place == Place::Dsi && word(&theirs.tune.title, true) == "Theirs" && d.w.files.len() == 32);
        while d.w.room != Some(0) {
            go(&mut d, "Theirs.txt");
            let first = d.w.files.iter().find(|o| o.place == Place::Ctr).unwrap().file.clone();
            go(&mut d, &first);
            d.throw();
            assert!(!d.w.panel.open());
        }
        assert_eq!((d.paths("Trash/"), d.paths(OURS)), (30, 2));
        // the tin is full: it is asked, and the tune comes back
        go(&mut d, "30.txt");
        for (at, left) in [((100.0, 136.0), 2), ((220.0, 136.0), 1)] {
            d.throw();
            assert_eq!((d.w.panel.page, d.paths(OURS)), (Page::Full, 2));
            d.tap(at, 3);
            assert_eq!((d.w.panel.open(), d.paths("Trash/"), d.paths(OURS)), (false, 30, left));
        }
        // put away while it is asked: nothing is lost
        go(&mut d, "29.txt");
        d.throw();
        d.s.put_down(&mut d.w);
        d.run(60);
        assert!(d.paths(OURS) == 1 && !d.w.panel.open() && d.w.own().is_some_and(|o| o.file == "29.txt"));
    }
    #[test]
    fn a_key_that_is_held_on_throws_one_away_and_not_all() {
        let mut w = Works::default();
        w.put();
        let tune = w.toy.view().tune;
        for n in ["One", "Two", "Three"] {
            w.files.push(Own { place: Place::Ctr, file: alloc::format!("{n}.txt"), tune, there: true });
        }
        w.which = OWN;
        w.put();
        for _ in 0..2 {
            let before = w.files.len();
            w.toy.keys(rules::DOWN);
            (0..900).for_each(|_| w.step(&rules::Tune::default()));
            assert!(w.files.len() == before - 1 && w.view().pull < 0.5, "{}", w.files.len());
            w.toy.keys(0);
            (0..60).for_each(|_| w.step(&rules::Tune::default()));
            assert!(w.files.len() == before - 1 && w.rest());
        }
    }
    #[test]
    fn a_change_of_every_pin_fits_on_the_card() {
        let mut w = Works::default();
        w.put();
        for s in 0..96 {
            for t in 0..18 {
                w.toy.pin(s, t);
            }
        }
        w.note();
        assert!(w.bytes().len() <= 1024);
        let mut again = Works::default();
        again.load(&w.bytes());
        assert_eq!(again.view().tune.pin, w.view().tune.pin);
    }
    #[test]
    fn a_held_button_plays_every_tooth_in_time() {
        let mut d = (make().unwrap(), Demo::new(), 1000);
        go(&mut d, Keys(0), None, 60);
        let pins = |n: usize| cylinder(0).pin[1..n].iter().map(|p| p.count_ones()).sum::<u32>() as usize;
        // 150 steps a minute, after a moment
        let heard = sounds(&go(&mut d, Keys::A, None, 60 * 12), &snd::TEETH);
        assert!(heard >= pins(26) && heard <= pins(33), "{heard}, not {} to {}", pins(26), pins(33));
        go(&mut d, Keys(0), None, 90);
        assert_eq!(sounds(&go(&mut d, Keys(0), None, 60), &snd::TEETH), 0);
        assert_eq!(art::MUSICBOX, d.0.group());
    }
    #[test]
    fn below_a_shut_lid_the_tune_is_softer() {
        let mut d = (make().unwrap(), Demo::new(), 1000);
        go(&mut d, Keys(0), None, 60);
        let mut loudest = || {
            let out = go(&mut d, Keys::A, None, 60 * 6);
            let tone = |o: &Intent| match o {
                Intent::Sound(s, loud, ..) if snd::TEETH.contains(s) => *loud,
                _ => 0.0,
            };
            go(&mut d, Keys(0), None, 90);
            go(&mut d, Keys::Y, None, 2);
            go(&mut d, Keys(0), None, 60);
            out.iter().map(tone).fold(0.0, f32::max)
        };
        let (open, shut, again) = (loudest(), loudest(), loudest());
        assert!(shut > 0.05 && shut < open * 0.6 && again > open * 0.8, "{open} {shut} {again}");
    }
    #[test]
    fn each_tooth_of_a_chord_is_heard_and_a_stroke_leaves_none_out() {
        for teeth in 1..=8 {
            let mut d = (make().unwrap(), Demo::new(), 1000);
            let press = |d: &mut _, keys, wait| {
                go(d, keys, None, 2);
                go(d, Keys(0), None, wait)
            };
            // the empty cylinder, and one pin above the other in its third column
            for (keys, wait) in [(Keys(0), 60), (Keys::LEFT, 90), (Keys::X, 60), (Keys::RIGHT, 3), (Keys::RIGHT, 3)] {
                press(&mut d, keys, wait);
            }
            for _ in 0..teeth {
                press(&mut d, Keys::A, 9);
                press(&mut d, Keys::UP, 3);
            }
            press(&mut d, Keys::X, 60);
            let out = go(&mut d, Keys::A, None, 180);
            assert_eq!(sounds(&out, &snd::TEETH), teeth);
            let power = |o: &Intent| match o {
                Intent::Sound(s, loud, ..) if snd::TEETH.contains(s) => loud * loud,
                _ => 0.0,
            };
            assert!(out.iter().map(power).sum::<f32>() < 1.1, "{teeth} are too loud together");
        }
        // a pen that is drawn over the whole comb within a third of a second
        let mut d = (make().unwrap(), Demo::new(), 1000);
        go(&mut d, Keys(0), None, 60);
        let mut heard = 0;
        for i in 0..=20 {
            heard += sounds(&go(&mut d, Keys(0), Some((88.0 + 7.0 * i as f32, 140.0)), 1), &snd::TEETH);
        }
        assert_eq!(heard, 18);
    }
    #[test]
    fn quick_presses_bring_the_cylinder_that_was_counted() {
        let (mut w, t) = (Works::default(), rules::Tune::default());
        w.step(&t);
        for (key, n, which) in [(rules::RIGHT, 11, 2), (rules::RIGHT, 60, 8), (rules::LEFT, 60, 2)] {
            for held in [key, 0].repeat(n) {
                w.keys(held);
                (0..3).for_each(|_| w.step(&t));
            }
            (0..99).for_each(|_| w.step(&t));
            assert_eq!(w.which, which);
            assert!(w.rest() && w.card() == (0.0, 0.0));
        }
        // on the way back into the drawer it is not left outside
        w.keys(rules::RIGHT);
        w.step(&t);
        w.keys(0);
        let mut s = Scene::default();
        let steps = (0..60).take_while(|_| {
            s.put_down(&mut w);
            w.step(&t);
            !s.stands(&w)
        });
        assert!(steps.count() < 28);
        assert_eq!(w.which, 3);
    }
    /// Where the lower screen shows a point of the thing
    fn seen(p: [f32; 3]) -> (f32, f32) {
        let eye = room::lower(&Hold::straight(Scene::CM, Scene::SPOT, Scene::FACE));
        let at = eye.spot(&eye.before(&Mat::ONE), p);
        (at.0, at.1)
    }
    #[test]
    fn a_tap_on_the_board_sets_the_pin_that_is_seen_there() {
        let (mut w, t, s) = (Works { which: EMPTY, ..Works::default() }, rules::Tune::default(), Scene::default());
        w.toy.keys(rules::X);
        w.step(&t);
        w.toy.keys(0);
        (0..60).for_each(|_| w.step(&t));
        for (col, row) in (0..SHOWN).flat_map(|c| (0..18).map(move |r| (c, r))) {
            let (x, y) = (BOARD.0 + (col as f32 + 0.5) * STEP, BOARD.1 + (row as f32 + 0.5) * ROW);
            for (dx, dy) in [(0.0, 0.0), (0.2, 0.1), (-0.2, -0.1)] {
                let at = s.place(&w, seen([x + dx, y + dy, HIGH]));
                w.touch(rules::Touch::Down(at.0, at.1));
                w.step(&t);
                w.touch(rules::Touch::Up);
                w.step(&t);
                assert_eq!((w.view().col, w.view().row), (col, row));
            }
            assert!(w.view().board && w.view().tune.pin[col] >> row & 1 != 0);
        }
    }
    #[test]
    fn the_grip_stays_under_the_finger() {
        for board in [false, true] {
            let (mut w, t, s) = (Works::default(), rules::Tune::default(), Scene::default());
            w.step(&t);
            if board {
                w.keys(rules::X);
                w.step(&t);
                w.keys(0);
                (0..60).for_each(|_| w.step(&t));
            }
            // the finger goes round on the picture of the grip, clockwise
            let on = |a: f32| {
                let (y, x) = sin_cos(ARM - a);
                s.place(&w, seen([POST + 0.95 * x, 0.95 * y, 0.95]))
            };
            let way: Vec<_> = (0..=240).map(|i| on(i as f32 / 240.0 * TAU)).collect();
            w.touch(rules::Touch::Down(way[0].0, way[0].1));
            for (i, p) in way.iter().enumerate().skip(1) {
                w.touch(rules::Touch::Move(p.0, p.1));
                w.step(&t);
                let far = room::wrapped(i as f32 / 240.0 * TAU - w.view().motion.crank);
                assert!(far.abs() < 0.35, "board {board}, {i}: {far} behind the finger");
            }
        }
    }
    #[test]
    fn crank_and_key_hint_on_their_own_side_and_go_back_as_they_lie_in_the_drawer() {
        let hold = room::Held { at: (200.0, 120.0), cm: 16.0, turn: 0.0, size: (200.0, 130.0) };
        let mut letters = Type::new();
        for (f, name) in [(Font::Small, "small"), (Font::Body, "body"), (Font::Bold, "bold"), (Font::Title, "title")] {
            let file = alloc::format!("{}/../../assets/fonts/{name}.ftf", env!("CARGO_MANIFEST_DIR"));
            letters.add(f, std::fs::read(file).unwrap()).unwrap();
        }
        // where crank and key are, and which way they point
        let mut stand = |d: &mut (Box<dyn Toy>, Demo, u64), there: f32| {
            let (mut l, mut mat) = (List::default(), List::default());
            let m = Moment { model: &d.1, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            d.0.passes(&m, Pass { from: hold, lower: true, there, mat: &mut mat }, &mut l, &mut letters);
            let of = |t: Tex| {
                let at = l.cmds.iter().find_map(|c| match c {
                    Cmd::Mesh { mesh, at, .. } if *mesh == t => Some(l.mats[*at as usize]),
                    _ => None,
                });
                at.unwrap().direction([1.0, 0.0, 0.0])
            };
            [of(art::musicbox::CRANK), of(art::musicbox::KEY)]
        };
        let mut d = (make().unwrap(), Demo::new(), 1000);
        go(&mut d, Keys(0), None, 30);
        let was = stand(&mut d, 0.0);
        for (x, index) in [(8.0, 1), (312.0, 0)] {
            let rest = stand(&mut d, 1.0);
            let mut events = go(&mut d, Keys(0), Some((x, 10.0)), 2);
            events.extend(go(&mut d, Keys(0), None, 4));
            let cue = stand(&mut d, 1.0);
            assert_ne!(cue[index], rest[index]);
            assert_eq!(cue[1 - index], rest[1 - index]);
            assert_eq!(stand(&mut d, 0.0), was);
            events.extend(go(&mut d, Keys(0), None, 30));
            assert_eq!(stand(&mut d, 1.0), rest);
            assert!(!events.iter().any(|e| matches!(e, Intent::Sound(..))));
        }
        go(&mut d, Keys::A, None, 90);
        go(&mut d, Keys::UP, None, 40);
        go(&mut d, Keys(0), None, 60);
        let far =
            |a: [[f32; 3]; 2], b: [[f32; 3]; 2]| [0, 1].map(|i| (0..2).map(|k| (a[i][k] - b[i][k]).abs()).sum::<f32>());
        assert!(far(stand(&mut d, 1.0), was).iter().all(|f| *f > 0.1), "both were turned");
        assert!(far(stand(&mut d, 0.0), was).iter().all(|f| *f < 0.001));
    }
    #[test]
    fn b_shuts_the_board_first_and_then_puts_it_back_silent() {
        let mut d = (make().unwrap(), Demo::new(), 1000);
        go(&mut d, Keys(0), None, 10);
        go(&mut d, Keys::UP, None, 40);
        assert!(sounds(&go(&mut d, Keys(0), None, 120), &snd::TEETH) > 2, "the spring plays");
        go(&mut d, Keys::X, None, 2);
        go(&mut d, Keys(0), None, 40);
        go(&mut d, Keys::B, None, 2);
        go(&mut d, Keys(0), None, 40);
        assert!(!d.0.back());
        go(&mut d, Keys::B, None, 2);
        go(&mut d, Keys(0), None, 12);
        assert!(d.0.back());
        let mut out = Vec::new();
        d.0.leave(&mut out);
        assert!(out.iter().any(|o| matches!(o, Intent::Keep(..))));
    }
}
