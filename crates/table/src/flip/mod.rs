// SPDX-License-Identifier: GPL-3.0-only
//! Flipbook: below the leaf on top, on which one draws, and the outer edges of the others, over which the thumb
//! runs. Above the same pad as it lies there, and its leaves that bend and fly.
use crate::{
    art,
    kit::{self, Choice, Hand, Keys, Picked, Sheet, Sound},
    page,
    paint::easel::Nib as Calm,
    paint::noise::Rustle,
    paint::tools::Tool as Heard,
    work::{Asked, Body, Keeper},
};
use alloc::{boxed::Box, string::String, vec, vec::Vec};
use eye::Camera;
use files::{Book, Opened};
use ft_base::{Error, Res};
use ft_draw::{Blend, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::{self, Kind, Song};
use ft_view::{
    input::Phase,
    model::Playing,
    scene::Moment,
    toy::{voices::Voices, Given, Toy},
    words::Pair,
    Input, Intent,
};
use pad::{Pad, Piece, Tone, HIGH, WIDE};
use prints::Prints;
use tray::{Order, Shows, Tool, Tray};
use turn::{Drawn, Leaves, View};

mod eye;
mod files;
pub(crate) use files::one_leaf;
mod pad;
mod prints;
#[cfg(test)]
mod tests;
mod tray;
mod turn;

pub fn new() -> Box<dyn Toy> {
    Box::new(Page::new())
}
/// The leaf on the lower screen for a right hand, and the room beside it for the edges of the others
const LEAF: (f32, f32) = (12.0, 4.0);
const FAN: f32 = 46.0;
/// Points of the thumb's way for one leaf
const PITCH: f32 = 7.0;
/// So far it goes before anything follows it: a hand trembles
const STILL: f32 = 5.0;
const SPEEDS: [u16; 9] = [20, 40, 60, 80, 120, 150, 200, 240, 300];

#[derive(Clone, Copy, PartialEq, Debug)]
enum About {
    Main,
    Speed,
}
enum Does {
    Nothing,
    Line(Vec<(f32, f32)>),
    Taps,
    Lasso(Vec<(f32, f32)>),
    /// The loose piece, and where on it the pen came down
    Drags((f32, f32)),
    /// The thumb is on the edge: how far it has been followed, and whether it has gone anywhere
    Thumb {
        way: f32,
        moved: bool,
    },
}
struct Film {
    /// The part of the next leaf's time that has gone by
    gone: f32,
    /// How loud the deep sounds are between two blows, how far a blow stands out, and seconds since the last leaf went
    calm: f32,
    most: f32,
    since: f32,
    /// This blow has turned a leaf already.
    heard: bool,
}
struct Page {
    hand: Hand,
    voices: Voices,
    noise: kit::Noise,
    rustle: Rustle,
    /// When a leaf was heard last
    heard: u64,
    pad: Option<Pad>,
    leaves: Leaves,
    prints: Prints,
    tray: Tray,
    sheet: Option<(About, Sheet)>,
    next: Option<(About, usize)>,
    does: Does,
    calm: Calm,
    last: (f32, f32),
    still: u8,
    /// The inks that the leaf on top has room for
    free: [bool; 3],
    loose: Option<Piece>,
    /// It has just been cut out.
    cut: bool,
    film: Option<Film>,
    camera: Camera,
    /// Leaves turn when the song beats.
    beats: bool,
    /// How much of the neighbours is seen: 0 nothing, 1 the one before, 2 both
    through: u8,
    only_seen: bool,
    keep: Keeper,
    sent: bool,
    gone: Vec<Keeper>,
    path: Option<String>,
    opening: Option<Asked<Res<Opened>>>,
    again: bool,
    lay: String,
    lay_waits: bool,
    failed: bool,
    /// Because it is too thick, not because it is damaged
    big: bool,
    /// Seconds that the label says the speed, which was changed while the film runs
    told: f32,
    remembered: bool,
    /// What is kept between two times was changed.
    fresh_tools: bool,
    closed: bool,
    fresh: bool,
    /// Seconds that something is said: the pad has no more leaves or no more memory
    full: f32,
}
impl Page {
    fn new() -> Page {
        Page {
            hand: Hand::default(),
            voices: Voices::lasting(180),
            noise: Default::default(),
            rustle: Default::default(),
            heard: 0,
            pad: None,
            leaves: Leaves::default(),
            prints: Prints::default(),
            tray: Tray::default(),
            sheet: None,
            next: None,
            does: Does::Nothing,
            calm: Calm::default(),
            last: (0.0, 0.0),
            still: 0,
            free: [true; 3],
            loose: None,
            cut: false,
            film: None,
            camera: Camera::default(),
            beats: false,
            through: 2,
            only_seen: false,
            keep: Keeper::new(Kind::Flip, "gif"),
            sent: false,
            gone: Vec::new(),
            path: None,
            opening: None,
            again: false,
            lay: String::new(),
            lay_waits: false,
            failed: false,
            big: false,
            told: 0.0,
            remembered: false,
            fresh_tools: false,
            closed: false,
            fresh: true,
            full: 0.0,
        }
    }
    fn can_draw(&self) -> bool {
        self.pad.is_some() && !self.only_seen && self.film.is_none() && !self.camera.is_on()
    }
    fn touched(&mut self, m: &Moment) {
        if self.keep.note.song.title.is_empty() && self.keep.is_new() {
            let n = m.model.now();
            if n.len_ms > 0 {
                let path = m.model.file_of(n.id).0;
                self.keep.note.song =
                    Song { path, title: n.title.into(), artist: n.artist.into(), seconds: n.len_ms / 1000 };
            }
        }
        self.keep.touched();
    }

    // ---- leaves

    /// Every leaf lies where it belongs, and the one on top is open.
    fn land(&mut self) {
        let Some(p) = &mut self.pad else { return };
        let at = self.leaves.at().min(p.len());
        if !self.leaves.is_calm() || self.leaves.right != at || self.leaves.left != at {
            self.leaves.put(at);
        }
        p.go(at);
    }
    /// One leaf on or back, with the button or a tap. The first blank one behind the last can be reached.
    fn one(&mut self, on: bool) -> bool {
        self.settle();
        let Some(p) = &self.pad else { return false };
        let to = self.leaves.at() + self.leaves.owed.max(0.0) as usize;
        let may = if on { to < self.last_one(p, true) } else { self.leaves.at() > 0 };
        if may {
            self.leaves.push(if on { 1.0 } else { -1.0 });
        }
        may
    }
    /// The last leaf that comes on top. `blank`: also the empty one behind all that is drawn
    fn last_one(&self, p: &Pad, blank: bool) -> usize {
        let blank = blank && !self.only_seen;
        (p.len() + blank as usize).saturating_sub(1).min(pad::MOST - 1).max(self.leaves.right.min(p.len()))
    }
    fn step_leaves(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(p) = &self.pad else { return false };
        let held = matches!(self.does, Does::Thumb { .. });
        let single = self.leaves.owed.abs() <= 1.0 && !matches!(self.does, Does::Thumb { moved: true, .. });
        let last = self.last_one(p, single);
        let went = self.leaves.step(m.dt, last, held);
        if went.on + went.back > 0 {
            self.heard_leaf(m, i, out);
        }
        if self.leaves.is_calm() && self.film.is_none() {
            self.land();
        }
        went.draw
    }
    fn heard_leaf(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let since = i.now.saturating_sub(self.heard);
        if since < 42 {
            return;
        }
        self.heard = i.now;
        let quick = since < 260 || self.leaves.owed.abs() > 1.0;
        let takes = if quick { &art::flip_snd::LEAF[..] } else { &art::flip_snd::TURN[..] };
        let Some(id) = self.voices.pick(takes) else { return };
        let rng = &mut self.voices.rng;
        let (loud, speed) = (rng.range(0.55, 1.0), rng.range(0.92, 1.1));
        self.voices.say(m, i, out, id, loud, 0.2, speed);
    }

    // ---- the film

    fn play(&mut self) {
        self.settle();
        if self.film.take().is_some() {
            self.leaves.owed = 0.0;
            self.land();
            return;
        }
        let Some(p) = &self.pad else { return };
        let n = p.len();
        if n < 2 {
            return;
        }
        if self.leaves.at() + 1 >= n {
            self.leaves.rewind();
        }
        self.film = Some(Film { gone: 0.0, calm: 1.0, most: 0.0, since: 0.0, heard: false });
    }
    fn step_film(&mut self, m: &Moment) {
        let (Some(f), Some(p)) = (&mut self.film, &self.pad) else { return };
        f.since += m.dt;
        let goes = if self.beats && m.model.now().state == Playing::Yes {
            // a leaf for every blow of the deep sounds; when there are none it goes on slowly
            let bands = m.model.bands();
            let deep = bands[..4].iter().sum::<f32>() / 4.0;
            let follows = if deep < f.calm { 14.0 } else { 2.5 };
            f.calm += (deep - f.calm) * (m.dt * follows).min(1.0);
            let out = deep - f.calm;
            f.most = out.max(f.most * (1.0 - 0.35 * m.dt));
            let high = out > (f.most * 0.55).max(0.04);
            let blow = high && !f.heard && f.since > 0.16;
            f.heard = high && (f.heard || blow);
            blow || f.since > 0.9
        } else {
            f.gone += m.dt * p.speed as f32 / 10.0;
            let goes = f.gone >= 1.0;
            f.gone -= goes as u8 as f32;
            // a long picture is not made up for
            f.gone = f.gone.min(1.0);
            goes
        };
        if !goes {
            return;
        }
        let quick = (22.0 / p.speed.max(1) as f32).clamp(0.12, 0.30);
        f.since = 0.0;
        if self.leaves.at() + 1 < p.len() {
            self.leaves.send(true, quick, 0.25);
        } else if p.looping {
            self.leaves.rewind();
        } else {
            self.film = None;
        }
    }

    // ---- the leaf on top

    /// What is only begun is brought to an end.
    fn settle(&mut self) {
        let does = core::mem::replace(&mut self.does, Does::Nothing);
        let Some(p) = &mut self.pad else { return };
        if let Does::Line(mut way) = does {
            let nib = self.tray.nib();
            self.calm.end(|at, first| put(p, &nib, &mut way, at, first));
        }
        self.lay();
    }
    /// The loose piece stays where it is, and the step is over.
    fn lay(&mut self) {
        let Some(p) = &mut self.pad else { return };
        if let Some(c) = self.loose.take() {
            p.lay(&c);
        }
        if p.end() {
            self.keep.touched();
        }
    }
    fn change(&mut self, m: &Moment, f: impl FnOnce(&mut Pad)) {
        self.settle();
        let Some(p) = &mut self.pad else { return };
        if !p.begin() {
            self.full = 3.0;
            return;
        }
        f(p);
        if p.end() {
            self.touched(m);
        }
    }
    fn undo(&mut self, back: bool) -> bool {
        self.settle();
        let Some(p) = &mut self.pad else { return false };
        let did = if back { p.undo() } else { p.redo() };
        if did {
            self.leaves.put(p.at());
            self.keep.touched();
        }
        did
    }
    fn on_leaf(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let f = self.hand.finger;
        let left = is_left(m);
        let from = leaf_at(left);
        let on = (f.at.0 - from.x, f.at.1 - from.y);
        match f.phase {
            Phase::Down => {
                self.last = f.at;
                self.still = 0;
                if self.tray.has(f.at) && !matches!(self.does, Does::Nothing) {
                    return false;
                }
                if self.tray.has(f.at) {
                    return false;
                }
                if edge_at(left).has(f.at.0, f.at.1) {
                    if self.film.take().is_some() {
                        self.leaves.owed = 0.0;
                    }
                    self.settle();
                    self.leaves.owed = 0.0;
                    self.leaves.thumb = (on.1 / HIGH as f32).clamp(0.0, 1.0);
                    self.does = Does::Thumb { way: 0.0, moved: false };
                    return true;
                }
                if self.film.is_some() {
                    self.play();
                    return true;
                }
                if self.camera.is_on() && leaf_at(left).has(f.at.0, f.at.1) {
                    self.does = Does::Taps;
                    return false;
                }
                if !self.can_draw() {
                    return false;
                }
                if !self.leaves.is_calm() {
                    self.land();
                }
                if let Some(c) = &self.loose {
                    let r = Rect::new(c.at.0 as f32, c.at.1 as f32, c.w as f32, c.h as f32);
                    if r.inset(-8.0).has(on.0, on.1) {
                        self.does = Does::Drags((on.0 - r.x, on.1 - r.y));
                    } else {
                        self.lay();
                        self.does = Does::Nothing;
                    }
                    return true;
                }
                let Some(p) = &mut self.pad else { return false };
                self.does = match self.tray.tool {
                    Tool::Bucket => Does::Taps,
                    Tool::Scissors => Does::Lasso(vec![on]),
                    _ => {
                        if !p.begin() {
                            self.full = 3.0;
                            return true;
                        }
                        self.calm.begin(on);
                        self.rustle.begin();
                        Does::Line(Vec::new())
                    }
                };
                true
            }
            Phase::Held => {
                let went = (f.at.0 - self.last.0, f.at.1 - self.last.1);
                let far = libm::hypotf(went.0, went.1);
                let heard = if self.tray.tool == Tool::Eraser { Heard::Eraser } else { Heard::Marker };
                match &mut self.does {
                    Does::Nothing | Does::Taps => false,
                    Does::Line(way) => {
                        let Some(p) = &mut self.pad else { return false };
                        let nib = self.tray.nib();
                        if far == 0.0 {
                            self.still = self.still.saturating_add(1);
                            if self.still == 3 {
                                self.calm.rests(|at, first| put(p, &nib, way, at, first));
                                return true;
                            }
                            return false;
                        }
                        (self.last, self.still) = (f.at, 0);
                        self.rustle.go(m, i, out, heard, f.at.0, far);
                        self.calm.go(on, |at, first| put(p, &nib, way, at, first));
                        true
                    }
                    Does::Lasso(way) => {
                        let l = way[way.len() - 1];
                        let far = libm::hypotf(on.0 - l.0, on.1 - l.1) >= 4.0;
                        if far && way.len() < 400 {
                            way.push((on.0.clamp(0.0, WIDE as f32), on.1.clamp(0.0, HIGH as f32)));
                        }
                        far
                    }
                    Does::Drags(d) => {
                        let to = ((on.0 - d.0) as i32, (on.1 - d.1) as i32);
                        self.loose.as_mut().is_some_and(|c| {
                            // a corner of it can always be reached
                            let to = (
                                to.0.clamp(10 - c.w as i32, WIDE as i32 - 10),
                                to.1.clamp(10 - c.h as i32, HIGH as i32 - 10),
                            );
                            core::mem::replace(&mut c.at, to) != to
                        })
                    }
                    Does::Thumb { way, moved } => {
                        self.leaves.thumb = (on.1 / HIGH as f32).clamp(0.0, 1.0);
                        if !*moved && f.far < STILL {
                            return false;
                        }
                        // down, or over the back of the pad, is on
                        let on = went.1 - if left { -went.0 } else { went.0 };
                        if *moved && on != 0.0 {
                            let quick = libm::fabsf(on) / 16.0 * (0.016 / m.dt.max(0.004));
                            self.leaves.push(on / PITCH * (1.0 + quick.min(1.4)));
                        }
                        *way += on;
                        *moved = true;
                        self.last = f.at;
                        far > 0.0
                    }
                }
            }
            Phase::Up => {
                let does = core::mem::replace(&mut self.does, Does::Nothing);
                match does {
                    Does::Nothing => return false,
                    Does::Line(_) => {
                        self.does = does;
                        self.settle();
                        self.touch_song(m);
                    }
                    Does::Drags(_) => {}
                    Does::Lasso(way) => {
                        let Some(p) = &mut self.pad else { return true };
                        if p.begin() {
                            self.loose = p.cut(&way);
                            self.cut = true;
                            if self.loose.is_some() {
                                self.rustle.cuts(m, i, out, f.at.0);
                            } else {
                                p.end();
                            }
                        }
                    }
                    Does::Taps if f.far > 12.0 => {}
                    Does::Taps if self.camera.is_on() => self.shoot(m, i, out),
                    Does::Taps => {
                        let nib = self.tray.nib();
                        self.rustle.pours(m, i, out, f.at.0);
                        self.change(m, |p| _ = p.fill(&nib, (on.0 as i32, on.1 as i32)));
                    }
                    Does::Thumb { moved: false, .. } => _ = self.one(true),
                    Does::Thumb { .. } => {
                        let (x, y) = f.speed();
                        let v = y - if left { -x } else { x };
                        if v.abs() > 160.0 {
                            self.leaves.push((v * 0.035).clamp(-30.0, 30.0));
                        }
                    }
                }
                true
            }
            Phase::None => {
                if !matches!(self.does, Does::Nothing) {
                    self.settle();
                }
                false
            }
        }
    }
    /// A new pad remembers the song that played when it was begun.
    fn touch_song(&mut self, m: &Moment) {
        if self.keep.is_dirty() {
            self.touched(m);
        }
    }
    /// While leaves fly nothing moves in the tray: who runs through the book would see the pens dance.
    fn look_at_inks(&mut self) {
        if let Some(p) = self.pad.as_ref().filter(|_| self.leaves.is_calm()) {
            self.free = core::array::from_fn(|i| p.plane(i as u8).is_some());
        }
    }

    // ---- the camera

    fn shoot(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.camera.takes(out) {
            self.noise.make(m, i, out, Sound::Clip);
        }
    }
    /// What it has taken goes on the leaf on top if that is blank, or on a new one behind it.
    fn step_camera(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let (shot, draw) = self.camera.step(m, i.dt, out);
        let Some(shot) = shot else { return draw };
        self.settle();
        self.land();
        let ink = self.tray.ink;
        let Some(p) = &mut self.pad else { return draw };
        let was = p.at();
        if !p.is_blank() && !p.add() || !p.begin() {
            self.full = 3.0;
            return true;
        }
        p.paste(ink, &shot);
        p.end();
        // the new leaf falls over the one before
        if p.at() > was {
            self.leaves.put(was);
            self.leaves.push(1.0);
        }
        self.touched(m);
        true
    }

    // ---- notes

    fn open(&mut self, m: &Moment, about: About, by_buttons: bool) {
        let Some(p) = &self.pad else { return };
        let w = m.model.words();
        let on = |p: Pair| Choice::new(w.say(p));
        let full = p.len() >= pad::MOST;
        let speed = alloc::format!("{} fps", p.speed / 10);
        let choices = match about {
            About::Main => vec![
                // tr: a blank page in a flipbook, behind the one that is open
                on(Pair("새 장", "New page")).off(full || p.at() >= p.len()),
                // tr: the page of a flipbook once more, behind itself
                on(Pair("하나 더", "Duplicate")).off(full || p.is_blank()),
                on(Pair("빼기", "Remove")).off(p.at() >= p.len()),
                // tr: how fast the pages of a flipbook go by
                on(Pair("빠르기", "Speed")).value(&speed),
                on(Pair("반복", "Repeat")).on(p.looping),
                on(Pair("카메라", "Camera")).off(full),
                // tr: how many of the pages before and behind shine through the paper
                on(Pair("비치는 장", "See-through pages")).value(["0", "1", "2"][self.through as usize % 3]),
                on(Pair("검은 종이", "Black")).on(pad::is_dark(p.look())),
                // tr: a new, empty flipbook
                on(Pair("새 플립북", "New flipbook")).off(p.is_empty()),
                on(Pair("버리기", "Throw away")).off(
                    p.is_empty() && !self.sent && self.keep.is_new()
                        || self.keep.note.place == store::Place::Dsi && !self.keep.unsaved(),
                ),
            ],
            About::Speed => {
                let one = |s: &u16| Choice::new(&alloc::format!("{} fps", s / 10)).on(!self.beats && *s == p.speed);
                // tr: the pages of a flipbook turn with the beat of the song that plays
                let song = on(Pair("곡에 맞추기", "Follow the song")).on(self.beats);
                SPEEDS.iter().map(one).chain([song]).collect()
            }
        };
        let s = Sheet::new(tray::NOTES, choices);
        let s = if about == About::Main { s.begin(0) } else { s };
        self.sheet = Some((about, if by_buttons { s.by_buttons() } else { s }));
    }
    fn picked(&mut self, m: &Moment, about: About, i: usize, by_buttons: bool, out: &mut Vec<Intent>) {
        let leaf = |t: &mut Page, f: fn(&mut Pad) -> bool| {
            t.settle();
            let Some(p) = &mut t.pad else { return };
            let was = p.at();
            if f(p) {
                let at = p.at();
                if at == was + 1 {
                    // it is seen how the new one comes
                    t.leaves.put(was);
                    t.leaves.push(1.0);
                } else {
                    t.leaves.put(at);
                }
                t.touched(m);
            } else {
                t.full = 3.0;
            }
        };
        match (about, i) {
            (About::Main, 0) => leaf(self, Pad::add),
            (About::Main, 1) => leaf(self, Pad::copy),
            (About::Main, 2) => leaf(self, Pad::remove),
            (About::Main, 3) => self.open(m, About::Speed, by_buttons),
            (About::Main, 4) => {
                if let Some(p) = &mut self.pad {
                    p.looping ^= true;
                }
                self.said();
            }
            (About::Main, 5) => self.camera.opens(out),
            (About::Main, 6) => (self.through, self.fresh_tools) = ((self.through + 2) % 3, true),
            (About::Main, 7) => self.change(m, |p| p.set_dark(!pad::is_dark(p.look()))),
            (About::Main, 8) => self.put(Pad::new().ok(), Keeper::new(Kind::Flip, "gif"), false, out),
            (About::Main, _) => self.put(Pad::new().ok(), Keeper::new(Kind::Flip, "gif"), true, out),
            (About::Speed, i) => {
                self.beats = i >= SPEEDS.len();
                self.fresh_tools = true;
                if let (Some(p), Some(&s)) = (&mut self.pad, SPEEDS.get(i)) {
                    p.speed = s;
                }
                self.said();
            }
        }
    }
    /// Speed and repeat belong to the file, but alone they make no book.
    fn said(&mut self) {
        if self.pad.as_ref().is_some_and(|p| !p.is_empty()) && !self.only_seen {
            self.keep.touched();
        }
    }

    // ---- the card

    /// Another pad. The one that lay here is saved, or goes into the tin.
    fn put(&mut self, p: Option<Pad>, keep: Keeper, throws: bool, out: &mut Vec<Intent>) {
        self.settle();
        self.film = None;
        self.camera.closes(out);
        self.save(0, true, out);
        let mut old = core::mem::replace(&mut self.keep, keep);
        if throws {
            old.throw(out);
        }
        if old.unsaved() {
            self.gone.push(old);
        }
        (self.sent, self.lay_waits, self.only_seen) = (false, false, false);
        self.pad = p;
        self.leaves.put(0);
    }
    fn is_refused(&self) -> bool {
        self.keep.failed().is_some() || self.gone.iter().any(|k| k.failed().is_some())
    }
    fn save(&mut self, ms: u32, now: bool, out: &mut Vec<Intent>) -> bool {
        let was = self.is_refused();
        self.gone.retain_mut(|k| {
            k.step(ms, out, || (Box::new(Vec::new()), None));
            k.unsaved()
        });
        let Some(p) = &self.pad else { return was != self.is_refused() };
        if p.is_begun() {
            return was != self.is_refused();
        }
        if (now || self.keep.is_due(ms)) && self.keep.is_new() && !self.sent && self.keep.unsaved() && p.is_empty() {
            // all of it was taken back: nothing is left in the drawer
            let mut keep = Keeper::new(Kind::Flip, "gif");
            keep.note.song = self.keep.note.song.clone();
            self.keep = keep;
            if self.closed {
                self.keep.leave();
            }
        }
        if now {
            self.keep.now();
        }
        self.sent |= self.keep.is_due(ms);
        self.keep.step(ms, out, || (Box::new(Book::of(p)) as Box<dyn Body>, None));
        was != self.is_refused()
    }
    fn arrives(&mut self, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        if let Some(path) = self.path.take() {
            self.settle();
            self.save(0, true, out);
            self.failed = false;
            self.opening = Some(files::open(out, path));
            draw = true;
        }
        let Some(o) = &self.opening else { return draw };
        let answer = match o.take() {
            Some(a) => a,
            None if o.is_over() => Err(Error::Missing),
            None => return draw,
        };
        self.opening = None;
        match answer {
            Ok(o) => {
                let keep = o.note.map_or_else(|| Keeper::new(Kind::Flip, "gif"), Keeper::of);
                self.put(Some(o.pad), keep, false, out);
                self.only_seen = o.only_seen;
            }
            Err(e) if self.again => {
                // what lay here the last time has gone: a new pad
                self.lay_waits = e != Error::Missing;
                self.pad = Pad::new().ok();
            }
            Err(e) => (self.failed, self.big) = (true, matches!(e, Error::TooBig | Error::NoMemory)),
        }
        self.again = false;
        true
    }
    fn remember(&mut self, m: &Moment) {
        if core::mem::replace(&mut self.remembered, true) {
            return;
        }
        if let [through, beats, a, b, tone, rest @ ..] = m.model.kept(page::FLIP) {
            (self.through, self.beats) = (through % 3, *beats == 1);
            self.tray.wide = [a & 3, b & 3];
            self.tray.tone = [Tone::Full, Tone::Half, Tone::Light][*tone as usize % 3];
            self.lay = core::str::from_utf8(rest).unwrap_or("").into();
        }
        if self.path.is_none() {
            if self.lay.is_empty() {
                self.pad = Pad::new().ok();
                self.failed = self.pad.is_none();
            } else {
                (self.path, self.again) = (Some(self.lay.clone()), true);
            }
        }
    }
    fn keeps(&mut self, out: &mut Vec<Intent>) {
        let (note, new) = (&self.keep.note, self.keep.is_new());
        let same = if new { self.lay.is_empty() || self.lay_waits } else { note.is_at(&self.lay) };
        if !same && self.opening.is_none() && self.path.is_none() && !self.failed {
            self.lay = if new { String::new() } else { note.path() };
            self.fresh_tools = true;
        }
        if self.fresh_tools && !self.hand.finger.is_down() && self.sheet.is_none() {
            self.fresh_tools = false;
            let t = &self.tray;
            let mut kept = vec![self.through, self.beats as u8, t.wide[0], t.wide[1], t.tone as u8];
            kept.extend(self.lay.bytes());
            out.push(Intent::Keep(page::FLIP, kept));
        }
    }
    fn step_sheet(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some((about, s)) = &mut self.sheet else { return false };
        let about = *about;
        let did = s.step(m.dt, &self.hand);
        let draw = s.moves() || did != Picked::Nothing;
        match did {
            Picked::One(n) => {
                self.next = Some((about, n));
                self.noise.make(m, i, out, Sound::Pencil);
            }
            Picked::Gone => {
                let by_buttons = s.is_by_buttons();
                self.sheet = None;
                if let Some((about, n)) = self.next.take() {
                    self.picked(m, about, n, by_buttons, out);
                }
            }
            _ => {}
        }
        draw | self.tray.rests(m)
    }
    fn step_tools(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let keys = self.hand.keys;
        let mut draw = false;
        self.look_at_inks();
        let free = self.free;
        if self.leaves.is_calm() && self.can_draw() {
            self.tray.fits(free);
        }
        let can = self.can_draw();
        self.tray.outer = self.camera.outer();
        draw |= self.on_leaf(m, i, out);
        let busy = matches!(self.does, Does::Line(_) | Does::Lasso(_) | Does::Drags(_) | Does::Thumb { .. });
        let (order, moves) = self.tray.step(m, &self.hand, free, can);
        draw |= moves;
        match order {
            Some(Order::Took) => {
                self.lay();
                self.rustle.takes(m, i, out, Heard::Marker, self.hand.finger.at.0);
                self.fresh_tools = true;
            }
            Some(Order::Undo) => {
                self.noise.make_at(m, i, out, Sound::Rubber, 250.0, 0.7);
                draw |= self.undo(true);
            }
            Some(Order::Redo) => draw |= self.undo(false),
            Some(Order::Notes) => self.notes(m, i, out, false),
            Some(Order::Play) if self.camera.is_on() => self.shoot(m, i, out),
            Some(Order::Play) => {
                self.noise.make_at(m, i, out, Sound::Rubber, 290.0, 1.0);
                self.play();
            }
            Some(Order::Turn) => {
                self.noise.make_at(m, i, out, Sound::Rubber, 118.0, 0.9);
                self.turn_eye(out);
            }
            Some(Order::Back) if self.camera.is_on() => self.camera.closes(out),
            Some(Order::Back) => self.close(out),
            None => {}
        }
        if busy {
            return draw;
        }
        let (down, again) = (keys.down, keys.again);
        let turns = down | again;
        if turns.has(Keys::RIGHT) || turns.has(Keys::LEFT) {
            if self.film.is_some() {
                self.play();
            }
            // a button that is held turns them as they land
            if down.has(Keys::RIGHT) || down.has(Keys::LEFT) || self.leaves.owed == 0.0 {
                draw |= self.one(turns.has(Keys::RIGHT));
            }
        }
        if down.has(Keys::A) {
            draw = true;
            if self.camera.is_on() {
                self.shoot(m, i, out);
            } else {
                self.play();
            }
        }
        if down.has(Keys::UP) || down.has(Keys::DOWN) {
            draw = true;
            match (&self.film, &mut self.pad) {
                (Some(_), Some(p)) => {
                    let i = SPEEDS.iter().position(|&s| s >= p.speed).unwrap_or(0);
                    let to = if down.has(Keys::UP) { (i + 1).min(SPEEDS.len() - 1) } else { i.saturating_sub(1) };
                    (p.speed, self.beats) = (SPEEDS[to], false);
                    self.told = 1.4;
                    self.said();
                }
                _ => self.tray.wider(down.has(Keys::UP)),
            }
        }
        if down.has(Keys::X) && self.camera.is_on() {
            self.turn_eye(out);
            draw = true;
        }
        if down.has(Keys::X) && can {
            (self.through, self.fresh_tools, draw) = ((self.through + 2) % 3, true, true);
        }
        if down.has(Keys::Y) {
            self.notes(m, i, out, true);
        }
        if down.has(Keys::B) {
            draw = true;
            if self.film.is_some() {
                self.play();
            } else if self.camera.is_on() {
                self.camera.closes(out);
            } else {
                self.close(out);
            }
        }
        draw
    }
    fn turn_eye(&mut self, out: &mut Vec<Intent>) {
        self.camera.turns(out);
        self.tray.outer = self.camera.outer();
    }
    fn notes(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, by_buttons: bool) {
        if self.film.is_some() {
            self.play();
        }
        self.settle();
        self.land();
        self.camera.closes(out);
        if !self.only_seen {
            self.noise.make(m, i, out, Sound::Clip);
            self.open(m, About::Main, by_buttons);
        }
    }
    fn close(&mut self, out: &mut Vec<Intent>) {
        self.settle();
        self.camera.closes(out);
        self.closed = true;
        self.keep.leave();
    }
}
/// A piece of a line, from the last place to this one
fn put(p: &mut Pad, nib: &pad::Nib, way: &mut Vec<(f32, f32)>, at: (f32, f32), first: bool) {
    let from = way.last().copied().filter(|_| !first).unwrap_or(at);
    p.line(nib, from, at);
    way.clear();
    way.push(at);
}
fn is_left(m: &Moment) -> bool {
    m.model.setting(ft_view::model::Setting::LeftHand) == 1
}
/// Where the leaf on top lies on the lower screen: the edges of the others are at the hand that turns them.
fn leaf_at(left: bool) -> Rect {
    let x = if left { 320.0 - LEAF.0 - WIDE as f32 } else { LEAF.0 };
    Rect::new(x, LEAF.1, WIDE as f32, HIGH as f32)
}
fn edge_at(left: bool) -> Rect {
    let r = leaf_at(left);
    let x = if left { 0.0 } else { r.x + r.w };
    Rect::new(x, 0.0, 320.0 - LEAF.0 - r.w, 200.0)
}
/// The leaf before and the one behind, as far as the paper lets them through
const SHINE: [f32; 2] = [0.26, 0.15];

impl Toy for Page {
    fn group(&self) -> u16 {
        art::FLIP
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        self.remember(m);
        draw |= self.arrives(out);
        if self.told > 0.0 {
            self.told -= m.dt;
            draw |= self.told <= 0.0;
        }
        if self.full > 0.0 {
            self.full -= m.dt;
            draw |= self.full <= 0.0;
        }
        if self.opening.is_some() || self.failed || self.pad.is_none() {
            let (order, moves) = self.tray.step(m, &self.hand, [true; 3], false);
            draw |= moves;
            if order == Some(Order::Back) || self.hand.keys.down.has(Keys::B) {
                self.closed = true;
                self.keep.leave();
            }
        } else if self.sheet.is_some() {
            draw |= self.step_sheet(m, i, out);
        } else {
            draw |= self.step_tools(m, i, out);
        }
        draw |= self.step_camera(m, i, out);
        self.step_film(m);
        draw |= self.step_leaves(m, i, out);
        draw |= self.save(i.dt, false, out);
        self.closed &= self.keep.is_leaving() || self.pad.is_none();
        self.keeps(out);
        draw
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Top);
        let Some(pad) = &self.pad else { return };
        if self.opening.is_some() || self.failed {
            return;
        }
        let left = is_left(m);
        let prints = &self.prints;
        let print = |i: usize| prints.get_soft(pad, i);
        Drawn { view: View::above(left, kit::DEEP), leaves: &self.leaves, print: &print, only_air: false }.draw(p.l);
        let n = pad.len().max(self.leaves.at() + 1);
        let s = match self.told > 0.0 {
            true => alloc::format!("{} fps", pad.speed / 10),
            false => alloc::format!("{} / {n}", self.leaves.at() + 1),
        };
        kit::label(p, (if left { 46.0 } else { 354.0 }, 20.0), 84.0, &s, 0.03);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let left = is_left(m);
        let p = &mut kit::Pen::new(m, l, t);
        kit::mat(p, kit::Side::Bottom);
        let at = leaf_at(left);
        let there = self.opening.is_none() && !self.failed;
        if let Some(pad) = self.pad.as_ref().filter(|_| there) {
            self.draw_below(p, pad, at, left);
        } else {
            kit::paper(p, at, kit::Stock::White, kit::Ruling::Plain, 0.0);
            if self.failed {
                let s = if self.big {
                    p.tr("메모리 부족", "Not enough memory")
                } else {
                    p.tr("읽을 수 없는 파일", "Can't read this file")
                };
                p.t.label(p.l, ft_draw::Font::Body, at, ft_draw::Align::Middle, kit::FAINT, s);
            }
        }
        let undo = self.pad.as_ref().is_some_and(|p| p.can_undo());
        let said = if self.full > 0.0 {
            Some(p.tr("메모리 부족", "Not enough memory"))
        } else if self.is_refused() {
            Some(p.tr("저장하지 못함", "Not saved"))
        } else {
            (there && self.camera.failed).then(|| p.tr("카메라를 켤 수 없음", "Camera unavailable"))
        };
        if let Some(s) = said {
            kit::label(p, (at.middle().0, 22.0), at.w - 16.0, s, -0.02);
        }
        let shows = match () {
            _ if self.camera.is_on() => Shows::Shutter,
            _ if self.film.is_some() => Shows::Pause,
            _ => Shows::Play,
        };
        self.tray.draw(p, undo, shows);
        if let Some((_, s)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.closed && self.keep.is_gone()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.camera.closes(out);
        self.pad = None;
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.settle();
        self.save(0, true, out);
    }
    fn unsaved(&self) -> bool {
        let begun = self.pad.as_ref().is_some_and(|p| p.is_begun());
        self.keep.unsaved() || begun || self.gone.iter().any(|k| k.unsaved())
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        match &mut self.pad {
            Some(p) => {
                let near = [self.leaves.right.wrapping_sub(1), self.leaves.right + 1];
                if let Some(c) = self.loose.as_ref().filter(|_| core::mem::take(&mut self.cut)) {
                    self.prints.cut_out(c, p.look(), out);
                }
                let seen = self.leaves.seen().chain(near);
                self.fresh |= self.prints.uploads(p, seen, self.leaves.lying(), out);
            }
            None => self.prints.leave(out),
        }
    }
    fn given(&mut self, g: Given) {
        if let Given::File(path) = g {
            (self.path, self.again) = (Some(path), false);
        }
        self.fresh = true;
    }
    fn may_dim(&self) -> bool {
        self.film.is_none() && !self.camera.is_on()
    }
}
pub const ALSO: &[u16] = &[art::PAINT, art::TABLE, ft_view::art::CASSETTE];

impl Page {
    fn draw_below(&self, p: &mut kit::Pen, pad: &Pad, at: Rect, left: bool) {
        let inner = if left { at.x + at.w } else { at.x };
        let print = |i: usize| self.prints.get(pad, i);
        let view = View::below(inner, at.y, left);
        let seen = Drawn { view, leaves: &self.leaves, print: &print, only_air: true };
        // the cloth back, cut off by the edge of the screen
        kit::shadow(p, Rect::new(at.x - 14.0, at.y - 1.0, at.w + 28.0, at.h + 3.0), 6.0);
        let thumb = matches!(self.does, Does::Thumb { .. }).then_some(self.leaves.thumb * HIGH as f32);
        seen.fan(p.l, FAN, thumb);
        let back = if left {
            Rect::new(at.x + at.w, at.y - 1.0, 12.0, 194.0)
        } else {
            Rect::new(0.0, at.y - 1.0, 12.0, 194.0)
        };
        let uv = [(0.0, 0.0), (12.0, 0.0), (0.0, 194.0), (12.0, 194.0)];
        let on = |r: Rect| [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
        // what was turned over lies on it
        let (tex, c) = match self.leaves.left.checked_sub(1).map(|i| print(i).black) {
            None => (art::flip::CLOTH, Rgba::WHITE),
            Some(false) => (kit::Stock::White.tex(), Rgba::hex(0xDCD9D2)),
            Some(true) => (kit::Stock::Black.tex(), Rgba::hex(0xDCD9D2)),
        };
        p.l.quad(tex, Blend::Alpha, on(back), uv, [c; 4], [0.0; 4]);
        let now = self.leaves.right;
        let black = print(now).black;
        let stock = if black { kit::Stock::Black } else { kit::Stock::White };
        kit::sheet_of(p, at, stock, kit::Ruling::Plain, 0.0);
        let looks = self.camera.is_on() && self.leaves.is_calm();
        if looks && self.camera.sees() {
            let (w, h) = eye::PART;
            let x = (400.0 - w) / 2.0;
            let uv = [(x, 0.0), (x + w, 0.0), (x, h), (x + w, h)];
            p.l.quad(Tex::EYE, Blend::Solid, on(at), uv, [Rgba::WHITE; 4], [0.0; 4]);
        }
        let ink = |p: &mut kit::Pen, i: usize, a: f32| {
            if let Some(t) = print(i).tex {
                let (w, h) = (WIDE as f32, HIGH as f32);
                let uv = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
                p.l.quad(t, Blend::Alpha, on(at), uv, [Rgba::WHITE.fade(a); 4], [0.0; 4]);
            }
        };
        if self.film.is_none() && !self.only_seen && !looks {
            if self.through > 1 && now + 1 < pad.len() {
                ink(p, now + 1, SHINE[1]);
            }
            if self.through > 0 && now > 0 {
                ink(p, now - 1, SHINE[0]);
            }
        }
        // under the camera the leaf that was taken last shines through: so the next one is held where it belongs
        ink(p, now, if looks && self.camera.sees() { 0.4 } else { 1.0 });
        // the shade of the back on the paper
        let (a, b) = (Rgba([50, 40, 24, 70]), Rgba([50, 40, 24, 0]));
        let r = Rect::new(if left { inner - 9.0 } else { inner }, at.y, 9.0, at.h);
        let c = if left { [b, a, b, a] } else { [a, b, a, b] };
        p.l.quad(Tex::NONE, Blend::Alpha, on(r), [(0.0, 0.0); 4], c, [0.0; 4]);
        if let Some(c) = &self.loose {
            // it hovers a little over the paper
            let (x, y) = (at.x + c.at.0 as f32, at.y + c.at.1 as f32);
            let (w, h) = (c.w as f32, c.h as f32);
            let uv = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
            let put = |l: &mut List, by: f32, c: Rgba| {
                l.quad(prints::PIECE, Blend::Alpha, on(Rect::new(x + by, y + by, w, h)), uv, [c; 4], [0.0; 4])
            };
            p.l.clip(Some(at));
            put(p.l, 2.0, Rgba([30, 26, 20, 70]));
            put(p.l, -1.0, Rgba::WHITE);
            p.l.clip(None);
        }
        if let Does::Lasso(way) = &self.does {
            for (i, w) in way.windows(2).enumerate() {
                let (a, b) = ((at.x + w[0].0, at.y + w[0].1), (at.x + w[1].0, at.y + w[1].1));
                kit::stroke(p, a, b, i as u32, 1.0, kit::PENCIL);
            }
        }
        if self.film.is_none() {
            // the leaves that fly go over the side of the screen
            p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 200.0)));
            seen.draw(p.l);
            p.l.clip(None);
        }
    }
}
