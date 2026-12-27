// SPDX-License-Identifier: MIT
//! A thing between the drawer and the mat. The drawer brings its picture up into the hand; there the thing itself takes the place
//! of the picture, in the same pose, size and light. The hand turns it as it is played with and sets it down, while the mat comes
//! in below it. Back into the drawer it goes the same way.
use super::{has_pictures, uploads, Out, Page, Screens};
use crate::{
    scene::Moment,
    toy::{
        room::{self, smooth},
        Pass, Toy,
    },
    Input, Intent, Model,
};
use alloc::vec::Vec;
use ft_draw::{List, Rect, Type};

/// Seconds down to the mat and up from it: so long that a thing that turns over on the way is seen to turn
const SET: f32 = 0.3;
const TAKE: f32 = 0.26;
/// Parts of that time: the picture gives way to the thing, which waits for that in the hand, or there would be two of them to see;
/// the mat comes in from here on and so long, the thing touches it
const PICTURE: f32 = 0.2;
const MAT: (f32, f32) = (0.04, 0.5);
const TOUCHES: f32 = 0.88;

/// `t`: 0 in the hand, 1 on the mat
pub struct Carry {
    pub t: f32,
    /// It goes back, and nobody plays with it any more. `None`: it is the one that is out.
    pub gone: Option<Out>,
    /// The drawer was touched here before one saw it again
    early: Option<(f32, f32)>,
    /// What lies below the hand and over everything, and the thing: used again for every picture
    lists: [List; 2],
}
impl Carry {
    pub fn new(t: f32, gone: Option<Out>) -> Carry {
        Carry { t, gone, early: None, lists: Default::default() }
    }
    /// How far it still is from the drawer when it is this thing that goes back
    pub fn returns(&self, number: u8) -> f32 {
        self.gone.as_ref().filter(|o| o.number == number).map_or(0.0, |_| self.t)
    }
    /// How far the thing is from the hand to its place on the mat
    fn way(&self) -> f32 {
        smooth((self.t - PICTURE) / (1.0 - PICTURE))
    }
    fn mat(&self) -> f32 {
        smooth((self.t - MAT.0) / MAT.1)
    }
}
impl Screens {
    /// What is on its way back: its pictures are still needed.
    pub fn goes_back(&self) -> Option<&Out> {
        self.carry.as_ref()?.gone.as_ref()
    }
    /// It is where it goes to, now.
    pub(super) fn arrive(&mut self) {
        let Some(mut o) = self.carry.take().and_then(|c| c.gone) else { return };
        uploads(&mut *o.toy, 0, &mut self.late);
        self.drawer.lend(false);
    }
    /// One step down to the mat. What the finger does counts as soon as the thing is where one sees it, a button at once.
    pub(super) fn set_down(&mut self, w: &Moment, i: Input, out: &mut Vec<Intent>) -> Input {
        let (Some(c), [o]) = (&mut self.carry, &self.out[..]) else { return i };
        let ready = has_pictures(w.model, &*o.toy);
        self.drawer.lend(ready);
        if !ready {
            self.drawer.waits(w);
            return i;
        }
        let was = c.t;
        // after HOME or the lid the first picture takes no time, and the drawer has lent the thing out already: it is in the hand
        c.t = (c.t + w.dt / SET).max(0.001);
        let ends = c.t >= 1.0;
        let there = match (self.drawer.held(true), o.toy.hold(true)) {
            (Some(from), Some(to)) => from.covers(&to, c.way()),
            _ => true,
        };
        if was < TOUCHES && c.t >= TOUCHES {
            self.drawer.knock(w, &i, out, true);
        }
        if ends {
            self.carry = None;
        }
        Input { touch: i.touch.filter(|_| there), ..i }
    }
    /// One step up from the mat. Gives how much of the way is left.
    pub(super) fn take_up(&mut self, w: &Moment) -> f32 {
        let Some(c) = &mut self.carry else { return 0.0 };
        c.t -= w.dt / TAKE;
        let left = c.t;
        if left <= 0.0 || c.gone.as_ref().is_some_and(|o| !has_pictures(w.model, &*o.toy)) {
            self.arrive();
        }
        left.max(0.001)
    }
    /// The finger on the drawer while a thing comes back into it, `left` as above. A tap from before there was anything to see
    /// counts as soon as there is.
    pub(super) fn touch_drawer(&mut self, left: f32, touch: Option<(f32, f32)>) -> Option<(f32, f32)> {
        let Some(c) = &mut self.carry else { return touch };
        if left > 0.5 {
            c.early = touch.or(c.early);
            return None;
        }
        touch.or(c.early.take())
    }
    /// How much of the drawer the mat hides. More than 0: the thing itself is seen, on its way.
    pub(crate) fn hidden(&self, m: &dyn Model) -> f32 {
        if self.page != Page::Drawer {
            return 0.0;
        }
        let toy = self.carry.as_ref().and_then(|c| c.gone.as_ref()).or(self.out.first());
        match (&self.carry, toy) {
            (Some(c), Some(o)) if c.t > 0.0 && has_pictures(m, &*o.toy) => c.mat().max(0.001),
            _ => 0.0,
        }
    }
    /// Over the drawer, or alone when nothing is seen of that any more
    pub(crate) fn paint_carry(&mut self, w: &Moment, l: &mut List, t: &mut Type, lower: bool) {
        let Some(c) = &mut self.carry else { return };
        let (seen, k) = (c.mat(), c.way());
        let Some(o) = c.gone.as_mut().or(self.out.first_mut()) else { return };
        let toy: &mut dyn Toy = &mut *o.toy;
        let (Some(from), Some(_)) = (self.drawer.held(lower), toy.hold(lower)) else { return };
        let [mat, thing] = &mut c.lists;
        mat.clear(room::GROUND);
        thing.clear(room::GROUND);
        toy.passes(w, Pass { from, lower, there: k, mat }, thing, t);
        if seen >= 1.0 {
            l.clear(room::GROUND);
        } else {
            // The mat may end before the screen does. There its colour alone hides the drawer, so it comes a little earlier.
            let ground = room::GROUND.fade(seen * (2.0 - seen));
            l.rect(Rect::new(0.0, 0.0, if lower { 320.0 } else { 400.0 }, 240.0), ground, 0.0);
        }
        l.lay(mat, seen);
        l.lay(thing, 1.0);
        if lower {
            mat.clear(room::GROUND);
            toy.bar(w, mat, t);
            l.lay(mat, seen);
        }
        let picture = 1.0 - c.t / PICTURE;
        if picture > 0.0 {
            self.drawer.picture(w, l, t, lower, picture);
        }
    }
}
