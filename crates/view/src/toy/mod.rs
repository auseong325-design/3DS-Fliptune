// SPDX-License-Identifier: MIT
//! Things to play with and pages to work on (`crates/table`). The parts a hand can reach lie large on the lower screen, the
//! whole thing uncovered on the upper one.
//!
//! How the screens use them. The drawer page shows `Chest::bottom` (the whole lower screen), then the tabs and the small bar of
//! the theme, then `Chest::over`; the upper screen is `Chest::top`. When `Chest::step` hands out the number of a thing, it has
//! come up and covers both screens: from then on only `toy(number)` is stepped and drawn. It draws its own bar with the way back
//! and has its own use for A, B, X, Y, the cross and the pad; L, R, START and SELECT stay with the player. When `Toy::back`
//! says so: `leave`, then `Chest::put`, and the drawer page again.
//!
//! A thing can open another one (`Toy::wants`): it then lies under that, as it is, and gets the answer when the other has gone
//! back. Nothing of a thing is drawn before its groups of pictures are in memory; until then what was there before is shown.
use crate::{scene::Moment, words::Words, Input, Intent, Keys, Model};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::Date;
use ft_draw::{List, Type, Upload};

mod asks;
pub mod bar;
pub mod body;
pub mod cassette;
#[cfg(test)]
mod clumsy;
pub mod drawer;
mod dye;
pub mod leaflet;
#[cfg(test)]
mod malicious;
pub mod room;
pub mod stage;
mod stickers;
pub mod tape;
pub mod turn;
pub mod voices;

pub mod camera;
pub mod capsule;
pub mod cd;
pub mod floppy;
pub mod globe;
pub mod kaleido;
pub mod keys;
pub mod lying;
pub mod musicbox;
pub mod phone;
pub mod pinwheel;
pub mod rings;
pub mod spring;
pub mod tilt;
pub mod viewer;

pub trait Toy: Send {
    /// Two or three short lines for its leaflet (`leaflet.rs`): what it can do that one would not guess. `w.tr("…", "…")` each
    fn tips(&self, _w: &Words) -> Vec<&'static str> {
        Vec::new()
    }
    /// What the leaflet speaks of is in the lower half of the lower screen: it lies above that.
    fn tips_above(&self) -> bool {
        false
    }
    /// Its own group of pictures
    fn group(&self) -> u16;
    /// Other groups it draws from
    fn also(&self) -> &'static [u16] {
        &[]
    }
    /// True while something moves
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool;
    /// `step` said that nothing moves: milliseconds until something goes on by itself all the same (a clock, a cursor, something
    /// that is written to the card a moment after the last touch). Until then it is not asked again without a reason.
    fn rest(&self) -> u32 {
        u32::MAX
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// While a sheet is in flight the two views can be painted on alternate steps.
    fn turning_page(&self) -> bool {
        false
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// The hand wants to put it back into the drawer (B, or the arrow in the bar).
    fn back(&self) -> bool;
    /// Puts everything down where it is. Sounds, sensors and orders end here. Also when the page is left in any other way.
    fn leave(&mut self, out: &mut Vec<Intent>);

    /// How it is held on one of the screens, and the thing alone before any eye, without mat, shadow and bar: for its picture in the
    /// drawer, and to look at it from all sides. Something without a `hold` is not carried from the drawer to the mat: the page
    /// comes in over its picture.
    fn hold(&self, _lower: bool) -> Option<room::Hold> {
        None
    }
    fn alone(&mut self, _m: &Moment, _eye: room::Eye, _lower: bool, _l: &mut List, _t: &mut Type) {}
    /// On its way between the drawer and the mat: the thing into `l`, the mat with its shadow and all that lies there beside it
    /// into `Pass::mat`. Both lists are empty.
    fn passes(&mut self, _m: &Moment, _p: Pass, _l: &mut List, _t: &mut Type) {}
    /// What lies flat over the lower screen: the bar. `bottom` draws it too.
    fn bar(&mut self, _m: &Moment, _l: &mut List, _t: &mut Type) {}

    /// New contents for its own pictures (`Tex::page`), asked for after `top` and `bottom` of the same frame. What it has made
    /// (`Fill::Make`) it drops with the call that follows `leave`.
    fn uploads(&mut self, _out: &mut Vec<Upload>) {}
    /// The lid of the console falls shut, not when HOME is pressed: what has a lid of its own shuts it. `hand_in` follows.
    fn lid(&mut self) {}
    /// The console is closed, or the app may end: what is not on the card yet goes out now (`Intent::Work`). The page stays, and
    /// `leave` may follow.
    fn hand_in(&mut self, _out: &mut Vec<Intent>) {}
    /// There is something that is not on the card yet: the console does not fall asleep before it is, or for five seconds.
    fn unsaved(&self) -> bool {
        false
    }
    /// Albums whose small covers it shows (`Model::album`), the most urgent first
    fn covers(&self, _m: &dyn Model, _out: &mut Vec<u32>) {}
    /// Needs another page or the lists. Asked after every step. The answer comes through `given`; meanwhile this page is neither
    /// stepped nor drawn.
    fn wants(&mut self) -> Option<Want> {
        None
    }
    /// The answer, or what a page that was opened just now begins with
    fn given(&mut self, _g: Given) {}
    /// Passed back to this page on its next ordinary opening in this session.
    fn bookmark(&mut self) -> Option<Box<dyn Toy>> {
        None
    }
    /// What the page that opened this one gets, asked for once after `leave`
    fn answer(&mut self) -> Given {
        Given::Nothing
    }
    /// False while somebody looks without touching: the screens stay on (a book, a film, a camera).
    fn may_dim(&self) -> bool {
        true
    }
}
/// One picture of a thing on its way, for one screen
pub struct Pass<'a> {
    /// How the drawer holds up its picture: the way begins there
    pub from: room::Held,
    pub lower: bool,
    /// 0 in the hand, as in its picture, 1 on the mat
    pub there: f32,
    /// Seen as it is when the thing lies on it
    pub mat: &'a mut List,
}
/// The drawer itself: what lies in it, and the hand in it.
pub trait Chest: Send {
    /// The group without which it cannot be drawn
    fn group(&self) -> u16;
    /// Groups that will be needed soon, the most urgent first: of the thing under the finger, of what comes up
    fn soon(&self, _out: &mut Vec<u16>) {}
    /// Buttons it uses itself at the moment. The others do what they do on every page (Y search, B back to the play page).
    fn keys(&self) -> Keys {
        Keys(0)
    }
    /// True while something moves. The second value: the thing that has come up, and what it begins with
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> (bool, Option<(u8, Given)>);
    /// A thing comes back from where it was shown and is laid down where it lay.
    fn put(&mut self, number: u8);
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// The whole lower screen; tabs and the small bar go over it
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// What is on its way between the drawer and the hand, over tabs and small bar
    fn over(&mut self, m: &Moment, l: &mut List, t: &mut Type);
    /// How the picture of the thing that was taken out is held on a screen. `None`: nothing was, or its picture does not show the
    /// same thing.
    fn held(&self, _lower: bool) -> Option<room::Held> {
        None
    }
    /// The thing itself has taken the place of its picture: that stays where it is, also after `put`, and is not drawn. `false`: the
    /// picture has its place again, and goes on down if the thing was put back.
    fn lend(&mut self, _on: bool) {}
    /// The picture alone, `much` of it to be seen: the thing comes out of it and goes into it.
    fn picture(&mut self, _m: &Moment, _l: &mut List, _t: &mut Type, _lower: bool, _much: f32) {}
    /// Instead of `step` while the pictures of what was taken out are read from the card
    fn waits(&mut self, _m: &Moment) {}
    /// The thing itself touches the mat, or is taken from it.
    fn knock(&mut self, _m: &Moment, _i: &Input, _out: &mut Vec<Intent>, _down: bool) {}
    /// See `Toy::uploads`. Its pictures stay when a thing is out.
    fn uploads(&mut self, _out: &mut Vec<Upload>) {}
    /// See `Toy::covers`.
    fn covers(&self, _m: &dyn Model, _out: &mut Vec<u32>) {}
}
#[derive(Clone, Debug, PartialEq)]
pub enum Want {
    /// Songs out of the lists: there every chosen row has `넣기` instead of `다음에`. B comes back with what was put in.
    Songs,
    /// One picture out of the card or the drawer: opens `PICTURES` with `Given::Choose`, gets `Given::File`
    Picture,
    /// Another page, and what it begins with
    Page(u8, Given),
}
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Given {
    /// Came back without anything
    #[default]
    Nothing,
    /// One thing shall be chosen here: the answer is that one.
    Choose,
    Songs(Vec<u32>),
    /// A file on the card
    File(String),
    Text(String),
    /// A page of a book: its file, its title, and where in it the page begins and ends, as `at` of a note has it
    Page {
        path: String,
        title: String,
        at: (u32, u32),
    },
    Day(Date),
    /// A moment of a song, in milliseconds
    Moment(u32, u32),
    /// Songs that become a tape of their own, each with its length in seconds as far as it is known (0: ask the library). If this
    /// tape was made before, it is taken out.
    Tape {
        title: String,
        color: u8,
        songs: Vec<(u32, u32)>,
    },
}
/// Things by number, as they lie in the drawer: toys have 0 to 31, pages 32 and up (`ft_table::page`). The numbers stay as
/// they are: the card remembers where each one lies.
pub const CASSETTE: u8 = 0;
pub const GLOBE: u8 = 1;
pub const PHONE: u8 = 2;
pub const LYING: u8 = 3;
pub const KEYS: u8 = 4;
pub const CAPSULE: u8 = 5;
pub const CAMERA: u8 = 6;
pub const MUSICBOX: u8 = 7;
pub const PINWHEEL: u8 = 8;
pub const FLOPPY: u8 = 9;
pub const CD: u8 = 10;
pub const RINGS: u8 = 11;
pub const SPRING: u8 = 12;
pub const VIEWER: u8 = 13;
pub const KALEIDO: u8 = 14;
pub const TILT: u8 = 15;
/// The page for looking at pictures
pub const PICTURES: u8 = 49;
/// Its page gives the lyrics of a song their times; the player opens it, too.
pub const WORDS: u8 = 34;
/// The page that writes sticky notes
pub const STICKY: u8 = 33;
/// What the hand has written on it today
pub fn label(number: u8, m: &Moment, t: &Type) -> Option<room::Label> {
    match number {
        CASSETTE => Some(body::label(m.model, t)),
        FLOPPY => Some(floppy::label(m.model, t)),
        CD => cd::label(m, t),
        _ => None,
    }
}
/// Where the cover of the song that plays is seen on it as it lies in the drawer: left, right and half of the height, in cm
pub fn cover(number: u8) -> Option<(f32, f32, f32)> {
    (number == CD).then_some(cd::COVER)
}
/// How many looks it can have in the drawer, and with which of them it was put back
pub fn looks(number: u8) -> usize {
    if number == PINWHEEL {
        4
    } else {
        1
    }
}
pub fn look(number: u8, m: &dyn Model) -> usize {
    match number {
        PINWHEEL => pinwheel::sheet(m.kept(PINWHEEL)),
        _ => 0,
    }
}
/// `group` and `also` of the toy with this number, known before there is one: choosing something in the drawer builds nothing.
pub fn groups(number: u8) -> Option<(u16, &'static [u16])> {
    use crate::art::*;
    const OF: [u16; 16] = [
        CASSETTE, GLOBE, PHONE, LYING, KEYS, CAPSULE, CAMERA, MUSICBOX, PINWHEEL, FLOPPY, CD, RINGS, SPRING, VIEWER,
        KALEIDO, TILT,
    ];
    let also: &[u16] = if number == self::CASSETTE { &[] } else { &[drawer::GROUP] };
    Some((*OF.get(number as usize)?, also))
}
/// `None`: it is not made yet, and does not lie in the drawer
pub fn toy(number: u8) -> Option<Box<dyn Toy>> {
    Some(match number {
        CASSETTE => Box::new(cassette::Cassette::new()),
        GLOBE => return globe::make(),
        PHONE => return phone::make(),
        LYING => return lying::make(),
        KEYS => return keys::make(),
        CAPSULE => return capsule::make(),
        CAMERA => return camera::make(),
        MUSICBOX => return musicbox::make(),
        PINWHEEL => return pinwheel::make(),
        FLOPPY => return floppy::make(),
        CD => return cd::make(),
        RINGS => return rings::make(),
        SPRING => return spring::make(),
        VIEWER => return viewer::make(),
        KALEIDO => return kaleido::make(),
        TILT => return tilt::make(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Keys};

    /// A toy that never comes to rest is drawn sixty times a second as long as it lies there.
    #[test]
    fn whatever_a_hand_did_every_toy_sleeps_again() {
        for number in CASSETTE..=TILT {
            let pokes = [
                (Keys::A, None),
                (Keys::X, None),
                (Keys::Y, None),
                (Keys::DOWN, None),
                (Keys(0), Some((160.0, 120.0))),
            ];
            for (keys, touch) in pokes {
                // through its finder the camera looks for as long as it is held there, and the service counts what it costs
                if [(CAMERA, Keys::Y), (LYING, Keys::A)].contains(&(number, keys)) {
                    continue;
                }
                let (mut toy, mut d, mut out, mut now) = (toy(number).unwrap(), Demo::new(), Vec::new(), 1000);
                d.state = crate::model::Playing::Paused;
                let (mut l, mut t) = (List::default(), Type::new());
                let mut go = |keys, touch, frames: u32| {
                    (0..frames).fold(0, |last, k| {
                        now += 17;
                        let m = Moment {
                            model: &d,
                            dt: 1.0 / 60.0,
                            time: now as f64 / 1000.0,
                            tilt: (0.0, 0.0),
                            depth: 0.0,
                        };
                        let i = Input { now, dt: 17, keys, touch, ..Input::default() };
                        let moves = toy.step(&m, &i, &mut out);
                        // some of it is only found out while it is drawn
                        if moves && k < 60 {
                            l.clear(Default::default());
                            toy.top(&m, &mut l, &mut t);
                            toy.bottom(&m, &mut l, &mut t);
                        }
                        if moves {
                            k
                        } else {
                            last
                        }
                    })
                };
                go(Keys(0), None, 700);
                go(keys, touch, 4);
                let last = go(Keys(0), None, 90 * 60);
                assert!(last < 80 * 60, "toy {number} still moves {} s after {keys:?} {touch:?}", last / 60);
            }
        }
    }
}
