// SPDX-License-Identifier: MIT
//! The CD and its case. Rules and movement: `crates/toys/src/cd.rs`. Shapes and colours: art/cd.
//! The hand has the case, and in it the disc, straight before it; above one sees how the lid stands open and what is written in it.
//! Taken out, the disc lies on the rubber cone of a stub of pencil that stands in the hub, and turns there like a top.
use super::{
    room::{self, smooth, Hold, Ink, METAL, PAINT, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{cd as art, cd_snd as snd},
    build::Face,
    model::{Kind, Playing, Shelf},
    scene::Moment,
    words::{self, Words},
};
use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI};
use ft_draw::{
    list::{corner, Vtx},
    mat::sin_cos,
    Blend, Font, List, Look, Mat, Rgba, Tex, Type,
};
use ft_text::wrap;
use ft_toys::{
    cd::{self, Case, Cd, Seat},
    Event, Sound,
};

/// Measures in cm, as in art/cd/make.py
const HALF: (f32, f32) = (7.1, 6.23);
const MIDDLE: f32 = -0.65;
const HINGE: f32 = -7.45;
const LONG: f32 = 13.9;
const RIM: f32 = 0.20;
/// The middle of the disc: on the hub, let go by it, on the cone of the stub, carried above that
const SEATED: f32 = 0.16;
const LOOSE: f32 = 0.05;
const POINT: f32 = -0.36;
const ON_CONE: f32 = POINT + 3.02 + 0.86;
const CARRIED: f32 = 5.8;
/// Turned over it is upright for a moment, and must clear the cone
const OVER: f32 = 7.8;
/// The booklet: its middle from the hinge, its half, its front
const BOOK: (f32, f32, f32) = (0.24 + 7.45, 5.96, 0.40);
/// The same as `toy::cover` tells it
pub const COVER: (f32, f32, f32) = (HINGE + BOOK.0 - BOOK.1, HINGE + BOOK.0 + BOOK.1, 5.98);
/// The recorded part of the disc
const TRACKS: (f32, f32) = (2.42, 5.78);
/// Where the stub lies beside the case
const STUB: (f32, f32) = (7.75, -1.4);
const CM: f32 = 16.0;

/// Pressed metal below lacquer: it mirrors less than a bare sheet, or the lower eye would see nothing but the ceiling
const DISC: Look = Look { shine: 0.45, power: 26.0, mirror: 0.42, facing: 0.22, ..METAL };
/// The pane lies flat on the cover, whose colours must come through
const LID: Look = Look { mirror: 0.55, facing: 0.06, shine: 0.4, ..PANE };
/// Its colour is in its picture
const SHADOW: Look = Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, mirror: 0.0, ..PANE };
/// The cover lies straight below the lamp, and is not to be brighter than it is anywhere else
const PRINT: Look = Look { key_rgb: [0.56, 0.51, 0.45], ..PLASTIC };
/// Below this angle the lid hangs over the disc
const HANGS: f32 = 84.0;
/// Lamps that the grooves break into colours, and how strongly: the one of the room, and a window at the right
const LAMPS: [([f32; 3], f32); 2] = [([-0.40, 0.27, 0.88], 1.0), ([0.62, 0.20, 0.76], 0.75)];
/// A groove every so many micrometres; the picture of the colours reaches to 2.56 of them
const GROOVE: f32 = 1.6 / 2.56 * 128.0;
const FAN: usize = 6;
/// Pulled from here on, near its right edge, a shut case opens; anywhere else it is turned
const EDGE: f32 = 4.7;
/// The card on the back: the line above its first song in points from the middle, how many songs have room, and between two of them
const FIRST: f32 = 78.0;
const SONGS: usize = 11;
const LINE: f32 = 12.4;
/// Where the light of the pickup shines through the disc, seen from its middle
const PICKUP: f32 = 0.62;

/// What only the eye sees
#[derive(Default)]
pub struct Album {
    /// The picture of the disc that turns fast goes round slowly by itself, or it would seem to stand still
    slow: f32,
    /// What is written on a sleeve without a cover, and for which album
    name: String,
    lines: Vec<String>,
    size: f32,
    album: Option<u32>,
    /// Nothing moved that is seen: it plays in the shut case
    hidden: bool,
    /// What is printed on the back, and for which song
    back: Vec<(String, String, bool)>,
    of: Option<(u32, u32)>,
    /// Name and length of a song that belongs to no album
    alone: Option<(String, u32)>,
    /// So many ms of the album have been read before this song began
    before: u32,
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: [f32; 3]) -> [f32; 3] {
    let l = libm::sqrtf(dot(a, a)).max(1e-4);
    a.map(|v| v / l)
}
/// How much of what the rules know is seen: nothing in the drawer, where it lies shut, all of it on the mat
fn there(e: &Easel) -> f32 {
    e.ground.as_ref().map_or(e.mat as u8 as f32, |g| g.there)
}
/// The way of the stub from the mat (0) into the hub (1), while the disc is held above it
fn stands(lift: f32) -> f32 {
    smooth((lift - 0.22) / 0.56)
}
/// How much of the way it is still lying
fn lies(t: f32) -> f32 {
    1.0 - smooth(t / 0.7)
}
/// Beside the case it lies on its point and on the edge of the cone.
fn stub_at(t: f32) -> Mat {
    let place = |a: f32, b: f32| a + (b - a) * t;
    let floor = Album::MAT + 0.02;
    let z = place(floor, POINT) + sin_cos(PI * t).0;
    Mat::moved(place(STUB.0, 0.0), place(STUB.1 - 1.9, 0.0), z)
        * Mat::turn_x((-FRAC_PI_2 + 0.262) * lies(t))
        * Mat::turn_z(0.5)
}
/// How high the disc is
fn high(r: &Case, left: f32) -> f32 {
    let lift = r.lift * left;
    let seat = SEATED + if r.seat == Seat::Free { LOOSE } else { 0.0 };
    let up = seat + (CARRIED - seat) * smooth(lift / 0.34);
    let down = up + (ON_CONE - up) * smooth((lift - 0.78) / 0.22);
    down + OVER * sin_cos(r.flip * left).0.abs()
}
fn disc_at(r: &Case, left: f32) -> Mat {
    let on = r.seat == Seat::Out;
    let k = if on { smooth((r.lift * left - 0.78) / 0.22) } else { 0.0 };
    // a hand never holds it quite level
    let carried = 0.16 * sin_cos(PI * (r.lift * left).min(1.0)).0;
    Mat::moved(r.shift[0] * left, r.shift[1] * left, high(r, left))
        * Mat::turn_x(r.disc.y * k + carried)
        * Mat::turn_y(r.disc.x * k + r.flip * left)
}
fn lid_at(a: f32) -> Mat {
    Mat::moved(HINGE, 0.0, 0.0) * Mat::turn_y(-a.to_radians())
}

fn lines(t: &Type, name: &str) -> (Vec<String>, f32) {
    let (lines, size) = room::lines(t, name, 150.0);
    match &lines[..] {
        [one] => {
            let size = (150.0 / t.width(Font::Pen, one).max(1) as f32).min(1.7);
            (lines, size)
        }
        _ => (lines, size),
    }
}
/// Where line `i` of `n` begins, and its foot, in points from the origin of the case
fn place(t: &Type, line: &str, i: usize, n: usize, size: f32) -> (f32, f32) {
    let wide = t.width(Font::Pen, line) as f32 * size;
    ((HINGE + BOOK.0) * CM - wide / 2.0, 24.0 * size * ((n - 1) as f32 / 2.0 - i as f32) - 6.0 * size)
}
/// The same on the case that lies in the drawer
pub fn label(m: &Moment, t: &Type) -> Option<room::Label> {
    let face = Face::of(&m.model.now(), m).filter(|f| f.whole().is_none())?;
    let (all, size) = lines(t, room::song(m.model));
    let n = all.len();
    let line = |(i, s): (usize, String)| {
        let (x, foot) = place(t, &s, i, n, size);
        (s, x, foot, size, room::pen(face.papers()[0]))
    };
    Some(room::Label { cm: CM, lines: all.into_iter().enumerate().map(line).collect() })
}

impl Album {
    fn cover(&mut self, e: &mut Easel, lid: &Mat) {
        let now = e.m.model.now();
        let face = Face::of(&now, e.m);
        if let Some(Face::Large(tex) | Face::Small(tex)) = face {
            e.l.mesh(art::COVER, 0, tex, lid, Rgba::WHITE);
            return;
        }
        let paper = face.map_or(Rgba::hex(0xD9D0BA), |f| f.papers()[0]);
        e.l.mesh(art::BLANK, 0, art::ATLAS, lid, paper);
        let name = room::song(e.m.model);
        if name != self.name || self.size == 0.0 {
            self.name = name.into();
            (self.lines, self.size) = lines(e.t, name);
        }
        let mut ink =
            Ink { font: Font::Pen, color: room::pen(paper), size: self.size, cm: CM, face: BOOK.2 + 0.004, seed: 0.4 };
        for (i, s) in self.lines.iter().enumerate() {
            let (x, foot) = place(e.t, s, i, self.lines.len(), self.size);
            ink.write(e.l, e.t, &e.eye, &e.eye.before(lid), s, x - HINGE * CM, foot);
            ink.seed += 1.1;
        }
    }
    /// All of the lid that is not clear
    fn draw_lid(&mut self, e: &mut Easel, lid: &Mat) {
        e.look(PRINT);
        self.cover(e, lid);
        // its last page looks away from the lamp, and has the light of the room
        e.look(PAINT);
        e.mesh(art::BOOK, art::ATLAS, lid);
        // the price sticks on the pane and is seen from behind as well
        e.mesh(art::PRICE, art::ATLAS, lid);
    }
    /// The colours in the grooves: light comes back where they lie square to the plane of lamp and eye, and there the way from groove
    /// to groove decides which colour it has. They stay where the lamp is while the disc turns below them.
    fn colours(e: &mut Easel, at: &Mat, lean: f32, much: f32) {
        let eye = e.eye;
        let view = &eye.cam.view;
        // the place of the eye in the room
        let o = view.point([0.0; 3]);
        // what the eye sees, told as the case lies: the lamps stay in the room when that is turned
        let told = |d: [f32; 3]| [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| dot(view.direction(a), d));
        let from = told(o).map(|v| -v);
        let to_eye = |p: [f32; 3]| unit([0, 1, 2].map(|i| from[i] - p[i]));
        let (middle, up) = (at.point([0.0; 3]), at.direction([0.0, 0.0, 1.0]));
        let see = to_eye(middle);
        let facing = dot(up, see);
        // on the printed side the grooves are seen through lacquer
        let (side, clear) = if facing > 0.0 { (1.0, 0.50) } else { (-1.0, 0.95) };
        let clear = much * clear * smooth((facing.abs() - 0.05) / 0.25);
        let (ax, ay) = (at.direction([1.0, 0.0, 0.0]), at.direction([0.0, 1.0, 0.0]));
        let on = eye.before(at);
        for (lamp, strong) in LAMPS {
            let lamp = unit(told(eye.room(Mat::turn_z(lean).direction(lamp))));
            let half = [0, 1, 2].map(|i| lamp[i] + see[i]);
            let (hx, hy) = (dot(half, ax), dot(half, ay));
            let long = libm::sqrtf(hx * hx + hy * hy);
            let (toward, wide) = (libm::atan2f(hy, hx), (0.20 / (long + 0.02)).clamp(0.16, 0.9));
            let c = Rgba([255, 255, 255, (255.0 * clear * strong) as u8]);
            for turn in [0.0, PI] {
                let row = |radius: f32| -> [Vtx; FAN + 1] {
                    core::array::from_fn(|i| {
                        let t = i as f32 * (2.0 / FAN as f32) - 1.0;
                        let (s, c_) = sin_cos(toward + turn + t * wide);
                        let p = [radius * c_, radius * s, side * 0.062];
                        let see = to_eye(at.point(p));
                        let out = [0, 1, 2].map(|i| ax[i] * c_ + ay[i] * s);
                        let way = dot([0, 1, 2].map(|i| lamp[i] + see[i]), out).abs();
                        let (x, y, z) = eye.spot(&on, p);
                        corner((x, y), ((way * GROOVE).min(127.0), t.abs() * 15.5), c, z)
                    })
                };
                e.l.band(art::SPECTRUM, Blend::Alpha, &row(TRACKS.0), &row(TRACKS.1));
            }
        }
    }
    /// The songs of the album on the back of the case, as far as there is room around the one that plays
    fn list(&mut self, m: &Moment, t: &Type) {
        let now = m.model.now();
        let of = (now.id, m.model.stamp());
        // what is not in the collection has one number for all, and may learn its length late
        let alone = (self.album.is_none() && now.state != Playing::Nothing).then_some((now.title, now.len_ms));
        if self.of == Some(of) && self.alone.as_ref().map(|a| (&*a.0, a.1)) == alone {
            return;
        }
        (self.of, self.before) = (Some(of), 0);
        self.alone = alone.map(|a| (a.0.into(), a.1));
        self.back.clear();
        // a single
        if let Some((title, ms)) = alone {
            self.back.push(line(t, 1, title, ms, true));
        }
        let Some(shelf) = self.album.map(Shelf::Album) else { return };
        let all = m.model.rows(shelf);
        let at = m.model.find(shelf, Kind::Song(now.id)).unwrap_or(0).min(all);
        // a disc holds no more than 99, and an album of thousands is none
        self.before =
            (at.saturating_sub(99)..at).filter_map(|i| m.model.row(shelf, i)).fold(0, |a, r| a.saturating_add(r.ms));
        let first = at.saturating_sub(SONGS as u32 / 2).min(all.saturating_sub(SONGS as u32));
        for (i, r) in (first..all).take(SONGS).filter_map(|i| m.model.row(shelf, i).map(|r| (i, r))) {
            self.back.push(line(t, i + 1, r.name, r.ms, r.kind == Kind::Song(now.id)));
        }
    }
    /// What is printed on the back beside its picture
    fn draw_back(&mut self, e: &mut Easel) {
        let at = Mat::moved(MIDDLE, 0.0, 0.0) * Mat::turn_y(PI);
        let on = e.eye.before(&at);
        for (i, (name, time, plays)) in self.back.iter().enumerate() {
            let color = Rgba::hex(if *plays { 0xF09A70 } else { 0xE8DFC8 });
            let ink = Ink { font: Font::Small, color, size: 1.0, cm: CM, face: 0.524, seed: 0.0 };
            let foot = FIRST - 18.0 - LINE * i as f32;
            ink.write(e.l, e.t, &e.eye, &on, name, -96.0, foot);
            ink.write(e.l, e.t, &e.eye, &on, time, 96.0 - e.t.width(Font::Small, time) as f32, foot);
        }
    }
    /// Where it is read: from the inside to the outside, below the disc. The light of the pickup shines through it, and because the
    /// disc turns, a fine ring of it.
    fn reads(e: &mut Easel, at: &Mat, radius: f32, much: f32) {
        let (eye, on) = (e.eye, e.eye.before(at));
        if much <= 0.0 || on.direction([0.0, 0.0, 1.0])[2] < 0.1 {
            return;
        }
        let c = |a: f32| Rgba([232, 40, 30, (255.0 * a * much) as u8]);
        let spot = |x: f32, y: f32, c: Rgba| {
            let (x, y, z) = eye.spot(&on, [x, y, 0.066]);
            corner((x, y), (0.0, 0.0), c, z)
        };
        const N: usize = 40;
        let round = |r: f32, a: f32| -> [Vtx; N + 1] {
            core::array::from_fn(|i| {
                let (s, k) = sin_cos(i as f32 * (2.0 * PI / N as f32));
                spot(r * k, r * s, c(a))
            })
        };
        let rows = [(-0.10, 0.0), (-0.02, 0.5), (0.02, 0.5), (0.10, 0.0)].map(|(d, a)| round(radius + d, a));
        rows.windows(2).for_each(|w| e.l.band(Tex::NONE, Blend::Alpha, &w[0], &w[1]));
        let (s, k) = sin_cos(PICKUP);
        let (x, y) = (radius * k, radius * s);
        let glow = |r: f32, c: Rgba| -> [Vtx; 13] {
            core::array::from_fn(|i| {
                let (s, k) = sin_cos(i as f32 * (PI / 6.0));
                spot(x + r * k, y + r * s, c)
            })
        };
        let core = Rgba([255, 214, 190, (255.0 * much) as u8]);
        let rows = [glow(0.0, core), glow(0.10, core), glow(0.20, c(0.9)), glow(0.62, c(0.0))];
        rows.windows(2).for_each(|w| e.l.band(Tex::NONE, Blend::Alpha, &w[0], &w[1]));
    }
    fn draw_disc(&self, r: &Case, e: &mut Easel, left: f32, light: Rgba) {
        let flat = disc_at(r, left);
        let at = flat * Mat::turn_z(r.disc.a);
        // so fast that it cannot be read any more
        let fast = smooth((r.disc.w.abs() - 9.0) / 9.0);
        e.look(DISC);
        if fast > 0.0 {
            e.mesh(art::FAST, art::ATLAS, &(flat * Mat::turn_z(self.slow)));
        }
        if fast < 1.0 {
            let grown = if fast > 0.0 { Mat::scale(1.0, 1.0, 1.03) } else { Mat::ONE };
            let Rgba([r, g, b, _]) = light;
            e.l.mesh(art::DISC, 0, art::ATLAS, &(at * grown), Rgba([r, g, b, (255.0 * (1.0 - fast)) as u8]));
        }
    }
    /// The stub: beside the case, or upright in its hub
    fn draw_stub(&self, e: &mut Easel, t: f32) {
        if t < 1.0 {
            let (high, up) = (sin_cos(PI * t).0, lies(t));
            let foot = stub_at(t).point([0.0; 3]);
            let shade = Mat::moved(foot[0], foot[1] + 1.9 * up, 0.0) * Mat::scale(1.0, 0.25 + 0.75 * up, 1.0);
            e.shadow(&art::SHADE_STUB, (1.66, 3.40), &shade, Self::MAT + 0.002, high, 0.62 * (1.0 - t));
        }
        e.look(PLASTIC);
        e.mesh(art::STUB, art::ATLAS, &stub_at(t));
    }
    /// The shadow of a disc that is `up` above the tray. A mesh, not a sheet: the disc before it hides most of it.
    fn shade_disc(r: &Case, e: &mut Easel, up: f32, left: f32) {
        let away = (-room::LIGHT[0] / room::LIGHT[2] * up, -room::LIGHT[1] / room::LIGHT[2] * up);
        let half = 6.0 + 0.7 + 0.05 * up;
        let narrow = sin_cos(r.flip * left + FRAC_PI_2).0.abs().max(0.12);
        let on = Mat::moved(away.0, away.1, RIM + 0.012) * Mat::scale(half * narrow, half, 1.0);
        e.look(SHADOW);
        let c = Rgba([255, 255, 255, (255.0 * 0.62 / (1.0 + 0.10 * up)) as u8]);
        e.l.mesh(art::SOFT, 1, art::SOFTLY, &on, c);
    }
    /// What the open lid throws on a level: the light comes from the left, so it falls towards the case
    fn shade_lid(l: &mut List, eye: &room::Eye, a: f32, level: f32, dark: f32) {
        let (s, c) = sin_cos(a.to_radians());
        let slope = -room::LIGHT[0] / room::LIGHT[2];
        let away = -room::LIGHT[1] / room::LIGHT[2];
        let foot = |far: f32| {
            let high = (far * s - level).max(0.0);
            (HINGE + far * c + slope * high, away * high)
        };
        let c = Rgba([6, 22, 24, (dark * 255.0) as u8]);
        room::sheet(l, eye, &eye.before(&Mat::ONE), &art::SHADE, (0.0, 1.0), (4, 3), Blend::Alpha, c, &|x, y| {
            let (fx, fy) = foot(LONG * ((x - 0.107) / 0.786));
            [fx, fy + (HALF.1 + 0.85) * (1.0 - 2.0 * y), level]
        });
    }
}

/// One song on the back of the case: its number and name as far as there is room, how long it is, does it play
fn line(t: &Type, number: u32, name: &str, ms: u32, plays: bool) -> (String, String, bool) {
    let time = if ms > 0 { String::from(&*words::time(ms)) } else { String::new() };
    let room = 192.0 - 14.0 - t.width(Font::Small, &time) as f32;
    let name = format!("{number} {name}");
    let name = match wrap::fit(&name, &|c| t.letter(Font::Small, c), room as i32) {
        (_, false) => name,
        (n, true) => format!("{}…", &name[..n]),
    };
    (name, time, plays)
}
impl Thing for Album {
    type Rules = Cd;
    const NUMBER: u8 = super::CD;
    const GROUP: u16 = crate::art::CD;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = (168.0, 106.0);
    const FACE: f32 = RIM;
    const MAT: f32 = -0.56;

    fn upper(&self, r: &Cd) -> Hold {
        let r = r.view();
        let shut = Hold { at: [0.5, 0.2, -37.9], turn: 0.17, tip: -0.62, side: 0.0, glass: 36.5, eyes: 2.2 };
        // all of the lid is seen, and the disc on its cone
        let open = Hold { at: [5.3, -1.6, -51.5], tip: -0.60, side: -0.15, glass: 48.0, ..shut };
        let t = r.lid.a / 122.;
        let mut eye = shut.to(&open, smooth(t));
        // The far corner is highest halfway through opening, where the hinge can rest.
        let arch = sin_cos(PI * t).0;
        let room = 15. * arch + 8. * smooth(t);
        eye.at[1] -= 1.9 * arch;
        eye.tip += 0.24 * arch;
        eye.at[2] -= room;
        eye.glass += room;
        eye
    }
    fn middle(&self, _r: &Cd) -> [f32; 3] {
        [MIDDLE, 0.0, 0.0]
    }
    /// A disc on its cone is nearer to the eye, and what the finger means is seen farther out.
    fn place(&self, r: &Cd, (x, y): (f32, f32)) -> (f32, f32) {
        let near = if r.view().seat == Seat::Out { 1.0 - (ON_CONE - RIM) * CM / room::ZOOM[1] } else { 1.0 };
        let at = |v: f32, eye: f32, spot: f32| (eye + (v - eye) * near - spot) / CM;
        (at(x, 160.0, Self::SPOT.0), -at(y, 120.0, Self::SPOT.1))
    }
    fn has(&self, r: &Cd, (x, y): (f32, f32)) -> bool {
        let r = r.view();
        let case = (x - MIDDLE).abs() < HALF.0 && y.abs() < HALF.1;
        let stub = x > cd::STUB && x < STUB.0 + 1.1 && y < STUB.1 + 3.4 && y > STUB.1 - 2.2;
        match r.seat {
            Seat::Out => case || x < HINGE || x * x + y * y < 36.0,
            _ => case || stub || r.lid.a > 45.0 && x < HINGE,
        }
    }
    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("케이스를 끌면 돌고, 톡 하면 열린다", "Drag the case to turn it, tap it to open it"),
            w.tr(
                "디스크를 돌리면 감기고, 빨간 빛이 읽는 자리",
                "Turn the disc to wind. The red light is where it reads",
            ),
            w.tr("연필을 톡 하면 디스크가 그 위에서 돈다", "Tap the pencil: the disc spins on it"),
        ]
        .into()
    }
    /// Shut or open, as long as the disc sits in it: a loose one would fall out.
    fn solid(&self, r: &Cd) -> Option<Solid> {
        let r = r.view();
        let sits = r.seat == Seat::Seated && r.lift == 0.0 && r.preview.is_none();
        sits.then_some(Solid { middle: [MIDDLE, 0.0, 0.0], half: [HALF.0, HALF.1, 0.52] })
    }
    fn swung(&mut self, r: &mut Cd, by: &ft_toys::body::Motion) {
        let tip = self.lower(r).tip;
        r.turned(super::turn::down_in(by, tip), super::turn::back_in(by, tip));
    }
    fn hanging(&self, r: &Cd, there: f32, turned: &mut super::turn::Turned) {
        let a = r.view().lid.a * there;
        if a > 0. {
            let lid = lid_at(a);
            turned.end = lid.point([LONG, HALF.1, 0.]);
            turned.loop_at = Some((lid.point([LONG, -HALF.1, 0.]), 0.2));
        }
    }
    fn only_tapped(&self, r: &Cd, (x, y): (f32, f32)) -> bool {
        let r = r.view();
        r.lid.a == 0.0 && !r.lid.held && x < EDGE && x > MIDDLE - HALF.0 && y.abs() < HALF.1
    }
    const PAD: bool = true;
    fn covers(&self, _r: &Cd, out: &mut Vec<u32>) {
        // the small one, until the big one is there
        out.extend(self.album);
    }
    fn feed(&mut self, _r: &mut Cd, m: &Moment) {
        let now = m.model.now();
        self.album = now.album.filter(|_| now.state != Playing::Nothing);
    }
    fn step(&mut self, r: &Cd) -> bool {
        let r = r.view();
        self.hidden = r.lid.a == 0.0 && !r.lid.held && r.seat != Seat::Out && r.press == 0.0;
        let fast = r.disc.w.abs() > 9.0;
        if fast {
            self.slow = room::wrapped(self.slow + r.disc.w * room::STEP * 0.12);
        }
        fast
    }
    fn unseen(&self) -> bool {
        self.hidden
    }
    fn takes_b(&self, r: &Cd) -> bool {
        r.view().preview.is_some()
    }
    fn put_down(&mut self, r: &mut Cd) {
        r.put_back();
    }
    fn stands(&self, r: &Cd) -> bool {
        r.view().seat != Seat::Out
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Open, _) => (&snd::OPEN, 0.55, 0.05),
            (Sound::Hinge, _) => (&snd::CREAK, 0.3, 0.12),
            (Sound::Shut, _) => (&snd::SHUT, 0.7, 0.04),
            (Sound::Stop, _) => (&snd::STOP, 0.45, 0.05),
            (Sound::Snap, 0) => (&snd::FREE, 0.65, 0.04),
            (Sound::Snap, _) => (&snd::SEAT, 0.75, 0.04),
            (Sound::Knock, _) => (&snd::CONE, 0.45, 0.06),
            (Sound::Flick, _) => (&snd::FLICK, 0.4, 0.08),
            (Sound::Roll, _) => (&snd::WHIRR, 0.3, 0.06),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn lasts(&self, e: &Event) -> u64 {
        if e.sound == Sound::Roll {
            900
        } else {
            Self::LONG
        }
    }
    fn beside(&mut self, r: &Cd, e: &mut Easel) {
        let left = there(e);
        self.draw_stub(e, stands(r.view().lift * left));
    }
    fn draw(&mut self, r: &Cd, e: &mut Easel) {
        self.list(e.m, e.t);
        let r = r.view();
        let left = there(e);
        let lift = r.lift * left;
        let a = (r.lid.a * left).max(if r.seat != Seat::Out { 1.2 * e.stir } else { 0.0 });
        let lid = lid_at(a);
        let one = Mat::moved(MIDDLE, 0.0, 0.0);
        let turned = e.ground.as_ref().is_some_and(|g| g.turned.is_some());
        if turned {
            if a > 20.0 {
                let pane = lid * Mat::moved(LONG / 2.0, 0.0, 0.0);
                let below = Self::MAT + 0.002 - pane.point([0.0; 3])[2];
                e.shadow(&art::SHADE, (7.95, 7.08), &pane, below, 0.0, 0.42);
            }
        } else if let Some((l, eye, _, k)) = e.floor().filter(|_| a > 60.0) {
            Self::shade_lid(l, eye, a, Self::MAT + 0.002, 0.5 * k * smooth((a - 60.0) / 40.0));
        }
        let (half, below) = ((7.95, 7.08), Self::MAT + 0.002);
        e.shadow_beside(&art::SHADE, half, (7.0, 6.13), &one, below, 0.62);
        if e.mat && stands(lift) < 1.0 {
            self.draw_stub(e, stands(lift));
        }
        // what covers most comes first
        let behind = turned && e.eye.faces(&Mat::turn_y(PI), 0.52);
        let base = |e: &mut Easel, light| {
            e.look(PLASTIC);
            e.l.mesh(art::BASE, 0, art::ATLAS, &Mat::ONE, light);
        };
        if behind {
            base(e, Rgba::WHITE);
            self.draw_back(e);
        }
        if a < HANGS {
            self.draw_lid(e, &lid);
        }
        // little light comes in below a lid that is nearly shut
        let dim = (110.0 + 145.0 * smooth((a - 10.0) / 90.0)) as u8;
        let light = Rgba([dim, dim, dim, 255]);
        if e.mat && stands(lift) >= 1.0 {
            self.draw_stub(e, 1.0);
        }
        if a > 0.0 {
            self.draw_disc(r, e, left, light);
            e.look(PLASTIC);
            e.l.mesh(art::HUB, 0, art::ATLAS, &Mat::moved(0.0, 0.0, -0.05 * r.press), light);
        }
        if !behind {
            base(e, if a > 0.0 { light } else { Rgba::WHITE });
        }
        if a > 0.0 {
            if high(r, left) > SEATED + 0.3 {
                Self::shade_disc(r, e, high(r, left) - SEATED, left);
            }
            Self::colours(e, &disc_at(r, left), r.rainbow * 1.5, smooth((a - HANGS) / 18.0));
            if r.seat == Seat::Seated && lift == 0.0 {
                let ms = r.preview.unwrap_or(e.m.model.now().ms).saturating_add(self.before);
                let much = (e.m.model.now().state != Playing::Nothing) as u8 as f32;
                Self::reads(e, &disc_at(r, left), cd::radius(ms), much * smooth((a - HANGS) / 18.0));
            }
            e.look(Look { mirror: 0.25, ..LID });
            e.glass(art::MIDDLE, art::PANE, &disc_at(r, left));
        }
        if a >= HANGS {
            self.draw_lid(e, &lid);
        }
        e.look(LID);
        e.glass(art::LID, art::PANE, &lid);
        if !e.eye.faces(&lid, BOOK.2) {
            e.glass(art::LID_IN, art::PANE, &lid);
        }
    }
    fn over(&mut self, r: &Cd, m: &Moment, l: &mut List, t: &mut Type) {
        if let Some(to) = r.view().preview {
            super::cassette::card(l, t, m.model.now().ms, to, 1.0);
        }
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Album>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, Input, Intent, Keys, Model};

    /// So many pictures with these buttons; in how many of them something moved, and what was asked for
    fn run(toy: &mut Stage<Album>, d: &Demo, now: &mut u64, n: usize, keys: Keys) -> (usize, Vec<Intent>) {
        let mut out = Vec::new();
        let moved = (0..n).filter(|_| {
            *now += 17;
            let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            toy.step(&m, &Input { now: *now, dt: 17, keys, ..Input::default() }, &mut out)
        });
        (moved.count(), out)
    }
    #[test]
    fn the_shut_case_is_still_while_it_plays_and_the_disc_turns_in_the_open_one() {
        let (mut toy, mut d, mut now) = (Stage::<Album>::new(), Demo::new(), 1000);
        d.state = Playing::Yes;
        run(&mut toy, &d, &mut now, 30, Keys(0));
        assert_eq!(run(&mut toy, &d, &mut now, 60, Keys(0)).0, 0);
        run(&mut toy, &d, &mut now, 3, Keys::A);
        run(&mut toy, &d, &mut now, 90, Keys(0));
        assert!(run(&mut toy, &d, &mut now, 60, Keys(0)).0 > 55);
        d.state = Playing::Paused;
        run(&mut toy, &d, &mut now, 30, Keys(0));
        assert_eq!(run(&mut toy, &d, &mut now, 60, Keys(0)).0, 0);
    }
    #[test]
    fn winding_begins_with_y_and_b_takes_it_back() {
        let (mut toy, mut d, mut now) = (Stage::<Album>::new(), Demo::new(), 1000);
        d.state = Playing::Yes;
        run(&mut toy, &d, &mut now, 30, Keys(0));
        run(&mut toy, &d, &mut now, 3, Keys::A);
        run(&mut toy, &d, &mut now, 90, Keys(0));
        let wind = Keys(Keys::Y.0 | Keys::RIGHT.0);
        run(&mut toy, &d, &mut now, 30, wind);
        assert!(toy.rules().view().preview.is_some());
        let (_, out) = run(&mut toy, &d, &mut now, 3, Keys(wind.0 | Keys::B.0));
        let (_, more) = run(&mut toy, &d, &mut now, 30, Keys(0));
        assert!(!out.iter().chain(&more).any(|i| matches!(i, Intent::Seek(_))));
        run(&mut toy, &d, &mut now, 30, wind);
        let (_, out) = run(&mut toy, &d, &mut now, 30, Keys(0));
        assert_eq!(out.iter().filter(|i| matches!(i, Intent::Seek(_))).count(), 1);
    }
    #[test]
    fn sixty_times_the_same_sounds_and_looks_sixty_times_the_same() {
        let (mut toy, mut d, mut now) = (Stage::<Album>::new(), Demo::new(), 1000);
        d.state = Playing::Paused;
        run(&mut toy, &d, &mut now, 10, Keys(0));
        for k in 0..60 {
            let (_, mut out) = run(&mut toy, &d, &mut now, 4, Keys::A);
            out.extend(run(&mut toy, &d, &mut now, 110, Keys(0)).1);
            let heard =
                |takes: &[u16]| out.iter().filter(|i| matches!(i, Intent::Sound(id, ..) if takes.contains(id))).count();
            let open = k % 2 == 0;
            assert_eq!(toy.rules().view().lid.a, if open { 122.0 } else { 0.0 }, "{k}");
            assert_eq!(
                [&snd::OPEN[..], &snd::STOP, &snd::SHUT].map(heard),
                [open, open, !open].map(usize::from),
                "{k}"
            );
            assert!(toy.rules().rest(), "{k}");
        }
    }
    /// Whatever it is doing when B is pressed, soon it goes into the drawer, and the song stays where it is. A disc that is still in the
    /// air is brought home on the way there.
    #[test]
    fn b_takes_it_away_in_the_middle_of_everything() {
        let wind = Keys(Keys::Y.0 | Keys::RIGHT.0);
        let ways: [&[(Keys, usize)]; 6] = [
            &[],
            &[(Keys::A, 3), (Keys(0), 80)],
            &[(Keys::A, 3), (Keys(0), 80), (wind, 20)],
            &[(Keys::X, 3), (Keys(0), 160)],
            &[(Keys::X, 3), (Keys(0), 160), (Keys::A, 3), (Keys(0), 60)],
            &[(Keys::X, 3), (Keys(0), 160), (Keys::Y, 3), (Keys(0), 6), (Keys::Y, 3), (Keys(0), 6), (Keys::Y, 3)],
        ];
        for (n, way) in ways.iter().enumerate() {
            for key in [Keys::A, Keys::X, wind] {
                for later in (0..150).step_by(7) {
                    let (mut toy, mut d, mut now) = (Stage::<Album>::new(), Demo::new(), 1000);
                    d.state = if later % 2 == 0 { Playing::Yes } else { Playing::Paused };
                    run(&mut toy, &d, &mut now, 10, Keys(0));
                    way.iter().for_each(|&(k, n)| drop(run(&mut toy, &d, &mut now, n, k)));
                    run(&mut toy, &d, &mut now, 3, key);
                    run(&mut toy, &d, &mut now, later, if key == wind { wind } else { Keys(0) });
                    let mut takes = 0;
                    while !toy.back() {
                        let (_, out) = run(&mut toy, &d, &mut now, 1, Keys::B);
                        assert!(!out.iter().any(|i| matches!(i, Intent::Seek(_))), "{n} {key:?} {later}");
                        takes += 1;
                        assert!(takes < 65, "{n} {key:?} {later}");
                    }
                    let r = toy.rules().view();
                    let (at, home) = (disc_at(r, 0.0), disc_at(&Case::default(), 0.0));
                    let near = |p| (0..3).all(|k| (at.point(p)[k] - home.point(p)[k]).abs() < LOOSE + 0.01);
                    assert!(near([0.0; 3]) && near([6.0, 0.0, 0.0]) && near([0.0, 6.0, 0.0]), "{n} {key:?} {later}");
                }
            }
        }
    }
    /// Wherever a pen comes down, on the case, its lid, the stub or the bare mat, something is seen of it. Only the disc does not mind.
    #[test]
    fn every_place_answers_a_tap() {
        let d = Demo::new();
        for key in [Keys(0), Keys::A, Keys::X] {
            for (x, y) in (0..15 * 26).map(|n| (6.0 + 12.0 * (n % 26) as f32, 20.0 + 12.0 * (n / 26) as f32)) {
                let (mut toy, mut now) = (Stage::<Album>::new(), 1000);
                run(&mut toy, &d, &mut now, 10, Keys(0));
                run(&mut toy, &d, &mut now, 3, key);
                run(&mut toy, &d, &mut now, 150, Keys(0));
                let state = |t: &Stage<Album>| (t.rules().view().lid.a, t.rules().view().seat, t.rules().view().lift);
                let before = state(&toy);
                let mut answers = false;
                for k in 0..25 {
                    now += 17;
                    let m = Moment { model: &d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                    let touch = (k < 6).then_some((x, y));
                    toy.step(&m, &Input { now, dt: 17, touch, ..Input::default() }, &mut Vec::new());
                    answers |= toy.stirs() || state(&toy) != before;
                }
                let (px, py) = toy.thing.place(toy.rules(), (x, y));
                assert!(answers || key != Keys(0) && px * px + py * py < 36.0, "{key:?} {x} {y}");
            }
        }
    }
    #[test]
    fn the_upper_eye_keeps_both_corners_of_the_opening_lid() {
        let album = Album::default();
        let mut cd = Cd::new();
        cd.keys(ft_toys::A);
        for _ in 0..90 {
            cd.step(&ft_toys::Tune::default());
            cd.keys(0);
            let eye = room::upper(&album.upper(&cd));
            let lid = eye.before(&lid_at(cd.view().lid.a));
            for y in [-HALF.1, HALF.1] {
                let (x, y, _) = eye.spot(&lid, [LONG, y, 0.]);
                assert!((0. ..400.).contains(&x) && (0. ..240.).contains(&y), "{} {x} {y}", cd.view().lid.a);
            }
        }
    }
    /// The disc clears the stub on the whole way out, back and over.
    #[test]
    fn the_disc_never_goes_through_the_cone() {
        let mut r = Case::default();
        r.seat = Seat::Out;
        for k in 0..=200 {
            (r.lift, r.flip) = (k as f32 / 200.0, 0.0);
            let t = stands(r.lift);
            // as long as the stub is on its way below the disc
            if (0.15..1.0).contains(&t) {
                let tip = stub_at(t).point([0.0, 0.0, 5.1])[2];
                assert!(high(&r, 1.0) > tip + 0.06, "{}: {} {tip}", r.lift, high(&r, 1.0));
            }
            (r.flip, r.lift) = (PI * r.lift, 1.0);
            // seen from its side: the rim of the hole beside the cone, or all of the disc above it
            let (s, c) = sin_cos(r.flip);
            assert!(c.abs() > 0.9 || high(&r, 1.0) - 6.0 * s.abs() > POINT + 5.1 - 2.2, "{}", r.flip);
        }
    }
    fn pen(toy: &mut Stage<Album>, d: &Demo, now: &mut u64, way: &[(f32, f32)]) {
        for touch in way.iter().map(|p| Some(*p)).chain([None]) {
            *now += 17;
            let m = Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
            toy.step(&m, &Input { now: *now, dt: 17, touch, ..Input::default() }, &mut Vec::new());
        }
    }
    /// Drawn over its cover the shut case turns and stays shut, tapped it opens, and pulled at its edge too.
    #[test]
    fn a_shut_case_turns_and_opens() {
        let (mut toy, d, mut now) = (Stage::<Album>::new(), Demo::new(), 1000);
        run(&mut toy, &d, &mut now, 10, Keys(0));
        let way = |from: f32, by: f32| -> Vec<(f32, f32)> { (0..12).map(|k| (from + by * k as f32, 110.0)).collect() };
        pen(&mut toy, &d, &mut now, &way(100.0, 6.0));
        assert_eq!(toy.rules().view().lid.a, 0.0);
        assert!(toy.is_turned());
        run(&mut toy, &d, &mut now, 300, Keys(0));
        pen(&mut toy, &d, &mut now, &[(4.0, 4.0); 3]);
        run(&mut toy, &d, &mut now, 200, Keys(0));
        assert!(!toy.is_turned(), "a tap on the mat lays it down");
        pen(&mut toy, &d, &mut now, &way(262.0, -6.0));
        assert!(toy.rules().view().lid.a > 20.0 && !toy.is_turned());
        run(&mut toy, &d, &mut now, 200, Keys(0));
        for _ in 0..2 {
            if toy.rules().view().lid.a > 0.0 {
                run(&mut toy, &d, &mut now, 3, Keys::A);
                run(&mut toy, &d, &mut now, 200, Keys(0));
            }
        }
        assert_eq!(toy.rules().view().lid.a, 0.0);
        pen(&mut toy, &d, &mut now, &[(100.0, 110.0); 3]);
        run(&mut toy, &d, &mut now, 200, Keys(0));
        assert!(toy.rules().view().lid.a > 100.0);
    }
    /// The songs that were read before this one count for the place on the disc.
    #[test]
    fn the_back_lists_the_album_and_the_pickup_knows_how_far_it_is() {
        let mut d = Demo::new();
        let mut t = Type::new();
        t.add(Font::Small, include_bytes!("../../../../assets/fonts/small.ftf").to_vec()).unwrap();
        d.at = 2;
        let now = d.now().id;
        let mut a = Album { album: d.now().album, ..Album::default() };
        a.list(&Moment { model: &d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 }, &t);
        assert!((2..=SONGS).contains(&a.back.len()));
        assert_eq!(a.back.iter().filter(|r| r.2).count(), 1);
        let shelf = Shelf::Album(a.album.unwrap());
        let at = d.find(shelf, Kind::Song(now)).unwrap();
        assert_eq!(a.before, (0..at).map(|i| d.row(shelf, i).unwrap().ms).sum::<u32>());
        // a song that belongs to no album is a single, and another one with the same number is another single
        for (name, ms) in [("Demo", 0), ("Demo", 61_000), ("Live", 61_000)] {
            let s = &mut d.songs[now as usize];
            (s.album, s.name, s.ms) = (u32::MAX, name.into(), ms);
            a.album = d.now().album;
            a.list(&Moment { model: &d, dt: 0.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 }, &t);
            let time = if ms > 0 { "1:01" } else { "" };
            assert_eq!(a.back, [(format!("1 {name}"), time.into(), true)]);
        }
        let [first, late, last] = [0, 40 * 60_000, u32::MAX].map(cd::radius);
        assert!((first - 2.5).abs() < 0.01 && late > 4.0 && late < last && last < 5.9, "{first} {late} {last}");
    }
}
