// SPDX-License-Identifier: GPL-3.0-only
//! The sheet of stickers and own stamps
use super::{
    canvas::{rgb, PAINT},
    easel::chip,
};
use crate::{
    kit::{self, Did, Hand, Press},
    work::{self, Asked},
};
use alloc::{string::String, sync::Arc, vec, vec::Vec};
use ft_base::{Files, Res};
use ft_draw::{Blend, Fill, Rect, Rgba, Tex, Upload};
use ft_drawer::{page, stamps, store::Place};
use ft_view::{input::Phase, Intent, Keys};

/// Width, height, points
pub type Stamp = (usize, usize, Vec<u16>);
/// Points as letters, a blank line between two of them: the ones of the DSi edition
const FILE: &str = include_str!("stamps.txt");
fn ink(c: u8) -> u16 {
    PAINT
        | match c {
            b'B' => rgb(50, 110, 210),
            b'G' => rgb(76, 170, 90),
            b'K' => rgb(30, 30, 40),
            b'L' => rgb(120, 200, 150),
            b'N' => rgb(132, 84, 48),
            b'O' => rgb(248, 140, 48),
            b'P' => rgb(255, 184, 206),
            b'R' => rgb(220, 52, 60),
            b'S' => rgb(150, 214, 246),
            b'W' => rgb(255, 255, 255),
            b'Y' => rgb(252, 214, 70),
            _ => return 0,
        }
}
pub(crate) fn printed() -> impl Iterator<Item = Stamp> {
    FILE.split("\n\n").map(|s| {
        let w = s.lines().next().map_or(0, str::len);
        let px: Vec<u16> = s.bytes().filter(|&b| b != b'\n').map(ink).collect();
        (w, px.len() / w.max(1), px)
    })
}
/// The one that a new hand finds: a star
pub fn first() -> Arc<Stamp> {
    Arc::new(printed().next().unwrap_or((1, 1, vec![0])))
}
/// Keeps one for the next drawings.
pub fn save(out: &mut Vec<Intent>, (w, h, px): Stamp) -> Asked<Res<()>> {
    work::write(out, move |card, _| {
        let flat = px.iter().map(|v| if v & PAINT == 0 { 0 } else { *v }).collect();
        stamps::save(card, None, &page::Page { w, h, flat, ..Default::default() }).map(drop)
    })
}

const ACROSS: usize = 7;
const DOWN: usize = 4;
const ALL: usize = ACROSS * DOWN;
const SHEET: Rect = Rect::new(9.0, 8.0, 302.0, 186.0);
const CELL: (f32, f32) = (42.0, 37.0);
const FIRST: (f32, f32) = (SHEET.x + 4.0, SHEET.y + 4.0);
const PRINTED: Rect = Rect::new(18.0, 162.0, 88.0, kit::HIGH);
const OWN: Rect = Rect::new(114.0, 162.0, 88.0, kit::HIGH);
/// Points of a place in the picture of all of them
const SIDE: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
enum On {
    Stamp(usize),
    Printed,
    Own,
    Beside,
}
type Names = Vec<(Place, String)>;
pub enum Order {
    Took(Arc<Stamp>),
    /// One of one's own was held: it may go.
    Held(String),
}
pub struct Stamps {
    pub open: bool,
    t: f32,
    own: bool,
    from: usize,
    names: Names,
    names_known: bool,
    list: Option<Asked<Res<Names>>>,
    reads: Option<Asked<Res<Vec<Option<Stamp>>>>>,
    shown: Vec<Option<Arc<Stamp>>>,
    press: Press<On>,
    round: kit::Chosen<bool>,
    /// Places whose picture is not on the chip yet, and whether there is one at all
    fresh: Vec<usize>,
    made: bool,
}
impl Default for Stamps {
    fn default() -> Stamps {
        Stamps {
            open: false,
            t: 0.0,
            own: false,
            from: 0,
            names: Vec::new(),
            names_known: false,
            list: None,
            reads: None,
            shown: Vec::new(),
            press: Press::default(),
            round: kit::Chosen::new(Some(false)),
            fresh: Vec::new(),
            made: false,
        }
    }
}
fn names(card: &dyn Files) -> Res<Names> {
    let mut all = Vec::new();
    for place in [Place::Ctr, Place::Dsi] {
        let mut some = stamps::list(card, place)?;
        some.sort_unstable_by(|a, b| b.cmp(a));
        all.extend(some.into_iter().map(|n| (place, n)));
    }
    Ok(all)
}
/// The newest of one's own, for a page that has a sheet of its own
pub(crate) fn own(out: &mut Vec<Intent>, most: usize) -> Asked<Res<Vec<Stamp>>> {
    let mut left: Option<Names> = None;
    let mut got = Vec::new();
    work::steps(out, move |card| {
        let Some(some) = &mut left else {
            let mut all = names(card)?;
            all.truncate(most);
            all.reverse();
            left = Some(all);
            return Ok(None);
        };
        let Some((place, name)) = some.pop() else { return Ok(Some(core::mem::take(&mut got))) };
        got.extend(dots(card, place, &name));
        Ok(None)
    })
}
/// Nothing when the file is damaged
fn dots(card: &dyn Files, place: Place, name: &str) -> Option<Stamp> {
    let p = stamps::read(card, place, name).ok()?;
    Some((p.w, p.h, p.flat.iter().map(|&v| if v < PAINT { 0 } else { v }).collect()))
}
impl Stamps {
    pub fn open(&mut self, out: &mut Vec<Intent>) {
        self.open = true;
        self.again(out);
        self.show(out);
    }
    /// One's own are what is wanted next.
    pub fn own_first(&mut self) {
        if !self.open {
            (self.own, self.from) = (true, 0);
            self.round = kit::Chosen::new(Some(true));
        }
    }
    /// Something was added to them or taken away.
    pub fn again(&mut self, out: &mut Vec<Intent>) {
        if self.open {
            self.list = Some(work::read(out, |card, _| names(card)));
        }
    }
    fn show(&mut self, out: &mut Vec<Intent>) {
        self.reads = None;
        if self.own {
            self.shown.clear();
            let some: Names = self.names.iter().skip(self.from).take(ALL).cloned().collect();
            let (mut i, mut got) = (0, Vec::new());
            if some.is_empty() {
                return;
            }
            self.reads = Some(work::steps(out, move |card| {
                let Some((place, name)) = some.get(i) else { return Ok(Some(core::mem::take(&mut got))) };
                i += 1;
                // one that is damaged leaves its place empty
                got.push(dots(card, *place, name));
                Ok(None)
            }));
        } else {
            self.shown = printed().map(|s| Some(Arc::new(s))).collect();
            self.fresh = (0..self.shown.len()).collect();
        }
    }
    fn turn(&mut self, on: bool, out: &mut Vec<Intent>) {
        let to = if on { self.from + ALL } else { self.from.saturating_sub(ALL) };
        if self.own && to != self.from && to < self.names.len() {
            self.from = to;
            self.show(out);
        }
    }
    fn cell(i: usize) -> Rect {
        let (x, y) = ((i % ACROSS) as f32, (i / ACROSS) as f32);
        Rect::new(FIRST.0 + x * CELL.0, FIRST.1 + y * CELL.1, CELL.0, CELL.1)
    }
    pub fn step(&mut self, dt: f32, hand: &Hand, out: &mut Vec<Intent>) -> (Option<Order>, bool) {
        let mut draw = kit::toward(&mut self.t, self.open as u8 as f32, dt, 0.16);
        if let Some(n) = self.list.as_ref().and_then(|l| l.take()) {
            self.list = None;
            let Ok(n) = n else { return (None, true) };
            draw = true;
            let other = n != self.names || !self.names_known;
            (self.names, self.names_known) = (n, true);
            self.from = if self.from < self.names.len() { self.from } else { 0 };
            if self.own && other {
                self.show(out);
            }
        }
        if let Some(r) = self.reads.as_ref().and_then(|r| r.take()) {
            self.reads = None;
            draw = true;
            self.shown = r.unwrap_or_default().into_iter().map(|s| s.map(Arc::new)).collect();
            self.fresh = (0..self.shown.len()).collect();
        }
        if !self.open {
            return (None, draw);
        }
        let k = &hand.keys;
        if k.down.has(Keys::B | Keys::X | Keys::Y) {
            self.open = false;
            return (None, true);
        }
        if k.again.has(Keys::LEFT | Keys::RIGHT) {
            self.turn(k.again.has(Keys::RIGHT), out);
            draw = true;
        }
        let f = &hand.finger;
        let n = self.shown.len();
        let did = self.press.step(f, |(x, y)| {
            if PRINTED.has(x, y) {
                return Some(On::Printed);
            } else if OWN.has(x, y) {
                return Some(On::Own);
            } else if !SHEET.has(x, y) {
                return Some(On::Beside);
            }
            (0..n).find(|&i| Stamps::cell(i).has(x, y)).map(On::Stamp)
        });
        draw |= self.press.moves(dt) | self.round.moves(dt) | (did != Did::Nothing);
        if f.phase == Phase::Up && (f.at.0 - f.from.0).abs() > 40.0 && SHEET.has(f.from.0, f.from.1) {
            self.turn(f.at.0 < f.from.0, out);
            return (None, true);
        }
        let order = match did {
            Did::Tap(On::Stamp(i)) => self.shown[i].clone().map(|s| {
                self.open = false;
                Order::Took(s)
            }),
            // those of the other edition are only read
            Did::Long(On::Stamp(i)) if self.own => {
                let one = self.names.get(self.from + i).filter(|(place, _)| *place == Place::Ctr);
                one.map(|(_, name)| Order::Held(name.clone()))
            }
            Did::Tap(On::Beside) => {
                self.open = false;
                None
            }
            Did::Tap(on @ (On::Own | On::Printed)) if self.own != (on == On::Own) => {
                self.own = on == On::Own;
                self.from = 0;
                self.round.set(Some(self.own));
                self.show(out);
                None
            }
            _ => None,
        };
        (order, draw)
    }
    pub fn uploads(&mut self, tex: Tex, out: &mut Vec<Upload>) {
        if !self.open && self.t == 0.0 {
            if core::mem::take(&mut self.made) {
                out.push(Upload { tex, what: Fill::Drop });
            }
            return;
        }
        if !core::mem::replace(&mut self.made, true) {
            out.push(Upload { tex, what: Fill::Make { w: 512, h: 256, clear: true, smooth: true } });
        }
        let n = self.fresh.len().min(6);
        for i in self.fresh.drain(..n) {
            let Some(Some(s)) = self.shown.get(i) else { continue };
            let (w, h, px) = &**s;
            let tiles = ft_draw::tiled(SIDE, SIDE, |x, y| if x < *w && y < *h { chip(px[y * w + x]) } else { 0 });
            let (x, y) = ((i % 8 * SIDE) as u16, (i / 8 * SIDE) as u16);
            out.push(Upload { tex, what: Fill::Part { x, y, w: SIDE as u16, h: SIDE as u16, tiles } });
        }
    }
    pub fn leave(&mut self) {
        (self.open, self.t) = (false, 0.0);
    }
    pub fn draw(&self, p: &mut kit::Pen, tex: Tex) {
        if self.t == 0.0 {
            return;
        }
        let up = libm::roundf((1.0 - kit::ease(self.t)) * 200.0);
        p.l.clip(Some(Rect::new(0.0, 0.0, 320.0, 200.0)));
        kit::paper(p, SHEET.moved(0.0, up), kit::Stock::White, kit::Ruling::Plain, 0.0);
        for (i, s) in self.shown.iter().enumerate() {
            let Some(s) = s else { continue };
            if self.fresh.contains(&i) {
                continue;
            }
            let (w, h) = (s.0 as f32, s.1 as f32);
            let k = (34.0 / w.max(h)).min(1.0);
            let feel = self.press.feel(On::Stamp(i)).t;
            let (x, y) = Stamps::cell(i).moved(0.0, up).middle();
            let (x, y) = (libm::roundf(x - w * k / 2.0), libm::roundf(y - h * k / 2.0));
            let (u, v) = ((i % 8 * SIDE) as f32, (i / 8 * SIDE) as f32);
            let uv = [(u, v), (u + w, v), (u, v + h), (u + w, v + h)];
            let to = |d: f32| {
                let r = Rect::new(x, y - 2.0 * feel, w * k, h * k).moved(d, d);
                [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
            };
            // a sticker is a little thicker than its sheet
            let shade = Rgba([40, 34, 24, 70]);
            p.l.quad(tex, Blend::Alpha, to(1.0 + 2.0 * feel), uv, [shade; 4], [0.0; 4]);
            p.l.quad(tex, Blend::Alpha, to(0.0), uv, [Rgba::WHITE; 4], [0.0; 4]);
        }
        if self.own && self.shown.is_empty() && self.names_known && self.names.is_empty() {
            let s = p.tr("아직 없음", "None yet");
            p.hand((SHEET.x + 24.0, SHEET.y + 50.0 + up), -0.03, 200.0, kit::PENCIL, s);
        }
        // tr(My own): stamps that one has made
        let (a, b) = (p.tr("스티커", "Stickers"), p.tr("내 것", "My own"));
        let r = |on| self.round.round(on);
        kit::button_with(p, PRINTED.moved(0.0, up), a, self.press.feel(On::Printed), r(false));
        kit::button_with(p, OWN.moved(0.0, up), b, self.press.feel(On::Own), r(true));
        if self.own && self.names.len() > ALL {
            let n = alloc::format!("{}/{}", self.from / ALL + 1, self.names.len().div_ceil(ALL));
            let at = Rect::new(232.0, 162.0 + up, 60.0, kit::HIGH);
            p.t.label(p.l, ft_draw::Font::Small, at, ft_draw::Align::Right, kit::FAINT, &n);
        }
        p.l.clip(None);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn stickers_are_whole() {
        let all: Vec<_> = super::printed().collect();
        assert_eq!(all.len(), 26);
        assert!(all.iter().all(|s| s.0 * s.1 == s.2.len() && s.0 <= 48 && s.1 <= 48));
    }
}
