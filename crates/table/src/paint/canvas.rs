// SPDX-License-Identifier: GPL-3.0-only
//! What a hand draws on: a sheet with two layers, pens, fills, shapes, and the way back to the beginning. Knows no screen and no
//! card. The diary, the notes and the photo booth draw with it, too.
//!
//! Points are BGR555 as in the files of the DSi edition (`ft_drawer::page`). Bit 15 is paint; where it is clear one sees what
//! lies below. Every step is written into a `trail` that both editions read: from it a step is done again, a drawing is shown
//! from its first stroke on. For undo the old tiles of every step are kept; when they get too many, old steps are joined, and
//! an undo that ends between two of those is worked out from the trail.
use super::trail::{self, Event, Replay};
use alloc::{collections::VecDeque, vec, vec::Vec};
use core::cell::Cell;
use ft_base::{room, Error, Res};

/// Tools as they stand in a trail. The first eleven are those of the DSi edition and draw what they draw there, point by point:
/// for its drawings, and for pictures made of single dots. The others have soft edges and paper under them.
pub mod ink {
    pub const DOT: u8 = 1;
    pub const SPRAY: u8 = 7;
    pub const ERASER: u8 = 10;
    /// Not a pen: a trail says so where something was filled.
    pub const FILL: u8 = 11;
    pub const PENCIL: u8 = 16;
    pub const PEN: u8 = 17;
    pub const BRUSH: u8 = 18;
    pub const MARKER: u8 = 19;
    pub const LIGHT: u8 = 20;
    pub const CRAYON: u8 = 21;
    pub const PASTEL: u8 = 22;
    pub const CHALK: u8 = 23;
    pub const GEL: u8 = 24;
    pub const RAINBOW: u8 = 25;
}
mod old {
    pub const PENCIL: u8 = 0;
    pub const BRUSH: u8 = 2;
    pub const MARKER: u8 = 3;
    pub const LIGHT: u8 = 4;
    pub const CRAYON: u8 = 5;
    pub const CHALK: u8 = 6;
    pub const GEL: u8 = 8;
    pub const RAINBOW: u8 = 9;
}
pub mod paper {
    pub const WHITE: u8 = 0;
    pub const CREAM: u8 = 1;
    pub const LINED: u8 = 2;
    pub const GRID: u8 = 3;
    pub const KRAFT: u8 = 4;
    pub const BLACK: u8 = 5;
    pub const BOARD: u8 = 6;
    /// Nothing: for stamps
    pub const CLEAR: u8 = 7;
    pub const COUNT: u8 = 8;
    pub fn is_dark(p: u8) -> bool {
        matches!(p, BLACK | BOARD)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Line,
    Box,
    Oval,
    FullBox,
    FullOval,
}
impl Shape {
    pub const ALL: [Shape; 5] = [Shape::Line, Shape::Box, Shape::Oval, Shape::FullBox, Shape::FullOval];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pen {
    pub ink: u8,
    /// Points across, 1 to 48
    pub size: u8,
    /// Draws the mirror image at the other side of the sheet, too.
    pub mirror: bool,
    pub color: u16,
    /// The same one gives the same grain.
    pub seed: u16,
}

pub const PAINT: u16 = 0x8000;
/// The largest sheet: as many points as a page of the drawer may have
pub const MOST: (usize, usize) = (320, 480);
pub const SIZE: u8 = 48;
const TILE: usize = 16;
/// No point: a layer without paint
const BARE: usize = usize::MAX;
const GRAIN: usize = 64;
/// Bytes of old tiles that are kept for undo. When there are more, old steps are joined.
const KEPT: usize = 1 << 20;
/// Undo steps that are kept at most, and how many of the newest stay as they are as long as there is room
const STEPS: usize = 400;
const NEWEST: usize = 48;
/// So many points are looked at in one step of an undo that has to be worked out (estimated: 5 ms on the console)
const AGAIN: u32 = 12_000;

pub const fn rgb(r: u8, g: u8, b: u8) -> u16 {
    PAINT | (b as u16 >> 3) << 10 | (g as u16 >> 3) << 5 | r as u16 >> 3
}
/// `s` over `d`, `k` of 32 parts
pub fn mix(d: u16, s: u16, k: u32) -> u16 {
    let (d, s) = (d as u32, s as u32);
    let rb = ((s & 0x7c1f) * k + (d & 0x7c1f) * (32 - k)) >> 5;
    let g = ((s & 0x03e0) * k + (d & 0x03e0) * (32 - k)) >> 5;
    PAINT | (rb & 0x7c1f) as u16 | (g & 0x03e0) as u16
}
fn multiply(a: u16, b: u16) -> u16 {
    let part = |at: u16| (a >> at & 31) * (b >> at & 31) / 31;
    PAINT | part(10) << 10 | part(5) << 5 | part(0)
}
/// Round the circle of colours, 0 to 191: poster paint, not lamp light
pub fn hue(position: u32) -> u16 {
    let p = position % 192;
    let f = (p % 32) as u16;
    let (r, g, b) = match p / 32 {
        0 => (31, f, 0),
        1 => (31 - f, 31, 0),
        2 => (0, 31, f),
        3 => (0, 31 - f, 31),
        4 => (f, 0, 31),
        _ => (31, 0, 31 - f),
    };
    PAINT | b << 10 | (g * 27 / 31) << 5 | r
}
const FIBRE: u32 = 2654435761;
const DARK_END: u32 = 9;
const LIGHT_START: u32 = 248;
fn fibre(x: usize, y: usize) -> u32 {
    ((x * 7 + (y >> 1) * 193) as u32).wrapping_mul(FIBRE)
}
/// What is printed on the paper at a point
pub fn paper_at(p: u8, x: usize, y: usize) -> u16 {
    match p {
        paper::CREAM => rgb(255, 247, 225),
        paper::LINED if x == 24 => rgb(246, 150, 160),
        paper::LINED if y % 18 == 17 => rgb(176, 205, 232),
        paper::LINED => rgb(255, 253, 244),
        paper::GRID if x % 12 == 11 || y % 12 == 11 => rgb(200, 224, 214),
        paper::GRID => rgb(255, 255, 250),
        paper::KRAFT => match fibre(x, y) >> 24 {
            0..DARK_END => rgb(186, 146, 98),
            LIGHT_START.. => rgb(222, 188, 140),
            _ => rgb(208, 170, 120),
        },
        paper::BLACK => rgb(24, 24, 32),
        paper::BOARD => rgb(32, 78, 62),
        paper::CLEAR => 0x7fff,
        _ => 0xffff,
    }
}
/// The colour of the paper without what is printed on it
fn plain(p: u8) -> u16 {
    match p {
        paper::LINED | paper::GRID => paper_at(p, 0, 0),
        paper::KRAFT => rgb(208, 170, 120),
        _ => paper_at(p, 1, 1),
    }
}
/// Add just the flecks to a sheet of plain kraft paper. Every third point
/// steps backwards by 91,423,867 in the wrapping sequence. Shift the light
/// and dark ranges together to [0, END) so a run of plain paper can be
/// skipped in one step. STEP is smaller than END, so no fleck can be missed.
fn flecks(flat: &mut [u16], w: usize) {
    const STEP: u32 = FIBRE.wrapping_mul(7 * 3).wrapping_neg();
    const SHIFT: u32 = (256 - LIGHT_START) << 24;
    const END: u32 = SHIFT + (DARK_END << 24);
    const _: () = assert!(STEP > 0 && STEP < END);
    for (pair, rows) in flat.chunks_mut(w * 2).enumerate() {
        let y = pair * 2;
        for lane in 0..3 {
            let mut x = lane;
            let mut value = fibre(x, y).wrapping_add(SHIFT);
            while x < w {
                if value >= END {
                    let n = (value - END) / STEP + 1;
                    x += 3 * n as usize;
                    value -= n * STEP;
                } else {
                    let v = paper_at(paper::KRAFT, x, y);
                    rows[x] = v;
                    if rows.len() > w {
                        rows[w + x] = v;
                    }
                    x += 3;
                    value = value.wrapping_sub(STEP);
                }
            }
        }
    }
}
/// A new sheet needs only the paper. The two layers are still clear.
/// Keep the allocation when the same sheet is rewound.
fn blank(flat: &mut Vec<u16>, w: usize, h: usize, paper: u8) {
    flat.clear();
    let rows = match paper {
        paper::WHITE => {
            flat.resize(w * h, 0xffff);
            return;
        }
        paper::LINED => 18,
        paper::GRID => 12,
        _ => 0,
    };
    // Copy whole repeats, then as much of the last one as fits.
    if rows == 0 {
        flat.resize(w, plain(paper));
    }
    for y in 0..h.min(rows) {
        flat.extend((0..w).map(|x| paper_at(paper, x, y)));
    }
    while flat.len() < w * h {
        flat.extend_from_within(..flat.len().min(w * h - flat.len()));
    }
    if paper == paper::KRAFT {
        flecks(flat, w);
    }
}
/// Paper tooth, 64 x 64 points that repeat: noise in clumps, not static. Made by the compiler: a new sheet finds it ready.
static TOOTH: [u8; GRAIN * GRAIN] = tooth();
const fn tooth() -> [u8; GRAIN * GRAIN] {
    let mut g = [0u8; GRAIN * GRAIN];
    let (mut r, mut i) = (0x2545f491u32, 0);
    while i < g.len() {
        g[i] = (shuffle(&mut r) >> 24) as u8;
        i += 1;
    }
    // along the rows, then down the columns
    let mut down = 0;
    while down < 2 {
        let (next, line) = if down == 0 { (1, GRAIN) } else { (GRAIN, 1) };
        let mut l = 0;
        while l < GRAIN {
            let (mut was, mut i) = ([0i32; GRAIN], 0);
            while i < GRAIN {
                was[i] = g[l * line + i * next] as i32;
                i += 1;
            }
            i = 0;
            while i < GRAIN {
                let v = (was[i] * 2 + was[(i + 1) & 63] + was[(i + 63) & 63]) >> 2;
                // the blur has pulled everything to the middle
                let wide = 128 + (v - 128) * 9 / 4;
                g[l * line + i * next] = if down == 0 {
                    v as u8
                } else if wide < 0 {
                    0
                } else if wide > 255 {
                    255
                } else {
                    wide as u8
                };
                i += 1;
            }
            l += 1;
        }
        down += 1;
    }
    g
}
const fn shuffle(r: &mut u32) -> u32 {
    *r ^= *r << 13;
    *r ^= *r >> 17;
    *r ^= *r << 5;
    *r
}
/// Within four parts of a hundred, without a root
fn length(dx: i32, dy: i32) -> i32 {
    let (big, small) = (dx.abs().max(dy.abs()), dx.abs().min(dy.abs()));
    (big * 123 + small * 51) >> 7
}

/// A stroke that is being drawn. Places are 1/256 of a point.
#[derive(Clone, Default)]
struct Stroke {
    pen: Pen,
    /// The last point of the pen, and the middle between the last two
    p: (i32, i32),
    m: (i32, i32),
    /// As far as it is drawn, how far it is to the next dab, how wide it is now
    c: (i32, i32),
    rest: i32,
    width: i32,
    points: u32,
    rnd: u32,
    hue: i32,
    /// The colour that a pastel has picked up, and points until a crayon loses the next crumb
    load: [f32; 3],
    crumb: f32,
}
/// Old contents of tiles, packed one after another: number and layer, words, runs
#[derive(Default)]
struct Step {
    tiles: Vec<u16>,
    /// There was no memory for it.
    lost: bool,
    /// Steps of the trail that are joined in it. To the end of one of them it goes from the beginning of the first one.
    joined: usize,
    /// Points that were looked at for it
    cost: u32,
}
/// The tiles in the contents of a step: number and layer, and all that belongs to one
fn packed(mut data: &[u16]) -> impl Iterator<Item = (u16, &[u16])> {
    core::iter::from_fn(move || {
        let n = 2 + *data.get(1)? as usize;
        let (one, rest) = data.split_at_checked(n)?;
        data = rest;
        Some((one[0], one))
    })
}
/// A colour that is being poured
struct Flood {
    like: Like,
    color: u16,
    /// Points in rows that are still to be filled; `full`: there were more than found room
    open: Vec<(u16, u16)>,
    full: bool,
    does: Pour,
    /// It is a step of its own.
    ends: bool,
}
/// What is done, and in which row
enum Pour {
    Flows,
    Seeks(usize),
    Rims(usize),
    Lays(usize),
}
/// What it goes over: the colour that was there. `kind`: also what is nearly the same, as a brush would do it
#[derive(Clone, Copy)]
struct Like {
    kind: bool,
    old: u16,
}
impl Like {
    fn has(&self, v: u16) -> bool {
        v == self.old || self.kind && unlike(v, self.old) <= ALIKE
    }
}
/// An undo into the middle of joined steps, or a redo
struct Rebuild {
    replay: Replay,
    /// Nobody is to see it before it is done.
    hidden: bool,
    /// What the hand has chosen since: that stays.
    paper: u8,
    visible: u8,
    active: u8,
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// The one that is drawn on: 0 behind, 1 in front
    pub active: u8,
    paper: u8,
    /// A bit for each layer that is seen
    visible: u8,
    layer: [Vec<u16>; 2],
    /// The picture as it is seen
    flat: Vec<u16>,
    /// How much of this stroke has come to each point (255 all of it), and what was there before
    cover: Vec<u8>,
    before: Vec<u16>,
    covered: bool,
    stroke: Stroke,
    drawing: bool,
    /// Rows of a round dab
    span: [u8; SIZE as usize],
    span_of: i32,
    /// Steps that can be taken back at once, the newest last
    steps: VecDeque<Step>,
    kept: usize,
    now: Option<Step>,
    saved: Vec<u32>,
    /// Points looked at so far, with overflow
    spent: u32,
    /// Every step from the beginning on, and what is undone behind it; `None`: this one is not kept
    trail: Option<trail::Writer>,
    rebuild: Option<Rebuild>,
    flood: Option<Flood>,
    /// Tiles that look different since they were taken, for each layer
    fresh: [Vec<u32>; 2],
    /// Some tiles have already been given to a different picture.
    sent: bool,
    /// A point of each layer that had paint when it was last looked for, or `BARE`
    paint_at: [Cell<usize>; 2],
    /// It only shows how something was made: nothing is kept for undo.
    shows: bool,
}

impl Canvas {
    pub fn new(w: usize, h: usize, paper: u8) -> Res<Canvas> {
        if !(8..=MOST.0).contains(&w) || !(8..=MOST.1).contains(&h) {
            return Err(Error::TooBig);
        }
        let points = || room::zeros::<u16>(w * h);
        let bits = (w.div_ceil(TILE) * h.div_ceil(TILE)).div_ceil(32);
        let mut flat = Vec::new();
        flat.try_reserve_exact(w * h).map_err(|_| Error::NoMemory)?;
        let paper = paper.min(paper::COUNT - 1);
        blank(&mut flat, w, h, paper);
        Ok(Canvas {
            w,
            h,
            active: 1,
            paper,
            visible: 3,
            layer: [points()?, points()?],
            flat,
            cover: room::zeros(w * h)?,
            before: points()?,
            covered: false,
            stroke: Stroke::default(),
            drawing: false,
            span: [0; SIZE as usize],
            span_of: 0,
            steps: VecDeque::new(),
            kept: 0,
            now: None,
            saved: vec![0; bits * 2],
            spent: 0,
            trail: Some(trail::Writer::default()),
            rebuild: None,
            flood: None,
            fresh: [vec![0; bits], vec![0; bits]],
            sent: false,
            paint_at: [Cell::new(BARE), Cell::new(BARE)],
            shows: false,
        })
    }
    /// The paper is not of one colour.
    fn prints(&self) -> bool {
        matches!(self.paper, paper::LINED | paper::GRID | paper::KRAFT)
    }
    /// An empty sheet on which a trail is followed: for the making of a picture
    pub fn to_follow(w: usize, h: usize, paper: u8) -> Res<Canvas> {
        Ok(Canvas { trail: None, shows: true, ..Canvas::new(w, h, paper)? })
    }
    /// A trail may change paper before its first mark. The frame still has
    /// to allow time for that sheet, just as for one with paint.
    fn lay_paper(&mut self) {
        blank(&mut self.flat, self.w, self.h, self.paper);
        self.spent = self.spent.wrapping_add((self.w * self.h / 4) as u32);
    }
    /// Back to the empty sheet
    pub fn clear(&mut self) {
        self.flood = None;
        self.stroke_ends();
        self.now = None;
        self.layer.iter_mut().for_each(|l| l.fill(0));
        self.lay_paper();
        self.all_fresh();
    }
    /// A picture that was drawn before. `trail`: how, if that is known
    pub fn of(w: usize, h: usize, layers: &[u16], paper: u8, active: u8, trail: Vec<u8>) -> Res<Canvas> {
        let mut c = Canvas::new(w, h, paper)?;
        let n = w * h;
        for (l, from) in c.layer.iter_mut().zip(layers.chunks_exact(n)) {
            l.copy_from_slice(from);
        }
        // The paper is already there. While laying the paint over it mark
        // just the tiles that must go to the clear pictures.
        let across = c.across();
        for y in 0..h {
            for x in (0..w).step_by(TILE) {
                let part = y * w + x..y * w + (x + TILE).min(w);
                let rows = c.layer[0][part.clone()].iter().zip(&c.layer[1][part.clone()]);
                let (mut back, mut front) = (0, 0);
                for (dest, (&a, &b)) in c.flat[part].iter_mut().zip(rows) {
                    back |= a;
                    front |= b;
                    if b & PAINT != 0 {
                        *dest = b;
                    } else if a & PAINT != 0 {
                        *dest = a;
                    }
                }
                let t = y / TILE * across + x / TILE;
                for (l, paint) in [back, front].into_iter().enumerate() {
                    if paint & PAINT != 0 {
                        c.changes(l, t);
                    }
                }
            }
        }
        c.active = active & 1;
        c.trail = trail::Writer::after(trail);
        // looked for here, by the worker
        c.is_empty();
        Ok(c)
    }
    /// From here on back it does not go. Also gives back the memory of it.
    pub fn begin_here(&mut self) {
        self.steps = VecDeque::new();
        self.kept = 0;
    }
    pub fn paper(&self) -> u8 {
        self.rebuild.as_ref().map_or(self.paper, |r| r.paper)
    }
    /// The layers that are seen, a bit for each
    pub fn visible(&self) -> u8 {
        self.rebuild.as_ref().map_or(self.visible, |r| r.visible)
    }
    pub fn set_visible(&mut self, layers: u8) {
        if self.visible != layers & 3 {
            self.visible = layers & 3;
            if !self.untouched() {
                self.flatten(0, 0, self.w as i32, self.h as i32);
            }
        }
    }
    /// The same drawing on other paper
    pub fn set_paper(&mut self, p: u8) {
        self.paper = p.min(paper::COUNT - 1);
        if self.untouched() {
            self.lay_paper();
        } else {
            self.flatten(0, 0, self.w as i32, self.h as i32);
        }
    }
    pub fn layer(&self, l: usize) -> &[u16] {
        &self.layer[l & 1]
    }
    pub fn flat(&self) -> &[u16] {
        &self.flat
    }
    /// The colour one sees at a point
    pub fn colour(&self, x: i32, y: i32) -> Option<u16> {
        self.inside(x, y).then(|| self.flat[y as usize * self.w + x as usize] | PAINT)
    }
    /// Until the first tiles are taken, an empty list also means there has been no paint.
    fn untouched(&self) -> bool {
        !self.sent && self.fresh.iter().flatten().all(|&v| v == 0)
    }
    pub fn is_empty(&self) -> bool {
        !self.has_paint(0) && !self.has_paint(1)
    }
    /// Pages ask this for every picture, so all of a layer is looked at only after a change.
    pub fn has_paint(&self, l: usize) -> bool {
        let (layer, at) = (self.layer(l), &self.paint_at[l & 1]);
        if at.get() == BARE || layer[at.get()] & PAINT != 0 {
            return at.get() != BARE;
        }
        at.set(layer.iter().position(|v| v & PAINT != 0).unwrap_or(BARE));
        at.get() != BARE
    }
    /// How it was drawn, at most `most` bytes of whole steps
    pub fn trail(&self, most: usize) -> &[u8] {
        self.trail.as_ref().map_or(&[], |t| t.whole(most))
    }
    /// Points looked at so far: the measure of its work
    pub fn spent(&self) -> u32 {
        self.spent
    }
    fn inside(&self, x: i32, y: i32) -> bool {
        (0..self.w as i32).contains(&x) && (0..self.h as i32).contains(&y)
    }

    // ---- tiles

    fn across(&self) -> usize {
        self.w.div_ceil(TILE)
    }
    fn tiles(&self) -> usize {
        self.across() * self.h.div_ceil(TILE)
    }
    fn tile_at(&self, t: usize) -> (usize, usize, usize, usize) {
        let (x, y) = (t % self.across() * TILE, t / self.across() * TILE);
        (x, y, TILE.min(self.w - x), TILE.min(self.h - y))
    }
    /// Runs of equal points: number | 0x8000, point. Others: number, points
    fn pack(&self, l: usize, t: usize, out: &mut Vec<u16>) {
        let (x, y, w, h) = self.tile_at(t);
        let mut px = [0u16; TILE * TILE];
        for j in 0..h {
            px[j * w..][..w].copy_from_slice(&self.layer[l][(y + j) * self.w + x..][..w]);
        }
        let px = &px[..w * h];
        out.push((t | l << 15) as u16);
        let head = out.len();
        out.push(0);
        let mut i = 0;
        let run = |i: usize| px[i..].iter().take_while(|&&v| v == px[i]).count();
        while i < px.len() {
            let n = run(i);
            if n >= 3 {
                out.extend([PAINT | n as u16, px[i]]);
                i += n;
                continue;
            }
            let from = i;
            while i < px.len() && run(i) < 3 {
                i += 1;
            }
            out.push((i - from) as u16);
            out.extend_from_slice(&px[from..i]);
        }
        out[head] = (out.len() - head - 1) as u16;
    }
    /// Puts packed tiles back where they were
    fn unpack(&mut self, mut data: &[u16]) {
        while let [head, n, rest @ ..] = data {
            let (l, t) = ((head >> 15) as usize, (head & 0x7fff) as usize);
            let (mut runs, rest) = rest.split_at(*n as usize);
            data = rest;
            let mut px = [0u16; TILE * TILE];
            let mut i = 0;
            while let [k, rest @ ..] = runs {
                let n = (k & 0x7fff) as usize;
                if k & PAINT != 0 {
                    px[i..i + n].fill(rest[0]);
                    runs = &rest[1..];
                } else {
                    px[i..i + n].copy_from_slice(&rest[..n]);
                    runs = &rest[n..];
                }
                i += n;
            }
            let (x, y, w, h) = self.tile_at(t);
            for j in 0..h {
                self.layer[l][(y + j) * self.w + x..][..w].copy_from_slice(&px[j * w..][..w]);
            }
            self.flatten(x as i32, y as i32, w as i32, h as i32);
            self.changes(l, t);
        }
    }
    /// On a new sheet all changes since the clear picture are still marked. A second
    /// picture of an old sheet also needs the tiles the first one already took.
    pub(super) fn new_picture(&mut self) {
        if self.sent {
            self.all_fresh();
        }
    }
    /// Calls `f` with the tiles that have changed since the last time: layer, x, y. At most `most` of them, the others come
    /// next time. True when there are more.
    pub fn fresh(&mut self, most: usize, mut f: impl FnMut(&[u16], usize, usize, usize)) -> bool {
        if self.rebuild.as_ref().is_some_and(|r| r.hidden) {
            // nobody sees how an undo is worked out
            return false;
        }
        let mut left = most;
        // Both layers together: the small picture of a long sheet needs this place only once.
        for i in 0..self.fresh[0].len() {
            let mut ready = self.fresh[0][i] | self.fresh[1][i];
            while ready != 0 {
                let bit = ready.trailing_zeros() as usize;
                ready &= ready - 1;
                let (x, y, ..) = self.tile_at(i * 32 + bit);
                for l in 0..2 {
                    if self.fresh[l][i] & (1 << bit) == 0 {
                        continue;
                    }
                    if left == 0 {
                        return true;
                    }
                    left -= 1;
                    self.sent = true;
                    self.fresh[l][i] &= !(1 << bit);
                    f(&self.layer[l], l, x, y);
                }
            }
        }
        false
    }
    /// All of it counts as changed: its pictures were made anew.
    pub fn all_fresh(&mut self) {
        for l in 0..2 {
            for t in 0..self.tiles() {
                self.changes(l, t);
            }
        }
    }
    /// A tile of a layer looks different, and may have its first paint.
    fn changes(&mut self, l: usize, t: usize) {
        self.fresh[l][t >> 5] |= 1 << (t & 31);
        if self.paint_at[l].get() == BARE {
            self.paint_at[l].set(0);
        }
    }
    /// Before anything changes between these points: keeps the tiles as they are.
    fn touch(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (l, across, bits) = (self.active as usize & 1, self.across(), self.saved.len() / 2);
        for ty in y0 as usize / TILE..=(y1 - 1) as usize / TILE {
            for tx in x0 as usize / TILE..=(x1 - 1) as usize / TILE {
                let t = ty * across + tx;
                self.changes(l, t);
                let Some(mut now) = self.now.take() else { continue };
                let (word, bit) = (l * bits + (t >> 5), 1 << (t & 31));
                if self.saved[word] & bit == 0 {
                    self.saved[word] |= bit;
                    if now.tiles.try_reserve(TILE * TILE + 90).is_err() {
                        now.lost = true;
                    } else if !now.lost {
                        self.pack(l, t, &mut now.tiles);
                    }
                }
                self.now = Some(now);
            }
        }
    }
    fn cut(&self, x: &mut i32, y: &mut i32, w: &mut i32, h: &mut i32) -> bool {
        let (x1, y1) = ((*x + *w).min(self.w as i32), (*y + *h).min(self.h as i32));
        (*x, *y) = ((*x).max(0), (*y).max(0));
        (*w, *h) = (x1 - *x, y1 - *y);
        *w > 0 && *h > 0
    }
    fn flatten(&mut self, mut x: i32, mut y: i32, mut w: i32, mut h: i32) {
        if !self.cut(&mut x, &mut y, &mut w, &mut h) {
            return;
        }
        let (low, high) = (self.visible & 1 != 0, self.visible & 2 != 0);
        let printed = self.prints();
        let blank = plain(self.paper);
        self.spent = self.spent.wrapping_add((w * h) as u32 / 4);
        for j in y as usize..(y + h) as usize {
            let (from, w) = (j * self.w + x as usize, w as usize);
            let rows = self.layer[0][from..from + w].iter().zip(&self.layer[1][from..from + w]);
            for (i, (to, (&v0, &v1))) in self.flat[from..from + w].iter_mut().zip(rows).enumerate() {
                *to = match (v0, v1) {
                    (_, v) if high && v & PAINT != 0 => v,
                    (v, _) if low && v & PAINT != 0 => v,
                    _ if printed => paper_at(self.paper, x as usize + i, j),
                    _ => blank,
                };
            }
        }
    }

    // ---- steps

    /// Everything until `end` is one step. False while a stroke is drawn or an undo is worked out.
    pub fn begin(&mut self) -> bool {
        if self.now.is_some() || self.rebuild.is_some() {
            return false;
        }
        self.saved.fill(0);
        self.now = Some(self.step());
        if let Some(t) = &mut self.trail {
            t.begin(self.paper | self.visible << 4);
        }
        true
    }
    pub fn end(&mut self) {
        let Some(mut step) = self.now.take() else { return };
        step.cost = self.spent.wrapping_sub(step.cost);
        let changed = !step.tiles.is_empty() || step.lost;
        let whole = self.trail.as_mut().is_none_or(|t| t.end(changed));
        if !changed {
            return;
        }
        if !whole {
            // no room in the trail: from here on nobody knows how it was made, but the steps can be taken back one by one
            self.trail = None;
            let joined = self.steps.iter().rposition(|s| s.joined > 1).map_or(0, |i| i + 1);
            self.steps.drain(..joined).for_each(|s| self.kept -= s.tiles.len() * 2);
        }
        let tells = self.trail.is_some();
        self.keep(step, tells);
    }
    /// `tells`: there is a trail from which steps that are joined can be drawn again.
    fn keep(&mut self, mut step: Step, tells: bool) {
        if step.lost {
            return self.begin_here();
        }
        step.tiles.shrink_to_fit();
        self.kept += step.tiles.len() * 2;
        self.steps.push_back(step);
        while (self.kept > KEPT || self.steps.len() > STEPS) && self.steps.len() > 1 {
            // two neighbours for which an undo between them costs least, none of the newest if possible
            let old = self.steps.len().saturating_sub(NEWEST).max(1);
            let cost = |i: &usize| self.steps[*i].cost.saturating_add(self.steps[*i + 1].cost);
            let i = (0..old.min(self.steps.len() - 1)).min_by_key(cost).unwrap_or(0);
            if !tells || !self.join(i) {
                for old in self.steps.drain(..=i) {
                    self.kept -= old.tiles.len() * 2;
                }
            }
        }
    }
    /// A step takes in the one after it: each tile looks as it did before the first of them that has changed it.
    fn join(&mut self, i: usize) -> bool {
        let Some(next) = self.steps.remove(i + 1) else { return false };
        let bits = self.saved.len() / 2;
        let place = |t: u16| ((t >> 15) as usize * bits + ((t & 0x7fff) as usize >> 5), 1u32 << (t & 31));
        self.saved.fill(0);
        let old = &mut self.steps[i];
        for (t, _) in packed(&old.tiles) {
            let (word, bit) = place(t);
            self.saved[word] |= bit;
        }
        let new = |saved: &[u32], t: u16| saved[place(t).0] & place(t).1 == 0;
        let more = packed(&next.tiles).filter(|t| new(&self.saved, t.0)).map(|t| t.1.len()).sum();
        let fits = old.tiles.try_reserve_exact(more).is_ok();
        if fits {
            for (_, one) in packed(&next.tiles).filter(|t| new(&self.saved, t.0)) {
                old.tiles.extend_from_slice(one);
            }
            old.joined += next.joined;
            old.cost = old.cost.saturating_add(next.cost);
            self.kept += more * 2;
        }
        self.kept -= next.tiles.len() * 2;
        self.saved.fill(0);
        fits
    }
    /// Back to `begin`; the step is still open.
    pub fn revert(&mut self) {
        let Some(mut step) = self.now.take() else { return };
        self.unpack(&step.tiles);
        step.tiles.clear();
        self.saved.fill(0);
        self.now = Some(step);
        if let Some(t) = &mut self.trail {
            t.revert();
        }
    }
    pub fn can_undo(&self) -> bool {
        !self.is_busy() && !self.steps.is_empty()
    }
    /// There is something to take back, now or as soon as it is not busy any more.
    pub fn has_undo(&self) -> bool {
        !self.steps.is_empty()
    }
    #[cfg(test)]
    pub fn memory(&self) -> usize {
        self.steps.iter().map(|s| s.tiles.capacity() * 2).sum()
    }
    pub fn can_redo(&self) -> bool {
        !self.is_busy() && self.trail.as_ref().is_some_and(|t| t.undone())
    }
    /// A step is open, or an undo is being worked out.
    pub fn is_busy(&self) -> bool {
        self.now.is_some() || self.is_behind()
    }
    /// An undo, a redo or a fill is being worked out (`work`).
    pub fn is_behind(&self) -> bool {
        self.rebuild.is_some() || self.flood.is_some()
    }
    pub fn undo(&mut self) -> bool {
        if !self.can_undo() {
            return false;
        }
        let Some(step) = self.steps.pop_back() else { return false };
        self.kept -= step.tiles.len() * 2;
        self.unpack(&step.tiles);
        if let Some(t) = &mut self.trail {
            t.back();
            if step.joined > 1 {
                // from the first of the joined steps on: what is seen stays until it is done
                let from = t.before(step.joined - 1);
                self.again(from, true);
            }
        }
        true
    }
    fn again(&mut self, from: usize, hidden: bool) {
        let replay = Replay::from(from);
        let (paper, visible, active) = (self.paper, self.visible, self.active);
        self.rebuild = Some(Rebuild { replay, hidden, paper, visible, active });
    }
    pub fn redo(&mut self) -> bool {
        if !self.can_redo() {
            return false;
        }
        let Some(t) = &mut self.trail else { return false };
        // a long line comes back in some pictures: it is drawn once more
        let from = t.at();
        t.forth();
        self.again(from, false);
        self.work();
        true
    }
    /// Goes on with an undo, a redo or a fill that has to be worked out. True while there is more.
    pub fn work(&mut self) -> bool {
        if self.rebuild.is_none() {
            return self.pours(AGAIN);
        }
        let Some(mut r) = self.rebuild.take() else { return false };
        let Some(t) = self.trail.take() else { return false };
        let until = self.spent.wrapping_add(AGAIN);
        let mut more = true;
        while more && (until.wrapping_sub(self.spent) as i32) > 0 {
            more = self.follow(&mut r.replay, &t.data()[..t.at()], 1);
        }
        self.trail = Some(t);
        if more {
            self.rebuild = Some(r);
            return true;
        }
        self.active = r.active;
        if (r.paper, r.visible) != (self.paper, self.visible) {
            self.visible = r.visible;
            self.set_paper(r.paper);
        }
        false
    }
    /// Draws what a trail says, about `cost` points of it, and keeps it for undo. True while there is more.
    pub fn follow(&mut self, r: &mut Replay, data: &[u8], cost: u32) -> bool {
        let until = r.cost.saturating_add(cost);
        while r.cost < until {
            // a large fill takes more than one call
            if self.pours(AGAIN) {
                return true;
            }
            let Some(e) = r.next(data) else {
                self.close();
                return false;
            };
            self.active = r.layer;
            self.act(e, r.row());
        }
        true
    }
    fn close(&mut self) {
        self.up();
        if let Some(mut s) = self.now.take() {
            s.cost = self.spent.wrapping_sub(s.cost);
            self.keep(s, true);
        }
    }
    fn step(&self) -> Step {
        Step { joined: 1, cost: self.spent, ..Step::default() }
    }
    fn act(&mut self, e: Event, row: &[u16]) {
        match e {
            Event::Step(state) => {
                self.close();
                self.saved.fill(0);
                self.now = (!self.shows).then(|| self.step());
                // who only shows how it was made shows all of it
                let visible = if self.shows { 3 } else { state >> 4 & 3 };
                if (self.paper, self.visible) != (state & 15, visible) {
                    self.visible = visible;
                    self.set_paper(state & 15);
                }
            }
            Event::Down(pen, x, y) => self.down(&pen, x, y),
            Event::Move(x, y) => self.go(x, y),
            Event::Rest => self.rest(),
            Event::Up => self.up(),
            Event::Shape(pen, shape, a, b) => self.shape(&pen, shape, a, b),
            Event::Fill(x, y, c) => self.pour(x, y, c, false),
            Event::Row(x, y, scale) => self.paste_at(row, row.len(), x, y, scale),
            Event::Cut(x, y, w, h) => self.erase_box(x, y, w, h),
            Event::Flip(v) => self.flip(v),
            Event::Merge => self.merge(),
            Event::Erase => self.erase(),
            Event::Swap => self.swap(),
        }
    }
    fn note(&mut self, f: impl FnOnce(&mut trail::Writer, u8)) {
        let l = self.active;
        // while a trail is followed there is none
        if let Some(t) = &mut self.trail {
            f(t, l);
        }
    }

    // ---- pens

    /// A stroke begins. Places are 1/16 of a point. `begin` and `end` are done by the stroke itself.
    pub fn stroke(&mut self, pen: &Pen, x: i32, y: i32) -> bool {
        if !self.begin() {
            return false;
        }
        self.down(pen, x, y);
        true
    }
    pub fn stroke_to(&mut self, x: i32, y: i32) {
        self.go(x, y);
    }
    /// A spray can goes on while the hand rests.
    pub fn stroke_rests(&mut self) {
        self.rest();
    }
    pub fn stroke_ends(&mut self) {
        if self.drawing {
            self.up();
            self.end();
        }
    }
    pub fn is_drawing(&self) -> bool {
        self.drawing
    }
    fn down(&mut self, pen: &Pen, x: i32, y: i32) {
        self.note(|t, l| t.down(l, pen, x, y));
        self.drawing = true;
        let p = (x * 16 + 128, y * 16 + 128);
        self.start(pen, p);
        self.stroke.p = p;
        self.stroke.m = p;
        self.stroke.points = 1;
        self.run(p);
    }
    fn start(&mut self, pen: &Pen, p: (i32, i32)) {
        let mut pen = *pen;
        if pen.ink > ink::ERASER && !(ink::PENCIL..=ink::RAINBOW).contains(&pen.ink) {
            pen.ink = ink::DOT;
        }
        pen.size = pen.size.clamp(1, SIZE);
        pen.color |= PAINT;
        self.uncover();
        let mut width = (pen.size as i32) << 8;
        if matches!(pen.ink, old::BRUSH | ink::BRUSH) {
            // a wet brush starts with its tip
            width = (width / 3).max(256);
        }
        let c = pen.color;
        self.stroke = Stroke {
            pen,
            c: p,
            width,
            rnd: (pen.seed as u32 + 1).wrapping_mul(2654435761) | 1,
            hue: (pen.seed as i32) << 8,
            load: [c & 31, c >> 5 & 31, c >> 10 & 31].map(|v| v as f32),
            crumb: 6.0,
            ..Stroke::default()
        };
    }
    fn uncover(&mut self) {
        if core::mem::take(&mut self.covered) {
            self.cover.fill(0);
        }
    }
    fn go(&mut self, x: i32, y: i32) {
        if !self.drawing {
            return;
        }
        let (was, m) = (self.stroke.p, self.stroke.m);
        let p = (x * 16 + 128, y * 16 + 128);
        let step = length(p.0 - was.0, p.1 - was.1);
        if step == 0 {
            return;
        }
        self.note(|t, l| t.go(l, x, y));
        let s = &mut self.stroke;
        if matches!(s.pen.ink, old::BRUSH | ink::BRUSH) {
            // quick lines come out thin, slow ones swell to the full width
            let full = (s.pen.size as i32) << 8;
            let want = (full * (288 - step / 12).clamp(90, 256)) >> 8;
            s.width = (s.width + (want - s.width) / 4).max(256);
        }
        // a curve from the last middle to the next one, bent by the last point
        let to = ((was.0 + p.0) / 2, (was.1 + p.1) / 2);
        let way = length(was.0 - m.0, was.1 - m.1) + length(to.0 - was.0, to.1 - was.1);
        let n = (way / 1024 + 1).min(24);
        for i in 1..=n {
            let t = (i * 256 / n) as i64;
            let u = 256 - t;
            let on =
                |a: i32, b: i32, c: i32| ((a as i64 * u * u + b as i64 * 2 * t * u + c as i64 * t * t) >> 16) as i32;
            self.run((on(m.0, was.0, to.0), on(m.1, was.1, to.1)));
        }
        let s = &mut self.stroke;
        (s.m, s.p) = (to, p);
        s.points += 1;
    }
    fn rest(&mut self) {
        if self.drawing && self.stroke.pen.ink == ink::SPRAY {
            self.note(|t, l| t.rest(l));
            self.dab();
        }
    }
    fn up(&mut self) {
        if !core::mem::take(&mut self.drawing) {
            return;
        }
        self.note(|t, l| t.up(l));
        let (p, c, w) = (self.stroke.p, self.stroke.c, self.stroke.width);
        if self.stroke.points < 2 {
            return;
        }
        if matches!(self.stroke.pen.ink, old::BRUSH | ink::BRUSH) {
            // it is lifted: the tail runs out to a point
            for i in 1..=4 {
                self.stroke.width = (w * (5 - i) / 5).max(256);
                self.run((c.0 + (p.0 - c.0) * i / 4, c.1 + (p.1 - c.1) * i / 4));
            }
        } else {
            self.run(p);
        }
    }
    /// Straight on to a place
    fn run(&mut self, to: (i32, i32)) {
        if self.stroke.pen.ink >= ink::PENCIL {
            self.lay(to);
            return;
        }
        let from = self.stroke.c;
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        let len = length(dx, dy);
        let mut at = self.stroke.rest;
        while at <= len {
            if len != 0 {
                let on = |a: i32, d: i32| a + (d as i64 * at as i64 / len as i64) as i32;
                self.stroke.c = (on(from.0, dx), on(from.1, dy));
            }
            self.dab();
            let d = self.stroke.width >> 8;
            let step = match self.stroke.pen.ink {
                ink::SPRAY if d < 8 => 384,
                ink::SPRAY => d * 256 / 5,
                _ if d < 9 => 256,
                _ => d * 256 / 7,
            };
            at += step;
            self.stroke.hue += step / 3;
        }
        self.stroke.rest = at - len;
        self.stroke.c = to;
    }

    // ---- soft pens: a stroke is laid once over what was there, however often it crosses itself

    fn lay(&mut self, to: (i32, i32)) {
        let s = &mut self.stroke;
        let place = |p: (i32, i32)| (p.0 as f32 / 256.0, p.1 as f32 / 256.0);
        let (a, b) = (place(s.c), place(to));
        // the brush swells and thins on the way, all others keep their width
        let r = (s.width as f32 / 512.0).max(0.55);
        let len = libm::sqrtf((b.0 - a.0) * (b.0 - a.0) + (b.1 - a.1) * (b.1 - a.1));
        s.c = to;
        s.hue += (len * 85.0) as i32;
        self.covered = true;
        if self.stroke.pen.ink == ink::PASTEL {
            self.pick_up(b, len);
        }
        let last = if self.stroke.rest == 0 { r } else { self.stroke.rest as f32 / 256.0 };
        self.stroke.rest = (r * 256.0) as i32;
        self.band((a.0, a.1, last), (b.0, b.1, r), len);
        let w = self.w as f32;
        if self.stroke.pen.mirror {
            self.band((w - a.0, a.1, last), (w - b.0, b.1, r), len);
        }
        if matches!(self.stroke.pen.ink, ink::CRAYON | ink::CHALK) {
            self.crumbs(b, r, len);
        }
    }
    /// A pastel takes along what it is drawn over, and gives its own colour back slowly.
    fn pick_up(&mut self, (x, y): (f32, f32), len: f32) {
        if !self.inside(x as i32, y as i32) || x < 0.0 || y < 0.0 {
            return;
        }
        let at = y as usize * self.w + x as usize;
        let c = self.stroke.pen.color;
        let own = [c & 31, c >> 5 & 31, c >> 10 & 31];
        let v = if self.cover[at] != 0 { self.before[at] } else { self.flat[at] };
        let there = [v & 31, v >> 5 & 31, v >> 10 & 31];
        let painted = (self.layer[0][at] | self.layer[1][at]) & PAINT != 0;
        let take = if painted { (len * 0.05).min(0.35) } else { 0.0 };
        for i in 0..3 {
            let l = &mut self.stroke.load[i];
            *l += (own[i] as f32 - *l) * (len * 0.03).min(0.3);
            *l += (there[i] as f32 - *l) * take;
        }
    }
    /// One straight piece of a stroke with round ends: `x`, `y` and half its width at both ends
    fn band(&mut self, a: (f32, f32, f32), b: (f32, f32, f32), len: f32) {
        let pen = self.stroke.pen;
        // a felt tip is cut to an edge: narrow from left to right
        let felt = matches!(pen.ink, ink::MARKER | ink::LIGHT);
        let (sx, lean) = if felt { (2.4, 0.5) } else { (1.0, 0.0) };
        let wide = a.2.max(b.2) + 1.0;
        let reach = if felt { wide / sx + wide * lean / sx } else { wide };
        let (x0, x1) = (a.0.min(b.0) - reach, a.0.max(b.0) + reach);
        let (y0, y1) = (a.1.min(b.1) - wide, a.1.max(b.1) + wide);
        let (mut x, mut y) = (libm::floorf(x0) as i32, libm::floorf(y0) as i32);
        let (mut w, mut h) = (libm::ceilf(x1) as i32 - x, libm::ceilf(y1) as i32 - y);
        if !self.cut(&mut x, &mut y, &mut w, &mut h) {
            return;
        }
        self.touch(x, y, x + w, y + h);
        self.spent = self.spent.wrapping_add((w * h) as u32);
        // into the space where the tip is round
        let round = |p: (f32, f32)| (p.0 * sx + p.1 * lean, p.1);
        let (pa, pb) = (round((a.0, a.1)), round((b.0, b.1)));
        let (dx, dy, dr) = (pb.0 - pa.0, pb.1 - pa.1, b.2 - a.2);
        let far = dx * dx + dy * dy;
        let per = if far > 0.0001 { 1.0 / far } else { 0.0 };
        let l = self.stroke.load;
        let color = match pen.ink {
            ink::RAINBOW => hue((self.stroke.hue >> 8) as u32),
            ink::PASTEL => PAINT | (l[2] as u16) << 10 | (l[1] as u16) << 5 | l[0] as u16,
            _ => pen.color,
        };
        let dark = paper::is_dark(self.paper);
        let flow = (len * 0.3 + 0.1).min(0.9) * 255.0;
        for y in y..y + h {
            let py = y as f32 + 0.5;
            let mut qx = (x as f32 + 0.5) * sx + py * lean;
            let row = y as usize * self.w;
            let tooth = (y as usize & 63) * GRAIN;
            for x in x as usize..(x + w) as usize {
                let (ex, ey) = (qx - pa.0, py - pa.1);
                qx += sx;
                let t = ((ex * dx + ey * dy) * per).clamp(0.0, 1.0);
                let r = a.2 + dr * t;
                let (ex, ey) = (ex - dx * t, ey - dy * t);
                let d = ex * ex + ey * ey;
                let out = r + 0.5;
                if d >= out * out {
                    continue;
                }
                let at = row + x;
                // how deep inside the edge, in points
                let deep = out - libm::sqrtf(d);
                // the paper's tooth, and a finer one in it
                let fine = TOOTH[((y as usize * 3 + 17) & 63) * GRAIN + ((x * 3) & 63)] as f32;
                let g = (TOOTH[tooth + (x & 63)] as f32 + fine) * 0.5;
                let k = match pen.ink {
                    ink::PENCIL => deep.min(1.0) * ((350.0 - g) * 0.86).clamp(60.0, 218.0),
                    ink::MARKER => deep.min(1.0) * 168.0,
                    ink::LIGHT if dark => deep.min(1.0) * 120.0,
                    // wax fills the tooth where the hand leans on it, the rim only touches it
                    ink::CRAYON => {
                        ((136.0 + (deep * 34.0).min(56.0) - g) * 5.0).clamp((deep * 30.0 - 30.0).min(64.0), 234.0)
                    }
                    ink::CHALK => ((104.0 + (deep * 34.0).min(66.0) - g) * 5.0).clamp(0.0, 206.0),
                    ink::PASTEL => {
                        let soft = (deep / (r * 0.6 + 0.5)).min(1.0);
                        let was = self.cover[at] as f32;
                        let more = flow * soft * ((290.0 - g) * 0.0056).clamp(0.2, 1.0);
                        was + more * (240.0 - was).max(0.0) * 0.0042
                    }
                    _ => deep.min(1.0) * 255.0,
                } as u8;
                if k <= self.cover[at] {
                    continue;
                }
                let color = match pen.ink {
                    ink::GEL => glitter(color, at as u32, pen.seed),
                    _ => color,
                };
                self.soft(at, k, color, pen.ink == ink::LIGHT && !dark);
            }
        }
    }
    /// So much (255 all) of a colour at a point, over what was there before this stroke
    fn soft(&mut self, at: usize, k: u8, color: u16, through: bool) {
        if self.cover[at] == 0 {
            let own = self.layer[self.active as usize & 1][at];
            self.before[at] = if own & PAINT != 0 { own } else { self.flat[at] };
        }
        self.cover[at] = k;
        let was = self.before[at];
        let color = if through { multiply(was, color) } else { color };
        self.put(at, mix(was, color, (k as u32 * 33) >> 8));
    }
    /// Wax and chalk break off beside the line.
    fn crumbs(&mut self, (x, y): (f32, f32), r: f32, len: f32) {
        self.stroke.crumb -= len;
        while self.stroke.crumb < 0.0 {
            let v = shuffle(&mut self.stroke.rnd);
            self.stroke.crumb += 7.0 + (v >> 27) as f32;
            let (a, b) = ((v & 255) as f32 / 127.5 - 1.0, (v >> 8 & 255) as f32 / 127.5 - 1.0);
            let d = libm::sqrtf(a * a + b * b);
            if d < 0.2 {
                continue;
            }
            let far = r + 0.8 + (v >> 16 & 3) as f32 * 0.7;
            let (x, y) = ((x + a / d * far) as i32, (y + b / d * far) as i32);
            if !self.inside(x, y) {
                continue;
            }
            self.touch(x, y, x + 1, y + 1);
            let at = y as usize * self.w + x as usize;
            if self.cover[at] == 0 {
                self.soft(at, 90 + (v >> 18 & 127) as u8, self.stroke.pen.color, false);
            }
        }
    }

    // ---- the pens of the DSi edition

    fn dab(&mut self) {
        let s = &self.stroke;
        let (d, x, y) = ((s.width >> 8).max(1), s.c.0 >> 8, s.c.1 >> 8);
        self.dab_at(x, y, d);
        if self.stroke.pen.mirror {
            self.dab_at(self.w as i32 - 1 - x, y, d);
        }
    }
    fn dab_at(&mut self, x: i32, y: i32, d: i32) {
        let (left, top) = (x - (d >> 1), y - (d >> 1));
        let (x0, y0) = (left.max(0), top.max(0));
        let (x1, y1) = ((left + d).min(self.w as i32), (top + d).min(self.h as i32));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        self.touch(x0, y0, x1, y1);
        self.spent = self.spent.wrapping_add((d * d) as u32);
        let pen = self.stroke.pen;
        if pen.ink == ink::SPRAY {
            // a cloud that thickens the longer the hand stays
            let r = d / 2;
            for _ in 0..3 + d * d / 40 {
                let v = shuffle(&mut self.stroke.rnd);
                let (a, b) = ((v & 255) as i32 - 128, (v >> 8 & 255) as i32 - 128);
                if a * a + b * b > 128 * 128 {
                    continue;
                }
                let far = if v >> 16 & 3 != 0 { 176 } else { 128 };
                let (px, py) = (x + a * r / far, y + b * r / far);
                if px >= x0 && px < x1 && py >= y0 && py < y1 {
                    self.put(py as usize * self.w + px as usize, pen.color);
                }
            }
            return;
        }
        self.covered = true;
        if matches!(pen.ink, old::MARKER | old::LIGHT) {
            // a slanted felt tip: narrow from left to right, tall
            let n = d / 3 + 1;
            for j in 0..d {
                self.dab_row(x - n / 2 + (d / 2 - j) / 4, top + j, n, 9);
            }
            return;
        }
        self.round_span(d);
        for j in 0..d {
            let n = self.span[j as usize] as i32;
            self.dab_row(x - n / 2, top + j, n, j.min(d - 1 - j));
        }
    }
    fn round_span(&mut self, d: i32) {
        if d == self.span_of {
            return;
        }
        self.span_of = d;
        for y in 0..d {
            let b = 2 * y + 1 - d;
            let more = if d > 3 { d / 3 } else { 0 };
            let n = (0..d).filter(|x| (2 * x + 1 - d) * (2 * x + 1 - d) + b * b <= d * d + more).count();
            self.span[y as usize] = n as u8;
        }
    }
    fn dab_row(&mut self, start: i32, y: i32, n: i32, from_edge: i32) {
        if y < 0 || y >= self.h as i32 {
            return;
        }
        let (x0, x1) = (start.max(0), (start + n).min(self.w as i32));
        let pen = self.stroke.pen;
        let color = if pen.ink == old::RAINBOW { hue((self.stroke.hue >> 8) as u32) } else { pen.color };
        let row = y as usize * self.w;
        for i in x0..x1 {
            let at = row + i as usize;
            let v = match pen.ink {
                ink::DOT | old::BRUSH | old::RAINBOW => {
                    self.put(at, color);
                    continue;
                }
                ink::ERASER => {
                    self.wipe(at);
                    continue;
                }
                _ if self.cover[at] != 0 => continue,
                old::MARKER => mix(self.under(at), color, 21),
                old::LIGHT if paper::is_dark(self.paper) => mix(self.under(at), color, 15),
                old::LIGHT => multiply(self.under(at), color),
                old::GEL => glitter(color, at as u32, pen.seed),
                _ => {
                    let edge = if i - start < x1 - 1 - i { i - start } else { start + n - 1 - i }.min(from_edge);
                    let (x, y) = (i as usize, y as usize);
                    let g = TOOTH[(y & 63) * GRAIN + (x & 63)] as i32;
                    let k = match pen.ink {
                        old::CRAYON => {
                            // wax catches the raised grain first, the rim is thinner
                            let limit = [128, 178, 216][edge.clamp(0, 2) as usize];
                            match g {
                                _ if g > limit => continue,
                                _ if g > limit - 40 => 20,
                                _ => 28,
                            }
                        }
                        old::CHALK => {
                            let limit = if edge < 1 { 96 } else { 158 };
                            let g = (g + TOOTH[((y * 3 + 17) & 63) * GRAIN + ((x * 3) & 63)] as i32) >> 1;
                            match g {
                                _ if g > limit => continue,
                                _ if g > limit - 28 => 13,
                                _ => 25,
                            }
                        }
                        old::PENCIL if n > 1 && g > if edge < 1 { 206 } else { 238 } => continue,
                        _ if n > 1 => 25,
                        _ => 28,
                    };
                    mix(self.under(at), color, k)
                }
            };
            self.cover[at] = 1;
            self.put(at, v);
        }
    }
    fn under(&self, at: usize) -> u16 {
        let v = self.layer[self.active as usize & 1][at];
        if v & PAINT != 0 {
            v
        } else {
            self.flat[at]
        }
    }
    fn put(&mut self, at: usize, v: u16) {
        self.layer[self.active as usize & 1][at] = v;
        self.show(at, v);
    }
    fn wipe(&mut self, at: usize) {
        let l = self.active as usize & 1;
        if self.layer[l][at] == 0 {
            return;
        }
        self.layer[l][at] = 0;
        let below = if l == 1 && self.visible & 1 != 0 { self.layer[0][at] } else { 0 };
        let v = if below & PAINT != 0 { below } else { paper_at(self.paper, at % self.w, at / self.w) };
        self.show(at, v);
    }
    /// The picture changes only where nothing covers the layer that is drawn on.
    fn show(&mut self, at: usize, v: u16) {
        let l = self.active & 1;
        let covered = l == 0 && self.visible & 2 != 0 && self.layer[1][at] & PAINT != 0;
        if !covered && self.visible >> l & 1 != 0 {
            self.flat[at] = v;
        }
    }

    // ---- shapes, fills, pieces: between `begin` and `end`

    /// With the pen between two points, or full of its colour. Whole points.
    pub fn shape(&mut self, pen: &Pen, shape: Shape, a: (i32, i32), b: (i32, i32)) {
        self.note(|t, l| t.shape(l, pen, shape, a, b));
        let mut pen = *pen;
        pen.color |= PAINT;
        pen.ink = match pen.ink {
            old::BRUSH => ink::DOT,
            ink::BRUSH => ink::PEN,
            i => i,
        };
        let q = |v: i32| v * 256 + 128;
        let ((x0, y0), (x1, y1)) = (a, b);
        match shape {
            Shape::FullBox | Shape::FullOval => {
                let (x0, x1, y0, y1) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
                let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
                for side in 0..=pen.mirror as i32 {
                    let left = if side == 1 { self.w as i32 - 1 - x1 } else { x0 };
                    for j in (-y0).max(0)..h.min(self.h as i32 - y0) {
                        let mut inset = 0;
                        if shape == Shape::FullOval {
                            let b = 2 * j + 1 - h;
                            inset = (w - ((h * h - b * b) as u32).isqrt() as i32 * w / h) / 2;
                        }
                        self.solid(left + inset, left + w - 1 - inset, y0 + j, pen.color);
                    }
                }
            }
            Shape::Line => {
                self.start(&pen, (q(x0), q(y0)));
                self.run((q(x1), q(y1)));
            }
            Shape::Box => {
                self.start(&pen, (q(x0), q(y0)));
                for (x, y) in [(x1, y0), (x1, y1), (x0, y1), (x0, y0)] {
                    self.run((q(x), q(y)));
                }
            }
            Shape::Oval => {
                let (mx, my) = ((q(x0) + q(x1)) / 2, (q(y0) + q(y1)) / 2);
                let (rx, ry) = ((x1 - x0).abs() * 128, (y1 - y0).abs() * 128);
                self.start(&pen, (mx + rx, my));
                for a in 1..=128 {
                    self.run((mx + rx * sine(a + 32) / 255, my + ry * sine(a) / 255));
                }
            }
        }
    }
    fn solid(&mut self, x0: i32, x1: i32, y: i32, color: u16) {
        let (x0, x1) = (x0.max(0), x1.min(self.w as i32 - 1));
        if y < 0 || y >= self.h as i32 || x0 > x1 {
            return;
        }
        self.touch(x0, y, x1 + 1, y + 1);
        for x in x0..=x1 {
            self.put(y as usize * self.w + x as usize, color);
        }
    }
    /// Fills what looks alike round a point. A colour without `PAINT` does it as a brush would: fine differences and what is
    /// printed on the paper do not stop it, and it goes under the soft edge of a line. With `PAINT` only equal points count.
    pub fn fill(&mut self, x: i32, y: i32, color: u16) {
        self.pour(x, y, color, false);
        self.poured();
    }
    /// The same as a step of its own that takes some pictures (`work`), so that nothing has to wait for a large sheet.
    pub fn fill_slowly(&mut self, x: i32, y: i32, color: u16) {
        if self.begin() {
            self.pour(x, y, color, true);
            if self.flood.is_none() {
                self.end();
            }
        }
    }
    /// What is still being poured is done now.
    pub fn poured(&mut self) {
        while self.pours(u32::MAX >> 1) {}
    }
    fn pour(&mut self, x: i32, y: i32, color: u16, ends: bool) {
        self.poured();
        if !self.inside(x, y) {
            return;
        }
        self.note(|t, l| t.fill(l, x, y, color));
        self.uncover();
        self.covered = true;
        let kind = color & PAINT == 0;
        let at = y as usize * self.w + x as usize;
        let old = if kind && self.prints() && self.is_bare(at) { plain(self.paper) } else { self.flat[at] };
        let mut open = Vec::with_capacity(512);
        open.push((x as u16, y as u16));
        self.flood =
            Some(Flood { like: Like { kind, old }, color: color | PAINT, open, full: false, does: Pour::Flows, ends });
    }
    fn is_bare(&self, at: usize) -> bool {
        let there = |l: usize| if self.visible >> l & 1 != 0 { self.layer[l][at] & PAINT } else { 0 };
        there(0) | there(1) == 0
    }
    /// Goes on with a fill until about `most` points were looked at. True while there is more.
    fn pours(&mut self, most: u32) -> bool {
        let Some(mut f) = self.flood.take() else { return false };
        let from = self.spent;
        while self.spent.wrapping_sub(from) < most {
            f.does = match f.does {
                Pour::Flows => {
                    self.flows(&mut f, from, most);
                    match (f.open.is_empty(), core::mem::take(&mut f.full)) {
                        (true, true) => Pour::Seeks(0),
                        (true, false) if f.like.kind => Pour::Rims(0),
                        (true, false) => Pour::Lays(0),
                        (false, full) => {
                            f.full = full;
                            Pour::Flows
                        }
                    }
                }
                Pour::Seeks(y) if y == self.h => Pour::Flows,
                Pour::Seeks(y) => {
                    self.seeks(&mut f, y);
                    Pour::Seeks(y + 1)
                }
                Pour::Rims(y) if y == self.h => Pour::Lays(0),
                Pour::Rims(y) => {
                    self.rims(y);
                    Pour::Rims(y + 1)
                }
                Pour::Lays(y) if y == self.h => {
                    if f.ends {
                        self.end();
                    }
                    return false;
                }
                Pour::Lays(y) => {
                    self.lays(&f, y);
                    Pour::Lays(y + 1)
                }
            };
        }
        self.flood = Some(f);
        true
    }
    /// From row to row: `cover` becomes 1 where the colour goes. What finds no room among the open rows is looked for afterwards.
    fn flows(&mut self, f: &mut Flood, from: u32, most: u32) {
        let (w, h, printed, blank) = (self.w, self.h, f.like.kind && self.prints(), plain(self.paper));
        while self.spent.wrapping_sub(from) < most {
            let Some((x, y)) = f.open.pop() else { return };
            let (x, y) = (x as usize, y as usize);
            let like = f.like;
            let same = |at: usize, v: u16| like.has(if printed && self.is_bare(at) { blank } else { v });
            let row = y * w;
            if self.cover[row + x] != 0 {
                continue;
            }
            let (flat, cover) = (&self.flat[row..row + w], &self.cover[row..row + w]);
            let (mut a, mut b) = (x, x);
            while a > 0 && cover[a - 1] == 0 && same(row + a - 1, flat[a - 1]) {
                a -= 1;
            }
            while b + 1 < w && cover[b + 1] == 0 && same(row + b + 1, flat[b + 1]) {
                b += 1;
            }
            for next in [y.wrapping_sub(1), y + 1] {
                if next >= h {
                    continue;
                }
                let row = next * w;
                let (flat, cover) = (&self.flat[row + a..=row + b], &self.cover[row + a..=row + b]);
                let mut inside = false;
                for (i, (&v, &c)) in flat.iter().zip(cover).enumerate() {
                    let open = c == 0 && same(row + a + i, v);
                    if open && !inside {
                        if f.open.len() < 2048 {
                            f.open.push(((a + i) as u16, next as u16));
                        } else {
                            f.full = true;
                        }
                    }
                    inside = open;
                }
            }
            self.cover[row + a..=row + b].fill(1);
            self.spent = self.spent.wrapping_add((b - a) as u32 + 8);
        }
    }
    /// Points of a row beside the filled ones that had no room before
    fn seeks(&mut self, f: &mut Flood, y: usize) {
        let (w, h, printed, blank) = (self.w, self.h, f.like.kind && self.prints(), plain(self.paper));
        let cover = &self.cover;
        for x in 0..w {
            let at = y * w + x;
            let near = x > 0 && cover[at - 1] == 1
                || x < w - 1 && cover[at + 1] == 1
                || y > 0 && cover[at - w] == 1
                || y < h - 1 && cover[at + w] == 1;
            if near && cover[at] == 0 && f.like.has(if printed && self.is_bare(at) { blank } else { self.flat[at] }) {
                if f.open.len() < 2048 {
                    f.open.push((x as u16, y as u16));
                } else {
                    f.full = true;
                }
            }
        }
        self.spent = self.spent.wrapping_add(w as u32);
    }
    /// The rim: a line's soft edge has something of the old colour in it, and gets as much of the new one.
    fn rims(&mut self, y: usize) {
        let w = self.w;
        let (above, rest) = self.cover.split_at_mut(y * w);
        let (row, below) = rest.split_at_mut(w);
        let mut above = above.len().checked_sub(w).map(|from| &mut above[from..]);
        let mut below = below.get_mut(..w);
        for x in 0..w {
            if row[x] != 1 {
                continue;
            }
            let edge = |c: &mut u8| *c += (*c == 0) as u8 * 2;
            if x > 0 {
                edge(&mut row[x - 1]);
            }
            if x + 1 < w {
                edge(&mut row[x + 1]);
            }
            for r in [&mut above, &mut below].into_iter().flatten() {
                edge(&mut r[x]);
            }
        }
        self.spent = self.spent.wrapping_add(w as u32 / 2);
    }
    /// The colour comes to a row.
    fn lays(&mut self, f: &Flood, y: usize) {
        let row = y * self.w;
        let cells = &self.cover[row..row + self.w];
        self.spent = self.spent.wrapping_add(16);
        let Some(first) = cells.iter().position(|&v| v != 0) else { return };
        let last = cells.iter().rposition(|&v| v != 0).unwrap_or(first);
        self.spent = self.spent.wrapping_add((last - first) as u32 / 2);
        self.touch(first as i32, y as i32, last as i32 + 1, y as i32 + 1);
        for at in row + first..=row + last {
            match self.cover[at] {
                1 => self.put(at, f.color),
                2 => {
                    let v = self.flat[at];
                    let own = unlike(v, f.like.old).min(EDGE) * 32 / EDGE;
                    // over a line that lies in front, the front layer stays as it is
                    if own < 32 && (self.active == 1 || self.layer[1][at] & PAINT == 0) {
                        self.put(at, mix(f.color, v, own));
                    } else if self.active == 0 && self.layer[0][at] & PAINT == 0 {
                        self.put(at, f.color);
                    }
                }
                _ => {}
            }
        }
    }
    /// Paint of a picture, `w` wide, its upper left corner at a place, each point `scale` (1 to 4) points large
    pub fn paste(&mut self, px: &[u16], w: usize, x: i32, y: i32, scale: u8) {
        if w == 0 || w > px.len() || !(1..=4).contains(&scale) {
            return;
        }
        self.note(|t, l| t.paste(l, px, w, x, y, scale));
        self.paste_at(px, w, x, y, scale);
    }
    fn paste_at(&mut self, px: &[u16], w: usize, x: i32, y: i32, scale: u8) {
        let s = scale as i32;
        let (mut x0, mut y0, mut dw, mut dh) = (x, y, w as i32 * s, (px.len() / w.max(1)) as i32 * s);
        if !self.cut(&mut x0, &mut y0, &mut dw, &mut dh) {
            return;
        }
        self.touch(x0, y0, x0 + dw, y0 + dh);
        for j in y0..y0 + dh {
            let from = &px[((j - y) / s) as usize * w..][..w];
            for i in x0..x0 + dw {
                let v = from[((i - x) / s) as usize];
                if v & PAINT != 0 {
                    self.put(j as usize * self.w + i as usize, v);
                }
            }
        }
    }
    /// What lies on the layer in a box; outside of the sheet there is nothing.
    pub fn piece(&self, x: i32, y: i32, w: i32, h: i32) -> Res<Vec<u16>> {
        let mut out = Vec::new();
        out.try_reserve_exact(w.max(0) as usize * h.max(0) as usize).map_err(|_| Error::NoMemory)?;
        let l = &self.layer[self.active as usize & 1];
        for j in y..y + h {
            for i in x..x + w {
                out.push(if self.inside(i, j) { l[j as usize * self.w + i as usize] } else { 0 });
            }
        }
        Ok(out)
    }
    /// Takes everything in a box off the layer.
    pub fn erase_box(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let (mut x0, mut y0, mut dw, mut dh) = (x, y, w, h);
        if !self.cut(&mut x0, &mut y0, &mut dw, &mut dh) {
            return;
        }
        self.note(|t, l| t.cut(l, x, y, w, h));
        self.touch(x0, y0, x0 + dw, y0 + dh);
        for j in y0..y0 + dh {
            self.layer[self.active as usize & 1][j as usize * self.w + x0 as usize..][..dw as usize].fill(0);
        }
        self.flatten(x0, y0, dw, dh);
    }
    /// The other way round: left and right, or `upside` down
    pub fn flip(&mut self, upside: bool) {
        self.note(|t, l| t.flip(l, upside));
        self.touch_all();
        let w = self.w;
        for l in &mut self.layer {
            if upside {
                let (above, below) = l.split_at_mut(self.h / 2 * w);
                let below = &mut below[self.h % 2 * w..];
                for (a, b) in above.chunks_exact_mut(w).zip(below.chunks_exact_mut(w).rev()) {
                    a.swap_with_slice(b);
                }
            } else {
                l.chunks_exact_mut(w).for_each(|r| r.reverse());
            }
        }
        self.flatten(0, 0, self.w as i32, self.h as i32);
    }
    /// The front layer onto the one behind
    pub fn merge(&mut self) {
        self.note(|t, l| t.merge(l));
        self.touch_all();
        self.visible = 3;
        let [below, above] = &mut self.layer;
        for (b, a) in below.iter_mut().zip(above) {
            if *a & PAINT != 0 {
                *b = core::mem::take(a);
            }
        }
        self.flatten(0, 0, self.w as i32, self.h as i32);
    }
    /// The two layers change places.
    pub fn swap(&mut self) {
        self.note(|t, l| t.swap(l));
        self.touch_all();
        self.layer.swap(0, 1);
        self.flatten(0, 0, self.w as i32, self.h as i32);
    }
    /// Everything off the layer
    pub fn erase(&mut self) {
        self.note(|t, l| t.erase(l));
        self.touch(0, 0, self.w as i32, self.h as i32);
        self.layer[self.active as usize & 1].fill(0);
        self.flatten(0, 0, self.w as i32, self.h as i32);
    }
    fn touch_all(&mut self) {
        let active = self.active;
        for l in 0..2 {
            self.active = l;
            self.touch(0, 0, self.w as i32, self.h as i32);
        }
        self.active = active;
    }
}
/// Two colours that a fill takes for the same, and how far from it a line is only line: sums of the three differences
const ALIKE: u32 = 5;
const EDGE: u32 = 30;
fn unlike(a: u16, b: u16) -> u32 {
    let part = |at: u16| (a >> at & 31).abs_diff(b >> at & 31) as u32;
    part(0) + part(5) + part(10)
}
/// Mostly the colour, some lighter and a few white flakes
fn glitter(color: u16, at: u32, seed: u16) -> u16 {
    let r = at.wrapping_add(seed as u32).wrapping_mul(2654435761);
    match (r ^ r >> 15).wrapping_mul(2246822519) >> 24 {
        0..10 => 0xffff,
        10..60 => mix(color, 0xffff, 15),
        237.. => mix(color, PAINT, 7),
        _ => color,
    }
}
/// 128 steps for a turn, -255 to 255
fn sine(a: i32) -> i32 {
    const QUARTER: [u8; 33] = [
        0, 13, 25, 37, 50, 62, 74, 86, 98, 109, 120, 131, 142, 152, 162, 171, 180, 189, 197, 205, 212, 219, 225, 231,
        236, 240, 244, 247, 250, 252, 254, 255, 255,
    ];
    let a = a & 127;
    let v = QUARTER[match a {
        0..32 => a,
        32..64 => 64 - a,
        64..96 => a - 64,
        _ => 128 - a,
    } as usize] as i32;
    if a < 64 {
        v
    } else {
        -v
    }
}
