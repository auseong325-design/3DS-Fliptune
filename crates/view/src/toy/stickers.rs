// SPDX-License-Identifier: MIT
//! The stickers of the drawer beside a toy: one is in it, the next one waits outside. The newest comes first, those of the DSi
//! edition after the others, and after the last one there is none for a turn.
use super::asks::{self, Asked};
use crate::Intent;
use alloc::{string::String, vec::Vec};
use ft_base::Files;
use ft_draw::{tiled, Fill, Tex, Upload};
use ft_drawer::{page::Page, stamps, store::Place};

/// Points of the picture on each side
const SIDE: usize = 64;
/// White card that is left around it
const RIM: usize = 2;
const PLACES: [(char, Place); 2] = [('c', Place::Ctr), ('d', Place::Dsi)];

/// A sticker by its name, with the letter of its place before it; empty: none
fn names(card: &dyn Files) -> Option<Vec<String>> {
    let mut all = Vec::new();
    for (letter, place) in PLACES {
        let mut some = stamps::list(card, place).ok()?;
        some.sort_unstable_by(|a, b| b.cmp(a));
        all.extend(some.into_iter().map(|n| alloc::format!("{letter}{n}")));
    }
    Some(all)
}
fn picture(card: &dyn Files, name: &str) -> Option<Vec<u8>> {
    let letter = name.chars().next()?;
    let place = PLACES.iter().find(|p| p.0 == letter)?.1;
    stamps::read(card, place, &name[1..]).ok().map(|p| cut(&p))
}
/// As large as the picture allows, its foot below, a white rim around what is not clear
fn cut(p: &Page) -> Vec<u8> {
    let room = SIDE - 2 * RIM;
    let k = (room / p.w.max(p.h).max(1)).max(1);
    // one that fills all of its 64 points loses the outermost
    let (w, h) = ((p.w * k).min(room), (p.h * k).min(room));
    let (left, top) = ((SIDE - w) / 2, SIDE - RIM - h);
    let at = |x: usize, y: usize| {
        let (x, y) = (x.wrapping_sub(left), y.wrapping_sub(top));
        let c = if x < w && y < h { p.flat.get(y / k * p.w + x / k).copied().unwrap_or(0) } else { 0 };
        (c >> 15 != 0).then_some(c)
    };
    tiled(SIDE, SIDE, |x, y| {
        // 1 for clear, then blue, green and red become red, green, blue and the opacity
        let paint = |c: u16| (c & 31) << 11 | (c >> 5 & 31) << 6 | (c >> 10 & 31) << 1 | 1;
        if let Some(c) = at(x, y) {
            return paint(c);
        }
        let near = (0..25).any(|i| {
            let (dx, dy) = (i % 5, i / 5);
            (dx % 4 != 0 || dy % 4 != 0) && at((x + dx).wrapping_sub(2), (y + dy).wrapping_sub(2)).is_some()
        });
        if near {
            0xFFFF
        } else {
            0
        }
    })
}

/// One of them, on a page of its own
struct One {
    tex: Tex,
    name: String,
    reads: Option<Asked<Option<Vec<u8>>>>,
    fresh: Option<Vec<u8>>,
    made: bool,
    /// Its picture is on the page.
    there: bool,
}
impl One {
    fn new(tex: Tex) -> One {
        One { tex, name: String::new(), reads: None, fresh: None, made: false, there: false }
    }
    fn set(&mut self, name: &str, out: &mut Vec<Intent>) {
        if let Some(r) = self.reads.take() {
            r.stop();
        }
        (self.name, self.fresh, self.there) = (name.into(), None, false);
        if !name.is_empty() {
            let name = self.name.clone();
            self.reads = Some(asks::read(out, move |card, _| Some(picture(card, &name))));
        }
    }
}
pub struct Stickers {
    list: Option<Asked<Option<Vec<String>>>>,
    names: Option<Vec<String>>,
    inside: One,
    next: One,
    before: One,
}
impl Default for Stickers {
    fn default() -> Stickers {
        let [inside, next, before] = [0, 1, 2].map(|i| One::new(Tex::page(i)));
        Stickers { list: None, names: None, inside, next, before }
    }
}
impl Stickers {
    /// Once in every picture. `name`: the one that is in it, as it was kept
    pub fn step(&mut self, name: &str, out: &mut Vec<Intent>) {
        if self.list.is_none() {
            self.inside.set(name, out);
            self.list = Some(asks::read(out, |card, _| Some(names(card))));
        }
        if let Some(Some(all)) = self.list.as_ref().and_then(Asked::take) {
            self.names = Some(all);
            self.wait(out);
        }
        for o in [&mut self.inside, &mut self.next, &mut self.before] {
            if let Some(p) = o.reads.as_ref().and_then(Asked::take) {
                (o.fresh, o.reads) = (p, None);
            }
        }
    }
    /// The name so many places behind the one that is inside; none has a place too, before the first one
    fn name(&self, by: i32) -> String {
        let all = self.names.as_deref().unwrap_or_default();
        let at = all.iter().position(|n| *n == self.inside.name).map_or(0, |i| i as i32 + 1);
        let to = (at + by).rem_euclid(all.len() as i32 + 1);
        to.checked_sub(1).and_then(|i| all.get(i as usize)).cloned().unwrap_or_default()
    }
    /// The ones behind and before the one that is inside wait. What is there already is not read again.
    fn wait(&mut self, out: &mut Vec<Intent>) {
        let [next, before] = [1, -1].map(|by| self.name(by));
        for (o, name) in [(&mut self.next, next), (&mut self.before, before)] {
            if o.name != name || !o.there {
                o.set(&name, out);
            }
        }
    }
    /// Whether there are any
    pub fn any(&self) -> bool {
        self.names.as_ref().is_some_and(|n| !n.is_empty())
    }
    /// The one so many places on goes in. The name of the one that is there now
    pub fn swap(&mut self, by: i32, out: &mut Vec<Intent>) -> &str {
        let name = self.name(by);
        // what comes out goes to the other side
        if name == self.next.name {
            core::mem::swap(&mut self.inside, &mut self.next);
            core::mem::swap(&mut self.next, &mut self.before);
        } else if name == self.before.name {
            core::mem::swap(&mut self.inside, &mut self.before);
            core::mem::swap(&mut self.next, &mut self.before);
        } else {
            self.inside.set(&name, out);
        }
        self.wait(out);
        &self.inside.name
    }
    /// Whether there is one inside, and its picture as soon as that is there
    pub fn inside(&self) -> (bool, Option<Tex>) {
        (!self.inside.name.is_empty(), self.inside.there.then_some(self.inside.tex))
    }
    /// What waits, as soon as its picture is there; without one it is what stands there when no sticker is inside.
    pub fn next(&self) -> Option<Option<Tex>> {
        let o = &self.next;
        let none = self.any() && o.name.is_empty() && !self.inside.name.is_empty();
        o.there.then_some(Some(o.tex)).or(none.then_some(None))
    }
    /// The one before, if that is not the same
    pub fn before(&self) -> Option<Option<Tex>> {
        let o = &self.before;
        let none = o.name.is_empty() && !self.inside.name.is_empty();
        let other = self.any() && o.name != self.next.name;
        other.then(|| o.there.then_some(Some(o.tex)).or(none.then_some(None))).flatten()
    }
    /// `gone`: the pages are given back, and the next `step` begins again.
    pub fn uploads(&mut self, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            (self.list, self.names) = (None, None);
        }
        for o in [&mut self.inside, &mut self.next, &mut self.before] {
            let side = SIDE as u16;
            if gone {
                if core::mem::take(&mut o.made) {
                    out.push(Upload { tex: o.tex, what: Fill::Drop });
                }
                o.there = false;
            } else if let Some(tiles) = o.fresh.take() {
                if !core::mem::replace(&mut o.made, true) {
                    out.push(Upload { tex: o.tex, what: Fill::Make { w: side, h: side, clear: true, smooth: true } });
                }
                out.push(Upload { tex: o.tex, what: Fill::Part { x: 0, y: 0, w: side, h: side, tiles } });
                o.there = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::work::{Bench, Go};
    use ft_base::{files::Mem, time::Date};

    #[test]
    fn each_of_them_is_inside_once_and_then_none() {
        let page = |c: u16| Page { w: 8, h: 6, flat: alloc::vec![c | 0x8000; 48], ..Page::default() };
        let card = Mem::new();
        for c in [31, 31 << 5] {
            stamps::save(&card, None, &page(c)).unwrap();
        }
        let mut s = Stickers::default();
        let go = |s: &mut Stickers, name: &str| {
            for _ in 0..4 {
                let mut out = Vec::new();
                s.step(name, &mut out);
                for i in out {
                    let Intent::Work(w) = i else { continue };
                    while w.step(&Bench::new(&card, (true, true), Date::default(), 0, false)) != Go::Over {}
                }
                s.uploads(false, &mut Vec::new());
            }
        };
        go(&mut s, "");
        assert!(s.any() && s.inside() == (false, None) && s.next().is_some());
        let mut inside = String::new();
        for want in ["cstamp-002.png", "cstamp-001.png", "", "cstamp-002.png"] {
            inside = s.swap(1, &mut Vec::new()).into();
            assert_eq!(inside, want);
            // the one that waits is read again when the picture asks for it
            s.wait(&mut Vec::new());
            go(&mut s, &inside);
        }
        assert!(!inside.is_empty());
        // on the white rim, on the colour, outside
        let p = cut(&page(31));
        let count = |v: u16| p.chunks(2).filter(|b| [b[0], b[1]] == v.to_le_bytes()).count();
        assert!(count(0xF801) == 56 * 42 && count(0xFFFF) > 300 && count(0) > 1000);
    }
}
