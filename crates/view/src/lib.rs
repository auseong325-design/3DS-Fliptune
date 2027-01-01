// SPDX-License-Identifier: MIT
//! What is seen and touched. Asks a `Model`, draws lists of triangles, turns fingers and buttons into `Intent`s.
//! Knows no files, no sound, no threads. When nothing on a screen has changed nothing is drawn, and the console rests.
//!
//! Themes share the controls in `skin` and the page layouts in `screens`.
#![cfg_attr(not(test), no_std)]
extern crate alloc;
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_base::spent::{self, Part};
use ft_draw::{Align, Font, List, Need, Rect, Rgba, Type, Upload};

pub mod art;
pub mod build;
pub mod cdg;
pub mod demo;
mod encore;
mod idle;
mod mat;
pub mod input;
pub mod instrument;
pub mod keys;
pub mod kit;
pub mod model;
mod paint;
mod place;
pub mod plain;
mod pocket;
pub mod scene;
pub mod screens;
pub mod sheets;
pub mod skin;
pub mod stuck;
#[cfg(test)]
mod tests;
pub mod themes;
pub mod toy;
pub mod words;
pub mod work;

pub use input::{Input, Keys};
pub use model::{Intent, Model, Now, Setting, Shelf};
pub use place::follow_lists;

use idle::{Guard, Times};
use kit::Print;
use scene::{opening::Opening, saver::Kind, Moment};
use screens::{Above, Screens};
use skin::{Page, Theme};

/// Seconds: one page over another, one theme over another; milliseconds: the bar of the volume, a line that says something
const PAGE: f32 = 0.18;
const THEME: f32 = 0.25;
const VOLUME: u32 = 1200;
const NOTE: u32 = 2800;
/// Covers that can be seen at once
const IN_SIGHT: usize = 24;
/// Corners in a picture that may still be laid under another
const MANY: usize = 16_000;
/// A line of the song comes in, seconds
const LINE: f32 = 0.2;

/// A picture that gives way to the new one
struct Old {
    /// Until its first turn the old picture stays on the glass. Replaced on another change, dropped at
    /// the end of the fade, on a redraw or when the letter atlas reuses a cell.
    list: Option<List>,
    /// How much of the new one is to be seen, and how long all of it takes
    t: f32,
    seconds: f32,
}
/// One screen
#[derive(Default)]
struct Glass {
    /// What was drawn last, as one number; `None`: nothing yet
    shown: Option<Print>,
    /// For so many seconds the picture stays as it is; 0: draw in any case, something moves in it.
    wait: f32,
    /// Which page or thing it was
    face: u32,
    old: Option<Old>,
}
/// One frame, ready for the renderer.
pub struct View {
    pub top: List,
    pub bottom: List,
    pub letters: Type,
    screens: Screens,
    make: fn(i32) -> Box<dyn Theme>,
    number: i32,
    /// The next theme, until its pictures are in memory
    next: Option<Box<dyn Theme>>,
    glass: [Glass; 2],
    /// The new picture while it is laid over the old one
    page: List,
    opening: Option<Opening>,
    credits: Option<encore::Room>,
    began: bool,
    time: f64,
    /// The screens are off; milliseconds since anybody touched anything
    dark: bool,
    /// The next frame follows HOME or a closed lid.
    interrupted: bool,
    idle: u32,
    pocket: pocket::Pocket,
    /// The saver that is up, and whether the pictures of the savers are wanted
    guard: Option<Guard>,
    savers: bool,
    model: Print,
    tongue: usize,
    /// Position of the volume slider; milliseconds for which its bar is still shown
    loud: (Option<u8>, u32),
    note: Option<(String, u32)>,
    /// It says this for as long as it is so.
    stays: Option<model::Note>,
    line: (Option<usize>, f32),
    covers: Vec<u32>,
    lifted: Option<u32>,
    /// What is known of the covers in sight, and seconds in which a new one still comes in
    arrived: (Print, f32),
    place: place::Place,
    /// New contents of the pictures of the drawer and of its pages
    uploads: Vec<Upload>,
    /// So many rows of the lists have their letters ready (`Screens::ready`).
    ahead: u32,
    rest: u32,
}
/// Which screens have to be drawn again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fresh {
    pub top: bool,
    pub bottom: bool,
}
impl View {
    /// `fonts`: contents of the font files, in the order of `ft_draw::Font`.
    pub fn new(fonts: Vec<Vec<u8>>) -> ft_base::Res<View> {
        View::with(fonts, skin::theme)
    }
    /// With other themes, for tests
    pub fn with(fonts: Vec<Vec<u8>>, make: fn(i32) -> Box<dyn Theme>) -> ft_base::Res<View> {
        let mut letters = Type::new();
        for (f, data) in [Font::Small, Font::Body, Font::Bold, Font::Title, Font::Pen].into_iter().zip(fonts) {
            letters.add(f, data)?;
        }
        Ok(View {
            top: List::default(),
            bottom: List::default(),
            letters,
            screens: Screens::new(make(0)),
            make,
            number: 0,
            next: None,
            glass: Default::default(),
            page: List::default(),
            opening: None,
            credits: None,
            began: false,
            time: 0.0,
            dark: false,
            interrupted: false,
            pocket: Default::default(),
            idle: 0,
            guard: None,
            savers: false,
            model: Print::default(),
            tongue: 0,
            loud: (None, 0),
            note: None,
            stays: None,
            line: (None, 1.0),
            covers: Vec::new(),
            lifted: None,
            arrived: Default::default(),
            place: Default::default(),
            uploads: Vec::new(),
            ahead: 0,
            rest: 0,
        })
    }
    /// For made-up hands that know the places of `skin::at`: left and right edge added up of the field in which the thing there has
    /// changed sides, because the words are read from the right
    pub fn turned_at(&self, m: &dyn Model, at: (f32, f32)) -> Option<f32> {
        self.screens.turned_at(m, &self.letters, at)
    }
    /// What the drawer holds besides the toys: its pages by number, and the drawer itself. Before `restore`.
    pub fn furnish(&mut self, pages: screens::Pages, drawer: Option<Box<dyn toy::Chest>>) {
        self.screens.pages = pages;
        if let Some(d) = drawer {
            self.screens.drawer = d;
        }
    }
    /// Once for every picture (60 a second while something moves): takes the input, moves everything on, and makes new lists
    /// for the screens that need it. Wishes are added to `out`.
    pub fn frame(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) -> Fresh {
        // A long time away is neither idle time nor time for which a button was held.
        let fresh = if core::mem::take(&mut self.interrupted) {
            self.live(m, &Input { dt: 0, ..*i }, out)
        } else {
            self.live(m, i, out)
        };
        if !self.screens.hand.is_settled() {
            self.rest = 0;
        }
        self.rest = self.rest.min(self.pocket.rest());
        fresh
    }
    fn live(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) -> Fresh {
        if !self.began {
            self.begin(m, out);
        }
        // After a long rest nothing was moving: what begins now begins with a small step, however long ago the last frame was.
        let step = if self.rest > 100 { 16 } else { i.dt.min(100) };
        let deaf = self.screens.hand.is_deaf();
        self.screens.hand.step(&Input { dt: step, ..*i });
        if let Some(f) = self.in_pocket(m, i, out) {
            return f;
        }
        let times = Times::of(m);
        if !self.wake(m, i, &times, out) {
            return Fresh::default();
        }
        // The drawer and the lists read raw input. Hide both the press consumed by wake and its release.
        let i = &if deaf || self.screens.hand.is_deaf() {
            Input { now: i.now, dt: i.dt, depth: i.depth, ..Input::default() }
        } else {
            *i
        };
        let dt = step as f32 / 1000.0;
        self.time += dt as f64;
        let w = Moment {
            model: m,
            dt,
            time: self.time,
            tilt: if m.setting(Setting::Tilt) > 0 { i.tilt } else { (0.0, 0.0) },
            depth: i.depth.clamp(0.0, 1.0) * m.setting(Setting::Depth).clamp(0, 4) as f32 / 4.0,
        };
        // a saver has the screens for itself: its lists are not those of the pages
        if self.guard.is_none() {
            spent::on(Part::Theme, || self.theme(m));
        }
        let group = self.screens.theme.group();
        let ready = m.ready(group) && art::records::bundle(group).is_none_or(|extra| m.ready(extra));
        let fading = self.savers && self.glass.iter().any(|g| g.old.is_some());
        self.savers = self.guard.is_some() || self.screens.savers() || times.near(self.idle) || fading;
        if self.opening.is_some() {
            return self.open(&w, i, ready, out);
        }
        if self.in_credits() && m.credits().playing.is_some() {
            return self.room(&w, i, out);
        }
        if self.credits.take().is_some() {
            self.screens.hand.ignore(i.now);
            self.redraw();
        }
        if !ready && self.glass[0].shown.is_none() {
            // nothing to draw with yet
            self.rest = 0;
            return Fresh::default();
        }
        if self.idle >= times.saver {
            if let Some(f) = self.guarded(&w, i.dt, &times, out) {
                return f;
            }
        }
        let f = self.pages(&w, i, out);
        self.rest = self.rest.min(times.rest(self.idle));
        f
    }
    /// The first frame knows the model for the first time.
    fn begin(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        self.began = true;
        let opening = m.setting(Setting::Opening);
        self.opening = (opening > 0).then(|| Opening::new("", opening == 2));
        self.number = m.setting(Setting::Theme);
        self.screens.theme = (self.make)(self.number);
        self.loud.0 = Some(m.status().loud);
        self.tongue = Screens::tongue(m);
        self.screens.keyboard.begin(self.tongue);
        if !self.screens.keyboard.text.is_empty() {
            out.push(Intent::Search(self.screens.keyboard.text.clone()));
        }
    }
    /// False while the screens are off. The first touch only switches them on.
    fn wake(&mut self, m: &dyn Model, i: &Input, times: &Times, out: &mut Vec<Intent>) -> bool {
        // somebody reads or watches without touching anything
        let busy = self.opening.is_some() || self.credits.is_some() || self.screens.awake();
        self.idle = if i.any() || busy { 0 } else { self.idle.saturating_add(i.dt) };
        let late = times.saver != u32::MAX && m.setting(Setting::Dim) > 0 && self.guard.is_none();
        let late = late && self.idle >= times.saver.saturating_add(idle::WAIT);
        let skip = self.guard.is_some() && i.keys.has(Keys::START);
        let off = core::mem::take(&mut self.screens.dark) || self.idle >= times.dark || late || skip;
        if self.dark && i.any() && !self.screens.hand.is_deaf() {
            self.dark = false;
            self.screens.hand.ignore(i.now);
            self.again();
        } else if self.guard.is_some() && i.any() && !skip {
            self.leave_saver(m, i, out);
        } else if off && !self.dark {
            self.dark = true;
            self.guard = None;
            self.screens.speak(m, out);
            // the button that switched them off is still down
            if i.any() {
                self.screens.hand.ignore(i.now);
            }
        }
        self.rest = u32::MAX;
        !self.dark
    }
    /// The saver on the upper screen. `None`: its pictures are not there yet, the pages stay.
    fn guarded(&mut self, w: &Moment, ms: u32, times: &Times, out: &mut Vec<Intent>) -> Option<Fresh> {
        let m = w.model;
        let kind = Kind::of(m.setting(Setting::Saver))?;
        if self.guard.is_none() {
            if !kind.ready(m) {
                return None;
            }
            let old = [&mut self.top, &mut self.bottom].map(core::mem::take);
            self.guard = Some(Guard::new(kind, old));
        }
        let g = self.guard.as_mut()?;
        if kind != g.kind() && kind.ready(m) {
            g.switch(kind);
        }
        let fresh = g.step(w, ms, out);
        if fresh != Fresh::default() {
            self.letters.begin();
        }
        let words = Screens::words(m);
        if fresh.top {
            g.top(w, &*self.screens.theme, words, &mut self.top, &mut self.letters);
        }
        if fresh.bottom {
            g.bottom(words, &mut self.bottom, &mut self.letters);
        }
        self.rest = g.rest().min(times.rest(self.idle));
        Some(fresh)
    }
    /// A touch brings back what was there and does nothing else; only X switches the saver off for good.
    fn leave_saver(&mut self, m: &dyn Model, i: &Input, out: &mut Vec<Intent>) {
        self.guard = None;
        self.screens.hand.ignore(i.now);
        self.loud.0 = Some(m.status().loud);
        self.again();
        for g in &mut self.glass {
            g.old = Some(Old { list: None, t: 0.0, seconds: PAGE });
        }
        if i.keys.has(Keys::X) {
            out.push(Intent::Set(Setting::Saver, 0));
            self.note = Some((Screens::words(m).saver_off.into(), NOTE));
        }
    }
    /// Another theme was chosen: it is made at once and shown as soon as its pictures are there.
    fn theme(&mut self, m: &dyn Model) {
        let number = m.setting(Setting::Theme);
        if number != self.number {
            self.number = number;
            self.next = Some((self.make)(number)).filter(|t| t.group() != self.screens.theme.group());
        }
        if self
            .next
            .as_ref()
            .is_some_and(|t| m.ready(t.group()) && art::records::bundle(t.group()).is_none_or(|g| m.ready(g)))
        {
            if let Some(t) = self.next.take() {
                self.screens.theme = t;
                self.screens.refresh(m);
                self.keep(0, THEME);
                self.keep(1, THEME);
            }
        }
    }
    /// The picture of this screen stays for a moment under the new one. When that was changing over itself, all of it does.
    fn keep(&mut self, screen: usize, seconds: f32) {
        let list = if screen == 0 { &mut self.top } else { &mut self.bottom };
        let glass = &mut self.glass[screen];
        if glass.shown.is_some() && list.verts.len() < MANY {
            glass.old = Some(Old { list: None, t: 0.0, seconds });
        }
        glass.wait = 0.0;
    }
    fn open(&mut self, w: &Moment, i: &Input, ready: bool, out: &mut Vec<Intent>) -> Fresh {
        let Some(mut o) = self.opening.take() else { return Fresh::default() };
        let still = Input { now: i.now, dt: i.dt, depth: i.depth, ..Input::default() };
        if i.any() {
            self.screens.hand.ignore(i.now);
        }
        // it begins with its own pictures, and before the first screen comes up it waits for the pictures of that
        let through = o.through();
        let waits = if through > 0.0 { !ready } else { !o.begun() && !w.model.ready(art::FACE) && !i.any() };
        if !waits && !o.step(w.dt, i.any()) {
            self.again();
            return self.pages(w, &still, out);
        }
        // no music over the listener's own: the player may begin with the last song by itself
        let alone = !matches!(w.model.now().state, model::Playing::Loading | model::Playing::Yes);
        out.extend(o.sound().filter(|_| alone).map(|s| Intent::Sound(s, 1.0, 0.0, 1.0)));
        // while it waits there is one black picture, and one more when the app comes back from the HOME menu
        let fresh = !waits || self.glass[0].shown.is_none();
        if waits && fresh {
            self.letters.begin();
            [&mut self.top, &mut self.bottom].into_iter().for_each(|l| l.clear(Rgba::BLACK));
            self.glass.iter_mut().for_each(|g| g.shown = Some(Print::default()));
        } else if fresh {
            if o.through() > 0.0 && ready {
                self.again();
                self.pages(w, &still, out);
            } else {
                self.letters.begin();
            }
            o.draw(w.depth, &mut self.top, &mut self.bottom, &mut self.letters);
        }
        self.opening = Some(o);
        self.rest = 0;
        Fresh { top: fresh, bottom: fresh }
    }
    fn pages(&mut self, w: &Moment, i: &Input, out: &mut Vec<Intent>) -> Fresh {
        let m = w.model;
        let model = print(m);
        let changed = model != self.model || self.glass[1].shown.is_none();
        self.model = model;
        let tongue = Screens::tongue(m);
        if self.tongue != tongue {
            self.tongue = tongue;
            self.screens.keyboard.speak(tongue);
        }
        if changed {
            self.place.find(&mut self.screens, m);
        }
        let mut moved = spent::on(Part::Moves, || self.screens.step(w, &self.letters, i, changed, out));
        self.screens.speak(m, out);
        let (volume, note, line) = self.passing(w, i.dt);
        moved.top |= volume | line | self.arriving(w);
        moved.bottom |= note;

        let now = self.screens.now(m);
        let status = m.status();
        let mut top = model;
        top.n(status.battery as u32 | (status.charging as u32) << 8 | (status.plug as u32) << 9);
        top.n(status.date.hour as u32 * 60 + status.date.min as u32).n((w.depth * 24.0) as u32);
        if self.screens.page == Page::Lyrics {
            if let Some(g) = m.graphics() {
                top.n(g.position(m.now().ms) as u32);
            }
        }
        top.n(now.ms / 1000).n(self.number as u32).n((self.loud.1 > 0) as u32);
        top.n(self.screens.found.chosen).n(self.screens.roll().chosen).n(self.screens.furnished(m) as u32);
        // the same row in another list is another record
        top.n(sheets::shelf_kind(self.screens.shelf) as u32).n(place::inner(self.screens.shelf));
        if self.screens.page == Page::Wheel {
            self.screens.wheel.print(&mut top);
        }
        let mut bottom = model;
        if self.screens.theme.group() == art::TUBE && self.screens.page == Page::Play {
            bottom.n(status.loud as u32);
        }
        bottom.n(now.ms / 1000).n(self.number as u32).n(self.note.is_some() as u32);
        bottom.n(self.screens.furnished(m) as u32);
        self.screens.print(&mut bottom);

        let faces = self.faces(m);
        if changed {
            self.ahead = 0;
        }
        let painted = self.glass.iter().all(|g| g.shown.is_some());
        let mut fresh = [moved.top, moved.bottom];
        for (s, print) in [top, bottom].into_iter().enumerate() {
            if self.glass[s].face != faces[s] {
                self.glass[s].face = faces[s];
                if w.still() {
                    (self.glass[s].old, self.glass[s].wait) = (None, 0.0);
                } else {
                    self.keep(s, PAGE);
                }
            }
            let g = &mut self.glass[s];
            g.wait -= w.dt;
            fresh[s] |= g.wait <= 0.0 || g.shown != Some(print);
            g.shown = Some(print);
        }
        // Two changing pages share the turns. A negative wait keeps the elapsed time for the
        // other screen and makes it due even when its print will be unchanged. Start below.
        // The first part of a flight is still the drawer's pose. Make the geometry and
        // lighting of one view at a time before the toy leaves the hand. On arrival both
        // screens show the final pose. They move together again while playing.
        let flying = self.screens.page == Page::Drawer
            && (self.screens.carry.is_some() || self.screens.out.last().is_some_and(|o| o.toy.turning_page()));
        let turning = self.screens.above() != Above::Toy
            && (changed && self.screens.lists() || self.glass.iter().any(|g| g.old.is_some()));
        if painted && fresh == [true; 2] && !w.still() && (flying || turning) {
            let later = usize::from(self.glass[0].wait < self.glass[1].wait);
            // The lower screen must follow the pen even when the upper one is due too.
            if later == 0 || i.touch.is_none() {
                fresh[later] = false;
                let wait = &mut self.glass[later].wait;
                *wait = wait.min(-w.dt);
            }
        }
        if fresh[0] || fresh[1] {
            self.letters.begin();
        }
        for s in (0..2).filter(|&s| fresh[s]) {
            let wait = self.draw(s, w);
            self.glass[s].wait = if self.glass[s].old.is_some() { 0.0 } else { wait };
        }
        // `lost` speaks of the last picture that was made: with nothing new it would have both made again and again
        if fresh != [false; 2] && self.letters.lost() {
            // Letters of a picture that stood still or was fading out may have given way to others: it is made again, and what
            // was fading is gone.
            for s in 0..2 {
                if self.glass[s].old.take().is_some() || !fresh[s] {
                    self.glass[s].wait = self.draw(s, w);
                    fresh[s] = true;
                }
            }
        }
        // On Lagoon's first lower turn the old upper picture still stands. Its replacement
        // has an artist in title letters and an album in body letters (Pool::names).
        if !fresh[0]
            && fresh[1]
            && self.glass[0].old.as_ref().is_some_and(|o| o.seconds == THEME && o.list.is_none())
            && self.screens.theme.group() == art::LAGOON
            && now.state != model::Playing::Nothing
            && !Screens::large(m)
        {
            self.letters.prepare(8, |t| {
                for (font, name) in [(Font::Title, now.artist), (Font::Body, now.album_name)] {
                    for c in name.chars().take(24) {
                        if !t.prepare_letter(font, c) {
                            return;
                        }
                    }
                }
            });
        }
        let settled = self.glass.iter().all(|g| g.old.is_none());
        spent::on(Part::Paints, || self.screens.uploads(m, settled, &mut self.uploads));
        if fresh != [false; 2] {
            self.lifted = self.screens.covers(m, &mut self.covers);
            self.place.keep(&self.screens, m);
        }
        let moving = fresh != [false; 2] || i.any();
        self.rest = if moving { 0 } else { self.quiet(m, &status) };
        if settled && self.screens.hides_rows() && self.ahead < screens::AHEAD {
            self.look_ahead(w);
        }
        Fresh { top: fresh[0], bottom: fresh[1] }
    }
    /// While playing, prepare the library a few letters at a time. Use the same
    /// letter pages as the visible rows: eviction, font changes and redraws still apply.
    fn look_ahead(&mut self, w: &Moment) {
        let lost = self.letters.lost();
        self.page.clear(Rgba::BLACK);
        let ready = self.letters.prepare(6, |t| self.screens.ready(w, &mut self.page, t, self.ahead));
        self.ahead += u32::from(ready);
        self.rest = self.rest.min(16);
        if self.letters.lost() && !lost {
            // there is no room for that many: what is seen may have lost some of its own
            self.redraw();
            self.ahead = screens::AHEAD;
        }
    }
    /// What a screen shows, so that one thing gives way to another softly and not at once
    fn faces(&self, m: &dyn Model) -> [u32; 2] {
        let s = &self.screens;
        let ready = s.furnished(m) as u32;
        // what is taken out takes the place of its picture, which has come up into the hand
        let out = s.seen_out(m).filter(|_| s.page == Page::Drawer);
        // and what the hand has set down has done so already
        let out = out.filter(|&level| !s.out[level].carried);
        let out = out.map_or(0, |level| (level as u32 + 1) << 8 | s.out[level].number as u32);
        let mut p = Print::default();
        p.n(s.page as u32);
        match s.page {
            Page::Shelf => {
                let shelf = s.shelf;
                p.n(sheets::shelf_kind(shelf) as u32 | (s.dial.is_some() as u32) << 8);
                if let Shelf::Artist(i) | Shelf::Genre(i) | Shelf::Folder(i) | Shelf::List(i) = shelf {
                    p.n(i + 1);
                }
            }
            Page::Search => {
                p.n(s.typing as u32);
            }
            Page::Settings => {
                p.n(s.part as u32);
            }
            Page::Drawer => {
                p.n(ready).n(out);
            }
            _ => {}
        }
        let above = match s.above() {
            Above::Toy => Above::Drawer,
            a => a,
        };
        let saver = s.saver.as_ref().map_or(0, |s| s.kind() as u32 + 1);
        let level = if s.page == Page::Wheel { s.wheel.face() << 20 } else { 0 };
        [above as u32 + 16 * ready * (above == Above::Drawer) as u32 + 32 * saver + (out << 12) + level, p.0]
    }
    fn draw(&mut self, screen: usize, w: &Moment) -> f32 {
        spent::on([Part::Upper, Part::Lower][screen], || self.draw_on(screen, w))
    }
    fn draw_on(&mut self, screen: usize, w: &Moment) -> f32 {
        let list = if screen == 0 { &mut self.top } else { &mut self.bottom };
        let elapsed = -self.glass[screen].wait;
        let old = &mut self.glass[screen].old;
        let to = if old.is_some() { &mut self.page } else { &mut *list };
        to.clear(Rgba::BLACK);
        let wait = if screen == 0 {
            self.screens.louder = self.loud.1 > 0;
            let wait = self.screens.paint_top(w, to, &mut self.letters, self.line.1);
            if !to.wide {
                self.letters.close_book();
            }
            if self.loud.1 > 0 {
                let t = (self.loud.1 as f32 / 150.0).min(1.0);
                if self.screens.above() == Above::Cover {
                    mat::volume(to, self.screens.theme.group(), w.model.status().loud, t);
                } else {
                    skin::volume(to, self.screens.theme.dress(), self.screens.corner.1, w.model.status().loud, t);
                }
            }
            wait
        } else {
            let note = self.note.as_ref().map(|(text, ms)| {
                (text.as_str(), (*ms as f32 / 150.0).min((NOTE - ms) as f32 / 150.0).clamp(0.0, 1.0))
            });
            self.screens.paint_bottom(w, to, &mut self.letters, note)
        };
        if let Some(o) = old {
            // The first turn still shows the previous picture. Start the fast part of
            // the fade with one step even if this screen waited for the other one.
            let step = if o.list.is_none() { w.dt } else { elapsed.max(w.dt) };
            o.t += step / o.seconds;
            if o.t >= 1.0 {
                *old = None;
                core::mem::swap(list, &mut self.page);
            } else {
                let previous = o.list.get_or_insert_with(|| core::mem::take(list));
                list.clear(previous.ground);
                list.lay(previous, 1.0);
                let t = kit::ease(o.t);
                // the mat of a toy may end before the screen does: its colour comes in there too
                if self.page.ground != Rgba::BLACK {
                    let wide = if screen == 0 { 400.0 } else { 320.0 };
                    list.rect(Rect::new(0.0, 0.0, wide, 240.0), self.page.ground.fade(t), 0.0);
                }
                list.lay(&self.page, t);
            }
        }
        wait
    }
    /// Things that come and go by themselves: the bar of the volume, a line that says something, a line of the song.
    fn passing(&mut self, w: &Moment, ms: u32) -> (bool, bool, bool) {
        let m = w.model;
        let loud = m.status().loud;
        let turned = self.loud.0.replace(loud) != Some(loud);
        let was = self.loud.1;
        self.loud.1 = if turned { VOLUME } else { was.saturating_sub(ms) };
        // it is drawn when it changes and while it fades
        let volume = turned || was > 0 && self.loud.1 < 150;

        let mut said = false;
        let rings = m.ringing().map(model::Note::Rings);
        let stays = rings.or_else(|| m.way().map(|(part, to)| model::Note::Way(part, to)));
        if self.stays != stays {
            let old = self.note.take();
            self.note = match &stays {
                Some(n) => {
                    // the same line with another number does not come up again
                    let on = matches!((n, &self.stays), (model::Note::Way(..), Some(model::Note::Way(..))));
                    Some((Screens::words(m).note(n), old.filter(|_| on).map_or(NOTE, |(_, left)| left)))
                }
                None => old.map(|(text, left)| (text, left.min(150))),
            };
            (self.stays, said) = (stays, true);
        }
        if let Some((_, left)) = &mut self.note {
            let before = *left;
            *left = left.saturating_sub(ms).max(if self.stays.is_some() { NOTE / 2 } else { 0 });
            said |= NOTE - *left < 170 || *left < 150 && before > 0;
            if *left == 0 {
                self.note = None;
            }
        }
        if self.note.is_none() {
            if let Some(n) = m.note() {
                self.note = Some((Screens::words(m).note(&n), NOTE));
                said = true;
            }
        }
        let mut line = false;
        if self.screens.page == Page::Lyrics {
            let sung = Screens::sung(m);
            if sung != self.line.0 {
                self.line = (sung, 0.0);
            }
            line = kit::toward(&mut self.line.1, 1.0, w.dt, LINE);
        }
        (volume, said, line)
    }
    /// A cover in sight has come from the card: it needs a moment to come in.
    fn arriving(&mut self, w: &Moment) -> bool {
        let mut p = Print::default();
        for &a in self.covers.iter().take(IN_SIGHT) {
            p.n(match w.model.album(a).map(|a| a.cover) {
                Some(model::Cover::Here(t)) => t.0 as u32,
                Some(model::Cover::Coming(c)) => 0x10000 + c.is_some() as u32,
                _ => 0,
            });
        }
        let (known, left) = &mut self.arrived;
        *left = if *known == p { (*left - w.dt).max(0.0) } else { 0.2 };
        *known = p;
        *left > 0.0
    }
    /// Milliseconds until the clock, the time of the song or something that waits goes on
    fn quiet(&self, m: &dyn Model, status: &model::Status) -> u32 {
        let mut rest = 60_000 - (status.date.sec as u32 * 1000).min(59_000);
        let now = m.now();
        if now.state == model::Playing::Yes {
            rest = rest.min(1000 - now.ms % 1000);
            if self.screens.page == Page::Lyrics {
                if let Some(g) = m.graphics() {
                    rest = rest.min(g.rest(now.ms));
                }
                let next = m.lyrics().and_then(|l| l.iter().filter_map(|l| l.ms).find(|&t| t > now.ms));
                rest = rest.min(next.map_or(u32::MAX, |t| t - now.ms));
            }
        }
        rest = rest.min(self.screens.saver.as_ref().map_or(u32::MAX, |s| s.rest()));
        if self.loud.1 > 0 {
            rest = rest.min(self.loud.1.saturating_sub(149));
        }
        if let Some((_, ms)) = self.note.as_ref().filter(|_| self.stays.is_none()) {
            rest = rest.min(ms.saturating_sub(149));
        }
        // a silence in the middle of a song looks like nothing new, but the picture of the sound goes on
        if self.screens.above() == Above::Spectrum && now.state == model::Playing::Yes {
            return 0;
        }
        // long names that run
        let wait = self.glass[0].wait.min(self.glass[1].wait);
        rest.min(kit::rest(wait)).min(self.screens.rest())
    }
    pub fn in_credits(&self) -> bool {
        self.screens.page == Page::Settings && self.screens.part == 1
    }
    pub fn page(&self) -> Page {
        self.screens.page
    }
    /// The page of the drawer that lies open, by its number
    pub fn toy(&self) -> Option<u8> {
        self.screens.out.last().filter(|_| self.page() == Page::Drawer).map(|o| o.number)
    }
    /// Letters that the renderer does not have yet, and what pages of the drawer have painted. Covers come from the shell.
    pub fn uploads(&mut self) -> Vec<Upload> {
        let mut all = core::mem::take(&mut self.uploads);
        all.append(&mut self.letters.uploads());
        all
    }
    /// Groups of assets that have to be in memory, the most important first. The shell loads them and tells the model. The
    /// number: so many are for what the screens show now. The others can wait for the library, and the last one is a guess.
    pub fn groups(&self) -> (Vec<u16>, usize) {
        let mut g = Vec::with_capacity(8);
        if self.credits.is_some() {
            g.push(art::ENCORE);
            // Leave the current theme resident for the return to Settings.
            g.push(self.screens.theme.group());
            return (g, 2);
        }
        if self.opening.is_some() || !self.began {
            g.push(art::FACE);
        }
        if let Some(t) = &self.next {
            g.push(t.group());
            g.extend(art::records::bundle(t.group()));
        }
        g.extend([self.screens.theme.group(), art::CRATES]);
        g.extend(art::records::bundle(self.screens.theme.group()));
        for o in self.screens.out.iter().rev().chain(self.screens.goes_back()) {
            g.push(o.toy.group());
            g.extend_from_slice(o.toy.also());
        }
        if self.savers {
            g.push(art::SAVERS);
        }
        if self.screens.prints() {
            g.push(art::THUMBS);
        }
        if self.screens.page == Page::Drawer {
            g.push(self.screens.drawer.group());
        }
        let shown = g.len();
        g.push(self.screens.drawer.group());
        self.screens.drawer.soon(&mut g);
        let (mut n, mut now) = (0, shown);
        while n < g.len() {
            if g[..n].contains(&g[n]) {
                g.remove(n);
                now -= (n < now) as usize;
            } else {
                n += 1;
            }
        }
        (g, now)
    }
    /// Albums whose small covers are wanted, the most urgent first (what is seen, then where the flipping goes).
    pub fn covers(&self, out: &mut Vec<u32>) {
        out.extend_from_slice(&self.covers);
    }
    /// Track for which we may want a different jacket, after scrolling settles.
    pub fn lifted(&self) -> Option<u32> {
        self.lifted
    }
    /// False while the screens are switched off (START, or nobody touched anything for a while).
    pub fn lights(&self) -> bool {
        !self.dark || self.pocket.shows()
    }
    /// The lid has its own button path, but the pocket lock covers it too.
    pub fn locked(&self) -> bool {
        self.pocket.locked()
    }
    /// False while a saver is up: the lower screen is black and its light can go out.
    pub fn lower(&self) -> bool {
        !self.dark && !self.guard.as_ref().is_some_and(|g| g.is_below_out())
    }
    /// A font that comes after the first picture: until then its letters are taken from `Font::Body`.
    pub fn font(&mut self, f: Font, data: Vec<u8>) -> ft_base::Res<()> {
        self.letters.add(f, data)?;
        self.redraw(); // the picture chip gets all letters anew
        Ok(())
    }
    /// The head of its second file
    pub fn more(&mut self, f: Font, head: &[u8]) -> ft_base::Res<()> {
        self.letters.add_more(f, head)?;
        self.redraw();
        Ok(())
    }
    /// Letters that the screens lack, to be read from the second files
    pub fn missing(&self) -> Vec<Need> {
        self.letters.wants()
    }
    pub fn found(&mut self, n: Need, letters: Vec<u8>) {
        self.letters.give(n, letters);
        self.redraw();
    }
    /// The card is back: letters that could not be read are asked for again.
    pub fn retry(&mut self) {
        if self.letters.retry() {
            self.redraw();
        }
    }
    /// The lid was closed. `hand_in` follows.
    pub fn lid_shut(&mut self) {
        self.screens.lid_shut();
    }
    /// The lid was closed, HOME was pressed or the app ends: open pages hand in what is not on the card yet.
    pub fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.interrupted = true;
        self.pocket.interrupt();
        self.screens.hand_in(out);
    }
    /// A page has something that is not on the card yet.
    pub fn unsaved(&self) -> bool {
        self.screens.unsaved()
    }
    /// Somebody is there: the app comes back from the HOME menu, the lid was opened. The screens are lit, and both have to
    /// be made again. In a pocket the player only says that it is locked.
    pub fn again(&mut self) {
        self.pocket.glimpse();
        (self.dark, self.idle, self.guard) = (self.pocket.locked(), 0, None);
        self.letters.retry();
        self.redraw();
    }
    /// The picture chip has stopped for good: what is left to say, in letters only, for both screens. They are painted by hand.
    pub fn stopped(&mut self, m: &dyn Model) -> (List, List) {
        let [what, help, why] = Screens::words(m).stopped;
        self.letters.begin();
        let mut say = |f, wide, lines: [(f32, &str); 2]| {
            let mut l = List::default();
            for (y, line) in lines {
                self.letters.draw_in(&mut l, f, Rect::new(0.0, y, wide, 20.0), Align::Middle, Rgba::WHITE, line);
            }
            l
        };
        let top = say(Font::Title, 400.0, [(98.0, what), (124.0, help)]);
        (top, say(Font::Body, 320.0, [(104.0, why), (122.0, words::LOG)]))
    }
    fn redraw(&mut self) {
        self.glass.iter_mut().for_each(|g| *g = Glass { face: g.face, ..Glass::default() });
        if let Some(g) = &mut self.guard {
            g.again();
        }
    }
    /// Milliseconds until something changes by itself (clock, progress line). The app may sleep that long.
    pub fn rest(&self) -> u32 {
        self.rest
    }
    /// Where the owner is, to come back to after a restart: screen, row, letters typed.
    pub fn save(&self) -> Vec<u8> {
        self.place.save(&self.screens)
    }
    pub fn restore(&mut self, data: &[u8]) {
        _ = self.place.restore(&mut self.screens, data);
    }
    /// The library was built anew, and the model already answers with it: `to` gives the new number of a song, an album, an
    /// artist, a folder or a list, `None` for what is gone. Every list stays where it is: the same thing in front, the same row.
    pub fn moved(&mut self, to: &dyn Fn(model::Kind) -> Option<model::Kind>) {
        self.place.moved(&mut self.screens, to);
    }
}
/// Everything of the model that is seen somewhere and does not change with every moment
fn print(m: &dyn Model) -> Print {
    let (now, s) = (m.now(), m.status());
    let mut p = Print::default();
    p.n(m.stamp()).n(now.state as u32).n(now.id).n(now.album.unwrap_or(u32::MAX)).n(now.len_ms);
    p.n(now.starred as u32 | (now.cover as u32) << 1 | (m.shuffle() as u32) << 2 | (m.repeat() as u32) << 3);
    let some = |v: Option<u32>| v.unwrap_or(u32::MAX);
    p.n(some(now.ab.0))
        .n(some(now.ab.1))
        .n(s.scan.map_or(u32::MAX, |s| s.0))
        .n(s.scan.map_or(0, |s| s.1))
        .n(s.left_out);
    p.n(s.sleep.map_or(u32::MAX, |m| m as u32))
        .n(s.after_song as u32 | (core::ptr::from_ref(m.words()) as usize as u32) << 1);
    // the words are the same as long as they lie in the same place
    p.n(m.lyrics().map_or(u32::MAX, |l| l.len() as u32 ^ l.as_ptr() as usize as u32))
        .n(m.graphics().is_some() as u32)
        .n(m.rows(Shelf::Found))
        .s(m.typed());
    Setting::ALL.iter().for_each(|&s| {
        p.n(m.setting(s) as u32);
    });
    m.duties().iter().for_each(|&d| {
        p.n(d as u32);
    });
    p
}
