// SPDX-License-Identifier: GPL-3.0-only
//! The notes on what they stick to, as the upper screen shows them: half as large as they were written, in one picture for all. Or a
//! single one as large as it was written (`alone`), which a book unfolds.
use crate::{
    art::sticky as art,
    kit::Pen,
    made::{Way, PAPERS},
    work::{self, tiles, Asked},
};
use alloc::{string::String, vec::Vec};
use ft_base::Res;
use ft_draw::{Fill, Font, Rgba, Sprite, Tex, Upload};
use ft_drawer::{
    sticky::{self, Look, HALF, MOST, SIZE},
    store::Note,
};
use ft_text::{turn, wrap};
use ft_view::Intent;

/// How the picture is divided
struct Cut {
    /// The points of a note
    note: (usize, usize),
    cell: (u16, u16),
    /// The whole picture, and so many cells of it are used
    all: (u16, u16),
    many: usize,
}
/// Two more than one place has, for the ones that come and go
const HALVES: Cut = Cut { note: HALF, cell: (128, 72), all: (512, 256), many: MOST + 2 };
const ALONE: Cut = Cut { note: SIZE, cell: (192, 144), all: (256, 256), many: 1 };
impl Cut {
    fn at(&self, i: usize) -> (u16, u16) {
        let row = self.all.0 / self.cell.0;
        (i as u16 % row * self.cell.0, i as u16 / row * self.cell.1)
    }
}

struct Cell {
    path: String,
    look: Option<Look>,
    /// It may look different now, and is read again.
    old: bool,
    seen: u32,
}
pub struct Wall {
    tex: Tex,
    cut: &'static Cut,
    cells: Vec<Cell>,
    asked: Option<(String, Asked<Res<Look>>)>,
    fresh: Vec<usize>,
    now: u32,
    made: bool,
    gone: bool,
}
impl Wall {
    pub fn new(page: u16) -> Wall {
        Wall::of(page, &HALVES)
    }
    pub fn alone(page: u16) -> Wall {
        Wall::of(page, &ALONE)
    }
    fn of(page: u16, cut: &'static Cut) -> Wall {
        let tex = Tex::page(page);
        Wall { tex, cut, cells: Vec::new(), asked: None, fresh: Vec::new(), now: 0, made: false, gone: false }
    }
    /// The notes that are seen now, the most urgent first. True when one has come.
    pub fn step<'a>(&mut self, notes: impl Iterator<Item = &'a Note>, out: &mut Vec<Intent>) -> bool {
        self.now = self.now.wrapping_add(1);
        let mut next = None;
        for n in notes.take(self.cut.many) {
            match self.cells.iter_mut().find(|c| n.is_at(&c.path)) {
                Some(c) => {
                    c.seen = self.now;
                    if c.old {
                        next = next.or(Some(n));
                    }
                }
                None => next = next.or(Some(n)),
            }
        }
        let mut came = false;
        if let Some(answer) = self.asked.as_ref().and_then(|a| a.1.take()) {
            // what cannot be read is a paper without anything on it
            let look = answer.unwrap_or(Look::Words(String::new()));
            if let Some((path, _)) = self.asked.take() {
                self.put(path, look);
            }
            came = true;
        }
        if let (Some(n), None) = (next, &self.asked) {
            let (path, n, size) = (n.path(), n.clone(), self.cut.note);
            self.asked = Some((path, work::read(out, move |card, _| sticky::look(card, &n, size))));
        }
        came
    }
    fn put(&mut self, path: String, look: Look) {
        let cell = Cell { path, look: Some(look), old: false, seen: self.now };
        let i = match self.cells.iter().position(|c| c.path == cell.path) {
            Some(i) => i,
            None if self.cells.len() < self.cut.many => self.cells.len(),
            None => (0..self.cells.len()).min_by_key(|&i| self.cells[i].seen).unwrap_or(0),
        };
        match self.cells.get_mut(i) {
            Some(c) => *c = cell,
            None => self.cells.push(cell),
        }
        self.fresh.push(i);
    }
    pub fn waits(&self) -> bool {
        self.asked.is_some()
    }
    /// It was written once more.
    pub fn again(&mut self, n: &Note) {
        self.cells.iter_mut().filter(|c| n.is_at(&c.path)).for_each(|c| c.old = true);
    }
    /// Any of them may have been written once more.
    pub fn old(&mut self) {
        self.cells.iter_mut().for_each(|c| c.old = true);
    }
    /// What is on it is known, as it is now.
    pub fn knows(&self, n: &Note) -> bool {
        self.cells.iter().any(|c| !c.old && c.look.is_some() && n.is_at(&c.path))
    }
    pub fn draw(&self, p: &mut Pen, n: &Note, w: Way, z: f32) {
        paper(p, n.color, w, z);
        let Some((i, c)) = self.cells.iter().enumerate().find(|(_, c)| n.is_at(&c.path)) else { return };
        match &c.look {
            Some(Look::Dots(_)) if !self.fresh.contains(&i) || self.made => {
                let ((x, y), (w0, h0)) = (self.cut.at(i), self.cut.note);
                let s = Sprite { tex: self.tex, x, y, w: w0 as u16, h: h0 as u16, scale: 1 };
                let at = lifted(w);
                p.l.turned(&s, at.0, at.1, w.turn, SIZE.0 as f32 / w0 as f32 * w.size, Rgba::WHITE, z);
            }
            Some(Look::Words(text)) => words(p, text, w),
            _ => {}
        }
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.gone) {
            out.push(Upload { tex: self.tex, what: Fill::Drop });
        }
        for i in core::mem::take(&mut self.fresh) {
            let Some(Look::Dots(dots)) = self.cells.get(i).and_then(|c| c.look.as_ref()) else { continue };
            let Cut { note, cell, all: (w, h), .. } = *self.cut;
            if !core::mem::replace(&mut self.made, true) {
                out.push(Upload { tex: self.tex, what: Fill::Make { w, h, clear: true, smooth: true } });
            }
            let tiles = tiles(dots, note.0, cell.0 as usize, cell.1 as usize);
            let (x, y) = self.cut.at(i);
            out.push(Upload { tex: self.tex, what: Fill::Part { x, y, w: cell.0, h: cell.1, tiles } });
        }
    }
    pub fn leave(&mut self) {
        if let Some((_, a)) = self.asked.take() {
            a.stop();
        }
        self.cells.clear();
        self.fresh.clear();
        self.gone |= core::mem::take(&mut self.made);
    }
}
/// The middle of a note that is held `rise` high
pub fn lifted(w: Way) -> (f32, f32) {
    (w.at.0, w.at.1 - 6.0 * w.rise)
}
/// The empty note with its shade. It sticks at its upper edge, the lower one stands off a little.
pub fn paper(p: &mut Pen, color: u8, w: Way, z: f32) {
    let r = w.rise;
    let dark = Rgba::hex(0x10201C).fade(0.75 - 0.3 * r);
    let (x, y) = w.at;
    p.l.turned(&art::SHADE, x + 5.0 * r, y + 7.0 * r, w.turn, 2.0 * w.size * (1.0 + 0.03 * r), dark, z);
    let at = lifted(w);
    p.l.turned(&art::LEAF, at.0, at.1, w.turn, w.size, Rgba::hex(PAPERS[color as usize % 8]), z);
}
/// Typed words on a note that is not on the desk
fn words(p: &mut Pen, text: &str, w: Way) {
    use super::leaf::TEXT;
    for f in [Font::Pen, Font::Small] {
        let (step, most) = (p.t.line(f).0.max(8), 1 + sticky::LETTERS);
        let high = (TEXT.h as i32 / step).max(1) as usize;
        let rows = wrap::wrap(text, &|c| p.t.letter(f, c), TEXT.w as i32, most);
        if rows.len() > high && f == Font::Pen {
            continue;
        }
        let at = Way { at: lifted(w), ..w };
        let corner = (TEXT.x - super::leaf::W as f32 / 2.0, TEXT.y - super::leaf::H as f32 / 2.0);
        for (i, r) in rows.into_iter().take(high).enumerate() {
            let line = turn::line(text, r);
            let to = at.spot((corner.0, corner.1 + (i as i32 * step) as f32));
            p.write_large(f, to, w.turn, w.size, super::leaf::ink(), &line);
        }
        return;
    }
}
