// SPDX-License-Identifier: MIT
//! The colours of the savers, taken from the theme in use, and the light of the lamp that all of them stand in.
use crate::{
    art::savers as art,
    kit,
    model::Now,
    scene::{crates::Dress, Moment},
    words::Words,
};
use ft_base::Date;
use ft_draw::{Align, Blend, Font, List, Rect, Rgba, Sprite, Tex, Type};

/// Colours of a thing that belongs into the room of a theme
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// Plastic, lacquer, printed bars: the colour one would remember the theme by
    pub body: Rgba,
    /// Paper, and what is printed on it: names, notes
    pub paper: Rgba,
    pub ink: Rgba,
    pub note: Rgba,
    pub wood: Rgba,
}
/// How bright a colour looks, 0 to 1
fn light(c: Rgba) -> f32 {
    let [r, g, b, _] = c.0;
    (r as f32 * 0.299 + g as f32 * 0.587 + b as f32 * 0.114) / 255.0
}
/// The same colour, as bright as `to`
fn bright(c: Rgba, to: f32) -> Rgba {
    let now = light(c);
    if now > to {
        c.mix(Rgba::BLACK, 1.0 - to / now)
    } else {
        c.mix(Rgba::WHITE, (to - now) / (1.0 - now).max(0.01))
    }
}
impl Paint {
    pub fn of(d: &Dress) -> Paint {
        // a dark theme writes light on dark; paper is light all the same
        let (paper, ink) = if light(d.edge) >= light(d.ink) { (d.edge, d.ink) } else { (d.ink, d.edge) };
        let paper = bright(paper, light(paper).max(0.86));
        let [r, g, b, _] = d.note.0;
        let (most, least) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
        // the full colour of the note, or cream when it is grey
        let body = if most - least < 28.0 {
            Rgba::hex(0xD8CDB4)
        } else {
            let k = (most - least).recip();
            let full = |v: u8| ((v as f32 - least) * k * 112.0 + 72.0) as u8;
            Rgba([full(r), full(g), full(b), 255])
        };
        Paint {
            body,
            paper,
            ink: bright(ink, light(ink).min(0.20)),
            note: bright(d.note, light(d.note).min(0.36)),
            wood: Rgba::hex(0xA87850).mix(body, 0.22),
        }
    }
}

/// What a saver is drawn with
pub struct Pen<'a> {
    pub l: &'a mut List,
    pub t: &'a mut Type,
    pub m: &'a Moment<'a>,
    pub dress: &'a Dress,
    pub words: &'static Words,
    pub paint: Paint,
    pub date: Date,
    /// The song, and the one before while the two change over; how far they have done so
    pub now: Now<'a>,
    pub before: Option<Now<'a>>,
    pub told: f32,
    pub face: Change,
}
/// A cover that comes over another one. `None`: a song without one
#[derive(Clone, Copy)]
pub struct Change {
    pub from: Option<Tex>,
    pub to: Option<Tex>,
    /// How much of the new one shows
    pub seen: f32,
}
impl Default for Change {
    fn default() -> Change {
        Change { from: None, to: None, seen: 1.0 }
    }
}

/// Where the lamp stands that nobody sees, how far it reaches
#[derive(Clone, Copy)]
pub struct Lamp {
    pub x: f32,
    pub y: f32,
    pub reach: f32,
}
const COOL: [f32; 3] = [0.19, 0.21, 0.33];
const WARM: [f32; 3] = [0.78, 0.64, 0.43];
impl Lamp {
    /// Colour of the light at a place, times `c`
    pub fn at(&self, x: f32, y: f32, c: Rgba) -> Rgba {
        let (dx, dy) = ((x - self.x) / self.reach, (y - self.y) / self.reach);
        let near = 1.0 / (1.0 + dx * dx + dy * dy);
        let near = near * near;
        let v = |i: usize| (c.0[i] as f32 * (COOL[i] + WARM[i] * near)) as u8;
        Rgba([v(0), v(1), v(2), c.0[3]])
    }
}
/// Pieces of a lit surface, across and down
const ACROSS: usize = 8;

impl Pen<'_> {
    /// A picture as large as the screen or a part of it, lit by the lamp. `z`: above and below
    /// Pieces wholly behind `hidden` are left out: they cost as much as if they were seen.
    #[allow(clippy::too_many_arguments)]
    pub fn wash(&mut self, s: &Sprite, x: f32, y: f32, down: usize, z: [f32; 2], c: Rgba, lamp: Lamp, hidden: Rect) {
        let (w, h) = s.size();
        let k = s.scale as f32;
        let place = |i: usize, j: usize| (w * i as f32 / ACROSS as f32, h * j as f32 / down as f32);
        let corner = |i: usize, j: usize| {
            let (u, v) = place(i, j);
            let deep = z[0] + (z[1] - z[0]) * j as f32 / down as f32;
            ((x + u, y + v), (s.x as f32 + u * k, s.y as f32 + v * k), lamp.at(x + u, y + v, c), deep)
        };
        for j in 0..down {
            for i in 0..ACROSS {
                let q = [corner(i, j), corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1)];
                // each eye sees it moved by up to half its depth
                let (a, b, side) = (q[0].0, q[3].0, z[0] / 2.0);
                if hidden.has(a.0 - side, a.1) && hidden.has(b.0 + side, b.1) {
                    continue;
                }
                self.l.quad(s.tex, Blend::Solid, q.map(|q| q.0), q.map(|q| q.1), q.map(|q| q.2), q.map(|q| q.3));
            }
        }
    }
    /// The theme's room at night
    pub fn room(&mut self, lamp: Lamp, hidden: Rect) {
        let (s, z) = (self.dress.room, self.dress.room_z);
        let (w, h) = s.size();
        self.wash(
            &s,
            libm::roundf(200.0 - w / 2.0),
            libm::roundf(120.0 - h / 2.0),
            5,
            [z, z],
            Rgba::WHITE,
            lamp,
            hidden,
        );
    }
    /// The table that everything stands on, from `TABLE_Y` down
    pub fn table(&mut self, lamp: Lamp) {
        let z = self.dress.room_z;
        self.wash(&art::TABLE, -8.0, TABLE_Y, 2, [z, 0.0], self.paint.wood, lamp, Rect::default());
    }
    /// A picture with a colour of its own in each corner: left and right above, left and right below
    pub fn blend(&mut self, s: &Sprite, x: f32, y: f32, c: [Rgba; 4], z: f32) {
        let (w, h) = s.size();
        let (u, v, r, b) = (s.x as f32, s.y as f32, (s.x + s.w) as f32, (s.y + s.h) as f32);
        let at = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)];
        self.l.quad(s.tex, Blend::Alpha, at, [(u, v), (r, v), (u, b), (r, b)], c, [z; 4]);
    }
    /// A small thing in the light of the lamp
    pub fn lit(&mut self, s: &Sprite, x: f32, y: f32, c: Rgba, lamp: Lamp) {
        // nearer to the eye than the wall, so it is never as dark as that
        self.clear(s, x, y, c, lamp, 0.45);
    }
    /// The same of a thing that light comes through: it keeps `own` of its colour, whatever the lamp is like
    pub fn clear(&mut self, s: &Sprite, x: f32, y: f32, c: Rgba, lamp: Lamp, own: f32) {
        let (w, h) = s.size();
        let at = |x, y| lamp.at(x, y, c).mix(c, own);
        self.blend(s, x, y, [at(x, y), at(x + w, y), at(x, y + h), at(x + w, y + h)], 0.0);
    }
    /// A soft shadow, as large as `r`
    pub fn shadow(&mut self, r: Rect, dark: f32, z: f32) {
        self.l.stretch(&art::SPOT, r, Rgba([10, 6, 16, (dark * 255.0) as u8]), z);
    }
    /// Whatever is written about the song goes through here. The words of the song before go, then the new ones come: never are
    /// there two on top of each other. `f` gets the song and how much of its words shows.
    pub fn written(&mut self, f: impl Fn(&mut Self, &Now, f32)) {
        let now = self.now;
        match self.before {
            Some(before) if self.told < 0.5 => f(self, &before, 1.0 - 2.0 * self.told),
            Some(_) => f(self, &now, 2.0 * self.told - 1.0),
            None => f(self, &now, 1.0),
        }
    }
    /// A measure that depends on the song goes from the old one to the new one: it grows before the new words come, and shrinks
    /// when the old ones have gone. So there is always room for those that are there.
    pub fn between(&mut self, f: impl Fn(&mut Self, &Now) -> f32) -> f32 {
        let now = self.now;
        let to = f(self, &now);
        let Some(before) = self.before else { return to };
        let from = f(self, &before);
        let gone = if to > from { 0.0 } else { 1.0 };
        from + (to - from) * kit::ease(2.0 * self.told - gone)
    }
    /// The cover: `f` draws it, the new one over the old one. The last argument is how much of it shows.
    pub fn covers(&mut self, f: impl Fn(&mut Self, Option<Tex>, f32)) {
        let c = self.face;
        if c.seen < 1.0 && c.from != c.to {
            f(self, c.from, 1.0);
        }
        f(self, c.to, if c.from == c.to { 1.0 } else { c.seen });
    }
    pub fn text(&mut self, f: Font, r: Rect, a: Align, c: Rgba, s: &str) {
        kit::text(self.l, self.t, f, r, a, c, s, 0.0);
    }
}
pub const TABLE_Y: f32 = 186.0;
/// The big cover, as large as it is
pub const COVER: Sprite = Sprite { tex: ft_draw::Tex::COVER, x: 0, y: 0, w: 256, h: 256, scale: 1 };
