// SPDX-License-Identifier: MIT
//! The disposable camera. Rules and movement: `crates/toys/src/camera.rs`. Shapes and colours: art/camera.
//! It stands on the mat. Below one sees it as somebody who takes a picture does: from behind, with the wheel, the button and the
//! counter. Above it looks at the one who is photographed, and held to the eye the upper screen is its finder. Turned over it looks at
//! the hand, and the console with it. A print is a photograph that was taken; if there is none, a slip of paper says why.
use super::{
    asks::{self, Asked},
    room::{self, smooth, Hold, Ink, Spring, PLASTIC},
    stage::{Easel, Stage, Thing, Voice},
    turn::{self, Solid},
    Toy, Want,
};
use crate::{
    art::{camera as art, camera_snd as snd},
    model::{self, Intent, Seeing, Shoot, Shot},
    scene::Moment,
    words::Words,
};
use alloc::{boxed::Box, string::String, vec::Vec};
use core::f32::consts::{FRAC_PI_2, PI};
use ft_base::Error;
use ft_draw::{mat::sin_cos, Blend, Fill, Font, Look, Mat, Rect, Rgba, Sprite, Tex, Upload};
use ft_toys::{
    body::Motion,
    camera::{Camera, FilmCamera, FRESH, WHEEL as RULES_WHEEL},
    Action, Event, Sound,
};

pub mod film;

/// Measures in cm, as in art/camera/make.py; one unit of the rules is `UNIT`
const UNIT: f32 = 1.1;
const TOP: f32 = 2.915;
const STANDS: f32 = -2.995;
const EYEPIECE: (f32, f32, f32) = (-0.24, 1.47, 2.20);
const FLASH: (f32, f32, f32) = (3.90, -1.50, 1.50);
const SHUTTER: (f32, f32) = (-2.45, -0.22);
const COUNTER: (f32, f32) = (1.16, 0.0);
const KEY: (f32, f32) = (4.32, 0.0);
const WHEEL: (f32, f32) = (-4.30, 0.74);
/// The strip of numbers: points to a number and to the centimetre, and where its second half begins
const CELL: f32 = 20.0;
const DOTS: f32 = 24.0;
const HALF_AT: f32 = 280.0;
/// The lower screen: how it looks down, points to the centimetre in the middle of the thing, and where that is
const TIP: f32 = -0.86;
const CM: f32 = 23.0;
const SPOT: (f32, f32) = (165.0, 86.0);
/// What can be touched on that screen: its middle, how far around that a finger means it, and its place in the rules. A finger that
/// trembles on it stays at that place, one that slides off it leaves it.
type Part = ((f32, f32), (f32, f32), (f32, f32));
const ON_WHEEL: Part = ((272.0, 39.0), (37.0, 26.0), (0.0, 0.0));
const ON: [Part; 4] = [
    ((224.0, 22.0), (23.0, 21.0), (-2.25, 2.0)),
    ((60.0, 27.0), (27.0, 23.0), (3.55, 0.0)),
    ((171.0, 66.0), (29.0, 18.0), (0.0, 2.0)),
    ((15.0, 93.0), (18.0, 40.0), (6.0, 3.0)),
];
/// Its card, from behind and from the front, and what stands out of that one: the flash
const ON_BODY: Part = ((165.0, 102.0), (134.0, 48.0), (0.0, -1.0));
const ON_FLASH: Part = ((255.0, 84.0), (33.0, 19.0), (3.55, 0.0));
const ON_PRINT: Part = ((125.0, 186.0), (52.0, 27.0), (6.0, 0.0));
/// Points on that screen to one unit of the rules, across the wheel and into the depth of its top
const ACROSS: f32 = 27.4;
const DEEP: f32 = 15.6;
/// Where a print lies before the hand, each page a little otherwise, and from where it is pushed in
const PRINT: [(f32, f32, f32); 2] = [(-1.7, -3.12, 0.11), (-1.62, -3.18, 0.045)];
const PRINT_SIZE: f32 = 0.9;
const FROM: f32 = -7.0;
/// And the slip that comes instead of one: beside them
const SLIP: (f32, f32, f32) = (2.83, -3.0, -0.06);
/// So far aside nothing of it is seen any more
const GONE: f32 = 17.0;
/// From one print to the one that lies on it
const SHEET: f32 = 0.016;
/// What the finder shows, on the upper screen; it opens when everything around it has become dark
const SEEN: Rect = Rect::new(38.0, 23.0, 324.0, 194.0);
const DARK: f32 = 0.45;
/// So far behind the walls of the finder is the farthest that the two lenses see, in points between the eyes; what is near them comes
/// up to the walls
const BEHIND: f32 = 7.0;
const NIGHT: Rgba = Rgba::hex(0x0E0E12);
const WINDOW: Rgba = Rgba::hex(0x59646A);
const SLEEVE: Rgba = Rgba::hex(0xC9B690);
/// Seconds: until a camera that does not answer counts as none, until it is used to the light, for a photograph that never comes,
/// and how long it stays open for the next one
const DEAF: f32 = 0.3;
const USED: f32 = 0.4;
const LOST: f32 = 8.0;
const OPEN: f32 = 5.0;
const PAGES: [Tex; 2] = [Tex::page(0), Tex::page(1)];
const PEN: Rgba = Rgba::hex(0x2C3874);

/// Printed card and plastic that stand upright on the mat, which throws light on them
const CARD: Look =
    Look { around: [0.68, 0.68, 0.66], key_rgb: [0.46, 0.43, 0.38], shine: 0.30, mirror: 0.45, ..PLASTIC };
const CASE: Look =
    Look { around: [0.62, 0.63, 0.64], key_rgb: [0.52, 0.49, 0.44], shine: 0.36, mirror: 0.6, ..PLASTIC };
const GLOSS: Look = Look { around: [0.60, 0.61, 0.62], shine: 0.7, power: 60.0, mirror: 0.7, facing: 0.12, ..PLASTIC };
const GLOW: Look =
    Look { around: [1.0; 3], key_rgb: [0.0; 3], fill_rgb: [0.0; 3], shine: 0.0, room: Tex::NONE, ..PLASTIC };

/// What only the eye sees
#[derive(Default)]
pub struct Scene {
    /// The numbers under the window; the whole thing under a press; the light of the flash that goes out
    dial: Option<Spring>,
    push: Spring,
    glare: f32,
    was: (bool, bool, bool),
    /// The little coil begins to sing; seconds until its song is over
    whine: bool,
    sings: f32,
    /// The camera of the console: which one, asked for how long ago, what it says, for how long it has seen something, how much of
    /// that is in the finder, and how long it stays open yet
    open: model::Eye,
    since: f32,
    seeing: Seeing,
    clear: f32,
    seen: f32,
    linger: f32,
    /// Seconds since the button was pressed, as long as the console has not been told; seconds since that
    due: Option<f32>,
    waits: Option<f32>,
    /// The points of a new print, for its page, once
    fresh: Option<Vec<u8>>,
    made: bool,
    /// How many there were, up to 3; on which page the new one is, and how far it has come: 0 outside, 1 it lies there
    count: u8,
    page: usize,
    way: f32,
    paper: bool,
    prints: [Print; 2],
    film: film::Film,
    /// The print of the last time is asked for once.
    asked: Option<Asked<Option<film::Last>>>,
    /// Why there is no picture, and how far the slip that says so has come
    slip: Option<Why>,
    slip_way: f32,
    /// What the rules looked like the last time, and whether that has stayed so
    last: Option<Pose>,
    still: bool,
}
/// Everything of the rules that is seen
type Pose = ([f32; 4], (bool, bool, bool, bool), [[[i32; 3]; 13]; 2]);
#[derive(Clone, Copy, Debug, PartialEq)]
enum Why {
    NoCamera,
    NoRoom,
    NotKept,
}
#[derive(Default)]
struct Print {
    /// With the pen on its back: the day
    date: String,
    /// Its number on the way to the card, and its file when it is there
    number: u32,
    file: Option<String>,
    back: bool,
    flip: Spring,
}
/// In the drawer it lies on its back, 1. It stands up, 0, while the eye that looks straight down goes to where it is played with.
fn lying(e: &Easel) -> f32 {
    if e.mat {
        return 0.0;
    }
    (1.0 - e.down() / if e.lower { -TIP - 0.06 } else { 1.0 }).max(0.0)
}
/// The camera after this one: it has `left` steps until it stands there. How far aside and how high it is, and where its carton is:
/// the old one goes, the new one comes in its carton, is lifted out of it and put down.
fn fresh(left: u16, lower: bool) -> (f32, f32, Option<f32>) {
    if left == 0 {
        return (0.0, 0.0, None);
    }
    let t = 1.0 - left as f32 / FRESH as f32;
    let part = |from: f32, to: f32| smooth(((t - from) / (to - from)).clamp(0.0, 1.0));
    // both screens show the same table, from two sides
    let side = if lower { 1.0 } else { -1.0 };
    if t < 0.3 {
        return (side * GONE * part(0.0, 0.26), 0.0, None);
    }
    let comes = -side * GONE * (1.0 - part(0.3, 0.5));
    let high = 6.0 * (part(0.52, 0.68) - part(0.86, 1.0));
    (comes, high, Some(comes - side * GONE * part(0.66, 0.82)))
}
/// Held to the eye: 0 it stands there, 1 the eye is at its window
fn near(r: &FilmCamera) -> f32 {
    smooth(r.eye)
}
impl Scene {
    fn numbers(&self, e: &mut Easel, at: &Mat) {
        let on = e.eye.before(at);
        let [face, above] = [0.0, 1.0].map(|up| on.point([COUNTER.0, COUNTER.1, TOP + up]));
        if (0..3).map(|i| face[i] * (above[i] - face[i])).sum::<f32>() >= 0.0 {
            return;
        }
        // seen from behind the strip runs to the right, and its middle is the number that counts
        let middle = (self.dial.map_or(0.0, |d| d.at) + 0.5) * CELL;
        let (half, deep) = (0.72, 0.5);
        let ends = [middle - half * DOTS, middle + half * DOTS];
        let mut part = |s: &Sprite, from: f32, a: f32, b: f32| {
            if b <= a {
                return;
            }
            let x = |u: f32| COUNTER.0 - (u - middle) / DOTS;
            let p = [(a, -deep), (b, -deep), (a, deep), (b, deep)]
                .map(|(u, y)| e.eye.spot(&on, [x(u), COUNTER.1 + y, TOP + 0.02]));
            let (u, v) = (s.x as f32 - from, s.y as f32);
            let uv = [(u + a, v), (u + b, v), (u + a, v + s.h as f32), (u + b, v + s.h as f32)];
            let c = Rgba([232, 230, 224, 255]);
            e.l.quad(s.tex, Blend::Solid, p.map(|p| (p.0, p.1)), uv, [c; 4], p.map(|p| p.2));
        };
        let cut = HALF_AT + 10.0;
        part(&art::DIAL_A, 0.0, ends[0].max(0.0), ends[1].min(cut));
        part(&art::DIAL_B, HALF_AT, ends[0].max(cut), ends[1].min(29.0 * CELL));
    }
    fn cord(&self, r: &FilmCamera, e: &mut Easel, at: &Mat, low: f32) {
        let k = UNIT / 4096.0;
        // new cord is stiff: it stands away from the side that the rules let it hang down on
        let mut i = 0.0;
        let p = r.cords[e.lower as usize].p.map(|[x, y, z]| {
            let out = sin_cos(i * PI / 12.0).0;
            i += 1.0;
            [x as f32 * k + 0.62 * out, -z as f32 * k - 0.55 * out, (y as f32 * k).max(low)]
        });
        // and it bends round, where the rules have it fold
        let round = |p: [[f32; 3]; 13]| -> [[f32; 3]; 13] {
            core::array::from_fn(|i| {
                let (a, b) = (p[i.saturating_sub(1)], p[(i + 1).min(12)]);
                if i % 12 == 0 {
                    p[i]
                } else {
                    [0, 1, 2].map(|k| 0.3 * p[i][k] + 0.35 * (a[k] + b[k]))
                }
            })
        };
        let p = round(round(p));
        e.look(CARD);
        for w in p.windows(2) {
            let d = [0, 1, 2].map(|i| w[1][i] - w[0][i]);
            let flat = libm::hypotf(d[0], d[1]);
            let long = libm::hypotf(flat, d[2]);
            let line = Mat::moved(w[0][0], w[0][1], w[0][2])
                * Mat::turn_z(libm::atan2f(d[1], d[0]))
                * Mat::turn_y(-libm::atan2f(d[2], flat))
                * Mat::scale(long, 1.0, 1.0);
            e.mesh(art::CORD, art::ATLAS, &(*at * line));
        }
    }
    /// Light of the flash around it
    fn halo(&self, e: &mut Easel, at: &Mat, much: f32) {
        let on = e.eye.before(at);
        let (x, y, deep) = e.eye.spot(&on, [FLASH.0, FLASH.1, FLASH.2]);
        let half = 60.0 + 190.0 * much;
        let c = Rgba([255, 252, 240, (much * 255.0) as u8]);
        let g = &art::GLOW;
        let (u, v, w, h) = (g.x as f32, g.y as f32, g.w as f32, g.h as f32);
        let p = [(x - half, y - half), (x + half, y - half), (x - half, y + half), (x + half, y + half)];
        e.l.quad(g.tex, Blend::Add, p, [(u, v), (u + w, v), (u, v + h), (u + w, v + h)], [c; 4], [deep; 4]);
    }
    /// The upper screen when the finder comes to the eye: first it becomes dark around the little window, then the window opens on
    /// what stands before the lens.
    fn finder(&self, k: f32, e: &mut Easel, at: &Mat) {
        if k <= 0.0 {
            return;
        }
        let on = e.eye.before(at);
        let (ex, ey, ez) = EYEPIECE;
        let a = e.eye.spot(&on, [ex + 0.40, ey, ez + 0.21]);
        let b = e.eye.spot(&on, [ex - 0.40, ey, ez - 0.21]);
        let mix = |p: f32, q: f32| p + (q - p) * k;
        let (x, y) = (mix(a.0, SEEN.x), mix(a.1, SEEN.y));
        let at = Rect::new(x, y, mix(b.0, SEEN.x + SEEN.w) - x, mix(b.1, SEEN.y + SEEN.h) - y);
        let open = ((k - DARK) / (1.0 - DARK) * 1.6).min(1.0) * self.seen;
        if k < DARK {
            e.l.rect(Rect::new(0.0, 0.0, 400.0, 240.0), NIGHT.fade(k / DARK), 0.0);
        } else {
            e.l.clear(if open > 0.0 { room::GROUND } else { NIGHT });
            if open > 0.0 {
                self.before_it(e);
                let (right, foot) = (at.x + at.w, at.y + at.h);
                for r in [
                    Rect::new(0.0, 0.0, 400.0, at.y),
                    Rect::new(0.0, foot, 400.0, 240.0 - foot),
                    Rect::new(0.0, at.y, at.x, at.h),
                    Rect::new(right, at.y, 400.0 - right, at.h),
                ] {
                    e.l.rect(r, NIGHT, 0.0);
                }
            }
        }
        if open < 1.0 {
            // nothing is seen yet: a little light, less than on the window from outside
            let (above, below) = (WINDOW.mix(NIGHT, k * 0.45), WINDOW.mix(NIGHT, k * 0.75));
            let much = (k / DARK).min(1.0) * (1.0 - open);
            e.l.shade(at, above.fade(much), below.fade(much), 0.0);
        }
        // the walls of the finder, a little larger than its picture
        let w = Rect::new(at.x - 3.0, at.y - 3.0, at.w + 6.0, at.h + 6.0);
        e.l.stretch(&art::TUNNEL, w, NIGHT.fade((k / DARK).min(1.0)), 0.0);
        if self.glare > 0.0 {
            e.l.rect(at, Rgba::hex(0xFFFDF4).fade(self.glare * 0.8 * k), 0.0);
        }
    }
    /// What the console's camera sees
    fn before_it(&self, e: &mut Easel) {
        // the finger that presses pushes the camera down a little
        let jolt = 130.0 * self.push.at;
        // a little larger than the window: each eye looks past its walls
        let at = SEEN.inset(-0.5 * BEHIND - 1.0).moved(0.0, -jolt);
        let (r, b) = (at.x + at.w, at.y + at.h);
        let p = [(at.x, at.y), (r, at.y), (at.x, b), (r, b)];
        let uv = [(0.0, 0.0), (400.0, 0.0), (0.0, 240.0), (400.0, 240.0)];
        e.l.quad(Tex::EYE, Blend::Solid, p, uv, [Rgba::WHITE; 4], [BEHIND; 4]);
    }
    fn eye(&self) -> bool {
        self.open != model::Eye::Off
    }
    /// The camera of the console is there, or on its way
    fn camera(&self) -> bool {
        matches!(self.seeing, Seeing::Yes(_) | Seeing::Opening) || self.since < DEAF
    }
    fn sees(&self) -> bool {
        matches!(self.seeing, Seeing::Yes(_))
    }
    /// The prints that the shop hands back: the new one comes from the hand and lies on the one before
    fn prints(&self, e: &mut Easel) {
        let (new, t) = (self.page, 1.0 - self.way);
        if self.count > 2 && t > 0.0 {
            // the one that lay there before these two has given its page away: a blank keeps its place until it is covered again
            e.look(PLASTIC);
            e.mesh(art::PHOTO, art::ATLAS, &self.lies(new, 0.0, 0.0));
        }
        if self.count > 1 {
            self.sheet(e, 1 - new, 0.0, SHEET);
        }
        if self.count > 0 {
            self.sheet(e, new, t * t * t, 2.0 * SHEET);
        }
    }
    /// `away`: 1 still in the hand
    fn lies(&self, page: usize, away: f32, high: f32) -> Mat {
        let ((x, y, turn), a) = (PRINT[page], self.prints[page].flip.at * PI);
        Mat::moved(x, y + away * FROM, STANDS + 0.03 + high + 2.0 * sin_cos(a).0.abs())
            * Mat::turn_z(turn - 0.25 * away)
            * Mat::turn_y(a)
            * Mat::scale(PRINT_SIZE, PRINT_SIZE, 1.0)
    }
    fn sheet(&self, e: &mut Easel, page: usize, away: f32, high: f32) {
        let ((x, y, turn), p) = (PRINT[page], &self.prints[page]);
        let (at, a) = (self.lies(page, away, high), p.flip.at * PI);
        let up = 2.0 * sin_cos(a).0.abs();
        let flat = Mat::moved(x, y + away * FROM, 0.0)
            * Mat::turn_z(turn - 0.25 * away)
            * Mat::scale(sin_cos(a + FRAC_PI_2).0.abs().max(0.1), 1.0, 1.0);
        e.shadow(&art::SHADE_PHOTO, (2.60, 2.15), &flat, STANDS + 0.004 + up, up, 0.55);
        e.look(PLASTIC);
        e.mesh(art::PHOTO, art::ATLAS, &at);
        if p.flip.at <= 0.5 {
            let (tex, tint) = if self.made { (PAGES[page], Rgba::WHITE) } else { (art::PLAIN, SLEEVE) };
            e.l.mesh(art::PICTURE, 0, tex, &at, tint);
        } else if !p.date.is_empty() {
            let ink = Ink { font: Font::Pen, color: PEN, size: 1.0, cm: DOTS, face: 0.024, seed: 0.4 };
            let wide = e.t.width(Font::Pen, &p.date) as f32;
            e.write(&ink, &(at * Mat::turn_y(PI)), &p.date, -wide / 2.0, -5.0);
        }
    }
    /// The slip comes from the hand like a print, and goes back there.
    fn slip(&self, e: &mut Easel) {
        let Some(why) = self.slip else { return };
        let (x, y, turn) = SLIP;
        let away = 1.0 - smooth(self.slip_way);
        let at = Mat::moved(x, y + away * FROM, STANDS + 4.0 * SHEET) * Mat::turn_z(turn) * Mat::scale(0.95, 0.62, 1.0);
        e.shadow(&art::SHADE_PHOTO, (2.47, 1.33), &(at * Mat::moved(0.0, 0.0, -STANDS)), STANDS + 0.03, 0.0, 0.5);
        e.look(PLASTIC);
        e.l.mesh(art::PICTURE, 0, art::PLAIN, &(at * Mat::scale(1.1, 1.14, 1.0)), SLEEVE);
        let w = e.m.model.words();
        let text = match why {
            Why::NoCamera => w.tr("카메라 응답 없음", "No answer from the camera"),
            Why::NoRoom => w.tr("카드 가득 참", "Card full"),
            Why::NotKept => w.tr("사진을 저장하지 못함", "Photo not saved"),
        };
        let flat = Mat::moved(x, y + away * FROM, STANDS + 4.0 * SHEET) * Mat::turn_z(turn);
        written(e, &flat, text, 3.35 * DOTS, 0.0, 0.028);
    }
    /// No picture: the frame is still there, and the slip says why.
    fn fails(&mut self, why: Why) {
        (self.due, self.waits) = (None, None);
        (self.slip, self.slip_way, self.paper) = (Some(why), 0.0, true);
    }
    /// A new print is there: on the other page, so that the old one stays below it.
    fn develop(&mut self, number: u32, dots: Vec<u8>, m: &Moment) {
        self.page = 1 - self.page;
        self.count = (self.count + 1).min(3);
        (self.way, self.paper) = (0.0, true);
        self.prints[self.page] = Print { date: today(m), number, ..Print::default() };
        self.fresh = Some(dots);
    }
    /// The photograph could not be kept: its print is none either.
    fn withdraw(&mut self, number: u32) {
        if self.prints[self.page].number == number && self.count > 0 {
            // the page below it is still that of the print before
            self.page = 1 - self.page;
            self.count = (self.count - 1).min(1);
            (self.way, self.fresh) = (1.0, None);
        }
    }
}
fn today(m: &Moment) -> String {
    let d = m.model.status().date;
    alloc::format!("{}. {}. {}", d.year, d.month, d.day)
}
/// A name with the pen in the middle of a sheet that is `room` points wide
fn written(e: &mut Easel, at: &Mat, name: &str, room: f32, middle: f32, face: f32) {
    let (lines, size) = room::lines(e.t, name, room);
    let mut ink = Ink { font: Font::Pen, color: PEN, size, cm: DOTS, face, seed: 0.9 };
    for (i, s) in lines.iter().enumerate() {
        let wide = e.t.width(Font::Pen, s) as f32 * size;
        let foot = middle + 19.0 * size * ((lines.len() - 1) as f32 / 2.0 - i as f32) - 6.0 * size;
        e.write(&ink, at, s, -wide / 2.0, foot);
        ink.seed += 1.1;
    }
}

impl Thing for Scene {
    type Rules = Camera;
    const NUMBER: u8 = super::CAMERA;
    const GROUP: u16 = crate::art::CAMERA;
    const CM: f32 = CM;
    const SPOT: (f32, f32) = SPOT;
    const FACE: f32 = 0.0;
    const MAT: f32 = STANDS;

    fn tips(&self, w: &Words) -> Vec<&'static str> {
        [
            w.tr(
                "X를 길게 눌러 감고 A로 찍는다. 작은 창을 톡 하면 눈에 댄다",
                "Hold X to wind. A takes a photo. Tap the window to look through it",
            ),
            w.tr("몸통을 톡 하면 렌즈가 나를 본다", "Tap its body and the lens looks at you"),
            w.tr("나온 사진을 톡 하면 사진첩에서 열린다", "Tap a print to see it among the photos"),
        ]
        .into()
    }
    fn solid(&self, r: &Camera) -> Option<Solid> {
        let v = r.view();
        (v.eye == 0.0 && v.fresh == 0)
            .then_some(Solid { middle: [0.0, 0.0, (TOP + STANDS) / 2.0], half: [6.1, 1.9, (TOP - STANDS) / 2.0] })
    }
    /// Its card, the window, the flash and the cord: who draws the pen away from there turns all of it.
    fn only_tapped(&self, _r: &Camera, at: (f32, f32)) -> bool {
        [ON[1].2, ON[2].2, ON[3].2, ON_BODY.2].contains(&at)
    }
    fn swung(&mut self, r: &mut Camera, by: &Motion) {
        let standing = |[x, y, z]: [f32; 3]| [x, z, -y];
        r.hangs(standing(turn::down_in(by, TIP)));
        r.back_axis(standing(turn::back_in(by, TIP)));
    }
    /// Its lens looks at the hand now.
    fn turned_over(&mut self, r: &mut Camera) -> Option<bool> {
        r.turn_over().then_some(true)
    }
    fn upper(&self, r: &Camera) -> Hold {
        let stands = Hold { at: [0.15, 0.35, -30.5], turn: 0.36, tip: -1.12, side: 0.0, glass: 29.6, eyes: 1.3 };
        let (x, y, z) = EYEPIECE;
        let eye = Hold { at: [x, -z, -5.2 - y], turn: 0.0, tip: -FRAC_PI_2, side: 0.0, glass: 6.4, eyes: 0.1 };
        stands.to(&eye, near(r.view()))
    }
    fn lower(&self, _r: &Camera) -> Hold {
        let far = room::ZOOM[1] / CM;
        let at = [(SPOT.0 - 160.0) / CM, (120.0 - SPOT.1) / CM, -far];
        Hold { at, turn: 0.0, tip: TIP, side: 0.0, glass: far, eyes: 0.0 }
    }
    fn place(&self, r: &Camera, (x, y): (f32, f32)) -> (f32, f32) {
        let r = r.view();
        let far = |p: &Part, x: f32| ((x - p.0 .0).abs() / p.1 .0).max((y - p.0 .1).abs() / p.1 .1);
        // turned over it is the other way round, and the near rim of the wheel is the far one
        let (u, side) = if r.turned { (2.0 * SPOT.0 - x, -1.0) } else { (x, 1.0) };
        let on = ON.iter().map(|p| (far(p, u), p.2));
        let on = on.chain(r.print.then(|| (far(&ON_PRINT, x), ON_PRINT.2)));
        let on = on.chain(r.turned.then(|| (far(&ON_FLASH, x), ON_FLASH.2)));
        let near = on.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|p| p.0 < 1.0);
        if r.at_wheel() || far(&ON_WHEEL, u) < near.map_or(1.0, |p| p.0) {
            let [mx, my] = RULES_WHEEL;
            return (mx - (u - ON_WHEEL.0 .0) / ACROSS, my + side * (ON_WHEEL.0 .1 - y) / DEEP);
        }
        let body = || if far(&ON_BODY, x) < 1.0 { ON_BODY.2 } else { (0.0, -4.0) };
        near.map_or_else(body, |p| p.1)
    }
    fn has(&self, _r: &Camera, (_, y): (f32, f32)) -> bool {
        y > -3.9
    }
    fn takes_b(&self, r: &Camera) -> bool {
        r.view().looks()
    }
    fn put_down(&mut self, r: &mut Camera) {
        r.lower();
    }
    fn feed(&mut self, r: &mut Camera, m: &Moment) {
        if let Some(p) = self.asked.as_ref().and_then(Asked::take).flatten().filter(|_| self.count == 0) {
            (self.count, self.way, self.fresh) = (1, 1.0, Some(p.dots));
            self.prints[self.page] = Print { date: p.date, file: Some(p.file), ..Print::default() };
        }
        self.seeing = m.model.eye();
        self.since += m.dt;
        self.linger = (self.linger - m.dt).max(0.0);
        self.clear = if self.sees() { self.clear + m.dt } else { 0.0 };
        self.seen = if self.eye() && self.sees() { (self.seen + m.dt * 5.0).min(1.0) } else { 0.0 };
        let late = |t: &mut Option<f32>| {
            t.as_mut().is_some_and(|t| {
                *t += m.dt;
                *t > LOST
            })
        };
        let mut none = late(&mut self.due) || late(&mut self.waits);
        if self.waits.is_some() {
            match m.model.shot() {
                Some(Shot::Picture { w, h, left, right }) => {
                    (self.waits, self.linger) = (None, OPEN);
                    r.taken();
                    self.film.save(film::Shots { w, h, left, right }, today(m));
                }
                Some(Shot::Failed(_)) => none = true,
                _ => {}
            }
        }
        if none || (self.due.is_some() || self.waits.is_some()) && !self.camera() {
            r.failed();
            self.fails(Why::NoCamera);
        }
        let mut film = core::mem::take(&mut self.film);
        film.news(|number, came| {
            if let Some(dots) = came.dots {
                self.develop(number, dots, m);
            }
            match came.end {
                Some(Ok(file)) => {
                    if let Some(p) = self.prints.iter_mut().find(|p| p.number == number) {
                        (p.file, p.back) = (Some(file), false);
                    }
                }
                Some(Err(why)) => {
                    r.give_back();
                    self.withdraw(number);
                    self.fails(if why == Error::Full { Why::NoRoom } else { Why::NotKept });
                }
                None => {}
            }
        });
        self.film = film;
        r.printed(self.count > 0);
    }
    fn orders(&mut self, r: &mut Camera, gone: bool, out: &mut Vec<Intent>) {
        if gone && (self.due.take().is_some() || self.waits.take().is_some()) {
            r.failed();
        }
        let v = r.view();
        // it stays open until the picture that was asked for has come
        let busy = self.due.is_some() || self.waits.is_some();
        let open = match v.turned {
            _ if gone || !(v.looks() || busy || self.linger > 0.0) => model::Eye::Off,
            true => model::Eye::Inner,
            false => model::Eye::Both,
        };
        if open != self.open {
            (self.open, self.since, self.clear) = (open, 0.0, 0.0);
            out.push(Intent::Eye(open));
        }
        if self.due.is_some() && self.clear >= USED {
            (self.due, self.waits) = (None, Some(0.0));
            out.push(Intent::Shoot(Shoot::Picture));
            r.fire();
        }
        self.film.orders(out);
        if self.asked.is_none() && !gone {
            self.asked = Some(asks::read(out, |card, _| {
                Some(film::kept(card).iter().rev().find_map(|n| film::Last::read(card, *n)))
            }));
        }
    }
    fn act(&mut self, a: &Action, _out: &mut Vec<Intent>) -> Option<Want> {
        match a {
            Action::TakePhoto { .. } => (self.due, self.slip) = (Some(0.0), None),
            Action::Photo => {
                let p = &mut self.prints[self.page];
                match &p.file {
                    Some(f) => return Some(Want::Page(super::PICTURES, super::Given::File(f.clone()))),
                    None => (p.back, self.paper) = (!p.back, true),
                }
            }
            _ => {}
        }
        None
    }
    fn may_dim(&self) -> bool {
        !self.eye()
    }
    fn unseen(&self) -> bool {
        self.still
    }
    fn after(&mut self, _r: &Camera) -> Option<Voice> {
        if core::mem::take(&mut self.paper) {
            return Some(Voice { takes: &snd::PAPER, loud: 0.45, vary: 0.06 });
        }
        core::mem::take(&mut self.whine).then_some(Voice { takes: &snd::CHARGE, loud: 0.16, vary: 0.01 })
    }
    fn step(&mut self, r: &Camera) -> bool {
        let s = r.view();
        let was = (self.dial, self.push, self.glare, self.way, self.slip_way, self.prints[self.page].flip);
        let to = 28.0 - s.left as f32;
        let dial = self.dial.get_or_insert(Spring { at: to, v: 0.0 });
        dial.step(to, if s.rewind > 0 { 30.0 } else { 420.0 }, if s.rewind > 0 { 11.0 } else { 34.0 });
        let now = (s.press > 0.72, s.wound, s.flash);
        if now.0 && !self.was.0 {
            self.push.v += 1.1;
        }
        if now.1 && !self.was.1 {
            self.push.v += 0.7;
        }
        // a coil that is warm still, or that sings already, does not begin its song again. It sings too while the console wakes.
        self.sings = (self.sings - room::STEP).max(0.0);
        let wakes = self.due.is_some() && self.clear == 0.0;
        if (wakes || now.2 && !self.was.2 && s.volts < 0.5) && self.sings == 0.0 {
            (self.whine, self.sings) = (true, 1.0);
        }
        self.was = now;
        self.push.step(0.0, 900.0, 30.0);
        self.glare = if s.burst > 0 { 1.0 } else { (self.glare - 0.055).max(0.0) };
        if s.print {
            self.way = (self.way + room::STEP / 0.55).min(1.0);
        }
        self.slip_way = (self.slip_way + room::STEP / 0.4).min(if self.slip.is_some() { 1.0 } else { 0.0 });
        self.prints.iter_mut().for_each(|p| p.flip.step(p.back as u8 as f32, 160.0, 22.0));
        let lit = (s.lamp >= 0.5, s.flash, s.blade > 0, s.burst > 0);
        let pose = Some(([s.wheel + s.give, s.press, s.eye, s.turn + s.fresh as f32], lit, s.cords.map(|c| c.p)));
        self.still = pose == self.last;
        self.last = pose;
        let moves = was != (self.dial, self.push, self.glare, self.way, self.slip_way, self.prints[self.page].flip);
        moves || s.looks()
    }
    fn lasts(&self, e: &Event) -> u64 {
        match e.sound {
            Sound::Wind | Sound::Snap | Sound::Button | Sound::Release => 40,
            Sound::Rewind => 3650,
            _ => 110,
        }
    }
    fn sound(&mut self, e: &Event) -> Option<Voice> {
        let (takes, loud, vary): (&[u16], f32, f32) = match (e.sound, e.part) {
            (Sound::Wind, _) => (&snd::RATCHET, 0.62, 0.04),
            (Sound::Snap, _) => (&snd::LOCK, 0.6, 0.03),
            (Sound::Knock, 2) => (&snd::PAPER, 0.5, 0.05),
            (Sound::Knock, 1) => (&snd::STRAP, 0.4, 0.08),
            (Sound::Knock, _) => (&snd::BLOCKED, 0.4, 0.04),
            (Sound::Shutter, _) => (&snd::SHUTTER, 0.75, 0.03),
            (Sound::Button, _) => (&snd::PRESS, 0.6, 0.05),
            (Sound::Release, _) => (&snd::RELEASE, 0.4, 0.05),
            (Sound::Flash, _) => (&snd::FLASH, 0.6, 0.02),
            (Sound::Rewind, _) => (&snd::REWIND, 0.4, 0.01),
            (Sound::Stop, _) => (&snd::LOCK, 0.6, 0.03),
            _ => return None,
        };
        Some(Voice { takes, loud, vary })
    }
    fn uploads(&mut self, _r: &Camera, gone: bool, out: &mut Vec<Upload>) {
        if gone {
            if core::mem::take(&mut self.made) {
                out.extend(PAGES.map(|tex| Upload { tex, what: Fill::Drop }));
            }
            (self.fresh, self.count, self.way) = (None, 0, 0.0);
            return;
        }
        let Some(tiles) = self.fresh.take() else { return };
        let side = film::SIDE as u16;
        if !core::mem::replace(&mut self.made, true) {
            out.extend(
                PAGES.map(|tex| Upload { tex, what: Fill::Make { w: side, h: side, clear: false, smooth: true } }),
            );
        }
        out.push(Upload { tex: PAGES[self.page], what: Fill::Part { x: 0, y: 0, w: side, h: side, tiles } });
    }
    /// The prints lie before it, and the slip.
    fn beside(&mut self, _r: &Camera, e: &mut Easel) {
        if e.lower {
            self.prints(e);
            self.slip(e);
        }
    }
    fn draw(&mut self, r: &Camera, e: &mut Easel) {
        let s = r.view();
        let (lies, k) = (lying(e), if e.lower { 0.0 } else { near(s) });
        // below it stands with its back to the hand; above it turns round when it is lifted to the eye
        let turn = if e.lower { PI * (1.0 - lies) } else { PI * smooth(k * 1.6) };
        let turn = turn + PI * smooth(s.turn) * (1.0 - lies) * (1.0 - smooth(k * 1.6));
        // the lens looks at whoever looks at this screen
        let front = e.lower == s.turned;
        let give = (-2.5 * self.push.at).clamp(-0.06, 0.02);

        let (aside, high, carton) = fresh(s.fresh, e.lower);
        let at = Mat::moved(aside, 0.0, high) * Mat::turn_x(-FRAC_PI_2 * lies) * Mat::turn_z(turn);
        let flat = Mat::moved(aside, 0.0, 0.0) * Mat::turn_z(turn);
        let finder = smooth((k - 0.70) / 0.28);
        if finder > DARK {
            // nothing of the thing is seen any more
            return self.finder(finder, e, &Mat::turn_z(PI));
        }
        // none of its own until its carton is half out of the way
        let bare = carton.map_or(1.0, |x| (((x - aside).abs() - 5.0) / 8.0).clamp(0.0, 1.0));
        if k < 0.6 && bare > 0.0 {
            e.shadow(&art::SHADE, (7.54, 2.92), &flat, STANDS + 0.002, 0.0, 0.66 * bare / (1.0 + 0.5 * high));
        }
        if let Some(x) = carton {
            let at = Mat::moved(x, 0.0, 0.0) * Mat::turn_z(turn);
            e.shadow(&art::SHADE, (7.9, 3.3), &at, STANDS + 0.003, 0.0, 0.66);
            e.look(CARD);
            e.mesh(art::CARTON, art::ATLAS, &at);
        }
        if e.lower && e.mat {
            self.beside(r, e);
            if self.glare > 0.0 && !front {
                // what is before it lights up for a moment, and it stands dark in front of that
                let c = Rgba([250, 255, 244, (self.glare * 190.0) as u8]);
                e.l.shade(Rect::new(0.0, 0.0, 320.0, 110.0), c, c.fade(0.35), 0.0);
                e.l.shade(Rect::new(0.0, 110.0, 320.0, 70.0), c.fade(0.35), c.fade(0.0), 0.0);
            }
        }
        let whole = at * Mat::moved(0.0, 0.0, give);
        if carton.is_none() || high > 0.7 {
            e.look(CARD);
            e.mesh(art::WRAP, art::ATLAS, &whole);
            e.mesh(art::BACK, art::BACK_ATLAS, &whole);
        }
        e.look(CASE);
        e.mesh(art::CASE, art::ATLAS, &whole);
        self.numbers(e, &whole);
        e.look(CASE);
        let stir = 0.06 * e.stir;
        let wheel = Mat::moved(WHEEL.0, WHEEL.1, TOP + 0.18) * Mat::turn_z(s.wheel + s.give + stir);
        e.mesh(art::WHEEL, art::BACK_ATLAS, &(whole * wheel));
        e.mesh(art::BUTTON, art::BACK_ATLAS, &(whole * Mat::moved(SHUTTER.0, SHUTTER.1, TOP + 0.10 - 0.17 * s.press)));
        let key = if s.flash { -0.12 } else { 0.02 };
        e.mesh(art::KEY, art::BACK_ATLAS, &(whole * Mat::moved(KEY.0, KEY.1, TOP + key)));
        self.cord(s, e, &whole, if lies > 0.0 || e.away() > 0.0 { -9.0 } else { STANDS + 0.12 });
        e.look(GLOSS);
        e.mesh(if s.blade > 0 { art::GLASS_OPEN } else { art::GLASS }, art::ATLAS, &whole);
        if s.burst == 0 {
            e.mesh(art::FLASH, art::ATLAS, &whole);
        }
        if s.lamp < 0.5 {
            e.mesh(art::LAMP, art::ATLAS, &whole);
        }
        if s.burst > 0 || s.lamp >= 0.5 {
            e.look(GLOW);
            if s.burst > 0 {
                e.mesh(art::FLASH_LIT, art::ATLAS, &whole);
            }
            if s.lamp >= 0.5 {
                e.mesh(art::LAMP_LIT, art::ATLAS, &whole);
            }
        }
        if k <= 0.0 && self.glare > 0.0 && front {
            self.halo(e, &whole, self.glare);
        } else if !e.lower {
            self.finder(finder, e, &whole);
        }
    }
}

pub fn make() -> Option<Box<dyn Toy>> {
    Some(Box::new(Stage::<Scene>::new()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        demo::Demo,
        work::{Bench, Go},
        Input, Keys,
    };
    use ft_base::files::{Files, Mem, Mortal};

    struct Desk {
        toy: Stage<Scene>,
        demo: Demo,
        now: u64,
        out: Vec<Intent>,
    }
    impl Desk {
        fn new() -> Desk {
            let mut d = Desk { toy: Stage::new(), demo: Demo::new(), now: 1000, out: Vec::new() };
            d.go(Keys(0), None, 20);
            d
        }
        fn go(&mut self, keys: Keys, touch: Option<(f32, f32)>, frames: usize) {
            for _ in 0..frames {
                self.now += 17;
                let m = Moment { model: &self.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                let i = Input { now: self.now, dt: 17, keys, touch, ..Input::default() };
                self.toy.step(&m, &i, &mut self.out);
            }
        }
        fn eyes(&mut self) -> Vec<model::Eye> {
            let all = self.out.drain(..);
            all.filter_map(|o| if let Intent::Eye(e) = o { Some(e) } else { None }).collect()
        }
        fn see(&self) -> &FilmCamera {
            self.toy.rules().view()
        }
        fn heard(&mut self, takes: &[u16]) -> usize {
            self.out.drain(..).filter(|o| matches!(o, Intent::Sound(n, ..) if takes.contains(n))).count()
        }
        fn wind(&mut self) {
            self.go(Keys::X, None, 75);
            self.go(Keys(0), None, 5);
            assert!(self.see().wound);
        }
        /// Presses the button and says how often the camera of the console was told to take a picture
        fn shoot(&mut self) -> usize {
            self.go(Keys::A, None, 3);
            self.go(Keys(0), None, 40);
            self.asked()
        }
        /// What the worker does with what was ordered from it
        fn work(&mut self, card: &dyn Files) {
            for o in core::mem::take(&mut self.out) {
                let Intent::Work(w) = o else {
                    self.out.push(o);
                    continue;
                };
                while w.step(&Bench::new(card, (true, true), ft_base::Date::default(), 0, false)) != Go::Over {}
            }
        }
        /// Winds it and takes a picture with the camera of the console
        fn take(&mut self, dot: u16, card: &dyn Files) {
            self.demo.seeing = Seeing::Yes(1);
            self.wind();
            self.take_again(dot, card);
        }
        fn take_again(&mut self, dot: u16, card: &dyn Files) {
            assert_eq!(self.shoot(), 1);
            self.photograph(dot);
            self.go(Keys(0), None, 2);
            self.work(card);
            self.go(Keys(0), None, 60);
        }
        fn asked(&mut self) -> usize {
            self.out.drain(..).filter(|o| matches!(o, Intent::Shoot(Shoot::Picture))).count()
        }
        fn photograph(&mut self, dot: u16) {
            let left = alloc::vec![dot; 64 * 48];
            *self.demo.shot.borrow_mut() = Some(Shot::Picture { w: 64, h: 48, left, right: None });
        }
    }
    #[test]
    fn a_finger_winds_it_presses_the_button_and_gets_a_print() {
        let mut d = Desk::new();
        for _ in 0..8 {
            for x in 0..14 {
                d.go(Keys(0), Some((240.0 + 5.0 * x as f32, 48.0)), 1);
            }
            d.go(Keys(0), None, 6);
        }
        assert!(d.see().wound);
        // nobody has looked through it: the camera of the console wakes for the press, and the lamp blinks until it sees
        d.demo.seeing = Seeing::Opening;
        d.out.clear();
        d.go(Keys(0), Some((225.0, 26.0)), 8);
        d.go(Keys(0), None, 90);
        assert!(d.asked() == 0 && d.see().waits() && d.see().left == 27 && !d.toy.may_dim());
        d.demo.seeing = Seeing::Yes(1);
        d.go(Keys(0), None, 10);
        assert_eq!(d.asked(), 0, "it is not used to the light yet");
        d.go(Keys(0), None, 20);
        assert!(d.asked() == 1 && d.see().left == 27);
        d.photograph(0xF800);
        d.go(Keys(0), None, 1);
        assert!(!d.see().waits() && d.see().left == 26 && !d.see().print);
        let card = Mem::new();
        d.work(&card);
        d.go(Keys(0), None, 60);
        let s = &d.toy.thing;
        let file = s.prints[s.page].file.clone().unwrap();
        assert!(d.see().print && card.paths().iter().any(|p| *p == file), "{file}");
        let mut up = Vec::new();
        d.toy.uploads(&mut up);
        assert_eq!(up.len(), 3, "two pages, and one picture on them");
        // the print is looked at by a tap on it, the wheel does not mind
        d.go(Keys(0), Some((126.0, 182.0)), 3);
        d.go(Keys(0), None, 40);
        assert!(!d.see().wound);
        assert!(
            matches!(d.toy.wants(), Some(Want::Page(crate::toy::PICTURES, crate::toy::Given::File(f))) if f == file)
        );
        d.toy.leave(&mut d.out);
        up.clear();
        d.toy.uploads(&mut up);
        assert!(up.len() == 2 && up.iter().all(|u| matches!(u.what, Fill::Drop)));
    }
    #[test]
    fn whoever_looks_through_it_opens_the_camera_and_b_closes_it() {
        use model::Eye::{Both, Off};
        let mut d = Desk::new();
        d.go(Keys(0), Some((170.0, 65.0)), 3);
        d.go(Keys(0), None, 40);
        assert_eq!(d.eyes(), [Both]);
        d.go(Keys::B, None, 4);
        d.go(Keys(0), None, 40);
        assert!(!d.toy.back() && d.see().eye < 0.01);
        assert_eq!(d.eyes(), [Off]);
        // and when it is put back from the eye
        d.go(Keys::Y, None, 30);
        d.go(Keys(0), Some((20.0, 226.0)), 3);
        let mut frames = 0;
        while !d.toy.back() {
            d.go(Keys(0), None, 1);
            frames += 1;
            assert!(frames < 60);
        }
        d.toy.leave(&mut d.out);
        assert_eq!(d.eyes(), [Both, Off]);
    }
    #[test]
    fn a_pen_that_trembles_presses_once_and_one_that_slides_off_not_at_all() {
        let mut d = Desk::new();
        d.take(1, &Mem::new());
        d.toy.thing.prints.iter_mut().for_each(|p| p.file = None);
        let mut dice = ft_base::Rng::new(5);
        let state = |d: &Desk| {
            let (s, t) = (d.see(), &d.toy.thing);
            [s.flash, s.looks(), t.prints[t.page].back]
        };
        for (i, (x, y)) in [(60.0, 28.0), (171.0, 66.0), (126.0, 182.0)].into_iter().enumerate() {
            for _ in 0..40 {
                let was = state(&d);
                for _ in 0..6 {
                    d.go(Keys(0), Some((x + dice.range(-2.4, 2.4), y + dice.range(-2.4, 2.4))), 1);
                }
                d.go(Keys(0), None, 12);
                assert!((0..3).all(|k| (state(&d)[k] != was[k]) == (k == i)), "{x} {y}");
            }
            let was = state(&d);
            for k in 0..10 {
                d.go(Keys(0), Some((x + 5.0 * k as f32, y + 6.0 * k as f32)), 1);
            }
            d.go(Keys(0), None, 12);
            assert_eq!(state(&d), was, "{x} {y}");
            // that has turned all of it a little: home again
            d.go(Keys(0), Some((8.0, 196.0)), 3);
            d.go(Keys(0), None, 120);
        }
        d.heard(&[]);
        for _ in 0..40 {
            for _ in 0..6 {
                d.go(Keys(0), Some((224.0 + dice.range(-3.0, 3.0), 25.0 + dice.range(-3.0, 3.0))), 1);
            }
            d.go(Keys(0), None, 12);
        }
        assert_eq!(d.heard(&snd::PRESS), 40);
        assert_eq!(d.see().wind, 0.0);
    }
    #[test]
    fn what_a_finger_means_lies_where_it_is_seen() {
        let d = Desk::new();
        let (s, r) = (&d.toy.thing, d.toy.rules());
        let eye = room::lower(&s.lower(r));
        let on = eye.before(&Mat::turn_z(PI));
        let at = |x: f32, y: f32, z: f32| {
            let (x, y, _) = eye.spot(&on, [x, y, z]);
            (x, y)
        };
        let (ex, ey, ez) = EYEPIECE;
        for (i, p) in
            [at(SHUTTER.0, SHUTTER.1, TOP + 0.1), at(KEY.0, KEY.1, TOP), at(ex, ey, ez)].into_iter().enumerate()
        {
            assert_eq!(s.place(r, p), ON[i].2, "{i} {p:?}");
            let far = libm::hypotf(p.0 - ON[i].0 .0, p.1 - ON[i].0 .1);
            assert!(far < 7.0, "{i} {p:?}");
        }
        // all around the wheel, also where it is next to the button: it winds
        for i in 0..24 {
            let (sin, cos) = sin_cos(i as f32 * PI / 12.0);
            let p = at(WHEEL.0 + 1.2 * cos, WHEEL.1 + 1.2 * sin, TOP + 0.3);
            let to = s.place(r, p);
            assert!(!ON.iter().any(|o| o.2 == to) && to.0 < -2.6 && to.1 > 1.2, "{p:?} {to:?}");
        }
    }
    #[test]
    fn the_coil_sings_once_however_often_the_key_is_pressed() {
        let mut d = Desk::new();
        for _ in 0..20 {
            d.go(Keys::UP, None, 3);
            d.go(Keys(0), None, 3);
        }
        assert!((1..=2).contains(&d.heard(&snd::CHARGE)));
    }
    #[test]
    fn a_print_covers_the_one_before_and_does_not_turn_it() {
        let (mut d, card) = (Desk::new(), Mem::new());
        d.take(1, &card);
        d.toy.thing.prints.iter_mut().for_each(|p| p.file = None);
        d.go(Keys::DOWN, None, 2);
        d.go(Keys(0), None, 60);
        let old = d.toy.thing.page;
        let lies = |d: &Desk| d.toy.thing.lies(old, 0.0, SHEET).0;
        let was = lies(&d);
        assert!(d.toy.thing.prints[old].back);
        d.wind();
        d.shoot();
        d.photograph(2);
        d.go(Keys(0), None, 2);
        d.work(&card);
        for _ in 0..60 {
            d.go(Keys(0), None, 1);
            assert_eq!(lies(&d), was);
        }
        let s = &d.toy.thing;
        assert!(s.page != old && !s.prints[s.page].back && s.way == 1.0 && s.count == 2);
    }
    #[test]
    fn it_is_put_back_and_the_photograph_that_was_taken_is_not_lost() {
        let (mut d, card) = (Desk::new(), Mem::new());
        d.demo.seeing = Seeing::Yes(1);
        d.go(Keys::Y, None, 40);
        d.wind();
        assert_eq!(d.shoot(), 1);
        // the picture is still on its way: nobody can wind it, and it stays open
        d.go(Keys::X, None, 60);
        assert!(!d.toy.may_dim() && d.see().wind == 2.0 * PI);
        d.photograph(0x001F);
        d.go(Keys(0), None, 2);
        d.toy.leave(&mut d.out);
        d.work(&card);
        assert!(film::kept(&card).len() == 1 && d.eyes() == [model::Eye::Off]);
        // and in the middle of a press: that one was none
        let mut d = Desk::new();
        d.demo.seeing = Seeing::Yes(1);
        d.wind();
        d.shoot();
        d.toy.leave(&mut d.out);
        assert!(!d.see().waits() && d.see().wound && d.see().left == 27 && d.toy.may_dim());
    }
    #[test]
    fn the_last_print_lies_there_again_the_next_time() {
        let card = Mem::new();
        for n in 0..9u8 {
            let mut d = Desk::new();
            d.work(&card);
            d.go(Keys(0), None, 2);
            assert!(d.toy.thing.count == (n > 0) as u8 && d.see().print == (n > 0));
            if n > 0 {
                assert!(!d.toy.thing.prints[d.toy.thing.page].date.is_empty() && d.toy.thing.way == 1.0);
            }
            d.take(n as u16, &card);
            assert_eq!(d.toy.thing.count, 1 + (n > 0) as u8);
            assert_eq!(film::kept(&card).len(), 7.min(n as usize + 1));
        }
    }
    #[test]
    fn without_a_photograph_there_is_no_print_and_a_slip_says_why() {
        // no camera, one that fails, one that never answers, one that never opens, one that is taken away
        let cases: [(Seeing, usize, usize); 5] = [
            (Seeing::Off, 0, 30),
            (Seeing::Yes(1), 1, 10),
            (Seeing::Yes(1), 1, 500),
            (Seeing::Opening, 0, 500),
            (Seeing::Opening, 0, 10),
        ];
        for (n, (seeing, asked, frames)) in cases.into_iter().enumerate() {
            let mut d = Desk::new();
            d.wind();
            d.demo.seeing = seeing;
            assert_eq!(d.shoot(), asked, "{n}");
            match n {
                1 => *d.demo.shot.borrow_mut() = Some(Shot::Failed(3)),
                4 => d.demo.seeing = Seeing::Failed(7),
                _ => {}
            }
            d.go(Keys(0), None, frames);
            assert!(d.see().left == 27 && d.see().wound && !d.see().waits() && !d.see().print, "{n}");
            assert!(d.toy.thing.slip == Some(Why::NoCamera) && d.toy.thing.count == 0, "{n}");
            // and the next one is taken with the same frame
            d.demo.seeing = Seeing::Yes(1);
            d.go(Keys(0), None, 320);
            assert_eq!(d.shoot(), 1, "{n}");
            assert!(d.toy.thing.slip.is_none());
        }
    }
    #[test]
    fn a_photograph_that_does_not_fit_on_the_card_gives_its_frame_back() {
        let (mut d, card) = (Desk::new(), Mem::new());
        d.take(1, &card);
        d.take(2, &Mortal::new(Mem::new(), 0));
        let s = &d.toy.thing;
        assert!(d.see().left == 26 && d.see().wound && s.count == 1 && s.slip.is_some());
        assert!(s.prints[s.page].file.is_some(), "the one before lies there");
        d.take_again(3, &card);
        assert!(d.see().left == 25 && d.toy.thing.count == 2 && d.toy.thing.slip.is_none());
    }
    #[test]
    fn turned_over_it_takes_a_picture_of_the_hand_that_holds_it() {
        use model::Eye::{Both, Inner};
        let mut d = Desk::new();
        d.demo.seeing = Seeing::Yes(1);
        d.go(Keys(0), Some((150.0, 120.0)), 3);
        d.go(Keys(0), None, 60);
        assert!(d.see().turned && d.eyes().is_empty());
        // its wheel is on the other side now, and is wound there with the thumb
        for _ in 0..8 {
            for x in 0..14 {
                d.go(Keys(0), Some((26.0 + 5.0 * x as f32, 48.0)), 1);
            }
            d.go(Keys(0), None, 6);
        }
        assert!(d.see().wound);
        d.go(Keys(0), Some((106.0, 24.0)), 4);
        d.go(Keys(0), None, 40);
        assert_eq!(d.eyes(), [Inner]);
        d.photograph(1);
        d.go(Keys(0), None, 2);
        d.go(Keys::Y, None, 40);
        assert!(!d.see().turned && d.eyes() == [Both]);
    }
    #[test]
    fn it_does_not_turn_round_in_the_middle_of_a_picture() {
        use model::Eye::Inner;
        for (seeing, asked) in [(Seeing::Opening, 0), (Seeing::Yes(1), 1)] {
            for touch in [None, Some((171.0, 66.0)), Some((159.0, 66.0))] {
                let mut d = Desk::new();
                d.go(Keys::RIGHT, None, 2);
                d.go(Keys(0), None, 40);
                d.wind();
                d.demo.seeing = seeing;
                d.go(Keys::A, None, 3);
                d.go(Keys(0), None, 40);
                d.go(if touch.is_none() { Keys::Y } else { Keys(0) }, touch, 3);
                d.go(Keys(0), None, 40);
                let all = core::mem::take(&mut d.out);
                assert_eq!(all.iter().filter(|o| matches!(o, Intent::Shoot(_))).count(), asked);
                d.out = all;
                assert!(d.eyes() == [Inner] && d.see().turned && d.see().waits(), "{touch:?}");
            }
        }
    }
    #[test]
    fn the_next_camera_comes_in_its_carton_and_nothing_of_it_jumps() {
        for lower in [false, true] {
            let mut was = fresh(FRESH, lower);
            assert_eq!(was, (0.0, 0.0, None));
            for left in (0..FRESH).step_by(4).collect::<Vec<_>>().into_iter().rev() {
                let now = fresh(left, lower);
                let jumps = (now.0 - was.0).abs() > 1.6 && was.0.abs() < GONE - 0.1;
                assert!(!jumps && (now.1 - was.1).abs() < 0.5, "{left}: {was:?} {now:?}");
                was = now;
            }
            assert_eq!(was, (0.0, 0.0, None));
        }
    }
    #[test]
    fn a_lamp_that_burns_is_not_drawn_again_and_again() {
        let mut d = Desk::new();
        d.go(Keys::UP, None, 2);
        d.go(Keys(0), None, 400);
        assert!(d.see().lamp > 0.9 && !d.toy.rules().rest());
        let m = Moment { model: &d.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
        let i = Input { now: d.now + 17, dt: 17, ..Input::default() };
        assert!(!d.toy.step(&m, &i, &mut d.out));
    }
    /// Winds, looks, shoots and turns prints like a child, tilts it, changes the song, and puts it back in the middle of anything
    #[test]
    fn whatever_a_child_does_nothing_jumps_and_all_is_closed() {
        let mut dice = ft_base::Rng::new(11);
        for round in 0..24 {
            let mut d = Desk::new();
            d.demo.seeing = [Seeing::Off, Seeing::Opening, Seeing::Yes(1), Seeing::Failed(1)][round % 4];
            let (mut pen, mut keys, mut tilt) = (None, Keys(0), (0.0, 0.0));
            for n in 0..400 + 40 * round {
                if n % 5 == 0 {
                    let any = [Keys(0), Keys::X, Keys::A, Keys::Y, Keys::UP, Keys::DOWN, Keys::X, Keys::A];
                    keys = Keys(any[dice.below(8) as usize].0 | any[dice.below(8) as usize].0);
                    pen = (dice.below(3) > 0).then(|| (dice.range(0.0, 320.0), dice.range(0.0, 205.0)));
                    tilt = (dice.range(-0.4, 0.4), dice.range(-0.4, 0.4));
                }
                if n % 90 == 0 {
                    d.photograph(n as u16);
                }
                let s = d.see();
                let was = (s.wheel + s.give, s.press, s.eye, s.left);
                d.now += 17;
                let m = Moment { model: &d.demo, dt: 1.0 / 60.0, time: 0.0, tilt: (0.0, 0.0), depth: 0.0 };
                d.toy.step(&m, &Input { now: d.now, dt: 17, keys, touch: pen, tilt, ..Input::default() }, &mut d.out);
                let s = d.see();
                let turned = (s.wheel + s.give - was.0).abs() % (2.0 * PI);
                assert!(turned.min(2.0 * PI - turned) < 0.24, "{turned}");
                assert!((s.press - was.1).abs() < 0.65 && (s.eye - was.2).abs() < 0.19);
                assert!(s.left.abs_diff(was.3) <= 1 || (was.3, s.left) == (0, 27));
                assert!(s.cords.iter().flat_map(|c| c.p).flatten().all(|v| v.abs() < 60_000));
            }
            d.toy.leave(&mut d.out);
            let shots = d.out.iter().rev().take_while(|o| !matches!(o, Intent::Eye(_)));
            assert!(shots.filter(|o| matches!(o, Intent::Shoot(_))).count() == 0);
            let eyes = d.eyes();
            assert!(eyes.windows(2).all(|w| w[0] != w[1]) && eyes.last().is_none_or(|e| *e == model::Eye::Off));
            assert!(d.toy.may_dim());
        }
    }
    #[test]
    fn each_part_has_its_place_and_the_mat_has_none() {
        let d = Desk::new();
        let ask = |x, y| {
            let at = d.toy.thing.place(d.toy.rules(), (x, y));
            d.toy.thing.has(d.toy.rules(), at)
        };
        for (x, y) in [(272.0, 40.0), (225.0, 25.0), (60.0, 28.0), (171.0, 66.0), (150.0, 120.0), (40.0, 130.0)] {
            assert!(ask(x, y), "{x} {y}");
        }
        for (x, y) in [(120.0, 190.0), (280.0, 180.0), (137.0, 30.0)] {
            assert!(!ask(x, y), "{x} {y}");
        }
    }
}
