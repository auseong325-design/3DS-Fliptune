// SPDX-License-Identifier: MIT
//! What is there, where it is touched and what it does. How it looks is in `paint.rs` and in the themes.
//!
//! The pages behind the five tabs, the search, the words of a song, and the sheets that come out of what was touched. B goes
//! back by one layer everywhere, until the play page. Every list remembers its place.
use crate::{
    build::Stage,
    input::{Hand, Keys, Phase, LONG},
    keys::{Key, Keyboard},
    kit::{self, Print, Roll},
    model::{self, Head, Intent, Kind, Model, Playing, Row, Setting, Shelf},
    scene::{
        crates::Crates,
        saver::{self, Saver},
        Moment,
    },
    sheets::{self, Choice, Kind as Sheets, Line},
    skin::{self, at, Feel, Page, Places, Theme, Touch, Way},
    stuck::{self, Stuck},
    toy::{self, drawer::Drawer, Chest, Given, Toy, Want},
    words::Words,
    Input,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::{cell::Cell, ops::Range};
use ft_base::Rng;
use ft_draw::{Font, List, Rect, Tex, Type, Upload};
use ft_text::tongue;

pub mod carry;
pub mod dial;
pub mod duty;
pub mod edit;
pub mod leaf;
pub mod tone;
pub mod wheel;

use carry::Carry;
use dial::Dial;
use edit::{Name, Naming, Pull, Swiped};
use leaf::{Grid, Leaf};
use tone::{Meter, Tone};
use wheel::Wheel;

/// A push of a list begins after so many points.
const SLIDE: f32 = 6.0;
/// The finger may leave a thing by so much without letting it go.
const NEAR: f32 = 6.0;
/// So far from the line for the place in the song the hand has left it.
const AWAY: f32 = 40.0;
/// What is smaller than this can be touched a little beside it.
const SMALLEST: (f32, f32) = (32.0, 28.0);
const TAB: f32 = 32.0;
/// A row of the queue that is pushed further to the left than this is taken out.
pub const OUT: f32 = 84.0;
const HANDLE: f32 = 32.0;
/// Milliseconds: `비울까요?` waits; words go with the song again; a held letter gives its digit
const SURE: u32 = 3000;
const FOLLOW: u32 = 4000;
const DIGIT: u32 = 400;
/// Songs that a page of the drawer gets at once
const MANY: usize = 1000;
/// Places of lists that are remembered
const KEPT: usize = 32;
/// Pieces of the lists that are made ready while they are not seen: what stands beside and above the rows, then the rows around
/// the chosen one. No theme has more of them on the glass at once.
pub const AHEAD: u32 = 2 + 17;
/// The four groups of the settings, the lines below, the words of a song
pub const PARTS: [Rect; 4] = [
    Rect::new(12.0, 31.0, 72.0, 26.0),
    Rect::new(87.0, 31.0, 72.0, 26.0),
    Rect::new(161.0, 31.0, 72.0, 26.0),
    Rect::new(236.0, 31.0, 72.0, 26.0),
];
/// Left and right edge of the glass added up: what is turned round there (`Pen::turned`)
pub const GLASS: f32 = 320.0;
const LINES: Rect = Rect::new(10.0, 60.0, 300.0, 140.0);
const LINE: f32 = 28.0;
const WORDS: Rect = Rect::new(14.0, 33.0, 292.0, 0.0);
/// Heights of the lines of a sheet, and its edge
const CHOICE: f32 = 24.0;
const FACT: f32 = 20.0;
/// Beside the sheet of the sleep timer: a scale on which the hand moves the water, and where 0 and `sheets::MOST` lie on it
pub const LEVEL: Rect = Rect::new(14.0, 32.0, 84.0, 164.0);
pub const MINUTES: (f32, f32) = (182.0, 47.0);
pub const EDGE: f32 = 3.0;
/// The widest button above a list and in a row
const WIDEST: f32 = 84.0;
/// The most that all lines of a sheet can take
const FULL: f32 = 168.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thing {
    Tab(u8),
    Star,
    /// The folded corner of the sticky notes
    Slip,
    /// The line for the place in the song
    Line,
    Big(u8),
    Small(u8),
    Mini,
    MiniButton,
    All,
    Mix,
    Select,
    PlayPicked,
    Clear,
    /// Above the queue: it becomes a list
    Save,
    /// Above a list of the owner: begin to change it; put songs in; it is done
    Edit,
    Remove(u32),
    Put,
    Done,
    /// Its name while it is changed
    Name,
    /// `버릴까요?` beside a row that is drawn out
    Sure(u32),
    Row(u32),
    Push(u32),
    /// Right end of a row of the queue
    Handle(u32),
    Letters,
    Key(Key),
    /// What was typed: back to the keyboard
    Typed,
    Part(u8),
    /// Line and value of the settings
    Cell(u32, u8),
    Choice(u8),
    /// A line of the details of a song that leads somewhere
    Fact(u8),
    /// The water of the sleep timer, beside its sheet
    Level,
    /// The sliders of the equalizer, its presets, its switch
    Band(u8),
    Preset,
    Switch(u8),
    /// The ring while it turns, what is pressed on it (`wheel::MENU` and so on), the way to the ordinary list
    Wheel,
    Ring(u8),
    Show,
    /// The number printed on a row, the keys to choose by number, and beside them
    Number(u32),
    Dial(u8),
    Dialled,
    /// An open sheet itself, and beside it
    Sheet,
    Beside,
    /// The list itself: it was stopped by this touch, or goes with the finger
    List,
    /// The touch has done its work already.
    Nothing,
}
/// The finger and what it has got hold of
#[derive(Clone, Copy, Debug)]
pub struct Held {
    thing: Thing,
    at: Rect,
    inside: bool,
    /// Where the finger was when the list began to move with it
    anchor: Option<(f32, f32)>,
}
#[derive(Clone, Debug)]
pub struct Sheet {
    pub kind: Sheets,
    pub choices: Vec<Choice>,
    pub facts: Vec<sheets::Fact>,
    pub at: Rect,
    /// What it came out of
    pub from: Rect,
    pub t: f32,
    /// Seconds since it is there
    pub since: f32,
    pub closing: bool,
    /// The one the buttons stand at
    pub chosen: u8,
    pub leaf: Leaf,
    /// The sheet to go back to
    under: Option<Sheets>,
}
impl Sheet {
    pub fn line(&self, i: usize) -> Rect {
        if let Some(g) = Grid::of(self.kind) {
            return self.cell_of(g, i);
        }
        let h = line_height(self.kind, self.choices.len() + self.facts.len());
        let (rows, wide) = match self.columns() {
            1 => (usize::MAX, self.at.w - 2.0 * EDGE),
            n => (self.choices.len().div_ceil(n).max(1), (self.at.w - 2.0 * EDGE) / n as f32),
        };
        Rect::new(self.at.x + EDGE + (i / rows) as f32 * wide, self.at.y + EDGE + (i % rows) as f32 * h, wide, h)
    }
    fn columns(&self) -> usize {
        columns(self.kind)
    }
}
/// `n`: how many lines there are
fn line_height(kind: Sheets, n: usize) -> f32 {
    match kind {
        Sheets::Menu => LINE.min(FULL / n.max(1) as f32),
        Sheets::Saver | Sheets::Eq => LINE,
        Sheets::Shelves => FULL / n.max(8) as f32,
        Sheets::Info => FACT.min(FULL / n.max(1) as f32),
        _ => CHOICE,
    }
}
fn columns(kind: Sheets) -> usize {
    1 + matches!(kind, Sheets::Saver | Sheets::Eq) as usize
}
/// A song of the queue on its way to another place
#[derive(Clone, Copy, Debug)]
pub struct Carried {
    kind: Kind,
    pub from: u32,
    to: u32,
    /// Top of the row, from the top of the visible part
    pub y: f32,
    grip: f32,
    /// Follows `to`: the others make room
    pub gap: f32,
    /// Laid down; waits until the queue is in the new order
    down: Option<Wait>,
}
enum Awaited {
    List(u32, Wait),
    Queue(u32),
}
/// Until the list has changed, but not for ever
#[derive(Clone, Copy, Debug)]
struct Wait {
    stamp: u32,
    ms: u32,
}
impl Wait {
    fn new(m: &dyn Model) -> Wait {
        Wait { stamp: m.stamp(), ms: 0 }
    }
    fn over(&mut self, m: &dyn Model, ms: u32) -> bool {
        self.ms += ms;
        m.stamp() != self.stamp || self.ms > 200
    }
}
/// The rows of a list as they are shown: in a folder the way up is in front, before the lists the one that is still to be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    pub shelf: Shelf,
    up: Option<u32>,
    new: bool,
}
/// Songs that say nothing about their genre are together in one that has no name of its own.
pub fn named<'a>(row: Row<'a>, w: &'static Words) -> Row<'a> {
    match row.kind {
        Kind::Genre(_) if row.name.is_empty() => Row { name: w.no_genre, ..row },
        _ => row,
    }
}
impl Rows {
    pub fn new(m: &dyn Model, shelf: Shelf) -> Rows {
        let up = match (shelf, m.up(shelf)) {
            (Shelf::Folder(_), Some(Shelf::Folder(f))) => Some(f),
            _ => None,
        };
        Rows { shelf, up, new: shelf == Shelf::Lists && m.makes_lists() }
    }
    pub fn ups(&self) -> u32 {
        (self.up.is_some() || self.new) as u32
    }
    pub fn len(&self, m: &dyn Model) -> u32 {
        m.rows(self.shelf) + self.ups()
    }
    pub fn get<'a>(&self, m: &'a dyn Model, w: &'static Words, i: u32) -> Option<Row<'a>> {
        match self.up {
            Some(folder) if i == 0 => Some(Row { name: w.up, ..Row::new(Kind::Folder(folder)) }),
            _ if self.new && i == 0 => Some(Row { name: w.new_list, ..Row::new(Kind::List(edit::NEW)) }),
            _ => m.row(self.shelf, i - self.ups()).map(|r| named(r, w)),
        }
    }
    /// The first letters to jump to. The songs of an album have none, but the boxes above them do.
    pub fn heads<'a>(&self, m: &'a dyn Model) -> &'a [Head] {
        m.heads(if matches!(self.shelf, Shelf::Album(_)) { Shelf::Albums } else { self.shelf })
    }
}
/// What the upper screen shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Above {
    /// The scene of the theme, or what the owner wants to see in its place
    Scene,
    Boxes,
    /// One record for the chosen row
    One,
    Answers,
    Drawer,
    Toy,
    /// The saver that is being chosen, the water clock of the sleep timer
    Saver,
    Cover,
    Spectrum,
    /// The list the wheel goes through
    Wheel,
}
/// Buttons that are down, and whether the pen is, since another page came up. That one hears of them when they come again.
#[derive(Clone, Copy, Default)]
struct Stale {
    keys: u32,
    pen: bool,
}
impl Stale {
    const ALL: Stale = Stale { keys: u32::MAX, pen: true };
}
/// A thing that was taken out of the drawer, or opened by the one before it
pub struct Out {
    pub number: u8,
    pub toy: Box<dyn Toy>,
    /// The hand carries it from the drawer to the mat and back
    pub carried: bool,
}
/// Makes a page of the drawer by its number.
pub type Pages = fn(u8) -> Option<Box<dyn Toy>>;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub top: bool,
    pub bottom: bool,
}

/// All that the screens remember.
pub struct Screens {
    pub theme: Box<dyn Theme>,
    pub hand: Hand,
    held: Option<Held>,
    down: Option<Thing>,
    /// The thing that was touched last and the one before it on their way down and up
    press: [(Option<Thing>, f32); 2],
    /// The last thing used was a button, not the glass
    pub buttons: bool,

    pub page: Page,
    pub shelf: Shelf,
    /// The search shows its keyboard, otherwise its answers are below
    pub typing: bool,
    pub keyboard: Keyboard,
    pub part: u8,
    pub sheet: Option<Sheet>,
    /// The lines of the open group of the settings
    pub lines: Vec<Line>,

    /// The volume is shown above for a moment.
    pub louder: bool,
    /// So far the status above reaches from the left, and there its signs at the right begin
    pub corner: (f32, f32),
    /// Milliseconds until the scene above looks different by itself
    scene_rests: u32,
    pub list: Roll,
    /// Which list `list` stands for, and the place it was opened at
    listed: Option<(Shelf, u32)>,
    kept: Vec<(Shelf, u32, u32)>,
    pub queue: Roll,
    pub found: Roll,
    pub set: Roll,
    pub song: Roll,
    /// Words of the song in lines as wide as the page: line, part of it
    pub wrapped: Vec<(u32, Range<usize>)>,
    wrapped_for: Option<(u32, bool, (usize, usize))>,
    /// Milliseconds since the hand moved the words; from `FOLLOW` on they go with the song
    apart: u32,

    pub crates: Crates,
    /// Shown above while its sheet is open
    pub saver: Option<Saver>,
    pub drawer: Box<dyn Chest>,
    /// What is on its way between the drawer and the mat
    pub(crate) carry: Option<Carry>,
    pub pages: Pages,
    /// The themes one can choose, by number and name
    pub offers: fn() -> Vec<(i32, [&'static str; 2])>,
    /// The last one is in the hand, the others lie under it
    pub out: Vec<Out>,
    /// The notepad left in this drawer. Never written into the player settings.
    bookmark: Option<(u8, Box<dyn Toy>)>,
    /// Songs for the one in the hand, while the lists are open for it
    pub asked: Option<Vec<u32>>,
    /// The selection belongs to a new playback queue, independent of a drawer or list edit.
    pub picking: bool,
    /// Source of the selection while choosing a playlist (including the naming step).
    pub destination: Option<(Shelf, Page)>,
    /// A page of the drawer was opened from the player: how many lay open before it, and where it goes back to
    home: Option<(usize, Page)>,
    /// Do not retarget a photo if the next track begins while the owner is browsing.
    jacket: Option<(bool, u64)>,
    /// They go into this list of the owner, not to a page; then they are on their way there.
    pub into: Option<u32>,
    gives: Option<(u32, Vec<u32>)>,
    /// The open list is being changed.
    pub editing: bool,
    /// The keyboard writes a name.
    pub naming: Option<Name>,
    awaited: Option<Awaited>,
    /// What things have given back that are gone. It may still be seen while the picture changes over.
    late: Vec<Upload>,
    /// Lies beside a toy that was never out before
    leaflet: toy::leaflet::Leaflet,
    stale: Stale,
    /// Minutes to which the hand has pulled the water
    pub level: Option<u16>,
    /// The hand has set the timer that runs now, to minutes that are no choice
    poured: bool,
    /// The search has something to show above
    answers: bool,
    /// What stands above in place of the scene
    upper: Above,
    pub sleeve: Stage,
    pub tone: Tone,
    pub meter: Meter,
    pub stuck: Stuck,
    graphics: crate::cdg::Display,
    pub wheel: Wheel,
    pub dial: Option<Dial>,
    /// The setting whose values stand in the sheet
    few: Setting,
    /// The button whose duty is being chosen; the C-stick is pushed to a side for so many milliseconds
    button: u8,
    flicked: Option<(u8, u32)>,

    /// Where the hand holds the line for the place in the song, 0 to 1; then the place it was put to, until it is there
    pub grab: Option<f32>,
    sought: Option<(u32, Wait)>,
    /// The letter under the finger, height of the finger, how far the bubble is out
    pub letter: (usize, f32, f32),
    pub carried: Option<Carried>,
    pub swiped: Option<Swiped>,
    select_tap: bool,
    /// Rows from here on close up after one has gone, 1 to 0
    pub closing: (u32, f32),
    pub sure: u32,
    /// `저장함` stands there for so long
    pub told: u32,
    /// While something repeats: milliseconds until the next time, and how often it was
    again: (u32, u32),
    /// Rows that the pad has pushed the choice by, not yet whole ones
    pad: f32,
    /// It is pushed to the side, or up and down
    across: Option<bool>,
    /// Seconds since a record was heard last
    flipped: f32,
    /// The song that plays, and seconds since its name appeared
    playing: Option<u32>,
    pub title: f32,
    rng: Rng,
    sounds: Vec<(Touch, f32)>,
    /// START was pressed
    pub dark: bool,
}

impl Screens {
    pub fn new(theme: Box<dyn Theme>) -> Screens {
        Screens {
            theme,
            hand: Hand::default(),
            held: None,
            down: None,
            press: [(None, 0.0); 2],
            louder: false,
            corner: (0.0, 400.0),
            buttons: false,
            page: Page::Play,
            shelf: Shelf::Albums,
            typing: true,
            keyboard: Keyboard::new(tongue::KOREAN),
            part: 0,
            sheet: None,
            lines: Vec::new(),
            scene_rests: u32::MAX,
            list: Roll::default(),
            listed: None,
            kept: Vec::new(),
            queue: Roll::default(),
            found: Roll::default(),
            set: Roll::default(),
            song: Roll::default(),
            wrapped: Vec::new(),
            wrapped_for: None,
            apart: FOLLOW,
            crates: Crates::new(),
            saver: None,
            drawer: Box::new(Drawer::new()),
            carry: None,
            pages: |_| None,
            offers: skin::offers,
            out: Vec::new(),
            bookmark: None,
            asked: None,
            picking: false,
            destination: None,
            home: None,
            jacket: None,
            into: None,
            gives: None,
            editing: false,
            naming: None,
            awaited: None,
            late: Vec::new(),
            leaflet: Default::default(),
            stale: Default::default(),
            level: None,
            poured: false,
            answers: false,
            upper: Above::Scene,
            sleeve: Stage::default(),
            tone: Tone::default(),
            meter: Meter::default(),
            stuck: Stuck::default(),
            graphics: crate::cdg::Display::default(),
            wheel: Wheel::default(),
            dial: None,
            button: 0,
            few: Setting::Theme,
            flicked: None,
            grab: None,
            sought: None,
            letter: (0, 0.0, 0.0),
            carried: None,
            swiped: None,
            select_tap: false,
            closing: (0, 0.0),
            sure: 0,
            told: 0,
            again: (0, 0),
            pad: 0.0,
            across: None,
            flipped: 1.0,
            playing: None,
            title: 0.0,
            rng: Rng::new(5),
            sounds: Vec::new(),
            dark: false,
        }
    }
    pub fn words(m: &dyn Model) -> &'static Words {
        m.words()
    }
    /// The language of the screens: its place in `ft_text::tongue::ALL`
    pub fn tongue(m: &dyn Model) -> usize {
        tongue::by_code(Self::words(m).tongue.code).unwrap_or(tongue::ENGLISH)
    }
    pub fn large(m: &dyn Model) -> bool {
        m.setting(Setting::Letters) == 1
    }
    pub fn above(&self) -> Above {
        match self.page {
            _ if self.saver.is_some() => Above::Saver,
            Page::Drawer if !self.out.is_empty() => Above::Toy,
            Page::Drawer => Above::Drawer,
            Page::Shelf if self.shelf == Shelf::Albums => Above::Boxes,
            Page::Shelf => Above::One,
            Page::Search if !self.typing => Above::One,
            Page::Search if self.naming.is_some() => self.upper,
            Page::Search if self.answers => Above::Answers,
            Page::Equalizer => Above::Spectrum,
            Page::Wheel => Above::Wheel,
            Page::Play | Page::Queue | Page::Search => self.upper,
            Page::Settings | Page::Lyrics => Above::Scene,
        }
    }

    // Lists

    /// The rows the page shows below
    pub fn rows(&self, m: &dyn Model) -> Rows {
        let shelf = match (self.page, self.shelf) {
            (Page::Queue, _) => Shelf::Queue,
            (Page::Search, _) => Shelf::Found,
            (Page::Wheel, _) => self.wheel.shelf().unwrap_or(self.shelf),
            (_, Shelf::Albums) => Shelf::Album(self.crates.front()),
            (_, s) => s,
        };
        Rows::new(m, shelf)
    }
    /// There are rows of the library on the page
    pub fn lists(&self) -> bool {
        matches!(self.page, Page::Shelf | Page::Queue) || self.page == Page::Search && !self.typing
    }
    /// Only the song is looked at, and the lists behind it are rows.
    pub fn hides_rows(&self) -> bool {
        self.page == Page::Play && self.lists_page() == Page::Shelf
    }
    /// There is something on the page that can be pushed up and down
    fn rolls(&self) -> bool {
        self.lists() || matches!(self.page, Page::Settings | Page::Lyrics)
    }
    pub fn roll(&self) -> &Roll {
        match self.page {
            Page::Queue => &self.queue,
            Page::Search => &self.found,
            Page::Settings => &self.set,
            Page::Lyrics => &self.song,
            _ => &self.list,
        }
    }
    fn roll_mut(&mut self) -> &mut Roll {
        match self.page {
            Page::Queue => &mut self.queue,
            Page::Search => &mut self.found,
            Page::Settings => &mut self.set,
            Page::Lyrics => &mut self.song,
            _ => &mut self.list,
        }
    }
    /// Where the rows lie, how high one is, and by how much the strip of letters makes them shorter
    pub fn field(&self, m: &dyn Model) -> (Rect, f32, f32) {
        let k = Self::large(m) as usize;
        match self.page {
            Page::Settings => (LINES, LINE, 0.0),
            Page::Lyrics => {
                let (row, n) = [(20.0, 8.0), (27.0, 6.0)][k];
                (Rect { h: row * n, ..WORDS }, row, 0.0)
            }
            _ => {
                let p = self.theme.places();
                let (r, edge) = (p.rows[k], p.rows[k].x + p.rows[k].w);
                let strip = !self.rows(m).heads(m).is_empty();
                let less = if strip { (edge - p.letters.x + 2.0).clamp(0.0, r.w / 3.0) } else { 0.0 };
                (Rect { w: r.w - less, ..r }, p.row[k], less)
            }
        }
    }
    pub fn row_place(&self, m: &dyn Model, i: u32) -> Rect {
        let (r, row, _) = self.field(m);
        Rect::new(r.x, r.y + self.roll().y(i), r.w, row)
    }
    /// `다음에` in the row at this place
    pub fn push_place(&self, m: &dyn Model, t: &Type, row: Rect) -> Rect {
        let (w, large) = (Self::words(m), Self::large(m));
        let r = self.theme.places().push[large as usize].moved(row.x - self.field(m).2, row.y);
        // it grows to the left where a language has long words, and is the same in and out
        let font = if large { Font::Title } else { Font::Body };
        let wide = (t.width(font, w.push).max(t.width(font, w.pushed)) as f32 + 20.0).min(WIDEST).max(r.w);
        Rect { x: r.x + r.w - wide, w: wide, ..r }
    }
    /// Where a list opens: at the row that was chosen here before, or the song that plays, or the first. And its first row on
    /// the glass if it was open before
    pub(crate) fn opens_at(&self, m: &dyn Model, rows: &Rows) -> (u32, Option<u32>) {
        if let Some(k) = self.kept.iter().find(|k| k.0 == rows.shelf) {
            return (k.1, Some(k.2));
        }
        let now = m.now();
        let playing = m.find(rows.shelf, Kind::Song(now.id)).filter(|_| now.state != Playing::Nothing);
        (rows.ups() + playing.unwrap_or(0), None)
    }
    fn open_list(&mut self, m: &dyn Model, rows: Rows) {
        let (chosen, first) = self.opens_at(m, &rows);
        self.list.open_at(chosen);
        if let Some(first) = first {
            self.list.jump(first);
        }
        self.listed = Some((rows.shelf, self.list.chosen));
    }
    /// Remembers where the open list stands.
    fn keep(&mut self) {
        let Some((s, opened)) = self.listed.take() else { return };
        let place = (s, self.list.chosen, self.list.first());
        if matches!(s, Shelf::Album(_)) && self.list.chosen == opened {
            // records that only passed by
            return;
        }
        self.put(place);
    }
    /// The list on the shelf page with its chosen and its first row
    pub fn place(&self) -> Option<(Shelf, u32, u32)> {
        match self.listed {
            Some((s, _)) => Some((s, self.list.chosen, self.list.first())),
            None => self.kept.last().copied(),
        }
    }
    /// The next time this list is opened it stands there.
    pub fn put(&mut self, place: (Shelf, u32, u32)) {
        self.listed = None;
        self.kept.retain(|k| k.0 != place.0);
        if self.kept.len() == KEPT {
            self.kept.remove(0);
        }
        self.kept.push(place);
    }
    /// Shelves have got other numbers.
    pub fn renumber(&mut self, to: &dyn Fn(Shelf) -> Option<Shelf>) {
        self.keep();
        self.wheel.forget();
        (self.dial, self.swiped) = (None, None);
        let list = |i| if let Some(Shelf::List(i)) = to(Shelf::List(i)) { Some(i) } else { None };
        if let Some((s, page)) = self.destination {
            self.destination = Some((to(s).unwrap_or(Shelf::Albums), page));
        }
        if let Some(i) = self.into {
            self.into = list(i);
            // the list is gone, and with it what the songs were for
            self.asked = self.asked.take().filter(|_| self.into.is_some());
        }
        self.gives = self.gives.take().and_then(|(i, songs)| Some((list(i)?, songs)));
        match self.naming.as_mut().map(|n| &mut n.what) {
            Some(Naming::List(i)) => match list(*i) {
                Some(new) => *i = new,
                None => self.leave_name_of_nothing(),
            },
            _ => {}
        }
        self.kept.retain_mut(|k| to(k.0).map(|s| k.0 = s).is_some());
        self.shelf = to(self.shelf).unwrap_or(match self.shelf {
            Shelf::Artist(_) => Shelf::Artists,
            Shelf::Genre(_) => Shelf::Genres,
            Shelf::List(_) => Shelf::Lists,
            _ => Shelf::Folder(0),
        });
    }
    /// Where a language needs more room than a line has, the line shows only the present value, and that opens a sheet with all.
    fn narrow(&mut self, m: &dyn Model, t: &Type, at: Rect) {
        let large = Self::large(m);
        let font = if large { Font::Title } else { Font::Body };
        for line in &mut self.lines {
            let Line::Pick(s, name, names, values) = line else { continue };
            let room = kit::cells(t, large, at, names)[0].x - at.x - 14.0;
            if (t.width(font, name) as f32) > room {
                let now = values.iter().position(|&v| v == m.setting(*s)).unwrap_or(0);
                *line = Line::Few(*s, name, names[now]);
            }
        }
    }
    /// A menu that just opened becomes as wide as its longest line needs, the name and its value side by side: that of the
    /// kinds to the right, and one out of a button or a line to the left.
    fn widen(&mut self, m: &dyn Model, t: &Type) {
        let font = if Self::large(m) { Font::Title } else { Font::Body };
        let Some(s) = self.sheet.as_mut().filter(|s| s.since == 0.0 && s.at.w < 300.0) else { return };
        let of = |c: &Choice| {
            let value = if c.value.is_empty() { 0 } else { t.width(Font::Body, &c.value) + 10 };
            (t.width(font, c.name) + value) as f32 + 2.0 * EDGE + 35.0
        };
        let need = s.choices.iter().map(of).fold(s.at.w, f32::max);
        if s.kind == Sheets::Shelves {
            s.at.w = need.min(312.0 - s.at.x);
        } else {
            let right = s.at.x + s.at.w;
            s.at.w = need.min(300.0);
            s.at.x = right - s.at.w;
        }
    }
    /// Every list knows how long it is before anything is done with it.
    fn fit(&mut self, m: &dyn Model, t: &Type) {
        self.widen(m, t);
        let (r, row, _) = self.field(m);
        match self.page {
            Page::Shelf => {
                let rows = self.rows(m);
                if self.listed.map(|l| l.0) != Some(rows.shelf) {
                    // the finger lies on a row of the list before
                    if let Some(h) = &mut self.held {
                        if matches!(h.thing, Thing::Row(_) | Thing::Number(_) | Thing::Push(_) | Thing::List) {
                            h.thing = Thing::Nothing;
                        }
                    }
                    self.keep();
                    self.list.fit(rows.len(m), row, r.h);
                    self.open_list(m, rows);
                }
                self.list.fit(rows.len(m), row, r.h);
                self.fit_dial(m);
            }
            // another theme has none
            Page::Wheel if self.lists_page() != Page::Wheel => self.page = Page::Shelf,
            Page::Wheel => self.fit_wheel(m),
            Page::Queue => self.queue.fit(m.rows(Shelf::Queue), row, r.h),
            Page::Search => self.found.fit(m.rows(Shelf::Found), row, r.h),
            Page::Settings => {
                self.set.fit(self.lines.len() as u32, row, r.h);
                self.narrow(m, t, Rect { h: row, ..r });
            }
            Page::Lyrics => {
                self.wrap(m, t, r.w);
                self.song.fit(self.wrapped.len() as u32, row, r.h);
            }
            _ => {}
        }
    }
    /// Breaks the words of the song into lines, once for a song and a size of letters.
    fn wrap(&mut self, m: &dyn Model, t: &Type, width: f32) {
        let large = Self::large(m);
        let lines = m.lyrics().unwrap_or(&[]);
        // the words of a song may come again with others in them
        let these = Some((m.now().id, large, (lines.as_ptr() as usize, lines.len())));
        if self.wrapped_for == these {
            return;
        }
        self.wrapped_for = these;
        self.wrapped.clear();
        // the line that is sung may be in bold letters
        let fonts = if large { [Font::Title; 2] } else { [Font::Body, Font::Bold] };
        // the same few hundred letters again and again
        let known = [const { Cell::new(('\0', 0)) }; 256];
        let wide = |c: char| {
            let k = &known[c as usize % 256];
            if k.get().0 != c {
                k.set((c, t.letter(fonts[0], c).max(t.letter(fonts[1], c))));
            }
            k.get().1
        };
        for (i, l) in lines.iter().enumerate() {
            let rows = ft_text::wrap::wrap(&l.text, &wide, width as i32 - 30, 6);
            // an empty line stays as a gap
            let gap = rows.is_empty().then_some(0..0);
            self.wrapped.extend(rows.into_iter().chain(gap).map(|r| (i as u32, r)));
        }
        self.song = Roll::default();
        self.apart = FOLLOW;
    }
    /// The line that is sung now
    pub fn sung(m: &dyn Model) -> Option<usize> {
        let ms = m.now().ms;
        m.lyrics()?.partition_point(|l| l.ms.is_some_and(|t| t <= ms)).checked_sub(1)
    }

    // Going somewhere

    pub fn go(&mut self, m: &dyn Model, page: Page) {
        if page == self.page {
            return;
        }
        self.let_go();
        if self.page == Page::Shelf {
            self.keep();
        }
        let from = core::mem::replace(&mut self.page, page);
        // what is on its way to the mat waits there until one comes again
        if self.goes_back().is_some() {
            self.arrive();
        }
        if self.picking && !matches!(page, Page::Shelf | Page::Search) {
            self.end_picking();
        }
        if self.into.is_some() && !matches!(page, Page::Shelf | Page::Search) {
            // the owner leaves the lists: what was chosen goes to its own
            self.put_down();
        }
        match page {
            // back where one was
            Page::Settings if from == Page::Equalizer => {}
            Page::Equalizer => self.tone.from = from,
            // the page that asked for songs lies there
            Page::Drawer => {
                self.stale = Stale::ALL;
                if let (Some(songs), Some(o)) = (self.asked.take(), self.out.last_mut()) {
                    o.toy.given(if songs.is_empty() { Given::Nothing } else { Given::Songs(songs) });
                }
            }
            Page::Queue => {
                let (r, row, _) = self.field(m);
                self.queue.fit(m.rows(Shelf::Queue), row, r.h);
                self.queue.open_at(m.find(Shelf::Queue, Kind::Song(m.now().id)).unwrap_or(0));
            }
            Page::Settings => self.set = Roll::default(),
            Page::Lyrics => self.apart = FOLLOW,
            _ => {}
        }
    }
    /// Nothing in the hand goes along to another page.
    fn let_go(&mut self) {
        self.drop_it();
        self.select_tap = false;
        self.sheet = None;
        self.dial = None;
        self.carried = None;
        self.swiped = None;
        self.sure = 0;
        self.editing = false;
        self.unname();
    }
    /// What the finger holds is taken out of it and nothing is done with it. What was moved goes back.
    fn drop_it(&mut self) {
        let Some(h) = self.held.take() else { return };
        self.grab = None;
        self.wheel.scrub = None;
        match h.thing {
            Thing::List => self.roll_mut().release(0.0),
            Thing::Handle(_) => {
                self.roll_mut().settle();
                self.carried = self.carried.filter(|c| c.down.is_some());
            }
            _ => {}
        }
    }
    pub fn show(&mut self, m: &dyn Model, s: Shelf) {
        self.destination = None;
        if self.lists_page() == Page::Wheel {
            self.go(m, Page::Wheel);
            return self.wheel_to(m, Some(s));
        }
        let s = match s {
            Shelf::Album(i) => {
                self.crates.go(i);
                Shelf::Albums
            }
            s => s,
        };
        self.let_go();
        if s != self.shelf {
            self.keep();
            self.shelf = s;
        }
        self.go(m, Page::Shelf);
    }
    /// Shows the shelf above this one, with the thing one comes from chosen.
    fn show_above(&mut self, m: &dyn Model, up: Shelf) {
        let from = match self.shelf {
            Shelf::Artist(i) => Some(Kind::Artist(i)),
            Shelf::Genre(i) => Some(Kind::Genre(i)),
            Shelf::Folder(i) => Some(Kind::Folder(i)),
            Shelf::List(i) => Some(Kind::List(i)),
            _ => None,
        };
        self.show(m, up);
        if self.kept.iter().any(|k| k.0 == up) {
            return;
        }
        if let Some(row) = from.and_then(|k| m.find(up, k)) {
            let row = row + Rows::new(m, up).ups();
            self.kept.push((up, row, row.saturating_sub(1)));
        }
    }
    /// One layer back
    fn back(&mut self, m: &dyn Model) {
        self.sound(Touch::Close);
        self.drop_it();
        if let Some(s) = self.sheet.as_mut().filter(|s| !s.closing) {
            s.closing = true;
            if let (Some(kind), from, was) = (s.under, s.from, s.kind) {
                self.open_sheet(m, kind, from, None);
                self.stand(was);
            }
            return;
        }
        let up = m.up(self.shelf);
        match self.page {
            Page::Play => self.go(m, self.lists_page()),
            Page::Wheel => self.leave_level(m),
            Page::Equalizer => self.go(m, self.tone.from),
            Page::Search if self.naming.is_some() => self.leave_name(m),
            Page::Search if self.typing && m.rows(Shelf::Found) > 0 => self.typing = false,
            Page::Search => self.go(m, self.lists_page()),
            Page::Shelf if self.destination.is_some() => self.cancel_destination(m),
            Page::Shelf if self.edits(m) => self.editing = false,
            Page::Shelf if up.is_some() => self.show_above(m, up.unwrap_or_default()),
            _ if self.into.is_some() => self.done(m),
            _ if self.picking => self.end_picking(),
            _ if self.asked.is_some() => self.go(m, Page::Drawer),
            _ => self.go(m, Page::Play),
        }
    }
    /// A song plays, everything else opens.
    fn open(&mut self, m: &dyn Model, i: u32, out: &mut Vec<Intent>) {
        let rows = self.rows(m);
        let Some(row) = rows.get(m, Self::words(m), i) else { return };
        if matches!(row.kind, Kind::Song(_)) && self.asked.is_some() && !row.broken {
            return self.push(m, i, out);
        }
        if let Kind::Song(id) = row.kind {
            self.sound(if row.broken { Touch::Stop } else { Touch::Open });
            out.push(if row.broken { Intent::Why(id) } else { Intent::Play(rows.shelf, i - rows.ups()) });
            return;
        }
        if let Kind::List(list) = row.kind {
            if self.destination.is_some() {
                return self.add_picked(m, list, out);
            }
        }
        if row.kind == Kind::List(edit::NEW) {
            return if self.asked.is_some() { self.sound(Touch::Stop) } else { self.name_new(m) };
        }
        self.sound(Touch::Open);
        match row.kind {
            Kind::Folder(f) if i < rows.ups() => self.show_above(m, Shelf::Folder(f)),
            Kind::Folder(i) => self.show(m, Shelf::Folder(i)),
            Kind::Album(i) => self.show(m, Shelf::Album(i)),
            Kind::Artist(i) => self.show(m, Shelf::Artist(i)),
            Kind::Genre(i) => self.show(m, Shelf::Genre(i)),
            Kind::List(i) => self.show(m, Shelf::List(i)),
            Kind::Stars => self.show(m, Shelf::Stars),
            Kind::Recent => self.show(m, Shelf::Recent),
            Kind::Song(_) => {}
        }
    }
    /// In as the next song, or out again
    fn push(&mut self, m: &dyn Model, i: u32, out: &mut Vec<Intent>) {
        if let Some((id, pushed)) = self.can_push(m, i) {
            let limit = if self.picking || self.into.is_some() { m.list_limit() } else { MANY };
            match &mut self.asked {
                Some(songs) if pushed => songs.retain(|&s| s != id),
                Some(songs) => {
                    if songs.len() >= limit || songs.try_reserve(1).is_err() {
                        return self.sound(Touch::Stop);
                    }
                    songs.push(id);
                }
                None => out.push(Intent::Push(id, !pushed)),
            }
            self.sound(if pushed { Touch::Unpush } else { Touch::Push });
        }
    }
    /// The song in this row that can be pushed in, and whether it is in
    pub fn can_push(&self, m: &dyn Model, i: u32) -> Option<(u32, bool)> {
        match self.rows(m).get(m, Self::words(m), i)? {
            Row { kind: Kind::Song(id), pushed, broken: false, .. } => {
                Some((id, self.asked.as_ref().map_or(pushed, |a| a.contains(&id))))
            }
            _ => None,
        }
    }
    /// This list can be played as a whole.
    pub fn mixes(&self, m: &dyn Model) -> bool {
        let shelf = self.rows(m).shelf;
        self.page == Page::Shelf && !matches!(shelf, Shelf::Artists | Shelf::Genres | Shelf::Lists) && m.rows(shelf) > 0
    }
    /// `모두` and `셔플` stand above it. A list that is chosen from or changed has other buttons there.
    pub fn plays_all(&self, m: &dyn Model) -> bool {
        self.mixes(m) && self.asked.is_none() && !self.edits(m)
    }

    // Sheets

    fn open_sheet(&mut self, m: &dyn Model, kind: Sheets, from: Rect, under: Option<Sheets>) {
        // a finger that is still down has touched something else
        self.drop_it();
        let w = Self::words(m);
        let choices = self.choices(kind, m, w);
        let facts = if kind == Sheets::Info { sheets::facts(m, w) } else { Vec::new() };
        let rows = choices.len().div_ceil(columns(kind)) + facts.len();
        let h = rows as f32 * line_height(kind, rows) + 2.0 * EDGE;
        let (top, bottom) = (at::PAPER.y, at::PAPER.y + at::PAPER.h + 2.0);
        let grid = Grid::of(kind);
        let at = match kind {
            _ if let Some(g) = grid => Rect::new(10.0, top, 300.0, g.sheet(choices.len())),
            Sheets::Shelves => Rect::new(from.x, top, 132.0, h),
            Sheets::Info | Sheets::Jacket => Rect::new(10.0, bottom - h, 300.0, h),
            Sheets::Eq => Rect::new(10.0, from.y + from.h + 4.0, 300.0, h),
            Sheets::Saver => Rect::new(10.0, ((from.y - 2.0).min(bottom) - h).max(top), 300.0, h),
            // out of a button at the bottom upwards, out of a line of the settings over it
            _ => Rect::new(312.0 - 200.0, ((from.y - 2.0).min(bottom) - h).max(top), 200.0, h),
        };
        // nothing stands out among the details until the buttons are used
        let none = if kind == Sheets::Info { u8::MAX } else { 0 };
        let chosen = choices.iter().position(|c| c.on).map_or(none, |i| i as u8);
        let leaf = Leaf::put(grid.map_or(0, |g| chosen as usize / g.most));
        self.sheet =
            Some(Sheet { kind, choices, facts, at, from, t: 0.0, since: 0.0, closing: false, chosen, leaf, under });
    }
    fn choices(&self, kind: Sheets, m: &dyn Model, w: &'static Words) -> Vec<Choice> {
        if kind == Sheets::Theme {
            return sheets::themes((self.offers)(), m, w);
        }
        if kind == Sheets::Values {
            return sheets::values(self.few, m, w);
        }
        if kind == Sheets::Duty {
            let now = m.duties()[self.button as usize];
            let one = |d| Choice { name: duty::name(w, d), on: d == now, number: d as i32, ..Choice::default() };
            let mut all: Vec<_> = duty::shown().map(one).collect();
            // which button this is about
            all[0].value = w.buttons[self.button as usize].into();
            return all;
        }
        let mut all = sheets::choices(kind, m, w, self.shelf);
        if kind == Sheets::Shelves && self.asked.is_none() {
            if !self.edits(m) {
                all.push(Choice { name: w.select, number: -1, ..Choice::default() });
            }
            // The last item is still a single Up from Albums on the wheel.
            if self.theme.way() == Way::Wheel {
                all.push(Choice { name: w.wheel, on: !self.wheel.away, ..Choice::default() });
            }
        }
        if kind == Sheets::Sleep && self.poured {
            // these minutes come from none of the lines
            all.iter_mut().for_each(|c| c.on = false);
        }
        all
    }
    /// Puts the buttons to the line of the menu that opens this sheet.
    fn stand(&mut self, was: Sheets) {
        if let Some(s) = &mut self.sheet {
            s.chosen = match was {
                Sheets::Sleep => sheets::SLEEP,
                Sheets::Upper => sheets::UPPER,
                Sheets::Info => sheets::INFO,
                Sheets::Jacket => sheets::JACKET,
                _ => s.choices.len() as u8 - 1,
            };
        }
    }
    fn menu(&mut self, m: &dyn Model) {
        self.sound(Touch::Open);
        self.open_sheet(m, Sheets::Menu, at::SMALL[3], None);
    }
    fn shelves(&mut self, m: &dyn Model) {
        self.sound(Touch::Open);
        self.go(m, self.lists_page());
        self.open_sheet(m, Sheets::Shelves, at::TABS[1], None);
    }
    fn choose(&mut self, m: &dyn Model, i: u8, out: &mut Vec<Intent>) {
        let Some(s) = &mut self.sheet else { return };
        let Some(number) = s.choices.get(i as usize).filter(|c| !c.off).map(|c| c.number) else {
            return self.sound(Touch::Stop);
        };
        s.chosen = i;
        let (kind, from) = (s.kind, s.from);
        self.sound(Touch::On);
        match (kind, i) {
            (Sheets::Shelves, _) if number == -1 => {
                self.sheet = None;
                if self.page == Page::Wheel {
                    self.show_rows(m);
                }
                self.select_songs(m);
            }
            (Sheets::Shelves, _) => {
                let closing = self.sheet.take().map(|s| Sheet { closing: true, ..s });
                match sheets::SHELVES.get(i as usize) {
                    Some(&s) => self.show(m, s),
                    None if self.page == Page::Wheel => self.show_rows(m),
                    None => {
                        self.wheel.away = false;
                        self.show(m, self.rows(m).shelf);
                    }
                }
                self.sheet = closing;
            }
            (Sheets::Menu, sheets::TO_ALBUM) => self.show(m, Shelf::Album(m.now().album.unwrap_or(0))),
            (Sheets::Menu, sheets::AB) => out.push(Intent::Ab),
            (Sheets::Menu, sheets::SLEEP) => self.open_sheet(m, Sheets::Sleep, from, Some(kind)),
            (Sheets::Menu, sheets::EQ) => self.go(m, Page::Equalizer),
            (Sheets::Menu, sheets::UPPER) => self.open_sheet(m, Sheets::Upper, from, Some(kind)),
            (Sheets::Menu, sheets::TIMING) => self.page_of_song(m, toy::WORDS, Given::Nothing),
            (Sheets::Menu, sheets::NOTE) => self.note(m),
            (Sheets::Menu, sheets::JACKET) => self.open_sheet(m, Sheets::Jacket, from, Some(kind)),
            (Sheets::Menu, _) => self.open_sheet(m, Sheets::Info, from, Some(kind)),
            (Sheets::Jacket, row) => {
                let album = row % 2 != 0;
                let Some((id, _)) = m.jacket(album) else { return };
                if row < 2 {
                    self.page_of_song(m, toy::PICTURES, Given::Choose);
                    self.jacket = self.home.map(|_| (album, id));
                } else {
                    self.sheet = None;
                    out.push(Intent::Jacket(album, id, None));
                }
            }
            (Sheets::Sleep, _) => {
                self.poured = false;
                out.push(match i as usize {
                    0 => Intent::Sleep(None),
                    i if i <= sheets::SLEEPS.len() => Intent::Sleep(Some(sheets::SLEEPS[i - 1])),
                    _ => Intent::SleepAfterSong,
                });
                // the menu shows the value
                self.open_sheet(m, Sheets::Menu, from, None);
                self.stand(kind);
            }
            (Sheets::Eq, i) => out.push(Intent::Set(Setting::Eq, i as i32)),
            // Lyrics has its own page. B brings back the picture that was saved here.
            (Sheets::Upper, 4) => self.go(m, Page::Lyrics),
            (Sheets::Upper, i) => out.push(Intent::Set(Setting::Upper, i as i32)),
            (Sheets::Saver, i) => out.push(Intent::Set(Setting::Saver, i as i32)),
            (Sheets::Guise, i) => out.push(Intent::Set(Setting::Guise, i as i32)),
            (Sheets::Theme, _) => out.push(Intent::Set(Setting::Theme, number)),
            (Sheets::Language, _) => out.push(Intent::Set(Setting::Language, number)),
            (Sheets::Values, _) => out.push(Intent::Set(self.few, number)),
            (Sheets::Duty, _) => out.push(Intent::Duty(self.button, number as u8)),
            (Sheets::Info, _) => {}
        }
    }

    /// The note of the song that is open is changed, or a new one is written.
    fn note(&mut self, m: &dyn Model) {
        let with = self.stuck.seen(m).map_or(Given::Nothing, |s| Given::File(s.path.clone()));
        self.page_of_song(m, toy::STICKY, with);
    }
    /// A page of the drawer for the song that plays. It goes back to where one is now.
    fn page_of_song(&mut self, m: &dyn Model, number: u8, with: Given) {
        let home = (self.out.len(), self.page);
        self.go(m, Page::Drawer);
        self.take_out(number, with);
        self.home = Some(home).filter(|h| self.out.len() > h.0);
    }

    // Settings

    /// Chooses a value of a line, or goes on by one.
    fn set(&mut self, m: &dyn Model, line: u32, value: Option<u8>, step: i32, out: &mut Vec<Intent>) {
        match self.lines.get(line as usize) {
            Some(Line::Pick(s, _, _, values)) => {
                let now = values.iter().position(|&v| v == m.setting(*s)).unwrap_or(0) as i32;
                let to = value.map_or((now + step).rem_euclid(values.len() as i32), |v| v as i32);
                if to != now {
                    out.push(Intent::Set(*s, values[to as usize]));
                    self.sound(if to == 0 { Touch::Off } else { Touch::On });
                }
            }
            Some(&Line::Open(kind, ..)) if step >= 0 => {
                self.sound(Touch::Open);
                if kind == Sheets::Eq {
                    return self.go(m, Page::Equalizer);
                }
                self.open_sheet(m, kind, self.row_place(m, line), None);
            }
            Some(&Line::Few(s, ..)) if step >= 0 => {
                self.sound(Touch::Open);
                self.few = s;
                self.open_sheet(m, Sheets::Values, self.row_place(m, line), None);
            }
            Some(&Line::Button(b, ..)) if step >= 0 => {
                self.sound(Touch::Open);
                self.button = b;
                self.open_sheet(m, Sheets::Duty, self.row_place(m, line), None);
            }
            Some(&Line::Credit(_, _, choice)) if step >= 0 => {
                self.sound(Touch::Press);
                out.push(Intent::Credit(choice));
            }
            Some(Line::Again(..)) if step >= 0 => {
                self.sound(Touch::Press);
                out.push(Intent::Set(Setting::Leaflets, 0));
            }
            Some(Line::Rescan(_)) if step >= 0 => {
                self.sound(Touch::Press);
                out.push(Intent::Rescan);
            }
            _ => {}
        }
    }
    fn part(&mut self, m: &dyn Model, i: u8) {
        if i != self.part {
            self.part = i;
            self.set = Roll::default();
            self.refresh(m);
            self.sound(Touch::Tab);
        }
    }
    /// The names and values in the open sheet and in the settings, after something in the model has changed
    pub fn refresh(&mut self, m: &dyn Model) {
        self.check_dragged_rows(m);
        let w = Self::words(m);
        if let Some(s) = self.sheet.take() {
            let facts = if s.kind == Sheets::Info { sheets::facts(m, w) } else { Vec::new() };
            self.sheet = Some(Sheet { choices: self.choices(s.kind, m, w), facts, ..s });
        }
        self.lines.clear();
        if self.page == Page::Settings {
            self.lines = sheets::lines(self.part, m, w, w.either(self.theme.name()));
        }
    }

    // What lies where

    /// The words are read from the right.
    pub fn from_right(m: &dyn Model) -> bool {
        Self::words(m).tongue.from_right()
    }
    /// 1, and -1 where left and right have changed places
    fn side(m: &dyn Model) -> f32 {
        1.0 - 2.0 * Self::from_right(m) as u8 as f32
    }
    /// In which field a thing changes sides when the words are read from the right: left and right edge added up. `None`: its place
    /// belongs to the hand or to a picture.
    pub(crate) fn sum(&self, m: &dyn Model, thing: Thing) -> Option<f32> {
        let of = |r: Rect| Some(2.0 * r.x + r.w);
        match thing {
            Thing::Tab(_) | Thing::Star | Thing::Slip | Thing::Small(_) | Thing::Typed | Thing::Part(_) => Some(GLASS),
            Thing::Cell(..) | Thing::Preset | Thing::Switch(_) => Some(GLASS),
            Thing::Mini | Thing::MiniButton | Thing::Choice(_) | Thing::Fact(_) | Thing::Level | Thing::Sheet => {
                Some(GLASS)
            }
            Thing::All | Thing::Mix | Thing::Clear | Thing::Save | Thing::Select | Thing::PlayPicked => {
                of(self.theme.places().rows[0])
            }
            Thing::Remove(_) | Thing::Edit | Thing::Put | Thing::Done | Thing::Name => of(self.theme.places().rows[0]),
            Thing::Row(_) | Thing::Number(_) | Thing::Push(_) | Thing::Handle(_) | Thing::Sure(_) | Thing::List => {
                of(self.field(m).0)
            }
            Thing::Line | Thing::Big(_) | Thing::Key(_) | Thing::Letters | Thing::Band(_) => None,
            Thing::Wheel | Thing::Ring(_) | Thing::Show | Thing::Dial(_) | Thing::Dialled => None,
            Thing::Beside | Thing::Nothing => None,
        }
    }
    /// Calls `f` with everything that can be touched, where it is seen. Where two overlap the later one lies on top.
    pub(crate) fn things(&self, m: &dyn Model, t: &Type, f: &mut dyn FnMut(Thing, Rect)) {
        if !Self::from_right(m) {
            return self.lie(m, t, f);
        }
        self.lie(m, t, &mut |thing, r| f(thing, self.sum(m, thing).map_or(r, |sum| r.turned(sum))));
    }
    /// The same as if nothing changed sides
    fn lie(&self, m: &dyn Model, t: &Type, f: &mut dyn FnMut(Thing, Rect)) {
        if let Some(s) = self.sheet.as_ref().filter(|s| !s.closing) {
            f(Thing::Beside, Rect::new(0.0, 0.0, 320.0, 240.0));
            if s.kind == Sheets::Sleep {
                f(Thing::Level, LEVEL);
            }
            if Grid::of(s.kind).is_some() {
                f(Thing::Sheet, s.at);
            }
            for (i, _) in s.facts.iter().enumerate().filter(|f| f.1.to.is_some()) {
                f(Thing::Fact(i as u8), s.line(s.choices.len() + i));
            }
            let inside = s.inside();
            return (0..s.choices.len()).for_each(|i| {
                let r = kit::both(s.line(i), inside);
                if r.w > 0.0 {
                    f(Thing::Choice(i as u8), r);
                }
            });
        }
        at::TABS.iter().enumerate().for_each(|(i, r)| f(Thing::Tab(i as u8), Rect { h: TAB, ..*r }));
        if self.page == Page::Play {
            f(Thing::Star, Rect::new(at::STAR.0 - 18.0, at::STAR.1 - 15.0, 36.0, 24.0));
            if m.slips().is_some_and(|s| !s.list.is_empty()) && m.setting(Setting::Notes) != 2 {
                f(Thing::Slip, stuck::TOUCH);
            }
            if self.play_wheel() {
                self.wheel_things(f);
            } else {
                f(Thing::Line, Rect::new(at::LINE.x - 10.0, 52.0, at::LINE.w + 20.0, 25.0));
                for (i, (x, y, r)) in at::BIG.into_iter().enumerate() {
                    f(Thing::Big(i as u8), Rect::new(x - r, y - r, 2.0 * r, 2.0 * r));
                }
            }
            return at::SMALL.iter().enumerate().for_each(|(i, r)| f(Thing::Small(i as u8), *r));
        }
        f(Thing::Mini, Rect { w: 249.0, ..at::MINI });
        f(Thing::MiniButton, Rect::new(at::MINI_BUTTON.0 - 28.0, at::MINI.y, 59.0, at::MINI.h));
        if self.page == Page::Equalizer {
            return self.tone_things(m, t, f);
        }
        if self.page == Page::Wheel {
            return self.wheel_things(f);
        }
        if self.page == Page::Search && self.typing {
            return self.keyboard.face().places().for_each(|(k, r)| f(Thing::Key(k), r));
        }
        if !self.rolls() {
            return;
        }
        let (field, row, _) = self.field(m);
        let p = self.theme.places();
        match self.page {
            Page::Settings => PARTS.iter().enumerate().for_each(|(i, r)| f(Thing::Part(i as u8), *r)),
            Page::Search if !self.picking => {
                let mut r = at::TYPED;
                if let Some((_, button, _)) = self.above_rows(m, t)[0] {
                    let field = self.theme.places().rows[0];
                    let shift = if Self::from_right(m) { GLASS - (2.0 * field.x + field.w) } else { 0.0 };
                    r.w = button.x + shift - r.x - 3.0;
                }
                f(Thing::Typed, r);
            }
            Page::Shelf if self.edits(m) => f(Thing::Name, self.name_place(m, t)),
            Page::Shelf if self.plays_all(m) => {
                f(Thing::All, p.all);
                f(Thing::Mix, p.mix);
            }
            _ => {}
        }
        self.above_rows(m, t).into_iter().flatten().for_each(|(thing, r, _)| f(thing, r));
        if let Some(d) = &self.dial {
            return self.dial_things(m, d, f);
        }
        f(Thing::List, field);
        for i in self.roll().seen() {
            let r = Rect::new(field.x, field.y + self.roll().y(i), field.w, row);
            match self.page {
                Page::Settings => match self.lines.get(i as usize) {
                    Some(Line::Pick(_, _, names, _)) => {
                        let cells = kit::cells(t, Self::large(m), r, names);
                        (0..names.len()).for_each(|k| f(Thing::Cell(i, k as u8), Rect { y: r.y, h: r.h, ..cells[k] }));
                    }
                    Some(
                        Line::Few(..)
                        | Line::Open(..)
                        | Line::Button(..)
                        | Line::Rescan(_)
                        | Line::Again(..)
                        | Line::Credit(..),
                    ) => f(Thing::Cell(i, 0), r),
                    _ => {}
                },
                _ if self.moves_rows(m) => {
                    f(Thing::Row(i), r);
                    if self.page != Page::Queue || m.queue_target(i, i).is_some() {
                        f(Thing::Handle(i), Rect::new(r.x + r.w - HANDLE, r.y, HANDLE, r.h));
                    }
                }
                _ => {
                    f(Thing::Row(i), r);
                    if !self.picking && self.numbered() && i >= self.rows(m).ups() {
                        f(Thing::Number(i), Rect { w: at::NUMBER, ..r });
                    }
                    if !self.picking
                        && self.page != Page::Lyrics
                        && i == self.roll().chosen
                        && self.can_push(m, i).is_some()
                    {
                        f(Thing::Push(i), self.push_place(m, t, r));
                    }
                }
            }
        }
        if let Some(s) = self.swiped.filter(|s| s.asks()) {
            let r = self.row_place(m, s.row);
            f(Thing::Sure(s.row), Rect::new(r.x + r.w - OUT, r.y, OUT, r.h));
        }
        if self.lists() && !self.rows(m).heads(m).is_empty() {
            f(Thing::Letters, p.letters);
        }
    }
    /// See `View::turned_at`.
    pub fn turned_at(&self, m: &dyn Model, t: &Type, at: (f32, f32)) -> Option<f32> {
        let (thing, _) = Self::nearest(at, &mut |f| self.lie(m, t, f)).filter(|_| Self::from_right(m))?;
        self.sum(m, thing)
    }
    /// The thing under a finger
    fn hit(&self, m: &dyn Model, t: &Type, at: (f32, f32)) -> Option<(Thing, Rect)> {
        Self::nearest(at, &mut |f| self.things(m, t, f))
    }
    /// A small one may be missed by a little; between two the nearer one gets it.
    #[allow(clippy::type_complexity)]
    fn nearest((x, y): (f32, f32), things: &mut dyn FnMut(&mut dyn FnMut(Thing, Rect))) -> Option<(Thing, Rect)> {
        let mut best: Option<(Thing, Rect, f32)> = None;
        things(&mut |thing, r| {
            let beside = match thing {
                // these fill their field, there is nothing beside them
                Thing::Row(_)
                | Thing::Number(_)
                | Thing::Dial(_)
                | Thing::Choice(_)
                | Thing::Fact(_)
                | Thing::Sure(_)
                | Thing::List
                | Thing::Cell(..)
                | Thing::Tab(_) => (0.0, 0.0),
                _ => (((SMALLEST.0 - r.w) / 2.0).max(0.0), ((SMALLEST.1 - r.h) / 2.0).max(0.0)),
            };
            let away = |from: f32, to: f32, v: f32| (from - v).max(v - to).max(0.0);
            let (dx, dy) = (away(r.x, r.x + r.w, x), away(r.y, r.y + r.h, y));
            let d = dx * dx + dy * dy;
            if dx <= beside.0 && dy <= beside.1 && best.is_none_or(|b| d <= b.2) {
                best = Some((thing, r, d));
            }
        });
        best.map(|b| (b.0, b.1))
    }
    /// How far a thing is down
    pub fn feel(&self, thing: Thing) -> Feel {
        let t = self.press.iter().find(|p| p.0 == Some(thing)).map_or(0.0, |p| p.1);
        Feel { down: self.down == Some(thing), t, ..Feel::default() }
    }

    // The finger

    /// Something was touched and let go again.
    fn act(&mut self, m: &dyn Model, t: &Type, thing: Thing, now: u64, out: &mut Vec<Intent>) {
        match thing {
            Thing::Tab(0)
                if self.page == Page::Play
                    && matches!(self.theme.group(), crate::art::WHEEL | crate::art::WHEELBLACK) =>
            {
                self.wheel.controls = !self.wheel.controls;
                self.sound(Touch::Tab);
            }
            Thing::Tab(1) if matches!(self.page, Page::Shelf | Page::Wheel) => self.shelves(m),
            Thing::Tab(i) => {
                self.sound(Touch::Tab);
                self.go(m, [Page::Play, self.lists_page(), Page::Queue, Page::Drawer, Page::Settings][i as usize % 5]);
            }
            Thing::Star => self.star(m, out),
            Thing::Slip => {
                let opens = self.stuck.tap(m);
                self.sound(if opens { Touch::Open } else { Touch::Off });
            }
            Thing::Big(0) => self.skip(Intent::Prev, out),
            Thing::Big(1) | Thing::MiniButton => self.toggle(m, out),
            Thing::Big(_) => self.skip(Intent::Next, out),
            Thing::Small(0) => {
                let to = (m.repeat() + 1) % 3;
                self.sound(if to == 0 { Touch::Off } else { Touch::On });
                out.push(Intent::Repeat(to));
            }
            Thing::Small(1) => {
                self.sound(if m.shuffle() { Touch::Off } else { Touch::On });
                out.push(Intent::Shuffle(!m.shuffle()));
            }
            Thing::Small(2) if m.lyrics().is_none() && m.graphics().is_none() => self.sound(Touch::Stop),
            Thing::Small(2) => {
                self.sound(Touch::Open);
                self.go(m, Page::Lyrics);
            }
            Thing::Small(_) => self.menu(m),
            Thing::Ring(key) => self.press_wheel(m, key, out),
            Thing::Show => self.show_rows(m),
            Thing::Number(row) => self.open_dial(m, row),
            Thing::Dial(key) => self.press_dial(m, key as u32),
            Thing::Dialled => self.undial(),
            Thing::Mini => {
                self.sound(Touch::Tab);
                self.go(m, Page::Play);
            }
            Thing::Select => self.select_songs(m),
            Thing::PlayPicked => self.play_picked(m, out),
            Thing::All | Thing::Mix if self.asked.is_some() => {
                self.sound(Touch::Push);
                // One song beyond the limit lets the shell report a truncated list.
                let limit = if self.picking {
                    m.list_limit()
                } else {
                    self.into.map_or(MANY, |_| m.list_limit().saturating_add(1))
                };
                m.select_all(self.rows(m).shelf, self.asked.get_or_insert_default(), limit);
            }
            Thing::All | Thing::Mix => {
                self.sound(Touch::Press);
                out.push(Intent::PlayAll(self.rows(m).shelf, thing == Thing::Mix));
            }
            Thing::Clear if self.sure > 0 => {
                self.sure = 0;
                self.sound(Touch::Unpush);
                out.push(Intent::ClearQueue);
            }
            Thing::Clear => {
                self.sure = SURE;
                self.sound(Touch::Press);
            }
            Thing::Save if self.picking => self.pick_destination(m),
            Thing::Save if self.told > 0 => {}
            Thing::Save => self.name_queue(m),
            Thing::Edit => self.edit(),
            Thing::Remove(i) => self.remove_row(m, i),
            Thing::Put => self.put_in(m),
            Thing::Done => self.done(m),
            Thing::Name => self.name_list(m),
            Thing::Sure(_) => self.yes(),
            Thing::Fact(i) => self.fact(m, i),
            Thing::Row(i) if self.page == Page::Lyrics => {
                let line = self.wrapped.get(i as usize).map_or(0, |w| w.0 as usize);
                if let Some(ms) = m.lyrics().and_then(|l| l.get(line)?.ms) {
                    self.sound(Touch::Row);
                    self.apart = FOLLOW;
                    self.seek(m, ms, out);
                }
            }
            Thing::Row(i) => {
                // a song is chosen first and plays with the second touch; what only opens does so at once
                let first = !self.picking && self.can_push(m, i).is_some() && self.roll().chosen != i;
                self.roll_mut().choose(i, false);
                if first {
                    self.sound(Touch::Row);
                } else {
                    self.open(m, i, out);
                }
            }
            Thing::Push(i) => self.push(m, i, out),
            Thing::Key(k) => self.key(m, k, false, now, out),
            Thing::Typed => {
                self.sound(Touch::Open);
                self.typing = true;
            }
            Thing::Part(i) => self.part(m, i),
            Thing::Cell(line, value) => self.set(m, line, Some(value), 0, out),
            Thing::Choice(i) => self.choose(m, i, out),
            Thing::Beside => self.back(m),
            Thing::Switch(i) => self.switch(m, i == 1, out),
            Thing::Preset => self.presets(m, t),
            Thing::Sheet
            | Thing::Band(_)
            | Thing::Line
            | Thing::Letters
            | Thing::Level
            | Thing::Wheel
            | Thing::Handle(_)
            | Thing::List
            | Thing::Nothing => {}
        }
    }
    fn key(&mut self, m: &dyn Model, k: Key, held: bool, now: u64, out: &mut Vec<Intent>) {
        if k == Key::Go && self.naming.is_some() {
            return self.named(m, out);
        }
        self.sound(Touch::Key);
        if self.naming.is_some() {
            self.keyboard.press(k, held, now);
        } else if k == Key::Go {
            self.typing = m.rows(Shelf::Found) == 0;
        } else if self.keyboard.press(k, held, now) {
            out.push(Intent::Search(self.keyboard.text.clone()));
            self.found = Roll::default();
        }
    }
    fn star(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        let now = m.now();
        if now.state != Playing::Nothing {
            self.sound(if now.starred { Touch::Off } else { Touch::Star });
            out.push(Intent::Star(now.id, !now.starred));
        }
    }
    fn toggle(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        if m.now().state == Playing::Nothing {
            self.sound(Touch::Tab);
            return self.go(m, self.lists_page());
        }
        self.sound(Touch::Press);
        out.push(Intent::Toggle);
    }
    fn skip(&mut self, i: Intent, out: &mut Vec<Intent>) {
        self.sound(Touch::Press);
        out.push(i);
    }
    fn seek(&mut self, m: &dyn Model, ms: u32, out: &mut Vec<Intent>) {
        self.sought = Some((ms, Wait::new(m)));
        out.push(Intent::Seek(ms));
    }
    pub(crate) fn sound(&mut self, t: Touch) {
        self.sounds.push((t, 1.0));
    }
    /// The song that plays; its place is the one it was just put to
    pub fn now<'a>(&self, m: &'a dyn Model) -> crate::Now<'a> {
        let now = m.now();
        let held = self.wheel.ms.filter(|_| self.page == Page::Wheel);
        crate::Now { ms: held.or(self.sought.map(|s| s.0)).unwrap_or(now.ms), ..now }
    }
    /// Puts the list to the letter under the finger.
    fn strip(&mut self, m: &dyn Model, y: f32, first: bool) {
        let rows = self.rows(m);
        let heads = rows.heads(m);
        let r = self.theme.places().letters;
        let Some(i) = kit::letter_at(y - r.y, r.h, heads) else { return };
        if first || i != self.letter.0 {
            if matches!(rows.shelf, Shelf::Album(_)) {
                self.crates.go(heads[i].row);
            } else {
                self.roll_mut().choose(heads[i].row, false);
                self.roll_mut().jump(heads[i].row);
                self.sound(Touch::Flip);
            }
        }
        self.letter = (i, y.clamp(r.y, r.y + r.h), self.letter.2);
    }
    fn pour(&mut self, minutes: u16, out: &mut Vec<Intent>) {
        self.poured = minutes > 0 && !sheets::SLEEPS.contains(&minutes);
        out.push(Intent::Sleep((minutes > 0).then_some(minutes)));
    }
    /// The hand holds the water at this height.
    fn pull(&mut self, y: f32) {
        let part = ((MINUTES.0 - y) / (MINUTES.0 - MINUTES.1)).clamp(0.0, 1.0);
        let min = libm::roundf(part * sheets::MOST as f32) as u16;
        if self.level.replace(min).is_some_and(|was| was / 5 != min / 5) {
            self.sound(Touch::Row);
        }
    }
    /// Something is held for `ms` milliseconds: true when it is time to do it once more. `every`: by how often it was.
    fn repeats(&mut self, ms: u32, dt: u32, every: impl Fn(u32) -> u32) -> bool {
        if ms < LONG {
            self.again = (0, 0);
            return false;
        }
        if self.again.0 > dt {
            self.again.0 -= dt;
            return false;
        }
        self.again = (every(self.again.1), self.again.1 + 1);
        true
    }
    /// Through the song: 5 seconds at first, 30 in the end
    fn seeking(&mut self, ms: u32, dt: u32, forward: bool, out: &mut Vec<Intent>) {
        if self.repeats(ms, dt, |_| 350) {
            let step = [5, 5, 5, 10, 10, 15, 20, 30][self.again.1.min(8) as usize - 1] * 1000;
            out.push(Intent::SeekBy(if forward { step } else { -step }));
        }
    }
    fn touch(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        let f = self.hand.finger;
        if f.phase == Phase::Down {
            return self.take(m, t, f.at);
        }
        if f.phase == Phase::None {
            // it went without letting go: the screens went dark under it
            return self.drop_it();
        }
        let Some(mut h) = self.held else { return };
        let ((x, y), up) = (f.at, f.phase == Phase::Up);
        h.inside = h.at.inset(-NEAR).has(x, y);
        let long = h.inside && !up && f.ms >= LONG;
        match h.thing {
            Thing::Row(_) | Thing::Number(_) | Thing::Push(_) | Thing::List | Thing::Cell(..) => {
                self.push_list(m, &mut h, up)
            }
            Thing::Handle(_) => self.carry(m, y, up, i.dt, out),
            Thing::Line if !up => {
                let near = (y - at::LINE.y).abs() <= AWAY && m.now().len_ms > 0;
                self.grab = near.then(|| line_at(x));
            }
            Thing::Line => {
                if let Some(p) = self.grab.take() {
                    self.sound(Touch::Release);
                    self.seek(m, (p * m.now().len_ms as f32) as u32, out);
                }
            }
            Thing::Letters => self.strip(m, y, false),
            Thing::Wheel | Thing::Ring(_) => self.turn_wheel(m, &mut h, up, i.dt, out),
            Thing::Band(_) => self.slide(m, y, out),
            Thing::Choice(_) | Thing::Sheet => self.drag_leaf(m, &mut h, up),
            Thing::Level if !up => self.pull(y),
            Thing::Level => {
                if let Some(min) = self.level.take() {
                    self.sound(Touch::Release);
                    self.pour(min, out);
                }
            }
            Thing::Key(Key::Back) if long => {
                if self.repeats(f.ms, i.dt, |n| (130 - 12 * n.min(8)).max(34)) {
                    self.key(m, Key::Back, false, i.now, out);
                }
            }
            Thing::Key(k) if h.inside && !up && f.ms >= DIGIT && self.keyboard.face().held(k).is_some() => {
                self.key(m, k, true, i.now, out);
                h.thing = Thing::Nothing;
            }
            Thing::Big(b @ (0 | 2)) if long => self.seeking(f.ms, i.dt, b == 2, out),
            _ => {}
        }
        self.held = (!up).then_some(h);
        let done =
            matches!(h.thing, Thing::Big(0 | 2) | Thing::Ring(wheel::NEXT | wheel::PREV) | Thing::Key(Key::Back))
                && f.ms >= LONG;
        if up && h.inside && h.anchor.is_none() && !done {
            self.act(m, t, h.thing, i.now, out);
        }
    }
    /// The finger comes down.
    fn take(&mut self, m: &dyn Model, t: &Type, (x, y): (f32, f32)) {
        self.buttons = false;
        self.held = None;
        self.again = (0, 0);
        let Some((mut thing, at)) = self.hit(m, t, (x, y)) else {
            self.no();
            return;
        };
        let moves = matches!(
            thing,
            Thing::Row(_) | Thing::Number(_) | Thing::Push(_) | Thing::Handle(_) | Thing::List | Thing::Cell(..)
        );
        if moves && self.roll().moving() {
            // a list on its way is stopped by the finger, nothing else happens
            self.roll_mut().hold();
            thing = Thing::List;
        }
        if !matches!(thing, Thing::Sure(_)) && self.no() && moves {
            thing = Thing::Nothing;
        }
        match thing {
            Thing::Letters => self.strip(m, y, true),
            Thing::Band(i) => self.grip(m, i, y),
            Thing::Wheel => thing = self.take_wheel(m, (x, y)),
            Thing::Level => self.pull(y),
            Thing::Handle(row) => {
                let top = self.roll().y(row);
                let grip = y - self.field(m).0.y - top;
                if let Some((kind, _)) = self.takes_out(m, row) {
                    self.carried =
                        Some(Carried { kind, from: row, to: row, y: top, grip, gap: row as f32, down: None });
                }
            }
            Thing::Line if m.now().len_ms > 0 => self.grab = Some(line_at(x)),
            _ => {}
        }
        self.held = Some(Held { thing, at, inside: true, anchor: None });
    }
    /// A finger on a list: up and down pushes it, to the side takes a song out of the queue or turns to the next record.
    fn push_list(&mut self, m: &dyn Model, h: &mut Held, up: bool) {
        let f = self.hand.finger;
        if self.page == Page::Lyrics {
            self.apart = 0;
        }
        if let Some(s) = self.swiped.as_mut().filter(|s| matches!(s.pull, Pull::Held)) {
            s.dx = (Self::side(m) * (f.at.0 - h.anchor.map_or(f.at.0, |a| a.0))).min(0.0);
            if up {
                self.let_row(m);
            }
            return;
        }
        if h.anchor.is_none() && f.far > SLIDE {
            let (dx, dy) = (f.at.0 - f.from.0, f.at.1 - f.from.1);
            let side = dx.abs() > 1.5 * dy.abs();
            if side && self.swiped.is_some() {
                // the one before is still on its way out
                if up {
                    h.thing = Thing::Nothing;
                }
                return;
            }
            h.anchor = Some(f.at);
            let swipe = match h.thing {
                Thing::Row(row) if side => self.pull_row(m, row),
                _ => None,
            };
            match h.thing {
                Thing::Row(_) if side && (self.page == Page::Queue || swipe.is_some()) => {
                    self.swiped = swipe.filter(|_| dx * Self::side(m) < 0.0);
                    if self.swiped.is_none() {
                        h.thing = Thing::Nothing;
                    }
                    return;
                }
                _ if side && self.above() == Above::Boxes => {
                    self.turn(if dx < 0.0 { 1 } else { -1 });
                    h.thing = Thing::Nothing;
                    return;
                }
                _ => h.thing = Thing::List,
            }
        }
        if let Some(a) = h.anchor {
            self.roll_mut().drag(f.at.1 - a.1);
        }
        if up && h.thing == Thing::List {
            self.roll_mut().release(if h.anchor.is_some() { f.speed().1 } else { 0.0 });
        }
    }
    /// The row that was pushed out of the list is gone: the rows below it close up, and what the hand holds of them and what
    /// is chosen stays the same song.
    fn close_up(&mut self, m: &dyn Model, ms: u32) {
        let Some(Swiped { row, pull: Pull::Gone(wait), .. }) = &mut self.swiped else { return };
        if !wait.over(m, ms) {
            return;
        }
        let (row, gone) = (*row, m.stamp() != wait.stamp);
        self.swiped = None;
        if !gone {
            return;
        }
        self.closing = (row, 1.0);
        let up = |i: u32| i - (i > row) as u32;
        self.roll_mut().chosen = up(self.roll().chosen);
        if let Some(h) = &mut self.held {
            h.thing = match h.thing {
                Thing::Row(i) if i == row => Thing::Nothing,
                Thing::Row(i) => Thing::Row(up(i)),
                Thing::Handle(i) => Thing::Handle(up(i)),
                t => t,
            };
        }
        if let Some(c) = &mut self.carried {
            c.gap -= (c.from > row) as u8 as f32;
            (c.from, c.to) = (up(c.from), up(c.to));
        }
    }
    /// A song of the queue or of a list in the hand. Near the ends the list moves along.
    fn carry(&mut self, m: &dyn Model, y: f32, up: bool, dt: u32, out: &mut Vec<Intent>) {
        let (r, row, _) = self.field(m);
        let list = if let (Shelf::List(i), true) = (self.shelf, self.edits(m)) { Some(i) } else { None };
        let Some(mut c) = self.carried else { return };
        let roll = self.roll_mut();
        // Overshoot drives the scroll. Keep the floating title inside the
        // viewport, even when a thumb is already on the mini player.
        let hand = (y - r.y - c.grip).clamp(-row / 2.0, r.h - row / 2.0);
        let over = hand.min(0.0) + (hand + row - r.h).max(0.0);
        let bottom = (r.h - row).max(0.0);
        c.y = hand.clamp(0.0, bottom);
        if over != 0.0 {
            roll.nudge(over / row * 0.5 * dt as f32);
        }
        let to = libm::roundf((roll.top() + c.y) / row).max(0.0) as u32;
        c.to = to.min(roll.n.saturating_sub(1));
        if list.is_none() && c.to != c.from {
            let target = m.queue_target(c.from, c.to).unwrap_or(c.from);
            if c.to != target {
                c.to = target;
                c.y = roll.y(target).clamp(0.0, bottom);
            }
        }
        if up {
            roll.settle();
            c.down = Some(Wait::new(m));
            if c.to != c.from {
                let y = roll.y(c.to);
                roll.choose(c.to, y < 0.0 || y > bottom);
                out.push(list.map_or(Intent::Move(c.from, c.to), |i| Intent::ListMove(i, c.from, c.to)));
                self.sound(Touch::Release);
            }
        }
        self.carried = Some(c);
    }

    // The buttons

    fn press_keys(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        let k = self.hand.keys;
        self.buttons |= k.down.0 != 0;
        let left_hand = m.setting(Setting::LeftHand) == 1;
        let turns = self.keys_on_leaf(m);
        if !turns {
            self.shoulders(m, t, i.dt, out);
        }
        if k.down.has(Keys::START) {
            self.no();
            self.sure = 0;
            self.dark = true;
            return self.sound(Touch::Off);
        }
        let asked = k.down.0 != 0 && self.no();
        if self.above() == Above::Toy {
            // everything else belongs to the thing in the hand
            if k.down.has(Keys::SELECT) {
                self.star(m, out);
            }
        } else if self.page == Page::Drawer && k.down.has(self.drawer.keys()) {
            // so do these
        } else if self.sheet.as_ref().is_some_and(|s| !s.closing) {
            self.keys_on_sheet(m, out);
        } else if self.keys_on_dial() {
            // the numbers
        } else if asked && k.down.has(Keys::B) {
            self.sound(Touch::Close);
        } else if k.down.has(Keys::B) {
            self.back(m);
        } else if k.down.has(Keys::Y) && self.page != Page::Play && !(self.page == Page::Search && self.typing) {
            self.sound(Touch::Open);
            self.go(m, Page::Search);
            self.typing = true;
        } else {
            match self.page {
                Page::Play | Page::Lyrics => self.keys_on_play(m, t, i, out),
                Page::Settings => self.keys_on_settings(m, out),
                Page::Equalizer => self.keys_on_tone(m, t, i, out),
                Page::Wheel => self.keys_on_wheel(m, i, out),
                Page::Search if self.naming.is_some() => {
                    if k.down.has(Keys::A) {
                        self.named(m, out);
                    }
                }
                Page::Shelf | Page::Queue | Page::Search => self.keys_on_list(m, i, left_hand, out),
                Page::Drawer if k.down.has(Keys::SELECT) => self.star(m, out),
                Page::Drawer => {}
            }
        }
    }
    /// 1 down, -1 up
    fn way(&self) -> i32 {
        let k = self.hand.keys.again;
        k.has(Keys::DOWN) as i32 - k.has(Keys::UP) as i32
    }
    fn keys_on_sheet(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        let (k, way) = (self.hand.keys, self.way());
        if self.open_kind() == Some(Sheets::Info) {
            return self.keys_on_facts(m);
        }
        let Some(s) = &mut self.sheet else { return };
        let (chosen, n) = (s.chosen, s.choices.len() as i32);
        let again = self.hand.keys.again;
        let mut side = again.has(Keys::RIGHT) as i32 - again.has(Keys::LEFT) as i32;
        if s.kind != Sheets::Sleep {
            side *= Self::side(m) as i32;
        }
        let way = if s.columns() > 1 && side != 0 { n / 2 } else { way };
        if s.kind == Sheets::Sleep && side != 0 {
            // to the next five minutes
            let now = m.status().sleep.unwrap_or(0).min(sheets::MOST) as i32;
            let to = if side > 0 { now / 5 * 5 + 5 } else { (now - 1).div_euclid(5) * 5 };
            let to = to.clamp(0, sheets::MOST as i32) as u16;
            self.pour(to, out);
            return self.sound(Touch::Row);
        }
        if s.kind == Sheets::Duty && k.down.has(Keys::X) {
            // as it was at first
            s.leaf = Leaf::put(0);
            self.choose(m, 0, out);
        } else if k.down.has(Keys::B | Keys::X) || n == 0 && k.down.has(Keys::A) {
            self.back(m);
        } else if k.down.has(Keys::A) {
            self.choose(m, chosen, out);
        } else if let Some(g) = Grid::of(s.kind).filter(|_| side != 0 || way != 0) {
            self.step_leaf(g, side, way);
        } else if way != 0 && n > 0 {
            s.chosen = (chosen as i32 + way).rem_euclid(n) as u8;
            self.sound(Touch::Row);
        }
    }
    fn keys_on_play(&mut self, m: &dyn Model, t: &Type, i: &Input, out: &mut Vec<Intent>) {
        self.duties(m, t, i, out);
        if self.page == Page::Lyrics {
            let (push, way) = (stick(i.pad.1) + stick(i.stick.1), self.way());
            if push != 0.0 || way != 0 {
                self.apart = 0;
                self.song.nudge(push * -0.4 * i.dt as f32);
                self.song.turn(way as f32);
            } else {
                self.song.settle();
            }
        }
    }
    fn keys_on_settings(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        let (k, way) = (self.hand.keys, self.way());
        let chosen = self.set.chosen;
        if k.down.has(Keys::X) {
            self.part(m, (self.part + 1) % 4);
        } else if k.down.has(Keys::A) {
            self.set(m, chosen, None, 1, out);
        } else if k.down.has(Keys::LEFT | Keys::RIGHT) {
            // to the value that lies on that side
            let way = if k.down.has(Keys::RIGHT) { 1 } else { -1 };
            self.set(m, chosen, None, way * Self::side(m) as i32, out);
        } else if way != 0 {
            self.move_choice(way as i64);
        }
    }
    /// One record further or back. At the end it gives a little, but not again and again as long as the button is held.
    fn turn(&mut self, way: i32) {
        let first =
            !self.hand.keys.again.has(Keys::LEFT | Keys::RIGHT) || self.hand.keys.down.has(Keys::LEFT | Keys::RIGHT);
        if self.crates.more(way) {
            self.crates.step_by(way);
        } else if first {
            self.crates.step_by(way);
            self.sound(Touch::Stop);
        }
    }
    /// Chooses a row so many further on; silent only when the list stands at its end already and the button is just held
    fn move_choice(&mut self, by: i64) {
        let (chosen, n, first) = (self.roll().chosen, self.roll().n, self.hand.keys.down.0 != 0);
        let to = (chosen as i64 + by).clamp(0, (n as i64 - 1).max(0)) as u32;
        if to != chosen {
            self.sound(Touch::Row);
        } else if first {
            self.sound(Touch::Stop);
        }
        self.roll_mut().choose(to, true);
    }
    fn keys_on_list(&mut self, m: &dyn Model, i: &Input, left_hand: bool, out: &mut Vec<Intent>) {
        let k = self.hand.keys;
        let typing = self.page == Page::Search && self.typing;
        let (roll, chosen) = (*self.roll(), self.roll().chosen);
        let side = k.again.has(Keys::RIGHT) as i32 - k.again.has(Keys::LEFT) as i32;
        if self.picking && !typing && k.down.has(Keys::SELECT) {
            if self.destination.is_some() {
                return self.open(m, chosen, out);
            }
            return self.play_picked(m, out);
        }
        if self.row_keys(m, out) {
            return;
        }
        let hand = left_hand && !typing && k.down.has(Keys::LEFT | Keys::RIGHT);
        if k.down.has(Keys::A) || hand && side > 0 {
            return self.open(m, chosen, out);
        }
        if hand {
            return self.back(m);
        }
        if k.down.has(Keys::X) && self.page != Page::Search {
            return self.shelves(m);
        }
        if k.down.has(Keys::SELECT | Keys::X) {
            self.push(m, chosen, out);
        }
        let mut step = self.way() as i64 + self.by_pad(i) as i64;
        if side != 0 && !left_hand && !typing {
            if self.above() == Above::Boxes {
                self.turn(side);
            } else {
                step += side as i64 * (roll.view / roll.row) as i64;
            }
        }
        if step != 0 {
            self.move_choice(step);
        }
        let push = stick(i.stick.1);
        if push != 0.0 {
            self.roll_mut().nudge(push * -0.8 * i.dt as f32);
        } else {
            self.roll_mut().settle();
        }
    }
    /// The pad as one direction. Pushed askew it goes on with what it began until the other way is clearly further.
    fn straight(&mut self, (x, y): (f32, f32)) -> (f32, f32) {
        let more = x.abs() / y.abs().max(0.001);
        self.across = match self.across {
            _ if x.abs().max(y.abs()) < 0.15 => None,
            Some(true) if more > 0.75 => Some(true),
            Some(false) if more < 1.33 => Some(false),
            _ => Some(more > 1.0),
        };
        match self.across {
            Some(true) => (x, 0.0),
            Some(false) => (0.0, y),
            None => (0.0, 0.0),
        }
    }
    /// The pad moves the choice: one row at once, then on by itself, up to 30 rows a second
    fn by_pad(&mut self, i: &Input) -> i32 {
        let y = i.pad.1;
        // a hand is never quite still: what has begun ends a little further down
        if y.abs() < if self.pad == 0.0 { 0.45 } else { 0.35 } {
            self.pad = 0.0;
            return 0;
        }
        if self.pad == 0.0 {
            // half a second until the second one
            self.pad = -2.0 * -y.signum();
            return -y.signum() as i32;
        }
        let over = (y.abs() - 0.45).max(0.0) / 0.55;
        self.pad += -y.signum() * (4.0 + 26.0 * over * over) * i.dt as f32 / 1000.0;
        let whole = if self.pad * -y > 0.0 { self.pad as i32 } else { 0 };
        self.pad -= whole as f32;
        whole
    }

    // Every frame

    /// Takes what the hand does and moves everything on. `changed`: something in the model is different from before.
    pub fn step(&mut self, w: &Moment, t: &Type, i: &Input, changed: bool, out: &mut Vec<Intent>) -> Moved {
        let m = w.model;
        if changed {
            self.refresh(m);
        }
        let was = (self.page, self.part, self.sheet.is_some());
        self.upper = match m.setting(Setting::Upper) {
            1..=3 if m.now().state == Playing::Nothing => Above::Scene,
            1 => Above::Cover,
            2 | 3 => Above::Spectrum,
            _ => Above::Scene,
        };
        // what a hand moves goes by the time in which things move, not by the rest before it
        let mut hand = Input { dt: (w.dt * 1000.0 + 0.5) as u32, ..*i };
        self.close_up(m, hand.dt);
        self.arrives(m, hand.dt);
        self.fit(m, t);
        if self.above() != Above::Toy {
            self.touch(m, t, &hand, out);
        }
        if self.lists() {
            hand.pad = self.straight(i.pad);
        }
        self.press_keys(m, t, &hand, out);
        if was != (self.page, self.part, self.sheet.is_some()) && self.page == Page::Settings {
            self.refresh(m);
        }
        self.preview(m);
        self.fit(m, t);
        out.extend(self.gives.take().map(|(list, songs)| Intent::ListAdd(list, songs)));
        let mut moved = Moved { top: false, bottom: self.follow(m, i.dt, w.dt, out) };
        if !matches!(self.above(), Above::Boxes | Above::One) {
            self.crates.hidden();
        }
        match self.above() {
            Above::Boxes => {
                self.crates.push(if self.sheet.is_none() { hand.pad.0 } else { 0.0 }, w);
                let (flips, on) = self.crates.step(w);
                self.flipped += w.dt;
                if flips > 0 && self.flipped > 0.045 {
                    // when they run, some sound for all and softer, or it becomes a hum
                    self.sounds.push((Touch::Flip, if self.flipped < 0.15 { 0.7 } else { 1.0 }));
                    self.flipped = 0.0;
                }
                moved.top |= on;
                self.fit(m, t);
            }
            Above::Scene => {
                let scene = self.theme.scene();
                moved.top |= scene.step(w);
                self.scene_rests = scene.rest();
            }
            // the one record moves while it is drawn
            Above::Answers | Above::One | Above::Wheel => {}
            Above::Drawer if self.furnished(m) => {
                // tabs and the small player are not in the drawer
                let goes = self.take_up(w);
                // the pen that closed the page is still down for a moment, and means nothing here
                self.stale.pen &= i.touch.is_some();
                let free = self.held.is_none() && !self.stale.pen;
                let touch = self.touch_drawer(goes, i.touch.filter(|_| free));
                let mine = Input { touch, ..*i };
                let (on, taken) = self.drawer.step(w, &mine, out);
                let on = on || goes > 0.0;
                moved = Moved { top: on, bottom: moved.bottom | on };
                if let Some((n, with)) = taken {
                    self.take_out(n, with);
                    self.stale = Stale { keys: i.keys.0, pen: i.touch.is_some() };
                }
            }
            Above::Drawer => {}
            Above::Cover => {
                // a cover does not care how loud the song is
                let was = (self.sleeve.face, self.sleeve.fade);
                self.sleeve.step(w);
                moved.top |= was != (self.sleeve.face, self.sleeve.fade);
            }
            Above::Spectrum => moved.top |= self.meter.step(m, w.dt),
            Above::Saver => moved.top |= self.saver.as_mut().is_some_and(|s| s.step(w, i.dt, out)),
            Above::Toy => {
                let on = self.step_out(w, i, out);
                moved = Moved { top: on, bottom: on };
            }
        }
        let goes = self.stuck.step(w, i.dt);
        if self.page == Page::Play {
            moved = Moved { top: moved.top | goes, bottom: moved.bottom | goes };
        }
        // nothing typed, nothing to answer; until the first answer comes the picture stays
        let typed = &self.naming.as_ref().map_or(&self.keyboard, |n| &n.search).text;
        self.answers = !typed.is_empty() && (self.answers || m.rows(Shelf::Found) > 0 || m.typed() == typed);
        moved
    }
    /// While the sheets of the savers and of the sleep timer are open the upper screen shows what they are about.
    fn preview(&mut self, m: &dyn Model) {
        let kind = match self.open_kind() {
            Some(Sheets::Sleep) => Some(saver::Kind::Water),
            // the line that the buttons stand on, before it is taken
            Some(Sheets::Saver) => self.sheet.as_ref().and_then(|s| saver::Kind::of(s.chosen as i32)),
            _ => None,
        };
        let kind = kind.filter(|k| k.ready(m));
        if self.saver.as_ref().map(|s| s.kind()) != kind {
            self.saver = kind.map(Saver::shown);
        }
        if self.held.is_none() {
            self.level = None;
        }
        // Only the timer editor should show an empty, closed clock when the timer is off.
        // A saver preview instead shows exactly what will appear after the idle timeout.
        let off = self.open_kind() == Some(Sheets::Sleep) && m.status().sleep.is_none() && !m.status().after_song;
        if let Some(s) = &mut self.saver {
            s.pour(self.level.or(off.then_some(0)));
        }
    }
    fn open_kind(&self) -> Option<Sheets> {
        self.sheet.as_ref().filter(|s| !s.closing).map(|s| s.kind)
    }
    /// The small pictures of the themes are wanted, now or with the next touch
    pub fn prints(&self) -> bool {
        self.open_kind() == Some(Sheets::Theme) || self.page == Page::Settings && self.part == 0
    }
    /// The pictures of the savers are wanted
    pub fn savers(&self) -> bool {
        self.saver.is_some() || matches!(self.open_kind(), Some(Sheets::Sleep | Sheets::Saver))
    }

    // Things that are out of the drawer

    /// A thing comes into the hand, over the one that is there.
    pub fn take_out(&mut self, number: u8, with: Given) {
        let toy = if self.out.len() >= Tex::DEEP as usize {
            None
        } else if number < 32 {
            toy::toy(number)
        } else {
            self.bookmark
                .take_if(|(page, _)| *page == number && with == Given::Nothing)
                .map(|(_, toy)| toy)
                .or_else(|| (self.pages)(number))
        };
        // the same thing once more while it still goes back: the hand turns round
        let from = self.carry.as_ref().map_or(0.0, |c| c.returns(number));
        self.arrive();
        match toy {
            Some(mut toy) => {
                toy.given(with);
                let carried = self.out.is_empty() && toy.hold(true).is_some() && self.drawer.held(true).is_some();
                self.carry = carried.then(|| Carry::new(from, None));
                self.out.push(Out { number, toy, carried });
            }
            None => match self.out.last_mut() {
                Some(o) => o.toy.given(Given::Nothing),
                None => self.drawer.put(number),
            },
        }
    }
    pub fn lid_shut(&mut self) {
        self.out.iter_mut().for_each(|o| o.toy.lid());
    }
    /// Every page that is open hands in what is not on the card yet.
    pub fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.hand.ignore(0);
        self.drop_it();
        self.dark = false;
        self.no();
        self.sure = 0;
        self.out.iter_mut().for_each(|o| o.toy.hand_in(out));
    }
    pub fn unsaved(&self) -> bool {
        self.out.iter().any(|o| o.toy.unsaved())
    }
    fn step_out(&mut self, w: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let level = self.out.len();
        // the button that opened or closed a page is still down in the next moment, and it is not meant for the page under it
        let old = &mut self.stale;
        *old = Stale { keys: old.keys & i.keys.0, pen: old.pen && i.touch.is_some() };
        let i = Input { keys: Keys(i.keys.0 & !old.keys), touch: i.touch.filter(|_| !old.pen), ..*i };
        let moves = self.carry.is_some();
        let i = &self.set_down(w, i, out);
        let Some(o) = self.out.last_mut() else { return false };
        let ready = has_pictures(w.model, &*o.toy);
        let mut on = moves;
        let mut i = *i;
        if ready && !moves && o.number < 32 {
            let (unfolds, mine) = self.leaflet.step(o.number, &*o.toy, w, &i, out);
            on |= unfolds;
            i.touch = i.touch.filter(|_| !mine);
        }
        let i = &i;
        on |= ready && o.toy.step(w, i, out);
        // one can always leave, also when pictures are missing on the card, and while the thing is being set down
        if o.toy.back()
            || moves && i.keys.has(Keys::B)
            || !ready && self.hand.keys.down.has(Keys::B) && i.keys.has(Keys::B)
        {
            self.leaflet.put_away();
            self.stale = Stale { pen: self.stale.pen || i.touch.is_some(), ..Stale::ALL };
            // a film that is wound back would be heard from the closed drawer
            out.push(Intent::Hush);
            // a toy has nothing to write: there this is the lid of the console, and what was open falls shut in one picture
            if !o.carried {
                o.toy.lid();
                o.toy.hand_in(out);
            }
            o.toy.leave(out);
            if let Some(next) = o.toy.bookmark() {
                self.bookmark = Some((o.number, next));
            }
            let answer = o.toy.answer();
            if o.number == toy::PICTURES && self.home.is_some_and(|(at, _)| at + 1 == level) {
                if let (Some((album, id)), Given::File(path)) = (self.jacket.take(), &answer) {
                    out.push(Intent::Jacket(album, id, Some(path.clone())));
                }
            }
            let Some(mut o) = self.out.pop() else { return true };
            if let Some(below) = self.out.last_mut() {
                below.toy.given(answer);
            } else {
                self.drawer.put(o.number);
                if o.carried && ready && self.home.is_none() {
                    self.drawer.lend(true);
                    self.drawer.knock(w, i, out, false);
                    let from = self.carry.take().map_or(1.0, |c| c.t);
                    self.carry = Some(Carry::new(from, Some(o)));
                    return true;
                }
                self.arrive();
            }
            uploads(&mut *o.toy, level - 1, &mut self.late);
            if let Some((_, page)) = self.home.take_if(|h| h.0 == self.out.len()) {
                self.go(w.model, page);
            }
            return true;
        }
        match o.toy.wants() {
            Some(Want::Songs) => {
                self.asked = Some(Vec::new());
                self.go(w.model, Page::Shelf);
            }
            Some(Want::Picture) => self.take_out(toy::PICTURES, Given::Choose),
            Some(Want::Page(number, with)) => self.take_out(number, with),
            None => return on,
        }
        self.stale = Stale::ALL;
        true
    }
    /// The one that is seen: the uppermost whose pictures are there. `None`: the drawer
    pub fn seen_out(&self, m: &dyn Model) -> Option<usize> {
        self.out.iter().rposition(|o| has_pictures(m, &*o.toy))
    }
    /// Draws it on one of the screens. False if there is none.
    pub fn paint_out(&mut self, w: &Moment, l: &mut List, t: &mut Type, top: bool) -> bool {
        let Some(level) = self.seen_out(w.model) else { return false };
        let toy = &mut self.out[level].toy;
        if top {
            toy.top(w, l, t);
        } else {
            toy.bottom(w, l, t);
        }
        l.raise(level as u16);
        if !top && self.out[level].number < 32 {
            self.leaflet.draw(l, t);
        }
        true
    }
    /// After both screens were drawn: what the things have changed in their pictures. `settled`: no older picture is seen any
    /// more.
    pub fn uploads(&mut self, m: &dyn Model, settled: bool, to: &mut Vec<Upload>) {
        if settled {
            to.append(&mut self.late);
        }
        let history = self.above() == Above::Spectrum && m.setting(Setting::Upper) == 3;
        self.meter.history.upload(self.theme.group(), history, settled, to);
        self.drawer.uploads(to);
        self.stuck.uploads(m, to);
        let graphics = m.graphics().filter(|_| self.page == Page::Lyrics && self.above() == Above::Scene);
        self.graphics.uploads(graphics, m.now().ms, settled, to);
        let Some(level) = self.seen_out(m).filter(|_| self.page == Page::Drawer) else { return };
        let before = to.len();
        uploads(&mut *self.out[level].toy, level, to);
        if to.len() > before && !self.late.is_empty() {
            // what the one before had in the same places goes first
            let mut new = to.split_off(before);
            let (same, rest) = self.late.drain(..).partition(|l| new.iter().any(|u| u.tex == l.tex));
            (*to, self.late) = (core::mem::take(to).into_iter().chain::<Vec<_>>(same).collect(), rest);
            to.append(&mut new);
        }
    }
    /// The screens stay on by themselves.
    pub fn awake(&self) -> bool {
        self.page == Page::Drawer && self.out.last().is_some_and(|o| !o.toy.may_dim())
    }
    /// Everything on the lower screen that moves by itself
    fn follow(&mut self, m: &dyn Model, ms: u32, dt: f32, out: &mut Vec<Intent>) -> bool {
        let mut moved = false;
        let song = (m.now().state != Playing::Nothing).then_some(m.now().id);
        let rolls = song == self.playing && m.setting(Setting::Motion) != 0;
        self.title = if rolls { self.title + dt } else { 0.0 };
        self.playing = song;
        if self.page == Page::Lyrics {
            self.apart = self.apart.saturating_add(ms);
            if let Some(line) = Self::sung(m).filter(|_| self.apart >= FOLLOW && self.held.is_none()) {
                let row = self.wrapped.partition_point(|w| (w.0 as usize) < line);
                self.song.centre(row as u32);
            }
        }
        moved |= self.tone.step(m, ms);
        moved |= self.page == Page::Wheel && self.wheel_goes_on(ms, dt);
        if self.sure > 0 {
            self.sure = self.sure.saturating_sub(ms);
            moved |= self.sure == 0;
        }
        if self.told > 0 {
            self.told = self.told.saturating_sub(ms);
            moved |= self.told == 0;
        }
        if let Some((to, wait)) = &mut self.sought {
            if wait.over(m, ms) || m.now().ms.abs_diff(*to) < 1500 {
                self.sought = None;
            }
        }
        // down quickly, up a little slower
        let held = self.held.filter(|h| h.inside && (h.anchor.is_none() || h.thing == Thing::Letters));
        let down = held
            .map(|h| h.thing)
            .or(self.key_down(m))
            .filter(|t| !matches!(t, Thing::List | Thing::Wheel | Thing::Nothing));
        moved |= down != self.down;
        self.down = down;
        if down.is_some() && self.press[0].0 != down {
            self.press[1] = self.press[0];
            self.press[0] = (down, 0.0);
        }
        let (to, seconds) = if down.is_some() { (1.0, 0.05) } else { (0.0, 0.1) };
        moved |= kit::toward(&mut self.press[0].1, to, dt, seconds);
        moved |= kit::toward(&mut self.press[1].1, 0.0, dt, 0.1);
        let on_strip = self.held.is_some_and(|h| h.thing == Thing::Letters);
        moved |= kit::toward(&mut self.letter.2, on_strip as u8 as f32, dt, 0.1);
        if let Some(s) = &mut self.sheet {
            s.since += dt;
            // where nothing moves by itself it is there at once
            let dt = if m.setting(Setting::Motion) == 0 { 1.0 } else { dt };
            moved |= kit::toward(&mut s.t, !s.closing as u8 as f32, dt, 0.15);
            moved |= match self.held {
                // it goes with the finger
                Some(h) if h.thing == Thing::Sheet && h.anchor.is_some() => false,
                _ => s.leaf.step(dt),
            };
            if s.closing && s.t == 0.0 {
                self.sheet = None;
            }
        }
        let roll = *self.roll();
        if let Some(c) = &mut self.carried {
            moved |= kit::toward(&mut c.gap, c.to as f32, dt, 0.07) | c.down.is_some();
            if let Some(wait) = &mut c.down {
                let there = !kit::toward(&mut c.y, roll.y(c.to), dt, 0.1 / roll.row);
                if wait.over(m, ms) && (there || wait.ms > 200) {
                    self.carried = None;
                }
            }
        }
        moved |= self.swiped_goes(m, ms, dt, out);
        moved |= kit::toward(&mut self.closing.1, 0.0, dt, 0.12);
        if self.rolls() {
            moved |= self.roll_mut().step(dt);
        }
        moved
    }
    /// A button of the console that holds down something on the glass
    fn key_down(&self, m: &dyn Model) -> Option<Thing> {
        let k = self.hand.keys.held;
        if self.page == Page::Wheel && self.sheet.is_none() {
            return k.has(Keys::A).then_some(Thing::Ring(wheel::MIDDLE));
        }
        if self.page != Page::Play || self.sheet.is_some() {
            return None;
        }
        self.duty_down(m)
    }
    /// Milliseconds until something here changes by itself while all lies still
    pub fn rest(&self) -> u32 {
        let some = |ms: u32| if ms == 0 { u32::MAX } else { ms };
        let toy = self.out.last().map_or(u32::MAX, |o| o.toy.rest());
        let title = if self.above() == Above::Scene { self.scene_rests } else { u32::MAX };
        // a page writes what is new some seconds after the last touch, also when nothing plays and nothing moves
        let owes = if self.unsaved() { 500 } else { u32::MAX };
        some(self.sure)
            .min(some(self.told))
            .min(some(self.asks_for()))
            .min(some(self.tone.told()))
            .min(some(self.wheel.shown()))
            .min(toy)
            .min(if self.page == Page::Play { self.stuck.rest() } else { u32::MAX })
            .min(title)
            .min(owes)
    }
    /// The sounds of this frame as wishes. No two are quite the same.
    pub fn speak(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        let on = m.setting(Setting::Clicks) > 0;
        for (touch, loud) in core::mem::take(&mut self.sounds) {
            if let Some(id) = self.theme.sound(touch).filter(|_| on) {
                let (loud, speed) = (loud * self.rng.range(0.8, 1.0), self.rng.range(0.97, 1.03));
                out.push(Intent::Sound(id, loud, 0.0, speed));
            }
        }
    }
    /// What the hand and the lists look like, for things that change at once and not by moving
    pub fn print(&self, p: &mut Print) {
        p.n(self.page as u32).n(self.part as u32).n(self.typing as u32 | (self.buttons as u32) << 1);
        p.n(self.sheet.as_ref().map_or(99, |s| s.kind as u32 | (s.chosen as u32) << 8));
        p.n(self.sheet.as_ref().map_or(0, |s| (s.leaf.at * 300.0) as i32 as u32));
        p.n((self.sure > 0) as u32 | ((self.told > 0) as u32) << 1 | (self.editing as u32) << 2);
        p.n(self.picking as u32 | ((self.destination.is_some() as u32) << 1));
        p.n(self.asked.as_ref().map_or(0, |a| 1 + a.len() as u32))
            .n((self.asks_for() > 0) as u32)
            .n(self.grab.map_or(u32::MAX, |g| (g * at::LINE.w) as u32));
        p.n(self.tone.band as u32 | (self.tone.tells() as u32) << 8 | (self.tone.last as u32) << 16);
        p.n(self.letter.0 as u32).n(self.letter.1 as u32).n(self.level.map_or(u32::MAX, u32::from));
        p.n(self.keyboard.look());
        p.s(&self.keyboard.text);
        p.n(self.dial.map_or(0, |d| 1 + d.letter.map_or(0, |l| l + 1) + 16 * d.group));
        p.n(self.roll().chosen).n(self.roll().top() as i32 as u32);
        if self.page == Page::Play {
            p.n(self.play_wheel() as u32);
            if self.play_wheel() {
                p.n(self.wheel.scrub.and_then(|(_, ms)| ms).unwrap_or(u32::MAX));
            }
        }
        if self.page == Page::Wheel || self.play_wheel() {
            p.n((self.wheel.angle * 24.0) as i32 as u32).n(self.wheel.seeks.is_some() as u32);
        }
        // the songs below belong to the record that is up
        p.n(self.crates.front());
        p.n(self.swiped.map_or(0, |s| s.dx as i32 as u32)).n(self.carried.map_or(0, |c| c.y as i32 as u32));
    }
}
impl Screens {
    /// The drawer can be opened.
    pub(crate) fn furnished(&self, m: &dyn Model) -> bool {
        m.remembers() && m.ready(self.drawer.group())
    }
}
fn has_pictures(m: &dyn Model, toy: &dyn Toy) -> bool {
    m.remembers() && m.ready(toy.group()) && toy.also().iter().all(|&g| m.ready(g))
}
/// New contents of the pictures of a thing that lies over `level` others
fn uploads(toy: &mut dyn Toy, level: usize, to: &mut Vec<Upload>) {
    let before = to.len();
    toy.uploads(to);
    to[before..].iter_mut().for_each(|u| u.tex = u.tex.raised(level as u16));
}
/// Both buttons above a list as one, for `비우기`
pub fn both_buttons(p: &Places) -> Rect {
    let (a, b) = (p.all, p.mix);
    let x = a.x.min(b.x);
    Rect::new(x, a.y.min(b.y), (a.x + a.w).max(b.x + b.w) - x, a.h.max(b.h))
}
fn line_at(x: f32) -> f32 {
    ((x - at::LINE.x) / at::LINE.w).clamp(0.0, 1.0)
}
/// The stick does not rest exactly at 0. Slow at first, for small ways.
fn stick(v: f32) -> f32 {
    let over = (v.abs() - 0.2).max(0.0) / 0.8;
    over * over * v.signum()
}
