// SPDX-License-Identifier: MIT
//! What the owner changes: names, written with the keyboard of the search; the rows of a list; songs that go into it; and what
//! is drawn to the left out of a list. What has to be sure asks in the same place.
use super::*;
use crate::sheets::To;

/// Outside the 200 possible lists, with room for themes that number rows starting at one.
pub const NEW: u32 = u16::MAX as u32;
/// Letters in the name of a list and of a file
const NAME: usize = 60;
const FILE: usize = 255;
/// `저장함` stays so many milliseconds
const TOLD: u32 = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    /// The queue as a new list
    Queue,
    New,
    List(u32),
    /// The file of this song
    Song(u32),
}
/// What a list without a better name is called
fn name_of_day(m: &dyn Model) -> String {
    let mut name = Screens::words(m).day(&m.status().date);
    // from here on it is a name and no word: the test of the room does not look for its end
    if ft_text::marks::ON {
        name.retain(|c| c != ft_text::marks::MARK);
    }
    name
}
/// A name that is being written
#[derive(Clone, Debug)]
pub struct Name {
    pub what: Naming,
    pub from: Page,
    /// The search as it was
    pub search: Keyboard,
    typing: bool,
    editing: bool,
}
/// A row that is drawn out to the left
#[derive(Clone, Copy, Debug)]
pub struct Swiped {
    pub row: u32,
    kind: Kind,
    pub dx: f32,
    pub(super) pull: Pull,
}
#[derive(Clone, Copy, Debug)]
pub(super) enum Pull {
    /// It goes with the finger
    Held,
    Back,
    /// `버릴까요?` stands beside it for so many milliseconds
    Asks(u32),
    Leaves,
    /// Out; waits until the list has changed
    Gone(Wait),
}
impl Swiped {
    pub fn asks(&self) -> bool {
        matches!(self.pull, Pull::Asks(_))
    }
}

impl Screens {
    /// The open list is being changed.
    pub fn edits(&self, m: &dyn Model) -> bool {
        self.editing && self.changeable(m).is_some()
    }
    /// The open list, if the owner can change it
    fn changeable(&self, m: &dyn Model) -> Option<u32> {
        match self.shelf {
            Shelf::List(i) if self.page == Page::Shelf && self.asked.is_none() && m.changes(i) => Some(i),
            _ => None,
        }
    }
    /// The rows have a handle and can be taken out: the queue, and a list that is being changed.
    pub fn moves_rows(&self, m: &dyn Model) -> bool {
        self.page == Page::Queue || self.edits(m)
    }
    pub(super) fn pull_row(&self, m: &dyn Model, row: u32) -> Option<Swiped> {
        let (kind, _) = self.takes_out(m, row)?;
        Some(Swiped { row, kind, dx: 0.0, pull: Pull::Held })
    }
    /// A pending edit or a change of song may have replaced the row under the finger.
    pub(super) fn check_swipe(&mut self, m: &dyn Model) {
        let Some(s) = self.swiped.filter(|s| !matches!(s.pull, Pull::Gone(_))) else { return };
        if self.takes_out(m, s.row).is_none_or(|(kind, _)| kind != s.kind) {
            if self.hand.finger.is_down() {
                self.hand.ignore(0);
            }
            self.drop_it();
            self.swiped = None;
        }
    }
    fn takes_out(&self, m: &dyn Model, row: u32) -> Option<(Kind, Intent)> {
        if self.page == Page::Queue {
            let r = m.row(Shelf::Queue, row)?;
            return (!r.playing).then_some((r.kind, Intent::Remove(row)));
        }
        if self.page != Page::Shelf || self.asked.is_some() {
            return None;
        }
        let rows = self.rows(m);
        let inside = m.row(rows.shelf, row.checked_sub(rows.ups())?)?;
        let intent = match (rows.shelf, inside.kind) {
            (Shelf::List(i), _) if self.editing && m.changes(i) => Intent::ListRemove(i, row),
            (Shelf::Lists, Kind::List(i)) => Intent::ListThrow(i),
            (Shelf::Folder(_), Kind::Song(id)) if m.movable(id).is_some() => Intent::Throw(id),
            _ => return None,
        };
        Some((inside.kind, intent))
    }
    pub(super) fn remove_row(&mut self, m: &dyn Model, row: u32) {
        if self.moves_rows(m) && self.swiped.is_none() && self.carried.is_none() && row == self.roll().chosen {
            if let Some(mut s) = self.pull_row(m, row) {
                s.pull = Pull::Leaves;
                self.swiped = Some(s);
                return;
            }
        }
        self.sound(Touch::Stop);
    }
    /// SELECT on its own still means Play next. A direction while held works on this row instead.
    pub(super) fn row_keys(&mut self, m: &dyn Model, out: &mut Vec<Intent>) -> bool {
        let k = self.hand.keys;
        let list = self.changeable(m);
        if self.page != Page::Queue && list.is_none() {
            self.select_tap = false;
            return false;
        }
        let from = self.roll().chosen;
        if k.up.has(Keys::SELECT) && core::mem::take(&mut self.select_tap) {
            self.push(m, from, out);
        }
        if !k.held.has(Keys::SELECT) {
            return false;
        }
        self.select_tap |= k.down.has(Keys::SELECT);
        let side = if Self::from_right(m) { Keys::RIGHT } else { Keys::LEFT };
        let way = self.way();
        if !k.held.has(side | Keys::UP | Keys::DOWN) {
            return k.down.has(Keys::SELECT);
        }
        self.select_tap = false;
        if self.held.is_some() || self.swiped.is_some() || self.carried.is_some() {
            return true;
        }
        self.editing = list.is_some();
        if k.down.has(side) {
            self.remove_row(m, from);
        } else if way != 0 {
            let mut to = from.saturating_add_signed(way);
            if let Some(now) = m.find(Shelf::Queue, Kind::Song(m.now().id)).filter(|_| list.is_none()) {
                // The player only moves songs into the unplayed part of the queue.
                if from == now || way < 0 && to <= now {
                    to = from;
                } else if from < now {
                    to = now;
                }
            }
            let roll = self.roll_mut();
            if to != from && to < roll.n {
                roll.choose(to, true);
                out.push(list.map_or(Intent::Move(from, to), |i| Intent::ListMove(i, from, to)));
                self.sound(Touch::Row);
            } else if k.down.has(Keys::UP | Keys::DOWN) {
                self.sound(Touch::Stop);
            }
        }
        true
    }
    /// The finger has let go of a row that was drawn out.
    pub(super) fn let_row(&mut self, m: &dyn Model) {
        let sure = self.moves_rows(m);
        let Some(s) = &mut self.swiped else { return };
        s.pull = match s.dx < -OUT {
            true if sure => Pull::Leaves,
            true => Pull::Asks(SURE),
            false => Pull::Back,
        };
        if s.asks() {
            self.sound(Touch::Press);
        }
    }
    /// The question beside a row is not answered but something else is done. True if there was one
    pub(super) fn no(&mut self) -> bool {
        let Some(s) = self.swiped.as_mut().filter(|s| s.asks()) else { return false };
        s.pull = Pull::Back;
        true
    }
    pub(super) fn yes(&mut self) {
        if let Some(s) = self.swiped.as_mut().filter(|s| s.asks()) {
            s.pull = Pull::Leaves;
        }
    }
    /// The row that was drawn out goes on by itself.
    pub(super) fn swiped_goes(&mut self, m: &dyn Model, ms: u32, dt: f32, out: &mut Vec<Intent>) -> bool {
        let held = self.held.is_some();
        let Some(s) = &mut self.swiped else { return false };
        if matches!(s.pull, Pull::Held) && !held {
            s.pull = Pull::Back;
        }
        let to = match s.pull {
            Pull::Held | Pull::Gone(_) => return false,
            Pull::Back => 0.0,
            Pull::Asks(_) => -OUT,
            Pull::Leaves => -320.0,
        };
        let on = kit::toward(&mut s.dx, to, dt, 1.0 / 2400.0);
        let row = s.row;
        match &mut s.pull {
            Pull::Asks(left) => {
                *left = left.saturating_sub(ms);
                if *left == 0 {
                    s.pull = Pull::Back;
                }
                return on;
            }
            Pull::Back if !on => self.swiped = None,
            Pull::Leaves if !on => {
                s.pull = Pull::Gone(Wait::new(m));
                let target = s.kind;
                if let Some((_, intent)) = self.takes_out(m, row).filter(|(kind, _)| *kind == target) {
                    self.sound(Touch::Unpush);
                    out.push(intent);
                }
            }
            _ => {}
        }
        true
    }
    /// Milliseconds until the question goes
    pub(super) fn asks_for(&self) -> u32 {
        match self.swiped {
            Some(Swiped { pull: Pull::Asks(left), .. }) => left,
            _ => 0,
        }
    }

    // What stands above the rows

    /// A third button above a list, left of the two
    fn third(p: &Places) -> Rect {
        Rect { x: 2.0 * p.all.x - p.mix.x, ..p.all }
    }
    /// The button that begins to change a list
    fn edit_place(&self, m: &dyn Model) -> Option<Rect> {
        let p = self.theme.places();
        self.changeable(m).filter(|_| !self.editing)?;
        Some(if self.mixes(m) { Self::third(p) } else { p.mix })
    }
    /// The buttons above the open list, from the right, with their names; they grow to the left where a language has long ones.
    /// `모두` and `셔플` of an ordinary list belong to `Theme::head`.
    pub fn above_rows(&self, m: &dyn Model, t: &Type) -> [Option<(Thing, Rect, &'static str)>; 3] {
        let w = Self::words(m);
        let [a, b] = self.named_above(m, w);
        let row = self.roll().chosen;
        let remove = (self.moves_rows(m)
            && self.sure == 0
            && self.swiped.is_none()
            && self.carried.is_none()
            && self.roll().seen().contains(&row)
            && self.takes_out(m, row).is_some())
        .then(|| (Thing::Remove(row), Self::third(self.theme.places()), w.remove));
        let mut buttons = [a, b, remove];
        let mut end = f32::INFINITY;
        for (_, r, name) in buttons.iter_mut().flatten() {
            let right = (r.x + r.w).min(end);
            let wide = (t.width(Font::Body, name) as f32 + 10.0).min(WIDEST).max(r.w);
            *r = Rect { x: right - wide, w: wide, ..*r };
            end = r.x - 2.0;
        }
        buttons
    }
    fn named_above(&self, m: &dyn Model, w: &Words) -> [Option<(Thing, Rect, &'static str)>; 2] {
        let p = self.theme.places();
        let queued = m.rows(Shelf::Queue);
        let all = self.mixes(m);
        match self.page {
            Page::Queue if queued > 1 && self.sure > 0 => [Some((Thing::Clear, both_buttons(p), w.sure)), None],
            Page::Queue if queued > 0 => {
                let save = if self.told > 0 { w.saved } else { w.save };
                [(queued > 1).then_some((Thing::Clear, p.mix, w.clear)), Some((Thing::Save, p.all, save))]
            }
            Page::Shelf if self.into.is_some() => {
                [Some((Thing::Done, p.mix, w.done)), all.then_some((Thing::All, p.all, w.all))]
            }
            Page::Shelf if self.asked.is_some() => [all.then_some((Thing::All, both_buttons(p), w.all)), None],
            Page::Shelf if self.edits(m) => [Some((Thing::Done, p.mix, w.done)), Some((Thing::Put, p.all, w.put))],
            Page::Shelf => [self.edit_place(m).map(|r| (Thing::Edit, r, w.edit)), None],
            _ => [None; 2],
        }
    }
    /// The name of a list that is being changed can be touched.
    pub fn name_place(&self, m: &dyn Model, t: &Type) -> Rect {
        let (all, field) = (self.theme.places().all, self.theme.places().rows[0]);
        let end = self.above_rows(m, t).iter().flatten().map(|b| b.1.x).fold(all.x, f32::min);
        Rect::new(field.x, all.y, end - 8.0 - field.x, all.h)
    }
    pub(super) fn edit(&mut self) {
        self.sound(Touch::Open);
        self.editing = true;
    }
    pub(super) fn done(&mut self, m: &dyn Model) {
        self.sound(Touch::Close);
        match self.into {
            Some(list) => {
                self.put_down();
                self.show(m, Shelf::List(list));
                self.editing = true;
            }
            None => self.editing = false,
        }
    }
    /// The lists open, and what is touched there goes into this one.
    pub(super) fn put_in(&mut self, m: &dyn Model) {
        self.sound(Touch::Open);
        if let Some(i) = self.changeable(m) {
            (self.asked, self.into) = (Some(Vec::new()), Some(i));
            self.show(m, Shelf::Albums);
        }
    }
    /// The songs that were chosen for a list go there.
    pub(super) fn put_down(&mut self) {
        if let (Some(list), Some(songs)) = (self.into.take(), self.asked.take()) {
            self.gives = Some((list, songs)).filter(|g| !g.1.is_empty());
        }
    }

    // Names

    fn name(&mut self, m: &dyn Model, what: Naming, text: &str) {
        self.sound(Touch::Open);
        let (from, editing) = (self.page, self.editing);
        self.go(m, Page::Search);
        let mut keys = Keyboard::new(self.keyboard.tongue);
        keys.most = match what {
            Naming::Song(_) => FILE,
            Naming::List(_) => NAME.max(text.chars().count()),
            _ => NAME,
        };
        keys.set(text);
        let search = core::mem::replace(&mut self.keyboard, keys);
        let typing = core::mem::replace(&mut self.typing, true);
        self.naming = Some(Name { what, from, search, typing, editing });
    }
    /// The keyboard belongs to the search again.
    pub(super) fn unname(&mut self) {
        if let Some(n) = self.naming.take() {
            (self.keyboard, self.typing) = (n.search, n.typing);
        }
    }
    /// Songs have got other numbers.
    pub fn renamed(&mut self, to: &dyn Fn(u32) -> Option<u32>) {
        if let Some(Name { what: Naming::Song(id), .. }) = &mut self.naming {
            match to(*id) {
                Some(new) => *id = new,
                None => self.leave_name_of_nothing(),
            }
        }
    }
    pub(super) fn leave_name_of_nothing(&mut self) {
        self.page = self.naming.as_ref().map_or(self.page, |n| n.from);
        self.unname();
    }
    pub(super) fn name_queue(&mut self, m: &dyn Model) {
        // the album if all are from one
        let of = |i| match m.row(Shelf::Queue, i)?.kind {
            k @ Kind::Song(_) => m.find(Shelf::Albums, k),
            _ => None,
        };
        let first = of(0).filter(|_| (1..m.rows(Shelf::Queue)).all(|i| of(i) == of(0)));
        let album = first.and_then(|a| m.album(a)).map(|a| String::from(a.name)).filter(|n| !n.is_empty());
        let name = album.unwrap_or_else(|| name_of_day(m));
        self.name(m, Naming::Queue, &name);
    }
    pub(super) fn name_new(&mut self, m: &dyn Model) {
        self.name(m, Naming::New, &name_of_day(m));
    }
    pub(super) fn name_list(&mut self, m: &dyn Model) {
        if let Some(i) = self.changeable(m) {
            let name = String::from(m.title(Shelf::List(i)).0);
            self.name(m, Naming::List(i), &name);
        }
    }
    /// The name can be taken as it is: the key goes down.
    pub fn name_fits(&self, m: &dyn Model) -> bool {
        let name = self.keyboard.text.trim();
        match self.naming.as_ref().map(|n| n.what) {
            Some(Naming::Song(id)) => m.free(id, name),
            _ => !name.is_empty(),
        }
    }
    pub(super) fn named(&mut self, m: &dyn Model, out: &mut Vec<Intent>) {
        if !self.name_fits(m) {
            return self.sound(Touch::Stop);
        }
        let Some(what) = self.naming.as_ref().map(|n| n.what) else { return };
        let name = String::from(self.keyboard.text.trim());
        self.sound(Touch::On);
        self.leave_name(m);
        out.push(match what {
            Naming::Queue | Naming::New => {
                self.awaited = Some(if what == Naming::Queue {
                    Awaited::Queue(m.saved_queue())
                } else {
                    Awaited::List(m.rows(Shelf::Lists), Wait::new(m))
                });
                Intent::NewList(name, what == Naming::Queue)
            }
            Naming::List(i) => Intent::ListName(i, name),
            Naming::Song(id) => Intent::Rename(id, name),
        });
    }
    /// Back to where the name was touched
    pub(super) fn leave_name(&mut self, m: &dyn Model) {
        let Some(n) = &self.naming else { return };
        let (what, from, editing) = (n.what, n.from, n.editing);
        self.go(m, from);
        self.editing = editing;
        if let Naming::Song(_) = what {
            self.open_sheet(m, Sheets::Info, at::SMALL[3], Some(Sheets::Menu));
        }
    }
    /// The list that was just made opens as soon as it is there, to be filled.
    pub(super) fn arrives(&mut self, m: &dyn Model, ms: u32) {
        if let Some(Awaited::Queue(before)) = self.awaited {
            if self.page != Page::Queue {
                self.awaited = None;
            } else if m.saved_queue() != before {
                self.told = TOLD;
                self.awaited = None;
            }
            return;
        }
        let Some(Awaited::List(before, wait)) = &mut self.awaited else { return };
        let n = m.rows(Shelf::Lists);
        if n > *before {
            self.awaited = None;
            if let (Page::Shelf, Some(Row { kind: Kind::List(i), .. })) = (self.page, m.row(Shelf::Lists, n - 1)) {
                self.show(m, Shelf::List(i));
                self.editing = true;
            }
        } else if wait.over(m, ms) {
            self.awaited = None;
        }
    }

    // The details of a song

    pub(super) fn fact(&mut self, m: &dyn Model, i: u8) {
        let Some(to) = self.sheet.as_ref().and_then(|s| s.facts.get(i as usize)).and_then(|f| f.to) else { return };
        let id = m.now().id;
        match to {
            To::Shelf(s) => {
                self.sound(Touch::Open);
                if let Some(row) = m.find(s, Kind::Song(id)) {
                    let row = row + Rows::new(m, s).ups();
                    self.put((s, row, row.saturating_sub(2)));
                }
                self.show(m, s);
            }
            To::File => {
                let name = m.movable(id).map(String::from);
                self.name(m, Naming::Song(id), &name.unwrap_or_default());
            }
        }
    }
    pub(super) fn keys_on_facts(&mut self, m: &dyn Model) {
        let (k, way) = (self.hand.keys, self.way());
        let Some(s) = &mut self.sheet else { return };
        let to: Vec<u8> = (0..s.facts.len() as u8).filter(|&i| s.facts[i as usize].to.is_some()).collect();
        let at = to.iter().position(|&i| i == s.chosen);
        match at {
            _ if k.down.has(Keys::B | Keys::X) => self.back(m),
            Some(at) if k.down.has(Keys::A) => self.fact(m, to[at]),
            _ if k.down.has(Keys::A) => self.back(m),
            _ if way != 0 && !to.is_empty() => {
                let n = to.len() as i32;
                let next = at.map_or(if way > 0 { 0 } else { n - 1 }, |at| (at as i32 + way).rem_euclid(n));
                s.chosen = to[next as usize];
                self.sound(Touch::Row);
            }
            _ => {}
        }
    }
}
