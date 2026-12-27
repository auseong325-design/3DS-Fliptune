// SPDX-License-Identifier: MIT
//! The sheets with the themes, the languages and the duties of a button: many choices on pages, turned by the finger or with L and R. Whoever is
//! touched is put on at once and the sheet stays, so that one can go on looking.
use super::*;

/// How choices stand on a page
#[derive(Clone, Copy)]
pub struct Grid {
    pub across: usize,
    /// On a page
    pub most: usize,
    pub high: f32,
}
impl Grid {
    /// The other sheets show all they have at once.
    pub fn of(kind: Sheets) -> Option<Grid> {
        match kind {
            // a small picture with the name below it
            Sheets::Theme => Some(Grid { across: 3, most: 9, high: 54.0 }),
            Sheets::Language | Sheets::Duty => Some(Grid { across: 2, most: 12, high: 27.0 }),
            _ => None,
        }
    }
    /// Height of a sheet with so many choices
    pub fn sheet(&self, n: usize) -> f32 {
        let points = if n > self.most { POINTS } else { 0.0 };
        n.min(self.most).div_ceil(self.across) as f32 * self.high + 2.0 * EDGE + points
    }
}
/// The row of points that says which page it is
pub const POINTS: f32 = 6.0;
/// A page is turned when it was pushed so far, or so fast (points a second)
const FAR: f32 = 0.3;
const FAST: f32 = 240.0;

/// Which page is seen, on its way to another one
#[derive(Clone, Copy, Debug, Default)]
pub struct Leaf {
    pub at: f32,
    to: usize,
}
impl Leaf {
    pub fn put(page: usize) -> Leaf {
        Leaf { at: page as f32, to: page }
    }
    pub fn step(&mut self, dt: f32) -> bool {
        let away = self.to as f32 - self.at;
        if away == 0.0 {
            return false;
        }
        // quick at first; the last point is not waited for
        self.at = if away.abs() < 0.004 { self.to as f32 } else { self.at + away * (1.0 - libm::expf(-18.0 * dt)) };
        true
    }
}
/// The small picture of a theme in its cell, and the place of its name
pub fn cell(r: Rect) -> (Rect, Rect) {
    let picture = Rect::new(libm::floorf(r.x + (r.w - 51.0) / 2.0), r.y + 3.0, 51.0, 32.0);
    (picture, Rect::new(r.x + 2.0, r.y + 36.0, r.w - 4.0, 18.0))
}
impl Sheet {
    pub fn pages(&self) -> usize {
        Grid::of(self.kind).map_or(1, |g| self.choices.len().div_ceil(g.most).max(1))
    }
    /// Where choices can be seen: they go out of sight at the edge of the paper.
    pub fn inside(&self) -> Rect {
        self.at.inset(EDGE)
    }
    pub(super) fn cell_of(&self, g: Grid, i: usize) -> Rect {
        let r = self.inside();
        let (wide, k) = (r.w / g.across as f32, i % g.most);
        let x = r.x + libm::roundf(((i / g.most) as f32 - self.leaf.at) * r.w) + (k % g.across) as f32 * wide;
        Rect::new(x, r.y + (k / g.across) as f32 * g.high, wide, g.high)
    }
    /// Goes on by so many pages, the buttons with it.
    fn turn(&mut self, by: i32) -> bool {
        let to = self.leaf.to as i32 + by;
        let Some(g) = Grid::of(self.kind).filter(|_| (0..self.pages() as i32).contains(&to)) else { return false };
        self.leaf.to = to as usize;
        let last = self.choices.len().saturating_sub(1);
        self.chosen = (to as usize * g.most + self.chosen as usize % g.most).min(last) as u8;
        true
    }
}
impl Screens {
    /// A finger on the sheet: to the side it takes the page along.
    pub(super) fn drag_leaf(&mut self, m: &dyn Model, h: &mut Held, up: bool) {
        let f = self.hand.finger;
        let Some(s) = self.sheet.as_mut().filter(|s| s.pages() > 1) else { return };
        if h.anchor.is_none() && f.far > SLIDE {
            h.anchor = Some(f.at);
            h.thing = Thing::Sheet;
        }
        let Some(a) = h.anchor else { return };
        let (from, wide, last) = (s.leaf.to as f32, s.inside().w, s.pages() as f32 - 1.0);
        let off = Self::side(m) * (a.0 - f.at.0) / wide;
        // over the first and the last one it follows a third of the way
        let over = (from + off).clamp(0.0, last);
        s.leaf.at = over + (from + off - over) / 3.0;
        if up {
            let fast = f.speed().0;
            let by = if off.abs() > FAR || fast.abs() > FAST { off.signum() as i32 } else { 0 };
            if by != 0 && s.turn(by) {
                self.sound(Touch::Flip);
            }
        }
    }
    /// L and R turn the pages as long as there are several. True: they have done their work.
    pub(super) fn keys_on_leaf(&mut self, m: &dyn Model) -> bool {
        let k = self.hand.keys;
        let Some(s) = self.sheet.as_mut().filter(|s| !s.closing && s.pages() > 1) else { return false };
        let by = k.down.has(Keys::R | Keys::ZR) as i32 - k.down.has(Keys::L | Keys::ZL) as i32;
        let by = by * Self::side(m) as i32;
        if by != 0 {
            let turned = s.turn(by);
            self.sound(if turned { Touch::Flip } else { Touch::Stop });
        }
        true
    }
    /// The buttons go from one to the next, over the edge of a page to the next page.
    pub(super) fn step_leaf(&mut self, g: Grid, side: i32, way: i32) {
        let Some(s) = &mut self.sheet else { return };
        let to = s.chosen as i32 + side + way * g.across as i32;
        let there = (0..s.choices.len() as i32).contains(&to);
        if there {
            s.chosen = to as u8;
            s.leaf.to = to as usize / g.most;
        }
        self.sound(if there { Touch::Row } else { Touch::Stop });
    }
}
