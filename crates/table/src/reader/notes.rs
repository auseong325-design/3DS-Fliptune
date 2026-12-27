// SPDX-License-Identifier: GPL-3.0-only
//! Sticky notes on the pages of the open book. A strip of each looks out over the edge of its page. Under the pen it unfolds as large
//! as it was written; writing and sticking belong to the page of the sticky notes.
use super::{
    draw::on_paper,
    held::{Held, Hold},
    print::Printed,
};
use crate::{
    kit::{self, toward, Pen},
    made::{Everything, Way},
    sticky::wall::{paper, Wall},
};
use alloc::{string::String, sync::Arc, vec::Vec};
use ft_base::Date;
use ft_books::{Format, Place};
use ft_draw::{Rect, Tex, Upload};
use ft_drawer::{
    sticky::{in_order, MOST},
    store::{same, Kind, Note, Pin},
};
use ft_view::Intent;

/// The picture of the one that is unfolded; the pictures of the book have those before it.
pub const PICTURE: u16 = Tex::PAGES - 1;
/// How large the strips are drawn, and seconds until one has unfolded
const SMALL: f32 = 0.16;
const OPENS: f32 = 0.18;
/// Where the DSi edition has the chapter in the number of a place
const CHAPTER: u32 = 21;
const REST: u32 = (1 << CHAPTER) - 1;

/// A place of the book as one number, as both editions write it into `month.ini`: the number of a picture, the place in a text, or
/// chapter and place together
pub fn number(h: &Held, p: Place) -> Option<u32> {
    let info = h.info.as_ref()?;
    match (info.format, info.lengths.len()) {
        (Format::Comic, _) if !info.pdf => Some(p.chapter),
        (_, 0 | 1) => Some(p.offset),
        _ => (p.chapter < (1 << (32 - CHAPTER)) - 1).then_some(p.chapter << CHAPTER | p.offset.min(REST)),
    }
}
fn place(h: &Held, n: u32) -> Option<Place> {
    let info = h.info.as_ref()?;
    Some(match (info.format, info.lengths.len()) {
        (Format::Comic, _) if !info.pdf => Place { chapter: n, offset: 0 },
        (_, 0 | 1) => Place { chapter: 0, offset: n },
        _ => Place { chapter: n >> CHAPTER, offset: n & REST },
    })
}
struct Open {
    note: Arc<Note>,
    /// Where its strip is on the paper
    from: (f32, f32),
    t: f32,
    shuts: bool,
}
/// What the pen did to them
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Nothing,
    Unfolds,
    Folds,
    /// This file shall lie on the desk of the sticky notes.
    Take(String),
}
pub struct Notes {
    all: Everything,
    wall: Wall,
    here: Vec<(Place, Arc<Note>)>,
    open: Option<Open>,
    stale: bool,
}
impl Default for Notes {
    fn default() -> Notes {
        Notes { all: Everything::default(), wall: Wall::alone(PICTURE), here: Vec::new(), open: None, stale: true }
    }
}
impl Notes {
    /// Another book
    pub fn forget(&mut self) {
        (self.here, self.open, self.stale) = (Vec::new(), None, true);
    }
    /// Somebody has been at the desk of the sticky notes: this month and those of the notes here are read again.
    pub fn again(&mut self, today: Date) {
        self.all.again(&alloc::format!("{:04}-{:02}", today.year, today.month));
        self.here.iter().for_each(|(_, n)| self.all.again(n.file.split('/').next().unwrap_or("")));
        self.wall.old();
    }
    /// What the card says. True when something is seen otherwise.
    pub fn step(&mut self, dt: f32, ms: u32, h: &Held, out: &mut Vec<Intent>) -> bool {
        self.stale |= self.all.step(ms, 0, out).is_some();
        let mut draw = false;
        if self.stale && h.info.is_some() {
            self.stale = false;
            let on = |n: &&Arc<Note>| {
                (n.kind, n.pin, n.trash()) == (Kind::Sticky, Pin::Page, false) && same(&n.song.path, &h.book.path)
            };
            let mut found: Vec<&Arc<Note>> =
                self.all.months.iter().filter_map(|m| m.notes.as_ref()).flatten().filter(on).collect();
            in_order(&mut found);
            let here: Vec<_> = found.into_iter().filter_map(|n| Some((place(h, n.at?)?, n.clone()))).collect();
            draw = here != self.here;
            self.here = here;
        }
        if let Some(o) = &mut self.open {
            draw |= toward(&mut o.t, !o.shuts as u8 as f32, dt, OPENS);
            if o.shuts && o.t == 0.0 || !self.here.iter().any(|n| n.1 == o.note) && self.all.done() {
                self.open = None;
                draw = true;
            }
        }
        draw | self.wall.step(self.open.iter().map(|o| &*o.note), out)
    }
    pub fn waits(&self) -> bool {
        self.wall.waits()
    }
    fn on<'a>(&'a self, p: &'a Printed) -> impl Iterator<Item = &'a Arc<Note>> + 'a {
        self.here.iter().filter(|n| p.holds(n.0)).map(|n| &n.1).take(MOST)
    }
    #[cfg(test)]
    pub fn all_on(&self, p: &Printed) -> Vec<Arc<Note>> {
        self.on(p).cloned().collect()
    }
    /// The middle of a strip, at the outer edge of the page that the lower screen shows
    fn strip(hold: Hold, i: usize, of: usize) -> (f32, f32) {
        let apart = (132.0 / of.max(1) as f32).min(26.0);
        let down = i as f32 * apart;
        match hold {
            Hold::Flat => (314.0, 262.0 + down),
            Hold::Left => (467.0, 48.0 + down),
            Hold::Right => (13.0, 48.0 + down),
        }
    }
    /// Where the unfolded one lies: in the middle of the lower screen, above the bar
    fn middle(hold: Hold) -> (f32, f32) {
        match hold {
            Hold::Flat => (160.0, 342.0),
            Hold::Left => (356.0, 150.0),
            Hold::Right => (124.0, 150.0),
        }
    }
    pub fn is_open(&self) -> bool {
        self.open.as_ref().is_some_and(|o| !o.shuts)
    }
    /// Also while it folds
    pub fn shows(&self) -> bool {
        self.open.is_some()
    }
    pub fn fold(&mut self) -> bool {
        let Some(o) = self.open.as_mut().filter(|o| !o.shuts) else { return false };
        o.shuts = true;
        true
    }
    /// The one that is unfolded goes onto the desk.
    pub fn take(&mut self) -> Did {
        self.open.as_ref().map_or(Did::Nothing, |o| Did::Take(o.note.path()))
    }
    /// A tap at this place of the glass
    pub fn tap(&mut self, glass: (f32, f32), h: &Held, hold: Hold) -> Did {
        let at = on_paper(hold, glass);
        if self.is_open() {
            let (x, y) = Self::middle(hold);
            if Rect::new(x - 96.0, y - 72.0, 192.0, 144.0).has(at.0, at.1) {
                return self.take();
            }
        }
        let hit = h.now().filter(|_| h.turn.is_none()).and_then(|p| {
            let of = self.on(p).count();
            let near = |i: usize| {
                let s = Self::strip(hold, i, of);
                ((at.0 - s.0).abs() < 22.0).then_some((at.1 - s.1).abs()).filter(|d| *d < 14.0)
            };
            let all = (0..of).filter_map(|i| Some((near(i)?, i)));
            let i = all.min_by(|a, b| a.0.total_cmp(&b.0))?.1;
            Some((self.on(p).nth(i)?.clone(), Self::strip(hold, i, of)))
        });
        match hit {
            Some((note, from)) if self.open.as_ref().is_none_or(|o| o.shuts || o.note != note) => {
                self.open = Some(Open { note, from, t: 0.0, shuts: false });
                Did::Unfolds
            }
            _ if self.fold() => Did::Folds,
            _ => Did::Nothing,
        }
    }
    /// The strips on a page, in points of the list
    pub fn strips(&self, p: &mut Pen, of: &Printed, hold: Hold, (dx, dy): (f32, f32)) {
        let n = self.on(of).count();
        for (i, note) in self.on(of).enumerate() {
            let away = self.open.as_ref().is_some_and(|o| o.note == *note);
            if !away {
                let (x, y) = Self::strip(hold, i, n);
                let turn = [0.05, -0.04, 0.02, -0.06][i % 4];
                paper(p, note.color, Way { at: (x + dx, y + dy), turn, size: SMALL, rise: 0.0 }, 0.0);
            }
        }
    }
    /// The one that unfolds, over everything on the page
    pub fn draw(&self, p: &mut Pen, hold: Hold, (dx, dy): (f32, f32)) {
        let Some(o) = &self.open else { return };
        let (k, to) = (kit::ease(o.t), Self::middle(hold));
        let mid = |a: f32, b: f32| a + (b - a) * k;
        let at = (libm::roundf(mid(o.from.0, to.0)) + dx, libm::roundf(mid(o.from.1, to.1)) + dy);
        let w = Way { at, turn: 0.0, size: mid(SMALL, 1.0), rise: (4.0 * o.t * (1.0 - o.t)).min(1.0) };
        self.wall.draw(p, &o.note, w, 0.0);
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        self.wall.uploads(out);
    }
    /// The book goes back, or the whole page.
    pub fn leave(&mut self, out: &mut Vec<Intent>) {
        self.all.leave(out);
        self.wall.leave();
        self.all = Everything::default();
        self.forget();
    }
}
