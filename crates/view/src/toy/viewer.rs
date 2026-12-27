// SPDX-License-Identifier: MIT
//! The stereo viewer and its picture discs. Rules and movement: `crates/toys/src/viewer.rs`. Shapes and colours: art/viewer.
//! The covers of the queue are the pictures on the discs. On the table one sees them small in the lenses; held to the eye the upper
//! screen is what one sees inside: a theatre of cut card with the cover as a hoarding in it, or a photograph, for each eye the
//! picture that its lens took. The lower one stays with the hand.
use super::{
    asks::{self, Asked},
    camera::film,
    room::{self, Hold, Ink, Spring, METAL, PANE, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::Solid,
    Toy,
};
use crate::{
    art::{viewer as art, viewer_snd as snd},
    model::{Cover, Kind, Shelf},
    scene::Moment,
    words::Words,
    Intent,
};
use alloc::{boxed::Box, vec::Vec};
use ft_draw::{mat::sin_cos, Blend, Fill, Font, Look, Mat, Rect, Rgba, Tex, Upload};
use ft_text::{turn, wrap};
use ft_toys::{
    body::Motion,
    viewer::{Part, Reel, Viewer, FRAMES, FREE, PITCH},
    Event, Sound,
};

mod eyes;

/// Measures in cm, as in art/viewer/make.py
const EYE: f32 = 3.15;
const TOP: f32 = 1.2;
const IMAGE: f32 = 1.50;
const CARD: f32 = 0.04;
/// The window for the title: its middle, half its width and its height
const CAPTION: (f32, f32, f32) = (1.69, 1.70, 0.60);
/// The titles go by as if they stood so far from the middle of the disc
const TITLES: f32 = 3.34;
const PIVOT: (f32, f32, f32) = (3.0, 0.2, 0.15);
/// The lever: up and down from the middle
const SWING: f32 = 0.156;
const CM: f32 = 21.0;
const SHADE_RIM: (f32, f32) = (5.17, 2.55);
/// How high a picture is in the lens, and in the theatre, with the dark film between it and the next
const FILM: [f32; 2] = [1.8, 15.6];
/// A disc that is lifted takes its picture away; when it is so high, its lower edge passes the lenses and lets the light in.
const EDGE: (f32, f32) = (2.2, 4.2);
/// Half as high as the pane in the lens
const PANE_HALF: f32 = 1.04;
/// From here on the eye is inside
const INSIDE: f32 = 0.66;
/// As the cups start to shade the eye the mat drops out of sight.
const SHADE: f32 = 0.24;
/// The eye is so far from the window of the theatre
const FAR: f32 = 24.0;
/// Thick plastic that stands high above the mat, which throws light on its walls
const BODY: Look =
    Look { around: [0.47, 0.47, 0.44], key_rgb: [0.60, 0.56, 0.49], shine: 0.36, mirror: 0.65, ..PLASTIC };
/// Where the hoarding stands in the theatre: how high, how far behind the window
const BOARD: (f32, f32) = (0.42, -7.0);
/// The window on the screen
const WINDOW: Rect = Rect::new(70.0, 12.0, 260.0, 216.0);
/// What shines through the film, on the table and against the light
const LIT: Look =
    Look { around: [0.80; 3], key_rgb: [0.16; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };

/// Colours of the light and the card: sky, sun and clouds, far hills, meadow, everything that is printed
struct Mood {
    sky: Rgba,
    sun: Rgba,
    cloud: Rgba,
    hills: Rgba,
    meadow: Rgba,
    print: Rgba,
}
const MOODS: [Mood; 3] = [
    Mood {
        sky: Rgba::hex(0x94C4D6),
        sun: Rgba::hex(0xF6D77A),
        cloud: Rgba::hex(0xF6F4EC),
        hills: Rgba::hex(0x5C8A68),
        meadow: Rgba::hex(0x8DA85A),
        print: Rgba::WHITE,
    },
    Mood {
        sky: Rgba::hex(0xF0B076),
        sun: Rgba::hex(0xDE5A40),
        cloud: Rgba::hex(0xF8D8B4),
        hills: Rgba::hex(0xAC6254),
        meadow: Rgba::hex(0x7A5A4E),
        print: Rgba::hex(0xFFE6CC),
    },
    Mood {
        sky: Rgba::hex(0x3E4A7C),
        sun: Rgba::hex(0xF2ECCB),
        cloud: Rgba::hex(0x5E6A9C),
        hills: Rgba::hex(0x303E5C),
        meadow: Rgba::hex(0x3C5A5A),
        print: Rgba::hex(0xB4BEE0),
    },
];

/// What only the eye sees
#[derive(Default)]
pub struct Scope {
    /// Albums whose covers are on the discs, seven on each; empty: there is no music
    albums: Vec<u32>,
    /// How many albums there were when they were chosen, and the row of the queue that the first disc begins with
    chosen: Option<u32>,
    first: u32,
    /// The last prints of the camera make a disc of their own, the last one; from `PRINT` on in `albums`
    prints: Vec<film::Last>,
    asked: Option<Asked<Option<Vec<film::Last>>>>,
    /// So many of their pictures are there.
    there: usize,
    /// The one that is looked at, with depth, and what the card was asked for: the number of the photograph, steps since then
    seen: eyes::Seen,
    pair: Option<(usize, Asked<Option<eyes::Pair>>, u16)>,
    /// The print that is in the window, if it is one
    looks: Option<usize>,
    /// The whole thing gives way when the lever or the disc meets its end
    push: Spring,
    was: (bool, bool),
    /// A held button, pen or pad keeps the rules awake even after the last visible change.
    pose: Option<Pose>,
    still: bool,
}

#[derive(PartialEq)]
struct Pose {
    picture: u32,
    lever: f32,
    shift: f32,
    out: f32,
    eye: f32,
    pan: [f32; 2],
    prints: usize,
    depth: f32,
}

/// Such an album is a print of the camera.
const PRINT: u32 = 1 << 31;

/// The covers of the queue from the row `first` on, each once, then others until the disc is full
fn choose(m: &Moment, first: u32) -> Vec<u32> {
    /// Rows of the queue that are looked at, and pictures at most
    const ROWS: u32 = 200;
    const MOST: usize = 10 * FRAMES as usize;
    /// So many at least if there are enough albums: three discs
    const LEAST: usize = 3 * FRAMES as usize;
    let mut all: Vec<u32> = Vec::new();
    let mut add = |a: u32| {
        if all.len() < MOST && !all.contains(&a) {
            all.push(a);
        }
        all.len()
    };
    let (rows, mut from) = (m.model.rows(Shelf::Queue), None);
    for i in 0..rows.min(ROWS) {
        if let Some(Kind::Song(s)) = m.model.row(Shelf::Queue, (first + i) % rows).map(|r| r.kind) {
            if let Some(a) = m.model.find(Shelf::Albums, Kind::Song(s)) {
                from.get_or_insert(a);
                if add(a) == MOST {
                    return all;
                }
            }
        }
    }
    let albums = m.model.rows(Shelf::Albums);
    let from = from.unwrap_or(0);
    for i in 0..albums.min(ROWS) {
        let n = add((from + i) % albums);
        if n >= LEAST && n % FRAMES as usize == 0 {
            break;
        }
    }
    // a small library is on it more than once
    let n = all.len();
    if n > 0 {
        let full = n.next_multiple_of(FRAMES as usize);
        all.extend_from_within(..(full - n).min(n));
        while all.len() < full {
            all.push(all[all.len() - n]);
        }
    }
    all
}
fn mixed(c: [Rgba; 2], t: f32) -> Rgba {
    let [Rgba(a), Rgba(b)] = c;
    Rgba([0, 1, 2, 3].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8))
}
/// A plain colour for an album without a cover, and how to write on it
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
/// The hoarding has two lamps: a cover keeps its colours in the evening too
fn lit(m: &Mood) -> Rgba {
    mixed([m.print, Rgba::WHITE], 0.65)
}
/// Where the lower edge of a lifted disc is in the window: -1 at its foot, 1 at its head
fn passed(up: f32) -> f32 {
    (up - EDGE.0) / (EDGE.1 - EDGE.0) * 2.0 - 1.0
}
fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Scope {
    fn album(&self, frame: u32) -> Option<u32> {
        self.albums.get(frame as usize).copied().filter(|a| a & PRINT == 0)
    }
    /// The number of the print that is there instead of a cover
    fn print(&self, frame: u32) -> Option<usize> {
        self.albums.get(frame as usize).filter(|a| *a & PRINT != 0).map(|a| (a & !PRINT) as usize)
    }
    /// The photograph is there for both eyes: how much of it is seen already
    fn deep(&self, frame: u32) -> Option<f32> {
        let i = self.print(frame)?;
        (self.seen.photo == Some(i) && self.seen.there > 0.0).then_some(self.seen.there)
    }
    /// A photograph fills the window. Both eyes are drawn from one list: each picture is moved so far aside that the other eye finds
    /// it outside of the window.
    fn photograph(&self, frame: u32, e: &mut Easel, [x, y]: [f32; 2]) {
        const SIDE: f32 = 150.0;
        const FLAT: f32 = 0.16;
        // all of its height, and of its width what the window has room for
        let k = WINDOW.h / eyes::HIGH as f32;
        let (w, h) = (WINDOW.w / k, eyes::HIGH as f32);
        let most = (eyes::WIDE as f32 - w) / 2.0;
        let mut put = |tex: Tex, from: Rect, side: f32, z: f32, c: Rgba| {
            let at = WINDOW.moved(side, y);
            let four = |r: Rect| [(r.x, r.y), (r.x + r.w, r.y), (r.x, r.y + r.h), (r.x + r.w, r.y + r.h)];
            e.l.quad(tex, Blend::Alpha, four(at), four(from), [c; 4], [z; 4]);
        };
        let Some(i) = self.print(frame) else { return };
        let there = self.deep(frame).unwrap_or(0.0);
        let depth = e.m.depth;
        if there < 1.0 {
            let s = film::SIDE as f32 / eyes::WIDE as f32;
            let from = Rect::new((most + x * most) * s, 0.0, w * s, film::SIDE as f32);
            let tex = if i < self.there { Tex::page(i as u16) } else { Tex::NONE };
            put(tex, from, 0.0, 0.0, if i < self.there { Rgba::WHITE } else { Rgba::hex(0x8A8478) });
        }
        if there > 0.0 {
            // the nearest things stand in the window, all others behind it
            let by = (self.seen.near / 2.0).clamp(-most * 0.8, most * 0.8);
            let left = x * (most - by.abs());
            let c = Rgba::WHITE.fade(there);
            let from = |eye: f32, by: f32| Rect::new(eye * eyes::WIDE as f32 + most + left + by, 0.0, w, h);
            if depth >= FLAT {
                put(eyes::PAGE, from(0.0, -by), SIDE, 2.0 * SIDE / depth, c);
                put(eyes::PAGE, from(1.0, by), -SIDE, 2.0 * SIDE / depth, c);
            } else {
                put(eyes::PAGE, from(0.0, -by), 0.0, 0.0, c);
            }
        }
    }
    /// A cover of 1 cm at `at`, or its colour
    fn picture(&self, e: &mut Easel, frame: u32, at: &Mat, tint: Rgba) {
        if let Some(i) = self.print(frame) {
            // it is wider than high
            let at = *at * Mat::scale(1.0, 8.0 / 11.0, 1.0);
            return match i < self.there {
                true => e.l.mesh(art::PICTURE, 0, Tex::page(i as u16), &at, tint),
                false => e.l.mesh(art::BLANK, 0, art::ATLAS, &at, tint),
            };
        }
        let cover = self.album(frame).and_then(|a| e.m.model.album(a)).map_or(Cover::Coming(None), |a| a.cover);
        match cover {
            Cover::Here(tex) => e.l.mesh(art::PICTURE, 0, tex, at, tint),
            c => {
                let Rgba(p) = plain(c);
                let c = Rgba([0, 1, 2, 3].map(|i| (p[i] as u32 * tint.0[i] as u32 / 255) as u8));
                e.l.mesh(art::BLANK, 0, art::ATLAS, at, c);
            }
        }
    }
    fn shadows(&self, r: &Reel, e: &mut Easel, at: &Mat, high: f32) {
        // the eye that comes near sees no mat: nothing is painted where only the case will be
        let seen = if e.lower { 1.0 } else { 1.0 - 8.0 * r.eye };
        if seen <= 0.0 {
            return;
        }
        e.shadow(&art::SHADE, (7.00, 5.85), at, Self::MAT + 0.002, high, seen * 0.62 / (1.0 + 0.4 * high));
        let up = Mat::moved(0.0, r.out * FREE, 0.0);
        // in the slot only its upper edge throws a shadow
        let (shade, half, y) =
            if r.out > 0.0 { (&art::SHADE_DISC, (4.30, 4.30), 0.0) } else { (&art::SHADE_RIM, SHADE_RIM, 3.0) };
        e.shadow(shade, half, &(*at * up * Mat::moved(0.0, y, 2.6)), Self::MAT + 0.002, 2.6, seen * 0.42);
    }
    fn draw_disc(&self, r: &Reel, e: &mut Easel, at: &Mat) {
        let up = r.out * FREE;
        let centre = *at * Mat::moved(0.0, up, 0.0);
        // A 4.45 cm disc beyond the top of the screen. Stereo changes only x.
        if up > 0.0 && e.mat {
            let [_, y, z] = e.eye.before(&centre).point([0.; 3]);
            if y + z * (120.0 / e.eye.zoom()) > 4.6 {
                return;
            }
        }
        let angle = r.angle();
        let disc = centre * Mat::turn_z(angle);
        e.look(PLASTIC);
        e.mesh(art::DISC, art::DISC_ATLAS, &disc);
        for k in 0..FRAMES {
            let y = sin_cos(k as f32 * PITCH + angle).0 * EYE;
            for side in [-1.0, 1.0] {
                // what is in the slot is not seen
                if side * y + up > 1.9 {
                    let on = disc * Mat::turn_z(k as f32 * PITCH) * Mat::moved(side * EYE, 0.0, CARD + 0.006);
                    self.picture(e, r.disc * FRAMES + k, &(on * Mat::scale(1.04, 1.04, 1.0)), Rgba::hex(0xE4E0DA));
                }
            }
        }
    }
    /// What the two lenses show
    fn draw_lenses(&self, r: &Reel, e: &mut Easel, at: &Mat) {
        e.look(LIT);
        let (shift, up) = (r.shift(), r.out * FREE);
        // half of the way the old picture leaves, dimmed by the film, then the next one comes from the other side
        let by = if shift.abs() > 0.5 { shift.signum() } else { 0.0 };
        let k = (r.frame as i32 + by as i32).rem_euclid(FRAMES as i32) as u32;
        let (away, mood) = (by - shift, k as usize % 3);
        const DARK: Rgba = Rgba::hex(0x161418);
        for side in [-1.0, 1.0] {
            let lens = *at * Mat::moved(side * EYE, 0.0, IMAGE - 0.02);
            if up < 0.95 {
                let dim = |c: Rgba| mixed([c, DARK], (away.abs() * 1.9 + up * 1.1).min(1.0));
                let on = lens * Mat::moved(0.0, (side * away * FILM[0] + up).clamp(-0.95, 0.95), 0.0);
                let frame = r.disc * FRAMES + k;
                if self.print(frame).is_some() {
                    // a photograph fills the lens, and each eye has its own as soon as they are there
                    let half = if side < 0.0 { art::PICTURE_L } else { art::PICTURE_R };
                    match self.deep(frame) {
                        Some(1.0) => {
                            e.l.mesh(half, 0, eyes::PAGE, &(on * Mat::scale(2.3, 2.56, 1.0)), dim(Rgba::WHITE))
                        }
                        _ => self.picture(e, frame, &(on * Mat::scale(3.0, 3.52, 1.0)), dim(Rgba::WHITE)),
                    }
                    continue;
                }
                e.l.mesh([art::VIEW0, art::VIEW1, art::VIEW2][mood], 0, art::ATLAS, &on, dim(Rgba::WHITE));
                // the hoarding stands before the hills: the right eye sees it further to the left
                let board = on * Mat::moved(-0.045 * side, 0.08, 0.02) * Mat::scale(1.50, 1.50, 1.0);
                self.picture(e, frame, &board, dim(lit(&MOODS[mood])));
            } else if up > EDGE.0 {
                e.mesh(art::MILK, art::ATLAS, &lens);
                let edge = PANE_HALF * passed(up);
                if edge < PANE_HALF {
                    let high = PANE_HALF + 0.03 - edge;
                    let card = Mat::moved(0.0, edge + high / 2.0, 0.01) * Mat::scale(2.2, high, 1.0);
                    e.l.mesh(art::BLANK, 0, art::ATLAS, &(lens * card), DARK);
                }
            }
        }
        // the titles are printed on the disc
        let (middle, _, high) = CAPTION;
        if up < high {
            let top = middle + high / 2.0;
            let paper =
                Mat::moved(0.0, top, IMAGE + 0.10) * Mat::scale(1.0, 1.0 - up / high, 1.0) * Mat::moved(0.0, -top, 0.0);
            e.l.mesh(art::TITLE, 0, art::ATLAS, &(*at * paper), Rgba::hex(0xF4ECD6));
            let ways: &[f32] = if shift == 0.0 { &[0.0] } else { &[0.0, shift.signum()] };
            for &by in ways.iter().filter(|_| up < 0.4) {
                let k = (r.frame as i32 + by as i32).rem_euclid(FRAMES as i32) as u32;
                self.title(e, r.disc * FRAMES + k, shift - by, &(*at * Mat::moved(0.0, up, 0.0)));
            }
        }
    }
    /// The title of a picture that is `off` pictures from its place, as much of it as stands in the window
    fn title(&self, e: &mut Easel, frame: u32, off: f32, at: &Mat) {
        let model = e.m.model;
        let name = match self.print(frame).and_then(|i| self.prints.get(i)) {
            Some(p) => &p.date,
            None => self.album(frame).and_then(|a| model.album(a)).map_or("", |a| a.name),
        };
        let (middle, half, high) = CAPTION;
        let t = &*e.t;
        // most letters fit the window as they are; higher ones are written smaller, and in the middle of it
        let most = libm::floorf(high * CM);
        let (top, foot) = match t.high(Font::Small, name) {
            (a, b) if a >= 0 && b as f32 <= most => (0.0, most),
            (a, b) => (a as f32, b as f32),
        };
        let size = (most / (foot - top).max(1.0)).min(1.0);
        let room = (half - 0.08) * CM / size;
        let (n, cut) = wrap::fit(name, &|c| t.letter(Font::Small, c), (2.0 * room) as i32);
        let mut s = alloc::string::String::from(name[..n].trim_end());
        if cut {
            s.push('…');
        }
        // letters far beyond the window would come up in the lenses
        let (slid, most) = (sin_cos(off * PITCH).0 * TITLES * CM / size, room + 9.0);
        // a line that is written from the right begins there
        let left = turn::needed(&s) && turn::from_right(&s);
        let mut x = (t.width(Font::Small, &s) / 2) as f32 * if left { 1.0 } else { -1.0 };
        let (mut seen, mut begin) = (s.len()..0, 0.0);
        for (i, c) in s.char_indices() {
            let step = t.letter(Font::Small, c) as f32;
            let next = if left { x - step } else { x + step };
            let from = x.min(next);
            if from + slid > -most && from + step + slid < most {
                if left || seen.start > i {
                    begin = from;
                }
                seen = seen.start.min(i)..i + c.len_utf8();
            }
            x = next;
        }
        let Some(s) = s.get(seen) else { return };
        let ink = Ink { font: Font::Small, color: Rgba::hex(0x3A3440), size, cm: CM, face: IMAGE + 0.11, seed: 0.0 };
        let on = *at * Mat::moved(0.0, middle - TITLES, 0.0) * Mat::turn_z(-off * PITCH);
        let below = (18.0 - (top + foot) / 2.0) * size;
        e.write(&ink, &on, s, begin * size, libm::floorf(TITLES * CM - below));
    }
    fn case(e: &mut Easel, at: &Mat) {
        // Transform the midpoint between the eyes back into the case. Both eyes must fit a box in case_parts.
        let m = e.eye.before(at).0;
        let [x, y, z] = [0, 1, 2].map(|i| -(m[0][3] * m[0][i] + m[1][3] * m[1][i] + m[2][3] * m[2][i]));
        let margin = e.eye.cam.eyes.abs() * 0.5 + 0.01;
        let inside = |v: f32, lo: f32, hi: f32| v >= lo + margin && v <= hi - margin;
        let hand = inside(x, -0.5, 1.5) && inside(y, -2., 0.) && inside(z, 37., 40.);
        let eye = inside(x, -8.5, 2.5) && inside(y, -25., -14.) && inside(z, 25., 33.);
        e.mesh(art::BODY, art::ATLAS, at);
        if !eye {
            e.mesh(art::GRIP, art::ATLAS, at);
        }
        if !hand {
            e.mesh(art::SIDE, art::ATLAS, at);
        }
        if !hand && !eye {
            e.mesh(art::BACK, art::ATLAS, at);
        }
    }
    fn draw_viewer(&self, r: &Reel, e: &mut Easel) {
        let high = 0.5 * eased(r.eye) * e.lower as u8 as f32;
        let at = Mat::moved(0.0, 0.05 * e.stir - self.push.at, high) * Mat::turn_z(-0.05 * self.push.at);
        // Inside the front moulding, in front of the slot. Check all four edges at full stereo separation.
        let close = !e.lower && r.eye > 0.2 && {
            let on = e.eye.before(&at);
            [-1., 1.].into_iter().all(|side| {
                [-3.8, 2.36].into_iter().all(|end| {
                    let (x, y, gap) = e.eye.spot(&on, [side * 4.65, end, 1.15]);
                    side * (x - 200.) > 201. + gap.abs() * 0.5 && (if end > 0. { y < -1. } else { y > 241. })
                })
            })
        };
        // a corner of the mat at most is left for a moment: its colour is enough
        if close || !e.lower && r.eye > SHADE {
            e.l.clear(room::GROUND);
            e.l.camera(e.eye.cam);
        } else {
            self.shadows(r, e, &at, high);
        }
        self.draw_lenses(r, e, &at);
        e.look(BODY);
        Self::case(e, &at);
        if !close {
            let stir = 0.10 * e.stir;
            let lever = Mat::moved(PIVOT.0, PIVOT.1, PIVOT.2) * Mat::turn_z(SWING * (1.0 - 2.0 * r.lever - stir));
            let lever = at * lever;
            e.mesh(art::KNOB, art::ATLAS, &lever);
            e.look(METAL);
            e.mesh(art::LEVER, art::ATLAS, &lever);
            // The case hides nearly the entire disc. Let its depth reject the part in the slot.
            self.draw_disc(r, e, &at);
        }
        e.look(PANE);
        e.glass(art::GLASS, art::PANE, &at);
    }
    /// The eye is at the lenses.
    fn draw_theatre(&self, r: &Reel, e: &mut Easel) {
        // how far the console leans is in the eye that was given
        let lean = e.eye.cam.view.direction([0.0, 0.0, 1.0]);
        e.eye = room::upper(&Hold { at: [0.0, 0.0, -FAR], turn: 0.0, tip: 0.0, side: 0.0, glass: FAR, eyes: 0.72 });
        e.l.camera(e.eye.cam);
        e.look(LIT);
        // nothing hides a photograph, which is flat on the screen: its window comes after it, all others before what is in them
        let photograph = self.looks.is_some();
        if !photograph {
            e.mesh(art::WINDOW, art::THEATRE_ATLAS, &Mat::ONE);
        }
        e.l.clip(Some(WINDOW));
        self.draw_inside(r, e, lean);
        e.l.clip(None);
        if photograph {
            e.mesh(art::WINDOW, art::THEATRE_ATLAS, &Mat::ONE);
        }
    }
    /// What is behind the window
    fn draw_inside(&self, r: &Reel, e: &mut Easel, lean: [f32; 3]) {
        // the film runs down through the window, dark between two pictures; a disc that is lifted takes its picture up and away
        let (shift, up) = (r.shift(), r.out * FREE);
        let by = if shift.abs() > 0.5 { shift.signum() } else { 0.0 };
        let k = (r.frame as i32 + by as i32).rem_euclid(FRAMES as i32) as u32;
        let run = ((by - shift) * FILM[1] + up * 3.6).clamp(-7.9, 7.9);
        if run != 0.0 && up < EDGE.1 {
            let film = Mat::moved(0.0, run - 8.8 * run.signum(), -0.3);
            e.mesh(art::FILM, art::THEATRE_ATLAS, &film);
        }
        // below the edge of the disc there is only the milky pane
        if up > EDGE.0 {
            let pane = Mat::moved(0.0, 4.2 * passed(up).min(1.0), -0.2);
            e.mesh(art::LIGHT, art::THEATRE_ATLAS, &pane);
        }
        if run.abs() >= 7.9 {
            return;
        }
        let frame = r.disc * FRAMES + k;
        if self.print(frame).is_some() {
            let aside = (0.6 * r.pan[0] - 3.0 * lean[0]).clamp(-1.0, 1.0);
            return self.photograph(frame, e, [aside, -run * e.eye.zoom() / FAR]);
        }
        let place = Mat::moved(0.0, run, 0.0);
        let turned = Mat::turn_y(lean[0] - 0.17 * r.pan[0]) * Mat::turn_x(0.13 * r.pan[1] - lean[1]);
        let scene = place * turned;
        self.draw_scene(frame, e, &scene);
        // nothing hides writing, but the edge of the film never comes so near to the middle of the hoarding
        self.bill(frame, e, &(scene * Mat::moved(0.0, BOARD.0, BOARD.1)));
    }
    fn draw_scene(&self, frame: u32, e: &mut Easel, at: &Mat) {
        // no two pictures of a disc are set up alike
        let k = frame % FRAMES;
        let mood = &MOODS[k as usize % 3];
        let other = if k % 2 == 0 { 1.0 } else { -1.0 };
        let sheet = *at * Mat::moved(0.0, BOARD.0, BOARD.1 + 0.004) * Mat::scale(6.0, 6.0, 1.0);
        self.picture(e, frame, &sheet, lit(mood));
        let mut put = |mesh: Tex, c: Rgba, x: f32, y: f32, z: f32, size: f32| {
            let on = *at * Mat::moved(x, y, z) * Mat::scale(size, size, 1.0);
            e.l.mesh(mesh, 0, art::THEATRE_ATLAS, &on, c);
        };
        let things = [
            (art::BUS, -2.5, -2.75, 1.0),
            (art::TREE, 3.7, -1.75, 1.15),
            (art::HOME, 2.9, -2.2, 1.0),
            (art::TREE, -3.8, -2.0, 1.0),
        ];
        let (a, b) = [(0, 1), (3, 2), (1, 0), (2, 3), (0, 1), (1, 3), (0, 2)][k as usize];
        let below = [art::ON_BUS, art::ON_TREE_B, art::ON_TREE, art::ON_HOME, art::ON_BUS, art::ON_TREE_C, art::ON_BUS];
        // Opaque cutouts first. Paint the scenery and translucent shadows from the back, including their edges.
        let dark = Rgba([16, 20, 40, 52]);
        let (mesh, x, y, size) = things[a];
        put(mesh, mood.print, x * other, y, -2.0, size);
        let (mesh, x, y, size) = things[b];
        let x = if (x > 0.0) == (things[a].1 > 0.0) { -x } else { x };
        put(mesh, mood.print, x * other * 1.12, y + 0.35, -5.0, size);
        put(art::HOARDING, mood.print, 0.0, BOARD.0, BOARD.1, 1.0);
        put(art::CLOUD, mood.cloud, 4.3 * other, 3.6, -14.0, 1.2);
        put(art::CLOUD, mixed([mood.cloud, mood.sky], 0.35), -5.0 * other, 2.0, -17.5, 1.0);
        put(art::SUN, mood.sun, -4.4 * other, 4.4, -19.5, 1.25);
        put(art::SKY, mood.sky, 0.0, 0.0, -22.0, 1.0);
        for (mesh, x, y, size) in [
            (art::CLOUD, 4.3 * other + 0.6, 3.1, 1.2),
            (art::CLOUD, -5.0 * other + 0.6, 1.5, 1.0),
            (art::HILLS, -2.0 * other + 0.7, -1.1, 1.0),
        ] {
            put(mesh, dark, x, y, -21.8, size);
        }
        let board = if other > 0.0 { art::BOARD_A } else { art::BOARD_B };
        put(art::HILLS, mood.hills, -2.0 * other, -1.6, -12.0, 1.0);
        put(board, dark, -2.0 * other, -1.6, -11.98, 1.0);
        put(art::MEADOW, mood.meadow, 1.6 * other, -3.15, -3.0, 1.0);
        put(below[k as usize], dark, 1.6 * other, -3.15, -2.98, 1.0);
    }
    /// An album without a cover: its name is written on the hoarding.
    fn bill(&self, frame: u32, e: &mut Easel, at: &Mat) {
        let model = e.m.model;
        let print = self.print(frame).and_then(|i| self.prints.get(i));
        let name = match (print, self.album(frame).and_then(|a| model.album(a))) {
            (Some(p), _) => &p.name,
            (_, Some(a)) if !matches!(a.cover, Cover::Here(_)) => a.name,
            _ => return,
        };
        let (lines, mut size) = room::lines(e.t, name, 116.0);
        if let [one] = &lines[..] {
            size = (116.0 / e.t.width(Font::Pen, one).max(1) as f32).min(2.2);
        }
        let mut ink = Ink { font: Font::Pen, color: Rgba::hex(0xFAF2E2), size, cm: 23.0, face: 0.01, seed: 0.4 };
        let step = 24.0 * size;
        for (i, s) in lines.iter().enumerate() {
            let wide = e.t.width(Font::Pen, s) as f32 * size;
            let foot = step * ((lines.len() - 1) as f32 / 2.0 - i as f32) - 6.0 * size;
            e.write(&ink, at, s, -wide / 2.0, foot);
            ink.seed += 1.1;
        }
    }
}

impl Thing for Scope {
    type Rules = Viewer;
    const NUMBER: u8 = super::VIEWER;
    const GROUP: u16 = crate::art::VIEWER;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = (152.0, 101.0);
    const FACE: f32 = TOP;
    const MAT: f32 = -2.85;
    const LONG: u64 = 145;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr("렌즈를 톡 하면 안을 들여다본다", "Tap a lens to look inside"),
            w.tr("위로 나온 디스크를 뽑으면 다음 것이 꽂힌다", "Pull the disc out at the top: the next one goes in"),
            w.tr(
                "마지막 디스크에는 일회용 카메라로 찍은 사진이 있다",
                "The last disc has the photos from the disposable camera",
            ),
        ]
        .into()
    }
    /// Not while it is at the eye, or a disc in the air
    fn solid(&self, r: &Viewer) -> Option<Solid> {
        let v = r.view();
        let lies = !v.near && v.eye == 0.0 && v.out == 0.0;
        lies.then_some(Solid { middle: [0.4, -0.1, -0.75], half: [6.4, 4.2, 2.1] })
    }
    fn only_tapped(&self, _r: &Viewer, (x, y): (f32, f32)) -> bool {
        Part::at(x, y) == Part::Eyepiece
    }
    fn swung(&mut self, r: &mut Viewer, by: &Motion) {
        r.turning(by.rotation[2][2] < 0.999 || by.rotation[0][0] < 0.999 || by.at.iter().any(|v| v.abs() > 0.05));
        // the disc is loose in its slot
        r.shake((by.jolt - 4.0) * 0.08);
    }
    fn upper(&self, r: &Viewer) -> Hold {
        if r.view().eye >= INSIDE {
            // the theatre has an eye of its own (`draw_theatre`); the mat is out of sight
            return Hold { at: [0.0, 300.0, -80.0], turn: 0.0, tip: 0.0, side: 0.0, glass: FAR, eyes: 0.0 };
        }
        let rest = Hold { at: [-0.35, 0.75, -35.0], turn: 0.17, tip: -0.58, side: 0.0, glass: 33.6, eyes: 2.4 };
        let close = Hold { at: [0.0, 0.0, -8.5], turn: 0.0, tip: 0.0, side: 0.0, glass: 7.5, eyes: 0.5 };
        rest.to(&close, eased(r.view().eye / INSIDE))
    }
    fn has(&self, r: &Viewer, (x, y): (f32, f32)) -> bool {
        r.view().part(x, y) != Part::Nothing
    }
    fn feed(&mut self, r: &mut Viewer, m: &Moment) {
        // the discs stay as they are when the song or the queue changes; a card that was read anew has other numbers for them
        let now = Some(m.model.rows(Shelf::Albums));
        let changed = now != self.chosen;
        if changed {
            if self.albums.is_empty() {
                self.first = m.model.find(Shelf::Queue, Kind::Song(m.model.now().id)).unwrap_or(0);
            }
            self.chosen = now;
            self.albums = choose(m, self.first);
        }
        // The worker already owns the pixels. Keep the chosen discs and append only the new one.
        let prints =
            self.asked.as_ref().and_then(Asked::take).flatten().filter(|p| !p.is_empty() || !self.prints.is_empty());
        if changed || prints.is_some() {
            if let Some(p) = prints {
                if !changed && !self.prints.is_empty() {
                    self.albums.truncate(self.albums.len().saturating_sub(FRAMES as usize));
                }
                self.prints = p;
            }
            if !self.prints.is_empty() {
                let n = self.prints.len() as u32;
                self.albums.extend((0..FRAMES).map(|i| PRINT | (i % n)));
            }
            self.pose = None;
            r.show(self.albums.len() as u32 / FRAMES);
        }
    }
    fn covers(&self, r: &Viewer, out: &mut Vec<u32>) {
        // the disc that is in, the picture before the eye first; then those that go in next
        let r = r.view();
        for disc in [0, 1, r.discs.max(1) - 1] {
            let disc = (r.disc + disc) % r.discs.max(1);
            for k in [0, 1, 6, 2, 5, 3, 4] {
                out.extend(self.album(disc * FRAMES + (r.frame + k) % FRAMES).filter(|a| !out.contains(a)));
            }
        }
    }
    fn orders(&mut self, _r: &mut Viewer, gone: bool, out: &mut Vec<Intent>) {
        if let Some((photo, asked, waits)) = &mut self.pair {
            *waits += 1;
            if let Some(p) = asked.take() {
                self.seen.give(*photo, p);
                self.pair = None;
            } else if self.looks != Some(*photo) || *waits > 900 {
                asked.stop();
                self.pair = None;
            }
        }
        if self.pair.is_none() && !gone && self.looks != self.seen.photo {
            if let Some((i, p)) = self.looks.and_then(|i| Some((i, self.prints.get(i)?))) {
                if !p.file.is_empty() && i < self.there {
                    let mut pair = eyes::pair(p.file.clone());
                    self.pair = Some((i, asks::read(out, move |card, _| pair(card)), 0));
                }
            }
        }
        if self.asked.is_none() && !gone {
            let mut disc = eyes::disc(FRAMES as usize);
            self.asked = Some(asks::read(out, move |card, _| disc(card).map(Some)));
        }
    }
    fn uploads(&mut self, _r: &Viewer, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            self.seen.gone(out);
            self.pair.take().iter().for_each(|p| p.1.stop());
            out.extend((0..self.there).map(|i| Upload { tex: Tex::page(i as u16), what: Fill::Drop }));
            (self.there, self.asked) = (0, None);
        } else if let Some(p) = self.prints.get_mut(self.there) {
            // one in every picture of the screen
            let (tex, side) = (Tex::page(self.there as u16), film::SIDE as u16);
            let tiles = core::mem::take(&mut p.dots);
            out.push(Upload { tex, what: Fill::Make { w: side, h: side, clear: false, smooth: true } });
            out.push(Upload { tex, what: Fill::Part { x: 0, y: 0, w: side, h: side, tiles } });
            self.there += 1;
        } else {
            self.seen.upload(out);
        }
    }
    fn step(&mut self, r: &Viewer) -> bool {
        let (s, before) = (r.view(), self.push);
        let now = (s.latched(), s.out > 0.0);
        if now.0 && !self.was.0 {
            self.push.v += 1.6;
        }
        if !now.1 && self.was.1 {
            self.push.v += 2.2;
        }
        self.was = now;
        self.looks = self.print(s.index());
        self.seen.step();
        self.push.step(0.0, 900.0, 34.0);
        let pose = Pose {
            picture: s.index(),
            lever: s.lever,
            shift: s.shift(),
            out: s.out,
            eye: s.eye,
            pan: s.pan,
            prints: self.there,
            depth: self.seen.there,
        };
        self.still = self.pose.as_ref() == Some(&pose) && before == self.push;
        self.pose = Some(pose);
        !self.still
    }
    fn unseen(&self) -> bool {
        self.still
    }
    fn takes_b(&self, r: &Viewer) -> bool {
        r.view().near
    }
    fn put_down(&mut self, r: &mut Viewer) {
        r.lower();
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        // shaken, or put down on the table: what is heard is seen too
        if e.sound == Sound::Knock {
            self.push.v += 2.0 * e.hard;
        }
        let (takes, loud, vary): (&[u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Tooth, _) => (&snd::CLAW, 0.45, 0.05),
            (Sound::Lever, _) => (&snd::LEVER, 0.5, 0.03),
            (Sound::Release, _) => (&snd::RETURN, 0.6, 0.03),
            (Sound::Step, _) => (&snd::DETENT, 0.5, 0.05),
            (Sound::Paper, _) => (&snd::SLIDE, 0.45, 0.06),
            (Sound::Bottom, _) => (&snd::DROP, 0.65, 0.04),
            (Sound::Tap, _) => (&snd::HAND, 0.5, 0.05),
            (Sound::Knock, 1) => (&snd::RATTLE, 0.45, 0.07),
            (Sound::Knock, _) => (&snd::DOWN, 0.7, 0.04),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn draw(&mut self, r: &Viewer, e: &mut Easel) {
        let r = r.view();
        let eye = if e.lower { 0.0 } else { r.eye };
        // The rims cover the eyes before the closest, most expensive view of both lenses.
        let dark = if eye < INSIDE { (eye - SHADE).max(0.) / 0.28 } else { (1. - eye) / (1. - INSIDE) };
        let alpha = (255.0 * (dark * 1.8).min(1.0)) as u8;
        // While the last fraction of a turn settles the mat has its own list.
        // It must disappear behind the cups just as it does in the ordinary view.
        if eye > SHADE {
            if let Some(g) = &mut e.ground {
                if g.turned.is_some() {
                    g.l.clear(room::GROUND);
                }
            }
        }
        if e.mat && (eye >= INSIDE || alpha == 255) {
            e.l.clear(room::GROUND);
        }
        if alpha < 255 {
            if eye < INSIDE {
                self.draw_viewer(r, e);
            } else {
                self.draw_theatre(r, e);
            }
        }
        if alpha > 0 {
            let c = Rgba([14, 11, 13, alpha]);
            e.l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), c, 0.0);
        }
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scope>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, model::Model, Input, Intent, Keys};
    use ft_draw::{List, Type};

    fn moment(d: &Demo) -> Moment<'_> {
        Moment { model: d, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 }
    }

    #[test]
    fn looking_in_while_the_viewer_turns() {
        let (d, mut t) = (Demo::new(), Type::new());
        let mut chip = ft_soft::Chip::new();
        for (id, paper) in [
            (Scope::GROUP, &include_bytes!("../../../../assets/viewer.ftg")[..]),
            (super::super::drawer::GROUP, &include_bytes!("../../../../assets/cassette.ftg")[..]),
        ] {
            chip.load(id, &ft_draw::Group::parse(paper.to_vec()).unwrap());
        }
        let mut worst = (0, 0, 0, 0);
        for travel in [0, 8, 15, 32, 50, 70, 120, 180] {
            for mode in 0..3 {
                let mut toy = Stage::<Scope>::new();
                let mut m = moment(&d);
                m.depth = 1.;
                for n in 0..100u64 {
                    let touch = if (2..12).contains(&n) {
                        Some((20. + travel as f32 * (n - 2) as f32 / 9., 156.))
                    } else {
                        None
                    };
                    let keys = if n == 12 { Keys::X } else { Keys(0) };
                    let tilt = [(0., 0.), (-1., 1.), (1., -1.)][mode];
                    m.tilt = tilt;
                    let i = Input { now: 1000 + 17 * n, dt: 17, keys, touch, tilt, ..Input::default() };
                    toy.step(&m, &i, &mut Vec::new());
                    if (0.2..=0.52).contains(&toy.rules().view().eye) {
                        let mut l = List::default();
                        toy.top(&m, &mut l, &mut t);
                        let cost = chip.count(&l).points;
                        worst = worst.max((cost, travel, mode, n));
                    }
                }
                assert!(toy.rules().view().eye == 1., "still turning after {travel}");
            }
        }
        assert!(worst.0 <= 288_000, "{worst:?}");
    }
    #[test]
    fn the_song_that_plays_comes_first_and_no_window_stays_empty() {
        let d = Demo::new();
        let all = choose(&moment(&d), 3);
        assert_eq!(all.first().copied(), d.now().album);
        assert!(all.len() >= 21 && all.len().is_multiple_of(FRAMES as usize));
        let first = &all[..FRAMES as usize];
        assert!(first.iter().enumerate().all(|(i, a)| !first[..i].contains(a)), "each once");
    }
    /// So many steps with these buttons
    fn play(toy: &mut dyn Toy, d: &Demo, keys: Keys, frames: u64) {
        for now in 0..frames {
            toy.step(&moment(d), &Input { now: 1000 + 17 * now, dt: 17, keys, ..Input::default() }, &mut Vec::new());
        }
    }
    fn wanted(toy: &dyn Toy, d: &Demo) -> Vec<u32> {
        let mut covers = Vec::new();
        toy.covers(d, &mut covers);
        covers
    }

    #[test]
    fn only_invisible_faces_are_left_out_of_the_two_usual_views() {
        let (d, mut toy, mut t) = (Demo::new(), make().unwrap(), Type::new());
        play(&mut *toy, &d, Keys(0), 2);
        let (mut top, mut lower, mut back) = (List::default(), List::default(), List::default());
        toy.top(&moment(&d), &mut top, &mut t);
        toy.bottom(&moment(&d), &mut lower, &mut t);
        let view = Mat::moved(0., 0., -35.) * Mat::turn_y(core::f32::consts::PI);
        toy.alone(&moment(&d), room::Eye::new(view, room::ZOOM[0], 400., 35., 1.), false, &mut back, &mut t);
        let pieces = |l: &List| {
            [art::BODY, art::SIDE, art::GRIP, art::BACK]
                .map(|part| l.cmds.iter().any(|c| matches!(c, ft_draw::Cmd::Mesh { mesh, .. } if *mesh == part)))
        };
        assert_eq!(pieces(&top), [true, true, false, false]);
        assert_eq!(pieces(&lower), [true, false, true, false]);
        assert_eq!(pieces(&back), [true; 4]);
    }

    #[test]
    fn the_mat_never_shows_through_the_sky_at_full_lean_and_pan() {
        let (d, mut toy, mut t) = (Demo::empty(), make().unwrap(), Type::new());
        let mut chip = ft_soft::Chip::new();
        let paper = include_bytes!("../../../../assets/viewer.ftg");
        chip.load(Scope::GROUP, &ft_draw::Group::parse(paper.to_vec()).unwrap());
        play(&mut *toy, &d, Keys(0), 2);
        play(&mut *toy, &d, Keys::X, 30);
        for (x, y) in [(1., 1.), (-1., -1.), (-1., 1.), (1., -1.)] {
            for n in 0..120 {
                let i = Input { now: 2000 + n * 17, dt: 17, tilt: (-x, y), pad: (x, y), depth: 1., ..Input::default() };
                toy.step(&moment(&d), &i, &mut Vec::new());
            }
            let mut top = List::default();
            toy.top(&moment(&d), &mut top, &mut t);
            assert!(top.cmds.iter().any(|c| matches!(c, ft_draw::Cmd::Mesh { mesh: art::SKY, .. })));
            for eye in [-1., 0., 1.] {
                let image = chip.draw(&top, 400, 240, eye);
                assert!(!image.rgb.chunks_exact(3).any(|p| p == &room::GROUND.0[..3]), "{x} {y} eye {eye}");
            }
        }
    }

    #[test]
    fn closed_cups_hide_the_whole_scene_then_both_eyes_share_one_theatre() {
        let (d, mut toy, mut letters) = (Demo::new(), make().unwrap(), Type::new());
        play(&mut *toy, &d, Keys(0), 2);
        let mut dark = 0;
        for frame in 0..30 {
            play(&mut *toy, &d, if frame == 0 { Keys::X } else { Keys(0) }, 1);
            let (mut top, mut lower) = (List::default(), List::default());
            toy.top(&moment(&d), &mut top, &mut letters);
            toy.bottom(&moment(&d), &mut lower, &mut letters);
            assert_eq!(lower.cameras.len(), 1);
            if top.cameras.is_empty() {
                dark += 1;
                assert_eq!(top.verts.len(), 6);
                assert!(top.verts.iter().all(|v| v.rgba == [14, 11, 13, 255]));
            } else if frame >= 25 {
                assert_eq!(top.cameras.len(), 1);
                assert_eq!((top.cameras[0].eyes, top.cameras[0].glass), (0.72, FAR));
                assert!(top.cmds.iter().any(|c| matches!(c, ft_draw::Cmd::Mesh { mesh: art::WINDOW, .. })));
            }
        }
        assert!(dark > 0);
    }

    /// Two photographs of the console on the card: the disc of the photographs shows each eye its own picture, and what is far
    /// away lies further to the right for the right one.
    #[test]
    fn each_eye_sees_the_picture_that_its_lens_took() {
        use crate::work::{Bench, Go};
        use ft_base::Files;
        let mut chip = ft_soft::Chip::new();
        let groups: [(u16, &[u8]); 2] = [
            (Scope::GROUP, include_bytes!("../../../../assets/viewer.ftg")),
            (crate::art::CASSETTE, include_bytes!("../../../../assets/cassette.ftg")),
        ];
        groups.into_iter().for_each(|(n, b)| chip.load(n, &ft_draw::Group::parse(b.to_vec()).unwrap()));
        let card = ft_base::files::Mem::new();
        ["/DCIM", "/DCIM/100NIN03"].iter().for_each(|d| card.make_dir(d).unwrap());
        let park = include_bytes!("../../../../art/viewer/card/DCIM/100NIN03/HNI_0002.MPO");
        card.write("/DCIM/100NIN03/HNI_0002.MPO", park).unwrap();
        card.write("/DCIM/100NIN03/HNI_0003.MPO", b"no picture").unwrap();
        let (d, mut toy, mut now, mut works) = (Demo::new(), make().unwrap(), 1000, Vec::new());
        let mut go = |toy: &mut Box<dyn Toy>, chip: &mut ft_soft::Chip, keys: Keys, n: usize| {
            for _ in 0..n {
                now += 17;
                let mut out = Vec::new();
                toy.step(&moment(&d), &Input { now, dt: 17, keys, ..Input::default() }, &mut out);
                works.extend(out.into_iter().filter_map(|i| if let Intent::Work(w) = i { Some(w) } else { None }));
                works.retain(|w| w.step(&Bench::new(&card, (true, true), Default::default(), 0, false)) != Go::Over);
                let mut news = Vec::new();
                toy.uploads(&mut news);
                news.iter().for_each(|u| chip.upload(u));
            }
        };
        go(&mut toy, &mut chip, Keys(0), 400);
        go(&mut toy, &mut chip, Keys::DOWN, 2);
        go(&mut toy, &mut chip, Keys(0), 120);
        go(&mut toy, &mut chip, Keys::X, 2);
        go(&mut toy, &mut chip, Keys(0), 400);
        // the middle of what is as red as the kite
        let mut red = |depth: f32, eye: f32| {
            let m = Moment { depth, ..moment(&d) };
            let (mut l, mut t) = (ft_draw::List::default(), ft_draw::Type::default());
            toy.top(&m, &mut l, &mut t);
            let image = chip.draw(&l, 400, 240, eye * depth);
            let at = (0..400 * 240).map(|i| (i % 400, i / 400));
            let kite = at.filter(|p| matches!(image.at(p.0, p.1), [180..=255, 0..=90, 0..=90, ..]));
            let (sum, n) = kite.fold((0, 0), |(s, n), p| (s + p.0, n + 1));
            assert!(n > 300, "{n} points of the kite");
            sum as f32 / n as f32
        };
        let (left, right) = (red(1.0, -1.0), red(1.0, 1.0));
        assert!((4.0..14.0).contains(&(right - left)), "{left} and {right}");
        assert!((red(0.5, 1.0) - right).abs() < 0.5);
        assert_eq!(red(0.0, 0.0), left);
    }
    #[test]
    fn a_steady_hand_sleeps_and_the_next_move_is_seen() {
        let (mut d, mut toy, mut now) = (Demo::new(), make().unwrap(), 1000);
        d.state = crate::model::Playing::Paused;
        let mut go = |keys, touch, pad, frames: usize| {
            let mut draws = 0;
            for _ in 0..frames {
                now += 17;
                let i = Input { now, dt: 17, keys, touch, pad, ..Input::default() };
                draws += toy.step(&moment(&d), &i, &mut Vec::new()) as usize;
            }
            draws
        };
        let (none, flat, pen) = (Keys(0), (0., 0.), Some((305., 100.)));
        go(none, None, flat, 90);
        assert!(go(Keys::A, None, flat, 90) > 5);
        assert_eq!(go(Keys::A, None, flat, 150), 0);
        assert!(go(none, None, flat, 90) > 0);
        // Below the knob, then on it. Only the second grip moves the lever.
        assert!(go(none, pen, flat, 60) > 0);
        assert_eq!(go(none, pen, flat, 180), 0);
        go(none, None, flat, 90);
        let knob = Some((305., 83.));
        assert!(go(none, knob, flat, 60) > 0);
        assert_eq!(go(none, knob, flat, 180), 0);
        assert!(go(none, None, flat, 90) > 0);
        assert!(go(Keys::X, None, flat, 30) >= 24);
        go(none, None, (1., -1.), 90);
        assert_eq!(go(none, None, (1., -1.), 90), 0);
        assert!(go(none, None, flat, 90) > 0);
    }

    #[test]
    fn a_late_disc_of_prints_moves_the_pixels_once_and_keeps_the_other_discs() {
        use crate::work::{Bench, Go};
        let (d, mut s, mut r) = (Demo::new(), Scope::default(), Viewer::new());
        s.feed(&mut r, &moment(&d));
        let albums = s.albums.clone();
        let mut dots = alloc::vec![7; film::SIDE * film::SIDE * 2];
        let original = dots.as_ptr();
        let mut out = Vec::new();
        s.asked = Some(asks::read(&mut out, move |_, _| {
            let p =
                film::Last { dots: core::mem::take(&mut dots), date: "1".into(), name: "2".into(), file: "".into() };
            Some(Some(alloc::vec![p]))
        }));
        let Intent::Work(work) = &out[0] else { panic!() };
        let card = ft_base::files::Mem::new();
        assert_eq!(work.step(&Bench::new(&card, (true, true), Default::default(), 0, false)), Go::Over);
        s.feed(&mut r, &moment(&d));
        assert_eq!(&s.albums[..albums.len()], &albums);
        assert_eq!(s.albums.len(), albums.len() + FRAMES as usize);
        assert_eq!(s.prints[0].dots.as_ptr(), original);
        let mut uploads = Vec::new();
        s.uploads(&r, false, &mut uploads);
        let Fill::Part { tiles, .. } = &uploads[1].what else { panic!() };
        assert_eq!(tiles.as_ptr(), original);
        s.uploads(&r, false, &mut uploads);
        assert_eq!(uploads.len(), 2);
    }

    #[test]
    fn it_asks_for_the_covers_it_shows_the_one_before_the_eye_first() {
        let (d, mut toy) = (Demo::new(), make().unwrap());
        play(&mut *toy, &d, Keys(0), 2);
        let all = choose(&moment(&d), 3);
        let covers = wanted(&*toy, &d);
        assert_eq!(covers.first().copied(), d.now().album);
        assert!(all[..14].iter().all(|a| covers.contains(a)), "this disc and the next one");
        assert!(covers.iter().enumerate().all(|(i, a)| !covers[..i].contains(a)), "each once");
        play(&mut *toy, &d, Keys::RIGHT, 1);
        play(&mut *toy, &d, Keys(0), 60);
        assert_eq!(wanted(&*toy, &d)[0], all[1]);
    }
    #[test]
    fn a_card_that_is_read_meanwhile_does_not_change_the_pictures_of_the_queue() {
        let (mut d, mut toy) = (Demo::crowd(30), make().unwrap());
        play(&mut *toy, &d, Keys(0), 2);
        for key in [Keys::RIGHT, Keys::RIGHT] {
            play(&mut *toy, &d, key, 1);
            play(&mut *toy, &d, Keys(0), 90);
        }
        let was = wanted(&*toy, &d)[0];
        assert_ne!(Some(was), d.now().album);
        // more albums were found, and the next song plays
        let at = d.at + 1;
        d = Demo::crowd(34);
        d.at = at;
        play(&mut *toy, &d, Keys(0), 2);
        assert_eq!(wanted(&*toy, &d)[0], was);
    }
    #[test]
    fn everything_is_heard_also_when_two_things_happen_at_once() {
        // the lever four times in a second, and meanwhile one disc after the other
        let (d, mut toy, mut out) = (Demo::new(), make().unwrap(), Vec::new());
        for now in 0..15 * 60 {
            let lever = if now % 15 < 3 { Keys::A.0 } else { 0 };
            let disc = if now % 60 < 3 { Keys::UP.0 } else { 0 };
            toy.step(
                &moment(&d),
                &Input { now: 1000 + 17 * now, dt: 17, keys: Keys(lever | disc), ..Input::default() },
                &mut out,
            );
        }
        for (takes, times) in
            [(&snd::CLAW[..], 58), (&snd::LEVER[..], 58), (&snd::RETURN[..], 58), (&snd::DROP[..], 14)]
        {
            let heard = out.iter().filter(|o| matches!(o, Intent::Sound(id, ..) if takes.contains(id))).count();
            assert!(heard >= times, "{heard} of {times}");
        }
    }
    #[test]
    fn a_card_without_music_can_be_played_with() {
        let (d, mut toy) = (Demo::empty(), make().unwrap());
        let mut letters = Type::new();
        for keys in [Keys::A, Keys::RIGHT, Keys::UP, Keys::X, Keys::A, Keys::DOWN] {
            play(&mut *toy, &d, Keys(0), 3);
            for keys in [keys, Keys(0), Keys(0), Keys(0), Keys(0), Keys(0)] {
                play(&mut *toy, &d, keys, 9);
                let mut l = List::default();
                toy.top(&moment(&d), &mut l, &mut letters);
                toy.bottom(&moment(&d), &mut l, &mut letters);
            }
        }
        assert!(wanted(&*toy, &d).is_empty());
    }
    #[test]
    fn the_song_goes_on_whatever_is_done_and_b_first_takes_it_from_the_eye() {
        let (d, mut toy, mut out, mut now) = (Demo::new(), make().unwrap(), Vec::new(), 1000);
        let mut go = |toy: &mut Box<dyn Toy>, keys, frames: u32| {
            (0..frames).fold(true, |_, _| {
                now += 17;
                toy.step(&moment(&d), &Input { now, dt: 17, keys, ..Input::default() }, &mut out)
            })
        };
        for keys in [Keys::A, Keys::RIGHT, Keys::UP, Keys::DOWN, Keys::X] {
            go(&mut toy, Keys(0), 5);
            go(&mut toy, keys, 5);
            go(&mut toy, Keys(0), 120);
        }
        go(&mut toy, Keys::B, 3);
        go(&mut toy, Keys(0), 90);
        assert!(!toy.back(), "from the eye to the table");
        go(&mut toy, Keys::B, 3);
        go(&mut toy, Keys(0), 60);
        assert!(toy.back());
        assert!(out.iter().all(|o| matches!(o, Intent::Sound(..) | Intent::Sensors(_) | Intent::Work(_))), "{out:?}");
        assert!(out.len() > 10);
    }
}
