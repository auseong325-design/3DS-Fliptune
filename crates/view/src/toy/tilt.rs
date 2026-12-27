// SPDX-License-Identifier: MIT
//! The card that changes its picture when it is tilted. Rules and movement: `crates/toys/src/card.rs`. Shapes and colours: art/tilt.
//! Level it shows the cover and title of the song, tilted those of the next one. If both have the same cover the record comes out of
//! its sleeve instead; without music a bus drives by day and by night.
//! The covers are laid on the card in strips, one for each rib, before the clear ribs go over them.
//! An album without a cover has the paper that its record came in, with its name.
use super::{
    room::{self, Hold, Ink, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{self as arts, tilt as art, tilt_snd as snd},
    model::{Cover, Kind, Playing, Shelf},
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use ft_draw::{Blend, Font, Mat, Rgba, Tex};
use ft_toys::{card::Card, Event, Sound};

/// Measures in cm, as in art/tilt/make.py
const CM: f32 = 27.0;
const HALF: (f32, f32) = (2.95, 3.5);
const THICK: f32 = 0.22;
const PEN: f32 = 0.55;
/// Ribs over the picture on the upper and on the lower screen. The upper one sees it from the side and smaller: ribs that are hardly
/// two points wide would be a weave there, so each one stands for two.
const RIBS: [usize; 2] = [23, 46];
const SIDE: f32 = 138.0 / CM;
const PICTURE: (f32, f32) = (-SIDE / 2.0, 3.5 - 9.0 / CM);
/// Printed pictures begin just above the card, below the ribs.
const PRINT: f32 = THICK / 2.0 + 0.003;
/// The label in the picture of the record, as a part of its width
const LABEL: (f32, f32) = (0.31, 0.38);
/// In perspective a picture is laid in so many pieces from top to bottom, and at most so many ribs in one.
const ROWS: usize = 4;
const WIDE: [usize; 2] = [4, 8];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Shown {
    /// Nothing plays: what is printed on it
    #[default]
    House,
    Cover(Option<u32>),
    /// The record that was in this cover
    Disc(Option<u32>),
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Face {
    shown: Shown,
    title: String,
}
#[derive(Default)]
pub struct Print {
    /// What the ribs show, and what they ought to: level, tilted
    faces: [Face; 2],
    wanted: [Face; 2],
    /// Song and state of the queue that `wanted` was made for
    song: Option<(u32, u32, bool)>,
    lifted: bool,
    /// Where it was drawn last, and whether that is another place than before
    angle: f32,
    moves: bool,
}

/// What the two pictures are, and whether the second one belongs to a song that can be played
fn faces(m: &Moment) -> ([Face; 2], bool) {
    let (model, now) = (m.model, m.model.now());
    if now.state == Playing::Nothing {
        // the same bus by day and by night
        let w = m.model.words();
        // tr(The Last Bus): the title of a picture and a song: the last bus of the night
        let titles = [w.tr("빨간 버스", "The Red Bus"), w.tr("막차", "The Last Bus")];
        return (titles.map(|t| Face { shown: Shown::House, title: t.into() }), false);
    }
    let album = |song| model.find(Shelf::Albums, Kind::Song(song));
    let here = now.album.or_else(|| album(now.id));
    let row = model.find(Shelf::Queue, Kind::Song(now.id)).and_then(|i| match i + 1 {
        i if i < model.rows(Shelf::Queue) => model.row(Shelf::Queue, i),
        // round again; mixed nobody knows yet with which one
        _ if model.repeat() == 1 && !model.shuffle() => model.row(Shelf::Queue, 0),
        _ => None,
    });
    let next = match row.as_ref().map(|r| (r.kind, r.name)) {
        Some((Kind::Song(s), name)) => {
            let there = album(s);
            Face { shown: if there == here { Shown::Disc(here) } else { Shown::Cover(there) }, title: name.into() }
        }
        // the last one: its record, and who made it
        _ => {
            let title = if now.artist.is_empty() { now.title } else { now.artist };
            Face { shown: Shown::Disc(here), title: title.into() }
        }
    };
    let more = row.is_some() || model.repeat() == 1;
    ([Face { shown: Shown::Cover(here), title: now.title.into() }, next], more)
}
/// Before a cover is there, or the paper of a record that has none
fn plain(c: Cover) -> Rgba {
    match c {
        Cover::Coming(Some([[r, g, b], _])) => Rgba([r, g, b, 255]),
        Cover::None { seed } => {
            const PRINTS: [u32; 5] = [0xC8644E, 0x4E7F8E, 0xD9A44A, 0x6F8F62, 0x8A6A92];
            Rgba::hex(PRINTS[(seed >> 7) as usize % PRINTS.len()])
        }
        _ => Rgba::hex(0xCFC4AC),
    }
}
/// The card for one screen: how it lies, and what is seen between which ribs
struct Bed {
    on: Mat,
    /// Light that falls on it
    lit: f32,
    lower: bool,
    /// How much of the second picture is seen, at the left and the right edge of each rib
    next: [(f32, f32); RIBS[1]],
}
impl Bed {
    /// `part` of the picture bed, from the left, from above, wide and high; `uv` the same in points of the texture
    fn lay(&self, e: &mut Easel, tex: Tex, part: [f32; 4], uv: [f32; 4], c: Rgba, second: bool) {
        // nothing of the first picture where the second one hides it
        let much = |k: usize| match self.next[k] {
            (1.0, 1.0) if !second => (0.0, 0.0),
            _ if !second => (1.0, 1.0),
            n => n,
        };
        let (ribs, wide) = (RIBS[self.lower as usize] as f32, WIDE[self.lower as usize]);
        let whole = |v: f32| libm::roundf(v * ribs).clamp(0.0, ribs) as usize;
        let (from, to) = (whole(part[0]), whole(part[0] + part[2]));
        let light = |v: u8| (v as f32 * self.lit) as u8;
        // If the top and bottom lie at the same depth, their interpolation is
        // already exact. Keep the perspective subdivisions when turned in the hand.
        let rows = if self.on.0[2][1].abs() < 0.01 { 1 } else { ROWS };
        let mut k = from;
        while k < to {
            let (a, b) = much(k);
            // The whole card fades together in the drawer. Equal translucent
            // neighbours can share a quad just as opaque ones can.
            let mut end = k + 1;
            while a == b && end < to && end - k < wide && much(end) == (a, b) {
                end += 1;
            }
            if a + b > 0.0 {
                let [l, r] = [k, end].map(|k| k as f32 / ribs);
                let [r0, g0, b0, _] = c.0;
                let c = [a, b].map(|a| Rgba([light(r0), light(g0), light(b0), (a * 255.0) as u8]));
                let at = |x: f32, y: f32| {
                    let place = [PICTURE.0 + x * SIDE, PICTURE.1 - (part[1] + y * part[3]) * SIDE, PRINT];
                    let (x, y, z) = e.eye.spot(&self.on, place);
                    ((x, y), z)
                };
                let u = [l, r].map(|x| uv[0] + (x - part[0]) / part[2] * uv[2]);
                for row in 0..rows {
                    let y = [row, row + 1].map(|y| y as f32 / rows as f32);
                    let v = y.map(|y| uv[1] + y * uv[3]);
                    let p = [at(l, y[0]), at(r, y[0]), at(l, y[1]), at(r, y[1])];
                    let uv = [(u[0], v[0]), (u[1], v[0]), (u[0], v[1]), (u[1], v[1])];
                    e.l.quad(tex, Blend::Alpha, p.map(|p| p.0), uv, [c[0], c[1], c[0], c[1]], p.map(|p| p.1));
                }
            }
            k = end;
        }
    }
    fn cover(&self, e: &mut Easel, album: Option<u32>, part: [f32; 4], aside: f32, second: bool) {
        match album.and_then(|a| e.m.model.album(a)).map_or(Cover::Coming(None), |a| a.cover) {
            // a little of its edge is kept back: the picture moves behind the ribs
            Cover::Here(tex) => self.lay(e, tex, part, [2.0 + aside, 2.0, 124.0, 124.0], Rgba::WHITE, second),
            // small, as the label of the record, it is only a colour
            c @ Cover::None { .. } if part[2] == 1.0 => {
                self.lay(e, Tex::NONE, [0.34, 0.48, 0.32, 0.32], [0.0; 4], Rgba::hex(0xF0E2C0), second);
                self.lay(e, art::SLEEVE, part, [2.0 + aside, 0.0, 124.0, 126.0], plain(c), second)
            }
            c => self.lay(e, Tex::NONE, part, [0.0; 4], plain(c), second),
        }
    }
    fn picture(&self, e: &mut Easel, f: &Face, aside: f32, second: bool) {
        const ALL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
        match f.shown {
            Shown::House => {
                let left = 2.0 + aside + 128.0 * second as u32 as f32;
                self.lay(e, art::HOUSE, ALL, [left, 2.0, 124.0, 124.0], Rgba::WHITE, second);
            }
            Shown::Cover(a) => self.cover(e, a, ALL, aside, second),
            Shown::Disc(a) => {
                self.cover(e, a, [LABEL.0, LABEL.0, LABEL.1, LABEL.1], 0.0, second);
                self.lay(e, art::DISC, ALL, [aside, 0.0, 128.0, 128.0], Rgba::WHITE, second);
            }
        }
    }
    /// The title under the picture, and in it the name of an album that has no cover
    fn words(&self, e: &mut Easel, f: &Face, seen: f32) {
        let ink = |c: u32, size, seed| {
            let Rgba([r, g, b, _]) = Rgba::hex(c);
            Ink {
                font: Font::Pen,
                color: Rgba([r, g, b, (seen.clamp(0.0, 1.0) * 255.0) as u8]),
                size,
                cm: CM,
                face: PRINT + 0.002,
                seed,
            }
        };
        let mut write = |s: &str, room: f32, most: f32, middle: f32, color: u32, seed: f32| {
            let (lines, size) = room::lines(e.t, s, room);
            let size = size.min(if lines.len() > 1 { 0.72 } else { most });
            for (i, s) in lines.iter().enumerate() {
                let wide = e.t.width(Font::Pen, s) as f32 * size;
                let foot = middle + 17.0 * size * ((lines.len() - 1) as f32 / 2.0 - i as f32) - 6.0 * size;
                let ink = ink(color, size, seed + i as f32);
                ink.write(e.l, e.t, &e.eye, &self.on, s, -wide / 2.0, foot);
            }
        };
        if seen <= 0.0 {
            return;
        }
        write(&f.title, 134.0, 1.15, -69.0, 0x2A3F8E, 0.4);
        if let Shown::Cover(Some(a)) = f.shown {
            if let Some(a) = e.m.model.album(a).filter(|a| !matches!(a.cover, Cover::Here(_) | Cover::Coming(_))) {
                write(a.name, 116.0, 1.15, PICTURE.1 * CM - 28.0, 0xFAF2E2, 1.7);
            }
        }
    }
}

/// The shadow of the card on the mat. It lies aslant, so each edge throws its own: sharp and close where it touches the mat, soft
/// and further away from the light where it is lifted.
fn shadow(e: &mut Easel, at: &Mat) {
    const SOFT: f32 = 1.6;
    // Once lifted, even the soft border must turn with the board.
    if e.ground.as_ref().is_some_and(|g| g.turned.is_some()) {
        e.shadow(&art::SHADE, (HALF.0 + SOFT, HALF.1 + SOFT), at, -THICK / 2., 2. * PEN, 0.52);
        return;
    }
    let Some((l, eye, up, much)) = e.floor() else { return };
    let (on, s) = (eye.before(&Mat::ONE), &art::SHADE);
    let places = |half: f32| [-half - SOFT, -half, 0.0, half, half + SOFT];
    let (xs, ys) = (places(HALF.0), places(HALF.1));
    let corner = |i: usize, j: usize| {
        let (x, y) = (xs[i].clamp(-HALF.0, HALF.0), ys[j].clamp(-HALF.1, HALF.1));
        let p = at.point([x, y, -THICK / 2.0]);
        let high = (p[2] - Print::MAT + up).max(0.0);
        let (away, soft) = (high / room::LIGHT[2], 0.4 + high * 0.4);
        let q = [0, 1].map(|k| p[k] - room::LIGHT[k] * away);
        let dark = (0.62 - 0.09 * high).max(0.3) * much;
        let (x, y, z) = eye.spot(&on, [q[0] + (xs[i] - x) * soft, q[1] + (ys[j] - y) * soft, Print::MAT + 0.004]);
        let uv = |v: f32, half: f32, size: u16| (v / (half + SOFT) + 1.0) / 2.0 * size as f32;
        let uv = (s.x as f32 + uv(xs[i], HALF.0, s.w), s.y as f32 + uv(-ys[j], HALF.1, s.h));
        ((x, y), uv, Rgba([6, 22, 24, (dark * 255.0) as u8]), z)
    };
    for k in 0..16 {
        let (i, j) = (k % 4, k / 4);
        let c = [corner(i, j + 1), corner(i + 1, j + 1), corner(i, j), corner(i + 1, j)];
        l.quad(s.tex, Blend::Alpha, c.map(|c| c.0), c.map(|c| c.1), c.map(|c| c.2), c.map(|c| c.3));
    }
}

const PEN_LIES: Mat = {
    let mut m = Mat::ONE;
    m.0[2][3] = Print::MAT + PEN;
    m
};
fn shade_pen(e: &mut Easel) {
    e.shadow(&art::SHADE_PEN, (2.15, 9.60), &PEN_LIES, 0.002 - PEN, 0.0, 0.62);
}

impl Thing for Print {
    type Rules = Card;
    const NUMBER: u8 = super::TILT;
    const GROUP: u16 = arts::TILT;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = (160.0, 104.0);
    const FACE: f32 = THICK / 2.0;
    const MAT: f32 = -THICK / 2.0 - 2.0 * PEN;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("한쪽을 누르고 있으면 다음 곡이 보인다", "Hold one side down to see the next song"),
            w.tr("그대로 A를 누르면 그 곡이 나온다", "Press A while you do: that song plays"),
            w.tr("바닥을 끌면 돌고, 뒷면에도 글이 있다", "Drag the mat to turn it: there is print on the back"),
        ]
        .into()
    }
    fn solid(&self, _r: &Card) -> Option<Solid> {
        Some(Solid { middle: [0.0; 3], half: [HALF.0, HALF.1, THICK / 2.0] })
    }
    fn upper(&self, _r: &Card) -> Hold {
        Hold { at: [0.1, 0.15, -24.6], turn: 0.17, tip: -0.58, side: 0.0, glass: 24.4, eyes: 2.4 }
    }
    fn swung(&mut self, _r: &mut Card, by: &ft_toys::body::Motion) {
        self.lifted = by.rotation[2][2] < 0.999;
    }
    fn place(&self, r: &Card, (x, y): (f32, f32)) -> (f32, f32) {
        // Intersect the pen ray with the face rocked about the barrel.
        let far = room::ZOOM[1] / CM;
        let ray = (x - 160.) / room::ZOOM[1];
        let a = r.view().angle;
        let (s, c) = ft_draw::mat::sin_cos(a);
        let radius = PEN + THICK;
        let depth = far + radius * (1. - c) - s * PEN * a;
        let u = (ray * depth + c * PEN * a - s * radius) / (c - ray * s);
        (u, (120. - y) * (depth + s * u) / room::ZOOM[1] - (120. - Self::SPOT.1) / CM)
    }
    fn has(&self, _r: &Card, (x, y): (f32, f32)) -> bool {
        ft_toys::card::Print::on([x, y])
    }
    fn covers(&self, _r: &Card, out: &mut Vec<u32>) {
        for f in self.faces.iter().chain(&self.wanted) {
            if let Shown::Cover(Some(a)) | Shown::Disc(Some(a)) = f.shown {
                if !out.contains(&a) {
                    out.push(a);
                }
            }
        }
    }
    fn feed(&mut self, r: &mut Card, m: &Moment) {
        let now = m.model.now();
        let song = (now.id, m.model.stamp(), now.state == Playing::Nothing);
        let was = self.song.replace(song);
        if was != Some(song) {
            let more;
            (self.wanted, more) = faces(m);
            r.more(more);
            if was.is_none() {
                self.faces = self.wanted.clone();
            }
        }
        r.turn(core::array::from_fn(|i| self.faces[i] != self.wanted[i]));
    }
    fn put_down(&mut self, r: &mut Card) {
        r.away();
    }
    fn step(&mut self, r: &Card) -> bool {
        // the first picture is changed while only the second one is seen, and the other way round
        let shows = r.view().shows();
        let mut new = false;
        for i in 0..2 {
            if shows[1 - i] && self.faces[i] != self.wanted[i] {
                self.faces[i] = self.wanted[i].clone();
                new = true;
            }
        }
        let was = core::mem::replace(&mut self.angle, r.view().angle);
        self.moves = new || was != self.angle;
        self.moves
    }
    fn unseen(&self) -> bool {
        !self.moves
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match e.sound {
            Sound::Tooth => (&snd::RIBS, 0.16, 0.08),
            Sound::Clack if !self.lifted => (&snd::EDGE, 0.55, 0.05),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn beside(&mut self, _r: &Card, e: &mut Easel) {
        shade_pen(e);
        e.look(PLASTIC);
        e.mesh(art::PEN, art::ATLAS, &PEN_LIES);
    }
    fn draw(&mut self, r: &Card, e: &mut Easel) {
        // level as long as it is not on the mat
        let there = e.ground.as_ref().map_or(1.0, |g| g.there);
        let a = r.view().angle * there;
        let axis = Self::MAT + PEN;
        let roll = Mat::moved(0.0, 0.0, axis) * Mat::turn_y(a) * Mat::moved(-PEN * a, 0.0, PEN + THICK / 2.0);
        let at = Mat::moved(0.0, 0.08 * e.stir, 0.0) * roll;
        shadow(e, &at);
        if e.mat {
            shade_pen(e);
        }
        e.look(PLASTIC);
        e.mesh(art::CARD, art::ATLAS, &at);
        // the card hides most of the pen: that comes after it
        if e.mat {
            e.mesh(art::PEN, art::ATLAS, &PEN_LIES);
        }

        let on = e.eye.before(&at);
        let [face, above] = [0.0, 1.0].map(|z| on.point([0.0, 0.0, z]));
        if (0..3).map(|i| face[i] * (above[i] - face[i])).sum::<f32>() >= 0.0 {
            return; // from behind only the board is seen
        }
        let (up, light) = (on.direction([0.0, 0.0, 1.0]), e.eye.room(room::LIGHT));
        let falls = (0..3).map(|i| up[i] * light[i]).sum::<f32>();
        // turned in the hand it changes too
        let hand = e.ground.as_ref().and_then(|g| g.turned.as_ref()).map(|t| t.at.direction([0.0, 0.0, 1.0]));
        let print = r.view().from(hand.map_or(0.0, |n| libm::atan2f(n[0], n[2])));
        let a = print.angle;
        let bed = Bed {
            on,
            lit: (0.35 + 0.70 * falls).clamp(0.3, 1.0),
            // a lens is not quite sharp: within each rib the change is already further on one side
            lower: e.lower,
            next: core::array::from_fn(|k| {
                let u = (k as f32 + 0.5) / RIBS[e.lower as usize] as f32;
                (print.next(u - 0.7), print.next(u + 0.7))
            }),
        };
        let aside = |a: f32| (a * 6.0).clamp(-2.0, 2.0);
        let half = print.next(0.5);
        if there < 1.0 {
            // it comes out of the drawer with the bus on it; the cover shows on the way to the mat
            let come = ((there - 0.1) / 0.6).clamp(0.0, 1.0);
            let bed = Bed { next: [(come, come); RIBS[1]], ..bed };
            bed.picture(e, &Face::default(), 0.0, false);
            if self.faces[0].shown != Shown::House {
                bed.picture(e, &self.faces[0], 0.0, true);
            }
            bed.words(e, &self.faces[0], come);
        } else {
            // two titles at once could not be read: one goes, then the other comes
            bed.picture(e, &self.faces[0], aside(a), false);
            bed.picture(e, &self.faces[1], aside(if a < 0.0 { a + 0.32 } else { a - 0.32 }), true);
            bed.words(e, &self.faces[0], 1.0 - 2.0 * half);
            bed.words(e, &self.faces[1], 2.0 * half - 1.0);
        }
        e.look(PANE);
        // The wide ones would shine too much. Ribs as small as in the drawer would be stripes across it: they come on the way.
        let (ribs, shine) = if e.lower { (art::RIBS, 255.0) } else { (art::RIBS_FAR, 150.0) };
        // From the side they would be a few wild stripes too.
        let mid = on.point([0.0; 3]);
        let long = libm::sqrtf(mid.iter().map(|v| v * v).sum());
        let across = -(0..3).map(|i| up[i] * mid[i]).sum::<f32>() / long;
        let large = ((e.eye.zoom() / -mid[2] - 11.0) / 12.0).clamp(0.0, 1.0) * room::smooth((across - 0.4) * 3.0);
        e.l.mesh(ribs, 1, art::RIBBED, &at, Rgba([255, 255, 255, (shine * large * (2.0 * there).min(1.0)) as u8]));
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Print>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Intent, Keys, Model, Setting};

    fn with(toy: &mut Stage<Print>, d: &Demo, i: Input, n: usize) -> (Vec<Intent>, usize) {
        let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let mut out = Vec::new();
        let moved = (0..n).filter(|_| toy.step(&m, &i, &mut out)).count();
        (out, moved)
    }
    fn step(toy: &mut Stage<Print>, d: &Demo, n: usize) {
        with(toy, d, Input::default(), n);
    }
    #[test]
    fn it_has_the_pictures_of_this_song_and_the_next_and_rocks_when_they_change() {
        let (mut d, mut toy) = (Demo::new(), Stage::<Print>::new());
        step(&mut toy, &d, 2);
        assert_eq!(toy.thing.faces[0].title, d.now().title);
        let (mut turned, mut records) = (0, 0);
        let songs = d.queue.len() as u32 - 1 - d.at as u32;
        for _ in 0..songs {
            let next = toy.thing.faces[1].clone();
            assert!(!next.title.is_empty());
            records += matches!(next.shown, Shown::Disc(_)) as u32;
            d.at += 1;
            step(&mut toy, &d, 4);
            assert_eq!(toy.thing.faces[1], next, "not before the eye");
            let mut wide = 0.0f32;
            for _ in 0..400 {
                step(&mut toy, &d, 1);
                wide = wide.max(toy.rules().view().angle.abs());
            }
            turned += (wide > 0.284) as u32;
            assert!(toy.rules().rest() && toy.thing.faces == toy.thing.wanted);
            assert_eq!(toy.thing.faces[0].title, d.now().title);
        }
        assert_eq!(turned, songs);
        assert!(records > 2);
        d.state = Playing::Nothing;
        step(&mut toy, &d, 400);
        assert!(toy.thing.faces.iter().all(|f| f.shown == Shown::House));
    }
    #[test]
    fn a_picture_never_changes_while_it_is_looked_at() {
        for touch in [None, Some((236.0, 100.0)), Some((90.0, 100.0)), Some((185.0, 100.0)), Some((160.0, 100.0))] {
            let (mut d, mut toy) = (Demo::new(), Stage::<Print>::new());
            let hand = Input { touch, ..Input::default() };
            step(&mut toy, &d, 2);
            with(&mut toy, &d, hand, 200);
            for _ in 0..5 {
                d.at += 1;
                for _ in 0..200 {
                    let was = toy.thing.faces.clone();
                    with(&mut toy, &d, hand, 1);
                    let shows = toy.rules().view().shows();
                    for i in 0..2 {
                        assert!(was[i] == toy.thing.faces[i] || shows[1 - i], "{touch:?}");
                    }
                }
                assert_eq!(toy.thing.faces, toy.thing.wanted);
            }
        }
    }
    #[test]
    fn a_plays_the_next_song_and_never_ends_the_music() {
        let (mut d, mut toy) = (Demo::new(), Stage::<Print>::new());
        let right = Input { keys: Keys::RIGHT, ..Input::default() };
        let both = Input { keys: Keys::RIGHT | Keys::A, ..Input::default() };
        for (at, songs) in [(d.at, 1), (d.queue.len() - 1, 0)] {
            d.at = at;
            step(&mut toy, &d, 2);
            with(&mut toy, &d, right, 200);
            let out = with(&mut toy, &d, both, 30).0;
            assert_eq!(out.iter().filter(|o| matches!(o, Intent::Next)).count(), songs);
            step(&mut toy, &d, 200);
        }
        // round again: the first song is the next one
        d.repeat = 1;
        d.stamp += 1;
        step(&mut toy, &d, 200);
        assert_eq!(toy.thing.faces[1].title, d.row(Shelf::Queue, 0).unwrap().name);
    }
    #[test]
    fn nothing_is_drawn_while_a_finger_holds_it_still() {
        let (mut d, mut toy) = (Demo::new(), Stage::<Print>::new());
        d.state = Playing::Paused;
        step(&mut toy, &d, 2);
        let hand = Input { touch: Some((236.0, 100.0)), ..Input::default() };
        with(&mut toy, &d, hand, 120);
        assert_eq!(with(&mut toy, &d, hand, 200).1, 0);
    }
    #[test]
    fn its_own_title_is_in_the_language_of_the_player() {
        let mut d = Demo::new();
        d.state = Playing::Nothing;
        for (language, title) in [(1, "빨간 버스"), (2, "The Red Bus")] {
            d.settings[Setting::Language as usize] = language;
            let mut toy = Stage::<Print>::new();
            step(&mut toy, &d, 2);
            assert_eq!(toy.thing.faces[0].title, title);
        }
    }

    #[test]
    fn there_is_no_card_beyond_the_lowered_edge() {
        let (d, mut toy) = (Demo::new(), Stage::<Print>::new());
        step(&mut toy, &d, 2);
        for (key, side) in [(Keys::RIGHT, 1.), (Keys::LEFT, -1.)] {
            with(&mut toy, &d, Input { keys: key, ..Input::default() }, 80);
            let r = toy.rules();
            assert_eq!(r.view().angle, side * ft_toys::card::STOP);
            let hits = |u: f32, v: f32| toy.thing.has(r, toy.thing.place(r, (160. + side * u * CM, 104. - v * CM)));
            assert!(hits(2.5, 0.));
            assert!(!hits(2.91, 0.));
            assert!(!hits(2.5, 3.47));
            assert!(hits(-2.5, 3.47));
        }
    }

    #[test]
    fn the_shadow_narrows_when_the_card_is_edge_on() {
        use super::super::{stage::Ground, turn::Turned};
        let (d, card, p) = (Demo::new(), Card::new(), Print::default());
        let m = Moment { model: &d, dt: 1. / 60., time: 0., tilt: (0., 0.), depth: 0. };
        let eye = room::lower(&p.lower(&card));
        let width = |angle| {
            let t = Turned {
                at: Mat::turn_y(angle),
                high: 3.,
                solid: p.solid(&card).unwrap(),
                end: [0.; 3],
                loop_at: None,
                away: 1.,
            };
            let mut l = ft_draw::List::default();
            let ground = Some(Ground { l: &mut l, eye: t.mat(eye), high: 0., there: 1., turned: Some(t) });
            shadow(
                &mut Easel {
                    l: &mut Default::default(),
                    t: &mut Default::default(),
                    m: &m,
                    eye,
                    lower: true,
                    mat: false,
                    ground,
                    stir: 0.,
                },
                &Mat::ONE,
            );
            let xs = l.verts.iter().map(|v| v.x);
            xs.clone().max().unwrap() - xs.min().unwrap()
        };
        assert!(width(core::f32::consts::FRAC_PI_2) < width(0.) * 2 / 3);
    }

    #[test]
    fn a_card_in_the_air_cannot_knock_on_the_mat() {
        let (mut p, mut r) = (Print::default(), Card::new());
        let clack = Event { sound: Sound::Clack, ..Default::default() };
        let mut body = ft_toys::body::Body::new();
        for a in [0., 1.5, 3.1, 0.] {
            body.pose(0., a);
            p.swung(&mut r, body.view());
            assert_eq!(p.sound(&clack).is_some(), a == 0.);
        }
    }
    #[test]
    fn stopping_on_song_zero_puts_the_day_and_night_bus_back() {
        let (mut d, mut toy) = (Demo::new(), Stage::<Print>::new());
        d.queue[d.at].song = 0;
        step(&mut toy, &d, 3);
        assert_eq!(d.now().id, 0);
        assert_ne!(toy.thing.faces[0].shown, Shown::House);
        d.state = Playing::Nothing;
        step(&mut toy, &d, 300);
        assert!(toy.thing.faces.iter().all(|f| f.shown == Shown::House));
    }
}
