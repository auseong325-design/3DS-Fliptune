// SPDX-License-Identifier: GPL-3.0-only
//! The pictures of the open book: asked of its reader, laid into textures bit by bit, thrown away when others need the room
use super::open::{Ask, Laid, Reading, Wanted};
use crate::kit;
use alloc::vec::Vec;
use ft_base::{Error, Res};
use ft_draw::{Fill, Rect, Sprite, Tex, Upload};

/// Bytes of all of them together
const MOST: usize = 3 << 20;
/// So many rows go to the picture chip in one frame.
const ROWS: usize = 64;

enum State {
    Asked,
    /// Rows that are in the texture already
    Coming(Laid, usize),
    Ready((u16, u16)),
    /// It cannot be shown.
    Bad(Error),
}
struct Pic {
    want: Wanted,
    tex: Tex,
    bytes: usize,
    state: State,
    seen: u32,
    /// How much of it has come over what was there before, once it is ready
    over: f32,
}
#[derive(Default)]
pub struct Pics {
    pub wide: bool,
    all: Vec<Pic>,
    gone: Vec<Tex>,
    frame: u32,
    /// The page has been left: textures are not touched any more.
    over: bool,
}
fn sides((w, h): (u16, u16)) -> (u16, u16) {
    (w.max(8).next_power_of_two(), h.max(8).next_power_of_two())
}
impl Pics {
    /// Leave space for a 1024-square enlargement in the same three MiB.
    pub fn plate(&self, id: u32, at: Rect) -> Wanted {
        let (w, h) = (at.w as u16, at.h as u16);
        let within = if self.wide {
            let k = 2.0_f32.min(512.0 / at.w.min(at.h)).min(1024.0 / at.w.max(at.h));
            ((at.w * k) as u16, (at.h * k) as u16)
        } else {
            (w, h)
        };
        Wanted { id, within }
    }
    /// These are needed now, the most urgent first. What was asked for in another order is asked anew: the present page does not
    /// wait for one that has gone by. True when the reader has been told to forget what it was asked before.
    pub fn want(&mut self, list: &[Wanted], from: &Reading) -> bool {
        self.frame = self.frame.wrapping_add(1);
        let asked = |p: &Pic| matches!(p.state, State::Asked);
        let first = self.all.iter().find(|p| asked(p)).map(|p| p.want);
        let waits = |w: &&Wanted| !self.all.iter().any(|p| p.want == **w && !asked(p));
        let hush = first.is_some() && first != list.iter().find(waits).copied();
        if hush {
            from.hush();
            self.all.retain(|p| !asked(p));
        }
        for &w in list {
            if let Some(p) = self.all.iter_mut().find(|p| p.want == w) {
                p.seen = self.frame;
            } else if !self.ask(w, from) {
                break;
            }
        }
        hush
    }
    fn ask(&mut self, w: Wanted, from: &Reading) -> bool {
        let (wide, high) = sides(w.within);
        let bytes = wide as usize * high as usize * 2;
        loop {
            let used: usize = self.all.iter().map(|p| p.bytes).sum();
            let free = (0..super::notes::PICTURE).map(Tex::page).find(|t| self.all.iter().all(|p| p.tex != *t));
            if let (Some(tex), true) = (free, used + bytes <= MOST) {
                self.all.push(Pic { want: w, tex, bytes, state: State::Asked, seen: self.frame, over: 0.0 });
                from.ask(Ask::Picture(w));
                return true;
            }
            let old = self.all.iter().enumerate().filter(|(_, p)| p.seen != self.frame);
            let Some((i, _)) = old.min_by_key(|(_, p)| p.seen) else { return false };
            self.drop_one(i);
        }
    }
    fn drop_one(&mut self, i: usize) {
        let p = self.all.remove(i);
        if matches!(p.state, State::Ready(_)) || matches!(p.state, State::Coming(_, n) if n > 0) {
            self.gone.push(p.tex);
        }
    }
    pub fn came(&mut self, w: Wanted, l: Res<Laid>) {
        let waits = |p: &&mut Pic| p.want == w && matches!(p.state, State::Asked);
        let Some(p) = self.all.iter_mut().find(waits) else { return };
        p.state = match l {
            Ok(l) => {
                let (wide, high) = sides(l.size);
                p.bytes = wide as usize * high as usize * 2;
                State::Coming(l, 0)
            }
            Err(e) => State::Bad(e),
        };
    }
    /// The one who was asked has forgotten it: the card was away.
    pub fn ask_again(&mut self) {
        self.all.retain(|p| !matches!(p.state, State::Asked));
    }
    /// The best there is of a picture, at any size
    pub fn get(&self, id: u32) -> Option<Sprite> {
        let ready = self.all.iter().filter(|p| p.want.id == id).filter_map(|p| match p.state {
            State::Ready((w, h)) => Some(Sprite { tex: p.tex, x: 0, y: 0, w, h, scale: 1 }),
            _ => None,
        });
        ready.max_by_key(|s| s.w)
    }
    pub fn bad(&self, id: u32) -> Option<Error> {
        let of = |p: &Pic| if let State::Bad(e) = p.state { Some(e) } else { None };
        self.all.iter().filter(|p| p.want.id == id).find_map(of)
    }
    /// How much of what `get` gives is to be seen: 1 is all of it.
    pub fn over(&self, id: u32) -> f32 {
        let ready = self.all.iter().filter(|p| p.want.id == id && matches!(p.state, State::Ready(_)));
        ready.map(|p| p.over).fold(0.0, f32::max)
    }
    /// Some of them are on their way into the texture, or come over what was there before.
    pub fn moves(&mut self, dt: f32) -> bool {
        let mut moves = false;
        for p in &mut self.all {
            match p.state {
                State::Coming(..) => moves = true,
                State::Ready(_) => moves |= kit::toward(&mut p.over, 1.0, dt, 0.15),
                _ => {}
            }
        }
        moves
    }
    pub fn clear(&mut self) {
        while !self.all.is_empty() {
            self.drop_one(0);
        }
    }
    pub fn leave(&mut self) {
        self.clear();
        self.over = true;
    }
    pub fn uploads(&mut self, out: &mut Vec<Upload>) {
        out.extend(self.gone.drain(..).map(|tex| Upload { tex, what: Fill::Drop }));
        if self.over {
            return;
        }
        let Some(p) = self.all.iter_mut().find(|p| matches!(p.state, State::Coming(..))) else { return };
        let State::Coming(l, at) = &mut p.state else { return };
        let (wide, high) = ((l.size.0 as usize).next_multiple_of(8), (l.size.1 as usize).next_multiple_of(8));
        if *at == 0 {
            let (w, h) = sides(l.size);
            out.push(Upload { tex: p.tex, what: Fill::Make { w, h, clear: false, smooth: true } });
        }
        let rows = ROWS.min(high - *at);
        let tiles = l.tiles.get(*at * wide * 2..(*at + rows) * wide * 2).unwrap_or_default().to_vec();
        out.push(Upload {
            tex: p.tex,
            what: Fill::Part { x: 0, y: *at as u16, w: wide as u16, h: rows as u16, tiles },
        });
        *at += rows;
        if *at >= high {
            p.state = State::Ready(l.size);
        }
    }
}
/// The largest rectangle with the shape of a picture in the middle of another one
pub fn fit((w, h): (u16, u16), into: Rect) -> Rect {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (into.w / w).min(into.h / h);
    let (w, h) = (libm::roundf(w * k).max(1.0), libm::roundf(h * k).max(1.0));
    Rect::new(into.x + libm::floorf((into.w - w) / 2.0), into.y + libm::floorf((into.h - h) / 2.0), w, h)
}
