// SPDX-License-Identifier: GPL-3.0-only
//! The open book: which page lies open and which come next, how a page goes over, what is remembered of it
use super::{
    find,
    lay::{broad, Missing, Plate, Set, Spot, Text, What},
    open::{Ask, Info, News, Reading, Wanted},
    pics::{self, Pics},
    print::Printed,
    save::{Asking, Saving},
};
use alloc::{format, string::String, sync::Arc, vec::Vec};
use ft_base::Error;
use ft_books::{Format, Place, State};
use ft_draw::{Font, Rect, Type};
use ft_text::charset::Charset;
use ft_view::{Intent, Keys};

/// How the console is held: upright, or on its side with the upper screen on the left or on the right
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    #[default]
    Flat,
    Left,
    Right,
}
/// Both screens are one sheet of paper: `x`, `y` from the upper left corner of the paper on the desk. The lower screen shows
/// 0 to 320 and 240 to 480 of it. On its side the paper is a spread: a page of 240 on each screen.
impl Hold {
    /// The right edge of the paper, the back of the book, the lower edge
    pub fn paper(self) -> (f32, f32, f32) {
        match self {
            Hold::Flat => (312.0, 8.0, 480.0),
            _ => (472.0, 240.0, 320.0),
        }
    }
    pub fn set(self, large: bool, wide: bool) -> Set {
        let (font, line) = match (large, wide) {
            (false, false) => (Font::Body, 18.0),
            (false, true) => (Font::Body, 22.0),
            (true, false) => (Font::Title, 22.0),
            (true, true) => (Font::Title, 27.0),
        };
        let indent = if large { 14.0 } else { 11.0 };
        let (width, tall) = if self == Hold::Flat { (272.0, [216.0, 198.0]) } else { (204.0, [284.0; 2]) };
        Set { font, line, wide: width, indent, tall, apart: self != Hold::Flat }
    }
    /// Where the first line of a column begins
    pub fn column(self, i: usize) -> (f32, f32) {
        match (self, i) {
            (Hold::Flat, 0) => (24.0, 23.0),
            (Hold::Flat, _) => (24.0, 243.0),
            (_, 0) => (22.0, 25.0),
            _ => (254.0, 25.0),
        }
    }
    /// So much of an enlarged picture is seen on both screens together, without the bar at the foot.
    pub fn room(self) -> (f32, f32) {
        match self {
            Hold::Flat => (320.0, 440.0),
            _ => (480.0, 320.0),
        }
    }
    /// Left, right, up and down on the cross as the hand sees it that holds the console so
    pub fn cross(self) -> [Keys; 4] {
        match self {
            Hold::Flat => [Keys::LEFT, Keys::RIGHT, Keys::UP, Keys::DOWN],
            Hold::Left => [Keys::UP, Keys::DOWN, Keys::RIGHT, Keys::LEFT],
            Hold::Right => [Keys::DOWN, Keys::UP, Keys::LEFT, Keys::RIGHT],
        }
    }
    /// The frame for a picture that is a page
    pub fn plate(self, i: usize, size: (u16, u16)) -> Rect {
        match (self, i) {
            // it is folded out and as broad as the upper screen
            (Hold::Flat, 0) if broad(size) => Rect::new(-34.0, 5.0, 388.0, 230.0),
            (Hold::Flat, 0) => Rect::new(10.0, 3.0, 300.0, 434.0),
            (Hold::Flat, _) => Rect::new(12.0, 246.0, 296.0, 190.0),
            // over both pages
            (_, 0) if broad(size) => Rect::new(12.0, 4.0, 456.0, 312.0),
            (_, 0) => Rect::new(10.0, 4.0, 228.0, 312.0),
            _ => Rect::new(242.0, 4.0, 228.0, 312.0),
        }
    }
}
/// A picture that is a page, twice as large. On its side a page is as broad as both screens together.
pub fn zoomed(size: (u16, u16), hold: Hold) -> Rect {
    let (w, h) = match hold {
        Hold::Flat => (312.0, 440.0),
        _ if broad(size) => (464.0, 312.0),
        _ => (236.0, 508.0),
    };
    let half = pics::fit(size, Rect::new(0.0, 0.0, w, h));
    let k = 2.0f32.min(1016.0 / half.w.max(half.h));
    Rect::new(0.0, 0.0, libm::roundf(half.w * k), libm::roundf(half.h * k))
}

#[derive(Clone, Copy, Debug)]
enum Aim {
    /// The page with this place in its first line, or so many lines below that
    At(Place, usize),
    /// The same, but at the end of the book it is a full page.
    Near(Place),
    From(Spot),
    Before(Spot),
}
#[derive(Clone, Default)]
enum Slot {
    #[default]
    Nothing,
    Want(Aim),
    /// There is no such page.
    End,
    Page(Arc<Printed>),
}
/// A page on its way: `t` 0 while it lies on the right, 1 when it has gone over
pub struct Turn {
    pub back: bool,
    /// The page that was open before a jump. `None`: the one before or after it is turned to.
    old: Option<Arc<Printed>>,
    from: f32,
    to: f32,
    s: f32,
    /// A finger holds it.
    pub held: bool,
    pub t: f32,
}
/// Seconds for a page, and for one of many
const OVER: f32 = 0.28;
const RIFFLED: f32 = 0.05;
/// So many pages go over where there is no chapter to go to.
const MANY: i32 = 10;
/// How long a page stays when they turn by themselves, in seconds
pub const TIMES: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];

pub struct Held {
    pub book: find::Book,
    pub key: u64,
    pub reading: Reading,
    pub info: Option<Info>,
    pub failed: Option<Error>,
    pub charset: Option<Charset>,
    /// Markdown is shown as it was typed.
    pub raw: bool,
    pub state: State,
    /// What the card knows about it, still on its way
    stored: Option<Asking>,
    /// There is enough of that to read with: all, or what one of its two files says while the other gives no answer.
    ready: bool,
    /// The provisional copy, so that an older file cannot put back a corner removed in the newer one.
    provisional: Option<State>,
    /// All of it is there, so it may be written over.
    known: bool,
    dirty: bool,
    text: Text,
    set: Option<Set>,
    /// The present page, the next one, the one before
    slots: [Slot; 3],
    /// The place somebody has turned to. Other letters break the page elsewhere, but it stays.
    pub anchor: Place,
    moved: bool,
    asked: Option<Place>,
    pub turn: Option<Turn>,
    /// So many pages shall go over as soon as they are there, back when it is less than nothing.
    more: i32,
    /// They were asked for all at once, and a hand can stop them.
    many: bool,
    /// The entry of the contents one is on the way to, and how many answers have to come before it
    going: Option<(usize, u32)>,
    /// Where chapters turned out to end
    ends: Vec<(u32, u32)>,
    /// Before the last jump
    pub was: Option<Place>,
    pub found: Option<(Place, u32)>,
    pub nothing: bool,
    /// A word is being looked for: its length
    pub seeking: Option<u32>,
    pub empty: bool,
}
impl Held {
    pub fn new(book: find::Book, usual: &State, out: &mut Vec<Intent>) -> Held {
        Held {
            reading: Reading::new(&book.path, book.file(), None, out),
            key: book.key(),
            stored: Some(Asking::new(&book, out)),
            book,
            info: None,
            failed: None,
            charset: None,
            raw: false,
            state: State { last: Place::default(), marks: Vec::new(), ..usual.clone() },
            ready: false,
            provisional: None,
            known: false,
            dirty: false,
            text: Text::default(),
            set: None,
            slots: Default::default(),
            anchor: Place::default(),
            moved: false,
            asked: None,
            turn: None,
            more: 0,
            many: false,
            going: None,
            ends: Vec::new(),
            was: None,
            found: None,
            nothing: false,
            seeking: None,
            empty: false,
        }
    }
    /// The same file once more, read in another way
    pub fn again(&mut self, out: &mut Vec<Intent>, pics: &mut Pics) {
        let name = self.book.file();
        let name = if self.raw { format!("{name}.txt") } else { String::from(name) };
        self.reading = Reading::new(&self.book.path, &name, self.charset, out);
        pics.clear();
        (self.info, self.failed, self.asked, self.turn) = (None, None, None, None);
        (self.more, self.going) = (0, None);
        self.text = Text::default();
        self.set = None;
        self.ends.clear();
        self.empty = false;
    }
    /// Somebody has corrected the file: it is read as it is now, at the same place.
    pub fn corrected(&mut self, out: &mut Vec<Intent>, pics: &mut Pics) {
        // its size belongs to the key under which the place is remembered
        self.book.size = 0;
        self.charset = None;
        self.again(out, pics);
        self.stored = Some(Asking::new(&self.book, out));
        self.provisional = None;
        (self.ready, self.known, self.dirty) = (false, false, true);
    }
    pub fn title(&self) -> String {
        match &self.info {
            Some(i) if !i.title.trim().is_empty() => i.title.clone(),
            _ => self.book.title(),
        }
    }
    pub fn is_comic(&self) -> bool {
        self.info.as_ref().is_some_and(|i| i.format == Format::Comic)
    }
    pub fn now(&self) -> Option<&Arc<Printed>> {
        match &self.slots[0] {
            Slot::Page(p) => Some(p),
            _ => None,
        }
    }
    /// The present page is one picture (with another one beside it on a spread).
    pub fn plates(&self) -> &[Plate] {
        self.now().map_or(&[], |p| &p.page.plates)
    }
    pub fn touched(&mut self) {
        self.dirty = true;
    }
    pub fn unsaved(&self) -> bool {
        self.dirty && self.known
    }
    /// Something was done that cannot be written down as long as the card does not say what lies there.
    pub fn unkept(&self) -> bool {
        self.dirty && self.ready && !self.known
    }
    pub fn save(&mut self, to: &mut Saving, out: &mut Vec<Intent>) {
        // what the card knew has to be known first, or it would be written over
        if self.dirty && self.known {
            self.dirty = false;
            to.save(self.key, &self.state, out);
        }
    }
    /// Start with the newer file. Only changes made since the provisional reading may replace it.
    fn merge(&mut self, mut latest: State, before: State) {
        let here = &self.state;
        latest.marks.retain(|m| !before.marks.contains(m) || here.marks.contains(m));
        for &m in &here.marks {
            if latest.marks.len() < 8 && !before.marks.contains(&m) && !latest.marks.contains(&m) {
                latest.marks.push(m);
            }
        }
        latest.marks.sort();
        if here.last != before.last {
            latest.last = here.last;
        }
        if here.turn != before.turn {
            latest.turn = here.turn;
        }
        if here.paper != before.paper {
            latest.paper = here.paper;
        }
        if (here.large, here.wide) != (before.large, before.wide) {
            (latest.large, latest.wide) = (here.large, here.wide);
        }
        if here.rotation != before.rotation {
            latest.rotation = here.rotation;
        }
        self.state = latest;
    }
    /// What has come from the card. True when there is something new to be seen.
    pub fn listen(&mut self, pics: &mut Pics) -> bool {
        let mut new = false;
        if let Some(k) = self.stored.as_ref().and_then(|s| s.take()) {
            self.book.size = k.size;
            self.key = self.book.key();
            if k.sure {
                (self.stored, self.known) = (None, true);
            }
            if let Some(s) = k.state {
                if let Some(before) = self.provisional.take().filter(|_| self.dirty) {
                    self.merge(s, before);
                } else {
                    self.state = s;
                }
                self.anchor = self.state.last;
                self.set = None;
            }
            if !k.sure {
                self.provisional = Some(self.state.clone());
            }
            (self.ready, new) = (true, true);
        }
        for n in self.reading.news() {
            new = true;
            match n {
                News::Open(i) => {
                    self.text.chapters = i.lengths.len() as u32;
                    if self.info.is_none() {
                        self.info = Some(i);
                    }
                    // after the card was away it is asked once more; what is printed stays
                    (self.failed, self.asked, self.seeking, self.going) = (None, None, None, None);
                    pics.ask_again();
                }
                News::Failed(e) => self.failed = Some(e),
                News::Leaf(l) => {
                    for &(i, place) in &l.entries {
                        self.learn(i, place);
                    }
                    if l.last && self.ends.iter().all(|e| e.0 != l.chapter) {
                        self.ends.push((l.chapter, l.end()));
                    }
                    self.text.add(l, self.anchor);
                    self.asked = None;
                }
                News::Place(Some(p)) => match self.seeking.take() {
                    Some(long) => {
                        self.found = Some((p, long));
                        self.slots = [Slot::Want(Aim::At(p, 3)), Slot::Nothing, Slot::Nothing];
                        (self.anchor, self.moved, self.turn) = (p, false, None);
                        self.keep();
                    }
                    None => self.jump(p),
                },
                News::Place(None) => (self.nothing, self.seeking) = (true, None),
                News::Entry(i, p) => {
                    self.learn(i, p);
                    self.going = self.going.and_then(|(to, n)| Some((to, n.checked_sub(1)?)));
                    if self.going.is_none() {
                        self.jump(p);
                    }
                }
                News::Picture(w, l) => pics.came(w, l),
            }
        }
        new
    }
    fn learn(&mut self, entry: usize, place: Place) {
        if let Some(e) = self.info.as_mut().and_then(|i| i.toc.get_mut(entry)) {
            (e.place, e.sure) = (place, true);
        }
    }
    /// Remembers where one is.
    fn keep(&mut self) {
        if self.state.last != self.anchor {
            self.state.last = self.anchor;
            self.dirty = true;
        }
    }
    /// Lays out what is missing: a page at a time, the present one first. Letters can be measured only while drawing.
    pub fn lay(&mut self, t: &Type, set: &Set) {
        if self.info.is_none() || !self.ready {
            return;
        }
        if self.set != Some(*set) {
            self.set = Some(*set);
            self.text.forget();
            self.slots = [Slot::Want(Aim::At(self.anchor, 0)), Slot::Nothing, Slot::Nothing];
            self.turn = None;
        }
        for i in 0..3 {
            if let Slot::Want(aim) = self.slots[i] {
                match self.page(t, set, aim) {
                    Ok(Some(p)) => {
                        let end = p.page.to.is_none() && matches!(aim, Aim::Near(_));
                        self.slots[i] = Slot::Page(Arc::new(p));
                        if i == 0 && (core::mem::take(&mut self.moved) || end) {
                            self.anchor = self.now().map_or(self.anchor, |p| p.from);
                            self.keep();
                        }
                    }
                    Ok(None) if i > 0 => {
                        self.slots[i] = Slot::End;
                        // somebody was quicker: the page falls back
                        if self.turn.as_ref().is_some_and(|t| t.old.is_none() && t.back == (i == 2)) {
                            self.drop_page(false);
                            self.more = 0;
                        }
                    }
                    // only empty chapters came after the last page
                    Ok(None) => match aim {
                        Aim::From(s) => self.slots[0] = Slot::Want(Aim::Before(s)),
                        _ => {
                            self.slots[0] = Slot::End;
                            self.empty = true;
                        }
                    },
                    Err(Missing(p)) => {
                        if self.asked.is_none() {
                            self.asked = Some(p);
                            self.reading.ask(Ask::Leaf(p));
                        }
                        continue;
                    }
                }
                break;
            }
        }
        if let Some(p) = self.now().map(|p| (p.page.from, p.page.to)) {
            if matches!(self.slots[1], Slot::Nothing) {
                self.slots[1] = p.1.map_or(Slot::End, |s| Slot::Want(Aim::From(s)));
            }
            if matches!(self.slots[2], Slot::Nothing) {
                self.slots[2] = Slot::Want(Aim::Before(p.0));
            }
        }
    }
    fn page(&self, t: &Type, set: &Set, aim: Aim) -> Result<Option<Printed>, Missing> {
        let page = match aim {
            Aim::At(p, up) => {
                let s = self.text.spot(t, set, p)?;
                self.text.page(t, set, self.text.above(t, set, s, up)?)?
            }
            Aim::Near(p) => {
                let s = self.text.spot(t, set, p)?;
                let page = self.text.page(t, set, s)?;
                match page {
                    // the last lines alone would be the foot of a page
                    Some(p) if p.to.is_none() && p.plates.is_empty() => self.text.last(t, set, s.chapter)?.or(Some(p)),
                    page => page,
                }
            }
            Aim::From(s) => self.text.page(t, set, s)?,
            Aim::Before(s) => self.text.page_before(t, set, s)?,
        };
        let Some(page) = page else { return Ok(None) };
        let from = self.text.place(t, set, page.from)?;
        let mut leaves: Vec<Arc<super::open::Leaf>> = Vec::new();
        for r in &page.rows {
            if leaves.last().is_none_or(|l| (l.chapter, l.start) != (r.spot.chapter, r.spot.leaf)) {
                leaves.push(self.text.leaf(r.spot)?.clone());
            }
        }
        let until = match (page.plates.last(), page.rows.last(), leaves.last()) {
            (Some(p), ..) => Place { chapter: p.0, offset: u32::MAX },
            (_, Some(r), Some(l)) => Place { chapter: l.chapter, offset: l.start + r.row.bytes.end as u32 },
            _ => from,
        };
        Ok(Some(Printed { page, leaves, from, until }))
    }
    /// Something can be laid out in the next frame.
    pub fn waits(&self) -> bool {
        self.asked.is_none()
            && self.slots.iter().any(|s| matches!(s, Slot::Want(_) | Slot::Nothing))
            && !self.empty
            && self.info.is_some()
            && self.ready
    }
    /// While the selected book rests in the hand, fill only its first text slot. A change
    /// of type or orientation resets the slots in lay, choosing a different book drops Held.
    pub fn ahead(&self) -> bool {
        self.state.rotation == 0 && (self.is_comic() || self.now().is_none())
    }
    /// The cover, then the page on which it will be opened
    pub fn pictures_ahead(&mut self, cover: Option<Wanted>, pics: &mut Pics) {
        let page = |&(_, id, size): &Plate| {
            let at = pics::fit(size, Hold::Flat.plate(0, size));
            pics.plate(id, at)
        };
        let page = self.plates().first().filter(|_| self.ahead()).map(page);
        let list: Vec<_> = cover.into_iter().chain(page).collect();
        if !list.is_empty() && pics.want(&list, &self.reading) {
            self.asked = None;
        }
    }
    /// The pictures of the present page, then those of its neighbours
    pub fn pictures(&mut self, hold: Hold, zoom: Option<usize>, pics: &mut Pics) {
        let mut list: Vec<Wanted> = Vec::new();
        for (i, s) in self.slots.iter().enumerate() {
            let Slot::Page(p) = s else { continue };
            for (k, &(_, id, size)) in p.page.plates.iter().enumerate() {
                let at = pics::fit(size, hold.plate(k, size));
                list.push(pics.plate(id, at));
                if zoom == Some(k) && i == 0 {
                    let at = zoomed(size, hold);
                    // seen as soon as there is one of them, sharp when the large one has come
                    list.push(Wanted { id, within: (at.w as u16, at.h as u16) });
                }
            }
            for r in &p.page.rows {
                if let What::Picture(id, (w, h)) = r.row.what {
                    list.push(Wanted { id, within: (w as u16, h as u16) });
                }
            }
        }
        if !list.is_empty() && pics.want(&list, &self.reading) {
            self.asked = None;
        }
    }
    pub fn has(&self, back: bool) -> bool {
        !matches!(self.slots[1 + back as usize], Slot::End) && self.now().is_some()
    }
    /// The page that goes over and the one under it
    pub fn turning(&self) -> (Option<&Arc<Printed>>, Option<&Arc<Printed>>) {
        let page = |i: usize| match &self.slots[i] {
            Slot::Page(p) => Some(p),
            _ => None,
        };
        match &self.turn {
            None => (None, page(0)),
            Some(Turn { back: false, old: Some(o), .. }) => (Some(o), page(0)),
            Some(Turn { back: true, old: Some(o), .. }) => (page(0), Some(o)),
            Some(Turn { back: false, .. }) => (page(0), page(1)),
            Some(Turn { back: true, .. }) => (page(2), page(0)),
        }
    }
    /// Pages are on their way, or are waited for.
    pub fn owes(&self) -> bool {
        self.more != 0 && self.failed.is_none()
    }
    /// A hand is laid on the pages that go over by themselves: then they stop.
    pub fn stop(&mut self) -> bool {
        let stops = self.many && self.more != 0;
        if stops {
            (self.more, self.many) = (0, false);
        }
        stops
    }
    /// Begins to turn a page. False: there is none.
    pub fn over(&mut self, back: bool, held: bool) -> bool {
        self.settle();
        if !self.has(back) {
            // the page that was turned to is not there yet: no press gets lost meanwhile
            let waits = !held && matches!(self.slots[0], Slot::Want(_)) && self.failed.is_none();
            self.more = if waits { (self.more + if back { -1 } else { 1 }).clamp(-20, 20) } else { 0 };
            return waits;
        }
        let t = back as u8 as f32;
        self.turn = Some(Turn { back, old: None, from: t, to: 1.0 - t, s: 0.0, held, t });
        true
    }
    /// Puts the page where it goes, at once.
    pub fn settle(&mut self) {
        let Some(t) = self.turn.take() else { return };
        let went = (t.to > 0.5) != t.back;
        if t.old.is_some() || !went || matches!(self.slots[1 + t.back as usize], Slot::End) {
            return;
        }
        let [now, next, before] = core::mem::take(&mut self.slots);
        self.slots = if t.back { [before, now, Slot::Nothing] } else { [next, Slot::Nothing, now] };
        self.found = None;
        self.moved = true;
        if let Some(from) = self.now().map(|p| p.from) {
            (self.anchor, self.moved) = (from, false);
            self.keep();
        }
    }
    /// The finger holds the page at `x`; it catches up with the finger.
    pub fn pull(&mut self, x: f32, hold: Hold, dt: f32) {
        let (r, h, _) = hold.paper();
        if let Some(t) = &mut self.turn {
            let to = ((r - x) / (2.0 * (r - h))).clamp(0.0, 1.0);
            t.t += (to - t.t) * (dt * 22.0).min(1.0);
        }
    }
    /// Let go: it goes on (`over`) or falls back.
    pub fn drop_page(&mut self, on: bool) {
        if let Some(t) = &mut self.turn {
            (t.from, t.to, t.held) = (t.t, (on != t.back) as u8 as f32, false);
            t.s = 0.0;
        }
    }
    /// The page moves on. True while it does
    pub fn moves(&mut self, dt: f32) -> bool {
        let Some(t) = &mut self.turn else { return false };
        if t.held {
            return true;
        }
        t.s = (t.s + dt / if self.more != 0 { RIFFLED } else { OVER }).min(1.0);
        // it starts gently and is laid down gently
        t.t = t.from + (t.to - t.from) * t.s * t.s * (3.0 - 2.0 * t.s);
        if t.s >= 1.0 {
            self.settle();
        }
        true
    }
    /// The next of the pages that are to go over, when there is time for it
    pub fn next(&mut self) -> Option<bool> {
        if self.more == 0 || self.turn.is_some() || matches!(self.slots[0], Slot::Want(_)) {
            return None;
        }
        let back = self.more < 0;
        self.more -= self.more.signum();
        Some(back)
    }
    /// Opens it at another place.
    pub fn jump(&mut self, to: Place) {
        self.go(to, Aim::At(to, 0));
    }
    /// The same for a place that somebody has only pointed at
    pub fn jump_near(&mut self, to: Place) {
        self.go(to, Aim::Near(to));
    }
    fn go(&mut self, to: Place, aim: Aim) {
        self.settle();
        self.more = 0;
        let back = to < self.anchor;
        let t = back as u8 as f32;
        let old = self.now().cloned();
        if self.anchor != to {
            self.was = Some(self.anchor);
        }
        self.turn = old.map(|o| Turn { back, old: Some(o), from: t, to: 1.0 - t, s: 0.0, held: false, t });
        self.slots = [Slot::Want(aim), Slot::Nothing, Slot::Nothing];
        (self.anchor, self.moved) = (to, false);
        self.found = None;
        self.keep();
    }
    fn length(&self, chapter: u32) -> u32 {
        self.info.as_ref().and_then(|i| i.lengths.get(chapter as usize)).copied().unwrap_or(1).max(1)
    }
    /// How much of the book lies before a place, 0 to 1
    pub fn share(&self, p: Place) -> f32 {
        let Some(info) = &self.info else { return 0.0 };
        if info.format == ft_books::Format::Comic {
            return p.chapter as f32 / info.lengths.len().max(1) as f32;
        }
        let all: f64 = info.lengths.iter().map(|&l| l.max(1) as f64).sum();
        let before: f64 = info.lengths.iter().take(p.chapter as usize).map(|&l| l.max(1) as f64).sum();
        let long = self.length(p.chapter);
        let end = self.ends.iter().find(|e| e.0 == p.chapter).map_or(long, |e| e.1).max(1);
        let part = (p.offset as f64 / end as f64).min(1.0) * long as f64;
        ((before + part) / all.max(1.0)) as f32
    }
    /// What is written on the page: how far one is, 100 on the last one
    pub fn percent(&self) -> u32 {
        match self.now() {
            Some(p) if p.page.to.is_none() => 100,
            _ => (self.share(self.anchor) * 100.0) as u32,
        }
    }
    /// The place where so much of the book lies before it
    pub fn at_share(&self, share: f32) -> Place {
        let Some(info) = &self.info else { return Place::default() };
        if info.format == ft_books::Format::Comic {
            let n = info.lengths.len();
            return Place {
                chapter: ((share.clamp(0., 1.) * n as f32) as usize).min(n.saturating_sub(1)) as u32,
                offset: 0,
            };
        }
        let all: f64 = info.lengths.iter().map(|&l| l.max(1) as f64).sum();
        let mut left = all * share.clamp(0.0, 1.0) as f64;
        for (i, &l) in info.lengths.iter().enumerate() {
            let l = l.max(1);
            if left < l as f64 {
                let end = self.ends.iter().find(|e| e.0 == i as u32).map_or(l, |e| e.1);
                return Place { chapter: i as u32, offset: (left / l as f64 * end as f64) as u32 };
            }
            left -= l as f64;
        }
        Place { chapter: info.lengths.len().saturating_sub(1) as u32, offset: u32::MAX }
    }
    /// The entry of the contents one is in
    pub fn entry(&self) -> Option<usize> {
        let at = self.now().map_or(self.anchor, |p| p.until.max(p.from));
        // of one that has not been met in this chapter it is only known that it comes later
        self.info.as_ref()?.toc.iter().rposition(|e| e.place <= at && (e.sure || e.place.chapter < at.chapter))
    }
    pub fn open_at(&mut self, i: usize) {
        (self.found, self.seeking) = (None, None);
        self.going = Some((i, self.going.map_or(0, |g| g.1 + 1)));
        self.reading.ask(Ask::Entry(i));
    }
    /// To the next chapter or the one before; ten pages where there is none. False: it is the end of the book.
    pub fn chapter(&mut self, on: bool) -> bool {
        let Some(info) = &self.info else { return false };
        let (chapters, now) = (info.lengths.len() as u32, self.anchor.chapter);
        if self.is_comic() {
            let to = if on { (now + 10).min(chapters.saturating_sub(1)) } else { now.saturating_sub(10) };
            if to != now {
                self.jump(Place { chapter: to, offset: 0 });
            }
            return to != now;
        }
        if info.toc.len() > 1 {
            // pressed quickly it goes on from the one that is still on its way
            let to = match (self.going.map(|g| g.0), self.entry(), on) {
                (Some(i), _, true) | (_, Some(i), true) => Some(i + 1).filter(|&i| i < info.toc.len()),
                (Some(i), _, false) => i.checked_sub(1),
                (_, None, _) => on.then_some(0),
                // first to the beginning of this one
                (_, Some(i), _) if info.toc[i].place < self.anchor => Some(i),
                (_, Some(i), _) => i.checked_sub(1),
            };
            if let Some(i) = to {
                self.open_at(i);
                return true;
            }
        } else if chapters > 1 {
            let to = match on {
                true => Some(now + 1).filter(|&c| c < chapters),
                false if self.anchor.offset > 0 => Some(now),
                false => now.checked_sub(1),
            };
            if let Some(chapter) = to {
                self.jump(Place { chapter, offset: 0 });
                return true;
            }
        }
        self.settle();
        let goes = self.has(!on);
        self.more = if goes {
            if on {
                MANY
            } else {
                -MANY
            }
        } else {
            0
        };
        self.many = goes;
        goes
    }
    pub fn find(&mut self, word: &str, back: bool) {
        // from behind the last one that was found
        let from = match (self.found, back) {
            (Some((p, long)), false) if long > 0 => Place { offset: p.offset + long, ..p },
            (Some((p, _)), true) => p,
            _ => self.anchor,
        };
        (self.nothing, self.seeking) = (false, Some(word.len() as u32));
        self.reading.ask(Ask::Word { word: word.into(), from, back });
    }
    /// A folded corner on the present page
    pub fn marked(&self) -> bool {
        self.now().is_some_and(|p| self.state.marks.iter().any(|&m| p.holds(m)))
    }
    /// Folds the corner or smooths it. False: there are eight already.
    pub fn mark(&mut self) -> bool {
        let Some(p) = self.now().cloned() else { return false };
        let n = self.state.marks.len();
        self.state.marks.retain(|&m| !p.holds(m));
        if self.state.marks.len() == n {
            if n >= 8 {
                return false;
            }
            self.state.marks.push(p.from);
            self.state.marks.sort();
        }
        self.touched();
        true
    }
}
