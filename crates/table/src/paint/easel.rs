// SPDX-License-Identifier: GPL-3.0-only
//! A sheet on the desk: the canvas and its pictures for the chip, how near one looks at it, and the pen that draws on it. For
//! every page that draws.
use super::{
    canvas::{paper, paper_at, Canvas, PAINT},
    tools::{shown, Tool, HELD},
};
use crate::{
    art::{paint as art, table},
    kit,
};
use alloc::vec::Vec;
use ft_base::Res;
use ft_draw::{Blend, Fill, Rect, Rgba, Tex, Upload};

/// Tiles of 16 x 16 points in one picture. Long sheets also need the small picture.
const AT_ONCE: usize = 64;
const LONG_AT_ONCE: usize = 36;
pub const VIEW: Rect = Rect::new(0.0, 0.0, 320.0, 200.0);
/// The desk that is seen round a sheet that is moved to its edge
const ROUND: f32 = 10.0;

/// The layers lie in two pictures of their own, and a long sheet in a third one as it is seen from afar.
pub struct Easel {
    pub canvas: Canvas,
    pages: [Tex; 3],
    /// Soft edges, for a sheet that is shown smaller than it is somewhere
    pub smooth: bool,
    made: bool,
    gone: bool,
    /// 1, 2, 4, 8
    zoom: u32,
    /// The point of the sheet in the upper left corner of the view
    at: (f32, f32),
    /// The same as it is seen now, on the way to there
    seen: (f32, f32, f32),
}
impl Easel {
    /// `page`: the first of the three pictures of the page (`Tex::page`) that it uses
    pub fn new(canvas: Canvas, page: u16) -> Easel {
        let mut e = Easel {
            canvas,
            pages: [Tex::page(page), Tex::page(page + 1), Tex::page(page + 2)],
            smooth: false,
            made: false,
            gone: false,
            zoom: 1,
            at: (0.0, 0.0),
            seen: (0.0, 0.0, 1.0),
        };
        e.rest();
        e
    }
    /// Another sheet on the same desk
    pub fn put(&mut self, canvas: Canvas) {
        self.canvas = canvas;
        self.made = false;
        self.rest();
    }
    /// All of it, as large as there is room
    fn rest(&mut self) {
        let (w, h) = (self.canvas.w, self.canvas.h);
        self.zoom = [8, 4, 2].into_iter().find(|z| w * z <= 304 && h * z <= 196).unwrap_or(1) as u32;
        self.at = (0.0, 0.0);
        self.hold();
        self.seen = (self.at.0, self.at.1, self.zoom as f32);
    }
    pub fn zoom(&self) -> u32 {
        self.zoom
    }
    fn is_long(&self) -> bool {
        self.canvas.h > 240
    }
    /// Nearer by one step round a place of the view, and from the nearest back to all of it
    pub fn nearer(&mut self, round: (f32, f32)) {
        let to = if self.zoom >= 8 { 1 } else { self.zoom * 2 };
        self.set_zoom(to, round);
    }
    pub fn farther(&mut self, round: (f32, f32)) {
        self.set_zoom((self.zoom / 2).max(1), round);
    }
    fn set_zoom(&mut self, to: u32, (x, y): (f32, f32)) {
        let on = self.on((x, y));
        self.zoom = to;
        self.at = (on.0 - x / to as f32, on.1 - y / to as f32);
        self.hold();
    }
    /// The lens lies at a place of the view, and the part of the sheet that belongs there comes under it: from edge to edge of
    /// the view it goes over all of the sheet. False when all of it is seen anyway.
    pub fn look(&mut self, (x, y): (f32, f32)) -> bool {
        let (w, h, z) = (self.canvas.w as f32, self.canvas.h as f32, self.zoom as f32);
        if w * z <= VIEW.w && h * z <= VIEW.h {
            return false;
        }
        let (x, y) = (x.clamp(0.0, VIEW.w), y.clamp(0.0, VIEW.h));
        self.at = (x / VIEW.w * w - x / z, y / VIEW.h * h - y / z);
        self.hold();
        true
    }
    /// Moves the sheet under the hand by so many points of the screen.
    pub fn push(&mut self, dx: f32, dy: f32) {
        let z = self.zoom as f32;
        self.at = (self.at.0 - dx / z, self.at.1 - dy / z);
        self.hold();
        self.seen = (self.at.0, self.at.1, z);
    }
    fn hold(&mut self) {
        let z = self.zoom as f32;
        let side = |at: f32, long: usize, room: f32| {
            let (free, round) = (room / z, ROUND / z);
            if long as f32 <= free {
                // whole points of the screen, so that it lies still and sharp
                -libm::roundf((room - long as f32 * z) / 2.0) / z
            } else {
                libm::roundf(at.clamp(-round, long as f32 - free + round) * z) / z
            }
        };
        self.at = (side(self.at.0, self.canvas.w, VIEW.w), side(self.at.1, self.canvas.h, VIEW.h));
    }
    /// True while it comes nearer or goes away.
    pub fn moves(&mut self, dt: f32) -> bool {
        let to = (self.at.0, self.at.1, self.zoom as f32);
        if self.seen == to {
            return false;
        }
        let k = (dt * 16.0).min(1.0);
        let s = &mut self.seen;
        // the edges move evenly: what is held is one part of the width
        *s = (s.0 + (to.0 - s.0) * k, s.1 + (to.1 - s.1) * k, 1.0 / (1.0 / s.2 + (1.0 / to.2 - 1.0 / s.2) * k));
        if (s.0 - to.0).abs() + (s.1 - to.1).abs() < 0.6 / to.2 && (s.2 - to.2).abs() < to.2 * 0.01 {
            *s = to;
        }
        true
    }
    /// The point of the sheet under a place of the lower screen
    pub fn on(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let z = self.zoom as f32;
        (self.at.0 + x / z, self.at.1 + y / z)
    }
    /// Where a point of the sheet is seen on the lower screen
    pub fn from(&self, (x, y): (f32, f32)) -> (f32, f32) {
        ((x - self.seen.0) * self.seen.2, (y - self.seen.1) * self.seen.2)
    }
    /// Where the sheet lies on the lower screen
    pub fn below(&self) -> Rect {
        let (x, y) = self.from((0.0, 0.0));
        Rect::new(x, y, self.canvas.w as f32 * self.seen.2, self.canvas.h as f32 * self.seen.2)
    }
    /// Where it lies on the upper one: all of it, a long sheet half as large
    pub fn above(&self) -> Rect {
        let (w, h) = (self.canvas.w as f32, self.canvas.h as f32);
        let k = if self.is_long() {
            0.5
        } else {
            [6.0, 5.0, 4.0, 3.0, 2.0].into_iter().find(|k| w * k <= 340.0 && h * k <= 212.0).unwrap_or(1.0)
        };
        Rect::new(libm::roundf((400.0 - w * k) / 2.0), libm::roundf((240.0 - h * k) / 2.0), w * k, h * k)
    }
    /// True while more tiles remain for the next frame.
    pub fn uploads(&mut self, out: &mut Vec<Upload>) -> bool {
        if self.gone {
            return false;
        }
        let c = &mut self.canvas;
        if !self.made {
            self.made = true;
            // Even an eight-point stamp is sent in whole 16 x 16 tiles.
            let side = |n: usize| n.next_power_of_two().max(16) as u16;
            let (w, h) = (side(c.w), side(c.h));
            for tex in &self.pages[..2] {
                out.push(Upload { tex: *tex, what: Fill::Make { w, h, clear: true, smooth: self.smooth } });
            }
            if c.h > 240 {
                out.push(Upload {
                    tex: self.pages[2],
                    what: Fill::Make { w: w / 2, h: h / 2, clear: true, smooth: true },
                });
            }
            c.new_picture();
        }
        let (w, h, long) = (c.w, c.h, c.h > 240);
        let mut afar: Vec<(usize, usize)> = Vec::new();
        let pages = self.pages;
        // where nothing is drawn soft edges would take on black: they go over to the white of the paper
        let bare = if self.smooth { 0xFFFE } else { 0 };
        let point = |v: u16| if v & PAINT != 0 { chip(v) } else { bare };
        let more = c.fresh(if long { LONG_AT_ONCE } else { AT_ONCE }, |layer, l, x, y| {
            let tiles = if x + 16 <= w && y + 16 <= h {
                let from = &layer[y * w + x..];
                ft_draw::tiled(16, 16, |i, j| point(from[j * w + i]))
            } else {
                ft_draw::tiled(
                    16,
                    16,
                    |i, j| if x + i < w && y + j < h { point(layer[(y + j) * w + x + i]) } else { 0 },
                )
            };
            out.push(Upload { tex: pages[l], what: Fill::Part { x: x as u16, y: y as u16, w: 16, h: 16, tiles } });
            if long && afar.last() != Some(&(x, y)) {
                afar.push((x, y));
            }
        });
        for (x, y) in afar {
            let (back, front) = (c.layer(0), c.layer(1));
            let tiles = ft_draw::tiled(8, 8, |i, j| {
                let (x, y) = (x + i * 2, y + j * 2);
                let at = |x: usize, y: usize| {
                    let at = y.min(h - 1) * w + x.min(w - 1);
                    if front[at] & PAINT != 0 {
                        front[at]
                    } else {
                        back[at]
                    }
                };
                quarter([at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)])
            });
            out.push(Upload {
                tex: pages[2],
                what: Fill::Part { x: x as u16 / 2, y: y as u16 / 2, w: 8, h: 8, tiles },
            });
        }
        more
    }
    /// The page goes: the next `uploads` gives the pictures back.
    pub fn leave(&mut self, out: &mut Vec<Upload>) {
        if core::mem::take(&mut self.made) {
            let n = if self.is_long() { 3 } else { 2 };
            out.extend(self.pages[..n].iter().map(|&tex| Upload { tex, what: Fill::Drop }));
        }
        self.gone = true;
    }
    /// The lower screen: the sheet as near as it is looked at. `under`: between the paper and the drawing
    pub fn draw_below(&self, p: &mut kit::Pen, under: impl FnOnce(&mut kit::Pen, Rect)) {
        let at = self.below();
        self.board(p, at, 0.0);
        cast(p, at, 1.2, 0.0);
        self.sheet(p, at, 0.0);
        under(p, at);
        for l in (0..2).filter(|l| self.canvas.visible() >> l & 1 != 0) {
            self.layer(p, l, at, 0.0);
        }
    }
    /// Thin lines over the sheet below, for counting points: round every single one when it is near enough
    pub fn grid(&self, p: &mut kit::Pen) {
        let (at, z) = (self.below(), self.seen.2);
        let step = match (z >= 6.0, z >= 3.0, self.canvas.w <= 64) {
            (true, ..) => 1,
            (_, true, _) => 4,
            (.., true) => 8,
            _ => 16,
        };
        let c = if paper::is_dark(self.canvas.paper()) { Rgba([220, 232, 240, 70]) } else { Rgba([60, 84, 128, 62]) };
        let on = |v: f32, most: f32| (v > 0.0 && v < most).then(|| libm::roundf(v));
        for x in (step..self.canvas.w).step_by(step) {
            if let Some(x) = on(at.x + x as f32 * z, VIEW.w) {
                p.l.rect(Rect::new(x, at.y.max(0.0), 1.0, (at.y + at.h).min(VIEW.h) - at.y.max(0.0)), c, 0.0);
            }
        }
        for y in (step..self.canvas.h).step_by(step) {
            if let Some(y) = on(at.y + y as f32 * z, VIEW.h) {
                p.l.rect(Rect::new(at.x.max(0.0), y, (at.x + at.w).min(VIEW.w) - at.x.max(0.0), 1.0), c, 0.0);
            }
        }
    }
    /// The upper screen: all of it. `depth`: how far (0 to 4) the front layer stands before the paper
    pub fn draw_above(&self, p: &mut kit::Pen, depth: u8, under: impl FnOnce(&mut kit::Pen, Rect)) {
        let at = self.above();
        self.board(p, at, kit::DEEP);
        cast(p, at, 1.2, BACK);
        self.sheet(p, at, BACK);
        under(p, at);
        if self.is_long() {
            let (w, h) = (self.canvas.w as f32 / 2.0, self.canvas.h as f32 / 2.0);
            quad(p, self.pages[2], Blend::Alpha, at, Rect::new(0.0, 0.0, w, h), Rgba::WHITE, depth_of(1, depth));
        } else {
            self.layer(p, 0, at, depth_of(0, depth));
            self.layer(p, 1, at, depth_of(1, depth));
        }
        // the clip bites only as far as nothing of the picture is lost
        let c = &table::CLIP;
        let (x, y) = (at.x + (at.w - c.w as f32) / 2.0, at.y - c.h as f32 + 5.0);
        p.l.sprite(c, x + 1.0, y + 2.0, Rgba([20, 14, 6, 90]), BACK);
        p.l.sprite(c, x, y, Rgba::WHITE, BACK - 0.3);
    }
    /// The drawing board under a sheet that lies at `at`, with as much wood round it as the sheet is near
    fn board(&self, p: &mut kit::Pen, at: Rect, z: f32) {
        let k = at.w / self.above().w;
        let at = at.inset(-EDGE * k);
        cast(p, at, 3.0, z);
        let uv = Rect::new(0.0, 0.0, at.w / k, at.h / k);
        let (near, far) = (Rgba::WHITE, Rgba::hex(0xDCD6CE));
        let c = [near, near.mix(far, 0.4), near.mix(far, 0.6), far];
        p.l.quad(art::WOOD, Blend::Solid, corners(at), corners(uv), c, [z; 4]);
        // both edges that the light meets, and both that it does not
        let (lit, dim) = (Rgba([255, 236, 204, 120]), Rgba([52, 28, 8, 110]));
        p.l.rect(Rect::new(at.x, at.y, at.w, 1.0), lit, z);
        p.l.rect(Rect::new(at.x, at.y + 1.0, 1.0, at.h - 2.0), lit, z);
        p.l.rect(Rect::new(at.x, at.y + at.h - 2.0, at.w, 2.0), dim, z);
        p.l.rect(Rect::new(at.x + at.w - 2.0, at.y, 2.0, at.h - 2.0), dim, z);
    }
    /// The tool on the upper screen. `up` 1: its tip is at a point of the sheet; 0: it lies beside the board, where a left or a
    /// right hand puts it. On the way it is lifted.
    pub fn tool_above(
        &self,
        p: &mut kit::Pen,
        (tool, color): (Tool, u16),
        (x, y): (f32, f32),
        up: f32,
        left: bool,
        depth: u8,
    ) {
        let (at, t) = (self.above(), kit::ease(up));
        let k = at.w / self.canvas.w as f32;
        let rest = if left { (at.x - EDGE - 26.0).max(26.0) } else { (at.x + at.w + EDGE + 26.0).min(382.0) };
        let side = |from: f32, to: f32| from + (to - from) * t;
        let to = (side(rest, at.x + x * k), side(104.0, at.y + y * k));
        let lean = side(0.07, if left { -HELD } else { HELD });
        tool.held(p, to, color, lean, 40.0 * t * (1.0 - t), depth_of(1, depth) - 0.5);
    }
    fn layer(&self, p: &mut kit::Pen, l: usize, at: Rect, z: f32) {
        let all = Rect::new(0.0, 0.0, self.canvas.w as f32, self.canvas.h as f32);
        quad(p, self.pages[l], Blend::Alpha, at, all, Rgba::WHITE, z);
    }
    /// The paper itself, with what is printed on it
    fn sheet(&self, p: &mut kit::Pen, at: Rect, z: f32) {
        let k = at.w / self.canvas.w as f32;
        let (w, h) = (self.canvas.w as f32, self.canvas.h as f32);
        let kind = self.canvas.paper();
        let tex = match kind {
            paper::CREAM | paper::LINED => kit::Stock::Cream.tex(),
            paper::KRAFT => kit::Stock::Kraft.tex(),
            paper::BLACK => kit::Stock::Black.tex(),
            paper::BOARD => art::BOARD,
            _ => kit::Stock::White.tex(),
        };
        quad(p, tex, Blend::Solid, at, Rect::new(7.0, 3.0, w, h), Rgba::WHITE, z);
        let line = |x, y| shown(paper_at(kind, x, y)).fade(0.8);
        match kind {
            paper::LINED => {
                for y in (17..self.canvas.h).step_by(18) {
                    p.l.rect(Rect::new(at.x, at.y + y as f32 * k, at.w, k), line(1, 17), z);
                }
                p.l.rect(Rect::new(at.x + 24.0 * k, at.y, k, at.h), line(24, 0), z);
            }
            paper::GRID => {
                for y in (11..self.canvas.h).step_by(12) {
                    p.l.rect(Rect::new(at.x, at.y + y as f32 * k, at.w, k), line(11, 0), z);
                }
                for x in (11..self.canvas.w).step_by(12) {
                    p.l.rect(Rect::new(at.x + x as f32 * k, at.y, k, at.h), line(11, 0), z);
                }
            }
            _ => {}
        }
        // the cut edge catches the light above and at the left
        let (lit, dim) = (Rgba([255, 255, 255, 110]), Rgba([70, 52, 24, 60]));
        let lit = if paper::is_dark(kind) { lit.fade(0.35) } else { lit };
        p.l.rect(Rect::new(at.x, at.y, at.w, 1.0), lit, z);
        p.l.rect(Rect::new(at.x, at.y + 1.0, 1.0, at.h - 1.0), lit, z);
        p.l.rect(Rect::new(at.x + 1.0, at.y + at.h - 1.0, at.w - 1.0, 1.0), dim, z);
        p.l.rect(Rect::new(at.x + at.w - 1.0, at.y + 1.0, 1.0, at.h - 2.0), dim, z);
    }
    /// A thin pencil line on the upper screen round what the lower one shows
    pub fn frame_above(&self, p: &mut kit::Pen) {
        let (at, z) = (self.above(), self.zoom as f32);
        let k = at.w / self.canvas.w as f32;
        let (w, h) = (self.canvas.w as f32, self.canvas.h as f32);
        if w * z <= VIEW.w + 1.0 && h * z <= VIEW.h + 1.0 {
            return;
        }
        let x = |v: f32| at.x + v.clamp(0.0, w) * k;
        let y = |v: f32| at.y + v.clamp(0.0, h) * k;
        let (x0, x1, y0, y1) = (x(self.at.0), x(self.at.0 + VIEW.w / z), y(self.at.1), y(self.at.1 + VIEW.h / z));
        let c = if paper::is_dark(self.canvas.paper()) { Rgba([240, 238, 228, 190]) } else { kit::PENCIL.fade(0.85) };
        for (i, (a, b)) in [((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0))]
            .into_iter()
            .enumerate()
        {
            kit::stroke(p, a, b, i as u32 + 3, 1.0, c);
        }
    }
}
/// How deep the paper lies on the upper screen
const BACK: f32 = kit::DEEP - 0.5;
pub fn depth_of(layer: u8, depth: u8) -> f32 {
    BACK - if layer == 0 { 0.0 } else { DEPTHS[depth.min(4) as usize] }
}
/// Points that the front layer stands before the paper, for the five steps
const DEPTHS: [f32; 5] = [0.0, 1.0, 2.2, 3.5, 5.5];
/// Wood round the sheet
const EDGE: f32 = 16.0;
/// The shadow of the kit, at the depth of what it falls on
fn cast(p: &mut kit::Pen, at: Rect, high: f32, z: f32) {
    let r = at.inset(-3.0 - high * 0.9).moved(high * 0.55, high * 0.8);
    p.l.nine(&table::SHADOW, r, kit::SHADE.fade(1.0 - high * 0.05), z);
}
fn corners(r: Rect) -> [(f32, f32); 4] {
    [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)]
}
fn quad(p: &mut kit::Pen, tex: Tex, blend: Blend, at: Rect, uv: Rect, c: Rgba, z: f32) {
    p.l.quad(tex, blend, corners(at), corners(uv), [c; 4], [z; 4]);
}
/// A point of a layer as the chip reads it: RGBA5551
pub fn chip(v: u16) -> u16 {
    (v & 31) << 11 | (v >> 5 & 31) << 6 | (v >> 10 & 31) << 1 | (v & PAINT) >> 15
}
/// One point of the small picture. At least half the square must be painted.
/// All divisors are known so the ARM11 can do without a divide routine.
fn quarter(four: [u16; 4]) -> u16 {
    let (mut r, mut g, mut b, mut n) = (0, 0, 0, 0);
    for v in four {
        if v & PAINT != 0 {
            r += v & 31;
            g += v >> 5 & 31;
            b += v >> 10 & 31;
            n += 1;
        }
    }
    if n < 2 {
        return 0;
    }
    let mean = |v: u16| match n {
        2 => v / 2,
        3 => v / 3,
        _ => v / 4,
    };
    mean(r) << 11 | mean(g) << 6 | mean(b) << 1 | 1
}
/// A new sheet
pub fn sheet(w: usize, h: usize, paper: u8, page: u16) -> Res<Easel> {
    Ok(Easel::new(Canvas::new(w, h, paper)?, page))
}

/// What the glass makes up at both ends of a line is not drawn: the first place that lies apart from the line that follows, and
/// the last one that jumps away while the pen is lifted. A hand that trembles gives a calm line.
#[derive(Default)]
pub struct Nib {
    /// Places that wait for the next ones, the oldest first
    waits: Vec<(f32, f32)>,
    began: bool,
    last: Option<(f32, f32)>,
    step: f32,
    calm: (f32, f32),
}
impl Nib {
    /// The pen has come down.
    pub fn begin(&mut self, at: (f32, f32)) {
        *self = Nib { waits: core::mem::take(&mut self.waits), ..Nib::default() };
        self.waits.clear();
        self.waits.push(at);
    }
    /// It is there now. Gives back the places that are sure by now.
    pub fn go(&mut self, at: (f32, f32), mut draw: impl FnMut((f32, f32), bool)) {
        if self.waits.last() == Some(&at) {
            return;
        }
        self.waits.push(at);
        if !self.began {
            let far = |i: usize| away(self.waits[i], self.waits[i + 1]);
            if far(0) > SPIKE {
                if self.waits.len() < 3 {
                    return;
                }
                if far(1) * 3.0 < far(0) {
                    self.waits.remove(0);
                }
            }
        }
        while self.waits.len() > 1 {
            let p = self.waits.remove(0);
            self.give(p, &mut draw);
        }
    }
    /// Where the line ends that it has drawn so far
    pub fn tip(&self) -> Option<(f32, f32)> {
        self.began.then_some(self.calm)
    }
    /// It stays where it came down: that place is sure.
    pub fn rests(&mut self, mut draw: impl FnMut((f32, f32), bool)) {
        if !self.began && self.waits.len() == 1 {
            self.give(self.waits[0], &mut draw);
            self.waits.clear();
        }
    }
    /// It is lifted. A touch gives one place.
    pub fn end(&mut self, mut draw: impl FnMut((f32, f32), bool)) {
        while !self.waits.is_empty() {
            let p = self.waits.remove(0);
            let jumped = self.last.is_some_and(|l| away(l, p) > SPIKE && away(l, p) > self.step * 3.0);
            if !(jumped && self.waits.is_empty() && self.began) {
                self.give(p, &mut draw);
                self.calm = p;
            }
        }
        // the line ends where the pen was, not a little before
        if let (Some(l), true) = (self.last, self.began) {
            draw(l, false);
        }
    }
    fn give(&mut self, p: (f32, f32), draw: &mut impl FnMut((f32, f32), bool)) {
        let first = !core::mem::replace(&mut self.began, true);
        if first {
            self.calm = p;
        } else if let Some(l) = self.last {
            self.step = away(l, p);
            let k = (0.4 + self.step * 0.2).min(1.0);
            self.calm = (self.calm.0 + (p.0 - self.calm.0) * k, self.calm.1 + (p.1 - self.calm.1) * k);
        }
        self.last = Some(p);
        draw(self.calm, first);
    }
}
/// Points that a hand does not make in one step at the end of a line
const SPIKE: f32 = 7.0;
fn away(a: (f32, f32), b: (f32, f32)) -> f32 {
    libm::sqrtf((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(places: &[(f32, f32)]) -> Vec<(f32, f32)> {
        let (mut n, mut out, mut firsts) = (Nib::default(), Vec::new(), 0);
        let mut draw = |p, first| {
            firsts += first as u32;
            out.push(p);
        };
        n.begin(places[0]);
        places[1..].iter().for_each(|&p| n.go(p, &mut draw));
        n.end(&mut draw);
        assert_eq!(firsts, 1);
        out
    }
    #[test]
    fn no_spikes_at_the_ends() {
        let way: Vec<(f32, f32)> = (0..20).map(|i| (50.0 + i as f32 * 2.0, 60.0)).collect();
        let mut bad = way.clone();
        bad.insert(0, (70.0, 90.0));
        bad.push((60.0, 20.0));
        for w in [&way, &bad] {
            let l = line(w);
            assert!(l.iter().all(|p| p.1 == 60.0), "{l:?}");
            assert_eq!((l[0].0, l[l.len() - 1].0), (50.0, 88.0));
        }
        // a quick line keeps its ends
        let quick: Vec<(f32, f32)> = (0..6).map(|i| (i as f32 * 20.0, i as f32 * 9.0)).collect();
        let l = line(&quick);
        assert_eq!((l[0], l[l.len() - 1]), (quick[0], quick[5]));
        // a dot stays a dot
        assert!(line(&[(9.0, 9.0)]).iter().all(|&p| p == (9.0, 9.0)));
        assert!(!line(&[(9.0, 9.0), (10.0, 9.0)]).is_empty());
    }
    /// The lens over the whole view goes over the whole sheet, and it moves nothing that is seen as a whole.
    #[test]
    fn the_lens_goes_from_edge_to_edge() {
        for (w, h) in [(256, 192), (320, 240), (320, 480), (32, 32)] {
            let mut e = sheet(w, h, 0, 0).unwrap();
            e.nearer((160.0, 100.0));
            e.nearer((160.0, 100.0));
            if e.zoom() == 1 {
                assert!(!e.look((3.0, 3.0)));
                continue;
            }
            for (at, to) in [((0.0, 0.0), (0.0, 0.0)), ((320.0, 200.0), (w as f32, h as f32))] {
                assert!(e.look(at));
                while e.moves(0.016) {}
                let p = e.from(to);
                assert!((p.0 - at.0).abs() < 12.0 && (p.1 - at.1).abs() < 12.0, "{w}x{h}: {p:?} {at:?}");
            }
        }
    }
    #[test]
    fn a_sheet_stays_on_the_desk() {
        for (w, h) in [(256, 192), (320, 240), (320, 480), (240, 240), (32, 32)] {
            let mut e = sheet(w, h, 0, 0).unwrap();
            for i in 0..200 {
                match i % 7 {
                    0 => e.nearer((300.0, 10.0)),
                    1 => e.push(900.0, -900.0),
                    2 => e.push(-1900.0, 1900.0),
                    3 => e.farther((20.0, 180.0)),
                    _ => e.push(3.0, 5.0),
                }
                while e.moves(0.016) {}
                let r = e.below();
                assert!(r.x < 300.0 && r.y < 180.0 && r.x + r.w > 20.0 && r.y + r.h > 20.0, "{r:?}");
                let (x, y) = e.from(e.on((100.0, 100.0)));
                assert!((x - 100.0).abs() < 0.01 && (y - 100.0).abs() < 0.01);
            }
        }
    }
}
