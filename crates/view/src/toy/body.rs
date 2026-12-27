// SPDX-License-Identifier: MIT
//! The cassette as it is seen: on both screens, in the hand and in the drawer. `cassette` and `drawer` say where everything is.
pub use super::room::{look, lower, upper, wrapped, Eye, Hold, PLASTIC, ZOOM};
use super::room::{sheet, Ink, LIGHT, METAL, PAINT, PANE};
use super::{
    room,
    tape::{Tape, HUB},
};
use crate::{art::cassette as art, Model};
use alloc::{format, string::String, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI};
use ft_draw::{list::corner, mat::sin_cos, Blend, Font, List, Mat, Rgba, Sprite, Tex, Type};

/// Measures in cm, as in art/cassette/model.py: middle of the shell at the origin, the open edge towards -y, z to the eye
pub const HUBS: [(f32, f32); 2] = [(-2.125, 0.29), (2.125, 0.29)];
pub const SCREWS: [(f32, f32); 5] = [(-4.62, 2.8), (4.62, 2.8), (-4.62, -2.8), (4.62, -2.8), (0.0, -1.98)];
pub const STAR: (f32, f32) = (-4.03, -2.02);
pub const TABS: [(f32, f32); 2] = [(-3.72, 2.92), (3.72, 2.92)];
pub const HALF: (f32, f32) = (5.02, 3.19);
/// The label, and the mat below the thick edge
pub const FACE: f32 = 0.435;
pub const MAT: f32 = -0.6;
/// Points of the lower screen to the centimetre, on the label
pub const CM: f32 = 29.0;
/// How the cassette is held when it is out: from the hand's side, a little turned, and from straight above.
pub const UPPER: Hold = Hold { at: [0.1, -0.1, -27.2], turn: 0.17, tip: -0.58, side: 0.0, glass: 25.8, eyes: 1.5 };
pub const LOWER: Hold =
    Hold { at: [0.0, 15.0 / CM, -27.0 - FACE], turn: 0.0, tip: 0.0, side: 0.0, glass: 27.0, eyes: 0.0 };
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reel {
    /// How far the hub lies from the middle of its hole
    pub at: (f32, f32),
    pub angle: f32,
    pub radius: f32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pencil {
    /// Where its point stands (on the shell, height above the mat)
    pub at: (f32, f32),
    pub up: f32,
    /// Where it leans to, as the sine in both directions, and how far it is rolled
    pub lean: (f32, f32),
    pub roll: f32,
}
/// From where the hand comes with the pencil: where its point is then, off both screens at their upper right corner, and how high it is
/// held over the shell
const FROM: (f32, f32) = (7.1, 4.9);
const OVER: f32 = 1.5;
/// From its point to its far end
const LONG: f32 = 5.4;
impl Pencil {
    /// Its point and its far end
    pub fn ends(&self) -> [[f32; 3]; 2] {
        [0.0, LONG].map(|z| pencil(self).point([0.0, 0.0, z]))
    }
    /// The hand brings it: 0 still off the screens, 1 in its hub. It comes over the hub, and then down.
    pub fn brought(self, t: f32) -> Option<Pencil> {
        let (far, high) = ((1.0 - t / 0.75).max(0.0), ((1.0 - t) / 0.45).min(1.0));
        let (far, high) = (far * far, OVER * high * high * (3.0 - 2.0 * high));
        let to = |a: f32, b: f32| a + (b - a) * far;
        (t > 0.0).then_some(Pencil { at: (to(self.at.0, FROM.0), to(self.at.1, FROM.1)), up: self.up + high, ..self })
    }
}
/// Everything about the cassette that can move
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub reels: [Reel; 2],
    pub screws: [f32; 5],
    /// 0 lies, 1 lifted
    pub star: f32,
    /// How far they are pushed in, 0 to 1
    pub tabs: [f32; 2],
    pub felt: f32,
    pub pencil: Option<Pencil>,
    pub spill: Spill,
    /// Side B lies up. Everything here is told as one sees it from side A, but for the pencil, which stands in the side that is up.
    pub over: bool,
}
/// Tape that rough handling has pulled out of the open edge
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spill {
    /// How far the loop reaches out, in cm
    pub far: f32,
    /// Where down is, seen from the side that is up; 1 is the weight of it
    pub down: [f32; 3],
}
impl Spill {
    const PARTS: usize = 16;
    /// A piece of the loop, `u` from one end to the other: its middle, and which way the tape is wide. Seen from the front a tape is
    /// only an edge; hanging free it twists and shows its face.
    fn at(&self, u: f32) -> ([f32; 3], [f32; 3]) {
        let ((d, c), far) = (sin_cos(PI * u), self.far);
        let (st, ct) = sin_cos(d * (0.9 + sin_cos(u * 9.0 + far * 2.0).0 * 0.5));
        let [x, y, z] = self.down.map(|v| v.clamp(-1.0, 1.0));
        // it lies on the mat, or hangs
        let z = (z * far * d * 0.6).max(MAT + 0.02 + 0.19 * ct.abs());
        let at = [-c * (0.55 + 0.9 * far * d) + x * far * d * 0.9, 0.02 - HALF.1 - far * d * (0.72 - 0.28 * y), z];
        (at, [st * 0.19, st * 0.06, ct * 0.19])
    }
    fn draw(&self, eye: &Eye, at: &Mat, l: &mut List) {
        if self.far < 0.03 {
            return;
        }
        let on = eye.before(at);
        let light = eye.room(LIGHT);
        let (mut a, mut b) = (Vec::with_capacity(Self::PARTS + 1), Vec::with_capacity(Self::PARTS + 1));
        for k in 0..=Self::PARTS {
            let u = k as f32 / Self::PARTS as f32;
            let ((p, w), (q, _)) = (self.at(u), self.at(u + 0.01));
            let t = on.direction([q[0] - p[0], q[1] - p[1], q[2] - p[2]]);
            let v = on.direction(w);
            let n = [t[1] * v[2] - t[2] * v[1], t[2] * v[0] - t[0] * v[2], t[0] * v[1] - t[1] * v[0]];
            let long = libm::sqrtf(n.iter().map(|v| v * v).sum()).max(1e-6);
            let lit = (n[0] * light[0] + n[1] * light[1] + n[2] * light[2]).abs() / long;
            // brown, and as smooth as glass where it looks to the light
            let c = Rgba::hex(0x4A2E20).mix(Rgba::hex(0xB08A6C), lit * lit * lit * 0.9);
            for (row, s) in [(&mut a, 1.0), (&mut b, -1.0)] {
                let (x, y, z) = eye.spot(&on, [0, 1, 2].map(|i| p[i] + s * w[i]));
                row.push(corner((x, y), (0.0, 0.0), c, z));
            }
        }
        l.band(Tex::NONE, Blend::Alpha, &a, &b);
    }
}
impl Body {
    /// Wound to a place of the song, everything at rest
    pub fn still(tape: &Tape, ms: f64) -> Body {
        let mut b = Body { pencil: Some(REST), ..Body::default() };
        b.wound(tape, ms);
        b.reels.iter_mut().for_each(|r| r.at = (0.0, -PLAY));
        b
    }
    pub fn wound(&mut self, tape: &Tape, ms: f64) {
        for (i, r) in self.reels.iter_mut().enumerate() {
            (r.radius, r.angle) = tape.radius_angle(i, ms);
        }
    }
}
/// How far a hub can move in its hole
pub const PLAY: f32 = 0.06;
/// How far the pencil leans in a hand, and how it stands when nobody holds it: between the year and the print beside the window
pub const LEAN: f32 = 0.40;
pub const REST: Pencil = Pencil { at: (HUBS[1].0, HUBS[1].1 - PLAY), up: 0.02, lean: (0.44, 0.25), roll: 0.0 };

/// What is written on the label, worked out once for each song
pub struct Writing {
    lines: Vec<String>,
    /// Size of the letters; 1 is 22 points on the lower screen
    size: f32,
    year: String,
    year_width: f32,
    number: Sprite,
}
/// The line that one writes on, in points of the lower screen from the middle of the label. It ends where the pencil would hide it.
const LEFT: f32 = -3.62 * CM;
const RIGHT: f32 = 2.80 * CM;
const PEN: Rgba = Rgba::hex(0x1E3486);
const RED: Rgba = Rgba::hex(0xC22E2A);
const PRINT: Rgba = Rgba::hex(0x222636);

impl Writing {
    pub fn new(m: &dyn Model, t: &Type, tape: &Tape) -> Writing {
        let now = m.now();
        let year = now.album.and_then(|a| m.album(a)).map_or(0, |a| a.year);
        let year = if (1000..3000).contains(&year) { format!("{year}") } else { String::new() };
        Writing::of(t, now.title, year, tape.minutes)
    }
    /// A title, and in red at the end of its line a year, a day, a name
    pub fn of(t: &Type, title: &str, year: String, minutes: u16) -> Writing {
        let year_width = t.width(Font::Pen, &year) as f32 * 1.25;
        let room = RIGHT - LEFT - if year.is_empty() { 0.0 } else { year_width + 14.0 };
        let (lines, size) = room::lines(t, title, room);
        let number = match minutes {
            60 => art::NUM60,
            90 => art::NUM90,
            120 => art::NUM120,
            _ => art::NUM180,
        };
        Writing { lines, size, year, year_width, number }
    }
    /// The other side: who sings, and on what
    pub fn other(m: &dyn Model, t: &Type, tape: &Tape) -> Writing {
        let now = m.now();
        let rows: Vec<&str> = [now.artist, now.album_name].into_iter().filter(|s| !s.trim().is_empty()).collect();
        if let [artist, album] = rows[..] {
            let (mut lines, mut size) = (Vec::new(), 0.82f32);
            for s in [artist, album] {
                let (one, k) = room::lines(t, s, RIGHT - LEFT);
                // two rows, whatever would have to be broken
                size = size.min(k);
                lines.push(match &one[..] {
                    [one] => one.clone(),
                    _ => format!("{}…", one[0].trim_end_matches('…')),
                });
            }
            return Writing { lines, size, ..Writing::of(t, "", String::new(), tape.minutes) };
        }
        Writing::of(t, rows.first().copied().unwrap_or(""), String::new(), tape.minutes)
    }
    /// `on`: the shell before the eye
    fn draw(&self, eye: &Eye, on: &Mat, l: &mut List, t: &mut Type) {
        let at = |x: f32, y: f32| eye.spot(on, [x / CM, y / CM, FACE]);
        // the print on the left of the window
        let (n, y) = (&self.number, 0.29 * CM);
        let (w, h) = (n.w as f32, n.h as f32);
        let (x0, y0) = (libm::roundf(-3.90 * CM - w / 2.0), libm::roundf(y + h / 2.0));
        let c = [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)];
        let p = c.map(|(x, y)| at(x0 + x, y0 - y));
        let uv = c.map(|(x, y)| (n.x as f32 + x, n.y as f32 + y));
        l.quad(n.tex, Blend::Alpha, p.map(|p| (p.0, p.1)), uv, [PRINT; 4], p.map(|p| p.2));
        let mut line = |s: &str, x0: f32, foot: f32, size: f32, color: Rgba, seed: f32| {
            Ink { font: Font::Pen, color, size, cm: CM, face: FACE, seed }.write(l, t, eye, on, s, x0, foot)
        };
        let two = self.lines.len() > 1;
        for (i, s) in self.lines.iter().enumerate() {
            line(s, LEFT + 2.0, foot(two, i), self.size, PEN, 1.3 * i as f32);
        }
        line(&self.year, RIGHT - self.year_width, 45.0, 1.25, RED, 2.0);
    }
}

/// The writing on a cassette with the song that plays
pub fn label(m: &dyn Model, t: &Type) -> room::Label {
    let now = m.now();
    let mut label = room::Label { cm: CM, lines: Vec::new() };
    if now.state != crate::model::Playing::Nothing {
        let w = Writing::new(m, t, &Tape::new(now.id, now.len_ms));
        let two = w.lines.len() > 1;
        for (i, s) in w.lines.into_iter().enumerate() {
            label.lines.push((s, LEFT + 2.0, foot(two, i), w.size, PEN));
        }
        label.lines.push((w.year, RIGHT - w.year_width, 45.0, 1.25, RED));
    }
    label
}
/// The foot of a line of the title, one or two of them
fn foot(two: bool, i: usize) -> f32 {
    if two {
        61.0 - 18.5 * i as f32
    } else {
        47.0
    }
}
/// Its soft shadow on a level `below` its middle. Draw what it falls on first. `high`: above where it usually lies.
pub fn shadow(l: &mut List, eye: &Eye, at: &Mat, below: f32, high: f32, dark: f32) {
    room::shadow(l, eye, &art::SHADE, (HALF.0 + 1.6, HALF.1 + 1.6), at, below, high, dark);
}
fn pencil(p: &Pencil) -> Mat {
    // turned round the way it leans, not rolled by it
    let (x, y) = p.lean;
    let s = libm::sqrtf(x * x + y * y).min(1.0);
    let turn = if s > 1e-4 {
        let (cx, cy, c) = (x / s, y / s, libm::sqrtf(1.0 - s * s));
        let k = 1.0 - c;
        Mat([[1.0 - cx * cx * k, -cx * cy * k, x, 0.], [-cx * cy * k, 1.0 - cy * cy * k, y, 0.], [-x, -y, c, 0.]])
    } else {
        Mat::ONE
    };
    // the point goes the other way, so that it leans on the rim of the hub
    Mat::moved(p.at.0 - x * 0.70, p.at.1 - y * 0.70, MAT + p.up) * turn * Mat::turn_z(p.roll)
}
/// The shadow of the pencil: on the face of the shell from the hub on, and beyond its rim on the mat; or on the floor beside it
fn pencil_shadow(l: &mut List, eye: &Eye, on: &Mat, p: &Mat, dark: f32) {
    let foot = p.point([0.0; 3]);
    let stands = foot[0].abs() < HALF.0 && foot[1].abs() < HALF.1;
    let levels = if stands { &[(MAT, 1.0f32), (FACE + 0.004, 1.35)][..] } else { &[(MAT, 0.0)] };
    for &(level, from) in levels {
        let fall = |z: f32| {
            let [x, y, h] = p.point([0.0, 0.0, z]);
            let d = (h - level) / LIGHT[2];
            (x - LIGHT[0] * d, y - LIGHT[1] * d)
        };
        let (a, b) = (fall(from), fall(5.5));
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = libm::sqrtf(dx * dx + dy * dy).max(0.01);
        // a pencil that points at the light has next to none: a soft spot, not a line across
        let (long, dark) = (len.max(1.4) / len, dark * (len / 1.4).min(1.0));
        let (dx, dy, len) = (dx * long, dy * long, len * long);
        // only the part that lies on this level: up to the rim of the shell, or from there on
        let edge = |v: f32, d: f32, half: f32| if d.abs() < 1e-4 { 9.0 } else { (half * d.signum() - v) / d };
        let rim = edge(a.0, dx, HALF.0 - 0.05).min(edge(a.1, dy, HALF.1 - 0.05)).clamp(0.0, 1.0);
        let (t0, t1) = match level == MAT {
            true if stands => (rim, 1.0),
            true => (0.0, 1.0),
            false => (0.0, rim),
        };
        if t1 - t0 < 0.01 {
            continue;
        }
        let (nx, ny) = (-dy / len * 0.62, dx / len * 0.62);
        let c = Rgba([10, 16, 22, (dark * 255.0) as u8]);
        sheet(l, eye, on, &art::ROD, (t0, t1), (4, 1), Blend::Alpha, c, &|x, y| {
            let (t, s) = (t0 + (t1 - t0) * x, 1.0 - 2.0 * y);
            // it begins as narrow as the point that lies there
            let s = if stands { s } else { s * (t * 4.2).min(1.25) };
            [a.0 + dx * t + nx * s, a.1 + dy * t + ny * s, level]
        });
    }
}
impl Body {
    /// `at`: where the shell lies in the world, with the side up that is up. What lies under it is drawn before. `w`: what is written
    /// on side A and on side B
    pub fn draw(&self, eye: &Eye, at: &Mat, w: [&Writing; 2], l: &mut List, t: &mut Type) {
        let up = *at;
        let shell = if self.over { up * Mat::turn_y(PI) } else { up };
        let back = shell * Mat::turn_y(PI);
        let a = eye.faces(&shell, FACE);
        // Whichever side one looks into: hubs, tape and window are the same ones seen from there. They stand so as if they had been
        // made for this side, only the other way round.
        let (inner, m) = if a { (shell, 1.0) } else { (back, -1.0) };
        let white = Rgba::WHITE;
        // it comes out of the open edge: whoever does not see that has the shell before it
        let edge = up * Mat::turn_x(FRAC_PI_2);
        let before = eye.faces(&edge, HALF.1);
        if !before {
            self.spill.draw(eye, &up, l);
        }
        l.look(&look(eye, PLASTIC));
        l.mesh(art::SHELL, 0, art::ATLAS, &shell, white);
        if eye.faces(&back, FACE) {
            l.mesh(art::BACK, 0, art::ATLAS, &back, white);
            l.mesh(art::BACK_LABEL, 0, art::LABEL_B, &back, white);
        }
        // after what hides most of it
        l.mesh(art::INSIDE, 0, art::ATLAS, &inner, white);
        for ((x, y), r) in HUBS.into_iter().zip(&self.reels) {
            let hub = inner * Mat::moved((x + r.at.0) * m, y + r.at.1, 0.0) * Mat::turn_z(r.angle * m);
            l.mesh(art::HUB, 0, art::ATLAS, &hub, white);
            let k = r.radius.max(HUB as f32 + 0.02);
            l.mesh(art::PACK, 0, art::ATLAS, &(hub * Mat::scale(k, k, 1.0)), white);
        }
        l.mesh(art::FELT, 0, art::ATLAS, &(shell * Mat::moved(0.0, 0.07 * self.felt, 0.0)), white);
        if before {
            self.spill.draw(eye, &up, l);
        }
        for ((x, y), p) in TABS.into_iter().zip(self.tabs) {
            let hinge = Mat::moved(x, y, FACE + 0.012 - 0.05 * p) * Mat::turn_x(-0.30 * p);
            l.mesh(art::TAB, 0, art::ATLAS, &(shell * hinge), white);
        }
        // on the label, before anything stands on it, unless it is turned away
        if a {
            w[0].draw(eye, &eye.before(&shell), l, t);
        } else {
            w[1].draw(eye, &eye.before(&back), l, t);
        }
        // the sticker opens on its right side, towards the light
        let s = self.star;
        if s > 0.0 {
            let below = Mat::moved(STAR.0 + 0.08 * s, STAR.1 - 0.06 * s, FACE + 0.006)
                * Mat::turn_z(0.2)
                * Mat::scale(0.62, 0.62, 1.0);
            l.mesh(art::STAR, 0, art::ATLAS, &(shell * below), Rgba([10, 12, 16, (120.0 * s) as u8]));
        }
        let star = Mat::moved(STAR.0, STAR.1, FACE + 0.012)
            * Mat::turn_z(0.2)
            * Mat::moved(-0.5, 0.0, 0.0)
            * Mat::turn_y(-0.5 * s)
            * Mat::moved(0.5, 0.0, 0.0)
            * Mat::scale(0.62, 0.62, 1.0);
        l.mesh(art::STAR, 0, art::ATLAS, &(shell * star), white);
        l.look(&look(eye, METAL));
        for (i, ((x, y), a)) in SCREWS.into_iter().zip(self.screws).enumerate() {
            let z = if i == 4 { 0.605 } else { FACE + 0.005 };
            l.mesh(art::SCREW, 0, art::ATLAS, &(shell * Mat::moved(x, y, z) * Mat::turn_z(a)), white);
        }
        if let Some(p) = &self.pencil {
            let m = pencil(p);
            if p.up < 1.0 {
                // one that lies is near its shadow over its whole length
                let flat = p.lean.0 * p.lean.0 + p.lean.1 * p.lean.1;
                pencil_shadow(l, eye, &eye.before(&up), &m, (0.34 + 0.4 * flat * flat) * (1.0 - p.up));
            }
            l.look(&look(eye, PAINT));
            l.mesh(art::PENCIL, 0, art::ATLAS, &(up * m), white);
        }
        l.look(&look(eye, PANE));
        l.mesh(art::GLASS, 1, art::PANE, &inner, white);
    }
}
/// The cutting mat below the thick edge
pub fn mat(l: &mut List, eye: &Eye, t: &mut Type, opaque: u8) {
    room::mat(l, eye, t, MAT, opaque);
}
/// From one roll of the pencil to another: it looks the same after each of its six sides.
pub fn rolled(from: f32, to: f32, t: f32) -> f32 {
    to - wrapped((to - from) * 6.0) / 6.0 * (1.0 - t)
}
pub const QUARTER: f32 = FRAC_PI_2;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::Demo;
    #[test]
    fn any_title_fits() {
        let mut t = Type::new();
        t.add(Font::Pen, include_bytes!("../../../../assets/fonts/pen.ftf").to_vec()).unwrap();
        let mut demo = Demo::new();
        let song = demo.queue[demo.at].song as usize;
        let (long, wide) = ("가나다라마바사 ".repeat(30), "M".repeat(300));
        for (title, lines) in
            [("밤", 1), ("그날 우리가 놓친 버스는 어디로 갔을까", 2), (long.as_str(), 2), (wide.as_str(), 2), ("", 1)]
        {
            demo.songs[song].name = title.into();
            let w = Writing::new(&demo, &t, &Tape::new(0, 1));
            assert_eq!((w.lines.len(), w.year.as_str()), (lines, "2011"), "{title}");
            for l in &w.lines {
                let wide = t.width(Font::Pen, l) as f32 * w.size;
                assert!(wide <= RIGHT - LEFT - w.year_width - 13.0, "{title}: {wide}");
            }
            // no word is left alone
            assert!(!title.contains("버스") || w.lines[1].contains(' '), "{:?}", w.lines);
        }
    }
}
