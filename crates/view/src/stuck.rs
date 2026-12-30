// SPDX-License-Identifier: MIT
//! The sticky notes of the song that plays. One comes when its moment does: it unfolds beside the cover of the upper screen, stays a
//! few seconds and folds itself back into its corner. Another corner, at the end of the title below, unfolds it by hand. The same for
//! all themes; only where it has room is known for each (`place`).
use crate::{
    art, kit,
    model::{Model, Playing, Setting},
    scene::Moment,
    screens::Above,
    skin::{Feel, Pen},
};
use alloc::{vec, vec::Vec};
use ft_draw::{list, tiled, Blend, Fill, Font, List, Rect, Rgba, Tex, Upload};
use ft_drawer::sticky::{Look, Slip, LETTERS, PAPERS, SHOWN};
use ft_text::{turn, wrap};

/// The upper screen has the note in this size.
const W: f32 = SHOWN.0 as f32;
const H: f32 = SHOWN.1 as f32;
/// Milliseconds that a note lies open by itself, and when another one waits already
const OPEN: u32 = 6000;
const SHORT: u32 = 3000;
/// Seconds in which it unfolds
const FOLD: f32 = 0.35;
/// Milliseconds: what is further than this from the last picture was sought and not heard. A note on the whole song comes with its
/// beginning, also when the card was slow.
const JUMP: u32 = 2500;
const BEGINNING: u32 = 8000;
/// The fold runs at a right angle to this. The note is stuck on at its upper left corner.
const FALL: (f32, f32) = (0.8, 0.6);
/// How far the fold is from that corner: when the note is folded up; what stands off when it is open
const CLOSED: f32 = 17.0;
const LIFTED: f32 = 11.0;
/// The most of its back that is seen
const BACK: f32 = 26.0;
/// Where the corner below is touched, and its sides
pub const TOUCH: Rect = Rect::new(284.0, 32.0, 36.0, 20.0);
const EAR: (f32, f32, f32) = (313.0, 33.0, 15.0);

/// What `Setting::Notes` says
const CORNER: i32 = 1;
const HIDDEN: i32 = 2;

#[derive(Default)]
pub struct Stuck {
    /// Of the notes that are known here (`Slips::stamp`), and the song they stick to
    stamp: u32,
    song: u64,
    /// The one that is open or was last
    pub shown: usize,
    /// The others that come after it
    queue: Vec<usize>,
    open: bool,
    /// 0: a corner, 1: open
    t: f32,
    /// Milliseconds since it unfolded by itself. `None`: the hand has unfolded it, and it stays.
    since: Option<u32>,
    /// So many more are seen before the hand has been through all of them.
    left: usize,
    /// Place in the song at the last step
    ms: u32,
    /// The drawn note that lies in `Tex::STUCK`
    chip: Option<(u32, usize)>,
    rest: u32,
}
impl Stuck {
    /// Moves on. True if it looks different. `ms`: since the last time, also after a rest
    pub fn step(&mut self, w: &Moment, ms: u32) -> bool {
        self.rest = u32::MAX;
        let m = w.model;
        let how = m.setting(Setting::Notes);
        let Some(s) = m.slips().filter(|s| how != HIDDEN && !s.list.is_empty()) else {
            let was = self.stamp != 0;
            *self = Stuck { chip: self.chip, rest: u32::MAX, ..Stuck::default() };
            return was;
        };
        let now = m.now();
        let mut moved = false;
        let fresh = self.song != s.song;
        if self.stamp != s.stamp {
            moved = true;
            if fresh {
                *self = Stuck { chip: self.chip, song: s.song, ms: now.ms, ..Stuck::default() };
                // the notes may have needed a moment to be found
                self.ms = if now.ms < BEGINNING { 0 } else { now.ms };
            } else {
                // one was written, changed or thrown away: what was here may be another one now
                (self.open, self.t, self.left) = (false, 0.0, 0);
                self.queue.clear();
                self.shown = self.shown.min(s.list.len() - 1);
            }
            // one that was stuck on just now shows that it is there
            self.queue.extend(s.list.iter().position(|n| n.fresh && how != CORNER));
            self.stamp = s.stamp;
        }
        let from = core::mem::replace(&mut self.ms, now.ms);
        if now.state == Playing::Yes && how != CORNER {
            let heard = now.ms >= from && now.ms - from <= if fresh { BEGINNING } else { JUMP };
            for (i, n) in s.list.iter().enumerate().filter(|_| heard) {
                let due = match n.at {
                    None => fresh && now.ms < BEGINNING,
                    Some(at) => at <= now.ms && (at > from || from == 0),
                };
                if due && !self.queue.contains(&i) && !(self.open && self.shown == i) {
                    self.queue.push(i);
                    // it comes by itself, also after the hand was here, so it folds itself up again
                    self.left = 0;
                }
            }
            let next = s.list.iter().filter_map(|n| n.at).filter(|&at| at > now.ms).min();
            self.rest = next.map_or(u32::MAX, |at| at - now.ms);
        }
        if self.t == 0.0 && !self.open && !self.queue.is_empty() {
            self.shown = self.queue.remove(0);
            self.open = true;
            self.since = (self.left == 0).then_some(0);
            moved = true;
        } else if self.open {
            self.since = self.since.map(|t| t.saturating_add(ms));
        }
        if self.open {
            let most = if self.queue.is_empty() { OPEN } else { SHORT };
            match self.since {
                Some(t) if t >= most => self.open = false,
                Some(t) => self.rest = self.rest.min(most - t),
                None if !self.queue.is_empty() => self.open = false,
                None => {}
            }
        }
        // where nothing moves by itself it is there at once
        let dt = if w.still() { 1.0 } else { w.dt };
        moved | kit::toward(&mut self.t, self.open as u8 as f32, dt, FOLD)
    }
    /// The corner below was touched: the note unfolds, then the next one, and after the last one it lies folded again.
    pub fn tap(&mut self, m: &dyn Model) -> bool {
        let Some(n) = m.slips().map(|s| s.list.len()).filter(|&n| n > 0) else { return false };
        if !self.open {
            self.queue.insert(0, self.shown.min(n - 1));
            self.left = n;
            return true;
        }
        if self.since.take().is_some() {
            // it came by itself, the others are still to be seen
            self.left = n;
        }
        self.left = self.left.saturating_sub(1);
        self.open = false;
        self.queue.clear();
        if self.left > 0 {
            self.queue.push((self.shown + 1) % n);
        }
        self.left > 0
    }
    /// The note that is open
    pub fn seen<'a>(&self, m: &'a dyn Model) -> Option<&'a Slip> {
        m.slips()?.list.get(self.shown).filter(|_| self.open)
    }
    /// Milliseconds until something here changes by itself
    pub fn rest(&self) -> u32 {
        self.rest
    }
    pub fn uploads(&mut self, m: &dyn Model, to: &mut Vec<Upload>) {
        let slip = m.slips().and_then(|s| s.list.get(self.shown));
        let Some(Look::Dots(dots)) = slip.filter(|_| self.stamp != 0).map(|s| &s.look) else {
            if self.stamp == 0 && self.chip.take().is_some() {
                to.push(Upload { tex: Tex::STUCK, what: Fill::Drop });
            }
            return;
        };
        // while it is folded up its picture is not seen
        if self.chip == Some((self.stamp, self.shown)) || !self.open {
            return;
        }
        if self.chip.is_none() {
            to.push(Upload { tex: Tex::STUCK, what: Fill::Make { w: 128, h: 128, clear: true, smooth: true } });
        }
        self.chip = Some((self.stamp, self.shown));
        // the highest bit goes to the lowest, and red before blue
        let point = |x, y| {
            dots.get(y * SHOWN.0 + x).map_or(0, |&v: &u16| (v & 31) << 11 | (v & 0x3E0) << 1 | v >> 9 & 62 | v >> 15)
        };
        let tiles = tiled(SHOWN.0, SHOWN.1, point);
        to.push(Upload {
            tex: Tex::STUCK,
            what: Fill::Part { x: 0, y: 0, w: SHOWN.0 as u16, h: SHOWN.1 as u16, tiles },
        });
    }

    /// Distance of the fold from the glued corner and how far the note has opened.
    fn fold(&self) -> (f32, f32) {
        let t = self.t * self.t * (3.0 - 2.0 * self.t);
        (CLOSED + (W * FALL.0 + H * FALL.1 - LIFTED - CLOSED) * t, t)
    }
    /// The part of the scene hidden all the way down to the bottom edge of the paper.
    pub fn covers(&self, m: &dyn Model, group: u16) -> Option<Rect> {
        if self.stamp == 0 || self.t <= 0.0 {
            return None;
        }
        m.slips()?.list.get(self.shown)?;
        let w = (self.fold().0 - H * FALL.1) / FALL.0;
        let (x, y) = place(group, Above::Scene);
        (w > 0.0).then_some(Rect::new(x, y, w, H))
    }
    /// On the upper screen
    pub fn draw(&self, p: &mut Pen, group: u16, above: Above) {
        let m = p.m.model;
        let Some(slip) = m.slips().filter(|_| self.stamp != 0).and_then(|s| s.list.get(self.shown)) else { return };
        let at = place(group, above);
        let (d, t) = self.fold();
        let most = W * FALL.0 + H * FALL.1;
        let paper = Rgba::hex(PAPERS[slip.color as usize % 8]);
        let sheet = vec![(0.0, 0.0), (W, 0.0), (W, H), (0.0, H)];
        let front = cut(&sheet, FALL, d);
        shadow(p.list, &front, at);
        // the glue holds its upper edge down
        let c = |y: f32| paper.mix(Rgba::BLACK, 0.06 * (1.0 - y / 20.0).max(0.0)).mix(Rgba::WHITE, 0.12 * y / H);
        let v: Vec<_> = front.iter().map(|&(x, y)| list::corner((at.0 + x, at.1 + y), (0.0, 0.0), c(y), 0.0)).collect();
        p.list.fan(Tex::NONE, Blend::Alpha, &v);
        if self.t > 0.0 {
            match &slip.look {
                Look::Dots(_) => shape(p.list, Tex::STUCK, &front, at, &|_| Rgba::WHITE),
                Look::Words(s) => words(p, s, at, d),
            }
        }
        // what is folded over: its back, brightest where it bends
        let wide = d.min(BACK * (1.0 - 0.45 * t)).min(most - d);
        let over: Vec<_> = sheet
            .iter()
            .map(|&(x, y)| {
                let far = 2.0 * (x * FALL.0 + y * FALL.1 - d);
                (x - far * FALL.0, y - far * FALL.1)
            })
            .collect();
        let inside = [((-1.0, 0.0), 0.0), ((0.0, -1.0), 0.0), ((1.0, 0.0), W), ((0.0, 1.0), H), (FALL, d)];
        let over = inside.iter().fold(over, |poly, &(n, c)| cut(&poly, n, c));
        let band = |from: f32, to: f32| cut(&cut(&over, FALL, to), (-FALL.0, -FALL.1), -from);
        let back = paper.mix(Rgba::hex(0x604820), 0.16);
        let light = back.mix(Rgba::WHITE, 0.45);
        let edge = d - wide;
        // it throws its shade on the front
        let shade = cut(&cut(&front, FALL, edge), (-FALL.0, -FALL.1), 7.0 - edge);
        shape(p.list, Tex::NONE, &shade, at, &|s| Rgba::BLACK.fade(0.26 * (1.0 - (edge - s) / 7.0)));
        let middle = d - 0.35 * wide;
        shape(p.list, Tex::NONE, &band(edge, middle), at, &|s| back.mix(light, (s - edge) / (middle - edge).max(0.1)));
        let bend = back.mix(Rgba::BLACK, 0.12);
        shape(p.list, Tex::NONE, &band(middle, d), at, &|s| light.mix(bend, (s - middle) / (d - middle).max(0.1)));
    }
    /// The corner at the end of the title below. Under it lie those of the others.
    pub fn draw_ear(&self, p: &mut Pen, feel: Feel) {
        let m = p.m.model;
        let Some(s) = m.slips().filter(|_| self.stamp != 0) else { return };
        let n = s.list.len();
        for i in (0..n.min(3)).rev() {
            let slip = &s.list[(self.shown + i) % n];
            let paper = Rgba::hex(PAPERS[slip.color as usize % 8]);
            let side = EAR.2 + 2.0 * i as f32 + 3.0 * feel.t;
            let at = |x: f32, y: f32, c: Rgba| list::corner((EAR.0 - x, EAR.1 + y), (0.0, 0.0), c, 0.0);
            let dark = Rgba::BLACK.fade(0.3);
            p.list.fan(
                Tex::NONE,
                Blend::Alpha,
                &[at(side + 1.0, 0.0, dark), at(0.0, 0.0, dark), at(0.0, side + 1.0, dark)],
            );
            let (back, light) = (paper.mix(Rgba::hex(0x604820), 0.3), paper.mix(Rgba::WHITE, 0.15));
            p.list.fan(Tex::NONE, Blend::Alpha, &[at(side, 0.0, light), at(0.0, 0.0, back), at(0.0, side, light)]);
        }
    }
}
type Shape = Vec<(f32, f32)>;
/// Only the right, folded and bottom edges cast a visible shadow. Six points
/// inside each offset outline is under the paper even at the steepest fold.
fn shadow(l: &mut List, front: &[(f32, f32)], at: (f32, f32)) {
    let c = Rgba::BLACK.fade(0.11);
    for far in [1., 2., 3.] {
        let point =
            |(x, y): (f32, f32), inset: f32| (at.0 + 0.6 * far + (x - inset).max(0.), at.1 + far + (y - inset).max(0.));
        for pair in front[1..].windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let corners = [point(a, 0.), point(b, 0.), point(a, 6.), point(b, 6.)];
            l.quad(Tex::NONE, Blend::Alpha, corners, [(0., 0.); 4], [c; 4], [0.; 4]);
        }
    }
}

#[test]
fn shadow_matches_full_sheets_through_the_fold() {
    let chip = ft_soft::Chip::new();
    let sheet = [(0., 0.), (W, 0.), (W, H), (0., H)];
    let end = W * FALL.0 + H * FALL.1 - LIFTED;
    for step in 0..=22 {
        let front = cut(&sheet, FALL, CLOSED + (end - CLOSED) * step as f32 / 22.);
        let mut l = List::default();
        let draw = |l: &mut List| {
            shape(l, Tex::NONE, &front, (0., 0.), &|_| Rgba::WHITE);
            chip.draw(l, 132, 100, 0.).rgb
        };
        l.clear(Rgba::WHITE);
        shadow(&mut l, &front, (0., 0.));
        assert!(chip.count(&l).points < 4200);
        let seen = draw(&mut l);
        l.clear(Rgba::WHITE);
        for far in [1., 2., 3.] {
            shape(&mut l, Tex::NONE, &front, (0.6 * far, far), &|_| Rgba::BLACK.fade(0.11));
        }
        assert!(seen == draw(&mut l), "fold step {step}");
    }
}

/// What of a shape lies on this side of a line
fn cut(shape: &[(f32, f32)], n: (f32, f32), most: f32) -> Shape {
    let far = |p: (f32, f32)| p.0 * n.0 + p.1 * n.1 - most;
    let mut out = Vec::with_capacity(shape.len() + 1);
    for (i, &a) in shape.iter().enumerate() {
        let b = shape[(i + 1) % shape.len()];
        let (x, y) = (far(a), far(b));
        if x <= 0.0 {
            out.push(a);
        }
        if x * y < 0.0 {
            let t = x / (x - y);
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
    }
    out
}
/// `c`: the colour by the distance from the corner that sticks
fn shape(l: &mut List, tex: Tex, shape: &[(f32, f32)], at: (f32, f32), c: &dyn Fn(f32) -> Rgba) {
    let one = |&(x, y): &(f32, f32)| list::corner((at.0 + x, at.1 + y), (x, y), c(x * FALL.0 + y * FALL.1), 0.0);
    let v: Vec<_> = shape.iter().map(one).collect();
    l.fan(tex, Blend::Alpha, &v);
}
/// Typed words, as far as the fold leaves them free. What is read from the right begins at the right edge, and where the lifted
/// corner lies there, at the fold.
fn words(p: &mut Pen, text: &str, at: (f32, f32), d: f32) {
    const ROOM: Rect = Rect::new(9.0, 11.0, W - 18.0, H - 16.0);
    for f in [Font::Pen, Font::Body, Font::Small] {
        // handwriting may stand closer than its font says
        let step = p.letters.line(f).0.clamp(8, 19);
        let high = (ROOM.h as i32 / step).max(1) as usize;
        let feet = |i: usize| ROOM.y + ((i as i32 + 1) * step) as f32;
        let end = |i: usize, d: f32| (d - feet(i) * FALL.1) / FALL.0;
        // before the corner that has come up, and before what of it lies on the note
        let open = |i| end(i, W * FALL.0 + H * FALL.1 - 2.0 * LIFTED).min(ROOM.x + ROOM.w);
        let wide = |w: f32| wrap::wrap(text, &|c| p.letters.letter(f, c), w as i32, 1 + LETTERS);
        let mut rows = wide(ROOM.w);
        let covered = |(i, r): (usize, &core::ops::Range<usize>)| {
            let row = turn::line(text, r.clone());
            i < high && turn::from_right(&row) && p.letters.width(f, &row) as f32 > open(i) - ROOM.x
        };
        if rows.iter().enumerate().any(covered) {
            rows = wide(open(high - 1) - ROOM.x);
        }
        if rows.len() > high && f != Font::Small {
            continue;
        }
        for (i, r) in rows.into_iter().take(high).enumerate() {
            let y = ROOM.y + (i as i32 * step) as f32;
            let row = turn::line(text, r);
            let mut x = ROOM.x;
            if turn::from_right(&row) {
                x = libm::floorf(open(i) - p.letters.width(f, &row) as f32).max(x);
            }
            let end = end(i, d);
            if end > ROOM.x {
                p.list.clip(Some(Rect::new(at.0, at.1, end.min(W), H)));
                p.letters.draw(p.list, f, at.0 + x, at.1 + y, Rgba::hex(0x302622), &row);
            }
        }
        return p.list.clip(p.clip);
    }
}
/// The upper left corner of the note: on the side of the cover, away from the name of the song and from the times
fn place(group: u16, above: Above) -> (f32, f32) {
    if above == Above::Cover {
        // Keep the folded tab entirely in the left margin.
        return (8.0, 50.0);
    }
    if above != Above::Scene {
        return (64.0, 32.0);
    }
    match group {
        art::AMP => (12.0, 32.0),
        art::ARCADE => (14.0, 50.0),
        art::BERRY => (24.0, 50.0),
        art::BOOK => (236.0, 88.0),
        art::CLEAR => (256.0, 44.0),
        art::CRYSTAL => (20.0, 28.0),
        art::FOLDER => (24.0, 42.0),
        art::ION => (206.0, 40.0),
        art::JUKEBOX => (222.0, 52.0),
        art::LAGOON => (26.0, 60.0),
        art::LUNA => (20.0, 60.0),
        art::MATRIX => (8.0, 52.0),
        art::MATTE => (28.0, 34.0),
        art::METRO => (16.0, 30.0),
        art::ORBIT => (256.0, 38.0),
        art::POP => (62.0, 70.0),
        art::PRISM => (18.0, 44.0),
        art::PULSE => (66.0, 32.0),
        art::SHOP => (252.0, 46.0),
        art::SILVER => (20.0, 62.0),
        art::SODA => (28.0, 30.0),
        art::STRIDE => (12.0, 46.0),
        art::STUDIO => (4.0, 34.0),
        art::TAPE => (266.0, 46.0),
        art::TUBE => (28.0, 40.0),
        art::WHEEL => (34.0, 36.0),
        _ => (20.0, 40.0),
    }
}
