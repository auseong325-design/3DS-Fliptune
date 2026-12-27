// SPDX-License-Identifier: GPL-3.0-only
//! Drawing pad: the sheet and the tools below, the whole picture above with its two layers apart from each other.
use crate::{
    art,
    kit::{self, toward, Choice, Hand, Keys, Noise, Picked, Press, Sheet, Sound},
    made::Finder,
    page,
    work::{Asked, Body, Keeper},
};
use alloc::{boxed::Box, collections::VecDeque, format, string::String, sync::Arc, vec, vec::Vec};
use canvas::{Canvas, Pen, Shape, PAINT};
use easel::{Easel, Nib};
use files::{Drawing, Opened};
use ft_base::{room, Error, Files, Res};
use ft_draw::{Blend, Fill, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::{self, Kind, Pin, Song};
use ft_view::{
    input::Phase,
    scene::Moment,
    toy::{Given, Toy, Want},
    words::Pair,
    work::Bench,
    Input, Intent,
};
use letters::{Ends, Letters};
use making::Making;
use piece::Piece;
use stamps::{Stamp, Stamps};
use tools::{Order, Tool, Tools};

pub mod canvas;
pub mod easel;
pub(crate) mod files;
mod gif;
pub(crate) mod letters;
mod making;
pub mod noise;
pub(crate) mod piece;
pub(crate) mod stamps;
#[cfg(test)]
mod tests;
pub mod tools;
pub mod trail;

pub fn new() -> Box<dyn Toy> {
    Box::new(Page::new())
}
/// Pictures of its own: the sheet has three
const SHEET: u16 = 0;
const PHOTO: Tex = Tex::page(3);
const PIECE: Tex = Tex::page(4);
const STAMPS: Tex = Tex::page(5);
const MAKING: u16 = 6;

const PAPERS: [Pair; 7] = [
    Pair("흰 종이", "White"),
    Pair("미색", "Cream"),
    // tr: kind of paper: ruled
    Pair("줄", "Lines"),
    // tr: kind of paper: squared
    Pair("모눈", "Squares"),
    // tr: kind of paper: brown
    Pair("갈색 종이", "Kraft"),
    Pair("검은 종이", "Black"),
    Pair("칠판", "Chalkboard"),
];
/// What a loose piece takes at most while it is made anew: its points, those that are shown, and the old ones of both
const ANEW: usize = 640 << 10;
const SIZES: [(Pair, usize, usize); 7] = [
    (Pair("보통", "Normal"), 256, 192),
    (Pair("크게", "Large"), 320, 240),
    // tr: size of a drawing: higher than wide
    (Pair("길게", "Long"), 320, 480),
    // tr: size of a drawing: few large dots
    (Pair("도트", "Dots"), 32, 32),
    (Pair("도트", "Dots"), 64, 64),
    (Pair("곡 표지", "Cover of the song"), 240, 240),
    (Pair("앨범 표지", "Cover of the album"), 240, 240),
];
/// The place of the depth among the choices about layers
const DEPTH: usize = 8;
/// What a note with choices is about
#[derive(Clone, Copy, PartialEq, Debug)]
enum About {
    Main,
    Paper,
    New,
    Layers,
    Photo,
    Cover,
    Loose,
    Shape,
    /// A stamp of one's own that was held
    Stamp,
}
/// What the hand does to the sheet, one after another. While an undo is worked out it waits, and nothing of it is lost.
enum Act {
    Down(Pen, i32, i32),
    Go(i32, i32),
    Rest,
    Up,
    Shape(Pen, Shape, (i32, i32), (i32, i32)),
    Fill(i32, i32, u16),
    Cut(Vec<(f32, f32)>),
    /// Back, or forth again
    Undo(bool),
}
/// Points that are looked at in one picture for what has waited
const LOAD: u32 = 30_000;
/// Pictures until a pen that does not move makes a dot
const STILL: u8 = 3;
/// What the pen does on the sheet
enum Does {
    Nothing,
    Line,
    Picks,
    /// The ruler lies at a point; the same pen as long as it is moved
    Ruler((i32, i32), Pen),
    Taps,
    Stamp,
    Lasso(Vec<(f32, f32)>),
    /// The loose piece, and where on it the pen came down
    Drags((f32, f32)),
}
/// What a photograph is wanted for
#[derive(Clone, Copy, PartialEq)]
enum Use {
    Under,
    Piece,
}
/// A photograph under the sheet, to draw after it
struct Under {
    w: usize,
    h: usize,
    /// Until it is on the chip
    px: Option<Vec<u16>>,
}
#[derive(Clone, Copy, PartialEq)]
enum On {
    Put,
    Larger,
    Smaller,
    Turn,
    More,
}
const LOOSE: [(On, Rect); 5] = [
    (On::Put, Rect::new(38.0, 206.0, 64.0, kit::HIGH)),
    (On::Larger, Rect::new(102.0, 206.0, 46.0, kit::HIGH)),
    (On::Smaller, Rect::new(148.0, 206.0, 46.0, kit::HIGH)),
    (On::Turn, Rect::new(194.0, 206.0, 64.0, kit::HIGH)),
    (On::More, Rect::new(258.0, 206.0, 56.0, kit::HIGH)),
];

/// The tool on the upper screen: in the hand as long as a line is drawn, and beside the board when it rests
struct Laid {
    /// Its tip on the sheet, the last time that it was there
    at: (f32, f32),
    /// 0: beside the board, 1: on the sheet
    up: f32,
    /// Seconds since the last line
    still: f32,
}
struct Page {
    hand: Hand,
    noise: Noise,
    rustle: noise::Rustle,
    /// `None`: there was no memory for a sheet.
    easel: Option<Easel>,
    tools: Tools,
    nib: Nib,
    does: Does,
    laid: Laid,
    acts: VecDeque<Act>,
    last: (f32, f32),
    /// Pictures since the pen has moved
    still: u8,
    keep: Keeper,
    /// Its contents have been given to the card at least once.
    sent: bool,
    /// Drawings that were left for another one and are still on their way to the card, or into the tin
    gone: Vec<Keeper>,
    depth: u8,
    sheet: Option<(About, Sheet)>,
    stamps: Stamps,
    stamp: Arc<Stamp>,
    held_stamp: Option<String>,
    keeps_stamp: Option<Asked<Res<()>>>,
    letters: Option<Letters>,
    face: usize,
    tray: kit::Tray,
    press: Press<On>,
    loose: Option<Piece>,
    /// The loose piece was cut out of the sheet: the step is open until it lies again.
    cut: bool,
    /// Thin lines over the sheet, to count points
    grid: bool,
    /// The song that played when the note was opened that asks for one, and its album
    songs: [Song; 2],
    under: Option<Under>,
    under_there: bool,
    making: Option<Box<Making>>,
    finder: Finder,
    path: Option<String>,
    opening: Option<Asked<Res<Opened>>>,
    /// What is opened is only what lay here the last time.
    again: bool,
    /// The file that is remembered for the next time
    lay: String,
    /// It could not be read just now, but it may still be there.
    lay_waits: bool,
    failed: bool,
    want: Option<Want>,
    asks: Option<Use>,
    photo: Option<(Use, Asked<Res<files::Dots>>)>,
    /// A picture could not be read: said for so many seconds
    no_photo: f32,
    /// Uploads that wait for the next chance
    drops: Vec<Upload>,
    /// The same for a stamp
    not_kept: f32,
    /// The same when there is no memory
    no_room: f32,
    /// What was picked in the note that is on its way back
    next: Option<(About, usize)>,
    /// The last note was used with the buttons.
    by_buttons: bool,
    /// Where the pen was last: there the lens goes
    seen_last: (f32, f32),
    /// The colours and widths were changed since they were kept.
    fresh_tools: bool,
    remembered: bool,
    /// The button that picks a colour is down and has done nothing yet: let go it does something else.
    armed: bool,
    /// Buttons that were pressed while the pen drew
    late: Keys,
    fresh: bool,
    closed: bool,
}
impl Page {
    fn new() -> Page {
        Page {
            hand: Hand::default(),
            noise: Noise::default(),
            rustle: Default::default(),
            easel: None,
            tools: Tools::new(tools::ALL).with_notes(),
            nib: Nib::default(),
            does: Does::Nothing,
            laid: Laid { at: (0.0, 0.0), up: 0.0, still: 9.0 },
            acts: VecDeque::new(),
            last: (0.0, 0.0),
            still: 0,
            keep: Keeper::new(Kind::Paint, "png"),
            sent: false,
            gone: Vec::new(),
            depth: 2,
            sheet: None,
            stamps: Stamps::default(),
            stamp: stamps::first(),
            held_stamp: None,
            keeps_stamp: None,
            letters: None,
            face: 0,
            tray: Default::default(),
            press: Press::default(),
            loose: None,
            cut: false,
            grid: false,
            songs: Default::default(),
            under: None,
            under_there: false,
            making: None,
            finder: Finder::default(),
            path: None,
            opening: None,
            again: false,
            lay: String::new(),
            lay_waits: false,
            failed: false,
            want: None,
            asks: None,
            photo: None,
            no_photo: 0.0,
            drops: Vec::new(),
            not_kept: 0.0,
            no_room: 0.0,
            next: None,
            by_buttons: false,
            seen_last: (160.0, 100.0),
            fresh_tools: false,
            remembered: false,
            armed: false,
            late: Keys(0),
            fresh: true,
            closed: false,
        }
    }

    // ---- the sheet

    /// The hand begins something on it: a new drawing remembers the song that plays then.
    fn begun(&mut self, m: &Moment) {
        if self.keep.note.song.title.is_empty() && self.keep.is_new() {
            self.keep.note.song = song_of(m, false);
            self.finder.seek(&self.keep.note.song);
        }
    }
    /// Something was changed on it.
    fn touched(&mut self, m: &Moment) {
        self.begun(m);
        self.keep.touched();
    }
    /// No undo is being worked out, and nothing waits for one.
    fn is_free(&self) -> bool {
        self.acts.is_empty() && self.easel.as_ref().is_none_or(|e| !e.canvas.is_behind())
    }
    /// Does what the hand has done, until about `most` points were looked at. True when something was done.
    fn go_on(&mut self, most: u32) -> bool {
        let mut did = false;
        let Page { easel: Some(e), acts, keep, loose, cut, no_room, .. } = self else { return false };
        let c = &mut e.canvas;
        let from = c.spent();
        // a stroke that is open takes the next points, a piece that was cut out has to lie again first
        while !c.is_behind() && (!c.is_busy() || c.is_drawing()) && c.spent().wrapping_sub(from) < most {
            let Some(act) = acts.pop_front() else { break };
            did = true;
            match act {
                Act::Down(pen, x, y) => _ = c.stroke(&pen, x, y),
                Act::Go(x, y) => c.stroke_to(x, y),
                Act::Rest => c.stroke_rests(),
                Act::Up => {
                    c.stroke_ends();
                    keep.touched();
                }
                Act::Shape(pen, shape, a, b) => {
                    c.begin();
                    c.shape(&pen, shape, a, b);
                    c.end();
                    keep.touched();
                }
                Act::Fill(x, y, color) => {
                    c.fill_slowly(x, y, color);
                    if most == u32::MAX {
                        c.poured();
                    }
                    keep.touched();
                }
                Act::Cut(way) => {
                    if room::ask(ANEW).is_err() {
                        *no_room = 3.0;
                    } else if let Some(p) = Piece::cut(c, &way) {
                        c.begin();
                        p.lift(c);
                        (*loose, *cut) = (Some(p), true);
                    }
                }
                Act::Undo(back) => {
                    if if back { c.undo() } else { c.redo() } {
                        keep.touched();
                    }
                }
            }
        }
        did
    }
    /// One change of the sheet that is one step of undo
    fn change(&mut self, m: &Moment, f: impl FnOnce(&mut Canvas)) -> bool {
        let Some(e) = &mut self.easel else { return false };
        if !e.canvas.begin() {
            return false;
        }
        f(&mut e.canvas);
        e.canvas.end();
        self.touched(m);
        true
    }
    /// `fresh`: the button has just been pressed. One that is only held does not pile up more than can be done.
    fn undo(&mut self, back: bool, fresh: bool) -> bool {
        if !fresh && !self.is_free() {
            return false;
        }
        self.acts.push_back(Act::Undo(back));
        self.go_on(LOAD)
    }
    /// Another sheet. The one that lay here is saved on its own, or goes into the tin. False: it has to stay, because there is no
    /// memory to save it.
    fn put(&mut self, e: Option<Easel>, keep: Keeper, throws: bool, out: &mut Vec<Intent>) -> bool {
        self.settle();
        self.save(0, true, out);
        if self.keep.is_dirty() {
            return false;
        }
        let mut old = core::mem::replace(&mut self.keep, keep);
        if throws {
            old.throw(out);
        }
        if old.unsaved() {
            self.gone.push(old);
        }
        (self.sent, self.lay_waits) = (false, false);
        if let Some(old) = &mut self.easel {
            old.leave(&mut self.drops);
        }
        self.easel = e;
        self.no_under();
        self.tools.dots = self.easel.as_ref().is_some_and(|e| e.canvas.w <= 64);
        self.tools.mirror = false;
        self.grid = self.tools.dots;
        self.finder.seek(&self.keep.note.song);
        true
    }
    fn no_under(&mut self) {
        self.under = None;
        if core::mem::take(&mut self.under_there) {
            self.drops.push(Upload { tex: PHOTO, what: Fill::Drop });
        }
    }
    /// Everything that is only begun is brought to an end: a stroke, a shape, a loose piece. An undo that takes longer goes on
    /// afterwards.
    fn settle(&mut self) {
        let does = core::mem::replace(&mut self.does, Does::Nothing);
        let Page { nib, easel: Some(e), acts, tools, last, keep, .. } = self else { return };
        match does {
            Does::Line => {
                nib.end(line(e, tools, acts));
                acts.push_back(Act::Up);
            }
            Does::Ruler(a, pen) if e.canvas.is_behind() || !e.canvas.is_busy() => {
                let shape = tools.shape;
                acts.push_back(Act::Shape(pen, shape, a, straight(shape, a, whole(e.on(*last)))));
            }
            Does::Ruler(..) => {
                e.canvas.end();
                keep.touched();
            }
            _ => {}
        }
        // a fill and a line that comes back are nearly done
        e.canvas.poured();
        _ = (0..8).all(|_| e.canvas.work());
        self.go_on(u32::MAX);
        self.lay();
        self.go_on(u32::MAX);
    }
    /// The loose piece goes down where it is.
    fn lay(&mut self) -> bool {
        let (Some(p), Some(e)) = (&mut self.loose, &mut self.easel) else { return false };
        if !self.cut && !e.canvas.begin() {
            return false;
        }
        p.put(&mut e.canvas);
        e.canvas.end();
        self.cut = false;
        self.loose = None;
        self.drops.push(Upload { tex: PIECE, what: Fill::Drop });
        self.keep.touched();
        true
    }
    /// It goes away: back to where it was cut out, or for good.
    fn no_loose(&mut self, m: &Moment, for_good: bool) {
        if self.loose.take().is_some() {
            self.drops.push(Upload { tex: PIECE, what: Fill::Drop });
        }
        if let (true, Some(e)) = (core::mem::take(&mut self.cut), &mut self.easel) {
            if !for_good {
                e.canvas.revert();
            }
            e.canvas.end();
            if for_good {
                self.touched(m);
            }
        }
    }
    /// Something is not on the card, and it was told so.
    fn is_refused(&self) -> bool {
        self.keep.failed().is_some() || self.gone.iter().any(|k| k.failed().is_some())
    }
    fn save(&mut self, ms: u32, now: bool, out: &mut Vec<Intent>) -> bool {
        let was = self.is_refused();
        self.gone.retain_mut(|k| {
            // its contents are with the card already
            k.step(ms, out, || (Box::new(Vec::new()), None));
            k.unsaved()
        });
        let free = self.is_free();
        let Some(e) = &mut self.easel else { return was != self.is_refused() };
        if e.canvas.is_busy() || !free {
            return was != self.is_refused();
        }
        // the whole sheet is looked at only when it is time
        let due = now || self.keep.is_due(ms);
        if due && self.keep.is_new() && !self.sent && self.keep.unsaved() && e.canvas.is_empty() {
            // nothing was drawn, or all of it was taken back: nothing is left in the drawer
            let mut keep = Keeper::new(Kind::Paint, "png");
            (keep.note.pin, keep.note.song) = (self.keep.note.pin, self.keep.note.song.clone());
            self.keep = keep;
            if self.closed {
                self.keep.leave();
            }
        }
        if now {
            self.keep.now();
        }
        let mut body: Box<dyn Body> = Box::new(Vec::new());
        if self.keep.is_due(ms) {
            // rather no way back than a drawing that is not on the card
            let made = Drawing::of(&e.canvas, self.depth).or_else(|_| {
                e.canvas.begin_here();
                Drawing::of(&e.canvas, self.depth)
            });
            match made {
                Ok(d) => (body, self.sent) = (Box::new(d), true),
                Err(_) => {
                    // it stays, and is asked for again
                    self.keep.touched();
                    self.keep.stay();
                    self.no_room = 3.0;
                    return true;
                }
            }
        }
        self.keep.step(ms, out, || (body, None));
        was != self.is_refused()
    }

    // ---- what the hand does

    fn on_sheet(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, picks: bool) -> bool {
        let f = self.hand.finger;
        let Some(e) = &mut self.easel else { return false };
        let on = e.on(f.at);
        match f.phase {
            Phase::Down => {
                if self.tools.has(f.at) {
                    return false;
                }
                if picks {
                    self.does = Does::Picks;
                    return self.pick(on);
                }
                if let Some(p) = &self.loose {
                    let ((x, y), (w, h)) = (p.at, p.size());
                    let near = 10.0 / e.zoom() as f32;
                    let there = Rect::new(x, y, w, h).inset(-near).has(on.0, on.1);
                    self.does = if there { Does::Drags((on.0 - x, on.1 - y)) } else { Does::Taps };
                    return there;
                }
                (self.last, self.still) = (f.at, 0);
                self.rustle.begin();
                self.does = match self.tools.tool {
                    Tool::Bucket | Tool::Words => Does::Taps,
                    Tool::Scissors => Does::Lasso(vec![on]),
                    Tool::Ruler => Does::Ruler(whole(on), self.tools.pen()),
                    Tool::Stamp => {
                        let (w, h, px) = (*self.stamp).clone();
                        let mut p = Piece::new(w, h, px, on);
                        (1..self.tools.width()).for_each(|_| _ = p.larger(true));
                        self.loose = Some(p);
                        Does::Stamp
                    }
                    _ => {
                        self.nib.begin(f.at);
                        Does::Line
                    }
                };
                self.stamp_under(on);
                self.begun(m);
                true
            }
            Phase::Held => match &mut self.does {
                Does::Nothing | Does::Taps => false,
                Does::Picks => self.pick(on),
                Does::Line => {
                    let Page { nib, easel: Some(e), acts, tools, rustle, last, still, .. } = self else {
                        return false;
                    };
                    if f.at == *last {
                        *still = still.saturating_add(1);
                        if *still < STILL {
                            return false;
                        }
                        nib.rests(line(e, tools, acts));
                        if tools.tool == Tool::Spray {
                            // a spray can goes on where it is held
                            acts.push_back(Act::Rest);
                            rustle.go(m, i, out, Tool::Spray, f.at.0, 3.0);
                        }
                        return self.go_on(LOAD);
                    }
                    let long = libm::hypotf(f.at.0 - last.0, f.at.1 - last.1);
                    (*last, *still) = (f.at, 0);
                    rustle.go(m, i, out, tools.tool, f.at.0, long);
                    nib.go(f.at, line(e, tools, acts));
                    if tools.tool == Tool::Crayon {
                        tools.crayons.wears(tools.color, long / e.zoom() as f32);
                    }
                    self.go_on(LOAD)
                }
                Does::Ruler(a, pen) => {
                    if f.at == self.last {
                        return false;
                    }
                    self.last = f.at;
                    self.rustle.go(m, i, out, Tool::Pencil, f.at.0, 2.0);
                    if e.canvas.is_behind() || !self.acts.is_empty() {
                        return false;
                    }
                    let b = straight(self.tools.shape, *a, whole(on));
                    e.canvas.begin();
                    e.canvas.revert();
                    e.canvas.shape(pen, self.tools.shape, *a, b);
                    true
                }
                Does::Stamp => {
                    self.stamp_under(on);
                    true
                }
                Does::Lasso(way) => {
                    let l = way[way.len() - 1];
                    let far = libm::hypotf(on.0 - l.0, on.1 - l.1) * e.zoom() as f32;
                    if far >= 4.0 && way.len() < 600 {
                        way.push(on);
                    }
                    far >= 4.0
                }
                Does::Drags(d) => {
                    let to = (on.0 - d.0, on.1 - d.1);
                    let (w, h) = (e.canvas.w as f32, e.canvas.h as f32);
                    self.loose.as_mut().is_some_and(|p| {
                        let (pw, ph) = p.size();
                        // a corner of it can always be reached
                        let to = (to.0.clamp(6.0 - pw, w - 6.0), to.1.clamp(6.0 - ph, h - 6.0));
                        core::mem::replace(&mut p.at, to) != to
                    })
                }
            },
            Phase::Up => {
                match core::mem::replace(&mut self.does, Does::Nothing) {
                    Does::Nothing => return false,
                    Does::Picks | Does::Drags(_) => {}
                    Does::Line => {
                        let Page { nib, easel: Some(e), acts, tools, .. } = self else { return false };
                        nib.end(line(e, tools, acts));
                        acts.push_back(Act::Up);
                        self.go_on(LOAD);
                    }
                    Does::Ruler(a, pen) => {
                        let (b, shape) = (whole(on), self.tools.shape);
                        // or it was only touched
                        let long = (a.0 - b.0).abs().max((a.1 - b.1).abs()) * e.zoom() as i32 >= 4;
                        if !e.canvas.is_behind() && e.canvas.is_busy() {
                            if long {
                                self.keep.touched();
                            } else {
                                e.canvas.revert();
                            }
                            e.canvas.end();
                        } else if long {
                            self.acts.push_back(Act::Shape(pen, shape, a, straight(shape, a, b)));
                            self.go_on(LOAD);
                        }
                    }
                    Does::Stamp => {
                        if self.tools.has(f.at) {
                            self.no_loose(m, false);
                        } else {
                            self.noise.make_at(m, i, out, Sound::Stamp, f.at.0, 1.0);
                            self.lay();
                        }
                    }
                    Does::Lasso(way) => {
                        // the sheet is not saved while a piece of it is loose
                        self.save(0, true, out);
                        self.acts.push_back(Act::Cut(way));
                        self.go_on(LOAD);
                        if self.loose.is_some() {
                            self.rustle.cuts(m, i, out, f.at.0);
                        }
                    }
                    Does::Taps if f.far > 12.0 => return false,
                    Does::Taps if self.loose.is_some() => return self.lay(),
                    Does::Taps if self.tools.tool == Tool::Bucket => {
                        // without the mark of paint: near colours count as the same
                        let c = self.tools.color & !PAINT;
                        self.rustle.pours(m, i, out, f.at.0);
                        self.acts.push_back(Act::Fill(on.0 as i32, on.1 as i32, c));
                        self.go_on(LOAD);
                    }
                    Does::Taps => {
                        let (w, h) = (e.canvas.w as f32, e.canvas.h as f32);
                        let at = (on.0.clamp(0.0, w - 24.0), (on.1 - 10.0).clamp(0.0, h - 16.0));
                        let color = self.tools.color;
                        self.letters = Some(Letters::new(kit::tongue(m), self.face, at, w - at.0, color));
                        self.noise.make(m, i, out, Sound::Paper);
                    }
                }
                true
            }
            Phase::None => {
                self.does = Does::Nothing;
                false
            }
        }
    }
    /// The stamp in the hand, its middle under the pen
    fn stamp_under(&mut self, (x, y): (f32, f32)) {
        if let (Does::Stamp, Some(p)) = (&self.does, &mut self.loose) {
            let (w, h) = p.size();
            p.at = (x - w / 2.0, y - h / 2.0);
        }
    }
    fn pick(&mut self, (x, y): (f32, f32)) -> bool {
        self.armed = false;
        let e = self.easel.as_ref().filter(|e| !e.canvas.is_behind());
        let Some(c) = e.and_then(|e| e.canvas.colour(x as i32, y as i32)) else { return false };
        self.fresh_tools = true;
        core::mem::replace(&mut self.tools.color, c) != c
    }
    fn buttons(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut k = self.hand.keys;
        // pressed while the pen was still down
        let late = core::mem::take(&mut self.late);
        (k.down.0, k.again.0) = (k.down.0 | late.0, k.again.0 | late.0);
        let left = is_left(m);
        let mut draw = false;
        if let Some(e) = &mut self.easel {
            let speed = 260.0 * m.dt;
            if i.pad != (0.0, 0.0) {
                e.push(-i.pad.0 * speed, i.pad.1 * speed);
                draw = true;
            }
        }
        if self.loose.is_some() && !matches!(self.does, Does::Stamp) {
            return draw | self.loose_buttons(m, i, out);
        }
        let mut undo = (k.again.has(Keys::LEFT), k.again.has(Keys::RIGHT));
        if left {
            // the pen is in the left hand: the right one does the rest
            undo = (undo.0 || k.again.has(Keys::Y), undo.1 || k.again.has(Keys::A));
        }
        if undo.0 || undo.1 {
            let fresh = k.down.has(Keys::LEFT | Keys::RIGHT) || left && k.down.has(Keys::Y | Keys::A);
            draw |= self.undo(undo.0, fresh);
        }
        if k.again.has(Keys::UP | Keys::DOWN) {
            draw |= self.tools.wider(k.again.has(Keys::UP));
            self.fresh_tools = true;
        }
        let pick = if left { Keys::X } else { Keys::A };
        if k.down.has(pick) {
            self.armed = true;
        }
        let long = k.ms(pick) >= kit::LONG;
        let tapped = k.up.has(pick) && core::mem::take(&mut self.armed);
        if tapped && !left && !long {
            self.tools.turn_over();
            draw = true;
        }
        if (left && tapped && !long) || (!left && k.down.has(Keys::X)) {
            self.tools.hide();
            self.tools.crayons.open(self.tools.color);
            draw = true;
        }
        if (left && tapped && long) || (!left && k.down.has(Keys::Y)) {
            draw |= self.open(m, About::Main);
        }
        if k.down.has(Keys::B) {
            self.keep.leave();
            self.closed = true;
        }
        draw
    }
    /// Is there room to make a loose piece anew? If not, that is said.
    fn room(&mut self) -> bool {
        let room = room::ask(ANEW).is_ok();
        if !room {
            self.no_room = 3.0;
        }
        room
    }
    fn loose_buttons(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys;
        let did = self.press.step(&self.hand.finger, |(x, y)| LOOSE.iter().find(|b| b.1.has(x, y)).map(|b| b.0));
        let mut draw = self.press.moves(m.dt) | self.tray.step(m, &self.hand) | (did != kit::Did::Nothing);
        if let kit::Did::Down(_) = did {
            self.noise.make(m, i, out, Sound::Rubber);
        }
        let on = match did {
            kit::Did::Tap(on) => Some(on),
            _ if k.down.has(Keys::A) => Some(On::Put),
            _ if k.down.has(Keys::Y) => Some(On::More),
            _ if k.down.has(Keys::UP) => Some(On::Larger),
            _ if k.down.has(Keys::DOWN) => Some(On::Smaller),
            _ if k.down.has(Keys::RIGHT) => Some(On::Turn),
            _ => None,
        };
        draw |= on.is_some();
        let on = on.filter(|on| !matches!(on, On::Larger | On::Smaller | On::Turn) || self.room());
        match (on, &mut self.loose) {
            (Some(On::Put), _) => _ = self.lay(),
            (Some(On::Larger), Some(p)) => _ = p.larger(true),
            (Some(On::Smaller), Some(p)) => _ = p.larger(false),
            (Some(On::Turn), Some(p)) => p.turn(),
            (Some(On::More), _) => _ = self.open(m, About::Loose),
            _ => {}
        }
        if core::mem::take(&mut self.tray.back) || k.down.has(Keys::B) {
            self.no_loose(m, false);
            draw = true;
        }
        draw
    }

    // ---- the notes with choices

    fn choices(&self, m: &Moment, about: About) -> Vec<Choice> {
        let w = m.model.words();
        let tr = |k, e| w.tr(k, e);
        let Some(e) = &self.easel else { return Vec::new() };
        let c = &e.canvas;
        // tr: the lower of two layers of a drawing
        let back = tr("뒤 겹", "Back");
        // tr: the upper of two layers of a drawing
        let front = tr("앞 겹", "Front");
        let on = |p: Pair| Choice::new(w.say(p));
        match about {
            About::Main => {
                let paper = PAPERS.get(c.paper() as usize).map_or("", |p| w.say(*p));
                let cover = match self.keep.note.pin {
                    Pin::Cover if self.keep.note.song.path.ends_with('/') => tr("앨범", "Album"),
                    // tr: the drawing is the cover of the song
                    Pin::Cover => tr("곡", "Song"),
                    _ => "",
                };
                vec![
                    on(Pair("종이", "Paper")).value(paper),
                    on(Pair("겹", "Layers")).value(if c.active == 0 { back } else { front }),
                    on(Pair("대칭으로 그리기", "Mirror drawing")).on(self.tools.mirror),
                    // tr: shows a grid to draw by
                    on(Pair("격자 보기", "Show grid")).on(self.grid),
                    on(Pair("사진", "Photo")),
                    // tr: the drawing becomes the cover of a song or an album
                    on(Pair("표지로 쓰기", "Use as cover")).value(cover),
                    on(Pair("그린 과정", "Replay drawing")).off(c.trail(trail::FILE).is_empty()),
                    on(Pair("새 그림", "New drawing")),
                    // what the other edition has made is only read here
                    on(Pair("버리기", "Throw away")).off(
                        c.is_empty() && !self.sent && self.keep.is_new()
                            || self.keep.note.place == store::Place::Dsi && !self.keep.unsaved(),
                    ),
                ]
            }
            About::Paper => {
                let one = |(i, p): (usize, &Pair)| on(*p).on(c.paper() as usize == i);
                PAPERS.iter().enumerate().map(one).collect()
            }
            About::New => {
                let song = !self.songs[0].path.is_empty();
                let one = |(i, s): (usize, &(Pair, usize, usize))| {
                    on(s.0).value(&format!("{} x {}", s.1, s.2)).off(i >= 5 && !song)
                };
                SIZES.iter().enumerate().map(one).collect()
            }
            About::Layers => vec![
                Choice::new(front).on(c.active == 1),
                Choice::new(back).on(c.active == 0),
                on(Pair("다른 겹 가리기", "Hide other layer")).on(c.visible() != 3),
                // tr: the two layers change their places
                on(Pair("앞뒤 바꾸기", "Swap layers")),
                // tr: the two layers become one
                on(Pair("하나로 합치기", "Merge layers")),
                on(Pair("이 겹 비우기", "Clear this layer")),
                on(Pair("그림 좌우로 뒤집기", "Flip horizontally")),
                on(Pair("그림 위아래로 뒤집기", "Flip vertically")),
                on(Pair("겹 사이 깊이", "Layer depth")).value(&format!("{}", self.depth)),
            ],
            About::Photo => vec![
                // tr: the photo lies under the paper, to draw after it
                on(Pair("밑에 깔고 그리기", "Trace over it")),
                on(Pair("그림에 붙이기", "Paste into drawing")),
                // tr: the photo under the paper
                on(Pair("깐 사진 빼기", "Remove photo below")).off(self.under.is_none()),
            ],
            About::Cover => {
                let (n, [song, album]) = (&self.keep.note, &self.songs);
                let one = |c: Choice, s: &Song| {
                    let is = n.pin == Pin::Cover && !s.path.is_empty() && n.song.path == s.path;
                    c.value(&s.title).off(s.path.is_empty()).on(is)
                };
                vec![
                    one(on(Pair("지금 곡", "This song")), song),
                    one(on(Pair("지금 앨범", "This album")), album),
                    on(Pair("표지 아님", "Not a cover")).on(n.pin != Pin::Cover),
                ]
            }
            About::Loose => vec![
                on(Pair("좌우로 뒤집기", "Flip")),
                on(Pair("하나 더", "Duplicate")),
                on(Pair("스탬프로 남기기", "Save as stamp")),
                on(Pair("버리기", "Throw away")),
            ],
            About::Shape => {
                const NAMES: [Pair; 5] = [
                    // tr: shape to draw
                    Pair("선", "Line"),
                    // tr: shape to draw: a rectangle
                    Pair("네모", "Box"),
                    Pair("동그라미", "Circle"),
                    // tr: shape to draw: a filled rectangle
                    Pair("채운 네모", "Filled box"),
                    Pair("채운 동그라미", "Filled circle"),
                ];
                let is = |i: usize| Shape::ALL.get(i) == Some(&self.tools.shape);
                NAMES.iter().enumerate().map(|(i, n)| on(*n).on(is(i))).collect()
            }
            About::Stamp => vec![on(Pair("이 스탬프 버리기", "Throw away stamp"))],
        }
    }
    fn open(&mut self, m: &Moment, about: About) -> bool {
        self.tools.drop_strip();
        self.armed = false;
        if matches!(about, About::New | About::Cover) {
            // the one that is named there, also when another one has begun by the time the hand picks it
            self.songs = [song_of(m, false), song_of(m, true)];
        }
        let choices = self.choices(m, about);
        if choices.is_empty() {
            return false;
        }
        let (x, y) = self.hand.finger.at;
        let from = match about {
            About::Loose => LOOSE[4].1,
            About::Shape => Rect::new(x - 14.0, 200.0, 28.0, 40.0),
            About::Stamp => Rect::new(x - 14.0, y - 14.0, 28.0, 28.0),
            _ => tools::NOTES,
        };
        let s = Sheet::new(from, choices);
        // a ticked line in it is not the present one of several
        let s = if about == About::Main { s.begin(0) } else { s };
        self.sheet = Some((about, if core::mem::take(&mut self.by_buttons) { s.by_buttons() } else { s }));
        true
    }
    fn picked(&mut self, m: &Moment, about: About, i: usize, out: &mut Vec<Intent>) {
        match (about, i) {
            (About::Main, 0) => _ = self.open(m, About::Paper),
            (About::Main, 1) => _ = self.open(m, About::Layers),
            (About::Main, 2) => self.tools.mirror = !self.tools.mirror,
            (About::Main, 3) => self.grid = !self.grid,
            (About::Main, 4) => _ = self.open(m, About::Photo),
            (About::Main, 5) => _ = self.open(m, About::Cover),
            (About::Main, 6) => {
                let song = self.finder.found.map(|f| (f.0, self.keep.note.song.title.clone()));
                self.making = self.easel.as_ref().and_then(|e| Making::new(&e.canvas, MAKING, song).ok()).map(Box::new);
                if self.making.is_none() {
                    self.no_room = 3.0;
                }
            }
            (About::Main, 7) => _ = self.open(m, About::New),
            (About::Main, _) => self.throw(out),
            (About::Paper, i) => {
                if let Some(e) = &mut self.easel {
                    e.canvas.set_paper(i as u8);
                }
                // paper alone is no drawing
                if self.easel.as_ref().is_some_and(|e| !e.canvas.is_empty()) {
                    self.touched(m);
                }
            }
            (About::New, i) => {
                let paper = self.easel.as_ref().map_or(0, |e| e.canvas.paper());
                let Some(&(_, w, h)) = SIZES.get(i) else { return };
                let mut keep = Keeper::new(Kind::Paint, "png");
                if i >= 5 {
                    (keep.note.pin, keep.note.song) = (Pin::Cover, self.songs[i - 5].clone());
                }
                let there = easel::sheet(w, h, paper, SHEET).is_ok_and(|e| self.put(Some(e), keep, false, out));
                if !there {
                    self.no_room = 3.0;
                }
            }
            (About::Layers, 0..=2) => {
                if let Some(c) = self.easel.as_mut().map(|e| &mut e.canvas) {
                    let hides = (c.visible() != 3) != (i == 2);
                    if i < 2 {
                        c.active = 1 - i as u8;
                    }
                    c.set_visible(if hides { 1 << c.active } else { 3 });
                }
            }
            (About::Layers, DEPTH) => {
                self.depth = (self.depth + 1) % 5;
                self.fresh_tools = true;
                if let Some((_, s)) = &mut self.sheet {
                    s.choices[DEPTH].value = format!("{}", self.depth);
                    s.stay();
                }
            }
            (About::Layers, i) => {
                let did = self.change(m, |c| match i {
                    3 => c.swap(),
                    4 => c.merge(),
                    5 => c.erase(),
                    _ => c.flip(i == 7),
                });
                self.fresh |= did;
            }
            (About::Photo, 2) => self.no_under(),
            (About::Photo, i) => {
                self.asks = Some(if i == 0 { Use::Under } else { Use::Piece });
                self.want = Some(Want::Picture);
            }
            (About::Cover, 2) => {
                self.keep.note.pin = Pin::None;
                self.keep.touched();
            }
            (About::Cover, i) => {
                (self.keep.note.pin, self.keep.note.song) = (Pin::Cover, self.songs[i].clone());
                self.finder.seek(&self.keep.note.song);
                if self.easel.as_ref().is_some_and(|e| !e.canvas.is_empty()) {
                    self.keep.touched();
                }
            }
            (About::Loose, 0..=2) if !self.room() => {}
            (About::Loose, 0) => self.loose.iter_mut().for_each(|p| p.mirror()),
            (About::Loose, 1) => {
                // one goes down, the other stays in the hand
                if let Some(p) = &self.loose {
                    let (at, mut next) = (p.at, p.another());
                    next.at = (at.0 + 8.0, at.1 + 8.0);
                    if self.lay() {
                        self.loose = Some(next);
                    }
                }
            }
            (About::Loose, 2) => {
                if let Some(p) = &self.loose {
                    let s = p.as_stamp();
                    self.stamp = Arc::new(s.clone());
                    self.keeps_stamp = Some(stamps::save(out, s));
                    // it is in the hand for the next touch
                    self.tools.take(Tool::Stamp);
                    self.stamps.own_first();
                    self.fresh_tools = true;
                }
            }
            (About::Loose, _) => self.no_loose(m, true),
            (About::Shape, i) => {
                self.tools.shape = *Shape::ALL.get(i).unwrap_or(&Shape::Line);
                self.fresh_tools = true;
            }
            (About::Stamp, _) => {
                let Some(name) = self.held_stamp.take() else { return };
                let into_the_tin =
                    move |card: &dyn Files, b: &Bench| store::trash_sticker(card, &name, b.date).map(drop);
                self.keeps_stamp = Some(crate::work::write(out, into_the_tin));
            }
        }
    }
    /// Into the tin, and an empty sheet lies here.
    fn throw(&mut self, out: &mut Vec<Intent>) {
        self.settle();
        let (w, h, paper, empty) = match &self.easel {
            Some(e) => (e.canvas.w, e.canvas.h, e.canvas.paper(), e.canvas.is_empty()),
            None => (256, 192, 0, true),
        };
        let thrown = !empty || self.sent || !self.keep.is_new();
        let next = easel::sheet(w, h, paper, SHEET);
        if !next.is_ok_and(|e| self.put(Some(e), Keeper::new(Kind::Paint, "png"), thrown, out)) {
            self.no_room = 3.0;
        }
    }

    // ---- what comes from the card

    fn arrives(&mut self, m: &Moment, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        if let Some(path) = self.path.take() {
            match self.asks.take() {
                Some(what) => {
                    let size = self.easel.as_ref().map_or((256, 192), |e| (e.canvas.w, e.canvas.h));
                    let cover = what == Use::Piece && self.keep.note.pin == Pin::Cover;
                    self.photo = Some((what, files::photo(out, path, size, cover)));
                }
                None => self.opening = Some(files::open(out, path)),
            }
            draw = true;
        }
        let free = self.is_free();
        if let Some(o) = self.opening.as_ref().filter(|_| free).and_then(|o| o.take()) {
            (self.opening, draw) = (None, true);
            match o {
                Ok(o) => {
                    let keep = o.note.map_or_else(|| Keeper::new(Kind::Paint, "png"), Keeper::of);
                    if self.put(Some(Easel::new(o.canvas, SHEET)), keep, false, out) {
                        self.depth = o.depth.map_or(self.depth, |d| d.min(4));
                    } else {
                        self.no_room = 3.0;
                    }
                }
                Err(e) if self.again => {
                    // thrown away since, or the card does not answer: then it is looked for again the next time
                    self.lay_waits = e != Error::Missing;
                    self.easel = easel::sheet(256, 192, 0, SHEET).ok();
                }
                Err(_) => self.failed = true,
            }
        }
        if let Some((what, Some(p))) = self.photo.as_ref().filter(|_| free).map(|p| (p.0, p.1.take())) {
            self.photo = None;
            draw = true;
            match (p, what) {
                (Ok((w, h, px)), Use::Under) => {
                    self.no_under();
                    self.under = Some(Under { w, h, px: Some(px) });
                }
                (Ok((w, h, px)), Use::Piece) => {
                    self.settle();
                    if let Some(e) = &self.easel {
                        let (sw, sh) = (e.canvas.w as f32, e.canvas.h as f32);
                        let at = ((sw - w as f32) / 2.0, (sh - h as f32) / 2.0);
                        self.loose = Some(Piece::new(w, h, px, at));
                    }
                }
                (Err(_), _) => self.no_photo = 3.0,
            }
        }
        if let Some(r) = self.keeps_stamp.as_ref().and_then(|a| a.take()) {
            self.keeps_stamp = None;
            draw = true;
            self.stamps.again(out);
            if r.is_err() {
                self.not_kept = 3.0;
            }
        }
        for t in [&mut self.no_photo, &mut self.not_kept, &mut self.no_room] {
            if *t > 0.0 {
                *t -= m.dt;
                draw |= *t <= 0.0;
            }
        }
        draw | self.finder.step(m.model)
    }
}
/// The song that plays now. `album`: its folder stands for all of the album.
pub(crate) fn song_of(m: &Moment, album: bool) -> Song {
    let n = m.model.now();
    if n.len_ms == 0 {
        return Song::default();
    }
    let path = m.model.file_of(n.id).0;
    if album {
        let end = path.rfind('/').map_or(0, |i| i + 1);
        return Song { path: path[..end].into(), title: n.album_name.into(), artist: n.artist.into(), seconds: 0 };
    }
    Song { path, title: n.title.into(), artist: n.artist.into(), seconds: n.len_ms / 1000 }
}
pub(crate) fn is_left(m: &Moment) -> bool {
    m.model.setting(ft_view::model::Setting::LeftHand) == 1
}
/// Sixteenths of a point, as strokes have them
fn fine((x, y): (f32, f32)) -> (i32, i32) {
    ((x * 16.0) as i32, (y * 16.0) as i32)
}
fn whole((x, y): (f32, f32)) -> (i32, i32) {
    (libm::floorf(x) as i32, libm::floorf(y) as i32)
}
/// The places that the nib gives as a stroke on this sheet
fn line<'a>(e: &'a Easel, tools: &'a mut Tools, acts: &'a mut VecDeque<Act>) -> impl FnMut((f32, f32), bool) + 'a {
    move |at, first| {
        let (x, y) = fine(e.on(at));
        acts.push_back(if first { Act::Down(tools.pen(), x, y) } else { Act::Go(x, y) });
    }
}
/// A line near one of the eight directions becomes that one, a box that is nearly even becomes even.
fn straight(shape: Shape, a: (i32, i32), b: (i32, i32)) -> (i32, i32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (w, h) = (dx.abs(), dy.abs());
    let even = w.max(h);
    if (w - h).abs() * 12 < even {
        return (a.0 + dx.signum() * even, a.1 + dy.signum() * even);
    }
    match shape {
        Shape::Line if h * 14 < w => (b.0, a.1),
        Shape::Line if w * 14 < h => (a.0, b.1),
        _ => b,
    }
}
fn photo_below(p: &mut kit::Pen, u: &Under, at: Rect, wide: usize) {
    let k = at.w / wide as f32;
    let (w, h) = (u.w as f32, u.h as f32);
    let x = at.x + (at.w - w * k) / 2.0;
    let y = at.y + (at.h - h * k) / 2.0;
    let to = [(x, y), (x + w * k, y), (x, y + h * k), (x + w * k, y + h * k)];
    let uv = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
    p.l.quad(PHOTO, Blend::Alpha, to, uv, [Rgba([255, 255, 255, 120]); 4], [0.0; 4]);
}

impl Toy for Page {
    fn group(&self) -> u16 {
        art::PAINT
    }
    fn also(&self) -> &'static [u16] {
        kit::ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        if !core::mem::replace(&mut self.remembered, true) {
            let kept = m.model.kept(page::PAINT);
            if let [depth, face, rest @ ..] = kept {
                (self.depth, self.face) = (*depth.min(&4), *face as usize);
                self.lay = self.tools.remember(rest).into();
            }
            if self.path.is_none() {
                self.again = true;
                if self.lay.is_empty() {
                    self.opening = Some(files::blank(out, (256, 192), 0));
                } else {
                    self.path = Some(self.lay.clone());
                }
            }
        }
        draw |= self.arrives(m, out);
        if let Some(e) = &mut self.easel {
            // the last part of it is to be seen, too
            draw |= e.moves(m.dt) | e.canvas.is_behind();
            e.canvas.work();
        }
        draw |= self.go_on(LOAD);
        if let Some((about, n)) = self.next.filter(|_| self.sheet.is_none() && self.is_free()) {
            self.next = None;
            self.picked(m, about, n, out);
            self.by_buttons = false;
            draw = true;
        }
        if let Some(mk) = &mut self.making {
            draw |= mk.step(m, i, &self.hand, &mut self.noise, out);
            if core::mem::take(&mut mk.bar.back) || self.hand.keys.down.has(Keys::B) {
                mk.leave(&mut self.drops);
                self.making = None;
                draw = true;
            }
        } else if self.opening.is_some() || self.failed || self.easel.is_none() {
            draw |= self.tray.step(m, &self.hand);
            if core::mem::take(&mut self.tray.back) || self.hand.keys.down.has(Keys::B) {
                self.closed = true;
                self.keep.leave();
            }
        } else if self.sheet.is_some() {
            draw |= self.step_sheet(m, i, out);
        } else if self.letters.is_some() {
            draw |= self.step_letters(m, i, out);
        } else if self.stamps.open {
            let (order, moves) = self.stamps.step(m.dt, &self.hand, out);
            draw |= moves;
            match order {
                Some(stamps::Order::Took(s)) => {
                    self.stamp = s;
                    self.noise.make(m, i, out, Sound::Paper);
                }
                Some(stamps::Order::Held(name)) => {
                    self.held_stamp = Some(name);
                    draw |= self.open(m, About::Stamp);
                }
                None => {}
            }
        } else {
            draw |= self.stamps.step(m.dt, &self.hand, out).1;
            draw |= self.step_tools(m, i, out);
        }
        draw |= self.lies(m);
        draw |= self.save(i.dt, false, out);
        // it could not be saved: it stays here until it is left once more
        self.closed &= self.keep.is_leaving() || self.easel.is_none();
        let (note, new) = (&self.keep.note, self.keep.is_new());
        let is_kept = if new { self.lay.is_empty() || self.lay_waits } else { note.is_at(&self.lay) };
        if !is_kept && self.opening.is_none() && self.path.is_none() && !self.failed {
            self.lay = if new { String::new() } else { note.path() };
            self.fresh_tools = true;
        }
        if self.fresh_tools && !self.hand.finger.is_down() && self.sheet.is_none() {
            self.fresh_tools = false;
            let mut kept = vec![self.depth, self.face as u8];
            self.tools.keep(&mut kept);
            kept.extend(self.lay.bytes());
            out.push(Intent::Keep(page::PAINT, kept));
        }
        draw
    }
    fn rest(&self) -> u32 {
        self.making.as_ref().map_or(u32::MAX, |mk| mk.bar.rest())
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        if let Some(w) = &mut self.letters {
            w.make(t);
        }
        let p = &mut kit::Pen::new(m, l, t);
        if let Some(mk) = &self.making {
            return mk.top(p, self.depth, is_left(m));
        }
        kit::mat(p, kit::Side::Top);
        let Some(e) = &self.easel else { return };
        if self.opening.is_some() || self.failed {
            return;
        }
        e.draw_above(p, self.depth, |_, _| {});

        let (at, wide) = (e.above(), e.canvas.w);
        let z = if wide > 0 && e.canvas.h > 240 { 0.0 } else { easel::depth_of(e.canvas.active, self.depth) };
        if let Some(piece) = self.letters.as_ref().and_then(|w| w.piece.as_ref()).or(self.loose.as_ref()) {
            let down = self.letters.is_some() || matches!(self.does, Does::Stamp);
            p.l.clip(Some(at));
            piece.draw(p, PIECE, at, wide, z, !down);
            p.l.clip(None);
        }
        e.frame_above(p);
        if e.canvas.active == 0 {
            let s = p.tr("뒤 겹", "Back");
            kit::label(p, (362.0, 24.0), 66.0, s, 0.03);
        }
        e.tool_above(p, (self.tools.tool, self.tools.color), self.laid.at, self.laid.up, is_left(m), self.depth);
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut kit::Pen::new(m, l, t);
        if let Some(mk) = &mut self.making {
            return mk.bottom(p);
        }
        kit::mat(p, kit::Side::Bottom);
        let shown = self.easel.as_ref().filter(|_| self.opening.is_none() && !self.failed);
        let Some(e) = shown else {
            if self.opening.is_none() {
                let s = match self.failed {
                    true => p.tr("열 수 없는 그림", "Can't open this drawing"),
                    false => p.tr("메모리 부족", "Not enough memory"),
                };
                let on =
                    kit::askew(p, (160.0, 100.0), (200.0, 88.0), -0.02, kit::Stock::Cream, kit::Ruling::Plain, 0.0);
                let wide = (p.t.width(ft_draw::Font::Pen, s) as f32).min(176.0);
                p.hand(on.at(-wide / 2.0, -12.0), -0.02, 178.0, kit::INK, s);
            }
            self.tray.draw(p);
            if let Some((_, s)) = &mut self.sheet {
                s.draw(p);
            }
            return;
        };
        if let Some(w) = &self.letters {
            w.draw(p);
            self.tray.draw(p);
            return;
        }
        let wide = e.canvas.w;
        let under = self.under.as_ref().filter(|u| u.px.is_none());
        e.draw_below(p, |p, at| {
            if let Some(u) = under {
                photo_below(p, u, at, wide);
            }
        });
        if self.grid {
            e.grid(p);
        }
        let loose = self.loose.is_some() && !matches!(self.does, Does::Stamp);
        if let Some(piece) = &self.loose {
            p.l.clip(Some(easel::VIEW));
            piece.draw(p, PIECE, e.below(), wide, 0.0, loose);
            p.l.clip(None);
        }
        if let Does::Lasso(way) = &self.does {
            for (i, w) in way.windows(2).enumerate() {
                let c = if i % 2 == 0 { kit::INK } else { Rgba::hex(0xF6F2E8) };
                kit::stroke(p, e.from(w[0]), e.from(w[1]), i as u32, 1.0, c);
            }
        }
        self.stamps.draw(p, STAMPS);
        if loose {
            self.tray.draw(p);
            for (on, at) in LOOSE {
                let s = match on {
                    On::Put => p.tr("놓기", "Place"),
                    On::Larger => "+",
                    On::Smaller => "-",
                    // tr: key: turns a loose piece of the drawing
                    On::Turn => p.tr("돌리기", "Turn"),
                    On::More => p.tr("더", "More"),
                };
                kit::button(p, at, s, self.press.feel(on));
            }
        } else {
            self.tools.notes_out = self.sheet.is_some();
            self.tools.draw(p, e.zoom(), e.canvas.has_undo());
        }
        let wrong = if self.no_room > 0.0 {
            p.tr("메모리 부족", "Not enough memory")
        } else if self.is_refused() || self.not_kept > 0.0 {
            p.tr("카드에 쓸 수 없음", "Can't write to the card")
        } else if self.no_photo > 0.0 {
            p.tr("열 수 없는 사진", "Can't open this photo")
        } else {
            ""
        };
        if !wrong.is_empty() {
            kit::label(p, (160.0, 18.0), 260.0, wrong, -0.015);
        }
        if let Some((_, s)) = &mut self.sheet {
            s.draw(p);
        }
    }
    fn back(&self) -> bool {
        self.closed && self.keep.is_gone()
    }
    fn leave(&mut self, _: &mut Vec<Intent>) {
        if let Some(mk) = &mut self.making {
            mk.leave(&mut self.drops);
        }
        self.making = None;
        self.no_under();
        self.stamps.leave();
        if let Some(e) = &mut self.easel {
            e.leave(&mut self.drops);
        }
        if self.loose.take().is_some() {
            self.drops.push(Upload { tex: PIECE, what: Fill::Drop });
        }
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.settle();
        self.save(0, true, out);
    }
    fn unsaved(&self) -> bool {
        self.keep.unsaved() || self.cut || !self.acts.is_empty() || self.gone.iter().any(|k| k.unsaved())
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        out.append(&mut self.drops);
        if let Some(mk) = &mut self.making {
            self.fresh |= mk.uploads(out);
            return;
        }
        if let Some(e) = &mut self.easel {
            self.fresh |= e.uploads(out);
        }
        if let Some(Under { w, h, px }) = &mut self.under {
            if let Some(px) = px.take() {
                let side = |n: usize| n.next_power_of_two().max(8) as u16;
                self.under_there = true;
                let make = Fill::Make { w: side(*w), h: side(*h), clear: true, smooth: false };
                out.push(Upload { tex: PHOTO, what: make });
                let (tw, th) = (w.next_multiple_of(8), h.next_multiple_of(8));
                let one = |x: usize, y: usize| if x < *w && y < *h { easel::chip(px[y * *w + x]) } else { 0 };
                let tiles = ft_draw::tiled(tw, th, one);
                let what = Fill::Part { x: 0, y: 0, w: tw as u16, h: th as u16, tiles };
                out.push(Upload { tex: PHOTO, what });
                self.fresh = true;
            }
        }
        if let Some(p) = self.letters.as_mut().and_then(|w| w.piece.as_mut()).or(self.loose.as_mut()) {
            p.uploads(PIECE, out);
        }
        self.stamps.uploads(STAMPS, out);
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        match g {
            Given::File(path) => self.path = Some(path),
            _ => self.asks = None,
        }
        self.fresh = true;
    }
    fn may_dim(&self) -> bool {
        self.making.as_ref().is_none_or(|m| m.may_dim())
    }
}
impl Page {
    fn step_sheet(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some((about, s)) = &mut self.sheet else { return false };
        let about = *about;
        let did = s.step(m.dt, &self.hand);
        let draw = s.moves() || did != Picked::Nothing;
        match did {
            Picked::One(n) => {
                // a further note comes when this one has gone, and shows at once what the buttons are at
                (self.next, self.by_buttons) = (Some((about, n)), s.is_by_buttons());
                self.noise.make(m, i, out, Sound::Pencil);
                if about == About::Layers && n == DEPTH {
                    self.next = None;
                    self.picked(m, about, n, out);
                }
            }
            Picked::Gone => self.sheet = None,
            Picked::Nothing => {}
        }
        draw
    }
    fn step_letters(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let Some(w) = &mut self.letters else { return false };
        let (ends, mut draw) = w.step(m, i, &self.hand, &mut self.noise, out);
        draw |= self.tray.step(m, &self.hand);
        self.fresh_tools |= self.face != w.which();
        self.face = w.which();
        let gone = core::mem::take(&mut self.tray.back) || ends == Some(Ends::Gone);
        if gone || ends == Some(Ends::Done) {
            self.loose = w.piece.take().filter(|_| !gone);
            self.letters = None;
            if self.loose.is_none() {
                self.drops.push(Upload { tex: PIECE, what: Fill::Drop });
            }
            draw = true;
        }
        draw
    }
    /// The tool follows the pen on the upper screen, where no hand covers it, and goes back to its place when the hand rests.
    fn lies(&mut self, m: &Moment) -> bool {
        let f = self.hand.finger;
        let draws = matches!(self.does, Does::Line | Does::Lasso(_)) && f.is_down();
        let l = &mut self.laid;
        let mut moved = false;
        if let (true, Some(e)) = (draws, &self.easel) {
            // at the end of the line, which is a little behind a quick pen
            let line = self.nib.tip().filter(|_| matches!(self.does, Does::Line));
            let at = e.on(line.unwrap_or(f.at));
            let at = (at.0.clamp(0.0, e.canvas.w as f32), at.1.clamp(0.0, e.canvas.h as f32));
            moved = core::mem::replace(&mut l.at, at) != at;
            l.still = 0.0;
        } else {
            l.still += m.dt;
        }
        let up = (l.still < 0.7) as u8 as f32;
        toward(&mut l.up, up, m.dt, if up > 0.0 { 0.08 } else { 0.3 }) | moved
    }
    fn step_tools(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let loose = self.loose.is_some() && !matches!(self.does, Does::Stamp);
        let box_open = self.tools.crayons.open;
        let mut draw = false;
        let busy = !matches!(self.does, Does::Nothing | Does::Taps);
        if !loose {
            let (order, moves) = self.tools.step(m, &self.hand);
            draw |= moves;
            match order {
                Some(Order::Undo | Order::Redo) => {
                    self.noise.make_at(m, i, out, Sound::Key, 270.0, 0.7);
                    draw |= self.undo(order == Some(Order::Undo), true);
                }
                Some(Order::Zoom) => {
                    self.noise.make_at(m, i, out, Sound::Key, 300.0, 0.7);
                    if let Some(e) = &mut self.easel {
                        e.nearer(self.seen_last);
                    }
                }
                Some(Order::Took(t) | Order::Again(t)) => {
                    (self.fresh_tools, self.armed) = (true, false);
                    self.rustle.takes(m, i, out, t, self.hand.finger.at.0);
                    match (t, order == Some(Order::Again(t))) {
                        (Tool::Stamp, _) => self.stamps.open(out),
                        (Tool::Ruler, true) => _ = self.open(m, About::Shape),
                        (Tool::Bucket | Tool::Scissors | Tool::Words, _) | (_, false) => {}
                        _ => self.tools.show_width(4.0),
                    }
                }
                Some(Order::Look(at, down)) => {
                    if let Some(e) = &mut self.easel {
                        if !e.look(at) && down {
                            e.nearer(at);
                        }
                    }
                }
                Some(Order::Dip(at)) => {
                    let on = self.easel.as_ref().map(|e| e.on(at));
                    if let Some(on) = on {
                        self.pick(on);
                    }
                }
                Some(Order::Notes) => {
                    self.noise.make_at(m, i, out, Sound::Paper, tools::NOTES.x, 0.8);
                    self.open(m, About::Main);
                }
                Some(Order::Changed) => self.fresh_tools = true,
                None => {}
            }
            draw |= order.is_some();
            if core::mem::take(&mut self.tools.back) {
                self.closed = true;
                self.keep.leave();
            }
        }
        // the box takes all buttons and the pen until it is closed
        if !box_open && !self.tools.crayons.open && !self.stamps.open && self.sheet.is_none() {
            let left = is_left(m);
            let picks = self.hand.keys.held.has(if left { Keys::X } else { Keys::A });
            draw |= self.on_sheet(m, i, out, picks);
            if self.hand.finger.phase == Phase::Up && self.hand.finger.at.1 < 200.0 {
                self.seen_last = self.hand.finger.at;
            }
            if !busy {
                draw |= self.buttons(m, i, out);
            } else {
                // both hands are quick: what the other one presses counts as soon as the line is drawn
                let picks = if left { Keys::X } else { Keys::A };
                self.late.0 |= self.hand.keys.down.0 & !picks.0;
            }
        }
        draw
    }
}
