// SPDX-License-Identifier: GPL-3.0-only
//! The picture that is looked at: `ft_photo::Viewer` says what has to be read and where it lies, this gives the reading away,
//! brings what comes back into textures, a band at a time, and draws it for both screens. Two large textures take turns, so that
//! the next print already lies under the one that is pushed away. Until a picture is here its small print stands for it, enlarged.
use super::{
    film::Film,
    lay::{without_bars, Laying},
    prints::{self, Prints, Small},
};
use crate::{
    kit::Askew,
    work::{self, Asked},
};
use alloc::{string::String, sync::Arc, vec::Vec};
use core::sync::atomic::{AtomicBool, Ordering};
use ft_base::{Error, Files, Res};
use ft_draw::{Blend, Fill, List, Rect, Rgba, Tex, Upload};
use ft_photo::{Answer, Info, Job, Key, Layer, Marks, Request, Viewer};
use ft_view::Intent;

/// Corners upper left, upper right, lower left, lower right, as `List` wants them
pub type Four = [(f32, f32); 4];
/// Memory for the list of names, what was read and the reading itself
pub const LIMIT: usize = 3200 << 10;
const SHEETS: [Tex; 2] = [Tex::page(1), Tex::page(2)];
const RIGHT: Tex = Tex::page(3);
const FILM: Tex = Tex::page(4);
const TILES: u16 = 5;
const POOL: usize = 10;
/// Rows that go into a texture with one frame. All of them are 0.8 MB at most, which takes the old console several milliseconds.
const BAND: usize = 128;
/// The whole upper screen
const TOP: Rect = Rect::new(0.0, 0.0, 400.0, 240.0);
/// With less depth than this both eyes get the same picture.
const FLAT: f32 = crate::DEPTH;

/// What lies in a texture, or is on its way into it
#[derive(Clone, Copy, PartialEq)]
struct Laid {
    key: Key,
    size: (u16, u16),
    rows: usize,
}
impl Laid {
    fn whole(&self) -> bool {
        self.rows >= self.size.1 as usize
    }
}
/// What was read, and the small print that came out beside it
type Got = (Answer, Option<Small>, Option<Arc<Marks>>);
/// Picture, eye, and where the rows of its file begin
type Marked = (usize, bool, Arc<Marks>);
struct Pull {
    stop: Arc<AtomicBool>,
    req: Request,
    asked: Asked<Res<Got>>,
    /// Nobody wants it any more, but the worker may still be at it.
    stopped: bool,
}
/// A picture that is pushed away from the one under it
#[derive(Clone, Copy)]
pub struct Away {
    sheet: usize,
    top: Four,
    low: Four,
    /// Where the hand had pushed it, and to which side it goes
    from: f32,
    side: f32,
    t: f32,
}
pub struct Look {
    pub viewer: Viewer,
    pull: Option<Pull>,
    sheets: [Option<Laid>; 2],
    right: Option<Laid>,
    tiles: [Option<Laid>; POOL],
    /// Of the pictures that were read last: what a closer look needs begins there.
    marks: Vec<Marked>,
    made: u32,
    gone: u32,
    pub film: Film,
    away: Option<Away>,
    /// Frames until the card is asked again after it did not answer
    rest: u32,
    pub trouble: Option<Error>,
    /// Something was put into a texture, which can be seen from the next frame on.
    news: bool,
    /// How much of the picture has come out on the paper
    pub seen: f32,
    pub waiting: crate::kit::PhotoWait,
}
impl Look {
    pub fn new(viewer: Viewer) -> Look {
        Look {
            viewer,
            pull: None,
            sheets: [None; 2],
            right: None,
            tiles: [None; POOL],
            marks: Vec::new(),
            made: 0,
            gone: 0,
            film: Film::on(FILM),
            away: None,
            rest: 0,
            trouble: None,
            news: false,
            seen: 0.0,
            waiting: Default::default(),
        }
    }
    /// To another picture. `from`: how far the hand has pushed this one already; `None`: it is only laid aside.
    pub fn go(&mut self, by: i32, from: Option<f32>) {
        let before = self.viewer.index();
        let place = (self.corners(false, false), self.corners(true, false));
        self.away = None;
        if let (Some(from), Some(sheet), (Some(top), Some(low))) = (from, self.shown(before), place) {
            self.away = Some(Away { sheet, top, low, from, side: -by.signum() as f32, t: 0.0 });
        }
        self.film.leave();
        self.viewer.advance(by);
        self.trouble = None;
        if self.viewer.index() == before {
            self.away = None;
        } else {
            self.waiting = Default::default();
            self.seen = if self.shown(self.viewer.index()).is_some() { 1.0 } else { 0.0 };
        }
    }
    pub fn turns(&self) -> bool {
        self.away.is_some()
    }
    pub fn path(&self) -> &str {
        &self.viewer.current().path
    }
    pub fn info(&self) -> Option<Info> {
        self.viewer.info()
    }
    /// It cannot be shown, and why
    pub fn error(&self) -> Option<Error> {
        self.viewer.error().or(self.trouble)
    }
    /// The picture is on the paper, if only its small one.
    pub fn is_here(&self) -> bool {
        self.shown(self.viewer.index()).is_some()
    }
    /// Something is being read for it.
    pub fn reads(&self) -> bool {
        self.pull.is_some()
    }
    /// True as long as there is something new to be seen.
    pub fn step(
        &mut self,
        dt: f32,
        depth: f32,
        large: bool,
        zooming: bool,
        prints: &mut Prints,
        out: &mut Vec<Intent>,
    ) -> bool {
        let mut moves = core::mem::take(&mut self.news);
        if self.is_here() && self.seen < 1.0 {
            self.seen = (self.seen + dt / 0.25).min(1.0);
            moves = true;
        }
        if let Some(a) = &mut self.away {
            a.t += dt / 0.24;
            if a.t >= 1.0 {
                self.away = None;
            }
            moves = true;
        }
        let stereo = large && depth >= FLAT;
        self.viewer.stereo(stereo, self.viewer.shift());
        self.rest = self.rest.saturating_sub(1);
        self.answer(prints);
        // Don't start decoding a tile whose source span changes again next frame.
        if self.pull.is_none() && self.rest == 0 && !self.waits(large, zooming, prints) {
            self.ask(out);
        }
        if large && self.is_here() && self.away.is_none() {
            let path = &self.viewer.current().path;
            moves |= self.film.step(path, self.viewer.info(), dt, out);
        }
        moves | self.viewer.changed()
    }
    /// Small prints that come at once go before a large picture, and while the prints lie there all of those in sight go before the
    /// large pictures of the neighbours.
    fn waits(&self, large: bool, zooming: bool, prints: &Prints) -> bool {
        let Some(k) = self.viewer.next() else { return false };
        match k.layer {
            Layer::Preview => prints.hurries() || !large && k.index != self.viewer.index() && prints.lacks(),
            Layer::Detail(..) => zooming,
            _ => false,
        }
    }
    fn ask(&mut self, out: &mut Vec<Intent>) {
        let Some(req) = self.viewer.request(false) else { return };
        let path = self.viewer.photos()[req.key.index].path.clone();
        let of = |m: &&Marked| (m.0, m.1) == (req.key.index, req.key.right);
        let marks = self.marks.iter().find(of).map(|m| m.2.clone());
        let stop = Arc::new(AtomicBool::new(false));
        let mut read = Read { stop: stop.clone(), path, req, job: None, lay: None, marks };
        self.pull = Some(Pull { stop, req, asked: work::steps(out, move |card| read.step(card)), stopped: false });
    }
    fn answer(&mut self, prints: &mut Prints) {
        let Some(p) = &mut self.pull else { return };
        if !p.stopped && !self.viewer.still_wanted(p.req) {
            p.stopped = true;
            p.stop.store(true, Ordering::Relaxed);
            p.asked.stop();
        }
        let Some(answer) = p.asked.take() else { return };
        let answer = match answer {
            Err(e @ (Error::Io(_) | Error::NoMemory | Error::Stopped)) if !p.stopped => {
                (self.trouble, self.rest, self.news) = (Some(e), 90, true);
                Err(Error::Stopped)
            }
            Ok((a, small, marks)) => {
                (self.trouble, self.news) = (None, true);
                if let Some(m) = marks {
                    let (key, now) = (p.req.key, self.viewer.index());
                    if self.marks.len() >= 6 {
                        let old = self.marks.iter().position(|m| m.0 != now).unwrap_or(0);
                        self.marks.remove(old);
                    }
                    self.marks.push((key.index, key.right, m));
                }
                if let Some(s) = small {
                    prints.put(&self.viewer.photos()[p.req.key.index].path, s);
                }
                Ok(a)
            }
            Err(e) => Err(e),
        };
        self.viewer.accept(p.req, answer);
        self.pull = None;
    }
    /// The large texture in which this picture can be seen
    fn shown(&self, index: usize) -> Option<usize> {
        let on = |layer| {
            let has = |s: &Option<Laid>| s.is_some_and(|s| s.key.index == index && s.key.layer == layer && s.whole());
            self.sheets.iter().position(has)
        };
        on(Layer::Preview).or_else(|| on(Layer::Thumbnail))
    }

    pub fn uploads(&mut self, large: bool, out: &mut Vec<Upload>) {
        for i in 0..16 {
            if self.gone & 1 << i != 0 {
                out.push(Upload { tex: Tex::page(i), what: Fill::Drop });
            }
        }
        self.made &= !core::mem::take(&mut self.gone);
        self.film.uploads(out);
        let now = self.viewer.index();
        let shown = self.shown(now);
        let made = &mut self.made;
        let mut make = |tex: Tex, w, h, out: &mut Vec<Upload>| {
            let bit = 1 << (tex.0 - Tex::page(0).0);
            if *made & bit == 0 {
                *made |= bit;
                out.push(Upload { tex, what: Fill::Make { w, h, clear: false, smooth: true } });
            }
        };
        // the picture itself, then the one that will be asked for next
        let count = self.viewer.photos().len() as i64;
        let next = (now as i64 + self.viewer.facing() as i64).rem_euclid(count) as usize;
        for index in [now, next] {
            let Some((layer, pixels, _)) = self.viewer.beside(index) else { continue };
            let key = Key { index, right: false, layer };
            let taken = |i: usize| self.away.is_some_and(|a| a.sheet == i) || index != now && shown == Some(i);
            let i = match self.sheets.iter().position(|s| s.is_some_and(|s| s.key == key)) {
                Some(i) if self.sheets[i].is_some_and(|s| s.whole()) => continue,
                Some(i) => i,
                // what is seen stays until the better one is there
                None => match (0..2).find(|&i| !taken(i) && shown != Some(i)) {
                    Some(i) => i,
                    None => continue,
                },
            };
            let s = self.sheets[i].get_or_insert(Laid { key, size: (0, 0), rows: 0 });
            if s.key != key {
                *s = Laid { key, size: (0, 0), rows: 0 };
            }
            make(SHEETS[i], 1024, 512, out);
            band(SHEETS[i], s, pixels.w, pixels.h, &pixels.rgb, out);
            self.news = true;
            return;
        }
        if !large || self.away.is_some() {
            return;
        }
        // the other eye, and what a closer look brings
        let (right, tiles, mut news) = (&mut self.right, &mut self.tiles, false);
        let viewer = &self.viewer;
        let mut wanted = [false; POOL];
        for eye in [false, true] {
            viewer.pieces(false, eye, |p| {
                let tile = matches!(p.key.layer, Layer::Tile(..) | Layer::Detail(..));
                if let Some(i) = tiles.iter().position(|t| t.is_some_and(|t| t.key == p.key)) {
                    wanted[i] = true;
                } else if !tile && p.key.right && !news && right.is_none_or(|r| r.key != p.key || !r.whole()) {
                    let r = right.get_or_insert(Laid { key: p.key, size: (0, 0), rows: 0 });
                    if r.key != p.key {
                        *r = Laid { key: p.key, size: (0, 0), rows: 0 };
                    }
                    make(RIGHT, 512, 256, out);
                    band(RIGHT, r, p.pixels.w, p.pixels.h, &p.pixels.rgb, out);
                    news = true;
                }
            });
        }
        for eye in [false, true] {
            viewer.pieces(false, eye, |p| {
                let fits = |k: &Key| viewer.current_tile(k.layer);
                if news || !fits(&p.key) || tiles.iter().flatten().any(|t| t.key == p.key) {
                    return;
                }
                // one that nobody needs, or one of another scale
                let other = |t: &Option<Laid>| t.is_some_and(|t| !fits(&t.key));
                let free = (0..POOL).find(|&i| !wanted[i]).or_else(|| tiles.iter().rposition(other));
                let Some(i) = free else { return };
                let mut t = Laid { key: p.key, size: (0, 0), rows: 0 };
                let tex = Tex::page(TILES + i as u16);
                make(tex, 256, 256, out);
                while !t.whole() || t.size.1 == 0 {
                    band(tex, &mut t, p.pixels.w, p.pixels.h, &p.pixels.rgb, out);
                }
                (tiles[i], news) = (Some(t), true);
            });
        }
        self.news |= news;
    }
    /// What only a close look needs goes back.
    pub fn away_from_eyes(&mut self) {
        self.film.leave();
        self.right = None;
        self.tiles = [None; POOL];
        let close = ((1u32 << (TILES + POOL as u16)) - (1 << TILES)) | (1 << 3);
        self.gone |= self.made & close;
    }
    pub fn leave(&mut self) {
        if let Some(p) = &self.pull {
            p.stop.store(true, Ordering::Relaxed);
            p.asked.stop();
        }
        self.film.leave();
        (self.sheets, self.right, self.tiles) = ([None; 2], None, [None; POOL]);
        self.gone |= self.made;
    }

    /// Where the picture lies: as it is seen at the moment, on the upper or the lower screen
    pub fn corners(&self, lower: bool, right: bool) -> Option<Four> {
        self.viewer.place(lower, right).map(|[a, b, c, d]| [a, b, d, c].map(|p| (p[0], p[1])))
    }
    /// The picture that is looked at with its corners there, all of it. False: it is not here yet.
    pub fn draw_at(&self, l: &mut List, at: Four, lean: f32) -> bool {
        self.draw_sheet(l, self.viewer.index(), turned(at, lean), None, Rgba::WHITE.fade(self.seen))
    }
    /// Another one than that: large if it is still here, or its small print. False: neither.
    pub fn draw_other(&self, l: &mut List, prints: &Prints, index: usize, at: Four, lean: f32) -> bool {
        self.draw_sheet(l, index, turned(at, lean), None, Rgba::WHITE) || self.draw_small(l, prints, index, at, lean)
    }
    fn draw_sheet(&self, l: &mut List, index: usize, at: Four, z: Option<(f32, f32)>, c: Rgba) -> bool {
        if index == self.viewer.index() && self.film.runs() {
            cut(l, FILM, self.film.size(), at, z, c);
            return true;
        }
        let Some(i) = self.shown(index) else { return false };
        let Some(s) = self.sheets[i] else { return false };
        cut(l, SHEETS[i], s.size, at, z, c);
        true
    }
    /// The small print in the place of the picture. False: it is not here either.
    pub fn draw_small(&self, l: &mut List, prints: &Prints, index: usize, at: Four, lean: f32) -> bool {
        let Some(s) = self.viewer.photos().get(index).and_then(|p| prints.picture(&p.path)) else { return false };
        // it was laid upright when it was made; the corners are those of the picture as it lies in the file
        let r = bounds(at);
        let [a, b, c, d] = turned([(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)], lean);
        let mut to = [a, b, d, c];
        if index == self.viewer.index() {
            to.rotate_left(self.viewer.rotation() as usize);
        }
        let (x, y, w, h) = (s.x as f32 + 0.5, s.y as f32 + 0.5, s.w as f32 - 1.0, s.h as f32 - 1.0);
        let from = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
        l.quad(s.tex, Blend::Solid, [to[0], to[1], to[3], to[2]], from, [Rgba::WHITE; 4], [0.0; 4]);
        true
    }
    /// The upper screen: `push`, how far the hand has pushed it to the side
    pub fn draw_top(&self, l: &mut List, depth: f32, push: f32, prints: &Prints) {
        let c = Rgba::WHITE.fade(self.seen);
        if self.away.is_some() || push != 0.0 {
            if self.away.is_none() {
                self.draw_neighbour(l, push, prints, |i| fit(i, TOP));
            }
            self.draw_plain(l, push, c);
            if let Some(a) = self.away {
                self.draw_away(l, a, a.top, 400.0);
            }
            return;
        }
        let right = Key { index: self.viewer.index(), right: true, layer: Layer::Preview };
        let two = depth >= FLAT && self.right.is_some_and(|r| r.key == right && r.whole());
        if !two {
            self.draw_plain(l, 0.0, c);
            return;
        }
        for eye in [false, true] {
            let Some(at) = self.corners(false, eye) else { return };
            // both eyes are drawn from the same list: each picture lies so far aside and so deep that it fills the screen for one
            // of them and begins behind its edge for the other
            let z = (2.0 * SIDE / depth, if eye { -SIDE } else { SIDE });
            if eye {
                cut(l, RIGHT, self.right.map_or((0, 0), |r| r.size), at, Some(z), c);
            } else {
                self.draw_sheet(l, self.viewer.index(), at, Some(z), c);
            }
            self.draw_tiles(l, eye, Some(z));
        }
    }
    fn draw_plain(&self, l: &mut List, push: f32, c: Rgba) {
        let Some(at) = self.corners(false, false) else { return };
        let at = if push == 0.0 { at } else { at.map(|(x, y)| (x + push, y)) };
        if push != 0.0 {
            // it lies on the one that comes out from under it
            dark_side(l, at);
        }
        if self.draw_sheet(l, self.viewer.index(), at, None, c) && push == 0.0 && !self.film.runs() {
            self.draw_tiles(l, false, None);
        }
    }
    fn draw_tiles(&self, l: &mut List, eye: bool, z: Option<(f32, f32)>) {
        self.viewer.pieces(false, eye, |p| {
            if let Some(i) = self.tiles.iter().position(|t| t.is_some_and(|t| t.key == p.key)) {
                let [a, b, c, d] = p.corners.map(|p| (p[0], p[1]));
                cut(l, Tex::page(TILES + i as u16), (p.pixels.w, p.pixels.h), [a, b, d, c], z, Rgba::WHITE);
            }
        });
    }
    /// The one that is pushed away over `wide` points
    fn draw_away(&self, l: &mut List, a: Away, at: Four, wide: f32) {
        let Some(s) = self.sheets[a.sheet] else { return };
        let x = a.from + (a.side * (wide + 12.0) - a.from) * crate::kit::ease(a.t);
        let to = at.map(|(u, v)| (u + x, v));
        dark_side(l, to);
        cut(l, SHEETS[a.sheet], s.size, to, None, Rgba::WHITE);
    }
    /// The picture that comes out from under the pushed one
    fn draw_neighbour(&self, l: &mut List, push: f32, prints: &Prints, place: impl Fn(&Info) -> Four) {
        let count = self.viewer.photos().len() as i64;
        let by = if push < 0.0 { 1 } else { -1 };
        let index = (self.viewer.index() as i64 + by).rem_euclid(count) as usize;
        if index == self.viewer.index() {
            return;
        }
        if let Some(i) = self.viewer.info_of(index) {
            self.draw_other(l, prints, index, place(&i), 0.0);
        }
    }
    /// The lower screen: the print of what is above, in `room`
    pub fn draw_low(&self, l: &mut List, room: Rect, push: f32, prints: &Prints, paper: impl Fn(&mut List, Four)) {
        if push != 0.0 && self.away.is_none() {
            self.draw_neighbour_low(l, room, push, prints, &paper);
        }
        let plain = fit_size(400, 300, room);
        let at = self.corners(true, false).unwrap_or(plain).map(|(x, y)| (x + push, y));
        paper(l, at);
        if self.seen < 1.0 {
            self.draw_small(l, prints, self.viewer.index(), at, 0.0);
        }
        self.draw_sheet(l, self.viewer.index(), at, None, Rgba::WHITE.fade(self.seen));
        if let Some(a) = self.away {
            let x = a.from + (a.side * 340.0 - a.from) * crate::kit::ease(a.t);
            let at = a.low.map(|(u, v)| (u + x, v));
            paper(l, at);
            if let Some(s) = self.sheets[a.sheet] {
                cut(l, SHEETS[a.sheet], s.size, at, None, Rgba::WHITE);
            }
        }
    }
    fn draw_neighbour_low(
        &self,
        l: &mut List,
        room: Rect,
        push: f32,
        prints: &Prints,
        paper: &impl Fn(&mut List, Four),
    ) {
        let count = self.viewer.photos().len() as i64;
        let by = if push < 0.0 { 1 } else { -1 };
        let index = (self.viewer.index() as i64 + by).rem_euclid(count) as usize;
        if index != self.viewer.index() {
            let at = self.viewer.info_of(index).map_or(fit_size(400, 300, room), |i| fit(&i, room));
            paper(l, at);
            self.draw_other(l, prints, index, at, 0.0);
        }
    }
}
/// Points that the pictures of two eyes lie apart to both sides
const SIDE: f32 = 200.0;

/// The next rows of tiles for a texture
fn band(tex: Tex, s: &mut Laid, w: u16, h: u16, tiles: &[u8], out: &mut Vec<Upload>) {
    let wide = w.next_multiple_of(8);
    let (from, high) = (s.rows, (h.next_multiple_of(8) as usize - s.rows).min(BAND));
    let row = wide as usize * 2;
    s.size = (w, h);
    s.rows += high.max(8);
    if let Some(t) = tiles.get(from * row..(from + high) * row) {
        let what = Fill::Part { x: 0, y: from as u16, w: wide, h: high as u16, tiles: t.into() };
        out.push(Upload { tex, what });
    }
}
/// Where a picture lies that fits into `room`, held as it was taken
pub fn fit(i: &Info, room: Rect) -> Four {
    let [w, h] = i.size();
    let [a, b, d, c] = fit_size(w, h, room);
    let r = Rect::new(a.0, a.1, b.0 - a.0, d.1 - a.1);
    debug_assert!(c.0 >= a.0);
    [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|(x, y)| {
        let [u, v] = i.upright([x, y]);
        (r.x + u * r.w, r.y + v * r.h)
    })
}
pub fn fit_size(w: u16, h: u16, room: Rect) -> Four {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (room.w / w).min(room.h / h).min(4.0);
    let (w, h) = (w * k, h * k);
    let (x, y) = (room.x + (room.w - w) / 2.0, room.y + (room.h - h) / 2.0);
    [(x, y), (x + w, y), (x, y + h), (x + w, y + h)]
}
/// The box round four corners
pub fn bounds(at: Four) -> Rect {
    let (x, y) = (at[0].0.min(at[3].0), at[0].1.min(at[3].1));
    Rect::new(x, y, (at[3].0 - at[0].0).abs(), (at[3].1 - at[0].1).abs())
}
/// The corners turned round the middle of what they hold
pub fn turned(at: Four, angle: f32) -> Four {
    if angle == 0.0 {
        return at;
    }
    let r = bounds(at);
    let mid = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let on = Askew::new(mid, angle);
    at.map(|(x, y)| on.at(x - mid.0, y - mid.1))
}
/// The shade of a print that slides over another one
fn dark_side(l: &mut List, at: Four) {
    let r = bounds(at);
    for (x, w) in [(r.x - 7.0, 7.0), (r.x + r.w, 7.0)] {
        let (a, b) = (Rgba::hex(0).fade(0.0), Rgba::hex(0).fade(0.4));
        let (a, b) = if x < r.x { (a, b) } else { (b, a) };
        let to = [(x, r.y), (x + w, r.y), (x, r.y + r.h), (x + w, r.y + r.h)];
        l.quad(Tex::NONE, Blend::Alpha, to, [(0.0, 0.0); 4], [a, b, a, b], [0.0; 4]);
    }
}
/// A picture of `size` points with its corners at `at`, upright or turned by quarters: what of it lies on the upper screen, for a
/// corner reaches no further than 2,047 points. Anything else is drawn whole. `z`: how deep and how far aside, for one eye alone.
fn cut(l: &mut List, tex: Tex, size: (u16, u16), at: Four, z: Option<(f32, f32)>, c: Rgba) {
    let (w, h) = (size.0 as f32, size.1 as f32);
    // from the middle of the first point to the middle of the last one: nothing of what lies beside it in the texture
    let uv = |s: f32, t: f32| (0.5 + s * (w - 1.0), 0.5 + t * (h - 1.0));
    let [a, b, d, _] = at;
    let along = (a.1 - b.1).abs() < 0.01 && (a.0 - d.0).abs() < 0.01;
    let across = (a.0 - b.0).abs() < 0.01 && (a.1 - d.1).abs() < 0.01;
    if !along && !across {
        l.card(tex, at, [uv(0.0, 0.0), uv(1.0, 0.0), uv(0.0, 1.0), uv(1.0, 1.0)], c, [0.0; 4]);
        return;
    }
    let r = bounds(at);
    let (x0, y0) = (r.x.max(TOP.x), r.y.max(TOP.y));
    let (x1, y1) = ((r.x + r.w).min(TOP.w), (r.y + r.h).min(TOP.h));
    if x1 - x0 < 0.1 || y1 - y0 < 0.1 {
        return;
    }
    let part = |p: f32, from: f32, to: f32| ((p - from) / (to - from)).clamp(0.0, 1.0);
    let to = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)];
    let from =
        to.map(
            |(x, y)| {
                if along {
                    uv(part(x, a.0, b.0), part(y, a.1, d.1))
                } else {
                    uv(part(y, a.1, b.1), part(x, a.0, d.0))
                }
            },
        );
    let blend = if c.0[3] == 255 { Blend::Solid } else { Blend::Alpha };
    let (z, side) = z.unwrap_or_default();
    l.quad(tex, blend, to.map(|(x, y)| (x + side, y)), from, [c; 4], [z; 4]);
}

struct Read {
    stop: Arc<AtomicBool>,
    path: String,
    req: Request,
    job: Option<Job>,
    lay: Option<Laying>,
    /// Where the rows of the file begin: for a part of it from an earlier pass, or else from this one
    marks: Option<Arc<Marks>>,
}
impl Read {
    fn step(&mut self, card: &dyn Files) -> Res<Option<Got>> {
        let result = self.next(card);
        if matches!(result, Err(Error::Short | Error::Unsupported(_) | Error::Bad(_) | Error::TooBig))
            && matches!(self.req.key.layer, Layer::Header | Layer::Preview)
            && !self.req.info().is_some_and(|i| matches!(i.kind, ft_photo::Format::Pages))
        {
            self.job = None;
            if let Some(mut f) = ft_image::companion(&self.path).and_then(|p| card.open(&p).ok()) {
                if let Ok(i) = ft_photo::inspect(&mut f, false) {
                    if matches!(i.kind, ft_photo::Format::Pages) {
                        return Ok(Some((Answer::Header(i), None, None)));
                    }
                }
            }
        }
        result
    }
    fn next(&mut self, card: &dyn Files) -> Res<Option<Got>> {
        if let Some(l) = &mut self.lay {
            // three rows of 100 tiles, about 2 ms on the old console (estimated)
            if !(0..3).any(|_| l.step()) {
                return Ok(None);
            }
            let Some(l) = self.lay.take() else { return Ok(None) };
            let (p, small) = l.finish()?;
            let turn = self.req.info().map_or(1, |i| i.orientation);
            // without memory for it there is none, and the picture is here all the same
            let small = small.and_then(|s| s.turned(turn).ok()).map(prints::rimmed);
            return Ok(Some((Answer::Tiles(p), small, self.marks.take())));
        }
        let Some(job) = &mut self.job else {
            let prepared = self
                .req
                .info()
                .filter(|i| matches!(i.kind, ft_photo::Format::Pages))
                .and_then(|_| ft_image::companion(&self.path));
            let mut job = self.req.open(super::picture(card, prepared.as_deref().unwrap_or(&self.path))?)?;
            match self.req.key.layer {
                Layer::Preview => job.mark(None),
                Layer::Tile(..) | Layer::Detail(..) if self.marks.is_some() => job.mark(self.marks.as_deref()),
                _ => {}
            }
            if let Job::Read(l) = &mut job {
                l.cancel_on(self.stop.clone())
            }
            self.job = Some(job);
            return Ok(None);
        };
        if !super::some_steps(job)? {
            return Ok(None);
        }
        let Some(mut job) = self.job.take() else { return Ok(None) };
        self.marks = job.marks().map(Arc::new);
        let p = match job.finish()? {
            Answer::Pixels(p) => p,
            other => return Ok(Some((other, None, None))),
        };
        let p = match (self.req.key.layer, self.req.info()) {
            (Layer::Thumbnail, Some(i)) if i.thumbnail.is_some() => without_bars(p, &i)?,
            _ => p,
        };
        // the other eye has no print of its own, and a part of the picture is none
        let whole = matches!(self.req.key, Key { right: false, layer: Layer::Preview, .. });
        self.lay = Some(match self.req.key.layer {
            Layer::Detail(_, _, turned) => Laying::detail(p, turned)?,
            _ => Laying::new(p, (1024, 512), if whole { prints::MOST } else { 0 })?,
        });
        Ok(None)
    }
}

#[test]
fn a_lost_photo_job_waits_before_trying_again() {
    let photo = ft_photo::Photo { path: "/a.jpg".into(), date: None, bytes: 34 };
    let mut look = Look::new(Viewer::new(alloc::vec![photo], 0, LIMIT).unwrap());
    let mut prints = Prints::on(Tex::page(0));
    look.ask(&mut Vec::new());
    look.answer(&mut prints);
    assert!(look.pull.is_none() && look.rest > 0);
    assert_eq!(look.trouble, Some(Error::Stopped));
    assert!(look.viewer.next().is_some());
}
#[test]
#[ignore]
fn long_prepared_photos() {
    extern crate std;
    use ft_base::Mem;
    use ft_photo::{Format, Photo};
    let dir = std::path::PathBuf::from(std::env::var_os("FT_KINDS").unwrap());
    let page = std::fs::read(dir.join("small.dspg")).unwrap();
    let mut damaged = std::fs::read(dir.join("small.png")).unwrap();
    damaged.truncate(32);
    for (ext, bytes) in [
        ("HEIC", alloc::vec![0;40]),
        ("avif", alloc::vec![0;16]),
        ("png", damaged),
        ("webp", std::fs::read(dir.join("large.webp")).unwrap()),
    ] {
        let card = Mem::new();
        let path = alloc::format!("/photo.{ext}");
        card.put("/photo.DSPG", page.clone());
        card.put(&path, bytes);
        let mut v = Viewer::new(alloc::vec![Photo { path: path.clone(), date: None, bytes: 12 }], 0, LIMIT).unwrap();
        for _ in 0..4 {
            let req = v.request(false).unwrap();
            let mut read = Read { stop: Arc::default(), path: path.clone(), req, job: None, lay: None, marks: None };
            for _ in 0..2000 {
                if let Some((ans, _, _)) = read.step(&card).unwrap() {
                    v.accept(req, Ok(ans));
                    break;
                }
            }
            if v.ready(false) {
                break;
            }
        }
        assert!(v.ready(false), "{ext}");
        assert!(matches!(v.info().unwrap().kind, Format::Pages));
    }
}
