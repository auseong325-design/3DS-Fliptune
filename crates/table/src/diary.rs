// SPDX-License-Identifier: GPL-3.0-only
//! The whole exercise book above, one half at a time under the hand.
use crate::{
    art,
    kit::{self, Choice, Did, Hand, Keys, Noise, Pen, Picked, Press, Sheet, Sound},
    made,
    paint::{
        self,
        canvas::Canvas,
        easel::{Easel, Nib},
        files,
        tools::{self, Order, Tool, Tools},
    },
    work::{self, Asked, Keeper},
    writer::Writer,
};
use alloc::{boxed::Box, format, string::String, vec, vec::Vec};
use ft_base::{Date, Error, Res};
use ft_draw::{Blend, Font, List, Rect, Rgba, Tex, Type, Upload};
use ft_drawer::store::{Kind, Note, Place};
use ft_view::{
    input::Phase,
    scene::Moment,
    toy::{Given, Toy, Want},
    Input, Intent,
};
mod book;
mod card;
mod cover;
mod days;
mod print;
mod seal;
use card::{Leaf, Opened, Print};
const W: usize = 232;
const H: usize = 128;
/// Bytes, and rows on a page
const LIMIT: usize = 400;
const ROWS: usize = 6;
const TRAY: &[Tool] = &[Tool::Crayon, Tool::Pencil, Tool::Eraser, Tool::Words, Tool::Stamp, Tool::Marker, Tool::Pastel];
pub fn new() -> Box<dyn Toy> {
    Box::new(Diary::new())
}
#[derive(Clone, Copy, PartialEq)]
enum Side {
    /// The book is shut.
    Cover,
    /// The same, and somebody writes the name on it.
    Name,
    Picture,
    Text,
    Keys,
    Stamp,
}
#[derive(Clone, Copy, PartialEq)]
enum Menu {
    Main,
    Weather,
    Stamp,
    Photo,
    Trash,
}
enum Turn {
    New(Date),
    File(String),
    Older,
    Newer,
    Trash,
}
/// How far a leaf goes over before the page is there that it leads to
const WAITS: f32 = 0.42;
/// A leaf that is being turned
struct Leafing {
    /// 0 to 1. Just before the middle it waits for the page that comes.
    t: f32,
    ahead: bool,
    /// The page is there, or there is none and the leaf falls back.
    came: Option<bool>,
}
struct Diary {
    hand: Hand,
    noise: Noise,
    rustle: paint::noise::Rustle,
    tools: Tools,
    nib: Nib,
    line: bool,
    press: Press<usize>,
    /// Where the erasers lie: a language with long words moves them
    row: [Rect; 4],
    tray: kit::Tray,
    side: Side,
    menu: Option<(Menu, Sheet)>,
    keep: Keeper,
    /// The page before this one, as long as it is on its way to the card. It gets there after the new one has been read: the hand
    /// does not wait for a picture that is being packed.
    last: Option<Keeper>,
    /// It is the page that still lies there, and the one it leads to is being looked for.
    parting: bool,
    leaf: Option<Leaf>,
    writer: Writer,
    print: Print,
    turn: Option<Turn>,
    loading: Option<Asked<Res<Opened>>>,
    photo: Option<Asked<Res<files::Dots>>>,
    sticking: Option<book::Sticking>,
    place: Option<usize>,
    want: Option<Want>,
    given: Option<Given>,
    stamp: usize,
    ring: f32,
    rubber: Vec<u8>,
    /// Where the stamp is held over the paper, and how far it is on its way down and up again
    at: (f32, f32),
    fall: Option<f32>,
    /// How far the cover is open, the book has gone from the picture to the writing, the panel for the name has come up
    open: f32,
    slide: f32,
    name: f32,
    leafing: Option<Leafing>,
    /// 0: crayons lie about on the picture; 1: they have rolled away.
    loose: f32,
    /// Whose book it is
    owner: Writer,
    calendar: Option<Date>,
    marks: u32,
    marking: Option<days::Marks>,
    /// Rows that the text may have, and its changes when that was last looked at
    most: (usize, u32),
    /// Seconds that something is being read
    waited: f32,
    /// Pictures for which saving has waited for `print`
    setting: u8,
    seed: u32,
    date: Date,
    first: bool,
    fresh: bool,
    error: Option<Error>,
    drops: Vec<Upload>,
}
impl Diary {
    fn new() -> Self {
        let mut tools = Tools::new(TRAY).with_notes();
        tools.color = tools::CRAYONS[19];
        Self {
            hand: Hand::default(),
            noise: Noise::default(),
            rustle: Default::default(),
            tools,
            nib: Nib::default(),
            line: false,
            press: Press::default(),
            row: BUTTONS,
            tray: kit::Tray::default(),
            side: Side::Picture,
            menu: None,
            keep: Keeper::new(Kind::Diary, "png"),
            last: None,
            parting: false,
            leaf: None,
            writer: Writer::new(0, LIMIT),
            print: Print::default(),
            turn: None,
            loading: None,
            photo: None,
            sticking: None,
            place: None,
            want: None,
            given: None,
            stamp: 0,
            ring: 1.,
            rubber: Vec::new(),
            at: (232., 142.),
            fall: None,
            open: 0.,
            slide: 0.,
            name: 0.,
            leafing: None,
            loose: 0.,
            owner: Writer::new(0, 36),
            calendar: None,
            marks: 0,
            marking: None,
            most: (ROWS, 0),
            waited: 0.,
            setting: 0,
            seed: 1,
            date: Date::default(),
            first: true,
            fresh: true,
            error: None,
            drops: Vec::new(),
        }
    }
    fn arrive(&mut self, o: Opened, m: &Moment) {
        self.release();
        self.keep = if let Some(n) = o.note {
            Keeper::of(n)
        } else {
            let mut k = Keeper::new(Kind::Diary, "png");
            k.note.date = o.date;
            k
        };
        self.parting = false;
        self.ring = 1.;
        self.date = self.keep.note.date;
        self.leaf = Some(o.leaf);
        self.writer = Writer::new(kit::tongue(m), LIMIT);
        self.writer.editor.set(&o.text);
        self.most = (0, self.writer.editor.changes());
        self.loose = if self.is_blank() { 0. } else { 1. };
        self.show(Side::Picture);
        self.error = None;
        if let Some(l) = &mut self.leafing {
            l.came = Some(true)
        }
        self.print = Print::default();
    }
    /// Nothing came of it: the page that lies there is the one it was.
    fn stays(&mut self) {
        if core::mem::take(&mut self.parting) {
            if let Some(k) = self.last.take() {
                self.keep = k
            }
        }
    }
    /// The page that is asked for may be the one that is still on its way to the card.
    fn leads_back(&self) -> bool {
        let (Some(k), Some(turn)) = (&self.last, &self.turn) else { return false };
        let (was, here) = (k.note.date.seconds(), self.date.seconds());
        match turn {
            Turn::New(d) => card::same_day(d, &k.note.date),
            Turn::File(path) => k.note.is_at(path),
            Turn::Older => was <= here,
            Turn::Newer => was >= here,
            Turn::Trash => false,
        }
    }
    /// The song of a new page: today's offers the one that plays until something is on the page, another day has none before.
    fn listens(&mut self, m: &Moment) -> bool {
        if self.leaf.is_none() || self.parting || !self.keep.is_new() {
            return false;
        }
        let (now, written) = (m.model.now(), self.keep.unsaved());
        let offers = written || card::same_day(&self.date, &m.model.status().date);
        let song = &mut self.keep.note.song;
        if written && !song.title.is_empty() {
            return false;
        }
        let title = if offers && now.len_ms > 0 { now.title } else { "" };
        if song.title == title && (title.is_empty() || song.artist == now.artist) {
            return false;
        }
        *song = if title.is_empty() { Default::default() } else { paint::song_of(m, false) };
        true
    }
    fn is_blank(&self) -> bool {
        self.leaf.as_ref().is_some_and(|l| l.picture.canvas.is_empty() && l.ink.canvas.is_empty())
            && self.writer.editor.is_empty()
    }
    fn shut(&self) -> bool {
        matches!(self.side, Side::Cover | Side::Name)
    }
    /// The other half of the book, with a tool that belongs to it
    fn show(&mut self, side: Side) {
        self.side = side;
        let words = matches!(self.tools.tool, Tool::Words | Tool::Stamp);
        match side {
            Side::Picture if words => self.tools.take(Tool::Crayon),
            Side::Text | Side::Keys => self.tools.take(Tool::Words),
            Side::Stamp => self.tools.take(Tool::Stamp),
            _ => {}
        }
        self.press.forget();
    }
    /// Another page: the leaf goes over while it is looked for.
    fn go(&mut self, turn: Turn) {
        let ahead = match &turn {
            Turn::Older => Some(false),
            Turn::Newer => Some(true),
            Turn::New(d) => {
                (d.seconds() / 86400 != self.date.seconds() / 86400).then(|| d.seconds() > self.date.seconds())
            }
            _ => None,
        };
        if matches!(turn, Turn::New(_)) && ahead.is_none() {
            return;
        }
        if let Some(ahead) = ahead.filter(|_| self.leaf.is_some()) {
            self.leafing = Some(Leafing { t: 0., ahead, came: None });
        }
        self.turn = Some(turn);
    }
    /// How high the stamp is held: 1, and 0 when it is on the paper
    fn lifted(&self) -> f32 {
        self.fall.map_or(1., |t| (t * 2. - 1.).abs())
    }
    /// The photograph goes on. `all`: nobody waits for another picture.
    fn sticks(&mut self, all: bool) -> bool {
        let (Some(s), Some(l)) = (&mut self.sticking, &mut self.leaf) else { return false };
        while s.step(&mut l.picture.canvas) {
            if !all {
                return true;
            }
        }
        self.sticking = None;
        self.keep.touched();
        true
    }
    fn release(&mut self) {
        self.sticking = None;
        if let Some(mut l) = self.leaf.take() {
            l.picture.leave(&mut self.drops);
            l.ink.leave(&mut self.drops);
        }
    }
    fn save(&mut self, dt: u32, out: &mut Vec<Intent>) -> bool {
        let Some(leaf) = &self.leaf else { return false };
        if leaf.picture.canvas.is_busy() || leaf.ink.canvas.is_busy() {
            return false;
        }
        if self.turn.is_some() {
            self.keep.now()
        }
        let mut copy = None;
        if self.keep.is_due(dt) {
            // the flat picture is still being set, a row for each picture of the screen; where nothing is drawn nobody waits
            if dt > 0 && !self.print.whole() && self.setting < 40 {
                self.setting += 1;
                return true;
            }
            self.setting = 0;
            if self.writer.editor.is_empty()
                && self.keep.note.weather == 0
                && leaf.picture.canvas.is_empty()
                && leaf.ink.canvas.is_empty()
            {
                self.keep.blank()
            }
            if self.keep.is_dirty() {
                match leaf.snapshot(&self.print) {
                    Ok(c) => copy = Some(c),
                    Err(e) => {
                        let changed = self.error != Some(e);
                        self.error = Some(e);
                        self.turn = None;
                        self.keep.stay();
                        return changed;
                    }
                }
            }
        }
        let text = || Some(self.writer.editor.text().as_bytes().to_vec());
        if self.last.is_none() && matches!(self.turn, Some(Turn::New(_) | Turn::File(_) | Turn::Older | Turn::Newer)) {
            // another page is asked for: `change` puts this one aside and has it saved when that is there
            if let Some(c) = copy {
                self.keep.hold(Box::new(c), text());
            }
            return false;
        }
        self.keep.step(dt, out, || (Box::new(copy.expect("due before step")), text()))
    }
    /// The page before this one: true when it has become known that it could not be saved.
    fn follow(&mut self, out: &mut Vec<Intent>) -> bool {
        let Some(k) = &mut self.last else { return false };
        let news = k.follow(out);
        if !k.unsaved() && !self.parting {
            self.last = None
        }
        news
    }
    /// Something is not on the card, and trying it did not work.
    fn unkept(&self) -> bool {
        self.keep.failed().is_some() || self.last.as_ref().is_some_and(|k| k.failed().is_some())
    }
    fn change(&mut self, m: &Moment, out: &mut Vec<Intent>) -> bool {
        if let Some(g) = self.given.take() {
            match (g, self.place) {
                (Given::File(path), Some(n)) => {
                    self.photo = Some(files::filling(out, path, if n == 0 { (W, H) } else { (100, 75) }));
                }
                (Given::File(path), None) => self.turn = Some(Turn::File(path)),
                (Given::Day(d), _) => self.turn = Some(Turn::New(d)),
                (Given::Text(s), _) if self.leaf.is_some() => {
                    if self.writer.editor.insert(&s) {
                        self.keep.touched()
                    }
                }
                _ => self.place = None,
            }
        }
        if let Some(a) = &self.photo {
            if let Some(result) = answer(a) {
                self.photo = None;
                let place = self.place.take().unwrap_or(0);
                match result {
                    Ok(dots) => {
                        if let Some(l) = &mut self.leaf {
                            self.sticking = book::Sticking::begin(&mut l.picture.canvas, dots, place);
                            self.loose = 1.;
                            self.show(Side::Picture);
                        }
                    }
                    Err(e) => self.error = Some(e),
                }
                return true;
            }
        }
        if let Some(a) = &self.loading {
            if let Some(result) = answer(a) {
                self.loading = None;
                match result {
                    Ok(o) => {
                        self.arrive(o, m);
                        return true;
                    }
                    Err(Error::Missing) if self.leafing.is_some() => {
                        if let Some(l) = &mut self.leafing {
                            l.came = Some(false);
                            // before the first page comes the cover
                            if !l.ahead {
                                self.show(Side::Cover)
                            }
                        }
                    }
                    Err(e) => {
                        self.error = Some(e);
                        if let Some(l) = &mut self.leafing {
                            l.came = Some(false)
                        }
                    }
                }
                self.stays();
                return true;
            }
        }
        if self.turn.is_none() {
            return false;
        }
        let back = self.leads_back();
        if self.keep.failed().is_some() || back && self.unkept() {
            self.turn = None;
            self.leafing = None;
            return true;
        }
        let trash = matches!(self.turn, Some(Turn::Trash));
        if back || self.keep.is_dirty() || self.keep.unsaved() && (trash || self.last.is_some()) {
            return false;
        }
        let Some(turn) = self.turn.take() else { return false };
        if matches!(turn, Turn::Trash) {
            if !self.keep.is_new() {
                self.keep.throw(out)
            }
            self.keep.leave();
        } else {
            let path = (!self.keep.is_new()).then(|| self.keep.note.path());
            self.loading = Some(card::open(out, turn, (path, self.date), m.model.status().date));
            if self.keep.unsaved() {
                let seen = Keeper::of(self.keep.note.clone());
                self.last = Some(core::mem::replace(&mut self.keep, seen));
                self.parting = true;
            }
        }
        true
    }
    fn menu(&mut self, m: &Moment, which: Menu) {
        let p = m.model.words();
        let c = Choice::new;
        let choices = match which {
            Menu::Main => vec![
                c(if self.side == Side::Picture { p.tr("글쓰기", "Write") } else { p.tr("그림", "Drawing") }),
                c(p.tr("날씨", "Weather")),
                // tr: a teacher's rubber stamp on the page
                c(p.tr("도장", "Stamp")),
                // tr: a photo goes into the picture of the diary
                c(p.tr("사진 붙이기", "Add a photo")),
                // tr: of the diary
                c(p.tr("이전 장", "Previous page")),
                c(p.tr("다음 장", "Next page")),
                // tr: opens the calendar
                c(p.tr("다른 날", "Another day")),
                c(p.tr("버리기", "Throw away")).off(self.keep.note.place == Place::Dsi),
            ],
            Menu::Weather => [
                // tr: the five weathers a pupil's diary prints for ringing
                p.tr("맑음", "Sunny"),
                p.tr("흐림", "Cloudy"),
                p.tr("비", "Rain"),
                p.tr("눈", "Snow"),
                p.tr("바람", "Wind"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, s)| c(s).on(i + 1 == self.keep.note.weather as usize))
            .collect(),
            Menu::Stamp => book::names(p).into_iter().map(c).collect(),
            // tr(Fill): the photo fills the whole picture
            Menu::Photo => vec![c(p.tr("가득", "Fill")), c(p.tr("왼쪽", "Left")), c(p.tr("오른쪽", "Right"))],
            Menu::Trash => vec![c(p.tr("취소", "Cancel")), c(p.tr("버리기", "Throw away"))],
        };
        self.menu = Some((which, Sheet::new(tools::NOTES, choices).by_buttons()));
    }
    fn picked(&mut self, m: &Moment, menu: Menu, i: usize, out: &mut Vec<Intent>) {
        self.menu = None;
        match menu {
            Menu::Main => match i {
                0 => self.switch(),
                1 => self.menu(m, Menu::Weather),
                2 => self.menu(m, Menu::Stamp),
                3 => self.menu(m, Menu::Photo),
                4 => self.go(Turn::Older),
                5 => self.go(Turn::Newer),
                6 => self.open_calendar(out),
                _ => self.menu(m, Menu::Trash),
            },
            Menu::Trash => {
                if i == 1 {
                    self.turn = Some(Turn::Trash)
                }
            }
            Menu::Weather => {
                self.ring = 0.;
                let w = &mut self.keep.note.weather;
                *w = if *w == i as u8 + 1 { 0 } else { i as u8 + 1 };
                self.keep.touched()
            }
            Menu::Photo => {
                self.place = Some(i);
                self.want = Some(Want::Picture)
            }
            Menu::Stamp => {
                self.stamp = i;
                self.rubber.clear();
                self.fall = None;
                self.show(Side::Stamp)
            }
        }
    }
    fn switch(&mut self) {
        self.show(if self.side == Side::Picture { Side::Text } else { Side::Picture })
    }
    /// The half that lies under the hand
    fn easel(&mut self) -> Option<&mut Easel> {
        let text = self.side != Side::Picture;
        self.leaf.as_mut().map(|l| if text { &mut l.ink } else { &mut l.picture })
    }
    fn stroke(&mut self, end: bool) -> bool {
        let f = self.hand.finger;
        let text = self.side != Side::Picture;
        let Some(l) = &mut self.leaf else { return false };
        let e = if text { &mut l.ink } else { &mut l.picture };
        if !self.line {
            if end || f.phase != Phase::Down || !e.below().has(f.at.0, f.at.1) || self.tools.has(f.at) {
                return false;
            }
            self.line = true;
            self.nib.begin(f.at);
            self.rustle.begin();
            return true;
        }
        let mut changed = false;
        let mut mark = |pt, first| {
            let (x, y) = e.on(pt);
            let (x, y) = ((x * 16.) as i32, (y * 16.) as i32);
            if first {
                e.canvas.stroke(&self.tools.pen(), x, y);
            } else {
                e.canvas.stroke_to(x, y);
            }
            changed = true;
        };
        if end || matches!(f.phase, Phase::None | Phase::Up) {
            self.nib.end(mark);
            e.canvas.stroke_ends();
            self.line = false;
        } else {
            self.nib.go(f.at, &mut mark);
            self.nib.rests(mark);
        }
        if changed {
            self.keep.touched()
        }
        changed
    }
    fn work(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = false;
        let zoom = self.easel().map_or(1, |e| e.zoom());
        if !self.tools.crayons.open && zoom == 1 {
            let f = self.hand.finger;
            let side = self.side;
            let right = m.model.words().tongue.from_right();
            let did = self.press.step(&f, |at| spot(side, right, at));
            if let Did::Tap(n) = did {
                self.noise.make(m, i, out, if n == OTHER { Sound::Paper } else { Sound::Pencil });
                match n {
                    DAY => self.open_calendar(out),
                    OTHER => self.switch(),
                    _ => self.picked(m, Menu::Weather, n, out),
                }
                return true;
            }
            if self.press.held().is_some() {
                return self.press.moves(m.dt) | (did != Did::Nothing);
            }
        }
        let was = self.tools.crayons.open;
        let (order, moved) = self.tools.step(m, &self.hand);
        draw |= moved;
        if was || self.tools.crayons.open {
            return draw;
        }
        if core::mem::take(&mut self.tools.back) {
            self.keep.leave();
            return true;
        }
        if let Some(order) = order {
            self.ordered(m, i, out, order);
            return true;
        }
        let f = self.hand.finger;
        if self.side == Side::Stamp {
            return draw | self.stamping(m, i, out);
        }
        if self.tools.tool == Tool::Words {
            let before = (self.writer.editor.at(), self.writer.editor.marked());
            draw |= self.writer.cross(&self.hand, false);
            if f.from.1 < 200. {
                draw |= self.writer.writing.touch(&mut self.writer.editor, &f, i.now);
                // the pen has gone to a square: the keys come for it
                if f.phase == Phase::Up && f.far < 6. && self.writer.writing.at.inset(8.).has(f.at.0, f.at.1) {
                    self.show(Side::Keys);
                    self.noise.make(m, i, out, Sound::Paper);
                }
            }
            return draw | (before != (self.writer.editor.at(), self.writer.editor.marked()));
        }
        let changed = self.stroke(false);
        if changed {
            let far = if self.side == Side::Picture { 4. } else { 3. };
            self.rustle.go(m, i, out, self.tools.tool, f.at.0, far)
        }
        draw | changed
    }
    fn ordered(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>, order: Order) {
        match order {
            Order::Notes => {
                self.menu(m, Menu::Main);
                self.noise.make(m, i, out, Sound::Clip);
            }
            Order::Took(t) | Order::Again(t) => {
                self.rustle.takes(m, i, out, t, self.hand.finger.at.0);
                match t {
                    Tool::Words => self.show(Side::Text),
                    Tool::Stamp => self.menu(m, Menu::Stamp),
                    _ => {
                        if self.side == Side::Stamp {
                            self.side = Side::Text
                        }
                        if matches!(order, Order::Again(_)) {
                            self.tools.show_width(3.)
                        }
                    }
                }
            }
            Order::Undo | Order::Redo => {
                let undo = order == Order::Undo;
                let words = self.side != Side::Picture && self.tools.tool == Tool::Words;
                let e = &mut self.writer.editor;
                let mut text = || if undo { e.undo() } else { e.redo() };
                let done = words && text();
                let done = done || {
                    let Some(l) = &mut self.leaf else { return };
                    let c = if self.side == Side::Picture { &mut l.picture.canvas } else { &mut l.ink.canvas };
                    if undo {
                        c.undo()
                    } else {
                        c.redo()
                    }
                };
                if done || self.side != Side::Picture && !words && text() {
                    self.keep.touched()
                }
            }
            Order::Changed => {}
            Order::Zoom | Order::Look(..) | Order::Dip(_) => {
                let mut dip = None;
                let Some(e) = self.easel() else { return };
                match order {
                    Order::Zoom => e.nearer((160., 100.)),
                    Order::Look(at, down) => {
                        if !e.look(at) && down {
                            e.nearer(at)
                        }
                    }
                    Order::Dip(at) => {
                        let (x, y) = e.on(at);
                        dip = e.canvas.colour(x as i32, y as i32);
                    }
                    _ => {}
                }
                if let Some(c) = dip {
                    self.tools.color = c
                }
            }
        }
    }
    /// The stamp is over the paper: the pen or the cross shows it where, then it comes down.
    fn stamping(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        if let Some(t) = &mut self.fall {
            let was = *t;
            *t += m.dt / 0.26;
            let (down, over) = (was < 0.5 && *t >= 0.5, *t >= 1.);
            if down {
                self.impress();
                self.noise.make(m, i, out, Sound::Stamp);
            }
            if over {
                self.fall = None;
                self.show(Side::Text);
            }
            return true;
        }
        let f = self.hand.finger;
        let was = self.at;
        let mut press = self.hand.keys.down.has(Keys::A);
        if f.phase != Phase::None && f.from.1 < 200. {
            self.at = f.at;
            press |= f.phase == Phase::Up && f.at.1 < 200.;
        }
        let step = 8.;
        for (k, x, y) in
            [(Keys::LEFT, -step, 0.), (Keys::RIGHT, step, 0.), (Keys::UP, 0., -step), (Keys::DOWN, 0., step)]
        {
            if self.hand.keys.again.has(k) {
                self.at = (self.at.0 + x, self.at.1 + y)
            }
        }
        let half = seal::SIDE as f32 / 2.;
        self.at = (self.at.0.clamp(32. + half, 288. - half), self.at.1.clamp(4. + half, 194. - half));
        if press && !self.rubber.is_empty() {
            self.fall = Some(0.)
        }
        press || was != self.at
    }
}
/// What can be touched beside the sheet: the day, the weather, and the edge of the other half
fn spot(side: Side, right: bool, (x, y): (f32, f32)) -> Option<usize> {
    if y >= 196. {
        return None;
    }
    // the weather is ringed from the right where one reads from there
    let along = if right { 320. - x } else { x };
    match side {
        Side::Picture if (4.0..33.0).contains(&y) && (60.0..260.0).contains(&x) => Some(DAY),
        Side::Picture if y >= 166. && (98.0..278.0).contains(&along) => Some(((along - 98.) / 36.) as usize),
        Side::Picture if x >= 290. => Some(OTHER),
        Side::Text if x < 30. => Some(OTHER),
        _ => None,
    }
}
fn answer<T>(a: &Asked<Res<T>>) -> Option<Res<T>> {
    a.take().or_else(|| a.is_over().then(|| a.take().unwrap_or(Err(Error::Missing))))
}
const DAY: usize = 9;
const OTHER: usize = 10;
pub(crate) const ALSO: &[u16] = &[art::TABLE, ft_view::art::CASSETTE, art::PAINT];
const BUTTONS: [Rect; 4] = [
    Rect::new(42., 206., 64., 28.),
    Rect::new(111., 206., 64., 28.),
    Rect::new(181., 206., 64., 28.),
    Rect::new(251., 206., 64., 28.),
];
impl Diary {
    fn impress(&mut self) {
        let Some(l) = &mut self.leaf else { return };
        let c = &mut l.ink.canvas;
        if self.rubber.is_empty() || !c.begin() {
            return;
        }
        let half = seal::SIDE as f32 / 2.;
        let (x, y) = (self.at.0 - 32. - half, self.at.1 - 4. - half);
        c.paste(&seal::print(&self.rubber, &mut self.seed), seal::SIDE, x as i32, y as i32, 1);
        c.end();
        self.keep.touched();
    }
    /// The keys, with two rows of the page above them
    fn typing(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = self.tray.step(m, &self.hand);
        if core::mem::take(&mut self.tray.back) {
            self.show(Side::Text);
            return true;
        }
        let f = self.hand.finger;
        let row = self.row;
        let did = self.press.step(&f, |(x, y)| row.iter().position(|b| b.inset(-2.).has(x, y)));
        match did {
            Did::Down(_) => self.noise.make(m, i, out, Sound::Rubber),
            Did::Tap(0) => self.show(Side::Text),
            Did::Tap(1) => self.show(Side::Picture),
            Did::Tap(2) => _ = self.writer.editor.undo(),
            Did::Tap(_) => self.menu(m, Menu::Main),
            _ => {
                draw |= self.writer.keys(m, i, &self.hand, &mut self.noise, out);
                if f.from.1 < self.writer.board.plate().y {
                    draw |= self.writer.writing.touch(&mut self.writer.editor, &f, i.now);
                }
            }
        }
        draw | self.press.moves(m.dt) | (did != Did::Nothing)
    }
    /// The book is shut. A touch opens it, one on the panel lets the name be written.
    fn front(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let mut draw = self.tray.step(m, &self.hand);
        let k = self.hand.keys.down;
        let back = core::mem::take(&mut self.tray.back);
        let writes = self.side == Side::Name;
        let row = self.row;
        let did = self.press.step(&self.hand.finger, |(x, y)| match row.iter().position(|b| b.inset(-2.).has(x, y)) {
            Some(n @ (0 | 3)) => Some(n),
            _ if writes || y >= 200. => None,
            _ if cover::PANEL.has(x, y) => Some(4),
            _ => Some(5),
        });
        if let Did::Down(0 | 3) = did {
            self.noise.make(m, i, out, Sound::Rubber)
        }
        if writes {
            let e = &mut self.owner.editor;
            let was = e.changes();
            draw |= self.owner.keys(m, i, &self.hand, &mut self.noise, out);
            let e = &mut self.owner.editor;
            // a name has one line
            let enter = e.text().contains('\n');
            if enter {
                let one: String = e.text().chars().filter(|&c| c != '\n').collect();
                e.set(&one);
            }
            draw |= was != e.changes();
            if enter || back || k.has(Keys::B) || did == Did::Tap(0) {
                self.side = Side::Cover;
                out.push(Intent::Keep(crate::page::DIARY, self.owner.editor.text().as_bytes().to_vec()));
                self.noise.make(m, i, out, Sound::Pencil);
                draw = true;
            }
        } else if back || k.has(Keys::B) {
            self.keep.leave();
            draw = true;
        } else if matches!(did, Did::Tap(0 | 4)) || k.has(Keys::X | Keys::Y) {
            self.side = Side::Name;
            draw = true;
        } else if matches!(did, Did::Tap(_)) || k.has(Keys::A | Keys::RIGHT) {
            self.show(Side::Picture);
            self.noise.make(m, i, out, Sound::Paper);
            draw = true;
        }
        draw | self.press.moves(m.dt) | (did != Did::Nothing)
    }
    fn desk(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys.down;
        if let Some((about, s)) = &mut self.menu {
            let which = *about;
            let pick = s.step(m.dt, &self.hand);
            let draw = s.moves() || pick != Picked::Nothing;
            match pick {
                Picked::One(n) => {
                    self.picked(m, which, n, out);
                    self.noise.make(m, i, out, Sound::Pencil)
                }
                Picked::Gone => self.menu = None,
                _ => {}
            }
            return draw;
        }
        if self.shut() {
            return self.front(m, i, out);
        }
        if let Some(d) = self.calendar {
            let draw = self.calendar(d, m, i, out);
            if let Some(Turn::New(d)) = &self.turn {
                let d = *d;
                self.turn = None;
                self.go(Turn::New(d));
            }
            return draw;
        }
        if self.line {
            return self.stroke(false);
        }
        if self.tools.crayons.open || self.fall.is_some() {
            return self.work(m, i, out);
        }
        if k.has(Keys::B) {
            match self.side {
                Side::Keys | Side::Stamp => self.show(Side::Text),
                Side::Text => self.show(Side::Picture),
                _ => self.keep.leave(),
            }
            return true;
        }
        if k.has(Keys::Y) {
            self.menu(m, Menu::Main);
            self.noise.make(m, i, out, Sound::Clip);
            return true;
        }
        if k.has(Keys::X) {
            self.switch();
            self.noise.make(m, i, out, Sound::Paper);
            return true;
        }
        let text = self.side == Side::Text;
        if k.has(Keys::A) && (text || self.side == Side::Picture) {
            self.show(Side::Keys);
            self.noise.make(m, i, out, Sound::Paper);
            return true;
        }
        if self.side == Side::Picture && k.has(Keys::LEFT | Keys::RIGHT) {
            self.go(if k.has(Keys::LEFT) { Turn::Older } else { Turn::Newer });
            self.noise.make(m, i, out, Sound::Paper);
            return true;
        }
        let before = self.writer.editor.changes();
        let draw = if self.side == Side::Keys { self.typing(m, i, out) } else { self.work(m, i, out) };
        let changed = before != self.writer.editor.changes();
        if changed {
            self.keep.touched()
        }
        draw | changed
    }
    /// The page has six rows. What the keys put behind the last one goes away again.
    fn full(&mut self) -> bool {
        let e = &mut self.writer.editor;
        let (most, seen) = self.most;
        if most == 0 {
            // a longer text of another drawer keeps its length
            self.most = (e.rows().max(ROWS), e.changes());
            return false;
        }
        if seen == e.changes() {
            return false;
        }
        if e.rows() > most {
            e.back();
            return true;
        }
        self.most.1 = e.changes();
        false
    }
    /// What goes on by itself: the cover, the book under the hand, a leaf, the crayons
    fn moves(&mut self, m: &Moment) -> bool {
        let shut = self.shut();
        let mut draw = kit::toward(&mut self.ring, 1., m.dt, 0.18);
        if self.leaf.is_some() {
            draw |= kit::toward(&mut self.open, if shut { 0. } else { 1. }, m.dt, 0.55);
        }
        let to = if shut || self.side == Side::Picture { 0. } else { 1. };
        draw |= kit::toward(&mut self.slide, to, m.dt, 0.26);
        draw |= kit::toward(&mut self.name, (self.side == Side::Name) as u8 as f32, m.dt, 0.2);
        if self.line || !self.writer.editor.is_empty() {
            draw |= kit::toward(&mut self.loose, 1., m.dt, 0.45);
        }
        if let Some(l) = &mut self.leafing {
            draw = true;
            // it waits half raised, just before it stands upright
            let to = [WAITS, 0., 1.][l.came.map_or(0, |c| c as usize + 1)];
            let still = !kit::toward(&mut l.t, to, m.dt, 0.5);
            if still && l.came.is_some() {
                self.leafing = None
            } else if still {
                draw = false
            }
        }
        draw |= self.leaf.is_some() && !self.print.whole();
        let reads = self.loading.is_some() || self.photo.is_some() || self.turn.is_some();
        let was = self.waited > 0.6;
        self.waited = if reads { self.waited + m.dt } else { 0. };
        draw | (was != (self.waited > 0.6))
    }
}
impl Toy for Diary {
    fn group(&self) -> u16 {
        art::DIARY
    }
    fn also(&self) -> &'static [u16] {
        ALSO
    }
    fn step(&mut self, m: &Moment, i: &Input, out: &mut Vec<Intent>) -> bool {
        self.hand.step(i);
        let mut draw = core::mem::take(&mut self.fresh);
        if core::mem::take(&mut self.first) {
            self.date = m.model.status().date;
            self.owner = Writer::new(kit::tongue(m), 36);
            self.owner.editor.set(core::str::from_utf8(m.model.kept(crate::page::DIARY)).unwrap_or(""));
            self.turn = Some(Turn::New(self.date));
        }
        if let Some(l) = &mut self.leaf {
            draw |= l.picture.moves(m.dt);
            for c in [&mut l.picture.canvas, &mut l.ink.canvas] {
                if c.is_behind() {
                    c.work();
                    draw = true
                }
            }
        }
        let k = self.hand.keys.down;
        if self.loading.is_some() || self.photo.is_some() {
            if k.has(Keys::B) {
                if let Some(a) = self.loading.take() {
                    a.stop();
                    self.stays();
                    self.leafing = None;
                    if self.leaf.is_none() {
                        self.keep.leave()
                    }
                }
                if let Some(a) = self.photo.take() {
                    a.stop();
                    self.place = None
                }
                draw = true;
            }
        } else if self.sticking.is_some() {
            draw |= self.sticks(false);
        } else if self.error.is_some() && self.leaf.is_none() {
            if k.has(Keys::B) || self.hand.finger.phase == Phase::Up {
                self.keep.leave()
            }
        } else if self.turn.is_none() && !self.keep.is_leaving() && self.leaf.is_some() {
            if i.any() {
                draw |= self.error.take().is_some();
            }
            draw |= self.desk(m, i, out);
        }
        draw |= self.writer.moves(m.dt) | self.owner.moves(m.dt) | self.moves(m) | self.full();
        if let Some(a) = &self.marking {
            if let Some(found) = answer(a) {
                self.marking = None;
                self.marks = found.unwrap_or(0);
                draw = true
            }
        }
        draw |= self.listens(m);
        draw |= self.save(i.dt, out);
        draw |= self.change(m, out);
        if self.loading.is_none() {
            draw |= self.follow(out)
        }
        draw
    }
    fn top(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.above(&mut Pen::new(m, l, t))
    }
    fn bottom(&mut self, m: &Moment, l: &mut List, t: &mut Type) {
        self.below(&mut Pen::new(m, l, t))
    }
    fn given(&mut self, g: Given) {
        self.given = Some(g);
        self.fresh = true
    }
    fn wants(&mut self) -> Option<Want> {
        self.want.take()
    }
    fn hand_in(&mut self, out: &mut Vec<Intent>) {
        self.sticks(true);
        self.stroke(true);
        if self.side == Side::Name {
            out.push(Intent::Keep(crate::page::DIARY, self.owner.editor.text().as_bytes().to_vec()));
        }
        self.follow(out);
        self.keep.now();
        self.save(0, out);
        // also when it was put aside for another page
        self.keep.follow(out);
    }
    fn unsaved(&self) -> bool {
        self.keep.unsaved() || self.last.is_some() || self.line || self.sticking.is_some()
    }
    fn back(&self) -> bool {
        self.keep.is_gone()
    }
    fn leave(&mut self, out: &mut Vec<Intent>) {
        self.follow(out);
        if let Some(a) = self.loading.take() {
            a.stop()
        }
        if let Some(a) = self.photo.take() {
            a.stop()
        }
        self.release();
    }
    fn uploads(&mut self, out: &mut Vec<Upload>) {
        out.append(&mut self.drops);
        if let Some(l) = &mut self.leaf {
            self.fresh |= l.picture.uploads(out) | l.ink.uploads(out)
        }
    }
}
#[cfg(test)]
mod tests;
