// SPDX-License-Identifier: GPL-3.0-only
//! Sticky notes. One note lies below between its pens and the pads; what it will stick to stands above. Stuck on,
//! it leaves the desk and goes up there. The player shows it when its song, or its moment, comes (`ft_view::stuck`).
use crate::{
    art::{self, sticky as pads},
    kit::{self, Bar, Board, Choice, Did, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Side, Sound},
    made::{self, Everything, Finder, Way, PAPERS},
    paint::{
        self,
        canvas::{self, ink, Canvas},
        easel::Nib,
        files,
        noise::Rustle,
        piece::Piece,
        tools::Tool,
    },
    work::{Asked, Keeper, Large},
};
use alloc::{boxed::Box, string::String, sync::Arc, vec, vec::Vec};
use ft_base::Res;
use ft_draw::{Blend, Fill, Font, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::{
    sticky::{in_order, MOST},
    store::{self, Note, Pin},
};
use ft_view::{
    input::Phase,
    model::{Kind as Row, Model, Shelf},
    scene::Moment,
    toy::{Given, Toy, Want},
    words, Input, Intent,
};
use leaf::{Goal, Leaf, Opened, H, TEXT, W};
use wall::Wall;

mod leaf;
#[cfg(test)]
mod tests;
pub mod wall;

pub fn new() -> Box<dyn Toy> {
    Box::new(Desk::new())
}
pub const ALSO: &[u16] = &[art::TABLE, ft_view::art::CASSETTE, art::PAINT];

/// Pictures of the page: four for two notes, one for a photograph on its way, the notes above, the photo they stick to
const PIECE: Tex = Tex::page(4);
const WALL: u16 = 5;
const PHOTO: u16 = 6;
/// Seconds for a note on its way up or down, and for a colour that is pulled from its pad
const FLIES: f32 = 0.36;
const PULLS: f32 = 0.14;
/// How large a note is on what it sticks to
const SMALL: f32 = 0.42;
const TOOLS: [Tool; 3] = [Tool::Pen, Tool::Marker, Tool::Eraser];
const INKS: [u16; 3] = [leaf::INK, canvas::rgb(190, 50, 44), canvas::rgb(40, 78, 150)];
/// The middle of the sleeve, and from there to its edge
const SLEEVE: ((f32, f32), f32) = ((200.0, 122.0), 84.0);
/// Where notes lie round it, the first one first
const PLACES: [(f32, f32, f32); MOST] = [
    (112.0, 62.0, -0.07),
    (290.0, 70.0, 0.05),
    (108.0, 130.0, 0.04),
    (294.0, 138.0, -0.05),
    (114.0, 196.0, -0.03),
    (288.0, 204.0, 0.06),
    (202.0, 46.0, 0.02),
    (200.0, 200.0, -0.04),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    Tool(u8),
    Undo,
    Pad(u8),
    Goal,
    More,
    Stick,
    /// The words are written.
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Goal,
    More,
}
/// The line of `Menu::More` that brings `Menu::Goal`
const PLACE: usize = 0;
/// What the pen does on the note
#[derive(Clone, Copy, PartialEq)]
enum Does {
    Nothing,
    Draws {
        last: (f32, f32),
    },
    /// Moves the photograph: where it was held
    Moves((f32, f32)),
}
/// A note between the desk and what it sticks to
struct Up {
    leaf: Leaf,
    /// 0 on the desk, 1 up there
    t: f32,
    slot: usize,
    /// Not up: into the tin
    away: bool,
}
struct Down {
    note: Option<Arc<Note>>,
    t: f32,
    slot: usize,
    asked: Asked<Res<Opened>>,
    leaf: Option<Leaf>,
}
struct Desk {
    hand: Hand,
    bar: Bar,
    noise: Noise,
    rustle: Rustle,
    press: Press<On>,
    menu: Option<(Menu, Sheet)>,
    /// The slip that comes when this one has gone back, and whether buttons ask for it
    next: Option<(Menu, bool)>,
    board: Option<Board>,
    all: Everything,
    wall: Wall,
    photo: Option<Large>,
    finder: Finder,
    leaf: Option<Leaf>,
    /// The clear sheet for the next note: the worker makes it, as it takes too long for a picture of the screen
    spare: Option<Canvas>,
    clears: Option<Asked<Res<Canvas>>>,
    up: Option<Up>,
    down: Option<Down>,
    /// Notes that are not on the desk any more, until they are on the card
    late: Vec<Keeper>,
    /// Paths of notes that were thrown away: the card may still name them.
    thrown: Vec<String>,
    /// What sticks there already, the oldest first
    here: Vec<Arc<Note>>,
    stale: bool,
    tool: usize,
    inks: [usize; 2],
    seed: u16,
    nib: Nib,
    does: Does,
    /// The paper of the last colour stays until the new one has come from its pad.
    pulled: (u8, f32),
    piece: Option<Piece>,
    asked: Option<Asked<Res<files::Dots>>>,
    /// What to stick it to was chosen by hand: the note does not follow the song any more.
    chosen: bool,
    /// The moment that was looked at when the choices came up
    moment: u32,
    /// Where the three buttons below the note lay in the last picture
    row: [Rect; 3],
    left: bool,
    /// The key that the cross points to
    key: Option<usize>,
    /// How far the note is pushed up while somebody types
    lift: f32,
    path: Option<String>,
    /// The photograph or the page of a book that somebody has come with: it can be chosen again.
    brought: Option<Goal>,
    want: Option<Want>,
    back: bool,
    fresh: bool,
    blink: u32,
    no_photo: f32,
    photo_path: Option<String>,
    /// Which of the pictures were made: they go with the page.
    made: [bool; 3],
    gone: bool,
}

impl Desk {
    fn new() -> Desk {
        Desk {
            hand: Hand::default(),
            bar: Bar::default(),
            noise: Noise::default(),
            rustle: Rustle::default(),
            press: Press::default(),
            menu: None,
            next: None,
            board: None,
            all: Everything::default(),
            wall: Wall::new(WALL),
            photo: None,
            finder: Finder::default(),
            leaf: None,
            spare: None,
            clears: None,
            up: None,
            down: None,
            late: Vec::new(),
            thrown: Vec::new(),
            here: Vec::new(),
            stale: true,
            tool: 0,
            inks: [0, 1],
            seed: 1,
            nib: Nib::default(),
            does: Does::Nothing,
            pulled: (0, 1.0),
            piece: None,
            asked: None,
            chosen: false,
            moment: 0,
            row: [Rect::default(); 3],
            left: false,
            key: None,
            lift: 0.0,
            path: None,
            brought: None,
            want: None,
            back: false,
            fresh: true,
            blink: 0,
            no_photo: 0.0,
            photo_path: None,
            made: [false; 3],
            gone: false,
        }
    }
    /// The note on the desk. Tools lie at the side of the hand that does not write, the pads at the other.
    fn sheet(&self) -> Rect {
        Rect::new(if self.left { 66.0 } else { 62.0 }, 8.0, W as f32, H as f32)
    }
    fn tool_at(&self, i: usize) -> Rect {
        Rect::new(if self.left { 262.0 } else { 0.0 }, 6.0 + 38.0 * i as f32, 58.0, 38.0)
    }
    fn pad_at(&self, i: usize) -> Rect {
        Rect::new(if self.left { 5.0 } else { 265.0 }, 7.0 + 37.0 * i as f32, 50.0, 37.0)
    }
    /// The button that ends the writing, beside the note
    fn done_at(&self) -> Rect {
        Rect::new(if self.left { 255.0 } else { 1.0 }, 12.0, 64.0, 32.0)
    }
    fn hit(&self, (x, y): (f32, f32)) -> Option<On> {
        if self.board.is_some() {
            return self.done_at().inset(-6.0).has(x, y).then_some(On::Done);
        }
        let tool = (0..4).find(|&i| self.tool_at(i).has(x, y));
        let tool = tool.map(|i| if i < TOOLS.len() { On::Tool(i as u8) } else { On::Undo });
        let pad = || (0..5).find(|&i| self.pad_at(i).has(x, y)).map(|i| On::Pad(i as u8));
        let below = || {
            let i = self.row.iter().position(|r| r.w > 0.0 && r.inset(-2.0).has(x, y))?;
            Some([On::Goal, On::More, On::Stick][i])
        };
        tool.or_else(pad).or_else(below)
    }
    /// The first picture of the easel that neither the note on the desk nor the one on its way up uses
    fn free(&self) -> u16 {
        let used = |t: u16| self.leaf.iter().chain(self.up.iter().map(|u| &u.leaf)).any(|l| l.tex == t);
        if used(0) {
            2
        } else {
            0
        }
    }
    fn goal(&self) -> Goal {
        self.leaf.as_ref().map_or_else(Goal::lid, |l| l.goal.clone())
    }
    /// What a new note sticks to when nobody has said anything: what plays
    fn of_song(m: &Moment) -> Goal {
        let song = paint::song_of(m, false);
        if song.path.is_empty() && song.title.is_empty() {
            return Goal::lid();
        }
        Goal { pin: Pin::Song, at: None, till: 0, song }
    }
    fn blank(&mut self, goal: Goal) {
        let color = self.leaf.as_ref().map_or(self.pulled.0, |l| l.color);
        let tex = self.free();
        // without memory there is no note, and the page only shows the others
        let sheet = self.spare.take().or_else(|| Canvas::new(W, H, canvas::paper::CLEAR).ok());
        self.leaf = sheet.map(|c| Leaf::new(c, tex, color.min(4), goal));
        (self.does, self.piece) = (Does::Nothing, None);
        self.sought();
    }
    /// It is about something else now.
    fn sought(&mut self) {
        let g = self.goal();
        self.finder.seek(&g.song);
        self.stale = true;
    }
    /// The number of a note among those of its place, in which it lies there
    fn slot(&self) -> usize {
        let own = self.leaf.as_ref().and_then(|l| l.keep.as_ref()).filter(|k| !k.is_new());
        own.and_then(|k| self.here.iter().position(|n| n.is_at(&k.note.path())))
            .unwrap_or(self.here.len())
            .min(MOST - 1)
    }
    fn is_full(&self) -> bool {
        self.here.len() >= MOST && self.slot() >= MOST - 1 && {
            let own = self.leaf.as_ref().and_then(|l| l.keep.as_ref()).map(|k| k.note.path());
            !own.is_some_and(|o| self.here.iter().any(|n| n.is_at(&o)))
        }
    }
    fn can_stick(&self) -> bool {
        self.leaf.as_ref().is_some_and(|l| !l.is_empty()) && !self.is_full()
    }
    fn touched(&mut self) {
        if let Some(l) = &mut self.leaf {
            l.touched();
        }
    }
    /// The photograph that is still loose stays where it lies.
    fn settle(&mut self) {
        let Some(mut piece) = self.piece.take() else { return };
        if let Some(l) = &mut self.leaf {
            let c = &mut l.easel.canvas;
            if c.begin() {
                c.active = 0;
                piece.put(c);
                c.active = 1;
                c.end();
            }
        }
        self.touched();
    }
    /// Ends whatever the hand is doing with the note.
    fn rest(&mut self) {
        self.settle();
        self.board = None;
        if let (Does::Draws { .. }, Some(l)) = (core::mem::replace(&mut self.does, Does::Nothing), &mut self.leaf) {
            l.easel.canvas.stroke_ends();
            self.touched();
        }
    }
    /// Off the desk and up. What is on it goes to the card at once.
    fn stick(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.rest();
        if !self.can_stick() || self.down.is_some() {
            self.noise.make_at(m, i, out, Sound::Rubber, 160.0, 0.4);
            return;
        }
        let slot = self.slot();
        let goal = self.goal();
        self.goes(slot, false, out);
        self.noise.make(m, i, out, Sound::Paper);
        // the next one is for the same place, or for what is heard
        let song = Self::of_song(m);
        self.chosen = goal.pin != Pin::Song || goal.song != song.song;
        let at = goal.at.filter(|_| goal.pin == Pin::Page);
        self.blank(if self.chosen { Goal { at, ..goal } } else { song });
    }
    fn goes(&mut self, slot: usize, away: bool, out: &mut Vec<Intent>) {
        // the one before it is where it belongs by now
        if let Some(u) = self.up.take() {
            self.tidy(u.leaf.old, out);
            self.late.extend(u.leaf.keep);
        }
        let Some(mut leaf) = self.leaf.take() else { return };
        self.pulled = (leaf.color.min(4), 1.0);
        if let Some(k) = &mut leaf.keep {
            k.now();
        }
        leaf.save(0, out);
        self.up = Some(Up { leaf, t: 0.0, slot, away });
    }
    /// The text whose picture is on the card, or on its way
    fn tidy(&mut self, old: Option<Keeper>, out: &mut Vec<Intent>) {
        let Some(mut old) = old else { return };
        self.thrown.push(old.note.path());
        old.throw(out);
        self.late.push(old);
        self.stale = true;
    }
    /// Into the tin
    fn throw(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        self.rest();
        let goal = self.goal();
        self.goes(0, true, out);
        if let Some(mut keep) = self.up.as_mut().and_then(|u| u.leaf.keep.take()) {
            self.thrown.push(keep.note.path());
            keep.throw(out);
            self.late.push(keep);
        }
        self.noise.make(m, i, out, Sound::Paper);
        self.stale = true;
        self.blank(goal);
    }
    /// The next one of this place comes down, and at the end an empty sheet.
    fn turn(&mut self, by: i32, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.down.is_some() || self.here.is_empty() {
            return;
        }
        self.rest();
        let n = self.here.len() as i32;
        let own = self.leaf.as_ref().and_then(|l| l.keep.as_ref()).map(|k| k.note.path());
        let at = own.and_then(|o| self.here.iter().position(|n| n.is_at(&o))).map_or(n, |i| i as i32);
        let to = (at + by).rem_euclid(n + 1);
        let goal = self.goal();
        let filled = self.can_stick();
        if filled {
            let slot = self.slot();
            self.goes(slot, false, out);
        }
        self.noise.make(m, i, out, Sound::Paper);
        self.blank(goal);
        if let Some(n) = self.here.get(to as usize).cloned() {
            let asked = leaf::open(out, n.path());
            self.down = Some(Down { note: Some(n), t: 1.0, slot: to as usize, asked, leaf: None });
        }
    }
    fn album(&self, m: &dyn Model) -> Option<u32> {
        let (now, g) = (m.now(), self.leaf.as_ref()?);
        let of = if let Some((_, id)) = self.finder.found { Some(id) } else { None };
        let plays = || {
            let s = ft_drawer::store::Song { path: m.file_of(now.id).0, ..Default::default() };
            if g.goal.is_album() {
                let folder = s.path.rfind('/').map_or("", |i| &s.path[..i]);
                return store::same(folder, &g.goal.song.path);
            }
            store::same(&s.path, &g.goal.song.path)
        };
        of.and_then(|id| m.find(Shelf::Albums, Row::Song(id))).or_else(|| now.album.filter(|_| plays()))
    }
    fn look_round(&mut self) {
        let g = self.goal();
        let notes: Vec<&Arc<Note>> =
            self.all.months.iter().filter_map(|m| m.notes.as_ref()).flatten().filter(|n| g.has(n)).collect();
        let mut notes: Vec<&Arc<Note>> =
            notes.into_iter().filter(|n| !self.thrown.iter().any(|t| n.is_at(t))).collect();
        in_order(&mut notes);
        self.here = notes.into_iter().cloned().collect();
        self.stale = false;
    }
}

// ---- what the hand does
impl Desk {
    fn act(&mut self, m: &Moment, i: &Input, on: On, out: &mut Vec<Intent>) {
        match on {
            On::Tool(t) => {
                let t = t as usize;
                let again = self.tool == t;
                self.tool = t;
                if again && t < 2 {
                    self.inks[t] = (self.inks[t] + 1) % INKS.len();
                } else if again {
                    self.wipe();
                }
                self.rustle.takes(m, i, out, TOOLS[t], self.hand.finger.at.0);
            }
            On::Undo => self.undo(m, i, out),
            On::Pad(c) => self.pull(c, m, i, out),
            On::Goal => self.ask(m, i, Menu::Goal, false, out),
            On::More => self.ask(m, i, Menu::More, false, out),
            On::Stick => self.stick(m, i, out),
            On::Done => self.board = None,
        }
    }
    fn undo(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        if self.piece.take().is_some() {
            return;
        }
        if self.leaf.as_mut().is_some_and(|l| l.easel.canvas.undo()) {
            self.rustle.takes(m, i, out, Tool::Eraser, self.hand.finger.at.0);
            self.touched();
        }
    }
    /// Everything off the note. It can be taken back.
    fn wipe(&mut self) {
        let Some(l) = &mut self.leaf else { return };
        let c = &mut l.easel.canvas;
        if c.begin() {
            for layer in [0, 1] {
                c.active = layer;
                c.erase();
            }
            c.end();
            self.touched();
        }
    }
    /// A sheet of another colour comes from its pad and takes over what was written.
    fn pull(&mut self, color: u8, m: &Moment, i: &Input, out: &mut Vec<Intent>) {
        let Some(l) = &mut self.leaf else { return };
        if l.color == color {
            return;
        }
        self.pulled = (core::mem::replace(&mut l.color, color), 0.0);
        self.noise.make_at(m, i, out, Sound::Paper, self.pad_at(color as usize).middle().0, 0.8);
        if self.leaf.as_ref().is_some_and(|l| !l.is_empty()) {
            self.touched();
        }
    }
    fn ask(&mut self, m: &Moment, i: &Input, which: Menu, by_buttons: bool, out: &mut Vec<Intent>) {
        self.rest();
        let tr = |k, e| m.model.words().tr(k, e);
        let now = m.model.now();
        let goal = self.goal();
        self.moment = now.ms;
        let choices = match which {
            Menu::Goal => {
                let song = Self::of_song(m);
                let (off, here) = (song.pin != Pin::Song, song.song == goal.song);
                let album = paint::song_of(m, true);
                let mut places = vec![
                    Choice::new(tr("지금 곡", "This song")).off(off).on(!off && here && goal.at.is_none()),
                    Choice::new(&words::time(now.ms)).off(off).on(!off && here && goal.at.is_some()),
                    Choice::new(tr("지금 앨범", "This album"))
                        .off(off || !album.path.ends_with('/'))
                        .on(!off && goal.is_album() && album.path == goal.song.path),
                    Choice::new(m.model.words().drawer).on(goal.pin == Pin::Home),
                ];
                if let Some(b) = &self.brought {
                    places.push(Choice::new(&named(b, m)).on(*b == goal));
                }
                places
            }
            Menu::More => {
                let some = self.leaf.as_ref().is_some_and(|l| !l.is_empty() || l.keep.is_some());
                vec![
                    // tr: row of a slip: to what the sticky note will be stuck; at the right stands the song, the album or the photo
                    Choice::new(tr("붙일 곳", "Stick to")).value(&named(&goal, m)),
                    Choice::new(tr("글", "Text")),
                    Choice::new(tr("사진", "Photo")),
                    Choice::new(tr("버리기", "Throw away")).off(!some),
                ]
            }
        };
        self.noise.make(m, i, out, Sound::Clip);
        let from = self.row[if which == Menu::Goal { 0 } else { 1 }];
        let sheet = Sheet::new(from, choices);
        self.menu = Some((which, if by_buttons { sheet.by_buttons() } else { sheet }));
    }
    fn picked(&mut self, m: &Moment, which: Menu, n: usize, i: &Input, out: &mut Vec<Intent>) {
        match (which, n) {
            (Menu::Goal, n) => {
                let song = Self::of_song(m);
                let goal = match n {
                    0 => song,
                    1 => Goal { at: Some(self.moment), ..song },
                    2 => Goal { pin: Pin::Song, at: None, till: 0, song: paint::song_of(m, true) },
                    3 => Goal::lid(),
                    _ => self.brought.clone().unwrap_or_else(Goal::lid),
                };
                self.chosen = true;
                if let Some(l) = &mut self.leaf {
                    l.goal = goal;
                    if l.keep.is_some() {
                        self.touched();
                    }
                }
                self.sought();
            }
            (Menu::More, PLACE) => {}
            (Menu::More, 1) => self.writes(m),
            (Menu::More, 2) => self.want = Some(Want::Picture),
            (Menu::More, _) => self.throw(m, i, out),
        }
    }
    fn writes(&mut self, m: &Moment) {
        self.settle();
        self.key = None;
        self.board = Some(Board::new(kit::tongue(m)));
    }
    fn typing(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let sheet = self.sheet();
        let (Some(board), Some(leaf)) = (&mut self.board, &mut self.leaf) else { return false };
        let before = leaf.words.changes();
        let (f, sheet) = (self.hand.finger, sheet);
        if f.phase == Phase::Down && f.at.1 < 54.0 && (sheet.x..sheet.x + sheet.w).contains(&f.at.0) {
            let row = (f.at.1 - sheet.y - TEXT.y + self.lift) / leaf.step;
            leaf.words.point(row.max(0.0) as usize, f.at.0 - sheet.x - TEXT.x, false);
        }
        let mut draw = board.step(m, i, &self.hand, &mut self.noise, out, &mut leaf.words);
        // the cross goes over the keys
        let (keys, caps) = (self.hand.keys, board.places());
        let steps = [(Keys::LEFT, caps.len() - 1), (Keys::RIGHT, 1), (Keys::UP, caps.len() - 10), (Keys::DOWN, 10)];
        if let Some((_, by)) = steps.into_iter().find(|s| keys.again.has(s.0)) {
            self.key = Some(self.key.map_or(0, |k| (k + by) % caps.len()));
            draw = true;
        } else if self.hand.finger.is_down() {
            draw |= self.key.take().is_some();
        }
        if keys.down.has(Keys::Y) {
            leaf.words.back();
        } else if let Some(cap) = self.key.filter(|_| keys.down.has(Keys::A)).and_then(|k| caps.get(k)) {
            let mut h = Hand::default();
            h.finger.at = cap.middle();
            for phase in [Phase::Down, Phase::Up] {
                h.finger.phase = phase;
                board.step(m, i, &h, &mut self.noise, out, &mut leaf.words);
            }
        }
        if before != leaf.words.changes() {
            draw = true;
            leaf.words.rest();
            self.touched();
        }
        let blink = (i.now / 500) as u32;
        draw | (core::mem::replace(&mut self.blink, blink) != blink)
    }
    fn pen(&mut self) -> canvas::Pen {
        self.seed = self.seed.wrapping_mul(25173).wrapping_add(13849);
        let (ink, size) = [(ink::PEN, 3), (ink::MARKER, 9), (ink::ERASER, 14)][self.tool];
        canvas::Pen { ink, size, mirror: false, color: INKS[self.inks[self.tool.min(1)]], seed: self.seed }
    }
    /// The pen on the note. True when something has to be drawn.
    fn draws(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let (f, sheet) = (self.hand.finger, self.sheet());
        let on = |(x, y): (f32, f32)| (((x - sheet.x) * 16.0) as i32, ((y - sheet.y) * 16.0) as i32);
        match (f.phase, self.does) {
            (Phase::Down, _) if sheet.has(f.at.0, f.at.1) && self.down.is_none() => {
                if let Some(p) = &self.piece {
                    let ((x, y), (w, h)) = (p.at, p.size());
                    let at = (f.at.0 - sheet.x, f.at.1 - sheet.y);
                    if Rect::new(x, y, w, h).inset(-4.0).has(at.0, at.1) {
                        self.does = Does::Moves((at.0 - x, at.1 - y));
                    } else {
                        self.settle();
                    }
                    return true;
                }
                if self.leaf.as_ref().is_some_and(|l| !l.easel.canvas.is_busy()) {
                    self.does = Does::Draws { last: f.at };
                    self.rustle.begin();
                    self.nib.begin(f.at);
                }
            }
            (Phase::Held | Phase::Up, Does::Moves(by)) => {
                if let Some(p) = &mut self.piece {
                    let (w, h) = p.size();
                    // a part of it stays on the note
                    let room = |v: f32, size: f32, all: f32| v.clamp(20.0 - size, all - 20.0);
                    p.at = (room(f.at.0 - sheet.x - by.0, w, W as f32), room(f.at.1 - sheet.y - by.1, h, H as f32));
                }
                if f.phase == Phase::Up {
                    self.does = Does::Nothing;
                }
            }
            (Phase::Held | Phase::Up, Does::Draws { last }) => {
                let pen = self.pen();
                let Desk { leaf: Some(l), nib, .. } = self else { return false };
                let c = &mut l.easel.canvas;
                let mut line = |at, first| {
                    let (x, y) = on(at);
                    if first {
                        c.stroke(&pen, x, y);
                    } else {
                        c.stroke_to(x, y);
                    }
                };
                if f.phase == Phase::Up {
                    nib.end(line);
                    c.stroke_ends();
                    self.does = Does::Nothing;
                    self.touched();
                    return true;
                }
                if f.ms > 120 {
                    nib.rests(&mut line);
                }
                nib.go(f.at, line);
                let far = libm::hypotf(f.at.0 - last.0, f.at.1 - last.1);
                if far > 0.0 {
                    self.rustle.go(m, i, out, TOOLS[self.tool], f.at.0, far);
                    self.does = Does::Draws { last: f.at };
                }
                return true;
            }
            (Phase::None, Does::Draws { .. } | Does::Moves(_)) => self.rest(),
            _ => return false,
        }
        true
    }
    fn buttons(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys;
        if k.down.has(Keys::A) {
            self.press.push(On::Stick);
            self.stick(m, i, out);
        } else if k.down.has(Keys::X) {
            self.writes(m);
        } else if k.down.has(Keys::Y) {
            self.press.push(On::More);
            self.ask(m, i, Menu::More, true, out);
        } else if k.down.has(Keys::LEFT) || k.down.has(Keys::RIGHT) {
            self.turn(if k.down.has(Keys::LEFT) { -1 } else { 1 }, m, i, out);
        } else if k.again.has(Keys::UP) || k.again.has(Keys::DOWN) {
            let by = if k.again.has(Keys::UP) { 4 } else { 1 };
            let now = self.leaf.as_ref().map_or(0, |l| l.color.min(4));
            self.pull((now + by) % 5, m, i, out);
        } else {
            return false;
        }
        true
    }
}

// ---- what happens by itself
impl Desk {
    /// The page was opened with something.
    fn opened(&mut self, found: Opened) {
        match found {
            Opened::Leaf(found) => {
                let tex = self.free();
                (self.leaf, self.chosen) = (Some(Leaf::of(tex, *found)), true);
                self.pulled.1 = 1.0;
                self.sought();
            }
            Opened::Other(path) => {
                self.chosen = true;
                let title = ft_base::files::stem(ft_base::files::name(&path)).into();
                let song = store::Song { path, title, ..Default::default() };
                let goal = Goal { pin: Pin::Photo, at: None, till: 0, song };
                self.brought = Some(goal.clone());
                self.blank(goal);
            }
        }
    }
    fn flies(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = kit::toward(&mut self.pulled.1, 1.0, m.dt, PULLS);
        let mut written = None;
        if let Some(u) = &mut self.up {
            let was = u.t;
            draw |= kit::toward(&mut u.t, 1.0, m.dt, FLIES);
            if was < 1.0 && u.t >= 1.0 && !u.away {
                self.noise.make_at(m, i, out, Sound::Paper, 160.0, 0.6);
            }
            let unsaved = u.leaf.keep.as_ref().is_some_and(|k| k.unsaved());
            draw |= u.leaf.save(i.dt, out);
            written = u.leaf.keep.as_ref().filter(|k| unsaved && !k.unsaved()).map(|k| k.note.clone());
            // up there it is one of the others as soon as it is on the card
            let there = u.leaf.keep.as_ref().is_none_or(|k| !k.unsaved() && self.wall.knows(&k.note));
            let listed = |k: &Keeper| self.here.iter().any(|n| n.is_at(&k.note.path()));
            // or the place that is seen above is another one by now
            let place = self.leaf.as_ref().map(|l| (l.goal.pin, &l.goal.song));
            let gone = place.is_some_and(|g| g != (u.leaf.goal.pin, &u.leaf.goal.song));
            let saved = u.leaf.keep.as_ref().is_none_or(|k| !k.unsaved());
            let over = saved && gone || there && u.leaf.keep.as_ref().is_none_or(listed);
            if u.t >= 1.0 && (u.away || over) {
                self.up = None;
                draw = true;
            }
        }
        if let Some(n) = written {
            let old = self.up.as_mut().and_then(|u| u.leaf.old.take());
            self.tidy(old, out);
            self.changed(&n);
        }
        if let Some(d) = &mut self.down {
            draw |= kit::toward(&mut d.t, 0.0, m.dt, FLIES);
            if let Some(found) = d.asked.take() {
                match found {
                    Ok(Opened::Leaf(f)) => {
                        let tex = if self.up.as_ref().is_some_and(|u| u.leaf.tex == 0) { 2 } else { 0 };
                        d.leaf = Some(Leaf::of(tex, *f));
                    }
                    Ok(o) => {
                        self.down = None;
                        self.opened(o);
                        return true;
                    }
                    Err(_) => {
                        self.down = None;
                        return true;
                    }
                }
            }
            if d.t <= 0.0 && d.leaf.is_some() {
                self.leaf = self.down.take().and_then(|d| d.leaf);
                (self.pulled.1, self.chosen, draw) = (1.0, true, true);
                self.sought();
            }
        }
        draw
    }
    /// What the card answers, and what goes to it
    fn works(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        if self.all.step(i.dt, 0, out).is_some() {
            self.stale = true;
        }
        let mut months = Vec::new();
        self.late.retain_mut(|k| {
            // what is not on its way yet waits for the picture that takes its place
            if k.is_dirty() {
                return false;
            }
            draw |= k.step(i.dt, out, || (Box::new(Vec::new()), None));
            if !k.unsaved() {
                months.push(k.note.clone());
            }
            k.unsaved()
        });
        for n in months {
            self.changed(&n);
        }
        if self.stale {
            let before = self.here.len();
            self.look_round();
            draw |= before != self.here.len();
        }
        let up = self.up.iter().filter_map(|u| u.leaf.keep.as_ref()).filter(|k| !k.unsaved()).map(|k| &k.note);
        draw |= self.wall.step(up.chain(self.here.iter().map(|n| &**n)), out);
        if self.finder.step(m.model) {
            draw = true;
        }
        self.pictures(out) | draw
    }
    /// A note lies on the card as it is now.
    fn changed(&mut self, n: &Note) {
        self.all.again(crate::heap::month_of(n));
        self.wall.again(n);
        self.stale = true;
    }
    /// The photograph it sticks to, and the one that is put on it
    fn pictures(&mut self, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        let g = self.goal();
        if g.pin == Pin::Photo && self.photo.is_none() {
            let mut l = Large::on(Tex::page(PHOTO));
            l.show(Some(&g.song.path), (300, 196), out);
            self.photo = Some(l);
        }
        if let Some(l) = &mut self.photo {
            draw |= l.step();
        }
        if let Some(found) = self.asked.as_ref().and_then(|a| a.take()) {
            self.asked = None;
            match found {
                Ok((w, h, px)) => {
                    let (w, h, px) = printed(w, h, &px);
                    let at = ((W - w.min(W)) as f32 / 2.0, (H - h.min(H)) as f32 / 2.0);
                    self.piece = Some(Piece::new(w, h, px, at));
                }
                Err(_) => self.no_photo = 2.5,
            }
            draw = true;
        }
        draw
    }
    fn unsaved_any(&self) -> bool {
        let one = |l: &Leaf| l.keep.as_ref().is_some_and(|k| k.unsaved());
        self.leaf.as_ref().is_some_and(one)
            || self.up.as_ref().is_some_and(|u| one(&u.leaf))
            || self.late.iter().any(|k| k.unsaved())
    }
    fn failed(&self) -> bool {
        let one = |l: &Leaf| l.keep.as_ref().is_some_and(|k| k.failed().is_some());
        self.leaf.as_ref().is_some_and(one)
            || self.up.as_ref().is_some_and(|u| one(&u.leaf))
            || self.late.iter().any(|k| k.failed().is_some())
    }
}
/// What a note sticks to, as the button and the slips call it
fn named(g: &Goal, m: &Moment) -> String {
    let w = m.model.words();
    match g.pin {
        Pin::Song if g.is_album() => w.tr("지금 앨범", "This album").into(),
        Pin::Song => match g.at {
            Some(ms) => String::from(&*words::time(ms)),
            None if Desk::of_song(m).song == g.song => w.tr("지금 곡", "This song").into(),
            None => g.song.title.clone(),
        },
        Pin::Photo => w.tr("사진", "Photo").into(),
        Pin::Page | Pin::List if !g.song.title.is_empty() => g.song.title.clone(),
        _ => w.drawer.into(),
    }
}
/// A photograph with the white rim of a print
fn printed(w: usize, h: usize, px: &[u16]) -> (usize, usize, Vec<u16>) {
    const RIM: usize = 3;
    let (wide, high) = (w + 2 * RIM, h + 2 * RIM);
    let mut out = vec![canvas::rgb(250, 248, 242); wide * high];
    for (y, row) in px.chunks_exact(w.max(1)).enumerate() {
        out[(y + RIM) * wide + RIM..][..w].copy_from_slice(row);
    }
    (wide, high, out)
}

// ---- pictures
/// The desk goes on above: a point of the lower screen on the upper one
fn above((x, y): (f32, f32)) -> (f32, f32) {
    (x + 40.0, y + 240.0)
}
impl Desk {
    /// Where a note is on its way, on the upper screen. `t`: 0 on the desk, 1 in its place
    fn way(&self, t: f32, slot: usize) -> Way {
        let (x, y, turn) = PLACES[slot.min(MOST - 1)];
        let from = above(self.sheet().middle());
        let k = kit::ease(t);
        let mix = |a: f32, b: f32| a + (b - a) * k;
        Way {
            at: (mix(from.0, x), mix(from.1, y)),
            turn: turn * k,
            size: mix(1.0, SMALL),
            rise: (4.0 * t * (1.0 - t)).min(1.0),
        }
    }
    /// A note with everything on it, turned and small or as it lies on the desk
    fn whole(&self, p: &mut Pen, l: &Leaf, w: Way) {
        wall::paper(p, l.color, w, 0.0);
        let at = Way { at: wall::lifted(w), ..w };
        for layer in 0..2 {
            if layer == 1 {
                let f = if l.small { Font::Small } else { Font::Pen };
                let step = leaf::step(p.t, f);
                for row in 0..l.words.rows() {
                    let line = l.words.printed(&l.words.row(row)).into_owned();
                    let aside = if l.words.from_right(row) { l.words.indent(p.t, row) } else { 0.0 };
                    let x = TEXT.x - W as f32 / 2.0 + aside;
                    let y = TEXT.y - H as f32 / 2.0 + (row as i32 * step) as f32;
                    if y + step as f32 <= H as f32 / 2.0 {
                        p.write_large(f, at.spot((x, y)), at.turn, at.size, leaf::ink(), line.trim_end());
                    }
                }
            }
            let (w, h) = (W as f32 / 2.0, H as f32 / 2.0);
            let to = [(-w, -h), (w, -h), (-w, h), (w, h)].map(|q| at.spot(q));
            let uv = [(0.0, 0.0), (2.0 * w, 0.0), (0.0, 2.0 * h), (2.0 * w, 2.0 * h)];
            p.l.quad(Tex::page(l.tex + layer), Blend::Alpha, to, uv, [Rgba::WHITE; 4], [0.0; 4]);
        }
    }
    fn things(&mut self, p: &mut Pen) {
        let side = if self.left { -1.0 } else { 1.0 };
        let angle = side * core::f32::consts::FRAC_PI_2;
        for (n, tool) in TOOLS.into_iter().enumerate() {
            let (at, on) = (self.tool_at(n), self.tool == n);
            let feel = self.press.feel(On::Tool(n as u8));
            // the one that is used lies nearer to the note
            let out = if on { 0.0 } else { 11.0 } - 2.0 * feel.t;
            let tip = if self.left { at.x + 3.0 + out } else { at.x + at.w - 3.0 - out };
            let color = INKS[self.inks[n.min(1)]];
            tool.held(p, (tip, at.middle().1), color, angle, 1.0, 0.0);
        }
        let can = self.leaf.as_ref().is_some_and(|l| l.easel.canvas.has_undo()) || self.piece.is_some();
        let (at, feel) = (self.tool_at(3), self.press.feel(On::Undo));
        let (w, h) = art::paint::UNDO.size();
        let ink = if can { Rgba::WHITE } else { Rgba::WHITE.fade(0.35) };
        let (x, y) = at.middle();
        let to = (libm::roundf(x - w / 2.0), libm::roundf(y - h / 2.0) + feel.down as u8 as f32);
        p.l.sprite(&art::paint::UNDO, to.0, to.1, ink, 0.0);
        let color = self.leaf.as_ref().map(|l| l.color as usize);
        for (i, &paper) in PAPERS.iter().enumerate().take(5) {
            let (at, on) = (self.pad_at(i), color == Some(i));
            let feel = self.press.feel(On::Pad(i as u8));
            let look = if on { &pads::PAD_OPEN } else { &pads::PAD };
            let dy = feel.down as u8 as f32;
            kit::shadow(p, Rect::new(at.x + 3.0, at.y + 4.0, 44.0, 30.0), 2.0 - dy);
            p.l.sprite(look, at.x, at.y + dy, Rgba::hex(paper), 0.0);
        }
    }
    /// The three buttons under the note, as wide as their names need
    fn foot(&mut self, p: &mut Pen) {
        // tr(Stick): a button: the finished note goes onto the song, the album or the photo
        let names = [named(&self.goal(), p.m), p.tr("더", "More").into(), p.tr("붙이기", "Stick").into()];
        let wide = kit::shares(p.t, &[(&names[0], 0.0), (&names[1], 0.0), (&names[2], 0.0)], 250.0);
        let all: f32 = wide.iter().sum::<f32>() + 8.0;
        let sheet = self.sheet();
        let mut x = (sheet.middle().0 - all / 2.0).clamp(4.0, (316.0 - all).max(4.0));
        // the pads reach down to here at one side
        x = if self.left { x.max(58.0) } else { x.min(262.0 - all) };
        for (i, w) in wide.into_iter().enumerate() {
            self.row[i] = Rect::new(libm::roundf(x), 163.0, w, 32.0);
            x += w + 4.0;
        }
        let (row, off) = (self.row, !self.can_stick());
        for ((at, name), on) in row.into_iter().zip(names).zip([On::Goal, On::More, On::Stick]) {
            let feel = self.press.feel(on);
            kit::button(p, at, &name, ft_view::skin::Feel { off: on == On::Stick && off, ..feel });
        }
    }
    /// The moment of a note, in pencil beside it
    fn when(&self, p: &mut Pen, at: Option<u32>, slot: usize) {
        let Some(ms) = at.filter(|_| self.goal().pin == Pin::Song) else { return };
        let (x, y, _) = PLACES[slot.min(MOST - 1)];
        let s = words::time(ms);
        let w = p.t.width(Font::Pen, &s) as f32;
        // outside of the sleeve
        let x = if x < 200.0 { x - 46.0 - w } else { x + 46.0 };
        p.write(Font::Pen, (libm::roundf(x), y - 8.0), 0.0, Rgba::hex(0xE8EFE4).fade(0.8), &s);
    }
    fn says(&self, p: &mut Pen, at: (f32, f32)) {
        let s = if self.failed() {
            p.tr("카드에 쓸 수 없음", "Can't write to the card")
        } else if self.no_photo > 0.0 {
            p.tr("사진 없음", "Photo missing")
        } else {
            return;
        };
        kit::label(p, at, 220.0, s, 0.0);
    }
}
impl Toy for Desk {
    fn group(&self) -> u16 {
        art::STICKY
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = core::mem::take(&mut self.fresh);
        if draw {
            self.hand.ignore(i.now);
        }
        self.left = paint::is_left(m);
        self.hand.step(i);
        if let Some(path) = self.path.take() {
            self.down = Some(Down { note: None, t: 0.0, slot: 0, asked: leaf::open(out, path), leaf: None });
        }
        if let Some(path) = self.photo_path.take() {
            self.asked = Some(files::photo(out, path, (88, 66), false));
        }
        if let Some(c) = self.clears.as_ref().and_then(|a| a.take()) {
            (self.clears, self.spare) = (None, c.ok());
            if self.leaf.is_none() {
                let goal = self.brought.clone().unwrap_or_else(|| Self::of_song(m));
                self.blank(goal);
                draw = true;
            }
        }
        if self.spare.is_none() && self.clears.is_none() {
            self.clears = Some(files::clear(out, (W, H), canvas::paper::CLEAR));
        }
        // an empty sheet is for what is heard
        if !self.chosen && self.leaf.as_ref().is_some_and(|l| l.keep.is_none() && l.is_empty()) {
            let goal = Self::of_song(m);
            if self.goal() != goal {
                self.leaf.iter_mut().for_each(|l| l.goal = goal.clone());
                self.sought();
                draw = true;
            }
        }
        draw |= self.works(m, i, out) | self.flies(m, i, out);
        if let Some(l) = &mut self.leaf {
            draw |= l.easel.canvas.work();
        }
        if self.no_photo > 0.0 {
            self.no_photo -= m.dt;
            draw |= self.no_photo <= 0.0;
        }
        if let Some((which, mut sheet)) = self.menu.take() {
            let hand = self.hand;
            let picked = sheet.step(m.dt, &hand);
            draw |= sheet.moves() | self.bar.waits(m);
            if let Picked::One(n) = picked {
                self.next = ((which, n) == (Menu::More, PLACE)).then(|| (Menu::Goal, sheet.is_by_buttons()));
                self.menu = Some((which, sheet));
                self.picked(m, which, n, i, out);
                draw = true;
            } else if picked != Picked::Gone {
                self.menu = Some((which, sheet));
            } else {
                draw = true;
                if let Some((which, by_buttons)) = self.next.take() {
                    self.ask(m, i, which, by_buttons, out);
                }
            }
        } else {
            let hand = self.hand;
            let mut press = self.press;
            let did = press.step(&hand.finger, |at| self.hit(at));
            self.press = press;
            match did {
                Did::Tap(on) => {
                    self.act(m, i, on, out);
                    draw = true;
                }
                Did::Down(On::Goal | On::More | On::Stick | On::Done) => {
                    self.noise.make_at(m, i, out, Sound::Rubber, hand.finger.at.0, 1.0);
                    draw = true;
                }
                _ => {}
            }
            let keys = hand.keys.down;
            if self.board.is_some() {
                draw |= self.typing(m, i, out);
                if keys.has(Keys::B) || keys.has(Keys::X) {
                    self.board = None;
                    draw = true;
                }
                draw |= self.bar.waits(m);
            } else {
                draw |= self.draws(m, i, out);
                draw |= self.bar.step(m, &hand, out);
                if self.does == Does::Nothing {
                    draw |= self.buttons(m, i, out);
                }
                if core::mem::take(&mut self.bar.back) || keys.has(Keys::B) {
                    self.rest();
                    self.back = true;
                    if let Some(k) = self.leaf.as_mut().and_then(|l| l.keep.as_mut()) {
                        k.leave();
                    }
                }
            }
        }
        draw |= self.press.moves(m.dt);
        if let Some(l) = &mut self.leaf {
            let was = l.keep.as_ref().is_some_and(|k| k.unsaved());
            draw |= l.save(i.dt, out);
            if self.back && l.keep.as_ref().is_some_and(|k| !k.is_leaving()) {
                // it could not be saved, and stays once to show that
                self.back = false;
                draw = true;
            }
            if let Some(n) = l.keep.as_ref().filter(|k| was && !k.unsaved()).map(|k| k.note.clone()) {
                let old = l.old.take();
                self.tidy(old, out);
                self.changed(&n);
            }
        }
        draw
    }
    fn rest(&self) -> u32 {
        let writes = self.unsaved_any() || self.up.is_some() || self.wall.waits();
        let blink = if self.board.is_some() { 250 } else { u32::MAX };
        self.bar.rest().min(blink).min(if writes { 200 } else { u32::MAX })
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Top);
        let g = self.goal();
        let ((x, y), half) = SLEEVE;
        match g.pin {
            Pin::Song => made::cover(p, self.album(m.model), Way::lying((x, y), 0.0), half, 1.0),
            Pin::Photo => {
                if let Some(s) = self.photo.as_ref().and_then(|l| l.get()) {
                    let (w, h) = s.size();
                    let k = (300.0 / w).min(190.0 / h).min(1.0);
                    let (w, h) = (w * k, h * k);
                    let at = Rect::new(libm::roundf(x - w / 2.0), libm::roundf(124.0 - h / 2.0), w, h);
                    kit::paper(p, at.inset(-5.0), kit::Stock::White, kit::Ruling::Plain, 0.0);
                    p.l.stretch(&s, at, Rgba::WHITE, 0.0);
                }
            }
            Pin::Page | Pin::List => {
                let at = Rect::new(120.0, 22.0, 160.0, 200.0);
                kit::paper(p, at, kit::Stock::Cream, kit::Ruling::Lines(14.0), 44.0);
                p.hand_on((at.x + 12.0, at.y + 14.0), 0.0, at.w - 24.0, kit::INK, &g.song.title);
            }
            _ => {}
        }
        let on_desk = self.leaf.as_ref().and_then(|l| l.keep.as_ref()).map(|k| k.note.path());
        let up = self.up.as_ref().and_then(|u| u.leaf.keep.as_ref()).map(|k| k.note.path());
        let coming = self.down.as_ref().and_then(|d| d.note.clone());
        for (i, n) in self.here.iter().enumerate().take(MOST) {
            let away = [&on_desk, &up].into_iter().flatten().any(|o| n.is_at(o));
            if away || coming.as_ref().is_some_and(|c| c == n) {
                continue;
            }
            self.wall.draw(p, n, self.way(1.0, i), 0.0);
            self.when(p, n.at, i);
        }
        if let Some(u) = self.up.as_ref().filter(|u| !u.away) {
            self.whole(p, &u.leaf, self.way(u.t, u.slot));
            if u.t >= 1.0 {
                self.when(p, u.leaf.goal.at, u.slot);
            }
        }
        if let Some((d, n)) = self.down.as_ref().and_then(|d| Some((d, d.note.as_ref()?))) {
            self.wall.draw(p, n, self.way(d.t, d.slot), 0.0);
        }
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        let p = &mut Pen::new(m, l, t);
        kit::mat(p, Side::Bottom);
        if let Some(l) = &mut self.leaf {
            l.set_words(p.t);
        }
        let at = self.sheet();
        // while somebody types, the line with the cursor stands above the keys
        let mut lift = 0.0;
        if let (Some(_), Some(l)) = (&self.board, &self.leaf) {
            let step = leaf::step(p.t, l.font()) as f32;
            let foot = at.y + TEXT.y + (l.words.row_of(l.words.at()) + 1) as f32 * step;
            lift = (foot - 50.0).max(0.0);
        }
        self.lift = lift;
        let middle = (at.middle().0, at.middle().1 - lift);
        if self.board.is_none() {
            self.things(p);
        }
        let below = |w: Way| Way { at: (w.at.0 - 40.0, w.at.1 - 240.0), ..w };
        if let Some(l) = &self.leaf {
            let (was, t) = self.pulled;
            let lies = Way::lying(middle, 0.0);
            if t < 1.0 {
                wall::paper(p, was, lies, 0.0);
                let pad = self.pad_at(l.color as usize).middle();
                let k = kit::ease(t);
                let mix = |a: f32, b: f32| a + (b - a) * k;
                let from = Way {
                    at: (mix(pad.0, middle.0), mix(pad.1, middle.1)),
                    size: mix(0.24, 1.0),
                    rise: 1.0 - k,
                    ..lies
                };
                wall::paper(p, l.color, from, 0.0);
            } else if self.down.is_none() {
                self.whole(p, l, lies);
            }
            if let Some(piece) = &self.piece {
                piece.draw(p, PIECE, Rect { y: at.y - lift, ..at }, W, 0.0, true);
            }
            if self.board.is_some() && self.blink % 2 == 0 {
                let f = l.font();
                let (row, step) = (l.words.row_of(l.words.at()), leaf::step(p.t, f) as f32);
                let x = at.x + TEXT.x + l.words.x(p.t, l.words.at());
                let y = at.y - lift + TEXT.y + row as f32 * step;
                p.l.rect(Rect::new(libm::roundf(x), libm::roundf(y) + 1.0, 1.0, step - 2.0), leaf::ink(), 0.0);
            }
        }
        if let Some(u) = self.up.as_ref().filter(|u| u.t < 1.0) {
            if u.away {
                // off the desk at the lower edge
                let k = kit::ease(u.t);
                let w =
                    Way { at: (at.middle().0, at.middle().1 + 260.0 * k), turn: 0.3 * k, size: 1.0 - 0.3 * k, rise: k };
                self.whole(p, &u.leaf, w);
            } else {
                self.whole(p, &u.leaf, below(self.way(u.t, u.slot)));
            }
        }
        if let Some(d) = &self.down {
            if let Some(n) = &d.note {
                self.wall.draw(p, n, below(self.way(d.t, d.slot)), 0.0);
            }
        }
        if let Some(b) = &self.board {
            b.draw(p);
            if let Some(cap) = self.key.and_then(|k| b.places().get(k).copied()) {
                kit::circle(p, cap.inset(2.0), 7, 1.0);
            }
            // tr: key: the words are written
            let done = p.tr("완료", "Done");
            let (at, w) = (self.done_at(), kit::width(p.t, done).min(64.0));
            let at = Rect::new(at.middle().0 - w / 2.0, at.y, w, at.h);
            kit::button(p, at, done, self.press.feel(On::Done));
        } else {
            self.foot(p);
        }
        self.says(p, (160.0, 100.0));
        self.bar.draw(p);
        if let Some((_, s)) = &mut self.menu {
            s.draw(p);
        }
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            let mine = [&[0, 1][..], &[2, 3], &[4]];
            for (_, tex) in mine
                .iter()
                .zip(core::mem::take(&mut self.made))
                .filter(|m| m.1)
                .flat_map(|m| m.0.iter().map(|t| ((), *t)))
            {
                out.push(Upload { tex: Tex::page(tex), what: Fill::Drop });
            }
        } else {
            // the empty one waits under the one that comes down, in the same pictures
            let coming = self.down.as_mut().and_then(|d| d.leaf.as_mut());
            let desk = if coming.is_some() { coming } else { self.leaf.as_mut() };
            for l in desk.into_iter().chain(self.up.iter_mut().map(|u| &mut u.leaf)) {
                l.easel.uploads(out);
                self.made[l.tex as usize / 2] = true;
            }
            if let Some(p) = &mut self.piece {
                p.uploads(PIECE, out);
                self.made[2] = true;
            }
        }
        if let Some(l) = &mut self.photo {
            l.uploads(out);
        }
        self.wall.uploads(out);
    }
    fn back(&self) -> bool {
        let gone = |l: &Leaf| l.keep.as_ref().is_none_or(|k| k.is_gone() || !k.unsaved());
        self.back && self.leaf.as_ref().is_none_or(gone)
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.rest();
        if let Some(l) = &mut self.leaf {
            if let Some(k) = &mut l.keep {
                k.now();
            }
            l.save(0, out);
        }
    }
    fn unsaved(&self) -> bool {
        self.unsaved_any()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.hand_in(out);
        // what is still being written goes on without the page
        if let Some(a) = self.clears.take() {
            a.stop();
        }
        let texts = [self.leaf.as_mut(), self.up.as_mut().map(|u| &mut u.leaf)].map(|l| l.and_then(|l| l.old.take()));
        texts.into_iter().for_each(|old| self.tidy(old, out));
        self.all.leave(out);
        self.wall.leave();
        self.gone = true;
        if let Some(l) = &mut self.photo {
            l.leave();
        }
    }
    fn covers(&self, m: &dyn Model, out: &mut Vec<u32>) {
        out.extend(self.album(m));
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn given(&mut self, g: Given) {
        self.fresh = true;
        match g {
            Given::File(path) if self.leaf.is_some() => self.photo_path = Some(path),
            Given::File(path) => self.path = Some(path),
            Given::Page { path, title, at } => {
                let song = store::Song { path, title, ..Default::default() };
                (self.brought, self.chosen) = (Some(Goal { pin: Pin::Page, at: Some(at.0), till: at.1, song }), true);
            }
            _ => {}
        }
    }
    fn may_dim(&self) -> bool {
        self.board.is_none()
    }
}
