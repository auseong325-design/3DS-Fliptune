// SPDX-License-Identifier: MIT
//! The room that every toy lies in: its light, the cutting mat, how a thing is held before the eye on both screens, and what lies on
//! a surface: shadows, pictures, writing. Centimetres; y away from the hand, z up from the mat towards the eye.
use crate::{
    art::cassette as art,
    model::{Model, Playing},
};
use alloc::{format, string::String, vec::Vec};
use core::f32::consts::PI;
use ft_draw::{list::corner, mat::sin_cos, Blend, Camera, Font, List, Look, Mat, Rgba, Sprite, Tex, Type, Vtx};
use ft_text::{turn, wrap};

/// Direction of the light: from the left, high up
pub const LIGHT: [f32; 3] = [-0.42, 0.28, 0.92];
/// What is seen where the mat ends
pub const GROUND: Rgba = Rgba::hex(0x2C7461);

/// An eye: the camera and where it puts things on its screen
#[derive(Clone, Copy)]
pub struct Eye {
    pub cam: Camera,
    /// How it sees the room, which stays where it is when the eye goes round a thing (`round`)
    room: Mat,
    middle: f32,
    /// Points for a thing as large as its distance
    zoom: f32,
}
impl Eye {
    /// `zoom`: how many points a thing measures that is as large as its distance. `wide`: of the screen.
    pub fn new(view: Mat, zoom: f32, wide: f32, glass: f32, eyes: f32) -> Eye {
        let fov = 2.0 * libm::atanf(120.0 / zoom);
        Eye { cam: Camera { view, fov, near: 4.0, far: 90.0, glass, eyes }, room: view, middle: wide / 2.0, zoom }
    }
    /// The same eye on something that `m` has moved in the room, light and all
    pub fn round(mut self, m: &Mat) -> Eye {
        self.cam.view = self.cam.view * *m;
        self
    }
    /// The same eye with all that it sees moved before it
    pub fn moved(mut self, [x, y, z]: [f32; 3]) -> Eye {
        self.cam.view = Mat::moved(x, y, z) * self.cam.view;
        self
    }
    /// Whether the side of something at `at` that looks along its z, `up` above its origin, is turned to the eye
    pub fn faces(&self, at: &Mat, up: f32) -> bool {
        let on = self.before(at);
        let (p, n) = (on.point([0.0, 0.0, up]), on.direction([0.0, 0.0, 1.0]));
        p[0] * n[0] + p[1] * n[1] + p[2] * n[2] < 0.0
    }
    /// A direction of the room before the eye
    pub fn room(&self, d: [f32; 3]) -> [f32; 3] {
        self.room.direction(d)
    }
    /// From the eye through a point of its screen, as long as it goes away from it
    pub fn ray(&self, (x, y): (f32, f32)) -> [f32; 3] {
        [(x - self.middle) / self.zoom, (120.0 - y) / self.zoom, -1.0]
    }
    /// Place on the screen and depth behind the glass of something that `m` has brought before the eye
    #[inline]
    pub fn spot(&self, m: &Mat, p: [f32; 3]) -> (f32, f32, f32) {
        self.place(m.point(p))
    }
    /// The same for a point that is before the eye already
    pub fn place(&self, [x, y, z]: [f32; 3]) -> (f32, f32, f32) {
        let near = 1.0 / (-z).max(1.0);
        (
            self.middle + self.zoom * x * near,
            120.0 - self.zoom * y * near,
            self.zoom * self.cam.eyes * (1.0 / self.cam.glass - near),
        )
    }
    pub fn before(&self, at: &Mat) -> Mat {
        self.cam.view * *at
    }
    /// Points for a thing as large as its distance
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
}
/// How a thing is held before the eye: where its middle is (x right, y up, z towards the eye), turned on the table, tipped back, and
/// turned to the side
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    pub at: [f32; 3],
    pub turn: f32,
    pub tip: f32,
    pub side: f32,
    /// See `Camera`
    pub glass: f32,
    pub eyes: f32,
}
impl Hold {
    /// Straight from above, for the hand: `cm` points to the centimetre on the level `face`, the middle of the thing at `spot`
    pub fn straight(cm: f32, spot: (f32, f32), face: f32) -> Hold {
        let far = ZOOM[1] / cm;
        Hold {
            at: [(spot.0 - 160.0) / cm, (120.0 - spot.1) / cm, -far - face],
            turn: 0.0,
            tip: 0.0,
            side: 0.0,
            glass: far,
            eyes: 0.0,
        }
    }
    pub fn view(&self) -> Mat {
        let [x, y, z] = self.at;
        Mat::moved(x, y, z) * Mat::turn_y(self.side) * Mat::turn_x(self.tip) * Mat::turn_z(self.turn)
    }
    /// On the way to another one: 0 here, 1 there. On the screen it moves and grows evenly.
    pub fn to(&self, o: &Hold, t: f32) -> Hold {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (a, b) = (-1.0 / self.at[2], -1.0 / o.at[2]);
        let far = 1.0 / mix(a, b);
        Hold {
            at: [mix(self.at[0] * a, o.at[0] * b) * far, mix(self.at[1] * a, o.at[1] * b) * far, -far],
            turn: mix(self.turn, o.turn),
            tip: mix(self.tip, o.tip),
            side: mix(self.side, o.side),
            glass: 1.0 / mix(1.0 / self.glass, 1.0 / o.glass),
            eyes: mix(self.eyes, o.eyes),
        }
    }
    /// The console leans: one looks a little around the thing.
    pub fn leaned(self, (x, y): (f32, f32)) -> Hold {
        Hold { side: self.side + x * 0.09, tip: self.tip + y * 0.09, ..self }
    }
    /// The same around another place than the origin of the thing
    pub fn around(self, lean: (f32, f32), p: [f32; 3]) -> Hold {
        let new = self.leaned(lean);
        let (a, b) = (self.view().point(p), new.view().point(p));
        Hold { at: [0, 1, 2].map(|i| new.at[i] + a[i] - b[i]), ..new }
    }
}
/// Points for a thing as large as its distance, on the upper and on the lower screen
pub const ZOOM: [f32; 2] = [690.0, 783.0];
pub fn upper(h: &Hold) -> Eye {
    Eye::new(h.view(), ZOOM[0], 400.0, h.glass, h.eyes)
}
pub fn lower(h: &Hold) -> Eye {
    Eye::new(h.view(), ZOOM[1], 320.0, h.glass, h.eyes)
}

/// 0 to 1, without a jerk at both ends
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How the drawer holds up the picture of a thing that was taken out: where the origin of the thing is on the screen, points to
/// the centimetre, how far it is turned there, clockwise, and how large the picture is, in points
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    pub at: (f32, f32),
    pub cm: f32,
    pub turn: f32,
    pub size: (f32, f32),
}
/// So far away from a thing, in cm, was the eye that took its picture for the drawer from straight above
/// (`crates/table/examples/photo.rs`).
const PHOTO: f32 = 71.2;
impl Held {
    /// The eye on the thing itself on its way from there (0) to where it is played with (1). At 0 it is seen as in its picture,
    /// from as far away and without depth, only larger.
    pub fn to(&self, o: &Hold, t: f32, lower: bool) -> Eye {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let (wide, zoom) = if lower { (320.0, ZOOM[1]) } else { (400.0, ZOOM[0]) };
        let end = -zoom / o.at[2];
        let (cm, zoom) = (mix(self.cm, end), mix(self.cm * PHOTO, zoom));
        let far = zoom / cm;
        let hold = Hold {
            at: [mix(self.at.0 - wide / 2.0, o.at[0] * end) / cm, mix(120.0 - self.at.1, o.at[1] * end) / cm, -far],
            turn: o.turn - wrapped(self.turn + o.turn) * (1.0 - t),
            tip: o.tip * t,
            side: o.side * t,
            glass: far * mix(1.0, -o.glass / o.at[2]),
            eyes: o.eyes * t,
        };
        Eye::new(hold.view(), zoom, wide, hold.glass, hold.eyes)
    }
    /// On the lower screen, at `t` of this way: does it cover more than half of the place where it will lie?
    pub fn covers(&self, o: &Hold, t: f32) -> bool {
        let end = -ZOOM[1] / o.at[2];
        let small = (1.0 + (self.cm / end - 1.0) * (1.0 - t)).min(1.0);
        let part = |from: f32, to: f32, long: f32| {
            let away = (from - to).abs() * (1.0 - t);
            small * (1.0 - away / (long * end / self.cm)).max(0.0)
        };
        let to = (160.0 + o.at[0] * end, 120.0 - o.at[1] * end);
        part(self.at.0, to.0, self.size.0) * part(self.at.1, to.1, self.size.1) > 0.5
    }
}

/// Lights stay where they are in the room, from wherever one looks.
pub fn look(eye: &Eye, l: Look) -> Look {
    Look { key: eye.room(LIGHT), room: art::ROOM, ..l }
}
/// What things are made of. The gloss of each corner of a mesh scales `shine` and `mirror`, so paper and plastic share a look.
pub const PLASTIC: Look = Look { shine: 0.32, power: 40.0, mirror: 0.55, facing: 0.05, ..Look::PAINTED };
pub const METAL: Look = Look { shine: 0.8, power: 18.0, mirror: 0.6, facing: 0.8, ..Look::PAINTED };
/// Lacquer that stands upright: the mat throws light on it from below
pub const PAINT: Look = Look { around: [0.50, 0.51, 0.48], shine: 0.42, power: 34.0, mirror: 0.8, ..Look::PAINTED };
pub const PANE: Look = Look { shine: 0.5, power: 60.0, mirror: 0.8, facing: 0.10, ..Look::PAINTED };

/// A flat picture on a level of the world, in pieces because the picture chip bends flat ones. `part`: from where to where of its
/// width; `to`: corners (0..1, 0..1) → place
#[optimize(speed)]
#[allow(clippy::too_many_arguments)]
pub fn sheet(
    l: &mut List,
    eye: &Eye,
    on: &Mat,
    s: &Sprite,
    part: (f32, f32),
    n: (usize, usize),
    b: Blend,
    c: Rgba,
    to: &dyn Fn(f32, f32) -> [f32; 3],
) {
    if n.0 == 0 || n.1 == 0 {
        return;
    }
    // Reuse the previous row on the usual small sheets. Wider ones keep the same drawing order.
    const WIDTH: usize = 8;
    let mut rows = [[Vtx::default(); WIDTH + 1]; 2];
    let row = |out: &mut [Vtx], first: usize, j: usize| {
        let y = j as f32 / n.1 as f32;
        for (i, v) in out.iter_mut().enumerate() {
            let x = (first + i) as f32 / n.0 as f32;
            let (a, b, z) = eye.spot(on, to(x, y));
            let uv = (s.x as f32 + (part.0 + x * (part.1 - part.0)) * s.w as f32, s.y as f32 + y * s.h as f32);
            *v = corner((a, b), uv, c, z);
        }
    };
    for j in 0..n.1 {
        for first in (0..n.0).step_by(WIDTH) {
            let last = (n.0 - first).min(WIDTH);
            if j == 0 || n.0 > WIDTH {
                row(&mut rows[j % 2][..=last], first, j);
            }
            row(&mut rows[(j + 1) % 2][..=last], first, j + 1);
            l.band(s.tex, b, &rows[j % 2][..=last], &rows[(j + 1) % 2][..=last]);
        }
    }
}
/// The soft shadow of something at `at` on a level `below` its origin. Draw what it falls on first. `half`: of its picture, in cm,
/// with the room that is left around the thing. `high`: how far it is lifted above where it usually lies.
#[optimize(speed)]
#[allow(clippy::too_many_arguments)]
pub fn shadow(l: &mut List, eye: &Eye, s: &Sprite, half: (f32, f32), at: &Mat, below: f32, high: f32, dark: f32) {
    let on = eye.before(at);
    let (w, h) = (half.0 + high * 0.1, half.1 + high * 0.1);
    let away = 0.35 + high;
    let (dx, dy) = (-LIGHT[0] * away, -LIGHT[1] * away);
    let c = Rgba([6, 22, 24, (dark * 255.0) as u8]);
    sheet(l, eye, &on, s, (0.0, 1.0), (4, 3), Blend::Alpha, c, &|x, y| {
        [dx + w * (2.0 * x - 1.0), dy + h * (1.0 - 2.0 * y), below - high]
    });
}
/// The same for something that lies there and hides the mat below it: nothing is painted closer to its middle than `hidden`, in cm.
#[allow(clippy::too_many_arguments)]
pub fn shadow_beside(
    l: &mut List,
    eye: &Eye,
    s: &Sprite,
    half: (f32, f32),
    hidden: (f32, f32),
    at: &Mat,
    below: f32,
    dark: f32,
) {
    let on = eye.before(at);
    let (dx, dy) = (-LIGHT[0] * 0.35, -LIGHT[1] * 0.35);
    let c = Rgba([6, 22, 24, (dark * 255.0) as u8]);
    let (x, y) = (hidden.0, hidden.1);
    let xs = [dx - half.0, -x, -x / 3.0, x / 3.0, x, dx + half.0];
    let ys = [dy + half.1, y, -y, dy - half.1];
    for (i, j) in (0..5).flat_map(|i| (0..3).map(move |j| (i, j))).filter(|(i, j)| *j != 1 || i % 4 == 0) {
        let p = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].map(|(i, j)| (xs[i], ys[j]));
        let uv = p.map(|(x, y)| {
            let (u, v) = (0.5 + 0.5 * (x - dx) / half.0, 0.5 - 0.5 * (y - dy) / half.1);
            (s.x as f32 + u * s.w as f32, s.y as f32 + v * s.h as f32)
        });
        let p = p.map(|(x, y)| eye.spot(&on, [x, y, below]));
        l.quad(s.tex, Blend::Alpha, p.map(|p| (p.0, p.1)), uv, [c; 4], p.map(|p| p.2));
    }
}
/// The cutting mat with its numbers, at the height `z`. `opaque`: 255 covers what is below.
#[optimize(speed)]
pub fn mat(l: &mut List, eye: &Eye, t: &mut Type, z: f32, opaque: u8) {
    l.look(&Look { shine: 0.10, power: 8.0, room: Tex::NONE, ..look(eye, PLASTIC) });
    l.mesh(art::GROUND, 0, art::MAT, &Mat::moved(0.0, 0.0, z), Rgba([255, 255, 255, opaque]));
    let on = eye.before(&Mat::ONE);
    let c = Rgba([150, 208, 186, (opaque as u32 * 7 / 10) as u8]);
    for i in -3i32..=3 {
        let s = format!("{}", (i + 2).rem_euclid(5) * 5);
        t.draw_on(l, Font::Small, c, &s, &|x, y| {
            eye.spot(&on, [i as f32 * 5.0 + 0.12 + x * 0.04, -5.08 - y * 0.04, z])
        });
    }
}

/// Letters on a surface
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub font: Font,
    pub color: Rgba,
    /// 1: as many points high as the font, where the lower screen shows `cm` points to the centimetre
    pub size: f32,
    pub cm: f32,
    /// Height of the paper above the origin of what it belongs to
    pub face: f32,
    /// Another number: another hand, for `Font::Pen` only
    pub seed: f32,
}
impl Ink {
    /// `on`: what it is written on, before the eye. `x`, `foot`: where the line begins, in points from the origin, up is up. Nothing
    /// where the face is turned away.
    #[allow(clippy::too_many_arguments)]
    #[optimize(speed)]
    pub fn write(&self, l: &mut List, t: &mut Type, eye: &Eye, on: &Mat, s: &str, x: f32, foot: f32) {
        let [face, above] = [0.0, 1.0].map(|up| on.point([0.0, 0.0, self.face + up]));
        if (0..3).map(|i| face[i] * (above[i] - face[i])).sum::<f32>() >= 0.0 {
            return;
        }
        let hand = self.font == Font::Pen;
        // twice on the same place when they are enlarged: the soft edges draw together
        for _ in 0..1 + (hand && self.size > 1.1) as u8 {
            t.draw_on(l, self.font, self.color, s, &|dx, y| {
                let dx = dx * self.size;
                // a hand goes up a little and never quite straight
                let wave = if hand { 0.7 * sin_cos(dx * 0.071 + self.seed).0 + dx * 0.018 } else { 0.0 };
                // the feet of written letters stand 18 points below the top of the line
                let high = foot + wave + (18.0 - y) * self.size;
                eye.spot(on, [(x + dx) / self.cm, high / self.cm, self.face])
            });
        }
    }
}
/// What is written on a thing by hand, for its picture in the drawer: line, place of its first letter and of its foot as for
/// `Ink::write`, size, colour. `cm` as in `Ink`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Label {
    pub cm: f32,
    pub lines: Vec<(String, f32, f32, f32, Rgba)>,
}
/// A title for a line of `room` points in `Font::Pen`, and the size of its letters: smaller on one line, then on two of about the
/// same length, then without its end.
pub fn lines(t: &Type, title: &str, room: f32) -> (Vec<String>, f32) {
    let letter = |c| t.letter(Font::Pen, c);
    let title = title.trim();
    let wide = t.width(Font::Pen, title) as f32;
    if wide * 1.45 <= room {
        return ([title.into()].into(), 1.45);
    } else if wide * 0.74 <= room {
        return ([title.into()].into(), room / wide);
    }
    let most = room / 0.58;
    let mut width = (wide * 0.5).min(most);
    loop {
        let parts = wrap::title(title, &letter, width as i32, 2);
        let last = parts.last().cloned().unwrap_or(0..0);
        let (fits, cut) = wrap::fit(&turn::line(title, last.clone()), &letter, width as i32);
        if !cut || width >= most {
            let mut lines: Vec<String> = parts.iter().map(|r| turn::line(title, r.clone()).into_owned()).collect();
            if let Some(l) = lines.last_mut().filter(|_| cut) {
                l.truncate(fits);
                // after a whole word, if one ends not far before
                if let Some(k) = l.rfind(' ').filter(|&k| k * 3 > fits * 2) {
                    l.truncate(k);
                }
                l.push('…');
            }
            return (lines, (room / width).min(0.82));
        }
        width = (width * 1.05).min(most);
    }
}

/// What is written on a sleeve without a cover: the album, or the song that has none. Nothing plays: nothing
pub fn song(m: &dyn Model) -> &str {
    let now = m.now();
    match now.state {
        Playing::Nothing => "",
        _ if now.album_name.is_empty() => now.title,
        _ => now.album_name,
    }
}
/// What one writes with on such a paper
pub fn pen(paper: Rgba) -> Rgba {
    let [r, g, b, _] = paper.0.map(|v| v as u32);
    Rgba::hex(if r * 3 + g * 6 + b < 1100 { 0xF6EEDC } else { 0x3A3038 })
}

/// The shorter way round
pub fn wrapped(a: f32) -> f32 {
    let turns = (a / (2.0 * PI)) as i32 as f32;
    let a = a - turns * 2.0 * PI;
    match a {
        a if a > PI => a - 2.0 * PI,
        a if a < -PI => a + 2.0 * PI,
        a => a,
    }
}
/// Toys move in steps of this many seconds, whatever the pictures do.
pub const STEP: f32 = 1.0 / 60.0;
/// Whole steps owed to a toy. A picture can be a few ms early; keep that
/// fraction as credit instead of standing still and doing two on the next.
pub(super) fn steps(owed: &mut f32, dt: f32) -> u8 {
    if dt <= 0.0 {
        return 0;
    }
    *owed = (*owed + dt / STEP).min(3.0);
    let mut n = 0;
    // Allow the first tick 5 ms early, but a second only 2.5 ms early.
    // Otherwise a 17 ms picture can borrow so much that the next 16 ms
    // picture gets no tick. Keep the balance for the next picture.
    let mut due = 0.7;
    while *owed > due {
        *owed -= 1.0;
        n += 1;
        due = 0.85;
    }
    n
}

#[test]
fn whole_steps_at_the_display_rate() {
    let mut owed = 0.0;
    for ms in [16, 17, 17].into_iter().cycle().take(3600) {
        assert_eq!(steps(&mut owed, ms as f32 / 1000.0), 1);
    }
    assert_eq!(steps(&mut owed, 0.0), 0);
    assert_eq!(steps(&mut owed, 0.033), 2);
    assert_eq!(steps(&mut owed, 0.100), 3);
    assert_eq!(steps(&mut owed, 0.0), 0);
    let mut n = 0;
    for ms in [8, 14, 19, 26, 33].into_iter().cycle().take(3000) {
        n += u32::from(steps(&mut owed, ms as f32 / 1000.0));
    }
    assert_eq!(n, 60 * 60);
}

#[test]
fn no_repeated_picture_as_the_display_drifts_past_sixty() {
    // The desk's display period, sampled on the millisecond input clock.
    for phase in [0, 250_000, 500_000, 999_999] {
        let (mut last, mut total, mut owed) = (0, 0, 0.0);
        for picture in 1..=216_000i64 {
            let ms = (phase + picture * 16_712_900) / 1_000_000;
            let ticks = steps(&mut owed, (ms - last) as f32 / 1000.0);
            assert!((1..=2).contains(&ticks), "phase {phase}, picture {picture}");
            total += i64::from(ticks);
            assert!((1000 * total - 60 * ms).abs() < 1000);
            last = ms;
        }
        assert_eq!(total, 216_599);
    }
}

#[test]
fn a_zero_interval_never_spends_the_balance() {
    let mut owed = 0.8;
    assert_eq!(steps(&mut owed, 0.0), 0);
    assert_eq!(owed, 0.8);
    assert_eq!(steps(&mut owed, 0.016), 1);
    assert_eq!(steps(&mut owed, 0.017), 1);
    assert_eq!(steps(&mut owed, 0.100), 3);
    assert_eq!(owed, 0.0);
    assert_eq!(steps(&mut owed, 0.016), 1);
}

/// Something that swings back to where it belongs, and then stands still
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    pub v: f32,
}
impl Spring {
    pub fn step(&mut self, to: f32, stiff: f32, calm: f32) {
        self.v += ((to - self.at) * stiff - self.v * calm) * STEP;
        self.at += self.v * STEP;
        if (to - self.at).abs() < 0.0015 && self.v.abs() < 0.03 {
            *self = Spring { at: to, v: 0.0 };
        }
    }
}
/// Follows the tilt of the console in the way a table does: what is smaller than the slack does not move it at all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lazy {
    held: f32,
    pub at: f32,
}
impl Lazy {
    pub fn step(&mut self, to: f32, dt: f32) {
        let off = to.clamp(-1.0, 1.0) - self.held;
        self.held += off - off.clamp(-0.035, 0.035);
        self.at += (self.held - self.at) * (dt * 7.0).min(1.0);
        if (self.held - self.at).abs() < 0.0015 {
            self.at = self.held;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_keep_every_corner_in_order() {
        let eye = Eye::new(Mat::ONE, 100.0, 400.0, 20.0, 0.7);
        let s = Sprite { tex: Tex::asset(0, 0), x: 7, y: 5, w: 81, h: 29, scale: 1 };
        let to = |x: f32, y: f32| [x * 6.0 - 3.0, y * 5.0 - 2.5, -12.0 - x * y];
        let color = Rgba([43, 75, 102, 200]);
        for (w, h) in [(0, 1), (1, 0), (1, 1), (4, 3), (8, 2), (9, 2), (19, 5)] {
            let (mut got, mut want) = (List::default(), List::default());
            sheet(&mut got, &eye, &Mat::ONE, &s, (0.25, 0.75), (w, h), Blend::Alpha, color, &to);
            for j in 0..h {
                for i in 0..w {
                    let xy = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
                        .map(|(x, y)| (x as f32 / w as f32, y as f32 / h as f32));
                    let p = xy.map(|(x, y)| eye.spot(&Mat::ONE, to(x, y)));
                    let uv = xy.map(|(x, y)| (7.0 + (0.25 + x * 0.5) * 81.0, 5.0 + y * 29.0));
                    want.quad(s.tex, Blend::Alpha, p.map(|v| (v.0, v.1)), uv, [color; 4], p.map(|v| v.2));
                }
            }
            assert_eq!(got.verts.len(), w * h * 6);
            assert_eq!(got.verts, want.verts);
            assert_eq!(got.cmds, want.cmds);
        }
    }
}
